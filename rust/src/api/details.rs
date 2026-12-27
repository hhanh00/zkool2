//! The details of transactions, and how they are fetched.

use anyhow::{Context as _, Result};
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

use crate::api::coin::Coin;
use crate::with_context;
pub use crate::details::MissingReason;
pub use crate::net::pir::PirMode;

/// How the wallet fetches the details of its transactions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivateDetails {
    pub mode: PirMode,
    /// The private details server; empty for the default one.
    pub server: String,
}

/// A transaction without details, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingDetails {
    pub id_tx: u32,
    pub reason: MissingReason,
    /// Whether a private lookup may give them, as the setting is.
    pub private: bool,
}

/// Fetch the memos, recipients and fees the transactions of `accounts` miss,
/// as the setting says; none when they are left to the user (the property
/// "manual_details"). Meant for after a sync. Private lookups that fail
/// are reported by [`missing_tx_details`] only.
#[cfg_attr(feature = "flutter", frb)]
pub async fn fetch_tx_details(accounts: Vec<u32>, c: &Coin) -> Result<()> {
    crate::details::fetch(c, &accounts).await.context("Cannot fetch the transaction details")
}

/// Fetch what one transaction misses, or all of the account's when `id_tx`
/// is none, from the wallet's server: it learns which ones they are. With
/// `skip_private`, all leaves out those a private lookup may give. Returns
/// how many got their details.
#[cfg_attr(feature = "flutter", frb)]
pub async fn fetch_tx_details_publicly(
    account: u32,
    id_tx: Option<u32>,
    skip_private: bool,
    c: &Coin,
) -> Result<u32> {
    crate::details::fetch_publicly(c, account, id_tx, skip_private).await.context("Cannot fetch the transaction details")
}

/// Look up privately what one transaction misses, or all of the account's
/// when `id_tx` is none. Never followed by a public request. Returns how
/// many got their details.
#[cfg_attr(feature = "flutter", frb)]
pub async fn fetch_tx_details_privately(account: u32, id_tx: Option<u32>, c: &Coin) -> Result<u32> {
    crate::details::fetch_privately(c, account, id_tx).await.context("Cannot fetch the transaction details")
}

/// The account's transactions without details.
#[cfg_attr(feature = "flutter", frb)]
pub async fn missing_tx_details(account: u32, c: &Coin) -> Result<Vec<MissingDetails>> {
    with_context("Cannot list the transactions without details", async {
        let missing = crate::details::missing(c, account).await?;
        Ok(missing
            .into_iter()
            .map(|m| MissingDetails { id_tx: m.id_tx, reason: m.reason, private: m.private })
            .collect())
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_private_details(c: &Coin) -> Result<PrivateDetails> {
    with_context("Cannot read the private details setting", async {
        let mut connection = c.get_connection().await?;
        let mode = PirMode::load(&c.network(), &mut connection).await?;
        let server = crate::db::get_prop(&mut connection, crate::net::pir::SERVER_PROP).await?;
        Ok(PrivateDetails {
            mode,
            server: server.unwrap_or_default(),
        })
    })
    .await
}

/// Refused with a message for the user when the address is not usable.
#[cfg_attr(feature = "flutter", frb)]
pub async fn set_private_details(settings: PrivateDetails, c: &Coin) -> Result<()> {
    crate::details::set_private_details(c, settings.mode, &settings.server).await.context("Cannot save the private details setting")
}

/// What is wrong with the address of a private details server, for the
/// settings page to show while it is typed. Empty is the default server.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn private_details_server_error(server: &str) -> Option<String> {
    let server = server.trim();
    if server.is_empty() {
        return None;
    }
    let checked = crate::net::pir::check_server_url(server);
    checked.err().map(|e| e.to_string())
}
