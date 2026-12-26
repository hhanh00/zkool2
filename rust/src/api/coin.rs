use std::path::Path;
use std::sync::{Arc, OnceLock};

use anyhow::Result;
use arti_client::config::TorClientConfigBuilder;
use arti_client::TorClient;
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;
use hyper_util::rt::TokioIo;
use sqlx::pool::PoolConnection;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Sqlite, SqlitePool};
use tokio::sync::{Mutex, OnceCell};
use tonic::transport::{Channel, ClientTlsConfig, Endpoint, Uri};

use crate::net::idle::IdleTimeout;
use tor_rtcompat::PreferredRuntime;
use tower::service_fn;
use zcash_protocol::consensus::{BlockHeight, NetworkUpgrade};
use zcash_protocol::local_consensus::LocalNetwork;

use crate::details::DetailsState;
use crate::db::{backfill_diversifier_index, create_schema, migrate_sapling_addresses};
use crate::lwd::compact_tx_streamer_client::CompactTxStreamerClient;
use crate::net::zebra::ZebraClient;
use crate::sync::driver::SyncDriver;
use crate::sync::session::SyncSession;
use crate::{Client, IntoAnyhow};
use crate::with_context;

/// Wallet handle: which network, which database, and how to reach the
/// server. Immutable; a settings change builds a new handle through the
/// `set_*` methods and the caller replaces the one it holds. Opaque to Dart.
///
/// The handle deliberately carries no selected account: every account-scoped
/// operation takes the account explicitly.
#[cfg_attr(feature = "flutter", frb(opaque))]
#[derive(Clone)]
pub struct Coin {
    pub(crate) coin: u8,
    pub(crate) db_filepath: String,
    pub(crate) pool: Option<SqlitePool>,
    /// One sync at a time for this database; shared by every clone of the
    /// handle that serves it.
    pub(crate) sync: Arc<SyncSession>,
    /// The task every write of the chain log outside a sync goes through;
    /// shared like `sync`. None until a database is open.
    pub(crate) driver: Option<SyncDriver>,
    /// The state of the detail passes; shared like `sync`.
    pub(crate) details: Arc<DetailsState>,
    pub(crate) url: String,
    pub(crate) server_type: u8,
    /// Transport: 0 = direct, 1 = Tor (arti), 2 = Nym mixnet,
    /// 3 = external proxy (uses `proxy`). None until the caller has applied
    /// the wallet's choice: nothing connects before that, so that no request
    /// goes out directly from a wallet set to a private transport (#1785).
    pub(crate) transport: Option<u8>,
    /// Offline mode: nothing connects, whatever the transport.
    pub(crate) offline: bool,
    /// Optional external proxy URL: socks5://, socks5h://, http://, https://.
    /// Empty string means a direct connection.
    pub(crate) proxy: String,
}

impl Coin {
    /// Open the wallet at `db_filepath`. The wallet's network is the one
    /// stored in it; this handle's coin only names the network of a wallet
    /// being created, and 0 is no hint at all: the file name decides. A
    /// caller that chose a network creates the wallet through
    /// `crate::api::db::create_db` first, where the choice always wins.
    pub async fn open_database(
        &self,
        db_filepath: String,
        password: Option<String>,
    ) -> Result<Coin> {
        with_context("Cannot open the wallet", async {
            let hint_coin = if self.coin != 0 {
                Some(self.coin)
            } else {
                None
            };
            let pool = try_open(&db_filepath, &password, hint_coin).await?;

            let mut connection = pool.acquire().await?;

            // Written by `try_open` when it was missing, so always there.
            let coin = crate::db::get_prop(&mut connection, "coin")
                .await?
                .ok_or_else(|| anyhow::anyhow!("the wallet has no network"))?
                .parse::<u8>()?;
            // The migrations encode addresses: for the wallet's network, not
            // the caller's, which is the previous wallet's after a switch.
            let network = Self {
                coin,
                ..self.clone()
            }
            .network();

            migrate_sapling_addresses(&network, &mut connection).await?;
            backfill_diversifier_index(&mut connection).await?;
            crate::account::clear_unusable_use_internal(&mut connection).await?;
            crate::account::backfill_transparent_change_addresses(&network, &mut connection).await?;
            crate::transparent_keys::backfill_pq_addresses(&network, &mut connection).await?;

            // The voting pages report a voting store that does not open, and
            // it is not a reason to keep the wallet closed (#1795).
            if let Err(e) = crate::voting::store::encrypt_plain(&mut connection, Path::new(&db_filepath)).await {
                tracing::warn!("Cannot encrypt the voting data: {e:#}");
            }

            drop(connection);
            Ok(Coin {
                coin,
                db_filepath,
                pool: Some(pool),
                sync: Arc::new(SyncSession::new()),
                driver: Some(SyncDriver::start()),
                details: Default::default(),
                ..self.clone()
            })
        })
        .await
    }

    /// The sync driver, for a write of the chain log outside a sync.
    pub(crate) fn driver(&self) -> Result<&SyncDriver> {
        self.driver
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("no wallet is open"))
    }

    /// Network id: 0 mainnet, 1 testnet, 2 regtest, 3 ZSA regtest.
    #[cfg_attr(feature = "flutter", frb(sync, getter))]
    pub fn coin(&self) -> u8 {
        self.coin
    }

    pub fn get_name(&self) -> &'static str {
        match self.coin {
            0 => "mainnet",
            1 => "testnet",
            2 => "regnet",
            3 => "zsa",
            _ => unimplemented!(),
        }
    }

    pub(crate) fn network(&self) -> Network {
        network_for_coin(self.coin)
    }
}

/// The network parameters of network id `coin`: 0 mainnet, 1 testnet,
/// 2 regtest, 3 ZSA regtest.
pub(crate) fn network_for_coin(coin: u8) -> Network {
    {
        match coin {
            0 => Network::Main,
            1 => Network::Test,
            2 => Network::Regtest(
                LocalNetwork::new(&[
                    (NetworkUpgrade::Nu6_2, BlockHeight::from_u32(1)),
                    (NetworkUpgrade::Nu6_3, BlockHeight::from_u32(250)),
                    (NetworkUpgrade::Nu7, BlockHeight::from_u32(300)),
                    (NetworkUpgrade::Nu8, BlockHeight::from_u32(350)),
                ])
                .expect("the heights are in activation order"),
            ),
            3 => {
                // Deployed ZSA regtest uses its own branch ID, not official NU7.
                // Orchard protocol V2 with cross-address transfers enabled.
                Network::ZsaRegtest(
                    LocalNetwork::new(&[
                        (NetworkUpgrade::Nu6_2, BlockHeight::from_u32(1)),
                        (NetworkUpgrade::Zsa, BlockHeight::from_u32(1)),
                    ])
                    .expect("the heights are in activation order"),
                )
            }
            _ => Network::Main,
        }
    }
}

impl Coin {
    pub(crate) fn get_pool(&self) -> Result<SqlitePool> {
        self.pool
            .clone()
            .ok_or_else(|| anyhow::anyhow!("Database not opened"))
    }

    /// Closes this handle's database pool when it serves `db_filepath`, so
    /// the file can be deleted, renamed or re-keyed. Every clone of the
    /// handle shares the pool, so they all see it closed.
    pub(crate) async fn close_pool_for(&self, db_filepath: &str) {
        if self.db_filepath == db_filepath {
            if let Some(pool) = &self.pool {
                pool.close().await;
            }
        }
    }

    pub(crate) async fn get_connection(&self) -> Result<PoolConnection<Sqlite>> {
        let pool = self.get_pool()?;
        let start = std::time::Instant::now();
        let result = pool.acquire().await.anyhow();
        let elapsed = start.elapsed();
        if elapsed > std::time::Duration::from_secs(2) {
            tracing::warn!(
                "slow pool acquire took {:?} (size={}, idle={})",
                elapsed,
                pool.size(),
                pool.num_idle()
            );
        }
        result
    }

    #[cfg_attr(feature = "flutter", frb(sync))]
    pub fn set_transport(&self, transport: u8) -> Result<Coin> {
        Ok(Coin {
            transport: Some(transport),
            ..self.clone()
        })
    }

    /// Offline mode: every connection of this handle is refused.
    #[cfg_attr(feature = "flutter", frb(sync))]
    pub fn set_offline(&self, offline: bool) -> Result<Coin> {
        Ok(Coin {
            offline,
            ..self.clone()
        })
    }

    #[cfg_attr(feature = "flutter", frb(sync))]
    pub fn set_lwd(&self, server_type: u8, url: String) -> Result<Self> {
        Ok(Coin {
            url,
            server_type,
            ..self.clone()
        })
    }

    #[cfg_attr(feature = "flutter", frb(sync))]
    pub fn set_proxy(&self, proxy: String) -> Result<Self> {
        Ok(Coin {
            proxy,
            ..self.clone()
        })
    }

    /// True when traffic to the server goes through the Nym mixnet, either
    /// via a mixnet-native nym:// endpoint or the Nym transport. Always
    /// false when this build has no `nym` feature.
    pub(crate) fn is_mixnet(&self) -> bool {
        cfg_if::cfg_if! {
            if #[cfg(feature = "nym")] {
                crate::net::nym_service::parse_nym_url(&self.url).is_some()
                    || self.transport == Some(2)
            } else {
                false
            }
        }
    }

    /// A client for any caller but the sync. A lightwalletd call fails after
    /// [`DEFAULT_IDLE`](crate::net::idle::DEFAULT_IDLE) without data from the
    /// server.
    pub(crate) async fn client(&self) -> Result<Client> {
        self.client_idle(crate::net::idle::DEFAULT_IDLE).await
    }

    /// A client for the sync, whose lightwalletd calls give up on a silent
    /// server sooner than other callers' do, so a stalled sync fails and the
    /// next one starts on a fresh connection (#1654).
    pub(crate) async fn sync_client(&self) -> Result<Client> {
        let window = if self.transport == Some(0) && !self.is_mixnet() {
            crate::net::idle::SYNC_IDLE
        } else {
            crate::net::idle::SYNC_IDLE_SLOW
        };
        self.client_idle(window).await
    }

    /// The transport the wallet's owner chose; an error offline, and until it
    /// is applied, for a server it can't reach, and for a proxy without an
    /// address. Every connection, to the server or over HTTP, asks for it first.
    fn transport(&self) -> Result<u8> {
        if self.offline {
            anyhow::bail!("offline mode is on");
        }
        let transport = self
            .transport
            .ok_or_else(|| anyhow::anyhow!("the wallet's connection is not set up yet"))?;
        check_server_transport(&self.url, transport)?;
        // Refused rather than sent directly.
        if transport == 3 && self.proxy.is_empty() {
            anyhow::bail!("External proxy is not configured");
        }
        Ok(transport)
    }

    async fn client_idle(&self, idle: std::time::Duration) -> Result<Client> {
        let transport = self.transport()?;
        #[cfg(feature = "nym")]
        {
            // Mixnet-native endpoint (nym:// URL, a nym-rpc service), only
            // over Nym: `transport` refused any other.
            if let Some(recipient) = crate::net::nym_service::parse_nym_url(&self.url) {
                if self.server_type != 0 {
                    anyhow::bail!("Nym service addresses only support lightwalletd (gRPC) servers");
                }
                let channel = crate::net::nym_service::grpc_channel(recipient).await?;
                let client = CompactTxStreamerClient::new(IdleTimeout::new(channel, idle));
                return Ok(Box::new(client) as Client);
            }
        }
        #[cfg(not(feature = "nym"))]
        if self.url.starts_with("nym://") {
            anyhow::bail!("Nym mixnet support is not enabled in this build");
        }

        match self.server_type {
            // lightwalletd (gRPC): transport chosen explicitly by the enum.
            0 => {
                let channel = match transport {
                    1 => connect_over_tor(&self.url).await?,
                    #[cfg(feature = "nym")]
                    2 => connect_over_nym(&self.url).await?,
                    #[cfg(not(feature = "nym"))]
                    2 => anyhow::bail!("Nym transport is not enabled in this build"),
                    3 => connect_over_proxy(&self.url, &self.proxy).await?,
                    0 => lwd_endpoint(&self.url, false)?.connect().await?,
                    other => anyhow::bail!("unsupported transport {other}"),
                };
                let client = crate::net::lwd::LwdClient::new(CompactTxStreamerClient::new(
                    IdleTimeout::new(channel, idle),
                ));
                Ok(Box::new(client) as Client)
            }

            1 => {
                let client =
                    ZebraClient::new(&self.network(), &self.url, transport, &self.proxy)?;
                Ok(Box::new(client) as Client)
            }

            _ => unreachable!(),
        }
    }
}

/// Refuses a server that `transport` can't reach, instead of using another
/// one: an onion service needs Tor, its own or behind the proxy, and would
/// have its name looked up in the public DNS otherwise; a `nym://` one needs
/// Nym.
fn check_server_transport(url: &str, transport: u8) -> Result<()> {
    let url = url.trim();
    if url.to_ascii_lowercase().starts_with("nym://") {
        #[cfg(feature = "nym")]
        if crate::net::nym_service::parse_nym_url(url).is_none() {
            anyhow::bail!("the server is not a valid Nym address");
        }
        if transport != 2 {
            anyhow::bail!("the server's address only works through Nym");
        }
        return Ok(());
    }
    let onion = url.parse::<Uri>().is_ok_and(|uri| {
        uri.host()
            .is_some_and(|host| host.trim_end_matches('.').to_ascii_lowercase().ends_with(".onion"))
    });
    if onion && !matches!(transport, 1 | 3) {
        anyhow::bail!("the server's address only works through Tor");
    }
    Ok(())
}

pub(crate) async fn try_open(
    db_filepath: &str,
    password: &Option<String>,
    hint_coin: Option<u8>,
) -> Result<SqlitePool> {
    // Create a connection pool
    let options = get_connect_options(db_filepath, password);
    let pool = SqlitePoolOptions::new()
        // Voting proofs hold a connection for minutes at a time while the
        // synchronizer, share tracker, and session reads run concurrently;
        // keep headroom so a long proof cannot starve the pool (sqlx's
        // default 30 s acquire timeout would surface as "pool timed out").
        .max_connections(10)
        .idle_timeout(std::time::Duration::from_secs(30))
        .max_lifetime(std::time::Duration::from_secs(60 * 60))
        .connect_with(options)
        .await?;

    let mut connection = pool.acquire().await?;
    create_schema(&mut connection).await?;

    // The stored network is the wallet's for good. It is set once, when
    // the wallet is new: from the hint, else from the file name. A hint
    // that disagrees later is the caller's, not the wallet's (the app
    // passes the previous wallet's coin when switching databases).
    match crate::db::get_prop(&mut connection, "coin").await? {
        Some(stored) => {
            if let Some(hint) = hint_coin {
                if hint.to_string() != stored {
                    tracing::warn!(
                        "{db_filepath}: opened with coin {hint}, but the wallet is coin {stored}; keeping {stored}"
                    );
                }
            }
        }
        None => {
            let coin_value = if let Some(coin) = hint_coin {
                coin.to_string()
            } else {
                let testnet = db_filepath.contains("testnet");
                let zsa = db_filepath.contains("zsa");
                let regtest = db_filepath.contains("regtest");
                if testnet {
                    "1"
                } else if zsa {
                    "3"
                } else if regtest {
                    "2"
                } else {
                    "0"
                }
                .to_string()
            };
            crate::db::put_prop(&mut connection, "coin", &coin_value).await?;
        }
    }

    Ok(pool)
}

#[cfg(test)]
mod network_label_tests {
    use super::Coin;

    fn temp_db(name: &str) -> String {
        let path = std::env::temp_dir().join(format!("{name}_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path.to_string_lossy().into_owned()
    }

    #[tokio::test]
    async fn the_stored_network_survives_reopening_with_another_hint() {
        let path = temp_db("zkool_label");
        let first = Coin::new(Some(1))
            .open_database(path.clone(), None)
            .await
            .unwrap();
        assert_eq!(first.coin, 1, "a new wallet takes the hint");

        let no_hint = Coin::new(None).open_database(path.clone(), None).await.unwrap();
        assert_eq!(no_hint.coin, 1, "no hint: the stored network, not the file name");

        let other_hint = Coin::new(Some(2)).open_database(path.clone(), None).await.unwrap();
        assert_eq!(other_hint.coin, 1, "a differing hint does not relabel the wallet");
    }

    #[tokio::test]
    async fn a_new_wallet_without_a_hint_is_named_by_its_file() {
        let path = temp_db("zkool_regtest_label");
        let coin = Coin::new(None).open_database(path, None).await.unwrap();
        assert_eq!(coin.coin, 2);
    }
}

async fn build_tor(directory: &str) -> anyhow::Result<TorClient<PreferredRuntime>> {
    let config = TorClientConfigBuilder::from_directories(directory, directory).build()?;
    let tor_client = TorClient::create_bootstrapped(config).await?;
    Ok(tor_client)
}

/// How long to wait for a connection to lightwalletd to open.
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
/// The same over Tor, Nym or a proxy, where opening a circuit or a session
/// comes first.
const SLOW_CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);
/// How often to ping a connection with calls in flight. Stock lightwalletd
/// keeps grpc-go's default policy, which allows a client one ping every 5
/// minutes and none on a connection without calls; a client that pings
/// more often gets `GOAWAY too_many_pings` and loses every call on the
/// connection.
const KEEPALIVE_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5 * 60);
/// How long to wait for the answer to a ping before closing the connection.
const KEEPALIVE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);
/// TCP keepalive on a direct connection.
const TCP_KEEPALIVE: std::time::Duration = std::time::Duration::from_secs(60);

/// The endpoint for a lightwalletd at `url`, with a bounded connect and a
/// keepalive that closes a dead connection (#1654). `slow` is for Tor, Nym
/// and proxies.
fn lwd_endpoint(url: &str, slow: bool) -> anyhow::Result<Endpoint> {
    let mut endpoint = Endpoint::from_shared(url.to_string())?
        .connect_timeout(if slow { SLOW_CONNECT_TIMEOUT } else { CONNECT_TIMEOUT })
        .http2_keep_alive_interval(KEEPALIVE_INTERVAL)
        .keep_alive_timeout(KEEPALIVE_TIMEOUT)
        .keep_alive_while_idle(false)
        .tcp_keepalive(Some(TCP_KEEPALIVE));
    if url.starts_with("https") {
        let tls = ClientTlsConfig::new().with_enabled_roots();
        endpoint = endpoint.tls_config(tls)?;
    }
    Ok(endpoint)
}

async fn connect_over_tor(url: &str) -> anyhow::Result<Channel> {
    let uri = url.parse::<Uri>()?;

    let host = uri
        .host()
        .ok_or_else(|| anyhow::anyhow!("no host"))?
        .to_string();
    let port = uri.port_u16().unwrap_or_else(|| {
        if uri.scheme_str() == Some("https") {
            443
        } else {
            80
        }
    });

    let connector = service_fn(move |_dst| {
        let host = host.clone();
        async move {
            let tor_client = get_tor_client().await.lock().await;

            let stream = tor_client
                .connect((host.as_str(), port))
                .await
                .map_err(std::io::Error::other)?;
            // Convert to a type that implements hyper::rt::Read + Write
            let compat_stream = TokioIo::new(stream);
            Ok::<_, anyhow::Error>(compat_stream)
        }
    });

    Ok(lwd_endpoint(url, true)?
        .connect_with_connector(connector)
        .await?)
}

#[cfg(feature = "nym")]
async fn connect_over_nym(url: &str) -> anyhow::Result<Channel> {
    let uri = url.parse::<Uri>()?;

    let host = uri
        .host()
        .ok_or_else(|| anyhow::anyhow!("no host"))?
        .to_string();
    let port = uri.port_u16().unwrap_or_else(|| {
        if uri.scheme_str() == Some("https") {
            443
        } else {
            80
        }
    });

    let connector = service_fn(move |_dst| {
        let host = host.clone();
        async move {
            // DNS + TCP both go through the mixnet; TLS (with SNI/cert
            // checks against the hostname) runs on top via the endpoint.
            let stream = crate::net::nym::nym_connect(&host, port).await?;
            Ok::<_, anyhow::Error>(TokioIo::new(stream))
        }
    });

    Ok(lwd_endpoint(url, true)?
        .connect_with_connector(connector)
        .await?)
}

/// Build a tonic Channel to `url` whose TCP connection is established through an
/// external proxy. Supports socks5://, socks5h://, http:// and https:// proxies.
async fn connect_over_proxy(url: &str, proxy: &str) -> anyhow::Result<Channel> {
    let uri = url.parse::<Uri>()?;
    let host = uri
        .host()
        .ok_or_else(|| anyhow::anyhow!("no host"))?
        .to_string();
    let port = uri.port_u16().unwrap_or_else(|| {
        if uri.scheme_str() == Some("https") {
            443
        } else {
            80
        }
    });

    let proxy = proxy.to_string();
    let connector = service_fn(move |_dst| {
        let host = host.clone();
        let proxy = proxy.clone();
        async move {
            let stream = open_proxied_stream(&proxy, &host, port).await?;
            let compat_stream = TokioIo::new(stream);
            Ok::<_, anyhow::Error>(compat_stream)
        }
    });

    Ok(lwd_endpoint(url, true)?
        .connect_with_connector(connector)
        .await?)
}

/// Open a TCP stream to (`target_host`, `target_port`) through `proxy`.
/// Returns a tokio stream usable as the transport for a single connection.
/// A stream to the target through the proxy: plain TCP, or TLS to an
/// `https://` proxy (#1561).
pub(crate) type ProxiedStream = Box<dyn ProxiedIo>;

pub(crate) trait ProxiedIo: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin {}
impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin> ProxiedIo for T {}

pub(crate) async fn open_proxied_stream(
    proxy: &str,
    target_host: &str,
    target_port: u16,
) -> anyhow::Result<ProxiedStream> {
    let puri = proxy.parse::<Uri>()?;
    let scheme = puri.scheme_str().unwrap_or("").to_lowercase();
    let phost = puri
        .host()
        .ok_or_else(|| anyhow::anyhow!("proxy has no host"))?;
    let pport = puri.port_u16().unwrap_or(match scheme.as_str() {
        "socks5" | "socks5h" => 1080,
        "https" => 443,
        _ => 8080,
    });

    // Extract credentials from the authority (user:pass@host:port).
    // http::Uri::host() already strips the userinfo, so phost/pport are fine;
    // we only need the raw authority string to pull out the userinfo prefix.
    let creds: Option<(String, String)> = puri
        .authority()
        .and_then(|a| a.as_str().rfind('@').map(|at| &a.as_str()[..at]))
        .map(|userinfo| {
            let (u, p) = userinfo.split_once(':').unwrap_or((userinfo, ""));
            (u.to_string(), p.to_string())
        });

    match scheme.as_str() {
        // socks5h => resolve the target hostname *at the proxy* (remote DNS).
        // This is what allows .onion addresses to work and prevents DNS leaks,
        // so it is the recommended scheme for Tor.
        "socks5h" => {
            let stream = match &creds {
                Some((u, p)) => {
                    tokio_socks::tcp::Socks5Stream::connect_with_password(
                        (phost, pport),
                        // Passing a &str target makes tokio-socks send the hostname to
                        // the proxy as a SOCKS5 DOMAINNAME request (proxy-side DNS).
                        (target_host, target_port),
                        u.as_str(),
                        p.as_str(),
                    )
                    .await?
                }
                None => {
                    tokio_socks::tcp::Socks5Stream::connect(
                        (phost, pport),
                        (target_host, target_port),
                    )
                    .await?
                }
            };
            Ok(Box::new(stream.into_inner()))
        }
        // socks5 => resolve the target hostname locally and send the IP to the
        // proxy. We resolve here explicitly so the distinction from socks5h is
        // honoured even though tokio-socks would otherwise defer to the proxy.
        "socks5" => {
            let mut addrs = tokio::net::lookup_host((target_host, target_port)).await?;
            let target_addr = addrs
                .next()
                .ok_or_else(|| anyhow::anyhow!("could not resolve {target_host}"))?;
            let stream = match &creds {
                Some((u, p)) => {
                    tokio_socks::tcp::Socks5Stream::connect_with_password(
                        (phost, pport),
                        target_addr,
                        u.as_str(),
                        p.as_str(),
                    )
                    .await?
                }
                None => {
                    tokio_socks::tcp::Socks5Stream::connect((phost, pport), target_addr).await?
                }
            };
            Ok(Box::new(stream.into_inner()))
        }
        "http" | "https" => {
            http_connect_tunnel(
                phost,
                pport,
                scheme == "https",
                creds.as_ref(),
                target_host,
                target_port,
            )
            .await
        }
        other => anyhow::bail!("unsupported proxy scheme: {other}"),
    }
}

/// Establish an HTTP CONNECT tunnel through an http(s) proxy and return the
/// stream (post-handshake) ready for TLS/HTTP2 to run over. An `https://`
/// proxy is spoken to over TLS, so the CONNECT line and the target host
/// are not in the clear on the hop to the proxy; credentials in the proxy
/// URL go in a Proxy-Authorization header (#1561).
async fn http_connect_tunnel(
    proxy_host: &str,
    proxy_port: u16,
    tls: bool,
    creds: Option<&(String, String)>,
    target_host: &str,
    target_port: u16,
) -> anyhow::Result<ProxiedStream> {
    let tcp = tokio::net::TcpStream::connect((proxy_host, proxy_port)).await?;
    if tls {
        let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        // The provider is named: the dependency graph enables more than one
        // rustls backend, so the default cannot be inferred.
        let config = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
        let server_name = rustls::pki_types::ServerName::try_from(proxy_host.to_string())?;
        let mut stream = tokio_rustls::TlsConnector::from(std::sync::Arc::new(config))
            .connect(server_name, tcp)
            .await
            .map_err(|e| anyhow::anyhow!("TLS handshake with the proxy failed: {e}"))?;
        connect_through(&mut stream, creds, target_host, target_port).await?;
        Ok(Box::new(stream))
    } else {
        let mut stream = tcp;
        connect_through(&mut stream, creds, target_host, target_port).await?;
        Ok(Box::new(stream))
    }
}

/// The CONNECT request to the target over an open proxy connection.
pub(crate) fn connect_request(
    creds: Option<&(String, String)>,
    target_host: &str,
    target_port: u16,
) -> String {
    use base64::Engine as _;
    let auth = creds
        .map(|(u, p)| {
            let token = base64::engine::general_purpose::STANDARD.encode(format!("{u}:{p}"));
            format!("Proxy-Authorization: Basic {token}\r\n")
        })
        .unwrap_or_default();
    format!("CONNECT {target_host}:{target_port} HTTP/1.1\r\nHost: {target_host}:{target_port}\r\n{auth}\r\n")
}

async fn connect_through<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(
    stream: &mut S,
    creds: Option<&(String, String)>,
    target_host: &str,
    target_port: u16,
) -> anyhow::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let req = connect_request(creds, target_host, target_port);
    stream.write_all(req.as_bytes()).await?;
    stream.flush().await?;

    // Read until we have the full status line + headers (terminated by \r\n\r\n).
    let mut buf = Vec::with_capacity(256);
    let mut tmp = [0u8; 256];
    loop {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            anyhow::bail!("proxy closed connection during CONNECT");
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
        if buf.len() > 8192 {
            anyhow::bail!("CONNECT response headers too large");
        }
    }

    let head = String::from_utf8_lossy(&buf);
    let status_line = head.lines().next().unwrap_or("");
    // Expect "HTTP/1.1 200 ..." (any 2xx is acceptable).
    let ok = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse::<u16>().ok())
        .map(|c| (200..300).contains(&c))
        .unwrap_or(false);
    if !ok {
        anyhow::bail!("proxy CONNECT failed: {status_line}");
    }
    Ok(())
}

#[cfg(test)]
mod proxy_tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A local "proxy" that records the request head it receives and
    /// answers `reply`.
    async fn fake_proxy(reply: &'static str) -> (u16, tokio::sync::oneshot::Receiver<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 1024];
            let n = socket.read(&mut buf).await.unwrap();
            let _ = tx.send(String::from_utf8_lossy(&buf[..n]).into_owned());
            socket.write_all(reply.as_bytes()).await.unwrap();
        });
        (port, rx)
    }

    #[tokio::test]
    async fn an_http_proxy_gets_connect_with_the_urls_credentials() {
        let (port, head) = fake_proxy("HTTP/1.1 200 Connection established\r\n\r\n").await;
        let proxy = format!("http://user:s3cret@127.0.0.1:{port}");
        open_proxied_stream(&proxy, "lwd.example", 9067).await.unwrap();
        let head = head.await.unwrap();
        assert!(head.starts_with("CONNECT lwd.example:9067 HTTP/1.1\r\n"), "{head}");
        assert!(head.contains("Proxy-Authorization: Basic dXNlcjpzM2NyZXQ=\r\n"), "{head}");
    }

    #[tokio::test]
    async fn an_https_proxy_is_spoken_to_over_tls() {
        // A listener that does not speak TLS: the handshake fails before
        // any CONNECT line could be written in the clear.
        let (port, head) = fake_proxy("HTTP/1.1 200 Connection established\r\n\r\n").await;
        let proxy = format!("https://127.0.0.1:{port}");
        let err = open_proxied_stream(&proxy, "lwd.example", 9067)
            .await
            .err()
            .expect("a plain-TCP listener cannot pass the TLS handshake")
            .to_string();
        assert!(err.contains("TLS handshake"), "{err}");
        let head = head.await.unwrap_or_default();
        assert!(!head.contains("CONNECT"), "the CONNECT line went out in the clear: {head}");
    }

    #[test]
    fn a_proxy_without_credentials_sends_no_authorization() {
        let req = connect_request(None, "h", 1);
        assert_eq!(req, "CONNECT h:1 HTTP/1.1\r\nHost: h:1\r\n\r\n");
    }
}

impl Coin {
    /// The HTTP route for the selected transport, `timeout` per request.
    /// A `nym://` server is only reached over Nym, so HTTP goes over Nym too
    /// and never leaves directly (#1790).
    pub(crate) fn route(&self, timeout: std::time::Duration) -> Result<crate::net::http::Route> {
        crate::net::http::Route::new(self.http_transport()?, &self.proxy, timeout)
    }

    /// The transport selector HTTP requests use: the server's.
    pub(crate) fn http_transport(&self) -> Result<u8> {
        self.transport()
    }

    #[cfg_attr(feature = "flutter", frb(sync))]
    pub fn new(default_coin: Option<u8>) -> Self {
        Coin {
            coin: default_coin.unwrap_or(0),
            db_filepath: String::new(),
            pool: None,
            sync: Arc::new(SyncSession::new()),
            driver: None,
            details: Default::default(),
            server_type: 0,
            url: String::new(),
            transport: None,
            offline: false,
            proxy: String::new(),
        }
    }
}

fn get_connect_options(db_filepath: &str, password: &Option<String>) -> SqliteConnectOptions {
    let options = SqliteConnectOptions::new()
        .filename(db_filepath)
        .create_if_missing(true);
    let options = match password.as_ref() {
        Some(password) => {
            let escaped_password = format!("'{}'", password.replace('\'', "''"));
            options.pragma("key", escaped_password)
        }
        None => options,
    };
    options
}

pub(crate) use zcash_trees::network::Network;

pub async fn init_datadir(directory: &str) -> Result<()> {
    let _ = DATADIR.set(directory.to_string());

    // Set the Sapling parameters directory relative to the data directory.
    // On mobile platforms (Android, iOS) the HOME env var is not set,
    // which breaks zcash_proofs::default_params_folder().  Doing it
    // unconditionally keeps the path consistent across all platforms.
    {
        let sapling_dir = std::path::PathBuf::from(directory).join(".zcash-params");
        crate::api::sapling::set_sapling_params_dir(sapling_dir);
    }

    Ok(())
}

pub async fn get_tor_client() -> &'static Mutex<TorClient<PreferredRuntime>> {
    let data_dir = {
        let data_dir = DATADIR.get().expect("Data dir should have been set");
        data_dir.clone()
    };
    let tor = TOR
        .get_or_init(|| async {
            let tor_client = build_tor(&data_dir).await.unwrap();
            Mutex::new(tor_client)
        })
        .await;
    tor
}

pub static TOR: OnceCell<Mutex<TorClient<PreferredRuntime>>> = OnceCell::const_new();
pub static DATADIR: OnceLock<String> = OnceLock::new();

#[cfg(test)]
mod route_tests {
    use super::*;
    use crate::net::http::Route;
    use std::time::Duration;

    /// The default mixnet-native server of the server list.
    #[cfg(feature = "nym")]
    const NYM_SERVER: &str = "nym://BbTPrU1gNTsPiieXdC58xkp5QFSHhUUM98BP1Rm2adf9.GKiGLNQB116YszFwbuweeL2GsrfpHpuUzq6JuqFQ8EEE@ZXSDhRTKU5HgMpH8ma78FftvLiKyZ6jWL1e2U7GD7gQ";

    fn route(transport: u8, url: &str) -> Route {
        Coin::new(None)
            .set_transport(transport)
            .unwrap()
            .set_lwd(0, url.to_owned())
            .unwrap()
            .route(Duration::from_secs(1))
            .unwrap()
    }

    #[test]
    fn http_follows_the_transport_with_a_regular_server() {
        assert!(matches!(route(0, "https://zec.rocks"), Route::Direct(_)));
        assert!(matches!(route(1, "https://zec.rocks"), Route::Tor { .. }));
        assert!(matches!(route(2, "https://zec.rocks"), Route::Nym { .. }));
    }

    /// HTTP goes over Nym with a `nym://` server.
    #[cfg(feature = "nym")]
    #[test]
    fn a_nym_server_sends_http_over_nym() {
        assert!(crate::net::nym_service::parse_nym_url(NYM_SERVER).is_some());
        assert!(matches!(route(2, NYM_SERVER), Route::Nym { .. }));
        // Voting, which takes the selector, follows it too.
        let coin = Coin::new(None)
            .set_transport(2)
            .unwrap()
            .set_lwd(0, NYM_SERVER.to_owned())
            .unwrap();
        assert_eq!(coin.http_transport().unwrap(), 2);
    }

    /// An address the transport can't reach is refused, for the server and
    /// for HTTP, rather than reached another way.
    #[tokio::test]
    async fn a_server_the_transport_cannot_reach_is_refused() {
        const TOR: &str = "the server's address only works through Tor";
        const NYM: &str = "the server's address only works through Nym";
        let mut cases = vec![
            ("http://abc.onion:9067", 0, Some(TOR)),
            ("http://ABC.ONION:9067", 0, Some(TOR)),
            ("abc.onion:9067", 0, Some(TOR)),
            ("http://abc.onion:9067", 1, None),
            ("http://abc.onion:9067", 2, Some(TOR)),
            ("http://abc.onion:9067", 3, None),
            ("https://abc.onion.example", 0, None),
            ("", 0, None),
        ];
        #[cfg(feature = "nym")]
        cases.extend([
            (NYM_SERVER, 0, Some(NYM)),
            (NYM_SERVER, 1, Some(NYM)),
            (NYM_SERVER, 2, None),
            (NYM_SERVER, 3, Some(NYM)),
            ("nym://a.b@c", 0, Some("the server is not a valid Nym address")),
        ]);
        for (url, transport, refused) in cases {
            let coin = Coin::new(None)
                .set_lwd(0, url.to_owned())
                .and_then(|c| c.set_transport(transport))
                .and_then(|c| c.set_proxy("socks5h://127.0.0.1:9".to_owned()))
                .unwrap();
            let route = coin.route(Duration::from_secs(1)).err().map(|e| e.to_string());
            assert_eq!(route.as_deref(), refused, "{url} over {transport}");
            if refused.is_some() {
                let client = coin.client().await.err().map(|e| e.to_string());
                assert_eq!(client.as_deref(), refused, "{url} over {transport}");
            }
        }
    }

    /// A wallet just opened connects nowhere until its transport is applied,
    /// nor does one in offline mode, or set to a proxy without an address: not
    /// to the server, not over HTTP (#1785).
    #[tokio::test]
    async fn nothing_connects_without_the_transport_the_user_chose() -> Result<()> {
        // Counts the connections the server gets.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}", listener.local_addr()?);
        let dir = std::env::temp_dir().join(format!("zkool-connect-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("wallet.db").to_string_lossy().into_owned();
        let opened = Coin::new(Some(2)).open_database(path, None).await?;

        let mut servers = vec![(0, url.clone()), (1, url.clone())];
        #[cfg(feature = "nym")]
        servers.push((0, NYM_SERVER.to_owned()));
        for (server_type, server) in servers {
            let unset = opened.set_lwd(server_type, server)?;
            let offline = unset.set_transport(0)?.set_offline(true)?;
            let no_proxy = unset.set_transport(3)?;
            let mut cases = vec![
                (unset, "the wallet's connection is not set up yet"),
                (offline, "offline mode is on"),
            ];
            // A `nym://` server is refused over a proxy before that.
            if !no_proxy.is_mixnet() {
                cases.push((no_proxy, "External proxy is not configured"));
            }
            for (coin, refused) in cases {
                assert_eq!(coin.client().await.err().unwrap().to_string(), refused);
                assert_eq!(coin.sync_client().await.err().unwrap().to_string(), refused);
                let route = coin.route(Duration::from_secs(1));
                assert_eq!(route.err().unwrap().to_string(), refused);
            }
        }
        let quiet = tokio::time::timeout(Duration::from_millis(200), listener.accept()).await;
        assert!(quiet.is_err(), "the server was contacted");

        // Applied, the same wallet reaches the server.
        let coin = opened.set_lwd(0, url)?.set_transport(0)?;
        assert!(coin.route(Duration::from_secs(1)).is_ok());
        let (client, accepted) = tokio::join!(
            tokio::time::timeout(Duration::from_secs(5), coin.client()),
            tokio::time::timeout(Duration::from_secs(5), listener.accept()),
        );
        drop(client);
        accepted??;
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }
}
