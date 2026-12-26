//! Nym mixnet transport.
//!
//! Provides TCP streams through the Nym mixnet via a shared
//! `nym_smolmix::Tunnel`. Hostname resolution also goes over the tunnel
//! (DNS to 1.1.1.1 via the mixnet UDP socket) so server names are never
//! resolved locally.
//!
//! Mixnet connections can stall or drop (gateway churn, bridge shutdown), and
//! nothing reports it. So a new tunnel is tried before it is used, and pinged
//! for as long as it is: one that stops answering is discarded, its streams
//! fail, and the next call bootstraps a fresh one through another gateway.
//! The pings also keep it: exit gateways drop a client that sends nothing for
//! 60 s. A tunnel nobody uses is closed.

use std::collections::HashMap;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::task::{Context as TaskContext, Poll};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use hickory_net::proto::op::{Message, Query};
use hickory_net::proto::rr::{Name, RData, RecordType};
use nym_smolmix::{TcpStream, Tunnel};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::Mutex;
use tokio_util::sync::{CancellationToken, WaitForCancellationFutureOwned};

/// Reached over the tunnel.
const DNS_SERVER: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 53);
/// Per-attempt DNS query timeout (a fresh socket is used for the retry).
const DNS_TIMEOUT: Duration = Duration::from_secs(10);
const DNS_ATTEMPTS: usize = 2;
/// How long a resolved address may be reused without a new lookup.
const DNS_TTL: Duration = Duration::from_secs(300);
/// Give up on a TCP connect through the mixnet after this long.
const TCP_CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Give up on tunnel bootstrap after this long, all gateways included. The
/// bootstrap holds the tunnel lock, so a hang here would otherwise block every
/// caller forever.
const BOOTSTRAP_TIMEOUT: Duration = Duration::from_secs(90);
/// Exit gateways tried for a new tunnel; many never answer.
const BOOTSTRAP_ATTEMPTS: usize = 3;
/// How a new tunnel is tried: pings, and the wait after each. An answer takes
/// about a second.
const CHECK: (usize, Duration) = (3, Duration::from_secs(3));
/// The same for a tunnel in use, where a download can hold an answer back.
const KEEPALIVE_CHECK: (usize, Duration) = (4, Duration::from_secs(5));
/// How often a tunnel is pinged. Exit gateways drop a client after 60 s
/// without a packet from it.
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(25);
/// Close a tunnel without a stream for this long. It would send cover traffic
/// for ever, even once the wallet is offline or on another transport.
const UNUSED_LIMIT: Duration = Duration::from_secs(120);

/// A tunnel and what is known of its use.
struct Shared {
    tunnel: Tunnel,
    usage: Arc<Usage>,
}

struct Usage {
    streams: AtomicUsize,
    last_used: StdMutex<Instant>,
    /// Cancelled when the tunnel is discarded.
    closed: CancellationToken,
}

impl Usage {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            streams: AtomicUsize::new(0),
            last_used: StdMutex::new(Instant::now()),
            closed: CancellationToken::new(),
        })
    }

    fn touch(&self) {
        if let Ok(mut last_used) = self.last_used.lock() {
            *last_used = Instant::now();
        }
    }

    fn has_streams(&self) -> bool {
        self.streams.load(Ordering::Relaxed) > 0
    }

    fn is_unused(&self) -> bool {
        !self.has_streams()
            && self
                .last_used
                .lock()
                .is_ok_and(|last_used| last_used.elapsed() >= UNUSED_LIMIT)
    }
}

/// A stream over the tunnel. It fails when the tunnel is discarded: on its
/// own it would wait for data that can no longer come.
pub struct NymStream<S = TcpStream> {
    inner: S,
    usage: Arc<Usage>,
    closed: Pin<Box<WaitForCancellationFutureOwned>>,
}

impl<S> NymStream<S> {
    fn new(inner: S, usage: Arc<Usage>) -> Self {
        usage.streams.fetch_add(1, Ordering::Relaxed);
        Self {
            inner,
            closed: Box::pin(usage.closed.clone().cancelled_owned()),
            usage,
        }
    }

    /// An error once the tunnel is discarded; wakes the task when it is.
    fn check_open(&mut self, cx: &mut TaskContext<'_>) -> std::io::Result<()> {
        // A completed future must not be polled again.
        if self.usage.closed.is_cancelled() || self.closed.as_mut().poll(cx).is_ready() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionAborted,
                "the Nym tunnel stopped answering",
            ));
        }
        Ok(())
    }
}

impl<S> Drop for NymStream<S> {
    fn drop(&mut self) {
        self.usage.touch();
        self.usage.streams.fetch_sub(1, Ordering::Relaxed);
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for NymStream<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut TaskContext<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        self.check_open(cx)?;
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for NymStream<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut TaskContext<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        self.check_open(cx)?;
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        cx: &mut TaskContext<'_>,
    ) -> Poll<std::io::Result<()>> {
        self.check_open(cx)?;
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut TaskContext<'_>,
    ) -> Poll<std::io::Result<()>> {
        self.check_open(cx)?;
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

static TUNNEL: Mutex<Option<Arc<Shared>>> = Mutex::const_new(None);

static DNS_CACHE: StdMutex<Option<HashMap<String, (IpAddr, Instant)>>> = StdMutex::new(None);

/// Get the shared mixnet tunnel, bootstrapping one if none is cached.
/// The lock is held during bootstrap so concurrent callers wait for the
/// same tunnel instead of racing to build their own.
async fn get_tunnel() -> Result<Arc<Shared>> {
    let mut slot = TUNNEL.lock().await;
    if let Some(shared) = &*slot {
        // Under the lock: the keepalive closes an unused tunnel under it too.
        shared.usage.touch();
        return Ok(shared.clone());
    }
    let start = Instant::now();
    let tunnel = tokio::time::timeout(BOOTSTRAP_TIMEOUT, bootstrap())
        .await
        .map_err(|_| anyhow::anyhow!("Nym mixnet tunnel bootstrap timed out"))??;
    tracing::info!("Nym mixnet tunnel ready in {:?}", start.elapsed());
    let shared = Arc::new(Shared {
        tunnel,
        usage: Usage::new(),
    });
    *slot = Some(shared.clone());
    tokio::spawn(keep_alive(shared.clone()));
    Ok(shared)
}

/// A tunnel that answers. Each attempt gets another exit gateway.
async fn bootstrap() -> Result<Tunnel> {
    let mut last_err = None;
    for attempt in 0..BOOTSTRAP_ATTEMPTS {
        tracing::info!("bootstrapping Nym mixnet tunnel (attempt {attempt})");
        match Tunnel::builder().build().await {
            Ok(tunnel) => {
                if ping(&tunnel, CHECK).await {
                    return Ok(tunnel);
                }
                tracing::warn!("the new Nym tunnel does not answer; trying another gateway");
                tokio::spawn(async move { tunnel.shutdown().await });
                last_err = Some(anyhow::anyhow!("the Nym exit gateways do not answer"));
            }
            Err(e) => {
                tracing::warn!("failed to bootstrap Nym mixnet tunnel: {e:#}");
                last_err = Some(e.into());
            }
        }
    }
    Err(last_err.expect("BOOTSTRAP_ATTEMPTS > 0")).context("failed to bootstrap Nym mixnet tunnel")
}

/// Whether the tunnel carries packets both ways: a DNS query for the root,
/// which says nothing of the wallet, repeated since either packet can be lost.
async fn ping(tunnel: &Tunnel, (attempts, wait): (usize, Duration)) -> bool {
    let Ok(Ok(udp)) = tokio::time::timeout(wait, tunnel.udp_socket()).await else {
        return false;
    };
    let mut query = Message::query();
    query.metadata.recursion_desired = true;
    query.add_query(Query::query(Name::root(), RecordType::NS));
    let Ok(query) = query.to_vec() else {
        return false;
    };
    for _ in 0..attempts {
        let answer = tokio::time::timeout(wait, async {
            udp.send_to(&query, DNS_SERVER).await?;
            // Also the answer to an earlier attempt.
            udp.recv_from(&mut [0u8; 1500]).await
        });
        if matches!(answer.await, Ok(Ok(_))) {
            return true;
        }
    }
    false
}

/// Ping the tunnel until it stops answering or is no longer used, then
/// discard it.
async fn keep_alive(shared: Arc<Shared>) {
    loop {
        tokio::select! {
            _ = shared.usage.closed.cancelled() => return,
            _ = tokio::time::sleep(KEEPALIVE_INTERVAL) => {}
        }
        let mut slot = TUNNEL.lock().await;
        if shared.usage.is_unused() {
            tracing::info!("closing the unused Nym tunnel");
            discard_locked(&mut slot, &shared);
            return;
        }
        drop(slot);
        if !ping(&shared.tunnel, KEEPALIVE_CHECK).await {
            discard(&shared).await;
            return;
        }
    }
}

/// Discard the tunnel if it is still the cached one, so the next call
/// bootstraps a fresh one.
async fn discard(shared: &Arc<Shared>) {
    let mut slot = TUNNEL.lock().await;
    if slot.as_ref().is_some_and(|s| Arc::ptr_eq(s, shared)) {
        tracing::warn!("Nym tunnel failed; discarding it and clearing the DNS cache");
    }
    discard_locked(&mut slot, shared);
}

/// The tunnel is shut down in the background.
fn discard_locked(slot: &mut Option<Arc<Shared>>, shared: &Arc<Shared>) {
    if !slot.as_ref().is_some_and(|s| Arc::ptr_eq(s, shared)) {
        return;
    }
    *slot = None;
    if let Ok(mut cache) = DNS_CACHE.lock() {
        *cache = None;
    }
    shared.usage.closed.cancel();
    let tunnel = shared.tunnel.clone();
    tokio::spawn(async move { tunnel.shutdown().await });
}

/// After a connection failed: without other streams, discard the tunnel, as
/// another gateway may reach the server. With some, only if it is dead, or
/// one connection that fails would end a sync that works.
async fn connection_failed(shared: Arc<Shared>) {
    if !shared.usage.has_streams() {
        discard(&shared).await;
        return;
    }
    tokio::spawn(async move {
        if !ping(&shared.tunnel, KEEPALIVE_CHECK).await {
            discard(&shared).await;
        }
    });
}

/// Open a TCP stream to (host, port) through the Nym mixnet. After a
/// transport-level failure the next attempt (e.g. the mempool retry loop)
/// gets a fresh tunnel, unless this one still serves other streams.
pub async fn nym_connect(host: &str, port: u16) -> Result<NymStream> {
    let shared = get_tunnel().await?;

    let ip = match resolve_over_nym(&shared.tunnel, host).await {
        Ok(Some(ip)) => ip,
        // The DNS server answered but had no A record: the tunnel works,
        // the hostname is just unresolvable.
        Ok(None) => anyhow::bail!("no A record for {host} from mixnet DNS"),
        Err(e) => {
            connection_failed(shared).await;
            return Err(e);
        }
    };

    let connect = shared.tunnel.tcp_connect(SocketAddr::new(ip, port));
    match tokio::time::timeout(TCP_CONNECT_TIMEOUT, connect).await {
        Ok(Ok(stream)) => Ok(NymStream::new(stream, shared.usage.clone())),
        Ok(Err(e)) => {
            connection_failed(shared).await;
            Err(e).with_context(|| format!("mixnet TCP connect to {host}:{port} failed"))
        }
        Err(_) => {
            connection_failed(shared).await;
            anyhow::bail!("mixnet TCP connect to {host}:{port} timed out")
        }
    }
}

/// Resolve `host` through the mixnet unless it is an IP literal or freshly
/// cached. Returns `Ok(None)` when the DNS server responded without an A
/// record (tunnel healthy, name unresolvable); `Err` on transport failure.
async fn resolve_over_nym(tunnel: &Tunnel, host: &str) -> Result<Option<IpAddr>> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(Some(ip));
    }
    if let Some(ip) = dns_cache_get(host) {
        return Ok(Some(ip));
    }

    let mut last_err = None;
    for attempt in 0..DNS_ATTEMPTS {
        // The timeout covers the whole query: socket creation and send can
        // also stall when the tunnel's bridge is unhealthy, not just recv.
        let query = tokio::time::timeout(DNS_TIMEOUT, dns_query(tunnel, host))
            .await
            .map_err(|_| anyhow::anyhow!("mixnet DNS lookup for {host} timed out"))
            .and_then(|r| r);
        match query {
            Ok(answer) => {
                if let Some(ip) = answer {
                    dns_cache_put(host, ip);
                }
                return Ok(answer);
            }
            Err(e) => {
                tracing::warn!("mixnet DNS lookup for {host} failed (attempt {attempt}): {e:#}");
                last_err = Some(e);
            }
        }
    }
    Err(last_err.expect("DNS_ATTEMPTS > 0"))
}

/// One DNS A query over a fresh tunnel UDP socket.
/// `Ok(None)` means the server responded without a usable A record.
async fn dns_query(tunnel: &Tunnel, host: &str) -> Result<Option<IpAddr>> {
    let udp = tunnel.udp_socket().await?;
    let mut query = Message::query();
    query.metadata.recursion_desired = true;
    query.add_query(Query::query(Name::from_ascii(host)?, RecordType::A));
    udp.send_to(&query.to_vec()?, DNS_SERVER).await?;
    let mut buf = [0u8; 1500];
    let (len, _src) = udp.recv_from(&mut buf).await?;
    let response = Message::from_vec(&buf[..len])?;
    Ok(first_a_record(&response))
}

fn dns_cache_get(host: &str) -> Option<IpAddr> {
    let cache = DNS_CACHE.lock().ok()?;
    let (ip, at) = cache.as_ref()?.get(host)?;
    (at.elapsed() < DNS_TTL).then_some(*ip)
}

fn dns_cache_put(host: &str, ip: IpAddr) {
    if let Ok(mut cache) = DNS_CACHE.lock() {
        cache
            .get_or_insert_with(HashMap::new)
            .insert(host.to_string(), (ip, Instant::now()));
    }
}

/// First A record in a DNS response, if any.
fn first_a_record(msg: &Message) -> Option<IpAddr> {
    msg.answers.iter().find_map(|record| match &record.data {
        RData::A(a) => Some(IpAddr::V4(a.0)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use hickory_net::proto::op::{Message, Query};
    use hickory_net::proto::rr::{rdata, Name, RData, Record, RecordType};

    use super::*;

    #[test]
    fn first_a_record_skips_cname_and_picks_a() {
        let name = Name::from_str("example.com.").unwrap();
        let mut msg = Message::query().into_response();
        msg.add_query(Query::query(name.clone(), RecordType::A));
        msg.add_answer(Record::from_rdata(
            name.clone(),
            300,
            RData::CNAME(rdata::CNAME(Name::from_str("alias.example.com.").unwrap())),
        ));
        msg.add_answer(Record::from_rdata(
            name,
            300,
            RData::A(rdata::A(Ipv4Addr::new(93, 184, 216, 34))),
        ));
        assert_eq!(
            first_a_record(&msg),
            Some(IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34)))
        );
    }

    #[test]
    fn first_a_record_none_when_no_a_answer() {
        let msg = Message::query();
        assert_eq!(first_a_record(&msg), None);
    }

    /// A read waiting for data ends when the tunnel is discarded.
    #[tokio::test]
    async fn a_stream_fails_with_its_tunnel() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let usage = Usage::new();
        let (mut server, client) = tokio::io::duplex(64);
        let mut stream = NymStream::new(client, usage.clone());
        server.write_all(b"ok").await.unwrap();
        let mut buf = [0u8; 2];
        stream.read_exact(&mut buf).await.unwrap();
        stream.write_all(b"ok").await.unwrap();

        let read = tokio::spawn(async move {
            let first = stream.read(&mut buf).await.map_err(|e| e.kind());
            let second = stream.read(&mut buf).await.map_err(|e| e.kind());
            let write = stream.write(b"no").await.map_err(|e| e.kind());
            (first, second, write)
        });
        tokio::task::yield_now().await;
        usage.closed.cancel();
        let failed = Err(std::io::ErrorKind::ConnectionAborted);
        let read = tokio::time::timeout(Duration::from_secs(5), read).await;
        assert_eq!(read.unwrap().unwrap(), (failed, failed, failed));
    }

    #[test]
    fn a_tunnel_is_unused_without_streams_for_a_while() {
        let usage = Usage::new();
        assert!(!usage.is_unused(), "just opened");
        let long_ago = Instant::now().checked_sub(UNUSED_LIMIT).unwrap();
        *usage.last_used.lock().unwrap() = long_ago;
        assert!(usage.is_unused());

        let stream = NymStream::new((), usage.clone());
        assert!(usage.has_streams() && !usage.is_unused(), "a silent stream");
        drop(stream);
        assert!(!usage.has_streams() && !usage.is_unused(), "just closed");
    }

    #[test]
    fn dns_cache_round_trip_and_expiry_check() {
        let ip = IpAddr::V4(Ipv4Addr::new(1, 2, 3, 4));
        dns_cache_put("cache-test.example", ip);
        assert_eq!(dns_cache_get("cache-test.example"), Some(ip));
        assert_eq!(dns_cache_get("cache-miss.example"), None);
    }
}

/// Live: the wallet's server connections over the mixnet, alone and sharing
/// the tunnel as height, sync and mempool do. Run by hand, each in its own
/// process since the tunnel is a static:
/// `cargo test --lib nym::live_tests::<name> -- --ignored --nocapture`
#[cfg(test)]
mod live_tests {
    use futures::StreamExt;

    use super::*;
    use crate::api::coin::Coin;

    const ZEC_ROCKS: &str = "https://zec.rocks:443";
    const STARDUST: &str = "https://us.zec.stardust.rest:443";
    const ROUNDS: usize = 3;
    /// What works takes about 10 s.
    const LIMIT: Duration = Duration::from_secs(35);

    fn coin(server: &str) -> Coin {
        // The app installs it at startup (api::init).
        let _ = rustls::crypto::ring::default_provider().install_default();
        Coin::new(None)
            .set_transport(2)
            .and_then(|c| c.set_lwd(0, server.to_owned()))
            .unwrap()
    }

    /// Drop the tunnel, so that the next connection gets another exit gateway,
    /// and open a new one.
    async fn fresh_tunnel() -> Result<Arc<Shared>> {
        let old = TUNNEL.lock().await.clone();
        if let Some(old) = old {
            discard(&old).await;
        }
        get_tunnel().await
    }

    async fn is_current(shared: &Arc<Shared>) -> bool {
        TUNNEL.lock().await.as_ref().is_some_and(|s| Arc::ptr_eq(s, shared))
    }

    async fn timed<T>(name: &str, task: impl std::future::Future<Output = Result<T>>) -> bool {
        let start = Instant::now();
        let result = tokio::time::timeout(LIMIT, task)
            .await
            .unwrap_or_else(|_| Err(anyhow::anyhow!("no answer")));
        let outcome = match &result {
            Ok(_) => "ok".to_owned(),
            Err(e) => format!("FAILED {e:#}"),
        };
        eprintln!("{name}: {:.1}s {outcome}", start.elapsed().as_secs_f32());
        result.is_ok()
    }

    async fn height(coin: &Coin) -> Result<u32> {
        coin.client().await?.latest_height().await
    }

    async fn blocks(coin: &Coin) -> Result<()> {
        let mut client = coin.client().await?;
        let mut blocks = client
            .block_range(&coin.network(), 3_000_000, 3_000_100)
            .await?;
        let mut count = 0;
        while let Some(block) = blocks.next().await {
            block?;
            count += 1;
        }
        anyhow::ensure!(count == 101, "{count} blocks of 101");
        Ok(())
    }

    /// Opening the stream is what the listener needs; it is silent without a
    /// transaction.
    async fn mempool(coin: &Coin) -> Result<()> {
        coin.client().await?.mempool_stream(&coin.network()).await?;
        Ok(())
    }

    async fn blocks_alone(server: &str) {
        let coin = coin(server);
        let mut passed = 0;
        for round in 0..ROUNDS {
            if fresh_tunnel().await.is_err() {
                eprintln!("blocks alone {server} #{round}: no tunnel");
                continue;
            }
            passed += timed(&format!("blocks alone {server} #{round}"), blocks(&coin)).await as usize;
        }
        assert_eq!(passed, ROUNDS);
    }

    async fn three_heights(server: &str) {
        let coin = coin(server);
        let mut passed = 0;
        for round in 0..ROUNDS {
            if fresh_tunnel().await.is_err() {
                eprintln!("three heights {server} #{round}: no tunnel");
                continue;
            }
            let names = [0, 1, 2].map(|i| format!("three heights {server} #{round} {i}"));
            let (a, b, c) = tokio::join!(
                timed(&names[0], height(&coin)),
                timed(&names[1], height(&coin)),
                timed(&names[2], height(&coin)),
            );
            passed += (a && b && c) as usize;
        }
        assert_eq!(passed, ROUNDS);
    }

    async fn alone(server: &str) {
        let coin = coin(server);
        let mut passed = 0;
        for round in 0..ROUNDS {
            if fresh_tunnel().await.is_err() {
                eprintln!("alone {server} #{round}: no tunnel");
                continue;
            }
            passed += timed(&format!("alone {server} #{round}"), height(&coin)).await as usize;
        }
        assert_eq!(passed, ROUNDS);
    }

    async fn together(server: &str) {
        let coin = coin(server);
        let mut passed = 0;
        for round in 0..ROUNDS {
            let Ok(gen) = fresh_tunnel().await else {
                eprintln!("together {server} #{round}: no tunnel");
                continue;
            };
            let name = |what: &str| format!("together {server} #{round} {what}");
            let names = [name("height"), name("blocks"), name("mempool")];
            let (a, b, c) = tokio::join!(
                timed(&names[0], height(&coin)),
                timed(&names[1], blocks(&coin)),
                timed(&names[2], mempool(&coin)),
            );
            eprintln!("{} {}", name("tunnel kept:"), is_current(&gen).await);
            passed += (a && b && c) as usize;
        }
        assert_eq!(passed, ROUNDS);
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn alone_zec_rocks() {
        alone(ZEC_ROCKS).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn alone_stardust() {
        alone(STARDUST).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn together_zec_rocks() {
        together(ZEC_ROCKS).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn together_stardust() {
        together(STARDUST).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn blocks_alone_zec_rocks() {
        blocks_alone(ZEC_ROCKS).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn blocks_alone_stardust() {
        blocks_alone(STARDUST).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn three_heights_zec_rocks() {
        three_heights(ZEC_ROCKS).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn three_heights_stardust() {
        three_heights(STARDUST).await;
    }

    /// What a tunnel goes through between two single heights.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Use {
        /// Height, blocks and mempool at once.
        Together,
        /// The same, one after another.
        InTurn,
        /// Nothing, for about as long as `InTurn` takes.
        Idle,
    }

    /// What makes a tunnel fail: on each one, which can be bad by itself, a
    /// height, then `middle`, then a height again. A tunnel that fails the
    /// first says nothing.
    async fn same_tunnel(server: &str, middle: Use) {
        let coin = coin(server);
        let (mut good, mut used, mut kept) = (0, 0, 0);
        for round in 0..4 {
            let Ok(gen) = fresh_tunnel().await else {
                eprintln!("{middle:?} {server} #{round}: no tunnel");
                continue;
            };
            let opened = Instant::now();
            let name = |what: &str| format!("{middle:?} {server} #{round} {what}");
            if !timed(&name("1 height"), height(&coin)).await {
                continue;
            }
            good += 1;
            let names = [name("2 height"), name("2 blocks"), name("2 mempool")];
            let ok = match middle {
                Use::Together => {
                    let (a, b, c) = tokio::join!(
                        timed(&names[0], height(&coin)),
                        timed(&names[1], blocks(&coin)),
                        timed(&names[2], mempool(&coin)),
                    );
                    a && b && c
                }
                Use::InTurn => {
                    timed(&names[0], height(&coin)).await
                        && timed(&names[1], blocks(&coin)).await
                        && timed(&names[2], mempool(&coin)).await
                }
                Use::Idle => {
                    tokio::time::sleep(Duration::from_secs(25)).await;
                    true
                }
            };
            used += ok as usize;
            // A tunnel replaced meanwhile would make the last height pass.
            let same = is_current(&gen).await;
            let after = same && timed(&name("3 height"), height(&coin)).await;
            kept += (ok && after) as usize;
            eprintln!(
                "{} {same}, {:.0}s old",
                name("tunnel kept:"),
                opened.elapsed().as_secs_f32()
            );
        }
        eprintln!("SUMMARY {middle:?} {server}: {good} good, {used} good after step 2, {kept} after step 3");
        assert!(good > 0, "no tunnel to test with");
        assert_eq!(kept, good);
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn same_tunnel_together_zec_rocks() {
        same_tunnel(ZEC_ROCKS, Use::Together).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn same_tunnel_together_stardust() {
        same_tunnel(STARDUST, Use::Together).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn same_tunnel_in_turn_zec_rocks() {
        same_tunnel(ZEC_ROCKS, Use::InTurn).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn same_tunnel_in_turn_stardust() {
        same_tunnel(STARDUST, Use::InTurn).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn same_tunnel_idle_zec_rocks() {
        same_tunnel(ZEC_ROCKS, Use::Idle).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn same_tunnel_idle_stardust() {
        same_tunnel(STARDUST, Use::Idle).await;
    }

    /// What a tunnel's client sees as it stops working: heights one after
    /// another until one gets no answer, with the client's log. Whether
    /// messages still arrive then tells a stuck client from a silent gateway.
    async fn until_it_dies(server: &str) {
        // RUST_LOG picks what is logged.
        let _ = tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .with_writer(std::io::stderr)
            .with_ansi(false)
            .try_init();
        let coin = coin(server);
        for tunnel in 0..ROUNDS {
            tracing::info!("TUNNEL {tunnel} {server}");
            if let Err(e) = fresh_tunnel().await {
                tracing::info!("TUNNEL {tunnel} did not open: {e:#}");
                continue;
            }
            for request in 0..20 {
                tracing::info!("REQUEST {request}");
                let answer = tokio::time::timeout(LIMIT, height(&coin)).await;
                match answer {
                    Ok(Ok(height)) => tracing::info!("ANSWER {request} {height}"),
                    Ok(Err(e)) => {
                        tracing::info!("DEAD {request} {e:#}");
                        break;
                    }
                    Err(_) => {
                        tracing::info!("DEAD {request} no answer");
                        break;
                    }
                }
            }
        }
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn until_it_dies_zec_rocks() {
        until_it_dies(ZEC_ROCKS).await;
    }

    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn until_it_dies_stardust() {
        until_it_dies(STARDUST).await;
    }

    /// A stream without traffic keeps its tunnel past the 60 s after which the
    /// exit gateway drops a silent client; without a stream it is closed.
    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn an_idle_tunnel_is_kept_while_used() {
        let coin = coin(STARDUST);
        let tunnel = fresh_tunnel().await.unwrap();
        let stream = nym_connect("us.zec.stardust.rest", 443).await.unwrap();
        tokio::time::sleep(Duration::from_secs(100)).await;
        assert!(is_current(&tunnel).await, "discarded while used");
        assert!(timed("height after 100 s idle", height(&coin)).await);
        assert!(is_current(&tunnel).await);

        drop(stream);
        tokio::time::sleep(UNUSED_LIMIT + 2 * KEEPALIVE_INTERVAL).await;
        assert!(!is_current(&tunnel).await, "still open");
    }

    /// A download goes on when another connection times out: here one to an
    /// address where nothing answers (TEST-NET-1).
    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn a_download_survives_the_timeout_of_another_connection() {
        let coin = coin(STARDUST);
        let mut download = None;
        for _ in 0..ROUNDS {
            let gen = fresh_tunnel().await.unwrap();
            let start = async {
                let mut client = coin.client().await?;
                let mut blocks = client
                    .block_range(&coin.network(), 3_000_000, 3_500_000)
                    .await?;
                blocks.next().await.context("no block")??;
                Ok::<_, anyhow::Error>((client, blocks))
            };
            match tokio::time::timeout(LIMIT, start).await {
                Ok(Ok((client, blocks))) => {
                    download = Some((gen, client, blocks));
                    break;
                }
                Ok(Err(e)) => eprintln!("download did not start: {e:#}"),
                Err(_) => eprintln!("download did not start: no answer"),
            }
        }
        let (gen, _client, mut blocks) = download.expect("no download to test with");

        let mut failing = tokio::spawn(nym_connect("192.0.2.1", 443));
        let (mut before, mut after) = (0, 0);
        let mut failed_at: Option<Instant> = None;
        loop {
            let deadline = failed_at.map_or(LIMIT, |at| {
                Duration::from_secs(30).saturating_sub(at.elapsed())
            });
            tokio::select! {
                result = &mut failing, if failed_at.is_none() => {
                    assert!(result.unwrap().is_err());
                    eprintln!("the other connection timed out after {before} blocks; tunnel kept: {}", is_current(&gen).await);
                    failed_at = Some(Instant::now());
                }
                block = blocks.next() => match block {
                    Some(Ok(_)) if failed_at.is_some() => after += 1,
                    Some(Ok(_)) => before += 1,
                    other => {
                        eprintln!("the download ended: {:?}", other.map(|r| r.map(|_| ())));
                        break;
                    }
                },
                _ = tokio::time::sleep(deadline) => break,
            }
        }
        eprintln!("blocks before: {before}, in the 30s after: {after}");
        assert!(before > 0, "the download had stopped by itself");
        // Some were already on their way.
        assert!(after > before / 10, "the download stopped with the other connection");
    }
}
