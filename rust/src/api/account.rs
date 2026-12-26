
use crate::pay::pool::{POOL_IRONWOOD, POOL_ORCHARD, POOL_SAPLING, POOL_TRANSPARENT};
use anyhow::{anyhow, Context as _, Result};

use crate::sync::chain_log::LockOp;
use crate::{with_context, with_context_sync};
use csv_async::AsyncWriter;
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;
use sapling_crypto::PaymentAddress;
use sqlx::SqliteConnection;
use zcash_address::unified::{Container, Encoding};
use zcash_keys::{
    address::UnifiedAddress,
    encoding::AddressCodec,
    keys::{UnifiedAddressRequest, UnifiedFullViewingKey},
};
use zcash_protocol::consensus::Parameters as ZkParams;
use zcash_transparent::address::TransparentAddress;

#[cfg(feature = "flutter")]
use crate::api::pay::SigningEvent;
use crate::{
    api::coin::Coin,
    db::{get_account_dindex, get_account_hw},
    io::{decrypt, encrypt},
    ledger::LedgerHandle,
};

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_account_pools(account: u32, c: &Coin) -> Result<u8> {
    with_context("Cannot read the account's pools", async {
        let mut connection = c.get_connection().await?;

        let dindex = get_account_dindex(&mut connection, account).await?;
        let tkeys = crate::db::select_account_transparent(&mut connection, account, dindex).await?;
        let skeys = crate::db::select_account_sapling(&c.network(), &mut connection, account).await?;
        let okeys = crate::db::select_account_orchard(&mut connection, account).await?;

        let mut pools = 0;
        if tkeys.xvk.is_some() || tkeys.address.is_some() {
            pools |= POOL_TRANSPARENT;
        }
        if skeys.xvk.is_some() {
            pools |= POOL_SAPLING;
        }
        if okeys.xvk.is_some() {
            pools |= POOL_ORCHARD;
            // Ironwood uses the same keys as Orchard
            pools |= POOL_IRONWOOD;
        }
        Ok(pools)
    })
    .await
}

/// The shielded pools whose spending key `account` holds, as a pool mask
/// (`POOL_SAPLING`, `POOL_ORCHARD`, `POOL_IRONWOOD`; Ironwood shares
/// Orchard's key). Empty for an account that holds viewing keys only.
#[cfg_attr(feature = "flutter", frb)]
pub async fn get_account_spend_pools(account: u32, c: &Coin) -> Result<u8> {
    with_context("Cannot read the account's spendable pools", async {
        let mut connection = c.get_connection().await?;
        let mut pools = 0;
        if crate::account::get_sapling_sk(&mut connection, account)
            .await?
            .is_some()
        {
            pools |= POOL_SAPLING;
        }
        if crate::account::get_orchard_sk(&mut connection, account)
            .await?
            .is_some()
        {
            pools |= POOL_ORCHARD | POOL_IRONWOOD;
        }
        Ok(pools)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_account_ufvk(account: u32, pools: u8, c: &Coin) -> Result<String> {
    with_context("Cannot get the account's viewing key", async {
        let network = c.network();
        let mut connection = c.get_connection().await?;

        let ufvk = crate::key::get_account_ufvk(&network, &mut connection, account, pools).await?;
        Ok(ufvk)
    })
    .await
}

/// The account's incoming viewing key for the selected pools: it shows
/// payments received and nothing else. See `key::get_account_uivk`.
#[cfg_attr(feature = "flutter", frb)]
pub async fn get_account_uivk(account: u32, pools: u8, c: &Coin) -> Result<String> {
    with_context("Cannot get the account's incoming viewing key", async {
        let network = c.network();
        let mut connection = c.get_connection().await?;
        crate::key::get_account_uivk(&network, &mut connection, account, pools).await
    })
    .await
}

pub async fn get_account_seed(account: u32, c: &Coin) -> Result<Option<Seed>> {
    with_context("Cannot read the account's seed phrase", async {
        let mut connection = c.get_connection().await?;
        crate::account::get_account_seed(&mut connection, account).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct Seed {
    pub mnemonic: String,
    pub phrase: String,
    pub aindex: u32,
}

/// Every key of the account as a tree: the key that created the account at
/// the root, what derives from it below. `None` for a Ledger account, whose
/// keys never leave the device. See `key_tree::get_account_key_tree`.
#[cfg_attr(feature = "flutter", frb)]
pub async fn get_account_key_tree(account: u32, c: &Coin) -> Result<Option<KeyNode>> {
    with_context("Cannot read the account's keys", async {
        let mut connection = c.get_connection().await?;
        crate::key_tree::get_account_key_tree(&c.network(), &mut connection, account).await
    })
    .await
}

/// One face of a [`KeyNode`]: what the node shows in secret or in viewing
/// mode. `value` is `None` when the node has nothing on that face, which the
/// page shows as N/A; `note` explains the face when it needs explaining.
#[cfg_attr(feature = "flutter", frb)]
#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct KeyFace {
    pub label: String,
    pub value: Option<String>,
    pub note: Option<String>,
}

/// A node of the key tree. The same tree serves both modes of the Key Tree
/// page: each node carries a secret face and a viewing face, so flipping the
/// mode changes no node and keeps what the user expanded.
#[cfg_attr(feature = "flutter", frb)]
#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct KeyNode {
    pub name: String,
    /// Part of the creation key: the Viewing Keys page shows these nodes
    /// in its backup block, the root always and a seed's passphrase and index.
    pub summary: bool,
    pub secret: KeyFace,
    pub viewing: KeyFace,
    /// Shown on both faces: the address of a transparent address node.
    pub detail: Option<String>,
    pub children: Vec<KeyNode>,
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_account_fingerprint(account: u32, c: &Coin) -> Result<Option<String>> {
    with_context("Cannot read the account's seed fingerprint", async {
        let mut connection = c.get_connection().await?;

        let fingerprint = crate::db::get_account_fingerprint(&mut connection, account).await?;
        let fingerprint = fingerprint.as_ref().map(|fp| hex::encode(&fp[..4]));
        Ok(fingerprint)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb(sync))]
pub fn ua_from_ufvk(ufvk: &str, di: Option<u32>, c: &Coin) -> Result<String> {
    with_context_sync("Cannot derive an address from the viewing key", || {
        let network = c.network();

        let ufvk = UnifiedFullViewingKey::decode(&network, ufvk).map_err(|_| anyhow!("Invalid Key"))?;
        let ua = match di {
            Some(di) => ufvk.address(di.into(), UnifiedAddressRequest::AllAvailableKeys)?,
            None => {
                ufvk.default_address(UnifiedAddressRequest::AllAvailableKeys)?
                    .0
            }
        };

        Ok(ua.encode(&network))
    })
}

#[cfg_attr(feature = "flutter", frb(sync))]
pub fn receivers_from_ua(ua: &str, c: &Coin) -> Result<Receivers> {
    with_context_sync("Cannot read the address", || {
        let network = c.network();

        let (net, _revision, ua) = zcash_address::unified::Address::decode(ua)?;
        if net != network.network_type() {
            anyhow::bail!("Invalid Network");
        }

        let mut receivers = Receivers::default();
        for item in ua.items() {
            match item {
                zcash_address::unified::Receiver::P2pkh(pkh) => {
                    let taddr = TransparentAddress::PublicKeyHash(pkh);
                    receivers.taddr = Some(taddr.encode(&network));
                }
                zcash_address::unified::Receiver::P2sh(sh) => {
                    let taddr = TransparentAddress::ScriptHash(sh);
                    receivers.taddr = Some(taddr.encode(&network));
                }
                zcash_address::unified::Receiver::Sapling(s) => {
                    let saddr = PaymentAddress::from_bytes(&s).unwrap();
                    receivers.saddr = Some(saddr.encode(&network));
                }
                zcash_address::unified::Receiver::Orchard(o) => {
                    let oaddr = orchard::Address::from_raw_address_bytes(&o)
                        .into_option()
                        .unwrap();
                    let oaddr =
                        UnifiedAddress::from_receivers(Some(oaddr), None, None, None, None).unwrap();
                    receivers.oaddr = Some(oaddr.encode(&network));
                }
                _ => {}
            }
        }

        Ok(receivers)
    })
}

#[derive(Default)]
pub struct Receivers {
    pub taddr: Option<String>,
    pub saddr: Option<String>,
    pub oaddr: Option<String>,
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn list_accounts(c: &Coin) -> Result<Vec<Account>> {
    with_context("Cannot list the accounts", async {
        let mut connection = c.get_connection().await?;
        let accounts = crate::db::list_accounts(&mut connection, c.coin).await?;

        Ok(accounts)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn update_account(update: &AccountUpdate, c: &Coin) -> Result<()> {
    with_context("Cannot update the account", async {
        let mut connection = c.get_connection().await?;

        if let Some(ref name) = update.name {
            sqlx::query("UPDATE accounts SET name = ? WHERE id_account = ?")
                .bind(name)
                .bind(update.id)
                .execute(&mut *connection)
                .await?;
        }
        if let Some(icon) = update.icon.as_ref() {
            let icon = if icon.is_empty() { None } else { Some(icon) };
            sqlx::query("UPDATE accounts SET icon = ? WHERE id_account = ?")
                .bind(icon)
                .bind(update.id)
                .execute(&mut *connection)
                .await?;
        }
        if let Some(birth) = update.birth.map(crate::account::round_birth_height) {
            sqlx::query("UPDATE accounts SET birth = ? WHERE id_account = ?")
                .bind(birth)
                .bind(update.id)
                .execute(&mut *connection)
                .await?;
        }
        if let Some(ref enabled) = update.enabled {
            sqlx::query("UPDATE accounts SET enabled = ? WHERE id_account = ?")
                .bind(enabled)
                .bind(update.id)
                .execute(&mut *connection)
                .await?;
        }
        if let Some(ref hidden) = update.hidden {
            sqlx::query("UPDATE accounts SET hidden = ? WHERE id_account = ?")
                .bind(hidden)
                .bind(update.id)
                .execute(&mut *connection)
                .await?;
        }
        if let Some(use_internal) = update.use_internal {
            crate::account::set_use_internal(&c.network(), &mut connection, update.id, use_internal)
                .await?;
        }
        match update.folder {
            0 => {
                sqlx::query("UPDATE accounts SET folder = NULL WHERE id_account = ?")
                    .bind(update.id)
                    .execute(&mut *connection)
                    .await?;
            }
            folder => {
                sqlx::query("UPDATE accounts SET folder = ? WHERE id_account = ?")
                    .bind(folder)
                    .bind(update.id)
                    .execute(&mut *connection)
                    .await?;
            }
        }

        Ok(())
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn delete_account(account: u32, c: &Coin) -> Result<()> {
    with_context("Cannot delete the account", async {
        // Through the sync driver: a sync scanning the account is cancelled
        // first, so it cannot write the account's rows back after the delete.
        c.driver()?.delete(c, account).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn reorder_account(old_position: u32, new_position: u32, c: &Coin) -> Result<()> {
    with_context("Cannot reorder the accounts", async {
        let mut connection = c.get_connection().await?;

        crate::db::reorder_account(&mut connection, old_position, new_position).await
    })
    .await
}

/// The birth height an account created or edited at `height` gets. The app
/// rounds what it uses itself: a request for the block, the vault entry.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn round_birth_height(height: u32) -> u32 {
    crate::account::round_birth_height(height)
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn new_account(na: &NewAccount, c: &Coin) -> Result<u32> {
    with_context("Cannot create the account", async {
        let mut connection = c.get_connection().await?;
        crate::account::new_account(&c.network(), &mut connection, na).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn has_transparent_pub_key(account: u32, c: &Coin) -> Result<bool> {
    with_context("Cannot read the account's transparent key", async {
        let mut connection = c.get_connection().await?;
        let r = crate::account::has_transparent_pub_key(&mut connection, account).await?;
        Ok(r)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn generate_next_dindex(account: u32, c: &Coin) -> Result<u32> {
    with_context("Cannot generate a new address", async {
        let mut connection = c.get_connection().await?;

        crate::account::generate_next_dindex(&c.network(), &mut connection, account).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn reset_sync(id: u32, c: &Coin) -> Result<()> {
    with_context("Cannot reset the account's sync", async {
        c.driver()?
            .rewind(c, id, crate::sync::driver::Rewind::Reset)
            .await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct Account {
    pub coin: u8,
    pub id: u32,
    pub name: String,
    pub seed: Option<String>,
    pub passphrase: Option<String>,
    pub aindex: u32,
    pub dindex: u32,
    pub icon: Option<Vec<u8>>,
    pub use_internal: bool,
    pub birth: u32,
    pub folder: Folder,
    pub position: u32,
    pub hidden: bool,
    pub saved: bool,
    pub enabled: bool,
    pub internal: bool,
    pub hw: u8,
    pub height: u32,
    pub time: u32,
    pub balance: u64,
    /// Created from an incoming viewing key: it sees payments received and
    /// nothing else. `balance` is then the total received, since spends of
    /// shielded notes are invisible to it, and it cannot spend.
    pub incoming_only: bool,
    /// True when the account is a FROST (threshold) account produced by a DKG.
    pub frost: bool,
    /// The key type allows only one internal change setting: Ledger,
    /// incoming-only and single transparent key accounts.
    pub fixed_internal_change: bool,
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct AccountUpdate {
    pub coin: u8,
    pub id: u32,
    pub name: Option<String>,
    pub icon: Option<Vec<u8>>,
    pub birth: Option<u32>,
    pub folder: u32,
    pub hidden: Option<bool>,
    pub enabled: Option<bool>,
    pub use_internal: Option<bool>,
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct NewAccount {
    pub icon: Option<Vec<u8>>,
    pub name: String,
    pub restore: bool,
    pub key: String,
    pub passphrase: Option<String>,
    pub fingerprint: Option<Vec<u8>>,
    pub aindex: u32,
    pub birth: Option<u32>,
    pub folder: String,
    pub pools: Option<u8>,
    pub use_internal: Option<bool>,
    pub internal: bool,
    pub hw: u8,
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct Tx {
    pub id: u32,
    pub account: u32,
    pub txid: Vec<u8>,
    pub height: u32,
    pub time: u32,
    pub value: i64,
    pub fee: i64,
    pub tpe: Option<u8>,
    pub category: Option<String>,
    pub zsa_value: i64,
    pub asset_id: Option<i32>,
    pub asset_display: String,
    pub price: Option<f64>,
    pub memo: Option<String>,
    pub is_user_memo: bool,
    pub contact_name: Option<String>,
}

pub struct TAddressTxCount {
    pub pool: u8,
    pub address: String,
    pub scope: u8,
    pub dindex: u32,
    pub amount: u64,
    pub tx_count: u32,
    pub time: u32,
}

pub async fn list_tx_history(account: u32, c: &Coin) -> Result<Vec<Tx>> {
    with_context("Cannot list the transactions", async {
        tracing::debug!("list_tx_history: start for account {}", account);
        let mut connection = c.get_connection().await?;
        let txs = crate::db::fetch_txs(&mut connection, account).await?;
        tracing::debug!("list_tx_history: got {} transactions", txs.len());
        Ok(txs)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct Memo {
    pub id: u32,
    pub id_tx: u32,
    /// Names the transaction across a rewind, which `id_tx` does not.
    pub txid: Vec<u8>,
    pub id_note: Option<u32>,
    pub pool: u8,
    pub height: u32,
    pub vout: u32,
    pub time: u32,
    pub memo_bytes: Vec<u8>,
    pub memo: Option<String>,
    pub is_user_memo: bool,
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn list_memos(account: u32, c: &Coin) -> Result<Vec<Memo>> {
    with_context("Cannot list the memos", async {
        let mut connection = c.get_connection().await?;
        let memos = crate::db::get_memos(&mut connection, account).await?;
        Ok(memos)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_addresses(ua_pools: u8, account: u32, c: &Coin) -> Result<Addresses> {
    with_context("Cannot get the addresses", async {
        let mut connection = c.get_connection().await?;
        crate::account::get_addresses(&c.network(), &mut connection, account, ua_pools).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_account_addresses(account: u32, ua_pools: u8, c: &Coin) -> Result<Addresses> {
    with_context("Cannot get the account's addresses", async {
        let mut connection = c.get_connection().await?;
        crate::account::get_addresses(&c.network(), &mut connection, account, ua_pools).await
    })
    .await
}

pub struct Addresses {
    pub taddr: Option<String>,
    /// The post-quantum address at key index `pq_index`, for an account
    /// with a seed on a network that has these addresses.
    pub pq: Option<String>,
    /// The key index of `pq`. It starts at 0 (ZIP 333) and is not
    /// `diversifier_index`, the index of the other addresses.
    pub pq_index: u32,
    pub saddr: Option<String>,
    pub oaddr: Option<String>,
    pub ua: Option<String>,
    pub diversifier_index: u32,
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_tx_details(id_tx: u32, account: u32, c: &Coin) -> Result<TxAccount> {
    with_context("Cannot read the transaction", async {
        let mut connection = c.get_connection().await?;
        let tx = crate::account::get_tx_details(&mut connection, account, id_tx).await?;
        Ok(tx)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn list_notes(account: u32, c: &Coin) -> Result<Vec<TxNote>> {
    with_context("Cannot list the notes", async {
        let mut connection = c.get_connection().await?;
        let notes = crate::db::get_notes(&mut connection, account).await?;
        Ok(notes)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn lock_note(id: u32, locked: bool, account: u32, c: &Coin) -> Result<()> {
    lock(account, LockOp::Note { id_note: id, locked }, c).await.context("Cannot lock or unlock the note")
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn fetch_transparent_address_tx_count(
    account: u32,
    c: &Coin,
) -> Result<Vec<TAddressTxCount>> {
    with_context("Cannot count the transactions of the transparent addresses", async {
        let mut connection = c.get_connection().await?;
        crate::db::fetch_transparent_address_tx_count(&mut connection, account).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn fetch_address_tx_count(
    aggregate: bool,
    pool_filter: u8,
    account: u32,
    c: &Coin,
) -> Result<Vec<TAddressTxCount>> {
    with_context("Cannot count the transactions of the addresses", async {
        let mut connection = c.get_connection().await?;
        crate::account::fetch_address_tx_count(&c.network(), &mut connection, account, aggregate, pool_filter)
            .await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn export_account(id: u32, passphrase: &str, c: &Coin) -> Result<Vec<u8>> {
    with_context("Cannot export the account", async {
        let mut connection = c.get_connection().await?;

        let data = crate::io::export_account(&mut connection, id).await?;
        let encrypted = encrypt(passphrase, &data)?;
        Ok(encrypted)
    })
    .await
}

/// Import an account backup. Returns whether the account's current address
/// had to be changed to the next valid one (#1810).
#[cfg_attr(feature = "flutter", frb)]
pub async fn import_account(passphrase: &str, data: &[u8], c: &Coin) -> Result<bool> {
    with_context("Cannot import the account", async {
        // Decrypted here; only the write goes through the sync driver.
        let decrypted = decrypt(passphrase, data)?;
        let (moved, has_moved) = tokio::sync::oneshot::channel();
        c.driver()?
            .apply(c, crate::sync::driver::Apply::ImportAccount { data: decrypted, moved })
            .await?;
        Ok(has_moved.await?)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_account_frost_params(account: u32, c: &Coin) -> Result<Option<FrostParams>> {
    with_context("Cannot read the account's FROST parameters", async {
        let mut connection = c.get_connection().await?;
        let dust = dust_threshold(c, &mut connection, account).await?;
        crate::account::get_account_frost_params(&mut connection, account, dust).await
    })
    .await
}

/// The fee of one logical action for `account`'s next transaction, read at
/// the block after the account's checkpoint: a note below it is dust.
async fn dust_threshold(
    c: &Coin,
    connection: &mut sqlx::SqliteConnection,
    account: u32,
) -> Result<u64> {
    Ok(dust_thresholds(c, connection, account).await?.0)
}

/// [`dust_threshold`], and the threshold of a post-quantum coin, read at the
/// account's checkpoint as the planner reads them at the tip.
async fn dust_thresholds(
    c: &Coin,
    connection: &mut sqlx::SqliteConnection,
    account: u32,
) -> Result<(u64, u64)> {
    let network = c.network();
    let height = crate::sync::get_db_height(&mut *connection, account)
        .await?
        .height;
    let dust =
        crate::pay::fee::resolve_cost_per_action(&network, connection, height.saturating_add(1))
            .await?;
    Ok((dust, crate::pay::fee::pq_dust(&network, height, dust)))
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct FrostParams {
    pub id: u8,
    pub n: u8,
    pub t: u8,
    /// DKG generation: 0 or 1 legacy derivation, 2 ZIP 2005.
    pub dkg_version: u8,
    /// The dkg-2 account sharing this legacy account's sk, once upgraded.
    pub sibling: Option<u32>,
    /// False while the account holds funds that would not survive a
    /// discrete-log break: any funds on a legacy account, or Orchard-pool
    /// notes on any account. Drives the upgrade and sweep prompts.
    pub quantum_recoverable: bool,
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn list_folders(c: &Coin) -> Result<Vec<Folder>> {
    with_context("Cannot list the folders", async {
        let mut connection = c.get_connection().await?;

        crate::account::list_folders(&mut connection).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn create_new_folder(name: &str, c: &Coin) -> Result<Folder> {
    with_context("Cannot create the folder", async {
        let mut connection = c.get_connection().await?;

        crate::account::create_new_folder(&mut connection, name).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn rename_folder(id: u32, name: &str, c: &Coin) -> Result<()> {
    with_context("Cannot rename the folder", async {
        let mut connection = c.get_connection().await?;

        crate::account::rename_folder(&mut connection, id, name).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn delete_folders(ids: &[u32], c: &Coin) -> Result<()> {
    with_context("Cannot delete the folders", async {
        let mut connection = c.get_connection().await?;

        crate::account::delete_folders(&mut connection, ids).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct Folder {
    pub id: u32,
    pub name: String,
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn list_categories(c: &Coin) -> Result<Vec<Category>> {
    with_context("Cannot list the categories", async {
        let mut connection = c.get_connection().await?;

        crate::account::list_categories(&mut connection).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn create_new_category(category: &Category, c: &Coin) -> Result<u32> {
    with_context("Cannot create the category", async {
        let mut connection = c.get_connection().await?;

        crate::account::create_new_category(&mut connection, category).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn rename_category(category: &Category, c: &Coin) -> Result<()> {
    with_context("Cannot rename the category", async {
        let mut connection = c.get_connection().await?;

        crate::account::rename_category(&mut connection, category).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn delete_categories(ids: &[u32], c: &Coin) -> Result<()> {
    with_context("Cannot delete the categories", async {
        let mut connection = c.get_connection().await?;

        crate::account::delete_categories(&mut connection, ids).await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct Category {
    pub id: u32,
    pub name: String,
    pub is_income: bool,
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_exported_data(r#type: u8, account: u32, c: &Coin) -> Result<String> {
    with_context("Cannot export the data", async {
        let buffer = vec![];
        let mut writer = AsyncWriter::from_writer(buffer);

        let mut connection = c.get_connection().await?;
        crate::db::export_data(&mut connection, account, r#type, &mut writer).await?;
        let buffer = writer.into_inner().await?;
        let res = String::from_utf8(buffer).unwrap();
        Ok(res)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn lock_recent_notes(height: u32, threshold: u32, account: u32, c: &Coin) -> Result<()> {
    lock(account, LockOp::Above(height.saturating_sub(threshold)), c).await.context("Cannot lock the recent notes")
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn unlock_all_notes(account: u32, c: &Coin) -> Result<()> {
    lock(account, LockOp::UnlockAll, c).await.context("Cannot unlock the notes")
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn toggle_all_notes(account: u32, c: &Coin) -> Result<()> {
    lock(account, LockOp::ToggleAll, c).await.context("Cannot lock or unlock the notes")
}

/// A lock change goes through the sync driver, so it never lands beside a
/// sync's own writes.
async fn lock(account: u32, op: LockOp, c: &Coin) -> Result<()> {
    c.driver()?
        .apply(c, crate::sync::driver::Apply::Lock { account, op })
        .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn max_spendable(pools: u8, account: u32, c: &Coin) -> Result<u64> {
    with_context("Cannot compute the spendable amount", async {
        let mut connection = c.get_connection().await?;
        let (dust, pq_dust) = dust_thresholds(c, &mut connection, account).await?;
        crate::db::max_spendable(&mut connection, account, pools, dust, pq_dust).await
    })
    .await
}

#[derive(Default, Debug)]
pub struct TxAccount {
    pub id: u32,
    pub account: u32,
    pub txid: Vec<u8>,
    pub height: u32,
    pub time: u32,
    pub price: Option<f64>,
    pub category: Option<u32>,
    pub notes: Vec<TxNote>,
    pub spends: Vec<TxSpend>,
    pub outputs: Vec<TxOutput>,
    pub memos: Vec<TxMemo>,
    pub user_memo: Option<String>,
}

#[derive(Default, Debug)]
pub struct TxNote {
    pub id: u32,
    pub pool: u8,
    pub height: u32,
    pub tx: u32,
    pub scope: u8,
    pub diversifier: Option<Vec<u8>>,
    pub diversifier_index: Option<i64>,
    pub value: u64,
    pub locked: bool,
    pub memo: Option<String>,
    pub id_asset: Option<u32>,
    pub asset_display: String,
}

#[derive(Default, Debug)]
pub struct TxSpend {
    pub id: u32,
    pub pool: u8,
    pub height: u32,
    pub value: u64,
    pub id_asset: Option<u32>,
    pub asset_display: String,
}

#[derive(Default, Debug)]
pub struct TxOutput {
    pub id: u32,
    pub pool: u8,
    pub vout: u32,
    pub height: u32,
    pub value: u64,
    pub address: String,
    pub contact_name: Option<String>,
    pub memo: Option<String>,
}

#[derive(Default, Debug)]
pub struct TxMemo {
    pub note: Option<u32>,
    pub output: Option<u32>,
    pub pool: u8,
    pub memo: Option<String>,
    pub memo_bytes: Vec<u8>,
}

pub(crate) async fn get_ledger(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<LedgerHandle> {
    let hw = get_account_hw(connection, account).await?;
    Ok(LedgerHandle::from_hw(hw))
}

#[cfg(feature = "flutter")]
#[frb]
pub fn dummy_export(_a: SigningEvent) {}
