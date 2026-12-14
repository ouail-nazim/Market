pub mod admin;
pub mod api;
pub mod auth;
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
pub mod shop;
pub mod sheet;
pub mod stock;
pub mod till;

use rusqlite::Connection;
use serde_json::Value;
use std::sync::Mutex;
use tauri::{Manager, State};

struct Db(Mutex<Connection>);

#[tauri::command]
fn call(db: State<Db>, cmd: String, args: Value, token: Option<String>) -> db::Result<Value> {
    api::dispatch(&db.0.lock().unwrap(), token.as_deref(), &cmd, &args)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = db::open(&dir.join("supermarche.db"))?;
            app.manage(Db(Mutex::new(conn)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}
