// Web mode: the same API over HTTP, for working in a browser. With SUPERMARCHE_WEB (the built `dist` folder)
// it also serves the screens, so the tills and the office reach one shop at http://<server>:<port>/.
// Usage: cargo run --bin server  (env SUPERMARCHE_DB another file, SUPERMARCHE_ADDR another address, SUPERMARCHE_WEB the screens)
// SUPERMARCHE_HTTPS=1 (port 3443), =<port> or =<ip:port> also serves HTTPS: phones need it for the camera.
// The certificate is made on first start next to the database (see docs/deploiement.md).
use axum::{
    extract::{Path, State},
    http::{header::{AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE}, HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path as FsPath, PathBuf};
use std::sync::{Arc, Mutex};
use supermarche_lib::{api, db};

type Shared = Arc<Mutex<Connection>>;

async fn call(
    State(conn): State<Shared>,
    Path(cmd): Path<String>,
    headers: HeaderMap,
    body: Option<Json<Value>>,
) -> Response {
    let args = body.map(|Json(v)| v).unwrap_or(Value::Null);
    let token = headers
        .get(AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(String::from);
    let result =
        tokio::task::spawn_blocking(move || api::dispatch(&conn.lock().unwrap(), token.as_deref(), &cmd, &args)).await;
    match result {
        Ok(Ok(value)) => Json(value).into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

// Files of the built screens; any other path is the app itself (index.html).
async fn web(dir: Arc<PathBuf>, uri: Uri) -> Response {
    let rel = uri.path().trim_start_matches('/');
    let safe = !rel.split('/').any(|p| p == ".." || p.contains('\\'));
    let file = if safe && !rel.is_empty() { dir.join(rel) } else { dir.join("index.html") };
    let (file, hashed) = if file.is_file() { (file, rel.starts_with("assets/")) } else { (dir.join("index.html"), false) };
    let Ok(bytes) = tokio::fs::read(&file).await else { return StatusCode::NOT_FOUND.into_response() };
    let mime = match file.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "wasm" => "application/wasm",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "json" | "webmanifest" => "application/json",
        _ => "application/octet-stream",
    };
    let cache = if hashed { "public, max-age=31536000, immutable" } else { "no-cache" };
    ([(CONTENT_TYPE, mime), (CACHE_CONTROL, cache)], bytes).into_response()
}

// The names a phone may type to reach this PC: the certificate must cover all of them.
fn local_names() -> Vec<String> {
    let mut names = vec!["localhost".to_string(), "127.0.0.1".to_string()];
    if let Some(host) = gethostname::gethostname().to_str().filter(|h| !h.is_empty()) {
        names.push(host.to_string());
        names.push(format!("{host}.local"));
    }
    names.extend(lan_ips().iter().map(IpAddr::to_string));
    names.dedup();
    names
}

fn lan_ips() -> Vec<IpAddr> {
    let mut ips: Vec<IpAddr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .map(|i| i.ip())
        .filter(|ip| matches!(ip, IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_link_local()))
        .collect();
    ips.sort();
    ips.dedup();
    ips
}

fn write_private(path: &FsPath, text: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
        f.write_all(text.as_bytes())
    }
    #[cfg(not(unix))]
    std::fs::write(path, text)
}

// A small local authority (ca.pem, made once, the one a phone installs) signs the server certificate
// (cert.pem). The server one is remade when the PC gets a new IP or name, or near its end: phones that
// trust the authority keep working. Apple refuses server certificates of more than 825 days.
fn ensure_certificate(dir: &FsPath) -> Result<(PathBuf, PathBuf), String> {
    use rcgen::{
        BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair, KeyUsagePurpose,
    };
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let (ca_cert, ca_key) = (dir.join("ca.pem"), dir.join("ca-key.pem"));
    let (cert, key, names_file) = (dir.join("cert.pem"), dir.join("key.pem"), dir.join("cert-names.txt"));
    let ymd = |d: chrono::NaiveDate| {
        use chrono::Datelike;
        rcgen::date_time_ymd(d.year(), d.month() as u8, d.day() as u8)
    };
    let today = chrono::Local::now().date_naive();

    if !ca_cert.is_file() || !ca_key.is_file() {
        let key = KeyPair::generate().map_err(|e| err(&e))?;
        let mut params = CertificateParams::new(Vec::<String>::new()).map_err(|e| err(&e))?;
        params.distinguished_name.push(DnType::CommonName, "Supermarche - autorite locale");
        params.distinguished_name.push(DnType::OrganizationName, "Supermarche");
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign, KeyUsagePurpose::DigitalSignature];
        params.not_before = ymd(today - chrono::Days::new(1));
        params.not_after = ymd(today + chrono::Days::new(365 * 20));
        let ca = params.self_signed(&key).map_err(|e| err(&e))?;
        std::fs::write(&ca_cert, ca.pem()).map_err(|e| err(&e))?;
        write_private(&ca_key, &key.serialize_pem()).map_err(|e| err(&e))?;
        let _ = std::fs::remove_file(&names_file);
    }

    // cert-names.txt: the end date, then one name per line.
    let names = local_names();
    let stored = std::fs::read_to_string(&names_file).unwrap_or_default();
    let mut lines = stored.lines();
    let fresh = lines
        .next()
        .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .is_some_and(|end| end - today > chrono::TimeDelta::days(30));
    let covered: Vec<&str> = lines.collect();
    if fresh && cert.is_file() && key.is_file() && names.iter().all(|n| covered.contains(&n.as_str())) {
        return Ok((cert, key));
    }

    let ca_key_pair = KeyPair::from_pem(&std::fs::read_to_string(&ca_key).map_err(|e| err(&e))?).map_err(|e| err(&e))?;
    let ca_pem = std::fs::read_to_string(&ca_cert).map_err(|e| err(&e))?;
    let issuer = Issuer::from_ca_cert_pem(&ca_pem, ca_key_pair).map_err(|e| err(&e))?;
    let leaf_key = KeyPair::generate().map_err(|e| err(&e))?;
    let mut params = CertificateParams::new(names.clone()).map_err(|e| err(&e))?;
    params.distinguished_name.push(DnType::CommonName, names.get(2).cloned().unwrap_or_else(|| "localhost".into()));
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature, KeyUsagePurpose::KeyEncipherment];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let end = today + chrono::Days::new(800);
    params.not_before = ymd(today - chrono::Days::new(1));
    params.not_after = ymd(end);
    let leaf = params.signed_by(&leaf_key, &issuer).map_err(|e| err(&e))?;
    // The chain (server, then authority) lets a phone that trusts the authority check the server.
    std::fs::write(&cert, format!("{}{}", leaf.pem(), ca_pem)).map_err(|e| err(&e))?;
    write_private(&key, &leaf_key.serialize_pem()).map_err(|e| err(&e))?;
    std::fs::write(&names_file, format!("{}\n{}\n", end.format("%Y-%m-%d"), names.join("\n"))).map_err(|e| err(&e))?;
    println!("New HTTPS certificate for: {}", names.join(", "));
    Ok((cert, key))
}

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

fn urls(scheme: &str, addr: &SocketAddr) -> String {
    let port = addr.port();
    let hosts: Vec<String> = if addr.ip().is_unspecified() {
        std::iter::once("localhost".to_string()).chain(lan_ips().iter().map(IpAddr::to_string)).collect()
    } else {
        vec![addr.ip().to_string()]
    };
    hosts.iter().map(|h| format!("{scheme}://{h}:{port}")).collect::<Vec<_>>().join("  ")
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

    let mut app = Router::new()
        .route("/api/{cmd}", post(call))
        // Scans of supplier invoices (3 MB, sent as base64) are bigger than axum's default 2 MB.
        .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024))
        .with_state(Arc::new(Mutex::new(conn)));
    if https.is_some() {
        // A phone downloads the local authority here, over plain HTTP, to trust the HTTPS address once.
        let ca = data_dir.join("ca.pem");
        app = app.route(
            "/certificat.crt",
            get(move || async move {
                match tokio::fs::read(&ca).await {
                    Ok(bytes) => ([(CONTENT_TYPE, "application/x-x509-ca-cert")], bytes).into_response(),
                    Err(_) => StatusCode::NOT_FOUND.into_response(),
                }
            }),
        );
    }
    if let Ok(dir) = std::env::var("SUPERMARCHE_WEB") {
        let dir = Arc::new(PathBuf::from(dir));
        app = app.fallback(move |uri: Uri| web(dir.clone(), uri));
    }

    println!("Database {}", path.display());
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("cannot open the port");
    println!("HTTP   {}", urls("http", &addr));
    let http = axum::serve(listener, app.clone());

    let Some(https) = https else {
        http.await.unwrap();
        return;
    };
    // ring builds on Windows with no extra tools (aws-lc needs cmake/nasm); LAN-only, so no post-quantum need.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let (cert, key) = ensure_certificate(&data_dir).expect("cannot make the HTTPS certificate");
    let config = axum_server::tls_rustls::RustlsConfig::from_pem_file(&cert, &key)
        .await
        .expect("cannot read the HTTPS certificate");
    println!("HTTPS  {}", urls("https", &https));
    println!("Phones: trust the certificate once from http://<this PC>:{}/certificat.crt", addr.port());
    let tls = axum_server::bind_rustls(https, config).serve(app.into_make_service());
    let (a, b) = tokio::join!(async { http.await }, tls);
    a.unwrap();
    b.expect("cannot open the HTTPS port");
}
