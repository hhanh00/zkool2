//! One DKG pass, without waiting.
//!
//! The shared entry point behind both front ends: `api::frost` exposes it to
//! Flutter and the GraphQL server calls it directly. A pass executes every
//! effect the planner names until it hits a wait or the protocol completes —
//! the same multi-round advance per invocation the sequential orchestrator
//! performed, one precondition-checked effect at a time. The caller syncs
//! first if fresh memo data matters; like [`crate::migrate::step::step_once`],
//! the step itself never synchronizes.

use anyhow::{bail, Context, Result};
use sqlx::SqliteConnection;

use crate::{
    api::frost::DKGStatus,
    Client,
};

use super::{
    exec,
    plan::next_task,
    state::observe,
    task::{DkgTask, TaskKind},
};

/// What one pass did. `executed` ends with the wait/terminal task the pass
/// stopped on — planned but not executed — so a front end can show where
/// things stand without re-observing.
pub struct DkgStepOutcome {
    pub executed: Vec<DkgTask>,
    /// The shared address, once the frost account exists.
    pub shared_address: Option<String>,
    /// A publish could not be funded yet: the note we spent for the previous
    /// round is locked and its change is not mined, so there is nothing to
    /// spend. Transient — the staged `pending_publish` is kept and the caller
    /// retries on the next block. Surfaced as a warning, never an error.
    pub waiting_for_funds: bool,
    /// When the pass stopped waiting on the others: what is awaited, how
    /// many are in, how many are needed.
    pub progress: Option<(String, u8, u8)>,
}

impl DkgStepOutcome {
    /// The statuses this pass stands for, in order: one per executed task
    /// that has a user-facing phase (publishes and waits map to their round,
    /// the three finalize stages share `Finalize`), then the funding warning
    /// and the shared address when the pass produced them.
    pub fn statuses(&self) -> Vec<DKGStatus> {
        let mut out: Vec<DKGStatus> = self
            .executed
            .iter()
            .filter_map(|task| match task {
                DkgTask::PublishRound { round: 0 } => Some(DKGStatus::PublishRound0Pkg),
                DkgTask::PublishRound { round: 1 } => Some(DKGStatus::PublishRound1Pkg),
                DkgTask::PublishRound { round: 2 } => Some(DKGStatus::PublishRound2Pkg),
                DkgTask::WaitRound { round: 0 } => Some(DKGStatus::WaitRound0Pkg),
                DkgTask::WaitRound { round: 1 } => Some(DKGStatus::WaitRound1Pkg),
                DkgTask::WaitRound { round: 2 } => Some(DKGStatus::WaitRound2Pkg),
                DkgTask::WaitOwnPublish => Some(DKGStatus::WaitOwnPublish),
                DkgTask::FinalizeKey | DkgTask::CreateFrostAccount | DkgTask::CompleteFinalize => {
                    Some(DKGStatus::Finalize)
                }
                DkgTask::VersionMismatch { peer, ours, theirs } => {
                    Some(DKGStatus::VersionMismatch {
                        peer: *peer,
                        ours: *ours,
                        theirs: *theirs,
                    })
                }
                _ => None,
            })
            .collect();
        if let Some((what, have, of)) = &self.progress {
            out.push(DKGStatus::WaitProgress {
                what: what.clone(),
                have: *have,
                of: *of,
            });
        }
        if self.waiting_for_funds {
            out.push(DKGStatus::WaitingForFunds);
        }
        if let Some(address) = &self.shared_address {
            out.push(DKGStatus::SharedAddress(address.clone()));
        }
        out
    }
}

/// Run one pass for `account`.
///
/// The handle names the wallet; the account is explicit, so a caller holding
/// a process-wide coin — the GraphQL server does — steps the account it was
/// asked about.
pub async fn dkg_step(
    network: &crate::net::rpc_upgrades::RuntimeNetwork,
    connection: &mut SqliteConnection,
    client: &mut Client,
    height: u32,
    account: u32,
    stopping: &(dyn Fn() -> bool + Send + Sync),
) -> Result<DkgStepOutcome> {
    let mut executed = Vec::new();
    let mut shared_address = None;

    // Effects per pass are bounded (three publishes plus three finalize
    // stages); the cap turns a would-be hot loop into an error.
    for _ in 0..16 {
        let state = observe(network.base(), connection, account).await?;
        let task = next_task(&state);

        // Our own unmined message is resent while it is waited on, and
        // given up past its expiry, in which case the pass replans.
        if task == DkgTask::WaitOwnPublish
            && exec::own_publish(connection, client, account, height).await?
        {
            tracing::info!("DKG: the last message expired unmined; replanning");
            continue;
        }

        if !matches!(task.kind(), TaskKind::Effect) {
            let progress = match task {
                DkgTask::WaitRound { round } => Some((
                    match round {
                        0 => "Participant keys".to_string(),
                        r => format!("Round {r} packages"),
                    },
                    state.rounds[round as usize].others,
                    state.params.n.saturating_sub(1),
                )),
                _ => None,
            };
            executed.push(task);
            return Ok(DkgStepOutcome {
                executed,
                shared_address,
                waiting_for_funds: false,
                progress,
            });
        }

        // Re-validate before touching anything. The snapshot the task was
        // planned from is an observe old: a sync or a peer's package landing
        // meanwhile may have moved the protocol underneath it. A stale task
        // is re-planned, never executed.
        let fresh = observe(network.base(), connection, account).await?;
        if !task.is_satisfied_by(&fresh) {
            tracing::info!("DKG task {task:?} no longer applies; replanning");
            continue;
        }
        // A cancel is waiting for this pass: it ends here, with what it did.
        if stopping() {
            tracing::info!("DKG: cancelled; stopping before {task:?}");
            return Ok(DkgStepOutcome {
                executed,
                shared_address,
                waiting_for_funds: false,
                progress: None,
            });
        }

        match task {
            DkgTask::EnsureAccounts => {
                exec::ensure_accounts(network.base(), connection, account, &fresh.params).await?;
            }
            DkgTask::PublishRound { round } => {
                match exec::publish_round(network, height, connection, client, account, round, &fresh)
                .await
                {
                    Ok(()) => {}
                    // No spendable note yet: the previous round's change is not
                    // mined. `stage()` already committed the secret and the
                    // pending bytes, so bail out of the pass as a wait — the
                    // caller retries on the next block and the resend goes
                    // through once the change confirms.
                    Err(e) if crate::pay::plan::is_no_feasible_selection(&e) => {
                        tracing::warn!(
                            "DKG round {round} publish deferred: no spendable note yet; \
                             will retry on the next block"
                        );
                        return Ok(DkgStepOutcome {
                            executed,
                            shared_address,
                            waiting_for_funds: true,
                        progress: None,
                        });
                    }
                    Err(e) => return Err(e),
                }
            }
            DkgTask::FinalizeKey => {
                exec::finalize_key(connection, account, &fresh).await?;
            }
            DkgTask::CreateFrostAccount => {
                let broadcast = fresh.broadcast.context("broadcast account missing")?;
                shared_address = Some(
                    exec::create_frost_account(network.base(), connection, account, broadcast, height)
                        .await?,
                );
            }
            DkgTask::CompleteFinalize => {
                let frost_account = fresh.frost_account.context("frost account missing")?;
                exec::complete_finalize(
                    connection,
                    account,
                    frost_account,
                    fresh.mailbox,
                    fresh.broadcast,
                )
                .await?;
                // The rekey moved the protocol rows and the cleanup deleted
                // the props, so this is the pass's last act: report the shared
                // address from the frost account's stored group key.
                if shared_address.is_none() {
                    shared_address =
                        Some(exec::shared_address(network.base(), connection, frost_account).await?);
                }
                executed.push(task);
                return Ok(DkgStepOutcome {
                    executed,
                    shared_address,
                    waiting_for_funds: false,
                progress: None,
                });
            }
            DkgTask::WaitAddresses
            | DkgTask::WaitRound { .. }
            | DkgTask::WaitOwnPublish
            | DkgTask::VersionMismatch { .. }
            | DkgTask::Done => {
                unreachable!("non-effect task handled above")
            }
        }
        executed.push(task);
    }
    bail!("DKG pass executed too many effects without reaching a wait; aborting")
}
