// Demo data, profile "phone": Phone Store, a smartphone and accessories shop in Alger Centre (one store, two tills),
// from its first day with the software up to now. Same rules as demo.rs: everything goes through the commands with
// each user's rights, the business clock moves day by day, the same seed gives the same data.
// Phones, tablets, watches and earbuds are followed one by one (IMEI or serial number): received with their codes,
// sold by code, given back under warranty, sent back to the supplier, scanned at the inventory.
use crate::auth::{self, Ctx, UserInput};
use crate::catalog::{self, AttributeInput, CategoryInput, ValueInput};
use crate::db::{self, Error, Result};
use crate::demo::{approval, at, count, counts_for, ctx_of, hm, ids, qty_in_store, round_to, summary, tender, Rng, Summary};
use crate::till::{self, LineIn};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Weekday};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const MANAGER_PIN: &str = "2222";
const FLOAT: i64 = 2_000_000;
// One loyalty point per 1 000 DA, worth 10 DA.
const POINT_VALUE: i64 = 1_000;

// The same commands as the screens; the serial commands are not in demo.rs's list.
fn call(conn: &Connection, ctx: &Ctx, cmd: &str, args: Value) -> Result<Value> {
    if let Some(r) = crate::serial::dispatch(conn, ctx, cmd, &args) {
        return r.map_err(|e| Error::User(format!("{cmd}: {e}")));
    }
    crate::demo::call(conn, ctx, cmd, args)
}

// ---------- catalogue ----------

// A model followed by serial: one variant per storage and colour.
struct M {
    brand: &'static str,
    cat: &'static str,
    fr: &'static str,
    ar: &'static str,
    // (storage, price in DA); an empty storage: no storage attribute.
    storages: &'static [(&'static str, i64)],
    colours: &'static [&'static str],
    pop: f64,
    sup: usize,
    // 8 digits: the TAC of the IMEIs; letters: the prefix of a serial number.
    tac: &'static str,
    warranty: i64,
    margin: i64,
    // First day on sale (a new model of the year), else on sale from the start.
    from: Option<(u32, u32)>,
}

#[allow(clippy::too_many_arguments)]
const fn m(brand: &'static str, cat: &'static str, fr: &'static str, ar: &'static str, storages: &'static [(&'static str, i64)],
           colours: &'static [&'static str], pop: f64, sup: usize, tac: &'static str, warranty: i64, margin: i64) -> M {
    M { brand, cat, fr, ar, storages, colours, pop, sup, tac, warranty, margin, from: None }
}

const A57: usize = 5;
const A56: usize = 3;
const IP15: usize = 11;
const IP16: usize = 12;
const IP17: usize = 13;
const A16: usize = 1;
const R14C: usize = 6;
const NOTE14: usize = 7;

fn models() -> Vec<M> {
    vec![
        m("Samsung", "smartphones", "Samsung Galaxy A06", "سامسونغ غالاكسي A06", &[("64 Go", 22_900), ("128 Go", 25_900)], &["Noir", "Bleu"], 6.0, 0, "35412906", 12, 9),
        m("Samsung", "smartphones", "Samsung Galaxy A16", "سامسونغ غالاكسي A16", &[("128 Go", 34_900), ("256 Go", 41_900)], &["Noir", "Gris", "Vert"], 9.0, 0, "35413016", 12, 9),
        m("Samsung", "smartphones", "Samsung Galaxy A26", "سامسونغ غالاكسي A26", &[("128 Go", 46_900), ("256 Go", 54_900)], &["Noir", "Blanc", "Rose"], 6.0, 0, "35413126", 12, 9),
        m("Samsung", "smartphones", "Samsung Galaxy A56", "سامسونغ غالاكسي A56", &[("128 Go", 74_900), ("256 Go", 84_900)], &["Graphite", "Gris", "Rose"], 3.5, 0, "35413256", 12, 8),
        m("Samsung", "smartphones", "Samsung Galaxy S25", "سامسونغ غالاكسي S25", &[("128 Go", 159_000), ("256 Go", 175_000)], &["Noir", "Bleu", "Argent"], 1.2, 0, "35501725", 12, 7),
        M { from: Some((4, 6)), ..m("Samsung", "smartphones", "Samsung Galaxy A57", "سامسونغ غالاكسي A57", &[("128 Go", 79_900), ("256 Go", 89_900)], &["Graphite", "Gris", "Violet"], 3.5, 0, "35413357", 12, 8) },
        m("Xiaomi", "smartphones", "Xiaomi Redmi 14C", "شاومي ريدمي 14C", &[("128 Go", 23_900), ("256 Go", 27_900)], &["Noir", "Bleu", "Vert"], 10.0, 1, "86071414", 12, 10),
        m("Xiaomi", "smartphones", "Xiaomi Redmi Note 14", "شاومي ريدمي نوت 14", &[("128 Go", 38_900), ("256 Go", 44_900)], &["Noir", "Bleu", "Violet"], 9.0, 1, "86071514", 12, 10),
        m("Xiaomi", "smartphones", "Xiaomi Redmi Note 14 Pro", "شاومي ريدمي نوت 14 برو", &[("256 Go", 62_900)], &["Noir", "Violet", "Bleu"], 4.0, 1, "86071614", 12, 9),
        m("Poco", "smartphones", "Poco X7", "بوكو X7", &[("256 Go", 64_900)], &["Noir", "Vert", "Argent"], 3.0, 1, "86071707", 12, 9),
        m("Apple", "smartphones", "Apple iPhone 13", "آيفون 13", &[("128 Go", 105_000), ("256 Go", 122_000)], &["Minuit", "Blanc", "Bleu"], 2.0, 2, "35303113", 12, 7),
        m("Apple", "smartphones", "Apple iPhone 15", "آيفون 15", &[("128 Go", 145_000), ("256 Go", 165_000)], &["Noir", "Bleu", "Rose"], 2.0, 2, "35303215", 12, 7),
        m("Apple", "smartphones", "Apple iPhone 16", "آيفون 16", &[("128 Go", 182_000), ("256 Go", 205_000)], &["Noir", "Blanc", "Sarcelle"], 1.6, 2, "35303316", 12, 7),
        M { from: Some((10, 5)), ..m("Apple", "smartphones", "Apple iPhone 17", "آيفون 17", &[("256 Go", 232_000)], &["Noir", "Blanc", "Lavande"], 1.4, 2, "35303417", 12, 7) },
        m("Oppo", "smartphones", "Oppo A3x", "أوبو A3x", &[("64 Go", 21_900), ("128 Go", 24_900)], &["Noir", "Rouge"], 3.0, 5, "86450303", 12, 10),
        m("Oppo", "smartphones", "Oppo Reno 13 F", "أوبو رينو 13 F", &[("256 Go", 69_900)], &["Noir", "Violet"], 1.5, 5, "86450413", 12, 9),
        m("Realme", "smartphones", "Realme C75", "ريلمي C75", &[("128 Go", 31_900), ("256 Go", 36_900)], &["Noir", "Or"], 3.0, 5, "86520775", 12, 10),
        m("Infinix", "smartphones", "Infinix Hot 50", "إنفينيكس هوت 50", &[("128 Go", 26_900), ("256 Go", 30_900)], &["Noir", "Vert", "Gris"], 4.0, 5, "35345050", 12, 11),
        m("Tecno", "smartphones", "Tecno Spark 30", "تكنو سبارك 30", &[("128 Go", 24_900), ("256 Go", 28_900)], &["Noir", "Blanc"], 3.5, 5, "35386030", 12, 11),
        m("Condor", "smartphones", "Condor Allure A9 Plus", "كوندور ألور A9 بلس", &[("64 Go", 17_900), ("128 Go", 20_900)], &["Noir", "Bleu"], 3.0, 4, "35912009", 12, 12),
        m("Nokia", "simples", "Nokia 105 (2023)", "نوكيا 105", &[("", 3_900)], &["Noir", "Bleu"], 4.0, 5, "35700105", 6, 20),
        m("Nokia", "simples", "Nokia 110 4G", "نوكيا 110 4G", &[("", 6_500)], &["Noir", "Bleu"], 2.5, 5, "35700110", 6, 18),
        m("Samsung", "tablettes", "Samsung Galaxy Tab A9", "سامسونغ غالاكسي تاب A9", &[("64 Go", 32_900), ("128 Go", 38_900)], &["Gris", "Argent"], 1.2, 0, "35881909", 12, 9),
        m("Xiaomi", "tablettes", "Xiaomi Redmi Pad SE", "شاومي ريدمي باد SE", &[("128 Go", 34_900)], &["Gris"], 1.0, 1, "86881105", 12, 10),
        m("Xiaomi", "objets", "Xiaomi Redmi Watch 5 Active", "ساعة شاومي ريدمي 5 أكتيف", &[("", 8_900)], &["Noir", "Argent"], 1.5, 1, "RW5A", 6, 25),
        m("Samsung", "objets", "Samsung Galaxy Buds FE", "سماعات سامسونغ غالاكسي بادز FE", &[("", 15_900)], &["Graphite", "Blanc"], 1.2, 0, "R3CF", 6, 20),
    ]
}

// Accessories, without serial: key, category, brand, name, Arabic name, price DA, margin %, weight, supplier, pack.
type Acc = (&'static str, &'static str, &'static str, &'static str, &'static str, i64, i64, f64, usize, f64);

const ACCESSORIES: [Acc; 19] = [
    ("ch_apple20", "chargeurs", "Apple", "Chargeur Apple USB-C 20 W", "شاحن آبل USB-C 20 واط", 4_900, 35, 1.0, 2, 1.0),
    ("ch_sam25", "chargeurs", "Samsung", "Chargeur Samsung 25 W USB-C", "شاحن سامسونغ 25 واط", 3_500, 40, 1.4, 0, 1.0),
    ("ch_sam45", "chargeurs", "Samsung", "Chargeur Samsung 45 W USB-C", "شاحن سامسونغ 45 واط", 5_900, 40, 0.4, 0, 1.0),
    ("ch_hoco20", "chargeurs", "Hoco", "Chargeur rapide Hoco 20 W USB-C", "شاحن سريع هوكو 20 واط", 1_500, 90, 2.5, 3, 5.0),
    ("cb_cc", "cables", "Hoco", "Câble USB-C vers USB-C 1 m", "كابل USB-C إلى USB-C 1 م", 600, 110, 4.0, 3, 10.0),
    ("cb_light", "cables", "Hoco", "Câble USB-A vers Lightning 1 m", "كابل USB إلى لايتنينغ 1 م", 700, 110, 2.0, 3, 10.0),
    ("cb_apple", "cables", "Apple", "Câble Apple USB-C vers Lightning 1 m", "كابل آبل USB-C إلى لايتنينغ", 2_900, 40, 0.6, 2, 1.0),
    ("au_jack", "audio", "Hoco", "Écouteurs filaires jack 3,5 mm", "سماعات سلكية 3.5 مم", 500, 120, 2.5, 3, 10.0),
    ("au_usbc", "audio", "Hoco", "Écouteurs filaires USB-C", "سماعات سلكية USB-C", 900, 100, 1.3, 3, 10.0),
    ("au_bt", "audio", "Hoco", "Écouteurs Bluetooth Hoco EW04", "سماعات بلوتوث هوكو EW04", 2_500, 70, 1.5, 3, 5.0),
    ("au_buds6", "audio", "Xiaomi", "Xiaomi Redmi Buds 6 Active", "سماعات شاومي ريدمي بادز 6 أكتيف", 3_500, 35, 1.0, 1, 1.0),
    ("pb_10", "batteries", "Baseus", "Batterie externe Baseus 10 000 mAh", "بطارية خارجية باسيوس 10000 مللي أمبير", 2_900, 60, 1.2, 3, 5.0),
    ("pb_20", "batteries", "Baseus", "Batterie externe Baseus 20 000 mAh", "بطارية خارجية باسيوس 20000 مللي أمبير", 4_500, 55, 0.7, 3, 5.0),
    ("sd_64", "stockage", "SanDisk", "Carte microSD SanDisk 64 Go", "بطاقة ذاكرة سانديسك 64 جيغا", 1_400, 50, 1.2, 3, 5.0),
    ("sd_128", "stockage", "SanDisk", "Carte microSD SanDisk 128 Go", "بطاقة ذاكرة سانديسك 128 جيغا", 2_300, 50, 0.8, 3, 5.0),
    ("usb_32", "stockage", "Kingston", "Clé USB Kingston 32 Go", "فلاشة كينغستون 32 جيغا", 900, 60, 0.8, 3, 10.0),
    ("usb_64", "stockage", "Kingston", "Clé USB Kingston 64 Go", "فلاشة كينغستون 64 جيغا", 1_300, 60, 0.5, 3, 10.0),
    ("car", "divers", "Hoco", "Support voiture magnétique", "حامل هاتف مغناطيسي للسيارة", 1_200, 100, 0.9, 3, 5.0),
    ("selfie", "divers", "", "Perche à selfie Bluetooth", "عصا سيلفي بلوتوث", 1_000, 100, 0.6, 3, 5.0),
];

const CATEGORIES: [(&str, &str, &str, &str); 15] = [
    ("smartphones", "", "Smartphones", "هواتف ذكية"),
    ("simples", "", "Téléphones classiques", "هواتف بسيطة"),
    ("tablettes", "", "Tablettes", "لوحات إلكترونية"),
    ("objets", "", "Montres et écouteurs connectés", "ساعات وسماعات ذكية"),
    ("accessoires", "", "Accessoires", "إكسسوارات"),
    ("coques", "accessoires", "Coques et étuis", "أغلفة"),
    ("verres", "accessoires", "Protections d'écran", "واقيات الشاشة"),
    ("chargeurs", "accessoires", "Chargeurs", "شواحن"),
    ("cables", "accessoires", "Câbles", "كوابل"),
    ("audio", "accessoires", "Écouteurs", "سماعات"),
    ("batteries", "accessoires", "Batteries externes", "بطاريات خارجية"),
    ("stockage", "accessoires", "Cartes mémoire et clés USB", "بطاقات ذاكرة وفلاشات"),
    ("divers", "accessoires", "Supports et divers", "حوامل ومتفرقات"),
    ("services", "", "Services atelier", "خدمات الورشة"),
    ("pieces", "", "Pièces détachées (atelier)", "قطع الغيار (الورشة)"),
];

// Services of the workshop (no stock): name, Arabic name, price DA.
const SERVICES: [(&str, &str, i64); 3] = [
    ("Pose verre trempé", "تركيب زجاج الحماية", 300),
    ("Transfert de données", "نقل البيانات", 1_000),
    ("Configuration du téléphone", "إعداد الهاتف", 500),
];

// Spare parts used by the repairs: name, Arabic name, price DA, margin %.
const PARTS: [(&str, &str, i64, i64); 4] = [
    ("Écran compatible Samsung Galaxy A (pièce)", "شاشة متوافقة سامسونغ غالاكسي A (قطعة)", 6_500, 60),
    ("Écran compatible Xiaomi Redmi (pièce)", "شاشة متوافقة شاومي ريدمي (قطعة)", 5_500, 60),
    ("Batterie de remplacement (pièce)", "بطارية بديلة (قطعة)", 2_500, 70),
    ("Connecteur de charge USB-C (pièce)", "موصل الشحن USB-C (قطعة)", 900, 120),
];

// Brand, GS1 prefix and maker code of the demo barcodes (prefix + maker + item).
const BRANDS: [(&str, &str, u32); 14] = [
    ("Samsung", "880", 6021), ("Xiaomi", "694", 1307), ("Poco", "694", 1308), ("Apple", "019", 4253), ("Oppo", "694", 4410),
    ("Realme", "694", 4772), ("Infinix", "694", 7139), ("Tecno", "694", 7140), ("Condor", "613", 6200), ("Nokia", "640", 2706),
    ("Hoco", "694", 9030), ("Baseus", "694", 9531), ("SanDisk", "619", 6590), ("Kingston", "740", 6170),
];

const COLOURS: [(&str, &str); 15] = [
    ("Noir", "أسود"), ("Bleu", "أزرق"), ("Vert", "أخضر"), ("Blanc", "أبيض"), ("Gris", "رمادي"), ("Rose", "وردي"),
    ("Violet", "بنفسجي"), ("Argent", "فضي"), ("Or", "ذهبي"), ("Minuit", "كحلي"), ("Sarcelle", "أزرق مخضر"),
    ("Graphite", "غرافيت"), ("Rouge", "أحمر"), ("Lavande", "خزامى"), ("Gris clair", "رمادي فاتح"),
];

const STORAGES: [(&str, &str); 3] = [("64 Go", "64 جيغا"), ("128 Go", "128 جيغا"), ("256 Go", "256 جيغا")];

// Suppliers: name, contact, payment days, opening balance (DA).
const SUPPLIERS: [(&str, &str, i64, i64); 6] = [
    ("Smart Mobile Distribution (Samsung), Oued Smar", "M. Kaddour", 30, 0),
    ("Xiaomi Algérie Distribution, Bab Ezzouar", "Mme Hamidi", 15, 0),
    ("iTech Hydra, revendeur Apple", "M. Rahmani", 0, 0),
    ("Ets Grossiste Accessoires GSM, El Hamiz", "Hadj Mokrani", 15, 85_000),
    ("Condor Electronics, dépôt d'Alger", "M. Belaïdi", 30, 0),
    ("Multi-Marques Mobile, Belcourt", "M. Zerrouki", 15, 0),
];

// Algeria: the week-end is Friday and Saturday; each supplier comes on its own day.
fn delivers(sup: usize, d: NaiveDate) -> bool {
    let w = d.weekday();
    !closed(d)
        && match sup {
            0 => w == Weekday::Sun,
            1 => w == Weekday::Mon,
            2 | 5 => w == Weekday::Tue,
            3 => matches!(w, Weekday::Sun | Weekday::Wed),
            _ => w == Weekday::Thu,
        }
}

fn days_to_next_delivery(sup: usize, d: NaiveDate) -> i64 {
    (1..=14).find(|n| delivers(sup, d + Duration::days(*n))).unwrap_or(7)
}

const PEOPLE: [&str; 30] = [
    "Yacine Hadjadj", "Amina Boukhalfa", "Sofiane Rezig", "Lamia Belaïd", "Karim Bensaïd", "Nesrine Touati", "Mehdi Aouadi",
    "Ryma Ghezali", "Anis Benamara", "Chahinez Lounis", "Islam Boudraa", "Feriel Mansouri", "Abderrahmane Kherbouche",
    "Selma Benhamou", "Oussama Djellouli", "Kenza Aït Saïd", "Hamza Benkhelifa", "Dounia Messaoudi", "Riad Zerguine",
    "Hana Laribi", "Fares Bouchakour", "Meriem Hachemi", "Adel Mebarki", "Sabrina Tlemçani", "Nabil Ouchène", "Imane Derradji",
    "Zakaria Benyoucef", "Ines Boumaza", "Salim Kaddour", "Yasmine Rahal",
];

// 15 digits: the TAC, a 6-digit serial, the Luhn check digit.
pub fn imei(tac: &str, n: u32) -> String {
    let body = format!("{tac}{:06}", n % 1_000_000);
    let sum: u32 = body
        .bytes()
        .enumerate()
        .map(|(i, b)| {
            let d = (b - b'0') as u32;
            if i % 2 == 1 { (d * 2) / 10 + (d * 2) % 10 } else { d }
        })
        .sum();
    format!("{body}{}", (10 - sum % 10) % 10)
}

pub fn imei_valid(code: &str) -> bool {
    code.len() == 15 && code.bytes().all(|b| b.is_ascii_digit()) && imei(&code[..8], code[8..14].parse().unwrap_or(0)) == code
}

fn d26(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, d).unwrap_or_default()
}

// Eid al-Fitr (20 March 2026) and Eid al-Adha (27 May 2026): the shop is closed on the first day.
fn closed(day: NaiveDate) -> bool {
    day == d26(3, 20) || day == d26(5, 27)
}

// The days before each Eid, back to school, Black Friday and the end of the year sell the most phones.
fn season(day: NaiveDate) -> f64 {
    if day.year() != 2026 {
        return 1.0;
    }
    let within = |a: NaiveDate, b: NaiveDate| (a..=b).contains(&day);
    if within(d26(3, 13), d26(3, 19)) {
        1.8
    } else if within(d26(5, 20), d26(5, 26)) {
        1.5
    } else if within(d26(11, 26), d26(11, 30)) {
        1.7
    } else if within(d26(9, 1), d26(9, 20)) {
        1.35
    } else if within(d26(12, 15), d26(12, 31)) {
        1.3
    } else if within(d26(2, 18), d26(3, 12)) || matches!(day.month(), 7 | 8) {
        1.1
    } else if day == d26(3, 21) || day == d26(5, 28) {
        0.5
    } else {
        1.0
    }
}

fn weekday_factor(day: NaiveDate) -> f64 {
    match day.weekday() {
        Weekday::Fri => 0.55,
        Weekday::Sat => 1.2,
        Weekday::Thu => 1.15,
        _ => 1.0,
    }
}

// ---------- the builder ----------

struct Item {
    pid: i64,
    price: i64,
    cost: i64,
    sup: usize,
    cat: &'static str,
    // A serial article: its model.
    model: Option<usize>,
    pop: f64,
    pack: f64,
    demand: f64,
}

struct Model {
    tid: i64,
    on_sale: bool,
    // Variants by storage then colour.
    items: Vec<Vec<usize>>,
    case: Option<usize>,
    glass: Option<usize>,
    next: u32,
}

struct Cust {
    id: i64,
    kind: &'static str,
    credit: bool,
    freq: f64,
    pay_every: i64,
}

struct Reg {
    id: i64,
    op: usize,
    session: Option<i64>,
}

#[derive(Clone, Copy, PartialEq)]
enum Pay {
    Counter,
    Facility,
    Account,
    Cash,
}

// A phone given back: (day, sale, sale line, serial, customer, defective).
type Back = (NaiveDate, i64, i64, String, Option<usize>, bool);

struct Shop<'a> {
    conn: &'a Connection,
    rng: Rng,
    today: NaiveDate,
    start: NaiveDate,
    store: i64,
    // 0 admin, 1 manager, 2 and 3 sellers (Caisse 1, Caisse 2), 4 storekeeper.
    users: Vec<Ctx>,
    regs: Vec<Reg>,
    specs: Vec<M>,
    models: Vec<Model>,
    items: Vec<Item>,
    acc: BTreeMap<&'static str, usize>,
    acc_cum: Vec<(usize, f64)>,
    cats: BTreeMap<&'static str, i64>,
    brands: BTreeMap<&'static str, (i64, &'static str, u32)>,
    values: BTreeMap<String, i64>,
    suppliers: Vec<i64>,
    customers: Vec<Cust>,
    uid: u64,
    bl: u32,
    barcode: u32,
    accounts: Vec<String>,
    back: Vec<Back>,
    recent_acc: Vec<i64>,
    b2b_due: Vec<(NaiveDate, usize)>,
    b2b_today: Vec<i64>,
    big_gap_day: NaiveDate,
    doa_done: bool,
    credit_note_done: bool,
    // Workshop services and spare parts (items).
    services: Vec<usize>,
    parts: Vec<usize>,
    // Repairs in progress, phones ordered for customers, units held for them.
    jobs: Vec<Job>,
    resas: Vec<PResa>,
    held: BTreeMap<i64, f64>,
    sav_count: u32,
    resa_count: u32,
    // The template being created is a service.
    service: bool,
}

// A repair followed by the demo: the day of its next step and what that step is.
struct Job {
    id: i64,
    next: NaiveDate,
    step: u8,
    part: Option<usize>,
    warranty: bool,
    refuse: bool,
}

// A phone ordered for a customer: the item (None: a model not in the catalogue yet, linked when it arrives).
struct PResa {
    id: i64,
    item: Option<usize>,
    model: usize,
    when: NaiveDate,
    hold: NaiveDate,
    cancel: bool,
    ready: bool,
}

pub(crate) fn fill_days(conn: &Connection, admin: Ctx, now: NaiveDateTime, start: NaiveDate, seed: u64) -> Result<Summary> {
    let today = now.date();
    let mut p = Shop::setup(conn, admin, today, start, seed)?;
    let opening = start - Duration::days(1);
    p.deliveries(opening, true)?;
    p.print_labels(opening, hm(18, 0))?;
    let mut day = start;
    while day < today {
        p.run_day(day, None)?;
        day += Duration::days(1);
    }
    p.run_day(today, Some(now))?;
    db::set_clock(None);
    let mut s = summary(conn, start, today, p.accounts.clone(), vec![])?;
    s.notes = p.notes()?;
    Ok(s)
}

impl<'a> Shop<'a> {
    fn setup(conn: &'a Connection, admin: Ctx, today: NaiveDate, start: NaiveDate, seed: u64) -> Result<Shop<'a>> {
        let days = (today - start).num_days().max(1);
        let store = admin.store_id.unwrap_or(1);
        let mut p = Shop {
            conn,
            rng: Rng(seed ^ 0x9407_0000),
            today,
            start,
            store,
            users: vec![],
            regs: vec![],
            specs: models(),
            models: vec![],
            items: vec![],
            acc: BTreeMap::new(),
            acc_cum: vec![],
            cats: BTreeMap::new(),
            brands: BTreeMap::new(),
            values: BTreeMap::new(),
            suppliers: vec![],
            customers: vec![],
            uid: 0,
            bl: 0,
            barcode: 0,
            accounts: vec![],
            back: vec![],
            recent_acc: vec![],
            b2b_due: vec![],
            b2b_today: vec![],
            big_gap_day: start + Duration::days(days * 3 / 5),
            doa_done: false,
            credit_note_done: false,
            services: vec![],
            parts: vec![],
            jobs: vec![],
            resas: vec![],
            held: BTreeMap::new(),
            sav_count: 0,
            resa_count: 0,
            service: false,
        };
        p.company(admin)?;
        p.catalogue()?;
        p.suppliers()?;
        p.customers()?;
        p.demand();
        for i in p.parts.clone() {
            p.items[i].demand = 0.12;
        }
        p.rules()?;
        Ok(p)
    }

    fn company(&mut self, admin: Ctx) -> Result<()> {
        let conn = self.conn;
        crate::admin::save_company(conn, &admin, &crate::admin::Company {
            name: "Phone Store".into(),
            legal_form: Some("SARL".into()),
            capital: Some("5 000 000 DA".into()),
            address: Some("Rue Didouche Mourad, Alger Centre, Alger".into()),
            phone: Some("023 50 60 70".into()),
            email: Some("contact@phone-store.example".into()),
            rc: Some("16/00-0045678 B 24".into()),
            nif: Some("002416004567812".into()),
            nis: Some("002416019988776".into()),
            ai: Some("16050234567".into()),
        })?;
        crate::admin::save_store(conn, &admin, &crate::admin::Store {
            id: Some(self.store), name: "Phone Store Alger Centre".into(), address: Some("Rue Didouche Mourad, Alger Centre, Alger".into()),
            phone: Some("023 50 60 70".into()), active: true,
        })?;
        crate::admin::save_register(conn, &admin, &crate::admin::Register { id: None, store_id: self.store, name: "Caisse 2".into(), active: true })?;
        crate::shop::save_branding(conn, &admin, &crate::shop::Branding {
            name: "Phone Store".into(), language: "fr".into(), color: "#1565c0".into(), logo: None,
        })?;
        call(conn, &admin, "save_loyalty_settings", json!({ "settings": {
            "enabled": true, "cents_per_point": 100_000, "points_value": POINT_VALUE, "min_redeem": 100, "reminder_days": 60 } }))?;
        let role = |code: &str| -> Result<i64> { Ok(conn.query_row("SELECT id FROM role WHERE code = ?1", [code], |r| r.get(0))?) };
        let admin_name: String = conn.query_row("SELECT name FROM app_user WHERE id = ?1", [admin.user_id], |r| r.get(0))?;
        self.accounts.push(format!("{admin_name} — Admin — identifiant admin / mot de passe demo1234 — PIN 1234"));
        let mut users = vec![admin];
        for (name, code, pin) in [("Samir Bouzidi", "manager", MANAGER_PIN), ("Riad Mekki", "cashier", "1111"), ("Lina Saadi", "cashier", "4444"),
                                  ("Hakim Ferhat", "stock", "3333")] {
            let id = auth::save_user(conn, &users[0], &UserInput {
                id: None, name: name.into(), login: None, password: None, pin: Some(pin.into()), badge: None,
                role_id: role(code)?, active: true, store_ids: vec![self.store],
            })?;
            users.push(ctx_of(conn, id, pin, self.store)?);
            let label = match code { "manager" => "Gérant", "cashier" => "Vendeur (caissier)", _ => "Magasinier" };
            self.accounts.push(format!("{name} — {label} — PIN {pin}"));
        }
        self.users = users;
        let regs = ids(conn, "SELECT id FROM register WHERE store_id = ?1 ORDER BY id", [self.store])?;
        self.regs = vec![Reg { id: regs[0], op: 2, session: None }, Reg { id: regs[1], op: 3, session: None }];
        Ok(())
    }

    fn catalogue(&mut self) -> Result<()> {
        let conn = self.conn;
        for (key, parent, name, ar) in CATEGORIES {
            let parent_id = if parent.is_empty() { None } else { self.cats.get(parent).copied() };
            let id = catalog::save_category(conn, &CategoryInput { id: None, name: name.into(), name_ar: Some(ar.into()), parent_id, active: true })?;
            self.cats.insert(key, id);
        }
        for (name, gs1, maker) in BRANDS {
            self.brands.insert(name, (catalog::save_brand(conn, None, name)?, gs1, maker));
        }
        for (attr, ar, list) in [("Stockage", "سعة التخزين", &STORAGES[..]), ("Couleur", "اللون", &COLOURS[..])] {
            catalog::save_attribute(conn, &AttributeInput {
                id: None, name: attr.into(), name_ar: Some(ar.into()),
                values: list.iter().map(|(n, a)| ValueInput { id: None, name: n.to_string(), name_ar: Some(a.to_string()) }).collect(),
            })?;
            for (v, _) in list {
                let id: i64 = conn.query_row(
                    "SELECT v.id FROM attribute_value v JOIN attribute a ON a.id = v.attribute_id WHERE a.name = ?1 AND v.name = ?2",
                    params![attr, v], |r| r.get(0))?;
                self.values.insert(format!("{attr}:{v}"), id);
            }
        }
        for k in 0..self.specs.len() {
            self.models.push(Model { tid: 0, on_sale: false, items: vec![], case: None, glass: None, next: 100_000 + (k as u32 * 37_219) % 500_000 });
        }
        for k in 0..self.specs.len() {
            if self.arrival(k) <= self.start {
                self.add_model(k)?;
            }
        }
        for (key, cat, brand, fr, ar, price, margin, pop, sup, pack) in ACCESSORIES {
            let i = self.template(cat, brand, fr, ar, price, margin, sup, pack, pop, None)?[0];
            self.acc.insert(key, i);
        }
        for (fr, ar, price) in SERVICES {
            self.service = true;
            let i = self.template("services", "", fr, ar, price, 300, 3, 1.0, 0.0, None)?[0];
            self.service = false;
            self.services.push(i);
        }
        for (fr, ar, price, margin) in PARTS {
            let i = self.template("pieces", "", fr, ar, price, margin, 3, 2.0, 0.0, None)?[0];
            self.parts.push(i);
        }
        self.acc_weights();
        Ok(())
    }

    fn arrival(&self, k: usize) -> NaiveDate {
        self.specs[k].from.map_or(self.start - Duration::days(1), |(mo, d)| d26(mo, d))
    }

    fn next_barcode(&mut self, brand: &str) -> String {
        self.barcode += 1;
        match self.brands.get(brand) {
            Some((_, gs1, maker)) => catalog::ean13(&format!("{gs1}{maker:04}{:05}", self.barcode)),
            None => catalog::ean13(&format!("2009000{:05}", self.barcode)),
        }
    }

    // One template through the catalogue screen; returns the items of its variants.
    #[allow(clippy::too_many_arguments)]
    fn template(&mut self, cat: &'static str, brand: &'static str, fr: &str, ar: &str, price: i64, margin: i64, sup: usize, pack: f64,
                pop: f64, model: Option<usize>) -> Result<Vec<usize>> {
        let conn = self.conn;
        // (value ids, price, weight)
        let mut rows: Vec<(Vec<i64>, i64, f64)> = vec![];
        let (track, warranty) = match model {
            Some(k) => {
                let s = &self.specs[k];
                let n = s.storages.len();
                for (si, (st, p)) in s.storages.iter().enumerate() {
                    let sw = if n == 1 { 1.0 } else if si == 0 { 0.62 } else { 0.38 };
                    for (ci, c) in s.colours.iter().enumerate() {
                        let cw = if s.colours.len() == 1 { 1.0 } else if ci == 0 { 0.45 } else { 0.55 / (s.colours.len() - 1) as f64 };
                        let mut vals = vec![];
                        if !st.is_empty() {
                            vals.push(self.values[&format!("Stockage:{st}")]);
                        }
                        vals.push(self.values[&format!("Couleur:{c}")]);
                        rows.push((vals, *p, s.pop * sw * cw));
                    }
                }
                (true, s.warranty)
            }
            None => {
                rows.push((vec![], price, pop));
                (false, 0)
            }
        };
        let mut variants = vec![];
        let mut costs = vec![];
        for (vals, p, _) in &rows {
            let code = self.next_barcode(brand);
            // Prices include VAT; the margin is taken on the price without VAT.
            let cost = p * 100 * 100 / 119 * 100 / (100 + margin);
            costs.push(cost);
            variants.push(json!({ "id": null, "value_ids": vals, "sale_price": p * 100, "cost_price": cost, "active": true,
                                  "barcodes": [{ "code": code, "qty": 1.0, "label": null }], "initial_qty": 0.0 }));
        }
        let out = call(conn, &self.users[0], "save_template", json!({
            "template": { "id": null, "name": fr, "name_ar": ar, "category_id": self.cats.get(cat), "brand_id": self.brands.get(brand).map(|b| b.0),
                          "tva_rate": 19, "uom": "unit", "by_weight": false, "track_lots": false, "max_price": null, "image": null,
                          "active": true, "track_serials": track, "warranty_months": warranty, "service": self.service },
            "variants": variants }))?;
        let tid = out["id"].as_i64().unwrap_or(0);
        let pids = ids(conn, "SELECT id FROM product WHERE template_id = ?1 ORDER BY id", [tid])?;
        let mut out = vec![];
        for (pid, ((_, p, w), cost)) in pids.into_iter().zip(rows.iter().zip(costs)) {
            self.items.push(Item { pid, price: p * 100, cost, sup, cat, model, pop: *w, pack, demand: 0.0 });
            out.push(self.items.len() - 1);
        }
        if let Some(k) = model {
            self.models[k].tid = tid;
        }
        Ok(out)
    }

    // A model, with its case and its screen protector for the smartphones.
    fn add_model(&mut self, k: usize) -> Result<()> {
        let (brand, cat, fr, ar, sup, margin, pop) = {
            let s = &self.specs[k];
            (s.brand, s.cat, s.fr, s.ar, s.sup, s.margin, s.pop)
        };
        let all = self.template(cat, brand, fr, ar, 0, margin, sup, 1.0, pop, Some(k))?;
        let per = self.specs[k].colours.len();
        self.models[k].items = all.chunks(per).map(|c| c.to_vec()).collect();
        self.models[k].on_sale = true;
        if cat == "smartphones" {
            let short = ["Samsung ", "Xiaomi ", "Apple "].iter().fold(fr.to_string(), |s, b| s.trim_start_matches(b).to_string());
            let short_ar = ar.to_string();
            let base = self.specs[k].storages[0].1;
            let (case, glass) = if base < 30_000 { (800, 500) } else if base < 90_000 { (1_200, 700) } else { (2_000, 1_200) };
            let w = pop * 0.25;
            let c = self.template("coques", "", &format!("Coque silicone {short}"), &format!("غلاف سيليكون {short_ar}"), case, 120, 3, 5.0, w, None)?[0];
            let g = self.template("verres", "", &format!("Verre trempé {short}"), &format!("زجاج حماية {short_ar}"), glass, 150, 3, 10.0, w * 1.2, None)?[0];
            self.models[k].case = Some(c);
            self.models[k].glass = Some(g);
        }
        self.acc_weights();
        Ok(())
    }

    fn acc_weights(&mut self) {
        let mut acc = 0.0;
        self.acc_cum = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| it.model.is_none() && !matches!(it.cat, "services" | "pieces"))
            .map(|(i, it)| {
                acc += it.pop;
                (i, acc)
            })
            .collect();
    }

    fn suppliers(&mut self) -> Result<()> {
        let conn = self.conn;
        for (i, (name, contact, days, opening)) in SUPPLIERS.iter().enumerate() {
            let id = call(conn, &self.users[0], "supplier_save", json!({ "supplier": {
                "name": name, "contact": contact, "wilaya": "Alger", "payment_days": days, "opening_balance": opening * 100,
                "phone": format!("0661 40 {:02} {:02}", i + 1, 17 * (i + 3) % 100), "address": name.split(", ").last().unwrap_or("Alger"),
                "nif": format!("0002160{:08}", 21_000_000 + i * 104_729), "rc": format!("16/00-01{:05} B 2{}", 30_000 + i * 977, i % 10),
                "notes": if *days == 0 { "Payé comptant à la livraison" } else { "" } } }))?;
            self.suppliers.push(id.as_i64().unwrap_or(0));
        }
        for it in self.items.iter().filter(|it| it.cat != "services") {
            call(conn, &self.users[0], "supplier_product_save", json!({ "item": {
                "supplier_id": self.suppliers[it.sup], "product_id": it.pid, "ref": format!("REF-{:05}", it.pid),
                "last_price": it.cost, "pack_qty": it.pack, "preferred": true } }))?;
        }
        Ok(())
    }

    fn customers(&mut self) -> Result<()> {
        let conn = self.conn;
        let streets = ["Rue Larbi Ben M'hidi, Alger Centre", "Boulevard Mohamed V, Alger Centre", "Rue Hassiba Ben Bouali, Sidi M'hamed",
                       "Télemly, Alger Centre", "Rue Didouche Mourad, Alger Centre", "Bab El Oued"];
        let limits = [30_000, 50_000, 80_000, 40_000, 60_000, 100_000, 30_000, 50_000];
        for (i, name) in PEOPLE.iter().enumerate() {
            let credit = i % 4 == 0;
            let limit = if credit { limits[i / 4] * 100 } else { 0 };
            let id = call(conn, &self.users[0], "save_customer", json!({ "customer": {
                "name": name, "phone": format!("0770 {:02} {:02} {:02}", (i * 7 + 11) % 100, (i * 13 + 5) % 100, (i * 29 + 3) % 100),
                "address": streets[i % streets.len()], "kind": "person", "loyalty_card": catalog::ean13(&format!("29950000{:04}", i + 1)),
                "credit_allowed": credit, "credit_limit": limit,
                "notes": if credit { "Facilité de paiement : versements mensuels" } else { "" } } }))?;
            self.customers.push(Cust { id: id.as_i64().unwrap_or(0), kind: "person", credit, freq: 1.0 + (i % 4) as f64, pay_every: 12 + (i % 3) as i64 * 4 });
        }
        let companies = [
            ("SARL TransLog Algérie", "Zone industrielle, Oued Smar, Alger", "000216009876541"),
            ("EURL BatiPro Construction", "Cité Les Vergers, Bir Mourad Raïs, Alger", "000216005554443"),
        ];
        for (i, (name, address, nif)) in companies.iter().enumerate() {
            let id = call(conn, &self.users[0], "save_customer", json!({ "customer": {
                "name": name, "phone": format!("023 45 10 {:02}", i + 1), "address": address, "kind": "company", "nif": nif,
                "rc": format!("16/00-03{:05} B 1{}", 4_000 + i * 23, i), "nis": format!("0002160{:08}", 66_000_000 + i * 4_321),
                "ai": format!("1605{:07}", 3_000_000 + i * 777), "credit_allowed": true, "credit_limit": 3_000_000 * 100,
                "notes": "Téléphones du personnel, facture et virement à 30 jours" } }))?;
            self.customers.push(Cust { id: id.as_i64().unwrap_or(0), kind: "company", credit: true, freq: 0.0, pay_every: 30 });
        }
        Ok(())
    }

    // Expected daily units of each item: a sample of baskets without stock, scaled to an ordinary day.
    fn demand(&mut self) {
        let saved = std::mem::replace(&mut self.rng, Rng(7));
        let n = 4_000.0;
        let mut phone = vec![0.0; self.items.len()];
        let mut acc = vec![0.0; self.items.len()];
        let all: Vec<usize> = (0..self.specs.len()).filter(|k| self.models[*k].on_sale).collect();
        for _ in 0..4_000 {
            let k = self.pick_model(&all);
            let v = self.pick_variant(k);
            phone[v] += 1.0;
            for (i, q) in self.attachments(k) {
                phone[i] += q;
            }
            for (i, q) in self.acc_basket() {
                acc[i] += q;
            }
        }
        for (i, it) in self.items.iter_mut().enumerate() {
            it.demand = phone[i] / n * 8.0 + acc[i] / n * 32.0;
        }
        self.rng = saved;
    }

    fn rules(&mut self) -> Result<()> {
        let conn = self.conn;
        let shelf = |cat: &str| match cat {
            "smartphones" => "VIT-1",
            "simples" => "VIT-2",
            "tablettes" | "objets" => "VIT-3",
            "coques" => "MUR-1",
            "verres" => "MUR-2",
            "chargeurs" | "cables" => "MUR-3",
            "audio" => "MUR-4",
            "pieces" => "ATELIER",
            _ => "MUR-5",
        };
        let mut groups: BTreeMap<&str, Vec<i64>> = BTreeMap::new();
        for it in self.items.iter().filter(|it| it.cat != "services") {
            groups.entry(shelf(it.cat)).or_default().push(it.pid);
            let (min, max) = if it.model.is_some() { (1.0, (it.demand * 14.0).ceil().max(2.0)) } else {
                let min = (it.demand * 4.0).ceil().max(1.0);
                (min, (it.demand * 14.0).ceil().max(min + it.pack))
            };
            call(conn, &self.users[4], "reorder_save", json!({ "product_id": it.pid, "min_qty": min, "max_qty": max }))?;
        }
        for (s, pids) in groups {
            call(conn, &self.users[4], "shelf_save", json!({ "product_ids": pids, "shelf": s }))?;
        }
        Ok(())
    }

    // ---------- baskets (no database: also used for the demand) ----------

    fn pick_model(&mut self, among: &[usize]) -> usize {
        let mut acc = 0.0;
        let cum: Vec<f64> = among.iter().map(|k| {
            acc += self.specs[*k].pop;
            acc
        }).collect();
        among[self.rng.weighted(&cum)]
    }

    // Before the model is on sale (demand sampling), its variants do not exist yet: the first item stands for them.
    fn pick_variant(&mut self, k: usize) -> usize {
        let s = &self.specs[k];
        let ns = s.storages.len();
        let nc = s.colours.len();
        let si = if ns > 1 && self.rng.chance(0.38) { 1 } else { 0 };
        let ci = if nc > 1 && !self.rng.chance(0.45) { 1 + self.rng.below(nc - 1) } else { 0 };
        match self.models[k].items.get(si).and_then(|v| v.get(ci)) {
            Some(i) => *i,
            None => self.models[k].items.first().and_then(|v| v.first()).copied().unwrap_or(0),
        }
    }

    // What goes with a phone: a case and a screen protector most of the time, sometimes a charger or a card.
    fn attachments(&mut self, k: usize) -> Vec<(usize, f64)> {
        let mut out = vec![];
        let apple = self.specs[k].brand == "Apple";
        if let Some(c) = self.models[k].case.filter(|_| self.rng.chance(0.55)) {
            out.push((c, 1.0));
        }
        if let Some(g) = self.models[k].glass.filter(|_| self.rng.chance(0.65)) {
            out.push((g, 1.0));
        }
        let charger = if apple { "ch_apple20" } else if self.specs[k].brand == "Samsung" { "ch_sam25" } else { "ch_hoco20" };
        if self.rng.chance(if apple { 0.35 } else { 0.1 }) {
            out.push((self.acc[charger], 1.0));
        }
        if !apple && self.specs[k].cat == "smartphones" && self.rng.chance(0.08) {
            out.push((self.acc[if self.rng.chance(0.6) { "sd_64" } else { "sd_128" }], 1.0));
        }
        if self.rng.chance(0.05) {
            out.push((self.acc[if apple { "cb_apple" } else { "au_bt" }], 1.0));
        }
        if self.rng.chance(0.03) {
            out.push((self.acc["pb_10"], 1.0));
        }
        out
    }

    fn acc_basket(&mut self) -> Vec<(usize, f64)> {
        let x = self.rng.f();
        let n = if x < 0.65 { 1 } else if x < 0.92 { 2 } else { 3 };
        let cum: Vec<f64> = self.acc_cum.iter().map(|c| c.1).collect();
        let mut out: Vec<(usize, f64)> = vec![];
        for _ in 0..n * 3 {
            if out.len() >= n {
                break;
            }
            let i = self.acc_cum[self.rng.weighted(&cum)].0;
            if out.iter().any(|o| o.0 == i) {
                continue;
            }
            let many = matches!(self.items[i].cat, "cables" | "verres") && self.rng.chance(0.2);
            out.push((i, if many { 2.0 } else { 1.0 }));
        }
        out
    }

    // ---------- purchasing ----------

    fn deliveries(&mut self, day: NaiveDate, opening: bool) -> Result<()> {
        for sup in 0..SUPPLIERS.len() {
            if !opening && !delivers(sup, day) {
                continue;
            }
            self.restock(sup, day, opening, None)?;
        }
        Ok(())
    }

    // The supplier brings every article back to what sells until its next visit (more before a busy period).
    fn restock(&mut self, sup: usize, day: NaiveDate, opening: bool, only: Option<usize>) -> Result<()> {
        let conn = self.conn;
        let gap = days_to_next_delivery(sup, day);
        let peak = (0..=gap + 3).map(|n| season(day + Duration::days(n))).fold(0.0, f64::max);
        let mut lines = vec![];
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.sup != sup || it.cat == "services" || only.is_some_and(|k| it.model != Some(k)) {
                continue;
            }
            // Phones ordered for customers come on top.
            let have = qty_in_store(conn, it.pid, self.store)? - self.held.get(&it.pid).copied().unwrap_or(0.0);
            let dem = it.demand * peak;
            let target = if opening || only.is_some() { dem * 16.0 } else { dem * (gap as f64 + 3.0) * 1.2 };
            let need = if it.model.is_some() { target.max(1.0) - have } else { target - have };
            let qty = if it.model.is_some() {
                if need < 0.4 { continue }
                need.ceil()
            } else {
                if need < it.pack * 0.5 || need <= 0.0 { continue }
                (need / it.pack).ceil() * it.pack
            };
            lines.push((i, qty, it.cost));
        }
        db::set_clock(Some(at(day, if opening { hm(15, 0) + sup as i64 * 600 } else { hm(8, 40) + sup as i64 * 240 })));
        // Defective phones given back by customers go back with the driver.
        if !opening && only.is_none() {
            self.return_defective(sup, day)?;
        }
        if lines.is_empty() {
            return Ok(());
        }
        let rid = self.receipt(sup, day, &lines, None)?;
        // One phone dead at unpacking: sent back to the distributor with the same driver.
        if !self.doa_done && sup == 0 && (day - self.start).num_days() >= 40 {
            self.doa(rid)?;
        }
        Ok(())
    }

    // A delivery with its invoice: discounts and free units as distributors give them; serials scanned one by one.
    fn receipt(&mut self, sup: usize, day: NaiveDate, lines: &[(usize, f64, i64)], po: Option<(i64, Vec<Value>)>) -> Result<i64> {
        let conn = self.conn;
        self.bl += 1;
        let bl = self.bl;
        let json_lines: Vec<Value> = match &po {
            Some((_, l)) => l.clone(),
            None => lines
                .iter()
                .map(|(i, qty, cost)| {
                    let serial = self.items[*i].model.is_some();
                    let discount = if sup == 5 && serial { 3.0 } else { 0.0 };
                    let free = if sup == 3 && bl % 3 == 0 && *qty >= 10.0 { (qty / 10.0).floor() } else { 0.0 };
                    json!({ "product_id": self.items[*i].pid, "qty": qty, "unit_cost": cost, "lot_code": null, "expiry": null,
                            "sale_price": null, "discount": discount, "free_qty": free })
                })
                .collect(),
        };
        let gross: f64 = json_lines.iter().map(|l| l["qty"].as_f64().unwrap_or(0.0) * l["unit_cost"].as_f64().unwrap_or(0.0)).sum();
        let stamp = if SUPPLIERS[sup].2 == 0 { ((gross * 1.0 / 100.0 / 100.0).round() as i64).clamp(5, 10_000) * 100 } else { 0 };
        let discount_pct = if sup == 0 && bl % 4 == 0 { 1.0 } else { 0.0 };
        let number = format!("BL-{}-{:04}", day.format("%y%m%d"), bl);
        let rid = call(conn, &self.users[4], "receipt_save", json!({ "receipt": {
            "id": po.as_ref().map(|p| p.0), "supplier_id": self.suppliers[sup], "supplier": null, "reference": number,
            "invoice_number": format!("FA-{}-{:04}", day.format("%y%m"), bl), "invoice_date": day.to_string(),
            "lines": json_lines, "stamp": stamp, "discount_pct": discount_pct, "costs": 0, "costs_label": null } }))?
        .as_i64()
        .unwrap_or(0);
        for (i, qty, _) in lines {
            if let Some(k) = self.items[*i].model {
                for _ in 0..(*qty as usize) {
                    let code = self.next_code(k);
                    call(conn, &self.users[4], "receipt_serial_add", json!({ "id": rid, "product_id": self.items[*i].pid, "code": code }))?;
                }
            }
        }
        let total = call(conn, &self.users[4], "receipt_validate", json!({ "id": rid }))?.as_i64().unwrap_or(0);
        // The Apple reseller is paid cash when he delivers.
        if SUPPLIERS[sup].2 == 0 && total > 0 {
            self.pay_supplier(sup, Some(rid), total, "cash", None, day)?;
        }
        Ok(rid)
    }

    fn next_code(&mut self, k: usize) -> String {
        let step = 1 + self.rng.below(3) as u32;
        self.models[k].next += step;
        let tac = self.specs[k].tac;
        if tac.len() == 8 && tac.bytes().all(|b| b.is_ascii_digit()) {
            imei(tac, self.models[k].next)
        } else {
            format!("{tac}{:08}", self.models[k].next * 7 + 1_000_000)
        }
    }

    fn doa(&mut self, rid: i64) -> Result<()> {
        let conn = self.conn;
        let row: Option<(i64, String)> = conn
            .query_row("SELECT receipt_line_id, code FROM serial WHERE receipt_id = ?1 ORDER BY id LIMIT 1", [rid], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let Some((line, code)) = row else { return Ok(()) };
        call(conn, &self.users[4], "receipt_return", json!({ "id": rid, "lines": [{ "line_id": line, "qty": 1 }], "serials": [code] }))?;
        call(conn, &self.users[4], "serial_notes", json!({ "code": code, "notes": "Ne s'allume pas au déballage : rendu au livreur" }))?;
        self.doa_done = true;
        Ok(())
    }

    // A phone refunded as defective is out of stock (state defective) and serial::supplier_return only takes serials
    // in stock: the storekeeper brings it back with a correction, then returns it on its receipt.
    fn return_defective(&mut self, sup: usize, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let rows: Vec<(String, i64, i64, i64, Option<String>)> = conn
            .prepare(
                "SELECT s.code, s.product_id, s.receipt_id, s.receipt_line_id, s.notes FROM serial s JOIN receipt r ON r.id = s.receipt_id
                 WHERE s.state = 'defective' AND r.supplier_id = ?1 AND s.store_id = ?2 ORDER BY s.id",
            )?
            .query_map(params![self.suppliers[sup], self.store], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (code, pid, rid, line, notes) in rows {
            call(conn, &self.users[4], "stock_adjust", json!({ "product_id": pid, "qty": 1, "reason": "correction", "serials": [code] }))?;
            call(conn, &self.users[4], "receipt_return", json!({ "id": rid, "lines": [{ "line_id": line, "qty": 1 }], "serials": [code] }))?;
            call(conn, &self.users[4], "serial_notes", json!({ "code": code,
                "notes": format!("{} ; renvoyé au fournisseur le {}", notes.unwrap_or_default(), day.format("%d/%m/%Y")) }))?;
        }
        Ok(())
    }

    fn pay_supplier(&mut self, sup: usize, receipt: Option<i64>, amount: i64, method: &str, reference: Option<String>, day: NaiveDate) -> Result<()> {
        call(self.conn, &self.users[0], "supplier_payment_add", json!({ "payment": {
            "supplier_id": self.suppliers[sup], "receipt_id": receipt, "amount": amount, "method": method,
            "reference": reference, "date": day.to_string(), "note": null } }))?;
        Ok(())
    }

    // Thursday: what is due is paid by cheque or transfer; Condor waits in the last weeks (an overdue debt to show).
    fn supplier_payments(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(15, 30))));
        for sup in 0..SUPPLIERS.len() {
            let days = SUPPLIERS[sup].2;
            if days == 0 || (sup == 4 && (self.today - day).num_days() < 45) {
                continue;
            }
            let sid = self.suppliers[sup];
            let balance = crate::purchase::supplier_balance(conn, sid)?;
            let not_due: i64 = conn.query_row(
                "SELECT COALESCE(SUM(total), 0) FROM receipt WHERE supplier_id = ?1 AND state = 'done' AND on_account = 1
                   AND validated >= date(?2, '-' || ?3 || ' days')",
                params![sid, day.to_string(), days],
                |r| r.get(0),
            )?;
            let amount = ((balance - not_due) / 100_000) * 100_000;
            if amount <= 0 {
                continue;
            }
            let (method, reference) = if sup == 3 && self.rng.chance(0.4) {
                ("cash", None)
            } else if self.rng.chance(0.5) {
                ("cheque", Some(format!("CHQ {:07}", 5_100_000 + self.rng.range(0, 99_999))))
            } else {
                ("transfer", Some(format!("VIR-{}-{}", day.format("%Y%m%d"), sup + 1)))
            };
            self.pay_supplier(sup, None, amount, method, reference, day)?;
        }
        Ok(())
    }

    // Company orders go through a purchase order, received two days later with the serials.
    fn b2b_order(&mut self, c: usize, day: NaiveDate) -> Result<()> {
        let (k, qty) = self.b2b_wish(c);
        let i = self.models[k].items[0][0];
        let it = &self.items[i];
        db::set_clock(Some(at(day, hm(10, 30))));
        let name = if c == self.customers.len() - 2 { "SARL TransLog Algérie" } else { "EURL BatiPro Construction" };
        let id = call(self.conn, &self.users[0], "po_save", json!({ "order": { "id": null, "supplier_id": self.suppliers[it.sup],
            "expected_date": (day + Duration::days(2)).to_string(), "note": format!("Commande entreprise : {name}"),
            "lines": [{ "product_id": it.pid, "qty": qty, "unit_price": it.cost }] } }))?;
        call(self.conn, &self.users[0], "po_send", json!({ "id": id }))?;
        Ok(())
    }

    // Company c buys every 6 or 8 weeks, on a working day (the next day when that one is a Friday or an Eid).
    fn b2b_on(&self, c: usize, day: NaiveDate) -> bool {
        let (every, at_day) = if c == self.customers.len() - 2 { (42, 9) } else { (56, 23) };
        let open = |d: NaiveDate| d.weekday() != Weekday::Fri && !closed(d);
        let k = (day - self.start).num_days().rem_euclid(every);
        open(day) && (k == at_day || (k == at_day + 1 && !open(day - Duration::days(1))))
    }

    fn b2b_wish(&self, c: usize) -> (usize, f64) {
        if c == self.customers.len() - 2 { (A16, 5.0) } else { (NOTE14, 4.0) }
    }

    fn b2b_receive(&mut self, c: usize, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let (k, _) = self.b2b_wish(c);
        let i = self.models[k].items[0][0];
        let sup = self.items[i].sup;
        let po: Option<i64> = conn
            .query_row("SELECT id FROM purchase_order WHERE state = 'sent' AND supplier_id = ?1 ORDER BY id LIMIT 1", [self.suppliers[sup]], |r| r.get(0))
            .optional()?;
        let Some(po) = po else { return Ok(()) };
        db::set_clock(Some(at(day, hm(9, 5))));
        let rid = call(conn, &self.users[4], "po_receive", json!({ "id": po }))?.as_i64().unwrap_or(0);
        let receipt = crate::stock::get_receipt(conn, self.store, rid)?;
        let mut lines = vec![];
        let mut json_lines = vec![];
        for l in receipt["lines"].as_array().cloned().unwrap_or_default() {
            let pid = l["product_id"].as_i64().unwrap_or(0);
            let qty = l["qty"].as_f64().unwrap_or(0.0);
            if let Some(i) = self.items.iter().position(|it| it.pid == pid) {
                lines.push((i, qty, l["price"].as_i64().unwrap_or(0)));
            }
            json_lines.push(json!({ "product_id": pid, "qty": qty, "unit_cost": l["price"], "tva_rate": l["tva_rate"],
                                    "order_line_id": l["order_line_id"], "lot_code": null, "expiry": null }));
        }
        self.receipt(sup, day, &lines, Some((rid, json_lines)))?;
        Ok(())
    }

    // ---------- the till ----------

    fn next_uid(&mut self) -> String {
        self.uid += 1;
        format!("phone-{:07}", self.uid)
    }

    fn open(&mut self, r: usize, t: NaiveDateTime) -> Result<()> {
        db::set_clock(Some(t));
        let id = call(self.conn, &self.users[self.regs[r].op], "session_open", json!({ "register_id": self.regs[r].id, "counts": counts_for(FLOAT) }))?;
        self.regs[r].session = id.as_i64();
        Ok(())
    }

    fn expected_cash(&self, session: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT cs.opening_float
               + COALESCE((SELECT SUM(p.amount) FROM sale_payment p JOIN sale s ON s.id = p.sale_id
                           WHERE s.session_id = cs.id AND p.method = 'cash'), 0)
               + COALESCE((SELECT SUM(amount) FROM cash_movement WHERE session_id = cs.id AND kind = 'in'), 0)
               - COALESCE((SELECT SUM(amount) FROM cash_movement WHERE session_id = cs.id AND kind = 'out'), 0)
               + COALESCE((SELECT SUM(amount) FROM cash_customer_payment WHERE session_id = cs.id), 0)
             FROM cash_session cs WHERE cs.id = ?1",
            [session],
            |r| r.get(0),
        )?)
    }

    // Blind count at closing: right most days, a few dinars off sometimes, once 2 500 DA missing (approved by the manager).
    fn close(&mut self, r: usize, t: NaiveDateTime) -> Result<()> {
        let Some(session) = self.regs[r].session else { return Ok(()) };
        db::set_clock(Some(t));
        let expected = self.expected_cash(session)?;
        let gap = if r == 1 && t.date() == self.big_gap_day {
            -250_000
        } else if self.rng.chance(0.15) {
            self.rng.range(-15, 10) * 1_000
        } else {
            0
        };
        let counted = round_to(expected + gap, 500);
        let op = self.regs[r].op;
        let mut args = json!({ "counts": counts_for(counted) });
        if (counted - expected).abs() > 20_000 && !self.users[op].can("cash.close_with_gap") {
            args["approval"] = approval(self.conn, &self.users[op], "cash.close_with_gap", MANAGER_PIN)?;
        }
        call(self.conn, &self.users[op], "session_close", args)?;
        self.regs[r].session = None;
        Ok(())
    }

    // A phone refunded in cash early in the day: the manager brings what the drawer lacks from the safe.
    fn cash_from_safe(&mut self, r: usize, amount: i64) -> Result<()> {
        let Some(session) = self.regs[r].session else { return Ok(()) };
        let lack = amount - self.expected_cash(session)?;
        if lack <= 0 {
            return Ok(());
        }
        let mut args = json!({ "kind": "in", "amount": (lack + 999_999) / 1_000_000 * 1_000_000, "reason": "Appoint du coffre pour un remboursement" });
        if !self.users[self.regs[r].op].can("cash.movement") {
            args["approval"] = approval(self.conn, &self.users[self.regs[r].op], "cash.movement", MANAGER_PIN)?;
        }
        call(self.conn, &self.users[self.regs[r].op], "cash_movement", args)?;
        Ok(())
    }

    // Mid-afternoon the manager takes the notes of the first till to the bank.
    fn bank_deposit(&mut self, r: usize) -> Result<()> {
        let Some(session) = self.regs[r].session else { return Ok(()) };
        let cash = self.expected_cash(session)?;
        let amount = ((cash - 5_000_000) / 1_000_000) * 1_000_000;
        if amount < 10_000_000 {
            return Ok(());
        }
        let op = self.regs[r].op;
        let mut args = json!({ "kind": "out", "amount": amount, "reason": "Versement à la banque (BNA Didouche)" });
        if !self.users[op].can("cash.movement") {
            args["approval"] = approval(self.conn, &self.users[op], "cash.movement", MANAGER_PIN)?;
        }
        call(self.conn, &self.users[op], "cash_movement", args)?;
        Ok(())
    }

    fn serials_in_stock(&self, pid: i64, n: usize) -> Result<Vec<String>> {
        Ok(self
            .conn
            .prepare_cached("SELECT code FROM serial WHERE product_id = ?1 AND store_id = ?2 AND state = 'in_stock' ORDER BY id LIMIT ?3")?
            .query_map(params![pid, self.store, n as i64], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    // The variant asked for, or another colour, or the other storage: what the seller has on the shelf.
    fn phone_in_stock(&self, k: usize, want: usize) -> Result<Option<usize>> {
        let mut order = vec![want];
        let same: Vec<usize> = self.models[k].items.iter().find(|v| v.contains(&want)).cloned().unwrap_or_default();
        order.extend(same.iter().copied().filter(|i| *i != want));
        order.extend(self.models[k].items.iter().flatten().copied().filter(|i| !same.contains(i)));
        for i in order {
            if self.free(i)? >= 1.0 {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    fn in_stock(&self, i: usize, qty: f64) -> Result<bool> {
        Ok(qty_in_store(self.conn, self.items[i].pid, self.store)? >= qty)
    }

    // One ticket; lines: (item, qty, serials).
    fn sell(&mut self, r: usize, cust: Option<usize>, lines: Vec<(usize, f64, Vec<String>)>, mode: Pay) -> Result<Option<i64>> {
        if lines.is_empty() {
            return Ok(None);
        }
        let conn = self.conn;
        let op = self.regs[r].op;
        let customer = cust.map(|c| self.customers[c].id);
        let input: Vec<LineIn> = lines
            .iter()
            .map(|(i, q, _)| LineIn { product_id: self.items[*i].pid, qty: *q, label_total: None, label: None, price: None, discount: 0 })
            .collect();
        let goods = till::ticket(conn, self.store, customer, &input, 0)?.goods;
        let cash = |amount: i64| json!({ "method": "cash", "amount": 0, "tendered": tender(amount) });
        let mut payments = vec![];
        let phone = lines.iter().any(|l| !l.2.is_empty());
        match mode {
            Pay::Account => payments.push(json!({ "method": "credit", "amount": goods })),
            Pay::Cash => payments.push(cash(goods)),
            Pay::Facility => {
                let (balance, limit): (i64, i64) =
                    conn.query_row("SELECT balance, credit_limit FROM customer WHERE id = ?1", [customer], |x| Ok((x.get(0)?, x.get(1)?)))?;
                let room = (limit - balance).max(0) / 100_000 * 100_000;
                let share = [0.4, 0.5, 0.6, 0.7][self.rng.below(4)];
                let credit = ((goods as f64 * share) as i64 / 100_000 * 100_000).min(room);
                if credit > 0 {
                    payments.push(json!({ "method": "credit", "amount": credit }));
                }
                if goods > credit {
                    payments.push(cash(goods - credit));
                }
            }
            Pay::Counter => {
                let points: i64 = match customer {
                    Some(id) => conn.query_row("SELECT points FROM customer WHERE id = ?1", [id], |x| x.get(0))?,
                    None => 0,
                };
                let roll = self.rng.f();
                let cash_share = if phone { 0.6 } else { 0.85 };
                if points >= 300 && roll < 0.1 {
                    let used = (points.min(goods / POINT_VALUE) / 10 * 10) * POINT_VALUE;
                    if used > 0 {
                        payments.push(json!({ "method": "points", "amount": used }));
                    }
                    if goods > used {
                        payments.push(cash(goods - used));
                    }
                } else if roll < cash_share {
                    payments.push(cash(goods));
                } else {
                    let x = (roll - cash_share) / (1.0 - cash_share);
                    let method = if x < 0.4 { "card" } else if x < 0.75 { "edahabia" } else if x < 0.93 { "baridimob" } else { "mixed" };
                    if method == "mixed" {
                        let card = round_to(goods / 2, 100_000).clamp(0, goods);
                        if card > 0 {
                            payments.push(json!({ "method": "card", "amount": card }));
                        }
                        payments.push(cash(goods - card));
                    } else {
                        payments.push(json!({ "method": method, "amount": goods }));
                    }
                }
            }
        }
        let uid = self.next_uid();
        let json_lines: Vec<Value> = lines
            .iter()
            .map(|(i, q, codes)| {
                let mut l = json!({ "product_id": self.items[*i].pid, "qty": q, "discount": 0 });
                if !codes.is_empty() {
                    l["serials"] = json!(codes);
                }
                l
            })
            .collect();
        let out = call(conn, &self.users[op], "create_sale", json!({ "sale": {
            "uid": uid, "lines": json_lines, "customer_id": customer, "discount": 0, "payments": payments } }))?;
        Ok(out["id"].as_i64())
    }

    fn pick_customer(&mut self, facility: bool) -> Option<usize> {
        let cands: Vec<(usize, f64)> = self
            .customers
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == "person" && (!facility || c.credit))
            .map(|(i, c)| (i, c.freq))
            .collect();
        let mut acc = 0.0;
        let cum: Vec<f64> = cands.iter().map(|c| {
            acc += c.1;
            acc
        }).collect();
        cands.get(self.rng.weighted(&cum)).map(|c| c.0)
    }

    // A phone, with its case and screen protector most of the time.
    fn phone_ticket(&mut self, r: usize, day: NaiveDate) -> Result<()> {
        let on_sale: Vec<usize> = (0..self.specs.len()).filter(|k| self.models[*k].on_sale).collect();
        let k = self.pick_model(&on_sale);
        let want = self.pick_variant(k);
        let Some(i) = self.phone_in_stock(k, want)? else {
            // Not in stock: the customer leaves with an accessory, or nothing.
            if self.rng.chance(0.4) {
                return self.acc_ticket(r);
            }
            return Ok(());
        };
        let code = self.serials_in_stock(self.items[i].pid, 1)?;
        let mut lines = vec![(i, 1.0, code.clone())];
        for (a, q) in self.attachments(k) {
            if self.in_stock(a, q)? {
                lines.push((a, q, vec![]));
            }
        }
        // The workshop's services: the new phone set up, the data of the old one moved over, the protector put on.
        self.add_services(&mut lines, 0.35, 0.2);
        let price = self.items[i].price;
        let (cust, mode) = if price >= 1_500_000 && self.rng.chance(0.08) {
            (self.pick_customer(true), Pay::Facility)
        } else if self.rng.chance(0.35) {
            (self.pick_customer(false), Pay::Counter)
        } else {
            (None, Pay::Counter)
        };
        let mode = if cust.is_none() && mode == Pay::Facility { Pay::Counter } else { mode };
        let Some(sale) = self.sell(r, cust, lines, mode)? else { return Ok(()) };
        // Some phones come back: broken within days (warranty), or the customer changed his mind.
        let roll = self.rng.f();
        if roll < 0.016 {
            let defective = roll < 0.013;
            let line: i64 = self.conn.query_row("SELECT id FROM sale_line WHERE sale_id = ?1 AND product_id = ?2", params![sale, self.items[i].pid], |x| x.get(0))?;
            let when = day + Duration::days(if defective { self.rng.range(1, 10) } else { self.rng.range(1, 2) });
            self.back.push((when, sale, line, code[0].clone(), cust, defective));
        }
        Ok(())
    }

    fn acc_ticket(&mut self, r: usize) -> Result<()> {
        let mut lines = vec![];
        for (i, q) in self.acc_basket() {
            if self.in_stock(i, q)? {
                lines.push((i, q, vec![]));
            }
        }
        if !lines.is_empty() {
            self.add_services(&mut lines, 0.0, 0.03);
        }
        let cust = if self.rng.chance(0.15) { self.pick_customer(false) } else { None };
        if let Some(id) = self.sell(r, cust, lines, Pay::Counter)? {
            self.recent_acc.push(id);
            if self.recent_acc.len() > 300 {
                self.recent_acc.drain(..150);
            }
        }
        Ok(())
    }

    fn refund_args(&mut self, r: usize, origin: i64, lines: Value) -> Result<Value> {
        let conn = self.conn;
        let credit: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM sale_payment WHERE sale_id = ?1 AND method = 'credit')", [origin], |x| x.get(0))?;
        let uid = self.next_uid();
        let op = self.regs[r].op;
        let mut args = json!({ "refund": { "uid": uid, "origin_id": origin, "lines": lines }, "refund_to": if credit { "credit" } else { "cash" } });
        if !self.users[op].can("pos.refund") {
            args["approval"] = approval(conn, &self.users[op], "pos.refund", MANAGER_PIN)?;
        }
        Ok(args)
    }

    // A phone brought back: refunded (back in stock, or set aside as defective), and a broken one exchanged at once.
    fn phone_back(&mut self, r: usize, b: Back) -> Result<()> {
        let conn = self.conn;
        let (_, sale, line, code, cust, defective) = b;
        let still: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM serial WHERE code = ?1 AND state = 'sold' AND sale_line_id = ?2)
               AND NOT EXISTS (SELECT 1 FROM customer_invoice WHERE sale_id = ?3)",
            params![code, line, sale],
            |x| x.get(0),
        )?;
        if !still {
            return Ok(());
        }
        // Broken within days: exchanged at once for another unit of the same variant (the broken one set aside).
        if defective {
            let pid: i64 = conn.query_row("SELECT product_id FROM serial WHERE code = ?1", [&code], |x| x.get(0))?;
            if let Some(i) = self.items.iter().position(|it| it.pid == pid) {
                let codes = self.serials_in_stock(pid, 1)?;
                if !codes.is_empty() && self.free(i)? >= 1.0 {
                    self.swap(r, sale, json!([{ "line_id": line, "qty": 1, "serials": [code], "defective": true }]),
                              json!([{ "product_id": pid, "qty": 1, "discount": 0, "serials": codes }]))?;
                    let why = ["ne s'allume plus", "écran tactile qui ne répond pas", "ne charge pas", "haut-parleur muet", "redémarre sans arrêt"]
                        [self.rng.below(5)];
                    call(conn, &self.users[4], "serial_notes", json!({ "code": code, "notes": format!("Échangé sous garantie : {why}") }))?;
                    return Ok(());
                }
            }
        }
        let args = self.refund_args(r, sale, json!([{ "line_id": line, "qty": 1, "serials": [code], "defective": defective }]))?;
        // Paid back in cash, or the part of a credit ticket above what the customer still owes.
        let price: i64 = conn.query_row("SELECT CAST(total / qty AS INTEGER) FROM sale_line WHERE id = ?1", [line], |x| x.get(0))?;
        self.cash_from_safe(r, price)?;
        let op = self.regs[r].op;
        call(conn, &self.users[op], "refund_sale", args)?;
        if !defective {
            return Ok(());
        }
        let why = ["ne s'allume plus", "écran tactile qui ne répond pas", "ne charge pas", "haut-parleur muet", "redémarre sans arrêt"][self.rng.below(5)];
        call(conn, &self.users[4], "serial_notes", json!({ "code": code, "notes": format!("Retour client sous garantie : {why}") }))?;
        let pid: i64 = conn.query_row("SELECT product_id FROM serial WHERE code = ?1", [&code], |x| x.get(0))?;
        let Some(i) = self.items.iter().position(|it| it.pid == pid) else { return Ok(()) };
        let codes = self.serials_in_stock(pid, 1)?;
        if !codes.is_empty() {
            self.sell(r, cust, vec![(i, 1.0, codes)], Pay::Cash)?;
        }
        Ok(())
    }

    // A wrong case or cable brought back the next days.
    fn acc_refund(&mut self, r: usize) -> Result<()> {
        let conn = self.conn;
        if self.recent_acc.len() < 20 {
            return Ok(());
        }
        let k = self.recent_acc.len() - 1 - self.rng.below(self.recent_acc.len().min(80));
        let origin = self.recent_acc[k];
        let done: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM sale WHERE origin_id = ?1)", [origin], |x| x.get(0))?;
        if done {
            return Ok(());
        }
        let line: Option<(i64, i64)> = conn
            .query_row("SELECT id, product_id FROM sale_line WHERE sale_id = ?1 ORDER BY id LIMIT 1", [origin], |x| Ok((x.get(0)?, x.get(1)?)))
            .optional()?;
        let Some((line, pid)) = line else { return Ok(()) };
        // The wrong case or cable: exchanged for another of the same kind, now and then.
        if self.rng.chance(0.45) {
            if let Some(i) = self.items.iter().position(|it| it.pid == pid) {
                let cat = self.items[i].cat;
                let cands: Vec<usize> = (0..self.items.len())
                    .filter(|j| *j != i && self.items[*j].cat == cat && self.items[*j].model.is_none())
                    .collect();
                for _ in 0..4 {
                    if cands.is_empty() {
                        break;
                    }
                    let j = cands[self.rng.below(cands.len())];
                    if self.free(j)? >= 1.0 {
                        return self.swap(r, origin, json!([{ "line_id": line, "qty": 1 }]),
                                         json!([{ "product_id": self.items[j].pid, "qty": 1, "discount": 0 }]));
                    }
                }
            }
        }
        let args = self.refund_args(r, origin, json!([{ "line_id": line, "qty": 1 }]))?;
        let op = self.regs[r].op;
        call(conn, &self.users[op], "refund_sale", args)?;
        Ok(())
    }

    // A monthly instalment of a phone bought with the payment facility.
    fn instalment(&mut self, r: usize, c: usize) -> Result<()> {
        let id = self.customers[c].id;
        let balance: i64 = self.conn.query_row("SELECT balance FROM customer WHERE id = ?1", [id], |x| x.get(0))?;
        if balance < 100_000 {
            return Ok(());
        }
        let share = [1.0, 0.5, 0.35, 0.25][self.rng.below(4)];
        let amount = round_to((balance as f64 * share) as i64, 100_000).clamp(100_000, balance);
        let op = self.regs[r].op;
        let method = if self.rng.chance(0.2) { "baridimob" } else { "cash" };
        call(self.conn, &self.users[op], "customer_payment", json!({ "customer_id": id, "amount": amount, "method": method,
            "note": "Versement facilité" }))?;
        Ok(())
    }

    // Phones for the staff of a company: one line per model with all its IMEIs, cases and protectors, on account.
    fn b2b_sale(&mut self, r: usize, c: usize) -> Result<()> {
        let (k, qty) = self.b2b_wish(c);
        let mut lines = vec![];
        let mut left = qty as usize;
        for i in self.models[k].items.iter().flatten().copied().collect::<Vec<_>>() {
            if left == 0 {
                break;
            }
            let codes = self.serials_in_stock(self.items[i].pid, left)?;
            if !codes.is_empty() {
                left -= codes.len();
                lines.push((i, codes.len() as f64, codes));
            }
        }
        let n = qty - left as f64;
        if n == 0.0 {
            return Ok(());
        }
        for extra in [self.models[k].case, self.models[k].glass].into_iter().flatten() {
            if self.in_stock(extra, n)? {
                lines.push((extra, n, vec![]));
            }
        }
        if let Some(id) = self.sell(r, Some(c), lines, Pay::Account)? {
            self.b2b_today.push(id);
        }
        Ok(())
    }

    // ---------- one day ----------

    fn ticket_time(&mut self, friday: bool) -> i64 {
        const HOURS: [(i64, f64); 12] = [(9, 2.0), (10, 5.0), (11, 8.0), (12, 6.0), (13, 4.0), (14, 6.0), (15, 8.0), (16, 10.0),
                                         (17, 12.0), (18, 11.0), (19, 8.0), (20, 2.0)];
        let mut acc = 0.0;
        let cum: Vec<f64> = HOURS.iter().map(|(h, w)| {
            acc += if friday && *h < 14 { 0.0 } else { *w };
            acc
        }).collect();
        let h = HOURS[self.rng.weighted(&cum)].0;
        match h {
            9 => hm(9, 30) + self.rng.range(0, 1_799),
            14 if friday => hm(14, 5) + self.rng.range(0, 3_000),
            20 => hm(20, 0) + self.rng.range(0, 1_799),
            _ => hm(h, 0) + self.rng.range(0, 3_599),
        }
    }

    fn run_day(&mut self, day: NaiveDate, now: Option<NaiveDateTime>) -> Result<()> {
        let limit = now.unwrap_or_else(|| at(day, hm(23, 59)));
        let dn = (day - self.start).num_days();
        self.b2b_today.clear();
        crate::demo::monthly_expenses(self.conn, &self.users[0], day, self.today, 90_000, 180_000)?;
        // Today the shop is open whatever the day: the demo shows a till in use.
        if closed(day) && now.is_none() {
            return Ok(());
        }
        if limit >= at(day, hm(9, 15)) {
            self.morning(day)?;
        }
        if let Some(now) = now {
            if now >= at(day, hm(7, 35)) {
                self.zakat(day)?;
            }
            // Today: the first till is open, with the tickets so far.
            let open_at = at(day, hm(9, 25)).min(now - Duration::minutes(90)).max(at(day, 60));
            self.open(0, open_at)?;
            let span = (now - open_at).num_seconds().max(0);
            let n = (span / 1_200).clamp(0, 12);
            let mut times: Vec<i64> = (0..n).map(|_| self.rng.range(60, span.max(61) - 60)).collect();
            times.sort();
            for t in times {
                db::set_clock(Some(open_at + Duration::seconds(t)));
                if self.rng.chance(0.3) { self.phone_ticket(0, day)? } else { self.acc_ticket(0)? }
            }
            return Ok(());
        }
        let friday = day.weekday() == Weekday::Fri;
        let f = weekday_factor(day) * season(day);
        let tickets = ((40.0 * f * (0.85 + self.rng.f() * 0.3)) as i64).clamp(25, 60);
        let phones = ((8.0 * f * (0.8 + self.rng.f() * 0.4)).round() as i64).clamp(5, 15);
        let open2 = if friday { hm(14, 0) } else { hm(10, 0) };
        // (time, register, kind, payload)
        let mut events: Vec<(i64, usize, u8, usize)> = vec![];
        for n in 0..tickets {
            let t = self.ticket_time(friday);
            let r = if t < open2 + 60 { 0 } else { usize::from(self.rng.chance(0.45)) };
            events.push((t, r, if n < phones { 1 } else { 0 }, 0));
        }
        if self.rng.chance(0.25) {
            let t = self.ticket_time(friday).max(open2 + 300);
            events.push((t, 1, 2, 0));
        }
        // The workshop: repairs brought in, their next step; phones ordered for customers.
        for k in 0..self.jobs.len() {
            if self.jobs[k].next <= day {
                let t = self.ticket_time(friday).max(open2 + 300).min(hm(20, 0));
                events.push((t, 1, 7, k));
            }
        }
        if self.rng.chance(0.6) {
            events.push((self.ticket_time(friday).max(open2 + 300).min(hm(20, 0)), 1, 8, 0));
        }
        for k in 0..self.resas.len() {
            if self.resas[k].when <= day {
                events.push((self.ticket_time(friday).max(open2 + 300).min(hm(20, 0)), 0, 9, k));
            }
        }
        let preorder = (d26(9, 22)..=d26(10, 4)).contains(&day) && self.rng.chance(0.5);
        let last = (self.today - day).num_days() <= 3;
        if preorder || last || self.rng.chance(0.12) {
            events.push((self.ticket_time(friday).max(open2 + 300).min(hm(20, 0)), 0, 10, 0));
        }
        let due: Vec<Back> = self.back.iter().filter(|b| b.0 <= day).cloned().collect();
        self.back.retain(|b| b.0 > day);
        let backs = due.len();
        let mut back_list = due;
        for k in 0..backs {
            let t = self.ticket_time(friday).max(hm(12, 0)).max(open2 + 300);
            events.push((t, k % 2, 3, k));
        }
        for c in 0..self.customers.len() {
            let cu = &self.customers[c];
            if cu.kind == "person" && cu.credit && (dn + c as i64) % cu.pay_every == 0 {
                let t = self.ticket_time(friday).max(open2 + 300);
                events.push((t, c % 2, 4, c));
            }
        }
        let first_co = self.customers.len() - 2;
        for c in [first_co, first_co + 1] {
            if self.b2b_on(c, day) {
                events.push((hm(11, 15), 0, 5, c));
            }
        }
        if !friday && day.weekday() != Weekday::Sat {
            events.push((hm(16, 30), 0, 6, 0));
        } else {
            events.push((hm(18, 30), 0, 6, 0));
        }
        events.sort_by_key(|e| e.0);
        let r0 = if friday { hm(13, 55) } else { hm(9, 25) };
        self.open(0, at(day, r0))?;
        self.open(1, at(day, open2))?;
        for (t, r, kind, x) in events {
            db::set_clock(Some(at(day, t)));
            match kind {
                0 => self.acc_ticket(r)?,
                1 => self.phone_ticket(r, day)?,
                2 => self.acc_refund(r)?,
                3 => {
                    let b = std::mem::replace(&mut back_list[x], (day, 0, 0, String::new(), None, false));
                    self.phone_back(r, b)?;
                }
                4 => self.instalment(r, x)?,
                5 => self.b2b_sale(r, x)?,
                6 => self.bank_deposit(r)?,
                7 => self.repair_step(r, x, day)?,
                8 => self.new_repair(r, day)?,
                9 => self.resa_act(r, x, day)?,
                _ => self.reserve(r, day)?,
            }
        }
        self.jobs.retain(|j| j.id > 0);
        self.resas.retain(|x| x.id > 0);
        self.close(0, at(day, hm(20, 40)))?;
        self.close(1, at(day, hm(20, 44)))?;
        self.evening(day)?;
        Ok(())
    }

    fn morning(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(8, 0))));
        // New models of the year: in the catalogue on their first day, delivered at once; the older model gets cheaper.
        for k in 0..self.specs.len() {
            if !self.models[k].on_sale && self.arrival(k) == day {
                db::set_clock(Some(at(day, hm(8, 0))));
                self.add_model(k)?;
                self.demand_of_new(k);
                let sup = self.specs[k].sup;
                self.restock(sup, day, false, Some(k))?;
                db::set_clock(Some(at(day, hm(8, 20))));
                match k {
                    A57 => self.price_drop(A56, 8_000)?,
                    IP17 => {
                        self.price_drop(IP16, 15_000)?;
                        self.price_drop(IP15, 12_000)?;
                    }
                    _ => {}
                }
            }
        }
        // Company orders: ordered two days before the delivery.
        let first_co = self.customers.len() - 2;
        for c in [first_co, first_co + 1] {
            let target = day + Duration::days(2);
            if self.b2b_on(c, target) && target < self.today {
                self.b2b_order(c, day)?;
            }
            if self.b2b_on(c, day) {
                self.b2b_receive(c, day)?;
            }
        }
        self.deliveries(day, false)?;
        self.link_preorders(day)?;
        self.resa_ready(day)?;
        self.promotions(day)?;
        if day.weekday() == Weekday::Thu {
            self.supplier_payments(day)?;
        }
        if !self.credit_note_done && day >= d26(7, 5) && day.weekday() != Weekday::Fri {
            db::set_clock(Some(at(day, hm(11, 0))));
            call(conn, &self.users[0], "supplier_credit_add", json!({ "credit": {
                "supplier_id": self.suppliers[0], "date": day.to_string(), "number": format!("AV-{}-01", day.format("%y%m")),
                "reason": "year_end", "note": "Remise de volume du premier semestre", "amount_ht": 4_000_000, "tva_rate": 19 } }))?;
            self.credit_note_done = true;
        }
        self.print_labels(day, hm(9, 10))?;
        // Companies pay their invoice by transfer a month later.
        let due: Vec<(NaiveDate, usize)> = self.b2b_due.iter().copied().filter(|d| d.0 <= day).collect();
        self.b2b_due.retain(|d| d.0 > day);
        for (_, c) in due {
            let id = self.customers[c].id;
            let balance: i64 = conn.query_row("SELECT balance FROM customer WHERE id = ?1", [id], |x| x.get(0))?;
            if balance > 0 {
                db::set_clock(Some(at(day, hm(9, 0))));
                call(conn, &self.users[0], "customer_payment", json!({ "customer_id": id, "amount": balance, "method": "transfer",
                    "note": "Virement, règlement de facture" }))?;
            }
        }
        Ok(())
    }

    fn demand_of_new(&mut self, k: usize) {
        let total: f64 = self.specs.iter().enumerate().filter(|(j, _)| self.models[*j].on_sale).map(|(_, s)| s.pop).sum();
        let model_daily = 8.0 * self.specs[k].pop / total.max(1.0);
        let pops: f64 = self.models[k].items.iter().flatten().map(|i| self.items[*i].pop).sum();
        for i in self.models[k].items.iter().flatten().copied().collect::<Vec<_>>() {
            self.items[i].demand = model_daily * self.items[i].pop / pops.max(1e-9);
        }
        for (a, share) in [(self.models[k].case, 0.55), (self.models[k].glass, 0.65)] {
            if let Some(a) = a {
                self.items[a].demand = model_daily * share + 0.3;
            }
        }
    }

    // A new price on every variant of a model, through the article screen (logged, label queued).
    fn price_drop(&mut self, k: usize, by: i64) -> Result<()> {
        let conn = self.conn;
        let t = call(conn, &self.users[0], "get_template", json!({ "id": self.models[k].tid }))?;
        let mut variants = t["variants"].as_array().cloned().unwrap_or_default();
        for v in &mut variants {
            let old = v["sale_price"].as_i64().unwrap_or(0);
            let new = old - by * 100;
            v["sale_price"] = json!(new);
            if let Some(it) = self.items.iter_mut().find(|it| Some(it.pid) == v["id"].as_i64()) {
                it.price = new;
                // The distributor lowers his price too (price protection).
                it.cost = it.cost * new / old.max(1);
            }
        }
        call(conn, &self.users[0], "save_template", json!({ "template": t["template"], "variants": variants }))?;
        Ok(())
    }

    fn promotions(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let promo = |name: &str, kind: &str, value: i64, bundle: i64, to: Option<NaiveDate>, targets: Value| {
            json!({ "promotion": { "id": null, "name": name, "kind": kind, "value": value, "buy_qty": 0, "free_qty": 0,
                "bundle_qty": bundle, "date_from": day.to_string(), "date_to": to.map(|d| d.to_string()), "days": null,
                "time_from": null, "time_to": null, "active": true, "store_ids": [], "targets": targets } })
        };
        let products = |k: usize| -> Value {
            json!(self.models[k].items.iter().flatten().map(|i| json!({ "kind": "product", "target_id": self.items[*i].pid })).collect::<Vec<_>>())
        };
        let cat = |c: &str| json!({ "kind": "category", "target_id": self.cats[c] });
        let first = day == self.start;
        let list: Vec<(NaiveDate, Value)> = vec![
            (d26(2, 1), promo("2 câbles USB-C pour 1 000 DA", "bundle", 100_000, 2, None,
                              json!([{ "kind": "product", "target_id": self.items[self.acc["cb_cc"]].pid }]))),
            (d26(3, 8), promo("Aïd el-Fitr : -10 % sur le Galaxy A16", "percent", 1_000, 0, Some(d26(3, 19)), products(A16))),
            (d26(5, 18), promo("Aïd el-Adha : -2 000 DA sur le Redmi 14C", "amount", 200_000, 0, Some(d26(5, 26)), products(R14C))),
            (d26(9, 1), promo("Rentrée : -20 % coques et verres trempés", "percent", 2_000, 0, Some(d26(9, 20)),
                              json!([cat("coques"), cat("verres")]))),
            (d26(11, 26), promo("Black Friday : -10 % sur le Redmi Note 14", "percent", 1_000, 0, Some(d26(11, 30)), products(NOTE14))),
            (d26(12, 10), promo("Fin d'année : -15 % sur les batteries externes", "percent", 1_500, 0, Some(d26(12, 31)),
                                json!([cat("batteries")]))),
        ];
        for (from, p) in list {
            let end = p["promotion"]["date_to"].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
            // Created on its first day, or on the first day of the history when it was already running.
            let running = from < self.start && end.is_none_or(|e| e >= self.start);
            if day == from || (first && running) {
                db::set_clock(Some(at(day, hm(9, 0))));
                call(conn, &self.users[0], "save_promotion", p)?;
            }
        }
        Ok(())
    }

    fn print_labels(&mut self, day: NaiveDate, t: i64) -> Result<()> {
        db::set_clock(Some(at(day, t)));
        let queue = call(self.conn, &self.users[4], "label_queue", Value::Null)?;
        let ids: Vec<i64> = queue.as_array().cloned().unwrap_or_default().iter().filter_map(|r| r["product_id"].as_i64()).collect();
        if !ids.is_empty() {
            call(self.conn, &self.users[4], "label_data", json!({ "product_ids": ids }))?;
            call(self.conn, &self.users[4], "labels_printed", json!({ "product_ids": ids }))?;
        }
        Ok(())
    }

    fn evening(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        // Company sales get their invoice the same evening; paid by transfer a month later.
        for sale in std::mem::take(&mut self.b2b_today) {
            db::set_clock(Some(at(day, hm(20, 50))));
            call(conn, &self.users[0], "customer_invoice", json!({ "sale_id": sale }))?;
            let c: i64 = conn.query_row("SELECT customer_id FROM sale WHERE id = ?1", [sale], |x| x.get(0))?;
            if let Some(k) = self.customers.iter().position(|cu| cu.id == c) {
                let when = (day + Duration::days(30)).min(self.today);
                if when < self.today {
                    self.b2b_due.push((when, k));
                }
            }
        }
        // Quarterly full count after closing.
        let quarter = [d26(3, 31), d26(6, 30), d26(9, 30), d26(12, 31)].contains(&day);
        if quarter {
            self.inventory(day, day.month() == 9, day.month() == 6)?;
        }
        Ok(())
    }

    // Full blind count: the storekeeper scans every phone and counts the accessories, the manager counts some from the
    // office PC and validates. June: one phone is not found (lost). September: one line is counted again.
    fn inventory(&mut self, day: NaiveDate, recount: bool, lose_one: bool) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(20, 55))));
        let id = call(conn, &self.users[1], "inventory_create", json!({ "inventory": {
            "name": format!("Inventaire trimestriel {}", day.format("%m/%Y")), "scope": "full", "blind": true } }))?;
        let lines = call(conn, &self.users[0], "inventory_get", json!({ "id": id }))?["lines"].as_array().cloned().unwrap_or_default();
        let mut lose = lose_one;
        let mut again: Option<(Value, f64)> = None;
        for (k, l) in lines.iter().enumerate() {
            let pid = l["product_id"].as_i64().unwrap_or(0);
            db::set_clock(Some(at(day, hm(20, 56)) + Duration::seconds(k as i64 * 9)));
            if crate::serial::tracks(conn, pid)? {
                let codes = self.serials_in_stock(pid, 1_000)?;
                let several = codes.len() >= 2;
                for code in codes {
                    if lose && several {
                        lose = false;
                        continue;
                    }
                    call(conn, &self.users[4], "inventory_scan", json!({ "id": id, "code": code, "device": "Téléphone Android", "zone": l["shelf"] }))?;
                }
                continue;
            }
            let expected = l["expected"].as_f64().unwrap_or(0.0);
            let gap = match k % 19 {
                3 if expected >= 1.0 => -1.0,
                11 if k % 2 == 0 => 1.0,
                _ => 0.0,
            };
            let who = if k % 3 == 2 { 1 } else { 4 };
            let device = if who == 1 { "PC bureau" } else { "Téléphone Android" };
            call(conn, &self.users[who], "inventory_count", json!({ "id": id, "product_id": pid, "lot_id": l["lot_id"],
                "qty": (expected + gap).max(0.0), "mode": "add", "device": device, "zone": l["shelf"] }))?;
            if recount && gap < 0.0 && again.is_none() {
                again = Some((l.clone(), expected));
            }
        }
        if let Some((l, expected)) = again {
            db::set_clock(Some(at(day, hm(22, 10))));
            call(conn, &self.users[1], "inventory_recount", json!({ "id": id, "lines": [{ "product_id": l["product_id"], "lot_id": l["lot_id"] }] }))?;
            db::set_clock(Some(at(day, hm(22, 15))));
            call(conn, &self.users[4], "inventory_count", json!({ "id": id, "product_id": l["product_id"], "lot_id": l["lot_id"],
                "qty": expected, "mode": "add", "device": "Téléphone Android", "zone": l["shelf"] }))?;
        }
        db::set_clock(Some(at(day, hm(22, 30))));
        call(conn, &self.users[1], "inventory_validate", json!({ "id": id, "not_counted": "keep" }))?;
        Ok(())
    }

    fn zakat(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(7, 35))));
        let pre = call(conn, &self.users[0], "rep_zakat_prefill", Value::Null)?;
        call(conn, &self.users[0], "rep_zakat_save", json!({ "input": {
            "date": day.to_string(), "gold_price": 2_350_000,
            "stock_value": pre["stock_value"], "cash": pre["cash"], "bank": 650_000_000, "receivables": pre["receivables"],
            "other_assets": 0, "supplier_debts": pre["supplier_debts"], "other_debts": 0,
            "note": "Calcul de l'année (démonstration)" } }))?;
        Ok(())
    }

    // Lines added to the summary: the serial articles and a few IMEIs to scan at the till.
    fn notes(&self) -> Result<Vec<String>> {
        let conn = self.conn;
        let q = |sql: &str| count(conn, sql);
        let mut out = vec![
            format!("Appareils suivis  {} en stock, {} vendus, {} défectueux, {} rendus fournisseur, {} perdus",
                    q("SELECT COUNT(*) FROM serial WHERE state = 'in_stock'")?, q("SELECT COUNT(*) FROM serial WHERE state = 'sold'")?,
                    q("SELECT COUNT(*) FROM serial WHERE state = 'defective'")?, q("SELECT COUNT(*) FROM serial WHERE state = 'returned_supplier'")?,
                    q("SELECT COUNT(*) FROM serial WHERE state = 'lost'")?),
            format!("Téléphones vendus {} (dont {} en entreprise, {} factures), {} retours sous garantie",
                    q("SELECT CAST(COALESCE(SUM(l.qty), 0) AS INTEGER) FROM sale_line l JOIN product p ON p.id = l.product_id
                       JOIN product_template t ON t.id = p.template_id WHERE t.track_serials = 1")?,
                    q("SELECT CAST(COALESCE(SUM(l.qty), 0) AS INTEGER) FROM sale_line l JOIN sale s ON s.id = l.sale_id JOIN customer c ON c.id = s.customer_id
                       JOIN product p ON p.id = l.product_id JOIN product_template t ON t.id = p.template_id
                       WHERE t.track_serials = 1 AND c.kind = 'company' AND s.kind = 'sale'")?,
                    q("SELECT COUNT(*) FROM customer_invoice")?,
                    q("SELECT COUNT(*) FROM serial_move WHERE reason = 'refund' AND state = 'defective'")?),
            format!("Échanges         {} en caisse (accessoires, téléphones défectueux), {} prestations atelier vendues",
                    q("SELECT COUNT(*) FROM sale WHERE kind = 'sale' AND origin_id IS NOT NULL")?,
                    q("SELECT CAST(COALESCE(SUM(l.qty), 0) AS INTEGER) FROM sale_line l JOIN product p ON p.id = l.product_id
                       JOIN product_template t ON t.id = p.template_id WHERE t.service = 1")?),
            format!("Atelier (SAV)     {} réparations : {} en cours, {} livrées, {} annulées, {} sous garantie envoyées au fournisseur, {} pièces posées",
                    q("SELECT COUNT(*) FROM sav_ticket")?, q("SELECT COUNT(*) FROM sav_ticket WHERE state NOT IN ('delivered', 'cancelled')")?,
                    q("SELECT COUNT(*) FROM sav_ticket WHERE state = 'delivered'")?, q("SELECT COUNT(*) FROM sav_ticket WHERE state = 'cancelled'")?,
                    q("SELECT COUNT(*) FROM sav_ticket WHERE supplier_sent IS NOT NULL")?,
                    q("SELECT CAST(-COALESCE(SUM(qty), 0) AS INTEGER) FROM stock_move WHERE reason = 'repair'")?),
            format!("Réservations      {} : {} en attente, {} prêtes, {} retirées, {} annulées, acomptes détenus {} DA",
                    q("SELECT COUNT(*) FROM reservation")?, q("SELECT COUNT(*) FROM reservation WHERE state = 'pending'")?,
                    q("SELECT COUNT(*) FROM reservation WHERE state = 'ready'")?, q("SELECT COUNT(*) FROM reservation WHERE state = 'picked_up'")?,
                    q("SELECT COUNT(*) FROM reservation WHERE state = 'cancelled'")?, crate::reservation::deposits_held(conn, None)? / 100),
            "IMEI en stock à scanner en caisse :".into(),
        ];
        let mut stmt = conn.prepare(
            "SELECT s.code, p.name FROM serial s JOIN product p ON p.id = s.product_id
             WHERE s.state = 'in_stock' AND length(s.code) = 15 GROUP BY p.template_id ORDER BY MIN(s.id) LIMIT 3")?;
        let rows: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        for (code, name) in rows {
            out.push(format!("  {code}  {name}"));
        }
        Ok(out)
    }
}

// ---------- workshop: services, repairs, phones ordered for customers ----------

// Phones brought in for repair that were not bought here: name, TAC of their IMEIs, screen part (0 Samsung, 1 Xiaomi).
const DEVICES: [(&str, &str, usize); 8] = [
    ("Samsung Galaxy A12", "35287711", 0), ("Samsung Galaxy A32", "35467812", 0), ("Samsung Galaxy A51", "35320111", 0),
    ("Samsung Galaxy A14", "35529014", 0), ("Xiaomi Redmi Note 10", "86246905", 1), ("Xiaomi Redmi 9A", "86155604", 1),
    ("Xiaomi Redmi Note 12", "86617503", 1), ("Poco M5", "86733205", 1),
];

impl<'a> Shop<'a> {
    // Units on the shelf that are not held for a customer.
    fn free(&self, i: usize) -> Result<f64> {
        let pid = self.items[i].pid;
        Ok(qty_in_store(self.conn, pid, self.store)? - self.held.get(&pid).copied().unwrap_or(0.0))
    }

    // config: setting up a new phone; transfer: data moved from the old one; the protector put on when one is sold.
    fn add_services(&mut self, lines: &mut Vec<(usize, f64, Vec<String>)>, config: f64, transfer: f64) {
        let sv = self.services.clone();
        if self.rng.chance(config) {
            lines.push((sv[2], 1.0, vec![]));
        }
        if self.rng.chance(transfer) {
            lines.push((sv[1], 1.0, vec![]));
        }
        let glasses: f64 = lines.iter().filter(|l| self.items[l.0].cat == "verres").map(|l| l.1).sum();
        if glasses > 0.0 && self.rng.chance(0.55) {
            lines.push((sv[0], glasses, vec![]));
        }
    }

    // An exchange at the till: what comes back (refund lines of the ticket), what goes out; the difference paid or given back.
    fn swap(&mut self, r: usize, origin: i64, back: Value, lines: Value) -> Result<()> {
        let conn = self.conn;
        let op = self.regs[r].op;
        let refund = json!({ "uid": self.next_uid(), "origin_id": origin, "lines": back });
        let quote = call(conn, &self.users[op], "exchange_quote", json!({ "refund": refund, "sale": { "lines": lines, "customer_id": null } }))?;
        let difference = quote["difference"].as_i64().unwrap_or(0);
        let payments = if difference > 0 { json!([{ "method": "cash", "amount": 0, "tendered": tender(difference) }]) } else { json!([]) };
        let mut args = json!({ "refund": refund, "sale": { "uid": self.next_uid(), "lines": lines, "customer_id": null, "discount": 0,
                                                           "payments": payments }, "back": "cash" });
        if !self.users[op].can("pos.refund") {
            args["approval"] = approval(conn, &self.users[op], "pos.refund", MANAGER_PIN)?;
        }
        match call(conn, &self.users[op], "exchange_sale", args.clone()) {
            Err(e) if e.to_string().contains("refund_credit_excess") => {
                args["approval"] = approval(conn, &self.users[op], "pos.refund_credit_excess", MANAGER_PIN)?;
                call(conn, &self.users[op], "exchange_sale", args)?;
            }
            other => {
                other?;
            }
        }
        Ok(())
    }

    fn walk_in(&mut self) -> (String, String) {
        let first = PEOPLE[self.rng.below(PEOPLE.len())].split(' ').next().unwrap_or("Client").to_string();
        let last = PEOPLE[self.rng.below(PEOPLE.len())].rsplit(' ').next().unwrap_or("").to_string();
        let phone = format!("0{} {:02} {:02} {:02}", ["550", "661", "770", "560"][self.rng.below(4)], self.rng.below(100), self.rng.below(100),
                            self.rng.below(100));
        (format!("{first} {last}"), phone)
    }

    // ----- repairs -----

    // A phone left at the counter: screen, battery or charging port; under warranty when it was sold here and still covered.
    fn new_repair(&mut self, r: usize, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let op = self.regs[r].op;
        let n = self.sav_count;
        self.sav_count += 1;
        let covered: Option<(String, String, Option<i64>)> = if n % 4 == 1 {
            conn.query_row(
                "SELECT s.code, p.name, sa.customer_id FROM serial s JOIN product p ON p.id = s.product_id
                 LEFT JOIN sale_line l ON l.id = s.sale_line_id LEFT JOIN sale sa ON sa.id = l.sale_id
                 WHERE s.state = 'sold' AND s.warranty_until >= ?1 AND length(s.code) = 15
                   AND NOT EXISTS (SELECT 1 FROM sav_ticket t WHERE t.imei = s.code)
                 ORDER BY s.id DESC LIMIT 1 OFFSET ?2",
                params![day.to_string(), self.rng.below(60) as i64],
                |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?)),
            )
            .optional()?
        } else {
            None
        };
        let warranty = covered.is_some();
        let kind = if warranty { 0 } else { [0, 0, 0, 1, 1, 1, 2, 2][self.rng.below(8)] };
        let problems = [
            ["Écran cassé après une chute, tactile qui ne répond plus", "Écran noir, le téléphone vibre", "Écran fissuré, lignes à l'affichage"],
            ["La batterie ne tient plus la journée", "Batterie gonflée, coque qui se soulève", "S'éteint à 30 % de batterie"],
            ["Ne charge plus, il faut bouger le câble", "Connecteur de charge oxydé", "Charge très lente, faux contact"],
        ];
        let problem = problems[kind][self.rng.below(3)];
        let (device, imei, cust, part) = match covered {
            Some((code, name, cust)) => {
                let cust = cust.and_then(|c| self.customers.iter().position(|x| x.id == c));
                (name, code, cust, None)
            }
            None => {
                let (name, tac, screen) = DEVICES[self.rng.below(DEVICES.len())];
                let part = match kind {
                    0 => self.parts[screen],
                    1 => self.parts[2],
                    _ => self.parts[3],
                };
                let cust = if self.rng.chance(0.4) { self.pick_customer(false) } else { None };
                (name.to_string(), imei(tac, 900_000 + self.rng.below(99_000) as u32), cust, Some(part))
            }
        };
        let labour = if warranty { 0 } else { [150_000, 100_000, 120_000][kind] };
        let estimate = labour + part.map_or(0, |p| self.items[p].price);
        let refuse = !warranty && n % 8 == 3;
        let (name, phone) = if cust.is_none() { let w = self.walk_in(); (Some(w.0), Some(w.1)) } else { (None, None) };
        let accessories: Vec<&str> = if self.rng.chance(0.4) { vec!["Coque"] } else { vec![] };
        let condition = ["Rayures au dos", "Bon état général", "Coins abîmés", "Verre de protection fissuré"][self.rng.below(4)];
        let promised = day + Duration::days(if warranty { 12 } else { self.rng.range(1, 3) });
        let id = call(conn, &self.users[op], "sav_save", json!({ "ticket": {
            "id": null, "customer_id": cust.map(|c| self.customers[c].id), "customer_name": name, "customer_phone": phone,
            "device": device, "imei": imei, "problem": problem, "accessories": accessories, "condition": condition,
            "estimate": estimate, "promised": promised.to_string(), "technician_id": self.users[1].user_id, "labour": labour,
            "note": if warranty { "Sous garantie : vérifier la date d'achat sur le ticket" } else { "" } } }))?
            .as_i64()
            .unwrap_or(0);
        // A deposit on the repairs paid by the customer.
        if !warranty {
            let deposit = if refuse { 100_000 } else { round_to(estimate / 2, 50_000).max(50_000) };
            let cash = self.rng.chance(0.8);
            call(conn, &self.users[op], "sav_deposit", json!({ "id": id, "amount": deposit, "method": if cash { "cash" } else { "baridimob" },
                "session_id": if cash { self.regs[r].session } else { None } }))?;
        }
        self.jobs.push(Job { id, next: day + Duration::days(1), step: 0, part, warranty, refuse });
        Ok(())
    }

    // The next step of a repair: diagnosis and repair by the technician (the manager), the supplier, the hand-back.
    fn repair_step(&mut self, r: usize, k: usize, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let (id, step, part, warranty, refuse) = {
            let j = &self.jobs[k];
            (j.id, j.step, j.part, j.warranty, j.refuse)
        };
        if id == 0 {
            return Ok(());
        }
        let tech = &self.users[1];
        let state = |to: &str| call(conn, tech, "sav_state", json!({ "id": id, "state": to, "note": null }));
        match step {
            0 if refuse => {
                state("diagnosis")?;
                state("quote_sent")?;
                self.jobs[k].step = 8;
                self.jobs[k].next = day + Duration::days(self.rng.range(1, 2));
            }
            // Under warranty: sent to the distributor, back about ten days later.
            0 if warranty => {
                call(conn, tech, "sav_supplier", json!({ "id": id, "supplier": SUPPLIERS[0].0, "sent": day.to_string(), "back": null }))?;
                self.jobs[k].step = 5;
                self.jobs[k].next = day + Duration::days(self.rng.range(7, 11));
            }
            0 => {
                state("repairing")?;
                if let Some(p) = part {
                    call(conn, tech, "sav_part_add", json!({ "id": id, "product_id": self.items[p].pid, "qty": 1, "unit_price": null }))?;
                }
                state("ready")?;
                self.jobs[k].step = 2;
                self.jobs[k].next = day + Duration::days(self.rng.range(0, 2));
            }
            5 => {
                let sent: Option<String> = conn.query_row("SELECT supplier_sent FROM sav_ticket WHERE id = ?1", [id], |x| x.get(0))?;
                call(conn, tech, "sav_supplier", json!({ "id": id, "supplier": SUPPLIERS[0].0, "sent": sent, "back": day.to_string() }))?;
                state("repairing")?;
                state("ready")?;
                self.jobs[k].step = 2;
                self.jobs[k].next = day + Duration::days(self.rng.range(0, 2));
            }
            // The customer turned the quote down: the phone goes back, and the deposit with it.
            8 => {
                let op = self.regs[r].op;
                call(conn, &self.users[op], "sav_state", json!({ "id": id, "state": "cancelled", "note": "Devis refusé par le client",
                    "method": "cash", "session_id": self.regs[r].session }))?;
                self.jobs[k].id = 0;
            }
            // The customer takes the phone back and pays the rest.
            _ => {
                let op = self.regs[r].op;
                let cash = self.rng.chance(0.75);
                call(conn, &self.users[op], "sav_deliver", json!({ "id": id, "method": if cash { "cash" } else { "card" },
                    "session_id": if cash { self.regs[r].session } else { None } }))?;
                self.jobs[k].id = 0;
            }
        }
        Ok(())
    }

    // ----- phones ordered for customers -----

    // The variant asked for is not on the shelf: ordered, with a deposit. Before the iPhone 17 arrives: pre-orders.
    fn reserve(&mut self, r: usize, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let preorder = (d26(9, 22)..=d26(10, 4)).contains(&day) && !self.models[IP17].on_sale;
        let (item, model, line) = if preorder {
            (None, IP17, json!({ "product_id": null, "label": "Apple iPhone 17 256 Go (précommande)", "qty": 1, "unit_price": 23_200_000 }))
        } else {
            let on_sale: Vec<usize> = (0..self.specs.len()).filter(|k| self.models[*k].on_sale && self.specs[*k].cat == "smartphones").collect();
            let k = self.pick_model(&on_sale);
            // The model asked for first, else another one: the demo date decides which variants are sold out.
            let missing = std::iter::once(k).chain(on_sale.iter().copied().filter(|m| *m != k))
                .find_map(|m| self.models[m].items.iter().flatten().copied().find(|i| self.free(*i).unwrap_or(0.0) < 1.0).map(|i| (m, i)));
            let Some((k, i)) = missing else { return Ok(()) };
            (Some(i), k, json!({ "product_id": self.items[i].pid, "qty": 1, "unit_price": null }))
        };
        let n = self.resa_count;
        self.resa_count += 1;
        let price = item.map_or(23_200_000, |i| self.items[i].price);
        let deposit = if preorder { 5_000_000 } else { round_to(price / 5, 100_000).max(500_000) };
        let sup = self.specs[model].sup;
        let last = (self.today - day).num_days() <= 3;
        let pickup = if preorder { d26(10, 6) } else { day + Duration::days(days_to_next_delivery(sup, day) + 1) };
        let pickup = if last { pickup.max(self.today + Duration::days(1)) } else { pickup };
        let hold = pickup + Duration::days(7);
        let cust = if self.rng.chance(0.7) { self.pick_customer(false) } else { None };
        let (name, phone) = if cust.is_none() { let w = self.walk_in(); (Some(w.0), Some(w.1)) } else { (None, None) };
        let op = self.regs[r].op;
        let id = call(conn, &self.users[op], "reservation_save", json!({ "reservation": {
            "id": null, "customer_id": cust.map(|c| self.customers[c].id), "customer_name": name, "customer_phone": phone,
            "pickup_date": pickup.to_string(), "hold_until": hold.to_string(), "lines": [line],
            "note": if preorder { "Précommande iPhone 17 : prévenir le client à l'arrivée" } else { "Téléphone commandé pour le client" } } }))?
            .as_i64()
            .unwrap_or(0);
        let cash = self.rng.chance(0.6);
        call(conn, &self.users[op], "reservation_deposit", json!({ "id": id, "amount": deposit,
            "method": if cash { "cash" } else { "baridimob" }, "session_id": if cash { self.regs[r].session } else { None } }))?;
        if let Some(i) = item {
            *self.held.entry(self.items[i].pid).or_insert(0.0) += 1.0;
        }
        let cancel = !last && n % 6 == 4;
        let when = if cancel { day + Duration::days(1) } else { pickup };
        self.resas.push(PResa { id, item, model, when, hold, cancel, ready: false });
        Ok(())
    }

    // The new model has arrived: the pre-orders get their article (a colour still free).
    fn link_preorders(&mut self, day: NaiveDate) -> Result<()> {
        if !self.models[IP17].on_sale {
            return Ok(());
        }
        for k in 0..self.resas.len() {
            if self.resas[k].item.is_some() || self.resas[k].id == 0 || self.resas[k].model != IP17 {
                continue;
            }
            let id = self.resas[k].id;
            let Some(i) = self.models[IP17].items.iter().flatten().copied().find(|i| self.free(*i).unwrap_or(0.0) >= 1.0) else { continue };
            let r = call(self.conn, &self.users[1], "reservation_get", json!({ "id": id }))?;
            db::set_clock(Some(at(day, hm(9, 12))));
            call(self.conn, &self.users[1], "reservation_save", json!({ "reservation": {
                "id": id, "customer_id": r["customer_id"], "customer_name": r["customer_name"], "customer_phone": r["customer_phone"],
                "pickup_date": r["pickup_date"], "hold_until": r["hold_until"], "note": r["note"],
                "lines": [{ "product_id": self.items[i].pid, "qty": 1, "unit_price": null }] } }))?;
            self.resas[k].item = Some(i);
            *self.held.entry(self.items[i].pid).or_insert(0.0) += 1.0;
        }
        Ok(())
    }

    // The morning: the phones that arrived are put aside for their customers.
    fn resa_ready(&mut self, day: NaiveDate) -> Result<()> {
        let mut avail: BTreeMap<i64, f64> = BTreeMap::new();
        db::set_clock(Some(at(day, hm(9, 15))));
        for k in 0..self.resas.len() {
            let Some(i) = self.resas[k].item else { continue };
            let pid = self.items[i].pid;
            if !avail.contains_key(&pid) {
                avail.insert(pid, qty_in_store(self.conn, pid, self.store)?);
            }
            let a = avail[&pid];
            if a < 1.0 {
                continue;
            }
            avail.insert(pid, a - 1.0);
            if !self.resas[k].ready && self.resas[k].id > 0 {
                call(self.conn, &self.users[1], "reservation_ready", json!({ "id": self.resas[k].id, "ready": true }))?;
                self.resas[k].ready = true;
            }
        }
        Ok(())
    }

    fn resa_act(&mut self, r: usize, k: usize, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let (id, item, cancel, ready, hold) = {
            let x = &self.resas[k];
            (x.id, x.item, x.cancel, x.ready, x.hold)
        };
        if id == 0 {
            return Ok(());
        }
        let op = self.regs[r].op;
        let codes = match item {
            Some(i) if ready => self.serials_in_stock(self.items[i].pid, 1)?,
            _ => vec![],
        };
        if cancel {
            // The deposit goes back in cash: from the drawer when it holds enough, else from the safe.
            let paid: i64 = conn.query_row("SELECT COALESCE(SUM(amount), 0) FROM reservation_payment WHERE reservation_id = ?1", [id], |x| x.get(0))?;
            let drawer = match self.regs[r].session {
                Some(s) if self.expected_cash(s)? >= paid + 100_000 => Some(s),
                _ => None,
            };
            call(conn, &self.users[op], "reservation_cancel", json!({ "id": id, "keep_deposit": false, "method": "cash",
                "session_id": drawer, "note": "Le client a trouvé le téléphone ailleurs" }))?;
        } else if codes.is_empty() {
            // Not arrived yet: the customer comes back another day (still within the hold).
            if day < hold {
                self.resas[k].when = day + Duration::days(1);
            } else {
                self.resas[k].cancel = true;
                self.resas[k].when = day + Duration::days(1);
            }
            return Ok(());
        } else {
            let cash = self.rng.chance(0.6);
            let method = if cash { "cash" } else { ["card", "edahabia", "baridimob"][self.rng.below(3)] };
            let plan = call(conn, &self.users[op], "reservation_pickup_plan", json!({ "id": id, "method": method }))?;
            let to_pay = plan["to_pay"].as_i64().unwrap_or(0);
            call(conn, &self.users[op], "reservation_pickup", json!({ "id": id, "pickup": {
                "method": method, "tendered": if cash && to_pay > 0 { Some(tender(to_pay)) } else { None },
                "serials": [codes], "refund_session_id": if cash { self.regs[r].session } else { None } } }))?;
        }
        if let Some(i) = item {
            let pid = self.items[i].pid;
            if let Some(h) = self.held.get_mut(&pid) {
                *h -= 1.0;
                if *h <= 1e-9 {
                    self.held.remove(&pid);
                }
            }
        }
        self.resas[k].id = 0;
        Ok(())
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{build_until, test_now, Profile};

    fn fresh_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        db::migrate(&conn).unwrap();
        auth::ensure_roles(&conn).unwrap();
        conn
    }

    #[test]
    fn imei_has_a_valid_check_digit() {
        assert_eq!(imei("49015420", 323_751), "490154203237518");
        assert!(imei_valid("490154203237518") && !imei_valid("490154203237517"));
    }

    #[test]
    fn phone_one_month_is_consistent() {
        let conn = fresh_db();
        let now = test_now();
        let from = now.date() - Duration::days(30);
        let s = build_until(&conn, Profile::Phone, Some(from), 1, 42, now).unwrap();
        let q = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert!(s.sales > 700, "{s}");
        assert!(s.refunds > 0 && s.z_reports > 40 && s.open_sessions == 1, "{s}");
        assert!(q("SELECT COUNT(*) FROM serial WHERE state = 'sold'") > 100);

        // Stock: every quant is the sum of its moves, and the product total the sum of its internal quants; never below zero.
        assert_eq!(q("SELECT COUNT(*) FROM stock_quant q WHERE abs(q.qty - (SELECT COALESCE(SUM(m.qty), 0) FROM stock_move m
                        WHERE m.product_id = q.product_id AND m.location_id = q.location_id AND m.lot_id = q.lot_id)) > 1e-6"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM product p WHERE abs(p.stock_qty - (SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q
                        JOIN location l ON l.id = q.location_id WHERE q.product_id = p.id AND l.kind = 'internal')) > 1e-6"), 0);
        // Never below zero, except the spare parts the workshop may use before they are received.
        assert_eq!(q("SELECT COUNT(*) FROM stock_quant sq JOIN product p ON p.id = sq.product_id JOIN product_template t ON t.id = p.template_id
                      JOIN category c ON c.id = t.category_id WHERE sq.qty < -1e-6 AND c.name NOT LIKE 'Pièces%'"), 0);
        // Serial articles: stock per store = serials in stock there.
        assert_eq!(q("SELECT COUNT(*) FROM product p JOIN product_template t ON t.id = p.template_id, store st
                       WHERE t.track_serials = 1 AND abs(
                         (SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q JOIN location l ON l.id = q.location_id
                          WHERE q.product_id = p.id AND l.store_id = st.id AND l.kind = 'internal')
                         - (SELECT COUNT(*) FROM serial s WHERE s.product_id = p.id AND s.store_id = st.id AND s.state = 'in_stock')) > 1e-6"), 0);
        // Each sold serial has its warranty end; IMEIs have a valid check digit.
        assert_eq!(q("SELECT COUNT(*) FROM serial WHERE state = 'sold' AND (warranty_until IS NULL OR sale_line_id IS NULL)"), 0);
        let codes: Vec<String> = conn.prepare("SELECT code FROM serial WHERE length(code) = 15").unwrap()
            .query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        assert!(!codes.is_empty() && codes.iter().all(|c| imei_valid(c)));
        // Sale and refund lines of serial articles carry exactly their serials.
        assert_eq!(q("SELECT COUNT(*) FROM sale_line l JOIN product p ON p.id = l.product_id JOIN product_template t ON t.id = p.template_id
                       WHERE t.track_serials = 1 AND abs(l.qty) <> (SELECT COUNT(*) FROM serial_move m WHERE m.sale_line_id = l.id)"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM sale_line l JOIN sale s ON s.id = l.sale_id JOIN product p ON p.id = l.product_id
                       JOIN product_template t ON t.id = p.template_id
                       WHERE t.track_serials = 1 AND s.kind = 'sale' AND NOT EXISTS (SELECT 1 FROM serial_move m WHERE m.sale_line_id = l.id AND m.reason = 'sale')"), 0);
        // Received serials = units received.
        assert_eq!(q("SELECT (SELECT COUNT(*) FROM serial) - (SELECT CAST(COALESCE(SUM(rl.qty + rl.free_qty), 0) AS INTEGER) FROM receipt_line rl
                        JOIN receipt r ON r.id = rl.receipt_id JOIN product p ON p.id = rl.product_id
                        JOIN product_template t ON t.id = p.template_id WHERE r.state = 'done' AND t.track_serials = 1)"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM receipt_serial"), 0);

        // Customers: balance = notebook, points = loyalty ledger; credit sales are in the notebook.
        assert_eq!(q("SELECT COUNT(*) FROM customer c WHERE c.balance <> (SELECT COALESCE(SUM(amount), 0) FROM customer_entry WHERE customer_id = c.id)"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM customer c WHERE c.points <> (SELECT COALESCE(SUM(points), 0) FROM loyalty_entry WHERE customer_id = c.id)"), 0);
        assert_eq!(q("SELECT (SELECT COALESCE(SUM(p.amount), 0) FROM sale_payment p WHERE p.method = 'credit')
                      - (SELECT COALESCE(SUM(amount), 0) FROM customer_entry WHERE kind IN ('sale', 'refund'))"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM customer WHERE credit_limit > 0 AND balance > credit_limit"), 0);
        // A company bought phones for its staff, with an invoice.
        assert!(q("SELECT COUNT(*) FROM customer_invoice i JOIN customer c ON c.id = i.customer_id WHERE c.kind = 'company'") >= 1);

        // Suppliers: something is owed; invoices add up.
        assert!(s.supplier_debt > 0);
        assert_eq!(q("SELECT COUNT(*) FROM receipt WHERE state = 'done' AND total <> total_ht + total_tva + stamp"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM receipt r WHERE state = 'done' AND total_tva <> (SELECT COALESCE(SUM(tva), 0) FROM receipt_tax WHERE receipt_id = r.id)"), 0);

        // Z reports: one per closed session, totals equal to the sales of the session.
        assert_eq!(q("SELECT COUNT(*) FROM cash_session WHERE state = 'closed'"), q("SELECT COUNT(*) FROM z_report"));
        let rows: Vec<(String, i64, i64)> = conn
            .prepare("SELECT z.data, (SELECT COALESCE(SUM(total), 0) FROM sale WHERE session_id = z.session_id),
                             (SELECT COUNT(*) FROM sale WHERE session_id = z.session_id AND kind = 'sale') FROM z_report z")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        for (data, net, tickets) in rows {
            let z: Value = serde_json::from_str(&data).unwrap();
            assert_eq!(z["net_total"].as_i64(), Some(net));
            assert_eq!(z["tickets"].as_i64(), Some(tickets));
            assert_eq!(z["counted_cash"].as_i64().unwrap() - z["expected_cash"].as_i64().unwrap(), z["gap"].as_i64().unwrap());
        }
        assert_eq!(q("SELECT COUNT(*) FROM sale s WHERE s.total <> (SELECT COALESCE(SUM(amount), 0) FROM sale_payment WHERE sale_id = s.id)"), 0);
        assert_eq!(q(&format!("SELECT COUNT(*) FROM sale WHERE date < '{}'", s.from)), 0);
        assert!((db::local_now() - chrono::Local::now().naive_local()).num_seconds().abs() < 5);
        crate::demo::check_new_features(&conn);
        // Workshop: services sold, repairs with parts, some under warranty sent to the supplier, some still open.
        assert!(q("SELECT COUNT(*) FROM sale_line l JOIN product p ON p.id = l.product_id JOIN product_template t ON t.id = p.template_id
                   WHERE t.service = 1") > 10);
        assert!(q("SELECT COUNT(*) FROM sav_ticket") > 10);
        assert!(q("SELECT COUNT(*) FROM stock_move WHERE reason = 'repair'") > 0);
        assert!(q("SELECT COUNT(*) FROM sav_ticket WHERE state NOT IN ('delivered', 'cancelled')") > 0);
        assert_eq!(q("SELECT COUNT(*) FROM sav_ticket WHERE supplier_sent IS NOT NULL AND warranty = 0"), 0);
        assert!(q("SELECT COUNT(*) FROM sale WHERE kind = 'sale' AND origin_id IS NOT NULL") > 0);
        assert!(q("SELECT COUNT(*) FROM reservation") > 0);
        // Deterministic.
        let again = fresh_db();
        let s2 = build_until(&again, Profile::Phone, Some(from), 1, 42, now).unwrap();
        assert_eq!((s.sales, s.sales_total, s.stock_moves), (s2.sales, s2.sales_total, s2.stock_moves));
    }
}
