// Demo data for six small Algerian shops, from their first day with the software up to now: a neighbourhood
// supérette, a perfume shop, a cosmetics shop (lots and expiry dates), a women's clothing shop (size × colour),
// a bags and accessories shop and a butcher (weighed articles, scale labels, Eid al-Adha sheep).
// Same rules as demo.rs: everything goes through the commands with each user's rights, the business clock moves
// day by day, the same seed gives the same data. One store, one or two tills, the office work done by the owner.
use crate::auth::{self, Ctx, UserInput};
use crate::catalog;
use crate::db::{self, Result};
use crate::demo::{approval, at, call, count, counts_for, ctx_of, hm, ids, monthly_expenses, qty_in_store, round_to, summary, tender,
                  Profile, Rng, Summary};
use crate::till::{self, LineIn};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Weekday};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const MANAGER_PIN: &str = "2222";

pub(crate) fn is_shop(p: Profile) -> bool {
    matches!(p, Profile::Superette | Profile::Parfumerie | Profile::Cosmetiques | Profile::Vetements | Profile::Sacs | Profile::Boucherie)
}

// Name, first store, address, phone, mail.
pub(crate) fn company(p: Profile) -> (&'static str, &'static str, &'static str, &'static str, &'static str) {
    match p {
        Profile::Superette => ("Supérette El Baraka", "El Baraka Bordj El Kiffan", "Cité 600 Logements, Bordj El Kiffan, Alger",
                               "023 81 12 40", "contact@superette-elbaraka.example"),
        Profile::Parfumerie => ("Parfumerie Yasmine", "Yasmine Oran centre", "Rue Larbi Ben M'hidi, Oran", "041 33 25 18",
                                "contact@parfumerie-yasmine.example"),
        Profile::Cosmetiques => ("Cosmétiques Lina Beauty", "Lina Beauty Constantine", "Rue Abane Ramdane, Constantine", "031 92 44 07",
                                 "contact@lina-beauty.example"),
        Profile::Vetements => ("Boutique Nour – Mode femme", "Nour Blida", "Boulevard Larbi Tebessi, Blida", "025 41 63 90",
                               "contact@boutique-nour.example"),
        Profile::Sacs => ("Sacs & Accessoires Dalia", "Dalia Alger Centre", "Rue Hassiba Ben Bouali, Alger Centre, Alger", "023 49 70 16",
                          "contact@dalia-accessoires.example"),
        _ => ("Boucherie El Hadj", "Boucherie El Hadj Sétif", "Cité 1 014 Logements, Sétif", "036 84 21 55", "contact@boucherie-elhadj.example"),
    }
}

fn d26(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, d).unwrap_or_default()
}

// ---------- catalogue ----------

#[derive(Clone, Copy, PartialEq)]
enum Q {
    One,
    Few,
    Bread,
    Milk,
    Pack(f64),
    Kg(f64, f64),
}

// Values of an attribute: (name, price in DA or 0 for the article's price, weight).
type Vals = &'static [(&'static str, i64, f64)];

#[derive(Clone)]
struct Art {
    cat: &'static str,
    brand: &'static str,
    fr: &'static str,
    ar: &'static str,
    tva: i64,
    price: i64,
    margin: i64,
    pop: f64,
    sup: usize,
    q: Q,
    scale: Option<&'static str>,
    lots: Option<i64>,
    max: Option<i64>,
    pack: f64,
    axes: Vec<(&'static str, Vals)>,
    // Prices of the first attribute's values, when each article has its own (perfume sizes).
    p0: Vec<i64>,
    // A collection: its tag, first day on sale, last day it is reordered.
    tag: &'static str,
    from: Option<NaiveDate>,
    until: Option<NaiveDate>,
    // Units kept on the shelf per variant whatever the sales (fashion, perfume).
    keep: f64,
    // Sold apart (the Eid sheep, the gift wrap): never in an ordinary basket.
    special: bool,
    // A service (the gift wrap): no stock, never bought.
    service: bool,
    // A whole carcass or quarter, bought by kg and cut in the shop (never sold as it is).
    carcass: bool,
    // A cut of the carcass of that kind (1 lamb, 2 beef): it comes from the cutting, not from a supplier.
    cut: u8,
}

#[allow(clippy::too_many_arguments)]
fn a(cat: &'static str, brand: &'static str, fr: &'static str, ar: &'static str, tva: i64, price: i64, margin: i64, pop: f64, sup: usize) -> Art {
    Art { cat, brand, fr, ar, tva, price, margin, pop, sup, q: Q::Few, scale: None, lots: None, max: None, pack: 1.0, axes: vec![],
          p0: vec![], tag: "", from: None, until: None, keep: 0.0, special: false, service: false, carcass: false, cut: 0 }
}

impl Art {
    fn kg(mut self, scale: &'static str, lo: f64, hi: f64) -> Self {
        self.scale = Some(scale);
        self.q = Q::Kg(lo, hi);
        self
    }
    fn lots(mut self, days: i64) -> Self {
        self.lots = Some(days);
        self
    }
    fn q(mut self, q: Q) -> Self {
        self.q = q;
        self
    }
    fn pack(mut self, n: f64) -> Self {
        self.pack = n;
        self
    }
    fn max(mut self, da: i64) -> Self {
        self.max = Some(da);
        self
    }
    fn axis(mut self, attr: &'static str, vals: Vals) -> Self {
        self.axes.push((attr, vals));
        self
    }
    fn sizes(mut self, p30: i64, p50: i64, p100: i64) -> Self {
        self.axes.insert(0, ("Contenance", ML));
        self.p0 = vec![p30, p50, p100];
        self.keep = 2.0;
        self
    }
    fn coll(mut self, tag: &'static str, from: Option<NaiveDate>, until: Option<NaiveDate>) -> Self {
        self.tag = tag;
        self.from = from;
        self.until = until;
        self
    }
    fn keep(mut self, n: f64) -> Self {
        self.keep = n;
        self
    }
    fn special(mut self) -> Self {
        self.special = true;
        self
    }
    fn service(mut self) -> Self {
        self.service = true;
        self.special = true;
        self
    }
    fn carcass(mut self) -> Self {
        self.carcass = true;
        self.special = true;
        self
    }
    fn cut(mut self, kind: u8) -> Self {
        self.cut = kind;
        self
    }
}

const ML: Vals = &[("30 ml", 0, 0.3), ("50 ml", 0, 0.37), ("100 ml", 0, 0.33)];
const SML: Vals = &[("S", 0, 0.2), ("M", 0, 0.35), ("L", 0, 0.3), ("XL", 0, 0.15)];
const NUM: Vals = &[("36", 0, 0.1), ("38", 0, 0.22), ("40", 0, 0.26), ("42", 0, 0.22), ("44", 0, 0.13), ("46", 0, 0.07)];
const ABAYA: Vals = &[("52", 0, 0.2), ("54", 0, 0.35), ("56", 0, 0.3), ("58", 0, 0.15)];
const TEINT5: Vals = &[("01 Ivoire", 0, 0.6), ("02 Beige clair", 0, 1.0), ("03 Beige", 0, 1.0), ("04 Sable", 0, 0.7), ("05 Caramel", 0, 0.4)];
const TEINT4: Vals = &[("01 Ivoire", 0, 0.6), ("02 Beige clair", 0, 1.0), ("03 Beige", 0, 1.0), ("04 Sable", 0, 0.7)];
const TEINT3: Vals = &[("02 Beige clair", 0, 1.0), ("03 Beige", 0, 1.0), ("04 Sable", 0, 0.7)];
const LIP5: Vals = &[("Rouge passion", 0, 1.0), ("Nude", 0, 1.0), ("Rose", 0, 0.8), ("Bordeaux", 0, 0.6), ("Corail", 0, 0.4)];
const LIP4: Vals = &[("Rouge passion", 0, 1.0), ("Nude", 0, 1.0), ("Rose", 0, 0.8), ("Bordeaux", 0, 0.6)];
const VERNIS: Vals = &[("Rouge passion", 0, 1.0), ("Nude", 0, 0.8), ("Rose", 0, 0.8), ("Bordeaux", 0, 0.6), ("Noir", 0, 0.5), ("Corail", 0, 0.4)];
const NUANCE: Vals = &[("1 Noir", 0, 1.0), ("4 Châtain", 0, 0.9), ("6 Blond foncé", 0, 0.4)];

const ATTR_AR: [(&str, &str); 6] =
    [("Contenance", "السعة"), ("Parfum", "النكهة"), ("Taille", "المقاس"), ("Couleur", "اللون"), ("Teinte", "الدرجة"), ("Gabarit", "الحجم")];

const VALUE_AR: [(&str, &str); 52] = [
    ("30 ml", "30 مل"), ("50 ml", "50 مل"), ("100 ml", "100 مل"), ("1 L", "1 ل"), ("2 L", "2 ل"), ("5 L", "5 ل"),
    ("Fraise", "فراولة"), ("Vanille", "فانيلا"), ("Banane", "موز"), ("Selecto", "سيليكتو"), ("Limonade", "ليموناضة"),
    ("Orange", "برتقال"), ("Cocktail", "كوكتيل"), ("Taille 3", "مقاس 3"), ("Taille 4", "مقاس 4"), ("Taille 5", "مقاس 5"),
    ("Noir", "أسود"), ("Beige", "بيج"), ("Bleu marine", "كحلي"), ("Rose poudré", "وردي فاتح"), ("Kaki", "كاكي"), ("Bordeaux", "عنابي"),
    ("Blanc cassé", "أبيض عاجي"), ("Gris", "رمادي"), ("Vert émeraude", "أخضر زمردي"), ("Camel", "جملي"), ("Mauve", "بنفسجي فاتح"),
    ("Bleu ciel", "أزرق سماوي"), ("Vert olive", "أخضر زيتوني"), ("Blanc", "أبيض"), ("Taupe", "رمادي بني"), ("Doré", "ذهبي"),
    ("Argenté", "فضي"), ("Rouge", "أحمر"), ("Marron", "بني"),
    ("01 Ivoire", "01 عاجي"), ("02 Beige clair", "02 بيج فاتح"), ("03 Beige", "03 بيج"), ("04 Sable", "04 رملي"), ("05 Caramel", "05 كراميل"),
    ("Rouge passion", "أحمر قاني"), ("Nude", "نود"), ("Rose", "وردي"), ("Corail", "مرجاني"), ("1 Noir", "1 أسود"), ("4 Châtain", "4 بني"),
    ("6 Blond foncé", "6 أشقر داكن"), ("Moyen (35-40 kg)", "متوسط (35-40 كغ)"), ("Gros (45-50 kg)", "كبير (45-50 كغ)"),
    ("Taille unique", "مقاس موحد"), ("Petit", "صغير"), ("Grand", "كبير"),
];

fn value_ar(v: &str) -> String {
    VALUE_AR.iter().find(|x| x.0 == v).map_or_else(|| v.to_string(), |x| x.1.to_string())
}

type Cat = (&'static str, &'static str, &'static str, &'static str);

// ----- Supérette El Baraka -----

const SUP_CATS: [Cat; 8] = [
    ("pain", "", "Pain et viennoiserie", "خبز ومعجنات"),
    ("lait", "", "Lait et produits laitiers", "حليب ومشتقاته"),
    ("epicerie", "", "Épicerie", "بقالة"),
    ("confiserie", "", "Biscuits et confiserie", "بسكويت وحلويات"),
    ("boissons", "", "Boissons", "مشروبات"),
    ("hygiene", "", "Hygiène", "نظافة شخصية"),
    ("entretien", "", "Entretien", "مواد التنظيف"),
    ("fl", "", "Fruits, légumes et œufs", "خضر وفواكه وبيض"),
];

fn superette_arts() -> Vec<Art> {
    vec![
        a("pain", "", "Pain baguette", "خبز باقيت", 0, 10, 15, 14.0, 0).q(Q::Bread).max(10),
        a("pain", "", "Pain amélioré", "خبز محسن", 0, 15, 18, 4.0, 0).q(Q::Bread),
        a("pain", "", "Croissant", "كرواسون", 19, 40, 25, 2.0, 0),
        a("pain", "", "Msemen", "مسمن", 19, 50, 25, 1.2, 0),
        a("pain", "", "Kesra", "كسرة", 0, 60, 20, 1.0, 0),
        a("pain", "", "Pain de mie 400 g", "خبز الطوست 400 غ", 19, 150, 20, 0.6, 2),
        a("lait", "Hodna", "Lait pasteurisé en sachet 1 L", "حليب مبستر في كيس 1 ل", 0, 25, 8, 11.0, 1).q(Q::Milk).max(25),
        a("lait", "Hodna", "Lben Hodna 1 L", "لبن الحضنة 1 ل", 9, 90, 12, 3.0, 1).lots(10),
        a("lait", "Hodna", "Raïb Hodna 1 L", "رايب الحضنة 1 ل", 9, 100, 12, 1.5, 1).lots(10),
        a("lait", "Soummam", "Yaourt aromatisé Soummam 110 g", "ياغورت معطر الصومام 110 غ", 19, 25, 22, 3.0, 4)
            .axis("Parfum", &[("Fraise", 0, 1.0), ("Vanille", 0, 1.0), ("Banane", 0, 0.6)]).lots(21).q(Q::Pack(8.0)),
        a("lait", "Danone Djurdjura", "Danette chocolat 100 g", "دانيت شوكولاتة 100 غ", 19, 55, 22, 1.0, 4).lots(30),
        a("lait", "Le Berbère", "Fromage fondu en portions x16", "جبن مثلثات ×16", 19, 220, 18, 1.5, 4).lots(120),
        a("lait", "Le Berbère", "Camembert 250 g", "كامومبير 250 غ", 19, 350, 18, 0.5, 4).lots(40),
        a("lait", "", "Beurre doux 250 g", "زبدة 250 غ", 19, 450, 15, 0.4, 4),
        a("lait", "Candia", "Lait UHT Candia 1 L", "حليب معقم كانديا 1 ل", 9, 150, 12, 1.4, 4).pack(6.0),
        a("lait", "", "Lait en poudre 500 g", "حليب بودرة 500 غ", 9, 600, 12, 0.4, 2),
        a("epicerie", "Cevital", "Huile Elio", "زيت إليو", 9, 0, 8, 5.0, 2).max(650)
            .axis("Contenance", &[("1 L", 125, 5.0), ("2 L", 250, 4.0), ("5 L", 650, 2.5)]),
        a("epicerie", "Sim", "Semoule fine Sim 1 kg", "سميد رقيق سيم 1 كغ", 9, 75, 12, 2.5, 2),
        a("epicerie", "Safia", "Semoule moyenne Safia 10 kg", "سميد متوسط صافية 10 كغ", 9, 480, 8, 0.4, 2),
        a("epicerie", "Sim", "Farine Sim 1 kg", "فرينة سيم 1 كغ", 9, 65, 10, 1.8, 2),
        a("epicerie", "Cevital", "Sucre blanc 1 kg", "سكر أبيض 1 كغ", 9, 95, 8, 5.0, 2).max(95),
        a("epicerie", "Facto", "Café moulu Facto 250 g", "قهوة مطحونة فاكتو 250 غ", 19, 380, 14, 2.5, 2),
        a("epicerie", "", "Thé vert de Chine 250 g", "شاي أخضر صيني 250 غ", 19, 250, 18, 1.2, 2),
        a("epicerie", "Sim", "Spaghetti Sim 500 g", "سباغيتي سيم 500 غ", 9, 90, 15, 2.5, 2),
        a("epicerie", "Amor Benamor", "Vermicelle Amor Benamor 500 g", "شعيرية عمر بن عمر 500 غ", 9, 90, 15, 1.2, 2),
        a("epicerie", "Amor Benamor", "Couscous moyen 1 kg", "كسكس متوسط 1 كغ", 9, 170, 14, 1.5, 2),
        a("epicerie", "", "Riz rond 1 kg", "أرز مستدير 1 كغ", 19, 220, 15, 1.0, 2),
        a("epicerie", "", "Lentilles 1 kg", "عدس 1 كغ", 9, 300, 15, 1.0, 2),
        a("epicerie", "", "Pois chiches secs 1 kg", "حمص جاف 1 كغ", 9, 350, 15, 0.8, 2),
        a("epicerie", "", "Haricots blancs secs 1 kg", "فاصوليا بيضاء جافة 1 كغ", 9, 330, 15, 0.6, 2),
        a("epicerie", "", "Frik 500 g", "فريك 500 غ", 9, 250, 18, 0.4, 2),
        a("epicerie", "Amor Benamor", "Double concentré de tomate 400 g", "طماطم مركزة مضاعفة 400 غ", 19, 180, 15, 2.5, 2),
        a("epicerie", "", "Thon à l'huile 160 g", "تونة بالزيت 160 غ", 19, 250, 15, 1.2, 2),
        a("epicerie", "", "Sardines à l'huile 125 g", "سردين بالزيت 125 غ", 19, 150, 18, 0.7, 2),
        a("epicerie", "", "Mayonnaise 250 g", "مايونيز 250 غ", 19, 200, 18, 0.6, 2),
        a("epicerie", "", "Harissa 135 g", "هريسة 135 غ", 19, 90, 20, 0.7, 2),
        a("epicerie", "", "Sel fin iodé 1 kg", "ملح ناعم 1 كغ", 9, 40, 20, 1.0, 2),
        a("epicerie", "", "Poivre noir moulu 50 g", "فلفل أسود مطحون 50 غ", 19, 120, 25, 0.4, 2),
        a("epicerie", "", "Cumin moulu 50 g", "كمون مطحون 50 غ", 19, 110, 25, 0.4, 2),
        a("epicerie", "", "Ras el hanout 50 g", "رأس الحانوت 50 غ", 19, 130, 25, 0.3, 2),
        a("epicerie", "Maïza", "Confiture d'abricot 450 g", "مربى المشمش 450 غ", 19, 220, 18, 0.8, 2),
        a("epicerie", "", "Pâte à tartiner chocolat 400 g", "شوكولاتة للدهن 400 غ", 19, 450, 18, 0.4, 2),
        a("epicerie", "", "Levure boulangère 125 g", "خميرة الخبز 125 غ", 19, 60, 20, 0.5, 2),
        a("epicerie", "", "Vinaigre d'alcool 1 L", "خل 1 ل", 19, 90, 20, 0.3, 2),
        a("epicerie", "", "Lait concentré sucré 397 g", "حليب مركز محلى 397 غ", 19, 280, 15, 0.4, 2),
        a("epicerie", "", "Dattes Deglet Nour 1 kg (boîte)", "تمر دقلة نور 1 كغ (علبة)", 9, 900, 20, 0.6, 2),
        a("confiserie", "Bimo", "Biscuits Bimo Choco 100 g", "بسكويت بيمو شوكو 100 غ", 19, 40, 20, 3.0, 2),
        a("confiserie", "Bimo", "Gaufrettes Bimo vanille", "رقائق بيمو بالفانيلا", 19, 50, 20, 1.8, 2),
        a("confiserie", "Bifa", "Galettes Bifa 250 g", "غاليط بيفا 250 غ", 19, 120, 18, 1.0, 2),
        a("confiserie", "Bifa", "Cake Bifa fourré fraise", "كيك بيفا بالفراولة", 19, 30, 22, 2.2, 2),
        a("confiserie", "", "Chips salées 100 g", "شيبس مملح 100 غ", 19, 80, 22, 2.0, 2),
        a("confiserie", "", "Chocolat au lait 100 g", "شوكولاتة بالحليب 100 غ", 19, 180, 20, 0.7, 2),
        a("confiserie", "", "Bonbons à la menthe 200 g", "حلوى بالنعناع 200 غ", 19, 150, 25, 0.4, 2),
        a("confiserie", "", "Chewing-gum menthe x10", "علكة بالنعناع ×10", 19, 50, 30, 1.0, 2),
        a("boissons", "Ifri", "Eau minérale Ifri 1,5 L", "مياه معدنية إفري 1.5 ل", 19, 40, 22, 6.0, 3).pack(6.0).q(Q::Pack(6.0)),
        a("boissons", "Saïda", "Eau minérale Saïda 1,5 L", "مياه معدنية سعيدة 1.5 ل", 19, 35, 22, 3.0, 3).pack(6.0).q(Q::Pack(6.0)),
        a("boissons", "Lalla Khedidja", "Eau de source Lalla Khedidja 0,5 L", "مياه لالة خديجة 0.5 ل", 19, 25, 25, 2.0, 3).pack(12.0),
        a("boissons", "Hamoud Boualem", "Hamoud Boualem 2 L", "حمود بوعلام 2 ل", 19, 0, 22, 3.0, 3).pack(6.0)
            .axis("Parfum", &[("Selecto", 150, 3.5), ("Limonade", 130, 1.8), ("Orange", 130, 1.2)]),
        a("boissons", "Hamoud Boualem", "Selecto canette 33 cl", "سيليكتو علبة 33 سل", 19, 60, 25, 2.0, 3).pack(24.0),
        a("boissons", "Rouiba", "Jus Rouiba 1 L", "عصير رويبة 1 ل", 19, 180, 20, 2.0, 3).pack(6.0)
            .axis("Parfum", &[("Orange", 0, 1.2), ("Cocktail", 0, 1.0)]),
        a("boissons", "Rouiba", "Jus Rouiba 20 cl", "عصير رويبة 20 سل", 19, 40, 22, 2.0, 3).pack(24.0),
        a("boissons", "", "Boisson gazeuse cola 1 L", "مشروب غازي كولا 1 ل", 19, 120, 22, 1.5, 3).pack(6.0),
        a("hygiene", "Venus", "Savon Venus 125 g", "صابون فينوس 125 غ", 19, 90, 25, 1.0, 5),
        a("hygiene", "Venus", "Shampooing Venus 400 ml", "شامبو فينوس 400 مل", 19, 350, 22, 0.5, 5),
        a("hygiene", "", "Dentifrice 75 ml", "معجون أسنان 75 مل", 19, 180, 25, 0.7, 5),
        a("hygiene", "", "Papier toilette x6", "ورق المرحاض ×6", 19, 300, 20, 0.9, 5),
        a("hygiene", "", "Mouchoirs en papier x10", "مناديل ورقية ×10", 19, 120, 25, 0.6, 5),
        a("hygiene", "", "Serviettes hygiéniques x10", "فوط صحية ×10", 19, 250, 22, 0.4, 5),
        a("hygiene", "Molfix", "Couches Molfix", "حفاضات مولفيكس", 19, 0, 15, 0.3, 5)
            .axis("Taille", &[("Taille 3", 1_350, 1.0), ("Taille 4", 1_450, 1.0), ("Taille 5", 1_550, 0.8)]),
        a("hygiene", "", "Lingettes bébé x72", "مناديل مبللة للرضع ×72", 19, 250, 25, 0.3, 5),
        a("hygiene", "", "Rasoirs jetables x5", "شفرات حلاقة ×5", 19, 200, 25, 0.2, 5),
        a("entretien", "Isis", "Lessive en poudre Isis 1 kg", "مسحوق الغسيل إيزيس 1 كغ", 19, 320, 18, 0.6, 5),
        a("entretien", "Nadhif", "Eau de javel Nadhif 1 L", "ماء جافيل نظيف 1 ل", 19, 70, 25, 1.5, 5),
        a("entretien", "Nadhif", "Liquide vaisselle Nadhif 1 L", "سائل غسيل الأواني نظيف 1 ل", 19, 180, 22, 1.0, 5),
        a("entretien", "", "Sacs poubelle x20", "أكياس القمامة ×20", 19, 150, 25, 0.5, 5),
        a("entretien", "", "Éponges x3", "إسفنج ×3", 19, 80, 30, 0.4, 5),
        a("fl", "", "Tomates", "طماطم", 0, 120, 25, 3.0, 6).kg("00401", 0.5, 2.5),
        a("fl", "", "Pommes de terre", "بطاطا", 0, 80, 25, 3.5, 6).kg("00402", 1.0, 4.0),
        a("fl", "", "Oignons", "بصل", 0, 70, 25, 2.5, 6).kg("00403", 0.5, 2.5),
        a("fl", "", "Bananes", "موز", 0, 380, 20, 1.5, 6).kg("00301", 0.5, 2.0),
        a("fl", "", "Oranges", "برتقال", 0, 250, 22, 1.5, 6).kg("00303", 1.0, 3.0),
        a("fl", "", "Persil (botte)", "معدنوس (حزمة)", 0, 30, 30, 1.2, 6),
        a("fl", "", "Œufs (plateau de 30)", "بيض (صينية 30)", 0, 650, 10, 0.8, 6),
        a("fl", "", "Œuf à l'unité", "بيضة بالوحدة", 0, 22, 12, 2.5, 6).q(Q::Pack(6.0)),
    ]
}

const SUP_SUPPLIERS: [Sup; 7] = [
    Sup { name: "Boulangerie Ennakhla, Bordj El Kiffan", contact: "Ammi Saïd", wilaya: "Alger", days: 0, opening: 0, when: &ALL_DAYS },
    Sup { name: "Laiterie Hodna, dépôt de Rouiba", contact: "M. Brahimi", wilaya: "Alger", days: 0, opening: 0, when: &[] },
    Sup { name: "Ets Hamdani, grossiste alimentation générale, Semmar", contact: "Hadj Hamdani", wilaya: "Alger", days: 15, opening: 60_000,
          when: &[Weekday::Sun, Weekday::Wed] },
    Sup { name: "Boissons Distribution Rouiba", contact: "M. Saadi", wilaya: "Alger", days: 21, opening: 0, when: &[Weekday::Tue] },
    Sup { name: "Frais Distribution Soummam", contact: "M. Hamani", wilaya: "Boumerdès", days: 15, opening: 0,
          when: &[Weekday::Sun, Weekday::Tue, Weekday::Thu] },
    Sup { name: "Hygiène Plus, Gué de Constantine", contact: "Mme Kaci", wilaya: "Alger", days: 30, opening: 0, when: &[Weekday::Mon] },
    Sup { name: "Mandataire Rabah, marché de gros des Eucalyptus", contact: "Rabah", wilaya: "Alger", days: 0, opening: 0, when: &[] },
];

// ----- Parfumerie Yasmine -----

const PARF_CATS: [Cat; 7] = [
    ("femme", "", "Parfums femme", "عطور نسائية"),
    ("homme", "", "Parfums homme", "عطور رجالية"),
    ("orient", "", "Parfums orientaux et musc", "عطور شرقية ومسك"),
    ("coffrets", "", "Coffrets cadeaux", "علب هدايا"),
    ("brumes", "", "Brumes et déodorants", "رذاذ ومزيلات العرق"),
    ("encens", "", "Encens et bakhour", "بخور"),
    ("soins", "", "Soins parfumés", "عناية معطرة"),
];

fn parfumerie_arts() -> Vec<Art> {
    vec![
        a("femme", "Dior", "Dior J'adore Eau de Parfum", "ديور جادور أو دو بارفان", 19, 0, 25, 1.2, 0).sizes(16_500, 23_500, 33_000),
        a("femme", "Chanel", "Chanel Coco Mademoiselle Eau de Parfum", "شانيل كوكو مادموزيل", 19, 0, 25, 1.0, 0).sizes(18_000, 26_000, 36_000),
        a("femme", "Yves Saint Laurent", "Yves Saint Laurent Libre Eau de Parfum", "إيف سان لوران ليبر", 19, 0, 25, 1.1, 0).sizes(15_500, 22_000, 30_500),
        a("femme", "Lancôme", "Lancôme La Vie est Belle Eau de Parfum", "لانكوم لا في إي بال", 19, 0, 25, 1.5, 0).sizes(14_000, 20_500, 28_500),
        a("femme", "Giorgio Armani", "Giorgio Armani Sì Eau de Parfum", "جورجيو أرماني سي", 19, 0, 25, 0.8, 0).sizes(13_500, 19_500, 27_000),
        a("femme", "Carolina Herrera", "Carolina Herrera Good Girl Eau de Parfum", "كارولينا هيريرا جود جيرل", 19, 0, 25, 1.3, 0).sizes(14_500, 21_000, 29_000),
        a("femme", "Rabanne", "Rabanne Lady Million Eau de Parfum", "رابان ليدي مليون", 19, 0, 25, 0.8, 0).sizes(12_500, 18_000, 25_500),
        a("homme", "Dior", "Dior Sauvage Eau de Toilette", "ديور سوفاج أو دو تواليت", 19, 0, 25, 2.0, 0).sizes(14_000, 20_000, 28_000),
        a("homme", "Chanel", "Chanel Bleu de Chanel Eau de Parfum", "شانيل بلو دو شانيل", 19, 0, 25, 1.0, 0).sizes(17_000, 24_500, 34_000),
        a("homme", "Rabanne", "Rabanne 1 Million Eau de Toilette", "رابان وان مليون", 19, 0, 25, 1.2, 0).sizes(11_000, 16_000, 22_500),
        a("homme", "Hugo Boss", "Hugo Boss Boss Bottled Eau de Toilette", "هوغو بوس بوتلد", 19, 0, 25, 1.0, 0).sizes(9_500, 13_500, 19_000),
        a("homme", "Versace", "Versace Eros Eau de Toilette", "فيرساتشي إيروس", 19, 0, 25, 1.0, 0).sizes(10_500, 15_000, 21_000),
        a("homme", "Giorgio Armani", "Giorgio Armani Acqua di Giò Eau de Toilette", "جورجيو أرماني أكوا دي جيو", 19, 0, 25, 0.9, 0)
            .sizes(11_500, 16_500, 23_000),
        a("orient", "Lattafa", "Lattafa Asad Eau de Parfum 100 ml", "لطافة أسد 100 مل", 19, 5_500, 40, 2.5, 1).keep(3.0),
        a("orient", "Lattafa", "Lattafa Khamrah Eau de Parfum 100 ml", "لطافة خمرة 100 مل", 19, 6_500, 40, 2.2, 1).keep(3.0),
        a("orient", "Lattafa", "Lattafa Yara Eau de Parfum 100 ml", "لطافة يارا 100 مل", 19, 5_000, 40, 2.5, 1).keep(3.0),
        a("orient", "Ard Al Zaafaran", "Ard Al Zaafaran Dirham Eau de Parfum 100 ml", "أرض الزعفران درهم 100 مل", 19, 3_500, 45, 1.5, 1).keep(2.0),
        a("orient", "Rasasi", "Rasasi Hawas Eau de Parfum 100 ml", "الرصاصي هوس 100 مل", 19, 9_500, 35, 1.0, 1).keep(2.0),
        a("orient", "Afnan", "Afnan 9pm Eau de Parfum 100 ml", "أفنان 9 مساءً 100 مل", 19, 6_000, 40, 1.4, 1).keep(2.0),
        a("orient", "Al Haramain", "Al Haramain Amber Oud Gold 60 ml", "الحرمين عنبر عود جولد 60 مل", 19, 12_000, 35, 0.5, 1).keep(1.0),
        a("orient", "", "Huile de musc blanc 12 ml", "زيت المسك الأبيض 12 مل", 19, 1_200, 80, 2.0, 2).pack(6.0),
        a("orient", "", "Musc Tahara 10 ml", "مسك الطهارة 10 مل", 19, 600, 90, 1.5, 2).pack(12.0),
        a("coffrets", "Dior", "Coffret Dior Sauvage EDT 100 ml + gel douche", "علبة ديور سوفاج 100 مل + جل استحمام", 19, 31_000, 22, 0.3, 0).keep(1.0),
        a("coffrets", "Lancôme", "Coffret La Vie est Belle 50 ml + lait corps", "علبة لا في إي بال 50 مل + حليب الجسم", 19, 22_500, 22, 0.3, 0).keep(1.0),
        a("coffrets", "Rabanne", "Coffret 1 Million 100 ml + déodorant", "علبة وان مليون 100 مل + مزيل العرق", 19, 25_000, 22, 0.25, 0).keep(1.0),
        a("coffrets", "Lattafa", "Coffret Lattafa Yara 100 ml + brume", "علبة لطافة يارا 100 مل + رذاذ", 19, 7_500, 35, 0.5, 1).keep(1.0),
        a("coffrets", "", "Coffret découverte miniatures femme 5 x 7,5 ml", "علبة اكتشاف عطور نسائية 5 × 7.5 مل", 19, 9_500, 30, 0.3, 3).keep(1.0),
        a("brumes", "Victoria's Secret", "Brume Victoria's Secret Bare Vanilla 250 ml", "رذاذ فيكتوريا سيكريت بير فانيلا 250 مل", 19, 4_800, 35, 1.2, 3).keep(2.0),
        a("brumes", "Victoria's Secret", "Brume Victoria's Secret Pure Seduction 250 ml", "رذاذ فيكتوريا سيكريت بيور سيدكشن 250 مل", 19, 4_800, 35, 1.2, 3).keep(2.0),
        a("brumes", "Dior", "Déodorant Dior Sauvage 150 ml", "مزيل العرق ديور سوفاج 150 مل", 19, 9_500, 25, 0.3, 0).keep(1.0),
        a("brumes", "Lattafa", "Déodorant Lattafa Asad 200 ml", "مزيل العرق لطافة أسد 200 مل", 19, 1_500, 45, 0.7, 1),
        a("encens", "Al Haramain", "Bakhour Al Haramain 40 g", "بخور الحرمين 40 غ", 19, 2_500, 45, 0.8, 2),
        a("encens", "", "Oud muattar 50 g", "عود معطر 50 غ", 19, 4_000, 50, 0.4, 2),
        a("encens", "", "Brûleur à encens électrique", "مبخرة كهربائية", 19, 3_500, 60, 0.25, 2).keep(1.0),
        a("soins", "Lancôme", "Lait corps La Vie est Belle 200 ml", "حليب الجسم لا في إي بال 200 مل", 19, 8_500, 25, 0.2, 0).keep(1.0),
        a("soins", "Dior", "Gel douche Sauvage 250 ml", "جل استحمام سوفاج 250 مل", 19, 7_000, 25, 0.25, 0).keep(1.0),
    ]
}

const PARF_SUPPLIERS: [Sup; 4] = [
    Sup { name: "Parfums Sélection Distribution (grandes marques), Hydra", contact: "M. Bensaid", wilaya: "Alger", days: 30, opening: 0,
          when: &[Weekday::Sun] },
    Sup { name: "Oriental Scents Import (Lattafa, Afnan, Rasasi), Es Senia", contact: "M. Belarbi", wilaya: "Oran", days: 15, opening: 120_000,
          when: &[Weekday::Tue] },
    Sup { name: "Ets Benyahia, musc et encens, Mdina Jdida", contact: "Hadj Benyahia", wilaya: "Oran", days: 0, opening: 0, when: &[Weekday::Wed] },
    Sup { name: "Beauty Mist Import (brumes et coffrets), Bir El Djir", contact: "Mme Kadri", wilaya: "Oran", days: 30, opening: 0,
          when: &[Weekday::Mon] },
];

// ----- Cosmétiques Lina Beauty -----

const COS_CATS: [Cat; 8] = [
    ("visage", "", "Soins du visage", "العناية بالوجه"),
    ("teint", "", "Maquillage du teint", "مكياج الوجه"),
    ("yeux", "", "Yeux", "العيون"),
    ("levres", "", "Lèvres", "الشفاه"),
    ("ongles", "", "Ongles", "الأظافر"),
    ("cheveux", "", "Cheveux", "الشعر"),
    ("corps", "", "Corps et solaires", "الجسم والوقاية من الشمس"),
    ("accessoires", "", "Accessoires", "إكسسوارات"),
];

fn cosmetiques_arts() -> Vec<Art> {
    vec![
        a("visage", "CeraVe", "CeraVe Crème hydratante 340 g", "سيرافي كريم مرطب 340 غ", 19, 4_600, 25, 1.2, 0).lots(900).keep(2.0),
        a("visage", "CeraVe", "CeraVe Gel moussant 236 ml", "سيرافي جل منظف 236 مل", 19, 3_400, 25, 1.0, 0).lots(900).keep(2.0),
        a("visage", "La Roche-Posay", "La Roche-Posay Effaclar Duo+ 40 ml", "لاروش بوزاي إيفاكلار ديو 40 مل", 19, 3_900, 25, 0.8, 0).lots(720).keep(2.0),
        a("visage", "Bioderma", "Bioderma Sensibio H2O 250 ml", "بيوديرما سنسيبيو 250 مل", 19, 2_900, 25, 1.5, 0).lots(900).keep(2.0),
        a("visage", "Vichy", "Vichy Minéral 89 50 ml", "فيشي مينيرال 89 50 مل", 19, 4_800, 25, 0.5, 0).lots(720).keep(1.0),
        a("visage", "The Ordinary", "Sérum vitamine C 30 ml", "سيروم فيتامين سي 30 مل", 19, 3_200, 30, 0.6, 0).lots(300).keep(1.0),
        a("visage", "Garnier", "Garnier Eau micellaire 400 ml", "غارنييه ماء ميسيلار 400 مل", 19, 1_300, 25, 2.0, 1).lots(900),
        a("visage", "Nivea", "Nivea Crème 150 ml", "نيفيا كريم 150 مل", 19, 650, 25, 2.0, 1).lots(900),
        a("visage", "", "Masque à l'argile verte 100 g", "قناع الطين الأخضر 100 غ", 19, 900, 50, 0.6, 2).lots(540),
        a("visage", "", "Patchs anti-cernes x6", "لصقات تحت العين ×6", 19, 1_200, 60, 0.4, 2).lots(365),
        a("teint", "Maybelline", "Maybelline Fit Me fond de teint 30 ml", "مايبلين فيت مي كريم أساس 30 مل", 19, 2_400, 30, 1.6, 1)
            .axis("Teinte", TEINT5).lots(1_080).keep(2.0),
        a("teint", "L'Oréal Paris", "L'Oréal Infaillible 24h fond de teint 30 ml", "لوريال إنفاليبل كريم أساس 30 مل", 19, 3_200, 30, 1.0, 1)
            .axis("Teinte", TEINT4).lots(1_080).keep(1.0),
        a("teint", "Flormar", "Flormar Poudre compacte", "فلورمار بودرة مضغوطة", 19, 1_300, 45, 1.0, 2).axis("Teinte", TEINT3).lots(1_080).keep(1.0),
        a("teint", "Essence", "Essence Correcteur Camouflage", "إيسنس كونسيلر كاموفلاج", 19, 750, 50, 1.0, 2).axis("Teinte", TEINT3).lots(900).keep(1.0),
        a("teint", "Golden Rose", "Golden Rose Blush", "غولدن روز أحمر الخدود", 19, 900, 50, 0.5, 2).lots(1_080),
        a("yeux", "Maybelline", "Maybelline Lash Sensational mascara", "مايبلين لاش سنسيشنال ماسكارا", 19, 2_100, 30, 1.6, 1).lots(540).keep(2.0),
        a("yeux", "Essence", "Essence Lash Princess mascara", "إيسنس لاش برنسيس ماسكارا", 19, 950, 50, 2.0, 2).lots(540).keep(2.0),
        a("yeux", "Flormar", "Flormar Eyeliner noir", "فلورمار آيلاينر أسود", 19, 850, 50, 1.2, 2).lots(720),
        a("yeux", "", "Crayon khôl noir", "قلم كحل أسود", 19, 400, 70, 1.5, 2).lots(1_080),
        a("yeux", "", "Palette fards à paupières Nude 12 teintes", "باليت ظلال العيون نود 12 لون", 19, 2_400, 55, 0.5, 2).lots(1_080).keep(1.0),
        a("levres", "Flormar", "Flormar Rouge à lèvres Supershine", "فلورمار أحمر شفاه سوبرشاين", 19, 1_100, 50, 1.6, 2)
            .axis("Teinte", LIP5).lots(1_080).keep(1.0),
        a("levres", "Maybelline", "Maybelline SuperStay Matte Ink", "مايبلين سوبرستاي مات إنك", 19, 2_300, 30, 1.0, 1)
            .axis("Teinte", LIP4).lots(720).keep(1.0),
        a("levres", "Labello", "Baume à lèvres Labello", "مرطب شفاه لابيلو", 19, 350, 35, 1.5, 1).lots(900),
        a("ongles", "Flormar", "Flormar Vernis à ongles", "فلورمار طلاء أظافر", 19, 450, 55, 1.8, 2).axis("Teinte", VERNIS).lots(900).keep(1.0),
        a("ongles", "", "Dissolvant sans acétone 125 ml", "مزيل طلاء الأظافر 125 مل", 19, 250, 60, 1.0, 2).lots(1_080),
        a("cheveux", "L'Oréal Paris", "L'Oréal Elseve Huile extraordinaire 100 ml", "لوريال إلسيف الزيت الاستثنائي 100 مل", 19, 1_900, 30, 0.8, 1).lots(900),
        a("cheveux", "Garnier", "Garnier Ultra Doux shampooing 400 ml", "غارنييه ألترا دو شامبو 400 مل", 19, 750, 30, 1.2, 1).lots(900),
        a("cheveux", "Garnier", "Coloration Garnier Color Naturals", "صبغة غارنييه كولور ناتشرالز", 19, 900, 30, 1.0, 1)
            .axis("Teinte", NUANCE).lots(1_080).keep(1.0),
        a("cheveux", "", "Huile de ricin 100 ml", "زيت الخروع 100 مل", 19, 400, 70, 0.8, 2).lots(720),
        a("cheveux", "", "Henné naturel 250 g", "حناء طبيعية 250 غ", 19, 350, 70, 1.0, 2).lots(540),
        a("corps", "La Roche-Posay", "La Roche-Posay Anthelios SPF50+ 50 ml", "لاروش بوزاي أنثيليوس 50 مل", 19, 4_200, 25, 0.8, 0).lots(365).keep(1.0),
        a("corps", "Nivea", "Nivea Lait corps 400 ml", "نيفيا حليب الجسم 400 مل", 19, 1_100, 25, 1.0, 1).lots(900),
        a("corps", "Garnier", "Garnier Ambre Solaire SPF50 200 ml", "غارنييه أمبر سولير 200 مل", 19, 2_600, 25, 0.6, 1).lots(540),
        a("corps", "Veet", "Crème dépilatoire Veet 100 ml", "كريم إزالة الشعر فيت 100 مل", 19, 900, 30, 0.8, 1).lots(540),
        a("corps", "", "Savon noir beldi 200 g", "الصابون البلدي الأسود 200 غ", 19, 450, 70, 0.9, 2).lots(720),
        a("corps", "", "Gommage corps 200 ml", "مقشر الجسم 200 مل", 19, 1_300, 55, 0.5, 2).lots(540),
        a("accessoires", "", "Éponge maquillage", "إسفنجة مكياج", 19, 450, 80, 0.9, 2),
        a("accessoires", "", "Set de pinceaux maquillage x10", "طقم فرش مكياج ×10", 19, 2_200, 70, 0.4, 2).keep(1.0),
        a("accessoires", "", "Coton démaquillant x80", "قطن مزيل المكياج ×80", 19, 200, 60, 1.5, 2),
        a("accessoires", "", "Pince à épiler", "ملقط الحواجب", 19, 350, 80, 0.4, 2),
    ]
}

const COS_SUPPLIERS: [Sup; 3] = [
    Sup { name: "Dermo Distribution (CeraVe, La Roche-Posay, Bioderma, Vichy), Alger", contact: "Mme Hamdi", wilaya: "Alger", days: 30,
          opening: 0, when: &[Weekday::Sun] },
    Sup { name: "Grossiste L'Oréal, Garnier et Nivea, El Eulma", contact: "M. Gherbi", wilaya: "Sétif", days: 15, opening: 80_000,
          when: &[Weekday::Tue] },
    Sup { name: "Ets Benhamida, cosmétiques import (Flormar, Essence, Golden Rose)", contact: "M. Benhamida", wilaya: "Constantine", days: 0,
          opening: 0, when: &[Weekday::Sun, Weekday::Wed] },
];

// ----- Boutique Nour, mode femme -----

const VET_CATS: [Cat; 9] = [
    ("robes", "", "Robes", "فساتين"),
    ("abayas", "", "Abayas et djelbabs", "عباءات وجلابيب"),
    ("hauts", "", "Chemises et tuniques", "قمصان وتونيكات"),
    ("bas", "", "Pantalons et jupes", "سراويل وتنانير"),
    ("mailles", "", "Pulls et gilets", "كنزات وسترات"),
    ("manteaux", "", "Manteaux et vestes", "معاطف وسترات"),
    ("hijabs", "", "Hijabs et foulards", "حجابات وأوشحة"),
    ("fetes", "", "Tenues de fête", "ملابس المناسبات"),
    ("retouches", "", "Retouches", "تعديلات الخياطة"),
];

fn vetements_arts() -> Vec<Art> {
    let win = |x: Art| x.coll("hiver25", None, Some(d26(1, 10)));
    let ete = |x: Art| x.coll("ete26", Some(d26(3, 1)), Some(d26(7, 10)));
    let fete = |x: Art| x.coll("fetes26", Some(d26(3, 1)), Some(d26(6, 10)));
    let aut = |x: Art| x.coll("hiver26", Some(d26(9, 15)), None);
    vec![
        // Alterations done by the shop's seamstress: services, no stock.
        a("retouches", "", "Retouche ourlet", "تقصير الطول", 19, 400, 200, 0.0, 0).service(),
        a("retouches", "", "Retouche ajustement (taille, manches)", "تعديل المقاس (الخصر، الأكمام)", 19, 900, 200, 0.0, 0).service(),
        // Basics, all year.
        a("hijabs", "", "Hijab jersey", "حجاب جيرسي", 19, 900, 80, 3.0, 2).keep(3.0)
            .axis("Couleur", &[("Noir", 0, 1.0), ("Beige", 0, 0.9), ("Bleu marine", 0, 0.7), ("Rose poudré", 0, 0.6), ("Gris", 0, 0.6),
                               ("Kaki", 0, 0.5), ("Bordeaux", 0, 0.5), ("Blanc cassé", 0, 0.4)]),
        a("hijabs", "", "Hijab mousseline", "حجاب موسلين", 19, 1_200, 80, 1.8, 2).keep(2.0)
            .axis("Couleur", &[("Noir", 0, 1.0), ("Beige", 0, 0.8), ("Rose poudré", 0, 0.7), ("Mauve", 0, 0.5), ("Bleu ciel", 0, 0.5),
                               ("Vert émeraude", 0, 0.4)]),
        a("bas", "", "Pantalon tailleur", "سروال كلاسيكي", 19, 3_900, 60, 1.2, 0).keep(2.0)
            .axis("Taille", NUM).axis("Couleur", &[("Noir", 0, 1.0), ("Beige", 0, 0.7), ("Bleu marine", 0, 0.6)]),
        a("hauts", "", "Chemise classique", "قميص كلاسيكي", 19, 2_900, 60, 1.0, 0).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Blanc cassé", 0, 1.0), ("Bleu ciel", 0, 0.7), ("Noir", 0, 0.6)]),
        a("abayas", "", "Djelbab deux pièces", "جلباب قطعتين", 19, 7_500, 55, 1.0, 1).keep(2.0)
            .axis("Taille", ABAYA).axis("Couleur", &[("Noir", 0, 1.0), ("Bleu marine", 0, 0.6), ("Gris", 0, 0.5)]),
        a("bas", "", "Jupe longue plissée", "تنورة طويلة مطوية", 19, 3_600, 60, 0.8, 0).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Noir", 0, 1.0), ("Beige", 0, 0.8), ("Kaki", 0, 0.5)]),
        // Winter 2025-2026, on the shelves on the first day, cleared by the winter sales.
        win(a("manteaux", "", "Manteau en laine – Hiver 2025", "معطف صوف – شتاء 2025", 19, 12_500, 60, 0.9, 3).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Noir", 0, 1.0), ("Camel", 0, 0.8), ("Gris", 0, 0.6)])),
        win(a("mailles", "", "Pull col roulé – Hiver 2025", "كنزة بياقة عالية – شتاء 2025", 19, 3_800, 70, 1.2, 0).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Noir", 0, 1.0), ("Beige", 0, 0.8), ("Bordeaux", 0, 0.6), ("Gris", 0, 0.5)])),
        win(a("robes", "", "Robe pull en maille – Hiver 2025", "فستان صوفي – شتاء 2025", 19, 5_900, 65, 0.8, 0).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Noir", 0, 1.0), ("Bordeaux", 0, 0.7)])),
        win(a("bas", "", "Pantalon velours – Hiver 2025", "سروال قطيفة – شتاء 2025", 19, 4_200, 65, 0.7, 0).keep(2.0)
            .axis("Taille", NUM).axis("Couleur", &[("Noir", 0, 1.0), ("Camel", 0, 0.7)])),
        win(a("manteaux", "", "Doudoune longue – Hiver 2025", "معطف منفوخ طويل – شتاء 2025", 19, 14_500, 55, 0.6, 3).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Noir", 0, 1.0), ("Kaki", 0, 0.6)])),
        win(a("abayas", "", "Abaya crêpe – Hiver 2025", "عباءة كريب – شتاء 2025", 19, 6_900, 55, 0.8, 1).keep(2.0)
            .axis("Taille", ABAYA).axis("Couleur", &[("Noir", 0, 1.0), ("Bleu marine", 0, 0.6)])),
        // Spring-summer 2026, in the shop before Ramadan and Eid.
        ete(a("robes", "", "Robe longue fleurie – Été 2026", "فستان طويل مزهر – صيف 2026", 19, 5_500, 65, 1.3, 0).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Bleu ciel", 0, 1.0), ("Rose poudré", 0, 0.9), ("Vert émeraude", 0, 0.6)])),
        ete(a("abayas", "", "Abaya en lin – Été 2026", "عباءة كتان – صيف 2026", 19, 5_900, 55, 1.2, 1).keep(2.0)
            .axis("Taille", ABAYA).axis("Couleur", &[("Beige", 0, 1.0), ("Blanc cassé", 0, 0.8), ("Rose poudré", 0, 0.6)])),
        ete(a("hauts", "", "Blouse en lin – Été 2026", "بلوزة كتان – صيف 2026", 19, 3_200, 65, 1.0, 0).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Blanc cassé", 0, 1.0), ("Beige", 0, 0.8), ("Kaki", 0, 0.5)])),
        ete(a("bas", "", "Pantalon large fluide – Été 2026", "سروال واسع – صيف 2026", 19, 3_800, 65, 0.9, 0).keep(2.0)
            .axis("Taille", NUM).axis("Couleur", &[("Beige", 0, 1.0), ("Noir", 0, 0.8), ("Kaki", 0, 0.5)])),
        ete(a("hauts", "", "Ensemble tunique et pantalon – Été 2026", "طقم تونيك وسروال – صيف 2026", 19, 6_900, 60, 0.9, 3).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Mauve", 0, 1.0), ("Bleu ciel", 0, 0.8), ("Beige", 0, 0.8)])),
        ete(a("hauts", "", "Kimono léger – Été 2026", "كيمونو خفيف – صيف 2026", 19, 4_200, 70, 0.6, 3).keep(1.0)
            .axis("Taille", &[("S/M", 0, 0.55), ("L/XL", 0, 0.45)]).axis("Couleur", &[("Rose poudré", 0, 1.0), ("Beige", 0, 0.8)])),
        // Eid and wedding outfits.
        fete(a("fetes", "", "Caftan brodé – Aïd 2026", "قفطان مطرز – عيد 2026", 19, 16_500, 50, 0.7, 1).keep(1.0)
            .axis("Taille", SML).axis("Couleur", &[("Vert émeraude", 0, 1.0), ("Bordeaux", 0, 0.9), ("Bleu marine", 0, 0.6)])),
        fete(a("fetes", "", "Robe de soirée satin – Aïd 2026", "فستان سهرة ساتان – عيد 2026", 19, 9_800, 55, 0.8, 3).keep(1.0)
            .axis("Taille", SML).axis("Couleur", &[("Bordeaux", 0, 1.0), ("Vert émeraude", 0, 0.8), ("Noir", 0, 0.8)])),
        fete(a("fetes", "", "Karakou algérois", "قراقو عاصمي", 19, 38_000, 45, 0.15, 1).keep(1.0)
            .axis("Taille", &[("S", 0, 0.3), ("M", 0, 0.4), ("L", 0, 0.3)]).axis("Couleur", &[("Bordeaux", 0, 1.0), ("Noir", 0, 0.8)])),
        // Autumn-winter 2026-2027.
        aut(a("manteaux", "", "Manteau long en drap de laine – Hiver 2026", "معطف طويل من الصوف – شتاء 2026", 19, 13_900, 60, 1.0, 3).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Noir", 0, 1.0), ("Camel", 0, 0.9), ("Gris", 0, 0.6)])),
        aut(a("mailles", "", "Pull torsadé – Hiver 2026", "كنزة مضفرة – شتاء 2026", 19, 4_200, 70, 1.2, 0).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Beige", 0, 1.0), ("Vert émeraude", 0, 0.7), ("Bordeaux", 0, 0.7)])),
        aut(a("robes", "", "Robe en maille côtelée – Hiver 2026", "فستان صوف مضلع – شتاء 2026", 19, 6_200, 65, 0.9, 0).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Noir", 0, 1.0), ("Camel", 0, 0.8), ("Bordeaux", 0, 0.6)])),
        aut(a("bas", "", "Pantalon velours côtelé – Hiver 2026", "سروال قطيفة مضلعة – شتاء 2026", 19, 4_400, 65, 0.8, 0).keep(2.0)
            .axis("Taille", NUM).axis("Couleur", &[("Noir", 0, 1.0), ("Camel", 0, 0.7), ("Kaki", 0, 0.5)])),
        aut(a("manteaux", "", "Doudoune courte – Hiver 2026", "معطف منفوخ قصير – شتاء 2026", 19, 12_900, 55, 0.6, 3).keep(2.0)
            .axis("Taille", SML).axis("Couleur", &[("Noir", 0, 1.0), ("Beige", 0, 0.7)])),
        aut(a("abayas", "", "Abaya crêpe – Hiver 2026", "عباءة كريب – شتاء 2026", 19, 7_200, 55, 0.9, 1).keep(2.0)
            .axis("Taille", ABAYA).axis("Couleur", &[("Noir", 0, 1.0), ("Bleu marine", 0, 0.6), ("Gris", 0, 0.5)])),
    ]
}

const VET_SUPPLIERS: [Sup; 4] = [
    Sup { name: "Grossiste prêt-à-porter turc, marché Dubaï d'El Eulma", contact: "M. Laouar", wilaya: "Sétif", days: 0, opening: 0,
          when: &[Weekday::Mon] },
    Sup { name: "Atelier de couture Hayet, Blida", contact: "Mme Hayet Belkheir", wilaya: "Blida", days: 15, opening: 45_000,
          when: &[Weekday::Wed] },
    Sup { name: "Ets Hijab Style, grossiste foulards, Bab Ezzouar", contact: "M. Rezzoug", wilaya: "Alger", days: 30, opening: 0,
          when: &[Weekday::Sun] },
    Sup { name: "Import Mode Istanbul SARL, Alger", contact: "M. Kebir", wilaya: "Alger", days: 30, opening: 0, when: &[Weekday::Tue] },
];

// ----- Sacs & Accessoires Dalia -----

const SAC_CATS: [Cat; 12] = [
    ("main", "", "Sacs à main", "حقائب يد"),
    ("bandouliere", "", "Sacs bandoulière", "حقائب كتف"),
    ("cabas", "", "Cabas", "حقائب تسوق كبيرة"),
    ("pochettes", "", "Pochettes de soirée", "حقائب سهرة"),
    ("dos", "", "Sacs à dos", "حقائب ظهر"),
    ("maro", "", "Portefeuilles et porte-cartes", "محافظ"),
    ("ceintures", "", "Ceintures", "أحزمة"),
    ("foulards", "", "Foulards", "أوشحة"),
    ("lunettes", "", "Lunettes de soleil", "نظارات شمسية"),
    ("bijoux", "", "Bijoux fantaisie", "مجوهرات مقلدة"),
    ("montres", "", "Montres", "ساعات"),
    ("emballage", "", "Emballage cadeau", "تغليف الهدايا"),
];

fn sacs_arts() -> Vec<Art> {
    const C4: Vals = &[("Noir", 0, 1.0), ("Camel", 0, 0.8), ("Beige", 0, 0.6), ("Bordeaux", 0, 0.4)];
    const C3: Vals = &[("Noir", 0, 1.0), ("Taupe", 0, 0.6), ("Vert olive", 0, 0.4)];
    const C5: Vals = &[("Noir", 0, 1.0), ("Beige", 0, 0.7), ("Rose poudré", 0, 0.5), ("Blanc", 0, 0.4), ("Bleu marine", 0, 0.4)];
    const METAL: Vals = &[("Doré", 0, 1.0), ("Argenté", 0, 0.6)];
    vec![
        a("main", "Maroquinerie Benmansour", "Sac à main en cuir de Tlemcen", "حقيبة يد جلدية من تلمسان", 19, 14_500, 60, 0.8, 1).keep(1.0)
            .axis("Couleur", &[("Noir", 0, 1.0), ("Camel", 0, 0.9), ("Marron", 0, 0.6), ("Bordeaux", 0, 0.4)]),
        a("main", "David Jones", "Sac à main David Jones structuré", "حقيبة يد دافيد جونز", 19, 6_900, 70, 1.4, 0).keep(2.0).axis("Couleur", C4),
        a("main", "Lydc", "Sac à main Lydc matelassé", "حقيبة يد ليدك مبطنة", 19, 7_900, 70, 1.0, 0).keep(1.0).axis("Couleur", C5),
        a("main", "Hexagona", "Sac à main Hexagona cuir grainé", "حقيبة يد هيكساغونا جلد محبب", 19, 11_500, 60, 0.6, 0).keep(1.0).axis("Couleur", C3),
        a("bandouliere", "Flora & Co", "Sac bandoulière Flora & Co", "حقيبة كتف فلورا آند كو", 19, 4_900, 75, 1.6, 0).keep(2.0).axis("Couleur", C5),
        a("bandouliere", "David Jones", "Mini sac bandoulière David Jones", "حقيبة كتف صغيرة دافيد جونز", 19, 4_200, 75, 1.4, 0).keep(2.0).axis("Couleur", C4),
        a("bandouliere", "Maroquinerie Benmansour", "Sacoche en cuir souple", "حقيبة جلد ناعم", 19, 8_500, 60, 0.5, 1).keep(1.0)
            .axis("Couleur", &[("Noir", 0, 1.0), ("Camel", 0, 0.8)]),
        a("cabas", "David Jones", "Cabas David Jones grand format", "حقيبة تسوق كبيرة دافيد جونز", 19, 6_500, 70, 1.0, 0).keep(1.0).axis("Couleur", C4),
        a("cabas", "", "Cabas en paille tressée", "حقيبة قش مضفور", 19, 3_900, 90, 0.6, 2).keep(1.0)
            .axis("Couleur", &[("Beige", 0, 1.0), ("Noir", 0, 0.5)]),
        a("pochettes", "", "Pochette de soirée à strass", "حقيبة سهرة بالأحجار اللامعة", 19, 3_900, 85, 1.0, 2).keep(1.0).axis("Couleur", METAL),
        a("pochettes", "Lydc", "Pochette satin Lydc", "حقيبة سهرة ساتان ليدك", 19, 4_500, 75, 0.6, 0).keep(1.0)
            .axis("Couleur", &[("Noir", 0, 1.0), ("Bordeaux", 0, 0.7), ("Vert émeraude", 0, 0.5)]),
        a("dos", "Flora & Co", "Sac à dos citadin Flora & Co", "حقيبة ظهر فلورا آند كو", 19, 5_900, 70, 0.7, 0).keep(1.0).axis("Couleur", C3),
        a("maro", "David Jones", "Portefeuille femme David Jones", "محفظة نسائية دافيد جونز", 19, 2_400, 80, 1.5, 0).keep(2.0).axis("Couleur", C5),
        a("maro", "Maroquinerie Benmansour", "Porte-cartes en cuir", "حافظة بطاقات جلدية", 19, 1_200, 80, 1.0, 1).keep(2.0)
            .axis("Couleur", &[("Noir", 0, 1.0), ("Camel", 0, 0.8), ("Bordeaux", 0, 0.5)]),
        a("ceintures", "", "Ceinture en cuir boucle dorée", "حزام جلدي بإبزيم ذهبي", 19, 2_200, 85, 0.8, 1).keep(1.0)
            .axis("Taille", &[("S/M", 0, 0.55), ("L/XL", 0, 0.45)]).axis("Couleur", &[("Noir", 0, 1.0), ("Camel", 0, 0.8)]),
        a("foulards", "", "Foulard en soie imprimé", "وشاح حريري مطبوع", 19, 2_800, 90, 1.2, 2).keep(1.0)
            .axis("Couleur", &[("Bleu marine", 0, 1.0), ("Bordeaux", 0, 0.8), ("Vert émeraude", 0, 0.6), ("Rose poudré", 0, 0.6)]),
        a("lunettes", "Polaroid", "Lunettes de soleil Polaroid polarisées", "نظارات شمسية بولارويد", 19, 6_500, 60, 0.9, 2).keep(1.0)
            .axis("Couleur", &[("Noir", 0, 1.0), ("Marron", 0, 0.7), ("Doré", 0, 0.4)]),
        a("bijoux", "", "Boucles d'oreilles créoles", "أقراط حلقية", 19, 900, 120, 2.0, 2).keep(2.0).axis("Couleur", METAL),
        a("bijoux", "", "Collier pendentif main de Fatma", "قلادة خميسة", 19, 1_500, 110, 1.2, 2).keep(2.0).axis("Couleur", METAL),
        a("bijoux", "", "Bracelet jonc", "سوار صلب", 19, 1_100, 110, 1.4, 2).keep(2.0).axis("Couleur", METAL),
        a("montres", "Casio", "Montre Casio femme", "ساعة كاسيو نسائية", 19, 7_900, 40, 0.6, 2).keep(1.0).axis("Couleur", METAL),
        a("montres", "", "Montre fantaisie bracelet cuir", "ساعة بحزام جلدي", 19, 2_900, 90, 0.9, 2).keep(1.0)
            .axis("Couleur", &[("Noir", 0, 1.0), ("Camel", 0, 0.8), ("Rose poudré", 0, 0.6)]),
        a("emballage", "", "Emballage cadeau (boîte et ruban)", "تغليف هدية (علبة وشريط)", 19, 200, 150, 0.0, 2).service(),
    ]
}

const SAC_SUPPLIERS: [Sup; 3] = [
    Sup { name: "Import Maroquinerie Diffusion (David Jones, Flora & Co, Lydc), Hamiz", contact: "M. Zerrouk", wilaya: "Alger", days: 30,
          opening: 0, when: &[Weekday::Tue] },
    Sup { name: "Maroquinerie artisanale Benmansour, Tlemcen", contact: "Hadj Benmansour", wilaya: "Tlemcen", days: 15, opening: 60_000,
          when: &[Weekday::Sun] },
    Sup { name: "Grossiste bijoux et accessoires, El Eulma", contact: "M. Chikhi", wilaya: "Sétif", days: 0, opening: 0, when: &[Weekday::Mon] },
];

// ----- Boucherie El Hadj -----

const BOU_CATS: [Cat; 7] = [
    ("ovine", "", "Viande ovine", "لحم الغنم"),
    ("bovine", "", "Viande bovine", "لحم البقر"),
    ("volaille", "", "Volaille", "دواجن"),
    ("abats", "", "Abats", "أحشاء"),
    ("prep", "", "Merguez, kachir et préparations", "مرقاز وكاشير ومستحضرات"),
    ("aid", "", "Aïd el-Adha", "عيد الأضحى"),
    ("divers", "", "Épices et divers", "توابل ومتفرقات"),
];

fn boucherie_arts() -> Vec<Art> {
    vec![
        a("ovine", "", "Gigot d'agneau", "فخذ خروف", 9, 2_600, 22, 2.5, 0).kg("10101", 0.5, 2.0).cut(1),
        a("ovine", "", "Côtelettes d'agneau", "ضلوع خروف", 9, 2_700, 22, 2.0, 0).kg("10102", 0.4, 1.5).cut(1),
        a("ovine", "", "Épaule d'agneau", "كتف خروف", 9, 2_400, 22, 1.5, 0).kg("10103", 0.5, 2.0).cut(1),
        a("ovine", "", "Viande d'agneau pour chorba", "لحم خروف للشوربة", 9, 2_400, 22, 2.5, 0).kg("10104", 0.25, 1.0).cut(1),
        a("ovine", "", "Collier d'agneau", "رقبة خروف", 9, 2_000, 25, 0.8, 0).kg("10105", 0.5, 1.5).cut(1),
        a("bovine", "", "Viande hachée de bœuf", "لحم بقر مفروم", 9, 2_200, 22, 4.0, 0).kg("10201", 0.25, 1.5).cut(2),
        a("bovine", "", "Bifteck de bœuf", "ستيك بقر", 9, 2_600, 22, 2.0, 0).kg("10202", 0.3, 1.2).cut(2),
        a("bovine", "", "Bœuf à ragoût", "لحم بقر للطبخ", 9, 2_100, 22, 2.0, 0).kg("10203", 0.5, 2.0).cut(2),
        a("bovine", "", "Rôti de veau", "لحم عجل مشوي", 9, 2_900, 22, 0.6, 0).kg("10204", 0.6, 1.5),
        a("bovine", "", "Os à moelle", "عظم بالنخاع", 9, 400, 40, 0.5, 0).kg("10205", 0.5, 1.5).cut(2),
        // Bought whole from the abattoir and cut in the shop (templates "Agneau entier", "Quartier de bœuf").
        a("ovine", "", "Carcasse d'agneau entière", "ذبيحة خروف كاملة", 9, 1_900, 12, 0.0, 0).carcass(),
        a("bovine", "", "Quartier arrière de bœuf", "ربع خلفي من البقر", 9, 1_600, 12, 0.0, 0).carcass(),
        a("volaille", "", "Poulet entier", "دجاج كامل", 9, 420, 18, 4.0, 1).kg("10301", 1.4, 2.4),
        a("volaille", "", "Escalope de poulet", "صدر دجاج", 9, 950, 20, 3.0, 1).kg("10302", 0.5, 2.0),
        a("volaille", "", "Cuisses de poulet", "أفخاذ دجاج", 9, 520, 20, 2.5, 1).kg("10303", 0.8, 2.5),
        a("volaille", "", "Ailes de poulet", "أجنحة دجاج", 9, 380, 22, 1.2, 1).kg("10304", 0.5, 1.5),
        a("volaille", "", "Escalope de dinde", "صدر ديك رومي", 9, 1_150, 20, 1.0, 1).kg("10305", 0.5, 1.5),
        a("volaille", "", "Foie de volaille", "كبد دجاج", 9, 600, 25, 0.5, 1).kg("10306", 0.25, 0.75),
        a("abats", "", "Foie d'agneau", "كبد خروف", 9, 3_400, 20, 0.8, 0).kg("10401", 0.25, 1.0),
        a("abats", "", "Douara (tripes d'agneau)", "دوارة", 9, 900, 30, 0.6, 0).kg("10402", 0.5, 1.5),
        a("abats", "", "Rognons d'agneau", "كلاوي خروف", 9, 1_600, 25, 0.3, 0).kg("10403", 0.2, 0.6),
        a("abats", "", "Bouzellouf (tête de mouton)", "بوزلوف (رأس خروف)", 9, 1_800, 30, 0.4, 0).q(Q::One),
        a("abats", "", "Pieds de mouton (lot de 4)", "أرجل خروف (4 قطع)", 9, 800, 35, 0.3, 0).q(Q::One),
        a("prep", "", "Merguez", "مرقاز", 19, 1_800, 30, 2.5, 2).kg("10501", 0.25, 1.0),
        a("prep", "", "Kachir poulet à la coupe", "كاشير دجاج بالتقطيع", 19, 900, 30, 1.0, 2).kg("10502", 0.2, 0.6),
        a("prep", "", "Kachir bœuf aux olives à la coupe", "كاشير بقر بالزيتون بالتقطيع", 19, 1_300, 30, 0.6, 2).kg("10503", 0.2, 0.5),
        a("prep", "", "Kefta (viande hachée épicée)", "كفتة", 19, 2_300, 25, 1.0, 2).kg("10504", 0.25, 1.0),
        a("prep", "", "Brochette de dinde (la pièce)", "سفود ديك رومي (القطعة)", 19, 150, 40, 1.2, 2).q(Q::Pack(10.0)).pack(20.0),
        a("aid", "", "Mouton de l'Aïd", "خروف العيد", 0, 0, 12, 0.0, 4).q(Q::One).special()
            .axis("Gabarit", &[("Moyen (35-40 kg)", 85_000, 0.65), ("Gros (45-50 kg)", 110_000, 0.35)]),
        a("aid", "", "Charbon de bois 3 kg", "فحم خشبي 3 كغ", 19, 450, 40, 0.3, 3).pack(10.0),
        a("aid", "", "Kit de l'Aïd (couteau et affûteur)", "طقم العيد (سكين ومسن)", 19, 2_500, 50, 0.05, 3),
        a("divers", "", "Épices pour merguez 100 g", "توابل المرقاز 100 غ", 19, 180, 50, 0.3, 3).pack(10.0),
        a("divers", "", "Ras el hanout 100 g", "رأس الحانوت 100 غ", 19, 250, 50, 0.4, 3).pack(10.0),
        a("divers", "", "Sacs de congélation x50", "أكياس التجميد ×50", 19, 200, 60, 0.3, 3).pack(10.0),
    ]
}

const BOU_SUPPLIERS: [Sup; 5] = [
    Sup { name: "Abattoir de Sétif (mandataire Ammi Lakhdar)", contact: "Ammi Lakhdar", wilaya: "Sétif", days: 0, opening: 0, when: &[] },
    Sup { name: "Élevage avicole Aïn Arnat", contact: "M. Gasmi", wilaya: "Sétif", days: 0, opening: 0, when: &[] },
    Sup { name: "Atelier charcuterie halal El Feth, El Eulma", contact: "M. Laib", wilaya: "Sétif", days: 15, opening: 35_000,
          when: &[Weekday::Sun, Weekday::Tue, Weekday::Thu] },
    Sup { name: "Ets Bouguerra, épices et emballages", contact: "M. Bouguerra", wilaya: "Sétif", days: 30, opening: 0, when: &[Weekday::Wed] },
    Sup { name: "Éleveur Hadj Belkacem, moutons (Aïn Oulmene)", contact: "Hadj Belkacem", wilaya: "Sétif", days: 0, opening: 0,
          when: &[Weekday::Sat] },
];

const ALL_DAYS: [Weekday; 7] = [Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri, Weekday::Sat, Weekday::Sun];

// A supplier: payment days (0: paid cash at delivery), opening balance (DA), delivery days (none listed: every day but Friday).
struct Sup {
    name: &'static str,
    contact: &'static str,
    wilaya: &'static str,
    days: i64,
    opening: i64,
    when: &'static [Weekday],
}

// ---------- the shops ----------

struct Spec {
    colour: &'static str,
    legal: &'static str,
    capital: &'static str,
    owner_rc: &'static str,
    regs: usize,
    // Manager, first cashier, second cashier, storekeeper.
    staff: [&'static str; 4],
    cats: &'static [Cat],
    arts: Vec<Art>,
    sups: &'static [Sup],
    people: [&'static str; 30],
    streets: &'static [&'static str],
    // Every n-th customer has a credit notebook, with these limits (DA).
    credit_every: usize,
    limits: &'static [i64],
    // Share of a notebook customer's tickets put on the notebook.
    credit_use: f64,
    tickets: f64,
    // Cumulative shares of tickets with 1, 2, 3… lines.
    lines: &'static [f64],
    cash: f64,
    known: f64,
    rent: i64,
    salaries: i64,
    open: i64,
    close: i64,
    peaks: (f64, f64),
    float: i64,
    // Cents spent per point, value of a point (cents), minimum points to pay with.
    loyalty: (i64, i64, i64),
    refunds: f64,
    bank: &'static str,
    zone: &'static str,
    // Share of the weighed lines that come with a price label from the scale.
    labels: f64,
}

fn spec(p: Profile) -> Spec {
    match p {
        Profile::Superette => Spec {
            colour: "#2e7d32", legal: "Personne physique", capital: "—", owner_rc: "16/00-1023456 A 19", regs: 1,
            staff: ["Rachid Benamar", "Yasmine Kaci", "Walid Hamdi", "Mehdi Benamar"],
            cats: &SUP_CATS, arts: superette_arts(), sups: &SUP_SUPPLIERS,
            people: ["Mohamed Benali", "Fatma Kaci", "Ahmed Bouzid", "Khadidja Hamdi", "Yacine Mokrani", "Nadia Cherifi", "Rabah Slimani",
                     "Ouardia Ait Ahmed", "Hamid Belaid", "Zohra Benyahia", "Sofiane Rahmani", "Malika Saadi", "Bilal Larbi",
                     "Houria Kheddache", "Abdelkader Ferhat", "Samira Boukhari", "Mustapha Taleb", "Djamila Zitouni", "Redouane Mebarki",
                     "Naima Amrani", "Farid Bensalem", "Hassina Boudjemaa", "Omar Guerroudj", "Wardia Chaouch", "Lounes Hadjadj",
                     "Saliha Khaldi", "Karim Brahimi", "Yamina Ouali", "Nassim Djebbar", "Hadj Ali Toumi"],
            streets: &["Cité 600 Logements, Bordj El Kiffan", "Cité Faïzi, Bordj El Kiffan", "Lido, Bordj El Kiffan", "Cité Ben Zerga, Bordj El Kiffan",
                       "Rue des Frères Aïssou, Bordj El Kiffan"],
            credit_every: 2, limits: &[5_000, 8_000, 10_000, 15_000, 20_000], credit_use: 0.6,
            tickets: 150.0, lines: &[0.18, 0.36, 0.52, 0.66, 0.77, 0.85, 0.91, 0.95, 0.98, 1.0], cash: 0.94, known: 0.3,
            rent: 60_000, salaries: 110_000, open: hm(7, 0), close: hm(22, 0), peaks: (8.0, 18.5), float: 500_000,
            loyalty: (10_000, 100, 200), refunds: 0.25, bank: "CPA Bordj El Kiffan", zone: "R", labels: 0.3,
        },
        Profile::Parfumerie => Spec {
            colour: "#8e24aa", legal: "EURL", capital: "1 000 000 DA", owner_rc: "31/00-0456789 B 22", regs: 1,
            staff: ["Yasmine Belkacem", "Ikram Bensaber", "Amine Kherroubi", "Sofiane Meziane"],
            cats: &PARF_CATS, arts: parfumerie_arts(), sups: &PARF_SUPPLIERS,
            people: ["Amine Benaouda", "Sarah Belhadj", "Mohamed Amine Bensaber", "Wafaa Kadri", "Abdelhak Mekkaoui", "Nadia Bendimered",
                     "Houari Benzerga", "Fatima Zohra Hadj Slimane", "Sid Ahmed Ouldali", "Asmaa Bouabdallah", "Kheira Benamar", "Yacine Mesbah",
                     "Meriem Tabet", "Redha Benmoussa", "Imene Saidani", "Bilel Kherroubi", "Lamia Ghomari", "Rachid Belarbi", "Chaimaa Djelloul",
                     "Hocine Benali", "Soumia Rahal", "Mourad Bekkouche", "Nesrine Bensaid", "Karim Boukhatem", "Amel Zerrouki",
                     "Fethi Benkhaled", "Hanane Brahimi", "Djamel Taleb", "Rania Mostefaoui", "Abdelkader Benhaddou"],
            streets: &["Rue Larbi Ben M'hidi, Oran", "Boulevard de la Soummam, Oran", "Haï Khemisti, Bir El Djir", "Haï Es Salam, Oran",
                       "Canastel, Bir El Djir", "Akid Lotfi, Oran"],
            credit_every: 6, limits: &[20_000, 30_000, 50_000], credit_use: 0.4,
            tickets: 24.0, lines: &[0.75, 0.97, 1.0], cash: 0.55, known: 0.4,
            rent: 120_000, salaries: 105_000, open: hm(9, 30), close: hm(20, 0), peaks: (11.5, 17.5), float: 1_000_000,
            loyalty: (100_000, 1_000, 50), refunds: 0.12, bank: "BEA Oran Ben M'hidi", zone: "VIT", labels: 0.0,
        },
        Profile::Cosmetiques => Spec {
            colour: "#d81b60", legal: "SARL", capital: "1 500 000 DA", owner_rc: "25/00-0234567 B 21", regs: 2,
            staff: ["Lina Boukhalfa", "Rania Merabet", "Chaima Bouzid", "Hamza Benmalek"],
            cats: &COS_CATS, arts: cosmetiques_arts(), sups: &COS_SUPPLIERS,
            people: ["Rym Bouchemal", "Nihad Boulahbel", "Selma Benabbas", "Khaoula Merabet", "Meriem Bouhali", "Amira Lalaoui", "Lina Benchikh",
                     "Ikram Bouzid", "Sara Kaouche", "Chiraz Boudjellal", "Asma Hamlaoui", "Hadjer Benmalek", "Yasmine Laouar", "Manel Rouabah",
                     "Nour El Imane Bensouici", "Feriel Kermiche", "Djihane Belkacemi", "Wissal Bouderbala", "Aya Ziadi", "Dounia Mezhoud",
                     "Imane Bencheikh", "Soumeya Ferhati", "Rahma Bouaziz", "Ahlem Gherbi", "Maissa Chettibi", "Ines Boukerzaza",
                     "Bouchra Ladjouze", "Kenza Meghlaoui", "Romaissa Hamidechi", "Sabrina Boumaza"],
            streets: &["Rue Abane Ramdane, Constantine", "Cité Daksi, Constantine", "Sidi Mabrouk, Constantine", "Ali Mendjeli, El Khroub",
                       "Cité Boussouf, Constantine", "Belle Vue, Constantine"],
            credit_every: 8, limits: &[5_000, 10_000], credit_use: 0.4,
            tickets: 46.0, lines: &[0.45, 0.75, 0.9, 1.0], cash: 0.7, known: 0.4,
            rent: 90_000, salaries: 130_000, open: hm(9, 30), close: hm(19, 30), peaks: (11.0, 17.0), float: 1_000_000,
            loyalty: (10_000, 100, 300), refunds: 0.2, bank: "BNA Constantine centre", zone: "PRE", labels: 0.0,
        },
        Profile::Vetements => Spec {
            colour: "#6d4c41", legal: "EURL", capital: "1 000 000 DA", owner_rc: "09/00-0345678 B 20", regs: 2,
            staff: ["Nour El Houda Mansouri", "Sabrina Haddad", "Karima Belaid", "Samir Mansouri"],
            cats: &VET_CATS, arts: vetements_arts(), sups: &VET_SUPPLIERS,
            people: ["Amina Benyoucef", "Souad Hamidi", "Nawel Bourahla", "Fatiha Ait Kaci", "Hayet Belkheir", "Samira Lounes", "Karima Bouchenafa",
                     "Zahia Mokdad", "Leila Hamdani", "Naima Boukhari", "Siham Chergui", "Malika Benzaid", "Rachida Haddadi", "Djamila Mesli",
                     "Assia Benmessaoud", "Hassiba Belaid", "Yamina Toumi", "Wahiba Rezzoug", "Fadila Larbaoui", "Saliha Abdelli",
                     "Nadjet Bouzar", "Khadidja Sebaa", "Meriem Ouali", "Sabah Belkacem", "Houda Kebir", "Nesrine Benamara", "Sihem Djebbar",
                     "Lynda Medjahed", "Rym Saadi", "Hind Bensalem"],
            streets: &["Boulevard Larbi Tebessi, Blida", "Bab Dzair, Blida", "Ouled Yaïch, Blida", "Cité Ben Boulaïd, Blida", "Boufarik",
                       "Beni Mered"],
            credit_every: 5, limits: &[15_000, 20_000, 30_000], credit_use: 0.45,
            tickets: 30.0, lines: &[0.62, 0.9, 1.0], cash: 0.65, known: 0.35,
            rent: 100_000, salaries: 150_000, open: hm(9, 30), close: hm(19, 30), peaks: (11.0, 17.0), float: 1_000_000,
            loyalty: (50_000, 500, 100), refunds: 0.1, bank: "BADR Blida", zone: "POR", labels: 0.0,
        },
        Profile::Sacs => Spec {
            colour: "#5d4037", legal: "EURL", capital: "500 000 DA", owner_rc: "16/00-0567890 B 23", regs: 1,
            staff: ["Dalia Hamidi", "Melissa Ait Ouali", "Sonia Ferhat", "Nabil Hamidi"],
            cats: &SAC_CATS, arts: sacs_arts(), sups: &SAC_SUPPLIERS,
            people: ["Dalila Benkhelifa", "Yasmina Rahmani", "Katia Ait Ali", "Sonia Hadjadj", "Lydia Mansouri", "Celia Amrouche", "Nabila Ferhat",
                     "Thiziri Ouchene", "Kahina Belhocine", "Lilia Bensaid", "Melissa Taleb", "Sarah Bouaziz", "Ryma Kaci", "Amel Chikhi",
                     "Imane Boudiaf", "Nadia Laribi", "Wassila Hamel", "Hania Boukerche", "Feriel Kaddour", "Samia Belaidi", "Myriam Zerrouk",
                     "Selma Ouadah", "Lamia Hachemi", "Fella Messaoudi", "Asma Bouchakour", "Kenza Mebarki", "Nour Derradji", "Ines Kherbouche",
                     "Hiba Boumediene", "Chahinez Lounici"],
            streets: &["Rue Hassiba Ben Bouali, Alger Centre", "Télemly, Alger Centre", "Rue Didouche Mourad, Alger Centre", "El Mouradia",
                       "Hydra", "Ben Aknoun"],
            credit_every: 8, limits: &[20_000, 30_000], credit_use: 0.4,
            tickets: 15.0, lines: &[0.8, 0.98, 1.0], cash: 0.55, known: 0.3,
            rent: 130_000, salaries: 90_000, open: hm(10, 0), close: hm(19, 30), peaks: (12.0, 17.5), float: 1_000_000,
            loyalty: (100_000, 1_000, 50), refunds: 0.06, bank: "Société Générale Hassiba", zone: "MUR", labels: 0.0,
        },
        _ => Spec {
            colour: "#c62828", legal: "Personne physique", capital: "—", owner_rc: "19/00-0678901 A 15", regs: 2,
            staff: ["Hadj Salah Bouguerra", "Moussa Kherfi", "Adel Bouguerra", "Lakhdar Saci"],
            cats: &BOU_CATS, arts: boucherie_arts(), sups: &BOU_SUPPLIERS,
            people: ["Lakhdar Bouguerra", "Salah Hamadouche", "Abdelhamid Bensalem", "Messaoud Boulahia", "Fatima Belhadi", "Zoubir Kherfi",
                     "Ali Bentahar", "Khaled Djemai", "Rabah Mehenni", "Aicha Bousbia", "Nacer Laib", "Ammar Boudraa", "Mabrouk Cheriet",
                     "Saida Bensaci", "Tayeb Hamlaoui", "Larbi Zeghlache", "Bachir Gasmi", "Hocine Aouissi", "Zineb Fekih", "Mokhtar Benarab",
                     "Djamel Allouche", "Houria Messaoudene", "Abdelmalek Saci", "Ramdane Bouhenna", "Kamel Righi", "Fouad Chaouch",
                     "Halima Benmebarek", "Yazid Boukezzoula", "Noureddine Khelifa", "Badis Ferradj"],
            streets: &["Cité 1 014 Logements, Sétif", "Cité 8 Mai 1945, Sétif", "Ain Trick, Sétif", "Cité Tlidjene, Sétif", "El Hidhab, Sétif",
                       "Cité Bounechada, Sétif"],
            credit_every: 4, limits: &[10_000, 20_000, 30_000, 40_000], credit_use: 0.5,
            tickets: 85.0, lines: &[0.35, 0.65, 0.85, 0.95, 1.0], cash: 0.94, known: 0.25,
            rent: 70_000, salaries: 180_000, open: hm(8, 0), close: hm(19, 0), peaks: (10.0, 17.5), float: 2_000_000,
            loyalty: (10_000, 100, 500), refunds: 0.08, bank: "BNA Sétif", zone: "VIT", labels: 0.45,
        },
    }
}

// The shop is closed on the first day of each Eid; the butcher also on the second day of Eid al-Adha.
fn closed(p: Profile, day: NaiveDate) -> bool {
    day == d26(3, 20) || day == d26(5, 27) || (p == Profile::Boucherie && day == d26(5, 28))
}

// Ramadan 1447 (18 Feb – 19 Mar 2026), the days before each Eid, 8 March, weddings in summer, the sales seasons.
fn season(p: Profile, day: NaiveDate) -> f64 {
    if day.year() != 2026 {
        return 1.0;
    }
    let w = |a: NaiveDate, b: NaiveDate| (a..=b).contains(&day);
    let ramadan = w(d26(2, 18), d26(3, 16));
    let pre_fitr = w(d26(3, 10), d26(3, 19));
    let pre_adha = w(d26(5, 18), d26(5, 26));
    let after = w(d26(3, 21), d26(3, 23)) || w(d26(5, 28), d26(5, 30));
    let soldes = w(d26(1, 18), d26(2, 28)) || w(d26(7, 19), d26(8, 29));
    let summer = matches!(day.month(), 7 | 8);
    let weddings = matches!(day.month(), 6..=9);
    let women = w(d26(3, 1), d26(3, 8));
    let bf = w(d26(11, 26), d26(11, 30));
    let yearend = w(d26(12, 15), d26(12, 31));
    match p {
        Profile::Superette => {
            if pre_fitr || pre_adha { 1.35 } else if ramadan { 1.25 } else if after { 0.6 } else if summer { 0.95 } else { 1.0 }
        }
        Profile::Boucherie => {
            if w(d26(5, 29), d26(6, 8)) { 0.35 } else if pre_fitr { 1.6 } else if ramadan { 1.5 } else if pre_adha { 1.25 }
            else if w(d26(3, 21), d26(3, 23)) { 0.6 } else if summer { 1.1 } else { 1.0 }
        }
        Profile::Parfumerie => {
            if pre_fitr { 2.0 } else if women { 1.8 } else if pre_adha || bf { 1.5 } else if yearend { 1.4 } else if after { 0.5 }
            else if weddings { 1.2 } else if ramadan { 1.15 } else { 1.0 }
        }
        Profile::Cosmetiques => {
            if pre_fitr { 1.8 } else if women { 1.7 } else if bf { 1.5 } else if pre_adha { 1.4 } else if after { 0.5 }
            else if weddings || yearend { 1.2 } else { 1.0 }
        }
        Profile::Vetements => {
            if pre_fitr { 2.4 } else if pre_adha { 1.6 } else if after { 0.4 } else if soldes { 1.5 } else if bf { 1.4 } else if ramadan { 1.3 }
            else if w(d26(9, 1), d26(9, 20)) { 1.2 } else if weddings { 1.15 } else { 1.0 }
        }
        _ => {
            if pre_fitr { 1.9 } else if women { 1.8 } else if pre_adha { 1.5 } else if after { 0.5 } else if yearend { 1.4 }
            else if soldes || bf { 1.3 } else if weddings { 1.25 } else { 1.0 }
        }
    }
}

fn weekday_factor(p: Profile, day: NaiveDate) -> f64 {
    match (day.weekday(), p) {
        (Weekday::Fri, Profile::Superette) => 0.75,
        (Weekday::Fri, Profile::Boucherie) => 0.9,
        (Weekday::Fri, _) => 0.6,
        (Weekday::Thu, _) | (Weekday::Sat, _) => 1.15,
        _ => 1.0,
    }
}

// Opening hours of a day: on Friday the butcher works the morning only, the other shops open after the prayer.
fn hours(sp: &Spec, p: Profile, day: NaiveDate) -> (i64, i64) {
    if day.weekday() != Weekday::Fri {
        return (sp.open, sp.close);
    }
    match p {
        Profile::Superette => (sp.open, sp.close),
        Profile::Boucherie => (sp.open, hm(12, 15)),
        _ => (hm(14, 30), sp.close),
    }
}

// Promotions: first day, last day, name, kind, value, buy, free, bundle, targets.
enum T {
    Cat(&'static str),
    Brand(&'static str),
    Tag(&'static str),
    Art(&'static str),
}

struct Promo {
    from: NaiveDate,
    to: Option<NaiveDate>,
    name: &'static str,
    kind: &'static str,
    value: i64,
    buy: i64,
    free: i64,
    bundle: i64,
    targets: Vec<T>,
}

fn pct(from: NaiveDate, to: NaiveDate, name: &'static str, percent: i64, targets: Vec<T>) -> Promo {
    Promo { from, to: Some(to), name, kind: "percent", value: percent * 100, buy: 0, free: 0, bundle: 0, targets }
}

fn promos(p: Profile) -> Vec<Promo> {
    let start = d26(1, 1);
    match p {
        Profile::Superette => vec![
            Promo { from: start, to: None, name: "Pack de 6 Ifri 1,5 L à 220 DA", kind: "bundle", value: 22_000, buy: 0, free: 0, bundle: 6,
                    targets: vec![T::Art("Eau minérale Ifri 1,5 L")] },
            pct(d26(2, 15), d26(3, 19), "Ramadan : -10 % sur les dattes et le frik", 10,
                vec![T::Art("Dattes Deglet Nour 1 kg (boîte)"), T::Art("Frik 500 g")]),
            Promo { from: d26(4, 1), to: Some(d26(4, 30)), name: "3 pour 2 sur les yaourts Soummam", kind: "buy_get", value: 0, buy: 2, free: 1,
                    bundle: 0, targets: vec![T::Art("Yaourt aromatisé Soummam 110 g")] },
            pct(d26(7, 1), d26(8, 31), "Été : -10 % sur les jus", 10, vec![T::Art("Jus Rouiba 1 L"), T::Art("Jus Rouiba 20 cl")]),
            pct(d26(9, 1), d26(9, 20), "Rentrée : -15 % sur les biscuits", 15, vec![T::Cat("confiserie")]),
            pct(d26(12, 1), d26(12, 31), "Fin d'année : -10 % sur le café", 10, vec![T::Art("Café moulu Facto 250 g")]),
        ],
        Profile::Parfumerie => vec![
            pct(d26(3, 1), d26(3, 8), "Journée de la femme : -15 % sur les parfums femme", 15, vec![T::Cat("femme")]),
            pct(d26(3, 9), d26(3, 19), "Aïd el-Fitr : -10 % sur les coffrets", 10, vec![T::Cat("coffrets")]),
            pct(d26(5, 15), d26(5, 26), "Aïd el-Adha : -10 % sur les parfums homme", 10, vec![T::Cat("homme")]),
            Promo { from: d26(6, 1), to: Some(d26(8, 31)), name: "Été : 2 brumes pour 9 000 DA", kind: "bundle", value: 900_000, buy: 0, free: 0,
                    bundle: 2, targets: vec![T::Brand("Victoria's Secret")] },
            pct(d26(11, 26), d26(11, 30), "Black Friday : -20 % sur Lattafa", 20, vec![T::Brand("Lattafa")]),
            pct(d26(12, 15), d26(12, 31), "Fêtes de fin d'année : -10 % sur les parfums", 10, vec![T::Cat("femme"), T::Cat("homme")]),
        ],
        Profile::Cosmetiques => vec![
            pct(d26(3, 1), d26(3, 8), "Journée de la femme : -20 % sur le maquillage", 20,
                vec![T::Cat("teint"), T::Cat("yeux"), T::Cat("levres"), T::Cat("ongles")]),
            pct(d26(3, 10), d26(3, 19), "Aïd el-Fitr : -15 % sur les soins du visage", 15, vec![T::Cat("visage")]),
            Promo { from: d26(4, 1), to: Some(d26(5, 15)), name: "Vernis Flormar : 3 achetés, 1 offert", kind: "buy_get", value: 0, buy: 3,
                    free: 1, bundle: 0, targets: vec![T::Art("Flormar Vernis à ongles")] },
            pct(d26(6, 15), d26(8, 31), "Été : -20 % sur les solaires", 20,
                vec![T::Art("La Roche-Posay Anthelios SPF50+ 50 ml"), T::Art("Garnier Ambre Solaire SPF50 200 ml")]),
            pct(d26(11, 26), d26(11, 30), "Black Friday : -25 % sur Maybelline", 25, vec![T::Brand("Maybelline")]),
            pct(d26(12, 10), d26(12, 31), "Fin d'année : -15 % sur les fonds de teint", 15, vec![T::Cat("teint")]),
        ],
        Profile::Vetements => vec![
            Promo { from: start, to: None, name: "2 hijabs jersey pour 1 500 DA", kind: "bundle", value: 150_000, buy: 0, free: 0, bundle: 2,
                    targets: vec![T::Art("Hijab jersey")] },
            pct(d26(1, 18), d26(2, 7), "Soldes d'hiver : -30 %", 30, vec![T::Tag("hiver25")]),
            pct(d26(2, 8), d26(2, 28), "Soldes d'hiver, 2e démarque : -50 %", 50, vec![T::Tag("hiver25")]),
            pct(d26(7, 19), d26(8, 8), "Soldes d'été : -30 %", 30, vec![T::Tag("ete26"), T::Tag("fetes26")]),
            pct(d26(8, 9), d26(8, 29), "Soldes d'été, 2e démarque : -50 %", 50, vec![T::Tag("ete26")]),
            pct(d26(11, 26), d26(11, 30), "Black Friday : -20 % sur les manteaux", 20, vec![T::Cat("manteaux")]),
        ],
        Profile::Sacs => vec![
            pct(d26(1, 18), d26(2, 28), "Soldes d'hiver : -30 % sur les sacs", 30, vec![T::Cat("main"), T::Cat("bandouliere"), T::Cat("cabas")]),
            pct(d26(3, 1), d26(3, 8), "Journée de la femme : -15 % sur les bijoux et montres", 15, vec![T::Cat("bijoux"), T::Cat("montres")]),
            pct(d26(7, 19), d26(8, 29), "Soldes d'été : -30 %", 30, vec![T::Cat("cabas"), T::Cat("lunettes"), T::Cat("foulards")]),
            pct(d26(11, 26), d26(11, 30), "Black Friday : -20 % sur David Jones", 20, vec![T::Brand("David Jones")]),
            pct(d26(12, 10), d26(12, 31), "Fin d'année : -10 % sur les pochettes de soirée", 10, vec![T::Cat("pochettes")]),
        ],
        _ => vec![
            pct(d26(2, 18), d26(3, 19), "Ramadan : -10 % sur la viande hachée et la viande à chorba", 10,
                vec![T::Art("Viande hachée de bœuf"), T::Art("Viande d'agneau pour chorba")]),
            Promo { from: d26(6, 1), to: Some(d26(8, 31)), name: "Été : 10 brochettes de dinde pour 1 300 DA", kind: "bundle", value: 130_000,
                    buy: 0, free: 0, bundle: 10, targets: vec![T::Art("Brochette de dinde (la pièce)")] },
            pct(d26(8, 24), d26(8, 26), "Mawlid : -10 % sur la volaille", 10, vec![T::Cat("volaille")]),
            pct(d26(12, 1), d26(12, 31), "Hiver : -10 % sur le bœuf à ragoût", 10, vec![T::Art("Bœuf à ragoût")]),
        ],
    }
}

// ---------- the builder ----------

struct Item {
    pid: i64,
    art: usize,
    price: i64,
    cost: i64,
    pop: f64,
    keep: f64,
    demand: f64,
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
    Credit,
    Cash,
}

// What becomes of a reservation: picked up, cancelled by the customer (deposit refunded), never picked up
// (the manager refunds the deposit once the hold is over), or never picked up and the deposit kept.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fate {
    Pickup,
    Cancel,
    Expire,
    Keep,
}

// A reservation followed by the demo: its articles (item, qty), the day something happens (pickup or cancel).
struct Resa {
    id: i64,
    lines: Vec<(usize, f64)>,
    fate: Fate,
    when: NaiveDate,
    hold: NaiveDate,
    ready: bool,
}

struct Shop<'a> {
    conn: &'a Connection,
    p: Profile,
    sp: Spec,
    rng: Rng,
    today: NaiveDate,
    start: NaiveDate,
    store: i64,
    // 0 admin, 1 manager, 2 and 3 cashiers, 4 storekeeper.
    users: Vec<Ctx>,
    regs: Vec<Reg>,
    items: Vec<Item>,
    // Template of each article (0: not in the catalogue yet).
    tpl: Vec<i64>,
    cats: BTreeMap<&'static str, i64>,
    brands: BTreeMap<&'static str, (i64, u32)>,
    values: BTreeMap<String, i64>,
    suppliers: Vec<i64>,
    customers: Vec<Cust>,
    cum: Vec<f64>,
    cum_items: Vec<usize>,
    uid: u64,
    bl: u32,
    barcode: u32,
    accounts: Vec<String>,
    recent: Vec<i64>,
    // An article brought back to be exchanged: (day, sale, sale line, item, customer).
    back: Vec<(NaiveDate, i64, i64, usize, Option<usize>)>,
    company_sales: Vec<i64>,
    big_gap_day: NaiveDate,
    credit_note_done: bool,
    exchanges: i64,
    sheep_receipts: Vec<i64>,
    // Units held for open reservations, per product.
    held: BTreeMap<i64, f64>,
    resas: Vec<Resa>,
    resa_count: u32,
    // Cutting templates, by kind of carcass (1 lamb, 2 beef).
    cut_tpl: [i64; 3],
    markdowns: i64,
    last_count: Option<NaiveDate>,
    // Articles planned to come back for an exchange.
    backs: u32,
}

pub(crate) fn fill_days(conn: &Connection, admin: Ctx, p: Profile, now: NaiveDateTime, start: NaiveDate, seed: u64) -> Result<Summary> {
    let today = now.date();
    let mut s = Shop::setup(conn, admin, p, today, start, seed)?;
    let opening = start - Duration::days(1);
    for sup in 0..s.sp.sups.len() {
        if !s.special_sup(sup) {
            s.restock(sup, opening, true, None)?;
        }
    }
    s.print_labels(opening, hm(18, 0))?;
    let mut day = start;
    while day < today {
        s.run_day(day, None)?;
        day += Duration::days(1);
    }
    s.run_day(today, Some(now))?;
    db::set_clock(None);
    let mut out = summary(conn, start, today, s.accounts.clone(), s.scale_labels())?;
    out.notes = s.notes()?;
    Ok(out)
}

fn mean_qty(q: Q) -> f64 {
    let mut r = Rng(7);
    (0..400).map(|_| sample_qty(&mut r, q)).sum::<f64>() / 400.0
}

fn sample_qty(rng: &mut Rng, q: Q) -> f64 {
    match q {
        Q::One => 1.0,
        Q::Few => {
            let x = rng.f();
            if x < 0.8 { 1.0 } else if x < 0.95 { 2.0 } else { 3.0 }
        }
        Q::Bread => [1.0, 2.0, 2.0, 3.0, 4.0, 4.0, 5.0, 6.0, 8.0, 10.0][rng.below(10)],
        Q::Milk => [1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 4.0][rng.below(7)],
        Q::Pack(n) => {
            let x = rng.f();
            if x < 0.5 { 1.0 } else if x < 0.75 { 2.0 } else if x < 0.9 { 3.0 } else { n }
        }
        // The scale weighs to 5 g.
        Q::Kg(lo, hi) => (((lo + rng.f() * (hi - lo)) * 200.0).round() / 200.0).max(0.05),
    }
}

impl<'a> Shop<'a> {
    fn setup(conn: &'a Connection, admin: Ctx, p: Profile, today: NaiveDate, start: NaiveDate, seed: u64) -> Result<Shop<'a>> {
        let days = (today - start).num_days().max(1);
        let store = admin.store_id.unwrap_or(1);
        let sp = spec(p);
        let n = sp.arts.len();
        let mut s = Shop {
            conn, p, sp, rng: Rng(seed ^ 0x5409_0000 ^ (p as u64) << 20), today, start, store, users: vec![], regs: vec![], items: vec![],
            tpl: vec![0; n], cats: BTreeMap::new(), brands: BTreeMap::new(), values: BTreeMap::new(), suppliers: vec![], customers: vec![],
            cum: vec![], cum_items: vec![], uid: 0, bl: 0, barcode: 0, accounts: vec![], recent: vec![], back: vec![], company_sales: vec![],
            big_gap_day: start + Duration::days(days * 3 / 5), credit_note_done: false, exchanges: 0, sheep_receipts: vec![],
            held: BTreeMap::new(), resas: vec![], resa_count: 0, cut_tpl: [0; 3], markdowns: 0, last_count: None, backs: 0,
        };
        s.company(admin)?;
        s.suppliers()?;
        s.catalogue()?;
        s.customers()?;
        s.demand();
        s.setup_more()?;
        Ok(s)
    }

    fn company(&mut self, admin: Ctx) -> Result<()> {
        let conn = self.conn;
        let (name, store, address, phone, mail) = company(self.p);
        let k = self.p as usize;
        crate::admin::save_company(conn, &admin, &crate::admin::Company {
            name: name.into(),
            legal_form: Some(self.sp.legal.into()),
            capital: Some(self.sp.capital.into()),
            address: Some(address.into()),
            phone: Some(phone.into()),
            email: Some(mail.into()),
            rc: Some(self.sp.owner_rc.into()),
            nif: Some(format!("0001{:02}{:09}", 16 + k, 400_123_456 + k * 1_111)),
            nis: Some(format!("0001{:02}{:09}", 16 + k, 190_456_789 + k * 777)),
            ai: Some(format!("{:02}0{:08}", 16 + k, 40_123_456 + k * 313)),
        })?;
        crate::admin::save_store(conn, &admin, &crate::admin::Store {
            id: Some(self.store), name: store.into(), address: Some(address.into()), phone: Some(phone.into()), active: true,
        })?;
        if self.sp.regs > 1 {
            crate::admin::save_register(conn, &admin, &crate::admin::Register { id: None, store_id: self.store, name: "Caisse 2".into(), active: true })?;
        }
        let short: String = name.chars().take(40).collect();
        crate::shop::save_branding(conn, &admin, &crate::shop::Branding {
            name: short, language: "fr".into(), color: self.sp.colour.into(), logo: None,
        })?;
        call(conn, &admin, "save_catalog_settings",
             json!({ "settings": { "scale_prefix_weight": "21", "scale_prefix_price": "23", "scale_price_unit": "dinars" } }))?;
        let (cpp, value, min) = self.sp.loyalty;
        call(conn, &admin, "save_loyalty_settings", json!({ "settings": {
            "enabled": true, "cents_per_point": cpp, "points_value": value, "min_redeem": min, "reminder_days": 60 } }))?;
        let role = |code: &str| -> Result<i64> { Ok(conn.query_row("SELECT id FROM role WHERE code = ?1", [code], |r| r.get(0))?) };
        let admin_name: String = conn.query_row("SELECT name FROM app_user WHERE id = ?1", [admin.user_id], |r| r.get(0))?;
        self.accounts.push(format!("{admin_name} — Admin (bureau) — identifiant admin / mot de passe demo1234 — PIN 1234"));
        let mut users = vec![admin];
        let staff = self.sp.staff;
        for (name, (code, pin)) in staff.iter().zip([("manager", MANAGER_PIN), ("cashier", "1111"), ("cashier", "4444"), ("stock", "3333")]) {
            let id = auth::save_user(conn, &users[0], &UserInput {
                id: None, name: name.to_string(), login: None, password: None, pin: Some(pin.into()), badge: None,
                role_id: role(code)?, active: true, store_ids: vec![self.store],
            })?;
            users.push(ctx_of(conn, id, pin, self.store)?);
            let label = match code { "manager" => "Gérant", "cashier" => "Caissier", _ => "Magasinier" };
            self.accounts.push(format!("{name} — {label} — PIN {pin}"));
        }
        self.users = users;
        let regs = ids(conn, "SELECT id FROM register WHERE store_id = ?1 ORDER BY id", [self.store])?;
        self.regs = regs.iter().take(self.sp.regs).enumerate().map(|(k, id)| Reg { id: *id, op: 2 + k, session: None }).collect();
        Ok(())
    }

    fn suppliers(&mut self) -> Result<()> {
        let conn = self.conn;
        for (i, s) in self.sp.sups.iter().enumerate() {
            let id = call(conn, &self.users[0], "supplier_save", json!({ "supplier": {
                "name": s.name, "contact": s.contact, "wilaya": s.wilaya, "payment_days": s.days, "opening_balance": s.opening * 100,
                "phone": format!("0661 {:02} {:02} {:02}", 30 + i, (i * 17 + 7) % 100, (i * 31 + 11) % 100),
                "address": s.name.rsplit(", ").next().unwrap_or(s.wilaya),
                "nif": format!("0002{:02}0{:08}", 16 + i, 31_000_000 + i * 104_729), "rc": format!("{:02}/00-02{:05} B 1{}", 16 + i, 20_000 + i * 977, i),
                "notes": if s.days == 0 { "Payé comptant à la livraison" } else { "" } } }))?;
            self.suppliers.push(id.as_i64().unwrap_or(0));
        }
        Ok(())
    }

    fn special_sup(&self, sup: usize) -> bool {
        self.p == Profile::Boucherie && sup == 4
    }

    fn catalogue(&mut self) -> Result<()> {
        let conn = self.conn;
        for (key, parent, name, ar) in self.sp.cats {
            let parent_id = if parent.is_empty() { None } else { self.cats.get(parent).copied() };
            let id = call(conn, &self.users[0], "save_category", json!({ "category": {
                "id": null, "name": name, "name_ar": ar, "parent_id": parent_id, "active": true } }))?;
            self.cats.insert(key, id.as_i64().unwrap_or(0));
        }
        let mut brands: Vec<&'static str> = vec![];
        for x in &self.sp.arts {
            if !x.brand.is_empty() && !brands.contains(&x.brand) {
                brands.push(x.brand);
            }
        }
        for (k, b) in brands.into_iter().enumerate() {
            let id = call(conn, &self.users[0], "save_brand", json!({ "id": null, "name": b }))?;
            self.brands.insert(b, (id.as_i64().unwrap_or(0), 2_100 + k as u32 * 37));
        }
        for (attr, attr_ar) in ATTR_AR {
            let mut vals: Vec<&str> = vec![];
            for x in &self.sp.arts {
                for (a, vs) in &x.axes {
                    if *a == attr {
                        for v in vs.iter() {
                            if !vals.contains(&v.0) {
                                vals.push(v.0);
                            }
                        }
                    }
                }
            }
            if vals.is_empty() {
                continue;
            }
            call(conn, &self.users[0], "save_attribute", json!({ "attribute": { "id": null, "name": attr, "name_ar": attr_ar,
                "values": vals.iter().map(|v| json!({ "id": null, "name": v, "name_ar": value_ar(v) })).collect::<Vec<_>>() } }))?;
            for v in vals {
                let id: i64 = conn.query_row(
                    "SELECT v.id FROM attribute_value v JOIN attribute a ON a.id = v.attribute_id WHERE a.name = ?1 AND v.name = ?2",
                    params![attr, v], |r| r.get(0))?;
                self.values.insert(format!("{attr}:{v}"), id);
            }
        }
        // A collection no longer reordered is still on the shelves for two months (sold off in the sales).
        for k in 0..self.sp.arts.len() {
            let x = &self.sp.arts[k];
            if x.from.is_none_or(|f| f < self.start) && x.until.is_none_or(|u| u + Duration::days(60) >= self.start) {
                self.create(k)?;
            }
        }
        Ok(())
    }

    fn next_barcode(&mut self, brand: &str) -> String {
        self.barcode += 1;
        let internal = matches!(self.p, Profile::Vetements | Profile::Sacs | Profile::Boucherie);
        match self.brands.get(brand).filter(|_| !internal) {
            Some((_, maker)) => catalog::ean13(&format!("613{maker:04}{:05}", self.barcode)),
            // Codes printed by the shop: prefix 20 (21 and 23 are the scale labels).
            None => catalog::ean13(&format!("20{:010}", 10_000 + self.barcode as u64 * 7)),
        }
    }

    // One article through the article screen, with its variants (every combination of its attributes).
    fn create(&mut self, k: usize) -> Result<()> {
        let conn = self.conn;
        let x = self.sp.arts[k].clone();
        let mut rows: Vec<(Vec<i64>, i64, f64)> = vec![(vec![], x.price, 1.0)];
        for (ai, (attr, vals)) in x.axes.iter().enumerate() {
            let tot: f64 = vals.iter().map(|v| v.2).sum();
            let mut next = vec![];
            for (vids, p, w) in &rows {
                for (vi, (v, vp, vw)) in vals.iter().enumerate() {
                    let mut vids = vids.clone();
                    vids.push(self.values[&format!("{attr}:{v}")]);
                    let price = if ai == 0 && !x.p0.is_empty() { x.p0[vi] } else if *vp > 0 { *vp } else { *p };
                    next.push((vids, price, w * vw / tot));
                }
            }
            rows = next;
        }
        let mut variants = vec![];
        let mut costs = vec![];
        for (vals, p, _) in &rows {
            let mut barcodes = vec![];
            if x.scale.is_none() {
                barcodes.push(json!({ "code": self.next_barcode(x.brand), "qty": 1.0, "label": null }));
                if x.pack > 1.0 && self.p == Profile::Superette {
                    let n = x.pack;
                    barcodes.push(json!({ "code": self.next_barcode(x.brand), "qty": n,
                                          "label": if n >= 12.0 { format!("Carton de {n}") } else { format!("Pack de {n}") } }));
                }
            }
            // Prices include VAT; the margin is taken on the price without VAT.
            let cost = p * 100 * 100 / (100 + x.tva) * 100 / (100 + x.margin);
            costs.push(cost);
            variants.push(json!({ "id": null, "value_ids": vals, "sale_price": p * 100, "cost_price": cost, "scale_code": x.scale,
                                  "active": true, "barcodes": barcodes, "initial_qty": 0.0 }));
        }
        let out = call(conn, &self.users[0], "save_template", json!({
            "template": { "id": null, "name": x.fr, "name_ar": x.ar, "category_id": self.cats.get(x.cat), "brand_id": self.brands.get(x.brand).map(|b| b.0),
                          "tva_rate": x.tva, "uom": if x.scale.is_some() || x.carcass { "kg" } else { "unit" }, "by_weight": x.scale.is_some(),
                          "track_lots": x.lots.is_some(), "max_price": x.max.map(|m| m * 100), "image": null, "active": true,
                          "service": x.service },
            "variants": variants }))?;
        let tid = out["id"].as_i64().unwrap_or(0);
        self.tpl[k] = tid;
        let pids = ids(conn, "SELECT id FROM product WHERE template_id = ?1 ORDER BY id", [tid])?;
        let n = rows.len() as f64;
        let zone = self.sp.zone;
        let shelf = format!("{zone}-{}", self.sp.cats.iter().position(|c| c.0 == x.cat).unwrap_or(0) + 1);
        for (pid, ((_, p, w), cost)) in pids.iter().zip(rows.iter().zip(costs)) {
            let keep = if x.keep <= 0.0 { 0.0 } else if w * n >= 0.95 { x.keep } else { (x.keep / 2.0).ceil() };
            self.items.push(Item { pid: *pid, art: k, price: p * 100, cost, pop: x.pop * w, keep, demand: 0.0 });
            if x.service {
                continue;
            }
            call(conn, &self.users[0], "supplier_product_save", json!({ "item": {
                "supplier_id": self.suppliers[x.sup], "product_id": pid, "ref": format!("REF-{pid:05}"), "last_price": cost,
                "pack_qty": x.pack, "preferred": true } }))?;
        }
        if !x.service {
            call(conn, &self.users[4], "shelf_save", json!({ "product_ids": pids, "shelf": shelf }))?;
        }
        Ok(())
    }

    fn customers(&mut self) -> Result<()> {
        let conn = self.conn;
        let k = self.p as usize;
        for (i, name) in self.sp.people.iter().enumerate() {
            let credit = i % self.sp.credit_every == 0;
            let limit = if credit { self.sp.limits[(i / self.sp.credit_every) % self.sp.limits.len()] * 100 } else { 0 };
            let id = call(conn, &self.users[0], "save_customer", json!({ "customer": {
                "name": name, "phone": format!("0{} {:02} {:02} {:02}", ["550", "661", "770"][i % 3], (i * 7 + 11) % 100, (i * 13 + k) % 100, (i * 29 + 3) % 100),
                "address": self.sp.streets[i % self.sp.streets.len()], "kind": "person",
                "loyalty_card": catalog::ean13(&format!("299{k}{:08}", i + 1)),
                "credit_allowed": credit, "credit_limit": limit,
                "notes": if credit { "Carnet de crédit" } else { "" } } }))?;
            let id = id.as_i64().unwrap_or(0);
            self.customers.push(Cust { id, kind: "person", credit, freq: 1.0 + (i % 5) as f64, pay_every: 7 + (i % 4) as i64 * 3 });
            // The paper notebook taken over on the first day.
            if credit && (self.p == Profile::Superette || i % 2 == 0) {
                call(conn, &self.users[0], "customer_adjust", json!({
                    "id": id, "amount": limit * (1 + i as i64 % 3) / 6 / 100 * 100, "note": "Reprise du carnet papier", "opening": true,
                    "date": (self.start - Duration::days(1)).to_string() }))?;
            }
        }
        if self.p == Profile::Boucherie {
            let id = call(conn, &self.users[0], "save_customer", json!({ "customer": {
                "name": "Restaurant Le Bosphore", "phone": "036 93 40 12", "address": "Avenue du 1er Novembre, Sétif", "kind": "company",
                "nif": "000219001234561", "rc": "19/00-0234561 B 18", "nis": "000219019876541", "ai": "19050123456",
                "credit_allowed": true, "credit_limit": 40_000_000, "notes": "Livraison deux fois par semaine, facture et virement en fin de mois" } }))?;
            self.customers.push(Cust { id: id.as_i64().unwrap_or(0), kind: "company", credit: true, freq: 0.0, pay_every: 30 });
        }
        Ok(())
    }

    // Expected daily units of each item on an ordinary day, and the weights of the baskets.
    fn demand(&mut self) {
        let mean_lines: f64 = {
            let l = self.sp.lines;
            (0..l.len()).map(|k| (k + 1) as f64 * (l[k] - if k == 0 { 0.0 } else { l[k - 1] })).sum()
        };
        let total: f64 = self.items.iter().filter(|it| !self.sp.arts[it.art].special).map(|it| it.pop).sum::<f64>().max(1e-9);
        let mut acc = 0.0;
        self.cum.clear();
        self.cum_items.clear();
        for (i, it) in self.items.iter_mut().enumerate() {
            let x = &self.sp.arts[it.art];
            if x.special || it.pop <= 0.0 {
                it.demand = 0.0;
                continue;
            }
            it.demand = self.sp.tickets * mean_lines * it.pop / total * mean_qty(x.q);
            acc += it.pop;
            self.cum.push(acc);
            self.cum_items.push(i);
        }
        // Reorder rules follow.
        for it in &self.items {
            let x = &self.sp.arts[it.art];
            if x.special {
                continue;
            }
            let (min, max) = if x.scale.is_some() {
                ((it.demand * 1.0 * 10.0).ceil() / 10.0, (it.demand * 3.0).ceil().max(1.0))
            } else {
                let min = (it.demand * 3.0).ceil().max(it.keep.max(1.0));
                (min, (it.demand * 12.0).ceil().max(min + x.pack))
            };
            let _ = call(self.conn, &self.users[4], "reorder_save", json!({ "product_id": it.pid, "min_qty": min, "max_qty": max }));
        }
    }

    // ---------- purchasing ----------

    fn delivers(&self, sup: usize, d: NaiveDate) -> bool {
        let when = self.sp.sups[sup].when;
        !closed(self.p, d) && if when.is_empty() { d.weekday() != Weekday::Fri } else { when.contains(&d.weekday()) }
    }

    fn days_to_next(&self, sup: usize, d: NaiveDate) -> i64 {
        (1..=14).find(|n| self.delivers(sup, d + Duration::days(*n))).unwrap_or(7)
    }

    // The supplier brings every article back to what sells until its next visit (more before a busy period).
    fn restock(&mut self, sup: usize, day: NaiveDate, opening: bool, only: Option<usize>) -> Result<()> {
        let conn = self.conn;
        let gap = self.days_to_next(sup, day) as f64;
        let peak = (0..=gap as i64 + 2).map(|n| season(self.p, day + Duration::days(n))).fold(0.0, f64::max);
        let mut lines = vec![];
        for i in 0..self.items.len() {
            let it = &self.items[i];
            let x = &self.sp.arts[it.art];
            if x.sup != sup || x.service || x.cut > 0 || (x.special && it.keep <= 0.0) || only.is_some_and(|k| it.art != k)
                || (!opening && x.until.is_some_and(|u| day > u)) {
                continue;
            }
            // Clothes: the supplier is out of a size now and then, so some sizes stay short even after a big delivery.
            let held = self.held.get(&it.pid).copied().unwrap_or(0.0);
            if self.p == Profile::Vetements && !opening && only.is_none() && held <= 0.0 && !x.axes.is_empty() && self.rng.chance(0.25) {
                continue;
            }
            // Units held for customers are ordered on top (a size ordered for a customer).
            let have = qty_in_store(conn, it.pid, self.store)? - held;
            let dem = it.demand * peak;
            let safety = match x.q {
                // Bread is ordered for the day only: what is left at night is thrown away.
                Q::Bread => -0.3,
                Q::Kg(..) | Q::Milk => 0.4,
                _ => 1.5,
            };
            let target = if opening || only.is_some() { dem * if x.scale.is_some() { 2.0 } else { 14.0 } } else { dem * (gap + safety) * 1.2 }
                .max(it.keep);
            let need = target - have;
            let qty = if x.scale.is_some() {
                if need < 0.5 {
                    continue;
                }
                (need * (1.0 + self.rng.f() * 0.08) * 10.0).round() / 10.0
            } else {
                if need < x.pack * 0.5 || need < 0.5 {
                    continue;
                }
                (need / x.pack).ceil() * x.pack
            };
            // Now and then a lot with a short date (sold cheaper by the supplier): marked down before it expires.
            let short = !opening && x.lots.is_some() && match self.p {
                Profile::Superette => x.cat == "lait" && self.rng.chance(0.06),
                Profile::Cosmetiques => self.rng.chance(0.05),
                _ => false,
            };
            let lot = x.lots.map(|days| {
                // The stock taken over on the first day: some lots are already old.
                let expiry = if opening && i % 6 == 0 {
                    self.start + Duration::days(10 + (i as i64 * 37) % 200)
                } else if short {
                    day + Duration::days(if self.p == Profile::Superette { 3 } else { 35 + (i as i64 * 7) % 30 })
                } else {
                    day + Duration::days(days)
                };
                (format!("L{}{:02}", day.format("%y%m%d"), sup), expiry.to_string())
            });
            // Slow articles taken over on the first day: a few old units about to expire, some already past their date
            // (taken off the shelves on the first morning).
            if opening && x.lots.is_some() && it.demand < 1.0 && i % 3 == 0 {
                let expiry = self.start + Duration::days(if i % 2 == 0 { -1 } else { 2 + i as i64 % 4 });
                lines.push((i, 3.0, it.cost, Some((format!("R{}", self.start.format("%y%m")), expiry.to_string()))));
            }
            lines.push((i, qty, it.cost, lot));
        }
        // The butcher's carcasses come with the abattoir's delivery, and are cut at once.
        let carcasses = if self.p == Profile::Boucherie && sup == 0 && only.is_none() { self.carcass_needs(day, opening)? } else { vec![] };
        for (c, kg) in &carcasses {
            lines.push((*c, *kg, self.items[*c].cost, None));
        }
        if lines.is_empty() {
            return Ok(());
        }
        let (open, _) = hours(&self.sp, self.p, day);
        let t = if opening { hm(15, 0) + sup as i64 * 600 } else { (open - hm(1, 0)).max(hm(5, 0)) + sup as i64 * 240 };
        db::set_clock(Some(at(day, t)));
        self.receipt(sup, day, &lines)?;
        for (c, kg) in carcasses {
            db::set_clock(Some(at(day, t + hm(0, 20))));
            self.cut(c, kg)?;
        }
        Ok(())
    }

    // A delivery with its invoice: the wholesaler gives a discount, sometimes free units; cash suppliers charge the stamp.
    #[allow(clippy::type_complexity)]
    fn receipt(&mut self, sup: usize, day: NaiveDate, lines: &[(usize, f64, i64, Option<(String, String)>)]) -> Result<i64> {
        let conn = self.conn;
        self.bl += 1;
        let bl = self.bl;
        let s = &self.sp.sups[sup];
        let json_lines: Vec<Value> = lines
            .iter()
            .enumerate()
            .map(|(k, (i, qty, cost, lot))| {
                let discount = if s.days >= 15 && s.opening > 0 { 2.0 } else { 0.0 };
                let x = &self.sp.arts[self.items[*i].art];
                let free = if bl % 7 == 0 && k == 0 && *qty >= 12.0 && x.scale.is_none() && !x.carcass { (qty / 12.0).floor() } else { 0.0 };
                json!({ "product_id": self.items[*i].pid, "qty": qty, "unit_cost": cost,
                        "lot_code": lot.as_ref().map(|l| l.0.clone()), "expiry": lot.as_ref().map(|l| l.1.clone()),
                        "sale_price": null, "discount": discount, "free_qty": free })
            })
            .collect();
        let gross: f64 = json_lines.iter().map(|l| l["qty"].as_f64().unwrap_or(0.0) * l["unit_cost"].as_f64().unwrap_or(0.0)).sum();
        let stamp = if s.days == 0 { ((gross / 100.0 / 100.0).round() as i64).clamp(5, 10_000) * 100 } else { 0 };
        let discount_pct = if s.days > 0 && bl % 5 == 0 { 1.0 } else { 0.0 };
        let rid = call(conn, &self.users[4], "receipt_save", json!({ "receipt": {
            "id": null, "supplier_id": self.suppliers[sup], "supplier": null, "reference": format!("BL-{}-{:04}", day.format("%y%m%d"), bl),
            "invoice_number": format!("FA-{}-{:04}", day.format("%y%m"), bl), "invoice_date": day.to_string(),
            "lines": json_lines, "stamp": stamp, "discount_pct": discount_pct, "costs": 0, "costs_label": null } }))?
        .as_i64()
        .unwrap_or(0);
        let total = call(conn, &self.users[4], "receipt_validate", json!({ "id": rid }))?.as_i64().unwrap_or(0);
        if s.days == 0 && total > 0 {
            self.pay_supplier(sup, Some(rid), total, "cash", None, day)?;
        }
        Ok(rid)
    }

    fn pay_supplier(&mut self, sup: usize, receipt: Option<i64>, amount: i64, method: &str, reference: Option<String>, day: NaiveDate) -> Result<()> {
        call(self.conn, &self.users[0], "supplier_payment_add", json!({ "payment": {
            "supplier_id": self.suppliers[sup], "receipt_id": receipt, "amount": amount, "method": method,
            "reference": reference, "date": day.to_string(), "note": null } }))?;
        Ok(())
    }

    // Sunday: what is due is paid by cheque or transfer; the last supplier with terms waits in the last weeks.
    fn supplier_payments(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(15, 30))));
        let late = (0..self.sp.sups.len()).rev().find(|s| self.sp.sups[*s].days > 0);
        for sup in 0..self.sp.sups.len() {
            let days = self.sp.sups[sup].days;
            if days == 0 || (Some(sup) == late && (self.today - day).num_days() < 40) {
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
            let (method, reference) = if self.rng.chance(0.5) {
                ("cheque", Some(format!("CHQ {:07}", 3_200_000 + self.rng.range(0, 99_999))))
            } else {
                ("transfer", Some(format!("VIR-{}-{}", day.format("%Y%m%d"), sup + 1)))
            };
            self.pay_supplier(sup, None, amount, method, reference, day)?;
        }
        Ok(())
    }

    // The Eid sheep: two lorries from the breeder, paid cash; the unsold ones go back to him after the Eid.
    fn sheep_delivery(&mut self, day: NaiveDate, n: [f64; 2]) -> Result<()> {
        let sheep = self.sheep();
        let lines: Vec<(usize, f64, i64, Option<(String, String)>)> =
            sheep.iter().zip(n).filter(|(_, q)| *q > 0.0).map(|(i, q)| (*i, q, self.items[*i].cost, None)).collect();
        db::set_clock(Some(at(day, hm(7, 0))));
        let rid = self.receipt(4, day, &lines)?;
        self.sheep_receipts.push(rid);
        Ok(())
    }

    fn sheep_return(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(19, 45))));
        for rid in self.sheep_receipts.clone().into_iter().rev() {
            let lines: Vec<(i64, i64)> = conn
                .prepare("SELECT id, product_id FROM receipt_line WHERE receipt_id = ?1")?
                .query_map([rid], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let mut back = vec![];
            for (line, pid) in lines {
                let qty: f64 = conn.query_row("SELECT qty FROM receipt_line WHERE id = ?1", [line], |r| r.get(0))?;
                let have = qty_in_store(conn, pid, self.store)?.floor().min(qty);
                if have >= 1.0 {
                    back.push(json!({ "line_id": line, "qty": have }));
                }
            }
            if !back.is_empty() {
                call(conn, &self.users[4], "receipt_return", json!({ "id": rid, "lines": back }))?;
            }
        }
        Ok(())
    }

    fn order_sent(&mut self, day: NaiveDate) -> Result<()> {
        let Some(sup) = (0..self.sp.sups.len()).find(|s| self.sp.sups[*s].days > 0) else { return Ok(()) };
        let lines: Vec<Value> = self
            .items
            .iter()
            .filter(|it| self.sp.arts[it.art].sup == sup && !self.sp.arts[it.art].special && self.sp.arts[it.art].until.is_none())
            .take(5)
            .map(|it| json!({ "product_id": it.pid, "qty": (it.demand * 10.0).ceil().max(self.sp.arts[it.art].pack.max(2.0)), "unit_price": it.cost }))
            .collect();
        if lines.is_empty() {
            return Ok(());
        }
        db::set_clock(Some(at(day, hm(16, 0))));
        let id = call(self.conn, &self.users[0], "po_save", json!({ "order": { "id": null, "supplier_id": self.suppliers[sup],
            "expected_date": (day + Duration::days(4)).to_string(), "note": "Commande de réassort", "lines": lines } }))?;
        call(self.conn, &self.users[0], "po_send", json!({ "id": id }))?;
        Ok(())
    }

    // ---------- the till ----------

    fn next_uid(&mut self) -> String {
        self.uid += 1;
        format!("{:?}-{:07}", self.p, self.uid).to_lowercase()
    }

    fn open(&mut self, r: usize, t: NaiveDateTime) -> Result<()> {
        db::set_clock(Some(t));
        let id = call(self.conn, &self.users[self.regs[r].op], "session_open",
                      json!({ "register_id": self.regs[r].id, "counts": counts_for(self.sp.float) }))?;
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
        let gap = if r == 0 && t.date() == self.big_gap_day {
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

    // In the afternoon the manager takes the notes to the bank.
    fn bank_deposit(&mut self, r: usize) -> Result<()> {
        let Some(session) = self.regs[r].session else { return Ok(()) };
        let cash = self.expected_cash(session)?;
        let keep = self.sp.float * 3;
        let amount = ((cash - keep) / 1_000_000) * 1_000_000;
        if amount < 5_000_000 {
            return Ok(());
        }
        let op = self.regs[r].op;
        let mut args = json!({ "kind": "out", "amount": amount, "reason": format!("Versement à la banque ({})", self.sp.bank) });
        if !self.users[op].can("cash.movement") {
            args["approval"] = approval(self.conn, &self.users[op], "cash.movement", MANAGER_PIN)?;
        }
        call(self.conn, &self.users[op], "cash_movement", args)?;
        Ok(())
    }

    fn pick(&mut self) -> usize {
        let k = self.rng.weighted(&self.cum);
        self.cum_items.get(k).copied().unwrap_or(0)
    }

    // Another colour or size of the same model, in stock.
    fn sibling(&mut self, i: usize, qty: f64) -> Result<Option<usize>> {
        let art = self.items[i].art;
        let mut cands: Vec<usize> = (0..self.items.len()).filter(|j| *j != i && self.items[*j].art == art).collect();
        let n = cands.len();
        for k in 0..n {
            cands.swap(k, k + self.rng.below(n - k));
        }
        for j in cands {
            if self.free(j)? >= qty {
                return Ok(Some(j));
            }
        }
        Ok(None)
    }

    fn line(&mut self, i: usize, qty: f64) -> LineIn {
        let it = &self.items[i];
        let x = &self.sp.arts[it.art];
        let mut l = LineIn { product_id: it.pid, qty, label_total: None, label: None, price: None, discount: 0 };
        // Weighed at the counter: part of the lines come with the price label printed by the scale.
        if let Some(code) = x.scale {
            let label_share = self.sp.labels;
            if self.rng.chance(label_share) {
                let dinars = ((it.price as f64 * qty) / 100.0).round() as i64;
                if (1..100_000).contains(&dinars) {
                    l.label_total = Some(dinars * 100);
                    l.label = Some(catalog::ean13(&format!("23{code}{dinars:05}")));
                }
            }
        }
        l
    }

    fn basket(&mut self, n: usize) -> Result<Vec<LineIn>> {
        let mut lines: Vec<LineIn> = vec![];
        let mut tries = 0;
        while lines.len() < n && tries < n * 4 {
            tries += 1;
            let mut i = self.pick();
            let x = &self.sp.arts[self.items[i].art];
            let (q, kg, variants) = (x.q, x.scale.is_some(), !x.axes.is_empty());
            let qty = sample_qty(&mut self.rng, q);
            if lines.iter().any(|l| l.product_id == self.items[i].pid) {
                continue;
            }
            let have = self.free(i)?;
            // A price label gives back the weight from the amount: keep a little margin on weighed articles.
            if have < qty + if kg { 0.05 } else { 0.0 } {
                if !variants || !self.rng.chance(0.5) {
                    continue;
                }
                match self.sibling(i, qty)? {
                    Some(j) if !lines.iter().any(|l| l.product_id == self.items[j].pid) => i = j,
                    _ => continue,
                }
            }
            let l = self.line(i, qty);
            lines.push(l);
        }
        Ok(lines)
    }

    fn pick_customer(&mut self, credit_only: bool) -> Option<usize> {
        let cands: Vec<(usize, f64)> = self
            .customers
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == "person" && (!credit_only || c.credit))
            .map(|(i, c)| (i, c.freq))
            .collect();
        let mut acc = 0.0;
        let cum: Vec<f64> = cands.iter().map(|c| {
            acc += c.1;
            acc
        }).collect();
        cands.get(self.rng.weighted(&cum)).map(|c| c.0)
    }

    // One ticket, paid like at the counter: cash mostly, cards, the notebook, points.
    fn sell(&mut self, r: usize, cust: Option<usize>, lines: Vec<LineIn>, mode: Pay) -> Result<Option<i64>> {
        if lines.is_empty() {
            return Ok(None);
        }
        let conn = self.conn;
        let op = self.regs[r].op;
        let customer = cust.map(|c| self.customers[c].id);
        let goods = till::ticket(conn, self.store, customer, &lines, 0)?.goods;
        if goods <= 0 {
            return Ok(None);
        }
        let cash = |amount: i64| json!({ "method": "cash", "amount": 0, "tendered": tender(amount) });
        let mut payments = vec![];
        let (balance, limit, points): (i64, i64, i64) = match customer {
            Some(id) => conn.query_row("SELECT balance, credit_limit, points FROM customer WHERE id = ?1", [id], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?)))?,
            None => (0, 0, 0),
        };
        let (_, pv, min_redeem) = self.sp.loyalty;
        let roll = self.rng.f();
        match mode {
            Pay::Credit if customer.is_some() => {
                let room = (limit - balance).max(0);
                let want = if self.rng.chance(0.7) { goods } else { goods * 6 / 10 };
                let credit = (want.min(room) / 1_000) * 1_000;
                if credit > 0 {
                    payments.push(json!({ "method": "credit", "amount": credit }));
                }
                if goods > credit {
                    payments.push(cash(goods - credit));
                }
            }
            Pay::Cash | Pay::Credit => payments.push(cash(goods)),
            Pay::Counter => {
                if customer.is_some() && points >= min_redeem.max(10) && roll < 0.1 {
                    let used = (points.min(goods / pv) / 10) * 10 * pv;
                    if used > 0 {
                        payments.push(json!({ "method": "points", "amount": used }));
                    }
                    if goods > used {
                        payments.push(cash(goods - used));
                    }
                } else if roll < self.sp.cash {
                    payments.push(cash(goods));
                } else {
                    let x = (roll - self.sp.cash) / (1.0 - self.sp.cash);
                    let method = if x < 0.45 { "card" } else if x < 0.75 { "edahabia" } else if x < 0.93 { "baridimob" } else { "mixed" };
                    if method == "mixed" && goods >= 200_000 {
                        let card = round_to(goods / 2, 100_000).clamp(0, goods);
                        if card > 0 {
                            payments.push(json!({ "method": "card", "amount": card }));
                        }
                        if goods > card {
                            payments.push(cash(goods - card));
                        }
                    } else if method == "mixed" {
                        payments.push(cash(goods));
                    } else {
                        payments.push(json!({ "method": method, "amount": goods }));
                    }
                }
            }
        }
        let uid = self.next_uid();
        let json_lines: Vec<Value> = lines
            .iter()
            .map(|l| json!({ "product_id": l.product_id, "qty": l.qty, "discount": 0, "label_total": l.label_total, "label": l.label }))
            .collect();
        let out = call(conn, &self.users[op], "create_sale", json!({ "sale": {
            "uid": uid, "lines": json_lines, "customer_id": customer, "discount": 0, "payments": payments } }))?;
        let id = out["id"].as_i64();
        if let Some(id) = id {
            self.recent.push(id);
            if self.recent.len() > 400 {
                self.recent.drain(..200);
            }
        }
        Ok(id)
    }

    fn lines_count(&mut self) -> usize {
        let x = self.rng.f();
        self.sp.lines.iter().position(|t| x < *t).unwrap_or(self.sp.lines.len() - 1) + 1
    }

    fn ticket(&mut self, r: usize, day: NaiveDate) -> Result<()> {
        let n = self.lines_count();
        let mut lines = self.basket(n)?;
        if lines.is_empty() {
            return Ok(());
        }
        // A bag or a piece of jewellery as a present: the box and ribbon.
        if self.p == Profile::Sacs {
            let gift = 0.2 * season(self.p, day).max(1.0);
            if let Some(w) = self.items.iter().position(|it| self.sp.arts[it.art].cat == "emballage") {
                if self.rng.chance(gift) {
                    let l = self.line(w, 1.0);
                    lines.push(l);
                }
            }
        }
        // Trousers taken up, a dress taken in: the seamstress's alteration, on the same ticket.
        if self.p == Profile::Vetements && self.rng.chance(0.3) {
            let cat = self.items.iter().find(|it| it.pid == lines[0].product_id).map(|it| self.sp.arts[it.art].cat);
            let name = match cat {
                Some("bas") => Some("Retouche ourlet"),
                Some("robes" | "abayas" | "fetes") => Some(if self.rng.chance(0.5) { "Retouche ourlet" } else { "Retouche ajustement (taille, manches)" }),
                _ => None,
            };
            if let Some(w) = name.and_then(|n| self.items.iter().position(|it| self.sp.arts[it.art].fr == n)) {
                let l = self.line(w, 1.0);
                lines.push(l);
            }
        }
        let cust = if self.rng.chance(self.sp.known) { self.pick_customer(false) } else { None };
        let mode = match cust {
            Some(c) if self.customers[c].credit && self.rng.chance(self.sp.credit_use) => Pay::Credit,
            _ => Pay::Counter,
        };
        let pids: Vec<i64> = lines.iter().map(|l| l.product_id).collect();
        let Some(sale) = self.sell(r, cust, lines, mode)? else { return Ok(()) };
        // Clothes and bags come back to be exchanged for another size or colour.
        let rate = match self.p {
            Profile::Vetements => 0.05,
            Profile::Sacs => 0.02,
            _ => 0.0,
        };
        // At least one every five days, whatever the luck of the draw.
        let behind = (self.backs as i64) * 5 < (day - self.start).num_days();
        if rate > 0.0 && self.rng.chance(if behind { rate * 4.0 } else { rate }) {
            // The first article of the ticket that comes in sizes or colours; back before today, the last day of the demo.
            let found = pids.iter().find_map(|pid| self.items.iter().position(|it| it.pid == *pid && !self.sp.arts[it.art].axes.is_empty()));
            if let Some(i) = found {
                let line: i64 = self.conn.query_row("SELECT id FROM sale_line WHERE sale_id = ?1 AND product_id = ?2 LIMIT 1",
                                                    params![sale, self.items[i].pid], |x| x.get(0))?;
                let when = (day + Duration::days(self.rng.range(1, 6))).min(self.today - Duration::days(1));
                if when > day {
                    self.backs += 1;
                    self.back.push((when, sale, line, i, cust));
                }
            }
        }
        Ok(())
    }

    fn refund_args(&mut self, r: usize, origin: i64, lines: Value) -> Result<Value> {
        let conn = self.conn;
        let credit: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM sale_payment WHERE sale_id = ?1 AND method = 'credit')", [origin], |x| x.get(0))?;
        let uid = self.next_uid();
        let op = self.regs[r].op;
        let mut args = json!({ "refund": { "uid": uid, "origin_id": origin, "lines": lines }, "refund_to": if credit { "credit" } else { "cash" } });
        if !self.users[op].can("pos.refund") {
            args["approval"] = approval(conn, &self.users[op], "pos.refund", MANAGER_PIN)?;
        }
        Ok(args)
    }

    // The credit part of a refund goes back on the notebook; above what the customer still owes, a manager gives it
    // back in cash.
    fn refund_call(&mut self, r: usize, mut args: Value) -> Result<()> {
        let op = self.regs[r].op;
        match call(self.conn, &self.users[op], "refund_sale", args.clone()) {
            Err(e) if e.to_string().contains("refund_credit_excess") => {
                args["excess"] = json!("cash");
                if self.users[op].value("pos.refund_credit_excess") != "yes" {
                    args["approval"] = approval(self.conn, &self.users[op], "pos.refund_credit_excess", MANAGER_PIN)?;
                }
                call(self.conn, &self.users[op], "refund_sale", args)?;
                Ok(())
            }
            other => other.map(|_| ()),
        }
    }

    // An article brought back in the next days: refunded.
    fn refund(&mut self, r: usize) -> Result<()> {
        let conn = self.conn;
        if self.recent.len() < 20 {
            return Ok(());
        }
        let k = self.recent.len() - 1 - self.rng.below(self.recent.len().min(80));
        let origin = self.recent[k];
        let done: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM sale WHERE origin_id = ?1)", [origin], |x| x.get(0))?;
        if done {
            return Ok(());
        }
        let line: Option<(i64, f64)> = conn
            .query_row("SELECT id, qty FROM sale_line WHERE sale_id = ?1 ORDER BY id LIMIT 1", [origin], |x| Ok((x.get(0)?, x.get(1)?)))
            .optional()?;
        let Some((line, qty)) = line else { return Ok(()) };
        let qty = if qty.fract() != 0.0 { qty } else { 1.0 };
        let args = self.refund_args(r, origin, json!([{ "line_id": line, "qty": qty }]))?;
        self.refund_call(r, args)?;
        Ok(())
    }

    // An article of another model of the same category, in stock.
    fn other_model(&mut self, i: usize) -> Result<Option<usize>> {
        let cat = self.sp.arts[self.items[i].art].cat;
        let art = self.items[i].art;
        let cands: Vec<usize> = (0..self.items.len())
            .filter(|j| {
                let x = &self.sp.arts[self.items[*j].art];
                x.cat == cat && self.items[*j].art != art && !x.special && self.tpl[self.items[*j].art] > 0
            })
            .collect();
        for _ in 0..6 {
            if cands.is_empty() {
                break;
            }
            let j = cands[self.rng.below(cands.len())];
            if self.free(j)? >= 1.0 {
                return Ok(Some(j));
            }
        }
        Ok(None)
    }

    // The customer brings the article back for another size or colour (or another model): one exchange at the till,
    // the customer pays the difference or gets it back. Now and then the old way: refunded, then a new ticket.
    fn exchange(&mut self, r: usize, b: (NaiveDate, i64, i64, usize, Option<usize>)) -> Result<()> {
        let conn = self.conn;
        let (_, sale, line, i, cust) = b;
        let done: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM sale_line WHERE origin_line_id = ?1)", [line], |x| x.get(0))?;
        if done {
            return Ok(());
        }
        // Another model of the same category now and then (it may cost more or less), or when no other size is left.
        let other = if self.rng.chance(0.2) { self.other_model(i)? } else { None };
        let j = match other {
            Some(j) => Some(j),
            None => match self.sibling(i, 1.0)? {
                Some(j) => Some(j),
                None => self.other_model(i)?,
            },
        };
        if j.is_none() || self.rng.chance(0.2) {
            let args = self.refund_args(r, sale, json!([{ "line_id": line, "qty": 1 }]))?;
            self.refund_call(r, args)?;
            if let Some(j) = j {
                let l = self.line(j, 1.0);
                if self.sell(r, cust, vec![l], Pay::Cash)?.is_some() {
                    self.exchanges += 1;
                }
            }
            return Ok(());
        }
        let j = j.unwrap_or(i);
        let op = self.regs[r].op;
        let refund = json!({ "uid": self.next_uid(), "origin_id": sale, "lines": [{ "line_id": line, "qty": 1 }] });
        let lines = json!([{ "product_id": self.items[j].pid, "qty": 1, "discount": 0 }]);
        let quote = call(conn, &self.users[op], "exchange_quote", json!({ "refund": refund, "sale": { "lines": lines, "customer_id": null } }))?;
        let difference = quote["difference"].as_i64().unwrap_or(0);
        let payments = if difference <= 0 {
            json!([])
        } else if difference >= 300_000 && self.rng.chance(0.4) {
            json!([{ "method": if self.rng.chance(0.5) { "card" } else { "edahabia" }, "amount": difference }])
        } else {
            json!([{ "method": "cash", "amount": 0, "tendered": tender(difference) }])
        };
        // What the customer gets back stays on the notebook now and then (a regular customer).
        let back = if difference < 0 && quote["customer_id"].is_i64() && self.rng.chance(0.4) { "advance" } else { "cash" };
        let mut args = json!({ "refund": refund, "sale": { "uid": self.next_uid(), "lines": lines, "customer_id": null, "discount": 0,
                                                           "payments": payments }, "back": back });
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

    // A payment on the notebook, at the till.
    fn customer_pays(&mut self, r: usize, c: usize) -> Result<()> {
        let id = self.customers[c].id;
        let balance: i64 = self.conn.query_row("SELECT balance FROM customer WHERE id = ?1", [id], |x| x.get(0))?;
        if balance < 50_000 {
            return Ok(());
        }
        let share = [1.0, 1.0, 0.5, 0.3][self.rng.below(4)];
        let amount = round_to((balance as f64 * share) as i64, 10_000).clamp(10_000, balance);
        let op = self.regs[r].op;
        let method = if self.rng.chance(0.15) { "baridimob" } else { "cash" };
        call(self.conn, &self.users[op], "customer_payment", json!({ "customer_id": id, "amount": amount, "method": method,
            "note": "Versement sur le carnet" }))?;
        Ok(())
    }

    // The restaurant's order: several kilos of meat, on account.
    fn company_order(&mut self, r: usize, c: usize) -> Result<()> {
        let wanted = [("Viande hachée de bœuf", 6.0, 12.0), ("Escalope de poulet", 5.0, 10.0), ("Bœuf à ragoût", 4.0, 8.0),
                      ("Merguez", 3.0, 6.0), ("Côtelettes d'agneau", 2.0, 5.0)];
        let mut lines = vec![];
        for (name, lo, hi) in wanted {
            if !self.rng.chance(0.75) {
                continue;
            }
            let Some(i) = self.items.iter().position(|it| self.sp.arts[it.art].fr == name) else { continue };
            let qty = ((lo + self.rng.f() * (hi - lo)) * 10.0).round() / 10.0;
            if self.free(i)? >= qty + 0.05 {
                lines.push(LineIn { product_id: self.items[i].pid, qty, label_total: None, label: None, price: None, discount: 0 });
            }
        }
        if let Some(id) = self.sell(r, Some(c), lines, Pay::Credit)? {
            self.company_sales.push(id);
        }
        Ok(())
    }

    // An Eid sheep, with charcoal sometimes; paid cash, or partly on the notebook for a regular customer.
    fn sheep_sale(&mut self, r: usize) -> Result<()> {
        let sheep = self.sheep();
        if sheep.is_empty() {
            return Ok(());
        }
        let want = if self.rng.chance(0.65) { sheep[0] } else { sheep[sheep.len() - 1] };
        let i = if self.free(want)? >= 1.0 {
            want
        } else {
            match sheep.iter().find(|j| self.free(**j).unwrap_or(0.0) >= 1.0) {
                Some(j) => *j,
                None => return Ok(()),
            }
        };
        let mut lines = vec![self.line(i, 1.0)];
        if let Some(c) = self.items.iter().position(|it| self.sp.arts[it.art].fr == "Charbon de bois 3 kg") {
            if self.rng.chance(0.4) && qty_in_store(self.conn, self.items[c].pid, self.store)? >= 1.0 {
                lines.push(self.line(c, 1.0));
            }
        }
        let cust = if self.rng.chance(0.6) { self.pick_customer(false) } else { None };
        let mode = match cust {
            Some(c) if self.customers[c].credit => Pay::Credit,
            Some(_) if self.rng.chance(0.15) => Pay::Counter,
            _ => Pay::Cash,
        };
        self.sell(r, cust, lines, mode)?;
        Ok(())
    }

    // ---------- one day ----------

    fn ticket_time(&mut self, open: i64, close: i64, friday: bool) -> i64 {
        let (m1, m2) = self.sp.peaks;
        let h0 = open / 3600;
        let h1 = (close - 1) / 3600;
        let hours: Vec<i64> = (h0..=h1).collect();
        let mut acc = 0.0;
        let cum: Vec<f64> = hours
            .iter()
            .map(|h| {
                let x = *h as f64 + 0.5;
                let mut w = 1.0 + 1.6 * (-(x - m1).powi(2) / 2.0).exp() + 1.8 * (-(x - m2).powi(2) / 2.0).exp();
                if friday && (12..14).contains(h) && self.p == Profile::Superette {
                    w *= 0.1;
                }
                acc += w;
                acc
            })
            .collect();
        let h = hours[self.rng.weighted(&cum)];
        let from = (h * 3600).max(open);
        let to = ((h + 1) * 3600).min(close) - 1;
        from + self.rng.range(0, (to - from).max(0))
    }

    fn run_day(&mut self, day: NaiveDate, now: Option<NaiveDateTime>) -> Result<()> {
        let limit = now.unwrap_or_else(|| at(day, hm(23, 59)));
        let dn = (day - self.start).num_days();
        monthly_expenses(self.conn, &self.users[0], day, self.today, self.sp.rent, self.sp.salaries)?;
        // Today the shop is open whatever the day: the demo shows a till in use.
        if closed(self.p, day) && now.is_none() {
            return Ok(());
        }
        let (open, close) = hours(&self.sp, self.p, day);
        // One till: the second cashier takes Thursdays and Saturdays.
        if self.regs.len() == 1 {
            self.regs[0].op = if matches!(day.weekday(), Weekday::Thu | Weekday::Sat) { 3 } else { 2 };
        }
        if limit >= at(day, open - hm(1, 0)) {
            self.morning(day)?;
        }
        if let Some(now) = now {
            if now >= at(day, hm(7, 35)) {
                self.zakat(day)?;
            }
            // Today: the first till is open, with the tickets so far.
            let open_at = at(day, open).min(now - Duration::minutes(90)).max(at(day, 60));
            self.open(0, open_at)?;
            let span = (now - open_at).num_seconds().max(0);
            let per = (close - open) as f64 / self.sp.tickets;
            let n = ((span as f64 / per) as i64).clamp(0, 40);
            let mut times: Vec<i64> = (0..n).map(|_| self.rng.range(60, span.max(61) - 60)).collect();
            times.sort();
            for t in times {
                db::set_clock(Some(open_at + Duration::seconds(t)));
                self.ticket(0, day)?;
            }
            return Ok(());
        }
        let friday = day.weekday() == Weekday::Fri;
        let f = weekday_factor(self.p, day) * season(self.p, day);
        let tickets = ((self.sp.tickets * f * (0.85 + self.rng.f() * 0.3)) as i64).max(3);
        let two = self.regs.len() > 1;
        let open2 = if friday { open } else { open + hm(1, 30) };
        // (time, register, kind, payload)
        let mut events: Vec<(i64, usize, u8, usize)> = vec![];
        for _ in 0..tickets {
            let t = self.ticket_time(open, close, friday);
            let r = usize::from(two && t > open2 + 60 && self.rng.chance(0.45));
            events.push((t, r, 0, 0));
        }
        if self.rng.chance(self.sp.refunds) {
            let t = self.ticket_time(open, close, friday);
            events.push((t, 0, 1, 0));
        }
        let due: Vec<_> = self.back.iter().filter(|b| b.0 <= day).cloned().collect();
        self.back.retain(|b| b.0 > day);
        let mut backs = due;
        for k in 0..backs.len() {
            let t = self.ticket_time(open, close, friday);
            events.push((t, 0, 2, k));
        }
        for c in 0..self.customers.len() {
            let (kind, credit, every) = (self.customers[c].kind, self.customers[c].credit, self.customers[c].pay_every);
            if kind == "person" && credit && (dn + c as i64) % every == 0 {
                let t = self.ticket_time(open, close, friday);
                events.push((t, 0, 3, c));
            }
            if kind == "company" && matches!(day.weekday(), Weekday::Tue | Weekday::Sat) {
                events.push(((open + hm(1, 30)).min(close - 600), 0, 4, c));
            }
        }
        events.push((close - hm(2, 30), 0, 5, 0));
        if self.p == Profile::Boucherie && (d26(5, 15)..=d26(5, 26)).contains(&day) {
            let n = self.rng.range(3, 7) + if day >= d26(5, 22) { 2 } else { 0 };
            for _ in 0..n {
                let t = self.ticket_time(open, close, friday);
                events.push((t, 0, 6, 0));
            }
        }
        // Reservations: what is due today (pickups, cancellations, holds over), and new ones.
        for k in 0..self.resas.len() {
            if self.resas[k].when <= day {
                let t = if self.resas[k].fate == Fate::Keep { close - hm(0, 40) } else { self.ticket_time(open, close, friday) };
                events.push((t, 0, 7, k));
            }
        }
        for _ in 0..self.new_reservations(day) {
            let t = self.ticket_time(open, close, friday).min(close - hm(0, 30));
            events.push((t, 0, 8, 0));
        }
        events.sort_by_key(|e| (e.0, e.2));
        self.open(0, at(day, open - hm(0, 5)))?;
        if two {
            self.open(1, at(day, open2))?;
        }
        for (t, r, kind, x) in events {
            db::set_clock(Some(at(day, t)));
            match kind {
                0 => self.ticket(r, day)?,
                1 => self.refund(r)?,
                2 => {
                    let b = backs[x];
                    backs[x].0 = day;
                    self.exchange(r, b)?;
                }
                3 => self.customer_pays(r, x)?,
                4 => self.company_order(r, x)?,
                5 => self.bank_deposit(r)?,
                6 => self.sheep_sale(r)?,
                7 => self.resa_act(r, x, day)?,
                _ => self.reserve(r, day)?,
            }
        }
        self.resas.retain(|x| x.id > 0);
        self.close(0, at(day, close + hm(0, 10)))?;
        if two {
            self.close(1, at(day, close + hm(0, 14)))?;
        }
        self.evening(day, close)?;
        Ok(())
    }

    fn morning(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let (open, _) = hours(&self.sp, self.p, day);
        // A new collection: in the catalogue on its first day, delivered at once.
        let mut new = false;
        for k in 0..self.sp.arts.len() {
            if self.tpl[k] == 0 && self.sp.arts[k].from == Some(day) {
                db::set_clock(Some(at(day, open - hm(1, 30))));
                self.create(k)?;
                new = true;
            }
        }
        // A finished collection sold out is taken off the catalogue at the start of the month.
        if self.p == Profile::Vetements && day.day() == 1 {
            for k in 0..self.sp.arts.len() {
                let tid = self.tpl[k];
                if tid == 0 || !self.sp.arts[k].until.is_some_and(|u| u < day) {
                    continue;
                }
                let left = count(conn, &format!("SELECT COUNT(*) FROM product WHERE template_id = {tid} AND active = 1 AND stock_qty > 0"))?;
                let active = count(conn, &format!("SELECT COUNT(*) FROM product_template WHERE id = {tid} AND active = 1"))?;
                if left == 0 && active == 1 {
                    db::set_clock(Some(at(day, open - hm(1, 0))));
                    call(conn, &self.users[0], "archive_template", json!({ "id": tid, "active": false }))?;
                }
            }
        }
        if new {
            // The new collection's season, read from the article names ("… – Été 2026").
            if self.p == Profile::Vetements {
                call(conn, &self.users[0], "seasons_from_names", json!({ "apply": true }))?;
            }
            self.demand();
            for k in 0..self.sp.arts.len() {
                if self.sp.arts[k].from == Some(day) {
                    let sup = self.sp.arts[k].sup;
                    self.restock(sup, day, false, Some(k))?;
                }
            }
        }
        for sup in 0..self.sp.sups.len() {
            if !self.special_sup(sup) && self.delivers(sup, day) {
                self.restock(sup, day, false, None)?;
            }
        }
        if self.p == Profile::Boucherie {
            if day == d26(5, 14) {
                self.sheep_delivery(day, [30.0, 14.0])?;
            } else if day == d26(5, 21) {
                self.sheep_delivery(day, [24.0, 12.0])?;
            }
        }
        self.resa_ready(day)?;
        self.promotions(day)?;
        if day.weekday() == Weekday::Sun {
            self.supplier_payments(day)?;
        }
        // Out-of-date lots leave the shelves: every morning for the fresh dairy, on Sunday for the cosmetics (and on the
        // first morning, in the stock taken over).
        if self.sp.arts.iter().any(|x| x.lots.is_some()) && (day.weekday() == Weekday::Sun || day == self.start || self.p == Profile::Superette) {
            db::set_clock(Some(at(day, open - hm(0, 40))));
            call(conn, &self.users[4], "lots_remove_expired", Value::Null)?;
        }
        self.markdowns(day, open)?;
        // Testers: a bottle opened for the customers to smell or try.
        let testers = match self.p {
            Profile::Parfumerie => [1, 15].contains(&day.day()),
            Profile::Cosmetiques => day.day() == 1 || day == self.start,
            _ => false,
        };
        if testers {
            db::set_clock(Some(at(day, open - hm(0, 20))));
            for _ in 0..2 {
                let cands: Vec<usize> = (0..self.items.len())
                    .filter(|i| {
                        let x = &self.sp.arts[self.items[*i].art];
                        !x.axes.is_empty() || x.keep >= 2.0
                    })
                    .collect();
                if cands.is_empty() {
                    break;
                }
                let i = cands[self.rng.below(cands.len())];
                if qty_in_store(conn, self.items[i].pid, self.store)? >= 2.0 {
                    call(conn, &self.users[4], "stock_adjust", json!({ "product_id": self.items[i].pid, "qty": 1, "reason": "tester" }))?;
                }
            }
        }
        if !self.credit_note_done && day >= d26(7, 5) && day.weekday() != Weekday::Fri {
            if let Some(sup) = (0..self.sp.sups.len()).find(|s| self.sp.sups[*s].days >= 30) {
                db::set_clock(Some(at(day, open + hm(1, 0))));
                call(conn, &self.users[0], "supplier_credit_add", json!({ "credit": {
                    "supplier_id": self.suppliers[sup], "date": day.to_string(), "number": format!("AV-{}-01", day.format("%y%m")),
                    "reason": "year_end", "note": "Remise de volume du premier semestre", "amount_ht": 800_000, "tva_rate": 19 } }))?;
            }
            self.credit_note_done = true;
        }
        if day.weekday() == Weekday::Sat || day == self.start {
            self.print_labels(day, open - hm(0, 15))?;
        }
        if (self.today - day).num_days() == 1 {
            self.order_sent(day)?;
        }
        Ok(())
    }

    fn promotions(&mut self, day: NaiveDate) -> Result<()> {
        let first = day == self.start;
        for pr in promos(self.p) {
            let running = pr.from < self.start && pr.to.is_none_or(|e| e >= self.start);
            if day != pr.from && !(first && running) {
                continue;
            }
            let mut targets = vec![];
            for t in &pr.targets {
                match t {
                    T::Cat(c) => targets.extend(self.cats.get(c).map(|id| json!({ "kind": "category", "target_id": id }))),
                    T::Brand(b) => targets.extend(self.brands.get(b).map(|(id, _)| json!({ "kind": "brand", "target_id": id }))),
                    T::Tag(tag) => {
                        for (k, x) in self.sp.arts.iter().enumerate() {
                            if x.tag == *tag && self.tpl[k] > 0 {
                                targets.push(json!({ "kind": "template", "target_id": self.tpl[k] }));
                            }
                        }
                    }
                    T::Art(name) => {
                        for (k, x) in self.sp.arts.iter().enumerate() {
                            if x.fr == *name && self.tpl[k] > 0 {
                                targets.push(json!({ "kind": "template", "target_id": self.tpl[k] }));
                            }
                        }
                    }
                }
            }
            if targets.is_empty() {
                continue;
            }
            db::set_clock(Some(at(day, hm(7, 20))));
            call(self.conn, &self.users[0], "save_promotion", json!({ "promotion": { "id": null, "name": pr.name, "kind": pr.kind,
                "value": pr.value, "buy_qty": pr.buy, "free_qty": pr.free, "bundle_qty": pr.bundle, "date_from": pr.from.max(self.start).to_string(),
                "date_to": pr.to.map(|d| d.to_string()), "days": null, "time_from": null, "time_to": null, "active": true, "store_ids": [],
                "targets": targets } }))?;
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

    fn adjust(&mut self, i: usize, qty: f64, reason: &str) -> Result<()> {
        if qty > 0.0 && qty_in_store(self.conn, self.items[i].pid, self.store)? >= qty {
            call(self.conn, &self.users[4], "stock_adjust", json!({ "product_id": self.items[i].pid, "qty": qty, "reason": reason }))?;
        }
        Ok(())
    }

    fn evening(&mut self, day: NaiveDate, close: i64) -> Result<()> {
        let conn = self.conn;
        let after = close + hm(0, 25);
        // The restaurant's deliveries get their invoice the same evening.
        for sale in std::mem::take(&mut self.company_sales) {
            db::set_clock(Some(at(day, after)));
            call(conn, &self.users[0], "customer_invoice", json!({ "sale_id": sale }))?;
        }
        db::set_clock(Some(at(day, after + 300)));
        match self.p {
            // Unsold bread of the day is thrown away (or given for the animals); now and then a bottle or a jar broken.
            Profile::Superette => {
                for i in 0..self.items.len() {
                    if self.sp.arts[self.items[i].art].q == Q::Bread {
                        let have = qty_in_store(conn, self.items[i].pid, self.store)?;
                        self.adjust(i, have.floor(), "expired")?;
                    }
                }
                if (day - self.start).num_days() % 8 == 3 {
                    let fragile = ["Huile Elio", "Jus Rouiba 1 L", "Eau minérale Ifri 1,5 L", "Double concentré de tomate 400 g", "Mayonnaise 250 g",
                                   "Lait UHT Candia 1 L"];
                    let cands: Vec<usize> = (0..self.items.len()).filter(|i| fragile.contains(&self.sp.arts[self.items[*i].art].fr)).collect();
                    if !cands.is_empty() {
                        let i = cands[self.rng.below(cands.len())];
                        let n = 1.0 + self.rng.below(2) as f64;
                        self.adjust(i, n, "breakage")?;
                    }
                }
            }
            // Trimmings (waste) and now and then meat that turned (expired): written off by weight every evening.
            Profile::Boucherie => {
                for k in 0..5 {
                    let fresh: Vec<usize> = (0..self.items.len()).filter(|i| self.sp.arts[self.items[*i].art].scale.is_some()).collect();
                    let i = fresh[self.rng.below(fresh.len())];
                    let have = self.free(i)?;
                    let qty = ((have * (0.03 + self.rng.f() * 0.06)) * 20.0).round() / 20.0;
                    if qty >= 0.1 {
                        self.adjust(i, qty, if k == 4 { "expired" } else { "waste" })?;
                    }
                }
                if day == d26(5, 26) {
                    self.sheep_return(day)?;
                }
            }
            // A bag scratched in the window, a stained dress.
            Profile::Sacs | Profile::Vetements if day.day() == 20 => {
                let i = self.rng.below(self.items.len());
                if !self.sp.arts[self.items[i].art].special {
                    self.adjust(i, 1.0, "breakage")?;
                }
            }
            _ => {}
        }
        // The restaurant pays its month by transfer.
        if day.day() == 28 {
            for c in 0..self.customers.len() {
                if self.customers[c].kind == "company" {
                    let id = self.customers[c].id;
                    let balance: i64 = conn.query_row("SELECT balance FROM customer WHERE id = ?1", [id], |x| x.get(0))?;
                    if balance > 0 {
                        call(conn, &self.users[0], "customer_payment", json!({ "customer_id": id, "amount": balance, "method": "transfer",
                            "note": "Virement, règlement du mois" }))?;
                    }
                }
            }
        }
        // A full count each quarter end, and one in the last month (first open day from 25 days before today) when
        // no other count falls in it.
        let left = (self.today - day).num_days();
        let quarters = [d26(3, 31), d26(6, 30), d26(9, 30)];
        let quarter_ahead = quarters.iter().any(|q| *q > day && *q < self.today);
        let counted = self.last_count.is_some_and(|d| (self.today - d).num_days() <= 30);
        if quarters.contains(&day) || (left <= 25 && !quarter_ahead && !counted) {
            self.inventory(day, after + 600)?;
        }
        Ok(())
    }

    // Full blind count after closing: the storekeeper and the manager (from the office PC), validated by the manager.
    fn inventory(&mut self, day: NaiveDate, t: i64) -> Result<()> {
        let conn = self.conn;
        self.last_count = Some(day);
        db::set_clock(Some(at(day, t)));
        let id = call(conn, &self.users[1], "inventory_create", json!({ "inventory": {
            "name": format!("Inventaire {}", day.format("%m/%Y")), "scope": "full", "blind": true } }))?;
        let lines = call(conn, &self.users[0], "inventory_get", json!({ "id": id }))?["lines"].as_array().cloned().unwrap_or_default();
        for (k, l) in lines.iter().enumerate() {
            let expected = l["expected"].as_f64().unwrap_or(0.0);
            let kg = expected.fract() != 0.0;
            let gap = match k % 19 {
                3 if expected >= 1.0 => if kg { -0.15 } else { -1.0 },
                11 if k % 2 == 0 && !kg => 1.0,
                _ => 0.0,
            };
            let who = if k % 3 == 2 { 1 } else { 4 };
            let device = if who == 1 { "PC bureau" } else { "Téléphone Android" };
            db::set_clock(Some(at(day, t + 60) + Duration::seconds(k as i64 * 7)));
            call(conn, &self.users[who], "inventory_count", json!({ "id": id, "product_id": l["product_id"], "lot_id": l["lot_id"],
                "qty": ((expected + gap).max(0.0) * 1000.0).round() / 1000.0, "mode": "add", "device": device, "zone": l["shelf"] }))?;
        }
        db::set_clock(Some(at(day, t + 60) + Duration::seconds(lines.len() as i64 * 7 + 600)));
        call(conn, &self.users[1], "inventory_validate", json!({ "id": id, "not_counted": "keep" }))?;
        Ok(())
    }

    fn zakat(&mut self, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        db::set_clock(Some(at(day, hm(7, 35))));
        let pre = call(conn, &self.users[0], "rep_zakat_prefill", Value::Null)?;
        let bank = match self.p {
            Profile::Superette => 90_000_000,
            Profile::Parfumerie => 450_000_000,
            Profile::Cosmetiques => 260_000_000,
            Profile::Vetements => 320_000_000,
            Profile::Sacs => 210_000_000,
            _ => 380_000_000,
        };
        call(conn, &self.users[0], "rep_zakat_save", json!({ "input": {
            "date": day.to_string(), "gold_price": 2_350_000,
            "stock_value": pre["stock_value"], "cash": pre["cash"], "bank": bank, "receivables": pre["receivables"],
            "other_assets": 0, "supplier_debts": pre["supplier_debts"], "other_debts": 0,
            "note": "Calcul de l'année (démonstration)" } }))?;
        Ok(())
    }

    // Labels to scan at the till: weight labels (21…) and price labels (23…, in dinars).
    fn scale_labels(&self) -> Vec<String> {
        let (weights, prices): (&[(&str, i64)], &[(&str, i64)]) = match self.p {
            Profile::Boucherie => (&[("Gigot d'agneau", 1_250), ("Viande hachée de bœuf", 750), ("Poulet entier", 1_840)],
                                   &[("Merguez", 540), ("Escalope de poulet", 1_425), ("Côtelettes d'agneau", 1_890)]),
            Profile::Superette => (&[("Tomates", 1_250), ("Pommes de terre", 2_500)], &[("Bananes", 437)]),
            _ => (&[], &[]),
        };
        let mut out = vec![];
        for (name, grams) in weights {
            if let Some(code) = self.sp.arts.iter().find(|x| x.fr == *name).and_then(|x| x.scale) {
                out.push(format!("{}  {name}, {:.3} kg (étiquette poids)", catalog::ean13(&format!("21{code}{grams:05}")), *grams as f64 / 1000.0));
            }
        }
        for (name, dinars) in prices {
            if let Some(code) = self.sp.arts.iter().find(|x| x.fr == *name).and_then(|x| x.scale) {
                out.push(format!("{}  {name}, {dinars} DA (étiquette prix)", catalog::ean13(&format!("23{code}{dinars:05}"))));
            }
        }
        out
    }

    fn notes(&self) -> Result<Vec<String>> {
        let conn = self.conn;
        let q = |sql: &str| count(conn, sql);
        let mut out = vec![];
        let low = q("SELECT COUNT(*) FROM product p WHERE p.active = 1 AND p.stock_qty > 0 AND p.stock_qty <= 1")?;
        let none = q("SELECT COUNT(*) FROM product p WHERE p.active = 1 AND p.stock_qty <= 0")?;
        out.push(format!("Stock bas         {low} article(s) à 1 unité ou moins, {none} en rupture"));
        match self.p {
            Profile::Superette => {
                out.push(format!("Carnet de crédit  {} clients à crédit, {} ventes sur le carnet, pain jeté {} baguettes",
                                 q("SELECT COUNT(*) FROM customer WHERE credit_allowed = 1")?,
                                 q("SELECT COUNT(DISTINCT sale_id) FROM sale_payment WHERE method = 'credit'")?,
                                 q("SELECT CAST(-COALESCE(SUM(m.qty), 0) AS INTEGER) FROM stock_move m JOIN product p ON p.id = m.product_id
                                    WHERE m.reason = 'expired' AND p.name LIKE 'Pain%'")?));
            }
            Profile::Parfumerie => {
                out.push(format!("Testeurs ouverts  {} flacons (motif Testeur)",
                                 q("SELECT CAST(-COALESCE(SUM(qty), 0) AS INTEGER) FROM stock_move WHERE reason = 'tester'")?));
            }
            Profile::Cosmetiques => {
                out.push(format!("Lots              {} en stock, {} expirent dans 60 jours, {} lot(s) périmé(s) retirés ({} unités)",
                                 q("SELECT COUNT(*) FROM (SELECT q.lot_id FROM stock_quant q WHERE q.lot_id <> 0 GROUP BY q.lot_id HAVING SUM(q.qty) > 0)")?,
                                 q(&format!("SELECT COUNT(*) FROM (SELECT lot.id FROM lot JOIN stock_quant q ON q.lot_id = lot.id
                                             WHERE lot.expiry <= '{}' GROUP BY lot.id HAVING SUM(q.qty) > 0)", self.today + Duration::days(60)))?,
                                 q("SELECT COUNT(DISTINCT lot_id) FROM stock_move WHERE reason = 'expired'")?,
                                 q("SELECT CAST(-COALESCE(SUM(qty), 0) AS INTEGER) FROM stock_move WHERE reason = 'expired'")?));
            }
            Profile::Vetements | Profile::Sacs => {
                out.push(format!("Variantes         {} articles (taille/couleur), {} échanges en caisse (+{} remboursés puis revendus), {} remboursements",
                                 q("SELECT COUNT(*) FROM product")?, q("SELECT COUNT(*) FROM sale WHERE kind = 'sale' AND origin_id IS NOT NULL")?,
                                 self.exchanges, q("SELECT COUNT(*) FROM sale WHERE kind = 'refund'")?));
                if self.p == Profile::Vetements {
                    out.push(format!("Collections       {} saisons, {} fiches rattachées",
                                     q("SELECT COUNT(*) FROM season")?, q("SELECT COUNT(*) FROM product_template WHERE season_id IS NOT NULL")?));
                }
                if self.p == Profile::Sacs {
                    out.push(format!("Emballages cadeau {}", q("SELECT CAST(COALESCE(SUM(l.qty), 0) AS INTEGER) FROM sale_line l JOIN product p
                                                              ON p.id = l.product_id WHERE p.name LIKE 'Emballage cadeau%'")?));
                }
            }
            _ => {
                let kg: f64 = conn.query_row("SELECT COALESCE(SUM(l.qty), 0) FROM sale_line l JOIN product p ON p.id = l.product_id
                                              WHERE p.scale_code IS NOT NULL", [], |r| r.get(0))?;
                let waste: f64 = conn.query_row("SELECT -COALESCE(SUM(qty), 0) FROM stock_move WHERE reason = 'expired'", [], |r| r.get(0))?;
                let (cuts, kg_in, kg_waste): (i64, f64, f64) = conn.query_row(
                    "SELECT COUNT(*), COALESCE(SUM(input_weight), 0), COALESCE(SUM(waste_weight), 0) FROM transform", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
                out.push(format!("Découpes          {cuts} (carcasses et quartiers {kg_in:.0} kg, déchet / parure {kg_waste:.0} kg)"));
                out.push(format!("Viande vendue     {kg:.0} kg (pertes {waste:.0} kg), {} moutons de l'Aïd vendus, {} factures restaurant",
                                 q("SELECT CAST(COALESCE(SUM(l.qty), 0) AS INTEGER) FROM sale_line l JOIN product p ON p.id = l.product_id
                                    WHERE p.name LIKE 'Mouton%'")?,
                                 q("SELECT COUNT(*) FROM customer_invoice")?));
            }
        }
        let resas = q("SELECT COUNT(*) FROM reservation")?;
        if resas > 0 {
            let st = |x: &str| q(&format!("SELECT COUNT(*) FROM reservation WHERE state = '{x}'"));
            out.push(format!("Réservations      {resas} : {} en attente, {} prêtes, {} retirées, {} annulées ({} acompte conservé), acomptes détenus {} DA",
                             st("pending")?, st("ready")?, st("picked_up")?, st("cancelled")?,
                             q("SELECT COUNT(*) FROM reservation WHERE deposit_outcome = 'kept'")?,
                             crate::reservation::deposits_held(conn, None)? / 100));
        }
        let services = q("SELECT CAST(COALESCE(SUM(l.qty), 0) AS INTEGER) FROM sale_line l JOIN product p ON p.id = l.product_id
                          JOIN product_template t ON t.id = p.template_id WHERE t.service = 1")?;
        if services > 0 {
            out.push(format!("Prestations       {services} vendues (services, sans stock)"));
        }
        if self.markdowns > 0 {
            out.push(format!("Démarques DLC     {} lots démarqués, {} lots périmés sortis",
                             self.markdowns, q("SELECT COUNT(DISTINCT lot_id) FROM stock_move WHERE reason = 'expired' AND lot_id <> 0")?));
        }
        let losses: Vec<(String, f64)> = conn
            .prepare("SELECT reason, -SUM(qty) FROM stock_move WHERE reason IN ('expired', 'breakage', 'waste', 'theft', 'internal_use', 'tester', 'inventory')
                      GROUP BY reason ORDER BY reason")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        out.push(format!("Pertes par motif  {}", losses.iter().map(|(r, q)| format!("{r} {q:.1}")).collect::<Vec<_>>().join(", ")));
        Ok(out)
    }
}

// ---------- reservations, cutting, markdowns ----------

const HOLD_DAYS: i64 = 7;

impl<'a> Shop<'a> {
    // Units on the shelf that are not held for a customer.
    fn free(&self, i: usize) -> Result<f64> {
        let pid = self.items[i].pid;
        Ok(qty_in_store(self.conn, pid, self.store)? - self.held.get(&pid).copied().unwrap_or(0.0))
    }

    fn sheep(&self) -> Vec<usize> {
        (0..self.items.len()).filter(|i| self.sp.arts[self.items[*i].art].cat == "aid" && self.sp.arts[self.items[*i].art].special).collect()
    }

    fn setup_more(&mut self) -> Result<()> {
        let conn = self.conn;
        match self.p {
            // The collections, read from the article names ("Manteau en laine – Hiver 2025").
            Profile::Vetements => {
                call(conn, &self.users[0], "seasons_from_names", json!({ "apply": true }))?;
            }
            // Fresh dairy is marked down in its last 3 days.
            Profile::Superette => {
                call(conn, &self.users[1], "markdown_settings_save", json!({ "days": 30,
                    "categories": [{ "category_id": self.cats["lait"], "days": 3 }] }))?;
            }
            // The cutting templates: the usual weight of the carcass, the yield of each cut (by what sells).
            Profile::Boucherie => {
                for (kind, name, weight) in [(1u8, "Agneau entier", 19.0), (2, "Quartier de bœuf", 70.0)] {
                    let Some(c) = self.carcass_of(kind) else { continue };
                    let outs = self.cuts_of(kind);
                    let dem: f64 = outs.iter().map(|i| self.items[*i].demand).sum::<f64>().max(1e-9);
                    let mut lines = vec![json!({ "kind": "in", "product_id": self.items[c].pid, "qty": weight, "weight": weight })];
                    for i in &outs {
                        let pct = (yield_of(kind) * self.items[*i].demand / dem * 1000.0).round() / 10.0;
                        lines.push(json!({ "kind": "out", "product_id": self.items[*i].pid, "qty": 0, "yield_pct": pct }));
                    }
                    let note = if kind == 1 { "Carcasse de 16 à 22 kg, découpée chaque matin" } else { "Quartier arrière de 60 à 80 kg" };
                    let id = call(conn, &self.users[0], "transform_template_save", json!({ "template": { "id": null, "name": name, "note": note,
                        "lines": lines } }))?;
                    self.cut_tpl[kind as usize] = id.as_i64().unwrap_or(0);
                }
            }
            _ => {}
        }
        Ok(())
    }

    // ----- cutting (butcher) -----

    fn carcass_of(&self, kind: u8) -> Option<usize> {
        let cat = if kind == 1 { "ovine" } else { "bovine" };
        (0..self.items.len()).find(|i| self.sp.arts[self.items[*i].art].carcass && self.sp.arts[self.items[*i].art].cat == cat)
    }

    fn cuts_of(&self, kind: u8) -> Vec<usize> {
        (0..self.items.len()).filter(|i| self.sp.arts[self.items[*i].art].cut == kind).collect()
    }

    // Carcasses to buy today: enough to bring the cuts back to what sells until the next cutting.
    fn carcass_needs(&mut self, day: NaiveDate, opening: bool) -> Result<Vec<(usize, f64)>> {
        let mut out = vec![];
        let peak = (0..=2).map(|n| season(self.p, day + Duration::days(n))).fold(0.0, f64::max);
        for kind in [1u8, 2] {
            let Some(c) = self.carcass_of(kind) else { continue };
            let horizon = if opening { 2.5 } else if kind == 1 { 1.6 } else { 3.0 };
            let mut need = 0.0;
            for i in self.cuts_of(kind) {
                need += (self.items[i].demand * peak * horizon - self.free(i)?).max(0.0);
            }
            let (lo, hi, min) = if kind == 1 { (16.0, 22.0, 6.0) } else { (60.0, 80.0, 30.0) };
            if need < min {
                continue;
            }
            let target = need / yield_of(kind);
            let (mut kg, mut n) = (0.0, 0);
            while n == 0 || (kg < target * 0.85 && n < 30) {
                kg += lo + self.rng.f() * (hi - lo);
                n += 1;
            }
            out.push((c, (kg * 10.0_f64).round() / 10.0));
        }
        Ok(out)
    }

    // The carcasses received are cut at once: the cuts carry their whole cost, the bones and fat go out as waste.
    fn cut(&mut self, c: usize, kg: f64) -> Result<()> {
        let kind = if self.sp.arts[self.items[c].art].cat == "ovine" { 1 } else { 2 };
        let outs = self.cuts_of(kind);
        let dem: f64 = outs.iter().map(|i| self.items[*i].demand).sum::<f64>().max(1e-9);
        let mut outputs = vec![];
        for i in outs {
            let w = kg * yield_of(kind) * self.items[i].demand / dem * (0.96 + self.rng.f() * 0.08);
            let w = (w * 200.0).round() / 200.0;
            if w > 0.0 {
                outputs.push(json!({ "product_id": self.items[i].pid, "qty": w }));
            }
        }
        let note = if kind == 1 { format!("Découpe agneau ({kg:.1} kg)") } else { format!("Découpe quartier de bœuf ({kg:.1} kg)") };
        call(self.conn, &self.users[4], "transform_validate", json!({ "transform": { "template_id": self.cut_tpl[kind as usize],
            "note": note, "inputs": [{ "product_id": self.items[c].pid, "qty": kg }], "outputs": outputs } }))?;
        Ok(())
    }

    // ----- expiry markdowns -----

    // Lots close to their date get cheaper (a second markdown near the end); the shelf labels follow.
    fn markdowns(&mut self, day: NaiveDate, open: i64) -> Result<()> {
        let (limit, last) = match self.p {
            Profile::Superette => (2, 1),
            Profile::Cosmetiques if matches!(day.weekday(), Weekday::Sun | Weekday::Wed) => (30, 10),
            _ => return Ok(()),
        };
        let conn = self.conn;
        db::set_clock(Some(at(day, open - hm(0, 35))));
        let list = call(conn, &self.users[1], "markdown_list", Value::Null)?;
        let mut lots = vec![];
        for v in list.as_array().cloned().unwrap_or_default() {
            let left = v["days_left"].as_i64().unwrap_or(i64::MAX);
            let want = if left <= last { 50.0 } else { 30.0 };
            if left > limit || v["markdown_pct"].as_f64().is_some_and(|p| p >= want) {
                continue;
            }
            let lot = v["lot_id"].as_i64().unwrap_or(0);
            match call(conn, &self.users[1], "markdown_set", json!({ "lot_id": lot, "pct": want, "price": null })) {
                Ok(_) => {
                    self.markdowns += 1;
                    lots.push(lot);
                }
                Err(e) if e.to_string().contains("bad_markdown") => {}
                Err(e) => return Err(e),
            }
        }
        if !lots.is_empty() {
            call(conn, &self.users[4], "markdown_labels", json!({ "lot_ids": lots }))?;
        }
        Ok(())
    }

    // ----- reservations -----

    // How many reservations are taken today.
    fn new_reservations(&mut self, day: NaiveDate) -> usize {
        // The last days: a few reservations still waiting today.
        if (self.today - day).num_days() <= 3 && matches!(self.p, Profile::Sacs | Profile::Vetements | Profile::Boucherie) {
            return 1;
        }
        match self.p {
            Profile::Sacs | Profile::Vetements => usize::from(self.rng.chance(0.3)),
            // The Eid sheep are ordered in the three weeks before the Eid (27 May 2026).
            Profile::Boucherie if (d26(5, 6)..=d26(5, 20)).contains(&day) => 1 + self.rng.below(3),
            Profile::Boucherie if day < d26(5, 6) || day > d26(5, 30) => usize::from(self.rng.chance(0.15)),
            _ => 0,
        }
    }

    // A customer who is not in the file: a name and a phone number.
    fn walk_in(&mut self) -> (String, String) {
        let people = self.sp.people;
        let first = people[self.rng.below(30)].split(' ').next().unwrap_or("Client").to_string();
        let last = people[self.rng.below(30)].rsplit(' ').next().unwrap_or("").to_string();
        let phone = format!("0{} {:02} {:02} {:02}", ["550", "661", "770", "560"][self.rng.below(4)], self.rng.below(100), self.rng.below(100),
                            self.rng.below(100));
        (format!("{first} {last}"), phone)
    }

    // A reservation taken at the till, with its deposit.
    fn reserve(&mut self, r: usize, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let n = self.resa_count;
        let mut lines: Vec<(usize, f64)> = vec![];
        let (pickup, hold, share, note);
        let sheep_time = self.p == Profile::Boucherie && day <= d26(5, 26) && day >= d26(5, 6);
        match self.p {
            Profile::Boucherie if sheep_time => {
                let sheep = self.sheep();
                if sheep.is_empty() {
                    return Ok(());
                }
                lines.push((if self.rng.chance(0.65) { sheep[0] } else { sheep[sheep.len() - 1] }, 1.0));
                pickup = if self.rng.chance(0.3) { d26(5, 25) } else { d26(5, 26) };
                hold = d26(5, 26);
                share = 0.0;
                note = "Mouton de l'Aïd, retrait la veille de l'Aïd";
            }
            Profile::Boucherie => {
                // Meat ordered for a family celebration (wedding, circumcision, return from the hajj).
                for (name, lo, hi) in [("Gigot d'agneau", 3.0, 8.0), ("Côtelettes d'agneau", 2.0, 5.0), ("Viande hachée de bœuf", 2.0, 6.0),
                                       ("Merguez", 2.0, 4.0)] {
                    if lines.is_empty() || self.rng.chance(0.5) {
                        if let Some(i) = self.items.iter().position(|it| self.sp.arts[it.art].fr == name) {
                            lines.push((i, ((lo + self.rng.f() * (hi - lo)) * 2.0).round() / 2.0));
                        }
                    }
                }
                pickup = day + Duration::days(self.rng.range(2, 4));
                hold = pickup + Duration::days(2);
                share = 0.3;
                note = "Commande pour une fête de famille";
            }
            Profile::Sacs => {
                // A bag or a watch put aside: the customer comes back with the money.
                let cands: Vec<usize> = (0..self.items.len())
                    .filter(|i| matches!(self.sp.arts[self.items[*i].art].cat, "main" | "bandouliere" | "pochettes" | "montres" | "cabas"))
                    .collect();
                for _ in 0..8 {
                    let i = cands[self.rng.below(cands.len())];
                    if self.free(i)? >= 1.0 {
                        lines.push((i, 1.0));
                        break;
                    }
                }
                pickup = day + Duration::days(self.rng.range(1, 6));
                hold = pickup.max(day + Duration::days(HOLD_DAYS));
                share = 0.3;
                note = "Article mis de côté";
            }
            _ => {
                // The size or colour the customer wants is not on the shelf: ordered for her.
                let mut i = self.pick();
                for _ in 0..12 {
                    let x = &self.sp.arts[self.items[i].art];
                    if !(x.axes.is_empty() || x.special || x.until.is_some_and(|u| day > u)) {
                        break;
                    }
                    i = self.pick();
                }
                let x = &self.sp.arts[self.items[i].art];
                if x.axes.is_empty() || x.special || x.until.is_some_and(|u| day > u) {
                    return Ok(());
                }
                let art = self.items[i].art;
                let missing = (0..self.items.len()).filter(|j| self.items[*j].art == art).find(|j| self.free(*j).unwrap_or(0.0) <= 0.0);
                let ordered = missing.is_some();
                lines.push((missing.unwrap_or(i), 1.0));
                if !ordered && self.free(i)? < 1.0 {
                    return Ok(());
                }
                let sup = self.sp.arts[art].sup;
                pickup = day + Duration::days(if ordered { self.days_to_next(sup, day) + self.rng.range(1, 3) } else { self.rng.range(1, 4) });
                hold = pickup + Duration::days(HOLD_DAYS);
                share = 0.5;
                note = if ordered { "Taille commandée pour la cliente" } else { "Article mis de côté" };
            }
        }
        if lines.is_empty() {
            return Ok(());
        }
        // Taken in the last days: picked up after today.
        let recent = (self.today - day).num_days() <= 3;
        let (pickup, hold) = if recent && !sheep_time {
            let p = pickup.max(self.today + Duration::days(1 + self.rng.below(3) as i64));
            (p, hold.max(p + Duration::days(2)))
        } else {
            (pickup, hold)
        };
        self.resa_count += 1;
        let fate = if n == 5 {
            Fate::Keep
        } else {
            match n % 10 {
                3 => Fate::Cancel,
                7 => Fate::Expire,
                _ => Fate::Pickup,
            }
        };
        let fate = if (sheep_time && fate == Fate::Expire) || recent { Fate::Pickup } else { fate };
        let in_stock = lines.iter().all(|(i, q)| self.free(*i).unwrap_or(0.0) >= *q);
        let total: i64 = lines.iter().map(|(i, q)| (self.items[*i].price as f64 * q).round() as i64).sum();
        let deposit = if sheep_time {
            if total >= 10_000_000 { 3_000_000 } else { 2_000_000 }
        } else {
            (round_to((total as f64 * share) as i64, 100_000)).max(100_000)
        };
        let cust = if self.rng.chance(0.6) { self.pick_customer(false) } else { None };
        let (name, phone) = if cust.is_none() { let w = self.walk_in(); (Some(w.0), Some(w.1)) } else { (None, None) };
        let op = self.regs[r].op;
        let id = call(conn, &self.users[op], "reservation_save", json!({ "reservation": {
            "id": null, "customer_id": cust.map(|c| self.customers[c].id), "customer_name": name, "customer_phone": phone,
            "pickup_date": pickup.to_string(), "hold_until": hold.to_string(), "note": note,
            "lines": lines.iter().map(|(i, q)| json!({ "product_id": self.items[*i].pid, "qty": q, "unit_price": null })).collect::<Vec<_>>() } }))?
            .as_i64()
            .unwrap_or(0);
        let cash = self.rng.chance(0.7);
        let method = if cash { "cash" } else { ["card", "edahabia", "baridimob"][self.rng.below(3)] };
        call(conn, &self.users[op], "reservation_deposit", json!({ "id": id, "amount": deposit, "method": method,
            "session_id": if cash { self.regs[r].session } else { None } }))?;
        if in_stock {
            call(conn, &self.users[op], "reservation_ready", json!({ "id": id, "ready": true }))?;
        }
        for (i, q) in &lines {
            *self.held.entry(self.items[*i].pid).or_insert(0.0) += q;
        }
        let when = match fate {
            Fate::Pickup => pickup,
            Fate::Cancel => day + Duration::days(self.rng.range(1, (pickup - day).num_days().max(1))),
            Fate::Expire | Fate::Keep => hold + Duration::days(1),
        };
        self.resas.push(Resa { id, lines, fate, when, hold, ready: in_stock });
        Ok(())
    }

    // The morning: what arrived for the reservations is put aside (in the order they were taken).
    fn resa_ready(&mut self, day: NaiveDate) -> Result<()> {
        if self.resas.iter().all(|x| x.ready) {
            return Ok(());
        }
        let mut avail: BTreeMap<i64, f64> = BTreeMap::new();
        for x in &self.resas {
            for (i, _) in &x.lines {
                let pid = self.items[*i].pid;
                if !avail.contains_key(&pid) {
                    avail.insert(pid, qty_in_store(self.conn, pid, self.store)?);
                }
            }
        }
        let (open, _) = hours(&self.sp, self.p, day);
        db::set_clock(Some(at(day, open - hm(0, 30))));
        for k in 0..self.resas.len() {
            let ok = self.resas[k].ready || self.resas[k].lines.iter().all(|(i, q)| avail[&self.items[*i].pid] >= *q - 1e-9);
            if !ok {
                continue;
            }
            for (i, q) in &self.resas[k].lines {
                *avail.entry(self.items[*i].pid).or_insert(0.0) -= q;
            }
            if !self.resas[k].ready {
                call(self.conn, &self.users[1], "reservation_ready", json!({ "id": self.resas[k].id, "ready": true }))?;
                self.resas[k].ready = true;
            }
        }
        Ok(())
    }

    // Today's step of a reservation: pickup at the till, cancellation, or the end of the hold.
    fn resa_act(&mut self, r: usize, k: usize, day: NaiveDate) -> Result<()> {
        let conn = self.conn;
        let x = &self.resas[k];
        if x.id == 0 || x.when > day {
            return Ok(());
        }
        let (id, fate, ready, hold) = (x.id, x.fate, x.ready, x.hold);
        let op = self.regs[r].op;
        let session = self.regs[r].session;
        match fate {
            Fate::Pickup if !ready => {
                // Not arrived yet: the customer comes back, or gives up once the hold is over.
                if day < hold {
                    self.resas[k].when = day + Duration::days(1);
                } else {
                    self.resas[k].fate = Fate::Expire;
                    self.resas[k].when = day + Duration::days(1);
                }
                return Ok(());
            }
            Fate::Pickup => {
                let cash = self.rng.chance(0.7);
                let method = if cash { "cash" } else { ["card", "edahabia", "baridimob"][self.rng.below(3)] };
                let plan = call(conn, &self.users[op], "reservation_pickup_plan", json!({ "id": id, "method": method }))?;
                let to_pay = plan["to_pay"].as_i64().unwrap_or(0);
                call(conn, &self.users[op], "reservation_pickup", json!({ "id": id, "pickup": {
                    "method": method, "tendered": if cash && to_pay > 0 { Some(tender(to_pay)) } else { None },
                    "serials": [], "refund_session_id": if cash { session } else { None } } }))?;
            }
            Fate::Cancel | Fate::Expire => {
                // The deposit goes back in cash: from the drawer when it holds enough, else from the safe.
                let paid: i64 = conn.query_row("SELECT COALESCE(SUM(amount), 0) FROM reservation_payment WHERE reservation_id = ?1", [id], |x| x.get(0))?;
                let drawer = match session {
                    Some(s) if self.expected_cash(s)? >= paid + 100_000 => Some(s),
                    _ => None,
                };
                let (who, note) = if fate == Fate::Cancel {
                    (op, "Le client a changé d'avis")
                } else {
                    (1, "Pas venu à la date prévue : acompte rendu")
                };
                call(conn, &self.users[who], "reservation_cancel", json!({ "id": id, "keep_deposit": false, "method": "cash",
                    "session_id": drawer, "note": note }))?;
            }
            Fate::Keep => {
                let mut args = json!({ "id": id, "keep_deposit": true, "method": "cash", "session_id": null,
                                       "note": "Client injoignable après la date : acompte conservé (accord du gérant)" });
                if !self.users[op].can("reservation.cancel_keep_deposit") {
                    args["approval"] = approval(conn, &self.users[op], "reservation.cancel_keep_deposit", MANAGER_PIN)?;
                }
                call(conn, &self.users[op], "reservation_cancel", args)?;
            }
        }
        for (i, q) in self.resas[k].lines.clone() {
            let pid = self.items[i].pid;
            if let Some(h) = self.held.get_mut(&pid) {
                *h -= q;
                if *h <= 1e-9 {
                    self.held.remove(&pid);
                }
            }
        }
        self.resas[k].id = 0;
        Ok(())
    }
}

// Share of the carcass weight that becomes cuts sold (the rest: bones, fat, trimmings).
fn yield_of(kind: u8) -> f64 {
    if kind == 1 { 0.80 } else { 0.84 }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{build_until, test_now};

    fn fresh_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        db::migrate(&conn).unwrap();
        auth::ensure_roles(&conn).unwrap();
        conn
    }

    fn q(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    // One month of a shop, with the checks every profile must pass.
    fn month(p: Profile) -> (Connection, Summary, NaiveDateTime) {
        let conn = fresh_db();
        let now = test_now();
        let s = build_until(&conn, p, Some(now.date() - Duration::days(30)), 1, 42, now).unwrap();
        let q = |sql: &str| q(&conn, sql);
        assert!(s.sales > 100 && s.z_reports >= 25 && s.open_sessions == 1, "{s}");
        // Stock: every quant is the sum of its moves, the product total the sum of its quants, never below zero.
        assert_eq!(q("SELECT COUNT(*) FROM stock_quant q WHERE abs(q.qty - (SELECT COALESCE(SUM(m.qty), 0) FROM stock_move m
                        WHERE m.product_id = q.product_id AND m.location_id = q.location_id AND m.lot_id = q.lot_id)) > 1e-6"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM product p WHERE abs(p.stock_qty - (SELECT COALESCE(SUM(q.qty), 0) FROM stock_quant q
                        JOIN location l ON l.id = q.location_id WHERE q.product_id = p.id AND l.kind = 'internal')) > 1e-6"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM stock_quant WHERE qty < -1e-6"), 0, "{s}");
        // One full count validated.
        assert_eq!(q("SELECT COUNT(*) FROM inventory WHERE state = 'done' AND scope = 'full'"), 1);
        // Customers: balance = notebook, points = loyalty ledger, credit sales in the notebook, limits kept.
        assert_eq!(q("SELECT COUNT(*) FROM customer c WHERE c.balance <> (SELECT COALESCE(SUM(amount), 0) FROM customer_entry WHERE customer_id = c.id)"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM customer c WHERE c.points <> (SELECT COALESCE(SUM(points), 0) FROM loyalty_entry WHERE customer_id = c.id)"), 0);
        assert_eq!(q("SELECT (SELECT COALESCE(SUM(p.amount), 0) FROM sale_payment p WHERE p.method = 'credit')
                      - (SELECT COALESCE(SUM(amount), 0) FROM customer_entry WHERE kind IN ('sale', 'refund'))"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM customer WHERE credit_limit > 0 AND balance > credit_limit"), 0);
        // Suppliers: invoices add up, something is owed.
        assert!(s.supplier_debt > 0, "{s}");
        assert_eq!(q("SELECT COUNT(*) FROM receipt WHERE state = 'done' AND total <> total_ht + total_tva + stamp"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM receipt r WHERE state = 'done' AND total_tva <> (SELECT COALESCE(SUM(tva), 0) FROM receipt_tax WHERE receipt_id = r.id)"), 0);
        // Z reports: one per closed session, totals equal to the sales of the session; each sale paid in full.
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
        assert!(q("SELECT COUNT(*) FROM zakat") + q("SELECT COUNT(*) FROM expense") > 0);
        assert!((db::local_now() - chrono::Local::now().naive_local()).num_seconds().abs() < 5);
        crate::demo::check_new_features(&conn);
        (conn, s, now)
    }

    #[test]
    fn superette_month_is_consistent() {
        let (conn, s, now) = month(Profile::Superette);
        assert!(s.sales > 3_000 && s.products >= 80, "{s}");
        assert!(q(&conn, "SELECT COUNT(DISTINCT sale_id) FROM sale_payment WHERE method = 'credit'") > 100);
        assert!(q(&conn, "SELECT COUNT(*) FROM stock_move m JOIN product p ON p.id = m.product_id WHERE m.reason = 'expired' AND p.name LIKE 'Pain%'") > 0);
        assert!(q(&conn, "SELECT COUNT(*) FROM audit_log WHERE action = 'stock.markdown_set'") > 0);
        assert!(q(&conn, "SELECT COUNT(*) FROM stock_move WHERE reason = 'breakage'") > 0);
        // Deterministic.
        let again = fresh_db();
        let s2 = build_until(&again, Profile::Superette, Some(now.date() - Duration::days(30)), 1, 42, now).unwrap();
        assert_eq!((s.sales, s.sales_total, s.stock_moves), (s2.sales, s2.sales_total, s2.stock_moves));
    }

    #[test]
    fn parfumerie_month_is_consistent() {
        let (conn, s, _) = month(Profile::Parfumerie);
        assert!(s.products >= 60, "{s}");
        assert!(q(&conn, "SELECT COUNT(*) FROM stock_move WHERE reason = 'tester'") > 0);
    }

    #[test]
    fn cosmetiques_month_is_consistent() {
        let (conn, _, now) = month(Profile::Cosmetiques);
        let q = |sql: &str| q(&conn, sql);
        // Articles kept by lot: all their stock is on lots, every lot has its expiry, no lot below zero.
        assert_eq!(q("SELECT COUNT(*) FROM stock_quant sq JOIN product p ON p.id = sq.product_id JOIN product_template t ON t.id = p.template_id
                      WHERE t.track_lots = 1 AND sq.lot_id = 0 AND abs(sq.qty) > 1e-6"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM lot WHERE expiry IS NULL"), 0);
        assert_eq!(q("SELECT COUNT(*) FROM (SELECT lot_id FROM stock_quant WHERE lot_id <> 0 GROUP BY lot_id HAVING SUM(qty) < -1e-6)"), 0);
        // Out-of-date lots were written off and none older than a week is left on the shelves.
        assert!(q("SELECT COUNT(*) FROM stock_move WHERE reason = 'expired' AND lot_id <> 0") > 0);
        assert_eq!(q(&format!("SELECT COUNT(*) FROM (SELECT lot.id FROM lot JOIN stock_quant sq ON sq.lot_id = lot.id
                               WHERE lot.expiry < '{}' GROUP BY lot.id HAVING SUM(sq.qty) > 0)", now.date() - Duration::days(8))), 0);
        // Lots near their date marked down (by the manager), testers opened.
        assert!(q("SELECT COUNT(*) FROM audit_log WHERE action = 'stock.markdown_set'") > 0);
        assert!(q("SELECT COUNT(*) FROM stock_move WHERE reason = 'tester'") > 0);
        // Lines sold from lot articles left a lot.
        assert_eq!(q("SELECT COUNT(*) FROM stock_move m JOIN product p ON p.id = m.product_id JOIN product_template t ON t.id = p.template_id
                      WHERE t.track_lots = 1 AND m.reason = 'sale' AND m.lot_id = 0"), 0);
    }

    #[test]
    fn vetements_month_is_consistent() {
        let (conn, s, _) = month(Profile::Vetements);
        assert!(s.products > 120 && s.refunds > 0, "{s}");
        // Many variants with little stock.
        assert!(q(&conn, "SELECT COUNT(*) FROM product WHERE stock_qty BETWEEN 0 AND 1") > 30);
        // Exchanges at the till, sizes ordered with a deposit, alterations sold, articles in their season.
        assert!(q(&conn, "SELECT COUNT(*) FROM sale WHERE kind = 'sale' AND origin_id IS NOT NULL") > 5);
        assert!(q(&conn, "SELECT COUNT(*) FROM reservation") > 0);
        assert!(q(&conn, "SELECT COUNT(*) FROM sale_line l JOIN product p ON p.id = l.product_id WHERE p.name LIKE 'Retouche%'") > 0);
        assert!(q(&conn, "SELECT COUNT(*) FROM product_template WHERE season_id IS NOT NULL") > 0);
    }

    #[test]
    fn sacs_month_is_consistent() {
        let (conn, s, _) = month(Profile::Sacs);
        assert!(s.products > 60, "{s}");
        assert!(q(&conn, "SELECT COUNT(*) FROM sale_line l JOIN product p ON p.id = l.product_id WHERE p.name LIKE 'Emballage cadeau%'") > 0);
        assert_eq!(q(&conn, "SELECT COUNT(*) FROM stock_move m JOIN product p ON p.id = m.product_id JOIN product_template t ON t.id = p.template_id
                             WHERE t.service = 1"), 0);
        assert!(q(&conn, "SELECT COUNT(*) FROM sale WHERE kind = 'sale' AND origin_id IS NOT NULL") > 3);
        assert!(q(&conn, "SELECT COUNT(*) FROM reservation WHERE state = 'picked_up'") > 0);
    }

    #[test]
    fn boucherie_month_is_consistent() {
        let (conn, s, _) = month(Profile::Boucherie);
        let q = |sql: &str| q(&conn, sql);
        assert!(s.weighed >= 20 && !s.scale_labels.is_empty(), "{s}");
        // Weighed lines: grams, positive on sales; price labels give back their amount.
        assert_eq!(q("SELECT COUNT(*) FROM sale_line l JOIN sale s ON s.id = l.sale_id JOIN product p ON p.id = l.product_id
                      WHERE p.scale_code IS NOT NULL AND (abs(l.qty * 1000 - round(l.qty * 1000)) > 1e-6 OR (s.kind = 'sale' AND l.qty <= 0))"), 0);
        assert!(q("SELECT COUNT(*) FROM sale_line l JOIN product p ON p.id = l.product_id WHERE p.scale_code IS NOT NULL AND l.qty <> round(l.qty)") > 500);
        assert!(q("SELECT COUNT(*) FROM stock_move WHERE reason = 'waste'") > 10);
        // Carcasses cut every few days: the cuts carry the whole cost, bones and fat out as waste.
        assert!(q("SELECT COUNT(*) FROM transform") >= 5);
        assert!(q("SELECT COUNT(*) FROM reservation") > 0);
        // The restaurant buys on account with an invoice.
        assert!(q("SELECT COUNT(*) FROM customer_invoice") > 0);
    }
}
