//! A snapshot of everything the migration needs in order to decide what to do.
//!
//! `observe` is the migration's single reader of wallet state. Prior to this,
//! the executing path and the status path each ran their own note query with
//! their own filters, and could therefore disagree about what work remained —
//! which is how a wallet ended up looping forever on a split it was never
//! going to build. One query, one snapshot, one set of facts.

use anyhow::Result;
use sqlx::{Row, SqliteConnection};

use crate::{account::get_account_full_address, api::coin::Network, db::get_account_hw, Client};

use super::{is_pure_sd, is_sd, sd_fee_pad, PoolPair, MAX_SPLIT_INPUTS};

/// An unspent, unlocked note the migration may act on.
#[derive(Clone, Debug)]
pub struct NoteRef {
    pub id: u32,
    pub height: u32,
    pub value: u64,
    pub cmx: Option<Vec<u8>>,
    /// Whether a witness exists for this note at the observed checkpoint.
    /// A note without one cannot be spent at that anchor.
    pub has_checkpoint: bool,
}

/// Wallet state at one instant, as the migration sees it.
#[derive(Clone, Debug)]
pub struct MigrationState {
    /// The pools this run moves notes out of and into.
    pub pair: PoolPair,
    /// Whether Ironwood is active at the tip, which decides whether `pair`
    /// may run at all.
    pub ironwood_active: bool,
    /// NU8 is active: Sapling takes no value from another pool.
    pub sapling_closed: bool,
    pub tip_height: u32,
    pub checkpoint_height: u32,
    pub anchor_bucket_size: u32,
    /// Marginal fee, in zatoshis per logical action, at the block after the
    /// tip: it sets the fee pad the denominations below were matched with.
    pub cost_per_action: u64,
    /// Source-pool ZEC notes already at a standard denomination
    /// (`m·10^k + pad`, m in 1, 2, 5), ready for the hop.
    pub source_sd: Vec<NoteRef>,
    /// Source-pool ZEC notes that must be split before they can be migrated.
    pub source_non_sd: Vec<NoteRef>,
    /// Ids of unspent source-pool ZEC notes that are locked: the inputs of a
    /// broadcast not yet mined, or notes the user locked. Nothing is planned
    /// with them.
    pub source_locked: Vec<u32>,
    /// Destination-pool notes already at a pure denomination — migration's
    /// output. Always 0 for a split-only run, which has no output pool.
    pub destination_sd_count: u32,
    pub own_address: String,
}

impl MigrationState {
    /// The non-SD notes a single split may consume: the largest first, capped
    /// at [`MAX_SPLIT_INPUTS`] to keep the bundle a size nodes will accept.
    /// Whatever is left over is picked up by later splits.
    pub fn capped_non_sd(&self) -> Vec<&NoteRef> {
        let mut sorted: Vec<&NoteRef> = self.source_non_sd.iter().collect();
        sorted.sort_by_key(|n| std::cmp::Reverse(n.value));
        sorted.truncate(MAX_SPLIT_INPUTS);
        sorted
    }

    /// Total value available to one split transaction.
    pub fn split_input_total(&self) -> u64 {
        self.capped_non_sd().iter().map(|n| n.value).sum()
    }

    /// SD notes spendable at `anchor`: present at that checkpoint, with a
    /// witness. Migration never rewinds a witness to a historical anchor.
    pub fn sd_spendable_at(&self, anchor: u32) -> Vec<&NoteRef> {
        self.source_sd
            .iter()
            .filter(|n| n.height <= anchor && n.has_checkpoint)
            .collect()
    }
}

/// Read wallet state. The only I/O in the decision path: one note query, the
/// wallet checkpoint, the chain tip, and the account's own address.
pub async fn observe(
    network: &Network,
    connection: &mut SqliteConnection,
    client: &mut Client,
    account: u32,
    pair: PoolPair,
    anchor_bucket_size: u32,
) -> Result<MigrationState> {
    use zcash_protocol::consensus::{BlockHeight, NetworkUpgrade, Parameters};

    let tip_height = client.latest_height().await?;
    // The same height `plan_transaction` reads activation at.
    let ironwood_active =
        network.is_nu_active(NetworkUpgrade::Nu6_3, BlockHeight::from_u32(tip_height));
    let cost_per_action = crate::pay::fee::resolve_cost_per_action(
        network,
        &mut *connection,
        tip_height.saturating_add(1),
    )
    .await?;
    let pad = sd_fee_pad(cost_per_action);
    let checkpoint_height = crate::sync::get_db_height(&mut *connection, account)
        .await?
        .height;

    let hw = get_account_hw(&mut *connection, account).await?;
    let own_address = get_account_full_address(network, &mut *connection, account, 0, hw).await?;

    // Source and destination ZEC notes in one pass. Locked notes are set
    // apart: a broadcast transaction locks its inputs, so they leave the
    // notes a task may name, and any task that named them fails its
    // precondition instead of being planned a second time. Their ids stay
    // visible, so the run can tell its own broadcast is still pending.
    let notes = sqlx::query(
        "SELECT a.id_note, a.height, a.pool, a.value, a.cmx,
                EXISTS (
                    SELECT 1
                    FROM witnesses w
                    WHERE w.account = a.account
                    AND w.note = a.id_note
                    AND w.height = ?1
                ),
                a.locked
         FROM notes a
         LEFT JOIN spends b ON a.id_note = b.id_note
         WHERE b.id_note IS NULL
         AND a.account = ?2
         AND a.pool IN (?3, ?4)
         AND a.id_asset IS NULL",
    )
    .bind(checkpoint_height)
    .bind(account)
    .bind(pair.source)
    .bind(pair.destination)
    .map(|row| {
        let pool: u8 = row.get(2);
        let note = NoteRef {
            id: row.get(0),
            height: row.get(1),
            value: row.get::<i64, _>(3) as u64,
            cmx: row.get(4),
            has_checkpoint: row.get(5),
        };
        let locked: bool = row.get(6);
        (pool, locked, note)
    })
    .fetch_all(&mut *connection)
    .await?;

    let mut source_sd = Vec::new();
    let mut source_non_sd = Vec::new();
    let mut source_locked = Vec::new();
    let mut destination_sd_count = 0u32;

    for (pool, locked, note) in notes {
        if locked {
            if pool == pair.source {
                source_locked.push(note.id);
            }
        } else if pool == pair.source {
            if is_sd(note.value, pad) {
                source_sd.push(note);
            } else {
                source_non_sd.push(note);
            }
        } else if pool == pair.destination && is_pure_sd(note.value) {
            destination_sd_count += 1;
        }
    }

    Ok(MigrationState {
        pair,
        ironwood_active,
        sapling_closed: crate::pay::plan::is_sapling_closed(network, tip_height),
        tip_height,
        checkpoint_height,
        anchor_bucket_size,
        cost_per_action,
        source_sd,
        source_non_sd,
        source_locked,
        destination_sd_count,
        own_address,
    })
}
