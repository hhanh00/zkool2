use crate::api::coin::Coin;
use crate::with_context;
pub use crate::near_intents::{
    SavedSwap, SwapAsset, SwapDetails, SwapQuote, SwapQuoteResponse, SwapRequest, SwapStatus,
    SwapTransaction, SwapType,
};
use anyhow::{ensure, Context, Result};
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

/// The route of every 1Click request: the wallet's, with a 30 s timeout.
/// The proxy transport without a proxy is refused rather than sent directly.
fn route(c: &Coin) -> Result<crate::net::http::Route> {
    ensure!(
        c.transport != Some(3) || !c.proxy.is_empty() || c.is_mixnet(),
        "External proxy is not configured"
    );
    c.route(std::time::Duration::from_secs(30))
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_list_swaps(
    pending_only: bool,
    account: u32,
    c: &Coin,
) -> Result<Vec<SavedSwap>> {
    with_context("Cannot list the swaps", async {
        let mut connection = c.get_connection().await?;
        crate::near_intents::read_swaps(&mut connection, account, pending_only).await
    })
    .await
}

/// Permanently remove closed swaps belonging to the account.
#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_clear_closed_swaps(account: u32, c: &Coin) -> Result<()> {
    with_context("Cannot clear the closed swaps", async {
        ensure!(account != 0, "Select an account");
        let mut connection = c.get_connection().await?;
        crate::near_intents::clear_closed_swaps(&mut connection, account).await
    })
    .await
}

/// Permanently remove one swap belonging to the account.
#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_delete_closed_swap(id_swap: i64, account: u32, c: &Coin) -> Result<()> {
    with_context("Cannot delete the swap", async {
        ensure!(account != 0, "Select an account");
        let mut connection = c.get_connection().await?;
        crate::near_intents::delete_closed_swap(&mut connection, account, id_swap).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_assets(c: &Coin) -> Result<Vec<SwapAsset>> {
    with_context("Cannot list the swap assets", async {
        crate::near_intents::assets(&route(c)?).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_quote(request: SwapRequest, c: &Coin) -> Result<SwapQuoteResponse> {
    with_context("Cannot get a swap quote", async {
        use zcash_protocol::consensus::{NetworkType, Parameters};
        ensure!(
            c.network().network_type() == NetworkType::Main,
            "1Click requires Zcash mainnet"
        );
        crate::near_intents::quote(request, &route(c)?).await
    })
    .await
}

/// Create a deposit quote and persist it before any wallet payment is prepared.
#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_create_swap(
    mut request: SwapRequest,
    account: u32,
    c: &Coin,
) -> Result<SavedSwap> {
    with_context("Cannot create the swap", async {
        ensure!(account != 0, "Select an account");
        request.dry = false;
        let response = near_intents_quote(request.clone(), c).await?;
        let mut connection = c.get_connection().await?;
        crate::near_intents::save_swap(&mut connection, account, &request, &response).await
    })
    .await
}

async fn saved_swap(id_swap: i64, account: u32, c: &Coin) -> Result<SavedSwap> {
    let mut connection = c.get_connection().await?;
    crate::near_intents::read_swaps(&mut connection, account, false)
        .await?
        .into_iter()
        .find(|s| s.id_swap == id_swap)
        .context("Swap not found for the account")
}

/// Prepare the exact saved deposit for the normal transaction UI.
#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_prepare_swap(
    id_swap: i64,
    account: u32,
    c: &Coin,
) -> Result<crate::api::pay::PcztPackage> {
    with_context("Cannot prepare the swap deposit", async {
        use zcash_protocol::consensus::{NetworkType, Parameters};
        ensure!(account != 0 && c.network().network_type() == NetworkType::Main, "Select a Zcash mainnet account");
        let swap = saved_swap(id_swap, account, c).await?;
        ensure!(swap.deposit_tx_hash.is_none(), "Swap deposit already sent");
        let recipient = funding_recipient(&swap)?;
        ensure_swap_deadline(&swap, c).await?;
        crate::api::pay::prepare(&[recipient], crate::api::pay::PaymentOptions {
            src_pools: 15, recipient_pays_fee: false, smart_transparent: false, category: None,
        }, account, c).await
    })
    .await
}

async fn ensure_swap_deadline(swap: &SavedSwap, c: &Coin) -> Result<()> {
    let mut connection = c.get_connection().await?;
    let valid: Option<bool> = sqlx::query_scalar("SELECT julianday(?) > julianday('now')")
        .bind(&swap.deadline)
        .fetch_one(&mut *connection)
        .await?;
    ensure!(
        valid == Some(true),
        "Swap deadline has passed; create a new quote"
    );
    Ok(())
}

fn funding_recipient(swap: &SavedSwap) -> Result<crate::pay::Recipient> {
    ensure!(
        swap.origin_asset == crate::near_intents::ZEC_ASSET,
        "Not a ZEC deposit"
    );
    ensure!(
        swap.completed_at.is_none()
            && matches!(swap.status.as_deref(), None | Some("PENDING_DEPOSIT")),
        "Swap is already processing or complete"
    );
    ensure!(
        swap.deposit_memo.is_none(),
        "ZEC deposit unexpectedly requires a memo"
    );
    crate::openalias::try_validate_zcash_address(
        &swap.deposit_address,
        zcash_protocol::consensus::NetworkType::Main,
    )?;
    let amount: u64 = swap.amount_in.parse().context("Invalid deposit amount")?;
    ensure!(
        (1..=2_100_000_000_000_000).contains(&amount),
        "Invalid ZEC deposit amount"
    );
    Ok(crate::pay::Recipient {
        address: swap.deposit_address.clone(),
        amount,
        ..Default::default()
    })
}

/// Persist an already broadcast deposit before notifying the provider. Retrying
/// notification never sends another wallet transaction.
#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_record_deposit(
    id_swap: i64,
    tx_hash: String,
    account: u32,
    c: &Coin,
) -> Result<()> {
    with_context("Cannot record the swap deposit", async {
        ensure!(
            tx_hash.len() == 64 && tx_hash.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid Zcash transaction hash"
        );
        let address = {
            let mut connection = c.get_connection().await?;
            let result = sqlx::query(
                "UPDATE swaps SET deposit_tx_hash = ?, updated_at = unixepoch()
                WHERE id_swap = ? AND account = ? AND origin_asset = 'nep141:zec.omft.near'
                AND (deposit_tx_hash IS NULL OR deposit_tx_hash = ?)",
            )
            .bind(&tx_hash)
            .bind(id_swap)
            .bind(account)
            .bind(&tx_hash)
            .execute(&mut *connection)
            .await?;
            ensure!(
                result.rows_affected() == 1,
                "Swap not found, not a ZEC deposit, or already funded by another transaction"
            );
            crate::near_intents::swap_status_snapshot(&mut connection, id_swap, account)
                .await?
                .0
        };
        near_intents_submit_deposit(address, tx_hash.clone(), c).await?;
        let mut connection = c.get_connection().await?;
        if !stamp_deposit_submitted(&mut connection, id_swap, account, &tx_hash).await? {
            // The row was deleted and its id reused by a new swap while the
            // notification was in flight (#1512): that swap's own notification
            // stamps it; this deposit was broadcast and notified either way.
            tracing::warn!("swap {id_swap} was replaced while its deposit {tx_hash} was being notified");
        }
        Ok(())
    })
    .await
}

/// Records that the provider was told about `tx_hash`, on the row that
/// still carries that hash. False when no such row exists any more.
pub(crate) async fn stamp_deposit_submitted(
    connection: &mut sqlx::SqliteConnection,
    id_swap: i64,
    account: u32,
    tx_hash: &str,
) -> Result<bool> {
    let result = sqlx::query(
        "UPDATE swaps SET deposit_submitted_at = COALESCE(deposit_submitted_at, unixepoch()),
        updated_at = unixepoch()
        WHERE id_swap = ? AND account = ? AND deposit_tx_hash = ?",
    )
    .bind(id_swap)
    .bind(account)
    .bind(tx_hash)
    .execute(&mut *connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_status(
    deposit_address: String,
    deposit_memo: Option<String>,
    c: &Coin,
) -> Result<SwapStatus> {
    with_context("Cannot get the swap status", async {
        crate::near_intents::status(&deposit_address, deposit_memo.as_deref(), &route(c)?).await
    })
    .await
}

/// Refresh a saved swap owned by the account. Provider failures leave
/// the saved snapshot untouched, and concurrent updates are checked on write.
#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_refresh_swap_status(
    id_swap: i64,
    account: u32,
    c: &Coin,
) -> Result<SwapStatus> {
    with_context("Cannot refresh the swap status", async {
        let (address, memo, previous) = {
            let mut connection = c.get_connection().await?;
            crate::near_intents::swap_status_snapshot(&mut connection, id_swap, account).await?
        };
        // Release the database connection before contacting the provider.
        let current = crate::near_intents::status(&address, memo.as_deref(), &route(c)?).await?;
        let mut connection = c.get_connection().await?;
        crate::near_intents::persist_swap_status(
            &mut connection,
            id_swap,
            account,
            &address,
            memo.as_deref(),
            previous.as_deref(),
            &current,
        )
        .await?;
        Ok(current)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn near_intents_submit_deposit(
    deposit_address: String,
    tx_hash: String,
    c: &Coin,
) -> Result<()> {
    with_context("Cannot submit the swap deposit", async {
        crate::near_intents::submit_deposit(&deposit_address, &tx_hash, &route(c)?).await
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::Connection;

    #[tokio::test]
    async fn funding_uses_exact_quoted_deposit_and_rejects_ineligible_swaps() -> Result<()> {
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await?;
        sqlx::raw_sql("CREATE TABLE accounts(id_account INTEGER PRIMARY KEY); INSERT INTO accounts VALUES (1);")
            .execute(&mut db).await?;
        sqlx::raw_sql(include_str!("../db/swaps.sql"))
            .execute(&mut db)
            .await?;
        let request = SwapRequest {
            dry: false,
            swap_type: SwapType::ExactOutput,
            origin_asset: crate::near_intents::ZEC_ASSET.into(),
            destination_asset: "usdt".into(),
            amount: "5000000".into(),
            slippage_tolerance: 100,
            recipient: "external".into(),
            refund_to: "wallet".into(),
            deadline: "2099-01-01T00:00:00Z".into(),
        };
        let quote: SwapQuote = serde_json::from_str(
            r#"{"amountIn":"437166","amountOut":"5000000","depositAddress":"t1VmmGiyjVNeCjxDZzg7vZmd99WyzVby9yC"}"#,
        )?;
        let mut swap = crate::near_intents::save_swap(
            &mut db,
            1,
            &request,
            &SwapQuoteResponse {
                api_key_configured: true,
                quote,
                raw_response: "{}".into(),
            },
        )
        .await?;
        let recipient = funding_recipient(&swap)?;
        assert_eq!(recipient.amount, 437166); // deposit, not requested USDT amount
        assert_eq!(recipient.address, swap.deposit_address);
        assert!(recipient.asset_base.is_empty()); // native ZEC
        assert!(recipient.memo_bytes.is_none());
        for amount in ["0", "1.5", "-1", "18446744073709551616", "2100000000000001"] {
            swap.amount_in = amount.into();
            assert!(funding_recipient(&swap).is_err());
        }
        swap.amount_in = "437166".into();
        swap.status = Some("PROCESSING".into());
        assert!(funding_recipient(&swap).is_err());
        swap.status = None;
        swap.origin_asset = "usdt".into();
        assert!(funding_recipient(&swap).is_err());
        Ok(())
    }

    /// The submitted stamp lands only on the row that still carries the
    /// notified hash: a replacement swap under a reused id is left alone
    /// (#1512).
    #[tokio::test]
    async fn the_submitted_stamp_is_tied_to_the_notified_hash() -> Result<()> {
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await?;
        sqlx::raw_sql("CREATE TABLE accounts(id_account INTEGER PRIMARY KEY); INSERT INTO accounts VALUES (1);")
            .execute(&mut db).await?;
        sqlx::raw_sql(include_str!("../db/swaps.sql")).execute(&mut db).await?;
        let request = SwapRequest {
            dry: false,
            swap_type: SwapType::ExactOutput,
            origin_asset: crate::near_intents::ZEC_ASSET.into(),
            destination_asset: "usdt".into(),
            amount: "5000000".into(),
            slippage_tolerance: 100,
            recipient: "external".into(),
            refund_to: "wallet".into(),
            deadline: "2099-01-01T00:00:00Z".into(),
        };
        for deposit in ["t1a", "t1b"] {
            let quote: SwapQuote = serde_json::from_str(&format!(
                r#"{{"amountIn":"437166","amountOut":"5000000","depositAddress":"{deposit}"}}"#
            ))?;
            crate::near_intents::save_swap(
                &mut db,
                1,
                &request,
                &SwapQuoteResponse {
                    api_key_configured: true,
                    quote,
                    raw_response: "{}".into(),
                },
            )
            .await?;
        }
        let (hash_a, hash_b, stale) = (
            "a".repeat(64),
            "b".repeat(64),
            "f".repeat(64),
        );
        for (id, hash) in [(1i64, &hash_a), (2, &hash_b)] {
            sqlx::query("UPDATE swaps SET deposit_tx_hash = ? WHERE id_swap = ?")
                .bind(hash)
                .bind(id)
                .execute(&mut db)
                .await?;
        }
        async fn stamped(db: &mut sqlx::SqliteConnection, id: i64) -> Result<bool> {
            let at: Option<i64> =
                sqlx::query_scalar("SELECT deposit_submitted_at FROM swaps WHERE id_swap = ?")
                    .bind(id)
                    .fetch_one(db)
                    .await?;
            Ok(at.is_some())
        }
        assert!(stamp_deposit_submitted(&mut db, 1, 1, &hash_a).await?);
        assert!(stamped(&mut db, 1).await?);
        // Swap 2 reused an id whose earlier row was notified with another hash.
        assert!(!stamp_deposit_submitted(&mut db, 2, 1, &stale).await?);
        assert!(!stamped(&mut db, 2).await?, "the replacement keeps its own retry");
        assert!(stamp_deposit_submitted(&mut db, 2, 1, &hash_b).await?);
        assert!(stamped(&mut db, 2).await?);
        Ok(())
    }

    /// The proxy transport without a proxy is refused, as before swaps
    /// used the wallet's route, rather than sent directly.
    #[test]
    fn swaps_refuse_the_proxy_transport_without_a_proxy() {
        let c = Coin::new(None).set_transport(3).unwrap();
        let error = route(&c).err().unwrap();
        assert!(error.to_string().contains("External proxy is not configured"));
        let c = c.set_proxy("socks5h://127.0.0.1:9050".to_owned()).unwrap();
        assert!(matches!(route(&c).unwrap(), crate::net::http::Route::Direct(_)));
    }
}
