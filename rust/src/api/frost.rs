#[cfg(feature = "flutter")]
use crate::frb_generated::StreamSink;
use anyhow::{Context as _, Ok, Result};
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;
use serde::{Deserialize, Serialize};
use sqlx::{query, sqlite::SqliteRow, Row, SqliteConnection};

use crate::{
    api::coin::Coin,
    frost::dkg::{get_dkg_params, get_mailbox_account},
    frost::keys::CURRENT_DKG_VERSION,
    sync::{session::SyncRun, synchronize_within},
};
use crate::api::sync::SyncOutcome;
use crate::frost::driver::{Cancel, Driver};
use std::str::FromStr;
#[cfg(feature = "flutter")]
use std::time::Duration;

use super::pay::PcztPackage;

#[cfg_attr(feature = "flutter", frb)]
pub async fn set_dkg_params(
    name: &str,
    id: u8,
    n: u8,
    t: u8,
    funding_account: u32,
    c: &Coin,
) -> Result<()> {
    set_dkg_params_versioned(name, id, n, t, funding_account, CURRENT_DKG_VERSION, c).await
}

/// Start a DKG under an explicit generation. The app always runs the
/// current one; the GraphQL server exposes the choice so that tests can
/// form a legacy group and exercise its upgrade.
pub async fn set_dkg_params_versioned(
    name: &str,
    id: u8,
    n: u8,
    t: u8,
    funding_account: u32,
    dkg_version: u8,
    c: &Coin,
) -> Result<()> {
    let mut connection = c.get_connection().await?;
    let mut client = c.client().await?;
    crate::frost::dkg::set_dkg_params(
        &c.network(),
        &mut connection,
        &mut client,
        name,
        id,
        n,
        t,
        funding_account,
        dkg_version,
    )
    .await
}

/// Create the ZIP 2005 sibling of a legacy frost account (or return the
/// existing one). The legacy account is unchanged; the sibling has the
/// same shares and a new, quantum-recoverable address.
#[cfg_attr(feature = "flutter", frb)]
pub async fn upgrade_frost_account(account: u32, c: &Coin) -> Result<u32> {
    let mut connection = c.get_connection().await?;
    let mut client = c.client().await?;
    let height = client.latest_height().await?;
    crate::frost::upgrade::upgrade_account(&c.network(), &mut connection, account, height).await
}

/// Plan the sweep of a legacy frost account's spendable balance to its
/// sibling in the Ironwood pool. The package is signed through the usual
/// FROST signing flow (`init_sign`).
#[cfg_attr(feature = "flutter", frb)]
pub async fn plan_frost_sweep(account: u32, c: &Coin) -> Result<PcztPackage> {
    let mut connection = c.get_connection().await?;
    let mut client = c.client().await?;
    crate::frost::upgrade::plan_sweep(&c.network(), &mut connection, &mut client, account).await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn has_dkg_params(c: &Coin) -> Result<bool> {
    let mut connection = c.get_connection().await?;
    let exists =
        sqlx::query_as::<_, (String,)>("SELECT value FROM props WHERE key = 'dkg_account'")
            .fetch_optional(&mut *connection)
            .await?;
    Ok(exists.is_some())
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn init_dkg(c: &Coin) -> Result<()> {
    let mut connection = c.get_connection().await?;
    let account = get_funding_account(&mut *connection).await?;
    let dkg_params = get_dkg_params(&mut *connection, account).await?;
    get_mailbox_account(
        &c.network(),
        &mut *connection,
        account,
        dkg_params.id,
        dkg_params.birth_height,
    )
    .await?;

    Ok(())
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn has_dkg_addresses(c: &Coin) -> Result<bool> {
    let mut connection = c.get_connection().await?;
    let account = get_funding_account(&mut *connection).await?;
    let dkg_params = get_dkg_params(&mut *connection, account).await?;
    let addresses =
        crate::frost::dkg::get_addresses(&mut *connection, account, dkg_params.n).await?;
    Ok(addresses.iter().all(|a| !a.is_empty()))
}

/// Sync the funding account plus the internal frost-* accounts — the mailbox
/// and broadcast addresses the protocol messages arrive on — under the sync
/// session `run` the caller holds. The funding account pays for the memos.
/// Returns the post-sync height.
///
/// `pub(crate)`, not `pub`: it takes a `&mut SqliteConnection` that cannot cross
/// the flutter_rust_bridge boundary; the protocol driver (`frost::driver`)
/// is its caller on both the app and the server, and it keeps `run` for the
/// step that follows, so the step's writes never overlap a sync.
///
/// Returns `None` when the sync was cancelled: a step planned from stale
/// notes can double-spend, so the caller must not step on it and tries
/// again later.
pub(crate) async fn sync_frost_accounts(
    run: &mut SyncRun<'_>,
    c: &Coin,
    connection: &mut SqliteConnection,
    account: u32,
    height: u32,
) -> Result<Option<u32>> {
    let mut accounts =
        query("SELECT id_account FROM accounts WHERE name LIKE 'frost-%' AND internal = 1")
            .map(|r: SqliteRow| r.get::<u32, _>(0))
            .fetch_all(&mut *connection)
            .await?;
    accounts.push(account);
    let outcome = synchronize_within(
        run,
        (),
        accounts,
        height,
        100,
        false,
        c,
    )
    .await?;
    Ok(match outcome {
        SyncOutcome::Synced { height } => Some(height),
        SyncOutcome::Skipped | SyncOutcome::Cancelled => None,
    })
}

pub async fn get_dkg_addresses(c: &Coin) -> Result<Vec<String>> {
    let mut connection = c.get_connection().await?;
    let account = get_funding_account(&mut connection).await?;
    let n = get_dkg_params(&mut connection, account).await?.n;
    let addresses = crate::frost::dkg::get_addresses(&mut connection, account, n).await?;
    Ok(addresses)
}

pub async fn set_dkg_address(id: u8, address: &str, c: &Coin) -> Result<()> {
    let mut connection = c.get_connection().await?;
    let account = get_funding_account(&mut connection).await?;
    let dkg_params = get_dkg_params(&mut connection, account).await?;
    crate::frost::dkg::set_dkg_address(
        &mut connection,
        account,
        id,
        dkg_params.id,
        dkg_params.n,
        address,
    )
    .await
}

pub(crate) async fn get_funding_account(connection: &mut SqliteConnection) -> Result<u32> {
    let (account,): (String,) = sqlx::query_as("SELECT value FROM props WHERE key = 'dkg_account'")
        .fetch_one(&mut *connection)
        .await?;
    // Written by the wallet as a number; anything else is a hand-edited
    // row, reported rather than panicked on (#1490).
    let account = u32::from_str(&account)
        .with_context(|| format!("dkg_account prop is not an account id: {account:?}"))?;
    Ok(account)
}

#[cfg(test)]
mod funding_account_tests {
    use super::*;
    use sqlx::Connection;

    async fn wallet_with(value: &str) -> SqliteConnection {
        let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::db::create_schema(&mut db).await.unwrap();
        sqlx::query("INSERT INTO props(key, value) VALUES ('dkg_account', ?)")
            .bind(value)
            .execute(&mut db)
            .await
            .unwrap();
        db
    }

    #[tokio::test]
    async fn a_numeric_selector_is_the_account() {
        let mut db = wallet_with("7").await;
        assert_eq!(get_funding_account(&mut db).await.unwrap(), 7);
    }

    #[tokio::test]
    async fn a_non_numeric_selector_is_an_error_naming_it() {
        let mut db = wallet_with("not-a-u32").await;
        let err = get_funding_account(&mut db).await.unwrap_err().to_string();
        assert!(err.contains("\"not-a-u32\""), "{err}");
        let err = crate::frost::dkg::in_dkg(&mut db).await.unwrap_err().to_string();
        assert!(err.contains("\"not-a-u32\""), "{err}");
    }
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DKGParams {
    pub id: u8,
    pub n: u8,
    pub t: u8,
    pub birth_height: u32,
}

#[derive(Clone, Debug)]
pub enum DKGStatus {
    WaitParams,
    WaitAddresses(Vec<String>),
    /// Round 0 exchanges participant signing keys before the FROST rounds
    /// proper; it needs its own status so the UI does not report it as round 1.
    PublishRound0Pkg,
    WaitRound0Pkg,
    PublishRound1Pkg,
    WaitRound1Pkg,
    PublishRound2Pkg,
    WaitRound2Pkg,
    /// A round's package could not be funded yet: the note spent for the
    /// previous round is locked and its change is not mined. Transient — the
    /// next block retries. Shown as an info/warning, not an error.
    WaitingForFunds,
    /// Our last package is not mined yet; the next round waits for it so
    /// the two never compete for the funding note.
    WaitOwnPublish,
    /// How far a wait on the others has got: [have] of [of] [what] are in.
    /// Sent after the wait status of the pass that stopped there.
    WaitProgress { what: String, have: u8, of: u8 },
    Finalize,
    SharedAddress(String),
    /// Terminal: participant `peer` runs DKG version `theirs` while this
    /// wallet runs `ours`. The group would not derive one address, so the
    /// DKG stops; every device must run the same build and start again.
    VersionMismatch { peer: u8, ours: u8, theirs: u8 },
}

/// The member's backup string for a frost account: one `zkfrost` bech32m
/// string holding the participant id, t, n, the signing share and the
/// group's sk. As sensitive as a seed phrase. For a legacy (dkg-0, dkg-1)
/// account it is a device-loss backup only.
#[cfg_attr(feature = "flutter", frb)]
pub async fn export_frost_backup(account: u32, c: &Coin) -> Result<String> {
    let mut connection = c.get_connection().await?;
    crate::frost::backup::export_backup(&c.network(), &mut connection, account).await
}

/// A frost account restored from a backup string.
#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrostRestore {
    pub account: u32,
    /// 0 for a legacy group, 2 for a ZIP 2005 one.
    pub dkg_version: u8,
}

/// The generation a backup string and a group viewing key match: 0 for a
/// legacy key, 2 for a ZIP 2005 one. Fails when the string is not the
/// group's. What a restore form should tick by default.
#[cfg_attr(feature = "flutter", frb)]
pub fn match_frost_backup(backup: &str, ufvk: &str, c: &Coin) -> Result<u8> {
    crate::frost::backup::match_backup(&c.network(), backup, ufvk)
}

/// Restore frost accounts from a backup string and the group's unified
/// full viewing key: the legacy account, the ZIP 2005 one, or both, since
/// the string's sk derives both from the key's ak. No peer addresses are
/// needed; a fresh mailbox is created at the first signing session. Born
/// at `birth`, or at Orchard activation when not given.
#[cfg_attr(feature = "flutter", frb)]
pub async fn restore_frost_backup(
    name: &str,
    backup: &str,
    ufvk: &str,
    legacy: bool,
    zip2005: bool,
    birth: Option<u32>,
    c: &Coin,
) -> Result<Vec<FrostRestore>> {
    let mut connection = c.get_connection().await?;
    let mut versions = vec![];
    if legacy {
        versions.push(crate::frost::keys::DKG_VERSION_0);
    }
    if zip2005 {
        versions.push(crate::frost::keys::DKG_VERSION_2);
    }
    let restored = crate::frost::backup::restore_backup(
        &c.network(),
        &mut connection,
        name,
        backup,
        ufvk,
        &versions,
        birth,
    )
    .await?;
    Ok(restored
        .into_iter()
        .map(|(account, dkg_version)| FrostRestore {
            account,
            dkg_version,
        })
        .collect())
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn init_sign(
    coordinator: u8,
    funding_account: u32,
    pczt: &PcztPackage,
    account: u32,
    c: &Coin,
) -> Result<()> {
    let mut connection = c.get_connection().await?;
    crate::frost::sign::init_sign(
        &mut *connection,
        account,
        funding_account,
        coordinator,
        pczt,
    )
    .await
}

/// Fails with a clear message when [pczt] was not prepared for the group
/// [account]; see `frost::sign::check_group_pczt`. The signing setup checks
/// too; this lets a page refuse a loaded file before offering to sign it.
#[cfg_attr(feature = "flutter", frb)]
pub async fn check_group_pczt(account: u32, pczt: &PcztPackage, c: &Coin) -> Result<()> {
    let mut connection = c.get_connection().await?;
    crate::frost::sign::check_group_pczt(&mut *connection, account, pczt).await
}

/// What a voting delegation asks the group to sign (#1341), for the page a
/// member loads it on: the memo of its output, and the round and weight the
/// memo states when it has the voting crate's form.
#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VotingDelegationSummary {
    /// None when the output does not decrypt.
    pub memo: Option<String>,
    pub round_name: Option<String>,
    /// Zatoshis.
    pub weight: Option<u64>,
}

/// The summary of [pczt] when it is a voting delegation, else None.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn voting_delegation_summary(pczt: &PcztPackage) -> Option<VotingDelegationSummary> {
    let pczt = pczt::Pczt::parse(&pczt.pczt).ok()?;
    if !crate::frost::sign::is_voting_delegation(&pczt) {
        return None;
    }
    let memo = crate::frost::sign::delegation_memo(&pczt);
    let (round_name, weight) = memo
        .as_deref()
        .and_then(crate::frost::sign::parse_delegation_memo)
        .unzip();
    Some(VotingDelegationSummary {
        memo,
        round_name,
        weight,
    })
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn is_signing_in_progress(c: &Coin) -> Result<bool> {
    let mut connection = c.get_connection().await?;
    crate::frost::sign::is_signing_in_progress(&mut *connection).await
}

/// What the account paying for a running protocol's messages holds, and
/// what one message costs: the page's notice when a message cannot be
/// funded. The signing session's funding account when one is in progress,
/// else the DKG's; None when neither runs.
#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
#[derive(Debug, Clone)]
pub struct FundingShortfall {
    pub account: u32,
    /// The account's balance, in zatoshis.
    pub balance: u64,
    /// What one protocol message costs, in zatoshis: the ZIP 317 fee of a
    /// transaction with the minimum of logical actions. More fragmented
    /// notes cost more.
    pub message_cost: u64,
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn funding_shortfall(c: &Coin) -> Result<Option<FundingShortfall>> {
    use zcash_primitives::transaction::fees::zip317::GRACE_ACTIONS;
    let mut connection = c.get_connection().await?;
    let signing = crate::frost::sign::signing_funding_account(&mut *connection).await?;
    let dkg: Option<u32> =
        sqlx::query_as::<_, (String,)>("SELECT value FROM props WHERE key = 'dkg_account'")
            .fetch_optional(&mut *connection)
            .await?
            .and_then(|(v,)| v.parse().ok());
    let Some(account) = signing.or(dkg) else {
        return Ok(None);
    };
    let balance = crate::db::calculate_balance(&mut *connection, account, None)
        .await?
        .0
        .iter()
        .sum();
    let height = crate::sync::get_db_height(&mut *connection, account)
        .await?
        .height;
    let cost_per_action = crate::pay::fee::resolve_cost_per_action(
        &c.network(),
        &mut connection,
        height.saturating_add(1),
    )
    .await?;
    Ok(Some(FundingShortfall {
        account,
        balance,
        message_cost: cost_per_action * GRACE_ACTIONS as u64,
    }))
}

/// The group account whose signing session is in progress, if any: the
/// session is one per wallet, so a page asks which account it belongs to.
#[cfg_attr(feature = "flutter", frb)]
pub async fn signing_account(c: &Coin) -> Result<Option<u32>> {
    let mut connection = c.get_connection().await?;
    crate::frost::sign::signing_account(&mut *connection).await
}

/// Whether the signing session in progress signs a voting delegation
/// (#1341), which the group signs and nobody broadcasts; false when no
/// session is in progress.
#[cfg_attr(feature = "flutter", frb)]
pub async fn signing_voting_delegation(c: &Coin) -> Result<bool> {
    let mut connection = c.get_connection().await?;
    crate::frost::sign::signing_voting_delegation(&mut *connection).await
}


#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FrostSignParams {
    pub account: u32,
    pub coordinator: u8,
    pub funding_account: u32,
}

#[derive(Clone, Debug)]
pub enum SigningStatus {
    /// Coordinator: broadcasting our mailbox address for this session.
    AnnouncingCoordinator,
    /// Non-coordinator: the coordinator has not announced its address yet.
    WaitingForCoordinator,
    SendingCommitment,
    WaitingForCommitments,
    SendingSigningPackage,
    WaitingForSigningPackage,
    SendingSignatureShare,
    SigningCompleted,
    WaitingForSignatureShares,
    /// A signing message could not be funded yet (previous broadcast's change
    /// not mined). Transient — the next block retries. Info/warning, not error.
    WaitingForFunds,
    /// Our last message is not mined yet; the next one waits for it so the
    /// two never compete for the funding note.
    WaitOwnPublish,
    /// How far a wait on the others has got: [have] of [of] [what] are in.
    /// Sent after the wait status of the pass that stopped there.
    WaitProgress { what: String, have: u8, of: u8 },
    /// The transaction being signed expires in [blocks_left] blocks: the
    /// group has to finish before then, or prepare a new one.
    ExpiringSoon { blocks_left: u32 },
    /// Terminal: the transaction expired before the group finished. The
    /// session is gone; a new transaction has to be prepared and signed.
    Expired,
    PreparingTransaction,
    SendingTransaction,
    TransactionSent(String),
    /// Terminal, on the coordinator: the group signed bundle [bundle_index]
    /// of its voting delegation for [round_id], and the signature is stored
    /// for the round run. When [bundles_left] is not zero, the session of
    /// the next bundle has started; when it is, the run can go on (#1341).
    SignatureReady {
        account: u32,
        round_id: String,
        bundle_index: u32,
        bundles_left: u32,
    },
}

/// What the protocol driver reports: a DKG status or a signing status,
/// depending on which protocol the pass advanced.
#[cfg_attr(feature = "flutter", frb)]
#[derive(Clone, Debug)]
pub enum ProtocolStatus {
    Dkg(DKGStatus),
    Sign(SigningStatus),
    /// A pass failed; the next block retries. Shown as a warning, never
    /// as a stream error, which would end the stream.
    Warning(String),
}

/// The app's handle on the protocol driver: one task that syncs the funding
/// and frost accounts, then advances the DKG or the signing session, on
/// every new block and never twice at once. A protocol page runs it while
/// open and cancels it when closed; the driver resumes where the session
/// left off when started again.
#[cfg_attr(feature = "flutter", frb(opaque))]
pub struct ProtocolDriver {
    driver: Option<Driver>,
}

impl ProtocolDriver {
    #[cfg_attr(feature = "flutter", frb(sync))]
    #[allow(clippy::new_without_default)] // Default would surface in Dart
    pub fn new() -> Self {
        Self { driver: None }
    }

    /// Start driving `c`'s protocol session, streaming statuses to `status`.
    /// Polls the chain tip every 10 s, like the app's block watcher.
    #[cfg(feature = "flutter")]
    pub async fn run(&mut self, status: StreamSink<ProtocolStatus>, c: &Coin) -> Result<()> {
        self.cancel();
        self.driver = Some(Driver::start(c.clone(), Duration::from_secs(10), status));
        Ok(())
    }

    /// Stop after the pass in flight, if any; no further pass runs.
    #[cfg_attr(feature = "flutter", frb(sync))]
    pub fn cancel(&mut self) {
        self.driver.take();
    }

    /// End `c`'s signing session once the step in flight has finished.
    pub async fn cancel_sign(&self, c: &Coin) -> Result<()> {
        cancel_session(self.driver.as_ref(), c, Cancel::Sign).await
    }

    /// End `c`'s DKG once the step in flight has finished.
    pub async fn cancel_dkg(&self, c: &Coin) -> Result<()> {
        cancel_session(self.driver.as_ref(), c, Cancel::Dkg).await
    }
}

/// Through the running driver, so the cancel waits for its pass; with none,
/// no pass can be running and the session is deleted directly.
async fn cancel_session(driver: Option<&Driver>, c: &Coin, kind: Cancel) -> Result<()> {
    match driver {
        Some(driver) => driver.cancel(kind).await,
        None => crate::frost::driver::cancel_session(c, kind).await,
    }
}
