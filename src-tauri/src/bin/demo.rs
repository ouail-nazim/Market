// Builds a demo database: an Algerian supérette with a few months of activity up to today.
// Usage: cargo run --features tools --bin demo -- <db path> [--months 3] [--seed 1] [--profile essalam|jannah|phone|superette|parfumerie|cosmetiques|vetements|sacs|boucherie] [--from 2026-03-01]
use std::path::PathBuf;
use std::time::Instant;
use supermarche_lib::{db, demo};

fn main() {
    let mut args = std::env::args().skip(1);
    let mut path: Option<PathBuf> = None;
    let (mut months, mut seed) = (3u32, 1u64);
    let mut profile = demo::Profile::Essalam;
    let mut from = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--months" => months = args.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| usage()),
            "--seed" => seed = args.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| usage()),
            "--profile" => profile = args.next().and_then(|v| demo::Profile::parse(&v)).unwrap_or_else(|| usage()),
            "--from" => from = Some(args.next().and_then(|v| chrono::NaiveDate::parse_from_str(&v, "%Y-%m-%d").ok()).unwrap_or_else(|| usage())),
            _ if a.starts_with("--") => usage(),
            _ => path = Some(a.into()),
        }
    }
    let Some(path) = path else { usage() };
    if !(1..=24).contains(&months) {
        usage();
    }
    // Never touch a database that holds something.
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 0) {
        eprintln!("{} existe déjà et n'est pas vide : choisissez un autre fichier.", path.display());
        std::process::exit(1);
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).expect("cannot create the folder");
    }
    let started = Instant::now();
    let conn = db::open(&path).expect("cannot open the database");
    match demo::build_from(&conn, profile, from, months, seed) {
        Ok(summary) => {
            conn.execute_batch("PRAGMA optimize; PRAGMA wal_checkpoint(TRUNCATE);").expect("pragma");
            println!("Base de démonstration : {}", path.display());
            print!("{summary}");
            println!("Construite en {:.1} s", started.elapsed().as_secs_f64());
            println!("Serveur : SUPERMARCHE_DB={} cargo run --bin server", path.display());
        }
        Err(e) => {
            eprintln!("Échec : {e}");
            std::process::exit(1);
        }
    }
}

fn usage() -> ! {
    eprintln!("Usage : cargo run --features tools --bin demo -- <fichier.db> [--months 1..24] [--seed N] [--profile essalam|jannah|phone|superette|parfumerie|cosmetiques|vetements|sacs|boucherie] [--from AAAA-MM-JJ]");
    std::process::exit(2);
}
