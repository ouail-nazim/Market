// Installation keys: the vendor signs a small payload with his private Ed25519 key (`licence` binary),
// the shop types it (SMKT-XXXXX-…) or imports a .lic file, and the app checks it with the public key
// compiled in. No internet. Every stored key is checked again on each read, so a row added by hand is ignored.
use crate::auth::{require, Ctx};
use crate::db::{local_now, user_err, Error, Result};
use chrono::{Duration, NaiveDate, NaiveDateTime};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

pub const MIGRATION: &str = r#"
CREATE TABLE licence_key (
    id         INTEGER PRIMARY KEY,
    licence_id INTEGER NOT NULL,
    key        TEXT NOT NULL,
    client     TEXT NOT NULL,
    shop       TEXT NOT NULL,
    edition    TEXT NOT NULL,
    start      TEXT NOT NULL,
    expiry     TEXT NOT NULL,
    issued     TEXT NOT NULL,
    max_posts  INTEGER,
    max_stores INTEGER,
    entered    TEXT NOT NULL,
    entered_by INTEGER REFERENCES app_user(id)
);
INSERT OR IGNORE INTO setting (key, value) VALUES ('licence.trial_start', date('now', 'localtime'));
"#;

pub const PREFIX: &str = "SMKT";
const FORMAT: u8 = 1;
// Signed with the payload, so a signature made for something else is never a valid key.
const DOMAIN: &[u8] = b"supermarche-licence-v1";
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const SIG_LEN: usize = 64;

pub const TRIAL_DAYS: i64 = 30;
pub const GRACE_DAYS: i64 = 7;
pub const REMIND_DAYS: i64 = 30;
pub const URGENT_DAYS: i64 = 10;
const ROLLBACK_DAYS: i64 = 2;

const PUBLIC_KEY: &str = include_str!("../licence_public.key");

// Refused once the licence (or the trial) is over: new sales, new purchases and receipts.
// Everything else stays open: reports, Z, backups, exports, customer payments, closing registers, a new key.
pub const BLOCKED_WHEN_EXPIRED: &[&str] = &[
    "create_sale", "exchange_sale", "reservation_save",
    "po_save", "po_send", "po_receive",
    "receipt_save", "receipt_add", "receipt_scan", "receipt_validate", "receipt_serial_add",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Licence {
    pub id: u32,
    pub client: String,
    pub shop: String,
    pub edition: String,
    #[serde(serialize_with = "as_text")]
    pub start: NaiveDate,
    #[serde(serialize_with = "as_text")]
    pub expiry: NaiveDate,
    #[serde(serialize_with = "as_text")]
    pub issued: NaiveDate,
    pub max_posts: Option<u32>,
    pub max_stores: Option<u32>,
}

fn as_text<S: serde::Serializer>(d: &NaiveDate, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(&d.to_string())
}

fn epoch() -> NaiveDate {
    NaiveDate::from_ymd_opt(2020, 1, 1).unwrap()
}

fn day_number(d: NaiveDate) -> std::result::Result<u16, &'static str> {
    u16::try_from((d - epoch()).num_days()).map_err(|_| "licence_date_range")
}

fn put_text(out: &mut Vec<u8>, s: &str) -> std::result::Result<(), &'static str> {
    let len = u8::try_from(s.len()).map_err(|_| "licence_text_too_long")?;
    out.push(len);
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

impl Licence {
    // Compact binary, so the typed key stays short: format, id, 3 dates as days since 2020, limits (0 = none), texts.
    pub fn payload(&self) -> std::result::Result<Vec<u8>, &'static str> {
        let mut out = vec![FORMAT];
        out.extend_from_slice(&self.id.to_be_bytes());
        for d in [self.start, self.expiry, self.issued] {
            out.extend_from_slice(&day_number(d)?.to_be_bytes());
        }
        for limit in [self.max_posts, self.max_stores] {
            let n = u16::try_from(limit.unwrap_or(0)).map_err(|_| "licence_limit_range")?;
            out.extend_from_slice(&n.to_be_bytes());
        }
        for text in [&self.client, &self.shop, &self.edition] {
            put_text(&mut out, text)?;
        }
        Ok(out)
    }

    fn from_payload(b: &[u8]) -> Option<Licence> {
        if b.first() != Some(&FORMAT) || b.len() < 18 {
            return None;
        }
        let u16_at = |i: usize| u16::from_be_bytes([b[i], b[i + 1]]);
        let date = |i: usize| epoch().checked_add_signed(Duration::days(u16_at(i) as i64));
        let limit = |i: usize| Some(u16_at(i) as u32).filter(|n| *n > 0);
        let mut pos = 15;
        let mut text = || {
            let len = *b.get(pos)? as usize;
            let s = String::from_utf8(b.get(pos + 1..pos + 1 + len)?.to_vec()).ok()?;
            pos += 1 + len;
            Some(s)
        };
        let (client, shop, edition) = (text()?, text()?, text()?);
        if pos != b.len() {
            return None;
        }
        Some(Licence {
            id: u32::from_be_bytes([b[1], b[2], b[3], b[4]]),
            start: date(5)?,
            expiry: date(7)?,
            issued: date(9)?,
            max_posts: limit(11),
            max_stores: limit(13),
            client,
            shop,
            edition,
        })
    }
}

fn signed_message(payload: &[u8]) -> Vec<u8> {
    [DOMAIN, payload].concat()
}

// Crockford base32: no I, L, O, U, so a key read aloud or typed by hand has few look-alike letters.
fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut acc, mut bits) = (0u32, 0);
    for &b in bytes {
        acc = (acc << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((acc >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((acc << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in text.chars() {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        let v = ALPHABET.iter().position(|&a| a as char == c)? as u32;
        acc = (acc << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

pub fn sign(licence: &Licence, key: &SigningKey) -> std::result::Result<String, &'static str> {
    let payload = licence.payload()?;
    let signature = key.sign(&signed_message(&payload));
    let body = base32_encode(&[payload, signature.to_bytes().to_vec()].concat());
    let groups: Vec<String> = body.as_bytes().chunks(5).map(|c| String::from_utf8_lossy(c).into_owned()).collect();
    Ok(format!("{PREFIX}-{}", groups.join("-")))
}

fn body_of(text: &str) -> String {
    let compact: String = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .flat_map(str::chars)
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    compact.strip_prefix(PREFIX).map(str::to_string).unwrap_or(compact)
}

// The key as typed or as read from a .lic file: lines starting with '#' are comments,
// spaces, dashes and the SMKT prefix are ignored, the case does not matter.
pub fn decode(text: &str, key: &VerifyingKey) -> std::result::Result<Licence, &'static str> {
    let bytes = base32_decode(&body_of(text)).ok_or("licence_format")?;
    if bytes.len() <= SIG_LEN {
        return Err("licence_format");
    }
    let (payload, sig) = bytes.split_at(bytes.len() - SIG_LEN);
    let sig = Signature::from_bytes(sig.try_into().map_err(|_| "licence_format")?);
    key.verify_strict(&signed_message(payload), &sig).map_err(|_| "licence_signature")?;
    Licence::from_payload(payload).ok_or("licence_format")
}

pub fn parse_public_key(text: &str) -> Option<VerifyingKey> {
    let hex: String = text.lines().filter(|l| !l.trim_start().starts_with('#')).flat_map(str::chars)
        .filter(|c| !c.is_whitespace()).collect();
    if hex.len() != 64 {
        return None;
    }
    let mut bytes = [0u8; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    VerifyingKey::from_bytes(&bytes).ok()
}

pub fn public_key_text(key: &VerifyingKey) -> String {
    let hex: String = key.to_bytes().iter().map(|b| format!("{b:02x}")).collect();
    format!("# Public key of the licence vendor (made by `licence init --write-public`). Never put the private key here.\n{hex}\n")
}

#[cfg(test)]
pub(crate) fn test_signing_key() -> SigningKey {
    SigningKey::from_bytes(&[7u8; 32])
}

// Unit tests sign with their own key pair: the vendor's private key never leaves his computer.
fn app_key() -> VerifyingKey {
    #[cfg(test)]
    return test_signing_key().verifying_key();
    #[cfg(not(test))]
    parse_public_key(PUBLIC_KEY).expect("src-tauri/licence_public.key is not a valid public key")
}

// ---------- the clock ----------

fn setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn.query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute("INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2", params![key, value])?;
    Ok(())
}

const STAMP: &str = "%Y-%m-%d %H:%M";

// The latest time ever seen is kept: if the computer's clock goes back more than 2 days,
// the expiry is checked against that remembered time instead (and the screens show a warning).
fn effective_now(conn: &Connection) -> Result<(NaiveDateTime, bool)> {
    let now = local_now();
    let seen = setting(conn, "licence.last_seen")?.and_then(|s| NaiveDateTime::parse_from_str(&s, STAMP).ok());
    match seen {
        Some(seen) if seen - now > Duration::days(ROLLBACK_DAYS) => Ok((seen, true)),
        Some(seen) if now - seen < Duration::minutes(1) => Ok((now, false)),
        _ => {
            set_setting(conn, "licence.last_seen", &now.format(STAMP).to_string())?;
            Ok((now, false))
        }
    }
}

// ---------- status ----------

// Days left and state for an end date. The last valid day is `expiry` itself; the days left count today, like a
// trial on its first day (30 of 30): 1 on the last valid day, 0 the day after.
pub fn state_for(expiry: NaiveDate, today: NaiveDate, trial: bool) -> (&'static str, i64) {
    let left = (expiry - today).num_days() + 1;
    let state = match left {
        l if l <= 0 && (trial || 1 - l > GRACE_DAYS) => "expired",
        l if l <= 0 => "grace",
        _ if trial => "trial",
        l if l <= URGENT_DAYS => "urgent",
        l if l <= REMIND_DAYS => "reminder",
        _ => "ok",
    };
    (state, left)
}

// The end of the period covered without a gap from today, joining a renewal entered in advance.
fn covered_until(keys: &[Licence], today: NaiveDate) -> Option<NaiveDate> {
    let mut end = keys.iter().filter(|k| k.start <= today).map(|k| k.expiry).max()?;
    while let Some(next) = keys.iter().filter(|k| k.start <= end + Duration::days(1) && k.expiry > end).map(|k| k.expiry).max() {
        end = next;
    }
    Some(end)
}

#[derive(Serialize)]
pub struct Status {
    /// "licence" or "trial"
    pub mode: &'static str,
    /// ok, reminder (30 days), urgent (10 days), grace, expired; trial for a running trial
    pub state: &'static str,
    pub blocked: bool,
    pub expiry: String,
    pub days_left: i64,
    pub grace_end: Option<String>,
    pub today: String,
    pub clock_warning: bool,
    pub licence: Option<Licence>,
    pub posts_used: i64,
    pub stores_used: i64,
    pub vendor_contact: String,
}

fn stored_keys(conn: &Connection, key: &VerifyingKey) -> Result<Vec<Licence>> {
    let mut stmt = conn.prepare_cached("SELECT key FROM licence_key ORDER BY id")?;
    let texts = stmt.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(texts.iter().filter_map(|t| decode(t, key).ok()).collect())
}

// A post is a PC or a phone approved in Admin › Postes (the server PC included).
pub fn posts_used(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM device WHERE status = 'approved'", [], |r| r.get(0))?)
}

// For the posts approved automatically (device.rs, control off or "accept automatically").
pub fn check_new_post(conn: &Connection) -> Result<()> {
    let st = status(conn)?;
    match st.licence.and_then(|l| l.max_posts) {
        Some(max) if st.posts_used >= max as i64 => user_err(format!("licence_posts_limit:{max}")),
        _ => Ok(()),
    }
}

fn stores_used(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM store WHERE active = 1", [], |r| r.get(0))?)
}

fn status_with(conn: &Connection, key: &VerifyingKey) -> Result<Status> {
    let (now, clock_warning) = effective_now(conn)?;
    let today = now.date();
    let keys = stored_keys(conn, key)?;
    let (mode, expiry, licence) = match covered_until(&keys, today) {
        Some(end) => {
            // The key shown: the one in force today, else the last one entered.
            let current = keys.iter().rev().find(|k| k.start <= today && k.expiry >= today).or(keys.last()).cloned();
            ("licence", end, current)
        }
        None => {
            let start = setting(conn, "licence.trial_start")?
                .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok())
                .unwrap_or(today);
            ("trial", start + Duration::days(TRIAL_DAYS - 1), None)
        }
    };
    let (state, days_left) = state_for(expiry, today, mode == "trial");
    Ok(Status {
        mode,
        state,
        blocked: state == "expired",
        expiry: expiry.to_string(),
        days_left,
        grace_end: (mode == "licence").then(|| (expiry + Duration::days(GRACE_DAYS)).to_string()),
        today: today.to_string(),
        clock_warning,
        licence,
        posts_used: posts_used(conn)?,
        stores_used: stores_used(conn)?,
        vendor_contact: setting(conn, "licence.vendor_contact")?.unwrap_or_default(),
    })
}

pub fn status(conn: &Connection) -> Result<Status> {
    status_with(conn, &app_key())
}

// ---------- the central gate (api::dispatch) ----------

fn is_new(args: &Value, field: &str) -> bool {
    args.get(field).is_some_and(|v| v.get("id").is_none_or(Value::is_null))
}

fn approves_a_new_post(conn: &Connection, args: &Value) -> Result<bool> {
    let d = args.get("device");
    if !d.and_then(|d| d.get("approve")).and_then(Value::as_bool).unwrap_or(false) {
        return Ok(false);
    }
    let id = d.and_then(|d| d.get("id")).and_then(Value::as_str).unwrap_or_default();
    let status: Option<String> = conn.query_row("SELECT status FROM device WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    Ok(status.is_some_and(|s| s != "approved"))
}

pub fn gate(conn: &Connection, cmd: &str, args: &Value) -> Result<()> {
    let new_post = cmd == "device_save" && approves_a_new_post(conn, args)?;
    let new_store = cmd == "save_store" && is_new(args, "store");
    if !BLOCKED_WHEN_EXPIRED.contains(&cmd) && !new_post && !new_store {
        return Ok(());
    }
    let st = status(conn)?;
    if st.blocked && BLOCKED_WHEN_EXPIRED.contains(&cmd) {
        return user_err("licence_expired");
    }
    let lic = st.licence.as_ref();
    if let Some(max) = lic.and_then(|l| l.max_posts).filter(|m| new_post && st.posts_used >= *m as i64) {
        return user_err(format!("licence_posts_limit:{max}"));
    }
    if let Some(max) = lic.and_then(|l| l.max_stores).filter(|m| new_store && st.stores_used >= *m as i64) {
        return user_err(format!("licence_stores_limit:{max}"));
    }
    Ok(())
}

// ---------- commands ----------

fn history(conn: &Connection) -> Result<Vec<Value>> {
    let mut stmt = conn.prepare(
        "SELECT k.licence_id, k.client, k.shop, k.edition, k.start, k.expiry, k.max_posts, k.max_stores, k.entered, u.name
         FROM licence_key k LEFT JOIN app_user u ON u.id = k.entered_by ORDER BY k.id DESC")?;
    let rows = stmt.query_map([], |r| {
        Ok(json!({
            "licence_id": r.get::<_, i64>(0)?, "client": r.get::<_, String>(1)?, "shop": r.get::<_, String>(2)?,
            "edition": r.get::<_, String>(3)?, "start": r.get::<_, String>(4)?, "expiry": r.get::<_, String>(5)?,
            "max_posts": r.get::<_, Option<i64>>(6)?, "max_stores": r.get::<_, Option<i64>>(7)?,
            "entered": r.get::<_, String>(8)?, "entered_by": r.get::<_, Option<String>>(9)?,
        }))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn enter_key(conn: &Connection, ctx: &Ctx, text: &str) -> Result<Value> {
    let key = app_key();
    let licence = decode(text, &key).map_err(|e| Error::User(e.into()))?;
    let (now, _) = effective_now(conn)?;
    if state_for(licence.expiry, now.date(), false).0 == "expired" {
        return user_err(format!("licence_key_expired:{}", licence.expiry));
    }
    let canonical = canonical(text);
    let known: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM licence_key WHERE key = ?1)", [&canonical], |r| r.get(0))?;
    if !known {
        conn.execute(
            "INSERT INTO licence_key (licence_id, key, client, shop, edition, start, expiry, issued, max_posts, max_stores, entered, entered_by)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![licence.id, canonical, licence.client, licence.shop, licence.edition, licence.start.to_string(),
                    licence.expiry.to_string(), licence.issued.to_string(), licence.max_posts, licence.max_stores,
                    crate::db::now(), ctx.user_id],
        )?;
    }
    ctx.audit(conn, "licence.enter", licence.id, json!({
        "client": licence.client, "shop": licence.shop, "start": licence.start.to_string(),
        "expiry": licence.expiry.to_string(), "again": known,
    }))?;
    Ok(json!(status(conn)?))
}

// The key as stored: one line, no comments, so the same key typed twice is found again.
fn canonical(text: &str) -> String {
    let body = body_of(text);
    let groups: Vec<&str> = body.as_bytes().chunks(5).map(|c| std::str::from_utf8(c).unwrap_or_default()).collect();
    format!("{PREFIX}-{}", groups.join("-"))
}

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    let admin = || require(conn, ctx, "admin.settings", args);
    Some(match cmd {
        "licence_get" => admin().and_then(|_| Ok(json!({ "status": status(conn)?, "history": history(conn)? }))),
        "licence_enter" => admin().and_then(|_| enter_key(conn, ctx, &crate::api::arg::<String>(args, "key")?)),
        "licence_vendor_save" => admin().and_then(|_| {
            let contact = crate::api::arg::<String>(args, "contact")?.trim().to_string();
            set_setting(conn, "licence.vendor_contact", &contact)?;
            ctx.audit(conn, "licence.vendor_contact", "", json!({ "contact": contact }))?;
            Ok(Value::Null)
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::dispatch;
    use crate::auth::{setup, SetupInput};

    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn sample(start: &str, expiry: &str) -> Licence {
        Licence {
            id: 42, client: "Jannah SARL".into(), shop: "جنة ماركت".into(), edition: "Standard".into(),
            start: day(start), expiry: day(expiry), issued: day(start), max_posts: Some(2), max_stores: None,
        }
    }

    fn at(date: &str) {
        crate::db::set_clock(Some(day(date).and_hms_opt(10, 0, 0).unwrap()));
    }

    fn fresh() -> (Connection, String) {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        crate::auth::ensure_roles(&conn).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Test".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        (conn, out["token"].as_str().unwrap().to_string())
    }

    // Logs in at the test clock each time: a session made at another date would be idle.
    fn call(conn: &Connection, _token: &str, cmd: &str, args: Value) -> Result<Value> {
        dispatch(conn, Some(&fresh_token(conn)), cmd, &args)
    }

    fn code(r: Result<Value>) -> String {
        match r {
            Err(Error::User(c)) => c,
            other => panic!("expected a user error, got {:?}", other.map_err(|e| e.to_string())),
        }
    }

    #[test]
    fn signed_key_round_trips_and_is_typed_loosely() {
        let sk = test_signing_key();
        let lic = sample("2026-01-01", "2026-12-31");
        let text = sign(&lic, &sk).unwrap();
        assert!(text.starts_with("SMKT-") && text.split('-').skip(1).all(|g| g.len() <= 5));
        assert_eq!(decode(&text, &sk.verifying_key()).unwrap(), lic);
        // lower case, no dashes, O for 0, a .lic file with comments
        let loose = text.to_lowercase().replace('-', " ").replace('0', "o");
        assert_eq!(decode(&loose, &sk.verifying_key()).unwrap(), lic);
        let file = format!("# Licence supermarche\n# client: Jannah\n{text}\n");
        assert_eq!(decode(&file, &sk.verifying_key()).unwrap(), lic);
    }

    #[test]
    fn tampered_or_foreign_keys_are_refused() {
        let sk = test_signing_key();
        let text = sign(&sample("2026-01-01", "2026-12-31"), &sk).unwrap();
        // one character changed in the payload (a later expiry, a different client…)
        let mut chars: Vec<char> = text.chars().collect();
        let i = 12;
        chars[i] = if chars[i] == 'A' { 'B' } else { 'A' };
        let tampered: String = chars.into_iter().collect();
        assert!(decode(&tampered, &sk.verifying_key()).is_err());
        // a key signed by somebody else
        let other = SigningKey::from_bytes(&[9u8; 32]);
        let forged = sign(&sample("2026-01-01", "2030-12-31"), &other).unwrap();
        assert_eq!(decode(&forged, &sk.verifying_key()), Err("licence_signature"));
        assert_eq!(decode("SMKT-HELLO", &sk.verifying_key()), Err("licence_format"));
    }

    #[test]
    fn embedded_public_key_is_valid() {
        let key = parse_public_key(PUBLIC_KEY).expect("licence_public.key");
        assert_eq!(parse_public_key(&public_key_text(&key)), Some(key));
    }

    #[test]
    fn days_left_reminders_and_grace() {
        let end = day("2026-12-31");
        assert_eq!(state_for(end, day("2026-01-15"), false), ("ok", 351));
        assert_eq!(state_for(end, day("2026-12-01"), false), ("ok", 31));
        assert_eq!(state_for(end, day("2026-12-02"), false), ("reminder", 30));
        assert_eq!(state_for(end, day("2026-12-22"), false), ("urgent", 10));
        // valid until tomorrow: today and tomorrow; the last valid day: 1 day left
        assert_eq!(state_for(end, day("2026-12-30"), false), ("urgent", 2));
        assert_eq!(state_for(end, end, false), ("urgent", 1));
        assert_eq!(state_for(end, day("2027-01-01"), false), ("grace", 0));
        assert_eq!(state_for(end, day("2027-01-07"), false), ("grace", -6));
        assert_eq!(state_for(end, day("2027-01-08"), false), ("expired", -7));
        // a trial has no grace
        assert_eq!(state_for(end, day("2027-01-01"), true), ("expired", 0));
    }

    #[test]
    fn renewal_entered_in_advance_joins_the_current_key() {
        let keys = [sample("2026-01-01", "2026-12-31"), sample("2027-01-01", "2027-12-31")];
        assert_eq!(covered_until(&keys, day("2026-12-20")), Some(day("2027-12-31")));
        assert_eq!(covered_until(&keys[1..], day("2026-12-20")), None);
    }

    #[test]
    fn fresh_install_runs_a_30_day_trial_then_blocks_sales() {
        let (conn, token) = fresh();
        let start: String = conn.query_row("SELECT value FROM setting WHERE key = 'licence.trial_start'", [], |r| r.get(0)).unwrap();
        let start = day(&start);
        // Installed late in the evening: 30 days left on the first day, until the 30th day included.
        crate::db::set_clock(Some(start.and_hms_opt(23, 52, 0).unwrap()));
        let st = status(&conn).unwrap();
        assert_eq!((st.mode, st.state, st.days_left, st.expiry), ("trial", "trial", 30, (start + Duration::days(29)).to_string()));
        crate::db::set_clock(Some((start + Duration::days(29)).and_hms_opt(9, 0, 0).unwrap()));
        let st = status(&conn).unwrap();
        assert_eq!((st.mode, st.state, st.days_left), ("trial", "trial", 1));
        crate::db::set_clock(Some((start + Duration::days(30)).and_hms_opt(9, 0, 0).unwrap()));
        assert!(status(&conn).unwrap().blocked);
        assert_eq!(code(call(&conn, &token, "create_sale", json!({}))), "licence_expired");
        crate::db::set_clock(None);
    }

    #[test]
    fn gate_blocks_new_sales_and_receipts_not_reads() {
        let (conn, token) = fresh();
        at("2026-05-10");
        let text = sign(&sample("2025-06-01", "2026-05-20"), &test_signing_key()).unwrap();
        call(&conn, &token, "licence_enter", json!({ "key": text })).unwrap();
        at("2026-05-25");
        let st = status(&conn).unwrap();
        assert_eq!((st.state, st.blocked), ("grace", false));
        at("2026-06-01");
        assert!(status(&conn).unwrap().blocked);
        for cmd in ["create_sale", "exchange_sale", "po_save", "receipt_save", "receipt_validate", "po_receive"] {
            assert_eq!(code(call(&conn, &token, cmd, json!({}))), "licence_expired", "{cmd}");
        }
        // reads, Z, backups, exports and a new key are not stopped by the gate
        for cmd in ["rep_dashboard", "z_reports", "backup_list", "audit_log", "licence_get", "list_stores",
                    "customer_payment", "session_close", "backup_create"] {
            let r = call(&conn, &token, cmd, json!({}));
            assert!(!matches!(&r, Err(Error::User(c)) if c == "licence_expired"), "{cmd}: {:?}", r.map_err(|e| e.to_string()));
        }
        // an old key already past its grace is refused at entry
        let old = sign(&sample("2025-01-01", "2025-12-31"), &test_signing_key()).unwrap();
        assert!(code(call(&conn, &token, "licence_enter", json!({ "key": old }))).starts_with("licence_key_expired"));
        let renewal = sign(&sample("2026-06-01", "2027-05-31"), &test_signing_key()).unwrap();
        call(&conn, &token, "licence_enter", json!({ "key": renewal })).unwrap();
        assert!(!status(&conn).unwrap().blocked);
        let history = call(&conn, &token, "licence_get", json!({})).unwrap();
        assert_eq!(history["history"].as_array().unwrap().len(), 2);
        crate::db::set_clock(None);
    }

    #[test]
    fn a_row_added_by_hand_is_not_a_licence() {
        let (conn, _) = fresh();
        at("2026-06-01");
        conn.execute(
            "INSERT INTO licence_key (licence_id, key, client, shop, edition, start, expiry, issued, entered)
             VALUES (1, 'SMKT-00000', 'x', 'x', 'x', '2026-01-01', '2099-12-31', '2026-01-01', '2026-06-01')", []).unwrap();
        assert_eq!(status(&conn).unwrap().mode, "trial");
        crate::db::set_clock(None);
    }

    #[test]
    fn clock_set_back_uses_the_remembered_date() {
        let (conn, _) = fresh();
        let text = sign(&sample("2026-01-01", "2026-06-30"), &test_signing_key()).unwrap();
        let admin = crate::auth::session(&conn, &fresh_token(&conn)).unwrap();
        at("2026-07-20");
        assert!(enter_key(&conn, &admin, &text).is_err());
        // the clock is put back into the validity period: the remembered date still counts
        at("2026-06-01");
        let st = status(&conn).unwrap();
        assert!(st.clock_warning);
        assert_eq!(st.today, "2026-07-20");
        // a small correction (less than 2 days) is accepted as is
        at("2026-07-19");
        let st = status(&conn).unwrap();
        assert!(!st.clock_warning);
        assert_eq!(st.today, "2026-07-19");
        crate::db::set_clock(None);
    }

    #[test]
    fn server_info_gives_versions_and_the_licence_to_the_login_screen() {
        let (conn, _) = fresh();
        at("2026-05-10");
        let text = sign(&sample("2025-06-01", "2026-05-20"), &test_signing_key()).unwrap();
        enter_key(&conn, &crate::auth::session(&conn, &fresh_token(&conn)).unwrap(), &text).unwrap();
        let info = dispatch(&conn, None, "server_info", &json!({})).unwrap();
        assert_eq!(info["version"], crate::api::update::APP_VERSION);
        let schema: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert!(schema > 0 && info["schema"].as_i64() == Some(schema));
        assert_eq!(info["licence"]["state"], "reminder");
        assert_eq!(info["licence"]["days_left"], 11);
        assert_eq!(info["licence"]["client"], "Jannah SARL");
        crate::db::set_clock(None);
    }

    fn fresh_token(conn: &Connection) -> String {
        crate::auth::login_password(conn, "admin", "secret123").unwrap()["token"].as_str().unwrap().to_string()
    }

    #[test]
    fn posts_limit_refuses_to_approve_one_more_post() {
        let (conn, token) = fresh();
        at("2026-06-01");
        let post = |id: &str, status: &str| {
            conn.execute(
                "INSERT INTO device (id, name, status, pairing_code, created) VALUES (?1, ?1, ?2, '123456', '2026-06-01')",
                params![id, status]).unwrap();
        };
        post("post-aaaaaaaaaaaaaaaa", "approved");
        post("post-bbbbbbbbbbbbbbbb", "pending");
        let mut lic = sample("2026-01-01", "2026-12-31");
        lic.max_posts = Some(1);
        lic.max_stores = Some(stores_used(&conn).unwrap() as u32);
        call(&conn, &token, "licence_enter", json!({ "key": sign(&lic, &test_signing_key()).unwrap() })).unwrap();
        let approve = |id: &str| json!({ "device": { "id": id, "approve": true } });
        assert_eq!(code(gate(&conn, "device_save", &approve("post-bbbbbbbbbbbbbbbb")).map(|_| Value::Null)), "licence_posts_limit:1");
        assert_eq!(code(check_new_post(&conn).map(|_| Value::Null)), "licence_posts_limit:1");
        // renaming an approved post is not a new one
        gate(&conn, "device_save", &approve("post-aaaaaaaaaaaaaaaa")).unwrap();
        let store = json!({ "store": { "id": null, "name": "Magasin 2", "address": null, "phone": null, "active": true } });
        assert!(code(call(&conn, &token, "save_store", store)).starts_with("licence_stores_limit"));
        assert_eq!(status(&conn).unwrap().posts_used, 1);
        crate::db::set_clock(None);
    }
}
