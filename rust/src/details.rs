//! The details pass: the memos, recipients and fee of the wallet's
//! transactions, which the scan does not see.
//!
//! They come from the wallet's server, by transaction id, or privately: by
//! position in the Ironwood tree (see [`crate::net::pir`]), or for a
//! transparent payment by its txid display entry (see
//! [`crate::net::transparent_pir::display_entry`]). Which one a transaction
//! gets is decided by [`MissingTx::plan`], from the setting and from what the
//! wallet knows of the transaction. The rule is that a
//! private lookup that fails is never followed by a public one: the details
//! stay missing and the next pass tries again.
//!
//! With the details left to the user ([`MANUAL_PROP`]), no pass asks for
//! anything: [`fetch_privately`] and [`fetch_publicly`] do, when the user
//! asks them to.
//!
//! The public requests and the private ones are separate halves of a pass.
//! A sync does the first half itself when it is asked for the details
//! ([`fetch_within`]); the private lookups take seconds each and always run
//! outside the session ([`fetch`]).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context as _, Result};
use orchard::{
    keys::{IncomingViewingKey, OutgoingViewingKey, PreparedIncomingViewingKey},
    note::ExtractedNoteCommitment,
};
use sqlx::{sqlite::SqliteRow, Row as _, SqliteConnection};
use tokio_util::sync::CancellationToken;
use zakura_pir_client::enhance::{transport::Transport, EnhanceRecord};
use zakura_pir_client::transparent::{AddressKind, DisplayEntry, TxidDisplayService};
use zcash_keys::encoding::AddressCodec as _;
use zcash_transparent::address::TransparentAddress;

use crate::{
    api::coin::{Coin, Network},
    memo::{
        apply_summaries, apply_tx_details, collect_memo, decrypt_tx, orchard_recipient,
        DecryptedOutput, DecryptedTx, MemoLink,
    },
    net::pir::{
        self, HttpTransport, PendingAction, PirAction, PirData, PirError, PirMode, PirSession,
    },
    net::transparent_pir::{display_entry, Exchange},
    pay::fee::{resolve_cost_per_action, FeeManager, InputPricing},
    sync::{
        driver::{Apply, DETAILS_BATCH},
        session::Held,
    },
    Client,
};

/// How long one request to the private details server may take.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(120);

/// Property of the wallet: "true" when details are fetched only when the
/// user asks. The settings page of the app stores it.
pub const MANUAL_PROP: &str = "manual_details";

/// Whether the wallet leaves the details to the user.
pub async fn is_manual(connection: &mut SqliteConnection) -> Result<bool> {
    let manual = crate::db::get_prop(connection, MANUAL_PROP).await?;
    Ok(manual.as_deref() == Some("true"))
}

/// Leave the details to the user, or fetch them after each sync.
pub async fn set_manual(c: &Coin, manual: bool) -> Result<()> {
    let mut connection = c.get_connection().await?;
    crate::db::put_prop(&mut connection, MANUAL_PROP, &manual.to_string()).await
}

/// Whether the scan keeps what a private lookup needs of the outputs that
/// are not the account's. A wallet that fetches its details publicly has no
/// use for it, unless they wait for the user: the setting may be on by the
/// time they are asked for.
pub async fn keeps_pending(network: &Network, connection: &mut SqliteConnection) -> Result<bool> {
    if PirMode::load(network, connection).await? != PirMode::Off {
        return Ok(true);
    }
    Ok(matches!(network, Network::Main) && is_manual(connection).await?)
}

/// What the passes of one wallet share.
#[derive(Default)]
pub struct DetailsState {
    /// One private half at a time: a second one waits, then finds what the
    /// first did not get to.
    private: tokio::sync::Mutex<()>,
    /// Why the last attempt at a transaction failed, by account and txid.
    failures: Mutex<HashMap<(u32, Vec<u8>), String>>,
}

impl DetailsState {
    fn failed(&self, account: u32, txid: &[u8], error: String) {
        tracing::warn!("details of {} not fetched: {error}", display_txid(txid));
        let mut failures = self.failures.lock().unwrap();
        failures.insert((account, txid.to_vec()), error);
    }

    fn succeeded(&self, account: u32, txid: &[u8]) {
        let mut failures = self.failures.lock().unwrap();
        failures.remove(&(account, txid.to_vec()));
    }

    fn failure(&self, account: u32, txid: &[u8]) -> Option<String> {
        let failures = self.failures.lock().unwrap();
        failures.get(&(account, txid.to_vec())).cloned()
    }
}

fn display_txid(txid: &[u8]) -> String {
    let mut txid = txid.to_vec();
    txid.reverse();
    hex::encode(txid)
}

// ---------------------------------------------------------------------------
// The decision

/// Why a transaction has no details.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MissingReason {
    /// No pass got to it yet.
    NotFetchedYet,
    /// The last attempt failed; the next pass tries again.
    Failed { error: String },
    /// Only a public request can give them, and the setting does not allow
    /// it: the user decides.
    PublicOnly,
    /// A transparent payment looked up privately (#1788): only its
    /// recipient is missing, and only a public request can give it.
    RecipientPublicOnly,
}

impl std::fmt::Display for MissingReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFetchedYet => f.write_str("not fetched yet"),
            Self::Failed { error } => f.write_str(error),
            Self::PublicOnly => f.write_str("only available with a public request"),
            Self::RecipientPublicOnly => {
                f.write_str("only available with a public request (recipient only)")
            }
        }
    }
}

/// A transaction without details.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    pub id_tx: u32,
    pub reason: MissingReason,
    /// Whether a private lookup may give them, as the setting is.
    pub private: bool,
}

/// How the details of a transaction are fetched.
#[derive(Debug, PartialEq)]
enum Plan {
    Public,
    /// The outputs to look up, by index in the transaction.
    Private(BTreeMap<u32, PendingAction>),
    /// A transparent payment: its txid display entry, looked up once.
    Display,
    /// Not without the user's consent.
    AskUser,
}

impl Plan {
    fn is_private(&self) -> bool {
        matches!(self, Self::Private(_) | Self::Display)
    }
}

/// A note the transaction gave the account.
#[derive(Clone, Debug, PartialEq)]
struct OwnNote {
    pool: u8,
    scope: Option<u8>,
    vout: Option<u32>,
    value: i64,
    position: Option<u32>,
    diversifier: Option<Vec<u8>>,
    rcm: Option<Vec<u8>>,
    rho: Option<Vec<u8>>,
    cmx: Option<Vec<u8>>,
}

/// A transaction whose details are missing, as the wallet has it.
#[derive(Clone, Debug, Default, PartialEq)]
struct MissingTx {
    txid: Vec<u8>,
    height: u32,
    /// What the transaction pays in fees, as far as the wallet knows: 0 when
    /// it does not.
    fee: u64,
    notes: Vec<OwnNote>,
    /// Pool and value of the notes it spent.
    spends: Vec<(u8, i64)>,
    /// Pool and value of the outputs known already.
    outputs: Vec<(u8, i64)>,
    /// Pool and index of the others.
    pending: Vec<(u8, u32, PirData)>,
}

/// The account's keys for Ironwood.
#[derive(Default)]
struct Keys {
    external: Option<IncomingViewingKey>,
    internal: Option<IncomingViewingKey>,
    ovk: Option<OutgoingViewingKey>,
}

impl Keys {
    async fn load(connection: &mut SqliteConnection, account: u32) -> Result<Self> {
        let external = crate::db::orchard_receiving_keys(connection, account, 0).await?;
        let internal = crate::db::orchard_receiving_keys(connection, account, 1).await?;
        let ovk = external
            .as_ref()
            .and_then(|(_, fvk)| Some(fvk.as_ref()?.to_ovk(orchard::keys::Scope::External)));
        Ok(Self {
            external: external.map(|(ivk, _)| ivk),
            internal: internal.map(|(ivk, _)| ivk),
            ovk,
        })
    }

    fn incoming(&self, note: &OwnNote) -> Option<&IncomingViewingKey> {
        match note.scope {
            Some(1) => self.internal.as_ref(),
            _ => self.external.as_ref(),
        }
    }
}

impl OwnNote {
    /// The note's action as the scan saw it, rebuilt from the note. `None`
    /// when the wallet does not have all of it: a note scanned by an earlier
    /// version has no index.
    fn action(&self, keys: &Keys) -> Option<(u32, PendingAction)> {
        let action = pir::compact_action(
            keys.incoming(self)?,
            self.diversifier.as_deref()?,
            self.value as u64,
            self.rho.as_deref()?,
            self.rcm.as_deref()?,
        )?;
        (Some(&action.cmx) == self.cmx.as_ref()).then_some(())?;
        let position = self.position?;
        Some((
            self.vout?,
            PendingAction {
                position,
                compact: action,
            },
        ))
    }
}

impl MissingTx {
    /// `None` when the account no longer has it, or has its details.
    async fn load(
        connection: &mut SqliteConnection,
        account: u32,
        id_tx: u32,
    ) -> Result<Option<Self>> {
        let Some((txid, height, fee)) = sqlx::query_as::<_, (Vec<u8>, u32, i64)>(
            "SELECT txid, height, fee FROM transactions
            WHERE account = ? AND id_tx = ? AND details = FALSE",
        )
        .bind(account)
        .bind(id_tx)
        .fetch_optional(&mut *connection)
        .await?
        else {
            return Ok(None);
        };
        let notes = sqlx::query(
            "SELECT pool, scope, vout, value, position, diversifier, rcm, rho, cmx
            FROM notes WHERE tx = ?",
        )
        .bind(id_tx)
        .map(|row: SqliteRow| OwnNote {
            pool: row.get(0),
            scope: row.get(1),
            vout: row.get(2),
            value: row.get(3),
            position: row.get(4),
            diversifier: row.get(5),
            rcm: row.get(6),
            rho: row.get(7),
            cmx: row.get(8),
        })
        .fetch_all(&mut *connection)
        .await?;
        let spends = sqlx::query_as("SELECT pool, -value FROM spends WHERE tx = ?")
            .bind(id_tx)
            .fetch_all(&mut *connection)
            .await?;
        let mut tx = Self {
            txid,
            height,
            fee: u64::try_from(fee).unwrap_or_default(),
            notes,
            spends,
            outputs: vec![],
            pending: vec![],
        };
        let outputs: Vec<(u8, u32, i64, Option<Vec<u8>>)> = sqlx::query_as(
            "SELECT pool, vout, value, pir_data FROM outputs WHERE tx = ? ORDER BY pool, vout",
        )
        .bind(id_tx)
        .fetch_all(&mut *connection)
        .await?;
        for (pool, vout, value, pir_data) in outputs {
            match pir_data {
                Some(data) => tx.pending.push((pool, vout, PirData::from_bytes(&data)?)),
                None => tx.outputs.push((pool, value)),
            }
        }
        Ok(Some(tx))
    }

    fn plan(&self, mode: PirMode, keys: &Keys) -> Plan {
        let in_pool = |pools: &[u8]| {
            self.notes.iter().any(|n| pools.contains(&n.pool))
                || self.spends.iter().any(|(pool, _)| pools.contains(pool))
        };
        // With the setting off, the server was asked about the addresses,
        // and so knows the transactions of their coins already.
        if mode == PirMode::Off {
            return Plan::Public;
        }
        // With it on, the addresses were looked up privately (#1788): a
        // request by id would tell the server which transaction is ours.
        // Its fee came with the lookup. A transparent payment's recipient is
        // in its display entry, looked up privately too; what that lookup
        // left unknown is marked, and waits for the user.
        if in_pool(&[0]) {
            if self.transparent_spend() && self.pending.is_empty() {
                return Plan::Display;
            }
            return Plan::AskUser;
        }
        // Waits for the user whatever the setting: going public because a
        // private lookup made no sense would let its server cause that.
        let marked = |wanted: PirData| self.pending.iter().any(|(_, _, data)| *data == wanted);
        if marked(PirData::Unexplained) {
            return Plan::AskUser;
        }
        let public = match mode {
            PirMode::Always => Plan::AskUser,
            _ => Plan::Public,
        };
        if marked(PirData::PublicOnly) || self.notes.iter().any(|n| n.pool != 3) {
            return public;
        }
        let actions: Option<BTreeMap<_, _>> = if self.spends.is_empty() {
            self.notes.iter().map(|n| n.action(keys)).collect()
        } else {
            // Change included. There is none when the transaction has no
            // Ironwood action, or was scanned with the setting off.
            let pending = self.pending.iter();
            Some(
                pending
                    .filter_map(|(_, vout, data)| match data {
                        PirData::Action(action) => Some((*vout, action.clone())),
                        _ => None,
                    })
                    .collect(),
            )
        };
        match actions {
            Some(actions) if !actions.is_empty() => Plan::Private(actions),
            _ => public,
        }
    }

    /// Spends transparent coins and has no shielded part: the lookup gave
    /// everything but the recipient, the fee included.
    fn transparent_spend(&self) -> bool {
        !self.spends.is_empty()
            && self.spends.iter().all(|(pool, _)| *pool == 0)
            && self.notes.iter().all(|note| note.pool == 0)
            && self.outputs.iter().all(|(pool, _)| *pool == 0)
            && self.pending.iter().all(|(pool, _, _)| *pool == 0)
    }

    /// Why they are missing, `plan` being the transaction's. With `manual`,
    /// no pass makes the public request the setting allows: it is the
    /// user's, as when the setting does not allow it.
    fn reason(
        &self,
        c: &Coin,
        mode: PirMode,
        manual: bool,
        plan: &Plan,
        account: u32,
    ) -> MissingReason {
        match plan {
            Plan::AskUser if mode != PirMode::Off && self.transparent_spend() => {
                MissingReason::RecipientPublicOnly
            }
            Plan::AskUser => MissingReason::PublicOnly,
            _ => match c.details.failure(account, &self.txid) {
                Some(error) => MissingReason::Failed { error },
                None if manual && mode != PirMode::Off && *plan == Plan::Public => {
                    MissingReason::PublicOnly
                }
                None => MissingReason::NotFetchedYet,
            },
        }
    }

    /// What a transaction like this one pays in fees by ZIP 317, as far as
    /// the wallet can tell.
    async fn usual_fee(&self, network: &Network, connection: &mut SqliteConnection) -> Result<u64> {
        let cost = resolve_cost_per_action(network, connection, self.height).await?;
        let mut fee = FeeManager::new(cost, InputPricing::at(network, self.height, false));
        for (pool, _) in &self.spends {
            if *pool != 3 {
                fee.add_input(*pool);
            }
        }
        let known = self.outputs.iter().map(|(pool, _)| pool);
        let pending = self.pending.iter().map(|(pool, _, _)| pool);
        for _ in known.chain(pending).filter(|pool| **pool == 3) {
            fee.add_output(3);
        }
        Ok(fee.fee())
    }

    /// Read the records of a [`Plan::Private`].
    ///
    /// A record is authenticated when it opens with a key of the account,
    /// and so is a note the account received. An action that opens with
    /// none is a dummy, or a payment whose record is wrong. The amounts
    /// tell: what the account spent, less what it got back and the payments
    /// that were read, is the fee, and the server does not know it.
    fn read(
        &self,
        network: &Network,
        keys: &Keys,
        actions: &BTreeMap<u32, PendingAction>,
        records: &HashMap<u64, EnhanceRecord>,
        usual_fee: u64,
    ) -> Result<DecryptedTx, PirError> {
        let unreadable = |what: &str| PirError::Unreadable(what.to_string());
        let mut tx = DecryptedTx {
            txid: self.txid.clone(),
            height: self.height,
            fee: 0,
            outputs: vec![],
            memos: vec![],
            incomplete: None,
            block: None,
        };
        let mut server_fee = None;
        let mut transparent = false;
        for (&vout, pending) in actions {
            let record = records
                .get(&pending.position.into())
                .ok_or_else(|| unreadable("no record"))?;
            server_fee = server_fee.or(record.metadata().fee_zatoshis());
            transparent |= record.has_transparent_outputs();
            let action = PirAction::new(&pending.compact, record)
                .map_err(|e| PirError::Unreadable(e.to_string()))?;

            let own = self
                .notes
                .iter()
                .find(|n| n.pool == 3 && n.vout == Some(vout));
            if let Some(own) = own {
                let (note, _, memo) = keys
                    .incoming(own)
                    .and_then(|ivk| action.received(&PreparedIncomingViewingKey::new(ivk)))
                    .ok_or_else(|| unreadable("a payment received does not decrypt"))?;
                let cmx: ExtractedNoteCommitment = note.commitment().into();
                let link = MemoLink::Note {
                    cmx: cmx.to_bytes().to_vec(),
                };
                collect_memo(&mut tx.memos, 3, vout, link, &memo);
            } else if let Some((note, address, memo)) =
                keys.ovk.as_ref().and_then(|ovk| action.sent(ovk))
            {
                tx.outputs.push(DecryptedOutput {
                    pool: 3,
                    vout,
                    value: note.value().inner(),
                    address: orchard_recipient(network, address),
                });
                collect_memo(&mut tx.memos, 3, vout, MemoLink::Output, &memo);
            }
        }

        if self.spends.is_empty() {
            tx.fee = server_fee.unwrap_or_default();
            return Ok(tx);
        }
        let spent: i64 = self.spends.iter().map(|(_, value)| value).sum();
        let back: i64 = self.notes.iter().map(|n| n.value).sum();
        let known: i64 = self.outputs.iter().map(|(_, value)| value).sum();
        let paid: i64 = tx.outputs.iter().map(|o| o.value as i64).sum();
        match u64::try_from(spent - back - known - paid) {
            Ok(left) if Some(left) == server_fee || left <= usual_fee => tx.fee = left,
            Ok(_) if transparent => tx.incomplete = Some(PirData::PublicOnly),
            Ok(_) => tx.incomplete = Some(PirData::Unexplained),
            // Someone else paid into it as well.
            Err(_) => tx.fee = server_fee.unwrap_or_default(),
        }
        Ok(tx)
    }

    /// Read the display entry of a [`Plan::Display`]: the fee and the first
    /// two transparent outputs of the transaction (#1788).
    ///
    /// The entry is the server's word, as the history was. When the two
    /// disagree, on the fee or on amounts the account's coins alone paid,
    /// nothing of it is stored and the transaction waits for the user. An
    /// entry that describes only a part of the transaction (more outputs, a
    /// script with no address, a shielded part, another payer) gives what it
    /// has, and the rest waits for the user too.
    fn read_display(&self, network: &Network, entry: &DisplayEntry) -> DecryptedTx {
        let mut tx = DecryptedTx {
            txid: self.txid.clone(),
            height: self.height,
            fee: entry.fee,
            outputs: vec![],
            memos: vec![],
            incomplete: None,
            block: None,
        };
        if self.fee != 0 && self.fee != entry.fee {
            tx.incomplete = Some(PirData::Unexplained);
            return tx;
        }
        // A shielded part is a shielded recipient, which the entry does not
        // name.
        let mut partial = entry.shielded_components || entry.more_than_two_outputs();
        for (vout, output) in entry.outputs.iter().enumerate() {
            let Some(output) = output else {
                continue;
            };
            let address = match output.address.kind {
                AddressKind::P2pkh => TransparentAddress::PublicKeyHash(output.address.hash),
                AddressKind::P2sh => TransparentAddress::ScriptHash(output.address.hash),
                _ => {
                    partial = true;
                    continue;
                }
            };
            tx.outputs.push(DecryptedOutput {
                pool: 0,
                vout: vout as u32,
                value: output.value,
                address: address.encode(network),
            });
        }
        let spent: i64 = self.spends.iter().map(|(_, value)| value).sum();
        let paid: u64 = tx.outputs.iter().map(|o| o.value).sum();
        if !partial && u64::try_from(spent).ok() != Some(paid + entry.fee) {
            if entry.input_count as usize == self.spends.len() {
                tx.outputs.clear();
                tx.incomplete = Some(PirData::Unexplained);
                return tx;
            }
            // Someone else's coins paid into it as well.
            partial = true;
        }
        if partial {
            tx.incomplete = Some(PirData::PublicOnly);
        }
        tx
    }
}

/// The setting as it applies now. It applies on every transport, the Nym
/// mixnet included, whose route reaches the private details server (#1790).
async fn mode(c: &Coin, connection: &mut SqliteConnection) -> Result<PirMode> {
    PirMode::load(&c.network(), connection).await
}

/// The account's next `limit` transactions without details, by id after
/// `after`: the pass walks the backlog a batch at a time instead of loading
/// it whole (#1514). The cursor, not the `details` flag, is what advances
/// it, so a transaction whose details cannot be fetched does not hold it up.
async fn missing_after(
    connection: &mut SqliteConnection,
    account: u32,
    after: u32,
    limit: usize,
) -> Result<Vec<(u32, Vec<u8>)>> {
    Ok(sqlx::query_as(
        "SELECT id_tx, txid FROM transactions
         WHERE account = ? AND details = FALSE AND id_tx > ?
         ORDER BY id_tx LIMIT ?",
    )
    .bind(account)
    .bind(after)
    .bind(limit as u32)
    .fetch_all(&mut *connection)
    .await?)
}

/// The account's transactions without details, and why.
pub async fn missing(c: &Coin, account: u32) -> Result<Vec<Missing>> {
    let mut connection = c.get_connection().await?;
    let mode = mode(c, &mut connection).await?;
    let manual = is_manual(&mut connection).await?;
    let keys = Keys::load(&mut connection, account).await?;
    let mut missing = vec![];
    for (id_tx, _) in missing_after(&mut connection, account, 0, u32::MAX as usize).await? {
        if let Some(tx) = MissingTx::load(&mut connection, account, id_tx).await? {
            let plan = tx.plan(mode, &keys);
            missing.push(Missing {
                id_tx,
                reason: tx.reason(c, mode, manual, &plan, account),
                private: plan.is_private(),
            });
        }
    }
    Ok(missing)
}

/// Why this transaction has no details; `None` when it has them.
pub async fn missing_reason(c: &Coin, account: u32, id_tx: u32) -> Result<Option<MissingReason>> {
    let mut connection = c.get_connection().await?;
    let Some(tx) = MissingTx::load(&mut connection, account, id_tx).await? else {
        return Ok(None);
    };
    let mode = mode(c, &mut connection).await?;
    let manual = is_manual(&mut connection).await?;
    let keys = Keys::load(&mut connection, account).await?;
    let plan = tx.plan(mode, &keys);
    Ok(Some(tx.reason(c, mode, manual, &plan, account)))
}

// ---------------------------------------------------------------------------
// The public half

/// The transactions a pass asks for.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    /// Those the setting allows, unless they are left to the user.
    Planned,
    /// Every one without details: the user asked.
    All,
    /// Every one that a private lookup can't give: the user asked.
    NotPrivate,
    /// This one, if it has none: the user asked.
    One(u32),
}

impl Ask {
    /// Whether a public pass asks for this one.
    async fn includes(
        self,
        connection: &mut SqliteConnection,
        mode: PirMode,
        keys: &Keys,
        account: u32,
        id_tx: u32,
    ) -> Result<bool> {
        Ok(match self {
            Ask::All => true,
            Ask::One(id) => id == id_tx,
            Ask::NotPrivate => MissingTx::load(connection, account, id_tx)
                .await?
                .is_some_and(|tx| !tx.plan(mode, keys).is_private()),
            Ask::Planned if mode == PirMode::Off => true,
            Ask::Planned => MissingTx::load(connection, account, id_tx)
                .await?
                .is_some_and(|tx| tx.plan(mode, keys) == Plan::Public),
        })
    }
}

/// How the requests of a pass went. One that fails does not block the ones
/// after it (#1520): it is left for the next pass. The pass fails only when
/// nothing succeeded, so a dead server is still reported.
#[derive(Default)]
struct Tally {
    succeeded: u32,
    failed: Option<anyhow::Error>,
}

impl Tally {
    fn finish(self) -> Result<u32> {
        match self.failed {
            Some(e) if self.succeeded == 0 => {
                Err(e.context("no transaction's details could be fetched"))
            }
            _ => Ok(self.succeeded),
        }
    }
}

/// The public half of the pass inside a sync, under its session. What is to
/// be looked up privately is left for [`fetch`].
pub async fn fetch_within(
    c: &Coin,
    connection: &mut Held<'_>,
    client: &mut Client,
    account: u32,
) -> Result<()> {
    apply_summaries(connection, account).await?;
    if is_manual(connection).await? {
        return Ok(());
    }
    let network = c.network();
    let mode = mode(c, connection).await?;
    let keys = Keys::load(connection, account).await?;
    let mut tally = Tally::default();
    for (id_tx, txid) in missing_after(connection, account, 0, u32::MAX as usize).await? {
        if !Ask::Planned
            .includes(connection, mode, &keys, account, id_tx)
            .await?
        {
            continue;
        }
        let result = async {
            let tx = decrypt_tx(&network, connection, client, account, &txid).await?;
            apply_tx_details(connection, account, &tx).await
        }
        .await;
        match result {
            Ok(_) => {
                c.details.succeeded(account, &txid);
                tally.succeeded += 1;
            }
            Err(e) => {
                c.details.failed(account, &txid, format!("{e:#}"));
                tally.failed = Some(e);
            }
        }
    }
    tally.finish()?;
    Ok(())
}

/// Ask the wallet's server for the details of the account's transactions.
///
/// The fetching and decryption run outside the wallet's sync session: they
/// take a network round trip per transaction, and holding the session for
/// that once starved a sync, which was skipped while a DKG went on to build
/// a transaction from stale notes and double-spent. Only the writes go
/// through the sync driver, a batch at a time, so they never land on rows a
/// rewind has deleted meanwhile.
async fn fetch_public(c: &Coin, account: u32, ask: Ask) -> Result<Tally> {
    let mut connection = c.get_connection().await?;
    let network = c.network();
    let mode = mode(c, &mut connection).await?;
    let keys = Keys::load(&mut connection, account).await?;
    let mut client = None;
    let mut tally = Tally::default();
    // One batch in memory at a time (#1514): a cancel or an error loses at
    // most one batch of work.
    let mut after = 0;
    loop {
        let batch = missing_after(&mut connection, account, after, DETAILS_BATCH).await?;
        let Some((last, _)) = batch.last() else {
            break;
        };
        after = *last;
        // Read again: a long pass does not outlive the setting.
        if ask == Ask::Planned && is_manual(&mut connection).await? {
            break;
        }
        let mut txs = Vec::with_capacity(batch.len());
        for (id_tx, txid) in &batch {
            if !ask
                .includes(&mut connection, mode, &keys, account, *id_tx)
                .await?
            {
                continue;
            }
            let client = match &mut client {
                Some(client) => client,
                None => client.insert(c.client().await?),
            };
            let fetched = async {
                let mut tx = decrypt_tx(&network, &mut connection, client, account, txid).await?;
                tx.block = untimed_block(&network, &mut connection, client, account, &tx).await?;
                Ok::<_, anyhow::Error>(tx)
            }
            .await;
            match fetched {
                Ok(tx) => txs.push(tx),
                Err(e) => {
                    c.details.failed(account, txid, format!("{e:#}"));
                    tally.failed = Some(e);
                }
            }
        }
        if !txs.is_empty() {
            let txids: Vec<_> = txs.iter().map(|tx| tx.txid.clone()).collect();
            let details = Apply::TxDetails { account, txs };
            c.driver()?.apply(c, details).await?;
            for txid in &txids {
                c.details.succeeded(account, txid);
            }
            tally.succeeded += txids.len() as u32;
        }
        if batch.len() < DETAILS_BATCH {
            break;
        }
    }
    Ok(tally)
}

/// The hash and time of the block of `tx`, when the account has no time for it: a
/// transaction found through Transparent PIR outside a scanned range
/// (#1788). Asked for with its details, so the server learns nothing more.
async fn untimed_block(
    network: &Network,
    connection: &mut SqliteConnection,
    client: &mut Client,
    account: u32,
    tx: &DecryptedTx,
) -> Result<Option<(Vec<u8>, u32)>> {
    let time: Option<u32> =
        sqlx::query_scalar("SELECT time FROM transactions WHERE account = ?1 AND txid = ?2")
            .bind(account)
            .bind(&tx.txid)
            .fetch_optional(&mut *connection)
            .await?;
    if time != Some(0) {
        return Ok(None);
    }
    let block = client.block(network, tx.height).await?;
    Ok(Some((block.hash, block.time)))
}

/// Fetch the missing details of the account publicly, of one transaction or
/// of all, whatever the setting: the user asked for it, knowing that the
/// server learns which transactions they are. With `skip_private`, all are
/// those that a private lookup can't give. Returns how many it got.
pub async fn fetch_publicly(
    c: &Coin,
    account: u32,
    id_tx: Option<u32>,
    skip_private: bool,
) -> Result<u32> {
    let ask = match id_tx {
        Some(id_tx) => Ask::One(id_tx),
        None if skip_private => Ask::NotPrivate,
        None => Ask::All,
    };
    fetch_public(c, account, ask).await?.finish()
}

// ---------------------------------------------------------------------------
// The private half

/// Where records come from; a trait so that the half can be tested without
/// a server.
trait Records {
    /// The records at `positions`, or why one of them is not there.
    async fn get(&mut self, positions: &[u64]) -> Result<HashMap<u64, EnhanceRecord>, PirError>;
}

struct Server<'a, T> {
    session: PirSession<T>,
    lwd: &'a mut Client,
}

impl<T: Transport> Records for Server<'_, T> {
    async fn get(&mut self, positions: &[u64]) -> Result<HashMap<u64, EnhanceRecord>, PirError> {
        let records = self.session.records(self.lwd, positions).await;
        records
            .into_iter()
            .map(|(position, record)| Ok((position, record?)))
            .collect()
    }
}

/// Look one transaction up. `None` when there is nothing to look up any
/// more: it was rewound or fetched since the pass listed it, or the setting
/// changed.
async fn look_up(
    network: &Network,
    connection: &mut SqliteConnection,
    records: &mut impl Records,
    mode: PirMode,
    account: u32,
    id_tx: u32,
) -> Result<Option<Result<DecryptedTx, PirError>>> {
    let Some(tx) = MissingTx::load(connection, account, id_tx).await? else {
        return Ok(None);
    };
    let keys = Keys::load(connection, account).await?;
    let Plan::Private(actions) = tx.plan(mode, &keys) else {
        return Ok(None);
    };
    let usual_fee = tx.usual_fee(network, connection).await?;
    let positions: Vec<u64> = actions.values().map(|a| a.position.into()).collect();
    let details = match records.get(&positions).await {
        Ok(records) => tx.read(network, &keys, &actions, &records, usual_fee),
        Err(e) => Err(e),
    };
    Ok(Some(details))
}

/// Where display entries come from; a trait so that they can be tested
/// without a server.
trait Displays {
    /// The display entry of `txid` (internal byte order), mined at `height`.
    async fn entry(&mut self, txid: [u8; 32], height: u32) -> Result<DisplayEntry, PirError>;
}

/// The private details server's txid display, which the history passes'
/// server serves too.
struct DisplayServer {
    service: Arc<TxidDisplayService>,
    exchange: Arc<Exchange>,
}

impl Displays for DisplayServer {
    async fn entry(&mut self, txid: [u8; 32], height: u32) -> Result<DisplayEntry, PirError> {
        let service = Arc::clone(&self.service);
        let exchange = Arc::clone(&self.exchange);
        // The client is synchronous, like the history passes.
        tokio::task::spawn_blocking(move || display_entry(&service, &*exchange, txid, height))
            .await
            .unwrap_or_else(|e| Err(PirError::Unreachable(e.to_string())))
    }
}

/// Look one transparent payment up by its display entry; `None` as with
/// [`look_up`].
async fn look_up_display(
    network: &Network,
    connection: &mut SqliteConnection,
    displays: &mut impl Displays,
    mode: PirMode,
    account: u32,
    id_tx: u32,
) -> Result<Option<Result<DecryptedTx, PirError>>> {
    let Some(tx) = MissingTx::load(connection, account, id_tx).await? else {
        return Ok(None);
    };
    let keys = Keys::load(connection, account).await?;
    if tx.plan(mode, &keys) != Plan::Display {
        return Ok(None);
    }
    let txid: [u8; 32] = tx.txid.as_slice().try_into()?;
    let entry = displays.entry(txid, tx.height).await;
    Ok(Some(entry.map(|entry| tx.read_display(network, &entry))))
}

/// Whether the error is the server's, so that the next lookup would meet it
/// too.
fn stops_the_pass(error: &PirError) -> bool {
    !matches!(
        error,
        PirError::NotYetCovered | PirError::TooFewRecent | PirError::Unreadable(_)
    )
}

/// Fetch the missing details of the account privately, of one transaction or
/// of all: the user asked for it. Never followed by a public request, even
/// where the setting allows one: what the lookups can't give is left for
/// [`fetch_publicly`]. Returns how many it got.
pub async fn fetch_privately(c: &Coin, account: u32, id_tx: Option<u32>) -> Result<u32> {
    let mut connection = c.get_connection().await?;
    anyhow::ensure!(
        mode(c, &mut connection).await? != PirMode::Off,
        "private lookups are off"
    );
    drop(connection);
    let ask = id_tx.map_or(Ask::All, Ask::One);
    fetch_private(c, &[account], ask).await?.finish()
}

/// Look up everything that is planned to be and that `ask` wants, one
/// transaction at a time, each stored before the next one is asked for.
async fn fetch_private(c: &Coin, accounts: &[u32], ask: Ask) -> Result<Tally> {
    let _one_at_a_time = c.details.private.lock().await;
    let network = c.network();
    let mut connection = c.get_connection().await?;
    let setting = mode(c, &mut connection).await?;
    let mut tally = Tally::default();
    if setting == PirMode::Off {
        return Ok(tally);
    }

    let mut wanted = vec![];
    let mut displays = vec![];
    for &account in accounts {
        let keys = Keys::load(&mut connection, account).await?;
        let mut waiting = 0;
        for (id_tx, txid) in missing_after(&mut connection, account, 0, u32::MAX as usize).await? {
            if matches!(ask, Ask::One(id) if id != id_tx) {
                continue;
            }
            let tx = MissingTx::load(&mut connection, account, id_tx).await?;
            match tx.map(|tx| tx.plan(setting, &keys)) {
                Some(Plan::Private(_)) => wanted.push((account, id_tx, txid)),
                Some(Plan::Display) => displays.push((account, id_tx, txid)),
                Some(Plan::AskUser) => waiting += 1,
                _ => {}
            }
        }
        if waiting > 0 {
            tracing::warn!(
                "account {account}: the details of {waiting} transactions are {}",
                MissingReason::PublicOnly
            );
        }
    }
    if !displays.is_empty() {
        let server = async {
            let url = pir::server_url(&mut connection).await?;
            let route = c.route(LOOKUP_TIMEOUT)?;
            let handle = tokio::runtime::Handle::current();
            Ok::<_, anyhow::Error>(DisplayServer {
                service: Arc::new(TxidDisplayService::new()),
                exchange: Arc::new(Exchange::new(route, &url, handle, CancellationToken::new())),
            })
        }
        .await;
        match server {
            Ok(mut server) => {
                fetch_displays(c, &mut connection, &mut server, &displays, ask, &mut tally).await?
            }
            Err(e) => {
                for (account, _, txid) in &displays {
                    c.details.failed(*account, txid, format!("{e:#}"));
                }
                tally.failed = Some(e);
            }
        }
    }
    if wanted.is_empty() {
        return Ok(tally);
    }

    let fail = |wanted: &[(u32, u32, Vec<u8>)], error: String| {
        for (account, _, txid) in wanted {
            c.details.failed(*account, txid, error.clone());
        }
    };
    let opened = async {
        let mut lwd = c.client().await?;
        let transport = HttpTransport::new(c.route(LOOKUP_TIMEOUT)?);
        let url = pir::server_url(&mut connection).await?;
        let session = PirSession::open(&network, transport, &url, &mut lwd).await?;
        Ok::<_, anyhow::Error>((lwd, session))
    }
    .await;
    let (mut lwd, session) = match opened {
        Ok(opened) => opened,
        Err(e) => {
            fail(&wanted, format!("{e:#}"));
            tally.failed = Some(e);
            return Ok(tally);
        }
    };
    let mut server = Server {
        session,
        lwd: &mut lwd,
    };

    for (i, (account, id_tx, txid)) in wanted.iter().enumerate() {
        // Read again: a long pass does not outlive the setting.
        if ask == Ask::Planned && is_manual(&mut connection).await? {
            break;
        }
        let mode = mode(c, &mut connection).await?;
        let found = look_up(
            &network,
            &mut connection,
            &mut server,
            mode,
            *account,
            *id_tx,
        )
        .await?;
        let mut tx = match found {
            None => continue,
            Some(Ok(tx)) => tx,
            Some(Err(e)) if stops_the_pass(&e) => {
                fail(&wanted[i..], e.to_string());
                tally.failed = Some(e.into());
                break;
            }
            Some(Err(e)) => {
                c.details.failed(*account, txid, e.to_string());
                tally.failed = Some(e.into());
                continue;
            }
        };
        // The lookup is done: an earlier failure is no longer the reason.
        c.details.succeeded(*account, txid);
        if ask == Ask::Planned
            && mode == PirMode::WhenPossible
            && tx.incomplete == Some(PirData::PublicOnly)
        {
            // It pays a transparent address as well.
            match decrypt_tx(&network, &mut connection, server.lwd, *account, txid).await {
                Ok(public) => tx = public,
                // What was found is kept; the next pass asks publicly.
                Err(e) => c.details.failed(*account, txid, format!("{e:#}")),
            }
        }
        let complete = tx.incomplete.is_none();
        let details = Apply::TxDetails {
            account: *account,
            txs: vec![tx],
        };
        c.driver()?.apply(c, details).await?;
        if complete {
            tally.succeeded += 1;
        }
    }
    Ok(tally)
}

/// Look up the display entries of `wanted`, one at a time, each stored
/// before the next one is asked for. A lookup that fails leaves the
/// transaction for the next pass, and is never followed by a public request.
async fn fetch_displays(
    c: &Coin,
    connection: &mut SqliteConnection,
    displays: &mut impl Displays,
    wanted: &[(u32, u32, Vec<u8>)],
    ask: Ask,
    tally: &mut Tally,
) -> Result<()> {
    let network = c.network();
    for (i, (account, id_tx, txid)) in wanted.iter().enumerate() {
        // Read again: a long pass does not outlive the setting.
        if ask == Ask::Planned && is_manual(connection).await? {
            break;
        }
        let mode = mode(c, connection).await?;
        let found =
            look_up_display(&network, connection, displays, mode, *account, *id_tx).await?;
        let tx = match found {
            None => continue,
            Some(Ok(tx)) => tx,
            Some(Err(e)) if stops_the_pass(&e) => {
                for (account, _, txid) in &wanted[i..] {
                    c.details.failed(*account, txid, e.to_string());
                }
                tally.failed = Some(e.into());
                break;
            }
            Some(Err(e)) => {
                c.details.failed(*account, txid, e.to_string());
                tally.failed = Some(e.into());
                continue;
            }
        };
        let complete = tx.incomplete.is_none();
        let details = Apply::TxDetails {
            account: *account,
            txs: vec![tx],
        };
        c.driver()?.apply(c, details).await?;
        c.details.succeeded(*account, txid);
        if complete {
            tally.succeeded += 1;
        }
    }
    Ok(())
}

/// Fetch the missing details of the accounts' transactions as the setting
/// says; with the details left to the user, only sum the transactions up,
/// which asks nothing of any server. A private lookup that fails is not an
/// error of the pass: see [`missing`].
pub async fn fetch(c: &Coin, accounts: &[u32]) -> Result<()> {
    let mut connection = c.get_connection().await?;
    let manual = is_manual(&mut connection).await?;
    drop(connection);
    let mut tally = Tally::default();
    for &account in accounts {
        c.driver()?.apply(c, Apply::Summaries { account }).await?;
        if manual {
            continue;
        }
        // An account's failure is the pass's only if no other had a success.
        match fetch_public(c, account, Ask::Planned).await {
            Ok(one) => {
                tally.succeeded += one.succeeded;
                tally.failed = one.failed.or(tally.failed);
            }
            Err(e) => tally.failed = Some(e),
        }
    }
    if manual {
        return Ok(());
    }
    fetch_private(c, accounts, Ask::Planned)
        .await
        .context("looking details up privately")?;
    tally.finish()?;
    Ok(())
}

/// Change how details are fetched, and the private details server; an empty
/// address is the default one. What the last server could not explain is
/// looked up again on the new one.
pub async fn set_private_details(c: &Coin, mode: PirMode, server: &str) -> Result<()> {
    let server = server.trim();
    if !server.is_empty() {
        pir::check_server_url(server)?;
    }
    anyhow::ensure!(
        mode == PirMode::Off || matches!(c.network(), Network::Main),
        PirError::NotMainnet
    );
    let mut connection = c.get_connection().await?;
    let before = pir::server_url(&mut connection).await?;
    crate::db::put_prop(&mut connection, pir::MODE_PROP, mode.as_str()).await?;
    crate::db::put_prop(&mut connection, pir::SERVER_PROP, server).await?;
    let changed = pir::server_url(&mut connection).await? != before;
    drop(connection);
    if changed {
        c.driver()?.apply(c, Apply::RetryUnexplained).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use orchard::{
        keys::{FullViewingKey, Scope, SpendingKey},
        note::{AssetBase, Note, NoteVersion, RandomSeed, Rho},
        note_encryption::IronwoodNoteEncryption,
        value::{NoteValue, ValueCommitment},
    };
    use zakura_pir_client::enhance::{EnhanceRecordParts, EnhanceTransactionMetadata};

    use crate::lwd::CompactOrchardAction;
    use crate::sync::chain_log::{self, NoteKey, NoteRow, SpendRow, TransactionRow};

    const ACCOUNT: u32 = 1;
    const HEIGHT: u32 = 3_700_000;

    /// The saved setting applies over the mixnet as on any other transport.
    #[tokio::test]
    async fn the_setting_applies_under_nym() -> Result<()> {
        use sqlx::Connection as _;
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        crate::db::create_schema(&mut db).await?;
        crate::db::put_prop(&mut db, pir::MODE_PROP, "always").await?;
        let nym = Coin::new(Some(0)).set_transport(2)?;
        assert!(nym.is_mixnet() || cfg!(not(feature = "nym")));
        assert_eq!(mode(&nym, &mut db).await?, PirMode::Always);
        Ok(())
    }

    /// A Mainnet wallet with one account, whose server does not exist.
    async fn wallet() -> (Coin, FullViewingKey) {
        let path = std::env::temp_dir().join(format!("details_{}.db", uuid::Uuid::new_v4()));
        let coin = Coin::new(Some(0))
            .set_lwd(0, "http://127.0.0.1:1".to_string())
            .unwrap()
            .open_database(path.to_str().unwrap().to_string(), None)
            .await
            .unwrap();
        let mut db = coin.get_connection().await.unwrap();
        let account = crate::api::account::NewAccount {
            icon: None,
            name: "a".into(),
            restore: true,
            key: "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about".into(),
            passphrase: None,
            fingerprint: None,
            aindex: 0,
            birth: Some(1),
            folder: String::new(),
            pools: None,
            use_internal: Some(false),
            internal: false,
            hw: 0,
        };
        let id = crate::account::new_account(&Network::Main, &mut db, &account)
            .await
            .unwrap();
        assert_eq!(id, ACCOUNT);
        let (_, fvk) = crate::db::orchard_receiving_keys(&mut db, ACCOUNT, 0)
            .await
            .unwrap()
            .unwrap();
        (coin, fvk.unwrap())
    }

    fn stranger() -> FullViewingKey {
        FullViewingKey::from(&SpendingKey::from_bytes([7; 32]).unwrap())
    }

    /// What the private details server adds to an action.
    #[derive(Clone, Copy, Default)]
    struct Shape {
        fee: Option<u64>,
        transparent: bool,
    }

    /// An Ironwood action, as it appears in a compact block and as the
    /// server completes it.
    struct Sealed {
        note: Note,
        compact: CompactOrchardAction,
        record: EnhanceRecord,
    }

    fn seal(
        id: u8,
        to: &FullViewingKey,
        value: u64,
        ovk: Option<&FullViewingKey>,
        text: &str,
        shape: Shape,
    ) -> Sealed {
        let rho = Rho::from_bytes(&[id; 32]).unwrap();
        let address = to.address_at(0u32, Scope::External);
        let note = Note::from_parts(
            address,
            NoteValue::from_raw(value),
            AssetBase::zatoshi(),
            rho,
            RandomSeed::from_bytes([4; 32], &rho).unwrap(),
            NoteVersion::V3,
        )
        .unwrap();
        let mut memo = [0; 512];
        memo[..text.len()].copy_from_slice(text.as_bytes());
        if text.is_empty() {
            memo[0] = 0xf6;
        }
        let ovk = ovk.map(|fvk| fvk.to_ovk(Scope::External));
        let encryption = IronwoodNoteEncryption::new(ovk, note, memo);
        let enc = encryption.encrypt_note_plaintext();
        let cmx: ExtractedNoteCommitment = note.commitment().into();
        let cv = ValueCommitment::derive_public(NoteValue::from_raw(1) - NoteValue::from_raw(0));
        let compact = pir::compact_action(
            &to.to_ivk(Scope::External),
            address.diversifier().as_array(),
            value,
            &[id; 32],
            &[4; 32],
        )
        .unwrap();
        assert_eq!(compact.ciphertext, enc.as_ref()[..52]);
        let record = EnhanceRecord::from_parts(EnhanceRecordParts {
            enc_ciphertext_suffix: enc.as_ref()[52..].try_into().unwrap(),
            cv_net: cv.to_bytes(),
            out_ciphertext: encryption.encrypt_outgoing_plaintext(&cv, &cmx, &mut rand::rng()),
            has_transparent_inputs: false,
            has_transparent_outputs: shape.transparent,
            metadata: EnhanceTransactionMetadata::new(0, shape.fee).unwrap(),
        });
        Sealed {
            note,
            compact,
            record,
        }
    }

    /// Scripted records; counts the calls.
    #[derive(Default)]
    struct Script {
        records: HashMap<u64, EnhanceRecord>,
        calls: u32,
    }

    impl Records for Script {
        async fn get(
            &mut self,
            positions: &[u64],
        ) -> Result<HashMap<u64, EnhanceRecord>, PirError> {
            self.calls += 1;
            positions
                .iter()
                .map(|p| {
                    Ok((
                        *p,
                        self.records
                            .get(p)
                            .cloned()
                            .ok_or(PirError::NotYetCovered)?,
                    ))
                })
                .collect()
        }
    }

    /// Records transaction `id` as the scan does: what the account spent by
    /// pool, and the Ironwood actions with whether each is its own, from
    /// position 100 on.
    async fn scanned(
        db: &mut SqliteConnection,
        id: u8,
        spends: &[(u8, i64)],
        actions: &[(&Sealed, bool)],
    ) -> (u32, Script) {
        let txid = [id; 32];
        let row = TransactionRow::chain(&txid, HEIGHT, 0);
        let id_tx = chain_log::record_transaction(db, ACCOUNT, &row)
            .await
            .unwrap()
            .unwrap();
        let mut script = Script::default();
        for (vout, (action, own)) in actions.iter().enumerate() {
            let vout = vout as u32;
            let position = 100 + vout;
            script
                .records
                .insert(position.into(), action.record.clone());
            if *own {
                let note = &action.note;
                let diversifier = note.recipient().diversifier();
                let cmx: ExtractedNoteCommitment = note.commitment().into();
                let row = NoteRow {
                    id_tx,
                    height: HEIGHT,
                    pool: 3,
                    scope: Some(0),
                    nullifier: &[id, vout as u8, 1],
                    value: note.value().inner() as i64,
                    cmx: Some(&cmx.to_bytes()),
                    position: Some(position),
                    diversifier: Some(diversifier.as_array()),
                    rcm: Some(note.rseed().as_bytes()),
                    rho: Some(&note.rho().to_bytes()),
                    vout: Some(vout),
                    ..Default::default()
                };
                chain_log::record_note(db, ACCOUNT, &row)
                    .await
                    .unwrap()
                    .unwrap();
            }
            if !spends.is_empty() {
                let data = PendingAction {
                    position,
                    compact: action.compact.clone(),
                };
                let data = PirData::Action(data).to_bytes().unwrap();
                chain_log::record_pending_output(db, ACCOUNT, id_tx, HEIGHT, 3, vout, &data)
                    .await
                    .unwrap();
            }
        }
        for (i, (pool, value)) in spends.iter().enumerate() {
            spend(db, id_tx, [id, i as u8, 0], *pool, *value).await;
        }
        (id_tx, script)
    }

    async fn spend(
        db: &mut SqliteConnection,
        id_tx: u32,
        nullifier: [u8; 3],
        pool: u8,
        value: i64,
    ) {
        let funding = TransactionRow::chain(&nullifier, HEIGHT - 1, 0);
        let funding = chain_log::record_transaction(db, ACCOUNT, &funding)
            .await
            .unwrap()
            .unwrap();
        let note = NoteRow {
            id_tx: funding,
            pool,
            nullifier: &nullifier,
            value,
            ..Default::default()
        };
        chain_log::record_note(db, ACCOUNT, &note)
            .await
            .unwrap()
            .unwrap();
        // Not what the tests are about.
        sqlx::query("UPDATE transactions SET details = TRUE WHERE id_tx = ?")
            .bind(funding)
            .execute(&mut *db)
            .await
            .unwrap();
        let note = NoteKey::Nullifier(&nullifier);
        let spend = SpendRow {
            note,
            id_tx,
            height: HEIGHT,
            pool,
            value: -value,
        };
        assert!(chain_log::record_spend(db, ACCOUNT, &spend).await.unwrap());
    }

    async fn look(
        db: &mut SqliteConnection,
        script: &mut Script,
        mode: PirMode,
        id_tx: u32,
    ) -> Option<Result<DecryptedTx, PirError>> {
        look_up(&Network::Main, db, script, mode, ACCOUNT, id_tx)
            .await
            .unwrap()
    }

    async fn store(coin: &Coin, tx: DecryptedTx) {
        let details = Apply::TxDetails {
            account: ACCOUNT,
            txs: vec![tx],
        };
        coin.driver().unwrap().apply(coin, details).await.unwrap();
    }

    async fn plan(db: &mut SqliteConnection, mode: PirMode, id_tx: u32) -> Plan {
        let keys = Keys::load(db, ACCOUNT).await.unwrap();
        MissingTx::load(db, ACCOUNT, id_tx)
            .await
            .unwrap()
            .unwrap()
            .plan(mode, &keys)
    }

    async fn memos(db: &mut SqliteConnection) -> Vec<(u32, String, bool, bool)> {
        sqlx::query_as(
            "SELECT vout, memo_text, note IS NOT NULL, output IS NOT NULL FROM memos ORDER BY vout",
        )
        .fetch_all(db)
        .await
        .unwrap()
    }

    /// Fee, type, value, whether the details are done.
    async fn summary(db: &mut SqliteConnection, id_tx: u32) -> (i64, Option<u8>, i64, bool) {
        sqlx::query_as("SELECT fee, tpe, value, details FROM transactions WHERE id_tx = ?")
            .bind(id_tx)
            .fetch_one(db)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_payment_received_is_read_privately() {
        let (coin, ours) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        let shape = Shape {
            fee: Some(10_000),
            transparent: true,
        };
        let received = seal(1, &ours, 70_000, None, "thanks", shape);
        let (id_tx, mut server) = scanned(&mut db, 1, &[], &[(&received, true)]).await;

        // A record that is not the note's does not open, and changes nothing.
        let wrong = seal(2, &ours, 70_000, None, "no", shape);
        let mut liar = Script {
            records: HashMap::from([(100, wrong.record)]),
            calls: 0,
        };
        let refused = look(&mut db, &mut liar, PirMode::Always, id_tx)
            .await
            .unwrap();
        assert!(
            matches!(refused, Err(PirError::Unreadable(_))),
            "{refused:?}"
        );

        let tx = look(&mut db, &mut server, PirMode::Always, id_tx)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            tx.incomplete, None,
            "the sender's other outputs are not ours to know"
        );
        store(&coin, tx).await;
        assert_eq!(
            summary(&mut db, id_tx).await,
            (10_000, Some(1), 70_000, true)
        );
        assert_eq!(
            memos(&mut db).await,
            [(0, "thanks".to_string(), true, false)]
        );
        assert!(look(&mut db, &mut server, PirMode::Always, id_tx)
            .await
            .is_none());
        assert_eq!(server.calls, 1);
    }

    #[tokio::test]
    async fn a_payment_made_is_read_privately_and_its_dummies_go() {
        let (coin, ours) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        // The server claims a transparent output; the amounts say otherwise.
        let shape = Shape {
            fee: None,
            transparent: true,
        };
        let paid = seal(1, &stranger(), 35_000, Some(&ours), "rent", shape);
        let change = seal(2, &ours, 62_000, Some(&ours), "", shape);
        let dummy = seal(3, &stranger(), 0, None, "", shape);
        let actions = [(&paid, false), (&change, true), (&dummy, false)];
        // Part of it comes from Orchard.
        let (id_tx, mut server) = scanned(&mut db, 1, &[(3, 60_000), (2, 40_000)], &actions).await;

        let tx = look(&mut db, &mut server, PirMode::WhenPossible, id_tx)
            .await
            .unwrap()
            .unwrap();
        store(&coin, tx).await;
        assert_eq!(
            summary(&mut db, id_tx).await,
            (3_000, Some(2), -38_000, true)
        );
        assert_eq!(memos(&mut db).await, [(0, "rent".to_string(), false, true)]);
        let outputs: Vec<(u8, u32, i64, String, Option<Vec<u8>>)> =
            sqlx::query_as("SELECT pool, vout, value, address, pir_data FROM outputs")
                .fetch_all(&mut *db)
                .await
                .unwrap();
        let address = stranger().address_at(0u32, Scope::External);
        assert_eq!(
            outputs,
            [(
                3,
                0,
                35_000,
                orchard_recipient(&Network::Main, address),
                None
            )],
            "neither the change nor the dummy is a payment"
        );
    }

    /// A payment whose record is wrong looks like a dummy. It is not taken
    /// for one: the amounts do not add up.
    #[tokio::test]
    async fn an_amount_nothing_explains_keeps_the_details_missing() {
        let (coin, ours) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        for (id, transparent, marked, when_possible) in [
            (1, false, PirData::Unexplained, Plan::AskUser),
            (11, true, PirData::PublicOnly, Plan::Public),
        ] {
            let shape = Shape {
                fee: Some(5_000),
                transparent,
            };
            let read = seal(id, &stranger(), 20_000, Some(&ours), "", shape);
            let hidden = seal(id + 1, &stranger(), 35_000, None, "", shape);
            let change = seal(id + 2, &ours, 40_000, None, "", shape);
            let actions = [(&read, false), (&hidden, false), (&change, true)];
            let (id_tx, mut server) = scanned(&mut db, id, &[(3, 100_000)], &actions).await;

            let tx = look(&mut db, &mut server, PirMode::Always, id_tx)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(tx.incomplete, Some(marked));
            store(&coin, tx).await;
            assert_eq!(summary(&mut db, id_tx).await, (0, Some(2), -60_000, false));
            let shown = crate::account::tx_outputs(&mut db, ACCOUNT, id_tx)
                .await
                .unwrap();
            assert_eq!(shown.len(), 1, "what was read is kept");

            assert_eq!(plan(&mut db, PirMode::Always, id_tx).await, Plan::AskUser);
            assert_eq!(
                plan(&mut db, PirMode::WhenPossible, id_tx).await,
                when_possible
            );
            assert_eq!(plan(&mut db, PirMode::Off, id_tx).await, Plan::Public);

            // Another server can do better.
            let driver = coin.driver().unwrap();
            driver.apply(&coin, Apply::RetryUnexplained).await.unwrap();
            let better = seal(id + 1, &stranger(), 35_000, Some(&ours), "", shape);
            server.records.insert(101, better.record);
            let tx = look(&mut db, &mut server, PirMode::Always, id_tx)
                .await
                .unwrap()
                .unwrap();
            store(&coin, tx).await;
            assert_eq!(
                summary(&mut db, id_tx).await,
                (5_000, Some(2), -60_000, true)
            );
            let shown = crate::account::tx_outputs(&mut db, ACCOUNT, id_tx)
                .await
                .unwrap();
            assert_eq!(shown.len(), 2);
        }
    }

    /// Off, when possible, always, for the cases a private lookup does not
    /// cover.
    #[tokio::test]
    async fn what_a_private_lookup_does_not_cover_is_public_or_asked_for() {
        let (coin, ours) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        let note = seal(1, &ours, 70_000, None, "", Shape::default());

        let (old_note, _) = scanned(&mut db, 1, &[], &[(&note, true)]).await;
        sqlx::query("UPDATE notes SET vout = NULL")
            .execute(&mut *db)
            .await
            .unwrap();
        let (not_kept, _) = scanned(&mut db, 2, &[(3, 80_000)], &[]).await;
        let (sapling, _) = scanned(&mut db, 3, &[(3, 80_000)], &[(&note, true)]).await;
        let data = PirData::PublicOnly.to_bytes().unwrap();
        chain_log::record_pending_output(&mut db, ACCOUNT, sapling, HEIGHT, 1, 0, &data)
            .await
            .unwrap();
        for (what, id_tx) in [
            ("old note", old_note),
            ("not kept", not_kept),
            ("sapling", sapling),
        ] {
            assert_eq!(
                plan(&mut db, PirMode::Off, id_tx).await,
                Plan::Public,
                "{what}"
            );
            assert_eq!(
                plan(&mut db, PirMode::WhenPossible, id_tx).await,
                Plan::Public,
                "{what}"
            );
            assert_eq!(
                plan(&mut db, PirMode::Always, id_tx).await,
                Plan::AskUser,
                "{what}"
            );
        }

        // A transparent part was looked up privately, or the server was
        // asked about its address with the setting off (#1788).
        let (shielding, _) = scanned(&mut db, 4, &[(0, 80_000), (3, 1)], &[(&note, true)]).await;
        assert_eq!(plan(&mut db, PirMode::Off, shielding).await, Plan::Public);
        for mode in [PirMode::WhenPossible, PirMode::Always] {
            assert_eq!(plan(&mut db, mode, shielding).await, Plan::AskUser, "{mode:?}");
        }
    }

    /// A pass that can't reach anything asks nothing publicly in place of a
    /// private lookup, says why the details are missing, and still sums up
    /// the transactions.
    #[tokio::test]
    async fn a_failed_lookup_is_reported_and_never_made_public() {
        let (coin, ours) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        let note = seal(1, &ours, 70_000, None, "", Shape::default());
        let (private, _) = scanned(&mut db, 1, &[], &[(&note, true)]).await;
        let (public, _) = scanned(&mut db, 2, &[(3, 80_000)], &[]).await;
        assert_eq!(
            missing(&coin, ACCOUNT).await.unwrap(),
            [private, public].map(|id_tx| Missing {
                id_tx,
                reason: MissingReason::NotFetchedYet,
                private: false
            })
        );

        set_private_details(&coin, PirMode::Always, "")
            .await
            .unwrap();
        fetch(&coin, &[ACCOUNT]).await.unwrap();
        let reasons = missing(&coin, ACCOUNT).await.unwrap();
        assert!(
            matches!(
                &reasons[..],
                [
                    Missing { reason: MissingReason::Failed { .. }, private: true, .. },
                    Missing { reason: MissingReason::PublicOnly, private: false, .. }
                ]
            ),
            "{reasons:?}"
        );
        assert_eq!(summary(&mut db, private).await, (0, Some(1), 70_000, false));

        // The same server being down is an error of the public half.
        set_private_details(&coin, PirMode::Off, "").await.unwrap();
        assert!(fetch(&coin, &[ACCOUNT]).await.is_err());
        assert!(fetch_publicly(&coin, ACCOUNT, Some(private), false).await.is_err());
        assert_eq!(missing(&coin, ACCOUNT).await.unwrap().len(), 2);
    }

    /// With the details left to the user, a pass asks nothing of any server
    /// but still sums the transactions up. The user's own requests are made,
    /// the private ones never followed by a public one, and a failure is
    /// kept. Back to automatic, the pass asks again.
    #[tokio::test]
    async fn manual_details_wait_for_the_user() {
        let (coin, ours) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        let note = seal(1, &ours, 70_000, None, "", Shape::default());
        let (private, _) = scanned(&mut db, 1, &[], &[(&note, true)]).await;
        let (public, _) = scanned(&mut db, 2, &[(3, 80_000)], &[]).await;
        let state = async || -> Vec<_> {
            let missing = missing(&coin, ACCOUNT).await.unwrap();
            missing.into_iter().map(|m| (m.id_tx, m.reason, m.private)).collect()
        };
        set_manual(&coin, true).await.unwrap();

        // The server is down: a pass that asked for anything would fail, or
        // leave the failure as the reason.
        fetch(&coin, &[ACCOUNT]).await.unwrap();
        let not_yet = MissingReason::NotFetchedYet;
        assert_eq!(
            state().await,
            [(private, not_yet.clone(), false), (public, not_yet.clone(), false)]
        );
        assert_eq!(summary(&mut db, private).await, (0, Some(1), 70_000, false));
        assert!(fetch_privately(&coin, ACCOUNT, None).await.is_err(), "the setting is off");

        set_private_details(&coin, PirMode::WhenPossible, "").await.unwrap();
        let asked = std::sync::Arc::new(Mutex::new(vec![]));
        let mut client: Client = Box::new(NoTransactions(asked.clone()));
        {
            let run = coin.sync.try_begin().unwrap();
            fetch_within(&coin, &mut run.held(&mut db), &mut client, ACCOUNT).await.unwrap();
        }
        assert!(asked.lock().unwrap().is_empty());
        fetch(&coin, &[ACCOUNT]).await.unwrap();
        let waiting = [
            (private, not_yet, true),
            (public, MissingReason::PublicOnly, false),
        ];
        assert_eq!(state().await, waiting);

        // Nothing to look up privately of this one; all of them leaves it out.
        assert_eq!(fetch_privately(&coin, ACCOUNT, Some(public)).await.unwrap(), 0);
        assert_eq!(state().await, waiting);
        assert!(fetch_publicly(&coin, ACCOUNT, None, true).await.is_err());
        assert_eq!(state().await, waiting, "the caller has the error");
        {
            // What each public request of all would ask for.
            let keys = Keys::load(&mut db, ACCOUNT).await.unwrap();
            let mode = PirMode::WhenPossible;
            for (ask, id_tx, expected) in [
                (Ask::NotPrivate, private, false),
                (Ask::NotPrivate, public, true),
                (Ask::All, private, true),
            ] {
                let included = ask.includes(&mut db, mode, &keys, ACCOUNT, id_tx).await.unwrap();
                assert_eq!(included, expected);
            }
        }

        assert!(fetch_privately(&coin, ACCOUNT, None).await.is_err());
        let failed = state().await;
        assert!(matches!(failed[0], (_, MissingReason::Failed { .. }, true)));
        fetch(&coin, &[ACCOUNT]).await.unwrap();
        assert_eq!(state().await, failed, "not tried again");

        set_manual(&coin, false).await.unwrap();
        assert!(fetch(&coin, &[ACCOUNT]).await.is_err(), "the public half asks again");
    }

    #[tokio::test]
    async fn the_setting_is_checked_before_it_is_stored() {
        let (coin, _) = wallet().await;
        let server = "https://pir.example";
        set_private_details(&coin, PirMode::WhenPossible, server)
            .await
            .unwrap();
        assert!(
            set_private_details(&coin, PirMode::Always, "http://pir.example")
                .await
                .is_err()
        );
        let stored = crate::api::details::get_private_details(&coin)
            .await
            .unwrap();
        assert_eq!(
            (stored.mode, stored.server.as_str()),
            (PirMode::WhenPossible, server)
        );

        let testnet = Coin { coin: 1, ..coin };
        assert!(set_private_details(&testnet, PirMode::Always, "")
            .await
            .is_err());
        set_private_details(&testnet, PirMode::Off, "")
            .await
            .unwrap();
    }

    /// A server that cannot serve any transaction, remembering what it was
    /// asked for.
    struct NoTransactions(std::sync::Arc<std::sync::Mutex<Vec<Vec<u8>>>>);

    #[tonic::async_trait]
    impl crate::net::LwdServer for NoTransactions {
        type CompactBlockStream =
            tokio_stream::wrappers::ReceiverStream<Result<crate::lwd::CompactBlock>>;
        type TransactionStream = tokio_stream::wrappers::ReceiverStream<
            Result<(u32, zcash_primitives::transaction::Transaction, usize)>,
        >;

        async fn latest_height(&mut self) -> Result<u32> {
            unimplemented!()
        }
        async fn block(&mut self, _: &Network, height: u32) -> Result<crate::lwd::CompactBlock> {
            Ok(crate::lwd::CompactBlock {
                height: height.into(),
                hash: vec![height as u8; 32],
                time: 1_700_000_000 + height,
                ..Default::default()
            })
        }
        async fn block_range(
            &mut self,
            _: &Network,
            _: u32,
            _: u32,
        ) -> Result<Self::CompactBlockStream> {
            unimplemented!()
        }
        async fn transaction(
            &mut self,
            _: &Network,
            txid: &[u8],
        ) -> Result<(u32, zcash_primitives::transaction::Transaction)> {
            self.0.lock().unwrap().push(txid.to_vec());
            anyhow::bail!("not found")
        }
        async fn post_transaction(&mut self, _: u32, _: &[u8]) -> Result<String> {
            unimplemented!()
        }
        async fn taddress_txs(
            &mut self,
            _: &Network,
            _: &str,
            _: u32,
            _: u32,
        ) -> Result<Self::TransactionStream> {
            unimplemented!()
        }
        async fn mempool_stream(&mut self, _: &Network) -> Result<Self::TransactionStream> {
            unimplemented!()
        }
        async fn tree_state(&mut self, _: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
            unimplemented!()
        }
    }

    /// #1520: a transaction whose details cannot be fetched no longer stops
    /// the pass; every pending transaction is asked for, and the error is
    /// returned only because none of them succeeded. One to be looked up
    /// privately is not asked for (#1769), nor one with a transparent part
    /// once transparent addresses are looked up privately (#1788).
    #[tokio::test]
    async fn the_pass_of_a_sync_asks_for_every_public_transaction_and_no_other() {
        let (coin, ours) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        let note = seal(1, &ours, 70_000, None, "", Shape::default());
        scanned(&mut db, 6, &[], &[(&note, true)]).await;
        for id in [7, 8] {
            scanned(&mut db, id, &[(2, 1)], &[]).await;
        }
        scanned(&mut db, 9, &[(0, 1)], &[]).await;
        for (mode, expected) in [
            (PirMode::Off, vec![6u8, 7, 8, 9]),
            (PirMode::WhenPossible, vec![7, 8]),
        ] {
            set_private_details(&coin, mode, "").await.unwrap();
            let asked = std::sync::Arc::new(Mutex::new(vec![]));
            let mut client: Client = Box::new(NoTransactions(asked.clone()));
            let run = coin.sync.try_begin().unwrap();
            let r = fetch_within(&coin, &mut run.held(&mut db), &mut client, ACCOUNT).await;
            let err = format!("{:#}", r.unwrap_err());
            assert!(
                err.contains("no transaction's details could be fetched"),
                "{err}"
            );
            let asked: Vec<u8> = asked.lock().unwrap().iter().map(|txid| txid[0]).collect();
            assert_eq!(asked, expected);
        }
    }

    /// A transaction fetched without a time is fetched with its block; one
    /// with a time is not (#1788).
    #[tokio::test]
    async fn a_transaction_without_a_time_is_fetched_with_its_block() {
        let (coin, _) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        let (untimed, _) = scanned(&mut db, 1, &[(0, 1)], &[]).await;
        let tx = |txid: u8| DecryptedTx {
            txid: vec![txid; 32],
            height: HEIGHT,
            fee: 0,
            outputs: vec![],
            memos: vec![],
            incomplete: None,
            block: None,
        };
        let mut client: Client = Box::new(NoTransactions(Default::default()));
        let block = untimed_block(&coin.network(), &mut db, &mut client, ACCOUNT, &tx(1)).await.unwrap();
        assert_eq!(block, Some((vec![HEIGHT as u8; 32], 1_700_000_000 + HEIGHT)));

        sqlx::query("UPDATE transactions SET time = 5 WHERE id_tx = ?")
            .bind(untimed)
            .execute(&mut *db)
            .await
            .unwrap();
        let block = untimed_block(&coin.network(), &mut db, &mut client, ACCOUNT, &tx(1)).await.unwrap();
        assert_eq!(block, None);
    }

    /// #1514: the background pass reads its backlog a batch at a time.
    #[tokio::test]
    async fn missing_details_come_in_ordered_batches_after_a_cursor() {
        let (coin, _) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        for id in [7, 8, 9] {
            scanned(&mut db, id, &[], &[]).await;
        }
        let first = missing_after(&mut db, ACCOUNT, 0, 2).await.unwrap();
        assert_eq!(first.iter().map(|(_, t)| t[0]).collect::<Vec<_>>(), [7, 8]);
        let second = missing_after(&mut db, ACCOUNT, first[1].0, 2)
            .await
            .unwrap();
        assert_eq!(second.iter().map(|(_, t)| t[0]).collect::<Vec<_>>(), [9]);
        assert!(missing_after(&mut db, ACCOUNT, second[0].0, 2)
            .await
            .unwrap()
            .is_empty());
    }

    /// The whole pass against the public servers, with a recorded action the
    /// account is made to have paid for. It can't read it, so the details
    /// are complete only when the amounts need no explanation. Run with
    /// `cargo test --lib details::tests::mainnet -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn mainnet() {
        let (coin, _) = wallet().await;
        let coin = coin.set_lwd(0, "https://zec.rocks".to_string()).unwrap();
        let mut db = coin.get_connection().await.unwrap();
        let compact = pir::tests::recorded_compact();
        let mut ids = vec![];
        for (id, spent) in [(1, 2_000), (2, 900_000)] {
            let (id_tx, _) = scanned(&mut db, id, &[(3, spent)], &[]).await;
            let data = PendingAction {
                position: 1_668_072,
                compact: compact.clone(),
            };
            let data = PirData::Action(data).to_bytes().unwrap();
            chain_log::record_pending_output(&mut db, ACCOUNT, id_tx, HEIGHT, 3, 0, &data)
                .await
                .unwrap();
            ids.push(id_tx);
        }

        // Nobody listens there.
        set_private_details(&coin, PirMode::WhenPossible, "http://127.0.0.1:1")
            .await
            .unwrap();
        fetch(&coin, &[ACCOUNT]).await.unwrap();
        let reasons = missing(&coin, ACCOUNT).await.unwrap();
        println!("{reasons:?}");
        assert!(reasons
            .iter()
            .all(|m| matches!(m.reason, MissingReason::Failed { .. })));

        set_private_details(&coin, PirMode::WhenPossible, "")
            .await
            .unwrap();
        let started = std::time::Instant::now();
        fetch(&coin, &[ACCOUNT]).await.unwrap();
        println!("two lookups in {:?}", started.elapsed());
        assert_eq!(
            summary(&mut db, ids[0]).await,
            (2_000, Some(0), -2_000, true)
        );
        let reasons = missing(&coin, ACCOUNT).await.unwrap();
        assert_eq!(reasons.len(), 1);
        assert_eq!((reasons[0].id_tx, &reasons[0].reason), (ids[1], &MissingReason::PublicOnly));
    }

    /// With the setting on, a transparent payment is looked up by its
    /// display entry; one with a shielded part waits for the user (#1788).
    #[tokio::test]
    async fn a_transparent_payment_is_planned_for_its_display_entry() {
        let (coin, ours) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        let note = seal(1, &ours, 70_000, None, "", Shape::default());
        let (transparent, _) = scanned(&mut db, 1, &[(0, 80_000)], &[]).await;
        let (mixed, _) = scanned(&mut db, 2, &[(0, 80_000)], &[(&note, true)]).await;
        assert_eq!(plan(&mut db, PirMode::Off, transparent).await, Plan::Public);
        for mode in [PirMode::WhenPossible, PirMode::Always] {
            set_private_details(&coin, mode, "").await.unwrap();
            assert_eq!(plan(&mut db, mode, transparent).await, Plan::Display);
            assert_eq!(
                missing(&coin, ACCOUNT).await.unwrap(),
                [
                    Missing {
                        id_tx: transparent,
                        reason: MissingReason::NotFetchedYet,
                        private: true
                    },
                    Missing {
                        id_tx: mixed,
                        reason: MissingReason::PublicOnly,
                        private: false
                    }
                ],
                "{mode:?}"
            );
        }
    }

    /// Display entries by txid, and the txids asked for.
    #[derive(Default)]
    struct Entries {
        entries: HashMap<[u8; 32], Result<DisplayEntry, PirError>>,
        asked: Vec<[u8; 32]>,
    }

    impl Displays for Entries {
        async fn entry(&mut self, txid: [u8; 32], _: u32) -> Result<DisplayEntry, PirError> {
            self.asked.push(txid);
            self.entries
                .get(&txid)
                .cloned()
                .unwrap_or(Err(PirError::NotYetCovered))
        }
    }

    /// The entry of a payment of the account's `inputs` inputs, paying
    /// `outputs` (value, kind, the byte of its hash) out of `count`.
    fn display(
        fee: u64,
        inputs: u32,
        outputs: &[(u64, AddressKind, u8)],
        count: u32,
    ) -> DisplayEntry {
        use zakura_pir_client::transparent::testing::shard::txid::Tag;
        use zakura_pir_client::transparent::{EntryAddress, EntryOutput};
        let mut slots = [None, None];
        for (slot, (value, kind, byte)) in slots.iter_mut().zip(outputs) {
            *slot = Some(EntryOutput {
                value: *value,
                address: EntryAddress {
                    kind: *kind,
                    hash: [*byte; 20],
                },
            });
        }
        DisplayEntry {
            tag: Tag([1; 16]),
            coinbase: false,
            shielded_components: false,
            multiple_source_scripts: false,
            shielded_and_transparent_funding: false,
            fee,
            input_count: inputs,
            output_count: count,
            source: EntryAddress {
                kind: AddressKind::P2pkh,
                hash: [9; 20],
            },
            outputs: slots,
        }
    }

    /// A transparent payment of 80,000 recorded by the history, with its
    /// fee of 10,000.
    async fn transparent_payment(db: &mut SqliteConnection, id: u8) -> u32 {
        let (id_tx, _) = scanned(db, id, &[(0, 80_000)], &[]).await;
        chain_log::set_transaction_fee(db, id_tx, 10_000).await.unwrap();
        id_tx
    }

    async fn display_pass(coin: &Coin, entries: &mut Entries, ids: &[u32]) {
        let mut db = coin.get_connection().await.unwrap();
        let mut wanted = vec![];
        for &id_tx in ids {
            let txid: Vec<u8> = sqlx::query_scalar("SELECT txid FROM transactions WHERE id_tx = ?")
                .bind(id_tx)
                .fetch_one(&mut *db)
                .await
                .unwrap();
            wanted.push((ACCOUNT, id_tx, txid));
        }
        fetch_displays(coin, &mut db, entries, &wanted, Ask::Planned, &mut Tally::default())
            .await
            .unwrap();
    }

    /// Pool, index, value, address and mark of an output.
    type Output = (u8, u32, i64, String, Option<Vec<u8>>);

    /// The transaction's outputs.
    async fn outputs(db: &mut SqliteConnection, id_tx: u32) -> Vec<Output> {
        sqlx::query_as(
            "SELECT pool, vout, value, address, pir_data FROM outputs WHERE tx = ? ORDER BY vout",
        )
        .bind(id_tx)
        .fetch_all(db)
        .await
        .unwrap()
    }

    fn p2pkh(byte: u8) -> String {
        TransparentAddress::PublicKeyHash([byte; 20]).encode(&Network::Main)
    }

    /// The entry of a transparent payment gives its recipient and its
    /// change, so it needs nothing more (#1788).
    #[tokio::test]
    async fn a_transparent_payment_is_read_from_its_display_entry() {
        let (coin, _) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        set_private_details(&coin, PirMode::Always, "").await.unwrap();
        let id_tx = transparent_payment(&mut db, 1).await;
        let paid = [(50_000, AddressKind::P2pkh, 1), (20_000, AddressKind::P2sh, 2)];
        let mut entries = Entries::default();
        entries.entries.insert([1; 32], Ok(display(10_000, 1, &paid, 2)));
        display_pass(&coin, &mut entries, &[id_tx]).await;

        let p2sh = TransparentAddress::ScriptHash([2; 20]).encode(&Network::Main);
        assert_eq!(
            outputs(&mut db, id_tx).await,
            [(0, 0, 50_000, p2pkh(1), None), (0, 1, 20_000, p2sh, None)]
        );
        let (fee, _, _, details) = summary(&mut db, id_tx).await;
        assert_eq!((fee, details), (10_000, true));
        assert!(missing(&coin, ACCOUNT).await.unwrap().is_empty());
    }

    /// An entry that describes a part of the payment gives what it has; the
    /// rest waits for the user, and the entry is not asked for again.
    #[tokio::test]
    async fn a_display_entry_of_a_part_is_kept_and_not_asked_for_again() {
        let one = |kind| [(50_000, kind, 1)];
        let more = [(50_000, AddressKind::P2pkh, 1), (10_000, AddressKind::P2pkh, 2)];
        let shielded = DisplayEntry {
            shielded_components: true,
            ..display(10_000, 1, &one(AddressKind::P2pkh), 1)
        };
        type Case = (&'static str, DisplayEntry, Vec<Output>);
        let cases: [Case; 4] = [
            (
                "more than two outputs",
                display(10_000, 1, &more, 3),
                vec![
                    (0, 0, 50_000, p2pkh(1), None),
                    (0, 1, 10_000, p2pkh(2), None),
                    (0, 2, 0, String::new(), Some(vec![1])),
                ],
            ),
            (
                "a script with no address",
                display(10_000, 1, &one(AddressKind::Other), 1),
                vec![(0, 0, 0, String::new(), Some(vec![1]))],
            ),
            (
                "a shielded part",
                shielded,
                vec![
                    (0, 0, 50_000, p2pkh(1), None),
                    (0, 1, 0, String::new(), Some(vec![1])),
                ],
            ),
            (
                "another payer",
                display(10_000, 2, &[(100_000, AddressKind::P2pkh, 1)], 1),
                vec![
                    (0, 0, 100_000, p2pkh(1), None),
                    (0, 1, 0, String::new(), Some(vec![1])),
                ],
            ),
        ];
        for (case, entry, expected) in cases {
            let (coin, _) = wallet().await;
            let mut db = coin.get_connection().await.unwrap();
            set_private_details(&coin, PirMode::WhenPossible, "").await.unwrap();
            let id_tx = transparent_payment(&mut db, 1).await;
            let mut entries = Entries::default();
            entries.entries.insert([1; 32], Ok(entry));
            display_pass(&coin, &mut entries, &[id_tx]).await;
            assert_eq!(outputs(&mut db, id_tx).await, expected, "{case}");
            assert_eq!(
                missing(&coin, ACCOUNT).await.unwrap(),
                [Missing {
                    id_tx,
                    reason: MissingReason::RecipientPublicOnly,
                    private: false
                }],
                "{case}"
            );
            display_pass(&coin, &mut entries, &[id_tx]).await;
            assert_eq!(entries.asked.len(), 1, "{case}");
        }
    }

    /// An entry the history contradicts is not stored: the transaction
    /// waits for the user, and is looked up again on another server.
    #[tokio::test]
    async fn a_display_entry_the_history_contradicts_is_not_stored() {
        let paid = [(50_000, AddressKind::P2pkh, 1), (20_000, AddressKind::P2pkh, 2)];
        let short = [(50_000, AddressKind::P2pkh, 1), (10_000, AddressKind::P2pkh, 2)];
        for (case, entry) in [
            ("another fee", display(15_000, 1, &paid, 2)),
            ("amounts that do not add up", display(10_000, 1, &short, 2)),
        ] {
            let (coin, _) = wallet().await;
            let mut db = coin.get_connection().await.unwrap();
            set_private_details(&coin, PirMode::Always, "").await.unwrap();
            let id_tx = transparent_payment(&mut db, 1).await;
            let mut entries = Entries::default();
            entries.entries.insert([1; 32], Ok(entry));
            display_pass(&coin, &mut entries, &[id_tx]).await;
            assert_eq!(
                outputs(&mut db, id_tx).await,
                [(0, 0, 0, String::new(), Some(vec![0]))],
                "{case}"
            );
            let (fee, _, _, details) = summary(&mut db, id_tx).await;
            assert_eq!((fee, details), (10_000, false), "{case}");
            assert_eq!(plan(&mut db, PirMode::Always, id_tx).await, Plan::AskUser);

            set_private_details(&coin, PirMode::Always, "https://other.example")
                .await
                .unwrap();
            assert_eq!(plan(&mut db, PirMode::Always, id_tx).await, Plan::Display, "{case}");
        }
    }

    /// A lookup the server refuses for now is reported and asked again on
    /// the next pass, never publicly; one the server cannot serve stops the
    /// pass.
    #[tokio::test]
    async fn a_refused_display_lookup_is_asked_again_on_the_next_pass() {
        let (coin, _) = wallet().await;
        let mut db = coin.get_connection().await.unwrap();
        set_private_details(&coin, PirMode::WhenPossible, "").await.unwrap();
        let first = transparent_payment(&mut db, 1).await;
        let second = transparent_payment(&mut db, 2).await;
        let mut entries = Entries::default();
        entries.entries.insert([1; 32], Err(PirError::TooFewRecent));
        display_pass(&coin, &mut entries, &[first]).await;
        display_pass(&coin, &mut entries, &[first]).await;
        assert_eq!(entries.asked, [[1; 32], [1; 32]]);
        let failed = MissingReason::Failed {
            error: PirError::TooFewRecent.to_string(),
        };
        assert_eq!(missing_reason(&coin, ACCOUNT, first).await.unwrap(), Some(failed));

        entries.entries.insert([1; 32], Err(PirError::Busy));
        entries.asked.clear();
        display_pass(&coin, &mut entries, &[first, second]).await;
        assert_eq!(entries.asked, [[1; 32]], "the busy server is not asked again");
        let busy = MissingReason::Failed {
            error: PirError::Busy.to_string(),
        };
        assert_eq!(missing_reason(&coin, ACCOUNT, second).await.unwrap(), Some(busy));
    }
}
