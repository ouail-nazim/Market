// Demo data: an Algerian supérette over a few months, for testing and presenting the product.
// Everything goes through the modules' own functions (stock moves, costs, debts, points, Z reports stay consistent);
// the business clock (db::set_clock) is moved day by day so the history carries past dates.
// Deterministic: the same seed and the same day give the same data.
use crate::admin::{self, Company, Register, Store};
use crate::auth::{self, Ctx, SetupInput, UserInput};
use crate::catalog::{self, AttributeInput, CategoryInput, PackCode, Template, ValueInput, Variant};
use crate::db::{self, user_err, Error, Result};
use crate::till::{self, LineIn, PaymentIn, SaleIn};
use chrono::{Datelike, Duration, Months, NaiveDate, NaiveDateTime, Weekday};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const SETUP_MONTHS: u32 = 3;

// Which shop the demo plays. Essalam: two supérettes, three tills. Jannah: one supermarket, two tills and an office PC.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Profile {
    Essalam,
    Jannah,
    Phone,
    // Small shops, built by demo_shops.rs.
    Superette,
    Parfumerie,
    Cosmetiques,
    Vetements,
    Sacs,
    Boucherie,
}

impl Profile {
    pub fn parse(s: &str) -> Option<Profile> {
        match s {
            "essalam" => Some(Profile::Essalam),
            "jannah" => Some(Profile::Jannah),
            "phone" => Some(Profile::Phone),
            "superette" => Some(Profile::Superette),
            "parfumerie" => Some(Profile::Parfumerie),
            "cosmetiques" => Some(Profile::Cosmetiques),
            "vetements" => Some(Profile::Vetements),
            "sacs" => Some(Profile::Sacs),
            "boucherie" => Some(Profile::Boucherie),
            _ => None,
        }
    }
    fn stores(self) -> usize {
        if self == Profile::Essalam { 2 } else { 1 }
    }
    fn company(self) -> (&'static str, &'static str, &'static str, &'static str, &'static str) {
        // name, first store, address, phone, mail
        match self {
            Profile::Essalam => ("Supérette Essalam", "Bab Ezzouar", "Cité 2 068 Logements, Bab Ezzouar, Alger", "023 00 00 01",
                                 "contact@superette-essalam.example"),
            Profile::Jannah => ("Jannah Market", "Jannah Market Ouled Fayet", "Cité AADL 2 000 Logements, Ouled Fayet, Alger",
                                "023 20 40 60", "contact@jannah-market.example"),
            Profile::Phone => ("Phone Store", "Phone Store Alger Centre", "Rue Didouche Mourad, Alger Centre, Alger", "023 50 60 70",
                               "contact@phone-store.example"),
            _ => crate::demo_shops::company(self),
        }
    }
}

const MANAGER_PIN: &str = "2222";
const ADMIN_PIN: &str = "1234";
const DENOMINATIONS: [i64; 9] = [200_000, 100_000, 50_000, 20_000, 10_000, 5_000, 2_000, 1_000, 500];
const FLOAT: i64 = 1_000_000;

// ---------- small deterministic random generator (splitmix64) ----------

pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub(crate) fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub(crate) fn range(&mut self, a: i64, b: i64) -> i64 {
        a + (self.next() % ((b - a + 1).max(1) as u64)) as i64
    }
    pub(crate) fn chance(&mut self, p: f64) -> bool {
        self.f() < p
    }
    pub(crate) fn weighted(&mut self, cum: &[f64]) -> usize {
        let x = self.f() * cum.last().copied().unwrap_or(0.0);
        cum.partition_point(|c| *c <= x).min(cum.len().saturating_sub(1))
    }
}

// ---------- catalogue ----------

#[derive(Clone, Copy, PartialEq)]
enum Q {
    One,
    Bread,
    Pack(f64),
    Milk,
    Kg(f64, f64),
}

#[derive(Clone)]
struct A {
    cat: &'static str,
    brand: &'static str,
    fr: &'static str,
    ar: &'static str,
    tva: i64,
    price: i64,
    margin: i64,
    pop: f64,
    q: Q,
    scale: Option<&'static str>,
    shelf: Option<i64>,
    max: Option<i64>,
    pack: Option<f64>,
    only_store1: bool,
    vars: Option<(&'static str, &'static [(&'static str, &'static str, i64, f64)])>,
}

#[allow(clippy::too_many_arguments)]
fn a(cat: &'static str, brand: &'static str, fr: &'static str, ar: &'static str, tva: i64, price: i64, margin: i64, pop: f64) -> A {
    A { cat, brand, fr, ar, tva, price, margin, pop, q: Q::One, scale: None, shelf: None, max: None, pack: None, only_store1: false, vars: None }
}

impl A {
    fn kg(mut self, scale: &'static str, lo: f64, hi: f64) -> Self {
        self.scale = Some(scale);
        self.q = Q::Kg(lo, hi);
        self
    }
    fn lots(mut self, days: i64) -> Self {
        self.shelf = Some(days);
        self
    }
    fn max(mut self, da: i64) -> Self {
        self.max = Some(da);
        self
    }
    fn pack(mut self, n: f64) -> Self {
        self.pack = Some(n);
        self
    }
    fn q(mut self, q: Q) -> Self {
        self.q = q;
        self
    }
    fn vars(mut self, attr: &'static str, list: &'static [(&'static str, &'static str, i64, f64)]) -> Self {
        self.vars = Some((attr, list));
        self
    }
}

const CATEGORIES: [(&str, &str, &str, &str); 26] = [
    ("epicerie", "", "Épicerie", "بقالة"),
    ("frais", "", "Frais", "طازج"),
    ("boissons", "", "Boissons", "مشروبات"),
    ("fl", "", "Fruits et légumes", "خضر وفواكه"),
    ("hygiene", "", "Hygiène", "نظافة شخصية"),
    ("entretien", "", "Entretien", "مواد التنظيف"),
    ("bebe", "", "Bébé", "رضع"),
    ("surgeles", "", "Surgelés", "مجمدات"),
    ("huile", "epicerie", "Huiles", "زيوت"),
    ("farine", "epicerie", "Farines et semoules", "دقيق وسميد"),
    ("pates", "epicerie", "Pâtes, riz et couscous", "عجائن وأرز وكسكس"),
    ("sucre", "epicerie", "Sucre, confiture et miel", "سكر ومربى وعسل"),
    ("conserves", "epicerie", "Conserves", "مصبرات"),
    ("cafe", "epicerie", "Café et thé", "قهوة وشاي"),
    ("biscuits", "epicerie", "Biscuits et confiserie", "بسكويت وحلويات"),
    ("epices", "epicerie", "Épices et condiments", "توابل"),
    ("laitiers", "frais", "Produits laitiers", "مشتقات الحليب"),
    ("fromages", "frais", "Fromages à la coupe", "أجبان بالتقطيع"),
    ("olives", "frais", "Olives et charcuterie (halal)", "زيتون ولحوم مصبرة (حلال)"),
    ("boulangerie", "frais", "Boulangerie", "مخبزة"),
    ("eaux", "boissons", "Eaux", "مياه"),
    ("sodas", "boissons", "Boissons gazeuses", "مشروبات غازية"),
    ("jus", "boissons", "Jus", "عصائر"),
    ("fruits", "fl", "Fruits", "فواكه"),
    ("legumes", "fl", "Légumes", "خضر"),
    ("secs", "fl", "Fruits secs et dattes", "فواكه جافة وتمور"),
];

// Brand and its maker code in the demo barcodes (613 + maker + item).
const BRANDS: [(&str, u32); 30] = [
    ("Cevital", 1001), ("Afia", 1002), ("La Belle", 1003), ("Safia", 1004), ("Sim", 1005), ("Fakhfakh", 1006),
    ("Amor Benamor", 1007), ("Maïza", 1008), ("Facto", 1009), ("Bimo", 1010), ("Bifa", 1011), ("Hodna", 1012),
    ("Candia", 1013), ("Soummam", 1014), ("Danone Djurdjura", 1015), ("Ramdy", 1016), ("Trèfle", 1017),
    ("Le Berbère", 1018), ("Bellat", 1019), ("Ifri", 1020), ("Saïda", 1021), ("Lalla Khedidja", 1022),
    ("Hamoud Boualem", 1023), ("Rouiba", 1024), ("N'Gaous", 1025), ("Venus", 1026), ("Isis", 1027),
    ("Aigle", 1028), ("Nadhif", 1029), ("Molfix", 1030),
];

const ATTRIBUTES: [(&str, &str); 6] =
    [("Contenance", "السعة"), ("Parfum", "النكهة"), ("Poids", "الوزن"), ("Forme", "الشكل"), ("Type", "النوع"), ("Taille", "المقاس")];

fn catalogue() -> Vec<A> {
    vec![
        // Huiles
        a("huile", "Cevital", "Huile Elio", "زيت إليو", 9, 0, 8, 0.0).max(650)
            .vars("Contenance", &[("1 L", "1 ل", 125, 5.0), ("2 L", "2 ل", 250, 4.0), ("5 L", "5 ل", 650, 2.5)]),
        a("huile", "Afia", "Huile de tournesol Afia 1 L", "زيت عباد الشمس عافية 1 ل", 9, 190, 12, 1.5),
        a("huile", "Cevital", "Huile Fleurial 1 L", "زيت فلوريال 1 ل", 9, 180, 12, 1.2),
        a("huile", "", "Huile d'olive extra vierge 1 L", "زيت زيتون بكر ممتاز 1 ل", 19, 1400, 18, 0.5),
        a("huile", "La Belle", "Margarine La Belle 500 g", "مارغرين لا بال 500 غ", 19, 180, 15, 1.2),
        // Farines et semoules
        a("farine", "Safia", "Semoule moyenne Safia 25 kg", "سميد متوسط صافية 25 كغ", 9, 1000, 6, 0.4).max(1000),
        a("farine", "Sim", "Semoule fine Sim 1 kg", "سميد رقيق سيم 1 كغ", 9, 75, 12, 2.5),
        a("farine", "Safia", "Semoule extra Safia 10 kg", "سميد ممتاز صافية 10 كغ", 9, 480, 8, 0.5),
        a("farine", "Sim", "Farine Sim 1 kg", "فرينة سيم 1 كغ", 9, 65, 10, 2.0),
        a("farine", "Fakhfakh", "Farine pâtissière Fakhfakh 1 kg", "فرينة الحلويات فخفاخ 1 كغ", 19, 120, 15, 0.7),
        a("farine", "", "Levure boulangère 125 g", "خميرة الخبز 125 غ", 19, 60, 20, 0.8),
        // Pâtes, riz et couscous
        a("pates", "Sim", "Spaghetti Sim 500 g", "سباغيتي سيم 500 غ", 9, 90, 15, 2.5),
        a("pates", "Amor Benamor", "Pâtes Amor Benamor 500 g", "عجائن عمر بن عمر 500 غ", 9, 0, 15, 0.0)
            .vars("Forme", &[("Coudes", "مرفقات", 95, 1.8), ("Torsades", "لولبية", 95, 1.2), ("Vermicelle", "شعيرية", 90, 1.8)]),
        a("pates", "Amor Benamor", "Couscous moyen Amor Benamor 1 kg", "كسكس متوسط عمر بن عمر 1 كغ", 9, 170, 14, 1.8),
        a("pates", "", "Riz basmati 1 kg", "أرز بسمتي 1 كغ", 19, 380, 15, 1.0),
        a("pates", "", "Riz rond 1 kg", "أرز مستدير 1 كغ", 19, 220, 15, 1.0),
        a("pates", "", "Lentilles 1 kg", "عدس 1 كغ", 9, 300, 15, 1.0),
        a("pates", "", "Pois chiches secs 1 kg", "حمص جاف 1 كغ", 9, 350, 15, 0.8),
        a("pates", "", "Haricots blancs secs 1 kg", "فاصوليا بيضاء جافة 1 كغ", 9, 330, 15, 0.7),
        a("pates", "", "Frik 500 g", "فريك 500 غ", 9, 250, 18, 0.6),
        // Sucre, confiture et miel
        a("sucre", "Cevital", "Sucre blanc Skor 1 kg", "سكر أبيض سكور 1 كغ", 9, 95, 8, 5.0).max(95),
        a("sucre", "Cevital", "Sucre en morceaux Skor 1 kg", "سكر قطع سكور 1 كغ", 19, 160, 12, 0.5),
        a("sucre", "Maïza", "Confiture Maïza 450 g", "مربى مايزة 450 غ", 19, 0, 18, 0.0)
            .vars("Parfum", &[("Fraise", "فراولة", 220, 1.0), ("Abricot", "مشمش", 220, 1.0), ("Figue", "تين", 240, 0.5)]),
        a("sucre", "", "Miel de montagne 500 g", "عسل جبلي 500 غ", 19, 1600, 20, 0.2),
        a("sucre", "", "Pâte à tartiner chocolat 400 g", "شوكولاتة للدهن 400 غ", 19, 450, 18, 0.6),
        // Conserves
        a("conserves", "Amor Benamor", "Double concentré de tomate Amor Benamor", "طماطم مركزة مضاعفة عمر بن عمر", 19, 0, 15, 0.0)
            .vars("Poids", &[("400 g", "400 غ", 180, 3.0), ("800 g", "800 غ", 320, 1.0)]),
        a("conserves", "", "Thon à l'huile 160 g", "تونة بالزيت 160 غ", 19, 250, 15, 1.5),
        a("conserves", "", "Sardines à l'huile 125 g", "سردين بالزيت 125 غ", 19, 150, 18, 0.9),
        a("conserves", "", "Pois chiches en conserve 400 g", "حمص معلب 400 غ", 19, 140, 18, 0.7),
        a("conserves", "", "Petits pois en conserve 400 g", "جلبانة معلبة 400 غ", 19, 150, 18, 0.6),
        a("conserves", "", "Champignons de Paris 400 g", "فطر معلب 400 غ", 19, 200, 18, 0.4),
        a("conserves", "", "Maïs doux 340 g", "ذرة حلوة 340 غ", 19, 190, 18, 0.4),
        a("conserves", "", "Lait concentré sucré 397 g", "حليب مركز محلى 397 غ", 19, 280, 15, 0.5),
        // Café et thé
        a("cafe", "Facto", "Café moulu Facto", "قهوة مطحونة فاكتو", 19, 0, 14, 0.0)
            .vars("Poids", &[("250 g", "250 غ", 380, 3.0), ("500 g", "500 غ", 740, 1.0)]),
        a("cafe", "Facto", "Café en grains Facto 1 kg", "بن حبوب فاكتو 1 كغ", 19, 1500, 15, 0.3),
        a("cafe", "", "Café soluble 100 g", "قهوة سريعة الذوبان 100 غ", 19, 480, 18, 0.4),
        a("cafe", "", "Thé vert de Chine 250 g", "شاي أخضر صيني 250 غ", 19, 250, 18, 1.4),
        a("cafe", "", "Thé noir en sachets x25", "شاي أسود أكياس ×25", 19, 180, 18, 0.7),
        a("cafe", "", "Infusion verveine x20", "لويزة أكياس ×20", 19, 150, 20, 0.3),
        // Biscuits et confiserie
        a("biscuits", "Bimo", "Biscuits Bimo Choco 100 g", "بسكويت بيمو شوكو 100 غ", 19, 40, 20, 3.5),
        a("biscuits", "Bimo", "Gaufrettes Bimo vanille", "رقائق بيمو بالفانيلا", 19, 50, 20, 2.0),
        a("biscuits", "Bifa", "Galettes Bifa 250 g", "غاليط بيفا 250 غ", 19, 120, 18, 1.4),
        a("biscuits", "Bifa", "Cake Bifa fourré fraise", "كيك بيفا بالفراولة", 19, 30, 22, 2.5),
        a("biscuits", "", "Chips salées 100 g", "شيبس مملح 100 غ", 19, 80, 22, 2.2),
        a("biscuits", "", "Chocolat au lait 100 g", "شوكولاتة بالحليب 100 غ", 19, 180, 20, 1.0),
        a("biscuits", "", "Bonbons à la menthe 200 g", "حلوى بالنعناع 200 غ", 19, 150, 25, 0.5),
        // Épices et condiments
        a("epices", "", "Harissa 135 g", "هريسة 135 غ", 19, 90, 20, 1.0),
        a("epices", "", "Sel fin iodé 1 kg", "ملح ناعم مدعم باليود 1 كغ", 9, 40, 20, 1.3),
        a("epices", "", "Poivre noir moulu 50 g", "فلفل أسود مطحون 50 غ", 19, 120, 25, 0.6),
        a("epices", "", "Cumin moulu 50 g", "كمون مطحون 50 غ", 19, 110, 25, 0.6),
        a("epices", "", "Ras el hanout 50 g", "رأس الحانوت 50 غ", 19, 130, 25, 0.4),
        a("epices", "", "Paprika 50 g", "تحميرة 50 غ", 19, 100, 25, 0.5),
        a("epices", "", "Vinaigre d'alcool 1 L", "خل 1 ل", 19, 90, 20, 0.5),
        a("epices", "", "Mayonnaise 250 g", "مايونيز 250 غ", 19, 200, 18, 0.9),
        // Produits laitiers
        a("laitiers", "Hodna", "Lait pasteurisé en sachet 1 L", "حليب مبستر في كيس 1 ل", 0, 25, 8, 10.0).max(25).q(Q::Milk),
        a("laitiers", "Candia", "Lait UHT Candia 1 L", "حليب معقم كانديا 1 ل", 9, 0, 12, 0.0)
            .vars("Type", &[("Entier", "كامل الدسم", 150, 1.5), ("Demi-écrémé", "نصف دسم", 145, 1.2)]).pack(6.0),
        a("laitiers", "Hodna", "Lben Hodna 1 L", "لبن الحضنة 1 ل", 9, 90, 12, 3.5).lots(10),
        a("laitiers", "Hodna", "Raïb Hodna 1 L", "رايب الحضنة 1 ل", 9, 100, 12, 1.8).lots(10),
        a("laitiers", "Soummam", "Yaourt aromatisé Soummam 110 g", "ياغورت معطر الصومام 110 غ", 19, 0, 22, 0.0)
            .vars("Parfum", &[("Fraise", "فراولة", 25, 2.5), ("Vanille", "فانيلا", 25, 2.5), ("Banane", "موز", 25, 1.5), ("Pêche", "خوخ", 25, 1.0)])
            .lots(21).pack(8.0).q(Q::Pack(8.0)),
        a("laitiers", "Danone Djurdjura", "Yaourt nature Danone 110 g", "ياغورت طبيعي دانون 110 غ", 19, 30, 22, 2.5).lots(21).q(Q::Pack(8.0)),
        a("laitiers", "Danone Djurdjura", "Danette chocolat 100 g", "دانيت شوكولاتة 100 غ", 19, 55, 22, 1.2).lots(30),
        a("laitiers", "Ramdy", "Petit-suisse Ramdy x6", "بوتي سويس رامدي ×6", 19, 120, 20, 1.0).lots(25),
        a("laitiers", "Soummam", "Crème fraîche Soummam 20 cl", "قشدة طازجة الصومام 20 سل", 19, 120, 18, 0.5).lots(20),
        a("laitiers", "Le Berbère", "Fromage fondu en portions Le Berbère x16", "جبن مثلثات لوبيربير ×16", 19, 220, 18, 1.8).lots(120),
        a("laitiers", "Trèfle", "Fromage fondu Trèfle x8", "جبن مثلثات تريفل ×8", 19, 130, 18, 1.3).lots(120),
        a("laitiers", "Le Berbère", "Camembert Le Berbère 250 g", "كامومبير لوبيربير 250 غ", 19, 350, 18, 0.7).lots(40),
        a("laitiers", "", "Beurre doux 250 g", "زبدة 250 غ", 19, 450, 15, 0.5),
        a("laitiers", "Trèfle", "Lait en poudre Trèfle 500 g", "حليب بودرة تريفل 500 غ", 9, 600, 12, 0.5),
        // Fromages à la coupe, olives et charcuterie (at the scale)
        a("fromages", "", "Fromage rouge Edam à la coupe", "جبن أحمر إيدام بالتقطيع", 19, 1800, 20, 1.2).kg("00101", 0.1, 0.5),
        a("fromages", "", "Gouda à la coupe", "جبن غودا بالتقطيع", 19, 2200, 20, 0.7).kg("00102", 0.1, 0.4),
        a("fromages", "", "Mozzarella à la coupe", "موزاريلا بالتقطيع", 19, 1600, 20, 0.5).kg("00103", 0.1, 0.4),
        a("olives", "", "Olives vertes", "زيتون أخضر", 19, 600, 25, 1.5).kg("00201", 0.15, 0.75),
        a("olives", "", "Olives noires", "زيتون أسود", 19, 700, 25, 1.0).kg("00202", 0.15, 0.6),
        a("olives", "Bellat", "Cachir poulet Bellat à la coupe", "كاشير دجاج بلاط بالتقطيع", 19, 900, 22, 1.3).kg("00203", 0.1, 0.5),
        a("olives", "Bellat", "Cachir bœuf Bellat à la coupe", "كاشير لحم بقر بلاط بالتقطيع", 19, 1200, 22, 0.8).kg("00204", 0.1, 0.4),
        a("olives", "Bellat", "Cachir poulet Bellat 400 g", "كاشير دجاج بلاط 400 غ", 19, 280, 18, 1.2).lots(30),
        // Boulangerie
        a("boulangerie", "", "Pain baguette", "خبز باقيت", 0, 10, 10, 14.0).max(10).q(Q::Bread),
        a("boulangerie", "", "Pain amélioré", "خبز محسن", 0, 20, 15, 4.0).q(Q::Bread),
        a("boulangerie", "", "Pain de mie 400 g", "خبز الطوست 400 غ", 19, 150, 20, 0.8),
        a("boulangerie", "", "Croissant", "كرواسون", 19, 40, 25, 2.5),
        a("boulangerie", "", "Msemen", "مسمن", 19, 50, 25, 1.5),
        a("boulangerie", "", "Kesra", "كسرة", 0, 60, 20, 1.2),
        // Eaux
        a("eaux", "Ifri", "Eau minérale Ifri 1,5 L", "مياه معدنية إفري 1.5 ل", 19, 40, 22, 7.0).pack(6.0).q(Q::Pack(6.0)),
        a("eaux", "Saïda", "Eau minérale Saïda 1,5 L", "مياه معدنية سعيدة 1.5 ل", 19, 35, 22, 4.5).pack(6.0).q(Q::Pack(6.0)),
        a("eaux", "Lalla Khedidja", "Eau de source Lalla Khedidja 0,5 L", "مياه لالة خديجة 0.5 ل", 19, 25, 25, 2.5).pack(12.0),
        a("eaux", "Ifri", "Eau gazeuse Ifri 1 L", "مياه غازية إفري 1 ل", 19, 60, 22, 0.8),
        // Boissons gazeuses
        a("sodas", "Hamoud Boualem", "Hamoud Boualem 2 L", "حمود بوعلام 2 ل", 19, 0, 22, 0.0)
            .vars("Parfum", &[("Selecto", "سيليكتو", 150, 3.5), ("Limonade", "ليموناضة", 130, 1.8), ("Orange", "برتقال", 130, 1.2)])
            .pack(6.0),
        a("sodas", "Hamoud Boualem", "Selecto canette 33 cl", "سيليكتو علبة 33 سل", 19, 60, 25, 2.5).pack(24.0),
        // Jus
        a("jus", "Rouiba", "Jus Rouiba 1 L", "عصير رويبة 1 ل", 19, 0, 20, 0.0)
            .vars("Parfum", &[("Orange", "برتقال", 180, 2.0), ("Cocktail", "كوكتيل", 180, 1.6), ("Ananas", "أناناس", 190, 0.9)]).pack(6.0),
        a("jus", "N'Gaous", "Nectar N'Gaous 1 L", "عصير نقاوس 1 ل", 19, 0, 20, 0.0)
            .vars("Parfum", &[("Abricot", "مشمش", 160, 1.3), ("Orange", "برتقال", 160, 1.0)]),
        a("jus", "Rouiba", "Jus Rouiba 20 cl", "عصير رويبة 20 سل", 19, 40, 22, 2.5),
        // Fruits, légumes, fruits secs (at the scale)
        a("fruits", "", "Bananes", "موز", 0, 380, 20, 2.0).kg("00301", 0.5, 2.0),
        a("fruits", "", "Pommes", "تفاح", 0, 450, 20, 1.5).kg("00302", 0.5, 2.0),
        a("fruits", "", "Oranges", "برتقال", 0, 250, 22, 2.0).kg("00303", 1.0, 3.0),
        a("fruits", "", "Clémentines", "مندرين", 0, 300, 22, 1.5).kg("00304", 0.5, 2.0),
        a("legumes", "", "Tomates", "طماطم", 0, 120, 25, 3.5).kg("00401", 0.5, 3.0),
        a("legumes", "", "Pommes de terre", "بطاطا", 0, 80, 25, 4.0).kg("00402", 1.0, 5.0),
        a("legumes", "", "Oignons", "بصل", 0, 70, 25, 3.0).kg("00403", 0.5, 3.0),
        a("legumes", "", "Carottes", "جزر", 0, 90, 25, 2.0).kg("00404", 0.5, 2.0),
        a("legumes", "", "Courgettes", "كوسة", 0, 150, 25, 1.5).kg("00405", 0.5, 1.5),
        a("legumes", "", "Poivrons verts", "فلفل أخضر", 0, 180, 25, 1.2).kg("00406", 0.25, 1.0),
        a("legumes", "", "Ail 250 g", "ثوم 250 غ", 0, 200, 25, 0.6),
        a("legumes", "", "Persil (botte)", "معدنوس (حزمة)", 0, 30, 30, 1.8),
        a("secs", "", "Dattes Deglet Nour", "تمر دقلة نور", 9, 900, 20, 1.2).kg("00501", 0.25, 1.0),
        a("secs", "", "Amandes", "لوز", 19, 2400, 20, 0.3).kg("00502", 0.1, 0.5),
        a("secs", "", "Cacahuètes grillées", "فول سوداني محمص", 19, 600, 25, 0.6).kg("00503", 0.1, 0.5),
        a("secs", "", "Raisins secs", "زبيب", 19, 1200, 22, 0.3).kg("00504", 0.1, 0.4),
        // Hygiène
        a("hygiene", "Venus", "Savon Venus 125 g", "صابون فينوس 125 غ", 19, 90, 25, 1.3),
        a("hygiene", "Venus", "Shampooing Venus 400 ml", "شامبو فينوس 400 مل", 19, 0, 22, 0.0)
            .vars("Type", &[("Cheveux normaux", "شعر عادي", 350, 0.6), ("Antipelliculaire", "ضد القشرة", 380, 0.5)]),
        a("hygiene", "", "Dentifrice 75 ml", "معجون أسنان 75 مل", 19, 180, 25, 0.9),
        a("hygiene", "", "Brosse à dents", "فرشاة أسنان", 19, 120, 30, 0.4),
        a("hygiene", "", "Papier toilette x6", "ورق المرحاض ×6", 19, 300, 20, 1.1),
        a("hygiene", "", "Mouchoirs en papier x10", "مناديل ورقية ×10", 19, 120, 25, 0.9),
        a("hygiene", "", "Serviettes hygiéniques x10", "فوط صحية ×10", 19, 250, 22, 0.5),
        a("hygiene", "Venus", "Déodorant Venus 150 ml", "مزيل العرق فينوس 150 مل", 19, 350, 25, 0.4),
        a("hygiene", "", "Rasoirs jetables x5", "شفرات حلاقة ×5", 19, 200, 25, 0.3),
        // Entretien
        a("entretien", "Isis", "Lessive en poudre Isis", "مسحوق الغسيل إيزيس", 19, 0, 18, 0.0)
            .vars("Poids", &[("500 g", "500 غ", 180, 0.8), ("1 kg", "1 كغ", 320, 0.7)]),
        a("entretien", "Aigle", "Lessive main Aigle 500 g", "مسحوق الغسيل اليدوي إيغل 500 غ", 19, 160, 18, 0.7),
        a("entretien", "Nadhif", "Eau de javel Nadhif 1 L", "ماء جافيل نظيف 1 ل", 19, 70, 25, 1.8),
        a("entretien", "Nadhif", "Liquide vaisselle Nadhif 1 L", "سائل غسيل الأواني نظيف 1 ل", 19, 180, 22, 1.3),
        a("entretien", "", "Nettoyant sol 1 L", "منظف الأرضيات 1 ل", 19, 200, 22, 0.7),
        a("entretien", "", "Éponges x3", "إسفنج ×3", 19, 80, 30, 0.5),
        a("entretien", "", "Sacs poubelle x20", "أكياس القمامة ×20", 19, 150, 25, 0.7),
        a("entretien", "", "Insecticide 300 ml", "مبيد الحشرات 300 مل", 19, 450, 22, 0.3),
        // Bébé
        a("bebe", "Molfix", "Couches Molfix", "حفاضات مولفيكس", 19, 0, 15, 0.0)
            .vars("Taille", &[("Taille 3", "مقاس 3", 1350, 0.4), ("Taille 4", "مقاس 4", 1450, 0.4), ("Taille 5", "مقاس 5", 1550, 0.3)]),
        a("bebe", "", "Lait infantile 1er âge 400 g", "حليب الرضع المرحلة الأولى 400 غ", 9, 950, 10, 0.3).lots(365),
        a("bebe", "", "Céréales bébé 250 g", "سيريال الرضع 250 غ", 19, 450, 15, 0.3),
        a("bebe", "", "Lingettes bébé x72", "مناديل مبللة للرضع ×72", 19, 250, 25, 0.5),
        // Surgelés
        a("surgeles", "", "Frites surgelées 1 kg", "بطاطا مقلية مجمدة 1 كغ", 19, 350, 20, 0.5),
        a("surgeles", "", "Petits pois surgelés 1 kg", "جلبانة مجمدة 1 كغ", 19, 320, 20, 0.3),
        a("surgeles", "", "Cornet glacé vanille", "مثلجات كورني فانيلا", 19, 80, 30, 0.6),
        a("surgeles", "", "Cuisses de poulet surgelées 1 kg", "أفخاذ دجاج مجمدة 1 كغ", 19, 550, 15, 0.5),
        a("surgeles", "", "Feuilles de dioul 500 g", "ديول 500 غ", 19, 200, 20, 0.5),
    ]
    .into_iter()
    .map(|mut x| {
        if x.fr.starts_with("Crème fraîche") {
            x.only_store1 = true;
        }
        x
    })
    .collect()
}

// Suppliers: name, contact, wilaya, payment days, opening balance (DA).
const SUPPLIERS: [(&str, &str, &str, i64, i64); 9] = [
    ("Cevital Agro-Industrie, dépôt Rouiba", "M. Ouali (commercial)", "Alger", 30, 0),
    ("Frais Distribution Djurdjura", "M. Hamani", "Boumerdès", 15, 0),
    ("Laiterie Hodna, dépôt Alger", "M. Brahimi", "Alger", 0, 0),
    ("Boulangerie El Baraka", "Ammi Salah", "Alger", 0, 0),
    ("Boissons Distribution Ifri-Rouiba", "M. Saadi", "Blida", 21, 0),
    ("Ets Benali, grossiste épicerie", "Hadj Benali", "Alger", 15, 45_000),
    ("Hygiène Plus Distribution", "Mme Kaci", "Alger", 30, 0),
    ("Mandataire Hamid, marché de gros Eucalyptus", "Hamid", "Alger", 0, 0),
    ("Bellat Distribution (charcuterie halal)", "M. Toumi", "Alger", 15, 0),
];

fn supplier_of(x: &A) -> usize {
    match x.brand {
        "Cevital" | "Afia" | "La Belle" => 0,
        "Hodna" | "Candia" => 2,
        "Soummam" | "Danone Djurdjura" | "Ramdy" | "Trèfle" | "Le Berbère" => 1,
        "Bellat" => 8,
        _ => match x.cat {
            "boulangerie" => 3,
            "eaux" | "sodas" | "jus" => 4,
            "fruits" | "legumes" => 7,
            "fromages" | "olives" => 8,
            "hygiene" | "entretien" | "bebe" => 6,
            "laitiers" => 1,
            _ => 5,
        },
    }
}

// Delivery days (chrono: Monday = 0 … Sunday = 6). Algeria: the week-end is Friday and Saturday.
fn delivers(supplier: usize, d: NaiveDate) -> bool {
    let w = d.weekday();
    match supplier {
        0 => w == Weekday::Sun,
        1 => matches!(w, Weekday::Sun | Weekday::Tue | Weekday::Thu),
        2 | 7 => w != Weekday::Fri,
        3 => true,
        4 => matches!(w, Weekday::Sun | Weekday::Wed),
        5 => w == Weekday::Sat,
        6 => w == Weekday::Mon,
        _ => matches!(w, Weekday::Mon | Weekday::Thu),
    }
}

fn days_to_next_delivery(supplier: usize, d: NaiveDate) -> i64 {
    (1..=7).find(|n| delivers(supplier, d + Duration::days(*n))).unwrap_or(7)
}

const PEOPLE: [&str; 35] = [
    "Mohamed Benali", "Fatima Zohra Belaid", "Ahmed Khelifi", "Khadidja Ait Ahmed", "Yacine Boukhari", "Nour El Houda Saadi",
    "Rachid Hamdi", "Souad Mebarki", "Hichem Larbi", "Amel Bensalem", "Sofiane Djebbar", "Meriem Ouali", "Bilal Taleb",
    "Lynda Ferhat", "Abdelkader Zitouni", "Samia Benyahia", "Walid Cherifi", "Imane Rahmani", "Mustapha Kaci", "Houria Bouzid",
    "Redouane Slimani", "Naima Guerroudj", "Farid Mokrani", "Zineb Amrani", "Djamel Brahimi", "Asma Belhadj", "Omar Toumi",
    "Hayat Boumediene", "Nassim Chaouch", "Wafa Hadjadj", "Lamine Bouchareb", "Dalila Khaldi", "Kamel Saidi", "Sarah Benmoussa",
    "Hadj Ali Boudjemaa",
];

// ---------- clock ----------

struct ClockGuard;

impl Drop for ClockGuard {
    fn drop(&mut self) {
        db::set_clock(None);
    }
}

// The shop's monthly charges (DA): rent, salaries, telecom, transport, every two months electricity, every
// quarter water. The last electricity bill before today is left to pay.
pub(crate) fn monthly_expenses(conn: &Connection, ctx: &Ctx, day: NaiveDate, today: NaiveDate, rent: i64, salaries: i64) -> Result<()> {
    let add = |category: &str, label: String, da: i64, source: &str| {
        call(conn, ctx, "expense_add", json!({ "expense": {
            "date": day.format("%Y-%m-%d").to_string(), "category": category, "label": label,
            "amount": da * 100, "source": source } }))
    };
    let month = day.format("%m/%Y").to_string();
    match day.day() {
        1 => {
            add("rent", format!("Loyer {month}"), rent, "bank")?;
            add("telecom", format!("Internet et téléphone {month}"), 4_500, "bank")?;
        }
        5 => {
            add("salaries", format!("Salaires {month}"), salaries, "safe")?;
        }
        15 => {
            add("transport", format!("Carburant et livraisons {month}"), 18_000 + (day.month() as i64 % 3) * 2_500, "safe")?;
            if day.month() % 2 == 0 {
                let unpaid = today - day < Duration::days(45);
                add("electricity", format!("Sonelgaz {month}"), 38_000 + (day.month() as i64 % 4) * 4_000, if unpaid { "unpaid" } else { "bank" })?;
            }
            if day.month() % 3 == 0 {
                add("water", format!("Seaal {month}"), 6_500, "bank")?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn at(d: NaiveDate, secs: i64) -> NaiveDateTime {
    d.and_hms_opt(0, 0, 0).unwrap_or_default() + Duration::seconds(secs)
}

pub(crate) fn hm(h: i64, m: i64) -> i64 {
    h * 3600 + m * 60
}

// ---------- module calls ----------

type Dispatch = fn(&Connection, &Ctx, &str, &Value) -> Option<Result<Value>>;

const MODULES: [Dispatch; 10] = [
    catalog::dispatch, till::dispatch, crate::stock::dispatch, crate::shop::dispatch, crate::purchase::dispatch,
    crate::reports::dispatch, crate::customer::dispatch, crate::sheet::dispatch, crate::sav::dispatch,
    crate::reservation::dispatch,
];

// The same commands as the screens, with the user's own rights.
pub(crate) fn call(conn: &Connection, ctx: &Ctx, cmd: &str, args: Value) -> Result<Value> {
    for m in MODULES {
        if let Some(r) = m(conn, ctx, cmd, &args) {
            return r.map_err(|e| Error::User(format!("{cmd}: {e}")));
        }
    }
    user_err(format!("unknown_command {cmd}"))
}

pub(crate) fn approval(conn: &Connection, ctx: &Ctx, action: &str, pin: &str) -> Result<Value> {
    let v = auth::approve(conn, ctx, action, pin)?;
    Ok(v["approval"].clone())
}

pub(crate) fn ids(conn: &Connection, sql: &str, p: impl rusqlite::Params) -> Result<Vec<i64>> {
    Ok(conn.prepare_cached(sql)?.query_map(p, |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

// stock::qty_in_store, with the statement kept prepared: it runs before every line of every ticket.
pub(crate) fn qty_in_store(conn: &Connection, product_id: i64, store_id: i64) -> Result<f64> {
    Ok(conn
        .prepare_cached(
            "SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q JOIN location l ON l.id = q.location_id
             WHERE q.product_id = ?1 AND l.store_id = ?2 AND l.kind = 'internal'",
        )?
        .query_row(params![product_id, store_id], |r| r.get(0))?)
}

pub(crate) fn count(conn: &Connection, sql: &str) -> Result<i64> {
    Ok(conn.query_row(sql, [], |r| r.get(0))?)
}

pub(crate) fn counts_for(amount: i64) -> Vec<Value> {
    let mut left = amount.max(0);
    let mut out = vec![];
    for d in DENOMINATIONS {
        let n = left / d;
        if n > 0 {
            out.push(json!({ "denomination": d, "count": n }));
            left -= n * d;
        }
    }
    out
}

pub(crate) fn round_to(v: i64, step: i64) -> i64 {
    (v + step / 2).div_euclid(step) * step
}

// ---------- summary ----------

#[derive(Debug, Default)]
pub struct Summary {
    pub from: String,
    pub to: String,
    pub stores: i64,
    pub registers: i64,
    pub users: i64,
    pub categories: i64,
    pub brands: i64,
    pub templates: i64,
    pub products: i64,
    pub weighed: i64,
    pub suppliers: i64,
    pub receipts: i64,
    pub purchase_orders: i64,
    pub supplier_payments: i64,
    pub supplier_debt: i64,
    pub customers: i64,
    pub customer_debt: i64,
    pub promotions: i64,
    pub sales: i64,
    pub refunds: i64,
    pub sales_total: i64,
    pub sessions: i64,
    pub z_reports: i64,
    pub open_sessions: i64,
    pub held_tickets: i64,
    pub stock_moves: i64,
    pub accounts: Vec<String>,
    pub scale_labels: Vec<String>,
    // Extra lines of a profile (serial articles of the phone shop).
    pub notes: Vec<String>,
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let da = |c: i64| format!("{} DA", c / 100);
        writeln!(f, "Période            {} → {}", self.from, self.to)?;
        writeln!(f, "Magasins / caisses {} / {}   utilisateurs {}", self.stores, self.registers, self.users)?;
        writeln!(f, "Catalogue          {} catégories, {} marques, {} fiches, {} articles ({} à la balance)",
                 self.categories, self.brands, self.templates, self.products, self.weighed)?;
        writeln!(f, "Achats             {} fournisseurs, {} réceptions, {} commandes, {} paiements, dette {}",
                 self.suppliers, self.receipts, self.purchase_orders, self.supplier_payments, da(self.supplier_debt))?;
        writeln!(f, "Clients            {} clients, crédit dû {}, {} promotions", self.customers, da(self.customer_debt), self.promotions)?;
        writeln!(f, "Ventes             {} tickets, {} remboursements, CA {}", self.sales, self.refunds, da(self.sales_total))?;
        writeln!(f, "Caisse             {} sessions, {} rapports Z, {} ouverte(s), {} ticket(s) en attente",
                 self.sessions, self.z_reports, self.open_sessions, self.held_tickets)?;
        writeln!(f, "Stock              {} mouvements", self.stock_moves)?;
        for n in &self.notes {
            writeln!(f, "{n}")?;
        }
        writeln!(f, "Comptes (démo locale uniquement) :")?;
        for a in &self.accounts {
            writeln!(f, "  {a}")?;
        }
        if !self.scale_labels.is_empty() {
            writeln!(f, "Étiquettes balance à scanner :")?;
        }
        for l in &self.scale_labels {
            writeln!(f, "  {l}")?;
        }
        Ok(())
    }
}

pub(crate) fn summary(conn: &Connection, from: NaiveDate, to: NaiveDate, accounts: Vec<String>, scale_labels: Vec<String>) -> Result<Summary> {
    Ok(Summary {
        from: from.to_string(),
        to: to.to_string(),
        stores: count(conn, "SELECT COUNT(*) FROM store")?,
        registers: count(conn, "SELECT COUNT(*) FROM register")?,
        users: count(conn, "SELECT COUNT(*) FROM app_user")?,
        categories: count(conn, "SELECT COUNT(*) FROM category")?,
        brands: count(conn, "SELECT COUNT(*) FROM brand")?,
        templates: count(conn, "SELECT COUNT(*) FROM product_template")?,
        products: count(conn, "SELECT COUNT(*) FROM product")?,
        weighed: count(conn, "SELECT COUNT(*) FROM product WHERE scale_code IS NOT NULL")?,
        suppliers: count(conn, "SELECT COUNT(*) FROM supplier")?,
        receipts: count(conn, "SELECT COUNT(*) FROM receipt WHERE state = 'done'")?,
        purchase_orders: count(conn, "SELECT COUNT(*) FROM purchase_order")?,
        supplier_payments: count(conn, "SELECT COUNT(*) FROM supplier_payment")?,
        supplier_debt: crate::purchase::supplier_payables_total(conn)?,
        customers: count(conn, "SELECT COUNT(*) FROM customer")?,
        customer_debt: crate::customer::customer_receivables_total(conn)?,
        promotions: count(conn, "SELECT COUNT(*) FROM promotion")?,
        sales: count(conn, "SELECT COUNT(*) FROM sale WHERE kind = 'sale'")?,
        refunds: count(conn, "SELECT COUNT(*) FROM sale WHERE kind = 'refund'")?,
        sales_total: count(conn, "SELECT COALESCE(SUM(total), 0) FROM sale")?,
        sessions: count(conn, "SELECT COUNT(*) FROM cash_session")?,
        z_reports: count(conn, "SELECT COUNT(*) FROM z_report")?,
        open_sessions: count(conn, "SELECT COUNT(*) FROM cash_session WHERE state = 'open'")?,
        held_tickets: count(conn, "SELECT COUNT(*) FROM held_ticket")?,
        stock_moves: count(conn, "SELECT COUNT(*) FROM stock_move")?,
        accounts,
        scale_labels,
        notes: vec![],
    })
}

// ---------- entry points ----------

/// Builds the demo on an empty, freshly migrated database: company, users, catalogue, `months` of activity up to now.
pub fn build(conn: &Connection, months: u32, seed: u64) -> Result<Summary> {
    build_from(conn, Profile::Essalam, None, months, seed)
}

/// Same, for a profile, from a given first day (the day the shop started with the software) up to now.
pub fn build_from(conn: &Connection, profile: Profile, from: Option<NaiveDate>, months: u32, seed: u64) -> Result<Summary> {
    build_until(conn, profile, from, months, seed, db::local_now())
}

/// Same, up to the given moment instead of now: the same moment and seed always give the same shop.
pub fn build_until(conn: &Connection, profile: Profile, from: Option<NaiveDate>, months: u32, seed: u64, now: NaiveDateTime) -> Result<Summary> {
    if count(conn, "SELECT COUNT(*) FROM app_user")? > 0 {
        return user_err("demo_needs_empty_db");
    }
    let today = now.date();
    let start = from.filter(|d| *d < today && (today - *d).num_days() <= 800).unwrap_or_else(|| start_day(today, months));
    let _clock = ClockGuard;
    db::set_clock(Some(at(start - Duration::days(1), hm(7, 0))));
    let (company, store, ..) = profile.company();
    let out = auth::setup(conn, &SetupInput {
        company_name: company.into(),
        store_name: store.into(),
        admin_name: "Mourad Haddad".into(),
        login: "admin".into(),
        password: "demo1234".into(),
        pin: ADMIN_PIN.into(),
    })?;
    let admin = auth::session(conn, out["token"].as_str().unwrap_or_default())?;
    fill(conn, admin, profile, now, start, seed, true)
}

/// First run with the demo option: the company, the first store and the admin were just created by setup.
pub fn fill_after_setup(conn: &Connection, token: &str, months: u32, seed: u64) -> Result<Summary> {
    fill_profile_after_setup(conn, token, Profile::Essalam, months, seed)
}

/// Same, with the example shop of the trade chosen on the setup screen (business.rs).
pub fn fill_profile_after_setup(conn: &Connection, token: &str, profile: Profile, months: u32, seed: u64) -> Result<Summary> {
    if count(conn, "SELECT COUNT(*) FROM product_template")? > 0 || count(conn, "SELECT COUNT(*) FROM sale")? > 0 {
        return user_err("demo_needs_empty_db");
    }
    // The session is read before the clock moves, so the admin stays signed in after the demo.
    let admin = auth::session(conn, token)?;
    let now = db::local_now();
    let start = start_day(now.date(), months);
    let _clock = ClockGuard;
    db::set_clock(Some(at(start - Duration::days(1), hm(7, 0))));
    fill(conn, admin, profile, now, start, seed, false)
}

fn start_day(today: NaiveDate, months: u32) -> NaiveDate {
    today.checked_sub_months(Months::new(months.clamp(1, 24))).unwrap_or(today - Duration::days(30))
}

fn fill(conn: &Connection, admin: Ctx, profile: Profile, now: NaiveDateTime, start: NaiveDate, seed: u64, fresh: bool) -> Result<Summary> {
    // Keep the cached statements: by default SQLite re-plans a statement each time a bound value changes (STAT4),
    // and the sale path runs more distinct statements than the default cache of 16 keeps.
    // A brand-new database filled in one go: no wait for the disk on each of the thousands of tickets.
    let qpsg = conn.db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG)?;
    let sync: i64 = conn.query_row("PRAGMA synchronous", [], |r| r.get(0))?;
    conn.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG, true)?;
    conn.execute_batch("PRAGMA synchronous = OFF;")?;
    conn.set_prepared_statement_cache_capacity(256);
    let out = if profile == Profile::Phone {
        crate::demo_phone::fill_days(conn, admin, now, start, seed)
    } else if crate::demo_shops::is_shop(profile) {
        crate::demo_shops::fill_days(conn, admin, profile, now, start, seed)
    } else {
        fill_days(conn, admin, profile, now, start, seed, fresh)
    };
    conn.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG, qpsg)?;
    conn.execute_batch(&format!("PRAGMA synchronous = {sync};"))?;
    out
}

fn fill_days(conn: &Connection, admin: Ctx, profile: Profile, now: NaiveDateTime, start: NaiveDate, seed: u64, fresh: bool) -> Result<Summary> {
    let today = now.date();
    let mut d = Demo::setup(conn, admin, profile, today, start, seed, fresh)?;
    let mut day = start - Duration::days(1);
    d.deliveries(day, true)?;
    d.print_labels(day, false)?;
    day = start;
    while day < today {
        d.run_day(day, None)?;
        day += Duration::days(1);
    }
    d.run_day(today, Some(now))?;
    db::set_clock(None);
    let accounts = d.accounts.clone();
    let labels = d.scale_labels()?;
    summary(conn, start, today, accounts, labels)
}

// ---------- the builder ----------

struct Item {
    pid: i64,
    name: String,
    price: i64,
    cost: i64,
    pop: f64,
    q: Q,
    scale: Option<String>,
    shelf: Option<i64>,
    supplier: usize,
    pack: f64,
    cat: &'static str,
    tva: i64,
    max: Option<i64>,
    only_store1: bool,
    demand: [f64; 2],
    mean_qty: f64,
    drift: f64,
    raised: bool,
    stop_from: Option<NaiveDate>,
}

struct Cust {
    id: i64,
    kind: &'static str,
    store: usize,
    credit: bool,
    over: bool,
    freq: f64,
    pay_every: i64,
}

// Register: id, store index, operator (index in Demo::users).
struct Reg {
    id: i64,
    store: usize,
    op: usize,
    session: Option<i64>,
}

struct Demo<'a> {
    conn: &'a Connection,
    profile: Profile,
    nstores: usize,
    rng: Rng,
    today: NaiveDate,
    start: NaiveDate,
    fresh: bool,
    // 0 admin, 1 manager (Kouba till), 2 and 3 cashiers (Bab Ezzouar), 4 storekeeper.
    users: Vec<Ctx>,
    stores: [i64; 2],
    regs: Vec<Reg>,
    items: Vec<Item>,
    cum: [Vec<f64>; 2],
    suppliers: Vec<i64>,
    customers: Vec<Cust>,
    cats: BTreeMap<&'static str, i64>,
    uid: u64,
    bl: u32,
    invoice_done: bool,
    over_approvals: u32,
    big_gap_day: NaiveDate,
    accounts: Vec<String>,
    held: Vec<(NaiveDateTime, usize, i64)>,
    recent: [Vec<i64>; 2],
}

pub(crate) fn ctx_of(conn: &Connection, user_id: i64, pin: &str, store: i64) -> Result<Ctx> {
    let out = auth::login_pin(conn, user_id, pin)?;
    let mut ctx = auth::session(conn, out["token"].as_str().unwrap_or_default())?;
    ctx.store_id = Some(store);
    Ok(ctx)
}

impl<'a> Demo<'a> {
    fn setup(conn: &'a Connection, admin: Ctx, profile: Profile, today: NaiveDate, start: NaiveDate, seed: u64, fresh: bool) -> Result<Demo<'a>> {
        let days = (today - start).num_days().max(1);
        let mut d = Demo {
            conn,
            profile,
            nstores: profile.stores(),
            rng: Rng(seed ^ 0x5EED_0000),
            today,
            start,
            fresh,
            users: vec![],
            stores: [0, 0],
            regs: vec![],
            items: vec![],
            cum: [vec![], vec![]],
            suppliers: vec![],
            customers: vec![],
            cats: BTreeMap::new(),
            uid: 0,
            bl: 0,
            invoice_done: false,
            over_approvals: 0,
            big_gap_day: start + Duration::days(days * 2 / 3),
            accounts: vec![],
            held: vec![],
            recent: [vec![], vec![]],
        };
        d.company(admin)?;
        d.catalogue()?;
        d.suppliers()?;
        d.customers()?;
        d.reorder_rules()?;
        d.shelves()?;
        Ok(d)
    }

    // Company, stores, registers, branding, users.
    fn company(&mut self, admin: Ctx) -> Result<()> {
        let conn = self.conn;
        let current = admin::get_company(conn)?;
        let (company, _, address, phone, mail) = self.profile.company();
        let name = if self.fresh || current.name.trim().is_empty() { company.to_string() } else { current.name.clone() };
        admin::save_company(conn, &admin, &Company {
            name: name.clone(),
            legal_form: current.legal_form.clone().or(Some("SARL".into())),
            capital: current.capital.clone().or(Some("1 000 000 DA".into())),
            address: current.address.clone().or(Some(address.into())),
            phone: current.phone.clone().or(Some(phone.into())),
            email: current.email.clone().or(Some(mail.into())),
            rc: current.rc.clone().or(Some("16/00-0012345 B 21".into())),
            nif: current.nif.clone().or(Some("000116001234567".into())),
            nis: current.nis.clone().or(Some("000116019876543".into())),
            ai: current.ai.clone().or(Some("16010123456".into())),
        })?;
        let first: i64 = conn.query_row("SELECT MIN(id) FROM store", [], |r| r.get(0))?;
        let first_name: String = conn.query_row("SELECT name FROM store WHERE id = ?1", [first], |r| r.get(0))?;
        admin::save_store(conn, &admin, &Store {
            id: Some(first), name: first_name, address: Some(address.into()), phone: Some(phone.into()), active: true,
        })?;
        let second = if self.nstores > 1 {
            admin::save_store(conn, &admin, &Store {
                id: None, name: "Kouba".into(), address: Some("Rue des Frères Bellili, Kouba, Alger".into()),
                phone: Some("023 00 00 02".into()), active: true,
            })?
        } else {
            first
        };
        self.stores = [first, second];
        admin::save_register(conn, &admin, &Register { id: None, store_id: first, name: "Caisse 2".into(), active: true })?;
        let short: String = name.chars().take(40).collect();
        crate::shop::save_branding(conn, &admin, &crate::shop::Branding {
            name: short, language: "fr".into(), color: "#1e8e3e".into(), logo: None,
        })?;
        call(conn, &admin, "save_catalog_settings",
             json!({ "settings": { "scale_prefix_weight": "21", "scale_prefix_price": "23", "scale_price_unit": "dinars" } }))?;
        call(conn, &admin, "save_loyalty_settings", json!({ "settings": {
            "enabled": true, "cents_per_point": 10_000, "points_value": 100, "min_redeem": 200, "reminder_days": 30 } }))?;

        let role = |code: &str| -> Result<i64> { Ok(conn.query_row("SELECT id FROM role WHERE code = ?1", [code], |r| r.get(0))?) };
        let both = if self.nstores > 1 { vec![first, second] } else { vec![first] };
        let people = [
            ("Samira Boudiaf", "manager", MANAGER_PIN, both.clone(), second),
            ("Karim Mansouri", "cashier", "1111", vec![first], first),
            ("Amina Cherif", "cashier", "4444", vec![first], first),
            ("Nadia Belkacem", "stock", "3333", both, first),
        ];
        let admin_name: String = conn.query_row("SELECT name FROM app_user WHERE id = ?1", [admin.user_id], |r| r.get(0))?;
        self.accounts.push(if self.fresh {
            format!("{admin_name} — Admin — identifiant admin / mot de passe demo1234 — PIN {ADMIN_PIN}")
        } else {
            format!("{admin_name} — Admin — vos identifiants")
        });
        let mut users = vec![admin];
        for (name, code, pin, stores, store) in people {
            let id = auth::save_user(conn, &users[0], &UserInput {
                id: None, name: name.into(), login: None, password: None, pin: Some(pin.into()), badge: None,
                role_id: role(code)?, active: true, store_ids: stores,
            })?;
            users.push(ctx_of(conn, id, pin, store)?);
            let role_name = match code { "manager" => "Gérant", "cashier" => "Caissier", _ => "Magasinier" };
            self.accounts.push(format!("{name} — {role_name} — PIN {pin}"));
        }
        self.users = users;
        let regs = ids(conn, "SELECT id FROM register WHERE store_id = ?1 ORDER BY id", [first])?;
        self.regs = vec![
            Reg { id: regs[0], store: 0, op: 2, session: None },
            Reg { id: regs[1], store: 0, op: 3, session: None },
        ];
        if self.nstores > 1 {
            let kouba = ids(conn, "SELECT id FROM register WHERE store_id = ?1 ORDER BY id", [second])?;
            self.regs.push(Reg { id: kouba[0], store: 1, op: 1, session: None });
        }
        Ok(())
    }

    fn catalogue(&mut self) -> Result<()> {
        let conn = self.conn;
        for (key, parent, name, ar) in CATEGORIES {
            let parent_id = if parent.is_empty() { None } else { self.cats.get(parent).copied() };
            let id = catalog::save_category(conn, &CategoryInput { id: None, name: name.into(), name_ar: Some(ar.into()), parent_id, active: true })?;
            self.cats.insert(key, id);
        }
        let mut brands = BTreeMap::new();
        for (name, maker) in BRANDS {
            brands.insert(name, (catalog::save_brand(conn, None, name)?, maker));
        }
        let list = catalogue();
        for (attr, attr_ar) in ATTRIBUTES {
            let mut values: Vec<(&str, &str)> = vec![];
            for x in &list {
                if let Some((a, vs)) = x.vars {
                    if a == attr {
                        for (v, ar, _, _) in vs {
                            if !values.iter().any(|(n, _)| n == v) {
                                values.push((v, ar));
                            }
                        }
                    }
                }
            }
            catalog::save_attribute(conn, &AttributeInput {
                id: None, name: attr.into(), name_ar: Some(attr_ar.into()),
                values: values.iter().map(|(n, ar)| ValueInput { id: None, name: n.to_string(), name_ar: Some(ar.to_string()) }).collect(),
            })?;
        }
        let value_id = |attr: &str, v: &str| -> Result<i64> {
            Ok(conn.query_row(
                "SELECT v.id FROM attribute_value v JOIN attribute a ON a.id = v.attribute_id WHERE a.name = ?1 AND v.name = ?2",
                params![attr, v],
                |r| r.get(0),
            )?)
        };
        let mut serial = 0u32;
        let admin = &self.users[0];
        for x in &list {
            let (brand_id, maker) = brands.get(x.brand).map_or((None, 9000), |(id, m)| (Some(*id), *m));
            let t = Template {
                id: None, name: x.fr.into(), name_ar: Some(x.ar.into()), category_id: self.cats.get(x.cat).copied(), brand_id,
                tva_rate: x.tva, uom: if x.scale.is_some() { "kg".into() } else { "unit".into() }, by_weight: x.scale.is_some(),
                track_lots: x.shelf.is_some(), max_price: x.max.map(|m| m * 100), image: None, active: true,
            };
            let rows: Vec<(Option<(&str, &str)>, i64, f64)> = match x.vars {
                Some((attr, vs)) => vs.iter().map(|(v, _, p, pop)| (Some((attr, *v)), *p, *pop)).collect(),
                None => vec![(None, x.price, x.pop)],
            };
            let mut variants = vec![];
            for (value, price, _) in &rows {
                serial += 1;
                let mut barcodes = vec![];
                if x.scale.is_none() {
                    barcodes.push(PackCode { code: catalog::ean13(&format!("613{maker:04}{serial:05}")), qty: 1.0, label: None });
                    if let Some(n) = x.pack {
                        barcodes.push(PackCode {
                            code: catalog::ean13(&format!("613{maker:04}{:05}", 50_000 + serial)),
                            qty: n,
                            label: Some(if n >= 12.0 { format!("Carton de {n}") } else { format!("Pack de {n}") }),
                        });
                    }
                }
                // Sale prices include VAT; the margin is taken on the price without VAT.
                let cost = price * 100 * 100 / (100 + x.tva) * 100 / (100 + x.margin);
                variants.push(Variant {
                    id: None,
                    value_ids: match value { Some((a, v)) => vec![value_id(a, v)?], None => vec![] },
                    sale_price: price * 100,
                    cost_price: cost,
                    scale_code: x.scale.map(String::from),
                    active: true,
                    barcodes,
                    initial_qty: 0.0,
                    name: String::new(),
                    stock_qty: 0.0,
                    net_qty: None,
                    net_uom: None,
                    max_price: None,
                });
            }
            let (tid, _) = catalog::save_template(conn, &t, &variants, admin.store_id, Some(admin.user_id))?;
            admin.audit(conn, "product.template_create", tid, json!({ "name": x.fr, "variants": variants.len() }))?;
            let pids = ids(conn, "SELECT id FROM product WHERE template_id = ?1 ORDER BY id", [tid])?;
            for (pid, ((_, price, pop), v)) in pids.into_iter().zip(rows.iter().zip(&variants)) {
                let name: String = conn.query_row("SELECT name FROM product WHERE id = ?1", [pid], |r| r.get(0))?;
                self.items.push(Item {
                    pid, name, price: price * 100, cost: v.cost_price, pop: *pop, q: x.q, scale: x.scale.map(String::from),
                    shelf: x.shelf, supplier: supplier_of(x), pack: x.pack.unwrap_or(match x.q { Q::Kg(..) => 5.0, _ => 1.0 }),
                    cat: x.cat, tva: x.tva, max: x.max.map(|m| m * 100), only_store1: x.only_store1, demand: [0.0; 2], mean_qty: 1.0,
                    drift: 1.0, raised: false, stop_from: None,
                });
            }
        }
        // Weights and expected daily demand per store.
        let tickets = if self.nstores > 1 { [205.0, 100.0] } else { [235.0, 0.0] };
        let lines = 3.4;
        for s in 0..2 {
            let mut acc = 0.0;
            let mut cum = vec![];
            for it in &self.items {
                acc += if s == 1 && it.only_store1 { 0.0 } else { it.pop };
                cum.push(acc);
            }
            self.cum[s] = cum;
        }
        let total = [self.cum[0].last().copied().unwrap_or(1.0), self.cum[1].last().copied().unwrap_or(1.0)];
        let mut sampler = Rng(7);
        for it in &mut self.items {
            it.mean_qty = (0..400).map(|_| sample_qty(&mut sampler, it.q)).sum::<f64>() / 400.0;
            for s in 0..2 {
                let w = if s == 1 && it.only_store1 { 0.0 } else { it.pop };
                it.demand[s] = tickets[s] * lines * w / total[s] * it.mean_qty;
            }
        }
        // Wholesale prices for resellers and for full cartons.
        let mut items = vec![];
        for it in self.items.iter().filter(|i| matches!(i.cat, "huile" | "farine" | "pates" | "sucre" | "conserves" | "cafe" | "eaux" | "sodas" | "jus" | "biscuits")) {
            let price = (it.cost * (100 + it.tva) / 100 * 106 / 100 / 100) * 100;
            if price < it.price {
                let carton = if it.pack > 1.0 { it.pack } else { 12.0 };
                items.push(json!({ "product_id": it.pid, "price": price, "min_qty": carton }));
            }
        }
        call(conn, &self.users[0], "save_price_list", json!({
            "list": { "id": null, "name": "Prix de gros revendeurs", "kind": "wholesale", "store_id": null, "customer_id": null,
                      "date_from": null, "date_to": null, "active": true },
            "items": items }))?;
        Ok(())
    }

    fn suppliers(&mut self) -> Result<()> {
        let conn = self.conn;
        for (i, (name, contact, wilaya, days, opening)) in SUPPLIERS.iter().enumerate() {
            let id = call(conn, &self.users[0], "supplier_save", json!({ "supplier": {
                "name": name, "contact": contact, "wilaya": wilaya, "payment_days": days, "opening_balance": opening * 100,
                "phone": format!("0555 10 {:02} {:02}", i + 1, 11 * (i + 1) % 100),
                "address": format!("Zone d'activités, {wilaya}"),
                "nif": format!("0001160{:08}", 10_000_000 + i * 137_911),
                "rc": format!("16/00-00{:05} B 1{}", 40_000 + i * 731, i % 10),
                "notes": if *days == 0 { "Payé à la livraison" } else { "" },
            } }))?;
            self.suppliers.push(id.as_i64().unwrap_or(0));
        }
        for it in &self.items {
            call(conn, &self.users[0], "supplier_product_save", json!({ "item": {
                "supplier_id": self.suppliers[it.supplier], "product_id": it.pid, "ref": format!("REF-{:05}", it.pid),
                "last_price": it.cost, "pack_qty": it.pack, "preferred": true } }))?;
        }
        Ok(())
    }

    fn customers(&mut self) -> Result<()> {
        let conn = self.conn;
        let wholesale: i64 = conn.query_row("SELECT id FROM price_list WHERE kind = 'wholesale' ORDER BY id LIMIT 1", [], |r| r.get(0))?;
        let addresses = ["Cité 1 200 Logements, Bab Ezzouar", "Cité Sorecal, Bab Ezzouar", "Rue Ahmed Ghermoul, Kouba", "Garidi 2, Kouba", "Cité Rabia Tahar, Bab Ezzouar"];
        for (i, name) in PEOPLE.iter().enumerate() {
            let store = if i % 3 == 2 && self.nstores > 1 { 1 } else { 0 };
            let credit = i % 3 == 0;
            let limit = if credit { [5_000, 8_000, 10_000, 15_000, 20_000, 30_000][i % 6] * 100 } else { 0 };
            let over = credit && (i == 0 || i == 9 || i == 21);
            let id = call(conn, &self.users[0], "save_customer", json!({ "customer": {
                "name": name, "phone": format!("0555 2{} {:02} {:02}", i % 10, (i * 7) % 100, (i * 13 + 5) % 100),
                "address": addresses[i % addresses.len()], "kind": "person",
                "loyalty_card": catalog::ean13(&format!("29900000{:04}", i + 1)),
                "credit_allowed": credit, "credit_limit": limit,
                "notes": if credit { "Carnet de crédit" } else { "" },
            } }))?;
            let id = id.as_i64().unwrap_or(0);
            self.customers.push(Cust { id, kind: "person", store, credit, over, freq: 1.0 + (i % 5) as f64, pay_every: 10 + (i % 4) as i64 * 3 });
            // The paper notebook taken over on the first day: some customers already owe, three are over their limit.
            if credit && i % 2 == 0 {
                let owed = if over { limit + 2_000 * 100 } else { limit / 3 };
                call(conn, &self.users[0], "customer_adjust", json!({
                    "id": id, "amount": owed, "note": "Reprise du carnet papier", "opening": true,
                    "date": (self.start - Duration::days(1)).to_string() }))?;
            }
        }
        let resellers = [
            ("Alimentation Générale Boudiaf", "Rue Tripoli, Hussein Dey", 0),
            ("Épicerie El Amel", "Cité Djenane El Mabrouk, Baraki", 1),
            ("Supérette Ennour", "Bordj El Kiffan centre", 0),
        ];
        for (i, (name, address, store)) in resellers.iter().enumerate() {
            let store = if self.nstores > 1 { store } else { &0 };
            let id = call(conn, &self.users[0], "save_customer", json!({ "customer": {
                "name": name, "phone": format!("0555 30 {:02} {:02}", i + 1, 40 + i), "address": address, "kind": "reseller",
                "rc": format!("16/00-01{:05} A 1{}", 2_000 + i * 17, i), "credit_allowed": true, "credit_limit": 150_000 * 100,
                "price_list_id": wholesale, "notes": "Revendeur, prix de gros",
            } }))?;
            self.customers.push(Cust { id: id.as_i64().unwrap_or(0), kind: "reseller", store: *store, credit: true, over: false, freq: 0.0, pay_every: 14 });
        }
        let companies = [
            ("SARL Bureau d'Études Tarik", "Rue Hassiba Ben Bouali, Alger", "000216001112223"),
            ("EURL Cabinet Comptable Amrani", "Boulevard Krim Belkacem, Alger", "000216004445556"),
        ];
        for (i, (name, address, nif)) in companies.iter().enumerate() {
            let id = call(conn, &self.users[0], "save_customer", json!({ "customer": {
                "name": name, "phone": format!("023 00 10 {:02}", i + 1), "address": address, "kind": "company", "nif": nif,
                "rc": format!("16/00-02{:05} B 2{}", 3_000 + i * 19, i), "nis": format!("0002160{:08}", 55_000_000 + i * 1_234),
                "ai": format!("1601{:07}", 7_000_000 + i * 321), "credit_allowed": true, "credit_limit": 100_000 * 100,
                "notes": "Facture mensuelle, paiement par virement",
            } }))?;
            self.customers.push(Cust { id: id.as_i64().unwrap_or(0), kind: "company", store: 0, credit: true, over: false, freq: 0.0, pay_every: 30 });
        }
        Ok(())
    }

    fn reorder_rules(&mut self) -> Result<()> {
        let conn = self.conn;
        for s in 0..self.nstores {
            let old = std::mem::replace(&mut self.users[4].store_id, Some(self.stores[s]));
            for it in &self.items {
                let dem = it.demand[s];
                if dem <= 0.0 {
                    continue;
                }
                let min = dem.ceil();
                let max = (dem * 8.0).ceil().max(min + it.pack);
                call(conn, &self.users[4], "reorder_save", json!({ "product_id": it.pid, "min_qty": min, "max_qty": max }))?;
            }
            self.users[4].store_id = old;
        }
        Ok(())
    }

    // ---------- purchasing ----------

    // Each supplier on its days brings every store back to the stock needed until its next visit.
    fn deliveries(&mut self, day: NaiveDate, opening: bool) -> Result<()> {
        let conn = self.conn;
        for s in 0..self.nstores {
            for sup in 0..SUPPLIERS.len() {
                if !opening && !delivers(sup, day) {
                    continue;
                }
                let gap = days_to_next_delivery(sup, day);
                let mut lines = vec![];
                let mut raise = vec![];
                let days_in = (day - self.start).num_days();
                let mid = (self.today - self.start).num_days() / 2;
                for it in self.items.iter_mut().filter(|i| i.supplier == sup) {
                    let dem = it.demand[s];
                    if dem <= 0.0 || it.stop_from.is_some_and(|d| day >= d) {
                        continue;
                    }
                    let have = qty_in_store(conn, it.pid, self.stores[s])?;
                    let safety = if it.cat == "boulangerie" { 0.3 } else { 1.5 };
                    let target = dem * 1.25 * (gap as f64 + safety);
                    let need = target - have;
                    if need < it.pack * 0.5 || need <= 0.0 {
                        continue;
                    }
                    let qty = (need / it.pack).ceil() * it.pack;
                    // Supplier prices move a little; coffee goes up half-way and the shop follows.
                    it.drift = (it.drift * (1.0 + (self.rng.f() - 0.5) * 0.01)).clamp(0.97, 1.04);
                    let mut cost = (it.cost as f64 * it.drift).round() as i64;
                    if it.cat == "cafe" && days_in >= mid {
                        cost = cost * 106 / 100;
                        if it.max.is_none() && !it.raised {
                            it.raised = true;
                            raise.push((it.pid, round_to(it.price * 105 / 100, 1_000)));
                        }
                    } else if !opening && it.drift > 1.03 && it.max.is_none() && s == 0 && self.rng.chance(0.3) {
                        // The supplier went up: the shop follows on this delivery, the new cost becomes the reference.
                        let step = if it.price >= 100_000 { 5_000 } else { 1_000 };
                        let price = round_to(it.price * 104 / 100, step).max(it.price + step);
                        raise.push((it.pid, price));
                        it.cost = cost;
                        it.drift = 1.0;
                    }
                    let (lot, expiry) = match it.shelf {
                        Some(days) => (Some(format!("L{}{:02}", day.format("%y%m%d"), sup)), Some((day + Duration::days(days)).to_string())),
                        None => (None, None),
                    };
                    lines.push((it.pid, qty, cost, lot, expiry));
                }
                if lines.is_empty() {
                    continue;
                }
                let t = if opening { hm(7, 30) } else { hm(6, 30) + sup as i64 * 300 };
                db::set_clock(Some(at(day, t)));
                let with_price = !raise.is_empty();
                let who = if with_price { 0 } else { 4 };
                self.receipt(who, s, sup, day, &lines, &raise)?;
                for (pid, price) in &raise {
                    if let Some(it) = self.items.iter_mut().find(|i| i.pid == *pid) {
                        it.price = *price;
                    }
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::type_complexity)]
    fn receipt(&mut self, who: usize, s: usize, sup: usize, day: NaiveDate, lines: &[(i64, f64, i64, Option<String>, Option<String>)],
               prices: &[(i64, i64)]) -> Result<i64> {
        let conn = self.conn;
        let store = self.stores[s];
        let old = std::mem::replace(&mut self.users[who].store_id, Some(store));
        self.bl += 1;
        // Invoices as wholesalers print them: the grocery wholesaler gives 2 % on every line, one delivery in seven
        // brings 1 free unit per 12 (UG) on its first line, one in five a 1 % global discount, one in eleven a
        // transport paid apart; the VAT is the product's. Suppliers paid cash at the door charge the stamp duty.
        let bl = self.bl;
        let lines: Vec<Value> = lines
            .iter()
            .enumerate()
            .map(|(k, (pid, qty, cost, lot, expiry))| {
                let price = prices.iter().find(|p| p.0 == *pid).map(|p| p.1);
                let discount = if sup == 5 { 2.0 } else { 0.0 };
                let free = if bl % 7 == 0 && k == 0 && *qty >= 12.0 { (qty / 12.0).floor() } else { 0.0 };
                json!({ "product_id": pid, "qty": qty, "unit_cost": cost, "lot_code": lot, "expiry": expiry, "sale_price": price,
                        "discount": discount, "free_qty": free })
            })
            .collect();
        let gross: f64 = lines.iter().map(|l| l["qty"].as_f64().unwrap_or(0.0) * l["unit_cost"].as_f64().unwrap_or(0.0)).sum();
        let stamp = if SUPPLIERS[sup].3 == 0 { ((gross * 1.1 / 100.0 / 100.0).round() as i64).max(5) * 100 } else { 0 };
        let discount_pct = if bl % 5 == 0 { 1.0 } else { 0.0 };
        let (costs, costs_label) = if bl % 11 == 0 { (150_000, Some("Transport")) } else { (0, None) };
        let number = format!("BL-{}-{:04}", day.format("%y%m%d"), self.bl);
        let rid = call(conn, &self.users[who], "receipt_save", json!({ "receipt": {
            "id": null, "supplier_id": self.suppliers[sup], "supplier": null, "reference": number,
            "invoice_number": format!("FA-{}-{:04}", day.format("%y%m%d"), self.bl), "invoice_date": day.to_string(),
            "lines": lines, "stamp": stamp, "discount_pct": discount_pct, "costs": costs, "costs_label": costs_label } }))?
        .as_i64()
        .unwrap_or(0);
        let total = call(conn, &self.users[who], "receipt_validate", json!({ "id": rid }))?.as_i64().unwrap_or(0);
        self.users[who].store_id = old;
        // Bread, milk and vegetables are paid cash at the door.
        if SUPPLIERS[sup].3 == 0 && total > 0 {
            self.pay_supplier(sup, Some(rid), total, "cash", None, day, Some(store))?;
        }
        Ok(rid)
    }

    fn pay_supplier(&mut self, sup: usize, receipt: Option<i64>, amount: i64, method: &str, reference: Option<String>, day: NaiveDate,
                    store: Option<i64>) -> Result<()> {
        let old = std::mem::replace(&mut self.users[0].store_id, store.or(Some(self.stores[0])));
        call(self.conn, &self.users[0], "supplier_payment_add", json!({ "payment": {
            "supplier_id": self.suppliers[sup], "receipt_id": receipt, "amount": amount, "method": method,
            "reference": reference, "date": day.to_string(), "note": null } }))?;
        self.users[0].store_id = old;
        Ok(())
    }

    // Thursday: suppliers on terms are paid what is due; recent deliveries stay owed.
    fn supplier_payments(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(15, 0))));
        for sup in 0..SUPPLIERS.len() {
            let days = SUPPLIERS[sup].3;
            if days == 0 {
                continue;
            }
            // The hygiene supplier waits for its money in the last weeks: an overdue debt to show.
            if sup == 6 && (self.today - day).num_days() < 40 {
                continue;
            }
            let sid = self.suppliers[sup];
            let due: i64 = conn.query_row(
                "SELECT s.opening_balance
                   + COALESCE((SELECT SUM(r.total) FROM receipt r WHERE r.supplier_id = s.id AND r.state = 'done'
                               AND r.on_account = 1 AND r.validated < date(?2, '-' || s.payment_days || ' days')), 0)
                   - COALESCE((SELECT SUM(c.total) FROM supplier_credit c WHERE c.supplier_id = s.id AND c.cancelled = 0), 0)
                   - COALESCE((SELECT SUM(p.amount) FROM supplier_payment p WHERE p.supplier_id = s.id AND p.cancelled = 0), 0)
                 FROM supplier s WHERE s.id = ?1",
                params![sid, day.to_string()],
                |r| r.get(0),
            )?;
            let amount = (due / 10_000) * 10_000;
            if amount <= 0 {
                continue;
            }
            let (method, reference) = if self.rng.chance(0.5) {
                ("cheque", Some(format!("CHQ {:07}", 3_400_000 + self.rng.range(0, 99_999))))
            } else {
                ("transfer", Some(format!("VIR-{}-{}", day.format("%Y%m%d"), sup + 1)))
            };
            self.pay_supplier(sup, None, amount, method, reference, day, None)?;
        }
        Ok(())
    }

    // ---------- the till ----------

    fn next_uid(&mut self) -> String {
        self.uid += 1;
        format!("demo-{:07}", self.uid)
    }

    fn open(&mut self, r: usize, t: NaiveDateTime) -> Result<()> {
        db::set_clock(Some(t));
        let reg = &self.regs[r];
        let id = call(self.conn, &self.users[reg.op], "session_open", json!({ "register_id": reg.id, "counts": counts_for(FLOAT) }))?;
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

    // Blind count: usually right to the coin, sometimes a few dinars off, one big gap approved by the manager.
    fn close(&mut self, r: usize, t: NaiveDateTime) -> Result<()> {
        let Some(session) = self.regs[r].session else { return Ok(()) };
        db::set_clock(Some(t));
        let expected = self.expected_cash(session)?;
        let big = r == 0 && t.date() == self.big_gap_day;
        let gap = if big {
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

    fn pick_item(&mut self, s: usize) -> usize {
        self.rng.weighted(&self.cum[s])
    }

    fn basket(&mut self, s: usize, n: usize, big: bool) -> Result<Vec<LineIn>> {
        let conn = self.conn;
        let mut lines: Vec<LineIn> = vec![];
        let mut tries = 0;
        while lines.len() < n && tries < n * 4 {
            tries += 1;
            let i = self.pick_item(s);
            let it = &self.items[i];
            if lines.iter().any(|l| l.product_id == it.pid) {
                continue;
            }
            let mut qty = sample_qty(&mut self.rng, it.q);
            if big {
                qty = if it.pack > 1.0 { it.pack * self.rng.range(1, 3) as f64 } else { (qty * 6.0).ceil() };
            }
            let have = qty_in_store(conn, it.pid, self.stores[s])?;
            // A price label gives back the weight from the amount: keep a little margin on weighed articles.
            if have < qty + if matches!(it.q, Q::Kg(..)) { 0.05 } else { 0.0 } {
                continue;
            }
            let mut line = LineIn { product_id: it.pid, qty, label_total: None, label: None, price: None, discount: 0 };
            // A third of the weighed lines come with a printed price label from the scale.
            if let (Some(code), Q::Kg(..)) = (&it.scale, it.q) {
                if self.rng.chance(0.33) {
                    let dinars = ((it.price as f64 * qty) / 100.0).round() as i64;
                    let label = catalog::ean13(&format!("23{code}{dinars:05}"));
                    line.label_total = Some(dinars * 100);
                    line.label = Some(label);
                }
            }
            lines.push(line);
        }
        Ok(lines)
    }

    fn estimate(&self, lines: &[LineIn]) -> i64 {
        lines
            .iter()
            .map(|l| l.label_total.unwrap_or_else(|| {
                let p = self.items.iter().find(|i| i.pid == l.product_id).map_or(0, |i| i.price);
                (p as f64 * l.qty).round() as i64
            }))
            .sum()
    }

    fn quote(&self, s: usize, customer: Option<i64>, lines: &[LineIn]) -> Result<i64> {
        Ok(till::ticket(self.conn, self.stores[s], customer, lines, 0)?.goods)
    }

    // One ticket: payment chosen like at the counter (mostly cash, cards, the notebook, points).
    fn sell(&mut self, r: usize, cust: Option<usize>, lines: Vec<LineIn>) -> Result<Option<i64>> {
        if lines.is_empty() {
            return Ok(None);
        }
        let conn = self.conn;
        let s = self.regs[r].store;
        let op = self.regs[r].op;
        let customer = cust.map(|c| self.customers[c].id);
        let mut args = Value::Null;
        let mut payments = vec![];
        let roll = self.rng.f();
        let c = cust.map(|c| (self.customers[c].credit, self.customers[c].over, self.customers[c].kind));
        let (balance, limit, points): (i64, i64, i64) = match customer {
            Some(id) => conn.query_row("SELECT balance, credit_limit, points FROM customer WHERE id = ?1", [id], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?)))?,
            None => (0, 0, 0),
        };
        let credit_wanted = match c {
            Some((true, _, "person")) => roll < 0.35,
            Some((true, _, _)) => roll < 0.7,
            _ => false,
        };
        if credit_wanted {
            let goods = self.quote(s, customer, &lines)?;
            let mut credit = if self.rng.chance(0.75) { goods } else { round_to(goods * 6 / 10, 1_000).min(goods) };
            let room = (limit - balance).max(0);
            if credit > room {
                let (_, over, _) = c.unwrap_or((false, false, ""));
                if over && self.fresh && op != 1 && self.over_approvals < 12 && self.rng.chance(0.5) {
                    self.over_approvals += 1;
                    args = json!({ "approval": approval(conn, &self.users[op], "pos.credit_over_limit", ADMIN_PIN)? });
                } else {
                    credit = (room / 100) * 100;
                }
            }
            if credit > 0 {
                payments.push(PaymentIn { method: "credit".into(), amount: credit, tendered: None });
            }
            if credit < goods {
                payments.push(PaymentIn { method: "cash".into(), amount: 0, tendered: Some(tender(goods - credit)) });
            }
        } else if customer.is_some() && points >= 300 && roll < 0.12 {
            let goods = self.quote(s, customer, &lines)?;
            let use_points = (points.min(goods / 100) / 50) * 50;
            if use_points > 0 {
                payments.push(PaymentIn { method: "points".into(), amount: use_points * 100, tendered: None });
            }
            if use_points * 100 < goods {
                payments.push(PaymentIn { method: "cash".into(), amount: 0, tendered: Some(tender(goods - use_points * 100)) });
            }
        } else if roll < 0.80 {
            let est = self.estimate(&lines);
            payments.push(PaymentIn { method: "cash".into(), amount: 0, tendered: Some(tender(est)) });
        } else {
            let goods = self.quote(s, customer, &lines)?;
            let method = if roll < 0.90 { "card" } else if roll < 0.96 { "edahabia" } else if roll < 0.98 { "baridimob" } else { "mixed" };
            if method == "mixed" {
                let card = round_to(goods / 2, 10_000).clamp(0, goods);
                if card > 0 {
                    payments.push(PaymentIn { method: "card".into(), amount: card, tendered: None });
                }
                payments.push(PaymentIn { method: "cash".into(), amount: 0, tendered: Some(tender(goods - card)) });
            } else if goods > 0 {
                payments.push(PaymentIn { method: method.into(), amount: goods, tendered: None });
            } else {
                payments.push(PaymentIn { method: "cash".into(), amount: 0, tendered: None });
            }
        }
        let uid = self.next_uid();
        let out = till::create_sale(conn, &self.users[op], &SaleIn { uid, lines, customer_id: customer, discount: 0, payments }, &args)?;
        let id = out["id"].as_i64();
        if let Some(id) = id {
            let recent = &mut self.recent[s];
            recent.push(id);
            if recent.len() > 400 {
                recent.drain(..200);
            }
        }
        Ok(id)
    }

    fn ordinary_ticket(&mut self, r: usize, day: NaiveDate) -> Result<()> {
        let s = self.regs[r].store;
        let n = lines_count(&mut self.rng);
        let lines = self.basket(s, n, false)?;
        let cust = if self.rng.chance(0.22) { self.pick_customer(s, "person") } else { None };
        let _ = day;
        self.sell(r, cust, lines)?;
        Ok(())
    }

    fn pick_customer(&mut self, s: usize, kind: &str) -> Option<usize> {
        let cands: Vec<(usize, f64)> =
            self.customers.iter().enumerate().filter(|(_, c)| c.kind == kind && c.store == s).map(|(i, c)| (i, c.freq)).collect();
        if cands.is_empty() {
            return None;
        }
        let mut acc = 0.0;
        let cum: Vec<f64> = cands.iter().map(|c| {
            acc += c.1;
            acc
        }).collect();
        Some(cands[self.rng.weighted(&cum)].0)
    }

    fn refund(&mut self, r: usize) -> Result<()> {
        let conn = self.conn;
        let s = self.regs[r].store;
        if self.recent[s].len() < 20 {
            return Ok(());
        }
        let k = self.recent[s].len() - 1 - self.rng.below(self.recent[s].len().min(150));
        let origin = self.recent[s][k];
        let refunded: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM sale WHERE origin_id = ?1)", [origin], |x| x.get(0))?;
        let invoiced: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM customer_invoice WHERE sale_id = ?1)", [origin], |x| x.get(0))?;
        if refunded || invoiced {
            return Ok(());
        }
        let lines: Vec<(i64, f64)> = conn
            .prepare_cached("SELECT id, qty FROM sale_line WHERE sale_id = ?1 ORDER BY id")?
            .query_map([origin], |x| Ok((x.get(0)?, x.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let Some((line_id, qty)) = lines.get(self.rng.below(lines.len())).copied() else { return Ok(()) };
        let back = if qty.fract() == 0.0 { 1.0 } else { qty };
        let credit: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM sale_payment WHERE sale_id = ?1 AND method = 'credit')", [origin], |x| x.get(0))?;
        let op = self.regs[r].op;
        let uid = self.next_uid();
        let mut args = json!({ "refund": { "uid": uid, "origin_id": origin, "lines": [{ "line_id": line_id, "qty": back }] },
                               "refund_to": if credit { "credit" } else { "cash" } });
        if !self.users[op].can("pos.refund") {
            args["approval"] = approval(conn, &self.users[op], "pos.refund", MANAGER_PIN)?;
        }
        call(conn, &self.users[op], "refund_sale", args)?;
        Ok(())
    }

    // A guarded action on the open ticket (cancelled ticket, deleted line), approved by the manager for a cashier.
    fn guarded(&mut self, r: usize, action: &str) -> Result<()> {
        let op = self.regs[r].op;
        let uid = self.next_uid();
        let mut args = json!({ "action": action, "uid": uid, "details": { "lines": self.rng.range(1, 4) } });
        if !self.users[op].can(action) {
            args["approval"] = approval(self.conn, &self.users[op], action, MANAGER_PIN)?;
        }
        call(self.conn, &self.users[op], "till_authorize", args)?;
        Ok(())
    }

    fn hold(&mut self, r: usize, t: NaiveDateTime) -> Result<()> {
        let s = self.regs[r].store;
        let n = lines_count(&mut self.rng);
        let lines = self.basket(s, n, false)?;
        if lines.is_empty() {
            return Ok(());
        }
        let data = json!({ "lines": lines.iter().map(|l| json!({ "product_id": l.product_id, "qty": l.qty })).collect::<Vec<_>>(),
                           "customer_id": null });
        let label = ["Client parti chercher de la monnaie", "Oubli du pain", "Client revient", "Attente pesée"][self.rng.below(4)];
        let id = call(self.conn, &self.users[self.regs[r].op], "hold_ticket", json!({ "label": label, "data": data }))?;
        if let Some(id) = id.as_i64() {
            self.held.push((t + Duration::minutes(self.rng.range(4, 25)), r, id));
        }
        Ok(())
    }

    fn resume(&mut self, r: usize, id: i64) -> Result<()> {
        let data = call(self.conn, &self.users[self.regs[r].op], "resume_ticket", json!({ "id": id }))?;
        let s = self.regs[r].store;
        let mut lines = vec![];
        for l in data["lines"].as_array().cloned().unwrap_or_default() {
            let (pid, qty) = (l["product_id"].as_i64().unwrap_or(0), l["qty"].as_f64().unwrap_or(0.0));
            if qty_in_store(self.conn, pid, self.stores[s])? >= qty {
                lines.push(LineIn { product_id: pid, qty, label_total: None, label: None, price: None, discount: 0 });
            }
        }
        self.sell(r, None, lines)?;
        Ok(())
    }

    fn customer_pays(&mut self, r: usize, c: usize) -> Result<()> {
        let id = self.customers[c].id;
        let (balance, limit): (i64, i64) =
            self.conn.query_row("SELECT balance, credit_limit FROM customer WHERE id = ?1", [id], |x| Ok((x.get(0)?, x.get(1)?)))?;
        // The customers over their limit only pay a little at a time and stay over it.
        let payable = if self.customers[c].over { balance - limit - 50_000 } else { balance };
        if payable < 10_000 {
            return Ok(());
        }
        let share = if self.customers[c].over { 0.5 } else { [1.0, 0.5, 0.7, 0.3][self.rng.below(4)] };
        let amount = round_to((payable as f64 * share) as i64, 10_000).clamp(10_000, payable);
        let op = self.regs[r].op;
        call(self.conn, &self.users[op], "customer_payment", json!({ "customer_id": id, "amount": amount, "method": "cash", "note": null }))?;
        Ok(())
    }

    fn cash_out(&mut self, r: usize) -> Result<()> {
        let op = self.regs[r].op;
        let (amount, reason) = [(150_000, "Achat sacs et rouleaux de caisse"), (200_000, "Achat produits d'entretien"), (100_000, "Transport livraison")]
            [self.rng.below(3)];
        let mut args = json!({ "kind": "out", "amount": amount, "reason": reason });
        if !self.users[op].can("cash.movement") {
            args["approval"] = approval(self.conn, &self.users[op], "cash.movement", MANAGER_PIN)?;
        }
        call(self.conn, &self.users[op], "cash_movement", args)?;
        Ok(())
    }

    // Resellers buy cartons at wholesale prices; companies take water, coffee and sugar on account.
    fn big_buyer(&mut self, r: usize, c: usize) -> Result<Option<i64>> {
        let s = self.regs[r].store;
        let kind = self.customers[c].kind;
        let lines = if kind == "company" {
            let mut lines = vec![];
            for (name, qty) in [("Eau minérale Ifri 1,5 L", 24.0), ("Café moulu Facto 250 g", 4.0), ("Sucre en morceaux Skor 1 kg", 3.0),
                                ("Thé vert de Chine 250 g", 2.0), ("Papier toilette x6", 2.0)] {
                if let Some(it) = self.items.iter().find(|i| i.name == name) {
                    if qty_in_store(self.conn, it.pid, self.stores[s])? >= qty {
                        lines.push(LineIn { product_id: it.pid, qty, label_total: None, label: None, price: None, discount: 0 });
                    }
                }
            }
            lines
        } else {
            let n = self.rng.range(4, 9) as usize;
            let mut lines = self.basket(s, n, true)?;
            lines.retain(|l| self.items.iter().any(|i| i.pid == l.product_id && !matches!(i.q, Q::Kg(..)) && i.cat != "boulangerie"));
            lines
        };
        self.sell(r, Some(c), lines)
    }

    // ---------- one day ----------

    fn run_day(&mut self, day: NaiveDate, now: Option<NaiveDateTime>) -> Result<()> {
        let conn = self.conn;
        let last = now.is_some();
        let limit = now.unwrap_or_else(|| at(day, hm(23, 59)));
        let days_left = (self.today - day).num_days();
        if days_left == 14 {
            // Supplier out of stock for a few articles: they fall under their minimum ("À commander").
            for name in ["Riz basmati 1 kg", "Lentilles 1 kg", "Thon à l'huile 160 g", "Liquide vaisselle Nadhif 1 L",
                         "Café soluble 100 g", "Mayonnaise 250 g"] {
                if let Some(it) = self.items.iter_mut().find(|i| i.name == name) {
                    it.stop_from = Some(day);
                }
            }
        }
        if limit >= at(day, hm(6, 30)) {
            self.deliveries(day, false)?;
        }
        self.back_office_morning(day)?;
        if last {
            // Today: only the first register is open, with a few tickets so far.
            let open_at = at(day, hm(8, 0)).min(limit - Duration::minutes(90)).max(at(day, 60));
            self.partial_inventory(day, (open_at - Duration::minutes(15)).max(at(day, 0)))?;
            self.open(0, open_at)?;
            let span = (limit - open_at).num_seconds().max(0);
            let n = (span / 900).clamp(0, 14);
            let mut times: Vec<i64> = (0..n).map(|_| self.rng.range(60, span.max(61) - 60)).collect();
            times.sort();
            for (k, t) in times.into_iter().enumerate() {
                db::set_clock(Some(open_at + Duration::seconds(t)));
                if k == 3 {
                    self.hold(0, open_at + Duration::seconds(t))?;
                    self.held.clear();
                } else {
                    self.ordinary_ticket(0, day)?;
                }
            }
            return Ok(());
        }
        let friday = day.weekday() == Weekday::Fri;
        let factor = match day.weekday() {
            Weekday::Fri => 1.3,
            Weekday::Sat => 1.25,
            Weekday::Thu => 1.1,
            _ => 1.0,
        };
        let base = if self.nstores > 1 { [118.0, 74.0, 92.0] } else { [128.0, 108.0, 0.0] };
        let factor = factor * season(day);
        let mut events: Vec<(i64, usize, u8, usize)> = vec![];
        for r in 0..self.regs.len() {
            let n = ((base[r] * factor * (0.85 + self.rng.f() * 0.3)) as i64).clamp(60, 200);
            for _ in 0..n {
                events.push((ticket_time(&mut self.rng, friday), r, 0, 0));
            }
            let extra = |rng: &mut Rng, p: f64| rng.chance(p);
            if extra(&mut self.rng, 0.22) {
                events.push((ticket_time(&mut self.rng, friday), r, 1, 0));
            }
            if extra(&mut self.rng, 0.2) {
                events.push((ticket_time(&mut self.rng, friday), r, 2, 0));
            }
            if extra(&mut self.rng, 0.1) {
                events.push((ticket_time(&mut self.rng, friday), r, 3, 0));
            }
            if extra(&mut self.rng, 0.3) {
                events.push((ticket_time(&mut self.rng, friday), r, 4, 0));
            }
            if (r == 2 && day.weekday() == Weekday::Sun) || (r == 0 && day.day() % 10 == 5) || (r == 1 && self.nstores == 1 && day.day() % 10 == 0) {
                events.push((hm(16, 30), r, 5, 0));
            }
        }
        let dn = (day - self.start).num_days();
        for c in 0..self.customers.len() {
            let cu = &self.customers[c];
            let r = if cu.store == 1 && self.regs.len() > 2 { 2 } else { (c % 2) as usize };
            match cu.kind {
                "person" if cu.credit && (dn + c as i64) % cu.pay_every == 0 => events.push((ticket_time(&mut self.rng, friday), r, 6, c)),
                "reseller" if (dn + c as i64 * 2) % 4 == 0 => events.push((hm(9, 30) + c as i64 * 600, r, 7, c)),
                "company" if day.weekday() == Weekday::Mon || (day.weekday() == Weekday::Wed && c % 2 == 0) => {
                    events.push((hm(10, 15) + c as i64 * 900, 0, 7, c))
                }
                _ => {}
            }
        }
        events.sort_by_key(|e| e.0);
        for r in 0..self.regs.len() {
            self.open(r, at(day, hm(7, 50) + r as i64 * 120))?;
        }
        let mut company_sales = vec![];
        for (t, r, kind, c) in events {
            let when = at(day, t);
            let due: Vec<(NaiveDateTime, usize, i64)> = self.held.iter().copied().filter(|h| h.0 <= when).collect();
            self.held.retain(|h| h.0 > when);
            for (ht, hr, id) in due {
                db::set_clock(Some(ht));
                self.resume(hr, id)?;
            }
            db::set_clock(Some(when));
            match kind {
                0 => self.ordinary_ticket(r, day)?,
                1 => self.refund(r)?,
                2 => self.guarded(r, "pos.cancel_sale")?,
                3 => self.guarded(r, "pos.delete_line")?,
                4 => self.hold(r, when)?,
                5 => self.cash_out(r)?,
                6 => self.customer_pays(r, c)?,
                _ => {
                    if let Some(id) = self.big_buyer(r, c)? {
                        if self.customers[c].kind == "company" {
                            company_sales.push(id);
                        }
                    }
                }
            }
        }
        for (ht, hr, id) in std::mem::take(&mut self.held) {
            db::set_clock(Some(ht.min(at(day, hm(20, 55)))));
            self.resume(hr, id)?;
        }
        if days_left == 1 {
            self.negative_example(day)?;
        }
        for r in 0..self.regs.len() {
            self.close(r, at(day, hm(21, 5) + r as i64 * 240))?;
        }
        if !self.invoice_done && dn >= 10 {
            for sale in company_sales {
                let refunded: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM sale WHERE origin_id = ?1)", [sale], |x| x.get(0))?;
                if !refunded {
                    db::set_clock(Some(at(day, hm(21, 30))));
                    call(conn, &self.users[0], "customer_invoice", json!({ "sale_id": sale }))?;
                    self.invoice_done = true;
                    break;
                }
            }
        }
        self.back_office_evening(day)?;
        Ok(())
    }

    // One article sold beyond its stock at Kouba (the till allows it): a negative stock to show.
    fn negative_example(&mut self, day: NaiveDate) -> Result<()> {
        let s = self.nstores - 1;
        let Some(i) = self.items.iter().position(|i| i.name == "Mayonnaise 250 g") else { return Ok(()) };
        let pid = self.items[i].pid;
        let have = qty_in_store(self.conn, pid, self.stores[s])?;
        db::set_clock(Some(at(day, hm(20, 40))));
        let qty = have.max(0.0).floor() + 2.0;
        self.sell(self.regs.len() - 1, None, vec![LineIn { product_id: pid, qty, label_total: None, label: None, price: None, discount: 0 }])?;
        Ok(())
    }

    fn back_office_morning(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let left = (self.today - day).num_days();
        let total = (self.today - self.start).num_days();
        let dn = total - left;
        db::set_clock(Some(at(day, hm(7, 15))));
        // Promotions, each created on its first day.
        let promo = |name: &str, kind: &str, value: i64, buy: i64, free: i64, bundle: i64, from: NaiveDate, to: Option<NaiveDate>,
                     days: Option<&str>, targets: Value| {
            json!({ "promotion": { "id": null, "name": name, "kind": kind, "value": value, "buy_qty": buy, "free_qty": free,
                "bundle_qty": bundle, "date_from": from.to_string(), "date_to": to.map(|d| d.to_string()), "days": days,
                "time_from": null, "time_to": null, "active": true, "store_ids": [], "targets": targets } })
        };
        let brand = |n: &str| -> Result<i64> { Ok(conn.query_row("SELECT id FROM brand WHERE name = ?1", [n], |r| r.get(0))?) };
        let pid = |n: &str| self.items.iter().find(|i| i.name == n).map_or(0, |i| i.pid);
        if dn == 3 {
            let to = day + Duration::days(15.min(left - 2).max(1));
            let name = if matches!(day.month(), 2..=4) { "Ramadan : -15 % sur les biscuits" } else { "Rentrée : -15 % sur les biscuits" };
            call(conn, &self.users[0], "save_promotion", promo(name, "percent", 1_500, 0, 0, 0, day, Some(to), None,
                json!([{ "kind": "category", "target_id": self.cats["biscuits"] }])))?;
        }
        if dn == 5 {
            call(conn, &self.users[0], "save_promotion", promo("Pack de 6 Ifri 1,5 L à 220 DA", "bundle", 22_000, 0, 0, 6, day, None, None,
                json!([{ "kind": "product", "target_id": pid("Eau minérale Ifri 1,5 L") }])))?;
        }
        if dn == total / 3 {
            call(conn, &self.users[0], "save_promotion", promo("3 pour 2 sur les yaourts Soummam", "buy_get", 0, 2, 1, 0, day,
                Some(self.today + Duration::days(20)), None, json!([{ "kind": "brand", "target_id": brand("Soummam")? }])))?;
        }
        if left == 30.min(total - 6) {
            call(conn, &self.users[0], "save_promotion", promo("Week-end : -20 DA sur Hamoud Boualem 2 L", "amount", 2_000, 0, 0, 0, day,
                Some(self.today + Duration::days(30)), Some("56"), json!([{ "kind": "brand", "target_id": brand("Hamoud Boualem")? }])))?;
        }
        if left == 20.min(total - 7) {
            call(conn, &self.users[0], "save_promotion", promo("-10 % sur le café", "percent", 1_000, 0, 0, 0, day,
                Some(self.today + Duration::days(10)), None, json!([{ "kind": "category", "target_id": self.cats["cafe"] }])))?;
        }
        // Long history: one promotion of the month (two weeks), and a monthly order to the oil and sugar maker.
        if total > 75 && day.day() == 2 && left > 20 {
            let (name, cat, pct) = [("Huiles", "huile", 800), ("Pâtes et couscous", "pates", 1_000), ("Conserves", "conserves", 1_200),
                                    ("Jus", "jus", 1_000), ("Entretien", "entretien", 1_500), ("Hygiène", "hygiene", 1_000),
                                    ("Produits laitiers", "laitiers", 800), ("Épices", "epices", 1_500), ("Biscuits", "biscuits", 1_200)]
                [day.month() as usize % 9];
            let label = format!("Promo du mois {} : -{} % {}", day.format("%m/%Y"), pct / 100, name.to_lowercase());
            call(conn, &self.users[0], "save_promotion", promo(&label, "percent", pct, 0, 0, 0, day, Some(day + Duration::days(13)), None,
                json!([{ "kind": "category", "target_id": self.cats[cat] }])))?;
        }
        monthly_expenses(self.conn, &self.users[0], day, self.today, 120_000, 230_000)?;
        if total > 75 && day.day() == 10 && left > 10 {
            self.order_monthly(day)?;
        }
        if total > 75 && day.day() == 12 && left > 10 {
            self.receive_monthly(day)?;
        }
        // Thursday: supplier payments.
        if day.weekday() == Weekday::Thu {
            self.supplier_payments(day)?;
        }
        // The cream that nobody bought at Kouba: one expired lot left on the shelf.
        if left == 12 {
            if let Some(it) = self.items.iter().find(|i| i.name == "Crème fraîche Soummam 20 cl") {
                let line = (it.pid, 6.0, it.cost, Some(format!("L{}KB", day.format("%y%m%d"))), Some((self.today - Duration::days(2)).to_string()));
                db::set_clock(Some(at(day, hm(7, 20))));
                self.receipt(4, self.nstores - 1, 1, day, &[line], &[])?;
            }
        }
        // A short-dated lot of petit-suisse that does not sell in time: written off once its date is past.
        if left == 18 {
            if let Some(it) = self.items.iter().find(|i| i.name == "Petit-suisse Ramdy x6") {
                let line = (it.pid, 40.0, it.cost * 70 / 100, Some(format!("L{}PS", day.format("%y%m%d"))), Some((day + Duration::days(2)).to_string()));
                db::set_clock(Some(at(day, hm(7, 21))));
                self.receipt(4, 0, 1, day, &[line], &[])?;
            }
        }
        if left == 14 {
            db::set_clock(Some(at(day, hm(7, 26))));
            let old = std::mem::replace(&mut self.users[4].store_id, Some(self.stores[0]));
            call(conn, &self.users[4], "lots_remove_expired", Value::Null)?;
            self.users[4].store_id = old;
        }
        // Short-dated dairy taken at a discount: a few lots close to their expiry date today.
        if left == 5 {
            let mut lines = vec![];
            for (name, qty, days) in [("Camembert Le Berbère 250 g", 30.0, 3), ("Danette chocolat 100 g", 40.0, 2), ("Petit-suisse Ramdy x6", 30.0, 5)] {
                if let Some(it) = self.items.iter().find(|i| i.name == name) {
                    let code = format!("L{}CD", day.format("%y%m%d"));
                    lines.push((it.pid, qty, it.cost * 80 / 100, Some(code), Some((self.today + Duration::days(days)).to_string())));
                }
            }
            db::set_clock(Some(at(day, hm(7, 22))));
            self.receipt(4, 0, 1, day, &lines, &[])?;
        }
        // Dairy close to its date is marked down: the window of the dairy is 3 days (every other lot: the global setting).
        if dn == 0 {
            call(conn, &self.users[1], "markdown_settings_save", json!({ "days": 7, "categories": [{ "category_id": self.cats["laitiers"], "days": 3 }] }))?;
        }
        // Now and then a dairy lot bought short-dated, at a discount, in the main shop.
        if dn % 12 == 7 && left > 5 {
            let name = ["Lben Hodna 1 L", "Raïb Hodna 1 L", "Danette chocolat 100 g", "Petit-suisse Ramdy x6"][(dn / 12) as usize % 4];
            if let Some(it) = self.items.iter().find(|i| i.name == name) {
                let line = (it.pid, 24.0, it.cost * 75 / 100, Some(format!("L{}DC", day.format("%y%m%d"))), Some((day + Duration::days(4)).to_string()));
                db::set_clock(Some(at(day, hm(7, 18))));
                self.receipt(4, 0, 1, day, &[line], &[])?;
            }
        }
        if dn % 2 == 0 {
            self.markdowns(day)?;
        }
        // Sunday: the out-of-date lots leave the shelves (the forgotten cream of Kouba stays for its last two weeks).
        if day.weekday() == Weekday::Sun {
            db::set_clock(Some(at(day, hm(7, 25))));
            for s in 0..self.nstores {
                if s == self.nstores - 1 && left <= 14 {
                    continue;
                }
                let old = std::mem::replace(&mut self.users[4].store_id, Some(self.stores[s]));
                call(conn, &self.users[4], "lots_remove_expired", Value::Null)?;
                self.users[4].store_id = old;
            }
        }
        // The drinks distributor's year-end discount, as a credit note without goods.
        if left == 9 {
            db::set_clock(Some(at(day, hm(11, 0))));
            call(conn, &self.users[0], "supplier_credit_add", json!({ "credit": {
                "supplier_id": self.suppliers[4], "date": day.to_string(), "number": format!("AV-{}-01", day.format("%y%m")),
                "reason": "year_end", "note": "Remise de fin d'année sur le volume", "amount_ht": 1_200_000, "tva_rate": 19 } }))?;
        }
        // The partly received purchase order (grocery wholesaler).
        if left == 6 {
            self.order_partial(day)?;
        }
        if left == 3 {
            self.receive_partial(day)?;
        }
        if left == 0 {
            self.zakat(day)?;
        }
        Ok(())
    }

    // The manager marks down the dairy lots in their last days (30 %, then 50 % on the last day), in each shop.
    fn markdowns(&mut self, day: NaiveDate) -> Result<()> {
        db::set_clock(Some(at(day, hm(7, 30))));
        for s in 0..self.nstores {
            let old = std::mem::replace(&mut self.users[1].store_id, Some(self.stores[s]));
            let list = call(self.conn, &self.users[1], "markdown_list", Value::Null)?;
            let mut lots = vec![];
            for v in list.as_array().cloned().unwrap_or_default() {
                let left = v["days_left"].as_i64().unwrap_or(i64::MAX);
                let want = if left <= 1 { 50.0 } else { 30.0 };
                if left > 3 || v["category"].as_str() != Some("Produits laitiers") || v["markdown_pct"].as_f64().is_some_and(|p| p >= want) {
                    continue;
                }
                let lot = v["lot_id"].as_i64().unwrap_or(0);
                match call(self.conn, &self.users[1], "markdown_set", json!({ "lot_id": lot, "pct": want, "price": null })) {
                    Ok(_) => lots.push(lot),
                    Err(e) if e.to_string().contains("bad_markdown") => {}
                    Err(e) => return Err(e),
                }
            }
            if !lots.is_empty() {
                call(self.conn, &self.users[1], "markdown_labels", json!({ "lot_ids": lots }))?;
            }
            self.users[1].store_id = old;
        }
        Ok(())
    }

    // The storekeeper prints the shelf labels waiting in the queue and puts them on the shelves.
    fn print_labels(&mut self, day: NaiveDate, evening: bool) -> Result<()> {
        db::set_clock(Some(at(day, if evening { hm(21, 35) } else { hm(7, 45) })));
        for s in 0..self.nstores {
            let old = std::mem::replace(&mut self.users[4].store_id, Some(self.stores[s]));
            let queue = call(self.conn, &self.users[4], "label_queue", Value::Null)?;
            let ids: Vec<i64> = queue.as_array().cloned().unwrap_or_default().iter().filter_map(|r| r["product_id"].as_i64()).collect();
            if !ids.is_empty() {
                call(self.conn, &self.users[4], "label_data", json!({ "product_ids": ids }))?;
                call(self.conn, &self.users[4], "labels_printed", json!({ "product_ids": ids }))?;
            }
            self.users[4].store_id = old;
        }
        Ok(())
    }

    fn back_office_evening(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let left = (self.today - day).num_days();
        // Saturday: labels of the week's new prices (the last week's stay in the queue, to show it).
        if day.weekday() == Weekday::Sat && left > 7 {
            self.print_labels(day, true)?;
        }
        db::set_clock(Some(at(day, hm(21, 40))));
        // Breakage and out-of-date goods, by the storekeeper.
        if (day - self.start).num_days() % 9 == 4 {
            let s = day.day() as usize % self.nstores;
            let (name, reason, qty) = [("Hamoud Boualem 2 L Selecto", "breakage", 1.0), ("Eau minérale Ifri 1,5 L", "breakage", 2.0),
                                       ("Yaourt nature Danone 110 g", "expired", 4.0), ("Lben Hodna 1 L", "expired", 2.0),
                                       ("Sacs poubelle x20", "internal_use", 1.0)][self.rng.below(5)];
            if let Some(it) = self.items.iter().find(|i| i.name == name) {
                let pid = it.pid;
                if qty_in_store(conn, pid, self.stores[s])? >= qty {
                    let old = std::mem::replace(&mut self.users[4].store_id, Some(self.stores[s]));
                    call(conn, &self.users[4], "stock_adjust", json!({ "product_id": pid, "qty": qty, "reason": reason }))?;
                    self.users[4].store_id = old;
                }
            }
        }
        // Companies pay their account by transfer at the end of the month.
        if day.day() == 28 {
            for c in 0..self.customers.len() {
                if self.customers[c].kind == "company" || self.customers[c].kind == "reseller" {
                    let id = self.customers[c].id;
                    let balance: i64 = conn.query_row("SELECT balance FROM customer WHERE id = ?1", [id], |x| x.get(0))?;
                    if balance > 0 {
                        let method = if self.customers[c].kind == "company" { "transfer" } else { "cash" };
                        call(conn, &self.users[0], "customer_payment", json!({ "customer_id": id, "amount": balance, "method": method,
                            "note": "Règlement du mois" }))?;
                    }
                }
            }
        }
        // Full counts: one a month before today, and every quarter end on a long history.
        let quarter_end = matches!(day.month(), 3 | 6 | 9) && (day + Duration::days(1)).day() == 1 && left > 40;
        if left == 25 || quarter_end {
            self.inventory(day)?;
        }
        if left == 20 && self.nstores > 1 {
            self.transfer(day)?;
        }
        if left == 1 {
            self.order_sent(day)?;
        }
        Ok(())
    }

    // ---------- one-off back-office work ----------

    // Shelf places: one aisle per main category (R1 grocery, R2 fresh…), one shelf per sub-category, in both stores.
    fn shelves(&mut self) -> Result<()> {
        let conn = self.conn;
        let tops: Vec<&str> = CATEGORIES.iter().filter(|c| c.1.is_empty()).map(|c| c.0).collect();
        let place = |cat: &str| -> String {
            let (top, sub) = match CATEGORIES.iter().find(|c| c.0 == cat) {
                Some(c) if !c.1.is_empty() => (c.1, cat),
                _ => (cat, ""),
            };
            let aisle = tops.iter().position(|t| *t == top).unwrap_or(0) + 1;
            let shelf = CATEGORIES.iter().filter(|c| c.1 == top).position(|c| c.0 == sub).map_or(1, |i| i + 1);
            format!("R{aisle}-E{shelf}")
        };
        let mut groups: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        for it in &self.items {
            groups.entry(place(it.cat)).or_default().push(it.pid);
        }
        for s in 0..self.nstores {
            let old = std::mem::replace(&mut self.users[4].store_id, Some(self.stores[s]));
            for (shelf, ids) in &groups {
                call(conn, &self.users[4], "shelf_save", json!({ "product_ids": ids, "shelf": shelf }))?;
            }
            self.users[4].store_id = old;
        }
        Ok(())
    }

    // The lines of an inventory with their expected quantity (read by the admin: the count is blind).
    fn inventory_lines(&self, id: &Value) -> Result<Vec<Value>> {
        let inv = call(self.conn, &self.users[0], "inventory_get", json!({ "id": id }))?;
        Ok(inv["lines"].as_array().cloned().unwrap_or_default())
    }

    // Full count of Bab Ezzouar after closing time, by the storekeeper and the manager, validated by the manager.
    fn inventory(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(21, 45))));
        let s = 0;
        let store = Some(self.stores[s]);
        let old = [std::mem::replace(&mut self.users[0].store_id, store), std::mem::replace(&mut self.users[1].store_id, store),
                   std::mem::replace(&mut self.users[4].store_id, store)];
        let id = call(conn, &self.users[1], "inventory_create", json!({ "inventory": {
            "name": format!("Inventaire complet {}", day.format("%m/%Y")), "scope": "full", "blind": true } }))?;
        for (k, l) in self.inventory_lines(&id)?.iter().enumerate() {
            let expected = l["expected"].as_f64().unwrap_or(0.0);
            let gap = match k % 23 {
                1 => -1.0,
                9 if k % 2 == 1 => -2.0,
                14 if k < 60 => 1.0,
                _ => 0.0,
            };
            let who = if k % 3 == 2 { 1 } else { 4 };
            let device = if who == 1 { "PC Caisse 1" } else { "Téléphone Android" };
            db::set_clock(Some(at(day, hm(21, 46)) + Duration::seconds(k as i64 * 6)));
            call(conn, &self.users[who], "inventory_count", json!({ "id": id, "product_id": l["product_id"], "lot_id": l["lot_id"],
                "qty": (expected + gap).max(0.0), "mode": "add", "device": device, "zone": l["shelf"] }))?;
        }
        db::set_clock(Some(at(day, hm(23, 15))));
        call(conn, &self.users[1], "inventory_validate", json!({ "id": id, "not_counted": "keep" }))?;
        [self.users[0].store_id, self.users[1].store_id, self.users[4].store_id] = old;
        Ok(())
    }

    // Today: the weekly count of the drinks aisle (R3) started before opening; a few lines counted by two people.
    fn partial_inventory(&mut self, day: NaiveDate, start: NaiveDateTime) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(start));
        let store = Some(self.stores[0]);
        let old = [std::mem::replace(&mut self.users[0].store_id, store), std::mem::replace(&mut self.users[1].store_id, store),
                   std::mem::replace(&mut self.users[4].store_id, store)];
        let id = call(conn, &self.users[1], "inventory_create", json!({ "inventory": {
            "name": format!("Rayon boissons {}", day.format("%d/%m")), "scope": "zones", "zones": ["R3"], "blind": true } }))?;
        let lines = self.inventory_lines(&id)?;
        let counts: [(usize, usize, f64); 6] = [(0, 4, 0.0), (1, 4, -1.0), (2, 4, 0.0), (3, 1, 0.0), (4, 1, -2.0), (5, 4, 0.0)];
        for (n, (k, who, gap)) in counts.into_iter().enumerate() {
            let device = "Téléphone Android";
            let Some(l) = lines.get(k) else { break };
            db::set_clock(Some(start + Duration::seconds(60 + n as i64 * 50)));
            let total = (l["expected"].as_f64().unwrap_or(0.0) + gap).max(0.0).floor();
            // Line 2 is counted by both: the storekeeper the front of the shelf, the manager the reserve.
            let parts = if k == 2 && total >= 2.0 { vec![(4, total - 1.0), (1, 1.0)] } else { vec![(who, total)] };
            for (who, qty) in parts {
                let device = if who == 1 { "Téléphone iPhone" } else { device };
                if qty > 0.0 {
                    call(conn, &self.users[who], "inventory_count", json!({ "id": id, "product_id": l["product_id"], "lot_id": l["lot_id"],
                        "qty": qty, "mode": "add", "device": device, "zone": l["shelf"] }))?;
                }
            }
        }
        // A wrong scan, undone at once.
        if let Some(l) = lines.get(6) {
            db::set_clock(Some(start + Duration::seconds(400)));
            call(conn, &self.users[4], "inventory_count", json!({ "id": id, "product_id": l["product_id"], "qty": 1, "mode": "add",
                "device": "Téléphone Android", "zone": l["shelf"] }))?;
            call(conn, &self.users[4], "inventory_undo", json!({ "id": id }))?;
        }
        [self.users[0].store_id, self.users[1].store_id, self.users[4].store_id] = old;
        Ok(())
    }

    fn transfer(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(21, 50))));
        let mut lines = vec![];
        for (name, qty) in [("Huile Elio 5 L", 6.0), ("Café moulu Facto 250 g", 12.0), ("Couches Molfix Taille 4", 3.0), ("Lessive en poudre Isis 1 kg", 6.0)] {
            if let Some(it) = self.items.iter().find(|i| i.name == name) {
                if qty_in_store(conn, it.pid, self.stores[0])? >= qty + 5.0 {
                    lines.push(json!({ "product_id": it.pid, "qty": qty }));
                }
            }
        }
        if lines.is_empty() {
            return Ok(());
        }
        let old = std::mem::replace(&mut self.users[4].store_id, Some(self.stores[0]));
        let id = call(conn, &self.users[4], "transfer_save", json!({ "transfer": { "id": null, "to_store_id": self.stores[1],
            "note": "Réassort Kouba", "lines": lines } }))?;
        call(conn, &self.users[4], "transfer_send", json!({ "id": id }))?;
        db::set_clock(Some(at(day + Duration::days(1), hm(6, 0))));
        self.users[4].store_id = Some(self.stores[1]);
        call(conn, &self.users[4], "transfer_receive", json!({ "id": id }))?;
        self.users[4].store_id = old;
        Ok(())
    }

    fn order_lines(&self, sup: usize, n: usize) -> Vec<Value> {
        self.items
            .iter()
            .filter(|i| i.supplier == sup && i.demand[0] > 0.0)
            .take(n)
            .map(|i| json!({ "product_id": i.pid, "qty": (i.demand[0] * 10.0 / i.pack).ceil().max(1.0) * i.pack, "unit_price": i.cost }))
            .collect()
    }

    // Grocery wholesaler: ordered six days ago, half of it delivered three days ago.
    fn order_partial(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(7, 25))));
        let lines = self.order_lines(5, 8);
        let id = call(conn, &self.users[0], "po_save", json!({ "order": { "id": null, "supplier_id": self.suppliers[5],
            "expected_date": (day + Duration::days(3)).to_string(), "note": "Commande hebdomadaire épicerie", "lines": lines } }))?;
        call(conn, &self.users[0], "po_send", json!({ "id": id }))?;
        Ok(())
    }

    fn receive_partial(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let po: Option<i64> = conn
            .query_row("SELECT id FROM purchase_order WHERE state = 'sent' AND supplier_id = ?1 ORDER BY id LIMIT 1", [self.suppliers[5]], |r| r.get(0))
            .optional()?;
        let Some(po) = po else { return Ok(()) };
        db::set_clock(Some(at(day, hm(9, 10))));
        let old = std::mem::replace(&mut self.users[4].store_id, Some(self.stores[0]));
        let rid = call(conn, &self.users[4], "po_receive", json!({ "id": po }))?.as_i64().unwrap_or(0);
        let receipt = crate::stock::get_receipt(conn, self.stores[0], rid)?;
        let lines: Vec<Value> = receipt["lines"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(k, l)| {
                let qty = l["qty"].as_f64().unwrap_or(0.0);
                let got = if k % 2 == 0 { qty } else if k % 3 == 0 { (qty / 2.0).floor() } else { 0.0 };
                json!({ "product_id": l["product_id"], "qty": got, "unit_cost": l["price"], "tva_rate": l["tva_rate"],
                        "order_line_id": l["order_line_id"], "lot_code": null, "expiry": null })
            })
            .collect();
        call(conn, &self.users[4], "receipt_save", json!({ "receipt": { "id": rid, "supplier_id": self.suppliers[5], "supplier": null,
            "reference": format!("BL-{}-PO{po}", day.format("%y%m%d")), "invoice_number": null, "invoice_date": null, "lines": lines } }))?;
        call(conn, &self.users[4], "receipt_validate", json!({ "id": rid }))?;
        self.users[4].store_id = old;
        Ok(())
    }

    // Monthly order of oil and sugar in pallets, received complete two days later with its invoice.
    fn order_monthly(&mut self, day: NaiveDate) -> Result<()> {
        db::set_clock(Some(at(day, hm(10, 0))));
        let lines = self.order_lines(0, 4);
        let id = call(self.conn, &self.users[0], "po_save", json!({ "order": { "id": null, "supplier_id": self.suppliers[0],
            "expected_date": (day + Duration::days(2)).to_string(), "note": "Commande mensuelle palettes", "lines": lines } }))?;
        call(self.conn, &self.users[0], "po_send", json!({ "id": id }))?;
        Ok(())
    }

    fn receive_monthly(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let po: Option<i64> = conn
            .query_row("SELECT id FROM purchase_order WHERE state = 'sent' AND supplier_id = ?1 ORDER BY id LIMIT 1", [self.suppliers[0]], |r| r.get(0))
            .optional()?;
        let Some(po) = po else { return Ok(()) };
        db::set_clock(Some(at(day, hm(8, 40))));
        let old = std::mem::replace(&mut self.users[4].store_id, Some(self.stores[0]));
        let rid = call(conn, &self.users[4], "po_receive", json!({ "id": po }))?.as_i64().unwrap_or(0);
        let receipt = crate::stock::get_receipt(conn, self.stores[0], rid)?;
        let lines: Vec<Value> = receipt["lines"].as_array().cloned().unwrap_or_default().iter()
            .map(|l| json!({ "product_id": l["product_id"], "qty": l["qty"], "unit_cost": l["price"], "tva_rate": l["tva_rate"],
                             "order_line_id": l["order_line_id"], "lot_code": null, "expiry": null }))
            .collect();
        call(conn, &self.users[4], "receipt_save", json!({ "receipt": { "id": rid, "supplier_id": self.suppliers[0], "supplier": null,
            "reference": format!("BL-{}-PO{po}", day.format("%y%m%d")),
            "invoice_number": format!("FC-{}-{po:03}", day.format("%Y%m")), "invoice_date": day.to_string(), "lines": lines } }))?;
        call(conn, &self.users[4], "receipt_validate", json!({ "id": rid }))?;
        self.users[4].store_id = old;
        Ok(())
    }

    // Cevital: ordered yesterday evening, expected in two days.
    fn order_sent(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(21, 55))));
        let lines = self.order_lines(0, 5);
        let id = call(conn, &self.users[0], "po_save", json!({ "order": { "id": null, "supplier_id": self.suppliers[0],
            "expected_date": (self.today + Duration::days(2)).to_string(), "note": "Huile et sucre", "lines": lines } }))?;
        call(conn, &self.users[0], "po_send", json!({ "id": id }))?;
        Ok(())
    }

    fn zakat(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(7, 35))));
        let pre = call(conn, &self.users[0], "rep_zakat_prefill", Value::Null)?;
        call(conn, &self.users[0], "rep_zakat_save", json!({ "input": {
            "date": day.to_string(), "gold_price": 2_350_000,
            "stock_value": pre["stock_value"], "cash": pre["cash"], "bank": 180_000_000, "receivables": pre["receivables"],
            "other_assets": 0, "supplier_debts": pre["supplier_debts"], "other_debts": 25_000_000,
            "note": "Calcul de l'année (démonstration)" } }))?;
        Ok(())
    }

    // Labels to scan at the till: weight labels (21…) and price labels (23…, in dinars).
    fn scale_labels(&self) -> Result<Vec<String>> {
        let mut out = vec![];
        for (name, grams) in [("Olives vertes", 450), ("Tomates", 1_250), ("Fromage rouge Edam à la coupe", 320)] {
            if let Some(it) = self.items.iter().find(|i| i.name == name) {
                let code = catalog::ean13(&format!("21{}{grams:05}", it.scale.clone().unwrap_or_default()));
                out.push(format!("{code}  {name}, {:.3} kg (étiquette poids)", grams as f64 / 1000.0));
            }
        }
        for (name, dinars) in [("Cachir poulet Bellat à la coupe", 315), ("Dattes Deglet Nour", 540), ("Bananes", 437)] {
            if let Some(it) = self.items.iter().find(|i| i.name == name) {
                let code = catalog::ean13(&format!("23{}{dinars:05}", it.scale.clone().unwrap_or_default()));
                out.push(format!("{code}  {name}, {dinars} DA (étiquette prix)"));
            }
        }
        Ok(out)
    }
}

// Ramadan 1447 (18 Feb – 19 Mar 2026) fills the evenings, the days before each Eid are the busiest,
// the Eid days themselves are quiet; summer is a little slower (holidays).
fn season(day: NaiveDate) -> f64 {
    let d = |m: u32, dd: u32| NaiveDate::from_ymd_opt(2026, m, dd).unwrap_or(day);
    if day.year() != 2026 {
        return 1.0;
    }
    if (d(3, 17)..=d(3, 19)).contains(&day) || (d(5, 24)..=d(5, 26)).contains(&day) {
        1.45
    } else if (d(3, 20)..=d(3, 21)).contains(&day) || (d(5, 27)..=d(5, 28)).contains(&day) {
        0.45
    } else if (d(2, 18)..=d(3, 16)).contains(&day) {
        1.25
    } else if matches!(day.month(), 7 | 8) {
        0.9
    } else {
        1.0
    }
}

fn sample_qty(rng: &mut Rng, q: Q) -> f64 {
    match q {
        Q::One => {
            let x = rng.f();
            if x < 0.74 { 1.0 } else if x < 0.93 { 2.0 } else if x < 0.98 { 3.0 } else { rng.range(4, 6) as f64 }
        }
        Q::Bread => [1.0, 2.0, 2.0, 3.0, 4.0, 4.0, 5.0, 6.0, 8.0, 10.0][rng.below(10)],
        Q::Milk => [1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 4.0][rng.below(7)],
        Q::Pack(n) => {
            let x = rng.f();
            if x < 0.45 { 1.0 } else if x < 0.65 { 2.0 } else if x < 0.82 { 3.0 } else if x < 0.9 { n / 2.0 } else { n }
        }
        Q::Kg(lo, hi) => ((lo + rng.f() * (hi - lo)) * 1000.0).round() / 1000.0,
    }
}

fn lines_count(rng: &mut Rng) -> usize {
    let x = rng.f();
    let table = [0.2, 0.39, 0.55, 0.68, 0.78, 0.85, 0.9, 0.94, 0.97, 1.0];
    table.iter().position(|t| x < *t).unwrap_or(9) + 1
}

// Seconds after midnight: peaks 11–13 h and 17–20 h; Friday closes for the prayer.
fn ticket_time(rng: &mut Rng, friday: bool) -> i64 {
    const HOURS: [(i64, f64); 13] = [(8, 3.0), (9, 5.0), (10, 7.0), (11, 10.0), (12, 11.0), (13, 7.0), (14, 4.0), (15, 4.0),
                                     (16, 6.0), (17, 9.0), (18, 11.0), (19, 11.0), (20, 6.0)];
    let mut acc = 0.0;
    let cum: Vec<f64> = HOURS
        .iter()
        .map(|(h, w)| {
            acc += if friday && (*h == 12 || *h == 13) { 0.3 } else { *w };
            acc
        })
        .collect();
    let h = HOURS[rng.weighted(&cum)].0;
    hm(h, 0) + rng.range(0, 3599)
}

// What a customer hands over for `due` centimes: the next 100, 500 or 1 000 DA up, sometimes the exact amount.
pub(crate) fn tender(due: i64) -> i64 {
    let due = due + due / 50 + 1_000;
    let step = if due > 200_000 { 100_000 } else if due > 50_000 { 50_000 } else { 10_000 };
    (due + step - 1) / step * step
}

// The moment the demo tests build up to: now, or DEMO_TEST_NOW ("2026-03-01 18:30") to try the generators on another day.
#[cfg(test)]
pub(crate) fn test_now() -> NaiveDateTime {
    std::env::var("DEMO_TEST_NOW")
        .ok()
        .filter(|v| !v.is_empty())
        .map(|v| NaiveDateTime::parse_from_str(&v, "%Y-%m-%d %H:%M").expect("DEMO_TEST_NOW: YYYY-MM-DD HH:MM"))
        .unwrap_or_else(db::local_now)
}

// Checks shared by the month tests of every profile, on what the new features write.
#[cfg(test)]
pub(crate) fn check_new_features(conn: &Connection) {
    let q = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
    // Exchanges: what the returned goods paid is carried over, whole, to the new ticket (voucher on both sides).
    assert_eq!(q("SELECT COUNT(*) FROM sale s JOIN sale r ON r.id = s.origin_id WHERE s.kind = 'sale' AND r.kind = 'refund'
                  AND abs((SELECT COALESCE(SUM(amount), 0) FROM sale_payment WHERE sale_id = s.id AND method = 'voucher'))
                   <> abs((SELECT COALESCE(SUM(amount), 0) FROM sale_payment WHERE sale_id = r.id AND method = 'voucher'))"), 0);
    assert_eq!(q("SELECT COUNT(*) FROM sale s WHERE s.kind = 'sale' AND s.origin_id IS NOT NULL
                  AND NOT EXISTS (SELECT 1 FROM sale r WHERE r.id = s.origin_id AND r.kind = 'refund')"), 0);
    // Reservations: deposits are not sales; a pickup is one sale whose voucher is the deposit, its total the goods.
    assert_eq!(q("SELECT COUNT(*) FROM reservation WHERE (state = 'picked_up') <> (sale_id IS NOT NULL)"), 0);
    assert_eq!(q("SELECT COUNT(*) FROM sale WHERE uid LIKE 'reservation-%'"), q("SELECT COUNT(*) FROM reservation WHERE state = 'picked_up'"));
    assert_eq!(q("SELECT COUNT(*) FROM reservation r WHERE r.state = 'picked_up'
                  AND (SELECT COALESCE(SUM(amount), 0) FROM reservation_payment WHERE reservation_id = r.id)
                   <> (SELECT COALESCE(SUM(amount), 0) FROM sale_payment WHERE sale_id = r.sale_id AND method = 'voucher')"), 0);
    assert_eq!(q("SELECT COUNT(*) FROM reservation r WHERE r.state = 'cancelled' AND r.deposit_outcome = 'refunded'
                  AND (SELECT COALESCE(SUM(amount), 0) FROM reservation_payment WHERE reservation_id = r.id) <> 0"), 0);
    assert_eq!(q("SELECT COUNT(*) FROM sale_payment p JOIN sale s ON s.id = p.sale_id WHERE p.method = 'voucher'
                  AND s.origin_id IS NULL AND s.uid NOT LIKE 'reservation-%' AND s.kind = 'sale'"), 0);
    // Cutting: the cuts carry exactly the cost of the carcasses.
    assert_eq!(q("SELECT COUNT(*) FROM transform t WHERE t.input_cost <> (SELECT COALESCE(SUM(total_cost), 0) FROM transform_line
                  WHERE transform_id = t.id AND kind = 'out')"), 0);
    // Services: sold, never in stock.
    assert_eq!(q("SELECT COUNT(*) FROM stock_move m JOIN product p ON p.id = m.product_id JOIN product_template t ON t.id = p.template_id
                  WHERE t.service = 1"), 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        db::migrate(&conn).unwrap();
        auth::ensure_roles(&conn).unwrap();
        conn
    }

    #[test]
    fn one_month_is_consistent() {
        let conn = fresh_db();
        let now = test_now();
        let s = build_until(&conn, Profile::Essalam, None, 1, 42, now).unwrap();
        assert!(s.sales > 3_000, "{s}");
        assert!(s.refunds > 0 && s.z_reports > 60 && s.open_sessions == 1);
        let q = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        check_new_features(&conn);
        // Dairy marked down near its date, out-of-date lots written off with their reason, breakage.
        assert!(q("SELECT COUNT(*) FROM audit_log WHERE action = 'stock.markdown_set'") > 0);
        assert!(q("SELECT COUNT(*) FROM stock_move WHERE reason = 'expired' AND lot_id <> 0") > 0);

        // Stock: every quant is the sum of its moves, and the product total the sum of its internal quants.
        assert_eq!(q("SELECT COUNT(*) FROM stock_quant q WHERE abs(q.qty - (SELECT COALESCE(SUM(m.qty), 0) FROM stock_move m
                        WHERE m.product_id = q.product_id AND m.location_id = q.location_id AND m.lot_id = q.lot_id)) > 1e-6"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM product p WHERE abs(p.stock_qty - (SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q
                        JOIN location l ON l.id = q.location_id WHERE q.product_id = p.id AND l.kind = 'internal')) > 1e-6"), 0);
        // Inventories: one full count validated, one aisle being counted today by two people.
        assert_eq!(q("SELECT COUNT(*) FROM inventory WHERE state = 'done' AND scope = 'full'"), 1);
        assert_eq!(q("SELECT COUNT(DISTINCT c.user_id) FROM inventory i JOIN inventory_count c ON c.inventory_id = i.id
                      WHERE i.state = 'draft' AND i.scope = 'zones' AND c.undone = 0"), 2);
        // Only the one negative example.
        assert_eq!(q("SELECT COUNT(*) FROM (SELECT SUM(q.qty) s FROM stock_quant q JOIN location l ON l.id = q.location_id
                        WHERE l.kind = 'internal' GROUP BY q.product_id, l.store_id HAVING s < -1e-6)"), 1);

        // Customers: balance = notebook, points = loyalty ledger.
        assert_eq!(q("SELECT COUNT(*) FROM customer c WHERE c.balance <> (SELECT COALESCE(SUM(amount), 0) FROM customer_entry WHERE customer_id = c.id)"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM customer c WHERE c.points <> (SELECT COALESCE(SUM(points), 0) FROM loyalty_entry WHERE customer_id = c.id)"), 0);
        assert!(q("SELECT COUNT(*) FROM customer WHERE balance > credit_limit AND credit_limit > 0") >= 1);
        // Credit sales are in the notebook.
        assert_eq!(q("SELECT (SELECT COALESCE(SUM(p.amount), 0) FROM sale_payment p WHERE p.method = 'credit')
                      - (SELECT COALESCE(SUM(amount), 0) FROM customer_entry WHERE kind IN ('sale', 'refund'))"), 0);

        // Suppliers: balance = opening + receipts on account - payments.
        let suppliers: Vec<i64> = ids(&conn, "SELECT id FROM supplier", []).unwrap();
        let mut owed = 0;
        for id in suppliers {
            let expected: i64 = conn.query_row(
                "SELECT s.opening_balance + COALESCE((SELECT SUM(total) FROM receipt WHERE supplier_id = s.id AND state = 'done'), 0)
                 - COALESCE((SELECT SUM(total) FROM supplier_credit WHERE supplier_id = s.id AND cancelled = 0), 0)
                 - COALESCE((SELECT SUM(amount) FROM supplier_payment WHERE supplier_id = s.id AND cancelled = 0), 0)
                 FROM supplier s WHERE s.id = ?1", [id], |r| r.get(0)).unwrap();
            assert_eq!(crate::purchase::supplier_balance(&conn, id).unwrap(), expected);
            owed += expected.max(0);
        }
        assert!(owed > 0);
        // Invoices: TTC = HT + VAT + stamp; VAT per rate adds up; a credit note, free units and discounts exist.
        assert_eq!(q("SELECT COUNT(*) FROM receipt WHERE state = 'done' AND total <> total_ht + total_tva + stamp"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM receipt r WHERE state = 'done' AND total_tva <> (SELECT COALESCE(SUM(tva), 0) FROM receipt_tax WHERE receipt_id = r.id)"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM supplier_credit"), 1);
        assert!(q("SELECT COUNT(*) FROM receipt_line WHERE free_qty > 0") > 0 && q("SELECT COUNT(*) FROM receipt_line WHERE discount > 0") > 0);
        assert!(q("SELECT COUNT(*) FROM receipt WHERE stamp > 0") > 0 && q("SELECT COUNT(*) FROM receipt WHERE total_tva > 0") > 0);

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
        // Each sale is paid in full.
        assert_eq!(q("SELECT COUNT(*) FROM sale s WHERE s.total <> (SELECT COALESCE(SUM(amount), 0) FROM sale_payment WHERE sale_id = s.id)"), 0);
        // Dates stay in the period and the clock is back to normal.
        assert_eq!(q(&format!("SELECT COUNT(*) FROM sale WHERE date < '{}'", s.from)), 0);
        assert!((db::local_now() - chrono::Local::now().naive_local()).num_seconds().abs() < 5);
        // Deterministic.
        let again = fresh_db();
        let s2 = build_until(&again, Profile::Essalam, None, 1, 42, now).unwrap();
        assert_eq!((s.sales, s.sales_total, s.stock_moves), (s2.sales, s2.sales_total, s2.stock_moves));
    }
}
