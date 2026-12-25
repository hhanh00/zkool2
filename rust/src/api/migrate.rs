#[cfg(feature = "flutter")]
use anyhow::Result;
#[cfg(feature = "flutter")]
use crate::with_context;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

#[cfg(feature = "flutter")]
use crate::api::coin::Coin;
#[cfg(feature = "flutter")]
use crate::frb_generated::StreamSink;
#[cfg(feature = "flutter")]
use crate::migrate::{
    plan::next_task, state::MigrationState, task::MigrationTask, task::Pacing, task::TaskKind,
    PoolPair,
};

/// Current migration status — streamed to Flutter by run_migration().
#[cfg_attr(feature = "flutter", frb)]
#[derive(Clone, Debug)]
pub struct MigrationStatus {
    /// The pools the run moves notes out of and into (1 Sapling, 2 Orchard,
    /// 3 Ironwood); equal for a split-only run.
    pub source_pool: u8,
    pub destination_pool: u8,
    /// "splitting" | "migrating" | "confirming" | "complete" | "unavailable".
    pub phase: String,
    pub split_fees: u64,
    pub migrate_fees: u64,
    pub total_fees: u64,
    pub sd_notes_count: u32,
    pub non_sd_notes_count: u32,
    pub destination_sd_count: u32,
    // Deprecated, kept for FRB generated-code compat.
    pub progress: f64,
    pub next_action: String,
    /// Why the pool pair cannot run; set exactly when the phase is
    /// "unavailable", which ends the run.
    pub unavailable_reason: Option<String>,
    pub work_summary: String,
    /// What the rest of the run is expected to do and cost.
    pub remaining: MigrationEstimate,
}

/// A run's expected splits and hops, their fees in zatoshis, what reaches the
/// destination and what stays in the source too small to split: the planner
/// simulating the run from the wallet as it is, without building anything.
#[cfg_attr(feature = "flutter", frb)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MigrationEstimate {
    pub splits: u32,
    pub split_fees: u64,
    pub hops: u32,
    pub hop_fees: u64,
    pub moved: u64,
    pub left_behind: u64,
}

impl From<crate::migrate::plan::Estimate> for MigrationEstimate {
    fn from(e: crate::migrate::plan::Estimate) -> Self {
        Self {
            splits: e.splits,
            split_fees: e.split_fees,
            hops: e.hops,
            hop_fees: e.hop_fees,
            moved: e.moved,
            left_behind: e.left_behind,
        }
    }
}

/// What migrating `account`'s notes from pool `source` to pool
/// `destination` is expected to do and cost, from the wallet as it is now.
/// An unavailable pair estimates nothing.
#[cfg(feature = "flutter")]
#[frb]
pub async fn estimate_migration(
    account: u32,
    source: u8,
    destination: u8,
    c: &Coin,
) -> Result<MigrationEstimate> {
    with_context("Cannot estimate the migration", async {
        let state = observe_state(
            c,
            account,
            PoolPair::new(source, destination),
            crate::migrate::ANCHOR_BUCKET_SIZE,
        )
        .await?;
        Ok(crate::migrate::plan::estimate(&state).into())
    })
    .await
}

/// Why the migration cannot move notes from pool `source` to pool
/// `destination` (1 Sapling, 2 Orchard, 3 Ironwood) while Ironwood is or is
/// not active, and Sapling is or is not closed to other pools' funds, or
/// `None` if it can. The rule the run itself applies every
/// cycle, so the page offers exactly the pairs that will run.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn migration_pair_unavailable(
    source: u8,
    destination: u8,
    ironwood_active: bool,
    sapling_closed: bool,
) -> Option<String> {
    crate::migrate::PoolPair::new(source, destination).unavailable(ironwood_active, sapling_closed)
}

#[cfg_attr(feature = "flutter", frb(opaque))]
pub struct NoteMigration {
    cancellation_token: CancellationToken,
    block_height_tx: watch::Sender<Option<u32>>,
}

impl NoteMigration {
    #[cfg_attr(feature = "flutter", frb(sync))]
    pub fn new() -> Self {
        let (block_height_tx, _) = watch::channel(None);
        Self {
            cancellation_token: CancellationToken::new(),
            block_height_tx,
        }
    }

    /// Move `account`'s notes from pool `source` to pool `destination`
    /// (1 Sapling, 2 Orchard, 3 Ironwood), or split `source` when the two
    /// are equal.
    #[cfg(feature = "flutter")]
    pub async fn run(
        &self,
        sink: StreamSink<MigrationStatus>,
        account: u32,
        c: &Coin,
        source: u8,
        destination: u8,
        mean_delay_ms: u64,
    ) -> Result<()> {
        with_context("Cannot run the migration", async {
            run_migration(
                sink,
                account,
                c,
                PoolPair::new(source, destination),
                mean_delay_ms,
                self.cancellation_token.clone(),
                self.block_height_tx.clone(),
            )
            .await
        })
        .await
    }

    pub fn cancel(&self) {
        self.cancellation_token.cancel();
    }

    /// Supplies a height observed by the shared Dart block-height service.
    #[cfg_attr(feature = "flutter", frb(sync))]
    pub fn update_height(&self, height: u32) {
        self.block_height_tx.send_replace(Some(height));
    }
}

/// Run migration to completion, streaming MigrationStatus to Flutter.
///
/// The loop is deliberately thin: observe the wallet, ask `next_task` what to
/// do, re-check that the answer still holds, execute it. Every decision lives
/// in `crate::migrate::plan`, so what the user is shown and what actually
/// happens are derived from one function and cannot drift apart.
///
/// `mean_delay_ms` controls the mean wait time (in milliseconds) of the
/// exponential random delay that paces every cycle. Hops additionally wait
/// for the next anchor bucket boundary before syncing, preparing, and
/// broadcasting.
///
/// Whether `pair` may run is the planner's call, made every cycle: a pair
/// that is unavailable from the start, or becomes so when an upgrade
/// activates, ends the run with an "unavailable" status naming the reason.
#[cfg(feature = "flutter")]
async fn run_migration(
    sink: StreamSink<MigrationStatus>,
    account: u32,
    c: &Coin,
    pair: PoolPair,
    mean_delay_ms: u64,
    cancellation_token: CancellationToken,
    block_height_tx: watch::Sender<Option<u32>>,
) -> Result<()> {
    let mut client = c.client().await?;

    let mut acc_split = 0u64;
    let mut acc_migrate = 0u64;
    // While the run waits for its own broadcast, its outputs are not notes
    // yet and the wallet looks emptier than it is: the estimate made before
    // the broadcast stands until they are.
    let mut remaining = MigrationEstimate::default();
    let mut pacing = Pacing::default();
    let anchor_bucket_size = crate::migrate::migration_anchor_bucket_size(mean_delay_ms);
    tracing::info!(
        "Migration {} → {}: anchor interval {} blocks for mean delay {}ms",
        crate::migrate::pool_name(pair.source),
        crate::migrate::pool_name(pair.destination),
        anchor_bucket_size,
        mean_delay_ms,
    );

    loop {
        // Draw this cycle's delay before planning. The value is an input to
        // the decision, never something the decision computes: a durable
        // engine replays control flow, and a re-rolled random number would
        // replay differently.
        pacing.sampled_delay_ms = sample_delay(mean_delay_ms);

        let state = observe_state(c, account, pair, anchor_bucket_size).await?;
        let task = next_task(&state, &pacing);
        if !matches!(task, MigrationTask::WaitConfirmation) {
            remaining = crate::migrate::plan::estimate(&state).into();
        }
        let status = status_from(&state, &task, acc_split, acc_migrate, remaining);
        sink.add(status.clone()).ok();

        if matches!(task.kind(), TaskKind::Terminal) {
            break;
        }

        // Re-validate before spending anything. The snapshot the task was
        // planned from is a round-trip old, and a concurrent sync or an
        // earlier broadcast may have moved the notes underneath it — so an
        // effect is checked against state read immediately before it runs.
        // A stale task is re-planned, never executed.
        if matches!(task.kind(), TaskKind::Effect) {
            let fresh = observe_state(c, account, pair, anchor_bucket_size).await?;
            if !task.is_satisfied_by(&fresh) {
                tracing::info!("Migration task {:?} no longer applies; replanning", task);
                // Pace the retry, so a task that stays stale cannot spin.
                pacing.restart();
                continue;
            }
        }

        let cancelled = tokio::select! {
            biased;
            _ = cancellation_token.cancelled() => {
                tracing::info!("Note migration cancelled");
                true
            }
            result = execute(c, account, pair, &task, &block_height_tx) => {
                match result? {
                    Executed::Delayed => pacing.delay_served = true,
                    // A block went by; the cycle's delay is still owed, so a
                    // confirmed split is not followed by an immediate hop.
                    Executed::Waited => {}
                    Executed::Split { fee } => {
                        acc_split += fee;
                        pacing.after_effect(client.latest_height().await?, task.spends());
                    }
                    Executed::Migrated { fee } => {
                        acc_migrate += fee;
                        pacing.after_effect(client.latest_height().await?, task.spends());
                    }
                }
                false
            }
        };
        if cancelled {
            break;
        }
    }

    Ok(())
}

/// What running a task changed, so the driver can advance its pacing.
#[cfg(feature = "flutter")]
enum Executed {
    /// The cycle's pacing delay elapsed.
    Delayed,
    /// A block went by.
    Waited,
    Split {
        fee: u64,
    },
    Migrated {
        fee: u64,
    },
}

/// Carry out one task. Everything that touches the wallet or the chain lives
/// in `crate::migrate::exec`; what remains here is waiting — on the clock, or
/// on the block heights Dart supplies, syncing the account as they come —
/// which decides nothing.
#[cfg(feature = "flutter")]
async fn execute(
    c: &Coin,
    account: u32,
    pair: PoolPair,
    task: &MigrationTask,
    block_height_tx: &watch::Sender<Option<u32>>,
) -> Result<Executed> {
    Ok(match task {
        MigrationTask::WaitDelay { ms } => {
            tracing::info!("Migration delay: {}ms", ms);
            tokio::time::sleep(std::time::Duration::from_millis(*ms)).await;
            Executed::Delayed
        }
        // The run syncs its own account on each block it waits through, so
        // its pace does not hang on the autosync interval. The next cycle
        // re-plans from where the sync took the checkpoint.
        MigrationTask::WaitConfirmation => {
            block_height_tx.send_replace(None);
            let tip = wait_for_next_height(&mut block_height_tx.subscribe()).await?;
            sync_account(c, account, tip).await?;
            Executed::Waited
        }
        // A hop is built on an anchor bucket boundary: the sync stops there,
        // not at the tip, once the chain has reached it.
        MigrationTask::WaitBoundary { target } => {
            block_height_tx.send_replace(None);
            let tip = wait_for_next_height(&mut block_height_tx.subscribe()).await?;
            if tip >= *target {
                sync_account(c, account, *target).await?;
            }
            Executed::Waited
        }
        MigrationTask::Split { inputs, outputs } => Executed::Split {
            fee: crate::migrate::exec::split(c, account, pair.source, inputs, outputs).await?,
        },
        MigrationTask::Migrate {
            note,
            amount,
            anchor,
        } => Executed::Migrated {
            fee: crate::migrate::exec::migrate(c, account, pair, *note, *amount, *anchor).await?,
        },
        MigrationTask::Done | MigrationTask::Unavailable { .. } => Executed::Waited,
    })
}

/// Exponentially distributed delay, capped at four times the mean. Drawn once
/// per cycle; the caller logs it if and when it is actually served.
#[cfg(feature = "flutter")]
fn sample_delay(mean_delay_ms: u64) -> u64 {
    use rand::rngs::SysRng;
    use rand_core::Rng;
    use rand_core::UnwrapErr;

    let mean = mean_delay_ms as f64;
    let u = (UnwrapErr(SysRng).next_u32() as f64 + 1.0) / (u32::MAX as f64 + 2.0);
    ((-mean * u.ln()) as u64).min(mean_delay_ms * 4)
}

#[cfg(feature = "flutter")]
async fn observe_state(
    c: &Coin,
    account: u32,
    pair: PoolPair,
    anchor_bucket_size: u32,
) -> Result<MigrationState> {
    let network = c.network();
    let mut connection = c.get_connection().await?;
    let mut client = c.client().await?;
    crate::migrate::state::observe(
        &network,
        &mut connection,
        &mut client,
        account,
        pair,
        anchor_bucket_size,
    )
    .await
}

/// Build the UI status from the same snapshot and task the runner is acting
/// on, so the phase shown can never claim work that will not be attempted.
#[cfg(feature = "flutter")]
fn status_from(
    state: &MigrationState,
    task: &MigrationTask,
    acc_split: u64,
    acc_migrate: u64,
    remaining: MigrationEstimate,
) -> MigrationStatus {
    // Waiting for the run's own broadcast to be mined: whatever the wallet
    // looks like meanwhile, the migration is not complete.
    let phase = if matches!(task, MigrationTask::WaitConfirmation) {
        "confirming"
    } else {
        crate::migrate::plan::phase(state)
    };
    let sd_count = state.source_sd.len() as u32;
    let destination_sd = state.destination_sd_count;
    // Non-SD notes only count as outstanding work while a split is actually
    // available; below the threshold they are dust the migration leaves alone.
    let non_sd_count = if phase == "splitting" {
        state.source_non_sd.len() as u32
    } else {
        0
    };
    let total_sd = sd_count + destination_sd;

    let progress = match phase {
        "splitting" if sd_count + non_sd_count > 0 => {
            sd_count as f64 / (sd_count + non_sd_count) as f64
        }
        "migrating" if total_sd > 0 => destination_sd as f64 / total_sd as f64,
        _ => 1.0,
    };

    let next_action = match task {
        MigrationTask::WaitDelay { ms } => format!("Waiting {}s...", ms / 1000),
        MigrationTask::WaitBoundary { target } => format!("Waiting for anchor block {}...", target),
        MigrationTask::WaitConfirmation => "Waiting for confirmation...".into(),
        MigrationTask::Split { .. } | MigrationTask::Migrate { .. } => {
            "Preparing migration transaction...".into()
        }
        MigrationTask::Done | MigrationTask::Unavailable { .. } => String::new(),
    };
    let unavailable_reason = match task {
        MigrationTask::Unavailable { reason } => Some(reason.clone()),
        _ => None,
    };

    MigrationStatus {
        source_pool: state.pair.source,
        destination_pool: state.pair.destination,
        phase: phase.to_string(),
        split_fees: acc_split,
        migrate_fees: acc_migrate,
        total_fees: acc_split + acc_migrate,
        sd_notes_count: sd_count,
        non_sd_notes_count: non_sd_count,
        destination_sd_count: destination_sd,
        progress,
        next_action,
        unavailable_reason,
        work_summary: format!("SD: {}, non-SD: {}", sd_count, non_sd_count),
        remaining,
    }
}

/// Block until the block-height service reports another height.
///
/// No protocol logic lives here: which boundary the migration needs, and
/// whether the wallet has reached one, are decided by `crate::migrate::plan`.
/// This waits for the next height Dart supplies — the same stream that drives
/// autosync — and returns it, for the caller to sync to before re-planning.
#[cfg(feature = "flutter")]
async fn wait_for_next_height(block_heights: &mut watch::Receiver<Option<u32>>) -> Result<u32> {
    loop {
        block_heights.changed().await?;
        if let Some(tip) = *block_heights.borrow_and_update() {
            tracing::info!("Migration observed height {}", tip);
            return Ok(tip);
        }
    }
}

/// Sync `account` up to `height` through the wallet's sync driver, as the
/// FROST protocol driver syncs before each pass. The driver queues it after
/// any sync in flight, so it is never skipped, and it is not held across
/// the run's broadcast, whose note lock goes through the same driver.
#[cfg(feature = "flutter")]
async fn sync_account(c: &Coin, account: u32, height: u32) -> Result<()> {
    // Progress is not shown: a dropped receiver loses it.
    let (progress, _) = tokio::sync::mpsc::channel(1);
    let request = crate::sync::driver::SyncRequest {
        accounts: vec![account],
        current_height: height,
        // As the app's own syncs keep them.
        checkpoint_age: 500_000,
        skip_details: false,
        public_lookup: false,
    };
    let outcome = c.driver()?.sync(c, request, progress).await?;
    tracing::info!("Migration synced account {account} to {height}: {outcome:?}");
    Ok(())
}
