use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use juniper::{FieldError, FieldResult, GraphQLInputObject, GraphQLObject};
use tokio::sync::Mutex;

use crate::api::coin::Coin;
use crate::api::frost::{ProtocolStatus, SigningStatus};
use crate::api::voting::{Decision, VotingRoundListItem};
use crate::api::voting_drive::{VotingDrive, VotingDriveStatus};
use crate::graphql::{check_auth, Context};
use crate::Sink;

#[derive(Clone, GraphQLObject)]
pub struct VotingProposal {
    pub proposal_id: i32,
    pub title: String,
    pub options: Vec<String>,
}

#[derive(Clone, GraphQLObject)]
pub struct VotingRound {
    pub round_id: String,
    pub title: String,
    pub status: String,
    pub snapshot_height: i32,
    pub bundle_count: i32,
    pub action: String,
    pub proposals: Vec<VotingProposal>,
}

#[derive(GraphQLInputObject)]
pub struct VotingSelectionInput {
    pub proposal_id: i32,
    /// Zero-based option index. Omit it to explicitly skip the proposal.
    pub choice: Option<i32>,
}

#[derive(GraphQLObject)]
pub struct VotingSubmissionStatus {
    pub round_id: String,
    /// idle, casting, confirming_shares or stopped.
    pub phase: String,
    pub running: bool,
    pub dispatches: String,
    pub completed_proposals: i32,
    pub total_proposals: i32,
    pub remaining_obligations: i32,
    pub shares_confirmed: i32,
    pub shares_total: i32,
    pub quiescence: Option<String>,
    pub failures: Vec<String>,
}

/// One delegation bundle of a FROST group's vote and its signing request
/// (#1341).
#[derive(GraphQLObject)]
pub struct VotingDelegationBundle {
    pub bundle_index: i32,
    /// Delegated weight in zatoshis.
    pub weight: String,
    /// pending, signing or signed.
    pub signing_state: String,
    /// The packed PCZT (hex) every member passes to `frostSign`; null for a
    /// bundle signed before the request was kept.
    pub pczt: Option<String>,
}

fn graphql_int(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

impl TryFrom<VotingRoundListItem> for VotingRound {
    type Error = FieldError;

    fn try_from(round: VotingRoundListItem) -> Result<Self, Self::Error> {
        Ok(Self {
            round_id: round.round_id,
            title: round.title,
            status: round.status,
            snapshot_height: i32::try_from(round.snapshot_height).map_err(|_| {
                FieldError::new(
                    "Voting round snapshot height is out of range",
                    juniper::Value::Null,
                )
            })?,
            bundle_count: graphql_int(round.bundle_count),
            action: round.action,
            proposals: round
                .proposals
                .into_iter()
                .map(|proposal| VotingProposal {
                    proposal_id: graphql_int(proposal.proposal_id),
                    title: proposal.title,
                    options: proposal.options,
                })
                .collect(),
        })
    }
}

impl From<VotingDriveStatus> for VotingSubmissionStatus {
    fn from(status: VotingDriveStatus) -> Self {
        Self {
            round_id: status.round_id,
            phase: status.phase,
            running: status.running,
            dispatches: status.dispatches.to_string(),
            completed_proposals: graphql_int(status.completed_proposals),
            total_proposals: graphql_int(status.total_proposals),
            remaining_obligations: graphql_int(status.remaining_obligations),
            shares_confirmed: graphql_int(status.shares_confirmed),
            shares_total: graphql_int(status.shares_total),
            quiescence: status.quiescence,
            failures: status.failures,
        }
    }
}

fn authorized_account(id_account: i32, context: &Context, write: bool) -> FieldResult<u32> {
    check_auth(context, id_account, write)?;
    u32::try_from(id_account)
        .map_err(|_| FieldError::new("Account id must be non-negative", juniper::Value::Null))
}
pub async fn rounds(id_account: i32, context: &Context) -> FieldResult<Vec<VotingRound>> {
    let account = authorized_account(id_account, context, false)?;
    crate::api::voting::voting_round_list(account, &context.coin)
        .await?
        .into_iter()
        .map(TryInto::try_into)
        .collect()
}

pub async fn round(
    id_account: i32,
    round_id: String,
    context: &Context,
) -> FieldResult<VotingRound> {
    let account = authorized_account(id_account, context, false)?;
    crate::api::voting::voting_round_list(account, &context.coin)
        .await?
        .into_iter()
        .find(|round| round.round_id == round_id)
        .ok_or_else(|| FieldError::new("Unknown voting round", juniper::Value::Null))?
        .try_into()
}

pub async fn submission_status(
    id_account: i32,
    round_id: String,
    context: &Context,
) -> FieldResult<VotingSubmissionStatus> {
    let account = authorized_account(id_account, context, false)?;
    let live = context
        .voting_drives
        .lock()
        .await
        .get(&(round_id.clone(), account))
        .and_then(VotingDrive::status);
    let status = match live {
        Some(status) => status,
        None => {
            crate::api::voting_drive::voting_drive_status(&round_id, account, &context.coin).await?
        }
    };
    Ok(status.into())
}

/// Drops the runs that have stopped. A stopped run keeps its last snapshot
/// until the next submission so a status poll can still read how it ended;
/// after that the sidecar answers for it (see `voting_drive_status`).
fn evict_stopped(drives: &mut HashMap<(String, u32), VotingDrive>) {
    drives.retain(|_, drive| drive.is_running());
}

pub async fn submit_vote(
    id_account: i32,
    round_id: String,
    selections: Vec<VotingSelectionInput>,
    context: &Context,
) -> FieldResult<VotingSubmissionStatus> {
    let account = authorized_account(id_account, context, true)?;
    let coin = &context.coin;
    if selections.is_empty() {
        return Err("At least one voting selection is required".into());
    }

    // Resolve the authenticated roster rather than trusting caller-provided
    // option counts. This also supplies the display name used by the driver.
    let round = crate::api::voting::voting_round_list(account, coin)
        .await?
        .into_iter()
        .find(|round| round.round_id == round_id)
        .ok_or_else(|| FieldError::new("Unknown voting round", juniper::Value::Null))?;

    let mut seen = HashSet::new();
    let mut validated = Vec::with_capacity(selections.len());
    for selection in selections {
        let proposal_id =
            u32::try_from(selection.proposal_id).map_err(|_| "Proposal id must be non-negative")?;
        if !seen.insert(proposal_id) {
            return Err(format!("Duplicate proposal id {proposal_id}").into());
        }
        let proposal = round
            .proposals
            .iter()
            .find(|proposal| proposal.proposal_id == proposal_id)
            .ok_or_else(|| format!("Proposal {proposal_id} does not belong to this round"))?;
        let num_options =
            u32::try_from(proposal.options.len()).map_err(|_| "Proposal has too many options")?;
        let decision = match selection.choice {
            Some(choice) => {
                let choice =
                    u32::try_from(choice).map_err(|_| "Voting choice must be non-negative")?;
                if choice >= num_options {
                    return Err(format!(
                        "Choice {choice} is out of range for proposal {proposal_id}"
                    )
                    .into());
                }
                Decision::Choice { choice }
            }
            None => Decision::Skipped,
        };
        validated.push((proposal_id, decision, num_options));
    }
    for (proposal_id, decision, num_options) in validated {
        crate::api::voting::voting_save_selection(
            &round.round_id,
            proposal_id,
            decision,
            num_options,
            account,
            coin,
        )
        .await?;
    }

    // Bundle preparation is the explicit durable setup phase. The run
    // itself casts the votes, then confirms the helper shares until the
    // round is settled, and its progress is polled through
    // votingSubmissionStatus. The shares and their confirmations live in the
    // sidecar, so a server restart loses nothing: the next submission simply
    // resumes where the run left off. A round whose run is still live keeps
    // it.
    crate::api::voting_drive::voting_prepare_round(
        &round.round_id,
        &coin.url,
        &round.title,
        account,
        coin,
    )
    .await?;
    {
        let mut drives = context.voting_drives.lock().await;
        evict_stopped(&mut drives);
        let drive = drives
            .entry((round.round_id.clone(), account))
            .or_insert_with(VotingDrive::new);
        if !drive.is_running() {
            drive
                .start(&round.round_id, &coin.url, &round.title, account, coin)
                .await?;
        }
    }

    submission_status(id_account, round.round_id, context).await
}

/// The coordinator's delegation bundles for the round, as last prepared.
pub async fn delegation_requests(
    id_account: i32,
    round_id: String,
    context: &Context,
) -> FieldResult<Vec<VotingDelegationBundle>> {
    use crate::voting::group::BundleSigningState;
    let account = authorized_account(id_account, context, false)?;
    let mut connection = context.coin.get_connection().await?;
    crate::voting::group::bundle_requests(&mut connection, account, &round_id)
        .await?
        .into_iter()
        .map(|(bundle, package)| {
            Ok(VotingDelegationBundle {
                bundle_index: graphql_int(bundle.bundle_index),
                weight: bundle.weight.to_string(),
                signing_state: match bundle.signing_state {
                    BundleSigningState::Pending => "pending",
                    BundleSigningState::Signing => "signing",
                    BundleSigningState::Signed => "signed",
                }
                .to_owned(),
                pczt: package
                    .map(|package| {
                        bincode::encode_to_vec(&package, crate::api::pay::pczt_config())
                            .map(hex::encode)
                    })
                    .transpose()?,
            })
        })
        .collect()
}

/// Builds the delegation a FROST group signs for the round, one request per
/// bundle not yet signed, and returns every bundle of the round.
pub async fn prepare_delegation(
    id_account: i32,
    round_id: String,
    context: &Context,
) -> FieldResult<Vec<VotingDelegationBundle>> {
    let account = authorized_account(id_account, context, true)?;
    let coin = &context.coin;
    let round = crate::api::voting::voting_round_list(account, coin)
        .await?
        .into_iter()
        .find(|round| round.round_id == round_id)
        .ok_or_else(|| FieldError::new("Unknown voting round", juniper::Value::Null))?;
    crate::api::voting_drive::voting_delegation_requests(
        &round.round_id,
        &coin.url,
        &round.title,
        account,
        coin,
    )
    .await?;
    delegation_requests(id_account, round.round_id, context).await
}

/// Starts the FROST signing of the group's delegation for the round, with
/// this wallet coordinating; returns the bundle whose session started, or
/// null when every bundle is signed.
pub async fn sign_delegation(
    id_account: i32,
    round_id: String,
    message_account: i32,
    context: &Context,
) -> FieldResult<Option<i32>> {
    crate::graphql::frost::require_frost(context.frost_enabled)?;
    let account = authorized_account(id_account, context, true)?;
    let funding_account = u32::try_from(message_account)
        .map_err(|_| crate::graphql::invalid_integer("message_account"))?;
    let started = crate::api::voting_drive::voting_sign_delegation(
        &round_id,
        funding_account,
        account,
        &context.coin,
    )
    .await?;
    Ok(started.map(graphql_int))
}

/// Resumes a FROST group's round run once the group has signed the last
/// bundle of its delegation (#1341): the run stopped for the signatures,
/// and nothing else would start it again on a server.
#[derive(Clone)]
pub struct ResumeOnSignature {
    pub coin: Coin,
    pub drives: Arc<Mutex<HashMap<(String, u32), VotingDrive>>>,
}

impl Sink<ProtocolStatus> for ResumeOnSignature {
    async fn send(&self, value: ProtocolStatus) {
        if let ProtocolStatus::Sign(SigningStatus::SignatureReady {
            account,
            round_id,
            bundles_left: 0,
            ..
        }) = value
        {
            let this = self.clone();
            tokio::spawn(async move {
                if let Err(error) = this.resume(account, &round_id).await {
                    tracing::warn!("resuming the round run of {round_id}: {error:#}");
                }
            });
        }
    }

    async fn send_error(&self, _error: anyhow::Error) {}
}

impl ResumeOnSignature {
    async fn resume(&self, account: u32, round_id: &str) -> anyhow::Result<()> {
        let round = crate::api::voting::voting_round_list(account, &self.coin)
            .await?
            .into_iter()
            .find(|round| round.round_id == round_id)
            .ok_or_else(|| anyhow::anyhow!("round {round_id} is not active"))?;
        let mut drives = self.drives.lock().await;
        evict_stopped(&mut drives);
        let drive = drives
            .entry((round.round_id.clone(), account))
            .or_insert_with(VotingDrive::new);
        if !drive.is_running() {
            drive
                .start(
                    &round.round_id,
                    &self.coin.url,
                    &round.title,
                    account,
                    &self.coin,
                )
                .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::evict_stopped;
    use crate::api::voting_drive::VotingDrive;
    use std::collections::HashMap;

    #[test]
    fn a_run_that_never_started_is_evicted() {
        let mut drives = HashMap::new();
        drives.insert(("round-a".to_owned(), 1), VotingDrive::new());
        drives.insert(("round-b".to_owned(), 2), VotingDrive::new());
        evict_stopped(&mut drives);
        assert!(drives.is_empty());
    }
}
