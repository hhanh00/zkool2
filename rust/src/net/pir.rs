//! Private lookup of transaction details (#1769).
//!
//! `GetTransaction` tells the server which transaction the wallet cares
//! about. Enhance PIR returns the same parts of an Ironwood action, asked
//! for by its position in the commitment tree, without the server learning
//! the position. It covers Mainnet's Ironwood actions only.
//!
//! A record is what a compact block leaves out of an action. Everything the
//! wallet already has (nullifier, commitment, ephemeral key, start of the
//! ciphertext) is not in it: [`PirAction`] puts the two halves together.
//!
//! Nothing here falls back to a public request. A lookup that fails is a
//! [`PirError`], and what to do about it is the caller's decision.

use std::sync::Mutex;

use anyhow::Result;
use futures::StreamExt as _;
use hyper::Method;
use orchard::{
    keys::{Diversifier, IncomingViewingKey, OutgoingViewingKey, PreparedIncomingViewingKey},
    note::{AssetBase, ExtractedNoteCommitment, NoteVersion, Nullifier, RandomSeed, Rho},
    note_encryption::{CompactAction, IronwoodDomain, IronwoodNoteEncryption},
    value::{NoteValue, ValueCommitment},
    Address, Note,
};
use sqlx::SqliteConnection;
use zakura_pir_client::enhance::{
    transport::{
        Client as EnhanceClient, Method as PirMethod, PendingClient, Request, ResponseBody,
        Transport, MAX_SESSION_BYTES,
    },
    AcceptedAnchor, ClientError, ClientResourceLimits, EnhanceRecord, GenerationAcceptance,
    PROTOCOL_REVISION,
};
use zakura_pir_protocol::endpoint::Endpoint;
use zcash_note_encryption::{
    note_bytes::NoteBytesData, try_note_decryption, try_output_recovery_with_ovk, Domain as _,
    EphemeralKeyBytes, ShieldedOutput,
};
use zcash_protocol::consensus::{NetworkUpgrade, Parameters as _};

use crate::{api::coin::Network, lwd::CompactOrchardAction, net::http::Route, Client};

/// The server used when the wallet names none, for transaction details and
/// transparent lookups. The clients add the `/enhance/v1` and
/// `/transparent/v1` parts themselves. It serves the shard schema the
/// transparent lookups read (#1788).
pub const DEFAULT_SERVER: &str = "https://rpc.fastz.cash";

/// The wallet property that holds the server. Absent or empty: the default,
/// so that a later release can move it.
pub const SERVER_PROP: &str = "pir_url";

/// The wallet property that holds the [`PirMode`].
pub const MODE_PROP: &str = "pir_mode";

const COMPACT_BYTES: usize = 52;
const ENC_BYTES: usize = 580;

/// The largest table the protocol defines, and how many of them stay set up
/// at a time.
const LIMITS: ClientResourceLimits = ClientResourceLimits::with_cache(32_768, 2);

/// Why a private lookup gave no record. The text is shown to the user.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PirError {
    #[error("private details are available on Mainnet only")]
    NotMainnet,
    #[error("the private details server can't be reached: {0}")]
    Unreachable(String),
    #[error("the private details server is busy")]
    Busy,
    #[error("the private details server returned unreadable data: {0}")]
    Unreadable(String),
    /// Retrying does not help: the server speaks another protocol revision.
    #[error("the private details server needs a newer version of the app")]
    UpdateNeeded,
    /// The wallet's own server did not say what is at the height the PIR
    /// server is at, for example because it has not reached it yet.
    #[error("the private details server's position can't be checked: {0}")]
    Unchecked(String),
    #[error("the private details server and your server are not on the same chain")]
    WrongChain,
    /// The action is newer than what the server has indexed.
    #[error("the private details server has not reached this transaction yet")]
    NotYetCovered,
    /// Its recent blocks hold too few transactions to hide it among (#1788).
    #[error(
        "the private details server has too few recent transactions to hide this one among yet"
    )]
    TooFewRecent,
}

impl PirError {
    /// The server changed what it serves, as it does when a block arrives:
    /// asking again after a refresh can succeed.
    fn is_stale(error: &ClientError) -> bool {
        matches!(error.http_status(), Some(409 | 410))
    }
}

impl From<&ClientError> for PirError {
    fn from(error: &ClientError) -> Self {
        match error {
            ClientError::Row(error) => Self::from(error.as_ref()),
            ClientError::OutsideCoverage(_) => Self::NotYetCovered,
            ClientError::HttpStatus(429 | 503) => Self::Busy,
            ClientError::HttpStatus(status) => Self::Unreachable(format!("HTTP status {status}")),
            ClientError::Transport(error) => Self::Unreachable(error.clone()),
            error => Self::Unreadable(error.to_string()),
        }
    }
}

/// How the wallet fetches the details of its transactions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PirMode {
    /// From the wallet's server, by transaction id.
    #[default]
    Off,
    /// Privately, and publicly what a private lookup can't give.
    WhenPossible,
    /// Privately only.
    Always,
}

impl PirMode {
    /// The setting of this wallet: off where there is no private lookup,
    /// whatever is stored.
    pub async fn load(network: &Network, connection: &mut SqliteConnection) -> Result<Self> {
        if !matches!(network, Network::Main) {
            return Ok(Self::Off);
        }
        let mode = crate::db::get_prop(connection, MODE_PROP).await?;
        Ok(mode.map(|mode| Self::parse(&mode)).unwrap_or_default())
    }

    /// A value this version doesn't know counts as the most private one: it
    /// must not turn the public lookups on (#1801).
    fn parse(mode: &str) -> Self {
        [Self::Off, Self::WhenPossible]
            .into_iter()
            .find(|m| m.as_str() == mode)
            .unwrap_or(Self::Always)
    }

    /// As the wallet property stores it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::WhenPossible => "when_possible",
            Self::Always => "always",
        }
    }
}

/// The server this wallet uses.
pub async fn server_url(connection: &mut SqliteConnection) -> Result<String> {
    let url = crate::db::get_prop(connection, SERVER_PROP).await?;
    Ok(url
        .filter(|url| !url.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_SERVER.to_string()))
}

/// Refuses an address the client would refuse later: it takes HTTPS, or
/// plain HTTP to this machine.
pub fn check_server_url(url: &str) -> Result<()> {
    let endpoint = Endpoint::parse(url)?;
    anyhow::ensure!(
        endpoint.is_https() || endpoint.is_loopback(),
        "the server address must start with https://"
    );
    Ok(())
}

/// The client's requests over the wallet's selected transport.
pub struct HttpTransport {
    route: Route,
}

impl HttpTransport {
    pub fn new(route: Route) -> Self {
        Self { route }
    }
}

impl Transport for HttpTransport {
    async fn execute(&self, request: Request) -> Result<ResponseBody, ClientError> {
        // Enforces the limit of this very request; the route only caps what
        // is held in memory.
        let mut collector = request.response_body();
        let method = match request.method {
            PirMethod::Get => Method::GET,
            PirMethod::Post => Method::POST,
        };
        let response = self
            .route
            .request(method, &request.url, request.body, &[], MAX_SESSION_BYTES)
            .await
            .map_err(|e| ClientError::Transport(format!("{e:#}")))?;
        if !response.status.is_success() {
            return Err(ClientError::HttpStatus(response.status.as_u16()));
        }
        collector.extend(&response.body)?;
        Ok(collector.finish())
    }
}

/// Remembers the protocol revision the server announced. The client reports
/// another revision like any other malformed manifest, and the two need
/// different advice: one is retried, the other needs an update.
struct Announced<T> {
    inner: T,
    revision: Mutex<Option<String>>,
}

impl<T: Transport> Transport for Announced<T> {
    async fn execute(&self, request: Request) -> Result<ResponseBody, ClientError> {
        #[derive(serde::Deserialize)]
        struct Revision {
            protocol_revision: String,
        }
        let is_init = request.url.ends_with("/init");
        let response = self.inner.execute(request).await?;
        if is_init {
            *self.revision.lock().unwrap() = serde_json::from_slice::<Revision>(response.as_ref())
                .ok()
                .map(|r| r.protocol_revision);
        }
        Ok(response)
    }
}

/// A server whose position on the chain was checked against the wallet's
/// own server.
pub struct PirSession<T> {
    transport: Announced<T>,
    url: String,
    network: Network,
    client: EnhanceClient,
}

impl<T: Transport> PirSession<T> {
    pub async fn open(
        network: &Network,
        transport: T,
        url: &str,
        lwd: &mut Client,
    ) -> Result<Self, PirError> {
        if !matches!(network, Network::Main) {
            return Err(PirError::NotMainnet);
        }
        let transport = Announced {
            inner: transport,
            revision: Mutex::new(None),
        };
        let pending = fetch_manifest(&transport, url).await?;
        let anchor = own_anchor(network, lwd, pending.manifest().anchor_height).await?;
        let acceptance = acceptance(network, anchor)?;
        let client = pending.accept(&acceptance).map_err(|e| rejected(&e))?;
        Ok(Self {
            transport,
            url: url.to_string(),
            network: *network,
            client,
        })
    }

    /// The records at `positions`, or why there is none, one entry per
    /// distinct position. Positions of one row cost one request; rows are
    /// asked for one after the other. The caller keeps what it wants to
    /// commit together in one call: nothing is returned before the end.
    pub async fn records(
        &mut self,
        lwd: &mut Client,
        positions: &[u64],
    ) -> Vec<(u64, Result<EnhanceRecord, PirError>)> {
        let mut wanted = positions.to_vec();
        let mut found = vec![];
        // A block that arrives meanwhile makes the server change tables once;
        // a second change in the same call is left to the caller's retry.
        for attempt in 0..2 {
            if self.client.refresh_due() {
                if let Err(e) = self.refresh(lwd).await {
                    found.extend(wanted.into_iter().map(|p| (p, Err(e.clone()))));
                    break;
                }
            }
            let mut stale = vec![];
            match self
                .client
                .query_batch(&self.transport, wanted.iter().copied())
            {
                Ok(results) => {
                    futures::pin_mut!(results);
                    while let Some(result) = results.next().await {
                        match result.record {
                            Err(e) if attempt == 0 && PirError::is_stale(&e) => {
                                stale.push(result.position)
                            }
                            record => found
                                .push((result.position, record.map_err(|e| PirError::from(&e)))),
                        }
                    }
                }
                Err(e) => {
                    let e = PirError::from(&e);
                    found.extend(wanted.iter().map(|p| (*p, Err(e.clone()))));
                }
            }
            if stale.is_empty() {
                break;
            }
            wanted = stale;
        }
        found
    }

    async fn refresh(&mut self, lwd: &mut Client) -> Result<(), PirError> {
        let pending = fetch_manifest(&self.transport, &self.url).await?;
        let anchor = own_anchor(&self.network, lwd, pending.manifest().anchor_height).await?;
        let acceptance = acceptance(&self.network, anchor)?;
        self.client
            .accept_routing(pending, &acceptance)
            .map_err(|e| rejected(&e))
    }
}

async fn fetch_manifest<T: Transport>(
    transport: &Announced<T>,
    url: &str,
) -> Result<PendingClient, PirError> {
    PendingClient::fetch(transport, url).await.map_err(|e| {
        let announced = transport.revision.lock().unwrap();
        match announced.as_deref() {
            Some(revision) if revision != PROTOCOL_REVISION => PirError::UpdateNeeded,
            _ => PirError::from(&e),
        }
    })
}

/// A manifest that is well formed but not accepted does not describe the
/// chain the wallet's server is on.
fn rejected(error: &ClientError) -> PirError {
    tracing::warn!("PIR manifest rejected: {error}");
    match error {
        ClientError::Generation(_) => PirError::WrongChain,
        error => PirError::from(error),
    }
}

/// What the wallet's own server has at `height`. The height is the PIR
/// server's, the same for every wallet, so asking for it reveals nothing.
async fn own_anchor(
    network: &Network,
    lwd: &mut Client,
    height: u64,
) -> Result<AcceptedAnchor, PirError> {
    let unchecked = |e: anyhow::Error| PirError::Unchecked(format!("{e:#}"));
    let at = u32::try_from(height).map_err(|e| unchecked(e.into()))?;
    let block = lwd.block(network, at).await.map_err(unchecked)?;
    let mut hash: [u8; 32] = block
        .hash
        .as_slice()
        .try_into()
        .map_err(|_| unchecked(anyhow::anyhow!("block {at} has no hash")))?;
    // The manifest shows it the way explorers do.
    hash.reverse();
    let (_, _, ironwood) = crate::sync::get_tree_state(network, lwd, at)
        .await
        .map_err(unchecked)?;
    Ok(AcceptedAnchor::new(height, hash, ironwood.size() as u64))
}

fn acceptance(network: &Network, anchor: AcceptedAnchor) -> Result<GenerationAcceptance, PirError> {
    let activation = network
        .activation_height(NetworkUpgrade::Nu6_3)
        .ok_or(PirError::NotMainnet)?;
    Ok(GenerationAcceptance::new(
        "main",
        u32::from(activation).into(),
        anchor,
        LIMITS,
    ))
}

/// What `outputs.pir_data` says of an output whose recipient and amount are
/// not known yet.
#[derive(Clone, Debug, PartialEq)]
pub enum PirData {
    /// What a private lookup of it needs.
    Action(PendingAction),
    /// No private lookup covers it: a Sapling output, or a transparent one.
    PublicOnly,
    /// The amounts of the transaction leave more than its fee unexplained,
    /// and the server does not say that a transparent output took it. Its
    /// word or its data may be wrong, or the payment was made without an
    /// outgoing key.
    Unexplained,
}

impl PirData {
    /// `None` for an action a private lookup can't complete.
    pub fn to_bytes(&self) -> Option<Vec<u8>> {
        match self {
            Self::Action(action) => action.to_bytes(),
            Self::PublicOnly => Some(vec![1]),
            Self::Unexplained => Some(vec![0]),
        }
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Ok(match bytes {
            [1] => Self::PublicOnly,
            [0] => Self::Unexplained,
            _ => Self::Action(PendingAction::from_bytes(bytes)?),
        })
    }
}

/// An action whose details are still to be looked up: where it is in the
/// commitment tree, and its compact form. Compact blocks are not kept, so
/// the scan stores this.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingAction {
    pub position: u32,
    pub compact: CompactOrchardAction,
}

impl PendingAction {
    const BYTES: usize = 4 + 3 * 32 + COMPACT_BYTES;

    /// `None` if a part does not have its size: the action is not one a
    /// private lookup can complete.
    pub fn to_bytes(&self) -> Option<Vec<u8>> {
        let c = &self.compact;
        let sized = [&c.nullifier, &c.cmx, &c.ephemeral_key]
            .iter()
            .all(|part| part.len() == 32)
            && c.ciphertext.len() == COMPACT_BYTES;
        sized.then(|| {
            [
                &self.position.to_le_bytes()[..],
                &c.nullifier,
                &c.cmx,
                &c.ephemeral_key,
                &c.ciphertext,
            ]
            .concat()
        })
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        anyhow::ensure!(
            bytes.len() == Self::BYTES,
            "invalid size of a pending action: {}",
            bytes.len()
        );
        let (position, rest) = bytes.split_at(4);
        Ok(Self {
            position: u32::from_le_bytes(position.try_into()?),
            compact: CompactOrchardAction {
                nullifier: rest[..32].to_vec(),
                cmx: rest[32..64].to_vec(),
                ephemeral_key: rest[64..96].to_vec(),
                ciphertext: rest[96..].to_vec(),
            },
        })
    }
}

/// The compact form of the Ironwood action that gave the wallet a note. The
/// sender derived all of it from the note, whose `rho` is the nullifier of
/// the same action. `None` if the parts are not those of a note.
pub fn compact_action(
    ivk: &IncomingViewingKey,
    diversifier: &[u8],
    value: u64,
    rho: &[u8],
    rseed: &[u8],
) -> Option<CompactOrchardAction> {
    let diversifier = Diversifier::from_bytes(diversifier.try_into().ok()?);
    let rho = Rho::from_bytes(&rho.try_into().ok()?).into_option()?;
    let rseed = RandomSeed::from_bytes(rseed.try_into().ok()?, &rho).into_option()?;
    let note = Note::from_parts(
        ivk.address(diversifier),
        NoteValue::from_raw(value),
        AssetBase::zatoshi(),
        rho,
        rseed,
        NoteVersion::V3,
    )
    .into_option()?;
    let cmx: ExtractedNoteCommitment = note.commitment().into();
    // The memo does not change the start of the ciphertext.
    let encryption = IronwoodNoteEncryption::new(None, note, [0; 512]);
    let enc = encryption.encrypt_note_plaintext();
    Some(CompactOrchardAction {
        nullifier: rho.to_bytes().to_vec(),
        cmx: cmx.to_bytes().to_vec(),
        ephemeral_key: IronwoodDomain::epk_bytes(encryption.epk()).0.to_vec(),
        ciphertext: enc.as_ref()[..COMPACT_BYTES].to_vec(),
    })
}

/// An Ironwood action made whole again: the half the scan saw and the half
/// the PIR server returned. Nothing ties the second to the first but the
/// decryption: a wrong record simply does not decrypt.
pub struct PirAction {
    compact: CompactAction,
    enc_ciphertext: NoteBytesData<ENC_BYTES>,
    cv_net: ValueCommitment,
    out_ciphertext: [u8; 80],
}

impl PirAction {
    pub fn new(compact: &CompactOrchardAction, record: &EnhanceRecord) -> Result<Self> {
        let invalid = |what: &str| anyhow::anyhow!("invalid {what} in an Ironwood action");
        let array = |bytes: &[u8], what: &str| -> Result<[u8; 32]> {
            bytes.try_into().map_err(|_| invalid(what))
        };
        let start: [u8; COMPACT_BYTES] = compact
            .ciphertext
            .as_slice()
            .try_into()
            .map_err(|_| invalid("ciphertext"))?;
        let nullifier = Nullifier::from_bytes(&array(&compact.nullifier, "nullifier")?)
            .into_option()
            .ok_or_else(|| invalid("nullifier"))?;
        let cmx = ExtractedNoteCommitment::from_bytes(&array(&compact.cmx, "commitment")?)
            .into_option()
            .ok_or_else(|| invalid("commitment"))?;
        let epk = EphemeralKeyBytes(array(&compact.ephemeral_key, "ephemeral key")?);
        let cv_net = ValueCommitment::from_bytes(record.cv_net())
            .into_option()
            .ok_or_else(|| invalid("value commitment"))?;

        let mut enc = [0; ENC_BYTES];
        enc[..COMPACT_BYTES].copy_from_slice(&start);
        enc[COMPACT_BYTES..].copy_from_slice(record.enc_ciphertext_suffix());
        Ok(Self {
            compact: CompactAction::from_parts(nullifier, cmx, epk, start),
            enc_ciphertext: NoteBytesData(enc),
            cv_net,
            out_ciphertext: *record.out_ciphertext(),
        })
    }

    fn domain(&self) -> IronwoodDomain {
        IronwoodDomain::for_compact_action(&self.compact)
    }

    /// The note and memo, if it was sent to `ivk`.
    pub fn received(&self, ivk: &PreparedIncomingViewingKey) -> Option<(Note, Address, [u8; 512])> {
        try_note_decryption(&self.domain(), ivk, self)
    }

    /// The note and memo, if it was sent with `ovk`.
    pub fn sent(&self, ovk: &OutgoingViewingKey) -> Option<(Note, Address, [u8; 512])> {
        try_output_recovery_with_ovk(
            &self.domain(),
            ovk,
            self,
            &self.cv_net,
            &self.out_ciphertext,
        )
    }
}

impl ShieldedOutput<IronwoodDomain> for PirAction {
    fn ephemeral_key(&self) -> EphemeralKeyBytes {
        <CompactAction as ShieldedOutput<IronwoodDomain>>::ephemeral_key(&self.compact)
    }

    fn cmstar(&self) -> &ExtractedNoteCommitment {
        <CompactAction as ShieldedOutput<IronwoodDomain>>::cmstar(&self.compact)
    }

    fn enc_ciphertext(&self) -> Option<&NoteBytesData<ENC_BYTES>> {
        Some(&self.enc_ciphertext)
    }

    fn enc_ciphertext_compact(&self) -> NoteBytesData<COMPACT_BYTES> {
        <CompactAction as ShieldedOutput<IronwoodDomain>>::enc_ciphertext_compact(&self.compact)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// The manifest of the public server on 2026-12-19.
    const MANIFEST: &str = include_str!("testdata/pir_init.json");

    /// The record of position 1,668,072 as the public server returned it,
    /// printed by [`mainnet`]: the first output of the coinbase of block
    /// 3,691,799.
    const RECORD: &str =
        "9eec08a9d0d0bebcdc13ce0cf98de91769184b8d98cb988248900c78399204a7026bd63c6f80e6f5\
        44ef4487c3b8519c5e7ba9a192759fa8863a0a67cab78152277e8352cabe2f55c7f0993cce4225fa\
        beb687b64f369c9e3d4f024475d60e4df50d82be92eb0a158a33523a1567b477ded5ab7953e25fcb\
        1df120be896fd89936096e68b57028bfd12a21a2a106aba527ead4b06eac8afdfe7d4d530420fbcc\
        1336ecbc9daf0ca7ed1690c5501b6f38255b7a7c6a01edd8a27874f3a27ea45b374b693b3d502a51\
        e60a11483fb249e37c796fd6f46c85f49d0ec74f764e516949ec315839787f55e94d7cf4804e0afc\
        7291472507fb5c31eb12575c3a2815a890870bcf8eb25c2e4765d719a561ed16246af26ae605fb20\
        470611ec503749d5b8407420360f67be3429d5e66b783adcddd0c3575728284ef1c6793be2d81b83\
        317a9f1eadafd65cd2692291035af2831d94a47993db47197819946408301ccbdc5bbf357c1fddd3\
        3450381744664a3b73138bcd33ad572b6e415a50aa4a707ae3efd97921360616de58682469be7433\
        0f042b0f6929509fccc6b3e46614be2620ccf9e5706ae32780baa0a777ed1a4995c41605d7487d1c\
        26e0fffc11fb1e5dd2667fc25a2b907f001c3ad3dccea4468a65a8989a3b75a860b4767f9ac54572\
        40b26a0f6e365e1f2967615108842d2e702790b8a190965f35691d4da7aa8a493b1276fbac937b31\
        8d46184f5ef9ba0050d38e6ddad96cf3d8cfa5a748b9073b785fb82537facfb9bbe9bebaf41f9a2e\
        e9aae77bcbe5a99f20261949205950d3dd95e4fc6a55d645c6e83a953c7289e88f22adcf97c378e1\
        e8b1ae6806f7070fb26c0f5c9c1f688b1242465616cb18771d08cfa1361c1f71dc58d06cd60d1ba2\
        00175538000000000000000000";

    /// The compact half of the same action.
    pub(crate) fn recorded_compact() -> CompactOrchardAction {
        let bytes = |s: &str| hex::decode(s).unwrap();
        CompactOrchardAction {
            nullifier: bytes("85702f86fb60597ca9c246f536db8572281d58c68120ae4a015bc3340408100a"),
            cmx: bytes("1c86ec6562998f05d0c8dfc372624276129b80d50be18d0f55f338bd663b3606"),
            ephemeral_key: bytes(
                "fc395f14ea7a2c130855a3e700959a04b6409929880d4b3dc2d52d688dab1d0d",
            ),
            ciphertext: bytes(
                "a3aaa7d278ddd19f06fc6513d96771c0a367f6a883efe081000b4a2bcd0323bf30380f9c509ced1f\
                 afd85338daa279992434c8e9",
            ),
        }
    }

    fn recorded_record() -> [u8; 653] {
        hex::decode(RECORD).unwrap().try_into().unwrap()
    }

    #[test]
    fn a_recorded_mainnet_action_is_read_with_the_outgoing_key() {
        let record = EnhanceRecord::from_bytes(recorded_record()).unwrap();
        let action = PirAction::new(&recorded_compact(), &record).unwrap();
        let (note, _, memo) = action.sent(&[0; 32].into()).unwrap();
        assert_eq!(note.value().inner(), 41_691_868);
        assert_eq!(memo[0], 0xf6, "an empty memo");
        assert!(
            action.sent(&[1; 32].into()).is_none(),
            "another key reads nothing"
        );
    }

    /// Nothing authenticates a record but this: a byte changed in the memo
    /// or in the sender's part makes it unreadable, not wrong.
    #[test]
    fn a_changed_record_is_not_read() {
        for at in [0, 300, 527, 528, 560, 639] {
            let mut bytes = recorded_record();
            bytes[at] ^= 1;
            let record = EnhanceRecord::from_bytes(bytes).unwrap();
            let read = PirAction::new(&recorded_compact(), &record)
                .ok()
                .and_then(|action| action.sent(&[0; 32].into()));
            assert!(read.is_none(), "byte {at}");
        }
    }

    #[test]
    fn a_received_memo_is_read_with_the_incoming_key() {
        use orchard::{
            keys::{FullViewingKey, Scope, SpendingKey},
            note::{AssetBase, NoteVersion, RandomSeed, Rho},
            note_encryption::IronwoodNoteEncryption,
            value::NoteValue,
        };
        let key = |n: u8| FullViewingKey::from(&SpendingKey::from_bytes([n; 32]).unwrap());
        let (ours, other) = (key(7), key(9));
        let rho = Rho::from_bytes(&[3; 32]).unwrap();
        let note = Note::from_parts(
            ours.address_at(0u32, Scope::External),
            NoteValue::from_raw(5000),
            AssetBase::zatoshi(),
            rho,
            RandomSeed::from_bytes([4; 32], &rho).unwrap(),
            NoteVersion::V3,
        )
        .unwrap();
        let mut memo = [0; 512];
        memo[..5].copy_from_slice(b"hello");
        let encryption = IronwoodNoteEncryption::new(None, note, memo);
        let enc = encryption.encrypt_note_plaintext();
        let cmx: ExtractedNoteCommitment = note.commitment().into();
        let compact = CompactOrchardAction {
            nullifier: rho.to_bytes().to_vec(),
            cmx: cmx.to_bytes().to_vec(),
            ephemeral_key: IronwoodDomain::epk_bytes(encryption.epk()).0.to_vec(),
            ciphertext: enc.as_ref()[..COMPACT_BYTES].to_vec(),
        };
        // The parts only the sender can read do not matter to the receiver.
        let mut record = recorded_record();
        record[..528].copy_from_slice(&enc.as_ref()[COMPACT_BYTES..]);
        let record = EnhanceRecord::from_bytes(record).unwrap();

        let action = PirAction::new(&compact, &record).unwrap();
        let ivk =
            |key: &FullViewingKey| PreparedIncomingViewingKey::new(&key.to_ivk(Scope::External));
        let (found, _, read) = action.received(&ivk(&ours)).unwrap();
        assert_eq!(found.value().inner(), 5000);
        assert_eq!(read, memo);
        assert!(action.received(&ivk(&other)).is_none());
    }

    /// A server that answers every request the same way.
    struct Fixed(Result<String, u16>);

    impl Transport for Fixed {
        async fn execute(&self, request: Request) -> Result<ResponseBody, ClientError> {
            let body = self.0.as_ref().map_err(|s| ClientError::HttpStatus(*s))?;
            let mut response = request.response_body();
            response.extend(body.as_bytes())?;
            Ok(response.finish())
        }
    }

    async fn manifest(answer: Result<String, u16>) -> Result<PendingClient, PirError> {
        let transport = Announced {
            inner: Fixed(answer),
            revision: Mutex::new(None),
        };
        fetch_manifest(&transport, DEFAULT_SERVER).await
    }

    #[tokio::test]
    async fn a_manifest_that_cannot_be_used_says_why() {
        assert!(manifest(Ok(MANIFEST.to_string())).await.is_ok());
        let newer = MANIFEST.replace(PROTOCOL_REVISION, "ironwood-enhance-pir-v10");
        assert_ne!(newer, MANIFEST);
        for (answer, expected) in [
            (Ok(newer), PirError::UpdateNeeded),
            // A revision whose manifest this client cannot even parse.
            (
                Ok(r#"{"protocol_revision":"ironwood-enhance-pir-v11"}"#.to_string()),
                PirError::UpdateNeeded,
            ),
            (Err(503), PirError::Busy),
            (Err(429), PirError::Busy),
            (
                Err(404),
                PirError::Unreachable("HTTP status 404".to_string()),
            ),
        ] {
            assert_eq!(manifest(answer).await.err(), Some(expected));
        }
        let garbage = manifest(Ok("<html>".to_string())).await.err();
        assert!(
            matches!(garbage, Some(PirError::Unreadable(_))),
            "{garbage:?}"
        );
    }

    /// The server's word on where it is is not enough: the wallet's own
    /// server must have the same block and the same number of actions there.
    #[tokio::test]
    async fn a_server_on_another_chain_is_refused() {
        let pending = manifest(Ok(MANIFEST.to_string())).await.unwrap();
        let (height, size) = {
            let m = pending.manifest();
            (m.anchor_height, m.coverage.records)
        };
        let hash: [u8; 32] = hex::decode(&pending.manifest().anchor_block_hash)
            .unwrap()
            .try_into()
            .unwrap();
        for (anchor, accepted) in [
            (AcceptedAnchor::new(height, hash, size), true),
            (AcceptedAnchor::new(height, [9; 32], size), false),
            (AcceptedAnchor::new(height, hash, size + 1), false),
        ] {
            let pending = manifest(Ok(MANIFEST.to_string())).await.unwrap();
            let acceptance = acceptance(&Network::Main, anchor).unwrap();
            let result = pending.accept(&acceptance).map_err(|e| rejected(&e));
            if accepted {
                assert!(result.is_ok());
            } else {
                assert_eq!(result.err(), Some(PirError::WrongChain));
            }
        }
    }

    /// Every lookup runs inside the app's multi-threaded runtime.
    #[test]
    fn lookups_can_move_between_threads() {
        fn check<F: Send>(_: fn(&'static mut PirSession<HttpTransport>, &'static mut Client) -> F) {
        }
        check(|session, lwd| session.records(lwd, &[]));
    }

    /// One request to a server on this machine, which answers `response`.
    async fn over_http(response: &'static [u8]) -> (String, Result<PendingClient, PirError>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/base", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            socket.write_all(response).await.unwrap();
            let line = String::from_utf8(request).unwrap();
            line.lines().next().unwrap().to_string()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let transport = Announced {
            inner: HttpTransport::new(Route::Direct(client)),
            revision: Mutex::new(None),
        };
        let result = fetch_manifest(&transport, &url).await;
        (server.await.unwrap(), result)
    }

    #[tokio::test]
    async fn requests_go_below_the_configured_address() {
        let (line, result) =
            over_http(b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
        assert_eq!(line, "GET /base/enhance/v1/init HTTP/1.1");
        assert_eq!(result.err(), Some(PirError::Busy));
    }

    #[tokio::test]
    async fn the_server_is_the_default_until_one_is_set() -> Result<()> {
        use sqlx::Connection as _;
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        crate::db::create_schema(&mut db).await?;
        assert_eq!(server_url(&mut db).await?, DEFAULT_SERVER);
        crate::db::put_prop(&mut db, SERVER_PROP, "https://pir.example").await?;
        assert_eq!(server_url(&mut db).await?, "https://pir.example");
        crate::db::put_prop(&mut db, SERVER_PROP, " ").await?;
        assert_eq!(server_url(&mut db).await?, DEFAULT_SERVER);
        Ok(())
    }

    #[tokio::test]
    async fn the_mode_is_off_until_set_and_away_from_mainnet_and_always_when_unknown() -> Result<()> {
        use sqlx::Connection as _;
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        crate::db::create_schema(&mut db).await?;
        assert_eq!(PirMode::load(&Network::Main, &mut db).await?, PirMode::Off);
        for (value, mode) in [
            ("when_possible", PirMode::WhenPossible),
            ("always", PirMode::Always),
            ("off", PirMode::Off),
            ("?", PirMode::Always),
            ("", PirMode::Always),
        ] {
            crate::db::put_prop(&mut db, MODE_PROP, value).await?;
            assert_eq!(PirMode::load(&Network::Main, &mut db).await?, mode);
            assert_eq!(PirMode::load(&Network::Test, &mut db).await?, PirMode::Off);
        }
        Ok(())
    }

    #[test]
    fn a_pending_action_is_stored_whole() {
        let pending = PendingAction {
            position: 1_668_072,
            compact: recorded_compact(),
        };
        let bytes = pending.to_bytes().unwrap();
        assert_eq!(bytes.len(), 152);
        assert_eq!(PendingAction::from_bytes(&bytes).unwrap(), pending);
        assert!(PendingAction::from_bytes(&bytes[1..]).is_err());

        let data = [
            PirData::Action(pending.clone()),
            PirData::PublicOnly,
            PirData::Unexplained,
        ];
        for data in data {
            let bytes = data.to_bytes().unwrap();
            assert_eq!(PirData::from_bytes(&bytes).unwrap(), data);
        }

        let mut short = pending;
        short.compact.ciphertext.pop();
        assert!(short.to_bytes().is_none());
    }

    #[test]
    fn a_server_address_is_https_or_local() {
        for url in [
            DEFAULT_SERVER,
            "https://pir.example/base/",
            "http://127.0.0.1:8080",
        ] {
            assert!(check_server_url(url).is_ok(), "{url}");
        }
        for url in [
            "",
            "pir.example",
            "http://pir.example",
            "https://a@pir.example",
            "ftp://x",
        ] {
            assert!(check_server_url(url).is_err(), "{url}");
        }
    }

    /// Looks a shielded coinbase output up on Mainnet and reads it. Anyone
    /// can: consensus has its outgoing viewing key be zero. Prints the
    /// recorded vector below. Run with
    /// `cargo test --lib pir::tests::mainnet -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn mainnet() {
        let coin = crate::api::coin::Coin::new(Some(0))
            .set_lwd(0, "https://zec.rocks".to_string())
            .unwrap();
        let network = coin.network();
        let mut lwd = coin.client().await.unwrap();
        let transport = HttpTransport::new(coin.route(Duration::from_secs(60)).unwrap());
        let started = std::time::Instant::now();
        let mut session = PirSession::open(&network, transport, DEFAULT_SERVER, &mut lwd)
            .await
            .unwrap();
        println!("opened in {:?}", started.elapsed());

        let anchor = session.client.manifest().anchor_height as u32;
        let mut found = None;
        for end in (0..20).map(|i| anchor - i * 500) {
            let blocks = lwd.block_range(&network, end - 499, end).await.unwrap();
            let blocks: Vec<_> = blocks.map(|b| b.unwrap()).collect().await;
            found = blocks.into_iter().rev().find_map(|b| {
                let coinbase = b.vtx.into_iter().find(|tx| tx.index == 0)?;
                let action = coinbase.ironwood_actions.first()?.clone();
                Some((b.height as u32, coinbase.hash, action))
            });
            if found.is_some() {
                break;
            }
        }
        let (height, txid, compact) = found.expect("a shielded coinbase in the last 10000 blocks");
        // The coinbase is the first transaction, so its first action is the
        // first leaf the block adds.
        let (_, _, before) = crate::sync::get_tree_state(&network, &mut lwd, height - 1)
            .await
            .unwrap();
        let position = before.size() as u64;

        let started = std::time::Instant::now();
        let mut records = session.records(&mut lwd, &[position]).await;
        println!("record in {:?}", started.elapsed());
        let record = records.pop().unwrap().1.unwrap();

        // The public copy of the same transaction has the same bytes.
        let (_, tx) = lwd.transaction(&network, &txid).await.unwrap();
        let bundle = tx.ironwood_bundle().unwrap();
        let action = bundle.actions().first();
        let note = action.encrypted_note();
        assert_eq!(
            &note.enc_ciphertext.as_ref()[COMPACT_BYTES..],
            record.enc_ciphertext_suffix()
        );
        assert_eq!(&note.out_ciphertext, record.out_ciphertext());
        assert_eq!(&action.cv_net().to_bytes(), record.cv_net());

        // The client asks for a refresh after 30 seconds, which a restore
        // goes through many times.
        tokio::time::sleep(Duration::from_secs(31)).await;
        assert!(session.client.refresh_due());
        let mut records = session.records(&mut lwd, &[position, u64::MAX]).await;
        records.sort_by_key(|(position, _)| *position);
        assert!(!session.client.refresh_due());
        assert_eq!(records[0], (position, Ok(record.clone())));
        assert_eq!(records[1], (u64::MAX, Err(PirError::NotYetCovered)));

        let action = PirAction::new(&compact, &record).unwrap();
        let (note, address, memo) = action.sent(&[0; 32].into()).expect("readable by anyone");
        println!("height {height} position {position}");
        println!(
            "value {} address {}",
            note.value().inner(),
            hex::encode(address.to_raw_address_bytes())
        );
        println!("memo {}", hex::encode(&memo[..64]));
        println!("nullifier {}", hex::encode(&compact.nullifier));
        println!("cmx {}", hex::encode(&compact.cmx));
        println!("epk {}", hex::encode(&compact.ephemeral_key));
        println!("ciphertext {}", hex::encode(&compact.ciphertext));
        println!("record {}", hex::encode(record.as_bytes()));
    }
}
