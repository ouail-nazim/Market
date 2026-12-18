// Type of shop (Administration › Activité): one software sold to bag shops, cosmetics, phone shops, supérettes…
// The type sets a preset: which features show (a switch per feature, kept in `setting`), starter categories, brands
// and attributes of the trade (only on a catalogue without categories) and a few defaults (VAT, unit, labels, receipt).
// A switched-off feature only hides its menus, tabs and fields: no data is deleted, switching it on shows it again.
use crate::api::arg;
use crate::auth::{require, require_any, Ctx};
use crate::db::{user_err, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

// Databases made before the type existed: the type of a demo shop is read from its company name; any other is
// "general". The feature switches are not written: a missing switch is on, so nothing changes for them.
pub const MIGRATION: &str = r#"
INSERT OR IGNORE INTO setting (key, value)
SELECT 'business_type', CASE name
    WHEN 'Phone Store' THEN 'phone'
    WHEN 'Supérette Essalam' THEN 'superette'
    WHEN 'Jannah Market' THEN 'superette'
    WHEN 'Supérette El Baraka' THEN 'superette'
    WHEN 'Parfumerie Yasmine' THEN 'parfumerie'
    WHEN 'Cosmétiques Lina Beauty' THEN 'cosmetiques'
    WHEN 'Boutique Nour – Mode femme' THEN 'vetements'
    WHEN 'Sacs & Accessoires Dalia' THEN 'sacs'
    WHEN 'Boucherie El Hadj' THEN 'boucherie'
    ELSE 'general' END
FROM company WHERE id = 1;
"#;

// The net content switch came after the types: a bag, clothes or phone shop whose articles have no net content
// gets it off, like a new one.
pub const MIGRATION_2: &str = r#"
INSERT OR IGNORE INTO setting (key, value)
SELECT 'feature_unit_price', '0' FROM setting
WHERE key = 'business_type' AND value IN ('sacs', 'vetements', 'phone')
  AND NOT EXISTS (SELECT 1 FROM product WHERE net_qty IS NOT NULL);
"#;

pub const TYPES: [&str; 8] = ["sacs", "cosmetiques", "phone", "superette", "parfumerie", "vetements", "boucherie", "general"];

pub const FEATURES: [&str; 12] = ["serials", "sav", "services", "variants", "seasons", "reservations", "expiry", "weighed",
    "unit_price", "cutting", "loyalty", "credit"];

// Same order as FEATURES.
fn preset_features(kind: &str) -> [bool; 12] {
    // unit_price: the net content of an article ("500 g", "1,5 L") and its price per kg or litre on the label.
    //                   serials sav    services variants seasons resa   expiry weighed unit_p cutting loyalty credit
    match kind {
        "sacs" =>        [false,  false, true,    true,    true,   true,  false, false,  false, false,  true,   true],
        "cosmetiques" => [false,  false, false,   true,    false,  true,  true,  false,  true,  false,  true,   true],
        "phone" =>       [true,   true,  true,    true,    false,  true,  false, false,  false, false,  true,   true],
        "superette" =>   [false,  false, false,   true,    false,  false, true,  true,   true,  false,  true,   true],
        "parfumerie" =>  [false,  false, true,    true,    false,  true,  true,  false,  true,  false,  true,   true],
        "vetements" =>   [false,  false, true,    true,    true,   true,  false, false,  false, false,  true,   true],
        "boucherie" =>   [false,  false, false,   true,    false,  true,  true,  true,   true,  true,   true,   true],
        _ =>             [true; 12],
    }
}

type Names = &'static [(&'static str, &'static str)];

struct Starter {
    categories: Names,
    brands: Names,
    // (name, name in Arabic, values)
    attributes: &'static [(&'static str, &'static str, Names)],
    // Categories whose new articles get the serial number (IMEI) ticked.
    serial_categories: &'static [&'static str],
}

const COLOURS: Names = &[("Noir", "أسود"), ("Blanc", "أبيض"), ("Marron", "بني"), ("Beige", "بيج"), ("Rouge", "أحمر"), ("Bleu", "أزرق")];

fn starter(kind: &str) -> Starter {
    match kind {
        "sacs" => Starter {
            categories: &[("Sacs à main", "حقائب يد"), ("Pochettes", "حقائب صغيرة"), ("Sacs à dos", "حقائب ظهر"),
                          ("Portefeuilles", "محافظ"), ("Valises", "حقائب سفر"), ("Accessoires", "إكسسوارات")],
            brands: &[("Guess", "غيس"), ("Michael Kors", "مايكل كورس"), ("David Jones", "ديفيد جونز"), ("Lancaster", "لانكستر")],
            attributes: &[("Couleur", "اللون", COLOURS)],
            serial_categories: &[],
        },
        "cosmetiques" => Starter {
            categories: &[("Soins visage", "العناية بالوجه"), ("Maquillage", "مكياج"), ("Cheveux", "الشعر"), ("Corps", "الجسم"),
                          ("Parfums", "عطور"), ("Accessoires beauté", "إكسسوارات التجميل")],
            brands: &[("L'Oréal", "لوريال"), ("Garnier", "غارنييه"), ("Nivea", "نيفيا"), ("Maybelline", "ميبيلين"),
                      ("Bioderma", "بيوديرما"), ("Venus", "فينوس")],
            attributes: &[("Teinte", "الدرجة", &[("Claire", "فاتحة"), ("Moyenne", "متوسطة"), ("Foncée", "داكنة")])],
            serial_categories: &[],
        },
        "phone" => Starter {
            categories: &[("Smartphones", "هواتف ذكية"), ("Téléphones basiques", "هواتف عادية"), ("Tablettes", "لوحات إلكترونية"),
                          ("Accessoires", "إكسسوارات"), ("Pièces détachées", "قطع غيار"), ("Services", "خدمات")],
            brands: &[("Samsung", "سامسونج"), ("Apple", "آبل"), ("Xiaomi", "شاومي"), ("Oppo", "أوبو"), ("Realme", "ريلمي"),
                      ("Condor", "كوندور"), ("Itel", "آيتل")],
            attributes: &[("Couleur", "اللون", COLOURS),
                          ("Stockage", "سعة التخزين", &[("64 Go", "64 جيغا"), ("128 Go", "128 جيغا"), ("256 Go", "256 جيغا")])],
            serial_categories: &["Smartphones", "Téléphones basiques", "Tablettes"],
        },
        "superette" => Starter {
            categories: &[("Épicerie", "بقالة"), ("Boissons", "مشروبات"), ("Produits laitiers", "مشتقات الحليب"),
                          ("Boulangerie", "مخبزة"), ("Fruits et légumes", "خضر وفواكه"), ("Hygiène et entretien", "النظافة والتنظيف"),
                          ("Confiserie", "حلويات")],
            brands: &[("Cevital", "سيفيتال"), ("Soummam", "صومام"), ("Ifri", "إفري"), ("Hamoud Boualem", "حمود بوعلام"),
                      ("Danone", "دانون"), ("Amor Benamor", "عمر بن عمر")],
            attributes: &[],
            serial_categories: &[],
        },
        "parfumerie" => Starter {
            categories: &[("Parfums femme", "عطور نسائية"), ("Parfums homme", "عطور رجالية"), ("Parfums orientaux", "عطور شرقية"),
                          ("Coffrets", "علب هدايا"), ("Soins", "العناية"), ("Accessoires", "إكسسوارات")],
            brands: &[("Dior", "ديور"), ("Chanel", "شانيل"), ("Yves Saint Laurent", "إيف سان لوران"), ("Lattafa", "لطافة"),
                      ("Ard Al Zaafaran", "أرض الزعفران")],
            attributes: &[("Contenance", "الحجم", &[("30 ml", "30 مل"), ("50 ml", "50 مل"), ("100 ml", "100 مل")])],
            serial_categories: &[],
        },
        "vetements" => Starter {
            categories: &[("Femme", "نساء"), ("Homme", "رجال"), ("Enfant", "أطفال"), ("Robes et abayas", "فساتين وعبايات"),
                          ("Chaussures", "أحذية"), ("Accessoires", "إكسسوارات")],
            brands: &[("LC Waikiki", "إل سي وايكيكي"), ("Defacto", "ديفاكتو"), ("Zara", "زارا")],
            attributes: &[("Taille", "المقاس", &[("S", "S"), ("M", "M"), ("L", "L"), ("XL", "XL"), ("XXL", "XXL")]),
                          ("Couleur", "اللون", COLOURS)],
            serial_categories: &[],
        },
        "boucherie" => Starter {
            categories: &[("Agneau", "لحم الغنم"), ("Bœuf", "لحم البقر"), ("Volaille", "دواجن"), ("Viande hachée", "لحم مفروم"),
                          ("Abats", "أحشاء"), ("Merguez et préparations", "مرقاز ومستحضرات")],
            brands: &[],
            attributes: &[],
            serial_categories: &[],
        },
        _ => Starter { categories: &[], brands: &[], attributes: &[], serial_categories: &[] },
    }
}

// Defaults of the trade: what a new article starts with, the label size, the line printed under the receipt.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Defaults {
    pub tva: i64,
    pub uom: String,
    pub label_format: String,
    pub receipt_footer: String,
    pub receipt_footer_ar: String,
    pub warranty_months: i64,
    pub track_lots: bool,
    #[serde(default)]
    pub serial_category_ids: Vec<i64>,
}

fn preset_defaults(kind: &str) -> Defaults {
    let (tva, uom, label, footer, footer_ar, warranty, lots) = match kind {
        "sacs" => (19, "unit", "medium", "Échange sous 7 jours avec le ticket, article non utilisé.",
                   "الاستبدال خلال 7 أيام مع التذكرة، سلعة غير مستعملة.", 0, false),
        "cosmetiques" => (19, "unit", "small", "Produits ouverts ni repris ni échangés.", "المنتجات المفتوحة لا ترجع ولا تستبدل.", 0, true),
        "phone" => (19, "unit", "medium", "Garantie sur présentation de ce ticket et de la boîte d'origine.",
                    "الضمان بتقديم هذه التذكرة والعلبة الأصلية.", 12, false),
        "parfumerie" => (19, "unit", "small", "Parfums ouverts ni repris ni échangés.", "العطور المفتوحة لا ترجع ولا تستبدل.", 0, false),
        "vetements" => (19, "unit", "small", "Échange sous 7 jours avec le ticket et l'étiquette.",
                        "الاستبدال خلال 7 أيام مع التذكرة والملصقة.", 0, false),
        "boucherie" => (9, "kg", "large", "", "", 0, true),
        "superette" => (19, "unit", "medium", "", "", 0, false),
        _ => (19, "unit", "medium", "", "", 0, false),
    };
    Defaults {
        tva, uom: uom.into(), label_format: label.into(), receipt_footer: footer.into(), receipt_footer_ar: footer_ar.into(),
        warranty_months: warranty, track_lots: lots, serial_category_ids: vec![],
    }
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Business {
    pub kind: String,
    pub features: BTreeMap<String, bool>,
    pub defaults: Defaults,
}

#[derive(Deserialize)]
pub struct BusinessInput {
    pub kind: String,
    pub features: BTreeMap<String, bool>,
    pub defaults: Defaults,
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn.query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

fn put(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute("INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                 params![key, value])?;
    Ok(())
}

pub fn business(conn: &Connection) -> Result<Business> {
    let kind = setting(conn, "business_type")?.filter(|k| TYPES.contains(&k.as_str())).unwrap_or_else(|| "general".into());
    let mut features = BTreeMap::new();
    for f in FEATURES {
        features.insert(f.to_string(), setting(conn, &format!("feature_{f}"))?.as_deref() != Some("0"));
    }
    let base = preset_defaults("general");
    let text = |k: &str, d: &str| -> Result<String> { Ok(setting(conn, k)?.unwrap_or_else(|| d.to_string())) };
    let num = |k: &str, d: i64| -> Result<i64> { Ok(setting(conn, k)?.and_then(|v| v.parse().ok()).unwrap_or(d)) };
    let defaults = Defaults {
        tva: num("default_tva", base.tva)?,
        uom: text("default_uom", &base.uom)?,
        label_format: text("default_label_format", &base.label_format)?,
        receipt_footer: text("receipt_footer", "")?,
        receipt_footer_ar: text("receipt_footer_ar", "")?,
        warranty_months: num("default_warranty_months", 0)?,
        track_lots: num("default_track_lots", 0)? != 0,
        serial_category_ids: serde_json::from_str(&text("serial_category_ids", "[]")?).unwrap_or_default(),
    };
    Ok(Business { kind, features, defaults })
}

// What each type proposes, for the setup screen and the Activité screen (they show it before saving).
pub fn presets() -> Value {
    let mut out = serde_json::Map::new();
    for kind in TYPES {
        let f = preset_features(kind);
        let features: BTreeMap<&str, bool> = FEATURES.iter().copied().zip(f).collect();
        out.insert(kind.into(), json!({ "features": features, "defaults": preset_defaults(kind),
                                        "categories": starter(kind).categories.len() }));
    }
    Value::Object(out)
}

// Which features the data already uses: the Activité screen warns before hiding one of them.
pub fn in_use(conn: &Connection) -> Result<BTreeMap<String, bool>> {
    let checks = [
        ("serials", "SELECT EXISTS (SELECT 1 FROM product_template WHERE track_serials = 1) OR EXISTS (SELECT 1 FROM serial)"),
        ("sav", "SELECT EXISTS (SELECT 1 FROM sav_ticket)"),
        ("services", "SELECT EXISTS (SELECT 1 FROM product_template WHERE service = 1)"),
        ("variants", "SELECT EXISTS (SELECT 1 FROM product_attribute_value)"),
        ("seasons", "SELECT EXISTS (SELECT 1 FROM product_template WHERE season_id IS NOT NULL)"),
        ("reservations", "SELECT EXISTS (SELECT 1 FROM reservation)"),
        ("expiry", "SELECT EXISTS (SELECT 1 FROM product_template WHERE track_lots = 1)"),
        ("weighed", "SELECT EXISTS (SELECT 1 FROM product_template WHERE by_weight = 1)"),
        ("unit_price", "SELECT EXISTS (SELECT 1 FROM product WHERE net_qty IS NOT NULL)"),
        ("cutting", "SELECT EXISTS (SELECT 1 FROM transform) OR EXISTS (SELECT 1 FROM transform_template)"),
        ("loyalty", "SELECT EXISTS (SELECT 1 FROM loyalty_entry)"),
        ("credit", "SELECT EXISTS (SELECT 1 FROM customer_entry)"),
    ];
    let mut out = BTreeMap::new();
    for (f, sql) in checks {
        out.insert(f.to_string(), conn.query_row(sql, [], |r| r.get::<_, bool>(0))?);
    }
    Ok(out)
}

fn check(input: &BusinessInput) -> Result<()> {
    if !TYPES.contains(&input.kind.as_str()) {
        return user_err("bad_business_type");
    }
    if input.features.keys().any(|k| !FEATURES.contains(&k.as_str())) {
        return user_err("bad_feature");
    }
    let d = &input.defaults;
    if ![0, 9, 19].contains(&d.tva) || !["unit", "kg", "l"].contains(&d.uom.as_str())
        || !["small", "medium", "large"].contains(&d.label_format.as_str()) || !(0..=120).contains(&d.warranty_months)
        || d.receipt_footer.chars().count() > 200 || d.receipt_footer_ar.chars().count() > 200
    {
        return user_err("bad_settings");
    }
    Ok(())
}

// Writes the type, the switches and the defaults; adds the starter catalogue of the type when there is no category.
// Never deletes anything. The loyalty switch also starts or stops the points (Clients › Réglages).
fn write(conn: &Connection, input: &BusinessInput) -> Result<bool> {
    put(conn, "business_type", &input.kind)?;
    for f in FEATURES {
        let on = input.features.get(f).copied().unwrap_or(true);
        put(conn, &format!("feature_{f}"), if on { "1" } else { "0" })?;
    }
    if let Some(on) = input.features.get("loyalty") {
        put(conn, "loyalty_enabled", if *on { "1" } else { "0" })?;
    }
    let d = &input.defaults;
    put(conn, "default_tva", &d.tva.to_string())?;
    put(conn, "default_uom", &d.uom)?;
    put(conn, "default_label_format", &d.label_format)?;
    put(conn, "receipt_footer", d.receipt_footer.trim())?;
    put(conn, "receipt_footer_ar", d.receipt_footer_ar.trim())?;
    put(conn, "default_warranty_months", &d.warranty_months.to_string())?;
    put(conn, "default_track_lots", if d.track_lots { "1" } else { "0" })?;
    let mut serial_ids = d.serial_category_ids.clone();
    let empty: bool = conn.query_row("SELECT NOT EXISTS (SELECT 1 FROM category)", [], |r| r.get(0))?;
    if empty {
        let s = starter(&input.kind);
        for (name, ar) in s.categories {
            conn.execute("INSERT INTO category (name, name_ar) VALUES (?1, ?2)", params![name, ar])?;
            if s.serial_categories.contains(name) {
                serial_ids.push(conn.last_insert_rowid());
            }
        }
        for (name, ar) in s.brands {
            conn.execute("INSERT OR IGNORE INTO brand (name, name_ar) VALUES (?1, ?2)", params![name, ar])?;
        }
        for (name, ar, values) in s.attributes {
            conn.execute("INSERT OR IGNORE INTO attribute (name, name_ar) VALUES (?1, ?2)", params![name, ar])?;
            let id: i64 = conn.query_row("SELECT id FROM attribute WHERE name = ?1", [name], |r| r.get(0))?;
            for (v, v_ar) in *values {
                conn.execute("INSERT OR IGNORE INTO attribute_value (attribute_id, name, name_ar) VALUES (?1, ?2, ?3)",
                             params![id, v, v_ar])?;
            }
        }
    }
    serial_ids.sort_unstable();
    serial_ids.dedup();
    put(conn, "serial_category_ids", &json!(serial_ids).to_string())?;
    Ok(empty)
}

pub fn save(conn: &Connection, ctx: &Ctx, input: &BusinessInput) -> Result<Business> {
    check(input)?;
    let before = business(conn)?;
    let tx = conn.unchecked_transaction()?;
    let starter = write(&tx, input)?;
    let changed: Vec<&str> = FEATURES.iter().copied()
        .filter(|f| before.features.get(*f) != Some(&input.features.get(*f).copied().unwrap_or(true)))
        .collect();
    ctx.audit(&tx, "business.update", &input.kind, json!({
        "from": before.kind, "to": input.kind, "features_changed": changed, "features": input.features,
        "defaults": input.defaults, "starter_catalogue": starter,
    }))?;
    tx.commit()?;
    business(conn)
}

// The preset of a type, as saved by the setup screen.
pub fn preset(kind: &str) -> BusinessInput {
    BusinessInput {
        kind: kind.into(),
        features: FEATURES.iter().map(|f| f.to_string()).zip(preset_features(kind)).collect(),
        defaults: preset_defaults(kind),
    }
}

fn profile_of(kind: &str) -> crate::demo::Profile {
    use crate::demo::Profile;
    match kind {
        "sacs" => Profile::Sacs,
        "cosmetiques" => Profile::Cosmetiques,
        "phone" => Profile::Phone,
        "superette" => Profile::Superette,
        "parfumerie" => Profile::Parfumerie,
        "vetements" => Profile::Vetements,
        "boucherie" => Profile::Boucherie,
        _ => Profile::Essalam,
    }
}

// Months of example data filled at first launch: enough to show every screen, short enough to wait for.
pub const DEMO_MONTHS: u32 = 1;

// First launch, right after `setup`: the type chosen on the setup screen, and the example data of that trade.
// The example data keeps the company, store and software name typed on the setup screen.
pub fn first_run(conn: &Connection, ctx: &Ctx, kind: &str, demo: bool, token: &str) -> Result<Value> {
    let sold: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM sale) OR EXISTS (SELECT 1 FROM product_template)", [], |r| r.get(0))?;
    if sold {
        return user_err("setup_done");
    }
    let input = preset(kind);
    check(&input)?;
    let mut out = json!({});
    if demo {
        let company: String = conn.query_row("SELECT name FROM company WHERE id = 1", [], |r| r.get(0))?;
        let store_id = ctx.store_id.unwrap_or(1);
        let store: String = conn.query_row("SELECT name FROM store WHERE id = ?1", [store_id], |r| r.get(0))?;
        let shop_name = setting(conn, "shop_name")?;
        let filled = crate::demo::fill_profile_after_setup(conn, token, profile_of(kind), DEMO_MONTHS, 1);
        conn.execute("UPDATE company SET name = ?1 WHERE id = 1", [&company])?;
        conn.execute("UPDATE store SET name = ?1 WHERE id = ?2", params![store, store_id])?;
        match shop_name {
            Some(n) => put(conn, "shop_name", &n)?,
            None => {
                conn.execute("DELETE FROM setting WHERE key = 'shop_name'", [])?;
            }
        }
        if let Err(e) = filled {
            out["demo_error"] = json!(e.to_string());
        }
    }
    out["business"] = json!(save(conn, ctx, &input)?);
    Ok(out)
}

pub fn dispatch(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Option<Result<Value>> {
    run(conn, ctx, cmd, args).transpose()
}

fn run(conn: &Connection, ctx: &Ctx, cmd: &str, args: &Value) -> Result<Option<Value>> {
    Ok(Some(match cmd {
        // Every screen reads it (menus, article form, till), so any signed-in user may.
        "business_settings" => json!(business(conn)?),
        "business_presets" => {
            require_any(ctx, &["admin.settings"])?;
            json!({ "presets": presets(), "in_use": in_use(conn)? })
        }
        "save_business" => {
            require(conn, ctx, "admin.settings", args)?;
            json!(save(conn, ctx, &arg::<BusinessInput>(args, "business")?)?)
        }
        "business_first_run" => {
            require(conn, ctx, "admin.settings", args)?;
            let token: String = arg(args, "token")?;
            if crate::auth::session(conn, &token)?.user_id != ctx.user_id {
                return user_err("forbidden");
            }
            first_run(conn, ctx, &arg::<String>(args, "kind")?, arg::<Option<bool>>(args, "demo")?.unwrap_or(false), &token)?
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{login_pin, save_user, session, setup, SetupInput, UserInput};
    use crate::db::Error;

    fn fresh() -> (Connection, Ctx, String) {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        crate::auth::ensure_roles(&conn).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Boutique Test".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        let token = out["token"].as_str().unwrap().to_string();
        let admin = session(&conn, &token).unwrap();
        (conn, admin, token)
    }

    fn code<T: std::fmt::Debug>(r: Result<T>) -> String {
        match r {
            Err(Error::User(c)) => c,
            other => panic!("expected an error, got {other:?}"),
        }
    }

    fn names(conn: &Connection, sql: &str) -> Vec<String> {
        conn.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
    }

    #[test]
    fn a_database_without_a_type_keeps_every_feature() {
        let (conn, _, _) = fresh();
        let b = business(&conn).unwrap();
        assert_eq!(b.kind, "general");
        assert!(b.features.values().all(|on| *on));
        assert_eq!(b.features.len(), FEATURES.len());
    }

    #[test]
    fn the_migration_reads_the_type_of_an_existing_database() {
        // A database made before the type existed: its company is there, no type yet; the migration runs on it.
        let before = |name: &str| {
            let conn = Connection::open_in_memory().unwrap();
            crate::db::migrate(&conn).unwrap();
            conn.execute("INSERT INTO company (id, name) VALUES (1, ?1)", [name]).unwrap();
            conn.execute("DELETE FROM setting WHERE key = 'business_type'", []).unwrap();
            conn.execute_batch(MIGRATION).unwrap();
            business(&conn).unwrap()
        };
        let b = before("Phone Store");
        assert_eq!(b.kind, "phone");
        // Only the type: the switches stay on, nothing changes on screen for this shop.
        assert!(b.features.values().all(|on| *on));
        assert_eq!(before("Sacs & Accessoires Dalia").kind, "sacs");
        let b = before("Chez Karim");
        assert_eq!(b.kind, "general");
        assert!(b.features.values().all(|on| *on));
        // A brand-new database has no company: the setup screen chooses the type.
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        assert!(setting(&conn, "business_type").unwrap().is_none());
    }

    #[test]
    fn each_type_applies_its_preset_and_starter_catalogue() {
        for kind in TYPES {
            let (conn, admin, token) = fresh();
            let out = first_run(&conn, &admin, kind, false, &token).unwrap();
            let b = business(&conn).unwrap();
            assert_eq!(out["business"]["kind"], kind);
            assert_eq!(b.kind, kind);
            let expected: Vec<bool> = preset_features(kind).to_vec();
            assert_eq!(b.features.values().copied().collect::<Vec<_>>().len(), expected.len());
            for (f, on) in FEATURES.iter().zip(expected) {
                assert_eq!(b.features[*f], on, "{kind} {f}");
            }
            let cats = names(&conn, "SELECT name FROM category ORDER BY id");
            assert_eq!(cats, starter(kind).categories.iter().map(|c| c.0).collect::<Vec<_>>(), "{kind}");
            assert_eq!(b.defaults.label_format, preset_defaults(kind).label_format);
        }
    }

    #[test]
    fn presets_of_the_first_clients() {
        let (conn, admin, token) = fresh();
        first_run(&conn, &admin, "sacs", false, &token).unwrap();
        let b = business(&conn).unwrap();
        assert!(b.features["variants"] && b.features["reservations"] && b.features["seasons"]);
        assert!(!b.features["serials"] && !b.features["weighed"] && !b.features["cutting"] && !b.features["sav"]);
        assert!(!b.features["unit_price"], "no net content on a bag");
        assert_eq!(names(&conn, "SELECT name FROM category ORDER BY id")[..3], ["Sacs à main", "Pochettes", "Sacs à dos"]);
        assert_eq!(names(&conn, "SELECT name FROM attribute"), ["Couleur"]);

        let (conn, admin, token) = fresh();
        first_run(&conn, &admin, "cosmetiques", false, &token).unwrap();
        let b = business(&conn).unwrap();
        assert!(b.features["expiry"] && b.defaults.track_lots && !b.features["serials"] && !b.features["weighed"]);
        assert!(b.features["unit_price"]);
        let days: String = conn.query_row("SELECT value FROM setting WHERE key = 'markdown_days'", [], |r| r.get(0)).unwrap();
        assert_eq!(days, "30");
        assert_eq!(names(&conn, "SELECT name_ar FROM category WHERE name = 'Maquillage'"), ["مكياج"]);

        let (conn, admin, token) = fresh();
        first_run(&conn, &admin, "phone", false, &token).unwrap();
        let b = business(&conn).unwrap();
        assert!(b.features["serials"] && b.features["sav"] && b.features["services"]);
        assert_eq!(b.defaults.warranty_months, 12);
        let serial_cats: Vec<String> = b.defaults.serial_category_ids.iter()
            .map(|id| conn.query_row("SELECT name FROM category WHERE id = ?1", [id], |r| r.get(0)).unwrap())
            .collect();
        assert_eq!(serial_cats, ["Smartphones", "Téléphones basiques", "Tablettes"]);
        assert!(names(&conn, "SELECT name FROM brand").contains(&"Condor".to_string()));
    }

    #[test]
    fn changing_the_type_hides_but_never_deletes() {
        let (conn, admin, token) = fresh();
        first_run(&conn, &admin, "phone", false, &token).unwrap();
        conn.execute_batch(
            "INSERT INTO product_template (name, track_serials, warranty_months) VALUES ('Galaxy A15', 1, 12);
             INSERT INTO season (name) VALUES ('Été 2026');",
        ).unwrap();
        let cats_before = names(&conn, "SELECT name FROM category ORDER BY id");
        save(&conn, &admin, &preset("superette")).unwrap();
        let b = business(&conn).unwrap();
        assert_eq!(b.kind, "superette");
        assert!(!b.features["serials"] && !b.features["sav"]);
        // The articles, categories and seasons are still there; the catalogue had categories, no starter is added.
        assert_eq!(names(&conn, "SELECT name FROM product_template"), ["Galaxy A15"]);
        assert_eq!(names(&conn, "SELECT name FROM category ORDER BY id"), cats_before);
        assert_eq!(names(&conn, "SELECT name FROM season"), ["Été 2026"]);
        assert!(in_use(&conn).unwrap()["serials"], "the screen warns that serials are in use");
        // Back on: the same data shows again.
        let mut back = preset("superette");
        back.features.insert("serials".into(), true);
        assert!(save(&conn, &admin, &back).unwrap().features["serials"]);
        let logged: i64 = conn.query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'business.update'", [], |r| r.get(0)).unwrap();
        assert_eq!(logged, 3);
    }

    #[test]
    fn loyalty_switch_stops_and_restarts_the_points() {
        let (conn, admin, _) = fresh();
        let mut b = preset("general");
        b.features.insert("loyalty".into(), false);
        save(&conn, &admin, &b).unwrap();
        assert!(!crate::customer::loyalty_settings(&conn).unwrap().enabled);
        b.features.insert("loyalty".into(), true);
        save(&conn, &admin, &b).unwrap();
        assert!(crate::customer::loyalty_settings(&conn).unwrap().enabled);
    }

    #[test]
    fn bad_input_and_rights() {
        let (conn, admin, token) = fresh();
        let mut b = preset("sacs");
        b.kind = "bijouterie".into();
        assert_eq!(code(save(&conn, &admin, &b)), "bad_business_type");
        let mut b = preset("sacs");
        b.features.insert("teleportation".into(), true);
        assert_eq!(code(save(&conn, &admin, &b)), "bad_feature");
        let mut b = preset("sacs");
        b.defaults.tva = 7;
        assert_eq!(code(save(&conn, &admin, &b)), "bad_settings");

        let role_id: i64 = conn.query_row("SELECT id FROM role WHERE code = 'cashier'", [], |r| r.get(0)).unwrap();
        let id = save_user(&conn, &admin, &UserInput {
            id: None, name: "Karim".into(), login: None, password: None, pin: Some("1111".into()), badge: None,
            role_id, active: true, store_ids: vec![1],
        })
        .unwrap();
        let karim = session(&conn, login_pin(&conn, id, "1111").unwrap()["token"].as_str().unwrap()).unwrap();
        let args = json!({ "business": { "kind": "sacs", "features": {}, "defaults": preset_defaults("sacs") } });
        assert_eq!(code(dispatch(&conn, &karim, "save_business", &args).unwrap()), "forbidden");
        assert_eq!(code(dispatch(&conn, &karim, "business_presets", &json!({})).unwrap()), "forbidden");
        // The cashier reads the switches: the till needs them.
        assert!(dispatch(&conn, &karim, "business_settings", &json!({})).unwrap().is_ok());
        let first = json!({ "kind": "sacs", "token": token });
        assert_eq!(code(dispatch(&conn, &karim, "business_first_run", &first).unwrap()), "forbidden");

        // The first-run command works once, before any article or sale.
        dispatch(&conn, &admin, "business_first_run", &first).unwrap().unwrap();
        conn.execute("INSERT INTO product_template (name) VALUES ('Sac')", []).unwrap();
        assert_eq!(code(dispatch(&conn, &admin, "business_first_run", &first).unwrap()), "setup_done");
    }

    #[test]
    fn hidden_features_keep_existing_data_working() {
        // A shop full of data (the phone demo: serials, SAV, services) switched to a type without them.
        let (conn, admin, token) = fresh();
        crate::demo::fill_profile_after_setup(&conn, &token, crate::demo::Profile::Phone, 1, 3).unwrap();
        let used = in_use(&conn).unwrap();
        assert!(used["serials"] && used["sav"]);
        let sales: i64 = conn.query_row("SELECT COUNT(*) FROM sale", [], |r| r.get(0)).unwrap();
        let serials: i64 = conn.query_row("SELECT COUNT(*) FROM serial", [], |r| r.get(0)).unwrap();
        save(&conn, &admin, &preset("superette")).unwrap();
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM sale", [], |r| r.get(0)).unwrap(), sales);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM serial", [], |r| r.get(0)).unwrap(), serials);
        assert!(in_use(&conn).unwrap()["serials"]);
    }
}

#[cfg(test)]
mod demo_tests {
    use super::*;

    // The example data of each trade only uses features its preset shows: nothing filled at first launch is hidden.
    #[test]
    fn each_preset_shows_what_its_example_shop_uses() {
        let mut wrong = vec![];
        // "general" shows everything.
        for kind in TYPES.into_iter().filter(|k| *k != "general") {
            let conn = Connection::open_in_memory().unwrap();
            conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
            crate::db::migrate(&conn).unwrap();
            crate::auth::ensure_roles(&conn).unwrap();
            let out = crate::auth::setup(&conn, &crate::auth::SetupInput {
                company_name: "Ma boutique".into(), store_name: "Centre".into(), admin_name: "Admin".into(),
                login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
            })
            .unwrap();
            let token = out["token"].as_str().unwrap().to_string();
            let admin = crate::auth::session(&conn, &token).unwrap();
            let out = first_run(&conn, &admin, kind, true, &token).unwrap();
            assert!(out.get("demo_error").is_none(), "{kind}: {out}");
            let used = in_use(&conn).unwrap();
            let b = business(&conn).unwrap();
            let hidden: Vec<&String> = used.iter().filter(|(f, u)| **u && !b.features[*f]).map(|(f, _)| f).collect();
            if !hidden.is_empty() {
                wrong.push(format!("{kind} hides {hidden:?}"));
            }
            // The names typed on the setup screen stay.
            let company: String = conn.query_row("SELECT name FROM company", [], |r| r.get(0)).unwrap();
            let store: String = conn.query_row("SELECT name FROM store WHERE id = 1", [], |r| r.get(0)).unwrap();
            assert_eq!((company.as_str(), store.as_str()), ("Ma boutique", "Centre"), "{kind}");
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    // A bag shop made before the switch: net content hidden, unless one of its articles already has one.
    #[test]
    fn older_shops_get_the_net_content_switch() {
        let run = |kind: &str, with_net: bool| {
            let conn = Connection::open_in_memory().unwrap();
            crate::db::migrate(&conn).unwrap();
            conn.execute("DELETE FROM setting WHERE key = 'feature_unit_price'", []).unwrap();
            conn.execute("INSERT OR REPLACE INTO setting (key, value) VALUES ('business_type', ?1)", [kind]).unwrap();
            if with_net {
                conn.execute_batch("INSERT INTO product_template (name) VALUES ('Sac');
                                    INSERT INTO product (template_id, name, sale_price, net_qty, net_uom) VALUES (1, 'Sac', 100, 1, 'kg');").unwrap();
            }
            conn.execute_batch(MIGRATION_2).unwrap();
            business(&conn).unwrap().features["unit_price"]
        };
        assert!(!run("sacs", false));
        assert!(run("sacs", true));
        assert!(run("superette", false));
        assert!(run("general", false));
    }
}
