//! Pure decision logic for the migration pipeline.
//!
//! Nothing here performs I/O. Every function is a total function of its
//! arguments, so what the migration decides to do can be unit-tested without
//! a wallet, a chain, or a clock.

use crate::pay::fee::{FeeManager, InputPricing};

use super::state::{MigrationState, NoteRef};
use super::task::{MigrationTask, Pacing};
use super::{decompose_to_sd, min_sd, next_anchor_bucket_height, sd_fee_pad, MAX_SPLIT_INPUTS};

/// Plan the standard-denomination outputs of one split transaction, a
/// self-send within `pool`.
///
/// `total` is the summed value of the preselected non-SD inputs, `num_inputs`
/// how many notes they are, `cost_per_action` the marginal fee the split
/// pays and pads its denominations with. `ironwood_active` selects how an
/// Orchard bundle is priced: once Ironwood is active its V3 bundle cannot
/// pair a spend with an output, so actions are `spends + outputs`. Returns
/// sparse `(denom, count)` pairs, largest denomination first.
///
/// An empty result means no split is worth broadcasting — either `total` is
/// below [`min_sd`], or the fee cannot be covered by the change left over
/// after denominating. Callers should treat `plan_split(..).is_empty()` as
/// the authoritative "is a split available?" predicate rather than
/// re-deriving one, so that what is displayed and what is executed cannot
/// disagree.
///
/// The plan is exact rather than an estimate: [`split_fee`] mirrors what
/// `plan_transaction` builds for a migration self-send — one input per note,
/// one output per denomination, plus a change output, all in `pool` — so
/// `fee()` is the fee the transaction will actually pay.
pub fn plan_split(
    total: u64,
    num_inputs: u64,
    pool: u8,
    cost_per_action: u64,
    ironwood_active: bool,
) -> Vec<(u64, u8)> {
    // Below this, splitting costs more in fees than the value it recovers.
    if total < min_sd(cost_per_action) {
        return Vec::new();
    }

    // Denominate what is left once the fee is set aside, and check that the
    // change covers the fee those outputs cost. The reserve only grows, by at
    // least one action each time, so this ends: with outputs whose change
    // pays for them, or with none. Setting the fee aside rather than dropping
    // the smallest output matters with a 1-2-5 series, where the smallest may
    // be the only one: 550_000 is a single 520_000, and dropping it would
    // leave nothing to split, where denominating 550_000 less the fee still
    // splits.
    let pad = sd_fee_pad(cost_per_action);
    let mut reserve = 0;
    loop {
        let (digits, _) = decompose_to_sd(total.saturating_sub(reserve), pad);
        let outputs: u64 = digits.iter().map(|&(_, c)| c as u64).sum();
        if outputs == 0 {
            return Vec::new();
        }
        let fee = split_fee(num_inputs, outputs, pool, cost_per_action, ironwood_active);
        if fee <= total - planned_value(&digits) {
            return digits;
        }
        reserve = fee;
    }
}

/// The split `s` would broadcast next: its capped non-SD inputs, planned in
/// the source pool. Empty when no split is worth making.
pub fn split_for(s: &MigrationState) -> Vec<(u64, u8)> {
    plan_split(
        s.split_input_total(),
        s.capped_non_sd().len() as u64,
        s.pair.source,
        s.cost_per_action,
        s.ironwood_active,
    )
}

/// The fee of a split with `num_inputs` notes and `num_outputs`
/// denominations, plus its change, priced as [`plan_split`] prices it.
fn split_fee(
    num_inputs: u64,
    num_outputs: u64,
    pool: u8,
    cost_per_action: u64,
    ironwood_active: bool,
) -> u64 {
    // A migration moves shielded notes only: no transparent input to price.
    let mut fm = FeeManager {
        migration: ironwood_active,
        ..FeeManager::new(cost_per_action, InputPricing::BEFORE_NU8)
    };
    for _ in 0..num_inputs {
        fm.add_input(pool);
    }
    for _ in 0..=num_outputs {
        fm.add_output(pool);
    }
    fm.fee()
}

/// What the rest of a run is expected to do and cost, from one snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Estimate {
    pub splits: u32,
    pub split_fees: u64,
    pub hops: u32,
    pub hop_fees: u64,
    /// What the hops mint into the destination pool.
    pub moved: u64,
    /// What stays in the source unsplit: too little to be worth a split.
    pub left_behind: u64,
}

impl Estimate {
    pub fn fees(&self) -> u64 {
        self.split_fees + self.hop_fees
    }
}

/// Simulate the rest of the run from `s` without building anything.
///
/// Splits are planned the way [`next_task`] plans them — the largest
/// [`MAX_SPLIT_INPUTS`] unsplit notes at a time, by [`plan_split`] — and each
/// split's change joins the notes the next one may take. Then every standard
/// denomination, already in the source or minted by a split, hops at the fee
/// pad it carries. A split-only run stops after the splits.
///
/// Exact at the snapshot's fee for one split and its hops; an estimate past
/// that, since the per-action fee can change during a run and notes can
/// arrive or be spent meanwhile. Notes locked by a pending broadcast are not
/// counted: their outputs are not notes yet.
pub fn estimate(s: &MigrationState) -> Estimate {
    let mut e = Estimate::default();
    if s.pair.unavailable(s.ironwood_active, s.sapling_closed).is_some() {
        return e;
    }
    let pool = s.pair.source;
    let cost = s.cost_per_action;
    let pad = sd_fee_pad(cost);

    let mut unsplit: Vec<u64> = s.source_non_sd.iter().map(|n| n.value).collect();
    let mut denominations: Vec<u64> = s.source_sd.iter().map(|n| n.value).collect();
    loop {
        unsplit.sort_unstable_by(|a, b| b.cmp(a));
        let take = unsplit.len().min(MAX_SPLIT_INPUTS);
        let total: u64 = unsplit[..take].iter().sum();
        let digits = plan_split(total, take as u64, pool, cost, s.ironwood_active);
        if digits.is_empty() {
            break;
        }
        let outputs: u64 = digits.iter().map(|&(_, c)| c as u64).sum();
        let fee = split_fee(take as u64, outputs, pool, cost, s.ironwood_active);
        unsplit.drain(..take);
        let change = total - planned_value(&digits) - fee;
        if change > 0 {
            unsplit.push(change);
        }
        for &(denom, count) in &digits {
            denominations.extend(std::iter::repeat_n(denom, count as usize));
        }
        e.splits += 1;
        e.split_fees += fee;
    }
    e.left_behind = unsplit.iter().sum();

    if !s.pair.is_split_only() {
        for value in denominations {
            e.hops += 1;
            e.hop_fees += pad;
            e.moved += value - pad;
        }
    }
    e
}

/// Total value of a split plan's outputs.
pub fn planned_value(digits: &[(u64, u8)]) -> u64 {
    digits.iter().map(|&(d, c)| d * c as u64).sum()
}

/// Decide the migration's next step.
///
/// Pure: a total function of observed wallet state and driver pacing. This is
/// the single authority on what the migration will do — the UI phase, the
/// loop's termination, and the action actually executed all derive from it,
/// so they cannot contradict each other. Previously a separate predicate
/// guessed at the same question and could disagree, which is how a wallet
/// could be told "splitting" forever while no split was ever built.
pub fn next_task(s: &MigrationState, p: &Pacing) -> MigrationTask {
    // A pair the chain no longer allows (Orchard as a destination once
    // Ironwood activates) ends the run; it is never retargeted.
    if let Some(reason) = s.pair.unavailable(s.ironwood_active, s.sapling_closed) {
        return MigrationTask::Unavailable { reason };
    }

    let split = split_for(s);

    // Terminal first: a finished migration reports completion immediately
    // rather than sleeping through one more delay. A split-only run is
    // finished once nothing is left to split: its SD notes wait for a later
    // run to move them.
    // Not while its own last broadcast is unmined, though: that
    // transaction's outputs are not notes yet, so an empty-looking wallet
    // may only be waiting for them.
    if split.is_empty() && (s.pair.is_split_only() || s.source_sd.is_empty()) {
        if p.awaiting_confirmation(s) {
            return MigrationTask::WaitConfirmation;
        }
        return MigrationTask::Done;
    }

    // Pace the cycle, and never act twice in the same block.
    let acted_this_block = p.last_action_height.is_some_and(|h| s.tip_height <= h);
    if !p.delay_served || acted_this_block {
        return MigrationTask::WaitDelay {
            ms: p.sampled_delay_ms,
        };
    }

    if !split.is_empty() {
        return MigrationTask::Split {
            inputs: s.capped_non_sd().iter().map(|n| n.id).collect(),
            outputs: split,
        };
    }

    // The hop. Every migrating wallet prepares against the same shared anchor, so
    // the transaction may only be built once the wallet is synced onto a
    // bucket boundary and the note is witnessed there.
    match boundary_state(s.tip_height, s.checkpoint_height, s.anchor_bucket_size) {
        BoundaryState::At { anchor } => match pick_sd(&s.sd_spendable_at(anchor)) {
            Some(note) => MigrationTask::Migrate {
                note: note.id,
                // The note's value embeds the fee pad to pay for this hop;
                // the Ironwood output is the pure denomination.
                amount: note.value - sd_fee_pad(s.cost_per_action),
                anchor,
            },
            // On a boundary, but no SD note is witnessed there. Aim past it.
            None => MigrationTask::WaitBoundary {
                target: next_anchor_bucket_height(anchor.saturating_add(1), s.anchor_bucket_size),
            },
        },
        // Not on a boundary. The planner does not sync: the run syncs the
        // wallet onto `target` once the chain reaches it.
        BoundaryState::Waiting { target } => MigrationTask::WaitBoundary { target },
    }
}

/// Pick which SD note to migrate: the largest commitment, which is a
/// deterministic but chain-ordered choice rather than a predictable one.
fn pick_sd<'a>(spendable: &[&'a NoteRef]) -> Option<&'a NoteRef> {
    spendable
        .iter()
        .max_by(|a, b| {
            let a_cmx = a.cmx.as_deref().unwrap_or(&[]);
            let b_cmx = b.cmx.as_deref().unwrap_or(&[]);
            a_cmx.cmp(b_cmx)
        })
        .copied()
}

/// Where the wallet stands relative to the anchor boundary a hop needs.
///
/// Two outcomes, deliberately: either the wallet is sitting on a boundary and
/// the transaction can be prepared, or it is not and the caller is told which
/// height it is waiting for. Nothing blocks here and no state is held across
/// the wait — the caller comes back and asks again, so a missed boundary, a
/// sync landing late, or a restart all resolve by re-asking rather than by
/// unwinding a loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryState {
    /// The wallet is synced onto `anchor`; a hop may be prepared here.
    At { anchor: u32 },
    /// Not there. Wait for `target` to become the chain tip.
    Waiting { target: u32 },
}

/// The next boundary the wallet could land on.
///
/// Takes the later of the tip and the wallet so the target is never a
/// boundary already behind us.
pub fn initial_boundary(tip: u32, wallet_height: u32, bucket_size: u32) -> u32 {
    next_anchor_bucket_height(tip.max(wallet_height), bucket_size)
}

/// Classify the wallet against the anchor discipline.
pub fn boundary_state(tip: u32, checkpoint: u32, bucket_size: u32) -> BoundaryState {
    if checkpoint.is_multiple_of(bucket_size) {
        BoundaryState::At { anchor: checkpoint }
    } else {
        BoundaryState::Waiting {
            target: initial_boundary(tip, checkpoint, bucket_size),
        }
    }
}

/// The phase to show the user, derived from the same `plan_split` the
/// executor uses, so the display cannot claim work that will not happen.
pub fn phase(s: &MigrationState) -> &'static str {
    if s.pair.unavailable(s.ironwood_active, s.sapling_closed).is_some() {
        "unavailable"
    } else if !split_for(s).is_empty() {
        "splitting"
    } else if !s.pair.is_split_only() && !s.source_sd.is_empty() {
        "migrating"
    } else {
        "complete"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrate::PoolPair;
    use crate::pay::fee::LEGACY_COST_PER_ACTION;

    /// The tests price everything at the legacy fee: denominations are
    /// m·10^k + 20_000 and the minimum chunk is 500_000.
    const COST: u64 = LEGACY_COST_PER_ACTION;

    /// Value of one output count in a plan, 0 if the denomination is absent.
    fn count_of(digits: &[(u64, u8)], denom: u64) -> u8 {
        digits
            .iter()
            .find(|&&(d, _)| d == denom)
            .map(|&(_, c)| c)
            .unwrap_or(0)
    }

    fn note(id: u32, value: u64, height: u32) -> NoteRef {
        NoteRef {
            id,
            height,
            value,
            cmx: Some(vec![id as u8; 32]),
            has_checkpoint: true,
        }
    }

    /// A wallet migrating Orchard to Ironwood with `non_sd` unsplit notes and
    /// `sd` denominated ones, synced to a checkpoint sitting exactly on an
    /// anchor boundary, with Ironwood active.
    fn state(non_sd: &[u64], sd: &[u64]) -> MigrationState {
        state_for(PoolPair::ORCHARD_TO_IRONWOOD, non_sd, sd)
    }

    /// [`state`] for any pool pair.
    fn state_for(pair: PoolPair, non_sd: &[u64], sd: &[u64]) -> MigrationState {
        let mut id = 0;
        let mut mk = |values: &[u64]| {
            values
                .iter()
                .map(|&v| {
                    id += 1;
                    note(id, v, 100)
                })
                .collect::<Vec<_>>()
        };
        MigrationState {
            pair,
            ironwood_active: true,
            sapling_closed: false,
            tip_height: 288,
            checkpoint_height: 288,
            anchor_bucket_size: 144,
            cost_per_action: COST,
            source_non_sd: mk(non_sd),
            source_locked: vec![],
            source_sd: mk(sd),
            destination_sd_count: 0,
            own_address: "addr".into(),
        }
    }

    /// Pacing for a cycle whose delay and sync are already behind it.
    fn ready() -> Pacing {
        Pacing {
            sampled_delay_ms: 1000,
            last_action_height: None,
            delay_served: true,
            pending: vec![],
        }
    }

    #[test]
    fn test_initial_boundary_never_aims_behind_the_wallet() {
        assert_eq!(initial_boundary(200, 100, 144), 288);
        // Wallet ahead of the observed tip: aim past the wallet, not the tip.
        assert_eq!(initial_boundary(100, 200, 144), 288);
        // Already exactly on one.
        assert_eq!(initial_boundary(288, 288, 144), 288);
    }

    #[test]
    fn test_boundary_state_two_outcomes() {
        assert_eq!(
            boundary_state(288, 288, 144),
            BoundaryState::At { anchor: 288 },
        );
        assert_eq!(
            boundary_state(200, 150, 144),
            BoundaryState::Waiting { target: 288 },
        );
    }

    /// A boundary that went by unobserved must never be prepared against:
    /// its tree state is no longer the one other wallets are using.
    #[test]
    fn test_boundary_never_targets_a_passed_height() {
        for bucket in [1u32, 4, 12, 144] {
            for tip in [1u32, 143, 145, 289, 100_001] {
                for checkpoint in [0u32, 1, 143, 288] {
                    if let BoundaryState::Waiting { target } =
                        boundary_state(tip, checkpoint, bucket)
                    {
                        assert!(target.is_multiple_of(bucket), "bucket {bucket}");
                        assert!(target >= tip, "target {target} behind tip {tip}");
                        assert!(target > checkpoint, "target {target} behind wallet");
                    }
                }
            }
        }
    }

    #[test]
    fn test_next_task_done_on_empty_wallet() {
        assert_eq!(next_task(&state(&[], &[]), &ready()), MigrationTask::Done);
    }

    #[test]
    fn test_next_task_done_skips_the_delay() {
        // A finished migration reports completion immediately; it does not
        // sleep one more time first.
        let idle = Pacing {
            delay_served: false,
            ..ready()
        };
        assert_eq!(next_task(&state(&[], &[]), &idle), MigrationTask::Done);
    }

    #[test]
    fn test_next_task_dust_below_threshold_is_done() {
        // Sub-MIN_SD dust is deliberately left in the source rather than being
        // split at a loss.
        assert_eq!(
            next_task(&state(&[100_000], &[]), &ready()),
            MigrationTask::Done
        );
    }

    #[test]
    fn test_next_task_delays_first() {
        let idle = Pacing {
            delay_served: false,
            ..ready()
        };
        assert_eq!(
            next_task(&state(&[550_000], &[]), &idle),
            MigrationTask::WaitDelay { ms: 1000 },
        );
    }

    #[test]
    fn test_next_task_does_not_act_twice_in_one_block() {
        let s = state(&[550_000], &[]);
        let paced = Pacing {
            last_action_height: Some(s.tip_height),
            ..ready()
        };
        assert_eq!(next_task(&s, &paced), MigrationTask::WaitDelay { ms: 1000 },);
    }

    /// Regression: the reported stall. A non-SD total in the dead zone must
    /// yield a Split, not an unactionable state the runner spins on.
    #[test]
    fn test_next_task_splits_in_the_dead_zone() {
        for total in [500_000u64, 550_000, 619_999] {
            match next_task(&state(&[total], &[]), &ready()) {
                MigrationTask::Split { inputs, outputs } => {
                    assert_eq!(inputs, vec![1]);
                    assert!(!outputs.is_empty(), "total {total}");
                }
                other => panic!("total {total} planned {other:?}, expected a split"),
            }
        }
    }

    /// The planner never syncs: a split is planned against whatever
    /// checkpoint the wallet has reached.
    #[test]
    fn test_next_task_splits_without_syncing() {
        let mut s = state(&[550_000], &[]);
        s.checkpoint_height = 200;
        assert!(matches!(
            next_task(&s, &ready()),
            MigrationTask::Split { .. },
        ));
    }

    #[test]
    fn test_next_task_migrates_sd_notes() {
        let s = state(&[], &[120_000, 1_020_000]);
        match next_task(&s, &ready()) {
            MigrationTask::Migrate {
                note,
                amount,
                anchor,
            } => {
                // Largest cmx wins; both notes carry SD_FEE_PAD for this hop.
                assert_eq!(note, 2);
                assert_eq!(amount, 1_020_000 - sd_fee_pad(COST));
                assert_eq!(anchor, 288);
            }
            other => panic!("expected a migrate, got {other:?}"),
        }
    }

    #[test]
    fn test_next_task_splitting_takes_priority_over_migrating() {
        // Splits are O→O and need no anchor, so they run first.
        assert!(matches!(
            next_task(&state(&[550_000], &[120_000]), &ready()),
            MigrationTask::Split { .. },
        ));
    }

    #[test]
    fn test_next_task_waits_for_boundary_off_anchor() {
        let mut s = state(&[], &[120_000]);
        s.checkpoint_height = 300; // 300 % 144 != 0
        assert_eq!(
            next_task(&s, &ready()),
            MigrationTask::WaitBoundary { target: 432 },
        );
    }

    /// With a one-block bucket every height is a boundary, so the old
    /// `ensure!` guarding this was vacuous and a hop could be prepared off
    /// a checkpoint the runner never waited for. The precondition now carries
    /// that discipline instead.
    #[test]
    fn test_next_task_unit_bucket_is_always_on_boundary() {
        let mut s = state(&[], &[120_000]);
        s.anchor_bucket_size = 1;
        s.checkpoint_height = 301;
        s.source_sd[0].height = 300;
        assert!(matches!(
            next_task(&s, &ready()),
            MigrationTask::Migrate { .. }
        ));
    }

    #[test]
    fn test_next_task_waits_when_no_sd_note_is_witnessed() {
        let mut s = state(&[], &[120_000]);
        s.source_sd[0].has_checkpoint = false;
        assert_eq!(
            next_task(&s, &ready()),
            MigrationTask::WaitBoundary { target: 432 },
        );
    }

    #[test]
    fn test_phase_agrees_with_next_task() {
        // The display and the executor read the same plan.
        let cases = [
            (state(&[550_000], &[]), "splitting"),
            (state(&[], &[120_000]), "migrating"),
            (state(&[], &[]), "complete"),
            (state(&[100_000], &[]), "complete"),
        ];
        for (s, expected) in cases {
            assert_eq!(phase(&s), expected);
            let terminal = matches!(next_task(&s, &ready()), MigrationTask::Done);
            assert_eq!(terminal, expected == "complete", "phase {expected}");
        }
    }

    #[test]
    fn test_precondition_rejects_a_spent_input() {
        let s = state(&[550_000], &[]);
        let task = next_task(&s, &ready());
        assert!(task.is_satisfied_by(&s));
        // The split is broadcast and locks its inputs, so they leave the
        // snapshot; replanning must not reuse them.
        let after = state(&[], &[]);
        assert!(!task.is_satisfied_by(&after));
    }

    #[test]
    fn test_precondition_rejects_a_moved_anchor() {
        let s = state(&[], &[120_000]);
        let task = next_task(&s, &ready());
        assert!(task.is_satisfied_by(&s));
        let mut moved = s.clone();
        moved.checkpoint_height = 432; // synced past the planned anchor
        assert!(!task.is_satisfied_by(&moved));
    }

    #[test]
    fn test_plan_split_below_min_sd() {
        // Not worth splitting, however it would decompose.
        assert!(plan_split(min_sd(COST) - 1, 1, 2, COST, true).is_empty());
        assert!(plan_split(400_000, 1, 2, COST, true).is_empty());
        assert!(plan_split(0, 0, 2, COST, true).is_empty());
    }

    /// Regression: a non-SD total anywhere in [MIN_SD, MIN_SD + 120_000) used
    /// to plan zero outputs, because a flat MIN_SD fee reserve was subtracted
    /// before decomposing. With no outputs no split was broadcast, no note was
    /// spent, and the migration loop span forever on an unchanged wallet.
    #[test]
    fn test_plan_split_dead_zone_still_splits() {
        for total in [500_000u64, 510_000, 550_000, 599_999, 619_999] {
            let digits = plan_split(total, 1, 2, COST, true);
            assert!(
                !digits.is_empty(),
                "total {total} planned no outputs — dead zone regression",
            );
            assert!(planned_value(&digits) <= total);
        }
    }

    #[test]
    fn test_plan_split_reported_case() {
        // The user's log was `SD split: [(120000, 4)]` for one 550_000 note;
        // with 2s and 5s it is one 520_000. fee = (1 input + 1 output +
        // 1 change) × 5000 = 15_000, against 30_000 of change.
        let digits = plan_split(550_000, 1, 2, COST, true);
        assert_eq!(digits, vec![(520_000, 1)]);
        assert_eq!(planned_value(&digits), 520_000);
    }

    #[test]
    fn test_plan_split_trims_when_fee_exceeds_change() {
        // 50 dust inputs summing to 550_000: one 520_000 output would cost
        // (50 + 1 + 1) × 5000 = 260_000 against 30_000 of change. The fee is
        // set aside and the rest denominated again, rather than the only
        // output dropped and the split abandoned.
        let digits = plan_split(550_000, 50, 2, COST, true);
        assert_eq!(digits, vec![(220_000, 1)]);
        assert_eq!(count_of(&digits, 520_000), 0, "should have trimmed");
    }

    #[test]
    fn test_plan_split_change_covers_fee() {
        // Whatever it plans, the change must cover the fee it will pay.
        for num_inputs in [1u64, 2, 7, 50] {
            for total in [500_000u64, 620_000, 1_000_000, 12_345_678, 100_000_000] {
                let digits = plan_split(total, num_inputs, 2, COST, true);
                let num_outputs: u64 = digits.iter().map(|&(_, c)| c as u64).sum();
                let remainder = total - planned_value(&digits);

                let mut fm = FeeManager {
                    migration: true,
                    ..FeeManager::new(COST, InputPricing::BEFORE_NU8)
                };
                for _ in 0..num_inputs {
                    fm.add_input(2);
                }
                for _ in 0..num_outputs {
                    fm.add_output(2);
                }
                fm.add_output(2);

                if !digits.is_empty() {
                    assert!(
                        fm.fee() <= remainder,
                        "total {total} / {num_inputs} inputs: fee {} > change {remainder}",
                        fm.fee(),
                    );
                }
            }
        }
    }

    #[test]
    fn test_plan_split_outputs_are_sd() {
        let digits = plan_split(12_345_678, 3, 2, COST, true);
        assert!(!digits.is_empty());
        for &(denom, count) in &digits {
            assert!(
                super::super::is_sd(denom, sd_fee_pad(COST)),
                "{denom} is not a denomination"
            );
            assert!(count > 0, "zero-count denominations should be dropped");
        }
    }

    #[test]
    fn test_plan_split_largest_first() {
        let digits = plan_split(100_000_000, 1, 2, COST, true);
        let denoms: Vec<u64> = digits.iter().map(|&(d, _)| d).collect();
        let mut sorted = denoms.clone();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(denoms, sorted, "trim assumes largest-first ordering");
    }

    /// Right after a split, its input is locked and its outputs are not
    /// notes yet: the wallet looks empty, but the run waits for the block
    /// instead of reporting a migration that never hopped.
    #[test]
    fn test_waits_for_its_own_broadcast_before_finishing() {
        let mut s = state(&[], &[]);
        s.source_locked = vec![7];
        let mut p = ready();
        p.after_effect(s.tip_height, vec![7]);
        assert_eq!(next_task(&s, &p), MigrationTask::WaitConfirmation);

        // Mined and synced: the input is spent, the outputs are notes. The
        // cycle's delay is still owed, so the hop does not follow the
        // split's confirmation at once.
        let mined = state(&[], &[120_000]);
        assert_eq!(next_task(&mined, &p), MigrationTask::WaitDelay { ms: 1000 });
        // Mined, and nothing left: finished.
        assert_eq!(next_task(&state(&[], &[]), &p), MigrationTask::Done);
    }

    /// A note the user locked, or another transaction's input, is not this
    /// run's broadcast and never holds it open.
    #[test]
    fn test_other_locked_notes_do_not_hold_the_run() {
        let mut s = state(&[], &[]);
        s.source_locked = vec![3];
        let mut p = ready();
        p.after_effect(s.tip_height, vec![7]);
        assert_eq!(next_task(&s, &p), MigrationTask::Done);
        assert_eq!(next_task(&s, &ready()), MigrationTask::Done);
    }

    /// Work that is still available goes ahead while the broadcast confirms.
    #[test]
    fn test_pending_broadcast_does_not_block_other_work() {
        let mut s = state(&[], &[120_000]);
        s.source_locked = vec![7];
        let mut p = ready();
        p.pending = vec![7];
        assert!(matches!(next_task(&s, &p), MigrationTask::Migrate { .. }));
    }

    #[test]
    fn test_spends_names_the_locked_notes() {
        let split = MigrationTask::Split {
            inputs: vec![4, 5],
            outputs: vec![(120_000, 1)],
        };
        assert_eq!(split.spends(), vec![4, 5]);
        let hop = MigrationTask::Migrate {
            note: 9,
            amount: 100_000,
            anchor: 288,
        };
        assert_eq!(hop.spends(), vec![9]);
        assert!(MigrationTask::Done.spends().is_empty());
    }

    /// One split of 800_000 into 520_000 + 220_000 at the legacy fee, then
    /// two hops at the 20_000 pad; the change stays behind.
    #[test]
    fn test_estimate_one_split_and_its_hops() {
        let e = estimate(&state(&[800_000], &[]));
        assert_eq!(e.splits, 1);
        // Orchard after Ironwood: 1 input + 2 outputs + change, summed.
        assert_eq!(e.split_fees, 4 * COST);
        assert_eq!(e.hops, 2);
        assert_eq!(e.hop_fees, 2 * sd_fee_pad(COST));
        assert_eq!(e.moved, 700_000);
        assert_eq!(e.left_behind, 800_000 - 740_000 - 4 * COST);
        assert_eq!(e.fees(), e.split_fees + e.hop_fees);
    }

    /// Nothing is lost or invented: what the run moves, leaves and pays adds
    /// up to what the source holds, however many splits it takes.
    #[test]
    fn test_estimate_accounts_for_every_zatoshi() {
        let many: Vec<u64> = (0..120).map(|i| 30_000 + i * 1_000).collect();
        for (non_sd, sd) in [
            (vec![550_000], vec![]),
            (vec![12_345_678, 600_000], vec![120_000, 1_020_000]),
            (many, vec![]),
            (vec![100_000], vec![120_000]),
        ] {
            let s = state(&non_sd, &sd);
            let e = estimate(&s);
            let held: u64 = non_sd.iter().chain(&sd).sum();
            assert_eq!(
                e.moved + e.left_behind + e.fees(),
                held,
                "{non_sd:?} {sd:?}"
            );
            assert!(e.left_behind < min_sd(COST) || e.splits == 0, "{e:?}");
        }
    }

    /// More unsplit notes than one split may take need several splits.
    #[test]
    fn test_estimate_splits_in_chunks() {
        let many: Vec<u64> = vec![60_000; 120];
        let e = estimate(&state(&many, &[]));
        assert!(e.splits >= 3, "{e:?}");
    }

    #[test]
    fn test_estimate_split_only_never_hops() {
        let e = estimate(&state_for(PoolPair::new(1, 1), &[550_000], &[120_000]));
        assert_eq!(e.splits, 1);
        assert_eq!((e.hops, e.hop_fees, e.moved), (0, 0, 0));
    }

    #[test]
    fn test_estimate_of_an_unavailable_pair_is_empty() {
        let mut s = state_for(PoolPair::new(1, 2), &[550_000], &[120_000]);
        s.ironwood_active = true;
        assert_eq!(estimate(&s), Estimate::default());
    }

    #[test]
    fn test_estimate_matches_the_plan() {
        // The first split the estimate counts is the one next_task plans.
        let s = state(&[550_000, 700_000], &[]);
        let MigrationTask::Split { outputs, .. } = next_task(&s, &ready()) else {
            panic!("expected a split");
        };
        let e = estimate(&s);
        let hops: u32 = outputs.iter().map(|&(_, c)| c as u32).sum();
        assert_eq!(e.splits, 1);
        assert_eq!(e.hops, hops);
    }

    /// A split-only run denominates the pool and stops: its SD notes are left
    /// for a later run to move, never hopped.
    #[test]
    fn test_split_only_run_never_hops() {
        let sapling = PoolPair::new(1, 1);
        assert!(matches!(
            next_task(&state_for(sapling, &[550_000], &[]), &ready()),
            MigrationTask::Split { .. },
        ));
        let denominated = state_for(sapling, &[], &[120_000, 1_020_000]);
        assert_eq!(next_task(&denominated, &ready()), MigrationTask::Done);
        assert_eq!(phase(&denominated), "complete");
    }

    #[test]
    fn test_sapling_to_ironwood_hops_a_sapling_note() {
        let s = state_for(PoolPair::new(1, 3), &[], &[120_000]);
        assert_eq!(phase(&s), "migrating");
        match next_task(&s, &ready()) {
            MigrationTask::Migrate {
                note,
                amount,
                anchor,
            } => {
                assert_eq!(note, 1);
                assert_eq!(amount, 100_000);
                assert_eq!(anchor, 288);
            }
            other => panic!("expected a hop, got {other:?}"),
        }
    }

    /// Ironwood activating under an S→O run ends it: Orchard no longer takes
    /// migrated notes, and the run does not pick another destination.
    #[test]
    fn test_activation_ends_a_run_into_orchard() {
        let mut s = state_for(PoolPair::new(1, 2), &[550_000], &[120_000]);
        s.ironwood_active = false;
        let task = next_task(&s, &ready());
        assert!(matches!(task, MigrationTask::Split { .. }));
        assert!(task.is_satisfied_by(&s));

        let mut activated = s.clone();
        activated.ironwood_active = true;
        assert!(
            !task.is_satisfied_by(&activated),
            "nothing is spent once retired"
        );
        assert!(matches!(
            next_task(&activated, &ready()),
            MigrationTask::Unavailable { .. }
        ));
        assert_eq!(phase(&activated), "unavailable");
    }

    /// The pacing delay is not served before reporting an unavailable pair.
    #[test]
    fn test_unavailable_skips_the_delay() {
        let mut s = state_for(PoolPair::new(2, 3), &[550_000], &[]);
        s.ironwood_active = false;
        let idle = Pacing {
            delay_served: false,
            ..ready()
        };
        assert!(matches!(
            next_task(&s, &idle),
            MigrationTask::Unavailable { .. }
        ));
    }

    /// Before Ironwood an Orchard bundle pairs spends with outputs, so an
    /// Orchard split is priced at `max(spends, outputs)`; after it, at their
    /// sum. The builder checks the fee exactly, so the two must not mix.
    #[test]
    fn test_plan_split_prices_orchard_by_activation() {
        let fee_of = |digits: &[(u64, u8)], sum_mode: bool| {
            let mut fm = FeeManager {
                migration: sum_mode,
                ..FeeManager::new(COST, InputPricing::BEFORE_NU8)
            };
            fm.add_input(2);
            for _ in 0..digits.iter().map(|&(_, c)| c as u64).sum::<u64>() {
                fm.add_output(2);
            }
            fm.add_output(2);
            fm.fee()
        };
        // 2 outputs + change from one input: 3 actions before, 4 after.
        let before = plan_split(800_000, 1, 2, COST, false);
        let after = plan_split(800_000, 1, 2, COST, true);
        assert_eq!(before, vec![(520_000, 1), (220_000, 1)]);
        assert_eq!(after, before);
        assert_eq!(fee_of(&before, false), 3 * COST);
        assert_eq!(fee_of(&after, true), 4 * COST);
    }

    #[test]
    fn test_plan_split_in_sapling() {
        let digits = plan_split(12_345_678, 3, 1, COST, true);
        assert!(!digits.is_empty());
        let num_outputs: u64 = digits.iter().map(|&(_, c)| c as u64).sum();
        let mut fm = FeeManager::new(COST, InputPricing::BEFORE_NU8);
        for _ in 0..3 {
            fm.add_input(1);
        }
        for _ in 0..=num_outputs {
            fm.add_output(1);
        }
        assert!(fm.fee() <= 12_345_678 - planned_value(&digits));
    }
}
