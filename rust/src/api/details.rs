//! The details of transactions, and how they are fetched.

use anyhow::Result;
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

use crate::api::coin::Coin;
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
}

/// Fetch the memos, recipients and fees the transactions of `accounts` miss,
/// as the setting says. Meant for after a sync. Private lookups that fail
/// are reported by [`missing_tx_details`] only.
#[cfg_attr(feature = "flutter", frb)]
pub async fn fetch_tx_details(accounts: Vec<u32>, c: &Coin) -> Result<()> {
    crate::details::fetch(c, &accounts).await
}

/// Fetch what one transaction misses, or all of the account's when `id_tx`
/// is none, from the wallet's server: it learns which ones they are. Returns
/// how many got their details.
#[cfg_attr(feature = "flutter", frb)]
pub async fn fetch_tx_details_publicly(account: u32, id_tx: Option<u32>, c: &Coin) -> Result<u32> {
    crate::details::fetch_publicly(c, account, id_tx).await
}

/// The account's transactions without details.
#[cfg_attr(feature = "flutter", frb)]
pub async fn missing_tx_details(account: u32, c: &Coin) -> Result<Vec<MissingDetails>> {
    let missing = crate::details::missing(c, account).await?;
    Ok(missing
        .into_iter()
        .map(|(id_tx, reason)| MissingDetails { id_tx, reason })
        .collect())
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_private_details(c: &Coin) -> Result<PrivateDetails> {
    let mut connection = c.get_connection().await?;
    let mode = PirMode::load(&c.network(), &mut connection).await?;
    let server = crate::db::get_prop(&mut connection, crate::net::pir::SERVER_PROP).await?;
    Ok(PrivateDetails {
        mode,
        server: server.unwrap_or_default(),
    })
}

/// Refused with a message for the user when the address is not usable.
#[cfg_attr(feature = "flutter", frb)]
pub async fn set_private_details(settings: PrivateDetails, c: &Coin) -> Result<()> {
    crate::details::set_private_details(c, settings.mode, &settings.server).await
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
