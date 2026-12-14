// After-sales service and repairs: a device left by a customer, followed from reception to hand-back.
// Parts come out of stock with moves (reason 'repair'); money is a deposit, then the rest at hand-back.
// Cash goes into the drawer of an open till as a cash movement, like supplier payments take it out.
use crate::api::arg;
use crate::auth::{require, require_any, Ctx};
use crate::db::{now, user_err, Error, Result};
use crate::stock::{check_date, clean, one, rows, session_store, today, Move};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

pub const MIGRATION: &str = r#"
CREATE TABLE sav_ticket (
    id             INTEGER PRIMARY KEY,
    store_id       INTEGER NOT NULL REFERENCES store(id),
    created        TEXT NOT NULL,
    created_by     INTEGER REFERENCES app_user(id),
    customer_id    INTEGER REFERENCES customer(id),
    customer_name  TEXT,
    customer_phone TEXT,
    device         TEXT,
    imei           TEXT,
    serial_id      INTEGER REFERENCES serial(id),
    warranty       INTEGER NOT NULL DEFAULT 0,
    problem        TEXT NOT NULL,
    accessories    TEXT NOT NULL DEFAULT '[]',
    condition      TEXT,
    unlock_code    TEXT,
    estimate       INTEGER NOT NULL DEFAULT 0 CHECK (estimate >= 0),
    promised       TEXT,
    technician_id  INTEGER REFERENCES app_user(id),
    state          TEXT NOT NULL DEFAULT 'received'
                   CHECK (state IN ('received', 'diagnosis', 'quote_sent', 'repairing', 'ready', 'delivered',
                                    'cancelled', 'unrepairable')),
    diagnosis      TEXT,
    labour         INTEGER NOT NULL DEFAULT 0 CHECK (labour >= 0),
    supplier       TEXT,
    supplier_sent  TEXT,
    supplier_back  TEXT,
    closed         TEXT,
    closed_by      INTEGER REFERENCES app_user(id),
    note           TEXT
);
CREATE INDEX sav_ticket_store_idx ON sav_ticket(store_id, state);
CREATE INDEX sav_ticket_serial_idx ON sav_ticket(serial_id);

-- The timeline of a ticket: every change of state, part, payment, with who and when.
CREATE TABLE sav_event (
    id        INTEGER PRIMARY KEY,
    ticket_id INTEGER NOT NULL REFERENCES sav_ticket(id),
    date      TEXT NOT NULL,
    user_id   INTEGER REFERENCES app_user(id),
    kind      TEXT NOT NULL,
    state     TEXT,
    amount    INTEGER,
    note      TEXT
);
CREATE INDEX sav_event_ticket_idx ON sav_event(ticket_id);

CREATE TABLE sav_part (
    id         INTEGER PRIMARY KEY,
    ticket_id  INTEGER NOT NULL REFERENCES sav_ticket(id),
    product_id INTEGER NOT NULL REFERENCES product(id),
    qty        REAL NOT NULL CHECK (qty > 0),
    unit_price INTEGER NOT NULL CHECK (unit_price >= 0),
    unit_cost  INTEGER NOT NULL DEFAULT 0,
    date       TEXT NOT NULL,
    user_id    INTEGER REFERENCES app_user(id)
);
CREATE INDEX sav_part_ticket_idx ON sav_part(ticket_id);

-- Money received (deposit, rest at hand-back) or given back (refund, negative amount).
CREATE TABLE sav_payment (
    id         INTEGER PRIMARY KEY,
    ticket_id  INTEGER NOT NULL REFERENCES sav_ticket(id),
    date       TEXT NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('deposit', 'final', 'refund')),
    method     TEXT NOT NULL CHECK (method IN ('cash', 'card', 'edahabia', 'baridimob')),
    amount     INTEGER NOT NULL CHECK (amount <> 0),
    session_id INTEGER REFERENCES cash_session(id),
    user_id    INTEGER REFERENCES app_user(id)
);
CREATE INDEX sav_payment_ticket_idx ON sav_payment(ticket_id);
CREATE INDEX sav_payment_date_idx ON sav_payment(date);
"#;

pub const STATES: [&str; 8] =
    ["received", "diagnosis", "quote_sent", "repairing", "ready", "delivered", "cancelled", "unrepairable"];
pub const METHODS: [&str; 4] = ["cash", "card", "edahabia", "baridimob"];
const OPEN: &str = "('received', 'diagnosis', 'quote_sent', 'repairing', 'ready', 'unrepairable')";
const WORKING: &str = "('received', 'diagnosis', 'quote_sent', 'repairing')";

// The changes a user may make by hand; 'delivered' only through `deliver` (it settles the money).
fn can_move(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("received", "diagnosis" | "quote_sent" | "repairing" | "cancelled" | "unrepairable")
            | ("diagnosis", "received" | "quote_sent" | "repairing" | "cancelled" | "unrepairable")
            | ("quote_sent", "diagnosis" | "repairing" | "cancelled" | "unrepairable")
            | ("repairing", "quote_sent" | "ready" | "unrepairable")
            | ("ready", "repairing")
            | ("unrepairable", "diagnosis" | "repairing")
    )
}

fn closed(state: &str) -> bool {
    state == "delivered" || state == "cancelled"
}

// ---------- ticket ----------

#[derive(Deserialize, Default)]
pub struct TicketInput {
    pub id: Option<i64>,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    pub device: Option<String>,
    pub imei: Option<String>,
    #[serde(default)]
    pub problem: String,
    #[serde(default)]
    pub accessories: Vec<String>,
    pub condition: Option<String>,
    // None keeps the stored code (the screen never gets it back without the right).
    pub unlock_code: Option<String>,
    #[serde(default)]
    pub estimate: i64,
    pub promised: Option<String>,
    pub technician_id: Option<i64>,
    pub diagnosis: Option<String>,
    #[serde(default)]
    pub labour: i64,
    // None: under warranty when the IMEI is a serial sold by the shop and still covered.
    pub warranty: Option<bool>,
    pub note: Option<String>,
}

// The serial behind an IMEI: (serial id, still under warranty today).
fn find_serial(conn: &Connection, code: &str) -> Result<Option<(i64, bool)>> {
    Ok(conn
        .query_row(
            "SELECT id, state = 'sold' AND warranty_until IS NOT NULL AND warranty_until >= ?2 FROM serial WHERE code = ?1",
            params![code, today()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn state_of(conn: &Connection, id: i64, store_id: i64) -> Result<String> {
    conn.query_row("SELECT state FROM sav_ticket WHERE id = ?1 AND store_id = ?2", params![id, store_id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Error::User("not_found".into()))
}

fn event(conn: &Connection, ticket: i64, user: i64, kind: &str, state: Option<&str>, amount: Option<i64>, note: Option<&str>) -> Result<()> {
    conn.execute(
        "INSERT INTO sav_event (ticket_id, date, user_id, kind, state, amount, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![ticket, now(), user, kind, state, amount, note],
    )?;
    Ok(())
}

pub fn save(conn: &Connection, ctx: &Ctx, t: &TicketInput) -> Result<i64> {
    let store_id = session_store(ctx.store_id)?;
    let problem = t.problem.trim();
    if problem.is_empty() {
        return user_err("sav_problem_required");
    }
    let (name, phone) = (clean(&t.customer_name), clean(&t.customer_phone));
    match t.customer_id {
        Some(c) => {
            let found: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM customer WHERE id = ?1)", [c], |r| r.get(0))?;
            if !found {
                return user_err("unknown_customer");
            }
        }
        None if name.is_none() || phone.is_none() => return user_err("sav_customer_required"),
        None => {}
    }
    let imei = match clean(&t.imei) {
        Some(c) => Some(crate::serial::clean_code(&c)?),
        None => None,
    };
    let device = clean(&t.device);
    if device.is_none() && imei.is_none() {
        return user_err("sav_device_required");
    }
    if t.estimate < 0 || t.labour < 0 {
        return user_err("bad_amount");
    }
    let promised = clean(&t.promised);
    check_date(&promised)?;
    if let Some(u) = t.technician_id {
        let found: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM app_user WHERE id = ?1 AND active = 1)", [u], |r| r.get(0))?;
        if !found {
            return user_err("unknown_user");
        }
    }
    let serial = match &imei {
        Some(c) => find_serial(conn, c)?,
        None => None,
    };
    let warranty = t.warranty.unwrap_or(serial.is_some_and(|s| s.1));
    let accessories = json!(t.accessories.iter().map(|a| a.trim()).filter(|a| !a.is_empty()).collect::<Vec<_>>()).to_string();
    let unlock = t.unlock_code.as_deref().map(str::trim);
    let tx = conn.unchecked_transaction()?;
    let id = match t.id {
        None => {
            tx.execute(
                "INSERT INTO sav_ticket (store_id, created, created_by, customer_id, customer_name, customer_phone, device, imei,
                    serial_id, warranty, problem, accessories, condition, unlock_code, estimate, promised, technician_id,
                    diagnosis, labour, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
                params![store_id, now(), ctx.user_id, t.customer_id, name, phone, device, imei, serial.map(|s| s.0), warranty,
                        problem, accessories, clean(&t.condition), unlock.filter(|u| !u.is_empty()), t.estimate, promised,
                        t.technician_id, clean(&t.diagnosis), t.labour, clean(&t.note)],
            )?;
            let id = tx.last_insert_rowid();
            event(&tx, id, ctx.user_id, "created", Some("received"), None, None)?;
            id
        }
        Some(id) => {
            if closed(&state_of(&tx, id, store_id)?) {
                return user_err("sav_closed");
            }
            tx.execute(
                "UPDATE sav_ticket SET customer_id = ?2, customer_name = ?3, customer_phone = ?4, device = ?5, imei = ?6,
                    serial_id = ?7, warranty = ?8, problem = ?9, accessories = ?10, condition = ?11,
                    unlock_code = CASE WHEN ?12 IS NULL THEN unlock_code WHEN ?12 = '' THEN NULL ELSE ?12 END,
                    estimate = ?13, promised = ?14, technician_id = ?15, diagnosis = ?16, labour = ?17, note = ?18
                 WHERE id = ?1",
                params![id, t.customer_id, name, phone, device, imei, serial.map(|s| s.0), warranty, problem, accessories,
                        clean(&t.condition), unlock, t.estimate, promised, t.technician_id, clean(&t.diagnosis), t.labour,
                        clean(&t.note)],
            )?;
            event(&tx, id, ctx.user_id, "updated", None, None, None)?;
            id
        }
    };
    tx.commit()?;
    Ok(id)
}

// What the customer pays: nothing under warranty, otherwise labour and parts. Paid: deposits and payments, less refunds.
fn money_of(conn: &Connection, id: i64) -> Result<(i64, i64)> {
    Ok(conn.query_row(
        "SELECT CASE WHEN t.warranty = 1 THEN 0 ELSE t.labour
                    + COALESCE((SELECT CAST(ROUND(SUM(p.qty * p.unit_price)) AS INTEGER) FROM sav_part p WHERE p.ticket_id = t.id), 0) END,
                COALESCE((SELECT SUM(amount) FROM sav_payment WHERE ticket_id = t.id), 0)
         FROM sav_ticket t WHERE t.id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

const COLS: &str = "t.id, printf('SAV-%05d', t.id) AS number, t.created, t.customer_id,
        COALESCE(c.name, t.customer_name) AS customer_name, COALESCE(c.phone, t.customer_phone) AS customer_phone,
        t.device, t.imei, t.serial_id, t.warranty, t.problem, t.state, t.promised, t.technician_id, tech.name AS technician,
        t.estimate, t.labour, t.closed,
        t.state IN ('received', 'diagnosis', 'quote_sent', 'repairing') AND t.promised IS NOT NULL AND t.promised < ?1 AS late,
        CASE WHEN t.warranty = 1 THEN 0 ELSE t.labour
            + COALESCE((SELECT CAST(ROUND(SUM(p.qty * p.unit_price)) AS INTEGER) FROM sav_part p WHERE p.ticket_id = t.id), 0) END AS charge,
        COALESCE((SELECT SUM(amount) FROM sav_payment WHERE ticket_id = t.id), 0) AS paid
    FROM sav_ticket t LEFT JOIN customer c ON c.id = t.customer_id LEFT JOIN app_user tech ON tech.id = t.technician_id";

#[derive(Deserialize, Default)]
pub struct Filter {
    #[serde(default)]
    pub query: String,
    // '' all, 'open', or one state.
    #[serde(default)]
    pub state: String,
    pub technician_id: Option<i64>,
    #[serde(default)]
    pub late: bool,
}

pub fn list(conn: &Connection, store_id: i64, f: &Filter) -> Result<Vec<Value>> {
    if !f.state.is_empty() && f.state != "open" && !STATES.contains(&f.state.as_str()) {
        return user_err("bad_state");
    }
    let q = f.query.trim();
    let code = q.split_whitespace().collect::<String>().to_uppercase();
    let number: Option<i64> = code.trim_start_matches("SAV-").trim_start_matches('0').parse().ok();
    rows(
        conn,
        &format!(
            "SELECT {COLS} WHERE t.store_id = ?2
               AND (?3 = '' OR COALESCE(c.name, t.customer_name) LIKE ?4 OR COALESCE(c.phone, t.customer_phone) LIKE ?4
                    OR t.device LIKE ?4 OR t.imei LIKE '%' || ?5 || '%' OR t.id IS ?6)
               AND (?7 = '' OR (?7 = 'open' AND t.state IN {OPEN}) OR t.state = ?7)
               AND (?8 IS NULL OR t.technician_id = ?8)
               AND (?9 = 0 OR (t.state IN {WORKING} AND t.promised < ?1))
             ORDER BY t.id DESC LIMIT 500"
        ),
        params![today(), store_id, q, format!("%{q}%"), code, number, f.state, f.technician_id, f.late],
    )
}

pub fn kpis(conn: &Connection, store_id: i64) -> Result<Value> {
    let month = format!("{}-01", &today()[..7]);
    one(
        conn,
        &format!(
            "SELECT (SELECT COUNT(*) FROM sav_ticket WHERE store_id = ?1 AND state IN {OPEN}) AS open,
                    (SELECT COUNT(*) FROM sav_ticket WHERE store_id = ?1 AND state IN {WORKING} AND promised < ?2) AS late,
                    (SELECT COUNT(*) FROM sav_ticket WHERE store_id = ?1 AND state = 'ready') AS ready,
                    (SELECT COALESCE(SUM(p.amount), 0) FROM sav_payment p JOIN sav_ticket t ON t.id = p.ticket_id
                     WHERE t.store_id = ?1 AND p.date >= ?3) AS revenue"
        ),
        params![store_id, today(), month],
    )
}

pub fn get(conn: &Connection, ctx: &Ctx, id: i64) -> Result<Value> {
    let store_id = session_store(ctx.store_id)?;
    let mut out = one(conn, &format!("SELECT {COLS} WHERE t.id = ?2 AND t.store_id = ?3"), params![today(), id, store_id])?;
    let extra = one(
        conn,
        "SELECT t.accessories, t.condition, t.unlock_code IS NOT NULL AS has_unlock_code, t.diagnosis, t.supplier,
                t.supplier_sent, t.supplier_back, t.note, u.name AS created_by, cl.name AS closed_by,
                p.name AS product, s.sold_at, s.warranty_until, s.state AS serial_state
         FROM sav_ticket t LEFT JOIN app_user u ON u.id = t.created_by LEFT JOIN app_user cl ON cl.id = t.closed_by
         LEFT JOIN serial s ON s.id = t.serial_id LEFT JOIN product p ON p.id = s.product_id WHERE t.id = ?1",
        [id],
    )?;
    let obj = out.as_object_mut().unwrap();
    for (k, v) in extra.as_object().unwrap() {
        obj.insert(k.clone(), v.clone());
    }
    let acc: Vec<String> = serde_json::from_str(extra["accessories"].as_str().unwrap_or("[]")).unwrap_or_default();
    out["accessories"] = json!(acc);
    out["parts"] = json!(rows(
        conn,
        "SELECT sp.id, sp.product_id, p.name, p.name_ar, sp.qty, sp.unit_price, CAST(ROUND(sp.qty * sp.unit_price) AS INTEGER) AS total, sp.date
         FROM sav_part sp JOIN product p ON p.id = sp.product_id WHERE sp.ticket_id = ?1 ORDER BY sp.id",
        [id],
    )?);
    out["payments"] = json!(rows(
        conn,
        "SELECT p.id, p.date, p.kind, p.method, p.amount, p.session_id, r.name AS register, u.name AS user_name
         FROM sav_payment p LEFT JOIN cash_session cs ON cs.id = p.session_id LEFT JOIN register r ON r.id = cs.register_id
         LEFT JOIN app_user u ON u.id = p.user_id WHERE p.ticket_id = ?1 ORDER BY p.id",
        [id],
    )?);
    out["events"] = json!(rows(
        conn,
        "SELECT e.id, e.date, e.kind, e.state, e.amount, e.note, u.name AS user_name
         FROM sav_event e LEFT JOIN app_user u ON u.id = e.user_id WHERE e.ticket_id = ?1 ORDER BY e.id",
        [id],
    )?);
    Ok(out)
}

pub fn unlock_code(conn: &Connection, ctx: &Ctx, id: i64) -> Result<Option<String>> {
    state_of(conn, id, session_store(ctx.store_id)?)?;
    Ok(conn.query_row("SELECT unlock_code FROM sav_ticket WHERE id = ?1", [id], |r| r.get(0))?)
}

// ---------- device look-up ----------

// A device sold by the shop: what it is, when it was sold, to whom, and until when it is covered.
pub fn device(conn: &Connection, code: &str) -> Result<Value> {
    let code = crate::serial::clean_code(code)?;
    let found = rows(
        conn,
        "SELECT s.id AS serial_id, s.code, p.name AS product, s.state, s.sold_at, s.warranty_until,
                s.state = 'sold' AND s.warranty_until IS NOT NULL AND s.warranty_until >= ?2 AS under_warranty,
                s.customer_id, c.name AS customer_name, c.phone AS customer_phone,
                (SELECT COUNT(*) FROM sav_ticket t WHERE t.serial_id = s.id) AS tickets
         FROM serial s JOIN product p ON p.id = s.product_id LEFT JOIN customer c ON c.id = s.customer_id WHERE s.code = ?1",
        params![code, today()],
    )?;
    Ok(found.into_iter().next().unwrap_or(Value::Null))
}

// ---------- state ----------

// The drawer that gets (or gives) the cash: an open till of the store, or none (the safe, or not cash).
fn till(conn: &Connection, ctx: &Ctx, method: &str, session: Option<i64>) -> Result<Option<i64>> {
    if !METHODS.contains(&method) {
        return user_err("bad_payment");
    }
    let store_id = session_store(ctx.store_id)?;
    match session {
        Some(_) if method != "cash" => user_err("bad_payment"),
        Some(s) => conn
            .query_row("SELECT id FROM cash_session WHERE id = ?1 AND state = 'open' AND store_id = ?2", params![s, store_id], |r| r.get(0))
            .optional()?
            .map_or_else(|| user_err("till_closed"), |id| Ok(Some(id))),
        None => Ok(None),
    }
}

fn till_reason(conn: &Connection, kind: &str, ticket: i64, payment: i64) -> Result<String> {
    let lang: Option<String> = conn.query_row("SELECT value FROM setting WHERE key = 'shop_language'", [], |r| r.get(0)).optional()?;
    let head = match (lang.as_deref() == Some("ar"), kind) {
        (false, "deposit") => "Acompte réparation",
        (false, "refund") => "Remboursement réparation",
        (false, _) => "Réparation",
        (true, "deposit") => "عربون تصليح",
        (true, "refund") => "استرجاع عربون تصليح",
        (true, _) => "تصليح",
    };
    Ok(format!("{head} SAV-{ticket:05} (R-{payment})"))
}

// amount > 0 received, < 0 given back. Cash moves in (or out of) the drawer of the till found by `till`.
fn pay(conn: &Connection, ctx: &Ctx, id: i64, kind: &str, amount: i64, method: &str, session: Option<i64>) -> Result<i64> {
    let session = till(conn, ctx, method, session)?;
    conn.execute(
        "INSERT INTO sav_payment (ticket_id, date, kind, method, amount, session_id, user_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, now(), kind, method, amount, session, ctx.user_id],
    )?;
    let pid = conn.last_insert_rowid();
    if let Some(s) = session {
        if amount < 0 {
            let cash: i64 = conn.query_row(
                &format!("SELECT {} FROM cash_session cs WHERE cs.id = ?1", crate::purchase::DRAWER_CASH),
                [s],
                |r| r.get(0),
            )?;
            if cash < -amount {
                return user_err("not_enough_cash");
            }
        }
        conn.execute(
            "INSERT INTO cash_movement (session_id, date, kind, amount, reason, user_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![s, now(), if amount > 0 { "in" } else { "out" }, amount.abs(), till_reason(conn, kind, id, pid)?, ctx.user_id],
        )?;
    }
    event(conn, id, ctx.user_id, if amount > 0 { "payment" } else { "refund" }, None, Some(amount), Some(method))?;
    Ok(pid)
}

pub fn deposit(conn: &Connection, ctx: &Ctx, id: i64, amount: i64, method: &str, session: Option<i64>) -> Result<i64> {
    if amount <= 0 {
        return user_err("amount_positive");
    }
    let store_id = session_store(ctx.store_id)?;
    let tx = conn.unchecked_transaction()?;
    if closed(&state_of(&tx, id, store_id)?) {
        return user_err("sav_closed");
    }
    let pid = pay(&tx, ctx, id, "deposit", amount, method, session)?;
    tx.commit()?;
    Ok(pid)
}

// A cancelled ticket gives the device back as it is, and its deposit with it.
pub fn set_state(conn: &Connection, ctx: &Ctx, id: i64, to: &str, note: Option<&str>, method: &str, session: Option<i64>) -> Result<Option<i64>> {
    let store_id = session_store(ctx.store_id)?;
    let tx = conn.unchecked_transaction()?;
    let from = state_of(&tx, id, store_id)?;
    if !can_move(&from, to) {
        return user_err(format!("sav_bad_state:{from}>{to}"));
    }
    tx.execute(
        "UPDATE sav_ticket SET state = ?2,
            closed = CASE WHEN ?2 = 'cancelled' THEN ?3 END, closed_by = CASE WHEN ?2 = 'cancelled' THEN ?4 END
         WHERE id = ?1",
        params![id, to, now(), ctx.user_id],
    )?;
    let mut refund = None;
    if to == "cancelled" {
        let (_, paid) = money_of(&tx, id)?;
        if paid > 0 {
            refund = Some(paid);
            pay(&tx, ctx, id, "refund", -paid, method, session)?;
        }
    }
    event(&tx, id, ctx.user_id, "state", Some(to), None, note.map(str::trim).filter(|n| !n.is_empty()))?;
    tx.commit()?;
    Ok(refund)
}

// The device goes back to the customer: what is still due is paid (or what was paid too much is given back).
pub fn deliver(conn: &Connection, ctx: &Ctx, id: i64, method: &str, session: Option<i64>) -> Result<i64> {
    let store_id = session_store(ctx.store_id)?;
    let tx = conn.unchecked_transaction()?;
    let from = state_of(&tx, id, store_id)?;
    if from != "ready" && from != "unrepairable" {
        return user_err(format!("sav_bad_state:{from}>delivered"));
    }
    let (charge, paid) = money_of(&tx, id)?;
    let due = charge - paid;
    if due != 0 {
        pay(&tx, ctx, id, if due > 0 { "final" } else { "refund" }, due, method, session)?;
    }
    tx.execute("UPDATE sav_ticket SET state = 'delivered', closed = ?2, closed_by = ?3 WHERE id = ?1", params![id, now(), ctx.user_id])?;
    event(&tx, id, ctx.user_id, "state", Some("delivered"), None, None)?;
    tx.commit()?;
    Ok(due)
}

// Under warranty: the device may go to the supplier and come back.
pub fn supplier(conn: &Connection, ctx: &Ctx, id: i64, name: &Option<String>, sent: &Option<String>, back: &Option<String>) -> Result<()> {
    let store_id = session_store(ctx.store_id)?;
    let (sent, back) = (clean(sent), clean(back));
    check_date(&sent)?;
    check_date(&back)?;
    if back.is_some() && sent.is_none() {
        return user_err("sav_supplier_sent_first");
    }
    if let (Some(s), Some(b)) = (&sent, &back) {
        if b < s {
            return user_err("sav_supplier_back_before");
        }
    }
    let tx = conn.unchecked_transaction()?;
    if closed(&state_of(&tx, id, store_id)?) {
        return user_err("sav_closed");
    }
    let (warranty, old_sent, old_back): (bool, Option<String>, Option<String>) = tx.query_row(
        "SELECT warranty, supplier_sent, supplier_back FROM sav_ticket WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    if !warranty {
        return user_err("sav_not_warranty");
    }
    tx.execute(
        "UPDATE sav_ticket SET supplier = ?2, supplier_sent = ?3, supplier_back = ?4 WHERE id = ?1",
        params![id, clean(name), sent, back],
    )?;
    if sent.is_some() && sent != old_sent {
        event(&tx, id, ctx.user_id, "supplier_sent", None, None, clean(name).as_deref())?;
    }
    if back.is_some() && back != old_back {
        event(&tx, id, ctx.user_id, "supplier_back", None, None, clean(name).as_deref())?;
    }
    tx.commit()?;
    Ok(())
}

// ---------- parts ----------

// A part leaves the shop's stock now (reason 'repair'); lots go out first-expiry-first like a sale.
pub fn add_part(conn: &Connection, ctx: &Ctx, id: i64, product_id: i64, qty: f64, unit_price: Option<i64>) -> Result<i64> {
    let store_id = session_store(ctx.store_id)?;
    if qty <= 0.0 || !qty.is_finite() {
        return user_err("bad_qty");
    }
    let tx = conn.unchecked_transaction()?;
    if closed(&state_of(&tx, id, store_id)?) {
        return user_err("sav_closed");
    }
    let (name, price, cost): (String, i64, i64) = tx
        .query_row("SELECT name, sale_price, cost_price FROM product WHERE id = ?1 AND active = 1", [product_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?
        .ok_or_else(|| Error::User("unknown_product".into()))?;
    if crate::serial::tracks(&tx, product_id)? {
        return user_err(format!("sav_part_serial:{name}"));
    }
    let unit_price = unit_price.unwrap_or(price);
    if unit_price < 0 {
        return user_err("bad_amount");
    }
    tx.execute(
        "INSERT INTO sav_part (ticket_id, product_id, qty, unit_price, unit_cost, date, user_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, product_id, qty, unit_price, cost, now(), ctx.user_id],
    )?;
    let part = tx.last_insert_rowid();
    let location = crate::stock::store_location(&tx, store_id)?;
    for (lot, q) in crate::stock::fefo_lots(&tx, product_id, store_id, qty)? {
        let mut m = Move::new(product_id, location, -q, "repair");
        m.lot_id = lot;
        m.unit_cost = Some(cost);
        m.reference = Some(format!("sav:{id}"));
        m.user_id = Some(ctx.user_id);
        crate::stock::add_move(&tx, &m)?;
    }
    event(&tx, id, ctx.user_id, "part_add", None, Some((qty * unit_price as f64).round() as i64), Some(&format!("{qty} × {name}")))?;
    tx.commit()?;
    Ok(part)
}

// A part not used after all goes back to stock.
pub fn remove_part(conn: &Connection, ctx: &Ctx, part: i64) -> Result<i64> {
    let store_id = session_store(ctx.store_id)?;
    let tx = conn.unchecked_transaction()?;
    let (id, product_id, qty, cost, name): (i64, i64, f64, i64, String) = tx
        .query_row(
            "SELECT sp.ticket_id, sp.product_id, sp.qty, sp.unit_cost, p.name FROM sav_part sp JOIN product p ON p.id = sp.product_id
             WHERE sp.id = ?1",
            [part],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| Error::User("not_found".into()))?;
    if closed(&state_of(&tx, id, store_id)?) {
        return user_err("sav_closed");
    }
    tx.execute("DELETE FROM sav_part WHERE id = ?1", [part])?;
    let mut m = Move::new(product_id, crate::stock::store_location(&tx, store_id)?, qty, "repair_return");
    m.unit_cost = Some(cost);
    m.reference = Some(format!("sav:{id}"));
    m.user_id = Some(ctx.user_id);
    crate::stock::add_move(&tx, &m)?;
    event(&tx, id, ctx.user_id, "part_remove", None, None, Some(&format!("{qty} × {name}")))?;
    tx.commit()?;
    Ok(id)
}

// ---------- pickers ----------

fn customers(conn: &Connection, query: &str) -> Result<Vec<Value>> {
    let q = query.trim();
    rows(
        conn,
        "SELECT id, name, phone FROM customer WHERE active = 1 AND (name LIKE ?1 OR phone LIKE ?1 OR replace(phone, ' ', '') LIKE ?2)
         ORDER BY name COLLATE NOCASE LIMIT 20",
        params![format!("%{q}%"), format!("%{}%", q.replace(' ', ""))],
    )
}

fn products(conn: &Connection, store_id: i64, query: &str) -> Result<Vec<Value>> {
    let q = query.trim();
    rows(
        conn,
        "SELECT p.id, p.name, p.name_ar, p.sale_price, COALESCE(t.track_serials, 0) AS track_serials,
                (SELECT COALESCE(SUM(sq.qty), 0) FROM stock_quant sq JOIN location l ON l.id = sq.location_id
                 WHERE sq.product_id = p.id AND l.store_id = ?3 AND l.kind = 'internal') AS stock
         FROM product p LEFT JOIN product_template t ON t.id = p.template_id
         WHERE p.active = 1 AND (p.name LIKE ?1 OR p.name_ar LIKE ?1 OR p.id IN (SELECT product_id FROM product_barcode WHERE code = ?2))
         ORDER BY COALESCE(t.track_serials, 0), p.name COLLATE NOCASE LIMIT 30",
        params![format!("%{q}%"), q, store_id],
    )
}

fn technicians(conn: &Connection) -> Result<Vec<Value>> {
    rows(conn, "SELECT id, name FROM app_user WHERE active = 1 ORDER BY name COLLATE NOCASE", [])
}

// ---------- commands ----------

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    run(conn, ctx, cmd, args).transpose()
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    if !cmd.starts_with("sav_") {
        return Ok(None);
    }
    let store = || session_store(ctx.store_id);
    let view = || require_any(ctx, &["sav.view", "sav.edit"]);
    let id = || arg::<i64>(args, "id");
    let method = || Ok::<String, Error>(arg::<Option<String>>(args, "method")?.unwrap_or_else(|| "cash".into()));
    Ok(Some(match cmd {
        "sav_list" => {
            view()?;
            json!(list(conn, store()?, &arg::<Option<Filter>>(args, "filter")?.unwrap_or_default())?)
        }
        "sav_kpis" => {
            view()?;
            kpis(conn, store()?)?
        }
        "sav_get" => {
            view()?;
            get(conn, ctx, id()?)?
        }
        "sav_technicians" => {
            view()?;
            json!(technicians(conn)?)
        }
        "sav_device" => {
            view()?;
            device(conn, &arg::<String>(args, "code")?)?
        }
        "sav_customers" => {
            require(conn, ctx, "sav.edit", args)?;
            json!(customers(conn, &arg::<Option<String>>(args, "query")?.unwrap_or_default())?)
        }
        "sav_products" => {
            require(conn, ctx, "sav.edit", args)?;
            json!(products(conn, store()?, &arg::<Option<String>>(args, "query")?.unwrap_or_default())?)
        }
        "sav_cash_tills" => {
            require(conn, ctx, "sav.edit", args)?;
            json!(crate::purchase::cash_sources(conn, store()?)?)
        }
        "sav_save" => {
            require(conn, ctx, "sav.edit", args)?;
            let t: TicketInput = arg(args, "ticket")?;
            let tid = save(conn, ctx, &t)?;
            if t.id.is_none() {
                ctx.audit(conn, "sav.create", tid, json!({ "device": t.device, "imei": t.imei, "estimate": t.estimate }))?;
            }
            json!(tid)
        }
        "sav_unlock_code" => {
            require(conn, ctx, "sav.unlock_code", args)?;
            let tid = id()?;
            let code = unlock_code(conn, ctx, tid)?;
            ctx.audit(conn, "sav.unlock_view", tid, Value::Null)?;
            json!(code)
        }
        "sav_state" => {
            require(conn, ctx, "sav.edit", args)?;
            let (tid, to): (i64, String) = (id()?, arg(args, "state")?);
            let note: Option<String> = arg(args, "note")?;
            let refund = set_state(conn, ctx, tid, &to, note.as_deref(), &method()?, arg(args, "session_id")?)?;
            ctx.audit(conn, "sav.state", tid, json!({ "state": to, "refund": refund }))?;
            json!({ "refund": refund })
        }
        "sav_deposit" => {
            require(conn, ctx, "sav.edit", args)?;
            let (tid, amount): (i64, i64) = (id()?, arg(args, "amount")?);
            let m = method()?;
            let pid = deposit(conn, ctx, tid, amount, &m, arg(args, "session_id")?)?;
            ctx.audit(conn, "sav.payment", tid, json!({ "payment_id": pid, "amount": amount, "method": m }))?;
            json!(pid)
        }
        "sav_deliver" => {
            require(conn, ctx, "sav.edit", args)?;
            let tid = id()?;
            let m = method()?;
            let due = deliver(conn, ctx, tid, &m, arg(args, "session_id")?)?;
            ctx.audit(conn, "sav.deliver", tid, json!({ "amount": due, "method": m }))?;
            json!(due)
        }
        "sav_supplier" => {
            require(conn, ctx, "sav.edit", args)?;
            let tid = id()?;
            let (name, sent, back): (Option<String>, Option<String>, Option<String>) =
                (arg(args, "supplier")?, arg(args, "sent")?, arg(args, "back")?);
            supplier(conn, ctx, tid, &name, &sent, &back)?;
            ctx.audit(conn, "sav.supplier", tid, json!({ "supplier": name, "sent": sent, "back": back }))?;
            Value::Null
        }
        "sav_part_add" => {
            require(conn, ctx, "sav.edit", args)?;
            let (tid, product_id, qty): (i64, i64, f64) = (id()?, arg(args, "product_id")?, arg(args, "qty")?);
            let pid = add_part(conn, ctx, tid, product_id, qty, arg(args, "unit_price")?)?;
            ctx.audit(conn, "sav.part_add", tid, json!({ "product_id": product_id, "qty": qty }))?;
            json!(pid)
        }
        "sav_part_remove" => {
            require(conn, ctx, "sav.edit", args)?;
            let part: i64 = arg(args, "part_id")?;
            let tid = remove_part(conn, ctx, part)?;
            ctx.audit(conn, "sav.part_remove", tid, json!({ "part_id": part }))?;
            Value::Null
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{setup, SetupInput};

    struct T {
        conn: Connection,
        token: String,
    }

    fn call(t: &T, cmd: &str, args: Value) -> Result<Value> {
        crate::api::dispatch(&t.conn, Some(&t.token), cmd, &args)
    }

    fn code<V: std::fmt::Debug>(r: Result<V>) -> String {
        match r {
            Err(Error::User(c)) => c,
            other => panic!("expected a user error, got {other:?}"),
        }
    }

    fn fresh() -> T {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        crate::auth::ensure_roles(&conn).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Test".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        T { conn, token: out["token"].as_str().unwrap().into() }
    }

    fn ticket(t: &T, extra: Value) -> i64 {
        let mut base = json!({ "customer_name": "Client", "customer_phone": "0550 00 00 00", "device": "Samsung A15",
                               "problem": "Écran cassé", "accessories": ["charger", "case"], "unlock_code": "1590",
                               "estimate": 800_000 });
        base.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        call(t, "sav_save", json!({ "ticket": base })).unwrap().as_i64().unwrap()
    }

    fn state(t: &T, id: i64) -> String {
        call(t, "sav_get", json!({ "id": id })).unwrap()["state"].as_str().unwrap().into()
    }

    fn drawer(t: &T) -> i64 {
        t.conn
            .query_row(&format!("SELECT {} FROM cash_session cs WHERE cs.state = 'open'", crate::purchase::DRAWER_CASH), [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn lifecycle_is_logged_and_follows_the_rules() {
        let t = fresh();
        assert_eq!(code(call(&t, "sav_save", json!({ "ticket": { "device": "X", "problem": "p" } }))), "sav_customer_required");
        assert_eq!(code(call(&t, "sav_save", json!({ "ticket": { "customer_name": "A", "customer_phone": "1", "problem": "p" } }))),
                   "sav_device_required");
        let id = ticket(&t, json!({}));
        let got = call(&t, "sav_get", json!({ "id": id })).unwrap();
        assert_eq!((got["number"].as_str(), got["state"].as_str()), (Some(format!("SAV-{id:05}").as_str()), Some("received")));
        assert_eq!(got["accessories"], json!(["charger", "case"]));
        assert!(got.get("unlock_code").is_none(), "the code never comes with the ticket");
        assert_eq!(got["has_unlock_code"], 1);
        assert_eq!(call(&t, "sav_unlock_code", json!({ "id": id })).unwrap(), "1590");

        assert_eq!(code(call(&t, "sav_state", json!({ "id": id, "state": "ready" }))), "sav_bad_state:received>ready");
        assert_eq!(code(call(&t, "sav_deliver", json!({ "id": id }))), "sav_bad_state:received>delivered");
        for s in ["diagnosis", "quote_sent", "repairing", "ready"] {
            call(&t, "sav_state", json!({ "id": id, "state": s })).unwrap();
        }
        call(&t, "sav_save", json!({ "ticket": { "id": id, "customer_name": "Client", "customer_phone": "0550", "device": "Samsung A15",
                                                  "problem": "Écran cassé", "labour": 300_000 } })).unwrap();
        assert_eq!(call(&t, "sav_unlock_code", json!({ "id": id })).unwrap(), "1590", "an edit without the code keeps it");
        call(&t, "sav_deliver", json!({ "id": id, "method": "card" })).unwrap();
        assert_eq!(state(&t, id), "delivered");
        assert_eq!(code(call(&t, "sav_state", json!({ "id": id, "state": "repairing" }))), "sav_bad_state:delivered>repairing");
        assert_eq!(code(call(&t, "sav_deposit", json!({ "id": id, "amount": 100 }))), "sav_closed");

        let got = call(&t, "sav_get", json!({ "id": id })).unwrap();
        let states: Vec<&str> = got["events"].as_array().unwrap().iter().filter_map(|e| e["state"].as_str()).collect();
        assert_eq!(states, ["received", "diagnosis", "quote_sent", "repairing", "ready", "delivered"]);
        assert!(got["events"].as_array().unwrap().iter().all(|e| e["user_name"] == "Admin"));
        assert_eq!((got["charge"].as_i64(), got["paid"].as_i64()), (Some(300_000), Some(300_000)));
        let audits: i64 = t.conn.query_row(
            "SELECT COUNT(*) FROM audit_log WHERE action IN ('sav.create', 'sav.state', 'sav.deliver')", [], |r| r.get(0)).unwrap();
        assert_eq!(audits, 6);

        let late = ticket(&t, json!({ "promised": "2020-01-01" }));
        let list = call(&t, "sav_list", json!({ "filter": { "late": true } })).unwrap();
        assert_eq!(list.as_array().unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect::<Vec<_>>(), [late]);
        let k = call(&t, "sav_kpis", json!({})).unwrap();
        assert_eq!((k["open"].as_i64(), k["late"].as_i64(), k["ready"].as_i64(), k["revenue"].as_i64()),
                   (Some(1), Some(1), Some(0), Some(300_000)));
    }

    #[test]
    fn warranty_comes_from_the_sold_imei() {
        let t = fresh();
        let tid = call(&t, "save_template", json!({
            "template": { "name": "Phone X", "tva_rate": 19, "uom": "unit", "track_serials": true, "warranty_months": 12 },
            "variants": [{ "sale_price": 5_000_000, "cost_price": 4_000_000, "barcodes": [{ "code": "PHONEX" }] }],
        }))
        .unwrap()["id"]
            .as_i64()
            .unwrap();
        let phone: i64 = t.conn.query_row("SELECT id FROM product WHERE template_id = ?1", [tid], |r| r.get(0)).unwrap();
        call(&t, "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        let rid = call(&t, "receipt_save", json!({ "receipt": { "supplier": "Atlas",
            "lines": [{ "product_id": phone, "qty": 2, "unit_cost": 4_000_000, "tva_rate": 0 }] } })).unwrap().as_i64().unwrap();
        for c in ["IMEI1", "IMEI2"] {
            call(&t, "receipt_serial_add", json!({ "id": rid, "product_id": phone, "code": c })).unwrap();
        }
        call(&t, "receipt_validate", json!({ "id": rid })).unwrap();
        call(&t, "create_sale", json!({ "sale": { "uid": "s1", "lines": [{ "product_id": phone, "qty": 1, "serials": ["IMEI1"] }],
            "customer_id": null, "discount": 0, "payments": [{ "method": "card", "amount": 5_000_000 }] } })).unwrap();

        let d = call(&t, "sav_device", json!({ "code": "imei 1" })).unwrap();
        assert_eq!((d["product"].as_str(), d["under_warranty"].as_i64()), (Some("Phone X"), Some(1)));
        assert!(d["sold_at"].is_string() && d["warranty_until"].is_string());
        assert_eq!(call(&t, "sav_device", json!({ "code": "IMEI2" })).unwrap()["under_warranty"], 0, "in stock: not sold");
        assert!(call(&t, "sav_device", json!({ "code": "UNKNOWN" })).unwrap().is_null());

        let covered = ticket(&t, json!({ "imei": "imei1", "device": null }));
        let got = call(&t, "sav_get", json!({ "id": covered })).unwrap();
        assert_eq!((got["warranty"].as_i64(), got["product"].as_str(), got["imei"].as_str()), (Some(1), Some("Phone X"), Some("IMEI1")));
        // Warranty: nothing to pay, whatever the labour.
        call(&t, "sav_save", json!({ "ticket": { "id": covered, "customer_name": "C", "customer_phone": "1", "imei": "IMEI1",
                                                  "problem": "p", "labour": 200_000 } })).unwrap();
        assert_eq!(call(&t, "sav_get", json!({ "id": covered })).unwrap()["charge"], 0);
        call(&t, "sav_supplier", json!({ "id": covered, "supplier": "Atlas", "sent": "2026-12-01" })).unwrap();
        assert_eq!(code(call(&t, "sav_supplier", json!({ "id": covered, "sent": "2026-12-05", "back": "2026-12-01" }))),
                   "sav_supplier_back_before");

        t.conn.execute("UPDATE serial SET warranty_until = '2020-01-01' WHERE code = 'IMEI1'", []).unwrap();
        let expired = ticket(&t, json!({ "imei": "IMEI1" }));
        assert_eq!(call(&t, "sav_get", json!({ "id": expired })).unwrap()["warranty"], 0);
        assert_eq!(code(call(&t, "sav_supplier", json!({ "id": expired, "sent": "2026-12-01" }))), "sav_not_warranty");
    }

    #[test]
    fn parts_consume_stock() {
        let t = fresh();
        let part = call(&t, "save_product", json!({ "product": { "id": null, "name": "Écran A15", "name_ar": null, "barcode": "SCR15",
            "sale_price": 450_000, "cost_price": 300_000, "tva_rate": 19, "stock_qty": 5.0, "min_qty": 0.0 } })).unwrap().as_i64().unwrap();
        let stock = || crate::stock::qty_in_store(&t.conn, part, 1).unwrap();
        let id = ticket(&t, json!({ "labour": 200_000 }));
        let pid = call(&t, "sav_part_add", json!({ "id": id, "product_id": part, "qty": 2 })).unwrap().as_i64().unwrap();
        assert_eq!(stock(), 3.0);
        let reason: (String, String, f64) = t.conn.query_row(
            "SELECT reason, ref, qty FROM stock_move ORDER BY id DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
        assert_eq!(reason, ("repair".into(), format!("sav:{id}"), -2.0));
        assert_eq!(call(&t, "sav_get", json!({ "id": id })).unwrap()["charge"], 200_000 + 2 * 450_000);

        call(&t, "sav_part_remove", json!({ "part_id": pid })).unwrap();
        assert_eq!(stock(), 5.0, "a part not used goes back");
        assert_eq!(call(&t, "sav_get", json!({ "id": id })).unwrap()["charge"], 200_000);
        assert_eq!(code(call(&t, "sav_part_add", json!({ "id": id, "product_id": part, "qty": 0 }))), "bad_qty");
        // Same rule as the till: a part taken without stock is not refused, the stock goes negative and is listed.
        call(&t, "sav_part_add", json!({ "id": id, "product_id": part, "qty": 7 })).unwrap();
        assert_eq!(stock(), -2.0);
        assert_eq!(crate::stock::negative_stock(&t.conn, 1).unwrap()[0]["product_id"].as_i64(), Some(part));
    }

    #[test]
    fn repair_money_shows_in_the_x_report_and_the_income_statement() {
        let t = fresh();
        call(&t, "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        let part = call(&t, "save_product", json!({ "product": { "id": null, "name": "Batterie", "name_ar": null, "barcode": "BAT1",
            "sale_price": 300_000, "cost_price": 120_000, "tva_rate": 19, "stock_qty": 5.0, "min_qty": 0.0 } })).unwrap().as_i64().unwrap();
        let repair = |labour: i64| {
            let id = ticket(&t, json!({ "labour": labour }));
            call(&t, "sav_part_add", json!({ "id": id, "product_id": part, "qty": 1 })).unwrap();
            id
        };
        let paid = repair(150_000);
        call(&t, "sav_deposit", json!({ "id": paid, "amount": 100_000, "method": "cash", "session_id": 1 })).unwrap();
        let free = repair(80_000);
        t.conn.execute("UPDATE sav_ticket SET warranty = 1 WHERE id = ?1", [free]).unwrap(); // nothing to pay, the part still costs
        repair(90_000); // not delivered yet
        for id in [paid, free] {
            for s in ["repairing", "ready"] {
                call(&t, "sav_state", json!({ "id": id, "state": s })).unwrap();
            }
            call(&t, "sav_deliver", json!({ "id": id, "method": "cash", "session_id": 1 })).unwrap();
        }
        // The deposit and the rest paid at delivery are cash entries of the till.
        let x = call(&t, "x_report", json!({})).unwrap();
        assert_eq!(x["cash_in"], 450_000);
        assert_eq!(x["expected_cash"], x["opening_float"].as_i64().unwrap() + 450_000);
        let day = &crate::db::now()[..10];
        let income = call(&t, "rep_income", json!({ "filter": { "from": day, "to": day } })).unwrap();
        let sav = &income["sav"];
        assert_eq!((sav["count"].as_i64(), sav["labour"].as_i64(), sav["parts"].as_i64()), (Some(2), Some(150_000), Some(300_000)));
        assert_eq!((sav["parts_cost"].as_i64(), sav["margin"].as_i64()), (Some(240_000), Some(150_000 + 300_000 - 240_000)));
        assert_eq!(income["result"].as_i64().unwrap(), income["total"]["margin"].as_i64().unwrap() + sav["margin"].as_i64().unwrap() - income["expenses"].as_i64().unwrap());
    }

    #[test]
    fn deposit_and_final_payment_go_into_the_drawer() {
        let t = fresh();
        call(&t, "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        let start = drawer(&t);
        let id = ticket(&t, json!({ "labour": 500_000 }));
        call(&t, "sav_deposit", json!({ "id": id, "amount": 200_000, "method": "cash", "session_id": 1 })).unwrap();
        assert_eq!(drawer(&t), start + 200_000);
        call(&t, "sav_deposit", json!({ "id": id, "amount": 50_000, "method": "card" })).unwrap();
        assert_eq!(drawer(&t), start + 200_000, "a card payment does not touch the drawer");
        assert_eq!(code(call(&t, "sav_deposit", json!({ "id": id, "amount": 1, "method": "card", "session_id": 1 }))), "bad_payment");

        for s in ["repairing", "ready"] {
            call(&t, "sav_state", json!({ "id": id, "state": s })).unwrap();
        }
        assert_eq!(call(&t, "sav_deliver", json!({ "id": id, "method": "cash", "session_id": 1 })).unwrap(), 250_000);
        assert_eq!(drawer(&t), start + 450_000);
        let reasons: Vec<String> = t.conn.prepare("SELECT reason FROM cash_movement ORDER BY id").unwrap()
            .query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        assert_eq!(reasons.len(), 2);
        assert!(reasons[0].starts_with(&format!("Acompte réparation SAV-{id:05}")) && reasons[1].starts_with("Réparation SAV-"));
        let got = call(&t, "sav_get", json!({ "id": id })).unwrap();
        assert_eq!((got["charge"].as_i64(), got["paid"].as_i64()), (Some(500_000), Some(500_000)));

        // Cancelled: the deposit goes back out of the drawer.
        let other = ticket(&t, json!({}));
        call(&t, "sav_deposit", json!({ "id": other, "amount": 100_000, "method": "cash", "session_id": 1 })).unwrap();
        call(&t, "sav_deposit", json!({ "id": other, "amount": 10_000, "method": "cash" })).unwrap();
        assert_eq!(drawer(&t), start + 550_000, "cash to the safe does not touch the drawer");
        let out = call(&t, "sav_state", json!({ "id": other, "state": "cancelled", "method": "cash", "session_id": 1 })).unwrap();
        assert_eq!(out["refund"], 110_000);
        assert_eq!(drawer(&t), start + 440_000);
        assert_eq!(call(&t, "sav_get", json!({ "id": other })).unwrap()["paid"], 0);
    }

    #[test]
    fn rights_of_the_roles() {
        let t = fresh();
        let value = |role: &str, action: &str| -> String {
            t.conn.query_row(
                "SELECT p.value FROM role_permission p JOIN role r ON r.id = p.role_id WHERE r.code = ?1 AND p.action = ?2",
                params![role, action], |r| r.get(0)).unwrap()
        };
        assert_eq!(value("cashier", "sav.edit"), "yes");
        assert_eq!(value("cashier", "sav.unlock_code"), "no");
        assert_eq!(value("stock", "sav.view"), "yes");
        assert_eq!(value("stock", "sav.edit"), "no");
        assert_eq!(value("manager", "sav.unlock_code"), "yes");
    }
}
