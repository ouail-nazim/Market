// Updates without internet: a copy of the database before the migrations of a new version,
// and the versions a till compares with the server's before it may sell.
use crate::db::{Error, Result};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BACKUP_PREFIX: &str = "supermarche-avant-mise-a-jour-";
const KEEP: usize = 5;

// Public: the login screen and every till call it before anyone logs in.
pub fn server_info(conn: &Connection) -> Result<Value> {
    let schema: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let st = crate::api::licence::status(conn)?;
    Ok(json!({
        "version": APP_VERSION,
        "schema": schema,
        "licence": {
            "mode": st.mode, "state": st.state, "blocked": st.blocked, "expiry": st.expiry,
            "days_left": st.days_left, "grace_end": st.grace_end, "clock_warning": st.clock_warning,
            "vendor_contact": st.vendor_contact,
            "client": st.licence.as_ref().map(|l| l.client.clone()),
            "shop": st.licence.as_ref().map(|l| l.shop.clone()),
        },
    }))
}

// Called by db::open before migrating: an existing database (user_version > 0) that this version
// will migrate is copied to backups/ first; the last 5 such copies are kept.
// The name starts with "supermarche-" so Admin › Sauvegarde lists it and can restore it.
pub fn backup_before_migrations(conn: &Connection, db_file: &Path, latest: i64) -> Result<Option<PathBuf>> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version == 0 || version >= latest {
        return Ok(None);
    }
    let dir = db_file.parent().map(|d| d.join("backups")).unwrap_or_else(|| "backups".into());
    let failed = |e: String| Error::User(format!("pre_update_backup_failed:{e}"));
    std::fs::create_dir_all(&dir).map_err(|e| failed(e.to_string()))?;
    let stamp = crate::db::local_now().format("%Y-%m-%d-%H%M%S");
    let file = dir.join(format!("{BACKUP_PREFIX}{APP_VERSION}-{stamp}.db"));
    if !file.exists() {
        conn.execute("VACUUM INTO ?1", [file.to_string_lossy()]).map_err(|e| failed(e.to_string()))?;
    }
    let mut old: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&dir)
        .map_err(|e| failed(e.to_string()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(BACKUP_PREFIX))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    old.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    for (_, path) in old.iter().skip(KEEP) {
        let _ = std::fs::remove_file(path);
    }
    Ok(Some(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_database_is_copied_before_migrating_and_5_copies_are_kept() {
        let dir = std::env::temp_dir().join(format!("sm-update-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("backups")).unwrap();
        let path = dir.join("shop.db");
        // A new database is not copied: nothing to keep.
        let conn = Connection::open(&path).unwrap();
        assert!(backup_before_migrations(&conn, &path, 3).unwrap().is_none());
        conn.execute_batch("CREATE TABLE t (x INTEGER); INSERT INTO t VALUES (7); PRAGMA user_version = 2;").unwrap();
        // Up to date: no copy.
        assert!(backup_before_migrations(&conn, &path, 2).unwrap().is_none());
        for i in 0..6 {
            std::fs::write(dir.join("backups").join(format!("{BACKUP_PREFIX}0.0.{i}-2026-01-0{}-000000.db", i + 1)), b"old").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        std::fs::write(dir.join("backups").join("supermarche-2026-01-01-000000.db"), b"manual").unwrap();
        let copy = backup_before_migrations(&conn, &path, 3).unwrap().expect("a copy");
        let check = Connection::open(&copy).unwrap();
        assert_eq!(check.query_row("SELECT x FROM t", [], |r| r.get::<_, i64>(0)).unwrap(), 7);
        assert_eq!(check.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
        let names: Vec<String> = std::fs::read_dir(dir.join("backups")).unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        assert_eq!(names.iter().filter(|n| n.starts_with(BACKUP_PREFIX)).count(), KEEP);
        assert!(names.contains(&copy.file_name().unwrap().to_string_lossy().to_string()));
        // the oldest automatic copies went, the manual backup stays
        assert!(!names.iter().any(|n| n.contains("0.0.0-") || n.contains("0.0.1-")));
        assert!(names.contains(&"supermarche-2026-01-01-000000.db".to_string()));
        drop(check);
        drop(conn);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
