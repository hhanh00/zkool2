use crate::api::coin::Coin;
use crate::with_context;
use anyhow::Result;

#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

#[cfg_attr(feature = "flutter", frb)]
pub async fn fill_missing_tx_prices(
    api: String,
    currency: String,
    account: u32,
    c: &Coin,
) -> Result<u32> {
    with_context("Cannot fill in the transaction prices", async {
        let mut connection = c.get_connection().await?;
        let route = c.route(std::time::Duration::from_secs(15))?;
        crate::budget::fill_missing_tx_prices(&mut connection, account, &currency, &api, &route).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn update_historical_prices(
    currency: String,
    exchange_rate: f64,
    c: &Coin,
) -> Result<()> {
    with_context("Cannot update the historical prices", async {
        let mut connection = c.get_connection().await?;
        crate::budget::update_historical_prices(&mut connection, &currency, exchange_rate).await?;
        Ok(())
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn set_user_memo(
    txid: Vec<u8>,
    memo: Option<String>,
    account: u32,
    c: &Coin,
) -> Result<()> {
    with_context("Cannot save the memo", async {
        c.driver()?
            .apply(
                c,
                crate::sync::driver::Apply::UserMemo {
                    account,
                    txid,
                    memo,
                },
            )
            .await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn set_tx_category(id: u32, category: Option<u32>, c: &Coin) -> Result<()> {
    with_context("Cannot set the category", async {
        let mut connection = c.get_connection().await?;
        crate::sync::chain_log::set_transaction_category(&mut connection, id, category).await?;
        Ok(())
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn set_tx_price(id: u32, price: Option<f64>, c: &Coin) -> Result<()> {
    with_context("Cannot set the price", async {
        let mut connection = c.get_connection().await?;
        crate::sync::chain_log::set_transaction_price(&mut connection, id, price).await?;
        Ok(())
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn fetch_category_amounts(
    from: Option<u32>,
    to: Option<u32>,
    account: u32,
    c: &Coin,
) -> Result<Vec<(String, f64, bool)>> {
    with_context("Cannot compute the amounts by category", async {
        let mut connection = c.get_connection().await?;
        crate::budget::fetch_category_amounts(&mut connection, account, from, to).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn fetch_amounts(
    from: Option<u32>,
    to: Option<u32>,
    category: u32,
    account: u32,
    c: &Coin,
) -> Result<Vec<(u32, f64)>> {
    with_context("Cannot compute the amounts", async {
        let mut connection = c.get_connection().await?;
        crate::budget::fetch_amounts(&mut connection, account, from, to, category).await
    })
    .await
}
