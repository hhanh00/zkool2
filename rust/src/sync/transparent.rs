//! Transparent scan: lightwalletd address history for the accounts'
//! recent receive and change addresses, recorded through the chain log one
//! address at a time.

use anyhow::Result;
use sqlx::SqliteConnection;
use sqlx::{sqlite::SqliteRow, Row};
use tokio_util::sync::CancellationToken;
use tokio_stream::StreamExt;
use tracing::debug;
use zcash_keys::address::TransparentReceiver;
use zcash_transparent::bundle::OutPoint;

use crate::api::coin::Network;

use crate::net::pq_support::PqLookups;
use crate::Client;

use super::chain_log::{self, NoteKey, NoteRow, SpendRow, TransactionRow};
use sqlx::Connection;

use crate::pay::plan::get_transparent_receiver;
use crate::transparent_keys::{post_quantum_start, transparent_outputs};

#[allow(clippy::too_many_arguments)]
pub(crate) async fn transparent_sync(
    network: &Network,
    connection: &mut SqliteConnection,
    client: &mut Client,
    server: &str,
    accounts: &[u32],
    start_height: u32,
    end_height: u32,
    cancel: CancellationToken,
) -> Result<()> {
    let mut addresses = vec![];
    // A server without post-quantum support refuses those addresses: the
    // scan then skips them and goes on with the others.
    let mut pq_lookups = PqLookups::new(server);
    debug!(
        "transparent_sync: scanning accounts {:?} from height {} to {}",
        accounts, start_height, end_height
    );
    for account in accounts {
        // Every stored address, receive and change. A window of the newest
        // ones finalised the range for the rest, and a payment to an older
        // address then stayed invisible with nothing to say why (#1501).
        let mut rows = sqlx::query(
            "SELECT id_taddress, address FROM transparent_address_accounts
             WHERE account = ?1 ORDER BY scope, dindex",
        )
        .bind(account)
            .map(|row: SqliteRow| {
                let id_taddress: u32 = row.get(0);
                let address: String = row.get(1);
                (id_taddress, address)
            })
            .fetch(&mut *connection);

        let mut addr_count = 0u32;
        while let Some((id_taddress, address)) = rows.try_next().await? {
            debug!(
                "transparent_sync: account {} has taddress id={} addr={}",
                account, id_taddress, address
            );
            addr_count += 1;
            // Add the address to the client
            addresses.push((*account, (id_taddress, address)));
        }
        debug!(
            "transparent_sync: account {} has {} transparent addresses to scan",
            account, addr_count
        );
    }
    debug!(
        "transparent_sync: total {} addresses to scan across all accounts",
        addresses.len()
    );
    'addresses: for (account, address_row) in addresses.iter() {
        if cancel.is_cancelled() {
            debug!("Canceling sync");
            anyhow::bail!("Sync canceled");
        }
        let my_address = get_transparent_receiver(network, &address_row.1)?;
        // A server asked about a post-quantum address before NU8 may not know
        // what it is, and there is nothing to find.
        let start_height = match (&my_address, post_quantum_start(network)) {
            (TransparentReceiver::Legacy(_), _) => start_height,
            (_, Some(nu8)) if nu8 <= end_height => start_height.max(nu8),
            _ => continue,
        };
        let post_quantum = !matches!(my_address, TransparentReceiver::Legacy(_));
        if post_quantum && pq_lookups.refused() {
            continue;
        }
        debug!(
            "transparent_sync: scanning account {} address {}",
            account, address_row.1
        );
        let mut txs = match client
            .taddress_txs(network, &address_row.1, start_height, end_height)
            .await
        {
            Ok(txs) => txs.into_inner(),
            Err(e) if post_quantum => {
                let e = e.context(format!("the history of {} could not be read", address_row.1));
                pq_lookups.failed(e)?;
                continue;
            }
            Err(e) => return Err(e),
        };

        let mut db_tx = connection.begin().await?;
        loop {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => {
                    debug!("Canceling sync");
                    anyhow::bail!("Sync canceled");
                }
                m = txs.recv() => {
                    // A dead stream must not pass for an empty one: the
                    // checkpoint below would then skip the transactions it
                    // never delivered (V12 F-77).
                    let m = match m {
                        Some(Err(e)) => {
                            let e = e.context(format!(
                                "the transaction stream for {} failed",
                                address_row.1
                            ));
                            if !post_quantum {
                                return Err(e);
                            }
                            // Dropping the database transaction leaves
                            // the address as it was.
                            pq_lookups.failed(e)?;
                            continue 'addresses;
                        }
                        Some(Ok(item)) => Some(item),
                        None => None,
                    };
                    if let Some((height, transaction, _)) = m {
                        let txid = transaction.txid().as_ref().to_vec();
                        debug!(
                            "transparent_sync: found tx {} at height {} for account {} version={:?} branch_id={:?}",
                            hex::encode(&txid),
                            height,
                            account,
                            transaction.version(),
                            transaction.consensus_branch_id(),
                        );
                        // tx time is available in the block (not here)
                        let inserted = chain_log::record_transaction(
                            &mut db_tx,
                            *account,
                            &TransactionRow::chain(&txid, height, 0),
                        )
                        .await?;
                        debug!(
                            "transparent_sync: tx {} inserted into transactions (new={})",
                            hex::encode(&txid),
                            inserted.is_some()
                        );
                        let (id_tx, _) = chain_log::transaction_ref(&mut db_tx, *account, &txid).await?;

                        // Access the transparent bundle part
                        if let Some(transparent_bundle) = transaction.transparent_bundle() {
                            debug!(
                                "transparent_sync: tx {} has transparent bundle: {} vins, {} vouts",
                                transaction.txid(),
                                transparent_bundle.input_count(),
                                transparent_bundle.output_count()
                            );

                            for prevout in transparent_bundle.prevouts() {
                                // The "nullifier" of a transparent input is the outpoint
                                let nf = chain_log::outpoint_key(prevout);

                                let row =
                                    chain_log::find_note(&mut db_tx, *account, NoteKey::Nullifier(&nf))
                                        .await?;

                                if let Some((id, amount)) = row {
                                    debug!(
                                        "transparent_sync: tx {} vin spends note {} amount {}",
                                        transaction.txid(),
                                        id,
                                        amount
                                    );
                                    // note was found: add a spent entry (this also
                                    // releases any broadcast-time lock)
                                    chain_log::record_spend(
                                        &mut db_tx,
                                        *account,
                                        &SpendRow {
                                            note: NoteKey::Id(id),
                                            id_tx,
                                            height,
                                            pool: 0,
                                            value: -amount,
                                        },
                                    )
                                    .await?;
                                }
                            }

                            for (vout, value, to) in transparent_outputs(transparent_bundle) {
                                debug!(
                                    "transparent_sync: tx {} vout[{}] value={} match={}",
                                    transaction.txid(),
                                    vout,
                                    value,
                                    to == my_address,
                                );
                                if to == my_address {
                                    // It is for me
                                    // add a new note entry
                                    let nf =
                                        chain_log::outpoint_key(&OutPoint::new(transaction.txid().into(), vout));
                                    let note = chain_log::record_note(
                                        &mut db_tx,
                                        *account,
                                        &NoteRow {
                                            id_tx,
                                            height,
                                            pool: 0,
                                            nullifier: &nf,
                                            value: value as i64,
                                            taddress: Some(address_row.0),
                                            ..Default::default()
                                        },
                                    )
                                    .await?;
                                    debug!(
                                        "transparent_sync: tx {} vout[{}] NOTE CREATED value={} new={}",
                                        transaction.txid(),
                                        vout,
                                        value,
                                        note.is_some()
                                    );
                                }
                            }
                        } else {
                            debug!(
                                "transparent_sync: tx {} has NO transparent bundle (shielded-only tx) version={:?} branch_id={:?} height={}",
                                transaction.txid(),
                                transaction.version(),
                                transaction.consensus_branch_id(),
                                height,
                            );
                        }
                    }
                    else {
                        // No more transactions
                        break;
                    }
                }
            }
        }

        if post_quantum {
            pq_lookups.answered();
        }
        chain_log::checkpoint(&mut db_tx, *account, 0, end_height).await?;
        db_tx.commit().await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transparent_keys::PQ_SCOPE;
    use crate::{
        lwd::CompactBlock,
        net::{read_transaction, LwdServer},
        pay::plan::tests::assembly::{paid, post_quantum_tx, transparent_tx_at},
    };
    use std::collections::HashMap;
    use tokio_stream::wrappers::ReceiverStream;
    use tonic::async_trait;
    use zcash_primitives::transaction::{Transaction, TxVersion};
    use zcash_protocol::consensus::BranchId;

    /// A server with a transaction history per address, as raw bytes.
    struct History(HashMap<String, Vec<(u32, Vec<u8>)>>);

    #[async_trait]
    impl LwdServer for History {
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
            network: &Network,
            taddress: &str,
            _: u32,
            _: u32,
        ) -> Result<Self::TransactionStream> {
            let (tx, rx) = tokio::sync::mpsc::channel(10);
            for (height, bytes) in self.0.get(taddress).into_iter().flatten() {
                let branch = BranchId::for_height(network, (*height).into());
                let read = read_transaction(&mut &bytes[..], branch);
                tx.send(read.map(|t| (*height, t, bytes.len()))).await.unwrap();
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

    /// Anyone may pay a transparent address with a v7 transaction, whatever
    /// this wallet sends itself.
    #[tokio::test]
    async fn a_payment_is_found_in_a_v7_transaction_as_in_a_v6_one() -> Result<()> {
        for (use_v7, version) in [(false, TxVersion::V6), (true, TxVersion::V7)] {
            let network = crate::api::coin::Coin::new(Some(2)).network();
            let mut db = SqliteConnection::connect("sqlite::memory:").await?;
            crate::db::create_schema(&mut db).await?;
            let (address, amount) = paid();
            sqlx::query(
                "INSERT INTO transparent_address_accounts(account, scope, dindex, pk, address)
                 VALUES (1, 0, 0, x'00', ?)",
            )
            .bind(&address)
            .execute(&mut db)
            .await?;
            let bytes = transparent_tx_at(360, use_v7);
            let tx = read_transaction(&mut &bytes[..], BranchId::Nu8)?;
            assert_eq!(tx.version(), version);

            let history = HashMap::from([(address, vec![(361, bytes)])]);
            let mut client: Client = Box::new(History(history));
            transparent_sync(
                &network,
                &mut db,
                &mut client,
                "v7-test",
                &[1],
                300,
                370,
                CancellationToken::new(),
            )
            .await?;

            let notes: Vec<(u32, i64, u32, Vec<u8>)> =
                sqlx::query_as("SELECT pool, value, height, nullifier FROM notes WHERE account = 1")
                    .fetch_all(&mut db)
                    .await?;
            let [(0, value, 361, outpoint)] = &notes[..] else {
                panic!("one coin expected, got {notes:?}");
            };
            assert_eq!(*value, amount as i64);
            assert_eq!(outpoint[..32], tx.txid().as_ref()[..]);
        }
        Ok(())
    }
    /// A payment to a post-quantum address is a coin like any other, under
    /// the number the output has after the legacy ones.
    #[tokio::test]
    async fn a_payment_to_a_post_quantum_address_is_found() -> Result<()> {
        let network = crate::api::coin::Coin::new(Some(2)).network();
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        crate::db::create_schema(&mut db).await?;
        let source = crate::transparent_keys::tests::seed_source();
        let addr = source.derive(&network, PQ_SCOPE, 4).await?;
        sqlx::query(
            "INSERT INTO transparent_address_accounts(account, scope, dindex, pk, address)
             VALUES (1, ?, 4, ?, ?)",
        )
        .bind(PQ_SCOPE)
        .bind(&addr.pk)
        .bind(&addr.address)
        .execute(&mut db)
        .await?;
        let bytes = post_quantum_tx(&addr.address);
        let txid = read_transaction(&mut &bytes[..], BranchId::Nu8)?.txid();
        let history = HashMap::from([(addr.address, vec![(361, bytes)])]);
        let mut client: Client = Box::new(History(history));
        let cancel = CancellationToken::new();
        let server = "pq-found-test";
        transparent_sync(&network, &mut db, &mut client, server, &[1], 300, 370, cancel).await?;

        let notes: Vec<(u32, i64, u32, Vec<u8>)> =
            sqlx::query_as("SELECT pool, value, taddress, nullifier FROM notes WHERE account = 1")
                .fetch_all(&mut db)
                .await?;
        let outpoint = chain_log::outpoint_key(&OutPoint::new(txid.into(), 1));
        assert_eq!(notes, [(0, paid().1 as i64, 1, outpoint)]);
        assert_eq!(crate::net::pq_support::verdict(server), Some(true));
        Ok(())
    }

    /// An account with a paid legacy address and two post-quantum ones, and
    /// a server that has the payment and treats post-quantum addresses as
    /// `code` does.
    async fn sync_with_a_refusing_server(
        server: &str,
        code: tonic::Code,
        at_call: bool,
    ) -> Result<(SqliteConnection, Result<()>, usize)> {
        use crate::net::pq_support::testing::PqRefusing;
        let network = crate::api::coin::Coin::new(Some(2)).network();
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        crate::db::create_schema(&mut db).await?;
        let (address, _) = paid();
        sqlx::query(
            "INSERT INTO transparent_address_accounts(account, scope, dindex, pk, address)
             VALUES (1, 0, 0, x'00', ?)",
        )
        .bind(&address)
        .execute(&mut db)
        .await?;
        let source = crate::transparent_keys::tests::seed_source();
        for dindex in [0, 1] {
            let addr = source.derive(&network, PQ_SCOPE, dindex).await?;
            sqlx::query(
                "INSERT INTO transparent_address_accounts(account, scope, dindex, pk, address)
                 VALUES (1, ?, ?, ?, ?)",
            )
            .bind(PQ_SCOPE)
            .bind(dindex)
            .bind(&addr.pk)
            .bind(&addr.address)
            .execute(&mut db)
            .await?;
        }
        let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let mut client: Client = Box::new(PqRefusing {
            history: HashMap::from([(address, vec![(361, transparent_tx_at(360, false))])]),
            code,
            at_call,
            asked: asked.clone(),
        });
        let cancel = CancellationToken::new();
        let r = transparent_sync(&network, &mut db, &mut client, server, &[1], 300, 370, cancel).await;
        let pq_asked = PqRefusing::post_quantum_asked(&asked, &network);
        Ok((db, r, pq_asked))
    }

    /// A server without post-quantum support refuses those addresses as an
    /// invalid argument, at the call or in the stream: the sync skips them
    /// after the first and finishes with the legacy ones.
    #[tokio::test]
    async fn a_server_that_refuses_post_quantum_addresses_still_syncs_the_others() -> Result<()> {
        for at_call in [false, true] {
            let server = format!("refusing-sync-{at_call}");
            let (mut db, r, pq_asked) =
                sync_with_a_refusing_server(&server, tonic::Code::InvalidArgument, at_call).await?;
            r?;
            assert_eq!(pq_asked, 1, "the second post-quantum address was asked about");
            let values: Vec<(i64,)> = sqlx::query_as("SELECT value FROM notes WHERE account = 1")
                .fetch_all(&mut db)
                .await?;
            assert_eq!(values, [(paid().1 as i64,)]);
            assert_eq!(crate::net::pq_support::verdict(&server), Some(false));
        }
        Ok(())
    }

    /// Any other failure of a post-quantum lookup fails the sync, as one of
    /// a legacy lookup does, and says nothing about the server.
    #[tokio::test]
    async fn a_post_quantum_lookup_that_fails_otherwise_fails_the_sync() -> Result<()> {
        let server = "flaky-sync";
        let (_, r, _) = sync_with_a_refusing_server(server, tonic::Code::Unavailable, false).await?;
        let e = r.expect_err("the sync passed a failed lookup");
        assert!(format!("{e:#}").contains("the transaction stream for"), "{e:#}");
        assert_eq!(crate::net::pq_support::verdict(server), None);
        Ok(())
    }
}
