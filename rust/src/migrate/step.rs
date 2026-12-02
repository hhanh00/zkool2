//! One migration step, without waiting.
//!
//! The shared entry point behind both front ends: `api::migrate` exposes it to
//! Flutter and the GraphQL server calls it directly. Neither the pacing delay
//! nor the boundary wait belongs here — a caller polls this and does its own
//! waiting between calls, which is what makes it safe to drive from a timer.

use anyhow::Result;

use crate::api::coin::Coin;

use super::{
    exec,
    plan::next_task,
    task::{MigrationTask, Pacing},
    PoolPair,
};

/// What one step did.
pub enum StepOutcome {
    Split {
        fee: u64,
    },
    Migrated {
        fee: u64,
    },
    /// Nothing left to migrate.
    Complete,
    /// The pool pair cannot run at the current tip.
    Unavailable {
        reason: String,
    },
    /// The next action is a wait, which a single step does not perform.
    NothingToDo,
}

/// Run one step for `account`, moving notes from `pair.source` to
/// `pair.destination`.
///
/// The handle names the wallet; the account is explicit, so a caller holding
/// a process-wide coin — the GraphQL server does — steps the account it was
/// asked about.
///
/// Migration does not synchronize; this plans against the checkpoint the
/// wallet already has, so the caller syncs first if it wants a current one.
pub async fn step_once(c: &Coin, account: u32, pair: PoolPair) -> Result<StepOutcome> {
    let mut connection = c.get_connection().await?;
    let mut client = c.client().await?;
    let state = super::state::observe(
        &c.network(),
        &mut connection,
        &mut client,
        account,
        pair,
        super::ANCHOR_BUCKET_SIZE,
    )
    .await?;
    drop(connection);

    // One step does one substantive thing: no pacing delay to serve.
    let pacing = Pacing {
        delay_served: true,
        ..Pacing::default()
    };

    Ok(match next_task(&state, &pacing) {
        MigrationTask::Done => StepOutcome::Complete,
        MigrationTask::Unavailable { reason } => StepOutcome::Unavailable { reason },
        MigrationTask::Split { inputs, outputs } => StepOutcome::Split {
            fee: exec::split(c, account, pair.source, &inputs, &outputs).await?,
        },
        MigrationTask::Migrate {
            note,
            amount,
            anchor,
        } => StepOutcome::Migrated {
            fee: exec::migrate(c, account, pair, note, amount, anchor).await?,
        },
        // Waiting is the caller's business, not a single step's.
        MigrationTask::WaitDelay { .. }
        | MigrationTask::WaitBoundary { .. }
        | MigrationTask::WaitConfirmation => StepOutcome::NothingToDo,
    })
}
