use crate::db::{now, user_err, Error, Result};
use argon2::{
    password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier},
    Argon2,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

pub const ADMIN: &str = "admin";
const SESSION_IDLE: &str = "-12 hours";
const APPROVAL_TTL: &str = "-2 minutes";
const MAX_FAILED_LOGINS: i64 = 5;
const LOCK_MINUTES: i64 = 5;

// System roles, in the order of the defaults below.
pub const ROLES: [(&str, &str); 4] = [
    ("admin", "Admin"),
    ("manager", "Gérant"),
    ("cashier", "Caissier"),
    ("stock", "Magasinier"),
];

const Y: &str = "yes";
const N: &str = "no";
const A: &str = "approval";

// action, defaults for [admin, manager, cashier, stock]
pub const PERMISSIONS: &[(&str, [&str; 4])] = &[
    ("pos.session", [Y, Y, Y, N]),
    ("pos.sell", [Y, Y, Y, N]),
    ("pos.delete_line", [Y, Y, A, N]),
    ("pos.cancel_sale", [Y, Y, A, N]),
    ("pos.discount", [Y, Y, Y, N]),
    ("pos.price_override", [Y, Y, A, N]),
    ("pos.refund", [Y, Y, A, N]),
    ("pos.refund_credit_excess", [Y, Y, A, N]),
    ("pos.credit_sale", [Y, Y, Y, N]),
    ("pos.credit_over_limit", [Y, Y, A, N]),
    ("pos.register_settings", [Y, Y, N, N]),
    ("pos.hold", [Y, Y, Y, N]),
    ("pos.x_report", [Y, Y, Y, N]),
    ("customer.payment", [Y, Y, Y, N]),
    ("cash.movement", [Y, Y, A, N]),
    ("cash.open_drawer", [Y, Y, A, N]),
    ("cash.close_with_gap", [Y, Y, A, N]),
    ("cash.close_other", [Y, Y, Y, N]),
    ("cash.take_over_active", [Y, Y, A, N]),
    ("stock.view", [Y, Y, Y, Y]),
    ("stock.receive", [Y, Y, Y, Y]),
    ("stock.adjust", [Y, Y, N, Y]),
    ("stock.transfer", [Y, Y, N, Y]),
    ("stock.inventory", [Y, Y, N, Y]),
    ("stock.count", [Y, Y, N, Y]),
    ("stock.inventory_validate", [Y, Y, N, A]),
    ("product.edit", [Y, Y, N, Y]),
    ("product.price", [Y, Y, N, N]),
    ("product.import", [Y, Y, N, Y]),
    ("product.labels", [Y, Y, N, Y]),
    ("customer.create", [Y, Y, Y, N]),
    ("customer.edit", [Y, Y, N, N]),
    ("purchase.view", [Y, Y, N, Y]),
    ("purchase.edit", [Y, Y, N, Y]),
    ("purchase.pay", [Y, Y, N, N]),
    ("purchase.invoice_gap", [Y, Y, N, A]),
    ("report.sales", [Y, Y, N, N]),
    ("report.own_register", [Y, Y, Y, N]),
    ("report.stock", [Y, Y, N, Y]),
    ("report.zakat", [Y, N, N, N]),
    ("expenses.view", [Y, Y, N, N]),
    ("expenses.edit", [Y, Y, N, N]),
    ("admin.audit", [Y, Y, N, N]),
    ("admin.users", [Y, N, N, N]),
    ("admin.roles", [Y, N, N, N]),
    ("admin.settings", [Y, N, N, N]),
    ("admin.devices", [Y, Y, N, N]),
    ("sav.view", [Y, Y, Y, Y]),
    ("sav.edit", [Y, Y, Y, N]),
    ("sav.unlock_code", [Y, Y, N, N]),
    ("reservation.view", [Y, Y, Y, Y]),
    ("reservation.edit", [Y, Y, Y, N]),
    ("reservation.cancel_keep_deposit", [Y, Y, A, N]),
];

fn known_action(action: &str) -> bool {
    PERMISSIONS.iter().any(|(a, _)| *a == action)
}

// Defaults changed after release: (action, role, old default, new default, done flag in `setting`).
// Applied once, and only where the role still has the old default (an admin's own choice stays).
const CHANGED_DEFAULTS: [(&str, &str, &str, &str, &str); 1] =
    [("pos.credit_over_limit", "manager", A, Y, "perm_default_manager_credit_over_limit")];

// Creates the system roles and any permission added by a newer version, with its default.
pub fn ensure_roles(conn: &Connection) -> Result<()> {
    for (action, role, old, new, flag) in CHANGED_DEFAULTS {
        let done = conn.execute("INSERT OR IGNORE INTO setting (key, value) VALUES (?1, '1')", [flag])? == 0;
        if !done {
            conn.execute(
                "UPDATE role_permission SET value = ?1 WHERE action = ?2 AND value = ?3
                   AND role_id = (SELECT id FROM role WHERE code = ?4 AND system = 1)",
                params![new, action, old, role],
            )?;
        }
    }
    for (i, (code, name)) in ROLES.iter().enumerate() {
        conn.execute(
            "INSERT OR IGNORE INTO role (code, name, system) VALUES (?1, ?2, 1)",
            params![code, name],
        )?;
        let role_id: i64 = conn.query_row("SELECT id FROM role WHERE code = ?1", [code], |r| r.get(0))?;
        for (action, defaults) in PERMISSIONS {
            conn.execute(
                "INSERT OR IGNORE INTO role_permission (role_id, action, value) VALUES (?1, ?2, ?3)",
                params![role_id, action, defaults[i]],
            )?;
        }
    }
    // Rights removed by a newer version.
    let known: Vec<&str> = PERMISSIONS.iter().map(|(a, _)| *a).collect();
    conn.execute(
        &format!("DELETE FROM role_permission WHERE action NOT IN ({})", vec!["?"; known.len()].join(",")),
        rusqlite::params_from_iter(known),
    )?;
    // Custom roles get "no" for actions they have never seen.
    let custom: Vec<i64> = conn
        .prepare("SELECT id FROM role WHERE system = 0")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for role_id in custom {
        for (action, _) in PERMISSIONS {
            conn.execute(
                "INSERT OR IGNORE INTO role_permission (role_id, action, value) VALUES (?1, ?2, 'no')",
                params![role_id, action],
            )?;
        }
    }
    Ok(())
}

// ---------- secrets ----------

fn hash_secret(secret: &str) -> Result<String> {
    Argon2::default()
        .hash_password(secret.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| Error::User(format!("hash_error {e}")))
}

fn verify_secret(secret: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| Argon2::default().verify_password(secret.as_bytes(), &h).is_ok())
        .unwrap_or(false)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn new_token() -> Result<String> {
    let mut buf = [0u8; 32];
    getrandom::fill(&mut buf).map_err(|e| Error::User(format!("random_error {e}")))?;
    Ok(hex(&buf))
}

// Tokens are stored hashed: a copy of the database does not give a working session.
fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

fn check_pin(pin: &str) -> Result<()> {
    if (4..=6).contains(&pin.len()) && pin.chars().all(|c| c.is_ascii_digit()) {
        Ok(())
    } else {
        user_err("pin_format")
    }
}

fn check_password(password: &str) -> Result<()> {
    if password.chars().count() >= 6 { Ok(()) } else { user_err("password_too_short") }
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(String::from)
}

// ---------- audit ----------

pub fn audit(
    conn: &Connection,
    user_id: Option<i64>,
    store_id: Option<i64>,
    action: &str,
    target: Option<String>,
    details: Value,
    approved_by: Option<i64>,
) -> Result<()> {
    let details = if details.is_null() { None } else { Some(details.to_string()) };
    conn.execute(
        "INSERT INTO audit_log (date, user_id, store_id, action, target, details, approved_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![now(), user_id, store_id, action, target, details, approved_by],
    )?;
    Ok(())
}

// ---------- session context ----------

pub struct Ctx {
    pub user_id: i64,
    pub role_code: Option<String>,
    pub store_id: Option<i64>,
    pub perms: HashMap<String, String>,
    // The approved post the call comes from (None: unknown post, with the post control off).
    pub device: Option<crate::admin::device::Post>,
    token_hash: String,
    // Set by `require` when a manager approved the action; written to the next audit entry.
    approver: std::cell::Cell<Option<i64>>,
}

impl Ctx {
    pub fn value(&self, action: &str) -> &str {
        self.perms.get(action).map(String::as_str).unwrap_or("no")
    }

    pub fn can(&self, action: &str) -> bool {
        self.value(action) == "yes"
    }

    // An approval given earlier for the same ticket: its approver is written to the next audit entry.
    pub fn approved_by(&self, approver: Option<i64>) {
        if approver.is_some() {
            self.approver.set(approver);
        }
    }

    pub fn audit(&self, conn: &Connection, action: &str, target: impl ToString, details: Value) -> Result<()> {
        audit(conn, Some(self.user_id), self.store_id, action, Some(target.to_string()), details, self.approver.get())
    }
}

fn role_perms(conn: &Connection, role_id: i64) -> Result<HashMap<String, String>> {
    let mut stmt = conn.prepare_cached("SELECT action, value FROM role_permission WHERE role_id = ?1")?;
    let rows = stmt.query_map([role_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn session(conn: &Connection, token: &str) -> Result<Ctx> {
    let hash = token_hash(token);
    let row: Option<(i64, i64, Option<String>, Option<i64>)> = conn
        .query_row(
            &format!(
                "SELECT u.id, u.role_id, r.code, s.store_id FROM auth_session s
                 JOIN app_user u ON u.id = s.user_id JOIN role r ON r.id = u.role_id
                 WHERE s.token_hash = ?1 AND u.active = 1
                   AND s.last_seen >= datetime(?2, '{SESSION_IDLE}')"
            ),
            params![&hash, now()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((user_id, role_id, role_code, store_id)) = row else {
        return user_err("unauthenticated");
    };
    conn.execute("UPDATE auth_session SET last_seen = ?1 WHERE token_hash = ?2", params![now(), hash])?;
    Ok(Ctx { user_id, role_code, store_id, perms: role_perms(conn, role_id)?, device: None, token_hash: hash,
            approver: Default::default() })
}

// "yes" passes; "approval" needs a fresh approval token from a manager (args.approval);
// returns the approver's id when one was used.
pub fn require(conn: &Connection, ctx: &Ctx, action: &str, args: &Value) -> Result<Option<i64>> {
    match ctx.value(action) {
        "yes" => Ok(None),
        "approval" => {
            let Some(token) = args.get("approval").and_then(Value::as_str) else {
                return user_err(format!("approval_required:{action}"));
            };
            let approver: Option<i64> = conn
                .query_row(
                    &format!(
                        "UPDATE approval SET used = 1
                         WHERE token_hash = ?1 AND action = ?2 AND requested_by = ?3 AND used = 0
                           AND created >= datetime(?4, '{APPROVAL_TTL}')
                         RETURNING approved_by"
                    ),
                    params![token_hash(token), action, ctx.user_id, now()],
                    |r| r.get(0),
                )
                .optional()?;
            match approver {
                Some(id) => {
                    ctx.approver.set(Some(id));
                    Ok(Some(id))
                }
                None => user_err(format!("approval_required:{action}")),
            }
        }
        _ => user_err("forbidden"),
    }
}

// The manager who approved one action may cover the next one of the same request, if their role says "yes" to it.
pub fn approver_can(conn: &Connection, approver: i64, action: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM app_user u JOIN role_permission p ON p.role_id = u.role_id
                        WHERE u.id = ?1 AND u.active = 1 AND p.action = ?2 AND p.value = 'yes')",
        params![approver, action],
        |r| r.get(0),
    )?)
}

pub fn require_any(ctx: &Ctx, actions: &[&str]) -> Result<()> {
    if actions.iter().any(|a| ctx.can(a)) { Ok(()) } else { user_err("forbidden") }
}

// A manager types their PIN on the cashier's screen.
pub fn approve(conn: &Connection, ctx: &Ctx, action: &str, pin: &str) -> Result<Value> {
    if !known_action(action) {
        return user_err("unknown_action");
    }
    let refused: i64 = conn.query_row(
        "SELECT COUNT(*) FROM audit_log WHERE action = 'approval.refused' AND user_id = ?1
           AND date >= datetime(?2, '-5 minutes')",
        params![ctx.user_id, now()],
        |r| r.get(0),
    )?;
    if refused >= MAX_FAILED_LOGINS {
        return user_err("locked");
    }
    let candidates: Vec<(i64, String, String)> = conn
        .prepare_cached(
            "SELECT u.id, u.name, u.pin_hash FROM app_user u
             JOIN role_permission p ON p.role_id = u.role_id AND p.action = ?1 AND p.value = 'yes'
             WHERE u.active = 1 AND u.pin_hash IS NOT NULL AND u.id != ?2",
        )?
        .query_map(params![action, ctx.user_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let Some((approver_id, approver_name, _)) = candidates.into_iter().find(|(_, _, h)| verify_secret(pin, h)) else {
        ctx.audit(conn, "approval.refused", action, Value::Null)?;
        return user_err("bad_pin");
    };
    let token = new_token()?;
    conn.execute(
        "INSERT INTO approval (token_hash, action, requested_by, approved_by, created) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![token_hash(&token), action, ctx.user_id, approver_id, now()],
    )?;
    audit(conn, Some(ctx.user_id), ctx.store_id, "approval.granted", Some(action.into()), Value::Null, Some(approver_id))?;
    Ok(json!({ "approval": token, "approver": approver_name }))
}

// ---------- setup and login ----------

fn user_count(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM app_user", [], |r| r.get(0))?)
}

pub fn setup_status(conn: &Connection) -> Result<Value> {
    Ok(json!({ "needs_setup": user_count(conn)? == 0 }))
}

#[derive(Deserialize)]
pub struct SetupInput {
    pub company_name: String,
    pub store_name: String,
    pub admin_name: String,
    pub login: String,
    pub password: String,
    pub pin: String,
}

pub fn setup(conn: &Connection, input: &SetupInput) -> Result<Value> {
    if user_count(conn)? > 0 {
        return user_err("setup_done");
    }
    for v in [&input.company_name, &input.store_name, &input.admin_name, &input.login] {
        if v.trim().is_empty() {
            return user_err("name_required");
        }
    }
    check_password(&input.password)?;
    check_pin(&input.pin)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("INSERT INTO company (id, name) VALUES (1, ?1)", [input.company_name.trim()])?;
    tx.execute("INSERT INTO store (name) VALUES (?1)", [input.store_name.trim()])?;
    let store_id = tx.last_insert_rowid();
    tx.execute("INSERT INTO register (store_id, name) VALUES (?1, 'Caisse 1')", [store_id])?;
    let role_id: i64 = tx.query_row("SELECT id FROM role WHERE code = ?1", [ADMIN], |r| r.get(0))?;
    tx.execute(
        "INSERT INTO app_user (name, login, password_hash, pin_hash, role_id, created) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            input.admin_name.trim(),
            input.login.trim(),
            hash_secret(&input.password)?,
            hash_secret(&input.pin)?,
            role_id,
            now()
        ],
    )?;
    let user_id = tx.last_insert_rowid();
    tx.execute("INSERT INTO user_store (user_id, store_id) VALUES (?1, ?2)", [user_id, store_id])?;
    audit(&tx, Some(user_id), Some(store_id), "setup", None, Value::Null, None)?;
    let token = open_session(&tx, user_id, Some(store_id))?;
    tx.commit()?;
    Ok(json!({ "token": token }))
}

pub fn login_users(conn: &Connection) -> Result<Value> {
    let mut stmt = conn.prepare(
        "SELECT u.id, u.name, r.code, r.name FROM app_user u JOIN role r ON r.id = u.role_id
         WHERE u.active = 1 AND u.pin_hash IS NOT NULL ORDER BY u.name",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(json!({ "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?,
                   "role_code": r.get::<_, Option<String>>(2)?, "role_name": r.get::<_, String>(3)? }))
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

struct LoginRow {
    id: i64,
    secret_hash: Option<String>,
    locked: bool,
}

fn attempt_login(conn: &Connection, row: Option<LoginRow>, secret: &str, how: &str) -> Result<Value> {
    let Some(row) = row else {
        audit(conn, None, None, "login.failed", Some(how.into()), Value::Null, None)?;
        return user_err("bad_credentials");
    };
    if row.locked {
        return user_err("locked");
    }
    let ok = row.secret_hash.as_deref().is_some_and(|h| verify_secret(secret, h));
    if !ok {
        conn.execute(
            &format!(
                "UPDATE app_user SET failed_attempts = failed_attempts + 1,
                   locked_until = CASE WHEN failed_attempts + 1 >= {MAX_FAILED_LOGINS}
                                       THEN datetime('now', 'localtime', '+{LOCK_MINUTES} minutes') END
                 WHERE id = ?1"
            ),
            [row.id],
        )?;
        conn.execute(
            &format!("UPDATE app_user SET failed_attempts = 0 WHERE id = ?1 AND failed_attempts >= {MAX_FAILED_LOGINS}"),
            [row.id],
        )?;
        audit(conn, Some(row.id), None, "login.failed", Some(how.into()), Value::Null, None)?;
        return user_err("bad_credentials");
    }
    conn.execute("UPDATE app_user SET failed_attempts = 0, locked_until = NULL WHERE id = ?1", [row.id])?;
    let store_id: Option<i64> = conn
        .query_row(
            "SELECT store_id FROM user_store us JOIN store s ON s.id = us.store_id
             WHERE us.user_id = ?1 AND s.active = 1 ORDER BY store_id LIMIT 1",
            [row.id],
            |r| r.get(0),
        )
        .optional()?;
    let token = open_session(conn, row.id, store_id)?;
    audit(conn, Some(row.id), store_id, "login", Some(how.into()), Value::Null, None)?;
    Ok(json!({ "token": token }))
}

const LOGIN_ROW: &str = "SELECT id, {col},
    locked_until IS NOT NULL AND locked_until > datetime('now', 'localtime')
    FROM app_user WHERE active = 1 AND ";

fn login_row(conn: &Connection, col: &str, filter: &str, value: &dyn rusqlite::ToSql) -> Result<Option<LoginRow>> {
    let sql = format!("{}{filter} = ?1", LOGIN_ROW.replace("{col}", col));
    Ok(conn
        .query_row(&sql, [value], |r| Ok(LoginRow { id: r.get(0)?, secret_hash: r.get(1)?, locked: r.get(2)? }))
        .optional()?)
}

pub fn login_pin(conn: &Connection, user_id: i64, pin: &str) -> Result<Value> {
    let row = login_row(conn, "pin_hash", "id", &user_id)?;
    attempt_login(conn, row, pin, "pin")
}

pub fn login_password(conn: &Connection, login: &str, password: &str) -> Result<Value> {
    let row = login_row(conn, "password_hash", "login", &login.trim())?;
    attempt_login(conn, row, password, "password")
}

fn open_session(conn: &Connection, user_id: i64, store_id: Option<i64>) -> Result<String> {
    let token = new_token()?;
    let t = now();
    conn.execute(
        "INSERT INTO auth_session (token_hash, user_id, store_id, created, last_seen) VALUES (?1, ?2, ?3, ?4, ?4)",
        params![token_hash(&token), user_id, store_id, t],
    )?;
    Ok(token)
}

// A session opened on a post: revoking the post ends it. It starts in the post's store when the user works there.
pub fn attach_device(conn: &Connection, token: &str, device_id: &str, store_id: Option<i64>) -> Result<()> {
    conn.execute(
        "UPDATE auth_session SET device_id = ?1,
           store_id = COALESCE((SELECT us.store_id FROM user_store us JOIN store s ON s.id = us.store_id
                                WHERE us.user_id = auth_session.user_id AND us.store_id IS ?2 AND s.active = 1), store_id)
         WHERE token_hash = ?3",
        params![device_id, store_id, token_hash(token)],
    )?;
    Ok(())
}

pub fn logout(conn: &Connection, ctx: &Ctx) -> Result<()> {
    conn.execute("DELETE FROM auth_session WHERE token_hash = ?1", [&ctx.token_hash])?;
    ctx.audit(conn, "logout", "", Value::Null)
}

fn user_store_ids(conn: &Connection, user_id: i64) -> Result<Vec<i64>> {
    Ok(conn
        .prepare_cached("SELECT store_id FROM user_store WHERE user_id = ?1 ORDER BY store_id")?
        .query_map([user_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn me(conn: &Connection, ctx: &Ctx) -> Result<Value> {
    let (name, role_name, company): (String, String, Option<String>) = conn.query_row(
        "SELECT u.name, r.name, (SELECT name FROM company WHERE id = 1)
         FROM app_user u JOIN role r ON r.id = u.role_id WHERE u.id = ?1",
        [ctx.user_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut stmt = conn.prepare(
        "SELECT s.id, s.name FROM store s JOIN user_store us ON us.store_id = s.id
         WHERE us.user_id = ?1 AND s.active = 1 ORDER BY s.id",
    )?;
    let stores: Vec<Value> = stmt
        .query_map([ctx.user_id], |r| Ok(json!({ "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)? })))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({
        "id": ctx.user_id, "name": name, "role_code": ctx.role_code, "role_name": role_name,
        "company_name": company, "store_id": ctx.store_id, "stores": stores, "permissions": ctx.perms,
    }))
}

pub fn switch_store(conn: &Connection, ctx: &Ctx, store_id: i64) -> Result<()> {
    if !user_store_ids(conn, ctx.user_id)?.contains(&store_id) {
        return user_err("forbidden");
    }
    conn.execute("UPDATE auth_session SET store_id = ?1 WHERE token_hash = ?2", params![store_id, ctx.token_hash])?;
    Ok(())
}

// ---------- users ----------

#[derive(Serialize)]
pub struct UserRow {
    pub id: i64,
    pub name: String,
    pub login: Option<String>,
    pub has_password: bool,
    pub has_pin: bool,
    pub badge: Option<String>,
    pub role_id: i64,
    pub role_code: Option<String>,
    pub role_name: String,
    pub active: bool,
    pub locked: bool,
    pub store_ids: Vec<i64>,
}

pub fn list_users(conn: &Connection) -> Result<Vec<UserRow>> {
    let mut stmt = conn.prepare(
        "SELECT u.id, u.name, u.login, u.password_hash IS NOT NULL, u.pin_hash IS NOT NULL, u.badge,
                u.role_id, r.code, r.name, u.active,
                u.locked_until IS NOT NULL AND u.locked_until > datetime('now', 'localtime')
         FROM app_user u JOIN role r ON r.id = u.role_id ORDER BY u.active DESC, u.name",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(UserRow {
            id: r.get(0)?,
            name: r.get(1)?,
            login: r.get(2)?,
            has_password: r.get(3)?,
            has_pin: r.get(4)?,
            badge: r.get(5)?,
            role_id: r.get(6)?,
            role_code: r.get(7)?,
            role_name: r.get(8)?,
            active: r.get(9)?,
            locked: r.get(10)?,
            store_ids: vec![],
        })
    })?;
    let mut users: Vec<UserRow> = rows.collect::<rusqlite::Result<_>>()?;
    for u in &mut users {
        u.store_ids = user_store_ids(conn, u.id)?;
    }
    Ok(users)
}

#[derive(Deserialize)]
pub struct UserInput {
    pub id: Option<i64>,
    pub name: String,
    pub login: Option<String>,
    pub password: Option<String>,
    pub pin: Option<String>,
    pub badge: Option<String>,
    pub role_id: i64,
    pub active: bool,
    pub store_ids: Vec<i64>,
}

fn is_admin_role(conn: &Connection, role_id: i64) -> Result<bool> {
    Ok(conn
        .query_row("SELECT code = ?2 FROM role WHERE id = ?1", params![role_id, ADMIN], |r| r.get::<_, Option<bool>>(0))
        .optional()?
        .flatten()
        .unwrap_or(false))
}

pub fn save_user(conn: &Connection, ctx: &Ctx, input: &UserInput) -> Result<i64> {
    let name = input.name.trim();
    if name.is_empty() {
        return user_err("name_required");
    }
    let login = clean(&input.login);
    let badge = clean(&input.badge);
    let password = clean(&input.password);
    let pin = clean(&input.pin);
    if let Some(p) = &password {
        check_password(p)?;
        if login.is_none() {
            return user_err("login_required");
        }
    }
    if let Some(p) = &pin {
        check_pin(p)?;
    }
    if conn.query_row("SELECT 1 FROM role WHERE id = ?1", [input.role_id], |_| Ok(())).optional()?.is_none() {
        return user_err("unknown_role");
    }
    let taken = |col: &str, v: &Option<String>| -> Result<bool> {
        let Some(v) = v else { return Ok(false) };
        Ok(conn
            .query_row(
                &format!("SELECT 1 FROM app_user WHERE {col} = ?1 AND id != ?2"),
                params![v, input.id.unwrap_or(0)],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    };
    if taken("login", &login)? {
        return user_err("login_taken");
    }
    if taken("badge", &badge)? {
        return user_err("badge_taken");
    }

    let tx = conn.unchecked_transaction()?;
    let id = match input.id {
        Some(id) => {
            let (was_admin, was_active): (bool, bool) = tx
                .query_row(
                    "SELECT r.code IS ?2, u.active FROM app_user u JOIN role r ON r.id = u.role_id WHERE u.id = ?1",
                    params![id, ADMIN],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| Error::User("unknown_user".into()))?;
            let stays_admin = input.active && is_admin_role(&tx, input.role_id)?;
            if was_admin && was_active && !stays_admin {
                let others: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM app_user u JOIN role r ON r.id = u.role_id
                     WHERE r.code = ?1 AND u.active = 1 AND u.id != ?2",
                    params![ADMIN, id],
                    |r| r.get(0),
                )?;
                if others == 0 {
                    return user_err("last_admin");
                }
            }
            tx.execute(
                "UPDATE app_user SET name = ?1, login = ?2, badge = ?3, role_id = ?4, active = ?5 WHERE id = ?6",
                params![name, login, badge, input.role_id, input.active, id],
            )?;
            if !input.active {
                tx.execute("DELETE FROM auth_session WHERE user_id = ?1", [id])?;
            }
            id
        }
        None => {
            if password.is_none() && pin.is_none() {
                return user_err("secret_required");
            }
            tx.execute(
                "INSERT INTO app_user (name, login, badge, role_id, active, created) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![name, login, badge, input.role_id, input.active, now()],
            )?;
            tx.last_insert_rowid()
        }
    };
    if let Some(p) = &password {
        tx.execute("UPDATE app_user SET password_hash = ?1 WHERE id = ?2", params![hash_secret(p)?, id])?;
    }
    if let Some(p) = &pin {
        tx.execute(
            "UPDATE app_user SET pin_hash = ?1, failed_attempts = 0, locked_until = NULL WHERE id = ?2",
            params![hash_secret(p)?, id],
        )?;
    }
    tx.execute("DELETE FROM user_store WHERE user_id = ?1", [id])?;
    for store_id in &input.store_ids {
        tx.execute("INSERT INTO user_store (user_id, store_id) VALUES (?1, ?2)", [id, *store_id])?;
    }
    ctx.audit(
        &tx,
        if input.id.is_some() { "user.update" } else { "user.create" },
        id,
        json!({ "name": name, "login": login, "role_id": input.role_id, "active": input.active,
                "stores": input.store_ids, "password_changed": password.is_some(), "pin_changed": pin.is_some() }),
    )?;
    tx.commit()?;
    Ok(id)
}

// ---------- roles ----------

pub fn list_roles(conn: &Connection) -> Result<Value> {
    let roles: Vec<(i64, Option<String>, String, bool)> = conn
        .prepare("SELECT id, code, name, system FROM role ORDER BY system DESC, id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = vec![];
    for (id, code, name, system) in roles {
        out.push(json!({ "id": id, "code": code, "name": name, "system": system, "permissions": role_perms(conn, id)? }));
    }
    Ok(json!({ "roles": out, "actions": PERMISSIONS.iter().map(|(a, _)| *a).collect::<Vec<_>>() }))
}

#[derive(Deserialize)]
pub struct RoleInput {
    pub id: Option<i64>,
    pub name: String,
    pub permissions: HashMap<String, String>,
}

pub fn save_role(conn: &Connection, ctx: &Ctx, input: &RoleInput) -> Result<i64> {
    let name = input.name.trim();
    if name.is_empty() {
        return user_err("name_required");
    }
    for (action, value) in &input.permissions {
        if !known_action(action) || !matches!(value.as_str(), "yes" | "no" | "approval") {
            return user_err("bad_permission");
        }
    }
    let tx = conn.unchecked_transaction()?;
    let id = match input.id {
        Some(id) => {
            let code: Option<String> = tx
                .query_row("SELECT code FROM role WHERE id = ?1", [id], |r| r.get(0))
                .optional()?
                .ok_or_else(|| Error::User("unknown_role".into()))?;
            // The admin role keeps every right, so nobody can lock the shop out of its own settings.
            if code.as_deref() == Some(ADMIN) && input.permissions.values().any(|v| v != "yes") {
                return user_err("admin_role_locked");
            }
            tx.execute("UPDATE role SET name = ?1 WHERE id = ?2", params![name, id])?;
            id
        }
        None => {
            tx.execute("INSERT INTO role (name) VALUES (?1)", [name])?;
            let id = tx.last_insert_rowid();
            for (action, _) in PERMISSIONS {
                tx.execute(
                    "INSERT INTO role_permission (role_id, action, value) VALUES (?1, ?2, 'no')",
                    params![id, action],
                )?;
            }
            id
        }
    };
    for (action, value) in &input.permissions {
        tx.execute(
            "UPDATE role_permission SET value = ?1 WHERE role_id = ?2 AND action = ?3",
            params![value, id, action],
        )?;
    }
    ctx.audit(&tx, if input.id.is_some() { "role.update" } else { "role.create" }, id,
              json!({ "name": name, "permissions": input.permissions }))?;
    tx.commit()?;
    Ok(id)
}

// ---------- own secrets and admin reset ----------

// Every user changes their own password or PIN; the current secret proves it is them.
// With no secret of that kind yet, the other one (PIN or password) is asked instead.
pub fn change_own_secret(conn: &Connection, ctx: &Ctx, kind: &str, old: &str, new: &str) -> Result<()> {
    let refused: i64 = conn.query_row(
        "SELECT COUNT(*) FROM audit_log WHERE action = 'user.secret_refused' AND user_id = ?1
           AND date >= datetime('now', 'localtime', '-5 minutes')",
        [ctx.user_id],
        |r| r.get(0),
    )?;
    if refused >= MAX_FAILED_LOGINS {
        return user_err("locked");
    }
    let (login, password_hash, pin_hash): (Option<String>, Option<String>, Option<String>) = conn.query_row(
        "SELECT login, password_hash, pin_hash FROM app_user WHERE id = ?1",
        [ctx.user_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let (same, other) = match kind {
        "password" => (&password_hash, &pin_hash),
        "pin" => (&pin_hash, &password_hash),
        _ => return user_err("bad_argument kind"),
    };
    let proof = same.as_ref().or(other.as_ref());
    if !proof.is_some_and(|h| verify_secret(old, h)) {
        ctx.audit(conn, "user.secret_refused", ctx.user_id, json!({ "kind": kind }))?;
        return user_err("bad_old_secret");
    }
    let column = if kind == "password" {
        check_password(new)?;
        if login.is_none() {
            return user_err("login_required");
        }
        "password_hash"
    } else {
        check_pin(new)?;
        "pin_hash"
    };
    let tx = conn.unchecked_transaction()?;
    tx.execute(&format!("UPDATE app_user SET {column} = ?1 WHERE id = ?2"), params![hash_secret(new)?, ctx.user_id])?;
    // Other open sessions of this user end: whoever knew the old secret is logged out.
    tx.execute("DELETE FROM auth_session WHERE user_id = ?1 AND token_hash != ?2", params![ctx.user_id, ctx.token_hash])?;
    ctx.audit(&tx, if kind == "password" { "user.password_change" } else { "user.pin_change" }, ctx.user_id, Value::Null)?;
    tx.commit()?;
    Ok(())
}

// An administrator sets a new password and/or PIN for a user who forgot it; this also unlocks the account.
pub fn reset_user_secret(conn: &Connection, ctx: &Ctx, user_id: i64, password: Option<String>, pin: Option<String>) -> Result<()> {
    let password = clean(&password);
    let pin = clean(&pin);
    let login: Option<Option<String>> =
        conn.query_row("SELECT login FROM app_user WHERE id = ?1", [user_id], |r| r.get(0)).optional()?;
    let Some(login) = login else { return user_err("unknown_user") };
    if let Some(p) = &password {
        check_password(p)?;
        if login.is_none() {
            return user_err("login_required");
        }
    }
    if let Some(p) = &pin {
        check_pin(p)?;
    }
    let tx = conn.unchecked_transaction()?;
    if let Some(p) = &password {
        tx.execute("UPDATE app_user SET password_hash = ?1 WHERE id = ?2", params![hash_secret(p)?, user_id])?;
    }
    if let Some(p) = &pin {
        tx.execute("UPDATE app_user SET pin_hash = ?1 WHERE id = ?2", params![hash_secret(p)?, user_id])?;
    }
    tx.execute("UPDATE app_user SET failed_attempts = 0, locked_until = NULL WHERE id = ?1", [user_id])?;
    if password.is_some() || pin.is_some() {
        tx.execute("DELETE FROM auth_session WHERE user_id = ?1 AND token_hash != ?2", params![user_id, ctx.token_hash])?;
    }
    ctx.audit(&tx, "user.reset_secret", user_id,
              json!({ "password_changed": password.is_some(), "pin_changed": pin.is_some() }))?;
    tx.commit()?;
    Ok(())
}

// ---------- audit log ----------

// Every user, active or not, for the filter of the audit log.
pub fn user_names(conn: &Connection) -> Result<Value> {
    let mut stmt = conn.prepare("SELECT id, name FROM app_user ORDER BY active DESC, name")?;
    let rows = stmt.query_map([], |r| Ok(json!({ "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)? })))?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

#[derive(Deserialize, Default)]
pub struct AuditFilter {
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub user_id: Option<i64>,
    // Days, YYYY-MM-DD, both included.
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
}

pub fn audit_log(conn: &Connection, limit: i64, offset: i64, f: &AuditFilter) -> Result<Value> {
    let day = |d: &Option<String>| -> Result<Option<String>> {
        match d.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
            None => Ok(None),
            Some(d) => chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d")
                .map(|d| Some(d.format("%Y-%m-%d").to_string()))
                .map_err(|_| Error::User("bad_date".into())),
        }
    };
    let (from, to) = (day(&f.from)?, day(&f.to)?);
    let mut stmt = conn.prepare(
        "SELECT a.id, a.date, u.name, s.name, a.action, a.target, a.details, ap.name
         FROM audit_log a
         LEFT JOIN app_user u ON u.id = a.user_id
         LEFT JOIN store s ON s.id = a.store_id
         LEFT JOIN app_user ap ON ap.id = a.approved_by
         WHERE (?1 IS NULL OR a.action LIKE ?1 || '%') AND (?4 IS NULL OR a.user_id = ?4 OR a.approved_by = ?4)
           AND (?5 IS NULL OR a.date >= ?5) AND (?6 IS NULL OR a.date < date(?6, '+1 day'))
         ORDER BY a.id DESC LIMIT ?2 OFFSET ?3",
    )?;
    let rows = stmt.query_map(params![f.action, limit, offset, f.user_id, from, to], |r| {
        Ok(json!({
            "id": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?, "user": r.get::<_, Option<String>>(2)?,
            "store": r.get::<_, Option<String>>(3)?, "action": r.get::<_, String>(4)?,
            "target": r.get::<_, Option<String>>(5)?, "details": r.get::<_, Option<String>>(6)?,
            "approved_by": r.get::<_, Option<String>>(7)?,
        }))
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrate;

    fn fresh() -> (Connection, String) {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrate(&conn).unwrap();
        ensure_roles(&conn).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Supérette Test".into(),
            store_name: "Magasin 1".into(),
            admin_name: "Admin".into(),
            login: "admin".into(),
            password: "secret123".into(),
            pin: "1234".into(),
        })
        .unwrap();
        let token = out["token"].as_str().unwrap().to_string();
        (conn, token)
    }

    fn role_id(conn: &Connection, code: &str) -> i64 {
        conn.query_row("SELECT id FROM role WHERE code = ?1", [code], |r| r.get(0)).unwrap()
    }

    fn add_user(conn: &Connection, admin: &Ctx, name: &str, role: &str, pin: &str) -> i64 {
        save_user(conn, admin, &UserInput {
            id: None, name: name.into(), login: None, password: None, pin: Some(pin.into()), badge: None,
            role_id: role_id(conn, role), active: true, store_ids: vec![1],
        })
        .unwrap()
    }

    fn token_of(v: Value) -> String {
        v["token"].as_str().unwrap().to_string()
    }

    #[test]
    fn setup_runs_once_and_logs_in() {
        let (conn, token) = fresh();
        let admin = session(&conn, &token).unwrap();
        assert!(admin.can("admin.users"));
        assert_eq!(admin.store_id, Some(1));
        assert!(setup_status(&conn).unwrap()["needs_setup"] == false);
        let again = setup(&conn, &SetupInput {
            company_name: "x".into(), store_name: "x".into(), admin_name: "x".into(),
            login: "x".into(), password: "secret123".into(), pin: "1234".into(),
        });
        assert!(matches!(again, Err(Error::User(c)) if c == "setup_done"));
        assert!(login_password(&conn, "admin", "secret123").is_ok());
    }

    #[test]
    fn cashier_rights_and_manager_approval() {
        let (conn, token) = fresh();
        let admin = session(&conn, &token).unwrap();
        let cashier_id = add_user(&conn, &admin, "Karim", "cashier", "1111");
        add_user(&conn, &admin, "Samira", "manager", "2222");

        let cashier = session(&conn, &token_of(login_pin(&conn, cashier_id, "1111").unwrap())).unwrap();
        assert!(require(&conn, &cashier, "pos.sell", &Value::Null).unwrap().is_none());
        assert!(matches!(require(&conn, &cashier, "admin.users", &Value::Null), Err(Error::User(c)) if c == "forbidden"));
        let need = require(&conn, &cashier, "pos.refund", &Value::Null);
        assert!(matches!(need, Err(Error::User(c)) if c == "approval_required:pos.refund"));

        assert!(approve(&conn, &cashier, "pos.refund", "9999").is_err());
        let ok = approve(&conn, &cashier, "pos.refund", "2222").unwrap();
        assert_eq!(ok["approver"], "Samira");
        let args = json!({ "approval": ok["approval"] });
        assert!(require(&conn, &cashier, "pos.refund", &args).unwrap().is_some());
        cashier.audit(&conn, "sale.refund", 1, Value::Null).unwrap();
        let approver: Option<String> = conn
            .query_row(
                "SELECT u.name FROM audit_log a JOIN app_user u ON u.id = a.approved_by WHERE a.action = 'sale.refund'",
                [],
                |r| r.get(0),
            )
            .optional()
            .unwrap();
        assert_eq!(approver.as_deref(), Some("Samira"));
        // An approval is used once, for its own action.
        assert!(require(&conn, &cashier, "pos.refund", &args).is_err());
    }

    #[test]
    fn five_bad_pins_lock_the_user() {
        let (conn, token) = fresh();
        let admin = session(&conn, &token).unwrap();
        let id = add_user(&conn, &admin, "Karim", "cashier", "1111");
        for _ in 0..5 {
            assert!(matches!(login_pin(&conn, id, "0000"), Err(Error::User(c)) if c == "bad_credentials"));
        }
        assert!(matches!(login_pin(&conn, id, "1111"), Err(Error::User(c)) if c == "locked"));
    }

    #[test]
    fn last_admin_cannot_be_removed_and_admin_role_is_locked() {
        let (conn, token) = fresh();
        let admin = session(&conn, &token).unwrap();
        let demote = save_user(&conn, &admin, &UserInput {
            id: Some(admin.user_id), name: "Admin".into(), login: Some("admin".into()), password: None, pin: None,
            badge: None, role_id: role_id(&conn, "cashier"), active: true, store_ids: vec![1],
        });
        assert!(matches!(demote, Err(Error::User(c)) if c == "last_admin"));
        let mut perms = HashMap::new();
        perms.insert("admin.users".to_string(), "no".to_string());
        let lock = save_role(&conn, &admin, &RoleInput { id: Some(role_id(&conn, ADMIN)), name: "Admin".into(), permissions: perms });
        assert!(matches!(lock, Err(Error::User(c)) if c == "admin_role_locked"));
    }

    #[test]
    fn audit_log_filters_by_action_user_and_days() {
        let (conn, token) = fresh();
        let admin = session(&conn, &token).unwrap();
        let karim = add_user(&conn, &admin, "Karim", "cashier", "1111");
        crate::db::set_clock(chrono::NaiveDate::from_ymd_opt(2026, 1, 5).and_then(|d| d.and_hms_opt(10, 0, 0)));
        audit(&conn, Some(karim), None, "pos.hold", None, Value::Null, None).unwrap();
        crate::db::set_clock(None);
        let all = |f: AuditFilter| audit_log(&conn, 100, 0, &f).unwrap().as_array().unwrap().len();
        assert_eq!(all(AuditFilter { user_id: Some(karim), ..Default::default() }), 1);
        assert_eq!(all(AuditFilter { action: Some("user".into()), ..Default::default() }), 1);
        let day = |d: &str| Some(d.to_string());
        assert_eq!(all(AuditFilter { from: day("2026-01-05"), to: day("2026-01-05"), ..Default::default() }), 1);
        assert_eq!(all(AuditFilter { from: day("2026-01-06"), to: day("2026-01-06"), ..Default::default() }), 0);
        assert!(audit_log(&conn, 10, 0, &AuditFilter { from: day("05/01/2026"), ..Default::default() }).is_err());
    }

    #[test]
    fn audit_log_is_append_only() {
        let (conn, _) = fresh();
        assert!(conn.execute("DELETE FROM audit_log", []).is_err());
        assert!(conn.execute("UPDATE audit_log SET action = 'x'", []).is_err());
    }

    #[test]
    fn logout_and_deactivation_end_sessions() {
        let (conn, token) = fresh();
        let admin = session(&conn, &token).unwrap();
        let id = add_user(&conn, &admin, "Karim", "cashier", "1111");
        let t = token_of(login_pin(&conn, id, "1111").unwrap());
        save_user(&conn, &admin, &UserInput {
            id: Some(id), name: "Karim".into(), login: None, password: None, pin: None, badge: None,
            role_id: role_id(&conn, "cashier"), active: false, store_ids: vec![1],
        })
        .unwrap();
        assert!(session(&conn, &t).is_err());
        logout(&conn, &admin).unwrap();
        assert!(session(&conn, &token).is_err());
    }
}
