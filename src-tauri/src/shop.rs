// Shop settings: the software name, the default language, the base colour and the logo.
// They live in the `setting` table and are public: the login screen shows them before anyone signs in.
// The company legal name (receipts, invoices) stays in `company`.
use crate::api::arg;
use crate::auth::{change_own_secret, require, reset_user_secret, Ctx};
use crate::db::{user_err, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const MIGRATION: &str = "";

pub const DEFAULT_NAME: &str = "Supermarché";
pub const DEFAULT_COLOR: &str = "#006d3b";
const MAX_NAME: usize = 40;
// A logo is resized on screen before upload; this bounds what a crafted request can store.
const MAX_LOGO: usize = 300_000;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Branding {
    pub name: String,
    pub language: String,
    pub color: String,
    #[serde(default)]
    pub logo: Option<String>,
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn.query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

pub fn branding(conn: &Connection) -> Result<Branding> {
    Ok(Branding {
        name: setting(conn, "shop_name")?.unwrap_or_else(|| DEFAULT_NAME.into()),
        language: setting(conn, "shop_language")?.unwrap_or_else(|| "fr".into()),
        color: setting(conn, "shop_color")?.unwrap_or_else(|| DEFAULT_COLOR.into()),
        logo: setting(conn, "shop_logo")?.filter(|l| !l.is_empty()),
    })
}

fn valid_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn valid_logo(l: &str) -> bool {
    let ok_type = ["data:image/png;base64,", "data:image/jpeg;base64,", "data:image/webp;base64,"]
        .iter()
        .any(|p| l.starts_with(p));
    ok_type && l.len() <= MAX_LOGO
}

pub fn save_branding(conn: &Connection, ctx: &Ctx, b: &Branding) -> Result<Branding> {
    let name = b.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return user_err("name_required");
    }
    if name.chars().count() > MAX_NAME {
        return user_err("shop_name_too_long");
    }
    if !["fr", "ar"].contains(&b.language.as_str()) {
        return user_err("bad_language");
    }
    let color = b.color.trim().to_lowercase();
    if !valid_color(&color) {
        return user_err("bad_color");
    }
    let logo = b.logo.as_deref().map(str::trim).filter(|l| !l.is_empty());
    if logo.is_some_and(|l| !valid_logo(l)) {
        return user_err("bad_logo");
    }
    let tx = conn.unchecked_transaction()?;
    for (k, v) in [("shop_name", name.as_str()), ("shop_language", b.language.as_str()), ("shop_color", color.as_str()),
                   ("shop_logo", logo.unwrap_or(""))] {
        tx.execute("INSERT OR REPLACE INTO setting (key, value) VALUES (?1, ?2)", params![k, v])?;
    }
    ctx.audit(&tx, "shop.update", "", json!({ "name": name, "language": b.language, "color": color, "logo": logo.is_some() }))?;
    tx.commit()?;
    branding(conn)
}

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    // The type of shop and its feature switches (business.rs) belong to the shop settings.
    run(conn, ctx, cmd, args).transpose().or_else(|| crate::business::dispatch(conn, ctx, cmd, args))
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    Ok(Some(match cmd {
        "save_shop_branding" => {
            require(conn, ctx, "admin.settings", args)?;
            json!(save_branding(conn, ctx, &arg::<Branding>(args, "branding")?)?)
        }
        "change_my_secret" => {
            change_own_secret(conn, ctx, &arg::<String>(args, "kind")?, &arg::<String>(args, "old")?, &arg::<String>(args, "new")?)?;
            Value::Null
        }
        // Administration of the database (admin.rs): restoring a backup, confirmed with the admin's password.
        "backup_restore" => {
            require(conn, ctx, "admin.settings", args)?;
            crate::admin::backup_restore(conn, ctx, &arg::<String>(args, "name")?, &arg::<String>(args, "password")?)?
        }
        "reset_user_secret" => {
            require(conn, ctx, "admin.users", args)?;
            reset_user_secret(conn, ctx, arg(args, "user_id")?, arg(args, "password")?, arg(args, "pin")?)?;
            Value::Null
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{login_password, login_pin, save_user, session, setup, SetupInput, UserInput};
    use crate::db::Error;

    fn fresh() -> (Connection, Ctx) {
        let (conn, admin, _) = fresh_with_token();
        (conn, admin)
    }

    fn fresh_with_token() -> (Connection, Ctx, String) {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        crate::auth::ensure_roles(&conn).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Supérette Test".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        let token = out["token"].as_str().unwrap().to_string();
        let admin = session(&conn, &token).unwrap();
        (conn, admin, token)
    }

    fn code<T: std::fmt::Debug>(r: Result<T>) -> String {
        match r {
            Err(Error::User(c)) => c,
            other => panic!("expected an error, got {other:?}"),
        }
    }

    fn cashier(conn: &Connection, admin: &Ctx) -> i64 {
        let role_id: i64 = conn.query_row("SELECT id FROM role WHERE code = 'cashier'", [], |r| r.get(0)).unwrap();
        save_user(conn, admin, &UserInput {
            id: None, name: "Karim".into(), login: None, password: None, pin: Some("1111".into()), badge: None,
            role_id, active: true, store_ids: vec![1],
        })
        .unwrap()
    }

    #[test]
    fn branding_defaults_then_saved_and_checked() {
        let (conn, admin) = fresh();
        assert_eq!(branding(&conn).unwrap(), Branding {
            name: DEFAULT_NAME.into(), language: "fr".into(), color: DEFAULT_COLOR.into(), logo: None,
        });
        let mut b = Branding { name: "  Supérette   El Baraka ".into(), language: "ar".into(), color: "#1E88E5".into(), logo: None };
        let saved = save_branding(&conn, &admin, &b).unwrap();
        assert_eq!((saved.name.as_str(), saved.language.as_str(), saved.color.as_str()), ("Supérette El Baraka", "ar", "#1e88e5"));
        // The legal name on receipts does not change.
        let company: String = conn.query_row("SELECT name FROM company", [], |r| r.get(0)).unwrap();
        assert_eq!(company, "Supérette Test");

        b.color = "green".into();
        assert_eq!(code(save_branding(&conn, &admin, &b)), "bad_color");
        b.color = "#00aa00".into();
        b.language = "en".into();
        assert_eq!(code(save_branding(&conn, &admin, &b)), "bad_language");
        b.language = "fr".into();
        b.name = " ".into();
        assert_eq!(code(save_branding(&conn, &admin, &b)), "name_required");
        b.name = "x".repeat(41);
        assert_eq!(code(save_branding(&conn, &admin, &b)), "shop_name_too_long");
        b.name = "Baraka".into();
        b.logo = Some("data:text/html;base64,PGgxPg==".into());
        assert_eq!(code(save_branding(&conn, &admin, &b)), "bad_logo");
        b.logo = Some(format!("data:image/png;base64,{}", "A".repeat(MAX_LOGO)));
        assert_eq!(code(save_branding(&conn, &admin, &b)), "bad_logo");
        b.logo = Some("data:image/png;base64,iVBORw0KGgo=".into());
        assert!(save_branding(&conn, &admin, &b).unwrap().logo.is_some());
        b.logo = None;
        assert!(save_branding(&conn, &admin, &b).unwrap().logo.is_none());
    }

    #[test]
    fn a_cashier_cannot_change_the_shop_settings() {
        let (conn, admin) = fresh();
        let id = cashier(&conn, &admin);
        let karim = session(&conn, login_pin(&conn, id, "1111").unwrap()["token"].as_str().unwrap()).unwrap();
        let args = json!({ "branding": { "name": "X", "language": "fr", "color": "#000000", "logo": null } });
        assert_eq!(code(dispatch(&conn, &karim, "save_shop_branding", &args).unwrap()), "forbidden");
    }

    #[test]
    fn own_secret_needs_the_old_one() {
        let (conn, admin, token) = fresh_with_token();
        let other = login_password(&conn, "admin", "secret123").unwrap()["token"].as_str().unwrap().to_string();
        assert_eq!(code(change_own_secret(&conn, &admin, "password", "wrong", "newpass1")), "bad_old_secret");
        assert_eq!(code(change_own_secret(&conn, &admin, "password", "secret123", "short")), "password_too_short");
        change_own_secret(&conn, &admin, "password", "secret123", "newpass1").unwrap();
        assert!(login_password(&conn, "admin", "secret123").is_err());
        assert!(login_password(&conn, "admin", "newpass1").is_ok());
        assert_eq!(code(change_own_secret(&conn, &admin, "pin", "1234", "12a4")), "pin_format");
        assert_eq!(code(change_own_secret(&conn, &admin, "pin", "1234", "1234567")), "pin_format");
        change_own_secret(&conn, &admin, "pin", "1234", "4321").unwrap();
        assert!(login_pin(&conn, admin.user_id, "4321").is_ok());
        // The session that made the change stays open; the other sessions of the user end.
        assert!(session(&conn, &token).is_ok());
        assert!(session(&conn, &other).is_err());
    }

    #[test]
    fn a_pin_only_user_proves_with_the_pin_and_needs_a_login_for_a_password() {
        let (conn, admin) = fresh();
        let id = cashier(&conn, &admin);
        let karim = session(&conn, login_pin(&conn, id, "1111").unwrap()["token"].as_str().unwrap()).unwrap();
        assert_eq!(code(change_own_secret(&conn, &karim, "password", "1111", "abcdef")), "login_required");
        assert_eq!(code(change_own_secret(&conn, &karim, "pin", "9999", "2468")), "bad_old_secret");
        change_own_secret(&conn, &karim, "pin", "1111", "2468").unwrap();
        assert!(login_pin(&conn, id, "2468").is_ok());
    }

    #[test]
    fn five_wrong_old_secrets_lock_the_change() {
        let (conn, admin) = fresh();
        for _ in 0..5 {
            assert_eq!(code(change_own_secret(&conn, &admin, "pin", "0000", "4321")), "bad_old_secret");
        }
        assert_eq!(code(change_own_secret(&conn, &admin, "pin", "1234", "4321")), "locked");
    }

    #[test]
    fn admin_resets_a_forgotten_pin_and_unlocks() {
        let (conn, admin) = fresh();
        let id = cashier(&conn, &admin);
        let old = login_pin(&conn, id, "1111").unwrap()["token"].as_str().unwrap().to_string();
        for _ in 0..5 {
            let _ = login_pin(&conn, id, "0000");
        }
        assert_eq!(code(login_pin(&conn, id, "1111")), "locked");
        assert_eq!(code(reset_user_secret(&conn, &admin, id, None, Some("12".into()))), "pin_format");
        assert_eq!(code(reset_user_secret(&conn, &admin, id, Some("abcdef".into()), None)), "login_required");
        assert_eq!(code(reset_user_secret(&conn, &admin, 999, None, Some("1357".into()))), "unknown_user");
        reset_user_secret(&conn, &admin, id, None, Some("1357".into())).unwrap();
        assert!(session(&conn, &old).is_err());
        assert!(login_pin(&conn, id, "1357").is_ok());
        let logged: i64 = conn
            .query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'user.reset_secret' AND target = ?1", [id.to_string()], |r| r.get(0))
            .unwrap();
        assert_eq!(logged, 1);
    }
}
