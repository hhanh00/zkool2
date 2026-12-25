use std::{collections::BTreeMap, str::FromStr};

use anyhow::{Context, Result};
use bincode::{
    config::{self, Configuration, Fixint, Limit, LittleEndian},
    Decode, Encode,
};
use bip39::Mnemonic;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use futures::TryStreamExt;
use orchard::keys::{FullViewingKey, Scope, SpendingKey};
use reddsa_legacy::frost::redpallas::{
    frost::{
        keys::{KeyPackage, PublicKeyPackage},
        round1::{SigningCommitments, SigningNonces},
        round2::SignatureShare,
        SigningPackage,
    },
    keys::dkg::{round1, round2},
    Identifier, PallasBlake2b512, Randomizer,
};
use sqlx::{sqlite::SqliteRow, Connection as _, Row, SqliteConnection};
use tracing::{info, warn};
use zcash_keys::{address::UnifiedAddress, keys::UnifiedSpendingKey};
use zcash_protocol::memo::Memo;
use zip32::AccountId;

use crate::{
    account::{get_account_seed, get_orchard_vk, new_account, round_birth_height},
    api::{account::NewAccount, coin::Network},
    db::{init_account_orchard, store_account_metadata, store_account_orchard_vk},
    pay::{
        plan::{plan_transaction, PaymentRequest, PlanMode},
        sign::sign,
        pool::ALL_SHIELDED_POOLS,
        Recipient,
    },
    Client,
};

pub type P = PallasBlake2b512;

pub type PK1Map = BTreeMap<Identifier, round1::Package>;
pub type PK2Map = BTreeMap<Identifier, round2::Package>;

// ── FrostBytes ───────────────────────────────────────────────────────────────

/// Byte serialization for any type that participates in the FROST protocol.
/// Implemented for all DKG and SIGN package types.
pub trait FrostBytes: Sized {
    fn to_bytes(&self) -> Result<Vec<u8>>;
    fn from_bytes(data: &[u8]) -> Result<Self>;
}

// DKG types — all use the frost library's serialize/deserialize methods
impl FrostBytes for round1::SecretPackage {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        self.serialize().map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(data).map_err(|e| anyhow::anyhow!("{e}"))
    }
}

impl FrostBytes for round2::SecretPackage {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        self.serialize().map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(data).map_err(|e| anyhow::anyhow!("{e}"))
    }
}

impl FrostBytes for round1::Package {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        self.serialize().map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(data).map_err(|e| anyhow::anyhow!("{e}"))
    }
}

impl FrostBytes for round2::Package {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        self.serialize().map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(data).map_err(|e| anyhow::anyhow!("{e}"))
    }
}

impl FrostBytes for KeyPackage<P> {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        self.serialize().map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(data).map_err(|e| anyhow::anyhow!("{e}"))
    }
}

impl FrostBytes for PublicKeyPackage<P> {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        self.serialize().map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(data).map_err(|e| anyhow::anyhow!("{e}"))
    }
}

// SIGN types
impl FrostBytes for SigningNonces<P> {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        self.serialize().map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(data).map_err(|e| anyhow::anyhow!("{e}"))
    }
}

impl FrostBytes for SigningCommitments<P> {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        self.serialize().map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(data).map_err(|e| anyhow::anyhow!("{e}"))
    }
}

impl FrostBytes for SigningPackage<P> {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        self.serialize().map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(data).map_err(|e| anyhow::anyhow!("{e}"))
    }
}

impl FrostBytes for SignatureShare<P> {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        Ok(self.serialize())
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(data).map_err(|e| anyhow::anyhow!("{e}"))
    }
}

impl FrostBytes for Randomizer {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        Ok(self.serialize().to_vec())
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::deserialize(
            data.try_into()
                .map_err(|_| anyhow::anyhow!("bad randomizer length"))?,
        )
        .map_err(|e| anyhow::anyhow!("{e}"))
    }
}

impl<T: FrostBytes + bincode::Encode + bincode::Decode<()>> FrostBytes for Vec<T> {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        bincode::encode_to_vec(self, config::legacy()).map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        bincode::decode_from_slice(data, config::legacy())
            .map(|(v, _)| v)
            .map_err(|e| anyhow::anyhow!("{e}"))
    }
}

/// One indexed slot — used by SIGN rounds to carry one per-action package.
/// A vec of these is the `Public` type for SIGN rounds (Option A for idx).
#[derive(Encode, Decode)]
pub struct Indexed {
    pub idx: u32,
    pub data: Vec<u8>, // inner package serialized via FrostBytes
}

impl Indexed {
    pub fn new<T: FrostBytes>(idx: u32, value: &T) -> Result<Self> {
        Ok(Self {
            idx,
            data: value.to_bytes()?,
        })
    }
    pub fn decode<T: FrostBytes>(&self) -> Result<T> {
        T::from_bytes(&self.data)
    }
}

/// A vec of `Indexed` is itself `FrostBytes` — the whole bundle is the unit
/// exchanged between participants in one SIGN round message.
impl FrostBytes for Vec<Indexed> {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        bincode::encode_to_vec(self, config::legacy()).map_err(|e| anyhow::anyhow!("{e}"))
    }
    fn from_bytes(data: &[u8]) -> Result<Self> {
        bincode::decode_from_slice(data, config::legacy())
            .map(|(v, _)| v)
            .map_err(|e| anyhow::anyhow!("{e}"))
    }
}

// ── Dispatch ─────────────────────────────────────────────────────────────────

/// Addresses needed to route outgoing packages.
pub struct RouteCtx {
    /// Shared broadcast address (all participants monitor this).
    pub broadcast_address: String,
    /// Coordinator's private mailbox address.
    pub coordinator_address: String,
    /// Per-participant mailbox addresses, indexed by `from_id - 1`.
    pub peer_addresses: Vec<String>,
}

/// Encodes both the content (`P` vs `BTreeMap<Identifier, P>`) and the
/// routing strategy. The wrapper type alone determines the fan-out pattern.
pub trait Dispatch {
    type Public: FrostBytes;
    /// Produce `(address, serialized_bytes)` pairs ready for `publish()`.
    /// The engine will wrap each payload in the appropriate wire message.
    fn into_recipients(self, ctx: &RouteCtx) -> Result<Vec<(String, Vec<u8>)>>;
}

/// One package broadcast to the shared address (same bytes for every peer).
pub struct Broadcast<P>(pub P);
/// One package sent directly to the coordinator's mailbox.
pub struct ToCoordinator<P>(pub P);
/// One package per peer, each routed to that peer's private mailbox.
/// Keyed by `from_id` (1-based participant index), matching the DB column.
pub struct PerPeer<P>(pub BTreeMap<u8, P>);
/// Nothing is sent (local-only computation, e.g. DKG part3).
pub struct NoSend;

/// Multiple packages sent to the coordinator (e.g., commitments for multiple inputs).
pub struct ToCoordinatorMultiple<P>(pub Vec<P>);

impl<P: FrostBytes> Dispatch for Broadcast<P> {
    type Public = P;
    fn into_recipients(self, ctx: &RouteCtx) -> Result<Vec<(String, Vec<u8>)>> {
        Ok(vec![(ctx.broadcast_address.clone(), self.0.to_bytes()?)])
    }
}

impl<P: FrostBytes> Dispatch for ToCoordinator<P> {
    type Public = P;
    fn into_recipients(self, ctx: &RouteCtx) -> Result<Vec<(String, Vec<u8>)>> {
        Ok(vec![(ctx.coordinator_address.clone(), self.0.to_bytes()?)])
    }
}

impl<P: FrostBytes> Dispatch for PerPeer<P> {
    type Public = P;
    fn into_recipients(self, ctx: &RouteCtx) -> Result<Vec<(String, Vec<u8>)>> {
        self.0
            .into_iter()
            .map(|(from_id, pkg)| {
                let idx = from_id as usize - 1;
                let addr = ctx
                    .peer_addresses
                    .get(idx)
                    .ok_or_else(|| anyhow::anyhow!("no address for participant {}", from_id))?;
                Ok((addr.clone(), pkg.to_bytes()?))
            })
            .collect()
    }
}

impl Dispatch for NoSend {
    type Public = ();
    fn into_recipients(self, _ctx: &RouteCtx) -> Result<Vec<(String, Vec<u8>)>> {
        Ok(vec![])
    }
}

impl<P: FrostBytes + bincode::Encode + bincode::Decode<()>> Dispatch for ToCoordinatorMultiple<P> {
    type Public = Vec<P>;
    fn into_recipients(self, ctx: &RouteCtx) -> Result<Vec<(String, Vec<u8>)>> {
        let data = bincode::encode_to_vec(&self.0, config::legacy())?;
        Ok(vec![(ctx.coordinator_address.clone(), data)])
    }
}

impl FrostBytes for () {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        Ok(vec![])
    }
    fn from_bytes(_: &[u8]) -> Result<Self> {
        Ok(())
    }
}

// ── Round ─────────────────────────────────────────────────────────────────────

/// One round of a FROST protocol (DKG or SIGN).
///
/// The type chain enforces that rounds are composed correctly at compile time:
#[allow(async_fn_in_trait)]
/// `Round2::Input = Round1::Output`, `Round3::Input = Round2::Output`, etc.
///
/// - `Secret` is stored locally and never transmitted.
/// - `Outgoing` (a `Dispatch` impl) carries the public package(s) to the network.
/// - `Public` (= `Outgoing::Public`) is what peers send *us* — decoded from memos.
pub trait Round {
    /// Output of the previous round (or a seed struct for the first round).
    type Input;
    /// Input to the next round, assembled by `collect`.
    type Output;

    /// Locally stored secret for this round; never transmitted.
    type Secret: FrostBytes;
    /// Dispatch wrapper — encodes both the public payload type and its routing.
    /// Must satisfy `Outgoing::Public = Self::Public`.
    type Outgoing: Dispatch<Public = Self::Public>;
    /// Public package type received from peers (same underlying type as outgoing).
    type Public: FrostBytes;

    /// 4-byte memo prefix that identifies messages for this round.
    const PREFIX: [u8; 4];

    /// Pure: given the previous round's output, compute our secret and
    /// the outgoing package(s).
    fn produce(input: &Self::Input) -> Result<(Self::Secret, Self::Outgoing)>;

    /// Pure: once `threshold` peer packages are available, assemble the output
    /// for the next round. Receives `input` so earlier round data can be
    /// threaded through without re-fetching from the DB.
    fn collect(
        input: Self::Input,
        secret: Self::Secret,
        peers: Vec<(u8, Self::Public)>,
    ) -> Result<Self::Output>;

    // ── DB operations (each impl maps to concrete columns / tables) ──────────

    /// Load our own secret for this round, if already computed.
    async fn load_secret(conn: &mut SqliteConnection, account: u32)
        -> Result<Option<Self::Secret>>;

    /// Persist our secret for this round.
    async fn store_secret(
        conn: &mut SqliteConnection,
        account: u32,
        secret: &Self::Secret,
    ) -> Result<()>;

    /// Persist a public package received from `from_id`.
    async fn store_public(
        conn: &mut SqliteConnection,
        account: u32,
        from_id: u8,
        public: &Self::Public,
    ) -> Result<()>;

    /// Load all received public packages for this round.
    async fn load_publics(
        conn: &mut SqliteConnection,
        account: u32,
    ) -> Result<Vec<(u8, Self::Public)>>;
}

// ── Memo ingest ──────────────────────────────────────────────────────────────

/// Decode memos from `mailbox_account`, filter by `R::PREFIX`, deserialize
/// each as a `FrostMessage`, and store the public package via `R::store_public`.
///
/// Idempotent: `dkg_peers`' primary key `(account, round, from_id)` dedups,
/// so re-ingesting the same memos is a no-op.
pub async fn decode_dkg_memos<R: Round>(
    conn: &mut SqliteConnection,
    account: u32,
    mailbox_account: u32,
) -> Result<()> {
    let (participant_count,) =
        sqlx::query_as::<_, (u8,)>("SELECT n FROM dkg_params WHERE account = ?")
            .bind(account)
            .fetch_one(&mut *conn)
            .await?;
    let pkgs = sqlx::query("SELECT memo_bytes FROM memos WHERE account = ?")
        .bind(mailbox_account)
        .map(|row: SqliteRow| {
            let memo_bytes: Vec<u8> = row.get(0);
            if let Ok(Memo::Arbitrary(pkg_bytes)) = Memo::from_bytes(&memo_bytes) {
                if pkg_bytes.len() < 4 || pkg_bytes[0..4] != R::PREFIX {
                    return None;
                }
                bincode::decode_from_slice::<FrostMessage, _>(&pkg_bytes[4..], memo_config())
                    .ok()
                    .map(|(msg, _)| msg)
            } else {
                None
            }
        })
        .fetch_all(&mut *conn)
        .await?;

    for msg in pkgs.into_iter().flatten() {
        if !(1..=participant_count).contains(&msg.from_id) {
            info!(
                "ignoring DKG memo with invalid participant id {}",
                msg.from_id
            );
            continue;
        }
        if let Ok(public) = R::Public::from_bytes(&msg.data) {
            R::store_public(conn, account, msg.from_id, &public).await?;
        }
    }
    Ok(())
}

/// Wire message used during DKG rounds.
#[derive(Encode, Decode)]
pub struct FrostMessage {
    pub from_id: u8,
    pub data: Vec<u8>,
}

impl FrostMessage {
    pub fn encode_with_prefix(&self, prefix: &[u8]) -> Result<Vec<u8>> {
        let mut data = vec![];
        data.extend_from_slice(prefix);
        bincode::encode_into_std_write(self, &mut data, config::legacy())?;
        Ok(data)
    }
}

/// Wire message used during the signing rounds.
#[derive(Encode, Decode, Clone, Debug, PartialEq, Eq)]
pub struct FrostSigMessage {
    pub sighash: [u8; 32],
    pub from_id: u16,
    pub idx: u32,
    pub data: Vec<u8>,
    /// Optional ed25519 signature by the sender's round-0 message key. If
    /// present it covers every other field, the routing ones included. A
    /// member that has no round-0 key (a dkg-0 group, a restored member)
    /// sends unsigned messages, which are accepted.
    pub signature: Option<[u8; 64]>,
    /// On commitments: the sender's FROST verifying share, so that the
    /// coordinator can rebuild the public key package without having
    /// stored one. The coordinator's mailbox address is not a field here:
    /// it is the session's first message (`data` under the CRD1 prefix),
    /// since members need it before they can send commitments.
    pub verifying_share: Option<Vec<u8>>,
}

impl FrostSigMessage {
    pub fn encode_with_prefix(&self, prefix: &[u8]) -> Result<Vec<u8>> {
        let mut data = vec![];
        data.extend_from_slice(prefix);
        bincode::encode_into_std_write(self, &mut data, config::legacy())?;
        Ok(data)
    }

    /// What the signature covers: the message's own wire encoding with the
    /// signature cleared. Every variable-length field is length-prefixed
    /// and every optional one is tagged, so no two messages share a
    /// payload; a bare concatenation would let bytes move between `data`
    /// and the verifying share under the same signature.
    fn signed_payload(&self) -> Result<Vec<u8>> {
        let unsigned = Self {
            signature: None,
            ..self.clone()
        };
        Ok(bincode::encode_to_vec(&unsigned, config::legacy())?)
    }

    pub fn sign(&mut self, signing_key: &SigningKey) -> Result<()> {
        let signature = Signer::sign(signing_key, &self.signed_payload()?);
        self.signature = Some(signature.to_bytes());
        Ok(())
    }

    /// True when the message is unsigned, or signed by `verifying_key`.
    pub fn verify(&self, verifying_key: &VerifyingKey) -> bool {
        let Some(signature) = self.signature else {
            return true; // no round-0 key on the sender's side
        };
        let Ok(payload) = self.signed_payload() else {
            return false;
        };
        verifying_key
            .verify_strict(&payload, &Signature::from_bytes(&signature))
            .is_ok()
    }
}

#[cfg(test)]
mod sig_message_tests {
    use super::*;
    use rand_core_legacy::OsRng;

    #[test]
    fn a_memo_whose_length_prefix_exceeds_a_memo_is_rejected_before_allocating() {
        // FrostMessage: `from_id` u8, then `data` with a fixed u64 length
        // (legacy encoding) claiming 16 GB.
        let mut bytes = vec![1u8];
        bytes.extend_from_slice(&(16u64 << 30).to_le_bytes());
        bytes.push(0);
        let err = match bincode::decode_from_slice::<FrostMessage, _>(&bytes, memo_config()) {
            Ok(_) => panic!("decoded a 16 GB length prefix"),
            Err(e) => e,
        };
        assert!(matches!(err, bincode::error::DecodeError::LimitExceeded), "{err:?}");

        // A genuine message still decodes.
        let msg = FrostMessage { from_id: 1, data: vec![9, 8, 7] };
        let encoded = msg.encode_with_prefix(b"TEST").unwrap();
        let (decoded, _) =
            bincode::decode_from_slice::<FrostMessage, _>(&encoded[4..], memo_config()).unwrap();
        assert_eq!(decoded.data, vec![9, 8, 7]);
    }

    #[test]
    fn the_signature_covers_the_verifying_share() {
        let key = SigningKey::generate(&mut OsRng);
        let mut msg = FrostSigMessage {
            sighash: [7u8; 32],
            from_id: 2,
            idx: 1,
            data: vec![1, 2, 3],
            signature: None,
            verifying_share: Some(vec![4, 5, 6]),
        };
        assert!(msg.verify(&key.verifying_key()), "unsigned is accepted");
        msg.sign(&key).unwrap();
        assert!(msg.verify(&key.verifying_key()));

        let bytes = msg.encode_with_prefix(b"CMT6").unwrap();
        let (decoded, _) =
            bincode::decode_from_slice::<FrostSigMessage, _>(&bytes[4..], config::legacy())
                .unwrap();
        assert_eq!(decoded, msg);

        let mut forged = msg.clone();
        forged.data = vec![3, 2, 1];
        assert!(!forged.verify(&key.verifying_key()));
        let mut forged = msg.clone();
        forged.verifying_share = Some(vec![6, 5, 4]);
        assert!(!forged.verify(&key.verifying_key()));
        assert!(!msg.verify(&SigningKey::generate(&mut OsRng).verifying_key()));
    }

    /// Field boundaries are part of what is signed: the same bytes split
    /// differently between fields, or an absent field made present and
    /// empty, is a different message.
    #[test]
    fn moving_bytes_between_fields_breaks_the_signature() {
        let key = SigningKey::generate(&mut OsRng);
        let mut msg = FrostSigMessage {
            sighash: [7u8; 32],
            from_id: 2,
            idx: 1,
            data: vec![1, 2, 3, 4, 5, 6],
            signature: None,
            verifying_share: None,
        };
        msg.sign(&key).unwrap();

        let mut shifted = msg.clone();
        shifted.data = vec![1, 2, 3];
        shifted.verifying_share = Some(vec![4, 5, 6]);
        assert!(!shifted.verify(&key.verifying_key()));

        let mut empty_share = msg.clone();
        empty_share.verifying_share = Some(vec![]);
        assert!(!empty_share.verify(&key.verifying_key()));
    }
}

/// The broadcast account's Orchard spending key, from the mnemonic the
/// participant addresses hash to: the `sk` of ZIP 2005, shared by every
/// member since the first DKG. ZIP 32 makes it depend on the network.
pub fn broadcast_sk(network: &Network, addresses: &[String]) -> Result<SpendingKey> {
    let mnemonic = Mnemonic::from_str(&broadcast_seed(addresses))?;
    let seed = mnemonic.to_seed("");
    let usk = UnifiedSpendingKey::from_seed(network, &seed, AccountId::ZERO)?;
    usk.orchard()
        .cloned()
        .context("spending key has no orchard key")
}

/// The broadcast account of one signing session: a child of the group's
/// `sk` keyed by the transaction being signed, so that every session has
/// its own address and an account that received nothing before the
/// transaction existed. Every member derives it from the shared PCZT and
/// `sk`, so a restored member needs nothing else. The DKG keeps the
/// account `sk` itself builds, having no transaction to key on.
///
/// The session knows the transaction by its sighash: FROST spends only
/// shielded notes, and ZIP 244 makes the shielded signature digest of a
/// transaction without transparent inputs equal to its txid. Signing the
/// same PCZT again therefore lands on the same account, memos of the
/// earlier attempt included, as it did with the group's account.
pub fn session_broadcast_sk(
    network: &Network,
    sk: &SpendingKey,
    txid: &[u8],
) -> Result<SpendingKey> {
    let seed = blake2b_simd::Params::new()
        .hash_length(32)
        .personal(b"Zcash_FROST_Sess")
        .to_state()
        .update(sk.to_bytes())
        .update(txid)
        .finalize();
    let usk = UnifiedSpendingKey::from_seed(network, seed.as_bytes(), AccountId::ZERO)?;
    usk.orchard()
        .cloned()
        .context("spending key has no orchard key")
}

#[cfg(test)]
mod session_account_tests {
    use super::*;

    #[test]
    fn session_keys_follow_the_transaction() {
        let network = Network::Main;
        let sk = SpendingKey::from_bytes([7u8; 32]).unwrap();
        let a = session_broadcast_sk(&network, &sk, &[1u8; 32]).unwrap();
        let b = session_broadcast_sk(&network, &sk, &[2u8; 32]).unwrap();
        let other = SpendingKey::from_bytes([8u8; 32]).unwrap();
        let c = session_broadcast_sk(&network, &other, &[1u8; 32]).unwrap();
        assert_eq!(
            a.to_bytes(),
            session_broadcast_sk(&network, &sk, &[1u8; 32]).unwrap().to_bytes(),
            "deterministic"
        );
        assert_ne!(a.to_bytes(), b.to_bytes(), "one account per transaction");
        assert_ne!(a.to_bytes(), c.to_bytes(), "one account per group");
        assert_ne!(a.to_bytes(), sk.to_bytes(), "never the group's own account");
    }
}

/// The group's `sk`: stored in `dkg_params` (dkg-2 accounts, restored
/// accounts), or rederived from the stored addresses and cached there.
pub async fn group_sk(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<SpendingKey> {
    let (stored, n): (Option<Vec<u8>>, u8) =
        sqlx::query_as("SELECT sk, n FROM dkg_params WHERE account = ?")
            .bind(account)
            .fetch_one(&mut *connection)
            .await
            .context("Fetch dkg_params")?;
    if let Some(sk) = stored {
        let sk: [u8; 32] = sk
            .try_into()
            .map_err(|_| anyhow::anyhow!("stored sk is not 32 bytes"))?;
        return Option::from(SpendingKey::from_bytes(sk)).context("stored sk is invalid");
    }
    let addresses = get_addresses(&mut *connection, account, n).await?;
    anyhow::ensure!(
        addresses.iter().all(|a| !a.is_empty()),
        "the group spending key is not stored and the participant addresses are incomplete"
    );
    let sk = broadcast_sk(network, &addresses)?;
    sqlx::query("UPDATE dkg_params SET sk = ?1 WHERE account = ?2")
        .bind(sk.to_bytes().to_vec())
        .bind(account)
        .execute(&mut *connection)
        .await?;
    Ok(sk)
}

/// A unified address carrying only the Orchard receiver at index 0: the
/// form every frost helper address takes on chain.
pub fn orchard_only_address(network: &Network, fvk: &FullViewingKey) -> String {
    let address = fvk.address_at(0u64, Scope::External);
    UnifiedAddress::from_receivers(Some(address), None, None, None, None)
        .unwrap()
        .encode(network)
}

/// The broadcast account built from an `sk`, without creating it: a
/// view-only internal account whose Orchard key is `sk`'s. For the group's
/// own `sk` it is the account the address hash produced at DKG time; for a
/// session key (see [`session_broadcast_sk`]) it is that session's.
pub async fn lookup_broadcast_account_from_sk(
    network: &Network,
    connection: &mut SqliteConnection,
    sk: &SpendingKey,
) -> Result<Option<(u32, String)>> {
    let fvk = FullViewingKey::from(sk);
    let r: Option<(u32,)> = sqlx::query_as(
        "SELECT a.id_account FROM accounts a
        JOIN orchard_accounts o ON a.id_account = o.account
        WHERE o.xvk = ?1 AND a.internal = 1",
    )
    .bind(fvk.to_bytes().to_vec())
    .fetch_optional(&mut *connection)
    .await?;
    Ok(r.map(|(id,)| (id, orchard_only_address(network, &fvk))))
}

/// The broadcast account built from `sk`, created if missing (see
/// [`lookup_broadcast_account_from_sk`]).
pub async fn ensure_broadcast_account_from_sk(
    network: &Network,
    connection: &mut SqliteConnection,
    sk: &SpendingKey,
    birth_height: u32,
) -> Result<(u32, String)> {
    if let Some(found) = lookup_broadcast_account_from_sk(network, connection, sk).await? {
        return Ok(found);
    }
    let birth_height = round_birth_height(birth_height);
    let fvk = FullViewingKey::from(sk);
    let mut tx = connection.begin().await?;
    let account =
        store_account_metadata(&mut *tx, "frost-broadcast", &None, &None, birth_height, false, true)
            .await?;
    init_account_orchard(network, &mut *tx, account, birth_height).await?;
    store_account_orchard_vk(&mut *tx, account, &fvk).await?;
    tx.commit().await?;
    let address = orchard_only_address(network, &fvk);
    info!("Broadcast address: {address}");
    Ok((account, address))
}

/// The private mailbox account for signing, from the seed recorded in
/// `dkg_params`; created with a fresh seed when none is recorded (a
/// restored member). Needs no participant addresses. Returns the account
/// and its address.
pub async fn ensure_mailbox_from_seed(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    birth_height: u32,
) -> Result<(u32, String)> {
    // One transaction, taken for writing: see `get_mailbox_account`.
    let mut tx = connection.begin_with("BEGIN IMMEDIATE").await?;
    let (seed,): (String,) = sqlx::query_as("SELECT seed FROM dkg_params WHERE account = ?1")
        .bind(account)
        .fetch_one(&mut *tx)
        .await
        .context("Fetch dkg_params")?;
    let existing: Option<(u32,)> = if seed.is_empty() {
        None
    } else {
        sqlx::query_as("SELECT id_account FROM accounts WHERE seed = ?1")
            .bind(&seed)
            .fetch_optional(&mut *tx)
            .await?
    };
    let mailbox = match existing {
        Some((mailbox,)) => mailbox,
        None => {
            info!("Creating mailbox account");
            let na = NewAccount {
                name: "frost-mailbox".to_string(),
                icon: None,
                restore: true,
                key: seed.clone(),
                passphrase: None,
                fingerprint: None,
                aindex: 0,
                birth: Some(birth_height),
                folder: "".to_string(),
                pools: None,
                use_internal: Some(false),
                internal: true,
                hw: 0,
            };
            let mailbox = new_account(network, &mut tx, &na).await?;
            if seed.is_empty() {
                let seed = get_account_seed(&mut tx, mailbox)
                    .await?
                    .context("mailbox seed not found")?;
                sqlx::query("UPDATE dkg_params SET seed = ?1 WHERE account = ?2")
                    .bind(&seed.mnemonic)
                    .bind(account)
                    .execute(&mut *tx)
                    .await?;
            }
            mailbox
        }
    };
    let address = mailbox_address(network, &mut tx, mailbox).await?;
    tx.commit().await?;
    Ok((mailbox, address))
}

/// The Orchard-only unified address of a helper account.
pub async fn mailbox_address(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<String> {
    let fvk = get_orchard_vk(&mut *connection, account)
        .await?
        .context("mailbox account has no Orchard key")?;
    Ok(orchard_only_address(network, &fvk))
}

/// How many bytes an arbitrary memo carries: the 512-byte memo field less
/// the 0xFF marker `to_arb_memo` prepends. Every protocol message, prefix
/// included, has to fit in this.
pub const ARB_MEMO_CAPACITY: usize = 511;

/// bincode config for decoding a protocol message read from a memo: the
/// `legacy()` encoding the messages are written with, bounded by one memo.
/// A memo is written by whoever pays the mailbox, and bincode allocates a
/// byte vector at the length its prefix claims before reading it, so an
/// unbounded decode lets a crafted memo ask for gigabytes (#1540). Encoding
/// keeps the plain `legacy()` config: the limit changes no byte on the wire,
/// and the size tests measure messages past the capacity.
pub fn memo_config() -> Configuration<LittleEndian, Fixint, Limit<ARB_MEMO_CAPACITY>> {
    config::legacy().with_limit::<ARB_MEMO_CAPACITY>()
}

/// Wrap raw bytes as a Zcash arbitrary memo (0xFF prefix).
pub fn to_arb_memo(data: &[u8]) -> Vec<u8> {
    let mut memo_bytes = vec![0xFF];
    memo_bytes.extend_from_slice(data);
    memo_bytes
}

/// Send a Zcash transaction carrying the given `(address, memo)` recipients,
/// funded from `account`. Returns the transaction ID hex string.
/// Props key under which the DKG records the txid of its last published
/// message, and the one the signing session uses.
pub const DKG_LAST_TXID_PROP: &str = "dkg_last_txid";
pub const SIGN_LAST_TXID_PROP: &str = "frost_last_txid";

/// A protocol message is published write-ahead (#1565): the signed
/// transaction, its txid and its expiry height are committed under [key],
/// with the locks on the notes it spends, before it is broadcast. From then
/// on the wallet can always resend exactly those bytes, so a crash between
/// the commit and the broadcast, or a transaction the mempool dropped, is
/// repaired by the next pass rather than waited on. A resend of a
/// transaction the node already has is a no-op.
///
/// The marker is cleared when the funding account's scan records the
/// transaction ([`publish_unmined`]), or when the tip passes its expiry
/// height ([`publish_expired`]), which also unlocks its inputs so the next
/// message is planned afresh.
fn publish_tx_prop(key: &str) -> String {
    format!("{key}_tx")
}

fn publish_expiry_prop(key: &str) -> String {
    format!("{key}_expiry")
}

/// Plans, signs and stages the message transaction for [recipients] from
/// [account], in the caller's transaction: the notes it spends are locked
/// and the marker is written, nothing is sent. Returns the transaction
/// bytes for [`send_staged`]. An unfundable message fails with the
/// planner's `NoFeasibleSelection`, as before.
pub async fn stage_publish(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    client: &mut Client,
    recipients: &[(&str, Vec<u8>)],
    key: &str,
) -> Result<Vec<u8>> {
    let recipients = recipients
        .iter()
        .map(|(address, data)| Recipient {
            address: address.to_string(),
            amount: 0,
            pools: None,
            user_memo: None,
            memo_bytes: Some(to_arb_memo(data)),
            price: None,
            asset_base: [0u8; 32].to_vec(),
            asset_name: None,
        })
        .collect::<Vec<_>>();
    let request = PaymentRequest {
        recipients,
        src_pools: ALL_SHIELDED_POOLS,
        ..Default::default()
    };
    let pczt = plan_transaction(
        network,
        connection,
        client,
        account,
        &request,
        &PlanMode::Standard,
    )
    .await
    .context("plan_transaction in protocol publish")?;
    let expiry = *pczt::Pczt::parse(&pczt.pczt)
        .map_err(|e| anyhow::anyhow!("invalid PCZT: {e:?}"))?
        .global()
        .expiry_height();
    let pczt = sign(network, connection, account, pczt, &())
        .await
        .context("sign_transaction in protocol publish")?;
    let tx_bytes = crate::pay::plan::extract_transaction(&pczt)
        .await
        .context("extract_transaction in protocol publish")?;
    let txid = crate::pay::broadcast::parse_transaction(&tx_bytes)
        .context("the signed message transaction does not parse")?
        .txid();

    crate::pay::broadcast::lock_spent_notes(connection, account, &tx_bytes).await?;
    crate::db::put_prop(connection, key, &hex::encode(txid.as_ref())).await?;
    crate::db::put_prop(connection, &publish_tx_prop(key), &hex::encode(&tx_bytes)).await?;
    crate::db::put_prop(connection, &publish_expiry_prop(key), &expiry.to_string()).await?;
    Ok(tx_bytes)
}

/// Broadcasts staged bytes. A failure is the caller's to report; the marker
/// stays, and the next pass resends.
pub async fn send_staged(client: &mut Client, tx_bytes: &[u8]) -> Result<String> {
    let sent = crate::pay::broadcast::post(client, tx_bytes).await?;
    Ok(sent.response)
}

/// Resends the transaction staged under [key], if any. A rejection is
/// logged, not returned: the node already holding the transaction answers
/// one, and so does a transaction the scan is about to record.
pub async fn resend_publish(
    connection: &mut SqliteConnection,
    client: &mut Client,
    key: &str,
) -> Result<()> {
    let Some(tx_hex) = crate::db::get_prop(connection, &publish_tx_prop(key)).await? else {
        return Ok(());
    };
    let tx_bytes = hex::decode(&tx_hex).context("the staged message transaction is not hex")?;
    match crate::pay::broadcast::post(client, &tx_bytes).await {
        Ok(sent) => info!("resent protocol message {}", sent.response),
        Err(e) => warn!("resending the protocol message: {e}"),
    }
    Ok(())
}

/// Forgets the message staged under [key].
pub async fn clear_publish(connection: &mut SqliteConnection, key: &str) -> Result<()> {
    for prop in [key.to_string(), publish_tx_prop(key), publish_expiry_prop(key)] {
        sqlx::query("DELETE FROM props WHERE key = ?")
            .bind(prop)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

/// Whether the message recorded under [key] is still unmined: the funding
/// account's scan has not recorded its transaction yet. A protocol publishes
/// its next message only once the last one is mined, so that two messages
/// never compete for the same note and a funds wait means short funds. A
/// marker whose transaction is recorded is cleared here. A marker that is
/// not a txid is an error: only a write to `props` produces one, and it
/// must not pass for "nothing pending".
pub async fn publish_unmined(
    connection: &mut SqliteConnection,
    key: &str,
    funding_account: u32,
) -> Result<bool> {
    let Some(txid_hex) = crate::db::get_prop(connection, key).await? else {
        return Ok(false);
    };
    let txid = hex::decode(&txid_hex)
        .ok()
        .filter(|txid| txid.len() == 32)
        .with_context(|| format!("the {key} marker is not a transaction id: {txid_hex}"))?;
    // The server reports a txid in display order, the scan stores it in
    // internal order; accept either.
    let reversed: Vec<u8> = txid.iter().rev().copied().collect();
    let (mined,): (bool,) = sqlx::query_as(
        "SELECT EXISTS(SELECT 1 FROM transactions WHERE account = ? AND (txid = ? OR txid = ?))",
    )
    .bind(funding_account)
    .bind(&txid)
    .bind(&reversed)
    .fetch_one(&mut *connection)
    .await?;
    if mined {
        clear_publish(connection, key).await?;
    }
    Ok(!mined)
}

/// Whether the tip has passed the expiry of the message staged under [key].
/// Then the network will never mine it: the marker is cleared and the notes
/// it locked are released, so the next pass plans the message afresh.
pub async fn publish_expired(
    connection: &mut SqliteConnection,
    key: &str,
    funding_account: u32,
    height: u32,
) -> Result<bool> {
    let Some(expiry) = crate::db::get_prop(connection, &publish_expiry_prop(key)).await? else {
        return Ok(false);
    };
    let expiry: u32 = expiry
        .parse()
        .with_context(|| format!("the {key} expiry marker is not a height: {expiry}"))?;
    if expiry == 0 || height < expiry {
        return Ok(false);
    }
    warn!("protocol message under {key} expired at {expiry}, tip is {height}; it will be rebuilt");
    if let Some(tx_hex) = crate::db::get_prop(connection, &publish_tx_prop(key)).await? {
        let tx_bytes = hex::decode(&tx_hex).context("the staged message transaction is not hex")?;
        crate::pay::broadcast::unlock_spent_notes(connection, funding_account, &tx_bytes).await?;
    }
    clear_publish(connection, key).await?;
    Ok(true)
}

#[cfg(test)]
mod publish_tests {
    use super::*;
    use crate::db::create_schema;

    async fn wallet() -> SqliteConnection {
        let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        create_schema(&mut db).await.unwrap();
        db
    }

    async fn stage(db: &mut SqliteConnection, key: &str, txid: &str, expiry: u32) {
        crate::db::put_prop(db, key, txid).await.unwrap();
        crate::db::put_prop(db, &publish_tx_prop(key), "00").await.unwrap();
        crate::db::put_prop(db, &publish_expiry_prop(key), &expiry.to_string()).await.unwrap();
    }

    const TXID: &str = "0101010101010101010101010101010101010101010101010101010101010101";

    #[tokio::test]
    async fn the_marker_clears_once_the_scan_records_the_transaction() {
        let mut db = wallet().await;
        assert!(!publish_unmined(&mut db, SIGN_LAST_TXID_PROP, 2).await.unwrap());
        stage(&mut db, SIGN_LAST_TXID_PROP, TXID, 1000).await;
        assert!(publish_unmined(&mut db, SIGN_LAST_TXID_PROP, 2).await.unwrap());
        sqlx::query("INSERT INTO transactions(txid, height, account) VALUES (?, 900, 2)")
            .bind(hex::decode(TXID).unwrap())
            .execute(&mut db)
            .await
            .unwrap();
        assert!(!publish_unmined(&mut db, SIGN_LAST_TXID_PROP, 2).await.unwrap());
        assert!(crate::db::get_prop(&mut db, SIGN_LAST_TXID_PROP).await.unwrap().is_none());
        assert!(crate::db::get_prop(&mut db, &publish_tx_prop(SIGN_LAST_TXID_PROP))
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn the_marker_clears_past_its_expiry_and_not_before() {
        let mut db = wallet().await;
        stage(&mut db, DKG_LAST_TXID_PROP, TXID, 1000).await;
        assert!(!publish_expired(&mut db, DKG_LAST_TXID_PROP, 2, 999).await.unwrap());
        assert!(publish_unmined(&mut db, DKG_LAST_TXID_PROP, 2).await.unwrap());
        assert!(publish_expired(&mut db, DKG_LAST_TXID_PROP, 2, 1000).await.unwrap());
        assert!(!publish_unmined(&mut db, DKG_LAST_TXID_PROP, 2).await.unwrap());
        assert!(!publish_expired(&mut db, DKG_LAST_TXID_PROP, 2, 5000).await.unwrap());
    }

    #[tokio::test]
    async fn a_malformed_marker_is_an_error() {
        let mut db = wallet().await;
        crate::db::put_prop(&mut db, SIGN_LAST_TXID_PROP, "not a txid").await.unwrap();
        let m = publish_unmined(&mut db, SIGN_LAST_TXID_PROP, 2)
            .await
            .unwrap_err()
            .to_string();
        assert!(m.contains("not a transaction id"), "{m}");
    }
}

/// The participant's private DKG mailbox: an internal account whose seed
/// is recorded in `dkg_params` and whose address is the participant's row
/// of `dkg_addresses`. Created when missing, in one transaction taken for
/// writing up front, so an interrupted attempt leaves nothing and two
/// callers cannot each create one: the seed and the address always name
/// the same account. Returns the account and its address.
pub async fn get_mailbox_account(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    self_id: u8,
    birth_height: u32,
) -> Result<(u32, String)> {
    let mut tx = connection.begin_with("BEGIN IMMEDIATE").await?;

    // seed or empty string if not set
    let seed = sqlx::query_as::<_, (String,)>("SELECT seed FROM dkg_params WHERE account = ?1")
        .bind(account)
        .fetch_optional(&mut *tx)
        .await?
        .map(|row| row.0)
        .unwrap_or_default();
    let stored_address = sqlx::query_as::<_, (String,)>(
        "SELECT address FROM dkg_addresses WHERE account = ? AND from_id = ?",
    )
    .bind(account)
    .bind(self_id)
    .fetch_optional(&mut *tx)
    .await?
    .map(|a| a.0);
    let existing = if !seed.is_empty() {
        sqlx::query_as::<_, (u32,)>("SELECT id_account FROM accounts WHERE seed = ?1")
            .bind(&seed)
            .fetch_optional(&mut *tx)
            .await?
            .map(|row| row.0)
    } else {
        None
    };

    let mailbox = match existing {
        Some(mailbox) => mailbox,
        None => {
            info!("Creating mailbox account");
            // The account does not exist, create it with a random seed
            let na = NewAccount {
                name: "frost-mailbox".to_string(),
                icon: None,
                restore: true,
                key: seed.clone(),
                passphrase: None,
                fingerprint: None,
                aindex: 0,
                birth: Some(birth_height),
                folder: "".to_string(),
                pools: None,
                use_internal: Some(false),
                internal: true,
                hw: 0,
            };
            let mailbox = new_account(network, &mut tx, &na).await?;
            let seed = get_account_seed(&mut tx, mailbox)
                .await?
                .context("mailbox seed not found")?;
            sqlx::query("UPDATE dkg_params SET seed = ?1 WHERE account = ?2")
                .bind(&seed.mnemonic)
                .bind(account)
                .execute(&mut *tx)
                .await?;
            mailbox
        }
    };

    let address = mailbox_address(network, &mut tx, mailbox).await?;
    match stored_address {
        Some(stored) if stored == address => {}
        stored => {
            // No row yet, or one left by an earlier version that could split
            // the pair: the stored address belonged to an account the seed
            // no longer names, so no account could ever read from it.
            if let Some(stored) = stored {
                warn!(
                    "mailbox address of participant {self_id} ({stored}) is not the mailbox \
                     account's; replacing it with {address}"
                );
            }
            sqlx::query(
                "INSERT INTO dkg_addresses (account, from_id, address) VALUES (?1, ?2, ?3)
                ON CONFLICT(account, from_id) DO UPDATE SET address = excluded.address",
            )
            .bind(account)
            .bind(self_id)
            .bind(&address)
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;
    Ok((mailbox, address))
}

/// Seed of the shared broadcast account: a deterministic function of the
/// participant addresses, so every participant derives the same account.
fn broadcast_seed(addresses: &[String]) -> String {
    let mut state = blake2b_simd::Params::new()
        .hash_length(32)
        .personal(b"Zcash__FROST_DKG")
        .to_state();
    for a in addresses.iter() {
        state.update(a.as_bytes());
    }
    let hash = state.finalize();
    let m = Mnemonic::from_entropy(hash.as_ref()).expect("Failed to create mnemonic from hash");
    m.to_string()
}

/// Look up the shared broadcast account without creating it. Returns the
/// account id and its encoded unified address, or `None` when the account
/// does not exist or any participant address is still missing.
pub async fn lookup_broadcast_account(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<Option<(u32, String)>> {
    let addresses = sqlx::query_as::<_, (String,)>(
        "SELECT address FROM dkg_addresses WHERE account = ?1 ORDER BY from_id",
    )
    .bind(account)
    .fetch_all(&mut *connection)
    .await?;
    let addresses = addresses.into_iter().map(|row| row.0).collect::<Vec<_>>();
    if addresses.iter().any(|a| a.is_empty()) {
        return Ok(None);
    }
    let seed = broadcast_seed(&addresses);

    let r = sqlx::query_as::<_, (u32, Vec<u8>)>(
        "SELECT a.id_account, o.xvk FROM accounts a
        JOIN orchard_accounts o ON a.id_account = o.account
        WHERE seed = ?1",
    )
    .bind(&seed)
    .fetch_optional(&mut *connection)
    .await?;
    match r {
        None => Ok(None),
        Some((account, xvk)) => {
            let fvk = FullViewingKey::from_bytes(&xvk.try_into().unwrap())
                .expect("Failed to create shared FVK");
            let address = fvk.address_at(0u64, Scope::External);
            let ua = UnifiedAddress::from_receivers(Some(address), None, None, None, None).unwrap();
            Ok(Some((account, ua.encode(network))))
        }
    }
}

/// Get (and create if needed) the shared broadcast address for
/// communication between all participants in the group.
/// It is derived from the hash of the participant private mailbox addresses.
///
pub async fn get_coordinator_broadcast_account(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    height: u32,
) -> Result<(u32, String)> {
    let addresses = sqlx::query_as::<_, (String,)>(
        "SELECT address FROM dkg_addresses WHERE account = ?1 ORDER BY from_id",
    )
    .bind(account)
    .fetch_all(&mut *connection)
    .await?;
    let addresses = addresses.into_iter().map(|row| row.0).collect::<Vec<_>>();
    let seed = broadcast_seed(&addresses);

    let (account, broadcast_address) = loop {
        // Check if the account already exists
        let r = sqlx::query_as::<_, (u32, Vec<u8>)>(
            "SELECT a.id_account, o.xvk FROM accounts a
            JOIN orchard_accounts o ON a.id_account = o.account
            WHERE seed = ?1",
        )
        .bind(&seed)
        .fetch_optional(&mut *connection)
        .await?;

        match r {
            None => {
                // The account does not exist, create it
                let na = NewAccount {
                    name: "frost-broadcast".to_string(),
                    icon: None,
                    restore: true,
                    key: seed.to_string(),
                    passphrase: None,
                    fingerprint: None,
                    aindex: 0,
                    birth: Some(height),
                    folder: "".to_string(),
                    pools: None,
                    use_internal: Some(false),
                    internal: true,
                    hw: 0,
                };
                new_account(network, &mut *connection, &na).await?;
                // Loop again to retrieve the account
            }
            Some((account, xvk)) => {
                let fvk = FullViewingKey::from_bytes(&xvk.try_into().unwrap())
                    .expect("Failed to create shared FVK");
                let address = fvk.address_at(0u64, Scope::External);
                let ua =
                    UnifiedAddress::from_receivers(Some(address), None, None, None, None).unwrap();
                let broadcast_address = ua.encode(network);
                info!("Broadcast address: {broadcast_address}");
                break (account, broadcast_address);
            }
        }
    };

    Ok((account, broadcast_address))
}

pub async fn get_addresses(
    connection: &mut SqliteConnection,
    account: u32,
    n: u8,
) -> Result<Vec<String>> {
    let mut addresses = vec![String::new(); n as usize];
    let mut rs = sqlx::query_as::<_, (u8, String)>(
        "SELECT from_id, address FROM dkg_addresses WHERE account = ?1",
    )
    .bind(account)
    .fetch(connection);
    while let Some((from_id, address)) = rs.try_next().await? {
        addresses[(from_id - 1) as usize] = address;
    }

    Ok(addresses)
}

#[cfg(test)]
mod mailbox_tests {
    use super::*;
    use crate::{account::new_account, db::create_schema};

    const NETWORK: Network = Network::Main;

    async fn wallet() -> Result<(SqliteConnection, u32)> {
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        create_schema(&mut db).await?;
        let funding = new_account(
            &NETWORK,
            &mut db,
            &NewAccount {
                name: "funding".into(),
                icon: None,
                restore: false,
                key: String::new(),
                passphrase: None,
                fingerprint: None,
                aindex: 0,
                birth: Some(1),
                folder: String::new(),
                pools: None,
                use_internal: Some(false),
                internal: false,
                hw: 0,
            },
        )
        .await?;
        sqlx::query(
            "INSERT INTO dkg_params(account, id, n, t, seed, birth_height) VALUES (?, 1, 2, 2, '', 1)",
        )
        .bind(funding)
        .execute(&mut db)
        .await?;
        Ok((db, funding))
    }

    async fn pair(db: &mut SqliteConnection, funding: u32) -> Result<(String, Option<String>, i64)> {
        let (seed,): (String,) = sqlx::query_as("SELECT seed FROM dkg_params WHERE account = ?")
            .bind(funding)
            .fetch_one(&mut *db)
            .await?;
        let address: Option<(String,)> =
            sqlx::query_as("SELECT address FROM dkg_addresses WHERE account = ? AND from_id = 1")
                .bind(funding)
                .fetch_optional(&mut *db)
                .await?;
        let mailboxes: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM accounts WHERE name = 'frost-mailbox'")
                .fetch_one(&mut *db)
                .await?;
        Ok((seed, address.map(|a| a.0), mailboxes.0))
    }

    #[tokio::test]
    async fn an_interrupted_creation_leaves_nothing_and_the_retry_is_consistent() -> Result<()> {
        let (mut db, funding) = wallet().await?;
        // The last write of the creation fails, as a crash or a lock timeout
        // there would.
        sqlx::query(
            "CREATE TRIGGER fail_seed BEFORE UPDATE OF seed ON dkg_params
             BEGIN SELECT RAISE(FAIL, 'boom'); END",
        )
        .execute(&mut db)
        .await?;
        assert!(get_mailbox_account(&NETWORK, &mut db, funding, 1, 1).await.is_err());
        assert_eq!(
            pair(&mut db, funding).await?,
            (String::new(), None, 0),
            "nothing of the failed attempt is stored"
        );

        sqlx::query("DROP TRIGGER fail_seed").execute(&mut db).await?;
        let (mailbox, address) = get_mailbox_account(&NETWORK, &mut db, funding, 1, 1).await?;
        let (seed, stored, mailboxes) = pair(&mut db, funding).await?;
        assert_eq!(mailboxes, 1);
        assert_eq!(stored.as_deref(), Some(address.as_str()));
        let mailbox_seed = get_account_seed(&mut db, mailbox).await?.unwrap().mnemonic;
        assert_eq!(seed, mailbox_seed, "the seed names the account the address belongs to");
        assert_eq!(mailbox_address(&NETWORK, &mut db, mailbox).await?, address);

        let again = get_mailbox_account(&NETWORK, &mut db, funding, 1, 1).await?;
        assert_eq!(again, (mailbox, address), "a later call finds the same pair");
        assert_eq!(pair(&mut db, funding).await?.2, 1, "and creates nothing");
        Ok(())
    }

    #[tokio::test]
    async fn an_address_no_account_can_serve_is_replaced() -> Result<()> {
        let (mut db, funding) = wallet().await?;
        // What the old code left after a split: an address row, no seed.
        sqlx::query("INSERT INTO dkg_addresses(account, from_id, address) VALUES (?, 1, 'u1stale')")
            .bind(funding)
            .execute(&mut db)
            .await?;
        let (mailbox, address) = get_mailbox_account(&NETWORK, &mut db, funding, 1, 1).await?;
        let (seed, stored, _) = pair(&mut db, funding).await?;
        assert_eq!(stored.as_deref(), Some(address.as_str()));
        assert_ne!(address, "u1stale");
        assert_eq!(seed, get_account_seed(&mut db, mailbox).await?.unwrap().mnemonic);
        Ok(())
    }
}

#[cfg(test)]
mod conflict_tests {
    use super::*;
    use crate::db::create_schema;
    use crate::frost::dkg::DkgRound1;
    use rand_core_legacy::OsRng;
    use reddsa_legacy::frost::redpallas::keys::dkg;
    use sqlx::Connection;

    /// The memo bytes a wallet stores for a round-1 package from `from_id`.
    fn round1_memo(from_id: u8) -> Vec<u8> {
        let (_, pkg) = dkg::part1(u16::from(from_id).try_into().unwrap(), 2, 2, OsRng).unwrap();
        let payload = FrostMessage {
            from_id,
            data: pkg.to_bytes().unwrap(),
        }
        .encode_with_prefix(&DkgRound1::PREFIX)
        .unwrap();
        let mut arbitrary = [0u8; 511];
        arbitrary[..payload.len()].copy_from_slice(&payload);
        Memo::Arbitrary(Box::new(arbitrary)).encode().as_array().to_vec()
    }

    /// Two distinct round-1 packages both claiming participant 2 do not
    /// race for the slot: the second is a conflict, reported as an error
    /// rather than dropped silently (#1550).
    #[tokio::test]
    async fn two_packages_for_one_participant_are_a_conflict() {
        let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        create_schema(&mut db).await.unwrap();
        sqlx::query("INSERT INTO dkg_params(account, id, n, t, seed, birth_height) VALUES (1, 1, 2, 2, '', 1)")
            .execute(&mut db)
            .await
            .unwrap();
        for (vout, memo) in [round1_memo(2), round1_memo(2)].into_iter().enumerate() {
            sqlx::query("INSERT INTO memos(account, height, tx, pool, vout, memo_bytes) VALUES (2, 1, 1, 1, ?, ?)")
                .bind(vout as u32)
                .bind(memo)
                .execute(&mut db)
                .await
                .unwrap();
        }
        let err = decode_dkg_memos::<DkgRound1>(&mut db, 1, 2)
            .await
            .unwrap_err()
            .to_string();
        assert_eq!(err, "conflicting round-1 package for participant 2");
    }
}
