// Customers: the credit notebook ("carnet"), loyalty points, statements, aged debts, reminders and invoices.
// customer.balance (what the customer owes, centimes) and customer.points are never written by hand:
// every change is a customer_entry / loyalty_entry row, applied by a trigger, so the history always adds up.
use crate::api::arg;
use crate::auth::{require, require_any, Ctx};
use crate::db::{now, user_err, Result};
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

// History rebuilt from the data of the earlier versions: credit sales, payments (audit log), then whatever
// the balance holds beyond them, as an opening entry. Kept apart so a test can replay it.
macro_rules! notebook_backfill {
    () => {
        r#"
INSERT INTO customer_entry (customer_id, date, kind, amount, sale_id, session_id, user_id)
    SELECT s.customer_id, s.date, CASE WHEN s.kind = 'refund' THEN 'refund' ELSE 'sale' END, p.amount, s.id, s.session_id, s.user_id
    FROM sale_payment p JOIN sale s ON s.id = p.sale_id
    WHERE p.method = 'credit' AND s.customer_id IS NOT NULL AND p.amount <> 0;
INSERT INTO customer_entry (customer_id, date, kind, amount, session_id, method, user_id)
    SELECT c.id, a.date, 'payment', -CAST(json_extract(a.details, '$.amount') AS INTEGER),
           (SELECT cs.id FROM cash_session cs WHERE cs.id = json_extract(a.details, '$.session_id')), 'cash', a.user_id
    FROM audit_log a JOIN customer c ON c.id = CAST(a.target AS INTEGER)
    WHERE a.action = 'customer.payment' AND json_valid(a.details) AND json_extract(a.details, '$.amount') > 0;
INSERT INTO customer_entry (customer_id, date, kind, amount)
    SELECT c.id, COALESCE((SELECT datetime(MIN(e.date), '-1 second') FROM customer_entry e WHERE e.customer_id = c.id), datetime('now', 'localtime')),
           'opening', c.balance - COALESCE((SELECT SUM(e.amount) FROM customer_entry e WHERE e.customer_id = c.id), 0)
    FROM customer c
    WHERE c.balance <> COALESCE((SELECT SUM(e.amount) FROM customer_entry e WHERE e.customer_id = c.id), 0);

"#
    };
}

pub const MIGRATION: &str = concat!(r#"
ALTER TABLE customer ADD COLUMN address TEXT;
ALTER TABLE customer ADD COLUMN kind TEXT NOT NULL DEFAULT 'person' CHECK (kind IN ('person', 'reseller', 'company'));
ALTER TABLE customer ADD COLUMN nif TEXT;
ALTER TABLE customer ADD COLUMN rc TEXT;
ALTER TABLE customer ADD COLUMN nis TEXT;
ALTER TABLE customer ADD COLUMN ai TEXT;
ALTER TABLE customer ADD COLUMN credit_allowed INTEGER NOT NULL DEFAULT 1;
ALTER TABLE customer ADD COLUMN price_list_id INTEGER REFERENCES price_list(id);
ALTER TABLE customer ADD COLUMN notes TEXT;
ALTER TABLE customer ADD COLUMN active INTEGER NOT NULL DEFAULT 1;
ALTER TABLE customer ADD COLUMN created TEXT;
ALTER TABLE customer ADD COLUMN reminded TEXT;
CREATE INDEX customer_name_idx ON customer(name);
CREATE INDEX customer_phone_idx ON customer(phone);

INSERT OR IGNORE INTO setting (key, value) VALUES
    ('loyalty_enabled', '1'),
    ('loyalty_cents_per_point', '10000'),
    ('points_value', '100'),
    ('loyalty_min_redeem', '0'),
    ('credit_reminder_days', '30');

-- The notebook: + the customer owes more (credit sale, opening debt), - less (payment, refund to the balance).
CREATE TABLE customer_entry (
    id          INTEGER PRIMARY KEY,
    customer_id INTEGER NOT NULL REFERENCES customer(id),
    date        TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('opening', 'sale', 'payment', 'refund', 'adjust')),
    amount      INTEGER NOT NULL,
    sale_id     INTEGER REFERENCES sale(id),
    session_id  INTEGER REFERENCES cash_session(id),
    method      TEXT,
    note        TEXT,
    user_id     INTEGER REFERENCES app_user(id)
);
CREATE INDEX customer_entry_customer_idx ON customer_entry(customer_id, date);
CREATE INDEX customer_entry_sale_idx ON customer_entry(sale_id);

"#, notebook_backfill!(), r#"
CREATE TRIGGER customer_entry_apply AFTER INSERT ON customer_entry
BEGIN UPDATE customer SET balance = balance + NEW.amount WHERE id = NEW.customer_id; END;
CREATE TRIGGER customer_entry_no_update BEFORE UPDATE ON customer_entry
BEGIN SELECT RAISE(ABORT, 'customer_entry_is_append_only'); END;
CREATE TRIGGER customer_entry_no_delete BEFORE DELETE ON customer_entry
BEGIN SELECT RAISE(ABORT, 'customer_entry_is_append_only'); END;

-- Loyalty points: earn (sale), redeem (paid with points), return / cancel (refund), opening, adjust.
CREATE TABLE loyalty_entry (
    id          INTEGER PRIMARY KEY,
    customer_id INTEGER NOT NULL REFERENCES customer(id),
    date        TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('opening', 'earn', 'redeem', 'return', 'cancel', 'adjust')),
    points      INTEGER NOT NULL,
    sale_id     INTEGER REFERENCES sale(id),
    note        TEXT,
    user_id     INTEGER REFERENCES app_user(id)
);
CREATE INDEX loyalty_entry_customer_idx ON loyalty_entry(customer_id, date);
CREATE INDEX loyalty_entry_sale_idx ON loyalty_entry(sale_id);
INSERT INTO loyalty_entry (customer_id, date, kind, points)
    SELECT id, datetime('now', 'localtime'), 'opening', points FROM customer WHERE points <> 0;
CREATE TRIGGER loyalty_entry_apply AFTER INSERT ON loyalty_entry
BEGIN UPDATE customer SET points = points + NEW.points WHERE id = NEW.customer_id; END;
CREATE TRIGGER loyalty_entry_no_update BEFORE UPDATE ON loyalty_entry
BEGIN SELECT RAISE(ABORT, 'loyalty_entry_is_append_only'); END;
CREATE TRIGGER loyalty_entry_no_delete BEFORE DELETE ON loyalty_entry
BEGIN SELECT RAISE(ABORT, 'loyalty_entry_is_append_only'); END;

-- Promotions, applied by the till on each line (the best one wins). No store row = every store.
-- value: percent -> hundredths of a percent (1250 = 12,5 %); amount -> centimes off per unit;
-- bundle -> price of bundle_qty units. buy_get: buy_qty paid + free_qty free.
-- days: ISO week days that apply ('1' = Monday … '7' = Sunday), NULL = every day; times 'HH:MM'.
CREATE TABLE promotion (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('percent', 'amount', 'buy_get', 'bundle')),
    value      INTEGER NOT NULL DEFAULT 0 CHECK (value >= 0),
    buy_qty    INTEGER NOT NULL DEFAULT 0,
    free_qty   INTEGER NOT NULL DEFAULT 0,
    bundle_qty INTEGER NOT NULL DEFAULT 0,
    date_from  TEXT,
    date_to    TEXT,
    days       TEXT,
    time_from  TEXT,
    time_to    TEXT,
    active     INTEGER NOT NULL DEFAULT 1,
    created    TEXT
);
CREATE TABLE promotion_store (
    promotion_id INTEGER NOT NULL REFERENCES promotion(id) ON DELETE CASCADE,
    store_id     INTEGER NOT NULL REFERENCES store(id),
    PRIMARY KEY (promotion_id, store_id)
);
CREATE TABLE promotion_target (
    promotion_id INTEGER NOT NULL REFERENCES promotion(id) ON DELETE CASCADE,
    kind         TEXT NOT NULL CHECK (kind IN ('product', 'category', 'brand')),
    target_id    INTEGER NOT NULL,
    PRIMARY KEY (promotion_id, kind, target_id)
);
CREATE INDEX promotion_target_idx ON promotion_target(kind, target_id);

ALTER TABLE sale_line ADD COLUMN promo_discount INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sale_line ADD COLUMN promotion_id INTEGER REFERENCES promotion(id);

-- Invoices made from a ticket for a business customer; numbers follow each other without gaps.
CREATE TABLE customer_invoice (
    id          INTEGER PRIMARY KEY,
    number      INTEGER NOT NULL UNIQUE,
    sale_id     INTEGER NOT NULL UNIQUE REFERENCES sale(id),
    customer_id INTEGER NOT NULL REFERENCES customer(id),
    date        TEXT NOT NULL,
    user_id     INTEGER REFERENCES app_user(id)
);
"#);

// Invoice numbers restart each year (2027/00001): the number is unique within the year of its date.
pub const MIGRATION_2: &str = r#"
CREATE TABLE customer_invoice_new (
    id          INTEGER PRIMARY KEY,
    number      INTEGER NOT NULL,
    sale_id     INTEGER NOT NULL UNIQUE REFERENCES sale(id),
    customer_id INTEGER NOT NULL REFERENCES customer(id),
    date        TEXT NOT NULL,
    user_id     INTEGER REFERENCES app_user(id)
);
INSERT INTO customer_invoice_new (id, number, sale_id, customer_id, date, user_id)
    SELECT id, number, sale_id, customer_id, date, user_id FROM customer_invoice;
DROP TABLE customer_invoice;
ALTER TABLE customer_invoice_new RENAME TO customer_invoice;
CREATE UNIQUE INDEX customer_invoice_year_number ON customer_invoice(substr(date, 1, 4), number);
"#;

pub const KINDS: [&str; 3] = ["person", "reseller", "company"];
pub const PAYMENT_METHODS: [&str; 6] = ["cash", "card", "edahabia", "baridimob", "transfer", "cheque"];

pub(crate) fn setting_i64(conn: &Connection, key: &str, default: i64) -> Result<i64> {
    let v: Option<String> =
        conn.prepare_cached("SELECT value FROM setting WHERE key = ?1")?.query_row([key], |r| r.get(0)).optional()?;
    Ok(v.and_then(|v| v.trim().parse().ok()).unwrap_or(default))
}

fn set_setting(conn: &Connection, key: &str, value: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, value.to_string()],
    )?;
    Ok(())
}

fn blank(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(String::from)
}

// Algerian tax ids, typed with or without spaces: NIF 15 digits (20 on the new cards), NIS 15, article d'imposition 11.
// Returns them without spaces; the RC (letters, slashes) is free text.
pub fn tax_ids(nif: &Option<String>, nis: &Option<String>, ai: &Option<String>) -> Result<[Option<String>; 3]> {
    let digits = |v: &Option<String>, lens: &[usize], code: &str| -> Result<Option<String>> {
        let Some(v) = blank(v) else { return Ok(None) };
        let v: String = v.chars().filter(|c| !c.is_whitespace()).collect();
        if !v.chars().all(|c| c.is_ascii_digit()) || !lens.contains(&v.len()) {
            return user_err(code);
        }
        Ok(Some(v))
    };
    Ok([digits(nif, &[15, 20], "bad_nif")?, digits(nis, &[15], "bad_nis")?, digits(ai, &[11], "bad_ai")?])
}

fn day_of(date: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(date.get(..10)?, "%Y-%m-%d").ok()
}

fn check_day(d: &Option<String>) -> Result<Option<String>> {
    match blank(d) {
        Some(s) if NaiveDate::parse_from_str(&s, "%Y-%m-%d").is_err() => user_err("bad_dates"),
        other => Ok(other),
    }
}

/// What customers owe the shop now (centimes): the sum of positive balances.
/// Advances paid by customers (negative balances) are not counted: they are a debt of the shop.
/// Same as `SELECT COALESCE(SUM(balance), 0) FROM customer WHERE balance > 0`.
pub fn customer_receivables_total(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT COALESCE(SUM(balance), 0) FROM customer WHERE balance > 0", [], |r| r.get(0))?)
}

// ---------- ledgers ----------

pub struct Entry<'a> {
    pub customer_id: i64,
    pub kind: &'a str,
    pub amount: i64,
    pub sale_id: Option<i64>,
    pub session_id: Option<i64>,
    pub method: Option<&'a str>,
    pub note: Option<&'a str>,
    pub user_id: Option<i64>,
    pub date: Option<String>,
}

impl<'a> Entry<'a> {
    pub fn new(customer_id: i64, kind: &'a str, amount: i64) -> Self {
        Entry { customer_id, kind, amount, sale_id: None, session_id: None, method: None, note: None, user_id: None, date: None }
    }
}

pub fn add_entry(conn: &Connection, e: &Entry) -> Result<i64> {
    conn.execute(
        "INSERT INTO customer_entry (customer_id, date, kind, amount, sale_id, session_id, method, note, user_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![e.customer_id, e.date.clone().unwrap_or_else(now), e.kind, e.amount, e.sale_id, e.session_id, e.method, e.note, e.user_id],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn add_points(conn: &Connection, customer_id: i64, kind: &str, points: i64, sale_id: Option<i64>, user_id: Option<i64>, note: Option<&str>) -> Result<()> {
    if points == 0 {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO loyalty_entry (customer_id, date, kind, points, sale_id, note, user_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![customer_id, now(), kind, points, sale_id, note, user_id],
    )?;
    Ok(())
}

// ---------- loyalty settings ----------

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LoyaltySettings {
    pub enabled: bool,
    // 1 point for each `cents_per_point` centimes spent.
    pub cents_per_point: i64,
    // What one point is worth when paying, in centimes.
    pub points_value: i64,
    // Points needed before paying with points.
    pub min_redeem: i64,
    // A debt older than this (days) goes to the reminder list.
    pub reminder_days: i64,
}

pub fn loyalty_settings(conn: &Connection) -> Result<LoyaltySettings> {
    Ok(LoyaltySettings {
        enabled: setting_i64(conn, "loyalty_enabled", 1)? != 0,
        cents_per_point: setting_i64(conn, "loyalty_cents_per_point", 10_000)?.max(1),
        points_value: setting_i64(conn, "points_value", 100)?.max(1),
        min_redeem: setting_i64(conn, "loyalty_min_redeem", 0)?.max(0),
        reminder_days: setting_i64(conn, "credit_reminder_days", 30)?.max(1),
    })
}

pub fn save_loyalty_settings(conn: &Connection, s: &LoyaltySettings) -> Result<()> {
    if s.cents_per_point < 1 || s.points_value < 1 || s.min_redeem < 0 || !(1..=3650).contains(&s.reminder_days) {
        return user_err("bad_settings");
    }
    let tx = conn.unchecked_transaction()?;
    set_setting(&tx, "loyalty_enabled", s.enabled as i64)?;
    set_setting(&tx, "loyalty_cents_per_point", s.cents_per_point)?;
    set_setting(&tx, "points_value", s.points_value)?;
    set_setting(&tx, "loyalty_min_redeem", s.min_redeem)?;
    set_setting(&tx, "credit_reminder_days", s.reminder_days)?;
    tx.commit()?;
    Ok(())
}

// ---------- customers ----------

fn yes() -> bool {
    true
}

fn person() -> String {
    "person".into()
}

#[derive(Deserialize, Debug, Clone)]
pub struct CustomerInput {
    pub id: Option<i64>,
    pub name: String,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub loyalty_card: Option<String>,
    #[serde(default = "person")]
    pub kind: String,
    #[serde(default)]
    pub nif: Option<String>,
    #[serde(default)]
    pub rc: Option<String>,
    #[serde(default)]
    pub nis: Option<String>,
    #[serde(default)]
    pub ai: Option<String>,
    #[serde(default = "yes")]
    pub credit_allowed: bool,
    #[serde(default)]
    pub credit_limit: i64,
    #[serde(default)]
    pub price_list_id: Option<i64>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default = "yes")]
    pub active: bool,
}

const COLS: &str = "c.id, c.name, c.phone, c.address, c.loyalty_card, c.kind, c.nif, c.rc, c.nis, c.ai, c.credit_allowed,
    c.credit_limit, c.price_list_id, c.notes, c.active, c.balance, c.points, c.created, c.reminded,
    (SELECT name FROM price_list WHERE id = c.price_list_id)";

fn customer_row(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    let limit: i64 = r.get(11)?;
    let balance: i64 = r.get(15)?;
    let allowed: bool = r.get(10)?;
    Ok(json!({
        "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "phone": r.get::<_, Option<String>>(2)?,
        "address": r.get::<_, Option<String>>(3)?, "loyalty_card": r.get::<_, Option<String>>(4)?,
        "kind": r.get::<_, String>(5)?, "nif": r.get::<_, Option<String>>(6)?, "rc": r.get::<_, Option<String>>(7)?,
        "nis": r.get::<_, Option<String>>(8)?, "ai": r.get::<_, Option<String>>(9)?, "credit_allowed": allowed,
        "credit_limit": limit, "price_list_id": r.get::<_, Option<i64>>(12)?, "notes": r.get::<_, Option<String>>(13)?,
        "active": r.get::<_, bool>(14)?, "balance": balance, "points": r.get::<_, i64>(16)?,
        "created": r.get::<_, Option<String>>(17)?, "reminded": r.get::<_, Option<String>>(18)?,
        "price_list": r.get::<_, Option<String>>(19)?,
        "over_limit": balance > 0 && ((limit > 0 && balance > limit) || !allowed),
    }))
}

/// filter: all (active), debt, over_limit, advance (negative balance), inactive.
pub fn list_customers(conn: &Connection, query: &str, filter: &str) -> Result<Value> {
    let q = query.trim();
    let cond = match filter {
        "debt" => "c.active = 1 AND c.balance > 0",
        "over_limit" => "c.active = 1 AND c.balance > 0 AND ((c.credit_limit > 0 AND c.balance > c.credit_limit) OR c.credit_allowed = 0)",
        "advance" => "c.balance < 0",
        "inactive" => "c.active = 0",
        "any" => "1",
        _ => "c.active = 1",
    };
    let rows: Vec<Value> = conn
        .prepare(&format!(
            "SELECT {COLS} FROM customer c
             WHERE {cond} AND (?1 = '' OR c.name LIKE ?2 OR c.phone LIKE ?2 OR c.loyalty_card = ?1 OR c.nif = ?1)
             ORDER BY c.name COLLATE NOCASE LIMIT 500"
        ))?
        .query_map(params![q, format!("%{q}%")], customer_row)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Value::Array(rows))
}

pub fn customer_json(conn: &Connection, id: i64) -> Result<Value> {
    conn.query_row(&format!("SELECT {COLS} FROM customer c WHERE c.id = ?1"), [id], customer_row)
        .optional()?
        .map_or_else(|| user_err("unknown_customer"), Ok)
}

pub fn customer_by_card(conn: &Connection, code: &str) -> Result<Option<Value>> {
    let code = code.trim();
    if code.is_empty() {
        return Ok(None);
    }
    Ok(conn
        .query_row(&format!("SELECT {COLS} FROM customer c WHERE c.active = 1 AND c.loyalty_card = ?1"), [code], customer_row)
        .optional()?)
}

pub fn get_customer(conn: &Connection, id: i64) -> Result<Value> {
    let mut c = customer_json(conn, id)?;
    let (count, total, last): (i64, i64, Option<String>) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(total), 0), MAX(date) FROM sale WHERE customer_id = ?1 AND kind = 'sale'",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let last_payment: Option<String> = conn.query_row(
        "SELECT MAX(date) FROM customer_entry WHERE customer_id = ?1 AND kind = 'payment'",
        [id],
        |r| r.get(0),
    )?;
    let today = crate::db::local_now().date();
    let aged = aging(conn, today, Some(id))?.into_iter().next();
    let o = c.as_object_mut().unwrap();
    o.insert("sales_count".into(), json!(count));
    o.insert("sales_total".into(), json!(total));
    o.insert("last_visit".into(), json!(last));
    o.insert("last_payment".into(), json!(last_payment));
    o.insert("aged".into(), json!(aged));
    Ok(c)
}

fn is_constraint(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::ConstraintViolation)
}

pub fn save_customer(conn: &Connection, c: &CustomerInput) -> Result<i64> {
    let name = c.name.trim();
    if name.is_empty() {
        return user_err("name_required");
    }
    if !KINDS.contains(&c.kind.as_str()) {
        return user_err("bad_kind");
    }
    if c.credit_limit < 0 {
        return user_err("bad_limit");
    }
    let [nif, nis, ai] = tax_ids(&c.nif, &c.nis, &c.ai)?;
    if c.kind == "company" && nif.is_none() {
        return user_err("nif_required");
    }
    let price_list = if c.kind == "reseller" { c.price_list_id } else { None };
    if let Some(pl) = price_list {
        let ok: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM price_list WHERE id = ?1)", [pl], |r| r.get(0))?;
        if !ok {
            return user_err("unknown_price_list");
        }
    }
    let values = params![
        name, blank(&c.phone), blank(&c.address), blank(&c.loyalty_card), c.kind, nif, blank(&c.rc), nis, ai,
        c.credit_allowed, c.credit_limit, price_list, blank(&c.notes), c.active
    ];
    let done = match c.id {
        Some(id) => conn
            .execute(
                &format!(
                    "UPDATE customer SET name=?1, phone=?2, address=?3, loyalty_card=?4, kind=?5, nif=?6, rc=?7, nis=?8, ai=?9,
                            credit_allowed=?10, credit_limit=?11, price_list_id=?12, notes=?13, active=?14 WHERE id = {id}"
                ),
                values,
            )
            .map(|n| if n == 0 { None } else { Some(id) }),
        None => conn
            .execute(
                &format!(
                    "INSERT INTO customer (name, phone, address, loyalty_card, kind, nif, rc, nis, ai, credit_allowed, credit_limit,
                                           price_list_id, notes, active, created)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, '{}')",
                    now()
                ),
                values,
            )
            .map(|_| Some(conn.last_insert_rowid())),
    };
    match done {
        Err(e) if is_constraint(&e) => user_err("card_taken"),
        Err(e) => Err(e.into()),
        Ok(None) => user_err("unknown_customer"),
        Ok(Some(id)) => Ok(id),
    }
}

// A reseller buys at the prices of their own list (wholesale), from the first unit, while the list runs.
pub fn reseller_price(conn: &Connection, customer_id: Option<i64>, product_id: i64) -> Result<Option<i64>> {
    let Some(cid) = customer_id else { return Ok(None) };
    Ok(conn
        .prepare_cached(
            "SELECT MIN(i.price) FROM customer c JOIN price_list l ON l.id = c.price_list_id
             JOIN price_list_item i ON i.price_list_id = l.id
             WHERE c.id = ?1 AND c.kind = 'reseller' AND i.product_id = ?2 AND l.active = 1
               AND (l.date_from IS NULL OR l.date_from <= date('now', 'localtime'))
               AND (l.date_to IS NULL OR l.date_to >= date('now', 'localtime'))",
        )?
        .query_row(params![cid, product_id], |r| r.get(0))?)
}

// Debt taken from the paper notebook, or a correction; audited by the caller.
pub fn adjust_balance(conn: &Connection, ctx: &Ctx, id: i64, amount: i64, note: &str, date: &Option<String>, opening: bool) -> Result<i64> {
    customer_json(conn, id)?;
    if amount == 0 {
        return user_err("amount_positive");
    }
    if note.trim().is_empty() {
        return user_err("reason_required");
    }
    let day = check_day(date)?;
    if day.as_deref().is_some_and(|d| d > crate::db::local_now().format("%Y-%m-%d").to_string().as_str()) {
        return user_err("bad_dates");
    }
    let mut e = Entry::new(id, if opening { "opening" } else { "adjust" }, amount);
    e.note = Some(note.trim());
    e.user_id = Some(ctx.user_id);
    e.date = day.map(|d| format!("{d} 12:00:00"));
    add_entry(conn, &e)
}

pub fn remind(conn: &Connection, id: i64) -> Result<()> {
    if conn.execute("UPDATE customer SET reminded = ?1 WHERE id = ?2", params![now(), id])? == 0 {
        return user_err("unknown_customer");
    }
    Ok(())
}

// ---------- statement ----------

/// The notebook page of a customer between two days (inclusive): opening, each entry with the balance after it, closing.
/// Balances are counted back from the current balance, so the page always ends on what the customer owes today.
pub fn statement(conn: &Connection, id: i64, from: &Option<String>, to: &Option<String>) -> Result<Value> {
    let customer = customer_json(conn, id)?;
    let (from, to) = (check_day(from)?, check_day(to)?);
    let balance = customer["balance"].as_i64().unwrap_or(0);
    let after_from: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount), 0) FROM customer_entry WHERE customer_id = ?1 AND (?2 IS NULL OR substr(date, 1, 10) >= ?2)",
        params![id, from],
        |r| r.get(0),
    )?;
    let opening = balance - after_from;
    let mut running = opening;
    let mut rows = Vec::new();
    let (mut debit, mut credit) = (0, 0);
    let mut stmt = conn.prepare(
        "SELECT e.id, e.date, e.kind, e.amount, e.sale_id, e.method, e.note, u.name, s.total, s.origin_id
         FROM customer_entry e LEFT JOIN app_user u ON u.id = e.user_id LEFT JOIN sale s ON s.id = e.sale_id
         WHERE e.customer_id = ?1 AND (?2 IS NULL OR substr(e.date, 1, 10) >= ?2) AND (?3 IS NULL OR substr(e.date, 1, 10) <= ?3)
         ORDER BY e.date, e.id",
    )?;
    let entries = stmt.query_map(params![id, from, to], |r| {
        Ok((
            r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, Option<i64>>(4)?,
            r.get::<_, Option<String>>(5)?, r.get::<_, Option<String>>(6)?, r.get::<_, Option<String>>(7)?,
            r.get::<_, Option<i64>>(8)?, r.get::<_, Option<i64>>(9)?,
        ))
    })?;
    for e in entries {
        let (eid, date, kind, amount, sale_id, method, note, user, ticket_total, origin_id) = e?;
        running += amount;
        if amount > 0 { debit += amount } else { credit -= amount }
        rows.push(json!({ "id": eid, "date": date, "kind": kind, "amount": amount, "balance": running, "sale_id": sale_id,
                          "method": method, "note": note, "user": user, "ticket_total": ticket_total, "origin_id": origin_id }));
    }
    Ok(json!({ "customer": customer, "from": from, "to": to, "opening": opening, "debit": debit, "credit": credit,
               "closing": running, "entries": rows }))
}

// ---------- aged debts ----------

#[derive(Serialize, Debug, Clone, Default)]
pub struct Aged {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub balance: i64,
    pub credit_limit: i64,
    pub credit_allowed: bool,
    pub d0_30: i64,
    pub d31_60: i64,
    pub d60: i64,
    // Age in days of the oldest unpaid credit.
    pub oldest_days: i64,
    pub last_payment: Option<String>,
    pub reminded: Option<String>,
}

/// What each customer owes, split by age. Payments settle the oldest credit first,
/// so what is still owed is made of the most recent credit sales.
pub fn aging(conn: &Connection, as_of: NaiveDate, only: Option<i64>) -> Result<Vec<Aged>> {
    let mut out: Vec<Aged> = conn
        .prepare(
            "SELECT c.id, c.name, c.phone, c.balance, c.credit_limit, c.credit_allowed, c.reminded,
                    (SELECT MAX(date) FROM customer_entry e WHERE e.customer_id = c.id AND e.kind = 'payment')
             FROM customer c WHERE c.balance > 0 AND (?1 IS NULL OR c.id = ?1) ORDER BY c.balance DESC",
        )?
        .query_map([only], |r| {
            Ok(Aged {
                id: r.get(0)?, name: r.get(1)?, phone: r.get(2)?, balance: r.get(3)?, credit_limit: r.get(4)?,
                credit_allowed: r.get(5)?, reminded: r.get(6)?, last_payment: r.get(7)?, ..Default::default()
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut debits = conn.prepare_cached(
        "SELECT date, amount FROM customer_entry WHERE customer_id = ?1 AND amount > 0 ORDER BY date DESC, id DESC",
    )?;
    for a in out.iter_mut() {
        let mut left = a.balance;
        let rows: Vec<(String, i64)> = debits.query_map([a.id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        for (date, amount) in rows {
            if left <= 0 {
                break;
            }
            let take = amount.min(left);
            left -= take;
            let days = day_of(&date).map_or(0, |d| (as_of - d).num_days().max(0));
            a.oldest_days = a.oldest_days.max(days);
            match days {
                0..=30 => a.d0_30 += take,
                31..=60 => a.d31_60 += take,
                _ => a.d60 += take,
            }
        }
        // A balance with no history behind it (written before the notebook existed) counts as old.
        if left > 0 {
            a.d60 += left;
            a.oldest_days = a.oldest_days.max(61);
        }
    }
    Ok(out)
}

pub fn aged_report(conn: &Connection, as_of: NaiveDate) -> Result<Value> {
    let rows = aging(conn, as_of, None)?;
    let sum = |f: fn(&Aged) -> i64| rows.iter().map(f).sum::<i64>();
    Ok(json!({
        "rows": rows,
        "total": sum(|a| a.balance), "d0_30": sum(|a| a.d0_30), "d31_60": sum(|a| a.d31_60), "d60": sum(|a| a.d60),
        "advances": conn.query_row("SELECT COALESCE(-SUM(balance), 0) FROM customer WHERE balance < 0", [], |r| r.get::<_, i64>(0))?,
    }))
}

/// Customers to call: a debt older than the setting, over their limit, or no payment for that long.
pub fn reminders(conn: &Connection, as_of: NaiveDate) -> Result<Value> {
    let days = loyalty_settings(conn)?.reminder_days;
    let rows: Vec<Value> = aging(conn, as_of, None)?
        .into_iter()
        .filter_map(|a| {
            let over = !a.credit_allowed || (a.credit_limit > 0 && a.balance > a.credit_limit);
            let since_payment = a.last_payment.as_deref().and_then(day_of).map(|d| (as_of - d).num_days());
            let silent = since_payment.is_none_or(|n| n >= days) && a.oldest_days >= days;
            let late = a.oldest_days >= days;
            if !(over || late || silent) {
                return None;
            }
            let reminded_days = a.reminded.as_deref().and_then(day_of).map(|d| (as_of - d).num_days());
            Some(json!({ "customer": a, "over_limit": over, "late": late, "since_payment": since_payment,
                         "reminded_days": reminded_days }))
        })
        .collect();
    Ok(json!({ "days": days, "rows": rows }))
}

// ---------- loyalty history ----------

pub fn loyalty_history(conn: &Connection, id: i64) -> Result<Value> {
    customer_json(conn, id)?;
    let rows: Vec<Value> = conn
        .prepare(
            "SELECT e.id, e.date, e.kind, e.points, e.sale_id, e.note, u.name FROM loyalty_entry e
             LEFT JOIN app_user u ON u.id = e.user_id WHERE e.customer_id = ?1 ORDER BY e.date DESC, e.id DESC LIMIT 500",
        )?
        .query_map([id], |r| {
            Ok(json!({ "id": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
                       "points": r.get::<_, i64>(3)?, "sale_id": r.get::<_, Option<i64>>(4)?,
                       "note": r.get::<_, Option<String>>(5)?, "user": r.get::<_, Option<String>>(6)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Value::Array(rows))
}

pub fn adjust_points(conn: &Connection, ctx: &Ctx, id: i64, points: i64, note: &str) -> Result<()> {
    let c = customer_json(conn, id)?;
    if points == 0 {
        return user_err("amount_positive");
    }
    if note.trim().is_empty() {
        return user_err("reason_required");
    }
    if c["points"].as_i64().unwrap_or(0) + points < 0 {
        return user_err("not_enough_points");
    }
    add_points(conn, id, "adjust", points, None, Some(ctx.user_id), Some(note.trim()))
}

// ---------- sales of a customer and invoices ----------

pub fn customer_sales(conn: &Connection, id: i64) -> Result<Value> {
    let rows: Vec<Value> = conn
        .prepare(
            "SELECT s.id, s.date, s.kind, s.total, st.name, i.number, i.date,
                    COALESCE((SELECT SUM(amount) FROM sale_payment p WHERE p.sale_id = s.id AND p.method = 'credit'), 0)
             FROM sale s LEFT JOIN store st ON st.id = s.store_id LEFT JOIN customer_invoice i ON i.sale_id = s.id
             WHERE s.customer_id = ?1 ORDER BY s.id DESC LIMIT 200",
        )?
        .query_map([id], |r| {
            Ok(json!({ "id": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
                       "total": r.get::<_, i64>(3)?, "store": r.get::<_, Option<String>>(4)?,
                       "invoice": r.get::<_, Option<i64>>(5)?, "invoice_date": r.get::<_, Option<String>>(6)?,
                       "credit": r.get::<_, i64>(7)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Value::Array(rows))
}

pub fn list_invoices(conn: &Connection, customer_id: Option<i64>) -> Result<Value> {
    let rows: Vec<Value> = conn
        .prepare(
            "SELECT i.number, i.date, i.sale_id, c.id, c.name, s.total, s.kind = 'refund' FROM customer_invoice i
             JOIN customer c ON c.id = i.customer_id JOIN sale s ON s.id = i.sale_id
             WHERE ?1 IS NULL OR i.customer_id = ?1 ORDER BY i.date DESC, i.number DESC LIMIT 500",
        )?
        .query_map([customer_id], |r| {
            Ok(json!({ "number": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?, "sale_id": r.get::<_, i64>(2)?,
                       "customer_id": r.get::<_, i64>(3)?, "customer": r.get::<_, String>(4)?, "total": r.get::<_, i64>(5)?,
                       "credit_note": r.get::<_, bool>(6)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Value::Array(rows))
}

/// The invoice of a ticket: made once (next number), then the same invoice is given again.
/// customer_id is needed only when the ticket was made without a customer.
pub fn invoice(conn: &Connection, ctx: &Ctx, sale_id: i64, customer_id: Option<i64>) -> Result<(Value, bool)> {
    let existing: Option<(i64, String, i64)> = conn
        .query_row("SELECT number, date, customer_id FROM customer_invoice WHERE sale_id = ?1", [sale_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;
    let created = existing.is_none();
    let (number, date, cid) = match existing {
        Some(x) => x,
        None => {
            let row: Option<(String, Option<i64>)> = conn
                .query_row("SELECT kind, customer_id FROM sale WHERE id = ?1", [sale_id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let Some((kind, sale_customer)) = row else { return user_err("not_found") };
            // A refund of an invoiced ticket gets a credit note (facture d'avoir) for the customer of that invoice.
            let credited: Option<i64> = if kind == "refund" {
                let of = credited_invoice(conn, sale_id)?;
                let Some((_, _, cid)) = of else { return user_err("not_invoiceable") };
                Some(cid)
            } else {
                None
            };
            if kind != "sale" && credited.is_none() {
                return user_err("not_invoiceable");
            }
            let refunded: bool =
                conn.query_row("SELECT EXISTS (SELECT 1 FROM sale WHERE origin_id = ?1)", [sale_id], |r| r.get(0))?;
            if refunded && credited.is_none() {
                return user_err("not_invoiceable");
            }
            let Some(cid) = credited.or(sale_customer).or(customer_id) else { return user_err("customer_required") };
            if sale_customer.is_some_and(|s| customer_id.is_some_and(|c| c != s)) {
                return user_err("customer_required");
            }
            let c = customer_json(conn, cid)?;
            if c["nif"].as_str().is_none_or(str::is_empty) {
                return user_err("nif_required");
            }
            let tx = conn.unchecked_transaction()?;
            // The year of the invoice starts its own numbering; before that change the numbers ran over the years,
            // so the first year goes on from its highest number.
            let date = now();
            let number: i64 = tx.query_row(
                "SELECT COALESCE(MAX(number), 0) + 1 FROM customer_invoice WHERE substr(date, 1, 4) = substr(?1, 1, 4)",
                [&date],
                |r| r.get(0),
            )?;
            tx.execute(
                "INSERT INTO customer_invoice (number, sale_id, customer_id, date, user_id) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![number, sale_id, cid, date, ctx.user_id],
            )?;
            crate::serial::set_customer(&tx, sale_id, cid)?;
            tx.commit()?;
            (number, date, cid)
        }
    };
    let ticket = crate::till::sale_ticket(conn, sale_id)?;
    let company = crate::admin::get_company(conn).ok();
    let total = ticket["total"].as_i64().unwrap_or(0);
    let credit_of = credited_invoice(conn, sale_id)?.map(|(n, d, _)| json!({ "number": n, "date": d }));
    Ok((
        json!({ "number": number, "date": date, "sale_id": sale_id, "customer": customer_json(conn, cid)?, "company": company,
                "ticket": ticket, "total_words": amount_in_words(total.abs()), "total_words_ar": amount_in_words_ar(total.abs()),
                "credit_of": credit_of }),
        created,
    ))
}

// The invoice a refund ticket cancels: (number, date, customer) of its original ticket's invoice.
fn credited_invoice(conn: &Connection, refund_id: i64) -> Result<Option<(i64, String, i64)>> {
    Ok(conn
        .query_row(
            "SELECT i.number, i.date, i.customer_id FROM sale s JOIN customer_invoice i ON i.sale_id = s.origin_id
             WHERE s.id = ?1 AND s.kind = 'refund'",
            [refund_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?)
}

// ---------- amounts in French words ----------

const UNITS: [&str; 17] = [
    "zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze",
    "quinze", "seize",
];

fn below_100(n: u64) -> String {
    let n = n as usize;
    match n {
        0..=16 => UNITS[n].to_string(),
        17..=19 => format!("dix-{}", UNITS[n - 10]),
        _ => {
            let (t, u) = (n / 10, n % 10);
            match t {
                2..=6 => {
                    let tens = ["", "", "vingt", "trente", "quarante", "cinquante", "soixante"][t];
                    match u {
                        0 => tens.to_string(),
                        1 => format!("{tens} et un"),
                        _ => format!("{tens}-{}", UNITS[u]),
                    }
                }
                7 if u == 1 => "soixante et onze".into(),
                7 => format!("soixante-{}", below_100(10 + u as u64)),
                8 if u == 0 => "quatre-vingts".into(),
                8 => format!("quatre-vingt-{}", UNITS[u]),
                _ => format!("quatre-vingt-{}", below_100(10 + u as u64)),
            }
        }
    }
}

// `last`: nothing follows (or a noun such as million follows), so "cents" and "quatre-vingts" keep their s.
fn below_1000(n: u64, last: bool) -> String {
    let (h, r) = (n / 100, n % 100);
    let mut out = match h {
        0 => String::new(),
        1 => "cent".into(),
        _ => format!("{} cent{}", UNITS[h as usize], if r == 0 && last { "s" } else { "" }),
    };
    if r > 0 {
        if !out.is_empty() {
            out.push(' ');
        }
        let words = below_100(r);
        out.push_str(if r == 80 && !last { "quatre-vingt" } else { &words });
    }
    out
}

pub fn number_in_words(n: u64) -> String {
    if n == 0 {
        return "zéro".into();
    }
    let mut parts = Vec::new();
    let (billions, millions, thousands, rest) = (n / 1_000_000_000, n / 1_000_000 % 1000, n / 1000 % 1000, n % 1000);
    for (value, noun) in [(billions, "milliard"), (millions, "million")] {
        if value > 0 {
            parts.push(format!("{} {noun}{}", below_1000(value, true), if value > 1 { "s" } else { "" }));
        }
    }
    if thousands == 1 {
        parts.push("mille".into());
    } else if thousands > 1 {
        parts.push(format!("{} mille", below_1000(thousands, false)));
    }
    if rest > 0 {
        parts.push(below_1000(rest, true));
    }
    parts.join(" ")
}

/// "Mille deux cent cinquante dinars algériens et cinquante centimes".
pub fn amount_in_words(centimes: i64) -> String {
    let negative = centimes < 0;
    let c = centimes.unsigned_abs();
    let (da, cts) = (c / 100, c % 100);
    let words = number_in_words(da);
    let of = if da >= 1_000_000 && da % 1_000_000 == 0 { "de " } else { "" };
    let mut s = format!("{words} {of}dinar{} algérien{}", if da > 1 { "s" } else { "" }, if da > 1 { "s" } else { "" });
    if cts > 0 {
        s.push_str(&format!(" et {} centime{}", number_in_words(cts), if cts > 1 { "s" } else { "" }));
    }
    if negative {
        s = format!("moins {s}");
    }
    let mut chars = s.chars();
    chars.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + chars.as_str())
}

// ---------- amounts in Arabic words ----------

const AR_UNITS: [&str; 11] = ["", "واحد", "اثنان", "ثلاثة", "أربعة", "خمسة", "ستة", "سبعة", "ثمانية", "تسعة", "عشرة"];
const AR_TENS: [&str; 10] = ["", "عشرة", "عشرون", "ثلاثون", "أربعون", "خمسون", "ستون", "سبعون", "ثمانون", "تسعون"];
const AR_HUNDREDS: [&str; 10] =
    ["", "مائة", "مائتان", "ثلاثمائة", "أربعمائة", "خمسمائة", "ستمائة", "سبعمائة", "ثمانمائة", "تسعمائة"];

// Forms of a counted noun: singular, dual, dual followed by a noun, plural (3 to 10), accusative singular (11 to 99).
type ArNoun = [&'static str; 5];
const AR_SCALES: [(u64, ArNoun); 3] = [
    (1_000_000_000, ["مليار", "ملياران", "مليارا", "مليارات", "مليارا"]),
    (1_000_000, ["مليون", "مليونان", "مليونا", "ملايين", "مليونا"]),
    (1_000, ["ألف", "ألفان", "ألفا", "آلاف", "ألفا"]),
];
const AR_DINAR: ArNoun = ["دينار جزائري", "ديناران جزائريان", "ديناران جزائريان", "دنانير جزائرية", "دينارا جزائريا"];
const AR_CENTIME: ArNoun = ["سنتيم", "سنتيمان", "سنتيمان", "سنتيمات", "سنتيما"];

fn ar_below_100(n: u64) -> String {
    let n = n as usize;
    match n {
        0..=10 => AR_UNITS[n].into(),
        11 => "أحد عشر".into(),
        12 => "اثنا عشر".into(),
        13..=19 => format!("{} عشر", AR_UNITS[n - 10]),
        _ if n % 10 == 0 => AR_TENS[n / 10].into(),
        _ => format!("{} و{}", AR_UNITS[n % 10], AR_TENS[n / 10]),
    }
}

// `before_noun`: the counted noun follows at once, so 200 is "مائتا" (مائتا ألف).
fn ar_below_1000(n: u64, before_noun: bool) -> String {
    let (h, r) = ((n / 100) as usize, n % 100);
    let hundreds = if h == 2 && r == 0 && before_noun { "مائتا" } else { AR_HUNDREDS[h] };
    match (h, r) {
        (0, _) => ar_below_100(r),
        (_, 0) => hundreds.into(),
        _ => format!("{hundreds} و{}", ar_below_100(r)),
    }
}

// The noun after a number of 3 or more: plural after 3 to 10, accusative singular after 11 to 99,
// singular after a round hundred, thousand… (by the last two digits).
fn ar_noun(n: u64, noun: &ArNoun) -> &'static str {
    match n % 100 {
        3..=10 => noun[3],
        11..=99 => noun[4],
        _ => noun[0],
    }
}

// `before_noun`: a counted noun (dinar) follows the number.
pub fn number_in_words_ar(n: u64, before_noun: bool) -> String {
    if n == 0 {
        return "صفر".into();
    }
    let mut parts = Vec::new();
    let mut rest = n;
    for (size, noun) in &AR_SCALES {
        let group = rest / size;
        rest %= size;
        parts.push(match group {
            0 => continue,
            1 => noun[0].to_string(),
            2 if rest == 0 && before_noun => noun[2].to_string(),
            2 => noun[1].to_string(),
            _ => format!("{} {}", ar_below_1000(group, group % 100 == 0), ar_noun(group, noun)),
        });
    }
    if rest > 0 {
        parts.push(ar_below_1000(rest, before_noun));
    }
    parts.join(" و")
}

fn ar_counted(n: u64, noun: &ArNoun) -> String {
    match n {
        0 => format!("صفر {}", noun[0]),
        1 => format!("{} واحد", noun[0]),
        2 => noun[1].into(),
        _ => format!("{} {}", number_in_words_ar(n, true), ar_noun(n, noun)),
    }
}

/// "مليون ومائتان وأربعة وثلاثون ألفا وخمسمائة وسبعة وستون دينارا جزائريا وتسعة وثمانون سنتيما".
pub fn amount_in_words_ar(centimes: i64) -> String {
    let c = centimes.unsigned_abs();
    let (da, cts) = (c / 100, c % 100);
    let mut s = ar_counted(da, &AR_DINAR);
    if cts > 0 {
        s = format!("{s} و{}", ar_counted(cts, &AR_CENTIME));
    }
    if centimes < 0 { format!("ناقص {s}") } else { s }
}

// ---------- commands ----------

const READ: &[&str] = &["pos.sell", "customer.create", "customer.edit", "customer.payment", "report.sales"];
const CREDIT: &[&str] = &["customer.edit", "customer.payment", "report.sales"];

fn today() -> NaiveDate {
    crate::db::local_now().date()
}

// Commands of this module; None when the command belongs to another one.
pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    handle(conn, ctx, cmd, args).transpose()
}

fn handle(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    Ok(Some(match cmd {
        "list_customers" => {
            require_any(ctx, READ)?;
            list_customers(conn, &arg::<Option<String>>(args, "query")?.unwrap_or_default(),
                           &arg::<Option<String>>(args, "filter")?.unwrap_or_default())?
        }
        "get_customer" => {
            require_any(ctx, READ)?;
            get_customer(conn, arg(args, "id")?)?
        }
        "customer_by_card" => {
            require_any(ctx, READ)?;
            json!(customer_by_card(conn, &arg::<String>(args, "code")?)?)
        }
        "save_customer" => {
            let c: CustomerInput = arg(args, "customer")?;
            let action = if c.id.is_some() { "customer.edit" } else { "customer.create" };
            require(conn, ctx, action, args)?;
            // A cashier may create a customer, but credit terms are set by someone who can edit customers.
            let c = if c.id.is_none() && !ctx.can("customer.edit") {
                CustomerInput { credit_allowed: false, credit_limit: 0, price_list_id: None, ..c }
            } else {
                c
            };
            let id = save_customer(conn, &c)?;
            ctx.audit(conn, action, id, json!({ "name": c.name, "kind": c.kind, "credit_allowed": c.credit_allowed,
                                                "credit_limit": c.credit_limit, "active": c.active }))?;
            json!(id)
        }
        "customer_adjust" => {
            require(conn, ctx, "customer.edit", args)?;
            let id: i64 = arg(args, "id")?;
            let amount: i64 = arg(args, "amount")?;
            let note: String = arg(args, "note")?;
            let opening = arg::<Option<bool>>(args, "opening")?.unwrap_or(false);
            let date: Option<String> = arg(args, "date")?;
            let tx = conn.unchecked_transaction()?;
            adjust_balance(&tx, ctx, id, amount, &note, &date, opening)?;
            ctx.audit(&tx, "customer.adjust", id, json!({ "amount": amount, "note": note, "opening": opening, "date": date }))?;
            tx.commit()?;
            Value::Null
        }
        "customer_statement" => {
            require_any(ctx, READ)?;
            statement(conn, arg(args, "id")?, &arg(args, "from")?, &arg(args, "to")?)?
        }
        "customer_aged" => {
            require_any(ctx, CREDIT)?;
            aged_report(conn, today())?
        }
        "customer_reminders" => {
            require_any(ctx, CREDIT)?;
            reminders(conn, today())?
        }
        "customer_remind" => {
            require_any(ctx, CREDIT)?;
            let id: i64 = arg(args, "id")?;
            remind(conn, id)?;
            ctx.audit(conn, "customer.reminder", id, Value::Null)?;
            Value::Null
        }
        "customer_sales" => {
            require_any(ctx, READ)?;
            customer_sales(conn, arg(args, "id")?)?
        }
        "loyalty_history" => {
            require_any(ctx, READ)?;
            loyalty_history(conn, arg(args, "id")?)?
        }
        "loyalty_adjust" => {
            require(conn, ctx, "customer.edit", args)?;
            let id: i64 = arg(args, "id")?;
            let points: i64 = arg(args, "points")?;
            let note: String = arg(args, "note")?;
            let tx = conn.unchecked_transaction()?;
            adjust_points(&tx, ctx, id, points, &note)?;
            ctx.audit(&tx, "customer.points", id, json!({ "points": points, "note": note }))?;
            tx.commit()?;
            Value::Null
        }
        "loyalty_settings" => {
            require_any(ctx, READ)?;
            json!(loyalty_settings(conn)?)
        }
        "save_loyalty_settings" => {
            require(conn, ctx, "admin.settings", args)?;
            let s: LoyaltySettings = arg(args, "settings")?;
            save_loyalty_settings(conn, &s)?;
            ctx.audit(conn, "customer.settings", "", json!(s))?;
            Value::Null
        }
        "customer_invoice" => {
            require_any(ctx, &["pos.sell", "customer.edit", "report.sales"])?;
            let sale_id: i64 = arg(args, "sale_id")?;
            let (data, created) = invoice(conn, ctx, sale_id, arg(args, "customer_id")?)?;
            if created {
                ctx.audit(conn, "customer.invoice", sale_id, json!({ "number": data["number"], "customer_id": data["customer"]["id"] }))?;
            }
            data
        }
        "customer_invoices" => {
            require_any(ctx, READ)?;
            list_invoices(conn, arg(args, "customer_id")?)?
        }
        "customer_receivables" => {
            require_any(ctx, CREDIT)?;
            json!(customer_receivables_total(conn)?)
        }
        _ => return Ok(None),
    }))
}

// Used by the tests of the till and the catalogue.
#[cfg(test)]
pub(crate) fn new_customer(conn: &Connection, name: &str, kind: &str, limit: i64) -> i64 {
    save_customer(conn, &CustomerInput {
        id: None, name: name.into(), phone: None, address: None, loyalty_card: None, kind: kind.into(),
        nif: if kind == "company" { Some("000116001234567".into()) } else { None }, rc: None, nis: None, ai: None,
        credit_allowed: true, credit_limit: limit, price_list_id: None, notes: None, active: true,
    })
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Error;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        conn
    }

    fn entry(conn: &Connection, id: i64, kind: &str, amount: i64, date: &str) {
        let mut e = Entry::new(id, kind, amount);
        e.date = Some(date.into());
        add_entry(conn, &e).unwrap();
    }

    #[test]
    fn a_refunded_invoice_gets_a_credit_note() {
        use crate::auth::{session, setup, SetupInput};
        let conn = mem();
        crate::auth::ensure_roles(&conn).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Test".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        let admin = session(&conn, out["token"].as_str().unwrap()).unwrap();
        let firm = new_customer(&conn, "Sarl Atlas", "company", 0);
        let add = |sql: &str| conn.execute_batch(&sql.replace("FIRM", &firm.to_string())).unwrap();
        let code = |r: Result<(Value, bool)>| match r { Err(Error::User(c)) => c, other => panic!("{other:?}") };
        add("INSERT INTO sale (id, date, customer_id, subtotal, total, kind, store_id) VALUES (1, '2026-12-01 10:00:00', FIRM, 119000, 119000, 'sale', 1)");
        assert_eq!(invoice(&conn, &admin, 1, None).unwrap().0["number"], 1);
        add("INSERT INTO sale (id, date, customer_id, subtotal, total, kind, store_id, origin_id) VALUES (2, '2026-12-02 10:00:00', NULL, -11900, -11900, 'refund', 1, 1);
             INSERT INTO sale (id, date, customer_id, subtotal, total, kind, store_id) VALUES (3, '2026-12-02 11:00:00', FIRM, 5000, 5000, 'sale', 1);
             INSERT INTO sale (id, date, customer_id, subtotal, total, kind, store_id, origin_id) VALUES (4, '2026-12-02 12:00:00', NULL, -5000, -5000, 'refund', 1, 3);");
        assert_eq!(code(invoice(&conn, &admin, 4, None)), "not_invoiceable", "its ticket was never invoiced");
        let (avoir, created) = invoice(&conn, &admin, 2, None).unwrap();
        assert!(created);
        assert_eq!((avoir["number"].as_i64(), avoir["customer"]["id"].as_i64()), (Some(2), Some(firm)));
        assert_eq!(avoir["credit_of"]["number"], 1);
        assert_eq!(avoir["total_words"], "Cent dix-neuf dinars algériens");
        let list = list_invoices(&conn, Some(firm)).unwrap();
        assert_eq!((list[0]["credit_note"].as_bool(), list[1]["credit_note"].as_bool()), (Some(true), Some(false)));
    }

    #[test]
    fn tax_ids_are_digits_of_the_legal_length() {
        let s = |v: &str| Some(v.to_string());
        assert_eq!(tax_ids(&s(" 0001 1601 0137 911 "), &None, &s("16017000321")).unwrap(),
                   [s("000116010137911"), None, s("16017000321")]);
        assert_eq!(tax_ids(&s("00011601013791100001"), &s("000216055000000"), &s("  ")).unwrap()[0], s("00011601013791100001"));
        let code = |r: Result<[Option<String>; 3]>| match r { Err(Error::User(c)) => c, other => panic!("{other:?}") };
        assert_eq!(code(tax_ids(&s("12345"), &None, &None)), "bad_nif");
        assert_eq!(code(tax_ids(&s("00011601013791A"), &None, &None)), "bad_nif");
        assert_eq!(code(tax_ids(&None, &s("0002160550000"), &None)), "bad_nis");
        assert_eq!(code(tax_ids(&None, &None, &s("160170003210"))), "bad_ai");
    }

    #[test]
    fn words_in_french() {
        let w = number_in_words;
        assert_eq!(w(0), "zéro");
        assert_eq!(w(21), "vingt et un");
        assert_eq!(w(71), "soixante et onze");
        assert_eq!(w(77), "soixante-dix-sept");
        assert_eq!(w(80), "quatre-vingts");
        assert_eq!(w(81), "quatre-vingt-un");
        assert_eq!(w(91), "quatre-vingt-onze");
        assert_eq!(w(200), "deux cents");
        assert_eq!(w(201), "deux cent un");
        assert_eq!(w(1000), "mille");
        assert_eq!(w(80_000), "quatre-vingt mille");
        assert_eq!(w(200_000), "deux cent mille");
        assert_eq!(w(1_234), "mille deux cent trente-quatre");
        assert_eq!(w(2_000_000), "deux millions");
        assert_eq!(w(200_000_000), "deux cents millions");
        assert_eq!(amount_in_words(123_450), "Mille deux cent trente-quatre dinars algériens et cinquante centimes");
        assert_eq!(amount_in_words(100), "Un dinar algérien");
        assert_eq!(amount_in_words(100_000_000), "Un million de dinars algériens");
    }

    #[test]
    fn words_in_arabic() {
        let w = amount_in_words_ar;
        assert_eq!(w(0), "صفر دينار جزائري");
        assert_eq!(w(100), "دينار جزائري واحد");
        assert_eq!(w(200), "ديناران جزائريان");
        assert_eq!(w(500), "خمسة دنانير جزائرية");
        assert_eq!(w(1_100), "أحد عشر دينارا جزائريا");
        assert_eq!(w(1_200), "اثنا عشر دينارا جزائريا");
        assert_eq!(w(10_000), "مائة دينار جزائري");
        assert_eq!(w(20_000), "مائتا دينار جزائري");
        assert_eq!(w(200_000), "ألفا دينار جزائري");
        assert_eq!(w(300_000), "ثلاثة آلاف دينار جزائري");
        assert_eq!(w(100_000_000), "مليون دينار جزائري");
        assert_eq!(w(20_000_000), "مائتا ألف دينار جزائري");
        assert_eq!(w(123_456_789),
                   "مليون ومائتان وأربعة وثلاثون ألفا وخمسمائة وسبعة وستون دينارا جزائريا وتسعة وثمانون سنتيما");
        assert_eq!(w(150), "دينار جزائري واحد وخمسون سنتيما");
        assert_eq!(w(205), "ديناران جزائريان وخمسة سنتيمات");
        assert_eq!(w(2_101), "واحد وعشرون دينارا جزائريا وسنتيم واحد");
    }

    #[test]
    fn invoice_numbers_restart_each_year() {
        use crate::auth::{session, setup, SetupInput};
        use chrono::NaiveDate;
        let conn = mem();
        crate::auth::ensure_roles(&conn).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Test".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        let admin = session(&conn, out["token"].as_str().unwrap()).unwrap();
        let firm = new_customer(&conn, "Sarl Atlas", "company", 0);
        let sale = |id: i64, kind: &str, origin: Option<i64>| {
            conn.execute(
                "INSERT INTO sale (id, date, customer_id, subtotal, total, kind, store_id, origin_id) VALUES (?1, '2026-12-30 10:00:00', ?2, 100, 100, ?3, 1, ?4)",
                params![id, firm, kind, origin],
            )
            .unwrap();
        };
        // Numbers given before the change ran over the years: 2026 goes on after its highest one.
        conn.execute_batch(&format!(
            "INSERT INTO sale (id, date, customer_id, subtotal, total, kind, store_id) VALUES (90, '2025-06-01 10:00:00', {firm}, 100, 100, 'sale', 1),
                                                                                         (91, '2026-01-05 10:00:00', {firm}, 100, 100, 'sale', 1);
             INSERT INTO customer_invoice (number, sale_id, customer_id, date) VALUES (7, 90, {firm}, '2025-06-01 10:00:00'),
                                                                                    (8, 91, {firm}, '2026-01-05 10:00:00');"
        ))
        .unwrap();
        let at = |d: &str| crate::db::set_clock(Some(NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap().and_hms_opt(10, 0, 0).unwrap()));
        let number = |id: i64| {
            let (inv, _) = invoice(&conn, &admin, id, None).unwrap();
            (inv["date"].as_str().unwrap()[..4].to_string(), inv["number"].as_i64().unwrap())
        };
        at("2026-12-31");
        sale(1, "sale", None);
        sale(2, "sale", None);
        assert_eq!(number(1), ("2026".into(), 9));
        at("2027-01-01");
        assert_eq!(number(2), ("2027".into(), 1));
        // A credit note follows the same numbering, in the year it is made.
        sale(3, "refund", Some(1));
        assert_eq!(number(3), ("2027".into(), 2));
        assert_eq!(number(1), ("2026".into(), 9), "an invoice keeps its number");
        crate::db::set_clock(None);
        let list = list_invoices(&conn, Some(firm)).unwrap();
        let numbers: Vec<i64> = list.as_array().unwrap().iter().map(|r| r["number"].as_i64().unwrap()).collect();
        assert_eq!(numbers, [2, 1, 9, 8, 7]);
    }

    #[test]
    fn migration_rebuilds_the_notebook_from_old_data() {
        let conn = mem();
        // Data as an earlier version left it: balance written directly, no notebook entries.
        conn.execute_batch(
            "DROP TRIGGER customer_entry_apply;
             INSERT INTO store (name) VALUES ('M');
             INSERT INTO customer (name, balance, points) VALUES ('Ali', 70000, 12);
             INSERT INTO sale (date, customer_id, subtotal, total) VALUES ('2026-10-01 10:00:00', 1, 100000, 100000);
             INSERT INTO sale_payment (sale_id, method, amount) VALUES (1, 'credit', 100000);
             INSERT INTO audit_log (date, action, target, details)
                 VALUES ('2026-10-05 10:00:00', 'customer.payment', '1', '{\"amount\":40000,\"session_id\":null}');",
        )
        .unwrap();
        conn.execute_batch(notebook_backfill!()).unwrap();
        // 1 000 DA on credit, 400 DA paid: 600 DA explained, 100 DA come from before the history.
        let kinds: Vec<(String, i64)> = conn
            .prepare("SELECT kind, amount FROM customer_entry ORDER BY date, id").unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        assert_eq!(kinds, vec![("opening".into(), 10_000), ("sale".into(), 100_000), ("payment".into(), -40_000)]);
        let sum: i64 = conn.query_row("SELECT SUM(amount) FROM customer_entry", [], |r| r.get(0)).unwrap();
        assert_eq!(sum, 70_000);
        assert!(conn.execute("DELETE FROM customer_entry", []).is_err());
    }

    #[test]
    fn statement_runs_the_balance_and_cuts_by_period() {
        let conn = mem();
        let id = new_customer(&conn, "Ali", "person", 0);
        entry(&conn, id, "sale", 50_000, "2026-10-01 10:00:00");
        entry(&conn, id, "sale", 30_000, "2026-10-20 10:00:00");
        entry(&conn, id, "payment", -60_000, "2026-11-02 10:00:00");
        entry(&conn, id, "sale", 10_000, "2026-11-10 10:00:00");
        let all = statement(&conn, id, &None, &None).unwrap();
        assert_eq!(all["opening"], 0);
        let balances: Vec<i64> = all["entries"].as_array().unwrap().iter().map(|e| e["balance"].as_i64().unwrap()).collect();
        assert_eq!(balances, vec![50_000, 80_000, 20_000, 30_000]);
        assert_eq!(all["closing"], 30_000);
        let nov = statement(&conn, id, &Some("2026-11-01".into()), &Some("2026-11-05".into())).unwrap();
        assert_eq!((nov["opening"].as_i64(), nov["closing"].as_i64()), (Some(80_000), Some(20_000)));
        assert_eq!((nov["debit"].as_i64(), nov["credit"].as_i64()), (Some(0), Some(60_000)));
        assert_eq!(nov["entries"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn aged_debts_keep_the_newest_credit_unpaid() {
        let conn = mem();
        let id = new_customer(&conn, "Ali", "person", 100_000);
        let as_of = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        entry(&conn, id, "sale", 40_000, "2026-09-01 10:00:00"); // 101 days
        entry(&conn, id, "sale", 30_000, "2026-10-20 10:00:00"); // 52 days
        entry(&conn, id, "sale", 20_000, "2026-12-01 10:00:00"); // 10 days
        entry(&conn, id, "payment", -50_000, "2026-12-05 10:00:00");
        let a = &aging(&conn, as_of, None).unwrap()[0];
        // 40 000 left: 20 000 recent, 20 000 of the October sale, nothing of September.
        assert_eq!((a.balance, a.d0_30, a.d31_60, a.d60, a.oldest_days), (40_000, 20_000, 20_000, 0, 52));
        assert_eq!(customer_receivables_total(&conn).unwrap(), 40_000);
        // A customer paid in advance is not a receivable.
        let other = new_customer(&conn, "Bachir", "person", 0);
        entry(&conn, other, "payment", -5_000, "2026-12-05 10:00:00");
        assert_eq!(customer_receivables_total(&conn).unwrap(), 40_000);
        assert_eq!(aged_report(&conn, as_of).unwrap()["advances"], 5_000);
        // Reminders: the 52-day debt is older than 30 days.
        let r = reminders(&conn, as_of).unwrap();
        assert_eq!(r["rows"].as_array().unwrap().len(), 1);
        conn.execute("UPDATE setting SET value = '60' WHERE key = 'credit_reminder_days'", []).unwrap();
        assert_eq!(reminders(&conn, as_of).unwrap()["rows"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn customers_save_filter_and_card() {
        let conn = mem();
        let mut c = CustomerInput {
            id: None, name: "  Sarl Atlas ".into(), phone: Some("0555 12 34 56".into()), address: None, loyalty_card: Some("C001".into()),
            kind: "company".into(), nif: None, rc: None, nis: None, ai: None, credit_allowed: true, credit_limit: 500_000,
            price_list_id: None, notes: None, active: true,
        };
        assert!(matches!(save_customer(&conn, &c), Err(Error::User(e)) if e == "nif_required"));
        c.nif = Some("000116001234567".into());
        let id = save_customer(&conn, &c).unwrap();
        assert_eq!(customer_json(&conn, id).unwrap()["name"], "Sarl Atlas");
        let dup = CustomerInput { id: None, name: "Autre".into(), kind: "person".into(), ..c.clone() };
        assert!(matches!(save_customer(&conn, &dup), Err(Error::User(e)) if e == "card_taken"));
        assert_eq!(customer_by_card(&conn, "C001").unwrap().unwrap()["id"], id);
        entry(&conn, id, "sale", 600_000, "2026-12-01 10:00:00");
        assert_eq!(list_customers(&conn, "", "over_limit").unwrap().as_array().unwrap().len(), 1);
        assert_eq!(list_customers(&conn, "0555", "debt").unwrap().as_array().unwrap().len(), 1);
        save_customer(&conn, &CustomerInput { id: Some(id), active: false, ..c }).unwrap();
        assert!(customer_by_card(&conn, "C001").unwrap().is_none());
        assert_eq!(list_customers(&conn, "", "").unwrap().as_array().unwrap().len(), 0);
        assert_eq!(list_customers(&conn, "", "inactive").unwrap().as_array().unwrap().len(), 1);
    }
}
