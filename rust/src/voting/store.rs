//! Where the voting state is kept: an encrypted database of its own, in the
//! folder `<wallet.db>.votes`.
//!
//! It names the wallet's notes and how it voted, so it is SQLCipher, keyed
//! with random bytes kept in the wallet, which is itself encrypted when it
//! has a password. Versions before it kept the state in the plain file
//! `<wallet.db>.voting`, which is encrypted into the store and deleted
//! (#1795).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context as _, Result};
use rusqlite::{Connection, OptionalExtension as _};
use sqlx::SqliteConnection;
use zcash_voting::prelude::{VotingDb, VotingError};

/// The wallet property holding the store's key: 32 random bytes in hex.
const KEY_PROP: &str = "voting_db_key";

/// How long to wait for another program that has the plain file open.
const PLAIN_BUSY_TIMEOUT: Duration = Duration::from_millis(500);

/// The folder that holds the voting store of the wallet at `wallet`.
pub fn store_dir(wallet: &Path) -> PathBuf {
    with_suffix(wallet, ".votes")
}

/// The voting store of the wallet at `wallet`.
pub fn store_path(wallet: &Path) -> PathBuf {
    store_dir(wallet).join("store.db")
}

/// The plain file older versions kept the voting state in, and its WAL
/// companions. They exist after an unclean shutdown.
fn plain_files(wallet: &Path) -> [PathBuf; 3] {
    let plain = VotingDb::wallet_sidecar_path(wallet);
    [
        with_suffix(&plain, "-wal"),
        with_suffix(&plain, "-shm"),
        plain,
    ]
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(suffix);
    PathBuf::from(path)
}

/// The store's key, created with the store. A store whose key is not in the
/// wallet is an error: a new key could not open it.
pub async fn store_key(connection: &mut SqliteConnection, wallet: &Path) -> Result<String> {
    // Looked at before the key, which is always saved before the store.
    let exists = store_path(wallet).exists();
    if let Some(key) = crate::db::get_prop(connection, KEY_PROP).await? {
        return Ok(key);
    }
    anyhow::ensure!(!exists, "the wallet does not have the key of the voting data");
    // Two first opens at once must agree on the key.
    sqlx::query("INSERT OR IGNORE INTO props(key, value) VALUES (?, ?)")
        .bind(KEY_PROP)
        .bind(hex::encode(rand::random::<[u8; 32]>()))
        .execute(&mut *connection)
        .await?;
    crate::db::get_prop(connection, KEY_PROP)
        .await?
        .context("the key of the voting data was not saved")
}

/// Opens a connection to the store, creating the store if it is missing,
/// and encrypting the plain file of an older version into it first.
pub fn open_connection(wallet: &Path, key: &str) -> Result<Connection, VotingError> {
    // The switch from the plain file is one at a time.
    static OPENING: Mutex<()> = Mutex::new(());
    let _opening = OPENING.lock().unwrap_or_else(PoisonError::into_inner);

    let path = store_path(wallet);
    std::fs::create_dir_all(store_dir(wallet)).map_err(|e| io_error("create the folder", &e))?;
    let [_, _, plain] = plain_files(wallet);
    if !path.exists() && plain.exists() {
        encrypt(&plain, &path, key)?;
    }

    let conn = Connection::open(&path)?;
    use_key(&conn, key)?;
    // Only now that the store is known to open: it wins over a plain file
    // left by an interrupted switch, or made by an older version since.
    if plain.exists() {
        remove_plain(wallet).map_err(|e| io_error("delete the unencrypted file", &e))?;
    }
    Ok(conn)
}

/// Keys the connection and reads from it: a wrong key shows at the first
/// read, not when it is set.
fn use_key(conn: &Connection, key: &str) -> Result<(), VotingError> {
    // A SQLite without SQLCipher would ignore the key.
    let cipher: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |row| row.get(0))
        .optional()?;
    if cipher.is_none() {
        return Err(VotingError::Storage {
            message: "SQLCipher is not available".to_string(),
        });
    }
    conn.pragma_update(None, "key", raw_key(key))?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
    Ok(())
}

/// The form in which SQLCipher takes the bytes as the key itself, rather
/// than as a password to derive one from.
fn raw_key(key: &str) -> String {
    format!("x'{key}'")
}

/// Copies the plain database at `plain` into a new encrypted one at `store`,
/// which appears only when it is complete.
fn encrypt(plain: &Path, store: &Path, key: &str) -> Result<(), VotingError> {
    let staged = with_suffix(store, ".new");
    let _ = std::fs::remove_file(&staged);

    let conn = Connection::open(plain)?;
    conn.busy_timeout(PLAIN_BUSY_TIMEOUT)?;
    // Leaving WAL mode takes in what the WAL holds, and is refused while
    // another program has the file open; then nobody else gets in.
    conn.query_row("PRAGMA main.locking_mode = EXCLUSIVE", [], |_| Ok(()))?;
    let mode: String = conn.query_row("PRAGMA main.journal_mode = DELETE", [], |row| row.get(0))?;
    if !mode.eq_ignore_ascii_case("delete") {
        return Err(VotingError::DbBusy {
            message: "another program has the voting data open".to_string(),
        });
    }
    conn.execute_batch("BEGIN EXCLUSIVE; COMMIT;")?;

    conn.execute(
        "ATTACH DATABASE ?1 AS store KEY ?2",
        [&staged.to_string_lossy().into_owned(), &raw_key(key)],
    )?;
    conn.query_row("SELECT sqlcipher_export('store')", [], |_| Ok(()))?;
    // Not part of the export, and what the voting crate's migrations go by.
    let version: i64 = conn.query_row("PRAGMA main.user_version", [], |row| row.get(0))?;
    conn.execute_batch(&format!("PRAGMA store.user_version = {version}; DETACH DATABASE store;"))?;
    std::fs::rename(&staged, store).map_err(|e| io_error("save the encrypted copy", &e))
}

fn io_error(what: &str, error: &std::io::Error) -> VotingError {
    VotingError::Storage {
        message: format!("cannot {what}: {error}"),
    }
}

/// Encrypts the plain file of an older version, if the wallet has one.
pub async fn encrypt_plain(connection: &mut SqliteConnection, wallet: &Path) -> Result<()> {
    let [_, _, plain] = plain_files(wallet);
    if !plain.exists() {
        return Ok(());
    }
    let key = store_key(connection, wallet).await?;
    let wallet = wallet.to_path_buf();
    tokio::task::spawn_blocking(move || open_connection(&wallet, &key)).await??;
    Ok(())
}

/// Deletes the voting state of the wallet at `wallet`, and its key: the
/// next open starts a new store.
pub async fn erase(connection: &mut SqliteConnection, wallet: &Path) -> Result<()> {
    remove(wallet)?;
    sqlx::query("DELETE FROM props WHERE key = ?")
        .bind(KEY_PROP)
        .execute(connection)
        .await?;
    Ok(())
}

/// Deletes the voting state of the wallet at `wallet`, if it has any.
pub fn remove(wallet: &Path) -> Result<()> {
    let dir = store_dir(wallet);
    match std::fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(e).with_context(|| format!("Cannot delete {}", dir.display()));
        }
        _ => {}
    }
    remove_plain(wallet).context("Cannot delete the unencrypted voting data")
}

fn remove_plain(wallet: &Path) -> std::io::Result<()> {
    for file in plain_files(wallet) {
        match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// Moves the voting state of the wallet at `old` to sit next to `new`. A WAL
/// left behind would hold commits the renamed file no longer has.
pub fn rename(old: &Path, new: &Path) -> Result<()> {
    let folder = (store_dir(old), store_dir(new));
    let plain = plain_files(old).into_iter().zip(plain_files(new));
    for (from, to) in std::iter::once(folder).chain(plain) {
        if from.exists() {
            std::fs::rename(&from, &to)
                .with_context(|| format!("Cannot move {} to {}", from.display(), to.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::coin::Coin;
    use crate::voting::sidecar::{store_problem, VotingSidecar};
    use zcash_voting::prelude::{Network, RoundParams};

    const ROUND: &str = "0101010101010101010101010101010101010101010101010101010101010101";

    /// A wallet in a folder of its own, removed on drop.
    struct Wallet {
        dir: PathBuf,
        path: PathBuf,
        coin: Coin,
    }

    impl Drop for Wallet {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    async fn open(path: &Path) -> Coin {
        Coin::new(None)
            .open_database(path.to_string_lossy().into_owned(), None)
            .await
            .unwrap()
    }

    async fn wallet() -> Wallet {
        let dir = std::env::temp_dir().join(format!("zkool-votes-{:x}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("wallet.db");
        let coin = open(&path).await;
        Wallet { dir, path, coin }
    }

    impl Wallet {
        fn plain(&self) -> PathBuf {
            VotingDb::wallet_sidecar_path(&self.path)
        }

        async fn key(&self) -> Option<String> {
            let mut connection = self.coin.get_connection().await.unwrap();
            crate::db::get_prop(&mut connection, KEY_PROP).await.unwrap()
        }

        async fn rounds(&self) -> Vec<String> {
            let store = VotingSidecar::open(&self.coin, "wallet".into()).await.unwrap();
            store
                .run(|db| Ok(db.list_rounds()?.into_iter().map(|r| r.round_id).collect()))
                .await
                .unwrap()
        }

        /// The file of an older version, with a round in it.
        fn write_plain(&self) {
            add_round(&VotingDb::open_wallet_sidecar(&self.path, "wallet").unwrap());
        }
    }

    fn add_round(db: &VotingDb) {
        let params = RoundParams {
            vote_round_id: ROUND.to_string(),
            snapshot_height: 1000,
            ea_pk: vec![0xEA; 32],
            nc_root: vec![0xAA; 32],
            nullifier_imt_root: vec![0xBB; 32],
        };
        db.create_round(Network::Mainnet, &params, None).unwrap();
    }

    fn starts_plain(path: &Path) -> bool {
        std::fs::read(path).unwrap().starts_with(b"SQLite format 3")
    }

    #[tokio::test]
    async fn the_store_is_made_on_first_use_and_needs_its_key() {
        let w = wallet().await;
        assert!(!store_dir(&w.path).exists() && !w.plain().exists());
        assert_eq!(w.key().await, None, "opening a wallet makes no store");

        assert!(w.rounds().await.is_empty());
        let key = w.key().await.unwrap();
        assert_eq!(hex::decode(&key).unwrap().len(), 32);
        let path = store_path(&w.path);
        assert!(!starts_plain(&path));

        let readable = |key: Option<String>| {
            let conn = Connection::open(&path).unwrap();
            if let Some(key) = key {
                conn.pragma_update(None, "key", raw_key(&key)).unwrap();
            }
            conn.query_row("SELECT count(*) FROM rounds", [], |_| Ok(())).is_ok()
        };
        assert!(readable(Some(key)));
        assert!(!readable(None));
        assert!(!readable(Some("00".repeat(32))));
    }

    #[tokio::test]
    async fn opening_a_wallet_encrypts_its_plain_file() {
        let w = wallet().await;
        w.write_plain();
        assert!(starts_plain(&w.plain()));
        let version = |conn: &Connection| -> i64 {
            conn.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap()
        };
        let before = version(&Connection::open(w.plain()).unwrap());

        open(&w.path).await;
        assert!(plain_files(&w.path).iter().all(|file| !file.exists()));
        assert!(!starts_plain(&store_path(&w.path)));
        let conn = open_connection(&w.path, &w.key().await.unwrap()).unwrap();
        assert_eq!(version(&conn), before);
        drop(conn);
        assert_eq!(w.rounds().await, [ROUND]);
    }

    /// Commits still in the WAL, as a killed app leaves them, are taken.
    #[tokio::test]
    async fn the_wal_of_the_plain_file_is_not_lost() {
        let w = wallet().await;
        let db = VotingDb::open_wallet_sidecar(&w.path, "wallet").unwrap();
        db.conn().execute_batch("PRAGMA wal_autocheckpoint = 0").unwrap();
        add_round(&db);
        // Copied while open: a clean close would empty the WAL.
        let files = plain_files(&w.path).map(|file| (std::fs::read(&file).unwrap(), file));
        drop(db);
        for (bytes, file) in files {
            if !file.to_string_lossy().ends_with("-shm") {
                std::fs::write(file, bytes).unwrap();
            }
        }
        assert_eq!(w.rounds().await, [ROUND]);
    }

    #[tokio::test]
    async fn an_interrupted_switch_recovers() {
        // Stopped while copying: the unfinished copy is not taken for a store.
        let w = wallet().await;
        w.write_plain();
        std::fs::create_dir_all(store_dir(&w.path)).unwrap();
        std::fs::write(with_suffix(&store_path(&w.path), ".new"), b"half a copy").unwrap();
        assert_eq!(w.rounds().await, [ROUND]);

        // Stopped before the delete, or an older version was used since: the
        // store wins.
        drop(VotingDb::open_wallet_sidecar(&w.path, "wallet").unwrap());
        assert!(w.plain().exists());
        open(&w.path).await;
        assert!(!w.plain().exists());
        assert_eq!(w.rounds().await, [ROUND]);
    }

    #[tokio::test]
    async fn voting_data_that_cannot_be_read_is_told_and_can_be_erased() {
        let w = wallet().await;
        std::fs::write(w.plain(), vec![7; 8192]).unwrap();
        open(&w.path).await;
        assert!(w.plain().exists(), "the wallet opens, and the file is left alone");
        let problem = store_problem(&w.coin).await.unwrap().unwrap();
        assert!(!problem.in_use, "{problem:?}");
        assert!(problem.message.contains("wallet.db.votes"), "{problem:?}");

        let mut connection = w.coin.get_connection().await.unwrap();
        erase(&mut connection, &w.path).await.unwrap();
        drop(connection);
        assert_eq!(store_problem(&w.coin).await.unwrap(), None);
        assert!(w.rounds().await.is_empty());
    }

    #[tokio::test]
    async fn a_store_without_its_key_gets_no_new_one() {
        let w = wallet().await;
        w.rounds().await;
        let mut connection = w.coin.get_connection().await.unwrap();
        sqlx::query("DELETE FROM props WHERE key = ?")
            .bind(KEY_PROP)
            .execute(&mut *connection)
            .await
            .unwrap();
        drop(connection);
        open(&w.path).await;
        let problem = store_problem(&w.coin).await.unwrap().unwrap();
        assert!(!problem.in_use && problem.message.contains("does not have the key"), "{problem:?}");
        assert_eq!(w.key().await, None);
        assert!(store_path(&w.path).exists());
    }

    #[tokio::test]
    async fn a_plain_file_in_use_is_not_a_damaged_one() {
        let w = wallet().await;
        w.write_plain();
        let other = Connection::open(w.plain()).unwrap();
        other.query_row("SELECT count(*) FROM rounds", [], |_| Ok(())).unwrap();
        open(&w.path).await;
        let problem = store_problem(&w.coin).await.unwrap().unwrap();
        assert!(problem.in_use, "{problem:?}");
        assert!(w.plain().exists() && !store_path(&w.path).exists());
        drop(other);
        assert_eq!(w.rounds().await, [ROUND]);
    }
}
