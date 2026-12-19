// Phase 3: till. Cash sessions, sales with several payments, stamp duty, refunds, X and Z reports.
use crate::api::arg;
use crate::auth::{require, require_any, Ctx};
use crate::db::{now, user_err, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

// Amounts in centimes. Stamp duty: free up to `free_up_to`, then `rate_n` per started `step`,
// the bracket being chosen by the whole cash amount (limit_1, limit_2, above), never below `min`.
pub const MIGRATION: &str = r#"
INSERT OR IGNORE INTO setting (key, value) VALUES
    ('stamp_duty_free_up_to', '30000'),
    ('stamp_duty_step', '10000'),
    ('stamp_duty_limit_1', '3000000'),
    ('stamp_duty_rate_1', '100'),
    ('stamp_duty_limit_2', '10000000'),
    ('stamp_duty_rate_2', '150'),
    ('stamp_duty_rate_3', '200'),
    ('stamp_duty_min', '500'),
    ('points_value', '100'),
    ('cash_denominations', '200000,100000,50000,20000,10000,5000,2000,1000,500');

-- Manager approvals given while a ticket is open (discount, price, credit over limit), used by the sale.
CREATE TABLE sale_grant (
    uid         TEXT NOT NULL,
    action      TEXT NOT NULL,
    user_id     INTEGER NOT NULL REFERENCES app_user(id),
    approved_by INTEGER REFERENCES app_user(id),
    created     TEXT NOT NULL,
    PRIMARY KEY (uid, action)
);

-- Customer credit paid in cash at the till: the money is in the drawer.
CREATE TABLE cash_customer_payment (
    id          INTEGER PRIMARY KEY,
    session_id  INTEGER NOT NULL REFERENCES cash_session(id),
    customer_id INTEGER NOT NULL REFERENCES customer(id),
    date        TEXT NOT NULL,
    amount      INTEGER NOT NULL CHECK (amount > 0),
    user_id     INTEGER REFERENCES app_user(id)
);
CREATE INDEX cash_customer_payment_session_idx ON cash_customer_payment(session_id);
CREATE INDEX cash_movement_session_idx ON cash_movement(session_id);
CREATE INDEX held_ticket_register_idx ON held_ticket(register_id);
CREATE INDEX sale_line_origin_idx ON sale_line(origin_line_id);
"#;

const METHODS: [&str; 7] = ["cash", "card", "edahabia", "baridimob", "credit", "voucher", "points"];

fn setting(conn: &Connection, key: &str) -> Result<i64> {
    let v: Option<String> = conn.prepare_cached("SELECT value FROM setting WHERE key = ?1")?.query_row([key], |r| r.get(0)).optional()?;
    v.and_then(|v| v.trim().parse().ok()).map_or_else(|| user_err(format!("missing_setting {key}")), Ok)
}

pub fn stamp_duty(conn: &Connection, cash: i64) -> Result<i64> {
    if cash <= setting(conn, "stamp_duty_free_up_to")? {
        return Ok(0);
    }
    let step = setting(conn, "stamp_duty_step")?.max(1);
    let rate = if cash <= setting(conn, "stamp_duty_limit_1")? {
        setting(conn, "stamp_duty_rate_1")?
    } else if cash <= setting(conn, "stamp_duty_limit_2")? {
        setting(conn, "stamp_duty_rate_2")?
    } else {
        setting(conn, "stamp_duty_rate_3")?
    };
    Ok(((cash + step - 1) / step * rate).max(setting(conn, "stamp_duty_min")?))
}

// Administration › Till: the stamp duty brackets and the cash gap above which a close needs cash.close_with_gap.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TillSettings {
    pub stamp_free_up_to: i64,
    pub stamp_step: i64,
    pub stamp_limit_1: i64,
    pub stamp_rate_1: i64,
    pub stamp_limit_2: i64,
    pub stamp_rate_2: i64,
    pub stamp_rate_3: i64,
    pub stamp_min: i64,
    pub cash_gap_threshold: i64,
}

const TILL_SETTINGS: [&str; 9] = [
    "stamp_duty_free_up_to", "stamp_duty_step", "stamp_duty_limit_1", "stamp_duty_rate_1", "stamp_duty_limit_2",
    "stamp_duty_rate_2", "stamp_duty_rate_3", "stamp_duty_min", "cash_gap_threshold",
];

impl TillSettings {
    fn values(&self) -> [i64; 9] {
        [self.stamp_free_up_to, self.stamp_step, self.stamp_limit_1, self.stamp_rate_1, self.stamp_limit_2,
         self.stamp_rate_2, self.stamp_rate_3, self.stamp_min, self.cash_gap_threshold]
    }
}

pub fn till_settings(conn: &Connection) -> Result<TillSettings> {
    let v = TILL_SETTINGS.iter().map(|k| setting(conn, k)).collect::<Result<Vec<i64>>>()?;
    Ok(TillSettings {
        stamp_free_up_to: v[0], stamp_step: v[1], stamp_limit_1: v[2], stamp_rate_1: v[3], stamp_limit_2: v[4],
        stamp_rate_2: v[5], stamp_rate_3: v[6], stamp_min: v[7], cash_gap_threshold: v[8],
    })
}

pub fn save_till_settings(conn: &Connection, ctx: &Ctx, s: &TillSettings) -> Result<()> {
    if s.values().iter().any(|v| *v < 0) || s.stamp_step < 1 {
        return user_err("bad_settings");
    }
    if !(s.stamp_free_up_to < s.stamp_limit_1 && s.stamp_limit_1 < s.stamp_limit_2) {
        return user_err("stamp_brackets_order");
    }
    let tx = conn.unchecked_transaction()?;
    for (key, value) in TILL_SETTINGS.iter().zip(s.values()) {
        tx.execute(
            "INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value.to_string()],
        )?;
    }
    ctx.audit(&tx, "till.settings", "", json!(s))?;
    tx.commit()?;
    Ok(())
}

// ---------- cash session ----------

#[derive(Deserialize, Serialize, Clone)]
pub struct Count {
    pub denomination: i64,
    pub count: i64,
}

struct Session {
    id: i64,
    register_id: i64,
    store_id: i64,
}

// The open session of this user in their current store: sales and cash go there.
fn my_session(conn: &Connection, ctx: &Ctx) -> Result<Option<Session>> {
    Ok(conn
        .query_row(
            "SELECT id, register_id, store_id FROM cash_session
             WHERE state = 'open' AND user_id = ?1 AND store_id = ?2",
            params![ctx.user_id, ctx.store_id],
            |r| Ok(Session { id: r.get(0)?, register_id: r.get(1)?, store_id: r.get(2)? }),
        )
        .optional()?)
}

// A session opened on a post is used from that post only. A post bound to the same register takes it over
// (a PC swapped at the same till); any other post is refused, so one register never sells on two posts.
fn current(conn: &Connection, ctx: &Ctx) -> Result<Session> {
    let s = my_session(conn, ctx)?.map_or_else(|| user_err("no_open_session"), Ok)?;
    if let Some(post) = &ctx.device {
        let (on, name): (Option<String>, Option<String>) = conn.query_row(
            "SELECT cs.device_id, d.name FROM cash_session cs LEFT JOIN device d ON d.id = cs.device_id WHERE cs.id = ?1",
            [s.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        match on {
            Some(on) if on != post.id && post.register_id != Some(s.register_id) && name.is_some() => {
                return user_err(format!("session_on_other_post:{}", name.unwrap_or_default()));
            }
            Some(on) if on == post.id => {}
            // A post bound to another register does not sell on this one (close it from here, then open its own).
            _ if post.register_id.is_some_and(|r| r != s.register_id) => {
                let name: String = conn.query_row("SELECT name FROM register WHERE id = ?1", [s.register_id], |r| r.get(0))?;
                return user_err(format!("session_on_other_register:{name}"));
            }
            _ => {
                conn.execute("UPDATE cash_session SET device_id = ?1 WHERE id = ?2", params![post.id, s.id])?;
            }
        }
    }
    Ok(s)
}

// A post bound to a register always opens that one; an office PC or a phone opens none.
fn post_register(ctx: &Ctx, asked: Option<i64>) -> Result<i64> {
    match &ctx.device {
        Some(p) if p.register_id.is_some() => Ok(p.register_id.unwrap_or_default()),
        Some(p) if !p.has_till() => user_err("no_till_on_post"),
        _ => asked.map_or_else(|| user_err("bad_argument register_id"), Ok),
    }
}

// The post a register's open session runs on, for "open on post X".
fn open_on(conn: &Connection, register_id: i64) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT d.name FROM cash_session cs JOIN device d ON d.id = cs.device_id
             WHERE cs.register_id = ?1 AND cs.state = 'open'",
            [register_id],
            |r| r.get(0),
        )
        .optional()?)
}

fn save_counts(conn: &Connection, session_id: i64, moment: &str, counts: &[Count]) -> Result<i64> {
    let mut total = 0;
    for c in counts.iter().filter(|c| c.count != 0) {
        if c.denomination <= 0 || c.count < 0 {
            return user_err("bad_count");
        }
        conn.execute(
            "INSERT INTO cash_count (session_id, moment, denomination, count) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (session_id, moment, denomination) DO UPDATE SET count = count + excluded.count",
            params![session_id, moment, c.denomination, c.count],
        )?;
        total += c.denomination * c.count;
    }
    Ok(total)
}

pub fn open_session(conn: &Connection, ctx: &Ctx, register_id: i64, counts: &[Count]) -> Result<i64> {
    let store_id = crate::stock::session_store(ctx.store_id)?;
    let ok: Option<i64> = conn
        .query_row(
            "SELECT id FROM register WHERE id = ?1 AND store_id = ?2 AND active = 1",
            params![register_id, store_id],
            |r| r.get(0),
        )
        .optional()?;
    if ok.is_none() {
        return user_err("unknown_register");
    }
    if my_session(conn, ctx)?.is_some() {
        return user_err("session_already_open");
    }
    let busy: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM cash_session WHERE register_id = ?1 AND state = 'open')",
        [register_id],
        |r| r.get(0),
    )?;
    if busy {
        return match open_on(conn, register_id)? {
            Some(post) => user_err(format!("register_busy_on:{post}")),
            None => user_err("register_busy"),
        };
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO cash_session (register_id, store_id, user_id, opened, device_id) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![register_id, store_id, ctx.user_id, now(), ctx.device.as_ref().map(|p| &p.id)],
    )?;
    let id = tx.last_insert_rowid();
    let float = save_counts(&tx, id, "open", counts)?;
    tx.execute("UPDATE cash_session SET opening_float = ?1 WHERE id = ?2", params![float, id])?;
    ctx.audit(&tx, "cash.session_open", id, json!({ "register_id": register_id, "opening_float": float }))?;
    tx.commit()?;
    Ok(id)
}

fn header(conn: &Connection, session_id: i64) -> Result<Value> {
    Ok(conn.query_row(
        "SELECT c.name, c.nif, c.rc, c.nis, c.ai, c.address, st.name, st.address, r.name, u.name,
                cs.opened, cs.closed, cs.opening_float
         FROM cash_session cs JOIN store st ON st.id = cs.store_id JOIN register r ON r.id = cs.register_id
         JOIN app_user u ON u.id = cs.user_id LEFT JOIN company c ON c.id = 1
         WHERE cs.id = ?1",
        [session_id],
        |r| {
            Ok(json!({
                "company": r.get::<_, Option<String>>(0)?, "nif": r.get::<_, Option<String>>(1)?,
                "rc": r.get::<_, Option<String>>(2)?, "nis": r.get::<_, Option<String>>(3)?,
                "ai": r.get::<_, Option<String>>(4)?, "company_address": r.get::<_, Option<String>>(5)?,
                "store": r.get::<_, String>(6)?, "store_address": r.get::<_, Option<String>>(7)?,
                "register": r.get::<_, String>(8)?, "cashier": r.get::<_, String>(9)?,
                "opened": r.get::<_, String>(10)?, "closed": r.get::<_, Option<String>>(11)?,
                "opening_float": r.get::<_, i64>(12)?, "session_id": session_id,
            }))
        },
    )?)
}

// Spreads the ticket discount over the lines by amount, then sums the price (TVA included) per rate.
fn by_rate(lines: &[(i64, i64)], discount: i64, into: &mut BTreeMap<i64, i64>) {
    let subtotal: i64 = lines.iter().map(|l| l.1).sum();
    let mut left = discount;
    for (i, (rate, total)) in lines.iter().enumerate() {
        let share = if i + 1 == lines.len() { left } else if subtotal != 0 { discount * total / subtotal } else { 0 };
        left -= share;
        *into.entry(*rate).or_insert(0) += total - share;
    }
}

fn tva_rows(totals: &BTreeMap<i64, i64>) -> Vec<Value> {
    totals
        .iter()
        .map(|(rate, total)| {
            let tva = (*total as f64 * *rate as f64 / (100 + rate) as f64).round() as i64;
            json!({ "rate": rate, "total": total, "base": total - tva, "tva": tva })
        })
        .collect()
}

fn sale_lines_by_rate(conn: &Connection, sale_id: i64) -> Result<Vec<(i64, i64)>> {
    Ok(conn
        .prepare_cached("SELECT tva_rate, total FROM sale_line WHERE sale_id = ?1 ORDER BY id")?
        .query_map([sale_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

fn sum(conn: &Connection, sql: &str, session_id: i64) -> Result<i64> {
    Ok(conn.query_row(sql, [session_id], |r| r.get::<_, Option<i64>>(0))?.unwrap_or(0))
}

fn count_audit(conn: &Connection, action: &str, session_id: i64) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM audit_log WHERE action = ?1 AND target = ?2",
        params![action, session_id.to_string()],
        |r| r.get(0),
    )?)
}

// State of a session, used by the X report (open) and frozen in the Z report (at closing).
fn summary(conn: &Connection, session_id: i64) -> Result<Value> {
    let mut payments = serde_json::Map::new();
    for m in METHODS {
        let amount: i64 = conn.query_row(
            "SELECT COALESCE(SUM(p.amount), 0) FROM sale_payment p JOIN sale s ON s.id = p.sale_id
             WHERE s.session_id = ?1 AND p.method = ?2",
            params![session_id, m],
            |r| r.get(0),
        )?;
        payments.insert(m.into(), json!(amount));
    }
    let cash_sales = payments["cash"].as_i64().unwrap_or(0);
    let mut rates = BTreeMap::new();
    let sales: Vec<(i64, i64)> = conn
        .prepare("SELECT id, discount FROM sale WHERE session_id = ?1")?
        .query_map([session_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, discount) in sales {
        by_rate(&sale_lines_by_rate(conn, id)?, discount, &mut rates);
    }
    let q = |sql: &str| sum(conn, sql, session_id);
    let float = q("SELECT opening_float FROM cash_session WHERE id = ?1")?;
    let cash_in = q("SELECT SUM(amount) FROM cash_movement WHERE session_id = ?1 AND kind = 'in'")?;
    let cash_out = q("SELECT SUM(amount) FROM cash_movement WHERE session_id = ?1 AND kind = 'out'")?;
    let customer_payments = q("SELECT SUM(amount) FROM cash_customer_payment WHERE session_id = ?1")?;
    // Every payment on a notebook taken at this till, by method (cash, card, Edahabia, BaridiMob…).
    let mut by_method = serde_json::Map::new();
    let rows: Vec<(String, i64)> = conn
        .prepare(
            "SELECT COALESCE(method, 'cash'), -SUM(amount) FROM customer_entry
             WHERE session_id = ?1 AND kind = 'payment' GROUP BY 1 ORDER BY 1",
        )?
        .query_map([session_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (m, amount) in rows {
        by_method.insert(m, json!(amount));
    }
    let customer_payments_total: i64 = by_method.values().filter_map(Value::as_i64).sum();
    Ok(json!({
        "tickets": q("SELECT COUNT(*) FROM sale WHERE session_id = ?1 AND kind = 'sale'")?,
        "sales_total": q("SELECT SUM(total) FROM sale WHERE session_id = ?1 AND kind = 'sale'")?,
        "refunds_count": q("SELECT COUNT(*) FROM sale WHERE session_id = ?1 AND kind = 'refund'")?,
        "refunds_total": q("SELECT SUM(total) FROM sale WHERE session_id = ?1 AND kind = 'refund'")?,
        // An exchange is one refund and one sale (counted in both); its sale points to its refund.
        "exchanges": q("SELECT COUNT(*) FROM sale WHERE session_id = ?1 AND kind = 'sale' AND origin_id IS NOT NULL")?,
        "cash_refunds": q("SELECT SUM(p.amount) FROM sale_payment p JOIN sale s ON s.id = p.sale_id
                           WHERE s.session_id = ?1 AND s.kind = 'refund' AND p.method = 'cash'")?,
        "net_total": q("SELECT SUM(total) FROM sale WHERE session_id = ?1")?,
        "stamp_duty": q("SELECT SUM(stamp_duty) FROM sale WHERE session_id = ?1")?,
        // Deposits of reservations deducted when the goods are picked up (paid as "voucher").
        "reservation_deposits": q("SELECT SUM(p.amount) FROM sale_payment p JOIN sale s ON s.id = p.sale_id
                                   WHERE s.session_id = ?1 AND p.method = 'voucher' AND s.uid LIKE 'reservation-%'")?,
        "promotions": q("SELECT SUM(l.promo_discount) FROM sale_line l JOIN sale s ON s.id = l.sale_id WHERE s.session_id = ?1")?,
        "discounts": q("SELECT SUM(discount) FROM sale WHERE session_id = ?1")?
            + q("SELECT SUM(l.discount) FROM sale_line l JOIN sale s ON s.id = l.sale_id WHERE s.session_id = ?1")?,
        "cancellations": count_audit(conn, "pos.cancel_sale", session_id)?,
        "deleted_lines": count_audit(conn, "pos.delete_line", session_id)?,
        "drawer_openings": count_audit(conn, "cash.open_drawer", session_id)?,
        "payments": payments,
        "tva": tva_rows(&rates),
        "opening_float": float,
        "cash_in": cash_in,
        "cash_out": cash_out,
        "customer_payments": customer_payments,
        "customer_payments_by_method": by_method,
        "customer_payments_total": customer_payments_total,
        "expected_cash": float + cash_sales + cash_in + customer_payments - cash_out,
    }))
}

fn merge(mut a: Value, b: Value) -> Value {
    if let (Some(a), Value::Object(b)) = (a.as_object_mut(), b) {
        a.extend(b);
    }
    a
}

// The cashier does not see the expected cash before closing (blind close); a manager does.
pub fn x_report(conn: &Connection, ctx: &Ctx, args: &Value) -> Result<Value> {
    require(conn, ctx, "pos.x_report", args)?;
    let s = current(conn, ctx)?;
    let mut report = merge(header(conn, s.id)?, summary(conn, s.id)?);
    if !ctx.can("report.sales") {
        report.as_object_mut().map(|o| o.remove("expected_cash"));
    }
    ctx.audit(conn, "pos.x_report", s.id, Value::Null)?;
    Ok(report)
}

pub fn close_session(conn: &Connection, ctx: &Ctx, counts: &[Count], args: &Value) -> Result<Value> {
    require_any(ctx, &["pos.session"])?;
    // Closing works from any post: the cashier counts the drawer and types it.
    let s = my_session(conn, ctx)?.map_or_else(|| user_err("no_open_session"), Ok)?;
    close(conn, ctx, s.id, counts, args, None, Value::Null)
}

// A till left open by someone else: the cash counted now closes that session (its Z report keeps
// the first cashier's name) and becomes the float of the new session, so the drawer is counted once.
pub fn take_over_session(conn: &Connection, ctx: &Ctx, register_id: i64, counts: &[Count], args: &Value) -> Result<Value> {
    require_any(ctx, &["pos.session"])?;
    require(conn, ctx, "cash.close_other", args)?;
    let store_id = crate::stock::session_store(ctx.store_id)?;
    if my_session(conn, ctx)?.is_some() {
        return user_err("session_already_open");
    }
    let other: Option<(i64, i64)> = conn
        .query_row(
            "SELECT s.id, s.user_id FROM cash_session s JOIN register r ON r.id = s.register_id
             WHERE s.register_id = ?1 AND s.state = 'open' AND r.store_id = ?2",
            params![register_id, store_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((other_id, other_user)) = other else { return user_err("register_not_busy") };
    if other_user == ctx.user_id {
        return user_err("session_already_open");
    }
    // A till still in use (not a forgotten one) is only taken over with a manager's approval.
    let (in_use, last) = in_use(conn, other_id)?;
    let approver = if in_use { require(conn, ctx, "cash.take_over_active", args)? } else { None };
    let me = user_name(conn, ctx.user_id)?;
    let z = close(conn, ctx, other_id, counts, args, approver, json!({ "closed_by": me, "taken_in_use": in_use }))?;
    ctx.audit(conn, "cash.session_takeover", other_id, json!({ "z": z["number"], "previous_user": user_name(conn, other_user)?,
                                                               "in_use": in_use, "last_activity": last }))?;
    let session_id = open_session(conn, ctx, register_id, counts)?;
    Ok(json!({ "z": z, "session_id": session_id }))
}

// Minutes without activity after which an open till counts as forgotten.
const IDLE_MINUTES: i64 = 30;

// Last sign of life of a session: its opening, sales, cash, guarded actions, and its cashier's
// calls to the server from this store (a ticket being scanned writes nothing until it is paid).
fn last_activity(conn: &Connection, session_id: i64) -> Result<String> {
    Ok(conn.query_row(
        "SELECT MAX(cs.opened,
                    COALESCE((SELECT MAX(date) FROM sale WHERE session_id = cs.id), ''),
                    COALESCE((SELECT MAX(date) FROM cash_movement WHERE session_id = cs.id), ''),
                    COALESCE((SELECT MAX(date) FROM cash_customer_payment WHERE session_id = cs.id), ''),
                    COALESCE((SELECT MAX(date) FROM audit_log WHERE date >= cs.opened AND target = CAST(cs.id AS TEXT)
                              AND (action LIKE 'pos.%' OR action LIKE 'cash.%') AND action != 'pos.register_settings'), ''),
                    COALESCE((SELECT MAX(last_seen) FROM auth_session WHERE user_id = cs.user_id AND store_id IS cs.store_id), ''))
         FROM cash_session cs WHERE cs.id = ?1",
        [session_id],
        |r| r.get(0),
    )?)
}

// In use: opened today and active in the last IDLE_MINUTES. Otherwise it was forgotten.
fn in_use(conn: &Connection, session_id: i64) -> Result<(bool, String)> {
    let last = last_activity(conn, session_id)?;
    let opened: String = conn.query_row("SELECT opened FROM cash_session WHERE id = ?1", [session_id], |r| r.get(0))?;
    let at = now();
    let since: String = conn.query_row("SELECT datetime(?1, ?2)", params![at, format!("-{IDLE_MINUTES} minutes")], |r| r.get(0))?;
    Ok((opened.get(..10) == at.get(..10) && last >= since, last))
}

// `approved`: a manager who already approved this request (taking over a till in use) also covers the gap.
fn close(conn: &Connection, ctx: &Ctx, session_id: i64, counts: &[Count], args: &Value, approved: Option<i64>, extra: Value) -> Result<Value> {
    let s = Session { id: session_id, register_id: 0, store_id: 0 };
    let report = summary(conn, s.id)?;
    let expected = report["expected_cash"].as_i64().unwrap_or(0);
    let counted: i64 = counts.iter().map(|c| c.denomination * c.count).sum();
    let gap = counted - expected;
    let approver = if gap.abs() > setting(conn, "cash_gap_threshold")? {
        match approved {
            Some(id) if !ctx.can("cash.close_with_gap") && crate::auth::approver_can(conn, id, "cash.close_with_gap")? => Some(id),
            _ => require(conn, ctx, "cash.close_with_gap", args)?,
        }
    } else {
        None
    };
    let tx = conn.unchecked_transaction()?;
    save_counts(&tx, s.id, "close", counts)?;
    tx.execute(
        "UPDATE cash_session SET state = 'closed', closed = ?1, expected_cash = ?2, counted_cash = ?3, gap = ?4,
                gap_approved_by = ?5 WHERE id = ?6",
        params![now(), expected, counted, gap, approver, s.id],
    )?;
    let number: i64 = tx.query_row("SELECT COALESCE(MAX(number), 0) + 1 FROM z_report", [], |r| r.get(0))?;
    let data = merge(
        merge(header(&tx, s.id)?, report),
        json!({ "number": number, "counted_cash": counted, "gap": gap, "counts": counts,
                "gap_approved_by": approver.map(|id| user_name(&tx, id)).transpose()? }),
    );
    let data = merge(data, extra);
    tx.execute(
        "INSERT INTO z_report (session_id, number, date, data) VALUES (?1, ?2, ?3, ?4)",
        params![s.id, number, now(), data.to_string()],
    )?;
    ctx.audit(&tx, "cash.session_close", s.id, json!({ "z": number, "expected": expected, "counted": counted, "gap": gap }))?;
    tx.commit()?;
    Ok(data)
}

fn user_name(conn: &Connection, id: i64) -> Result<String> {
    Ok(conn.query_row("SELECT name FROM app_user WHERE id = ?1", [id], |r| r.get(0))?)
}

fn z_report(conn: &Connection, ctx: &Ctx, number: i64) -> Result<Value> {
    let row: Option<(String, i64)> = conn
        .query_row(
            "SELECT z.data, s.user_id FROM z_report z JOIN cash_session s ON s.id = z.session_id WHERE z.number = ?1",
            [number],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((data, owner)) = row else { return user_err("not_found") };
    if !ctx.can("report.sales") && !(owner == ctx.user_id && ctx.can("report.own_register")) {
        return user_err("forbidden");
    }
    serde_json::from_str(&data).map_err(|e| crate::db::Error::User(e.to_string()))
}

fn z_reports(conn: &Connection, ctx: &Ctx) -> Result<Value> {
    let all = ctx.can("report.sales");
    if !all {
        require_any(ctx, &["report.own_register"])?;
    }
    let rows: Vec<Value> = conn
        .prepare(
            "SELECT z.number, z.date, st.name, r.name, u.name, s.gap, s.counted_cash
             FROM z_report z JOIN cash_session s ON s.id = z.session_id JOIN store st ON st.id = s.store_id
             JOIN register r ON r.id = s.register_id JOIN app_user u ON u.id = s.user_id
             WHERE ?1 OR s.user_id = ?2 ORDER BY z.number DESC LIMIT 200",
        )?
        .query_map(params![all, ctx.user_id], |r| {
            Ok(json!({ "number": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?, "store": r.get::<_, String>(2)?,
                       "register": r.get::<_, String>(3)?, "cashier": r.get::<_, String>(4)?,
                       "gap": r.get::<_, Option<i64>>(5)?, "counted_cash": r.get::<_, Option<i64>>(6)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!(rows))
}

// Per register, in the setting table; missing means on.
fn auto_print_key(register_id: i64) -> String {
    format!("till_auto_print_{register_id}")
}

pub fn auto_print(conn: &Connection, register_id: i64) -> Result<bool> {
    let v: Option<String> = conn
        .query_row("SELECT value FROM setting WHERE key = ?1", [auto_print_key(register_id)], |r| r.get(0))
        .optional()?;
    Ok(v.as_deref() != Some("0"))
}

fn set_auto_print(conn: &Connection, ctx: &Ctx, register_id: i64, on: bool, args: &Value) -> Result<()> {
    require(conn, ctx, "pos.register_settings", args)?;
    let store_id = crate::stock::session_store(ctx.store_id)?;
    let ok: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM register WHERE id = ?1 AND store_id = ?2)",
        params![register_id, store_id],
        |r| r.get(0),
    )?;
    if !ok {
        return user_err("unknown_register");
    }
    conn.execute(
        "INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![auto_print_key(register_id), if on { "1" } else { "0" }],
    )?;
    ctx.audit(conn, "pos.register_settings", register_id, json!({ "auto_print": on }))
}

pub fn till_state(conn: &Connection, ctx: &Ctx) -> Result<Value> {
    require_any(ctx, &["pos.sell", "pos.session"])?;
    let session = match my_session(conn, ctx)? {
        Some(s) => {
            // A session opened before the posts (or on an unknown post) belongs to the first post that shows it.
            if let Some(p) = ctx.device.as_ref().filter(|p| p.register_id.is_none_or(|r| r == s.register_id)) {
                conn.execute("UPDATE cash_session SET device_id = ?1 WHERE id = ?2 AND device_id IS NULL", params![p.id, s.id])?;
            }
            let (post_id, post_name): (Option<String>, Option<String>) = conn.query_row(
                "SELECT cs.device_id, d.name FROM cash_session cs LEFT JOIN device d ON d.id = cs.device_id WHERE cs.id = ?1",
                [s.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            Some(merge(header(conn, s.id)?, json!({ "register_id": s.register_id, "auto_print": auto_print(conn, s.register_id)?,
                                                     "post_id": post_id, "post_name": post_name })))
        }
        None => None,
    };
    let rows: Vec<(i64, String, Option<String>, Option<i64>)> = conn
        .prepare(
            "SELECT r.id, r.name, u.name, s.id FROM register r
             LEFT JOIN cash_session s ON s.register_id = r.id AND s.state = 'open'
             LEFT JOIN app_user u ON u.id = s.user_id
             WHERE r.store_id = ?1 AND r.active = 1 ORDER BY r.name",
        )?
        .query_map([ctx.store_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut registers = Vec::new();
    for (id, name, busy_by, session_id) in rows {
        let in_use = match session_id {
            Some(sid) => in_use(conn, sid)?.0,
            None => false,
        };
        let open_on = if session_id.is_some() { open_on(conn, id)? } else { None };
        registers.push(json!({ "id": id, "name": name, "busy_by": busy_by, "in_use": in_use, "open_on": open_on }));
    }
    let denominations: Vec<i64> = conn
        .query_row("SELECT value FROM setting WHERE key = 'cash_denominations'", [], |r| r.get::<_, String>(0))
        .optional()?
        .unwrap_or_default()
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let post = crate::admin::device::post_json(conn, &ctx.device)?;
    Ok(json!({ "session": session, "registers": registers, "denominations": denominations, "post": post }))
}

// ---------- ticket ----------

#[derive(Deserialize, Serialize, Clone)]
pub struct LineIn {
    pub product_id: i64,
    pub qty: f64,
    // Line total printed by a price label, read again on the server from `label`, the scanned code.
    #[serde(default)]
    pub label_total: Option<i64>,
    #[serde(default)]
    pub label: Option<String>,
    // Unit price typed by the cashier (pos.price_override).
    #[serde(default)]
    pub price: Option<i64>,
    #[serde(default)]
    pub discount: i64,
}

#[derive(Serialize)]
pub struct Line {
    pub product_id: i64,
    pub name: String,
    pub name_ar: Option<String>,
    pub qty: f64,
    pub list_price: i64,
    pub unit_price: i64,
    pub discount: i64,
    // Discount of the best running promotion, before the cashier's own discount.
    pub promo_discount: i64,
    pub promotion_id: Option<i64>,
    pub promotion: Option<String>,
    pub total: i64,
    pub tva_rate: i64,
    #[serde(skip)]
    pub unit_cost: i64,
    #[serde(skip)]
    pub track_lots: bool,
    pub track_serials: bool,
}

#[derive(Serialize)]
pub struct Ticket {
    pub lines: Vec<Line>,
    pub subtotal: i64,
    pub discount: i64,
    // Sum of the promotions of the lines (already taken out of the lines and the subtotal).
    pub promotions: i64,
    // What the goods cost after discounts, before stamp duty.
    pub goods: i64,
    pub tva: Vec<Value>,
}

pub const MAX_LINE_QTY: f64 = 10_000.0;

// Prices come from the database, never from the screen (except an approved override).
// The best running promotion of each line is applied here, for the quote and for the sale alike.
pub fn ticket(conn: &Connection, store_id: i64, customer_id: Option<i64>, input: &[LineIn], discount: i64) -> Result<Ticket> {
    let at = crate::db::local_now();
    let mut lines = Vec::with_capacity(input.len());
    let mut promo_lines = Vec::with_capacity(input.len());
    for l in input {
        let checked;
        let l = if l.label_total.is_some() {
            let hit = match l.label.as_deref() {
                Some(code) => crate::catalog::scan(conn, code)?,
                None => None,
            };
            let Some(hit) = hit.filter(|h| h.product_id == l.product_id && h.label_total.is_some()) else {
                return user_err("bad_label");
            };
            checked = LineIn { qty: hit.qty, label_total: hit.label_total, ..l.clone() };
            &checked
        } else {
            l
        };
        if !(l.qty.is_finite() && l.qty > 0.0) {
            return user_err("bad_qty");
        }
        // A barcode typed or scanned into a quantity must not become a sale of billions.
        if l.qty > MAX_LINE_QTY {
            return user_err("qty_too_big");
        }
        let (name, name_ar, tva_rate, unit_cost, uom, track_lots, track_serials): (String, Option<String>, i64, i64, String, bool, bool) = conn
            .prepare_cached(
                "SELECT p.name, p.name_ar, p.tva_rate, p.cost_price, COALESCE(t.uom, 'unit'), COALESCE(t.track_lots, 0),
                        COALESCE(t.track_serials, 0) FROM product p
                 LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1 AND p.active = 1",
            )?
            .query_row([l.product_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))
            .optional()?
            .map_or_else(|| user_err("unknown_product"), Ok)?;
        // An article sold by the piece is never sold in parts; a scale label sets its own quantity.
        if uom == "unit" && l.label_total.is_none() && l.qty.fract() != 0.0 {
            return user_err("whole_qty");
        }
        let list_price = crate::catalog::price_for(conn, l.product_id, Some(store_id), customer_id, l.qty)?;
        let list_price = crate::customer::reseller_price(conn, customer_id, l.product_id)?.map_or(list_price, |p| p.min(list_price));
        let mut marked = false;
        let (unit_price, gross) = match (l.price, l.label_total) {
            (Some(p), _) if p < 0 => return user_err("bad_price"),
            // A price typed at the till never goes above the legal maximum (the variant's, else its article's).
            (Some(p), _) if crate::catalog::max_price(conn, l.product_id)?.is_some_and(|m| p > m) => {
                return user_err("sale_above_max_price")
            }
            (Some(p), _) => (p, (p as f64 * l.qty).round() as i64),
            (None, Some(t)) if t < 0 => return user_err("bad_price"),
            (None, Some(t)) => ((t as f64 / l.qty).round() as i64, t),
            // A lot marked down near its expiry date sells at its markdown price (oldest lot first).
            (None, None) => match crate::stock::markdown_line(conn, l.product_id, store_id, l.qty, list_price)? {
                Some(m) => {
                    marked = true;
                    m
                }
                None => (list_price, (list_price as f64 * l.qty).round() as i64),
            },
        };
        // A price typed by the cashier replaces any promotion.
        // A marked-down line takes no promotion on top.
        promo_lines.push((l.price.is_none() && !marked).then(|| crate::catalog::PromoLine { product_id: l.product_id, qty: l.qty, unit_price, gross }));
        let list_price = if l.label_total.is_some() && l.price.is_none() { unit_price } else { list_price };
        lines.push(Line {
            product_id: l.product_id, name, name_ar, qty: l.qty, list_price, unit_price, discount: l.discount, promo_discount: 0,
            promotion_id: None, promotion: None, total: gross, tva_rate, unit_cost, track_lots, track_serials,
        });
    }
    // Promotions are worked out on the whole ticket: "3 pour 2" on a brand mixes its articles.
    for (line, promo) in lines.iter_mut().zip(crate::catalog::ticket_promotions(conn, Some(store_id), &promo_lines, &at)?) {
        if let Some(p) = promo {
            (line.promo_discount, line.promotion_id, line.promotion) = (p.discount, Some(p.id), Some(p.name));
        }
        if line.discount < 0 || line.discount > line.total - line.promo_discount {
            return user_err("bad_discount");
        }
        line.total -= line.promo_discount + line.discount;
    }
    let promotions: i64 = lines.iter().map(|l| l.promo_discount).sum();
    let subtotal: i64 = lines.iter().map(|l| l.total).sum();
    if discount < 0 || discount > subtotal {
        return user_err("bad_discount");
    }
    let mut rates = BTreeMap::new();
    by_rate(&lines.iter().map(|l| (l.tva_rate, l.total)).collect::<Vec<_>>(), discount, &mut rates);
    Ok(Ticket { lines, subtotal, discount, promotions, goods: subtotal - discount, tva: tva_rows(&rates) })
}

#[derive(Deserialize, Serialize, Clone)]
pub struct PaymentIn {
    pub method: String,
    #[serde(default)]
    pub amount: i64,
    // Cash handed by the customer; the cash amount itself is computed (rest of the ticket + stamp duty).
    #[serde(default)]
    pub tendered: Option<i64>,
}

#[derive(Serialize)]
pub struct Settled {
    pub cash_part: i64,
    pub stamp_duty: i64,
    pub cash_due: i64,
    pub change: i64,
    #[serde(skip)]
    rows: Vec<(String, i64, Option<i64>)>,
}

// Non-cash payments pay their amount; cash pays the rest plus the stamp duty on it.
pub fn settle(conn: &Connection, goods: i64, payments: &[PaymentIn], strict: bool) -> Result<Settled> {
    let mut rows = vec![];
    let mut cash: Option<&PaymentIn> = None;
    for p in payments {
        if !METHODS.contains(&p.method.as_str()) {
            return user_err("bad_payment");
        }
        if p.method == "cash" {
            if cash.replace(p).is_some() {
                return user_err("bad_payment");
            }
        } else if p.amount <= 0 {
            return user_err("amount_positive");
        } else {
            rows.push((p.method.clone(), p.amount, None));
        }
    }
    let noncash: i64 = rows.iter().map(|r| r.1).sum();
    if noncash > goods {
        return user_err("overpaid");
    }
    let cash_part = goods - noncash;
    let stamp_duty = stamp_duty(conn, cash_part)?;
    let cash_due = cash_part + stamp_duty;
    let mut change = 0;
    if cash_part > 0 {
        let tendered = cash.and_then(|c| c.tendered).unwrap_or(cash_due);
        if strict && cash.is_none() {
            return user_err("payment_short");
        }
        if strict && tendered < cash_due {
            return user_err("tendered_short");
        }
        change = (tendered - cash_due).max(0);
        rows.push(("cash".into(), cash_due, Some(tendered)));
    }
    Ok(Settled { cash_part, stamp_duty, cash_due, change, rows })
}

// Approved earlier for this ticket: Some(approver), the approver being None when no one had to approve.
fn granted(conn: &Connection, ctx: &Ctx, uid: &str, action: &str) -> Result<Option<Option<i64>>> {
    Ok(conn
        .query_row(
            "SELECT approved_by FROM sale_grant WHERE uid = ?1 AND action = ?2 AND user_id = ?3",
            params![uid, action, ctx.user_id],
            |r| r.get(0),
        )
        .optional()?)
}

// An action on a ticket: "yes", or approved earlier for this ticket, or approved by this request.
// The approval is kept for the ticket, so a retry does not ask the manager again.
fn need(conn: &Connection, ctx: &Ctx, uid: &str, action: &str, args: &Value) -> Result<()> {
    if ctx.can(action) {
        return Ok(());
    }
    if let Some(approver) = granted(conn, ctx, uid, action)? {
        ctx.approved_by(approver);
        return Ok(());
    }
    let approver = require(conn, ctx, action, args)?;
    conn.execute(
        "INSERT OR REPLACE INTO sale_grant (uid, action, user_id, approved_by, created) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![uid, action, ctx.user_id, approver, now()],
    )?;
    Ok(())
}

const TICKET_ACTIONS: [&str; 5] = ["pos.discount", "pos.price_override", "pos.delete_line", "pos.cancel_sale", "pos.credit_over_limit"];

// Called by the screen when the cashier does a guarded action on the open ticket; always audited.
pub fn authorize(conn: &Connection, ctx: &Ctx, action: &str, uid: &str, details: Value, args: &Value) -> Result<()> {
    if !TICKET_ACTIONS.contains(&action) {
        return user_err("unknown_action");
    }
    let s = current(conn, ctx)?;
    // Removing goods already scanned asks the manager each time: one approval must not open the
    // whole ticket to free deletions. Discounts and prices are checked again by the sale itself.
    if matches!(action, "pos.delete_line" | "pos.cancel_sale") {
        require(conn, ctx, action, args)?;
    } else {
        need(conn, ctx, uid, action, args)?;
    }
    ctx.audit(conn, action, s.id, json!({ "uid": uid, "details": details }))
}

#[derive(Deserialize)]
pub struct SaleIn {
    #[serde(default)]
    pub uid: String,
    pub lines: Vec<LineIn>,
    pub customer_id: Option<i64>,
    #[serde(default)]
    pub discount: i64,
    #[serde(default)]
    pub payments: Vec<PaymentIn>,
}

struct Client {
    limit: i64,
    balance: i64,
    points: i64,
    credit_allowed: bool,
    active: bool,
}

fn customer(conn: &Connection, id: i64) -> Result<Client> {
    conn.query_row("SELECT credit_limit, balance, points, credit_allowed, active FROM customer WHERE id = ?1", [id], |r| {
        Ok(Client { limit: r.get(0)?, balance: r.get(1)?, points: r.get(2)?, credit_allowed: r.get(3)?, active: r.get(4)? })
    })
    .optional()?
    .map_or_else(|| user_err("unknown_customer"), Ok)
}

fn by_uid(conn: &Connection, uid: &str) -> Result<Option<Value>> {
    Ok(conn
        .query_row(
            "SELECT s.id, s.total, s.stamp_duty,
                    COALESCE((SELECT tendered - amount FROM sale_payment WHERE sale_id = s.id AND method = 'cash'), 0)
             FROM sale s WHERE s.uid = ?1",
            [uid],
            |r| {
                Ok(json!({ "id": r.get::<_, i64>(0)?, "total": r.get::<_, i64>(1)?,
                           "stamp_duty": r.get::<_, i64>(2)?, "change": r.get::<_, Option<i64>>(3)?.unwrap_or(0).max(0) }))
            },
        )
        .optional()?)
}

impl Settled {
    fn amount_of(&self, method: &str) -> i64 {
        self.rows.iter().filter(|r| r.0 == method).map(|r| r.1).sum()
    }
}

// A price typed or a discount on the ticket: approved for this ticket.
fn ticket_grants(conn: &Connection, ctx: &Ctx, uid: &str, s: &SaleIn, t: &Ticket, args: &Value) -> Result<()> {
    if s.lines.iter().zip(&t.lines).any(|(i, l)| i.price.is_some() && l.unit_price != l.list_price) {
        need(conn, ctx, uid, "pos.price_override", args)?;
    }
    if t.discount > 0 || t.lines.iter().any(|l| l.discount > 0) {
        need(conn, ctx, uid, "pos.discount", args)?;
    }
    Ok(())
}

// Customer, credit and points rules of a sale; `new_credit` is the debt this sale adds.
// Returns the points used and whether the credit went over the limit.
fn customer_checks(conn: &Connection, ctx: &Ctx, uid: &str, customer_id: Option<i64>, paid: &Settled, new_credit: i64, args: &Value) -> Result<(i64, bool)> {
    let points_paid = paid.amount_of("points");
    let loyalty = crate::customer::loyalty_settings(conn)?;
    let points_used = (points_paid + loyalty.points_value - 1) / loyalty.points_value;
    if let Some(cid) = customer_id {
        if !customer(conn, cid)?.active {
            return user_err("customer_inactive");
        }
    }
    let mut over_limit = false;
    if new_credit > 0 || points_paid > 0 {
        let Some(cid) = customer_id else {
            return user_err(if new_credit > 0 { "credit_needs_customer" } else { "points_need_customer" });
        };
        let c = customer(conn, cid)?;
        if new_credit > 0 {
            need(conn, ctx, uid, "pos.credit_sale", args)?;
            // No credit allowed, or over the limit (0 = no limit): a manager decides.
            if !c.credit_allowed || (c.limit > 0 && c.balance + new_credit > c.limit) {
                need(conn, ctx, uid, "pos.credit_over_limit", args)?;
                over_limit = true;
            }
        }
        if points_paid > 0 {
            if !loyalty.enabled {
                return user_err("loyalty_disabled");
            }
            if c.points < loyalty.min_redeem {
                return user_err("points_below_minimum");
            }
            if points_used > c.points {
                return user_err("not_enough_points");
            }
        }
    }
    Ok((points_used, over_limit))
}

// A sale checked and paid, ready to be written. `origin_id`: the refund of an exchange.
struct SaleDoc<'a> {
    uid: &'a str,
    origin_id: Option<i64>,
    customer_id: Option<i64>,
    t: &'a Ticket,
    paid: &'a Settled,
    serials: &'a [Vec<String>],
    points_used: i64,
}

fn write_sale(tx: &Connection, ctx: &Ctx, session: &Session, d: &SaleDoc) -> Result<i64> {
    let (t, paid) = (d.t, d.paid);
    let location = crate::stock::store_location(tx, session.store_id)?;
    tx.execute(
        "INSERT INTO sale (uid, date, kind, origin_id, store_id, register_id, session_id, user_id, customer_id,
                           subtotal, discount, stamp_duty, total)
         VALUES (?1, ?2, 'sale', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![d.uid, now(), d.origin_id, session.store_id, session.register_id, session.id, ctx.user_id, d.customer_id,
                t.subtotal, t.discount, paid.stamp_duty, t.goods + paid.stamp_duty],
    )?;
    let id = tx.last_insert_rowid();
    for (l, codes) in t.lines.iter().zip(d.serials) {
        // A product kept by lot leaves the lot that expires first (FEFO); the line keeps its lot when there is one.
        // A service moves no stock.
        let lots = if crate::catalog::is_service(tx, l.product_id)? {
            vec![]
        } else if l.track_lots {
            crate::stock::fefo_lots(tx, l.product_id, session.store_id, l.qty)?
        } else {
            vec![(0, l.qty)]
        };
        let line_lot = if lots.len() == 1 { lots[0].0 } else { 0 };
        tx.execute(
            "INSERT INTO sale_line (sale_id, product_id, name, qty, unit_price, discount, total, tva_rate, unit_cost,
                                    promo_discount, promotion_id, lot_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![id, l.product_id, l.name, l.qty, l.unit_price, l.discount, l.total, l.tva_rate, l.unit_cost,
                    l.promo_discount, l.promotion_id, line_lot],
        )?;
        if l.track_serials {
            crate::serial::sell(tx, codes, tx.last_insert_rowid(), id, d.customer_id, Some(ctx.user_id))?;
        }
        for (lot, qty) in lots {
            let mut m = crate::stock::Move::new(l.product_id, location, -qty, "sale");
            m.sale_id = Some(id);
            m.user_id = Some(ctx.user_id);
            m.unit_cost = Some(l.unit_cost);
            m.lot_id = lot;
            m.serials = true;
            crate::stock::add_move(tx, &m)?;
        }
    }
    for (method, amount, tendered) in &paid.rows {
        tx.execute(
            "INSERT INTO sale_payment (sale_id, method, amount, tendered) VALUES (?1, ?2, ?3, ?4)",
            params![id, method, amount, tendered],
        )?;
    }
    if let Some(cid) = d.customer_id {
        let credit = paid.amount_of("credit");
        if credit > 0 {
            let mut e = crate::customer::Entry::new(cid, "sale", credit);
            e.sale_id = Some(id);
            e.session_id = Some(session.id);
            e.user_id = Some(ctx.user_id);
            crate::customer::add_entry(tx, &e)?;
        }
        crate::customer::add_points(tx, cid, "redeem", -d.points_used, Some(id), Some(ctx.user_id), None)?;
        let loyalty = crate::customer::loyalty_settings(tx)?;
        if loyalty.enabled {
            let earned = (t.goods - paid.amount_of("points")).max(0) / loyalty.cents_per_point;
            crate::customer::add_points(tx, cid, "earn", earned, Some(id), Some(ctx.user_id), None)?;
        }
    }
    Ok(id)
}

// A serial article: each unit names its serial (sale.lines[i].serials), in stock in this store.
fn sale_serials(conn: &Connection, store_id: i64, t: &Ticket, args: &Value) -> Result<Vec<Vec<String>>> {
    let keys: Vec<(i64, &str, f64, bool)> = t.lines.iter().map(|l| (l.product_id, l.name.as_str(), l.qty, l.track_serials)).collect();
    crate::serial::sale_codes(conn, store_id, &keys, args)
}

pub fn create_sale(conn: &Connection, ctx: &Ctx, s: &SaleIn, args: &Value) -> Result<Value> {
    let uid = s.uid.trim();
    if uid.is_empty() {
        return user_err("uid_required");
    }
    if let Some(done) = by_uid(conn, uid)? {
        return Ok(done);
    }
    if !ctx.can("pos.sell") {
        require(conn, ctx, "pos.sell", args)?;
    }
    let session = current(conn, ctx)?;
    if s.lines.is_empty() {
        return user_err("empty_cart");
    }
    let t = ticket(conn, session.store_id, s.customer_id, &s.lines, s.discount)?;
    ticket_grants(conn, ctx, uid, s, &t, args)?;
    let paid = settle(conn, t.goods, &s.payments, true)?;
    let (points_used, over_limit) = customer_checks(conn, ctx, uid, s.customer_id, &paid, paid.amount_of("credit"), args)?;
    let serials = sale_serials(conn, session.store_id, &t, args)?;
    let total = t.goods + paid.stamp_duty;
    let tx = conn.unchecked_transaction()?;
    let id = write_sale(&tx, ctx, &session, &SaleDoc { uid, origin_id: None, customer_id: s.customer_id, t: &t, paid: &paid,
                                                        serials: &serials, points_used })?;
    ctx.audit(&tx, "sale.create", id, json!({ "uid": uid, "session_id": session.id, "total": total,
        "payments": paid.rows.iter().map(|r| json!([r.0, r.1])).collect::<Vec<_>>(), "customer_id": s.customer_id, "credit_over_limit": over_limit }))?;
    tx.commit()?;
    Ok(json!({ "id": id, "total": total, "stamp_duty": paid.stamp_duty, "change": paid.change }))
}

// ---------- refunds ----------

#[derive(Deserialize)]
pub struct RefundLine {
    pub line_id: i64,
    pub qty: f64,
}

#[derive(Deserialize)]
pub struct RefundIn {
    #[serde(default)]
    pub uid: String,
    pub origin_id: i64,
    pub lines: Vec<RefundLine>,
}

// A refund is a sale of kind 'refund' with negative quantities and amounts, paid back in cash.
pub fn refund(conn: &Connection, ctx: &Ctx, r: &RefundIn, args: &Value) -> Result<Value> {
    refund_to(conn, ctx, r, None, args)
}

// x * part / whole, rounded, never above x.
fn share(x: i64, part: i64, whole: i64) -> i64 {
    if whole <= 0 {
        return x;
    }
    (((x as i128) * (part as i128) + (whole as i128) / 2) / whole as i128).min(x as i128) as i64
}

struct Origin {
    id: i64,
    customer_id: Option<i64>,
    subtotal: i64,
    discount: i64,
}

fn origin_of(conn: &Connection, id: i64) -> Result<Origin> {
    let row: Option<(String, Option<i64>, i64, i64)> = conn
        .query_row("SELECT kind, customer_id, subtotal, discount FROM sale WHERE id = ?1", [id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .optional()?;
    let Some((kind, customer_id, subtotal, discount)) = row else { return user_err("not_found") };
    if kind != "sale" {
        return user_err("not_refundable");
    }
    Ok(Origin { id, customer_id, subtotal, discount })
}

fn back_lines(r: &RefundIn) -> Result<Vec<&RefundLine>> {
    let lines: Vec<&RefundLine> = r.lines.iter().filter(|l| l.qty != 0.0).collect();
    if lines.is_empty() || lines.iter().any(|l| !(l.qty.is_finite() && l.qty > 0.0)) {
        return user_err("bad_qty");
    }
    Ok(lines)
}

struct BackLine {
    line_id: i64,
    product_id: i64,
    name: String,
    qty: f64,
    unit_price: i64,
    amount: i64,
    tva_rate: i64,
    unit_cost: i64,
    lot_id: i64,
    // Where the goods go back: (lot, qty).
    lots: Vec<(i64, f64)>,
    serial: bool,
    codes: Vec<String>,
    defective: bool,
}

// A line sold from several lots keeps no lot: its goods go back to the lots the ticket took them from (the last taken
// first), less what earlier refunds already gave back; never off-lot while a lot is still owed.
fn lots_back(conn: &Connection, o: &Origin, product_id: i64, lot_id: i64, qty: f64, planned: &[BackLine]) -> Result<Vec<(i64, f64)>> {
    if lot_id != 0 {
        return Ok(vec![(lot_id, qty)]);
    }
    let mut stmt = conn.prepare_cached(
        "SELECT m.lot_id, -SUM(m.qty) - COALESCE((SELECT SUM(r.qty) FROM stock_move r JOIN sale s ON s.id = r.sale_id
                                                 WHERE s.origin_id = ?1 AND s.kind = 'refund' AND r.reason = 'refund'
                                                   AND r.product_id = ?2 AND r.lot_id = m.lot_id), 0)
         FROM stock_move m WHERE m.sale_id = ?1 AND m.product_id = ?2 AND m.reason = 'sale' AND m.lot_id <> 0
         GROUP BY m.lot_id ORDER BY MAX(m.id) DESC",
    )?;
    let owed: Vec<(i64, f64)> = stmt.query_map(params![o.id, product_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut left = qty;
    let mut out = vec![];
    for (lot, mut owed) in owed {
        owed -= planned.iter().filter(|b| b.product_id == product_id).flat_map(|b| &b.lots).filter(|(l, _)| *l == lot).map(|(_, q)| q).sum::<f64>();
        let take = owed.min(left);
        if take > 1e-9 {
            out.push((lot, take));
            left -= take;
        }
    }
    if left > 1e-9 {
        out.push((0, left));
    }
    Ok(out)
}

// Goods given back from a ticket and how their value goes back: the points part as points, in proportion to
// what is returned; then the credit part still owed on the ticket (credit first); the rest was paid.
// `over`: credit part above today's debt (the customer paid since).
struct Back {
    lines: Vec<BackLine>,
    total: i64,
    // Ticket after its discount, and everything refunded on it with this refund.
    goods: i64,
    refunded: i64,
    points: i64,
    credit_owed: i64,
    over: i64,
}

fn back_plan(conn: &Connection, o: &Origin, lines: &[&RefundLine], args: &Value) -> Result<Back> {
    let mut out: Vec<BackLine> = Vec::with_capacity(lines.len());
    let mut total = 0;
    for l in lines {
        let row: Option<(i64, i64, String, f64, i64, i64, i64, i64, i64)> = conn
            .query_row(
                "SELECT sale_id, product_id, name, qty, unit_price, total, tva_rate, unit_cost, lot_id
                 FROM sale_line WHERE id = ?1",
                [l.line_id],
                |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?, x.get(5)?, x.get(6)?, x.get(7)?, x.get(8)?)),
            )
            .optional()?;
        let Some((sale_id, product_id, name, qty, unit_price, line_total, tva_rate, unit_cost, lot_id)) = row else {
            return user_err("not_found");
        };
        if sale_id != o.id {
            return user_err("not_found");
        }
        let refunded: f64 =
            conn.query_row("SELECT COALESCE(-SUM(qty), 0) FROM sale_line WHERE origin_line_id = ?1", [l.line_id], |x| x.get(0))?;
        let taken: f64 = out.iter().filter(|b| b.line_id == l.line_id).map(|b| b.qty).sum();
        if l.qty > qty - refunded - taken + 1e-9 {
            return user_err("refund_qty_exceeded");
        }
        let by_piece: bool = conn.query_row(
            "SELECT COALESCE(t.uom, 'unit') = 'unit' FROM product p LEFT JOIN product_template t ON t.id = p.template_id WHERE p.id = ?1",
            [product_id],
            |x| x.get(0),
        )?;
        if by_piece && qty.fract() == 0.0 && l.qty.fract() != 0.0 {
            return user_err("whole_qty");
        }
        let serial = crate::serial::tracks(conn, product_id)?;
        let (codes, defective) = if serial { crate::serial::refund_codes(conn, l.line_id, l.qty, args)? } else { (vec![], false) };
        let paid = line_total - if o.subtotal != 0 { o.discount * line_total / o.subtotal } else { 0 };
        let amount = (paid as f64 * l.qty / qty).round() as i64;
        total += amount;
        let lots = lots_back(conn, o, product_id, lot_id, l.qty, &out)?;
        out.push(BackLine { line_id: l.line_id, product_id, name, qty: l.qty, unit_price, amount, tva_rate, unit_cost, lot_id, lots,
                            serial, codes, defective });
    }
    let goods = o.subtotal - o.discount;
    let before: i64 = conn.query_row(
        "SELECT COALESCE(-SUM(total), 0) FROM sale WHERE origin_id = ?1 AND kind = 'refund'",
        [o.id],
        |x| x.get(0),
    )?;
    let refunded = before + total;
    let origin_paid = |m: &str| -> Result<i64> {
        Ok(conn.query_row(
            "SELECT COALESCE(SUM(amount), 0) FROM sale_payment WHERE sale_id = ?1 AND method = ?2",
            params![o.id, m],
            |x| x.get(0),
        )?)
    };
    // What went back by each way on the earlier refunds of this ticket.
    let back_by = |m: &str| -> Result<i64> {
        Ok(conn.query_row(
            "SELECT COALESCE(-SUM(p.amount), 0) FROM sale_payment p JOIN sale s ON s.id = p.sale_id
             WHERE s.origin_id = ?1 AND s.kind = 'refund' AND p.method = ?2",
            params![o.id, m],
            |x| x.get(0),
        )?)
    };
    let points = (share(origin_paid("points")?, refunded, goods) - back_by("points")?).clamp(0, total);
    // The credit is refunded first: what earlier refunds gave back (points aside) used the credit before the cash.
    let origin_credit = if o.customer_id.is_some() { origin_paid("credit")? } else { 0 };
    let used = before - back_by("points")?;
    let credit_owed = (origin_credit - used.clamp(0, origin_credit)).clamp(0, total - points);
    let debt: i64 = match o.customer_id {
        Some(cid) => conn.query_row("SELECT balance FROM customer WHERE id = ?1", [cid], |x| x.get(0))?,
        None => 0,
    };
    let over = credit_owed - credit_owed.min(debt.max(0));
    Ok(Back { lines: out, total, goods, refunded, points, credit_owed, over })
}

// Writes the refund: its lines, the goods back in stock (a defective serial written off at once), the money
// given back by each way (positive amounts; "credit" lowers the notebook), and the points of the ticket.
fn write_back(tx: &Connection, ctx: &Ctx, session: &Session, uid: &str, o: &Origin, customer_id: Option<i64>, b: &Back,
              ways: &[(&str, i64)]) -> Result<i64> {
    let location = crate::stock::store_location(tx, session.store_id)?;
    tx.execute(
        "INSERT INTO sale (uid, date, kind, origin_id, store_id, register_id, session_id, user_id, customer_id, subtotal, total)
         VALUES (?1, ?2, 'refund', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![uid, now(), o.id, session.store_id, session.register_id, session.id, ctx.user_id, customer_id, -b.total],
    )?;
    let id = tx.last_insert_rowid();
    for l in &b.lines {
        tx.execute(
            "INSERT INTO sale_line (sale_id, product_id, name, qty, unit_price, total, tva_rate, unit_cost, lot_id, origin_line_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, l.product_id, l.name, -l.qty, l.unit_price, -l.amount, l.tva_rate, l.unit_cost, l.lot_id, l.line_id],
        )?;
        let refund_line = tx.last_insert_rowid();
        if !crate::catalog::is_service(tx, l.product_id)? {
            for &(lot, qty) in &l.lots {
                let mut m = crate::stock::Move::new(l.product_id, location, qty, "refund");
                m.sale_id = Some(id);
                m.user_id = Some(ctx.user_id);
                m.unit_cost = Some(l.unit_cost);
                m.lot_id = lot;
                m.serials = true;
                crate::stock::add_move(tx, &m)?;
            }
        }
        if l.serial {
            crate::serial::refund(tx, &l.codes, refund_line, id, session.store_id, l.defective, Some(ctx.user_id))?;
        }
        if l.defective {
            let mut out = crate::stock::Move::new(l.product_id, location, -l.qty, "breakage");
            out.sale_id = Some(id);
            out.user_id = Some(ctx.user_id);
            out.unit_cost = Some(l.unit_cost);
            out.reference = Some(format!("sale:{id}"));
            out.serials = true;
            crate::stock::add_move(tx, &out)?;
        }
    }
    for (method, amount) in ways {
        if *amount != 0 || (*method == "cash" && b.total == 0) {
            tx.execute("INSERT INTO sale_payment (sale_id, method, amount) VALUES (?1, ?2, ?3)", params![id, method, -amount])?;
        }
    }
    let credit: i64 = ways.iter().filter(|w| w.0 == "credit").map(|w| w.1).sum();
    if let (Some(cid), true) = (customer_id, credit > 0) {
        let mut e = crate::customer::Entry::new(cid, "refund", -credit);
        e.sale_id = Some(id);
        e.session_id = Some(session.id);
        e.user_id = Some(ctx.user_id);
        crate::customer::add_entry(tx, &e)?;
    }
    // The points spent on the ticket come back and the points it earned go, in proportion to what is returned.
    if let Some(cid) = o.customer_id {
        let points_of = |kind: &str, sale: &str| -> Result<i64> {
            Ok(tx.query_row(
                &format!("SELECT COALESCE(SUM(e.points), 0) FROM loyalty_entry e WHERE e.kind = ?1 AND e.sale_id IN ({sale})"),
                params![kind, o.id],
                |x| x.get(0),
            )?)
        };
        let refunds = "SELECT id FROM sale WHERE origin_id = ?2 AND kind = 'refund'";
        let used = -points_of("redeem", "?2")?;
        let back = (share(used, b.refunded, b.goods) - points_of("return", refunds)?).max(0);
        crate::customer::add_points(tx, cid, "return", back, Some(id), Some(ctx.user_id), None)?;
        let earned = points_of("earn", "?2")?;
        let have: i64 = tx.query_row("SELECT points FROM customer WHERE id = ?1", [cid], |x| x.get(0))?;
        let cancel = (share(earned, b.refunded, b.goods) + points_of("cancel", refunds)?).clamp(0, have.max(0));
        crate::customer::add_points(tx, cid, "cancel", -cancel, Some(id), Some(ctx.user_id), None)?;
    }
    Ok(id)
}

// Paid back the way the ticket was paid: the points part as points, then the credit part still owed on the
// ticket lowers the customer's debt; the rest in cash. Credit above today's debt (the customer paid since)
// is given in cash or kept as an advance (`excess`), with a manager's approval. The points earned by the
// ticket are taken back in the same proportion.
pub fn refund_to(conn: &Connection, ctx: &Ctx, r: &RefundIn, excess: Option<&str>, args: &Value) -> Result<Value> {
    let uid = r.uid.trim();
    if uid.is_empty() {
        return user_err("uid_required");
    }
    if let Some(done) = by_uid(conn, uid)? {
        return Ok(done);
    }
    let session = current(conn, ctx)?;
    let lines = back_lines(r)?;
    let o = origin_of(conn, r.origin_id)?;
    if excess.is_some_and(|x| x != "cash" && x != "advance") {
        return user_err("bad_request");
    }
    if ctx.value("pos.refund") == "no" {
        return user_err("forbidden");
    }
    // The approval is checked once the amounts are known; inside the transaction so a refused refund keeps it unused.
    let tx = conn.unchecked_transaction()?;
    let b = back_plan(&tx, &o, &lines, args)?;
    if b.over > 0 && excess.is_none() {
        return user_err(format!("refund_credit_excess:{}", b.over));
    }
    let advance = excess == Some("advance");
    // A manager approves the credit given back above the debt; that approval also covers the refund itself.
    if b.over > 0 && ctx.value("pos.refund_credit_excess") != "yes" {
        require(&tx, ctx, "pos.refund_credit_excess", args)?;
    } else {
        require(&tx, ctx, "pos.refund", args)?;
    }
    let credit_part = if advance { b.credit_owed } else { b.credit_owed - b.over };
    let cash_part = b.total - b.points - credit_part;
    let id = write_back(&tx, ctx, &session, uid, &o, o.customer_id, &b,
                        &[("points", b.points), ("credit", credit_part), ("cash", cash_part)])?;
    ctx.audit(&tx, "sale.refund", id, json!({ "uid": uid, "origin_id": r.origin_id, "session_id": session.id, "total": -b.total,
        "cash": -cash_part, "credit": -credit_part, "points": -b.points, "advance": advance && b.over > 0 }))?;
    tx.commit()?;
    Ok(json!({ "id": id, "total": -b.total, "stamp_duty": 0, "change": 0, "cash": -cash_part, "credit": -credit_part,
               "points": -b.points, "advance": advance && b.over > 0 }))
}

// ---------- exchanges ----------

// An exchange is a refund and a sale written together; the sale's origin_id is the refund.
// The value given back pays the new goods: first what was really paid (cash, card…), then the credit still
// owed on the ticket, which then stays on the notebook. The customer pays the difference any way, or gets it
// back: the credit owed lowers the debt first, the rest in cash or kept as an advance on the notebook.
struct Swap {
    o: Origin,
    b: Back,
    t: Ticket,
    customer_id: Option<i64>,
    // Value given back, without the points: paid (cash, card…) and still owed on the notebook.
    paid_part: i64,
    owed: i64,
    carry_paid: i64,
    carry_owed: i64,
    // New goods minus the value carried over: > 0 the customer pays, < 0 the customer gets back.
    difference: i64,
    back_debt: i64,
    back_money: i64,
    paid: Settled,
    new_credit: i64,
}

fn swap_plan(conn: &Connection, store_id: i64, r: &RefundIn, s: &SaleIn, args: &Value, strict: bool) -> Result<Swap> {
    let lines = back_lines(r)?;
    let o = origin_of(conn, r.origin_id)?;
    let customer_id = match (o.customer_id, s.customer_id) {
        (Some(a), Some(b)) if a != b => return user_err("exchange_other_customer"),
        (a, b) => a.or(b),
    };
    let b = back_plan(conn, &o, &lines, args)?;
    let t = ticket(conn, store_id, customer_id, &s.lines, s.discount)?;
    let owed = b.credit_owed - b.over;
    let paid_part = b.total - b.points - owed;
    let carry_paid = paid_part.min(t.goods);
    let carry_owed = owed.min(t.goods - carry_paid);
    let difference = t.goods - paid_part - owed;
    let user: &[PaymentIn] = if difference > 0 { &s.payments } else { &[] };
    if user.iter().any(|p| p.method != "cash" && p.amount <= 0) {
        return user_err("amount_positive");
    }
    let new_credit: i64 = user.iter().filter(|p| p.method == "credit").map(|p| p.amount).sum();
    let mut payments = vec![];
    if carry_paid > 0 {
        payments.push(PaymentIn { method: "voucher".into(), amount: carry_paid, tendered: None });
    }
    if carry_owed + new_credit > 0 {
        payments.push(PaymentIn { method: "credit".into(), amount: carry_owed + new_credit, tendered: None });
    }
    payments.extend(user.iter().filter(|p| p.method != "credit").cloned());
    let paid = settle(conn, t.goods, &payments, strict)?;
    Ok(Swap { back_debt: owed - carry_owed, back_money: paid_part - carry_paid, o, b, t, customer_id, paid_part, owed, carry_paid,
              carry_owed, difference, paid, new_credit })
}

// `back`: what the customer gets back goes in "cash" (default) or stays as an "advance" on the notebook.
pub fn exchange(conn: &Connection, ctx: &Ctx, r: &RefundIn, s: &SaleIn, back: Option<&str>, args: &Value) -> Result<Value> {
    let (uid, back_uid) = (s.uid.trim(), r.uid.trim());
    if uid.is_empty() || back_uid.is_empty() || uid == back_uid {
        return user_err("uid_required");
    }
    if let Some(done) = by_uid(conn, uid)? {
        return Ok(done);
    }
    if !ctx.can("pos.sell") {
        require(conn, ctx, "pos.sell", args)?;
    }
    if ctx.value("pos.refund") == "no" {
        return user_err("forbidden");
    }
    if back.is_some_and(|x| x != "cash" && x != "advance") {
        return user_err("bad_request");
    }
    let session = current(conn, ctx)?;
    if s.lines.is_empty() {
        return user_err("empty_cart");
    }
    let x = swap_plan(conn, session.store_id, r, s, args, true)?;
    let advance = back == Some("advance") && x.back_money > 0;
    if advance && x.customer_id.is_none() {
        return user_err("advance_needs_customer");
    }
    ticket_grants(conn, ctx, uid, s, &x.t, args)?;
    let (points_used, over_limit) = customer_checks(conn, ctx, uid, x.customer_id, &x.paid, x.new_credit, args)?;
    let serials = sale_serials(conn, session.store_id, &x.t, args)?;
    let tx = conn.unchecked_transaction()?;
    // As for a refund: credit paid since and now given back needs a manager, and covers the refund itself.
    if x.b.over > 0 && x.back_money > 0 && ctx.value("pos.refund_credit_excess") != "yes" {
        require(&tx, ctx, "pos.refund_credit_excess", args)?;
    } else {
        require(&tx, ctx, "pos.refund", args)?;
    }
    let (cash_back, advance_back) = if advance { (0, x.back_money) } else { (x.back_money, 0) };
    let back_id = write_back(&tx, ctx, &session, back_uid, &x.o, x.customer_id, &x.b,
                             &[("points", x.b.points), ("credit", x.owed + advance_back), ("voucher", x.carry_paid), ("cash", cash_back)])?;
    let id = write_sale(&tx, ctx, &session, &SaleDoc { uid, origin_id: Some(back_id), customer_id: x.customer_id, t: &x.t,
                                                        paid: &x.paid, serials: &serials, points_used })?;
    let total = x.t.goods + x.paid.stamp_duty;
    let result = json!({ "id": id, "refund_id": back_id, "total": total, "stamp_duty": x.paid.stamp_duty, "change": x.paid.change,
                         "returned": x.b.total, "new": x.t.goods, "difference": x.difference, "cash_back": cash_back,
                         "advance_back": advance_back, "debt_back": x.back_debt, "points_back": x.b.points });
    ctx.audit(&tx, "sale.exchange", id, merge(result.clone(), json!({ "uid": uid, "origin_id": r.origin_id, "session_id": session.id,
        "payments": x.paid.rows.iter().map(|r| json!([r.0, r.1])).collect::<Vec<_>>(), "credit_over_limit": over_limit })))?;
    tx.commit()?;
    Ok(result)
}

// What the exchange screen shows while the new goods are scanned: no approval asked, nothing written.
fn exchange_quote(conn: &Connection, ctx: &Ctx, args: &Value) -> Result<Value> {
    require_any(ctx, &["pos.sell"])?;
    let session = current(conn, ctx)?;
    let x = swap_plan(conn, session.store_id, &arg::<RefundIn>(args, "refund")?, &arg::<SaleIn>(args, "sale")?, args, false)?;
    Ok(merge(merge(json!(x.t), json!(x.paid)), json!({
        "returned": x.b.total, "points_back": x.b.points, "paid_part": x.paid_part, "owed": x.owed,
        "carried": x.carry_paid + x.carry_owed, "difference": x.difference, "debt_back": x.back_debt,
        "money_back": x.back_money, "over": x.b.over, "customer_id": x.customer_id,
    })))
}

// ---------- search at the till ----------

// Name (French or Arabic), barcode or scale code; the price is the one of this store today,
// per kg for articles sold by weight.
pub fn till_search(conn: &Connection, store_id: Option<i64>, query: &str) -> Result<Value> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(json!([]));
    }
    #[allow(clippy::type_complexity)]
    let rows: Vec<(i64, String, Option<String>, Option<String>, String, bool, f64, bool, bool)> = conn
        .prepare_cached(
            "SELECT p.id, p.name, p.name_ar,
                    (SELECT code FROM product_barcode b WHERE b.product_id = p.id ORDER BY qty, id LIMIT 1),
                    COALESCE(t.uom, 'unit'), COALESCE(t.by_weight, 0), p.stock_qty, COALESCE(t.track_serials, 0),
                    COALESCE(t.service, 0)
             FROM product p LEFT JOIN product_template t ON t.id = p.template_id
             WHERE p.active = 1 AND (t.id IS NULL OR t.active = 1)
               AND (p.name LIKE ?1 OR p.name_ar LIKE ?1 OR p.scale_code = ?2
                    OR p.id IN (SELECT product_id FROM product_barcode WHERE code = ?2))
             ORDER BY p.name LIMIT 30",
        )?
        .query_map(params![format!("%{q}%"), q], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::with_capacity(rows.len());
    // Units held for customers' reservations: the till warns before selling them.
    let reserved = match store_id {
        Some(st) => crate::reservation::reserved_by_product(conn, st)?,
        None => Default::default(),
    };
    for (id, name, name_ar, barcode, uom, by_weight, stock_qty, track_serials, service) in rows {
        let price = crate::catalog::price_for(conn, id, store_id, None, 1.0)?;
        out.push(json!({ "id": id, "name": name, "name_ar": name_ar, "barcode": barcode, "price": price,
                         "uom": uom, "by_weight": by_weight, "stock_qty": stock_qty, "track_serials": track_serials,
                         "service": service, "reserved": reserved.get(&id).copied().unwrap_or(0.0) }));
    }
    Ok(Value::Array(out))
}

// ---------- tickets and lists ----------

pub fn sale_ticket(conn: &Connection, id: i64) -> Result<Value> {
    let row: Option<(Value, Option<i64>)> = conn
        .query_row(
            "SELECT s.id, s.date, s.kind, s.origin_id, s.subtotal, s.discount, s.stamp_duty, s.total, c.name, s.session_id,
                    s.customer_id, c.kind, c.balance, c.points, (SELECT substr(date, 1, 4) || '/' || printf('%05d', number) FROM customer_invoice WHERE sale_id = s.id),
                    COALESCE((SELECT SUM(points) FROM loyalty_entry WHERE sale_id = s.id AND points > 0), 0),
                    COALESCE((SELECT -SUM(points) FROM loyalty_entry WHERE sale_id = s.id AND points < 0), 0)
             FROM sale s LEFT JOIN customer c ON c.id = s.customer_id WHERE s.id = ?1",
            [id],
            |r| {
                Ok((
                    json!({ "id": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
                            "origin_id": r.get::<_, Option<i64>>(3)?, "subtotal": r.get::<_, i64>(4)?,
                            "discount": r.get::<_, i64>(5)?, "stamp_duty": r.get::<_, i64>(6)?,
                            "total": r.get::<_, i64>(7)?, "customer": r.get::<_, Option<String>>(8)?,
                            "customer_id": r.get::<_, Option<i64>>(10)?, "customer_kind": r.get::<_, Option<String>>(11)?,
                            "customer_balance": r.get::<_, Option<i64>>(12)?, "customer_points": r.get::<_, Option<i64>>(13)?,
                            "invoice": r.get::<_, Option<String>>(14)?, "points_added": r.get::<_, i64>(15)?,
                            "points_removed": r.get::<_, i64>(16)? }),
                    r.get(9)?,
                ))
            },
        )
        .optional()?;
    let Some((sale, session_id)) = row else { return user_err("not_found") };
    let lines: Vec<Value> = conn
        .prepare(
            "SELECT l.id, l.product_id, l.name, p.name_ar, l.qty, l.unit_price, l.discount, l.total, l.tva_rate,
                    COALESCE((SELECT -SUM(r.qty) FROM sale_line r WHERE r.origin_line_id = l.id), 0), l.promo_discount, pr.name,
                    COALESCE(t.uom, 'unit'), COALESCE(t.by_weight, 0)
             FROM sale_line l LEFT JOIN product p ON p.id = l.product_id LEFT JOIN promotion pr ON pr.id = l.promotion_id
             LEFT JOIN product_template t ON t.id = p.template_id
             WHERE l.sale_id = ?1 ORDER BY l.id",
        )?
        .query_map([id], |r| {
            Ok(json!({ "id": r.get::<_, i64>(0)?, "product_id": r.get::<_, i64>(1)?, "name": r.get::<_, Option<String>>(2)?,
                       "name_ar": r.get::<_, Option<String>>(3)?, "qty": r.get::<_, f64>(4)?,
                       "unit_price": r.get::<_, i64>(5)?, "discount": r.get::<_, i64>(6)?, "total": r.get::<_, i64>(7)?,
                       "tva_rate": r.get::<_, i64>(8)?, "refunded": r.get::<_, f64>(9)?,
                       "promo_discount": r.get::<_, i64>(10)?, "promotion": r.get::<_, Option<String>>(11)?,
                       "uom": r.get::<_, String>(12)?, "by_weight": r.get::<_, bool>(13)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut lines = lines;
    for l in &mut lines {
        let serials = crate::serial::line_serials(conn, l["id"].as_i64().unwrap_or(0))?;
        if !serials.is_empty() {
            l["serials"] = json!(serials);
        }
    }
    let payments: Vec<Value> = conn
        .prepare("SELECT method, amount, tendered FROM sale_payment WHERE sale_id = ?1 ORDER BY id")?
        .query_map([id], |r| {
            Ok(json!({ "method": r.get::<_, String>(0)?, "amount": r.get::<_, i64>(1)?, "tendered": r.get::<_, Option<i64>>(2)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut rates = BTreeMap::new();
    by_rate(&sale_lines_by_rate(conn, id)?, sale["discount"].as_i64().unwrap_or(0), &mut rates);
    let head = match session_id {
        Some(sid) => header(conn, sid)?,
        None => json!({ "company": conn.query_row("SELECT name FROM company WHERE id = 1", [], |r| r.get::<_, String>(0)).optional()? }),
    };
    let mut out = merge(merge(head, sale), json!({ "lines": lines, "payments": payments, "tva": tva_rows(&rates) }));
    // The sale of an exchange prints with the goods given back (its refund).
    if out["kind"] == "sale" {
        if let Some(back) = out["origin_id"].as_i64() {
            out["returned"] = sale_ticket(conn, back)?;
        }
    }
    Ok(out)
}

fn recent_sales(conn: &Connection, ctx: &Ctx, query: Option<i64>) -> Result<Value> {
    let rows: Vec<Value> = conn
        .prepare(
            "SELECT s.id, s.date, s.kind, s.total, c.name, r.name FROM sale s
             LEFT JOIN customer c ON c.id = s.customer_id LEFT JOIN register r ON r.id = s.register_id
             WHERE s.store_id = ?1 AND (?2 IS NULL OR s.id = ?2) ORDER BY s.id DESC LIMIT 50",
        )?
        .query_map(params![ctx.store_id, query], |r| {
            Ok(json!({ "id": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
                       "total": r.get::<_, i64>(3)?, "customer": r.get::<_, Option<String>>(4)?,
                       "register": r.get::<_, Option<String>>(5)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!(rows))
}

// Refunds count negative, so each column is a net amount.
pub fn journal(conn: &Connection, granularity: &str, store_id: Option<i64>, register_id: Option<i64>) -> Result<Value> {
    let len = if granularity == "month" { 7 } else { 10 };
    let method = |m: &str| {
        format!("SUM((SELECT COALESCE(SUM(amount), 0) FROM sale_payment p WHERE p.sale_id = s.id AND p.method = '{m}'))")
    };
    let sql = format!(
        "SELECT substr(s.date, 1, ?1) AS period, SUM(s.kind = 'sale'), SUM(s.kind = 'refund'),
                COALESCE(SUM(CASE WHEN s.kind = 'refund' THEN s.total END), 0), SUM(s.stamp_duty), SUM(s.total), {}
         FROM sale s WHERE (?2 IS NULL OR s.store_id = ?2) AND (?3 IS NULL OR s.register_id = ?3)
         GROUP BY period ORDER BY period DESC LIMIT 60",
        METHODS.map(method).join(", ")
    );
    let rows: Vec<Value> = conn
        .prepare(&sql)?
        .query_map(params![len, store_id, register_id], |r| {
            let mut row = json!({ "period": r.get::<_, String>(0)?, "sales": r.get::<_, i64>(1)?,
                                  "refunds": r.get::<_, i64>(2)?, "refunds_total": r.get::<_, i64>(3)?,
                                  "stamp_duty": r.get::<_, i64>(4)?, "total": r.get::<_, i64>(5)? });
            for (i, m) in METHODS.iter().enumerate() {
                row[*m] = json!(r.get::<_, i64>(6 + i)?);
            }
            Ok(row)
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!(rows))
}

// ---------- cash in the drawer ----------

fn cash_movement(conn: &Connection, ctx: &Ctx, kind: &str, amount: i64, reason: &str, args: &Value) -> Result<i64> {
    if kind != "in" && kind != "out" {
        return user_err("bad_argument kind");
    }
    if amount <= 0 {
        return user_err("amount_positive");
    }
    if reason.trim().is_empty() {
        return user_err("reason_required");
    }
    let s = current(conn, ctx)?;
    let approver = require(conn, ctx, "cash.movement", args)?;
    conn.execute(
        "INSERT INTO cash_movement (session_id, date, kind, amount, reason, user_id, approved_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![s.id, now(), kind, amount, reason.trim(), ctx.user_id, approver],
    )?;
    let id = conn.last_insert_rowid();
    ctx.audit(conn, "cash.movement", s.id, json!({ "id": id, "kind": kind, "amount": amount, "reason": reason.trim() }))?;
    Ok(id)
}

// Same command as the customer page: with an open session, the payment goes to it (cash in its drawer).
// Without one (back office), cash goes to the safe or the bank, or into the drawer of an open till of
// this store chosen by `till` (a session id, see customer_payment_tills): a cash-in on that session.
pub fn customer_payment(conn: &Connection, ctx: &Ctx, customer_id: i64, amount: i64, method: &str, note: Option<&str>,
                        till: Option<i64>, args: &Value) -> Result<i64> {
    require(conn, ctx, "customer.payment", args)?;
    if amount <= 0 {
        return user_err("amount_positive");
    }
    if !crate::customer::PAYMENT_METHODS.contains(&method) {
        return user_err("bad_payment");
    }
    customer(conn, customer_id)?;
    let session = match till {
        Some(id) => {
            if method != "cash" {
                return user_err("bad_payment");
            }
            let store_id = crate::stock::session_store(ctx.store_id)?;
            let s = conn
                .query_row(
                    "SELECT id, register_id, store_id FROM cash_session WHERE id = ?1 AND state = 'open' AND store_id = ?2",
                    params![id, store_id],
                    |r| Ok(Session { id: r.get(0)?, register_id: r.get(1)?, store_id: r.get(2)? }),
                )
                .optional()?;
            Some(s.map_or_else(|| user_err("till_closed"), Ok)?)
        }
        None => my_session(conn, ctx)?,
    };
    let tx = conn.unchecked_transaction()?;
    let mut e = crate::customer::Entry::new(customer_id, "payment", -amount);
    e.session_id = session.as_ref().map(|s| s.id);
    e.method = Some(method);
    e.note = note.map(str::trim).filter(|n| !n.is_empty());
    e.user_id = Some(ctx.user_id);
    let entry = crate::customer::add_entry(&tx, &e)?;
    if let (Some(s), "cash") = (&session, method) {
        tx.execute(
            "INSERT INTO cash_customer_payment (session_id, customer_id, date, amount, user_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![s.id, customer_id, now(), amount, ctx.user_id],
        )?;
    }
    ctx.audit(&tx, "customer.payment", customer_id,
              json!({ "amount": amount, "method": method, "session_id": session.map(|s| s.id), "entry_id": entry,
                      "to_till": till.is_some() }))?;
    tx.commit()?;
    Ok(entry)
}

// ---------- held tickets ----------

fn hold(conn: &Connection, ctx: &Ctx, label: Option<String>, data: &Value, args: &Value) -> Result<i64> {
    require(conn, ctx, "pos.hold", args)?;
    let s = current(conn, ctx)?;
    conn.execute(
        "INSERT INTO held_ticket (register_id, user_id, created, label, data) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![s.register_id, ctx.user_id, now(), label, data.to_string()],
    )?;
    let id = conn.last_insert_rowid();
    ctx.audit(conn, "pos.hold", s.id, json!({ "held_id": id }))?;
    Ok(id)
}

// Articles of a held line: its quantity, 1 for a weighed line (same rule as the screen, till/common.tsx).
fn units(line: &Value) -> f64 {
    let qty = line["qty"].as_f64().unwrap_or(0.0);
    let weighed = line["by_weight"].as_bool().unwrap_or(false) || line["uom"].as_str().is_some_and(|u| u != "unit");
    if weighed || qty.fract() != 0.0 { 1.0 } else { qty }
}

fn held_list(conn: &Connection, ctx: &Ctx) -> Result<Value> {
    let s = current(conn, ctx)?;
    let rows: Vec<Value> = conn
        .prepare(
            "SELECT h.id, h.created, h.label, u.name, h.data FROM held_ticket h JOIN app_user u ON u.id = h.user_id
             WHERE h.register_id = ?1 ORDER BY h.id",
        )?
        .query_map([s.register_id], |r| {
            let data: Value = serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or(Value::Null);
            Ok(json!({ "id": r.get::<_, i64>(0)?, "created": r.get::<_, String>(1)?, "label": r.get::<_, Option<String>>(2)?,
                       "user": r.get::<_, String>(3)?, "lines": data["lines"].as_array().map_or(0, Vec::len),
                       "units": data["lines"].as_array().map_or(0.0, |ls| ls.iter().map(units).sum()) }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!(rows))
}

fn resume(conn: &Connection, ctx: &Ctx, id: i64) -> Result<Value> {
    require_any(ctx, &["pos.hold", "pos.sell"])?;
    let s = current(conn, ctx)?;
    let data: Option<String> = conn
        .query_row("DELETE FROM held_ticket WHERE id = ?1 AND register_id = ?2 RETURNING data", params![id, s.register_id], |r| r.get(0))
        .optional()?;
    let Some(data) = data else { return user_err("not_found") };
    ctx.audit(conn, "pos.resume", s.id, json!({ "held_id": id }))?;
    Ok(serde_json::from_str(&data).unwrap_or(Value::Null))
}

// Commands of this module; None when the command belongs to another one.
pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    run(conn, ctx, cmd, args).transpose()
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    Ok(Some(match cmd {
        "till_state" => till_state(conn, ctx)?,
        "session_open" => {
            require(conn, ctx, "pos.session", args)?;
            let register_id = post_register(ctx, arg(args, "register_id")?)?;
            json!(open_session(conn, ctx, register_id, &arg::<Vec<Count>>(args, "counts")?)?)
        }
        "session_close" => close_session(conn, ctx, &arg::<Vec<Count>>(args, "counts")?, args)?,
        "session_take_over" => {
            take_over_session(conn, ctx, post_register(ctx, arg(args, "register_id")?)?, &arg::<Vec<Count>>(args, "counts")?, args)?
        }
        "x_report" => x_report(conn, ctx, args)?,
        "till_settings" => {
            require_any(ctx, &["admin.settings"])?;
            json!(till_settings(conn)?)
        }
        "save_till_settings" => {
            require(conn, ctx, "admin.settings", args)?;
            save_till_settings(conn, ctx, &arg::<TillSettings>(args, "settings")?)?;
            Value::Null
        }
        "z_report" => z_report(conn, ctx, arg(args, "number")?)?,
        "z_reports" => z_reports(conn, ctx)?,
        "till_quote" => {
            require_any(ctx, &["pos.sell"])?;
            let s = current(conn, ctx)?;
            let t = ticket(conn, s.store_id, arg(args, "customer_id")?, &arg::<Vec<LineIn>>(args, "lines")?,
                           arg::<Option<i64>>(args, "discount")?.unwrap_or(0))?;
            let payments = arg::<Option<Vec<PaymentIn>>>(args, "payments")?.unwrap_or_default();
            let paid = settle(conn, t.goods, &payments, false)?;
            merge(json!(t), json!(paid))
        }
        "till_search" => {
            require_any(ctx, &["pos.sell"])?;
            till_search(conn, ctx.store_id, &arg::<String>(args, "query")?)?
        }
        "till_scan" => {
            require_any(ctx, &["pos.sell"])?;
            let store_id = crate::stock::session_store(ctx.store_id)?;
            let mut hit = crate::serial::till_scan(conn, store_id, &arg::<String>(args, "code")?)?;
            if let Some(pid) = hit["product_id"].as_i64() {
                hit["reserved"] = json!(crate::reservation::reserved_qty(conn, pid, store_id)?);
                hit["stock_qty"] = json!(crate::stock::qty_in_store(conn, pid, store_id)?);
            }
            hit
        }
        "till_authorize" => {
            authorize(conn, ctx, &arg::<String>(args, "action")?, &arg::<String>(args, "uid")?,
                      args.get("details").cloned().unwrap_or(Value::Null), args)?;
            Value::Null
        }
        "create_sale" => create_sale(conn, ctx, &arg::<SaleIn>(args, "sale")?, args)?,
        "exchange_quote" => exchange_quote(conn, ctx, args)?,
        "exchange_sale" => {
            let back = arg::<Option<String>>(args, "back")?;
            exchange(conn, ctx, &arg::<RefundIn>(args, "refund")?, &arg::<SaleIn>(args, "sale")?, back.as_deref(), args)?
        }
        "refund_sale" => {
            let excess = arg::<Option<String>>(args, "excess")?;
            refund_to(conn, ctx, &arg::<RefundIn>(args, "refund")?, excess.as_deref(), args)?
        }
        "sale_ticket" => {
            require_any(ctx, &["pos.sell", "report.sales"])?;
            sale_ticket(conn, arg(args, "id")?)?
        }
        "till_sales" => {
            require_any(ctx, &["pos.sell", "report.sales"])?;
            recent_sales(conn, ctx, arg(args, "id")?)?
        }
        "hold_ticket" => json!(hold(conn, ctx, arg(args, "label")?, &args["data"], args)?),
        "held_tickets" => held_list(conn, ctx)?,
        "resume_ticket" => resume(conn, ctx, arg(args, "id")?)?,
        "cash_movement" => json!(cash_movement(conn, ctx, &arg::<String>(args, "kind")?, arg(args, "amount")?,
                                               &arg::<String>(args, "reason")?, args)?),
        "open_drawer" => {
            let s = current(conn, ctx)?;
            require(conn, ctx, "cash.open_drawer", args)?;
            ctx.audit(conn, "cash.open_drawer", s.id, Value::Null)?;
            Value::Null
        }
        "customer_payment" => {
            let method = arg::<Option<String>>(args, "method")?.unwrap_or_else(|| "cash".into());
            let note: Option<String> = arg(args, "note")?;
            json!(customer_payment(conn, ctx, arg(args, "customer_id")?, arg(args, "amount")?, &method, note.as_deref(),
                                   arg(args, "session_id")?, args)?)
        }
        "customer_payment_tills" => {
            require_any(ctx, &["customer.payment"])?;
            json!(crate::purchase::cash_sources(conn, crate::stock::session_store(ctx.store_id)?)?)
        }
        "register_auto_print" => {
            set_auto_print(conn, ctx, arg(args, "register_id")?, arg(args, "on")?, args)?;
            Value::Null
        }
        "journal" => {
            require(conn, ctx, "report.sales", args)?;
            journal(conn, &arg::<String>(args, "granularity")?, arg(args, "store_id")?, arg(args, "register_id")?)?
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{approve, login_pin, save_user, session, setup, SetupInput, UserInput};

    struct T {
        conn: Connection,
        admin: Ctx,
        milk: i64, // 65 DA, TVA 9
        coffee: i64, // 420 DA, TVA 19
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

    fn user(t: &T, name: &str, role: &str, pin: &str) -> Ctx {
        let role_id: i64 = t.conn.query_row("SELECT id FROM role WHERE code = ?1", [role], |r| r.get(0)).unwrap();
        let id = save_user(&t.conn, &t.admin, &UserInput {
            id: None, name: name.into(), login: None, password: None, pin: Some(pin.into()), badge: None,
            role_id, active: true, store_ids: vec![1],
        })
        .unwrap();
        session(&t.conn, login_pin(&t.conn, id, pin).unwrap()["token"].as_str().unwrap()).unwrap()
    }

    fn open(t: &T, ctx: &Ctx, float: i64) -> i64 {
        open_session(&t.conn, ctx, 1, &[Count { denomination: 100, count: float / 100 }]).unwrap()
    }

    fn line(product_id: i64, qty: f64) -> LineIn {
        LineIn { product_id, qty, label_total: None, label: None, price: None, discount: 0 }
    }

    fn pay(method: &str, amount: i64, tendered: Option<i64>) -> PaymentIn {
        PaymentIn { method: method.into(), amount, tendered }
    }

    fn sell(t: &T, ctx: &Ctx, uid: &str, lines: Vec<LineIn>, payments: Vec<PaymentIn>) -> Result<Value> {
        create_sale(&t.conn, ctx, &SaleIn { uid: uid.into(), lines, customer_id: None, discount: 0, payments }, &Value::Null)
    }

    fn stock(t: &T, product: i64) -> f64 {
        t.conn.query_row("SELECT stock_qty FROM product WHERE id = ?1", [product], |r| r.get(0)).unwrap()
    }

    fn code(r: Result<impl std::fmt::Debug>) -> String {
        match r {
            Err(crate::db::Error::User(c)) => c,
            other => panic!("expected an error, got {other:?}"),
        }
    }

    fn client(t: &T, name: &str, kind: &str, limit: i64) -> i64 {
        crate::customer::new_customer(&t.conn, name, kind, limit)
    }

    fn sell_to(t: &T, ctx: &Ctx, uid: &str, customer: i64, lines: Vec<LineIn>, payments: Vec<PaymentIn>, args: &Value) -> Result<Value> {
        create_sale(&t.conn, ctx, &SaleIn { uid: uid.into(), lines, customer_id: Some(customer), discount: 0, payments }, args)
    }

    fn of(t: &T, sql: &str, id: i64) -> i64 {
        t.conn.query_row(sql, [id], |r| r.get(0)).unwrap()
    }

    fn lines_of(t: &T, sale: &Value) -> Vec<(i64, f64)> {
        t.conn
            .prepare("SELECT id, qty FROM sale_line WHERE sale_id = ?1 ORDER BY id").unwrap()
            .query_map([sale["id"].as_i64()], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
            .collect::<rusqlite::Result<_>>().unwrap()
    }

    fn refund_all(t: &T, ctx: &Ctx, uid: &str, sale: &Value, excess: Option<&str>) -> Result<Value> {
        let lines = lines_of(t, sale).into_iter().map(|(line_id, qty)| RefundLine { line_id, qty }).collect();
        refund_to(&t.conn, ctx, &RefundIn { uid: uid.into(), origin_id: sale["id"].as_i64().unwrap(), lines }, excess, &Value::Null)
    }

    #[test]
    fn loyalty_earn_redeem_and_refund_give_back() {
        let t = fresh();
        open(&t, &t.admin, 0);
        let c = client(&t, "Ali", "person", 0);
        let points = |t: &T| of(t, "SELECT points FROM customer WHERE id = ?1", c);
        // 1 point per 100 DA: 5 coffees = 2 100 DA = 21 points.
        let s1 = sell_to(&t, &t.admin, "l1", c, vec![line(t.coffee, 5.0)], vec![pay("card", 210_000, None)], &Value::Null).unwrap();
        assert_eq!(points(&t), 21);
        // 3 milks (195 DA): 20 DA with 20 points, the rest by card; 175 DA earn 1 point.
        assert_eq!(code(sell_to(&t, &t.admin, "l0", c, vec![line(t.milk, 3.0)], vec![pay("points", 3_000, None), pay("card", 16_500, None)], &Value::Null)), "not_enough_points");
        let s2 = sell_to(&t, &t.admin, "l2", c, vec![line(t.milk, 3.0)], vec![pay("points", 2_000, None), pay("card", 17_500, None)], &Value::Null).unwrap();
        assert_eq!(points(&t), 21 - 20 + 1);
        let ticket = sale_ticket(&t.conn, s2["id"].as_i64().unwrap()).unwrap();
        assert_eq!((ticket["points_added"].as_i64(), ticket["points_removed"].as_i64()), (Some(1), Some(20)));
        // Full refund of the second ticket: the 20 points come back, the point it earned goes, the card part in cash.
        let r = refund_all(&t, &t.admin, "r2", &s2, None).unwrap();
        assert_eq!((r["points"].as_i64(), r["cash"].as_i64()), (Some(-2_000), Some(-17_500)));
        assert_eq!(points(&t), 21);
        // Refund of 2 coffees out of 5 takes back 8 of the 21 points, then the 3 others the 13 left.
        let (coffee_line, _) = lines_of(&t, &s1)[0];
        let part = |uid: &str, qty: f64| RefundIn { uid: uid.into(), origin_id: s1["id"].as_i64().unwrap(), lines: vec![RefundLine { line_id: coffee_line, qty }] };
        refund(&t.conn, &t.admin, &part("r1a", 2.0), &Value::Null).unwrap();
        assert_eq!(points(&t), 13);
        refund(&t.conn, &t.admin, &part("r1b", 3.0), &Value::Null).unwrap();
        assert_eq!(points(&t), 0);
        // Settings: a minimum before paying with points, and loyalty switched off.
        crate::customer::add_points(&t.conn, c, "adjust", 10, None, None, Some("test")).unwrap();
        t.conn.execute("UPDATE setting SET value = '50' WHERE key = 'loyalty_min_redeem'", []).unwrap();
        let few = sell_to(&t, &t.admin, "l3", c, vec![line(t.milk, 1.0)], vec![pay("points", 500, None), pay("card", 6_000, None)], &Value::Null);
        assert_eq!(code(few), "points_below_minimum");
        t.conn.execute("UPDATE setting SET value = '0' WHERE key = 'loyalty_enabled'", []).unwrap();
        sell_to(&t, &t.admin, "l4", c, vec![line(t.coffee, 1.0)], vec![pay("card", 42_000, None)], &Value::Null).unwrap();
        assert_eq!(points(&t), 10);
        let history = crate::customer::loyalty_history(&t.conn, c).unwrap();
        let sum: i64 = history.as_array().unwrap().iter().map(|e| e["points"].as_i64().unwrap()).sum();
        assert_eq!(sum, 10);
    }

    #[test]
    fn credit_rules_and_refund_back_to_the_notebook() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        user(&t, "Samira", "manager", "2222");
        open(&t, &karim, 0);
        let c = client(&t, "Ali", "person", 0);
        let balance = |t: &T| of(t, "SELECT balance FROM customer WHERE id = ?1", c);
        // Credit not allowed for this customer: the manager decides, as over the limit.
        t.conn.execute("UPDATE customer SET credit_allowed = 0 WHERE id = ?1", [c]).unwrap();
        let credit = vec![pay("credit", 42_000, None)];
        assert_eq!(code(sell_to(&t, &karim, "c1", c, vec![line(t.coffee, 1.0)], credit.clone(), &Value::Null)), "approval_required:pos.credit_over_limit");
        let ok = approve(&t.conn, &karim, "pos.credit_over_limit", "1234").unwrap();
        let s1 = sell_to(&t, &karim, "c1", c, vec![line(t.coffee, 1.0)], credit, &json!({ "approval": ok["approval"] })).unwrap();
        assert_eq!(balance(&t), 42_000);
        // An inactive customer cannot buy.
        t.conn.execute("UPDATE customer SET credit_allowed = 1, active = 0 WHERE id = ?1", [c]).unwrap();
        assert_eq!(code(sell_to(&t, &karim, "c2", c, vec![line(t.milk, 1.0)], vec![pay("card", 6_500, None)], &Value::Null)), "customer_inactive");
        t.conn.execute("UPDATE customer SET active = 1 WHERE id = ?1", [c]).unwrap();
        // Half credit, half cash: the credit part lowers the debt, the rest in cash.
        let s2 = sell_to(&t, &karim, "c3", c, vec![line(t.coffee, 2.0)], vec![pay("credit", 42_000, None), pay("cash", 0, Some(50_000))], &Value::Null).unwrap();
        assert_eq!(balance(&t), 84_000);
        let ok = approve(&t.conn, &karim, "pos.refund", "2222").unwrap();
        let lines = lines_of(&t, &s2).into_iter().map(|(line_id, qty)| RefundLine { line_id, qty }).collect();
        let r = refund_to(&t.conn, &karim, &RefundIn { uid: "rc".into(), origin_id: s2["id"].as_i64().unwrap(), lines }, None,
                          &json!({ "approval": ok["approval"] })).unwrap();
        assert_eq!((r["credit"].as_i64(), r["cash"].as_i64()), (Some(-42_000), Some(-42_000)));
        assert_eq!(balance(&t), 42_000);
        // A ticket paid by card goes back in cash, the notebook does not move.
        let s3 = sell_to(&t, &t.admin, "c4", c, vec![line(t.milk, 1.0)], vec![pay("card", 6_500, None)], &Value::Null);
        assert!(s3.is_err()); // the admin has no session in this store
        let s3 = sell_to(&t, &karim, "c4", c, vec![line(t.milk, 1.0)], vec![pay("card", 6_500, None)], &Value::Null).unwrap();
        let ok = approve(&t.conn, &karim, "pos.refund", "2222").unwrap();
        let lines = lines_of(&t, &s3).into_iter().map(|(line_id, qty)| RefundLine { line_id, qty }).collect();
        let r = refund_to(&t.conn, &karim, &RefundIn { uid: "rx".into(), origin_id: s3["id"].as_i64().unwrap(), lines }, None,
                          &json!({ "approval": ok["approval"] })).unwrap();
        assert_eq!((r["credit"].as_i64(), r["cash"].as_i64()), (Some(0), Some(-6_500)));
        assert_eq!(balance(&t), 42_000);
        // Payment at the till: into the drawer and the notebook; the statement ends on the balance.
        customer_payment(&t.conn, &karim, c, 12_000, "cash", Some("versement"), None, &Value::Null).unwrap();
        customer_payment(&t.conn, &karim, c, 10_000, "card", None, None, &Value::Null).unwrap();
        assert_eq!(balance(&t), 20_000);
        let x = summary(&t.conn, 1).unwrap();
        assert_eq!(x["customer_payments"], 12_000);
        assert_eq!(x["payments"]["credit"], 42_000 + 42_000 - 42_000);
        let st = crate::customer::statement(&t.conn, c, &None, &None).unwrap();
        let kinds: Vec<&str> = st["entries"].as_array().unwrap().iter().map(|e| e["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, vec!["sale", "sale", "refund", "payment", "payment"]);
        assert_eq!((st["opening"].as_i64(), st["closing"].as_i64()), (Some(0), Some(20_000)));
        assert_eq!(s1["total"], 42_000);
    }

    #[test]
    fn refund_of_a_credit_ticket_goes_back_to_the_debt_first() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        user(&t, "Samira", "manager", "2222");
        open(&t, &karim, 0);
        let c = client(&t, "Ali", "person", 0);
        let balance = |t: &T| of(t, "SELECT balance FROM customer WHERE id = ?1", c);
        let manager = |action: &str| json!({ "approval": approve(&t.conn, &karim, action, "2222").unwrap()["approval"] });
        // 3 coffees = 1 260 DA: 900 DA on credit, 360 DA in cash.
        let s = sell_to(&t, &karim, "k1", c, vec![line(t.coffee, 3.0)], vec![pay("credit", 90_000, None), pay("cash", 0, Some(40_000))], &Value::Null).unwrap();
        let (l, _) = lines_of(&t, &s)[0];
        let one = |uid: &str| RefundIn { uid: uid.into(), origin_id: s["id"].as_i64().unwrap(), lines: vec![RefundLine { line_id: l, qty: 1.0 }] };
        // One coffee back: all of it lowers the debt, nothing in cash.
        let r = refund_to(&t.conn, &karim, &one("k2"), None, &manager("pos.refund")).unwrap();
        assert_eq!((r["credit"].as_i64(), r["cash"].as_i64()), (Some(-42_000), Some(0)));
        assert_eq!(balance(&t), 48_000);
        // The customer pays 300 DA: 180 DA still owed. The next coffee: 180 DA off the debt, the 240 DA left
        // of the credit part need a manager, given in cash or kept as an advance.
        customer_payment(&t.conn, &karim, c, 30_000, "cash", None, None, &Value::Null).unwrap();
        assert_eq!(code(refund_to(&t.conn, &karim, &one("k3"), None, &Value::Null)), "refund_credit_excess:24000");
        assert_eq!(code(refund_to(&t.conn, &karim, &one("k3"), Some("cash"), &manager("pos.refund"))), "approval_required:pos.refund_credit_excess");
        let r = refund_to(&t.conn, &karim, &one("k3"), Some("advance"), &manager("pos.refund_credit_excess")).unwrap();
        assert_eq!((r["credit"].as_i64(), r["cash"].as_i64()), (Some(-42_000), Some(0)));
        assert_eq!(balance(&t), -24_000);
        // The last coffee: 60 DA of credit left, none owed (the customer has an advance): in cash with the
        // manager, with the 360 DA paid in cash.
        assert_eq!(code(refund_to(&t.conn, &karim, &one("k4"), None, &Value::Null)), "refund_credit_excess:6000");
        let r = refund_to(&t.conn, &karim, &one("k4"), Some("cash"), &manager("pos.refund_credit_excess")).unwrap();
        assert_eq!((r["credit"].as_i64(), r["cash"].as_i64()), (Some(0), Some(-42_000)));
        assert_eq!(balance(&t), -24_000);
    }

    #[test]
    fn promotions_on_quote_sale_and_receipt() {
        use crate::catalog::{save_promotion, PromoTarget, Promotion};
        let t = fresh();
        open(&t, &t.admin, 0);
        let promo = |name: &str, kind: &str, value: i64, buy: i64, free: i64, bundle: i64, product: i64, stores: Vec<i64>| {
            save_promotion(&t.conn, &Promotion {
                id: None, name: name.into(), kind: kind.into(), value, buy_qty: buy, free_qty: free, bundle_qty: bundle,
                date_from: None, date_to: None, days: None, time_from: None, time_to: None, active: true, store_ids: stores,
                targets: vec![PromoTarget { kind: "product".into(), target_id: product, name: None }],
            })
            .unwrap()
        };
        promo("Lait -10 %", "percent", 1_000, 0, 0, 0, t.milk, vec![]);
        promo("Lait 3 pour 2", "buy_get", 0, 2, 1, 0, t.milk, vec![]);
        // 3 milks: 10 % = 19,50 DA, one free = 65 DA: the free one wins.
        let q = ticket(&t.conn, 1, None, &[line(t.milk, 3.0)], 0).unwrap();
        assert_eq!((q.lines[0].promo_discount, q.lines[0].total, q.promotions), (6_500, 13_000, 6_500));
        assert_eq!(q.lines[0].promotion.as_deref(), Some("Lait 3 pour 2"));
        // 2 milks: no free one yet, the 10 % applies.
        assert_eq!(ticket(&t.conn, 1, None, &[line(t.milk, 2.0)], 0).unwrap().lines[0].total, 11_700);
        // A price typed by the cashier replaces the promotion.
        let mut typed = line(t.milk, 3.0);
        typed.price = Some(6_000);
        assert_eq!(ticket(&t.conn, 1, None, &[typed], 0).unwrap().lines[0].promo_discount, 0);
        // The cashier's discount comes on top, never beyond what is left.
        let mut d = line(t.milk, 3.0);
        d.discount = 13_001;
        assert!(ticket(&t.conn, 1, None, &[d], 0).is_err());
        // Bundle: 3 coffees for 1 000 DA; a 4th at the normal price. A bundle above the price gives nothing.
        let bundle = promo("Café 3 = 1000", "bundle", 100_000, 0, 0, 3, t.coffee, vec![]);
        assert_eq!(ticket(&t.conn, 1, None, &[line(t.coffee, 4.0)], 0).unwrap().lines[0].total, 142_000);
        t.conn.execute("UPDATE promotion SET value = 200000 WHERE id = ?1", [bundle]).unwrap();
        assert_eq!(ticket(&t.conn, 1, None, &[line(t.coffee, 3.0)], 0).unwrap().lines[0].promo_discount, 0);
        // Fixed amount off each unit, only in store 2: nothing here.
        t.conn.execute("INSERT INTO store (id, name) VALUES (2, 'Autre')", []).unwrap();
        promo("Café -50 DA", "amount", 5_000, 0, 0, 0, t.coffee, vec![2]);
        assert_eq!(ticket(&t.conn, 1, None, &[line(t.coffee, 2.0)], 0).unwrap().lines[0].promo_discount, 0);
        assert_eq!(ticket(&t.conn, 2, None, &[line(t.coffee, 2.0)], 0).unwrap().lines[0].promo_discount, 10_000);
        // The sale computes the same as the quote, and the receipt shows it.
        let s = sell(&t, &t.admin, "p1", vec![line(t.milk, 3.0)], vec![pay("card", 13_000, None)]).unwrap();
        let tk = sale_ticket(&t.conn, s["id"].as_i64().unwrap()).unwrap();
        assert_eq!((tk["lines"][0]["promo_discount"].as_i64(), tk["lines"][0]["promotion"].as_str()), (Some(6_500), Some("Lait 3 pour 2")));
        assert_eq!(summary(&t.conn, 1).unwrap()["promotions"], 6_500);
        // Paying the old price is refused: the server does not trust the screen.
        assert_eq!(code(sell(&t, &t.admin, "p2", vec![line(t.milk, 3.0)], vec![pay("card", 19_500, None)])), "overpaid");
    }

    #[test]
    fn reseller_buys_at_the_wholesale_list_from_the_first_unit() {
        use crate::catalog::{save_price_list, PriceItemInput, PriceList};
        let t = fresh();
        let (list, _) = save_price_list(&t.conn, &PriceList {
            id: None, name: "Gros".into(), kind: "wholesale".into(), store_id: None, customer_id: None,
            date_from: None, date_to: None, active: true,
        }, &[PriceItemInput { product_id: t.coffee, price: 38_000, min_qty: 10.0 }]).unwrap();
        let shop = client(&t, "Épicerie", "reseller", 0);
        t.conn.execute("UPDATE customer SET price_list_id = ?1 WHERE id = ?2", [list, shop]).unwrap();
        let other = client(&t, "Ali", "person", 0);
        assert_eq!(ticket(&t.conn, 1, Some(shop), &[line(t.coffee, 1.0)], 0).unwrap().lines[0].unit_price, 38_000);
        assert_eq!(ticket(&t.conn, 1, Some(other), &[line(t.coffee, 1.0)], 0).unwrap().lines[0].unit_price, 42_000);
        assert_eq!(ticket(&t.conn, 1, Some(other), &[line(t.coffee, 10.0)], 0).unwrap().lines[0].unit_price, 38_000);
    }

    #[test]
    fn invoice_numbers_follow_and_need_a_nif() {
        let t = fresh();
        open(&t, &t.admin, 0);
        let company = client(&t, "Sarl Atlas", "company", 0);
        let person = client(&t, "Ali", "person", 0);
        let s1 = sell_to(&t, &t.admin, "i1", company, vec![line(t.coffee, 2.0), line(t.milk, 1.0)], vec![pay("cash", 0, None)], &Value::Null).unwrap();
        let id1 = s1["id"].as_i64().unwrap();
        let (inv, created) = crate::customer::invoice(&t.conn, &t.admin, id1, None).unwrap();
        assert!(created);
        assert_eq!(inv["number"], 1);
        assert_eq!(inv["ticket"]["total"], 91_500); // 910 DA + 5 DA stamp duty
        assert_eq!(inv["total_words"], "Neuf cent quinze dinars algériens");
        let (again, created) = crate::customer::invoice(&t.conn, &t.admin, id1, None).unwrap();
        assert!(!created);
        assert_eq!(again["number"], 1);
        // A walk-in ticket gets the company chosen at the counter; a person without NIF gets none.
        let s2 = sell(&t, &t.admin, "i2", vec![line(t.milk, 1.0)], vec![pay("card", 6_500, None)]).unwrap();
        let id2 = s2["id"].as_i64().unwrap();
        assert_eq!(code(crate::customer::invoice(&t.conn, &t.admin, id2, None)), "customer_required");
        assert_eq!(code(crate::customer::invoice(&t.conn, &t.admin, id2, Some(person))), "nif_required");
        assert_eq!(crate::customer::invoice(&t.conn, &t.admin, id2, Some(company)).unwrap().0["number"], 2);
    }

    #[test]
    fn stamp_duty_brackets_and_minimum() {
        let t = fresh();
        let s = |da: i64| stamp_duty(&t.conn, da * 100).unwrap();
        assert_eq!(s(300), 0);
        assert_eq!(s(301), 500); // 4 started steps = 4 DA, minimum 5 DA
        assert_eq!(s(1_000), 1_000);
        assert_eq!(s(1_050), 1_100); // 11 started steps
        assert_eq!(s(30_000), 30_000);
        assert_eq!(s(30_100), 301 * 150); // the whole amount takes the second rate
        assert_eq!(s(100_000), 150_000);
        assert_eq!(s(200_000), 400_000);
        t.conn.execute("UPDATE setting SET value = '1000' WHERE key = 'stamp_duty_min'", []).unwrap();
        assert_eq!(s(301), 1_000);
    }

    #[test]
    fn till_settings_are_checked_and_used_by_the_till() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        let run = |ctx: &Ctx, cmd: &str, args: Value| dispatch(&t.conn, ctx, cmd, &args).unwrap();
        assert_eq!(code(run(&karim, "till_settings", json!({}))), "forbidden");
        let mut s: TillSettings = serde_json::from_value(run(&t.admin, "till_settings", json!({})).unwrap()).unwrap();
        assert_eq!((s.stamp_free_up_to, s.stamp_rate_2, s.cash_gap_threshold), (30_000, 150, 20_000));
        assert_eq!(code(run(&karim, "save_till_settings", json!({ "settings": s }))), "forbidden");
        let bad = TillSettings { stamp_limit_2: s.stamp_limit_1, ..s.clone() };
        assert_eq!(code(run(&t.admin, "save_till_settings", json!({ "settings": bad }))), "stamp_brackets_order");
        assert_eq!(code(run(&t.admin, "save_till_settings", json!({ "settings": TillSettings { stamp_step: 0, ..s.clone() } }))), "bad_settings");
        assert_eq!(code(run(&t.admin, "save_till_settings", json!({ "settings": TillSettings { cash_gap_threshold: -1, ..s.clone() } }))), "bad_settings");
        s.stamp_free_up_to = 100_000; // no stamp duty up to 1 000 DA
        s.cash_gap_threshold = 50_000; // 500 DA
        run(&t.admin, "save_till_settings", json!({ "settings": s })).unwrap();
        assert_eq!(till_settings(&t.conn).unwrap(), s);
        assert_eq!(stamp_duty(&t.conn, 42_000).unwrap(), 0);
        let audited: i64 = t.conn.query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'till.settings'", [], |r| r.get(0)).unwrap();
        assert_eq!(audited, 1);
        // A 300 DA gap is now under the limit: no approval.
        open(&t, &karim, 0);
        let z = close_session(&t.conn, &karim, &[Count { denomination: 100, count: 300 }], &Value::Null).unwrap();
        assert_eq!(z["gap"], 30_000);
    }

    #[test]
    fn no_sale_without_open_session() {
        let t = fresh();
        let r = sell(&t, &t.admin, "u1", vec![line(t.milk, 1.0)], vec![pay("cash", 0, None)]);
        assert_eq!(code(r), "no_open_session");
        open(&t, &t.admin, 0);
        assert_eq!(code(open_session(&t.conn, &t.admin, 1, &[])), "session_already_open");
        let karim = user(&t, "Karim", "cashier", "1111");
        assert_eq!(code(open_session(&t.conn, &karim, 1, &[])), "register_busy");
    }

    #[test]
    fn multi_payment_sale_with_change_and_uid_once() {
        let t = fresh();
        open(&t, &t.admin, 0);
        // 2 coffees (840 DA) + 1 milk (65 DA) = 905 DA; 500 DA by card, 405 DA cash + 5 DA stamp duty.
        let lines = vec![line(t.coffee, 2.0), line(t.milk, 1.0)];
        let payments = vec![pay("card", 50_000, None), pay("cash", 0, Some(50_000))];
        let out = sell(&t, &t.admin, "u1", lines.clone(), payments.clone()).unwrap();
        assert_eq!(out["total"], 91_000);
        assert_eq!(out["stamp_duty"], 500);
        assert_eq!(out["change"], 50_000 - 41_000);
        let again = sell(&t, &t.admin, "u1", lines, payments).unwrap();
        assert_eq!(again["id"], out["id"]);
        assert_eq!(again["change"], 9_000);
        let count: i64 = t.conn.query_row("SELECT COUNT(*) FROM sale", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 1);
        assert_eq!(stock(&t, t.coffee), 48.0);
        let unit_cost: i64 = t.conn.query_row("SELECT unit_cost FROM sale_line WHERE product_id = ?1", [t.coffee], |r| r.get(0)).unwrap();
        assert_eq!(unit_cost, 33_600);
        // Too little cash, or too much by card.
        let short = sell(&t, &t.admin, "u2", vec![line(t.milk, 1.0)], vec![pay("cash", 0, Some(1_000))]);
        assert_eq!(code(short), "tendered_short");
        let over = sell(&t, &t.admin, "u3", vec![line(t.milk, 1.0)], vec![pay("card", 7_000, None)]);
        assert_eq!(code(over), "overpaid");
    }

    #[test]
    fn credit_over_limit_needs_a_manager() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        user(&t, "Samira", "manager", "2222");
        open(&t, &karim, 0);
        t.conn.execute("INSERT INTO customer (name, credit_limit) VALUES ('Client', 10000)", []).unwrap();
        let sale = SaleIn {
            uid: "c1".into(), lines: vec![line(t.coffee, 1.0)], customer_id: Some(1), discount: 0,
            payments: vec![pay("credit", 42_000, None)],
        };
        assert_eq!(code(create_sale(&t.conn, &karim, &sale, &Value::Null)), "approval_required:pos.credit_over_limit");
        let ok = approve(&t.conn, &karim, "pos.credit_over_limit", "1234").unwrap();
        create_sale(&t.conn, &karim, &sale, &json!({ "approval": ok["approval"] })).unwrap();
        let balance: i64 = t.conn.query_row("SELECT balance FROM customer WHERE id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(balance, 42_000);
    }

    #[test]
    fn blind_close_expected_gap_and_threshold() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        user(&t, "Samira", "manager", "2222");
        open(&t, &karim, 1_000_000); // 10 000 DA float
        sell(&t, &karim, "s1", vec![line(t.coffee, 1.0)], vec![pay("cash", 0, Some(50_000))]).unwrap(); // 420 + 5 DA
        sell(&t, &karim, "s2", vec![line(t.coffee, 1.0)], vec![pay("card", 42_000, None)]).unwrap();
        t.conn.execute("INSERT INTO customer (name, balance) VALUES ('Client', 30000)", []).unwrap();
        customer_payment(&t.conn, &karim, 1, 20_000, "cash", None, None, &Value::Null).unwrap();
        cash_movement(&t.conn, &t.admin, "out", 1, "x", &Value::Null).unwrap_err(); // admin has no session
        let samira_ok = approve(&t.conn, &karim, "cash.movement", "2222").unwrap();
        cash_movement(&t.conn, &karim, "out", 100_000, "Bank", &json!({ "approval": samira_ok["approval"] })).unwrap();
        let x = x_report(&t.conn, &karim, &Value::Null).unwrap();
        assert!(x.get("expected_cash").is_none());
        // 10 000 + 425 + 200 - 1 000 = 9 625 DA expected; counted 9 300 DA: gap -325 DA, above 200 DA.
        let counts = [Count { denomination: 10_000, count: 93 }];
        assert_eq!(code(close_session(&t.conn, &karim, &counts, &Value::Null)), "approval_required:cash.close_with_gap");
        let ok = approve(&t.conn, &karim, "cash.close_with_gap", "2222").unwrap();
        let z = close_session(&t.conn, &karim, &counts, &json!({ "approval": ok["approval"] })).unwrap();
        assert_eq!(z["expected_cash"], 962_500);
        assert_eq!(z["gap"], -32_500);
        assert_eq!(z["number"], 1);
        assert_eq!(z["gap_approved_by"], "Samira");
        assert_eq!(z["payments"]["card"], 42_000);
        assert_eq!(z["stamp_duty"], 500);
        // A small gap closes without approval.
        open(&t, &karim, 0);
        let z2 = close_session(&t.conn, &karim, &[Count { denomination: 100, count: 50 }], &Value::Null).unwrap();
        assert_eq!((z2["number"].as_i64(), z2["gap"].as_i64()), (Some(2), Some(5_000)));
        assert_eq!(code(sell(&t, &karim, "s3", vec![line(t.milk, 1.0)], vec![pay("card", 6_500, None)])), "no_open_session");
    }

    #[test]
    fn cashier_takes_over_a_forgotten_till() {
        let t = fresh();
        crate::db::set_clock(Some(at("2026-06-10 08:00:00")));
        let karim = user(&t, "Karim", "cashier", "1111");
        let amina = user(&t, "Amina", "cashier", "4444");
        open(&t, &karim, 10_000);
        assert_eq!(code(open_session(&t.conn, &amina, 1, &[])), "register_busy");
        crate::db::set_clock(Some(at("2026-06-10 09:00:00")));
        let counts = [Count { denomination: 100, count: 100 }];
        let out = take_over_session(&t.conn, &amina, 1, &counts, &Value::Null).unwrap();
        assert_eq!(out["z"]["gap"], 0);
        assert_eq!(out["z"]["closed_by"], "Amina");
        assert!(my_session(&t.conn, &karim).unwrap().is_none());
        let mine = my_session(&t.conn, &amina).unwrap().unwrap();
        assert_eq!(mine.id, out["session_id"].as_i64().unwrap());
        assert_eq!(code(take_over_session(&t.conn, &amina, 1, &counts, &Value::Null)), "session_already_open");
        let samira = user(&t, "Samira", "manager", "2222");
        take_over_session(&t.conn, &samira, 1, &counts, &Value::Null).unwrap();
        close_session(&t.conn, &samira, &counts, &Value::Null).unwrap();
        assert_eq!(code(take_over_session(&t.conn, &karim, 1, &counts, &Value::Null)), "register_not_busy");
        crate::db::set_clock(None);
    }

    #[test]
    fn z_report_splits_tva_by_rate() {
        let t = fresh();
        open(&t, &t.admin, 0);
        // 420 DA at 19 % and 2 x 65 DA at 9 %, ticket discount 55 DA spread by amount.
        create_sale(&t.conn, &t.admin, &SaleIn {
            uid: "t1".into(), lines: vec![line(t.coffee, 1.0), line(t.milk, 2.0)], customer_id: None,
            discount: 5_500, payments: vec![pay("card", 49_500, None)],
        }, &Value::Null)
        .unwrap();
        let z = close_session(&t.conn, &t.admin, &[], &Value::Null).unwrap();
        let tva = z["tva"].as_array().unwrap();
        assert_eq!(tva[0]["rate"], 9);
        assert_eq!(tva[0]["total"], 13_000 - 1_300);
        assert_eq!(tva[0]["tva"], 966); // 11 700 x 9 / 109
        assert_eq!(tva[1]["rate"], 19);
        assert_eq!(tva[1]["total"], 42_000 - 4_200);
        assert_eq!(tva[1]["tva"], 6_035); // 37 800 x 19 / 119
        assert_eq!(z["discounts"], 5_500);
    }

    #[test]
    fn refund_of_a_line_sold_from_two_lots_goes_back_to_its_lots() {
        use crate::stock::{save_receipt, validate_receipt, ReceiptInput, ReceiptLineInput};
        let t = fresh();
        t.conn.execute("UPDATE product_template SET track_lots = 1 WHERE id = (SELECT template_id FROM product WHERE id = ?1)", [t.milk]).unwrap();
        let lot_line = |qty: f64, code: &str, expiry: &str| ReceiptLineInput {
            product_id: t.milk, qty, unit_cost: 50, lot_code: Some(code.into()), expiry: Some(expiry.into()), tva_rate: Some(0), ..Default::default()
        };
        let receipt = save_receipt(&t.conn, 1, None, &ReceiptInput {
            supplier: Some("Sarl X".into()), lines: vec![lot_line(2.0, "DEC", "2026-12-20"), lot_line(5.0, "JAN", "2027-01-10")], ..Default::default()
        })
        .unwrap();
        validate_receipt(&t.conn, 1, None, receipt).unwrap();
        let on_lot = |code: &str| -> f64 {
            t.conn.query_row("SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q LEFT JOIN lot ON lot.id = q.lot_id
                              WHERE q.product_id = ?1 AND COALESCE(lot.code, '') = ?2", params![t.milk, code], |r| r.get(0)).unwrap()
        };
        let off_lot = on_lot("");
        open(&t, &t.admin, 0);
        let sale = sell(&t, &t.admin, "s1", vec![line(t.milk, 3.0)], vec![pay("card", 19_500, None)]).unwrap();
        let line_id: i64 = t.conn.query_row("SELECT id FROM sale_line WHERE sale_id = ?1", [sale["id"].as_i64()], |r| r.get(0)).unwrap();
        assert_eq!((on_lot("DEC"), on_lot("JAN")), (0.0, 4.0));
        let input = |uid: &str, qty: f64| RefundIn { uid: uid.into(), origin_id: sale["id"].as_i64().unwrap(), lines: vec![RefundLine { line_id, qty }] };
        refund(&t.conn, &t.admin, &input("r1", 1.0), &Value::Null).unwrap();
        assert_eq!((on_lot("DEC"), on_lot("JAN"), on_lot("")), (0.0, 5.0, off_lot));
        refund(&t.conn, &t.admin, &input("r2", 2.0), &Value::Null).unwrap();
        assert_eq!((on_lot("DEC"), on_lot("JAN"), on_lot("")), (2.0, 5.0, off_lot));
    }

    #[test]
    fn refund_limits_and_stock_back() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        user(&t, "Samira", "manager", "2222");
        open(&t, &karim, 0);
        let sale = sell(&t, &karim, "s1", vec![line(t.milk, 3.0)], vec![pay("card", 19_500, None)]).unwrap();
        let line_id: i64 = t.conn.query_row("SELECT id FROM sale_line WHERE sale_id = ?1", [sale["id"].as_i64()], |r| r.get(0)).unwrap();
        assert_eq!(stock(&t, t.milk), 47.0);
        let input = |uid: &str, qty: f64| RefundIn { uid: uid.into(), origin_id: sale["id"].as_i64().unwrap(), lines: vec![RefundLine { line_id, qty }] };
        assert_eq!(code(refund(&t.conn, &karim, &input("r1", 2.0), &Value::Null)), "approval_required:pos.refund");
        let ok = approve(&t.conn, &karim, "pos.refund", "2222").unwrap();
        let r = refund(&t.conn, &karim, &input("r1", 2.0), &json!({ "approval": ok["approval"] })).unwrap();
        assert_eq!(r["total"], -13_000);
        assert_eq!(stock(&t, t.milk), 49.0);
        let ok = approve(&t.conn, &karim, "pos.refund", "2222").unwrap();
        assert_eq!(code(refund(&t.conn, &karim, &input("r2", 2.0), &json!({ "approval": ok["approval"] }))), "refund_qty_exceeded");
        let x = summary(&t.conn, 1).unwrap();
        assert_eq!(x["cash_refunds"], -13_000);
        assert_eq!(x["expected_cash"], -13_000);
        assert_eq!(x["net_total"], 6_500);
    }

    #[test]
    fn discount_approved_once_for_the_ticket() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        user(&t, "Samira", "manager", "2222");
        open(&t, &karim, 0);
        let mut l = line(t.milk, 1.0);
        l.price = Some(5_000);
        let sale = SaleIn { uid: "d1".into(), lines: vec![l], customer_id: None, discount: 0, payments: vec![pay("card", 5_000, None)] };
        assert_eq!(code(create_sale(&t.conn, &karim, &sale, &Value::Null)), "approval_required:pos.price_override");
        let ok = approve(&t.conn, &karim, "pos.price_override", "2222").unwrap();
        authorize(&t.conn, &karim, "pos.price_override", "d1", Value::Null, &json!({ "approval": ok["approval"] })).unwrap();
        assert_eq!(create_sale(&t.conn, &karim, &sale, &Value::Null).unwrap()["total"], 5_000);
    }

    #[test]
    fn a_barcode_typed_as_quantity_is_refused() {
        let t = fresh();
        open(&t, &t.admin, 0);
        assert_eq!(code(sell(&t, &t.admin, "q1", vec![line(t.milk, 6_130_000_000_011.0)], vec![pay("cash", 0, None)])), "qty_too_big");
        assert!(sell(&t, &t.admin, "q2", vec![line(t.milk, MAX_LINE_QTY)], vec![pay("cash", 0, None)]).is_ok());
    }

    #[test]
    fn each_deleted_line_needs_its_own_approval() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        user(&t, "Samira", "manager", "2222");
        open(&t, &karim, 0);
        let ok = approve(&t.conn, &karim, "pos.delete_line", "2222").unwrap();
        authorize(&t.conn, &karim, "pos.delete_line", "x1", Value::Null, &json!({ "approval": ok["approval"] })).unwrap();
        assert_eq!(code(authorize(&t.conn, &karim, "pos.delete_line", "x1", Value::Null, &Value::Null)), "approval_required:pos.delete_line");
        assert_eq!(code(authorize(&t.conn, &karim, "pos.cancel_sale", "x1", Value::Null, &Value::Null)), "approval_required:pos.cancel_sale");
    }

    // Tomatoes at 120 DA/kg, scale code 00042.
    fn tomatoes(t: &T) -> i64 {
        use crate::catalog::{save_template, PackCode, Template, Variant};
        let tpl = Template {
            id: None, name: "Tomates".into(), name_ar: None, category_id: None, brand_id: None, tva_rate: 0,
            uom: "kg".into(), by_weight: true, track_lots: false, max_price: None, image: None, active: true,
        };
        let v = Variant {
            id: None, value_ids: vec![], sale_price: 12_000, cost_price: 9_000, scale_code: Some("00042".into()), active: true,
            barcodes: vec![PackCode { code: "TOMATE".into(), qty: 1.0, label: None }], initial_qty: 20.0,
            name: String::new(), stock_qty: 0.0, net_qty: None, net_uom: None, max_price: None,
        };
        let (tid, _) = save_template(&t.conn, &tpl, &[v], Some(1), None).unwrap();
        t.conn.query_row("SELECT id FROM product WHERE template_id = ?1", [tid], |r| r.get(0)).unwrap()
    }

    #[test]
    fn weighed_articles_take_grams_and_pieces_stay_whole() {
        let t = fresh();
        let tomato = tomatoes(&t);
        open(&t, &t.admin, 0);
        let q = ticket(&t.conn, 1, None, &[line(tomato, 0.755)], 0).unwrap();
        assert_eq!(q.lines[0].total, 9_060); // 120 DA x 0.755 kg
        assert!(matches!(ticket(&t.conn, 1, None, &[line(t.milk, 1.5)], 0), Err(crate::db::Error::User(c)) if c == "whole_qty"));
        assert_eq!(code(sell(&t, &t.admin, "w1", vec![line(t.milk, 0.5)], vec![pay("cash", 0, None)])), "whole_qty");
        let sale = sell(&t, &t.admin, "w2", vec![line(tomato, 1.25), line(t.milk, 2.0)], vec![pay("cash", 0, None)]).unwrap();
        assert!((stock(&t, tomato) - 18.75).abs() < 1e-9);

        // A weight label keeps working: prefix 21, scale code, 01250 g.
        let label = crate::catalog::ean13("210004201250");
        let hit = crate::catalog::scan(&t.conn, &label).unwrap().unwrap();
        assert!(hit.by_weight && hit.weighed && (hit.qty - 1.25).abs() < 1e-9);
        // Its own code has no weight: the till asks for it.
        assert!(!crate::catalog::scan(&t.conn, "TOMATE").unwrap().unwrap().weighed);

        // Search shows the price per kg.
        let found = till_search(&t.conn, Some(1), "toma").unwrap();
        assert_eq!((found[0]["price"].as_i64(), found[0]["by_weight"].as_bool()), (Some(12_000), Some(true)));

        // Refunds of a piece article stay whole too.
        let milk_line: i64 = t.conn
            .query_row("SELECT id FROM sale_line WHERE sale_id = ?1 AND product_id = ?2", params![sale["id"].as_i64(), t.milk], |r| r.get(0))
            .unwrap();
        let r = RefundIn { uid: "wr".into(), origin_id: sale["id"].as_i64().unwrap(), lines: vec![RefundLine { line_id: milk_line, qty: 0.5 }] };
        assert_eq!(code(refund(&t.conn, &t.admin, &r, &Value::Null)), "whole_qty");
    }

    fn at(s: &str) -> chrono::NaiveDateTime {
        chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn a_till_in_use_needs_a_manager_to_be_taken_over() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        let amina = user(&t, "Amina", "cashier", "4444");
        user(&t, "Samira", "manager", "2222");
        let counts = [Count { denomination: 100, count: 100 }];
        crate::db::set_clock(Some(at("2026-06-10 10:00:00")));
        open(&t, &karim, 100_000);
        crate::db::set_clock(Some(at("2026-06-10 10:29:00")));
        let state = till_state(&t.conn, &amina).unwrap();
        assert_eq!(state["registers"][0]["in_use"], true);
        assert_eq!(code(take_over_session(&t.conn, &amina, 1, &counts, &Value::Null)), "approval_required:cash.take_over_active");
        assert_eq!(code(approve(&t.conn, &amina, "cash.take_over_active", "4444")), "bad_pin"); // a cashier cannot approve
        let ok = approve(&t.conn, &amina, "cash.take_over_active", "2222").unwrap();
        // The drawer is empty (1 000 DA missing): the same approval covers the gap.
        let out = take_over_session(&t.conn, &amina, 1, &[], &json!({ "approval": ok["approval"] })).unwrap();
        assert_eq!((out["z"]["closed_by"].as_str(), out["z"]["gap"].as_i64()), (Some("Amina"), Some(-100_000)));
        assert_eq!(out["z"]["gap_approved_by"], "Samira");
        let (approver, details): (Option<String>, String) = t.conn
            .query_row("SELECT u.name, a.details FROM audit_log a LEFT JOIN app_user u ON u.id = a.approved_by
                        WHERE a.action = 'cash.session_takeover' ORDER BY a.id DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(approver.as_deref(), Some("Samira"));
        assert!(details.contains("\"in_use\":true"));

        // Forgotten: nothing for 30 minutes, neither on the session nor from its cashier.
        let a_session = my_session(&t.conn, &amina).unwrap().unwrap().id;
        t.conn.execute("UPDATE auth_session SET last_seen = '2026-06-10 10:29:00' WHERE user_id = ?1", [amina.user_id]).unwrap();
        crate::db::set_clock(Some(at("2026-06-10 10:58:00")));
        assert!(in_use(&t.conn, a_session).unwrap().0);
        crate::db::set_clock(Some(at("2026-06-10 11:00:00")));
        assert!(!in_use(&t.conn, a_session).unwrap().0);
        let out = take_over_session(&t.conn, &karim, 1, &counts, &Value::Null).unwrap();
        // Left open yesterday: free even if its cashier was seen a moment ago.
        let k_session = out["session_id"].as_i64().unwrap();
        crate::db::set_clock(Some(at("2026-06-11 08:00:00")));
        t.conn.execute("UPDATE auth_session SET last_seen = '2026-06-11 07:59:00' WHERE user_id = ?1", [karim.user_id]).unwrap();
        assert!(!in_use(&t.conn, k_session).unwrap().0);
        take_over_session(&t.conn, &amina, 1, &counts, &Value::Null).unwrap();
        crate::db::set_clock(None);
    }

    #[test]
    fn customer_payments_by_card_and_edahabia_show_in_x_and_z() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        open(&t, &karim, 0);
        let c = client(&t, "Ali", "person", 0);
        t.conn.execute("UPDATE customer SET balance = 100000 WHERE id = ?1", [c]).unwrap();
        sell(&t, &karim, "s1", vec![line(t.milk, 1.0)], vec![pay("card", 6_500, None)]).unwrap();
        for (amount, method) in [(20_000, "card"), (15_000, "edahabia"), (5_000, "baridimob"), (3_000, "cash"), (2_000, "card")] {
            customer_payment(&t.conn, &karim, c, amount, method, None, None, &Value::Null).unwrap();
        }
        let x = x_report(&t.conn, &karim, &Value::Null).unwrap();
        assert_eq!(x["customer_payments_by_method"], json!({ "baridimob": 5_000, "card": 22_000, "cash": 3_000, "edahabia": 15_000 }));
        assert_eq!(x["customer_payments_total"], 45_000);
        // Only cash goes into the drawer; sales by method stay sales only.
        assert_eq!(x["customer_payments"], 3_000);
        assert_eq!(x["payments"]["card"], 6_500);
        // Same figures as SQL on the notebook and the drawer table.
        let sid = my_session(&t.conn, &karim).unwrap().unwrap().id;
        let total = of(&t, "SELECT -SUM(amount) FROM customer_entry WHERE kind = 'payment' AND session_id = ?1", sid);
        let cash = of(&t, "SELECT SUM(amount) FROM cash_customer_payment WHERE session_id = ?1", sid);
        assert_eq!((total, cash), (45_000, 3_000));
        assert_eq!(of(&t, "SELECT balance FROM customer WHERE id = ?1", c), 55_000);
        let z = close_session(&t.conn, &karim, &[Count { denomination: 100, count: 30 }], &Value::Null).unwrap();
        assert_eq!(z["customer_payments_by_method"], x["customer_payments_by_method"]);
        assert_eq!((z["expected_cash"].as_i64(), z["gap"].as_i64()), (Some(3_000), Some(0)));
        let frozen = z_report(&t.conn, &t.admin, z["number"].as_i64().unwrap()).unwrap();
        assert_eq!(frozen["customer_payments_total"], 45_000);
    }

    #[test]
    fn a_manager_approves_credit_over_the_limit() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        let samira = user(&t, "Samira", "manager", "2222");
        assert!(samira.can("pos.credit_over_limit"));
        let c = client(&t, "Ali", "person", 10_000);
        t.conn.execute("UPDATE customer SET credit_allowed = 1 WHERE id = ?1", [c]).unwrap();
        open(&t, &karim, 0);
        let credit = || vec![pay("credit", 42_000, None)];
        assert_eq!(code(sell_to(&t, &karim, "c1", c, vec![line(t.coffee, 1.0)], credit(), &Value::Null)),
                   "approval_required:pos.credit_over_limit");
        // The ticket screen asks first (till_authorize), the sale uses that approval and keeps its approver.
        let ok = approve(&t.conn, &karim, "pos.credit_over_limit", "2222").unwrap();
        assert_eq!(ok["approver"], "Samira");
        authorize(&t.conn, &karim, "pos.credit_over_limit", "c1", Value::Null, &json!({ "approval": ok["approval"] })).unwrap();
        // A new request: nothing left from the approval above in this context.
        let karim = session(&t.conn, login_pin(&t.conn, karim.user_id, "1111").unwrap()["token"].as_str().unwrap()).unwrap();
        let sale = sell_to(&t, &karim, "c1", c, vec![line(t.coffee, 1.0)], credit(), &Value::Null).unwrap();
        let audit = |action: &str| -> (Option<String>, Option<String>) {
            t.conn.query_row(
                "SELECT u.name, a.details FROM audit_log a LEFT JOIN app_user u ON u.id = a.approved_by
                 WHERE a.action = ?1 ORDER BY a.id DESC LIMIT 1", [action], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
        };
        assert_eq!(audit("approval.granted").0.as_deref(), Some("Samira"));
        assert_eq!(audit("pos.credit_over_limit").0.as_deref(), Some("Samira"));
        let (approver, details) = audit("sale.create");
        assert_eq!(approver.as_deref(), Some("Samira"));
        assert!(details.unwrap().contains("\"credit_over_limit\":true"));
        assert_eq!(of(&t, "SELECT balance FROM customer WHERE id = ?1", c), 42_000);
        assert!(sale["id"].as_i64().is_some());
        // The manager sells over the limit herself, without anyone's PIN.
        t.conn.execute("UPDATE cash_session SET state = 'closed' WHERE state = 'open'", []).unwrap();
        open(&t, &samira, 0);
        sell_to(&t, &samira, "c2", c, vec![line(t.coffee, 1.0)], credit(), &Value::Null).unwrap();
        assert_eq!(of(&t, "SELECT balance FROM customer WHERE id = ?1", c), 84_000);
    }

    #[test]
    fn manager_default_moves_to_yes_once_on_existing_databases() {
        let t = fresh();
        let set = |v: &str| t.conn.execute(
            "UPDATE role_permission SET value = ?1 WHERE action = 'pos.credit_over_limit'
               AND role_id = (SELECT id FROM role WHERE code = 'manager')", [v]).unwrap();
        let value = || t.conn.query_row(
            "SELECT value FROM role_permission WHERE action = 'pos.credit_over_limit'
               AND role_id = (SELECT id FROM role WHERE code = 'manager')", [], |r| r.get::<_, String>(0)).unwrap();
        // A database from before the change: old default, no done flag.
        set("approval");
        t.conn.execute("DELETE FROM setting WHERE key = 'perm_default_manager_credit_over_limit'", []).unwrap();
        crate::auth::ensure_roles(&t.conn).unwrap();
        assert_eq!(value(), "yes");
        // Set back by the admin afterwards: kept.
        set("approval");
        crate::auth::ensure_roles(&t.conn).unwrap();
        assert_eq!(value(), "approval");
    }

    #[test]
    fn office_cash_payment_goes_to_the_safe_or_into_an_open_till() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        let samira = user(&t, "Samira", "manager", "2222");
        let c = client(&t, "Ali", "person", 0);
        t.conn.execute("UPDATE customer SET balance = 50000 WHERE id = ?1", [c]).unwrap();
        // No till open: the safe or the bank.
        let pay = |amount: i64, method: &str, till: Option<i64>| customer_payment(&t.conn, &samira, c, amount, method, None, till, &Value::Null);
        pay(10_000, "cash", None).unwrap();
        assert_eq!(of(&t, "SELECT COUNT(*) FROM cash_customer_payment WHERE ?1 > 0", 1), 0);
        let sid = open(&t, &karim, 5_000);
        let tills = run(&t.conn, &samira, "customer_payment_tills", &json!({})).unwrap().unwrap();
        assert_eq!((tills[0]["session_id"].as_i64(), tills[0]["cash"].as_i64()), (Some(sid), Some(5_000)));
        assert_eq!(code(pay(1_000, "card", Some(sid))), "bad_payment");
        assert_eq!(code(pay(1_000, "cash", Some(sid + 99))), "till_closed");
        pay(15_000, "cash", Some(sid)).unwrap();
        // A cash-in on Karim's session: his drawer, X report and the notebook agree.
        assert_eq!(of(&t, "SELECT SUM(amount) FROM cash_customer_payment WHERE session_id = ?1", sid), 15_000);
        assert_eq!(of(&t, "SELECT COUNT(*) FROM customer_entry WHERE session_id = ?1 AND kind = 'payment'", sid), 1);
        let tills = run(&t.conn, &samira, "customer_payment_tills", &json!({})).unwrap().unwrap();
        assert_eq!(tills[0]["cash"], 20_000);
        let z = close_session(&t.conn, &karim, &[Count { denomination: 100, count: 200 }], &Value::Null).unwrap();
        assert_eq!((z["customer_payments"].as_i64(), z["expected_cash"].as_i64(), z["gap"].as_i64()), (Some(15_000), Some(20_000), Some(0)));
        assert_eq!(of(&t, "SELECT balance FROM customer WHERE id = ?1", c), 25_000);
        let details: String = t.conn
            .query_row("SELECT details FROM audit_log WHERE action = 'customer.payment' ORDER BY id DESC LIMIT 1", [], |r| r.get(0))
            .unwrap();
        assert!(details.contains(&format!("\"session_id\":{sid}")) && details.contains("\"to_till\":true"));
        // Closed now: refused.
        assert_eq!(code(pay(1_000, "cash", Some(sid))), "till_closed");
    }

    #[test]
    fn auto_print_is_on_by_default_and_set_per_register() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        let samira = user(&t, "Samira", "manager", "2222");
        assert!(auto_print(&t.conn, 1).unwrap());
        assert_eq!(code(set_auto_print(&t.conn, &karim, 1, false, &Value::Null)), "forbidden");
        set_auto_print(&t.conn, &samira, 1, false, &Value::Null).unwrap();
        assert!(!auto_print(&t.conn, 1).unwrap() && auto_print(&t.conn, 2).unwrap_or(true));
        open(&t, &karim, 0);
        assert_eq!(till_state(&t.conn, &karim).unwrap()["session"]["auto_print"], false);
    }

    #[test]
    fn a_typed_price_stays_under_the_legal_maximum() {
        let t = fresh();
        let samira = user(&t, "Samira", "manager", "2222");
        open(&t, &samira, 0);
        t.conn.execute("UPDATE product SET max_price = 45_000 WHERE id = ?1", [t.coffee]).unwrap();
        let priced = |price: i64| LineIn { price: Some(price), ..line(t.coffee, 1.0) };
        assert!(matches!(ticket(&t.conn, 1, None, &[priced(46_000)], 0), Err(crate::db::Error::User(c)) if c == "sale_above_max_price"));
        assert_eq!(code(sell(&t, &samira, "m1", vec![priced(46_000)], vec![pay("card", 46_000, None)])), "sale_above_max_price");
        sell(&t, &samira, "m2", vec![priced(45_000)], vec![pay("card", 45_000, None)]).unwrap();
        // The scanned list price is not a typed price: unchanged rule.
        sell(&t, &samira, "m3", vec![line(t.coffee, 1.0)], vec![pay("card", 42_000, None)]).unwrap();
    }

    // "Pose verre trempé" at 300 DA (cost 50 DA), a service: sold and refunded with a product, never in the stock.
    #[test]
    fn a_service_sells_and_refunds_without_stock() {
        use crate::catalog::{set_service, write_template, PackCode, Template, Variant};
        let t = fresh();
        let tpl = Template {
            id: None, name: "Pose verre trempé".into(), name_ar: None, category_id: None, brand_id: None, tva_rate: 19,
            uom: "unit".into(), by_weight: false, track_lots: false, max_price: None, image: None, active: true,
        };
        let v = Variant {
            id: None, value_ids: vec![], sale_price: 30_000, cost_price: 5_000, scale_code: None, active: true,
            barcodes: vec![PackCode { code: "POSE".into(), qty: 1.0, label: None }], initial_qty: 0.0,
            name: String::new(), stock_qty: 0.0, net_qty: None, net_uom: None, max_price: None,
        };
        let (tid, _) = write_template(&t.conn, &tpl, &[v], Some(1), None).unwrap();
        set_service(&t.conn, tid, true, &[]).unwrap();
        let pose: i64 = t.conn.query_row("SELECT id FROM product WHERE template_id = ?1", [tid], |r| r.get(0)).unwrap();
        open(&t, &t.admin, 0);
        let sale = sell(&t, &t.admin, "sv1", vec![line(pose, 2.0), line(t.milk, 1.0)], vec![pay("card", 66_500, None)]).unwrap();
        assert_eq!((stock(&t, pose), stock(&t, t.milk)), (0.0, 49.0));
        let moves = |p: i64| of(&t, "SELECT COUNT(*) FROM stock_move WHERE product_id = ?1", p);
        assert_eq!(moves(pose), 0);
        // In the sales, VAT and margin like any line: 2 × 300 DA at 19 %, cost 50 DA.
        let (total, cost): (i64, i64) = t.conn.query_row(
            "SELECT total, unit_cost FROM sale_line WHERE product_id = ?1", [pose], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((total, cost), (60_000, 5_000));
        let z = summary(&t.conn, 1).unwrap();
        assert!(z["tva"].as_array().unwrap().iter().any(|r| r["rate"] == 19 && r["total"] == 60_000), "{z}");
        refund_all(&t, &t.admin, "sv2", &sale, None).unwrap();
        assert_eq!((stock(&t, pose), stock(&t, t.milk), moves(pose)), (0.0, 50.0, 0));
        // Never in the stock screens, never on a stock document.
        let levels = crate::stock::stock_levels(&t.conn, 1, "", "", "2026-01-01").unwrap();
        assert!(!levels.iter().any(|l| l["product_id"] == pose) && levels.iter().any(|l| l["product_id"] == t.milk));
        let found = till_search(&t.conn, Some(1), "verre").unwrap();
        assert_eq!(found[0]["service"], true);
        let receipt = crate::stock::ReceiptInput {
            lines: vec![crate::stock::ReceiptLineInput { product_id: pose, qty: 1.0, ..Default::default() }],
            ..Default::default()
        };
        assert_eq!(code(crate::stock::save_receipt(&t.conn, 1, None, &receipt)), "service_no_stock:Pose verre trempé");
        assert_eq!(code(crate::stock::adjust(&t.conn, 1, None, pose, 1.0, "correction", None)), "service_no_stock:Pose verre trempé");
    }

    // ---------- exchanges ----------

    fn all_back(t: &T, sale: &Value) -> Vec<RefundLine> {
        lines_of(t, sale).into_iter().map(|(line_id, qty)| RefundLine { line_id, qty }).collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn swap(t: &T, ctx: &Ctx, uid: &str, origin: &Value, back: Vec<RefundLine>, lines: Vec<LineIn>, customer_id: Option<i64>,
            payments: Vec<PaymentIn>, back_to: Option<&str>, args: &Value) -> Result<Value> {
        exchange(&t.conn, ctx, &RefundIn { uid: format!("{uid}-back"), origin_id: origin["id"].as_i64().unwrap(), lines: back },
                 &SaleIn { uid: uid.into(), lines, customer_id, discount: 0, payments }, back_to, args)
    }

    fn methods(t: &T, sale_id: i64) -> Vec<(String, i64)> {
        t.conn
            .prepare("SELECT method, amount FROM sale_payment WHERE sale_id = ?1 ORDER BY id").unwrap()
            .query_map([sale_id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
            .collect::<rusqlite::Result<_>>().unwrap()
    }

    fn pairs(v: &[(&str, i64)]) -> Vec<(String, i64)> {
        v.iter().map(|(m, a)| (m.to_string(), *a)).collect()
    }

    #[test]
    fn even_exchange_moves_no_money_and_counts_as_refund_and_sale() {
        let t = fresh();
        open(&t, &t.admin, 10_000);
        let s = sell(&t, &t.admin, "e1", vec![line(t.coffee, 1.0)], vec![pay("card", 42_000, None)]).unwrap();
        let before = stock(&t, t.coffee);
        let q = exchange_quote(&t.conn, &t.admin, &json!({ "refund": { "origin_id": s["id"], "lines": [{ "line_id": lines_of(&t, &s)[0].0, "qty": 1 }] },
                                                          "sale": { "lines": [{ "product_id": t.coffee, "qty": 1 }], "customer_id": null } })).unwrap();
        assert_eq!((q["returned"].as_i64(), q["goods"].as_i64(), q["difference"].as_i64()), (Some(42_000), Some(42_000), Some(0)));
        assert_eq!(code(swap(&t, &t.admin, "x1", &s, all_back(&t, &s), vec![], None, vec![], None, &Value::Null)), "empty_cart");
        let x = swap(&t, &t.admin, "x1", &s, all_back(&t, &s), vec![line(t.coffee, 1.0)], None, vec![], None, &Value::Null).unwrap();
        assert_eq!((x["difference"].as_i64(), x["cash_back"].as_i64(), x["change"].as_i64()), (Some(0), Some(0), Some(0)));
        let (sale_id, back_id) = (x["id"].as_i64().unwrap(), x["refund_id"].as_i64().unwrap());
        assert_eq!(methods(&t, back_id), pairs(&[("voucher", -42_000)]));
        assert_eq!(methods(&t, sale_id), pairs(&[("voucher", 42_000)]));
        assert_eq!(stock(&t, t.coffee), before);
        // Sent again (network retry): the same exchange, written once.
        let again = swap(&t, &t.admin, "x1", &s, all_back(&t, &s), vec![line(t.coffee, 1.0)], None, vec![], None, &Value::Null).unwrap();
        assert_eq!(again["id"], x["id"]);
        // The returned line is used: nothing left to give back.
        assert_eq!(code(swap(&t, &t.admin, "x2", &s, all_back(&t, &s), vec![line(t.milk, 1.0)], None, vec![], None, &Value::Null)), "refund_qty_exceeded");
        // The ticket prints both parts.
        let ticket = sale_ticket(&t.conn, sale_id).unwrap();
        assert_eq!((ticket["returned"]["id"].as_i64(), ticket["returned"]["origin_id"].as_i64()), (Some(back_id), s["id"].as_i64()));
        // X/Z: one sale + one refund + one exchange; the money is the card of the first ticket only.
        let z = summary(&t.conn, 1).unwrap();
        assert_eq!((z["tickets"].as_i64(), z["refunds_count"].as_i64(), z["exchanges"].as_i64()), (Some(2), Some(1), Some(1)));
        assert_eq!((z["net_total"].as_i64(), z["payments"]["voucher"].as_i64(), z["payments"]["card"].as_i64()), (Some(42_000), Some(0), Some(42_000)));
        assert_eq!(z["expected_cash"].as_i64(), Some(10_000));
        let tva: i64 = z["tva"].as_array().unwrap().iter().map(|r| r["total"].as_i64().unwrap()).sum();
        assert_eq!(tva, 42_000);
    }

    #[test]
    fn exchange_where_the_customer_pays_the_difference() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        user(&t, "Samira", "manager", "2222");
        open(&t, &karim, 0);
        let s = sell(&t, &karim, "p1", vec![line(t.milk, 1.0)], vec![pay("cash", 0, Some(6_500))]).unwrap();
        let back = || all_back(&t, &s);
        // A refund needs a manager for a cashier: so does an exchange.
        let cash = vec![pay("cash", 0, Some(40_000))];
        assert_eq!(code(swap(&t, &karim, "p2", &s, back(), vec![line(t.coffee, 1.0)], None, vec![], None, &Value::Null)), "payment_short");
        assert_eq!(code(swap(&t, &karim, "p2", &s, back(), vec![line(t.coffee, 1.0)], None, cash.clone(), None, &Value::Null)), "approval_required:pos.refund");
        let ok = json!({ "approval": approve(&t.conn, &karim, "pos.refund", "2222").unwrap()["approval"] });
        // 420 DA − 65 DA = 355 DA in cash, plus the stamp duty on that cash (minimum 5 DA).
        let x = swap(&t, &karim, "p2", &s, back(), vec![line(t.coffee, 1.0)], None, cash, None, &ok).unwrap();
        assert_eq!((x["difference"].as_i64(), x["stamp_duty"].as_i64(), x["change"].as_i64()), (Some(35_500), Some(500), Some(4_000)));
        assert_eq!(methods(&t, x["refund_id"].as_i64().unwrap()), pairs(&[("voucher", -6_500)]));
        assert_eq!(methods(&t, x["id"].as_i64().unwrap()), pairs(&[("voucher", 6_500), ("cash", 36_000)]));
        let z = summary(&t.conn, 1).unwrap();
        assert_eq!((z["net_total"].as_i64(), z["expected_cash"].as_i64()), (Some(6_500 + 36_000), Some(6_500 + 36_000)));
        assert_eq!((z["sales_total"].as_i64(), z["refunds_total"].as_i64()), (Some(6_500 + 42_500), Some(-6_500)));
    }

    #[test]
    fn exchange_where_the_customer_gets_money_back() {
        let t = fresh();
        open(&t, &t.admin, 0);
        // 420 DA in cash + 5 DA of stamp duty.
        let s1 = sell(&t, &t.admin, "m1", vec![line(t.coffee, 1.0)], vec![pay("cash", 0, Some(50_000))]).unwrap();
        let milks = stock(&t, t.milk);
        let x = swap(&t, &t.admin, "m2", &s1, all_back(&t, &s1), vec![line(t.milk, 2.0)], None, vec![], None, &Value::Null).unwrap();
        assert_eq!((x["difference"].as_i64(), x["cash_back"].as_i64()), (Some(-29_000), Some(29_000)));
        assert_eq!(methods(&t, x["refund_id"].as_i64().unwrap()), pairs(&[("voucher", -13_000), ("cash", -29_000)]));
        assert_eq!(stock(&t, t.milk), milks - 2.0);
        assert_eq!(summary(&t.conn, 1).unwrap()["expected_cash"].as_i64(), Some(42_500 - 29_000));
        // Kept as an advance: only on a customer's notebook.
        let s2 = sell(&t, &t.admin, "m3", vec![line(t.coffee, 1.0)], vec![pay("card", 42_000, None)]).unwrap();
        assert_eq!(code(swap(&t, &t.admin, "m4", &s2, all_back(&t, &s2), vec![line(t.milk, 2.0)], None, vec![], Some("advance"), &Value::Null)),
                   "advance_needs_customer");
        let c = client(&t, "Ali", "person", 0);
        let x = swap(&t, &t.admin, "m4", &s2, all_back(&t, &s2), vec![line(t.milk, 2.0)], Some(c), vec![], Some("advance"), &Value::Null).unwrap();
        assert_eq!((x["advance_back"].as_i64(), x["cash_back"].as_i64()), (Some(29_000), Some(0)));
        assert_eq!(of(&t, "SELECT balance FROM customer WHERE id = ?1", c), -29_000);
        assert_eq!(methods(&t, x["refund_id"].as_i64().unwrap()), pairs(&[("credit", -29_000), ("voucher", -13_000)]));
        assert_eq!(summary(&t.conn, 1).unwrap()["exchanges"].as_i64(), Some(2));
    }

    #[test]
    fn exchange_of_a_credit_ticket_keeps_the_debt_rule() {
        let t = fresh();
        let karim = user(&t, "Karim", "cashier", "1111");
        user(&t, "Samira", "manager", "2222");
        open(&t, &karim, 0);
        let c = client(&t, "Ali", "person", 0);
        let other = client(&t, "Omar", "person", 0);
        let balance = |t: &T| of(t, "SELECT balance FROM customer WHERE id = ?1", c);
        let manager = |action: &str| json!({ "approval": approve(&t.conn, &karim, action, "2222").unwrap()["approval"] });
        // 3 coffees = 1 260 DA: 900 DA on credit, 360 DA in cash.
        let s = sell_to(&t, &karim, "k1", c, vec![line(t.coffee, 3.0)], vec![pay("credit", 90_000, None), pay("cash", 0, Some(40_000))], &Value::Null).unwrap();
        let (l, _) = lines_of(&t, &s)[0];
        let one = || vec![RefundLine { line_id: l, qty: 1.0 }];
        // The ticket's customer stays the customer of the exchange.
        assert_eq!(code(swap(&t, &karim, "k2", &s, one(), vec![line(t.milk, 1.0)], Some(other), vec![], None, &Value::Null)), "exchange_other_customer");
        // A coffee (still owed) for a milk: the milk stays on the notebook, the rest comes off the debt, no cash.
        let x = swap(&t, &karim, "k2", &s, one(), vec![line(t.milk, 1.0)], None, vec![], None, &manager("pos.refund")).unwrap();
        assert_eq!((x["debt_back"].as_i64(), x["cash_back"].as_i64()), (Some(35_500), Some(0)));
        assert_eq!(methods(&t, x["refund_id"].as_i64().unwrap()), pairs(&[("credit", -42_000)]));
        assert_eq!(methods(&t, x["id"].as_i64().unwrap()), pairs(&[("credit", 6_500)]));
        assert_eq!(balance(&t), 90_000 - 42_000 + 6_500);
        // A coffee for two: the second one on credit too (a new credit sale).
        let x = swap(&t, &karim, "k3", &s, one(), vec![line(t.coffee, 2.0)], None, vec![pay("credit", 42_000, None)], None, &manager("pos.refund")).unwrap();
        assert_eq!(x["difference"].as_i64(), Some(42_000));
        assert_eq!(methods(&t, x["id"].as_i64().unwrap()), pairs(&[("credit", 84_000)]));
        assert_eq!(balance(&t), 54_500 - 42_000 + 84_000);
        // The customer pays all his debt: the last coffee was paid since, so the 60 DA of credit left on the ticket
        // and the 360 DA in cash are money; given back, they need the manager as for a refund.
        customer_payment(&t.conn, &karim, c, 96_500, "cash", None, None, &Value::Null).unwrap();
        assert_eq!(code(swap(&t, &karim, "k4", &s, one(), vec![line(t.milk, 1.0)], None, vec![], None, &manager("pos.refund"))),
                   "approval_required:pos.refund_credit_excess");
        let x = swap(&t, &karim, "k4", &s, one(), vec![line(t.milk, 1.0)], None, vec![], None, &manager("pos.refund_credit_excess")).unwrap();
        assert_eq!((x["cash_back"].as_i64(), x["debt_back"].as_i64()), (Some(35_500), Some(0)));
        assert_eq!(balance(&t), 0);
        let z = summary(&t.conn, 1).unwrap();
        assert_eq!(z["exchanges"].as_i64(), Some(3));
        assert_eq!(z["payments"]["credit"].as_i64(), Some(90_000 - 42_000 + 6_500 - 42_000 + 84_000));
    }

    #[test]
    fn exchange_of_a_serial_article() {
        let t = fresh();
        let token = login_pin(&t.conn, t.admin.user_id, "1234").unwrap()["token"].as_str().unwrap().to_string();
        let call = |cmd: &str, args: Value| crate::api::dispatch(&t.conn, Some(&token), cmd, &args);
        let tid = call("save_template", json!({
            "template": { "name": "Phone X", "tva_rate": 19, "uom": "unit", "track_serials": true, "warranty_months": 12 },
            "variants": [{ "sale_price": 5_000_000, "cost_price": 4_000_000, "barcodes": [{ "code": "PHONEX" }] }],
        })).unwrap()["id"].as_i64().unwrap();
        let phone: i64 = of(&t, "SELECT id FROM product WHERE template_id = ?1", tid);
        let rid = call("receipt_save", json!({ "receipt": { "supplier": "Atlas",
            "lines": [{ "product_id": phone, "qty": 2, "unit_cost": 4_000_000, "tva_rate": 0 }] } })).unwrap();
        for c in ["IMEI-A", "IMEI-B"] {
            call("receipt_serial_add", json!({ "id": rid, "product_id": phone, "code": c })).unwrap();
        }
        call("receipt_validate", json!({ "id": rid })).unwrap();
        call("session_open", json!({ "register_id": 1, "counts": [] })).unwrap();
        let s = call("create_sale", json!({ "sale": { "uid": "f1", "lines": [{ "product_id": phone, "qty": 1, "serials": ["IMEI-A"] }],
            "customer_id": null, "discount": 0, "payments": [{ "method": "card", "amount": 5_000_000 }] } })).unwrap();
        let line = lines_of(&t, &s)[0].0;
        // Phone A came back broken: set aside as defective, phone B goes out with its own serial.
        let args = |serial: &str| json!({
            "refund": { "uid": "f2-back", "origin_id": s["id"], "lines": [{ "line_id": line, "qty": 1, "serials": ["IMEI-A"], "defective": true }] },
            "sale": { "uid": "f2", "lines": [{ "product_id": phone, "qty": 1, "serials": [serial] }], "customer_id": null } });
        assert_eq!(code(call("exchange_sale", args("IMEI-A"))), "serial_not_available:IMEI-A");
        let x = call("exchange_sale", args("IMEI-B")).unwrap();
        assert_eq!(x["difference"].as_i64(), Some(0));
        let state = |c: &str| t.conn.query_row("SELECT state FROM serial WHERE code = ?1", [c], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!((state("IMEI-A"), state("IMEI-B")), ("defective".to_string(), "sold".to_string()));
        assert_eq!(crate::stock::qty_in_store(&t.conn, phone, 1).unwrap(), 0.0);
        let ticket = call("sale_ticket", json!({ "id": x["id"] })).unwrap();
        assert_eq!(ticket["lines"][0]["serials"][0]["code"], "IMEI-B");
        assert_eq!(ticket["returned"]["lines"][0]["serials"][0]["code"], "IMEI-A");
    }
}
