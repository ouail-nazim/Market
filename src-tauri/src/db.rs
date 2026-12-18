use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

// Amounts are stored as integers in centimes (1 DA = 100) to avoid float errors.

const MIGRATIONS: &[&str] = &[r#"
CREATE TABLE product (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    name_ar     TEXT,
    barcode     TEXT UNIQUE,
    sale_price  INTEGER NOT NULL DEFAULT 0,
    cost_price  INTEGER NOT NULL DEFAULT 0,
    tva_rate    INTEGER NOT NULL DEFAULT 19,
    stock_qty   REAL    NOT NULL DEFAULT 0,
    min_qty     REAL    NOT NULL DEFAULT 0,
    active      INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX product_name_idx ON product(name);

CREATE TABLE customer (
    id           INTEGER PRIMARY KEY,
    name         TEXT NOT NULL,
    phone        TEXT,
    loyalty_card TEXT UNIQUE,
    credit_limit INTEGER NOT NULL DEFAULT 0,
    balance      INTEGER NOT NULL DEFAULT 0,
    points       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE sale (
    id          INTEGER PRIMARY KEY,
    date        TEXT    NOT NULL,
    customer_id INTEGER REFERENCES customer(id),
    total       INTEGER NOT NULL,
    payment     TEXT    NOT NULL CHECK (payment IN ('cash', 'card', 'credit'))
);
CREATE INDEX sale_date_idx ON sale(date);

CREATE TABLE sale_line (
    id         INTEGER PRIMARY KEY,
    sale_id    INTEGER NOT NULL REFERENCES sale(id) ON DELETE CASCADE,
    product_id INTEGER NOT NULL REFERENCES product(id),
    qty        REAL    NOT NULL,
    unit_price INTEGER NOT NULL,
    total      INTEGER NOT NULL
);

CREATE TABLE stock_move (
    id         INTEGER PRIMARY KEY,
    date       TEXT    NOT NULL,
    product_id INTEGER NOT NULL REFERENCES product(id),
    qty        REAL    NOT NULL,
    reason     TEXT    NOT NULL,
    sale_id    INTEGER REFERENCES sale(id)
);
"#, r#"
CREATE TABLE company (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    name       TEXT NOT NULL,
    legal_form TEXT,
    capital    TEXT,
    address    TEXT,
    phone      TEXT,
    email      TEXT,
    rc         TEXT,
    nif        TEXT,
    nis        TEXT,
    ai         TEXT
);

CREATE TABLE store (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL,
    address TEXT,
    phone   TEXT,
    active  INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE register (
    id       INTEGER PRIMARY KEY,
    store_id INTEGER NOT NULL REFERENCES store(id),
    name     TEXT NOT NULL,
    active   INTEGER NOT NULL DEFAULT 1,
    UNIQUE (store_id, name)
);

CREATE TABLE role (
    id     INTEGER PRIMARY KEY,
    code   TEXT UNIQUE,
    name   TEXT NOT NULL,
    system INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE role_permission (
    role_id INTEGER NOT NULL REFERENCES role(id) ON DELETE CASCADE,
    action  TEXT NOT NULL,
    value   TEXT NOT NULL CHECK (value IN ('yes', 'no', 'approval')),
    PRIMARY KEY (role_id, action)
);

CREATE TABLE app_user (
    id              INTEGER PRIMARY KEY,
    name            TEXT NOT NULL,
    login           TEXT UNIQUE,
    password_hash   TEXT,
    pin_hash        TEXT,
    badge           TEXT UNIQUE,
    role_id         INTEGER NOT NULL REFERENCES role(id),
    active          INTEGER NOT NULL DEFAULT 1,
    failed_attempts INTEGER NOT NULL DEFAULT 0,
    locked_until    TEXT,
    created         TEXT NOT NULL
);

CREATE TABLE user_store (
    user_id  INTEGER NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
    store_id INTEGER NOT NULL REFERENCES store(id),
    PRIMARY KEY (user_id, store_id)
);

CREATE TABLE auth_session (
    token_hash TEXT PRIMARY KEY,
    user_id    INTEGER NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
    store_id   INTEGER REFERENCES store(id),
    created    TEXT NOT NULL,
    last_seen  TEXT NOT NULL
);

CREATE TABLE approval (
    token_hash   TEXT PRIMARY KEY,
    action       TEXT NOT NULL,
    requested_by INTEGER NOT NULL REFERENCES app_user(id),
    approved_by  INTEGER NOT NULL REFERENCES app_user(id),
    created      TEXT NOT NULL,
    used         INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE audit_log (
    id          INTEGER PRIMARY KEY,
    date        TEXT NOT NULL,
    user_id     INTEGER REFERENCES app_user(id),
    store_id    INTEGER REFERENCES store(id),
    action      TEXT NOT NULL,
    target      TEXT,
    details     TEXT,
    approved_by INTEGER REFERENCES app_user(id)
);
CREATE INDEX audit_log_date_idx ON audit_log(date);

CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit_log_is_append_only'); END;
CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit_log_is_append_only'); END;
"#, MIGRATION_3, crate::till::MIGRATION,
    // One slot per module, in this order; a module fills its own MIGRATION.
    crate::shop::MIGRATION, crate::purchase::MIGRATION, crate::reports::MIGRATION, crate::customer::MIGRATION,
    crate::purchase::MIGRATION_2, crate::stock::MIGRATION_2, crate::sheet::MIGRATION, crate::serial::MIGRATION,
    crate::catalog::MIGRATION, crate::customer::MIGRATION_2, crate::reports::MIGRATION_2,
    crate::catalog::MIGRATION_2, crate::sav::MIGRATION, crate::catalog::MIGRATION_3,
    crate::reservation::MIGRATION, crate::stock::MIGRATION_3, crate::admin::device::MIGRATION,
    crate::api::licence::MIGRATION, crate::business::MIGRATION, crate::admin::device::MIGRATION_2,
    crate::business::MIGRATION_2];

// Phases 2 to 4: catalogue (templates, variants, barcodes, prices), till (sessions, payments) and stock
// (locations, moves, lots). `product` is the variant: what is sold, scanned and stocked.
// Its name, name_ar and tva_rate are copies of the template's, kept in step by the catalogue code.
// product.barcode and product.min_qty are no longer used: see product_barcode and reorder_rule.
const MIGRATION_3: &str = r#"
CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO setting (key, value) VALUES
    ('scale_prefix_weight', '21'),
    ('scale_prefix_price', '23'),
    ('cash_gap_threshold', '20000'),
    ('loyalty_cents_per_point', '10000');

CREATE TABLE category (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL,
    name_ar   TEXT,
    parent_id INTEGER REFERENCES category(id),
    active    INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE brand (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

CREATE TABLE product_template (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    name_ar     TEXT,
    category_id INTEGER REFERENCES category(id),
    brand_id    INTEGER REFERENCES brand(id),
    tva_rate    INTEGER NOT NULL DEFAULT 19 CHECK (tva_rate IN (0, 9, 19)),
    uom         TEXT NOT NULL DEFAULT 'unit' CHECK (uom IN ('unit', 'kg', 'l')),
    by_weight   INTEGER NOT NULL DEFAULT 0,
    track_lots  INTEGER NOT NULL DEFAULT 0,
    max_price   INTEGER,
    image       TEXT,
    active      INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX product_template_name_idx ON product_template(name);

CREATE TABLE attribute (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL UNIQUE,
    name_ar TEXT
);

CREATE TABLE attribute_value (
    id           INTEGER PRIMARY KEY,
    attribute_id INTEGER NOT NULL REFERENCES attribute(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    name_ar      TEXT,
    UNIQUE (attribute_id, name)
);

ALTER TABLE product ADD COLUMN template_id INTEGER REFERENCES product_template(id);
ALTER TABLE product ADD COLUMN scale_code TEXT;
CREATE UNIQUE INDEX product_scale_code_idx ON product(scale_code) WHERE scale_code IS NOT NULL;
CREATE INDEX product_template_idx ON product(template_id);

CREATE TABLE product_attribute_value (
    product_id INTEGER NOT NULL REFERENCES product(id) ON DELETE CASCADE,
    value_id   INTEGER NOT NULL REFERENCES attribute_value(id),
    PRIMARY KEY (product_id, value_id)
);

-- A variant can have several barcodes: the bottle (1), the pack (6), the bundle (24).
CREATE TABLE product_barcode (
    id         INTEGER PRIMARY KEY,
    product_id INTEGER NOT NULL REFERENCES product(id) ON DELETE CASCADE,
    code       TEXT NOT NULL UNIQUE,
    qty        REAL NOT NULL DEFAULT 1 CHECK (qty > 0),
    label      TEXT
);
CREATE INDEX product_barcode_product_idx ON product_barcode(product_id);

INSERT INTO product_template (id, name, name_ar, tva_rate, active)
    SELECT id, name, name_ar, CASE WHEN tva_rate IN (0, 9, 19) THEN tva_rate ELSE 19 END, active FROM product;
UPDATE product SET template_id = id;
INSERT INTO product_barcode (product_id, code, qty) SELECT id, barcode, 1 FROM product WHERE barcode IS NOT NULL;
UPDATE product SET barcode = NULL;

CREATE TABLE price_list (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    kind        TEXT NOT NULL DEFAULT 'store' CHECK (kind IN ('store', 'wholesale', 'customer', 'promo')),
    store_id    INTEGER REFERENCES store(id),
    customer_id INTEGER REFERENCES customer(id),
    date_from   TEXT,
    date_to     TEXT,
    active      INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE price_list_item (
    id            INTEGER PRIMARY KEY,
    price_list_id INTEGER NOT NULL REFERENCES price_list(id) ON DELETE CASCADE,
    product_id    INTEGER NOT NULL REFERENCES product(id) ON DELETE CASCADE,
    price         INTEGER NOT NULL CHECK (price >= 0),
    min_qty       REAL NOT NULL DEFAULT 0,
    UNIQUE (price_list_id, product_id, min_qty)
);

-- Stock: one internal location per store, plus one transit location for transfers.
CREATE TABLE location (
    id       INTEGER PRIMARY KEY,
    store_id INTEGER REFERENCES store(id),
    name     TEXT NOT NULL,
    kind     TEXT NOT NULL DEFAULT 'internal' CHECK (kind IN ('internal', 'transit')),
    active   INTEGER NOT NULL DEFAULT 1
);
INSERT INTO location (store_id, name, kind) SELECT id, name, 'internal' FROM store;
INSERT INTO location (store_id, name, kind) VALUES (NULL, 'Transit', 'transit');

CREATE TABLE lot (
    id         INTEGER PRIMARY KEY,
    product_id INTEGER NOT NULL REFERENCES product(id),
    code       TEXT NOT NULL,
    expiry     TEXT,
    UNIQUE (product_id, code)
);

-- lot_id 0 means "no lot", so that (product, location, lot) can be a key.
ALTER TABLE stock_move ADD COLUMN location_id INTEGER REFERENCES location(id);
ALTER TABLE stock_move ADD COLUMN lot_id INTEGER NOT NULL DEFAULT 0;
ALTER TABLE stock_move ADD COLUMN unit_cost INTEGER;
ALTER TABLE stock_move ADD COLUMN user_id INTEGER REFERENCES app_user(id);
ALTER TABLE stock_move ADD COLUMN ref TEXT;
CREATE INDEX stock_move_product_idx ON stock_move(product_id, date);

UPDATE stock_move SET location_id = (SELECT MIN(id) FROM location WHERE kind = 'internal');
-- The old demo data set stock_qty without a move: one opening move makes the history match.
INSERT INTO stock_move (date, product_id, qty, reason, location_id)
    SELECT datetime('now', 'localtime'), p.id,
           p.stock_qty - COALESCE((SELECT SUM(m.qty) FROM stock_move m WHERE m.product_id = p.id), 0),
           'opening', (SELECT MIN(id) FROM location WHERE kind = 'internal')
    FROM product p
    WHERE EXISTS (SELECT 1 FROM location WHERE kind = 'internal')
      AND abs(p.stock_qty - COALESCE((SELECT SUM(m.qty) FROM stock_move m WHERE m.product_id = p.id), 0)) > 0.0001;

CREATE TABLE stock_quant (
    product_id  INTEGER NOT NULL REFERENCES product(id),
    location_id INTEGER NOT NULL REFERENCES location(id),
    lot_id      INTEGER NOT NULL DEFAULT 0,
    qty         REAL NOT NULL DEFAULT 0,
    PRIMARY KEY (product_id, location_id, lot_id)
);
INSERT INTO stock_quant (product_id, location_id, lot_id, qty)
    SELECT product_id, location_id, lot_id, SUM(qty) FROM stock_move
    WHERE location_id IS NOT NULL GROUP BY product_id, location_id, lot_id;
UPDATE product SET stock_qty = COALESCE((
    SELECT SUM(q.qty) FROM stock_quant q JOIN location l ON l.id = q.location_id
    WHERE q.product_id = product.id AND l.kind = 'internal'), 0);

-- Stock is never written by hand: every move updates the quant and the product total.
CREATE TRIGGER stock_move_apply AFTER INSERT ON stock_move WHEN NEW.location_id IS NOT NULL
BEGIN
    INSERT INTO stock_quant (product_id, location_id, lot_id, qty)
        VALUES (NEW.product_id, NEW.location_id, NEW.lot_id, NEW.qty)
        ON CONFLICT (product_id, location_id, lot_id) DO UPDATE SET qty = qty + excluded.qty;
    UPDATE product SET stock_qty = stock_qty + NEW.qty
        WHERE id = NEW.product_id AND (SELECT kind FROM location WHERE id = NEW.location_id) = 'internal';
END;
CREATE TRIGGER stock_move_no_update BEFORE UPDATE ON stock_move
BEGIN SELECT RAISE(ABORT, 'stock_move_is_append_only'); END;
CREATE TRIGGER stock_move_no_delete BEFORE DELETE ON stock_move
BEGIN SELECT RAISE(ABORT, 'stock_move_is_append_only'); END;

CREATE TABLE reorder_rule (
    product_id INTEGER NOT NULL REFERENCES product(id) ON DELETE CASCADE,
    store_id   INTEGER NOT NULL REFERENCES store(id),
    min_qty    REAL NOT NULL DEFAULT 0,
    max_qty    REAL NOT NULL DEFAULT 0,
    PRIMARY KEY (product_id, store_id)
);
INSERT INTO reorder_rule (product_id, store_id, min_qty, max_qty)
    SELECT p.id, s.id, p.min_qty, 0 FROM product p, store s WHERE p.min_qty > 0;

CREATE TABLE receipt (
    id        INTEGER PRIMARY KEY,
    store_id  INTEGER NOT NULL REFERENCES store(id),
    supplier  TEXT,
    reference TEXT,
    date      TEXT NOT NULL,
    user_id   INTEGER REFERENCES app_user(id),
    state     TEXT NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'done', 'cancelled')),
    total     INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE receipt_line (
    id         INTEGER PRIMARY KEY,
    receipt_id INTEGER NOT NULL REFERENCES receipt(id) ON DELETE CASCADE,
    product_id INTEGER NOT NULL REFERENCES product(id),
    qty        REAL NOT NULL CHECK (qty > 0),
    unit_cost  INTEGER NOT NULL DEFAULT 0,
    lot_code   TEXT,
    expiry     TEXT
);

CREATE TABLE transfer (
    id            INTEGER PRIMARY KEY,
    from_store_id INTEGER NOT NULL REFERENCES store(id),
    to_store_id   INTEGER NOT NULL REFERENCES store(id),
    state         TEXT NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'sent', 'received', 'cancelled')),
    note          TEXT,
    created       TEXT NOT NULL,
    created_by    INTEGER REFERENCES app_user(id),
    sent          TEXT,
    received      TEXT,
    CHECK (from_store_id <> to_store_id)
);

CREATE TABLE transfer_line (
    id          INTEGER PRIMARY KEY,
    transfer_id INTEGER NOT NULL REFERENCES transfer(id) ON DELETE CASCADE,
    product_id  INTEGER NOT NULL REFERENCES product(id),
    lot_id      INTEGER NOT NULL DEFAULT 0,
    qty         REAL NOT NULL CHECK (qty > 0)
);

CREATE TABLE inventory (
    id           INTEGER PRIMARY KEY,
    store_id     INTEGER NOT NULL REFERENCES store(id),
    name         TEXT NOT NULL,
    category_id  INTEGER REFERENCES category(id),
    state        TEXT NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'done', 'cancelled')),
    created      TEXT NOT NULL,
    created_by   INTEGER REFERENCES app_user(id),
    validated    TEXT,
    validated_by INTEGER REFERENCES app_user(id)
);

CREATE TABLE inventory_line (
    id           INTEGER PRIMARY KEY,
    inventory_id INTEGER NOT NULL REFERENCES inventory(id) ON DELETE CASCADE,
    product_id   INTEGER NOT NULL REFERENCES product(id),
    lot_id       INTEGER NOT NULL DEFAULT 0,
    expected     REAL NOT NULL DEFAULT 0,
    counted      REAL,
    UNIQUE (inventory_id, product_id, lot_id)
);

-- Till: no sale outside an open session; one open session per register.
CREATE TABLE cash_session (
    id              INTEGER PRIMARY KEY,
    register_id     INTEGER NOT NULL REFERENCES register(id),
    store_id        INTEGER NOT NULL REFERENCES store(id),
    user_id         INTEGER NOT NULL REFERENCES app_user(id),
    state           TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'closed')),
    opened          TEXT NOT NULL,
    closed          TEXT,
    opening_float   INTEGER NOT NULL DEFAULT 0,
    expected_cash   INTEGER,
    counted_cash    INTEGER,
    gap             INTEGER,
    gap_approved_by INTEGER REFERENCES app_user(id)
);
CREATE UNIQUE INDEX cash_session_one_open_idx ON cash_session(register_id) WHERE state = 'open';

-- Notes and coins counted at opening and closing; denomination in centimes.
CREATE TABLE cash_count (
    session_id   INTEGER NOT NULL REFERENCES cash_session(id) ON DELETE CASCADE,
    moment       TEXT NOT NULL CHECK (moment IN ('open', 'close')),
    denomination INTEGER NOT NULL,
    count        INTEGER NOT NULL CHECK (count >= 0),
    PRIMARY KEY (session_id, moment, denomination)
);

CREATE TABLE cash_movement (
    id          INTEGER PRIMARY KEY,
    session_id  INTEGER NOT NULL REFERENCES cash_session(id),
    date        TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('in', 'out')),
    amount      INTEGER NOT NULL CHECK (amount > 0),
    reason      TEXT NOT NULL,
    user_id     INTEGER REFERENCES app_user(id),
    approved_by INTEGER REFERENCES app_user(id)
);

CREATE TABLE z_report (
    id         INTEGER PRIMARY KEY,
    session_id INTEGER NOT NULL UNIQUE REFERENCES cash_session(id),
    number     INTEGER NOT NULL UNIQUE,
    date       TEXT NOT NULL,
    data       TEXT NOT NULL
);

CREATE TABLE held_ticket (
    id          INTEGER PRIMARY KEY,
    register_id INTEGER NOT NULL REFERENCES register(id),
    user_id     INTEGER NOT NULL REFERENCES app_user(id),
    created     TEXT NOT NULL,
    label       TEXT,
    data        TEXT NOT NULL
);

-- A sale has several payments now; uid is made on the till so a sale sent twice is stored once.
CREATE TABLE sale_new (
    id          INTEGER PRIMARY KEY,
    uid         TEXT UNIQUE,
    date        TEXT NOT NULL,
    kind        TEXT NOT NULL DEFAULT 'sale' CHECK (kind IN ('sale', 'refund')),
    origin_id   INTEGER REFERENCES sale(id),
    store_id    INTEGER REFERENCES store(id),
    register_id INTEGER REFERENCES register(id),
    session_id  INTEGER REFERENCES cash_session(id),
    user_id     INTEGER REFERENCES app_user(id),
    customer_id INTEGER REFERENCES customer(id),
    subtotal    INTEGER NOT NULL DEFAULT 0,
    discount    INTEGER NOT NULL DEFAULT 0,
    stamp_duty  INTEGER NOT NULL DEFAULT 0,
    total       INTEGER NOT NULL
);
INSERT INTO sale_new (id, date, store_id, customer_id, subtotal, total)
    SELECT id, date, (SELECT MIN(id) FROM store), customer_id, total, total FROM sale;

CREATE TABLE sale_payment (
    id       INTEGER PRIMARY KEY,
    sale_id  INTEGER NOT NULL REFERENCES sale(id) ON DELETE CASCADE,
    method   TEXT NOT NULL CHECK (method IN ('cash', 'card', 'edahabia', 'baridimob', 'credit', 'voucher', 'points')),
    amount   INTEGER NOT NULL,
    tendered INTEGER
);
INSERT INTO sale_payment (sale_id, method, amount) SELECT id, payment, total FROM sale;

DROP TABLE sale;
ALTER TABLE sale_new RENAME TO sale;
CREATE INDEX sale_date_idx ON sale(date);
CREATE INDEX sale_session_idx ON sale(session_id);
CREATE INDEX sale_payment_sale_idx ON sale_payment(sale_id);

ALTER TABLE sale_line ADD COLUMN name TEXT;
ALTER TABLE sale_line ADD COLUMN discount INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sale_line ADD COLUMN tva_rate INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sale_line ADD COLUMN unit_cost INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sale_line ADD COLUMN lot_id INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sale_line ADD COLUMN origin_line_id INTEGER REFERENCES sale_line(id);
UPDATE sale_line SET
    name = (SELECT name FROM product WHERE id = sale_line.product_id),
    tva_rate = (SELECT tva_rate FROM product WHERE id = sale_line.product_id),
    unit_cost = (SELECT cost_price FROM product WHERE id = sale_line.product_id);
CREATE INDEX sale_line_sale_idx ON sale_line(sale_id);
"#;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error("{0}")]
    User(String),
}

impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn user_err<T>(code: impl Into<String>) -> Result<T> {
    Err(Error::User(code.into()))
}

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")?;
    crate::api::update::backup_before_migrations(&conn, path, MIGRATIONS.len() as i64)?;
    migrate(&conn)?;
    crate::auth::ensure_roles(&conn)?;
    Ok(conn)
}

// Foreign keys are off while a migration rebuilds a table (SQLite's documented procedure), then checked.
pub(crate) fn migrate(conn: &Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
        let applied = conn.execute_batch(&format!("BEGIN; {sql} PRAGMA user_version = {}; COMMIT;", i + 1));
        if applied.is_err() {
            let _ = conn.execute_batch("ROLLBACK;");
        }
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        applied?;
        let broken: i64 = conn.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get(0))?;
        if broken > 0 {
            return user_err(format!("migration_{}_broke_foreign_keys", i + 1));
        }
    }
    Ok(())
}

// The clock of the business code. The demo builder sets it to write a past day with the real functions;
// otherwise it is the local time. Per thread, so it never leaks into another request.
thread_local! {
    static CLOCK: std::cell::Cell<Option<chrono::NaiveDateTime>> = const { std::cell::Cell::new(None) };
}

pub fn set_clock(at: Option<chrono::NaiveDateTime>) {
    CLOCK.with(|c| c.set(at));
}

pub fn local_now() -> chrono::NaiveDateTime {
    CLOCK.with(|c| c.get()).unwrap_or_else(|| chrono::Local::now().naive_local())
}

pub(crate) fn now() -> String {
    local_now().format("%Y-%m-%d %H:%M:%S").to_string()
}

#[derive(Serialize, Deserialize)]
pub struct Product {
    pub id: Option<i64>,
    pub name: String,
    pub name_ar: Option<String>,
    pub barcode: Option<String>,
    pub sale_price: i64,
    pub cost_price: i64,
    pub tva_rate: i64,
    pub stock_qty: f64,
    pub min_qty: f64,
}

fn product_row(r: &rusqlite::Row) -> rusqlite::Result<Product> {
    Ok(Product {
        id: r.get(0)?,
        name: r.get(1)?,
        name_ar: r.get(2)?,
        barcode: r.get(3)?,
        sale_price: r.get(4)?,
        cost_price: r.get(5)?,
        tva_rate: r.get(6)?,
        stock_qty: r.get(7)?,
        min_qty: r.get(8)?,
    })
}

const PRODUCT_COLS: &str = "id, name, name_ar,
    (SELECT code FROM product_barcode b WHERE b.product_id = product.id ORDER BY qty, id LIMIT 1),
    sale_price, cost_price, tva_rate, stock_qty, min_qty";

pub fn search_products(conn: &Connection, query: &str, limit: i64) -> Result<Vec<Product>> {
    let like = format!("%{}%", query.trim());
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {PRODUCT_COLS} FROM product
         WHERE active = 1 AND (name LIKE ?1 OR name_ar LIKE ?1
               OR id IN (SELECT product_id FROM product_barcode WHERE code = ?2))
         ORDER BY name LIMIT ?3"
    ))?;
    let rows = stmt.query_map(params![like, query.trim(), limit], product_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn product_by_barcode(conn: &Connection, barcode: &str) -> Result<Option<Product>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {PRODUCT_COLS} FROM product
                 WHERE active = 1 AND id = (SELECT product_id FROM product_barcode WHERE code = ?1)"
            ),
            [barcode.trim()],
            product_row,
        )
        .optional()?)
}

// A simple article: one template with one variant. Variants are made by the catalogue screens.
pub fn save_product(conn: &Connection, p: &Product, store_id: Option<i64>, user_id: Option<i64>) -> Result<i64> {
    if p.name.trim().is_empty() {
        return Err(Error::User("name_required".into()));
    }
    let barcode = p.barcode.as_deref().map(str::trim).filter(|b| !b.is_empty());
    let tx = conn.unchecked_transaction()?;
    let id = match p.id {
        Some(id) => {
            tx.execute(
                "UPDATE product_template SET name=?1, name_ar=?2, tva_rate=?3
                 WHERE id = (SELECT template_id FROM product WHERE id = ?4)",
                params![p.name.trim(), p.name_ar, p.tva_rate, id],
            )?;
            tx.execute(
                "UPDATE product SET name=?1, name_ar=?2, sale_price=?3, cost_price=?4, tva_rate=?5 WHERE id=?6",
                params![p.name.trim(), p.name_ar, p.sale_price, p.cost_price, p.tva_rate, id],
            )?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO product_template (name, name_ar, tva_rate) VALUES (?1, ?2, ?3)",
                params![p.name.trim(), p.name_ar, p.tva_rate],
            )?;
            let template_id = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO product (template_id, name, name_ar, sale_price, cost_price, tva_rate)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![template_id, p.name.trim(), p.name_ar, p.sale_price, p.cost_price, p.tva_rate],
            )?;
            let id = tx.last_insert_rowid();
            if p.stock_qty != 0.0 {
                let location = crate::stock::store_location(&tx, crate::stock::session_store(store_id)?)?;
                let mut m = crate::stock::Move::new(id, location, p.stock_qty, "initial");
                m.unit_cost = Some(p.cost_price);
                m.user_id = user_id;
                crate::stock::add_move(&tx, &m)?;
            }
            id
        }
    };
    tx.execute("DELETE FROM product_barcode WHERE product_id = ?1 AND qty = 1", [id])?;
    if let Some(code) = barcode {
        let taken = tx.execute("INSERT OR IGNORE INTO product_barcode (product_id, code, qty) VALUES (?1, ?2, 1)", params![id, code])?;
        if taken == 0 {
            return Err(Error::User("barcode_taken".into()));
        }
    }
    tx.commit()?;
    Ok(id)
}

pub fn adjust_stock(conn: &Connection, product_id: i64, qty: f64, reason: &str, store_id: Option<i64>, user_id: Option<i64>) -> Result<()> {
    let location = crate::stock::store_location(conn, crate::stock::session_store(store_id)?)?;
    let mut m = crate::stock::Move::new(product_id, location, qty, reason);
    m.user_id = user_id;
    crate::stock::add_move(conn, &m)?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
pub struct Customer {
    pub id: Option<i64>,
    pub name: String,
    pub phone: Option<String>,
    pub loyalty_card: Option<String>,
    pub credit_limit: i64,
    pub balance: i64,
    pub points: i64,
}

pub fn list_customers(conn: &Connection, query: &str) -> Result<Vec<Customer>> {
    let like = format!("%{}%", query.trim());
    let mut stmt = conn.prepare_cached(
        "SELECT id, name, phone, loyalty_card, credit_limit, balance, points FROM customer
         WHERE name LIKE ?1 OR phone LIKE ?1 OR loyalty_card = ?2 ORDER BY name LIMIT 200",
    )?;
    let rows = stmt.query_map(params![like, query.trim()], |r| {
        Ok(Customer {
            id: r.get(0)?,
            name: r.get(1)?,
            phone: r.get(2)?,
            loyalty_card: r.get(3)?,
            credit_limit: r.get(4)?,
            balance: r.get(5)?,
            points: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn save_customer(conn: &Connection, c: &Customer) -> Result<i64> {
    if c.name.trim().is_empty() {
        return Err(Error::User("name_required".into()));
    }
    let card = c.loyalty_card.as_deref().map(str::trim).filter(|b| !b.is_empty());
    match c.id {
        Some(id) => {
            conn.execute(
                "UPDATE customer SET name=?1, phone=?2, loyalty_card=?3, credit_limit=?4 WHERE id=?5",
                params![c.name.trim(), c.phone, card, c.credit_limit, id],
            )?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO customer (name, phone, loyalty_card, credit_limit) VALUES (?1, ?2, ?3, ?4)",
                params![c.name.trim(), c.phone, card, c.credit_limit],
            )?;
            Ok(conn.last_insert_rowid())
        }
    }
}

// Demo articles used by the unit tests; the real demo catalogue is catalog::seed_demo.
#[cfg(test)]
pub fn seed_demo(conn: &Connection, store_id: Option<i64>) -> Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM product", [], |r| r.get(0))?;
    if count > 0 {
        return Err(Error::User("catalog_not_empty".into()));
    }
    let demo = [
        ("Lait 1L", "حليب 1 لتر", "6130000000011", 6_500, 9),
        ("Pain", "خبز", "6130000000028", 1_000, 0),
        ("Huile 5L", "زيت 5 لتر", "6130000000035", 65_000, 9),
        ("Sucre 1kg", "سكر 1 كغ", "6130000000042", 11_000, 9),
        ("Café 250g", "قهوة 250 غ", "6130000000059", 42_000, 19),
        ("Eau minérale 1,5L", "ماء معدني 1.5 لتر", "6130000000066", 4_500, 19),
        ("Semoule 1kg", "سميد 1 كغ", "6130000000073", 9_000, 9),
        ("Yaourt", "ياغورت", "6130000000080", 2_500, 19),
    ];
    for (name, name_ar, barcode, price, tva) in demo {
        let product = Product {
            id: None, name: name.into(), name_ar: Some(name_ar.into()), barcode: Some(barcode.into()),
            sale_price: price, cost_price: price * 80 / 100, tva_rate: tva, stock_qty: 50.0, min_qty: 0.0,
        };
        save_product(conn, &product, store_id, None)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_3_keeps_old_barcodes_stock_and_sales() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(&format!("{} {} PRAGMA user_version = 2;", MIGRATIONS[0], MIGRATIONS[1])).unwrap();
        conn.execute_batch(
            "INSERT INTO store (name) VALUES ('Centre');
             INSERT INTO product (name, barcode, sale_price, stock_qty, min_qty) VALUES ('Lait', '6130000000011', 6500, 50, 10);
             INSERT INTO sale (date, total, payment) VALUES ('2026-12-01 10:00:00', 13000, 'credit');
             INSERT INTO sale_line (sale_id, product_id, qty, unit_price, total) VALUES (1, 1, 2, 6500, 13000);
             INSERT INTO stock_move (date, product_id, qty, reason, sale_id) VALUES ('2026-12-01 10:00:00', 1, -2, 'sale', 1);",
        )
        .unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrate(&conn).unwrap();

        let (code, stock, quant): (String, f64, f64) = conn
            .query_row(
                "SELECT b.code, p.stock_qty, (SELECT SUM(qty) FROM stock_quant WHERE product_id = p.id)
                 FROM product p JOIN product_barcode b ON b.product_id = p.id",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!((code.as_str(), stock, quant), ("6130000000011", 50.0, 50.0));
        let paid: (String, i64) =
            conn.query_row("SELECT method, amount FROM sale_payment WHERE sale_id = 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(paid, ("credit".to_string(), 13000));
        let min: f64 = conn.query_row("SELECT min_qty FROM reorder_rule WHERE product_id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(min, 10.0);
    }

    // A database at user_version 9: an inventory validated and one being counted, from the first inventory screens.
    #[test]
    fn migration_stock_2_keeps_old_inventories() {
        let conn = Connection::open_in_memory().unwrap();
        let last = MIGRATIONS.iter().position(|m| *m == crate::stock::MIGRATION_2).unwrap();
        assert_eq!(last, 9);
        for sql in &MIGRATIONS[..last] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(&format!("PRAGMA user_version = {last};")).unwrap();
        conn.execute_batch(
            "INSERT INTO store (name) VALUES ('Centre');
             INSERT INTO location (id, store_id, name) VALUES (2, 1, 'Centre');
             INSERT INTO category (name) VALUES ('Conserves');
             INSERT INTO product_template (name, category_id) VALUES ('Thon', 1), ('Lait', NULL);
             INSERT INTO product (template_id, name, sale_price, cost_price) VALUES (1, 'Thon', 400, 250), (2, 'Lait', 200, 100);
             INSERT INTO stock_move (date, product_id, location_id, qty, unit_cost, reason) VALUES
                 ('2026-11-01 08:00:00', 1, 2, 10, 250, 'receipt'), ('2026-11-01 08:00:00', 2, 2, 20, 100, 'receipt');
             INSERT INTO inventory (store_id, name, category_id, state, created, validated) VALUES
                 (1, 'Conserves', 1, 'done', '2026-11-02 20:00:00', '2026-11-02 21:00:00'),
                 (1, 'Complet', NULL, 'draft', '2026-11-05 20:00:00', NULL);
             INSERT INTO inventory_line (inventory_id, product_id, expected, counted) VALUES (1, 1, 10, 8), (2, 1, 8, NULL), (2, 2, 20, 19);
             INSERT INTO stock_move (date, product_id, location_id, qty, unit_cost, reason, ref)
                 VALUES ('2026-11-02 21:00:00', 1, 2, -2, 250, 'inventory', 'inventory:1');
             INSERT INTO stock_move (date, product_id, location_id, qty, reason) VALUES ('2026-11-06 10:00:00', 2, 2, -1, 'sale');",
        )
        .unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrate(&conn).unwrap();

        let old = crate::stock::get_inventory(&conn, 1, 1, true).unwrap();
        assert_eq!((old["scope"].as_str(), old["scope_names"][0]["name"].as_str()), (Some("categories"), Some("Conserves")));
        let l = &old["lines"][0];
        assert_eq!((l["expected"].as_f64(), l["counted"].as_f64(), l["gap_value"].as_i64()), (Some(10.0), Some(8.0), Some(-500)));
        assert_eq!(crate::stock::list_inventories(&conn, 1, true).unwrap()[1]["net_value"].as_i64(), Some(-500));
        let last_counted: String = conn.query_row("SELECT last_counted FROM product_store WHERE product_id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(last_counted, "2026-11-02 21:00:00");

        // The draft keeps its count and its expected quantity of the creation, as before.
        let draft = crate::stock::get_inventory(&conn, 1, 2, true).unwrap();
        let milk = draft["lines"].as_array().unwrap().iter().find(|l| l["product_id"] == 2).unwrap().clone();
        assert_eq!((milk["expected"].as_f64(), milk["counted"].as_f64(), milk["entries"].as_i64()), (Some(20.0), Some(19.0), Some(1)));
        crate::stock::count_inventory(&conn, 1, 2, 1, 7.0, true).unwrap();
        assert_eq!(crate::stock::validate_inventory(&conn, 1, None, 2, "keep").unwrap(), 2);
        let stock: f64 = conn.query_row("SELECT stock_qty FROM product WHERE id = 2", [], |r| r.get(0)).unwrap();
        assert_eq!(stock, 18.0, "the sale after the old count stays");
    }

    // Serials come last: an existing article is not followed by serial and keeps its stock.
    #[test]
    fn migration_serial_keeps_articles_untracked() {
        let conn = Connection::open_in_memory().unwrap();
        let last = MIGRATIONS.iter().position(|m| *m == crate::serial::MIGRATION).unwrap();
        for sql in &MIGRATIONS[..last] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(&format!("PRAGMA user_version = {last};")).unwrap();
        conn.execute_batch(
            "INSERT INTO store (name) VALUES ('Centre');
             INSERT INTO location (id, store_id, name) VALUES (2, 1, 'Centre');
             INSERT INTO product_template (name) VALUES ('Téléphone');
             INSERT INTO product (template_id, name, sale_price, cost_price) VALUES (1, 'Téléphone', 5000000, 4000000);
             INSERT INTO stock_move (date, product_id, location_id, qty, unit_cost, reason) VALUES ('2026-12-01 08:00:00', 1, 2, 3, 4000000, 'receipt');",
        )
        .unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrate(&conn).unwrap();
        let flags: (i64, i64) =
            conn.query_row("SELECT track_serials, warranty_months FROM product_template WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(flags, (0, 0));
        assert!(!crate::serial::tracks(&conn, 1).unwrap());
        // The old article still moves without serials.
        crate::stock::add_move(&conn, &crate::stock::Move::new(1, 2, -1.0, "sale")).unwrap();
        assert_eq!(crate::stock::qty_in_store(&conn, 1, 1).unwrap(), 2.0);
    }

    // Promotions and capped prices of the previous version stay as they were.
    #[test]
    fn migration_catalog_keeps_promotions_and_caps() {
        let conn = Connection::open_in_memory().unwrap();
        let last = MIGRATIONS.iter().position(|m| *m == crate::catalog::MIGRATION).unwrap();
        for sql in &MIGRATIONS[..last] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(&format!("PRAGMA user_version = {last};")).unwrap();
        conn.execute_batch(
            "INSERT INTO store (name) VALUES ('Centre');
             INSERT INTO product_template (name, max_price) VALUES ('Lait', 2500);
             INSERT INTO product (template_id, name, sale_price, cost_price) VALUES (1, 'Lait', 3000, 2000);
             INSERT INTO promotion (name, kind, value) VALUES ('Lait -10 %', 'percent', 1000);
             INSERT INTO promotion_target (promotion_id, kind, target_id) VALUES (1, 'product', 1);
             INSERT INTO promotion_store (promotion_id, store_id) VALUES (1, 1);",
        )
        .unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrate(&conn).unwrap();
        assert_eq!(crate::catalog::price_for(&conn, 1, Some(1), None, 1.0).unwrap(), 2500, "the article's cap still applies");
        let p = crate::catalog::get_promotion(&conn, 1).unwrap();
        assert_eq!((p.targets.len(), p.targets[0].kind.as_str(), p.store_ids), (1, "product", vec![1]));
        conn.execute("INSERT INTO promotion_target (promotion_id, kind, target_id) VALUES (1, 'template', 1)", []).unwrap();
    }

    // A database of the previous version: a paid old receipt, a later one still owed, a return, a draft.
    #[test]
    fn migration_purchase_2_keeps_old_receipts_and_debts() {
        let conn = Connection::open_in_memory().unwrap();
        let last = MIGRATIONS.iter().position(|m| *m == crate::purchase::MIGRATION_2).unwrap();
        for sql in &MIGRATIONS[..last] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(&format!("PRAGMA user_version = {last};")).unwrap();
        conn.execute_batch(
            "INSERT INTO store (name) VALUES ('Centre');
             INSERT INTO product (name, sale_price, cost_price, tva_rate) VALUES ('Lait', 200, 100, 9), ('Café', 900, 500, 19);
             INSERT INTO supplier (name, created) VALUES ('Atlas', '2026-11-01 08:00:00');
             INSERT INTO receipt (store_id, supplier_id, supplier, date, validated, state, total, on_account) VALUES
                 (1, 1, 'Atlas', '2026-11-02 09:00:00', '2026-11-02 09:00:00', 'done', 2400, 1),
                 (1, 1, 'Atlas', '2026-11-20 09:00:00', NULL, 'draft', 0, 1);
             INSERT INTO receipt_line (receipt_id, product_id, qty, unit_cost) VALUES (1, 1, 10, 120), (1, 2, 2, 600), (2, 2, 3, 610);
             INSERT INTO stock_move (date, product_id, location_id, qty, unit_cost, reason, ref)
                 VALUES ('2026-11-03 10:00:00', 1, (SELECT id FROM location LIMIT 1), -1, 120, 'supplier_return', 'receipt:1');
             INSERT INTO purchase_order (store_id, supplier_id, created, total) VALUES (1, 1, '2026-11-01', 500);
             INSERT INTO purchase_order_line (order_id, product_id, qty, unit_price) VALUES (1, 2, 1, 500);",
        )
        .unwrap();
        // Before: receipt 2 400 − return 1 × 120.
        let before = 2400 - 120;
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrate(&conn).unwrap();

        assert_eq!(crate::purchase::supplier_balance(&conn, 1).unwrap(), before, "no debt change");
        let line: (i64, i64, i64, f64, f64, f64) = conn
            .query_row("SELECT price, unit_cost, tva_rate, discount, free_qty, debt_unit FROM receipt_line WHERE id = 1", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
            })
            .unwrap();
        assert_eq!(line, (120, 120, 9, 0.0, 0.0, 120.0), "old cost = price HT net, VAT from the product");
        let head: (i64, i64, i64, i64) =
            conn.query_row("SELECT total, total_ht, total_tva, with_tva FROM receipt WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap();
        assert_eq!(head, (2400, 2400, 0, 0));
        let reg = crate::purchase::register(&conn, "2026-11-01", "2026-11-30").unwrap();
        assert_eq!((reg["totals"]["ttc"].as_i64(), reg["totals"]["tva"].as_i64(), reg["totals"]["untaxed"].as_i64()), (Some(2280), Some(0), Some(2280)));
        let order_tva: i64 = conn.query_row("SELECT tva_rate FROM purchase_order_line", [], |r| r.get(0)).unwrap();
        assert_eq!(order_tva, 19);

        // The draft now counts its VAT when validated.
        assert_eq!(conn.query_row("SELECT with_tva FROM receipt WHERE id = 2", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        assert_eq!(crate::stock::validate_receipt(&conn, 1, None, 2).unwrap(), 1830 + 348);
    }

}
