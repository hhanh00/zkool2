use anyhow::Result;
use futures::Stream;
use zcash_primitives::transaction::Transaction;

use tonic::async_trait;

use crate::{api::coin::Network, lwd::*, Hash32};

pub mod http;
pub mod idle;
pub mod lwd;
#[cfg(feature = "nym")]
pub mod nym;
#[cfg(feature = "nym")]
pub mod nym_service;
pub mod rpc_upgrades;
pub mod votechain;
pub mod zebra;

/// Consensus branch and pending-upgrade metadata returned by a server
/// (`GetLightdInfo` on lightwalletd, `getblockchaininfo` on Zebra).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChainUpgradeInfo {
    pub chain_name: String,
    pub block_height: u64,
    pub consensus_branch_id: String,
    pub upgrade_name: String,
    pub upgrade_height: u64,
}

impl From<LightdInfo> for ChainUpgradeInfo {
    fn from(info: LightdInfo) -> Self {
        Self {
            chain_name: info.chain_name,
            block_height: info.block_height,
            consensus_branch_id: info.consensus_branch_id,
            upgrade_name: info.upgrade_name,
            upgrade_height: info.upgrade_height,
        }
    }
}

#[async_trait]
pub trait LwdServer: Send {
    async fn latest_height(&mut self) -> Result<u32>;
    async fn block(&mut self, network: &Network, height: u32) -> Result<CompactBlock>;

    /// A stream item is a block, or the error that ended the stream. A
    /// stream that just ends is complete only if its consumer saw the last
    /// height it asked for: a transport failure must not look like the
    /// end of the range.
    type CompactBlockStream: Stream<Item = Result<CompactBlock>>;
    async fn block_range(
        &mut self,
        network: &Network,
        start: u32,
        end: u32,
    ) -> Result<Self::CompactBlockStream>;

    async fn transaction(&mut self, network: &Network, txid: &[u8]) -> Result<(u32, Transaction)>;
    async fn post_transaction(&mut self, height: u32, tx: &[u8]) -> Result<String>;

    /// Height, transaction and serialized size; or the error that ended the
    /// stream, so a consumer does not take a dead stream for an empty one.
    type TransactionStream: Stream<Item = Result<(u32, Transaction, usize)>>;
    async fn taddress_txs(
        &mut self,
        network: &Network,
        taddress: &str,
        start: u32,
        end: u32,
    ) -> Result<Self::TransactionStream>;

    async fn mempool_stream(&mut self, network: &Network) -> Result<Self::TransactionStream>;

    async fn tree_state(&mut self, height: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)>;

    /// Roots of the completed subtrees of a pool's note commitment tree
    /// (`GetSubtreeRoots`; `pool` 0 is Sapling, 1 Orchard, 2 Ironwood), from
    /// subtree `start` on: `roots[i]` is subtree `start + i`. None where the
    /// server does not serve them.
    async fn subtree_roots(&mut self, _pool: i32, _start: u32) -> Result<Vec<Hash32>> {
        Ok(vec![])
    }

    /// Ask the server's front end to send this connection's requests to
    /// `region`, where it routes by region (Fly.io's `fly-prefer-region`).
    /// Only a preference: the front end may still send them elsewhere.
    fn prefer_region(&mut self, _region: Option<&str>) {}

    /// The backend that answered the last block range, where the server
    /// says (`x-backend`).
    fn last_backend(&self) -> Option<String> {
        None
    }

    /// Consensus branch and pending network upgrade metadata reported by the
    /// server, if supported by this backend.
    async fn chain_upgrade_info(&mut self) -> Result<Option<ChainUpgradeInfo>> {
        Ok(None)
    }
}
