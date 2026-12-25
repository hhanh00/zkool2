//! Transparent scan through Transparent PIR (#1788): the accounts' stored
//! addresses are looked up without naming them, and what the engine finds
//! is recorded through the chain log, as the public scan records it.
//!
//! The wallet's tables stay the source of truth. The engine's store only
//! remembers what it already retrieved, so the next pass asks for less; its
//! events are written again on every pass, which the chain log takes as
//! repeats.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use anyhow::{anyhow, bail, Result};
use sqlx::{Connection as _, SqliteConnection};
use tokio_util::sync::CancellationToken;
use tracing::debug;
use zakura_pir_client::transparent::engine::{
    Anchor, ScriptEntry, ScriptOrigin, StoredEvent, TableKey, WalletStore as _,
};
use zakura_pir_protocol::transparent::events::{FeeState, TransactionMetadata, TransparentEvent};
use zakura_pir_protocol::transparent::filter::LookupKey;
use zcash_address::unified::PqP2shReceiver;
use zcash_keys::address::TransparentReceiver;
use zcash_script::script::Evaluable as _;
use zcash_transparent::bundle::OutPoint;

use super::chain_log::{self, NoteKey, NoteRow, SpendRow, TransactionRow};
use super::BlockHeader;
use crate::account::get_birth_height;
use crate::api::coin::{Coin, Network};
use crate::net::pir::{server_url, PirMode};
use crate::net::transparent_pir::{
    display_hash, existing_store_key, open_store, pass, remove_store, rollback_store, store_key,
    Exchange, OnAttempt, Pass, WalletChain,
};
use crate::pay::plan::get_transparent_receiver;
use crate::transparent_keys::post_quantum_start;

/// The transparent addresses could not be looked up privately, and nothing
/// was asked publicly instead: a public lookup shows the server which
/// addresses are the wallet's, so only the user can ask for one, each time
/// (#1800).
#[derive(Debug, thiserror::Error)]
#[error("Cannot look up transparent addresses privately: {reason}")]
pub struct PrivateLookupFailed {
    pub reason: String,
    /// The setting leaves the choice of a public lookup to the user; Always
    /// does not.
    pub can_go_public: bool,
}

impl PrivateLookupFailed {
    pub(crate) fn new(mode: PirMode, error: &anyhow::Error) -> Self {
        Self {
            reason: format!("{error:#}"),
            can_go_public: mode == PirMode::WhenPossible,
        }
    }
}

/// How one run looks the transparent addresses up under the setting `mode`,
/// `public` being the user's agreement to a public lookup for that run.
/// Always has no such choice.
pub(crate) fn run_mode(mode: PirMode, public: bool) -> PirMode {
    match mode {
        PirMode::WhenPossible if public => PirMode::Off,
        mode => mode,
    }
}

/// How long one request may take. Setup blobs are megabytes, over Tor too.
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// The scripts of the accounts' stored addresses, and whose each one is.
#[derive(Default)]
pub(crate) struct Scripts {
    pub entries: Vec<ScriptEntry>,
    /// By table key: the account and address row of each script.
    pub owners: HashMap<Vec<u8>, Vec<(u32, u32)>>,
    /// By account: its birth height. What came before it is not the
    /// account's history, as with the public lookup.
    pub births: HashMap<u32, u32>,
}

impl Scripts {
    /// Every stored address of `accounts`, each required from its account's
    /// birth; a post-quantum one from NU8 too, and not at all before NU8 is
    /// known, since nothing can have paid it.
    pub async fn load(
        network: &Network,
        connection: &mut SqliteConnection,
        accounts: &[u32],
    ) -> Result<Self> {
        let mut required: BTreeMap<Vec<u8>, (TableKey, u64)> = BTreeMap::new();
        let mut scripts = Self::default();
        let nu8 = post_quantum_start(network).map(u64::from);
        for &account in accounts {
            let birth = get_birth_height(&mut *connection, account).await?;
            scripts.births.insert(account, birth);
            let birth = u64::from(birth);
            let rows: Vec<(u32, String)> = sqlx::query_as(
                "SELECT id_taddress, address FROM transparent_address_accounts
                 WHERE account = ?1 ORDER BY scope, dindex",
            )
            .bind(account)
            .fetch_all(&mut *connection)
            .await?;
            for (id_taddress, address) in rows {
                let Some((key, from)) = key_of(network, &address, birth, nu8)? else {
                    continue;
                };
                let bytes = key.as_slice().to_vec();
                scripts.owners.entry(bytes.clone()).or_default().push((account, id_taddress));
                // A script two accounts share is required from the earlier birth.
                let entry = required.entry(bytes).or_insert((key, from));
                entry.1 = entry.1.min(from);
            }
        }
        scripts.entries = required
            .into_values()
            .map(|(script, required_from)| ScriptEntry {
                script,
                origin: ScriptOrigin::Derived,
                required_from,
            })
            .collect();
        Ok(scripts)
    }
}

/// The table key `address` is looked up under, and the height its history
/// is needed from: `from`, or NU8 for a post-quantum address. `None` for a
/// post-quantum address before NU8 is known: nothing can have paid it.
fn key_of(
    network: &Network,
    address: &str,
    from: u64,
    nu8: Option<u64>,
) -> Result<Option<(TableKey, u64)>> {
    let (key, from) = match get_transparent_receiver(network, address)? {
        TransparentReceiver::Legacy(address) => (LookupKey::legacy(address.script().to_bytes()), from),
        TransparentReceiver::PqP2sh(receiver) => {
            let Some(nu8) = nu8 else { return Ok(None) };
            (pq_lookup_key(&receiver), from.max(nu8))
        }
    };
    let key = TableKey::try_from(key).map_err(|error| anyhow!("{error}"))?;
    Ok(Some((key, from)))
}

/// Which of `addresses` have a history from `from` through `end`, looked
/// up through Transparent PIR for the sweep of `account`. They join the
/// store's scripts, which later passes keep covering.
pub(crate) async fn used_addresses(
    c: &Coin,
    connection: &mut SqliteConnection,
    account: u32,
    addresses: &[String],
    from: u32,
    end: &BlockHeader,
    on_attempt: OnAttempt,
    cancel: CancellationToken,
) -> Result<HashSet<String>> {
    let network = c.network();
    let nu8 = post_quantum_start(&network).map(u64::from);
    let mut by_key = HashMap::new();
    let mut entries = vec![];
    for address in addresses {
        let Some((key, required_from)) = key_of(&network, address, u64::from(from), nu8)? else {
            continue;
        };
        by_key.insert(key.as_slice().to_vec(), address.clone());
        entries.push(ScriptEntry {
            script: key,
            origin: ScriptOrigin::Derived,
            required_from,
        });
    }
    if entries.is_empty() {
        return Ok(HashSet::new());
    }
    let events = retrieve(c, connection, &[account], &entries, end, end, on_attempt, cancel).await?;
    Ok(events
        .iter()
        .filter(|stored| stored.event.height() <= end.height)
        .filter_map(|stored| by_key.get(&stored.script).cloned())
        .collect())
}

/// The key a post-quantum receiver is looked up under: output format 0,
/// then the receiver's scheme and commitment (ZIP 273).
fn pq_lookup_key(receiver: &PqP2shReceiver) -> LookupKey {
    let bytes = receiver.to_bytes();
    LookupKey::pq(0, bytes[0], *receiver.commitment())
}

/// What the engine found for the scripts of a range's accounts, to be
/// recorded once the shielded scan of the range has run.
pub(crate) struct Lookup {
    scripts: Scripts,
    events: Vec<StoredEvent>,
}

/// Look up the transparent history of `accounts` through `range_end`. `tip`
/// is the height the run syncs to, with its header: the chain the engine
/// may rely on ends there. Runs before the shielded scan of the range, so
/// the scan stores the headers of [`Lookup::heights`] from its own blocks.
pub(crate) async fn transparent_pir_lookup(
    c: &Coin,
    connection: &mut SqliteConnection,
    accounts: &[u32],
    range_end: &BlockHeader,
    tip: &BlockHeader,
    on_attempt: OnAttempt,
    cancel: CancellationToken,
) -> Result<Lookup> {
    let scripts = Scripts::load(&c.network(), connection, accounts).await?;
    let events = if scripts.entries.is_empty() {
        vec![]
    } else {
        retrieve(c, connection, accounts, &scripts.entries, range_end, tip, on_attempt, cancel).await?
    };
    debug!("transparent PIR: {} events for {} scripts", events.len(), scripts.entries.len());
    Ok(Lookup { scripts, events })
}

impl Lookup {
    /// The heights from `start` through `end` that have something to
    /// record, each with the accounts it is recorded for.
    pub fn heights(&self, start: u32, end: u32) -> BTreeMap<u32, Vec<u32>> {
        let mut heights: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for stored in &self.events {
            let height = stored.event.height();
            if !(start..=end).contains(&height) {
                continue;
            }
            for &(account, _) in self.scripts.owners.get(&stored.script).into_iter().flatten() {
                let owed = self.scripts.births.get(&account).is_none_or(|birth| height >= *birth);
                let accounts = heights.entry(height).or_default();
                if owed && !accounts.contains(&account) {
                    accounts.push(account);
                }
            }
        }
        heights.retain(|_, accounts| !accounts.is_empty());
        heights
    }

    /// Record it through `range_end`, then move the accounts' transparent
    /// checkpoint there.
    pub async fn record(
        &self,
        connection: &mut SqliteConnection,
        accounts: &[u32],
        range_end: u32,
    ) -> Result<()> {
        record_events(connection, &self.scripts, &self.events, range_end).await?;
        let mut db_tx = connection.begin().await?;
        for &account in accounts {
            chain_log::checkpoint(&mut db_tx, account, 0, range_end).await?;
        }
        db_tx.commit().await?;
        Ok(())
    }
}

/// Passes until the engine has covered every script, on a blocking thread;
/// returns every event its store holds.
#[allow(clippy::too_many_arguments)]
async fn retrieve(
    c: &Coin,
    connection: &mut SqliteConnection,
    accounts: &[u32],
    entries: &[ScriptEntry],
    range_end: &BlockHeader,
    tip: &BlockHeader,
    on_attempt: OnAttempt,
    cancel: CancellationToken,
) -> Result<Vec<StoredEvent>> {
    let key = store_key(connection).await?;
    let server = server_url(connection).await?;
    let mut known = BTreeMap::new();
    for &account in accounts {
        let headers: Vec<(u32, Vec<u8>)> =
            sqlx::query_as("SELECT height, hash FROM headers WHERE account = ?1 AND height <= ?2")
                .bind(account)
                .bind(tip.height)
                .fetch_all(&mut *connection)
                .await?;
        for (height, hash) in headers {
            known.insert(u64::from(height), display_hash(&hash));
        }
    }
    known.insert(u64::from(range_end.height), display_hash(&range_end.hash));
    let handle = tokio::runtime::Handle::current();
    let coin = c.clone();
    let chain = WalletChain::new(
        c.network(),
        Box::new(move || {
            let coin = coin.clone();
            Box::pin(async move { coin.sync_client().await })
        }),
        Anchor {
            height: u64::from(tip.height),
            hash: display_hash(&tip.hash),
        },
        known,
        on_attempt,
        handle.clone(),
        cancel.clone(),
    );
    let exchange = Exchange::new(c.route(REQUEST_TIMEOUT)?, &server, handle, cancel.clone());
    let target = Anchor {
        height: u64::from(range_end.height),
        hash: display_hash(&range_end.hash),
    };
    let db_path = PathBuf::from(&c.db_filepath);
    let entries = entries.to_vec();
    tokio::task::spawn_blocking(move || {
        let mut store = open_store(&db_path, &key)?;
        loop {
            if cancel.is_cancelled() {
                bail!("Sync canceled");
            }
            match pass(&mut store, &exchange, &chain, entries.clone(), &target) {
                Ok(Pass::Complete) => break,
                Ok(Pass::More) => {}
                // A block that could not be checked is the cause of
                // whatever the pass ended with.
                Err(e) => return Err(chain.failure().map_or(e, |failure| anyhow!(failure))),
            }
        }
        Ok(store.events()?)
    })
    .await?
}

/// After the user rewound `account` to `point`, or reset it when `None`:
/// the store forgets what it found above the point, or all of it, so the
/// addresses are read from the server again rather than from the store.
pub(crate) async fn forget_above(
    c: &Coin,
    connection: &mut SqliteConnection,
    account: u32,
    point: Option<u32>,
) -> Result<()> {
    let db_path = PathBuf::from(&c.db_filepath);
    let rollback = match point {
        None => None,
        Some(height) => {
            let Some(key) = existing_store_key(connection).await? else {
                return Ok(());
            };
            let hash = chain_log::header_hash(connection, account, height)
                .await?
                .ok_or_else(|| anyhow!("no header at the rewind point {height}"))?;
            let anchor = Anchor {
                height: u64::from(height),
                hash: display_hash(&hash),
            };
            Some((key, anchor))
        }
    };
    tokio::task::spawn_blocking(move || match rollback {
        Some((key, anchor)) => rollback_store(&db_path, &key, &anchor),
        None => remove_store(&db_path),
    })
    .await?
}

/// Record what the engine found for the accounts' scripts, up to `end`:
/// the receives first, so a spend finds the note it spends.
pub(crate) async fn record_events(
    connection: &mut SqliteConnection,
    scripts: &Scripts,
    events: &[StoredEvent],
    end: u32,
) -> Result<()> {
    let mut events: Vec<_> = events
        .iter()
        .filter_map(|stored| {
            let owners = scripts.owners.get(&stored.script)?;
            let (height, spend) = match &stored.event {
                TransparentEvent::Receive(receive) => (receive.height, false),
                TransparentEvent::Spend(spend) => (spend.height, true),
            };
            (height <= end).then_some((spend, height, owners, &stored.event))
        })
        .collect();
    events.sort_by_key(|(spend, height, ..)| (*spend, *height));

    let mut db_tx = connection.begin().await?;
    let mut touched = BTreeSet::new();
    for (_, height, owners, event) in events {
        for &(account, id_taddress) in owners {
            if scripts.births.get(&account).is_some_and(|birth| height < *birth) {
                continue;
            }
            match event {
                TransparentEvent::Receive(receive) => {
                    let txid = receive.txid.0;
                    record_at(&mut db_tx, account, &txid, receive.height).await?;
                    let (id_tx, _) = chain_log::transaction_ref(&mut db_tx, account, &txid).await?;
                    record_fee(&mut db_tx, id_tx, receive.metadata).await?;
                    touched.insert((account, id_tx));
                    let nf = chain_log::outpoint_key(&OutPoint::new(txid, receive.output_index));
                    chain_log::record_note(
                        &mut db_tx,
                        account,
                        &NoteRow {
                            id_tx,
                            height: receive.height,
                            pool: 0,
                            nullifier: &nf,
                            value: receive.value as i64,
                            taddress: Some(id_taddress),
                            ..Default::default()
                        },
                    )
                    .await?;
                }
                TransparentEvent::Spend(spend) => {
                    let nf = chain_log::outpoint_key(&OutPoint::new(
                        spend.spent_txid.0,
                        spend.spent_output_index,
                    ));
                    let Some((id_note, amount)) =
                        chain_log::find_note(&mut db_tx, account, NoteKey::Nullifier(&nf)).await?
                    else {
                        continue;
                    };
                    let txid = spend.spending_txid.0;
                    record_at(&mut db_tx, account, &txid, spend.height).await?;
                    let (id_tx, _) = chain_log::transaction_ref(&mut db_tx, account, &txid).await?;
                    record_fee(&mut db_tx, id_tx, spend.metadata).await?;
                    touched.insert((account, id_tx));
                    chain_log::record_spend(
                        &mut db_tx,
                        account,
                        &SpendRow {
                            note: NoteKey::Id(id_note),
                            id_tx,
                            height: spend.height,
                            pool: 0,
                            value: -amount,
                        },
                    )
                    .await?;
                }
            }
        }
    }
    // A transparent transaction with no shielded part has every detail the
    // wallet shows when nothing left the account: a payment received, which
    // spends nothing of it, or a transfer to itself, whose spends are its
    // change and its published fee. No memo, the recipient is the account.
    // Only once every event is in: a spend with change has a receive too.
    for (account, id_tx) in touched {
        let (complete,): (bool,) = sqlx::query_as(
            "SELECT NOT t.details
                AND NOT EXISTS(SELECT 1 FROM spends WHERE tx = t.id_tx AND pool <> 0)
                AND NOT EXISTS(SELECT 1 FROM notes WHERE tx = t.id_tx AND pool <> 0)
                AND NOT EXISTS(SELECT 1 FROM outputs WHERE tx = t.id_tx AND pool <> 0)
                AND (NOT EXISTS(SELECT 1 FROM spends WHERE tx = t.id_tx)
                    OR (t.fee > 0 AND -(SELECT SUM(value) FROM spends WHERE tx = t.id_tx)
                        = COALESCE((SELECT SUM(value) FROM notes WHERE tx = t.id_tx), 0) + t.fee))
             FROM transactions t WHERE t.id_tx = ?1 AND t.account = ?2",
        )
        .bind(id_tx)
        .bind(account)
        .fetch_one(&mut *db_tx)
        .await?;
        if complete {
            crate::memo::store_summary(&mut db_tx, id_tx, true).await?;
        }
    }
    db_tx.commit().await?;
    Ok(())
}

/// Record the transaction `txid` of `account` at `height`, with the time of
/// the block there when the account holds its header: the scan stores it
/// for a height of the range. Otherwise it has no time until its details
/// are fetched: a block asked for by its height would tell the server
/// where the transaction is.
async fn record_at(
    connection: &mut SqliteConnection,
    account: u32,
    txid: &[u8; 32],
    height: u32,
) -> Result<()> {
    let time: Option<u32> =
        sqlx::query_scalar("SELECT time FROM headers WHERE account = ?1 AND height = ?2")
            .bind(account)
            .bind(height)
            .fetch_optional(&mut *connection)
            .await?;
    let time = time.unwrap_or_default();
    chain_log::record_transaction(connection, account, &TransactionRow::chain(txid, height, time))
        .await?;
    if time != 0 {
        chain_log::set_block_time(connection, account, height, time, true).await?;
    }
    Ok(())
}

/// The fee the server published with an event. The details of a
/// transaction found this way are not fetched by id unless the user asks,
/// so this is where its fee comes from.
async fn record_fee(
    connection: &mut SqliteConnection,
    id_tx: u32,
    metadata: Option<TransactionMetadata>,
) -> Result<()> {
    if let Some(TransactionMetadata {
        fee: FeeState::Exact(fee),
        ..
    }) = metadata
    {
        chain_log::set_transaction_fee(connection, id_tx, fee).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pay::plan::tests::assembly::paid;
    use zakura_pir_protocol::transparent::events::{ReceiveEvent, SpendEvent, Txid};

    fn regtest() -> Network {
        crate::api::coin::Coin::new(Some(2)).network()
    }

    /// An account born at 300 with the paid address as its only one.
    async fn wallet() -> Result<SqliteConnection> {
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        crate::db::create_schema(&mut db).await?;
        sqlx::query(
            "INSERT INTO accounts(id_account, name, aindex, dindex, def_dindex, birth, position,
                use_internal, hidden, saved, hw)
             VALUES (1, 'a', 0, 0, 0, 300, 1, FALSE, FALSE, FALSE, 0)",
        )
        .execute(&mut db)
        .await?;
        sqlx::query(
            "INSERT INTO transparent_address_accounts(account, scope, dindex, pk, address)
             VALUES (1, 0, 0, x'00', ?)",
        )
        .bind(paid().0)
        .execute(&mut db)
        .await?;
        Ok(db)
    }

    /// The user's rewind rolls the store back to the point it went back
    /// to; a reset deletes the store; a wallet without one is left alone.
    #[tokio::test]
    async fn a_rewind_rolls_the_store_back_and_a_reset_deletes_it() -> Result<()> {
        use crate::net::transparent_pir::store_dir;
        let dir = std::env::temp_dir().join(format!("zkool_pir_forget_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let db_path = dir.join("wallet.db");
        let c = Coin::new(Some(2))
            .open_database(db_path.to_string_lossy().into_owned(), None)
            .await?;
        let mut db = c.get_connection().await?;
        forget_above(&c, &mut db, 1, Some(310)).await?;
        assert!(!store_dir(&db_path).exists(), "no key, no store");

        let key = store_key(&mut db).await?;
        let hash = |height: u32| [height as u8; 32];
        let mut store = open_store(&db_path, &key)?;
        let top = Anchor {
            height: 400,
            hash: display_hash(&hash(400)),
        };
        store.commit_anchor(&top, 400, 400)?;
        drop(store);
        sqlx::query("INSERT INTO headers(account, height, hash, time) VALUES (1, 310, ?, 0)")
            .bind(hash(310).to_vec())
            .execute(&mut *db)
            .await?;
        forget_above(&c, &mut db, 1, Some(310)).await?;
        let store = open_store(&db_path, &key)?;
        let anchor = store.anchor()?.unwrap();
        assert_eq!((anchor.height, anchor.hash), (310, display_hash(&hash(310))));
        drop(store);

        forget_above(&c, &mut db, 1, None).await?;
        assert!(!store_dir(&db_path).exists());
        Ok(())
    }

    fn stored(script: &[u8], event: TransparentEvent) -> StoredEvent {
        StoredEvent {
            script: script.to_vec(),
            event,
            shard_id: 0,
            revision_digest: String::new(),
        }
    }

    fn receive(height: u32, tx: u8, value: u64) -> TransparentEvent {
        TransparentEvent::Receive(ReceiveEvent {
            metadata: None,
            height,
            txid: Txid([tx; 32]),
            transaction_index: 1,
            output_index: 0,
            value,
            coinbase: false,
            pq: false,
        })
    }

    fn spend(height: u32, tx: u8, spent: u8) -> TransparentEvent {
        TransparentEvent::Spend(SpendEvent {
            metadata: None,
            height,
            spending_txid: Txid([tx; 32]),
            transaction_index: 1,
            input_index: 0,
            spent_txid: Txid([spent; 32]),
            spent_output_index: 0,
            pq: false,
        })
    }

    /// A payment received is complete as recorded; one that spends the
    /// account's coins, change included, still lacks its recipient.
    #[tokio::test]
    async fn a_payment_received_needs_no_more_details() -> Result<()> {
        let mut db = wallet().await?;
        let scripts = Scripts::load(&regtest(), &mut db, &[1]).await?;
        let ours = scripts.entries[0].script.as_slice().to_vec();
        let events = [
            stored(&ours, receive(310, 1, 1_000)),
            stored(&ours, spend(320, 2, 1)),
            stored(&ours, receive(320, 2, 400)),
        ];
        record_events(&mut db, &scripts, &events, 370).await?;
        let txs: Vec<(Vec<u8>, bool, Option<u8>, i64)> = sqlx::query_as(
            "SELECT txid, details, tpe, value FROM transactions WHERE account = 1 ORDER BY height",
        )
        .fetch_all(&mut db)
        .await?;
        assert_eq!(
            txs,
            [(vec![1; 32], true, Some(1), 1_000), (vec![2; 32], false, None, 0)]
        );
        Ok(())
    }

    /// `event` with its published fee.
    fn with_fee(event: TransparentEvent, fee: u64) -> TransparentEvent {
        let metadata = Some(TransactionMetadata {
            fee: FeeState::Exact(fee),
            transparent_input_count: 1,
            has_shielded_components: false,
        });
        match event {
            TransparentEvent::Receive(r) => TransparentEvent::Receive(ReceiveEvent { metadata, ..r }),
            TransparentEvent::Spend(s) => TransparentEvent::Spend(SpendEvent { metadata, ..s }),
        }
    }

    /// A transfer to the account itself is complete as recorded: its
    /// change and its fee are all it spends.
    #[tokio::test]
    async fn a_transfer_to_itself_needs_no_more_details() -> Result<()> {
        let mut db = wallet().await?;
        let scripts = Scripts::load(&regtest(), &mut db, &[1]).await?;
        let ours = scripts.entries[0].script.as_slice().to_vec();
        let events = [
            stored(&ours, receive(310, 1, 1_000)),
            stored(&ours, with_fee(spend(320, 2, 1), 10)),
            stored(&ours, with_fee(receive(320, 2, 990), 10)),
        ];
        record_events(&mut db, &scripts, &events, 370).await?;
        let (details, tpe): (bool, Option<u8>) =
            sqlx::query_as("SELECT details, tpe FROM transactions WHERE txid = ?")
                .bind(vec![2u8; 32])
                .fetch_one(&mut db)
                .await?;
        assert!(details);
        assert_eq!(tpe, Some(12), "a transparent self-transfer");
        Ok(())
    }

    /// What happened before the account's birth is not recorded, as the
    /// public lookup does not ask for it.
    #[tokio::test]
    async fn nothing_before_the_birth_is_recorded() -> Result<()> {
        let mut db = wallet().await?;
        let scripts = Scripts::load(&regtest(), &mut db, &[1]).await?;
        let ours = scripts.entries[0].script.as_slice().to_vec();
        let events = [
            stored(&ours, receive(290, 1, 1_000)),
            stored(&ours, spend(295, 2, 1)),
            stored(&ours, receive(300, 3, 2_000)),
        ];
        record_events(&mut db, &scripts, &events, 370).await?;
        let heights: Vec<u32> =
            sqlx::query_scalar("SELECT height FROM transactions WHERE account = 1")
                .fetch_all(&mut db)
                .await?;
        assert_eq!(heights, [300]);
        Ok(())
    }

    /// A transaction takes its time from the header the scan stored at its
    /// height; with none there, it has no time rather than an asked-for one.
    #[tokio::test]
    async fn a_transaction_takes_the_time_of_the_stored_header() -> Result<()> {
        let mut db = wallet().await?;
        let scripts = Scripts::load(&regtest(), &mut db, &[1]).await?;
        let ours = scripts.entries[0].script.as_slice().to_vec();
        sqlx::query("INSERT INTO headers(account, height, hash, time) VALUES (1, 310, x'00', 1234)")
            .execute(&mut db)
            .await?;
        let events = [stored(&ours, receive(310, 1, 1_000)), stored(&ours, receive(320, 2, 2_000))];
        record_events(&mut db, &scripts, &events, 370).await?;
        let times: Vec<(u32, u32)> =
            sqlx::query_as("SELECT height, time FROM transactions WHERE account = 1 ORDER BY height")
                .fetch_all(&mut db)
                .await?;
        assert_eq!(times, [(310, 1234), (320, 0)]);
        Ok(())
    }

    /// The heights the scan stores headers for: those of the range with
    /// something to record, for the accounts it is recorded for.
    #[tokio::test]
    async fn the_heights_to_record_are_those_of_the_range_from_the_birth() -> Result<()> {
        let mut db = wallet().await?;
        let scripts = Scripts::load(&regtest(), &mut db, &[1]).await?;
        let ours = scripts.entries[0].script.as_slice().to_vec();
        let lookup = Lookup {
            events: vec![
                stored(&ours, receive(290, 1, 1_000)),
                stored(&ours, receive(310, 2, 1_000)),
                stored(&ours, spend(320, 3, 2)),
                stored(&ours, receive(320, 3, 500)),
                stored(&ours, receive(400, 4, 1_000)),
                stored(b"another script", receive(330, 5, 1_000)),
            ],
            scripts,
        };
        let heights = lookup.heights(280, 370);
        assert_eq!(heights, BTreeMap::from([(310, vec![1]), (320, vec![1])]));
        Ok(())
    }

    /// The fee published with an event is the transaction's fee.
    #[tokio::test]
    async fn the_published_fee_is_the_transactions_fee() -> Result<()> {
        let mut db = wallet().await?;
        let scripts = Scripts::load(&regtest(), &mut db, &[1]).await?;
        let ours = scripts.entries[0].script.as_slice().to_vec();
        let TransparentEvent::Receive(paid) = receive(310, 1, 1_000) else { unreachable!() };
        let metadata = TransactionMetadata {
            fee: FeeState::Exact(10_000),
            transparent_input_count: 1,
            has_shielded_components: false,
        };
        let event = TransparentEvent::Receive(ReceiveEvent {
            metadata: Some(metadata),
            ..paid
        });
        record_events(&mut db, &scripts, &[stored(&ours, event)], 370).await?;
        let fee: i64 = sqlx::query_scalar("SELECT fee FROM transactions WHERE account = 1")
            .fetch_one(&mut db)
            .await?;
        assert_eq!(fee, 10_000);
        Ok(())
    }

    /// Every stored address is a script, required from its account's birth.
    #[tokio::test]
    async fn the_stored_addresses_are_the_scripts() -> Result<()> {
        let mut db = wallet().await?;
        let scripts = Scripts::load(&regtest(), &mut db, &[1]).await?;
        let [entry] = &scripts.entries[..] else {
            panic!("one script expected");
        };
        assert_eq!(entry.required_from, 300);
        assert_eq!(scripts.owners.get(entry.script.as_slice()), Some(&vec![(1, 1)]));
        Ok(())
    }

    /// Adds a post-quantum address of the test seed to the account.
    async fn add_pq_address(db: &mut SqliteConnection, network: &Network) -> Result<String> {
        let source = crate::transparent_keys::tests::seed_source();
        let addr = source.derive(network, crate::transparent_keys::PQ_SCOPE, 0).await?;
        sqlx::query(
            "INSERT INTO transparent_address_accounts(account, scope, dindex, pk, address)
             VALUES (1, ?, 0, ?, ?)",
        )
        .bind(crate::transparent_keys::PQ_SCOPE)
        .bind(&addr.pk)
        .bind(&addr.address)
        .execute(&mut *db)
        .await?;
        Ok(addr.address)
    }

    /// A post-quantum address is looked up under its post-quantum key, from
    /// NU8 at the earliest.
    #[tokio::test]
    async fn a_post_quantum_address_is_a_post_quantum_key_from_nu8() -> Result<()> {
        let network = regtest();
        let nu8 = post_quantum_start(&network).expect("NU8 on regtest");
        let mut db = wallet().await?;
        let address = add_pq_address(&mut db, &network).await?;
        let scripts = Scripts::load(&network, &mut db, &[1]).await?;
        let TransparentReceiver::PqP2sh(receiver) = get_transparent_receiver(&network, &address)?
        else {
            panic!("a post-quantum address");
        };
        let key = TableKey::try_from(pq_lookup_key(&receiver)).unwrap();
        let entry = scripts
            .entries
            .iter()
            .find(|entry| entry.script == key)
            .expect("the post-quantum key");
        assert_eq!(entry.required_from, u64::from(nu8).max(300));
        assert_eq!(scripts.owners.get(key.as_slice()), Some(&vec![(1, 2)]));
        // The table key is the post-quantum namespace, not a script.
        assert_eq!(key.as_slice()[..2], [0x6a, 0]);
        Ok(())
    }

    /// On Mainnet a post-quantum address of an older account is looked up
    /// from NU8, where its coins can begin.
    #[tokio::test]
    async fn a_mainnet_post_quantum_address_is_looked_up_from_nu8() -> Result<()> {
        let network = Network::Main;
        let nu8 = post_quantum_start(&network).expect("NU8 on Mainnet");
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        crate::db::create_schema(&mut db).await?;
        sqlx::query(
            "INSERT INTO accounts(id_account, name, aindex, dindex, def_dindex, birth, position,
                use_internal, hidden, saved, hw)
             VALUES (1, 'a', 0, 0, 0, 3000000, 1, FALSE, FALSE, FALSE, 0)",
        )
        .execute(&mut db)
        .await?;
        add_pq_address(&mut db, &network).await?;
        let scripts = Scripts::load(&network, &mut db, &[1]).await?;
        let [entry] = &scripts.entries[..] else {
            panic!("one post-quantum key expected");
        };
        assert_eq!(entry.required_from, u64::from(nu8));
        Ok(())
    }

    /// A receive is a note of the address, and a spend of it spends it;
    /// events above the range and of other scripts are left alone, and
    /// writing the same events again changes nothing.
    #[tokio::test]
    async fn events_are_recorded_as_notes_and_spends() -> Result<()> {
        let mut db = wallet().await?;
        let scripts = Scripts::load(&regtest(), &mut db, &[1]).await?;
        let ours = scripts.entries[0].script.as_slice().to_vec();
        let events = [
            // The spend first: the writer orders them.
            stored(&ours, spend(320, 2, 1)),
            stored(&ours, receive(310, 1, 1_000)),
            stored(&ours, receive(400, 3, 2_000)),
            stored(b"another script", receive(315, 4, 3_000)),
        ];
        for _ in 0..2 {
            record_events(&mut db, &scripts, &events, 370).await?;
        }

        let notes: Vec<(u32, i64, u32, u32)> =
            sqlx::query_as("SELECT pool, value, height, taddress FROM notes WHERE account = 1")
                .fetch_all(&mut db)
                .await?;
        assert_eq!(notes, [(0, 1_000, 310, 1)]);
        let spends: Vec<(u32, i64)> =
            sqlx::query_as("SELECT height, value FROM spends WHERE account = 1")
                .fetch_all(&mut db)
                .await?;
        assert_eq!(spends, [(320, -1_000)]);
        let txs: Vec<(Vec<u8>, u32)> =
            sqlx::query_as("SELECT txid, height FROM transactions WHERE account = 1 ORDER BY height")
                .fetch_all(&mut db)
                .await?;
        assert_eq!(txs, [(vec![1; 32], 310), (vec![2; 32], 320)]);
        Ok(())
    }
}
