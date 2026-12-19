// The vendor's tool: makes the signing key pair and the yearly installation keys of the shops.
// Never shipped to the shops. The private key stays in the vendor folder (default ~/.config/supermarche-vendor/),
// outside the repository. See docs/licences.md.
use chrono::{Duration, Local, NaiveDate};
use ed25519_dalek::SigningKey;
use std::path::{Path, PathBuf};
use supermarche_lib::api::licence::{decode, parse_public_key, public_key_text, sign, Licence};

const PRIVATE: &str = "licence_private.key";
const PUBLIC: &str = "licence_public.key";
const LEDGER: &str = "ledger.csv";
const LEDGER_HEAD: &str = "id,issued,client,shop,edition,start,expiry,posts,stores,file,key";

const HELP: &str = "licence: installation keys of supermarche

  licence init [--write-public <repo>] [--force]
        makes the key pair in the vendor folder (once); --write-public copies the public key
        into <repo>/src-tauri/licence_public.key (compiled into the app)
  licence new --client <name> --shop <name> [--days 365] [--start YYYY-MM-DD]
              [--posts N] [--stores N] [--edition Standard] [--out <file.lic>]
        signs a key, prints it, writes a .lic file and adds it to the ledger
  licence show <key | file.lic>
        checks the signature and prints what the key contains
  licence list [--expiring <days>]
        the keys issued, by expiry date, with the days left

  --dir <folder>  vendor folder (default: SUPERMARCHE_VENDOR_DIR or ~/.config/supermarche-vendor)";

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1)
}

struct Args {
    words: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(raw: impl Iterator<Item = String>) -> Args {
        let (mut words, mut flags) = (Vec::new(), Vec::new());
        let mut it = raw.peekable();
        while let Some(a) = it.next() {
            if let Some(name) = a.strip_prefix("--") {
                let value = if matches!(name, "force" | "help") { None } else { it.next() };
                flags.push((name.to_string(), value));
            } else {
                words.push(a);
            }
        }
        Args { words, flags }
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.flags.iter().rev().find(|(n, _)| n == name).map(|(n, v)| v.as_deref().unwrap_or_else(|| fail(format!("--{n} needs a value"))))
    }

    fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(n, _)| n == name)
    }

    fn number(&self, name: &str) -> Option<u32> {
        self.get(name).map(|v| v.parse().unwrap_or_else(|_| fail(format!("--{name}: a number"))))
    }
}

fn vendor_dir(args: &Args) -> PathBuf {
    if let Some(d) = args.get("dir") {
        return d.into();
    }
    if let Ok(d) = std::env::var("SUPERMARCHE_VENDOR_DIR") {
        return d.into();
    }
    dirs::config_dir().unwrap_or_else(|| ".".into()).join("supermarche-vendor")
}

fn write_private(path: &Path, text: &str) {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)
            .unwrap_or_else(|e| fail(format!("{}: {e}", path.display())));
        f.write_all(text.as_bytes()).unwrap_or_else(|e| fail(e));
    }
    #[cfg(not(unix))]
    std::fs::write(path, text).unwrap_or_else(|e| fail(e));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn load_signing_key(dir: &Path) -> SigningKey {
    let path = dir.join(PRIVATE);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| fail(format!("no private key in {} (run `licence init`)", dir.display())));
    let h: String = text.lines().filter(|l| !l.starts_with('#')).collect::<String>().trim().to_string();
    let mut seed = [0u8; 32];
    if h.len() != 64 {
        fail(format!("{} is damaged", path.display()));
    }
    for (i, b) in seed.iter_mut().enumerate() {
        *b = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap_or_else(|_| fail(format!("{} is damaged", path.display())));
    }
    SigningKey::from_bytes(&seed)
}

fn public_target(repo: &str) -> PathBuf {
    let repo = PathBuf::from(repo);
    if repo.file_name().is_some_and(|n| n == "src-tauri") { repo.join(PUBLIC) } else { repo.join("src-tauri").join(PUBLIC) }
}

fn init(args: &Args) {
    let dir = vendor_dir(args);
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| fail(e));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    let private = dir.join(PRIVATE);
    if private.exists() && args.has("force") {
        let old = dir.join(format!("{PRIVATE}.{}.old", Local::now().format("%Y%m%d%H%M%S")));
        std::fs::rename(&private, &old).unwrap_or_else(|e| fail(e));
        println!("Old private key moved to {}", old.display());
    }
    if private.exists() {
        println!("A key pair already exists in {} (kept; --force makes a new one, and then every app must be rebuilt).", dir.display());
    } else {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).unwrap_or_else(|e| fail(e));
        write_private(&private, &format!("# PRIVATE signing key of the supermarche licences. Never share it, never commit it.\n{}\n", hex(&seed)));
        let key = SigningKey::from_bytes(&seed);
        std::fs::write(dir.join(PUBLIC), public_key_text(&key.verifying_key())).unwrap_or_else(|e| fail(e));
        println!("New key pair made in {}", dir.display());
    }
    let key = load_signing_key(&dir);
    std::fs::write(dir.join(PUBLIC), public_key_text(&key.verifying_key())).unwrap_or_else(|e| fail(e));
    println!("  private key: {}  (mode 600)", private.display());
    println!("  public key:  {}", dir.join(PUBLIC).display());
    println!();
    println!("BACK UP THE PRIVATE KEY NOW, offline (2 USB keys kept in 2 places).");
    println!("Lost private key = no new key can be issued: every shop would need a new app with a new public key.");
    if let Some(repo) = args.get("write-public") {
        let target = public_target(repo);
        std::fs::write(&target, public_key_text(&key.verifying_key())).unwrap_or_else(|e| fail(format!("{}: {e}", target.display())));
        println!();
        println!("Public key written to {} (commit it; the app checks keys with it).", target.display());
    }
}

fn date(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap_or_else(|_| fail(format!("{text}: a date YYYY-MM-DD")))
}

// ---------- ledger (CSV) ----------

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

fn csv_line(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn ledger(dir: &Path) -> Vec<Vec<String>> {
    std::fs::read_to_string(dir.join(LEDGER))
        .unwrap_or_default()
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(csv_line)
        .collect()
}

fn slug(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

fn new(args: &Args) {
    let dir = vendor_dir(args);
    let key = load_signing_key(&dir);
    let client = args.get("client").unwrap_or_else(|| fail("--client is required")).trim().to_string();
    let shop = args.get("shop").unwrap_or_else(|| fail("--shop is required")).trim().to_string();
    let days = args.number("days").unwrap_or(365);
    if days == 0 {
        fail("--days: at least 1");
    }
    let start = args.get("start").map(date).unwrap_or_else(|| Local::now().date_naive());
    let rows = ledger(&dir);
    let id = rows.iter().filter_map(|r| r.first()?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
    let licence = Licence {
        id,
        client,
        shop,
        edition: args.get("edition").unwrap_or("Standard").to_string(),
        start,
        expiry: start + Duration::days(days as i64 - 1),
        issued: Local::now().date_naive(),
        max_posts: args.number("posts"),
        max_stores: args.number("stores"),
    };
    let text = sign(&licence, &key).unwrap_or_else(|e| fail(e));
    // Checked back with the public key, as the app will do.
    decode(&text, &key.verifying_key()).unwrap_or_else(|e| fail(e));
    let file = args.get("out").map(PathBuf::from).unwrap_or_else(|| {
        let d = dir.join("issued");
        std::fs::create_dir_all(&d).unwrap_or_else(|e| fail(e));
        d.join(format!("{id:04}-{}-{}.lic", slug(&licence.client), licence.expiry))
    });
    let lic = format!(
        "# Licence supermarche n° {id}\n# Client : {}\n# Magasin : {}\n# Valable du {} au {}\n# Postes : {}  Magasins : {}\n{text}\n",
        licence.client, licence.shop, licence.start.format("%d/%m/%Y"), licence.expiry.format("%d/%m/%Y"),
        licence.max_posts.map_or("illimité".into(), |n| n.to_string()), licence.max_stores.map_or("illimité".into(), |n| n.to_string()),
    );
    std::fs::write(&file, lic).unwrap_or_else(|e| fail(format!("{}: {e}", file.display())));
    let path = dir.join(LEDGER);
    let mut csv = std::fs::read_to_string(&path).unwrap_or_else(|_| format!("{LEDGER_HEAD}\n"));
    let fields = [
        id.to_string(), licence.issued.to_string(), licence.client.clone(), licence.shop.clone(), licence.edition.clone(),
        licence.start.to_string(), licence.expiry.to_string(),
        licence.max_posts.map(|n| n.to_string()).unwrap_or_default(), licence.max_stores.map(|n| n.to_string()).unwrap_or_default(),
        file.display().to_string(), text.clone(),
    ];
    csv.push_str(&fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
    csv.push('\n');
    std::fs::write(&path, csv).unwrap_or_else(|e| fail(e));
    print_licence(&licence);
    println!();
    println!("{text}");
    println!();
    println!("File: {}", file.display());
}

fn print_licence(l: &Licence) {
    let left = (l.expiry - Local::now().date_naive()).num_days() + 1; // today counts, like the app
    println!("Licence n° {}", l.id);
    println!("  client:  {}", l.client);
    println!("  shop:    {}", l.shop);
    println!("  edition: {}", l.edition);
    println!("  valid:   {} to {} ({left} days left)", l.start, l.expiry);
    println!("  issued:  {}", l.issued);
    println!("  posts:   {}", l.max_posts.map_or("no limit".into(), |n| n.to_string()));
    println!("  stores:  {}", l.max_stores.map_or("no limit".into(), |n| n.to_string()));
}

fn show(args: &Args) {
    let what = args.words.get(1).unwrap_or_else(|| fail("licence show <key | file.lic>"));
    let text = if Path::new(what).is_file() { std::fs::read_to_string(what).unwrap_or_else(|e| fail(e)) } else { args.words[1..].join("") };
    let dir = vendor_dir(args);
    let public = std::fs::read_to_string(dir.join(PUBLIC)).ok().and_then(|t| parse_public_key(&t))
        .unwrap_or_else(|| fail(format!("no public key in {} (run `licence init`)", dir.display())));
    match decode(&text, &public) {
        Ok(l) => {
            println!("Signature OK");
            print_licence(&l);
        }
        Err(e) => fail(format!("{e}: not a valid key of this vendor (typing error, or signed by another key)")),
    }
}

fn list(args: &Args) {
    let dir = vendor_dir(args);
    let today = Local::now().date_naive();
    let within = args.number("expiring").map(i64::from);
    let mut rows: Vec<(NaiveDate, Vec<String>)> = ledger(&dir)
        .into_iter()
        .filter_map(|r| Some((NaiveDate::parse_from_str(r.get(6)?, "%Y-%m-%d").ok()?, r)))
        .filter(|(exp, _)| within.is_none_or(|d| (*exp - today).num_days() <= d))
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    if rows.is_empty() {
        println!("No key in {}", dir.join(LEDGER).display());
        return;
    }
    println!("{:>4}  {:<10}  {:>6}  {:<24}  {:<24}  {:>5}  {:>6}", "id", "expiry", "left", "client", "shop", "posts", "stores");
    for (exp, r) in rows {
        let left = (exp - today).num_days() + 1;
        let note = if left < 1 { "  EXPIRED" } else if left <= 30 { "  call to renew" } else { "" };
        let cell = |i: usize| r.get(i).cloned().unwrap_or_default();
        println!("{:>4}  {:<10}  {:>6}  {:<24}  {:<24}  {:>5}  {:>6}{note}", cell(0), cell(6), left,
                 cell(2).chars().take(24).collect::<String>(), cell(3).chars().take(24).collect::<String>(),
                 if cell(7).is_empty() { "-".into() } else { cell(7) }, if cell(8).is_empty() { "-".into() } else { cell(8) });
    }
}

fn main() {
    let args = Args::parse(std::env::args().skip(1));
    match args.words.first().map(String::as_str) {
        Some("init") => init(&args),
        Some("new") => new(&args),
        Some("show") => show(&args),
        Some("list") => list(&args),
        _ => println!("{HELP}"),
    }
}
