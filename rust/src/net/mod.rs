use anyhow::{ensure, Context as _, Result};
use futures::Stream;
use prost::Message as _;
use zcash_primitives::transaction::Transaction;
use zcash_protocol::consensus::BranchId;

use tonic::async_trait;

use crate::{api::coin::Network, lwd::*, Hash32};

pub mod doh;
pub mod http;
pub mod idle;
pub mod lwd;
#[cfg(feature = "nym")]
pub mod nym;
#[cfg(feature = "nym")]
pub mod nym_service;
pub mod pir;
pub mod pq_support;
pub mod transparent_pir;
pub mod votechain;
pub mod zebra;

/// Reads one transaction off the wire. A v5 or later one names its own
/// consensus branch; `branch_id` is for the versions that do not.
///
/// A v7 transaction (ZIP 248) can be well formed and still hold a part this
/// build cannot interpret, which the library then reports next to the typed
/// bundles rather than in them. That is an error here: a scanner that only
/// looks at the typed ones would take the part for absent and miss a payment.
pub fn read_transaction(bytes: &mut &[u8], branch_id: BranchId) -> Result<Transaction> {
    let tx = Transaction::read(bytes, branch_id)?;
    ensure!(
        tx.uninterpreted_bundles().is_empty(),
        "transaction {} has parts this version of the wallet cannot read: {:?}",
        tx.txid(),
        tx.uninterpreted_bundles().keys().collect::<Vec<_>>()
    );
    Ok(tx)
}

/// The ZSA issue actions of a compact transaction: field 10 on the ZSA chain,
/// nothing on any other, where the field means something else.
pub fn compact_issuances(network: &Network, tx: &CompactTx) -> Result<Vec<CompactIssuance>> {
    if !matches!(network, Network::ZsaRegtest(_)) {
        return Ok(vec![]);
    }
    tx.issuances
        .iter()
        .map(|bytes| CompactIssuance::decode(bytes.as_slice()).context("invalid compact issuance"))
        .collect()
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
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v7 transactions from zcash-test-vectors `zip_0248_pq` (dcd4c78e), made
    /// by another implementation: name, bytes, txid, and how many legacy
    /// transparent inputs and outputs each has beside its PQ ones.
    const V7: [(&str, &str, &str, [usize; 2]); 5] = [
        (
            "LEGACY",
            "0700008020a387879230e14264000000020000f40100000000000005000cfeffffffffffff010000\
             4401010101010101010101010101010101010101010101010101010101010101010100000000ffff\
             ffff022c010000000000000152c80000000000000001530000b6c62d000100000401000151",
            "ae82679326a1ce37612a76e988b844714605c02204bc70bdbdd645725bfb71f9",
            [1, 2],
        ),
        (
            "MIXED",
            "0700008020a387879230e14264000000020000e803000000000000050018fcffffffffffff010000\
             e801010101010101010101010101010101010101010101010101010101010101010100000000ffff\
             ffff022c010000000000000152c80000000000000001530202020202020202020202020202020202\
             0202020202020202020202020202020205000000feffffff03030303030303030303030303030303\
             03030303030303030303030303030303010000000000000002900100000000000000011111111111\
             11111111111111111111111111111111111111111111111111111158020000000000000001222222\
             2222222222222222222222222222222222222222222222222222222222b6c62d0001000011010001\
             5101000502aabb01510100020151",
            "bf2c40320aa50fbe578818378378c6a59cdc23f5051b77bb119f3d5b08b7227c",
            [1, 2],
        ),
        (
            "PQ_ONLY",
            "0700008020a387879230e14264000000020000f40100000000000005000cfeffffffffffff010000\
             ac000002020202020202020202020202020202020202020202020202020202020202020205000000\
             feffffff030303030303030303030303030303030303030303030303030303030303030301000000\
             00000000029001000000000000000111111111111111111111111111111111111111111111111111\
             11111111111111580200000000000000012222222222222222222222222222222222222222222222\
             222222222222222222b6c62d000100000d01000502aabb01510100020151",
            "d765acc70476c25586e2abb1a03674ad656112465515558bb320f6df3996093d",
            [0, 0],
        ),
        (
            "PQ_OUTPUTS",
            "0700008020a387879230e14264000000020000640000000000000005009cffffffffffffff010000\
             8401010101010101010101010101010101010101010101010101010101010101010100000000ffff\
             ffff0000029001000000000000000155555555555555555555555555555555555555555555555555\
             55555555555555f40100000000000000016666666666666666666666666666666666666666666666\
             666666666666666666b6c62d000100000401000151",
            "4feb6f42b6ce2018e3eea83103bdd1116a5e09f443074cee1f8d21292fc1449e",
            [1, 0],
        ),
        (
            "COINBASE",
            "0700008020a387879230e142c1c62d00020000a0eacdf7ffffffff01006015320800000000020000\
             2e000000016015320800000000000177777777777777777777777777777777777777777777777777\
             77777777777777010018c1c62d00902f5009000000000100301a1e0100000000000000",
            "c59326e8091f823136ca0e2032f0813a5cd8a492da134835c1e646b175476602",
            [0, 0],
        ),
    ];

    /// The branch the caller derives from the height does not matter: a v7
    /// transaction carries its own.
    #[test]
    fn v7_transactions_are_read_with_their_transparent_part() {
        for (name, bytes, txid, counts) in V7 {
            let bytes = hex::decode(bytes).unwrap();
            for branch in [BranchId::Nu8, BranchId::Nu6_3] {
                let tx = read_transaction(&mut &bytes[..], branch).unwrap();
                assert_eq!(hex::encode(tx.txid().as_ref()), txid, "{name}");
                assert_eq!(tx.consensus_branch_id(), BranchId::Nu8, "{name}");
                let read = tx
                    .transparent_bundle()
                    .map_or([0, 0], |b| [b.vin().len(), b.vout().len()]);
                assert_eq!(read, counts, "{name}");
            }
        }
    }

    /// A signature scheme this build does not know leaves the transparent
    /// part uninterpreted. Saying "no transparent part" would lose a payment.
    #[test]
    fn a_part_that_cannot_be_interpreted_is_an_error() {
        let mut bytes = hex::decode(V7[0].1).unwrap();
        // The signature-hash version, just before the one-byte scriptSig.
        let at = bytes.len() - 3;
        assert_eq!(bytes[at - 1..], [1, 0, 1, 0x51]);
        bytes[at] = 1;
        let tx = Transaction::read(&mut &bytes[..], BranchId::Nu8).unwrap();
        assert!(tx.transparent_bundle().is_none(), "the library reads it as absent");
        let err = read_transaction(&mut &bytes[..], BranchId::Nu8).unwrap_err();
        assert!(err.to_string().contains("cannot read"), "{err}");
    }

    /// Field 10 is an issuance on the ZSA chain and foreign data elsewhere.
    #[test]
    fn compact_issuances_are_read_on_the_zsa_chain_only() {
        let network = |coin| crate::api::coin::Coin::new(Some(coin)).network();
        let issuance = CompactIssuance {
            asset_desc_hash: vec![7; 32],
            finalize: true,
            ik: vec![8; 33],
            issued_amount: 500,
            notes: vec![],
        };
        let mut tx = CompactTx {
            issuances: vec![issuance.encode_to_vec()],
            ..Default::default()
        };
        assert_eq!(compact_issuances(&network(3), &tx).unwrap(), [issuance]);
        // What a PQ input looks like there: not an issuance at all.
        tx.issuances = vec![vec![0xff; 36]];
        assert!(compact_issuances(&network(3), &tx).is_err());
        for coin in [0, 1, 2] {
            assert!(compact_issuances(&network(coin), &tx).unwrap().is_empty());
        }
    }
}
