//! Group voting sessions: the wallet state of a FROST group account that
//! votes through a per-round hotkey (#1686).
//!
//! One session per group account and round, on the coordinator and on every
//! member that loaded the voting request or received the reveal. It holds the
//! round's hotkey seed (on a member only once revealed), the delegation
//! bundles, the choices the group agreed, and the audit verdicts. Unlike the
//! `.voting` sidecar, these tables live in the wallet database and travel in
//! the account export, so a restored coordinator can still vote and reveal
//! and a restored member can still audit.
//!
//! The types double as the account export format (`IOAccount`): a field
//! change here is an export format change.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, ensure, Result};
use serde::{Deserialize, Serialize};
use serde_with::{hex::Hex, serde_as};
use sqlx::{sqlite::SqliteRow, Connection as _, Row, SqliteConnection};

use crate::api::pay::{pczt_config, PcztPackage};

/// This wallet's part in a group voting session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionRole {
    /// Built the voting request, holds the hotkey, casts and reveals.
    Coordinator,
    /// Approved the request, or only received the reveal; audits.
    Member,
}

/// Where a group voting session stands.
///
/// A member only reaches `Requested` (it approved the request) and
/// `Revealed` (it received the seed).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionState {
    /// The request was built (coordinator) or approved (member).
    Requested,
    /// Every bundle is signed and submitted.
    Delegated,
    /// The agreed choices are cast.
    Voted,
    /// The seed was sent (coordinator) or received (member).
    Revealed,
}

/// The group signature of one delegation bundle. The signature itself is
/// kept in the voting sidecar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BundleSigningState {
    /// No signing session has run for the bundle yet.
    Pending,
    /// A FROST signing session for the bundle is under way.
    Signing,
    /// The aggregated signature is stored.
    Signed,
}

/// The audit result of one bundle and proposal. "Not revealed" is not a
/// verdict: it is a closed round whose session has no seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    /// The vote found is the agreed choice, or no vote was found for a
    /// proposal agreed as skipped.
    Matches,
    /// A vote for another option, or for a proposal agreed as skipped.
    VotedSomethingElse,
    /// A vote was cast but matches no option under the standard derivation.
    CastButUnverifiable,
    /// No vote was found for a proposal that had an agreed choice.
    NotVoted,
}

/// One group voting session with all its rows.
#[serde_as]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupVotingSession {
    /// The round, hex-encoded as the voting crate and sidecar key it.
    pub round_id: String,
    pub role: SessionRole,
    pub state: SessionState,
    /// The hotkey's stored secret (`VotingHotkey::stored_secret`). Present
    /// on the coordinator from creation, on a member once revealed.
    #[serde_as(as = "Option<Hex>")]
    pub hotkey_seed: Option<Vec<u8>>,
    /// The hotkey's raw 43-byte Orchard address.
    #[serde_as(as = "Hex")]
    pub hotkey_address: Vec<u8>,
    /// Unix time the session was created.
    pub created_at: u32,
    /// Unix time the reveal was sent (coordinator) or received (member).
    pub revealed_at: Option<u32>,
    pub bundles: Vec<SessionBundle>,
    /// Empty on a member that never loaded the request.
    pub choices: Vec<AgreedChoice>,
    pub verdicts: Vec<AuditVerdict>,
}

/// One delegation bundle of a session.
#[serde_as]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionBundle {
    pub bundle_index: u32,
    /// Delegated weight in zatoshis; on a member, recomputed from the
    /// delegation opening.
    pub weight: u64,
    /// The VAN blinding (32 bytes). On a member, known once revealed.
    #[serde_as(as = "Option<Hex>")]
    pub van_comm_rand: Option<Vec<u8>>,
    pub signing_state: BundleSigningState,
}

/// The option the group agreed for one proposal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgreedChoice {
    pub proposal_id: u32,
    /// The option index, or `None` when the proposal is skipped.
    pub choice: Option<u32>,
}

/// The audit verdict of one bundle and proposal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditVerdict {
    pub bundle_index: u32,
    pub proposal_id: u32,
    pub verdict: Verdict,
    /// The option actually found, when it differs from the agreed one.
    pub found_choice: Option<u32>,
    /// Unix time of the audit.
    pub checked_at: u32,
}

impl SessionRole {
    fn to_db(self) -> u8 {
        match self {
            SessionRole::Coordinator => 0,
            SessionRole::Member => 1,
        }
    }

    fn from_db(value: u8) -> Result<Self> {
        match value {
            0 => Ok(SessionRole::Coordinator),
            1 => Ok(SessionRole::Member),
            _ => Err(anyhow!("unknown voting session role {value}")),
        }
    }
}

impl SessionState {
    fn to_db(self) -> u8 {
        match self {
            SessionState::Requested => 0,
            SessionState::Delegated => 1,
            SessionState::Voted => 2,
            SessionState::Revealed => 3,
        }
    }

    fn from_db(value: u8) -> Result<Self> {
        match value {
            0 => Ok(SessionState::Requested),
            1 => Ok(SessionState::Delegated),
            2 => Ok(SessionState::Voted),
            3 => Ok(SessionState::Revealed),
            _ => Err(anyhow!("unknown voting session state {value}")),
        }
    }
}

impl BundleSigningState {
    fn to_db(self) -> u8 {
        match self {
            BundleSigningState::Pending => 0,
            BundleSigningState::Signing => 1,
            BundleSigningState::Signed => 2,
        }
    }

    fn from_db(value: u8) -> Result<Self> {
        match value {
            0 => Ok(BundleSigningState::Pending),
            1 => Ok(BundleSigningState::Signing),
            2 => Ok(BundleSigningState::Signed),
            _ => Err(anyhow!("unknown bundle signing state {value}")),
        }
    }
}

impl Verdict {
    fn to_db(self) -> u8 {
        match self {
            Verdict::Matches => 0,
            Verdict::VotedSomethingElse => 1,
            Verdict::CastButUnverifiable => 2,
            Verdict::NotVoted => 3,
        }
    }

    fn from_db(value: u8) -> Result<Self> {
        match value {
            0 => Ok(Verdict::Matches),
            1 => Ok(Verdict::VotedSomethingElse),
            2 => Ok(Verdict::CastButUnverifiable),
            3 => Ok(Verdict::NotVoted),
            _ => Err(anyhow!("unknown audit verdict {value}")),
        }
    }
}

/// Stores a session with its bundles, choices and verdicts under `account`,
/// in one transaction. Fails when the account already has a session for the
/// round.
pub async fn store_session(
    connection: &mut SqliteConnection,
    account: u32,
    session: &GroupVotingSession,
) -> Result<u32> {
    let mut tx = connection.begin().await?;
    let id_session = sqlx::query(
        "INSERT INTO voting_sessions
        (account, round_id, role, state, hotkey_seed, hotkey_address, created_at, revealed_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(account)
    .bind(&session.round_id)
    .bind(session.role.to_db())
    .bind(session.state.to_db())
    .bind(session.hotkey_seed.as_deref())
    .bind(&session.hotkey_address)
    .bind(session.created_at)
    .bind(session.revealed_at)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid() as u32;

    for bundle in session.bundles.iter() {
        sqlx::query(
            "INSERT INTO voting_session_bundles
            (session, bundle_index, weight, van_comm_rand, signing_state)
            VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id_session)
        .bind(bundle.bundle_index)
        .bind(i64::try_from(bundle.weight)?)
        .bind(bundle.van_comm_rand.as_deref())
        .bind(bundle.signing_state.to_db())
        .execute(&mut *tx)
        .await?;
    }
    for choice in session.choices.iter() {
        sqlx::query(
            "INSERT INTO voting_session_choices (session, proposal_id, choice)
            VALUES (?, ?, ?)",
        )
        .bind(id_session)
        .bind(choice.proposal_id)
        .bind(choice.choice)
        .execute(&mut *tx)
        .await?;
    }
    for verdict in session.verdicts.iter() {
        sqlx::query(
            "INSERT INTO voting_session_verdicts
            (session, bundle_index, proposal_id, verdict, found_choice, checked_at)
            VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id_session)
        .bind(verdict.bundle_index)
        .bind(verdict.proposal_id)
        .bind(verdict.verdict.to_db())
        .bind(verdict.found_choice)
        .bind(verdict.checked_at)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(id_session)
}

/// Loads every session of `account` with all its rows, oldest first.
pub async fn load_sessions(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<Vec<GroupVotingSession>> {
    let rows = sqlx::query(
        "SELECT id_session, round_id, role, state, hotkey_seed, hotkey_address,
        created_at, revealed_at
        FROM voting_sessions WHERE account = ? ORDER BY id_session",
    )
    .bind(account)
    .fetch_all(&mut *connection)
    .await?;

    let mut sessions = Vec::with_capacity(rows.len());
    for row in rows {
        sessions.push(load_session_rows(connection, &row).await?);
    }
    Ok(sessions)
}

/// The session of `account` for `round_id`, if the wallet has one.
pub async fn load_session(
    connection: &mut SqliteConnection,
    account: u32,
    round_id: &str,
) -> Result<Option<GroupVotingSession>> {
    let row = sqlx::query(
        "SELECT id_session, round_id, role, state, hotkey_seed, hotkey_address,
        created_at, revealed_at
        FROM voting_sessions WHERE account = ? AND round_id = ?",
    )
    .bind(account)
    .bind(round_id)
    .fetch_optional(&mut *connection)
    .await?;
    match row {
        Some(row) => Ok(Some(load_session_rows(connection, &row).await?)),
        None => Ok(None),
    }
}

/// Builds a session from its `voting_sessions` row and its child rows.
async fn load_session_rows(
    connection: &mut SqliteConnection,
    row: &SqliteRow,
) -> Result<GroupVotingSession> {
    let id_session: u32 = row.get(0);
    let bundles = sqlx::query(
        "SELECT bundle_index, weight, van_comm_rand, signing_state
        FROM voting_session_bundles WHERE session = ? ORDER BY bundle_index",
    )
    .bind(id_session)
    .fetch_all(&mut *connection)
    .await?
    .iter()
    .map(|row: &SqliteRow| {
        Ok(SessionBundle {
            bundle_index: row.get(0),
            weight: u64::try_from(row.get::<i64, _>(1))?,
            van_comm_rand: row.get(2),
            signing_state: BundleSigningState::from_db(row.get(3))?,
        })
    })
    .collect::<Result<Vec<_>>>()?;
    let choices = sqlx::query(
        "SELECT proposal_id, choice
        FROM voting_session_choices WHERE session = ? ORDER BY proposal_id",
    )
    .bind(id_session)
    .fetch_all(&mut *connection)
    .await?
    .iter()
    .map(|row: &SqliteRow| AgreedChoice {
        proposal_id: row.get(0),
        choice: row.get(1),
    })
    .collect();
    let verdicts = sqlx::query(
        "SELECT bundle_index, proposal_id, verdict, found_choice, checked_at
        FROM voting_session_verdicts WHERE session = ?
        ORDER BY bundle_index, proposal_id",
    )
    .bind(id_session)
    .fetch_all(&mut *connection)
    .await?
    .iter()
    .map(|row: &SqliteRow| {
        Ok(AuditVerdict {
            bundle_index: row.get(0),
            proposal_id: row.get(1),
            verdict: Verdict::from_db(row.get(2))?,
            found_choice: row.get(3),
            checked_at: row.get(4),
        })
    })
    .collect::<Result<Vec<_>>>()?;

    Ok(GroupVotingSession {
        round_id: row.get(1),
        role: SessionRole::from_db(row.get(2))?,
        state: SessionState::from_db(row.get(3))?,
        hotkey_seed: row.get(4),
        hotkey_address: row.get(5),
        created_at: row.get(6),
        revealed_at: row.get(7),
        bundles,
        choices,
        verdicts,
    })
}

/// The hotkey a group coordinator votes with in `round_id`: the one stored
/// in its session for the round, or a fresh one in a new session the first
/// time the round is prepared (#1341). Never the per-wallet hotkey of seed
/// accounts, because the group's is revealed after the round (#1692).
///
/// A member's session is refused: only the coordinator wallet votes for the
/// group.
pub async fn coordinator_hotkey(
    connection: &mut SqliteConnection,
    account: u32,
    round_id: &str,
    network: zcash_voting::Network,
) -> Result<zcash_voting::prelude::VotingHotkey> {
    use zcash_voting::prelude::{generate_random_voting_hotkey, VotingHotkey};

    let mut tx = crate::db::begin_immediate(&mut *connection).await?;
    if let Some(session) = load_session(&mut tx, account, round_id).await? {
        ensure!(
            session.role == SessionRole::Coordinator,
            "this wallet is a member of the group's vote in this round; only the coordinator votes"
        );
        let seed = session
            .hotkey_seed
            .ok_or_else(|| anyhow!("the group's session for this round has no hotkey"))?;
        return Ok(VotingHotkey::from_stored_secret(&seed, network)?);
    }
    let hotkey = generate_random_voting_hotkey(network)?;
    let created_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| u32::try_from(elapsed.as_secs()).unwrap_or(u32::MAX))
        .unwrap_or_default();
    store_session(
        &mut tx,
        account,
        &GroupVotingSession {
            round_id: round_id.to_owned(),
            role: SessionRole::Coordinator,
            state: SessionState::Requested,
            hotkey_seed: Some(hotkey.stored_secret().to_vec()),
            hotkey_address: hotkey.raw_orchard_address().to_vec(),
            created_at,
            revealed_at: None,
            bundles: vec![],
            choices: vec![],
            verdicts: vec![],
        },
    )
    .await?;
    tx.commit().await?;
    Ok(hotkey)
}

/// The signing request of one delegation bundle: what the group signs for
/// it in a FROST session (#1341).
#[derive(Clone, Debug)]
pub struct BundleRequest {
    pub bundle_index: u32,
    /// Delegated weight in zatoshis.
    pub weight: u64,
    /// The redacted delegation PCZT, packed for the signers.
    pub package: PcztPackage,
}

/// The coordinator's session for `round_id`. A member's session, or none,
/// is an error: only the coordinator delegates.
async fn coordinator_session_id(
    connection: &mut SqliteConnection,
    account: u32,
    round_id: &str,
) -> Result<u32> {
    let (id_session, role): (u32, u8) = sqlx::query_as(
        "SELECT id_session, role FROM voting_sessions WHERE account = ? AND round_id = ?",
    )
    .bind(account)
    .bind(round_id)
    .fetch_optional(&mut *connection)
    .await?
    .ok_or_else(|| anyhow!("the group has no voting session for round {round_id}"))?;
    ensure!(
        SessionRole::from_db(role)? == SessionRole::Coordinator,
        "this wallet is a member of the group's vote in this round; only the coordinator delegates"
    );
    Ok(id_session)
}

/// Records the delegation the coordinator asks the group to sign for
/// `round_id`: `bundle_count` bundles, of which `requests` are still owed a
/// signature. A bundle missing from `requests` already has its signature in
/// the sidecar and is marked signed; a bundle past the count no longer
/// exists and is dropped. A signed bundle keeps its row as it is.
pub async fn record_bundle_requests(
    connection: &mut SqliteConnection,
    account: u32,
    round_id: &str,
    bundle_count: u32,
    requests: &[BundleRequest],
) -> Result<()> {
    let mut tx = crate::db::begin_immediate(&mut *connection).await?;
    let session = coordinator_session_id(&mut tx, account, round_id).await?;
    sqlx::query("DELETE FROM voting_session_bundles WHERE session = ? AND bundle_index >= ?")
        .bind(session)
        .bind(bundle_count)
        .execute(&mut *tx)
        .await?;
    for bundle_index in 0..bundle_count {
        if requests.iter().any(|r| r.bundle_index == bundle_index) {
            continue;
        }
        sqlx::query(
            "UPDATE voting_session_bundles SET signing_state = ?
            WHERE session = ? AND bundle_index = ?",
        )
        .bind(BundleSigningState::Signed.to_db())
        .bind(session)
        .bind(bundle_index)
        .execute(&mut *tx)
        .await?;
    }
    for request in requests {
        ensure!(
            request.bundle_index < bundle_count,
            "bundle {} is past the round's {bundle_count} bundles",
            request.bundle_index
        );
        let packed = bincode::encode_to_vec(&request.package, pczt_config())?;
        sqlx::query(
            "INSERT INTO voting_session_bundles
            (session, bundle_index, weight, signing_state, request)
            VALUES (?, ?, ?, ?, ?)
            ON CONFLICT (session, bundle_index) DO UPDATE
            SET weight = excluded.weight, request = excluded.request
            WHERE signing_state != ?",
        )
        .bind(session)
        .bind(request.bundle_index)
        .bind(i64::try_from(request.weight)?)
        .bind(BundleSigningState::Pending.to_db())
        .bind(packed)
        .bind(BundleSigningState::Signed.to_db())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// The coordinator's delegation bundles for `round_id` with their signing
/// requests, in bundle order; none when the wallet has no session for it.
pub async fn bundle_requests(
    connection: &mut SqliteConnection,
    account: u32,
    round_id: &str,
) -> Result<Vec<(SessionBundle, Option<PcztPackage>)>> {
    let rows = sqlx::query(
        "SELECT b.bundle_index, b.weight, b.van_comm_rand, b.signing_state, b.request
        FROM voting_session_bundles b
        JOIN voting_sessions s ON s.id_session = b.session
        WHERE s.account = ? AND s.round_id = ? AND s.role = ?
        ORDER BY b.bundle_index",
    )
    .bind(account)
    .bind(round_id)
    .bind(SessionRole::Coordinator.to_db())
    .fetch_all(&mut *connection)
    .await?;
    rows.iter()
        .map(|row| {
            let bundle = SessionBundle {
                bundle_index: row.get(0),
                weight: u64::try_from(row.get::<i64, _>(1))?,
                van_comm_rand: row.get(2),
                signing_state: BundleSigningState::from_db(row.get(3))?,
            };
            let package = row
                .get::<Option<Vec<u8>>, _>(4)
                .map(|packed| decode_package(&packed))
                .transpose()?;
            Ok((bundle, package))
        })
        .collect()
}

fn decode_package(packed: &[u8]) -> Result<PcztPackage> {
    Ok(bincode::decode_from_slice(packed, pczt_config())?.0)
}

/// The coordinator's bundle whose request is the delegation `pczt`.
struct RequestedBundle {
    session: u32,
    round_id: String,
    bundle_index: u32,
    signing_state: BundleSigningState,
}

/// Finds the bundle of `account` that asks the group to sign `pczt`, among
/// the coordinator's requests of every round.
async fn requested_bundle(
    connection: &mut SqliteConnection,
    account: u32,
    pczt: &[u8],
) -> Result<Option<RequestedBundle>> {
    let rows = sqlx::query(
        "SELECT b.session, s.round_id, b.bundle_index, b.signing_state, b.request
        FROM voting_session_bundles b
        JOIN voting_sessions s ON s.id_session = b.session
        WHERE s.account = ? AND s.role = ? AND b.request IS NOT NULL",
    )
    .bind(account)
    .bind(SessionRole::Coordinator.to_db())
    .fetch_all(&mut *connection)
    .await?;
    for row in rows {
        if decode_package(&row.get::<Vec<u8>, _>(4))?.pczt == pczt {
            return Ok(Some(RequestedBundle {
                session: row.get(0),
                round_id: row.get(1),
                bundle_index: row.get(2),
                signing_state: BundleSigningState::from_db(row.get(3))?,
            }));
        }
    }
    Ok(None)
}

/// Called as a FROST signing session for a voting delegation starts. On the
/// wallet that prepared the delegation, the bundle is marked as signing; that
/// wallet has to coordinate the session, as the aggregated signature goes to
/// its sidecar. Anywhere else this is a member's session, and only a member
/// may sign a delegation it did not prepare (#1341).
pub async fn begin_bundle_signing(
    connection: &mut SqliteConnection,
    account: u32,
    pczt: &[u8],
    coordinates: bool,
) -> Result<()> {
    let Some(bundle) = requested_bundle(&mut *connection, account, pczt).await? else {
        ensure!(
            !coordinates,
            "Only the wallet that prepared this voting delegation can coordinate its signing"
        );
        return Ok(());
    };
    ensure!(
        coordinates,
        "This wallet prepared the voting delegation: it has to coordinate the signing"
    );
    ensure!(
        bundle.signing_state != BundleSigningState::Signed,
        "Bundle {} of this round's delegation is already signed",
        bundle.bundle_index
    );
    set_signing_state(
        connection,
        bundle.session,
        bundle.bundle_index,
        BundleSigningState::Signing,
    )
    .await
}

async fn set_signing_state(
    connection: &mut SqliteConnection,
    session: u32,
    bundle_index: u32,
    state: BundleSigningState,
) -> Result<()> {
    sqlx::query(
        "UPDATE voting_session_bundles SET signing_state = ?
        WHERE session = ? AND bundle_index = ?",
    )
    .bind(state.to_db())
    .bind(session)
    .bind(bundle_index)
    .execute(&mut *connection)
    .await?;
    Ok(())
}

/// Starts the FROST signing session of the first bundle of `round_id` that
/// is not signed yet, with this wallet as the coordinator. Returns its
/// index, or none when every bundle is signed.
pub async fn start_bundle_signing(
    connection: &mut SqliteConnection,
    account: u32,
    round_id: &str,
    funding_account: u32,
) -> Result<Option<u32>> {
    let next = bundle_requests(&mut *connection, account, round_id)
        .await?
        .into_iter()
        .find(|(bundle, _)| bundle.signing_state != BundleSigningState::Signed);
    let Some((bundle, package)) = next else {
        return Ok(None);
    };
    let package = package.ok_or_else(|| {
        anyhow!(
            "bundle {} has no signing request; prepare the delegation again",
            bundle.bundle_index
        )
    })?;
    let coordinator = crate::frost::dkg::get_dkg_params(&mut *connection, account)
        .await?
        .id;
    crate::frost::sign::init_sign(connection, account, funding_account, coordinator, &package)
        .await?;
    Ok(Some(bundle.bundle_index))
}

/// A delegation bundle the group has signed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelegationSigned {
    pub round_id: String,
    pub bundle_index: u32,
    /// The bundles of the round still to sign; the round run can go on when
    /// none is left.
    pub bundles_left: u32,
}

/// The group's aggregated signature of a voting delegation, on the
/// coordinator: it goes to the sidecar, where the round run reads it, in
/// place of a broadcast. The bundle is marked signed, the signing session
/// ends, and the session of the next bundle starts (#1341).
#[allow(clippy::too_many_arguments)]
pub async fn finish_bundle_signing(
    connection: &mut SqliteConnection,
    wallet_db_path: &std::path::Path,
    account: u32,
    funding_account: u32,
    pczt: &[u8],
    sighash: &[u8],
    rk: [u8; 32],
    signature: [u8; 64],
) -> Result<DelegationSigned> {
    let bundle = requested_bundle(&mut *connection, account, pczt)
        .await?
        .ok_or_else(|| {
            anyhow!("This voting delegation is not one this wallet prepared: its signature has nowhere to go")
        })?;
    let fvk = crate::account::get_orchard_vk(&mut *connection, account)
        .await?
        .ok_or_else(|| anyhow!("account {account} has no Orchard viewing key"))?;
    let sidecar = crate::voting::sidecar::VotingSidecar::open(
        wallet_db_path.to_path_buf(),
        group_wallet_id(&fvk),
    )
    .await?;
    let (round_id, bundle_index, sighash) = (
        bundle.round_id.clone(),
        bundle.bundle_index,
        sighash.to_vec(),
    );
    sidecar
        .run(move |db| {
            db.store_keystone_signature(&round_id, bundle_index, &signature, &sighash, &rk)
        })
        .await?;

    let mut tx = crate::db::begin_immediate(&mut *connection).await?;
    set_signing_state(
        &mut tx,
        bundle.session,
        bundle.bundle_index,
        BundleSigningState::Signed,
    )
    .await?;
    crate::frost::dkg::delete_frost_state(&mut tx).await?;
    tx.commit().await?;

    // The signature is stored whatever happens next; a session that cannot
    // start is started again with `voting_sign_delegation`.
    if let Err(error) =
        start_bundle_signing(&mut *connection, account, &bundle.round_id, funding_account).await
    {
        tracing::warn!(
            "the signing of the next bundle of round {} did not start: {error:#}",
            bundle.round_id
        );
    }
    let (bundles_left,): (u32,) = sqlx::query_as(
        "SELECT COUNT(*) FROM voting_session_bundles WHERE session = ? AND signing_state != ?",
    )
    .bind(bundle.session)
    .bind(BundleSigningState::Signed.to_db())
    .fetch_one(&mut *connection)
    .await?;
    Ok(DelegationSigned {
        round_id: bundle.round_id,
        bundle_index: bundle.bundle_index,
        bundles_left,
    })
}

/// Personalization of the digest that stands in for a seed fingerprint for
/// a FROST group account.
const GROUP_ID_PERSONALIZATION: &[u8; 16] = b"ZkoolFrostVoteId";

/// The 32 bytes that identify a FROST group account to the voting crate in
/// place of a seed fingerprint: a digest of the group's Orchard full viewing
/// key. The crate only embeds them in PCZT metadata and keys rows by them;
/// it never checks them against a key.
pub fn group_identity_digest(fvk: &orchard::keys::FullViewingKey) -> [u8; 32] {
    let hash = blake2b_simd::Params::new()
        .hash_length(32)
        .personal(GROUP_ID_PERSONALIZATION)
        .hash(&fvk.to_bytes());
    let mut digest = [0u8; 32];
    digest.copy_from_slice(hash.as_bytes());
    digest
}

/// The voting sidecar's wallet id for a FROST group account. A seed
/// account's id is `<fingerprint hex>:<account index>`; the prefix keeps the
/// two apart.
pub fn group_wallet_id(fvk: &orchard::keys::FullViewingKey) -> String {
    format!("frost:{}", hex::encode(group_identity_digest(fvk)))
}

/// The delegation identity of a FROST group account: the group's Orchard
/// full viewing key, which the note source stamps on every note and from
/// which the proof's randomized key is recomputed, with the group digest in
/// place of a seed fingerprint and account index 0.
pub fn group_delegation_identity(
    fvk: &orchard::keys::FullViewingKey,
) -> zcash_voting::delegation_pipeline::DelegationAccountIdentity {
    zcash_voting::delegation_pipeline::DelegationAccountIdentity {
        fvk_bytes: fvk.to_bytes().to_vec(),
        seed_fingerprint: group_identity_digest(fvk),
        account_index: 0,
    }
}

/// Deletes every session of `account` and their rows, children first. The
/// schema's cascades do the same where foreign keys are enforced (sqlx's
/// default); this covers a connection where they are not.
pub async fn delete_account_sessions(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<()> {
    for query in [
        "DELETE FROM voting_session_verdicts WHERE session IN
            (SELECT id_session FROM voting_sessions WHERE account = ?)",
        "DELETE FROM voting_session_choices WHERE session IN
            (SELECT id_session FROM voting_sessions WHERE account = ?)",
        "DELETE FROM voting_session_bundles WHERE session IN
            (SELECT id_session FROM voting_sessions WHERE account = ?)",
        "DELETE FROM voting_sessions WHERE account = ?",
    ] {
        sqlx::query(query)
            .bind(account)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        account::new_account,
        api::{account::NewAccount, coin::Network},
        db::create_schema,
        io::{export_account, import_account},
    };

    const NETWORK: Network = Network::Main;
    const MNEMONIC: &str = "equal clock rain latin plastic toss scrub modify clarify fold armor exchange gesture erase habit plug state forward demise demand limb risk only document";
    const TABLES: [&str; 4] = [
        "voting_sessions",
        "voting_session_bundles",
        "voting_session_choices",
        "voting_session_verdicts",
    ];

    async fn wallet() -> Result<SqliteConnection> {
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        create_schema(&mut db).await?;
        Ok(db)
    }

    async fn account(db: &mut SqliteConnection, aindex: u32) -> Result<u32> {
        let na = NewAccount {
            icon: None,
            name: format!("group {aindex}"),
            restore: true,
            key: MNEMONIC.into(),
            passphrase: None,
            fingerprint: None,
            aindex,
            birth: Some(1),
            folder: String::new(),
            pools: Some(7),
            use_internal: Some(true),
            internal: false,
            hw: 0,
        };
        new_account(&NETWORK, db, &na).await
    }

    fn coordinator_session(round_id: &str) -> GroupVotingSession {
        GroupVotingSession {
            round_id: round_id.into(),
            role: SessionRole::Coordinator,
            state: SessionState::Voted,
            hotkey_seed: Some(vec![0x5e; 64]),
            hotkey_address: vec![0xad; 43],
            created_at: 1_765_000_000,
            revealed_at: None,
            bundles: vec![
                SessionBundle {
                    bundle_index: 0,
                    weight: 12_500_000_000,
                    van_comm_rand: Some(vec![1; 32]),
                    signing_state: BundleSigningState::Signed,
                },
                SessionBundle {
                    bundle_index: 1,
                    weight: 37_500_000,
                    van_comm_rand: Some(vec![2; 32]),
                    signing_state: BundleSigningState::Signed,
                },
            ],
            choices: vec![
                AgreedChoice {
                    proposal_id: 1,
                    choice: Some(2),
                },
                AgreedChoice {
                    proposal_id: 2,
                    choice: None,
                },
            ],
            verdicts: vec![
                AuditVerdict {
                    bundle_index: 0,
                    proposal_id: 1,
                    verdict: Verdict::Matches,
                    found_choice: None,
                    checked_at: 1_765_100_000,
                },
                AuditVerdict {
                    bundle_index: 1,
                    proposal_id: 2,
                    verdict: Verdict::VotedSomethingElse,
                    found_choice: Some(0),
                    checked_at: 1_765_100_000,
                },
            ],
        }
    }

    /// A member that never loaded the request and only received the reveal.
    fn revealed_member_session(round_id: &str) -> GroupVotingSession {
        GroupVotingSession {
            round_id: round_id.into(),
            role: SessionRole::Member,
            state: SessionState::Revealed,
            hotkey_seed: Some(vec![0x7a; 64]),
            hotkey_address: vec![0xbe; 43],
            created_at: 1_765_200_000,
            revealed_at: Some(1_765_200_000),
            bundles: vec![SessionBundle {
                bundle_index: 0,
                weight: 25_000_000,
                van_comm_rand: Some(vec![3; 32]),
                signing_state: BundleSigningState::Pending,
            }],
            choices: vec![],
            verdicts: vec![],
        }
    }

    async fn row_counts(db: &mut SqliteConnection, account: u32) -> Result<Vec<i64>> {
        let mut counts = vec![];
        for query in [
            "SELECT COUNT(*) FROM voting_sessions WHERE account = ?",
            "SELECT COUNT(*) FROM voting_session_bundles WHERE session IN
                (SELECT id_session FROM voting_sessions WHERE account = ?)",
            "SELECT COUNT(*) FROM voting_session_choices WHERE session IN
                (SELECT id_session FROM voting_sessions WHERE account = ?)",
            "SELECT COUNT(*) FROM voting_session_verdicts WHERE session IN
                (SELECT id_session FROM voting_sessions WHERE account = ?)",
        ] {
            let (n,): (i64,) = sqlx::query_as(query)
                .bind(account)
                .fetch_one(&mut *db)
                .await?;
            counts.push(n);
        }
        Ok(counts)
    }

    async fn total_rows(db: &mut SqliteConnection) -> Result<Vec<i64>> {
        let mut counts = vec![];
        for query in [
            "SELECT COUNT(*) FROM voting_sessions",
            "SELECT COUNT(*) FROM voting_session_bundles",
            "SELECT COUNT(*) FROM voting_session_choices",
            "SELECT COUNT(*) FROM voting_session_verdicts",
        ] {
            let (n,): (i64,) = sqlx::query_as(query).fetch_one(&mut *db).await?;
            counts.push(n);
        }
        Ok(counts)
    }

    /// Opening a wallet from before #1689 creates the four tables, and
    /// opening it again keeps the rows.
    #[tokio::test]
    async fn opening_an_older_wallet_creates_the_tables_and_reopening_keeps_rows() -> Result<()> {
        let mut db = wallet().await?;
        for table in TABLES.iter().rev() {
            sqlx::query(sqlx::AssertSqlSafe(format!("DROP TABLE {table}")))
                .execute(&mut db)
                .await?;
        }

        create_schema(&mut db).await?;
        for table in TABLES {
            let (n,): (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?",
            )
            .bind(table)
            .fetch_one(&mut db)
            .await?;
            assert_eq!(n, 1, "{table} created");
        }

        let account = account(&mut db, 0).await?;
        let session = coordinator_session("aa01");
        store_session(&mut db, account, &session).await?;
        create_schema(&mut db).await?;
        assert_eq!(load_sessions(&mut db, account).await?, vec![session]);
        Ok(())
    }

    /// The account export carries the sessions, seeds included, and the
    /// import restores them under the new account.
    #[tokio::test]
    async fn export_and_import_round_trip_the_sessions() -> Result<()> {
        let mut db = wallet().await?;
        let account = account(&mut db, 0).await?;
        let sessions = vec![coordinator_session("aa01"), revealed_member_session("bb02")];
        for session in sessions.iter() {
            store_session(&mut db, account, session).await?;
        }
        assert_eq!(load_sessions(&mut db, account).await?, sessions);

        let data = export_account(&mut db, account).await?;
        let sync = crate::sync::session::SyncSession::new();
        let run = sync.try_begin().unwrap();
        import_account(&NETWORK, &mut run.held(&mut db), &data).await?;
        let (imported,): (u32,) = sqlx::query_as("SELECT MAX(id_account) FROM accounts")
            .fetch_one(&mut db)
            .await?;
        assert_ne!(imported, account);
        assert_eq!(load_sessions(&mut db, imported).await?, sessions);
        Ok(())
    }

    /// A second session for the same account and round is refused.
    #[tokio::test]
    async fn one_session_per_account_and_round() -> Result<()> {
        let mut db = wallet().await?;
        let account = account(&mut db, 0).await?;
        store_session(&mut db, account, &coordinator_session("aa01")).await?;
        assert!(
            store_session(&mut db, account, &revealed_member_session("aa01"))
                .await
                .is_err()
        );
        assert_eq!(row_counts(&mut db, account).await?, vec![1, 2, 2, 2]);
        Ok(())
    }

    fn group_fvk(byte: u8) -> orchard::keys::FullViewingKey {
        let sk = orchard::keys::SpendingKey::from_bytes([byte; 32]).unwrap();
        orchard::keys::FullViewingKey::from(&sk)
    }

    /// A group's sidecar id and delegation identity come from its viewing
    /// key alone, are stable, and cannot be mistaken for a seed account's
    /// `<fingerprint>:<index>` id.
    #[test]
    fn a_group_is_identified_by_its_viewing_key() {
        let fvk = group_fvk(7);
        let id = group_wallet_id(&fvk);
        assert_eq!(id, group_wallet_id(&group_fvk(7)));
        assert_ne!(id, group_wallet_id(&group_fvk(8)));
        assert_eq!(
            id,
            format!("frost:{}", hex::encode(group_identity_digest(&fvk)))
        );

        let identity = group_delegation_identity(&fvk);
        assert_eq!(identity.fvk_bytes, fvk.to_bytes().to_vec());
        assert_eq!(identity.seed_fingerprint, group_identity_digest(&fvk));
        assert_eq!(identity.account_index, 0);
    }

    /// The coordinator's first preparation of a round creates its session
    /// with a fresh hotkey; later ones reuse it; another round gets another.
    #[tokio::test]
    async fn the_coordinator_hotkey_is_created_once_per_round() -> Result<()> {
        let network = zcash_voting::Network::Regtest;
        let mut db = wallet().await?;
        let account = account(&mut db, 0).await?;

        let first = coordinator_hotkey(&mut db, account, "aa01", network).await?;
        let again = coordinator_hotkey(&mut db, account, "aa01", network).await?;
        let other = coordinator_hotkey(&mut db, account, "bb02", network).await?;
        assert_eq!(first.stored_secret(), again.stored_secret());
        assert_ne!(first.stored_secret(), other.stored_secret());

        let session = load_session(&mut db, account, "aa01").await?.unwrap();
        assert_eq!(session.role, SessionRole::Coordinator);
        assert_eq!(session.state, SessionState::Requested);
        assert_eq!(session.hotkey_seed.as_deref(), Some(first.stored_secret()));
        assert_eq!(session.hotkey_address, first.raw_orchard_address().to_vec());
        assert_eq!(load_sessions(&mut db, account).await?.len(), 2);
        Ok(())
    }

    /// A wallet that is a member of the group's vote in a round cannot
    /// become its coordinator.
    #[tokio::test]
    async fn a_member_session_has_no_coordinator_hotkey() -> Result<()> {
        let mut db = wallet().await?;
        let account = account(&mut db, 0).await?;
        store_session(&mut db, account, &revealed_member_session("aa01")).await?;
        let err = coordinator_hotkey(&mut db, account, "aa01", zcash_voting::Network::Regtest)
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("only the coordinator votes"),
            "{err}"
        );
        Ok(())
    }

    fn package(tag: u8) -> PcztPackage {
        PcztPackage {
            pczt: vec![tag; 4],
            n_spends: [0, 0, 0, 1],
            sapling_indices: vec![],
            orchard_indices: vec![],
            ironwood_indices: vec![0],
            can_sign: true,
            can_broadcast: false,
            price: None,
            category: None,
            is_issuance: false,
        }
    }

    fn request(bundle_index: u32, tag: u8) -> BundleRequest {
        BundleRequest {
            bundle_index,
            weight: 1_000_000 * (u64::from(bundle_index) + 1),
            package: package(tag),
        }
    }

    async fn states(
        db: &mut SqliteConnection,
        account: u32,
    ) -> Result<Vec<(u32, BundleSigningState, Option<u8>)>> {
        Ok(bundle_requests(db, account, "aa01")
            .await?
            .into_iter()
            .map(|(bundle, package)| {
                (
                    bundle.bundle_index,
                    bundle.signing_state,
                    package.map(|p| p.pczt[0]),
                )
            })
            .collect())
    }

    /// The coordinator keeps a request per owed bundle; a later preparation
    /// marks the bundles signed in the meantime and drops the ones past the
    /// round's count, and never touches a signed bundle's row.
    #[tokio::test]
    async fn the_coordinator_keeps_a_request_per_owed_bundle() -> Result<()> {
        use BundleSigningState::*;
        let mut db = wallet().await?;
        let account = account(&mut db, 0).await?;
        coordinator_hotkey(&mut db, account, "aa01", zcash_voting::Network::Regtest).await?;

        record_bundle_requests(
            &mut db,
            account,
            "aa01",
            3,
            &[request(0, 1), request(1, 2), request(2, 3)],
        )
        .await?;
        assert_eq!(
            states(&mut db, account).await?,
            vec![
                (0, Pending, Some(1)),
                (1, Pending, Some(2)),
                (2, Pending, Some(3))
            ]
        );
        let (bundle, _) = &bundle_requests(&mut db, account, "aa01").await?[1];
        assert_eq!(bundle.weight, 2_000_000);

        // Bundle 0 got its signature; the layout shrank to two bundles; a
        // rebuilt request replaces the old one.
        record_bundle_requests(&mut db, account, "aa01", 2, &[request(1, 9)]).await?;
        assert_eq!(
            states(&mut db, account).await?,
            vec![(0, Signed, Some(1)), (1, Pending, Some(9))]
        );

        // A signed bundle's row is final.
        record_bundle_requests(&mut db, account, "aa01", 2, &[request(0, 7), request(1, 9)])
            .await?;
        assert_eq!(
            states(&mut db, account).await?,
            vec![(0, Signed, Some(1)), (1, Pending, Some(9))]
        );

        assert!(
            record_bundle_requests(&mut db, account, "aa01", 1, &[request(1, 9)])
                .await
                .is_err()
        );
        assert!(bundle_requests(&mut db, account, "bb02").await?.is_empty());
        Ok(())
    }

    /// Only the coordinator delegates.
    #[tokio::test]
    async fn a_member_or_a_missing_session_keeps_no_request() -> Result<()> {
        let mut db = wallet().await?;
        let account = account(&mut db, 0).await?;
        let err = record_bundle_requests(&mut db, account, "aa01", 1, &[request(0, 1)])
            .await
            .unwrap_err();
        assert!(err.to_string().contains("no voting session"), "{err}");

        store_session(&mut db, account, &revealed_member_session("aa01")).await?;
        let err = record_bundle_requests(&mut db, account, "aa01", 1, &[request(0, 1)])
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("only the coordinator delegates"),
            "{err}"
        );
        assert!(bundle_requests(&mut db, account, "aa01").await?.is_empty());
        Ok(())
    }

    /// Deleting an account removes its sessions and their rows, and leaves
    /// another account's alone, whether or not the connection enforces
    /// foreign keys.
    #[tokio::test]
    async fn deleting_an_account_removes_its_sessions() -> Result<()> {
        for foreign_keys in ["ON", "OFF"] {
            let mut db = wallet().await?;
            let deleted = account(&mut db, 0).await?;
            let kept = account(&mut db, 1).await?;
            store_session(&mut db, deleted, &coordinator_session("aa01")).await?;
            store_session(&mut db, deleted, &revealed_member_session("bb02")).await?;
            store_session(&mut db, kept, &coordinator_session("aa01")).await?;
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "PRAGMA foreign_keys = {foreign_keys}"
            )))
            .execute(&mut db)
            .await?;

            crate::db::delete_account(&mut db, deleted).await?;

            assert_eq!(
                row_counts(&mut db, kept).await?,
                vec![1, 2, 2, 2],
                "{foreign_keys}"
            );
            assert_eq!(
                total_rows(&mut db).await?,
                vec![1, 2, 2, 2],
                "{foreign_keys}"
            );
        }
        Ok(())
    }
}
