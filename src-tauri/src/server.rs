// The HTTP server of the shop: the same API as the desktop app (POST /api/<cmd>), the screens for browsers,
// optional HTTPS for phones, and an answer to the tills that look for the server on the LAN.
// Used by the `server` binary and by the desktop app in the "server" role.
use crate::api;
use axum::{
    extract::{ConnectInfo, Path, State},
    http::{header::{AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE}, HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::{json, Value};
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path as FsPath, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub type Shared = Arc<Mutex<Connection>>;

/// A file of the screens: bytes and MIME type.
pub type AssetFn = Arc<dyn Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync>;

pub enum Web {
    None,
    /// The built `dist` folder (server binary).
    Dir(PathBuf),
    /// The screens embedded in the desktop app.
    Embedded(AssetFn),
}

pub struct Config {
    /// Holds the HTTPS certificate files (next to the database).
    pub data_dir: PathBuf,
    pub addr: SocketAddr,
    pub https: Option<SocketAddr>,
    pub web: Web,
    /// Answer the discovery requests of the tills on UDP, same port number as HTTP.
    pub discovery: bool,
}

pub struct Started {
    pub http_urls: Vec<String>,
    pub https_urls: Vec<String>,
    /// HTTPS or discovery could not start; HTTP works.
    pub warnings: Vec<String>,
    pub run: Pin<Box<dyn Future<Output = ()> + Send>>,
}

const DISCOVER_ASK: &[u8] = b"SUPERMARCHE_DISCOVER";

async fn call(
    State(conn): State<Shared>,
    Path(cmd): Path<String>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Option<Json<Value>>,
) -> Response {
    let args = body.map(|Json(v)| v).unwrap_or(Value::Null);
    let token = headers
        .get(AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(String::from);
    // The address of the post, shown in Admin › Postes.
    let ip = peer.ip().to_canonical().to_string();
    let result = tokio::task::spawn_blocking(move || {
        api::dispatch_from(&conn.lock().unwrap(), token.as_deref(), &cmd, &args, Some(&ip))
    })
    .await;
    match result {
        Ok(Ok(value)) => Json(value).into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

fn mime_of(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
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
    }
}

// Files of the built screens; any other path is the app itself (index.html).
async fn web(web: Arc<Web>, uri: Uri) -> Response {
    let rel = uri.path().trim_start_matches('/').to_string();
    let safe = !rel.split('/').any(|p| p == ".." || p.contains('\\'));
    let found: Option<(Vec<u8>, String, bool)> = match &*web {
        Web::None => None,
        Web::Dir(dir) => {
            let file = if safe && !rel.is_empty() { dir.join(&rel) } else { dir.join("index.html") };
            let (file, hashed) = if file.is_file() { (file, rel.starts_with("assets/")) } else { (dir.join("index.html"), false) };
            tokio::fs::read(&file).await.ok().map(|b| (b, mime_of(&file.to_string_lossy()).to_string(), hashed))
        }
        Web::Embedded(get) => {
            let hit = if safe && !rel.is_empty() { get(&rel) } else { None };
            match hit {
                Some((bytes, mime)) => Some((bytes, mime, rel.starts_with("assets/"))),
                None => get("index.html").map(|(b, m)| (b, m, false)),
            }
        }
    };
    let Some((bytes, mime, hashed)) = found else { return StatusCode::NOT_FOUND.into_response() };
    let cache = if hashed { "public, max-age=31536000, immutable" } else { "no-cache" };
    ([(CONTENT_TYPE, mime), (CACHE_CONTROL, cache.to_string())], bytes).into_response()
}

pub fn hostname() -> String {
    gethostname::gethostname().to_str().unwrap_or_default().to_string()
}

// The names a phone may type to reach this PC: the certificate must cover all of them.
fn local_names() -> Vec<String> {
    let mut names = vec!["localhost".to_string(), "127.0.0.1".to_string()];
    let host = hostname();
    if !host.is_empty() {
        names.push(host.clone());
        names.push(format!("{host}.local"));
    }
    names.extend(lan_ips().iter().map(IpAddr::to_string));
    names.dedup();
    names
}

pub fn lan_ips() -> Vec<IpAddr> {
    let mut ips: Vec<IpAddr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .map(|i| i.ip())
        .filter(|ip| matches!(ip, IpAddr::V4(v4) if !v4.is_loopback()))
        .collect();
    // 169.254.x.x is what Windows takes on a cable or a switch without a router: listed, but last.
    ips.sort_by_key(|ip| (matches!(ip, IpAddr::V4(v4) if v4.is_link_local()), *ip));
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

pub fn urls(scheme: &str, addr: &SocketAddr) -> Vec<String> {
    let port = addr.port();
    let hosts: Vec<String> = if addr.ip().is_unspecified() {
        std::iter::once("localhost".to_string()).chain(lan_ips().iter().map(IpAddr::to_string)).collect()
    } else {
        vec![addr.ip().to_string()]
    };
    hosts.iter().map(|h| format!("{scheme}://{h}:{port}")).collect()
}

#[derive(Serialize)]
struct DiscoverReply<'a> {
    app: &'a str,
    port: u16,
    name: String,
}

// Each "SUPERMARCHE_DISCOVER" datagram gets {"app":"supermarche","port":<http>,"name":<PC name>} back.
async fn answer_discovery(socket: tokio::net::UdpSocket, http_port: u16, mut stop: tokio::sync::watch::Receiver<bool>) {
    let reply = serde_json::to_vec(&DiscoverReply { app: "supermarche", port: http_port, name: hostname() }).unwrap();
    let mut buf = [0u8; 64];
    loop {
        tokio::select! {
            got = socket.recv_from(&mut buf) => {
                if let Ok((n, from)) = got {
                    if &buf[..n] == DISCOVER_ASK {
                        let _ = socket.send_to(&reply, from).await;
                    }
                }
            }
            _ = stop.changed() => return,
        }
    }
}

/// Opens the ports, then gives the future that serves until `stop` turns true.
/// Fails only when the HTTP port cannot be opened.
pub async fn start(config: Config, conn: Shared, stop: tokio::sync::watch::Receiver<bool>) -> Result<Started, String> {
    let mut app = Router::new()
        .route("/api/{cmd}", post(call))
        // Scans of supplier invoices (3 MB, sent as base64) are bigger than axum's default 2 MB.
        .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024))
        .with_state(conn);
    if config.https.is_some() {
        // A phone downloads the local authority here, over plain HTTP, to trust the HTTPS address once.
        let ca = config.data_dir.join("ca.pem");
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
    if !matches!(config.web, Web::None) {
        let w = Arc::new(config.web);
        app = app.fallback(move |uri: Uri| web(w.clone(), uri));
    }

    let listener = tokio::net::TcpListener::bind(&config.addr)
        .await
        .map_err(|e| format!("port {}: {e}", config.addr.port()))?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let mut warnings = Vec::new();
    let mut tasks: Vec<Pin<Box<dyn Future<Output = ()> + Send>>> = Vec::new();

    let mut http_stop = stop.clone();
    let http = axum::serve(listener, app.clone().into_make_service_with_connect_info::<SocketAddr>()).with_graceful_shutdown(async move {
        let _ = http_stop.wait_for(|s| *s).await;
    });
    tasks.push(Box::pin(async move {
        if let Err(e) = http.await {
            eprintln!("HTTP server: {e}");
        }
    }));

    let mut https_urls = Vec::new();
    if let Some(https) = config.https {
        // ring builds on Windows with no extra tools (aws-lc needs cmake/nasm); LAN-only, so no post-quantum need.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let tls = async {
            let (cert, key) = ensure_certificate(&config.data_dir)?;
            let tls = axum_server::tls_rustls::RustlsConfig::from_pem_file(&cert, &key).await.map_err(|e| e.to_string())?;
            let std_listener = std::net::TcpListener::bind(https).map_err(|e| format!("port {}: {e}", https.port()))?;
            std_listener.set_nonblocking(true).map_err(|e| e.to_string())?;
            let bound = std_listener.local_addr().map_err(|e| e.to_string())?;
            let server = axum_server::tls_rustls::from_tcp_rustls(std_listener, tls).map_err(|e| e.to_string())?;
            Ok::<_, String>((server, bound))
        };
        match tls.await {
            Ok((server, bound)) => {
                https_urls = urls("https", &bound);
                let handle = axum_server::Handle::new();
                let server = server.handle(handle.clone());
                let mut tls_stop = stop.clone();
                tokio::spawn(async move {
                    let _ = tls_stop.wait_for(|s| *s).await;
                    handle.graceful_shutdown(Some(Duration::from_secs(3)));
                });
                let app = app.clone();
                tasks.push(Box::pin(async move {
                    if let Err(e) = server.serve(app.into_make_service_with_connect_info::<SocketAddr>()).await {
                        eprintln!("HTTPS server: {e}");
                    }
                }));
            }
            Err(e) => warnings.push(format!("HTTPS: {e}")),
        }
    }

    if config.discovery {
        match tokio::net::UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), addr.port())).await {
            Ok(socket) => tasks.push(Box::pin(answer_discovery(socket, addr.port(), stop.clone()))),
            Err(e) => warnings.push(format!("discovery (UDP {}): {e}", addr.port())),
        }
    }

    let run = Box::pin(async move {
        let handles: Vec<_> = tasks.into_iter().map(tokio::spawn).collect();
        for h in handles {
            let _ = h.await;
        }
    });
    Ok(Started { http_urls: urls("http", &addr), https_urls, warnings, run })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Found {
    /// ip:port of the HTTP server.
    pub address: String,
    pub name: String,
}

/// Asks the LAN (broadcast) and this PC for shop servers answering on UDP `port`.
pub fn discover(port: u16, wait: Duration) -> Vec<Found> {
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else { return vec![] };
    let _ = socket.set_broadcast(true);
    let mut targets: Vec<Ipv4Addr> = vec![Ipv4Addr::BROADCAST, Ipv4Addr::LOCALHOST];
    for iface in if_addrs::get_if_addrs().unwrap_or_default() {
        if let if_addrs::IfAddr::V4(v4) = iface.addr {
            if let Some(b) = v4.broadcast {
                targets.push(b);
            }
        }
    }
    targets.dedup();
    for ip in targets {
        let _ = socket.send_to(DISCOVER_ASK, (ip, port));
    }
    let mut found: Vec<Found> = Vec::new();
    let end = Instant::now() + wait;
    let mut buf = [0u8; 512];
    while let Some(left) = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
        let _ = socket.set_read_timeout(Some(left));
        let Ok((n, from)) = socket.recv_from(&mut buf) else { break };
        let Ok(reply) = serde_json::from_slice::<Value>(&buf[..n]) else { continue };
        if reply["app"] != "supermarche" {
            continue;
        }
        let port = reply["port"].as_u64().unwrap_or(port as u64);
        let address = format!("{}:{port}", from.ip());
        if !found.iter().any(|f| f.address == address) {
            found.push(Found { address, name: reply["name"].as_str().unwrap_or_default().to_string() });
        }
    }
    // A LAN address is more useful to type on another PC than 127.0.0.1.
    found.sort_by_key(|f| f.address.starts_with("127."));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_the_api_and_answers_discovery() {
        let dir = std::env::temp_dir().join(format!("supermarche-server-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let conn = crate::db::open(&dir.join("test.db")).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let (stop_tx, stop) = tokio::sync::watch::channel(false);
        let config = Config {
            data_dir: dir.clone(),
            addr: "127.0.0.1:0".parse().unwrap(),
            https: None,
            web: Web::Embedded(Arc::new(|p: &str| (p == "index.html").then(|| (b"<html>".to_vec(), "text/html".into())))),
            discovery: true,
        };
        let started = rt.block_on(start(config, Arc::new(Mutex::new(conn)), stop)).unwrap();
        assert!(started.warnings.is_empty(), "{:?}", started.warnings);
        let base = started.http_urls[0].clone();
        let port: u16 = base.rsplit(':').next().unwrap().parse().unwrap();
        let running = rt.spawn(started.run);

        let found = discover(port, Duration::from_millis(500));
        assert!(found.iter().any(|f| f.address == format!("127.0.0.1:{port}")), "{found:?}");

        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut res = agent.post(&format!("{base}/api/setup_status")).send_json(Value::Null).unwrap();
        let body: Value = res.body_mut().read_json().unwrap();
        assert_eq!(body["needs_setup"], true);
        let mut page = agent.get(&format!("{base}/caisse")).call().unwrap();
        assert_eq!(page.body_mut().read_to_string().unwrap(), "<html>");

        stop_tx.send(true).unwrap();
        rt.block_on(running).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
