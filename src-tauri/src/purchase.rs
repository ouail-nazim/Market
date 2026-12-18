// Suppliers and purchases: suppliers, what each one delivers (catalogue), purchase orders, and what we owe.
// What we owe a supplier is never stored: opening balance + validated receipts − supplier returns − payments.
use crate::auth::{require, require_any, Ctx};
use crate::db::{now, user_err, Error, Result};
use crate::stock::{check_date, clean, one, rows, session_store, today};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

// receipt_line is rebuilt so that a draft line may have qty 0 (lines loaded from the supplier's catalogue).
// Receipts done before this version were settled outside the software: on_account = 0 keeps them out of the debts.
pub const MIGRATION: &str = concat!(r#"
CREATE TABLE supplier (
    id              INTEGER PRIMARY KEY,
    name            TEXT NOT NULL,
    phone           TEXT,
    phone2          TEXT,
    address         TEXT,
    wilaya          TEXT,
    nif             TEXT,
    rc              TEXT,
    nis             TEXT,
    ai              TEXT,
    contact         TEXT,
    payment_days    INTEGER NOT NULL DEFAULT 0 CHECK (payment_days >= 0),
    notes           TEXT,
    opening_balance INTEGER NOT NULL DEFAULT 0,
    active          INTEGER NOT NULL DEFAULT 1,
    created         TEXT NOT NULL
);
CREATE UNIQUE INDEX supplier_name_idx ON supplier(name COLLATE NOCASE);

CREATE TABLE supplier_product (
    supplier_id INTEGER NOT NULL REFERENCES supplier(id) ON DELETE CASCADE,
    product_id  INTEGER NOT NULL REFERENCES product(id) ON DELETE CASCADE,
    ref         TEXT,
    last_price  INTEGER,
    pack_qty    REAL NOT NULL DEFAULT 1 CHECK (pack_qty > 0),
    last_date   TEXT,
    preferred   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (supplier_id, product_id)
);
CREATE INDEX supplier_product_product_idx ON supplier_product(product_id);

CREATE TABLE purchase_order (
    id            INTEGER PRIMARY KEY,
    store_id      INTEGER NOT NULL REFERENCES store(id),
    supplier_id   INTEGER NOT NULL REFERENCES supplier(id),
    state         TEXT NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'sent', 'partial', 'received', 'cancelled')),
    created       TEXT NOT NULL,
    created_by    INTEGER REFERENCES app_user(id),
    sent          TEXT,
    expected_date TEXT,
    note          TEXT,
    total         INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX purchase_order_supplier_idx ON purchase_order(supplier_id);

CREATE TABLE purchase_order_line (
    id         INTEGER PRIMARY KEY,
    order_id   INTEGER NOT NULL REFERENCES purchase_order(id) ON DELETE CASCADE,
    product_id INTEGER NOT NULL REFERENCES product(id),
    qty        REAL NOT NULL CHECK (qty > 0),
    unit_price INTEGER NOT NULL DEFAULT 0 CHECK (unit_price >= 0)
);
CREATE INDEX purchase_order_line_order_idx ON purchase_order_line(order_id);

CREATE TABLE supplier_payment (
    id          INTEGER PRIMARY KEY,
    supplier_id INTEGER NOT NULL REFERENCES supplier(id),
    store_id    INTEGER REFERENCES store(id),
    receipt_id  INTEGER REFERENCES receipt(id),
    date        TEXT NOT NULL,
    amount      INTEGER NOT NULL CHECK (amount > 0),
    method      TEXT NOT NULL CHECK (method IN ('cash', 'cheque', 'transfer')),
    reference   TEXT,
    note        TEXT,
    user_id     INTEGER REFERENCES app_user(id),
    created     TEXT NOT NULL,
    cancelled   INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX supplier_payment_supplier_idx ON supplier_payment(supplier_id, date);

ALTER TABLE receipt ADD COLUMN supplier_id INTEGER REFERENCES supplier(id);
ALTER TABLE receipt ADD COLUMN invoice_number TEXT;
ALTER TABLE receipt ADD COLUMN invoice_date TEXT;
ALTER TABLE receipt ADD COLUMN order_id INTEGER REFERENCES purchase_order(id);
ALTER TABLE receipt ADD COLUMN validated TEXT;
ALTER TABLE receipt ADD COLUMN on_account INTEGER NOT NULL DEFAULT 1;
CREATE INDEX receipt_supplier_idx ON receipt(supplier_id);
CREATE INDEX receipt_order_idx ON receipt(order_id);
CREATE INDEX stock_move_reason_ref_idx ON stock_move(reason, ref);

CREATE TABLE receipt_line_new (
    id            INTEGER PRIMARY KEY,
    receipt_id    INTEGER NOT NULL REFERENCES receipt(id) ON DELETE CASCADE,
    product_id    INTEGER NOT NULL REFERENCES product(id),
    qty           REAL NOT NULL CHECK (qty >= 0),
    unit_cost     INTEGER NOT NULL DEFAULT 0,
    lot_code      TEXT,
    expiry        TEXT,
    order_line_id INTEGER REFERENCES purchase_order_line(id),
    sale_price    INTEGER
);
INSERT INTO receipt_line_new (id, receipt_id, product_id, qty, unit_cost, lot_code, expiry)
    SELECT id, receipt_id, product_id, qty, unit_cost, lot_code, expiry FROM receipt_line;
DROP TABLE receipt_line;
ALTER TABLE receipt_line_new RENAME TO receipt_line;
CREATE INDEX receipt_line_receipt_idx ON receipt_line(receipt_id);
CREATE INDEX receipt_line_order_line_idx ON receipt_line(order_line_id);
"#, old_receipts!());

// Old receipts: one supplier per free-text name (same name whatever the case), then their last prices.
macro_rules! old_receipts {
    () => {
        r#"
-- Old receipts: one supplier per free-text name (same name whatever the case), then their last prices.
INSERT INTO supplier (name, created)
    SELECT MIN(TRIM(supplier)), MIN(date) FROM receipt
    WHERE TRIM(COALESCE(supplier, '')) <> '' GROUP BY TRIM(supplier) COLLATE NOCASE;
UPDATE receipt SET supplier_id = (SELECT s.id FROM supplier s WHERE s.name = TRIM(receipt.supplier) COLLATE NOCASE)
    WHERE TRIM(COALESCE(supplier, '')) <> '';
UPDATE receipt SET validated = date, on_account = 0 WHERE state = 'done';
INSERT INTO supplier_product (supplier_id, product_id, last_price, last_date)
    SELECT r.supplier_id, rl.product_id, rl.unit_cost, substr(r.date, 1, 10)
    FROM receipt_line rl JOIN receipt r ON r.id = rl.receipt_id
    WHERE r.state = 'done' AND r.supplier_id IS NOT NULL
      AND rl.id = (SELECT MAX(x.id) FROM receipt_line x JOIN receipt y ON y.id = x.receipt_id
                   WHERE y.state = 'done' AND y.supplier_id = r.supplier_id AND x.product_id = rl.product_id);
UPDATE supplier_product SET preferred = 1
    WHERE supplier_id = (SELECT x.supplier_id FROM supplier_product x WHERE x.product_id = supplier_product.product_id
                         ORDER BY x.last_date DESC, x.supplier_id LIMIT 1);
"#
    };
}
use old_receipts;

// Supplier invoices typed as printed: price HT, discount, free units (UG) and VAT per line; global discount,
// other costs, stamp duty and the paper total on the receipt; credit notes; scans of the paper invoice.
// receipt_line.unit_cost becomes the real unit cost HT (what the stock receives); debt_unit is what one unit
// weighs in the debt (TTC), used to value supplier returns. Old lines: their unit cost was the price HT net.
// Validated receipts before this version keep their total (with_tva = 0: no VAT was counted in their debt).
pub const MIGRATION_2: &str = r#"
ALTER TABLE receipt_line ADD COLUMN price INTEGER NOT NULL DEFAULT 0;
ALTER TABLE receipt_line ADD COLUMN discount REAL NOT NULL DEFAULT 0;
ALTER TABLE receipt_line ADD COLUMN free_qty REAL NOT NULL DEFAULT 0;
ALTER TABLE receipt_line ADD COLUMN tva_rate INTEGER NOT NULL DEFAULT 0;
ALTER TABLE receipt_line ADD COLUMN packs REAL;
ALTER TABLE receipt_line ADD COLUMN pack_size REAL;
ALTER TABLE receipt_line ADD COLUMN debt_unit REAL NOT NULL DEFAULT 0;
UPDATE receipt_line SET price = unit_cost, debt_unit = unit_cost,
    tva_rate = COALESCE((SELECT p.tva_rate FROM product p WHERE p.id = receipt_line.product_id), 0);

ALTER TABLE receipt ADD COLUMN discount_pct REAL NOT NULL DEFAULT 0;
ALTER TABLE receipt ADD COLUMN discount_amount INTEGER NOT NULL DEFAULT 0;
ALTER TABLE receipt ADD COLUMN costs INTEGER NOT NULL DEFAULT 0;
ALTER TABLE receipt ADD COLUMN costs_label TEXT;
ALTER TABLE receipt ADD COLUMN costs_tva INTEGER NOT NULL DEFAULT 0;
ALTER TABLE receipt ADD COLUMN costs_on_invoice INTEGER NOT NULL DEFAULT 0;
ALTER TABLE receipt ADD COLUMN stamp INTEGER NOT NULL DEFAULT 0;
ALTER TABLE receipt ADD COLUMN paper_total INTEGER;
ALTER TABLE receipt ADD COLUMN total_ht INTEGER NOT NULL DEFAULT 0;
ALTER TABLE receipt ADD COLUMN total_tva INTEGER NOT NULL DEFAULT 0;
ALTER TABLE receipt ADD COLUMN with_tva INTEGER NOT NULL DEFAULT 1;
UPDATE receipt SET total_ht = total, with_tva = 0 WHERE state <> 'draft';

CREATE TABLE receipt_tax (
    receipt_id INTEGER NOT NULL REFERENCES receipt(id) ON DELETE CASCADE,
    rate       INTEGER NOT NULL,
    base       INTEGER NOT NULL,
    tva        INTEGER NOT NULL,
    PRIMARY KEY (receipt_id, rate)
);

ALTER TABLE purchase_order_line ADD COLUMN tva_rate INTEGER NOT NULL DEFAULT 0;
UPDATE purchase_order_line SET tva_rate = COALESCE((SELECT p.tva_rate FROM product p WHERE p.id = purchase_order_line.product_id), 0);

CREATE TABLE supplier_credit (
    id          INTEGER PRIMARY KEY,
    supplier_id INTEGER NOT NULL REFERENCES supplier(id),
    store_id    INTEGER REFERENCES store(id),
    date        TEXT NOT NULL,
    number      TEXT,
    reason      TEXT NOT NULL,
    note        TEXT,
    amount_ht   INTEGER NOT NULL CHECK (amount_ht > 0),
    tva_rate    INTEGER NOT NULL CHECK (tva_rate IN (0, 9, 19)),
    tva         INTEGER NOT NULL,
    total       INTEGER NOT NULL,
    user_id     INTEGER REFERENCES app_user(id),
    created     TEXT NOT NULL,
    cancelled   INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX supplier_credit_supplier_idx ON supplier_credit(supplier_id, date);

CREATE TABLE receipt_attachment (
    id         INTEGER PRIMARY KEY,
    receipt_id INTEGER NOT NULL REFERENCES receipt(id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    mime       TEXT NOT NULL,
    size       INTEGER NOT NULL,
    data       BLOB NOT NULL,
    user_id    INTEGER REFERENCES app_user(id),
    created    TEXT NOT NULL
);
CREATE INDEX receipt_attachment_receipt_idx ON receipt_attachment(receipt_id);
"#;

// ---------- supplier invoice ----------

pub const TVA_RATES: [i64; 3] = [0, 9, 19];

#[derive(Debug, Default, Clone)]
pub struct InvoiceHead {
    pub discount_pct: f64,
    pub discount_amount: i64,
    pub costs: i64,
    pub costs_tva: i64,
    pub costs_on_invoice: bool,
    pub stamp: i64,
}

#[derive(Debug, Default, Clone)]
pub struct InvoiceLine {
    pub qty: f64,
    pub free: f64,
    pub price: i64,
    pub discount: f64,
    pub tva: i64,
}

// taxes: (rate, base HT, VAT). unit_cost: real cost HT of one unit received (free units included, global
// discount and other costs spread by value); debt_unit: one unit's share of the invoice TTC.
#[derive(Debug, Default)]
pub struct Invoice {
    pub lines_ht: i64,
    pub discount: i64,
    pub costs: i64,
    pub ht: i64,
    pub taxes: Vec<(i64, i64, i64)>,
    pub tva: i64,
    pub stamp: i64,
    pub ttc: i64,
    pub unit_cost: Vec<f64>,
    pub debt_unit: Vec<f64>,
}

// The same computation runs on the receipt screen (src/pages/stock/invoice.ts): keep them in step.
pub fn invoice(h: &InvoiceHead, lines: &[InvoiceLine]) -> Invoice {
    let net: Vec<f64> = lines.iter().map(|l| l.qty * l.price as f64 * (1.0 - l.discount / 100.0)).collect();
    let sum: f64 = net.iter().sum();
    let lines_ht = sum.round() as i64;
    let discount = if h.discount_amount > 0 {
        h.discount_amount.min(lines_ht.max(0))
    } else {
        (sum * h.discount_pct / 100.0).round() as i64
    };
    let keep = if sum > 0.0 { 1.0 - discount as f64 / sum } else { 1.0 };
    let base: Vec<f64> = net.iter().map(|n| n * keep).collect();
    let costs = if h.costs_on_invoice { h.costs } else { 0 };
    let mut rates = std::collections::BTreeMap::<i64, f64>::new();
    for (l, b) in lines.iter().zip(&base) {
        *rates.entry(l.tva).or_default() += b;
    }
    if costs != 0 {
        *rates.entry(h.costs_tva).or_default() += costs as f64;
    }
    let ht = lines_ht - discount + costs;
    let mut taxes: Vec<(i64, i64, i64)> = rates.iter().map(|(r, b)| (*r, b.round() as i64, 0)).collect();
    // The cent lost by rounding each base goes to the biggest one, so the bases add up to the total HT.
    let diff = ht - taxes.iter().map(|t| t.1).sum::<i64>();
    if let Some(t) = taxes.iter_mut().max_by_key(|t| t.1).filter(|_| diff != 0) {
        t.1 += diff;
    }
    for t in &mut taxes {
        t.2 = (t.1 as f64 * t.0 as f64 / 100.0).round() as i64;
    }
    taxes.retain(|t| t.1 != 0 || t.2 != 0);
    let tva = taxes.iter().map(|t| t.2).sum::<i64>();
    let sum_base: f64 = base.iter().sum();
    let (mut unit_cost, mut debt_unit) = (vec![], vec![]);
    for (l, b) in lines.iter().zip(&base) {
        let units = l.qty + l.free;
        let spread = if sum_base > 0.0 { h.costs as f64 * b / sum_base } else { 0.0 };
        unit_cost.push(if units > 0.0 { (b + spread) / units } else { l.price as f64 * (1.0 - l.discount / 100.0) });
        debt_unit.push(if units > 0.0 { b * (1.0 + l.tva as f64 / 100.0) / units } else { 0.0 });
    }
    Invoice { lines_ht, discount, costs, ht, taxes, tva, stamp: h.stamp, ttc: ht + tva + h.stamp, unit_cost, debt_unit }
}

fn load_invoice(conn: &Connection, id: i64) -> Result<(Vec<i64>, Invoice)> {
    let head = conn
        .query_row(
            "SELECT discount_pct, discount_amount, costs, costs_tva, costs_on_invoice, stamp FROM receipt WHERE id = ?1",
            [id],
            |r| {
                Ok(InvoiceHead {
                    discount_pct: r.get(0)?, discount_amount: r.get(1)?, costs: r.get(2)?, costs_tva: r.get(3)?,
                    costs_on_invoice: r.get(4)?, stamp: r.get(5)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| Error::User("not_found".into()))?;
    let mut ids = vec![];
    let mut lines = vec![];
    let mut stmt = conn.prepare("SELECT id, qty, free_qty, price, discount, tva_rate FROM receipt_line WHERE receipt_id = ?1 ORDER BY id")?;
    let mut q = stmt.query([id])?;
    while let Some(r) = q.next()? {
        ids.push(r.get(0)?);
        lines.push(InvoiceLine { qty: r.get(1)?, free: r.get(2)?, price: r.get(3)?, discount: r.get(4)?, tva: r.get(5)? });
    }
    Ok((ids, invoice(&head, &lines)))
}

// After any change of a draft: each line gets its real unit cost and its weight in the debt.
pub fn recompute(conn: &Connection, id: i64) -> Result<Invoice> {
    let (ids, inv) = load_invoice(conn, id)?;
    let mut stmt = conn.prepare_cached("UPDATE receipt_line SET unit_cost = ?1, debt_unit = ?2 WHERE id = ?3")?;
    for (k, line_id) in ids.iter().enumerate() {
        stmt.execute(params![inv.unit_cost[k].round() as i64, inv.debt_unit[k], line_id])?;
    }
    Ok(inv)
}

// Inside the validation transaction: totals and VAT per rate are kept as validated.
pub fn store_totals(conn: &Connection, id: i64, inv: &Invoice) -> Result<()> {
    conn.execute(
        "UPDATE receipt SET total = ?1, total_ht = ?2, total_tva = ?3, with_tva = 1 WHERE id = ?4",
        params![inv.ttc, inv.ht, inv.tva, id],
    )?;
    conn.execute("DELETE FROM receipt_tax WHERE receipt_id = ?1", [id])?;
    for (rate, base, tva) in &inv.taxes {
        conn.execute("INSERT INTO receipt_tax (receipt_id, rate, base, tva) VALUES (?1, ?2, ?3, ?4)", params![id, rate, base, tva])?;
    }
    Ok(())
}

// Paper total minus computed TTC of a draft receipt (0 when no paper total was typed).
pub fn invoice_gap(conn: &Connection, id: i64) -> Result<i64> {
    let paper: Option<i64> = conn.query_row("SELECT paper_total FROM receipt WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten();
    let Some(paper) = paper else { return Ok(0) };
    Ok(paper - load_invoice(conn, id)?.1.ttc)
}

// More than 1 DA between the paper invoice and the computed one: the user confirms (accept_gap), and the
// role needs purchase.invoice_gap (or a manager's approval). Returns the accepted gap.
pub fn check_invoice_gap(conn: &Connection, ctx: &Ctx, id: i64, args: &Value) -> Result<Option<(i64, Option<i64>)>> {
    let gap = invoice_gap(conn, id)?;
    if gap.abs() <= 100 {
        return Ok(None);
    }
    if !args.get("accept_gap").and_then(Value::as_bool).unwrap_or(false) {
        return user_err("invoice_gap");
    }
    let approver = require(conn, ctx, "purchase.invoice_gap", args)?;
    Ok(Some((gap, approver)))
}

// ---------- balances ----------

// What one returned unit takes off the debt: its line's share of the invoice TTC (the cost for old receipts).
macro_rules! return_value {
    () => {
        "CAST(ROUND(-m.qty * COALESCE((SELECT rl.debt_unit FROM receipt_line rl
            WHERE rl.receipt_id = r.id AND rl.product_id = m.product_id ORDER BY rl.id LIMIT 1), m.unit_cost)) AS INTEGER)"
    };
}
const RETURN_VALUE: &str = return_value!();

// What we owe supplier `s` (positive: we owe them).
const BALANCE: &str = concat!("(s.opening_balance
    + COALESCE((SELECT SUM(r.total) FROM receipt r WHERE r.supplier_id = s.id AND r.state = 'done' AND r.on_account = 1), 0)
    - COALESCE((SELECT SUM(", return_value!(), ") FROM receipt r
                JOIN stock_move m ON m.reason = 'supplier_return' AND m.ref = 'receipt:' || r.id
                WHERE r.supplier_id = s.id AND r.on_account = 1), 0)
    - COALESCE((SELECT SUM(c.total) FROM supplier_credit c WHERE c.supplier_id = s.id AND c.cancelled = 0), 0)
    - COALESCE((SELECT SUM(p.amount) FROM supplier_payment p WHERE p.supplier_id = s.id AND p.cancelled = 0), 0))");

// Not yet due: receipts younger than the supplier's payment days. Paying the oldest first, the rest is late.
const NOT_DUE: &str = "COALESCE((SELECT SUM(r.total) FROM receipt r WHERE r.supplier_id = s.id AND r.state = 'done'
    AND r.on_account = 1 AND s.payment_days > 0 AND r.validated >= date(?1, '-' || s.payment_days || ' days')), 0)";

/// Total owed to all suppliers now, in centimes (suppliers we paid in advance count as zero).
pub fn supplier_payables_total(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row(
        &format!("SELECT COALESCE(SUM(MAX(b, 0)), 0) FROM (SELECT {BALANCE} AS b FROM supplier s)"),
        [],
        |r| r.get(0),
    )?)
}

pub fn supplier_balance(conn: &Connection, supplier_id: i64) -> Result<i64> {
    conn.query_row(&format!("SELECT {BALANCE} FROM supplier s WHERE s.id = ?1"), [supplier_id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Error::User("unknown_supplier".into()))
}

// ---------- suppliers ----------

#[derive(Deserialize, Default)]
pub struct SupplierInput {
    pub id: Option<i64>,
    pub name: String,
    pub phone: Option<String>,
    pub phone2: Option<String>,
    pub address: Option<String>,
    pub wilaya: Option<String>,
    pub nif: Option<String>,
    pub rc: Option<String>,
    pub nis: Option<String>,
    pub ai: Option<String>,
    pub contact: Option<String>,
    #[serde(default)]
    pub payment_days: i64,
    pub notes: Option<String>,
    #[serde(default)]
    pub opening_balance: i64,
    #[serde(default = "yes")]
    pub active: bool,
}

fn yes() -> bool {
    true
}

const SUPPLIER_COLS: &str = "s.id, s.name, s.phone, s.phone2, s.address, s.wilaya, s.nif, s.rc, s.nis, s.ai, s.contact,
    s.payment_days, s.notes, s.opening_balance, s.active, s.created";

pub fn list_suppliers(conn: &Connection, query: &str, with_inactive: bool) -> Result<Vec<Value>> {
    let q = query.trim();
    rows(
        conn,
        &format!(
            "SELECT *, MAX(0, balance - not_due) AS overdue FROM (
                SELECT {SUPPLIER_COLS}, {BALANCE} AS balance, {NOT_DUE} AS not_due,
                       (SELECT COUNT(*) FROM supplier_product sp WHERE sp.supplier_id = s.id) AS products,
                       (SELECT MAX(r.validated) FROM receipt r WHERE r.supplier_id = s.id AND r.state = 'done') AS last_receipt
                FROM supplier s
                WHERE (?2 OR s.active = 1)
                  AND (?3 = '' OR s.name LIKE ?4 OR s.phone LIKE ?4 OR s.phone2 LIKE ?4 OR s.contact LIKE ?4
                       OR s.wilaya LIKE ?4 OR s.nif = ?3 OR s.rc = ?3))
             ORDER BY active DESC, name COLLATE NOCASE LIMIT 500"
        ),
        params![today(), with_inactive, q, format!("%{q}%")],
    )
}

pub fn supplier_options(conn: &Connection) -> Result<Vec<Value>> {
    rows(conn, "SELECT id, name, payment_days FROM supplier WHERE active = 1 ORDER BY name COLLATE NOCASE", [])
}

pub fn get_supplier(conn: &Connection, id: i64) -> Result<Value> {
    one(
        conn,
        &format!(
            "SELECT *, MAX(0, balance - not_due) AS overdue FROM (
                SELECT {SUPPLIER_COLS}, {BALANCE} AS balance, {NOT_DUE} AS not_due FROM supplier s WHERE s.id = ?2)"
        ),
        params![today(), id],
    )
    .map_err(|_| Error::User("unknown_supplier".into()))
}

pub fn save_supplier(conn: &Connection, s: &SupplierInput) -> Result<i64> {
    let name = s.name.trim();
    if name.is_empty() {
        return user_err("name_required");
    }
    if s.payment_days < 0 || s.payment_days > 365 {
        return user_err("bad_payment_days");
    }
    let taken: Option<i64> = conn
        .query_row("SELECT id FROM supplier WHERE name = ?1 COLLATE NOCASE AND id IS NOT ?2", params![name, s.id], |r| r.get(0))
        .optional()?;
    if taken.is_some() {
        return user_err("supplier_exists");
    }
    let [nif, nis, ai] = crate::customer::tax_ids(&s.nif, &s.nis, &s.ai)?;
    let f = |v: &Option<String>| clean(v);
    match s.id {
        Some(id) => {
            let n = conn.execute(
                "UPDATE supplier SET name=?1, phone=?2, phone2=?3, address=?4, wilaya=?5, nif=?6, rc=?7, nis=?8, ai=?9,
                        contact=?10, payment_days=?11, notes=?12, opening_balance=?13, active=?14 WHERE id=?15",
                params![name, f(&s.phone), f(&s.phone2), f(&s.address), f(&s.wilaya), nif, f(&s.rc), nis, ai,
                        f(&s.contact), s.payment_days, f(&s.notes), s.opening_balance, s.active, id],
            )?;
            if n == 0 {
                return user_err("unknown_supplier");
            }
            // The free text of the receipts follows the new name.
            conn.execute("UPDATE receipt SET supplier = ?1 WHERE supplier_id = ?2", params![name, id])?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO supplier (name, phone, phone2, address, wilaya, nif, rc, nis, ai, contact, payment_days, notes,
                                       opening_balance, active, created)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![name, f(&s.phone), f(&s.phone2), f(&s.address), f(&s.wilaya), nif, f(&s.rc), nis, ai,
                        f(&s.contact), s.payment_days, f(&s.notes), s.opening_balance, s.active, now()],
            )?;
            Ok(conn.last_insert_rowid())
        }
    }
}

// ---------- supplier catalogue ----------

#[derive(Deserialize)]
pub struct SupplierProductInput {
    pub supplier_id: i64,
    pub product_id: i64,
    pub r#ref: Option<String>,
    pub last_price: Option<i64>,
    pub pack_qty: f64,
    #[serde(default)]
    pub preferred: bool,
}

const CATALOGUE_COLS: &str = "sp.supplier_id, sp.product_id, p.name, p.name_ar,
    (SELECT code FROM product_barcode b WHERE b.product_id = p.id ORDER BY qty, id LIMIT 1) AS barcode,
    sp.ref, sp.last_price, sp.pack_qty, sp.last_date, sp.preferred, p.cost_price, p.sale_price, p.stock_qty, p.tva_rate,
    COALESCE(t.track_lots, 0) AS track_lots";

pub fn supplier_products(conn: &Connection, supplier_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        &format!(
            "SELECT {CATALOGUE_COLS} FROM supplier_product sp JOIN product p ON p.id = sp.product_id
             LEFT JOIN product_template t ON t.id = p.template_id
             WHERE sp.supplier_id = ?1 AND p.active = 1 AND COALESCE(t.service, 0) = 0 ORDER BY p.name COLLATE NOCASE"
        ),
        [supplier_id],
    )
}

pub fn product_suppliers(conn: &Connection, product_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        &format!(
            "SELECT {CATALOGUE_COLS}, s.name AS supplier_name FROM supplier_product sp
             JOIN product p ON p.id = sp.product_id JOIN supplier s ON s.id = sp.supplier_id
             LEFT JOIN product_template t ON t.id = p.template_id
             WHERE sp.product_id = ?1 ORDER BY sp.preferred DESC, sp.last_price IS NULL, sp.last_price"
        ),
        [product_id],
    )
}

fn has_preferred(conn: &Connection, product_id: i64) -> Result<bool> {
    Ok(conn.query_row("SELECT EXISTS (SELECT 1 FROM supplier_product WHERE product_id = ?1 AND preferred = 1)", [product_id], |r| r.get(0))?)
}

// One preferred supplier per product: marking one unmarks the others; the first supplier of a product is preferred.
pub fn save_supplier_product(conn: &Connection, i: &SupplierProductInput) -> Result<()> {
    if !(i.pack_qty > 0.0 && i.pack_qty.is_finite()) {
        return user_err("bad_pack");
    }
    if i.last_price.is_some_and(|p| p < 0) {
        return user_err("bad_cost");
    }
    let exists: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM supplier WHERE id = ?1)", [i.supplier_id], |r| r.get(0))?;
    if !exists {
        return user_err("unknown_supplier");
    }
    let product: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM product WHERE id = ?1)", [i.product_id], |r| r.get(0))?;
    if !product {
        return user_err("unknown_product");
    }
    let tx = conn.unchecked_transaction()?;
    let preferred = i.preferred || !has_preferred(&tx, i.product_id)?;
    if preferred {
        tx.execute("UPDATE supplier_product SET preferred = 0 WHERE product_id = ?1 AND supplier_id <> ?2", params![i.product_id, i.supplier_id])?;
    }
    tx.execute(
        "INSERT INTO supplier_product (supplier_id, product_id, ref, last_price, pack_qty, preferred)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (supplier_id, product_id) DO UPDATE SET ref = excluded.ref, last_price = excluded.last_price,
             pack_qty = excluded.pack_qty, preferred = excluded.preferred OR supplier_product.preferred",
        params![i.supplier_id, i.product_id, clean(&i.r#ref), i.last_price, i.pack_qty, preferred],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn remove_supplier_product(conn: &Connection, supplier_id: i64, product_id: i64) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM supplier_product WHERE supplier_id = ?1 AND product_id = ?2", params![supplier_id, product_id])?;
    // Another supplier of the product becomes the preferred one.
    if !has_preferred(&tx, product_id)? {
        tx.execute(
            "UPDATE supplier_product SET preferred = 1 WHERE product_id = ?1 AND supplier_id =
                (SELECT supplier_id FROM supplier_product WHERE product_id = ?1 ORDER BY last_date DESC, supplier_id LIMIT 1)",
            [product_id],
        )?;
    }
    tx.commit()?;
    Ok(())
}

// ---------- receipts (called by stock.rs) ----------

// The price HT the supplier printed last time for a product of this receipt (its last price before this version).
pub fn receipt_last_price(conn: &Connection, receipt_id: i64, product_id: i64) -> Result<Option<i64>> {
    let printed: Option<i64> = conn
        .query_row(
            "SELECT rl.price FROM receipt_line rl JOIN receipt x ON x.id = rl.receipt_id
             WHERE x.state = 'done' AND x.with_tva = 1 AND rl.product_id = ?2 AND rl.price > 0
               AND x.supplier_id = (SELECT supplier_id FROM receipt WHERE id = ?1)
             ORDER BY x.validated DESC, rl.id DESC LIMIT 1",
            params![receipt_id, product_id],
            |r| r.get(0),
        )
        .optional()?;
    if printed.is_some() {
        return Ok(printed);
    }
    Ok(conn
        .query_row(
            "SELECT sp.last_price FROM receipt r JOIN supplier_product sp ON sp.supplier_id = r.supplier_id AND sp.product_id = ?2
             WHERE r.id = ?1",
            params![receipt_id, product_id],
            |r| r.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten())
}

// A carton scanned on a receipt tells the supplier's pack size, when the catalogue does not know it yet.
pub fn learn_pack(conn: &Connection, receipt_id: i64, product_id: i64, qty: f64) -> Result<()> {
    if qty > 1.0 && qty.fract() == 0.0 {
        conn.execute(
            "UPDATE supplier_product SET pack_qty = ?3 WHERE product_id = ?2 AND pack_qty = 1
               AND supplier_id = (SELECT supplier_id FROM receipt WHERE id = ?1)",
            params![receipt_id, product_id, qty],
        )?;
    }
    Ok(())
}

// Sale prices a draft receipt will change on validation: [{product_id, name, old, new}].
pub fn receipt_price_changes(conn: &Connection, receipt_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT rl.product_id, p.name, p.sale_price AS old, rl.sale_price AS new
         FROM receipt_line rl JOIN receipt r ON r.id = rl.receipt_id JOIN product p ON p.id = rl.product_id
         WHERE rl.receipt_id = ?1 AND r.state = 'draft' AND rl.qty + rl.free_qty > 0
           AND rl.sale_price IS NOT NULL AND rl.sale_price <> p.sale_price
         GROUP BY rl.product_id",
        [receipt_id],
    )
}

// Inside the validation transaction: the supplier's catalogue learns the prices, new sale prices apply,
// and the purchase order the receipt comes from is marked partly or fully received.
pub fn receipt_validated(conn: &Connection, receipt_id: i64) -> Result<()> {
    let (supplier_id, order_id, day): (Option<i64>, Option<i64>, String) = conn.query_row(
        "SELECT supplier_id, order_id, substr(COALESCE(validated, date), 1, 10) FROM receipt WHERE id = ?1",
        [receipt_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let lines: Vec<(i64, i64, Option<i64>)> = conn
        .prepare("SELECT product_id, unit_cost, sale_price FROM receipt_line WHERE receipt_id = ?1 ORDER BY id")?
        .query_map([receipt_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (product_id, unit_cost, sale_price) in lines {
        if let Some(sid) = supplier_id {
            let preferred = !has_preferred(conn, product_id)?;
            conn.execute(
                "INSERT INTO supplier_product (supplier_id, product_id, last_price, last_date, preferred) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (supplier_id, product_id) DO UPDATE SET last_price = excluded.last_price, last_date = excluded.last_date",
                params![sid, product_id, unit_cost, day, preferred],
            )?;
        }
        if let Some(price) = sale_price {
            let old: i64 = conn.query_row("SELECT sale_price FROM product WHERE id = ?1", [product_id], |r| r.get(0))?;
            if price != old {
                // The variant's own maximum, else its article's.
                if crate::catalog::max_price(conn, product_id)?.is_some_and(|m| price > m) {
                    return user_err("sale_above_max_price");
                }
                conn.execute("UPDATE product SET sale_price = ?1 WHERE id = ?2", params![price, product_id])?;
                let user: Option<i64> = conn.query_row("SELECT user_id FROM receipt WHERE id = ?1", [receipt_id], |r| r.get(0))?;
                crate::sheet::record_price(conn, product_id, old, price, user, "receipt")?;
            }
        }
    }
    if let Some(oid) = order_id {
        refresh_order_state(conn, oid)?;
    }
    Ok(())
}

// ---------- payments ----------

#[derive(Deserialize, Default)]
pub struct PaymentInput {
    #[serde(default)]
    pub supplier_id: i64,
    #[serde(default)]
    pub receipt_id: Option<i64>,
    pub amount: i64,
    pub method: String,
    pub reference: Option<String>,
    pub date: Option<String>,
    pub note: Option<String>,
    // Cash taken from the drawer of this open till session (None: from the safe or the bank).
    #[serde(default)]
    pub session_id: Option<i64>,
}

pub const PAYMENT_METHODS: [&str; 3] = ["cash", "cheque", "transfer"];

pub fn check_payment(p: &PaymentInput) -> Result<()> {
    if p.amount <= 0 {
        return user_err("bad_amount");
    }
    if !PAYMENT_METHODS.contains(&p.method.as_str()) {
        return user_err("bad_method");
    }
    // A cheque or a transfer is traced by its number.
    if p.method != "cash" && clean(&p.reference).is_none() {
        return user_err("reference_required");
    }
    check_date(&clean(&p.date))
}

pub fn add_payment(conn: &Connection, store_id: Option<i64>, user_id: Option<i64>, p: &PaymentInput) -> Result<i64> {
    check_payment(p)?;
    supplier_balance(conn, p.supplier_id)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO supplier_payment (supplier_id, store_id, receipt_id, date, amount, method, reference, note, user_id, created)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![p.supplier_id, store_id, p.receipt_id, clean(&p.date).unwrap_or_else(today), p.amount, p.method,
                clean(&p.reference), clean(&p.note), user_id, now()],
    )?;
    let id = tx.last_insert_rowid();
    if let Some(session) = p.session_id {
        take_from_till(&tx, store_id, user_id, session, id, p)?;
    }
    tx.commit()?;
    Ok(id)
}

// ---------- cash taken from a till ----------

// Cash in the drawer of an open session: the expected cash of the till (till.rs, summary): keep them in step.
pub(crate) const DRAWER_CASH: &str = "cs.opening_float
    + COALESCE((SELECT SUM(p.amount) FROM sale_payment p JOIN sale s ON s.id = p.sale_id
                WHERE s.session_id = cs.id AND p.method = 'cash'), 0)
    + COALESCE((SELECT SUM(CASE WHEN m.kind = 'in' THEN m.amount ELSE -m.amount END) FROM cash_movement m
                WHERE m.session_id = cs.id), 0)
    + COALESCE((SELECT SUM(c.amount) FROM cash_customer_payment c WHERE c.session_id = cs.id), 0)";

/// Open tills of the store a cash payment can be taken from, with the cash in their drawer.
pub fn cash_sources(conn: &Connection, store_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        &format!(
            "SELECT cs.id AS session_id, r.name AS register, u.name AS user_name, cs.opened, {DRAWER_CASH} AS cash
             FROM cash_session cs JOIN register r ON r.id = cs.register_id JOIN app_user u ON u.id = cs.user_id
             WHERE cs.state = 'open' AND cs.store_id = ?1 ORDER BY r.name COLLATE NOCASE"
        ),
        [store_id],
    )
}

// The till movement of a payment ends with this tag: it is how a cancelled payment finds its cash again.
fn till_tag(payment_id: i64) -> String {
    format!("(P-{payment_id})")
}

fn till_reason(conn: &Connection, cancel: bool, supplier: &str, payment_id: i64) -> Result<String> {
    let lang: Option<String> = conn.query_row("SELECT value FROM setting WHERE key = 'shop_language'", [], |r| r.get(0)).optional()?;
    let ar = lang.as_deref() == Some("ar");
    let head = match (ar, cancel) {
        (false, false) => "Paiement fournisseur",
        (false, true) => "Annulation paiement fournisseur",
        (true, false) => "دفع للمورد",
        (true, true) => "إلغاء دفع للمورد",
    };
    Ok(format!("{head} : {supplier} {}", till_tag(payment_id)))
}

// The cash leaves the drawer now: a cash movement out on the open session, never more than the drawer holds.
fn take_from_till(conn: &Connection, store_id: Option<i64>, user_id: Option<i64>, session: i64, payment_id: i64, p: &PaymentInput) -> Result<()> {
    if p.method != "cash" {
        return user_err("bad_method");
    }
    if clean(&p.date).is_some_and(|d| d != today()) {
        return user_err("till_today");
    }
    let cash: Option<i64> = conn
        .query_row(
            &format!("SELECT {DRAWER_CASH} FROM cash_session cs WHERE cs.id = ?1 AND cs.state = 'open' AND cs.store_id IS ?2"),
            params![session, store_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(cash) = cash else { return user_err("till_closed") };
    if cash < p.amount {
        return user_err("not_enough_cash");
    }
    let name: String = conn.query_row("SELECT name FROM supplier WHERE id = ?1", [p.supplier_id], |r| r.get(0))?;
    conn.execute(
        "INSERT INTO cash_movement (session_id, date, kind, amount, reason, user_id) VALUES (?1, ?2, 'out', ?3, ?4, ?5)",
        params![session, now(), p.amount, till_reason(conn, false, &name, payment_id)?, user_id],
    )?;
    Ok(())
}

#[derive(Debug)]
pub struct Cancelled {
    pub supplier_id: i64,
    // The payment's cash came from a till: Some(true) when it went back into the still open drawer,
    // Some(false) when that session is closed (the cash must be put back by hand).
    pub till_back: Option<bool>,
}

// A payment typed by mistake is cancelled, never deleted: it stays in the list, crossed out.
pub fn cancel_payment(conn: &Connection, user_id: Option<i64>, id: i64) -> Result<Cancelled> {
    let tx = conn.unchecked_transaction()?;
    let row: Option<(i64, i64, String)> = tx
        .query_row(
            "UPDATE supplier_payment SET cancelled = 1 WHERE id = ?1 AND cancelled = 0
             RETURNING supplier_id, amount, (SELECT name FROM supplier WHERE id = supplier_id)",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((supplier_id, amount, name)) = row else { return user_err("not_found") };
    let out: Option<(i64, String)> = tx
        .query_row(
            "SELECT s.id, s.state FROM cash_movement m JOIN cash_session s ON s.id = m.session_id
             WHERE m.kind = 'out' AND m.reason LIKE '%' || ?1",
            [till_tag(id)],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let till_back = match out {
        Some((session, state)) if state == "open" => {
            tx.execute(
                "INSERT INTO cash_movement (session_id, date, kind, amount, reason, user_id) VALUES (?1, ?2, 'in', ?3, ?4, ?5)",
                params![session, now(), amount, till_reason(&tx, true, &name, id)?, user_id],
            )?;
            Some(true)
        }
        Some(_) => Some(false),
        None => None,
    };
    tx.commit()?;
    Ok(Cancelled { supplier_id, till_back })
}

pub fn list_payments(conn: &Connection, supplier_id: Option<i64>) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT p.id, p.supplier_id, s.name AS supplier_name, p.receipt_id, p.date, p.amount, p.method, p.reference, p.note,
                p.cancelled, p.created, u.name AS user_name, st.name AS store_name,
                CASE WHEN p.method = 'cash' THEN (SELECT r.name FROM cash_movement m JOIN cash_session cs ON cs.id = m.session_id
                    JOIN register r ON r.id = cs.register_id WHERE m.kind = 'out' AND m.reason LIKE '%(P-' || p.id || ')') END AS till
         FROM supplier_payment p JOIN supplier s ON s.id = p.supplier_id
         LEFT JOIN app_user u ON u.id = p.user_id LEFT JOIN store st ON st.id = p.store_id
         WHERE ?1 IS NULL OR p.supplier_id = ?1
         ORDER BY p.date DESC, p.id DESC LIMIT 500",
        [supplier_id],
    )
}

pub fn supplier_receipts(conn: &Connection, supplier_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        &format!("SELECT r.id, r.date, r.validated, r.store_id, st.name AS store_name, r.reference, r.invoice_number, r.invoice_date,
                r.order_id, r.state, r.total, r.total_ht, r.total_tva, r.on_account, u.name AS user_name,
                (SELECT COUNT(*) FROM receipt_line WHERE receipt_id = r.id) AS lines,
                COALESCE((SELECT SUM({RETURN_VALUE}) FROM stock_move m
                          WHERE m.reason = 'supplier_return' AND m.ref = 'receipt:' || r.id), 0) AS returned,
                (SELECT COUNT(*) FROM receipt_attachment a WHERE a.receipt_id = r.id) AS attachments
         FROM receipt r LEFT JOIN store st ON st.id = r.store_id LEFT JOIN app_user u ON u.id = r.user_id
         WHERE r.supplier_id = ?1 AND r.state <> 'cancelled'
         ORDER BY r.id DESC LIMIT 500"),
        [supplier_id],
    )
}

// ---------- statement ----------

// Every entry of the account, oldest first, with the running balance. `from`/`to` (YYYY-MM-DD) cut the
// period; what came before `from` is the opening line.
pub fn statement(conn: &Connection, supplier_id: i64, from: Option<String>, to: Option<String>) -> Result<Value> {
    check_date(&from)?;
    check_date(&to)?;
    let supplier = get_supplier(conn, supplier_id)?;
    let entries = rows(
        conn,
        &format!("SELECT * FROM (
            SELECT s.created AS date, 'opening' AS kind, NULL AS doc_id, NULL AS ref, s.opening_balance AS debit, 0 AS credit
            FROM supplier s WHERE s.id = ?1 AND s.opening_balance <> 0
            UNION ALL
            SELECT r.validated, 'receipt', r.id, COALESCE(r.invoice_number, r.reference), r.total, 0
            FROM receipt r WHERE r.supplier_id = ?1 AND r.state = 'done' AND r.on_account = 1
            UNION ALL
            SELECT m.date, 'return', r.id, COALESCE(r.invoice_number, r.reference), 0, SUM({RETURN_VALUE})
            FROM receipt r JOIN stock_move m ON m.reason = 'supplier_return' AND m.ref = 'receipt:' || r.id
            WHERE r.supplier_id = ?1 AND r.on_account = 1 GROUP BY r.id, m.date
            UNION ALL
            SELECT c.date || ' ' || substr(c.created, 12), 'credit', c.id, c.number, 0, c.total
            FROM supplier_credit c WHERE c.supplier_id = ?1 AND c.cancelled = 0
            UNION ALL
            SELECT p.date || ' ' || substr(p.created, 12), 'payment_' || p.method, p.id, p.reference, 0, p.amount
            FROM supplier_payment p WHERE p.supplier_id = ?1 AND p.cancelled = 0)
         ORDER BY date, CASE kind WHEN 'opening' THEN 0 WHEN 'receipt' THEN 1 WHEN 'return' THEN 2 WHEN 'credit' THEN 3 ELSE 4 END, doc_id"),
        [supplier_id],
    )?;
    let day = |v: &Value| v["date"].as_str().unwrap_or("").chars().take(10).collect::<String>();
    let mut opening = 0i64;
    let mut balance = 0i64;
    let mut lines = vec![];
    for mut e in entries {
        let amount = e["debit"].as_i64().unwrap_or(0) - e["credit"].as_i64().unwrap_or(0);
        let d = day(&e);
        if from.as_deref().is_some_and(|f| d.as_str() < f) {
            opening += amount;
            balance += amount;
            continue;
        }
        if to.as_deref().is_some_and(|t| d.as_str() > t) {
            continue;
        }
        balance += amount;
        e["balance"] = json!(balance);
        lines.push(e);
    }
    let debit: i64 = lines.iter().map(|e| e["debit"].as_i64().unwrap_or(0)).sum();
    let credit: i64 = lines.iter().map(|e| e["credit"].as_i64().unwrap_or(0)).sum();
    Ok(json!({
        "supplier": supplier, "from": from, "to": to, "opening": opening, "lines": lines,
        "debit": debit, "credit": credit, "closing": balance,
    }))
}

// ---------- credit notes ----------

pub const CREDIT_REASONS: [&str; 5] = ["year_end", "price_error", "rebate", "damaged", "other"];

#[derive(Deserialize, Default)]
pub struct CreditInput {
    pub supplier_id: i64,
    pub date: Option<String>,
    pub number: Option<String>,
    pub reason: String,
    pub note: Option<String>,
    pub amount_ht: i64,
    pub tva_rate: i64,
}

// A credit note without goods (year-end discount, price error, rebate): it lowers the debt.
pub fn add_credit(conn: &Connection, store_id: Option<i64>, user_id: Option<i64>, c: &CreditInput) -> Result<i64> {
    if c.amount_ht <= 0 {
        return user_err("bad_amount");
    }
    if !TVA_RATES.contains(&c.tva_rate) {
        return user_err("bad_tva");
    }
    if !CREDIT_REASONS.contains(&c.reason.as_str()) {
        return user_err("bad_reason");
    }
    if c.reason == "other" && clean(&c.note).is_none() {
        return user_err("note_required");
    }
    check_date(&clean(&c.date))?;
    supplier_balance(conn, c.supplier_id)?;
    let tva = (c.amount_ht as f64 * c.tva_rate as f64 / 100.0).round() as i64;
    conn.execute(
        "INSERT INTO supplier_credit (supplier_id, store_id, date, number, reason, note, amount_ht, tva_rate, tva, total, user_id, created)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![c.supplier_id, store_id, clean(&c.date).unwrap_or_else(today), clean(&c.number), c.reason, clean(&c.note),
                c.amount_ht, c.tva_rate, tva, c.amount_ht + tva, user_id, now()],
    )?;
    Ok(conn.last_insert_rowid())
}

// Cancelled, never deleted: it stays in the list, crossed out.
pub fn cancel_credit(conn: &Connection, id: i64) -> Result<i64> {
    let supplier: Option<i64> = conn
        .query_row("UPDATE supplier_credit SET cancelled = 1 WHERE id = ?1 AND cancelled = 0 RETURNING supplier_id", [id], |r| r.get(0))
        .optional()?;
    supplier.ok_or_else(|| Error::User("not_found".into()))
}

pub fn list_credits(conn: &Connection, supplier_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT c.id, c.supplier_id, c.date, c.number, c.reason, c.note, c.amount_ht, c.tva_rate, c.tva, c.total, c.cancelled,
                c.created, u.name AS user_name
         FROM supplier_credit c LEFT JOIN app_user u ON u.id = c.user_id
         WHERE c.supplier_id = ?1 ORDER BY c.date DESC, c.id DESC LIMIT 500",
        [supplier_id],
    )
}

// ---------- scans of the paper invoice ----------

pub const MAX_ATTACHMENT: usize = 3 * 1024 * 1024;

// data: a data URL or plain base64. The type is read from the file itself: JPEG, PNG or PDF only.
pub fn add_attachment(conn: &Connection, store_id: i64, user_id: Option<i64>, receipt_id: i64, name: &str, data: &str) -> Result<i64> {
    use base64::Engine;
    let found: Option<i64> =
        conn.query_row("SELECT id FROM receipt WHERE id = ?1 AND store_id = ?2", params![receipt_id, store_id], |r| r.get(0)).optional()?;
    if found.is_none() {
        return user_err("not_found");
    }
    let raw = data.split_once("base64,").map_or(data, |(_, d)| d);
    if raw.len() > MAX_ATTACHMENT / 3 * 4 + 8 {
        return user_err("file_too_big");
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(raw.trim()).map_err(|_| Error::User("bad_file".into()))?;
    if bytes.len() > MAX_ATTACHMENT {
        return user_err("file_too_big");
    }
    let mime = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(b"%PDF") {
        "application/pdf"
    } else {
        return user_err("bad_file");
    };
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(120).collect();
    let name = if name.is_empty() { "facture".to_string() } else { name };
    conn.execute(
        "INSERT INTO receipt_attachment (receipt_id, name, mime, size, data, user_id, created) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![receipt_id, name, mime, bytes.len() as i64, bytes, user_id, now()],
    )?;
    Ok(conn.last_insert_rowid())
}

const ATTACHMENT_COLS: &str = "a.id, a.receipt_id, a.name, a.mime, a.size, a.created, u.name AS user_name";

pub fn receipt_attachments(conn: &Connection, receipt_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        &format!("SELECT {ATTACHMENT_COLS} FROM receipt_attachment a LEFT JOIN app_user u ON u.id = a.user_id
                  WHERE a.receipt_id = ?1 ORDER BY a.id"),
        [receipt_id],
    )
}

pub fn supplier_attachments(conn: &Connection, supplier_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        &format!("SELECT {ATTACHMENT_COLS}, r.invoice_number, r.invoice_date, r.validated, r.date AS receipt_date, r.state
                  FROM receipt_attachment a JOIN receipt r ON r.id = a.receipt_id LEFT JOIN app_user u ON u.id = a.user_id
                  WHERE r.supplier_id = ?1 ORDER BY a.id DESC LIMIT 500"),
        [supplier_id],
    )
}

// The file as a data URL, for viewing and downloading.
pub fn get_attachment(conn: &Connection, id: i64) -> Result<Value> {
    use base64::Engine;
    let (name, mime, data): (String, String, Vec<u8>) = conn
        .query_row("SELECT name, mime, data FROM receipt_attachment WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or_else(|| Error::User("not_found".into()))?;
    Ok(json!({ "id": id, "name": name, "mime": mime,
               "data": format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(data)) }))
}

// A file added by mistake goes away only while the receipt is a draft; after validation it is evidence.
pub fn remove_attachment(conn: &Connection, store_id: i64, id: i64) -> Result<i64> {
    let (receipt_id, state): (i64, String) = conn
        .query_row(
            "SELECT r.id, r.state FROM receipt_attachment a JOIN receipt r ON r.id = a.receipt_id WHERE a.id = ?1 AND r.store_id = ?2",
            params![id, store_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| Error::User("not_found".into()))?;
    if state != "draft" {
        return user_err("not_draft");
    }
    conn.execute("DELETE FROM receipt_attachment WHERE id = ?1", [id])?;
    Ok(receipt_id)
}

// ---------- purchase register ----------

// Supplier invoices (validated receipts), returns and credit notes of a period, dated by the invoice date:
// HT, deductible VAT per rate, stamp duty and TTC. Old receipts (before VAT was typed) count without VAT.
pub fn register(conn: &Connection, from: &str, to: &str) -> Result<Value> {
    check_date(&Some(from.to_string()))?;
    check_date(&Some(to.to_string()))?;
    let receipts = rows(
        conn,
        "SELECT 'receipt' AS kind, r.id, COALESCE(r.invoice_date, substr(r.validated, 1, 10)) AS date,
                COALESCE(s.name, r.supplier) AS supplier, s.nif, s.rc, r.invoice_number AS number, r.with_tva,
                r.total_ht AS ht, r.stamp, r.total AS ttc,
                COALESCE((SELECT tva FROM receipt_tax WHERE receipt_id = r.id AND rate = 9), 0) AS tva_9,
                COALESCE((SELECT tva FROM receipt_tax WHERE receipt_id = r.id AND rate = 19), 0) AS tva_19,
                COALESCE((SELECT base FROM receipt_tax WHERE receipt_id = r.id AND rate = 0), 0) AS base_0,
                COALESCE((SELECT base FROM receipt_tax WHERE receipt_id = r.id AND rate = 9), 0) AS base_9,
                COALESCE((SELECT base FROM receipt_tax WHERE receipt_id = r.id AND rate = 19), 0) AS base_19
         FROM receipt r LEFT JOIN supplier s ON s.id = r.supplier_id
         WHERE r.state = 'done' AND COALESCE(r.invoice_date, substr(r.validated, 1, 10)) BETWEEN ?1 AND ?2",
        params![from, to],
    )?;
    // Returns: each unit at its line's share of the invoice, split back into HT and VAT by the line's rate.
    let returns = rows(
        conn,
        "SELECT 'return' AS kind, r.id, substr(m.date, 1, 10) AS date, COALESCE(s.name, r.supplier) AS supplier, s.nif, s.rc,
                r.invoice_number AS number, r.with_tva, rl.tva_rate AS rate,
                SUM(-m.qty * COALESCE(rl.debt_unit, m.unit_cost)) AS ttc
         FROM stock_move m JOIN receipt r ON m.ref = 'receipt:' || r.id LEFT JOIN supplier s ON s.id = r.supplier_id
         LEFT JOIN receipt_line rl ON rl.id = (SELECT x.id FROM receipt_line x WHERE x.receipt_id = r.id AND x.product_id = m.product_id
                                               ORDER BY x.id LIMIT 1)
         WHERE m.reason = 'supplier_return' AND substr(m.date, 1, 10) BETWEEN ?1 AND ?2
         GROUP BY r.id, substr(m.date, 1, 10), rl.tva_rate",
        params![from, to],
    )?;
    let credits = rows(
        conn,
        "SELECT 'credit' AS kind, c.id, c.date, s.name AS supplier, s.nif, s.rc, c.number, c.reason, c.amount_ht, c.tva_rate, c.tva, c.total
         FROM supplier_credit c JOIN supplier s ON s.id = c.supplier_id
         WHERE c.cancelled = 0 AND c.date BETWEEN ?1 AND ?2",
        params![from, to],
    )?;
    let mut list: Vec<Value> = vec![];
    for r in receipts {
        let mut r = r;
        if r["with_tva"].as_i64() == Some(0) {
            // Before VAT was typed: everything is HT at an unknown rate.
            r["ht"] = r["ttc"].clone();
            r["base_0"] = json!(0);
        }
        list.push(r);
    }
    // One row per return and day: rates merged.
    let mut merged: Vec<Value> = vec![];
    for r in returns {
        let ttc = r["ttc"].as_f64().unwrap_or(0.0);
        let rate = if r["with_tva"].as_i64() == Some(0) { 0 } else { r["rate"].as_i64().unwrap_or(0) };
        let ht = (ttc / (1.0 + rate as f64 / 100.0)).round() as i64;
        let ttc = ttc.round() as i64;
        let tva = ttc - ht;
        let key = (r["id"].as_i64(), r["date"].as_str().map(String::from));
        let row = match merged.iter_mut().find(|x| (x["id"].as_i64(), x["date"].as_str().map(String::from)) == key) {
            Some(x) => x,
            None => {
                merged.push(json!({ "kind": "return", "id": r["id"], "date": r["date"], "supplier": r["supplier"], "nif": r["nif"],
                    "rc": r["rc"], "number": r["number"], "with_tva": r["with_tva"], "ht": 0, "stamp": 0, "ttc": 0,
                    "tva_9": 0, "tva_19": 0, "base_0": 0, "base_9": 0, "base_19": 0 }));
                merged.last_mut().unwrap()
            }
        };
        let add = |row: &mut Value, k: &str, v: i64| row[k] = json!(row[k].as_i64().unwrap_or(0) - v);
        add(row, "ht", ht);
        add(row, "ttc", ttc);
        if rate == 9 || rate == 19 {
            add(row, &format!("tva_{rate}"), tva);
        }
        if r["with_tva"].as_i64() != Some(0) {
            add(row, &format!("base_{rate}"), ht);
        }
    }
    list.extend(merged);
    for c in credits {
        let rate = c["tva_rate"].as_i64().unwrap_or(0);
        let (ht, tva, total) = (c["amount_ht"].as_i64().unwrap_or(0), c["tva"].as_i64().unwrap_or(0), c["total"].as_i64().unwrap_or(0));
        let mut row = json!({ "kind": "credit", "id": c["id"], "date": c["date"], "supplier": c["supplier"], "nif": c["nif"], "rc": c["rc"],
            "number": c["number"], "reason": c["reason"], "with_tva": 1, "ht": -ht, "stamp": 0, "ttc": -total,
            "tva_9": 0, "tva_19": 0, "base_0": 0, "base_9": 0, "base_19": 0 });
        row[format!("base_{rate}")] = json!(-ht);
        if rate > 0 {
            row[format!("tva_{rate}")] = json!(-tva);
        }
        list.push(row);
    }
    list.sort_by(|a, b| {
        (a["date"].as_str(), a["kind"].as_str(), a["id"].as_i64()).cmp(&(b["date"].as_str(), b["kind"].as_str(), b["id"].as_i64()))
    });
    let sum = |k: &str| list.iter().map(|r| r[k].as_i64().unwrap_or(0)).sum::<i64>();
    let totals = json!({
        "ht": sum("ht"), "tva_9": sum("tva_9"), "tva_19": sum("tva_19"), "tva": sum("tva_9") + sum("tva_19"),
        "stamp": sum("stamp"), "ttc": sum("ttc"), "base_0": sum("base_0"), "base_9": sum("base_9"), "base_19": sum("base_19"),
        "untaxed": list.iter().filter(|r| r["with_tva"].as_i64() == Some(0)).map(|r| r["ht"].as_i64().unwrap_or(0)).sum::<i64>(),
    });
    Ok(json!({ "from": from, "to": to, "rows": list, "totals": totals }))
}

// ---------- purchase orders ----------

#[derive(Deserialize)]
pub struct OrderLineInput {
    pub product_id: i64,
    pub qty: f64,
    pub unit_price: i64,
    // None: the product's VAT.
    #[serde(default)]
    pub tva_rate: Option<i64>,
}

#[derive(Deserialize)]
pub struct OrderInput {
    pub id: Option<i64>,
    pub supplier_id: i64,
    pub expected_date: Option<String>,
    pub note: Option<String>,
    pub lines: Vec<OrderLineInput>,
}

fn order_head(conn: &Connection, store_id: i64, id: i64) -> Result<(i64, String)> {
    conn.query_row("SELECT supplier_id, state FROM purchase_order WHERE id = ?1 AND store_id = ?2", params![id, store_id], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
    .optional()?
    .ok_or_else(|| Error::User("not_found".into()))
}

pub fn save_order(conn: &Connection, store_id: i64, user_id: Option<i64>, o: &OrderInput) -> Result<i64> {
    check_date(&clean(&o.expected_date))?;
    let active: Option<bool> = conn.query_row("SELECT active FROM supplier WHERE id = ?1", [o.supplier_id], |r| r.get(0)).optional()?;
    if active != Some(true) {
        return user_err("unknown_supplier");
    }
    let tx = conn.unchecked_transaction()?;
    let id = match o.id {
        Some(id) => {
            if order_head(&tx, store_id, id)?.1 != "draft" {
                return user_err("not_draft");
            }
            tx.execute(
                "UPDATE purchase_order SET supplier_id = ?1, expected_date = ?2, note = ?3 WHERE id = ?4",
                params![o.supplier_id, clean(&o.expected_date), clean(&o.note), id],
            )?;
            tx.execute("DELETE FROM purchase_order_line WHERE order_id = ?1", [id])?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO purchase_order (store_id, supplier_id, expected_date, note, created, created_by) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![store_id, o.supplier_id, clean(&o.expected_date), clean(&o.note), now(), user_id],
            )?;
            tx.last_insert_rowid()
        }
    };
    let mut total = 0i64;
    for l in &o.lines {
        if !(l.qty > 0.0 && l.qty.is_finite()) {
            return user_err("bad_qty");
        }
        if l.unit_price < 0 {
            return user_err("bad_cost");
        }
        if l.tva_rate.is_some_and(|r| !TVA_RATES.contains(&r)) {
            return user_err("bad_tva");
        }
        tx.execute(
            "INSERT INTO purchase_order_line (order_id, product_id, qty, unit_price, tva_rate)
             SELECT ?1, ?2, ?3, ?4, COALESCE(?5, (SELECT tva_rate FROM product WHERE id = ?2))",
            params![id, l.product_id, l.qty, l.unit_price, l.tva_rate],
        )
        .map_err(|e| if matches!(e, rusqlite::Error::SqliteFailure(..)) { Error::User("unknown_product".into()) } else { e.into() })?;
        total += (l.qty * l.unit_price as f64).round() as i64;
    }
    tx.execute("UPDATE purchase_order SET total = ?1 WHERE id = ?2", params![total, id])?;
    tx.commit()?;
    Ok(id)
}

pub fn send_order(conn: &Connection, store_id: i64, id: i64) -> Result<()> {
    if order_head(conn, store_id, id)?.1 != "draft" {
        return user_err("not_draft");
    }
    let lines: i64 = conn.query_row("SELECT COUNT(*) FROM purchase_order_line WHERE order_id = ?1", [id], |r| r.get(0))?;
    if lines == 0 {
        return user_err("empty");
    }
    conn.execute("UPDATE purchase_order SET state = 'sent', sent = ?1 WHERE id = ?2", params![now(), id])?;
    Ok(())
}

// What is still expected is dropped; what was received stays.
pub fn cancel_order(conn: &Connection, store_id: i64, id: i64) -> Result<()> {
    if !["draft", "sent", "partial"].contains(&order_head(conn, store_id, id)?.1.as_str()) {
        return user_err("order_closed");
    }
    conn.execute("UPDATE purchase_order SET state = 'cancelled' WHERE id = ?1", [id])?;
    Ok(())
}

const RECEIVED: &str = "COALESCE((SELECT SUM(rl.qty) FROM receipt_line rl JOIN receipt r ON r.id = rl.receipt_id
    WHERE rl.order_line_id = ol.id AND r.state = 'done'), 0)";

fn refresh_order_state(conn: &Connection, id: i64) -> Result<()> {
    let (lines, complete): (i64, i64) = conn.query_row(
        &format!("SELECT COUNT(*), SUM({RECEIVED} >= ol.qty - 1e-9) FROM purchase_order_line ol WHERE ol.order_id = ?1"),
        [id],
        |r| Ok((r.get(0)?, r.get::<_, Option<i64>>(1)?.unwrap_or(0))),
    )?;
    let any: bool = conn.query_row(
        &format!("SELECT EXISTS (SELECT 1 FROM purchase_order_line ol WHERE ol.order_id = ?1 AND {RECEIVED} > 0)"),
        [id],
        |r| r.get(0),
    )?;
    let state = if lines > 0 && complete == lines { "received" } else if any { "partial" } else { "sent" };
    conn.execute("UPDATE purchase_order SET state = ?1 WHERE id = ?2 AND state <> 'cancelled'", params![state, id])?;
    Ok(())
}

// The receipt of an order, prefilled with what is still expected. A draft receipt already open for it is reused.
pub fn receive_order(conn: &Connection, store_id: i64, user_id: Option<i64>, id: i64) -> Result<i64> {
    let (supplier_id, state) = order_head(conn, store_id, id)?;
    if !["draft", "sent", "partial"].contains(&state.as_str()) {
        return user_err("order_closed");
    }
    let open: Option<i64> = conn
        .query_row("SELECT id FROM receipt WHERE order_id = ?1 AND state = 'draft' ORDER BY id DESC LIMIT 1", [id], |r| r.get(0))
        .optional()?;
    if let Some(rid) = open {
        return Ok(rid);
    }
    let tx = conn.unchecked_transaction()?;
    if state == "draft" {
        send_order(&tx, store_id, id)?;
    }
    tx.execute(
        "INSERT INTO receipt (store_id, supplier_id, supplier, order_id, date, user_id)
         SELECT ?1, s.id, s.name, ?2, ?3, ?4 FROM supplier s WHERE s.id = ?5",
        params![store_id, id, now(), user_id, supplier_id],
    )?;
    let rid = tx.last_insert_rowid();
    let n = tx.execute(
        &format!(
            "INSERT INTO receipt_line (receipt_id, product_id, qty, unit_cost, price, tva_rate, order_line_id)
             SELECT ?1, ol.product_id, ol.qty - {RECEIVED}, ol.unit_price, ol.unit_price, ol.tva_rate, ol.id FROM purchase_order_line ol
             WHERE ol.order_id = ?2 AND ol.qty - {RECEIVED} > 1e-9 ORDER BY ol.id"
        ),
        params![rid, id],
    )?;
    if n == 0 {
        return user_err("nothing_to_receive");
    }
    recompute(&tx, rid)?;
    tx.commit()?;
    Ok(rid)
}

// Products of this supplier at or under their minimum in the store, up to the maximum, rounded up to full packs.
// A product with a preferred supplier is only suggested to that supplier.
pub fn suggest_order(conn: &Connection, store_id: i64, supplier_id: i64) -> Result<Vec<Value>> {
    let list = rows(
        conn,
        "SELECT * FROM (
            SELECT p.id AS product_id, p.name, p.name_ar, sp.ref, sp.pack_qty, p.tva_rate,
                   COALESCE(sp.last_price, p.cost_price) AS unit_price,
                   COALESCE((SELECT SUM(q.qty) FROM stock_quant q JOIN location l ON l.id = q.location_id
                             WHERE q.product_id = p.id AND l.store_id = ?1 AND l.kind = 'internal'), 0) AS stock,
                   r.min_qty, r.max_qty
            FROM supplier_product sp JOIN product p ON p.id = sp.product_id
            JOIN reorder_rule r ON r.product_id = p.id AND r.store_id = ?1
            WHERE sp.supplier_id = ?2 AND p.active = 1
              AND NOT EXISTS (SELECT 1 FROM product_template st WHERE st.id = p.template_id AND st.service = 1)
              AND (sp.preferred = 1 OR NOT EXISTS (SELECT 1 FROM supplier_product x WHERE x.product_id = p.id AND x.preferred = 1)))
         WHERE stock <= min_qty AND MAX(max_qty, min_qty) - stock > 0
         ORDER BY name COLLATE NOCASE",
        params![store_id, supplier_id],
    )?;
    Ok(list
        .into_iter()
        .map(|mut v| {
            let stock = v["stock"].as_f64().unwrap_or(0.0);
            let target = v["max_qty"].as_f64().unwrap_or(0.0).max(v["min_qty"].as_f64().unwrap_or(0.0));
            let pack = v["pack_qty"].as_f64().filter(|p| *p > 0.0).unwrap_or(1.0);
            v["qty"] = json!(((target - stock) / pack - 1e-9).ceil() * pack);
            v
        })
        .collect())
}

const ORDER_HEAD: &str = "SELECT po.id, po.store_id, st.name AS store_name, po.supplier_id, s.name AS supplier_name, po.state,
        po.created, po.sent, po.expected_date, po.note, po.total, u.name AS user_name,
        (SELECT CAST(COALESCE(SUM(ROUND(ol.qty * ol.unit_price * ol.tva_rate / 100.0)), 0) AS INTEGER) FROM purchase_order_line ol
         WHERE ol.order_id = po.id) AS total_tva,
        (SELECT COUNT(*) FROM purchase_order_line WHERE order_id = po.id) AS lines
    FROM purchase_order po JOIN supplier s ON s.id = po.supplier_id JOIN store st ON st.id = po.store_id
    LEFT JOIN app_user u ON u.id = po.created_by";

pub fn list_orders(conn: &Connection, store_id: i64, supplier_id: Option<i64>, state: &str) -> Result<Vec<Value>> {
    rows(
        conn,
        &format!(
            "{ORDER_HEAD} WHERE po.store_id = ?1 AND (?2 IS NULL OR po.supplier_id = ?2)
               AND (?3 = '' OR ?3 = 'open' AND po.state IN ('draft', 'sent', 'partial') OR po.state = ?3)
             ORDER BY po.id DESC LIMIT 500"
        ),
        params![store_id, supplier_id, state],
    )
}

pub fn get_order(conn: &Connection, store_id: i64, id: i64) -> Result<Value> {
    let mut head = one(conn, &format!("{ORDER_HEAD} WHERE po.id = ?1 AND po.store_id = ?2"), params![id, store_id])?;
    head["supplier"] = get_supplier(conn, head["supplier_id"].as_i64().unwrap_or(0))?;
    head["lines"] = json!(rows(
        conn,
        &format!(
            "SELECT ol.id, ol.product_id, p.name, p.name_ar,
                    (SELECT code FROM product_barcode b WHERE b.product_id = p.id ORDER BY qty, id LIMIT 1) AS barcode,
                    sp.ref, COALESCE(sp.pack_qty, 1) AS pack_qty, ol.qty, ol.unit_price, ol.tva_rate, {RECEIVED} AS received,
                    p.stock_qty, sp.last_price
             FROM purchase_order_line ol JOIN purchase_order po ON po.id = ol.order_id JOIN product p ON p.id = ol.product_id
             LEFT JOIN supplier_product sp ON sp.supplier_id = po.supplier_id AND sp.product_id = ol.product_id
             WHERE ol.order_id = ?1 ORDER BY ol.id"
        ),
        [id],
    )?);
    head["receipts"] = json!(rows(
        conn,
        "SELECT id, date, validated, state, total, invoice_number FROM receipt WHERE order_id = ?1 AND state <> 'cancelled' ORDER BY id",
        [id],
    )?);
    Ok(head)
}

// Numbers for the top of the Purchases page.
pub fn summary(conn: &Connection, store_id: Option<i64>) -> Result<Value> {
    let owed = supplier_payables_total(conn)?;
    let (late, suppliers_owed): (i64, i64) = conn.query_row(
        &format!(
            "SELECT COALESCE(SUM(MAX(0, b - nd)), 0), COALESCE(SUM(b > 0), 0)
             FROM (SELECT {BALANCE} AS b, {NOT_DUE} AS nd FROM supplier s)"
        ),
        [today()],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let open_orders: i64 = conn.query_row(
        "SELECT COUNT(*) FROM purchase_order WHERE state IN ('draft', 'sent', 'partial') AND (?1 IS NULL OR store_id = ?1)",
        [store_id],
        |r| r.get(0),
    )?;
    let month: i64 = conn.query_row(
        "SELECT COALESCE(SUM(total), 0) FROM receipt WHERE state = 'done' AND supplier_id IS NOT NULL
           AND validated >= date('now', 'localtime', 'start of month')",
        [],
        |r| r.get(0),
    )?;
    let paid_month: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount), 0) FROM supplier_payment WHERE cancelled = 0 AND date >= date('now', 'localtime', 'start of month')",
        [],
        |r| r.get(0),
    )?;
    Ok(json!({ "owed": owed, "late": late, "suppliers_owed": suppliers_owed, "open_orders": open_orders,
               "bought_month": month, "paid_month": paid_month }))
}

// What we owe each supplier by age of the receipts still unpaid. Payments, credit notes and returns settle the
// oldest first, so what is owed is made of the most recent receipts; the opening balance is the oldest debt.
pub fn aged_payables(conn: &Connection, as_of: &str) -> Result<Value> {
    use chrono::NaiveDate;
    let day = |s: &str| NaiveDate::parse_from_str(s.get(..10).unwrap_or(""), "%Y-%m-%d").ok();
    let Some(as_of) = day(as_of) else { return user_err("bad_date") };
    let owed: Vec<(i64, String, i64, i64, String)> = conn
        .prepare(&format!(
            "SELECT * FROM (SELECT s.id, s.name, {BALANCE} AS b, s.opening_balance, s.created FROM supplier s) WHERE b > 0 ORDER BY b DESC"
        ))?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut receipts = conn.prepare_cached(
        "SELECT validated, total FROM receipt WHERE supplier_id = ?1 AND state = 'done' AND on_account = 1 AND total > 0
         ORDER BY validated DESC, id DESC",
    )?;
    let mut out = vec![];
    let mut totals = [0i64; 4];
    for (id, name, balance, opening, created) in owed {
        let mut debts: Vec<(String, i64)> = receipts.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        if opening > 0 {
            debts.push((created, opening));
        }
        let (mut left, mut b, mut oldest) = (balance, [0i64; 4], 0i64);
        for (date, amount) in debts {
            if left <= 0 {
                break;
            }
            let take = amount.min(left);
            left -= take;
            let days = day(&date).map_or(0, |d| (as_of - d).num_days().max(0));
            oldest = oldest.max(days);
            b[match days { 0..=30 => 0, 31..=60 => 1, 61..=90 => 2, _ => 3 }] += take;
        }
        // Owed beyond every receipt (an opening balance changed later): counted as the oldest.
        b[3] += left.max(0);
        for k in 0..4 {
            totals[k] += b[k];
        }
        out.push(json!({ "id": id, "name": name, "balance": balance, "d0_30": b[0], "d31_60": b[1], "d61_90": b[2], "d90": b[3],
                         "oldest_days": oldest }));
    }
    Ok(json!({ "rows": out, "total": totals.iter().sum::<i64>(), "d0_30": totals[0], "d31_60": totals[1], "d61_90": totals[2], "d90": totals[3] }))
}

// ---------- commands ----------

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    run(conn, ctx, cmd, args).transpose()
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    use crate::api::arg;
    let view = || require_any(ctx, &["purchase.view"]);
    // The receipt screen needs the suppliers and their catalogue.
    let pick = || require_any(ctx, &["purchase.view", "stock.receive"]);
    let store = || session_store(ctx.store_id);
    let user = Some(ctx.user_id);
    let id = || arg::<i64>(args, "id");
    Ok(Some(match cmd {
        "purchase_summary" => {
            view()?;
            summary(conn, ctx.store_id)?
        }
        "supplier_list" => {
            view()?;
            let query = arg::<Option<String>>(args, "query")?.unwrap_or_default();
            json!(list_suppliers(conn, &query, arg::<Option<bool>>(args, "inactive")?.unwrap_or(false))?)
        }
        "supplier_options" => {
            pick()?;
            json!(supplier_options(conn)?)
        }
        "supplier_get" => {
            view()?;
            get_supplier(conn, id()?)?
        }
        "supplier_save" => {
            require(conn, ctx, "purchase.edit", args)?;
            let input: SupplierInput = arg(args, "supplier")?;
            // The opening balance is a debt: changing it is a payment matter.
            let old: i64 = match input.id {
                Some(sid) => conn
                    .query_row("SELECT opening_balance FROM supplier WHERE id = ?1", [sid], |r| r.get(0))
                    .optional()?
                    .unwrap_or(0),
                None => 0,
            };
            if old != input.opening_balance {
                require(conn, ctx, "purchase.pay", args)?;
            }
            let sid = save_supplier(conn, &input)?;
            let action = if input.id.is_some() { "purchase.supplier_update" } else { "purchase.supplier_create" };
            ctx.audit(conn, action, sid, json!({ "name": input.name.trim(), "opening_balance": input.opening_balance, "active": input.active }))?;
            json!(sid)
        }
        "supplier_products" => {
            pick()?;
            json!(supplier_products(conn, arg(args, "supplier_id")?)?)
        }
        "product_suppliers" => {
            pick()?;
            json!(product_suppliers(conn, arg(args, "product_id")?)?)
        }
        "supplier_product_save" => {
            require(conn, ctx, "purchase.edit", args)?;
            let input: SupplierProductInput = arg(args, "item")?;
            save_supplier_product(conn, &input)?;
            ctx.audit(conn, "purchase.catalog_save", input.supplier_id,
                      json!({ "product_id": input.product_id, "last_price": input.last_price, "pack_qty": input.pack_qty, "preferred": input.preferred }))?;
            Value::Null
        }
        "supplier_product_remove" => {
            require(conn, ctx, "purchase.edit", args)?;
            let (sid, pid): (i64, i64) = (arg(args, "supplier_id")?, arg(args, "product_id")?);
            remove_supplier_product(conn, sid, pid)?;
            ctx.audit(conn, "purchase.catalog_remove", sid, json!({ "product_id": pid }))?;
            Value::Null
        }
        "supplier_receipts" => {
            view()?;
            json!(supplier_receipts(conn, arg(args, "supplier_id")?)?)
        }
        "supplier_payments" => {
            view()?;
            json!(list_payments(conn, arg(args, "supplier_id")?)?)
        }
        "supplier_payment_add" => {
            require(conn, ctx, "purchase.pay", args)?;
            let p: PaymentInput = arg(args, "payment")?;
            if p.session_id.is_some() {
                require(conn, ctx, "cash.movement", args)?;
            }
            let pid = add_payment(conn, ctx.store_id, user, &p)?;
            ctx.audit(conn, "purchase.payment", p.supplier_id,
                      json!({ "payment_id": pid, "amount": p.amount, "method": p.method, "reference": p.reference, "session_id": p.session_id }))?;
            json!(pid)
        }
        "supplier_payment_cancel" => {
            require(conn, ctx, "purchase.pay", args)?;
            let pid = id()?;
            let c = cancel_payment(conn, user, pid)?;
            ctx.audit(conn, "purchase.payment_cancel", c.supplier_id, json!({ "payment_id": pid, "till_back": c.till_back }))?;
            json!({ "till_back": c.till_back })
        }
        "supplier_aged" => {
            view()?;
            aged_payables(conn, &today())?
        }
        "purchase_cash_sources" => {
            require_any(ctx, &["purchase.pay"])?;
            json!(cash_sources(conn, store()?)?)
        }
        "supplier_statement" => {
            view()?;
            statement(conn, arg(args, "supplier_id")?, arg(args, "from")?, arg(args, "to")?)?
        }
        "supplier_credits" => {
            view()?;
            json!(list_credits(conn, arg(args, "supplier_id")?)?)
        }
        "supplier_credit_add" => {
            require(conn, ctx, "purchase.pay", args)?;
            let c: CreditInput = arg(args, "credit")?;
            let cid = add_credit(conn, ctx.store_id, user, &c)?;
            ctx.audit(conn, "purchase.credit_add", c.supplier_id,
                      json!({ "credit_id": cid, "amount_ht": c.amount_ht, "tva_rate": c.tva_rate, "number": c.number, "reason": c.reason }))?;
            json!(cid)
        }
        "supplier_credit_cancel" => {
            require(conn, ctx, "purchase.pay", args)?;
            let cid = id()?;
            let sid = cancel_credit(conn, cid)?;
            ctx.audit(conn, "purchase.credit_cancel", sid, json!({ "credit_id": cid }))?;
            Value::Null
        }
        "purchase_register" => {
            view()?;
            register(conn, &arg::<String>(args, "from")?, &arg::<String>(args, "to")?)?
        }
        "receipt_attachments" => {
            require_any(ctx, &["stock.view", "purchase.view"])?;
            json!(receipt_attachments(conn, arg(args, "receipt_id")?)?)
        }
        "supplier_attachments" => {
            view()?;
            json!(supplier_attachments(conn, arg(args, "supplier_id")?)?)
        }
        "receipt_attachment_get" => {
            require_any(ctx, &["stock.view", "purchase.view"])?;
            get_attachment(conn, id()?)?
        }
        "receipt_attachment_add" => {
            require(conn, ctx, "stock.receive", args)?;
            let rid: i64 = arg(args, "receipt_id")?;
            let name: String = arg(args, "name")?;
            let aid = add_attachment(conn, store()?, user, rid, &name, &arg::<String>(args, "data")?)?;
            ctx.audit(conn, "purchase.attachment_add", rid, json!({ "attachment_id": aid, "name": name }))?;
            json!(aid)
        }
        "receipt_attachment_remove" => {
            require(conn, ctx, "stock.receive", args)?;
            let aid = id()?;
            let rid = remove_attachment(conn, store()?, aid)?;
            ctx.audit(conn, "purchase.attachment_remove", rid, json!({ "attachment_id": aid }))?;
            Value::Null
        }
        "po_list" => {
            view()?;
            let state = arg::<Option<String>>(args, "state")?.unwrap_or_default();
            json!(list_orders(conn, store()?, arg(args, "supplier_id")?, &state)?)
        }
        "po_get" => {
            view()?;
            get_order(conn, store()?, id()?)?
        }
        "po_save" => {
            require(conn, ctx, "purchase.edit", args)?;
            let input: OrderInput = arg(args, "order")?;
            let oid = save_order(conn, store()?, user, &input)?;
            ctx.audit(conn, "purchase.order_save", oid, json!({ "supplier_id": input.supplier_id, "lines": input.lines.len() }))?;
            json!(oid)
        }
        "po_send" => {
            require(conn, ctx, "purchase.edit", args)?;
            let oid = id()?;
            send_order(conn, store()?, oid)?;
            ctx.audit(conn, "purchase.order_send", oid, Value::Null)?;
            Value::Null
        }
        "po_cancel" => {
            require(conn, ctx, "purchase.edit", args)?;
            let oid = id()?;
            cancel_order(conn, store()?, oid)?;
            ctx.audit(conn, "purchase.order_cancel", oid, Value::Null)?;
            Value::Null
        }
        "po_receive" => {
            require(conn, ctx, "stock.receive", args)?;
            let oid = id()?;
            let rid = receive_order(conn, store()?, user, oid)?;
            ctx.audit(conn, "purchase.order_receive", oid, json!({ "receipt_id": rid }))?;
            json!(rid)
        }
        "po_suggest" => {
            view()?;
            json!(suggest_order(conn, store()?, arg(args, "supplier_id")?)?)
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{save_product, Product};
    use crate::stock::{get_receipt, qty_in_store, receipt_scan, save_receipt, supplier_return, validate_receipt, ReceiptInput, ReceiptLineInput};

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute("INSERT INTO store (name) VALUES ('A')", []).unwrap();
        conn
    }

    fn product(conn: &Connection, name: &str, barcode: &str, cost: i64) -> i64 {
        save_product(conn, &Product {
            id: None, name: name.into(), name_ar: None, barcode: Some(barcode.into()), sale_price: cost * 2,
            cost_price: cost, tva_rate: 19, stock_qty: 0.0, min_qty: 0.0,
        }, Some(1), None)
        .unwrap()
    }

    fn supplier(conn: &Connection, name: &str) -> i64 {
        save_supplier(conn, &SupplierInput { name: name.into(), active: true, ..Default::default() }).unwrap()
    }

    fn line(product_id: i64, qty: f64, unit_cost: i64) -> ReceiptLineInput {
        ReceiptLineInput { product_id, qty, unit_cost, tva_rate: Some(0), ..Default::default() }
    }

    fn receive(conn: &Connection, supplier_id: i64, lines: Vec<ReceiptLineInput>) -> i64 {
        let id = save_receipt(conn, 1, None, &ReceiptInput { supplier_id: Some(supplier_id), lines, ..Default::default() }).unwrap();
        validate_receipt(conn, 1, None, id).unwrap();
        id
    }

    fn pay(conn: &Connection, supplier_id: i64, amount: i64, method: &str, reference: Option<&str>) -> Result<i64> {
        add_payment(conn, Some(1), None, &PaymentInput {
            supplier_id, amount, method: method.into(), reference: reference.map(Into::into), ..Default::default()
        })
    }

    fn code<T: std::fmt::Debug>(r: Result<T>) -> String {
        match r {
            Err(Error::User(c)) => c,
            other => panic!("expected a user error, got {other:?}"),
        }
    }

    #[test]
    fn debts_follow_receipts_returns_and_payments() {
        let conn = mem();
        let s = supplier(&conn, "Sarl Atlas");
        let p = product(&conn, "Lait", "111", 100);
        save_supplier(&conn, &SupplierInput { id: Some(s), name: "Sarl Atlas".into(), opening_balance: 5_000, active: true, ..Default::default() }).unwrap();
        let rid = receive(&conn, s, vec![line(p, 10.0, 200)]);
        assert_eq!(supplier_balance(&conn, s).unwrap(), 7_000);

        let line_id = get_receipt(&conn, 1, rid).unwrap()["lines"][0]["id"].as_i64().unwrap();
        supplier_return(&conn, 1, None, rid, &[(line_id, 2.0)]).unwrap();
        assert_eq!(supplier_balance(&conn, s).unwrap(), 6_600, "a return reduces the debt at the receipt price");

        assert_eq!(code(pay(&conn, s, 1_000, "cheque", None)), "reference_required");
        assert_eq!(code(pay(&conn, s, 0, "cash", None)), "bad_amount");
        assert_eq!(code(pay(&conn, s, 10, "card", None)), "bad_method");
        pay(&conn, s, 1_600, "cash", None).unwrap();
        let wrong = pay(&conn, s, 3_000, "cheque", Some("CHQ 1234")).unwrap();
        assert_eq!(supplier_balance(&conn, s).unwrap(), 2_000);
        cancel_payment(&conn, None, wrong).unwrap();
        assert_eq!(code(cancel_payment(&conn, None, wrong)), "not_found");
        assert_eq!(supplier_balance(&conn, s).unwrap(), 5_000);

        // A supplier paid in advance does not lower what we owe the others.
        let other = supplier(&conn, "Eurl Bladi");
        pay(&conn, other, 900, "cash", None).unwrap();
        assert_eq!(supplier_payables_total(&conn).unwrap(), 5_000);

        let st = statement(&conn, s, None, None).unwrap();
        let kinds: Vec<&str> = st["lines"].as_array().unwrap().iter().map(|l| l["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["opening", "receipt", "return", "payment_cash"]);
        assert_eq!(st["closing"], 5_000);
        let future = statement(&conn, s, Some("2999-01-01".into()), None).unwrap();
        assert_eq!((future["opening"].as_i64(), future["lines"].as_array().unwrap().len()), (Some(5_000), 0));
    }

    #[test]
    fn receipt_fills_the_catalogue_and_updates_prices() {
        let conn = mem();
        let s = supplier(&conn, "Sarl Atlas");
        let t = supplier(&conn, "Eurl Bladi");
        let p = product(&conn, "Huile", "222", 500);
        conn.execute("INSERT INTO product_barcode (product_id, code, qty) VALUES (?1, '222-6', 6)", [p]).unwrap();

        receive(&conn, s, vec![line(p, 6.0, 520)]);
        let cat = supplier_products(&conn, s).unwrap();
        assert_eq!((cat[0]["last_price"].as_i64(), cat[0]["preferred"].as_i64(), cat[0]["last_date"].as_str()), (Some(520), Some(1), Some(today().as_str())));

        // The next receipt starts from the supplier's last price, and a carton teaches the pack size.
        let rid = save_receipt(&conn, 1, None, &ReceiptInput { supplier_id: Some(s), lines: vec![], ..Default::default() }).unwrap();
        receipt_scan(&conn, 1, rid, "222-6").unwrap();
        receipt_scan(&conn, 1, rid, "222").unwrap();
        let r = get_receipt(&conn, 1, rid).unwrap();
        assert_eq!(r["lines"].as_array().unwrap().len(), 1, "a known product adds to its line");
        assert_eq!((r["lines"][0]["qty"].as_f64(), r["lines"][0]["unit_cost"].as_i64(), r["lines"][0]["pack_qty"].as_f64()), (Some(7.0), Some(520), Some(6.0)));

        // New price and new sale price on validation; empty lines are dropped.
        let q = product(&conn, "Sucre", "333", 100);
        save_receipt(&conn, 1, None, &ReceiptInput {
            id: Some(rid), supplier_id: Some(s), invoice_number: Some("F-77".into()), invoice_date: Some("2026-12-01".into()),
            lines: vec![ReceiptLineInput { sale_price: Some(1_300), ..line(p, 7.0, 560) }, line(q, 0.0, 100)],
            ..Default::default()
        }).unwrap();
        assert_eq!(receipt_price_changes(&conn, rid).unwrap().len(), 1);
        validate_receipt(&conn, 1, None, rid).unwrap();
        let sale: i64 = conn.query_row("SELECT sale_price FROM product WHERE id = ?1", [p], |r| r.get(0)).unwrap();
        assert_eq!(sale, 1_300);
        assert_eq!(supplier_products(&conn, s).unwrap()[0]["last_price"].as_i64(), Some(560));
        assert_eq!(get_receipt(&conn, 1, rid).unwrap()["lines"].as_array().unwrap().len(), 1);

        // A second supplier of the same product is not preferred until chosen.
        receive(&conn, t, vec![line(p, 1.0, 540)]);
        let prefs: Vec<(String, i64)> = product_suppliers(&conn, p).unwrap().iter()
            .map(|v| (v["supplier_name"].as_str().unwrap().into(), v["preferred"].as_i64().unwrap())).collect();
        assert_eq!(prefs, [("Sarl Atlas".to_string(), 1), ("Eurl Bladi".to_string(), 0)]);
        save_supplier_product(&conn, &SupplierProductInput { supplier_id: t, product_id: p, r#ref: Some("HU-5".into()), last_price: Some(540), pack_qty: 6.0, preferred: true }).unwrap();
        let preferred: i64 = conn.query_row("SELECT supplier_id FROM supplier_product WHERE product_id = ?1 AND preferred = 1", [p], |r| r.get(0)).unwrap();
        assert_eq!(preferred, t);
        remove_supplier_product(&conn, t, p).unwrap();
        let preferred: i64 = conn.query_row("SELECT supplier_id FROM supplier_product WHERE product_id = ?1 AND preferred = 1", [p], |r| r.get(0)).unwrap();
        assert_eq!(preferred, s);

        // A sale price above the legal maximum is refused and nothing moves.
        conn.execute("UPDATE product_template SET max_price = 1000 WHERE id = (SELECT template_id FROM product WHERE id = ?1)", [q]).unwrap();
        let bad = save_receipt(&conn, 1, None, &ReceiptInput { supplier_id: Some(s), lines: vec![ReceiptLineInput { sale_price: Some(1_200), ..line(q, 1.0, 100) }], ..Default::default() }).unwrap();
        assert_eq!(code(validate_receipt(&conn, 1, None, bad)), "sale_above_max_price");
        assert_eq!(qty_in_store(&conn, q, 1).unwrap(), 0.0);
        // The variant's own maximum counts too, even without one on its article.
        conn.execute("UPDATE product_template SET max_price = NULL WHERE id = (SELECT template_id FROM product WHERE id = ?1)", [q]).unwrap();
        conn.execute("UPDATE product SET max_price = 1100 WHERE id = ?1", [q]).unwrap();
        assert_eq!(code(validate_receipt(&conn, 1, None, bad)), "sale_above_max_price");
        conn.execute("UPDATE product SET max_price = 1500 WHERE id = ?1", [q]).unwrap();
        validate_receipt(&conn, 1, None, bad).unwrap();
    }

    #[test]
    fn order_to_receipt_and_suggestion() {
        let conn = mem();
        let s = supplier(&conn, "Sarl Atlas");
        let p = product(&conn, "Eau", "444", 30);
        let q = product(&conn, "Jus", "555", 80);
        save_supplier_product(&conn, &SupplierProductInput { supplier_id: s, product_id: p, r#ref: None, last_price: Some(32), pack_qty: 6.0, preferred: false }).unwrap();
        crate::stock::save_reorder(&conn, 1, p, 5.0, 20.0).unwrap();
        let sug = suggest_order(&conn, 1, s).unwrap();
        assert_eq!((sug.len(), sug[0]["qty"].as_f64(), sug[0]["unit_price"].as_i64()), (1, Some(24.0), Some(32)), "20 rounded up to full packs of 6");

        let oid = save_order(&conn, 1, None, &OrderInput {
            id: None, supplier_id: s, expected_date: None, note: None,
            lines: vec![OrderLineInput { product_id: p, qty: 24.0, unit_price: 32, tva_rate: Some(0) }, OrderLineInput { product_id: q, qty: 10.0, unit_price: 80, tva_rate: Some(0) }],
        }).unwrap();
        assert_eq!(get_order(&conn, 1, oid).unwrap()["total"], 24 * 32 + 800);
        send_order(&conn, 1, oid).unwrap();
        assert_eq!(code(send_order(&conn, 1, oid)), "not_draft");

        // First delivery: part of the water, no juice.
        let rid = receive_order(&conn, 1, None, oid).unwrap();
        assert_eq!(receive_order(&conn, 1, None, oid).unwrap(), rid, "the open receipt is reused");
        let r = get_receipt(&conn, 1, rid).unwrap();
        let lines: Vec<ReceiptLineInput> = r["lines"].as_array().unwrap().iter().map(|l| ReceiptLineInput {
            product_id: l["product_id"].as_i64().unwrap(),
            qty: if l["product_id"] == p { 12.0 } else { 0.0 },
            unit_cost: l["unit_cost"].as_i64().unwrap(),
            order_line_id: l["order_line_id"].as_i64(),
            tva_rate: l["tva_rate"].as_i64(),
            ..Default::default()
        }).collect();
        save_receipt(&conn, 1, None, &ReceiptInput { id: Some(rid), supplier_id: Some(s), lines, ..Default::default() }).unwrap();
        validate_receipt(&conn, 1, None, rid).unwrap();
        assert_eq!(get_order(&conn, 1, oid).unwrap()["state"], "partial");
        assert_eq!(supplier_balance(&conn, s).unwrap(), 12 * 32);

        // Second delivery: what is left.
        let rid2 = receive_order(&conn, 1, None, oid).unwrap();
        let left: Vec<f64> = get_receipt(&conn, 1, rid2).unwrap()["lines"].as_array().unwrap().iter().map(|l| l["qty"].as_f64().unwrap()).collect();
        assert_eq!(left, [12.0, 10.0]);
        validate_receipt(&conn, 1, None, rid2).unwrap();
        assert_eq!(get_order(&conn, 1, oid).unwrap()["state"], "received");
        assert_eq!(code(receive_order(&conn, 1, None, oid)), "order_closed");
        assert_eq!(qty_in_store(&conn, p, 1).unwrap(), 24.0);
    }

    fn priced(product_id: i64, qty: f64, price: i64, discount: f64, free_qty: f64, tva: i64) -> ReceiptLineInput {
        ReceiptLineInput { product_id, qty, price: Some(price), discount, free_qty, tva_rate: Some(tva), ..Default::default() }
    }

    #[test]
    fn invoice_real_cost_vat_and_debt() {
        let conn = mem();
        let s = supplier(&conn, "Sarl Atlas");
        let a = product(&conn, "Lait", "111", 50);
        let b = product(&conn, "Huile", "222", 50);
        // A: 10 paid at 100 DA, -10 %, 2 free (UG), VAT 19 %. B: 5 at 200 DA, VAT 9 %.
        // Global discount 5 %, transport 38 DA paid apart (cost only), stamp 10 DA.
        let rid = save_receipt(&conn, 1, None, &ReceiptInput {
            supplier_id: Some(s), lines: vec![priced(a, 10.0, 10_000, 10.0, 2.0, 19), priced(b, 5.0, 20_000, 0.0, 0.0, 9)],
            discount_pct: 5.0, costs: 3_800, costs_label: Some("Transport".into()), stamp: 1_000, ..Default::default()
        }).unwrap();
        let r = get_receipt(&conn, 1, rid).unwrap();
        // Bases after the global discount: A 85 500, B 95 000; transport spread 1 800 / 2 000 by value.
        assert_eq!(r["lines"][0]["unit_cost"].as_i64(), Some((85_500 + 1_800) / 12), "real cost over paid + free units");
        assert_eq!(r["lines"][1]["unit_cost"].as_i64(), Some((95_000 + 2_000) / 5));

        assert_eq!(validate_receipt(&conn, 1, None, rid).unwrap(), 180_500 + 16_245 + 8_550 + 1_000);
        let r = get_receipt(&conn, 1, rid).unwrap();
        assert_eq!((r["total_ht"].as_i64(), r["total_tva"].as_i64(), r["stamp"].as_i64()), (Some(180_500), Some(24_795), Some(1_000)));
        let taxes: Vec<(i64, i64, i64)> = r["taxes"].as_array().unwrap().iter()
            .map(|t| (t["rate"].as_i64().unwrap(), t["base"].as_i64().unwrap(), t["tva"].as_i64().unwrap())).collect();
        assert_eq!(taxes, [(9, 95_000, 8_550), (19, 85_500, 16_245)]);
        assert_eq!(qty_in_store(&conn, a, 1).unwrap(), 12.0, "free units are received too");
        let cost: i64 = conn.query_row("SELECT cost_price FROM product WHERE id = ?1", [a], |r| r.get(0)).unwrap();
        assert_eq!(cost, 7_275);
        assert_eq!(supplier_balance(&conn, s).unwrap(), 206_295, "the debt is the TTC");
        assert_eq!(supplier_products(&conn, s).unwrap()[1]["last_price"].as_i64(), Some(7_275), "last price: the real cost");

        // A return takes the unit's share of the TTC off the debt.
        let line_b = r["lines"][1]["id"].as_i64().unwrap();
        supplier_return(&conn, 1, None, rid, &[(line_b, 1.0)]).unwrap();
        assert_eq!(supplier_balance(&conn, s).unwrap(), 206_295 - 20_710);

        // Costs on the invoice are taxed and owed; a discount in DA is taken as typed.
        let inv = invoice(
            &InvoiceHead { discount_amount: 1_000, costs: 2_000, costs_tva: 19, costs_on_invoice: true, ..Default::default() },
            &[InvoiceLine { qty: 3.0, free: 0.0, price: 3_333, discount: 0.0, tva: 19 }, InvoiceLine { qty: 1.0, free: 1.0, price: 0, discount: 0.0, tva: 9 }],
        );
        assert_eq!((inv.lines_ht, inv.discount, inv.ht), (9_999, 1_000, 10_999));
        assert_eq!(inv.taxes, [(19, 10_999, 2_090)]);
        assert_eq!(inv.ttc, 13_089);
        assert!((inv.unit_cost[0] - 10_999.0 / 3.0).abs() < 1e-6, "the line carries all the costs");
    }

    #[test]
    fn credit_note_lowers_the_debt() {
        let conn = mem();
        let s = supplier(&conn, "Sarl Atlas");
        let p = product(&conn, "Lait", "111", 100);
        receive(&conn, s, vec![line(p, 10.0, 1_000)]);
        let credit = |ht: i64, reason: &str| add_credit(&conn, Some(1), None, &CreditInput {
            supplier_id: s, reason: reason.into(), amount_ht: ht, tva_rate: 19, number: Some("AV-12".into()), date: Some("2026-12-01".into()),
            ..Default::default()
        });
        assert_eq!(code(credit(0, "rebate")), "bad_amount");
        assert_eq!(code(credit(100, "gift")), "bad_reason");
        assert_eq!(code(credit(100, "other")), "note_required");
        let cid = credit(2_000, "year_end").unwrap();
        assert_eq!(supplier_balance(&conn, s).unwrap(), 10_000 - 2_380);
        assert_eq!(supplier_payables_total(&conn).unwrap(), 7_620);
        let st = statement(&conn, s, None, None).unwrap();
        let last = st["lines"].as_array().unwrap().iter().find(|l| l["kind"] == "credit").unwrap().clone();
        assert_eq!((last["credit"].as_i64(), last["ref"].as_str()), (Some(2_380), Some("AV-12")));
        assert_eq!(st["closing"], 7_620);
        let reg = register(&conn, "2026-12-01", "2026-12-01").unwrap();
        assert_eq!((reg["totals"]["ht"].as_i64(), reg["totals"]["tva_19"].as_i64()), (Some(-2_000), Some(-380)));

        cancel_credit(&conn, cid).unwrap();
        assert_eq!(code(cancel_credit(&conn, cid)), "not_found");
        assert_eq!(supplier_payables_total(&conn).unwrap(), 10_000);
        assert_eq!(list_credits(&conn, s).unwrap()[0]["cancelled"], 1, "cancelled, not deleted");
    }

    #[test]
    fn paper_gap_needs_confirmation_and_approval() {
        use crate::auth::{login_pin, save_user, session, setup, SetupInput, UserInput};
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        crate::auth::ensure_roles(&conn).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Test".into(), store_name: "A".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        }).unwrap();
        let admin = session(&conn, out["token"].as_str().unwrap()).unwrap();
        let store = admin.store_id.unwrap();
        let person = |name: &str, role: &str, pin: &str| {
            let role_id: i64 = conn.query_row("SELECT id FROM role WHERE code = ?1", [role], |r| r.get(0)).unwrap();
            let id = save_user(&conn, &admin, &UserInput {
                id: None, name: name.into(), login: None, password: None, pin: Some(pin.into()), badge: None,
                role_id, active: true, store_ids: vec![store],
            }).unwrap();
            session(&conn, login_pin(&conn, id, pin).unwrap()["token"].as_str().unwrap()).unwrap()
        };
        let keeper = person("Nadia", "stock", "3333");
        person("Samira", "manager", "2222");
        let s = supplier(&conn, "Sarl Atlas");
        let p = product(&conn, "Lait", "111", 100);
        let draft = |paper: i64| save_receipt(&conn, store, None, &ReceiptInput {
            supplier_id: Some(s), lines: vec![priced(p, 10.0, 1_000, 0.0, 0.0, 19)], paper_total: Some(paper), ..Default::default()
        }).unwrap();
        let validate = |ctx: &crate::auth::Ctx, rid: i64, args: Value| {
            let mut args = args;
            args["id"] = json!(rid);
            crate::stock::dispatch(&conn, ctx, "receipt_validate", &args).unwrap()
        };

        // 1 DA of rounding is not a gap.
        let ok = draft(11_950);
        assert!(validate(&keeper, ok, json!({})).is_ok());

        let rid = draft(12_400);
        assert_eq!(invoice_gap(&conn, rid).unwrap(), 500);
        assert_eq!(code(validate(&keeper, rid, json!({}))), "invoice_gap");
        assert_eq!(code(validate(&keeper, rid, json!({ "accept_gap": true }))), "approval_required:purchase.invoice_gap");
        let approval = crate::auth::approve(&conn, &keeper, "purchase.invoice_gap", "2222").unwrap();
        assert_eq!(validate(&keeper, rid, json!({ "accept_gap": true, "approval": approval["approval"] })).unwrap(), 11_900);
        let approved: Option<i64> = conn
            .query_row("SELECT approved_by FROM audit_log WHERE action = 'purchase.invoice_gap' AND target = ?1", [rid.to_string()], |r| r.get(0))
            .unwrap();
        assert!(approved.is_some());
        // A role allowed to accept the gap only confirms it.
        let rid = draft(12_400);
        assert!(validate(&admin, rid, json!({ "accept_gap": true })).is_ok());
    }

    #[test]
    fn old_receipts_become_suppliers_without_debt() {
        let conn = mem();
        conn.execute_batch(
            "INSERT INTO product (name, sale_price, cost_price) VALUES ('Lait', 200, 100);
             INSERT INTO receipt (store_id, supplier, date, state, total) VALUES
                 (1, 'NCA Rouiba', '2026-11-01 09:00:00', 'done', 1000),
                 (1, ' nca rouiba ', '2026-11-20 09:00:00', 'done', 2000),
                 (1, NULL, '2026-11-21 09:00:00', 'done', 500),
                 (1, 'Ifri', '2026-11-22 09:00:00', 'draft', 0);
             INSERT INTO receipt_line (receipt_id, product_id, qty, unit_cost) VALUES (1, 1, 10, 100), (2, 1, 10, 120), (4, 1, 1, 90);",
        )
        .unwrap();
        conn.execute_batch(old_receipts!()).unwrap();
        let names: Vec<String> = conn.prepare("SELECT name FROM supplier ORDER BY id").unwrap()
            .query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        assert_eq!(names.len(), 2);
        assert!(names.iter().any(|n| n.eq_ignore_ascii_case("nca rouiba")) && names.contains(&"Ifri".to_string()));
        let nca: i64 = conn.query_row("SELECT supplier_id FROM receipt WHERE id = 2", [], |r| r.get(0)).unwrap();
        assert_eq!(conn.query_row("SELECT supplier_id FROM receipt WHERE id = 1", [], |r| r.get::<_, i64>(0)).unwrap(), nca);
        assert_eq!(supplier_balance(&conn, nca).unwrap(), 0, "old receipts were paid outside the software");
        assert_eq!(supplier_products(&conn, nca).unwrap()[0]["last_price"].as_i64(), Some(120));
        assert_eq!(supplier_payables_total(&conn).unwrap(), 0);
    }

    // A till of store 1 opened with `float` in the drawer; returns the session.
    fn open_till(conn: &Connection, float: i64) -> i64 {
        conn.execute("INSERT OR IGNORE INTO role (code, name) VALUES ('cashier', 'Caissier')", []).unwrap();
        conn.execute("INSERT INTO app_user (name, role_id, created) SELECT 'Karim', MIN(id), '2026-01-01' FROM role", []).unwrap();
        let user = conn.last_insert_rowid();
        conn.execute("INSERT INTO register (store_id, name) VALUES (1, 'Caisse 1')", []).unwrap();
        conn.execute(
            "INSERT INTO cash_session (register_id, store_id, user_id, opened, opening_float)
             VALUES (?1, 1, ?2, '2026-01-01 08:00:00', ?3)",
            params![conn.last_insert_rowid(), user, float],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn drawer(conn: &Connection) -> i64 {
        cash_sources(conn, 1).unwrap()[0]["cash"].as_i64().unwrap()
    }

    #[test]
    fn cash_paid_from_a_till_leaves_its_drawer() {
        let conn = mem();
        let s = supplier(&conn, "Sarl Atlas");
        let session = open_till(&conn, 50_000);
        let till = |amount: i64, method: &str, date: Option<&str>| {
            add_payment(&conn, Some(1), None, &PaymentInput {
                supplier_id: s, amount, method: method.into(), reference: Some("CHQ 1".into()), session_id: Some(session),
                date: date.map(Into::into), ..Default::default()
            })
        };
        assert_eq!(code(till(60_000, "cash", None)), "not_enough_cash");
        assert_eq!(code(till(1_000, "cheque", None)), "bad_method");
        assert_eq!(code(till(1_000, "cash", Some("2020-01-01"))), "till_today");
        let paid = till(20_000, "cash", None).unwrap();
        assert_eq!(drawer(&conn), 30_000);
        assert_eq!(supplier_balance(&conn, s).unwrap(), -20_000);
        assert_eq!(list_payments(&conn, Some(s)).unwrap()[0]["till"], "Caisse 1");
        // From the safe: the drawer does not move.
        let safe = pay(&conn, s, 5_000, "cash", None).unwrap();
        assert_eq!(drawer(&conn), 30_000);
        assert!(list_payments(&conn, Some(s)).unwrap()[0]["till"].is_null());
        assert_eq!(cancel_payment(&conn, None, safe).unwrap().till_back, None);

        // Cancelled while the till is open: the cash goes back in.
        assert_eq!(cancel_payment(&conn, None, paid).unwrap().till_back, Some(true));
        assert_eq!(drawer(&conn), 50_000);
        // Once the session is closed, the cash must be put back by hand.
        let paid = till(10_000, "cash", None).unwrap();
        conn.execute("UPDATE cash_session SET state = 'closed' WHERE id = ?1", [session]).unwrap();
        assert_eq!(cancel_payment(&conn, None, paid).unwrap().till_back, Some(false));
        assert_eq!(code(till(1_000, "cash", None)), "till_closed");
        assert!(cash_sources(&conn, 1).unwrap().is_empty());
    }

    #[test]
    fn aged_payables_split_the_debt_by_age() {
        let conn = mem();
        let s = supplier(&conn, "Sarl Atlas");
        let p = product(&conn, "Lait", "111", 100);
        save_supplier(&conn, &SupplierInput { id: Some(s), name: "Sarl Atlas".into(), opening_balance: 3_000, active: true, ..Default::default() }).unwrap();
        conn.execute("UPDATE supplier SET created = '2026-01-01 08:00:00' WHERE id = ?1", [s]).unwrap();
        for (day, cost) in [("2026-10-01", 100), ("2026-11-20", 200), ("2026-12-10", 400)] {
            let rid = receive(&conn, s, vec![line(p, 10.0, cost)]);
            conn.execute("UPDATE receipt SET validated = ?1 WHERE id = ?2", params![format!("{day} 10:00:00"), rid]).unwrap();
        }
        // Owed: 3 000 + 1 000 + 2 000 + 4 000; a payment of 3 500 settles the opening balance and part of October.
        pay(&conn, s, 3_500, "cash", None).unwrap();
        let a = aged_payables(&conn, "2026-12-14").unwrap();
        let r = &a["rows"][0];
        assert_eq!(r["balance"], 6_500);
        assert_eq!((r["d0_30"].as_i64(), r["d31_60"].as_i64(), r["d61_90"].as_i64(), r["d90"].as_i64()), (Some(6_000), Some(0), Some(500), Some(0)));
        assert_eq!(r["oldest_days"], 74);
        assert_eq!(a["total"], 6_500);
        // Paid in advance: nothing to age.
        pay(&conn, s, 10_000, "transfer", Some("VIR 1")).unwrap();
        assert!(aged_payables(&conn, "2026-12-14").unwrap()["rows"].as_array().unwrap().is_empty());
    }

    // A line added from the search: its VAT is the article's (19 %), on the order and on the receipt made from it.
    #[test]
    fn order_line_takes_the_article_vat() {
        let conn = mem();
        let s = supplier(&conn, "Sarl Atlas");
        let p = product(&conn, "Sac", "777", 3800);
        let found = crate::stock::stock_levels(&conn, 1, "Sac", "", "2026-12-18").unwrap();
        assert_eq!(found[0]["tva_rate"].as_i64(), Some(19), "the search gives the article's VAT to the new line");
        let oid = save_order(&conn, 1, None, &OrderInput {
            id: None, supplier_id: s, expected_date: None, note: None,
            lines: vec![OrderLineInput { product_id: p, qty: 2.0, unit_price: 3800, tva_rate: None }],
        }).unwrap();
        let o = get_order(&conn, 1, oid).unwrap();
        assert_eq!(o["lines"][0]["tva_rate"].as_i64(), Some(19));
        assert_eq!(o["total_tva"].as_i64(), Some(2 * 722));
        send_order(&conn, 1, oid).unwrap();
        let rid = receive_order(&conn, 1, None, oid).unwrap();
        assert_eq!(get_receipt(&conn, 1, rid).unwrap()["lines"][0]["tva_rate"].as_i64(), Some(19));
    }
}
