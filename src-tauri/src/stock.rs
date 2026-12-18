// Phase 4: stock. Every change of stock is a move; the stock_move_apply trigger keeps stock_quant
// and product.stock_qty in step, so nothing else ever writes them.
use crate::auth::{require, require_any, Ctx};
use crate::db::{now, user_err, Error, Result};
use rusqlite::{params, types::ValueRef, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

pub struct Move<'a> {
    pub product_id: i64,
    pub location_id: i64,
    pub qty: f64,
    pub lot_id: i64,
    pub unit_cost: Option<i64>,
    pub reason: &'a str,
    pub reference: Option<String>,
    pub sale_id: Option<i64>,
    pub user_id: Option<i64>,
    // Set by the code that changed the serials of the move; a serial article never moves without.
    pub serials: bool,
}

impl<'a> Move<'a> {
    pub fn new(product_id: i64, location_id: i64, qty: f64, reason: &'a str) -> Self {
        Move { product_id, location_id, qty, lot_id: 0, unit_cost: None, reason, reference: None, sale_id: None, user_id: None, serials: false }
    }
}

pub fn add_move(conn: &Connection, m: &Move) -> Result<i64> {
    if m.qty == 0.0 || !m.qty.is_finite() {
        return user_err("bad_qty");
    }
    crate::catalog::check_stocked(conn, m.product_id)?;
    if !m.serials && crate::serial::tracks(conn, m.product_id)? {
        let name: String = conn.query_row("SELECT name FROM product WHERE id = ?1", [m.product_id], |r| r.get(0))?;
        return user_err(format!("serials_required:{name}"));
    }
    conn.execute(
        "INSERT INTO stock_move (date, product_id, location_id, lot_id, qty, unit_cost, reason, ref, sale_id, user_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![now(), m.product_id, m.location_id, m.lot_id, m.qty, m.unit_cost, m.reason, m.reference, m.sale_id, m.user_id],
    )?;
    Ok(conn.last_insert_rowid())
}

// The internal location of a store, created the first time it is needed.
pub fn store_location(conn: &Connection, store_id: i64) -> Result<i64> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT id FROM location WHERE store_id = ?1 AND kind = 'internal' AND active = 1 ORDER BY id LIMIT 1",
            [store_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = found {
        return Ok(id);
    }
    let name: Option<String> = conn.query_row("SELECT name FROM store WHERE id = ?1", [store_id], |r| r.get(0)).optional()?;
    let Some(name) = name else { return user_err("unknown_store") };
    conn.execute("INSERT INTO location (store_id, name, kind) VALUES (?1, ?2, 'internal')", params![store_id, name])?;
    Ok(conn.last_insert_rowid())
}

pub fn transit_location(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT id FROM location WHERE kind = 'transit' ORDER BY id LIMIT 1", [], |r| r.get(0))?)
}

// The store a session works in; commands that need one fail when the user has none.
pub fn session_store(store_id: Option<i64>) -> Result<i64> {
    store_id.map_or_else(|| user_err("no_store"), Ok)
}

pub fn qty_in_store(conn: &Connection, product_id: i64, store_id: i64) -> Result<f64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q JOIN location l ON l.id = q.location_id
         WHERE q.product_id = ?1 AND l.store_id = ?2 AND l.kind = 'internal'",
        params![product_id, store_id],
        |r| r.get(0),
    )?)
}

// ---------- helpers ----------

pub const ADJUST_REASONS: [&str; 7] = ["breakage", "expired", "waste", "theft", "internal_use", "tester", "correction"];
// Moves that are a loss of goods (the "Pertes" report); an inventory gap counts with its sign (a gain lowers the loss).
pub const LOSS_REASONS: [&str; 7] = ["expired", "breakage", "waste", "theft", "internal_use", "tester", "inventory"];

pub(crate) fn today() -> String {
    crate::db::local_now().format("%Y-%m-%d").to_string()
}

fn cell(v: ValueRef) -> Value {
    match v {
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
        _ => Value::Null,
    }
}

// Rows as JSON objects keyed by column name.
pub(crate) fn rows(conn: &Connection, sql: &str, p: impl rusqlite::Params) -> Result<Vec<Value>> {
    let mut stmt = conn.prepare_cached(sql)?;
    let names: Vec<String> = stmt.column_names().map(String::from).collect();
    let out = stmt.query_map(p, |r| {
        let mut obj = serde_json::Map::new();
        for (i, n) in names.iter().enumerate() {
            obj.insert(n.clone(), cell(r.get_ref(i)?));
        }
        Ok(Value::Object(obj))
    })?;
    Ok(out.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn one(conn: &Connection, sql: &str, p: impl rusqlite::Params) -> Result<Value> {
    rows(conn, sql, p)?.into_iter().next().ok_or_else(|| Error::User("not_found".into()))
}

// (cost_price, track_lots)
fn product_info(conn: &Connection, product_id: i64) -> Result<(i64, bool)> {
    conn.query_row(
        "SELECT p.cost_price, COALESCE(t.track_lots, 0) FROM product p
         LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1",
        [product_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()?
    .ok_or_else(|| Error::User("unknown_product".into()))
}

pub(crate) fn clean(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(String::from)
}

fn check_qty(qty: f64) -> Result<()> {
    if qty > 0.0 && qty.is_finite() { Ok(()) } else { user_err("bad_qty") }
}

pub(crate) fn check_date(d: &Option<String>) -> Result<()> {
    match d {
        Some(d) if chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_err() => user_err("bad_date"),
        _ => Ok(()),
    }
}

// The lots of a product in a store, the one that expires first first (lots without a date last).
// Returns (lot_id, qty) pairs whose qty adds up to `qty`; what the lots cannot cover is on lot 0 (no lot).
pub fn fefo_lots(conn: &Connection, product_id: i64, store_id: i64, qty: f64) -> Result<Vec<(i64, f64)>> {
    let mut stmt = conn.prepare_cached(
        "SELECT q.lot_id, SUM(q.qty) FROM stock_quant q
         JOIN location l ON l.id = q.location_id JOIN lot ON lot.id = q.lot_id
         WHERE q.product_id = ?1 AND l.store_id = ?2 AND l.kind = 'internal' AND q.lot_id <> 0
         GROUP BY q.lot_id HAVING SUM(q.qty) > 0
         ORDER BY lot.expiry IS NULL, lot.expiry, lot.id",
    )?;
    let lots: Vec<(i64, f64)> = stmt.query_map(params![product_id, store_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut left = qty;
    let mut out = vec![];
    for (lot_id, available) in lots {
        if left <= 1e-9 {
            break;
        }
        let take = available.min(left);
        out.push((lot_id, take));
        left -= take;
    }
    if left > 1e-9 {
        out.push((0, left));
    }
    Ok(out)
}

// One move per lot; an outgoing move of a tracked product without a lot follows FEFO.
#[allow(clippy::too_many_arguments)]
fn move_out_or_in(
    conn: &Connection, store_id: i64, location_id: i64, product_id: i64, qty: f64, lot_id: Option<i64>,
    reason: &str, reference: Option<String>, user_id: Option<i64>,
) -> Result<()> {
    move_lots(conn, store_id, location_id, product_id, qty, lot_id, reason, reference, user_id, false)
}

// serials: the caller moved the serials of a serial article (transfers).
#[allow(clippy::too_many_arguments)]
fn move_lots(
    conn: &Connection, store_id: i64, location_id: i64, product_id: i64, qty: f64, lot_id: Option<i64>,
    reason: &str, reference: Option<String>, user_id: Option<i64>, serials: bool,
) -> Result<()> {
    let (cost, tracked) = product_info(conn, product_id)?;
    let parts = match lot_id {
        Some(l) => vec![(l, qty)],
        None if tracked && qty < 0.0 => fefo_lots(conn, product_id, store_id, -qty)?.into_iter().map(|(l, q)| (l, -q)).collect(),
        None => vec![(0, qty)],
    };
    for (lot, q) in parts {
        let mut m = Move::new(product_id, location_id, q, reason);
        m.lot_id = lot;
        m.unit_cost = Some(cost);
        m.reference = reference.clone();
        m.user_id = user_id;
        m.serials = serials;
        add_move(conn, &m)?;
    }
    Ok(())
}

// ---------- stock levels ----------

pub fn stock_levels(conn: &Connection, store_id: i64, query: &str, filter: &str, day: &str) -> Result<Vec<Value>> {
    stock_levels_in(conn, store_id, query, filter, day, None)
}

// season_id: Some(0) the articles without a season (collection), Some(id) one season, None all.
pub fn stock_levels_in(conn: &Connection, store_id: i64, query: &str, filter: &str, day: &str, season_id: Option<i64>) -> Result<Vec<Value>> {
    let q = query.trim();
    let all = rows(
        conn,
        "SELECT p.id AS product_id, p.template_id, p.name, p.name_ar,
                (SELECT code FROM product_barcode b WHERE b.product_id = p.id ORDER BY qty, id LIMIT 1) AS barcode,
                COALESCE(s.qty, 0) AS qty, p.cost_price,
                CAST(ROUND(MAX(COALESCE(s.qty, 0), 0) * p.cost_price) AS INTEGER) AS value,
                COALESCE(r.min_qty, 0) AS min_qty, COALESCE(r.max_qty, 0) AS max_qty,
                COALESCE(t.track_lots, 0) AS track_lots, COALESCE(t.track_serials, 0) AS track_serials,
                COALESCE(t.uom, 'unit') AS uom, p.sale_price, p.tva_rate,
                EXISTS (SELECT 1 FROM stock_quant q2 JOIN location l2 ON l2.id = q2.location_id JOIN lot ON lot.id = q2.lot_id
                        WHERE q2.product_id = p.id AND l2.store_id = ?1 AND l2.kind = 'internal' AND q2.qty > 0
                          AND lot.expiry IS NOT NULL AND lot.expiry <= date(?4, '+7 days')) AS expiring
         FROM product p
         LEFT JOIN product_template t ON t.id = p.template_id
         LEFT JOIN (SELECT q.product_id, SUM(q.qty) AS qty FROM stock_quant q JOIN location l ON l.id = q.location_id
                    WHERE l.store_id = ?1 AND l.kind = 'internal' GROUP BY q.product_id) s ON s.product_id = p.id
         LEFT JOIN reorder_rule r ON r.product_id = p.id AND r.store_id = ?1
         WHERE p.active = 1 AND COALESCE(t.service, 0) = 0 AND (?2 = '' OR p.name LIKE ?3 OR p.name_ar LIKE ?3
               OR p.id IN (SELECT product_id FROM product_barcode WHERE code = ?2))
           AND (?5 IS NULL OR (?5 = 0 AND t.season_id IS NULL) OR t.season_id = ?5)
         ORDER BY p.name LIMIT 1000",
        params![store_id, q, format!("%{q}%"), day, season_id],
    )?;
    let keep = |v: &Value| {
        let qty = v["qty"].as_f64().unwrap_or(0.0);
        let min = v["min_qty"].as_f64().unwrap_or(0.0);
        match filter {
            "negative" => qty < 0.0,
            "below_min" => min > 0.0 && qty <= min,
            "expiring" => v["expiring"].as_i64() == Some(1),
            _ => true,
        }
    };
    // Units held by open customer reservations of the store: available = stock - reserved.
    let held = crate::reservation::reserved_by_product(conn, store_id)?;
    Ok(all
        .into_iter()
        .filter(keep)
        .map(|mut v| {
            let pid = v["product_id"].as_i64().unwrap_or(0);
            v["reserved"] = json!(held.get(&pid).copied().unwrap_or(0.0));
            v
        })
        .collect())
}

// A blind count in progress hides the quantity of its articles from the people who may not validate it.
pub fn blind_products(conn: &Connection, ctx: &Ctx, store_id: i64) -> Result<std::collections::HashSet<i64>> {
    blind_ids(conn, ctx, store_id, "il.product_id")
}

// The same, by article template (the catalogue lists templates).
pub fn blind_templates(conn: &Connection, ctx: &Ctx, store_id: i64) -> Result<std::collections::HashSet<i64>> {
    blind_ids(conn, ctx, store_id, "p.template_id")
}

fn blind_ids(conn: &Connection, ctx: &Ctx, store_id: i64, col: &str) -> Result<std::collections::HashSet<i64>> {
    if ctx.can("stock.inventory_validate") {
        return Ok(Default::default());
    }
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT DISTINCT {col} FROM inventory_line il JOIN inventory i ON i.id = il.inventory_id JOIN product p ON p.id = il.product_id
         WHERE i.state = 'draft' AND i.blind = 1 AND i.store_id = ?1"
    ))?;
    let ids = stmt.query_map([store_id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

// Blanks the given fields of the rows whose article is under a blind count (and marks them "blind").
pub fn hide_blind(list: &mut [Value], hidden: &std::collections::HashSet<i64>, id_key: &str, fields: &[&str]) {
    for v in list.iter_mut().filter(|v| v[id_key].as_i64().is_some_and(|id| hidden.contains(&id))) {
        for f in fields {
            v[*f] = Value::Null;
        }
        v["blind"] = json!(true);
    }
}

pub fn negative_stock(conn: &Connection, store_id: i64) -> Result<Vec<Value>> {
    stock_levels(conn, store_id, "", "negative", &today())
}

// ---------- receipts ----------

// qty 0 is allowed on a draft (lines loaded from the supplier's catalogue); lines with nothing received are
// dropped on validation. sale_price: the new sale price to apply on validation, when the user changed it.
// qty: units paid; free_qty: free units (UG); price: unit price HT as printed (None: unit_cost);
// discount: line discount in %; tva_rate None: the product's VAT. packs × pack_size, when typed in packs, gives qty.
#[derive(Deserialize, Default)]
pub struct ReceiptLineInput {
    pub product_id: i64,
    pub qty: f64,
    #[serde(default)]
    pub unit_cost: i64,
    pub lot_code: Option<String>,
    pub expiry: Option<String>,
    #[serde(default)]
    pub order_line_id: Option<i64>,
    #[serde(default)]
    pub sale_price: Option<i64>,
    #[serde(default)]
    pub price: Option<i64>,
    #[serde(default)]
    pub discount: f64,
    #[serde(default)]
    pub free_qty: f64,
    #[serde(default)]
    pub tva_rate: Option<i64>,
    #[serde(default)]
    pub packs: Option<f64>,
    #[serde(default)]
    pub pack_size: Option<f64>,
}

// supplier is the free text of old receipts; supplier_id is used from now on (its name is copied into supplier).
#[derive(Deserialize, Default)]
pub struct ReceiptInput {
    pub id: Option<i64>,
    #[serde(default)]
    pub supplier_id: Option<i64>,
    pub supplier: Option<String>,
    pub reference: Option<String>,
    #[serde(default)]
    pub invoice_number: Option<String>,
    #[serde(default)]
    pub invoice_date: Option<String>,
    pub lines: Vec<ReceiptLineInput>,
    // The footer of the invoice: global discount (% or amount), other costs, stamp duty, total printed on the paper.
    #[serde(default)]
    pub discount_pct: f64,
    #[serde(default)]
    pub discount_amount: i64,
    #[serde(default)]
    pub costs: i64,
    #[serde(default)]
    pub costs_label: Option<String>,
    #[serde(default)]
    pub costs_tva: i64,
    #[serde(default)]
    pub costs_on_invoice: bool,
    #[serde(default)]
    pub stamp: i64,
    #[serde(default)]
    pub paper_total: Option<i64>,
}

fn check_footer(i: &ReceiptInput) -> Result<()> {
    let pct_ok = (0.0..=100.0).contains(&i.discount_pct);
    if !pct_ok || i.discount_amount < 0 || (i.discount_pct > 0.0 && i.discount_amount > 0) {
        return user_err("bad_discount");
    }
    if i.costs < 0 || i.stamp < 0 || i.paper_total.is_some_and(|p| p < 0) {
        return user_err("bad_amount");
    }
    if !crate::purchase::TVA_RATES.contains(&i.costs_tva) {
        return user_err("bad_tva");
    }
    Ok(())
}

pub(crate) fn draft_receipt(conn: &Connection, store_id: i64, id: i64) -> Result<()> {
    let state: Option<String> = conn
        .query_row("SELECT state FROM receipt WHERE id = ?1 AND store_id = ?2", params![id, store_id], |r| r.get(0))
        .optional()?;
    match state.as_deref() {
        None => user_err("not_found"),
        Some("draft") => Ok(()),
        _ => user_err("not_draft"),
    }
}

pub fn save_receipt(conn: &Connection, store_id: i64, user_id: Option<i64>, input: &ReceiptInput) -> Result<i64> {
    check_date(&clean(&input.invoice_date))?;
    check_footer(input)?;
    let tx = conn.unchecked_transaction()?;
    let supplier = match input.supplier_id {
        Some(sid) => Some(
            tx.query_row("SELECT name FROM supplier WHERE id = ?1", [sid], |r| r.get::<_, String>(0))
                .optional()?
                .ok_or_else(|| Error::User("unknown_supplier".into()))?,
        ),
        None => clean(&input.supplier),
    };
    let (reference, invoice_number, invoice_date) = (clean(&input.reference), clean(&input.invoice_number), clean(&input.invoice_date));
    let id = match input.id {
        Some(id) => {
            draft_receipt(&tx, store_id, id)?;
            tx.execute(
                "UPDATE receipt SET supplier_id = ?1, supplier = ?2, reference = ?3, invoice_number = ?4, invoice_date = ?5
                 WHERE id = ?6",
                params![input.supplier_id, supplier, reference, invoice_number, invoice_date, id],
            )?;
            tx.execute("DELETE FROM receipt_line WHERE receipt_id = ?1", [id])?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO receipt (supplier_id, supplier, reference, invoice_number, invoice_date, store_id, date, user_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![input.supplier_id, supplier, reference, invoice_number, invoice_date, store_id, now(), user_id],
            )?;
            tx.last_insert_rowid()
        }
    };
    tx.execute(
        "UPDATE receipt SET discount_pct = ?1, discount_amount = ?2, costs = ?3, costs_label = ?4, costs_tva = ?5,
                            costs_on_invoice = ?6, stamp = ?7, paper_total = ?8 WHERE id = ?9",
        params![input.discount_pct, input.discount_amount, input.costs, clean(&input.costs_label), input.costs_tva,
                input.costs_on_invoice, input.stamp, input.paper_total, id],
    )?;
    for l in &input.lines {
        let pack = l.packs.zip(l.pack_size).filter(|(n, size)| n.is_finite() && *n >= 0.0 && size.is_finite() && *size > 0.0);
        let qty = pack.map_or(l.qty, |(n, size)| n * size);
        if qty < 0.0 || !qty.is_finite() || l.free_qty < 0.0 || !l.free_qty.is_finite() {
            return user_err("bad_qty");
        }
        let price = l.price.unwrap_or(l.unit_cost);
        if price < 0 || l.sale_price.is_some_and(|p| p < 0) {
            return user_err("bad_cost");
        }
        if !(0.0..=100.0).contains(&l.discount) {
            return user_err("bad_discount");
        }
        if l.tva_rate.is_some_and(|r| !crate::purchase::TVA_RATES.contains(&r)) {
            return user_err("bad_tva");
        }
        let (_, tracked) = product_info(&tx, l.product_id)?;
        crate::catalog::check_stocked(&tx, l.product_id)?;
        // A lot on an untracked product would never match its moves (lot 0).
        let (lot, expiry) = if tracked { (clean(&l.lot_code), clean(&l.expiry)) } else { (None, None) };
        check_date(&expiry)?;
        tx.execute(
            "INSERT INTO receipt_line (receipt_id, product_id, qty, unit_cost, lot_code, expiry, order_line_id, sale_price,
                                       price, discount, free_qty, tva_rate, packs, pack_size)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?4, ?9, ?10, COALESCE(?11, p.tva_rate), ?12, ?13 FROM product p WHERE p.id = ?2",
            params![id, l.product_id, qty, price, lot, expiry, l.order_line_id, l.sale_price, l.discount, l.free_qty, l.tva_rate,
                    pack.map(|p| p.0), pack.map(|p| p.1)],
        )?;
    }
    crate::purchase::recompute(&tx, id)?;
    tx.commit()?;
    Ok(id)
}

// A carton barcode adds the carton's quantity to the product's last line.
pub fn receipt_scan(conn: &Connection, store_id: i64, id: i64, code: &str) -> Result<crate::catalog::Scan> {
    draft_receipt(conn, store_id, id)?;
    let Some(scan) = crate::catalog::scan(conn, code)? else { return user_err("unknown_code") };
    let tx = conn.unchecked_transaction()?;
    add_to_receipt(&tx, id, scan.product_id, scan.qty)?;
    crate::purchase::learn_pack(&tx, id, scan.product_id, scan.qty)?;
    tx.commit()?;
    Ok(scan)
}

// A product picked in the search: one unit, or one more on its line.
pub fn receipt_add(conn: &Connection, store_id: i64, id: i64, product_id: i64) -> Result<()> {
    draft_receipt(conn, store_id, id)?;
    product_info(conn, product_id)?;
    let tx = conn.unchecked_transaction()?;
    add_to_receipt(&tx, id, product_id, 1.0)?;
    tx.commit()?;
    Ok(())
}

// A line typed in packs stays in packs when a whole pack of its size is scanned; otherwise it turns to units.
// A new line starts from the price the supplier printed last time, with the product's VAT.
fn add_to_receipt(conn: &Connection, id: i64, product_id: i64, qty: f64) -> Result<()> {
    crate::catalog::check_stocked(conn, product_id)?;
    let updated = conn.execute(
        "UPDATE receipt_line SET qty = qty + ?1,
             packs = CASE WHEN packs IS NOT NULL AND abs(pack_size - ?1) < 1e-9 THEN packs + 1 ELSE NULL END
         WHERE id = (SELECT MAX(id) FROM receipt_line WHERE receipt_id = ?2 AND product_id = ?3)",
        params![qty, id, product_id],
    )?;
    if updated == 0 {
        let (cost, _) = product_info(conn, product_id)?;
        let price = crate::purchase::receipt_last_price(conn, id, product_id)?.unwrap_or(cost);
        let pack = (qty > 1.0).then_some((1.0, qty));
        conn.execute(
            "INSERT INTO receipt_line (receipt_id, product_id, qty, unit_cost, price, tva_rate, packs, pack_size)
             SELECT ?1, ?2, ?3, ?4, ?4, tva_rate, ?5, ?6 FROM product WHERE id = ?2",
            params![id, product_id, qty, price, pack.map(|p| p.0), pack.map(|p| p.1)],
        )?;
    }
    crate::purchase::recompute(conn, id)?;
    Ok(())
}

fn lot_for(conn: &Connection, product_id: i64, code: &str, expiry: &Option<String>) -> Result<i64> {
    Ok(conn.query_row(
        "INSERT INTO lot (product_id, code, expiry) VALUES (?1, ?2, ?3)
         ON CONFLICT (product_id, code) DO UPDATE SET expiry = COALESCE(excluded.expiry, lot.expiry)
         RETURNING id",
        params![product_id, code, expiry],
        |r| r.get(0),
    )?)
}

// Moves in, and the weighted average cost: (max(stock, 0) × old cost + qty × unit cost) / (max(stock, 0) + qty).
pub fn validate_receipt(conn: &Connection, store_id: i64, user_id: Option<i64>, id: i64) -> Result<i64> {
    draft_receipt(conn, store_id, id)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM receipt_line WHERE receipt_id = ?1 AND qty + free_qty <= 0", [id])?;
    let total = validate_lines(&tx, store_id, user_id, id)?;
    tx.commit()?;
    Ok(total)
}

// Free units (UG) come in with the others, at the line's real unit cost.
fn validate_lines(conn: &Connection, store_id: i64, user_id: Option<i64>, id: i64) -> Result<i64> {
    let invoice = crate::purchase::recompute(conn, id)?;
    let lines: Vec<(i64, f64, i64, Option<String>, Option<String>)> = conn
        .prepare("SELECT product_id, qty + free_qty, unit_cost, lot_code, expiry FROM receipt_line WHERE receipt_id = ?1 ORDER BY id")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if lines.is_empty() {
        return user_err("empty");
    }
    crate::serial::check_receipt(conn, id)?;
    let location = store_location(conn, store_id)?;
    for (product_id, qty, unit_cost, lot_code, expiry) in lines {
        let (_, tracked) = product_info(conn, product_id)?;
        let lot_id = match (tracked, lot_code) {
            (false, _) => 0,
            (true, Some(code)) => lot_for(conn, product_id, &code, &expiry)?,
            (true, None) => return user_err("lot_required"),
        };
        let (stock, old_cost): (f64, i64) =
            conn.query_row("SELECT stock_qty, cost_price FROM product WHERE id = ?1", [product_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let base = stock.max(0.0);
        let new_cost = ((base * old_cost as f64 + qty * unit_cost as f64) / (base + qty)).round() as i64;
        conn.execute("UPDATE product SET cost_price = ?1 WHERE id = ?2", params![new_cost, product_id])?;
        let mut m = Move::new(product_id, location, qty, "receipt");
        m.lot_id = lot_id;
        m.unit_cost = Some(unit_cost);
        m.reference = Some(format!("receipt:{id}"));
        m.user_id = user_id;
        m.serials = true;
        add_move(conn, &m)?;
    }
    crate::serial::receive(conn, store_id, id, user_id)?;
    conn.execute("UPDATE receipt SET state = 'done', validated = ?1 WHERE id = ?2", params![now(), id])?;
    crate::purchase::store_totals(conn, id, &invoice)?;
    crate::purchase::receipt_validated(conn, id)?;
    Ok(invoice.ttc)
}

pub fn cancel_receipt(conn: &Connection, store_id: i64, id: i64) -> Result<()> {
    draft_receipt(conn, store_id, id)?;
    crate::serial::cancel_receipt(conn, id)?;
    conn.execute("UPDATE receipt SET state = 'cancelled' WHERE id = ?1", [id])?;
    Ok(())
}

const RETURNED: &str = "-(SELECT COALESCE(SUM(m.qty), 0) FROM stock_move m LEFT JOIN lot ON lot.id = m.lot_id
      WHERE m.ref = 'receipt:' || rl.receipt_id AND m.reason = 'supplier_return' AND m.product_id = rl.product_id
        AND COALESCE(lot.code, '') = COALESCE(rl.lot_code, ''))";

pub fn get_receipt(conn: &Connection, store_id: i64, id: i64) -> Result<Value> {
    let mut head = one(
        conn,
        "SELECT r.*, u.name AS user_name, po.state AS order_state FROM receipt r
         LEFT JOIN app_user u ON u.id = r.user_id LEFT JOIN purchase_order po ON po.id = r.order_id
         WHERE r.id = ?1 AND r.store_id = ?2",
        params![id, store_id],
    )?;
    // last_price: the supplier's price before this receipt (the catalogue is updated on validation).
    head["lines"] = json!(rows(
        conn,
        &format!(
            "SELECT rl.id, rl.product_id, p.name, p.name_ar, rl.qty, rl.unit_cost, rl.lot_code, rl.expiry,
                    rl.price, rl.discount, rl.free_qty, rl.tva_rate, rl.packs, rl.pack_size, rl.debt_unit, p.tva_rate AS product_tva,
                    (SELECT code FROM product_barcode b WHERE b.product_id = p.id ORDER BY qty, id LIMIT 1) AS barcode,
                    rl.order_line_id, rl.sale_price AS new_sale_price, p.sale_price, p.cost_price,
                    {max} AS max_price,
                    COALESCE(t.track_lots, 0) AS track_lots, COALESCE(t.track_serials, 0) AS track_serials, {RETURNED} AS returned,
                    sp.last_price, sp.pack_qty, sp.ref AS supplier_ref
             FROM receipt_line rl JOIN receipt r ON r.id = rl.receipt_id JOIN product p ON p.id = rl.product_id
             LEFT JOIN product_template t ON t.id = p.template_id
             LEFT JOIN supplier_product sp ON sp.supplier_id = r.supplier_id AND sp.product_id = rl.product_id
             WHERE rl.receipt_id = ?1 ORDER BY rl.id",
            max = crate::catalog::MAX_PRICE_SQL
        ),
        [id],
    )?);
    head["taxes"] = json!(rows(conn, "SELECT rate, base, tva FROM receipt_tax WHERE receipt_id = ?1 ORDER BY rate", [id])?);
    head["serials"] = json!(crate::serial::receipt_serials(conn, id)?);
    head["attachments"] = json!(crate::purchase::receipt_attachments(conn, id)?);
    Ok(head)
}

pub fn list_receipts(conn: &Connection, store_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT r.id, r.date, r.supplier_id, COALESCE(s.name, r.supplier) AS supplier, r.reference, r.invoice_number,
                r.order_id, r.state, r.total, r.total_ht, r.with_tva, r.invoice_date, u.name AS user_name,
                (SELECT COUNT(*) FROM receipt_line WHERE receipt_id = r.id) AS lines,
                (SELECT COUNT(*) FROM receipt_attachment WHERE receipt_id = r.id) AS attachments
         FROM receipt r LEFT JOIN app_user u ON u.id = r.user_id LEFT JOIN supplier s ON s.id = r.supplier_id
         WHERE r.store_id = ?1 ORDER BY r.id DESC LIMIT 300",
        [store_id],
    )
}

// Goods sent back to the supplier, never more than was received on that receipt.
pub fn supplier_return(conn: &Connection, store_id: i64, user_id: Option<i64>, id: i64, lines: &[(i64, f64)]) -> Result<()> {
    supplier_return_serials(conn, store_id, user_id, id, lines, &[])
}

// serials: the codes sent back, for the lines of serial articles.
pub fn supplier_return_serials(conn: &Connection, store_id: i64, user_id: Option<i64>, id: i64, lines: &[(i64, f64)], serials: &[String]) -> Result<()> {
    let state: Option<String> = conn
        .query_row("SELECT state FROM receipt WHERE id = ?1 AND store_id = ?2", params![id, store_id], |r| r.get(0))
        .optional()?;
    match state.as_deref() {
        None => return user_err("not_found"),
        Some("done") => {}
        _ => return user_err("not_done"),
    }
    let location = store_location(conn, store_id)?;
    let tx = conn.unchecked_transaction()?;
    let mut by_product = vec![];
    for &(line_id, qty) in lines {
        check_qty(qty)?;
        let (product_id, lot_code, unit_cost, received, returned): (i64, Option<String>, i64, f64, f64) = tx
            .query_row(
                &format!(
                    "SELECT rl.product_id, rl.lot_code, rl.unit_cost,
                            (SELECT SUM(x.qty + x.free_qty) FROM receipt_line x WHERE x.receipt_id = rl.receipt_id
                               AND x.product_id = rl.product_id AND COALESCE(x.lot_code, '') = COALESCE(rl.lot_code, '')),
                            {RETURNED}
                     FROM receipt_line rl WHERE rl.id = ?1 AND rl.receipt_id = ?2"
                ),
                params![line_id, id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?
            .ok_or_else(|| Error::User("not_found".into()))?;
        if returned + qty > received + 1e-9 {
            return user_err("return_exceeds_received");
        }
        let lot_id = match lot_code {
            Some(code) => tx.query_row("SELECT id FROM lot WHERE product_id = ?1 AND code = ?2", params![product_id, code], |r| r.get(0))?,
            None => 0,
        };
        by_product.push((line_id, product_id, qty, lot_id, unit_cost));
    }
    let lines: Vec<(i64, i64, f64)> = by_product.iter().map(|l| (l.0, l.1, l.2)).collect();
    let defective = crate::serial::supplier_return(&tx, store_id, id, &lines, serials, user_id)?;
    for (&(_, product_id, qty, lot_id, unit_cost), broken) in by_product.iter().zip(defective) {
        let reference = Some(format!("receipt:{id}"));
        // Defective units were written off as breakage: the supplier takes them back, so that loss is undone first
        // and the return move (its credit) covers every unit while the stock stays right.
        if broken > 0 {
            let cost: i64 = tx.query_row("SELECT cost_price FROM product WHERE id = ?1", [product_id], |r| r.get(0))?;
            let mut back = Move::new(product_id, location, broken as f64, "breakage");
            (back.unit_cost, back.reference, back.user_id, back.serials) = (Some(cost), reference.clone(), user_id, true);
            add_move(&tx, &back)?;
        }
        let mut m = Move::new(product_id, location, -qty, "supplier_return");
        m.lot_id = lot_id;
        m.unit_cost = Some(unit_cost);
        m.reference = reference;
        m.user_id = user_id;
        m.serials = true;
        add_move(&tx, &m)?;
    }
    tx.commit()?;
    Ok(())
}

// ---------- adjustments ----------

// Out reasons always take stock away; a correction keeps the sign typed.
pub fn adjust(conn: &Connection, store_id: i64, user_id: Option<i64>, product_id: i64, qty: f64, reason: &str, lot_id: Option<i64>) -> Result<()> {
    if !ADJUST_REASONS.contains(&reason) {
        return user_err("reason_required");
    }
    if qty == 0.0 || !qty.is_finite() {
        return user_err("bad_qty");
    }
    let qty = if reason == "correction" { qty } else { -qty.abs() };
    let location = store_location(conn, store_id)?;
    let tx = conn.unchecked_transaction()?;
    move_out_or_in(&tx, store_id, location, product_id, qty, lot_id.filter(|l| *l != 0), reason, None, user_id)?;
    tx.commit()?;
    Ok(())
}

pub fn list_adjustments(conn: &Connection, store_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT m.id, m.date, m.product_id, p.name, p.name_ar, m.qty, m.unit_cost, m.reason, m.ref, lot.code AS lot_code,
                u.name AS user_name
         FROM stock_move m JOIN location l ON l.id = m.location_id JOIN product p ON p.id = m.product_id
         LEFT JOIN lot ON lot.id = m.lot_id LEFT JOIN app_user u ON u.id = m.user_id
         WHERE l.store_id = ?1 AND l.kind = 'internal'
           AND m.reason IN ('breakage', 'expired', 'waste', 'theft', 'internal_use', 'tester', 'correction', 'inventory', 'adjustment')
         ORDER BY m.id DESC LIMIT 300",
        [store_id],
    )
}

// ---------- lots and expiry ----------

// Lots with stock in the store; level: expired, d3 (3 days or less), d7, ok.
pub fn store_lots(conn: &Connection, store_id: i64, day: &str) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT lot.id AS lot_id, lot.product_id, p.name, p.name_ar, lot.code, lot.expiry, SUM(q.qty) AS qty,
                CAST(julianday(lot.expiry) - julianday(?2) AS INTEGER) AS days_left,
                CASE WHEN lot.expiry IS NULL THEN 'ok'
                     WHEN lot.expiry < ?2 THEN 'expired'
                     WHEN lot.expiry <= date(?2, '+3 days') THEN 'd3'
                     WHEN lot.expiry <= date(?2, '+7 days') THEN 'd7' ELSE 'ok' END AS level
         FROM stock_quant q JOIN location l ON l.id = q.location_id
         JOIN lot ON lot.id = q.lot_id JOIN product p ON p.id = lot.product_id
         WHERE l.store_id = ?1 AND l.kind = 'internal'
         GROUP BY lot.id HAVING SUM(q.qty) > 0
         ORDER BY lot.expiry IS NULL, lot.expiry, p.name",
        params![store_id, day],
    )
}

pub fn expiry_alerts(conn: &Connection, store_id: i64, day: &str) -> Result<Vec<Value>> {
    Ok(store_lots(conn, store_id, day)?.into_iter().filter(|v| v["level"] != "ok").collect())
}

// Takes every expired lot out of the store; returns how many lots.
pub fn remove_expired(conn: &Connection, store_id: i64, user_id: Option<i64>, day: &str) -> Result<usize> {
    let expired: Vec<Value> = store_lots(conn, store_id, day)?.into_iter().filter(|v| v["level"] == "expired").collect();
    let location = store_location(conn, store_id)?;
    let tx = conn.unchecked_transaction()?;
    for v in &expired {
        let (product, lot, qty) = (v["product_id"].as_i64().unwrap_or(0), v["lot_id"].as_i64().unwrap_or(0), v["qty"].as_f64().unwrap_or(0.0));
        move_out_or_in(&tx, store_id, location, product, -qty, Some(lot), "expired", None, user_id)?;
    }
    tx.commit()?;
    Ok(expired.len())
}

// ---------- transfers ----------

#[derive(Deserialize)]
pub struct TransferLineInput {
    pub product_id: i64,
    pub qty: f64,
    // Serial article: the codes sent, one per unit.
    #[serde(default)]
    pub serials: Vec<String>,
}

#[derive(Deserialize)]
pub struct TransferInput {
    pub id: Option<i64>,
    pub to_store_id: i64,
    pub note: Option<String>,
    pub lines: Vec<TransferLineInput>,
}

fn transfer_state(conn: &Connection, id: i64) -> Result<(i64, i64, String)> {
    conn.query_row("SELECT from_store_id, to_store_id, state FROM transfer WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or_else(|| Error::User("not_found".into()))
}

fn draft_transfer(conn: &Connection, store_id: i64, id: i64) -> Result<()> {
    let (from, _, state) = transfer_state(conn, id)?;
    if from != store_id {
        return user_err("not_found");
    }
    if state != "draft" {
        return user_err("not_draft");
    }
    Ok(())
}

pub fn save_transfer(conn: &Connection, store_id: i64, user_id: Option<i64>, input: &TransferInput) -> Result<i64> {
    if input.to_store_id == store_id {
        return user_err("same_store");
    }
    let target: Option<i64> = conn.query_row("SELECT active FROM store WHERE id = ?1", [input.to_store_id], |r| r.get(0)).optional()?;
    if target != Some(1) {
        return user_err("unknown_store");
    }
    let tx = conn.unchecked_transaction()?;
    let id = match input.id {
        Some(id) => {
            draft_transfer(&tx, store_id, id)?;
            tx.execute("UPDATE transfer SET to_store_id = ?1, note = ?2 WHERE id = ?3", params![input.to_store_id, clean(&input.note), id])?;
            tx.execute("DELETE FROM transfer_line WHERE transfer_id = ?1", [id])?;
            tx.execute("DELETE FROM transfer_serial WHERE transfer_id = ?1", [id])?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO transfer (from_store_id, to_store_id, note, created, created_by) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![store_id, input.to_store_id, clean(&input.note), now(), user_id],
            )?;
            tx.last_insert_rowid()
        }
    };
    for l in &input.lines {
        check_qty(l.qty)?;
        product_info(&tx, l.product_id)?;
        crate::catalog::check_stocked(&tx, l.product_id)?;
        if crate::serial::tracks(&tx, l.product_id)? {
            crate::serial::transfer_pick(&tx, store_id, id, l.product_id, l.qty, &l.serials)?;
        }
        tx.execute("INSERT INTO transfer_line (transfer_id, product_id, qty) VALUES (?1, ?2, ?3)", params![id, l.product_id, l.qty])?;
    }
    tx.commit()?;
    Ok(id)
}

fn transfer_lines(conn: &Connection, id: i64) -> Result<Vec<(i64, i64, i64, f64)>> {
    Ok(conn
        .prepare("SELECT id, product_id, lot_id, qty FROM transfer_line WHERE transfer_id = ?1 ORDER BY id")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

// Draft → sent: the goods leave the source store for the transit location.
// Lines of tracked products are split by lot (FEFO) so the destination receives the same lots.
pub fn send_transfer(conn: &Connection, store_id: i64, user_id: Option<i64>, id: i64) -> Result<()> {
    draft_transfer(conn, store_id, id)?;
    let lines = transfer_lines(conn, id)?;
    if lines.is_empty() {
        return user_err("empty");
    }
    let source = store_location(conn, store_id)?;
    let transit = transit_location(conn)?;
    let tx = conn.unchecked_transaction()?;
    for (line_id, product_id, lot_id, qty) in lines {
        let (_, tracked) = product_info(&tx, product_id)?;
        if tracked && lot_id == 0 {
            tx.execute("DELETE FROM transfer_line WHERE id = ?1", [line_id])?;
            for (lot, q) in fefo_lots(&tx, product_id, store_id, qty)? {
                tx.execute(
                    "INSERT INTO transfer_line (transfer_id, product_id, lot_id, qty) VALUES (?1, ?2, ?3, ?4)",
                    params![id, product_id, lot, q],
                )?;
            }
        }
    }
    let reference = Some(format!("transfer:{id}"));
    crate::serial::transfer_send(&tx, store_id, id, user_id)?;
    for (_, product_id, lot_id, qty) in transfer_lines(&tx, id)? {
        let serials = crate::serial::tracks(&tx, product_id)?;
        move_lots(&tx, store_id, source, product_id, -qty, Some(lot_id), "transfer", reference.clone(), user_id, serials)?;
        move_lots(&tx, store_id, transit, product_id, qty, Some(lot_id), "transfer", reference.clone(), user_id, serials)?;
    }
    tx.execute("UPDATE transfer SET state = 'sent', sent = ?1 WHERE id = ?2", params![now(), id])?;
    tx.commit()?;
    Ok(())
}

// Sent → received: from the transit location into the destination store.
pub fn receive_transfer(conn: &Connection, user_id: Option<i64>, id: i64) -> Result<()> {
    let (_, to, state) = transfer_state(conn, id)?;
    if state != "sent" {
        return user_err("not_sent");
    }
    let dest = store_location(conn, to)?;
    let transit = transit_location(conn)?;
    let reference = Some(format!("transfer:{id}"));
    let tx = conn.unchecked_transaction()?;
    crate::serial::transfer_receive(&tx, to, id, user_id)?;
    for (_, product_id, lot_id, qty) in transfer_lines(&tx, id)? {
        let serials = crate::serial::tracks(&tx, product_id)?;
        move_lots(&tx, to, transit, product_id, -qty, Some(lot_id), "transfer", reference.clone(), user_id, serials)?;
        move_lots(&tx, to, dest, product_id, qty, Some(lot_id), "transfer", reference.clone(), user_id, serials)?;
    }
    tx.execute("UPDATE transfer SET state = 'received', received = ?1 WHERE id = ?2", params![now(), id])?;
    tx.commit()?;
    Ok(())
}

pub fn cancel_transfer(conn: &Connection, store_id: i64, id: i64) -> Result<()> {
    draft_transfer(conn, store_id, id)?;
    conn.execute("DELETE FROM transfer_serial WHERE transfer_id = ?1", [id])?;
    conn.execute("UPDATE transfer SET state = 'cancelled' WHERE id = ?1", [id])?;
    Ok(())
}

const TRANSFER_HEAD: &str = "SELECT t.id, t.from_store_id, f.name AS from_store, t.to_store_id, d.name AS to_store, t.state,
        t.note, t.created, t.sent, t.received, u.name AS user_name,
        (SELECT COUNT(*) FROM transfer_line WHERE transfer_id = t.id) AS lines
    FROM transfer t JOIN store f ON f.id = t.from_store_id JOIN store d ON d.id = t.to_store_id
    LEFT JOIN app_user u ON u.id = t.created_by";

pub fn list_transfers(conn: &Connection, store_id: i64) -> Result<Vec<Value>> {
    rows(conn, &format!("{TRANSFER_HEAD} WHERE ?1 IN (t.from_store_id, t.to_store_id) ORDER BY t.id DESC LIMIT 300"), [store_id])
}

pub fn get_transfer(conn: &Connection, store_id: i64, id: i64) -> Result<Value> {
    let mut head = one(conn, &format!("{TRANSFER_HEAD} WHERE t.id = ?1 AND ?2 IN (t.from_store_id, t.to_store_id)"), params![id, store_id])?;
    head["lines"] = json!(rows(
        conn,
        "SELECT tl.id, tl.product_id, p.name, p.name_ar, tl.qty, tl.lot_id, lot.code AS lot_code, lot.expiry,
                COALESCE(t.track_serials, 0) AS track_serials
         FROM transfer_line tl JOIN product p ON p.id = tl.product_id LEFT JOIN product_template t ON t.id = p.template_id
         LEFT JOIN lot ON lot.id = tl.lot_id
         WHERE tl.transfer_id = ?1 ORDER BY tl.id",
        [id],
    )?);
    // The serials of each serial line: the codes of its article, in the order of the lines (each line takes its qty).
    let mut codes = crate::serial::transfer_codes(conn, id)?;
    if let Some(lines) = head["lines"].as_array_mut() {
        for l in lines.iter_mut().filter(|l| l["track_serials"].as_i64() == Some(1)) {
            let product_id = l["product_id"].as_i64().unwrap_or(0);
            let n = l["qty"].as_f64().unwrap_or(0.0) as usize;
            let mine: Vec<String> = codes.iter().filter(|c| c.0 == product_id).take(n).map(|c| c.1.clone()).collect();
            codes.retain(|c| !(c.0 == product_id && mine.contains(&c.1)));
            l["serials"] = json!(mine);
        }
    }
    Ok(head)
}

// ---------- inventories ----------

// Inventories, second version: scope, blind count, count entries by several people, recount, lots, and the
// expected quantity worked out at validation (snapshot + the moves made before each product was counted).
pub const MIGRATION_2: &str = r#"
-- Per store: where the article sits on the shelves ("R3-E2") and when it was last counted.
CREATE TABLE product_store (
    product_id   INTEGER NOT NULL REFERENCES product(id) ON DELETE CASCADE,
    store_id     INTEGER NOT NULL REFERENCES store(id),
    shelf        TEXT,
    last_counted TEXT,
    PRIMARY KEY (product_id, store_id)
);
CREATE INDEX product_store_shelf_idx ON product_store(store_id, shelf);

-- scope: full, categories, brands, zones, products, rotating; scope_data: the chosen ids or zones (JSON).
-- snap_move_id: the last stock move when the expected quantities were taken.
ALTER TABLE inventory ADD COLUMN scope TEXT NOT NULL DEFAULT 'full';
ALTER TABLE inventory ADD COLUMN scope_data TEXT;
ALTER TABLE inventory ADD COLUMN blind INTEGER NOT NULL DEFAULT 0;
ALTER TABLE inventory ADD COLUMN snap_move_id INTEGER NOT NULL DEFAULT 0;
ALTER TABLE inventory ADD COLUMN started TEXT;
ALTER TABLE inventory ADD COLUMN not_counted TEXT;

-- by_lot: the line counts one lot (lot_id 0: without lot); otherwise the whole article.
-- count_move_id: the last stock move when the counting of this line started (its round).
-- final_expected, unit_cost, sale_price: frozen at validation.
ALTER TABLE inventory_line ADD COLUMN by_lot INTEGER NOT NULL DEFAULT 0;
ALTER TABLE inventory_line ADD COLUMN shelf TEXT;
ALTER TABLE inventory_line ADD COLUMN snap_move_id INTEGER NOT NULL DEFAULT 0;
ALTER TABLE inventory_line ADD COLUMN count_move_id INTEGER;
ALTER TABLE inventory_line ADD COLUMN round INTEGER NOT NULL DEFAULT 1;
ALTER TABLE inventory_line ADD COLUMN recount INTEGER NOT NULL DEFAULT 0;
ALTER TABLE inventory_line ADD COLUMN final_expected REAL;
ALTER TABLE inventory_line ADD COLUMN unit_cost INTEGER;
ALTER TABLE inventory_line ADD COLUMN sale_price INTEGER;

-- One row per count entry: entries of the line's current round add up ('add') or restart from a typed total ('set').
CREATE TABLE inventory_count (
    id           INTEGER PRIMARY KEY,
    inventory_id INTEGER NOT NULL REFERENCES inventory(id) ON DELETE CASCADE,
    product_id   INTEGER NOT NULL REFERENCES product(id),
    lot_id       INTEGER NOT NULL DEFAULT 0,
    qty          REAL NOT NULL,
    mode         TEXT NOT NULL DEFAULT 'add' CHECK (mode IN ('add', 'set')),
    round        INTEGER NOT NULL DEFAULT 1,
    user_id      INTEGER REFERENCES app_user(id),
    date         TEXT NOT NULL,
    device       TEXT,
    zone         TEXT,
    undone       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX inventory_count_line_idx ON inventory_count(inventory_id, product_id, lot_id);

-- Old inventories: their scope, and the expected quantity taken at creation as before.
UPDATE inventory SET
    scope = CASE WHEN category_id IS NULL THEN 'full' ELSE 'categories' END,
    scope_data = CASE WHEN category_id IS NULL THEN NULL ELSE '[' || category_id || ']' END,
    snap_move_id = COALESCE((SELECT MAX(m.id) FROM stock_move m WHERE m.date <= inventory.created), 0);
UPDATE inventory_line SET snap_move_id = (SELECT i.snap_move_id FROM inventory i WHERE i.id = inventory_line.inventory_id);
UPDATE inventory_line SET count_move_id = snap_move_id WHERE counted IS NOT NULL;
INSERT INTO inventory_count (inventory_id, product_id, lot_id, qty, mode, round, user_id, date)
    SELECT il.inventory_id, il.product_id, il.lot_id, il.counted, 'set', 1, i.created_by, i.created
    FROM inventory_line il JOIN inventory i ON i.id = il.inventory_id WHERE il.counted IS NOT NULL;
UPDATE inventory SET started = created
    WHERE EXISTS (SELECT 1 FROM inventory_line il WHERE il.inventory_id = inventory.id AND il.counted IS NOT NULL);
UPDATE inventory_line SET
    final_expected = expected,
    unit_cost = COALESCE((SELECT m.unit_cost FROM stock_move m WHERE m.ref = 'inventory:' || inventory_line.inventory_id
                            AND m.product_id = inventory_line.product_id LIMIT 1),
                         (SELECT p.cost_price FROM product p WHERE p.id = inventory_line.product_id)),
    sale_price = (SELECT p.sale_price FROM product p WHERE p.id = inventory_line.product_id)
    WHERE inventory_id IN (SELECT id FROM inventory WHERE state = 'done');
UPDATE inventory SET not_counted = 'keep' WHERE state = 'done';
INSERT INTO product_store (product_id, store_id, last_counted)
    SELECT il.product_id, i.store_id, MAX(i.validated) FROM inventory_line il JOIN inventory i ON i.id = il.inventory_id
    WHERE i.state = 'done' AND il.counted IS NOT NULL GROUP BY il.product_id, i.store_id;

-- Counting gets its own right: the roles that could count keep it.
INSERT OR IGNORE INTO role_permission (role_id, action, value)
    SELECT role_id, 'stock.count', value FROM role_permission WHERE action = 'stock.inventory';
"#;

pub const INVENTORY_SCOPES: [&str; 6] = ["full", "categories", "brands", "zones", "products", "rotating"];
pub const ROTATING_BY: [&str; 3] = ["oldest", "value", "negative"];

#[derive(Deserialize, Default)]
pub struct InventoryInput {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub ids: Vec<i64>,
    #[serde(default)]
    pub zones: Vec<String>,
    #[serde(default)]
    pub blind: bool,
    pub rotating_n: Option<i64>,
    pub rotating_by: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct CountInput {
    pub product_id: i64,
    pub qty: f64,
    // "add" (default): this entry adds to the others; "set": a typed total that replaces them.
    pub mode: Option<String>,
    pub lot_id: Option<i64>,
    pub lot_code: Option<String>,
    pub expiry: Option<String>,
    pub device: Option<String>,
    pub zone: Option<String>,
}

fn draft_inventory(conn: &Connection, store_id: i64, id: i64) -> Result<()> {
    let state: Option<String> = conn
        .query_row("SELECT state FROM inventory WHERE id = ?1 AND store_id = ?2", params![id, store_id], |r| r.get(0))
        .optional()?;
    match state.as_deref() {
        None => user_err("not_found"),
        Some("draft") => Ok(()),
        _ => user_err("not_draft"),
    }
}

fn last_move_id(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT COALESCE(MAX(id), 0) FROM stock_move", [], |r| r.get(0))?)
}

fn track_lots(conn: &Connection, product_id: i64) -> Result<bool> {
    Ok(product_info(conn, product_id)?.1)
}

// A zone is a whole aisle ("R3" takes R3, R3-E1, R3-E2…) or one exact place ("R3-E2").
const IN_ZONE: &str = "(ps.shelf = ?z OR ps.shelf LIKE ?z || '-%')";

fn zone_products(conn: &Connection, store_id: i64, zones: &[String]) -> Result<Vec<i64>> {
    let mut out = vec![];
    let sql = format!(
        "SELECT p.id FROM product p JOIN product_store ps ON ps.product_id = p.id AND ps.store_id = ?1
         WHERE p.active = 1 AND {}",
        IN_ZONE.replace("?z", "?2")
    );
    for z in zones.iter().map(|z| z.trim()).filter(|z| !z.is_empty()) {
        let ids: Vec<i64> = conn.prepare_cached(&sql)?.query_map(params![store_id, z], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        out.extend(ids);
    }
    Ok(out)
}

// Rotating count: the n articles to count first. oldest: never or least recently counted; value: biggest stock
// value; negative: those whose stock went below zero in the last 30 days, then the oldest.
pub fn rotating_pick(conn: &Connection, store_id: i64, n: i64, by: &str) -> Result<Vec<i64>> {
    if !ROTATING_BY.contains(&by) {
        return user_err("bad_scope");
    }
    if !(1..=2000).contains(&n) {
        return user_err("bad_qty");
    }
    let base = "SELECT p.id FROM product p
         JOIN (SELECT q.product_id, SUM(q.qty) AS qty FROM stock_quant q JOIN location l ON l.id = q.location_id
               WHERE l.store_id = ?1 AND l.kind = 'internal' GROUP BY q.product_id) s ON s.product_id = p.id
         LEFT JOIN product_store ps ON ps.product_id = p.id AND ps.store_id = ?1
         WHERE p.active = 1";
    let oldest = format!("{base} ORDER BY ps.last_counted IS NOT NULL, ps.last_counted, MAX(s.qty, 0) * p.cost_price DESC, p.id LIMIT ?2");
    let mut picked: Vec<i64> = vec![];
    if by == "negative" {
        let since = (crate::db::local_now() - chrono::Duration::days(30)).format("%Y-%m-%d").to_string();
        picked = conn
            .prepare(
                "SELECT product_id FROM (
                    SELECT m.product_id, m.date, SUM(m.qty) OVER (PARTITION BY m.product_id ORDER BY m.id) AS balance
                    FROM stock_move m JOIN location l ON l.id = m.location_id
                    WHERE l.store_id = ?1 AND l.kind = 'internal')
                 JOIN product p ON p.id = product_id
                 WHERE balance < -1e-9 AND date >= ?2 AND p.active = 1
                 GROUP BY product_id ORDER BY MIN(balance), product_id LIMIT ?3",
            )?
            .query_map(params![store_id, since, n], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
    }
    let sql = match by {
        "value" => format!("{base} ORDER BY MAX(s.qty, 0) * p.cost_price DESC, p.id LIMIT ?2"),
        _ => oldest,
    };
    let more: Vec<i64> = conn.prepare(&sql)?.query_map(params![store_id, n + picked.len() as i64], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    for id in more {
        if picked.len() as i64 >= n {
            break;
        }
        if !picked.contains(&id) {
            picked.push(id);
        }
    }
    Ok(picked)
}

fn scope_products(conn: &Connection, store_id: i64, input: &InventoryInput) -> Result<Vec<i64>> {
    let list = |sql: &str, id: i64| -> Result<Vec<i64>> {
        Ok(conn.prepare_cached(sql)?.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    };
    let mut ids: Vec<i64> = match input.scope.as_str() {
        "full" => conn.prepare("SELECT id FROM product WHERE active = 1")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?,
        "categories" => {
            let mut out = vec![];
            for c in &input.ids {
                out.extend(list(
                    "WITH RECURSIVE cats(id) AS (SELECT ?1 UNION SELECT c.id FROM category c JOIN cats ON c.parent_id = cats.id)
                     SELECT p.id FROM product p JOIN product_template t ON t.id = p.template_id
                     WHERE p.active = 1 AND t.category_id IN (SELECT id FROM cats)",
                    *c,
                )?);
            }
            out
        }
        "brands" => {
            let mut out = vec![];
            for b in &input.ids {
                out.extend(list(
                    "SELECT p.id FROM product p JOIN product_template t ON t.id = p.template_id WHERE p.active = 1 AND t.brand_id = ?1",
                    *b,
                )?);
            }
            out
        }
        "zones" => zone_products(conn, store_id, &input.zones)?,
        "products" => {
            let mut out = vec![];
            for p in &input.ids {
                out.extend(list("SELECT id FROM product WHERE id = ?1 AND active = 1", *p)?);
            }
            out
        }
        "rotating" => rotating_pick(conn, store_id, input.rotating_n.unwrap_or(30), input.rotating_by.as_deref().unwrap_or("oldest"))?,
        _ => return user_err("bad_scope"),
    };
    let mut seen = std::collections::HashSet::new();
    ids.retain(|id| seen.insert(*id));
    let mut stocked = Vec::with_capacity(ids.len());
    for id in ids {
        if !crate::catalog::is_service(conn, id)? {
            stocked.push(id);
        }
    }
    Ok(stocked)
}

// One line per article, or for an article with lots one line per lot in stock (plus "without lot" when needed).
// The expected quantity is the stock now; snap_move_id says which moves it already includes.
fn add_product_lines(conn: &Connection, id: i64, store_id: i64, product_id: i64, snap: i64) -> Result<()> {
    let shelf: Option<String> = conn
        .query_row("SELECT shelf FROM product_store WHERE product_id = ?1 AND store_id = ?2", params![product_id, store_id], |r| r.get(0))
        .optional()?
        .flatten();
    let insert = |lot: i64, qty: f64, by_lot: bool| -> Result<()> {
        conn.prepare_cached(
            "INSERT OR IGNORE INTO inventory_line (inventory_id, product_id, lot_id, expected, by_lot, shelf, snap_move_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?
        .execute(params![id, product_id, lot, qty, by_lot, shelf, snap])?;
        Ok(())
    };
    if !track_lots(conn, product_id)? {
        return insert(0, qty_in_store(conn, product_id, store_id)?, false);
    }
    let lots: Vec<(i64, f64)> = conn
        .prepare_cached(
            "SELECT q.lot_id, SUM(q.qty) FROM stock_quant q JOIN location l ON l.id = q.location_id
             WHERE q.product_id = ?1 AND l.store_id = ?2 AND l.kind = 'internal'
             GROUP BY q.lot_id HAVING abs(SUM(q.qty)) > 1e-9 ORDER BY q.lot_id",
        )?
        .query_map(params![product_id, store_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if lots.is_empty() {
        return insert(0, 0.0, true);
    }
    for (lot, qty) in lots {
        insert(lot, qty, true)?;
    }
    Ok(())
}

pub fn create_inventory(conn: &Connection, store_id: i64, user_id: Option<i64>, input: &InventoryInput) -> Result<i64> {
    if !INVENTORY_SCOPES.contains(&input.scope.as_str()) {
        return user_err("bad_scope");
    }
    let name = if input.name.trim().is_empty() { format!("Inventaire {}", today()) } else { input.name.trim().to_string() };
    let tx = conn.unchecked_transaction()?;
    let products = scope_products(&tx, store_id, input)?;
    if products.is_empty() {
        return user_err("empty_scope");
    }
    let data = match input.scope.as_str() {
        "zones" => json!(input.zones.iter().map(|z| z.trim()).filter(|z| !z.is_empty()).collect::<Vec<_>>()),
        "rotating" => json!({ "n": input.rotating_n.unwrap_or(30), "by": input.rotating_by.as_deref().unwrap_or("oldest") }),
        "full" => Value::Null,
        _ => json!(input.ids),
    };
    let category_id = if input.scope == "categories" && input.ids.len() == 1 { Some(input.ids[0]) } else { None };
    let snap = last_move_id(&tx)?;
    tx.execute(
        "INSERT INTO inventory (store_id, name, category_id, created, created_by, scope, scope_data, blind, snap_move_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![store_id, name, category_id, now(), user_id, input.scope, (!data.is_null()).then(|| data.to_string()), input.blind, snap],
    )?;
    let id = tx.last_insert_rowid();
    for p in products {
        add_product_lines(&tx, id, store_id, p, snap)?;
    }
    tx.commit()?;
    Ok(id)
}

// The counted quantity of a line: the entries of its current round, in order ("set" restarts from its value).
fn recompute_line(conn: &Connection, id: i64, product_id: i64, lot_id: i64) -> Result<Option<f64>> {
    let entries: Vec<(f64, String)> = conn
        .prepare_cached(
            "SELECT c.qty, c.mode FROM inventory_count c JOIN inventory_line il
               ON il.inventory_id = c.inventory_id AND il.product_id = c.product_id AND il.lot_id = c.lot_id
             WHERE c.inventory_id = ?1 AND c.product_id = ?2 AND c.lot_id = ?3 AND c.round = il.round AND c.undone = 0
             ORDER BY c.id",
        )?
        .query_map(params![id, product_id, lot_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let counted = if entries.is_empty() {
        None
    } else {
        Some(entries.iter().fold(0.0, |acc, (q, mode)| if mode == "set" { *q } else { acc + q }))
    };
    let counted = counted.map(|c| (c * 1000.0).round() / 1000.0);
    conn.execute(
        "UPDATE inventory_line SET counted = ?4, count_move_id = CASE WHEN ?4 IS NULL THEN NULL ELSE count_move_id END
         WHERE inventory_id = ?1 AND product_id = ?2 AND lot_id = ?3",
        params![id, product_id, lot_id, counted],
    )?;
    Ok(counted)
}

// One count entry. A product or a lot missing from the list (new, or out of the scope) is added with its stock now.
// A serial article is counted by scanning its serials.
pub fn count_entry(conn: &Connection, store_id: i64, id: i64, user_id: Option<i64>, c: &CountInput) -> Result<Value> {
    crate::catalog::check_stocked(conn, c.product_id)?;
    if crate::serial::tracks(conn, c.product_id)? {
        return user_err("scan_the_serial");
    }
    count_any(conn, store_id, id, user_id, c)
}

fn count_any(conn: &Connection, store_id: i64, id: i64, user_id: Option<i64>, c: &CountInput) -> Result<Value> {
    draft_inventory(conn, store_id, id)?;
    let mode = c.mode.as_deref().unwrap_or("add");
    // An entry of 0 says "looked, found none": the line is counted.
    let ok = ["add", "set"].contains(&mode) && c.qty >= 0.0;
    if !ok || !c.qty.is_finite() || c.qty > 1e7 {
        return user_err("bad_qty");
    }
    check_date(&c.expiry)?;
    let tracked = track_lots(conn, c.product_id)?;
    let tx = conn.unchecked_transaction()?;
    let lot_id = match (tracked, clean(&c.lot_code)) {
        (false, _) => 0,
        (true, Some(code)) => lot_for(&tx, c.product_id, &code, &clean(&c.expiry))?,
        (true, None) => c.lot_id.unwrap_or(0),
    };
    if lot_id != 0 {
        let owner: Option<i64> = tx.query_row("SELECT product_id FROM lot WHERE id = ?1", [lot_id], |r| r.get(0)).optional()?;
        if owner != Some(c.product_id) {
            return user_err("unknown_lot");
        }
    }
    let snap = last_move_id(&tx)?;
    let has_product: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM inventory_line WHERE inventory_id = ?1 AND product_id = ?2)",
        params![id, c.product_id],
        |r| r.get(0),
    )?;
    if !has_product {
        add_product_lines(&tx, id, store_id, c.product_id, snap)?;
    }
    let lot_qty: f64 = tx.query_row(
        "SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q JOIN location l ON l.id = q.location_id
         WHERE q.product_id = ?1 AND q.lot_id = ?2 AND l.store_id = ?3 AND l.kind = 'internal'",
        params![c.product_id, lot_id, store_id],
        |r| r.get(0),
    )?;
    let shelf: Option<String> = tx
        .query_row("SELECT shelf FROM product_store WHERE product_id = ?1 AND store_id = ?2", params![c.product_id, store_id], |r| r.get(0))
        .optional()?
        .flatten();
    tx.execute(
        "INSERT OR IGNORE INTO inventory_line (inventory_id, product_id, lot_id, expected, by_lot, shelf, snap_move_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, c.product_id, lot_id, lot_qty, tracked, shelf, snap],
    )?;
    // The first entry of a round marks when this product was counted: later moves are not in the count.
    tx.execute(
        "UPDATE inventory_line SET count_move_id = COALESCE(count_move_id, ?4)
         WHERE inventory_id = ?1 AND product_id = ?2 AND lot_id = ?3",
        params![id, c.product_id, lot_id, snap],
    )?;
    tx.execute(
        "INSERT INTO inventory_count (inventory_id, product_id, lot_id, qty, mode, round, user_id, date, device, zone)
         VALUES (?1, ?2, ?3, ?4, ?5, (SELECT round FROM inventory_line WHERE inventory_id = ?1 AND product_id = ?2 AND lot_id = ?3),
                 ?6, ?7, ?8, ?9)",
        params![id, c.product_id, lot_id, c.qty, mode, user_id, now(), clean(&c.device), clean(&c.zone)],
    )?;
    let entry = tx.last_insert_rowid();
    let counted = recompute_line(&tx, id, c.product_id, lot_id)?;
    tx.execute("UPDATE inventory SET started = COALESCE(started, ?2) WHERE id = ?1", params![id, now()])?;
    tx.commit()?;
    // outside: the article was not in the scope (found on another shelf): its other places must be counted too,
    // or the validation sets the whole store stock to what was found here.
    Ok(json!({ "entry_id": entry, "product_id": c.product_id, "lot_id": lot_id, "counted": counted,
               "outside": !has_product, "shelf": shelf }))
}

// The old screens' call: a typed total replaces the count.
pub fn count_inventory(conn: &Connection, store_id: i64, id: i64, product_id: i64, qty: f64, add: bool) -> Result<()> {
    let mode = Some(if add { "add" } else { "set" }.to_string());
    count_entry(conn, store_id, id, None, &CountInput { product_id, qty, mode, ..Default::default() })?;
    Ok(())
}

pub fn scan_inventory(conn: &Connection, store_id: i64, id: i64, user_id: Option<i64>, code: &str, device: Option<String>, zone: Option<String>)
    -> Result<crate::catalog::Scan> {
    draft_inventory(conn, store_id, id)?;
    if let Some(scan) = crate::catalog::scan(conn, code)? {
        count_entry(conn, store_id, id, user_id, &CountInput { product_id: scan.product_id, qty: scan.qty, device, zone, ..Default::default() })?;
        return Ok(scan);
    }
    let Some(product_id) = crate::serial::count_scan(conn, store_id, id, code, user_id)? else { return user_err("unknown_code") };
    let counted = count_any(conn, store_id, id, user_id, &CountInput { product_id, qty: 1.0, device, zone, ..Default::default() });
    if let Err(e) = counted {
        crate::serial::count_undo(conn, id, product_id, user_id)?;
        return Err(e);
    }
    let (name, name_ar, uom): (String, Option<String>, String) = conn.query_row(
        "SELECT p.name, p.name_ar, t.uom FROM product p JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1",
        [product_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(crate::catalog::Scan { product_id, name, name_ar, qty: 1.0, label_total: None, by_weight: false, uom, weighed: false })
}

// Cancels the user's last entry of this inventory.
pub fn undo_last(conn: &Connection, store_id: i64, id: i64, user_id: Option<i64>) -> Result<Value> {
    draft_inventory(conn, store_id, id)?;
    let last: Option<(i64, i64, i64, f64)> = conn
        .query_row(
            "SELECT id, product_id, lot_id, qty FROM inventory_count
             WHERE inventory_id = ?1 AND user_id IS ?2 AND undone = 0 ORDER BY id DESC LIMIT 1",
            params![id, user_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((entry, product_id, lot_id, qty)) = last else { return user_err("nothing_to_undo") };
    let tx = conn.unchecked_transaction()?;
    tx.execute("UPDATE inventory_count SET undone = 1 WHERE id = ?1", [entry])?;
    crate::serial::count_undo(&tx, id, product_id, user_id)?;
    let counted = recompute_line(&tx, id, product_id, lot_id)?;
    tx.commit()?;
    Ok(json!({ "entry_id": entry, "product_id": product_id, "lot_id": lot_id, "qty": qty, "counted": counted }))
}

// The manager asks to count these lines again: the new count replaces the old one.
pub fn request_recount(conn: &Connection, store_id: i64, id: i64, lines: &[(i64, i64)]) -> Result<usize> {
    draft_inventory(conn, store_id, id)?;
    let tx = conn.unchecked_transaction()?;
    let mut n = 0;
    for (product_id, lot_id) in lines {
        n += tx.execute(
            "UPDATE inventory_line SET round = round + 1, recount = 1, counted = NULL, count_move_id = NULL
             WHERE inventory_id = ?1 AND product_id = ?2 AND lot_id = ?3 AND counted IS NOT NULL",
            params![id, product_id, lot_id],
        )?;
        crate::serial::count_reset(&tx, id, *product_id)?;
    }
    tx.commit()?;
    Ok(n)
}

struct LineRow {
    product_id: i64,
    lot_id: i64,
    by_lot: bool,
    expected: f64,
    counted: Option<f64>,
    snap: i64,
    count_move: Option<i64>,
}

// The moves of the store since the oldest snapshot of the inventory, by product: (move id, lot, qty).
fn moves_since(conn: &Connection, store_id: i64, after: i64) -> Result<std::collections::HashMap<i64, Vec<(i64, i64, f64)>>> {
    let mut out: std::collections::HashMap<i64, Vec<(i64, i64, f64)>> = Default::default();
    let mut stmt = conn.prepare_cached(
        "SELECT m.id, m.product_id, m.lot_id, m.qty FROM stock_move m JOIN location l ON l.id = m.location_id
         WHERE m.id > ?1 AND l.store_id = ?2 AND l.kind = 'internal'",
    )?;
    let rows = stmt.query_map(params![after, store_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, f64>(3)?)))?;
    for row in rows {
        let (mid, product, lot, qty) = row?;
        out.entry(product).or_default().push((mid, lot, qty));
    }
    Ok(out)
}

fn draft_lines(conn: &Connection, id: i64) -> Result<Vec<LineRow>> {
    Ok(conn
        .prepare_cached(
            "SELECT product_id, lot_id, by_lot, expected, counted, snap_move_id, count_move_id FROM inventory_line WHERE inventory_id = ?1",
        )?
        .query_map([id], |r| {
            Ok(LineRow {
                product_id: r.get(0)?,
                lot_id: r.get(1)?,
                by_lot: r.get(2)?,
                expected: r.get(3)?,
                counted: r.get(4)?,
                snap: r.get(5)?,
                count_move: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

// Expected quantity of each line: snapshot + the moves made after it and before the line was counted
// (until now when not counted). Key: (product, lot) -> (expected, moves during the count).
fn expected_now(conn: &Connection, store_id: i64, id: i64) -> Result<std::collections::HashMap<(i64, i64), (f64, f64)>> {
    let lines = draft_lines(conn, id)?;
    let oldest = lines.iter().map(|l| l.snap).min().unwrap_or(0);
    let moves = moves_since(conn, store_id, oldest)?;
    let mut out = std::collections::HashMap::new();
    for l in lines {
        let upto = l.count_move.unwrap_or(i64::MAX);
        let moved: f64 = moves
            .get(&l.product_id)
            .map(|v| v.iter().filter(|(mid, lot, _)| *mid > l.snap && *mid <= upto && (!l.by_lot || *lot == l.lot_id)).map(|m| m.2).sum())
            .unwrap_or(0.0);
        out.insert((l.product_id, l.lot_id), (l.expected + moved, moved));
    }
    Ok(out)
}

// not_counted: "keep" leaves the lines not counted alone; "zero" counts them as 0 (nothing found).
pub fn validate_inventory(conn: &Connection, store_id: i64, user_id: Option<i64>, id: i64, not_counted: &str) -> Result<usize> {
    draft_inventory(conn, store_id, id)?;
    if !["keep", "zero"].contains(&not_counted) {
        return user_err("bad_policy");
    }
    let tx = conn.unchecked_transaction()?;
    // Moves are read from inside the transaction: a sale that comes in meanwhile waits for it.
    let expected = expected_now(&tx, store_id, id)?;
    let lines = draft_lines(&tx, id)?;
    if not_counted == "keep" && lines.iter().all(|l| l.counted.is_none()) {
        return user_err("nothing_counted");
    }
    let location = store_location(&tx, store_id)?;
    let day = now();
    let mut moved = 0;
    for l in &lines {
        let (exp, _) = expected.get(&(l.product_id, l.lot_id)).copied().unwrap_or((l.expected, 0.0));
        let counted = match (l.counted, not_counted) {
            (Some(c), _) => Some(c),
            (None, "zero") => Some(0.0),
            _ => None,
        };
        let (cost, sale): (i64, i64) =
            tx.query_row("SELECT cost_price, sale_price FROM product WHERE id = ?1", [l.product_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        tx.execute(
            "UPDATE inventory_line SET final_expected = ?4, counted = ?5, unit_cost = ?6, sale_price = ?7
             WHERE inventory_id = ?1 AND product_id = ?2 AND lot_id = ?3",
            params![id, l.product_id, l.lot_id, exp, counted, cost, sale],
        )?;
        let Some(counted) = counted else { continue };
        let gap = ((counted - exp) * 1000.0).round() / 1000.0;
        if crate::serial::tracks(&tx, l.product_id)? {
            moved += usize::from(crate::serial::count_validate(&tx, store_id, id, l.product_id, user_id)?);
        } else if gap.abs() > 1e-9 {
            move_out_or_in(&tx, store_id, location, l.product_id, gap, Some(l.lot_id), "inventory", Some(format!("inventory:{id}")), user_id)?;
            moved += 1;
        }
        tx.execute(
            "INSERT INTO product_store (product_id, store_id, last_counted) VALUES (?1, ?2, ?3)
             ON CONFLICT (product_id, store_id) DO UPDATE SET last_counted = excluded.last_counted",
            params![l.product_id, store_id, day],
        )?;
    }
    tx.execute(
        "UPDATE inventory SET state = 'done', validated = ?1, validated_by = ?2, not_counted = ?3 WHERE id = ?4",
        params![day, user_id, not_counted, id],
    )?;
    tx.commit()?;
    Ok(moved)
}

pub fn cancel_inventory(conn: &Connection, store_id: i64, id: i64) -> Result<()> {
    draft_inventory(conn, store_id, id)?;
    conn.execute("UPDATE inventory SET state = 'cancelled' WHERE id = ?1", [id])?;
    Ok(())
}

// What the scope means, in names: categories, brands, zones, or the number of articles.
fn scope_label(conn: &Connection, scope: &str, data: Option<&str>) -> Result<Value> {
    let data: Value = data.and_then(|d| serde_json::from_str(d).ok()).unwrap_or(Value::Null);
    let ids: Vec<i64> = data.as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
    let names = |sql: &str| -> Result<Vec<Value>> {
        let mut out = vec![];
        for id in &ids {
            if let Some(v) = rows(conn, sql, [id])?.into_iter().next() {
                out.push(v);
            }
        }
        Ok(out)
    };
    Ok(match scope {
        "categories" => json!(names("SELECT name, name_ar FROM category WHERE id = ?1")?),
        "brands" => json!(names("SELECT name, name_ar FROM brand WHERE id = ?1")?),
        "zones" => json!(data.as_array().cloned().unwrap_or_default().iter().map(|z| json!({ "name": z, "name_ar": null })).collect::<Vec<_>>()),
        "rotating" => data,
        "products" => json!(ids.len()),
        _ => Value::Null,
    })
}

const INVENTORY_HEAD: &str = "SELECT i.id, i.name, i.state, i.created, i.validated, i.started, i.category_id, i.scope, i.scope_data, i.blind,
            i.not_counted, i.store_id, s.name AS store_name, u.name AS user_name, v.name AS validated_by_name,
            (SELECT COUNT(*) FROM inventory_line WHERE inventory_id = i.id) AS lines,
            (SELECT COUNT(*) FROM inventory_line WHERE inventory_id = i.id AND counted IS NOT NULL) AS counted,
            (SELECT COUNT(*) FROM inventory_line WHERE inventory_id = i.id AND recount = 1 AND counted IS NULL) AS to_recount
     FROM inventory i JOIN store s ON s.id = i.store_id
     LEFT JOIN app_user u ON u.id = i.created_by LEFT JOIN app_user v ON v.id = i.validated_by";

fn with_scope(conn: &Connection, mut v: Value) -> Result<Value> {
    let scope = v["scope"].as_str().unwrap_or("full").to_string();
    v["scope_names"] = scope_label(conn, &scope, v["scope_data"].as_str())?;
    if let Some(o) = v.as_object_mut() {
        o.remove("scope_data");
    }
    Ok(v)
}

// see: the user may see the expected quantities (a blind count hides them from the counters).
pub fn list_inventories(conn: &Connection, store_id: i64, see: bool) -> Result<Vec<Value>> {
    let list = rows(conn, &format!("{INVENTORY_HEAD} WHERE i.store_id = ?1 ORDER BY i.id DESC LIMIT 300"), [store_id])?;
    let mut out = vec![];
    for v in list {
        let mut v = with_scope(conn, v)?;
        let id = v["id"].as_i64().unwrap_or(0);
        v["net_value"] = if v["state"] == "done" && (see || v["blind"] == 0) {
            json!(conn.query_row(
                "SELECT COALESCE(SUM(CAST(ROUND((il.counted - COALESCE(il.final_expected, il.expected))
                        * COALESCE(il.unit_cost, p.cost_price)) AS INTEGER)), 0)
                 FROM inventory_line il JOIN product p ON p.id = il.product_id WHERE il.inventory_id = ?1 AND il.counted IS NOT NULL",
                [id],
                |r| r.get::<_, i64>(0),
            )?)
        } else {
            Value::Null
        };
        out.push(v);
    }
    Ok(out)
}

pub fn get_inventory(conn: &Connection, store_id: i64, id: i64, see: bool) -> Result<Value> {
    let head = one(conn, &format!("{INVENTORY_HEAD} WHERE i.id = ?1 AND i.store_id = ?2"), params![id, store_id])?;
    let mut head = with_scope(conn, head)?;
    let done = head["state"] == "done";
    let see = see || head["blind"] == 0;
    head["see_expected"] = json!(see);
    let mut lines = rows(
        conn,
        "SELECT il.product_id, il.lot_id, il.by_lot, lot.code AS lot_code, lot.expiry, p.name, p.name_ar,
                (SELECT code FROM product_barcode b WHERE b.product_id = p.id ORDER BY qty, id LIMIT 1) AS barcode,
                COALESCE(il.shelf, ps.shelf) AS shelf, t.uom, t.by_weight, t.track_serials, il.expected AS snapshot, il.final_expected, il.counted,
                il.round, il.recount, COALESCE(il.unit_cost, p.cost_price) AS cost_price, COALESCE(il.sale_price, p.sale_price) AS sale_price,
                (SELECT COUNT(*) FROM inventory_count c WHERE c.inventory_id = il.inventory_id AND c.product_id = il.product_id
                   AND c.lot_id = il.lot_id AND c.round = il.round AND c.undone = 0) AS entries,
                (SELECT REPLACE(GROUP_CONCAT(DISTINCT u.name), ',', ', ') FROM inventory_count c JOIN app_user u ON u.id = c.user_id
                 WHERE c.inventory_id = il.inventory_id AND c.product_id = il.product_id AND c.lot_id = il.lot_id
                   AND c.round = il.round AND c.undone = 0) AS counted_by
         FROM inventory_line il JOIN product p ON p.id = il.product_id
         LEFT JOIN product_template t ON t.id = p.template_id LEFT JOIN lot ON lot.id = il.lot_id AND il.lot_id <> 0
         LEFT JOIN product_store ps ON ps.product_id = il.product_id AND ps.store_id = ?2
         WHERE il.inventory_id = ?1 ORDER BY COALESCE(il.shelf, ps.shelf) IS NULL, COALESCE(il.shelf, ps.shelf), p.name, lot.expiry",
        params![id, store_id],
    )?;
    let live = if done || head["state"] == "cancelled" { Default::default() } else { expected_now(conn, store_id, id)? };
    let (mut losses, mut gains, mut losses_sale, mut gains_sale) = (0i64, 0i64, 0i64, 0i64);
    for l in &mut lines {
        let key = (l["product_id"].as_i64().unwrap_or(0), l["lot_id"].as_i64().unwrap_or(0));
        let snapshot = l["snapshot"].as_f64().unwrap_or(0.0);
        let expected = if done || head["state"] == "cancelled" {
            l["final_expected"].as_f64().unwrap_or(snapshot)
        } else {
            live.get(&key).map_or(snapshot, |e| e.0)
        };
        let expected = (expected * 1000.0).round() / 1000.0;
        l["expected"] = json!(expected);
        l["moved"] = json!(((expected - snapshot) * 1000.0).round() / 1000.0);
        match l["counted"].as_f64() {
            Some(c) => {
                let gap = ((c - expected) * 1000.0).round() / 1000.0;
                let value = (gap * l["cost_price"].as_f64().unwrap_or(0.0)).round() as i64;
                let value_sale = (gap * l["sale_price"].as_f64().unwrap_or(0.0)).round() as i64;
                if value < 0 { losses += value } else { gains += value }
                if value_sale < 0 { losses_sale += value_sale } else { gains_sale += value_sale }
                l["gap"] = json!(gap);
                l["gap_value"] = json!(value);
                l["gap_sale"] = json!(value_sale);
            }
            None => {
                l["gap"] = Value::Null;
                l["gap_value"] = Value::Null;
                l["gap_sale"] = Value::Null;
            }
        }
        if let Some(o) = l.as_object_mut() {
            o.remove("final_expected");
            if !see {
                for k in ["snapshot", "expected", "moved", "gap", "gap_value", "gap_sale"] {
                    o.remove(k);
                }
            }
        }
    }
    head["lines"] = json!(lines);
    head["totals"] = if see {
        json!({ "losses": losses, "gains": gains, "net": losses + gains,
                "losses_sale": losses_sale, "gains_sale": gains_sale, "net_sale": losses_sale + gains_sale })
    } else {
        Value::Null
    };
    head["people"] = json!(rows(
        conn,
        "SELECT u.name, COUNT(*) AS entries, MIN(c.date) AS first, MAX(c.date) AS last,
                REPLACE(GROUP_CONCAT(DISTINCT c.device), ',', ', ') AS devices
         FROM inventory_count c LEFT JOIN app_user u ON u.id = c.user_id
         WHERE c.inventory_id = ?1 AND c.undone = 0 GROUP BY c.user_id ORDER BY MIN(c.id)",
        [id],
    )?);
    head["ended"] = rows(conn, "SELECT MAX(date) AS d FROM inventory_count WHERE inventory_id = ?1 AND undone = 0", [id])?
        .first()
        .map_or(Value::Null, |v| v["d"].clone());
    Ok(head)
}

// The entries of one line, newest first (who, when, which device and zone).
pub fn line_entries(conn: &Connection, store_id: i64, id: i64, product_id: i64, lot_id: i64) -> Result<Vec<Value>> {
    one(conn, "SELECT id FROM inventory WHERE id = ?1 AND store_id = ?2", params![id, store_id])?;
    rows(
        conn,
        "SELECT c.id, c.qty, c.mode, c.round, c.date, c.device, c.zone, c.undone, u.name AS user_name
         FROM inventory_count c LEFT JOIN app_user u ON u.id = c.user_id
         WHERE c.inventory_id = ?1 AND c.product_id = ?2 AND c.lot_id = ?3 ORDER BY c.id DESC",
        params![id, product_id, lot_id],
    )
}

// What the counting screen needs: progress, the user's last entries, the lines to count again, the zones.
pub fn count_screen(conn: &Connection, store_id: i64, id: i64, user_id: Option<i64>) -> Result<Value> {
    let mut head = one(conn, &format!("{INVENTORY_HEAD} WHERE i.id = ?1 AND i.store_id = ?2"), params![id, store_id])?;
    if let Some(o) = head.as_object_mut() {
        o.remove("scope_data");
    }
    head["mine"] = json!(rows(
        conn,
        "SELECT c.id, c.product_id, c.lot_id, lot.code AS lot_code, c.qty, c.mode, c.date, c.zone, c.undone, p.name, p.name_ar, t.uom
         FROM inventory_count c JOIN product p ON p.id = c.product_id LEFT JOIN product_template t ON t.id = p.template_id
         LEFT JOIN lot ON lot.id = c.lot_id AND c.lot_id <> 0
         WHERE c.inventory_id = ?1 AND c.user_id IS ?2 ORDER BY c.id DESC LIMIT 15",
        params![id, user_id],
    )?);
    head["recount"] = json!(rows(
        conn,
        "SELECT il.product_id, il.lot_id, lot.code AS lot_code, p.name, p.name_ar, il.shelf
         FROM inventory_line il JOIN product p ON p.id = il.product_id LEFT JOIN lot ON lot.id = il.lot_id AND il.lot_id <> 0
         WHERE il.inventory_id = ?1 AND il.recount = 1 AND il.counted IS NULL ORDER BY il.shelf, p.name",
        [id],
    )?);
    head["zones"] = json!(rows(
        conn,
        "SELECT shelf, COUNT(*) AS lines, SUM(counted IS NOT NULL) AS counted FROM inventory_line
         WHERE inventory_id = ?1 AND shelf IS NOT NULL GROUP BY shelf ORDER BY shelf",
        [id],
    )?);
    Ok(head)
}

// A scanned code, without counting it yet: the article, its lots in this inventory, and how it is counted.
pub fn count_lookup(conn: &Connection, store_id: i64, id: i64, code: &str) -> Result<Value> {
    one(conn, "SELECT id FROM inventory WHERE id = ?1 AND store_id = ?2", params![id, store_id])?;
    if let Some(scan) = crate::catalog::scan(conn, code)? {
        let mut out = json!(scan);
        count_product(conn, id, scan.product_id, &mut out)?;
        return Ok(out);
    }
    // A serial: the screen counts it with inventory_scan.
    let found = one(conn, "SELECT p.id AS product_id, p.name, p.name_ar, t.uom, s.code AS serial FROM serial s
                           JOIN product p ON p.id = s.product_id JOIN product_template t ON t.id = p.template_id
                           WHERE s.code = ?1", [crate::serial::clean_code(code).unwrap_or_default()]);
    let Ok(mut out) = found else { return user_err("unknown_code") };
    count_product(conn, id, out["product_id"].as_i64().unwrap_or(0), &mut out)?;
    Ok(out)
}

fn count_product(conn: &Connection, id: i64, product_id: i64, out: &mut Value) -> Result<()> {
    crate::catalog::check_stocked(conn, product_id)?;
    out["track_lots"] = json!(track_lots(conn, product_id)?);
    out["track_serials"] = json!(crate::serial::tracks(conn, product_id)?);
    out["lots"] = json!(rows(
        conn,
        "SELECT lot.id AS lot_id, lot.code, lot.expiry FROM lot WHERE lot.product_id = ?1
           AND (lot.id IN (SELECT lot_id FROM inventory_line WHERE inventory_id = ?2 AND product_id = ?1)
                OR lot.id IN (SELECT lot_id FROM stock_quant WHERE product_id = ?1 AND abs(qty) > 1e-9))
         ORDER BY lot.expiry IS NULL, lot.expiry, lot.id",
        params![product_id, id],
    )?);
    out["counted"] = json!(rows(
        conn,
        "SELECT lot_id, counted, recount FROM inventory_line WHERE inventory_id = ?1 AND product_id = ?2",
        params![id, product_id],
    )?);
    Ok(())
}

// Name or code search for the counting screen: no stock quantity in the answer (blind count).
pub fn count_find(conn: &Connection, query: &str) -> Result<Vec<Value>> {
    let q = query.trim();
    if q.chars().count() < 2 {
        return Ok(vec![]);
    }
    rows(
        conn,
        "SELECT p.id AS product_id, p.name, p.name_ar, t.uom, t.by_weight, t.track_lots,
                (SELECT code FROM product_barcode b WHERE b.product_id = p.id ORDER BY qty, id LIMIT 1) AS barcode
         FROM product p JOIN product_template t ON t.id = p.template_id
         WHERE p.active = 1 AND t.service = 0
           AND (p.name LIKE ?1 OR p.name_ar LIKE ?1 OR p.id IN (SELECT product_id FROM product_barcode WHERE code = ?2))
         ORDER BY p.name LIMIT 20",
        params![format!("%{q}%"), q],
    )
}

// ---------- shelves (zones) ----------

pub fn shelf_list(conn: &Connection, store_id: i64, query: &str, category_id: Option<i64>, zone: &str) -> Result<Vec<Value>> {
    let q = query.trim();
    let z = zone.trim();
    rows(
        conn,
        "WITH RECURSIVE cats(id) AS (SELECT ?4 UNION SELECT c.id FROM category c JOIN cats ON c.parent_id = cats.id)
         SELECT p.id AS product_id, p.name, p.name_ar, c.name AS category, c.name_ar AS category_ar, ps.shelf, ps.last_counted,
                (SELECT code FROM product_barcode b WHERE b.product_id = p.id ORDER BY qty, id LIMIT 1) AS barcode
         FROM product p JOIN product_template t ON t.id = p.template_id LEFT JOIN category c ON c.id = t.category_id
         LEFT JOIN product_store ps ON ps.product_id = p.id AND ps.store_id = ?1
         WHERE p.active = 1 AND t.service = 0
           AND (?2 = '' OR p.name LIKE ?3 OR p.name_ar LIKE ?3 OR p.id IN (SELECT product_id FROM product_barcode WHERE code = ?2))
           AND (?4 IS NULL OR t.category_id IN (SELECT id FROM cats))
           AND (?5 = '' OR (?5 = '-' AND ps.shelf IS NULL) OR ps.shelf = ?5 OR ps.shelf LIKE ?5 || '-%')
         ORDER BY ps.shelf IS NULL, ps.shelf, p.name LIMIT 1000",
        params![store_id, q, format!("%{q}%"), category_id, z],
    )
}

pub fn save_shelf(conn: &Connection, store_id: i64, product_ids: &[i64], shelf: &Option<String>) -> Result<usize> {
    let shelf = clean(shelf).map(|s| s.to_uppercase());
    if shelf.as_ref().is_some_and(|s| s.chars().count() > 20) {
        return user_err("shelf_too_long");
    }
    let tx = conn.unchecked_transaction()?;
    for p in product_ids {
        product_info(&tx, *p)?;
        tx.execute(
            "INSERT INTO product_store (product_id, store_id, shelf) VALUES (?1, ?2, ?3)
             ON CONFLICT (product_id, store_id) DO UPDATE SET shelf = excluded.shelf",
            params![p, store_id, shelf],
        )?;
    }
    tx.commit()?;
    Ok(product_ids.len())
}

// Aisles ("R3") and places ("R3-E2") used in the store, with their number of articles.
pub fn zones(conn: &Connection, store_id: i64) -> Result<Value> {
    let shelves = rows(
        conn,
        "SELECT shelf, COUNT(*) AS products FROM product_store WHERE store_id = ?1 AND shelf IS NOT NULL GROUP BY shelf ORDER BY shelf",
        [store_id],
    )?;
    let mut aisles: Vec<(String, i64)> = vec![];
    for s in &shelves {
        let shelf = s["shelf"].as_str().unwrap_or_default();
        let aisle = shelf.split('-').next().unwrap_or(shelf).to_string();
        let n = s["products"].as_i64().unwrap_or(0);
        match aisles.iter_mut().find(|a| a.0 == aisle) {
            Some(a) => a.1 += n,
            None => aisles.push((aisle, n)),
        }
    }
    Ok(json!({ "aisles": aisles.iter().map(|(a, n)| json!({ "zone": a, "products": n })).collect::<Vec<_>>(), "shelves": shelves }))
}

pub fn product_shelf(conn: &Connection, store_id: i64, product_id: i64) -> Result<Value> {
    Ok(rows(conn, "SELECT shelf, last_counted FROM product_store WHERE product_id = ?1 AND store_id = ?2", params![product_id, store_id])?
        .into_iter()
        .next()
        .unwrap_or(json!({ "shelf": null, "last_counted": null })))
}

// ---------- reorder ----------

pub fn save_reorder(conn: &Connection, store_id: i64, product_id: i64, min_qty: f64, max_qty: f64) -> Result<()> {
    if min_qty < 0.0 || max_qty < 0.0 || (max_qty > 0.0 && max_qty < min_qty) {
        return user_err("bad_minmax");
    }
    product_info(conn, product_id)?;
    crate::catalog::check_stocked(conn, product_id)?;
    if min_qty == 0.0 && max_qty == 0.0 {
        conn.execute("DELETE FROM reorder_rule WHERE product_id = ?1 AND store_id = ?2", params![product_id, store_id])?;
    } else {
        conn.execute(
            "INSERT INTO reorder_rule (product_id, store_id, min_qty, max_qty) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (product_id, store_id) DO UPDATE SET min_qty = excluded.min_qty, max_qty = excluded.max_qty",
            params![product_id, store_id, min_qty, max_qty],
        )?;
    }
    Ok(())
}

// Stock at or below min: suggest up to max (or min when no max is set). Nothing is ordered automatically.
pub fn to_order(conn: &Connection, store_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT * FROM (
            SELECT p.id AS product_id, p.name, p.name_ar,
                   (SELECT code FROM product_barcode b WHERE b.product_id = p.id ORDER BY qty, id LIMIT 1) AS barcode,
                   COALESCE((SELECT SUM(q.qty) FROM stock_quant q JOIN location l ON l.id = q.location_id
                             WHERE q.product_id = p.id AND l.store_id = r.store_id AND l.kind = 'internal'), 0) AS qty,
                   r.min_qty, r.max_qty, p.cost_price
            FROM reorder_rule r JOIN product p ON p.id = r.product_id JOIN product_template t ON t.id = p.template_id
            WHERE r.store_id = ?1 AND p.active = 1 AND t.service = 0)
         WHERE qty <= min_qty AND MAX(max_qty, min_qty) - qty > 0
         ORDER BY name",
        [store_id],
    )
    .map(|list| {
        list.into_iter()
            .map(|mut v| {
                let qty = v["qty"].as_f64().unwrap_or(0.0);
                let target = v["max_qty"].as_f64().unwrap_or(0.0).max(v["min_qty"].as_f64().unwrap_or(0.0));
                v["suggest"] = json!(target - qty);
                v
            })
            .collect()
    })
}

// ---------- valuation and history ----------

// qty × weighted average cost, per store; negative quantities count as zero.
pub fn valuation(conn: &Connection) -> Result<Value> {
    let stores = rows(
        conn,
        "SELECT s.id AS store_id, s.name,
                COUNT(x.product_id) AS products,
                COALESCE(CAST(ROUND(SUM(MAX(x.qty, 0) * p.cost_price)) AS INTEGER), 0) AS value
         FROM store s
         LEFT JOIN (SELECT l.store_id, q.product_id, SUM(q.qty) AS qty FROM stock_quant q JOIN location l ON l.id = q.location_id
                    WHERE l.kind = 'internal' GROUP BY l.store_id, q.product_id HAVING SUM(q.qty) > 0) x ON x.store_id = s.id
         LEFT JOIN product p ON p.id = x.product_id
         WHERE s.active = 1 GROUP BY s.id ORDER BY s.id",
        [],
    )?;
    let transit: i64 = conn.query_row(
        "SELECT COALESCE(CAST(ROUND(SUM(MAX(x.qty, 0) * p.cost_price)) AS INTEGER), 0)
         FROM (SELECT q.product_id, SUM(q.qty) AS qty FROM stock_quant q JOIN location l ON l.id = q.location_id
               WHERE l.kind = 'transit' GROUP BY q.product_id) x JOIN product p ON p.id = x.product_id",
        [],
        |r| r.get(0),
    )?;
    let total = stores.iter().map(|s| s["value"].as_i64().unwrap_or(0)).sum::<i64>() + transit;
    Ok(json!({ "stores": stores, "transit": transit, "total": total }))
}

// The moves of a product, newest first, with the balance after each one (one store, or all stores).
pub fn history(conn: &Connection, product_id: i64, store_id: Option<i64>) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT * FROM (
            SELECT m.id, m.date, l.name AS location, m.qty, m.unit_cost, m.reason, m.ref, lot.code AS lot_code,
                   u.name AS user_name, SUM(m.qty) OVER (ORDER BY m.id) AS balance
            FROM stock_move m JOIN location l ON l.id = m.location_id
            LEFT JOIN lot ON lot.id = m.lot_id LEFT JOIN app_user u ON u.id = m.user_id
            WHERE m.product_id = ?1 AND l.kind = 'internal' AND (?2 IS NULL OR l.store_id = ?2))
         ORDER BY id DESC LIMIT 500",
        params![product_id, store_id],
    )
}

// ---------- commands ----------

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    run(conn, ctx, cmd, args).transpose()
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    use crate::api::arg;
    let view = || require_any(ctx, &["stock.view"]);
    let store = || session_store(ctx.store_id);
    let user = Some(ctx.user_id);
    let id = || arg::<i64>(args, "id");
    Ok(Some(match cmd {
        "stock_stores" => {
            view()?;
            json!(rows(conn, "SELECT id, name FROM store WHERE active = 1 ORDER BY id", [])?)
        }
        "stock_categories" => {
            view()?;
            json!(rows(conn, "SELECT id, name, name_ar, parent_id FROM category WHERE active = 1 ORDER BY name", [])?)
        }
        "stock_levels" => {
            view()?;
            let store_id = arg::<Option<i64>>(args, "store_id")?.map_or_else(store, Ok)?;
            let filter = arg::<Option<String>>(args, "filter")?.unwrap_or_default();
            let season_id: Option<i64> = arg(args, "season_id")?;
            let mut list = stock_levels_in(conn, store_id, &arg::<Option<String>>(args, "query")?.unwrap_or_default(), &filter, &today(), season_id)?;
            let hidden = blind_products(conn, ctx, store_id)?;
            // A quantity filter would tell the hidden quantity: those articles leave the filtered list.
            if matches!(filter.as_str(), "negative" | "below_min") {
                list.retain(|v| v["product_id"].as_i64().is_none_or(|id| !hidden.contains(&id)));
            }
            hide_blind(&mut list, &hidden, "product_id", &["qty", "value"]);
            json!(list)
        }
        "stock_negative" => {
            view()?;
            json!(negative_stock(conn, store()?)?)
        }
        "stock_history" => {
            view()?;
            let (product_id, store_id) = (arg::<i64>(args, "product_id")?, arg::<Option<i64>>(args, "store_id")?);
            let mut list = history(conn, product_id, store_id)?;
            let hidden = match store_id.or(ctx.store_id) {
                Some(s) => blind_products(conn, ctx, s)?,
                None => Default::default(),
            };
            if hidden.contains(&product_id) {
                for v in list.iter_mut() {
                    v["balance"] = Value::Null;
                    v["blind"] = json!(true);
                }
            }
            json!(list)
        }
        "stock_valuation" => {
            require(conn, ctx, "report.stock", args)?;
            valuation(conn)?
        }

        "receipt_list" => {
            view()?;
            json!(list_receipts(conn, store()?)?)
        }
        "receipt_get" => {
            view()?;
            get_receipt(conn, store()?, id()?)?
        }
        "receipt_save" => {
            require(conn, ctx, "stock.receive", args)?;
            let input: ReceiptInput = arg(args, "receipt")?;
            let rid = save_receipt(conn, store()?, user, &input)?;
            ctx.audit(conn, "stock.receipt_save", rid,
                      json!({ "supplier_id": input.supplier_id, "supplier": input.supplier, "lines": input.lines.len() }))?;
            json!(rid)
        }
        "receipt_scan" => {
            require(conn, ctx, "stock.receive", args)?;
            let rid = id()?;
            let scan = receipt_scan(conn, store()?, rid, &arg::<String>(args, "code")?)?;
            ctx.audit(conn, "stock.receipt_scan", rid, json!({ "product_id": scan.product_id, "qty": scan.qty }))?;
            json!(scan)
        }
        "receipt_add" => {
            require(conn, ctx, "stock.receive", args)?;
            let rid = id()?;
            let product_id: i64 = arg(args, "product_id")?;
            receipt_add(conn, store()?, rid, product_id)?;
            ctx.audit(conn, "stock.receipt_scan", rid, json!({ "product_id": product_id, "qty": 1 }))?;
            Value::Null
        }
        "receipt_validate" => {
            require(conn, ctx, "stock.receive", args)?;
            let rid = id()?;
            draft_receipt(conn, store()?, rid)?;
            // The paper invoice says another amount: confirmed by the user, and allowed by the role or a manager.
            let gap = crate::purchase::check_invoice_gap(conn, ctx, rid, args)?;
            // A new sale price typed on a line needs the price right; paying at delivery needs purchase.pay.
            let prices = crate::purchase::receipt_price_changes(conn, rid)?;
            if !prices.is_empty() {
                require(conn, ctx, "product.price", args)?;
            }
            let pay: Option<crate::purchase::PaymentInput> = arg(args, "pay")?;
            if pay.is_some() {
                require(conn, ctx, "purchase.pay", args)?;
            }
            // The payment is checked before the stock moves, so a refused payment leaves the receipt in draft.
            let pay = match pay {
                Some(mut p) => {
                    p.supplier_id = conn
                        .query_row("SELECT supplier_id FROM receipt WHERE id = ?1", [rid], |r| r.get::<_, Option<i64>>(0))
                        .optional()?
                        .flatten()
                        .ok_or_else(|| Error::User("supplier_required".into()))?;
                    p.receipt_id = Some(rid);
                    crate::purchase::check_payment(&p)?;
                    // Cash taken from a till is a cash movement: its right, and a drawer that holds it, before anything moves.
                    if let Some(session) = p.session_id {
                        require(conn, ctx, "cash.movement", args)?;
                        if p.method != "cash" {
                            return user_err("bad_method");
                        }
                        let cash: Option<i64> = conn
                            .query_row(
                                &format!("SELECT {} FROM cash_session cs WHERE cs.id = ?1 AND cs.state = 'open' AND cs.store_id IS ?2",
                                         crate::purchase::DRAWER_CASH),
                                params![session, ctx.store_id],
                                |r| r.get(0),
                            )
                            .optional()?;
                        match cash {
                            None => return user_err("till_closed"),
                            Some(c) if c < p.amount => return user_err("not_enough_cash"),
                            _ => {}
                        }
                    }
                    Some(p)
                }
                None => None,
            };
            let total = validate_receipt(conn, store()?, user, rid)?;
            let payment = match pay {
                Some(p) => Some(crate::purchase::add_payment(conn, ctx.store_id, user, &p)?),
                None => None,
            };
            if let Some((gap, approver)) = gap {
                crate::auth::audit(conn, user, ctx.store_id, "purchase.invoice_gap", Some(rid.to_string()),
                                   json!({ "gap": gap, "total": total }), approver)?;
            }
            ctx.audit(conn, "stock.receipt_validate", rid, json!({ "total": total, "sale_prices": prices, "payment_id": payment }))?;
            json!(total)
        }
        "receipt_cancel" => {
            require(conn, ctx, "stock.receive", args)?;
            let rid = id()?;
            cancel_receipt(conn, store()?, rid)?;
            ctx.audit(conn, "stock.receipt_cancel", rid, Value::Null)?;
            Value::Null
        }
        "receipt_return" => {
            require(conn, ctx, "stock.receive", args)?;
            let rid = id()?;
            let lines: Vec<(i64, f64)> = arg::<Vec<Value>>(args, "lines")?
                .iter()
                .map(|l| (l["line_id"].as_i64().unwrap_or(0), l["qty"].as_f64().unwrap_or(0.0)))
                .collect();
            let serials = arg::<Option<Vec<String>>>(args, "serials")?.unwrap_or_default();
            supplier_return_serials(conn, store()?, user, rid, &lines, &serials)?;
            ctx.audit(conn, "stock.supplier_return", rid, json!({ "lines": lines, "serials": serials }))?;
            Value::Null
        }

        "stock_adjust" => {
            let approver = require(conn, ctx, "stock.adjust", args)?;
            let product_id: i64 = arg(args, "product_id")?;
            let qty: f64 = arg(args, "qty")?;
            let reason: String = arg::<Option<String>>(args, "reason")?.unwrap_or_default();
            let lot_id: Option<i64> = arg(args, "lot_id")?;
            let serials = arg::<Option<Vec<String>>>(args, "serials")?.unwrap_or_default();
            if crate::serial::tracks(conn, product_id)? {
                crate::serial::adjust(conn, store()?, user, product_id, qty, &reason, &serials)?;
            } else {
                adjust(conn, store()?, user, product_id, qty, &reason, lot_id)?;
            }
            crate::auth::audit(conn, user, ctx.store_id, "stock.adjust", Some(product_id.to_string()),
                               json!({ "qty": qty, "reason": reason, "lot_id": lot_id, "serials": serials }), approver)?;
            Value::Null
        }
        "adjustment_list" => {
            view()?;
            json!(list_adjustments(conn, store()?)?)
        }

        "lots_list" | "lots_alerts" => {
            view()?;
            let store_id = store()?;
            let mut list = if cmd == "lots_list" { store_lots(conn, store_id, &today())? } else { expiry_alerts(conn, store_id, &today())? };
            hide_blind(&mut list, &blind_products(conn, ctx, store_id)?, "product_id", &["qty"]);
            json!(list)
        }
        "lots_remove_expired" => {
            require(conn, ctx, "stock.adjust", args)?;
            let n = remove_expired(conn, store()?, user, &today())?;
            ctx.audit(conn, "stock.remove_expired", "", json!({ "lots": n }))?;
            json!(n)
        }

        "transfer_list" => {
            view()?;
            json!(list_transfers(conn, store()?)?)
        }
        "transfer_get" => {
            view()?;
            get_transfer(conn, store()?, id()?)?
        }
        "transfer_save" => {
            require(conn, ctx, "stock.transfer", args)?;
            let input: TransferInput = arg(args, "transfer")?;
            let tid = save_transfer(conn, store()?, user, &input)?;
            ctx.audit(conn, "stock.transfer_save", tid, json!({ "to_store_id": input.to_store_id, "lines": input.lines.len() }))?;
            json!(tid)
        }
        "transfer_send" => {
            require(conn, ctx, "stock.transfer", args)?;
            let tid = id()?;
            send_transfer(conn, store()?, user, tid)?;
            ctx.audit(conn, "stock.transfer_send", tid, Value::Null)?;
            Value::Null
        }
        "transfer_receive" => {
            require(conn, ctx, "stock.transfer", args)?;
            let tid = id()?;
            // The goods are received where they arrive: from the destination store, or by the admin.
            let (_, to, _) = transfer_state(conn, tid)?;
            if ctx.store_id != Some(to) && ctx.role_code.as_deref() != Some(crate::auth::ADMIN) {
                return user_err("transfer_receive_elsewhere");
            }
            receive_transfer(conn, user, tid)?;
            ctx.audit(conn, "stock.transfer_receive", tid, Value::Null)?;
            Value::Null
        }
        "transfer_cancel" => {
            require(conn, ctx, "stock.transfer", args)?;
            let tid = id()?;
            cancel_transfer(conn, store()?, tid)?;
            ctx.audit(conn, "stock.transfer_cancel", tid, Value::Null)?;
            Value::Null
        }

        "inventory_list" => {
            require_any(ctx, &["stock.view", "stock.count"])?;
            json!(list_inventories(conn, store()?, ctx.can("stock.inventory_validate"))?)
        }
        "inventory_get" => {
            require_any(ctx, &["stock.view", "stock.count"])?;
            get_inventory(conn, store()?, id()?, ctx.can("stock.inventory_validate"))?
        }
        "inventory_create" => {
            require(conn, ctx, "stock.inventory", args)?;
            // Old screens send a name and one category.
            let input: InventoryInput = match arg::<Option<InventoryInput>>(args, "inventory")? {
                Some(i) => i,
                None => {
                    let category_id: Option<i64> = arg(args, "category_id")?;
                    InventoryInput {
                        name: arg::<Option<String>>(args, "name")?.unwrap_or_default(),
                        scope: if category_id.is_some() { "categories" } else { "full" }.into(),
                        ids: category_id.into_iter().collect(),
                        ..Default::default()
                    }
                }
            };
            let iid = create_inventory(conn, store()?, user, &input)?;
            ctx.audit(conn, "stock.inventory_create", iid,
                      json!({ "scope": input.scope, "ids": input.ids, "zones": input.zones, "blind": input.blind }))?;
            json!(iid)
        }
        "inventory_rotating" => {
            require(conn, ctx, "stock.inventory", args)?;
            let ids = rotating_pick(conn, store()?, arg::<Option<i64>>(args, "n")?.unwrap_or(30),
                                    &arg::<Option<String>>(args, "by")?.unwrap_or_else(|| "oldest".into()))?;
            let mut out = vec![];
            for p in ids {
                out.extend(rows(conn, "SELECT p.id AS product_id, p.name, p.name_ar, ps.last_counted FROM product p
                                       LEFT JOIN product_store ps ON ps.product_id = p.id AND ps.store_id = ?2 WHERE p.id = ?1",
                                params![p, store()?])?);
            }
            json!(out)
        }
        "inventory_count" => {
            require(conn, ctx, "stock.count", args)?;
            let iid = id()?;
            let mut input = CountInput {
                product_id: arg(args, "product_id")?,
                qty: arg(args, "qty")?,
                mode: arg::<Option<String>>(args, "mode")?.or(Some("set".into())),
                lot_id: arg(args, "lot_id")?,
                lot_code: arg(args, "lot_code")?,
                expiry: arg(args, "expiry")?,
                device: arg(args, "device")?,
                zone: arg(args, "zone")?,
            };
            input.expiry = clean(&input.expiry);
            let out = count_entry(conn, store()?, iid, user, &input)?;
            ctx.audit(conn, "stock.inventory_count", iid,
                      json!({ "product_id": input.product_id, "lot_id": out["lot_id"], "qty": input.qty, "mode": input.mode }))?;
            out
        }
        "inventory_scan" => {
            require(conn, ctx, "stock.count", args)?;
            let iid = id()?;
            let scan = scan_inventory(conn, store()?, iid, user, &arg::<String>(args, "code")?, arg(args, "device")?, arg(args, "zone")?)?;
            ctx.audit(conn, "stock.inventory_count", iid, json!({ "product_id": scan.product_id, "add": scan.qty }))?;
            json!(scan)
        }
        "inventory_lookup" => {
            require(conn, ctx, "stock.count", args)?;
            count_lookup(conn, store()?, id()?, &arg::<String>(args, "code")?)?
        }
        "inventory_product" => {
            require(conn, ctx, "stock.count", args)?;
            let iid = id()?;
            one(conn, "SELECT id FROM inventory WHERE id = ?1 AND store_id = ?2", params![iid, store()?])?;
            let product_id: i64 = arg(args, "product_id")?;
            let mut out = one(conn, "SELECT p.id AS product_id, p.name, p.name_ar, t.uom, t.by_weight FROM product p
                                     JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1", [product_id])?;
            count_product(conn, iid, product_id, &mut out)?;
            out
        }
        "inventory_find" => {
            require(conn, ctx, "stock.count", args)?;
            json!(count_find(conn, &arg::<Option<String>>(args, "query")?.unwrap_or_default())?)
        }
        "inventory_screen" => {
            require(conn, ctx, "stock.count", args)?;
            count_screen(conn, store()?, id()?, user)?
        }
        "inventory_undo" => {
            require(conn, ctx, "stock.count", args)?;
            let iid = id()?;
            let out = undo_last(conn, store()?, iid, user)?;
            ctx.audit(conn, "stock.inventory_undo", iid, out.clone())?;
            out
        }
        "inventory_entries" => {
            require_any(ctx, &["stock.view", "stock.count"])?;
            json!(line_entries(conn, store()?, id()?, arg(args, "product_id")?, arg::<Option<i64>>(args, "lot_id")?.unwrap_or(0))?)
        }
        "inventory_recount" => {
            require(conn, ctx, "stock.inventory_validate", args)?;
            let iid = id()?;
            let lines: Vec<(i64, i64)> = arg::<Vec<Value>>(args, "lines")?
                .iter()
                .map(|l| (l["product_id"].as_i64().unwrap_or(0), l["lot_id"].as_i64().unwrap_or(0)))
                .collect();
            let n = request_recount(conn, store()?, iid, &lines)?;
            ctx.audit(conn, "stock.inventory_recount", iid, json!({ "lines": n }))?;
            json!(n)
        }
        "inventory_validate" => {
            require(conn, ctx, "stock.inventory_validate", args)?;
            let iid = id()?;
            let policy = arg::<Option<String>>(args, "not_counted")?.unwrap_or_else(|| "keep".into());
            let n = validate_inventory(conn, store()?, user, iid, &policy)?;
            ctx.audit(conn, "stock.inventory_validate", iid, json!({ "moves": n, "not_counted": policy }))?;
            json!(n)
        }
        "inventory_cancel" => {
            require(conn, ctx, "stock.inventory", args)?;
            let iid = id()?;
            cancel_inventory(conn, store()?, iid)?;
            ctx.audit(conn, "stock.inventory_cancel", iid, Value::Null)?;
            Value::Null
        }

        "stock_zones" => {
            require_any(ctx, &["stock.view", "stock.count"])?;
            zones(conn, store()?)?
        }
        "stock_brands" => {
            view()?;
            json!(rows(conn, "SELECT id, name, name_ar FROM brand ORDER BY name", [])?)
        }
        "shelf_list" => {
            view()?;
            json!(shelf_list(conn, store()?, &arg::<Option<String>>(args, "query")?.unwrap_or_default(), arg(args, "category_id")?,
                             &arg::<Option<String>>(args, "zone")?.unwrap_or_default())?)
        }
        "shelf_save" => {
            require_any(ctx, &["product.edit", "stock.adjust"])?;
            let ids: Vec<i64> = arg(args, "product_ids")?;
            let shelf: Option<String> = arg(args, "shelf")?;
            let n = save_shelf(conn, store()?, &ids, &shelf)?;
            ctx.audit(conn, "stock.shelf_save", ids.first().copied().unwrap_or(0), json!({ "products": ids, "shelf": shelf }))?;
            json!(n)
        }
        "product_shelf" => {
            require_any(ctx, &["stock.view", "product.edit"])?;
            product_shelf(conn, store()?, arg(args, "product_id")?)?
        }

        "reorder_save" => {
            require(conn, ctx, "stock.adjust", args)?;
            let product_id: i64 = arg(args, "product_id")?;
            let (min, max): (f64, f64) = (arg(args, "min_qty")?, arg(args, "max_qty")?);
            save_reorder(conn, store()?, product_id, min, max)?;
            ctx.audit(conn, "stock.reorder_save", product_id, json!({ "min_qty": min, "max_qty": max }))?;
            Value::Null
        }
        "reorder_list" => {
            view()?;
            let store_id = store()?;
            // Being on the list tells the quantity is low: articles under a blind count leave it, like the stock filters.
            let hidden = blind_products(conn, ctx, store_id)?;
            let mut list = to_order(conn, store_id)?;
            list.retain(|v| v["product_id"].as_i64().is_none_or(|id| !hidden.contains(&id)));
            json!(list)
        }
        _ => return run_more(conn, ctx, cmd, args),
    }))
}

// ---------- expiry markdowns, cutting / transformation ----------

// Expiry markdowns: a lot close to its date sold cheaper in one store; the till takes the lots FEFO, so the
// markdown applies to the units of that lot (see `markdown_line`). Cutting / transformation: inputs (a carcass,
// flour) become outputs (gigot, côtelettes, bread) whose cost is the inputs' cost spread by weight × coefficient.
pub const MIGRATION_3: &str = r#"
-- price: unit price (per kg for weighed articles) after the markdown; pct: the % typed, when typed as a %.
-- list_price: the price of the store when the markdown was set (shown struck out on the label).
CREATE TABLE lot_markdown (
    lot_id     INTEGER NOT NULL REFERENCES lot(id) ON DELETE CASCADE,
    store_id   INTEGER NOT NULL REFERENCES store(id),
    price      INTEGER NOT NULL CHECK (price > 0),
    pct        REAL,
    list_price INTEGER NOT NULL,
    created    TEXT NOT NULL,
    user_id    INTEGER REFERENCES app_user(id),
    PRIMARY KEY (lot_id, store_id)
);

-- Days before the expiry date from which a lot is listed for a markdown: per category (its sub-categories
-- follow), else the `markdown_days` setting. Fresh dairy gets 7 days, the rest 30.
CREATE TABLE category_markdown_days (
    category_id INTEGER PRIMARY KEY REFERENCES category(id) ON DELETE CASCADE,
    days        INTEGER NOT NULL CHECK (days BETWEEN 0 AND 3650)
);
INSERT OR IGNORE INTO setting (key, value) VALUES ('markdown_days', '30');
INSERT OR IGNORE INTO category_markdown_days (category_id, days)
    SELECT id, 7 FROM category
    WHERE lower(name) LIKE '%lait%' OR lower(name) LIKE '%yaourt%' OR lower(name) LIKE '%fromage%'
       OR lower(name) LIKE '%crèmerie%' OR lower(name) LIKE '%cremerie%' OR lower(name) LIKE '%produits frais%';
-- A dairy category created later gets the same 7 days.
CREATE TRIGGER category_dairy_markdown_days AFTER INSERT ON category
WHEN lower(NEW.name) LIKE '%lait%' OR lower(NEW.name) LIKE '%yaourt%' OR lower(NEW.name) LIKE '%fromage%'
  OR lower(NEW.name) LIKE '%crèmerie%' OR lower(NEW.name) LIKE '%cremerie%' OR lower(NEW.name) LIKE '%produits frais%'
BEGIN
    INSERT OR IGNORE INTO category_markdown_days (category_id, days) VALUES (NEW.id, 7);
END;

-- Templates ("Agneau entier"): the inputs with their usual quantity and weight, the outputs with their
-- usual yield (% of the input weight) and value coefficient (NULL: the sale price per kg).
CREATE TABLE transform_template (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL,
    note    TEXT,
    active  INTEGER NOT NULL DEFAULT 1,
    created TEXT NOT NULL
);
CREATE TABLE transform_template_line (
    id          INTEGER PRIMARY KEY,
    template_id INTEGER NOT NULL REFERENCES transform_template(id) ON DELETE CASCADE,
    kind        TEXT NOT NULL CHECK (kind IN ('in', 'out')),
    product_id  INTEGER NOT NULL REFERENCES product(id),
    qty         REAL NOT NULL DEFAULT 0,
    weight      REAL,
    yield_pct   REAL,
    coef        REAL
);

-- A cutting done: weights in kg; waste_weight = input weight - output weight (never below 0), taken out of
-- the inputs with the reason 'waste'. input_cost: what the inputs cost, all of it carried by the outputs.
CREATE TABLE transform (
    id            INTEGER PRIMARY KEY,
    store_id      INTEGER NOT NULL REFERENCES store(id),
    date          TEXT NOT NULL,
    user_id       INTEGER REFERENCES app_user(id),
    template_id   INTEGER REFERENCES transform_template(id),
    note          TEXT,
    input_weight  REAL NOT NULL,
    output_weight REAL NOT NULL,
    waste_weight  REAL NOT NULL,
    input_cost    INTEGER NOT NULL,
    waste_value   INTEGER NOT NULL
);
CREATE INDEX transform_store_idx ON transform(store_id, date);
-- in: waste_qty is the part of qty taken out as waste. out: unit_cost and total_cost are the cost given.
CREATE TABLE transform_line (
    id           INTEGER PRIMARY KEY,
    transform_id INTEGER NOT NULL REFERENCES transform(id),
    kind         TEXT NOT NULL CHECK (kind IN ('in', 'out')),
    product_id   INTEGER NOT NULL REFERENCES product(id),
    qty          REAL NOT NULL,
    weight       REAL NOT NULL,
    coef         REAL,
    unit_cost    INTEGER NOT NULL,
    total_cost   INTEGER NOT NULL,
    waste_qty    REAL NOT NULL DEFAULT 0,
    lot_id       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX transform_line_idx ON transform_line(transform_id);
"#;

pub const MARKDOWN_DAYS: i64 = 30;

fn markdown_days_global(conn: &Connection) -> Result<i64> {
    let v: Option<String> = conn.query_row("SELECT value FROM setting WHERE key = 'markdown_days'", [], |r| r.get(0)).optional()?;
    Ok(v.and_then(|v| v.parse().ok()).unwrap_or(MARKDOWN_DAYS))
}

// Days of each category: its own, else its nearest parent's, else the global setting.
fn markdown_days_by_category(conn: &Connection) -> Result<(i64, std::collections::HashMap<i64, i64>)> {
    let global = markdown_days_global(conn)?;
    let cats: Vec<(i64, Option<i64>, Option<i64>)> = conn
        .prepare("SELECT c.id, c.parent_id, d.days FROM category c LEFT JOIN category_markdown_days d ON d.category_id = c.id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let by_id: std::collections::HashMap<i64, (Option<i64>, Option<i64>)> = cats.iter().map(|(i, p, d)| (*i, (*p, *d))).collect();
    let mut out = std::collections::HashMap::new();
    for (id, _, _) in &cats {
        let (mut cur, mut days) = (Some(*id), None);
        for _ in 0..20 {
            let Some((parent, d)) = cur.and_then(|c| by_id.get(&c)) else { break };
            if d.is_some() {
                days = *d;
                break;
            }
            cur = *parent;
        }
        out.insert(*id, days.unwrap_or(global));
    }
    Ok((global, out))
}

pub fn markdown_settings(conn: &Connection) -> Result<Value> {
    Ok(json!({
        "days": markdown_days_global(conn)?,
        "categories": rows(conn, "SELECT c.id AS category_id, c.name, c.name_ar, c.parent_id, d.days FROM category c
                                 LEFT JOIN category_markdown_days d ON d.category_id = c.id WHERE c.active = 1 ORDER BY c.name", [])?,
    }))
}

// categories: (category_id, days); a category not listed follows its parent or the global setting.
pub fn save_markdown_settings(conn: &Connection, days: i64, categories: &[(i64, i64)]) -> Result<()> {
    if !(0..=3650).contains(&days) || categories.iter().any(|(_, d)| !(0..=3650).contains(d)) {
        return user_err("bad_days");
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute("INSERT INTO setting (key, value) VALUES ('markdown_days', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
               [days.to_string()])?;
    tx.execute("DELETE FROM category_markdown_days", [])?;
    for (c, d) in categories {
        tx.execute("INSERT INTO category_markdown_days (category_id, days) VALUES (?1, ?2)", params![c, d])?;
    }
    tx.commit()?;
    Ok(())
}

// Lots with stock in the store that expire within the days of their category (expired lots are not sold:
// see the Lots tab), with the price of the store and the markdown set. A markdown whose lot is sold out ends.
pub fn markdown_list(conn: &Connection, store_id: i64, day: &str) -> Result<Vec<Value>> {
    conn.execute(
        "DELETE FROM lot_markdown WHERE store_id = ?1 AND COALESCE((SELECT SUM(q.qty) FROM stock_quant q JOIN location l ON l.id = q.location_id
             WHERE q.lot_id = lot_markdown.lot_id AND l.store_id = ?1 AND l.kind = 'internal'), 0) <= 0",
        [store_id],
    )?;
    let (global, days) = markdown_days_by_category(conn)?;
    let list = rows(
        conn,
        "SELECT lot.id AS lot_id, lot.product_id, p.name, p.name_ar, lot.code, lot.expiry, SUM(q.qty) AS qty,
                CAST(julianday(lot.expiry) - julianday(?2) AS INTEGER) AS days_left, t.category_id, c.name AS category,
                c.name_ar AS category_ar, t.uom, t.by_weight, p.cost_price, p.sale_price,
                md.price AS markdown_price, md.pct AS markdown_pct, md.created AS markdown_date
         FROM stock_quant q JOIN location l ON l.id = q.location_id
         JOIN lot ON lot.id = q.lot_id JOIN product p ON p.id = lot.product_id
         LEFT JOIN product_template t ON t.id = p.template_id LEFT JOIN category c ON c.id = t.category_id
         LEFT JOIN lot_markdown md ON md.lot_id = lot.id AND md.store_id = ?1
         WHERE l.store_id = ?1 AND l.kind = 'internal' AND lot.expiry IS NOT NULL AND lot.expiry >= ?2
         GROUP BY lot.id HAVING SUM(q.qty) > 0
         ORDER BY lot.expiry, p.name",
        params![store_id, day],
    )?;
    let mut out = vec![];
    for mut v in list {
        let window = v["category_id"].as_i64().and_then(|c| days.get(&c).copied()).unwrap_or(global);
        if v["days_left"].as_i64().unwrap_or(i64::MAX) > window && v["markdown_price"].is_null() {
            continue;
        }
        v["window"] = json!(window);
        v["list_price"] = json!(crate::catalog::price_for(conn, v["product_id"].as_i64().unwrap_or(0), Some(store_id), None, 1.0)?);
        out.push(v);
    }
    Ok(out)
}

fn lot_in_store(conn: &Connection, store_id: i64, lot_id: i64) -> Result<(i64, f64)> {
    let (product_id, qty): (Option<i64>, f64) = conn.query_row(
        "SELECT (SELECT product_id FROM lot WHERE id = ?1), COALESCE((SELECT SUM(q.qty) FROM stock_quant q JOIN location l ON l.id = q.location_id
             WHERE q.lot_id = ?1 AND l.store_id = ?2 AND l.kind = 'internal'), 0)",
        params![lot_id, store_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    match product_id {
        None => user_err("unknown_lot"),
        Some(_) if qty <= 0.0 => user_err("lot_not_in_stock"),
        Some(p) => Ok((p, qty)),
    }
}

// The markdown of a lot: a new unit price, or a % off the price of the store. Gives back the new price.
pub fn set_markdown(conn: &Connection, store_id: i64, user_id: Option<i64>, lot_id: i64, price: Option<i64>, pct: Option<f64>) -> Result<i64> {
    let (product_id, _) = lot_in_store(conn, store_id, lot_id)?;
    let list = crate::catalog::price_for(conn, product_id, Some(store_id), None, 1.0)?;
    let new = match (price, pct) {
        (_, Some(p)) if p > 0.0 && p < 100.0 => (list as f64 * (1.0 - p / 100.0)).round() as i64,
        (_, Some(_)) => return user_err("bad_markdown"),
        (Some(p), None) => p,
        (None, None) => return user_err("bad_markdown"),
    };
    if new <= 0 || new >= list {
        return user_err("bad_markdown");
    }
    conn.execute(
        "INSERT INTO lot_markdown (lot_id, store_id, price, pct, list_price, created, user_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (lot_id, store_id) DO UPDATE SET price = excluded.price, pct = excluded.pct, list_price = excluded.list_price,
             created = excluded.created, user_id = excluded.user_id",
        params![lot_id, store_id, new, pct, list, now(), user_id],
    )?;
    Ok(new)
}

pub fn clear_markdown(conn: &Connection, store_id: i64, lot_id: i64) -> Result<()> {
    if conn.execute("DELETE FROM lot_markdown WHERE lot_id = ?1 AND store_id = ?2", params![lot_id, store_id])? == 0 {
        return user_err("not_found");
    }
    Ok(())
}

// Price side of the till: the units of a line come out of the lots FEFO (like the stock moves of the sale), and
// the units of a marked-down lot take its markdown price (never above `list_price`, which may be a customer's).
// None when no unit of the line is marked down. Some((unit_price, gross)): gross is the exact line amount.
pub fn markdown_line(conn: &Connection, product_id: i64, store_id: i64, qty: f64, list_price: i64) -> Result<Option<(i64, i64)>> {
    let any: bool = conn
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM lot_markdown m JOIN lot ON lot.id = m.lot_id WHERE lot.product_id = ?1 AND m.store_id = ?2)")?
        .query_row(params![product_id, store_id], |r| r.get(0))?;
    if !any || qty <= 0.0 {
        return Ok(None);
    }
    let mut gross = 0.0;
    let mut marked = false;
    for (lot, q) in fefo_lots(conn, product_id, store_id, qty)? {
        let price: Option<i64> = conn
            .prepare_cached("SELECT price FROM lot_markdown WHERE lot_id = ?1 AND store_id = ?2")?
            .query_row(params![lot, store_id], |r| r.get(0))
            .optional()?;
        let p = match price {
            Some(p) if p < list_price => {
                marked = true;
                p
            }
            _ => list_price,
        };
        gross += q * p as f64;
    }
    if !marked {
        return Ok(None);
    }
    let gross = gross.round() as i64;
    Ok(Some(((gross as f64 / qty).round() as i64, gross)))
}

// The shelf label of each marked-down lot: the label of the article (sheet.rs) at the markdown price, the
// store price struck out, the expiry date and the lot in the small text.
pub fn markdown_labels(conn: &Connection, store_id: i64, lot_ids: &[i64]) -> Result<Vec<Value>> {
    let mut out = vec![];
    for lot in lot_ids {
        let md: Option<(i64, i64, String, Option<String>, Option<f64>)> = conn
            .query_row(
                "SELECT lot.product_id, m.price, lot.code, lot.expiry, m.pct FROM lot_markdown m JOIN lot ON lot.id = m.lot_id
                 WHERE m.lot_id = ?1 AND m.store_id = ?2",
                params![lot, store_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let Some((product_id, price, code, expiry, pct)) = md else { continue };
        let Some(mut v) = crate::sheet::label_data(conn, store_id, &[product_id])?.into_iter().next() else { continue };
        let list = v["price"].as_i64().unwrap_or(price);
        v["sale_price"] = json!(list.max(price));
        v["price"] = json!(price);
        v["lot_id"] = json!(lot);
        v["lot_code"] = json!(code);
        v["expiry"] = json!(expiry);
        v["markdown_pct"] = json!(pct);
        out.push(v);
    }
    Ok(out)
}

// ---------- cutting / transformation ----------

#[derive(Deserialize, Clone, Default)]
pub struct TransformLineInput {
    pub product_id: i64,
    pub qty: f64,
    // kg; an article sold by kg weighs its quantity, others (1 carcass) need it.
    #[serde(default)]
    pub weight: Option<f64>,
    // Outputs: value coefficient (default: sale price per kg). Inputs: ignored.
    #[serde(default)]
    pub coef: Option<f64>,
    // Outputs kept by lot: the expiry of the new lot.
    #[serde(default)]
    pub expiry: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct TransformInput {
    #[serde(default)]
    pub template_id: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
    pub inputs: Vec<TransformLineInput>,
    pub outputs: Vec<TransformLineInput>,
}

struct PlanLine {
    product_id: i64,
    name: String,
    name_ar: Option<String>,
    uom: String,
    qty: f64,
    weight: f64,
    coef: f64,
    // in: cost price; out: cost given.
    unit_cost: i64,
    total_cost: i64,
    waste_qty: f64,
    expiry: Option<String>,
}

struct Plan {
    inputs: Vec<PlanLine>,
    outputs: Vec<PlanLine>,
    input_weight: f64,
    output_weight: f64,
    waste_weight: f64,
    input_cost: i64,
    waste_value: i64,
}

fn plan_line(conn: &Connection, l: &TransformLineInput) -> Result<PlanLine> {
    if !(l.qty > 0.0 && l.qty.is_finite()) {
        return user_err("bad_qty");
    }
    let (name, name_ar, uom, cost, sale): (String, Option<String>, String, i64, i64) = conn
        .query_row(
            "SELECT p.name, p.name_ar, COALESCE(t.uom, 'unit'), p.cost_price, p.sale_price FROM product p
             LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1 AND p.active = 1",
            [l.product_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| Error::User("unknown_product".into()))?;
    let weight = if uom == "kg" {
        l.qty
    } else {
        match l.weight {
            Some(w) if w > 0.0 && w.is_finite() => w,
            _ => return user_err(format!("weight_required:{name}")),
        }
    };
    if l.coef.is_some_and(|c| !(c >= 0.0 && c.is_finite())) {
        return user_err("bad_coef");
    }
    check_date(&l.expiry)?;
    // The sale price of one kg: what one kg of this output is worth next to the others.
    let coef = l.coef.unwrap_or(sale as f64 * l.qty / weight / 100.0);
    Ok(PlanLine { product_id: l.product_id, name, name_ar, uom, qty: l.qty, weight, coef, unit_cost: cost, total_cost: 0, waste_qty: 0.0,
                  expiry: clean(&l.expiry) })
}

fn plan_transform(conn: &Connection, input: &TransformInput) -> Result<Plan> {
    if input.inputs.is_empty() || input.outputs.is_empty() {
        return user_err("transform_empty");
    }
    let ins: Vec<i64> = input.inputs.iter().map(|l| l.product_id).collect();
    if input.outputs.iter().any(|l| ins.contains(&l.product_id)) {
        return user_err("transform_same_product");
    }
    let mut inputs = input.inputs.iter().map(|l| plan_line(conn, l)).collect::<Result<Vec<_>>>()?;
    let mut outputs = input.outputs.iter().map(|l| plan_line(conn, l)).collect::<Result<Vec<_>>>()?;
    for l in inputs.iter_mut() {
        l.total_cost = (l.qty * l.unit_cost as f64).round() as i64;
    }
    let input_cost: i64 = inputs.iter().map(|l| l.total_cost).sum();
    let input_weight: f64 = inputs.iter().map(|l| l.weight).sum();
    let output_weight: f64 = outputs.iter().map(|l| l.weight).sum();
    let waste_weight = ((input_weight - output_weight) * 1000.0).round().max(0.0) / 1000.0;
    // The waste comes out of each input by its weight.
    let mut waste_value = 0;
    for l in inputs.iter_mut() {
        l.waste_qty = l.qty * waste_weight / input_weight;
        waste_value += (l.waste_qty * l.unit_cost as f64).round() as i64;
    }
    // The whole cost of the inputs goes to the outputs, by weight × coefficient (by weight alone when all are 0).
    let values: Vec<f64> = outputs.iter().map(|l| l.weight * l.coef).collect();
    let total: f64 = values.iter().sum();
    let (values, total) = if total > 0.0 { (values, total) } else { (outputs.iter().map(|l| l.weight).collect(), output_weight) };
    let mut given = 0;
    for (l, v) in outputs.iter_mut().zip(&values) {
        l.total_cost = (input_cost as f64 * v / total).round() as i64;
        given += l.total_cost;
    }
    // Rounding: what is left goes to the output worth the most, so the outputs carry exactly the inputs' cost.
    if let Some(i) = values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i) {
        outputs[i].total_cost += input_cost - given;
    }
    for l in outputs.iter_mut() {
        l.unit_cost = (l.total_cost as f64 / l.qty).round() as i64;
    }
    Ok(Plan { inputs, outputs, input_weight, output_weight, waste_weight, input_cost, waste_value })
}

fn plan_json(p: &Plan) -> Value {
    let line = |l: &PlanLine| {
        json!({ "product_id": l.product_id, "name": l.name, "name_ar": l.name_ar, "uom": l.uom, "qty": l.qty, "weight": l.weight,
                "coef": l.coef, "unit_cost": l.unit_cost, "total_cost": l.total_cost, "waste_qty": l.waste_qty,
                "share": l.weight / p.input_weight * 100.0 })
    };
    json!({
        "inputs": p.inputs.iter().map(line).collect::<Vec<_>>(),
        "outputs": p.outputs.iter().map(line).collect::<Vec<_>>(),
        "input_weight": p.input_weight, "output_weight": p.output_weight, "waste_weight": p.waste_weight,
        "yield_pct": p.output_weight / p.input_weight * 100.0, "input_cost": p.input_cost, "waste_value": p.waste_value,
    })
}

pub fn preview_transform(conn: &Connection, input: &TransformInput) -> Result<Value> {
    Ok(plan_json(&plan_transform(conn, input)?))
}

// One step: the inputs leave the store ('transform', and 'waste' for the waste), the outputs come in at their
// share of the cost (weighted average cost, like a receipt). Gives back the id of the document.
pub fn validate_transform(conn: &Connection, store_id: i64, user_id: Option<i64>, input: &TransformInput) -> Result<i64> {
    let plan = plan_transform(conn, input)?;
    if let Some(t) = input.template_id {
        one(conn, "SELECT id FROM transform_template WHERE id = ?1", [t])?;
    }
    let location = store_location(conn, store_id)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO transform (store_id, date, user_id, template_id, note, input_weight, output_weight, waste_weight, input_cost, waste_value)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![store_id, now(), user_id, input.template_id, clean(&input.note), plan.input_weight, plan.output_weight,
                plan.waste_weight, plan.input_cost, plan.waste_value],
    )?;
    let id = tx.last_insert_rowid();
    let reference = Some(format!("transform:{id}"));
    for l in &plan.inputs {
        let used = l.qty - l.waste_qty;
        if used > 1e-9 {
            move_out_or_in(&tx, store_id, location, l.product_id, -used, None, "transform", reference.clone(), user_id)?;
        }
        if l.waste_qty > 1e-9 {
            move_out_or_in(&tx, store_id, location, l.product_id, -l.waste_qty, None, "waste", reference.clone(), user_id)?;
        }
        tx.execute(
            "INSERT INTO transform_line (transform_id, kind, product_id, qty, weight, unit_cost, total_cost, waste_qty)
             VALUES (?1, 'in', ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, l.product_id, l.qty, l.weight, l.unit_cost, l.total_cost, l.waste_qty],
        )?;
    }
    for l in &plan.outputs {
        let (_, tracked) = product_info(&tx, l.product_id)?;
        let lot_id = if tracked { lot_for(&tx, l.product_id, &format!("T{id}"), &l.expiry)? } else { 0 };
        let (stock, old_cost): (f64, i64) =
            tx.query_row("SELECT stock_qty, cost_price FROM product WHERE id = ?1", [l.product_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let base = stock.max(0.0);
        let new_cost = ((base * old_cost as f64 + l.qty * l.unit_cost as f64) / (base + l.qty)).round() as i64;
        tx.execute("UPDATE product SET cost_price = ?1 WHERE id = ?2", params![new_cost, l.product_id])?;
        let mut m = Move::new(l.product_id, location, l.qty, "transform");
        m.lot_id = lot_id;
        m.unit_cost = Some(l.unit_cost);
        m.reference = reference.clone();
        m.user_id = user_id;
        add_move(&tx, &m)?;
        tx.execute(
            "INSERT INTO transform_line (transform_id, kind, product_id, qty, weight, coef, unit_cost, total_cost, lot_id)
             VALUES (?1, 'out', ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, l.product_id, l.qty, l.weight, l.coef, l.unit_cost, l.total_cost, lot_id],
        )?;
    }
    tx.commit()?;
    Ok(id)
}

pub fn list_transforms(conn: &Connection, store_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT t.id, t.date, t.input_weight, t.output_weight, t.waste_weight, t.input_cost, t.waste_value, t.note,
                tt.name AS template, u.name AS user_name,
                (SELECT group_concat(p.name, ', ') FROM transform_line l JOIN product p ON p.id = l.product_id
                 WHERE l.transform_id = t.id AND l.kind = 'in') AS inputs,
                (SELECT COUNT(*) FROM transform_line l WHERE l.transform_id = t.id AND l.kind = 'out') AS outputs
         FROM transform t LEFT JOIN transform_template tt ON tt.id = t.template_id LEFT JOIN app_user u ON u.id = t.user_id
         WHERE t.store_id = ?1 ORDER BY t.id DESC LIMIT 300",
        [store_id],
    )
}

pub fn get_transform(conn: &Connection, store_id: i64, id: i64) -> Result<Value> {
    let mut head = one(
        conn,
        "SELECT t.*, tt.name AS template, u.name AS user_name FROM transform t
         LEFT JOIN transform_template tt ON tt.id = t.template_id LEFT JOIN app_user u ON u.id = t.user_id
         WHERE t.id = ?1 AND t.store_id = ?2",
        params![id, store_id],
    )?;
    head["lines"] = json!(rows(
        conn,
        "SELECT l.kind, l.product_id, p.name, p.name_ar, t.uom, l.qty, l.weight, l.coef, l.unit_cost, l.total_cost, l.waste_qty,
                lot.code AS lot_code, lot.expiry
         FROM transform_line l JOIN product p ON p.id = l.product_id LEFT JOIN product_template t ON t.id = p.template_id
         LEFT JOIN lot ON lot.id = l.lot_id WHERE l.transform_id = ?1 ORDER BY l.kind, l.id",
        [id],
    )?);
    Ok(head)
}

#[derive(Deserialize)]
pub struct TemplateLineInput {
    pub kind: String,
    pub product_id: i64,
    #[serde(default)]
    pub qty: f64,
    #[serde(default)]
    pub weight: Option<f64>,
    #[serde(default)]
    pub yield_pct: Option<f64>,
    #[serde(default)]
    pub coef: Option<f64>,
}

#[derive(Deserialize)]
pub struct TemplateInput {
    pub id: Option<i64>,
    pub name: String,
    #[serde(default)]
    pub note: Option<String>,
    pub lines: Vec<TemplateLineInput>,
}

pub fn save_template(conn: &Connection, t: &TemplateInput) -> Result<i64> {
    let name = t.name.trim();
    if name.is_empty() {
        return user_err("name_required");
    }
    if !t.lines.iter().any(|l| l.kind == "in") || !t.lines.iter().any(|l| l.kind == "out") {
        return user_err("transform_empty");
    }
    for l in &t.lines {
        let bad = |v: Option<f64>, max: f64| v.is_some_and(|v| !(v >= 0.0 && v <= max));
        if !["in", "out"].contains(&l.kind.as_str()) || !(l.qty >= 0.0 && l.qty.is_finite())
            || bad(l.weight, 100_000.0) || bad(l.yield_pct, 1000.0) || bad(l.coef, 1e9) {
            return user_err("bad_template_line");
        }
        product_info(conn, l.product_id)?;
    }
    let tx = conn.unchecked_transaction()?;
    let id = match t.id {
        Some(id) => {
            if tx.execute("UPDATE transform_template SET name = ?1, note = ?2 WHERE id = ?3 AND active = 1", params![name, clean(&t.note), id])? == 0 {
                return user_err("not_found");
            }
            tx.execute("DELETE FROM transform_template_line WHERE template_id = ?1", [id])?;
            id
        }
        None => {
            tx.execute("INSERT INTO transform_template (name, note, created) VALUES (?1, ?2, ?3)", params![name, clean(&t.note), now()])?;
            tx.last_insert_rowid()
        }
    };
    for l in &t.lines {
        tx.execute(
            "INSERT INTO transform_template_line (template_id, kind, product_id, qty, weight, yield_pct, coef) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, l.kind, l.product_id, l.qty, l.weight, l.yield_pct, l.coef],
        )?;
    }
    tx.commit()?;
    Ok(id)
}

pub fn list_templates(conn: &Connection) -> Result<Vec<Value>> {
    let mut list = rows(conn, "SELECT id, name, note FROM transform_template WHERE active = 1 ORDER BY name", [])?;
    for t in list.iter_mut() {
        t["lines"] = json!(rows(
            conn,
            "SELECT l.kind, l.product_id, p.name, p.name_ar, tp.uom, p.sale_price, COALESCE(tp.track_lots, 0) AS track_lots, l.qty, l.weight, l.yield_pct, l.coef
             FROM transform_template_line l JOIN product p ON p.id = l.product_id LEFT JOIN product_template tp ON tp.id = p.template_id
             WHERE l.template_id = ?1 ORDER BY l.kind, l.id",
            [t["id"].as_i64().unwrap_or(0)],
        )?);
    }
    Ok(list)
}

pub fn delete_template(conn: &Connection, id: i64) -> Result<()> {
    if conn.execute("UPDATE transform_template SET active = 0 WHERE id = ?1 AND active = 1", [id])? == 0 {
        return user_err("not_found");
    }
    Ok(())
}

// Commands of this section; `run` hands over what it does not know.
fn run_more(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    use crate::api::arg;
    let store = || session_store(ctx.store_id);
    let user = Some(ctx.user_id);
    Ok(Some(match cmd {
        "markdown_list" => {
            require_any(ctx, &["stock.view"])?;
            let store_id = store()?;
            let mut list = markdown_list(conn, store_id, &today())?;
            hide_blind(&mut list, &blind_products(conn, ctx, store_id)?, "product_id", &["qty"]);
            json!(list)
        }
        "markdown_set" => {
            require(conn, ctx, "product.price", args)?;
            let lot_id: i64 = arg(args, "lot_id")?;
            let (price, pct): (Option<i64>, Option<f64>) = (arg(args, "price")?, arg(args, "pct")?);
            let new = set_markdown(conn, store()?, user, lot_id, price, pct)?;
            ctx.audit(conn, "stock.markdown_set", lot_id, json!({ "price": new, "pct": pct }))?;
            json!(new)
        }
        "markdown_clear" => {
            require(conn, ctx, "product.price", args)?;
            let lot_id: i64 = arg(args, "lot_id")?;
            clear_markdown(conn, store()?, lot_id)?;
            ctx.audit(conn, "stock.markdown_clear", lot_id, Value::Null)?;
            Value::Null
        }
        "markdown_labels" => {
            require_any(ctx, &["stock.view", "product.labels"])?;
            json!(markdown_labels(conn, store()?, &arg::<Vec<i64>>(args, "lot_ids")?)?)
        }
        "markdown_settings" => {
            require_any(ctx, &["stock.view"])?;
            markdown_settings(conn)?
        }
        "markdown_settings_save" => {
            require(conn, ctx, "product.price", args)?;
            let days: i64 = arg(args, "days")?;
            let cats: Vec<(i64, i64)> = arg::<Vec<Value>>(args, "categories")?
                .iter()
                .filter_map(|c| Some((c["category_id"].as_i64()?, c["days"].as_i64()?)))
                .collect();
            save_markdown_settings(conn, days, &cats)?;
            ctx.audit(conn, "stock.markdown_settings", "", json!({ "days": days, "categories": cats }))?;
            Value::Null
        }

        "transform_templates" => {
            require_any(ctx, &["stock.view"])?;
            json!(list_templates(conn)?)
        }
        "transform_template_save" => {
            require(conn, ctx, "stock.adjust", args)?;
            let t: TemplateInput = arg(args, "template")?;
            let id = save_template(conn, &t)?;
            ctx.audit(conn, "stock.transform_template_save", id, json!({ "name": t.name, "lines": t.lines.len() }))?;
            json!(id)
        }
        "transform_template_delete" => {
            require(conn, ctx, "stock.adjust", args)?;
            let id: i64 = arg(args, "id")?;
            delete_template(conn, id)?;
            ctx.audit(conn, "stock.transform_template_delete", id, Value::Null)?;
            Value::Null
        }
        "transform_preview" => {
            require(conn, ctx, "stock.adjust", args)?;
            preview_transform(conn, &arg::<TransformInput>(args, "transform")?)?
        }
        "transform_validate" => {
            require(conn, ctx, "stock.adjust", args)?;
            let input: TransformInput = arg(args, "transform")?;
            let id = validate_transform(conn, store()?, user, &input)?;
            let t = get_transform(conn, store()?, id)?;
            ctx.audit(conn, "stock.transform", id, json!({
                "template_id": input.template_id, "input_weight": t["input_weight"], "output_weight": t["output_weight"],
                "waste_weight": t["waste_weight"], "input_cost": t["input_cost"],
                "inputs": input.inputs.iter().map(|l| json!([l.product_id, l.qty])).collect::<Vec<_>>(),
                "outputs": input.outputs.iter().map(|l| json!([l.product_id, l.qty])).collect::<Vec<_>>(),
            }))?;
            json!(id)
        }
        "transform_list" => {
            require_any(ctx, &["stock.view"])?;
            json!(list_transforms(conn, store()?)?)
        }
        "transform_get" => {
            require_any(ctx, &["stock.view"])?;
            get_transform(conn, store()?, arg(args, "id")?)?
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{save_product, Product};

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute("INSERT INTO store (name) VALUES ('A'), ('B')", []).unwrap();
        conn
    }

    fn product(conn: &Connection, name: &str, barcode: &str, cost: i64, stock: f64) -> i64 {
        save_product(conn, &Product {
            id: None, name: name.into(), name_ar: None, barcode: Some(barcode.into()), sale_price: cost * 2,
            cost_price: cost, tva_rate: 19, stock_qty: stock, min_qty: 0.0,
        }, Some(1), None)
        .unwrap()
    }

    fn tracked(conn: &Connection, id: i64) {
        conn.execute("UPDATE product_template SET track_lots = 1 WHERE id = (SELECT template_id FROM product WHERE id = ?1)", [id]).unwrap();
    }

    fn cost(conn: &Connection, id: i64) -> i64 {
        conn.query_row("SELECT cost_price FROM product WHERE id = ?1", [id], |r| r.get(0)).unwrap()
    }

    fn line(product_id: i64, qty: f64, unit_cost: i64, lot: Option<&str>, expiry: Option<&str>) -> ReceiptLineInput {
        ReceiptLineInput { product_id, qty, unit_cost, lot_code: lot.map(Into::into), expiry: expiry.map(Into::into), tva_rate: Some(0), ..Default::default() }
    }

    fn receive(conn: &Connection, store: i64, lines: Vec<ReceiptLineInput>) -> i64 {
        let id = save_receipt(conn, store, None, &ReceiptInput { supplier: Some("Sarl X".into()), lines, ..Default::default() }).unwrap();
        validate_receipt(conn, store, None, id).unwrap();
        id
    }

    fn user_code<T: std::fmt::Debug>(r: Result<T>) -> String {
        match r {
            Err(Error::User(c)) => c,
            other => panic!("expected a user error, got {other:?}"),
        }
    }

    #[test]
    fn receipt_moves_stock_and_weighted_average_cost() {
        let conn = mem();
        let p = product(&conn, "Lait", "111", 100, 10.0);
        let id = save_receipt(&conn, 1, None, &ReceiptInput { lines: vec![line(p, 10.0, 200, None, None)], ..Default::default() }).unwrap();
        assert_eq!(qty_in_store(&conn, p, 1).unwrap(), 10.0, "a draft moves nothing");
        assert_eq!(validate_receipt(&conn, 1, None, id).unwrap(), 2000);
        assert_eq!(qty_in_store(&conn, p, 1).unwrap(), 20.0);
        assert_eq!(cost(&conn, p), 150);
        assert_eq!(user_code(validate_receipt(&conn, 1, None, id)), "not_draft");

        // A negative stock counts as zero in the average.
        adjust(&conn, 1, None, p, -25.0, "correction", None).unwrap();
        receive(&conn, 1, vec![line(p, 5.0, 300, None, None)]);
        assert_eq!(cost(&conn, p), 300);

        // Supplier return: never more than received on that receipt.
        let r = get_receipt(&conn, 1, id).unwrap();
        let line_id = r["lines"][0]["id"].as_i64().unwrap();
        supplier_return(&conn, 1, None, id, &[(line_id, 4.0)]).unwrap();
        assert_eq!(user_code(supplier_return(&conn, 1, None, id, &[(line_id, 7.0)])), "return_exceeds_received");
        assert_eq!(get_receipt(&conn, 1, id).unwrap()["lines"][0]["returned"], 4.0);
        assert_eq!(qty_in_store(&conn, p, 1).unwrap(), -4.0);
    }

    #[test]
    fn pack_scan_adds_the_pack_quantity() {
        let conn = mem();
        let p = product(&conn, "Eau", "222", 30, 0.0);
        conn.execute("INSERT INTO product_barcode (product_id, code, qty) VALUES (?1, '222-24', 24)", [p]).unwrap();
        let id = save_receipt(&conn, 1, None, &ReceiptInput { lines: vec![], ..Default::default() }).unwrap();
        assert_eq!(receipt_scan(&conn, 1, id, "222-24").unwrap().qty, 24.0);
        receipt_scan(&conn, 1, id, "222-24").unwrap();
        receipt_scan(&conn, 1, id, "222").unwrap();
        assert_eq!(user_code(receipt_scan(&conn, 1, id, "nope")), "unknown_code");
        let r = get_receipt(&conn, 1, id).unwrap();
        assert_eq!(r["lines"].as_array().unwrap().len(), 1);
        assert_eq!(r["lines"][0]["qty"], 49.0);
        validate_receipt(&conn, 1, None, id).unwrap();
        assert_eq!(qty_in_store(&conn, p, 1).unwrap(), 49.0);
    }

    #[test]
    fn transfer_goes_through_transit() {
        let conn = mem();
        let p = product(&conn, "Huile", "333", 500, 10.0);
        let transit = transit_location(&conn).unwrap();
        let in_transit = || -> f64 {
            conn.query_row("SELECT COALESCE(SUM(qty), 0) FROM stock_quant WHERE location_id = ?1 AND product_id = ?2", [transit, p], |r| r.get(0)).unwrap()
        };
        let input = TransferInput { id: None, to_store_id: 2, note: None, lines: vec![TransferLineInput { product_id: p, qty: 4.0, serials: vec![] }] };
        let id = save_transfer(&conn, 1, None, &input).unwrap();
        assert_eq!(user_code(save_transfer(&conn, 1, None, &TransferInput { to_store_id: 1, ..input })), "same_store");
        assert_eq!(user_code(receive_transfer(&conn, None, id)), "not_sent");
        assert_eq!((qty_in_store(&conn, p, 1).unwrap(), in_transit()), (10.0, 0.0));

        send_transfer(&conn, 1, None, id).unwrap();
        assert_eq!((qty_in_store(&conn, p, 1).unwrap(), in_transit(), qty_in_store(&conn, p, 2).unwrap()), (6.0, 4.0, 0.0));
        let total: f64 = conn.query_row("SELECT stock_qty FROM product WHERE id = ?1", [p], |r| r.get(0)).unwrap();
        assert_eq!(total, 6.0, "transit is not in any store");

        receive_transfer(&conn, None, id).unwrap();
        assert_eq!((qty_in_store(&conn, p, 1).unwrap(), in_transit(), qty_in_store(&conn, p, 2).unwrap()), (6.0, 0.0, 4.0));
        assert_eq!(get_transfer(&conn, 2, id).unwrap()["state"], "received");
    }

    #[test]
    fn adjustment_needs_a_reason() {
        let conn = mem();
        let p = product(&conn, "Sucre", "444", 100, 10.0);
        assert_eq!(user_code(adjust(&conn, 1, None, p, -1.0, "", None)), "reason_required");
        assert_eq!(user_code(adjust(&conn, 1, None, p, -1.0, "gift", None)), "reason_required");
        adjust(&conn, 1, None, p, 2.0, "breakage", None).unwrap();
        adjust(&conn, 1, None, p, 3.0, "correction", None).unwrap();
        assert_eq!(qty_in_store(&conn, p, 1).unwrap(), 11.0);
        let reasons: Vec<String> = list_adjustments(&conn, 1).unwrap().iter().map(|v| v["reason"].as_str().unwrap().to_string()).collect();
        assert_eq!(reasons, ["correction", "breakage"]);
    }

    fn full(conn: &Connection) -> i64 {
        create_inventory(conn, 1, None, &InventoryInput { scope: "full".into(), ..Default::default() }).unwrap()
    }

    fn inv_line(conn: &Connection, id: i64, product_id: i64) -> Value {
        get_inventory(conn, 1, id, true).unwrap()["lines"].as_array().unwrap().iter().find(|l| l["product_id"] == product_id).unwrap().clone()
    }

    fn sell(conn: &Connection, product_id: i64, qty: f64) {
        let location = store_location(conn, 1).unwrap();
        add_move(conn, &Move::new(product_id, location, -qty, "sale")).unwrap();
    }

    #[test]
    fn inventory_gap_becomes_moves() {
        let conn = mem();
        let a = product(&conn, "Café", "555", 400, 10.0);
        let b = product(&conn, "Thé", "666", 200, 5.0);
        let c = product(&conn, "Riz", "777", 100, 3.0);
        conn.execute("INSERT INTO product_barcode (product_id, code, qty) VALUES (?1, '666-6', 6)", [b]).unwrap();
        let id = full(&conn);
        count_inventory(&conn, 1, id, a, 7.0, false).unwrap();
        scan_inventory(&conn, 1, id, None, "666-6", None, None).unwrap();
        scan_inventory(&conn, 1, id, None, "666", None, None).unwrap();
        let line_a = inv_line(&conn, id, a);
        assert_eq!((line_a["expected"].as_f64(), line_a["gap"].as_f64(), line_a["gap_value"].as_i64()), (Some(10.0), Some(-3.0), Some(-1200)));

        assert_eq!(validate_inventory(&conn, 1, None, id, "keep").unwrap(), 2);
        assert_eq!(qty_in_store(&conn, a, 1).unwrap(), 7.0);
        assert_eq!(qty_in_store(&conn, b, 1).unwrap(), 7.0);
        assert_eq!(qty_in_store(&conn, c, 1).unwrap(), 3.0, "not counted, not moved");
        let reason: String = conn.query_row("SELECT reason FROM stock_move ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).unwrap();
        assert_eq!(reason, "inventory");
        assert_eq!(user_code(count_inventory(&conn, 1, id, a, 1.0, false)), "not_draft");
        let last: Option<String> = conn.query_row("SELECT last_counted FROM product_store WHERE product_id = ?1", [a], |r| r.get(0)).unwrap();
        assert!(last.is_some(), "last counted date kept for the rotating count");
    }

    #[test]
    fn sales_during_the_count_make_no_gap() {
        let conn = mem();
        let before = product(&conn, "Lait", "121", 100, 10.0);
        let after = product(&conn, "Pain", "122", 10, 10.0);
        let receipt = product(&conn, "Sucre", "123", 90, 4.0);
        let id = full(&conn);
        // Sold before the shelf was counted: the counter finds 8, the expected is 8.
        sell(&conn, before, 2.0);
        count_inventory(&conn, 1, id, before, 8.0, true).unwrap();
        // Counted first, sold after: the counter found 10, the sale is not in the count.
        count_inventory(&conn, 1, id, after, 10.0, true).unwrap();
        sell(&conn, after, 3.0);
        // A delivery received before the count, then a real loss of 1.
        receive(&conn, 1, vec![line(receipt, 6.0, 90, None, None)]);
        count_inventory(&conn, 1, id, receipt, 9.0, true).unwrap();
        let l = inv_line(&conn, id, before);
        assert_eq!((l["snapshot"].as_f64(), l["moved"].as_f64(), l["expected"].as_f64(), l["gap"].as_f64()), (Some(10.0), Some(-2.0), Some(8.0), Some(0.0)));
        assert_eq!(inv_line(&conn, id, after)["gap"].as_f64(), Some(0.0));
        assert_eq!(inv_line(&conn, id, receipt)["gap"].as_f64(), Some(-1.0));

        assert_eq!(validate_inventory(&conn, 1, None, id, "keep").unwrap(), 1);
        assert_eq!(qty_in_store(&conn, before, 1).unwrap(), 8.0);
        assert_eq!(qty_in_store(&conn, after, 1).unwrap(), 7.0, "the sale after the count stays");
        assert_eq!(qty_in_store(&conn, receipt, 1).unwrap(), 9.0);
    }

    #[test]
    fn several_counters_add_up_and_undo_the_last() {
        let conn = mem();
        let p = product(&conn, "Eau", "131", 30, 20.0);
        let id = full(&conn);
        let entry = |user: i64, qty: f64| {
            count_entry(&conn, 1, id, Some(user), &CountInput { product_id: p, qty, device: Some("Android".into()), zone: Some("R1".into()), ..Default::default() }).unwrap()
        };
        conn.execute_batch(
            "INSERT INTO role (code, name) VALUES ('x', 'X');
             INSERT INTO app_user (name, role_id, created) VALUES ('Nadia', 1, '2026-12-01'), ('Karim', 1, '2026-12-01');",
        ).unwrap();
        entry(1, 12.0);
        entry(2, 6.0);
        assert_eq!(entry(1, 5.0)["counted"].as_f64(), Some(23.0), "two people, three entries: they add up");
        // Nadia's last entry was a mistake: only hers is undone.
        let undone = undo_last(&conn, 1, id, Some(1)).unwrap();
        assert_eq!((undone["qty"].as_f64(), undone["counted"].as_f64()), (Some(5.0), Some(18.0)));
        let l = inv_line(&conn, id, p);
        assert_eq!((l["counted"].as_f64(), l["entries"].as_i64()), (Some(18.0), Some(2)));
        let entries = line_entries(&conn, 1, id, p, 0).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!((entries[0]["undone"].as_i64(), entries[1]["user_name"].as_str(), entries[1]["device"].as_str()), (Some(1), Some("Karim"), Some("Android")));
        undo_last(&conn, 1, id, Some(1)).unwrap();
        undo_last(&conn, 1, id, Some(2)).unwrap();
        assert_eq!(inv_line(&conn, id, p)["counted"], Value::Null, "nothing left: not counted");
        assert_eq!(user_code(undo_last(&conn, 1, id, Some(2))), "nothing_to_undo");
    }

    #[test]
    fn recount_replaces_the_first_count() {
        let conn = mem();
        let p = product(&conn, "Huile", "141", 500, 10.0);
        let id = full(&conn);
        count_inventory(&conn, 1, id, p, 4.0, true).unwrap();
        count_inventory(&conn, 1, id, p, 2.0, true).unwrap();
        assert_eq!(inv_line(&conn, id, p)["gap_value"].as_i64(), Some(-2000));
        assert_eq!(request_recount(&conn, 1, id, &[(p, 0)]).unwrap(), 1);
        let l = inv_line(&conn, id, p);
        assert_eq!((l["counted"].clone(), l["recount"].as_i64(), l["round"].as_i64()), (Value::Null, Some(1), Some(2)));
        // A sale between the two counts: the recount compares with the stock at the recount.
        sell(&conn, p, 1.0);
        count_inventory(&conn, 1, id, p, 9.0, true).unwrap();
        let l = inv_line(&conn, id, p);
        assert_eq!((l["counted"].as_f64(), l["expected"].as_f64(), l["gap"].as_f64()), (Some(9.0), Some(9.0), Some(0.0)));
        assert_eq!(validate_inventory(&conn, 1, None, id, "keep").unwrap(), 0);
        assert_eq!(qty_in_store(&conn, p, 1).unwrap(), 9.0);
    }

    #[test]
    fn not_counted_lines_keep_or_go_to_zero() {
        let conn = mem();
        let a = product(&conn, "Biscuit", "151", 50, 6.0);
        let b = product(&conn, "Chips", "152", 40, 4.0);
        let id = full(&conn);
        assert_eq!(user_code(validate_inventory(&conn, 1, None, id, "keep")), "nothing_counted");
        assert_eq!(user_code(validate_inventory(&conn, 1, None, id, "maybe")), "bad_policy");
        count_inventory(&conn, 1, id, a, 6.0, true).unwrap();
        let keep = full(&conn);
        count_inventory(&conn, 1, keep, a, 6.0, true).unwrap();
        validate_inventory(&conn, 1, None, keep, "keep").unwrap();
        assert_eq!(qty_in_store(&conn, b, 1).unwrap(), 4.0);

        sell(&conn, b, 1.0);
        assert_eq!(validate_inventory(&conn, 1, None, id, "zero").unwrap(), 1);
        assert_eq!(qty_in_store(&conn, b, 1).unwrap(), 0.0, "nothing found: the current stock goes");
        let l = inv_line(&conn, id, b);
        assert_eq!((l["counted"].as_f64(), l["expected"].as_f64(), l["gap_value"].as_i64()), (Some(0.0), Some(3.0), Some(-120)));
    }

    #[test]
    fn gap_values_at_cost_and_sale_price() {
        let conn = mem();
        let a = product(&conn, "Thon", "161", 250, 10.0); // sold 500
        let b = product(&conn, "Olives", "162", 100, 5.0); // sold 200
        let w = product(&conn, "Viande", "163", 120_000, 2.5);
        conn.execute("UPDATE product_template SET by_weight = 1, uom = 'kg' WHERE id = (SELECT template_id FROM product WHERE id = ?1)", [w]).unwrap();
        let id = full(&conn);
        count_inventory(&conn, 1, id, a, 7.0, true).unwrap();
        count_inventory(&conn, 1, id, b, 6.0, true).unwrap();
        count_inventory(&conn, 1, id, w, 2.345, true).unwrap();
        let inv = get_inventory(&conn, 1, id, true).unwrap();
        let t = &inv["totals"];
        let meat = (-0.155f64 * 120_000.0).round() as i64;
        assert_eq!((t["losses"].as_i64(), t["gains"].as_i64(), t["net"].as_i64()), (Some(-750 + meat), Some(100), Some(-650 + meat)));
        assert_eq!((t["losses_sale"].as_i64(), t["gains_sale"].as_i64()), (Some(-1500 + 2 * meat), Some(200)));
        assert_eq!(inv_line(&conn, id, w)["gap"].as_f64(), Some(-0.155), "kg to 3 decimals");
        validate_inventory(&conn, 1, None, id, "keep").unwrap();
        // Frozen at validation: a later cost change does not change the report.
        conn.execute("UPDATE product SET cost_price = 999 WHERE id = ?1", [a]).unwrap();
        assert_eq!(get_inventory(&conn, 1, id, true).unwrap()["totals"]["gains"].as_i64(), Some(100));
        let list = list_inventories(&conn, 1, true).unwrap();
        assert_eq!(list[0]["net_value"].as_i64(), Some(-650 + meat));
        let cost: i64 = conn.query_row("SELECT unit_cost FROM stock_move WHERE ref = ?1 AND product_id = ?2", params![format!("inventory:{id}"), a], |r| r.get(0)).unwrap();
        assert_eq!(cost, 250, "moves at the average cost");
    }

    #[test]
    fn scope_by_zone_brand_and_rotating_count() {
        let conn = mem();
        let a = product(&conn, "A", "171", 100, 5.0);
        let b = product(&conn, "B", "172", 900, 5.0);
        let c = product(&conn, "C", "173", 10, 5.0);
        let d = product(&conn, "D", "174", 50, 1.0);
        save_shelf(&conn, 1, &[a, b], &Some("r3-e1".into())).unwrap();
        save_shelf(&conn, 1, &[c], &Some("R3-E2".into())).unwrap();
        save_shelf(&conn, 1, &[d], &Some("R30".into())).unwrap();
        assert_eq!(zones(&conn, 1).unwrap()["aisles"][0]["zone"], "R3");
        let zone = |z: &str| InventoryInput { scope: "zones".into(), zones: vec![z.into()], ..Default::default() };
        let id = create_inventory(&conn, 1, None, &zone("R3")).unwrap();
        assert_eq!(get_inventory(&conn, 1, id, true).unwrap()["lines"].as_array().unwrap().len(), 3, "R3 is not R30");
        // D (shelf R30) found on R3: counted, and the counter is told to count its own shelf too.
        let r3 = create_inventory(&conn, 1, None, &zone("R3")).unwrap();
        let out = count_entry(&conn, 1, r3, None, &CountInput { product_id: d, qty: 1.0, ..Default::default() }).unwrap();
        assert_eq!((out["outside"].as_bool(), out["shelf"].as_str()), (Some(true), Some("R30")));
        let inside = count_entry(&conn, 1, r3, None, &CountInput { product_id: a, qty: 1.0, ..Default::default() }).unwrap();
        assert_eq!(inside["outside"].as_bool(), Some(false));
        cancel_inventory(&conn, 1, r3).unwrap();
        assert_eq!(get_inventory(&conn, 1, create_inventory(&conn, 1, None, &zone("R3-E2")).unwrap(), true).unwrap()["lines"].as_array().unwrap().len(), 1);
        assert_eq!(user_code(create_inventory(&conn, 1, None, &zone("R9"))), "empty_scope");
        let brand = crate::catalog::save_brand(&conn, None, "Cevital").unwrap();
        conn.execute("UPDATE product_template SET brand_id = ?1 WHERE id = (SELECT template_id FROM product WHERE id = ?2)", [brand, b]).unwrap();
        let by_brand = create_inventory(&conn, 1, None, &InventoryInput { scope: "brands".into(), ids: vec![brand], ..Default::default() }).unwrap();
        assert_eq!(get_inventory(&conn, 1, by_brand, true).unwrap()["scope_names"][0]["name"], "Cevital");

        // Rotating: the highest value first; then the ones never counted before the counted ones.
        assert_eq!(rotating_pick(&conn, 1, 2, "value").unwrap(), vec![b, a]);
        count_inventory(&conn, 1, id, a, 5.0, true).unwrap();
        count_inventory(&conn, 1, id, b, 5.0, true).unwrap();
        validate_inventory(&conn, 1, None, id, "keep").unwrap();
        assert_eq!(rotating_pick(&conn, 1, 2, "oldest").unwrap(), vec![c, d]);
        // A stock that went below zero recently comes first.
        sell(&conn, a, 6.0);
        adjust(&conn, 1, None, a, 1.0, "correction", None).unwrap();
        assert_eq!(rotating_pick(&conn, 1, 2, "negative").unwrap(), vec![a, c]);
        let rot = create_inventory(&conn, 1, None, &InventoryInput { scope: "rotating".into(), rotating_n: Some(3), rotating_by: Some("oldest".into()), ..Default::default() }).unwrap();
        assert_eq!(get_inventory(&conn, 1, rot, true).unwrap()["lines"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn lots_are_counted_one_by_one() {
        let conn = mem();
        let p = product(&conn, "Yaourt", "181", 20, 0.0);
        tracked(&conn, p);
        receive(&conn, 1, vec![line(p, 5.0, 20, Some("A1"), Some("2027-01-10")), line(p, 3.0, 20, Some("B2"), Some("2027-02-10"))]);
        let lot = |code: &str| -> i64 { conn.query_row("SELECT id FROM lot WHERE code = ?1", [code], |r| r.get(0)).unwrap() };
        let id = full(&conn);
        let lines = get_inventory(&conn, 1, id, true).unwrap()["lines"].as_array().unwrap().clone();
        assert_eq!(lines.len(), 2, "one line per lot in stock");
        // A1: 5 expected, a FEFO sale of 2 before the count, 3 found. B2: 1 missing. A new lot found on the shelf.
        move_out_or_in(&conn, 1, store_location(&conn, 1).unwrap(), p, -2.0, None, "sale", None, None).unwrap();
        let a1 = count_entry(&conn, 1, id, None, &CountInput { product_id: p, qty: 3.0, lot_id: Some(lot("A1")), ..Default::default() }).unwrap();
        assert_eq!(a1["lot_id"].as_i64(), Some(lot("A1")));
        count_entry(&conn, 1, id, None, &CountInput { product_id: p, qty: 2.0, lot_id: Some(lot("B2")), ..Default::default() }).unwrap();
        count_entry(&conn, 1, id, None, &CountInput { product_id: p, qty: 4.0, lot_code: Some("C3".into()), expiry: Some("2027-03-01".into()), ..Default::default() }).unwrap();
        let inv = get_inventory(&conn, 1, id, true).unwrap();
        let by_lot = |code: &str| inv["lines"].as_array().unwrap().iter().find(|l| l["lot_code"] == code).unwrap().clone();
        assert_eq!(by_lot("A1")["gap"].as_f64(), Some(0.0), "the sale took lot A1 (FEFO) before the count");
        assert_eq!(by_lot("B2")["gap"].as_f64(), Some(-1.0));
        assert_eq!(by_lot("C3")["gap"].as_f64(), Some(4.0));
        validate_inventory(&conn, 1, None, id, "keep").unwrap();
        let lot_qty = |code: &str| -> f64 {
            conn.query_row("SELECT SUM(q.qty) FROM stock_quant q JOIN lot ON lot.id = q.lot_id WHERE lot.code = ?1", [code], |r| r.get(0)).unwrap()
        };
        assert_eq!((lot_qty("A1"), lot_qty("B2"), lot_qty("C3")), (3.0, 2.0, 4.0));
        assert_eq!(user_code(count_entry(&conn, 1, full(&conn), None, &CountInput { product_id: p, qty: 1.0, lot_id: Some(999), ..Default::default() })), "unknown_lot");
    }

    // Sessions with the real roles: a manager, a storekeeper, a cashier.
    fn people(conn: &Connection) -> (crate::auth::Ctx, crate::auth::Ctx, crate::auth::Ctx) {
        use crate::auth::{login_pin, session, setup, SetupInput, UserInput};
        crate::auth::ensure_roles(conn).unwrap();
        let out = setup(conn, &SetupInput { company_name: "S".into(), store_name: "A2".into(), admin_name: "Admin".into(),
                                            login: "admin".into(), password: "secret123".into(), pin: "1234".into() }).unwrap();
        let admin = session(conn, out["token"].as_str().unwrap()).unwrap();
        let role = |code: &str| -> i64 { conn.query_row("SELECT id FROM role WHERE code = ?1", [code], |r| r.get(0)).unwrap() };
        let make = |name: &str, code: &str, pin: &str| {
            let id = crate::auth::save_user(conn, &admin, &UserInput { id: None, name: name.into(), login: None, password: None,
                pin: Some(pin.into()), badge: None, role_id: role(code), active: true, store_ids: vec![1] }).unwrap();
            let mut ctx = session(conn, login_pin(conn, id, pin).unwrap()["token"].as_str().unwrap()).unwrap();
            ctx.store_id = Some(1);
            ctx
        };
        (make("Samira", "manager", "2222"), make("Nadia", "stock", "3333"), make("Karim", "cashier", "1111"))
    }

    #[test]
    fn blind_count_and_who_may_validate() {
        let conn = mem();
        let p = product(&conn, "Lait", "191", 100, 10.0);
        let (manager, keeper, cashier) = people(&conn);
        let call = |ctx: &crate::auth::Ctx, cmd: &str, args: Value| dispatch(&conn, ctx, cmd, &args).unwrap();
        let id = call(&manager, "inventory_create", json!({ "inventory": { "scope": "full", "blind": true } })).unwrap().as_i64().unwrap();
        call(&keeper, "inventory_count", json!({ "id": id, "product_id": p, "qty": 4, "mode": "add", "device": "iPhone" })).unwrap();
        call(&keeper, "inventory_count", json!({ "id": id, "product_id": p, "qty": 5, "mode": "add" })).unwrap();
        let seen = call(&keeper, "inventory_get", json!({ "id": id })).unwrap();
        let l = &seen["lines"][0];
        assert_eq!((l["counted"].as_f64(), l.get("expected"), l.get("gap_value"), seen["see_expected"].as_bool()), (Some(9.0), None, None, Some(false)));
        assert!(seen["totals"].is_null());
        assert!(call(&keeper, "inventory_list", json!({})).unwrap()[0].get("expected").is_none());
        // Nor in the stock screens while the count runs; the manager still sees it.
        let level = |ctx: &crate::auth::Ctx, filter: &str| call(ctx, "stock_levels", json!({ "filter": filter })).unwrap();
        assert_eq!((level(&keeper, "")[0]["qty"].clone(), level(&keeper, "")[0]["blind"].clone()), (Value::Null, json!(true)));
        save_reorder(&conn, 1, p, 20.0, 40.0).unwrap();
        assert!(level(&keeper, "below_min").as_array().unwrap().is_empty(), "a filter would tell the quantity");
        assert_eq!(level(&manager, "below_min")[0]["qty"].as_f64(), Some(10.0));
        assert!(call(&keeper, "stock_history", json!({ "product_id": p })).unwrap()[0]["balance"].is_null());
        assert!(call(&keeper, "reorder_list", json!({})).unwrap().as_array().unwrap().is_empty(), "the list would tell the quantity is low");
        assert_eq!(call(&manager, "reorder_list", json!({})).unwrap()[0]["qty"].as_f64(), Some(10.0));
        let full_view = call(&manager, "inventory_get", json!({ "id": id })).unwrap();
        assert_eq!((full_view["lines"][0]["expected"].as_f64(), full_view["lines"][0]["gap"].as_f64()), (Some(10.0), Some(-1.0)));
        assert_eq!(full_view["people"][0]["name"], "Nadia");

        // The cashier does not count; the storekeeper counts but needs a manager to validate or ask a recount.
        assert_eq!(user_code(call(&cashier, "inventory_count", json!({ "id": id, "product_id": p, "qty": 1 }))), "forbidden");
        assert_eq!(user_code(call(&keeper, "inventory_validate", json!({ "id": id }))), "approval_required:stock.inventory_validate");
        assert_eq!(user_code(call(&keeper, "inventory_recount", json!({ "id": id, "lines": [] }))), "approval_required:stock.inventory_validate");
        assert_eq!(call(&manager, "inventory_validate", json!({ "id": id, "not_counted": "keep" })).unwrap(), json!(1));
        assert_eq!(qty_in_store(&conn, p, 1).unwrap(), 9.0);
        assert_eq!(level(&keeper, "")[0]["qty"].as_f64(), Some(9.0), "shown again once validated");

        // Not blind: the counters see the expected quantity.
        let open = call(&manager, "inventory_create", json!({ "inventory": { "scope": "full", "blind": false } })).unwrap();
        assert_eq!(call(&keeper, "inventory_get", json!({ "id": open })).unwrap()["lines"][0]["expected"].as_f64(), Some(9.0));
    }

    #[test]
    fn only_the_destination_store_receives_a_transfer() {
        let conn = mem();
        let p = product(&conn, "Huile", "333", 500, 10.0);
        let (manager, mut keeper, _) = people(&conn);
        let input = TransferInput { id: None, to_store_id: 2, note: None, lines: vec![TransferLineInput { product_id: p, qty: 4.0, serials: vec![] }] };
        let id = save_transfer(&conn, 1, None, &input).unwrap();
        send_transfer(&conn, 1, None, id).unwrap();
        let receive = |ctx: &crate::auth::Ctx| dispatch(&conn, ctx, "transfer_receive", &json!({ "id": id })).unwrap();
        assert_eq!(user_code(receive(&manager)), "transfer_receive_elsewhere", "the sending store does not receive");
        assert_eq!(qty_in_store(&conn, p, 2).unwrap(), 0.0);
        keeper.store_id = Some(2);
        receive(&keeper).unwrap();
        assert_eq!(qty_in_store(&conn, p, 2).unwrap(), 4.0);
    }

    #[test]
    fn receipt_paid_at_delivery_from_a_till() {
        let conn = mem();
        let p = product(&conn, "Lait", "191", 100, 0.0);
        let (manager, mut keeper, _) = people(&conn);
        keeper.perms.insert("purchase.pay".into(), "yes".into());
        let supplier = crate::purchase::save_supplier(&conn, &crate::purchase::SupplierInput { name: "Atlas".into(), active: true, ..Default::default() }).unwrap();
        let draft = || save_receipt(&conn, 1, None, &ReceiptInput { supplier_id: Some(supplier), lines: vec![line(p, 10.0, 100, None, None)], ..Default::default() }).unwrap();
        conn.execute("INSERT INTO register (store_id, name) VALUES (1, 'Caisse 1')", []).unwrap();
        conn.execute(
            "INSERT INTO cash_session (register_id, store_id, user_id, opened, opening_float) VALUES (?1, 1, ?2, '2026-01-01 08:00:00', 5000)",
            params![conn.last_insert_rowid(), manager.user_id],
        )
        .unwrap();
        let session = conn.last_insert_rowid();
        let drawer = || crate::purchase::cash_sources(&conn, 1).unwrap()[0]["cash"].as_i64().unwrap();
        let validate = |ctx: &crate::auth::Ctx, id: i64, amount: i64| {
            dispatch(&conn, ctx, "receipt_validate", &json!({ "id": id, "pay": { "amount": amount, "method": "cash", "session_id": session } })).unwrap()
        };
        let state = |id: i64| conn.query_row("SELECT state FROM receipt WHERE id = ?1", [id], |r| r.get::<_, String>(0)).unwrap();
        let id = draft();
        // The storekeeper may pay the supplier, but not take cash out of a till.
        assert_eq!(user_code(validate(&keeper, id, 1000)), "forbidden");
        assert_eq!(user_code(validate(&manager, id, 9000)), "not_enough_cash");
        assert_eq!((state(id).as_str(), drawer()), ("draft", 5000), "a refused payment leaves the receipt in draft");
        validate(&manager, id, 1000).unwrap();
        assert_eq!((state(id).as_str(), drawer()), ("done", 4000));
        // From the safe (no till): no cash right needed.
        let id = draft();
        dispatch(&conn, &keeper, "receipt_validate", &json!({ "id": id, "pay": { "amount": 500, "method": "cash" } })).unwrap().unwrap();
        assert_eq!(drawer(), 4000);
    }

    #[test]
    fn blind_count_hides_lot_quantities() {
        let conn = mem();
        let p = product(&conn, "Yaourt", "887", 20, 0.0);
        tracked(&conn, p);
        receive(&conn, 1, vec![line(p, 5.0, 20, Some("DEC"), Some("2026-12-20"))]);
        let (manager, keeper, _) = people(&conn);
        let call = |ctx: &crate::auth::Ctx, cmd: &str| dispatch(&conn, ctx, cmd, &json!({})).unwrap().unwrap();
        crate::db::set_clock(chrono::NaiveDate::from_ymd_opt(2026, 12, 18).unwrap().and_hms_opt(9, 0, 0));
        dispatch(&conn, &manager, "inventory_create", &json!({ "inventory": { "scope": "full", "blind": true } })).unwrap().unwrap();
        for cmd in ["lots_list", "lots_alerts"] {
            let (hidden, seen) = (call(&keeper, cmd), call(&manager, cmd));
            assert_eq!((hidden[0]["qty"].clone(), hidden[0]["code"].clone(), hidden[0]["blind"].clone()), (Value::Null, json!("DEC"), json!(true)), "{cmd}");
            assert_eq!(seen[0]["qty"].as_f64(), Some(5.0), "{cmd}");
        }
        crate::db::set_clock(None);
    }

    #[test]
    fn fefo_takes_the_lot_that_expires_first() {
        let conn = mem();
        let p = product(&conn, "Yaourt", "888", 20, 0.0);
        tracked(&conn, p);
        let missing = save_receipt(&conn, 1, None, &ReceiptInput { lines: vec![line(p, 1.0, 20, None, None)], ..Default::default() }).unwrap();
        assert_eq!(user_code(validate_receipt(&conn, 1, None, missing)), "lot_required");
        receive(&conn, 1, vec![line(p, 5.0, 20, Some("JAN"), Some("2027-01-10")), line(p, 5.0, 20, Some("DEC"), Some("2026-12-20"))]);
        let lot = |code: &str| -> i64 { conn.query_row("SELECT id FROM lot WHERE code = ?1", [code], |r| r.get(0)).unwrap() };
        assert_eq!(fefo_lots(&conn, p, 1, 7.0).unwrap(), vec![(lot("DEC"), 5.0), (lot("JAN"), 2.0)]);
        assert_eq!(fefo_lots(&conn, p, 1, 12.0).unwrap(), vec![(lot("DEC"), 5.0), (lot("JAN"), 5.0), (0, 2.0)]);
        // An out move without a lot follows FEFO.
        adjust(&conn, 1, None, p, 6.0, "breakage", None).unwrap();
        assert_eq!(fefo_lots(&conn, p, 1, 10.0).unwrap(), vec![(lot("JAN"), 4.0), (0, 6.0)]);
    }

    #[test]
    fn expiry_alerts_at_seven_and_three_days() {
        let conn = mem();
        let p = product(&conn, "Fromage", "999", 50, 0.0);
        tracked(&conn, p);
        receive(&conn, 1, vec![
            line(p, 1.0, 50, Some("OLD"), Some("2026-12-09")),
            line(p, 1.0, 50, Some("D3"), Some("2026-12-12")),
            line(p, 1.0, 50, Some("D7"), Some("2026-12-16")),
            line(p, 1.0, 50, Some("FAR"), Some("2027-02-01")),
        ]);
        let alerts: Vec<(String, String)> = expiry_alerts(&conn, 1, "2026-12-10").unwrap().iter()
            .map(|v| (v["code"].as_str().unwrap().into(), v["level"].as_str().unwrap().into())).collect();
        let expect = [("OLD", "expired"), ("D3", "d3"), ("D7", "d7")].map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(alerts, expect);
        assert_eq!(remove_expired(&conn, 1, None, "2026-12-10").unwrap(), 1);
        assert_eq!(qty_in_store(&conn, p, 1).unwrap(), 3.0);
        assert_eq!(stock_levels(&conn, 1, "", "expiring", "2026-12-10").unwrap().len(), 1);
    }

    #[test]
    fn reorder_list_suggests_up_to_max() {
        let conn = mem();
        let low = product(&conn, "Pain", "101", 10, 3.0);
        let ok = product(&conn, "Semoule", "102", 90, 6.0);
        save_reorder(&conn, 1, low, 5.0, 20.0).unwrap();
        save_reorder(&conn, 1, ok, 5.0, 20.0).unwrap();
        assert_eq!(user_code(save_reorder(&conn, 1, ok, 10.0, 5.0)), "bad_minmax");
        let list = to_order(&conn, 1).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!((list[0]["product_id"].as_i64(), list[0]["suggest"].as_f64()), (Some(low), Some(17.0)));
        assert_eq!(stock_levels(&conn, 1, "", "below_min", "2026-12-10").unwrap().len(), 1);
        assert!(to_order(&conn, 2).unwrap().is_empty(), "rules are per store");
    }

    #[test]
    fn valuation_per_store_and_history() {
        let conn = mem();
        let p = product(&conn, "Café", "201", 150, 10.0);
        let q = product(&conn, "Lait", "202", 70, 2.0);
        adjust(&conn, 1, None, q, -5.0, "correction", None).unwrap();
        let id = save_transfer(&conn, 1, None, &TransferInput { id: None, to_store_id: 2, note: None, lines: vec![TransferLineInput { product_id: p, qty: 4.0, serials: vec![] }] }).unwrap();
        send_transfer(&conn, 1, None, id).unwrap();
        let v = valuation(&conn).unwrap();
        assert_eq!((v["stores"][0]["value"].as_i64(), v["stores"][1]["value"].as_i64(), v["transit"].as_i64()), (Some(900), Some(0), Some(600)));
        receive_transfer(&conn, None, id).unwrap();
        let v = valuation(&conn).unwrap();
        assert_eq!((v["stores"][1]["value"].as_i64(), v["total"].as_i64()), (Some(600), Some(1500)), "negative stock counts as zero");

        let all = history(&conn, p, None).unwrap();
        let balances: Vec<f64> = all.iter().map(|m| m["balance"].as_f64().unwrap()).collect();
        assert_eq!(balances, [10.0, 6.0, 10.0]);
        assert_eq!(history(&conn, p, Some(2)).unwrap().len(), 1);
    }

    #[test]
    fn negative_stock_is_allowed_and_listed() {
        let conn = mem();
        let p = product(&conn, "Pain", "301", 10, 1.0);
        product(&conn, "Eau", "302", 10, 1.0);
        adjust(&conn, 1, None, p, -3.0, "correction", None).unwrap();
        let list = negative_stock(&conn, 1).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!((list[0]["product_id"].as_i64(), list[0]["qty"].as_f64(), list[0]["value"].as_i64()), (Some(p), Some(-2.0), Some(0)));
    }
    fn in_days(n: i64) -> String {
        (crate::db::local_now().date() + chrono::Duration::days(n)).format("%Y-%m-%d").to_string()
    }

    fn kg(conn: &Connection, name: &str, code: &str, cost: i64, sale: i64) -> i64 {
        let id = product(conn, name, code, cost, 0.0);
        conn.execute("UPDATE product SET sale_price = ?1 WHERE id = ?2", params![sale, id]).unwrap();
        conn.execute("UPDATE product_template SET uom = 'kg', by_weight = 1 WHERE id = (SELECT template_id FROM product WHERE id = ?1)", [id]).unwrap();
        id
    }

    fn lot_id(conn: &Connection, product_id: i64, code: &str) -> i64 {
        conn.query_row("SELECT id FROM lot WHERE product_id = ?1 AND code = ?2", params![product_id, code], |r| r.get(0)).unwrap()
    }

    #[test]
    fn markdown_window_follows_the_category_then_the_setting() {
        let conn = mem();
        conn.execute("INSERT INTO category (id, name) VALUES (1, 'Crèmerie'), (2, 'Yaourts'), (3, 'Soins')", []).unwrap();
        conn.execute("UPDATE category SET parent_id = 1 WHERE id = 2", []).unwrap();
        let yog = product(&conn, "Yaourt", "501", 100, 0.0);
        let cream = product(&conn, "Crème visage", "502", 100, 0.0);
        tracked(&conn, yog);
        tracked(&conn, cream);
        conn.execute("UPDATE product_template SET category_id = 2 WHERE id = (SELECT template_id FROM product WHERE id = ?1)", [yog]).unwrap();
        conn.execute("UPDATE product_template SET category_id = 3 WHERE id = (SELECT template_id FROM product WHERE id = ?1)", [cream]).unwrap();
        receive(&conn, 1, vec![line(yog, 3.0, 100, Some("Y1"), Some(&in_days(5))), line(yog, 4.0, 100, Some("Y2"), Some(&in_days(20))),
                               line(cream, 2.0, 100, Some("C1"), Some(&in_days(20))), line(cream, 1.0, 100, Some("C0"), Some(&in_days(-1)))]);
        let codes = |conn: &Connection| -> Vec<String> {
            markdown_list(conn, 1, &today()).unwrap().iter().map(|v| v["code"].as_str().unwrap().to_string()).collect()
        };
        // Default: 7 days for dairy categories (set when they are created), 30 elsewhere; expired lots are not
        // listed (they leave the store, they are not sold).
        assert_eq!(codes(&conn), ["Y1", "C1"]);
        save_markdown_settings(&conn, 30, &[]).unwrap();
        assert_eq!(codes(&conn), ["Y1", "C1", "Y2"]);
        // 7 days on the parent category: its sub-category follows.
        save_markdown_settings(&conn, 30, &[(1, 7)]).unwrap();
        assert_eq!(codes(&conn), ["Y1", "C1"]);
        save_markdown_settings(&conn, 10, &[(1, 7)]).unwrap();
        assert_eq!(codes(&conn), ["Y1"]);
        assert_eq!(user_code(save_markdown_settings(&conn, -1, &[])), "bad_days");
        let v = &markdown_list(&conn, 1, &today()).unwrap()[0];
        assert_eq!((v["window"].as_i64(), v["list_price"].as_i64(), v["days_left"].as_i64()), (Some(7), Some(200), Some(5)));
    }

    #[test]
    fn markdown_price_goes_to_the_lot_sold_first() {
        let conn = mem();
        let yog = product(&conn, "Yaourt", "511", 100, 0.0);
        let other = product(&conn, "Lait", "512", 100, 0.0);
        tracked(&conn, yog);
        tracked(&conn, other);
        receive(&conn, 1, vec![line(yog, 3.0, 100, Some("Y1"), Some(&in_days(2))), line(yog, 4.0, 100, Some("Y2"), Some(&in_days(20))),
                               line(other, 2.0, 100, Some("L1"), Some(&in_days(2)))]);
        let (y1, y2) = (lot_id(&conn, yog, "Y1"), lot_id(&conn, yog, "Y2"));
        assert_eq!(user_code(set_markdown(&conn, 1, None, y1, None, Some(0.0))), "bad_markdown");
        assert_eq!(user_code(set_markdown(&conn, 1, None, y1, Some(200), None)), "bad_markdown", "not below the price");
        assert_eq!(user_code(set_markdown(&conn, 2, None, y1, Some(100), None)), "lot_not_in_stock");
        assert_eq!(set_markdown(&conn, 1, None, y1, None, Some(50.0)).unwrap(), 100);

        // 5 units: the 3 of Y1 at the markdown price, 2 of Y2 at the normal price.
        assert_eq!(markdown_line(&conn, yog, 1, 5.0, 200).unwrap(), Some((140, 700)));
        assert_eq!(markdown_line(&conn, yog, 1, 2.0, 200).unwrap(), Some((100, 200)));
        assert_eq!(markdown_line(&conn, yog, 1, 2.0, 80).unwrap(), None, "a lower customer price stays");
        assert_eq!(markdown_line(&conn, yog, 2, 2.0, 200).unwrap(), None, "the markdown is per store");
        assert_eq!(markdown_line(&conn, other, 1, 1.0, 200).unwrap(), None);

        // Only the later lot marked down: the first units still come from Y1, at the normal price.
        clear_markdown(&conn, 1, y1).unwrap();
        set_markdown(&conn, 1, None, y2, Some(150), None).unwrap();
        assert_eq!(markdown_line(&conn, yog, 1, 2.0, 200).unwrap(), None);
        assert_eq!(markdown_line(&conn, yog, 1, 4.0, 200).unwrap(), Some((188, 750)));

        let labels = markdown_labels(&conn, 1, &[y2, y1]).unwrap();
        assert_eq!(labels.len(), 1, "a lot without markdown has no markdown label");
        assert_eq!((labels[0]["price"].as_i64(), labels[0]["sale_price"].as_i64(), labels[0]["lot_code"].as_str()), (Some(150), Some(200), Some("Y2")));

        // The lot sold out: its markdown ends.
        adjust(&conn, 1, None, yog, 4.0, "breakage", Some(y2)).unwrap();
        markdown_list(&conn, 1, &today()).unwrap();
        assert_eq!(user_code(clear_markdown(&conn, 1, y2)), "not_found");
    }

    #[test]
    fn waste_and_tester_are_adjustment_reasons() {
        let conn = mem();
        let p = product(&conn, "Parfum", "521", 1000, 10.0);
        adjust(&conn, 1, None, p, 1.0, "tester", None).unwrap();
        adjust(&conn, 1, None, p, 2.0, "waste", None).unwrap();
        assert_eq!(qty_in_store(&conn, p, 1).unwrap(), 7.0);
        let reasons: Vec<String> = list_adjustments(&conn, 1).unwrap().iter().map(|v| v["reason"].as_str().unwrap().to_string()).collect();
        assert_eq!(reasons, ["waste", "tester"]);
    }

    fn out(product_id: i64, qty: f64) -> TransformLineInput {
        TransformLineInput { product_id, qty, ..Default::default() }
    }

    #[test]
    fn cutting_spreads_the_cost_by_weight_and_value() {
        let conn = mem();
        let carcass = product(&conn, "Carcasse d'agneau", "531", 1_500_000, 1.0);
        let leg = kg(&conn, "Gigot", "532", 0, 260_000);
        let chops = kg(&conn, "Côtelettes", "533", 0, 270_000);
        let minced = kg(&conn, "Viande hachée", "534", 0, 220_000);
        let input = TransformInput {
            inputs: vec![TransformLineInput { weight: Some(18.0), ..out(carcass, 1.0) }],
            outputs: vec![out(leg, 6.0), out(chops, 4.0), out(minced, 5.0)],
            ..Default::default()
        };
        let p = preview_transform(&conn, &input).unwrap();
        assert_eq!((p["input_weight"].as_f64(), p["output_weight"].as_f64(), p["waste_weight"].as_f64()), (Some(18.0), Some(15.0), Some(3.0)));
        assert!((p["yield_pct"].as_f64().unwrap() - 83.333).abs() < 0.01);
        // Values 6 × 2600, 4 × 2700, 5 × 2200 = 15 600, 10 800, 11 000 of 37 400; the rounding centime goes to the gigot.
        let costs: Vec<i64> = p["outputs"].as_array().unwrap().iter().map(|l| l["total_cost"].as_i64().unwrap()).collect();
        assert_eq!(costs, [625_669, 433_155, 441_176]);
        assert_eq!(costs.iter().sum::<i64>(), 1_500_000);
        assert_eq!(p["waste_value"].as_i64(), Some(250_000));

        let id = validate_transform(&conn, 1, None, &input).unwrap();
        assert!(qty_in_store(&conn, carcass, 1).unwrap().abs() < 1e-9);
        assert_eq!((qty_in_store(&conn, leg, 1).unwrap(), cost(&conn, leg)), (6.0, 104_278));
        assert_eq!(cost(&conn, minced), 88_235);
        let waste: f64 = conn.query_row("SELECT SUM(qty) FROM stock_move WHERE reason = 'waste' AND ref = ?1", [format!("transform:{id}")], |r| r.get(0)).unwrap();
        assert!((waste + 1.0 / 6.0).abs() < 1e-9, "3 kg of 18 kg of the carcass is waste");
        let t = get_transform(&conn, 1, id).unwrap();
        assert_eq!((t["lines"].as_array().unwrap().len(), t["input_cost"].as_i64()), (4, Some(1_500_000)));
        assert_eq!(list_transforms(&conn, 1).unwrap().len(), 1);
        assert_eq!(list_transforms(&conn, 2).unwrap().len(), 0);

        // Coefficients typed: equal coefficients spread by weight alone.
        let same = TransformInput {
            inputs: vec![TransformLineInput { weight: Some(18.0), ..out(carcass, 1.0) }],
            outputs: vec![TransformLineInput { coef: Some(1.0), ..out(leg, 6.0) }, TransformLineInput { coef: Some(1.0), ..out(chops, 9.0) }],
            ..Default::default()
        };
        let p = preview_transform(&conn, &same).unwrap();
        assert_eq!(p["outputs"][0]["total_cost"].as_i64(), Some(600_000));
    }

    #[test]
    fn transformation_checks_and_dough_that_gains_weight() {
        let conn = mem();
        let carcass = product(&conn, "Carcasse", "541", 1000, 1.0);
        let leg = kg(&conn, "Gigot", "542", 0, 2000);
        let flour = kg(&conn, "Farine", "543", 100, 50);
        let bread = product(&conn, "Pain", "544", 0, 0.0);
        let one_in = |l: TransformLineInput| TransformInput { inputs: vec![l], outputs: vec![out(leg, 1.0)], ..Default::default() };
        assert_eq!(user_code(preview_transform(&conn, &one_in(out(carcass, 1.0)))), "weight_required:Carcasse");
        assert_eq!(user_code(preview_transform(&conn, &one_in(out(leg, 1.0)))), "transform_same_product");
        assert_eq!(user_code(preview_transform(&conn, &TransformInput { inputs: vec![out(flour, 1.0)], ..Default::default() })), "transform_empty");
        assert_eq!(user_code(preview_transform(&conn, &one_in(out(flour, 0.0)))), "bad_qty");

        // 10 kg of flour make 50 loaves of 300 g: 15 kg out, no waste, 150 % yield, 1 000 DA over 50 loaves.
        adjust(&conn, 1, None, flour, 10.0, "correction", None).unwrap();
        let input = TransformInput {
            inputs: vec![out(flour, 10.0)],
            outputs: vec![TransformLineInput { weight: Some(15.0), ..out(bread, 50.0) }],
            ..Default::default()
        };
        let id = validate_transform(&conn, 1, None, &input).unwrap();
        let t = get_transform(&conn, 1, id).unwrap();
        assert_eq!((t["waste_weight"].as_f64(), t["waste_value"].as_i64()), (Some(0.0), Some(0)));
        assert_eq!((qty_in_store(&conn, bread, 1).unwrap(), cost(&conn, bread)), (50.0, 20));
        assert_eq!(qty_in_store(&conn, flour, 1).unwrap(), 0.0);
    }

    #[test]
    fn cutting_templates() {
        let conn = mem();
        let carcass = product(&conn, "Carcasse", "551", 1000, 0.0);
        let leg = kg(&conn, "Gigot", "552", 0, 2000);
        let tl = |kind: &str, product_id: i64, y: Option<f64>| TemplateLineInput {
            kind: kind.into(), product_id, qty: 1.0, weight: Some(18.0), yield_pct: y, coef: None,
        };
        let input = TemplateInput { id: None, name: " Agneau entier ".into(), note: None, lines: vec![tl("in", carcass, None), tl("out", leg, Some(33.0))] };
        let id = save_template(&conn, &input).unwrap();
        let list = list_templates(&conn).unwrap();
        assert_eq!((list[0]["name"].as_str(), list[0]["lines"].as_array().unwrap().len()), (Some("Agneau entier"), 2));
        assert_eq!(user_code(save_template(&conn, &TemplateInput { lines: vec![tl("in", carcass, None)], ..input })), "transform_empty");
        let bad = TemplateInput { id: Some(id), name: "X".into(), note: None, lines: vec![tl("in", carcass, None), tl("out", leg, Some(-5.0))] };
        assert_eq!(user_code(save_template(&conn, &bad)), "bad_template_line");
        delete_template(&conn, id).unwrap();
        assert!(list_templates(&conn).unwrap().is_empty());
        assert_eq!(user_code(delete_template(&conn, id)), "not_found");
    }
    #[test]
    fn levels_filter_by_season_and_show_reserved_units() {
        let conn = mem();
        let coat = product(&conn, "Manteau", "561", 100, 5.0);
        let scarf = product(&conn, "Écharpe", "562", 100, 3.0);
        conn.execute("INSERT INTO season (id, name) VALUES (1, 'Hiver 2026')", []).unwrap();
        conn.execute("UPDATE product_template SET season_id = 1 WHERE id = (SELECT template_id FROM product WHERE id = ?1)", [coat]).unwrap();
        let ids = |s: Option<i64>| -> Vec<i64> {
            stock_levels_in(&conn, 1, "", "", &today(), s).unwrap().iter().map(|v| v["product_id"].as_i64().unwrap()).collect()
        };
        assert_eq!(ids(Some(1)), [coat]);
        assert_eq!(ids(Some(0)), [scarf]);
        assert_eq!(ids(None).len(), 2);

        conn.execute("INSERT INTO reservation (id, store_id, created, hold_until, state) VALUES (1, 1, '2026-01-01', '2999-01-01', 'pending'),
                      (2, 1, '2026-01-01', '2999-01-01', 'cancelled')", []).unwrap();
        conn.execute("INSERT INTO reservation_line (reservation_id, product_id, qty, unit_price) VALUES (1, ?1, 2, 100), (2, ?1, 1, 100)", [coat]).unwrap();
        let levels = stock_levels(&conn, 1, "", "", &today()).unwrap();
        let of = |id: i64| levels.iter().find(|v| v["product_id"] == id).unwrap()["reserved"].as_f64();
        assert_eq!((of(coat), of(scarf)), (Some(2.0), Some(0.0)));
    }
}
