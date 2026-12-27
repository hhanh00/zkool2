//! Shielded scan: compact blocks streamed through the warp synchronizer,
//! decrypted with preloaded account keys, and recorded through the chain log
//! one block batch at a time.

use anyhow::Result;
use sqlx::SqliteConnection;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use tokio::sync::mpsc::channel;
use tracing::{debug, info};

use crate::api::coin::Network;
use crate::keys::{OrchardViewingKeys, SaplingViewingKeys};

use crate::Client;
use std::mem;

use super::chain_log::{self, NoteKey, NoteRow, SpendRow, TransactionRow};
use super::fetch::ClientFactory;
use super::{check_witness_consistency, get_heights_without_time, rewind_within, WarpSyncMessage};
use crate::{
    api::sync::SyncProgress,
    lwd::CompactBlock,
    warp::{
        legacy::CommitmentTreeFrontier,
        sync::{warp_sync, PendingOutput, ScanEnd, ScanMessage, SubtreeRoots, SUBTREE_DEPTH},
    },
};
use bincode::config;
use sqlx::{Connection, Sqlite, SqlitePool};

use tokio::sync::mpsc::Sender;
use tokio_stream::wrappers::ReceiverStream;
use zcash_protocol::consensus::{NetworkUpgrade, Parameters};

/// Cache of all per-account key material needed during shielded sync.
/// Preloaded once and shared via Arc between the db_writer and warp_sync tasks.
pub struct AccountKeyCache {
    pub sapling: HashMap<u32, SaplingViewingKeys>,
    pub orchard: HashMap<u32, OrchardViewingKeys>,
}

pub async fn get_compact_block_range(
    network: &Network,
    client: &mut Client,
    start: u32,
    end: u32,
) -> Result<ReceiverStream<Result<CompactBlock>>> {
    let blocks = client.block_range(network, start, end).await?;
    Ok(blocks)
}

pub async fn get_tree_state(
    network: &Network,
    client: &mut Client,
    height: u32,
) -> Result<(
    CommitmentTreeFrontier,
    CommitmentTreeFrontier,
    CommitmentTreeFrontier,
)> {
    let min_height: u32 = network
        .activation_height(zcash_protocol::consensus::NetworkUpgrade::Sapling)
        .unwrap()
        .into();

    if height < min_height {
        return Ok((
            CommitmentTreeFrontier::default(),
            CommitmentTreeFrontier::default(),
            CommitmentTreeFrontier::default(),
        ));
    }

    let (sapling_tree, orchard_tree, ironwood_tree) = client.tree_state(height).await?;

    fn decode_tree_state(tree: &[u8]) -> CommitmentTreeFrontier {
        if tree.is_empty() {
            CommitmentTreeFrontier::default()
        } else {
            CommitmentTreeFrontier::read(tree).unwrap()
        }
    }

    let sapling = decode_tree_state(&sapling_tree);
    let orchard = decode_tree_state(&orchard_tree);
    let ironwood = decode_tree_state(&ironwood_tree);

    Ok((sapling, orchard, ironwood))
}

/// The server's roots of the completed subtrees of each pool's tree (Sapling,
/// Orchard, Ironwood), from the subtree each frontier is in: the scan grafts
/// them instead of hashing those subtrees. None for a pool, or all, where
/// the server does not serve them: those subtrees are hashed as before.
async fn get_subtree_roots(
    client: &mut Client,
    frontiers: [&CommitmentTreeFrontier; 3],
) -> [SubtreeRoots; 3] {
    let mut roots: [SubtreeRoots; 3] = Default::default();
    for (pool, (frontier, roots)) in frontiers.into_iter().zip(roots.iter_mut()).enumerate() {
        let first = (frontier.size() >> SUBTREE_DEPTH) as u32;
        match client.subtree_roots(pool as i32, first).await {
            Ok(found) => *roots = SubtreeRoots { first, roots: found },
            Err(e) => debug!("no subtree roots for pool {pool} from the server: {e:#}"),
        }
    }
    roots
}

/// Preload all Sapling and Orchard account keys from the database.
/// All key derivations happen exactly once, before any sync work starts.
pub async fn preload_account_key_cache(
    connection: &mut SqliteConnection,
) -> Result<AccountKeyCache> {
    let mut sapling = HashMap::new();
    let sapling_rows: Vec<(u32, Option<Vec<u8>>, Option<Vec<u8>>)> =
        sqlx::query_as("SELECT account, xvk, ivk FROM sapling_accounts")
            .fetch_all(&mut *connection)
            .await?;
    for (account, xvk, ivk) in sapling_rows {
        if let Some(keys) = SaplingViewingKeys::from_stored(account, xvk, ivk)? {
            sapling.insert(account, keys);
        }
    }

    let mut orchard = HashMap::new();
    let orchard_rows: Vec<(u32, Option<Vec<u8>>, Option<Vec<u8>>)> =
        sqlx::query_as("SELECT account, xvk, ivk FROM orchard_accounts")
            .fetch_all(&mut *connection)
            .await?;
    for (account, xvk, ivk) in orchard_rows {
        if let Some(keys) = OrchardViewingKeys::from_stored(account, xvk, ivk)? {
            orchard.insert(account, keys);
        }
    }

    Ok(AccountKeyCache { sapling, orchard })
}

/// Resolve the diversifier index from a note's raw diversifier bytes.
/// Pure computation — no DB access, uses the preloaded key cache.
fn resolve_diversifier_index(
    cache: &AccountKeyCache,
    account: u32,
    pool: u8,
    scope: u8,
    diversifier: &[u8],
) -> Option<i64> {
    match pool {
        1 => cache
            .sapling
            .get(&account)
            .and_then(|keys| keys.diversifier_index(scope, diversifier)),
        2 | 3 => cache
            .orchard
            .get(&account)
            .and_then(|keys| keys.diversifier_index(scope, diversifier)),
        _ => None,
    }
}

/// Blocks per `GetBlockRange` request when syncing over the Nym mixnet.
/// A single full-range stream starves the nym-rpc session of reply SURBs
/// and trips its 120s stall watchdog; small chunks keep each stream within
/// one session's budget and commit progress between chunks, so a dropped
/// session only costs the current chunk.
pub const MIXNET_SYNC_CHUNK: u32 = 1000;

/// How a shielded scan of a range ended.
#[derive(Debug, PartialEq, Eq)]
pub enum ShieldedEnd {
    /// The range was scanned, or the scan stopped on a cancel (the caller
    /// reads its token).
    Done,
    /// The block at `detected_at` does not connect to the chain the
    /// accounts hold. The writer rewound every account of the range below
    /// it, each to a height of its own, and nothing above that was kept.
    /// The caller plans again from where the database stands: resuming at
    /// the range's start would skip the blocks between each account's
    /// rewind point and that start, and scan without its notes (#1653).
    Rewound { detected_at: u32 },
}

#[allow(clippy::too_many_arguments)]
pub async fn shielded_sync(
    network: &Network,
    pool: &SqlitePool,
    client: &mut Client,
    accounts: &[(u32, bool)],
    start: u32,
    end: u32,
    tip: u32,
    chunk_size: Option<u32>,
    tx_progress: Sender<SyncProgress>,
    cancel: CancellationToken,
) -> Result<ShieldedEnd> {
    shielded_sync_with(
        network,
        pool,
        client,
        accounts,
        start,
        end,
        tip,
        chunk_size,
        tx_progress,
        cancel,
        None,
        &BTreeMap::new(),
    )
    .await
}

/// [`shielded_sync`], able to open more connections for the block download
/// when `more_clients` is given (see [`super::fetch`]). `headers_for` names,
/// by height, the accounts the scan stores that block's header for: the
/// heights of transactions found through Transparent PIR, recorded after
/// the scan, which sees their blocks anyway (#1788).
#[allow(clippy::too_many_arguments)]
pub async fn shielded_sync_with(
    network: &Network,
    pool: &SqlitePool,
    client: &mut Client,
    accounts: &[(u32, bool)],
    start: u32,
    end: u32,
    tip: u32,
    chunk_size: Option<u32>,
    tx_progress: Sender<SyncProgress>,
    cancel: CancellationToken,
    more_clients: Option<ClientFactory>,
    headers_for: &BTreeMap<u32, Vec<u32>>,
) -> Result<ShieldedEnd> {
    let activation_height: u32 = network
        .activation_height(NetworkUpgrade::Sapling)
        .unwrap()
        .into();
    let start = start.max(activation_height);
    let end = end.max(activation_height);

    let chunk_size = chunk_size.unwrap_or(u32::MAX).max(1);
    let mut chunk_start = start;
    loop {
        let chunk_end = chunk_start.saturating_add(chunk_size - 1).min(end);
        match shielded_sync_range(
            network,
            pool,
            client,
            accounts,
            chunk_start,
            chunk_end,
            tip,
            tx_progress.clone(),
            cancel.clone(),
            more_clients.clone(),
            headers_for,
        )
        .await?
        {
            RangeEnd::Cancelled => break,
            RangeEnd::Reorg { detected_at } => {
                return Ok(ShieldedEnd::Rewound { detected_at });
            }
            RangeEnd::Completed => {}
        }
        if chunk_end >= end {
            break;
        }
        // A cancel during the finished chunk ended that chunk; the token
        // still says so, so the next chunk is not started.
        if cancel.is_cancelled() {
            debug!("Sync cancelled between chunks");
            break;
        }
        chunk_start = chunk_end + 1;
    }
    Ok(ShieldedEnd::Done)
}

/// How one range scan ended. A range that stopped short is an error from
/// `shielded_sync_range`, never a variant.
#[derive(Debug, PartialEq, Eq)]
enum RangeEnd {
    Completed,
    Cancelled,
    /// The writer rewound the accounts below `detected_at`.
    Reorg { detected_at: u32 },
}

#[allow(clippy::too_many_arguments)]
async fn shielded_sync_range(
    network: &Network,
    pool: &SqlitePool,
    client: &mut Client,
    accounts: &[(u32, bool)],
    start: u32,
    end: u32,
    tip: u32,
    tx_progress: Sender<SyncProgress>,
    cancel: CancellationToken,
    more_clients: Option<ClientFactory>,
    headers_for: &BTreeMap<u32, Vec<u32>>,
) -> Result<RangeEnd> {
    let headers_for: BTreeMap<u32, Vec<u32>> = headers_for
        .range(start..=end)
        .map(|(height, accounts)| (*height, accounts.clone()))
        .collect();
    let accounts = accounts.to_vec();
    let account_ids: Vec<u32> = accounts.iter().map(|(a, _)| *a).collect();
    let (db_writer_task, scan_task) = {
        let scan_wait = crate::warp::sync::ScanWait::new();
        // The server is asked three things before any block is scanned. A
        // cancel does not wait for a server that answers none of them.
        let setup = async {
            let (s, o, i) = get_tree_state(network, client, start - 1).await?;
            let subtree_roots = get_subtree_roots(client, [&s, &o, &i]).await;

            debug!("get compact block range");
            let blocks = super::fetch::block_stream(
                network,
                client,
                start,
                end,
                more_clients,
                Some(scan_wait.clone()),
            )
            .await?;
            debug!("got streaming blocks");
            Ok::<_, anyhow::Error>((s, o, i, subtree_roots, blocks))
        };
        let (s, o, i, subtree_roots, blocks) = tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                debug!("Sync cancelled before the scan started");
                return Ok(RangeEnd::Cancelled);
            }
            setup = setup => setup?,
        };
        let (tx_messages, mut rx_messages) = channel::<ScanMessage>(100);

        let mut connection = pool.acquire().await?;
        // get the list of transaction heights for which the time is 0
        // because raw transactions do not have timestamp (it comes from the block header)
        let mut heights_without_time =
            get_heights_without_time(&mut connection, &account_ids, start, end).await?;
        heights_without_time.extend(headers_for.keys());

        let keep_pending = crate::details::keeps_pending(network, &mut connection).await?;

        let mut writer_connection = pool.acquire().await?;

        // Preload all account keys ONCE before sync starts.
        // Key derivations happen once upfront — no per-note DB queries in the hot path.
        let key_cache = Arc::new(preload_account_key_cache(&mut writer_connection).await?);

        let network = *network;
        let mut messages = vec![];
        let writer_account_ids = account_ids.clone();
        let db_writer_task = tokio::spawn(async move {
            debug!("[db handler] starting");
            // [bench instrumentation] wall time spent actually committing to SQLite.
            let mut write_busy = std::time::Duration::ZERO;
            let mut write_commits: u64 = 0;
            while let Some(msg) = rx_messages.recv().await {
                //debug!("Received message: {:?}", msg);
                if let ScanMessage::Warp(WarpSyncMessage::Commit) = msg {
                    let commit_start = std::time::Instant::now();
                    let mut db_tx = writer_connection.begin().await?;
                    let mut new_messages = vec![];
                    mem::swap(&mut new_messages, &mut messages);
                    for msg in new_messages {
                        match handle_message(
                            &network,
                            &mut db_tx,
                            msg,
                            &tx_progress,
                            &key_cache,
                            &writer_account_ids,
                            &headers_for,
                        )
                        .await
                        {
                            Ok(_) => {}
                            Err(e) => {
                                info!("ERROR HANDLING MESSAGE: {:?}", e);
                                return Err(e);
                            }
                        }
                    }
                    db_tx.commit().await?;
                    debug!("Committing transaction");
                    write_busy += commit_start.elapsed();
                    write_commits += 1;
                } else {
                    messages.push(msg);
                }
            }

            let mut db_tx = writer_connection.begin().await?;
            for msg in messages {
                match handle_message(
                    &network,
                    &mut db_tx,
                    msg,
                    &tx_progress,
                    &key_cache,
                    &writer_account_ids,
                    &headers_for,
                )
                .await
                {
                    Ok(_) => {}
                    Err(e) => {
                        info!("ERROR HANDLING MESSAGE: {:?}", e);
                        return Err(e);
                    }
                }
            }
            db_tx.commit().await?;

            tracing::debug!(
                write_busy_ms = write_busy.as_millis() as u64,
                write_commits,
                "zkool write lane: busy=SQLite commit of scanned notes/tree (excl. final tail flush)"
            );
            super::bench::record(|stats| {
                stats.write_busy_s += write_busy.as_secs_f64();
                stats.write_commits += write_commits;
            });
            debug!("[db handler] stopped");
            check_witness_consistency(&mut writer_connection, &writer_account_ids).await?;

            Ok::<_, anyhow::Error>(())
        });

        let scan_task = tokio::spawn(async move {
            debug!("Start sync");
            let scan = warp_sync(
                &network,
                &mut connection,
                start,
                end,
                tip,
                &accounts,
                blocks,
                heights_without_time,
                &s,
                &o,
                &i,
                subtree_roots,
                tx_messages.clone(),
                cancel,
                Some(scan_wait),
                keep_pending,
            )
            .await;
            if let Err(e) = &scan {
                tracing::error!("Error during warp sync: {:?}", e);
            }
            // The writer learns of a failure through the channel too, so it
            // stops before its final flush commits anything more.
            if let Err(e) = scan {
                let _ = tx_messages.send(WarpSyncMessage::Error(e).into()).await;
                return Err(anyhow::anyhow!("scan failed"));
            }
            debug!("Sync finished");
            scan.map_err(|e| anyhow::anyhow!(e))
        });

        (db_writer_task, scan_task)
    };

    db_writer_task.await??;
    // A scanner that panicked dropped its sender: the writer saw a normal
    // end of stream and flushed. Joining the task turns that into an error
    // instead of a run reported as synced (V12 F-72).
    let scan = match scan_task.await {
        Ok(scan) => scan?,
        Err(e) if e.is_panic() => anyhow::bail!("the shielded scanner panicked: {e}"),
        Err(e) => anyhow::bail!("the shielded scanner was cancelled: {e}"),
    };
    match scan {
        ScanEnd::Completed => Ok(RangeEnd::Completed),
        ScanEnd::Cancelled => Ok(RangeEnd::Cancelled),
        ScanEnd::Reorg { detected_at } => Ok(RangeEnd::Reorg { detected_at }),
    }
}

async fn store_pending_output(
    db_tx: &mut SqliteConnection,
    output: &PendingOutput,
) -> Result<()> {
    let Some(pir_data) = output.data.to_bytes() else {
        tracing::warn!(
            "action {} of {} has an unexpected form: its details can't be looked up privately",
            output.vout,
            hex::encode(&output.txid)
        );
        return Ok(());
    };
    let (id_tx, height) =
        chain_log::transaction_ref(db_tx, output.account, &output.txid).await?;
    chain_log::record_pending_output(
        db_tx,
        output.account,
        id_tx,
        height,
        output.pool,
        output.vout,
        &pir_data,
    )
    .await
}

async fn handle_message(
    network: &Network,
    db_tx: &mut sqlx::Transaction<'_, Sqlite>,
    msg: ScanMessage,
    tx_progress: &Sender<SyncProgress>,
    key_cache: &AccountKeyCache,
    accounts: &[u32],
    headers_for: &BTreeMap<u32, Vec<u32>>,
) -> Result<()> {
    tracing::debug!(target: "warp", "Warp Message: {msg:?}");
    let msg = match msg {
        ScanMessage::Warp(msg) => msg,
        ScanMessage::Pending(output) => return store_pending_output(db_tx, &output).await,
    };
    match msg {
        WarpSyncMessage::Issuance(iss) => {
            chain_log::record_issuance(db_tx, &iss).await?;
            tracing::debug!("asset base {}", hex::encode(&iss.asset_base));
            debug!(
                "Processing Issuance: height={}, finalized={}",
                iss.height, iss.finalized
            );
        }
        WarpSyncMessage::Transaction(tx) => {
            // duplicates are ignored: the transparent scan may have created
            // the transaction already
            chain_log::record_transaction(
                db_tx,
                tx.account,
                &TransactionRow::chain(&tx.txid, tx.height, tx.time),
            )
            .await?;
            debug!("Processing Transaction: id={}, height={}", tx.id, tx.height);
        }
        WarpSyncMessage::Note(note) => {
            tracing::debug!("note asset base {}", hex::encode(&note.asset_base));
            // A ZSA note found through decryption registers its asset by
            // base when no issuance has been seen; a ZEC note has no asset.
            let id_asset =
                chain_log::asset_id_for_base(db_tx, &note.asset_base, note.height).await?;

            // Resolve diversifier_index from the preloaded key cache
            let diversifier_index = resolve_diversifier_index(
                key_cache,
                note.account,
                note.pool,
                note.scope,
                &note.diversifier,
            );

            let (id_tx, _) = chain_log::transaction_ref(db_tx, note.account, &note.txid).await?;
            let stored = chain_log::record_note(
                db_tx,
                note.account,
                &NoteRow {
                    id_tx,
                    height: note.height,
                    pool: note.pool,
                    scope: Some(note.scope),
                    nullifier: &note.nf,
                    value: note.value as i64,
                    cmx: Some(&note.cmx),
                    position: Some(note.position),
                    diversifier: Some(&note.diversifier),
                    rcm: Some(&note.rcm),
                    rho: Some(&note.rho),
                    id_asset,
                    diversifier_index,
                    vout: Some(note.vout),
                    ..Default::default()
                },
            )
            .await?;
            debug!(
                "Processing Note: id={}, account={}, height={}",
                note.id, note.account, note.height
            );
            debug!("{:?}", note);
            anyhow::ensure!(
                stored.is_some(),
                "note {} of account {} at {} was already recorded",
                note.id,
                note.account,
                note.height
            );
        }
        WarpSyncMessage::Witness(account, height, cmx, witness) => {
            let w = bincode::encode_to_vec(&witness, config::legacy())?;
            chain_log::record_witness(db_tx, account, NoteKey::Cmx(&cmx), height, &w).await?;
        }
        WarpSyncMessage::Spend(utxo) => {
            // the spending transaction, not the one that created the note
            let (id_tx, height) =
                chain_log::transaction_ref(db_tx, utxo.account, &utxo.txid).await?;
            let recorded = chain_log::record_spend(
                db_tx,
                utxo.account,
                &SpendRow {
                    note: NoteKey::Cmx(&utxo.cmx),
                    id_tx,
                    height,
                    pool: utxo.pool,
                    value: -(utxo.value as i64),
                },
            )
            .await?;
            debug!("Processing Spend: {:?}", &utxo);
            anyhow::ensure!(
                recorded,
                "spend of note {} by account {} was already recorded",
                hex::encode(&utxo.cmx),
                utxo.account
            );
        }
        WarpSyncMessage::Checkpoint(accounts, pool, height) => {
            for a in accounts {
                chain_log::checkpoint(db_tx, a, pool, height).await?;
                let _ = tx_progress.send(SyncProgress { height, time: 0 }).await;
            }
        }
        WarpSyncMessage::BlockHeader(block_header) => {
            debug!("Processing BlockHeader: {:?}", block_header);
            for account in accounts {
                chain_log::record_relevant_header(db_tx, *account, &block_header).await?;
                chain_log::set_block_time(
                    db_tx,
                    *account,
                    block_header.height,
                    block_header.time,
                    false,
                )
                .await?;
            }
            for account in headers_for.get(&block_header.height).into_iter().flatten() {
                chain_log::store_header(db_tx, *account, &block_header).await?;
            }
        }
        WarpSyncMessage::Commit => {
            // handled in the caller
        }
        WarpSyncMessage::Rewind(accounts, height) => {
            debug!("Discard height: {}", height);
            for account in accounts {
                rewind_within(network, db_tx, account, height).await?;
            }
        }
        WarpSyncMessage::Error(e) => {
            return Err(e.into());
        }
    }

    Ok(())
}

#[cfg(test)]
mod stream_tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use tonic::async_trait;
    use zcash_primitives::transaction::Transaction;

    use super::*;
    use crate::account::new_account;
    use crate::api::account::NewAccount;
    use crate::lwd::{CompactOrchardAction, CompactTx};
    use crate::net::pir::{PendingAction, PirData, MODE_PROP};
    use crate::db::create_schema;
    use crate::net::LwdServer;
    use crate::pay::pool::{POOL_ORCHARD, POOL_SAPLING};

    // A run must not report success when the block stream did not deliver
    // the range (#1474): a stream that ends or fails short is an error, a
    // reorg is rescanned from where the database stands, and a reorg the
    // server repeats at the same height fails the run.

    const MNEMONIC: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    fn regtest() -> Network {
        use zcash_protocol::consensus::{BlockHeight, NetworkUpgrade};
        use zcash_protocol::local_consensus::LocalNetwork;
        Network::Regtest(
            LocalNetwork::new(&[
                (NetworkUpgrade::Nu6_2, BlockHeight::from_u32(1)),
                (NetworkUpgrade::Nu6_3, BlockHeight::from_u32(250)),
            ])
            .expect("the heights are in activation order"),
        )
    }

    /// What one `block_range` call serves.
    #[derive(Clone, Copy)]
    enum Serve {
        /// Every block of the range, each connected to the previous one.
        Whole,
        /// The blocks up to this height, then the stream ends.
        EndsAfter(u32),
        /// The blocks up to this height, then an error.
        FailsAfter(u32),
        /// Every block, but this one does not connect to its predecessor.
        Broken(u32),
        /// The server never answers the request.
        Hangs,
    }

    /// A block source following a script, one entry per `block_range` call,
    /// the last entry repeating. Records the ranges it was asked for.
    struct Blocks {
        script: VecDeque<Serve>,
        /// The transactions of the blocks that have some, by height.
        txs: HashMap<u32, Vec<CompactTx>>,
        asked: Arc<Mutex<Vec<(u32, u32)>>>,
    }

    fn hash(h: u32) -> Vec<u8> {
        let mut v = vec![0xABu8; 32];
        v[..4].copy_from_slice(&h.to_le_bytes());
        v
    }

    fn block(h: u32, prev: u32) -> CompactBlock {
        CompactBlock {
            height: h as u64,
            hash: hash(h),
            prev_hash: hash(prev),
            time: 1_700_000_000 + h,
            ..Default::default()
        }
    }

    #[async_trait]
    impl LwdServer for Blocks {
        type CompactBlockStream = ReceiverStream<Result<CompactBlock>>;
        type TransactionStream = ReceiverStream<Result<(u32, Transaction, usize)>>;

        async fn latest_height(&mut self) -> Result<u32> {
            unimplemented!()
        }
        async fn block(&mut self, _: &Network, _: u32) -> Result<CompactBlock> {
            unimplemented!()
        }
        async fn block_range(
            &mut self,
            _: &Network,
            start: u32,
            end: u32,
        ) -> Result<Self::CompactBlockStream> {
            self.asked.lock().unwrap().push((start, end));
            let serve = if self.script.len() > 1 {
                self.script.pop_front().unwrap()
            } else {
                *self.script.front().unwrap()
            };
            if let Serve::Hangs = serve {
                std::future::pending::<()>().await;
            }
            let (tx, rx) = tokio::sync::mpsc::channel(1024);
            for h in start..=end {
                match serve {
                    Serve::EndsAfter(last) if h > last => break,
                    Serve::FailsAfter(last) if h > last => {
                        tx.send(Err(anyhow::anyhow!("connection reset"))).await.unwrap();
                        break;
                    }
                    Serve::Broken(b) if h == b => tx.send(Ok(block(h, h + 1000))).await.unwrap(),
                    _ => {
                        let vtx = self.txs.get(&h).cloned().unwrap_or_default();
                        let block = CompactBlock { vtx, ..block(h, h - 1) };
                        tx.send(Ok(block)).await.unwrap()
                    }
                }
            }
            Ok(ReceiverStream::new(rx))
        }
        async fn transaction(&mut self, _: &Network, _: &[u8]) -> Result<(u32, Transaction)> {
            unimplemented!()
        }
        async fn post_transaction(&mut self, _: u32, _: &[u8]) -> Result<String> {
            unimplemented!()
        }
        async fn taddress_txs(
            &mut self,
            _: &Network,
            _: &str,
            _: u32,
            _: u32,
        ) -> Result<Self::TransactionStream> {
            unimplemented!()
        }
        async fn mempool_stream(&mut self, _: &Network) -> Result<Self::TransactionStream> {
            unimplemented!()
        }
        /// Empty trees: the scan starts from a fresh frontier.
        async fn tree_state(&mut self, _: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
            Ok((vec![], vec![], vec![]))
        }
    }

    /// A file-backed wallet, since the scan's two connections must see one
    /// database, with one account holding Sapling and Orchard keys, born at
    /// height 1.
    async fn wallet(name: &str) -> Result<(SqlitePool, String)> {
        let path = std::env::temp_dir().join(format!("{name}_{}.db", std::process::id()));
        let path = path.to_str().unwrap().to_string();
        let _ = std::fs::remove_file(&path);
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&path)
                    .create_if_missing(true),
            )
            .await?;
        let mut db = pool.acquire().await?;
        create_schema(&mut db).await?;
        new_account(
            &regtest(),
            &mut db,
            &NewAccount {
                icon: None,
                name: "a".into(),
                restore: true,
                key: MNEMONIC.into(),
                passphrase: None,
                fingerprint: None,
                aindex: 0,
                birth: Some(1),
                folder: String::new(),
                pools: Some(POOL_SAPLING | POOL_ORCHARD),
                use_internal: Some(false),
                internal: false,
                hw: 0,
            },
        )
        .await?;
        Ok((pool, path))
    }

    async fn synced_height(pool: &SqlitePool) -> Result<u32> {
        let (h,): (u32,) = sqlx::query_as("SELECT MIN(height) FROM sync_heights WHERE account = 1")
            .fetch_one(pool)
            .await?;
        Ok(h)
    }

    /// Scans 1..=end with the scripted source; returns the outcome and the
    /// ranges the source was asked for.
    async fn scan(
        pool: &SqlitePool,
        script: &[Serve],
        end: u32,
    ) -> (Result<ShieldedEnd>, Vec<(u32, u32)>) {
        scan_from(pool, script, 1, end).await
    }

    /// Scans start..=end with the scripted source, as a later run would.
    async fn scan_from(
        pool: &SqlitePool,
        script: &[Serve],
        start: u32,
        end: u32,
    ) -> (Result<ShieldedEnd>, Vec<(u32, u32)>) {
        scan_range(pool, script, start, end, end, CancellationToken::new()).await
    }

    /// [`scan`], under a token the test may cancel.
    async fn scan_until(
        pool: &SqlitePool,
        script: &[Serve],
        end: u32,
        cancel: CancellationToken,
    ) -> (Result<ShieldedEnd>, Vec<(u32, u32)>) {
        scan_range(pool, script, 1, end, end, cancel).await
    }

    async fn scan_range(
        pool: &SqlitePool,
        script: &[Serve],
        start: u32,
        end: u32,
        tip: u32,
        cancel: CancellationToken,
    ) -> (Result<ShieldedEnd>, Vec<(u32, u32)>) {
        let asked = Arc::new(Mutex::new(vec![]));
        let mut client: Client = Box::new(Blocks {
            script: script.iter().copied().collect(),
            txs: HashMap::new(),
            asked: asked.clone(),
        });
        let (progress, _rx_progress) = channel::<SyncProgress>(1024);
        let r = shielded_sync(
            &regtest(),
            pool,
            &mut client,
            &[(1, false)],
            start,
            end,
            tip,
            None,
            progress,
            cancel,
        )
        .await;
        let asked = asked.lock().unwrap().clone();
        (r, asked)
    }

    /// The compact action that spends `nullifier` and sends `value` to
    /// `to`, in Ironwood or Orchard, and the nullifier of the new note.
    fn action(
        ironwood: bool,
        nullifier: [u8; 32],
        to: &orchard::keys::FullViewingKey,
        value: u64,
    ) -> (CompactOrchardAction, [u8; 32]) {
        use orchard::{
            keys::Scope,
            note::{AssetBase, ExtractedNoteCommitment, Note, NoteVersion, RandomSeed, Rho},
            note_encryption::{
                IronwoodDomain, IronwoodNoteEncryption, OrchardDomain, OrchardNoteEncryption,
            },
            value::NoteValue,
        };
        use zcash_note_encryption::Domain as _;

        let rho = Rho::from_bytes(&nullifier).unwrap();
        let note = Note::from_parts(
            to.address_at(0u32, Scope::External),
            NoteValue::from_raw(value),
            AssetBase::zatoshi(),
            rho,
            RandomSeed::from_bytes([4; 32], &rho).unwrap(),
            if ironwood { NoteVersion::V3 } else { NoteVersion::V2 },
        )
        .unwrap();
        let (epk, enc) = if ironwood {
            let e = IronwoodNoteEncryption::new(None, note, [0; 512]);
            (IronwoodDomain::epk_bytes(e.epk()).0, e.encrypt_note_plaintext().as_ref().to_vec())
        } else {
            let e = OrchardNoteEncryption::new(None, note, [0; 512]);
            (OrchardDomain::epk_bytes(e.epk()).0, e.encrypt_note_plaintext().as_ref().to_vec())
        };
        let cmx: ExtractedNoteCommitment = note.commitment().into();
        let action = CompactOrchardAction {
            nullifier: nullifier.to_vec(),
            cmx: cmx.to_bytes().to_vec(),
            ephemeral_key: epk.to_vec(),
            ciphertext: enc[..52].to_vec(),
        };
        (action, note.nullifier(to).to_bytes())
    }

    fn compact_tx(
        id: u8,
        orchard: Vec<CompactOrchardAction>,
        ironwood: Vec<CompactOrchardAction>,
    ) -> CompactTx {
        CompactTx {
            index: id as u64,
            hash: vec![id; 32],
            actions: orchard,
            ironwood_actions: ironwood,
            ..Default::default()
        }
    }

    /// With private details on, the actions of a transaction the account
    /// spent in are kept for a later lookup, whichever pool it spent from,
    /// but nothing of the transactions it did not pay for.
    /// With the setting off nothing is kept, unless the details wait for the
    /// user.
    #[tokio::test]
    async fn the_actions_to_look_up_privately_are_kept_when_the_setting_is_on() -> Result<()> {
        use orchard::keys::{FullViewingKey, SpendingKey};
        const START: u32 = 3_700_001;

        for (name, mode, manual) in [
            ("pir_always", Some("always"), false),
            ("pir_when_possible", Some("when_possible"), false),
            ("pir_off", None, false),
            ("pir_off_manual", None, true),
        ] {
            let (pool, path) = wallet(name).await?;
            let mut db = pool.acquire().await?;
            if let Some(mode) = mode {
                crate::db::put_prop(&mut db, MODE_PROP, mode).await?;
            }
            if manual {
                crate::db::put_prop(&mut db, crate::details::MANUAL_PROP, "true").await?;
            }
            let (_, ours) = crate::db::orchard_receiving_keys(&mut db, 1, 0).await?.unwrap();
            let ours = ours.unwrap();
            let sk = SpendingKey::from_bytes([7; 32]).unwrap();
            let other = FullViewingKey::from(&sk);

            let mut unique = 0;
            let mut dummy = || {
                unique += 1;
                [unique; 32]
            };
            let (received, nf) = action(true, dummy(), &ours, 5000);
            let (received_orchard, nf_orchard) = action(false, dummy(), &ours, 7000);
            let (paid, _) = action(true, nf, &other, 3000);
            let (change, _) = action(true, dummy(), &ours, 1000);
            let mut foreign = || action(true, dummy(), &other, 1).0;
            let padding = foreign();
            let migrated = foreign();

            let txs = HashMap::from([
                // Positions 0 to 2, the note received is the third.
                (
                    START,
                    vec![
                        compact_tx(1, vec![], vec![foreign()]),
                        compact_tx(2, vec![received_orchard], vec![foreign(), received]),
                    ],
                ),
                // 3 and 4 are someone else's, 5 to 7 the payment.
                (
                    START + 1,
                    vec![
                        compact_tx(3, vec![], vec![foreign(), foreign()]),
                        compact_tx(4, vec![], vec![paid.clone(), change.clone(), padding.clone()]),
                    ],
                ),
                // 8: paid from Orchard.
                (
                    START + 2,
                    vec![compact_tx(
                        5,
                        vec![action(false, nf_orchard, &other, 1).0],
                        vec![migrated.clone()],
                    )],
                ),
            ]);
            let mut client: Client = Box::new(Blocks {
                script: VecDeque::from([Serve::Whole]),
                txs,
                asked: Default::default(),
            });
            let (progress, _rx_progress) = channel::<SyncProgress>(1024);
            shielded_sync(
                &Network::Main,
                &pool,
                &mut client,
                &[(1, false)],
                START,
                START + 3,
                START + 3,
                None,
                progress,
                CancellationToken::new(),
            )
            .await?;
            let notes: Vec<(u8, u32, u32, i64)> =
                sqlx::query_as("SELECT pool, position, vout, value FROM notes ORDER BY pool, position")
                    .fetch_all(&mut *db)
                    .await?;
            assert_eq!(notes, [(2, 0, 0, 7000), (3, 2, 1, 5000), (3, 6, 1, 1000)], "{name}");
            let spends: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM spends").fetch_one(&mut *db).await?;
            assert_eq!(spends, 2, "{name}");

            let rows: Vec<(Vec<u8>, u32, u8, u32, i64, String, Vec<u8>)> = sqlx::query_as(
                "SELECT t.txid, o.height, o.pool, o.vout, o.value, o.address, o.pir_data
                FROM outputs o JOIN transactions t ON t.id_tx = o.tx ORDER BY o.height, o.vout",
            )
            .fetch_all(&mut *db)
            .await?;
            let kept = |txid: u8, height, vout, position, compact: &CompactOrchardAction| {
                let action = PendingAction { position, compact: compact.clone() };
                let data = PirData::Action(action).to_bytes().unwrap();
                (vec![txid; 32], height, 3, vout, 0, String::new(), data)
            };
            if mode.is_some() || manual {
                assert_eq!(
                    rows,
                    [
                        kept(4, START + 1, 0, 5, &paid),
                        kept(4, START + 1, 1, 6, &change),
                        kept(4, START + 1, 2, 7, &padding),
                        kept(5, START + 2, 0, 8, &migrated),
                    ],
                    "{name}"
                );
            } else {
                assert!(rows.is_empty(), "{name}");
            }
            let _ = std::fs::remove_file(path);
        }
        Ok(())
    }

    #[tokio::test]
    async fn a_cancel_does_not_wait_for_a_server_that_never_opens_the_stream() -> Result<()> {
        let (pool, path) = wallet("hangs").await?;
        let cancel = CancellationToken::new();
        let user = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            user.cancel();
        });
        let scan = scan_until(&pool, &[Serve::Hangs], 10, cancel);
        let (r, asked) = tokio::time::timeout(std::time::Duration::from_secs(5), scan)
            .await
            .expect("the cancel waited for the server");
        r?;
        assert_eq!(asked, vec![(1, 10)], "the server was asked, and never answered");
        let _ = std::fs::remove_file(path);
        Ok(())
    }

    /// The scan stores the headers it is asked for from the blocks it reads,
    /// for the accounts named, at heights where they have nothing yet: the
    /// heights of transactions found through Transparent PIR. The source
    /// serves no block by height (#1788).
    #[tokio::test]
    async fn the_scan_stores_the_headers_it_is_asked_for() -> Result<()> {
        let (pool, path) = wallet("headers_for").await?;
        let mut client: Client = Box::new(Blocks {
            script: VecDeque::from([Serve::Whole]),
            txs: HashMap::new(),
            asked: Default::default(),
        });
        let (progress, _rx_progress) = channel::<SyncProgress>(1024);
        let headers_for = BTreeMap::from([(5, vec![1]), (20, vec![1])]);
        shielded_sync_with(
            &regtest(),
            &pool,
            &mut client,
            &[(1, false)],
            1,
            10,
            10,
            None,
            progress,
            CancellationToken::new(),
            None,
            &headers_for,
        )
        .await?;
        let headers: Vec<(u32, u32)> = sqlx::query_as(
            "SELECT height, time FROM headers WHERE account = 1 AND height IN (5, 20)",
        )
        .fetch_all(&pool)
        .await?;
        assert_eq!(headers, [(5, 1_700_000_005)], "outside the range: not stored");
        let _ = std::fs::remove_file(path);
        Ok(())
    }

    #[tokio::test]
    async fn a_stream_that_ends_early_fails_the_run_and_keeps_its_progress() -> Result<()> {
        let (pool, path) = wallet("ends_early").await?;
        let (r, _) = scan(&pool, &[Serve::EndsAfter(6)], 10).await;
        let err = format!("{:#}", r.unwrap_err());
        assert!(err.contains("ended at height 6, 10 asked"), "{err}");
        assert_eq!(synced_height(&pool).await?, 6, "the blocks that did arrive are committed");
        let _ = std::fs::remove_file(path);
        Ok(())
    }

    #[tokio::test]
    async fn a_stream_error_fails_the_run_and_keeps_its_progress() -> Result<()> {
        let (pool, path) = wallet("fails").await?;
        let (r, _) = scan(&pool, &[Serve::FailsAfter(4)], 10).await;
        let err = format!("{:#}", r.unwrap_err());
        assert!(err.contains("failed after height 4, 10 asked"), "{err}");
        assert!(err.contains("connection reset"), "the cause is kept: {err}");
        assert_eq!(synced_height(&pool).await?, 4);
        let _ = std::fs::remove_file(path);
        Ok(())
    }

    #[tokio::test]
    async fn a_reorg_rewinds_and_hands_the_retry_to_the_caller() -> Result<()> {
        let (pool, path) = wallet("reorg").await?;
        let (r, asked) = scan(&pool, &[Serve::Broken(5), Serve::Whole], 8).await;
        assert_eq!(r?, ShieldedEnd::Rewound { detected_at: 5 });
        // No second request: the caller plans the retry from the database.
        assert_eq!(asked, vec![(1, 8)]);
        // Nothing of the pass was committed, so the rewind went back to the
        // birth checkpoint.
        assert_eq!(synced_height(&pool).await?, 1);
        let _ = std::fs::remove_file(path);
        Ok(())
    }

    #[tokio::test]
    async fn a_reorg_on_the_first_block_rewinds_one_sync_and_the_retry_rescans_the_gap(
    ) -> Result<()> {
        // #1653: two earlier syncs ended at 6 and 10, the account has no
        // notes, and the next sync finds that block 11 does not connect to
        // the 10 it holds.
        let (pool, path) = wallet("reorg_first_block").await?;
        assert_eq!(scan_from(&pool, &[Serve::Whole], 1, 6).await.0?, ShieldedEnd::Done);
        assert_eq!(scan_from(&pool, &[Serve::Whole], 7, 10).await.0?, ShieldedEnd::Done);
        assert_eq!(synced_height(&pool).await?, 10);

        let (r, _) = scan_from(&pool, &[Serve::Broken(11)], 11, 14).await;
        assert_eq!(r?, ShieldedEnd::Rewound { detected_at: 11 });
        // Back to the previous sync, the last block below the fork it holds,
        // and not to its birth for want of a witness.
        assert_eq!(synced_height(&pool).await?, 6);

        // The retry starts where the account stands, below the range that
        // found the reorg, so block 10 of the new chain is scanned too.
        let (r, asked) = scan_from(&pool, &[Serve::Whole], 7, 14).await;
        assert_eq!(r?, ShieldedEnd::Done);
        assert_eq!(asked, vec![(7, 14)]);
        assert_eq!(synced_height(&pool).await?, 14);
        let _ = std::fs::remove_file(path);
        Ok(())
    }

    #[tokio::test]
    async fn a_mismatch_at_a_final_block_fails_the_run_and_trims_nothing() -> Result<()> {
        // An account that last synced at 6 with the chain now at 1000: block 6
        // is final, so a block 7 that does not connect to it comes from a
        // server on another chain, not from a fork.
        let (pool, path) = wallet("reorg_final").await?;
        assert_eq!(scan_from(&pool, &[Serve::Whole], 1, 6).await.0?, ShieldedEnd::Done);
        let (r, _) =
            scan_range(&pool, &[Serve::Broken(7)], 7, 10, 1000, CancellationToken::new()).await;
        let err = format!("{:#}", r.unwrap_err());
        assert!(err.contains("does not connect to the final block 6"), "{err}");
        assert_eq!(synced_height(&pool).await?, 6);
        let _ = std::fs::remove_file(path);
        Ok(())
    }
}
