// Web mode: the same API over HTTP, for working in a browser. With SUPERMARCHE_WEB (the built `dist` folder)
// it also serves the screens, so the tills and the office reach one shop at http://<server>:<port>/.
// Usage: cargo run --bin server  (env SUPERMARCHE_DB another file, SUPERMARCHE_ADDR another address, SUPERMARCHE_WEB the screens)
// SUPERMARCHE_HTTPS=1 (port 3443), =<port> or =<ip:port> also serves HTTPS: phones need it for the camera.
// The certificate is made on first start next to the database (see docs/deploiement.md).
// The installed desktop app runs the same server itself in the "server" role (see README.md).
use std::net::SocketAddr;
use std::path::{Path as FsPath, PathBuf};
use std::sync::{Arc, Mutex};
use supermarche_lib::{api, db, server};

fn https_addr(http: &SocketAddr) -> Option<SocketAddr> {
    let value = std::env::var("SUPERMARCHE_HTTPS").ok()?;
    let value = value.trim();
    if value.is_empty() || value == "0" {
        return None;
    }
    if let Ok(addr) = value.parse::<SocketAddr>() {
        return Some(addr);
    }
    let port = if value == "1" { 3443 } else { value.parse().expect("SUPERMARCHE_HTTPS: 1, a port or ip:port") };
    Some(SocketAddr::new(http.ip(), port))
}

#[tokio::main]
async fn main() {
    let path = std::env::var("SUPERMARCHE_DB").map(Into::into).unwrap_or_else(|_| api::default_db_path());
    let data_dir = path.parent().map(FsPath::to_path_buf).unwrap_or_default();
    std::fs::create_dir_all(&data_dir).expect("cannot create the data folder");
    let conn = db::open(&path).expect("cannot open the database");
    // Local machine only by default; 0.0.0.0:3000 opens it to the tills and phones of the shop.
    let addr: SocketAddr = std::env::var("SUPERMARCHE_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".into())
        .parse()
        .expect("SUPERMARCHE_ADDR: ip:port");
    let https = https_addr(&addr);
    let web = match std::env::var("SUPERMARCHE_WEB") {
        Ok(dir) => server::Web::Dir(PathBuf::from(dir)),
        Err(_) => server::Web::None,
    };

    println!("Database {}", path.display());
    let config = server::Config { data_dir, addr, https, web, discovery: addr.ip().is_unspecified() };
    // Never stopped: the process ends with Ctrl+C.
    let (_stop_tx, stop) = tokio::sync::watch::channel(false);
    let started = server::start(config, Arc::new(Mutex::new(conn)), stop).await.expect("cannot open the port");
    println!("HTTP   {}", started.http_urls.join("  "));
    if !started.https_urls.is_empty() {
        println!("HTTPS  {}", started.https_urls.join("  "));
        println!("Phones: trust the certificate once from http://<this PC>:{}/certificat.crt", addr.port());
    }
    for w in &started.warnings {
        eprintln!("Warning: {w}");
    }
    started.run.await;
}
