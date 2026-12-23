//! Anytime branch-and-bound note selection for Zcash transactions.
//!
//! The solver minimizes cross-pool turnstile value (tin + tout +
//! Σ|balance|), then minimizes the ZIP-317 fee among equally private
//! solutions. Privacy is non-monotonic, so the search continues exploring
//! supersets that might improve per-pool balance.
//!
//! Change-pool assignment is folded into the cost evaluation at each
//! feasibility checkpoint.
//!
//! Replaces the knapsack+greedy solver in `select.rs`.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::time::{Duration, Instant};

use tracing::info;

use super::fee::InputPricing;

// ---------------------------------------------------------------------
// Domain types
// ---------------------------------------------------------------------

pub const N_POOLS: usize = 4; // Transparent=0, Sapling=1, Orchard=2, Ironwood=3

/// Candidate note for selection.  `pool` is the pool index (0–3), `amount`
/// is the note value in zatoshis.
#[derive(Clone, Debug)]
pub(super) struct Note {
    pub pool: u8,
    pub amount: u64,
    /// Index within the original per-pool `input_pools[pool]` array so the
    /// caller can map results back after sorting/reordering.
    pub pool_index: usize,
    /// Transparent only: the coin is held by an uncompressed key. Its spend
    /// is bigger, and ZIP 317 prices transparent inputs by size.
    pub uncompressed: bool,
    /// Transparent only: the coin is post-quantum (ZIP 273), and its spend
    /// is about 7.9 KB.
    pub post_quantum: bool,
    /// Asset index: 0 = ZEC, 1+ = ZSA asset. Determines which output
    /// asset this note can satisfy. ZEC notes only cover ZEC outputs;
    /// ZSA notes only cover outputs of the same asset.
    pub asset_index: u8,
}

/// A required output.
#[derive(Clone, Debug)]
pub(super) struct Output {
    pub pool: u8,
    pub amount: u64,
    /// Asset index: 0 = ZEC, 1+ = ZSA asset. Only notes of the same
    /// asset_index can satisfy this output.
    pub asset_index: u8,
    /// Transparent only: the ZIP 317 size of the output, in bytes.
    pub t_size: u64,
}

/// Result of a successful coin-selection run.
#[derive(Debug)]
pub(super) struct Selection {
    pub inputs: Vec<Note>,
    /// Per-pool indices into the original notes-by-pool arrays.
    pub per_pool_indices: [Vec<usize>; N_POOLS],
    pub change_pool: u8,
    pub fee: u64,
}

// ZIP-317 constants
const GRACE_ACTIONS: u64 = 2;

// ---------------------------------------------------------------------
// Search state
// ---------------------------------------------------------------------

#[derive(Clone, Debug)]
struct State {
    /// Per-asset input sums. Index 0 = ZEC, index 1+ = ZSA asset.
    /// Only ZEC (asset 0) can pay the fee.
    asset_sums: Vec<u64>,
    /// Per-pool balance: inputs_value - outputs_value (including change).
    balance: [i64; N_POOLS],
    /// Number of inputs selected per pool.  Drives the fee computation.
    n_inputs: [u32; N_POOLS],
    /// Total ZIP 317 size of the transparent inputs selected, in bytes. The
    /// transparent fee term divides the size, not the input count: an
    /// uncompressed-key coin's spend is bigger than a compressed one's.
    t_in_size: u64,
    /// Number of P2PKH inputs selected: each counts 2 more bytes in v7.
    legacy_inputs: u32,
    /// A post-quantum coin is selected, which makes the transaction v7.
    spends_post_quantum: bool,
    /// Total size of the post-quantum inputs selected, in bytes. `t_in_size`
    /// leaves them out: ZIP 317 Revision 3 weighs them differently.
    pq_in_size: u64,
    /// Number of Orchard inputs selected per asset. ZSA Orchard actions must
    /// pair spends and outputs within the same asset.
    orchard_asset_inputs: Vec<u32>,
    /// Transparent input value (zats).
    tin: u64,
    /// Transparent output value (zats).  Fixed once from Context.
    tout: u64,
    /// Indices into `ctx.notes` that have been selected.
    selected: Vec<usize>,
}

/// Fixed, precomputed context for a single selection run.
struct Context<'a> {
    notes: &'a [Note], // sorted: shielded pools first, then transparent; within pool descending by amount
    n_assets: u8,      // total number of distinct assets (1 = ZEC only)
    asset_output_amounts: Vec<u64>, // required output amount per asset (index 0 = ZEC)
    output_amounts: [u64; N_POOLS], // output value per pool (zats)
    n_outputs: [u32; N_POOLS], // number of fixed recipient outputs per pool
    t_out_size: u64,   // ZIP 317 size of the fixed transparent outputs (bytes)
    orchard_asset_outputs: Vec<u32>, // fixed Orchard recipient outputs per asset
    f_unit: u64,       // COST_PER_ACTION (5000)
    pricing: InputPricing, // how ZIP 317 prices the transparent inputs
    migration: bool,   // orchard fee = inputs+outputs instead of max
    recipient_pays_fee: bool,
    first_recipient_amount: u64,
    /// Which pools may take the ZEC change, as a bit per pool. The planner
    /// restricts a ZSA bundle (assets or issuance) to Orchard, so that the
    /// pool the solver prices is the pool the change lands in (#1562).
    change_pools: u8,
    /// ZIP 219, from NU8: a transaction may not add value to Sapling.
    sapling_closed: bool,
    /// The first recipient, who pays the fee when `recipient_pays_fee`, is
    /// paid in Sapling.
    first_recipient_in_sapling: bool,
}

/// Every pool may take the change.
pub(super) const ALL_CHANGE_POOLS: u8 = (1 << N_POOLS) - 1;

// ---------------------------------------------------------------------
// Budget (anytime control)
// ---------------------------------------------------------------------

pub(super) struct Budget {
    pub max_nodes: u64,
    pub max_time: Duration,
    pub beam_width: usize,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            max_nodes: 100_000,
            max_time: Duration::from_millis(200),
            beam_width: 24,
        }
    }
}

struct BudgetTracker {
    start: Instant,
    limit: Duration,
    max_nodes: u64,
    nodes: u64,
}

impl BudgetTracker {
    fn new(b: &Budget) -> Self {
        BudgetTracker {
            start: Instant::now(),
            limit: b.max_time,
            max_nodes: b.max_nodes,
            nodes: 0,
        }
    }
    fn exceeded(&mut self) -> bool {
        self.nodes += 1;
        self.nodes > self.max_nodes || self.start.elapsed() > self.limit
    }
}

// ---------------------------------------------------------------------
// Fee computation — matches `FeeManager::fee()` in fee.rs
// ---------------------------------------------------------------------

/// ZIP-317 fee for a state, assuming change is assigned to `change_pool`.
///
/// `orchard_actions` overrides the ordinary global input/output maximum for
/// ZSA bundles, whose spends and outputs must instead be paired per asset.
#[allow(clippy::too_many_arguments)]
fn compute_fee(
    t_in_actions: u64,
    t_out_size: u64,
    n_inputs: &[u32; N_POOLS],
    n_outputs: &[u32; N_POOLS],
    change_pool: u8,
    spends_post_quantum: bool,
    f_unit: u64,
    migration: bool,
    orchard_actions: Option<u64>,
) -> u64 {
    let cp = change_pool as usize;
    let mut n_outs = *n_outputs;
    n_outs[cp] = n_outs[cp].saturating_add(1); // ZEC change output

    // Transparent: max(input actions, ceil(output bytes / 34)), no padding.
    // The input actions come from `InputPricing::input_actions`. Transparent
    // change is post-quantum when a post-quantum coin is spent, else P2PKH.
    let t_change_size = match (cp, spends_post_quantum) {
        (0, true) => super::fee::PQ_OUTPUT_SIZE,
        (0, false) => super::fee::P2PKH_OUTPUT_SIZE,
        _ => 0,
    };
    let t = t_in_actions
        .max((t_out_size + t_change_size).div_ceil(super::fee::P2PKH_OUTPUT_SIZE));

    // Sapling: if any activity, max(inputs, outputs, 2)
    let s: u64 = if n_inputs[1] > 0 || n_outs[1] > 0 {
        n_inputs[1].max(n_outs[1]).max(2) as u64
    } else {
        0
    };

    // Orchard: migration? inputs+outputs : max(inputs,outputs); clamped to 2
    let o: u64 = orchard_actions.unwrap_or_else(|| {
        if n_inputs[2] > 0 || n_outs[2] > 0 {
            if migration {
                (n_inputs[2] as u64 + n_outs[2] as u64).max(2)
            } else {
                n_inputs[2].max(n_outs[2]).max(2) as u64
            }
        } else {
            0
        }
    });

    // Ironwood: same as Orchard non-migration
    let iw: u64 = if n_inputs[3] > 0 || n_outs[3] > 0 {
        n_inputs[3].max(n_outs[3]).max(2) as u64
    } else {
        0
    };

    let logical = (t + s + o + iw).max(GRACE_ACTIONS);
    logical * f_unit
}

/// Orchard logical actions for a ZSA bundle. Spends and outputs can only be
/// paired when they carry the same asset, so the bundle costs the sum of
/// `max(spends, outputs)` for each asset rather than one global maximum.
fn zsa_orchard_actions(state: &State, ctx: &Context, change_pool: u8) -> Option<u64> {
    if ctx.n_assets <= 1 {
        return None;
    }

    let actions = (0..ctx.n_assets as usize)
        .map(|asset| {
            let mut outputs = ctx.orchard_asset_outputs[asset];
            if asset == 0 && change_pool == 2 {
                outputs = outputs.saturating_add(1);
            } else if asset > 0 && state.asset_sums[asset] > ctx.asset_output_amounts[asset] {
                outputs = outputs.saturating_add(1);
            }
            state.orchard_asset_inputs[asset].max(outputs) as u64
        })
        .sum::<u64>();

    Some(if actions > 0 { actions.max(2) } else { 0 })
}

// ---------------------------------------------------------------------
// Cost evaluation — folds change-pool assignment into the search
// ---------------------------------------------------------------------

/// Evaluate a state by trying every pool as the change absorber.
/// Returns `(cost, best_change_pool)` if any pool yields a feasible
/// solution, or `(u64::MAX, 0)` if none does.
/// Cost is the cross-pool turnstile value.
fn evaluate(state: &State, ctx: &Context) -> (u64, u8) {
    let (cost, pool) = evaluate_privacy(state, ctx);
    if cost == u64::MAX {
        info!(
            "evaluate: asset_sums[0]={}, INFEASIBLE",
            state.asset_sums[0]
        );
    } else {
        info!(
            "evaluate: asset_sums[0]={}, privacy_cost={}, change_pool={}",
            state.asset_sums[0], cost, pool
        );
    }
    (cost, pool)
}

/// Check whether `state` satisfies all asset requirements with the
/// given `fee` and change-pool assignment.
fn is_feasible(state: &State, ctx: &Context, fee: u64) -> bool {
    // Asset 0 (ZEC) must cover ZEC outputs + fee
    let zec_needed = if ctx.recipient_pays_fee {
        ctx.asset_output_amounts[0]
    } else {
        ctx.asset_output_amounts[0].saturating_add(fee)
    };
    if state.asset_sums[0] < zec_needed {
        return false;
    }

    // Each ZSA asset (i > 0) must cover its own outputs (no fee)
    for i in 1..ctx.n_assets as usize {
        if state.asset_sums[i] < ctx.asset_output_amounts[i] {
            return false;
        }
    }
    true
}

/// Whether the Sapling outputs, change included, are worth more than the
/// Sapling spends (ZIP 219's `vSaplingPoolBalance < 0`).
fn adds_to_sapling(state: &State, ctx: &Context, change_pool: u8, change: u64, fee: u64) -> bool {
    let mut outputs = ctx.output_amounts[1];
    if ctx.recipient_pays_fee && ctx.first_recipient_in_sapling {
        outputs = outputs.saturating_sub(fee);
    }
    if change_pool == 1 {
        outputs = outputs.saturating_add(change);
    }
    let spends = state.balance[1] + ctx.output_amounts[1] as i64;
    outputs > spends.max(0) as u64
}

fn fee_for_change_pool(state: &State, ctx: &Context, change_pool: u8) -> u64 {
    compute_fee(
        ctx.pricing.input_actions(
            state.t_in_size,
            state.legacy_inputs as u64,
            state.pq_in_size,
        ),
        ctx.t_out_size,
        &state.n_inputs,
        &ctx.n_outputs,
        change_pool,
        state.spends_post_quantum,
        ctx.f_unit,
        ctx.migration,
        zsa_orchard_actions(state, ctx, change_pool),
    )
}

fn is_better_solution(cost: u64, fee: u64, best_cost: u64, best_fee: u64) -> bool {
    (cost, fee) < (best_cost, best_fee)
}

fn bound_can_beat(bound: u64, best_cost: u64) -> bool {
    // An equal privacy bound can still produce a lower-fee solution.
    bound <= best_cost
}

/// Return the lowest turnstile achievable by assigning change to any pool,
/// using fee as a tie-breaker.
fn evaluate_privacy(state: &State, ctx: &Context) -> (u64, u8) {
    let mut best_turnstile = u64::MAX;
    let mut best_fee = u64::MAX;
    let mut best_pool = 0u8;
    for cp in 0..N_POOLS as u8 {
        if ctx.change_pools & (1 << cp) == 0 {
            continue;
        }
        let fee = fee_for_change_pool(state, ctx, cp);

        if ctx.recipient_pays_fee && fee > ctx.first_recipient_amount {
            continue;
        }

        if !is_feasible(state, ctx, fee) {
            continue;
        }

        let zec_needed = if ctx.recipient_pays_fee {
            ctx.asset_output_amounts[0]
        } else {
            ctx.asset_output_amounts[0].saturating_add(fee)
        };
        let change = state.asset_sums[0].saturating_sub(zec_needed);

        if ctx.sapling_closed && adds_to_sapling(state, ctx, cp, change, fee) {
            continue;
        }

        // Turnstile: transparent value + per-pool shielded imbalance.
        // All transparent value passes through the turnstile.
        let turnstile = state.tin
            + state.tout
            + (1..N_POOLS)
                .map(|p| {
                    let bal = state.balance[p];
                    // Change output adds to the change-pool's output side,
                    // deepening any deficit or reducing any surplus.
                    let adjusted = if p == cp as usize {
                        (bal - change as i64).unsigned_abs()
                    } else {
                        bal.unsigned_abs()
                    };
                    adjusted
                })
                .sum::<u64>();

        if (turnstile, fee) < (best_turnstile, best_fee) {
            best_turnstile = turnstile;
            best_fee = fee;
            best_pool = cp;
        }
    }

    (best_turnstile, best_pool)
}

/// Optimistic lower bound on the cost achievable by extending `state`.
fn lower_bound(state: &State, ctx: &Context) -> u64 {
    lower_bound_privacy(state, ctx)
}

/// Privacy lower bound: tin + tout is monotonic; per-pool
/// |balance| can only shrink by at most the sum of remaining note
/// values in that pool. So we subtract the remaining pool value from
/// each pool's absolute balance to get an optimistic floor.
fn lower_bound_privacy(state: &State, ctx: &Context) -> u64 {
    // tin + tout is monotonic (inputs only add to tin)
    let mut bound = state.tin + state.tout;

    // Compute remaining note value per pool (without full remaining_notes)
    let chosen: HashSet<usize> = state.selected.iter().copied().collect();
    let mut remaining_by_pool = [0u64; N_POOLS];
    for (i, n) in ctx.notes.iter().enumerate() {
        if !chosen.contains(&i) {
            remaining_by_pool[n.pool as usize] += n.amount;
        }
    }

    for p in 1..N_POOLS {
        let abs_bal = state.balance[p].unsigned_abs();
        bound += abs_bal.saturating_sub(remaining_by_pool[p]);
    }

    bound
}

// ---------------------------------------------------------------------
// State transitions
// ---------------------------------------------------------------------

fn initial_state(ctx: &Context) -> State {
    let mut balance = [0i64; N_POOLS];
    // Seed balance with negative output amounts so privacy optimization (if
    // re-added later) can compute per-pool imbalance.
    for p in 0..N_POOLS {
        balance[p] = -(ctx.output_amounts[p] as i64);
    }
    State {
        asset_sums: vec![0u64; ctx.n_assets as usize],
        balance,
        n_inputs: [0; N_POOLS],
        orchard_asset_inputs: vec![0; ctx.n_assets as usize],
        tin: 0,
        t_in_size: 0,
        legacy_inputs: 0,
        spends_post_quantum: false,
        pq_in_size: 0,
        tout: ctx.output_amounts[0],
        selected: Vec::new(),
    }
}

/// Apply picking `note_idx` on top of `state`, returning a new child state.
fn apply(state: &State, note_idx: usize, note: &Note) -> State {
    let mut child = state.clone();
    child.selected.push(note_idx);
    child.asset_sums[note.asset_index as usize] += note.amount;
    child.n_inputs[note.pool as usize] = child.n_inputs[note.pool as usize].saturating_add(1);
    if note.pool == 0 {
        let size = super::fee::transparent_input_size(note.post_quantum, note.uncompressed);
        if note.post_quantum {
            child.pq_in_size += size;
            child.spends_post_quantum = true;
        } else {
            child.t_in_size += size;
            child.legacy_inputs = child.legacy_inputs.saturating_add(1);
        }
    }
    if note.pool == 2 {
        child.orchard_asset_inputs[note.asset_index as usize] =
            child.orchard_asset_inputs[note.asset_index as usize].saturating_add(1);
    }

    match note.pool {
        0 => {
            child.tin += note.amount;
        }
        1 | 2 | 3 => {
            child.balance[note.pool as usize] += note.amount as i64;
        }
        _ => {} // unreachable, but no panic
    }
    child
}

/// Notes not yet selected, each with its original index in ctx.notes.
fn remaining_notes<'a>(ctx: &Context<'a>, state: &State) -> Vec<(usize, &'a Note)> {
    let chosen: HashSet<usize> = state.selected.iter().copied().collect();
    ctx.notes
        .iter()
        .enumerate()
        .filter(|(i, _)| !chosen.contains(i))
        .map(|(i, n)| (i, n))
        .collect()
}

// ---------------------------------------------------------------------
// Heuristic for beam-search expansion ordering
// ---------------------------------------------------------------------

/// Score a candidate note for beam expansion. Higher = expand first.
fn local_score(note: &Note, state: &State) -> i64 {
    // Prefer notes that reduce a pool's imbalance toward zero.
    let bal = state.balance[note.pool as usize];
    let old_abs = bal.unsigned_abs() as i64;
    let new_abs = (bal + note.amount as i64).unsigned_abs() as i64;
    let reduction = old_abs - new_abs;
    // Light penalty on note size so smaller, more precise notes
    // are preferred when equally corrective.
    reduction - (note.amount as i64 / 1000)
}

fn top_k_by_local_heuristic<'a>(
    remaining: &[(usize, &'a Note)],
    state: &State,
    k: usize,
) -> Vec<(usize, &'a Note)> {
    if remaining.len() <= k {
        return remaining.to_vec();
    }
    let mut scored: Vec<(i64, usize, &Note)> = remaining
        .iter()
        .map(|&(idx, n)| (local_score(n, state), idx, n))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0)); // descending
    scored
        .into_iter()
        .take(k)
        .map(|(_, idx, n)| (idx, n))
        .collect()
}

// ---------------------------------------------------------------------
// Dominance / state-key
// ---------------------------------------------------------------------

/// Balances rounded to nearest QUANT zats to bound the `seen` map size.
const QUANT: i64 = 1000;

type StateKey = (Vec<i64>, [i64; N_POOLS], u64, [u32; N_POOLS], Vec<u32>);
//              asset_sums(q)  balance(q)     tout  n_inputs       Orchard inputs/asset

fn state_key(state: &State) -> StateKey {
    let q = |b: i64| (b / QUANT) * QUANT;
    let q_u64 = |v: u64| ((v as i64) / QUANT) * QUANT;
    (
        state.asset_sums.iter().map(|&s| q_u64(s)).collect(),
        [
            q(state.balance[0]),
            q(state.balance[1]),
            q(state.balance[2]),
            q(state.balance[3]),
        ],
        state.tout,
        state.n_inputs,
        state.orchard_asset_inputs.clone(),
    )
}

// ---------------------------------------------------------------------
// Greedy baseline (always-available fallback)
// ---------------------------------------------------------------------

/// Greedily take largest notes until feasible.  Returns `None` if even
/// consuming every note doesn't reach the target.
fn greedy_solution(ctx: &Context) -> Option<(State, u64, u8)> {
    let mut state = initial_state(ctx);
    let mut order: Vec<usize> = (0..ctx.notes.len()).collect();
    order.sort_by(|&a, &b| ctx.notes[b].amount.cmp(&ctx.notes[a].amount));

    for &idx in &order {
        let (fee, pool) = evaluate(&state, ctx);
        if fee != u64::MAX {
            return Some((state, fee, pool));
        }
        state = apply(&state, idx, &ctx.notes[idx]);
    }

    // Try once more after consuming all notes
    let (fee, pool) = evaluate(&state, ctx);
    if fee != u64::MAX {
        Some((state, fee, pool))
    } else {
        None
    }
}

// ---------------------------------------------------------------------
// Priority queue item
// ---------------------------------------------------------------------

struct QueueItem {
    bound: u64,
    seq: u64,
    state: State,
}

impl PartialEq for QueueItem {
    fn eq(&self, other: &Self) -> bool {
        self.bound == other.bound && self.seq == other.seq
    }
}
impl Eq for QueueItem {}
impl PartialOrd for QueueItem {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for QueueItem {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.bound.cmp(&other.bound).then(self.seq.cmp(&other.seq))
    }
}

/// The fixed context of one selection run over `notes`, already filtered
/// and sorted.
#[allow(clippy::too_many_arguments)]
fn build_context<'a>(
    notes: &'a [Note],
    outputs: &[Output],
    f_unit: u64,
    pricing: InputPricing,
    migration: bool,
    recipient_pays_fee: bool,
    first_recipient_amount: u64,
    change_pools: u8,
    sapling_closed: bool,
) -> Context<'a> {
    let mut output_amounts = [0u64; N_POOLS];
    let mut n_outputs = [0u32; N_POOLS];
    let mut t_out_size = 0u64;
    let mut output_sum = 0u64;

    // Derive n_assets and per-asset output amounts from outputs
    let n_assets = outputs.iter().map(|o| o.asset_index).max().unwrap_or(0) + 1;
    let mut asset_output_amounts = vec![0u64; n_assets as usize];
    let mut orchard_asset_outputs = vec![0u32; n_assets as usize];

    for o in outputs {
        let p = o.pool as usize;
        if p < N_POOLS {
            output_amounts[p] = output_amounts[p].saturating_add(o.amount);
            n_outputs[p] = n_outputs[p].saturating_add(1);
            if p == 0 {
                t_out_size = t_out_size.saturating_add(o.t_size);
            }
            if p == 2 {
                orchard_asset_outputs[o.asset_index as usize] =
                    orchard_asset_outputs[o.asset_index as usize].saturating_add(1);
            }
        }
        output_sum = output_sum.saturating_add(o.amount);
        asset_output_amounts[o.asset_index as usize] += o.amount;
    }
    info!(
        "solve: output_sum={} zats, n_assets={}, asset_output_amounts={:?}, n_outputs={:?}, output_amounts={:?}",
        output_sum, n_assets, asset_output_amounts, n_outputs, output_amounts
    );

    Context {
        notes,
        n_assets,
        asset_output_amounts,
        output_amounts,
        n_outputs,
        t_out_size,
        orchard_asset_outputs,
        f_unit,
        pricing,
        migration,
        recipient_pays_fee,
        first_recipient_amount,
        change_pools,
        sapling_closed,
        first_recipient_in_sapling: outputs.first().is_some_and(|o| o.pool == 1),
    }
}

/// What spending every one of `notes` (less the ZEC dust [`select_notes`]
/// drops) would bring in and cost, to explain a selection that failed.
pub(super) struct SpendAll {
    /// Value of the notes per asset: index 0 is ZEC, 1+ the outputs' assets.
    pub spendable: Vec<u64>,
    /// The lowest ZIP 317 fee over the allowed change pools.
    pub fee: u64,
}

/// [`SpendAll`] for `notes` paying `outputs`, priced as [`select_notes`]
/// prices them.
pub(super) fn spend_all(
    notes: &[Note],
    outputs: &[Output],
    f_unit: u64,
    pricing: InputPricing,
    migration: bool,
    change_pools: u8,
) -> SpendAll {
    let notes: Vec<Note> = notes
        .iter()
        .filter(|n| n.asset_index != 0 || n.amount >= f_unit)
        .cloned()
        .collect();
    let ctx = build_context(
        &notes,
        outputs,
        f_unit,
        pricing,
        migration,
        false,
        0,
        change_pools,
        false,
    );
    let state = (0..notes.len()).fold(initial_state(&ctx), |s, i| apply(&s, i, &notes[i]));
    let fee = (0..N_POOLS as u8)
        .filter(|cp| change_pools & (1 << cp) != 0)
        .map(|cp| fee_for_change_pool(&state, &ctx, cp))
        .min()
        .unwrap_or(0);
    SpendAll {
        spendable: state.asset_sums,
        fee,
    }
}

// ---------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------

/// Select notes to cover `outputs`, minimizing privacy cost and then fee.
///
/// `f_unit` is `COST_PER_ACTION` (5000), and `pricing` how the transparent
/// inputs are priced. ZEC notes with `amount < f_unit`
/// are filtered out because they can never pay for their own marginal fee.
/// ZSA notes are retained because their amounts are not denominated in
/// zatoshis and cannot pay transaction fees.
///
/// Returns `None` when the available notes cannot cover the outputs plus
/// the required fee (or when `recipient_pays_fee` and the fee exceeds
/// `first_recipient_amount`), or when `sapling_closed` and they could only do
/// so by adding value to the Sapling pool.
#[allow(clippy::too_many_arguments)]
pub(super) fn select_notes(
    notes: &[Note],
    outputs: &[Output],
    f_unit: u64,
    pricing: InputPricing,
    migration: bool,
    recipient_pays_fee: bool,
    first_recipient_amount: u64,
    change_pools: u8,
    sapling_closed: bool,
) -> Option<Selection> {
    // ---- 1. Pre-filter dust ------------------------------------------------
    let total_notes = notes.len();
    let total_input_sum: u64 = notes.iter().map(|n| n.amount).sum();
    info!(
        "select_notes: {} notes total, sum={} zats, outputs={}, f_unit={}, migration={}, recipient_pays_fee={}, first_recipient={}",
        total_notes, total_input_sum, outputs.len(), f_unit, migration, recipient_pays_fee, first_recipient_amount
    );
    let filtered: Vec<Note> = notes
        .iter()
        .filter(|n| n.asset_index != 0 || n.amount >= f_unit)
        .cloned()
        .collect();
    info!(
        "select_notes: after ZEC dust filter (< {}): {} notes (removed {})",
        f_unit,
        filtered.len(),
        total_notes - filtered.len()
    );
    if filtered.is_empty() {
        info!("select_notes: FAIL — no notes after dust filter");
        return None;
    }

    // ---- 2. Sort notes: shielded pools first, then transparent; within each
    //         pool descending by amount (best notes for greedy + heuristic) --
    let mut sorted: Vec<Note> = filtered;
    sorted.sort_by(|a, b| {
        let a_shielded = if a.pool == 0 { 1u8 } else { 0u8 };
        let b_shielded = if b.pool == 0 { 1u8 } else { 0u8 };
        a_shielded.cmp(&b_shielded).then(b.amount.cmp(&a.amount))
    });

    // ---- 3. Build context -------------------------------------------------
    let ctx = build_context(
        &sorted,
        outputs,
        f_unit,
        pricing,
        migration,
        recipient_pays_fee,
        first_recipient_amount,
        change_pools,
        sapling_closed,
    );

    // ---- 4. Greedy baseline -----------------------------------------------
    info!("select_notes: running greedy baseline...");
    let (mut best_state, mut best_cost, mut best_pool) = match greedy_solution(&ctx) {
        Some((state, cost, pool)) => {
            info!(
                "select_notes: greedy found solution — asset_sums[0]={}, fee={}, change_pool={}, n_inputs={:?}",
                state.asset_sums[0], cost, pool, state.n_inputs
            );
            (state, cost, pool)
        }
        None => {
            // Even consuming all notes doesn't reach the target
            info!("select_notes: greedy failed, trying all notes...");
            let state = {
                let mut s = initial_state(&ctx);
                for idx in 0..ctx.notes.len() {
                    s = apply(&s, idx, &ctx.notes[idx]);
                }
                s
            };
            info!(
                "select_notes: all-notes state asset_sums[0]={}, n_inputs={:?}",
                state.asset_sums[0], state.n_inputs
            );
            let (cost, pool) = evaluate(&state, &ctx);
            if cost == u64::MAX {
                info!(
                    "select_notes: FAIL — all notes (asset_sums[0]={}) still infeasible. asset_output_amounts={:?}, recipient_pays_fee={}, first_recipient={}",
                    state.asset_sums[0], ctx.asset_output_amounts, recipient_pays_fee, first_recipient_amount
                );
                return None;
            }
            info!(
                "select_notes: all-notes feasible — fee={}, pool={}",
                cost, pool
            );
            (state, cost, pool)
        }
    };
    let mut best_fee = fee_for_change_pool(&best_state, &ctx, best_pool);

    let budget = Budget::default();
    let mut tracker = BudgetTracker::new(&budget);
    let mut heap: BinaryHeap<Reverse<QueueItem>> = BinaryHeap::new();
    let mut seen: HashMap<StateKey, u64> = HashMap::new();
    let mut seq: u64 = 0;

    // ---- 5. Initialize search ---------------------------------------------
    let start = initial_state(&ctx);
    let start_bound = lower_bound(&start, &ctx);
    if bound_can_beat(start_bound, best_cost) {
        heap.push(Reverse(QueueItem {
            bound: start_bound,
            seq,
            state: start,
        }));
    }

    // ---- 6. Best-first branch-and-bound -----------------------------------
    while let Some(Reverse(item)) = heap.pop() {
        if tracker.exceeded() {
            break; // anytime cutoff
        }

        let QueueItem { bound, state, .. } = item;

        if !bound_can_beat(bound, best_cost) {
            continue; // cannot beat incumbent
        }

        // Feasibility check: evaluate with change-pool folding
        let (cost, pool) = evaluate(&state, &ctx);
        let fee = fee_for_change_pool(&state, &ctx, pool);
        if cost != u64::MAX && is_better_solution(cost, fee, best_cost, best_fee) {
            best_cost = cost;
            best_fee = fee;
            best_state = state.clone();
            best_pool = pool;
            // Privacy is non-monotonic: supersets may improve balance,
            // so don't prune — keep expanding this state.
        }

        let remaining = remaining_notes(&ctx, &state);
        if remaining.is_empty() {
            continue;
        }

        // Overshoot cap: skip if ZEC sum already exceeds output + max single note
        // (additional notes beyond this can't improve the solution)
        let max_remaining = remaining.iter().map(|(_, n)| n.amount).max().unwrap_or(0);
        if state.asset_sums[0] > ctx.asset_output_amounts[0].saturating_add(max_remaining) {
            continue;
        }

        let candidates = top_k_by_local_heuristic(&remaining, &state, budget.beam_width);

        for (note_idx, note) in candidates {
            let child = apply(&state, note_idx, note);
            let child_bound = lower_bound(&child, &ctx);

            if !bound_can_beat(child_bound, best_cost) {
                continue;
            }

            let key = state_key(&child);
            if let Some(&existing_bound) = seen.get(&key) {
                if existing_bound <= child_bound {
                    continue; // dominated
                }
            }
            seen.insert(key, child_bound);

            seq = seq.saturating_add(1);
            heap.push(Reverse(QueueItem {
                bound: child_bound,
                seq,
                state: child,
            }));
        }
    }

    // ---- 7. Build Selection ------------------------------------------------
    // `best_fee` is the fee for `best_pool`. Recomputing
    // the globally cheapest change pool here could silently replace the
    // privacy-optimal pool with a less-private one.
    let fee = best_fee;

    // Gather inputs and per-pool indices
    let inputs: Vec<Note> = best_state
        .selected
        .iter()
        .map(|&idx| ctx.notes[idx].clone())
        .collect();

    let mut per_pool_indices: [Vec<usize>; N_POOLS] = Default::default();
    for &idx in &best_state.selected {
        let note = &ctx.notes[idx];
        per_pool_indices[note.pool as usize].push(note.pool_index);
    }

    Some(Selection {
        inputs,
        per_pool_indices,
        change_pool: best_pool,
        fee,
    })
}

// ---------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pay::fee::P2PKH_OUTPUT_SIZE;

    #[test]
    fn test_select_notes_basic() {
        let notes = vec![
            Note {
                pool: 1,
                amount: 120_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 1,
                amount: 80_000,
                pool_index: 1,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 1,
                amount: 30_000,
                pool_index: 2,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 2,
                amount: 200_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 2,
                amount: 15_000,
                pool_index: 1,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 3,
                amount: 60_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 0,
                amount: 500_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
        ];

        let outputs = vec![
            Output {
                pool: 1,
                amount: 150_000,
                asset_index: 0,
                t_size: P2PKH_OUTPUT_SIZE,
            },
            Output {
                pool: 2,
                amount: 100_000,
                asset_index: 0,
                t_size: P2PKH_OUTPUT_SIZE,
            },
        ];

        let f_unit = 5_000u64;

        let sel = select_notes(&notes, &outputs, f_unit, InputPricing::BEFORE_NU8, false, false, 0, ALL_CHANGE_POOLS, false)
            .expect("should find a feasible selection");

        // Total input >= total output + fee
        let total_input: u64 = sel.inputs.iter().map(|n| n.amount).sum();
        let total_output: u64 = outputs.iter().map(|o| o.amount).sum();
        assert!(
            total_input >= total_output + sel.fee,
            "total input {} should cover outputs {} + fee {}",
            total_input,
            total_output,
            sel.fee
        );

        // Fee should be positive
        assert!(sel.fee > 0, "fee should be positive for non-empty outputs");

        // Inputs should not be empty
        assert!(!sel.inputs.is_empty(), "should select at least one input");
    }

    #[test]
    fn test_select_notes_dust_filtered() {
        // Notes below f_unit (5000) should be filtered out
        let notes = vec![
            Note {
                pool: 1,
                amount: 120,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            }, // dust
            Note {
                pool: 1,
                amount: 4_000,
                pool_index: 1,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            }, // dust
            Note {
                pool: 2,
                amount: 1_000_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            }, // only usable note
        ];
        let outputs = vec![Output {
            pool: 2,
            amount: 500_000,
            asset_index: 0,
            t_size: P2PKH_OUTPUT_SIZE,
        }];
        let f_unit = 5_000u64;

        let sel = select_notes(&notes, &outputs, f_unit, InputPricing::BEFORE_NU8, false, false, 0, ALL_CHANGE_POOLS, false)
            .expect("should find a feasible selection");

        // Should only use the non-dust note
        assert_eq!(sel.inputs.len(), 1);
        assert_eq!(sel.inputs[0].pool, 2);
    }

    #[test]
    fn test_zsa_note_below_fee_unit_is_not_dust() {
        let notes = vec![
            Note {
                pool: 2,
                amount: 1,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 1,
            },
            Note {
                pool: 2,
                amount: 100_000,
                pool_index: 1,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
        ];
        let outputs = vec![Output {
            pool: 2,
            amount: 1,
            asset_index: 1,
            t_size: P2PKH_OUTPUT_SIZE,
        }];

        let sel = select_notes(&notes, &outputs, 5_000, InputPricing::BEFORE_NU8, false, false, 0, ALL_CHANGE_POOLS, false)
            .expect("sub-fee-unit ZSA note should remain selectable");

        assert!(sel
            .inputs
            .iter()
            .any(|note| note.asset_index == 1 && note.amount == 1));
    }

    #[test]
    fn test_select_notes_recipient_pays_fee() {
        let notes = vec![
            Note {
                pool: 2,
                amount: 200_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 2,
                amount: 100_000,
                pool_index: 1,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 2,
                amount: 50_000,
                pool_index: 2,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
        ];
        let outputs = vec![Output {
            pool: 2,
            amount: 150_000,
            asset_index: 0,
            t_size: P2PKH_OUTPUT_SIZE,
        }];
        let f_unit = 5_000u64;

        // First recipient has 200_000, fee will be well under that
        let sel = select_notes(&notes, &outputs, f_unit, InputPricing::BEFORE_NU8, false, true, 200_000, ALL_CHANGE_POOLS, false)
            .expect("should find a feasible selection");

        // With recipient_pays_fee, target = output_sum (no fee added)
        let total_input: u64 = sel.inputs.iter().map(|n| n.amount).sum();
        let total_output: u64 = outputs.iter().map(|o| o.amount).sum();
        assert!(total_input >= total_output);
        assert!(
            sel.fee <= 200_000,
            "fee must not exceed first recipient amount"
        );
    }

    #[test]
    fn test_select_notes_recipient_pays_fee_too_high() {
        let notes = vec![
            Note {
                pool: 2,
                amount: 200_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 2,
                amount: 100_000,
                pool_index: 1,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 1,
                amount: 300_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 0,
                amount: 500_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
        ];
        let outputs = vec![Output {
            pool: 2,
            amount: 150_000,
            asset_index: 0,
            t_size: P2PKH_OUTPUT_SIZE,
        }];
        let f_unit = 5_000u64;

        // First recipient only has 1_000 zats — fee will exceed that
        let result = select_notes(&notes, &outputs, f_unit, InputPricing::BEFORE_NU8, false, true, 1_000, ALL_CHANGE_POOLS, false);
        // Should still work if it can find a change pool where fee <= 1000,
        // but with 4 pools and enough notes the min fee is >= 10000.
        // This may or may not find a solution depending on fee structure.
        // Just verify it doesn't panic.
        if let Some(sel) = result {
            assert!(
                sel.fee <= 1_000,
                "if solution found, fee must fit recipient"
            );
        }
    }

    #[test]
    fn test_select_notes_insufficient_funds() {
        let notes = vec![Note {
            pool: 2,
            amount: 10_000,
            pool_index: 0,
            uncompressed: false,
            post_quantum: false,
            asset_index: 0,
        }];
        let outputs = vec![Output {
            pool: 2,
            amount: 1_000_000,
            asset_index: 0,
            t_size: P2PKH_OUTPUT_SIZE,
        }];
        let f_unit = 5_000u64;

        let result = select_notes(&notes, &outputs, f_unit, InputPricing::BEFORE_NU8, false, false, 0, ALL_CHANGE_POOLS, false);
        assert!(
            result.is_none(),
            "should return None for insufficient funds"
        );
    }

    /// Two uncompressed-key coins spent together cost three transparent
    /// actions (ZIP 317 sums their 181-byte inputs), where two compressed
    /// ones cost two.
    #[test]
    fn uncompressed_inputs_raise_the_transparent_fee() {
        let fee_with = |uncompressed: bool| {
            let notes = vec![
                Note {
                    pool: 0,
                    amount: 100_000,
                    pool_index: 0,
                    uncompressed,
                    post_quantum: false,
                    asset_index: 0,
                },
                Note {
                    pool: 0,
                    amount: 100_000,
                    pool_index: 1,
                    uncompressed,
                    post_quantum: false,
                    asset_index: 0,
                },
            ];
            // Needs both coins; with transparent change there are two outputs.
            let outputs = vec![Output {
                pool: 0,
                amount: 150_000,
                asset_index: 0,
                t_size: P2PKH_OUTPUT_SIZE,
            }];
            select_notes(&notes, &outputs, 5_000, InputPricing::BEFORE_NU8, false, false, 0, ALL_CHANGE_POOLS, false)
                .expect("feasible")
                .fee
        };
        assert_eq!(fee_with(false), 10_000);
        assert_eq!(fee_with(true), 15_000);
    }

    #[test]
    fn test_compute_fee_matches_feemanager() {
        // Compare compute_fee against FeeManager for a representative case.
        // Sapling: 2 inputs, 1 output  → max(2,1,2)=2
        // Orchard: 1 input, 2 outputs (no migration) → max(1,3,2)=3
        // Ironwood: 0 inputs, 0 outputs → 0
        // Transparent: 0 inputs, 0 outputs → 0
        // Total logical = max(2+3,2) = 5, fee = 25000
        let n_inputs: [u32; 4] = [0, 2, 1, 0];
        let n_outputs: [u32; 4] = [0, 1, 2, 0];
        let fee = compute_fee(0, 0, &n_inputs, &n_outputs, 2, false, 5_000, false, None);
        // With change in pool 2: n_outputs[2] becomes 3
        // Sapling: max(2,1,2) = 2
        // Orchard: max(1,3,2) = 3
        // Total: max(5, 2) = 5, fee = 25000
        assert_eq!(fee, 25_000);
    }

    /// Transparent change is a 42-byte post-quantum output when a
    /// post-quantum coin is spent, a 34-byte P2PKH one otherwise (#1737):
    /// beside 16 P2PKH outputs, 586 bytes are 18 actions, 578 are 17.
    #[test]
    fn transparent_change_is_priced_as_post_quantum_when_a_post_quantum_coin_is_spent() {
        use crate::pay::fee::{P2PKH_OUTPUT_SIZE, PQ_OUTPUT_SIZE};
        let none = [0u32; 4];
        let fee = |change_pool, spends_post_quantum| {
            compute_fee(
                0,
                16 * P2PKH_OUTPUT_SIZE,
                &none,
                &none,
                change_pool,
                spends_post_quantum,
                1,
                false,
                None,
            )
        };
        assert_eq!(16 * P2PKH_OUTPUT_SIZE + PQ_OUTPUT_SIZE, 586);
        assert_eq!(fee(0, true), 18);
        assert_eq!(fee(0, false), 17);
        // Shielded change is not transparent: 16 actions, and 2 for Ironwood.
        assert_eq!(fee(3, true), 18);
        assert_eq!(fee(3, false), 18);
    }

    #[test]
    fn test_zsa_fee_counts_orchard_actions_per_asset() {
        // Two ZEC spends and one ZSA spend cannot be paired globally with one
        // ZEC change and two ZSA outputs. ZEC requires 2 actions and the ZSA
        // requires 2 more, for a total fee of 4 actions rather than 3.
        let ctx = Context {
            notes: &[],
            n_assets: 2,
            asset_output_amounts: vec![0, 1_000],
            output_amounts: [0, 0, 1_000, 0],
            n_outputs: [0, 0, 1, 0],
            t_out_size: 0,
            orchard_asset_outputs: vec![0, 1],
            f_unit: 5_000,
            pricing: InputPricing::BEFORE_NU8,
            migration: false,
            recipient_pays_fee: false,
            first_recipient_amount: 0,
            change_pools: ALL_CHANGE_POOLS,
            sapling_closed: false,
            first_recipient_in_sapling: false,
        };
        let state = State {
            asset_sums: vec![200_000_000, 499_500],
            balance: [0; N_POOLS],
            n_inputs: [0, 0, 3, 0],
            orchard_asset_inputs: vec![2, 1],
            tin: 0,
            t_in_size: 0,
            legacy_inputs: 0,
            spends_post_quantum: false,
            pq_in_size: 0,
            tout: 0,
            selected: vec![],
        };

        assert_eq!(zsa_orchard_actions(&state, &ctx, 2), Some(4));
        assert_eq!(fee_for_change_pool(&state, &ctx, 2), 20_000);
    }

    #[test]
    fn test_zsa_selection_uses_per_asset_fee_as_tiebreaker() {
        let notes = vec![
            Note {
                pool: 2,
                amount: 20_082_510_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 2,
                amount: 200_000_000,
                pool_index: 1,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 2,
                amount: 499_500,
                pool_index: 2,
                uncompressed: false,
                post_quantum: false,
                asset_index: 1,
            },
        ];
        let outputs = vec![Output {
            pool: 2,
            amount: 1_000,
            asset_index: 1,
            t_size: P2PKH_OUTPUT_SIZE,
        }];

        let selection = select_notes(&notes, &outputs, 5_000, InputPricing::BEFORE_NU8, false, false, 0, ALL_CHANGE_POOLS, false)
            .expect("ZSA transfer should be selectable");

        // One ZEC spend pairs with ZEC change. The ZSA spend needs one
        // recipient output and one asset-change output, so it costs two more
        // actions: 3 actions total.
        assert_eq!(selection.inputs.len(), 2);
        assert_eq!(selection.fee, 15_000);
    }

    #[test]
    fn test_privacy_uses_fee_to_break_change_pool_tie() {
        let ctx = Context {
            notes: &[],
            n_assets: 1,
            asset_output_amounts: vec![40_000],
            output_amounts: [40_000, 0, 0, 0],
            n_outputs: [2, 0, 0, 0],
            t_out_size: 2 * P2PKH_OUTPUT_SIZE,
            orchard_asset_outputs: vec![0],
            f_unit: 5_000,
            pricing: InputPricing::BEFORE_NU8,
            migration: false,
            recipient_pays_fee: false,
            first_recipient_amount: 0,
            change_pools: ALL_CHANGE_POOLS,
            sapling_closed: false,
            first_recipient_in_sapling: false,
        };
        let state = State {
            asset_sums: vec![100_000],
            balance: [-40_000, 20_000, 0, 0],
            n_inputs: [2, 1, 0, 0],
            t_in_size: 2 * super::super::fee::P2PKH_INPUT_SIZE,
            legacy_inputs: 2,
            spends_post_quantum: false,
            pq_in_size: 0,
            orchard_asset_inputs: vec![0],
            tin: 80_000,
            tout: 40_000,
            selected: vec![],
        };

        // Transparent and Sapling change both have turnstile 140_000.
        // Sapling change costs 20_000, versus 25_000 for transparent.
        let (turnstile, change_pool) = evaluate_privacy(&state, &ctx);
        assert_eq!(turnstile, 140_000);
        assert_eq!(change_pool, 1);
        assert_eq!(fee_for_change_pool(&state, &ctx, change_pool), 20_000);
    }

    #[test]
    fn a_change_pool_mask_restricts_the_choice_and_prices_the_chosen_pool() {
        // Same state as the tie-break test: Sapling change would be the
        // cheapest; with only Orchard allowed, Orchard is chosen and its
        // own fee is the one reported.
        let ctx = Context {
            notes: &[],
            n_assets: 1,
            asset_output_amounts: vec![40_000],
            output_amounts: [40_000, 0, 0, 0],
            n_outputs: [2, 0, 0, 0],
            t_out_size: 2 * P2PKH_OUTPUT_SIZE,
            orchard_asset_outputs: vec![0],
            f_unit: 5_000,
            pricing: InputPricing::BEFORE_NU8,
            migration: false,
            recipient_pays_fee: false,
            first_recipient_amount: 0,
            change_pools: 1 << 2,
            sapling_closed: false,
            first_recipient_in_sapling: false,
        };
        let state = State {
            asset_sums: vec![100_000],
            balance: [-40_000, 20_000, 0, 0],
            n_inputs: [2, 1, 0, 0],
            t_in_size: 2 * super::super::fee::P2PKH_INPUT_SIZE,
            legacy_inputs: 2,
            spends_post_quantum: false,
            pq_in_size: 0,
            orchard_asset_inputs: vec![0],
            tin: 80_000,
            tout: 40_000,
            selected: vec![],
        };
        let (_, change_pool) = evaluate_privacy(&state, &ctx);
        assert_eq!(change_pool, 2);
        assert_ne!(
            fee_for_change_pool(&state, &ctx, 2),
            fee_for_change_pool(&state, &ctx, 1),
            "the masked-out pool would have been priced differently"
        );
    }

    #[test]
    fn test_equal_privacy_bound_can_improve_fee() {
        assert!(bound_can_beat(100, 100));
        assert!(is_better_solution(100, 10, 100, 20));
        assert!(!is_better_solution(101, 5, 100, 20));
    }

    #[test]
    fn test_source_restriction_only_uses_supplied_pool() {
        // Caller has already masked out every pool except Orchard (pool 2), so
        // the solver only ever sees Orchard candidates and must fund from them.
        let notes = vec![
            Note {
                pool: 2,
                amount: 400_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 2,
                amount: 300_000,
                pool_index: 1,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
        ];
        let outputs = vec![Output {
            pool: 1,
            amount: 250_000,
            asset_index: 0,
            t_size: P2PKH_OUTPUT_SIZE,
        }];

        let sel = select_notes(&notes, &outputs, 5_000, InputPricing::BEFORE_NU8, false, false, 0, ALL_CHANGE_POOLS, false)
            .expect("Orchard-only inputs should fund a Sapling output");

        assert!(
            sel.inputs.iter().all(|n| n.pool == 2),
            "every selected note must come from the supplied Orchard pool",
        );
        let total_input: u64 = sel.inputs.iter().map(|n| n.amount).sum();
        assert!(total_input >= 250_000 + sel.fee);
    }

    #[test]
    fn test_multi_output_multi_pool_selection() {
        // Outputs land in two different pools; a single large Orchard note must
        // cover both plus the fee, with change assigned to some pool.
        let notes = vec![
            Note {
                pool: 2,
                amount: 5_000_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 1,
                amount: 50_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
        ];
        let outputs = vec![
            Output {
                pool: 1,
                amount: 700_000,
                asset_index: 0,
                t_size: P2PKH_OUTPUT_SIZE,
            },
            Output {
                pool: 2,
                amount: 300_000,
                asset_index: 0,
                t_size: P2PKH_OUTPUT_SIZE,
            },
        ];

        let sel = select_notes(&notes, &outputs, 5_000, InputPricing::BEFORE_NU8, false, false, 0, ALL_CHANGE_POOLS, false)
            .expect("should fund both outputs");

        let total_input: u64 = sel.inputs.iter().map(|n| n.amount).sum();
        let total_output: u64 = outputs.iter().map(|o| o.amount).sum();
        assert!(total_input >= total_output + sel.fee);
        assert!((0..N_POOLS as u8).contains(&sel.change_pool));
    }

    #[test]
    fn test_all_notes_still_insufficient_returns_none() {
        // Even spending every note cannot reach the target: no solution exists.
        let notes = vec![
            Note {
                pool: 2,
                amount: 100_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
            Note {
                pool: 1,
                amount: 100_000,
                pool_index: 0,
                uncompressed: false,
                post_quantum: false,
                asset_index: 0,
            },
        ];
        let outputs = vec![Output {
            pool: 2,
            amount: 1_000_000,
            asset_index: 0,
            t_size: P2PKH_OUTPUT_SIZE,
        }];

        assert!(select_notes(&notes, &outputs, 5_000, InputPricing::BEFORE_NU8, false, false, 0, ALL_CHANGE_POOLS, false).is_none());
    }

    fn zec(pool: u8, amount: u64) -> Note {
        Note {
            pool,
            amount,
            pool_index: 0,
            uncompressed: false,
            post_quantum: false,
            asset_index: 0,
        }
    }

    fn pay(pool: u8, amount: u64) -> Output {
        Output {
            pool,
            amount,
            asset_index: 0,
            t_size: P2PKH_OUTPUT_SIZE,
        }
    }

    /// What `sel` adds to the Sapling pool: outputs and change, less spends.
    fn sapling_deposit(sel: &Selection, outputs: &[Output], recipient_pays_fee: bool) -> i64 {
        let sum = |pool: Option<u8>| -> i64 {
            let of_pool = |p: u8| pool.is_none_or(|pool| pool == p);
            let paid: u64 = outputs.iter().filter(|o| of_pool(o.pool)).map(|o| o.amount).sum();
            let spent: u64 = sel.inputs.iter().filter(|n| of_pool(n.pool)).map(|n| n.amount).sum();
            paid as i64 - spent as i64
        };
        let fee = sel.fee as i64;
        let mut deposit = sum(Some(1));
        if recipient_pays_fee && outputs[0].pool == 1 {
            deposit -= fee;
        }
        if sel.change_pool == 1 {
            deposit += -sum(None) - if recipient_pays_fee { 0 } else { fee };
        }
        deposit
    }

    /// From NU8 a Sapling address can only be paid from Sapling notes.
    #[test]
    fn a_closed_sapling_pool_takes_nothing_from_other_pools() {
        let select = |notes: &[Note], outputs: &[Output], closed| {
            select_notes(notes, outputs, 1_000, InputPricing::BEFORE_NU8, false, false, 0, ALL_CHANGE_POOLS, closed)
        };
        let outputs = [pay(1, 100_000)];
        for other in [0, 2, 3] {
            let notes = [zec(other, 1_000_000)];
            assert!(select(&notes, &outputs, false).is_some());
            assert!(select(&notes, &outputs, true).is_none(), "from pool {other}");
            // A little Sapling does not let the rest in.
            let notes = [zec(other, 1_000_000), zec(1, 50_000)];
            assert!(select(&notes, &outputs, true).is_none());
        }
        // Enough Sapling pays it, whatever else the wallet holds.
        let notes = [zec(3, 1_000_000), zec(1, 150_000)];
        let sel = select(&notes, &outputs, true).unwrap();
        assert!(!sel.per_pool_indices[1].is_empty());
        assert!(sapling_deposit(&sel, &outputs, false) <= 0);
        // Another pool may pay the fee when Sapling covers the amount alone.
        let notes = [zec(3, 1_000_000), zec(1, 100_000)];
        let sel = select(&notes, &outputs, true).unwrap();
        assert_eq!(sapling_deposit(&sel, &outputs, false), 0);
        // Sapling still leaves freely, and takes its own change back.
        let notes = [zec(1, 1_000_000)];
        assert!(select(&notes, &[pay(3, 100_000)], true).is_some());
        assert!(select(&notes, &[pay(0, 100_000)], true).is_some());
    }

    /// The fee taken off a Sapling recipient leaves that much less to fund.
    #[test]
    fn a_sapling_recipient_paying_the_fee_is_funded_by_its_own_amount() {
        let notes = [zec(1, 100_000)];
        let outputs = [pay(1, 100_000)];
        let sel =
            select_notes(&notes, &outputs, 1_000, InputPricing::BEFORE_NU8, false, true, 100_000, ALL_CHANGE_POOLS, true)
                .unwrap();
        assert_eq!(sapling_deposit(&sel, &outputs, true), -(sel.fee as i64));
    }

    /// Over many wallets: a selection under the rule never adds to Sapling,
    /// and one is refused only when the Sapling notes held do not cover the
    /// Sapling outputs.
    #[test]
    fn the_sapling_rule_holds_for_every_mix_of_pools() {
        let amounts = [0u64, 40_000, 130_000];
        let (mut paid, mut refused) = (0, 0);
        for holdings in 0..3usize.pow(4) {
            let notes: Vec<Note> = (0..4u32)
                .map(|p| zec(p as u8, amounts[holdings / 3usize.pow(p) % 3]))
                .filter(|n| n.amount > 0)
                .collect();
            let held: u64 = notes.iter().filter(|n| n.pool == 1).map(|n| n.amount).sum();
            for (to, recipient_pays_fee) in (0..4).flat_map(|to| [(to, false), (to, true)]) {
                let outputs = [pay(to, 90_000), pay(1, 20_000)];
                let owed: u64 = outputs.iter().filter(|o| o.pool == 1).map(|o| o.amount).sum();
                let select = |closed| {
                    select_notes(
                        &notes,
                        &outputs,
                        1_000,
                        InputPricing::BEFORE_NU8,
                        false,
                        recipient_pays_fee,
                        90_000,
                        ALL_CHANGE_POOLS,
                        closed,
                    )
                };
                match select(true) {
                    Some(sel) => {
                        assert!(sapling_deposit(&sel, &outputs, recipient_pays_fee) <= 0);
                        paid += 1;
                    }
                    None if select(false).is_some() => {
                        assert!(held < owed, "refused with {held} held for {owed}");
                        refused += 1;
                    }
                    None => {}
                }
            }
        }
        assert!(paid > 50 && refused > 50, "paid {paid}, refused {refused}");
    }
}
