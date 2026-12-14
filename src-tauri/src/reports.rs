// Reports: dashboard, sales journal, Z and daily reports, income statement, products, zakat.
// Amounts in centimes. "net" sales are TTC after discounts and refunds, without stamp duty.
use crate::api::arg;
use crate::auth::{require, Ctx};
use crate::db::{now, user_err, Error, Result};
use chrono::{Duration, NaiveDate};
use rusqlite::{params, params_from_iter, types::Value as Sql, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

pub const MIGRATION: &str = r#"
CREATE INDEX IF NOT EXISTS sale_store_date_idx ON sale(store_id, date);
CREATE INDEX IF NOT EXISTS sale_line_product_idx ON sale_line(product_id);
CREATE INDEX IF NOT EXISTS cash_movement_date_idx ON cash_movement(date);
CREATE INDEX IF NOT EXISTS z_report_date_idx ON z_report(date);

-- One saved zakat computation; the inputs are kept so the sheet can be printed again.
CREATE TABLE zakat (
    id             INTEGER PRIMARY KEY,
    date           TEXT NOT NULL,
    created        TEXT NOT NULL,
    user_id        INTEGER REFERENCES app_user(id),
    gold_price     INTEGER NOT NULL,
    nissab         INTEGER NOT NULL,
    stock_value    INTEGER NOT NULL DEFAULT 0,
    cash           INTEGER NOT NULL DEFAULT 0,
    bank           INTEGER NOT NULL DEFAULT 0,
    receivables    INTEGER NOT NULL DEFAULT 0,
    other_assets   INTEGER NOT NULL DEFAULT 0,
    supplier_debts INTEGER NOT NULL DEFAULT 0,
    other_debts    INTEGER NOT NULL DEFAULT 0,
    assets         INTEGER NOT NULL,
    debts          INTEGER NOT NULL,
    net            INTEGER NOT NULL,
    due            INTEGER NOT NULL,
    note           TEXT
);
"#;

// ---------- filter ----------

#[derive(Deserialize, Clone, Default)]
pub struct Filter {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub store_id: Option<i64>,
    #[serde(default)]
    pub register_id: Option<i64>,
    #[serde(default)]
    pub user_id: Option<i64>,
}

fn day(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").map_err(|_| Error::User("bad_date".into()))
}

fn ymd(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn opt(v: Option<i64>) -> Sql {
    v.map_or(Sql::Null, Sql::Integer)
}

impl Filter {
    fn range(&self) -> Result<(NaiveDate, NaiveDate)> {
        let (a, b) = (day(&self.from)?, day(&self.to)?);
        if b < a || (b - a).num_days() > 3700 {
            return user_err("bad_period");
        }
        Ok((a, b))
    }

    // ?1 first day, ?2 day after the last one, ?3 store, ?4 register, ?5 cashier.
    fn params(&self) -> Result<Vec<Sql>> {
        let (a, b) = self.range()?;
        Ok(vec![Sql::Text(ymd(a)), Sql::Text(ymd(b + Duration::days(1))), opt(self.store_id), opt(self.register_id), opt(self.user_id)])
    }

    fn with_dates(&self, a: NaiveDate, b: NaiveDate) -> Filter {
        Filter { from: ymd(a), to: ymd(b), ..self.clone() }
    }

    fn shifted(&self, days: i64) -> Result<Filter> {
        let (a, b) = self.range()?;
        Ok(self.with_dates(a + Duration::days(days), b + Duration::days(days)))
    }
}

const SALE_WHERE: &str = "s.date >= ?1 AND s.date < ?2 AND (?3 IS NULL OR s.store_id = ?3)
    AND (?4 IS NULL OR s.register_id = ?4) AND (?5 IS NULL OR s.user_id = ?5)";
const CASH_WHERE: &str = "m.date >= ?1 AND m.date < ?2 AND (?3 IS NULL OR cs.store_id = ?3)
    AND (?4 IS NULL OR cs.register_id = ?4) AND (?5 IS NULL OR m.user_id = ?5)";

#[derive(Clone, Copy, PartialEq)]
enum Group {
    All,
    Day,
    Month,
    Hour,
    Register,
    Cashier,
}

impl Group {
    fn key(self, date: &str, register: &str, user: &str) -> String {
        match self {
            Group::All => "''".into(),
            Group::Day => format!("substr({date}, 1, 10)"),
            Group::Month => format!("substr({date}, 1, 7)"),
            Group::Hour => format!("substr({date}, 12, 2)"),
            Group::Register => format!("CAST(COALESCE({register}, 0) AS TEXT)"),
            Group::Cashier => format!("CAST(COALESCE({user}, 0) AS TEXT)"),
        }
    }

    // Same key as `key`, from a line already read.
    fn of(self, sale: &SaleKey) -> &str {
        match self {
            Group::All => "",
            Group::Day => &sale.date[..10.min(sale.date.len())],
            Group::Month => &sale.date[..7.min(sale.date.len())],
            Group::Hour => sale.date.get(11..13).unwrap_or(""),
            Group::Register => &sale.register,
            Group::Cashier => &sale.user,
        }
    }

    fn parse(s: &str) -> Group {
        match s {
            "month" => Group::Month,
            "hour" => Group::Hour,
            "register" => Group::Register,
            "cashier" => Group::Cashier,
            _ => Group::Day,
        }
    }
}

// ---------- summary ----------

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct TvaRow {
    pub rate: i64,
    pub total: i64,
    pub base: i64,
    pub tva: i64,
}

fn tva_of(total: i64, rate: i64) -> i64 {
    (total as f64 * rate as f64 / (100 + rate) as f64).round() as i64
}

#[derive(Serialize, Default, Clone, Debug)]
pub struct Summary {
    pub tickets: i64,
    pub refunds_count: i64,
    // Sales before any discount or promotion, TTC.
    pub gross: i64,
    pub discounts: i64,
    // Promotion prices of the lines, already out of the sales.
    pub promotions: i64,
    // Sales after discounts.
    pub sales_ttc: i64,
    // Refunded amount, positive.
    pub refunds: i64,
    pub net_ttc: i64,
    pub stamp_duty: i64,
    // What the customers paid: net + stamp duty.
    pub collected: i64,
    pub ht: i64,
    pub tva_total: i64,
    pub tva: Vec<TvaRow>,
    pub cogs: i64,
    pub margin: i64,
    // Net of refunds (refunds are paid back in cash).
    pub payments: BTreeMap<String, i64>,
    // Sales only, so the columns add up with the refunds column.
    pub sales_payments: BTreeMap<String, i64>,
    pub cash_in: i64,
    pub cash_out: i64,
    pub customer_payments: i64,
    #[serde(skip)]
    rates: BTreeMap<i64, i64>,
}

impl Summary {
    // Adds the raw totals of another group (before `finish`): a period total from its days.
    fn add(&mut self, o: &Summary) {
        self.tickets += o.tickets;
        self.refunds_count += o.refunds_count;
        self.gross += o.gross;
        self.discounts += o.discounts;
        self.promotions += o.promotions;
        self.sales_ttc += o.sales_ttc;
        self.refunds += o.refunds;
        self.stamp_duty += o.stamp_duty;
        self.collected += o.collected;
        self.cogs += o.cogs;
        self.cash_in += o.cash_in;
        self.cash_out += o.cash_out;
        self.customer_payments += o.customer_payments;
        for (k, v) in &o.rates {
            *self.rates.entry(*k).or_insert(0) += v;
        }
        for (k, v) in &o.payments {
            *self.payments.entry(k.clone()).or_insert(0) += v;
        }
        for (k, v) in &o.sales_payments {
            *self.sales_payments.entry(k.clone()).or_insert(0) += v;
        }
    }

    // The total of grouped summaries, VAT computed on the summed rates like a direct total.
    fn total<'a>(parts: impl IntoIterator<Item = &'a Summary>) -> Summary {
        let mut t = Summary::default();
        for p in parts {
            t.add(p);
        }
        t.finish();
        t
    }

    fn finish(&mut self) {
        self.net_ttc = self.sales_ttc - self.refunds;
        self.tva = self
            .rates
            .iter()
            .map(|(rate, total)| {
                let tva = tva_of(*total, *rate);
                TvaRow { rate: *rate, total: *total, base: total - tva, tva }
            })
            .collect();
        self.tva_total = self.tva.iter().map(|r| r.tva).sum();
        self.ht = self.net_ttc - self.tva_total;
        self.margin = self.ht - self.cogs;
    }
}

// The sale a line belongs to, for grouping in Rust.
struct SaleKey {
    date: String,
    register: String,
    user: String,
}

// One sold (or refunded) line, with its share of the ticket discount.
struct NetLine {
    product_id: i64,
    qty: f64,
    gross: i64,
    line_discount: i64,
    promo: i64,
    net: i64,
    rate: i64,
    cost: i64,
}

impl NetLine {
    fn ht(&self) -> i64 {
        self.net - tva_of(self.net, self.rate)
    }
}

// Walks the lines sale by sale and spreads each ticket discount by amount, like the till does,
// so the VAT per rate matches the Z reports to the centime.
// CROSS JOIN keeps the sale as the outer loop: the lines of a sale come together, in line order,
// without sorting the whole period (the sort was half the time of a yearly report).
fn scan_lines(conn: &Connection, f: &Filter, mut each: impl FnMut(&SaleKey, &NetLine)) -> Result<()> {
    let sql = format!(
        "SELECT s.date, COALESCE(s.register_id, 0), COALESCE(s.user_id, 0), s.id, s.kind, s.discount,
                l.product_id, l.qty, l.total, l.discount, l.tva_rate, l.unit_cost, l.promo_discount
         FROM sale s CROSS JOIN sale_line l ON l.sale_id = s.id WHERE {SALE_WHERE}"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params_from_iter(f.params()?))?;
    let mut current: Option<(i64, SaleKey, i64)> = None;
    let mut lines: Vec<NetLine> = vec![];
    let mut flush = |key: &SaleKey, discount: i64, lines: &mut Vec<NetLine>| {
        let subtotal: i64 = lines.iter().map(|l| l.net).sum();
        let mut left = discount;
        let n = lines.len();
        for (i, l) in lines.iter_mut().enumerate() {
            let share = if i + 1 == n { left } else if subtotal != 0 { discount * l.net / subtotal } else { 0 };
            left -= share;
            l.net -= share;
            each(key, l);
        }
        lines.clear();
    };
    while let Some(r) = rows.next()? {
        let sale_id: i64 = r.get(3)?;
        if current.as_ref().is_some_and(|c| c.0 != sale_id) {
            let (_, k, d) = current.take().unwrap();
            flush(&k, d, &mut lines);
        }
        if current.is_none() {
            let key = SaleKey { date: r.get(0)?, register: r.get::<_, i64>(1)?.to_string(), user: r.get::<_, i64>(2)?.to_string() };
            current = Some((sale_id, key, r.get(5)?));
        }
        let kind: String = r.get(4)?;
        let (qty, total, line_discount, unit_cost): (f64, i64, i64, i64) = (r.get(7)?, r.get(8)?, r.get(9)?, r.get(11)?);
        let sale = kind == "sale";
        let promo: i64 = if sale { r.get(12)? } else { 0 };
        lines.push(NetLine {
            product_id: r.get(6)?,
            qty,
            gross: if sale { total + line_discount + promo } else { 0 },
            line_discount: if sale { line_discount } else { 0 },
            promo,
            net: total,
            rate: r.get(10)?,
            cost: (qty * unit_cost as f64).round() as i64,
        });
    }
    if let Some((_, k, d)) = current {
        flush(&k, d, &mut lines);
    }
    Ok(())
}

// The sale-level totals of one grouping (cheap SQL aggregates); the lines are added by the caller.
fn sale_totals(conn: &Connection, p: &[Sql], group: Group) -> Result<BTreeMap<String, Summary>> {
    let mut out: BTreeMap<String, Summary> = BTreeMap::new();
    let key = group.key("s.date", "s.register_id", "s.user_id");
    {
        let mut stmt = conn.prepare(&format!(
            "SELECT {key}, SUM(s.kind = 'sale'), SUM(s.kind = 'refund'),
                    COALESCE(SUM(CASE WHEN s.kind = 'sale' THEN s.total - s.stamp_duty END), 0),
                    COALESCE(-SUM(CASE WHEN s.kind = 'refund' THEN s.total - s.stamp_duty END), 0),
                    SUM(s.stamp_duty), SUM(s.total), COALESCE(SUM(CASE WHEN s.kind = 'sale' THEN s.discount END), 0)
             FROM sale s WHERE {SALE_WHERE} GROUP BY 1"
        ))?;
        let mut rows = stmt.query(params_from_iter(p.iter()))?;
        while let Some(r) = rows.next()? {
            let s = out.entry(r.get(0)?).or_default();
            s.tickets = r.get(1)?;
            s.refunds_count = r.get(2)?;
            s.sales_ttc = r.get(3)?;
            s.refunds = r.get(4)?;
            s.stamp_duty = r.get(5)?;
            s.collected = r.get(6)?;
            s.discounts = r.get(7)?;
        }
    }
    {
        let mut stmt = conn.prepare(&format!(
            "SELECT {key}, p.method, SUM(p.amount), SUM(CASE WHEN s.kind = 'sale' THEN p.amount ELSE 0 END)
             FROM sale_payment p JOIN sale s ON s.id = p.sale_id WHERE {SALE_WHERE} GROUP BY 1, 2"
        ))?;
        let mut rows = stmt.query(params_from_iter(p.iter()))?;
        while let Some(r) = rows.next()? {
            let s = out.entry(r.get(0)?).or_default();
            let method: String = r.get(1)?;
            let amount: i64 = r.get(2)?;
            // A deposit deducted at a reservation pickup was collected on the day it was paid; an exchange
            // credit nets to 0. Neither is money collected again.
            if method == "voucher" {
                s.collected -= amount;
            }
            s.payments.insert(method.clone(), amount);
            s.sales_payments.insert(method, r.get(3)?);
        }
    }
    let ckey = group.key("m.date", "cs.register_id", "m.user_id");
    for (table, sql) in [
        ("cash_movement", "SUM(CASE WHEN m.kind = 'in' THEN m.amount ELSE 0 END), SUM(CASE WHEN m.kind = 'out' THEN m.amount ELSE 0 END)"),
        ("cash_customer_payment", "SUM(m.amount), 0"),
    ] {
        let mut stmt = conn.prepare(&format!(
            "SELECT {ckey}, {sql} FROM {table} m JOIN cash_session cs ON cs.id = m.session_id WHERE {CASH_WHERE} GROUP BY 1"
        ))?;
        let mut rows = stmt.query(params_from_iter(p.iter()))?;
        while let Some(r) = rows.next()? {
            let s = out.entry(r.get(0)?).or_default();
            if table == "cash_movement" {
                s.cash_in = r.get(1)?;
                s.cash_out = r.get(2)?;
            } else {
                s.customer_payments = r.get(1)?;
            }
        }
    }
    Ok(out)
}

// Several groupings of the same period with one pass over the lines; `on_line` sees every line too
// (the dashboard builds its product ranking from the same pass).
fn summaries_by(conn: &Connection, f: &Filter, groups: &[Group], mut on_line: impl FnMut(&NetLine)) -> Result<Vec<BTreeMap<String, Summary>>> {
    let p = f.params()?;
    let mut out: Vec<BTreeMap<String, Summary>> = groups.iter().map(|g| sale_totals(conn, &p, *g)).collect::<Result<_>>()?;
    scan_lines(conn, f, |sale, l| {
        for (map, g) in out.iter_mut().zip(groups) {
            let k = g.of(sale);
            let s = match map.get_mut(k) {
                Some(s) => s,
                None => map.entry(k.to_string()).or_default(),
            };
            s.gross += l.gross;
            s.discounts += l.line_discount;
            s.promotions += l.promo;
            *s.rates.entry(l.rate).or_insert(0) += l.net;
            s.cogs += l.cost;
        }
        on_line(l);
    })?;
    for map in out.iter_mut() {
        for s in map.values_mut() {
            s.finish();
        }
    }
    Ok(out)
}

fn summaries(conn: &Connection, f: &Filter, group: Group) -> Result<BTreeMap<String, Summary>> {
    Ok(summaries_by(conn, f, &[group], |_| {})?.remove(0))
}

// Grouped rows and the total of the period (summed from the rows: every sale is in exactly one group).
fn rows_and_total(conn: &Connection, f: &Filter, group: Group) -> Result<(BTreeMap<String, Summary>, Summary)> {
    let rows = summaries(conn, f, group)?;
    let total = Summary::total(rows.values());
    Ok((rows, total))
}

pub fn summary(conn: &Connection, f: &Filter) -> Result<Summary> {
    Ok(summaries(conn, f, Group::All)?.remove("").unwrap_or_default())
}

// ---------- products ----------

#[derive(Serialize, Default, Clone, Debug)]
pub struct ProductRow {
    pub product_id: i64,
    pub name: String,
    pub name_ar: Option<String>,
    pub category_id: Option<i64>,
    pub category: Option<String>,
    pub category_ar: Option<String>,
    pub qty: f64,
    pub net_ttc: i64,
    pub ht: i64,
    pub cost: i64,
    pub margin: i64,
}

// Root category of each category: the chart groups by department.
fn category_roots(conn: &Connection) -> Result<HashMap<i64, (i64, String, Option<String>)>> {
    let mut stmt = conn.prepare(
        "WITH RECURSIVE tree(id, root, depth) AS (
             SELECT id, id, 0 FROM category WHERE parent_id IS NULL
             UNION ALL SELECT c.id, tree.root, depth + 1 FROM category c JOIN tree ON c.parent_id = tree.id WHERE depth < 20)
         SELECT tree.id, r.id, r.name, r.name_ar FROM tree JOIN category r ON r.id = tree.root",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn add_product(by: &mut HashMap<i64, ProductRow>, l: &NetLine) {
    let p = by.entry(l.product_id).or_insert_with(|| ProductRow { product_id: l.product_id, ..Default::default() });
    p.qty += l.qty;
    p.net_ttc += l.net;
    p.ht += l.ht();
    p.cost += l.cost;
}

fn finish_products(conn: &Connection, by: HashMap<i64, ProductRow>) -> Result<Vec<ProductRow>> {
    let roots = category_roots(conn)?;
    let mut stmt = conn.prepare(
        "SELECT p.name, p.name_ar, t.category_id FROM product p LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1",
    )?;
    let mut out: Vec<ProductRow> = by.into_values().collect();
    for p in out.iter_mut() {
        if let Some((name, name_ar, cat)) = stmt
            .query_row([p.product_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<i64>>(2)?)))
            .optional()?
        {
            p.name = name;
            p.name_ar = name_ar;
            if let Some((root, cname, car)) = cat.and_then(|c| roots.get(&c)) {
                p.category_id = Some(*root);
                p.category = Some(cname.clone());
                p.category_ar = car.clone();
            }
        }
        p.margin = p.ht - p.cost;
    }
    out.sort_by(|a, b| b.net_ttc.cmp(&a.net_ttc).then(a.name.cmp(&b.name)));
    Ok(out)
}

pub fn product_stats(conn: &Connection, f: &Filter) -> Result<Vec<ProductRow>> {
    let mut by: HashMap<i64, ProductRow> = HashMap::new();
    scan_lines(conn, f, |_, l| add_product(&mut by, l))?;
    finish_products(conn, by)
}

pub fn category_stats(rows: &[ProductRow]) -> Vec<ProductRow> {
    let mut by: BTreeMap<Option<i64>, ProductRow> = BTreeMap::new();
    for p in rows {
        let c = by.entry(p.category_id).or_insert_with(|| ProductRow {
            category_id: p.category_id, category: p.category.clone(), category_ar: p.category_ar.clone(),
            name: p.category.clone().unwrap_or_default(), name_ar: p.category_ar.clone(), ..Default::default()
        });
        c.qty += p.qty;
        c.net_ttc += p.net_ttc;
        c.ht += p.ht;
        c.cost += p.cost;
        c.margin += p.margin;
    }
    let mut out: Vec<ProductRow> = by.into_values().collect();
    out.sort_by(|a, b| b.net_ttc.cmp(&a.net_ttc));
    out
}

// Active articles in stock with no sale since `days` days (never sold first).
fn slow_movers(conn: &Connection, days: i64, store_id: Option<i64>) -> Result<Value> {
    let since = ymd(crate::db::local_now().date() - Duration::days(days.clamp(1, 3650)));
    // The articles sold recently come from the recent sales (date index); the last sale date is looked up
    // only for the others, instead of reading the whole sales history of every article.
    let mut stmt = conn.prepare(
        "WITH recent AS (
             SELECT DISTINCT sl.product_id FROM sale s JOIN sale_line sl ON sl.sale_id = s.id
             WHERE s.date >= ?2 AND s.kind = 'sale' AND (?1 IS NULL OR s.store_id = ?1))
         SELECT x.*, (SELECT MAX(s.date) FROM sale_line sl JOIN sale s ON s.id = sl.sale_id
                      WHERE sl.product_id = x.id AND s.kind = 'sale' AND (?1 IS NULL OR s.store_id = ?1)) AS last_sale
         FROM (
             SELECT p.id, p.name, p.name_ar, p.cost_price,
                    (SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q JOIN location l ON l.id = q.location_id
                     WHERE q.product_id = p.id AND l.kind = 'internal' AND (?1 IS NULL OR l.store_id = ?1)) AS qty
             FROM product p WHERE p.active = 1 AND p.id NOT IN recent) x
         WHERE x.qty > 0
         ORDER BY last_sale IS NOT NULL, last_sale, qty * cost_price DESC LIMIT 2000",
    )?;
    let rows = stmt.query_map(params![store_id, since], |r| {
        let (cost, qty): (i64, f64) = (r.get(3)?, r.get(4)?);
        Ok(json!({ "product_id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "name_ar": r.get::<_, Option<String>>(2)?,
                   "cost_price": cost, "qty": qty, "value": (qty * cost as f64).round() as i64,
                   "last_sale": r.get::<_, Option<String>>(5)? }))
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

// ---------- shared pieces ----------

fn company(conn: &Connection) -> Result<Value> {
    Ok(conn
        .query_row(
            "SELECT name, legal_form, capital, address, phone, email, rc, nif, nis, ai FROM company WHERE id = 1",
            [],
            |r| {
                let s = |i: usize| r.get::<_, Option<String>>(i);
                Ok(json!({ "name": s(0)?, "legal_form": s(1)?, "capital": s(2)?, "address": s(3)?, "phone": s(4)?,
                           "email": s(5)?, "rc": s(6)?, "nif": s(7)?, "nis": s(8)?, "ai": s(9)? }))
            },
        )
        .optional()?
        .unwrap_or(json!({})))
}

fn name_of(conn: &Connection, table: &str, id: Option<i64>) -> Result<Option<String>> {
    let Some(id) = id else { return Ok(None) };
    Ok(conn.query_row(&format!("SELECT name FROM {table} WHERE id = ?1"), [id], |r| r.get(0)).optional()?)
}

// Names of the filter, for the printed header.
fn scope(conn: &Connection, f: &Filter) -> Result<Value> {
    Ok(json!({
        "from": f.from, "to": f.to,
        "store": name_of(conn, "store", f.store_id)?,
        "register": name_of(conn, "register", f.register_id)?,
        "cashier": name_of(conn, "app_user", f.user_id)?,
    }))
}

fn filters(conn: &Connection) -> Result<Value> {
    let list = |sql: &str| -> Result<Vec<Value>> {
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| {
            Ok(json!({ "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "store_id": r.get::<_, Option<i64>>(2)? }))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    };
    Ok(json!({
        "stores": list("SELECT id, name, NULL FROM store WHERE active = 1 ORDER BY id")?,
        "registers": list("SELECT id, name, store_id FROM register ORDER BY store_id, name")?,
        "cashiers": list("SELECT id, name, NULL FROM app_user u
                          WHERE EXISTS (SELECT 1 FROM cash_session cs WHERE cs.user_id = u.id) ORDER BY name")?,
    }))
}

// ---------- dashboard ----------

// Cash that should be in the drawer of the open session `cs`.
const EXPECTED_CASH: &str = "cs.opening_float
    + COALESCE((SELECT SUM(p.amount) FROM sale_payment p JOIN sale s ON s.id = p.sale_id
                WHERE s.session_id = cs.id AND p.method = 'cash'), 0)
    + COALESCE((SELECT SUM(CASE WHEN kind = 'in' THEN amount ELSE -amount END) FROM cash_movement WHERE session_id = cs.id), 0)
    + COALESCE((SELECT SUM(amount) FROM cash_customer_payment WHERE session_id = cs.id), 0)";

fn open_tills(conn: &Connection, f: &Filter) -> Result<Vec<Value>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT cs.id, r.name, u.name, cs.opened, {EXPECTED_CASH},
                (SELECT COUNT(*) FROM sale WHERE session_id = cs.id AND kind = 'sale')
         FROM cash_session cs JOIN register r ON r.id = cs.register_id JOIN app_user u ON u.id = cs.user_id
         WHERE cs.state = 'open' AND (?1 IS NULL OR cs.store_id = ?1) AND (?2 IS NULL OR cs.register_id = ?2)
         ORDER BY r.name"
    ))?;
    let rows = stmt.query_map(params![f.store_id, f.register_id], |r| {
        Ok(json!({ "session_id": r.get::<_, i64>(0)?, "register": r.get::<_, String>(1)?, "cashier": r.get::<_, String>(2)?,
                   "opened": r.get::<_, String>(3)?, "expected_cash": r.get::<_, i64>(4)?, "tickets": r.get::<_, i64>(5)? }))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn stock_alerts(conn: &Connection, store_id: Option<i64>) -> Result<(i64, i64)> {
    let out: i64 = conn.query_row(
        "SELECT COUNT(*) FROM (
             SELECT SUM(q.qty) AS qty FROM stock_quant q JOIN location l ON l.id = q.location_id JOIN product p ON p.id = q.product_id
             WHERE l.kind = 'internal' AND p.active = 1 AND (?1 IS NULL OR l.store_id = ?1)
             GROUP BY l.store_id, q.product_id HAVING SUM(q.qty) <= 0)",
        [store_id],
        |r| r.get(0),
    )?;
    let low: i64 = conn.query_row(
        "SELECT COUNT(*) FROM (
             SELECT r.min_qty, (SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q JOIN location l ON l.id = q.location_id
                                WHERE q.product_id = r.product_id AND l.store_id = r.store_id AND l.kind = 'internal') AS qty
             FROM reorder_rule r JOIN product p ON p.id = r.product_id
             WHERE p.active = 1 AND r.min_qty > 0 AND (?1 IS NULL OR r.store_id = ?1))
         WHERE qty > 0 AND qty <= min_qty",
        [store_id],
        |r| r.get(0),
    )?;
    Ok((out, low))
}

fn customer_debts(conn: &Connection) -> Result<(i64, i64)> {
    let total = crate::customer::customer_receivables_total(conn)?;
    let count = conn.query_row("SELECT COUNT(*) FROM customer WHERE balance > 0", [], |r| r.get(0))?;
    Ok((total, count))
}

fn dashboard(conn: &Connection, f: &Filter) -> Result<Value> {
    let (a, b) = f.range()?;
    let len = (b - a).num_days() + 1;
    // One pass over the lines of the period gives the totals, the hours, the days and the products.
    let mut by_product: HashMap<i64, ProductRow> = HashMap::new();
    let mut v = summaries_by(conn, f, &[Group::Hour, Group::Day], |l| add_product(&mut by_product, l))?;
    let (mut days, hours_map) = (v.pop().unwrap(), v.pop().unwrap());
    let current = Summary::total(days.values());
    let previous = summary(conn, &f.shifted(-len)?)?;
    let last_week = if len == 1 { Some(summary(conn, &f.shifted(-7)?)?) } else { None };

    let start = if len >= 30 { a } else { b - Duration::days(29) };
    if start < a {
        days = summaries(conn, &f.with_dates(start, b), Group::Day)?;
    }
    let mut series = vec![];
    let mut d = start;
    while d <= b {
        let s = days.get(&ymd(d));
        series.push(json!({ "day": ymd(d), "net": s.map_or(0, |s| s.net_ttc), "tickets": s.map_or(0, |s| s.tickets),
                            "margin": s.map_or(0, |s| s.margin) }));
        d += Duration::days(1);
    }
    let hours: Vec<Value> = (0..24)
        .map(|h| {
            let s = hours_map.get(&format!("{h:02}"));
            json!({ "hour": h, "net": s.map_or(0, |s| s.net_ttc), "tickets": s.map_or(0, |s| s.tickets) })
        })
        .collect();
    let products = finish_products(conn, by_product)?;
    let categories = category_stats(&products);
    let (out_of_stock, below_min) = stock_alerts(conn, f.store_id)?;
    let (debts, debtors) = customer_debts(conn)?;
    let tills = open_tills(conn, f)?;
    let expected: i64 = tills.iter().map(|t| t["expected_cash"].as_i64().unwrap_or(0)).sum();
    Ok(json!({
        "current": current, "previous": previous, "last_week": last_week, "days": len,
        "series": series, "hours": hours,
        "top_products": products.into_iter().take(10).collect::<Vec<_>>(),
        "categories": categories,
        "open_tills": tills, "expected_cash": expected,
        "out_of_stock": out_of_stock, "below_min": below_min,
        "customer_debts": debts, "debtors": debtors,
    }))
}

// ---------- sales journal and tickets ----------

// Names of the registers or cashiers a grouped journal shows.
fn group_names(conn: &Connection, group: Group) -> Result<HashMap<String, String>> {
    let table = match group {
        Group::Register => "register",
        Group::Cashier => "app_user",
        _ => return Ok(HashMap::new()),
    };
    let mut stmt = conn.prepare(&format!("SELECT CAST(id AS TEXT), name FROM {table}"))?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn journal(conn: &Connection, f: &Filter, granularity: &str) -> Result<Value> {
    let group = Group::parse(granularity);
    let (by, total) = rows_and_total(conn, f, group)?;
    let names = group_names(conn, group)?;
    let mut rows: Vec<Value> = by
        .into_iter()
        .map(|(period, s)| json!({ "label": names.get(&period), "period": period, "summary": s }))
        .collect();
    // Newest day first; hours in clock order; registers and cashiers by amount.
    match group {
        Group::Day | Group::Month => rows.reverse(),
        Group::Register | Group::Cashier => rows.sort_by_key(|r| -r["summary"]["collected"].as_i64().unwrap_or(0)),
        _ => {}
    }
    Ok(json!({ "rows": rows, "total": total }))
}

fn tickets(conn: &Connection, f: &Filter) -> Result<Value> {
    let mut stmt = conn.prepare(&format!(
        "SELECT s.id, s.date, s.kind, s.total, s.stamp_duty, s.discount, r.name, u.name, c.name,
                (SELECT COUNT(*) FROM sale_line l WHERE l.sale_id = s.id),
                (SELECT GROUP_CONCAT(DISTINCT p.method) FROM sale_payment p WHERE p.sale_id = s.id)
         FROM sale s LEFT JOIN register r ON r.id = s.register_id LEFT JOIN app_user u ON u.id = s.user_id
         LEFT JOIN customer c ON c.id = s.customer_id
         WHERE {SALE_WHERE} ORDER BY s.date DESC, s.id DESC LIMIT 3000"
    ))?;
    let rows = stmt.query_map(params_from_iter(f.params()?), |r| {
        Ok(json!({ "id": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
                   "total": r.get::<_, i64>(3)?, "stamp_duty": r.get::<_, i64>(4)?, "discount": r.get::<_, i64>(5)?,
                   "register": r.get::<_, Option<String>>(6)?, "cashier": r.get::<_, Option<String>>(7)?,
                   "customer": r.get::<_, Option<String>>(8)?, "lines": r.get::<_, i64>(9)?,
                   "methods": r.get::<_, Option<String>>(10)?.map(|m| m.split(',').map(String::from).collect::<Vec<_>>()) }))
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

// ---------- Z reports and daily report ----------

fn z_list(conn: &Connection, f: &Filter) -> Result<Value> {
    let mut stmt = conn.prepare(
        "SELECT z.number, z.date, cs.opened, cs.closed, st.name, r.name, u.name, cs.expected_cash, cs.counted_cash, cs.gap, z.data
         FROM z_report z JOIN cash_session cs ON cs.id = z.session_id JOIN store st ON st.id = cs.store_id
         JOIN register r ON r.id = cs.register_id JOIN app_user u ON u.id = cs.user_id
         WHERE z.date >= ?1 AND z.date < ?2 AND (?3 IS NULL OR cs.store_id = ?3)
           AND (?4 IS NULL OR cs.register_id = ?4) AND (?5 IS NULL OR cs.user_id = ?5)
         ORDER BY z.number DESC LIMIT 1000",
    )?;
    let rows = stmt.query_map(params_from_iter(f.params()?), |r| {
        let data: Value = serde_json::from_str(&r.get::<_, String>(10)?).unwrap_or(Value::Null);
        Ok(json!({ "number": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?, "opened": r.get::<_, String>(2)?,
                   "closed": r.get::<_, Option<String>>(3)?, "store": r.get::<_, String>(4)?, "register": r.get::<_, String>(5)?,
                   "cashier": r.get::<_, String>(6)?, "expected_cash": r.get::<_, Option<i64>>(7)?,
                   "counted_cash": r.get::<_, Option<i64>>(8)?, "gap": r.get::<_, Option<i64>>(9)?,
                   "tickets": data["tickets"].as_i64().unwrap_or(0), "net_total": data["net_total"].as_i64().unwrap_or(0) }))
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

// user_id: only a Z of this cashier's own sessions.
fn z_get(conn: &Connection, number: i64, user_id: Option<i64>) -> Result<Value> {
    let data: Option<String> = conn
        .query_row(
            "SELECT z.data FROM z_report z JOIN cash_session cs ON cs.id = z.session_id WHERE z.number = ?1 AND (?2 IS NULL OR cs.user_id = ?2)",
            params![number, user_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(data) = data else { return user_err("not_found") };
    serde_json::from_str(&data).map_err(|e| Error::User(e.to_string()))
}

// All registers of one day (by sale date), plus the Z reports closed that day.
fn daily(conn: &Connection, day_s: &str, store_id: Option<i64>) -> Result<Value> {
    let d = day(day_s)?;
    let f = Filter { from: ymd(d), to: ymd(d), store_id, ..Default::default() };
    let names: HashMap<String, String> = {
        let mut stmt = conn.prepare("SELECT CAST(id AS TEXT), name FROM register")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let (by_register, total) = rows_and_total(conn, &f, Group::Register)?;
    let registers: Vec<Value> = by_register
        .into_iter()
        .map(|(id, s)| json!({ "register_id": id.parse::<i64>().unwrap_or(0), "register": names.get(&id), "summary": s }))
        .collect();
    let (out_open_tills, z) = (open_tills(conn, &f)?, z_list(conn, &f)?);
    Ok(json!({
        "day": ymd(d), "company": company(conn)?, "scope": scope(conn, &f)?,
        "total": total, "registers": registers, "z": z, "open_tills": out_open_tills,
    }))
}

// ---------- income statement ----------

// The charges of the shop come off the gross margin; they belong to no till or cashier,
// so a statement of one till or one cashier shows none.
// Repairs handed back in the period (SAV), by the day they were delivered: what the customer was charged
// (labour and parts, nothing under warranty) and what the parts cost the shop. Amounts as charged, VAT not split.
#[derive(Serialize, Default, Clone, Copy, Debug, PartialEq)]
pub struct SavSum {
    pub count: i64,
    pub labour: i64,
    pub parts: i64,
    pub revenue: i64,
    pub parts_cost: i64,
    pub margin: i64,
}

fn sav_by_period(conn: &Connection, f: &Filter, group: Group) -> Result<BTreeMap<String, SavSum>> {
    let p = f.params()?;
    let len = if group == Group::Month { 7 } else { 10 };
    let mut stmt = conn.prepare(&format!(
        "SELECT substr(t.closed, 1, {len}), COUNT(*),
                SUM(CASE WHEN t.warranty = 1 THEN 0 ELSE t.labour END),
                SUM(CASE WHEN t.warranty = 1 THEN 0 ELSE COALESCE(pp.price, 0) END), SUM(COALESCE(pp.cost, 0))
         FROM sav_ticket t
         LEFT JOIN (SELECT ticket_id, CAST(ROUND(SUM(qty * unit_price)) AS INTEGER) AS price,
                           CAST(ROUND(SUM(qty * unit_cost)) AS INTEGER) AS cost FROM sav_part GROUP BY ticket_id) pp ON pp.ticket_id = t.id
         WHERE t.state = 'delivered' AND t.closed >= ?1 AND t.closed < ?2 AND (?3 IS NULL OR t.store_id = ?3) GROUP BY 1"
    ))?;
    let rows = stmt.query_map(params![p[0], p[1], p[2]], |r| {
        let (count, labour, parts, parts_cost): (i64, i64, i64, i64) = (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
        Ok((r.get(0)?, SavSum { count, labour, parts, revenue: labour + parts, parts_cost, margin: labour + parts - parts_cost }))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn income(conn: &Connection, f: &Filter, granularity: &str) -> Result<Value> {
    let group = if granularity == "month" { Group::Month } else { Group::Day };
    let (mut by, total) = rows_and_total(conn, f, group)?;
    // Charges and repairs belong to the store, not to a register or a cashier.
    let with_expenses = f.register_id.is_none() && f.user_id.is_none();
    let expenses = if with_expenses { expenses_by_period(conn, f, group)? } else { BTreeMap::new() };
    let sav = if with_expenses { sav_by_period(conn, f, group)? } else { BTreeMap::new() };
    for period in expenses.keys().chain(sav.keys()) {
        by.entry(period.clone()).or_default();
    }
    let rows: Vec<Value> = by
        .into_iter()
        .map(|(period, s)| {
            let charges = expenses.get(&period).copied().unwrap_or(0);
            let repairs = sav.get(&period).copied().unwrap_or_default();
            json!({ "period": period, "expenses": charges, "sav": repairs, "result": s.margin + repairs.margin - charges, "summary": s })
        })
        .collect();
    let by_category = if with_expenses { expenses_by_category(conn, f)? } else { vec![] };
    let charges: i64 = by_category.iter().map(|(_, v)| v).sum();
    let sav_total = sav.values().fold(SavSum::default(), |a, b| SavSum {
        count: a.count + b.count, labour: a.labour + b.labour, parts: a.parts + b.parts, revenue: a.revenue + b.revenue,
        parts_cost: a.parts_cost + b.parts_cost, margin: a.margin + b.margin,
    });
    // Deposits a customer left behind on a cancelled reservation are other income, not sales.
    let kept = if with_expenses { crate::reservation::kept_deposits(conn, f.store_id, &f.from, &f.to)? } else { 0 };
    Ok(json!({
        "company": company(conn)?, "scope": scope(conn, f)?, "total": total, "rows": rows,
        "with_expenses": with_expenses, "expenses": charges, "sav": sav_total, "kept_deposits": kept,
        "result": total.margin + sav_total.margin + kept - charges,
        "expenses_by_category": by_category.iter().map(|(c, a)| json!({ "category": c, "amount": a })).collect::<Vec<_>>(),
    }))
}

// ---------- monthly VAT (G50) ----------

// Per month: VAT collected on sales by rate, VAT deductible on the validated supplier invoices
// (minus supplier credit notes) and the balance; a credit of one month is carried to the next.
fn vat_months(conn: &Connection, f: &Filter) -> Result<Value> {
    let (a, b) = f.range()?;
    let sales_filter = Filter { register_id: None, user_id: None, ..f.with_dates(a, b) };
    let sales = summaries(conn, &sales_filter, Group::Month)?;
    let (from, to) = (ymd(a), ymd(b + Duration::days(1)));
    let mut deductible: BTreeMap<String, BTreeMap<i64, (i64, i64)>> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT substr(COALESCE(NULLIF(r.invoice_date, ''), r.date), 1, 7), t.rate, SUM(t.base), SUM(t.tva)
             FROM receipt r JOIN receipt_tax t ON t.receipt_id = r.id
             WHERE r.state = 'done' AND COALESCE(NULLIF(r.invoice_date, ''), r.date) >= ?1
               AND COALESCE(NULLIF(r.invoice_date, ''), r.date) < ?2 AND (?3 IS NULL OR r.store_id = ?3)
             GROUP BY 1, 2",
        )?;
        let mut rows = stmt.query(params![from, to, f.store_id])?;
        while let Some(r) = rows.next()? {
            deductible.entry(r.get(0)?).or_default().insert(r.get(1)?, (r.get(2)?, r.get(3)?));
        }
    }
    let mut credits: BTreeMap<String, i64> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT substr(date, 1, 7), SUM(tva) FROM supplier_credit
             WHERE cancelled = 0 AND date >= ?1 AND date < ?2 AND (?3 IS NULL OR store_id = ?3) GROUP BY 1",
        )?;
        let mut rows = stmt.query(params![from, to, f.store_id])?;
        while let Some(r) = rows.next()? {
            credits.insert(r.get(0)?, r.get(1)?);
        }
    }
    let mut months: Vec<String> = sales.keys().chain(deductible.keys()).chain(credits.keys()).cloned().collect();
    months.sort();
    months.dedup();
    let mut carried = 0i64;
    let mut out = vec![];
    for m in months {
        let s = sales.get(&m).cloned().unwrap_or_default();
        let ded = deductible.remove(&m).unwrap_or_default();
        let ded_rows: Vec<Value> = ded.iter().map(|(rate, (base, tva))| json!({ "rate": rate, "base": base, "tva": tva })).collect();
        let credit_tva = credits.get(&m).copied().unwrap_or(0);
        let ded_total = ded.values().map(|(_, t)| t).sum::<i64>() - credit_tva;
        let balance = s.tva_total - ded_total - carried;
        let (due, carry) = if balance >= 0 { (balance, 0) } else { (0, -balance) };
        out.push(json!({
            "month": m, "sales": s.tva, "collected": s.tva_total, "ht": s.ht, "ttc": s.net_ttc, "stamp_duty": s.stamp_duty,
            "deductible": ded_rows, "credit_notes": credit_tva, "deductible_total": ded_total,
            "previous_credit": carried, "due": due, "credit": carry,
        }));
        carried = carry;
    }
    Ok(json!({ "company": company(conn)?, "scope": scope(conn, &sales_filter)?, "months": out }))
}

// ---------- zakat ----------

pub const NISSAB_GOLD_GRAMS: i64 = 85;

#[derive(Deserialize, Serialize, Clone, Default, Debug)]
pub struct ZakatInput {
    pub date: String,
    pub gold_price: i64,
    #[serde(default)]
    pub stock_value: i64,
    #[serde(default)]
    pub cash: i64,
    #[serde(default)]
    pub bank: i64,
    #[serde(default)]
    pub receivables: i64,
    #[serde(default)]
    pub other_assets: i64,
    #[serde(default)]
    pub supplier_debts: i64,
    #[serde(default)]
    pub other_debts: i64,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ZakatResult {
    pub nissab: i64,
    pub assets: i64,
    pub debts: i64,
    pub net: i64,
    pub reached: bool,
    pub due: i64,
}

// Zakat al-tijara: 2.5 % of (trade assets − short-term debts) when that net reaches the gold nissab.
pub fn zakat_compute(i: &ZakatInput) -> Result<ZakatResult> {
    day(&i.date)?;
    if i.gold_price <= 0 {
        return user_err("gold_price_required");
    }
    let parts = [i.stock_value, i.cash, i.bank, i.receivables, i.other_assets, i.supplier_debts, i.other_debts];
    if parts.iter().any(|v| *v < 0) {
        return user_err("amount_negative");
    }
    let nissab = i.gold_price * NISSAB_GOLD_GRAMS;
    let assets = i.stock_value + i.cash + i.bank + i.receivables + i.other_assets;
    let debts = i.supplier_debts + i.other_debts;
    let net = assets - debts;
    let reached = net > 0 && net >= nissab;
    let due = if reached { (net * 25 + 500) / 1000 } else { 0 };
    Ok(ZakatResult { nissab, assets, debts, net, reached, due })
}

// Cash in the drawers now: what an open till should hold, else what was counted at the register's last closing.
fn drawer_cash(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row(
        &format!(
            "SELECT COALESCE(SUM(COALESCE(
                 (SELECT {EXPECTED_CASH} FROM cash_session cs WHERE cs.register_id = r.id AND cs.state = 'open'),
                 (SELECT cs.counted_cash FROM cash_session cs WHERE cs.register_id = r.id AND cs.state = 'closed'
                  ORDER BY cs.id DESC LIMIT 1))), 0)
             FROM register r"
        ),
        [],
        |r| r.get(0),
    )?)
}

// Stock at today's sale price without VAT (the VAT in the price belongs to the State), for the zakat hint.
fn stock_at_sale_price(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(CAST(ROUND(SUM(x.qty * p.sale_price * 100.0 / (100 + p.tva_rate))) AS INTEGER), 0)
         FROM (SELECT q.product_id, SUM(q.qty) AS qty FROM stock_quant q JOIN location l ON l.id = q.location_id
               WHERE l.kind IN ('internal', 'transit') GROUP BY l.store_id, q.product_id HAVING SUM(q.qty) > 0) x
         JOIN product p ON p.id = x.product_id",
        [],
        |r| r.get(0),
    )?)
}

fn supplier_payables(conn: &Connection) -> Result<i64> {
    crate::purchase::supplier_payables_total(conn)
}

fn zakat_prefill(conn: &Connection) -> Result<Value> {
    let stock = crate::stock::valuation(conn)?;
    let gold: Option<i64> = conn.query_row("SELECT gold_price FROM zakat ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).optional()?;
    Ok(json!({
        "date": ymd(crate::db::local_now().date()),
        "gold_price": gold.unwrap_or(0),
        "stock_value": stock["total"].as_i64().unwrap_or(0),
        "stock_value_sale": stock_at_sale_price(conn)?,
        "cash": drawer_cash(conn)?,
        "receivables": customer_debts(conn)?.0,
        "supplier_debts": supplier_payables(conn)?,
        // Unpaid charges and reservation deposits still owed to customers.
        "other_debts": unpaid_expenses(conn, None)? + crate::reservation::deposits_held(conn, None)?,
    }))
}

fn zakat_save(conn: &Connection, ctx: &Ctx, i: &ZakatInput) -> Result<i64> {
    let r = zakat_compute(i)?;
    let note = i.note.as_deref().map(str::trim).filter(|n| !n.is_empty());
    conn.execute(
        "INSERT INTO zakat (date, created, user_id, gold_price, nissab, stock_value, cash, bank, receivables, other_assets,
                            supplier_debts, other_debts, assets, debts, net, due, note)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        params![i.date.trim(), now(), ctx.user_id, i.gold_price, r.nissab, i.stock_value, i.cash, i.bank, i.receivables,
                i.other_assets, i.supplier_debts, i.other_debts, r.assets, r.debts, r.net, r.due, note],
    )?;
    let id = conn.last_insert_rowid();
    ctx.audit(conn, "zakat.save", id, json!({ "date": i.date, "net": r.net, "due": r.due }))?;
    Ok(id)
}

const ZAKAT_COLS: &str = "z.id, z.date, z.created, u.name, z.gold_price, z.nissab, z.stock_value, z.cash, z.bank, z.receivables,
    z.other_assets, z.supplier_debts, z.other_debts, z.assets, z.debts, z.net, z.due, z.note";

fn zakat_row(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    let i = |n: usize| r.get::<_, i64>(n);
    Ok(json!({
        "id": i(0)?, "date": r.get::<_, String>(1)?, "created": r.get::<_, String>(2)?, "user": r.get::<_, Option<String>>(3)?,
        "gold_price": i(4)?, "nissab": i(5)?, "stock_value": i(6)?, "cash": i(7)?, "bank": i(8)?, "receivables": i(9)?,
        "other_assets": i(10)?, "supplier_debts": i(11)?, "other_debts": i(12)?, "assets": i(13)?, "debts": i(14)?,
        "net": i(15)?, "due": i(16)?, "reached": i(16)? > 0, "note": r.get::<_, Option<String>>(17)?,
    }))
}

fn zakat_list(conn: &Connection) -> Result<Value> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {ZAKAT_COLS} FROM zakat z LEFT JOIN app_user u ON u.id = z.user_id ORDER BY z.date DESC, z.id DESC LIMIT 200"
    ))?;
    let rows = stmt.query_map([], zakat_row)?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

fn zakat_get(conn: &Connection, id: i64) -> Result<Value> {
    let row = conn
        .query_row(&format!("SELECT {ZAKAT_COLS} FROM zakat z LEFT JOIN app_user u ON u.id = z.user_id WHERE z.id = ?1"), [id], zakat_row)
        .optional()?;
    let Some(mut row) = row else { return user_err("not_found") };
    row["company"] = company(conn)?;
    Ok(row)
}

// ---------- expenses (charges) ----------

// Charges of the shop (rent, electricity, wages…): paid from the safe, the bank or an open till, or still to pay.
pub const MIGRATION_2: &str = r#"
CREATE TABLE expense (
    id         INTEGER PRIMARY KEY,
    store_id   INTEGER REFERENCES store(id),
    date       TEXT NOT NULL,
    category   TEXT NOT NULL,
    label      TEXT,
    amount     INTEGER NOT NULL CHECK (amount > 0),
    source     TEXT NOT NULL CHECK (source IN ('safe', 'bank', 'till', 'unpaid')),
    reference  TEXT,
    session_id INTEGER REFERENCES cash_session(id),
    paid_date  TEXT,
    cancelled  INTEGER NOT NULL DEFAULT 0,
    user_id    INTEGER REFERENCES app_user(id),
    created    TEXT NOT NULL
);
CREATE INDEX expense_date_idx ON expense(date);
"#;

pub const EXPENSE_CATEGORIES: [&str; 9] =
    ["rent", "electricity", "water", "salaries", "transport", "telecom", "maintenance", "taxes", "other"];
const PAID_FROM: [&str; 3] = ["safe", "bank", "till"];

#[derive(Deserialize, Default)]
pub struct ExpenseInput {
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub amount: i64,
    pub source: String,
    #[serde(default)]
    pub reference: Option<String>,
    // The open till session the cash is taken from (source "till").
    #[serde(default)]
    pub session_id: Option<i64>,
}

fn expense_tag(id: i64) -> String {
    format!("(E-{id})")
}

fn expense_reason(conn: &Connection, cancel: bool, what: &str, id: i64) -> Result<String> {
    let lang: Option<String> = conn.query_row("SELECT value FROM setting WHERE key = 'shop_language'", [], |r| r.get(0)).optional()?;
    let head = match (lang.as_deref() == Some("ar"), cancel) {
        (false, false) => "Charge",
        (false, true) => "Annulation charge",
        (true, false) => "مصاريف",
        (true, true) => "إلغاء مصاريف",
    };
    Ok(format!("{head} : {what} {}", expense_tag(id)))
}

// The cash of a charge leaves an open till of the store now, never more than its drawer holds.
fn expense_from_till(conn: &Connection, store_id: Option<i64>, user_id: Option<i64>, session: Option<i64>, id: i64, amount: i64) -> Result<()> {
    let Some(session) = session else { return user_err("till_required") };
    let cash: Option<i64> = conn
        .query_row(
            &format!("SELECT {} FROM cash_session cs WHERE cs.id = ?1 AND cs.state = 'open' AND cs.store_id IS ?2",
                     crate::purchase::DRAWER_CASH),
            params![session, store_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(cash) = cash else { return user_err("till_closed") };
    if cash < amount {
        return user_err("not_enough_cash");
    }
    let what: String = conn.query_row("SELECT COALESCE(NULLIF(label, ''), category) FROM expense WHERE id = ?1", [id], |r| r.get(0))?;
    conn.execute(
        "INSERT INTO cash_movement (session_id, date, kind, amount, reason, user_id) VALUES (?1, ?2, 'out', ?3, ?4, ?5)",
        params![session, now(), amount, expense_reason(conn, false, &what, id)?, user_id],
    )?;
    conn.execute("UPDATE expense SET session_id = ?1 WHERE id = ?2", [session, id])?;
    Ok(())
}

pub fn add_expense(conn: &Connection, store_id: Option<i64>, user_id: Option<i64>, e: &ExpenseInput) -> Result<i64> {
    use crate::stock::{check_date, clean, today};
    if e.amount <= 0 {
        return user_err("bad_amount");
    }
    if !EXPENSE_CATEGORIES.contains(&e.category.as_str()) {
        return user_err("bad_category");
    }
    if e.source != "unpaid" && !PAID_FROM.contains(&e.source.as_str()) {
        return user_err("bad_method");
    }
    let date = clean(&e.date);
    check_date(&date)?;
    let date = date.unwrap_or_else(today);
    // Cash taken from a till leaves it today.
    if e.source == "till" && date != today() {
        return user_err("till_today");
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO expense (store_id, date, category, label, amount, source, reference, paid_date, user_id, created)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![store_id, date, e.category, clean(&e.label), e.amount, e.source, clean(&e.reference),
                (e.source != "unpaid").then_some(&date), user_id, now()],
    )?;
    let id = tx.last_insert_rowid();
    if e.source == "till" {
        expense_from_till(&tx, store_id, user_id, e.session_id, id, e.amount)?;
    }
    tx.commit()?;
    Ok(id)
}

// A charge entered as still to pay is paid now, from the safe, the bank or an open till.
pub fn pay_expense(conn: &Connection, store_id: Option<i64>, user_id: Option<i64>, id: i64, e: &ExpenseInput) -> Result<()> {
    use crate::stock::{clean, today};
    if !PAID_FROM.contains(&e.source.as_str()) {
        return user_err("bad_method");
    }
    let tx = conn.unchecked_transaction()?;
    let amount: Option<i64> = tx
        .query_row(
            "UPDATE expense SET source = ?1, reference = COALESCE(?2, reference), paid_date = ?3
             WHERE id = ?4 AND source = 'unpaid' AND cancelled = 0 RETURNING amount",
            params![e.source, clean(&e.reference), today(), id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(amount) = amount else { return user_err("not_found") };
    if e.source == "till" {
        expense_from_till(&tx, store_id, user_id, e.session_id, id, amount)?;
    }
    tx.commit()?;
    Ok(())
}

// A charge typed by mistake is cancelled, never deleted. Some(true): its cash went back into the still open till;
// Some(false): that till is closed, the cash is put back by hand.
pub fn cancel_expense(conn: &Connection, user_id: Option<i64>, id: i64) -> Result<Option<bool>> {
    let tx = conn.unchecked_transaction()?;
    let row: Option<(i64, Option<i64>, String)> = tx
        .query_row(
            "UPDATE expense SET cancelled = 1 WHERE id = ?1 AND cancelled = 0
             RETURNING amount, session_id, COALESCE(NULLIF(label, ''), category)",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((amount, session, what)) = row else { return user_err("not_found") };
    let till_back = match session {
        Some(s) => {
            let open: bool = tx.query_row("SELECT state = 'open' FROM cash_session WHERE id = ?1", [s], |r| r.get(0))?;
            if open {
                tx.execute(
                    "INSERT INTO cash_movement (session_id, date, kind, amount, reason, user_id) VALUES (?1, ?2, 'in', ?3, ?4, ?5)",
                    params![s, now(), amount, expense_reason(&tx, true, &what, id)?, user_id],
                )?;
            }
            Some(open)
        }
        None => None,
    };
    tx.commit()?;
    Ok(till_back)
}

// The charges of a period (by the day they belong to), with the total by month and by category.
pub fn list_expenses(conn: &Connection, f: &Filter) -> Result<Value> {
    let p = f.params()?;
    let list = crate::stock::rows(
        conn,
        "SELECT e.id, e.date, e.category, e.label, e.amount, e.source, e.reference, e.paid_date, e.cancelled, e.created,
                u.name AS user_name, st.name AS store_name, r.name AS till
         FROM expense e LEFT JOIN app_user u ON u.id = e.user_id LEFT JOIN store st ON st.id = e.store_id
         LEFT JOIN cash_session cs ON cs.id = e.session_id LEFT JOIN register r ON r.id = cs.register_id
         WHERE e.date >= ?1 AND e.date < ?2 AND (?3 IS NULL OR e.store_id = ?3)
         ORDER BY e.date DESC, e.id DESC LIMIT 1000",
        params![p[0], p[1], p[2]],
    )?;
    let months = crate::stock::rows(
        conn,
        "SELECT substr(date, 1, 7) AS month, SUM(amount) AS total, SUM(CASE WHEN source = 'unpaid' THEN amount ELSE 0 END) AS unpaid
         FROM expense WHERE cancelled = 0 AND date >= ?1 AND date < ?2 AND (?3 IS NULL OR store_id = ?3)
         GROUP BY 1 ORDER BY 1 DESC",
        params![p[0], p[1], p[2]],
    )?;
    let by_category = expenses_by_category(conn, f)?;
    let total: i64 = by_category.iter().map(|(_, v)| v).sum();
    Ok(json!({
        "expenses": list, "months": months, "total": total,
        "by_category": by_category.iter().map(|(c, a)| json!({ "category": c, "amount": a })).collect::<Vec<_>>(),
        "unpaid": unpaid_expenses(conn, f.store_id)?,
    }))
}

fn expenses_by_category(conn: &Connection, f: &Filter) -> Result<Vec<(String, i64)>> {
    let p = f.params()?;
    let mut stmt = conn.prepare_cached(
        "SELECT category, SUM(amount) FROM expense
         WHERE cancelled = 0 AND date >= ?1 AND date < ?2 AND (?3 IS NULL OR store_id = ?3) GROUP BY 1 ORDER BY 2 DESC",
    )?;
    let rows = stmt.query_map(params![p[0], p[1], p[2]], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

// Charges entered but not paid yet: short-term debts (zakat).
pub fn unpaid_expenses(conn: &Connection, store_id: Option<i64>) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(amount), 0) FROM expense WHERE cancelled = 0 AND source = 'unpaid' AND (?1 IS NULL OR store_id = ?1)",
        [store_id],
        |r| r.get(0),
    )?)
}

fn expenses_by_period(conn: &Connection, f: &Filter, group: Group) -> Result<BTreeMap<String, i64>> {
    let p = f.params()?;
    let len = if group == Group::Month { 7 } else { 10 };
    let mut stmt = conn.prepare(&format!(
        "SELECT substr(date, 1, {len}), SUM(amount) FROM expense
         WHERE cancelled = 0 AND date >= ?1 AND date < ?2 AND (?3 IS NULL OR store_id = ?3) GROUP BY 1"
    ))?;
    let rows = stmt.query_map(params![p[0], p[1], p[2]], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn expenses_run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Value> {
    let edit = |args: &Value| require(conn, ctx, "expenses.edit", args);
    Ok(match cmd {
        "expense_list" => {
            crate::auth::require_any(ctx, &["expenses.view", "expenses.edit"])?;
            list_expenses(conn, &arg::<Filter>(args, "filter")?)?
        }
        "expense_add" => {
            edit(args)?;
            let e: ExpenseInput = arg(args, "expense")?;
            if e.source == "till" {
                require(conn, ctx, "cash.movement", args)?;
            }
            let id = add_expense(conn, ctx.store_id, Some(ctx.user_id), &e)?;
            ctx.audit(conn, "expense.add", id, json!({ "category": e.category, "amount": e.amount, "source": e.source, "session_id": e.session_id }))?;
            json!(id)
        }
        "expense_pay" => {
            edit(args)?;
            let id: i64 = arg(args, "id")?;
            let e: ExpenseInput = arg(args, "payment")?;
            if e.source == "till" {
                require(conn, ctx, "cash.movement", args)?;
            }
            pay_expense(conn, ctx.store_id, Some(ctx.user_id), id, &e)?;
            ctx.audit(conn, "expense.pay", id, json!({ "source": e.source, "session_id": e.session_id }))?;
            Value::Null
        }
        "expense_cancel" => {
            edit(args)?;
            let id: i64 = arg(args, "id")?;
            let till_back = cancel_expense(conn, Some(ctx.user_id), id)?;
            ctx.audit(conn, "expense.cancel", id, json!({ "till_back": till_back }))?;
            json!({ "till_back": till_back })
        }
        _ => return user_err(format!("unknown_command {cmd}")),
    })
}

// ---------- commands ----------

// ---------- losses ----------

// Goods lost (stock moves of a loss reason, see stock::LOSS_REASONS) at cost, by reason, department, article and
// month, next to the net sales of the same scope: "% of sales" = loss at cost / net sales TTC.
fn losses(conn: &Connection, f: &Filter) -> Result<Value> {
    let f = Filter { register_id: None, user_id: None, ..f.clone() };
    let p = f.params()?;
    let reasons = crate::stock::LOSS_REASONS.iter().map(|r| format!("'{r}'")).collect::<Vec<_>>().join(", ");
    let mut stmt = conn.prepare(&format!(
        "SELECT m.product_id, m.reason, substr(m.date, 1, 7), SUM(-m.qty), SUM(-m.qty * COALESCE(m.unit_cost, p.cost_price)), COUNT(*)
         FROM stock_move m JOIN location l ON l.id = m.location_id JOIN product p ON p.id = m.product_id
         WHERE l.kind = 'internal' AND m.date >= ?1 AND m.date < ?2 AND (?3 IS NULL OR l.store_id = ?3) AND m.reason IN ({reasons})
         GROUP BY 1, 2, 3"
    ))?;
    let moves: Vec<(i64, String, String, f64, f64, i64)> = stmt
        .query_map(params_from_iter(p.iter().take(3)), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let sold = product_stats(conn, &f)?;
    let sales_of: HashMap<i64, i64> = sold.iter().map(|r| (r.product_id, r.net_ttc)).collect();
    let mut by_product: HashMap<i64, (f64, f64, BTreeMap<String, f64>)> = HashMap::new();
    let mut by_reason: BTreeMap<String, (f64, i64)> = BTreeMap::new();
    let mut by_month: BTreeMap<String, f64> = BTreeMap::new();
    for (product, reason, month, qty, value, n) in &moves {
        let e = by_product.entry(*product).or_default();
        e.0 += qty;
        e.1 += value;
        *e.2.entry(reason.clone()).or_default() += value;
        let r = by_reason.entry(reason.clone()).or_default();
        r.0 += value;
        r.1 += n;
        *by_month.entry(month.clone()).or_default() += value;
    }
    // Articles named like the products report (root category), with their own sales.
    let mut names: HashMap<i64, ProductRow> = HashMap::new();
    for id in by_product.keys() {
        names.insert(*id, ProductRow { product_id: *id, ..Default::default() });
    }
    let named = finish_products(conn, names)?;
    let mut products = vec![];
    let mut categories: BTreeMap<Option<i64>, (Option<String>, Option<String>, f64)> = BTreeMap::new();
    for r in &named {
        let (qty, value, reasons) = &by_product[&r.product_id];
        let uom: Option<String> = conn
            .query_row("SELECT t.uom FROM product p JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1", [r.product_id], |x| x.get(0))
            .optional()?;
        products.push(json!({
            "product_id": r.product_id, "name": r.name, "name_ar": r.name_ar, "category": r.category, "category_ar": r.category_ar,
            "uom": uom, "qty": qty, "value": value.round() as i64, "sales": sales_of.get(&r.product_id).copied().unwrap_or(0),
            "reasons": reasons.iter().map(|(k, v)| (k.clone(), json!(v.round() as i64))).collect::<serde_json::Map<_, _>>(),
        }));
        let c = categories.entry(r.category_id).or_insert((r.category.clone(), r.category_ar.clone(), 0.0));
        c.2 += value;
    }
    products.sort_by_key(|v| -v["value"].as_i64().unwrap_or(0));
    let mut cat_sales: HashMap<Option<i64>, i64> = HashMap::new();
    for c in category_stats(&sold) {
        cat_sales.insert(c.category_id, c.net_ttc);
    }
    let mut cats: Vec<Value> = categories
        .into_iter()
        .map(|(id, (name, name_ar, v))| json!({ "category_id": id, "name": name, "name_ar": name_ar, "value": v.round() as i64,
                                                "sales": cat_sales.get(&id).copied().unwrap_or(0) }))
        .collect();
    cats.sort_by_key(|v| -v["value"].as_i64().unwrap_or(0));
    let months_sales = summaries(conn, &f, Group::Month)?;
    let mut months: Vec<String> = by_month.keys().cloned().chain(months_sales.keys().cloned()).collect();
    months.sort();
    months.dedup();
    let sales = summary(conn, &f)?.net_ttc;
    let total: f64 = by_reason.values().map(|r| r.0).sum();
    Ok(json!({
        "total": total.round() as i64,
        "sales": sales,
        "by_reason": by_reason.iter().map(|(k, (v, n))| json!({ "reason": k, "value": v.round() as i64, "moves": n })).collect::<Vec<_>>(),
        "by_category": cats,
        "by_product": products,
        "by_month": months.iter().map(|m| json!({ "month": m, "value": by_month.get(m).copied().unwrap_or(0.0).round() as i64,
                                                  "sales": months_sales.get(m).map_or(0, |s| s.net_ttc) })).collect::<Vec<_>>(),
        "company": company(conn)?,
        "scope": scope(conn, &f)?,
    }))
}

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    if cmd.starts_with("expense_") {
        return Some(expenses_run(conn, ctx, cmd, args));
    }
    if !cmd.starts_with("rep_") {
        return None;
    }
    Some(run(conn, ctx, cmd, args))
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Value> {
    // Without the sales reports, "see the report of his register" opens only his own Z reports.
    let own = matches!(cmd, "rep_z_list" | "rep_z") && !ctx.can("report.sales") && ctx.can("report.own_register");
    if !own {
        require(conn, ctx, if cmd.starts_with("rep_zakat") { "report.zakat" } else { "report.sales" }, args)?;
    }
    let mine = own.then_some(ctx.user_id);
    let filter = || arg::<Filter>(args, "filter").map(|f| Filter { user_id: mine.or(f.user_id), ..f });
    let granularity = || arg::<Option<String>>(args, "granularity").map(|g| g.unwrap_or_default());
    Ok(match cmd {
        "rep_filters" => filters(conn)?,
        "rep_dashboard" => dashboard(conn, &filter()?)?,
        "rep_journal" => journal(conn, &filter()?, &granularity()?)?,
        "rep_tickets" => tickets(conn, &filter()?)?,
        "rep_ticket" => crate::till::sale_ticket(conn, arg(args, "id")?)?,
        "rep_z_list" => z_list(conn, &filter()?)?,
        "rep_z" => json!({ "report": z_get(conn, arg(args, "number")?, mine)?, "company": company(conn)? }),
        "rep_daily" => daily(conn, &arg::<String>(args, "day")?, arg(args, "store_id")?)?,
        "rep_income" => income(conn, &filter()?, &granularity()?)?,
        "rep_vat" => vat_months(conn, &filter()?)?,
        "rep_products" => {
            let f = filter()?;
            let products = product_stats(conn, &f)?;
            json!({ "categories": category_stats(&products), "products": products, "company": company(conn)?, "scope": scope(conn, &f)? })
        }
        "rep_losses" => losses(conn, &filter()?)?,
        "rep_slow_movers" => slow_movers(conn, arg(args, "days")?, arg(args, "store_id")?)?,
        "rep_zakat_prefill" => zakat_prefill(conn)?,
        "rep_zakat_preview" => json!(zakat_compute(&arg::<ZakatInput>(args, "input")?)?),
        "rep_zakat_save" => json!(zakat_save(conn, ctx, &arg::<ZakatInput>(args, "input")?)?),
        "rep_zakat_list" => zakat_list(conn)?,
        "rep_zakat_get" => zakat_get(conn, arg(args, "id")?)?,
        _ => return user_err(format!("unknown_command {cmd}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{session, setup, SetupInput};
    use crate::till::{close_session, create_sale, open_session, refund, Count, LineIn, PaymentIn, RefundIn, RefundLine, SaleIn};

    struct T {
        conn: Connection,
        admin: Ctx,
        milk: i64,   // 65 DA, TVA 9, cost 52 DA
        coffee: i64, // 420 DA, TVA 19, cost 336 DA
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
        let admin = session(&conn, out["token"].as_str().unwrap()).unwrap();
        crate::db::seed_demo(&conn, Some(1)).unwrap();
        let id = |code: &str| conn.query_row("SELECT product_id FROM product_barcode WHERE code = ?1", [code], |r| r.get(0)).unwrap();
        let (milk, coffee) = (id("6130000000011"), id("6130000000059"));
        T { conn, admin, milk, coffee }
    }

    fn line(product_id: i64, qty: f64) -> LineIn {
        LineIn { product_id, qty, label_total: None, label: None, price: None, discount: 0 }
    }

    fn pay(method: &str, amount: i64) -> PaymentIn {
        PaymentIn { method: method.into(), amount, tendered: None }
    }

    fn today() -> Filter {
        let d = ymd(chrono::Local::now().date_naive());
        Filter { from: d.clone(), to: d, ..Default::default() }
    }

    // Coffee + 2 milks with a 55 DA ticket discount paid by card; 1 coffee in cash (stamp duty); 1 milk refunded.
    fn day_of_sales(t: &T) {
        let reg: i64 = t.conn.query_row("SELECT id FROM register", [], |r| r.get(0)).unwrap();
        open_session(&t.conn, &t.admin, reg, &[Count { denomination: 100_000, count: 1 }]).unwrap();
        create_sale(&t.conn, &t.admin, &SaleIn {
            uid: "a".into(), lines: vec![line(t.coffee, 1.0), line(t.milk, 2.0)], customer_id: None,
            discount: 5_500, payments: vec![pay("card", 49_500)],
        }, &Value::Null)
        .unwrap();
        create_sale(&t.conn, &t.admin, &SaleIn {
            uid: "b".into(), lines: vec![line(t.coffee, 1.0)], customer_id: None, discount: 0, payments: vec![pay("cash", 0)],
        }, &Value::Null)
        .unwrap();
        let milk_line: i64 = t
            .conn
            .query_row("SELECT id FROM sale_line WHERE sale_id = 1 AND product_id = ?1", [t.milk], |r| r.get(0))
            .unwrap();
        refund(&t.conn, &t.admin, &RefundIn { uid: "r".into(), origin_id: 1, lines: vec![RefundLine { line_id: milk_line, qty: 1.0 }] }, &Value::Null)
            .unwrap();
    }

    #[test]
    fn a_cashier_opens_only_his_own_z_reports() {
        let t = fresh();
        day_of_sales(&t);
        close_session(&t.conn, &t.admin, &[Count { denomination: 100, count: 1_000 + 425 - 58 }], &Value::Null).unwrap();
        let role: i64 = t.conn.query_row("SELECT id FROM role WHERE code = 'cashier'", [], |r| r.get(0)).unwrap();
        let id = crate::auth::save_user(&t.conn, &t.admin, &crate::auth::UserInput {
            id: None, name: "Karim".into(), login: None, password: None, pin: Some("1111".into()), badge: None,
            role_id: role, active: true, store_ids: vec![1],
        })
        .unwrap();
        let karim = session(&t.conn, crate::auth::login_pin(&t.conn, id, "1111").unwrap()["token"].as_str().unwrap()).unwrap();
        let reg: i64 = t.conn.query_row("SELECT id FROM register", [], |r| r.get(0)).unwrap();
        open_session(&t.conn, &karim, reg, &[]).unwrap();
        close_session(&t.conn, &karim, &[], &Value::Null).unwrap();
        let filter = json!({ "filter": { "from": today().from, "to": today().to } });
        let run = |ctx: &Ctx, cmd: &str, args: Value| dispatch(&t.conn, ctx, cmd, &args).unwrap();
        let numbers = |ctx: &Ctx| -> Vec<i64> {
            run(ctx, "rep_z_list", filter.clone()).unwrap().as_array().unwrap().iter().map(|z| z["number"].as_i64().unwrap()).collect()
        };
        assert_eq!(numbers(&t.admin), vec![2, 1]);
        assert_eq!(numbers(&karim), vec![2], "his own Z only, whatever the filter asks");
        assert!(run(&karim, "rep_z", json!({ "number": 2 })).is_ok());
        assert!(matches!(run(&karim, "rep_z", json!({ "number": 1 })), Err(Error::User(c)) if c == "not_found"));
        assert!(matches!(run(&karim, "rep_dashboard", filter.clone()), Err(Error::User(c)) if c == "forbidden"));
    }

    #[test]
    fn income_statement_adds_up() {
        let t = fresh();
        day_of_sales(&t);
        let s = summary(&t.conn, &today()).unwrap();
        // Ticket a: 420 + 130 = 550, discount 55 -> 495. Ticket b: 420 + stamp duty 5 (minimum).
        assert_eq!((s.tickets, s.refunds_count), (2, 1));
        assert_eq!(s.gross, 97_000);
        assert_eq!(s.gross - s.promotions - s.discounts, s.sales_ttc);
        assert_eq!(s.discounts, 5_500);
        assert_eq!(s.sales_ttc, 91_500);
        // One milk of ticket a, after its share of the discount: 65 - 6.50.
        assert_eq!(s.refunds, 5_850);
        assert_eq!(s.net_ttc, 91_500 - 5_850);
        assert_eq!(s.stamp_duty, 500);
        assert_eq!(s.collected, s.net_ttc + s.stamp_duty);
        let rates: Vec<(i64, i64)> = s.tva.iter().map(|r| (r.rate, r.total)).collect();
        assert_eq!(rates, vec![(9, 11_700 - 5_850), (19, 37_800 + 42_000)]);
        assert_eq!(s.tva_total, tva_of(5_850, 9) + tva_of(79_800, 19));
        assert_eq!(s.ht, s.net_ttc - s.tva_total);
        // Cost: 2 coffees + 2 milks sold, 1 milk back.
        assert_eq!(s.cogs, 2 * 33_600 + 5_200);
        assert_eq!(s.margin, s.ht - s.cogs);
        assert_eq!(s.payments["card"], 49_500);
        assert_eq!(s.payments["cash"], 42_500 - 5_850);
        assert_eq!(s.sales_payments["cash"], 42_500);
        let paid: i64 = s.sales_payments.values().sum();
        assert_eq!(paid - s.refunds, s.collected);
    }

    #[test]
    fn product_margins_and_categories() {
        let t = fresh();
        day_of_sales(&t);
        let rows = product_stats(&t.conn, &today()).unwrap();
        let coffee = rows.iter().find(|r| r.product_id == t.coffee).unwrap();
        assert_eq!(coffee.qty, 2.0);
        assert_eq!(coffee.net_ttc, 37_800 + 42_000);
        assert_eq!(coffee.cost, 67_200);
        assert_eq!(coffee.margin, coffee.ht - 67_200);
        let milk = rows.iter().find(|r| r.product_id == t.milk).unwrap();
        assert_eq!(milk.qty, 1.0);
        assert_eq!(milk.net_ttc, 5_850);
        assert_eq!(rows[0].product_id, t.coffee);
        let total: i64 = rows.iter().map(|r| r.margin).sum();
        let cats = category_stats(&rows);
        assert_eq!(cats.len(), 1);
        assert_eq!(cats[0].margin, total);
        // Product HT is rounded per line: within a centime per line of the statement.
        let s = summary(&t.conn, &today()).unwrap();
        assert!((total - s.margin).abs() <= 3);
    }

    #[test]
    fn daily_report_and_z_by_register() {
        let t = fresh();
        day_of_sales(&t);
        close_session(&t.conn, &t.admin, &[Count { denomination: 100, count: 1_000 + 425 - 58 }], &Value::Null).unwrap();
        let d = daily(&t.conn, &today().from, None).unwrap();
        assert_eq!(d["registers"].as_array().unwrap().len(), 1);
        assert_eq!(d["total"]["net_ttc"], 91_500 - 5_850);
        assert_eq!(d["registers"][0]["summary"]["collected"], d["total"]["collected"]);
        let z = z_list(&t.conn, &today()).unwrap();
        assert_eq!(z.as_array().unwrap().len(), 1);
        assert_eq!(z[0]["net_total"], d["total"]["collected"]);
    }

    #[test]
    fn dashboard_compares_and_fills_days() {
        let t = fresh();
        day_of_sales(&t);
        let v = dashboard(&t.conn, &today()).unwrap();
        assert_eq!(v["series"].as_array().unwrap().len(), 30);
        assert_eq!(v["hours"].as_array().unwrap().len(), 24);
        assert_eq!(v["previous"]["net_ttc"], 0);
        assert!(v["last_week"].is_object());
        assert_eq!(v["top_products"][0]["product_id"], t.coffee);
        assert_eq!(v["open_tills"].as_array().unwrap().len(), 1);
        // Float 1 000 DA + cash 425 DA - refund 58,50 DA.
        assert_eq!(v["expected_cash"], 100_000 + 42_500 - 5_850);
        let bad = Filter { from: "2026-12-10".into(), to: "2026-12-01".into(), ..Default::default() };
        assert!(matches!(dashboard(&t.conn, &bad), Err(Error::User(c)) if c == "bad_period"));
    }

    #[test]
    fn journal_groups_by_hour_register_and_cashier_with_one_total() {
        let t = fresh();
        day_of_sales(&t);
        let whole = summary(&t.conn, &today()).unwrap();
        for g in ["hour", "register", "cashier", "day", "month"] {
            let j = journal(&t.conn, &today(), g).unwrap();
            let rows = j["rows"].as_array().unwrap();
            assert_eq!(rows.len(), 1, "{g}");
            assert_eq!(rows[0]["summary"]["collected"], whole.collected, "{g}");
            assert_eq!(j["total"]["tva_total"], whole.tva_total, "{g}");
        }
        let by_cashier = journal(&t.conn, &today(), "cashier").unwrap();
        assert_eq!(by_cashier["rows"][0]["period"], t.admin.user_id.to_string());
        assert_eq!(by_cashier["rows"][0]["label"], "Admin");
        let by_register = journal(&t.conn, &today(), "register").unwrap();
        assert!(by_register["rows"][0]["label"].is_string());
    }

    #[test]
    fn dashboard_single_pass_matches_separate_reports() {
        let t = fresh();
        day_of_sales(&t);
        let v = dashboard(&t.conn, &today()).unwrap();
        let s = summary(&t.conn, &today()).unwrap();
        assert_eq!(v["current"]["margin"], s.margin);
        assert_eq!(v["current"]["tva_total"], s.tva_total);
        let products = product_stats(&t.conn, &today()).unwrap();
        assert_eq!(v["top_products"][0]["net_ttc"], products[0].net_ttc);
        let hours: i64 = v["hours"].as_array().unwrap().iter().map(|h| h["net"].as_i64().unwrap()).sum();
        assert_eq!(hours, s.net_ttc);
    }

    #[test]
    fn monthly_vat_collected_minus_deductible_with_credit_carried() {
        let t = fresh();
        day_of_sales(&t);
        let month = &today().from[..7];
        let m = |n: i64| -> String {
            let d = NaiveDate::parse_from_str(&format!("{month}-15"), "%Y-%m-%d").unwrap();
            ymd(d.checked_sub_months(chrono::Months::new(n as u32)).unwrap())
        };
        // A supplier invoice last month with more VAT than the sales: a credit carried to this month.
        t.conn.execute("INSERT INTO receipt (store_id, date, invoice_date, state, total) VALUES (1, ?1, ?1, 'done', 0)", [m(1)]).unwrap();
        let rid = t.conn.last_insert_rowid();
        t.conn.execute("INSERT INTO receipt_tax (receipt_id, rate, base, tva) VALUES (?1, 19, 100000, 19000)", [rid]).unwrap();
        t.conn.execute("INSERT INTO receipt (store_id, date, state, total) VALUES (1, ?1, 'cancelled', 0)", [m(0)]).unwrap();
        let cancelled = t.conn.last_insert_rowid();
        t.conn.execute("INSERT INTO receipt_tax (receipt_id, rate, base, tva) VALUES (?1, 19, 999999, 99999)", [cancelled]).unwrap();
        let f = Filter { from: format!("{}-01", &m(1)[..7]), to: today().to, ..Default::default() };
        let v = vat_months(&t.conn, &f).unwrap();
        let months = v["months"].as_array().unwrap();
        assert_eq!(months.len(), 2);
        assert_eq!(months[0]["collected"], 0);
        assert_eq!(months[0]["deductible_total"], 19_000);
        assert_eq!((months[0]["due"].as_i64(), months[0]["credit"].as_i64()), (Some(0), Some(19_000)));
        let collected = summary(&t.conn, &today()).unwrap().tva_total;
        assert_eq!(months[1]["collected"], collected);
        assert_eq!(months[1]["previous_credit"], 19_000);
        assert_eq!(months[1]["due"], (collected - 19_000).max(0));
    }

    #[test]
    fn expenses_from_a_till_or_unpaid_lower_the_result_and_count_in_zakat() {
        let t = fresh();
        day_of_sales(&t);
        let (c, store) = (&t.conn, t.admin.store_id);
        let session: i64 = c.query_row("SELECT id FROM cash_session WHERE state = 'open'", [], |r| r.get(0)).unwrap();
        let drawer = || crate::purchase::cash_sources(c, 1).unwrap()[0]["cash"].as_i64().unwrap();
        let before = drawer();
        let input = |category: &str, amount: i64, source: &str| ExpenseInput {
            category: category.into(), amount, source: source.into(), session_id: (source == "till").then_some(session), ..Default::default()
        };
        let code = |r: Result<i64>| match r { Err(Error::User(c)) => c, other => panic!("{other:?}") };
        assert_eq!(code(add_expense(c, store, None, &input("rent", 0, "safe"))), "bad_amount");
        assert_eq!(code(add_expense(c, store, None, &input("party", 100, "safe"))), "bad_category");
        assert_eq!(code(add_expense(c, store, None, &input("transport", before + 1, "till"))), "not_enough_cash");
        assert_eq!(code(add_expense(c, store, None, &ExpenseInput { date: Some("2020-01-01".into()), ..input("transport", 100, "till") })),
                   "till_today");

        let taxi = add_expense(c, store, None, &input("transport", 20_000, "till")).unwrap();
        assert_eq!(drawer(), before - 20_000, "the cash left the till");
        add_expense(c, store, None, &input("rent", 3_000_000, "bank")).unwrap();
        let power = add_expense(c, store, None, &input("electricity", 450_000, "unpaid")).unwrap();
        assert_eq!(drawer(), before - 20_000);

        let st = income(c, &today(), "day").unwrap();
        assert_eq!(st["expenses"], 20_000 + 3_000_000 + 450_000);
        assert_eq!(st["result"].as_i64().unwrap(), st["total"]["margin"].as_i64().unwrap() - 3_470_000);
        assert_eq!(st["rows"][0]["expenses"], 3_470_000);
        assert_eq!(st["expenses_by_category"][0]["category"], "rent");
        // One till's statement: the charges of the shop are not its own.
        let reg: i64 = c.query_row("SELECT id FROM register", [], |r| r.get(0)).unwrap();
        let one_till = income(c, &Filter { register_id: Some(reg), ..today() }, "day").unwrap();
        assert_eq!((one_till["expenses"].as_i64(), one_till["with_expenses"].as_bool()), (Some(0), Some(false)));

        // Unpaid charges are short-term debts of the zakat until they are paid.
        assert_eq!(zakat_prefill(c).unwrap()["other_debts"], 450_000);
        pay_expense(c, store, None, power, &ExpenseInput { source: "safe".into(), ..Default::default() }).unwrap();
        assert_eq!(zakat_prefill(c).unwrap()["other_debts"], 0);
        assert!(pay_expense(c, store, None, power, &ExpenseInput { source: "safe".into(), ..Default::default() }).is_err(), "paid once");

        // Cancelled while the till is open: the cash goes back in; the month total drops.
        assert_eq!(cancel_expense(c, None, taxi).unwrap(), Some(true));
        assert_eq!(drawer(), before);
        let list = list_expenses(c, &today()).unwrap();
        assert_eq!(list["total"], 3_450_000);
        assert_eq!(list["months"][0]["total"], 3_450_000);
        assert_eq!(list["expenses"].as_array().unwrap().len(), 3);
        assert!(cancel_expense(c, None, taxi).is_err());
    }

    #[test]
    fn zakat_cash_is_what_the_open_till_holds() {
        let t = fresh();
        day_of_sales(&t);
        // The till is open: float 1 000 DA + cash sale 425 DA - cash refund 58,50 DA.
        assert_eq!(drawer_cash(&t.conn).unwrap(), 100_000 + 42_500 - 5_850);
        close_session(&t.conn, &t.admin, &[Count { denomination: 100, count: 1_000 + 425 - 58 }], &Value::Null).unwrap();
        assert_eq!(drawer_cash(&t.conn).unwrap(), 136_700);
        let p = zakat_prefill(&t.conn).unwrap();
        assert_eq!(p["cash"], 136_700);
        assert!(p["stock_value_sale"].as_i64().unwrap() > 0);
    }

    fn zakat(gold: i64, stock: i64, cash: i64, debts: i64) -> ZakatInput {
        ZakatInput { date: "2026-12-11".into(), gold_price: gold, stock_value: stock, cash, supplier_debts: debts, ..Default::default() }
    }

    #[test]
    fn zakat_nissab_and_rate() {
        // Gold at 20 000 DA/g: nissab 1 700 000 DA.
        let r = zakat_compute(&zakat(2_000_000, 150_000_000, 30_000_000, 20_000_000)).unwrap();
        assert_eq!(r.nissab, 170_000_000);
        assert_eq!((r.assets, r.debts, r.net), (180_000_000, 20_000_000, 160_000_000));
        assert!(!r.reached);
        assert_eq!(r.due, 0);
        let r = zakat_compute(&zakat(2_000_000, 150_000_000, 30_000_000, 10_000_000)).unwrap();
        assert!(r.reached);
        assert_eq!(r.due, 4_250_000); // 2.5 % of 1 700 000 DA = 42 500 DA
        let r = zakat_compute(&zakat(2_000_000, 300_000_000, 1_001, 0)).unwrap();
        assert_eq!(r.due, (300_001_001 * 25 + 500) / 1000);
        assert!(matches!(zakat_compute(&zakat(0, 1, 1, 0)), Err(Error::User(c)) if c == "gold_price_required"));
        assert!(matches!(zakat_compute(&zakat(1, -1, 1, 0)), Err(Error::User(c)) if c == "amount_negative"));
    }

    #[test]
    fn zakat_saved_with_history_and_admin_only() {
        let t = fresh();
        let id = zakat_save(&t.conn, &t.admin, &zakat(2_000_000, 300_000_000, 0, 0)).unwrap();
        let row = zakat_get(&t.conn, id).unwrap();
        assert_eq!(row["due"], 7_500_000);
        assert_eq!(row["company"]["name"], "Test");
        assert_eq!(zakat_list(&t.conn).unwrap().as_array().unwrap().len(), 1);
        let manager: i64 = t.conn.query_row("SELECT id FROM role WHERE code = 'manager'", [], |r| r.get(0)).unwrap();
        let v: String = t
            .conn
            .query_row("SELECT value FROM role_permission WHERE role_id = ?1 AND action = 'report.zakat'", [manager], |r| r.get(0))
            .unwrap();
        assert_eq!(v, "no");
        assert!(t.admin.can("report.zakat"));
    }
    #[test]
    fn losses_by_reason_category_and_share_of_sales() {
        let t = fresh();
        day_of_sales(&t);
        let cost = |id: i64| -> i64 { t.conn.query_row("SELECT cost_price FROM product WHERE id = ?1", [id], |r| r.get(0)).unwrap() };
        let (milk_cost, coffee_cost) = (cost(t.milk), cost(t.coffee));
        crate::stock::adjust(&t.conn, 1, None, t.milk, 2.0, "expired", None).unwrap();
        crate::stock::adjust(&t.conn, 1, None, t.coffee, 1.0, "tester", None).unwrap();
        crate::stock::adjust(&t.conn, 1, None, t.coffee, 1.0, "waste", None).unwrap();
        // A correction is not a loss.
        crate::stock::adjust(&t.conn, 1, None, t.coffee, -3.0, "correction", None).unwrap();
        let r = losses(&t.conn, &today()).unwrap();
        assert_eq!(r["total"].as_i64(), Some(2 * milk_cost + 2 * coffee_cost));
        let reasons: Vec<&str> = r["by_reason"].as_array().unwrap().iter().map(|v| v["reason"].as_str().unwrap()).collect();
        assert_eq!(reasons, ["expired", "tester", "waste"]);
        assert_eq!(r["sales"].as_i64(), Some(summary(&t.conn, &today()).unwrap().net_ttc));
        let coffee = r["by_product"].as_array().unwrap().iter().find(|v| v["product_id"] == t.coffee).unwrap();
        assert_eq!((coffee["value"].as_i64(), coffee["reasons"]["tester"].as_i64()), (Some(2 * coffee_cost), Some(coffee_cost)));
        assert!(coffee["sales"].as_i64().unwrap() > 0);
        let month = &r["by_month"][0];
        assert_eq!((month["value"].as_i64(), month["sales"].as_i64()), (r["total"].as_i64(), r["sales"].as_i64()));
        let cats: i64 = r["by_category"].as_array().unwrap().iter().map(|c| c["value"].as_i64().unwrap()).sum();
        assert_eq!(cats, r["total"].as_i64().unwrap());
        let other_day = Filter { from: "2020-01-01".into(), to: "2020-01-31".into(), ..Default::default() };
        assert_eq!(losses(&t.conn, &other_day).unwrap()["total"].as_i64(), Some(0));
    }
}
