//! Transparent address discovery: derive addresses past the ones the
//! wallet knows and keep the used ones, within a gap limit.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use anyhow::{Context as _, Result};
use sqlx::SqliteConnection;
use tokio_stream::StreamExt;
use tokio_util::sync::CancellationToken;

use crate::account::{get_birth_height, is_receiving_index, set_receiving_index};
use crate::api::coin::{Coin, Network};
use crate::db::{
    begin_immediate, get_account_dindex, sapling_viewing_keys, store_account_transparent_addr,
};
use crate::net::pir::PirMode;
use crate::transparent_keys::{
    ensure_pq_addresses_of, ensure_transparent_address, post_quantum_start, DerivedTransparentAddr,
    TransparentKeySource, PQ_SCOPE,
};
use super::transparent_pir::{run_mode, PrivateLookupFailed};
use crate::net::pq_support::PqLookups;
use crate::net::transparent_pir::OnAttempt;
use crate::Client;

/// Scan the account's transparent address chains, reporting each address
/// through `progress_fn` as it is tried and each attempt of a private lookup
/// through `on_attempt`, and return how many were added.
/// Runs to the end, or to the cancel, in the caller's task: its error is
/// the caller's to report, where a detached task dropped it (#1502).
///
/// With the Private details setting on, the addresses are looked up
/// through Transparent PIR (#1788). A lookup that fails ends the scan with
/// [`PrivateLookupFailed`], keeping what it had found; the server is asked
/// about each address only with `public_lookup`, the user's agreement for
/// this scan, where the setting leaves the choice.
#[allow(clippy::too_many_arguments)]
pub async fn transparent_sweep(
    c: &Coin,
    connection: &mut SqliteConnection,
    client: &mut Client,
    account: u32,
    end_height: u32,
    gap_limit: u32,
    public_lookup: bool,
    progress_fn: impl Fn(String),
    on_attempt: OnAttempt,
    cancellation_token: CancellationToken,
) -> Result<usize> {
    let network = &c.network();
    let source = TransparentKeySource::load(network, &mut *connection, account).await?;
    let (use_internal,): (bool,) =
        sqlx::query_as("SELECT use_internal FROM accounts WHERE id_account = ?")
            .bind(account)
            .fetch_optional(&mut *connection)
            .await?
            .ok_or_else(|| anyhow::anyhow!("account {account} not found"))?;
    let start_height = get_birth_height(&mut *connection, account).await?;
    let mode = run_mode(PirMode::load(network, connection).await?, public_lookup);
    if mode != PirMode::Off {
        return private_scan(
            c,
            connection,
            client,
            account,
            &source,
            start_height,
            end_height,
            gap_limit,
            use_internal,
            &progress_fn,
            on_attempt,
            cancellation_token,
        )
        .await
        .map_err(|e| PrivateLookupFailed::new(mode, &e).into());
    }
    scan_transparent_addresses(
        network,
        connection,
        client,
        &c.url,
        account,
        &source,
        start_height,
        end_height,
        gap_limit,
        use_internal,
        progress_fn,
        cancellation_token,
    )
    .await
}

/// Walk the external and change chains, and the post-quantum one from NU8 for
/// an account that has it, from index 0, asking the server for each address's
/// history. A used external or change address is stored together with its
/// counterpart on the other of the two chains (the change one only when the
/// account uses internal change); the scan of a chain ends after `gap_limit`
/// consecutive unused addresses, a used one resetting the count. The
/// account's receiving index then moves up to the highest used external
/// index, never down, and the addresses the wallet can have handed out up to
/// it are stored too, used or not (#1752). The post-quantum chain has its own key indexes
/// (ZIP 333): its index moves up to the highest used one, and every address
/// up to it is stored. Returns how many addresses were added.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn scan_transparent_addresses(
    network: &Network,
    connection: &mut SqliteConnection,
    client: &mut Client,
    server: &str,
    account: u32,
    source: &TransparentKeySource,
    start_height: u32,
    end_height: u32,
    gap_limit: u32,
    use_internal: bool,
    progress_fn: impl Fn(String),
    cancellation_token: CancellationToken,
) -> Result<usize> {
    let mut n_added = 0;
    // A server without post-quantum support refuses those addresses: the
    // post-quantum chain is then left unscanned, and the others are kept.
    let mut pq_lookups = PqLookups::new(server);
    // The highest used post-quantum key index.
    let mut pq_used = None;
    // A cancel leaves both loops rather than the function, so the receiving
    // index below still moves past the addresses stored so far (#1491).
    'scan: for scope in [0, 1, PQ_SCOPE] {
        let start_height = match post_quantum_start(network) {
            _ if scope != PQ_SCOPE => start_height,
            Some(nu8) if source.has_post_quantum() && nu8 <= end_height => start_height.max(nu8),
            _ => continue,
        };
        let mut dindex = 0;
        let mut gap = 0;
        loop {
            let addr = source.derive(network, scope, dindex).await?;
            progress_fn(addr.address.clone());

            tokio::select! {
                _ = cancellation_token.cancelled() => {
                    break 'scan;
                }

                txids = client
                    .taddress_txs(network, &addr.address, start_height, end_height)
                    => {
                    let mut txids = match txids {
                        Ok(txids) => txids,
                        Err(e) if scope == PQ_SCOPE => {
                            pq_lookups.failed(e.context(format!(
                                "the history of {} could not be read",
                                addr.address
                            )))?;
                            continue 'scan;
                        }
                        Err(e) => return Err(e),
                    };
                    // The first read is where a server that opens the stream
                    // and never answers parks the scan; it is raced against
                    // the token too, and dropping the stream ends the reader
                    // (#1481). A stream that fails before its first item is
                    // not an unused address (V12 F-77).
                    let first = tokio::select! {
                        _ = cancellation_token.cancelled() => break 'scan,
                        m = txids.next() => m,
                    };
                    let used = match first {
                        Some(Ok(_)) => true,
                        Some(Err(e)) => {
                            let e = e.context(format!(
                                "the history of {} could not be read",
                                addr.address
                            ));
                            if scope != PQ_SCOPE {
                                return Err(e);
                            }
                            pq_lookups.failed(e)?;
                            continue 'scan;
                        }
                        None => false,
                    };
                    if scope == PQ_SCOPE {
                        pq_lookups.answered();
                    }
                    if used {
                        // A used address resets the gap count: only
                        // consecutive unused addresses end the scan.
                        gap = 0;
                        if keep_used(network, connection, source, account, scope, dindex, addr, use_internal)
                            .await?
                        {
                            n_added += 1;
                        }
                        if scope == PQ_SCOPE {
                            pq_used = Some(dindex);
                        }
                    } else {
                        gap += 1;
                    }
                    dindex += 1;
                    if gap > gap_limit {
                        break;
                    }
                }
            }
        }
    }
    Ok(n_added + finish(network, connection, source, account, use_internal, pq_used).await?)
}

/// [`scan_transparent_addresses`] through Transparent PIR. Each chain's
/// window, from index 0 to `gap_limit` + 1 addresses past its highest used
/// one, is looked up at once, and widened until it ends that way; the same
/// addresses are then stored. A cancel or a failed lookup keeps what the
/// lookups done so far found, as the public scan does (#1491).
#[allow(clippy::too_many_arguments)]
async fn private_scan(
    c: &Coin,
    connection: &mut SqliteConnection,
    client: &mut Client,
    account: u32,
    source: &TransparentKeySource,
    start_height: u32,
    end_height: u32,
    gap_limit: u32,
    use_internal: bool,
    progress_fn: &impl Fn(String),
    on_attempt: OnAttempt,
    cancellation_token: CancellationToken,
) -> Result<usize> {
    let network = &c.network();
    let end = super::continuity::ServerHeaders::default()
        .get(&mut **client, network, end_height)
        .await?;
    let mut lookup = PirLookup {
        c,
        account,
        from: start_height,
        end,
        on_attempt,
        cancel: cancellation_token.clone(),
    };
    windowed_scan(
        network,
        connection,
        &mut lookup,
        account,
        source,
        end_height,
        gap_limit,
        use_internal,
        progress_fn,
        cancellation_token,
    )
    .await
}

/// Which of a window's addresses have a history.
trait UsedLookup {
    async fn used(
        &mut self,
        connection: &mut SqliteConnection,
        addresses: &[String],
    ) -> Result<HashSet<String>>;
}

/// Through Transparent PIR, from the account's birth through `end`.
struct PirLookup<'a> {
    c: &'a Coin,
    account: u32,
    from: u32,
    end: super::BlockHeader,
    on_attempt: OnAttempt,
    cancel: CancellationToken,
}

impl UsedLookup for PirLookup<'_> {
    async fn used(
        &mut self,
        connection: &mut SqliteConnection,
        addresses: &[String],
    ) -> Result<HashSet<String>> {
        let (c, account, from) = (self.c, self.account, self.from);
        (self.on_attempt)(1);
        super::transparent_pir::used_addresses(
            c,
            connection,
            account,
            addresses,
            from,
            &self.end,
            self.on_attempt.clone(),
            self.cancel.clone(),
        )
        .await
    }
}

/// The window walk of [`private_scan`], over any lookup.
#[allow(clippy::too_many_arguments)]
async fn windowed_scan(
    network: &Network,
    connection: &mut SqliteConnection,
    lookup: &mut impl UsedLookup,
    account: u32,
    source: &TransparentKeySource,
    end_height: u32,
    gap_limit: u32,
    use_internal: bool,
    progress_fn: &impl Fn(String),
    cancellation_token: CancellationToken,
) -> Result<usize> {
    let mut scopes = vec![0, 1];
    if source.has_post_quantum() && post_quantum_start(network).is_some_and(|nu8| nu8 <= end_height) {
        scopes.push(PQ_SCOPE);
    }
    let mut derived: BTreeMap<u32, Vec<DerivedTransparentAddr>> = BTreeMap::new();
    let mut used: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let mut failure = None;
    loop {
        let mut widened = false;
        for &scope in &scopes {
            let want = used
                .get(&scope)
                .and_then(|indexes| indexes.last())
                .map_or(0, |last| last + 1)
                + gap_limit
                + 1;
            let window = derived.entry(scope).or_default();
            while (window.len() as u32) < want {
                let addr = source.derive(network, scope, window.len() as u32).await?;
                progress_fn(addr.address.clone());
                window.push(addr);
                widened = true;
            }
        }
        if !widened || cancellation_token.is_cancelled() {
            break;
        }
        let addresses: Vec<String> = derived
            .values()
            .flatten()
            .map(|addr| addr.address.clone())
            .collect();
        let found = lookup.used(connection, &addresses).await;
        let found = match found {
            Ok(found) => found,
            Err(_) if cancellation_token.is_cancelled() => break,
            Err(e) => {
                failure = Some(e);
                break;
            }
        };
        for (&scope, window) in &derived {
            for (dindex, addr) in window.iter().enumerate() {
                if found.contains(&addr.address) {
                    used.entry(scope).or_default().insert(dindex as u32);
                }
            }
        }
    }
    let mut n_added = 0;
    let mut pq_used = None;
    for (scope, indexes) in used {
        let window = &derived[&scope];
        for dindex in indexes {
            let addr = window[dindex as usize].clone();
            if keep_used(network, connection, source, account, scope, dindex, addr, use_internal).await? {
                n_added += 1;
            }
            if scope == PQ_SCOPE {
                pq_used = Some(dindex);
            }
        }
    }
    let finished = finish(network, connection, source, account, use_internal, pq_used)
        .await
        .context("Cannot store the addresses found")?;
    match failure {
        Some(error) => Err(error),
        None => Ok(n_added + finished),
    }
}

/// Store the used address at `dindex` of `scope`, and its counterpart on
/// the other of the external and change chains (the change one only when
/// the account uses internal change). Post-quantum key indexes are their
/// own (ZIP 333): a used one says nothing of the other chains at its
/// index, nor they of it (#1751). Whether the address was new.
#[allow(clippy::too_many_arguments)]
async fn keep_used(
    network: &Network,
    connection: &mut SqliteConnection,
    source: &TransparentKeySource,
    account: u32,
    scope: u32,
    dindex: u32,
    addr: DerivedTransparentAddr,
    use_internal: bool,
) -> Result<bool> {
    let added = store_account_transparent_addr(
        connection,
        account,
        scope,
        dindex,
        addr.sk,
        &addr.pk,
        &addr.address,
        false,
    )
    .await?;
    if scope != PQ_SCOPE {
        for (other, wanted) in [(0, true), (1, use_internal)] {
            if other != scope && wanted {
                ensure_transparent_address(connection, network, source, account, other, dindex).await?;
            }
        }
    }
    Ok(added)
}

/// After a scan: the receiving and post-quantum indexes move up, and the
/// addresses the wallet can have handed out below them are stored. How
/// many were added.
async fn finish(
    network: &Network,
    connection: &mut SqliteConnection,
    source: &TransparentKeySource,
    account: u32,
    use_internal: bool,
    pq_used: Option<u32>,
) -> Result<usize> {
    let mut n_added = 0;
    // Advance the account dindex to the greatest stored external (scope 0)
    // index, never backwards. The scan above stores a used address with its
    // counterpart, and address generation keeps accounts.dindex at the
    // newest row, so the table's max external dindex is the receiving
    // frontier. An index with no valid Sapling address is no receiving
    // index: the account then moves to the next one that is (#1810).
    let mut db_tx = begin_immediate(connection).await?;
    let frontier: u32 = sqlx::query_scalar(
        "SELECT max(
            dindex,
            COALESCE(
                (SELECT max(dindex) FROM transparent_address_accounts
                 WHERE account = accounts.id_account AND scope = 0),
                0))
        FROM accounts WHERE id_account = ?",
    )
    .bind(account)
    .fetch_one(&mut *db_tx)
    .await?;
    set_receiving_index(network, &mut db_tx, account, frontier).await?;
    db_tx.commit().await?;
    // The post-quantum index moves up to the highest used one too, and
    // the unused addresses below it are stored: the wallet that used it
    // handed those out first, and they may be paid later (#1751).
    if let Some(pq_used) = pq_used {
        sqlx::query("UPDATE accounts SET pqindex = max(pqindex, ?1) WHERE id_account = ?2")
            .bind(pq_used)
            .bind(account)
            .execute(&mut *connection)
            .await?;
        n_added += ensure_pq_addresses_of(network, connection, source, account).await?;
    }
    n_added += store_handed_out_addresses(network, connection, source, account, use_internal).await?;
    Ok(n_added)
}

/// Store the receiving addresses the wallet can have handed out up to the
/// account's receiving index, used or not, each with its change address when
/// the account uses internal change. Another install of the seed may have
/// shown one that is paid later, and the regular sync only watches stored
/// addresses (#1752). The indexes "next address" skips are left to the
/// search, which stores them when used. Returns how many rows were added.
async fn store_handed_out_addresses(
    network: &Network,
    connection: &mut SqliteConnection,
    source: &TransparentKeySource,
    account: u32,
    use_internal: bool,
) -> Result<usize> {
    let dindex = get_account_dindex(connection, account).await?;
    let skeys = sapling_viewing_keys(connection, account).await?;
    let mut added = 0;
    for index in (0..=dindex).filter(|index| is_receiving_index(skeys.as_ref(), *index)) {
        for (scope, wanted) in [(0, true), (1, use_internal)] {
            if wanted
                && ensure_transparent_address(connection, network, source, account, scope, index)
                    .await?
            {
                added += 1;
            }
        }
    }
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::create_schema;
    use crate::lwd::CompactBlock;
    use crate::net::LwdServer;
    use crate::transparent_keys::tests::software_keys;
    use sqlx::Connection;
    use zcash_keys::encoding::AddressCodec as _;
    use std::collections::{HashMap, HashSet};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use tokio_stream::wrappers::ReceiverStream;
    use tonic::async_trait;
    use zcash_primitives::transaction::{Transaction, TransactionData, TxVersion};
    use zcash_protocol::consensus::{BlockHeight, BranchId};

    /// A lightwalletd that knows which addresses have history, and counts how
    /// many it was asked about.
    struct UsedAddresses(HashSet<String>, Arc<AtomicUsize>);

    fn empty_tx() -> Transaction {
        TransactionData::<zcash_primitives::transaction::Authorized>::from_parts(
            TxVersion::V5,
            BranchId::Nu5,
            0,
            BlockHeight::from_u32(0),
            None,
            None,
            None,
            None,
        )
        .unwrap()
        .freeze()
        .unwrap()
    }

    #[async_trait]
    impl LwdServer for UsedAddresses {
        type CompactBlockStream = ReceiverStream<Result<CompactBlock>>;
        type TransactionStream = ReceiverStream<Result<(u32, Transaction, usize)>>;

        async fn latest_height(&mut self) -> Result<u32> {
            unimplemented!()
        }
        async fn block(&mut self, _: &Network, height: u32) -> Result<CompactBlock> {
            Ok(CompactBlock {
                height: height.into(),
                hash: vec![1; 32],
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
            taddress: &str,
            _: u32,
            _: u32,
        ) -> Result<Self::TransactionStream> {
            self.1.fetch_add(1, Ordering::SeqCst);
            let (tx, rx) = tokio::sync::mpsc::channel(1);
            if self.0.contains(taddress) {
                tx.send(Ok((100, empty_tx(), 0))).await.unwrap();
            }
            Ok(ReceiverStream::new(rx))
        }
        async fn mempool_stream(&mut self, _: &Network) -> Result<Self::TransactionStream> {
            unimplemented!()
        }
        async fn tree_state(&mut self, _: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
            unimplemented!()
        }
    }

    /// An account at receiving index 2, without a Sapling key: every index
    /// is one it can have handed out, so a search stores 0 to 2 whatever it
    /// finds (#1752).
    async fn test_db(use_internal: bool) -> Result<SqliteConnection> {
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        create_schema(&mut db).await?;
        sqlx::query("INSERT INTO accounts(id_account, name, aindex, dindex, def_dindex, birth, position, use_internal, hidden, saved, hw)
            VALUES (1, 'a', 0, 2, 2, 1, 1, ?, FALSE, FALSE, 0)")
            .bind(use_internal)
            .execute(&mut db)
            .await?;
        crate::db::init_account_transparent(&mut db, 1, 1).await?;
        Ok(db)
    }

    async fn stored(db: &mut SqliteConnection) -> Result<Vec<(u32, u32)>> {
        let rows = sqlx::query_as(
            "SELECT scope, dindex FROM transparent_address_accounts WHERE account = 1 ORDER BY scope, dindex",
        )
        .fetch_all(db)
        .await?;
        Ok(rows)
    }

    async fn run(
        db: &mut SqliteConnection,
        used: &[(u32, u32)],
        gap_limit: u32,
        use_internal: bool,
    ) -> Result<(usize, Vec<String>)> {
        let (xvk, xsk) = software_keys();
        let source = TransparentKeySource::software(xvk, Some(xsk));
        let mut addresses = HashSet::new();
        for &(scope, dindex) in used {
            addresses.insert(source.derive(&Network::Main, scope, dindex).await?.address);
        }
        let mut client: Client = Box::new(UsedAddresses(addresses, Default::default()));
        let tried = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let seen = tried.clone();
        let added = scan_transparent_addresses(
            &Network::Main,
            db,
            &mut client,
            "sweep-test",
            1,
            &source,
            1,
            1000,
            gap_limit,
            use_internal,
            move |a| seen.lock().unwrap().push(a),
            CancellationToken::new(),
        )
        .await?;
        let tried = tried.lock().unwrap().clone();
        Ok((added, tried))
    }

    /// Transparent PIR that knows which addresses have history, and counts
    /// its lookups.
    struct KnownHistory(HashSet<String>, usize);

    impl UsedLookup for KnownHistory {
        async fn used(
            &mut self,
            _: &mut SqliteConnection,
            addresses: &[String],
        ) -> Result<HashSet<String>> {
            self.1 += 1;
            Ok(addresses.iter().filter(|a| self.0.contains(*a)).cloned().collect())
        }
    }

    /// The private sweep, with `used` as the addresses with history: how
    /// many it added and how many lookups it made.
    async fn run_private(
        db: &mut SqliteConnection,
        used: &[(u32, u32)],
        gap_limit: u32,
        use_internal: bool,
    ) -> Result<(usize, usize)> {
        let (xvk, xsk) = software_keys();
        let source = TransparentKeySource::software(xvk, Some(xsk));
        let mut addresses = HashSet::new();
        for &(scope, dindex) in used {
            addresses.insert(source.derive(&Network::Main, scope, dindex).await?.address);
        }
        let mut lookup = KnownHistory(addresses, 0);
        let added = windowed_scan(
            &Network::Main,
            db,
            &mut lookup,
            1,
            &source,
            1000,
            gap_limit,
            use_internal,
            &|_| {},
            CancellationToken::new(),
        )
        .await?;
        Ok((added, lookup.1))
    }

    /// Through Transparent PIR, the sweep keeps the addresses the public
    /// one keeps (#1788): a window per chain, widened while a used address
    /// sits within the gap limit of its end.
    #[tokio::test]
    async fn the_private_sweep_keeps_what_the_public_one_keeps() -> Result<()> {
        // The used addresses, the gap limit, whether change is internal.
        type Case = (&'static [(u32, u32)], u32, bool);
        let cases: [Case; 5] = [
            (&[], 2, false),
            (&[(0, 0), (0, 3)], 2, false),
            (&[(0, 1)], 1, true),
            (&[(1, 4)], 5, false),
            (&[(0, 2), (0, 5), (0, 8), (1, 11)], 3, true),
        ];
        for (used, gap_limit, use_internal) in cases {
            let mut public = test_db(use_internal).await?;
            let (public_added, _) = run(&mut public, used, gap_limit, use_internal).await?;
            let mut private = test_db(use_internal).await?;
            let (private_added, _) = run_private(&mut private, used, gap_limit, use_internal).await?;
            assert_eq!(private_added, public_added, "{used:?}");
            assert_eq!(stored(&mut private).await?, stored(&mut public).await?, "{used:?}");
        }
        Ok(())
    }

    /// A chain of used addresses each within the gap of the last takes a
    /// lookup per widening, and one more to see the window end unused.
    #[tokio::test]
    async fn the_private_sweep_widens_its_window_while_it_finds_history() -> Result<()> {
        let mut db = test_db(false).await?;
        let (_, lookups) = run_private(&mut db, &[], 2, false).await?;
        assert_eq!(lookups, 1);
        let mut db = test_db(false).await?;
        let (_, lookups) = run_private(&mut db, &[(0, 2), (0, 5), (0, 8)], 2, false).await?;
        assert_eq!(lookups, 4);
        assert_eq!(stored(&mut db).await?, (0..=8).map(|i| (0, i)).collect::<Vec<_>>());
        Ok(())
    }

    /// A private lookup that finds the address at index 2, then fails.
    struct FailsLater(String, usize);

    impl UsedLookup for FailsLater {
        async fn used(&mut self, _: &mut SqliteConnection, _: &[String]) -> Result<HashSet<String>> {
            self.1 += 1;
            anyhow::ensure!(self.1 == 1, "server error");
            Ok(HashSet::from([self.0.clone()]))
        }
    }

    /// A lookup that fails after others succeeded fails the scan, and what
    /// they found is kept (#1800).
    #[tokio::test]
    async fn a_failed_private_sweep_keeps_what_it_found() -> Result<()> {
        let mut db = test_db(false).await?;
        let (xvk, xsk) = software_keys();
        let source = TransparentKeySource::software(xvk, Some(xsk));
        let used = source.derive(&Network::Main, 0, 5).await?.address;
        let result = windowed_scan(
            &Network::Main,
            &mut db,
            &mut FailsLater(used, 0),
            1,
            &source,
            1000,
            5,
            false,
            &|_| {},
            CancellationToken::new(),
        )
        .await;
        assert_eq!(result.unwrap_err().to_string(), "server error");
        assert_eq!(stored(&mut db).await?, (0..=5).map(|i| (0, i)).collect::<Vec<_>>());
        Ok(())
    }

    /// When the private lookup fails, the server is asked about addresses
    /// only with the user's agreement, and never under Always (#1800).
    #[tokio::test]
    async fn a_failed_private_sweep_asks_publicly_only_when_agreed() -> Result<()> {
        let path = std::env::temp_dir().join(format!("sweep_{}.db", uuid::Uuid::new_v4()));
        let coin = Coin::new(Some(0))
            .set_lwd(0, "http://127.0.0.1:1".to_string())?
            .set_transport(0)?
            .open_database(path.to_str().unwrap().to_string(), None)
            .await?;
        let mut db = coin.get_connection().await?;
        let (xvk, xsk) = software_keys();
        sqlx::query("INSERT INTO accounts(id_account, name, aindex, dindex, def_dindex, birth, position, use_internal, hidden, saved, hw)
            VALUES (1, 'a', 0, 0, 0, 1, 1, FALSE, FALSE, FALSE, 0)")
            .execute(&mut *db)
            .await?;
        crate::db::init_account_transparent(&mut db, 1, 1).await?;
        crate::db::store_account_transparent_sk(&mut db, 1, &xsk).await?;
        crate::db::store_account_transparent_vk(&mut db, 1, &xvk).await?;
        for (mode, public, goes_public) in [
            (PirMode::WhenPossible, false, false),
            (PirMode::WhenPossible, true, true),
            (PirMode::Always, false, false),
            (PirMode::Always, true, false),
        ] {
            // Nothing listens there: every private lookup fails.
            crate::details::set_private_details(&coin, mode, "http://127.0.0.1:1").await?;
            let asked = Arc::new(AtomicUsize::new(0));
            let mut client: Client = Box::new(UsedAddresses(HashSet::new(), asked.clone()));
            let token = CancellationToken::new();
            let result =
                transparent_sweep(&coin, &mut db, &mut client, 1, 1000, 2, public, |_| {}, Arc::new(|_| {}), token).await;
            assert_eq!(asked.load(Ordering::SeqCst) > 0, goes_public, "{mode:?} {public}");
            assert_eq!(result.is_ok(), goes_public, "{mode:?} {public}");
            if let Err(e) = result {
                let failed = e.downcast_ref::<PrivateLookupFailed>().unwrap();
                assert_eq!(failed.can_go_public, mode == PirMode::WhenPossible);
                assert!(!failed.reason.is_empty());
            }
        }
        Ok(())
    }

    /// A server whose history stream fails before its first item.
    struct BrokenHistory;

    #[async_trait]
    impl LwdServer for BrokenHistory {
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
            let (tx, rx) = tokio::sync::mpsc::channel(1);
            tx.send(Err(anyhow::anyhow!("connection reset"))).await.unwrap();
            Ok(ReceiverStream::new(rx))
        }
        async fn mempool_stream(&mut self, _: &Network) -> Result<Self::TransactionStream> {
            unimplemented!()
        }
        async fn tree_state(&mut self, _: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
            unimplemented!()
        }
    }

    // A history stream that dies is not an empty history (#1474, V12 F-77):
    // the sweep must not count the address as unused, and the transparent
    // scan must not checkpoint past transactions it never saw.

    #[tokio::test]
    async fn a_failed_history_stream_fails_the_sweep_instead_of_counting_as_unused() -> Result<()> {
        let mut db = test_db(false).await?;
        let (xvk, xsk) = software_keys();
        let source = TransparentKeySource::software(xvk, Some(xsk));
        let mut client: Client = Box::new(BrokenHistory);
        let r = scan_transparent_addresses(
            &Network::Main,
            &mut db,
            &mut client,
            "sweep-test",
            1,
            &source,
            1,
            1000,
            2,
            false,
            |_| {},
            CancellationToken::new(),
        )
        .await;
        let err = format!("{:#}", r.unwrap_err());
        assert!(err.contains("could not be read"), "{err}");
        assert!(err.contains("connection reset"), "{err}");
        assert!(stored(&mut db).await?.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn a_failed_history_stream_fails_the_transparent_scan_and_keeps_the_checkpoint() -> Result<()> {
        let mut db = test_db(false).await?;
        let (xvk, xsk) = software_keys();
        let source = TransparentKeySource::software(xvk, Some(xsk));
        let addr = source.derive(&Network::Main, 0, 0).await?;
        crate::db::store_account_transparent_addr(&mut db, 1, 0, 0, addr.sk, &addr.pk, &addr.address, false)
            .await?;
        let mut client: Client = Box::new(BrokenHistory);
        let r = super::super::transparent::transparent_sync(
            &Network::Main,
            &mut db,
            &mut client,
            "sweep-test",
            &[1],
            1,
            500,
            CancellationToken::new(),
        )
        .await;
        let err = format!("{:#}", r.unwrap_err());
        assert!(err.contains("failed") && err.contains("connection reset"), "{err}");
        let (h,): (u32,) =
            sqlx::query_as("SELECT height FROM sync_heights WHERE account = 1 AND pool = 0")
                .fetch_one(&mut db)
                .await?;
        assert_eq!(h, 1, "the checkpoint stays where the stream left it");
        Ok(())
    }

    /// A lightwalletd that cancels the sweep when asked about one address,
    /// as a Stop pressed at that moment would.
    struct CancelAt {
        used: HashSet<String>,
        at: String,
        token: CancellationToken,
    }

    #[async_trait]
    impl LwdServer for CancelAt {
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
            taddress: &str,
            _: u32,
            _: u32,
        ) -> Result<Self::TransactionStream> {
            if taddress == self.at {
                self.token.cancel();
            }
            let (tx, rx) = tokio::sync::mpsc::channel(1);
            if self.used.contains(taddress) {
                tx.send(Ok((100, empty_tx(), 0))).await.unwrap();
            }
            Ok(ReceiverStream::new(rx))
        }
        async fn mempool_stream(&mut self, _: &Network) -> Result<Self::TransactionStream> {
            unimplemented!()
        }
        async fn tree_state(&mut self, _: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
            unimplemented!()
        }
    }

    /// #1491: a cancelled sweep still moves the receiving index past the
    /// used addresses it stored before the stop.
    #[tokio::test]
    async fn a_cancelled_sweep_still_moves_the_receiving_index() -> Result<()> {
        let mut db = test_db(false).await?;
        let (xvk, xsk) = software_keys();
        let source = TransparentKeySource::software(xvk, Some(xsk));
        let token = CancellationToken::new();
        let used: HashSet<String> = [source.derive(&Network::Main, 0, 5).await?.address]
            .into_iter()
            .collect();
        // Stop arrives while index 6 is being asked about, after 5 is stored.
        let at = source.derive(&Network::Main, 0, 6).await?.address;
        let mut client: Client = Box::new(CancelAt { used, at, token: token.clone() });
        let added = scan_transparent_addresses(
            &Network::Main,
            &mut db,
            &mut client,
            "sweep-test",
            1,
            &source,
            1,
            1000,
            10,
            false,
            |_| {},
            token,
        )
        .await?;
        // The used one, and the unused ones below it (#1752).
        assert_eq!(added, 6);
        assert_eq!(stored(&mut db).await?, (0..=5).map(|i| (0, i)).collect::<Vec<_>>());
        let (dindex,): (u32,) = sqlx::query_as("SELECT dindex FROM accounts WHERE id_account = 1")
            .fetch_one(&mut db)
            .await?;
        assert_eq!(dindex, 5, "the receiving index moved up although the sweep was stopped");
        Ok(())
    }

    /// A server that opens every history stream and never answers on it.
    struct SilentHistory;

    #[async_trait]
    impl LwdServer for SilentHistory {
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
            let (tx, rx) = tokio::sync::mpsc::channel(1);
            // The sender outlives the stream, never sending: a read waits
            // for good.
            tokio::spawn(async move {
                let _keep = tx;
                std::future::pending::<()>().await;
            });
            Ok(ReceiverStream::new(rx))
        }
        async fn mempool_stream(&mut self, _: &Network) -> Result<Self::TransactionStream> {
            unimplemented!()
        }
        async fn tree_state(&mut self, _: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
            unimplemented!()
        }
    }

    /// #1481: a sweep parked on a history stream that never answers ends
    /// when it is cancelled.
    #[tokio::test]
    async fn a_cancel_ends_a_sweep_whose_stream_never_yields() -> Result<()> {
        let mut db = test_db(false).await?;
        let (xvk, xsk) = software_keys();
        let source = TransparentKeySource::software(xvk, Some(xsk));
        let token = CancellationToken::new();
        let cancel = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            cancel.cancel();
        });
        let mut client: Client = Box::new(SilentHistory);
        let scan = scan_transparent_addresses(
            &Network::Main,
            &mut db,
            &mut client,
            "sweep-test",
            1,
            &source,
            1,
            1000,
            2,
            false,
            |_| {},
            token,
        );
        let added = tokio::time::timeout(std::time::Duration::from_secs(5), scan)
            .await
            .expect("the cancelled sweep returns")?;
        // Nothing found: only the addresses up to the receiving index.
        assert_eq!(added, 3);
        Ok(())
    }

    /// A lightwalletd with no history that remembers which addresses it was
    /// asked about.
    struct AskedAddresses(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

    #[async_trait]
    impl LwdServer for AskedAddresses {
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
            taddress: &str,
            _: u32,
            _: u32,
        ) -> Result<Self::TransactionStream> {
            self.0.lock().unwrap().push(taddress.to_string());
            let (_tx, rx) = tokio::sync::mpsc::channel(1);
            Ok(ReceiverStream::new(rx))
        }
        async fn mempool_stream(&mut self, _: &Network) -> Result<Self::TransactionStream> {
            unimplemented!()
        }
        async fn tree_state(&mut self, _: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
            unimplemented!()
        }
    }

    /// #1501: every stored address is queried on every range, so the
    /// checkpoint the scan writes covers all of them.
    #[tokio::test]
    async fn the_transparent_scan_asks_about_every_stored_address() -> Result<()> {
        let mut db = test_db(true).await?;
        let (xvk, xsk) = software_keys();
        let source = TransparentKeySource::software(xvk, Some(xsk));
        let mut expected = vec![];
        for (scope, dindex) in [(0u32, 0u32), (0, 1), (0, 2), (1, 0)] {
            let addr = source.derive(&Network::Main, scope, dindex).await?;
            crate::db::store_account_transparent_addr(&mut db, 1, scope, dindex, addr.sk, &addr.pk, &addr.address, false)
                .await?;
            expected.push(addr.address);
        }
        let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let mut client: Client = Box::new(AskedAddresses(asked.clone()));
        super::super::transparent::transparent_sync(
            &Network::Main,
            &mut db,
            &mut client,
            "sweep-test",
            &[1],
            1,
            500,
            CancellationToken::new(),
        )
        .await?;
        let mut asked = asked.lock().unwrap().clone();
        asked.sort();
        expected.sort();
        assert_eq!(asked, expected);
        let (h,): (u32,) =
            sqlx::query_as("SELECT height FROM sync_heights WHERE account = 1 AND pool = 0")
                .fetch_one(&mut db)
                .await?;
        assert_eq!(h, 500);
        Ok(())
    }

    /// Used post-quantum addresses are found, and stored with every one
    /// below the highest: their key indexes are their own (ZIP 333), so the
    /// account's post-quantum index moves to it and no address of the other
    /// chains is stored for them (#1751): those stop at the receiving index. The server is not asked about any
    /// before NU8, when it may not know what they are: neither by the search
    /// nor by the scan.
    #[tokio::test]
    async fn the_search_finds_post_quantum_addresses_from_nu8_on() -> Result<()> {
        let network = crate::api::coin::Coin::new(Some(2)).network();
        let source = crate::transparent_keys::tests::seed_source();
        let first = source.derive(&network, PQ_SCOPE, 0).await?.address;
        let paid = source.derive(&network, PQ_SCOPE, 3).await?.address;
        let legacy = vec![(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2)];
        let filled = (0..=3).map(|index| (PQ_SCOPE, index)).collect::<Vec<_>>();
        for (end_height, added, rows, pqindex) in
            [(349, 6, legacy.clone(), 0), (350, 10, [legacy.clone(), filled].concat(), 3)]
        {
            let mut db = test_db(true).await?;
            let mut client: Client =
                Box::new(UsedAddresses(
                    HashSet::from([first.clone(), paid.clone()]),
                    Default::default(),
                ));
            let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
            let seen = asked.clone();
            let n = scan_transparent_addresses(
                &network,
                &mut db,
                &mut client,
                "sweep-test",
                1,
                &source,
                1,
                end_height,
                5,
                true,
                move |a| seen.lock().unwrap().push(a),
                CancellationToken::new(),
            )
            .await?;
            assert_eq!((n, stored(&mut db).await?), (added, rows));
            assert_eq!(crate::db::get_account_pqindex(&mut db, 1).await?, pqindex);
            // The receiving index is not moved by a post-quantum address.
            assert_eq!(crate::db::get_account_dindex(&mut db, 1).await?, 2);
            assert_eq!(asked.lock().unwrap().contains(&paid), end_height >= 350);

            crate::transparent_keys::ensure_transparent_address(
                &mut db, &network, &source, 1, PQ_SCOPE, 3,
            )
            .await?;
            let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
            let mut client: Client = Box::new(AskedAddresses(asked.clone()));
            let cancel = CancellationToken::new();
            super::super::transparent_sync(
                &network, &mut db, &mut client, "sweep-test", &[1], 1, end_height, cancel,
            )
            .await?;
            assert_eq!(asked.lock().unwrap().contains(&paid), end_height >= 350);
        }
        Ok(())
    }

    /// A server without post-quantum support refuses those addresses: the
    /// search leaves their chain after the first refusal and keeps what it
    /// found on the others. Any other failure still fails the search.
    #[tokio::test]
    async fn the_search_skips_the_post_quantum_chain_a_server_refuses() -> Result<()> {
        use crate::net::pq_support::{testing::PqRefusing, verdict};
        use crate::pay::plan::tests::assembly::transparent_tx_at;
        let network = crate::api::coin::Coin::new(Some(2)).network();
        let source = crate::transparent_keys::tests::seed_source();
        let used = source.derive(&network, 0, 3).await?.address;
        for (code, server) in [
            (tonic::Code::InvalidArgument, "refusing-search"),
            (tonic::Code::Unavailable, "flaky-search"),
        ] {
            let mut db = test_db(true).await?;
            let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
            let mut client: Client = Box::new(PqRefusing {
                history: HashMap::from([(used.clone(), vec![(361, transparent_tx_at(360, false))])]),
                code,
                at_call: false,
                asked: asked.clone(),
            });
            let r = scan_transparent_addresses(
                &network,
                &mut db,
                &mut client,
                server,
                1,
                &source,
                1,
                370,
                5,
                true,
                |_| {},
                CancellationToken::new(),
            )
            .await;
            if code == tonic::Code::InvalidArgument {
                // The used address, and three unused ones with their change.
                assert_eq!(r?, 7);
                assert_eq!(PqRefusing::post_quantum_asked(&asked, &network), 1);
                let rows = stored(&mut db).await?;
                for row in [(0, 3), (1, 3)] {
                    assert!(rows.contains(&row), "{row:?} missing from {rows:?}");
                }
                assert_eq!(verdict(server), Some(false));
            } else {
                let e = r.expect_err("the search passed a failed lookup");
                assert!(format!("{e:#}").contains("could not be read"), "{e:#}");
                assert_eq!(verdict(server), None);
            }
        }
        Ok(())
    }

    /// #1571: a cancel that landed before the scanner started is seen by
    /// it; nothing is asked of the server.
    #[tokio::test]
    async fn a_cancelled_token_stops_the_transparent_scan_before_any_request() -> Result<()> {
        let mut db = test_db(false).await?;
        let (xvk, xsk) = software_keys();
        let source = TransparentKeySource::software(xvk, Some(xsk));
        let addr = source.derive(&Network::Main, 0, 0).await?;
        crate::db::store_account_transparent_addr(&mut db, 1, 0, 0, addr.sk, &addr.pk, &addr.address, false)
            .await?;
        let cancel = CancellationToken::new();
        cancel.cancel();
        let mut client: Client = Box::new(BrokenHistory);
        let r = super::super::transparent::transparent_sync(
            &Network::Main,
            &mut db,
            &mut client,
            "sweep-test",
            &[1],
            1,
            500,
            cancel,
        )
        .await;
        let err = format!("{:#}", r.unwrap_err());
        assert!(err.contains("Sync canceled"), "{err}");
        assert!(!err.contains("connection reset"), "the server was not asked: {err}");
        Ok(())
    }

    #[tokio::test]
    async fn stops_after_the_gap_limit_on_each_chain() -> Result<()> {
        let mut db = test_db(false).await?;
        let (added, tried) = run(&mut db, &[], 2, false).await?;
        // Nothing found: only the addresses up to the receiving index.
        assert_eq!(added, 3);
        // indexes 0, 1, 2 on each of the two chains: gap 3 > limit 2
        assert_eq!(tried.len(), 6);
        assert_eq!(stored(&mut db).await?, vec![(0, 0), (0, 1), (0, 2)]);
        Ok(())
    }

    #[tokio::test]
    async fn a_used_address_after_unused_ones_resets_the_gap() -> Result<()> {
        let mut db = test_db(false).await?;
        // external 0 and 3 used: 1 and 2 are a gap of 2, within the limit
        let (added, tried) = run(&mut db, &[(0, 0), (0, 3)], 2, false).await?;
        // The two used ones, and the unused ones between them (#1752).
        assert_eq!(added, 4);
        // external: 0..=6 (3 unused after index 3), change: 0..=2
        assert_eq!(tried.len(), 7 + 3);
        assert_eq!(stored(&mut db).await?, vec![(0, 0), (0, 1), (0, 2), (0, 3)]);
        Ok(())
    }

    #[tokio::test]
    async fn pairs_change_with_external_only_for_internal_change_accounts() -> Result<()> {
        let mut db = test_db(true).await?;
        run(&mut db, &[(0, 1)], 1, true).await?;
        let receiving = vec![(0, 0), (0, 1), (0, 2)];
        let change = vec![(1, 0), (1, 1), (1, 2)];
        assert_eq!(stored(&mut db).await?, [receiving.clone(), change].concat());

        let mut db = test_db(false).await?;
        run(&mut db, &[(0, 1)], 1, false).await?;
        assert_eq!(stored(&mut db).await?, receiving);
        Ok(())
    }

    #[tokio::test]
    async fn a_used_change_address_always_gets_its_external_twin() -> Result<()> {
        let mut db = test_db(false).await?;
        run(&mut db, &[(1, 4)], 5, false).await?;
        // Its twin moves the receiving index to 4; the ones below follow.
        let mut rows = (0..=4).map(|i| (0, i)).collect::<Vec<_>>();
        rows.push((1, 4));
        assert_eq!(stored(&mut db).await?, rows);
        Ok(())
    }

    #[tokio::test]
    async fn the_receiving_index_moves_up_to_the_highest_used_external() -> Result<()> {
        let mut db = test_db(false).await?;
        run(&mut db, &[(0, 5)], 5, false).await?;
        let dindex: u32 = sqlx::query_scalar("SELECT dindex FROM accounts WHERE id_account = 1")
            .fetch_one(&mut db)
            .await?;
        assert_eq!(dindex, 5);
        // a scan finding only lower indexes never moves it back
        run(&mut db, &[(0, 1)], 5, false).await?;
        let dindex: u32 = sqlx::query_scalar("SELECT dindex FROM accounts WHERE id_account = 1")
            .fetch_one(&mut db)
            .await?;
        assert_eq!(dindex, 5);
        Ok(())
    }

    /// The account of `test_db` with a Sapling key, and whether "next
    /// address" can give it each index up to `to`.
    async fn sapling_db(use_internal: bool, to: u32) -> Result<(SqliteConnection, Vec<bool>)> {
        let mut db = test_db(use_internal).await?;
        let seed = bip39::Mnemonic::parse(crate::transparent_keys::tests::PHRASE)
            .unwrap()
            .to_seed("");
        let usk = zcash_keys::keys::UnifiedSpendingKey::from_seed(
            &Network::Main,
            &seed,
            zip32::AccountId::ZERO,
        )
        .unwrap();
        let svk = usk.sapling().unwrap().to_diversifiable_full_viewing_key();
        crate::db::init_account_sapling(&Network::Main, &mut db, 1, 1).await?;
        crate::db::store_account_sapling_vk(&mut db, 1, &svk, "").await?;
        let given = (0..=to)
            .map(|index| {
                let (found, _) = svk.find_address(index.into()).unwrap();
                u32::try_from(found) == Ok(index)
            })
            .collect();
        Ok((db, given))
    }

    /// #1752: after a search, the receiving addresses the wallet can have
    /// handed out up to its receiving index are stored, used or not, and
    /// the indexes "next address" skips only when used. Change addresses
    /// follow the receiving ones for an account with internal change.
    #[tokio::test]
    async fn the_search_stores_the_addresses_the_wallet_can_have_handed_out() -> Result<()> {
        // The used index has a valid Sapling address, or none.
        for (use_internal, valid) in [(false, true), (false, false), (true, true), (true, false)] {
            let (mut db, given) = sapling_db(use_internal, 40).await?;
            let used = (10..).find(|index| given[*index as usize] == valid).unwrap();
            // The seed has indexes of both kinds below the used one.
            assert!(given[..used as usize].contains(&true));
            assert!(given[..used as usize].contains(&false));
            run(&mut db, &[(0, used)], 20, use_internal).await?;

            // The account ends at a receiving index, with its Sapling
            // address: the used one, or the next when it is not one (#1810).
            let last = (used..).find(|index| given[*index as usize]).unwrap();
            assert_eq!(last == used, valid);
            assert_eq!(get_account_dindex(&mut db, 1).await?, last);
            let address: String = sqlx::query_scalar("SELECT address FROM sapling_accounts")
                .fetch_one(&mut db)
                .await?;
            let keys = sapling_viewing_keys(&mut db, 1).await?.unwrap();
            let expected = keys.find_address(last).unwrap().1.encode(&Network::Main);
            assert_eq!(address, expected);

            let receiving = (0..=last)
                .filter(|index| given[*index as usize] || *index == used)
                .collect::<Vec<_>>();
            let rows = stored(&mut db).await?;
            let of = |scope| {
                rows.iter().filter(|r| r.0 == scope).map(|r| r.1).collect::<Vec<_>>()
            };
            assert_eq!(of(0), receiving);
            assert_eq!(of(1), if use_internal { receiving } else { vec![] });

            // A second search finds them all there.
            let (added, _) = run(&mut db, &[(0, used)], 20, use_internal).await?;
            assert_eq!(added, 0);
        }
        Ok(())
    }
}
