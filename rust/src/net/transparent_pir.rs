//! Transparent address lookups through Transparent PIR (#1788).
//!
//! The engine keeps its own state next to the wallet database, in the
//! folder `<wallet.db>.pir`. That state names the wallet's scripts, so it
//! is encrypted like the wallet database: the store is opened on a
//! connection keyed before its first read.

use std::path::{Path, PathBuf};

use anyhow::{ensure, Context as _, Result};
use rusqlite::Connection;
use zakura_pir_client::transparent::engine_store::SqliteStore;

/// The folder that holds the engine's state for the database at `db_path`.
pub fn store_dir(db_path: &Path) -> PathBuf {
    let mut dir = db_path.as_os_str().to_owned();
    dir.push(".pir");
    PathBuf::from(dir)
}

/// Opens, or creates, the engine's store for the database at `db_path`,
/// encrypted with `key`.
pub fn open_store(db_path: &Path, key: &str) -> Result<SqliteStore> {
    ensure!(!key.is_empty(), "The Transparent PIR store needs a key");
    let dir = store_dir(db_path);
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("Cannot create {}", dir.display()))?;
    let open = || -> Result<SqliteStore> {
        let conn = Connection::open(dir.join("store.db"))?;
        // A SQLite without SQLCipher would ignore the key.
        let cipher: Option<String> = conn
            .query_row("PRAGMA cipher_version", [], |row| row.get(0))
            .ok();
        ensure!(cipher.is_some(), "SQLCipher is not available");
        conn.pragma_update(None, "key", key)?;
        Ok(SqliteStore::from_connection(conn)?)
    };
    open().context("Cannot open the Transparent PIR store")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db_path(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("{name}_{}.db", std::process::id()));
        let _ = std::fs::remove_dir_all(store_dir(&path));
        path
    }

    #[test]
    fn store_sits_next_to_the_database() {
        assert_eq!(
            store_dir(Path::new("/data/zkool.db")),
            PathBuf::from("/data/zkool.db.pir")
        );
    }

    #[test]
    fn store_is_encrypted_with_its_key() {
        let path = db_path("transparent_pir_key");
        drop(open_store(&path, "right key").unwrap());

        let file = std::fs::read(store_dir(&path).join("store.db")).unwrap();
        assert!(!file.starts_with(b"SQLite format 3"));

        assert!(open_store(&path, "wrong key").is_err());
        assert!(open_store(&path, "").is_err());
        let plain = Connection::open(store_dir(&path).join("store.db")).unwrap();
        assert!(plain
            .query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get::<_, i64>(0))
            .is_err());
        drop(plain);
        open_store(&path, "right key").unwrap();
        std::fs::remove_dir_all(store_dir(&path)).unwrap();
    }
}
