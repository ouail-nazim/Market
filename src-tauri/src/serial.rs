// Articles followed one by one (phones by IMEI). The stock of such an article in a store is always the number of
// its serials in_stock there: the code that moves it changes the serials too and sets Move.serials, add_move
// refuses any other move of it.
use crate::api::arg;
use crate::auth::{require, require_any, Ctx};
use crate::db::{now, user_err, Error, Result};
use crate::stock::{rows, session_store, Move};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

pub const MIGRATION: &str = r#"
ALTER TABLE product_template ADD COLUMN track_serials INTEGER NOT NULL DEFAULT 0;
ALTER TABLE product_template ADD COLUMN warranty_months INTEGER NOT NULL DEFAULT 0;

-- warranty_months is the template's when the serial came in; warranty_until is set by the sale.
CREATE TABLE serial (
    id              INTEGER PRIMARY KEY,
    product_id      INTEGER NOT NULL REFERENCES product(id),
    code            TEXT NOT NULL UNIQUE,
    store_id        INTEGER NOT NULL REFERENCES store(id),
    state           TEXT NOT NULL DEFAULT 'in_stock'
                    CHECK (state IN ('in_stock', 'sold', 'returned_supplier', 'defective', 'lost')),
    receipt_id      INTEGER REFERENCES receipt(id),
    receipt_line_id INTEGER REFERENCES receipt_line(id),
    sale_line_id    INTEGER REFERENCES sale_line(id),
    customer_id     INTEGER REFERENCES customer(id),
    sold_at         TEXT,
    warranty_months INTEGER NOT NULL DEFAULT 0,
    warranty_until  TEXT,
    notes           TEXT
);
CREATE INDEX serial_product_idx ON serial(product_id, store_id, state);
CREATE INDEX serial_sale_line_idx ON serial(sale_line_id);

-- What happened to each serial; sale_line_id: the sale or refund line.
CREATE TABLE serial_move (
    id           INTEGER PRIMARY KEY,
    serial_id    INTEGER NOT NULL REFERENCES serial(id),
    date         TEXT NOT NULL,
    state        TEXT NOT NULL,
    reason       TEXT NOT NULL,
    ref          TEXT,
    sale_line_id INTEGER REFERENCES sale_line(id),
    user_id      INTEGER REFERENCES app_user(id)
);
CREATE INDEX serial_move_serial_idx ON serial_move(serial_id);
CREATE INDEX serial_move_sale_line_idx ON serial_move(sale_line_id);

-- Codes scanned on a draft receipt; they become serials when it is validated.
CREATE TABLE receipt_serial (
    id         INTEGER PRIMARY KEY,
    receipt_id INTEGER NOT NULL REFERENCES receipt(id) ON DELETE CASCADE,
    product_id INTEGER NOT NULL REFERENCES product(id),
    code       TEXT NOT NULL UNIQUE
);
CREATE INDEX receipt_serial_receipt_idx ON receipt_serial(receipt_id);

-- Serials found during an inventory count.
CREATE TABLE inventory_serial (
    id           INTEGER PRIMARY KEY,
    inventory_id INTEGER NOT NULL REFERENCES inventory(id) ON DELETE CASCADE,
    serial_id    INTEGER NOT NULL REFERENCES serial(id),
    product_id   INTEGER NOT NULL REFERENCES product(id),
    user_id      INTEGER REFERENCES app_user(id),
    UNIQUE (inventory_id, serial_id)
);
"#;

// in_transit: sent by a transfer, not received yet (catalog::MIGRATION_2 added it).
pub const STATES: [&str; 6] = ["in_stock", "sold", "returned_supplier", "defective", "lost", "in_transit"];

pub fn tracks(conn: &Connection, product_id: i64) -> Result<bool> {
    Ok(conn
        .prepare_cached(
            "SELECT COALESCE(t.track_serials, 0) FROM product p LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1",
        )?
        .query_row([product_id], |r| r.get(0))
        .optional()?
        .unwrap_or(false))
}

// IMEIs are printed in groups and sometimes typed: spaces go, letters are upper case.
pub fn clean_code(code: &str) -> Result<String> {
    let c = code.split_whitespace().collect::<String>().to_uppercase();
    match c.len() {
        0 => user_err("serial_required"),
        n if n > 64 => user_err("bad_serial"),
        _ => Ok(c),
    }
}

fn product_name(conn: &Connection, product_id: i64) -> Result<String> {
    Ok(conn.query_row("SELECT name FROM product WHERE id = ?1", [product_id], |r| r.get(0))?)
}

fn log(conn: &Connection, serial_id: i64, state: &str, reason: &str, reference: Option<String>, sale_line_id: Option<i64>, user_id: Option<i64>) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO serial_move (serial_id, date, state, reason, ref, sale_line_id, user_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?
    .execute(params![serial_id, now(), state, reason, reference, sale_line_id, user_id])?;
    Ok(())
}

fn find(conn: &Connection, code: &str) -> Result<Option<(i64, i64, i64, String)>> {
    Ok(conn
        .prepare_cached("SELECT id, product_id, store_id, state FROM serial WHERE code = ?1")?
        .query_row([code], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?)
}

// The ids of these codes, each of this product, in this store and in this state.
fn take(conn: &Connection, product_id: i64, store_id: i64, codes: &[String], states: &[&str]) -> Result<Vec<i64>> {
    let mut out = Vec::with_capacity(codes.len());
    for (i, code) in codes.iter().enumerate() {
        if codes[..i].contains(code) {
            return user_err(format!("serial_duplicate:{code}"));
        }
        match find(conn, code)? {
            None => return user_err(format!("serial_unknown:{code}")),
            Some((_, p, _, _)) if p != product_id => return user_err(format!("serial_other_article:{code}")),
            Some((id, _, s, st)) if s == store_id && states.contains(&st.as_str()) => out.push(id),
            Some(_) => return user_err(format!("serial_not_available:{code}")),
        }
    }
    Ok(out)
}

fn clean_all(codes: &[String]) -> Result<Vec<String>> {
    codes.iter().map(|c| clean_code(c)).collect()
}

fn codes_of(v: &Value) -> Result<Vec<String>> {
    match v {
        Value::Null => Ok(vec![]),
        Value::Array(a) => clean_all(&a.iter().map(|c| c.as_str().unwrap_or_default().to_string()).collect::<Vec<_>>()),
        _ => user_err("bad_serial"),
    }
}

fn whole(qty: f64) -> Result<usize> {
    if qty.fract() != 0.0 || qty < 0.0 {
        return user_err("whole_qty");
    }
    Ok(qty as usize)
}

fn move_for(conn: &Connection, product_id: i64, store_id: i64, qty: f64, reason: &str, reference: Option<String>, user_id: Option<i64>) -> Result<()> {
    let location = crate::stock::store_location(conn, store_id)?;
    let cost: i64 = conn.query_row("SELECT cost_price FROM product WHERE id = ?1", [product_id], |r| r.get(0))?;
    let mut m = Move::new(product_id, location, qty, reason);
    m.unit_cost = Some(cost);
    m.reference = reference;
    m.user_id = user_id;
    m.serials = true;
    crate::stock::add_move(conn, &m)?;
    Ok(())
}

// A code that would also find an article at the till cannot be a serial.
fn check_new(conn: &Connection, code: &str) -> Result<()> {
    if find(conn, code)?.is_some() {
        return user_err(format!("serial_known:{code}"));
    }
    let barcode: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM product_barcode WHERE code = ?1)", [code], |r| r.get(0))?;
    if barcode {
        return user_err(format!("serial_is_a_barcode:{code}"));
    }
    Ok(())
}

fn warranty_of(conn: &Connection, product_id: i64) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(t.warranty_months, 0) FROM product p LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1",
        [product_id],
        |r| r.get(0),
    )?)
}

// ---------- article flags ----------

// (track_serials, warranty_months) sent with the template; the stored values when the screen sends none.
pub fn flags(conn: &Connection, template_id: Option<i64>, args: &Value) -> Result<(bool, i64)> {
    let stored: (bool, i64) = match template_id {
        Some(id) => conn
            .query_row("SELECT track_serials, warranty_months FROM product_template WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?
            .unwrap_or((false, 0)),
        None => (false, 0),
    };
    let t = &args["template"];
    Ok((t["track_serials"].as_bool().unwrap_or(stored.0), t["warranty_months"].as_i64().unwrap_or(stored.1)))
}

pub fn check_flags(conn: &Connection, t: &crate::catalog::Template, variants: &[crate::catalog::Variant], track: bool, months: i64) -> Result<()> {
    if !(0..=120).contains(&months) {
        return user_err("bad_warranty");
    }
    if !track {
        return Ok(());
    }
    if t.uom != "unit" || t.by_weight {
        return user_err("serials_unit_only");
    }
    if t.track_lots {
        return user_err("serials_not_with_lots");
    }
    if variants.iter().any(|v| v.initial_qty != 0.0) {
        return user_err("serials_need_receipt");
    }
    if let Some(id) = t.id {
        let (was, stock): (bool, bool) = conn.query_row(
            "SELECT track_serials, EXISTS (SELECT 1 FROM stock_quant q JOIN product p ON p.id = q.product_id
                                          WHERE p.template_id = ?1 AND abs(q.qty) > 1e-9)
             FROM product_template WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if !was && stock {
            return user_err("serials_need_zero_stock");
        }
    }
    Ok(())
}

pub fn set_flags(conn: &Connection, template_id: i64, track: bool, months: i64) -> Result<()> {
    conn.execute("UPDATE product_template SET track_serials = ?1, warranty_months = ?2 WHERE id = ?3", params![track, months, template_id])?;
    Ok(())
}

// ---------- receipts ----------

pub fn receipt_add(conn: &Connection, store_id: i64, receipt_id: i64, product_id: i64, code: &str) -> Result<String> {
    crate::stock::draft_receipt(conn, store_id, receipt_id)?;
    if !tracks(conn, product_id)? {
        return user_err("not_serial_article");
    }
    let code = clean_code(code)?;
    check_new(conn, &code)?;
    let draft: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM receipt_serial WHERE code = ?1)", [&code], |r| r.get(0))?;
    if draft {
        return user_err(format!("serial_duplicate:{code}"));
    }
    conn.execute("INSERT INTO receipt_serial (receipt_id, product_id, code) VALUES (?1, ?2, ?3)", params![receipt_id, product_id, code])?;
    Ok(code)
}

pub fn receipt_remove(conn: &Connection, store_id: i64, receipt_id: i64, code: &str) -> Result<()> {
    crate::stock::draft_receipt(conn, store_id, receipt_id)?;
    conn.execute("DELETE FROM receipt_serial WHERE receipt_id = ?1 AND code = ?2", params![receipt_id, clean_code(code)?])?;
    Ok(())
}

pub fn cancel_receipt(conn: &Connection, receipt_id: i64) -> Result<()> {
    conn.execute("DELETE FROM receipt_serial WHERE receipt_id = ?1", [receipt_id])?;
    Ok(())
}

// Draft: the codes scanned so far; validated: the serials received and what became of them.
pub fn receipt_serials(conn: &Connection, receipt_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT product_id, code, NULL AS state, NULL AS receipt_line_id FROM receipt_serial WHERE receipt_id = ?1
         UNION ALL SELECT product_id, code, state, receipt_line_id FROM serial WHERE receipt_id = ?1
         ORDER BY 1, 2",
        [receipt_id],
    )
}

// Before the moves of a validation: each serial article has exactly as many codes as units received.
pub fn check_receipt(conn: &Connection, receipt_id: i64) -> Result<()> {
    let counts: Vec<(String, f64, f64)> = conn
        .prepare(
            "SELECT p.name, (SELECT COALESCE(SUM(qty + free_qty), 0) FROM receipt_line WHERE receipt_id = ?1 AND product_id = p.id),
                    (SELECT COUNT(*) FROM receipt_serial WHERE receipt_id = ?1 AND product_id = p.id)
             FROM product p JOIN product_template t ON t.id = p.template_id
             WHERE t.track_serials = 1 AND p.id IN (SELECT product_id FROM receipt_line WHERE receipt_id = ?1
                                                   UNION SELECT product_id FROM receipt_serial WHERE receipt_id = ?1)",
        )?
        .query_map([receipt_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (name, qty, n) in counts {
        whole(qty)?;
        if qty != n {
            return user_err(format!("serial_count:{name}"));
        }
    }
    Ok(())
}

// After the moves: the scanned codes become serials in stock, given to the lines in order.
pub fn receive(conn: &Connection, store_id: i64, receipt_id: i64, user_id: Option<i64>) -> Result<()> {
    let lines: Vec<(i64, i64, f64)> = conn
        .prepare(
            "SELECT rl.id, rl.product_id, rl.qty + rl.free_qty FROM receipt_line rl
             JOIN product p ON p.id = rl.product_id JOIN product_template t ON t.id = p.template_id
             WHERE rl.receipt_id = ?1 AND t.track_serials = 1 ORDER BY rl.id",
        )?
        .query_map([receipt_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (line_id, product_id, qty) in lines {
        let codes: Vec<(i64, String)> = conn
            .prepare("SELECT id, code FROM receipt_serial WHERE receipt_id = ?1 AND product_id = ?2 ORDER BY id LIMIT ?3")?
            .query_map(params![receipt_id, product_id, whole(qty)? as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let months = warranty_of(conn, product_id)?;
        for (draft_id, code) in codes {
            conn.execute("DELETE FROM receipt_serial WHERE id = ?1", [draft_id])?;
            check_new(conn, &code)?;
            conn.execute(
                "INSERT INTO serial (product_id, code, store_id, receipt_id, receipt_line_id, warranty_months)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![product_id, code, store_id, receipt_id, line_id, months],
            )?;
            log(conn, conn.last_insert_rowid(), "in_stock", "receipt", Some(format!("receipt:{receipt_id}")), None, user_id)?;
        }
    }
    Ok(())
}

// Goods sent back to the supplier: each returned line (line, product, qty) of a serial article takes as many of the
// codes, received on this receipt and still here, in stock or set aside as defective. Every code must be used.
// Gives, per line, how many of them were defective (already out of the stock).
pub fn supplier_return(conn: &Connection, store_id: i64, receipt_id: i64, lines: &[(i64, i64, f64)], codes: &[String], user_id: Option<i64>) -> Result<Vec<usize>> {
    let mut pool = clean_all(codes)?;
    let mut defective = Vec::with_capacity(lines.len());
    for &(_, product_id, qty) in lines {
        defective.push(0);
        if !tracks(conn, product_id)? {
            continue;
        }
        let mut mine = vec![];
        let mut i = 0;
        while i < pool.len() && mine.len() < whole(qty)? {
            if find(conn, &pool[i])?.is_some_and(|s| s.1 == product_id) {
                mine.push(pool.remove(i));
            } else {
                i += 1;
            }
        }
        if mine.len() != whole(qty)? {
            return user_err(format!("serial_count:{}", product_name(conn, product_id)?));
        }
        for id in take(conn, product_id, store_id, &mine, &["in_stock", "defective"])? {
            let (from, state): (Option<i64>, String) =
                conn.query_row("SELECT receipt_id, state FROM serial WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if from != Some(receipt_id) {
                let code: String = conn.query_row("SELECT code FROM serial WHERE id = ?1", [id], |r| r.get(0))?;
                return user_err(format!("serial_not_on_receipt:{code}"));
            }
            if state == "defective" {
                *defective.last_mut().unwrap() += 1;
            }
            conn.execute("UPDATE serial SET state = 'returned_supplier' WHERE id = ?1", [id])?;
            log(conn, id, "returned_supplier", "supplier_return", Some(format!("receipt:{receipt_id}")), None, user_id)?;
        }
    }
    if let Some(code) = pool.first() {
        return user_err(format!("serial_other_article:{code}"));
    }
    Ok(defective)
}

// ---------- till ----------

// A serial in stock here scans as its article, one unit; the barcode of a serial article asks which serial.
pub fn till_scan(conn: &Connection, store_id: i64, code: &str) -> Result<Value> {
    if let Some(scan) = crate::catalog::scan(conn, code)? {
        let track = tracks(conn, scan.product_id)?;
        let mut v = json!(scan);
        v["track_serials"] = json!(track);
        return Ok(v);
    }
    let Ok(code) = clean_code(code) else { return Ok(Value::Null) };
    let Some((_, product_id, store, state)) = find(conn, &code)? else { return Ok(Value::Null) };
    if store != store_id || state != "in_stock" {
        return user_err(format!("serial_not_available:{code}"));
    }
    let (name, name_ar, uom): (String, Option<String>, String) = conn.query_row(
        "SELECT p.name, p.name_ar, t.uom FROM product p JOIN product_template t ON t.id = p.template_id
         WHERE p.id = ?1 AND p.active = 1 AND t.active = 1",
        [product_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()?
    .ok_or_else(|| Error::User("unknown_product".into()))?;
    Ok(json!({ "product_id": product_id, "name": name, "name_ar": name_ar, "qty": 1.0, "label_total": null, "by_weight": false,
               "uom": uom, "weighed": false, "track_serials": true, "serial": code }))
}

pub fn available(conn: &Connection, store_id: i64, product_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT s.code, s.warranty_months, r.date AS received FROM serial s LEFT JOIN receipt r ON r.id = s.receipt_id
         WHERE s.product_id = ?1 AND s.store_id = ?2 AND s.state = 'in_stock' ORDER BY s.id",
        params![product_id, store_id],
    )
}

// The codes of each line of a sale (args.sale.lines[i].serials): exactly qty serials in stock here per serial line.
pub fn sale_codes(conn: &Connection, store_id: i64, lines: &[(i64, &str, f64, bool)], args: &Value) -> Result<Vec<Vec<String>>> {
    let mut out: Vec<Vec<String>> = Vec::with_capacity(lines.len());
    for (i, &(product_id, name, qty, track)) in lines.iter().enumerate() {
        if !track {
            out.push(vec![]);
            continue;
        }
        let codes = codes_of(&args["sale"]["lines"][i]["serials"])?;
        if codes.len() != whole(qty)? {
            return user_err(format!("serials_required:{name}"));
        }
        if let Some(c) = codes.iter().find(|c| out.iter().flatten().any(|o| o == *c)) {
            return user_err(format!("serial_duplicate:{c}"));
        }
        take(conn, product_id, store_id, &codes, &["in_stock"])?;
        out.push(codes);
    }
    Ok(out)
}

pub fn sell(conn: &Connection, codes: &[String], sale_line_id: i64, sale_id: i64, customer_id: Option<i64>, user_id: Option<i64>) -> Result<()> {
    let at = crate::db::local_now();
    for code in codes {
        let Some((id, ..)) = find(conn, code)? else { return user_err(format!("serial_unknown:{code}")) };
        let months: i64 = conn.query_row("SELECT warranty_months FROM serial WHERE id = ?1", [id], |r| r.get(0))?;
        let until = (months > 0)
            .then(|| at.date().checked_add_months(chrono::Months::new(months as u32)))
            .flatten()
            .map(|d| d.format("%Y-%m-%d").to_string());
        conn.execute(
            "UPDATE serial SET state = 'sold', sale_line_id = ?2, customer_id = ?3, sold_at = ?4, warranty_until = ?5 WHERE id = ?1",
            params![id, sale_line_id, customer_id, at.format("%Y-%m-%d %H:%M:%S").to_string(), until],
        )?;
        log(conn, id, "sold", "sale", Some(format!("sale:{sale_id}")), Some(sale_line_id), user_id)?;
    }
    Ok(())
}

// The serials given back on a refund line (args.refund.lines[].serials, all of the line when none and the
// quantity takes them all) and whether the cashier marked them defective.
pub fn refund_codes(conn: &Connection, line_id: i64, qty: f64, args: &Value) -> Result<(Vec<String>, bool)> {
    let raw = args["refund"]["lines"]
        .as_array()
        .and_then(|a| a.iter().find(|l| l["line_id"].as_i64() == Some(line_id) && l["qty"].as_f64().is_some_and(|q| q != 0.0)))
        .cloned()
        .unwrap_or(Value::Null);
    let sold: Vec<String> = conn
        .prepare("SELECT code FROM serial WHERE sale_line_id = ?1 AND state = 'sold' ORDER BY id")?
        .query_map([line_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut codes = codes_of(&raw["serials"])?;
    if codes.is_empty() && whole(qty)? == sold.len() {
        codes = sold.clone();
    }
    let name: String = conn.query_row("SELECT name FROM sale_line WHERE id = ?1", [line_id], |r| r.get(0))?;
    if codes.len() != whole(qty)? {
        return user_err(format!("serials_required:{name}"));
    }
    for (i, c) in codes.iter().enumerate() {
        if !sold.contains(c) || codes[..i].contains(c) {
            return user_err(format!("serial_not_on_ticket:{c}"));
        }
    }
    Ok((codes, raw["defective"].as_bool().unwrap_or(false)))
}

// Back in the refunding store, in stock or set aside as defective. The sale stays in serial_move.
pub fn refund(conn: &Connection, codes: &[String], refund_line_id: i64, refund_id: i64, store_id: i64, defective: bool, user_id: Option<i64>) -> Result<()> {
    let state = if defective { "defective" } else { "in_stock" };
    for code in codes {
        let Some((id, ..)) = find(conn, code)? else { return user_err(format!("serial_unknown:{code}")) };
        conn.execute(
            "UPDATE serial SET state = ?2, store_id = ?3, sale_line_id = NULL, customer_id = NULL, sold_at = NULL, warranty_until = NULL
             WHERE id = ?1",
            params![id, state, store_id],
        )?;
        log(conn, id, state, "refund", Some(format!("sale:{refund_id}")), Some(refund_line_id), user_id)?;
    }
    Ok(())
}

// The serials of a ticket line (sold or given back on it), with the warranty end while still sold.
pub fn line_serials(conn: &Connection, sale_line_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT DISTINCT s.code, CASE WHEN s.sale_line_id = ?1 THEN s.warranty_until END AS warranty_until
         FROM serial_move m JOIN serial s ON s.id = m.serial_id WHERE m.sale_line_id = ?1 ORDER BY s.code",
        [sale_line_id],
    )
}

// An invoice made later for a ticket without customer names the buyer of its serials.
pub fn set_customer(conn: &Connection, sale_id: i64, customer_id: i64) -> Result<()> {
    conn.execute(
        "UPDATE serial SET customer_id = ?2
         WHERE customer_id IS NULL AND state = 'sold' AND sale_line_id IN (SELECT id FROM sale_line WHERE sale_id = ?1)",
        params![sale_id, customer_id],
    )?;
    Ok(())
}

// ---------- adjustments and inventories ----------

// Out: the named serials leave the stock, defective (breakage, expired) or lost (theft, internal use, correction).
// In (a positive correction): defective, lost or returned serials come back, unknown codes are created.
pub fn adjust(conn: &Connection, store_id: i64, user_id: Option<i64>, product_id: i64, qty: f64, reason: &str, codes: &[String]) -> Result<()> {
    if !crate::stock::ADJUST_REASONS.contains(&reason) {
        return user_err("reason_required");
    }
    if qty == 0.0 || !qty.is_finite() {
        return user_err("bad_qty");
    }
    let qty = if reason == "correction" { qty } else { -qty.abs() };
    let codes = clean_all(codes)?;
    if codes.len() != whole(qty.abs())? {
        return user_err(format!("serials_required:{}", product_name(conn, product_id)?));
    }
    let tx = conn.unchecked_transaction()?;
    if qty < 0.0 {
        let state = if ["breakage", "expired"].contains(&reason) { "defective" } else { "lost" };
        for id in take(&tx, product_id, store_id, &codes, &["in_stock"])? {
            tx.execute("UPDATE serial SET state = ?2 WHERE id = ?1", params![id, state])?;
            log(&tx, id, state, reason, None, None, user_id)?;
        }
    } else {
        for (i, code) in codes.iter().enumerate() {
            if codes[..i].contains(code) {
                return user_err(format!("serial_duplicate:{code}"));
            }
            let id = match find(&tx, code)? {
                None => {
                    check_new(&tx, code)?;
                    tx.execute(
                        "INSERT INTO serial (product_id, code, store_id, state, warranty_months) VALUES (?1, ?2, ?3, 'in_stock', ?4)",
                        params![product_id, code, store_id, warranty_of(&tx, product_id)?],
                    )?;
                    tx.last_insert_rowid()
                }
                Some((_, p, _, _)) if p != product_id => return user_err(format!("serial_other_article:{code}")),
                Some((id, _, _, state)) if ["defective", "lost", "returned_supplier"].contains(&state.as_str()) => {
                    tx.execute("UPDATE serial SET state = 'in_stock', store_id = ?2 WHERE id = ?1", params![id, store_id])?;
                    id
                }
                Some(_) => return user_err(format!("serial_not_available:{code}")),
            };
            log(&tx, id, "in_stock", reason, None, None, user_id)?;
        }
    }
    move_for(&tx, product_id, store_id, qty, reason, None, user_id)?;
    tx.commit()?;
    Ok(())
}

// A serial found during the count: in stock here, and counted once.
pub fn count_scan(conn: &Connection, store_id: i64, inventory_id: i64, code: &str, user_id: Option<i64>) -> Result<Option<i64>> {
    let Ok(code) = clean_code(code) else { return Ok(None) };
    let Some((id, product_id, store, state)) = find(conn, &code)? else { return Ok(None) };
    if store != store_id || state != "in_stock" {
        return user_err(format!("serial_not_available:{code}"));
    }
    let added = conn.execute(
        "INSERT OR IGNORE INTO inventory_serial (inventory_id, serial_id, product_id, user_id) VALUES (?1, ?2, ?3, ?4)",
        params![inventory_id, id, product_id, user_id],
    )?;
    if added == 0 {
        return user_err(format!("serial_already_counted:{code}"));
    }
    Ok(Some(product_id))
}

pub fn count_undo(conn: &Connection, inventory_id: i64, product_id: i64, user_id: Option<i64>) -> Result<()> {
    conn.execute(
        "DELETE FROM inventory_serial WHERE id = (SELECT MAX(id) FROM inventory_serial
                                                  WHERE inventory_id = ?1 AND product_id = ?2 AND user_id IS ?3)",
        params![inventory_id, product_id, user_id],
    )?;
    Ok(())
}

pub fn count_reset(conn: &Connection, inventory_id: i64, product_id: i64) -> Result<()> {
    conn.execute("DELETE FROM inventory_serial WHERE inventory_id = ?1 AND product_id = ?2", params![inventory_id, product_id])?;
    Ok(())
}

// Validation of a counted serial article: the serials in stock that nobody scanned are lost.
pub fn count_validate(conn: &Connection, store_id: i64, inventory_id: i64, product_id: i64, user_id: Option<i64>) -> Result<bool> {
    let missing: Vec<i64> = conn
        .prepare(
            "SELECT id FROM serial WHERE product_id = ?1 AND store_id = ?2 AND state = 'in_stock'
               AND id NOT IN (SELECT serial_id FROM inventory_serial WHERE inventory_id = ?3)",
        )?
        .query_map(params![product_id, store_id, inventory_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if missing.is_empty() {
        return Ok(false);
    }
    let reference = Some(format!("inventory:{inventory_id}"));
    for &id in &missing {
        conn.execute("UPDATE serial SET state = 'lost' WHERE id = ?1", [id])?;
        log(conn, id, "lost", "inventory", reference.clone(), None, user_id)?;
    }
    move_for(conn, product_id, store_id, -(missing.len() as f64), "inventory", reference, user_id)?;
    Ok(true)
}

// ---------- transfers between stores ----------

// The codes of a serial line of a draft transfer: one per unit, in stock in the sending store.
pub fn transfer_pick(conn: &Connection, store_id: i64, transfer_id: i64, product_id: i64, qty: f64, codes: &[String]) -> Result<()> {
    let codes = clean_all(codes)?;
    if codes.len() != whole(qty)? {
        return user_err(format!("serials_required:{}", product_name(conn, product_id)?));
    }
    for (id, code) in take(conn, product_id, store_id, &codes, &["in_stock"])?.into_iter().zip(&codes) {
        let added = conn.execute(
            "INSERT OR IGNORE INTO transfer_serial (transfer_id, serial_id, product_id) VALUES (?1, ?2, ?3)",
            params![transfer_id, id, product_id],
        )?;
        if added == 0 {
            return user_err(format!("serial_duplicate:{code}"));
        }
    }
    Ok(())
}

// (product_id, code) of the serials of a transfer, in the order they were picked.
pub fn transfer_codes(conn: &Connection, transfer_id: i64) -> Result<Vec<(i64, String)>> {
    Ok(conn
        .prepare("SELECT x.product_id, s.code FROM transfer_serial x JOIN serial s ON s.id = x.serial_id WHERE x.transfer_id = ?1 ORDER BY x.rowid")?
        .query_map([transfer_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

// Sent: each serial must still be in stock in the sending store (one may have been sold since the draft).
pub fn transfer_send(conn: &Connection, store_id: i64, transfer_id: i64, user_id: Option<i64>) -> Result<()> {
    let reference = Some(format!("transfer:{transfer_id}"));
    for (product_id, code) in transfer_codes(conn, transfer_id)? {
        let id = take(conn, product_id, store_id, &[code], &["in_stock"])?[0];
        conn.execute("UPDATE serial SET state = 'in_transit' WHERE id = ?1", [id])?;
        log(conn, id, "in_transit", "transfer", reference.clone(), None, user_id)?;
    }
    Ok(())
}

// Received: the serials are in stock in the receiving store.
pub fn transfer_receive(conn: &Connection, to_store_id: i64, transfer_id: i64, user_id: Option<i64>) -> Result<()> {
    let reference = Some(format!("transfer:{transfer_id}"));
    let ids: Vec<i64> = conn
        .prepare("SELECT serial_id FROM transfer_serial WHERE transfer_id = ?1 ORDER BY rowid")?
        .query_map([transfer_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ids {
        let n = conn.execute("UPDATE serial SET state = 'in_stock', store_id = ?2 WHERE id = ?1 AND state = 'in_transit'", params![id, to_store_id])?;
        if n == 0 {
            let code: String = conn.query_row("SELECT code FROM serial WHERE id = ?1", [id], |r| r.get(0))?;
            return user_err(format!("serial_not_available:{code}"));
        }
        log(conn, id, "in_stock", "transfer", reference.clone(), None, user_id)?;
    }
    Ok(())
}

// ---------- turning the tracking on for an article that has stock ----------

// What must be scanned: per variant and store, the units in stock now.
pub fn register_needs(conn: &Connection, template_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT p.id AS product_id, p.name, p.name_ar, l.store_id, st.name AS store, SUM(q.qty) AS qty
         FROM stock_quant q JOIN location l ON l.id = q.location_id JOIN product p ON p.id = q.product_id
         JOIN store st ON st.id = l.store_id
         WHERE p.template_id = ?1 AND l.kind = 'internal'
         GROUP BY p.id, l.store_id HAVING abs(SUM(q.qty)) > 1e-9
         ORDER BY p.id, st.name",
        [template_id],
    )
}

// lines: (product_id, store_id, codes). Every unit in stock gets its serial; the quantities do not move.
// Then the article is followed by serial number.
pub fn register(conn: &Connection, template_id: i64, months: i64, lines: &[(i64, i64, Vec<String>)], user_id: Option<i64>) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    let tpl: Option<(String, bool, bool, bool, bool)> = tx
        .query_row(
            "SELECT uom, by_weight, track_lots, track_serials, service FROM product_template WHERE id = ?1",
            [template_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((uom, by_weight, lots, already, service)) = tpl else { return user_err("unknown_template") };
    if already {
        return user_err("serials_already_on");
    }
    if uom != "unit" || by_weight || service {
        return user_err("serials_unit_only");
    }
    if lots {
        return user_err("serials_not_with_lots");
    }
    if !(0..=120).contains(&months) {
        return user_err("bad_warranty");
    }
    let in_transit: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM stock_quant q JOIN location l ON l.id = q.location_id JOIN product p ON p.id = q.product_id
                        WHERE p.template_id = ?1 AND l.kind = 'transit' AND abs(q.qty) > 1e-9)",
        [template_id],
        |r| r.get(0),
    )?;
    if in_transit {
        return user_err("serials_transfer_pending");
    }
    let needs = register_needs(&tx, template_id)?;
    for l in lines {
        if !needs.iter().any(|n| n["product_id"].as_i64() == Some(l.0) && n["store_id"].as_i64() == Some(l.1)) && !l.2.is_empty() {
            return user_err(format!("serial_count:{}", product_name(&tx, l.0)?));
        }
    }
    let mut seen: Vec<String> = vec![];
    for n in &needs {
        let (product_id, store_id, qty) = (n["product_id"].as_i64().unwrap_or(0), n["store_id"].as_i64().unwrap_or(0), n["qty"].as_f64().unwrap_or(0.0));
        let name = n["name"].as_str().unwrap_or_default().to_string();
        if qty < 0.0 {
            return user_err(format!("serials_negative_stock:{name}"));
        }
        let given = lines.iter().filter(|l| l.0 == product_id && l.1 == store_id).flat_map(|l| l.2.iter().cloned()).collect::<Vec<_>>();
        let codes = clean_all(&given)?;
        if qty.fract() != 0.0 || codes.len() != qty as usize {
            return user_err(format!("serial_count:{name}"));
        }
        for code in codes {
            if seen.contains(&code) {
                return user_err(format!("serial_duplicate:{code}"));
            }
            check_new(&tx, &code)?;
            tx.execute(
                "INSERT INTO serial (product_id, code, store_id, state, warranty_months) VALUES (?1, ?2, ?3, 'in_stock', ?4)",
                params![product_id, code, store_id, months],
            )?;
            log(&tx, tx.last_insert_rowid(), "in_stock", "registration", Some(format!("template:{template_id}")), None, user_id)?;
            seen.push(code);
        }
    }
    set_flags(&tx, template_id, true, months)?;
    tx.commit()?;
    Ok(seen.len())
}

// ---------- look-up ----------

const LIST: &str = "SELECT s.id, s.code, s.product_id, p.name, p.name_ar, s.state, s.store_id, st.name AS store,
        s.receipt_id, r.date AS received, COALESCE(sp.name, r.supplier) AS supplier, rl.unit_cost,
        s.sold_at, sl.sale_id, sl.unit_price AS sale_price, c.name AS customer, s.customer_id,
        s.warranty_months, s.warranty_until, s.state = 'sold' AND s.warranty_until >= ?1 AS under_warranty, s.notes
    FROM serial s JOIN product p ON p.id = s.product_id JOIN store st ON st.id = s.store_id
    LEFT JOIN receipt r ON r.id = s.receipt_id LEFT JOIN supplier sp ON sp.id = r.supplier_id
    LEFT JOIN receipt_line rl ON rl.id = s.receipt_line_id LEFT JOIN sale_line sl ON sl.id = s.sale_line_id
    LEFT JOIN customer c ON c.id = s.customer_id";

pub fn list(conn: &Connection, query: &str, product_id: Option<i64>, state: &str, store_id: Option<i64>) -> Result<Vec<Value>> {
    let code = query.split_whitespace().collect::<String>().to_uppercase();
    rows(
        conn,
        &format!(
            "{LIST} WHERE (?2 = '' OR s.code LIKE '%' || ?2 || '%' OR p.name LIKE ?3 OR p.name_ar LIKE ?3)
               AND (?4 IS NULL OR s.product_id = ?4) AND (?5 = '' OR s.state = ?5) AND (?6 IS NULL OR s.store_id = ?6)
             ORDER BY s.id DESC LIMIT 500"
        ),
        params![crate::stock::today(), code, format!("%{}%", query.trim()), product_id, state, store_id],
    )
}

pub fn get(conn: &Connection, code: &str) -> Result<Value> {
    let code = clean_code(code)?;
    let mut out = crate::stock::one(conn, &format!("{LIST} WHERE s.code = ?2"), params![crate::stock::today(), code])
        .map_err(|_| Error::User(format!("serial_unknown:{code}")))?;
    out["moves"] = json!(rows(
        conn,
        "SELECT m.date, m.state, m.reason, m.ref, sl.sale_id, u.name AS user_name FROM serial_move m
         LEFT JOIN sale_line sl ON sl.id = m.sale_line_id LEFT JOIN app_user u ON u.id = m.user_id
         WHERE m.serial_id = ?1 ORDER BY m.id",
        [out["id"].as_i64().unwrap_or(0)],
    )?);
    Ok(out)
}

pub fn save_notes(conn: &Connection, code: &str, notes: &Option<String>) -> Result<i64> {
    let code = clean_code(code)?;
    let Some((id, ..)) = find(conn, &code)? else { return user_err(format!("serial_unknown:{code}")) };
    conn.execute("UPDATE serial SET notes = ?2 WHERE id = ?1", params![id, crate::stock::clean(notes)])?;
    Ok(id)
}

#[derive(serde::Deserialize)]
struct RegisterLine {
    product_id: i64,
    store_id: i64,
    #[serde(default)]
    serials: Vec<String>,
}

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    run(conn, ctx, cmd, args).transpose()
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    let store = || session_store(ctx.store_id);
    Ok(Some(match cmd {
        "serial_list" => {
            require_any(ctx, &["stock.view", "product.edit"])?;
            let state = arg::<Option<String>>(args, "state")?.unwrap_or_default();
            if !state.is_empty() && !STATES.contains(&state.as_str()) {
                return user_err("bad_state");
            }
            json!(list(conn, &arg::<Option<String>>(args, "query")?.unwrap_or_default(), arg(args, "product_id")?, &state,
                       arg(args, "store_id")?)?)
        }
        "serial_get" => {
            require_any(ctx, &["stock.view"])?;
            get(conn, &arg::<String>(args, "code")?)?
        }
        "serial_available" => {
            require_any(ctx, &["pos.sell", "stock.view"])?;
            json!(available(conn, store()?, arg(args, "product_id")?)?)
        }
        "serial_notes" => {
            require(conn, ctx, "stock.adjust", args)?;
            let notes: Option<String> = arg(args, "notes")?;
            let id = save_notes(conn, &arg::<String>(args, "code")?, &notes)?;
            ctx.audit(conn, "serial.notes", id, json!({ "notes": notes }))?;
            Value::Null
        }
        "serial_register_needs" => {
            require_any(ctx, &["product.edit"])?;
            json!(register_needs(conn, arg(args, "template_id")?)?)
        }
        "serial_register" => {
            require(conn, ctx, "product.edit", args)?;
            require(conn, ctx, "stock.adjust", args)?;
            let template_id: i64 = arg(args, "template_id")?;
            let months = arg::<Option<i64>>(args, "warranty_months")?.unwrap_or(0);
            let lines: Vec<RegisterLine> = arg::<Option<Vec<RegisterLine>>>(args, "lines")?.unwrap_or_default();
            let lines: Vec<(i64, i64, Vec<String>)> = lines.into_iter().map(|l| (l.product_id, l.store_id, l.serials)).collect();
            let n = register(conn, template_id, months, &lines, Some(ctx.user_id))?;
            ctx.audit(conn, "serial.register", template_id, json!({ "serials": n, "warranty_months": months }))?;
            json!(n)
        }
        "receipt_serial_add" => {
            require(conn, ctx, "stock.receive", args)?;
            let rid: i64 = arg(args, "id")?;
            let product_id: i64 = arg(args, "product_id")?;
            let code = receipt_add(conn, store()?, rid, product_id, &arg::<String>(args, "code")?)?;
            ctx.audit(conn, "stock.receipt_serial_add", rid, json!({ "product_id": product_id, "code": code }))?;
            json!(code)
        }
        "receipt_serial_remove" => {
            require(conn, ctx, "stock.receive", args)?;
            let rid: i64 = arg(args, "id")?;
            let code: String = arg(args, "code")?;
            receipt_remove(conn, store()?, rid, &code)?;
            ctx.audit(conn, "stock.receipt_serial_remove", rid, json!({ "code": code }))?;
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
        phone: i64,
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

    // A shop with one phone followed by IMEI (12 months of warranty) and a till open.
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
        let mut t = T { conn, token: out["token"].as_str().unwrap().into(), phone: 0 };
        let tid = call(&t, "save_template", json!({
            "template": { "name": "Phone X", "tva_rate": 19, "uom": "unit", "track_serials": true, "warranty_months": 12 },
            "variants": [{ "sale_price": 5_000_000, "cost_price": 4_000_000, "barcodes": [{ "code": "PHONEX" }] }],
        }))
        .unwrap()["id"]
            .as_i64()
            .unwrap();
        t.phone = t.conn.query_row("SELECT id FROM product WHERE template_id = ?1", [tid], |r| r.get(0)).unwrap();
        call(&t, "session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        t
    }

    // The rule of the module: stock of a serial article in a store = its serials in stock there.
    fn consistent(t: &T) {
        let pairs: Vec<(i64, i64, f64, i64)> = t
            .conn
            .prepare(
                "SELECT p.id, st.id,
                        (SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q JOIN location l ON l.id = q.location_id
                         WHERE q.product_id = p.id AND l.store_id = st.id AND l.kind = 'internal'),
                        (SELECT COUNT(*) FROM serial s WHERE s.product_id = p.id AND s.store_id = st.id AND s.state = 'in_stock')
                 FROM product p JOIN product_template tp ON tp.id = p.template_id, store st WHERE tp.track_serials = 1",
            )
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        for (p, s, qty, n) in pairs {
            assert_eq!(qty, n as f64, "product {p} store {s}");
        }
    }

    fn state(t: &T, c: &str) -> String {
        t.conn.query_row("SELECT state FROM serial WHERE code = ?1", [c], |r| r.get(0)).unwrap()
    }

    fn stock(t: &T) -> f64 {
        crate::stock::qty_in_store(&t.conn, t.phone, 1).unwrap()
    }

    fn receive(t: &T, codes: &[&str]) -> i64 {
        let rid = call(&t, "receipt_save", json!({ "receipt": { "supplier": "Atlas",
            "lines": [{ "product_id": t.phone, "qty": codes.len(), "unit_cost": 4_000_000, "tva_rate": 0 }] } }))
        .unwrap()
        .as_i64()
        .unwrap();
        for c in codes {
            call(t, "receipt_serial_add", json!({ "id": rid, "product_id": t.phone, "code": c })).unwrap();
        }
        call(t, "receipt_validate", json!({ "id": rid })).unwrap();
        rid
    }

    fn sell(t: &T, uid: &str, codes: &[&str]) -> Result<Value> {
        let lines: Vec<Value> = codes.iter().map(|c| json!({ "product_id": t.phone, "qty": 1, "serials": [c] })).collect();
        call(t, "create_sale", json!({ "sale": { "uid": uid, "lines": lines, "customer_id": null, "discount": 0,
            "payments": [{ "method": "card", "amount": 5_000_000 * codes.len() as i64 }] } }))
    }

    #[test]
    fn receipt_needs_one_new_serial_per_unit() {
        let t = fresh();
        let rid = call(&t, "receipt_save", json!({ "receipt": { "supplier": "Atlas",
            "lines": [{ "product_id": t.phone, "qty": 3, "unit_cost": 4_000_000, "tva_rate": 0 }] } }))
        .unwrap()
        .as_i64()
        .unwrap();
        let add = |c: &str| call(&t, "receipt_serial_add", json!({ "id": rid, "product_id": t.phone, "code": c }));
        assert_eq!(add("3569 8701 2345 671").unwrap(), "356987012345671");
        add("356987012345672").unwrap();
        assert_eq!(code(add("356987012345672")), "serial_duplicate:356987012345672");
        assert_eq!(code(add("PHONEX")), "serial_is_a_barcode:PHONEX");
        assert_eq!(code(call(&t, "receipt_validate", json!({ "id": rid }))), "serial_count:Phone X");
        assert_eq!(stock(&t), 0.0, "a refused validation moves nothing");
        add("356987012345673").unwrap();
        call(&t, "receipt_validate", json!({ "id": rid })).unwrap();
        assert_eq!(stock(&t), 3.0);
        assert_eq!(state(&t, "356987012345671"), "in_stock");
        let r = call(&t, "receipt_get", json!({ "id": rid })).unwrap();
        assert_eq!(r["serials"].as_array().unwrap().len(), 3);
        assert_eq!(r["lines"][0]["track_serials"], 1);
        consistent(&t);

        // A code already received cannot come in again.
        let again = call(&t, "receipt_save", json!({ "receipt": { "supplier": "Atlas", "lines": [] } })).unwrap();
        let known = call(&t, "receipt_serial_add", json!({ "id": again, "product_id": t.phone, "code": "356987012345671" }));
        assert_eq!(code(known), "serial_known:356987012345671");
    }

    #[test]
    fn sale_and_refund_move_the_serial() {
        let t = fresh();
        let rid = receive(&t, &["IMEI1", "IMEI2"]);
        let scan = call(&t, "till_scan", json!({ "code": "imei1" })).unwrap();
        assert_eq!((scan["product_id"].as_i64(), scan["serial"].as_str()), (Some(t.phone), Some("IMEI1")));
        assert_eq!(call(&t, "till_scan", json!({ "code": "PHONEX" })).unwrap()["track_serials"], true);
        assert_eq!(call(&t, "serial_available", json!({ "product_id": t.phone })).unwrap().as_array().unwrap().len(), 2);

        let no_serial = call(&t, "create_sale", json!({ "sale": { "uid": "a", "lines": [{ "product_id": t.phone, "qty": 1 }],
            "customer_id": null, "payments": [{ "method": "card", "amount": 5_000_000 }] } }));
        assert_eq!(code(no_serial), "serials_required:Phone X");
        assert_eq!(code(sell(&t, "b", &["IMEI1", "IMEI1"])), "serial_duplicate:IMEI1");
        assert_eq!(code(sell(&t, "c", &["NOPE"])), "serial_unknown:NOPE");

        let sale = sell(&t, "d", &["IMEI1"]).unwrap()["id"].as_i64().unwrap();
        assert_eq!((state(&t, "IMEI1"), stock(&t)), ("sold".into(), 1.0));
        assert_eq!(code(call(&t, "till_scan", json!({ "code": "IMEI1" }))), "serial_not_available:IMEI1");
        assert_eq!(code(sell(&t, "e", &["IMEI1"])), "serial_not_available:IMEI1");
        let until = (crate::db::local_now().date() + chrono::Months::new(12)).format("%Y-%m-%d").to_string();
        let ticket = call(&t, "sale_ticket", json!({ "id": sale })).unwrap();
        assert_eq!(ticket["lines"][0]["serials"], json!([{ "code": "IMEI1", "warranty_until": until }]));
        let found = call(&t, "serial_get", json!({ "code": "imei1" })).unwrap();
        assert_eq!((found["sale_id"].as_i64(), found["under_warranty"].as_i64()), (Some(sale), Some(1)));
        assert_eq!(found["supplier"], "Atlas");
        consistent(&t);

        // Back in stock, then sold again and brought back broken.
        let line = ticket["lines"][0]["id"].as_i64().unwrap();
        let refund = |uid: &str, origin: i64, line: i64, extra: Value| {
            let mut l = json!({ "line_id": line, "qty": 1 });
            l.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            call(&t, "refund_sale", json!({ "refund": { "uid": uid, "origin_id": origin, "lines": [l] } }))
        };
        assert_eq!(code(refund("r0", sale, line, json!({ "serials": ["IMEI2"] }))), "serial_not_on_ticket:IMEI2");
        let back = refund("r1", sale, line, json!({})).unwrap()["id"].as_i64().unwrap();
        assert_eq!((state(&t, "IMEI1"), stock(&t)), ("in_stock".into(), 2.0));
        let printed = call(&t, "sale_ticket", json!({ "id": back })).unwrap();
        assert_eq!(printed["lines"][0]["serials"][0]["code"], "IMEI1");
        consistent(&t);

        let again = sell(&t, "f", &["IMEI1"]).unwrap()["id"].as_i64().unwrap();
        let line = call(&t, "sale_ticket", json!({ "id": again })).unwrap()["lines"][0]["id"].as_i64().unwrap();
        refund("r2", again, line, json!({ "defective": true })).unwrap();
        assert_eq!((state(&t, "IMEI1"), stock(&t)), ("defective".into(), 1.0));
        let history = call(&t, "serial_get", json!({ "code": "IMEI1" })).unwrap()["moves"].as_array().unwrap().len();
        assert_eq!(history, 5, "receipt, sale, refund, sale, refund");
        consistent(&t);

        // The broken phone goes back to its supplier: credited at its receipt cost, the stock does not move.
        let rline = call(&t, "receipt_get", json!({ "id": rid })).unwrap()["lines"][0]["id"].as_i64().unwrap();
        call(&t, "receipt_return", json!({ "id": rid, "lines": [{ "line_id": rline, "qty": 1 }], "serials": ["IMEI1"] })).unwrap();
        assert_eq!((state(&t, "IMEI1"), stock(&t)), ("returned_supplier".into(), 1.0));
        let credit: i64 = t.conn.query_row("SELECT CAST(-SUM(qty * unit_cost) AS INTEGER) FROM stock_move WHERE reason = 'supplier_return'", [], |r| r.get(0)).unwrap();
        assert_eq!(credit, 4_000_000);
        consistent(&t);
    }

    #[test]
    fn adjustments_name_the_serials() {
        let t = fresh();
        let rid = receive(&t, &["A1", "A2", "A3"]);
        let adjust = |qty: f64, reason: &str, serials: Value| {
            call(&t, "stock_adjust", json!({ "product_id": t.phone, "qty": qty, "reason": reason, "serials": serials }))
        };
        assert_eq!(code(adjust(1.0, "breakage", json!([]))), "serials_required:Phone X");
        assert_eq!(code(call(&t, "adjust_stock", json!({ "product_id": t.phone, "qty": -1, "reason": "correction" }))), "serials_required:Phone X");
        adjust(1.0, "breakage", json!(["A1"])).unwrap();
        adjust(1.0, "theft", json!(["A2"])).unwrap();
        assert_eq!((state(&t, "A1"), state(&t, "A2"), stock(&t)), ("defective".into(), "lost".into(), 1.0));
        assert_eq!(code(adjust(1.0, "theft", json!(["A2"]))), "serial_not_available:A2");
        // A repaired phone, and one found without papers, come in with a correction.
        adjust(2.0, "correction", json!(["A1", "B9"])).unwrap();
        assert_eq!((state(&t, "A1"), state(&t, "B9"), stock(&t)), ("in_stock".into(), "in_stock".into(), 3.0));
        consistent(&t);

        // Back to the supplier: only serials of that receipt.
        let line = call(&t, "receipt_get", json!({ "id": rid })).unwrap()["lines"][0]["id"].as_i64().unwrap();
        let ret = |serials: Value| call(&t, "receipt_return", json!({ "id": rid, "lines": [{ "line_id": line, "qty": 1 }], "serials": serials }));
        assert_eq!(code(ret(json!([]))), "serial_count:Phone X");
        assert_eq!(code(ret(json!(["B9"]))), "serial_not_on_receipt:B9");
        ret(json!(["A3"])).unwrap();
        assert_eq!((state(&t, "A3"), stock(&t)), ("returned_supplier".into(), 2.0));
        consistent(&t);

        t.conn.execute("INSERT INTO store (name) VALUES ('Annexe')", []).unwrap();
        let transfer = call(&t, "transfer_save", json!({ "transfer": { "id": null, "to_store_id": 2, "note": null,
            "lines": [{ "product_id": t.phone, "qty": 1 }] } }));
        assert_eq!(code(transfer), "serials_required:Phone X");
        let audit: i64 = t.conn.query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'stock.adjust'", [], |r| r.get(0)).unwrap();
        assert_eq!(audit, 3);
    }

    #[test]
    fn inventory_counts_serials_and_loses_the_missing() {
        let t = fresh();
        receive(&t, &["C1", "C2", "C3"]);
        let inv = call(&t, "inventory_create", json!({ "inventory": { "scope": "full" } })).unwrap().as_i64().unwrap();
        let typed = call(&t, "inventory_count", json!({ "id": inv, "product_id": t.phone, "qty": 3 }));
        assert_eq!(code(typed), "scan_the_serial");
        assert_eq!(code(call(&t, "inventory_scan", json!({ "id": inv, "code": "PHONEX" }))), "scan_the_serial");
        assert_eq!(call(&t, "inventory_lookup", json!({ "id": inv, "code": "c1" })).unwrap()["serial"], "C1");
        call(&t, "inventory_scan", json!({ "id": inv, "code": "C1" })).unwrap();
        call(&t, "inventory_scan", json!({ "id": inv, "code": "C2" })).unwrap();
        assert_eq!(code(call(&t, "inventory_scan", json!({ "id": inv, "code": "C2" }))), "serial_already_counted:C2");
        call(&t, "inventory_undo", json!({ "id": inv })).unwrap();
        call(&t, "inventory_scan", json!({ "id": inv, "code": "C2" })).unwrap();
        // Sold during the count: not lost.
        sell(&t, "s", &["C3"]).unwrap();
        call(&t, "inventory_validate", json!({ "id": inv, "not_counted": "keep" })).unwrap();
        assert_eq!((state(&t, "C1"), state(&t, "C3"), stock(&t)), ("in_stock".into(), "sold".into(), 2.0));
        consistent(&t);

        let inv = call(&t, "inventory_create", json!({ "inventory": { "scope": "full" } })).unwrap().as_i64().unwrap();
        call(&t, "inventory_scan", json!({ "id": inv, "code": "C2" })).unwrap();
        call(&t, "inventory_validate", json!({ "id": inv, "not_counted": "keep" })).unwrap();
        assert_eq!((state(&t, "C1"), state(&t, "C2"), stock(&t)), ("lost".into(), "in_stock".into(), 1.0));
        consistent(&t);
    }

    #[test]
    fn flag_only_on_unit_articles_without_stock() {
        let t = fresh();
        let save = |template: Value, variants: Value| call(&t, "save_template", json!({ "template": template, "variants": variants }));
        let v = json!([{ "sale_price": 100 }]);
        let kg = save(json!({ "name": "Olives", "tva_rate": 9, "uom": "kg", "by_weight": true, "track_serials": true }), v.clone());
        assert_eq!(code(kg), "serials_unit_only");
        let lots = save(json!({ "name": "Câble", "tva_rate": 19, "uom": "unit", "track_lots": true, "track_serials": true }), v.clone());
        assert_eq!(code(lots), "serials_not_with_lots");
        let opening = save(json!({ "name": "Tablette", "tva_rate": 19, "uom": "unit", "track_serials": true }),
                           json!([{ "sale_price": 100, "initial_qty": 2 }]));
        assert_eq!(code(opening), "serials_need_receipt");

        let tid = save(json!({ "name": "Coque", "tva_rate": 19, "uom": "unit" }), json!([{ "sale_price": 100, "initial_qty": 2 }]))
            .unwrap()["id"]
            .as_i64()
            .unwrap();
        let got = call(&t, "get_template", json!({ "id": tid })).unwrap();
        assert_eq!((got["template"]["track_serials"].as_bool(), got["template"]["warranty_months"].as_i64()), (Some(false), Some(0)));
        let mut variants = got["variants"].clone();
        variants[0]["initial_qty"] = json!(0);
        let on = save(json!({ "id": tid, "name": "Coque", "tva_rate": 19, "uom": "unit", "track_serials": true }), variants.clone());
        assert_eq!(code(on), "serials_need_zero_stock");
        // Saved without the flags (an older screen): the stored ones stay.
        let phone_tid: i64 = t.conn.query_row("SELECT template_id FROM product WHERE id = ?1", [t.phone], |r| r.get(0)).unwrap();
        let phone = call(&t, "get_template", json!({ "id": phone_tid })).unwrap();
        let mut plain = phone["template"].clone();
        plain.as_object_mut().unwrap().retain(|k, _| k != "track_serials" && k != "warranty_months");
        save(plain, phone["variants"].clone()).unwrap();
        assert!(tracks(&t.conn, t.phone).unwrap());
        assert_eq!(warranty_of(&t.conn, t.phone).unwrap(), 12);
    }

    fn annexe(t: &T) -> i64 {
        t.conn.execute("INSERT INTO store (name) VALUES ('Annexe')", []).unwrap();
        let id = t.conn.last_insert_rowid();
        t.conn.execute("INSERT INTO user_store (user_id, store_id) SELECT id, ?1 FROM app_user", [id]).unwrap();
        id
    }

    #[test]
    fn serials_travel_with_a_transfer() {
        let t = fresh();
        receive(&t, &["T1", "T2", "T3"]);
        let to = annexe(&t);
        let save = |serials: Value, qty: i64| call(&t, "transfer_save", json!({ "transfer": { "id": null, "to_store_id": to, "note": null,
            "lines": [{ "product_id": t.phone, "qty": qty, "serials": serials }] } }));
        assert_eq!(code(save(json!(["T1"]), 2)), "serials_required:Phone X");
        assert_eq!(code(save(json!(["T1", "T1"]), 2)), "serial_duplicate:T1");
        assert_eq!(code(save(json!(["NOPE"]), 1)), "serial_unknown:NOPE");
        let id = save(json!(["t1", "T2"]), 2).unwrap().as_i64().unwrap();
        let got = call(&t, "transfer_get", json!({ "id": id })).unwrap();
        assert_eq!(got["lines"][0]["serials"], json!(["T1", "T2"]));
        // Sold before the transfer leaves: the sending refuses it.
        sell(&t, "s", &["T2"]).unwrap();
        assert_eq!(code(call(&t, "transfer_send", json!({ "id": id }))), "serial_not_available:T2");
        let id = call(&t, "transfer_save", json!({ "transfer": { "id": id, "to_store_id": to, "note": null,
            "lines": [{ "product_id": t.phone, "qty": 2, "serials": ["T1", "T3"] }] } })).unwrap().as_i64().unwrap();
        call(&t, "transfer_send", json!({ "id": id })).unwrap();
        assert_eq!((state(&t, "T1"), stock(&t)), ("in_transit".into(), 0.0));
        assert_eq!(code(sell(&t, "s2", &["T1"])), "serial_not_available:T1");
        consistent(&t);
        call(&t, "transfer_receive", json!({ "id": id })).unwrap();
        let store_of = |c: &str| -> i64 { t.conn.query_row("SELECT store_id FROM serial WHERE code = ?1", [c], |r| r.get(0)).unwrap() };
        assert_eq!((state(&t, "T1"), store_of("T1"), store_of("T3")), ("in_stock".into(), to, to));
        assert_eq!(crate::stock::qty_in_store(&t.conn, t.phone, to).unwrap(), 2.0);
        consistent(&t);
        let moves = call(&t, "serial_get", json!({ "code": "T1" })).unwrap()["moves"].clone();
        let reasons: Vec<(&str, &str)> = moves.as_array().unwrap().iter().map(|m| (m["state"].as_str().unwrap(), m["reason"].as_str().unwrap())).collect();
        assert_eq!(reasons, [("in_stock", "receipt"), ("in_transit", "transfer"), ("in_stock", "transfer")]);
        assert_eq!(moves[2]["ref"], format!("transfer:{id}"));
    }

    #[test]
    fn tracking_turned_on_for_an_article_with_stock() {
        let t = fresh();
        let to = annexe(&t);
        let tid = call(&t, "save_template", json!({ "template": { "name": "Galaxy A15", "tva_rate": 19, "uom": "unit" },
            "variants": [{ "sale_price": 3_000_000, "cost_price": 2_500_000, "initial_qty": 2 }] })).unwrap()["id"].as_i64().unwrap();
        let galaxy: i64 = t.conn.query_row("SELECT id FROM product WHERE template_id = ?1", [tid], |r| r.get(0)).unwrap();
        // One more in the annexe, and one move to see that nothing moves afterwards.
        let loc = crate::stock::store_location(&t.conn, to).unwrap();
        crate::stock::add_move(&t.conn, &crate::stock::Move::new(galaxy, loc, 1.0, "correction")).unwrap();
        let moves_before: i64 = t.conn.query_row("SELECT COUNT(*) FROM stock_move", [], |r| r.get(0)).unwrap();
        let needs = call(&t, "serial_register_needs", json!({ "template_id": tid })).unwrap();
        let pairs: Vec<(i64, f64)> = needs.as_array().unwrap().iter().map(|n| (n["store_id"].as_i64().unwrap(), n["qty"].as_f64().unwrap())).collect();
        assert_eq!(pairs, [(to, 1.0), (1, 2.0)], "{needs}");
        let register = |main: Value, other: Value| call(&t, "serial_register", json!({ "template_id": tid, "warranty_months": 6,
            "lines": [{ "product_id": galaxy, "store_id": 1, "serials": main }, { "product_id": galaxy, "store_id": to, "serials": other }] }));
        assert_eq!(code(register(json!(["G1"]), json!(["G3"]))), "serial_count:Galaxy A15");
        assert_eq!(code(register(json!(["G1", "G2"]), json!(["G2"]))), "serial_duplicate:G2");
        assert_eq!(code(register(json!(["G1", "IMEI-OLD"]), json!(["PHONEX"]))), "serial_is_a_barcode:PHONEX");
        assert!(!tracks(&t.conn, galaxy).unwrap(), "a refused registration changes nothing");
        assert_eq!(register(json!(["G1", "g2"]), json!(["G3"])).unwrap(), 3);
        assert!(tracks(&t.conn, galaxy).unwrap());
        let moves_after: i64 = t.conn.query_row("SELECT COUNT(*) FROM stock_move", [], |r| r.get(0)).unwrap();
        assert_eq!((moves_after, crate::stock::qty_in_store(&t.conn, galaxy, 1).unwrap()), (moves_before, 2.0));
        let g2 = call(&t, "serial_get", json!({ "code": "G2" })).unwrap();
        assert_eq!((g2["store_id"].as_i64(), g2["warranty_months"].as_i64(), g2["moves"][0]["reason"].as_str()), (Some(1), Some(6), Some("registration")));
        consistent(&t);
        assert_eq!(code(register(json!(["G1", "G2"]), json!(["G3"]))), "serials_already_on");
        // From now on it sells by serial.
        let sale = call(&t, "create_sale", json!({ "sale": { "uid": "g", "lines": [{ "product_id": galaxy, "qty": 1, "serials": ["G1"] }],
            "customer_id": null, "payments": [{ "method": "card", "amount": 3_000_000 }] } }));
        sale.unwrap();
        assert_eq!(state(&t, "G1"), "sold");
        consistent(&t);
    }

    #[test]
    fn typing_a_count_for_a_serial_article_is_refused() {
        let t = fresh();
        receive(&t, &["K1"]);
        let inv = call(&t, "inventory_create", json!({ "inventory": { "scope": "full" } })).unwrap().as_i64().unwrap();
        for mode in ["add", "set"] {
            let typed = call(&t, "inventory_count", json!({ "id": inv, "product_id": t.phone, "qty": 1, "mode": mode }));
            assert_eq!(code(typed), "scan_the_serial");
        }
    }
}
