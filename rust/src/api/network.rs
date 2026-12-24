use anyhow::{anyhow, Context as _, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

use crate::api::coin::Coin;
use crate::net::http;
use crate::with_context;
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

#[cfg_attr(feature = "flutter", frb)]
pub async fn init_datadir(directory: &str) -> Result<()> {
    crate::api::coin::init_datadir(directory).await
}

/// Whether a transaction built at `height` may use Ironwood (NU6.3): it is
/// built for the block after. Without a height, whether the network
/// schedules Ironwood at all.
#[cfg_attr(feature = "flutter", frb)]
pub async fn is_ironwood_active(height: Option<u32>, c: &Coin) -> bool {
    use crate::pay::plan::{is_ironwood_active, upgrade_check_height};
    is_ironwood_active(&c.network(), upgrade_check_height(height))
}

/// Whether Sapling no longer takes funds from other pools (ZIP 219, from NU8)
/// for a transaction built at `height`. Without a height, whether the
/// network schedules NU8 at all.
#[cfg_attr(feature = "flutter", frb)]
pub async fn is_sapling_closed(height: Option<u32>, c: &Coin) -> bool {
    use crate::pay::plan::{is_sapling_closed, upgrade_check_height};
    is_sapling_closed(&c.network(), upgrade_check_height(height))
}

pub async fn get_current_height(c: &Coin) -> Result<u32> {
    with_context("Cannot get the current block height", async {
        let mut client = c.client().await?;
        let height = client.latest_height().await?;
        Ok(height as u32)
    })
    .await
}

/// The CoinGecko API base for this wallet; see [`crate::budget::coingecko_url`].
async fn coingecko_url(c: &Coin) -> Result<String> {
    let mut connection = c.get_connection().await?;
    crate::budget::coingecko_url(&mut connection).await
}

pub async fn get_coingecko_price(api: &str, currency: &str, c: &Coin) -> Result<f64> {
    with_context("Cannot get the price", async {
        let base = coingecko_url(c).await?;
        let route = c.route(Duration::from_secs(15))?;
        let rep = http::http_get(
            &route,
            &[&format!(
                "{base}/api/v3/simple/price?ids=zcash&vs_currencies={currency}&x_cg_demo_api_key={api}"
            )],
            http::RetryPolicy::default(),
        )
        .await?
        .json::<Value>()?;
        let price = rep["zcash"][currency]
            .as_f64()
            .ok_or(anyhow!("Price not found for currency: {currency}"))?;
        Ok(price)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_supported_vs_currencies(api: &str, c: &Coin) -> Result<Vec<String>> {
    with_context("Cannot list the currencies", async {
        let base = coingecko_url(c).await?;
        let route = c.route(Duration::from_secs(15))?;
        let rep = http::http_get(
            &route,
            &[&format!(
                "{base}/api/v3/simple/supported_vs_currencies?x_cg_demo_api_key={api}"
            )],
            http::RetryPolicy::default(),
        )
        .await?
        .json::<Vec<String>>()?;
        Ok(rep)
    })
    .await
}

/// Returns the ZEC price in both `from_currency` and `to_currency`.
/// The exchange rate from `from_currency` to `to_currency` can be computed as
/// `to_price / from_price`.
#[cfg_attr(feature = "flutter", frb)]
pub async fn get_exchange_rate(
    api: &str,
    from_currency: &str,
    to_currency: &str,
    c: &Coin,
) -> Result<ExchangeRate> {
    with_context("Cannot get the exchange rate", async {
        let base = coingecko_url(c).await?;
        let route = c.route(Duration::from_secs(15))?;
        let rep = http::http_get(
            &route,
            &[&format!(
                "{base}/api/v3/simple/price?ids=zcash&vs_currencies={from_currency},{to_currency}&x_cg_demo_api_key={api}"
            )],
            http::RetryPolicy::default(),
        )
        .await?
        .json::<Value>()?;
        let from_price = rep["zcash"][from_currency]
            .as_f64()
            .ok_or(anyhow!("Price not found for currency: {from_currency}"))?;
        let to_price = rep["zcash"][to_currency]
            .as_f64()
            .ok_or(anyhow!("Price not found for currency: {to_currency}"))?;
        Ok(ExchangeRate {
            from_price,
            to_price,
            from_currency: from_currency.to_string(),
            to_currency: to_currency.to_string(),
        })
    })
    .await
}

/// The most recent `limit` candles of `interval` for the market chart,
/// oldest first; see [`crate::market`]. `interval` is a Binance kline interval
/// such as `1h`, `4h`, `1d` or `1w`; `limit` is 1..=1500.
#[cfg_attr(feature = "flutter", frb)]
pub async fn fetch_candles(interval: &str, limit: u32, c: &Coin) -> Result<Vec<Candle>> {
    with_context("Cannot fetch the market chart", async {
        let base = {
            let mut connection = c.get_connection().await?;
            crate::market::klines_url(&mut connection).await?
        };
        let route = c.route(Duration::from_secs(15))?;
        crate::market::get_klines(&base, interval, limit, &route).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_network_name(c: &Coin) -> String {
    c.get_name().to_string()
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn query_lwd_list(c: &Coin) -> Result<Vec<LWDInfo>> {
    crate::net::lwd::query_lwd_list(c.coin, &c.route(Duration::from_secs(15))?).await.context("Cannot list the servers")
}

/// True when `url` is a mixnet-native server address
/// (`nym://<identity>.<encryption>@<gateway>`).
#[cfg(feature = "nym")]
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn is_valid_nym_url(url: String) -> bool {
    crate::net::nym_service::parse_nym_url(&url).is_some()
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExchangeRate {
    pub from_price: f64,
    pub to_price: f64,
    pub from_currency: String,
    pub to_currency: String,
}

/// One kline of the market chart. `time` is the open time in seconds since
/// the epoch; prices are in the quote currency (USDC); `volume` is in ZEC.
#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candle {
    pub time: u32,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LWDInfo {
    pub url: String,
    pub is_tor: bool,
    pub height: u32,
    pub status: String,
    pub uptime: u32,
    pub version: String,
    pub ping: u32,
}
