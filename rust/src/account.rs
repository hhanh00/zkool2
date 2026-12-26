use std::collections::HashMap;
use std::str::FromStr as _;

use crate::db::transparent_xvk;
use crate::keys::{invalid_key, key_bytes};
use crate::{
    api::{
        account::{get_ledger, Addresses, TAddressTxCount},
        coin::Network,
    },
    bip38,
    db::{
        init_account_orchard, init_account_sapling, init_account_transparent,
        store_account_orchard_ivk, store_account_orchard_sk, store_account_orchard_vk,
        store_account_sapling_ivk, store_account_sapling_sk, store_account_sapling_vk,
        store_account_seed, store_account_transparent_addr, store_account_transparent_ivk,
        store_account_transparent_sk, store_account_transparent_vk, update_dindex,
    },
    key::{
        decode_bech32, is_valid_phrase, is_valid_sapling_key, is_valid_transparent_key,
        is_valid_ufvk, is_valid_uivk,
    },
    keys::{sapling_dfvk_to_fvk, SaplingAddressDerivation, SaplingViewingKeys, ScopeExt},
    ledger::{HwKind, LedgerHandle},
    pay::pool::PoolMask,
};
use crate::{
    api::{
        account::{
            Category, Folder, NewAccount, Seed, TxAccount, TxMemo, TxOutput, TxSpend,
        },
        key::generate_seed,
    },
    db::{
        begin_immediate, get_account_dindex, sapling_viewing_keys, store_account_hw, store_account_metadata,
    },
    pay::pool::{ALL_POOLS, POOL_IRONWOOD, POOL_ORCHARD, POOL_SAPLING, POOL_TRANSPARENT},
};
use secp256k1::{PublicKey, SecretKey};
use zcash_keys::keys::{
    sapling::ExtendedSpendingKey, UnifiedFullViewingKey, UnifiedIncomingViewingKey,
    UnifiedSpendingKey,
};
use zcash_transparent::address::TransparentAddress;

use anyhow::{anyhow, Context, Result};
use bincode::config::legacy;
use bip32::{ChildNumber, ExtendedPrivateKey, ExtendedPublicKey, PrivateKey};
use jubjub::Fr;
use orchard::{
    keys::FullViewingKey,
    note::{AssetBase, NoteVersion, RandomSeed, Rho},
    tree::MerkleHashOrchard,
    value::NoteValue,
    Note,
};
use ripemd::{Digest as _, Ripemd160};
use sapling_crypto::{
    zip32::{sapling_derive_internal_fvk, DiversifiableFullViewingKey},
    PaymentAddress,
};
use sha2::Sha256;
use sqlx::{sqlite::SqliteRow, Connection, Row, SqliteConnection};
use zcash_keys::{
    address::UnifiedAddress, encoding::AddressCodec as _, keys::UnifiedAddressRequest,
};
use zcash_protocol::consensus::Parameters;
use zcash_keys::keys::transparent::{
    AccountPrivKey, AccountPubKey, ExternalIvk, IncomingViewingKey as _, NonHardenedChildIndex,
    TransparentKeyScope,
};
use zcash_trees::warp::FragmentAuthPath;
use zip32::{fingerprint::SeedFingerprint, AccountId};

use crate::{
    api::account::FrostParams,
    sync::chain_log,
    transparent_keys::{
        advance_pq_address, ensure_pq_addresses, ensure_transparent_address, TransparentKeySource,
    },
    warp::{AuthPath, Witness, MERKLE_DEPTH},
};

/// `NewAccount::hw` value that restores the seed phrase of a Zondax Ledger
/// app as a software account. It was the Zondax device kind until that app
/// was removed (the network no longer accepts the v4 transactions it signs):
/// the account keeps hw = 0 and holds the Sapling spending key the Zondax app
/// derives, so its funds can still be spent.
pub const ZONDAX_SEED_HW: u8 = 1;

/// Birth heights are rounded down to a multiple of this.
const BIRTH_HEIGHT_STEP: u32 = 1_000;

/// The birth height to store for `height`: the first sync starts there, so
/// an exact one would tell the server when the account was created, and
/// link a restore to the original wallet (#1787). Never raised, except from
/// 0: a transparent history may start before Sapling, and the shielded
/// pools clamp to their own activation.
pub fn round_birth_height(height: u32) -> u32 {
    (height - height % BIRTH_HEIGHT_STEP).max(1)
}

pub async fn new_account(
    network: &Network,
    connection: &mut SqliteConnection,
    na: &NewAccount,
) -> Result<u32> {
    // Reads the account positions before it inserts: taken for writing.
    let mut db_tx = begin_immediate(connection).await?;

    let birth = na.birth.map(round_birth_height).unwrap_or_else(|| {
        network
            .activation_height(zcash_protocol::consensus::NetworkUpgrade::Sapling)
            .unwrap()
            .into()
    });

    let ledger_kind = HwKind::from_hw(na.hw);
    let zondax_seed = na.hw == ZONDAX_SEED_HW;
    let mut key = na.key.clone();
    if zondax_seed && key.is_empty() {
        anyhow::bail!(
            "The Zondax Ledger app is no longer supported: restore the account from its seed phrase"
        );
    }
    if key.is_empty() && !ledger_kind.is_ledger() {
        key = generate_seed()?;
    }
    let (pools, source) = if zondax_seed {
        (resolve_zondax_seed_pools(na.pools)?, KeySource::ZondaxSeed(key.clone()))
    } else {
        (resolve_pools(ledger_kind, na.pools)?, classify_key(network, ledger_kind, &key)?)
    };
    let passphrase = na.passphrase.clone().unwrap_or_default();

    let use_internal = resolve_use_internal(ledger_kind, &source, na.use_internal)?;

    let account = store_account_metadata(
        &mut db_tx,
        &na.name,
        &na.icon,
        &na.fingerprint,
        birth,
        use_internal,
        na.internal,
    )
    .await?;

    let keys = match source {
        KeySource::ZondaxSeed(mnemonic) => {
            derive_zondax_seed_keys(network, &mnemonic, na.aindex, pools).await?
        }
        KeySource::OfficialDevice => {
            store_account_hw(&mut db_tx, account, HwKind::Official as u8, na.aindex).await?;
            let ledger = get_ledger(&mut db_tx, account).await?;
            derive_official_device_keys(network, &ledger, na.aindex, pools).await?
        }
        source => derive_account_keys(network, source, &passphrase, na.aindex, pools).await?,
    };

    store_account_keys(network, &mut db_tx, account, birth, keys).await?;

    db_tx.commit().await?;
    Ok(account)
}

/// Resolve the pools a new account supports, applying the per-wallet-kind
/// default and the Ledger app restrictions.
fn resolve_pools(hw: HwKind, requested: Option<u8>) -> Result<u8> {
    let pools = requested.unwrap_or_else(|| default_pools(hw));
    if pools == 0 {
        anyhow::bail!("an account must support at least one pool");
    }
    match hw {
        HwKind::Official => {
            if pools & !(POOL_TRANSPARENT | POOL_IRONWOOD) != 0 {
                anyhow::bail!("Official Ledger accounts support transparent and ironwood pools only");
            }
        }
        HwKind::Software => {}
    }
    Ok(pools)
}

/// The pools of a Zondax seed restore: the ones the Zondax app supported.
/// Only the Sapling spending key is recovered.
fn resolve_zondax_seed_pools(requested: Option<u8>) -> Result<u8> {
    let pools = requested.unwrap_or(POOL_TRANSPARENT | POOL_SAPLING);
    if pools == 0 {
        anyhow::bail!("an account must support at least one pool");
    }
    if pools & !(POOL_TRANSPARENT | POOL_SAPLING) != 0 {
        anyhow::bail!("A Zondax Ledger seed restores transparent and sapling pools only");
    }
    Ok(pools)
}

fn default_pools(hw: HwKind) -> u8 {
    match hw {
        HwKind::Official => POOL_TRANSPARENT | POOL_IRONWOOD,
        HwKind::Software => ALL_POOLS,
    }
}

/// What a new account's key material is, decoded from the user supplied key
/// string. Classification decides the derivation path; it does not touch the
/// database or any device.
enum KeySource {
    /// BIP-39 seed phrase; the account owns every pool it supports.
    Seed(String),
    /// Transparent extended private key (xprv).
    TransparentSk(AccountPrivKey),
    /// Transparent extended public key (xpub) of the account (depth 3).
    TransparentVk(AccountPubKey),
    /// Transparent xpub of the external chain (depth 4, child 0): sees
    /// payments to the receiving addresses, nothing else.
    TransparentIvk(ExternalIvk),
    /// Single transparent key: a BIP-38 secret key, or a bare `zpk` public key.
    TransparentSingle {
        sk: Option<Vec<u8>>,
        pk: Vec<u8>,
        uncompressed: bool,
    },
    SaplingSk(Box<ExtendedSpendingKey>),
    SaplingVk(Box<sapling_crypto::zip32::ExtendedFullViewingKey>),
    Ufvk(Box<UnifiedFullViewingKey>),
    /// Unified incoming viewing key: payments received and nothing else.
    Uivk(Box<UnifiedIncomingViewingKey>),
    /// Seed phrase of a Zondax Ledger app, restored as a software account
    /// holding the Sapling spending key the app derives.
    ZondaxSeed(String),
    /// Official Ledger account whose viewing key is read from the device.
    OfficialDevice,
}

impl KeySource {
    /// Whether the account can only see payments it receives: no spends,
    /// no change, no spending.
    fn is_incoming_only(&self) -> bool {
        matches!(self, KeySource::TransparentIvk(_) | KeySource::Uivk(_))
    }

    /// Whether the key cannot derive an internal (change) chain at all.
    fn has_no_change_chain(&self) -> bool {
        self.is_incoming_only() || matches!(self, KeySource::TransparentSingle { .. })
    }
}

/// The internal change setting of a new account: the one its key allows, or
/// the request, by default on. A request the key cannot honor is an error.
fn resolve_use_internal(hw: HwKind, source: &KeySource, requested: Option<bool>) -> Result<bool> {
    // Official Ledger accounts always use an internal change address, so the
    // transparent change output can carry the derivation path the Ledger app
    // requires to verify it as change.
    let fixed = match hw {
        HwKind::Official => Some(true),
        HwKind::Software if source.has_no_change_chain() => Some(false),
        HwKind::Software => None,
    };
    match (fixed, requested) {
        (Some(fixed), Some(requested)) if requested != fixed => {
            anyhow::bail!(fixed_use_internal_error(fixed))
        }
        (Some(fixed), _) => Ok(fixed),
        (None, requested) => Ok(requested.unwrap_or(true)),
    }
}

/// Sets an existing account's internal change flag.
pub async fn set_use_internal(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    use_internal: bool,
) -> Result<()> {
    if let Some(fixed) = crate::db::fixed_use_internal(connection, account).await? {
        anyhow::ensure!(use_internal == fixed, "{}", fixed_use_internal_error(fixed));
    }
    let mut tx = connection.begin().await?;
    sqlx::query("UPDATE accounts SET use_internal = ? WHERE id_account = ?")
        .bind(use_internal)
        .bind(account)
        .execute(&mut *tx)
        .await?;
    if use_internal {
        backfill_account_transparent_change_addresses(network, &mut tx, account).await?;
    }
    tx.commit().await?;
    Ok(())
}

fn fixed_use_internal_error(fixed: bool) -> String {
    let required = if fixed { "on" } else { "off" };
    format!("Use Internal Change must be {required} for this type of key")
}

fn classify_key(network: &Network, hw: HwKind, key: &str) -> Result<KeySource> {
    match hw {
        HwKind::Official => {
            if key.is_empty() {
                return Ok(KeySource::OfficialDevice);
            }
            if !is_valid_phrase(key) {
                anyhow::bail!(
                    "Official Ledger accounts accept a seed phrase or no key to import the viewing key from the device"
                );
            }
        }
        HwKind::Software => {}
    }

    if is_valid_phrase(key) {
        Ok(KeySource::Seed(key.to_string()))
    } else if is_valid_transparent_key(key) {
        if let Ok(xsk) = ExtendedPrivateKey::<SecretKey>::from_str(key) {
            Ok(KeySource::TransparentSk(AccountPrivKey::from_extended_privkey(xsk)))
        } else if let Ok(xvk) = ExtendedPublicKey::<PublicKey>::from_str(key) {
            // An xpub carries its depth and child number: the account key
            // (m/44'/coin'/a') is at depth 3, the external chain below it
            // (/0) at depth 4. Neither type has a constructor from an
            // extended key, so both go through their 65-byte encoding.
            let mut buf = xvk.attrs().chain_code.to_vec();
            buf.extend_from_slice(&xvk.to_bytes());
            let buf: [u8; 65] = buf.try_into().unwrap();
            let attrs = xvk.attrs();
            match (attrs.depth, attrs.child_number) {
                (3, _) => Ok(KeySource::TransparentVk(
                    AccountPubKey::deserialize(&buf).unwrap(),
                )),
                (4, child) if child == ChildNumber::new(0, false).unwrap() => {
                    Ok(KeySource::TransparentIvk(ExternalIvk::deserialize(&buf)?))
                }
                (depth, child) => Err(anyhow!(
                    "Unsupported xpub at depth {depth}, child {child}: expected an account \
                     key (depth 3) or its external chain (depth 4, child 0)"
                )),
            }
        } else if let Ok(sk) = bip38::import_tsk(key) {
            let pk = sk.0.public_key();
            let tpk = if sk.1 {
                pk.serialize_uncompressed().to_vec()
            } else {
                pk.serialize().to_vec()
            };
            Ok(KeySource::TransparentSingle {
                sk: Some(sk.0.to_bytes().to_vec()),
                pk: tpk,
                uncompressed: sk.1,
            })
        } else if let Ok((_hrp, tpk)) = decode_bech32::<bech32::Bech32>(key) {
            Ok(KeySource::TransparentSingle {
                sk: None,
                pk: tpk,
                uncompressed: false,
            })
        } else {
            Err(anyhow!("Unsupported transparent key"))
        }
    } else if is_valid_sapling_key(network, key) {
        if let Ok(xsk) = zcash_keys::encoding::decode_extended_spending_key(
            zcash_keys::constants::hrp_sapling_extended_spending_key(network.network_type()),
            key,
        ) {
            Ok(KeySource::SaplingSk(Box::new(xsk)))
        } else if let Ok(xvk) = zcash_keys::encoding::decode_extended_full_viewing_key(
            zcash_keys::constants::hrp_sapling_extended_full_viewing_key(network.network_type()),
            key,
        ) {
            Ok(KeySource::SaplingVk(Box::new(xvk)))
        } else {
            Err(anyhow!("Invalid Sapling Key"))
        }
    } else if is_valid_ufvk(network, key) {
        let uvk =
            UnifiedFullViewingKey::decode(network, key).map_err(|_| anyhow!("Invalid Key"))?;
        Ok(KeySource::Ufvk(Box::new(uvk)))
    } else if is_valid_uivk(network, key) {
        let uivk = UnifiedIncomingViewingKey::decode(network, key)
            .map_err(|_| anyhow!("Invalid Key"))?;
        Ok(KeySource::Uivk(Box::new(uivk)))
    } else {
        Err(anyhow!("Unsupported key"))
    }
}

/// Everything `store_account_keys` writes for a new account: the per-pool key
/// material the account has, the transparent addresses to register, and the
/// default diversifier index.
#[derive(Default)]
struct AccountKeys {
    seed: Option<SeedKeys>,
    transparent: Option<TransparentKeys>,
    sapling: Option<SaplingKeys>,
    orchard: Option<OrchardKeys>,
    dindex: u32,
}

struct SeedKeys {
    mnemonic: String,
    passphrase: String,
    fingerprint: [u8; 32],
    aindex: u32,
}

#[derive(Default)]
struct TransparentKeys {
    sk: Option<AccountPrivKey>,
    vk: Option<AccountPubKey>,
    /// The external chain's incoming key, for an incoming-only account.
    ivk: Option<ExternalIvk>,
    /// External (scope 0) addresses to register.
    addresses: Vec<TransparentAddr>,
}

struct TransparentAddr {
    dindex: u32,
    sk: Option<Vec<u8>>,
    pk: Vec<u8>,
    address: String,
    uncompressed: bool,
}

/// Exactly one of `vk` and `ivk` is set: the full key, or the incoming key
/// of an incoming-only account.
struct SaplingKeys {
    sk: Option<ExtendedSpendingKey>,
    vk: Option<DiversifiableFullViewingKey>,
    ivk: Option<sapling_crypto::zip32::IncomingViewingKey>,
    address: String,
}

/// Exactly one of `vk` and `ivk` is set, as for [`SaplingKeys`].
struct OrchardKeys {
    sk: Option<orchard::keys::SpendingKey>,
    vk: Option<FullViewingKey>,
    ivk: Option<orchard::keys::IncomingViewingKey>,
}

async fn transparent_addr(
    network: &Network,
    source: &TransparentKeySource,
    dindex: u32,
) -> Result<TransparentAddr> {
    let derived = source.derive(network, 0, dindex).await?;
    Ok(TransparentAddr {
        dindex,
        sk: derived.sk,
        pk: derived.pk,
        address: derived.address,
        uncompressed: false,
    })
}

/// The external address at `dindex` from the external chain's incoming
/// key: what [`derive_transparent_address`] gives for scope 0 from the
/// account key. Compressed public key and its address.
pub fn derive_transparent_address_from_ivk(
    ivk: &ExternalIvk,
    dindex: u32,
) -> Result<(Vec<u8>, TransparentAddress)> {
    let pk = ivk
        .derive_pubkey(NonHardenedChildIndex::from_index(dindex).unwrap())?
        .serialize()
        .to_vec();
    let pkh: [u8; 20] = Ripemd160::digest(Sha256::digest(&pk)).into();
    Ok((pk, TransparentAddress::PublicKeyHash(pkh)))
}

/// An external address to register, derived from the incoming key.
fn transparent_addr_from_ivk(
    network: &Network,
    ivk: &ExternalIvk,
    dindex: u32,
) -> Result<TransparentAddr> {
    let (pk, address) = derive_transparent_address_from_ivk(ivk, dindex)?;
    Ok(TransparentAddr {
        dindex,
        sk: None,
        pk,
        address: address.encode(network),
        uncompressed: false,
    })
}

/// The external addresses an incoming-only account registers: index 0 and
/// its default diversifier index, like [`external_transparent_addrs`].
fn external_addrs_from_ivk(
    network: &Network,
    ivk: &ExternalIvk,
    dindex: u32,
) -> Result<Vec<TransparentAddr>> {
    let mut addresses = vec![transparent_addr_from_ivk(network, ivk, 0)?];
    if dindex != 0 {
        addresses.push(transparent_addr_from_ivk(network, ivk, dindex)?);
    }
    Ok(addresses)
}

/// The external transparent addresses a new account registers: index 0 and
/// the account's default diversifier index (once, when they coincide).
async fn external_transparent_addrs(
    network: &Network,
    tvk: &AccountPubKey,
    tsk: Option<&AccountPrivKey>,
    dindex: u32,
) -> Result<Vec<TransparentAddr>> {
    let source = TransparentKeySource::software(tvk.clone(), tsk.cloned());
    let mut addresses = vec![transparent_addr(network, &source, 0).await?];
    if dindex != 0 {
        addresses.push(transparent_addr(network, &source, dindex).await?);
    }
    Ok(addresses)
}

/// Derive the keys of a software account from its classified key source.
/// No database, no device: the only `await` is the software key source.
async fn derive_account_keys(
    network: &Network,
    source: KeySource,
    passphrase: &str,
    aindex: u32,
    pools: u8,
) -> Result<AccountKeys> {
    let mut keys = AccountKeys::default();
    match source {
        KeySource::Seed(mnemonic) => {
            let seed_phrase = bip39::Mnemonic::from_str(&mnemonic)?;
            let seed = seed_phrase.to_seed(passphrase);
            let fingerprint = SeedFingerprint::from_seed(&seed).unwrap().to_bytes();
            keys.seed = Some(SeedKeys {
                mnemonic,
                passphrase: passphrase.to_string(),
                fingerprint,
                aindex,
            });
            let usk =
                UnifiedSpendingKey::from_seed(network, &seed, AccountId::try_from(aindex).unwrap())?;
            let uvk = usk.to_unified_full_viewing_key();
            let (_, di) = uvk.default_address(UnifiedAddressRequest::AllAvailableKeys)?;
            let dindex: u32 = di.try_into()?;
            keys.dindex = dindex;

            if pools & POOL_TRANSPARENT != 0 {
                let tsk = usk
                    .transparent()
                    .ok_or_else(|| anyhow!("spending key has no transparent key"))?;
                let tvk = tsk.to_account_pubkey();
                let addresses =
                    external_transparent_addrs(network, &tvk, Some(tsk), dindex).await?;
                keys.transparent = Some(TransparentKeys {
                    sk: Some(tsk.clone()),
                    vk: Some(tvk),
                    ivk: None,
                    addresses,
                });
            }
            if pools & POOL_SAPLING != 0 {
                let sxsk = usk
                    .sapling()
                    .ok_or_else(|| anyhow!("spending key has no sapling key"))?;
                let sxvk = sxsk.to_diversifiable_full_viewing_key();
                let address = derive_sapling_address(network, &sxvk, dindex);
                keys.sapling = Some(SaplingKeys {
                    sk: Some(sxsk.clone()),
                    vk: Some(sxvk),
                    ivk: None,
                    address,
                });
            }
            if pools & (POOL_ORCHARD | POOL_IRONWOOD) != 0 {
                let oxsk = usk
                    .orchard()
                    .ok_or_else(|| anyhow!("spending key has no orchard key"))?;
                keys.orchard = Some(OrchardKeys {
                    sk: Some(oxsk.clone()),
                    vk: Some(FullViewingKey::from(oxsk)),
                    ivk: None,
                });
            }
        }
        KeySource::TransparentSk(xsk) => {
            let xvk = xsk.to_account_pubkey();
            let addresses = external_transparent_addrs(network, &xvk, Some(&xsk), 0).await?;
            keys.transparent = Some(TransparentKeys {
                sk: Some(xsk),
                vk: Some(xvk),
                ivk: None,
                addresses,
            });
        }
        KeySource::TransparentVk(xvk) => {
            let addresses = external_transparent_addrs(network, &xvk, None, 0).await?;
            keys.transparent = Some(TransparentKeys {
                sk: None,
                vk: Some(xvk),
                ivk: None,
                addresses,
            });
        }
        KeySource::TransparentIvk(ivk) => {
            keys.transparent = Some(TransparentKeys {
                sk: None,
                vk: None,
                addresses: external_addrs_from_ivk(network, &ivk, 0)?,
                ivk: Some(ivk),
            });
        }
        KeySource::TransparentSingle {
            sk,
            pk,
            uncompressed,
        } => {
            let pkh: [u8; 20] = Ripemd160::digest(Sha256::digest(&pk)).into();
            let address = TransparentAddress::PublicKeyHash(pkh).encode(network);
            keys.transparent = Some(TransparentKeys {
                sk: None,
                vk: None,
                ivk: None,
                addresses: vec![TransparentAddr {
                    dindex: 0,
                    sk,
                    pk,
                    address,
                    uncompressed,
                }],
            });
        }
        KeySource::SaplingSk(xsk) => {
            let xvk = xsk.to_diversifiable_full_viewing_key();
            let (di, address) = xvk.default_address();
            keys.dindex = di.try_into()?;
            keys.sapling = Some(SaplingKeys {
                sk: Some(*xsk),
                vk: Some(xvk),
                ivk: None,
                address: address.encode(network),
            });
        }
        KeySource::SaplingVk(xvk) => {
            let (di, address) = xvk.default_address();
            keys.dindex = di.try_into()?;
            keys.sapling = Some(SaplingKeys {
                sk: None,
                vk: Some(xvk.to_diversifiable_full_viewing_key()),
                ivk: None,
                address: address.encode(network),
            });
        }
        KeySource::Ufvk(uvk) => {
            let (ua, di) = uvk.default_address(UnifiedAddressRequest::AllAvailableKeys)?;
            let dindex: u32 = di.try_into()?;
            keys.dindex = dindex;
            if let Some(tvk) = uvk.p2pkh().filter(|_| pools & POOL_TRANSPARENT != 0) {
                let addresses = external_transparent_addrs(network, tvk, None, dindex).await?;
                keys.transparent = Some(TransparentKeys {
                    sk: None,
                    vk: Some(tvk.clone()),
                    ivk: None,
                    addresses,
                });
            }
            if let Some(sxvk) = uvk.sapling().filter(|_| pools & POOL_SAPLING != 0) {
                let address = ua.sapling().unwrap().encode(network);
                keys.sapling = Some(SaplingKeys {
                    sk: None,
                    vk: Some(sxvk.clone()),
                    ivk: None,
                    address,
                });
            }
            if let Some(ovk) = uvk.orchard().filter(|_| pools & POOL_ORCHARD != 0) {
                keys.orchard = Some(OrchardKeys {
                    sk: None,
                    vk: Some(ovk.clone()),
                    ivk: None,
                });
            }
        }
        // Incoming-only: the same addresses and default diversifier index
        // as the full key would give, with the incoming key of each pool
        // stored in place of a full key.
        KeySource::Uivk(uivk) => {
            let (ua, di) = uivk.default_address(UnifiedAddressRequest::AllAvailableKeys)?;
            let dindex: u32 = di.try_into()?;
            keys.dindex = dindex;
            if let Some(tivk) = uivk.p2pkh().filter(|_| pools & POOL_TRANSPARENT != 0) {
                keys.transparent = Some(TransparentKeys {
                    sk: None,
                    vk: None,
                    ivk: Some(tivk.clone()),
                    addresses: external_addrs_from_ivk(network, tivk, dindex)?,
                });
            }
            if let Some(sivk) = uivk.sapling().as_ref().filter(|_| pools & POOL_SAPLING != 0) {
                keys.sapling = Some(SaplingKeys {
                    sk: None,
                    vk: None,
                    ivk: Some(sivk.clone()),
                    address: ua.sapling().unwrap().encode(network),
                });
            }
            if let Some(oivk) = uivk.orchard().as_ref().filter(|_| pools & POOL_ORCHARD != 0) {
                keys.orchard = Some(OrchardKeys {
                    sk: None,
                    vk: None,
                    ivk: Some(oivk.clone()),
                });
            }
        }
        KeySource::ZondaxSeed(_) | KeySource::OfficialDevice => {
            anyhow::bail!("Ledger accounts are derived with the device helpers");
        }
    }
    Ok(keys)
}

/// Account restored from a Zondax Ledger seed phrase: only the sapling
/// spending key is recoverable, there is no device and no transparent key.
async fn derive_zondax_seed_keys(
    network: &Network,
    mnemonic: &str,
    aindex: u32,
    pools: u8,
) -> Result<AccountKeys> {
    let mut keys = AccountKeys::default();
    if pools & POOL_SAPLING != 0 {
        let sxsk = crate::recover::recover_ledger_seed(mnemonic, aindex).await?;
        let sxvk = sxsk.to_diversifiable_full_viewing_key();
        let (di, _) = sxvk.default_address();
        let di: u128 = di.into();
        keys.dindex = di as u32;
        let address = derive_sapling_address(network, &sxvk, keys.dindex);
        keys.sapling = Some(SaplingKeys {
            sk: Some(sxsk),
            vk: Some(sxvk),
            ivk: None,
            address,
        });
    }
    Ok(keys)
}

/// Official Ledger account: the unified viewing key is read from the device.
async fn derive_official_device_keys(
    network: &Network,
    ledger: &LedgerHandle,
    aindex: u32,
    pools: u8,
) -> Result<AccountKeys> {
    let ufvk = ledger.get_ufvk(network, aindex).await?;
    let uvk = UnifiedFullViewingKey::decode(network, &ufvk)
        .map_err(|_| anyhow!("Invalid viewing key from the device"))?;

    // no sapling key on the device, so there is no derived default
    // diversifier index; use 0
    let mut keys = AccountKeys::default();
    if pools & POOL_TRANSPARENT != 0 {
        let tvk = uvk
            .p2pkh()
            .ok_or_else(|| anyhow!("device viewing key has no transparent key"))?;
        let addresses = external_transparent_addrs(network, tvk, None, keys.dindex).await?;
        keys.transparent = Some(TransparentKeys {
            sk: None,
            vk: Some(tvk.clone()),
            ivk: None,
            addresses,
        });
    }
    if pools & (POOL_ORCHARD | POOL_IRONWOOD) != 0 {
        let ovk = uvk
            .orchard()
            .ok_or_else(|| anyhow!("device viewing key has no orchard key"))?;
        keys.orchard = Some(OrchardKeys {
            sk: None,
            vk: Some(ovk.clone()),
            ivk: None,
        });
    }
    Ok(keys)
}

/// Write a new account's derived keys. The account metadata row must exist.
async fn store_account_keys(
    network: &Network,
    db_tx: &mut SqliteConnection,
    account: u32,
    birth: u32,
    keys: AccountKeys,
) -> Result<()> {
    if let Some(seed) = &keys.seed {
        store_account_seed(
            db_tx,
            account,
            &seed.mnemonic,
            &seed.passphrase,
            &seed.fingerprint,
            seed.aindex,
        )
        .await?;
    }

    if let Some(t) = &keys.transparent {
        init_account_transparent(db_tx, account, birth).await?;
        if let Some(sk) = &t.sk {
            store_account_transparent_sk(db_tx, account, sk).await?;
        }
        if let Some(vk) = &t.vk {
            store_account_transparent_vk(db_tx, account, vk).await?;
        }
        if let Some(ivk) = &t.ivk {
            store_account_transparent_ivk(db_tx, account, ivk).await?;
        }
        for a in &t.addresses {
            store_account_transparent_addr(
                db_tx,
                account,
                0,
                a.dindex,
                a.sk.clone(),
                &a.pk,
                &a.address,
                a.uncompressed,
            )
            .await?;
        }
    }

    if let Some(s) = &keys.sapling {
        init_account_sapling(network, db_tx, account, birth).await?;
        if let Some(sk) = &s.sk {
            store_account_sapling_sk(db_tx, account, sk).await?;
        }
        if let Some(vk) = &s.vk {
            store_account_sapling_vk(db_tx, account, vk, &s.address).await?;
        }
        if let Some(ivk) = &s.ivk {
            store_account_sapling_ivk(db_tx, account, ivk, &s.address).await?;
        }
    }

    if let Some(o) = &keys.orchard {
        init_account_orchard(network, db_tx, account, birth).await?;
        if let Some(sk) = &o.sk {
            store_account_orchard_sk(db_tx, account, sk).await?;
        }
        if let Some(vk) = &o.vk {
            store_account_orchard_vk(db_tx, account, vk).await?;
        }
        if let Some(ivk) = &o.ivk {
            store_account_orchard_ivk(db_tx, account, ivk).await?;
        }
    }

    update_dindex(db_tx, account, keys.dindex, true).await?;

    if let Some(t) = &keys.transparent {
        for a in &t.addresses {
            ensure_internal_change_address(network, db_tx, account, a.dindex).await?;
        }
    }
    // The first post-quantum address is at key index 0 (ZIP 333), not at
    // the index of the other addresses (#1751).
    ensure_pq_addresses(network, db_tx, account).await?;
    Ok(())
}

#[cfg(test)]
mod new_account_tests {
    use super::*;
    use zcash_protocol::consensus::NetworkConstants;
    use crate::pay::pool::{ALL_POOLS, POOL_IRONWOOD, POOL_ORCHARD, POOL_SAPLING, POOL_TRANSPARENT};
    use bip32::Prefix;

    const MNEMONIC: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    const NETWORK: Network = Network::Main;

    async fn seed_keys(pools: u8) -> AccountKeys {
        derive_account_keys(&NETWORK, KeySource::Seed(MNEMONIC.to_string()), "", 0, pools)
            .await
            .unwrap()
    }

    fn usk() -> UnifiedSpendingKey {
        let seed = bip39::Mnemonic::from_str(MNEMONIC).unwrap().to_seed("");
        UnifiedSpendingKey::from_seed(&NETWORK, &seed, AccountId::ZERO).unwrap()
    }

    #[test]
    fn account_pool_defaults_match_wallet_kind() {
        assert_eq!(resolve_pools(HwKind::Software, None).unwrap(), ALL_POOLS);
        assert_eq!(
            resolve_zondax_seed_pools(None).unwrap(),
            POOL_TRANSPARENT | POOL_SAPLING
        );
        assert_eq!(
            resolve_pools(HwKind::Official, None).unwrap(),
            POOL_TRANSPARENT | POOL_IRONWOOD
        );
    }

    #[test]
    fn resolve_pools_rejects_unsupported_requests() {
        assert!(resolve_pools(HwKind::Software, Some(0)).is_err());
        assert!(resolve_zondax_seed_pools(Some(POOL_ORCHARD)).is_err());
        assert!(resolve_zondax_seed_pools(Some(0)).is_err());
        assert!(resolve_pools(HwKind::Official, Some(POOL_SAPLING)).is_err());
        assert_eq!(
            resolve_pools(HwKind::Software, Some(POOL_SAPLING)).unwrap(),
            POOL_SAPLING
        );
        assert_eq!(
            resolve_pools(HwKind::Official, Some(POOL_TRANSPARENT)).unwrap(),
            POOL_TRANSPARENT
        );
    }

    #[test]
    fn classify_ledger_keys() {
        assert!(matches!(
            classify_key(&NETWORK, HwKind::Official, "").unwrap(),
            KeySource::OfficialDevice
        ));
        // An Official account restored from its phrase is a software seed account.
        assert!(matches!(
            classify_key(&NETWORK, HwKind::Official, MNEMONIC).unwrap(),
            KeySource::Seed(_)
        ));
        assert!(classify_key(&NETWORK, HwKind::Official, "not a phrase").is_err());
    }

    #[test]
    fn classify_software_keys() {
        assert!(matches!(
            classify_key(&NETWORK, HwKind::Software, MNEMONIC).unwrap(),
            KeySource::Seed(_)
        ));

        let seed = bip39::Mnemonic::from_str(MNEMONIC).unwrap().to_seed("");
        let master = ExtendedPrivateKey::<SecretKey>::new(&seed).unwrap();
        let xprv = ExtendedPrivateKey::<SecretKey>::derive_from_path(
            &seed,
            &"m/44'/133'/0'".parse().unwrap(),
        )
        .unwrap();
        let xprv_str = xprv.to_extended_key(Prefix::XPRV).to_string();
        let xpub_str = xprv.public_key().to_extended_key(Prefix::XPUB).to_string();
        assert!(matches!(
            classify_key(&NETWORK, HwKind::Software, &xprv_str).unwrap(),
            KeySource::TransparentSk(_)
        ));
        assert!(matches!(
            classify_key(&NETWORK, HwKind::Software, &xpub_str).unwrap(),
            KeySource::TransparentVk(_)
        ));

        // An xpub is read by its depth and child number: the account key
        // at depth 3, its external chain at depth 4 child 0; anything else
        // would import at the wrong addresses and is refused.
        let xpub_at = |depth_path: &str| {
            ExtendedPrivateKey::<SecretKey>::derive_from_path(&seed, &depth_path.parse().unwrap())
                .unwrap()
                .public_key()
                .to_extended_key(Prefix::XPUB)
                .to_string()
        };
        assert!(matches!(
            classify_key(&NETWORK, HwKind::Software, &xpub_at("m/44'/133'/0'/0")).unwrap(),
            KeySource::TransparentIvk(_)
        ));
        assert!(classify_key(&NETWORK, HwKind::Software, &xpub_at("m/44'/133'/0'/1")).is_err());
        assert!(classify_key(&NETWORK, HwKind::Software, &xpub_at("m/44'/133'/0'/0/0")).is_err());
        let master_xpub = master.public_key().to_extended_key(Prefix::XPUB).to_string();
        assert!(classify_key(&NETWORK, HwKind::Software, &master_xpub).is_err());

        let usk = usk();
        let sxsk = usk.sapling().unwrap();
        let sxsk_str = zcash_keys::encoding::encode_extended_spending_key(
            zcash_keys::constants::hrp_sapling_extended_spending_key(NETWORK.network_type()),
            sxsk,
        );
        let sxvk_str = zcash_keys::encoding::encode_extended_full_viewing_key(
            zcash_keys::constants::hrp_sapling_extended_full_viewing_key(NETWORK.network_type()),
            &sxsk.to_extended_full_viewing_key(),
        );
        assert!(matches!(
            classify_key(&NETWORK, HwKind::Software, &sxsk_str).unwrap(),
            KeySource::SaplingSk(_)
        ));
        assert!(matches!(
            classify_key(&NETWORK, HwKind::Software, &sxvk_str).unwrap(),
            KeySource::SaplingVk(_)
        ));

        let ufvk = usk.to_unified_full_viewing_key().encode(&NETWORK).unwrap();
        assert!(matches!(
            classify_key(&NETWORK, HwKind::Software, &ufvk).unwrap(),
            KeySource::Ufvk(_)
        ));
        let uivk = usk
            .to_unified_full_viewing_key()
            .to_unified_incoming_viewing_key()
            .encode(&NETWORK)
            .unwrap();
        assert!(matches!(
            classify_key(&NETWORK, HwKind::Software, &uivk).unwrap(),
            KeySource::Uivk(_)
        ));

        assert!(classify_key(&NETWORK, HwKind::Software, "garbage").is_err());
    }

    /// An incoming-only account derives the same addresses and default
    /// diversifier index as the full key would, and stores an incoming key
    /// per pool in place of the full key.
    #[tokio::test]
    async fn uivk_derivation_matches_ufvk_derivation() {
        let ufvk = usk().to_unified_full_viewing_key();
        let uivk = ufvk.to_unified_incoming_viewing_key().encode(&NETWORK).unwrap();
        let ufvk_str = ufvk.encode(&NETWORK).unwrap();
        let from_ufvk = derive_account_keys(
            &NETWORK,
            classify_key(&NETWORK, HwKind::Software, &ufvk_str).unwrap(),
            "",
            0,
            ALL_POOLS,
        )
        .await
        .unwrap();
        let from_uivk = derive_account_keys(
            &NETWORK,
            classify_key(&NETWORK, HwKind::Software, &uivk).unwrap(),
            "",
            0,
            ALL_POOLS,
        )
        .await
        .unwrap();

        assert!(from_uivk.seed.is_none());
        assert_eq!(from_uivk.dindex, from_ufvk.dindex);

        let (ft, it) = (from_ufvk.transparent.unwrap(), from_uivk.transparent.unwrap());
        assert!(it.sk.is_none() && it.vk.is_none());
        assert_eq!(
            it.ivk.as_ref().map(|k| k.serialize()),
            ft.vk.as_ref().map(|k| k.derive_external_ivk().unwrap().serialize())
        );
        let addrs = |t: &TransparentKeys| -> Vec<(u32, String, Vec<u8>)> {
            t.addresses
                .iter()
                .map(|a| (a.dindex, a.address.clone(), a.pk.clone()))
                .collect()
        };
        assert_eq!(addrs(&it), addrs(&ft));

        let (fs, is) = (from_ufvk.sapling.unwrap(), from_uivk.sapling.unwrap());
        assert!(is.sk.is_none() && is.vk.is_none());
        assert_eq!(is.address, fs.address);
        assert_eq!(
            is.ivk.map(|k| k.to_bytes()),
            fs.vk.map(|k| k.to_external_ivk().to_bytes())
        );

        let (fo, io) = (from_ufvk.orchard.unwrap(), from_uivk.orchard.unwrap());
        assert!(io.sk.is_none() && io.vk.is_none());
        assert_eq!(
            io.ivk.map(|k| k.to_bytes()),
            fo.vk.map(|k| k.to_ivk(orchard::keys::Scope::External).to_bytes())
        );

        // Transparent alone: the external chain's xpub imports the same way.
        let xpub = usk()
            .transparent()
            .unwrap()
            .to_account_pubkey()
            .derive_external_ivk()
            .unwrap()
            .serialize();
        let xpub = crate::key::xpub_for_test(&xpub, 4, ChildNumber::new(0, false).unwrap());
        let from_xpub = derive_account_keys(
            &NETWORK,
            classify_key(&NETWORK, HwKind::Software, &xpub).unwrap(),
            "",
            0,
            POOL_TRANSPARENT,
        )
        .await
        .unwrap();
        let xt = from_xpub.transparent.unwrap();
        assert_eq!(addrs(&xt)[0], addrs(&ft)[0]);
        assert_eq!(xt.ivk.map(|k| k.serialize()), it.ivk.map(|k| k.serialize()));
    }

    async fn watch_account(db: &mut sqlx::SqliteConnection, key: String, name: &str) -> u32 {
        let na = NewAccount {
            icon: None,
            name: name.into(),
            restore: true,
            key,
            passphrase: None,
            fingerprint: None,
            aindex: 0,
            birth: Some(1),
            folder: String::new(),
            pools: Some(ALL_POOLS),
            use_internal: None,
            internal: false,
            hw: 0,
        };
        new_account(&NETWORK, db, &na).await.unwrap()
    }

    /// Sync finds an incoming-only account's notes with the same incoming
    /// keys as the full account's, but has no nullifier key for them and
    /// no internal scope at all.
    #[tokio::test]
    async fn an_incoming_only_account_syncs_with_the_full_accounts_incoming_keys() {
        use crate::db::{orchard_receiving_keys, sapling_receiving_keys};
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        let ufvk = usk().to_unified_full_viewing_key();
        let full = watch_account(&mut db, ufvk.encode(&NETWORK).unwrap(), "full").await;
        let uivk = ufvk.to_unified_incoming_viewing_key().encode(&NETWORK).unwrap();
        let incoming = watch_account(&mut db, uivk, "incoming").await;

        let (full_ivk, full_nk) = sapling_receiving_keys(&mut db, full, 0).await.unwrap().unwrap();
        let (ivk, nk) = sapling_receiving_keys(&mut db, incoming, 0).await.unwrap().unwrap();
        assert_eq!(ivk.to_repr(), full_ivk.to_repr());
        assert!(full_nk.is_some() && nk.is_none());
        assert!(sapling_receiving_keys(&mut db, full, 1).await.unwrap().is_some());
        assert!(sapling_receiving_keys(&mut db, incoming, 1).await.unwrap().is_none());

        let (full_ivk, full_nk) = orchard_receiving_keys(&mut db, full, 0).await.unwrap().unwrap();
        let (ivk, nk) = orchard_receiving_keys(&mut db, incoming, 0).await.unwrap().unwrap();
        assert_eq!(ivk.to_bytes(), full_ivk.to_bytes());
        assert!(full_nk.is_some() && nk.is_none());
        assert!(orchard_receiving_keys(&mut db, full, 1).await.unwrap().is_some());
        assert!(orchard_receiving_keys(&mut db, incoming, 1).await.unwrap().is_none());
    }

    /// The incoming key recovers the same diversifier index for a received
    /// note as the full key does, and none for an internal-scope note.
    #[test]
    fn incoming_keys_resolve_the_same_diversifier_indexes() {
        use crate::keys::{OrchardViewingKeys as OrchardAccountKeys, SaplingViewingKeys as SaplingAccountKeys};
        let ufvk = usk().to_unified_full_viewing_key();
        let (ua, di) = ufvk.default_address(UnifiedAddressRequest::AllAvailableKeys).unwrap();
        let di: u64 = di.try_into().unwrap();

        let dfvk = ufvk.sapling().unwrap().clone();
        let d = ua.sapling().unwrap().diversifier().0;
        let full = SaplingAccountKeys::Full(dfvk.clone());
        let incoming = SaplingAccountKeys::Incoming(dfvk.to_external_ivk());
        assert_eq!(full.diversifier_index(0, &d), Some(di as i64));
        assert_eq!(incoming.diversifier_index(0, &d), Some(di as i64));
        assert_eq!(incoming.diversifier_index(1, &d), None);

        let fvk = ufvk.orchard().unwrap().clone();
        let d = *ua.orchard().unwrap().diversifier().as_array();
        let full = OrchardAccountKeys::Full(fvk.clone());
        let incoming = OrchardAccountKeys::Incoming(fvk.to_ivk(orchard::keys::Scope::External));
        assert_eq!(full.diversifier_index(0, &d), Some(di as i64));
        assert_eq!(incoming.diversifier_index(0, &d), Some(di as i64));
        assert_eq!(incoming.diversifier_index(1, &d), None);
    }

    /// An incoming-only account shows the receiving addresses the full
    /// account shows, and has no change address to show.
    #[tokio::test]
    async fn an_incoming_only_account_shows_the_full_accounts_addresses() {
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        let ufvk = usk().to_unified_full_viewing_key();
        let full = watch_account(&mut db, ufvk.encode(&NETWORK).unwrap(), "full").await;
        let uivk = ufvk.to_unified_incoming_viewing_key().encode(&NETWORK).unwrap();
        let incoming = watch_account(&mut db, uivk, "incoming").await;

        let a = get_addresses(&NETWORK, &mut db, full, ALL_POOLS).await.unwrap();
        let b = get_addresses(&NETWORK, &mut db, incoming, ALL_POOLS).await.unwrap();
        assert!(a.taddr.is_some() && a.saddr.is_some() && a.oaddr.is_some() && a.ua.is_some());
        assert_eq!((a.taddr, a.saddr, a.oaddr, a.ua), (b.taddr, b.saddr, b.oaddr, b.ua));

        assert_eq!(
            get_account_full_address(&NETWORK, &mut db, full, 0, 0).await.unwrap(),
            get_account_full_address(&NETWORK, &mut db, incoming, 0, 0).await.unwrap()
        );
        assert!(get_account_full_address(&NETWORK, &mut db, full, 1, 0).await.is_ok());
        let err = get_account_full_address(&NETWORK, &mut db, incoming, 1, 0)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("no change address"), "{err}");
    }

    async fn stored_taddr(db: &mut sqlx::SqliteConnection, account: u32, scope: u32) -> Option<String> {
        sqlx::query_as::<_, (String,)>(
            "SELECT address FROM transparent_address_accounts
            WHERE account = ?1 AND scope = ?2
            AND dindex = (SELECT dindex FROM accounts WHERE id_account = ?1)",
        )
        .bind(account)
        .bind(scope)
        .fetch_optional(db)
        .await
        .unwrap()
        .map(|(a,)| a)
    }

    fn transparent_receiver(ua: &str) -> String {
        UnifiedAddress::decode(&NETWORK, ua)
            .unwrap()
            .transparent()
            .unwrap()
            .legacy()
            .unwrap()
            .encode(&NETWORK)
    }

    /// An incoming-only account gives the same new addresses as its full
    /// account, and every receiver changes each time (#1810).
    #[tokio::test]
    async fn new_addresses_of_an_incoming_only_account_match_its_full_account() {
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        let ufvk = usk().to_unified_full_viewing_key();
        let full = watch_account(&mut db, ufvk.encode(&NETWORK).unwrap(), "full").await;
        let uivk = ufvk.to_unified_incoming_viewing_key().encode(&NETWORK).unwrap();
        let incoming = watch_account(&mut db, uivk, "incoming").await;

        let mut previous = get_addresses(&NETWORK, &mut db, full, ALL_POOLS).await.unwrap();
        let mut skipped = false;
        for _ in 0..6 {
            for account in [full, incoming] {
                generate_next_dindex(&NETWORK, &mut db, account).await.unwrap();
            }
            let f = get_addresses(&NETWORK, &mut db, full, ALL_POOLS).await.unwrap();
            let i = get_addresses(&NETWORK, &mut db, incoming, ALL_POOLS).await.unwrap();
            assert_eq!(i.diversifier_index, f.diversifier_index);
            assert_eq!((&i.taddr, &i.saddr, &i.oaddr, &i.ua), (&f.taddr, &f.saddr, &f.oaddr, &f.ua));
            assert!(f.saddr.is_some() && f.saddr != previous.saddr);
            assert_ne!(f.oaddr, previous.oaddr);
            assert_ne!(f.taddr, previous.taddr);
            skipped |= f.diversifier_index > previous.diversifier_index + 1;
            previous = f;
        }
        assert!(skipped, "the seed has an index with no valid Sapling address in the range");
    }

    /// The address browser lists an incoming-only account's external
    /// addresses per pool, derived from its incoming keys, and nothing for
    /// the internal scope it cannot derive (#1568).
    #[tokio::test]
    async fn the_address_browser_lists_an_incoming_only_accounts_external_rows() {
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        let ufvk = usk().to_unified_full_viewing_key();
        let full = watch_account(&mut db, ufvk.encode(&NETWORK).unwrap(), "full").await;
        let uivk = ufvk.to_unified_incoming_viewing_key().encode(&NETWORK).unwrap();
        let incoming = watch_account(&mut db, uivk, "incoming").await;
        for account in [full, incoming] {
            generate_next_dindex(&NETWORK, &mut db, account).await.unwrap();
        }

        let rows_of = |rows: &[TAddressTxCount], scope: u8| -> Vec<(u8, u32, String)> {
            let mut v: Vec<_> = rows
                .iter()
                .filter(|r| r.scope == scope)
                .map(|r| (r.pool, r.dindex, r.address.clone()))
                .collect();
            v.sort();
            v
        };
        let full_rows = fetch_address_tx_count(&NETWORK, &mut db, full, false, ALL_POOLS)
            .await
            .unwrap();
        let incoming_rows = fetch_address_tx_count(&NETWORK, &mut db, incoming, false, ALL_POOLS)
            .await
            .unwrap();
        assert!(!rows_of(&full_rows, 1).is_empty(), "the full account lists its internal scope");
        assert!(rows_of(&incoming_rows, 1).is_empty(), "an incoming key cannot derive the internal scope");
        assert_eq!(
            rows_of(&incoming_rows, 0),
            rows_of(&full_rows, 0),
            "the external rows are the ones the full key gives"
        );
        assert!(
            [0u8, 1, 2].iter().all(|p| incoming_rows.iter().any(|r| r.pool == *p)),
            "every pool the account has is listed"
        );
    }

    /// The index of the Sapling change address comes from the internal key and
    /// can lie past the account's own. Its amounts are listed all the same.
    #[tokio::test]
    async fn sapling_change_past_the_accounts_index_is_listed() {
        use crate::sync::chain_log::{self, NoteRow, TransactionRow};
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        let ufvk = usk().to_unified_full_viewing_key().encode(&NETWORK).unwrap();
        let account = watch_account(&mut db, ufvk, "full").await;
        let past = get_account_dindex(&mut db, account).await.unwrap() as i64 + 5;
        let id_tx =
            chain_log::record_transaction(&mut db, account, &TransactionRow::chain(&[9], 100, 0))
                .await
                .unwrap()
                .unwrap();
        for (nullifier, value, diversifier_index) in [(&[1u8], 5000, Some(past)), (&[2], 300, None)] {
            chain_log::record_note(
                &mut db,
                account,
                &NoteRow {
                    id_tx,
                    height: 100,
                    pool: 1,
                    scope: Some(1),
                    nullifier,
                    value,
                    diversifier_index,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        }
        let stats = crate::db::fetch_shielded_slot_stats(&mut db, account).await.unwrap();
        let stats: Vec<_> = stats.iter().map(|s| (s.pool, s.scope, s.dindex, s.amount)).collect();
        assert_eq!(stats, [(1, 1, 0, 5300)]);
    }

    /// The full change address carries the transparent receiver of the
    /// requested scope, and the external one when the account has no
    /// internal row at its index (#1486).
    #[tokio::test]
    async fn the_full_change_address_takes_the_transparent_receiver_of_its_scope() {
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        let ufvk = usk().to_unified_full_viewing_key();
        let full = watch_account(&mut db, ufvk.encode(&NETWORK).unwrap(), "full").await;
        let external = stored_taddr(&mut db, full, 0).await.unwrap();
        let internal = stored_taddr(&mut db, full, 1).await.unwrap();
        assert_ne!(external, internal);

        let at_0 = get_account_full_address(&NETWORK, &mut db, full, 0, 0).await.unwrap();
        let at_1 = get_account_full_address(&NETWORK, &mut db, full, 1, 0).await.unwrap();
        assert_eq!(transparent_receiver(&at_0), external);
        assert_eq!(transparent_receiver(&at_1), internal);

        sqlx::query("DELETE FROM transparent_address_accounts WHERE account = ? AND scope = 1")
            .bind(full)
            .execute(&mut db)
            .await
            .unwrap();
        let at_1 = get_account_full_address(&NETWORK, &mut db, full, 1, 0).await.unwrap();
        assert_eq!(transparent_receiver(&at_1), external);
    }

    /// The paths that run without the user asking, the open-time backfill
    /// and the change-address builder, report a malformed row as an error
    /// naming the account rather than panicking (#1496).
    #[tokio::test]
    async fn a_malformed_row_is_an_error_at_open_and_in_the_change_address() {
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        let ufvk = usk().to_unified_full_viewing_key();
        let full = watch_account(&mut db, ufvk.encode(&NETWORK).unwrap(), "full").await;
        assert!(backfill_transparent_change_addresses(&NETWORK, &mut db).await.is_ok());

        sqlx::query("UPDATE transparent_accounts SET xvk = X'01' WHERE account = ?")
            .bind(full)
            .execute(&mut db)
            .await
            .unwrap();
        let err = backfill_transparent_change_addresses(&NETWORK, &mut db)
            .await
            .unwrap_err()
            .to_string();
        assert_eq!(err, format!("account {full}: invalid transparent xvk"));

        sqlx::query("UPDATE transparent_address_accounts SET address = 'nope' WHERE account = ?")
            .bind(full)
            .execute(&mut db)
            .await
            .unwrap();
        let err = get_account_full_address(&NETWORK, &mut db, full, 0, 0)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("invalid stored transparent address"), "{err}");
    }

    /// Creating an account from an incoming key stores the incoming key of
    /// each pool with the full key NULL, and never uses internal change.
    #[tokio::test]
    async fn an_incoming_only_account_is_stored_without_full_keys() {
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        let uivk = usk()
            .to_unified_full_viewing_key()
            .to_unified_incoming_viewing_key()
            .encode(&NETWORK)
            .unwrap();
        let na = NewAccount {
            icon: None,
            name: "watch".into(),
            restore: true,
            key: uivk,
            passphrase: None,
            fingerprint: None,
            aindex: 0,
            birth: Some(1),
            folder: String::new(),
            pools: Some(ALL_POOLS),
            use_internal: None,
            internal: false,
            hw: 0,
        };
        let account = new_account(&NETWORK, &mut db, &na).await.unwrap();

        let dindex = get_account_dindex(&mut db, account).await.unwrap();
        let t = crate::db::select_account_transparent(&mut db, account, dindex)
            .await
            .unwrap();
        assert!(t.xsk.is_none() && t.xvk.is_none() && t.ivk.is_some());
        let s = crate::db::select_account_sapling(&NETWORK, &mut db, account)
            .await
            .unwrap();
        assert!(s.xsk.is_none() && s.xvk.is_none() && s.ivk.is_some() && s.address.is_some());
        let o = crate::db::select_account_orchard(&mut db, account).await.unwrap();
        assert!(o.xsk.is_none() && o.xvk.is_none() && o.ivk.is_some());

        let (use_internal,): (bool,) =
            sqlx::query_as("SELECT use_internal FROM accounts WHERE id_account = ?")
                .bind(account)
                .fetch_one(&mut db)
                .await
                .unwrap();
        assert!(!use_internal, "an incoming-only account never uses internal change");
        assert!(crate::db::is_incoming_only(&mut db, account).await.unwrap());
        let listed = crate::db::list_accounts(&mut db, 0).await.unwrap();
        assert!(listed.iter().find(|a| a.id == account).unwrap().incoming_only);
        let (external, internal): (i64, i64) = sqlx::query_as(
            "SELECT SUM(scope = 0), SUM(scope = 1) FROM transparent_address_accounts
             WHERE account = ?",
        )
        .bind(account)
        .fetch_one(&mut db)
        .await
        .unwrap();
        assert!(external >= 1);
        assert_eq!(internal, 0, "no internal chain to derive from");
    }

    #[tokio::test]
    async fn seed_derivation_covers_requested_pools() {
        let keys = seed_keys(ALL_POOLS).await;
        let seed = keys.seed.as_ref().unwrap();
        assert_eq!(seed.mnemonic, MNEMONIC);
        assert_eq!(seed.aindex, 0);

        let t = keys.transparent.as_ref().unwrap();
        assert!(t.sk.is_some() && t.vk.is_some());
        assert_eq!(t.addresses[0].dindex, 0);
        assert_eq!(t.addresses.last().unwrap().dindex, keys.dindex);
        assert!(t.addresses.iter().all(|a| a.sk.is_some()));
        let distinct: std::collections::HashSet<u32> =
            t.addresses.iter().map(|a| a.dindex).collect();
        assert_eq!(distinct.len(), t.addresses.len());

        let s = keys.sapling.as_ref().unwrap();
        assert!(s.sk.is_some());
        assert_eq!(
            s.address,
            derive_sapling_address(&NETWORK, s.vk.as_ref().unwrap(), keys.dindex)
        );
        assert!(keys.orchard.as_ref().unwrap().sk.is_some());

        let keys = seed_keys(POOL_SAPLING).await;
        assert!(keys.transparent.is_none());
        assert!(keys.sapling.is_some());
        assert!(keys.orchard.is_none());

        let keys = seed_keys(POOL_IRONWOOD).await;
        assert!(keys.orchard.is_some());
    }

    #[tokio::test]
    async fn ufvk_derivation_matches_seed_derivation() {
        let from_seed = seed_keys(ALL_POOLS).await;
        let ufvk = usk().to_unified_full_viewing_key().encode(&NETWORK).unwrap();
        let source = classify_key(&NETWORK, HwKind::Software, &ufvk).unwrap();
        let from_ufvk = derive_account_keys(&NETWORK, source, "", 0, ALL_POOLS)
            .await
            .unwrap();

        assert!(from_ufvk.seed.is_none());
        assert_eq!(from_ufvk.dindex, from_seed.dindex);

        let (st, ut) = (
            from_seed.transparent.unwrap(),
            from_ufvk.transparent.unwrap(),
        );
        assert!(ut.sk.is_none() && ut.vk.is_some());
        let addrs = |t: &TransparentKeys| -> Vec<(u32, String)> {
            t.addresses.iter().map(|a| (a.dindex, a.address.clone())).collect()
        };
        assert_eq!(addrs(&st), addrs(&ut));
        assert!(ut.addresses.iter().all(|a| a.sk.is_none()));

        let (ss, us) = (from_seed.sapling.unwrap(), from_ufvk.sapling.unwrap());
        assert!(us.sk.is_none());
        assert_eq!(ss.address, us.address);
        assert_eq!(ss.vk.unwrap().to_bytes(), us.vk.unwrap().to_bytes());

        let (so, uo) = (from_seed.orchard.unwrap(), from_ufvk.orchard.unwrap());
        assert!(uo.sk.is_none());
        assert_eq!(so.vk.unwrap().to_bytes(), uo.vk.unwrap().to_bytes());
    }

    #[tokio::test]
    async fn ledger_sources_are_not_software_derivable() {
        assert!(
            derive_account_keys(&NETWORK, KeySource::OfficialDevice, "", 0, ALL_POOLS)
                .await
                .is_err()
        );
    }

    /// The regtest parameters `Coin::network` uses for coin 2.
    fn regtest() -> Network {
        use zcash_protocol::consensus::{BlockHeight, NetworkUpgrade};
        use zcash_protocol::local_consensus::LocalNetwork;
        Network::Regtest(
            LocalNetwork::new(&[
                (NetworkUpgrade::Nu6_2, BlockHeight::from_u32(1)),
                (NetworkUpgrade::Nu6_3, BlockHeight::from_u32(250)),
                (NetworkUpgrade::Nu7, BlockHeight::from_u32(300)),
            ])
            .expect("the heights are in activation order"),
        )
    }

    /// Prints the key vectors committed in `tests/tests/test_key_import.py`:
    /// the key types the classifier accepts but the GraphQL API cannot
    /// export, derived from [`MNEMONIC`] on regtest, with the addresses their
    /// imports must show. The unified keys are exported live by that test.
    /// Regenerate with
    /// `cargo test print_key_import_vectors -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn print_key_import_vectors() {
        use crate::bip38::{export_tsk, TSecretKey};

        let network = regtest();
        let seed = bip39::Mnemonic::from_str(MNEMONIC).unwrap().to_seed("");
        let coin = network.coin_type();
        let xpub_at = |path: &str| {
            ExtendedPrivateKey::<SecretKey>::derive_from_path(&seed, &path.parse().unwrap())
                .unwrap()
                .public_key()
                .to_extended_key(Prefix::XPUB)
                .to_string()
        };
        let xprv = ExtendedPrivateKey::<SecretKey>::derive_from_path(
            &seed,
            &format!("m/44'/{coin}'/0'").parse().unwrap(),
        )
        .unwrap();
        println!("MNEMONIC = {MNEMONIC:?}");
        println!("XPRV = {:?}", xprv.to_extended_key(Prefix::XPRV).to_string());
        println!(
            "XPUB_ACCOUNT = {:?}",
            xprv.public_key().to_extended_key(Prefix::XPUB).to_string()
        );
        println!("XPUB_EXTERNAL = {:?}", xpub_at(&format!("m/44'/{coin}'/0'/0")));
        println!("XPUB_CHANGE = {:?}", xpub_at(&format!("m/44'/{coin}'/0'/1")));

        let usk = UnifiedSpendingKey::from_seed(&network, &seed, AccountId::ZERO).unwrap();
        let tsk = usk.transparent().unwrap();
        let tvk = tsk.to_account_pubkey();
        let sk0: [u8; 32] = derive_transparent_sk(tsk, 0, 0).unwrap().try_into().unwrap();
        let sk0 = SecretKey::from_secret_bytes(sk0).unwrap();
        println!("WIF_COMPRESSED = {:?}", export_tsk(&TSecretKey(sk0, false)));
        println!("WIF_UNCOMPRESSED = {:?}", export_tsk(&TSecretKey(sk0, true)));
        let (pk0, t0) = derive_transparent_address(&tvk, 0, 0, false).unwrap();
        let (_, t0_uncompressed) = derive_transparent_address(&tvk, 0, 0, true).unwrap();
        println!(
            "ZPK = {:?}",
            bech32::encode::<bech32::Bech32>(bech32::Hrp::parse("zpk").unwrap(), &pk0).unwrap()
        );
        println!("T0_ADDRESS = {:?}", t0.encode(&network));
        println!("T0_UNCOMPRESSED_ADDRESS = {:?}", t0_uncompressed.encode(&network));

        let sxsk = usk.sapling().unwrap();
        println!(
            "SAPLING_SK = {:?}",
            zcash_keys::encoding::encode_extended_spending_key(
                zcash_keys::constants::hrp_sapling_extended_spending_key(network.network_type()),
                sxsk,
            )
        );
        println!(
            "SAPLING_VK = {:?}",
            zcash_keys::encoding::encode_extended_full_viewing_key(
                zcash_keys::constants::hrp_sapling_extended_full_viewing_key(network.network_type()),
                &sxsk.to_extended_full_viewing_key(),
            )
        );
        let (_, sapling_default) = sxsk.to_diversifiable_full_viewing_key().default_address();
        println!("SAPLING_ADDRESS = {:?}", sapling_default.encode(&network));
        // Mainnet encoding of the same key: refused on regtest.
        println!(
            "SAPLING_SK_MAINNET = {:?}",
            zcash_keys::encoding::encode_extended_spending_key(
                zcash_keys::constants::hrp_sapling_extended_spending_key(Network::Main.network_type()),
                sxsk,
            )
        );

        let keys = derive_account_keys(&network, KeySource::Seed(MNEMONIC.to_string()), "", 0, ALL_POOLS)
            .await
            .unwrap();
        println!("SEED_DINDEX = {}", keys.dindex);
        for a in &keys.transparent.as_ref().unwrap().addresses {
            println!("SEED_T{} = {:?}", a.dindex, a.address);
        }
        println!("SEED_SAPLING_ADDRESS = {:?}", keys.sapling.as_ref().unwrap().address);
        let (ua, _) = usk
            .to_unified_full_viewing_key()
            .default_address(UnifiedAddressRequest::AllAvailableKeys)
            .unwrap();
        println!("SEED_UA = {:?}", ua.encode(&network));

        let zondax = derive_zondax_seed_keys(&network, MNEMONIC, 0, POOL_SAPLING)
            .await
            .unwrap();
        println!(
            "ZONDAX_SAPLING_ADDRESS = {:?}",
            zondax.sapling.as_ref().unwrap().address
        );
    }
}

pub fn derive_transparent_sk(tsk: &AccountPrivKey, scope: u32, dindex: u32) -> Result<Vec<u8>> {
    let scope = scope.transparent_scope()?;
    let child = NonHardenedChildIndex::from_index(dindex)
        .ok_or_else(|| anyhow!("transparent child index {dindex} is hardened"))?;
    let tsk = tsk
        .derive_secret_key(scope, child)
        .map_err(|error| anyhow!("cannot derive the transparent key at {dindex}: {error:?}"))?
        .to_bytes();
    Ok(tsk.to_vec())
}

pub fn derive_transparent_address(
    tvk: &AccountPubKey,
    scope: u32,
    dindex: u32,
    uncompressed: bool,
) -> Result<(Vec<u8>, TransparentAddress)> {
    let sindex = TransparentKeyScope::custom(scope).unwrap();
    let pk = tvk
        .derive_address_pubkey(sindex, NonHardenedChildIndex::from_index(dindex).unwrap())
        .unwrap();
    let tpk = if uncompressed {
        pk.serialize_uncompressed().to_vec()
    } else {
        pk.serialize().to_vec()
    };
    let pkh: [u8; 20] = Ripemd160::digest(Sha256::digest(&tpk)).into();
    let addr = TransparentAddress::PublicKeyHash(pkh);
    Ok((tpk, addr))
}

pub async fn get_account_seed(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<Option<Seed>> {
    let seed = sqlx::query("SELECT seed, passphrase, aindex FROM accounts WHERE id_account = ?")
        .bind(account)
        .map(|row: SqliteRow| {
            let mnemonic: Option<String> = row.get(0);
            let phrase: Option<String> = row.get(1);
            let aindex: u32 = row.get(2);
            let phrase = phrase.unwrap_or_default();
            mnemonic.map(|mnemonic| Seed {
                mnemonic,
                phrase,
                aindex,
            })
        })
        .fetch_optional(&mut *connection)
        .await?
        .ok_or_else(|| anyhow!("account {account} not found"))?;
    Ok(seed)
}

pub async fn get_sapling_sk(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<Option<ExtendedSpendingKey>> {
    let sk = sqlx::query("SELECT xsk FROM sapling_accounts WHERE account = ?")
        .bind(account)
        .map(|row: SqliteRow| {
            let sk: Option<Vec<u8>> = row.get(0);
            sk.map(|sk| ExtendedSpendingKey::read(&*sk).unwrap())
        })
        .fetch_optional(connection)
        .await?;

    Ok(sk.flatten())
}

pub async fn get_sapling_vk(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<Option<DiversifiableFullViewingKey>> {
    // NULL for an incoming-only account, which has no full key.
    let vk = sqlx::query("SELECT xvk FROM sapling_accounts WHERE account = ?")
        .bind(account)
        .map(|row: SqliteRow| {
            let vk: Option<Vec<u8>> = row.get(0);
            vk.map(|vk| DiversifiableFullViewingKey::from_bytes(&vk.try_into().unwrap()).unwrap())
        })
        .fetch_optional(&mut *connection)
        .await?;

    Ok(vk.flatten())
}

pub async fn get_sapling_address(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<Option<PaymentAddress>> {
    let address = sqlx::query("SELECT address FROM sapling_accounts WHERE account = ?")
        .bind(account)
        .map(|row: SqliteRow| {
            let address: String = row.get(0);
            PaymentAddress::decode(network, &address).unwrap()
        })
        .fetch_optional(&mut *connection)
        .await?;

    Ok(address)
}

pub async fn get_sapling_note(
    connection: &mut SqliteConnection,
    id: u32,
    height: u32,
    dfvk: &DiversifiableFullViewingKey,
    edge: &FragmentAuthPath,
    empty_roots: &AuthPath,
) -> Result<(sapling_crypto::Note, u32, sapling_crypto::MerklePath)> {
    let r = sqlx::query(
        "SELECT position, diversifier, value, rcm, witness, scope FROM notes
        JOIN witnesses w ON notes.id_note = w.note
        WHERE id_note = ? AND w.height = ?",
    )
    .bind(id)
    .bind(height)
    .map(|row: SqliteRow| {
        let position: u32 = row.get(0);
        let diversifier: Vec<u8> = row.get(1);
        let value: u64 = row.get::<i64, _>(2) as u64;
        let rcm: Vec<u8> = row.get(3);
        let witness: Vec<u8> = row.get(4);
        let scope: u32 = row.get(5);

        let diversifier = sapling_crypto::Diversifier(diversifier.try_into().unwrap());
        let fvk = sapling_dfvk_to_fvk(scope, dfvk);
        let recipient = fvk.vk.to_payment_address(diversifier).unwrap();

        let value = sapling_crypto::value::NoteValue::from_raw(value);

        let rseed =
            sapling_crypto::Rseed::BeforeZip212(Fr::from_bytes(&rcm.try_into().unwrap()).unwrap());

        let note = sapling_crypto::Note::from_parts(recipient, value, rseed);

        let (witness, _) = bincode::decode_from_slice::<Witness, _>(&witness, legacy()).unwrap();

        let auth_path = witness.build_auth_path(edge, empty_roots).unwrap();
        let mut mp = vec![];
        for i in 0..MERKLE_DEPTH as usize {
            mp.push(sapling_crypto::Node::from_bytes(auth_path.0[i]).unwrap());
        }

        assert_eq!(position, witness.position);
        let merkle_path =
            sapling_crypto::MerklePath::from_parts(mp, (witness.position as u64).into()).unwrap();

        (note, scope, merkle_path)
    })
    .fetch_one(connection)
    .await
    .context("retrieve sinput")?;

    Ok(r)
}

pub async fn get_orchard_sk(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<Option<orchard::keys::SpendingKey>> {
    let sk = sqlx::query("SELECT xsk FROM orchard_accounts WHERE account = ?")
        .bind(account)
        .map(|row: SqliteRow| {
            let sk: Option<Vec<u8>> = row.get(0);
            sk.map(|sk| orchard::keys::SpendingKey::from_bytes(sk.try_into().unwrap()).unwrap())
        })
        .fetch_optional(&mut *connection)
        .await?;

    Ok(sk.flatten())
}

pub async fn get_orchard_vk(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<Option<orchard::keys::FullViewingKey>> {
    // NULL for an incoming-only account, which has no full key.
    let vk = sqlx::query("SELECT xvk FROM orchard_accounts WHERE account = ?")
        .bind(account)
        .map(|row: SqliteRow| {
            let fvk: Option<Vec<u8>> = row.get(0);
            fvk.map(|fvk| orchard::keys::FullViewingKey::read(&*fvk).unwrap())
        })
        .fetch_optional(&mut *connection)
        .await?;

    Ok(vk.flatten())
}

pub async fn get_orchard_note(
    connection: &mut SqliteConnection,
    id: u32,
    witness_height: u32,
    ovk: &orchard::keys::FullViewingKey,
    eo: &FragmentAuthPath,
    ero: &AuthPath,
    note_version: NoteVersion,
    rewind_to_position: Option<u32>,
) -> Result<(orchard::Note, orchard::tree::MerklePath)> {
    let (scope, position, diversifier, value, rcm, rho, witness, asset_base) = sqlx::query(
        "SELECT scope, position, diversifier, value, rcm, rho, witness,
                COALESCE(a.asset_base, X'0000000000000000000000000000000000000000000000000000000000000000') as asset_base
         FROM notes
         JOIN witnesses w ON notes.id_note = w.note
         LEFT JOIN assets a ON notes.id_asset = a.id_asset
         WHERE id_note = ? AND w.height = ?",
    )
    .bind(id)
    .bind(witness_height)
    .map(|row: SqliteRow| {
        let scope: Option<u8> = row.get(0);
        let position: u32 = row.get(1);
        let diversifier: Vec<u8> = row.get(2);
        let value: u64 = row.get::<i64, _>(3) as u64;
        let rcm: Vec<u8> = row.get(4);
        let rho: Vec<u8> = row.get(5);
        let witness: Vec<u8> = row.get(6);
        let asset_base: Vec<u8> = row.get(7);
        (scope, position, diversifier, value, rcm, rho, witness, asset_base)
    })
    .fetch_one(connection)
    .await
    .context("retrieve oinput")?;

    let scope = scope.unwrap_or(0);
    anyhow::ensure!(scope <= 1, "Invalid Orchard note scope {scope}");
    let scope = scope.orchard_scope();
    let (witness, _) = bincode::decode_from_slice::<Witness, _>(&witness, legacy())
        .context("decode Orchard witness")?;
    let witness = match rewind_to_position {
        Some(position) => {
            anyhow::ensure!(
                witness.position <= position,
                "Note position {} is after anchor edge position {position}",
                witness.position,
            );
            witness.rewind(position)
        }
        None => witness,
    };
    let rho = Rho::from_bytes(
        &rho.try_into()
            .map_err(|_| anyhow::anyhow!("Invalid rho length"))?,
    )
    .into_option()
    .context("Invalid Orchard rho")?;

    let diversifer = orchard::keys::Diversifier::from_bytes(
        diversifier
            .try_into()
            .map_err(|_| anyhow::anyhow!("Invalid diversifier length"))?,
    );
    let recipient = ovk.address(diversifer, scope);
    let value = NoteValue::from_raw(value);
    let rseed = RandomSeed::from_bytes(
        rcm.try_into()
            .map_err(|_| anyhow::anyhow!("Invalid rseed length"))?,
        &rho,
    )
    .into_option()
    .context("Invalid Orchard rseed")?;
    let zec_asset_base = [0u8; 32];
    let asset_base = if asset_base == zec_asset_base {
        AssetBase::zatoshi()
    } else {
        AssetBase::from_bytes(
            &asset_base
                .try_into()
                .map_err(|_| anyhow::anyhow!("Invalid asset base length"))?,
        )
        .into_option()
        .context("Invalid Orchard asset base")?
    };
    let note = Note::from_parts(recipient, value, asset_base, rho, rseed, note_version)
        .into_option()
        .context("Invalid Orchard note")?;

    anyhow::ensure!(
        witness.position == position,
        "Orchard witness position does not match note"
    );
    let auth_path = witness
        .build_auth_path(eo, ero)
        .context("build Orchard authentication path")?;
    let auth_path = auth_path
        .0
        .iter()
        .map(|a| {
            MerkleHashOrchard::from_bytes(a)
                .into_option()
                .context("Invalid Orchard witness sibling")
        })
        .collect::<Result<Vec<_>>>()?;
    let auth_path: [MerkleHashOrchard; MERKLE_DEPTH as usize] = auth_path
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid Orchard authentication path length"))?;
    let merkle_path = orchard::tree::MerklePath::from_parts(witness.position, auth_path);

    Ok((note, merkle_path))
}

pub async fn get_birth_height(connection: &mut SqliteConnection, account: u32) -> Result<u32> {
    let (birth,): (u32,) = sqlx::query_as("SELECT birth FROM accounts WHERE id_account = ?")
        .bind(account)
        .fetch_optional(connection)
        .await?
        .ok_or_else(|| anyhow!("account {account} not found"))?;

    Ok(birth)
}

pub async fn get_account_full_address(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    scope: u8,
    hw: u8,
) -> Result<String> {
    // The receiver of the requested scope. An account with no row at that
    // scope (an account converted from a Zondax Ledger device registers
    // index 0 of the external chain and nothing else) falls back to the external one (#1486).
    let taddress = sqlx::query(
        "SELECT ta.address FROM transparent_address_accounts ta
        JOIN accounts a ON ta.account = a.id_account AND ta.dindex = a.dindex
        WHERE ta.account = ?1 AND ta.scope IN (0, ?2)
        ORDER BY ta.scope = ?2 DESC
        LIMIT 1",
    )
    .bind(account)
    .bind(scope)
    .map(|row: SqliteRow| {
        let taddress: String = row.get(0);
        TransparentAddress::decode(network, &taddress)
            .map_err(|e| anyhow!("invalid stored transparent address for account {account}: {e}"))
    })
    .fetch_optional(&mut *connection)
    .await?
    .transpose()?;

    let saddress = sqlx::query(
        "SELECT sa.xvk, sa.address, a.dindex FROM sapling_accounts sa
        JOIN accounts a ON sa.account = a.id_account AND sa.account = ?",
    )
    .bind(account)
    .map(|row: SqliteRow| -> Result<PaymentAddress, anyhow::Error> {
        let xvk: Option<Vec<u8>> = row.get(0);
        let address: String = row.get(1);
        let _dindex: u32 = row.get(2);
        if scope == 1 && hw == 0 {
            // we do not need to derive a diversified change address
            // since they are not exposed to the user
            let xvk = xvk.ok_or_else(|| {
                anyhow!("account {account} sees incoming payments only: it has no change address")
            })?;
            let fvk = DiversifiableFullViewingKey::from_bytes(
                &xvk.try_into()
                    .map_err(|_| anyhow!("invalid sapling xvk length for account {account}"))?,
            )
            .ok_or_else(|| anyhow!("invalid sapling xvk for account {account}"))?;
            let (_, pa) = fvk.change_address();
            Ok(pa)
        } else {
            PaymentAddress::decode(network, &address)
                .map_err(|e| anyhow!("invalid stored sapling address for account {account}: {e}"))
        }
    })
    .fetch_optional(&mut *connection)
    .await?
    .transpose()?;

    let oaddress = sqlx::query(
        "SELECT a.dindex, oa.xvk, oa.ivk FROM orchard_accounts oa
        JOIN accounts a ON oa.account = a.id_account AND oa.account = ?",
    )
    .bind(account)
    .map(|row: SqliteRow| -> Result<orchard::Address> {
        let dindex: u32 = row.get(0);
        let xvk: Option<Vec<u8>> = row.get(1);
        let ivk: Option<Vec<u8>> = row.get(2);
        match (xvk, ivk) {
            (Some(xvk), _) => {
                Ok(FullViewingKey::read(&*xvk)?.address_at(dindex, scope.orchard_scope()))
            }
            // An incoming-only account: external addresses only.
            (None, Some(ivk)) if scope == 0 => Ok(orchard::keys::IncomingViewingKey::from_bytes(
                &key_bytes(account, "orchard ivk", ivk)?,
            )
            .into_option()
            .ok_or_else(|| invalid_key(account, "orchard ivk"))?
            .address_at(dindex)),
            _ => Err(anyhow!(
                "account {account} sees incoming payments only: it has no change address"
            )),
        }
    })
    .fetch_optional(connection)
    .await?
    .transpose()?;

    let address = match (taddress, saddress, oaddress) {
        (Some(taddress), None, None) => taddress.encode(network),
        _ => {
            let ua =
                UnifiedAddress::from_receivers(oaddress, saddress, taddress, None, None).unwrap();
            ua.encode(network)
        }
    };

    Ok(address)
}

/// Whether `dindex` can be a receiving index of an account with the Sapling
/// keys `skeys`: the indexes with no valid Sapling address are skipped, and
/// none is for an account without such keys.
pub fn is_receiving_index(skeys: Option<&SaplingViewingKeys>, dindex: u32) -> bool {
    skeys.is_none_or(|keys| keys.find_address(dindex).is_some_and(|(found, _)| found == dindex))
}

/// Move the account to its first receiving index at or after `from`, and
/// return it. The stored Sapling address moves with the index, whether the
/// account has the full key or the incoming one (#1810). Run it in a
/// transaction; the caller stores the transparent addresses at the index.
pub async fn set_receiving_index(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    from: u32,
) -> Result<u32> {
    let dindex = match sapling_viewing_keys(connection, account).await? {
        Some(keys) => {
            let (dindex, address) = keys
                .find_address(from)
                .ok_or_else(|| anyhow!("account {account} has no sapling address from index {from}"))?;
            sqlx::query("UPDATE sapling_accounts SET address = ?2 WHERE account = ?1")
                .bind(account)
                .bind(address.encode(network))
                .execute(&mut *connection)
                .await?;
            dindex
        }
        // without sapling, any dindex is ok
        None => from,
    };
    update_dindex(connection, account, dindex, false).await?;
    Ok(dindex)
}

/// Store the account's transparent receiving address at `dindex`, with its
/// change address when the account uses internal change. Nothing for an
/// account with no key to derive them from.
pub async fn store_receiving_transparent_address(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    dindex: u32,
) -> Result<()> {
    if let Some(source) = TransparentKeySource::try_load(network, connection, account).await? {
        ensure_transparent_address(connection, network, &source, account, 0, dindex).await?;
        ensure_internal_change_address(network, connection, account, dindex).await?;
    }
    Ok(())
}

pub async fn generate_next_dindex(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<u32> {
    // Reads the keys and dindex before it updates them: taken for writing,
    // so a sync holding the write lock is waited out, not failed on (#1458).
    let mut db_tx = begin_immediate(connection).await?;
    let dindex = get_account_dindex(&mut db_tx, account).await?;
    let dindex = set_receiving_index(network, &mut db_tx, account, dindex + 1).await?;
    store_receiving_transparent_address(network, &mut db_tx, account, dindex).await?;
    // The post-quantum address moves with the others, but by one key index:
    // it has no index to skip (#1751).
    advance_pq_address(network, &mut db_tx, account).await?;
    db_tx.commit().await?;

    Ok(dindex)
}

pub(crate) async fn get_transparent_keys(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<(Option<AccountPrivKey>, Option<AccountPubKey>)> {
    #[allow(clippy::type_complexity)]
    let tkeys: Option<(Option<Vec<u8>>, Option<Vec<u8>>)> =
        sqlx::query_as("SELECT xsk, xvk FROM transparent_accounts WHERE account = ?")
            .bind(account)
            .fetch_optional(&mut *connection)
            .await?;
    let Some((xsk, xvk)) = tkeys else {
        return Ok((None, None));
    };
    // Decoded after the fetch so a blob that is not a key is an error
    // naming the account, not a panic (#1496).
    let xsk = xsk
        .map(|xsk| AccountPrivKey::from_bytes(&xsk).ok_or_else(|| invalid_key(account, "transparent xsk")))
        .transpose()?;
    let xvk = xvk.map(|xvk| transparent_xvk(account, xvk)).transpose()?;
    Ok((xsk, xvk))
}

/// The stored transparent address that receives a transaction's transparent
/// change: the account's change-scope address at the current dindex. Pairs are
/// materialized together when addresses are derived, so a missing row is a
/// pairing-invariant violation and is surfaced as an error rather than derived.
pub async fn transparent_change_address(
    connection: &mut SqliteConnection,
    account: u32,
    use_internal: bool,
    dindex: u32,
) -> Result<String> {
    let scope: u32 = if use_internal { 1 } else { 0 };
    let kind = if use_internal { "change" } else { "external" };
    let address = stored_transparent_address(connection, account, scope, dindex).await?;
    address.ok_or_else(|| {
        anyhow!(
            "no stored {kind} transparent address at dindex {dindex} for account {account}; \
             generate a new address set or resync to materialize the change-address pair"
        )
    })
}

/// The stored post-quantum address that receives the transparent change of a
/// transaction spending a post-quantum coin: the account's receiving one at
/// its current post-quantum index, the one the Receive page shows, which is
/// not the index of its other addresses (#1751). ZIP 333's "Initial
/// restrictions" forbid deriving an internal-scope post-quantum key and make a
/// wallet pay such change to an issued external one of the spending account.
/// The address is stored when the wallet opens, so a missing row is an error.
pub async fn pq_change_address(connection: &mut SqliteConnection, account: u32) -> Result<String> {
    let pqindex = crate::db::get_account_pqindex(connection, account).await?;
    let address = stored_transparent_address(
        connection,
        account,
        crate::transparent_keys::PQ_SCOPE,
        pqindex,
    )
    .await?;
    address.ok_or_else(|| {
        anyhow!(
            "no stored post-quantum address at index {pqindex} for account {account}; \
             reopen the wallet to store it"
        )
    })
}

async fn stored_transparent_address(
    connection: &mut SqliteConnection,
    account: u32,
    scope: u32,
    dindex: u32,
) -> Result<Option<String>> {
    let address = sqlx::query(
        "SELECT address FROM transparent_address_accounts
        WHERE account = ?1 AND scope = ?2 AND dindex = ?3",
    )
    .bind(account)
    .bind(scope)
    .bind(dindex)
    .map(|row: SqliteRow| row.get(0))
    .fetch_optional(&mut *connection)
    .await?;
    Ok(address)
}

/// Derive and store the transparent address at (scope, dindex) when missing.
/// Ensure the internal (scope 1) change counterpart of external index `dindex`
/// exists for accounts that use internal change. Returns whether a new row was
/// inserted.
pub async fn ensure_internal_change_address(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    dindex: u32,
) -> Result<bool> {
    let (use_internal,): (bool,) =
        sqlx::query_as("SELECT use_internal FROM accounts WHERE id_account = ?")
            .bind(account)
            .fetch_optional(&mut *connection)
            .await?
            .ok_or_else(|| anyhow!("account {account} not found"))?;
    if !use_internal {
        return Ok(false);
    }
    let source = TransparentKeySource::load(network, connection, account).await?;
    ensure_transparent_address(connection, network, &source, account, 1, dindex).await
}

/// Materialize the internal (change) counterpart of every stored external
/// transparent address for accounts that use internal change. Idempotent; run
/// at database open to reconcile databases that predate change-address pairing.
pub async fn backfill_transparent_change_addresses(
    network: &Network,
    connection: &mut SqliteConnection,
) -> Result<usize> {
    let mut added = 0;
    let accounts: Vec<u32> = sqlx::query(
        "SELECT a.id_account FROM accounts a
        WHERE a.use_internal = 1 AND EXISTS (
            SELECT 1 FROM transparent_address_accounts ta
            WHERE ta.account = a.id_account AND ta.scope = 0)",
    )
    .map(|row: SqliteRow| row.get(0))
    .fetch_all(&mut *connection)
    .await?;
    for account in accounts {
        added += backfill_account_transparent_change_addresses(network, connection, account).await?;
    }
    Ok(added)
}

/// Clear the internal change flag of accounts whose key has no change chain.
/// Older versions, the account editor and backups could set it. These accounts
/// have no internal keys or addresses, so nothing they scan changes and sync
/// stays as it is. Idempotent; run at database open. Returns the accounts fixed.
pub async fn clear_unusable_use_internal(connection: &mut SqliteConnection) -> Result<u64> {
    let result = sqlx::query(
        "UPDATE accounts SET use_internal = 0
        WHERE use_internal = 1 AND hw = 0 AND (
            EXISTS(SELECT 1 FROM transparent_accounts k WHERE k.account = id_account
                AND k.xvk IS NULL AND (k.ivk IS NOT NULL OR k.xsk IS NULL))
            OR EXISTS(SELECT 1 FROM sapling_accounts k WHERE k.account = id_account
                AND k.xvk IS NULL AND k.ivk IS NOT NULL)
            OR EXISTS(SELECT 1 FROM orchard_accounts k WHERE k.account = id_account
                AND k.xvk IS NULL AND k.ivk IS NOT NULL))",
    )
    .execute(connection)
    .await?;
    Ok(result.rows_affected())
}

/// Materialize missing internal change addresses for one account.
pub async fn backfill_account_transparent_change_addresses(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<usize> {
    // Only software keys: a device may not be connected when this runs.
    let source = match TransparentKeySource::try_load(network, connection, account).await? {
        Some(source) if source.is_software() => source,
        _ => return Ok(0),
    };
    let (use_internal,): (bool,) =
        sqlx::query_as("SELECT use_internal FROM accounts WHERE id_account = ?")
            .bind(account)
            .fetch_optional(&mut *connection)
            .await?
            .ok_or_else(|| anyhow!("account {account} not found"))?;
    if !use_internal {
        return Ok(0);
    }
    let indexes: Vec<u32> = sqlx::query(
        "SELECT dindex FROM transparent_address_accounts WHERE account = ? AND scope = 0",
    )
    .bind(account)
    .map(|row: SqliteRow| row.get(0))
    .fetch_all(&mut *connection)
    .await?;
    let mut added = 0;
    for dindex in indexes {
        if ensure_transparent_address(connection, network, &source, account, 1, dindex).await? {
            added += 1;
        }
    }
    Ok(added)
}

pub async fn get_addresses(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    ua_pools: u8,
) -> Result<Addresses> {
    // One snapshot for the four reads: a rotation (generate_next_dindex,
    // under BEGIN IMMEDIATE) that commits between them would otherwise
    // mix the stored Sapling address of one generation with the index of
    // the previous one (#1555).
    let mut tx = connection.begin().await?;
    let dindex = crate::db::get_account_dindex(&mut tx, account).await?;
    let diversifier_index = dindex;

    let tkeys = crate::db::select_account_transparent(&mut tx, account, dindex).await?;
    let skeys = crate::db::select_account_sapling(network, &mut tx, account).await?;
    let okeys = crate::db::select_account_orchard(&mut tx, account).await?;
    // The post-quantum address has its own key index (#1751).
    let pq_index = crate::db::get_account_pqindex(&mut tx, account).await?;
    let pq: Option<(String,)> = sqlx::query_as(
        "SELECT address FROM transparent_address_accounts
        WHERE account = ? AND scope = ? AND dindex = ?",
    )
    .bind(account)
    .bind(crate::transparent_keys::PQ_SCOPE)
    .bind(pq_index)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    // An incoming-only account derives its receiving addresses from its
    // incoming keys; they are the ones the full key would give.
    let taddr = match (&tkeys.xvk, &tkeys.ivk) {
        (Some(xvk), _) => Some(derive_transparent_address(xvk, 0, dindex, false)?.1),
        (None, Some(ivk)) => Some(derive_transparent_address_from_ivk(ivk, dindex)?.1),
        (None, None) => None,
    };

    let dindex = dindex as u64;
    let saddr = skeys.address;
    let oaddr = match (&okeys.xvk, &okeys.ivk) {
        (Some(xvk), _) => Some(xvk.address_at(dindex, orchard::keys::Scope::External)),
        (None, Some(ivk)) => Some(ivk.address_at(dindex)),
        (None, None) => None,
    };

    let ua_orchard = UnifiedAddress::from_receivers(oaddr, None, None, None, None);

    let ua = UnifiedAddress::from_receivers(
        if ua_pools & POOL_ORCHARD != 0 {
            oaddr
        } else {
            None
        },
        if ua_pools & POOL_SAPLING != 0 {
            saddr
        } else {
            None
        },
        if ua_pools & POOL_TRANSPARENT != 0 {
            taddr
        } else {
            None
        },
        None,
        None,
    );

    // final fallback if we have a transparent address from a BIP 38 secret key
    let taddr = taddr.map(|x| x.encode(&network)).or(tkeys.address);

    let addresses = Addresses {
        taddr,
        pq: pq.map(|(address,)| address),
        pq_index,
        saddr: saddr.map(|x| x.encode(&network)),
        oaddr: ua_orchard.map(|x| x.encode(&network)),
        ua: ua.map(|x| x.encode(&network)),
        diversifier_index,
    };

    Ok(addresses)
}

/// Reset `account` to its birth height: the chain log goes, the
/// checkpoints start over. For a caller holding the session: the sync
/// driver, for the user's reset.
pub async fn reset_sync(
    network: &Network,
    connection: &mut crate::sync::session::Held<'_>,
    account: u32,
) -> Result<()> {
    reset_within(network, connection, account).await
}

/// [`reset_sync`] from inside a sync run (a rewind that found no
/// checkpoint). Called under the session by construction.
pub(crate) async fn reset_within(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<()> {
    let birth_height = get_birth_height(&mut *connection, account).await?;
    let mut db_tx = connection.begin().await?;
    chain_log::trim_to(&mut db_tx, account, 0).await?;
    chain_log::init_checkpoints(&mut db_tx, network, account, birth_height).await?;
    db_tx.commit().await?;
    Ok(())
}

pub(crate) fn asset_display(
    id_asset: Option<i32>,
    asset_name: Option<String>,
    asset_desc_hash: Option<Vec<u8>>,
) -> String {
    match id_asset {
        Some(_) => asset_name.filter(|n| !n.is_empty()).unwrap_or_else(|| {
            asset_desc_hash
                .map(|h| hex::encode(&h[..8.min(h.len())]))
                .unwrap_or_else(|| "ZSA".to_string())
        }),
        None => "ZEC".to_string(),
    }
}

pub async fn get_tx_details(
    connection: &mut SqliteConnection,
    account: u32,
    id_tx: u32,
) -> Result<TxAccount> {
    let mut tx = sqlx::query(
        "SELECT txid, height, time, price, category FROM transactions t
        WHERE account = ? AND id_tx = ?",
    )
    .bind(account)
    .bind(id_tx)
    .map(|row: SqliteRow| {
        let txid: Vec<u8> = row.get(0);
        let height: u32 = row.get(1);
        let time: u32 = row.get(2);
        let price: Option<f64> = row.get(3);
        let category: Option<u32> = row.get(4);
        TxAccount {
            id: id_tx,
            account,
            txid,
            height,
            time,
            price,
            category,
            notes: vec![],
            spends: vec![],
            outputs: vec![],
            memos: vec![],
            user_memo: None,
        }
    })
    .fetch_one(&mut *connection)
    .await?;

    tx.notes = crate::db::get_tx_notes(connection, account, tx.id).await?;
    tx.outputs = tx_outputs(connection, account, tx.id).await?;
    tx.spends = tx_spends(connection, account, tx.id).await?;
    tx.memos = tx_memos(connection, account, tx.id).await?;

    let user_memo: Option<String> =
        sqlx::query("SELECT user_memo FROM user_memos WHERE account = ?1 AND id_tx = ?2")
            .bind(account)
            .bind(id_tx)
            .map(|row: SqliteRow| row.get(0))
            .fetch_optional(&mut *connection)
            .await?
            .flatten();
    tx.user_memo = user_memo;

    Ok(tx)
}

/// A transaction's outputs for an account, with the first matching contact
/// name and the output's memo when one was decoded. An output whose details
/// are still to be looked up is not listed.
pub async fn tx_outputs(
    connection: &mut SqliteConnection,
    account: u32,
    id_tx: u32,
) -> Result<Vec<TxOutput>> {
    let outputs = sqlx::query(
        "SELECT o.id_output, o.pool, o.vout, o.height, o.value, o.address,
                c.name as contact_name, m.memo_text
         FROM outputs o
         LEFT JOIN contact_addresses ca ON o.address = ca.receiver AND o.pool = ca.pool
         LEFT JOIN contacts c ON ca.contact_id = c.id_contact
         LEFT JOIN memos m ON o.id_output = m.output
         WHERE o.account = ?1 AND o.tx = ?2 AND o.pir_data IS NULL
         ORDER BY o.id_output",
    )
    .bind(account)
    .bind(id_tx)
    .map(|row: SqliteRow| TxOutput {
        id: row.get(0),
        pool: row.get(1),
        vout: row.get(2),
        height: row.get(3),
        value: row.get(4),
        address: row.get(5),
        contact_name: row.get(6),
        memo: row.get(7),
    })
    .fetch_all(&mut *connection)
    .await?;
    Ok(outputs)
}

/// What a transaction spent for an account, as positive amounts per note.
pub async fn tx_spends(
    connection: &mut SqliteConnection,
    account: u32,
    id_tx: u32,
) -> Result<Vec<TxSpend>> {
    let spends = sqlx::query(
        "SELECT s.id_note, s.pool, s.height, s.value,
        n.id_asset, a.asset_name, a.asset_desc_hash
        FROM spends s
        JOIN notes n ON s.id_note = n.id_note
        LEFT JOIN assets a ON n.id_asset = a.id_asset
        WHERE s.account = ?1 AND s.tx = ?2",
    )
    .bind(account)
    .bind(id_tx)
    .map(|row: SqliteRow| {
        let value: i64 = row.get(3);
        let id_asset: Option<i32> = row.get(4);
        TxSpend {
            id: row.get(0),
            pool: row.get(1),
            height: row.get(2),
            value: -value as u64,
            id_asset: id_asset.map(|v| v as u32),
            asset_display: asset_display(id_asset, row.get(5), row.get(6)),
        }
    })
    .fetch_all(&mut *connection)
    .await?;
    Ok(spends)
}

/// A transaction's memos for an account, in memo id order.
pub async fn tx_memos(
    connection: &mut SqliteConnection,
    account: u32,
    id_tx: u32,
) -> Result<Vec<TxMemo>> {
    let memos = sqlx::query(
        "SELECT note, output, pool, memo_text, memo_bytes FROM memos
        WHERE account = ?1 AND tx = ?2
        ORDER BY id_memo",
    )
    .bind(account)
    .bind(id_tx)
    .map(|row: SqliteRow| TxMemo {
        note: row.get(0),
        output: row.get(1),
        pool: row.get(2),
        memo: row.get(3),
        memo_bytes: row.get(4),
    })
    .fetch_all(&mut *connection)
    .await?;
    Ok(memos)
}

/// Per-address transaction statistics for an account, one row per
/// (scope, diversifier index, pool) of the selected pools, or one aggregated
/// unified-address row per slot when `aggregate` is set.
pub async fn fetch_address_tx_count(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    aggregate: bool,
    pool_filter: u8,
) -> Result<Vec<TAddressTxCount>> {
    let dindex = get_account_dindex(connection, account).await?;

    let t_pool = crate::db::select_account_transparent(connection, account, dindex).await;
    let s_pool = crate::db::select_account_sapling(network, connection, account).await;
    let o_pool = crate::db::select_account_orchard(connection, account).await;

    // A pool counts with its full key or, for an incoming-only account,
    // its incoming key, as get_addresses derives them (#1568).
    let enabled_pools = (if t_pool
        .as_ref()
        .map(|t| t.xvk.is_some() || t.ivk.is_some() || t.address.is_some())
        .unwrap_or(false)
    {
        1u8
    } else {
        0u8
    }) | (if s_pool
        .as_ref()
        .map(|s| s.xvk.is_some() || s.ivk.is_some())
        .unwrap_or(false)
    {
        2u8
    } else {
        0u8
    }) | (if o_pool
        .as_ref()
        .map(|o| o.xvk.is_some() || o.ivk.is_some())
        .unwrap_or(false)
    {
        4u8
    } else {
        0u8
    });

    // Only derive addresses for pools that are both selected and enabled
    let selected = PoolMask(pool_filter).intersect(&PoolMask(enabled_pools));

    let tkeys = t_pool?;
    let skeys = s_pool?;
    let okeys = o_pool?;

    // Fetch per-slot stats for transparent and shielded pools
    let transparent_stats =
        crate::db::fetch_transparent_slot_stats(connection, account).await?;
    let shielded_stats = crate::db::fetch_shielded_slot_stats(connection, account).await?;

    // Per-pool stats lookups (kept separate, not merged)
    let t_stats: HashMap<(u8, u32), (u64, u32, u32)> = transparent_stats
        .iter()
        .map(|s| ((s.scope, s.dindex), (s.amount, s.tx_count, s.time)))
        .collect();
    let s_stats: HashMap<(u8, u8, u32), (u64, u32, u32)> = shielded_stats
        .iter()
        .map(|s| ((s.pool, s.scope, s.dindex), (s.amount, s.tx_count, s.time)))
        .collect();

    // Pre-compute internal Sapling IVK
    let internal_sap_ivk: Option<sapling_crypto::zip32::IncomingViewingKey> =
        skeys.xvk.as_ref().and_then(|dfvk| {
            let dfvk_bytes = dfvk.to_bytes();
            let dk_bytes: [u8; 32] = dfvk_bytes[96..128].try_into().ok()?;
            let dk = sapling_crypto::zip32::DiversifierKey::from_bytes(dk_bytes);
            let (int_fvk, int_dk) = sapling_derive_internal_fvk(dfvk.fvk(), &dk)?;
            let mut ivk_bytes = [0u8; 64];
            ivk_bytes[..32].copy_from_slice(int_dk.as_bytes());
            ivk_bytes[32..].copy_from_slice(&int_fvk.vk.ivk().to_repr());
            sapling_crypto::zip32::IncomingViewingKey::from_bytes(&ivk_bytes).into_option()
        });

    let mut results = Vec::new();

    // An incoming key derives the external scope only, so an account with
    // no full key for any pool lists external rows alone (#1568).
    let has_full_key = tkeys.xvk.is_some() || skeys.xvk.is_some() || okeys.xvk.is_some();
    let scopes: &[u8] = if has_full_key { &[0, 1] } else { &[0] };

    // The transparent addresses are the stored rows: the ones sync watches,
    // signing spends from and the key tree lists. The page derives nothing
    // for that pool, so the two views cannot disagree (#1634). A single
    // imported key, WIF or public key, has its one row here too.
    let taddrs: HashMap<(u8, u32), String> =
        crate::db::list_transparent_address_keys(connection, account)
            .await?
            .into_iter()
            .map(|r| ((r.scope, r.dindex), r.address))
            .collect();

    for &scope in scopes {
        for d in 0..=dindex {
            // A slot's shielded addresses exist where the EXTERNAL Sapling
            // key has an address: the index only ever advances to such an
            // index, and the internal key would hide the change rows stored
            // there (#1634). Without a Sapling key every index has them.
            let sapling_valid = match (skeys.xvk.as_ref(), skeys.ivk.as_ref()) {
                (Some(dfvk), _) => dfvk.has_sapling_address(0u8, d as u64, None),
                (None, Some(ivk)) => ivk.address_at(d as u64).is_some(),
                (None, None) => true,
            };

            let t_str = if selected.has_pool(0) {
                taddrs.get(&(scope, d)).cloned()
            } else {
                None
            };
            // A transparent row at an index Sapling skipped, index 0 or one
            // the sweep found, is a slot of its own.
            if !sapling_valid && t_str.is_none() {
                continue;
            }

            // Per-pool stats
            let t_st = t_stats.get(&(scope, d)).copied().unwrap_or((0, 0, 0));
            let s_st = s_stats.get(&(1, scope, d)).copied().unwrap_or((0, 0, 0));
            let o_st = s_stats.get(&(2, scope, d)).copied().unwrap_or((0, 0, 0));

            let t_addr_raw: Option<TransparentAddress> = t_str
                .as_deref()
                .map(|a| TransparentAddress::decode(network, a))
                .transpose()
                .map_err(|e| anyhow!("invalid stored transparent address for account {account}: {e}"))?;

            let mut s_addr_raw: Option<sapling_crypto::PaymentAddress> = None;
            let s_str = if sapling_valid && selected.has_pool(1) {
                s_addr_raw = match (&skeys.xvk, &skeys.ivk) {
                    (Some(dfvk), _) => {
                        dfvk.sapling_address_at(scope, d as u64, internal_sap_ivk.as_ref())
                    }
                    (None, Some(ivk)) => ivk.address_at(d as u64),
                    (None, None) => None,
                };
                s_addr_raw.as_ref().map(|pa| pa.encode(network))
            } else {
                None
            };

            let mut o_addr_raw: Option<orchard::Address> = None;
            let o_str = if sapling_valid && selected.has_pool(2) {
                o_addr_raw = match (&okeys.xvk, &okeys.ivk) {
                    (Some(fvk), _) => Some(fvk.address_at(d as u64, scope.orchard_scope())),
                    (None, Some(ivk)) => Some(ivk.address_at(d as u64)),
                    (None, None) => None,
                };
                o_addr_raw.map(|addr| {
                    UnifiedAddress::from_receivers(Some(addr), None, None, None, None)
                        .unwrap()
                        .encode(network)
                })
            } else {
                None
            };

            if aggregate {
                if let Some(ua) =
                    UnifiedAddress::from_receivers(o_addr_raw, s_addr_raw, t_addr_raw, None, None)
                {
                    results.push(TAddressTxCount {
                        pool: 0,
                        address: ua.encode(network),
                        scope,
                        dindex: d,
                        amount: t_st.0.wrapping_add(s_st.0).wrapping_add(o_st.0),
                        tx_count: t_st.1.wrapping_add(s_st.1).wrapping_add(o_st.1),
                        time: t_st.2.max(s_st.2).max(o_st.2),
                    });
                }
            } else {
                if let Some(addr) = t_str {
                    results.push(TAddressTxCount {
                        pool: 0,
                        address: addr,
                        scope,
                        dindex: d,
                        amount: t_st.0,
                        tx_count: t_st.1,
                        time: t_st.2,
                    });
                }
                if let Some(addr) = s_str {
                    results.push(TAddressTxCount {
                        pool: 1,
                        address: addr,
                        scope,
                        dindex: d,
                        amount: s_st.0,
                        tx_count: s_st.1,
                        time: s_st.2,
                    });
                }
                if let Some(addr) = o_str {
                    results.push(TAddressTxCount {
                        pool: 2,
                        address: addr,
                        scope,
                        dindex: d,
                        amount: o_st.0,
                        tx_count: o_st.1,
                        time: o_st.2,
                    });
                }
            }
        }
    }

    // Post-quantum addresses are rows of their own: a unified address
    // cannot hold one next to other receivers here, so the aggregate view
    // lists them apart too. Every stored one is listed: their key indexes
    // are their own, not bounded by `dindex` (#1751).
    if selected.has_pool(0) {
        let pq_scope = crate::transparent_keys::PQ_SCOPE as u8;
        for ((_, d), address) in taddrs.iter().filter(|((scope, _), _)| *scope == pq_scope) {
            let (amount, tx_count, time) =
                t_stats.get(&(pq_scope, *d)).copied().unwrap_or((0, 0, 0));
            results.push(TAddressTxCount {
                pool: 0,
                address: address.clone(),
                scope: pq_scope,
                dindex: *d,
                amount,
                tx_count,
                time,
            });
        }
    }

    results.sort_by(|a, b| {
        a.scope
            .cmp(&b.scope)
            .then(a.dindex.cmp(&b.dindex))
            .then(a.pool.cmp(&b.pool))
    });
    Ok(results)
}

/// `dust` is the fee of one logical action: notes below it cannot move.
pub async fn get_account_frost_params(
    connection: &mut SqliteConnection,
    account: u32,
    dust: u64,
) -> Result<Option<FrostParams>> {
    let params: Option<(u8, u8, u8, u8)> =
        sqlx::query_as("SELECT id, n, t, dkg_version FROM dkg_params WHERE account = ?")
            .bind(account)
            .fetch_optional(&mut *connection)
            .await?;
    let Some((id, n, t, dkg_version)) = params else {
        return Ok(None);
    };
    let sibling = crate::frost::upgrade::sibling_of(&mut *connection, account).await?;
    let quantum_recoverable =
        crate::frost::upgrade::quantum_recoverable(&mut *connection, account, dkg_version, dust)
            .await?;
    Ok(Some(FrostParams {
        id,
        n,
        t,
        dkg_version,
        sibling,
        quantum_recoverable,
    }))
}

pub async fn list_folders(connection: &mut SqliteConnection) -> Result<Vec<Folder>> {
    let folders = sqlx::query("SELECT id_folder, name FROM folders ORDER BY name")
        .map(|r: SqliteRow| Folder {
            id: r.get(0),
            name: r.get(1),
        })
        .fetch_all(connection)
        .await?;
    Ok(folders)
}

pub async fn create_new_folder(connection: &mut SqliteConnection, name: &str) -> Result<Folder> {
    sqlx::query("INSERT OR IGNORE INTO folders(name) VALUES (?1)")
        .bind(name)
        .execute(&mut *connection)
        .await?;
    let id = sqlx::query("SELECT id_folder FROM folders WHERE name = ?1")
        .bind(name)
        .map(|r: SqliteRow| r.get::<u32, _>(0))
        .fetch_one(&mut *connection)
        .await?;

    Ok(Folder {
        id,
        name: name.to_string(),
    })
}

pub async fn rename_folder(connection: &mut SqliteConnection, id: u32, name: &str) -> Result<()> {
    if sqlx::query("SELECT 1 FROM folders WHERE name = ?1")
        .bind(name)
        .fetch_optional(&mut *connection)
        .await?
        .is_some()
    {
        anyhow::bail!("Folder name already exists");
    }

    sqlx::query("UPDATE folders SET name = ?2 WHERE id_folder = ?1")
        .bind(id)
        .bind(name)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn delete_folders(connection: &mut SqliteConnection, ids: &[u32]) -> Result<()> {
    for id in ids {
        sqlx::query("UPDATE accounts SET folder = NULL where folder = ?1")
            .bind(id)
            .execute(&mut *connection)
            .await?;

        sqlx::query("DELETE FROM folders WHERE id_folder = ?1")
            .bind(id)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

pub async fn list_categories(connection: &mut SqliteConnection) -> Result<Vec<Category>> {
    let folders =
        sqlx::query("SELECT id_category, name, income FROM categories ORDER BY income, name")
            .map(|r: SqliteRow| Category {
                id: r.get(0),
                name: r.get(1),
                is_income: r.get(2),
            })
            .fetch_all(connection)
            .await?;
    Ok(folders)
}

pub async fn create_new_category(
    connection: &mut SqliteConnection,
    category: &Category,
) -> Result<u32> {
    sqlx::query("INSERT OR IGNORE INTO categories(name, income) VALUES (?1, ?2)")
        .bind(&category.name)
        .bind(category.is_income)
        .execute(&mut *connection)
        .await?;
    let id = sqlx::query("SELECT id_category FROM categories WHERE name = ?1")
        .bind(&category.name)
        .map(|r: SqliteRow| r.get::<u32, _>(0))
        .fetch_one(&mut *connection)
        .await?;

    Ok(id)
}

pub async fn rename_category(connection: &mut SqliteConnection, category: &Category) -> Result<()> {
    if sqlx::query("SELECT 1 FROM categories WHERE name = ?1")
        .bind(&category.name)
        .fetch_optional(&mut *connection)
        .await?
        .is_some()
    {
        anyhow::bail!("Category name already exists");
    }

    sqlx::query("UPDATE categories SET name = ?2, income = ?3 WHERE id_category = ?1")
        .bind(category.id)
        .bind(&category.name)
        .bind(category.is_income)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn delete_categories(connection: &mut SqliteConnection, ids: &[u32]) -> Result<()> {
    for id in ids {
        chain_log::clear_category(&mut *connection, *id).await?;

        sqlx::query("DELETE FROM categories WHERE id_category = ?1")
            .bind(id)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

pub async fn has_transparent_pub_key(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<bool> {
    let r = sqlx::query("SELECT xvk FROM transparent_accounts WHERE account = ?1")
        .bind(account)
        .map(|r: SqliteRow| r.get::<Option<Vec<u8>>, _>(0))
        .fetch_optional(connection)
        .await?
        .flatten();
    Ok(r.is_some())
}

pub async fn has_pool(connection: &mut SqliteConnection, account: u32, pool: u8) -> Result<bool> {
    let has_pool = match pool {
        0 => sqlx::query("SELECT 1 FROM transparent_accounts WHERE account = ?1")
            .bind(account)
            .fetch_optional(connection)
            .await?
            .is_some(),
        1 => sqlx::query("SELECT 1 FROM sapling_accounts WHERE account = ?1")
            .bind(account)
            .fetch_optional(connection)
            .await?
            .is_some(),
        2 => sqlx::query("SELECT 1 FROM orchard_accounts WHERE account = ?1")
            .bind(account)
            .fetch_optional(connection)
            .await?
            .is_some(),
        3 => sqlx::query("SELECT 1 FROM orchard_accounts WHERE account = ?1")
            .bind(account)
            .fetch_optional(connection)
            .await?
            .is_some(),
        _ => unreachable!(),
    };
    Ok(has_pool)
}

pub(crate) fn derive_sapling_address(
    network: &Network,
    sxvk: &DiversifiableFullViewingKey,
    dindex: u32,
) -> String {
    let address = sxvk.address(dindex.into()).unwrap();
    address.encode(network)
}

#[cfg(test)]
mod use_internal_tests {
    use super::*;
    use crate::pay::pool::ALL_POOLS;

    const MNEMONIC: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    const WIF_COMPRESSED: &str = "L4jNzRuAe1kHvGj7N5UXd3m9erYWRkV6EnXiHR6AoMM37dEzUkTV";
    const WIF_UNCOMPRESSED: &str = "5KWzYbBuw9n9pQxJkk9xRUpADCgJzia6ie3t3Ms7JJJEAmSWSgw";
    const NETWORK: Network = Network::Main;

    async fn db() -> sqlx::SqliteConnection {
        let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        db
    }

    fn new(key: &str, use_internal: Option<bool>) -> NewAccount {
        NewAccount {
            icon: None,
            name: "a".into(),
            restore: true,
            key: key.into(),
            passphrase: None,
            fingerprint: None,
            aindex: 0,
            birth: Some(1),
            folder: String::new(),
            pools: Some(ALL_POOLS),
            use_internal,
            internal: false,
            hw: 0,
        }
    }

    /// A bare public key, the other form of a single transparent key.
    fn zpk() -> String {
        let sk = crate::bip38::import_tsk(WIF_COMPRESSED).unwrap();
        let pk = sk.0.public_key().serialize();
        bech32::encode::<bech32::Bech32>(bech32::Hrp::parse("zpk").unwrap(), &pk).unwrap()
    }

    fn usk() -> UnifiedSpendingKey {
        let seed = bip39::Mnemonic::from_str(MNEMONIC).unwrap().to_seed("");
        UnifiedSpendingKey::from_seed(&NETWORK, &seed, AccountId::ZERO).unwrap()
    }

    fn uivk() -> String {
        usk()
            .to_unified_full_viewing_key()
            .to_unified_incoming_viewing_key()
            .encode(&NETWORK)
            .unwrap()
    }

    fn ufvk() -> String {
        usk().to_unified_full_viewing_key().encode(&NETWORK).unwrap()
    }

    fn single_keys() -> Vec<String> {
        vec![WIF_COMPRESSED.into(), WIF_UNCOMPRESSED.into(), zpk()]
    }

    async fn stored_flag(db: &mut sqlx::SqliteConnection, account: u32) -> bool {
        let (flag,): (bool,) =
            sqlx::query_as("SELECT use_internal FROM accounts WHERE id_account = ?")
                .bind(account)
                .fetch_one(db)
                .await
                .unwrap();
        flag
    }

    async fn addresses_by_scope(db: &mut sqlx::SqliteConnection, account: u32) -> (i64, i64) {
        sqlx::query_as(
            "SELECT COALESCE(SUM(scope = 0), 0), COALESCE(SUM(scope = 1), 0)
            FROM transparent_address_accounts WHERE account = ?",
        )
        .bind(account)
        .fetch_one(db)
        .await
        .unwrap()
    }

    async fn account_rows(db: &mut sqlx::SqliteConnection) -> i64 {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM accounts")
            .fetch_one(db)
            .await
            .unwrap();
        n
    }

    async fn listed_fixed(db: &mut sqlx::SqliteConnection, account: u32) -> bool {
        let accounts = crate::db::list_accounts(db, 0).await.unwrap();
        accounts.iter().find(|a| a.id == account).unwrap().fixed_internal_change
    }

    async fn set_stored_flag(db: &mut sqlx::SqliteConnection, account: u32, flag: bool) {
        sqlx::query("UPDATE accounts SET use_internal = ? WHERE id_account = ?")
            .bind(flag)
            .bind(account)
            .execute(db)
            .await
            .unwrap();
    }

    /// The reported failure (#1619): a single key has no change chain.
    #[tokio::test]
    async fn a_single_key_imports_without_internal_change() {
        for key in single_keys() {
            for requested in [None, Some(false)] {
                let mut db = db().await;
                let account = new_account(&NETWORK, &mut db, &new(&key, requested)).await.unwrap();
                assert!(!stored_flag(&mut db, account).await, "{key} {requested:?}");
                assert_eq!(addresses_by_scope(&mut db, account).await, (1, 0), "{key}");
            }
        }
    }

    #[tokio::test]
    async fn a_key_that_cannot_honor_internal_change_is_refused_and_stores_nothing() {
        for key in single_keys().into_iter().chain([uivk()]) {
            let mut db = db().await;
            let err = new_account(&NETWORK, &mut db, &new(&key, Some(true))).await.unwrap_err();
            assert_eq!(err.to_string(), "Use Internal Change must be off for this type of key");
            assert_eq!(account_rows(&mut db).await, 0, "{key}");
        }
    }

    #[tokio::test]
    async fn an_incoming_only_key_defaults_to_no_internal_change() {
        for requested in [None, Some(false)] {
            let mut db = db().await;
            let account = new_account(&NETWORK, &mut db, &new(&uivk(), requested)).await.unwrap();
            assert!(!stored_flag(&mut db, account).await);
        }
    }

    #[tokio::test]
    async fn a_key_with_a_change_chain_defaults_to_internal_change_and_can_opt_out() {
        for key in [MNEMONIC.to_string(), ufvk()] {
            for (requested, expected) in [(None, true), (Some(true), true), (Some(false), false)] {
                let mut db = db().await;
                let account = new_account(&NETWORK, &mut db, &new(&key, requested)).await.unwrap();
                assert_eq!(stored_flag(&mut db, account).await, expected, "{key} {requested:?}");
            }
        }
    }

    #[test]
    fn a_ledger_fixes_internal_change_by_app() {
        let official = || KeySource::OfficialDevice;
        assert!(resolve_use_internal(HwKind::Official, &official(), None).unwrap());
        assert!(resolve_use_internal(HwKind::Official, &official(), Some(true)).unwrap());
        let err = resolve_use_internal(HwKind::Official, &official(), Some(false)).unwrap_err();
        assert_eq!(err.to_string(), "Use Internal Change must be on for this type of key");
    }

    #[tokio::test]
    async fn list_accounts_marks_the_accounts_that_cannot_switch() {
        let mut db = db().await;
        for key in single_keys().into_iter().chain([uivk()]) {
            let account = new_account(&NETWORK, &mut db, &new(&key, None)).await.unwrap();
            assert!(listed_fixed(&mut db, account).await, "{key}");
        }
        for key in [MNEMONIC.to_string(), ufvk()] {
            let account = new_account(&NETWORK, &mut db, &new(&key, None)).await.unwrap();
            assert!(!listed_fixed(&mut db, account).await, "{key}");
        }
        let account = new_account(&NETWORK, &mut db, &new(MNEMONIC, None)).await.unwrap();
        crate::db::store_account_hw(&mut db, account, HwKind::Official as u8, 0).await.unwrap();
        assert!(listed_fixed(&mut db, account).await);
    }

    #[tokio::test]
    async fn an_edit_cannot_change_what_the_key_fixes() {
        let mut db = db().await;
        for key in single_keys().into_iter().chain([uivk()]) {
            let account = new_account(&NETWORK, &mut db, &new(&key, None)).await.unwrap();
            let err = set_use_internal(&NETWORK, &mut db, account, true).await.unwrap_err();
            assert_eq!(err.to_string(), "Use Internal Change must be off for this type of key");
            assert!(!stored_flag(&mut db, account).await, "{key}");
            set_use_internal(&NETWORK, &mut db, account, false).await.unwrap();
        }
        let official = new_account(&NETWORK, &mut db, &new(MNEMONIC, None)).await.unwrap();
        crate::db::store_account_hw(&mut db, official, HwKind::Official as u8, 0).await.unwrap();
        assert!(set_use_internal(&NETWORK, &mut db, official, false).await.is_err());
        set_use_internal(&NETWORK, &mut db, official, true).await.unwrap();
    }

    #[tokio::test]
    async fn an_edit_switches_a_key_with_a_change_chain_and_pairs_its_addresses() {
        let mut db = db().await;
        let account = new_account(&NETWORK, &mut db, &new(MNEMONIC, Some(false))).await.unwrap();
        assert_eq!(addresses_by_scope(&mut db, account).await.1, 0);
        set_use_internal(&NETWORK, &mut db, account, true).await.unwrap();
        assert!(stored_flag(&mut db, account).await);
        assert!(addresses_by_scope(&mut db, account).await.1 > 0);
        set_use_internal(&NETWORK, &mut db, account, false).await.unwrap();
        assert!(!stored_flag(&mut db, account).await);
    }

    #[tokio::test]
    async fn opening_a_database_clears_a_flag_the_key_cannot_honor() {
        let mut db = db().await;
        let mut stale = vec![];
        for key in single_keys().into_iter().chain([uivk()]) {
            let account = new_account(&NETWORK, &mut db, &new(&key, None)).await.unwrap();
            set_stored_flag(&mut db, account, true).await;
            stale.push(account);
        }
        let seed = new_account(&NETWORK, &mut db, &new(MNEMONIC, Some(true))).await.unwrap();
        let official = new_account(&NETWORK, &mut db, &new(MNEMONIC, Some(true))).await.unwrap();
        crate::db::store_account_hw(&mut db, official, HwKind::Official as u8, 0).await.unwrap();
        let heights = || "SELECT account, pool, height FROM sync_heights ORDER BY account, pool";
        let before: Vec<(u32, u8, u32)> =
            sqlx::query_as(heights()).fetch_all(&mut db).await.unwrap();

        let cleared = clear_unusable_use_internal(&mut db).await.unwrap();

        assert_eq!(cleared, stale.len() as u64);
        for account in stale {
            assert!(!stored_flag(&mut db, account).await);
        }
        assert!(stored_flag(&mut db, seed).await);
        assert!(stored_flag(&mut db, official).await);
        let after: Vec<(u32, u8, u32)> =
            sqlx::query_as(heights()).fetch_all(&mut db).await.unwrap();
        assert_eq!(before, after, "the correction does not reset sync");
        assert_eq!(clear_unusable_use_internal(&mut db).await.unwrap(), 0);
    }
}

/// No device or emulator is needed: whenever a seed is provided the account
/// is software. The Official derivation is identical to a regular account,
/// and the Zondax restore path replicates the device derivation in software.
#[cfg(test)]
mod ledger_account_tests {
    use crate::{
        account::ZONDAX_SEED_HW,
        api::{
            account::{get_account_pools, list_accounts, new_account, NewAccount},
            coin::Coin,
        },
        ledger::HwKind,
    };

    const SEED_PHRASE: &str = "equal clock rain latin plastic toss scrub modify clarify fold armor exchange gesture erase habit plug state forward demise demand limb risk only document";

    async fn temp_coin(name: &str) -> Coin {
        let db_path = format!("/tmp/ledger_accounts_test_{}_{name}.db", std::process::id());
        let _ = std::fs::remove_file(&db_path);
        Coin::new(Some(3)).open_database(db_path, None).await.expect("open database")
    }

    fn na(name: &str, key: &str, hw: u8, pools: Option<u8>) -> NewAccount {
        NewAccount {
            icon: None,
            name: name.to_string(),
            restore: !key.is_empty(),
            key: key.to_string(),
            passphrase: Some("".to_string()),
            fingerprint: None,
            aindex: 0,
            birth: None,
            folder: "".to_string(),
            pools,
            use_internal: None,
            internal: false,
            hw,
        }
    }

    async fn created_hw(coin: &Coin, name: &str) -> u8 {
        list_accounts(coin).await.unwrap().into_iter().find(|a| a.name == name).unwrap().hw
    }

    #[tokio::test]
    async fn official_ledger_with_seed_stays_software() {
        let coin = temp_coin("official_seed").await;
        let id = new_account(&na("official", SEED_PHRASE, HwKind::Official as u8, Some(9)), &coin)
            .await
            .expect("create account from seed with Official Ledger selected");

        // The Official Ledger derivation is identical to a regular account, so
        // with a seed the hardware flag is discarded.
        assert_eq!(created_hw(&coin, "official").await, HwKind::Software as u8);
        let pools = get_account_pools(id, &coin).await.unwrap();
        assert_ne!(pools & 8, 0, "ironwood must be present");
        assert_eq!(pools & 2, 0, "sapling must be absent");
    }

    #[tokio::test]
    async fn zondax_restore_with_seed_stays_software() {
        let coin = temp_coin("zondax_seed").await;
        let id = new_account(&na("zondax", SEED_PHRASE, ZONDAX_SEED_HW, Some(3)), &coin)
            .await
            .expect("restore a Zondax Ledger seed");

        // A Zondax seed restore keeps the Zondax-derived sapling sk in
        // software and is NOT flagged as hardware.
        assert_eq!(created_hw(&coin, "zondax").await, HwKind::Software as u8);
        let pools = get_account_pools(id, &coin).await.unwrap();
        assert_ne!(pools & 2, 0, "sapling must be present");
        assert_eq!(pools & 4, 0, "orchard must be absent");
    }

    #[tokio::test]
    async fn zondax_seed_rejects_orchard_pools() {
        let coin = temp_coin("zondax_orchard").await;
        let r = new_account(&na("zondax", SEED_PHRASE, ZONDAX_SEED_HW, Some(7)), &coin).await;
        let err = r.err().expect("orchard pools must be rejected for Zondax");
        assert!(format!("{err:#}").contains("transparent and sapling"), "unexpected error: {err:#}");
    }

    #[tokio::test]
    async fn zondax_device_import_is_refused() {
        let coin = temp_coin("zondax_device").await;
        let r = new_account(&na("zondax", "", ZONDAX_SEED_HW, None), &coin).await;
        let err = r.err().expect("a keyless Zondax account must be refused");
        assert!(format!("{err:#}").contains("no longer supported"), "unexpected error: {err:#}");
        assert!(list_accounts(&coin).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn official_ledger_rejects_sapling_pools() {
        let coin = temp_coin("official_sapling").await;
        let r = new_account(&na("official", SEED_PHRASE, HwKind::Official as u8, Some(7)), &coin).await;
        let err = r.err().expect("sapling pools must be rejected for Official");
        assert!(format!("{err:#}").contains("transparent and ironwood"), "unexpected error: {err:#}");
    }
}

#[cfg(test)]
mod lock_tests {
    use std::time::{Duration, Instant};

    use sqlx::sqlite::SqliteConnectOptions;

    use super::*;
    use crate::db::create_schema;

    const MNEMONIC: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    /// A fresh database path under the system temp dir, with no leftovers.
    /// Two connections on one file are needed to see a lock; an in-memory
    /// database is private to its connection.
    fn db_path(name: &str) -> String {
        let path = std::env::temp_dir().join(format!("{name}_{}.db", std::process::id()));
        let path = path.to_str().unwrap().to_string();
        let _ = std::fs::remove_file(&path);
        path
    }

    async fn open(path: &str) -> SqliteConnection {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true);
        SqliteConnection::connect_with(&options).await.unwrap()
    }

    /// Regression for #1458. `newAddresses` failed at once with "database is
    /// locked" while the synchronizer held the write lock: a deferred
    /// transaction cannot wait on its SHARED to RESERVED upgrade. Taken for
    /// writing up front, it waits the writer out and succeeds.
    #[tokio::test]
    async fn next_address_waits_for_a_writer_instead_of_failing() {
        let path = db_path("next_address_waits_for_a_writer");
        let mut db = open(&path).await;
        create_schema(&mut db).await.unwrap();
        let na = NewAccount {
            icon: None,
            name: "seed".into(),
            restore: true,
            key: MNEMONIC.into(),
            passphrase: None,
            fingerprint: None,
            aindex: 0,
            birth: Some(1),
            folder: String::new(),
            pools: Some(ALL_POOLS),
            use_internal: Some(true),
            internal: false,
            hw: 0,
        };
        let account = new_account(&Network::Main, &mut db, &na).await.unwrap();

        // A second connection holds the write lock for a while, as the
        // synchronizer does while it commits a batch.
        const HOLD: Duration = Duration::from_millis(300);
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let writer_path = path.clone();
        let writer = tokio::spawn(async move {
            let mut writer = open(&writer_path).await;
            let mut held = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
            sqlx::query("UPDATE accounts SET name = name")
                .execute(&mut *held)
                .await
                .unwrap();
            ready_tx.send(()).unwrap();
            tokio::time::sleep(HOLD).await;
            held.commit().await.unwrap();
        });
        ready_rx.await.unwrap();

        let started = Instant::now();
        let dindex = generate_next_dindex(&Network::Main, &mut db, account)
            .await
            .unwrap();
        writer.await.unwrap();

        // Sapling skips invalid diversifier indexes, so only "advanced" holds.
        assert!(dindex >= 1, "dindex did not advance");
        assert_eq!(get_account_dindex(&mut db, account).await.unwrap(), dindex);
        // It waited for the writer rather than skipping the lock somehow.
        assert!(started.elapsed() >= HOLD / 2, "did not wait: {:?}", started.elapsed());
        let _ = std::fs::remove_file(&path);
    }
}

#[cfg(test)]
mod address_page_tests {
    use super::*;
    use crate::{api::account::NewAccount, pay::pool::{ALL_POOLS, POOL_TRANSPARENT}};

    const MNEMONIC: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    const WIF: &str = "L4jNzRuAe1kHvGj7N5UXd3m9erYWRkV6EnXiHR6AoMM37dEzUkTV";
    const NETWORK: Network = Network::Main;

    async fn account(key: &str) -> (SqliteConnection, u32) {
        account_with(key, None).await
    }

    async fn account_with(key: &str, use_internal: Option<bool>) -> (SqliteConnection, u32) {
        let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        let na = NewAccount {
            icon: None,
            name: "a".into(),
            restore: true,
            key: key.into(),
            passphrase: None,
            fingerprint: None,
            aindex: 0,
            birth: Some(1),
            folder: String::new(),
            pools: Some(ALL_POOLS),
            use_internal,
            internal: false,
            hw: 0,
        };
        let id = new_account(&NETWORK, &mut db, &na).await.unwrap();
        (db, id)
    }

    /// `(scope, index, address)` of the stored transparent rows, the
    /// addresses sync watches.
    async fn stored(db: &mut SqliteConnection, id: u32) -> Vec<(u8, u32, String)> {
        sqlx::query_as::<_, (u32, u32, String)>(
            "SELECT scope, dindex, address FROM transparent_address_accounts
            WHERE account = ? ORDER BY scope, dindex",
        )
        .bind(id)
        .fetch_all(db)
        .await
        .unwrap()
        .into_iter()
        .map(|(s, d, a)| (s as u8, d, a))
        .collect()
    }

    /// The same, as the addresses page lists them.
    async fn page(db: &mut SqliteConnection, id: u32) -> Vec<(u8, u32, String)> {
        fetch_address_tx_count(&NETWORK, db, id, false, POOL_TRANSPARENT)
            .await
            .unwrap()
            .into_iter()
            .map(|r| (r.scope, r.dindex, r.address))
            .collect()
    }

    /// The change twin is stored at the external index whatever the
    /// internal Sapling key resolves there, and the page lists it.
    #[tokio::test]
    async fn the_page_lists_every_stored_transparent_address_of_a_seed_account() {
        let (mut db, id) = account(MNEMONIC).await;
        for _ in 0..3 {
            generate_next_dindex(&NETWORK, &mut db, id).await.unwrap();
        }
        let stored = stored(&mut db, id).await;
        assert_eq!(page(&mut db, id).await, stored);
        // Past the second new address the indices Sapling resolved
        // externally are internally invalid: the rows the internal gate hid.
        let change: Vec<u32> = stored.iter().filter(|r| r.0 == 1).map(|r| r.1).collect();
        assert_eq!(change, [0, 1, 3, 4], "{stored:?}");
    }

    /// An account that sends change to its external addresses stores no
    /// change rows, so the page lists none, like the tree.
    #[tokio::test]
    async fn the_page_lists_no_transparent_change_rows_without_internal_change() {
        let seed = bip39::Mnemonic::from_str(MNEMONIC).unwrap().to_seed("");
        let xprv = ExtendedPrivateKey::<SecretKey>::derive_from_path(&seed, &"m/44'/133'/0'".parse().unwrap())
            .unwrap()
            .to_extended_key(bip32::Prefix::XPRV)
            .to_string();
        let (mut db, id) = account_with(&xprv, Some(false)).await;
        generate_next_dindex(&NETWORK, &mut db, id).await.unwrap();
        let stored = stored(&mut db, id).await;
        assert!(stored.iter().all(|r| r.0 == 0), "{stored:?}");
        assert_eq!(stored.len(), 2);
        assert_eq!(page(&mut db, id).await, stored);
    }

    /// A single imported key has no extended key to derive from: the page
    /// lists its one stored address.
    #[tokio::test]
    async fn the_page_lists_the_address_of_a_single_key_account() {
        let (mut db, id) = account(WIF).await;
        let stored = stored(&mut db, id).await;
        assert_eq!(stored.len(), 1, "{stored:?}");
        assert_eq!(page(&mut db, id).await, stored);
    }
}

#[cfg(test)]
mod post_quantum_view_tests {
    use super::*;
    use crate::db::{calculate_balance, create_schema, POST_QUANTUM_BALANCE};
    use crate::transparent_keys::{
        tests::{new_account, regtest, PHRASE},
        PQ_SCOPE,
    };
    use sqlx::Connection;

    async fn seed_account(network: &Network) -> (SqliteConnection, u32) {
        let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        create_schema(&mut db).await.unwrap();
        let account = new_account_from(network, &mut db).await;
        (db, account)
    }

    async fn new_account_from(network: &Network, db: &mut SqliteConnection) -> u32 {
        crate::account::new_account(network, db, &new_account(PHRASE))
            .await
            .unwrap()
    }

    async fn stored(db: &mut SqliteConnection, account: u32, scope: u32, dindex: u32) -> (i64, String) {
        sqlx::query_as(
            "SELECT id_taddress, address FROM transparent_address_accounts
            WHERE account = ? AND scope = ? AND dindex = ?",
        )
        .bind(account)
        .bind(scope)
        .bind(dindex)
        .fetch_one(db)
        .await
        .unwrap()
    }

    /// The Receive page's post-quantum address is the one at the account's
    /// post-quantum index, which starts at 0 (ZIP 333) and moves by one with
    /// each new address, apart from the index of the others (#1751).
    #[tokio::test]
    async fn the_post_quantum_address_follows_its_own_index() {
        let network = regtest();
        let (mut db, account) = seed_account(&network).await;
        for pq_index in 0..3 {
            let addresses = get_addresses(&network, &mut db, account, 7).await.unwrap();
            assert_eq!(addresses.pq_index, pq_index);
            assert_ne!(addresses.diversifier_index, pq_index);
            let (_, pq) = stored(&mut db, account, PQ_SCOPE, pq_index).await;
            assert_eq!(addresses.pq, Some(pq));
            generate_next_dindex(&network, &mut db, account).await.unwrap();
        }
    }

    /// Post-quantum coins have their own balance entry, after the pools,
    /// and the transparent balance leaves them out. A spend of one leaves
    /// that entry.
    #[tokio::test]
    async fn post_quantum_coins_are_counted_apart_from_transparent() {
        let network = regtest();
        let (mut db, account) = seed_account(&network).await;
        let (legacy, _) = stored(&mut db, account, 0, 0).await;
        let (pq, _) = stored(&mut db, account, PQ_SCOPE, 0).await;
        for (taddress, value) in [(legacy, 10_000i64), (pq, 300_000), (pq, 400_000)] {
            sqlx::query(
                "INSERT INTO notes(height, account, pool, nullifier, tx, value, taddress)
                VALUES (100, ?, 0, randomblob(36), 1, ?, ?)",
            )
            .bind(account)
            .bind(value)
            .bind(taddress)
            .execute(&mut db)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO spends(id_note, height, account, pool, tx, value)
            SELECT id_note, 101, account, pool, 2, -value FROM notes WHERE value = 300000",
        )
        .execute(&mut db)
        .await
        .unwrap();
        let balance = calculate_balance(&mut db, account, None).await.unwrap();
        assert_eq!(balance.0, vec![10_000, 0, 0, 0, 400_000]);
        assert_eq!(POST_QUANTUM_BALANCE, 4);

        // The address list shows the post-quantum row with its amount.
        let rows = fetch_address_tx_count(&network, &mut db, account, false, 1)
            .await
            .unwrap();
        let pq_rows = rows
            .iter()
            .filter(|r| r.scope == PQ_SCOPE as u8)
            .collect::<Vec<_>>();
        assert!(!pq_rows.is_empty());
        assert_eq!(pq_rows[0].dindex, 0);
        assert_eq!(pq_rows[0].amount, 400_000);
        assert!(pq_rows.iter().all(|r| r.pool == 0));
    }
}

#[cfg(test)]
mod birth_height_tests {
    use super::*;
    use crate::db::create_schema;

    #[test]
    fn a_birth_height_is_rounded_down_and_never_raised() {
        for (height, rounded) in [
            (3_430_484, 3_430_000),
            (3_430_000, 3_430_000),
            (3_430_999, 3_430_000),
            // Around Sapling activation on Mainnet, 419,200: no floor.
            (419_500, 419_000),
            (100_750, 100_000),
            (1_000, 1_000),
            // The start of a chain is block 1.
            (999, 1),
            (1, 1),
            (0, 1),
            (u32::MAX, 4_294_967_000),
        ] {
            assert_eq!(round_birth_height(height), rounded, "{height}");
        }
    }

    /// The first sync starts at the rounded height too, and an account with
    /// no birth height starts at Sapling activation, as is.
    #[tokio::test]
    async fn a_new_account_starts_at_the_rounded_height() {
        let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        create_schema(&mut db).await.unwrap();
        for (birth, stored) in [(Some(3_000_750), 3_000_000), (None, 419_200)] {
            let na = NewAccount {
                icon: None,
                name: "a".into(),
                restore: false,
                key: String::new(),
                passphrase: None,
                fingerprint: None,
                aindex: 0,
                birth,
                folder: String::new(),
                pools: Some(1),
                use_internal: None,
                internal: false,
                hw: 0,
            };
            let account = new_account(&Network::Main, &mut db, &na).await.unwrap();
            assert_eq!(get_birth_height(&mut db, account).await.unwrap(), stored);
            let start: u32 =
                sqlx::query_scalar("SELECT MIN(height) FROM sync_heights WHERE account = ?")
                    .bind(account)
                    .fetch_one(&mut db)
                    .await
                    .unwrap();
            assert_eq!(start, stored);
        }
    }
}
