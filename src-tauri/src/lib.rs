pub mod admin;
pub mod api;
pub mod auth;
pub mod business;
pub mod catalog;
pub mod customer;
pub mod db;
pub mod demo;
pub mod demo_phone;
pub mod demo_shops;
pub mod purchase;
pub mod reports;
pub mod reservation;
pub mod sav;
pub mod serial;
pub mod server;
pub mod shop;
pub mod sheet;
pub mod station;
pub mod stock;
pub mod till;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use server::Shared;
use station::{Role, StationConfig};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

// The desktop app. The window always calls `call`: on the server PC it runs on the local database (the
// same connection the embedded HTTP server uses), on a till or office PC it is sent to the server over HTTP.
const TRAY: &str = "main";

#[derive(Clone, Default, Serialize)]
struct ServerStatus {
    running: bool,
    http_urls: Vec<String>,
    https_urls: Vec<String>,
    error: Option<String>,
    warnings: Vec<String>,
}

struct Station {
    data_dir: PathBuf,
    config: Mutex<StationConfig>,
    db: Mutex<Option<Shared>>,
    stop: Mutex<Option<tokio::sync::watch::Sender<bool>>>,
    status: Mutex<ServerStatus>,
}

enum Target {
    Local(Shared),
    Remote(String),
}

impl Station {
    fn config(&self) -> StationConfig {
        self.config.lock().unwrap().clone()
    }

    fn db(&self) -> Result<Shared, String> {
        let mut db = self.db.lock().unwrap();
        if let Some(conn) = &*db {
            return Ok(conn.clone());
        }
        let conn = db::open(&self.data_dir.join("supermarche.db")).map_err(|e| e.to_string())?;
        let conn = Arc::new(Mutex::new(conn));
        *db = Some(conn.clone());
        Ok(conn)
    }

    fn target(&self) -> Result<Target, String> {
        let c = self.config();
        match c.role {
            Some(Role::Server) => Ok(Target::Local(self.db()?)),
            Some(Role::Client) => c
                .server
                .as_deref()
                .and_then(|s| station::base_url(s, c.http_port))
                .map(Target::Remote)
                .ok_or_else(|| "station_not_set".into()),
            None => Err("station_not_set".into()),
        }
    }

    fn stop_server(&self) -> bool {
        let was = self.stop.lock().unwrap().take().map(|tx| tx.send(true)).is_some();
        *self.status.lock().unwrap() = ServerStatus::default();
        was
    }
}

#[tauri::command]
async fn call(station: State<'_, Station>, cmd: String, args: Value, token: Option<String>) -> Result<Value, String> {
    let target = station.target()?;
    tauri::async_runtime::spawn_blocking(move || match target {
        Target::Local(conn) => api::dispatch(&conn.lock().unwrap(), token.as_deref(), &cmd, &args).map_err(|e| e.to_string()),
        Target::Remote(base) => station::forward(&base, token.as_deref(), &cmd, &args),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct StationInfo {
    config: StationConfig,
    status: ServerStatus,
    hostname: String,
    lan_ips: Vec<String>,
    version: String,
}

fn info(app: &AppHandle) -> StationInfo {
    let station = app.state::<Station>();
    StationInfo {
        config: station.config(),
        status: station.status.lock().unwrap().clone(),
        hostname: server::hostname(),
        lan_ips: server::lan_ips().iter().map(IpAddr::to_string).collect(),
        version: app.package_info().version.to_string(),
    }
}

#[tauri::command]
fn station_get(app: AppHandle) -> StationInfo {
    info(&app)
}

#[derive(Deserialize)]
struct StationChoice {
    role: Role,
    server: Option<String>,
    kind: Option<String>,
    http_port: Option<u16>,
    https: Option<bool>,
    https_port: Option<u16>,
}

#[tauri::command]
async fn station_set(app: AppHandle, choice: StationChoice) -> Result<StationInfo, String> {
    let station = app.state::<Station>();
    let old = station.config();
    let mut new = old.clone();
    new.role = Some(choice.role);
    new.http_port = choice.http_port.unwrap_or(old.http_port);
    new.https = choice.https.unwrap_or(old.https);
    new.https_port = choice.https_port.unwrap_or(old.https_port);
    match choice.role {
        Role::Client => {
            let server = choice.server.unwrap_or_default();
            station::base_url(&server, new.http_port).ok_or("station_bad_address")?;
            new.server = Some(server.trim().to_string());
            new.kind = Some(choice.kind.unwrap_or_else(|| "till".into()));
        }
        Role::Server => new.kind = None,
    }
    station::save(&station.data_dir, &new).map_err(|e| e.to_string())?;
    *station.config.lock().unwrap() = new.clone();
    let ports_changed = (old.http_port, old.https, old.https_port) != (new.http_port, new.https, new.https_port);
    apply_role(&app, old.role != new.role || ports_changed).await;
    Ok(info(&app))
}

/// Checks that a shop server answers at this address; gives its base URL.
#[tauri::command]
async fn station_test(station: State<'_, Station>, server: String) -> Result<String, String> {
    let base = station::base_url(&server, station.config().http_port).ok_or("station_bad_address")?;
    tauri::async_runtime::spawn_blocking(move || {
        let status = station::forward(&base, None, "setup_status", &Value::Null)?;
        if status.get("needs_setup").is_none() {
            return Err("station_not_a_server".to_string());
        }
        Ok(base)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn station_discover(station: State<'_, Station>) -> Result<Vec<server::Found>, String> {
    let port = station.config().http_port;
    tauri::async_runtime::spawn_blocking(move || server::discover(port, Duration::from_millis(1500)))
        .await
        .map_err(|e| e.to_string())
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

async fn start_server(app: &AppHandle) {
    let station = app.state::<Station>();
    if station.stop_server() {
        // Let the old listeners close before the ports are opened again.
        tokio::time::sleep(Duration::from_millis(800)).await;
    }
    let c = station.config();
    let conn = match station.db() {
        Ok(conn) => conn,
        Err(e) => {
            station.status.lock().unwrap().error = Some(e);
            return;
        }
    };
    let resolver = app.asset_resolver();
    let web = server::Web::Embedded(Arc::new(move |path: &str| {
        resolver.get(path.to_string()).map(|a| (a.bytes, a.mime_type))
    }));
    let any = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
    let config = server::Config {
        data_dir: station.data_dir.clone(),
        addr: SocketAddr::new(any, c.http_port),
        https: c.https.then(|| SocketAddr::new(any, c.https_port)),
        web,
        discovery: true,
    };
    let (tx, rx) = tokio::sync::watch::channel(false);
    match server::start(config, conn.clone(), rx).await {
        Ok(started) => {
            println!("Server HTTP {}", started.http_urls.join("  "));
            for w in &started.warnings {
                eprintln!("Server warning: {w}");
            }
            *station.status.lock().unwrap() = ServerStatus {
                running: true,
                http_urls: started.http_urls,
                https_urls: started.https_urls,
                error: None,
                warnings: started.warnings,
            };
            *station.stop.lock().unwrap() = Some(tx);
            tauri::async_runtime::spawn(started.run);
        }
        Err(e) => {
            eprintln!("Server: {e}");
            station.status.lock().unwrap().error = Some(e);
        }
    }
    // The server PC is a post of the shop too, accepted from the start. Older databases without the
    // posts feature answer an error: nothing to do then.
    let hello = json!({
        "device_id": c.device_id,
        "name": server::hostname(),
        "kind": "server",
        "version": app.package_info().version.to_string(),
    });
    let _ = tauri::async_runtime::spawn_blocking(move || api::dispatch(&conn.lock().unwrap(), None, "device_hello", &hello)).await;
}

/// Server role: embedded server, tray icon, start with the session. Client role: none of them.
async fn apply_role(app: &AppHandle, restart: bool) {
    let station = app.state::<Station>();
    let server_role = station.config().role == Some(Role::Server);
    if server_role {
        if restart || station.stop.lock().unwrap().is_none() {
            start_server(app).await;
        }
    } else {
        station.stop_server();
    }
    let autostart = app.autolaunch();
    let result = if server_role { autostart.enable() } else if autostart.is_enabled().unwrap_or(false) { autostart.disable() } else { Ok(()) };
    if let Err(e) = result {
        eprintln!("Autostart: {e}");
    }
    if let Err(e) = refresh_tray(app) {
        eprintln!("Tray: {e}");
    }
    let _ = app.emit("station-changed", ());
}

fn refresh_tray(app: &AppHandle) -> tauri::Result<()> {
    let station = app.state::<Station>();
    if station.config().role != Some(Role::Server) {
        app.remove_tray_by_id(TRAY);
        return Ok(());
    }
    let status = station.status.lock().unwrap().clone();
    // The LAN address (not localhost) is the one the other posts type.
    let url = status.http_urls.iter().find(|u| !u.contains("localhost")).or(status.http_urls.first()).cloned();
    let line = match (&status.error, url) {
        (Some(e), _) => format!("Serveur arrêté : {e}"),
        (None, Some(url)) => format!("Serveur actif : {url}"),
        (None, None) => "Serveur en cours de démarrage".to_string(),
    };
    let menu = MenuBuilder::new(app)
        .item(&MenuItemBuilder::with_id("status", &line).enabled(false).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("open", "Ouvrir").build(app)?)
        .item(&MenuItemBuilder::with_id("station", "Type de poste…").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("quit", "Quitter (arrête le serveur)").build(app)?)
        .build()?;
    let tooltip = format!("Supermarché - {line}");
    if let Some(tray) = app.tray_by_id(TRAY) {
        tray.set_menu(Some(menu))?;
        tray.set_tooltip(Some(&tooltip))?;
        return Ok(());
    }
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip(&tooltip)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "station" => {
                show_main(app);
                let _ = app.emit("station-open", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // First: a second launch (shortcut clicked while the server runs in the tray) shows the open window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::Builder::new().args(["--hidden"]).build())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let config = station::load(&dir);
            // Started with the Windows/Linux session: the server runs in the tray, no window.
            let hidden = config.role == Some(Role::Server) && std::env::args().any(|a| a == "--hidden");
            app.manage(Station {
                data_dir: dir,
                config: Mutex::new(config),
                db: Mutex::new(None),
                stop: Mutex::new(None),
                status: Mutex::new(ServerStatus::default()),
            });
            if !hidden {
                show_main(app.handle());
            }
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move { apply_role(&handle, true).await });
            Ok(())
        })
        .on_window_event(|window, event| {
            // The server PC keeps serving the tills when its window is closed: it goes to the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                if app.state::<Station>().config().role == Some(Role::Server) && app.tray_by_id(TRAY).is_some() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![call, station_get, station_set, station_test, station_discover])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}
