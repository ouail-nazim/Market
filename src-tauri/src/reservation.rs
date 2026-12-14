// Reservations and customer orders: goods put aside for a customer, or ordered for them (Eid sheep, a phone
// not in stock), with a deposit. Reserved quantities stay in stock and show as reserved until the hold ends.
// The deposit is a debt to the customer, not revenue: cash goes into an open till as a cash movement.
// At pickup one till sale records the goods (revenue, VAT and stock once); the deposit pays part of it.
use crate::api::arg;
use crate::auth::{require, require_any, Ctx};
use crate::db::{now, user_err, Error, Result};
use crate::stock::{check_date, clean, one, rows, session_store, today};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

pub const MIGRATION: &str = r#"
INSERT OR IGNORE INTO setting (key, value) VALUES ('reservation_hold_days', '7'), ('reservation_expired_deposit', 'refund');

CREATE TABLE reservation (
    id                INTEGER PRIMARY KEY,
    store_id          INTEGER NOT NULL REFERENCES store(id),
    created           TEXT NOT NULL,
    created_by        INTEGER REFERENCES app_user(id),
    customer_id       INTEGER REFERENCES customer(id),
    customer_name     TEXT,
    customer_phone    TEXT,
    pickup_date       TEXT,
    hold_until        TEXT NOT NULL,
    state             TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'ready', 'picked_up', 'cancelled')),
    price_approved_by INTEGER REFERENCES app_user(id),
    sale_id           INTEGER REFERENCES sale(id),
    deposit_outcome   TEXT CHECK (deposit_outcome IN ('refunded', 'kept')),
    closed            TEXT,
    closed_by         INTEGER REFERENCES app_user(id),
    note              TEXT
);
CREATE INDEX reservation_store_idx ON reservation(store_id, state);

-- An article of the catalogue, or a free text for an item to order (linked to an article before pickup).
CREATE TABLE reservation_line (
    id             INTEGER PRIMARY KEY,
    reservation_id INTEGER NOT NULL REFERENCES reservation(id),
    product_id     INTEGER REFERENCES product(id),
    label          TEXT,
    qty            REAL NOT NULL CHECK (qty > 0),
    unit_price     INTEGER NOT NULL CHECK (unit_price >= 0),
    CHECK (product_id IS NOT NULL OR label IS NOT NULL)
);
CREATE INDEX reservation_line_reservation_idx ON reservation_line(reservation_id);
CREATE INDEX reservation_line_product_idx ON reservation_line(product_id);

-- Deposits received (amount > 0) and given back (refund, amount < 0).
CREATE TABLE reservation_payment (
    id             INTEGER PRIMARY KEY,
    reservation_id INTEGER NOT NULL REFERENCES reservation(id),
    date           TEXT NOT NULL,
    kind           TEXT NOT NULL CHECK (kind IN ('deposit', 'refund')),
    method         TEXT NOT NULL CHECK (method IN ('cash', 'card', 'edahabia', 'baridimob')),
    amount         INTEGER NOT NULL CHECK (amount <> 0),
    session_id     INTEGER REFERENCES cash_session(id),
    user_id        INTEGER REFERENCES app_user(id)
);
CREATE INDEX reservation_payment_reservation_idx ON reservation_payment(reservation_id);

CREATE TABLE reservation_event (
    id             INTEGER PRIMARY KEY,
    reservation_id INTEGER NOT NULL REFERENCES reservation(id),
    date           TEXT NOT NULL,
    user_id        INTEGER REFERENCES app_user(id),
    kind           TEXT NOT NULL,
    state          TEXT,
    amount         INTEGER,
    note           TEXT
);
CREATE INDEX reservation_event_reservation_idx ON reservation_event(reservation_id);
"#;

pub const STATES: [&str; 4] = ["pending", "ready", "picked_up", "cancelled"];
pub const METHODS: [&str; 4] = ["cash", "card", "edahabia", "baridimob"];
const OPEN: &str = "('pending', 'ready')";

// ---------- read by the till and the stock ----------

// Reserved units of an article in a store: lines of open reservations whose hold has not ended.
pub fn reserved_qty(conn: &Connection, product_id: i64, store_id: i64) -> Result<f64> {
    Ok(conn
        .prepare_cached(&format!(
            "SELECT COALESCE(SUM(l.qty), 0) FROM reservation_line l JOIN reservation r ON r.id = l.reservation_id
             WHERE l.product_id = ?1 AND r.store_id = ?2 AND r.state IN {OPEN} AND r.hold_until >= ?3"
        ))?
        .query_row(params![product_id, store_id, today()], |r| r.get(0))?)
}

// Reserved units of every reserved article of a store, for lists (stock levels, till search).
pub fn reserved_by_product(conn: &Connection, store_id: i64) -> Result<HashMap<i64, f64>> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT l.product_id, SUM(l.qty) FROM reservation_line l JOIN reservation r ON r.id = l.reservation_id
         WHERE l.product_id IS NOT NULL AND r.store_id = ?1 AND r.state IN {OPEN} AND r.hold_until >= ?2 GROUP BY l.product_id"
    ))?;
    let out = stmt.query_map(params![store_id, today()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(out)
}

// Deposits held for open reservations: money owed to customers (a short-term debt for the zakat).
pub fn deposits_held(conn: &Connection, store_id: Option<i64>) -> Result<i64> {
    Ok(conn.query_row(
        &format!(
            "SELECT COALESCE(SUM(p.amount), 0) FROM reservation_payment p JOIN reservation r ON r.id = p.reservation_id
             WHERE r.state IN {OPEN} AND (?1 IS NULL OR r.store_id = ?1)"
        ),
        [store_id],
        |r| r.get(0),
    )?)
}

// Deposits kept on cancelled reservations closed between two days: other income, not sales.
pub fn kept_deposits(conn: &Connection, store_id: Option<i64>, from: &str, to: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(p.amount), 0) FROM reservation_payment p JOIN reservation r ON r.id = p.reservation_id
         WHERE r.deposit_outcome = 'kept' AND substr(r.closed, 1, 10) BETWEEN ?2 AND ?3 AND (?1 IS NULL OR r.store_id = ?1)",
        params![store_id, from, to],
        |r| r.get(0),
    )?)
}

// ---------- settings ----------

#[derive(Serialize, Deserialize)]
pub struct Settings {
    pub hold_days: i64,
    // What an expired reservation's deposit becomes by default: 'refund' or 'keep' (the manager decides).
    pub expired_deposit: String,
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn.query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

pub fn settings(conn: &Connection) -> Result<Settings> {
    Ok(Settings {
        hold_days: setting(conn, "reservation_hold_days")?.and_then(|v| v.parse().ok()).unwrap_or(7),
        expired_deposit: setting(conn, "reservation_expired_deposit")?.unwrap_or_else(|| "refund".into()),
    })
}

pub fn save_settings(conn: &Connection, s: &Settings) -> Result<()> {
    if !(1..=365).contains(&s.hold_days) {
        return user_err("res_bad_hold_days");
    }
    if s.expired_deposit != "refund" && s.expired_deposit != "keep" {
        return user_err("bad_argument expired_deposit");
    }
    for (k, v) in [("reservation_hold_days", s.hold_days.to_string()), ("reservation_expired_deposit", s.expired_deposit.clone())] {
        conn.execute("INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![k, v])?;
    }
    Ok(())
}

// ---------- reservation ----------

#[derive(Deserialize, Serialize, Clone, Default)]
pub struct LineInput {
    pub product_id: Option<i64>,
    pub label: Option<String>,
    pub qty: f64,
    // None: today's price of the article.
    pub unit_price: Option<i64>,
}

#[derive(Deserialize, Default)]
pub struct ReservationInput {
    pub id: Option<i64>,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    pub pickup_date: Option<String>,
    // None: the pickup date (or today) plus the hold days of the settings.
    pub hold_until: Option<String>,
    #[serde(default)]
    pub lines: Vec<LineInput>,
    pub note: Option<String>,
}

fn state_of(conn: &Connection, id: i64, store_id: i64) -> Result<String> {
    conn.query_row("SELECT state FROM reservation WHERE id = ?1 AND store_id = ?2", params![id, store_id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Error::User("not_found".into()))
}

fn open_state(conn: &Connection, id: i64, store_id: i64) -> Result<String> {
    let s = state_of(conn, id, store_id)?;
    if s != "pending" && s != "ready" {
        return user_err("res_closed");
    }
    Ok(s)
}

fn event(conn: &Connection, id: i64, user: Option<i64>, kind: &str, state: Option<&str>, amount: Option<i64>, note: Option<&str>) -> Result<()> {
    conn.execute(
        "INSERT INTO reservation_event (reservation_id, date, user_id, kind, state, amount, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, now(), user, kind, state, amount, note],
    )?;
    Ok(())
}

fn add_days(day: &str, days: i64) -> Result<String> {
    let d = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").map_err(|_| Error::User("bad_date".into()))?;
    Ok((d + chrono::Duration::days(days)).format("%Y-%m-%d").to_string())
}

struct Checked {
    product_id: Option<i64>,
    label: Option<String>,
    qty: f64,
    unit_price: i64,
    // The agreed price is not today's price: a price change the cashier may need a manager for.
    other_price: bool,
}

fn check_line(conn: &Connection, store_id: i64, customer_id: Option<i64>, l: &LineInput) -> Result<Checked> {
    if !(l.qty.is_finite() && l.qty > 0.0) {
        return user_err("bad_qty");
    }
    if l.qty > crate::till::MAX_LINE_QTY {
        return user_err("qty_too_big");
    }
    if l.unit_price.is_some_and(|p| p < 0) {
        return user_err("bad_price");
    }
    let label = clean(&l.label);
    let Some(pid) = l.product_id else {
        let Some(label) = label else { return user_err("res_line_label") };
        let Some(price) = l.unit_price else { return user_err("res_line_price") };
        return Ok(Checked { product_id: None, label: Some(label), qty: l.qty, unit_price: price, other_price: false });
    };
    let uom: String = conn
        .query_row(
            "SELECT COALESCE(t.uom, 'unit') FROM product p LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1 AND p.active = 1",
            [pid],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Error::User("unknown_product".into()))?;
    if uom == "unit" && l.qty.fract() != 0.0 {
        return user_err("whole_qty");
    }
    let today_price = crate::catalog::price_for(conn, pid, Some(store_id), customer_id, l.qty)?;
    let price = l.unit_price.unwrap_or(today_price);
    if crate::catalog::max_price(conn, pid)?.is_some_and(|m| price > m) {
        return user_err("sale_above_max_price");
    }
    Ok(Checked { product_id: Some(pid), label, qty: l.qty, unit_price: price, other_price: price != today_price })
}

pub fn save(conn: &Connection, ctx: &Ctx, r: &ReservationInput, args: &Value) -> Result<i64> {
    let store_id = session_store(ctx.store_id)?;
    let (name, phone) = (clean(&r.customer_name), clean(&r.customer_phone));
    match r.customer_id {
        Some(c) => {
            let found: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM customer WHERE id = ?1)", [c], |r| r.get(0))?;
            if !found {
                return user_err("unknown_customer");
            }
        }
        None if name.is_none() || phone.is_none() => return user_err("res_customer_required"),
        None => {}
    }
    if r.lines.is_empty() {
        return user_err("res_lines_required");
    }
    let pickup = clean(&r.pickup_date);
    check_date(&pickup)?;
    let hold = match clean(&r.hold_until) {
        Some(h) => h,
        None => add_days(pickup.as_deref().unwrap_or(&today()), settings(conn)?.hold_days)?,
    };
    check_date(&Some(hold.clone()))?;
    if pickup.as_deref().is_some_and(|p| hold.as_str() < p) {
        return user_err("res_hold_before_pickup");
    }
    if r.id.is_none() && hold < today() {
        return user_err("res_hold_past");
    }
    let lines = r.lines.iter().map(|l| check_line(conn, store_id, r.customer_id, l)).collect::<Result<Vec<_>>>()?;
    // Agreed earlier for this reservation: the same price for the same article asks nothing again.
    let known: Vec<(i64, i64)> = match r.id {
        Some(id) => {
            open_state(conn, id, store_id)?;
            conn.prepare("SELECT product_id, unit_price FROM reservation_line WHERE reservation_id = ?1 AND product_id IS NOT NULL")?
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?
        }
        None => vec![],
    };
    let new_price = lines.iter().any(|l| l.other_price && !known.contains(&(l.product_id.unwrap_or(0), l.unit_price)));
    let approver = if new_price { Some(require(conn, ctx, "pos.price_override", args)?.unwrap_or(ctx.user_id)) } else { None };
    let tx = conn.unchecked_transaction()?;
    let id = match r.id {
        None => {
            tx.execute(
                "INSERT INTO reservation (store_id, created, created_by, customer_id, customer_name, customer_phone, pickup_date,
                                          hold_until, price_approved_by, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![store_id, now(), ctx.user_id, r.customer_id, name, phone, pickup, hold, approver, clean(&r.note)],
            )?;
            let id = tx.last_insert_rowid();
            event(&tx, id, Some(ctx.user_id), "created", Some("pending"), None, None)?;
            id
        }
        Some(id) => {
            tx.execute(
                "UPDATE reservation SET customer_id = ?2, customer_name = ?3, customer_phone = ?4, pickup_date = ?5, hold_until = ?6,
                    price_approved_by = COALESCE(?7, price_approved_by), note = ?8 WHERE id = ?1",
                params![id, r.customer_id, name, phone, pickup, hold, approver, clean(&r.note)],
            )?;
            tx.execute("DELETE FROM reservation_line WHERE reservation_id = ?1", [id])?;
            event(&tx, id, Some(ctx.user_id), "updated", None, None, None)?;
            id
        }
    };
    for l in &lines {
        tx.execute(
            "INSERT INTO reservation_line (reservation_id, product_id, label, qty, unit_price) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, l.product_id, l.label, l.qty, l.unit_price],
        )?;
    }
    tx.commit()?;
    Ok(id)
}

// What the goods cost at the agreed prices, and the deposits held (received less refunded).
fn money_of(conn: &Connection, id: i64) -> Result<(i64, i64)> {
    Ok(conn.query_row(
        "SELECT COALESCE((SELECT SUM(CAST(ROUND(qty * unit_price) AS INTEGER)) FROM reservation_line WHERE reservation_id = ?1), 0),
                COALESCE((SELECT SUM(amount) FROM reservation_payment WHERE reservation_id = ?1), 0)",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

const COLS: &str = "r.id, printf('RES-%05d', r.id) AS number, r.created, r.customer_id,
        COALESCE(c.name, r.customer_name) AS customer_name, COALESCE(c.phone, r.customer_phone) AS customer_phone,
        r.pickup_date, r.hold_until, r.state, r.sale_id, r.deposit_outcome, r.closed, r.note,
        r.state IN ('pending', 'ready') AND r.hold_until < ?1 AS expired,
        COALESCE((SELECT SUM(CAST(ROUND(l.qty * l.unit_price) AS INTEGER)) FROM reservation_line l WHERE l.reservation_id = r.id), 0) AS total,
        COALESCE((SELECT SUM(amount) FROM reservation_payment WHERE reservation_id = r.id), 0) AS paid,
        (SELECT group_concat(CASE WHEN l.qty = 1 THEN '' ELSE l.qty || ' × ' END || COALESCE(p.name, l.label), ', ')
         FROM reservation_line l LEFT JOIN product p ON p.id = l.product_id WHERE l.reservation_id = r.id) AS items
    FROM reservation r LEFT JOIN customer c ON c.id = r.customer_id";

// Expired holds without a deposit cancel themselves; with a deposit a manager decides what it becomes.
pub fn sweep(conn: &Connection, store_id: i64) -> Result<usize> {
    let ids: Vec<i64> = conn
        .prepare_cached(&format!(
            "SELECT r.id FROM reservation r WHERE r.store_id = ?1 AND r.state IN {OPEN} AND r.hold_until < ?2
               AND COALESCE((SELECT SUM(amount) FROM reservation_payment WHERE reservation_id = r.id), 0) = 0"
        ))?
        .query_map(params![store_id, today()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if ids.is_empty() {
        return Ok(0);
    }
    let tx = conn.unchecked_transaction()?;
    for id in &ids {
        tx.execute("UPDATE reservation SET state = 'cancelled', closed = ?2 WHERE id = ?1", params![id, now()])?;
        event(&tx, *id, None, "expired", Some("cancelled"), None, None)?;
    }
    tx.commit()?;
    Ok(ids.len())
}

#[derive(Deserialize, Default)]
pub struct Filter {
    #[serde(default)]
    pub query: String,
    // '' all, 'open', 'today' (to pick up today), 'expired', or one state.
    #[serde(default)]
    pub state: String,
}

pub fn list(conn: &Connection, store_id: i64, f: &Filter) -> Result<Vec<Value>> {
    if !f.state.is_empty() && !["open", "today", "expired"].contains(&f.state.as_str()) && !STATES.contains(&f.state.as_str()) {
        return user_err("bad_state");
    }
    let q = f.query.trim();
    let code = q.split_whitespace().collect::<String>().to_uppercase();
    let number: Option<i64> = code.trim_start_matches("RES-").trim_start_matches('0').parse().ok();
    rows(
        conn,
        &format!(
            "SELECT {COLS} WHERE r.store_id = ?2
               AND (?3 = '' OR COALESCE(c.name, r.customer_name) LIKE ?4 OR COALESCE(c.phone, r.customer_phone) LIKE ?4
                    OR replace(COALESCE(c.phone, r.customer_phone), ' ', '') LIKE ?5 OR r.id IS ?6
                    OR EXISTS (SELECT 1 FROM reservation_line l LEFT JOIN product p ON p.id = l.product_id
                               WHERE l.reservation_id = r.id AND (p.name LIKE ?4 OR p.name_ar LIKE ?4 OR l.label LIKE ?4)))
               AND (?7 = '' OR (?7 = 'open' AND r.state IN {OPEN})
                    OR (?7 = 'today' AND r.state IN {OPEN} AND r.pickup_date = ?1)
                    OR (?7 = 'expired' AND r.state IN {OPEN} AND r.hold_until < ?1) OR r.state = ?7)
             ORDER BY r.state IN {OPEN} DESC, COALESCE(r.pickup_date, r.hold_until), r.id DESC LIMIT 500"
        ),
        params![today(), store_id, q, format!("%{q}%"), format!("%{}%", q.replace(' ', "")), number, f.state],
    )
}

pub fn kpis(conn: &Connection, store_id: i64) -> Result<Value> {
    let mut k = one(
        conn,
        &format!(
            "SELECT (SELECT COUNT(*) FROM reservation WHERE store_id = ?1 AND state IN {OPEN} AND hold_until >= ?2) AS pending,
                    (SELECT COUNT(*) FROM reservation WHERE store_id = ?1 AND state IN {OPEN} AND pickup_date = ?2) AS today,
                    (SELECT COUNT(*) FROM reservation WHERE store_id = ?1 AND state IN {OPEN} AND hold_until < ?2) AS expired"
        ),
        params![store_id, today()],
    )?;
    k["deposits"] = json!(deposits_held(conn, Some(store_id))?);
    Ok(k)
}

pub fn get(conn: &Connection, ctx: &Ctx, id: i64) -> Result<Value> {
    let store_id = session_store(ctx.store_id)?;
    let mut out = one(conn, &format!("SELECT {COLS} WHERE r.id = ?2 AND r.store_id = ?3"), params![today(), id, store_id])?;
    let extra = one(
        conn,
        "SELECT u.name AS created_by, cl.name AS closed_by, s.total AS sale_total, s.stamp_duty AS sale_stamp_duty
         FROM reservation r LEFT JOIN app_user u ON u.id = r.created_by LEFT JOIN app_user cl ON cl.id = r.closed_by
         LEFT JOIN sale s ON s.id = r.sale_id WHERE r.id = ?1",
        [id],
    )?;
    let obj = out.as_object_mut().unwrap();
    for (k, v) in extra.as_object().unwrap() {
        obj.insert(k.clone(), v.clone());
    }
    let mut lines = rows(
        conn,
        "SELECT l.id, l.product_id, l.label, p.name, p.name_ar, l.qty, l.unit_price, CAST(ROUND(l.qty * l.unit_price) AS INTEGER) AS total,
                COALESCE(t.track_serials, 0) AS track_serials, COALESCE(t.uom, 'unit') AS uom
         FROM reservation_line l LEFT JOIN product p ON p.id = l.product_id LEFT JOIN product_template t ON t.id = p.template_id
         WHERE l.reservation_id = ?1 ORDER BY l.id",
        [id],
    )?;
    for l in &mut lines {
        if let Some(pid) = l["product_id"].as_i64() {
            l["stock"] = json!(crate::stock::qty_in_store(conn, pid, store_id)?);
        }
    }
    out["lines"] = json!(lines);
    out["payments"] = json!(rows(
        conn,
        "SELECT p.id, p.date, p.kind, p.method, p.amount, p.session_id, r.name AS register, u.name AS user_name
         FROM reservation_payment p LEFT JOIN cash_session cs ON cs.id = p.session_id LEFT JOIN register r ON r.id = cs.register_id
         LEFT JOIN app_user u ON u.id = p.user_id WHERE p.reservation_id = ?1 ORDER BY p.id",
        [id],
    )?);
    out["events"] = json!(rows(
        conn,
        "SELECT e.id, e.date, e.kind, e.state, e.amount, e.note, u.name AS user_name
         FROM reservation_event e LEFT JOIN app_user u ON u.id = e.user_id WHERE e.reservation_id = ?1 ORDER BY e.id",
        [id],
    )?);
    Ok(out)
}

// ---------- money ----------

// The drawer that gets (or gives) the cash: an open till of the store, or none (the safe, or not cash).
fn till(conn: &Connection, store_id: i64, method: &str, session: Option<i64>) -> Result<Option<i64>> {
    if !METHODS.contains(&method) {
        return user_err("bad_payment");
    }
    match session {
        Some(_) if method != "cash" => user_err("bad_payment"),
        Some(s) => conn
            .query_row("SELECT id FROM cash_session WHERE id = ?1 AND state = 'open' AND store_id = ?2", params![s, store_id], |r| r.get(0))
            .optional()?
            .map_or_else(|| user_err("till_closed"), |id| Ok(Some(id))),
        None => Ok(None),
    }
}

fn till_reason(conn: &Connection, kind: &str, id: i64, payment: i64) -> Result<String> {
    let ar = setting(conn, "shop_language")?.as_deref() == Some("ar");
    let head = match (ar, kind) {
        (false, "deposit") => "Acompte réservation",
        (false, _) => "Remboursement acompte réservation",
        (true, "deposit") => "عربون حجز",
        (true, _) => "استرجاع عربون حجز",
    };
    Ok(format!("{head} RES-{id:05} (A-{payment})"))
}

// amount > 0 received, < 0 given back; cash moves in (or out of) the chosen drawer.
fn pay(conn: &Connection, ctx: &Ctx, store_id: i64, id: i64, amount: i64, method: &str, session: Option<i64>) -> Result<i64> {
    let session = till(conn, store_id, method, session)?;
    let kind = if amount > 0 { "deposit" } else { "refund" };
    conn.execute(
        "INSERT INTO reservation_payment (reservation_id, date, kind, method, amount, session_id, user_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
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
    event(conn, id, Some(ctx.user_id), kind, None, Some(amount), Some(method))?;
    Ok(pid)
}

pub fn deposit(conn: &Connection, ctx: &Ctx, id: i64, amount: i64, method: &str, session: Option<i64>) -> Result<i64> {
    if amount <= 0 {
        return user_err("amount_positive");
    }
    let store_id = session_store(ctx.store_id)?;
    let tx = conn.unchecked_transaction()?;
    open_state(&tx, id, store_id)?;
    let pid = pay(&tx, ctx, store_id, id, amount, method, session)?;
    tx.commit()?;
    Ok(pid)
}

// The goods are here and put aside (or back to waiting).
pub fn set_ready(conn: &Connection, ctx: &Ctx, id: i64, ready: bool) -> Result<()> {
    let store_id = session_store(ctx.store_id)?;
    let tx = conn.unchecked_transaction()?;
    let from = open_state(&tx, id, store_id)?;
    let to = if ready { "ready" } else { "pending" };
    if from == to {
        return user_err(format!("res_bad_state:{from}>{to}"));
    }
    tx.execute("UPDATE reservation SET state = ?2 WHERE id = ?1", params![id, to])?;
    event(&tx, id, Some(ctx.user_id), "state", Some(to), None, None)?;
    tx.commit()?;
    Ok(())
}

// Cancelled: the deposit goes back to the customer, or the shop keeps it (a manager's decision).
// Returns the deposit refunded (> 0) or kept (< 0).
pub fn cancel(conn: &Connection, ctx: &Ctx, id: i64, keep: bool, method: &str, session: Option<i64>, note: Option<&str>) -> Result<i64> {
    let store_id = session_store(ctx.store_id)?;
    let tx = conn.unchecked_transaction()?;
    open_state(&tx, id, store_id)?;
    let (_, paid) = money_of(&tx, id)?;
    let outcome = match (paid > 0, keep) {
        (false, _) => None,
        (true, true) => Some("kept"),
        (true, false) => {
            pay(&tx, ctx, store_id, id, -paid, method, session)?;
            Some("refunded")
        }
    };
    tx.execute(
        "UPDATE reservation SET state = 'cancelled', deposit_outcome = ?2, closed = ?3, closed_by = ?4 WHERE id = ?1",
        params![id, outcome, now(), ctx.user_id],
    )?;
    let kept = if outcome == Some("kept") { Some(paid) } else { None };
    event(&tx, id, Some(ctx.user_id), "state", Some("cancelled"), kept, note.map(str::trim).filter(|n| !n.is_empty()))?;
    tx.commit()?;
    Ok(if keep { -paid } else { paid })
}

// ---------- pickup ----------

// The sale of a pickup: each line at the agreed price, or today's price when it is lower.
// The deposit pays first (up to the goods); what it pays too much is given back.
pub fn pickup_plan(conn: &Connection, ctx: &Ctx, id: i64, method: &str) -> Result<Value> {
    let store_id = session_store(ctx.store_id)?;
    open_state(conn, id, store_id)?;
    let customer_id: Option<i64> = conn.query_row("SELECT customer_id FROM reservation WHERE id = ?1", [id], |r| r.get(0))?;
    let lines: Vec<(i64, Option<i64>, Option<String>, f64, i64)> = conn
        .prepare("SELECT id, product_id, label, qty, unit_price FROM reservation_line WHERE reservation_id = ?1 ORDER BY id")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::with_capacity(lines.len());
    let mut goods = 0;
    for (line_id, pid, label, qty, agreed) in lines {
        let Some(pid) = pid else { return user_err(format!("res_line_not_linked:{}", label.unwrap_or_default())) };
        let price = agreed.min(crate::catalog::price_for(conn, pid, Some(store_id), customer_id, qty)?);
        let total = (price as f64 * qty).round() as i64;
        goods += total;
        out.push(json!({ "line_id": line_id, "product_id": pid, "qty": qty, "agreed": agreed, "price": price, "total": total }));
    }
    let (_, paid) = money_of(conn, id)?;
    let applied = paid.clamp(0, goods);
    let rest = goods - applied;
    let stamp_duty = if method == "cash" { crate::till::stamp_duty(conn, rest)? } else { 0 };
    Ok(json!({ "lines": out, "goods": goods, "paid": paid, "applied": applied, "rest": rest, "excess": paid - applied,
               "stamp_duty": stamp_duty, "to_pay": rest + stamp_duty }))
}

#[derive(Deserialize, Default)]
pub struct PickupInput {
    // How the rest is paid at the till (its own open session), and how a deposit paid too much goes back.
    pub method: Option<String>,
    pub tendered: Option<i64>,
    // For a serial article, the codes handed over, one list per reservation line (in order).
    #[serde(default)]
    pub serials: Vec<Vec<String>>,
    // Drawer the excess deposit comes out of (cash only); None: the safe.
    pub refund_session_id: Option<i64>,
}

fn cash() -> String {
    "cash".into()
}

// The customer takes the goods: one till sale (stock, revenue and VAT counted once, on the user's open till),
// paid by the deposit (method 'voucher', no cash) and the rest. Safe to call again: the sale uid is the reservation.
pub fn pickup(conn: &Connection, ctx: &Ctx, id: i64, p: &PickupInput, args: &Value) -> Result<Value> {
    let store_id = session_store(ctx.store_id)?;
    let method = p.method.clone().unwrap_or_else(cash);
    if !METHODS.contains(&method.as_str()) {
        return user_err("bad_payment");
    }
    let plan = pickup_plan(conn, ctx, id, &method)?;
    let (applied, rest, excess) =
        (plan["applied"].as_i64().unwrap_or(0), plan["rest"].as_i64().unwrap_or(0), plan["excess"].as_i64().unwrap_or(0));
    let (customer_id, approved_by, created_by): (Option<i64>, Option<i64>, Option<i64>) = conn.query_row(
        "SELECT customer_id, price_approved_by, created_by FROM reservation WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let uid = format!("reservation-{id}");
    let plan_lines = plan["lines"].as_array().cloned().unwrap_or_default();
    let lines: Vec<crate::till::LineIn> = plan_lines
        .iter()
        .map(|l| crate::till::LineIn {
            product_id: l["product_id"].as_i64().unwrap_or(0),
            qty: l["qty"].as_f64().unwrap_or(0.0),
            label_total: None,
            label: None,
            price: l["price"].as_i64(),
            discount: 0,
        })
        .collect();
    let mut payments = vec![];
    if applied > 0 {
        payments.push(crate::till::PaymentIn { method: "voucher".into(), amount: applied, tendered: None });
    }
    if rest > 0 {
        payments.push(crate::till::PaymentIn { method: method.clone(), amount: if method == "cash" { 0 } else { rest }, tendered: p.tendered });
    }
    let sale = crate::till::SaleIn { uid: uid.clone(), lines, customer_id, discount: 0, payments };
    // The till reads the serials of each sale line from args.sale.lines[i].serials.
    let sale_args = json!({
        "approval": args.get("approval"),
        "sale": { "lines": (0..plan_lines.len()).map(|i| json!({ "serials": p.serials.get(i).cloned().unwrap_or_default() })).collect::<Vec<_>>() },
    });
    // The prices were agreed (and approved if needed) when the reservation was taken: the till does not ask again.
    conn.execute(
        "INSERT OR IGNORE INTO sale_grant (uid, action, user_id, approved_by, created) VALUES (?1, 'pos.price_override', ?2, ?3, ?4)",
        params![uid, ctx.user_id, approved_by.or(created_by), now()],
    )?;
    let done = crate::till::create_sale(conn, ctx, &sale, &sale_args)?;
    let sale_id = done["id"].as_i64().ok_or_else(|| Error::User("sale_failed".into()))?;
    let tx = conn.unchecked_transaction()?;
    open_state(&tx, id, store_id)?;
    if excess > 0 {
        let m = if method == "cash" || p.refund_session_id.is_some() { "cash" } else { method.as_str() };
        pay(&tx, ctx, store_id, id, -excess, m, if m == "cash" { p.refund_session_id } else { None })?;
    }
    tx.execute(
        "UPDATE reservation SET state = 'picked_up', sale_id = ?2, closed = ?3, closed_by = ?4 WHERE id = ?1",
        params![id, sale_id, now(), ctx.user_id],
    )?;
    event(&tx, id, Some(ctx.user_id), "state", Some("picked_up"), Some(done["total"].as_i64().unwrap_or(0)), None)?;
    tx.commit()?;
    let mut out = done;
    out["applied"] = json!(applied);
    out["excess"] = json!(excess);
    Ok(out)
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

fn products(conn: &Connection, store_id: i64, customer_id: Option<i64>, query: &str) -> Result<Vec<Value>> {
    let q = query.trim();
    let mut out = rows(
        conn,
        &format!(
            "SELECT p.id, p.name, p.name_ar, p.sale_price, {} AS max_price, COALESCE(t.uom, 'unit') AS uom,
                    COALESCE(t.track_serials, 0) AS track_serials,
                    (SELECT COALESCE(SUM(sq.qty), 0) FROM stock_quant sq JOIN location l ON l.id = sq.location_id
                     WHERE sq.product_id = p.id AND l.store_id = ?3 AND l.kind = 'internal') AS stock
             FROM product p LEFT JOIN product_template t ON t.id = p.template_id
             WHERE p.active = 1 AND (p.name LIKE ?1 OR p.name_ar LIKE ?1 OR p.id IN (SELECT product_id FROM product_barcode WHERE code = ?2))
             ORDER BY p.name COLLATE NOCASE LIMIT 30",
            crate::catalog::MAX_PRICE_SQL
        ),
        params![format!("%{q}%"), q, store_id],
    )?;
    let held = reserved_by_product(conn, store_id)?;
    for p in &mut out {
        let pid = p["id"].as_i64().unwrap_or(0);
        p["sale_price"] = json!(crate::catalog::price_for(conn, pid, Some(store_id), customer_id, 1.0)?);
        p["reserved"] = json!(held.get(&pid).copied().unwrap_or(0.0));
    }
    Ok(out)
}

// ---------- commands ----------

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    run(conn, ctx, cmd, args).transpose()
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    if !cmd.starts_with("reservation_") {
        return Ok(None);
    }
    let store = || session_store(ctx.store_id);
    let view = || require_any(ctx, &["reservation.view", "reservation.edit"]);
    let edit = || require(conn, ctx, "reservation.edit", args);
    let id = || arg::<i64>(args, "id");
    let method = || Ok::<String, Error>(arg::<Option<String>>(args, "method")?.unwrap_or_else(cash));
    Ok(Some(match cmd {
        "reservation_list" => {
            view()?;
            sweep(conn, store()?)?;
            json!(list(conn, store()?, &arg::<Option<Filter>>(args, "filter")?.unwrap_or_default())?)
        }
        "reservation_kpis" => {
            view()?;
            sweep(conn, store()?)?;
            kpis(conn, store()?)?
        }
        "reservation_get" => {
            view()?;
            get(conn, ctx, id()?)?
        }
        // Read by the till and the stock screens: units held for customers, per article.
        "reservation_reserved" => {
            require_any(ctx, &["pos.sell", "stock.view", "reservation.view", "reservation.edit"])?;
            let ids: Vec<i64> = arg::<Option<Vec<i64>>>(args, "product_ids")?.unwrap_or_default();
            let all = reserved_by_product(conn, store()?)?;
            let picked: HashMap<String, f64> = all
                .into_iter()
                .filter(|(p, _)| ids.is_empty() || ids.contains(p))
                .map(|(p, q)| (p.to_string(), q))
                .collect();
            json!(picked)
        }
        "reservation_settings" => {
            view()?;
            json!(settings(conn)?)
        }
        "reservation_settings_save" => {
            require(conn, ctx, "admin.settings", args)?;
            let s: Settings = arg(args, "settings")?;
            save_settings(conn, &s)?;
            ctx.audit(conn, "reservation.settings", 0, json!(s))?;
            Value::Null
        }
        "reservation_customers" => {
            edit()?;
            json!(customers(conn, &arg::<Option<String>>(args, "query")?.unwrap_or_default())?)
        }
        "reservation_products" => {
            edit()?;
            json!(products(conn, store()?, arg(args, "customer_id")?, &arg::<Option<String>>(args, "query")?.unwrap_or_default())?)
        }
        "reservation_cash_tills" => {
            edit()?;
            json!(crate::purchase::cash_sources(conn, store()?)?)
        }
        "reservation_save" => {
            edit()?;
            let r: ReservationInput = arg(args, "reservation")?;
            let rid = save(conn, ctx, &r, args)?;
            let lines = json!(r.lines);
            ctx.audit(conn, if r.id.is_some() { "reservation.update" } else { "reservation.create" }, rid, json!({ "lines": lines }))?;
            json!(rid)
        }
        "reservation_deposit" => {
            edit()?;
            let (rid, amount): (i64, i64) = (id()?, arg(args, "amount")?);
            let m = method()?;
            let pid = deposit(conn, ctx, rid, amount, &m, arg(args, "session_id")?)?;
            ctx.audit(conn, "reservation.deposit", rid, json!({ "payment_id": pid, "amount": amount, "method": m }))?;
            json!(pid)
        }
        "reservation_ready" => {
            edit()?;
            let (rid, ready): (i64, bool) = (id()?, arg(args, "ready")?);
            set_ready(conn, ctx, rid, ready)?;
            ctx.audit(conn, "reservation.state", rid, json!({ "ready": ready }))?;
            Value::Null
        }
        "reservation_cancel" => {
            edit()?;
            let rid = id()?;
            let keep: bool = arg::<Option<bool>>(args, "keep_deposit")?.unwrap_or(false);
            if keep && money_of(conn, rid)?.1 > 0 {
                require(conn, ctx, "reservation.cancel_keep_deposit", args)?;
            }
            let note: Option<String> = arg(args, "note")?;
            let m = method()?;
            let amount = cancel(conn, ctx, rid, keep, &m, arg(args, "session_id")?, note.as_deref())?;
            ctx.audit(conn, "reservation.cancel", rid, json!({ "keep_deposit": keep, "amount": amount.abs(), "method": m }))?;
            json!(amount)
        }
        "reservation_pickup_plan" => {
            view()?;
            pickup_plan(conn, ctx, id()?, &method()?)?
        }
        "reservation_pickup" => {
            edit()?;
            let rid = id()?;
            let p: PickupInput = arg::<Option<PickupInput>>(args, "pickup")?.unwrap_or_default();
            let out = pickup(conn, ctx, rid, &p, args)?;
            ctx.audit(conn, "reservation.pickup", rid, json!({ "sale_id": out["id"], "total": out["total"], "deposit": out["applied"] }))?;
            out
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

    fn product(t: &T, name: &str, price: i64, stock: f64) -> i64 {
        call(t, "save_product", json!({ "product": { "id": null, "name": name, "name_ar": null, "barcode": name,
            "sale_price": price, "cost_price": price / 2, "tva_rate": 19, "stock_qty": stock, "min_qty": 0.0 } }))
        .unwrap()
        .as_i64()
        .unwrap()
    }

    fn reserve(t: &T, lines: Value) -> i64 {
        call(t, "reservation_save", json!({ "reservation": { "customer_name": "Client", "customer_phone": "0550 00 00 00",
            "pickup_date": today(), "lines": lines } }))
        .unwrap()
        .as_i64()
        .unwrap()
    }

    fn get(t: &T, id: i64) -> Value {
        call(t, "reservation_get", json!({ "id": id })).unwrap()
    }

    fn drawer(t: &T) -> i64 {
        t.conn
            .query_row(&format!("SELECT {} FROM cash_session cs WHERE cs.state = 'open'", crate::purchase::DRAWER_CASH), [], |r| r.get(0))
            .unwrap()
    }

    fn count(t: &T, sql: &str) -> i64 {
        t.conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn lifecycle_rules_and_free_text_lines() {
        let t = fresh();
        let bag = product(&t, "Sac cuir", 450_000, 3.0);
        assert_eq!(code(call(&t, "reservation_save", json!({ "reservation": { "lines": [{ "product_id": bag, "qty": 1 }] } }))),
                   "res_customer_required");
        assert_eq!(code(call(&t, "reservation_save", json!({ "reservation": { "customer_name": "A", "customer_phone": "1", "lines": [] } }))),
                   "res_lines_required");
        assert_eq!(code(call(&t, "reservation_save", json!({ "reservation": { "customer_name": "A", "customer_phone": "1",
            "lines": [{ "label": "Mouton de l'Aïd", "qty": 1 }] } }))), "res_line_price");
        assert_eq!(code(call(&t, "reservation_save", json!({ "reservation": { "customer_name": "A", "customer_phone": "1",
            "lines": [{ "product_id": bag, "qty": 1.5 }] } }))), "whole_qty");

        let id = reserve(&t, json!([{ "product_id": bag, "qty": 1 }, { "label": "Sac taille XL à commander", "qty": 1, "unit_price": 500_000 }]));
        let d = get(&t, id);
        assert_eq!((d["number"].as_str(), d["state"].as_str()), (Some(format!("RES-{id:05}").as_str()), Some("pending")));
        assert_eq!((d["total"].as_i64(), d["paid"].as_i64()), (Some(950_000), Some(0)));
        let hold = add_days(&today(), 7).unwrap();
        assert_eq!(d["hold_until"].as_str(), Some(hold.as_str()), "hold: pickup date + the days of the settings");

        call(&t, "reservation_ready", json!({ "id": id, "ready": true })).unwrap();
        assert_eq!(code(call(&t, "reservation_ready", json!({ "id": id, "ready": true }))), "res_bad_state:ready>ready");
        call(&t, "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        assert_eq!(code(call(&t, "reservation_pickup", json!({ "id": id, "pickup": { "method": "card" } }))),
                   "res_line_not_linked:Sac taille XL à commander");

        // The item ordered has come: the line now names its article.
        let xl = product(&t, "Sac cuir XL", 500_000, 1.0);
        call(&t, "reservation_save", json!({ "reservation": { "id": id, "customer_name": "Client", "customer_phone": "0550",
            "pickup_date": today(), "lines": [{ "product_id": bag, "qty": 1 }, { "product_id": xl, "label": "Sac taille XL", "qty": 1, "unit_price": 500_000 }] } }))
            .unwrap();
        call(&t, "reservation_pickup", json!({ "id": id, "pickup": { "method": "card" } })).unwrap();
        let d = get(&t, id);
        assert_eq!(d["state"], "picked_up");
        assert!(d["sale_id"].is_i64());
        assert_eq!(code(call(&t, "reservation_deposit", json!({ "id": id, "amount": 100 }))), "res_closed");
        let states: Vec<&str> = d["events"].as_array().unwrap().iter().filter_map(|e| e["state"].as_str()).collect();
        assert_eq!(states, ["pending", "ready", "picked_up"]);
        assert_eq!(count(&t, "SELECT COUNT(*) FROM audit_log WHERE action LIKE 'reservation.%'"), 4);

        // An expired hold without deposit cancels itself; with a deposit it waits for a manager.
        let lone = reserve(&t, json!([{ "product_id": bag, "qty": 1 }]));
        let paid = reserve(&t, json!([{ "product_id": bag, "qty": 1 }]));
        call(&t, "reservation_deposit", json!({ "id": paid, "amount": 50_000, "method": "card" })).unwrap();
        t.conn.execute("UPDATE reservation SET pickup_date = '2020-01-01', hold_until = '2020-01-08' WHERE id IN (?1, ?2)", params![lone, paid]).unwrap();
        let k = call(&t, "reservation_kpis", json!({})).unwrap();
        assert_eq!((k["pending"].as_i64(), k["expired"].as_i64(), k["deposits"].as_i64()), (Some(0), Some(1), Some(50_000)));
        assert_eq!(get(&t, lone)["state"], "cancelled");
        let expired = call(&t, "reservation_list", json!({ "filter": { "state": "expired" } })).unwrap();
        assert_eq!(expired.as_array().unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect::<Vec<_>>(), [paid]);
        let found = call(&t, "reservation_list", json!({ "filter": { "query": "XL" } })).unwrap();
        assert_eq!(found.as_array().unwrap().len(), 1);
    }

    #[test]
    fn deposits_go_into_the_till_and_are_not_revenue() {
        let t = fresh();
        call(&t, "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        let start = drawer(&t);
        let phone = product(&t, "Redmi 13", 3_000_000, 0.0);
        let id = reserve(&t, json!([{ "product_id": phone, "qty": 1 }]));
        call(&t, "reservation_deposit", json!({ "id": id, "amount": 1_000_000, "method": "cash", "session_id": 1 })).unwrap();
        assert_eq!(drawer(&t), start + 1_000_000);
        call(&t, "reservation_deposit", json!({ "id": id, "amount": 200_000, "method": "edahabia" })).unwrap();
        assert_eq!(drawer(&t), start + 1_000_000, "a card payment does not touch the drawer");
        assert_eq!(code(call(&t, "reservation_deposit", json!({ "id": id, "amount": 1, "method": "card", "session_id": 1 }))), "bad_payment");
        assert_eq!(code(call(&t, "reservation_deposit", json!({ "id": id, "amount": 0, "method": "cash" }))), "amount_positive");
        let x = call(&t, "x_report", json!({})).unwrap();
        assert_eq!((x["sales_total"].as_i64(), x["cash_in"].as_i64()), (Some(0), Some(1_000_000)), "a deposit is cash, not a sale");
        let reason: String = t.conn.query_row("SELECT reason FROM cash_movement", [], |r| r.get(0)).unwrap();
        assert!(reason.starts_with(&format!("Acompte réservation RES-{id:05}")));
        assert_eq!(deposits_held(&t.conn, None).unwrap(), 1_200_000);
        assert_eq!(get(&t, id)["paid"], 1_200_000);
    }

    #[test]
    fn pickup_makes_one_sale_and_the_deposit_is_not_counted_twice() {
        let t = fresh();
        call(&t, "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        let start = drawer(&t);
        let bag = product(&t, "Cartable", 250_000, 5.0);
        let id = reserve(&t, json!([{ "product_id": bag, "qty": 2 }]));
        call(&t, "reservation_deposit", json!({ "id": id, "amount": 150_000, "method": "cash", "session_id": 1 })).unwrap();
        assert_eq!(reserved_qty(&t.conn, bag, 1).unwrap(), 2.0);
        let plan = call(&t, "reservation_pickup_plan", json!({ "id": id, "method": "card" })).unwrap();
        assert_eq!((plan["goods"].as_i64(), plan["applied"].as_i64(), plan["to_pay"].as_i64()), (Some(500_000), Some(150_000), Some(350_000)));

        let out = call(&t, "reservation_pickup", json!({ "id": id, "pickup": { "method": "card" } })).unwrap();
        assert_eq!(out["total"], 500_000);
        assert_eq!(count(&t, "SELECT COUNT(*) FROM sale"), 1);
        let pays: Vec<(String, i64)> = t.conn.prepare("SELECT method, amount FROM sale_payment ORDER BY method").unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        assert_eq!(pays, [("card".to_string(), 350_000), ("voucher".to_string(), 150_000)]);
        assert_eq!(crate::stock::qty_in_store(&t.conn, bag, 1).unwrap(), 3.0, "the goods leave the stock at pickup only");
        assert_eq!(reserved_qty(&t.conn, bag, 1).unwrap(), 0.0);
        assert_eq!(deposits_held(&t.conn, None).unwrap(), 0);

        // Revenue once: the sale (goods), not the deposit; the drawer holds the cash deposit once.
        let x = call(&t, "x_report", json!({})).unwrap();
        assert_eq!((x["tickets"].as_i64(), x["sales_total"].as_i64(), x["cash_in"].as_i64()), (Some(1), Some(500_000), Some(150_000)));
        assert_eq!(x["payments"]["cash"], 0);
        assert_eq!(drawer(&t), start + 150_000);
        let day = &now()[..10];
        let income = call(&t, "rep_income", json!({ "filter": { "from": day, "to": day } })).unwrap();
        let total = &income["total"];
        assert_eq!((total["sales_ttc"].as_i64(), total["tickets"].as_i64(), total["tva_total"].as_i64()), (Some(500_000), Some(1), Some(79_832)));

        // Again (a retry): nothing more is sold.
        assert_eq!(code(call(&t, "reservation_pickup", json!({ "id": id, "pickup": { "method": "card" } }))), "res_closed");
        assert_eq!(count(&t, "SELECT COUNT(*) FROM sale"), 1);
    }

    #[test]
    fn pickup_at_a_lower_price_gives_back_what_the_deposit_paid_too_much() {
        let t = fresh();
        call(&t, "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        let start = drawer(&t);
        let sheep = product(&t, "Mouton", 6_000_000, 1.0);
        let id = reserve(&t, json!([{ "product_id": sheep, "qty": 1 }]));
        call(&t, "reservation_deposit", json!({ "id": id, "amount": 6_000_000, "method": "cash", "session_id": 1 })).unwrap();
        t.conn.execute("UPDATE product SET sale_price = 5500000 WHERE id = ?1", [sheep]).unwrap();
        let out = call(&t, "reservation_pickup", json!({ "id": id, "pickup": { "method": "cash", "refund_session_id": 1 } })).unwrap();
        assert_eq!((out["total"].as_i64(), out["applied"].as_i64(), out["excess"].as_i64()), (Some(5_500_000), Some(5_500_000), Some(500_000)));
        assert_eq!(out["stamp_duty"], 0, "nothing paid in cash at pickup");
        assert_eq!(drawer(&t), start + 6_000_000 - 500_000);
        let x = call(&t, "x_report", json!({})).unwrap();
        assert_eq!(x["sales_total"], 5_500_000);
    }

    #[test]
    fn cancel_refunds_or_keeps_the_deposit() {
        let t = fresh();
        call(&t, "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        let start = drawer(&t);
        let bag = product(&t, "Valise", 800_000, 2.0);
        let refunded = reserve(&t, json!([{ "product_id": bag, "qty": 1 }]));
        call(&t, "reservation_deposit", json!({ "id": refunded, "amount": 200_000, "method": "cash", "session_id": 1 })).unwrap();
        let back = call(&t, "reservation_cancel", json!({ "id": refunded, "method": "cash", "session_id": 1 })).unwrap();
        assert_eq!(back, 200_000);
        assert_eq!(drawer(&t), start);
        let d = get(&t, refunded);
        assert_eq!((d["state"].as_str(), d["deposit_outcome"].as_str(), d["paid"].as_i64()), (Some("cancelled"), Some("refunded"), Some(0)));

        let kept = reserve(&t, json!([{ "product_id": bag, "qty": 1 }]));
        call(&t, "reservation_deposit", json!({ "id": kept, "amount": 300_000, "method": "cash", "session_id": 1 })).unwrap();
        assert_eq!(call(&t, "reservation_cancel", json!({ "id": kept, "keep_deposit": true, "note": "Pas venu" })).unwrap(), -300_000);
        assert_eq!(drawer(&t), start + 300_000, "a kept deposit stays in the drawer");
        assert_eq!(get(&t, kept)["deposit_outcome"], "kept");
        let day = today();
        assert_eq!(kept_deposits(&t.conn, Some(1), &day, &day).unwrap(), 300_000);
        assert_eq!(deposits_held(&t.conn, None).unwrap(), 0);
        assert_eq!(count(&t, "SELECT COUNT(*) FROM sale"), 0, "a kept deposit is not a sale");
        assert_eq!(code(call(&t, "reservation_cancel", json!({ "id": kept }))), "res_closed");

        // Not enough cash in the drawer to give the deposit back.
        let big = reserve(&t, json!([{ "product_id": bag, "qty": 1 }]));
        call(&t, "reservation_deposit", json!({ "id": big, "amount": 500_000, "method": "card" })).unwrap();
        t.conn.execute("INSERT INTO cash_movement (session_id, date, kind, amount, reason) VALUES (1, ?1, 'out', ?2, 'x')", params![now(), drawer(&t)]).unwrap();
        assert_eq!(code(call(&t, "reservation_cancel", json!({ "id": big, "method": "cash", "session_id": 1 }))), "not_enough_cash");
        assert_eq!(get(&t, big)["state"], "pending");
    }

    #[test]
    fn reserved_quantities_follow_open_holds_of_the_store() {
        let t = fresh();
        let shoe = product(&t, "Basket 42", 700_000, 3.0);
        let a = reserve(&t, json!([{ "product_id": shoe, "qty": 2 }]));
        let b = reserve(&t, json!([{ "product_id": shoe, "qty": 1 }]));
        assert_eq!(reserved_qty(&t.conn, shoe, 1).unwrap(), 3.0);
        assert_eq!(reserved_by_product(&t.conn, 1).unwrap().get(&shoe), Some(&3.0));
        let shown = call(&t, "reservation_reserved", json!({ "product_ids": [shoe] })).unwrap();
        assert_eq!(shown[shoe.to_string()], 3.0);
        assert_eq!(reserved_qty(&t.conn, shoe, 2).unwrap(), 0.0, "another store holds nothing");
        call(&t, "reservation_cancel", json!({ "id": b })).unwrap();
        assert_eq!(reserved_qty(&t.conn, shoe, 1).unwrap(), 2.0);
        t.conn.execute("UPDATE reservation SET hold_until = '2020-01-01' WHERE id = ?1", [a]).unwrap();
        assert_eq!(reserved_qty(&t.conn, shoe, 1).unwrap(), 0.0, "an expired hold frees the units");
        assert_eq!(crate::stock::qty_in_store(&t.conn, shoe, 1).unwrap(), 3.0, "reserved units never leave the stock");
    }

    #[test]
    fn agreed_prices_stay_under_the_legal_maximum_and_are_approved() {
        let t = fresh();
        let oil = product(&t, "Huile 5 L", 65_000, 10.0);
        t.conn.execute("UPDATE product SET max_price = 70000 WHERE id = ?1", [oil]).unwrap();
        assert_eq!(code(call(&t, "reservation_save", json!({ "reservation": { "customer_name": "A", "customer_phone": "1",
            "lines": [{ "product_id": oil, "qty": 2, "unit_price": 75_000 }] } }))), "sale_above_max_price");
        let id = reserve(&t, json!([{ "product_id": oil, "qty": 2, "unit_price": 60_000 }]));
        let approver: Option<i64> = t.conn.query_row("SELECT price_approved_by FROM reservation WHERE id = ?1", [id], |r| r.get(0)).unwrap();
        assert!(approver.is_some(), "a price other than today's is a price change");
        let value = |role: &str, action: &str| -> String {
            t.conn.query_row(
                "SELECT p.value FROM role_permission p JOIN role r ON r.id = p.role_id WHERE r.code = ?1 AND p.action = ?2",
                params![role, action], |r| r.get(0)).unwrap()
        };
        assert_eq!(value("cashier", "reservation.edit"), "yes");
        assert_eq!(value("cashier", "reservation.cancel_keep_deposit"), "approval");
        assert_eq!(value("manager", "reservation.cancel_keep_deposit"), "yes");
        assert_eq!(value("stock", "reservation.edit"), "no");
    }
}
