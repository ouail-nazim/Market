// One entry point for the desktop app (Tauri `call` command) and the HTTP server (POST /api/<cmd>).
use crate::admin::{self, device, Company, Register, Store};
use crate::auth::{self, require, require_any, RoleInput, SetupInput, UserInput};
use crate::db::{self, user_err, Customer, Error, Product, Result};
use rusqlite::Connection;

// Licence and updates; to move to lib.rs as `pub mod licence; pub mod update;` with the other modules.
#[path = "licence.rs"]
pub mod licence;
#[path = "update.rs"]
pub mod update;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

pub(crate) fn arg<T: DeserializeOwned>(args: &Value, name: &str) -> Result<T> {
    serde_json::from_value(args.get(name).cloned().unwrap_or(Value::Null))
        .map_err(|e| Error::User(format!("bad_argument {name}: {e}")))
}

// Commands that work without a session.
fn public(conn: &Connection, cmd: &str, args: &Value) -> Option<Result<Value>> {
    Some(match cmd {
        "setup_status" => auth::setup_status(conn),
        "setup" => arg::<SetupInput>(args, "setup").and_then(|i| {
            let mut out = auth::setup(conn, &i)?;
            // First run with demo data: the company and the admin exist, the demo fills the rest.
            if arg::<Option<bool>>(args, "demo")?.unwrap_or(false) {
                let token = out["token"].as_str().unwrap_or_default().to_string();
                if let Err(e) = crate::demo::fill_after_setup(conn, &token, crate::demo::SETUP_MONTHS, 1) {
                    out["demo_error"] = json!(e.to_string());
                }
            }
            Ok(out)
        }),
        "server_info" => update::server_info(conn),
        "login_users" => auth::login_users(conn),
        "shop_branding" => crate::shop::branding(conn).map(|b| serde_json::json!(b)),
        "login_pin" => arg(args, "user_id").and_then(|id| auth::login_pin(conn, id, &arg::<String>(args, "pin")?)),
        "login_password" => arg::<String>(args, "login")
            .and_then(|login| auth::login_password(conn, &login, &arg::<String>(args, "password")?)),
        _ => return None,
    })
}

pub fn dispatch(conn: &Connection, token: Option<&str>, cmd: &str, args: &Value) -> Result<Value> {
    dispatch_from(conn, token, cmd, args, None)
}

// `ip`: the address of the post that called (HTTP server), kept on its line in Admin › Postes.
// Every call carries the post's id in args._device; see device.rs for who gets through.
pub fn dispatch_from(conn: &Connection, token: Option<&str>, cmd: &str, args: &Value, ip: Option<&str>) -> Result<Value> {
    let post = device::check(conn, cmd, args, ip)?;
    if cmd == "device_hello" {
        return device::hello(conn, args, ip);
    }
    if let Some(result) = public(conn, cmd, args) {
        let out = result?;
        if let Some(t) = out.get("token").and_then(Value::as_str) {
            if cmd == "setup" {
                device::after_setup(conn, args, ip, t)?;
            } else if let Some(p) = &post {
                auth::attach_device(conn, t, &p.id, p.store_id)?;
            }
        }
        return Ok(out);
    }
    let Some(token) = token else { return user_err("unauthenticated") };
    let mut ctx = auth::session(conn, token)?;
    ctx.device = post;
    licence::gate(conn, cmd, args)?;
    for module in [
        device::dispatch,
        licence::dispatch,
        crate::catalog::dispatch,
        crate::till::dispatch,
        crate::stock::dispatch,
        crate::shop::dispatch,
        crate::purchase::dispatch,
        crate::reports::dispatch,
        crate::customer::dispatch,
        crate::sheet::dispatch,
        crate::serial::dispatch,
        crate::sav::dispatch,
        crate::reservation::dispatch,
    ] {
        if let Some(result) = module(conn, &ctx, cmd, args) {
            return result;
        }
    }

    Ok(match cmd {
        // session
        "me" => me(conn, &ctx)?,
        "logout" => {
            auth::logout(conn, &ctx)?;
            Value::Null
        }
        "switch_store" => {
            auth::switch_store(conn, &ctx, arg(args, "store_id")?)?;
            let mut again = auth::session(conn, token)?;
            again.device = ctx.device.clone();
            me(conn, &again)?
        }
        "approve" => auth::approve(conn, &ctx, &arg::<String>(args, "action")?, &arg::<String>(args, "pin")?)?,

        // catalogue and stock
        "search_products" => {
            require_any(&ctx, &["pos.sell", "stock.view"])?;
            json!(db::search_products(conn, &arg::<String>(args, "query")?, 100)?)
        }
        "product_by_barcode" => {
            require_any(&ctx, &["pos.sell", "stock.view"])?;
            json!(db::product_by_barcode(conn, &arg::<String>(args, "barcode")?)?)
        }
        "save_product" => {
            require(conn, &ctx, "product.edit", args)?;
            let product: Product = arg(args, "product")?;
            let id = db::save_product(conn, &product, ctx.store_id, Some(ctx.user_id))?;
            ctx.audit(conn, if product.id.is_some() { "product.update" } else { "product.create" }, id,
                      json!({ "name": product.name, "sale_price": product.sale_price, "barcode": product.barcode }))?;
            json!(id)
        }
        "adjust_stock" => {
            let reason: String = arg(args, "reason")?;
            let action = if reason == "receipt" { "stock.receive" } else { "stock.adjust" };
            let approver = require(conn, &ctx, action, args)?;
            let product_id: i64 = arg(args, "product_id")?;
            let qty: f64 = arg(args, "qty")?;
            db::adjust_stock(conn, product_id, qty, &reason, ctx.store_id, Some(ctx.user_id))?;
            auth::audit(conn, Some(ctx.user_id), ctx.store_id, "stock.move", Some(product_id.to_string()),
                        json!({ "qty": qty, "reason": reason }), approver)?;
            Value::Null
        }

        // customers
        "list_customers" => {
            require_any(&ctx, &["pos.sell", "customer.create", "customer.edit"])?;
            json!(db::list_customers(conn, &arg::<String>(args, "query")?)?)
        }
        "save_customer" => {
            let customer: Customer = arg(args, "customer")?;
            let action = if customer.id.is_some() { "customer.edit" } else { "customer.create" };
            require(conn, &ctx, action, args)?;
            let id = db::save_customer(conn, &customer)?;
            ctx.audit(conn, action, id, json!({ "name": customer.name, "credit_limit": customer.credit_limit }))?;
            json!(id)
        }
        // administration
        "get_company" => json!(admin::get_company(conn)?),
        "save_company" => {
            require(conn, &ctx, "admin.settings", args)?;
            admin::save_company(conn, &ctx, &arg::<Company>(args, "company")?)?;
            Value::Null
        }
        "list_stores" => {
            require_any(&ctx, &["admin.settings", "admin.users"])?;
            json!(admin::list_stores(conn)?)
        }
        "save_store" => {
            require(conn, &ctx, "admin.settings", args)?;
            json!(admin::save_store(conn, &ctx, &arg::<Store>(args, "store")?)?)
        }
        "list_registers" => json!(admin::list_registers(conn)?),
        "backup_list" => {
            require(conn, &ctx, "admin.settings", args)?;
            admin::backup_list(conn)?
        }
        "backup_create" => {
            require(conn, &ctx, "admin.settings", args)?;
            admin::backup_create(conn, &ctx, arg::<Option<String>>(args, "folder")?.as_deref())?
        }
        "save_register" => {
            require(conn, &ctx, "admin.settings", args)?;
            json!(admin::save_register(conn, &ctx, &arg::<Register>(args, "register")?)?)
        }
        "list_users" => {
            require(conn, &ctx, "admin.users", args)?;
            json!(auth::list_users(conn)?)
        }
        "save_user" => {
            require(conn, &ctx, "admin.users", args)?;
            json!(auth::save_user(conn, &ctx, &arg::<UserInput>(args, "user")?)?)
        }
        "list_roles" => {
            require_any(&ctx, &["admin.roles", "admin.users"])?;
            auth::list_roles(conn)?
        }
        "save_role" => {
            require(conn, &ctx, "admin.roles", args)?;
            json!(auth::save_role(conn, &ctx, &arg::<RoleInput>(args, "role")?)?)
        }
        "audit_log" => {
            require(conn, &ctx, "admin.audit", args)?;
            let limit = arg::<Option<i64>>(args, "limit")?.unwrap_or(200).clamp(1, 1000);
            let offset = arg::<Option<i64>>(args, "offset")?.unwrap_or(0).max(0);
            let filter = auth::AuditFilter {
                action: arg(args, "action")?, user_id: arg(args, "user_id")?, from: arg(args, "from")?, to: arg(args, "to")?,
            };
            auth::audit_log(conn, limit, offset, &filter)?
        }
        "audit_users" => {
            require(conn, &ctx, "admin.audit", args)?;
            auth::user_names(conn)?
        }
        _ => return user_err(format!("unknown_command {cmd}")),
    })
}

fn me(conn: &Connection, ctx: &auth::Ctx) -> Result<Value> {
    let mut out = auth::me(conn, ctx)?;
    out["post"] = device::post_json(conn, &ctx.device)?;
    Ok(out)
}

// Same file as the desktop app, so both modes show the same data (SQLite WAL allows it).
pub fn default_db_path() -> std::path::PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("com.supermarche.app")
        .join("supermarche.db")
}
