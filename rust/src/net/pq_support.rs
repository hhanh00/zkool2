//! Whether a server can look up the history of a post-quantum address
//! (ZIP 333). A lightwalletd that predates them refuses one as an invalid
//! argument; the sync then skips the post-quantum addresses and finishes with
//! the others, and the wallet says that this server cannot see payments to
//! them.
//!
//! The verdict is kept in memory per server and set again by every sync that
//! asks: a server that gains the support is seen to have it at the next one.
//! Another server, or a restart, starts with no verdict.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use anyhow::Result;

static VERDICTS: LazyLock<Mutex<HashMap<String, bool>>> = LazyLock::new(Default::default);

/// Whether `server` answered post-quantum lookups the last time it was asked:
/// `None` when it was not asked since the wallet started.
pub fn verdict(server: &str) -> Option<bool> {
    VERDICTS.lock().unwrap().get(server).copied()
}

fn record(server: &str, supported: bool) {
    VERDICTS.lock().unwrap().insert(server.to_string(), supported);
}

/// Whether `error` is the server refusing the address itself as an invalid
/// argument, as a server without post-quantum support does. Any other error,
/// a dropped connection or a timeout among them, says nothing about it.
pub fn is_refusal(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<tonic::Status>()
            .is_some_and(|status| status.code() == tonic::Code::InvalidArgument)
    })
}

/// The post-quantum lookups of one scan of `server`. After the first refusal
/// the scan skips the rest: the server will refuse them all.
pub struct PqLookups<'a> {
    server: &'a str,
    refused: bool,
}

impl<'a> PqLookups<'a> {
    pub fn new(server: &'a str) -> Self {
        Self {
            server,
            refused: false,
        }
    }

    /// Whether the server refused a lookup earlier in this scan.
    pub fn refused(&self) -> bool {
        self.refused
    }

    /// The server answered a lookup.
    pub fn answered(&mut self) {
        record(self.server, true);
    }

    /// A lookup failed with `error`: a refusal is recorded and taken as the
    /// end of the post-quantum lookups of this scan; any other error is
    /// returned, to fail the scan as before.
    pub fn failed(&mut self, error: anyhow::Error) -> Result<()> {
        if !is_refusal(&error) {
            return Err(error);
        }
        tracing::warn!(
            "{} does not look up post-quantum addresses; skipping them: {error:#}",
            self.server
        );
        self.refused = true;
        record(self.server, false);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_invalid_argument_is_a_refusal() {
        let refusal = anyhow::Error::new(tonic::Status::invalid_argument(
            "checkTaddress: transparent address contains invalid characters",
        ))
        .context("the history could not be read");
        assert!(is_refusal(&refusal));
        for other in [
            tonic::Status::unavailable("connection reset"),
            tonic::Status::deadline_exceeded("idle"),
            tonic::Status::unimplemented("GetTaddressTxids"),
        ] {
            assert!(!is_refusal(&anyhow::Error::new(other)));
        }
        assert!(!is_refusal(&anyhow::anyhow!("invalid argument")));
    }

    #[test]
    fn a_verdict_is_per_server_and_follows_the_last_answer() {
        assert_eq!(verdict("pq-support-test-a"), None);
        let mut lookups = PqLookups::new("pq-support-test-a");
        let refusal = anyhow::Error::new(tonic::Status::invalid_argument("bad address"));
        lookups.failed(refusal).unwrap();
        assert!(lookups.refused());
        assert_eq!(verdict("pq-support-test-a"), Some(false));
        assert_eq!(verdict("pq-support-test-b"), None);

        PqLookups::new("pq-support-test-a").answered();
        assert_eq!(verdict("pq-support-test-a"), Some(true));
    }

    #[test]
    fn another_error_fails_the_scan_and_sets_no_verdict() {
        let mut lookups = PqLookups::new("pq-support-test-c");
        let error = anyhow::Error::new(tonic::Status::unavailable("connection reset"));
        assert!(lookups.failed(error).is_err());
        assert!(!lookups.refused());
        assert_eq!(verdict("pq-support-test-c"), None);
    }
}

/// A server that refuses post-quantum addresses, for the scans' tests.
#[cfg(test)]
pub(crate) mod testing {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use anyhow::Result;
    use tokio_stream::wrappers::ReceiverStream;
    use tonic::async_trait;
    use zcash_keys::address::TransparentReceiver;
    use zcash_primitives::transaction::Transaction;
    use zcash_protocol::consensus::BranchId;

    use crate::api::coin::Network;
    use crate::lwd::CompactBlock;
    use crate::net::{read_transaction, LwdServer};

    /// The history of some legacy addresses, as raw transactions; a lookup of
    /// a post-quantum address fails with `code`, at the call or as the first
    /// item of the stream. Every address asked about is noted in `asked`.
    pub(crate) struct PqRefusing {
        pub history: HashMap<String, Vec<(u32, Vec<u8>)>>,
        pub code: tonic::Code,
        pub at_call: bool,
        pub asked: Arc<Mutex<Vec<String>>>,
    }

    impl PqRefusing {
        /// How many post-quantum addresses were asked about.
        pub fn post_quantum_asked(asked: &Mutex<Vec<String>>, network: &Network) -> usize {
            asked.lock().unwrap().iter().filter(|a| is_post_quantum(network, a)).count()
        }
    }

    fn is_post_quantum(network: &Network, address: &str) -> bool {
        let receiver = crate::pay::plan::get_transparent_receiver(network, address).unwrap();
        !matches!(receiver, TransparentReceiver::Legacy(_))
    }

    #[async_trait]
    impl LwdServer for PqRefusing {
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
            self.asked.lock().unwrap().push(taddress.to_string());
            let (tx, rx) = tokio::sync::mpsc::channel(10);
            if is_post_quantum(network, taddress) {
                // What testnet.zec.rocks answers (lightwalletd v0.6.3).
                let status = tonic::Status::new(
                    self.code,
                    format!("checkTaddress: transparent address {taddress} contains invalid characters"),
                );
                if self.at_call {
                    return Err(status.into());
                }
                tx.send(Err(status.into())).await.unwrap();
                return Ok(ReceiverStream::new(rx));
            }
            for (height, bytes) in self.history.get(taddress).into_iter().flatten() {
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
}
