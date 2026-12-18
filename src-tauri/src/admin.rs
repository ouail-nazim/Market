// Company, stores and registers.
use crate::auth::Ctx;
use crate::db::{user_err, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

// Posts (PCs, browsers, phones) and the register each one is bound to.
#[path = "device.rs"]
pub mod device;

#[derive(Serialize, Deserialize, Default)]
pub struct Company {
    pub name: String,
    pub legal_form: Option<String>,
    pub capital: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub rc: Option<String>,
    pub nif: Option<String>,
    pub nis: Option<String>,
    pub ai: Option<String>,
}

pub fn get_company(conn: &Connection) -> Result<Company> {
    Ok(conn
        .query_row(
            "SELECT name, legal_form, capital, address, phone, email, rc, nif, nis, ai FROM company WHERE id = 1",
            [],
            |r| {
                Ok(Company {
                    name: r.get(0)?,
                    legal_form: r.get(1)?,
                    capital: r.get(2)?,
                    address: r.get(3)?,
                    phone: r.get(4)?,
                    email: r.get(5)?,
                    rc: r.get(6)?,
                    nif: r.get(7)?,
                    nis: r.get(8)?,
                    ai: r.get(9)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

pub fn save_company(conn: &Connection, ctx: &Ctx, c: &Company) -> Result<()> {
    if c.name.trim().is_empty() {
        return user_err("name_required");
    }
    // NIF and NIS are 15 digits, the article d'imposition 11, on Algerian documents.
    for (value, len, code) in [(&c.nif, 15, "nif_format"), (&c.nis, 15, "nis_format"), (&c.ai, 11, "ai_format")] {
        if let Some(v) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            if v.len() != len || !v.chars().all(|ch| ch.is_ascii_digit()) {
                return user_err(code);
            }
        }
    }
    conn.execute(
        "INSERT INTO company (id, name, legal_form, capital, address, phone, email, rc, nif, nis, ai)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT (id) DO UPDATE SET name = ?1, legal_form = ?2, capital = ?3, address = ?4, phone = ?5,
           email = ?6, rc = ?7, nif = ?8, nis = ?9, ai = ?10",
        params![c.name.trim(), c.legal_form, c.capital, c.address, c.phone, c.email, c.rc, c.nif, c.nis, c.ai],
    )?;
    ctx.audit(conn, "company.update", 1, serde_json::to_value(c).unwrap_or(Value::Null))
}

#[derive(Serialize, Deserialize)]
pub struct Store {
    pub id: Option<i64>,
    pub name: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub active: bool,
}

pub fn list_stores(conn: &Connection) -> Result<Vec<Store>> {
    let mut stmt = conn.prepare("SELECT id, name, address, phone, active FROM store ORDER BY active DESC, id")?;
    let rows = stmt.query_map([], |r| {
        Ok(Store { id: r.get(0)?, name: r.get(1)?, address: r.get(2)?, phone: r.get(3)?, active: r.get(4)? })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn save_store(conn: &Connection, ctx: &Ctx, s: &Store) -> Result<i64> {
    if s.name.trim().is_empty() {
        return user_err("name_required");
    }
    let tx = conn.unchecked_transaction()?;
    let id = match s.id {
        Some(id) => {
            if !s.active {
                let others: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM store WHERE active = 1 AND id != ?1",
                    [id],
                    |r| r.get(0),
                )?;
                if others == 0 {
                    return user_err("last_store");
                }
            }
            tx.execute(
                "UPDATE store SET name = ?1, address = ?2, phone = ?3, active = ?4 WHERE id = ?5",
                params![s.name.trim(), s.address, s.phone, s.active, id],
            )?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO store (name, address, phone, active) VALUES (?1, ?2, ?3, ?4)",
                params![s.name.trim(), s.address, s.phone, s.active],
            )?;
            let id = tx.last_insert_rowid();
            tx.execute("INSERT INTO register (store_id, name) VALUES (?1, 'Caisse 1')", [id])?;
            // Admins see every store.
            tx.execute(
                "INSERT OR IGNORE INTO user_store (user_id, store_id)
                 SELECT u.id, ?1 FROM app_user u JOIN role r ON r.id = u.role_id WHERE r.code = 'admin'",
                [id],
            )?;
            id
        }
    };
    ctx.audit(&tx, if s.id.is_some() { "store.update" } else { "store.create" }, id,
              json!({ "name": s.name.trim(), "active": s.active }))?;
    tx.commit()?;
    Ok(id)
}

#[derive(Serialize, Deserialize)]
pub struct Register {
    pub id: Option<i64>,
    pub store_id: i64,
    pub name: String,
    pub active: bool,
}

// A register as listed, with the names of the posts bound to it (not revoked).
#[derive(Serialize)]
pub struct RegisterRow {
    #[serde(flatten)]
    pub register: Register,
    pub posts: Vec<String>,
}

pub fn list_registers(conn: &Connection) -> Result<Vec<RegisterRow>> {
    let mut stmt = conn.prepare(
        "SELECT r.id, r.store_id, r.name, r.active,
                (SELECT json_group_array(d.name) FROM device d WHERE d.register_id = r.id AND d.status != 'revoked')
         FROM register r ORDER BY r.store_id, r.name",
    )?;
    let rows = stmt.query_map([], |r| {
        let posts: String = r.get(4)?;
        Ok(RegisterRow {
            register: Register { id: r.get(0)?, store_id: r.get(1)?, name: r.get(2)?, active: r.get(3)? },
            posts: serde_json::from_str(&posts).unwrap_or_default(),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn save_register(conn: &Connection, ctx: &Ctx, reg: &Register) -> Result<i64> {
    let name = reg.name.trim();
    if name.is_empty() {
        return user_err("name_required");
    }
    let clash = conn
        .query_row(
            "SELECT 1 FROM register WHERE store_id = ?1 AND name = ?2 AND id != ?3",
            params![reg.store_id, name, reg.id.unwrap_or(0)],
            |_| Ok(()),
        )
        .optional()?;
    if clash.is_some() {
        return user_err("name_taken");
    }
    let id = match reg.id {
        Some(id) => {
            conn.execute(
                "UPDATE register SET store_id = ?1, name = ?2, active = ?3 WHERE id = ?4",
                params![reg.store_id, name, reg.active, id],
            )?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO register (store_id, name, active) VALUES (?1, ?2, ?3)",
                params![reg.store_id, name, reg.active],
            )?;
            conn.last_insert_rowid()
        }
    };
    ctx.audit(conn, if reg.id.is_some() { "register.update" } else { "register.create" }, id,
              json!({ "store_id": reg.store_id, "name": name, "active": reg.active }))?;
    Ok(id)
}

// ---------- backups ----------

// The file of the open database; empty for an in-memory one.
fn db_file(conn: &Connection) -> Result<std::path::PathBuf> {
    let path: String = conn.query_row("SELECT file FROM pragma_database_list WHERE name = 'main'", [], |r| r.get(0))?;
    if path.is_empty() {
        return user_err("no_database_file");
    }
    Ok(path.into())
}

fn default_backup_dir(conn: &Connection) -> Result<std::path::PathBuf> {
    let file = db_file(conn)?;
    Ok(file.parent().map(|d| d.join("backups")).unwrap_or_else(|| "backups".into()))
}

// A consistent copy of the whole database (VACUUM INTO), taken while the tills keep selling.
// `dir`: a folder of the server computer (a USB key…); by default `backups` next to the database.
pub fn backup_create(conn: &Connection, ctx: &Ctx, dir: Option<&str>) -> Result<Value> {
    let dir = match dir.map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => {
            let d = std::path::PathBuf::from(d);
            if !d.is_dir() {
                return user_err("backup_folder_missing");
            }
            d
        }
        None => {
            let d = default_backup_dir(conn)?;
            std::fs::create_dir_all(&d).map_err(|e| crate::db::Error::User(format!("backup_failed:{e}")))?;
            d
        }
    };
    let name = format!("supermarche-{}.db", crate::db::local_now().format("%Y-%m-%d-%H%M%S"));
    let file = dir.join(&name);
    if file.exists() {
        return user_err("backup_exists");
    }
    conn.execute("VACUUM INTO ?1", [file.to_string_lossy()])
        .map_err(|e| crate::db::Error::User(format!("backup_failed:{e}")))?;
    let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    let path = file.to_string_lossy().to_string();
    ctx.audit(conn, "backup.create", &name, json!({ "file": path, "size": size }))?;
    Ok(json!({ "file": path, "size": size }))
}

// The database file and the copies of the default folder, newest first.
pub fn backup_list(conn: &Connection) -> Result<Value> {
    let dir = default_backup_dir(conn)?;
    let mut files: Vec<(String, u64)> = std::fs::read_dir(&dir)
        .map(|it| {
            it.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    let size = e.metadata().ok().filter(|m| m.is_file())?.len();
                    (name.starts_with("supermarche-") && name.ends_with(".db")).then_some((name, size))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(json!({
        "database": db_file(conn)?.to_string_lossy(),
        "folder": dir.to_string_lossy(),
        "files": files.iter().map(|(n, s)| json!({ "name": n, "size": s })).collect::<Vec<_>>(),
    }))
}

// The copy taken just before a restore, so the restore itself can be undone.
fn backup_before_restore(conn: &Connection, dir: &std::path::Path) -> Result<String> {
    let name = format!("supermarche-{}-before-restore.db", crate::db::local_now().format("%Y-%m-%d-%H%M%S"));
    let file = dir.join(&name);
    if file.exists() {
        return user_err("backup_exists");
    }
    conn.execute("VACUUM INTO ?1", [file.to_string_lossy()])
        .map_err(|e| crate::db::Error::User(format!("backup_failed:{e}")))?;
    Ok(name)
}

fn check_password(conn: &Connection, user_id: i64, password: &str) -> Result<()> {
    use argon2::{Argon2, PasswordHash, PasswordVerifier};
    let hash: Option<String> = conn.query_row("SELECT password_hash FROM app_user WHERE id = ?1", [user_id], |r| r.get(0))?;
    let ok = hash.as_deref().and_then(|h| PasswordHash::new(h).ok())
        .is_some_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok());
    if ok { Ok(()) } else { user_err("wrong_password") }
}

// A copy of this shop's database, of this version or an older one (migrated after the restore).
fn check_backup(file: &std::path::Path, version: i64) -> Result<()> {
    use rusqlite::OpenFlags;
    let bad = |_| crate::db::Error::User("backup_invalid".into());
    let copy = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(bad)?;
    let check: String = copy.query_row("PRAGMA quick_check", [], |r| r.get(0)).map_err(bad)?;
    let their: i64 = copy.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(bad)?;
    let shop: bool = copy
        .query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'company') AND EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'app_user')",
                   [], |r| r.get(0))
        .map_err(bad)?;
    if check != "ok" || !shop || their < 1 {
        return user_err("backup_invalid");
    }
    if their > version {
        return user_err("backup_newer");
    }
    Ok(())
}

// Copies every page of `file` into the open database with SQLite's online backup, on the connection
// the server (or the desktop app) already holds: nothing to reopen, and the swap is all or nothing.
// The callers hold the only connection behind a mutex, which is what rusqlite's `&mut` restore asks for.
fn copy_into(conn: &Connection, file: &std::path::Path) -> Result<()> {
    use rusqlite::ffi;
    let src = Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let main = c"main";
    // SAFETY: both handles stay open for the whole copy, and the destination is not used meanwhile.
    let rc = unsafe {
        let b = ffi::sqlite3_backup_init(conn.handle(), main.as_ptr(), src.handle(), main.as_ptr());
        if b.is_null() {
            ffi::sqlite3_errcode(conn.handle())
        } else {
            let step = ffi::sqlite3_backup_step(b, -1);
            let finish = ffi::sqlite3_backup_finish(b);
            if step == ffi::SQLITE_DONE { finish } else { step }
        }
    };
    if rc != ffi::SQLITE_OK {
        return user_err(format!("restore_failed:{rc}"));
    }
    Ok(())
}

// Puts a backup of the default folder back in place of the database, after a copy of the current one.
// Every session ends: everybody logs in again on the restored data.
pub fn backup_restore(conn: &Connection, ctx: &Ctx, name: &str, password: &str) -> Result<Value> {
    check_password(conn, ctx.user_id, password)?;
    let dir = default_backup_dir(conn)?;
    let listed = backup_list(conn)?["files"].as_array().is_some_and(|f| f.iter().any(|x| x["name"] == name));
    if !listed {
        return user_err("not_found");
    }
    let file = dir.join(name);
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    check_backup(&file, version)?;
    let before = backup_before_restore(conn, &dir)?;
    copy_into(conn, &file)?;
    crate::db::migrate(conn)?;
    crate::auth::ensure_roles(conn)?;
    conn.execute("DELETE FROM auth_session", [])?;
    let user = conn
        .query_row("SELECT id FROM app_user WHERE id = ?1", [ctx.user_id], |r| r.get::<_, i64>(0))
        .optional()?;
    let store = match ctx.store_id {
        Some(s) => conn.query_row("SELECT id FROM store WHERE id = ?1", [s], |r| r.get::<_, i64>(0)).optional()?,
        None => None,
    };
    crate::auth::audit(conn, user, store, "backup.restore", Some(name.to_string()), json!({ "before": before }), None)?;
    Ok(json!({ "restored": name, "before": before }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{session, setup, SetupInput};

    #[test]
    fn company_legal_ids_are_checked() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&conn).unwrap();
        crate::auth::ensure_roles(&conn).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Test".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        let admin = session(&conn, out["token"].as_str().unwrap()).unwrap();
        let mut c = Company { name: "Test".into(), nif: Some("000116001234567".into()), nis: Some("000116019876543".into()),
                              ai: Some("16010123456".into()), ..Default::default() };
        save_company(&conn, &admin, &c).unwrap();
        c.nis = Some("12345".into());
        assert!(matches!(save_company(&conn, &admin, &c), Err(crate::db::Error::User(e)) if e == "nis_format"));
        c.nis = None;
        c.ai = Some("1601012345A".into());
        assert!(matches!(save_company(&conn, &admin, &c), Err(crate::db::Error::User(e)) if e == "ai_format"));
    }

    #[test]
    fn backup_copies_the_database_and_lists_it() {
        let dir = std::env::temp_dir().join(format!("sm-backup-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let conn = crate::db::open(&dir.join("shop.db")).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Test".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        let admin = session(&conn, out["token"].as_str().unwrap()).unwrap();
        let made = backup_create(&conn, &admin, None).unwrap();
        let file = std::path::PathBuf::from(made["file"].as_str().unwrap());
        assert!(file.starts_with(dir.join("backups")));
        let copy = Connection::open(&file).unwrap();
        let name: String = copy.query_row("SELECT name FROM company", [], |r| r.get(0)).unwrap();
        assert_eq!(name, "Test");
        let list = backup_list(&conn).unwrap();
        assert_eq!(list["files"].as_array().unwrap().len(), 1);
        assert!(matches!(backup_create(&conn, &admin, Some("/no/such/folder")), Err(crate::db::Error::User(c)) if c == "backup_folder_missing"));
        let logged: i64 = conn.query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'backup.create'", [], |r| r.get(0)).unwrap();
        assert_eq!(logged, 1);
        drop(copy);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_puts_a_backup_back_after_a_copy_of_today() {
        let dir = std::env::temp_dir().join(format!("sm-restore-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let conn = crate::db::open(&dir.join("shop.db")).unwrap();
        let out = setup(&conn, &SetupInput {
            company_name: "Avant".into(), store_name: "Magasin".into(), admin_name: "Admin".into(),
            login: "admin".into(), password: "secret123".into(), pin: "1234".into(),
        })
        .unwrap();
        let token = out["token"].as_str().unwrap().to_string();
        let admin = session(&conn, &token).unwrap();
        let made = backup_create(&conn, &admin, None).unwrap();
        let name = std::path::Path::new(made["file"].as_str().unwrap()).file_name().unwrap().to_string_lossy().to_string();
        save_company(&conn, &admin, &Company { name: "Après".into(), ..Default::default() }).unwrap();
        let code = |r: Result<Value>| match r { Err(crate::db::Error::User(c)) => c, other => panic!("{other:?}") };

        assert_eq!(code(backup_restore(&conn, &admin, &name, "wrong")), "wrong_password");
        assert_eq!(code(backup_restore(&conn, &admin, "../shop.db", "secret123")), "not_found");
        std::fs::write(dir.join("backups").join("supermarche-broken.db"), b"not a database").unwrap();
        assert_eq!(code(backup_restore(&conn, &admin, "supermarche-broken.db", "secret123")), "backup_invalid");
        std::fs::remove_file(dir.join("backups").join("supermarche-broken.db")).unwrap();

        let done = backup_restore(&conn, &admin, &name, "secret123").unwrap();
        assert_eq!(get_company(&conn).unwrap().name, "Avant");
        assert!(session(&conn, &token).is_err(), "everybody logs in again");
        let logged: i64 = conn.query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'backup.restore'", [], |r| r.get(0)).unwrap();
        assert_eq!(logged, 1);
        // The copy taken before the restore holds the data it replaced.
        let before = dir.join("backups").join(done["before"].as_str().unwrap());
        let copy = Connection::open(&before).unwrap();
        let name_before: String = copy.query_row("SELECT name FROM company", [], |r| r.get(0)).unwrap();
        assert_eq!(name_before, "Après");
        drop(copy);
        // The restored database is a working one: written to and read again from the file.
        save_company(&conn, &admin, &Company { name: "Encore".into(), ..Default::default() }).unwrap();
        drop(conn);
        let again = crate::db::open(&dir.join("shop.db")).unwrap();
        assert_eq!(get_company(&again).unwrap().name, "Encore");
        drop(again);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
