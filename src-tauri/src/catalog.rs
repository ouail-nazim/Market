// Phase 2: catalogue. Templates and variants (`product`), barcodes and packs, scale labels, price lists,
// import and demo data. product.name, name_ar and tva_rate are copies of the template's: sync_names keeps them.
use crate::api::arg;
use crate::auth::{require, require_any, Ctx};
use crate::db::{user_err, Error, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

// Legal max price per variant (falls back to the template's); promotions on a whole article (template);
// promotion counters read through an index instead of scanning every sale line.
pub const MIGRATION: &str = r#"
ALTER TABLE product ADD COLUMN max_price INTEGER;
CREATE TABLE promotion_target_new (
    promotion_id INTEGER NOT NULL REFERENCES promotion(id) ON DELETE CASCADE,
    kind         TEXT NOT NULL CHECK (kind IN ('product', 'template', 'category', 'brand')),
    target_id    INTEGER NOT NULL,
    PRIMARY KEY (promotion_id, kind, target_id)
);
INSERT INTO promotion_target_new (promotion_id, kind, target_id) SELECT promotion_id, kind, target_id FROM promotion_target;
DROP TABLE promotion_target;
ALTER TABLE promotion_target_new RENAME TO promotion_target;
CREATE INDEX promotion_target_idx ON promotion_target(kind, target_id);
CREATE INDEX sale_line_promotion_idx ON sale_line(promotion_id, promo_discount) WHERE promotion_id IS NOT NULL;
"#;

// Services (sold, never stocked); Arabic brand names; serials travel between stores (state in_transit, rebuilt
// table for the new CHECK) and the serials chosen on each transfer.
pub const MIGRATION_2: &str = r#"
ALTER TABLE product_template ADD COLUMN service INTEGER NOT NULL DEFAULT 0;
ALTER TABLE brand ADD COLUMN name_ar TEXT;

CREATE TABLE serial_new (
    id              INTEGER PRIMARY KEY,
    product_id      INTEGER NOT NULL REFERENCES product(id),
    code            TEXT NOT NULL UNIQUE,
    store_id        INTEGER NOT NULL REFERENCES store(id),
    state           TEXT NOT NULL DEFAULT 'in_stock'
                    CHECK (state IN ('in_stock', 'sold', 'returned_supplier', 'defective', 'lost', 'in_transit')),
    receipt_id      INTEGER REFERENCES receipt(id),
    receipt_line_id INTEGER REFERENCES receipt_line(id),
    sale_line_id    INTEGER REFERENCES sale_line(id),
    customer_id     INTEGER REFERENCES customer(id),
    sold_at         TEXT,
    warranty_months INTEGER NOT NULL DEFAULT 0,
    warranty_until  TEXT,
    notes           TEXT
);
INSERT INTO serial_new SELECT id, product_id, code, store_id, state, receipt_id, receipt_line_id, sale_line_id, customer_id,
    sold_at, warranty_months, warranty_until, notes FROM serial;
DROP TABLE serial;
ALTER TABLE serial_new RENAME TO serial;
CREATE INDEX serial_product_idx ON serial(product_id, store_id, state);
CREATE INDEX serial_sale_line_idx ON serial(sale_line_id);

CREATE TABLE transfer_serial (
    transfer_id INTEGER NOT NULL REFERENCES transfer(id) ON DELETE CASCADE,
    serial_id   INTEGER NOT NULL REFERENCES serial(id),
    product_id  INTEGER NOT NULL REFERENCES product(id),
    PRIMARY KEY (transfer_id, serial_id)
);
"#;

// Seasons (collections) of clothing, shoes and bags: "Printemps-Été 2026", "Aïd 2026"…, one per article.
pub const MIGRATION_3: &str = r#"
CREATE TABLE season (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL UNIQUE COLLATE NOCASE,
    name_ar TEXT,
    active  INTEGER NOT NULL DEFAULT 1
);
ALTER TABLE product_template ADD COLUMN season_id INTEGER REFERENCES season(id);
CREATE INDEX product_template_season_idx ON product_template(season_id);
"#;

// Services (repairs, screen protector fitting, gift wrapping…) are sold at the till but never stocked.
pub fn is_service(conn: &Connection, product_id: i64) -> Result<bool> {
    Ok(conn
        .prepare_cached("SELECT COALESCE(t.service, 0) FROM product p LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1")?
        .query_row([product_id], |r| r.get(0))
        .optional()?
        .unwrap_or(false))
}

// Refused on every stock document (receipt, transfer, adjustment, count).
pub fn check_stocked(conn: &Connection, product_id: i64) -> Result<()> {
    if is_service(conn, product_id)? {
        let name: String = conn.query_row("SELECT name FROM product WHERE id = ?1", [product_id], |r| r.get(0))?;
        return user_err(format!("service_no_stock:{name}"));
    }
    Ok(())
}

// The service flag sent with the template (template.service); the stored one when the screen sends none.
pub fn service_flag(conn: &Connection, template_id: Option<i64>, args: &Value) -> Result<bool> {
    let stored: bool = match template_id {
        Some(id) => conn
            .query_row("SELECT service FROM product_template WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .unwrap_or(false),
        None => false,
    };
    Ok(args["template"]["service"].as_bool().unwrap_or(stored))
}

pub fn check_service(conn: &Connection, t: &Template, variants: &[Variant], service: bool, track_serials: bool) -> Result<()> {
    if !service {
        return Ok(());
    }
    if t.track_lots || track_serials || t.by_weight {
        return user_err("service_no_tracking");
    }
    if variants.iter().any(|v| v.initial_qty != 0.0) {
        return user_err("service_no_opening");
    }
    if let Some(id) = t.id {
        let stock: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM stock_quant q JOIN product p ON p.id = q.product_id WHERE p.template_id = ?1 AND abs(q.qty) > 1e-9)",
            [id],
            |r| r.get(0),
        )?;
        if stock {
            return user_err("service_has_stock");
        }
    }
    Ok(())
}

// A service has no average cost from receipts: its cost is the one typed on the article (0 when none).
pub fn set_service(conn: &Connection, template_id: i64, service: bool, variants: &[Variant]) -> Result<()> {
    conn.execute("UPDATE product_template SET service = ?1 WHERE id = ?2", params![service, template_id])?;
    if service {
        for v in variants.iter().filter(|v| v.id.is_some()) {
            conn.execute(
                "UPDATE product SET cost_price = ?1 WHERE id = ?2 AND template_id = ?3",
                params![v.cost_price.max(0), v.id, template_id],
            )?;
        }
        conn.execute(
            "DELETE FROM label_queue WHERE product_id IN (SELECT id FROM product WHERE template_id = ?1)",
            [template_id],
        )?;
    }
    Ok(())
}

// Legal max price of a variant: its own, else its template's. Needs `product p` and `product_template t` in the query.
pub const MAX_PRICE_SQL: &str = "COALESCE(NULLIF(p.max_price, 0), NULLIF(t.max_price, 0))";

pub fn max_price(conn: &Connection, product_id: i64) -> Result<Option<i64>> {
    Ok(conn
        .prepare_cached(&format!(
            "SELECT {MAX_PRICE_SQL} FROM product p LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1"
        ))?
        .query_row([product_id], |r| r.get(0))
        .optional()?
        .flatten())
}

// What a scanned code means: which variant, how many units, and a price when the label carries one.
#[derive(Serialize, Debug, Clone)]
pub struct Scan {
    pub product_id: i64,
    pub name: String,
    pub name_ar: Option<String>,
    // Pack barcode: units in the pack. Weight label: kg. Price label: kg worked out from the base price.
    pub qty: f64,
    // Set by a price label: the line total printed by the scale, in centimes. The till charges this amount.
    pub label_total: Option<i64>,
    pub by_weight: bool,
    pub uom: String,
    // True when a scale label gave the weight or the price: the till must not ask the weight again.
    pub weighed: bool,
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn.query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

fn digits(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_digit())
}

fn ean13_check_digit(first12: &str) -> u8 {
    let sum: u32 = first12.bytes().enumerate().map(|(i, b)| (b - b'0') as u32 * if i % 2 == 0 { 1 } else { 3 }).sum();
    ((10 - sum % 10) % 10) as u8
}

pub fn ean13_valid(code: &str) -> bool {
    digits(code, 13) && ean13_check_digit(&code[..12]) == code.as_bytes()[12] - b'0'
}

// 12 digits in, the full EAN-13 out.
pub fn ean13(first12: &str) -> String {
    format!("{first12}{}", ean13_check_digit(first12))
}

// 13 digits must be a valid EAN-13; any other code is an internal code and is kept as typed.
fn check_barcode(code: &str) -> Result<String> {
    let code = code.trim();
    if code.is_empty() {
        return user_err("barcode_required");
    }
    if digits(code, 13) && !ean13_valid(code) {
        return user_err(format!("bad_ean13:{code}"));
    }
    Ok(code.to_string())
}

// Barcode (or pack barcode) first, then the scale labels: prefix + 5-digit scale code + 5 digits + check digit.
pub fn scan(conn: &Connection, code: &str) -> Result<Option<Scan>> {
    let code = code.trim();
    let hit = conn
        .query_row(
            "SELECT p.id, p.name, p.name_ar, b.qty, t.by_weight, t.uom FROM product_barcode b
             JOIN product p ON p.id = b.product_id JOIN product_template t ON t.id = p.template_id
             WHERE b.code = ?1 AND p.active = 1 AND t.active = 1",
            [code],
            |r| {
                Ok(Scan {
                    product_id: r.get(0)?,
                    name: r.get(1)?,
                    name_ar: r.get(2)?,
                    qty: r.get(3)?,
                    label_total: None,
                    by_weight: r.get(4)?,
                    uom: r.get(5)?,
                    weighed: false,
                })
            },
        )
        .optional()?;
    if hit.is_some() || !ean13_valid(code) {
        return Ok(hit);
    }
    let weight = setting(conn, "scale_prefix_weight")?.unwrap_or_default();
    let price = setting(conn, "scale_prefix_price")?.unwrap_or_default();
    let prefix = &code[..2];
    if prefix != weight && prefix != price {
        return Ok(None);
    }
    let value: i64 = code[7..12].parse().unwrap_or(0);
    let found = conn
        .query_row(
            "SELECT p.id, p.name, p.name_ar, p.sale_price, t.by_weight, t.uom FROM product p
             JOIN product_template t ON t.id = p.template_id
             WHERE p.scale_code = ?1 AND p.active = 1 AND t.active = 1",
            [&code[2..7]],
            |r| {
                Ok((
                    Scan {
                        product_id: r.get(0)?,
                        name: r.get(1)?,
                        name_ar: r.get(2)?,
                        qty: 1.0,
                        label_total: None,
                        by_weight: r.get(4)?,
                        uom: r.get(5)?,
                    weighed: false,
                    },
                    r.get::<_, i64>(3)?,
                ))
            },
        )
        .optional()?;
    let Some((mut s, unit_price)) = found else { return Ok(None) };
    s.weighed = true;
    if prefix == weight {
        s.qty = value as f64 / 1000.0;
    } else {
        let total = if price_unit(conn)? == "dinars" { value * 100 } else { value };
        s.label_total = Some(total);
        if unit_price > 0 {
            s.qty = (total as f64 / unit_price as f64 * 1000.0).round() / 1000.0;
        }
    }
    Ok(Some(s))
}

// 5 digits of centimes stop at 999.99 DA, too low for meat or cheese: a shop can switch its scales to dinars.
fn price_unit(conn: &Connection) -> Result<String> {
    Ok(setting(conn, "scale_price_unit")?.unwrap_or_else(|| "centimes".into()))
}

const LIST_MATCH: &str = "FROM price_list_item i JOIN price_list l ON l.id = i.price_list_id
    WHERE i.product_id = ?1 AND l.active = 1 AND i.min_qty <= ?4
      AND (l.store_id IS NULL OR l.store_id = ?2)
      AND (l.customer_id IS NULL OR l.customer_id = ?3)
      AND (l.kind <> 'customer' OR l.customer_id = ?3)
      AND (l.date_from IS NULL OR l.date_from <= date('now', 'localtime'))
      AND (l.date_to IS NULL OR l.date_to >= date('now', 'localtime'))";

// Unit price in centimes for this store, customer, quantity and day.
// A store list replaces the base price (it may be higher); wholesale, customer and promotion lists only lower it.
// The legal max price caps the result.
pub fn price_for(conn: &Connection, product_id: i64, store_id: Option<i64>, customer_id: Option<i64>, qty: f64) -> Result<i64> {
    // Called for every line of every ticket: the statements are kept prepared.
    let (base, max): (i64, Option<i64>) = conn
        .prepare_cached(&format!("SELECT p.sale_price, {MAX_PRICE_SQL} FROM product p LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1"))?
        .query_row([product_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let qty = qty.abs();
    let store: Option<i64> = conn
        .prepare_cached(&format!("SELECT i.price {LIST_MATCH} AND l.kind = 'store' ORDER BY l.store_id IS NULL, i.min_qty DESC, i.price LIMIT 1"))?
        .query_row(params![product_id, store_id, customer_id, qty], |r| r.get(0))
        .optional()?;
    let reference = store.unwrap_or(base);
    let deal: Option<i64> = conn
        .prepare_cached(&format!("SELECT MIN(i.price) {LIST_MATCH} AND l.kind <> 'store'"))?
        .query_row(params![product_id, store_id, customer_id, qty], |r| r.get(0))?;
    let price = deal.map_or(reference, |d| d.min(reference));
    Ok(max.filter(|m| *m > 0).map_or(price, |m| price.min(m)))
}

// ---------- templates and variants ----------

fn yes() -> bool {
    true
}

fn one() -> f64 {
    1.0
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Template {
    #[serde(default)]
    pub id: Option<i64>,
    pub name: String,
    #[serde(default)]
    pub name_ar: Option<String>,
    #[serde(default)]
    pub category_id: Option<i64>,
    #[serde(default)]
    pub brand_id: Option<i64>,
    pub tva_rate: i64,
    pub uom: String,
    #[serde(default)]
    pub by_weight: bool,
    #[serde(default)]
    pub track_lots: bool,
    #[serde(default)]
    pub max_price: Option<i64>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default = "yes")]
    pub active: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PackCode {
    pub code: String,
    #[serde(default = "one")]
    pub qty: f64,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Variant {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub value_ids: Vec<i64>,
    #[serde(default)]
    pub sale_price: i64,
    // Used on creation only: afterwards the stock moves keep the average cost.
    #[serde(default)]
    pub cost_price: i64,
    #[serde(default)]
    pub scale_code: Option<String>,
    #[serde(default = "yes")]
    pub active: bool,
    #[serde(default)]
    pub barcodes: Vec<PackCode>,
    // Opening stock of a new variant, in the session store.
    #[serde(default)]
    pub initial_qty: f64,
    // Read only (null while a blind count hides it).
    #[serde(default)]
    pub name: String,
    #[serde(default, deserialize_with = "null_as_zero")]
    pub stock_qty: f64,
    // Content of one unit, for the price per kg or litre on the shelf label.
    #[serde(default)]
    pub net_qty: Option<f64>,
    #[serde(default)]
    pub net_uom: Option<String>,
    // Legal max price of this variant; none = the template's.
    #[serde(default)]
    pub max_price: Option<i64>,
}

fn blank(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

// Two names are the same article when they differ only by case, accents or spaces:
// "Lait  Candia 1L" = "lait candia 1l", "Café" = "cafe". Arabic loses its short vowels and alef forms.
pub fn norm_name(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => out.push('a'),
            'ç' => out.push('c'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ñ' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            'أ' | 'إ' | 'آ' => out.push('ا'),
            '\u{064B}'..='\u{0652}' | '\u{0640}' => {}
            c if c.is_whitespace() => out.push(' '),
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

// Other articles whose name is the same once normalised: id, name, active.
fn same_name(conn: &Connection, name: &str, except: Option<i64>) -> Result<Vec<(i64, String, bool)>> {
    let wanted = norm_name(name);
    if wanted.is_empty() {
        return Ok(vec![]);
    }
    let rows: Vec<(i64, String, bool)> = conn
        .prepare_cached("SELECT id, name, active FROM product_template WHERE id IS NOT ?1")?
        .query_map([except], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows.into_iter().filter(|(_, n, _)| norm_name(n) == wanted).collect())
}

fn combo_of(ids: &[i64]) -> Vec<i64> {
    let mut c = ids.to_vec();
    c.sort();
    c
}

// The same name is allowed only for other variants: "T-shirt" red and "T-shirt" blue, never two "Lait 1 L".
fn check_same_name(conn: &Connection, t: &Template, variants: &[Variant]) -> Result<()> {
    let mine: HashSet<Vec<i64>> = variants.iter().map(|v| combo_of(&v.value_ids)).collect();
    for (id, name, _) in same_name(conn, &t.name, t.id)? {
        let ids: Vec<i64> = conn
            .prepare_cached("SELECT id FROM product WHERE template_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for pid in ids {
            let values: Vec<i64> = conn
                .prepare_cached("SELECT value_id FROM product_attribute_value WHERE product_id = ?1")?
                .query_map([pid], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            if mine.contains(&combo_of(&values)) {
                return user_err(format!("article_exists:{name}"));
            }
        }
    }
    Ok(())
}

// Live check of the article form: same name elsewhere, barcodes used by another article.
pub fn check_article(conn: &Connection, template_id: Option<i64>, name: &str, codes: &[String]) -> Result<Value> {
    let names: Vec<Value> = same_name(conn, name, template_id)?
        .into_iter()
        .map(|(id, name, active)| json!({ "id": id, "name": name, "active": active }))
        .collect();
    let mut taken = Vec::new();
    for code in codes.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
        let hit: Option<(i64, String)> = conn
            .query_row(
                "SELECT p.template_id, p.name FROM product_barcode b JOIN product p ON p.id = b.product_id
                 WHERE b.code = ?1 AND p.template_id IS NOT ?2",
                params![code, template_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((tid, pname)) = hit {
            taken.push(json!({ "code": code, "template_id": tid, "name": pname }));
        }
    }
    Ok(json!({ "names": names, "codes": taken }))
}

fn check_template(t: &Template) -> Result<()> {
    if t.name.trim().is_empty() {
        return user_err("name_required");
    }
    if ![0, 9, 19].contains(&t.tva_rate) {
        return user_err("bad_tva");
    }
    if !["unit", "kg", "l"].contains(&t.uom.as_str()) {
        return user_err("bad_uom");
    }
    if t.by_weight && t.uom != "kg" {
        return user_err("by_weight_needs_kg");
    }
    // A photo is a small resized image sent as a data URL, or a link.
    if t.image.as_deref().is_some_and(|i| i.len() > 400_000) {
        return user_err("image_too_big");
    }
    Ok(())
}

fn check_variants(conn: &Connection, variants: &[Variant]) -> Result<()> {
    if variants.is_empty() {
        return user_err("variant_required");
    }
    let mut combos = HashSet::new();
    let mut codes = HashSet::new();
    let mut scale_codes = HashSet::new();
    for v in variants {
        if variants.len() > 1 && v.value_ids.is_empty() {
            return user_err("values_required");
        }
        let mut attrs = HashSet::new();
        for id in &v.value_ids {
            let attr: Option<i64> =
                conn.query_row("SELECT attribute_id FROM attribute_value WHERE id = ?1", [id], |r| r.get(0)).optional()?;
            if !attr.is_some_and(|a| attrs.insert(a)) {
                return user_err("bad_values");
            }
        }
        let mut combo = v.value_ids.clone();
        combo.sort();
        if !combos.insert(combo) {
            return user_err("variant_duplicate");
        }
        if v.sale_price < 0 || v.cost_price < 0 {
            return user_err("bad_price");
        }
        if v.sale_price == 0 && v.active {
            return user_err("price_required");
        }
        if !v.initial_qty.is_finite() {
            return user_err("bad_qty");
        }
        if let Some(code) = blank(&v.scale_code) {
            if !digits(&code, 5) {
                return user_err("scale_code_format");
            }
            if !scale_codes.insert(code.clone()) {
                return user_err(format!("scale_code_taken:{code}"));
            }
        }
        for b in &v.barcodes {
            let code = check_barcode(&b.code)?;
            if !(b.qty > 0.0 && b.qty.is_finite()) {
                return user_err("bad_qty");
            }
            if !codes.insert(code.clone()) {
                return user_err(format!("barcode_taken:{code}"));
            }
        }
    }
    Ok(())
}

// Variant name = template name + attribute values, e.g. "Huile Elio 5 L"; the Arabic name the same way.
fn sync_names(conn: &Connection, template_id: i64) -> Result<()> {
    conn.execute(
        "UPDATE product SET
            name = (SELECT t.name FROM product_template t WHERE t.id = product.template_id)
                || COALESCE(' ' || (SELECT group_concat(v.name, ' ' ORDER BY v.attribute_id, v.id)
                    FROM product_attribute_value pv JOIN attribute_value v ON v.id = pv.value_id
                    WHERE pv.product_id = product.id), ''),
            name_ar = (SELECT t.name_ar FROM product_template t WHERE t.id = product.template_id)
                || COALESCE(' ' || (SELECT group_concat(COALESCE(v.name_ar, v.name), ' ' ORDER BY v.attribute_id, v.id)
                    FROM product_attribute_value pv JOIN attribute_value v ON v.id = pv.value_id
                    WHERE pv.product_id = product.id), ''),
            tva_rate = (SELECT t.tva_rate FROM product_template t WHERE t.id = product.template_id)
         WHERE template_id = ?1",
        [template_id],
    )?;
    Ok(())
}

fn is_constraint(e: &rusqlite::Error) -> bool {
    e.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation)
}

// Saves a template and its full list of variants, without its own transaction (import and demo batch it).
// A variant left out is deleted when nothing refers to it, archived otherwise (a sold article is never deleted).
// Returns the template id and the warnings (sale price below cost).
pub fn write_template(
    conn: &Connection,
    t: &Template,
    variants: &[Variant],
    store_id: Option<i64>,
    user_id: Option<i64>,
) -> Result<(i64, Vec<String>)> {
    check_template(t)?;
    check_variants(conn, variants)?;
    // Articles sold by the piece: packs and opening stock are whole numbers.
    if t.uom == "unit" {
        let whole = |q: f64| q.fract() == 0.0;
        if variants.iter().any(|v| !whole(v.initial_qty) || v.barcodes.iter().any(|b| !whole(b.qty))) {
            return user_err("whole_qty");
        }
    }
    check_same_name(conn, t, variants)?;
    let max_price = t.max_price.filter(|m| *m > 0);
    let tid = match t.id {
        Some(id) => {
            let n = conn.execute(
                "UPDATE product_template SET name=?1, name_ar=?2, category_id=?3, brand_id=?4, tva_rate=?5, uom=?6,
                    by_weight=?7, track_lots=?8, max_price=?9, image=?10, active=?11 WHERE id=?12",
                params![t.name.trim(), blank(&t.name_ar), t.category_id, t.brand_id, t.tva_rate, t.uom, t.by_weight,
                        t.track_lots, max_price, blank(&t.image), t.active, id],
            )?;
            if n == 0 {
                return user_err("unknown_template");
            }
            conn.execute("DELETE FROM product_barcode WHERE product_id IN (SELECT id FROM product WHERE template_id = ?1)", [id])?;
            conn.execute("UPDATE product SET scale_code = NULL WHERE template_id = ?1", [id])?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO product_template (name, name_ar, category_id, brand_id, tva_rate, uom, by_weight, track_lots,
                    max_price, image, active) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![t.name.trim(), blank(&t.name_ar), t.category_id, t.brand_id, t.tva_rate, t.uom, t.by_weight,
                        t.track_lots, max_price, blank(&t.image), t.active],
            )?;
            conn.last_insert_rowid()
        }
    };

    let mut kept = Vec::new();
    for v in variants {
        let active = v.active && t.active;
        let scale_code = blank(&v.scale_code);
        let (net_qty, net_uom) = match (v.net_qty.filter(|q| *q > 0.0), blank(&v.net_uom)) {
            (Some(q), Some(u)) if ["g", "kg", "ml", "l"].contains(&u.as_str()) => (Some(q), Some(u)),
            (None, _) => (None, None),
            _ => return user_err("bad_net_content"),
        };
        if let Some(code) = &scale_code {
            let taken: Option<String> = conn
                .query_row("SELECT name FROM product WHERE scale_code = ?1", [code], |r| r.get(0))
                .optional()?;
            if taken.is_some() {
                return user_err(format!("scale_code_taken:{code}"));
            }
        }
        let id = match v.id {
            Some(id) => {
                let owner: Option<i64> =
                    conn.query_row("SELECT template_id FROM product WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten();
                if owner != Some(tid) {
                    return user_err("unknown_variant");
                }
                let old: i64 = conn.query_row("SELECT sale_price FROM product WHERE id = ?1", [id], |r| r.get(0))?;
                conn.execute(
                    "UPDATE product SET sale_price=?1, scale_code=?2, active=?3, net_qty=?4, net_uom=?5, max_price=?6 WHERE id=?7",
                    params![v.sale_price, scale_code, active, net_qty, net_uom, v.max_price.filter(|m| *m > 0), id],
                )?;
                crate::sheet::record_price(conn, id, old, v.sale_price, user_id, "article")?;
                id
            }
            None => {
                conn.execute(
                    "INSERT INTO product (template_id, name, sale_price, cost_price, scale_code, active, net_qty, net_uom, max_price)
                     VALUES (?1, '', ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![tid, v.sale_price, v.cost_price, scale_code, active, net_qty, net_uom, v.max_price.filter(|m| *m > 0)],
                )?;
                let id = conn.last_insert_rowid();
                if active {
                    crate::sheet::queue_new(conn, id)?;
                }
                if v.initial_qty != 0.0 {
                    let location = crate::stock::store_location(conn, crate::stock::session_store(store_id)?)?;
                    let mut m = crate::stock::Move::new(id, location, v.initial_qty, "opening");
                    m.unit_cost = Some(v.cost_price);
                    m.user_id = user_id;
                    crate::stock::add_move(conn, &m)?;
                }
                id
            }
        };
        conn.execute("DELETE FROM product_attribute_value WHERE product_id = ?1", [id])?;
        for value in &v.value_ids {
            conn.execute("INSERT INTO product_attribute_value (product_id, value_id) VALUES (?1, ?2)", params![id, value])?;
        }
        for b in &v.barcodes {
            let code = b.code.trim();
            let taken: Option<String> = conn
                .query_row(
                    "SELECT p.name FROM product_barcode b JOIN product p ON p.id = b.product_id WHERE b.code = ?1",
                    [code],
                    |r| r.get(0),
                )
                .optional()?;
            if taken.is_some() {
                return user_err(format!("barcode_taken:{code}"));
            }
            conn.execute(
                "INSERT INTO product_barcode (product_id, code, qty, label) VALUES (?1, ?2, ?3, ?4)",
                params![id, code, b.qty, blank(&b.label)],
            )?;
        }
        kept.push(id);
    }

    let existing: Vec<i64> = conn
        .prepare("SELECT id FROM product WHERE template_id = ?1")?
        .query_map([tid], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in existing.into_iter().filter(|id| !kept.contains(id)) {
        match conn.execute("DELETE FROM product WHERE id = ?1", [id]) {
            Ok(_) => {}
            Err(e) if is_constraint(&e) => {
                conn.execute("UPDATE product SET active = 0 WHERE id = ?1", [id])?;
            }
            Err(e) => return Err(e.into()),
        }
    }

    sync_names(conn, tid)?;
    let mut warnings = Vec::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT p.name, p.sale_price, p.cost_price, {MAX_PRICE_SQL} FROM product p JOIN product_template t ON t.id = p.template_id
         WHERE p.template_id = ?1 AND p.active = 1"
    ))?;
    let rows: Vec<(String, i64, i64, Option<i64>)> =
        stmt.query_map([tid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    for (name, price, cost, max) in rows {
        if max.is_some_and(|m| price > m) {
            return user_err(format!("above_max_price:{name}"));
        }
        if below_cost(price, cost, t.tva_rate) {
            warnings.push(format!("below_cost:{name}"));
        }
    }
    Ok((tid, warnings))
}

pub fn save_template(
    conn: &Connection,
    t: &Template,
    variants: &[Variant],
    store_id: Option<i64>,
    user_id: Option<i64>,
) -> Result<(i64, Vec<String>)> {
    let tx = conn.unchecked_transaction()?;
    let out = write_template(&tx, t, variants, store_id, user_id)?;
    tx.commit()?;
    Ok(out)
}

// Changing the price or the legal maximum price of an existing article or variant needs product.price;
// a new article gets them with product.edit.
fn prices_changed(conn: &Connection, t: &Template, variants: &[Variant]) -> Result<bool> {
    let max = |m: Option<i64>| m.filter(|m| *m > 0);
    if let Some(id) = t.id {
        let old: Option<Option<i64>> =
            conn.query_row("SELECT max_price FROM product_template WHERE id = ?1", [id], |r| r.get(0)).optional()?;
        if old.is_some_and(|o| max(o) != max(t.max_price)) {
            return Ok(true);
        }
    }
    for v in variants {
        if let Some(id) = v.id {
            let old: Option<(i64, Option<i64>)> =
                conn.query_row("SELECT sale_price, max_price FROM product WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            if old.is_some_and(|(price, m)| price != v.sale_price || max(m) != max(v.max_price)) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn set_template_active(conn: &Connection, id: i64, active: bool) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    if tx.execute("UPDATE product_template SET active = ?1 WHERE id = ?2", params![active, id])? == 0 {
        return user_err("unknown_template");
    }
    tx.execute("UPDATE product SET active = ?1 WHERE template_id = ?2", params![active, id])?;
    tx.commit()?;
    Ok(())
}

// Sale prices include VAT, costs do not: compare without VAT, like the margin reports.
pub fn below_cost(price_ttc: i64, cost_ht: i64, tva_rate: i64) -> bool {
    price_ttc * 100 < cost_ht * (100 + tva_rate)
}

fn null_as_zero<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(d)?.unwrap_or(0.0))
}

pub fn get_template(conn: &Connection, id: i64) -> Result<Value> {
    let t = conn
        .query_row(
            "SELECT id, name, name_ar, category_id, brand_id, tva_rate, uom, by_weight, track_lots, max_price, image, active
             FROM product_template WHERE id = ?1",
            [id],
            |r| {
                Ok(Template {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    name_ar: r.get(2)?,
                    category_id: r.get(3)?,
                    brand_id: r.get(4)?,
                    tva_rate: r.get(5)?,
                    uom: r.get(6)?,
                    by_weight: r.get(7)?,
                    track_lots: r.get(8)?,
                    max_price: r.get(9)?,
                    image: r.get(10)?,
                    active: r.get(11)?,
                })
            },
        )
        .optional()?;
    let Some(t) = t else { return user_err("unknown_template") };
    let mut variants: Vec<Variant> = conn
        .prepare("SELECT id, sale_price, cost_price, scale_code, active, name, stock_qty, net_qty, net_uom, max_price FROM product WHERE template_id = ?1 ORDER BY id")?
        .query_map([id], |r| {
            Ok(Variant {
                id: r.get(0)?,
                value_ids: vec![],
                sale_price: r.get(1)?,
                cost_price: r.get(2)?,
                scale_code: r.get(3)?,
                active: r.get(4)?,
                barcodes: vec![],
                initial_qty: 0.0,
                name: r.get(5)?,
                stock_qty: r.get(6)?,
                net_qty: r.get(7)?,
                net_uom: r.get(8)?,
                max_price: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for v in &mut variants {
        v.value_ids = conn
            .prepare(
                "SELECT pv.value_id FROM product_attribute_value pv JOIN attribute_value a ON a.id = pv.value_id
                 WHERE pv.product_id = ?1 ORDER BY a.attribute_id, a.id",
            )?
            .query_map([v.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        v.barcodes = conn
            .prepare("SELECT code, qty, label FROM product_barcode WHERE product_id = ?1 ORDER BY qty, id")?
            .query_map([v.id], |r| Ok(PackCode { code: r.get(0)?, qty: r.get(1)?, label: r.get(2)? }))?
            .collect::<rusqlite::Result<_>>()?;
    }
    let mut t = json!(t);
    (t["track_serials"], t["warranty_months"], t["service"], t["season_id"]) = conn.query_row(
        "SELECT track_serials, warranty_months, service, season_id FROM product_template WHERE id = ?1",
        [id],
        |r| Ok((json!(r.get::<_, bool>(0)?), json!(r.get::<_, i64>(1)?), json!(r.get::<_, bool>(2)?), json!(r.get::<_, Option<i64>>(3)?))),
    )?;
    Ok(json!({ "template": t, "variants": variants }))
}

pub fn search_templates(
    conn: &Connection,
    query: &str,
    category_id: Option<i64>,
    brand_id: Option<i64>,
    archived: bool,
    // 0: the articles without a season.
    season_id: Option<i64>,
) -> Result<Value> {
    let q = query.trim();
    let mut stmt = conn.prepare_cached(
        "WITH RECURSIVE sub(id, depth) AS (
             SELECT ?3, 0 UNION ALL SELECT c.id, sub.depth + 1 FROM category c JOIN sub ON c.parent_id = sub.id WHERE sub.depth < 20)
         SELECT t.id, t.name, t.name_ar, t.active, t.tva_rate, t.uom, t.by_weight, t.max_price,
                c.name, b.name, COUNT(p.id), MIN(p.sale_price), MAX(p.sale_price), COALESCE(SUM(p.stock_qty), 0),
                SUM(p.sale_price * 100 < p.cost_price * (100 + t.tva_rate)),
                (SELECT pb.code FROM product_barcode pb JOIN product pp ON pp.id = pb.product_id
                 WHERE pp.template_id = t.id ORDER BY pb.qty, pb.id LIMIT 1),
                t.track_serials, c.name_ar, MAX(p.max_price), t.service, b.name_ar, t.season_id, se.name, se.name_ar
         FROM product_template t
         LEFT JOIN category c ON c.id = t.category_id
         LEFT JOIN brand b ON b.id = t.brand_id
         LEFT JOIN season se ON se.id = t.season_id
         LEFT JOIN product p ON p.template_id = t.id AND (p.active = 1 OR t.active = 0)
         WHERE t.active = ?5
           AND (?3 IS NULL OR t.category_id IN (SELECT id FROM sub))
           AND (?4 IS NULL OR t.brand_id = ?4)
           AND (?6 IS NULL OR (?6 = 0 AND t.season_id IS NULL) OR t.season_id = ?6)
           AND (?1 = '' OR t.name LIKE ?2 OR t.name_ar LIKE ?2 OR b.name LIKE ?2 OR b.name_ar LIKE ?2
                OR t.id IN (SELECT pp.template_id FROM product pp JOIN product_barcode pb ON pb.product_id = pp.id WHERE pb.code = ?1)
                OR t.id IN (SELECT template_id FROM product WHERE name LIKE ?2 OR scale_code = ?1))
         GROUP BY t.id ORDER BY t.name LIMIT 300",
    )?;
    let rows = stmt.query_map(params![q, format!("%{q}%"), category_id, brand_id, !archived, season_id], |r| {
        Ok(json!({
            "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "name_ar": r.get::<_, Option<String>>(2)?,
            "active": r.get::<_, bool>(3)?, "tva_rate": r.get::<_, i64>(4)?, "uom": r.get::<_, String>(5)?,
            "by_weight": r.get::<_, bool>(6)?,
            "category": r.get::<_, Option<String>>(8)?, "brand": r.get::<_, Option<String>>(9)?,
            "variants": r.get::<_, i64>(10)?, "min_price": r.get::<_, Option<i64>>(11)?,
            "max_sale_price": r.get::<_, Option<i64>>(12)?, "stock_qty": r.get::<_, f64>(13)?,
            "below_cost": r.get::<_, Option<i64>>(14)?.unwrap_or(0), "barcode": r.get::<_, Option<String>>(15)?,
            "track_serials": r.get::<_, bool>(16)?, "category_ar": r.get::<_, Option<String>>(17)?,
            "max_price": r.get::<_, Option<i64>>(7)?.or(r.get::<_, Option<i64>>(18)?),
            "service": r.get::<_, bool>(19)?, "brand_ar": r.get::<_, Option<String>>(20)?,
            "season_id": r.get::<_, Option<i64>>(21)?, "season": r.get::<_, Option<String>>(22)?,
            "season_ar": r.get::<_, Option<String>>(23)?,
        }))
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

// ---------- categories, brands, attributes ----------

#[derive(Deserialize)]
pub struct CategoryInput {
    pub id: Option<i64>,
    pub name: String,
    pub name_ar: Option<String>,
    pub parent_id: Option<i64>,
    #[serde(default = "yes")]
    pub active: bool,
}

pub fn list_categories(conn: &Connection) -> Result<Value> {
    let mut stmt = conn.prepare(
        "WITH RECURSIVE tree(id, path, path_ar, depth) AS (
             SELECT id, name, COALESCE(name_ar, name), 0 FROM category WHERE parent_id IS NULL
             UNION ALL SELECT c.id, tree.path || ' / ' || c.name, tree.path_ar || ' / ' || COALESCE(c.name_ar, c.name), depth + 1
             FROM category c JOIN tree ON c.parent_id = tree.id
             WHERE depth < 20)
         SELECT c.id, c.name, c.name_ar, c.parent_id, c.active, tree.path, tree.depth,
                (SELECT COUNT(*) FROM product_template t WHERE t.category_id = c.id), tree.path_ar
         FROM category c JOIN tree ON tree.id = c.id ORDER BY tree.path",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(json!({
            "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "name_ar": r.get::<_, Option<String>>(2)?,
            "parent_id": r.get::<_, Option<i64>>(3)?, "active": r.get::<_, bool>(4)?, "path": r.get::<_, String>(5)?,
            "depth": r.get::<_, i64>(6)?, "templates": r.get::<_, i64>(7)?, "path_ar": r.get::<_, String>(8)?,
        }))
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

pub fn save_category(conn: &Connection, c: &CategoryInput) -> Result<i64> {
    if c.name.trim().is_empty() {
        return user_err("name_required");
    }
    if let (Some(id), Some(mut parent)) = (c.id, c.parent_id) {
        loop {
            if parent == id {
                return user_err("category_cycle");
            }
            match conn.query_row("SELECT parent_id FROM category WHERE id = ?1", [parent], |r| r.get::<_, Option<i64>>(0)).optional()?.flatten() {
                Some(p) => parent = p,
                None => break,
            }
        }
    }
    // Two "Boissons" side by side split the articles and the reports.
    let twin: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM category WHERE name = ?1 COLLATE NOCASE AND parent_id IS ?2 AND id IS NOT ?3)",
        params![c.name.trim(), c.parent_id, c.id],
        |r| r.get(0),
    )?;
    if twin {
        return user_err("name_taken");
    }
    match c.id {
        Some(id) => {
            conn.execute(
                "UPDATE category SET name=?1, name_ar=?2, parent_id=?3, active=?4 WHERE id=?5",
                params![c.name.trim(), blank(&c.name_ar), c.parent_id, c.active, id],
            )?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO category (name, name_ar, parent_id, active) VALUES (?1, ?2, ?3, ?4)",
                params![c.name.trim(), blank(&c.name_ar), c.parent_id, c.active],
            )?;
            Ok(conn.last_insert_rowid())
        }
    }
}

pub fn list_brands(conn: &Connection) -> Result<Value> {
    let mut stmt = conn.prepare(
        "SELECT b.id, b.name, (SELECT COUNT(*) FROM product_template t WHERE t.brand_id = b.id), b.name_ar FROM brand b ORDER BY b.name",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(json!({ "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "templates": r.get::<_, i64>(2)?,
                   "name_ar": r.get::<_, Option<String>>(3)? }))
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

// The Arabic name of a brand, shown in the Arabic screens (the Latin name when none).
pub fn set_brand_ar(conn: &Connection, id: i64, name_ar: &Option<String>) -> Result<()> {
    conn.execute("UPDATE brand SET name_ar = ?1 WHERE id = ?2", params![blank(name_ar), id])?;
    Ok(())
}

fn unique(r: rusqlite::Result<usize>) -> Result<usize> {
    r.map_err(|e| if is_constraint(&e) { Error::User("name_taken".into()) } else { e.into() })
}

pub fn save_brand(conn: &Connection, id: Option<i64>, name: &str) -> Result<i64> {
    let name = name.trim();
    if name.is_empty() {
        return user_err("name_required");
    }
    // "Cevital" and "CEVITAL" are one brand.
    let twin: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM brand WHERE name = ?1 COLLATE NOCASE AND id IS NOT ?2)",
        params![name, id],
        |r| r.get(0),
    )?;
    if twin {
        return user_err("name_taken");
    }
    match id {
        Some(id) => {
            unique(conn.execute("UPDATE brand SET name = ?1 WHERE id = ?2", params![name, id]))?;
            Ok(id)
        }
        None => {
            unique(conn.execute("INSERT INTO brand (name) VALUES (?1)", [name]))?;
            Ok(conn.last_insert_rowid())
        }
    }
}

#[derive(Deserialize)]
pub struct ValueInput {
    pub id: Option<i64>,
    pub name: String,
    pub name_ar: Option<String>,
}

#[derive(Deserialize)]
pub struct AttributeInput {
    pub id: Option<i64>,
    pub name: String,
    pub name_ar: Option<String>,
    pub values: Vec<ValueInput>,
}

pub fn list_attributes(conn: &Connection) -> Result<Value> {
    let attrs: Vec<(i64, String, Option<String>)> = conn
        .prepare("SELECT id, name, name_ar FROM attribute ORDER BY name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for (id, name, name_ar) in attrs {
        let values: Vec<Value> = conn
            .prepare(
                "SELECT v.id, v.name, v.name_ar, (SELECT COUNT(*) FROM product_attribute_value pv WHERE pv.value_id = v.id)
                 FROM attribute_value v WHERE v.attribute_id = ?1 ORDER BY v.id",
            )?
            .query_map([id], |r| {
                Ok(json!({ "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?,
                           "name_ar": r.get::<_, Option<String>>(2)?, "used": r.get::<_, i64>(3)? }))
            })?
            .collect::<rusqlite::Result<_>>()?;
        out.push(json!({ "id": id, "name": name, "name_ar": name_ar, "values": values }));
    }
    Ok(Value::Array(out))
}

// Values left out are deleted, unless a variant uses them. Renaming a value renames its variants.
pub fn save_attribute(conn: &Connection, a: &AttributeInput) -> Result<i64> {
    if a.name.trim().is_empty() || a.values.iter().any(|v| v.name.trim().is_empty()) {
        return user_err("name_required");
    }
    let tx = conn.unchecked_transaction()?;
    let id = match a.id {
        Some(id) => {
            unique(tx.execute("UPDATE attribute SET name=?1, name_ar=?2 WHERE id=?3", params![a.name.trim(), blank(&a.name_ar), id]))?;
            id
        }
        None => {
            unique(tx.execute("INSERT INTO attribute (name, name_ar) VALUES (?1, ?2)", params![a.name.trim(), blank(&a.name_ar)]))?;
            tx.last_insert_rowid()
        }
    };
    let kept: Vec<i64> = a.values.iter().filter_map(|v| v.id).collect();
    let old: Vec<(i64, String)> = tx
        .prepare("SELECT id, name FROM attribute_value WHERE attribute_id = ?1")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (vid, name) in old.into_iter().filter(|(vid, _)| !kept.contains(vid)) {
        if let Err(e) = tx.execute("DELETE FROM attribute_value WHERE id = ?1", [vid]) {
            return if is_constraint(&e) { user_err(format!("value_in_use:{name}")) } else { Err(e.into()) };
        }
    }
    for v in &a.values {
        match v.id {
            Some(vid) => unique(tx.execute(
                "UPDATE attribute_value SET name=?1, name_ar=?2 WHERE id=?3 AND attribute_id=?4",
                params![v.name.trim(), blank(&v.name_ar), vid, id],
            ))?,
            None => unique(tx.execute(
                "INSERT INTO attribute_value (attribute_id, name, name_ar) VALUES (?1, ?2, ?3)",
                params![id, v.name.trim(), blank(&v.name_ar)],
            ))?,
        };
    }
    let templates: Vec<i64> = tx
        .prepare(
            "SELECT DISTINCT p.template_id FROM product p JOIN product_attribute_value pv ON pv.product_id = p.id
             JOIN attribute_value v ON v.id = pv.value_id WHERE v.attribute_id = ?1",
        )?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for t in templates {
        sync_names(&tx, t)?;
    }
    tx.commit()?;
    Ok(id)
}

// ---------- price lists ----------

#[derive(Serialize, Deserialize)]
pub struct PriceList {
    pub id: Option<i64>,
    pub name: String,
    pub kind: String,
    pub store_id: Option<i64>,
    pub customer_id: Option<i64>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    #[serde(default = "yes")]
    pub active: bool,
}

#[derive(Deserialize)]
pub struct PriceItemInput {
    pub product_id: i64,
    pub price: i64,
    #[serde(default)]
    pub min_qty: f64,
}

const RUNNING: &str = "l.active = 1 AND (l.date_from IS NULL OR l.date_from <= date('now', 'localtime'))
    AND (l.date_to IS NULL OR l.date_to >= date('now', 'localtime'))";

pub fn list_price_lists(conn: &Connection) -> Result<Value> {
    let mut stmt = conn.prepare(&format!(
        "SELECT l.id, l.name, l.kind, l.store_id, s.name, l.customer_id, c.name, l.date_from, l.date_to, l.active,
                (SELECT COUNT(*) FROM price_list_item i WHERE i.price_list_id = l.id), {RUNNING}
         FROM price_list l LEFT JOIN store s ON s.id = l.store_id LEFT JOIN customer c ON c.id = l.customer_id
         ORDER BY l.active DESC, l.name"
    ))?;
    let rows = stmt.query_map([], |r| {
        Ok(json!({
            "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
            "store_id": r.get::<_, Option<i64>>(3)?, "store": r.get::<_, Option<String>>(4)?,
            "customer_id": r.get::<_, Option<i64>>(5)?, "customer": r.get::<_, Option<String>>(6)?,
            "date_from": r.get::<_, Option<String>>(7)?, "date_to": r.get::<_, Option<String>>(8)?,
            "active": r.get::<_, bool>(9)?, "items": r.get::<_, i64>(10)?, "running": r.get::<_, bool>(11)?,
        }))
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

pub fn get_price_list(conn: &Connection, id: i64) -> Result<Value> {
    let list = conn
        .query_row(
            "SELECT id, name, kind, store_id, customer_id, date_from, date_to, active FROM price_list WHERE id = ?1",
            [id],
            |r| {
                Ok(PriceList {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    store_id: r.get(3)?,
                    customer_id: r.get(4)?,
                    date_from: r.get(5)?,
                    date_to: r.get(6)?,
                    active: r.get(7)?,
                })
            },
        )
        .optional()?;
    let Some(list) = list else { return user_err("unknown_price_list") };
    let customer: Option<String> = match list.customer_id {
        Some(c) => conn.query_row("SELECT name FROM customer WHERE id = ?1", [c], |r| r.get(0)).optional()?,
        None => None,
    };
    let items: Vec<Value> = conn
        .prepare(
            &format!("SELECT i.product_id, p.name, i.price, i.min_qty, p.sale_price, p.cost_price, {MAX_PRICE_SQL}, p.name_ar
             FROM price_list_item i JOIN product p ON p.id = i.product_id LEFT JOIN product_template t ON t.id = p.template_id
             WHERE i.price_list_id = ?1 ORDER BY p.name, i.min_qty"),
        )?
        .query_map([id], |r| {
            Ok(json!({
                "product_id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "price": r.get::<_, i64>(2)?,
                "min_qty": r.get::<_, f64>(3)?, "sale_price": r.get::<_, i64>(4)?, "cost_price": r.get::<_, i64>(5)?,
                "max_price": r.get::<_, Option<i64>>(6)?, "name_ar": r.get::<_, Option<String>>(7)?,
            }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({ "list": list, "customer": customer, "items": items }))
}

fn check_date(d: &Option<String>) -> Result<Option<String>> {
    match blank(d) {
        Some(s) if chrono::NaiveDate::parse_from_str(&s, "%Y-%m-%d").is_err() => user_err("bad_dates"),
        other => Ok(other),
    }
}

// Replaces the items of the list. A price above the legal max price is refused; below cost is a warning.
pub fn save_price_list(conn: &Connection, l: &PriceList, items: &[PriceItemInput]) -> Result<(i64, Vec<String>)> {
    if l.name.trim().is_empty() {
        return user_err("name_required");
    }
    if !["store", "wholesale", "customer", "promo"].contains(&l.kind.as_str()) {
        return user_err("bad_kind");
    }
    if l.kind == "customer" && l.customer_id.is_none() {
        return user_err("customer_required");
    }
    let (from, to) = (check_date(&l.date_from)?, check_date(&l.date_to)?);
    if from.is_some() && to.is_some() && from > to {
        return user_err("bad_dates");
    }
    let tx = conn.unchecked_transaction()?;
    let id = match l.id {
        Some(id) => {
            let n = tx.execute(
                "UPDATE price_list SET name=?1, kind=?2, store_id=?3, customer_id=?4, date_from=?5, date_to=?6, active=?7 WHERE id=?8",
                params![l.name.trim(), l.kind, l.store_id, l.customer_id, from, to, l.active, id],
            )?;
            if n == 0 {
                return user_err("unknown_price_list");
            }
            tx.execute("DELETE FROM price_list_item WHERE price_list_id = ?1", [id])?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO price_list (name, kind, store_id, customer_id, date_from, date_to, active) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![l.name.trim(), l.kind, l.store_id, l.customer_id, from, to, l.active],
            )?;
            tx.last_insert_rowid()
        }
    };
    let mut warnings = Vec::new();
    for i in items {
        if i.price < 0 || !(i.min_qty >= 0.0 && i.min_qty.is_finite()) {
            return user_err("bad_price");
        }
        let row: Option<(String, i64, Option<i64>, i64)> = tx
            .query_row(
                &format!("SELECT p.name, p.cost_price, {MAX_PRICE_SQL}, COALESCE(t.tva_rate, 19) FROM product p LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1"),
                [i.product_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((name, cost, max, tva)) = row else { return user_err("unknown_product") };
        if max.is_some_and(|m| m > 0 && i.price > m) {
            return user_err(format!("above_max_price:{name}"));
        }
        if below_cost(i.price, cost, tva) {
            warnings.push(format!("below_cost:{name}"));
        }
        match tx.execute(
            "INSERT INTO price_list_item (price_list_id, product_id, price, min_qty) VALUES (?1, ?2, ?3, ?4)",
            params![id, i.product_id, i.price, i.min_qty],
        ) {
            Err(e) if is_constraint(&e) => return user_err(format!("item_duplicate:{name}")),
            other => other?,
        };
    }
    tx.commit()?;
    Ok((id, warnings))
}

// ---------- settings ----------

pub fn catalog_settings(conn: &Connection) -> Result<Value> {
    Ok(json!({
        "scale_prefix_weight": setting(conn, "scale_prefix_weight")?.unwrap_or_default(),
        "scale_prefix_price": setting(conn, "scale_prefix_price")?.unwrap_or_default(),
        "scale_price_unit": price_unit(conn)?,
    }))
}

#[derive(Deserialize)]
pub struct ScaleSettings {
    pub scale_prefix_weight: String,
    pub scale_prefix_price: String,
    pub scale_price_unit: String,
}

// GS1 keeps prefixes 20 to 29 for in-store codes, so a scale prefix never hides a real barcode (613… in Algeria).
pub fn save_catalog_settings(conn: &Connection, s: &ScaleSettings) -> Result<()> {
    let (w, p) = (s.scale_prefix_weight.trim(), s.scale_prefix_price.trim());
    if !digits(w, 2) || !digits(p, 2) || !w.starts_with('2') || !p.starts_with('2') {
        return user_err("scale_prefix_format");
    }
    if w == p {
        return user_err("scale_prefix_same");
    }
    if !["centimes", "dinars"].contains(&s.scale_price_unit.as_str()) {
        return user_err("bad_unit");
    }
    for (k, v) in [("scale_prefix_weight", w), ("scale_prefix_price", p), ("scale_price_unit", s.scale_price_unit.as_str())] {
        conn.execute("INSERT OR REPLACE INTO setting (key, value) VALUES (?1, ?2)", params![k, v])?;
    }
    Ok(())
}

// ---------- import ----------

pub const IMPORT_COLUMNS: &[&str] = &[
    "name", "name_ar", "category", "brand", "tva", "uom", "by_weight", "track_lots", "max_price", "attributes",
    "barcode", "packs", "sale_price", "cost_price", "scale_code", "opening_qty",
];

// Semicolon CSV: what Excel writes in French. Lists inside a cell are separated by "|".
pub fn import_template_csv() -> String {
    let mut out = IMPORT_COLUMNS.join(";");
    out.push_str(&format!(
        "\nHuile Elio;زيت إليو;Épicerie / Huiles;Cevital;9;unit;0;0;;Contenance=1 L;{};;250;210;;24\
         \nHuile Elio;زيت إليو;Épicerie / Huiles;Cevital;9;unit;0;0;;Contenance=5 L;{};;1150;980;;12\
         \nEau minérale 1,5 L;مياه معدنية 1.5 لتر;Boissons / Eaux;Ifri;19;unit;0;0;;;{};{}=6|{}=24;45;30;;240\
         \nTomates;طماطم;Fruits et légumes;;0;kg;1;0;;;;;120;90;00001;50\n",
        ean13("613000990001"),
        ean13("613000990002"),
        ean13("613000990003"),
        ean13("613000990004"),
        ean13("613000990005"),
    ));
    out
}

fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        // Older Excel saves CSV in Windows-1252: close enough to Latin-1 for French letters.
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let first = text.lines().next().unwrap_or("");
    let sep = [';', ',', '\t'].into_iter().max_by_key(|c| first.matches(*c).count()).unwrap_or(';');
    let (mut rows, mut row, mut field, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c != '"' {
                field.push(c);
            } else if chars.peek() == Some(&'"') {
                field.push('"');
                chars.next();
            } else {
                quoted = false;
            }
        } else if c == '"' && field.is_empty() {
            quoted = true;
        } else if c == sep {
            row.push(std::mem::take(&mut field));
        } else if c == '\n' {
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else if c != '\r' {
            field.push(c);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn read_table(filename: &str, bytes: &[u8]) -> Result<Vec<Vec<String>>> {
    let lower = filename.to_lowercase();
    if lower.ends_with(".csv") || lower.ends_with(".txt") {
        return Ok(parse_csv(&decode_text(bytes)));
    }
    use calamine::{open_workbook_auto_from_rs, Data, Reader};
    let bad = |_| Error::User("import_bad_file".into());
    let mut book = open_workbook_auto_from_rs(std::io::Cursor::new(bytes.to_vec())).map_err(bad)?;
    let range = book.worksheet_range_at(0).ok_or_else(|| Error::User("import_bad_file".into()))?.map_err(bad)?;
    Ok(range
        .rows()
        .map(|r| {
            r.iter()
                .map(|d| match d {
                    // Excel keeps barcodes as numbers: 6130000000011 and not 6.13e12.
                    Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
                    other => other.to_string(),
                })
                .collect()
        })
        .collect())
}

#[derive(Serialize, Debug)]
pub struct ImportRow {
    pub line: usize,
    pub name: String,
    pub variant: String,
    pub barcode: String,
    pub sale_price: i64,
    pub opening_qty: f64,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

struct Parsed {
    row: ImportRow,
    key: String,
    template: Template,
    category: String,
    brand: String,
    attrs: Vec<(String, String)>,
    variant: Variant,
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_lowercase().as_str() {
        "" | "0" | "non" | "no" | "false" | "faux" | "لا" => Some(false),
        "1" | "oui" | "yes" | "true" | "vrai" | "x" | "o" | "y" | "نعم" => Some(true),
        _ => None,
    }
}

fn parse_amount(s: &str) -> Option<i64> {
    let cleaned: String = s.chars().filter(|c| !c.is_whitespace() && *c != '\u{a0}').collect();
    let cleaned = cleaned.trim_end_matches("DA").trim_end_matches("da").replace(',', ".");
    cleaned.parse::<f64>().ok().filter(|f| f.is_finite() && *f >= 0.0).map(|f| (f * 100.0).round() as i64)
}

fn parse_qty(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse::<f64>().ok().filter(|f| f.is_finite())
}

fn parse_rows(conn: &Connection, table: Vec<Vec<String>>, has_store: bool) -> Result<Vec<Parsed>> {
    let mut it = table.into_iter().enumerate();
    let Some((_, header)) = it.next() else { return user_err("import_empty") };
    let header: Vec<String> = header.iter().map(|h| h.trim().trim_start_matches('\u{feff}').to_lowercase()).collect();
    for needed in ["name", "sale_price"] {
        if !header.iter().any(|h| h == needed) {
            return user_err(format!("import_missing_column:{needed}"));
        }
    }
    let mut out: Vec<Parsed> = Vec::new();
    let (mut codes, mut scale_codes) = (HashSet::new(), HashSet::new());
    let existing: HashSet<String> = conn
        .prepare("SELECT name FROM product_template")?
        .query_map([], |r| r.get::<_, String>(0))?
        .map(|n| n.map(|n| norm_name(&n)))
        .collect::<rusqlite::Result<_>>()?;
    for (i, cells) in it {
        if cells.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let get = |k: &str| -> String {
            header.iter().position(|h| h == k).and_then(|p| cells.get(p)).map(|c| c.trim().to_string()).unwrap_or_default()
        };
        let mut errors: Vec<String> = Vec::new();
        let mut warnings = Vec::new();
        let name = get("name");
        if name.is_empty() {
            errors.push("name_required".into());
        }
        let tva_text = get("tva");
        let tva = match tva_text.trim_end_matches('%').trim() {
            "" => 19,
            t => t.parse::<i64>().ok().filter(|t| [0, 9, 19].contains(t)).unwrap_or_else(|| {
                errors.push("bad_tva".into());
                19
            }),
        };
        let uom = match get("uom").to_lowercase().as_str() {
            "" | "unit" | "u" | "unité" | "unite" | "pièce" | "piece" | "pce" => "unit",
            "kg" | "kilo" => "kg",
            "l" | "litre" | "liter" => "l",
            _ => {
                errors.push("bad_uom".into());
                "unit"
            }
        };
        let mut flag = |k: &str| {
            parse_bool(&get(k)).unwrap_or_else(|| {
                errors.push(format!("bad_bool:{k}"));
                false
            })
        };
        let (by_weight, track_lots) = (flag("by_weight"), flag("track_lots"));
        if by_weight && uom != "kg" {
            errors.push("by_weight_needs_kg".into());
        }
        let mut amount = |k: &str| match get(k) {
            s if s.is_empty() => None,
            s => parse_amount(&s).or_else(|| {
                errors.push(format!("bad_amount:{k}"));
                None
            }),
        };
        let (max_price, cost) = (amount("max_price"), amount("cost_price").unwrap_or(0));
        let sale = amount("sale_price");
        if sale == Some(0) || sale.is_none() && !errors.iter().any(|e| e == "bad_amount:sale_price") {
            errors.push("price_required".into());
        }
        let sale = sale.unwrap_or(0);
        if max_price.is_some_and(|m| m > 0 && sale > m) {
            errors.push("above_max_price".into());
        }
        if below_cost(sale, cost, tva) {
            warnings.push("below_cost".into());
        }
        let mut attrs: Vec<(String, String)> = Vec::new();
        for part in get("attributes").split('|').map(str::trim).filter(|p| !p.is_empty()) {
            match part.split_once(['=', ':']) {
                Some((a, v)) if !a.trim().is_empty() && !v.trim().is_empty() && !attrs.iter().any(|(x, _)| x.eq_ignore_ascii_case(a.trim())) => {
                    attrs.push((a.trim().to_string(), v.trim().to_string()))
                }
                _ => errors.push("bad_attributes".into()),
            }
        }
        let mut barcodes = Vec::new();
        let main = get("barcode");
        if !main.is_empty() {
            barcodes.push((main.clone(), 1.0));
        }
        for part in get("packs").split('|').map(str::trim).filter(|p| !p.is_empty()) {
            match part.split_once(['=', '*']).map(|(c, q)| (c.trim().to_string(), parse_qty(q))) {
                Some((c, Some(q))) if q > 0.0 => barcodes.push((c, q)),
                _ => errors.push("bad_packs".into()),
            }
        }
        for (code, _) in &barcodes {
            match check_barcode(code) {
                Err(Error::User(e)) => errors.push(e.split(':').next().unwrap_or_default().to_string()),
                Err(e) => return Err(e),
                Ok(code) => {
                    let taken: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM product_barcode WHERE code = ?1)", [&code], |r| r.get(0))?;
                    if taken {
                        errors.push(format!("barcode_taken:{code}"));
                    } else if !codes.insert(code.clone()) {
                        errors.push(format!("barcode_duplicate:{code}"));
                    }
                }
            }
        }
        let scale_code = get("scale_code");
        if !scale_code.is_empty() {
            let taken: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM product WHERE scale_code = ?1)", [&scale_code], |r| r.get(0))?;
            if !digits(&scale_code, 5) {
                errors.push("scale_code_format".into());
            } else if taken || !scale_codes.insert(scale_code.clone()) {
                errors.push(format!("scale_code_taken:{scale_code}"));
            }
        }
        let opening_text = get("opening_qty");
        let opening = if opening_text.is_empty() { Some(0.0) } else { parse_qty(&opening_text) };
        if opening.is_none() {
            errors.push("bad_qty".into());
        }
        let opening = opening.unwrap_or(0.0);
        if uom == "unit" && (opening.fract() != 0.0 || barcodes.iter().any(|(_, q)| q.fract() != 0.0)) {
            errors.push("whole_qty".into());
        }
        if opening != 0.0 && !has_store {
            errors.push("no_store".into());
        }
        if existing.contains(&norm_name(&name)) {
            errors.push("already_exists".into());
        }
        let name_ar = get("name_ar");
        out.push(Parsed {
            row: ImportRow {
                line: i + 1,
                name: name.clone(),
                variant: attrs.iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>().join(" "),
                barcode: main,
                sale_price: sale,
                opening_qty: opening,
                errors,
                warnings,
            },
            key: norm_name(&name),
            template: Template {
                id: None,
                name,
                name_ar: Some(name_ar).filter(|s| !s.is_empty()),
                category_id: None,
                brand_id: None,
                tva_rate: tva,
                uom: uom.into(),
                by_weight,
                track_lots,
                max_price,
                image: None,
                active: true,
            },
            category: get("category"),
            brand: get("brand"),
            attrs,
            variant: Variant {
                id: None,
                value_ids: vec![],
                sale_price: sale,
                cost_price: cost,
                scale_code: Some(scale_code).filter(|s| !s.is_empty()),
                active: true,
                barcodes: barcodes.into_iter().map(|(code, qty)| PackCode { code, qty, label: None }).collect(),
                initial_qty: opening,
                name: String::new(),
                stock_qty: 0.0,
                net_qty: None,
                net_uom: None,
                max_price: None,
            },
        });
    }
    if out.is_empty() {
        return user_err("import_empty");
    }
    // Rows with the same name are the variants of one article.
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, p) in out.iter().enumerate() {
        groups.entry(p.key.clone()).or_default().push(i);
    }
    for rows in groups.values().filter(|r| r.len() > 1) {
        let mut seen = HashSet::new();
        for &i in rows {
            let mut combo: Vec<String> = out[i].attrs.iter().map(|(a, v)| format!("{}={}", a.to_lowercase(), v.to_lowercase())).collect();
            combo.sort();
            if combo.is_empty() {
                out[i].row.errors.push("values_required".into());
            } else if !seen.insert(combo) {
                out[i].row.errors.push("variant_duplicate".into());
            }
        }
    }
    Ok(out)
}

fn category_by_path(conn: &Connection, path: &str) -> Result<Option<i64>> {
    let mut parent: Option<i64> = None;
    for name in path.split(['/', '>']).map(str::trim).filter(|n| !n.is_empty()) {
        let found: Option<i64> = conn
            .query_row(
                "SELECT id FROM category WHERE lower(name) = lower(?1) AND parent_id IS ?2",
                params![name, parent],
                |r| r.get(0),
            )
            .optional()?;
        parent = Some(match found {
            Some(id) => id,
            None => save_category(conn, &CategoryInput { id: None, name: name.into(), name_ar: None, parent_id: parent, active: true })?,
        });
    }
    Ok(parent)
}

fn brand_by_name(conn: &Connection, name: &str) -> Result<Option<i64>> {
    if name.trim().is_empty() {
        return Ok(None);
    }
    let found: Option<i64> =
        conn.query_row("SELECT id FROM brand WHERE lower(name) = lower(?1)", [name.trim()], |r| r.get(0)).optional()?;
    Ok(Some(match found {
        Some(id) => id,
        None => save_brand(conn, None, name)?,
    }))
}

fn value_by_name(conn: &Connection, attribute: &str, value: &str) -> Result<i64> {
    let attr: Option<i64> =
        conn.query_row("SELECT id FROM attribute WHERE lower(name) = lower(?1)", [attribute], |r| r.get(0)).optional()?;
    let attr = match attr {
        Some(id) => id,
        None => {
            conn.execute("INSERT INTO attribute (name) VALUES (?1)", [attribute])?;
            conn.last_insert_rowid()
        }
    };
    let found: Option<i64> = conn
        .query_row(
            "SELECT id FROM attribute_value WHERE attribute_id = ?1 AND lower(name) = lower(?2)",
            params![attr, value],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match found {
        Some(id) => id,
        None => {
            conn.execute("INSERT INTO attribute_value (attribute_id, name) VALUES (?1, ?2)", params![attr, value])?;
            conn.last_insert_rowid()
        }
    })
}

pub fn import_preview(conn: &Connection, filename: &str, bytes: &[u8], store_id: Option<i64>) -> Result<Vec<ImportRow>> {
    Ok(parse_rows(conn, read_table(filename, bytes)?, store_id.is_some())?.into_iter().map(|p| p.row).collect())
}

// All or nothing: a file with an error in any row imports nothing. Template fields come from the first row of an article.
pub fn import_apply(conn: &Connection, filename: &str, bytes: &[u8], store_id: Option<i64>, user_id: Option<i64>) -> Result<Value> {
    let parsed = parse_rows(conn, read_table(filename, bytes)?, store_id.is_some())?;
    if parsed.iter().any(|p| !p.row.errors.is_empty()) {
        return user_err("import_has_errors");
    }
    let tx = conn.unchecked_transaction()?;
    let mut order: Vec<&str> = Vec::new();
    for p in &parsed {
        if !order.contains(&p.key.as_str()) {
            order.push(&p.key);
        }
    }
    let mut variants_count = 0;
    for key in &order {
        let rows: Vec<&Parsed> = parsed.iter().filter(|p| p.key == *key).collect();
        let mut t = rows[0].template.clone();
        t.category_id = category_by_path(&tx, &rows[0].category)?;
        t.brand_id = brand_by_name(&tx, &rows[0].brand)?;
        // One max price for all the rows of an article goes on the article; different ones go on each variant.
        let same_max = rows.iter().all(|p| p.template.max_price == t.max_price);
        if !same_max {
            t.max_price = None;
        }
        let mut variants = Vec::new();
        for p in &rows {
            let mut v = p.variant.clone();
            if !same_max {
                v.max_price = p.template.max_price;
            }
            for (a, val) in &p.attrs {
                v.value_ids.push(value_by_name(&tx, a, val)?);
            }
            variants.push(v);
        }
        variants_count += variants.len();
        write_template(&tx, &t, &variants, store_id, user_id)?;
    }
    tx.commit()?;
    Ok(json!({ "templates": order.len(), "variants": variants_count }))
}

fn decode_file(args: &Value) -> Result<(String, Vec<u8>)> {
    use base64::Engine;
    let filename: String = arg(args, "filename")?;
    let data: String = arg(args, "data")?;
    let data = data.split_once("base64,").map_or(data.as_str(), |(_, d)| d);
    let bytes = base64::engine::general_purpose::STANDARD.decode(data.trim()).map_err(|_| Error::User("import_bad_file".into()))?;
    Ok((filename, bytes))
}

// ---------- demo ----------

fn demo_variant(price: i64, cost: i64, codes: &[(&str, f64)], qty: f64) -> Variant {
    Variant {
        id: None,
        value_ids: vec![],
        sale_price: price,
        cost_price: cost,
        scale_code: None,
        active: true,
        barcodes: codes.iter().map(|(c, q)| PackCode { code: c.to_string(), qty: *q, label: None }).collect(),
        initial_qty: qty,
        name: String::new(),
        stock_qty: 0.0,
        net_qty: None,
        net_uom: None,
        max_price: None,
    }
}

// An Algerian demo catalogue. Refused when the catalogue already has articles.
pub fn seed_demo(conn: &Connection, store_id: Option<i64>, user_id: Option<i64>) -> Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM product_template", [], |r| r.get(0))?;
    if count > 0 {
        return user_err("catalog_not_empty");
    }
    let tx = conn.unchecked_transaction()?;
    let qty = |q: f64| if store_id.is_some() { q } else { 0.0 };
    let code = |n: u32| ean13(&format!("6130001{n:05}"));
    let cat = |path: &str, ar: &[&str]| -> Result<Option<i64>> {
        let id = category_by_path(&tx, path)?;
        // Arabic names of the path, from the leaf up.
        let mut node = id;
        for name_ar in ar.iter().rev() {
            let Some(n) = node else { break };
            tx.execute("UPDATE category SET name_ar = ?1 WHERE id = ?2", params![name_ar, n])?;
            node = tx.query_row("SELECT parent_id FROM category WHERE id = ?1", [n], |r| r.get(0))?;
        }
        Ok(id)
    };
    let oils = cat("Épicerie / Huiles", &["بقالة", "زيوت"])?;
    let grocery = cat("Épicerie / Sucre, semoule et pâtes", &["بقالة", "سكر وسميد وعجائن"])?;
    let dairy = cat("Frais / Produits laitiers", &["طازج", "مشتقات الحليب"])?;
    let bakery = cat("Frais / Boulangerie", &["طازج", "مخبزة"])?;
    let water = cat("Boissons / Eaux", &["مشروبات", "مياه"])?;
    let sodas = cat("Boissons / Boissons gazeuses", &["مشروبات", "مشروبات غازية"])?;
    let fresh = cat("Fruits et légumes", &["خضر وفواكه"])?;
    let deli = cat("Frais / Coupe", &["طازج", "بالقطعة"])?;
    let hygiene = cat("Hygiène", &["نظافة"])?;

    let brand = |n: &str| brand_by_name(&tx, n);
    let value = |a: &str, v: &str, ar: &str| -> Result<i64> {
        let id = value_by_name(&tx, a, v)?;
        tx.execute("UPDATE attribute_value SET name_ar = ?1 WHERE id = ?2", params![ar, id])?;
        Ok(id)
    };

    let tpl = |name: &str, ar: &str, category: Option<i64>, brand: Option<i64>, tva: i64, uom: &str| Template {
        id: None,
        name: name.into(),
        name_ar: Some(ar.into()),
        category_id: category,
        brand_id: brand,
        tva_rate: tva,
        uom: uom.into(),
        by_weight: false,
        track_lots: false,
        max_price: None,
        image: None,
        active: true,
    };
    let save = |t: Template, variants: Vec<Variant>| write_template(&tx, &t, &variants, store_id, user_id).map(|_| ());

    // Oil: one template, three variants by contenance.
    let mut oil = Vec::new();
    for (i, (v, ar, price, cost)) in [("1 L", "1 ل", 25_000, 21_000), ("2 L", "2 ل", 48_000, 41_000), ("5 L", "5 ل", 115_000, 98_000)]
        .into_iter()
        .enumerate()
    {
        let mut variant = demo_variant(price, cost, &[(&code(1 + i as u32), 1.0)], qty(40.0));
        variant.value_ids = vec![value("Contenance", v, ar)?];
        oil.push(variant);
    }
    tx.execute("UPDATE attribute SET name_ar = 'السعة' WHERE name = 'Contenance'", [])?;
    save(tpl("Huile Elio", "زيت إليو", oils, brand("Cevital")?, 9, "unit"), oil)?;

    // Soft drink: variants by flavour.
    let mut soda = Vec::new();
    for (i, (v, ar, price)) in [("Selecto", "سيليكتو", 17_000), ("Limonade", "ليموناضة", 15_000), ("Orange", "برتقال", 15_000)]
        .into_iter()
        .enumerate()
    {
        let mut variant = demo_variant(price, price * 75 / 100, &[(&code(10 + i as u32), 1.0)], qty(60.0));
        variant.value_ids = vec![value("Parfum", v, ar)?];
        soda.push(variant);
    }
    tx.execute("UPDATE attribute SET name_ar = 'النكهة' WHERE name = 'Parfum'", [])?;
    save(tpl("Hamoud Boualem 2 L", "حمود بوعلام 2 ل", sodas, brand("Hamoud Boualem")?, 19, "unit"), soda)?;

    // Water: bottle, pack of 6, bundle of 24.
    save(
        tpl("Eau minérale Ifri 1,5 L", "مياه معدنية إفري 1.5 ل", water, brand("Ifri")?, 19, "unit"),
        vec![demo_variant(4_500, 3_000, &[(&code(20), 1.0), (&code(21), 6.0), (&code(22), 24.0)], qty(480.0))],
    )?;

    // Capped and exempt basics.
    let mut milk = tpl("Lait pasteurisé en sachet 1 L", "حليب مبستر في كيس 1 ل", dairy, None, 0, "unit");
    milk.max_price = Some(2_500);
    save(milk, vec![demo_variant(2_500, 2_300, &[(&code(30), 1.0)], qty(100.0))])?;
    let mut bread = tpl("Pain baguette", "خبز", bakery, None, 0, "unit");
    bread.max_price = Some(1_000);
    save(bread, vec![demo_variant(1_000, 800, &[("PAIN", 1.0)], qty(200.0))])?;
    save(
        tpl("Semoule moyenne 1 kg", "سميد متوسط 1 كغ", grocery, None, 0, "unit"),
        vec![demo_variant(9_000, 7_500, &[(&code(31), 1.0)], qty(80.0))],
    )?;
    let mut sugar = tpl("Sucre Skor 1 kg", "سكر سكور 1 كغ", grocery, brand("Cevital")?, 9, "unit");
    sugar.max_price = Some(9_000);
    save(sugar, vec![demo_variant(9_000, 8_000, &[(&code(32), 1.0)], qty(120.0))])?;
    save(
        tpl("Yaourt aromatisé Soummam", "ياغورت معطر الصومام", dairy, brand("Soummam")?, 19, "unit"),
        vec![demo_variant(2_500, 1_800, &[(&code(40), 1.0), (&code(41), 8.0)], qty(160.0))],
    )?;
    save(
        tpl("Yaourt nature Danone", "ياغورت طبيعي دانون", dairy, brand("Danone Djurdjura")?, 19, "unit"),
        vec![demo_variant(3_000, 2_200, &[(&code(42), 1.0)], qty(120.0))],
    )?;
    save(
        tpl("Savon de toilette 125 g", "صابون 125 غ", hygiene, None, 19, "unit"),
        vec![demo_variant(9_000, 6_500, &[(&code(50), 1.0)], qty(60.0))],
    )?;
    save(
        tpl("Dentifrice 75 ml", "معجون أسنان 75 مل", hygiene, None, 19, "unit"),
        vec![demo_variant(18_000, 13_000, &[(&code(51), 1.0)], qty(40.0))],
    )?;

    // Weighed at the scale: label 21 + scale code + grams.
    for (name, ar, category, tva, price, cost, scale) in [
        ("Tomates", "طماطم", fresh, 0, 12_000, 9_000, "00001"),
        ("Olives vertes", "زيتون أخضر", deli, 19, 60_000, 45_000, "00002"),
    ] {
        let mut t = tpl(name, ar, category, None, tva, "kg");
        t.by_weight = true;
        let mut v = demo_variant(price, cost, &[], qty(25.0));
        v.scale_code = Some(scale.into());
        save(t, vec![v])?;
    }

    let product = |barcode: &str| -> Result<i64> {
        Ok(tx.query_row("SELECT product_id FROM product_barcode WHERE code = ?1", [barcode], |r| r.get(0))?)
    };
    tx.execute("INSERT INTO price_list (name, kind) VALUES ('Prix de gros', 'wholesale')", [])?;
    let wholesale = tx.last_insert_rowid();
    for (barcode, price, min_qty) in [(code(20), 4_000, 24.0), (code(32), 8_700, 10.0)] {
        tx.execute(
            "INSERT INTO price_list_item (price_list_id, product_id, price, min_qty) VALUES (?1, ?2, ?3, ?4)",
            params![wholesale, product(&barcode)?, price, min_qty],
        )?;
    }
    tx.execute(
        "INSERT INTO price_list (name, kind, date_from, date_to)
         VALUES ('Promo du mois', 'promo', date('now', 'localtime', '-1 day'), date('now', 'localtime', '+30 days'))",
        [],
    )?;
    let promo = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO price_list_item (price_list_id, product_id, price, min_qty) VALUES (?1, ?2, 15000, 0)",
        params![promo, product(&code(10))?],
    )?;
    tx.commit()?;
    Ok(())
}

// ---------- promotions ----------
// Tables in customer::MIGRATION. The till applies the best running promotion of each line, on the price of the day
// (already capped by the legal max price); a promotion only lowers a line, never below 0.

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct PromoTarget {
    pub kind: String,
    pub target_id: i64,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct Promotion {
    pub id: Option<i64>,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub value: i64,
    #[serde(default)]
    pub buy_qty: i64,
    #[serde(default)]
    pub free_qty: i64,
    #[serde(default)]
    pub bundle_qty: i64,
    #[serde(default)]
    pub date_from: Option<String>,
    #[serde(default)]
    pub date_to: Option<String>,
    #[serde(default)]
    pub days: Option<String>,
    #[serde(default)]
    pub time_from: Option<String>,
    #[serde(default)]
    pub time_to: Option<String>,
    #[serde(default = "yes")]
    pub active: bool,
    #[serde(default)]
    pub store_ids: Vec<i64>,
    #[serde(default)]
    pub targets: Vec<PromoTarget>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct PromoHit {
    pub id: i64,
    pub name: String,
    pub discount: i64,
}

const PROMO_KINDS: [&str; 4] = ["percent", "amount", "buy_get", "bundle"];

fn check_time(t: &Option<String>) -> Result<Option<String>> {
    match blank(t) {
        Some(s) if chrono::NaiveTime::parse_from_str(&s, "%H:%M").is_err() => user_err("bad_time"),
        other => Ok(other),
    }
}

pub fn save_promotion(conn: &Connection, p: &Promotion) -> Result<i64> {
    if p.name.trim().is_empty() {
        return user_err("name_required");
    }
    if !PROMO_KINDS.contains(&p.kind.as_str()) {
        return user_err("bad_kind");
    }
    let ok = match p.kind.as_str() {
        "percent" => (1..=10_000).contains(&p.value),
        "amount" => p.value > 0,
        "buy_get" => p.buy_qty >= 1 && p.free_qty >= 1 && p.buy_qty <= 1000 && p.free_qty <= 1000,
        _ => p.bundle_qty >= 2 && p.bundle_qty <= 1000 && p.value > 0,
    };
    if !ok {
        return user_err("bad_promotion");
    }
    let (from, to) = (check_date(&p.date_from)?, check_date(&p.date_to)?);
    if from.is_some() && to.is_some() && from > to {
        return user_err("bad_dates");
    }
    let days = blank(&p.days);
    if days.as_deref().is_some_and(|d| !d.chars().all(|c| ('1'..='7').contains(&c))) {
        return user_err("bad_days");
    }
    let (t_from, t_to) = (check_time(&p.time_from)?, check_time(&p.time_to)?);
    if t_from.is_some() != t_to.is_some() || (t_from.is_some() && t_from == t_to) {
        return user_err("bad_time");
    }
    if p.targets.is_empty() {
        return user_err("targets_required");
    }
    let (value, buy, free, bundle) = match p.kind.as_str() {
        "buy_get" => (0, p.buy_qty, p.free_qty, 0),
        "bundle" => (p.value, 0, 0, p.bundle_qty),
        _ => (p.value, 0, 0, 0),
    };
    let tx = conn.unchecked_transaction()?;
    let id = match p.id {
        Some(id) => {
            let n = tx.execute(
                "UPDATE promotion SET name=?1, kind=?2, value=?3, buy_qty=?4, free_qty=?5, bundle_qty=?6, date_from=?7, date_to=?8,
                        days=?9, time_from=?10, time_to=?11, active=?12 WHERE id=?13",
                params![p.name.trim(), p.kind, value, buy, free, bundle, from, to, days, t_from, t_to, p.active, id],
            )?;
            if n == 0 {
                return user_err("not_found");
            }
            tx.execute("DELETE FROM promotion_store WHERE promotion_id = ?1", [id])?;
            tx.execute("DELETE FROM promotion_target WHERE promotion_id = ?1", [id])?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO promotion (name, kind, value, buy_qty, free_qty, bundle_qty, date_from, date_to, days, time_from, time_to,
                                        active, created)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![p.name.trim(), p.kind, value, buy, free, bundle, from, to, days, t_from, t_to, p.active, crate::db::now()],
            )?;
            tx.last_insert_rowid()
        }
    };
    for s in &p.store_ids {
        let exists: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM store WHERE id = ?1)", [s], |r| r.get(0))?;
        if !exists {
            return user_err("unknown_store");
        }
        tx.execute("INSERT OR IGNORE INTO promotion_store (promotion_id, store_id) VALUES (?1, ?2)", params![id, s])?;
    }
    for t in &p.targets {
        let table = match t.kind.as_str() {
            "product" => "product",
            "template" => "product_template",
            "category" => "category",
            "brand" => "brand",
            _ => return user_err("bad_target"),
        };
        let exists: bool = tx.query_row(&format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1)"), [t.target_id], |r| r.get(0))?;
        if !exists {
            return user_err("bad_target");
        }
        tx.execute(
            "INSERT OR IGNORE INTO promotion_target (promotion_id, kind, target_id) VALUES (?1, ?2, ?3)",
            params![id, t.kind, t.target_id],
        )?;
    }
    tx.commit()?;
    Ok(id)
}

fn promo_targets(conn: &Connection, id: i64) -> Result<Vec<PromoTarget>> {
    Ok(conn
        .prepare(
            &format!("SELECT {TARGET_COLUMNS} FROM promotion_target t WHERE t.promotion_id = ?1 ORDER BY t.kind, 3"),
        )?
        .query_map([id], |r| Ok(PromoTarget { kind: r.get(0)?, target_id: r.get(1)?, name: r.get(2)? }))?
        .collect::<rusqlite::Result<_>>()?)
}

const TARGET_COLUMNS: &str = "t.kind, t.target_id, CASE t.kind WHEN 'product' THEN (SELECT name FROM product WHERE id = t.target_id)
                                                     WHEN 'template' THEN (SELECT name FROM product_template WHERE id = t.target_id)
                                                     WHEN 'category' THEN (SELECT name FROM category WHERE id = t.target_id)
                                                     ELSE (SELECT name FROM brand WHERE id = t.target_id) END";

pub fn get_promotion(conn: &Connection, id: i64) -> Result<Promotion> {
    let p = conn
        .query_row(
            "SELECT id, name, kind, value, buy_qty, free_qty, bundle_qty, date_from, date_to, days, time_from, time_to, active
             FROM promotion WHERE id = ?1",
            [id],
            |r| {
                Ok(Promotion {
                    id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, value: r.get(3)?, buy_qty: r.get(4)?, free_qty: r.get(5)?,
                    bundle_qty: r.get(6)?, date_from: r.get(7)?, date_to: r.get(8)?, days: r.get(9)?, time_from: r.get(10)?,
                    time_to: r.get(11)?, active: r.get(12)?, store_ids: vec![], targets: vec![],
                })
            },
        )
        .optional()?;
    let Some(mut p) = p else { return user_err("not_found") };
    p.store_ids = conn
        .prepare("SELECT store_id FROM promotion_store WHERE promotion_id = ?1 ORDER BY store_id")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    p.targets = promo_targets(conn, id)?;
    Ok(p)
}

fn promo_runs_at(days: &Option<String>, from: &Option<String>, to: &Option<String>, at: &chrono::NaiveDateTime) -> bool {
    use chrono::Datelike;
    let day = char::from(b'0' + at.weekday().number_from_monday() as u8);
    if days.as_deref().is_some_and(|d| !d.is_empty() && !d.contains(day)) {
        return false;
    }
    match (from.as_deref(), to.as_deref()) {
        (Some(f), Some(t)) => {
            let now = at.format("%H:%M").to_string();
            let now = now.as_str();
            if f < t { f <= now && now < t } else { now >= f || now < t }
        }
        _ => true,
    }
}

// Few queries whatever the number of promotions: the counters come from one indexed pass over the sale lines.
pub fn list_promotions(conn: &Connection) -> Result<Value> {
    let at = crate::db::local_now();
    let today = at.format("%Y-%m-%d").to_string();
    let mut stores: HashMap<i64, Vec<i64>> = HashMap::new();
    let mut store_names: HashMap<i64, Vec<String>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT ps.promotion_id, ps.store_id, s.name FROM promotion_store ps JOIN store s ON s.id = ps.store_id ORDER BY ps.store_id")?;
    for r in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))? {
        let (id, store, name) = r?;
        stores.entry(id).or_default().push(store);
        store_names.entry(id).or_default().push(name);
    }
    for names in store_names.values_mut() {
        names.sort();
    }
    let mut targets: HashMap<i64, Vec<PromoTarget>> = HashMap::new();
    let mut stmt = conn.prepare(&format!("SELECT t.promotion_id, {TARGET_COLUMNS} FROM promotion_target t ORDER BY t.promotion_id, t.kind, 4"))?;
    for r in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, PromoTarget { kind: r.get(1)?, target_id: r.get(2)?, name: r.get(3)? })))? {
        let (id, t) = r?;
        targets.entry(id).or_default().push(t);
    }
    let mut used: HashMap<i64, (i64, i64)> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT promotion_id, COUNT(*), COALESCE(SUM(promo_discount), 0) FROM sale_line WHERE promotion_id IS NOT NULL GROUP BY promotion_id",
    )?;
    for r in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))))? {
        let (id, n) = r?;
        used.insert(id, n);
    }
    let mut stmt = conn.prepare(
        "SELECT id, name, kind, value, buy_qty, free_qty, bundle_qty, date_from, date_to, days, time_from, time_to, active
         FROM promotion ORDER BY active DESC, COALESCE(date_to, '9999') DESC, name",
    )?;
    let list: Vec<Promotion> = stmt
        .query_map([], |r| {
            Ok(Promotion {
                id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, value: r.get(3)?, buy_qty: r.get(4)?, free_qty: r.get(5)?,
                bundle_qty: r.get(6)?, date_from: r.get(7)?, date_to: r.get(8)?, days: r.get(9)?, time_from: r.get(10)?,
                time_to: r.get(11)?, active: r.get(12)?, store_ids: vec![], targets: vec![],
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::with_capacity(list.len());
    for mut p in list {
        let id = p.id.unwrap_or(0);
        p.store_ids = stores.remove(&id).unwrap_or_default();
        p.targets = targets.remove(&id).unwrap_or_default();
        let in_dates = p.date_from.as_deref().is_none_or(|d| d <= today.as_str()) && p.date_to.as_deref().is_none_or(|d| d >= today.as_str());
        let state = if !p.active {
            "off"
        } else if p.date_to.as_deref().is_some_and(|d| d < today.as_str()) {
            "ended"
        } else if p.date_from.as_deref().is_some_and(|d| d > today.as_str()) {
            "planned"
        } else if in_dates && promo_runs_at(&p.days, &p.time_from, &p.time_to, &at) {
            "running"
        } else {
            "waiting"
        };
        let (lines, given) = used.get(&id).copied().unwrap_or((0, 0));
        let mut v = json!(p);
        v["state"] = json!(state);
        v["stores"] = json!(store_names.remove(&id).unwrap_or_default());
        v["lines"] = json!(lines);
        v["given"] = json!(given);
        out.push(v);
    }
    Ok(Value::Array(out))
}

/// Discount of one promotion on a line of `qty` at `unit_price` (gross = line total before any discount).
/// Free items and bundles need whole units.
pub fn promo_discount(kind: &str, value: i64, buy: i64, free: i64, bundle: i64, qty: f64, unit_price: i64, gross: i64, whole: bool) -> i64 {
    let d = match kind {
        "percent" => (gross as i128 * value as i128 / 10_000) as i64,
        "amount" => (value.min(unit_price) as f64 * qty).round() as i64,
        "buy_get" if whole && buy + free > 0 => (qty as i64 / (buy + free)) * free * unit_price,
        "bundle" if whole && bundle > 0 => {
            let groups = qty as i64 / bundle;
            groups * (bundle * unit_price - value).max(0)
        }
        _ => 0,
    };
    d.clamp(0, gross.max(0))
}

struct RunningPromo {
    id: i64,
    name: String,
    kind: String,
    value: i64,
    buy: i64,
    free: i64,
    bundle: i64,
    // Units of the different articles it targets add up (a whole article, a category, a brand, several articles).
    grouped: bool,
}

// Promotions running for this article in this store at this moment.
fn running_promotions(conn: &Connection, store_id: Option<i64>, product_id: i64, at: &chrono::NaiveDateTime) -> Result<Vec<RunningPromo>> {
    let day = at.format("%Y-%m-%d").to_string();
    let mut stmt = conn.prepare_cached(
        "SELECT pr.id, pr.name, pr.kind, pr.value, pr.buy_qty, pr.free_qty, pr.bundle_qty, pr.days, pr.time_from, pr.time_to,
                (SELECT COUNT(*) <> 1 OR MIN(x.kind) <> 'product' FROM promotion_target x WHERE x.promotion_id = pr.id)
         FROM promotion pr
         WHERE pr.active = 1
           AND (pr.date_from IS NULL OR pr.date_from <= ?1) AND (pr.date_to IS NULL OR pr.date_to >= ?1)
           AND (NOT EXISTS (SELECT 1 FROM promotion_store ps WHERE ps.promotion_id = pr.id)
                OR EXISTS (SELECT 1 FROM promotion_store ps WHERE ps.promotion_id = pr.id AND ps.store_id = ?2))
           AND EXISTS (SELECT 1 FROM promotion_target t WHERE t.promotion_id = pr.id AND (
                  (t.kind = 'product' AND t.target_id = ?3)
               OR (t.kind = 'template' AND t.target_id = (SELECT p.template_id FROM product p WHERE p.id = ?3))
               OR (t.kind = 'brand' AND t.target_id = (SELECT tp.brand_id FROM product p JOIN product_template tp ON tp.id = p.template_id WHERE p.id = ?3))
               OR (t.kind = 'category' AND t.target_id IN (
                      WITH RECURSIVE up(id) AS (
                          SELECT tp.category_id FROM product p JOIN product_template tp ON tp.id = p.template_id WHERE p.id = ?3
                          UNION SELECT c.parent_id FROM category c JOIN up ON c.id = up.id WHERE c.parent_id IS NOT NULL)
                      SELECT id FROM up WHERE id IS NOT NULL))))
         ORDER BY pr.id",
    )?;
    let rows = stmt.query_map(params![day, store_id, product_id], |r| {
        Ok((
            RunningPromo {
                id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, value: r.get(3)?, buy: r.get(4)?, free: r.get(5)?,
                bundle: r.get(6)?, grouped: r.get(10)?,
            },
            (r.get::<_, Option<String>>(7)?, r.get::<_, Option<String>>(8)?, r.get::<_, Option<String>>(9)?),
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (p, (days, t_from, t_to)) = row?;
        if promo_runs_at(&days, &t_from, &t_to, at) {
            out.push(p);
        }
    }
    Ok(out)
}

fn line_discount(p: &RunningPromo, l: &PromoLine) -> i64 {
    let whole = l.qty.fract() == 0.0 && l.qty > 0.0;
    promo_discount(&p.kind, p.value, p.buy, p.free, p.bundle, l.qty, l.unit_price, l.gross, whole)
}

/// The promotion giving the biggest discount on this line alone in this store at this moment, if any.
pub fn best_promotion(
    conn: &Connection,
    store_id: Option<i64>,
    product_id: i64,
    qty: f64,
    unit_price: i64,
    gross: i64,
    at: &chrono::NaiveDateTime,
) -> Result<Option<PromoHit>> {
    let line = PromoLine { product_id, qty, unit_price, gross };
    let mut best: Option<PromoHit> = None;
    for p in running_promotions(conn, store_id, product_id, at)? {
        let discount = line_discount(&p, &line);
        if discount > 0 && best.as_ref().is_none_or(|b| discount > b.discount) {
            best = Some(PromoHit { id: p.id, name: p.name, discount });
        }
    }
    Ok(best)
}

#[derive(Debug, Clone)]
pub struct PromoLine {
    pub product_id: i64,
    pub qty: f64,
    pub unit_price: i64,
    // Line total before any discount.
    pub gross: i64,
}

// "3 pour 2" or "3 for 500 DA" on several articles: the units of the lines are put together, most expensive
// first, in groups of buy + free (or of the bundle size); in each group the cheapest units are free.
// Returns the discount of each line. Only whole units count.
fn group_discounts(p: &RunningPromo, lines: &[(usize, &PromoLine)]) -> Vec<(usize, i64)> {
    let size = if p.kind == "buy_get" { p.buy + p.free } else { p.bundle };
    let mut units: Vec<(i64, usize)> = Vec::new();
    for (i, l) in lines {
        if l.qty.fract() == 0.0 && l.qty > 0.0 {
            units.extend(std::iter::repeat_n((l.unit_price, *i), l.qty as usize));
        }
    }
    units.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut off: HashMap<usize, i64> = HashMap::new();
    if size > 0 {
        for chunk in units.chunks_exact(size as usize) {
            if p.kind == "buy_get" {
                for (price, i) in &chunk[p.buy as usize..] {
                    *off.entry(*i).or_default() += price;
                }
            } else {
                let sum: i64 = chunk.iter().map(|u| u.0).sum();
                let d = (sum - p.value).max(0);
                let mut given = 0;
                for (k, (price, i)) in chunk.iter().enumerate() {
                    let share = if k + 1 == chunk.len() { d - given } else { d * price / sum.max(1) };
                    given += share;
                    *off.entry(*i).or_default() += share;
                }
            }
        }
    }
    lines.iter().map(|(i, l)| (*i, off.get(i).copied().unwrap_or(0).clamp(0, l.gross.max(0)))).collect()
}

type Pick<'a> = Option<(i64, &'a RunningPromo, Vec<(usize, i64)>)>;

fn consider<'a>(total: i64, p: &'a RunningPromo, split: Vec<(usize, i64)>, best: &mut Pick<'a>) {
    if total > 0 && best.as_ref().is_none_or(|b| total > b.0) {
        *best = Some((total, p, split));
    }
}

/// The promotions of a whole ticket, one per line at most (None in: no promotion for that line, e.g. a typed price).
/// A promotion on one article works line by line; on a whole article, a category, a brand or several articles,
/// "buy X get Y" and bundles count the units of all its lines together. The biggest discount is taken first.
pub fn ticket_promotions(
    conn: &Connection,
    store_id: Option<i64>,
    lines: &[Option<PromoLine>],
    at: &chrono::NaiveDateTime,
) -> Result<Vec<Option<PromoHit>>> {
    let mut found: Vec<Vec<RunningPromo>> = Vec::with_capacity(lines.len());
    for l in lines {
        found.push(match l {
            Some(l) => running_promotions(conn, store_id, l.product_id, at)?,
            None => vec![],
        });
    }
    let mut out: Vec<Option<PromoHit>> = vec![None; lines.len()];
    let mut free: Vec<bool> = lines.iter().map(Option::is_some).collect();
    loop {
        // (total, promotion, discount per line)
        let mut best: Pick = None;
        let mut seen = HashSet::new();
        for (i, promos) in found.iter().enumerate().filter(|(i, _)| free[*i]) {
            let line = lines[i].as_ref().unwrap();
            for p in promos {
                if p.grouped && matches!(p.kind.as_str(), "buy_get" | "bundle") {
                    if !seen.insert(p.id) {
                        continue;
                    }
                    let members: Vec<(usize, &PromoLine)> = (0..lines.len())
                        .filter(|j| free[*j] && found[*j].iter().any(|q| q.id == p.id))
                        .map(|j| (j, lines[j].as_ref().unwrap()))
                        .collect();
                    let split = group_discounts(p, &members);
                    consider(split.iter().map(|x| x.1).sum(), p, split, &mut best);
                } else {
                    let d = line_discount(p, line);
                    consider(d, p, vec![(i, d)], &mut best);
                }
            }
        }
        let Some((_, p, split)) = best else { break };
        for (i, d) in split {
            free[i] = false;
            if d > 0 {
                out[i] = Some(PromoHit { id: p.id, name: p.name.clone(), discount: d });
            }
        }
    }
    Ok(out)
}

// ---------- seasons (collections) and the size × colour grid ----------

// A season groups the articles of one collection ("Été 2026", "Aïd 2026"): filter, archive at once, sell-through.
pub fn list_seasons(conn: &Connection) -> Result<Value> {
    crate::stock::rows(
        conn,
        "SELECT s.id, s.name, s.name_ar, s.active, (SELECT COUNT(*) FROM product_template t WHERE t.season_id = s.id) AS templates
         FROM season s ORDER BY s.active DESC, s.id DESC",
        [],
    )
    .map(Value::from)
}

pub fn save_season(conn: &Connection, id: Option<i64>, name: &str, name_ar: &Option<String>) -> Result<i64> {
    let name = name.trim();
    if name.is_empty() {
        return user_err("season_name_required");
    }
    let taken: Option<i64> =
        conn.query_row("SELECT id FROM season WHERE name = ?1 COLLATE NOCASE AND id IS NOT ?2", params![name, id], |r| r.get(0)).optional()?;
    if taken.is_some() {
        return user_err(format!("season_exists:{name}"));
    }
    match id {
        Some(id) => {
            if conn.execute("UPDATE season SET name = ?1, name_ar = ?2 WHERE id = ?3", params![name, blank(name_ar), id])? == 0 {
                return user_err("unknown_season");
            }
            Ok(id)
        }
        None => {
            conn.execute("INSERT INTO season (name, name_ar) VALUES (?1, ?2)", params![name, blank(name_ar)])?;
            Ok(conn.last_insert_rowid())
        }
    }
}

// Archives (or restores) a whole collection: the season and every article in it. Returns the number of articles.
pub fn set_season_active(conn: &Connection, id: i64, active: bool) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    if tx.execute("UPDATE season SET active = ?1 WHERE id = ?2", params![active, id])? == 0 {
        return user_err("unknown_season");
    }
    tx.execute(
        "UPDATE product SET active = ?1 WHERE template_id IN (SELECT id FROM product_template WHERE season_id = ?2 AND active <> ?1)",
        params![active, id],
    )?;
    let n = tx.execute("UPDATE product_template SET active = ?1 WHERE season_id = ?2 AND active <> ?1", params![active, id])?;
    tx.commit()?;
    Ok(n)
}

// The season sent with the template (template.season_id, null clears it); None keeps the stored one.
pub fn season_arg(args: &Value) -> Result<Option<Option<i64>>> {
    match args.get("template").and_then(|t| t.get("season_id")) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(v) => v.as_i64().map(|id| Some(Some(id))).ok_or_else(|| Error::User("unknown_season".into())),
    }
}

pub fn set_template_season(conn: &Connection, template_id: i64, season_id: Option<i64>) -> Result<()> {
    if let Some(s) = season_id {
        let exists: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM season WHERE id = ?1)", [s], |r| r.get(0))?;
        if !exists {
            return user_err("unknown_season");
        }
    }
    conn.execute("UPDATE product_template SET season_id = ?1 WHERE id = ?2", params![season_id, template_id])?;
    Ok(())
}

// "Manteau en laine – Hiver 2025" belongs to the season "Hiver 2025": the part after the last dash, when it ends with a year.
fn season_in_name(name: &str) -> Option<String> {
    let (_, tail) = name.rsplit_once(" – ").or_else(|| name.rsplit_once(" - "))?;
    let tail = tail.trim();
    let year = tail.rsplit(' ').next()?;
    (tail.len() > year.len() && year.len() == 4 && year.chars().all(|c| c.is_ascii_digit())).then(|| tail.to_string())
}

// Articles without a season whose name ends with one: the seasons to create (preview), or created and set (apply).
pub fn seasons_from_names(conn: &Connection, apply: bool) -> Result<Value> {
    let found: Vec<(i64, String, Option<String>)> = conn
        .prepare("SELECT id, name, name_ar FROM product_template WHERE season_id IS NULL ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut groups: Vec<(String, Option<String>, Vec<i64>)> = vec![];
    for (id, name, name_ar) in found {
        let Some(season) = season_in_name(&name) else { continue };
        let ar = name_ar.as_deref().and_then(season_in_name);
        match groups.iter_mut().find(|g| norm_name(&g.0) == norm_name(&season)) {
            Some(g) => {
                g.2.push(id);
                if g.1.is_none() {
                    g.1 = ar;
                }
            }
            None => groups.push((season, ar, vec![id])),
        }
    }
    if apply {
        let tx = conn.unchecked_transaction()?;
        for (name, name_ar, ids) in &groups {
            let existing: Option<i64> =
                tx.query_row("SELECT id FROM season WHERE name = ?1 COLLATE NOCASE", [name], |r| r.get(0)).optional()?;
            let sid = match existing {
                Some(s) => s,
                None => save_season(&tx, None, name, name_ar)?,
            };
            for id in ids {
                tx.execute("UPDATE product_template SET season_id = ?1 WHERE id = ?2", params![sid, id])?;
            }
        }
        tx.commit()?;
    }
    Ok(json!(groups.iter().map(|(name, name_ar, ids)| json!({ "name": name, "name_ar": name_ar, "templates": ids.len() })).collect::<Vec<_>>()))
}

// Per season (and the articles without one, id null): units received (receipts and opening stock, less supplier returns),
// units sold (less customer returns), % sold, stock left and its value at cost. All stores together.
pub fn sell_through(conn: &Connection, hidden: &HashSet<i64>) -> Result<Vec<Value>> {
    let mut out = crate::stock::rows(
        conn,
        "WITH m AS (
             SELECT product_id,
                    SUM(CASE WHEN reason IN ('receipt', 'opening', 'initial', 'supplier_return') THEN qty ELSE 0 END) AS received,
                    -SUM(CASE WHEN reason IN ('sale', 'refund') THEN qty ELSE 0 END) AS sold
             FROM stock_move GROUP BY product_id)
         SELECT s.id, COALESCE(s.name, '') AS name, s.name_ar, COALESCE(s.active, 1) AS active,
                COUNT(DISTINCT t.id) AS templates, COUNT(DISTINCT CASE WHEN t.active = 1 THEN t.id END) AS active_templates,
                COALESCE(SUM(m.received), 0) AS received, COALESCE(SUM(m.sold), 0) AS sold,
                COALESCE(SUM(p.stock_qty), 0) AS stock_qty,
                CAST(ROUND(COALESCE(SUM(MAX(p.stock_qty, 0) * p.cost_price), 0)) AS INTEGER) AS stock_cost,
                GROUP_CONCAT(p.id) AS ids
         FROM product_template t
         JOIN product p ON p.template_id = t.id
         LEFT JOIN m ON m.product_id = p.id
         LEFT JOIN season s ON s.id = t.season_id
         WHERE t.service = 0
         GROUP BY t.season_id
         ORDER BY s.id IS NULL, s.active DESC, s.id DESC",
        [],
    )?;
    for r in &mut out {
        let (received, sold) = (r["received"].as_f64().unwrap_or(0.0), r["sold"].as_f64().unwrap_or(0.0));
        r["sold_pct"] = if received > 0.0 { json!((sold / received * 1000.0).round() / 10.0) } else { Value::Null };
        let ids = r["ids"].as_str().unwrap_or_default().to_string();
        if ids.split(',').filter_map(|s| s.parse::<i64>().ok()).any(|id| hidden.contains(&id)) {
            r["stock_qty"] = Value::Null;
            r["stock_cost"] = Value::Null;
            r["blind"] = json!(true);
        }
        r.as_object_mut().map(|o| o.remove("ids"));
    }
    // Seasons without any article yet still show, so they can be renamed or archived.
    let empty = crate::stock::rows(
        conn,
        "SELECT id, name, name_ar, active, 0 AS templates, 0 AS active_templates, 0 AS received, 0 AS sold, 0 AS stock_qty,
                0 AS stock_cost, NULL AS sold_pct
         FROM season s WHERE NOT EXISTS (SELECT 1 FROM product_template t JOIN product p ON p.template_id = t.id
                                         WHERE t.season_id = s.id AND t.service = 0)
         ORDER BY id DESC",
        [],
    )?;
    let at = out.iter().position(|r| r["id"].is_null()).unwrap_or(out.len());
    out.splice(at..at, empty);
    Ok(out)
}

// Sales of the period by season, with the figures of the product report (same discounts and refunds).
pub fn season_sales(conn: &Connection, f: &crate::reports::Filter) -> Result<Value> {
    let products = crate::reports::product_stats(conn, f)?;
    let season_of: HashMap<i64, Option<i64>> = conn
        .prepare("SELECT p.id, t.season_id FROM product p JOIN product_template t ON t.id = p.template_id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let names: HashMap<i64, (String, Option<String>)> = conn
        .prepare("SELECT id, name, name_ar FROM season")?
        .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?;
    let mut by: Vec<(Option<i64>, f64, i64, i64, i64)> = vec![];
    for p in &products {
        let s = season_of.get(&p.product_id).copied().flatten();
        let at = match by.iter().position(|b| b.0 == s) {
            Some(i) => i,
            None => {
                by.push((s, 0.0, 0, 0, 0));
                by.len() - 1
            }
        };
        let b = &mut by[at];
        (b.1, b.2, b.3, b.4) = (b.1 + p.qty, b.2 + p.net_ttc, b.3 + p.ht, b.4 + p.cost);
    }
    by.sort_by(|a, b| a.0.is_none().cmp(&b.0.is_none()).then(b.2.cmp(&a.2)));
    let total: i64 = by.iter().map(|b| b.2).sum();
    Ok(json!(by
        .iter()
        .map(|(id, qty, net, ht, cost)| {
            let (name, name_ar) = id.and_then(|i| names.get(&i).cloned()).unwrap_or_default();
            json!({
                "id": id, "name": name, "name_ar": name_ar, "qty": qty, "net_ttc": net, "ht": ht, "cost": cost, "margin": ht - cost,
                "share": if total != 0 { (*net as f64 / total as f64 * 1000.0).round() / 10.0 } else { 0.0 },
            })
        })
        .collect::<Vec<_>>()))
}

fn is_size(name: &str) -> bool {
    let n = norm_name(name);
    ["taille", "pointure", "size", "مقاس", "المقاس", "قياس"].iter().any(|k| n.contains(k))
}

// Size × colour grid of an article with two attributes: rows are one attribute (the size by default), columns the
// other, a cell is a variant with its stock per store. Also what a receipt typed as a grid needs (product_id per cell).
// `hidden`: per store, the variants under a blind count (their quantity stays null).
pub fn variant_grid(conn: &Connection, template_id: i64, row_attribute: Option<i64>, hidden: &HashMap<i64, HashSet<i64>>) -> Result<Value> {
    let variants = crate::stock::rows(
        conn,
        "SELECT p.id AS product_id, p.name, p.name_ar, p.active, p.sale_price, p.cost_price,
                (SELECT code FROM product_barcode WHERE product_id = p.id ORDER BY qty <> 1, id LIMIT 1) AS barcode
         FROM product p WHERE p.template_id = ?1 ORDER BY p.id",
        [template_id],
    )?;
    if variants.is_empty() {
        return user_err("unknown_template");
    }
    // product -> (attribute -> value), and the values met per attribute in their own order.
    let mut values: HashMap<i64, HashMap<i64, i64>> = HashMap::new();
    let mut attributes: Vec<(i64, String, Option<String>)> = vec![];
    let mut used: HashMap<i64, Vec<(i64, String, Option<String>)>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT pv.product_id, a.id, a.name, a.name_ar, v.id, v.name, v.name_ar
         FROM product_attribute_value pv JOIN attribute_value v ON v.id = pv.value_id JOIN attribute a ON a.id = v.attribute_id
         JOIN product p ON p.id = pv.product_id WHERE p.template_id = ?1 ORDER BY a.id, v.id",
    )?;
    let mut q = stmt.query([template_id])?;
    while let Some(r) = q.next()? {
        let (pid, aid, vid): (i64, i64, i64) = (r.get(0)?, r.get(1)?, r.get(4)?);
        values.entry(pid).or_default().insert(aid, vid);
        if !attributes.iter().any(|a| a.0 == aid) {
            attributes.push((aid, r.get(2)?, r.get(3)?));
        }
        let list = used.entry(aid).or_default();
        if !list.iter().any(|v| v.0 == vid) {
            list.push((vid, r.get(5)?, r.get(6)?));
        }
    }
    let complete = attributes.len() == 2
        && variants.iter().all(|v| values.get(&v["product_id"].as_i64().unwrap_or(0)).is_some_and(|m| m.len() == 2));
    if !complete {
        return Ok(json!({ "template_id": template_id, "available": false }));
    }
    let row_at = match row_attribute.and_then(|id| attributes.iter().position(|a| a.0 == id)) {
        Some(i) => i,
        None => attributes.iter().position(|a| is_size(&a.1)).unwrap_or(0),
    };
    let (ra, ca) = (&attributes[row_at], &attributes[1 - row_at]);
    let stores = crate::stock::rows(conn, "SELECT id, name FROM store WHERE active = 1 ORDER BY id", [])?;
    let mut stock: HashMap<(i64, i64), f64> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT q.product_id, l.store_id, SUM(q.qty) FROM stock_quant q JOIN location l ON l.id = q.location_id
         JOIN product p ON p.id = q.product_id WHERE p.template_id = ?1 AND l.kind = 'internal' GROUP BY 1, 2",
    )?;
    let mut q = stmt.query([template_id])?;
    while let Some(r) = q.next()? {
        stock.insert((r.get(0)?, r.get(1)?), r.get(2)?);
    }
    let store_ids: Vec<i64> = stores.iter().filter_map(|s| s["id"].as_i64()).collect();
    // Sums that turn null as soon as one hidden quantity is in them.
    let add = |acc: &mut Option<f64>, v: Option<f64>| *acc = acc.zip(v).map(|(a, b)| a + b);
    let mut row_totals: HashMap<i64, Option<f64>> = HashMap::new();
    let mut col_totals: HashMap<i64, Option<f64>> = HashMap::new();
    let mut total = Some(0.0);
    let mut cells = vec![];
    for v in &variants {
        let pid = v["product_id"].as_i64().unwrap_or(0);
        let (rv, cv) = (values[&pid][&ra.0], values[&pid][&ca.0]);
        let mut per_store = serde_json::Map::new();
        let mut qty = Some(0.0);
        for s in &store_ids {
            let q = (!hidden.get(s).is_some_and(|h| h.contains(&pid))).then(|| stock.get(&(pid, *s)).copied().unwrap_or(0.0));
            per_store.insert(s.to_string(), json!(q));
            add(&mut qty, q);
        }
        add(row_totals.entry(rv).or_insert(Some(0.0)), qty);
        add(col_totals.entry(cv).or_insert(Some(0.0)), qty);
        add(&mut total, qty);
        let mut cell = v.clone();
        cell["row"] = json!(rv);
        cell["col"] = json!(cv);
        cell["stock"] = Value::Object(per_store);
        cell["qty"] = json!(qty);
        cells.push(cell);
    }
    let axis = |a: &(i64, String, Option<String>)| json!({ "id": a.0, "name": a.1, "name_ar": a.2 });
    let list = |aid: i64, totals: &HashMap<i64, Option<f64>>| {
        used[&aid].iter().map(|(id, name, name_ar)| json!({ "id": id, "name": name, "name_ar": name_ar, "qty": totals.get(id).copied().flatten() }))
            .collect::<Vec<_>>()
    };
    Ok(json!({
        "template_id": template_id, "available": true,
        "row_attribute": axis(ra), "col_attribute": axis(ca),
        "rows": list(ra.0, &row_totals), "cols": list(ca.0, &col_totals),
        "stores": stores, "cells": cells, "total": total,
    }))
}

// Per store, the variants of a template the user may not see the quantity of (blind count).
pub fn blind_by_store(conn: &Connection, ctx: &Ctx) -> Result<HashMap<i64, HashSet<i64>>> {
    let stores: Vec<i64> =
        conn.prepare("SELECT id FROM store WHERE active = 1")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut out = HashMap::new();
    for s in stores {
        out.insert(s, crate::stock::blind_products(conn, ctx, s)?);
    }
    Ok(out)
}

// ---------- commands ----------

const READ: &[&str] = &["stock.view", "product.edit", "product.price", "product.import"];

// Commands of this module; None when the command belongs to another one.
pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    handle(conn, ctx, cmd, args).transpose()
}

fn handle(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    Ok(Some(match cmd {
        "catalog_search" => {
            require_any(ctx, READ)?;
            let mut list = search_templates(
                conn,
                &arg::<Option<String>>(args, "query")?.unwrap_or_default(),
                arg(args, "category_id")?,
                arg(args, "brand_id")?,
                arg::<Option<bool>>(args, "archived")?.unwrap_or(false),
                arg(args, "season_id")?,
            )?;
            if let (Some(s), Some(items)) = (ctx.store_id, list.as_array_mut()) {
                crate::stock::hide_blind(items, &crate::stock::blind_templates(conn, ctx, s)?, "id", &["stock_qty"]);
            }
            list
        }
        "get_template" => {
            require_any(ctx, READ)?;
            let mut t = get_template(conn, arg(args, "id")?)?;
            if let (Some(s), Some(items)) = (ctx.store_id, t["variants"].as_array_mut()) {
                crate::stock::hide_blind(items, &crate::stock::blind_products(conn, ctx, s)?, "id", &["stock_qty"]);
            }
            t
        }
        "save_template" => {
            let t: Template = arg(args, "template")?;
            let variants: Vec<Variant> = arg(args, "variants")?;
            require(conn, ctx, "product.edit", args)?;
            if prices_changed(conn, &t, &variants)? {
                require(conn, ctx, "product.price", args)?;
            }
            let (track_serials, warranty_months) = crate::serial::flags(conn, t.id, args)?;
            crate::serial::check_flags(conn, &t, &variants, track_serials, warranty_months)?;
            let service = service_flag(conn, t.id, args)?;
            check_service(conn, &t, &variants, service, track_serials)?;
            let season = season_arg(args)?;
            let tx = conn.unchecked_transaction()?;
            let (id, warnings) = write_template(&tx, &t, &variants, ctx.store_id, Some(ctx.user_id))?;
            crate::serial::set_flags(&tx, id, track_serials, warranty_months)?;
            set_service(&tx, id, service, &variants)?;
            if let Some(season) = season {
                set_template_season(&tx, id, season)?;
            }
            tx.commit()?;
            let action = if t.id.is_some() { "product.template_update" } else { "product.template_create" };
            let prices: Vec<i64> = variants.iter().map(|v| v.sale_price).collect();
            ctx.audit(conn, action, id, json!({ "name": t.name, "variants": variants.len(), "prices": prices }))?;
            json!({ "id": id, "warnings": warnings })
        }
        "archive_template" => {
            require(conn, ctx, "product.edit", args)?;
            let id: i64 = arg(args, "id")?;
            let active: bool = arg(args, "active")?;
            set_template_active(conn, id, active)?;
            ctx.audit(conn, "product.archive", id, json!({ "active": active }))?;
            Value::Null
        }
        "list_seasons" => {
            require_any(ctx, READ)?;
            list_seasons(conn)?
        }
        "save_season" => {
            require(conn, ctx, "product.edit", args)?;
            let (name, name_ar): (String, Option<String>) = (arg(args, "name")?, arg(args, "name_ar")?);
            let id = save_season(conn, arg(args, "id")?, &name, &name_ar)?;
            ctx.audit(conn, "product.season", id, json!({ "name": name, "name_ar": name_ar }))?;
            json!(id)
        }
        "archive_season" => {
            require(conn, ctx, "product.edit", args)?;
            let (id, active): (i64, bool) = (arg(args, "id")?, arg(args, "active")?);
            let n = set_season_active(conn, id, active)?;
            ctx.audit(conn, "product.season_archive", id, json!({ "active": active, "templates": n }))?;
            json!(n)
        }
        "seasons_from_names" => {
            let apply = arg::<Option<bool>>(args, "apply")?.unwrap_or(false);
            if apply {
                require(conn, ctx, "product.edit", args)?;
            } else {
                require_any(ctx, READ)?;
            }
            let out = seasons_from_names(conn, apply)?;
            if apply {
                ctx.audit(conn, "product.season_from_names", "", out.clone())?;
            }
            out
        }
        "season_sell_through" => {
            require_any(ctx, READ)?;
            let hidden = match ctx.store_id {
                Some(s) => crate::stock::blind_products(conn, ctx, s)?,
                None => HashSet::new(),
            };
            json!(sell_through(conn, &hidden)?)
        }
        "season_sales" => {
            require(conn, ctx, "report.sales", args)?;
            season_sales(conn, &arg(args, "filter")?)?
        }
        "variant_grid" => {
            require_any(ctx, &["stock.view", "product.edit", "product.price", "product.import", "purchase.view", "purchase.edit"])?;
            variant_grid(conn, arg(args, "template_id")?, arg(args, "row_attribute_id")?, &blind_by_store(conn, ctx)?)?
        }
        "catalog_check" => {
            require_any(ctx, READ)?;
            check_article(conn, arg(args, "template_id")?, &arg::<Option<String>>(args, "name")?.unwrap_or_default(),
                          &arg::<Option<Vec<String>>>(args, "codes")?.unwrap_or_default())?
        }
        "catalog_scan" => {
            require_any(ctx, &["pos.sell", "stock.view"])?;
            json!(scan(conn, &arg::<String>(args, "code")?)?)
        }
        "list_categories" => {
            require_any(ctx, READ)?;
            list_categories(conn)?
        }
        "save_category" => {
            require(conn, ctx, "product.edit", args)?;
            let c: CategoryInput = arg(args, "category")?;
            let id = save_category(conn, &c)?;
            ctx.audit(conn, "product.category", id, json!({ "name": c.name, "parent_id": c.parent_id, "active": c.active }))?;
            json!(id)
        }
        "list_brands" => {
            require_any(ctx, READ)?;
            list_brands(conn)?
        }
        "save_brand" => {
            require(conn, ctx, "product.edit", args)?;
            let name: String = arg(args, "name")?;
            let tx = conn.unchecked_transaction()?;
            let id = save_brand(&tx, arg(args, "id")?, &name)?;
            let name_ar: Option<String> = arg(args, "name_ar")?;
            if args.get("name_ar").is_some() {
                set_brand_ar(&tx, id, &name_ar)?;
            }
            tx.commit()?;
            ctx.audit(conn, "product.brand", id, json!({ "name": name, "name_ar": name_ar }))?;
            json!(id)
        }
        "list_attributes" => {
            require_any(ctx, READ)?;
            list_attributes(conn)?
        }
        "save_attribute" => {
            require(conn, ctx, "product.edit", args)?;
            let a: AttributeInput = arg(args, "attribute")?;
            let id = save_attribute(conn, &a)?;
            let values: Vec<&str> = a.values.iter().map(|v| v.name.as_str()).collect();
            ctx.audit(conn, "product.attribute", id, json!({ "name": a.name, "values": values }))?;
            json!(id)
        }
        "list_price_lists" => {
            require_any(ctx, READ)?;
            list_price_lists(conn)?
        }
        "get_price_list" => {
            require_any(ctx, READ)?;
            get_price_list(conn, arg(args, "id")?)?
        }
        "save_price_list" => {
            require(conn, ctx, "product.price", args)?;
            let l: PriceList = arg(args, "list")?;
            let items: Vec<PriceItemInput> = arg(args, "items")?;
            let (id, warnings) = save_price_list(conn, &l, &items)?;
            ctx.audit(conn, "product.price_list", id, json!({ "name": l.name, "kind": l.kind, "items": items.len(), "active": l.active }))?;
            json!({ "id": id, "warnings": warnings })
        }
        "list_promotions" => {
            require_any(ctx, &["stock.view", "product.edit", "product.price", "pos.sell", "customer.edit"])?;
            list_promotions(conn)?
        }
        "get_promotion" => {
            require_any(ctx, &["stock.view", "product.edit", "product.price", "pos.sell", "customer.edit"])?;
            json!(get_promotion(conn, arg(args, "id")?)?)
        }
        "save_promotion" => {
            require(conn, ctx, "product.price", args)?;
            let p: Promotion = arg(args, "promotion")?;
            let id = save_promotion(conn, &p)?;
            ctx.audit(conn, "product.promotion", id, json!({ "name": p.name, "kind": p.kind, "value": p.value, "active": p.active,
                "from": p.date_from, "to": p.date_to, "targets": p.targets.len() }))?;
            json!(id)
        }
        "price_for" => {
            require_any(ctx, READ)?;
            json!(price_for(conn, arg(args, "product_id")?, ctx.store_id, arg(args, "customer_id")?, arg::<Option<f64>>(args, "qty")?.unwrap_or(1.0))?)
        }
        "catalog_settings" => {
            require_any(ctx, &["stock.view", "product.edit", "admin.settings"])?;
            catalog_settings(conn)?
        }
        "save_catalog_settings" => {
            require(conn, ctx, "admin.settings", args)?;
            let s: ScaleSettings = arg(args, "settings")?;
            save_catalog_settings(conn, &s)?;
            ctx.audit(conn, "product.settings", "", json!({ "weight": s.scale_prefix_weight, "price": s.scale_prefix_price, "unit": s.scale_price_unit }))?;
            Value::Null
        }
        "import_template" => {
            require(conn, ctx, "product.import", args)?;
            json!(import_template_csv())
        }
        "import_preview" => {
            require(conn, ctx, "product.import", args)?;
            let (filename, bytes) = decode_file(args)?;
            json!(import_preview(conn, &filename, &bytes, ctx.store_id)?)
        }
        "import_apply" => {
            require(conn, ctx, "product.import", args)?;
            let (filename, bytes) = decode_file(args)?;
            let out = import_apply(conn, &filename, &bytes, ctx.store_id, Some(ctx.user_id))?;
            ctx.audit(conn, "product.import", filename, out.clone())?;
            out
        }
        "seed_demo" => {
            require(conn, ctx, "admin.settings", args)?;
            seed_demo(conn, ctx.store_id, Some(ctx.user_id))?;
            ctx.audit(conn, "demo.seed", "", Value::Null)?;
            Value::Null
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute("INSERT INTO store (name) VALUES ('Magasin 1'), ('Magasin 2')", []).unwrap();
        conn
    }

    fn tpl(name: &str) -> Template {
        Template {
            id: None,
            name: name.into(),
            name_ar: None,
            category_id: None,
            brand_id: None,
            tva_rate: 19,
            uom: "unit".into(),
            by_weight: false,
            track_lots: false,
            max_price: None,
            image: None,
            active: true,
        }
    }

    fn simple(conn: &Connection, name: &str, price: i64, cost: i64, codes: &[(&str, f64)]) -> i64 {
        let (tid, _) = save_template(conn, &tpl(name), &[demo_variant(price, cost, codes, 0.0)], Some(1), None).unwrap();
        conn.query_row("SELECT id FROM product WHERE template_id = ?1", [tid], |r| r.get(0)).unwrap()
    }

    // A coat in 2 sizes × 2 colours, M/blue missing; 10 units of S/black received.
    fn coat(conn: &Connection) -> (i64, Vec<i64>, [i64; 4]) {
        let add = |name: &str, values: &[&str]| {
            save_attribute(conn, &AttributeInput {
                id: None, name: name.into(), name_ar: None,
                values: values.iter().map(|v| ValueInput { id: None, name: v.to_string(), name_ar: None }).collect(),
            }).unwrap()
        };
        // Colour first: the size is still the rows by default.
        add("Couleur", &["Noir", "Bleu"]);
        add("Taille", &["S", "M"]);
        let v: Vec<i64> = conn.prepare("SELECT id FROM attribute_value ORDER BY id").unwrap()
            .query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        let (noir, bleu, s, m) = (v[0], v[1], v[2], v[3]);
        let variant = |values: Vec<i64>, qty: f64| Variant { value_ids: values, ..demo_variant(12_000, 6_000, &[], qty) };
        let (tid, _) = save_template(conn, &tpl("Manteau – Hiver 2026"),
            &[variant(vec![s, noir], 10.0), variant(vec![s, bleu], 0.0), variant(vec![m, noir], 4.0)], Some(1), None).unwrap();
        let pids: Vec<i64> = conn.prepare("SELECT id FROM product WHERE template_id = ?1 ORDER BY id").unwrap()
            .query_map([tid], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        (tid, pids, [noir, bleu, s, m])
    }

    #[test]
    fn variant_grid_by_size_and_colour() {
        let conn = mem();
        let (tid, pids, [noir, bleu, s, m]) = coat(&conn);
        let g = variant_grid(&conn, tid, None, &HashMap::new()).unwrap();
        assert!(g["available"].as_bool().unwrap());
        assert_eq!(g["row_attribute"]["name"], "Taille");
        let ids = |k: &str| g[k].as_array().unwrap().iter().map(|v| v["id"].as_i64().unwrap()).collect::<Vec<_>>();
        assert_eq!((ids("rows"), ids("cols")), (vec![s, m], vec![noir, bleu]));
        // Row and column totals; the missing cell M/blue is simply absent.
        assert_eq!(g["rows"][0]["qty"], 10.0);
        assert_eq!(g["rows"][1]["qty"], 4.0);
        assert_eq!(g["cols"][0]["qty"], 14.0);
        assert_eq!(g["cols"][1]["qty"], 0.0);
        assert_eq!(g["total"], 14.0);
        assert_eq!(g["cells"].as_array().unwrap().len(), 3);
        assert_eq!(g["cells"][0]["product_id"], pids[0]);
        assert_eq!(g["cells"][0]["stock"]["1"], 10.0);
        assert_eq!(g["cells"][0]["stock"]["2"], 0.0);
        // Axes swapped on demand; a blind count hides the cell and the totals that include it.
        let g = variant_grid(&conn, tid, Some(attribute_of(&conn, noir)), &HashMap::from([(1, HashSet::from([pids[0]]))])).unwrap();
        assert_eq!(g["row_attribute"]["name"], "Couleur");
        assert!(g["cells"][0]["qty"].is_null() && g["rows"][0]["qty"].is_null() && g["total"].is_null());
        assert_eq!(g["rows"][1]["qty"], 0.0);
        // One attribute only: no grid.
        let one = simple(&conn, "Ceinture", 1_000, 500, &[]);
        let one_tid: i64 = conn.query_row("SELECT template_id FROM product WHERE id = ?1", [one], |r| r.get(0)).unwrap();
        assert!(!variant_grid(&conn, one_tid, None, &HashMap::new()).unwrap()["available"].as_bool().unwrap());
    }

    fn attribute_of(conn: &Connection, value: i64) -> i64 {
        conn.query_row("SELECT attribute_id FROM attribute_value WHERE id = ?1", [value], |r| r.get(0)).unwrap()
    }

    #[test]
    fn seasons_filter_archive_and_sell_through() {
        let conn = mem();
        let (tid, pids, _) = coat(&conn);
        let basic = simple(&conn, "Hijab jersey", 900, 400, &[]);
        let aid = save_season(&conn, None, "Aïd 2026", &Some("عيد 2026".into())).unwrap();
        assert!(save_season(&conn, None, " aïd 2026 ", &None).is_err_and(|e| e.to_string().starts_with("season_exists")));
        assert!(save_season(&conn, None, "  ", &None).is_err());

        // The name tells the season: preview, then apply (the season is created once, Arabic name included).
        assert_eq!(seasons_from_names(&conn, false).unwrap(), json!([{ "name": "Hiver 2026", "name_ar": null, "templates": 1 }]));
        seasons_from_names(&conn, true).unwrap();
        let hiver: i64 = conn.query_row("SELECT season_id FROM product_template WHERE id = ?1", [tid], |r| r.get(0)).unwrap();
        assert!(seasons_from_names(&conn, false).unwrap().as_array().unwrap().is_empty());
        assert_eq!(season_in_name("Karakou algérois"), None);
        assert_eq!(season_in_name("Robe – Printemps-Été 2026").as_deref(), Some("Printemps-Été 2026"));

        // Filter of the article list; 0 = without a season.
        let names = |season: Option<i64>| -> Vec<String> {
            search_templates(&conn, "", None, None, false, season).unwrap().as_array().unwrap()
                .iter().map(|r| r["name"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(names(Some(hiver)), vec!["Manteau – Hiver 2026"]);
        assert_eq!(names(Some(0)), vec!["Hijab jersey"]);
        assert!(names(Some(aid)).is_empty());
        assert!(set_template_season(&conn, tid, Some(9_999)).is_err());

        // Sell-through: 14 received, 3 sold, 1 brought back; stock left at cost.
        let loc = crate::stock::store_location(&conn, 1).unwrap();
        for (q, why) in [(-3.0, "sale"), (1.0, "refund"), (-1.0, "breakage")] {
            crate::stock::add_move(&conn, &crate::stock::Move::new(pids[0], loc, q, why)).unwrap();
        }
        let st = sell_through(&conn, &HashSet::new()).unwrap();
        let row = st.iter().find(|r| r["id"] == hiver).unwrap();
        assert_eq!((row["received"].as_f64(), row["sold"].as_f64(), row["sold_pct"].as_f64()), (Some(14.0), Some(2.0), Some(14.3)));
        assert_eq!(row["stock_qty"], 11.0);
        assert_eq!(row["stock_cost"], 11 * 6_000);
        // The empty season shows; the articles without a season come last.
        assert!(st.iter().any(|r| r["id"] == aid && r["templates"] == 0));
        assert!(st.last().unwrap()["id"].is_null());
        let blind = sell_through(&conn, &HashSet::from([pids[1]])).unwrap();
        assert!(blind.iter().find(|r| r["id"] == hiver).unwrap()["stock_cost"].is_null());

        // Archiving the collection archives its articles, restoring brings them back; others stay.
        assert_eq!(set_season_active(&conn, hiver, false).unwrap(), 1);
        let active = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(active(&format!("SELECT SUM(active) FROM product WHERE template_id = {tid}")), 0);
        assert_eq!(active(&format!("SELECT active FROM product WHERE id = {basic}")), 1);
        assert_eq!(set_season_active(&conn, hiver, true).unwrap(), 1);
        assert_eq!(active(&format!("SELECT SUM(active) FROM product WHERE template_id = {tid}")), 3);
    }

    #[test]
    fn season_sales_follow_the_product_report() {
        let conn = mem();
        let (tid, pids, _) = coat(&conn);
        let basic = simple(&conn, "Hijab jersey", 900, 400, &[]);
        let sid = save_season(&conn, None, "Hiver 2026", &None).unwrap();
        set_template_season(&conn, tid, Some(sid)).unwrap();
        let day = crate::db::local_now().date().format("%Y-%m-%d").to_string();
        conn.execute_batch(&format!(
            "INSERT INTO sale (id, date, subtotal, total, kind, store_id) VALUES (1, '{day} 10:00:00', 24900, 24900, 'sale', 1);
             INSERT INTO sale_line (sale_id, product_id, qty, unit_price, total, tva_rate, unit_cost) VALUES
                 (1, {}, 2, 12000, 24000, 19, 6000), (1, {basic}, 1, 900, 900, 19, 400);", pids[0])).unwrap();
        let f = crate::reports::Filter { from: day.clone(), to: day, ..Default::default() };
        let out = season_sales(&conn, &f).unwrap();
        assert_eq!(out[0]["id"], sid);
        assert_eq!((out[0]["qty"].as_f64(), out[0]["net_ttc"].as_i64(), out[0]["cost"].as_i64()), (Some(2.0), Some(24_000), Some(12_000)));
        assert_eq!(out[0]["share"].as_f64(), Some(96.4));
        assert!(out[1]["id"].is_null() && out[1]["net_ttc"] == 900);
    }

    fn label(prefix: &str, scale: &str, value: &str) -> String {
        ean13(&format!("{prefix}{scale}{value}"))
    }

    #[test]
    fn ean13_check_digits() {
        assert!(ean13_valid(&ean13("613000100001")));
        assert!(ean13_valid("4006381333931"));
        assert!(!ean13_valid("4006381333932"));
        assert!(check_barcode("4006381333932").is_err());
        assert!(check_barcode("PAIN").is_ok());
    }

    #[test]
    fn variants_copy_names_and_follow_renames() {
        let conn = mem();
        let attr = save_attribute(&conn, &AttributeInput {
            id: None, name: "Contenance".into(), name_ar: None,
            values: vec![ValueInput { id: None, name: "1 L".into(), name_ar: Some("1 ل".into()) },
                         ValueInput { id: None, name: "5 L".into(), name_ar: None }],
        }).unwrap();
        let values: Vec<i64> = conn.prepare("SELECT id FROM attribute_value ORDER BY id").unwrap()
            .query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        let mut t = tpl("Huile Elio");
        t.name_ar = Some("زيت إليو".into());
        t.tva_rate = 9;
        let mut v1 = demo_variant(25_000, 21_000, &[], 3.0);
        v1.value_ids = vec![values[0]];
        let mut v2 = demo_variant(115_000, 98_000, &[], 0.0);
        v2.value_ids = vec![values[1]];
        let (tid, warnings) = save_template(&conn, &t, &[v1.clone(), v2.clone()], Some(1), None).unwrap();
        assert!(warnings.is_empty());
        let names = |conn: &Connection| -> Vec<(String, Option<String>, i64, f64)> {
            conn.prepare("SELECT name, name_ar, tva_rate, stock_qty FROM product ORDER BY id").unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap().map(|r| r.unwrap()).collect()
        };
        assert_eq!(names(&conn), vec![
            ("Huile Elio 1 L".into(), Some("زيت إليو 1 ل".into()), 9, 3.0),
            ("Huile Elio 5 L".into(), Some("زيت إليو 5 L".into()), 9, 0.0),
        ]);

        // Renaming the template and a value renames the variants.
        t.id = Some(tid);
        t.name = "Huile de table Elio".into();
        t.tva_rate = 19;
        let ids: Vec<i64> = conn.prepare("SELECT id FROM product ORDER BY id").unwrap()
            .query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        v1.id = Some(ids[0]);
        v2.id = Some(ids[1]);
        save_template(&conn, &t, &[v1.clone(), v2.clone()], Some(1), None).unwrap();
        save_attribute(&conn, &AttributeInput {
            id: Some(attr), name: "Contenance".into(), name_ar: None,
            values: vec![ValueInput { id: Some(values[0]), name: "1 litre".into(), name_ar: Some("1 ل".into()) },
                         ValueInput { id: Some(values[1]), name: "5 L".into(), name_ar: None }],
        }).unwrap();
        assert_eq!(names(&conn)[0].0, "Huile de table Elio 1 litre");
        assert_eq!(names(&conn)[1].2, 19);

        // A variant left out is deleted when unused, archived when it has stock moves.
        save_template(&conn, &t, &[v2.clone()], Some(1), None).unwrap();
        let active: bool = conn.query_row("SELECT active FROM product WHERE id = ?1", [ids[0]], |r| r.get(0)).unwrap();
        assert!(!active);
        // Two variants with the same values are refused; several variants need values.
        assert!(save_template(&conn, &t, &[v2.clone(), { let mut v = v2.clone(); v.id = None; v }], Some(1), None).is_err());
        assert!(save_template(&conn, &tpl("X"), &[demo_variant(1, 0, &[], 0.0), demo_variant(2, 0, &[], 0.0)], None, None).is_err());
    }

    #[test]
    fn pack_barcode_scans_its_quantity() {
        let conn = mem();
        let bottle = ean13("613000200001");
        let pack = ean13("613000200002");
        let id = simple(&conn, "Eau Ifri 1,5 L", 4_500, 3_000, &[(&bottle, 1.0), (&pack, 6.0)]);
        assert_eq!(scan(&conn, &bottle).unwrap().unwrap().qty, 1.0);
        let s = scan(&conn, &pack).unwrap().unwrap();
        assert_eq!((s.product_id, s.qty), (id, 6.0));
        // Barcodes are unique across articles and checked.
        assert!(save_template(&conn, &tpl("Autre"), &[demo_variant(100, 0, &[(&pack, 1.0)], 0.0)], None, None)
            .is_err_and(|e| e.to_string().starts_with("barcode_taken")));
        assert!(save_template(&conn, &tpl("Autre"), &[demo_variant(100, 0, &[("6130002000019", 1.0)], 0.0)], None, None)
            .is_err_and(|e| e.to_string().starts_with("bad_ean13")));
        // An archived article does not scan.
        let tid: i64 = conn.query_row("SELECT template_id FROM product WHERE id = ?1", [id], |r| r.get(0)).unwrap();
        set_template_active(&conn, tid, false).unwrap();
        assert!(scan(&conn, &pack).unwrap().is_none());
    }

    #[test]
    fn scale_labels_weight_and_price() {
        let conn = mem();
        let mut t = tpl("Tomates");
        t.uom = "kg".into();
        t.by_weight = true;
        let mut v = demo_variant(12_000, 9_000, &[], 0.0);
        v.scale_code = Some("00001".into());
        save_template(&conn, &t, &[v], None, None).unwrap();

        let w = scan(&conn, &label("21", "00001", "01250")).unwrap().unwrap();
        assert_eq!((w.qty, w.label_total, w.by_weight), (1.25, None, true));
        let p = scan(&conn, &label("23", "00001", "18000")).unwrap().unwrap();
        assert_eq!((p.qty, p.label_total), (1.5, Some(18_000)));
        // Wrong check digit, unknown scale code, other prefix: nothing.
        let bad = format!("{}{}", &label("21", "00001", "01250")[..12], (label("21", "00001", "01250").as_bytes()[12] - b'0' + 1) % 10);
        assert!(scan(&conn, &bad).unwrap().is_none());
        assert!(scan(&conn, &label("21", "00009", "01250")).unwrap().is_none());
        assert!(scan(&conn, &label("22", "00001", "01250")).unwrap().is_none());

        // Prices in dinars on the label.
        save_catalog_settings(&conn, &ScaleSettings {
            scale_prefix_weight: "21".into(), scale_prefix_price: "23".into(), scale_price_unit: "dinars".into(),
        }).unwrap();
        let p = scan(&conn, &label("23", "00001", "00240")).unwrap().unwrap();
        assert_eq!((p.qty, p.label_total), (2.0, Some(24_000)));
        assert!(save_catalog_settings(&conn, &ScaleSettings {
            scale_prefix_weight: "61".into(), scale_prefix_price: "23".into(), scale_price_unit: "centimes".into(),
        }).is_err());
    }

    #[test]
    fn promotion_rules_days_hours_categories() {
        let conn = mem();
        let id = simple(&conn, "Jus 1 L", 20_000, 15_000, &[]);
        assert_eq!(promo_discount("percent", 1_250, 0, 0, 0, 2.0, 20_000, 40_000, true), 5_000);
        assert_eq!(promo_discount("amount", 50_000, 0, 0, 0, 2.0, 20_000, 40_000, true), 40_000); // never below 0
        assert_eq!(promo_discount("buy_get", 0, 2, 1, 0, 7.0, 20_000, 140_000, true), 40_000); // 2 groups of 3
        assert_eq!(promo_discount("buy_get", 0, 2, 1, 0, 2.5, 20_000, 50_000, false), 0); // weighed: no free item
        assert_eq!(promo_discount("bundle", 50_000, 0, 0, 3, 6.0, 20_000, 120_000, true), 20_000);
        let cat = save_category(&conn, &CategoryInput { id: None, name: "Boissons".into(), name_ar: None, parent_id: None, active: true }).unwrap();
        let sub = save_category(&conn, &CategoryInput { id: None, name: "Jus".into(), name_ar: None, parent_id: Some(cat), active: true }).unwrap();
        let twin = |name: &str, parent: Option<i64>| save_category(&conn, &CategoryInput { id: None, name: name.into(), name_ar: None, parent_id: parent, active: true });
        assert_eq!(twin(" boissons", None).unwrap_err().to_string(), "name_taken");
        assert!(twin("Jus", None).is_ok(), "same name under another parent");
        save_brand(&conn, None, "Cevital").unwrap();
        assert_eq!(save_brand(&conn, None, "CEVITAL").unwrap_err().to_string(), "name_taken");
        conn.execute("UPDATE product_template SET category_id = ?1 WHERE id = (SELECT template_id FROM product WHERE id = ?2)", [sub, id]).unwrap();
        let mut p = Promotion {
            id: None, name: "Happy hour boissons".into(), kind: "percent".into(), value: 2_000, buy_qty: 0, free_qty: 0, bundle_qty: 0,
            date_from: None, date_to: None, days: Some("5".into()), time_from: Some("14:00".into()), time_to: Some("16:00".into()),
            active: true, store_ids: vec![], targets: vec![PromoTarget { kind: "category".into(), target_id: cat, name: None }],
        };
        let pid = save_promotion(&conn, &p).unwrap();
        let at = |d: &str| chrono::NaiveDateTime::parse_from_str(d, "%Y-%m-%d %H:%M").unwrap();
        let hit = |d: &str| best_promotion(&conn, Some(1), id, 1.0, 20_000, 20_000, &at(d)).unwrap().map(|h| h.discount);
        assert_eq!(hit("2026-12-11 15:00"), Some(4_000)); // Friday 15:00, parent category
        assert_eq!(hit("2026-12-11 16:00"), None);
        assert_eq!(hit("2026-12-10 15:00"), None); // Thursday
        p.id = Some(pid);
        p.days = None;
        p.time_from = None;
        p.time_to = None;
        p.date_to = Some("2026-12-31".into());
        save_promotion(&conn, &p).unwrap();
        assert_eq!(hit("2026-12-10 09:00"), Some(4_000));
        assert_eq!(hit("2027-01-01 09:00"), None);
        // Wrong input is refused.
        let bad = |f: &dyn Fn(&mut Promotion)| {
            let mut x = p.clone();
            x.id = None;
            f(&mut x);
            save_promotion(&conn, &x).is_err()
        };
        assert!(bad(&|x| x.value = 0));
        assert!(bad(&|x| x.targets.clear()));
        assert!(bad(&|x| x.days = Some("8".into())));
        assert!(bad(&|x| x.time_from = Some("25:00".into())));
        assert!(bad(&|x| { x.kind = "buy_get".into(); x.buy_qty = 0; }));
        assert_eq!(list_promotions(&conn).unwrap().as_array().unwrap().len(), 1);
    }

    // Three flavours of one yogurt at the same price, a fourth article of the brand dearer, one of another brand.
    #[test]
    fn buy_get_mixes_the_articles_of_a_whole_article_category_or_brand() {
        let conn = mem();
        let (fraise, peche) = colours(&conn);
        let flavour = |v: i64| Variant { value_ids: vec![v], ..demo_variant(4_000, 3_000, &[], 0.0) };
        let mut t = tpl("Yaourt Soummam");
        t.brand_id = Some(save_brand(&conn, None, "Soummam").unwrap());
        let (yaourt, _) = save_template(&conn, &t, &[flavour(fraise), flavour(peche)], None, None).unwrap();
        let ids: Vec<i64> = conn.prepare("SELECT id FROM product WHERE template_id = ?1 ORDER BY id").unwrap()
            .query_map([yaourt], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        let (y1, y2) = (ids[0], ids[1]);
        let cream = simple(&conn, "Crème dessert", 6_000, 4_000, &[]);
        conn.execute("UPDATE product_template SET brand_id = ?1 WHERE id = (SELECT template_id FROM product WHERE id = ?2)", params![t.brand_id, cream]).unwrap();
        let other = simple(&conn, "Yaourt Danone", 4_000, 3_000, &[]);
        let at = chrono::NaiveDateTime::parse_from_str("2026-12-10 10:00", "%Y-%m-%d %H:%M").unwrap();
        let line = |id: i64, qty: f64, price: i64| Some(PromoLine { product_id: id, qty, unit_price: price, gross: (price as f64 * qty) as i64 });
        let off = |lines: &[Option<PromoLine>]| -> Vec<i64> {
            ticket_promotions(&conn, Some(1), lines, &at).unwrap().iter().map(|h| h.as_ref().map_or(0, |h| h.discount)).collect()
        };
        let promo = |target: (&str, i64)| Promotion {
            id: None, name: "3 pour 2".into(), kind: "buy_get".into(), value: 0, buy_qty: 2, free_qty: 1, bundle_qty: 0, date_from: None,
            date_to: None, days: None, time_from: None, time_to: None, active: true, store_ids: vec![],
            targets: vec![PromoTarget { kind: target.0.into(), target_id: target.1, name: None }],
        };
        // One article: line by line, as before.
        let one = save_promotion(&conn, &promo(("product", y1))).unwrap();
        assert_eq!(off(&[line(y1, 2.0, 4_000), line(y2, 1.0, 4_000)]), vec![0, 0]);
        assert_eq!(off(&[line(y1, 3.0, 4_000)]), vec![4_000]);
        conn.execute("UPDATE promotion SET active = 0 WHERE id = ?1", [one]).unwrap();

        // The whole article: two flavours make the 3 units.
        let whole = save_promotion(&conn, &promo(("template", yaourt))).unwrap();
        assert_eq!(off(&[line(y1, 2.0, 4_000), line(y2, 1.0, 4_000), line(other, 1.0, 4_000)]), vec![0, 4_000, 0]);
        assert_eq!(off(&[line(y1, 1.0, 4_000), line(y2, 1.0, 4_000)]), vec![0, 0], "2 units: nothing free");
        // A typed price (None) stays out of the promotion.
        assert_eq!(off(&[line(y1, 2.0, 4_000), None]), vec![0, 0]);
        conn.execute("UPDATE promotion SET active = 0 WHERE id = ?1", [whole]).unwrap();

        // The brand: the cheapest unit of each group of 3 is free, the dearest units are paid.
        save_promotion(&conn, &promo(("brand", t.brand_id.unwrap()))).unwrap();
        assert_eq!(off(&[line(cream, 2.0, 6_000), line(y1, 1.0, 4_000), line(y2, 3.0, 4_000)]), vec![0, 4_000, 4_000]);
        // 3 for 100 DA on the brand: 60 + 40 + 40 = 140 DA, 40 DA off shared by price.
        let bundle = Promotion { kind: "bundle".into(), value: 10_000, bundle_qty: 3, ..promo(("brand", t.brand_id.unwrap())) };
        conn.execute("UPDATE promotion SET active = 0", []).unwrap();
        save_promotion(&conn, &bundle).unwrap();
        let split = off(&[line(cream, 1.0, 6_000), line(y1, 2.0, 4_000)]);
        assert_eq!((split.iter().sum::<i64>(), split[0]), (4_000, 1_714));

        // The till applies it on the whole ticket.
        let one_of = |product_id: i64| crate::till::LineIn { product_id, qty: 1.0, label_total: None, label: None, price: None, discount: 0 };
        let ticket = crate::till::ticket(&conn, 1, None, &[one_of(cream), one_of(y1), one_of(y2)], 0).unwrap();
        assert_eq!((ticket.promotions, ticket.subtotal), (4_000, 10_000));
        assert_eq!(err(save_promotion(&conn, &Promotion { store_ids: vec![99], ..bundle.clone() })), "unknown_store");
    }

    #[test]
    fn price_list_resolution() {
        let conn = mem();
        let id = simple(&conn, "Sucre 1 kg", 10_000, 8_000, &[]);
        conn.execute("INSERT INTO customer (name) VALUES ('Épicerie du coin')", []).unwrap();
        let list = |name: &str, kind: &str, store: Option<i64>, customer: Option<i64>, from: Option<&str>, to: Option<&str>, price: i64, min_qty: f64| {
            save_price_list(&conn, &PriceList {
                id: None, name: name.into(), kind: kind.into(), store_id: store, customer_id: customer,
                date_from: from.map(String::from), date_to: to.map(String::from), active: true,
            }, &[PriceItemInput { product_id: id, price, min_qty }]).unwrap()
        };
        assert_eq!(price_for(&conn, id, Some(1), None, 1.0).unwrap(), 10_000);

        list("Magasin 1", "store", Some(1), None, None, None, 11_000, 0.0);
        assert_eq!(price_for(&conn, id, Some(1), None, 1.0).unwrap(), 11_000);
        assert_eq!(price_for(&conn, id, Some(2), None, 1.0).unwrap(), 10_000);

        list("Gros", "wholesale", None, None, None, None, 9_000, 10.0);
        assert_eq!(price_for(&conn, id, Some(1), None, 5.0).unwrap(), 11_000);
        assert_eq!(price_for(&conn, id, Some(1), None, 10.0).unwrap(), 9_000);

        let today = chrono::Local::now().date_naive();
        let day = |d: i64| (today + chrono::Duration::days(d)).format("%Y-%m-%d").to_string();
        list("Promo passée", "promo", None, None, Some(&day(-10)), Some(&day(-1)), 5_000, 0.0);
        assert_eq!(price_for(&conn, id, Some(2), None, 1.0).unwrap(), 10_000);
        list("Promo", "promo", None, None, Some(&day(-1)), Some(&day(1)), 9_500, 0.0);
        assert_eq!(price_for(&conn, id, Some(2), None, 1.0).unwrap(), 9_500);

        list("Client", "customer", None, Some(1), None, None, 8_500, 0.0);
        assert_eq!(price_for(&conn, id, Some(2), Some(1), 1.0).unwrap(), 8_500);
        assert_eq!(price_for(&conn, id, Some(2), None, 1.0).unwrap(), 9_500);
    }

    #[test]
    fn max_price_blocks_and_cost_warns() {
        let conn = mem();
        let mut t = tpl("Lait en sachet 1 L");
        t.max_price = Some(2_500);
        assert!(save_template(&conn, &t, &[demo_variant(3_000, 2_300, &[], 0.0)], None, None)
            .is_err_and(|e| e.to_string().starts_with("above_max_price")));
        let (tid, warnings) = save_template(&conn, &t, &[demo_variant(2_000, 2_300, &[], 0.0)], None, None).unwrap();
        assert_eq!(warnings, vec!["below_cost:Lait en sachet 1 L".to_string()]);
        // 25 DA with VAT is 21 DA without: under a 23 DA cost at 19 %, not at 0 %.
        assert!(below_cost(2_500, 2_300, 19) && !below_cost(2_500, 2_300, 0));
        let id: i64 = conn.query_row("SELECT id FROM product WHERE template_id = ?1", [tid], |r| r.get(0)).unwrap();
        let promo = PriceList { id: None, name: "Promo".into(), kind: "promo".into(), store_id: None, customer_id: None,
                                date_from: None, date_to: None, active: true };
        assert!(save_price_list(&conn, &promo, &[PriceItemInput { product_id: id, price: 2_600, min_qty: 0.0 }])
            .is_err_and(|e| e.to_string().starts_with("above_max_price")));
        let (_, warnings) = save_price_list(&conn, &promo, &[PriceItemInput { product_id: id, price: 2_200, min_qty: 0.0 }]).unwrap();
        assert_eq!(warnings.len(), 1);
        // The legal max price also caps a price list that was saved before the cap was lowered.
        conn.execute("UPDATE product_template SET max_price = 1900 WHERE id = ?1", [tid]).unwrap();
        assert_eq!(price_for(&conn, id, None, None, 1.0).unwrap(), 1_900);
    }

    #[test]
    fn changing_a_legal_max_price_needs_the_price_right() {
        let conn = mem();
        let (small, big) = colours(&conn);
        let mut t = tpl("Huile");
        let v = |value: i64, max: Option<i64>| Variant { value_ids: vec![value], max_price: max, ..demo_variant(2_000, 1_000, &[], 0.0) };
        assert!(!prices_changed(&conn, &t, &[v(small, Some(3_000))]).unwrap(), "a new article gets its prices with product.edit");
        let (tid, _) = save_template(&conn, &t, &[v(small, None), v(big, Some(3_000))], None, None).unwrap();
        let mut saved: Vec<Variant> = serde_json::from_value(get_template(&conn, tid).unwrap()["variants"].clone()).unwrap();
        t.id = Some(tid);
        assert!(!prices_changed(&conn, &t, &saved).unwrap(), "nothing changed");
        assert!(prices_changed(&conn, &Template { max_price: Some(2_500), ..t.clone() }, &saved).unwrap(), "the article's max");
        saved[1].max_price = Some(2_800);
        assert!(prices_changed(&conn, &t, &saved).unwrap(), "a variant's max");
        saved[1].max_price = None;
        assert!(prices_changed(&conn, &t, &saved).unwrap(), "a variant's max removed");
        saved[1].max_price = Some(3_000);
        saved[0].max_price = Some(0);
        assert!(!prices_changed(&conn, &t, &saved).unwrap(), "0 and empty both mean no max");
    }

    #[test]
    fn max_price_per_variant_falls_back_to_the_article() {
        let conn = mem();
        let (small, big) = colours(&conn);
        let mut t = tpl("Lait");
        t.max_price = Some(2_500);
        let v = |value: i64, price: i64, max: Option<i64>| Variant { value_ids: vec![value], max_price: max, ..demo_variant(price, 1_000, &[], 0.0) };
        assert!(save_template(&conn, &t, &[v(small, 3_000, None), v(big, 4_000, Some(4_500))], None, None)
            .is_err_and(|e| e.to_string() == "above_max_price:Lait Rouge"), "the article's max for a variant without its own");
        assert!(save_template(&conn, &t, &[v(small, 2_000, None), v(big, 4_600, Some(4_500))], None, None)
            .is_err_and(|e| e.to_string() == "above_max_price:Lait Bleu"));
        let (tid, _) = save_template(&conn, &t, &[v(small, 2_000, None), v(big, 4_000, Some(4_500))], None, None).unwrap();
        let ids: Vec<i64> = conn.prepare("SELECT id FROM product WHERE template_id = ?1 ORDER BY id").unwrap()
            .query_map([tid], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!((max_price(&conn, ids[0]).unwrap(), max_price(&conn, ids[1]).unwrap()), (Some(2_500), Some(4_500)));
        let read = get_template(&conn, tid).unwrap();
        assert_eq!((read["variants"][0]["max_price"].clone(), read["variants"][1]["max_price"].as_i64()), (Value::Null, Some(4_500)));
        // A store list above the cap is cut down at the till, per variant.
        let list = PriceList { id: None, name: "Centre".into(), kind: "store".into(), store_id: Some(1), customer_id: None,
                               date_from: None, date_to: None, active: true };
        conn.execute("UPDATE product SET max_price = 4200 WHERE id = ?1", [ids[1]]).unwrap();
        assert!(save_price_list(&conn, &list, &[PriceItemInput { product_id: ids[1], price: 4_300, min_qty: 0.0 }])
            .is_err_and(|e| e.to_string().starts_with("above_max_price")));
        conn.execute("UPDATE product SET sale_price = 5000 WHERE id = ?1", [ids[1]]).unwrap();
        assert_eq!(price_for(&conn, ids[1], Some(1), None, 1.0).unwrap(), 4_200);
        // Import: different max prices on the rows of one article go on each variant.
        let csv = "name;attributes;sale_price;max_price\nCafé;Couleur=Rouge;200;250\nCafé;Couleur=Bleu;300;350\n";
        import_apply(&conn, "a.csv", csv.as_bytes(), None, None).unwrap();
        let maxes: Vec<(Option<i64>, Option<i64>)> = conn
            .prepare("SELECT p.max_price, t.max_price FROM product p JOIN product_template t ON t.id = p.template_id WHERE t.name = 'Café' ORDER BY p.id").unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(maxes, vec![(Some(25_000), None), (Some(35_000), None)]);
    }

    #[test]
    fn import_validates_rows_then_imports_all() {
        let conn = mem();
        simple(&conn, "Déjà là", 100, 0, &[(&ean13("613000300001"), 1.0)]);
        let csv = format!(
            "name;name_ar;category;brand;tva;uom;attributes;barcode;packs;sale_price;cost_price;scale_code;opening_qty;max_price\n\
             Huile Elio;زيت;Épicerie / Huiles;Cevital;9;l;Contenance=1 L;{};;250;210;;10;\n\
             Huile Elio;زيت;Épicerie / Huiles;Cevital;9;l;Contenance=5 L;{};;1150,50;980;;;\n\
             Eau;;Boissons;Ifri;19;unit;;{};{}=6;45;30;;24;\n\
             ;;;;19;unit;;;;10;;;;\n\
             Lait;;;;7;unit;;6130003000019;;30;25;;;25\n\
             Copie;;;;19;unit;;{};;10;20;;;\n\
             Déjà là;;;;19;unit;;;;10;;;;\n",
            ean13("613000300002"), ean13("613000300003"), ean13("613000300004"), ean13("613000300005"), ean13("613000300004"),
        );
        let rows = import_preview(&conn, "articles.csv", csv.as_bytes(), Some(1)).unwrap();
        let errors: Vec<Vec<String>> = rows.iter().map(|r| r.errors.clone()).collect();
        assert!(errors[0].is_empty() && errors[1].is_empty() && errors[2].is_empty());
        assert_eq!(rows[1].sale_price, 115_050);
        assert_eq!(errors[3], vec!["name_required"]);
        assert_eq!(errors[4], vec!["bad_tva", "above_max_price", "bad_ean13"]);
        assert_eq!(errors[5], vec![format!("barcode_duplicate:{}", ean13("613000300004"))]);
        assert_eq!(rows[5].warnings, vec!["below_cost"]);
        assert_eq!(errors[6], vec!["already_exists"]);
        assert!(import_apply(&conn, "articles.csv", csv.as_bytes(), Some(1), None)
            .is_err_and(|e| e.to_string() == "import_has_errors"));

        let good: String = csv.lines().take(4).map(|l| format!("{l}\n")).collect();
        let out = import_apply(&conn, "articles.csv", good.as_bytes(), Some(1), None).unwrap();
        assert_eq!(out, json!({ "templates": 2, "variants": 3 }));
        let water = scan(&conn, &ean13("613000300005")).unwrap().unwrap();
        assert_eq!((water.name.as_str(), water.qty), ("Eau", 6.0));
        let stock: f64 = conn.query_row("SELECT stock_qty FROM product WHERE id = ?1", [water.product_id], |r| r.get(0)).unwrap();
        assert_eq!(stock, 24.0);
        let oil = scan(&conn, &ean13("613000300003")).unwrap().unwrap();
        assert_eq!(oil.name, "Huile Elio 5 L");
        let path: i64 = conn.query_row("SELECT COUNT(*) FROM category", [], |r| r.get(0)).unwrap();
        assert_eq!(path, 3);
        // Opening stock needs a store.
        let rows = import_preview(&conn, "a.csv", "name;sale_price;opening_qty\nNouveau;10;5\n".as_bytes(), None).unwrap();
        assert_eq!(rows[0].errors, vec!["no_store"]);
        assert!(import_preview(&conn, "a.csv", b"nom;prix\nx;1\n", None).is_err());
    }

    #[test]
    fn demo_catalogue_is_complete_and_runs_once() {
        let conn = mem();
        seed_demo(&conn, Some(1), None).unwrap();
        assert!(seed_demo(&conn, Some(1), None).is_err());
        let ean_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM product_barcode WHERE length(code) = 13", [], |r| r.get(0))
            .unwrap();
        let codes: Vec<String> = conn.prepare("SELECT code FROM product_barcode").unwrap()
            .query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert!(ean_count > 10 && codes.iter().filter(|c| c.len() == 13).all(|c| ean13_valid(c) && c.starts_with("613")));
        let pack = scan(&conn, &ean13("613000100022")).unwrap().unwrap();
        assert_eq!(pack.qty, 24.0);
        let soda = scan(&conn, &ean13("613000100010")).unwrap().unwrap();
        assert_eq!(soda.name, "Hamoud Boualem 2 L Selecto");
        assert_eq!(price_for(&conn, soda.product_id, Some(1), None, 1.0).unwrap(), 15_000);
        let olives = scan(&conn, &label("21", "00002", "00500")).unwrap().unwrap();
        assert_eq!(olives.qty, 0.5);
        let exempt: i64 = conn.query_row("SELECT COUNT(*) FROM product WHERE tva_rate = 0", [], |r| r.get(0)).unwrap();
        assert!(exempt >= 3);
    }

    fn err<T: std::fmt::Debug>(r: Result<T>) -> String {
        match r {
            Err(Error::User(c)) => c,
            other => panic!("expected an error, got {other:?}"),
        }
    }

    #[test]
    fn names_are_compared_without_case_accents_or_spaces() {
        assert_eq!(norm_name("  Café   Bouquet  250G "), "cafe bouquet 250g");
        assert_eq!(norm_name("ŒUF"), "oeuf");
        assert_eq!(norm_name("حَلِيب"), norm_name("حليب"));
        assert_eq!(norm_name("أرز"), norm_name("ارز"));
    }

    #[test]
    fn a_barcode_exists_once_in_the_whole_catalogue() {
        let conn = mem();
        let code = ean13("613000200001");
        simple(&conn, "Lait Candia 1 L", 9_000, 7_000, &[(&code, 1.0)]);
        let again = save_template(&conn, &tpl("Jus Rouiba 1 L"), &[demo_variant(15_000, 11_000, &[(&code, 1.0)], 0.0)], Some(1), None);
        assert_eq!(err(again), format!("barcode_taken:{code}"));
        // Two variants of one article cannot share a code either, packs included.
        let mut v1 = demo_variant(15_000, 11_000, &[(&ean13("613000200002"), 1.0)], 0.0);
        let mut v2 = demo_variant(16_000, 11_000, &[(&ean13("613000200002"), 6.0)], 0.0);
        let (red, blue) = colours(&conn);
        v1.value_ids = vec![red];
        v2.value_ids = vec![blue];
        assert!(err(save_template(&conn, &tpl("Jus"), &[v1, v2], Some(1), None)).starts_with("barcode_taken:"));
        // The live check names the article that owns the code, but not the article being edited.
        let check = check_article(&conn, None, "", &[code.clone(), "NEW".into()]).unwrap();
        assert_eq!(check["codes"][0]["name"], "Lait Candia 1 L");
        assert_eq!(check["codes"].as_array().unwrap().len(), 1);
        let owner: i64 = conn.query_row("SELECT id FROM product_template", [], |r| r.get(0)).unwrap();
        assert!(check_article(&conn, Some(owner), "", &[code]).unwrap()["codes"].as_array().unwrap().is_empty());
    }

    fn colours(conn: &Connection) -> (i64, i64) {
        save_attribute(conn, &AttributeInput {
            id: None, name: "Couleur".into(), name_ar: None,
            values: vec![ValueInput { id: None, name: "Rouge".into(), name_ar: None },
                         ValueInput { id: None, name: "Bleu".into(), name_ar: None }],
        }).unwrap();
        let ids: Vec<i64> = conn.prepare("SELECT id FROM attribute_value ORDER BY id").unwrap()
            .query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        (ids[0], ids[1])
    }

    #[test]
    fn the_same_name_is_refused_unless_the_variants_differ() {
        let conn = mem();
        simple(&conn, "Lait Candia 1 L", 9_000, 7_000, &[]);
        let dup = save_template(&conn, &tpl("  lait  CANDIA 1 l"), &[demo_variant(9_500, 7_000, &[], 0.0)], Some(1), None);
        assert_eq!(err(dup), "article_exists:Lait Candia 1 L");
        let check = check_article(&conn, None, "Lait candia 1 L", &[]).unwrap();
        assert_eq!(check["names"][0]["name"], "Lait Candia 1 L");
        // Renaming the article itself is fine.
        let (tid, _) = (conn.query_row("SELECT id FROM product_template", [], |r| r.get::<_, i64>(0)).unwrap(), ());
        let mut t = tpl("LAIT Candia 1 L");
        t.id = Some(tid);
        let vid: i64 = conn.query_row("SELECT id FROM product", [], |r| r.get(0)).unwrap();
        let mut v = demo_variant(9_000, 7_000, &[], 0.0);
        v.id = Some(vid);
        save_template(&conn, &t, &[v], Some(1), None).unwrap();

        // T-shirt red exists: a second "T-shirt" is accepted in blue, refused in red.
        let (red, blue) = colours(&conn);
        let mut r = demo_variant(80_000, 50_000, &[], 0.0);
        r.value_ids = vec![red];
        save_template(&conn, &tpl("T-shirt"), &[r.clone()], Some(1), None).unwrap();
        assert_eq!(err(save_template(&conn, &tpl("t-shirt"), &[r], Some(1), None)), "article_exists:T-shirt");
        let mut b = demo_variant(80_000, 50_000, &[], 0.0);
        b.value_ids = vec![blue];
        assert!(save_template(&conn, &tpl("T-SHIRT"), &[b], Some(1), None).is_ok());
    }

    #[test]
    fn variants_rules_prices_and_whole_quantities() {
        let conn = mem();
        let (red, _) = colours(&conn);
        let mut a = demo_variant(10_000, 8_000, &[], 0.0);
        a.value_ids = vec![red];
        assert_eq!(err(save_template(&conn, &tpl("Savon"), &[a.clone(), a.clone()], Some(1), None)), "variant_duplicate");
        assert_eq!(err(save_template(&conn, &tpl("Savon"), &[demo_variant(0, 0, &[], 0.0)], Some(1), None)), "price_required");
        assert_eq!(err(save_template(&conn, &tpl("Savon"), &[demo_variant(-5, 0, &[], 0.0)], Some(1), None)), "bad_price");
        assert_eq!(err(save_template(&conn, &tpl("Savon"), &[demo_variant(10_000, 8_000, &[], 2.5)], Some(1), None)), "whole_qty");
        assert_eq!(err(save_template(&conn, &tpl("Savon"), &[demo_variant(10_000, 8_000, &[("PACK", 1.5)], 0.0)], Some(1), None)), "whole_qty");
        // A weighed article takes decimals.
        let mut kg = tpl("Fromage rouge");
        kg.uom = "kg".into();
        kg.by_weight = true;
        assert!(save_template(&conn, &kg, &[demo_variant(160_000, 120_000, &[], 2.5)], Some(1), None).is_ok());
        // Cost above price is saved with a warning.
        let (_, warnings) = save_template(&conn, &tpl("Savon"), &[demo_variant(10_000, 12_000, &[], 3.0)], Some(1), None).unwrap();
        assert_eq!(warnings, vec!["below_cost:Savon".to_string()]);
    }

    // Through the article form: the "Service (pas de stock)" choice, its rules, its typed cost, Arabic brand names.
    #[test]
    fn service_articles_and_arabic_brands_through_the_api() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        crate::auth::ensure_roles(&conn).unwrap();
        let out = crate::auth::setup(&conn, &crate::auth::SetupInput {
            company_name: "Test".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        let token = out["token"].as_str().unwrap().to_string();
        let call = |cmd: &str, args: Value| crate::api::dispatch(&conn, Some(&token), cmd, &args);
        let code = |r: Result<Value>| match r {
            Err(Error::User(c)) => c,
            other => panic!("expected a user error, got {other:?}"),
        };
        let save = |template: Value, variants: Value| call("save_template", json!({ "template": template, "variants": variants }));
        let service = |extra: Value| {
            let mut t = json!({ "name": "Transfert de données", "tva_rate": 19, "uom": "unit", "service": true });
            t.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            t
        };
        assert_eq!(code(save(service(json!({})), json!([{ "sale_price": 50_000, "initial_qty": 3 }]))), "service_no_opening");
        assert_eq!(code(save(service(json!({ "track_serials": true })), json!([{ "sale_price": 50_000 }]))), "service_no_tracking");
        assert_eq!(code(save(service(json!({ "track_lots": true })), json!([{ "sale_price": 50_000 }]))), "service_no_tracking");
        let tid = save(service(json!({})), json!([{ "sale_price": 50_000, "cost_price": 0 }])).unwrap()["id"].as_i64().unwrap();
        let got = call("get_template", json!({ "id": tid })).unwrap();
        assert_eq!(got["template"]["service"], true);
        // The cost of a service is the one typed, also after creation.
        let mut variants = got["variants"].clone();
        variants[0]["cost_price"] = json!(10_000);
        save(got["template"].clone(), variants).unwrap();
        let cost: i64 = conn.query_row("SELECT cost_price FROM product WHERE template_id = ?1", [tid], |r| r.get(0)).unwrap();
        assert_eq!(cost, 10_000);
        let row = call("catalog_search", json!({ "query": "Transfert" })).unwrap();
        assert_eq!(row[0]["service"], true);
        let queued: i64 = conn.query_row("SELECT COUNT(*) FROM label_queue", [], |r| r.get(0)).unwrap();
        assert_eq!(queued, 0, "no shelf label for a service");

        // A product with stock cannot become a service.
        let coque = save(json!({ "name": "Coque", "tva_rate": 19, "uom": "unit" }), json!([{ "sale_price": 100, "initial_qty": 2 }]))
            .unwrap()["id"].as_i64().unwrap();
        let got = call("get_template", json!({ "id": coque })).unwrap();
        let mut t = got["template"].clone();
        t["service"] = json!(true);
        assert_eq!(code(save(t, got["variants"].clone())), "service_has_stock");
        // A full inventory counts the products only.
        let inv = call("inventory_create", json!({ "inventory": { "scope": "full" } })).unwrap().as_i64().unwrap();
        let lines = call("inventory_get", json!({ "id": inv })).unwrap()["lines"].as_array().unwrap().len();
        assert_eq!(lines, 1);
        let product: i64 = conn.query_row("SELECT id FROM product WHERE template_id = ?1", [tid], |r| r.get(0)).unwrap();
        assert_eq!(code(call("inventory_count", json!({ "id": inv, "product_id": product, "qty": 1 }))), "service_no_stock:Transfert de données");

        // Brands: the Arabic name is kept, listed and searched.
        let brand = call("save_brand", json!({ "name": "Samsung", "name_ar": " سامسونج " })).unwrap().as_i64().unwrap();
        assert_eq!(call("list_brands", json!({})).unwrap()[0]["name_ar"], "سامسونج");
        call("save_brand", json!({ "id": brand, "name": "Samsung Electronics" })).unwrap();
        assert_eq!(call("list_brands", json!({})).unwrap()[0]["name_ar"], "سامسونج", "a save without name_ar keeps it");
        let mut t = call("get_template", json!({ "id": coque })).unwrap();
        t["template"]["brand_id"] = json!(brand);
        save(t["template"].clone(), t["variants"].clone()).unwrap();
        assert_eq!(call("catalog_search", json!({ "query": "سامسونج" })).unwrap()[0]["brand_ar"], "سامسونج");
    }
}
