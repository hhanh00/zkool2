use anyhow::Result;
use tracing::debug;
use zcash_primitives::transaction::Transaction;

use tokio_stream::wrappers::ReceiverStream;
use tonic::metadata::{Ascii, MetadataValue};
use tonic::{async_trait, Request};
use zcash_protocol::consensus::{BlockHeight, BranchId};

use crate::{
    api::{coin::Network, network::LWDInfo},
    lwd::*,
    net::{ChainUpgradeInfo, LwdServer},
    GRPCClient, Hash32,
};

#[async_trait]
impl LwdServer for GRPCClient {
    async fn latest_height(&mut self) -> Result<u32> {
        let block_id = self
            .get_latest_block(Request::new(ChainSpec {}))
            .await?
            .into_inner();
        Ok(block_id.height as u32)
    }

    async fn block(&mut self, _network: &Network, height: u32) -> Result<CompactBlock> {
        let block = self
            .get_block(Request::new(BlockId {
                height: height as u64,
                hash: vec![],
            }))
            .await?
            .into_inner();
        Ok(block)
    }

    type CompactBlockStream = ReceiverStream<Result<CompactBlock>>;
    async fn block_range(
        &mut self,
        _network: &Network,
        start: u32,
        end: u32,
    ) -> Result<Self::CompactBlockStream> {
        Ok(block_range_request(self, start, end, None).await?.0)
    }

    async fn transaction(&mut self, network: &Network, txid: &[u8]) -> Result<(u32, Transaction)> {
        let rtx = self
            .get_transaction(Request::new(TxFilter {
                hash: txid.to_vec(),
                ..Default::default()
            }))
            .await?
            .into_inner();
        let height = rtx.height as u32;
        let branch_id = BranchId::for_height(network, BlockHeight::from_u32(height));
        let tx = Transaction::read(&mut &rtx.data[..], branch_id)?;
        Ok((height, tx))
    }

    async fn post_transaction(&mut self, height: u32, tx: &[u8]) -> Result<String> {
        let rep = self
            .send_transaction(Request::new(RawTransaction {
                data: tx.to_vec(),
                height: height as u64,
            }))
            .await?
            .into_inner();
        let m = if rep.error_code == 0 {
            rep.error_message.trim_matches('"').to_string()
        } else {
            rep.error_message
        };
        Ok(m)
    }

    type TransactionStream = ReceiverStream<Result<(u32, Transaction, usize)>>;
    async fn taddress_txs(
        &mut self,
        network: &Network,
        taddress: &str,
        start: u32,
        end: u32,
    ) -> Result<Self::TransactionStream> {
        let mut txs = self
            .get_taddress_txids(Request::new(TransparentAddressBlockFilter {
                address: taddress.to_string(),
                range: Some(BlockRange {
                    start: Some(BlockId {
                        height: start as u64,
                        hash: vec![],
                    }),
                    end: Some(BlockId {
                        height: end as u64,
                        hash: vec![],
                    }),
                    spam_filter_threshold: 0,
                }),
            }))
            .await?
            .into_inner();
        let network = *network;
        let (sender, rx) = tokio::sync::mpsc::channel::<Result<(u32, Transaction, usize)>>(10);
        tokio::spawn(async move {
            // A transport or decode error is the stream's last item.
            let forward = async {
                loop {
                    // The consumer dropped the stream, on a cancel for one
                    // (#1481): stop waiting on the server and end the task.
                    let rtx = tokio::select! {
                        _ = sender.closed() => break,
                        message = txs.message() => match message? {
                            Some(rtx) => rtx,
                            None => break,
                        },
                    };
                    let len = rtx.data.len();
                    let branch_id =
                        BranchId::for_height(&network, BlockHeight::from_u32(rtx.height as u32));
                    let tx = match Transaction::read(&mut &rtx.data[..], branch_id) {
                        Ok(tx) => tx,
                        Err(e) => {
                            tracing::warn!(
                                height = rtx.height,
                                len,
                                "taddress_txs: skipping unparseable tx (e.g. v7): {e}"
                            );
                            continue;
                        }
                    };
                    let txid = tx.txid();
                    let has_tb = tx.transparent_bundle().is_some();
                    let (n_vin, n_vout) = tx
                        .transparent_bundle()
                        .map(|tb| (tb.vin.len(), tb.vout.len()))
                        .unwrap_or((0, 0));
                    debug!(
                        "LWD raw_tx: height={} branch_id={:?} txid={} size={} has_transparent={} n_vin={} n_vout={} raw_hex_first120={}",
                        rtx.height,
                        branch_id,
                        txid,
                        len,
                        has_tb,
                        n_vin,
                        n_vout,
                        hex::encode(&rtx.data[..rtx.data.len().min(120)]),
                    );
                    if sender.send(Ok((rtx.height as u32, tx, len))).await.is_err() {
                        break;
                    }
                }
                Ok::<_, anyhow::Error>(())
            };
            if let Err(e) = forward.await {
                let _ = sender.send(Err(e)).await;
            }
        });
        Ok(ReceiverStream::new(rx))
    }

    async fn mempool_stream(&mut self, network: &Network) -> Result<Self::TransactionStream> {
        let mut txs = self
            .get_mempool_stream(Request::new(Empty {}))
            .await?
            .into_inner();
        let network = *network;
        let (sender, rx) = tokio::sync::mpsc::channel::<Result<(u32, Transaction, usize)>>(10);
        tokio::spawn(async move {
            let forward = async {
                loop {
                    // The consumer went away (an error ended the monitor, or
                    // it was cancelled): stop holding the server's stream
                    // until its next block and end the task (#1538).
                    let rtx = tokio::select! {
                        _ = sender.closed() => break,
                        message = txs.message() => match message? {
                            Some(rtx) => rtx,
                            None => break,
                        },
                    };
                    let len = rtx.data.len();
                    let branch_id =
                        BranchId::for_height(&network, BlockHeight::from_u32(rtx.height as u32));
                    let tx = match Transaction::read(&mut &rtx.data[..], branch_id) {
                        Ok(tx) => tx,
                        Err(e) => {
                            debug!(
                                height = rtx.height,
                                len,
                                "skipping unparseable mempool transaction: {e}"
                            );
                            continue;
                        }
                    };
                    if sender.send(Ok((rtx.height as u32, tx, len))).await.is_err() {
                        break;
                    }
                }
                Ok::<_, anyhow::Error>(())
            };
            if let Err(e) = forward.await {
                let _ = sender.send(Err(e)).await;
            }
        });
        Ok(ReceiverStream::new(rx))
    }

    async fn tree_state(&mut self, height: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
        let state = self
            .get_tree_state(Request::new(BlockId {
                height: height as u64,
                hash: vec![],
            }))
            .await?
            .into_inner();
        let sapling_tree =
            hex::decode(&state.sapling_tree).expect("Failed to decode sapling tree hex");
        let orchard_tree =
            hex::decode(&state.orchard_tree).expect("Failed to decode sapling tree hex");
        let ironwood_tree = hex::decode(&state.ironwood_tree).unwrap_or_default();
        Ok((sapling_tree, orchard_tree, ironwood_tree))
    }

    async fn subtree_roots(&mut self, pool: i32, start: u32) -> Result<Vec<Hash32>> {
        let mut stream = self
            .get_subtree_roots(Request::new(GetSubtreeRootsArg {
                start_index: start,
                shielded_protocol: pool,
                max_entries: 0,
            }))
            .await?
            .into_inner();
        let mut roots = vec![];
        while let Some(root) = stream.message().await? {
            let hash: Hash32 = root
                .root_hash
                .as_slice()
                .try_into()
                .map_err(|_| anyhow::anyhow!("a subtree root of {} bytes", root.root_hash.len()))?;
            roots.push(hash);
        }
        Ok(roots)
    }

    async fn chain_upgrade_info(&mut self) -> Result<Option<ChainUpgradeInfo>> {
        let info = self
            .get_lightd_info(Request::new(Empty {}))
            .await?
            .into_inner();
        Ok(Some(ChainUpgradeInfo::from(info)))
    }
}

/// The block range `start..=end`, asking a load-balancing front end for
/// `region` (Fly.io's `fly-prefer-region`), and the backend that answered,
/// where the server says (`x-backend`).
async fn block_range_request(
    client: &mut GRPCClient,
    start: u32,
    end: u32,
    region: Option<&MetadataValue<Ascii>>,
) -> Result<(ReceiverStream<Result<CompactBlock>>, Option<String>)> {
    debug!("Fetching block range from {} to {}", start, end);
    let mut request = Request::new(BlockRange {
        start: Some(BlockId {
            height: start as u64,
            hash: vec![],
        }),
        end: Some(BlockId {
            height: end as u64,
            hash: vec![],
        }),
        spam_filter_threshold: 0,
    });
    if let Some(region) = region {
        request
            .metadata_mut()
            .insert("fly-prefer-region", region.clone());
    }
    let response = client.get_block_range(request).await?;
    // Which machine behind the server's address answered, where the
    // server says (Fly.io and its cache layer do).
    let header = |name: &str| {
        response
            .metadata()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("-")
            .to_string()
    };
    debug!(
        start,
        end,
        backend = header("x-backend"),
        cache = header("x-cache"),
        region = header("x-region"),
        request_id = header("fly-request-id"),
        "block range response"
    );
    let backend = response
        .metadata()
        .get("x-backend")
        .and_then(|value| value.to_str().ok())
        .map(String::from);
    let mut blocks = response.into_inner();
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<CompactBlock>>(10);
    tokio::spawn(async move {
        // The error goes down the channel as the last item: a stream
        // that failed must not look like one that ended (#1474).
        loop {
            // A consumer that dropped the stream ends the task at once,
            // not at the next block the server sends (#1538).
            let message = tokio::select! {
                _ = tx.closed() => break,
                message = blocks.message() => message,
            };
            match message {
                Ok(Some(block)) => {
                    if tx.send(Ok(block)).await.is_err() {
                        break; // the consumer is gone
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    let _ = tx.send(Err(e.into())).await;
                    break;
                }
            }
        }
    });
    Ok((ReceiverStream::new(rx), backend))
}

/// A lightwalletd client that can ask the server's front end for a region,
/// and remembers which backend answered its last block range. A server
/// that is not behind such a front end ignores the one and never sends the
/// other.
pub struct LwdClient {
    client: GRPCClient,
    region: Option<MetadataValue<Ascii>>,
    backend: Option<String>,
}

impl LwdClient {
    pub fn new(client: GRPCClient) -> Self {
        Self {
            client,
            region: None,
            backend: None,
        }
    }
}

#[async_trait]
impl LwdServer for LwdClient {
    async fn latest_height(&mut self) -> Result<u32> {
        self.client.latest_height().await
    }

    async fn block(&mut self, network: &Network, height: u32) -> Result<CompactBlock> {
        self.client.block(network, height).await
    }

    type CompactBlockStream = ReceiverStream<Result<CompactBlock>>;
    async fn block_range(
        &mut self,
        _network: &Network,
        start: u32,
        end: u32,
    ) -> Result<Self::CompactBlockStream> {
        let (blocks, backend) =
            block_range_request(&mut self.client, start, end, self.region.as_ref()).await?;
        self.backend = backend;
        Ok(blocks)
    }

    async fn transaction(&mut self, network: &Network, txid: &[u8]) -> Result<(u32, Transaction)> {
        self.client.transaction(network, txid).await
    }

    async fn post_transaction(&mut self, height: u32, tx: &[u8]) -> Result<String> {
        self.client.post_transaction(height, tx).await
    }

    type TransactionStream = ReceiverStream<Result<(u32, Transaction, usize)>>;
    async fn taddress_txs(
        &mut self,
        network: &Network,
        taddress: &str,
        start: u32,
        end: u32,
    ) -> Result<Self::TransactionStream> {
        self.client
            .taddress_txs(network, taddress, start, end)
            .await
    }

    async fn mempool_stream(&mut self, network: &Network) -> Result<Self::TransactionStream> {
        self.client.mempool_stream(network).await
    }

    async fn tree_state(&mut self, height: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
        self.client.tree_state(height).await
    }

    async fn subtree_roots(&mut self, pool: i32, start: u32) -> Result<Vec<Hash32>> {
        self.client.subtree_roots(pool, start).await
    }

    fn prefer_region(&mut self, region: Option<&str>) {
        self.region = region.and_then(|region| region.parse().ok());
    }

    fn last_backend(&self) -> Option<String> {
        self.backend.clone()
    }

    async fn chain_upgrade_info(&mut self) -> Result<Option<ChainUpgradeInfo>> {
        self.client.chain_upgrade_info().await
    }
}

/// Lists the public lightwalletd servers over `route`, the wallet's selected
/// transport, so the registry sees no more than the node connection does.
pub async fn query_lwd_list(coin: u8, route: &crate::net::http::Route) -> Result<Vec<LWDInfo>> {
    // 0 = mainnet, 1 = testnet, 2 = regtest
    if coin == 2 {
        return Ok(Vec::new());
    }
    let chain = if coin == 1 { "test" } else { "main" };
    let url = format!("https://hosh.zec.rocks/api/v0/zec.json?chain={chain}");
    let rep = crate::net::http::http_get(
        route,
        &[&url],
        crate::net::http::RetryPolicy::default(),
    )
    .await?
    .json::<serde_json::Value>()?;

    // Parse the JSON response and convert it to Vec<LWDInfo>
    let servers = rep["servers"].as_array().cloned().unwrap_or_default();
    let mut lwd_list = Vec::new();
    for item in servers {
        let hostname = item["hostname"].as_str().unwrap_or_default();
        let port = item["port"].as_u64().unwrap_or(9067);
        let scheme = if hostname.ends_with(".onion") {
            "http"
        } else {
            "https"
        };
        let url = format!("{}://{}:{}", scheme, hostname, port);
        let is_tor = hostname.ends_with(".onion");
        let height = item["height"].as_u64().unwrap_or(0) as u32;
        let status = if item["online"].as_bool().unwrap_or(false) {
            "online"
        } else {
            "offline"
        };
        let uptime = (item["uptime_30d"].as_f64().unwrap_or(0.0) * 100.0) as u32;
        let ping = item["ping"].as_f64().unwrap_or(0.0) as u32;
        // These fields are not present in the API response, use defaults
        let version = item["node_version"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let lwd_info = LWDInfo {
            url,
            is_tor,
            height,
            status: status.to_string(),
            uptime,
            version,
            ping,
        };
        lwd_list.push(lwd_info);
    }

    Ok(lwd_list)
}

#[cfg(test)]
mod producer_tests {
    use super::*;
    use crate::lwd::compact_tx_streamer_server::{CompactTxStreamer, CompactTxStreamerServer};
    use std::pin::Pin;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::task::{Context, Poll};
    use std::time::Duration;
    use tokio_stream::StreamExt;

    /// A server stream that never yields and counts itself as live until
    /// the server drops it, which happens when the client lets go of the
    /// gRPC stream.
    struct Stalled<T> {
        live: Arc<AtomicUsize>,
        _item: std::marker::PhantomData<fn() -> T>,
    }

    impl<T> Stalled<T> {
        fn new(live: &Arc<AtomicUsize>) -> Self {
            live.fetch_add(1, Ordering::SeqCst);
            Self {
                live: live.clone(),
                _item: std::marker::PhantomData,
            }
        }
    }

    impl<T> Drop for Stalled<T> {
        fn drop(&mut self) {
            self.live.fetch_sub(1, Ordering::SeqCst);
        }
    }

    impl<T> tokio_stream::Stream for Stalled<T> {
        type Item = std::result::Result<T, tonic::Status>;
        fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            Poll::Pending
        }
    }

    /// A lightwalletd whose mempool stream opens and then says nothing, as
    /// a quiet mempool does between blocks, and that never answers a
    /// request for the latest block. Its block stream depends on the start
    /// of the range:
    /// - from [`SILENT`], it opens and says nothing;
    /// - from [`STOPS`], it sends three blocks and then says nothing;
    /// - from [`STEADY`], it sends a block every [`GAP`] to the end.
    struct Quiet {
        live: Arc<AtomicUsize>,
    }

    const SILENT: u32 = 1;
    const STOPS: u32 = 100;
    const STEADY: u32 = 200;
    const GAP: Duration = Duration::from_millis(50);

    type BlockStream = Pin<
        Box<dyn tokio_stream::Stream<Item = std::result::Result<CompactBlock, tonic::Status>> + Send>,
    >;

    /// Blocks `start..=end`, one every [`GAP`].
    fn drip(start: u32, end: u32) -> BlockStream {
        Box::pin(futures::stream::unfold(start, move |height| async move {
            if height > end {
                return None;
            }
            tokio::time::sleep(GAP).await;
            let block = CompactBlock {
                height: height as u64,
                ..Default::default()
            };
            Some((Ok(block), height + 1))
        }))
    }

    #[async_trait]
    impl CompactTxStreamer for Quiet {
        type GetBlockRangeStream = BlockStream;
        type GetTaddressTxidsStream = Stalled<RawTransaction>;
        type GetMempoolTxStream = Stalled<CompactTx>;
        type GetMempoolStreamStream = Stalled<RawTransaction>;
        type GetAddressUtxosStreamStream = Stalled<GetAddressUtxosReply>;
        type GetSubtreeRootsStream = Stalled<SubtreeRoot>;

        async fn get_block_range(
            &self,
            request: Request<BlockRange>,
        ) -> std::result::Result<tonic::Response<Self::GetBlockRangeStream>, tonic::Status> {
            let range = request.into_inner();
            let start = range.start.map_or(0, |b| b.height as u32);
            let end = range.end.map_or(0, |b| b.height as u32);
            let blocks: BlockStream = match start {
                STOPS => Box::pin(futures::StreamExt::chain(
                    drip(start, start + 2),
                    Stalled::new(&self.live),
                )),
                STEADY => drip(start, end),
                _ => Box::pin(Stalled::new(&self.live)),
            };
            Ok(tonic::Response::new(blocks))
        }
        async fn get_mempool_stream(
            &self,
            _: Request<Empty>,
        ) -> std::result::Result<tonic::Response<Self::GetMempoolStreamStream>, tonic::Status> {
            Ok(tonic::Response::new(Stalled::new(&self.live)))
        }
        async fn get_latest_block(&self, _: Request<ChainSpec>) -> std::result::Result<tonic::Response<BlockId>, tonic::Status> {
            std::future::pending().await
        }
        async fn get_block(&self, _: Request<BlockId>) -> std::result::Result<tonic::Response<CompactBlock>, tonic::Status> {
            unimplemented!()
        }
        async fn get_transaction(&self, _: Request<TxFilter>) -> std::result::Result<tonic::Response<RawTransaction>, tonic::Status> {
            unimplemented!()
        }
        async fn send_transaction(&self, _: Request<RawTransaction>) -> std::result::Result<tonic::Response<SendResponse>, tonic::Status> {
            unimplemented!()
        }
        async fn get_taddress_txids(
            &self,
            _: Request<TransparentAddressBlockFilter>,
        ) -> std::result::Result<tonic::Response<Self::GetTaddressTxidsStream>, tonic::Status> {
            unimplemented!()
        }
        async fn get_taddress_balance(&self, _: Request<AddressList>) -> std::result::Result<tonic::Response<Balance>, tonic::Status> {
            unimplemented!()
        }
        async fn get_taddress_balance_stream(
            &self,
            _: Request<tonic::Streaming<Address>>,
        ) -> std::result::Result<tonic::Response<Balance>, tonic::Status> {
            unimplemented!()
        }
        async fn get_mempool_tx(&self, _: Request<Exclude>) -> std::result::Result<tonic::Response<Self::GetMempoolTxStream>, tonic::Status> {
            unimplemented!()
        }
        async fn get_tree_state(&self, _: Request<BlockId>) -> std::result::Result<tonic::Response<TreeState>, tonic::Status> {
            unimplemented!()
        }
        async fn get_address_utxos(
            &self,
            _: Request<GetAddressUtxosArg>,
        ) -> std::result::Result<tonic::Response<GetAddressUtxosReplyList>, tonic::Status> {
            unimplemented!()
        }
        async fn get_subtree_roots(
            &self,
            _: Request<GetSubtreeRootsArg>,
        ) -> std::result::Result<tonic::Response<Self::GetSubtreeRootsStream>, tonic::Status> {
            unimplemented!()
        }
        async fn get_address_utxos_stream(
            &self,
            _: Request<GetAddressUtxosArg>,
        ) -> std::result::Result<tonic::Response<Self::GetAddressUtxosStreamStream>, tonic::Status> {
            unimplemented!()
        }
        async fn get_lightd_info(&self, _: Request<Empty>) -> std::result::Result<tonic::Response<LightdInfo>, tonic::Status> {
            unimplemented!()
        }
        async fn ping(&self, _: Request<crate::lwd::Duration>) -> std::result::Result<tonic::Response<PingResponse>, tonic::Status> {
            unimplemented!()
        }
    }

    /// Starts the quiet server and connects a client to it.
    /// Starts the quiet server and connects a client to it whose calls
    /// time out after `idle` without data.
    async fn quiet_server_idle(idle: Duration) -> (GRPCClient, Arc<AtomicUsize>) {
        let live = Arc::new(AtomicUsize::new(0));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let service = CompactTxStreamerServer::new(Quiet { live: live.clone() });
        tokio::spawn(
            tonic::transport::Server::builder()
                .add_service(service)
                .serve_with_incoming(tonic::transport::server::TcpIncoming::from(listener)),
        );
        let channel = tonic::transport::Endpoint::from_shared(format!("http://127.0.0.1:{port}"))
            .unwrap()
            .connect()
            .await
            .unwrap();
        let client = crate::lwd::compact_tx_streamer_client::CompactTxStreamerClient::new(
            crate::net::idle::IdleTimeout::new(channel, idle),
        );
        (client, live)
    }

    /// Starts the quiet server and connects a client whose calls do not
    /// time out during a test.
    async fn quiet_server() -> (GRPCClient, Arc<AtomicUsize>) {
        quiet_server_idle(Duration::from_secs(3600)).await
    }

    async fn wait_for(live: &AtomicUsize, expected: usize) -> bool {
        for _ in 0..40 {
            if live.load(Ordering::SeqCst) == expected {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }

    /// Dropping the stream a producer feeds ends the producer and releases
    /// the server's stream at once, rather than at the server's next
    /// message (#1538).
    #[tokio::test]
    async fn a_dropped_consumer_releases_the_servers_stream() {
        let (mut client, live) = quiet_server().await;

        let mempool = client.mempool_stream(&Network::Main).await.unwrap();
        assert!(wait_for(&live, 1).await, "the mempool stream is open on the server");
        drop(mempool);
        assert!(wait_for(&live, 0).await, "the server's mempool stream was released");

        let blocks = client.block_range(&Network::Main, 1, 10).await.unwrap();
        assert!(wait_for(&live, 1).await, "the block stream is open on the server");
        drop(blocks);
        assert!(wait_for(&live, 0).await, "the server's block stream was released");
    }

    const IDLE: Duration = Duration::from_millis(300);

    fn assert_idle_timeout(error: &anyhow::Error) {
        assert!(
            crate::net::idle::is_idle_timeout(error),
            "not an idle timeout: {error:#}"
        );
    }

    /// A call the server never answers fails once the window is over,
    /// instead of waiting forever (#1654).
    #[tokio::test]
    async fn a_call_the_server_never_answers_times_out() {
        let (mut client, _) = quiet_server_idle(IDLE).await;
        let started = std::time::Instant::now();
        let error = tokio::time::timeout(Duration::from_secs(5), client.latest_height())
            .await
            .expect("the call hung")
            .unwrap_err();
        assert_idle_timeout(&error);
        assert!(started.elapsed() >= IDLE);
        assert!(format!("{error:#}").contains("GetLatestBlock"), "{error:#}");
    }

    /// A stream that stops sending fails after the window, with the
    /// blocks it sent first delivered.
    #[tokio::test]
    async fn a_stream_that_stops_times_out() {
        let (mut client, _) = quiet_server_idle(IDLE).await;
        let mut blocks = client.block_range(&Network::Main, STOPS, STOPS + 50).await.unwrap();
        for height in STOPS..STOPS + 3 {
            let block = blocks.next().await.unwrap().unwrap();
            assert_eq!(block.height, height as u64);
        }
        let error = tokio::time::timeout(Duration::from_secs(5), blocks.next())
            .await
            .expect("the stream hung")
            .unwrap()
            .unwrap_err();
        assert_idle_timeout(&error);
    }

    /// A stream that keeps sending is not cut off, however long it runs
    /// past the window.
    #[tokio::test]
    async fn a_steady_stream_outlasts_the_window() {
        let (mut client, _) = quiet_server_idle(IDLE).await;
        let end = STEADY + 19; // 20 blocks, 50 ms apart: 1 s, over 3 windows
        let mut blocks = client.block_range(&Network::Main, STEADY, end).await.unwrap();
        let mut last = 0;
        while let Some(block) = blocks.next().await {
            last = block.unwrap().height;
        }
        assert_eq!(last, end as u64);
    }

    /// A stream that opens but never sends fails the same way.
    #[tokio::test]
    async fn a_silent_stream_times_out() {
        let (mut client, _) = quiet_server_idle(IDLE).await;
        let mut blocks = client.block_range(&Network::Main, SILENT, 10).await.unwrap();
        let error = tokio::time::timeout(Duration::from_secs(5), blocks.next())
            .await
            .expect("the stream hung")
            .unwrap()
            .unwrap_err();
        assert_idle_timeout(&error);
    }

    #[tokio::test]
    async fn mempool_stream_skips_unparseable_v7_transactions() {
        use zcash_primitives::transaction::{Authorized, TransactionData, TxVersion};
        use zcash_protocol::value::Zatoshis;

        type TxStream = Pin<
            Box<
                dyn tokio_stream::Stream<Item = std::result::Result<RawTransaction, tonic::Status>>
                    + Send,
            >,
        >;

        struct MixedMempool {
            txs: Vec<RawTransaction>,
        }

        #[async_trait]
        impl CompactTxStreamer for MixedMempool {
            type GetBlockRangeStream = BlockStream;
            type GetTaddressTxidsStream = Stalled<RawTransaction>;
            type GetMempoolTxStream = Stalled<CompactTx>;
            type GetMempoolStreamStream = TxStream;
            type GetAddressUtxosStreamStream = Stalled<GetAddressUtxosReply>;
            type GetSubtreeRootsStream = Stalled<SubtreeRoot>;

            async fn get_mempool_stream(
                &self,
                _: Request<Empty>,
            ) -> std::result::Result<tonic::Response<Self::GetMempoolStreamStream>, tonic::Status>
            {
                let items: Vec<_> = self.txs.iter().cloned().map(Ok).collect();
                Ok(tonic::Response::new(Box::pin(tokio_stream::iter(items))))
            }
            async fn get_block_range(&self, _: Request<BlockRange>) -> std::result::Result<tonic::Response<Self::GetBlockRangeStream>, tonic::Status> { unimplemented!() }
            async fn get_latest_block(&self, _: Request<ChainSpec>) -> std::result::Result<tonic::Response<BlockId>, tonic::Status> { unimplemented!() }
            async fn get_block(&self, _: Request<BlockId>) -> std::result::Result<tonic::Response<CompactBlock>, tonic::Status> { unimplemented!() }
            async fn get_transaction(&self, _: Request<TxFilter>) -> std::result::Result<tonic::Response<RawTransaction>, tonic::Status> { unimplemented!() }
            async fn send_transaction(&self, _: Request<RawTransaction>) -> std::result::Result<tonic::Response<SendResponse>, tonic::Status> { unimplemented!() }
            async fn get_taddress_txids(&self, _: Request<TransparentAddressBlockFilter>) -> std::result::Result<tonic::Response<Self::GetTaddressTxidsStream>, tonic::Status> { unimplemented!() }
            async fn get_taddress_balance(&self, _: Request<AddressList>) -> std::result::Result<tonic::Response<Balance>, tonic::Status> { unimplemented!() }
            async fn get_taddress_balance_stream(&self, _: Request<tonic::Streaming<Address>>) -> std::result::Result<tonic::Response<Balance>, tonic::Status> { unimplemented!() }
            async fn get_mempool_tx(&self, _: Request<Exclude>) -> std::result::Result<tonic::Response<Self::GetMempoolTxStream>, tonic::Status> { unimplemented!() }
            async fn get_tree_state(&self, _: Request<BlockId>) -> std::result::Result<tonic::Response<TreeState>, tonic::Status> { unimplemented!() }
            async fn get_address_utxos(&self, _: Request<GetAddressUtxosArg>) -> std::result::Result<tonic::Response<GetAddressUtxosReplyList>, tonic::Status> { unimplemented!() }
            async fn get_subtree_roots(&self, _: Request<GetSubtreeRootsArg>) -> std::result::Result<tonic::Response<Self::GetSubtreeRootsStream>, tonic::Status> { unimplemented!() }
            async fn get_address_utxos_stream(&self, _: Request<GetAddressUtxosArg>) -> std::result::Result<tonic::Response<Self::GetAddressUtxosStreamStream>, tonic::Status> { unimplemented!() }
            async fn get_lightd_info(&self, _: Request<Empty>) -> std::result::Result<tonic::Response<LightdInfo>, tonic::Status> { unimplemented!() }
            async fn ping(&self, _: Request<crate::lwd::Duration>) -> std::result::Result<tonic::Response<PingResponse>, tonic::Status> { unimplemented!() }
        }

        // Fake v7 / unknown transaction header (header = 0x80000007).
        let fake_v7_bytes = vec![0x07, 0x00, 0x00, 0x80, 0x01, 0x02, 0x03, 0x04];
        let valid_tx = TransactionData::<Authorized>::from_parts(
            TxVersion::V6,
            BranchId::Nu8,
            0,
            BlockHeight::from_u32(4_726_100),
            Zatoshis::ZERO,
            None,
            None,
            None,
            None,
        )
        .freeze()
        .unwrap();
        let expected_txid = valid_tx.txid();
        let mut valid_bytes = Vec::new();
        valid_tx.write(&mut valid_bytes).unwrap();

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let svc = CompactTxStreamerServer::new(MixedMempool {
            txs: vec![
                RawTransaction {
                    data: fake_v7_bytes,
                    height: 4_726_001,
                },
                RawTransaction {
                    data: valid_bytes,
                    height: 4_726_001,
                },
            ],
        });
        tokio::spawn(
            tonic::transport::Server::builder()
                .add_service(svc)
                .serve_with_incoming(tonic::transport::server::TcpIncoming::from(listener)),
        );
        let channel = tonic::transport::Endpoint::from_shared(format!("http://127.0.0.1:{port}"))
            .unwrap()
            .connect()
            .await
            .unwrap();
        let mut client = crate::lwd::compact_tx_streamer_client::CompactTxStreamerClient::new(
            crate::net::idle::IdleTimeout::new(channel, Duration::from_secs(10)),
        );
        let mut stream = client.mempool_stream(&Network::Test).await.unwrap();
        let (height, tx, _) = stream.next().await.unwrap().unwrap();
        assert_eq!(height, 4_726_001);
        assert_eq!(tx.txid(), expected_txid);
        assert!(stream.next().await.is_none());
    }

    #[tokio::test]
    async fn taddress_txs_skips_unparseable_v7_transactions() {
        use zcash_primitives::transaction::{Authorized, TransactionData, TxVersion};
        use zcash_protocol::value::Zatoshis;

        type TxStream = Pin<
            Box<
                dyn tokio_stream::Stream<Item = std::result::Result<RawTransaction, tonic::Status>>
                    + Send,
            >,
        >;

        struct MixedTaddressTxs {
            txs: Vec<RawTransaction>,
        }

        #[async_trait]
        impl CompactTxStreamer for MixedTaddressTxs {
            type GetBlockRangeStream = BlockStream;
            type GetTaddressTxidsStream = TxStream;
            type GetMempoolTxStream = Stalled<CompactTx>;
            type GetMempoolStreamStream = Stalled<RawTransaction>;
            type GetAddressUtxosStreamStream = Stalled<GetAddressUtxosReply>;
            type GetSubtreeRootsStream = Stalled<SubtreeRoot>;

            async fn get_taddress_txids(
                &self,
                _: Request<TransparentAddressBlockFilter>,
            ) -> std::result::Result<tonic::Response<Self::GetTaddressTxidsStream>, tonic::Status>
            {
                let items: Vec<_> = self.txs.iter().cloned().map(Ok).collect();
                Ok(tonic::Response::new(Box::pin(tokio_stream::iter(items))))
            }
            async fn get_mempool_stream(&self, _: Request<Empty>) -> std::result::Result<tonic::Response<Self::GetMempoolStreamStream>, tonic::Status> { unimplemented!() }
            async fn get_block_range(&self, _: Request<BlockRange>) -> std::result::Result<tonic::Response<Self::GetBlockRangeStream>, tonic::Status> { unimplemented!() }
            async fn get_latest_block(&self, _: Request<ChainSpec>) -> std::result::Result<tonic::Response<BlockId>, tonic::Status> { unimplemented!() }
            async fn get_block(&self, _: Request<BlockId>) -> std::result::Result<tonic::Response<CompactBlock>, tonic::Status> { unimplemented!() }
            async fn get_transaction(&self, _: Request<TxFilter>) -> std::result::Result<tonic::Response<RawTransaction>, tonic::Status> { unimplemented!() }
            async fn send_transaction(&self, _: Request<RawTransaction>) -> std::result::Result<tonic::Response<SendResponse>, tonic::Status> { unimplemented!() }
            async fn get_taddress_balance(&self, _: Request<AddressList>) -> std::result::Result<tonic::Response<Balance>, tonic::Status> { unimplemented!() }
            async fn get_taddress_balance_stream(&self, _: Request<tonic::Streaming<Address>>) -> std::result::Result<tonic::Response<Balance>, tonic::Status> { unimplemented!() }
            async fn get_mempool_tx(&self, _: Request<Exclude>) -> std::result::Result<tonic::Response<Self::GetMempoolTxStream>, tonic::Status> { unimplemented!() }
            async fn get_tree_state(&self, _: Request<BlockId>) -> std::result::Result<tonic::Response<TreeState>, tonic::Status> { unimplemented!() }
            async fn get_address_utxos(&self, _: Request<GetAddressUtxosArg>) -> std::result::Result<tonic::Response<GetAddressUtxosReplyList>, tonic::Status> { unimplemented!() }
            async fn get_subtree_roots(&self, _: Request<GetSubtreeRootsArg>) -> std::result::Result<tonic::Response<Self::GetSubtreeRootsStream>, tonic::Status> { unimplemented!() }
            async fn get_address_utxos_stream(&self, _: Request<GetAddressUtxosArg>) -> std::result::Result<tonic::Response<Self::GetAddressUtxosStreamStream>, tonic::Status> { unimplemented!() }
            async fn get_lightd_info(&self, _: Request<Empty>) -> std::result::Result<tonic::Response<LightdInfo>, tonic::Status> { unimplemented!() }
            async fn ping(&self, _: Request<crate::lwd::Duration>) -> std::result::Result<tonic::Response<PingResponse>, tonic::Status> { unimplemented!() }
        }

        let fake_v7_bytes = vec![0x07, 0x00, 0x00, 0x80, 0x01, 0x02, 0x03, 0x04];
        let valid_tx = TransactionData::<Authorized>::from_parts(
            TxVersion::V6,
            BranchId::Nu8,
            0,
            BlockHeight::from_u32(4_726_100),
            Zatoshis::ZERO,
            None,
            None,
            None,
            None,
        )
        .freeze()
        .unwrap();
        let expected_txid = valid_tx.txid();
        let mut valid_bytes = Vec::new();
        valid_tx.write(&mut valid_bytes).unwrap();

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let svc = CompactTxStreamerServer::new(MixedTaddressTxs {
            txs: vec![
                RawTransaction {
                    data: fake_v7_bytes,
                    height: 4_726_001,
                },
                RawTransaction {
                    data: valid_bytes,
                    height: 4_726_002,
                },
            ],
        });
        tokio::spawn(
            tonic::transport::Server::builder()
                .add_service(svc)
                .serve_with_incoming(tonic::transport::server::TcpIncoming::from(listener)),
        );
        let channel = tonic::transport::Endpoint::from_shared(format!("http://127.0.0.1:{port}"))
            .unwrap()
            .connect()
            .await
            .unwrap();
        let mut client = crate::lwd::compact_tx_streamer_client::CompactTxStreamerClient::new(
            crate::net::idle::IdleTimeout::new(channel, Duration::from_secs(10)),
        );
        let mut stream = client
            .taddress_txs(
                &Network::Test,
                "tm9ofD7kHR7AF8MsJomEzLqGcrLCBkD9gDj",
                4_726_000,
                4_726_010,
            )
            .await
            .unwrap();
        let (height, tx, _) = stream.next().await.unwrap().unwrap();
        assert_eq!(height, 4_726_002);
        assert_eq!(tx.txid(), expected_txid);
        assert!(stream.next().await.is_none());
    }
}
