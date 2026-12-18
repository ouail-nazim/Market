// Posts: every PC, browser or phone that uses the shop. A post sends its own id with each call (`_device`);
// with "Contrôle des postes" on, only the posts a manager approved get past the pairing screen.
use crate::api::arg;
use crate::auth::{require, Ctx};
use crate::db::{now, user_err, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const MIGRATION: &str = r#"
CREATE TABLE device (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    kind         TEXT NOT NULL DEFAULT 'till' CHECK (kind IN ('till', 'office', 'phone', 'server')),
    store_id     INTEGER REFERENCES store(id),
    register_id  INTEGER REFERENCES register(id),
    status       TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'revoked')),
    pairing_code TEXT NOT NULL,
    last_seen    TEXT,
    last_ip      TEXT,
    version      TEXT,
    created      TEXT NOT NULL,
    approved_by  INTEGER REFERENCES app_user(id),
    approved     TEXT
);
CREATE INDEX device_register_idx ON device(register_id);
ALTER TABLE auth_session ADD COLUMN device_id TEXT;
ALTER TABLE cash_session ADD COLUMN device_id TEXT;
-- Off on the shops already running; the setup of a new shop turns it on.
INSERT OR IGNORE INTO setting (key, value) VALUES ('device_control', '0'), ('device_auto_accept', '0');
"#;

const KINDS: [&str; 4] = ["till", "office", "phone", "server"];
const ONLINE_SECONDS: i64 = 60;
const MAX_PENDING: i64 = 50;

// Commands a post may send before it is approved: what the pairing screen and the first setup need.
const PAIRING: [&str; 4] = ["device_hello", "setup_status", "setup", "shop_branding"];

#[derive(Clone, Debug, Serialize)]
pub struct Post {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub store_id: Option<i64>,
    pub register_id: Option<i64>,
}

impl Post {
    // An office PC or a phone has no till unless the admin binds it to a register.
    pub fn has_till(&self) -> bool {
        self.register_id.is_some() || matches!(self.kind.as_str(), "till" | "server")
    }
}

struct Row {
    post: Post,
    status: String,
}

fn load(conn: &Connection, id: &str) -> Result<Option<Row>> {
    Ok(conn
        .query_row(
            "SELECT id, name, kind, store_id, register_id, status FROM device WHERE id = ?1",
            [id],
            |r| {
                Ok(Row {
                    post: Post { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, store_id: r.get(3)?, register_id: r.get(4)? },
                    status: r.get(5)?,
                })
            },
        )
        .optional()?)
}

fn setting_on(conn: &Connection, key: &str) -> Result<bool> {
    Ok(conn
        .query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get::<_, String>(0))
        .optional()?
        .is_some_and(|v| v == "1"))
}

fn set_setting(conn: &Connection, key: &str, on: bool) -> Result<()> {
    conn.execute(
        "INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, if on { "1" } else { "0" }],
    )?;
    Ok(())
}

pub fn control_on(conn: &Connection) -> Result<bool> {
    setting_on(conn, "device_control")
}

fn valid_id(id: &str) -> bool {
    (16..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

// The id every call carries; a malformed one counts as none.
pub fn device_id(args: &Value) -> Option<&str> {
    args.get("_device").and_then(Value::as_str).filter(|id| valid_id(id))
}

// Last sign of life, written at most every 15 seconds (or when the address changes).
fn touch(conn: &Connection, id: &str, ip: Option<&str>) -> Result<()> {
    conn.execute(
        "UPDATE device SET last_seen = ?1, last_ip = COALESCE(?2, last_ip)
         WHERE id = ?3 AND (last_seen IS NULL OR last_seen < datetime(?1, '-15 seconds') OR (?2 IS NOT NULL AND last_ip IS NOT ?2))",
        params![now(), ip, id],
    )?;
    Ok(())
}

// The post of a call: Some when approved; None when unknown and the control is off (any device works).
pub fn check(conn: &Connection, cmd: &str, args: &Value, ip: Option<&str>) -> Result<Option<Post>> {
    let row = match device_id(args) {
        Some(id) => {
            let row = load(conn, id)?;
            if row.is_some() {
                touch(conn, id, ip)?;
            }
            row
        }
        None => None,
    };
    if PAIRING.contains(&cmd) {
        return Ok(row.filter(|r| r.status == "approved").map(|r| r.post));
    }
    match row {
        Some(r) if r.status == "approved" => Ok(Some(r.post)),
        // A revoked post stays out even with the control off: the admin chose it.
        Some(r) if r.status == "revoked" => user_err("device_revoked"),
        Some(_) if control_on(conn)? => user_err("device_pending"),
        None if control_on(conn)? => user_err("device_unknown"),
        _ => Ok(None),
    }
}

fn pairing_code() -> Result<String> {
    let mut buf = [0u8; 4];
    getrandom::fill(&mut buf).map_err(|e| crate::db::Error::User(format!("random_error {e}")))?;
    Ok(format!("{:06}", u32::from_le_bytes(buf) % 1_000_000))
}

fn first_store(conn: &Connection) -> Result<Option<i64>> {
    Ok(conn.query_row("SELECT MIN(id) FROM store WHERE active = 1", [], |r| r.get(0))?)
}

fn named(conn: &Connection, sql: &str, id: Option<i64>) -> Result<Value> {
    let Some(id) = id else { return Ok(Value::Null) };
    Ok(conn
        .query_row(sql, [id], |r| r.get::<_, String>(0))
        .optional()?
        .map_or(Value::Null, |name| json!({ "id": id, "name": name })))
}

// What a post shows of itself: the till header, the pairing screen, `me`.
pub fn post_json(conn: &Connection, post: &Option<Post>) -> Result<Value> {
    let Some(p) = post else { return Ok(Value::Null) };
    Ok(json!({
        "id": p.id, "name": p.name, "kind": p.kind, "store_id": p.store_id, "register_id": p.register_id,
        "store": named(conn, "SELECT name FROM store WHERE id = ?1", p.store_id)?,
        "register": named(conn, "SELECT name FROM register WHERE id = ?1", p.register_id)?,
        "has_till": p.has_till(),
    }))
}

#[derive(Deserialize)]
struct Hello {
    device_id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    version: Option<String>,
}

// The first call of every post, then its heartbeat (and the polling of the pairing screen).
// A new post is recorded pending (approved at once with the control off or "accept automatically").
// Name and kind sent by the post count only while it is pending: then the admin's choice wins.
pub fn hello(conn: &Connection, args: &Value, ip: Option<&str>) -> Result<Value> {
    let h: Hello = serde_json::from_value(args.clone()).map_err(|e| crate::db::Error::User(format!("bad_argument {e}")))?;
    if !valid_id(&h.device_id) {
        return user_err("bad_device_id");
    }
    let kind = h.kind.as_deref().filter(|k| KINDS.contains(k));
    let name = h.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(|n| n.chars().take(60).collect::<String>());
    let version = h.version.as_deref().map(|v| v.chars().take(30).collect::<String>());
    let t = now();
    // The desktop app of the server PC calls without the network (no address): a one-PC shop, maybe with no
    // network at all, never waits for a pairing.
    if ip.is_none() && kind == Some("server") {
        local_server(conn, &h.device_id, name.as_deref(), version.as_deref())?;
    }
    match load(conn, &h.device_id)? {
        Some(row) => {
            conn.execute(
                "UPDATE device SET last_seen = ?1, last_ip = COALESCE(?2, last_ip), version = COALESCE(?3, version) WHERE id = ?4",
                params![t, ip, version, h.device_id],
            )?;
            if row.status == "pending" {
                conn.execute(
                    "UPDATE device SET name = COALESCE(?1, name), kind = COALESCE(?2, kind) WHERE id = ?3",
                    params![name, kind, h.device_id],
                )?;
            }
        }
        None => {
            let pending: i64 = conn.query_row("SELECT COUNT(*) FROM device WHERE status = 'pending'", [], |r| r.get(0))?;
            let auto = !control_on(conn)? || setting_on(conn, "device_auto_accept")?;
            if !auto && pending >= MAX_PENDING {
                return user_err("too_many_pending");
            }
            let code = pairing_code()?;
            let name = name.unwrap_or_else(|| format!("Poste {code}"));
            let (status, store) = if auto { ("approved", first_store(conn)?) } else { ("pending", None) };
            conn.execute(
                "INSERT INTO device (id, name, kind, store_id, status, pairing_code, last_seen, last_ip, version, created, approved)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?7, CASE WHEN ?5 = 'approved' THEN ?7 END)",
                params![h.device_id, name, kind.unwrap_or("till"), store, status, code, t, ip, version],
            )?;
            // Posts that just show up while the control is off are not worth a line each.
            if control_on(conn)? {
                let action = if auto { "device.auto_approve" } else { "device.request" };
                crate::auth::audit(conn, None, store, action, Some(h.device_id.clone()),
                                   json!({ "name": name, "kind": kind.unwrap_or("till"), "code": code, "ip": ip }), None)?;
            }
        }
    }
    let (status, code): (String, String) =
        conn.query_row("SELECT status, pairing_code FROM device WHERE id = ?1", [&h.device_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let post = load(conn, &h.device_id)?.map(|r| r.post);
    let mut out = post_json(conn, &post)?;
    out["status"] = json!(status);
    out["pairing_code"] = json!(code);
    out["control"] = json!(control_on(conn)?);
    Ok(out)
}

// The server PC accepted as soon as it starts; with the control on, a new one also becomes the till of the
// first register that no other post uses (Caisse 1 on a new shop).
fn local_server(conn: &Connection, id: &str, name: Option<&str>, version: Option<&str>) -> Result<()> {
    if load(conn, id)?.is_some_and(|r| r.status != "pending") {
        return Ok(());
    }
    let store = first_store(conn)?;
    let register: Option<i64> = if control_on(conn)? {
        conn.query_row(
            "SELECT MIN(r.id) FROM register r WHERE r.store_id IS ?1 AND r.active = 1
               AND NOT EXISTS (SELECT 1 FROM device d WHERE d.register_id = r.id AND d.status = 'approved')",
            [store],
            |r| r.get(0),
        )?
    } else {
        None
    };
    let t = now();
    let name = name.unwrap_or(SERVER_NAME);
    conn.execute(
        "INSERT INTO device (id, name, kind, store_id, register_id, status, pairing_code, last_seen, version, created, approved)
         VALUES (?1, ?2, 'server', ?3, ?4, 'approved', ?5, ?6, ?7, ?6, ?6)
         ON CONFLICT (id) DO UPDATE SET kind = 'server', store_id = ?3, register_id = ?4, status = 'approved', approved = ?6,
             name = CASE WHEN name = 'Poste ' || pairing_code THEN ?2 ELSE name END",
        params![id, name, store, register, pairing_code()?, t, version],
    )?;
    if control_on(conn)? {
        crate::auth::audit(conn, None, store, "device.auto_approve", Some(id.to_string()),
                           json!({ "name": name, "kind": "server", "register_id": register, "local": true }), None)?;
    }
    Ok(())
}

// The first setup turns the control on and approves the PC that made it, as the server and "Caisse 1",
// so a one-PC shop sells at once. Without a device id (an older screen) the control stays off.
pub fn after_setup(conn: &Connection, args: &Value, ip: Option<&str>, token: &str) -> Result<()> {
    let Some(id) = device_id(args) else { return Ok(()) };
    let (user, store): (i64, Option<i64>) =
        conn.query_row("SELECT MIN(id), (SELECT MIN(id) FROM store) FROM app_user", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let register: Option<i64> = conn.query_row("SELECT MIN(id) FROM register WHERE store_id IS ?1", [store], |r| r.get(0))?;
    let t = now();
    let code = pairing_code()?;
    let name = server_name(args);
    // The browser that made the setup said hello first and got a default name ("Poste 797192"): it becomes the server.
    conn.execute(
        "INSERT INTO device (id, name, kind, store_id, register_id, status, pairing_code, last_seen, last_ip, created, approved_by, approved)
         VALUES (?1, ?8, 'server', ?2, ?3, 'approved', ?4, ?5, ?6, ?5, ?7, ?5)
         ON CONFLICT (id) DO UPDATE SET kind = 'server', store_id = ?2, register_id = ?3, status = 'approved', approved_by = ?7, approved = ?5,
             name = CASE WHEN name = 'Poste ' || pairing_code THEN ?8 ELSE name END",
        params![id, store, register, code, t, ip, user, name],
    )?;
    set_setting(conn, "device_control", true)?;
    crate::auth::attach_device(conn, token, id, store)?;
    crate::auth::audit(conn, Some(user), store, "device.approve", Some(id.to_string()),
                       json!({ "name": name, "kind": "server", "register_id": register }), None)
}

// The name of the server post in the language of the setup screen: "Serveur" or "الخادم".
fn server_name(args: &Value) -> String {
    args.get("server_name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty())
        .map_or_else(|| SERVER_NAME.to_string(), |n| n.chars().take(60).collect())
}

pub const SERVER_NAME: &str = "Serveur";

// Posts made before the server was named: a server still called by its default name ("Poste 797192").
pub const MIGRATION_2: &str = "UPDATE device SET name = 'Serveur' WHERE kind = 'server' AND name = 'Poste ' || pairing_code;";

// ---------- administration ----------

pub fn list(conn: &Connection) -> Result<Value> {
    let t = now();
    let mut stmt = conn.prepare(
        "SELECT d.id, d.name, d.kind, d.store_id, s.name, d.register_id, r.name, d.status, d.pairing_code,
                d.last_seen, d.last_ip, d.version, d.created, u.name, d.approved,
                d.last_seen IS NOT NULL AND d.last_seen >= datetime(?1, ?2),
                (SELECT r2.name || ' · ' || u2.name FROM cash_session cs JOIN register r2 ON r2.id = cs.register_id
                 JOIN app_user u2 ON u2.id = cs.user_id WHERE cs.device_id = d.id AND cs.state = 'open' LIMIT 1)
         FROM device d LEFT JOIN store s ON s.id = d.store_id LEFT JOIN register r ON r.id = d.register_id
         LEFT JOIN app_user u ON u.id = d.approved_by
         ORDER BY d.status = 'pending' DESC, d.status = 'revoked', d.name",
    )?;
    let rows = stmt.query_map(params![t, format!("-{ONLINE_SECONDS} seconds")], |r| {
        Ok(json!({
            "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
            "store_id": r.get::<_, Option<i64>>(3)?, "store": r.get::<_, Option<String>>(4)?,
            "register_id": r.get::<_, Option<i64>>(5)?, "register": r.get::<_, Option<String>>(6)?,
            "status": r.get::<_, String>(7)?, "pairing_code": r.get::<_, String>(8)?,
            "last_seen": r.get::<_, Option<String>>(9)?, "last_ip": r.get::<_, Option<String>>(10)?,
            "version": r.get::<_, Option<String>>(11)?, "created": r.get::<_, String>(12)?,
            "approved_by": r.get::<_, Option<String>>(13)?, "approved": r.get::<_, Option<String>>(14)?,
            "online": r.get::<_, bool>(15)?, "open_session": r.get::<_, Option<String>>(16)?,
        }))
    })?;
    let devices: Vec<Value> = rows.collect::<rusqlite::Result<_>>()?;
    Ok(json!({
        "devices": devices,
        "control": control_on(conn)?,
        "auto_accept": setting_on(conn, "device_auto_accept")?,
    }))
}

#[derive(Deserialize)]
pub struct DeviceInput {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub store_id: Option<i64>,
    pub register_id: Option<i64>,
    // A pending (or revoked) post becomes approved.
    #[serde(default)]
    pub approve: bool,
    // Creates this register in the store and binds the post to it.
    #[serde(default)]
    pub new_register: Option<String>,
}

pub fn save(conn: &Connection, ctx: &Ctx, d: &DeviceInput) -> Result<Value> {
    let name = d.name.trim();
    if name.is_empty() {
        return user_err("name_required");
    }
    if !KINDS.contains(&d.kind.as_str()) {
        return user_err("bad_argument kind");
    }
    let Some(row) = load(conn, &d.id)? else { return user_err("not_found") };
    let store = match d.store_id {
        Some(s) => {
            let ok: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM store WHERE id = ?1 AND active = 1)", [s], |r| r.get(0))?;
            if !ok {
                return user_err("unknown_store");
            }
            Some(s)
        }
        None => None,
    };
    let new_register = d.new_register.as_deref().map(str::trim).filter(|n| !n.is_empty());
    if (d.register_id.is_some() || new_register.is_some()) && !matches!(d.kind.as_str(), "till" | "server") {
        return user_err("post_kind_no_register");
    }
    let tx = conn.unchecked_transaction()?;
    let register = match (new_register, d.register_id) {
        (Some(reg_name), _) => {
            let Some(store) = store else { return user_err("store_required") };
            let taken: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM register WHERE store_id = ?1 AND name = ?2)",
                params![store, reg_name],
                |r| r.get(0),
            )?;
            if taken {
                return user_err("name_taken");
            }
            tx.execute("INSERT INTO register (store_id, name) VALUES (?1, ?2)", params![store, reg_name])?;
            let id = tx.last_insert_rowid();
            ctx.audit(&tx, "register.create", id, json!({ "store_id": store, "name": reg_name, "active": true }))?;
            Some(id)
        }
        (None, Some(r)) => {
            let ok: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM register WHERE id = ?1 AND store_id IS ?2 AND active = 1)",
                params![r, store],
                |x| x.get(0),
            )?;
            if !ok {
                return user_err("unknown_register");
            }
            Some(r)
        }
        (None, None) => None,
    };
    let approve = d.approve && row.status != "approved";
    tx.execute(
        "UPDATE device SET name = ?1, kind = ?2, store_id = ?3, register_id = ?4 WHERE id = ?5",
        params![name, d.kind, store, register, d.id],
    )?;
    if approve {
        tx.execute(
            "UPDATE device SET status = 'approved', approved_by = ?1, approved = ?2 WHERE id = ?3",
            params![ctx.user_id, now(), d.id],
        )?;
    }
    ctx.audit(&tx, if approve { "device.approve" } else { "device.update" }, &d.id,
              json!({ "name": name, "kind": d.kind, "store_id": store, "register_id": register }))?;
    tx.commit()?;
    Ok(json!({ "register_id": register }))
}

// The post is logged out at once and goes back to the pairing screen; the admin may approve it again.
pub fn revoke(conn: &Connection, ctx: &Ctx, id: &str) -> Result<()> {
    if ctx.device.as_ref().is_some_and(|p| p.id == id) {
        return user_err("device_is_this_post");
    }
    let Some(row) = load(conn, id)? else { return user_err("not_found") };
    let tx = conn.unchecked_transaction()?;
    tx.execute("UPDATE device SET status = 'revoked' WHERE id = ?1", [id])?;
    tx.execute("DELETE FROM auth_session WHERE device_id = ?1", [id])?;
    ctx.audit(&tx, "device.revoke", id, json!({ "name": row.post.name }))?;
    tx.commit()?;
    Ok(())
}

// Removes the post from the list; if it comes back it asks again like a new one.
pub fn forget(conn: &Connection, ctx: &Ctx, id: &str) -> Result<()> {
    if ctx.device.as_ref().is_some_and(|p| p.id == id) {
        return user_err("device_is_this_post");
    }
    let Some(row) = load(conn, id)? else { return user_err("not_found") };
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM auth_session WHERE device_id = ?1", [id])?;
    tx.execute("DELETE FROM device WHERE id = ?1", [id])?;
    ctx.audit(&tx, "device.forget", id, json!({ "name": row.post.name }))?;
    tx.commit()?;
    Ok(())
}

// Turning the control on from a post that is not approved would lock the shop out: refused.
pub fn save_settings(conn: &Connection, ctx: &Ctx, control: Option<bool>, auto_accept: Option<bool>) -> Result<()> {
    if control == Some(true) && ctx.device.is_none() {
        return user_err("device_control_needs_this_post");
    }
    if let Some(on) = control {
        set_setting(conn, "device_control", on)?;
    }
    if let Some(on) = auto_accept {
        set_setting(conn, "device_auto_accept", on)?;
    }
    ctx.audit(conn, "device.settings", "", json!({ "control": control, "auto_accept": auto_accept }))
}

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    run(conn, ctx, cmd, args).transpose()
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    Ok(Some(match cmd {
        "device_list" => {
            require(conn, ctx, "admin.devices", args)?;
            list(conn)?
        }
        "device_save" => {
            require(conn, ctx, "admin.devices", args)?;
            save(conn, ctx, &arg::<DeviceInput>(args, "device")?)?
        }
        "device_revoke" => {
            require(conn, ctx, "admin.devices", args)?;
            revoke(conn, ctx, &arg::<String>(args, "id")?)?;
            Value::Null
        }
        "device_forget" => {
            require(conn, ctx, "admin.devices", args)?;
            forget(conn, ctx, &arg::<String>(args, "id")?)?;
            Value::Null
        }
        "device_settings" => {
            require(conn, ctx, "admin.settings", args)?;
            save_settings(conn, ctx, arg(args, "control")?, arg(args, "auto_accept")?)?;
            Value::Null
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use crate::api::{dispatch, dispatch_from};
    use rusqlite::Connection;
    use serde_json::{json, Value};

    const SERVER: &str = "server-pc-0000000001";
    const TILL1: &str = "till-one-pc-00000001";
    const TILL3: &str = "till-three-pc-000003";
    const OFFICE: &str = "office-pc-0000000001";

    fn db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        crate::auth::ensure_roles(&conn).unwrap();
        conn
    }

    fn code(r: crate::db::Result<Value>) -> String {
        match r {
            Err(crate::db::Error::User(c)) => c,
            other => panic!("expected an error, got {other:?}"),
        }
    }

    fn call(conn: &Connection, post: &str, token: Option<&str>, cmd: &str, mut args: Value) -> crate::db::Result<Value> {
        if args.is_null() {
            args = json!({});
        }
        args["_device"] = json!(post);
        dispatch_from(conn, token, cmd, &args, Some("192.168.1.20"))
    }

    fn hello(conn: &Connection, post: &str, name: &str, kind: &str) -> Value {
        call(conn, post, None, "device_hello", json!({ "device_id": post, "name": name, "kind": kind, "version": "1.2.0" })).unwrap()
    }

    // A new shop set up from the server PC: the control is on and that PC is the server and "Caisse 1".
    fn new_shop() -> (Connection, String) {
        let conn = db();
        hello(&conn, SERVER, "PC caisse", "server");
        let out = call(&conn, SERVER, None, "setup", json!({ "setup": {
            "company_name": "Test", "store_name": "Magasin", "admin_name": "Admin", "login": "admin",
            "password": "secret123", "pin": "1234" } }))
        .unwrap();
        let admin = out["token"].as_str().unwrap().to_string();
        for (name, role, pin) in [("Karim", 3, "1111"), ("Amina", 3, "4444"), ("Samira", 2, "2222")] {
            call(&conn, SERVER, Some(&admin), "save_user", json!({ "user": {
                "id": null, "name": name, "login": null, "password": null, "pin": pin, "badge": null,
                "role_id": role, "active": true, "store_ids": [1] } }))
            .unwrap();
        }
        (conn, admin)
    }

    fn login(conn: &Connection, post: &str, name: &str, pin: &str) -> crate::db::Result<String> {
        let id: i64 = conn.query_row("SELECT id FROM app_user WHERE name = ?1", [name], |r| r.get(0)).unwrap();
        call(conn, post, None, "login_pin", json!({ "user_id": id, "pin": pin })).map(|v| v["token"].as_str().unwrap().to_string())
    }

    fn approve(conn: &Connection, admin: &str, post: &str, name: &str, kind: &str, register: Value, new_register: Value) -> Value {
        call(conn, SERVER, Some(admin), "device_save", json!({ "device": {
            "id": post, "name": name, "kind": kind, "store_id": 1, "register_id": register, "approve": true,
            "new_register": new_register } }))
        .unwrap()
    }

    #[test]
    fn a_new_post_is_paired_then_approved_with_its_register() {
        let (conn, admin) = new_shop();
        let server = &call(&conn, SERVER, Some(&admin), "me", Value::Null).unwrap()["post"];
        assert_eq!(server["kind"], "server");
        assert_eq!(server["register"]["name"], "Caisse 1");

        let first = hello(&conn, TILL3, "PC entrée", "till");
        assert_eq!(first["status"], "pending");
        let pairing = first["pairing_code"].as_str().unwrap().to_string();
        assert_eq!(pairing.len(), 6);
        // Before the approval: only the pairing screen works.
        assert_eq!(code(call(&conn, TILL3, None, "login_users", Value::Null)), "device_pending");
        assert_eq!(code(login(&conn, TILL3, "Karim", "1111").map(Value::from)), "device_pending");
        assert!(call(&conn, TILL3, None, "shop_branding", Value::Null).is_ok());
        // The name typed on the pairing screen counts while pending.
        assert_eq!(hello(&conn, TILL3, "Caisse 3 – PC entrée", "till")["pairing_code"], pairing.as_str());

        let list = call(&conn, SERVER, Some(&admin), "device_list", Value::Null).unwrap();
        let row = list["devices"].as_array().unwrap().iter().find(|d| d["id"] == TILL3).unwrap().clone();
        assert_eq!((row["status"].as_str(), row["name"].as_str(), row["online"].as_bool()), (Some("pending"), Some("Caisse 3 – PC entrée"), Some(true)));
        assert_eq!(row["last_ip"], "192.168.1.20");
        assert_eq!(row["version"], "1.2.0");

        let saved = approve(&conn, &admin, TILL3, "Caisse 3 – PC entrée", "till", Value::Null, json!("Caisse 3"));
        let reg3 = saved["register_id"].as_i64().unwrap();
        let after = hello(&conn, TILL3, "ignored now", "office");
        assert_eq!(after["status"], "approved");
        assert_eq!(after["register"]["name"], "Caisse 3");
        assert_eq!(after["name"], "Caisse 3 – PC entrée", "the admin's name wins once approved");
        assert_eq!(after["kind"], "till");

        let karim = login(&conn, TILL3, "Karim", "1111").unwrap();
        let bound: Option<String> =
            conn.query_row("SELECT device_id FROM auth_session WHERE user_id = (SELECT id FROM app_user WHERE name = 'Karim')", [], |r| r.get(0)).unwrap();
        assert_eq!(bound.as_deref(), Some(TILL3));
        // The register the till asks for does not matter: the post opens its own.
        call(&conn, TILL3, Some(&karim), "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        let state = call(&conn, TILL3, Some(&karim), "till_state", Value::Null).unwrap();
        assert_eq!(state["session"]["register_id"], reg3);
        assert_eq!(state["session"]["post_name"], "Caisse 3 – PC entrée");
        assert_eq!(state["post"]["register"]["name"], "Caisse 3");
        let regs = call(&conn, SERVER, Some(&admin), "list_registers", Value::Null).unwrap();
        assert_eq!(regs.as_array().unwrap().iter().find(|r| r["id"] == reg3).unwrap()["posts"], json!(["Caisse 3 – PC entrée"]));

        let audited: i64 = conn
            .query_row("SELECT COUNT(*) FROM audit_log WHERE action IN ('device.request', 'device.approve') AND target = ?1", [TILL3], |r| r.get(0))
            .unwrap();
        assert_eq!(audited, 2);
    }

    #[test]
    fn a_register_is_open_on_one_post_only() {
        let (conn, admin) = new_shop();
        hello(&conn, TILL1, "Caisse 1 – PC", "till");
        approve(&conn, &admin, TILL1, "Caisse 1 – PC", "till", json!(1), Value::Null);
        hello(&conn, TILL3, "PC libre", "till");
        approve(&conn, &admin, TILL3, "PC libre", "till", Value::Null, Value::Null);

        let karim = login(&conn, TILL1, "Karim", "1111").unwrap();
        call(&conn, TILL1, Some(&karim), "session_open", json!({ "counts": [] })).unwrap();
        // Another cashier on a post without register: the register is busy on "Caisse 1 – PC".
        let amina = login(&conn, TILL3, "Amina", "4444").unwrap();
        assert_eq!(code(call(&conn, TILL3, Some(&amina), "session_open", json!({ "register_id": 1, "counts": [] }))),
                   "register_busy_on:Caisse 1 – PC");
        let state = call(&conn, TILL3, Some(&amina), "till_state", Value::Null).unwrap();
        assert_eq!(state["registers"][0]["open_on"], "Caisse 1 – PC");
        // Taking it over keeps its rules: in use, a cashier needs a manager.
        assert_eq!(code(call(&conn, TILL3, Some(&amina), "session_take_over", json!({ "register_id": 1, "counts": [] }))),
                   "approval_required:cash.take_over_active");

        // The same cashier on another post cannot sell on that session; closing it from there works.
        let karim_elsewhere = login(&conn, TILL3, "Karim", "1111").unwrap();
        assert_eq!(code(call(&conn, TILL3, Some(&karim_elsewhere), "x_report", Value::Null)), "session_on_other_post:Caisse 1 – PC");
        assert!(call(&conn, TILL1, Some(&karim), "x_report", Value::Null).is_ok());
        call(&conn, TILL3, Some(&karim_elsewhere), "session_close", json!({ "counts": [] })).unwrap();

        // An office post has no till.
        hello(&conn, OFFICE, "Bureau", "office");
        approve(&conn, &admin, OFFICE, "Bureau", "office", Value::Null, Value::Null);
        let samira = login(&conn, OFFICE, "Samira", "2222").unwrap();
        assert_eq!(code(call(&conn, OFFICE, Some(&samira), "session_open", json!({ "register_id": 1, "counts": [] }))), "no_till_on_post");
        assert_eq!(call(&conn, OFFICE, Some(&samira), "me", Value::Null).unwrap()["post"]["has_till"], false);
        assert_eq!(code(call(&conn, SERVER, Some(&admin), "device_save", json!({ "device": {
            "id": OFFICE, "name": "Bureau", "kind": "office", "store_id": 1, "register_id": 1 } }))), "post_kind_no_register");
    }

    #[test]
    fn a_session_opened_before_the_binding_is_closed_not_sold_on() {
        let (conn, admin) = new_shop();
        hello(&conn, TILL3, "PC entrée", "till");
        approve(&conn, &admin, TILL3, "PC entrée", "till", Value::Null, Value::Null);
        let karim = login(&conn, TILL3, "Karim", "1111").unwrap();
        call(&conn, TILL3, Some(&karim), "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        conn.execute("UPDATE cash_session SET device_id = NULL", []).unwrap();
        // Then the admin binds the post to a new register: the old session stays Caisse 1's.
        approve(&conn, &admin, TILL3, "PC entrée", "till", Value::Null, json!("Caisse 3"));
        let state = call(&conn, TILL3, Some(&karim), "till_state", Value::Null).unwrap();
        assert!(state["session"]["post_id"].is_null(), "not claimed by a post bound elsewhere");
        assert_eq!(code(call(&conn, TILL3, Some(&karim), "x_report", Value::Null)), "session_on_other_register:Caisse 1");
        call(&conn, TILL3, Some(&karim), "session_close", json!({ "counts": [] })).unwrap();
        let opened = call(&conn, TILL3, Some(&karim), "session_open", json!({ "counts": [] }));
        assert!(opened.is_ok(), "{opened:?}");
    }

    #[test]
    fn a_revoked_post_is_logged_out_and_refused() {
        let (conn, admin) = new_shop();
        hello(&conn, TILL3, "PC entrée", "till");
        approve(&conn, &admin, TILL3, "PC entrée", "till", json!(1), Value::Null);
        let karim = login(&conn, TILL3, "Karim", "1111").unwrap();
        assert!(call(&conn, TILL3, Some(&karim), "me", Value::Null).is_ok());

        // Not the post the admin works on.
        assert_eq!(code(call(&conn, SERVER, Some(&admin), "device_revoke", json!({ "id": SERVER }))), "device_is_this_post");
        // A cashier may not manage posts; a manager may.
        assert_eq!(code(call(&conn, TILL3, Some(&karim), "device_revoke", json!({ "id": TILL3 }))), "forbidden");
        let samira = login(&conn, SERVER, "Samira", "2222").unwrap();
        call(&conn, SERVER, Some(&samira), "device_revoke", json!({ "id": TILL3 })).unwrap();

        assert_eq!(code(call(&conn, TILL3, Some(&karim), "me", Value::Null)), "device_revoked");
        assert_eq!(code(login(&conn, TILL3, "Karim", "1111").map(Value::from)), "device_revoked");
        let sessions: i64 = conn.query_row("SELECT COUNT(*) FROM auth_session WHERE device_id = ?1", [TILL3], |r| r.get(0)).unwrap();
        assert_eq!(sessions, 0);
        assert_eq!(hello(&conn, TILL3, "PC entrée", "till")["status"], "revoked");
        let logged: i64 = conn.query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'device.revoke'", [], |r| r.get(0)).unwrap();
        assert_eq!(logged, 1);

        // Accepted again, then forgotten: it comes back as a new request.
        approve(&conn, &admin, TILL3, "PC entrée", "till", json!(1), Value::Null);
        assert!(login(&conn, TILL3, "Karim", "1111").is_ok());
        call(&conn, SERVER, Some(&admin), "device_forget", json!({ "id": TILL3 })).unwrap();
        assert_eq!(code(call(&conn, TILL3, None, "login_users", Value::Null)), "device_unknown");
        assert_eq!(hello(&conn, TILL3, "PC entrée", "till")["status"], "pending");
        // Without any post id, nothing passes either.
        assert_eq!(code(dispatch(&conn, Some(&admin), "me", &Value::Null)), "device_unknown");
    }

    #[test]
    fn auto_accept_lets_new_posts_in_at_once() {
        let (conn, admin) = new_shop();
        let karim = login(&conn, SERVER, "Karim", "1111").unwrap();
        assert_eq!(code(call(&conn, SERVER, Some(&karim), "device_settings", json!({ "auto_accept": true }))), "forbidden");
        call(&conn, SERVER, Some(&admin), "device_settings", json!({ "auto_accept": true })).unwrap();
        let h = hello(&conn, TILL3, "PC entrée", "till");
        assert_eq!(h["status"], "approved");
        assert_eq!(h["store"]["id"], 1);
        assert!(h["register"].is_null(), "bound to a register by the admin later");
        assert!(login(&conn, TILL3, "Karim", "1111").is_ok());
        let logged: i64 = conn.query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'device.auto_approve'", [], |r| r.get(0)).unwrap();
        assert_eq!(logged, 1);
    }

    #[test]
    fn the_server_pc_sells_without_network_or_pairing() {
        // A one-PC shop: the server PC was reinstalled (new id) on a shop with the control on.
        let (conn, _) = new_shop();
        let alone = "server-reinstalled-0001";
        let h = crate::api::dispatch(&conn, None, "device_hello",
                                     &json!({ "device_id": alone, "name": "PC caisse", "kind": "server", "_device": alone })).unwrap();
        assert_eq!(h["status"], "approved");
        // Caisse 1 is the old server post's: the reinstalled PC gets no register, but keeps a till.
        assert!(h["register"].is_null());
        assert_eq!(h["has_till"], true);
        // Through the network, "server" is only a wish: it waits for the admin like any post.
        assert_eq!(hello(&conn, "fake-server-from-lan-1", "Serveur", "server")["status"], "pending");

        // Old post forgotten: the next start binds the PC to the free Caisse 1.
        conn.execute("DELETE FROM device WHERE id = ?1", [SERVER]).unwrap();
        let again = "server-reinstalled-0002";
        let h = crate::api::dispatch(&conn, None, "device_hello",
                                     &json!({ "device_id": again, "kind": "server", "_device": again })).unwrap();
        assert_eq!(h["register"]["name"], "Caisse 1");
    }

    #[test]
    fn an_existing_shop_keeps_working_with_the_control_off() {
        // A shop set up before the posts: no device in the setup, so the control stays off.
        let conn = db();
        let out = crate::auth::setup(&conn, &crate::auth::SetupInput {
            company_name: "Ancien".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        let admin = out["token"].as_str().unwrap().to_string();
        assert!(!super::control_on(&conn).unwrap());
        // Older screens (no post id) and unknown posts work as before.
        assert!(dispatch(&conn, Some(&admin), "me", &Value::Null).unwrap()["post"].is_null());
        assert!(call(&conn, TILL3, Some(&admin), "till_state", Value::Null).is_ok());
        // A post saying hello is recorded, already accepted, and keeps choosing its register.
        let h = hello(&conn, TILL3, "PC entrée", "till");
        assert_eq!(h["status"], "approved");
        assert!(h["register"].is_null());
        let state = call(&conn, TILL3, Some(&admin), "till_state", Value::Null).unwrap();
        assert_eq!(state["post"]["has_till"], true);
        assert_eq!(state["registers"].as_array().unwrap().len(), 1);
        // A revoked post stays out, control or not.
        call(&conn, SERVER, Some(&admin), "device_revoke", json!({ "id": TILL3 })).unwrap();
        assert_eq!(code(call(&conn, TILL3, Some(&admin), "me", Value::Null)), "device_revoked");
        // The control is turned on only from an accepted post.
        assert_eq!(code(call(&conn, OFFICE, Some(&admin), "device_settings", json!({ "control": true }))), "device_control_needs_this_post");
        hello(&conn, SERVER, "Serveur", "server");
        call(&conn, SERVER, Some(&admin), "device_settings", json!({ "control": true })).unwrap();
        assert_eq!(code(call(&conn, OFFICE, None, "login_users", Value::Null)), "device_unknown");
        assert_eq!(hello(&conn, OFFICE, "Bureau", "office")["status"], "pending");
    }

    // One PC in a browser: its first hello has no name ("Poste 797192"); the setup makes it the server, named
    // in the language of the setup screen. A name chosen by the admin is never changed.
    #[test]
    fn setup_names_the_single_post_server() {
        let conn = db();
        let h = call(&conn, SERVER, None, "device_hello", json!({ "device_id": SERVER, "kind": "till" })).unwrap();
        assert_eq!(h["name"], format!("Poste {}", h["pairing_code"].as_str().unwrap()));
        let out = call(&conn, SERVER, None, "setup", json!({ "server_name": "الخادم", "setup": {
            "company_name": "Test", "store_name": "Magasin", "admin_name": "Admin", "login": "admin",
            "password": "secret123", "pin": "1234" } }))
        .unwrap();
        let admin = out["token"].as_str().unwrap();
        let me = call(&conn, SERVER, Some(admin), "me", Value::Null).unwrap();
        assert_eq!((me["post"]["name"].as_str(), me["post"]["kind"].as_str()), (Some("الخادم"), Some("server")));

        // A database made before: its server still has the default name; a renamed post keeps its name.
        let old = db();
        old.execute_batch("INSERT INTO device (id, name, kind, status, pairing_code, last_seen, created)
                           VALUES ('a', 'Poste 123456', 'server', 'approved', '123456', 'x', 'x'),
                                  ('b', 'Caisse du fond', 'server', 'approved', '654321', 'x', 'x'),
                                  ('c', 'Poste 111111', 'till', 'approved', '111111', 'x', 'x');").unwrap();
        old.execute_batch(super::MIGRATION_2).unwrap();
        let names: Vec<String> = old.prepare("SELECT name FROM device ORDER BY id").unwrap()
            .query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(names, ["Serveur", "Caisse du fond", "Poste 111111"]);
    }
}
