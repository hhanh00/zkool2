mod exec;
mod plan;
mod pubkey;
mod state;
mod step;
mod task;

pub use step::{sign_step, SignStepOutcome};

pub(super) const COMMITMENT_PREFIX: &[u8] = b"CMT6";
/// One signer's part of an input's signing package. The coordinator sends
/// one memo per (input, signer) rather than the whole package, so that no
/// memo grows with the threshold: SPK5 carried the whole package and ran
/// out of room past three signers.
pub(super) const SIGPACKAGE_PREFIX: &[u8] = b"SPK6";
pub(super) const SIGSHARE_PREFIX: &[u8] = b"SSH3";
/// The coordinator's mailbox address for the session, broadcast alongside
/// the signing packages so that members need no stored address for it.
pub(super) const COORDINATOR_PREFIX: &[u8] = b"CRD1";

// ── Public API (unchanged surface for flutter / graphql callers) ──────────────

use anyhow::{anyhow, bail, Context as _, Result};
use bincode::config;
use pczt::{roles::verifier::Verifier, Pczt};
use sqlx::SqliteConnection;
use tracing::info;

use crate::{
    api::{
        coin::Network,
        frost::{FrostSignParams, SigningStatus},
        pay::PcztPackage,
    },
    account::get_orchard_vk,
    frost::dkg::delete_frost_state,
    Client, Sink,
};

use task::SignTask;


/// Checks that a transaction to sign is this group's. Every value-carrying
/// shielded spend of a PCZT carries the full viewing key of the note it
/// spends (a dummy spend has a random key and no value), so a file prepared
/// for another account is one whose spends carry another key. A group
/// account is Orchard-only, so a Sapling spend or output is one the session
/// could neither sign nor finalize (#1548). Caught here, with a clear
/// message, rather than minutes into a session that cannot sign.
pub async fn check_group_pczt(
    connection: &mut SqliteConnection,
    account: u32,
    pczt: &PcztPackage,
) -> Result<()> {
    let parsed = Pczt::parse(&pczt.pczt).map_err(|e| anyhow!("invalid transaction: {e:?}"))?;
    // v7 gives every action its own hash to sign (ZIP 248); a session signs
    // one hash for all of them, and is named after it.
    if *parsed.global().tx_version() == zcash_protocol::constants::V7_TX_VERSION {
        bail!("A FROST group cannot sign a v7 transaction; prepare it as v6");
    }
    let ours = get_orchard_vk(&mut *connection, account)
        .await?
        .context("this account has no Orchard viewing key")?
        .to_bytes();
    let mut spends = 0;
    let mut foreign = false;
    let mut check = |bundle: &orchard::pczt::Bundle| {
        for action in bundle.actions() {
            let spend = action.spend();
            if spend.value().is_none_or(|v| v.inner() == 0) {
                continue;
            }
            spends += 1;
            if spend.fvk().as_ref().map(|fvk| fvk.to_bytes()) != Some(ours) {
                foreign = true;
            }
        }
        Ok::<_, pczt::roles::verifier::OrchardError<()>>(())
    };
    let mut sapling = false;
    Verifier::new(parsed)
        .map_err(|e| anyhow::anyhow!("invalid PCZT: {e:?}"))?
        .with_sapling(|bundle| {
            sapling = !bundle.spends().is_empty() || !bundle.outputs().is_empty();
            Ok::<_, pczt::roles::verifier::SaplingError<()>>(())
        })
        .map_err(|e| anyhow!("invalid Sapling bundle: {e:?}"))?
        .with_orchard(&mut check)
        .map_err(|e| anyhow!("invalid Orchard bundle: {e:?}"))?
        .with_ironwood(&mut check)
        .map_err(|e| anyhow!("invalid Ironwood bundle: {e:?}"))?;
    if sapling {
        bail!("This transaction has Sapling inputs or outputs; a FROST group signs Orchard only");
    }
    if foreign {
        bail!("This transaction does not spend from this group: it was prepared for another account");
    }
    if spends == 0 {
        bail!("This transaction spends nothing from the group's shielded notes");
    }
    Ok(())
}

/// The value of the note a voting delegation spends: a note made up for the
/// delegation, never one on the chain.
const DELEGATION_NOTE_VALUE: u64 = 1;

/// A voting delegation (#1341): one Ironwood action that spends a made-up
/// note of value 1 and pays nothing to the voting hotkey, nothing else, and
/// no expiry. Its signature goes to the vote chain; the transaction is never
/// broadcast. Signing one authorizes 1 zatoshi at most, which is why it is
/// the one transaction without an expiry a group signs. Until the group
/// approves voting requests (#1690), a member checks the shape alone.
pub fn is_voting_delegation(pczt: &Pczt) -> bool {
    let Some(action) = pczt.ironwood().sole_action() else {
        return false;
    };
    *pczt.global().expiry_height() == 0
        && pczt.transparent().inputs().is_empty()
        && pczt.transparent().outputs().is_empty()
        && pczt.sapling().spends().is_empty()
        && pczt.sapling().outputs().is_empty()
        && pczt.orchard().actions().is_empty()
        && !pczt.issue().is_initialized()
        && *action.spend().value() == Some(DELEGATION_NOTE_VALUE)
        && *action.output().value() == Some(0)
}

/// The memo of a voting delegation's output: the text the voting crate
/// writes for a signer to show, naming the round and the delegated weight.
///
/// The output pays the voting hotkey with no outgoing viewing key, so the
/// memo is recovered from the note the PCZT describes: its recipient and
/// seed give the key the ciphertext was encrypted under. The ciphertext is
/// part of what the group signs, so the text is the one the signature
/// covers. `None` for any other PCZT, or an output that does not decrypt.
pub fn delegation_memo(pczt: &Pczt) -> Option<String> {
    use orchard::note_encryption::IronwoodDomain;
    use zcash_note_encryption::{try_output_recovery_with_pkd_esk, Domain as _};

    if !is_voting_delegation(pczt) {
        return None;
    }
    let mut memo = None;
    let _ = Verifier::new(pczt.clone()).ok()?.with_ironwood(|bundle| {
        if let [action] = bundle.actions().as_slice() {
            let output = action.output();
            let rho = orchard::note::Rho::from_bytes(&action.spend().nullifier().to_bytes());
            let note = rho.into_option().and_then(|rho| {
                orchard::note::Note::from_parts(
                    (*output.recipient())?,
                    (*output.value())?,
                    orchard::note::AssetBase::zatoshi(),
                    rho,
                    (*output.rseed())?,
                    *output.note_version(),
                )
                .into_option()
            });
            memo = note.and_then(|note| {
                let domain = IronwoodDomain::for_pczt_action(action);
                let esk = IronwoodDomain::derive_esk(&note)?;
                let pk_d = IronwoodDomain::get_pk_d(&note);
                try_output_recovery_with_pkd_esk(&domain, pk_d, esk, action)
                    .map(|(_, _, memo)| memo)
            });
        }
        Ok::<_, pczt::roles::verifier::OrchardError<()>>(())
    });
    let memo = memo?;
    let end = memo.iter().position(|b| *b == 0).unwrap_or(memo.len());
    String::from_utf8(memo[..end].to_vec()).ok()
}

/// The round name and the delegated weight in zatoshis that a delegation
/// memo states, as `zcash_voting::delegate::display_memo` writes them.
/// `None` for text in any other form.
pub fn parse_delegation_memo(memo: &str) -> Option<(String, u64)> {
    let rest =
        memo.strip_prefix("I am authorizing this hotkey managed by my wallet to vote on ")?;
    let (round, amount) = rest.rsplit_once(".\nAmount: ")?;
    let (whole, frac) = amount.strip_suffix(" ZEC.")?.split_once('.')?;
    if frac.len() != 8 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let weight = whole
        .parse::<u64>()
        .ok()?
        .checked_mul(100_000_000)?
        .checked_add(frac.parse::<u64>().ok()?)?;
    Some((round.to_owned(), weight))
}

/// Starts the wallet's signing session. There is one session at a time:
/// a session already stored is an error, not a silent no-op, so a caller
/// whose PCZT was not taken learns it (#1546). The session's three props
/// are written in one transaction, so a crash cannot leave a PCZT without
/// its params.
pub async fn init_sign(
    connection: &mut SqliteConnection,
    account: u32,
    funding_account: u32,
    coordinator: u8,
    pczt: &PcztPackage,
) -> Result<()> {
    info!(
        "init_sign: account={}, funding_account={}, coordinator={}",
        account, funding_account, coordinator
    );
    check_no_session(&mut *connection).await?;
    check_no_dkg(&mut *connection).await?;
    if !crate::frost::is_group_account(&mut *connection, account).await? {
        bail!("Account {account} is not a FROST group");
    }
    let dkg_params = crate::frost::dkg::get_dkg_params(&mut *connection, account).await?;
    let n = dkg_params.n;
    if !(1..=n).contains(&coordinator) {
        bail!("The coordinator id must be between 1 and {n}, got {coordinator}");
    }
    check_group_pczt(&mut *connection, account, pczt).await?;
    // The session's exits, the expiry of the transaction and of its own
    // messages, need an expiry height; a PCZT built elsewhere with none
    // would have no way to end (#1565). A voting delegation has none, and
    // ends when the coordinator stores its signature.
    let parsed = Pczt::parse(&pczt.pczt).map_err(|e| anyhow!("invalid transaction: {e:?}"))?;
    let delegation = is_voting_delegation(&parsed);
    if *parsed.global().expiry_height() == 0 && !delegation {
        bail!("This transaction has no expiry height; a FROST session needs one");
    }
    let pczt_bytes = bincode::encode_to_vec(pczt, config::legacy()).unwrap();
    let params = FrostSignParams {
        account,
        coordinator,
        funding_account,
    };
    let params_json = serde_json::to_string(&params).unwrap();
    let mut tx = crate::db::begin_immediate(&mut *connection).await?;
    sqlx::query("INSERT INTO props(key, value) VALUES ('frost_pczt', ?)")
        .bind(&pczt_bytes)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO props(key, value) VALUES ('frost_sign_params', ?)")
        .bind(&params_json)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO props(key, value) VALUES ('dkg_account', ?)")
        .bind(funding_account)
        .execute(&mut *tx)
        .await?;
    if delegation {
        crate::voting::group::begin_bundle_signing(
            &mut tx,
            account,
            &pczt.pczt,
            coordinator == dkg_params.id,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Refuses to start a signing session while one is stored.
async fn check_no_session(connection: &mut SqliteConnection) -> Result<()> {
    if is_signing_in_progress(&mut *connection).await? {
        bail!("A signing session is in progress; finish or cancel it first");
    }
    Ok(())
}

/// Refuses to start a signing session while a DKG runs. One protocol at
/// a time: the driver syncs one funding account per pass, and the
/// teardown of either protocol deletes the state of both (#1549).
async fn check_no_dkg(connection: &mut SqliteConnection) -> Result<()> {
    if crate::frost::dkg::dkg_in_progress(&mut *connection).await? {
        bail!("A DKG is in progress; finish or cancel it first");
    }
    Ok(())
}

pub async fn reset_sign(connection: &mut SqliteConnection) -> Result<()> {
    delete_frost_state(&mut *connection).await
}

/// The account paying for the messages of the signing session in
/// progress, if any.
pub async fn signing_funding_account(connection: &mut SqliteConnection) -> Result<Option<u32>> {
    if !is_signing_in_progress(&mut *connection).await? {
        return Ok(None);
    }
    Ok(Some(state::load_sign_params(&mut *connection).await?.funding_account))
}

/// The group account of the signing session in progress, if any.
pub async fn signing_account(connection: &mut SqliteConnection) -> Result<Option<u32>> {
    if !is_signing_in_progress(&mut *connection).await? {
        return Ok(None);
    }
    Ok(Some(state::load_sign_params(&mut *connection).await?.account))
}

/// A signing session is stored. The PCZT is the session: `init_sign`
/// writes it with the params in one transaction and `delete_frost_state`
/// removes every `frost_%` prop together, so this is the one predicate.
pub async fn is_signing_in_progress(connection: &mut SqliteConnection) -> Result<bool> {
    let exists =
        sqlx::query_as::<_, (bool,)>("SELECT TRUE FROM props WHERE key = 'frost_pczt'")
            .fetch_optional(&mut *connection)
            .await?;
    Ok(exists.is_some())
}

pub async fn in_sign(connection: &mut SqliteConnection) -> Result<bool> {
    is_signing_in_progress(connection).await
}

/// Whether the session in progress signs a voting delegation (#1341); false
/// when none is. A member's page asks while the session runs: the session
/// is gone once its part is done.
pub async fn signing_voting_delegation(connection: &mut SqliteConnection) -> Result<bool> {
    if !is_signing_in_progress(&mut *connection).await? {
        return Ok(false);
    }
    let pkg = state::load_pczt_pkg(&mut *connection).await?;
    let parsed = Pczt::parse(&pkg.pczt).map_err(|e| anyhow!("invalid transaction: {e:?}"))?;
    Ok(is_voting_delegation(&parsed))
}

// ── do_sign / do_sign_impl ───────────────────────────────────────────────────
//
// One signing pass, reported to the status sink the way the sequential
// orchestrator used to report its phases: one event per task the pass
// executed, then the wait or terminal it stopped at.

/// `wallet_db_path` locates the voting sidecar, where the signature of a
/// voting delegation goes (#1341).
#[allow(clippy::too_many_arguments)]
pub async fn do_sign_impl(
    network: &Network,
    connection: &mut SqliteConnection,
    client: &mut Client,
    height: u32,
    wallet_db_path: &std::path::Path,
    status: impl Sink<SigningStatus>,
    stopping: &(dyn Fn() -> bool + Send + Sync),
) -> Result<()> {
    info!("sign: starting at height {}", height);

    // The transaction being signed carries an expiry height; past it the
    // network drops it, so the session is worthless. Say so, once, instead
    // of letting the final broadcast fail.
    let expiry = match session_expiry(connection).await? {
        Some(expiry) => expiry,
        None => {
            info!("sign: no signing session in progress");
            return Ok(());
        }
    };
    if expiry != 0 && height >= expiry {
        info!("sign: the transaction expired at {expiry}, tip is {height}; ending the session");
        delete_frost_state(&mut *connection).await?;
        status.send(SigningStatus::Expired).await;
        return Ok(());
    }

    let Some(outcome) = sign_step(
        network,
        connection,
        client,
        height,
        wallet_db_path,
        stopping,
    )
    .await?
    else {
        info!("sign: no signing session in progress");
        return Ok(());
    };
    report_outcome(&outcome, &status).await;
    let ended = outcome.txid.is_some()
        || outcome.delegation.is_some()
        || outcome.executed.last() == Some(&SignTask::Done);
    if expiry != 0 && !ended && expiry - height <= EXPIRY_WARNING_BLOCKS {
        status
            .send(SigningStatus::ExpiringSoon {
                blocks_left: expiry - height,
            })
            .await;
    }
    Ok(())
}

/// Warn when the transaction being signed has this many blocks left.
pub const EXPIRY_WARNING_BLOCKS: u32 = 10;

/// The expiry height of the transaction being signed, 0 when it has none,
/// None when no session is in progress.
async fn session_expiry(connection: &mut SqliteConnection) -> Result<Option<u32>> {
    if !is_signing_in_progress(&mut *connection).await? {
        return Ok(None);
    }
    let pkg = state::load_pczt_pkg(&mut *connection).await?;
    let parsed = Pczt::parse(&pkg.pczt).map_err(|e| anyhow!("invalid transaction: {e:?}"))?;
    Ok(Some(*parsed.global().expiry_height()))
}

/// Tell the status sink what a pass did, in order.
async fn report_outcome(outcome: &SignStepOutcome, status: &impl Sink<SigningStatus>) {
    for task in &outcome.executed {
        // A delegation's signature is not a transaction to prepare or send.
        if *task == SignTask::Aggregate && outcome.delegation.is_some() {
            continue;
        }
        for s in sign_statuses_for(task) {
            status.send(s).await;
        }
    }
    if let Some((what, have, of)) = &outcome.progress {
        status
            .send(SigningStatus::WaitProgress {
                what: what.clone(),
                have: *have,
                of: *of,
            })
            .await;
    }
    if outcome.waiting_for_funds {
        status.send(SigningStatus::WaitingForFunds).await;
    }
    if let Some(txid) = &outcome.txid {
        info!("sign: transaction broadcast: {txid}");
        status.send(SigningStatus::TransactionSent(txid.clone())).await;
    }
    if let Some((account, signed)) = &outcome.delegation {
        info!(
            "sign: voting delegation bundle {} of round {} signed, {} left",
            signed.bundle_index, signed.round_id, signed.bundles_left
        );
        status
            .send(SigningStatus::SignatureReady {
                account: *account,
                round_id: signed.round_id.clone(),
                bundle_index: signed.bundle_index,
                bundles_left: signed.bundles_left,
            })
            .await;
    }
}

/// The status events a task stands for, in the order the orchestrator used
/// to emit them while doing the same work.
fn sign_statuses_for(task: &SignTask) -> Vec<SigningStatus> {
    match task {
        SignTask::EnsureMailbox => vec![],
        SignTask::AnnounceCoordinator => vec![SigningStatus::AnnouncingCoordinator],
        SignTask::WaitCoordinator => vec![SigningStatus::WaitingForCoordinator],
        SignTask::WaitOwnPublish => vec![SigningStatus::WaitOwnPublish],
        SignTask::SendCommitments => vec![SigningStatus::SendingCommitment],
        SignTask::WaitCommitments => vec![SigningStatus::WaitingForCommitments],
        SignTask::MakeSigpackages => vec![SigningStatus::SendingSigningPackage],
        SignTask::WaitSigpackages => vec![SigningStatus::WaitingForSigningPackage],
        SignTask::SendSigshares => vec![SigningStatus::SendingSignatureShare],
        SignTask::WaitSigshares => vec![SigningStatus::WaitingForSignatureShares],
        SignTask::Aggregate => vec![
            SigningStatus::PreparingTransaction,
            SigningStatus::SendingTransaction,
        ],
        SignTask::Done => vec![SigningStatus::SigningCompleted],
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;
    use crate::db::create_schema;
    use sqlx::Connection;

    async fn wallet() -> SqliteConnection {
        let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        create_schema(&mut db).await.unwrap();
        db
    }

    fn pczt() -> PcztPackage {
        PcztPackage {
            pczt: vec![],
            n_spends: [0; 4],
            sapling_indices: vec![],
            orchard_indices: vec![],
            ironwood_indices: vec![],
            can_sign: true,
            can_broadcast: true,
            price: None,
            category: None,
            is_issuance: false,
        }
    }

    async fn message(result: Result<()>) -> String {
        result.unwrap_err().to_string()
    }

    /// #1546: a second session is refused, and the caller is told why.
    #[tokio::test]
    async fn a_second_signing_session_is_an_error() {
        let mut db = wallet().await;
        sqlx::query("INSERT INTO props(key, value) VALUES ('frost_pczt', x'00')")
            .execute(&mut db)
            .await
            .unwrap();
        let m = message(init_sign(&mut db, 1, 2, 1, &pczt()).await).await;
        assert!(m.contains("signing session is in progress"), "{m}");
        assert!(in_sign(&mut db).await.unwrap());
    }

    /// #1531: only a FROST group account can have a signing session.
    #[tokio::test]
    async fn a_session_for_an_ordinary_account_is_an_error() {
        let mut db = wallet().await;
        let m = message(init_sign(&mut db, 1, 2, 1, &pczt()).await).await;
        assert!(m.contains("not a FROST group"), "{m}");
        assert!(!in_sign(&mut db).await.unwrap());
    }

    /// A group account of three, as the DKG leaves it.
    async fn group(db: &mut SqliteConnection, account: u32) {
        sqlx::query("INSERT INTO dkg_state(account, key_pkg) VALUES (?, x'00')")
            .bind(account)
            .execute(&mut *db)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO dkg_params(account, id, n, t, seed, birth_height, name)
             VALUES (?, 1, 3, 2, '', 0, 'group')",
        )
        .bind(account)
        .execute(&mut *db)
        .await
        .unwrap();
    }

    /// #1552: the coordinator is one of the group's participants.
    #[tokio::test]
    async fn a_coordinator_outside_the_group_is_an_error() {
        let mut db = wallet().await;
        group(&mut db, 1).await;
        for coordinator in [0, 4] {
            let m = message(init_sign(&mut db, 1, 2, coordinator, &pczt()).await).await;
            assert!(m.contains("coordinator id must be between 1 and 3"), "{m}");
        }
        assert!(!in_sign(&mut db).await.unwrap());
    }

    /// v7 has no single hash for the group to sign.
    #[tokio::test]
    async fn a_v7_transaction_is_refused_before_the_session_starts() {
        use crate::pay::plan::tests::assembly::transparent_package_at;
        let mut db = wallet().await;
        group(&mut db, 1).await;
        let v7 = transparent_package_at(360, true);
        let m = message(init_sign(&mut db, 1, 2, 1, &v7).await).await;
        assert!(m.contains("cannot sign a v7 transaction"), "{m}");
        assert!(!in_sign(&mut db).await.unwrap());
        let v6 = transparent_package_at(360, false);
        let m = message(init_sign(&mut db, 1, 2, 1, &v6).await).await;
        assert!(!m.contains("v7"), "{m}");
    }

    /// #1549: a DKG and a signing session never run together.
    #[tokio::test]
    async fn a_signing_session_cannot_start_during_a_dkg() {
        let mut db = wallet().await;
        sqlx::query("INSERT INTO props(key, value) VALUES ('dkg_account', '2')")
            .execute(&mut db)
            .await
            .unwrap();
        let m = message(init_sign(&mut db, 1, 2, 1, &pczt()).await).await;
        assert!(m.contains("DKG is in progress"), "{m}");
        assert!(!in_sign(&mut db).await.unwrap());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A sink that remembers what it was told.
    #[derive(Clone, Default)]
    struct Recorder(Arc<Mutex<Vec<String>>>);

    impl Sink<SigningStatus> for Recorder {
        async fn send(&self, value: SigningStatus) {
            self.0.lock().unwrap().push(format!("{value:?}"));
        }
        async fn send_error(&self, error: anyhow::Error) {
            self.0.lock().unwrap().push(format!("error: {error}"));
        }
    }

    fn outcome(executed: Vec<SignTask>) -> SignStepOutcome {
        SignStepOutcome {
            executed,
            waiting_for_funds: false,
            txid: None,
            progress: None,
            delegation: None,
        }
    }

    async fn events(outcome: SignStepOutcome) -> Vec<String> {
        let sink = Recorder::default();
        report_outcome(&outcome, &sink).await;
        let events = sink.0.lock().unwrap().clone();
        events
    }

    #[tokio::test]
    async fn a_participant_pass_reports_each_phase_in_order() {
        let e = events(outcome(vec![
            SignTask::EnsureMailbox,
            SignTask::SendCommitments,
            SignTask::WaitSigpackages,
        ]))
        .await;
        assert_eq!(e, ["SendingCommitment", "WaitingForSigningPackage"]);

        // The share goes out in one pass; the session ends, and the signer
        // is told so, in the pass that finds it mined.
        let e = events(outcome(vec![SignTask::SendSigshares])).await;
        assert_eq!(e, ["SendingSignatureShare"]);
        let e = events(outcome(vec![SignTask::Done])).await;
        assert_eq!(e, ["SigningCompleted"]);
    }

    #[tokio::test]
    async fn the_coordinator_sees_the_transaction_id_last() {
        let mut o = outcome(vec![SignTask::Aggregate]);
        o.txid = Some("ab".into());
        let e = events(o).await;
        assert_eq!(
            e,
            [
                "PreparingTransaction",
                "SendingTransaction",
                "TransactionSent(\"ab\")"
            ]
        );
    }

    /// A delegation's aggregation is a stored signature, not a transaction.
    #[tokio::test]
    async fn a_signed_delegation_is_reported_as_ready_not_sent() {
        let mut o = outcome(vec![SignTask::Aggregate]);
        o.delegation = Some((
            7,
            crate::voting::group::DelegationSigned {
                round_id: "aa".into(),
                bundle_index: 1,
                bundles_left: 0,
            },
        ));
        assert_eq!(
            events(o).await,
            [r#"SignatureReady { account: 7, round_id: "aa", bundle_index: 1, bundles_left: 0 }"#]
        );
    }

    #[tokio::test]
    async fn an_unfunded_publish_is_a_warning_not_a_phase() {
        let mut o = outcome(vec![SignTask::EnsureMailbox]);
        o.waiting_for_funds = true;
        assert_eq!(events(o).await, ["WaitingForFunds"]);
    }
}

#[cfg(test)]
mod delegation_tests {
    //! A FROST group signs its voting delegation (#1341): a transaction
    //! with no expiry, which `init_sign` takes only in that shape, and whose
    //! session the coordinator keys on the bundle it prepared.

    use super::*;
    use crate::{
        account::new_account,
        api::account::NewAccount,
        db::create_schema,
        voting::group::{
            bundle_requests, coordinator_hotkey, record_bundle_requests, BundleRequest,
            BundleSigningState,
        },
    };
    use incrementalmerkletree::Hashable as _;
    use orchard::{note::AssetBase, tree::MerkleHashOrchard};
    use pczt::roles::{creator::Creator, io_finalizer::IoFinalizer};
    use rand::rngs::SysRng;
    use rand_core::UnwrapErr;
    use sqlx::Connection as _;
    use zcash_primitives::transaction::{
        builder::{BuildConfig, Builder, BundlePadding},
        fees::fixed::FeeRule,
    };
    use zcash_protocol::{consensus::BlockHeight, memo::MemoBytes, value::Zatoshis};

    const NETWORK: Network = Network::Main;
    const MNEMONIC: &str = "equal clock rain latin plastic toss scrub modify clarify fold armor exchange gesture erase habit plug state forward demise demand limb risk only document";
    const ROUND: &str = "aa01";

    /// A group account of three in which this wallet is participant 1.
    async fn group() -> Result<(SqliteConnection, u32, orchard::keys::FullViewingKey)> {
        let mut db = SqliteConnection::connect("sqlite::memory:").await?;
        create_schema(&mut db).await?;
        let na = NewAccount {
            icon: None,
            name: "group".into(),
            restore: true,
            key: MNEMONIC.into(),
            passphrase: None,
            fingerprint: None,
            aindex: 0,
            birth: Some(1),
            folder: String::new(),
            pools: Some(7),
            use_internal: Some(true),
            internal: false,
            hw: 0,
        };
        let account = new_account(&NETWORK, &mut db, &na).await?;
        sqlx::query("INSERT INTO dkg_state(account, key_pkg) VALUES (?, x'00')")
            .bind(account)
            .execute(&mut db)
            .await?;
        sqlx::query(
            "INSERT INTO dkg_params(account, id, n, t, seed, birth_height, name)
             VALUES (?, 1, 3, 2, '', 0, 'group')",
        )
        .bind(account)
        .execute(&mut db)
        .await?;
        let fvk = get_orchard_vk(&mut db, account).await?.unwrap();
        Ok((db, account, fvk))
    }

    /// An Ironwood transaction spending one note of `spend` zatoshis of
    /// `fvk`, unpadded, with an output per entry of `outputs` and the rest
    /// as the fee.
    fn transaction(
        fvk: &orchard::keys::FullViewingKey,
        spend: u64,
        outputs: &[u64],
        expiry: u32,
    ) -> PcztPackage {
        transaction_with_memo(fvk, spend, outputs, expiry, MemoBytes::empty())
    }

    /// [`transaction`] with `memo` on every output.
    fn transaction_with_memo(
        fvk: &orchard::keys::FullViewingKey,
        spend: u64,
        outputs: &[u64],
        expiry: u32,
        memo: MemoBytes,
    ) -> PcztPackage {
        let recipient = fvk.address_at(0u32, orchard::keys::Scope::External);
        let rho = orchard::note::Rho::from_bytes(&[9u8; 32]).unwrap();
        let rseed = orchard::note::RandomSeed::from_bytes([7u8; 32], &rho).unwrap();
        let note = orchard::note::Note::from_parts(
            recipient,
            orchard::value::NoteValue::from_raw(spend),
            AssetBase::zatoshi(),
            rho,
            rseed,
            orchard::note::NoteVersion::V3,
        )
        .unwrap();
        let cmx = orchard::note::ExtractedNoteCommitment::from(note.commitment());
        let mut auth_path = [MerkleHashOrchard::empty_leaf(); 32];
        let mut node = MerkleHashOrchard::empty_leaf();
        for (level, sibling) in auth_path.iter_mut().enumerate() {
            *sibling = node;
            node = MerkleHashOrchard::combine(
                incrementalmerkletree::Level::from(level as u8),
                &node,
                &node,
            );
        }
        let merkle_path = orchard::tree::MerklePath::from_parts(0, auth_path);
        let anchor = merkle_path.root(cmx);
        let unpadded = BundlePadding {
            bundle_required: false,
            pad_to_minimum: Some(1),
        };
        let config = BuildConfig::Standard {
            sapling_anchor: None,
            orchard_anchor: None,
            ironwood_anchor: Some(anchor),
            orchard_padding: BundlePadding::DEFAULT,
            ironwood_padding: unpadded,
        };
        let mut builder = Builder::new(&NETWORK, BlockHeight::from_u32(3_500_000), config);
        builder
            .add_ironwood_spend::<std::convert::Infallible>(fvk.clone(), note, merkle_path)
            .unwrap();
        for value in outputs {
            builder
                .add_ironwood_output::<std::convert::Infallible>(
                    None,
                    recipient,
                    Zatoshis::const_from_u64(*value),
                    memo.clone(),
                )
                .unwrap();
        }
        let fee = FeeRule::non_standard(Zatoshis::const_from_u64(
            spend - outputs.iter().sum::<u64>(),
        ));
        let r = builder
            .build_for_pczt(UnwrapErr(SysRng), &fee)
            .unwrap();
        let mut parts = r.pczt_parts;
        parts.expiry_height = BlockHeight::from_u32(expiry);
        let pczt = Creator::build_from_parts(parts).unwrap();
        let pczt = IoFinalizer::new(pczt)
            .finalize_io(UnwrapErr(SysRng))
            .unwrap();
        PcztPackage {
            pczt: pczt.serialize().unwrap(),
            n_spends: [0, 0, 0, 1],
            sapling_indices: vec![],
            orchard_indices: vec![],
            ironwood_indices: vec![r.ironwood_meta.spend_action_index(0).unwrap()],
            can_sign: true,
            can_broadcast: false,
            price: None,
            category: None,
            is_issuance: false,
        }
    }

    fn delegation(fvk: &orchard::keys::FullViewingKey) -> PcztPackage {
        transaction(fvk, DELEGATION_NOTE_VALUE, &[0], 0)
    }

    /// A delegation reads back the memo the voting crate writes for a
    /// signer, round name and weight included; any other transaction has
    /// none to read.
    #[tokio::test]
    async fn a_delegation_states_its_round_and_weight() -> Result<()> {
        let (_db, _account, fvk) = group().await?;
        let text = zcash_voting::delegate::display_memo("FROST Group Poll", 150_000_001);
        let memo = MemoBytes::from_bytes(text.as_bytes()).unwrap();
        let package = transaction_with_memo(&fvk, DELEGATION_NOTE_VALUE, &[0], 0, memo.clone());
        let read = delegation_memo(&parsed(&package)).expect("the memo of a delegation");
        assert_eq!(read, text);
        assert_eq!(
            parse_delegation_memo(&read),
            Some(("FROST Group Poll".to_owned(), 150_000_001))
        );
        let summary = crate::api::frost::voting_delegation_summary(&package).unwrap();
        assert_eq!(summary.round_name.as_deref(), Some("FROST Group Poll"));
        assert_eq!(summary.weight, Some(150_000_001));
        // A delegation without the voting memo is still one, with nothing stated.
        let bare = crate::api::frost::voting_delegation_summary(&delegation(&fvk)).unwrap();
        assert_eq!((bare.round_name, bare.weight), (None, None));
        let payment = transaction_with_memo(&fvk, 10_000, &[5_000], 3_600_000, memo);
        assert_eq!(delegation_memo(&parsed(&payment)), None);
        assert_eq!(crate::api::frost::voting_delegation_summary(&payment), None);
        Ok(())
    }

    #[test]
    fn only_the_voting_crate_memo_form_parses() {
        let text = zcash_voting::delegate::display_memo("Poll. With dots", 7);
        assert_eq!(
            parse_delegation_memo(&text),
            Some(("Poll. With dots".to_owned(), 7))
        );
        assert_eq!(parse_delegation_memo("hello"), None);
        assert_eq!(parse_delegation_memo(&text.replace(" ZEC.", " ZEC")), None);
        assert_eq!(
            parse_delegation_memo(&text.replace(".00000007", ".7")),
            None
        );
    }

    fn parsed(package: &PcztPackage) -> Pczt {
        Pczt::parse(&package.pczt).unwrap()
    }

    #[tokio::test]
    async fn only_a_lone_one_zatoshi_spend_without_expiry_is_a_delegation() -> Result<()> {
        let (_db, _account, fvk) = group().await?;
        assert!(is_voting_delegation(&parsed(&delegation(&fvk))));
        // An expiry, more value, a payment, or a second action is a
        // transaction like any other.
        for (spend, outputs, expiry) in [
            (1, &[0][..], 100),
            (2, &[0], 0),
            (2, &[1], 0),
            (3, &[0, 0], 0),
        ] {
            let package = transaction(&fvk, spend, outputs, expiry);
            assert!(!is_voting_delegation(&parsed(&package)));
        }
        Ok(())
    }

    /// #1565 still holds for everything but a delegation.
    #[tokio::test]
    async fn a_transaction_without_expiry_is_refused_unless_a_delegation() -> Result<()> {
        let (mut db, account, fvk) = group().await?;
        let m = init_sign(&mut db, account, 2, 2, &transaction(&fvk, 2, &[0], 0))
            .await
            .unwrap_err()
            .to_string();
        assert!(m.contains("no expiry height"), "{m}");
        assert!(!in_sign(&mut db).await?);
        Ok(())
    }

    /// A member signs a delegation another wallet prepared, and its page
    /// can tell the session from a payment's.
    #[tokio::test]
    async fn a_member_signs_a_delegation_it_did_not_prepare() -> Result<()> {
        let (mut db, account, fvk) = group().await?;
        assert!(!signing_voting_delegation(&mut db).await?);
        init_sign(&mut db, account, 2, 2, &delegation(&fvk)).await?;
        assert!(in_sign(&mut db).await?);
        assert!(signing_voting_delegation(&mut db).await?);

        reset_sign(&mut db).await?;
        init_sign(
            &mut db,
            account,
            2,
            2,
            &transaction(&fvk, 10_000, &[5_000], 3_600_000),
        )
        .await?;
        assert!(!signing_voting_delegation(&mut db).await?);
        Ok(())
    }

    /// The signature goes to the sidecar of the wallet that prepared the
    /// delegation, so no other wallet may coordinate its signing.
    #[tokio::test]
    async fn only_the_wallet_that_prepared_a_delegation_coordinates_it() -> Result<()> {
        let (mut db, account, fvk) = group().await?;
        let m = init_sign(&mut db, account, 2, 1, &delegation(&fvk))
            .await
            .unwrap_err()
            .to_string();
        assert!(m.contains("Only the wallet that prepared"), "{m}");
        assert!(!in_sign(&mut db).await?);
        Ok(())
    }

    /// The coordinator's session marks the bundle it signs; a member's
    /// session of the coordinator's own delegation is refused, and so is a
    /// second signing of a signed bundle.
    #[tokio::test]
    async fn the_coordinator_session_marks_its_bundle() -> Result<()> {
        let (mut db, account, fvk) = group().await?;
        coordinator_hotkey(&mut db, account, ROUND, zcash_voting::Network::Regtest).await?;
        let package = delegation(&fvk);
        let request = BundleRequest {
            bundle_index: 0,
            weight: 5_000_000,
            package: package.clone(),
        };
        record_bundle_requests(&mut db, account, ROUND, 1, &[request.clone()]).await?;

        let m = init_sign(&mut db, account, 2, 2, &package)
            .await
            .unwrap_err()
            .to_string();
        assert!(m.contains("it has to coordinate"), "{m}");
        assert!(!in_sign(&mut db).await?);

        assert_eq!(
            crate::voting::group::start_bundle_signing(&mut db, account, ROUND, 2).await?,
            Some(0)
        );
        assert!(in_sign(&mut db).await?);
        let (bundle, _) = &bundle_requests(&mut db, account, ROUND).await?[0];
        assert_eq!(bundle.signing_state, BundleSigningState::Signing);
        let params = state::load_sign_params(&mut db).await?;
        assert_eq!((params.coordinator, params.funding_account), (1, 2));

        reset_sign(&mut db).await?;
        sqlx::query("UPDATE voting_session_bundles SET signing_state = 2")
            .execute(&mut db)
            .await?;
        let m = init_sign(&mut db, account, 2, 1, &package)
            .await
            .unwrap_err()
            .to_string();
        assert!(m.contains("already signed"), "{m}");
        assert_eq!(
            crate::voting::group::start_bundle_signing(&mut db, account, ROUND, 2).await?,
            None
        );
        assert!(!in_sign(&mut db).await?);
        Ok(())
    }
}
