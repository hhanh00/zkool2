//! Transparent address lookups through Transparent PIR (#1788).
//!
//! A transparent address's history is asked for without naming the address:
//! the wallet downloads each shard's public filter, matches its scripts
//! locally, and retrieves the history of the shards that matched by private
//! queries. The engine doing it, `zakura-pir-client`'s, is synchronous; a
//! pass runs on a blocking thread, and its HTTP requests and chain lookups go
//! back to the runtime through [`Handle::block_on`].
//!
//! A transparent payment's recipients come the same way, from its txid
//! display entry ([`display_entry`]): the server learns the shard of its
//! height, not the txid.
//!
//! The engine keeps its own state next to the wallet database, in the
//! folder `<wallet.db>.pir`. That state names the wallet's scripts, so it
//! is encrypted like the wallet database: the store is opened on a
//! connection keyed before its first read.
//!
//! Nothing here falls back to a public lookup: a pass that fails is an
//! error, and what to do about it is the caller's decision.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, ensure, Context as _, Result};
use futures::future::BoxFuture;
use hyper::Method;
use rusqlite::Connection;
use sha2::{Digest as _, Sha256};
use sqlx::SqliteConnection;
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use zakura_pir_client::transparent::engine::transport::{FilterSource, ShardTransport};
use zakura_pir_client::transparent::engine::{
    parse_init, sync_into, Acceptance, Anchor, ChainView, Completion, IncompleteReason,
    ScriptEntry, ServiceGeometry, StaticScripts, WalletStore as _, WorkLimits,
};
use zakura_pir_client::transparent::engine_store::SqliteStore;
use zakura_pir_client::transparent::{
    DisplayEntry, HttpExchange, HttpFailure, HttpMethod, HttpReply, HttpRequest,
    TransparentPirHttp, TxidDisplayService, TxidError, TxidLookup,
};
use zakura_pir_protocol::transparent::filter::ShardMap;

use crate::api::coin::Network;
use crate::net::http::Route;
use crate::net::pir::PirError;
use crate::Client;

/// The shard schema this wallet reads. A server that serves another one
/// is refused before anything is matched.
pub const SCHEMA: &str = zakura_pir_protocol::transparent::shard::SCHEMA;

/// The wallet property holding the store's key.
const KEY_PROP: &str = "transparent_pir_key";

/// The largest successful reply a request accepts: setup blobs are the
/// big ones.
const MAX_REPLY_BYTES: usize = 128 << 20;

/// Work in one pass. A pass that stops at it resumes in the next one, so
/// a cancel and a progress report come between them.
const PASS_LIMITS: WorkLimits = WorkLimits {
    max_queries: Some(64),
    max_private_bytes: Some(256 << 20),
};

/// The store's key, created the first time it is needed: random, and kept
/// in the wallet, which is itself encrypted when it has a password.
pub async fn store_key(connection: &mut SqliteConnection) -> Result<String> {
    if let Some(key) = crate::db::get_prop(connection, KEY_PROP).await? {
        return Ok(key);
    }
    let key = hex::encode(rand::random::<[u8; 32]>());
    crate::db::put_prop(connection, KEY_PROP, &key).await?;
    Ok(key)
}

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

/// The store's key if the wallet has one. Without one there is no store.
pub async fn existing_store_key(connection: &mut SqliteConnection) -> Result<Option<String>> {
    crate::db::get_prop(connection, KEY_PROP).await
}

/// Forgets what the store of the database at `db_path` found above
/// `anchor`: the next pass reads it again. The store is the wallet's, so
/// every account reads it again, and records it once more.
pub fn rollback_store(db_path: &Path, key: &str, anchor: &Anchor) -> Result<()> {
    if !store_dir(db_path).exists() {
        return Ok(());
    }
    let mut store = open_store(db_path, key)?;
    store
        .rollback_above(anchor, "rewind")
        .context("Cannot roll back the Transparent PIR store")?;
    Ok(())
}

/// Deletes the store of the database at `db_path`, if it has one.
pub fn remove_store(db_path: &Path) -> Result<()> {
    let dir = store_dir(db_path);
    match std::fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("Cannot delete {}", dir.display()))
        }
        _ => Ok(()),
    }
}

/// Moves the store of the database at `old` to sit next to `new`.
pub fn rename_store(old: &Path, new: &Path) -> Result<()> {
    let (from, to) = (store_dir(old), store_dir(new));
    if from.exists() {
        std::fs::rename(&from, &to)
            .with_context(|| format!("Cannot move {} to {}", from.display(), to.display()))?;
    }
    Ok(())
}

/// A block hash as the engine writes it: display order, hex.
pub fn display_hash(hash: &[u8]) -> String {
    let mut bytes = hash.to_vec();
    bytes.reverse();
    hex::encode(bytes)
}

/// The engine's requests over the wallet's route, to the origin `base`.
///
/// It never retries and does not read a status: the engine decides what a
/// reply means. A cancel fails the request before it is sent, and drops one
/// in flight.
pub struct Exchange {
    route: Route,
    base: String,
    handle: Handle,
    cancel: CancellationToken,
}

impl Exchange {
    pub fn new(route: Route, server: &str, handle: Handle, cancel: CancellationToken) -> Self {
        Self {
            route,
            base: server.trim_end_matches('/').to_owned(),
            handle,
            cancel,
        }
    }
}

impl HttpExchange for Exchange {
    fn send(&self, request: &HttpRequest) -> Result<HttpReply, HttpFailure> {
        if self.cancel.is_cancelled() {
            return Err(HttpFailure::Cancelled);
        }
        let method = match request.method {
            HttpMethod::Get => Method::GET,
            HttpMethod::Post => Method::POST,
        };
        let url = format!("{}{}", self.base, request.path);
        let limit = request.limit.max(request.error_limit);
        let response = self.handle.block_on(async {
            tokio::select! {
                biased;
                _ = self.cancel.cancelled() => None,
                response = self.route.request(method, &url, request.body.clone(), &[], limit) => {
                    Some(response)
                }
            }
        });
        let response = match response {
            None => return Err(HttpFailure::Cancelled),
            Some(Ok(response)) => response,
            Some(Err(error)) => return Err(failure(&error)),
        };
        let status = response.status.as_u16();
        let header = |name: &str| {
            response
                .headers
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        let mut body = response.body.to_vec();
        if !(200..300).contains(&status) {
            body.truncate(request.error_limit);
        }
        Ok(HttpReply {
            status,
            retry_after: header("retry-after"),
            map_sha256: header("x-txid-map-sha256"),
            body,
        })
    }
}

/// What a request that got no reply failed of, as the engine counts it. The
/// engine's error does not keep the cause, so it is logged here.
fn failure(error: &anyhow::Error) -> HttpFailure {
    let message = format!("{error:#}");
    warn!("private lookup request failed: {message}");
    if message.contains("body limit") {
        HttpFailure::TooLarge
    } else if message.contains("timed out") {
        HttpFailure::Timeout
    } else {
        HttpFailure::Unreachable
    }
}

/// Opens a new connection to the wallet's own server.
pub type Connect = Box<dyn Fn() -> BoxFuture<'static, Result<Client>> + Send + Sync>;

/// Told which attempt at a block check is about to be made: the second and
/// the third as they come, and the first again once one has worked.
pub type OnAttempt = Arc<dyn Fn(u32) + Send + Sync>;

/// How many times a block is asked for before the lookup fails.
pub const CHECK_ATTEMPTS: u32 = RETRY_DELAYS.len() as u32 + 1;

/// The waits before the second and the third request for a block (#1800).
const RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(3)];

/// The wallet's view of the chain, which the engine checks the shards it
/// relies on against: the headers the wallet stored, and the other heights
/// from the wallet's own server. Nothing above `tip` is accepted yet.
///
/// A request that fails is made again on a new connection. One that keeps
/// failing ends the lookup: no other height is asked for, and
/// [`WalletChain::failure`] says why.
pub struct WalletChain {
    network: Network,
    tip: Anchor,
    hashes: Mutex<BTreeMap<u64, String>>,
    connect: Connect,
    /// The connection in use; none before the first request, and after one
    /// that failed.
    client: Mutex<Option<Client>>,
    failure: Mutex<Option<String>>,
    retry_delays: [Duration; 2],
    on_attempt: OnAttempt,
    handle: Handle,
    cancel: CancellationToken,
}

impl WalletChain {
    /// `known` maps heights to display hashes; `tip` is among them.
    pub fn new(
        network: Network,
        connect: Connect,
        tip: Anchor,
        mut known: BTreeMap<u64, String>,
        on_attempt: OnAttempt,
        handle: Handle,
        cancel: CancellationToken,
    ) -> Self {
        known.insert(tip.height, tip.hash.clone());
        Self {
            network,
            tip,
            hashes: Mutex::new(known),
            connect,
            client: Mutex::new(None),
            failure: Mutex::new(None),
            retry_delays: RETRY_DELAYS,
            on_attempt,
            handle,
            cancel,
        }
    }

    /// Why a block could not be checked, if one could not.
    pub fn failure(&self) -> Option<String> {
        self.failure.lock().ok()?.clone()
    }

    fn lookup(&self, height: u64) -> Option<String> {
        if height > self.tip.height {
            return None;
        }
        if let Some(hash) = self.hashes.lock().ok()?.get(&height) {
            return Some(hash.clone());
        }
        if self.failure.lock().ok()?.is_some() {
            return None;
        }
        let height32 = u32::try_from(height).ok()?;
        let mut client = self.client.lock().ok()?;
        let hash = self.handle.block_on(async {
            tokio::select! {
                biased;
                _ = self.cancel.cancelled() => None,
                hash = self.fetch(&mut client, height32) => Some(hash),
            }
        })?;
        match hash {
            Ok(hash) => {
                self.hashes.lock().ok()?.insert(height, hash.clone());
                Some(hash)
            }
            Err(error) => {
                *self.failure.lock().ok()? = Some(format!(
                    "block {height} could not be checked with the wallet's server: {error:#}"
                ));
                None
            }
        }
    }

    /// The hash of the block at `height`, from the server.
    async fn fetch(&self, client: &mut Option<Client>, height: u32) -> Result<String> {
        let mut delays = self.retry_delays.iter();
        let mut attempt = 1;
        loop {
            let error = match self.try_fetch(client, height).await {
                Ok(hash) => {
                    if attempt > 1 {
                        (self.on_attempt)(1);
                    }
                    return Ok(hash);
                }
                Err(error) => error,
            };
            warn!(
                "checking block {height} failed (attempt {attempt} of {CHECK_ATTEMPTS}): {error:#}"
            );
            let Some(delay) = delays.next() else {
                return Err(error);
            };
            attempt += 1;
            (self.on_attempt)(attempt);
            tokio::time::sleep(*delay).await;
        }
    }

    /// One request. The connection is kept only if it succeeds.
    async fn try_fetch(&self, client: &mut Option<Client>, height: u32) -> Result<String> {
        let mut connection = match client.take() {
            Some(connection) => connection,
            None => (self.connect)().await?,
        };
        let block = connection.block(&self.network, height).await?;
        *client = Some(connection);
        Ok(display_hash(&block.hash))
    }
}

impl ChainView for WalletChain {
    fn is_accepted(&self, height: u64, hash: &str) -> Acceptance {
        match self.lookup(height) {
            Some(known) if known == hash => Acceptance::Accepted,
            Some(_) => Acceptance::Rejected,
            None => Acceptance::Unknown,
        }
    }

    fn tip(&self) -> Option<Anchor> {
        Some(self.tip.clone())
    }

    fn hash_at(&self, height: u64) -> Option<String> {
        self.lookup(height)
    }
}

/// Where a pass left the sync.
#[derive(Debug, PartialEq, Eq)]
pub enum Pass {
    /// Every script is covered to the target.
    Complete,
    /// It stopped at its work limits; the next pass goes on.
    More,
    /// The server has published the chain through `published` only, short
    /// of the target; a pass made later may find it there.
    Behind { target: u64, published: u64 },
}

/// How [`cover`] waits for a server that has not published the target yet.
/// Shards follow the wallet's own server by some seconds, so a sync started
/// by a new block often asks too early.
pub struct TipWait {
    /// Between two looks at what the server has published.
    pub poll: Duration,
    /// How long the server may go without publishing a new block before the
    /// lookup fails.
    pub limit: Duration,
}

pub const TIP_WAIT: TipWait = TipWait {
    poll: Duration::from_secs(5),
    limit: Duration::from_secs(30),
};

/// Passes until every script is covered to `target`, waiting for the server
/// to publish it. Blocking, like [`pass`].
#[allow(clippy::too_many_arguments)]
pub fn cover<E: HttpExchange>(
    store: &mut SqliteStore,
    exchange: &E,
    chain: &impl ChainView,
    scripts: &[ScriptEntry],
    target: &Anchor,
    wait: &TipWait,
    handle: &Handle,
    cancel: &CancellationToken,
) -> Result<()> {
    // The highest block seen published, and when it was first seen.
    let mut progress: Option<(u64, Instant)> = None;
    loop {
        if cancel.is_cancelled() {
            bail!("Sync canceled");
        }
        match pass(store, exchange, chain, scripts.to_vec(), target)? {
            Pass::Complete => return Ok(()),
            Pass::More => {}
            Pass::Behind { target, published } => {
                let since = match progress {
                    Some((height, since)) if published <= height => since,
                    _ => {
                        let now = Instant::now();
                        progress = Some((published, now));
                        now
                    }
                };
                if since.elapsed() >= wait.limit {
                    bail!("the server has not reached height {target} yet");
                }
                info!("transparent PIR: waiting for height {target}, the server is at {published}");
                // A cancel ends the wait; the loop then stops on it.
                handle.block_on(async {
                    tokio::select! {
                        _ = cancel.cancelled() => {}
                        _ = tokio::time::sleep(wait.poll) => {}
                    }
                });
            }
        }
    }
}

/// One pass over the server behind `exchange`: its shard map and init, then
/// the engine's sync of `scripts` into `store`, to `target` or to the
/// store's anchor when the chain still accepts a higher one.
pub fn pass<E: HttpExchange>(
    store: &mut SqliteStore,
    exchange: E,
    chain: &impl ChainView,
    scripts: Vec<ScriptEntry>,
    target: &Anchor,
) -> Result<Pass> {
    let mut http = TransparentPirHttp::new(exchange, MAX_REPLY_BYTES);
    let (mut filters, mut shards) = http.split();
    let (map, map_bytes, geometry) = publication(&mut filters, &mut shards)?;
    // The engine does not move its anchor down: a range below a higher
    // anchor, such as a new account's, is synced to that anchor instead.
    let target = match store.anchor()? {
        Some(anchor)
            if anchor.height > target.height
                && chain.is_accepted(anchor.height, &anchor.hash) == Acceptance::Accepted =>
        {
            anchor
        }
        _ => target.clone(),
    };
    let report = sync_into(
        store,
        &map,
        map_bytes,
        &geometry,
        chain,
        &mut StaticScripts(scripts),
        &mut filters,
        &mut shards,
        &PASS_LIMITS,
        &target,
    )
    .map_err(|error| anyhow!("{error}"))?;
    match report.completion {
        Completion::Complete => Ok(Pass::Complete),
        Completion::Incomplete { reason, .. } => match reason {
            IncompleteReason::QueryBudget
            | IncompleteReason::ByteBudget
            | IncompleteReason::PendingLimit => Ok(Pass::More),
            // Spends of coins received before the account's birth: the
            // wallet has no note for them, as with a public lookup.
            IncompleteReason::UnresolvedSpends => Ok(Pass::Complete),
            IncompleteReason::Overloaded { .. } => bail!("the server is at capacity"),
            IncompleteReason::ChainUnknown { height } => {
                bail!("block {height} could not be checked with the wallet's server")
            }
            IncompleteReason::PublicationBehind { height } => Ok(Pass::Behind {
                target: height,
                published: map.shards.last().map_or(0, |shard| shard.end_height),
            }),
            IncompleteReason::ContentFailed => bail!("the server's replies failed their checks"),
            IncompleteReason::DiscoveryUnbounded => bail!("there are no addresses to look up"),
        },
    }
}

/// The server's shard map, its byte count, and the service geometry its
/// init describes for that very map. The two are fetched apart, so a
/// republication between them is retried once.
fn publication(
    filters: &mut impl FilterSource,
    shards: &mut impl ShardTransport,
) -> Result<(ShardMap, u64, ServiceGeometry)> {
    for _ in 0..2 {
        let (raw_map, map_bytes) = filters
            .shard_map()
            .map_err(|error| anyhow!("Cannot get the shard map: {error}"))?;
        let (raw_init, _) = shards
            .init()
            .map_err(|error| anyhow!("Cannot get the shard init: {error}"))?;
        let init: serde_json::Value = serde_json::from_slice(&raw_init)?;
        let digest = hex::encode(Sha256::digest(&raw_map));
        if init["map_sha256"].as_str() != Some(digest.as_str()) {
            continue;
        }
        let geometry = parse_init(&raw_init).map_err(|error| anyhow!("{error}"))?;
        ensure!(
            geometry.schema == SCHEMA,
            "the server serves {}, and this wallet reads {SCHEMA}",
            geometry.schema
        );
        let map: ShardMap = serde_json::from_slice(&raw_map)?;
        map.validate_supported().map_err(|error| anyhow!("{error}"))?;
        return Ok((map, map_bytes, geometry));
    }
    bail!("the server's shard map and init disagree")
}

/// The display entry of the transaction `txid` (internal byte order) mined
/// at `height`: its fee and its first two transparent outputs, looked up
/// privately. The server learns the shard of the height, not the txid
/// (#1788). Blocking, like the history passes.
pub fn display_entry<E: HttpExchange>(
    service: &TxidDisplayService,
    exchange: &E,
    txid: [u8; 32],
    height: u32,
) -> Result<DisplayEntry, PirError> {
    let lookup = service.lookup(exchange, txid, u64::from(height), &|| false);
    match lookup.found {
        Ok(TxidLookup::Found { entry, .. }) => Ok(entry),
        // A mined transaction it has no entry for yet: its shard is still
        // being published.
        Ok(TxidLookup::Absent | TxidLookup::PlacementUnknown(_)) => Err(PirError::NotYetCovered),
        // A query would narrow the txid down to a few: it waits for more
        // blocks.
        Ok(TxidLookup::RecentBelowFloor) => Err(PirError::TooFewRecent),
        Ok(TxidLookup::Unsupported) => Err(PirError::UpdateNeeded),
        Err(TxidError::Unavailable { .. }) => Err(PirError::Busy),
        Err(TxidError::Refused(status)) => {
            Err(PirError::Unreachable(format!("HTTP status {status}")))
        }
        Err(TxidError::Protocol(kind)) => Err(PirError::Unreadable(format!("{kind:?}"))),
        Err(error) => Err(PirError::Unreachable(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio_stream::wrappers::ReceiverStream;
    use tonic::async_trait;
    use zcash_primitives::transaction::Transaction;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use zakura_pir_client::transparent::engine::{ScriptOrigin, StaticChain, TableKey};
    use zakura_pir_client::transparent::testing::service::{
        publish, publish_v12, synthetic, InProcess, ShardSpec, SEAL,
    };
    use zakura_pir_protocol::transparent::events::{
        ReceiveEvent, SpendEvent, TransparentEvent, Txid,
    };
    use zakura_pir_protocol::transparent::filter::LookupKey;
    use zcash_script::script::Evaluable as _;
    use zcash_transparent::address::TransparentAddress;

    /// The in-process shard service as an exchange: no socket, the
    /// service's own replies.
    struct Service(InProcess);

    impl HttpExchange for Service {
        fn send(&self, request: &HttpRequest) -> Result<HttpReply, HttpFailure> {
            let method = match request.method {
                HttpMethod::Get => "GET",
                HttpMethod::Post => "POST",
            };
            let http = hyper::Request::builder()
                .method(method)
                .uri(&request.path)
                .body(request.body.clone())
                .unwrap();
            let response = self.0.answer(http);
            let status = response.status().as_u16();
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let mut body = response.into_body();
            if (200..300).contains(&status) {
                if body.len() > request.limit {
                    return Err(HttpFailure::TooLarge);
                }
            } else {
                body.truncate(request.error_limit);
            }
            Ok(HttpReply {
                status,
                retry_after,
                map_sha256: None,
                body,
            })
        }
    }

    const START: u64 = 1_000_000;
    const END: u64 = 1_000_099;

    fn script(n: u8) -> Vec<u8> {
        TransparentAddress::PublicKeyHash([n; 20]).script().to_bytes()
    }

    fn txid(n: u8) -> Txid {
        Txid([n; 32])
    }

    fn receive(height: u64, tx: u8, value: u64) -> TransparentEvent {
        TransparentEvent::Receive(ReceiveEvent {
            metadata: None,
            height: height as u32,
            txid: txid(tx),
            transaction_index: 1,
            output_index: 0,
            value,
            coinbase: false,
            pq: false,
        })
    }

    fn spend(height: u64, tx: u8, spent: u8) -> TransparentEvent {
        TransparentEvent::Spend(SpendEvent {
            metadata: None,
            height: height as u32,
            spending_txid: txid(tx),
            transaction_index: 1,
            input_index: 0,
            spent_txid: txid(spent),
            spent_output_index: 0,
            pq: false,
        })
    }

    fn entry(script: Vec<u8>) -> ScriptEntry {
        ScriptEntry {
            script: TableKey::try_from(script).unwrap(),
            origin: ScriptOrigin::Derived,
            required_from: START,
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn target() -> Anchor {
        Anchor {
            height: END,
            hash: synthetic(END).to_display_hex(),
        }
    }

    /// A server that only answers block requests, and fails the first ones.
    struct Blocks {
        fail: usize,
        requests: Arc<AtomicUsize>,
    }

    #[async_trait]
    impl crate::net::LwdServer for Blocks {
        type CompactBlockStream = ReceiverStream<Result<crate::lwd::CompactBlock>>;
        type TransactionStream = ReceiverStream<Result<(u32, Transaction, usize)>>;

        async fn latest_height(&mut self) -> Result<u32> {
            unimplemented!()
        }
        async fn block(&mut self, _: &Network, height: u32) -> Result<crate::lwd::CompactBlock> {
            let request = self.requests.fetch_add(1, Ordering::SeqCst) + 1;
            ensure!(request > self.fail, "server error {request}");
            Ok(crate::lwd::CompactBlock {
                height: u64::from(height),
                hash: vec![height as u8; 32],
                ..Default::default()
            })
        }
        async fn block_range(
            &mut self,
            _: &Network,
            _: u32,
            _: u32,
        ) -> Result<Self::CompactBlockStream> {
            unimplemented!()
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
        async fn tree_state(&mut self, _: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
            unimplemented!()
        }
    }

    /// A chain over a server failing its first `fail` block requests, with
    /// the connections opened, the requests received and the attempts told.
    fn chain(
        fail: usize,
        delay: Duration,
        cancel: CancellationToken,
    ) -> (WalletChain, Arc<AtomicUsize>, Arc<AtomicUsize>, Arc<Mutex<Vec<u32>>>) {
        let attempts = Arc::new(Mutex::new(vec![]));
        let told = attempts.clone();
        let connections = Arc::new(AtomicUsize::new(0));
        let requests = Arc::new(AtomicUsize::new(0));
        let connect: Connect = {
            let (connections, requests) = (connections.clone(), requests.clone());
            Box::new(move || {
                connections.fetch_add(1, Ordering::SeqCst);
                let requests = requests.clone();
                Box::pin(async move { Ok(Box::new(Blocks { fail, requests }) as Client) })
            })
        };
        let mut chain = WalletChain::new(
            Network::Main,
            connect,
            target(),
            BTreeMap::new(),
            Arc::new(move |attempt| told.lock().unwrap().push(attempt)),
            Handle::current(),
            cancel,
        );
        chain.retry_delays = [delay; 2];
        (chain, connections, requests, attempts)
    }

    /// A block request that fails is made again, on a new connection, and
    /// the connection that worked is kept (#1800).
    #[tokio::test]
    async fn a_failed_block_check_is_tried_again() {
        let (chain, connections, requests, attempts) = chain(2, Duration::ZERO, CancellationToken::new());
        let chain = tokio::task::spawn_blocking(move || {
            assert_eq!(chain.hash_at(START), Some(hex::encode([START as u8; 32])));
            assert!(chain.hash_at(START + 1).is_some());
            chain
        })
        .await
        .unwrap();
        assert_eq!(connections.load(Ordering::SeqCst), 3);
        assert_eq!(requests.load(Ordering::SeqCst), 4);
        assert_eq!(chain.failure(), None);
        assert_eq!(*attempts.lock().unwrap(), [2, 3, 1]);
    }

    /// After the third failure the server's last error is reported, and no
    /// other height is asked for.
    #[tokio::test]
    async fn a_block_check_that_keeps_failing_reports_the_servers_error() {
        let (chain, _, requests, attempts) = chain(usize::MAX, Duration::ZERO, CancellationToken::new());
        let chain = tokio::task::spawn_blocking(move || {
            assert_eq!(chain.is_accepted(START, "00"), Acceptance::Unknown);
            assert_eq!(chain.is_accepted(START + 1, "00"), Acceptance::Unknown);
            chain
        })
        .await
        .unwrap();
        assert_eq!(requests.load(Ordering::SeqCst), 3);
        assert_eq!(*attempts.lock().unwrap(), [2, 3]);
        assert_eq!(
            chain.failure().unwrap(),
            format!("block {START} could not be checked with the wallet's server: server error 3")
        );
    }

    /// A cancel during the wait ends it, and is not a failure.
    #[tokio::test]
    async fn a_cancel_stops_the_block_check() {
        let cancel = CancellationToken::new();
        let (chain, _, requests, _) = chain(usize::MAX, Duration::from_secs(3600), cancel.clone());
        let check = tokio::task::spawn_blocking(move || (chain.hash_at(START), chain.failure()));
        while requests.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        cancel.cancel();
        let result = tokio::time::timeout(Duration::from_secs(10), check).await;
        assert_eq!(result.unwrap().unwrap(), (None, None));
        assert_eq!(requests.load(Ordering::SeqCst), 1);
    }

    /// A server that shows `before` until its shard map was asked for
    /// `switch` times, and `after` from then on.
    struct Growing {
        before: Service,
        after: Service,
        switch: usize,
        maps: Arc<AtomicUsize>,
    }

    impl HttpExchange for Growing {
        fn send(&self, request: &HttpRequest) -> Result<HttpReply, HttpFailure> {
            if request.path.ends_with("/filters/shards") {
                self.maps.fetch_add(1, Ordering::SeqCst);
            }
            if self.maps.load(Ordering::SeqCst) <= self.switch {
                self.before.send(request)
            } else {
                self.after.send(request)
            }
        }
    }

    /// Cover [`target`] from a server one block short of it for its first
    /// `switch` shard maps: what was found, and the maps asked for.
    fn cover_growing(
        name: &str,
        switch: usize,
        wait: TipWait,
        cancel: CancellationToken,
        maps: Arc<AtomicUsize>,
    ) -> tokio::task::JoinHandle<Result<usize>> {
        let dir = temp_dir(name);
        let handle = Handle::current();
        tokio::task::spawn_blocking(move || {
            let (before, after) = (dir.join("before"), dir.join("after"));
            let shard = |end| {
                let events = vec![(LookupKey::legacy(script(1)), receive(START + 10, 1, 50_000))];
                ShardSpec::first(START, end, false, events)
            };
            publish(&before, &[shard(END - 1)], SEAL, synthetic, vec![]);
            let map = publish(&after, &[shard(END)], SEAL, synthetic, vec![]);
            let chain = StaticChain::from_map(&map);
            let exchange = Growing {
                before: Service(InProcess::serve(&before)),
                after: Service(InProcess::serve(&after)),
                switch,
                maps,
            };
            let mut store = open_store(&dir.join("wallet.db"), "key")?;
            let scripts = [entry(script(1))];
            cover(&mut store, &exchange, &chain, &scripts, &target(), &wait, &handle, &cancel)?;
            Ok(store.events()?.len())
        })
    }

    /// A server that has not published the target yet is waited for.
    #[tokio::test]
    async fn a_server_behind_the_target_is_waited_for() -> Result<()> {
        let maps = Arc::new(AtomicUsize::new(0));
        let wait = TipWait {
            poll: Duration::from_millis(1),
            limit: Duration::from_secs(3600),
        };
        let found = cover_growing("transparent_pir_behind", 2, wait, CancellationToken::new(), maps.clone());
        assert_eq!(found.await??, 1);
        assert!(maps.load(Ordering::SeqCst) >= 3);
        Ok(())
    }

    /// One that publishes nothing new for the whole limit fails the lookup.
    #[tokio::test]
    async fn a_server_that_stays_behind_fails_the_lookup() -> Result<()> {
        let maps = Arc::new(AtomicUsize::new(0));
        let wait = TipWait {
            poll: Duration::from_millis(5),
            limit: Duration::from_millis(50),
        };
        let found =
            cover_growing("transparent_pir_stuck", usize::MAX, wait, CancellationToken::new(), maps.clone());
        assert_eq!(
            found.await?.unwrap_err().to_string(),
            format!("the server has not reached height {END} yet")
        );
        assert!(maps.load(Ordering::SeqCst) >= 2);
        Ok(())
    }

    /// A cancel ends the wait for the server at once.
    #[tokio::test]
    async fn a_cancel_stops_the_wait_for_the_server() -> Result<()> {
        let maps = Arc::new(AtomicUsize::new(0));
        let cancel = CancellationToken::new();
        let wait = TipWait {
            poll: Duration::from_secs(3600),
            limit: Duration::from_secs(7200),
        };
        let found = cover_growing("transparent_pir_cancel", usize::MAX, wait, cancel.clone(), maps.clone());
        while maps.load(Ordering::SeqCst) == 0 && !found.is_finished() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        // Let the pass end, so the cancel comes during the wait.
        tokio::time::sleep(Duration::from_millis(200)).await;
        cancel.cancel();
        let found = tokio::time::timeout(Duration::from_secs(10), found).await??;
        assert_eq!(found.unwrap_err().to_string(), "Sync canceled");
        assert_eq!(maps.load(Ordering::SeqCst), 1);
        Ok(())
    }

    /// Passes until the engine is done, as the sync does.
    fn sync(store: &mut SqliteStore, dir: &Path, chain: &StaticChain, scripts: &[ScriptEntry]) -> Result<()> {
        for _ in 0..100 {
            let service = Service(InProcess::serve(dir));
            if pass(store, service, chain, scripts.to_vec(), &target())? == Pass::Complete {
                return Ok(());
            }
        }
        bail!("the sync did not end")
    }

    /// A pass finds the receive and the spend of the wallet's script, through
    /// real filters and private queries, and nothing of another script.
    #[test]
    fn a_pass_finds_the_history_of_the_wallets_scripts_only() -> Result<()> {
        let dir = temp_dir("transparent_pir_pass");
        let published = dir.join("published");
        let events = vec![
            (LookupKey::legacy(script(1)), receive(START + 10, 1, 50_000)),
            (LookupKey::legacy(script(1)), spend(START + 20, 2, 1)),
            (LookupKey::legacy(script(2)), receive(START + 15, 3, 7_000)),
        ];
        let map = publish(&published, &[ShardSpec::first(START, END, true, events)], SEAL, synthetic, vec![]);
        let chain = StaticChain::from_map(&map);
        let mut store = open_store(&dir.join("wallet.db"), "key")?;
        sync(&mut store, &published, &chain, &[entry(script(1))])?;

        let found = store.events()?;
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().all(|stored| stored.script == script(1)));
        assert!(found.iter().any(|stored| stored.event == receive(START + 10, 1, 50_000)));
        assert!(found.iter().any(|stored| stored.event == spend(START + 20, 2, 1)));
        Ok(())
    }

    /// A post-quantum key's receive and spend are found as a script's are.
    #[test]
    fn a_pass_finds_the_history_of_a_post_quantum_key() -> Result<()> {
        let dir = temp_dir("transparent_pir_pq");
        let published = dir.join("published");
        let key = LookupKey::pq(0, 1, [7; 32]);
        let pq = |event: TransparentEvent| match event {
            TransparentEvent::Receive(receive) => {
                TransparentEvent::Receive(ReceiveEvent { pq: true, ..receive })
            }
            TransparentEvent::Spend(spend) => TransparentEvent::Spend(SpendEvent { pq: true, ..spend }),
        };
        let events = vec![
            (key.clone(), pq(receive(START + 10, 1, 50_000))),
            (key.clone(), pq(spend(START + 20, 2, 1))),
        ];
        let map = publish(&published, &[ShardSpec::first(START, END, true, events)], SEAL, synthetic, vec![]);
        let chain = StaticChain::from_map(&map);
        let mut store = open_store(&dir.join("wallet.db"), "key")?;
        let entry = ScriptEntry {
            script: TableKey::try_from(key.clone()).unwrap(),
            origin: ScriptOrigin::Derived,
            required_from: START,
        };
        sync(&mut store, &published, &chain, std::slice::from_ref(&entry))?;

        let found = store.events()?;
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().all(|stored| stored.script == entry.script.as_slice()));
        assert!(found.iter().any(|stored| stored.event == pq(receive(START + 10, 1, 50_000))));
        Ok(())
    }

    /// A rollback forgets what was found above its anchor, and only that.
    #[test]
    fn a_rollback_forgets_what_was_found_above_it() -> Result<()> {
        let dir = temp_dir("transparent_pir_rollback");
        let published = dir.join("published");
        let events = vec![
            (LookupKey::legacy(script(1)), receive(START + 10, 1, 50_000)),
            (LookupKey::legacy(script(1)), spend(START + 20, 2, 1)),
        ];
        let map = publish(&published, &[ShardSpec::first(START, END, true, events)], SEAL, synthetic, vec![]);
        let below = START + 15;
        // The wallet's chain knows every block it synced, the rewind point
        // included.
        let mut chain = StaticChain::from_map(&map);
        chain.hashes.insert(below, synthetic(below).to_display_hex());
        let db = dir.join("wallet.db");
        let mut store = open_store(&db, "key")?;
        sync(&mut store, &published, &chain, &[entry(script(1))])?;
        drop(store);

        let anchor = Anchor {
            height: below,
            hash: synthetic(below).to_display_hex(),
        };
        rollback_store(&db, "key", &anchor)?;
        let mut store = open_store(&db, "key")?;
        let found: Vec<_> = store.events()?.into_iter().map(|stored| stored.event).collect();
        assert_eq!(found, [receive(START + 10, 1, 50_000)]);

        // The next pass finds the spend again.
        sync(&mut store, &published, &chain, &[entry(script(1))])?;
        assert_eq!(store.events()?.len(), 2);
        Ok(())
    }

    /// A rollback of a wallet without a store does not make one; a removal
    /// or a rename of one without a store does nothing.
    #[test]
    fn a_wallet_without_a_store_keeps_having_none() -> Result<()> {
        let dir = temp_dir("transparent_pir_none");
        let db = dir.join("wallet.db");
        let anchor = Anchor {
            height: START,
            hash: synthetic(START).to_display_hex(),
        };
        rollback_store(&db, "key", &anchor)?;
        assert!(!store_dir(&db).exists());
        remove_store(&db)?;
        rename_store(&db, &dir.join("other.db"))?;
        assert!(!store_dir(&dir.join("other.db")).exists());
        Ok(())
    }

    /// The store moves with its wallet, and goes with it.
    #[test]
    fn the_store_moves_and_goes_with_its_wallet() -> Result<()> {
        let dir = temp_dir("transparent_pir_move");
        let (old, new) = (dir.join("old.db"), dir.join("new.db"));
        drop(open_store(&old, "key")?);
        rename_store(&old, &new)?;
        assert!(!store_dir(&old).exists());
        assert!(store_dir(&new).join("store.db").exists());
        remove_store(&new)?;
        assert!(!store_dir(&new).exists());
        Ok(())
    }

    /// A server on the pre-NU8 schema is refused before anything is matched.
    #[test]
    fn a_server_on_another_schema_is_refused() -> Result<()> {
        let dir = temp_dir("transparent_pir_v12");
        let published = dir.join("published");
        let events = vec![(LookupKey::legacy(script(1)), receive(START + 10, 1, 50_000))];
        let map = publish_v12(&published, &[ShardSpec::first(START, END, true, events)], SEAL, synthetic);
        let chain = StaticChain::from_map(&map);
        let mut store = open_store(&dir.join("wallet.db"), "key")?;
        let error = sync(&mut store, &published, &chain, &[entry(script(1))]).unwrap_err();
        assert!(
            error.to_string().contains("the server serves transparent-shard-v12"),
            "{error:#}"
        );
        assert!(store.events()?.is_empty());
        Ok(())
    }

    /// Counts what goes through an exchange.
    struct Metered<E> {
        inner: E,
        requests: std::cell::Cell<u64>,
        bytes: std::cell::Cell<u64>,
    }

    impl<E: HttpExchange> HttpExchange for Metered<E> {
        fn send(&self, request: &HttpRequest) -> Result<HttpReply, HttpFailure> {
            let reply = self.inner.send(request)?;
            self.requests.set(self.requests.get() + 1);
            self.bytes
                .set(self.bytes.get() + (request.body.len() + reply.body.len()) as u64);
            Ok(reply)
        }
    }

    /// Live: one unused script synced on Mainnet from `ZKOOL_PIR_FROM`
    /// (default 3,000,000) to the map's tip, with what it cost. Run by hand
    /// with `--ignored --nocapture`; the chain view is the map's own.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs the Mainnet server"]
    async fn mainnet_pass_cost() -> Result<()> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let from: u64 = std::env::var("ZKOOL_PIR_FROM")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3_000_000);
        let dir = temp_dir("transparent_pir_mainnet");
        let route = Route::Direct(reqwest::Client::new());
        let server = crate::net::pir::DEFAULT_SERVER.to_owned();
        let handle = Handle::current();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let metered = Metered {
                inner: Exchange::new(route, &server, handle, CancellationToken::new()),
                requests: Default::default(),
                bytes: Default::default(),
            };
            let mut http = TransparentPirHttp::new(&metered, MAX_REPLY_BYTES);
            let (mut filters, mut shards) = http.split();
            let (map, _, _) = publication(&mut filters, &mut shards)?;
            let chain = StaticChain::from_map(&map);
            let tip = chain.tip().unwrap();
            let mut store = open_store(&dir.join("wallet.db"), "key")?;
            let scripts = vec![ScriptEntry {
                script: TableKey::try_from(script(0xa5)).unwrap(),
                origin: ScriptOrigin::Derived,
                required_from: from,
            }];
            let started = std::time::Instant::now();
            let mut passes = 0;
            while pass(&mut store, &metered, &chain, scripts.clone(), &tip)? == Pass::More {
                passes += 1;
            }
            eprintln!(
                "from {from} to {}: {} passes, {} requests, {} bytes, {:?}",
                tip.height,
                passes + 1,
                metered.requests.get(),
                metered.bytes.get(),
                started.elapsed()
            );
            Ok(())
        })
        .await?
    }

    /// The crate's txid display publication as an exchange: one recent
    /// shard that holds no entry.
    struct Displays(zakura_pir_client::transparent::testing::TxidPublication);

    impl HttpExchange for Displays {
        fn send(&self, request: &HttpRequest) -> Result<HttpReply, HttpFailure> {
            Ok(self.0.answer(request.method, &request.path, &request.body))
        }
    }

    /// A display lookup sends its whole private transcript, and a txid the
    /// server holds no entry for is not covered yet (#1788).
    #[test]
    fn a_display_lookup_of_a_txid_without_an_entry_is_not_covered_yet() {
        let publication = zakura_pir_client::transparent::testing::TxidPublication::new(100, 200);
        let metered = Metered {
            inner: Displays(publication),
            requests: Default::default(),
            bytes: Default::default(),
        };
        let service = TxidDisplayService::new();
        let found = display_entry(&service, &metered, [7; 32], 150);
        assert_eq!(found, Err(PirError::NotYetCovered));
        assert!(metered.requests.get() > 2, "the private query was sent");
    }

    /// Live: the display entry of `ZKOOL_PIR_TXID` (`<txid as shown>:<height>`)
    /// on Mainnet, twice, with what each lookup cost: the first sets the
    /// client up. Run by hand with `--ignored --nocapture`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs the Mainnet server"]
    async fn mainnet_display_cost() -> Result<()> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let given = std::env::var("ZKOOL_PIR_TXID").context("ZKOOL_PIR_TXID=<txid>:<height>")?;
        let (txid, height) = given.split_once(':').context("<txid>:<height>")?;
        let mut txid: [u8; 32] = hex::decode(txid)?.try_into().map_err(|_| anyhow!("a txid"))?;
        txid.reverse();
        let height: u32 = height.parse()?;
        let route = Route::Direct(reqwest::Client::new());
        let server = crate::net::pir::DEFAULT_SERVER.to_owned();
        let handle = Handle::current();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let metered = Metered {
                inner: Exchange::new(route, &server, handle, CancellationToken::new()),
                requests: Default::default(),
                bytes: Default::default(),
            };
            let service = TxidDisplayService::new();
            for lookup in ["first", "second"] {
                let (requests, bytes) = (metered.requests.get(), metered.bytes.get());
                let started = std::time::Instant::now();
                let entry = display_entry(&service, &metered, txid, height);
                eprintln!(
                    "{lookup} lookup: {} requests, {} bytes, {:?}: {entry:?}",
                    metered.requests.get() - requests,
                    metered.bytes.get() - bytes,
                    started.elapsed()
                );
            }
            Ok(())
        })
        .await?
    }

    /// Answers one request with `reply`, and returns the URL it serves.
    async fn serve_once(reply: &'static [u8]) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            socket.write_all(reply).await.unwrap();
        });
        url
    }

    fn request(path: &str, error_limit: usize) -> HttpRequest {
        HttpRequest {
            method: HttpMethod::Get,
            path: path.to_owned(),
            template: path.to_owned(),
            body: Vec::new(),
            limit: 1 << 20,
            error_limit,
        }
    }

    fn exchange(url: &str, cancel: CancellationToken) -> Exchange {
        let route = Route::Direct(reqwest::Client::builder().no_proxy().build().unwrap());
        Exchange::new(route, &format!("{url}/"), Handle::current(), cancel)
    }

    /// A refusal comes back as it arrived: its status, the headers the
    /// engine reads, and the start of its body.
    #[tokio::test]
    async fn the_exchange_returns_a_refusal_as_it_arrived() {
        let url = serve_once(
            b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 7\r\nX-Txid-Map-Sha256: abcd\r\n\
              Content-Length: 10\r\nConnection: close\r\n\r\nbusy, wait",
        )
        .await;
        let exchange = exchange(&url, CancellationToken::new());
        let reply = tokio::task::spawn_blocking(move || {
            exchange.send(&request("/transparent/v1/shards/init", 4))
        })
        .await
        .unwrap()
        .unwrap();
        assert_eq!(reply.status, 429);
        assert_eq!(reply.retry_after.as_deref(), Some("7"));
        assert_eq!(reply.map_sha256.as_deref(), Some("abcd"));
        assert_eq!(reply.body, b"busy");
    }

    /// A cancel fails the request before anything is sent.
    #[tokio::test]
    async fn a_cancelled_exchange_sends_nothing() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let cancel = CancellationToken::new();
        cancel.cancel();
        let exchange = exchange(&url, cancel);
        let result = tokio::task::spawn_blocking(move || exchange.send(&request("/", 0)))
            .await
            .unwrap();
        assert_eq!(result.unwrap_err(), HttpFailure::Cancelled);
        assert!(tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err());
    }

    /// A server that cannot be reached is an outage, as the engine counts it.
    #[tokio::test]
    async fn an_unreachable_server_is_unreachable() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let exchange = exchange(&url, CancellationToken::new());
        let result = tokio::task::spawn_blocking(move || exchange.send(&request("/", 0)))
            .await
            .unwrap();
        assert_eq!(result.unwrap_err(), HttpFailure::Unreachable);
    }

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
