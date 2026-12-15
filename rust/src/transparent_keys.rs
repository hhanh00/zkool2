//! Where an account's transparent addresses come from.
//!
//! An account derives transparent addresses from its extended public key (and
//! signs with its extended private key when it has one) or, when it can only
//! receive, from the external chain's incoming key. A Ledger account holds the
//! device's extended public key, so it derives in software too. Every place
//! that needs an address at a `(scope, dindex)` goes through
//! [`TransparentKeySource::derive`], so the choice is made once, here, and
//! the callers (the address sweep, change
//! address pairing, next-address generation, account creation) only speak in
//! scopes and indexes.
//!
//! Scope 0 is the external (receiving) chain, scope 1 the internal (change)
//! chain, as in BIP 44.

use std::collections::HashSet;

use anyhow::{anyhow, Result};
use sqlx::SqliteConnection;
use secrecy::SecretVec;
use zcash_keys::address::{TransparentReceiver, UnifiedAddress};
use zcash_keys::encoding::AddressCodec;
use zcash_keys::keys::transparent::pq::{pq_receiver, PqKeyIndex, PqKeyOrigin, SeedPqSigner};
use zcash_keys::keys::transparent::{AccountPrivKey, AccountPubKey, ExternalIvk, IncomingViewingKey as _};
use zcash_protocol::consensus::{NetworkUpgrade, Parameters};
use zcash_protocol::value::Zatoshis;
use zcash_transparent::bundle::pq::{
    bonsai::{KeyMode, PublicKey},
    Scheme,
};
use zcash_transparent::bundle::{Authorization, Bundle};
use zip32::{AccountId, Scope};

use crate::account::{
    derive_transparent_address, derive_transparent_address_from_ivk, derive_transparent_sk,
    get_account_seed, get_transparent_keys,
};
use crate::api::coin::Network;
use crate::keys::{invalid_key, key_bytes};
use crate::db::store_account_transparent_addr;
use crate::pay::pq_output_receiver;

/// The `scope` of the stored post-quantum addresses (ZIP 273), next to 0 for
/// receiving and 1 for change. The row's `dindex` is the ZIP 333 key index,
/// which starts at 0 and does not follow the index of the receiving
/// addresses. This is the wallet's own number: in the ZIP 333 key tree these
/// keys are in the external scope.
pub const PQ_SCOPE: u32 = 2;

/// The first height that can hold a coin of the wallet's post-quantum
/// addresses, or `None` on a network where it has none because NU8 is not
/// scheduled there.
pub fn post_quantum_start(network: &Network) -> Option<u32> {
    network.activation_height(NetworkUpgrade::Nu8).map(u32::from)
}

/// The post-quantum keys of an account (ZIP 333). Every level of their path
/// is hardened, so they come from the seed and from nothing else.
pub struct PqKeys {
    signer: SeedPqSigner,
    account: AccountId,
}

impl PqKeys {
    /// The keys of the account at `aindex`, the number its other keys have.
    pub fn from_seed(seed: Vec<u8>, aindex: u32) -> Result<Self> {
        Ok(PqKeys {
            signer: SeedPqSigner::new(SecretVec::new(seed)).map_err(|e| anyhow!("{e}"))?,
            account: AccountId::try_from(aindex)
                .map_err(|_| anyhow!("{aindex} is not an account index"))?,
        })
    }

    /// The account's keys, or `None` for an account without a seed phrase.
    pub async fn load(conn: &mut SqliteConnection, account: u32) -> Result<Option<Self>> {
        let Some(seed) = get_account_seed(conn, account).await? else {
            return Ok(None);
        };
        let mnemonic = bip39::Mnemonic::parse(&seed.mnemonic)
            .map_err(|_| invalid_key(account, "seed phrase"))?;
        Self::from_seed(mnemonic.to_seed(&seed.phrase).to_vec(), seed.aindex).map(Some)
    }

    fn origin(&self, network: &Network, dindex: u32) -> Result<PqKeyOrigin> {
        Ok(PqKeyOrigin::zip333(
            network.network_type(),
            self.account,
            Scope::External,
            PqKeyIndex::from_u32(dindex)
                .ok_or_else(|| anyhow!("{dindex} is not a post-quantum key index"))?,
            Scheme::BONSAI,
            KeyMode::default(),
        ))
    }

    /// Let the signer sign for the address at `dindex`, whose stored public
    /// key is `public_key`. The signer checks the two match when it signs.
    pub fn register(&mut self, network: &Network, dindex: u32, public_key: &[u8]) -> Result<()> {
        let origin = self.origin(network, dindex)?;
        let public_key = PublicKey::from_bytes(public_key)
            .map_err(|e| anyhow!("address {dindex} has an invalid public key: {e:?}"))?;
        self.signer.register(origin, public_key);
        Ok(())
    }

    /// The signer, with the keys registered so far.
    pub fn into_signer(self) -> SeedPqSigner {
        self.signer
    }

    fn derive(&self, network: &Network, dindex: u32) -> Result<DerivedTransparentAddr> {
        let pk = self
            .signer
            .public_key(&self.origin(network, dindex)?)
            .map_err(|e| anyhow!("{e}"))?;
        Ok(DerivedTransparentAddr {
            // Derived from the seed again to sign.
            sk: None,
            pk: pk.as_bytes().to_vec(),
            address: UnifiedAddress::from_pq_p2sh_receiver(None, pq_receiver(&pk), None, None)
                .encode(network),
        })
    }
}

/// A derived transparent address and the keys the wallet holds for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedTransparentAddr {
    /// The secret key, when the account has the spending key. Never set for a
    /// post-quantum address.
    pub sk: Option<Vec<u8>>,
    pub pk: Vec<u8>,
    /// Encoded for the network.
    pub address: String,
}

pub enum TransparentKeySource {
    /// Extended keys held by the wallet.
    Software {
        xvk: AccountPubKey,
        xsk: Option<AccountPrivKey>,
        /// Set for an account with a seed, where the network has these keys.
        pq: Option<PqKeys>,
    },
    /// The external chain's incoming key of an incoming-only account:
    /// receiving addresses only, no change chain, no signing.
    Incoming { ivk: ExternalIvk },
}

impl TransparentKeySource {
    pub fn software(xvk: AccountPubKey, xsk: Option<AccountPrivKey>) -> Self {
        TransparentKeySource::Software { xvk, xsk, pq: None }
    }

    #[cfg(test)]
    pub fn with_pq(self, pq: PqKeys) -> Self {
        match self {
            TransparentKeySource::Software { xvk, xsk, .. } => {
                TransparentKeySource::Software { xvk, xsk, pq: Some(pq) }
            }
            source => source,
        }
    }

    /// The account's key source, or `None` when the account has no
    /// transparent key.
    pub async fn try_load(
        network: &Network,
        conn: &mut SqliteConnection,
        account: u32,
    ) -> Result<Option<Self>> {
        let (xsk, xvk) = get_transparent_keys(conn, account).await?;
        if let Some(xvk) = xvk {
            let pq = match post_quantum_start(network) {
                Some(_) => PqKeys::load(conn, account).await?,
                None => None,
            };
            return Ok(Some(TransparentKeySource::Software { xvk, xsk, pq }));
        }
        let ivk: Option<(Option<Vec<u8>>,)> =
            sqlx::query_as("SELECT ivk FROM transparent_accounts WHERE account = ?")
                .bind(account)
                .fetch_optional(&mut *conn)
                .await?;
        if let Some((Some(ivk),)) = ivk {
            let ivk = ExternalIvk::deserialize(&key_bytes(account, "transparent ivk", ivk)?)
                .map_err(|_| invalid_key(account, "transparent ivk"))?;
            return Ok(Some(TransparentKeySource::Incoming { ivk }));
        }
        Ok(None)
    }

    /// The account's key source; an account without one is an error.
    pub async fn load(network: &Network, conn: &mut SqliteConnection, account: u32) -> Result<Self> {
        Self::try_load(network, conn, account)
            .await?
            .ok_or_else(|| anyhow!("account {account} has no transparent key"))
    }

    pub fn is_software(&self) -> bool {
        matches!(self, TransparentKeySource::Software { .. })
    }

    /// Whether the account has post-quantum addresses.
    pub fn has_post_quantum(&self) -> bool {
        matches!(self, TransparentKeySource::Software { pq: Some(_), .. })
    }

    /// The address at `(scope, dindex)`.
    pub async fn derive(
        &self,
        network: &Network,
        scope: u32,
        dindex: u32,
    ) -> Result<DerivedTransparentAddr> {
        match self {
            TransparentKeySource::Software { pq, .. } if scope == PQ_SCOPE => pq
                .as_ref()
                .ok_or_else(|| anyhow!("an account without a seed has no post-quantum addresses"))?
                .derive(network, dindex),
            TransparentKeySource::Software { xvk, xsk, .. } => {
                let sk = xsk
                    .as_ref()
                    .map(|xsk| derive_transparent_sk(xsk, scope, dindex))
                    .transpose()?;
                let (pk, address) = derive_transparent_address(xvk, scope, dindex, false)?;
                Ok(DerivedTransparentAddr {
                    sk,
                    pk,
                    address: address.encode(network),
                })
            }
            TransparentKeySource::Incoming { ivk } => {
                if scope != 0 {
                    return Err(anyhow!(
                        "an incoming-only account has no internal (change) addresses"
                    ));
                }
                let (pk, address) = derive_transparent_address_from_ivk(ivk, dindex)?;
                Ok(DerivedTransparentAddr {
                    sk: None,
                    pk,
                    address: address.encode(network),
                })
            }
        }
    }
}

/// The outputs of a transparent bundle with a known form of receiver: the
/// number each has as an outpoint, its value and whom it pays.
pub fn transparent_outputs<A: Authorization>(
    bundle: &Bundle<A, Zatoshis>,
) -> impl Iterator<Item = (u32, u64, TransparentReceiver)> + '_ {
    let legacy = bundle.vout().iter().enumerate().filter_map(|(i, output)| {
        let to = output.recipient_address()?;
        Some((i as u32, output.value().into_u64(), TransparentReceiver::Legacy(to)))
    });
    // Numbered after the legacy ones.
    let pq = bundle.pq_outputs().iter().enumerate().filter_map(|(i, output)| {
        let to = TransparentReceiver::PqP2sh(pq_output_receiver(output));
        Some((bundle.pq_output_index(i)?, output.value().into_u64(), to))
    });
    legacy.chain(pq)
}

/// Store the account's post-quantum addresses from key index 0, where
/// ZIP 333 starts them, to its `pqindex`: all of them, as another wallet of
/// the seed may have handed out any of them (#1751). Does nothing for an
/// account without these addresses. Returns how many rows were added.
pub async fn ensure_pq_addresses(
    network: &Network,
    conn: &mut SqliteConnection,
    account: u32,
) -> Result<usize> {
    match TransparentKeySource::try_load(network, conn, account).await? {
        Some(source) => ensure_pq_addresses_of(network, conn, &source, account).await,
        None => Ok(0),
    }
}

/// [`ensure_pq_addresses`] with the account's keys already loaded.
pub async fn ensure_pq_addresses_of(
    network: &Network,
    conn: &mut SqliteConnection,
    source: &TransparentKeySource,
    account: u32,
) -> Result<usize> {
    if !source.has_post_quantum() {
        return Ok(0);
    }
    let pqindex = crate::db::get_account_pqindex(conn, account).await?;
    let stored: HashSet<u32> = sqlx::query_scalar(
        "SELECT dindex FROM transparent_address_accounts WHERE account = ?1 AND scope = ?2",
    )
    .bind(account)
    .bind(PQ_SCOPE)
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .collect();
    let mut added = 0;
    for index in (0..=pqindex).filter(|index| !stored.contains(index)) {
        if ensure_transparent_address(conn, network, source, account, PQ_SCOPE, index).await? {
            added += 1;
        }
    }
    Ok(added)
}

/// Move the account's post-quantum address to the next key index and store
/// it. Does nothing for an account without these addresses, whose first one
/// is then still at index 0. Call it in the transaction that moves `dindex`.
pub async fn advance_pq_address(
    network: &Network,
    conn: &mut SqliteConnection,
    account: u32,
) -> Result<()> {
    let source = match TransparentKeySource::try_load(network, conn, account).await? {
        Some(source) if source.has_post_quantum() => source,
        _ => return Ok(()),
    };
    sqlx::query("UPDATE accounts SET pqindex = pqindex + 1 WHERE id_account = ?")
        .bind(account)
        .execute(&mut *conn)
        .await?;
    ensure_pq_addresses_of(network, conn, &source, account).await?;
    Ok(())
}

/// Store the post-quantum addresses every account lacks up to its
/// `pqindex`. Idempotent; run when a wallet opens, for accounts older than
/// these addresses, and after a backup is restored.
pub async fn backfill_pq_addresses(network: &Network, conn: &mut SqliteConnection) -> Result<usize> {
    if post_quantum_start(network).is_none() {
        return Ok(0);
    }
    let accounts: Vec<u32> =
        sqlx::query_scalar("SELECT id_account FROM accounts WHERE seed IS NOT NULL")
            .fetch_all(&mut *conn)
            .await?;
    let mut added = 0;
    for account in accounts {
        added += ensure_pq_addresses(network, conn, account).await?;
    }
    Ok(added)
}

/// Make sure the account has its address at `(scope, dindex)` stored,
/// deriving it when missing. Returns whether a row was added.
pub async fn ensure_transparent_address(
    conn: &mut SqliteConnection,
    network: &Network,
    source: &TransparentKeySource,
    account: u32,
    scope: u32,
    dindex: u32,
) -> Result<bool> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM transparent_address_accounts
        WHERE account = ?1 AND scope = ?2 AND dindex = ?3)",
    )
    .bind(account)
    .bind(scope)
    .bind(dindex)
    .fetch_one(&mut *conn)
    .await?;
    if exists {
        return Ok(false);
    }
    let addr = source.derive(network, scope, dindex).await?;
    store_account_transparent_addr(
        conn,
        account,
        scope,
        dindex,
        addr.sk,
        &addr.pk,
        &addr.address,
        false,
    )
    .await
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::db::create_schema;
    use sqlx::Connection;
    use zcash_keys::keys::UnifiedSpendingKey;
    use zip32::AccountId;

    pub(crate) fn software_keys() -> (AccountPubKey, AccountPrivKey) {
        let seed = bip39::Mnemonic::parse(
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        )
        .unwrap()
        .to_seed("");
        let usk = UnifiedSpendingKey::from_seed(&Network::Main, &seed, AccountId::ZERO).unwrap();
        let xsk = usk.transparent().unwrap().clone();
        (xsk.to_account_pubkey(), xsk)
    }

    pub(crate) fn regtest() -> Network {
        crate::api::coin::Coin::new(Some(2)).network()
    }

    pub(crate) const PHRASE: &str =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    /// The keys of a seed account, post-quantum ones included.
    pub(crate) fn seed_source() -> TransparentKeySource {
        let (xvk, xsk) = software_keys();
        let seed = bip39::Mnemonic::parse(PHRASE).unwrap().to_seed("");
        TransparentKeySource::software(xvk, Some(xsk))
            .with_pq(PqKeys::from_seed(seed.to_vec(), 0).unwrap())
    }

    pub(crate) fn new_account(key: &str) -> crate::api::account::NewAccount {
        crate::api::account::NewAccount {
            icon: None,
            name: "a".to_string(),
            restore: true,
            key: key.to_string(),
            passphrase: None,
            fingerprint: None,
            aindex: 0,
            birth: Some(1),
            folder: String::new(),
            pools: None,
            use_internal: None,
            internal: false,
            hw: 0,
        }
    }

    async fn stored(db: &mut SqliteConnection, scope: u32) -> Result<Vec<(u32, String)>> {
        Ok(sqlx::query_as(
            "SELECT dindex, address FROM transparent_address_accounts
            WHERE scope = ? ORDER BY account, dindex",
        )
        .bind(scope)
        .fetch_all(db)
        .await?)
    }

    /// A change of derivation strands the coins already received.
    #[tokio::test]
    async fn the_derivation_of_post_quantum_addresses_is_fixed() -> Result<()> {
        let source = seed_source();
        assert!(source.has_post_quantum());
        let network = regtest();
        let at = |dindex| source.derive(&network, PQ_SCOPE, dindex);
        let first = at(0).await?;
        assert_eq!((first.sk, first.pk.len()), (None, 40));
        assert_eq!(first.address, "turegtest1kt3lgvcdj3mlnmxnzhkvrwx4c2dm0uz9ma7nqd50t77chm9metyfgdjl7k9lqh49f94c7vqghkx9pn3nsyshh86l");
        assert_eq!(at(7).await?.address, "turegtest192rvewstnx52gel6tpj2v00sr6wmpyaf3p4zy5n9cca7tlek2hwg4ukph6f6c8syma7xd8ju593p09r4lskqd32u");
        Ok(())
    }

    /// ZIP 333 starts an account's post-quantum addresses at key index 0 and
    /// numbers them one by one, whatever the index of its other addresses,
    /// which starts at the first Sapling one and skips (#1751). All of them
    /// up to the current one are stored: at its creation, on each new
    /// address, and after the fact for an account that lacks some.
    #[tokio::test]
    async fn post_quantum_addresses_are_numbered_from_zero() -> Result<()> {
        let network = regtest();
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        create_schema(&mut db).await?;
        let account =
            crate::account::new_account(&network, &mut db, &new_account(PHRASE)).await?;
        let indexes = |rows: &[(u32, String)]| rows.iter().map(|r| r.0).collect::<Vec<_>>();
        // The other addresses of this seed do not start at 0.
        assert_ne!(crate::db::get_account_dindex(&mut db, account).await?, 0);
        assert_eq!(crate::db::get_account_pqindex(&mut db, account).await?, 0);
        assert_eq!(indexes(&stored(&mut db, PQ_SCOPE).await?), [0]);

        for pqindex in [1, 2] {
            crate::account::generate_next_dindex(&network, &mut db, account).await?;
            assert_eq!(crate::db::get_account_pqindex(&mut db, account).await?, pqindex);
        }
        let post_quantum = stored(&mut db, PQ_SCOPE).await?;
        assert_eq!(indexes(&post_quantum), [0, 1, 2]);
        let source = seed_source();
        for (index, address) in &post_quantum {
            assert_eq!(source.derive(&network, PQ_SCOPE, *index).await?.address, *address);
        }

        sqlx::query("DELETE FROM transparent_address_accounts WHERE scope = ?")
            .bind(PQ_SCOPE)
            .execute(&mut db)
            .await?;
        assert_eq!(backfill_pq_addresses(&network, &mut db).await?, 3);
        assert_eq!(stored(&mut db, PQ_SCOPE).await?, post_quantum);
        assert_eq!(backfill_pq_addresses(&network, &mut db).await?, 0);
        Ok(())
    }

    /// An account without a seed has no post-quantum address.
    #[tokio::test]
    async fn an_account_without_a_seed_has_no_post_quantum_address() -> Result<()> {
        let network = regtest();
        let seed = bip39::Mnemonic::parse(PHRASE).unwrap().to_seed("");
        let ufvk = UnifiedSpendingKey::from_seed(&network, &seed, AccountId::ZERO)
            .unwrap()
            .to_unified_full_viewing_key()
            .encode(&network)
            .unwrap();
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        create_schema(&mut db).await?;
        let account = crate::account::new_account(&network, &mut db, &new_account(&ufvk)).await?;
        crate::account::generate_next_dindex(&network, &mut db, account).await?;
        assert_eq!(backfill_pq_addresses(&network, &mut db).await?, 0);
        assert!(stored(&mut db, 0).await?.len() >= 2);
        assert!(stored(&mut db, PQ_SCOPE).await?.is_empty());
        // Its first one, when it gets them, is still the one at 0.
        assert_eq!(crate::db::get_account_pqindex(&mut db, account).await?, 0);
        Ok(())
    }

    /// Mainnet has post-quantum addresses from NU8, like every network that
    /// schedules it: a seed account gets its first one, at key index 0.
    #[tokio::test]
    async fn mainnet_has_post_quantum_addresses_from_nu8() -> Result<()> {
        assert_eq!(post_quantum_start(&Network::Main), Some(3_685_000));
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        create_schema(&mut db).await?;
        let account =
            crate::account::new_account(&Network::Main, &mut db, &new_account(PHRASE)).await?;
        assert_eq!(stored(&mut db, PQ_SCOPE).await?.len(), 1);
        assert_eq!(crate::db::get_account_pqindex(&mut db, account).await?, 0);
        Ok(())
    }

    #[tokio::test]
    async fn software_source_matches_the_primitives() -> Result<()> {
        let (xvk, xsk) = software_keys();
        let with_sk = TransparentKeySource::software(xvk.clone(), Some(xsk.clone()));
        let view_only = TransparentKeySource::software(xvk.clone(), None);
        for (scope, dindex) in [(0, 0), (0, 7), (1, 3)] {
            let (pk, address) = derive_transparent_address(&xvk, scope, dindex, false)?;
            let expected = DerivedTransparentAddr {
                sk: Some(derive_transparent_sk(&xsk, scope, dindex)?),
                pk: pk.clone(),
                address: address.encode(&Network::Main),
            };
            assert_eq!(
                with_sk.derive(&Network::Main, scope, dindex).await?,
                expected
            );
            assert_eq!(
                view_only.derive(&Network::Main, scope, dindex).await?,
                DerivedTransparentAddr {
                    sk: None,
                    ..expected
                }
            );
        }
        Ok(())
    }

    /// The incoming source derives the external chain exactly as the
    /// account key does, refuses the change chain, and loads for an account
    /// that stores an incoming key alone.
    #[tokio::test]
    async fn incoming_source_derives_the_external_chain_only() -> Result<()> {
        let (xvk, _) = software_keys();
        let ivk = xvk.derive_external_ivk().unwrap();
        let full = TransparentKeySource::software(xvk, None);
        let incoming = TransparentKeySource::Incoming { ivk: ivk.clone() };
        for dindex in [0, 7] {
            assert_eq!(
                incoming.derive(&Network::Main, 0, dindex).await?,
                full.derive(&Network::Main, 0, dindex).await?
            );
        }
        assert!(incoming.derive(&Network::Main, 1, 0).await.is_err());
        assert!(!incoming.is_software());

        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        create_schema(&mut db).await?;
        sqlx::query("INSERT INTO accounts(id_account, name, aindex, dindex, def_dindex, birth, position, use_internal, hidden, saved, hw)
            VALUES (1, 'a', 0, 0, 0, 1, 1, FALSE, FALSE, FALSE, 0)")
            .execute(&mut db)
            .await?;
        crate::db::init_account_transparent(&mut db, 1, 1).await?;
        crate::db::store_account_transparent_ivk(&mut db, 1, &ivk).await?;
        assert!(matches!(
            TransparentKeySource::load(&Network::Main, &mut db, 1).await?,
            TransparentKeySource::Incoming { .. }
        ));
        Ok(())
    }

    #[tokio::test]
    async fn ensure_stores_a_missing_address_once() -> Result<()> {
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        create_schema(&mut db).await?;
        let (xvk, xsk) = software_keys();
        let source = TransparentKeySource::software(xvk, Some(xsk));
        assert!(ensure_transparent_address(&mut db, &Network::Main, &source, 1, 1, 4).await?);
        assert!(!ensure_transparent_address(&mut db, &Network::Main, &source, 1, 1, 4).await?);
        let rows: Vec<(u32, u32, String)> = sqlx::query_as(
            "SELECT scope, dindex, address FROM transparent_address_accounts WHERE account = 1",
        )
        .fetch_all(&mut db)
        .await?;
        let expected = source.derive(&Network::Main, 1, 4).await?.address;
        assert_eq!(rows, vec![(1, 4, expected)]);
        Ok(())
    }

    #[tokio::test]
    async fn load_reflects_the_account_keys() -> Result<()> {
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        create_schema(&mut db).await?;
        sqlx::query("INSERT INTO accounts(id_account, name, aindex, dindex, def_dindex, birth, position, use_internal, hidden, saved, hw)
            VALUES (1, 'a', 0, 0, 0, 1, 1, FALSE, FALSE, FALSE, 0), (2, 'b', 3, 0, 0, 1, 2, FALSE, FALSE, FALSE, 2)")
            .execute(&mut db)
            .await?;
        assert!(TransparentKeySource::try_load(&Network::Main, &mut db, 1).await?.is_none());
        assert!(TransparentKeySource::load(&Network::Main, &mut db, 1).await.is_err());
        // A Ledger account derives from the stored device key like any
        // other: without one it has no source.
        assert!(TransparentKeySource::try_load(&Network::Main, &mut db, 2).await?.is_none());
        let (xvk, _) = software_keys();
        crate::db::init_account_transparent(&mut db, 1, 1).await?;
        crate::db::store_account_transparent_vk(&mut db, 1, &xvk).await?;
        assert!(TransparentKeySource::load(&Network::Main, &mut db, 1).await?.is_software());
        Ok(())
    }
}
