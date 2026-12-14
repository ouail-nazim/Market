// Product sheets: what an article did (sales, margins, purchases, price changes), internal barcodes for
// articles without one, and the shelf labels to print again when a price changes.
use crate::api::arg;
use crate::auth::{require, require_any, Ctx};
use crate::db::{now, user_err, Result};
use crate::stock::{rows, session_store};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

pub const MIGRATION: &str = r#"
-- Every change of a sale price: who, when, from where (article form, supplier invoice, import).
CREATE TABLE price_change (
    id         INTEGER PRIMARY KEY,
    product_id INTEGER NOT NULL REFERENCES product(id) ON DELETE CASCADE,
    date       TEXT NOT NULL,
    old_price  INTEGER NOT NULL,
    new_price  INTEGER NOT NULL,
    user_id    INTEGER REFERENCES app_user(id),
    source     TEXT NOT NULL DEFAULT 'article'
);
CREATE INDEX price_change_product_idx ON price_change(product_id, date);

-- Shelf labels to print in a store: a new article, or a price changed since the last label.
-- old_price: the price on the label still on the shelf.
CREATE TABLE label_queue (
    product_id INTEGER NOT NULL REFERENCES product(id) ON DELETE CASCADE,
    store_id   INTEGER NOT NULL REFERENCES store(id),
    reason     TEXT NOT NULL DEFAULT 'price' CHECK (reason IN ('price', 'new')),
    old_price  INTEGER,
    date       TEXT NOT NULL,
    PRIMARY KEY (product_id, store_id)
);

-- Content of one unit (1.5 l, 500 g): the label shows the price per kg or per litre.
ALTER TABLE product ADD COLUMN net_qty REAL;
ALTER TABLE product ADD COLUMN net_uom TEXT CHECK (net_uom IN ('g', 'kg', 'ml', 'l'));

INSERT OR IGNORE INTO setting (key, value) VALUES ('internal_barcode_next', '1');
"#;

// Called wherever a sale price changes. The label already on the shelf keeps its first price, so a price
// changed twice before printing still shows the right "was" price, and a price put back needs no label.
pub fn record_price(conn: &Connection, product_id: i64, old: i64, new: i64, user_id: Option<i64>, source: &str) -> Result<()> {
    if old == new {
        return Ok(());
    }
    let date = now();
    conn.execute(
        "INSERT INTO price_change (product_id, date, old_price, new_price, user_id, source) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![product_id, date, old, new, user_id, source],
    )?;
    conn.execute(
        "INSERT INTO label_queue (product_id, store_id, reason, old_price, date)
         SELECT ?1, id, 'price', ?2, ?3 FROM store WHERE active = 1
         ON CONFLICT (product_id, store_id) DO UPDATE SET date = excluded.date",
        params![product_id, old, date],
    )?;
    conn.execute(
        "DELETE FROM label_queue WHERE product_id = ?1 AND reason = 'price' AND old_price = ?2",
        params![product_id, new],
    )?;
    Ok(())
}

// A new article needs its first label in every store.
pub fn queue_new(conn: &Connection, product_id: i64) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO label_queue (product_id, store_id, reason, date)
         SELECT ?1, id, 'new', ?2 FROM store WHERE active = 1",
        params![product_id, now()],
    )?;
    Ok(())
}

// ---------- internal barcodes ----------

fn setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn.query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

// GS1 keeps 20 to 29 for in-store codes; the scales use two of them, internal codes take the first one left.
pub fn internal_prefix(conn: &Connection) -> Result<String> {
    let used = [setting(conn, "scale_prefix_weight")?, setting(conn, "scale_prefix_price")?];
    (20..30)
        .map(|p| p.to_string())
        .find(|p| !used.iter().any(|u| u.as_deref() == Some(p.as_str())))
        .map_or_else(|| user_err("no_internal_prefix"), Ok)
}

// A new EAN-13 nobody uses: prefix + 10-digit counter + check digit.
pub fn next_internal_code(conn: &Connection) -> Result<String> {
    let prefix = internal_prefix(conn)?;
    let mut n: i64 = setting(conn, "internal_barcode_next")?.and_then(|s| s.parse().ok()).unwrap_or(1).max(1);
    loop {
        let code = crate::catalog::ean13(&format!("{prefix}{n:010}"));
        n += 1;
        let taken: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM product_barcode WHERE code = ?1)", [&code], |r| r.get(0))?;
        if !taken {
            conn.execute("INSERT OR REPLACE INTO setting (key, value) VALUES ('internal_barcode_next', ?1)", [n.to_string()])?;
            return Ok(code);
        }
    }
}

// Active articles nobody can scan: no barcode and no scale code.
pub fn missing_codes(conn: &Connection) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT p.id, p.template_id, p.name, p.name_ar, p.sale_price, t.uom, t.by_weight, c.name AS category, c.name_ar AS category_ar
         FROM product p JOIN product_template t ON t.id = p.template_id LEFT JOIN category c ON c.id = t.category_id
         WHERE p.active = 1 AND p.scale_code IS NULL
           AND NOT EXISTS (SELECT 1 FROM product_barcode b WHERE b.product_id = p.id)
         ORDER BY p.name LIMIT 1000",
        [],
    )
}

// Gives an internal code to each of these articles that still has none. Returns how many got one.
pub fn fill_internal_codes(conn: &Connection, product_ids: &[i64]) -> Result<Vec<Value>> {
    let tx = conn.unchecked_transaction()?;
    let mut done = vec![];
    for id in product_ids {
        let missing: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM product WHERE id = ?1)
                AND NOT EXISTS (SELECT 1 FROM product_barcode WHERE product_id = ?1)",
            [id],
            |r| r.get(0),
        )?;
        if missing {
            let code = next_internal_code(&tx)?;
            tx.execute("INSERT INTO product_barcode (product_id, code, qty) VALUES (?1, ?2, 1)", params![id, code])?;
            queue_new(&tx, *id)?;
            done.push(json!({ "product_id": id, "code": code }));
        }
    }
    tx.commit()?;
    Ok(done)
}

// ---------- shelf labels ----------

// What a label shows, with the price of this store (store price list, running price-list deal).
pub fn label_data(conn: &Connection, store_id: i64, product_ids: &[i64]) -> Result<Vec<Value>> {
    let mut out = vec![];
    for id in product_ids {
        let row = rows(
            conn,
            "SELECT p.id, p.name, p.name_ar, p.sale_price, p.net_qty, p.net_uom, p.scale_code, t.uom, t.by_weight, t.tva_rate,
                    b.name AS brand, b.name_ar AS brand_ar, ps.shelf,
                    (SELECT code FROM product_barcode WHERE product_id = p.id ORDER BY qty <> 1, id LIMIT 1) AS barcode
             FROM product p JOIN product_template t ON t.id = p.template_id LEFT JOIN brand b ON b.id = t.brand_id
             LEFT JOIN product_store ps ON ps.product_id = p.id AND ps.store_id = ?2
             WHERE p.id = ?1",
            params![id, store_id],
        )?;
        let Some(mut row) = row.into_iter().next() else { continue };
        let price = crate::catalog::price_for(conn, *id, Some(store_id), None, 1.0)?;
        row["price"] = json!(price);
        out.push(row);
    }
    Ok(out)
}

pub fn label_queue(conn: &Connection, store_id: i64) -> Result<Vec<Value>> {
    rows(
        conn,
        "SELECT q.product_id, q.reason, q.old_price, q.date, p.name, p.name_ar, p.sale_price, p.template_id,
                ps.shelf, c.name AS category, c.name_ar AS category_ar
         FROM label_queue q JOIN product p ON p.id = q.product_id JOIN product_template t ON t.id = p.template_id
         LEFT JOIN category c ON c.id = t.category_id
         LEFT JOIN product_store ps ON ps.product_id = q.product_id AND ps.store_id = q.store_id
         WHERE q.store_id = ?1 AND p.active = 1 AND t.service = 0
         ORDER BY COALESCE(ps.shelf, 'zzz'), p.name",
        [store_id],
    )
}

// Articles to pick from when printing labels by hand: by name, barcode, category or shelf.
pub fn label_search(conn: &Connection, store_id: i64, query: &str, category_id: Option<i64>, shelf: &str) -> Result<Vec<Value>> {
    let q = query.trim();
    let shelf = shelf.trim();
    rows(
        conn,
        "WITH RECURSIVE sub(id, depth) AS (
             SELECT ?3, 0 UNION ALL SELECT c.id, sub.depth + 1 FROM category c JOIN sub ON c.parent_id = sub.id WHERE sub.depth < 20)
         SELECT p.id AS product_id, p.name, p.name_ar, p.sale_price, p.template_id, ps.shelf, c.name AS category, c.name_ar AS category_ar
         FROM product p JOIN product_template t ON t.id = p.template_id LEFT JOIN category c ON c.id = t.category_id
         LEFT JOIN product_store ps ON ps.product_id = p.id AND ps.store_id = ?5
         WHERE p.active = 1
           AND (?3 IS NULL OR t.category_id IN (SELECT id FROM sub))
           AND (?4 = '' OR ps.shelf = ?4 OR ps.shelf LIKE ?4 || '-%')
           AND (?1 = '' OR p.name LIKE ?2 OR p.name_ar LIKE ?2 OR p.scale_code = ?1
                OR p.id IN (SELECT product_id FROM product_barcode WHERE code = ?1))
         ORDER BY COALESCE(ps.shelf, 'zzz'), p.name LIMIT 500",
        params![q, format!("%{q}%"), category_id, shelf, store_id],
    )
}

pub fn labels_printed(conn: &Connection, store_id: i64, product_ids: &[i64]) -> Result<usize> {
    let mut n = 0;
    for id in product_ids {
        n += conn.execute("DELETE FROM label_queue WHERE store_id = ?1 AND product_id = ?2", params![store_id, id])?;
    }
    Ok(n)
}

// ---------- product sheet ----------

// Net amount of a sale line after its share of the ticket discount, like the reports.
const NET: &str = "(l.total - CASE WHEN s.subtotal > 0 THEN s.discount * l.total * 1.0 / s.subtotal ELSE 0 END)";

fn sales_block(conn: &Connection, ids: &str, store_id: Option<i64>, today: chrono::NaiveDate) -> Result<Value> {
    let day = |n: i64| (today - chrono::Duration::days(n)).format("%Y-%m-%d").to_string();
    let first_month = {
        use chrono::Datelike;
        let m = today.year() * 12 + today.month0() as i32 - 11;
        format!("{:04}-{:02}-01", m / 12, m % 12 + 1)
    };
    let tomorrow = day(-1);
    let base = format!(
        "FROM sale s JOIN sale_line l ON l.sale_id = s.id
         WHERE l.product_id IN ({ids}) AND s.date >= ?1 AND s.date < ?2 AND (?3 IS NULL OR s.store_id = ?3)"
    );
    let totals = |from: &str| -> Result<Value> {
        Ok(rows(
            conn,
            &format!(
                "SELECT COALESCE(SUM(l.qty), 0) AS qty, CAST(ROUND(COALESCE(SUM({NET}), 0)) AS INTEGER) AS net,
                        CAST(ROUND(COALESCE(SUM({NET} * 100.0 / (100 + l.tva_rate)), 0)) AS INTEGER) AS ht,
                        CAST(ROUND(COALESCE(SUM(l.qty * l.unit_cost), 0)) AS INTEGER) AS cost,
                        COUNT(DISTINCT s.id) AS tickets {base}"
            ),
            params![from, tomorrow, store_id],
        )?
        .remove(0))
    };
    let months = rows(
        conn,
        &format!(
            "SELECT substr(s.date, 1, 7) AS month, SUM(l.qty) AS qty, CAST(ROUND(SUM({NET})) AS INTEGER) AS net,
                    CAST(ROUND(SUM({NET} * 100.0 / (100 + l.tva_rate))) AS INTEGER) AS ht,
                    CAST(ROUND(SUM(l.qty * l.unit_cost)) AS INTEGER) AS cost {base} GROUP BY 1 ORDER BY 1"
        ),
        params![first_month, tomorrow, store_id],
    )?;
    let weeks = rows(
        conn,
        &format!("SELECT substr(s.date, 1, 10) AS day, SUM(l.qty) AS qty {base} GROUP BY 1 ORDER BY 1"),
        params![day(27), tomorrow, store_id],
    )?;
    let last_sale: Option<String> = conn
        .query_row(
            &format!(
                "SELECT MAX(s.date) FROM sale s JOIN sale_line l ON l.sale_id = s.id
                 WHERE l.product_id IN ({ids}) AND s.kind = 'sale' AND (?1 IS NULL OR s.store_id = ?1)"
            ),
            [store_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(json!({
        "d30": totals(&day(29))?, "d90": totals(&day(89))?, "months": months, "days": weeks, "last_sale": last_sale,
    }))
}

pub struct SheetAccess {
    pub sales: bool,
    pub purchases: bool,
}

pub fn product_sheet(conn: &Connection, template_id: i64, product_id: Option<i64>, store_id: Option<i64>, access: &SheetAccess) -> Result<Value> {
    let variants = rows(
        conn,
        "SELECT p.id, p.name, p.name_ar, p.sale_price, p.cost_price, p.stock_qty, p.net_qty, p.net_uom, p.active, p.scale_code,
                (SELECT code FROM product_barcode WHERE product_id = p.id ORDER BY qty <> 1, id LIMIT 1) AS barcode
         FROM product p WHERE p.template_id = ?1 ORDER BY p.id",
        [template_id],
    )?;
    if variants.is_empty() {
        return user_err("unknown_template");
    }
    let ids: Vec<i64> = variants
        .iter()
        .filter_map(|v| v["id"].as_i64())
        .filter(|id| product_id.is_none_or(|p| p == *id))
        .collect();
    if ids.is_empty() {
        return user_err("unknown_variant");
    }
    // Only integers from the database go into the list.
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let mut template = rows(
        conn,
        "SELECT t.id, t.name, t.name_ar, t.uom, t.by_weight, t.tva_rate, t.max_price, t.image, t.active, t.track_serials,
                c.name AS category, c.name_ar AS category_ar, b.name AS brand, b.name_ar AS brand_ar, t.service,
                se.name AS season, se.name_ar AS season_ar
         FROM product_template t LEFT JOIN category c ON c.id = t.category_id LEFT JOIN brand b ON b.id = t.brand_id
         LEFT JOIN season se ON se.id = t.season_id
         WHERE t.id = ?1",
        [template_id],
    )?
    .remove(0);
    // One variant shown: its own legal max price when it has one.
    if let [only] = ids[..] {
        template["max_price"] = json!(crate::catalog::max_price(conn, only)?);
    }
    let stores = rows(
        conn,
        &format!(
            "SELECT s.id, s.name,
                    COALESCE((SELECT SUM(q.qty) FROM stock_quant q JOIN location l ON l.id = q.location_id
                              WHERE l.store_id = s.id AND l.kind = 'internal' AND q.product_id IN ({list})), 0) AS qty,
                    (SELECT GROUP_CONCAT(DISTINCT ps.shelf) FROM product_store ps WHERE ps.store_id = s.id AND ps.product_id IN ({list})) AS shelf,
                    (SELECT MIN(ps.last_counted) FROM product_store ps WHERE ps.store_id = s.id AND ps.product_id IN ({list})) AS last_counted,
                    (SELECT SUM(r.min_qty) FROM reorder_rule r WHERE r.store_id = s.id AND r.product_id IN ({list})) AS min_qty
             FROM store s WHERE s.active = 1 ORDER BY s.id"
        ),
        [],
    )?;
    let today = crate::db::local_now().date();
    let sales = if access.sales { sales_block(conn, &list, store_id, today)? } else { Value::Null };
    let (purchases, suppliers) = if access.purchases {
        (
            rows(
                conn,
                &format!(
                    "SELECT r.id AS receipt_id, substr(COALESCE(r.validated, r.date), 1, 10) AS date, sp.name AS supplier,
                            r.invoice_number, p.name AS variant, rl.qty, rl.free_qty, rl.unit_cost, rl.price, rl.discount, rl.tva_rate
                     FROM receipt_line rl JOIN receipt r ON r.id = rl.receipt_id JOIN product p ON p.id = rl.product_id
                     LEFT JOIN supplier sp ON sp.id = r.supplier_id
                     WHERE rl.product_id IN ({list}) AND r.state = 'done'
                     ORDER BY COALESCE(r.validated, r.date) DESC, rl.id DESC LIMIT 200"
                ),
                [],
            )?,
            rows(
                conn,
                &format!(
                    "SELECT s.id, s.name, s.phone, x.ref, x.last_price, x.pack_qty, x.last_date, x.preferred, p.name AS variant
                     FROM supplier_product x JOIN supplier s ON s.id = x.supplier_id JOIN product p ON p.id = x.product_id
                     WHERE x.product_id IN ({list}) ORDER BY x.preferred DESC, x.last_date DESC"
                ),
                [],
            )?,
        )
    } else {
        (vec![], vec![])
    };
    let prices = rows(
        conn,
        &format!(
            "SELECT c.date, c.old_price, c.new_price, c.source, u.name AS user_name, p.name AS variant
             FROM price_change c JOIN product p ON p.id = c.product_id LEFT JOIN app_user u ON u.id = c.user_id
             WHERE c.product_id IN ({list}) ORDER BY c.date DESC, c.id DESC LIMIT 200"
        ),
        [],
    )?;
    let promotions = rows(
        conn,
        &format!(
            "SELECT DISTINCT pr.id, pr.name, pr.kind, pr.value, pr.date_from, pr.date_to
             FROM promotion pr JOIN promotion_target x ON x.promotion_id = pr.id
             JOIN product p ON p.id IN ({list}) JOIN product_template t ON t.id = p.template_id
             WHERE pr.active = 1 AND (pr.date_to IS NULL OR pr.date_to >= ?1)
               AND ((x.kind = 'product' AND x.target_id = p.id) OR (x.kind = 'template' AND x.target_id = t.id)
                    OR (x.kind = 'category' AND x.target_id = t.category_id)
                    OR (x.kind = 'brand' AND x.target_id = t.brand_id))
             ORDER BY pr.date_from"
        ),
        [today.format("%Y-%m-%d").to_string()],
    )?;
    let queued = match store_id {
        Some(s) => conn.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM label_queue WHERE store_id = ?1 AND product_id IN ({list}))"),
            [s],
            |r| r.get::<_, bool>(0),
        )?,
        None => false,
    };
    Ok(json!({
        "template": template, "variants": variants, "stores": stores, "sales": sales,
        "purchases": if access.purchases { json!(purchases) } else { Value::Null },
        "suppliers": if access.purchases { json!(suppliers) } else { Value::Null },
        "prices": prices, "promotions": promotions, "label_queued": queued,
    }))
}

// A blind count in progress: no quantity of its articles in the sheet for the people who may not validate it.
fn hide_blind_sheet(conn: &Connection, ctx: &Ctx, sheet: &mut Value) -> Result<()> {
    let ids: Vec<i64> = sheet["variants"].as_array().into_iter().flatten().filter_map(|v| v["id"].as_i64()).collect();
    if let Some(s) = ctx.store_id {
        let hidden = crate::stock::blind_products(conn, ctx, s)?;
        if let Some(items) = sheet["variants"].as_array_mut() {
            crate::stock::hide_blind(items, &hidden, "id", &["stock_qty"]);
        }
    }
    for store in sheet["stores"].as_array_mut().into_iter().flatten() {
        let hidden = crate::stock::blind_products(conn, ctx, store["id"].as_i64().unwrap_or(0))?;
        if ids.iter().any(|id| hidden.contains(id)) {
            store["qty"] = Value::Null;
            store["blind"] = json!(true);
        }
    }
    Ok(())
}

// ---------- commands ----------

const READ: &[&str] = &["stock.view", "product.edit", "product.price", "product.import"];

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    run(conn, ctx, cmd, args).transpose()
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    let store = || session_store(ctx.store_id);
    Ok(Some(match cmd {
        "product_sheet" => {
            require_any(ctx, READ)?;
            let access = SheetAccess {
                sales: ctx.can("report.sales") || ctx.can("product.price"),
                purchases: ctx.can("purchase.view") || ctx.can("product.price"),
            };
            let all_stores = arg::<Option<bool>>(args, "all_stores")?.unwrap_or(false);
            let store_id = if all_stores { None } else { ctx.store_id };
            let mut sheet = product_sheet(conn, arg(args, "template_id")?, arg(args, "product_id")?, store_id, &access)?;
            hide_blind_sheet(conn, ctx, &mut sheet)?;
            sheet
        }
        "internal_code" => {
            require(conn, ctx, "product.edit", args)?;
            json!(next_internal_code(conn)?)
        }
        "missing_codes" => {
            require_any(ctx, READ)?;
            json!(missing_codes(conn)?)
        }
        "fill_internal_codes" => {
            require(conn, ctx, "product.edit", args)?;
            let ids: Vec<i64> = arg(args, "product_ids")?;
            let done = fill_internal_codes(conn, &ids)?;
            ctx.audit(conn, "product.internal_codes", done.len(), json!({ "codes": done }))?;
            json!(done)
        }
        "label_queue" => {
            require_any(ctx, &["product.labels"])?;
            json!(label_queue(conn, store()?)?)
        }
        "label_search" => {
            require_any(ctx, &["product.labels"])?;
            json!(label_search(
                conn,
                store()?,
                &arg::<Option<String>>(args, "query")?.unwrap_or_default(),
                arg(args, "category_id")?,
                &arg::<Option<String>>(args, "shelf")?.unwrap_or_default(),
            )?)
        }
        "label_data" => {
            require_any(ctx, &["product.labels"])?;
            json!(label_data(conn, store()?, &arg::<Vec<i64>>(args, "product_ids")?)?)
        }
        "labels_printed" => {
            require_any(ctx, &["product.labels"])?;
            json!(labels_printed(conn, store()?, &arg::<Vec<i64>>(args, "product_ids")?)?)
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{save_template, PackCode, Template, Variant};

    fn db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute("INSERT INTO store (id, name) VALUES (1, 'Centre'), (2, 'Gare')", []).unwrap();
        conn
    }

    fn article(conn: &Connection, name: &str, price: i64, codes: &[&str]) -> (i64, i64) {
        let t = Template {
            id: None, name: name.into(), name_ar: None, category_id: None, brand_id: None, tva_rate: 19, uom: "unit".into(),
            by_weight: false, track_lots: false, max_price: None, image: None, active: true,
        };
        let v = Variant {
            id: None, value_ids: vec![], sale_price: price, cost_price: price / 2, scale_code: None, active: true,
            barcodes: codes.iter().map(|c| PackCode { code: c.to_string(), qty: 1.0, label: None }).collect(),
            initial_qty: 0.0, name: String::new(), stock_qty: 0.0, net_qty: None, net_uom: None, max_price: None,
        };
        let (tid, _) = save_template(conn, &t, &[v], Some(1), None).unwrap();
        let pid = conn.query_row("SELECT id FROM product WHERE template_id = ?1", [tid], |r| r.get(0)).unwrap();
        (tid, pid)
    }

    fn queue(conn: &Connection, store: i64) -> Vec<(i64, String, Option<i64>)> {
        conn.prepare("SELECT product_id, reason, old_price FROM label_queue WHERE store_id = ?1 ORDER BY product_id")
            .unwrap()
            .query_map([store], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn price_change_queues_a_label_with_the_shelf_price() {
        let conn = db();
        let (_, pid) = article(&conn, "Huile 1L", 25000, &["6130000000015"]);
        assert_eq!(queue(&conn, 1), vec![(pid, "new".to_string(), None)]);
        labels_printed(&conn, 1, &[pid]).unwrap();
        labels_printed(&conn, 2, &[pid]).unwrap();

        record_price(&conn, pid, 25000, 26000, None, "article").unwrap();
        record_price(&conn, pid, 26000, 27000, None, "receipt").unwrap();
        // The shelf still shows 250 DA: that is the "was" price.
        assert_eq!(queue(&conn, 1), vec![(pid, "price".to_string(), Some(25000))]);
        assert_eq!(queue(&conn, 2).len(), 1);
        labels_printed(&conn, 1, &[pid]).unwrap();
        assert!(queue(&conn, 1).is_empty());
        // Back to the price on the shelf of store 2: nothing to print there.
        record_price(&conn, pid, 27000, 25000, None, "article").unwrap();
        assert!(queue(&conn, 2).is_empty());
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM price_change WHERE product_id = ?1", [pid], |r| r.get(0)).unwrap();
        assert_eq!(n, 3);
    }

    #[test]
    fn internal_codes_are_valid_unique_and_skip_scale_prefixes() {
        let conn = db();
        conn.execute("UPDATE setting SET value = '20' WHERE key = 'scale_prefix_weight'", []).unwrap();
        let (_, a) = article(&conn, "Pain maison", 1500, &[]);
        let (_, b) = article(&conn, "Galette", 2000, &[]);
        let (_, c) = article(&conn, "Eau 1.5L", 4000, &["6130000000022"]);
        let missing: Vec<i64> = missing_codes(&conn).unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect();
        assert_eq!(missing, vec![b, a]);
        let done = fill_internal_codes(&conn, &[a, b, c]).unwrap();
        assert_eq!(done.len(), 2);
        let codes: Vec<String> = done.iter().map(|d| d["code"].as_str().unwrap().to_string()).collect();
        assert_ne!(codes[0], codes[1]);
        for code in &codes {
            assert!(code.starts_with("21") && crate::catalog::ean13_valid(code), "{code}");
            assert_eq!(crate::catalog::scan(&conn, code).unwrap().unwrap().qty, 1.0);
        }
        assert!(missing_codes(&conn).unwrap().is_empty());
    }

    #[test]
    fn sheet_hides_figures_without_the_rights() {
        let conn = db();
        let (tid, pid) = article(&conn, "Café 250g", 45000, &[]);
        record_price(&conn, pid, 45000, 48000, None, "article").unwrap();
        let all = product_sheet(&conn, tid, None, Some(1), &SheetAccess { sales: true, purchases: true }).unwrap();
        assert_eq!(all["prices"].as_array().unwrap().len(), 1);
        assert!(all["sales"]["d30"]["qty"].as_f64().is_some());
        assert!(all["label_queued"].as_bool().unwrap());
        let none = product_sheet(&conn, tid, None, Some(1), &SheetAccess { sales: false, purchases: false }).unwrap();
        assert!(none["sales"].is_null() && none["purchases"].is_null() && none["suppliers"].is_null());
    }
}
