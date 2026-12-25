use anyhow::{Context as _, Result};

use crate::api::coin::Coin;
#[cfg(feature = "flutter")]
use crate::Sink;

use crate::db::calculate_balance;
use crate::io::SyncHeight;
#[cfg(feature = "flutter")]
use crate::sync::driver::SyncRequest;
#[cfg(feature = "flutter")]
use crate::sync::PrivateLookupFailed;
use crate::sync::driver::Rewind;
use crate::sync::BlockHeader;
use crate::with_context;

#[cfg(feature = "flutter")]
use crate::frb_generated::StreamSink;
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

/// Synchronize `accounts` up to `current_height`, streaming progress and
/// finally the outcome. A failure is delivered as the stream's error; the
/// stream never ends without a `Finished` event, a `PrivateLookupFailed`
/// one, or an error.
///
/// `fast` skips the memo and transaction-detail pass; the caller fetches
/// details afterwards. `public_lookup` is the user's agreement to look the
/// transparent addresses up publicly in this sync.
#[cfg(feature = "flutter")]
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "flutter", frb)]
pub async fn synchronize(
    progress: StreamSink<SyncEvent>,
    accounts: Vec<u32>,
    current_height: u32,
    checkpoint_age: u32,
    fast: bool,
    public_lookup: bool,
    c: &Coin,
) -> Result<()> {
    // The driver reports through a channel; forward it to the stream.
    let (events, mut receiver) = tokio::sync::mpsc::channel(16);
    let stream = progress.clone();
    tokio::spawn(async move {
        while let Some(event) = receiver.recv().await {
            stream.send(event).await;
        }
    });
    let request = SyncRequest {
        accounts,
        current_height,
        checkpoint_age,
        skip_details: fast,
        public_lookup,
    };
    let result = match c.driver() {
        Ok(driver) => driver.sync(c, request, events).await,
        Err(e) => Err(e),
    };
    match result {
        Ok(outcome) => progress.send(SyncEvent::Finished { outcome }).await,
        Err(e) => match e.downcast_ref::<PrivateLookupFailed>() {
            Some(failed) => {
                let event = SyncEvent::PrivateLookupFailed {
                    reason: failed.reason.clone(),
                };
                progress.send(event).await
            }
            None => progress.send_error(e.context("Cannot synchronize")).await,
        },
    }
    Ok(())
}

/// Whether the current server can see payments to post-quantum addresses, as
/// the last sync that asked it found: `None` until one has, since the wallet
/// started or the server changed.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn server_sees_post_quantum(c: &Coin) -> Option<bool> {
    crate::net::pq_support::verdict(&c.url)
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn balance(account: u32, c: &Coin) -> Result<PoolBalance> {
    with_context("Cannot read the balance", async {
        let mut connection = c.get_connection().await?;

        calculate_balance(&mut *connection, account, None).await
    })
    .await
}

/// Ask the wallet's running sync, if any, to stop.
#[cfg_attr(feature = "flutter", frb)]
pub async fn cancel_sync(c: &Coin) -> Result<()> {
    c.sync.cancel();
    Ok(())
}

/// Rewind `account` to the last checkpoint at or before `height`, through
/// the sync driver: a sync in flight is cancelled first.
#[cfg_attr(feature = "flutter", frb)]
pub async fn rewind_sync(height: u32, account: u32, c: &Coin) -> Result<()> {
    c.driver()?.rewind(c, account, Rewind::To(height)).await.context("Cannot rewind the account")
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_db_height(account: u32, c: &Coin) -> Result<SyncHeight> {
    with_context("Cannot read the synced height", async {
        let mut connection = c.get_connection().await?;
        crate::sync::get_db_height(&mut *connection, account).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn cache_block_time(account: u32, height: u32, c: &Coin) -> Result<()> {
    with_context("Cannot save the block time", async {
        let mut connection = c.get_connection().await?;
        let mut client = c.client().await?;
        let block = client.block(&c.network(), height).await?;
        let bh = BlockHeader {
            height,
            hash: block.hash,
            time: block.time,
        };
        crate::sync::chain_log::store_header(&mut connection, account, &bh).await?;
        Ok(())
    })
    .await
}

#[derive(Clone, Debug)]
pub struct SyncProgress {
    pub height: u32,
    pub time: u32,
}

/// How a sync run ended. A failure is not an outcome: it is the error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncOutcome {
    /// Every account is synced to `height`.
    Synced { height: u32 },
    /// Another sync was already running; nothing was done.
    Skipped,
    /// Stopped by the user; progress so far is committed.
    Cancelled,
}

/// What the sync stream carries: progress while it runs, then how it ended.
#[derive(Clone, Debug)]
pub enum SyncEvent {
    Progress { height: u32, time: u32 },
    /// The transparent addresses are being looked up through Transparent
    /// PIR, before the shielded scan of the range. Sent again with each
    /// attempt at a block check that failed, from the second on, and with the
    /// first once one worked.
    PrivateLookup { attempt: u32, attempts: u32 },
    /// The sync stopped because that lookup failed, and nothing was asked
    /// publicly: the user is to say what to do. The last event.
    PrivateLookupFailed {
        reason: String,
    },
    Finished { outcome: SyncOutcome },
}

/// The balance of each pool, in zatoshis: transparent, Sapling, Orchard,
/// Ironwood, then the post-quantum coins, which the transparent balance
/// leaves out.
pub struct PoolBalance(pub Vec<u64>);
