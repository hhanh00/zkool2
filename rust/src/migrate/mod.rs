//! Note migration: moving a wallet's ZEC from one shielded pool to another
//! (Orchard to Ironwood, Sapling to Ironwood, …), or splitting one pool's
//! notes into standard denominations ahead of a later move.
//!
//! The migration runs as a sequence of tasks. [`state`] observes the wallet,
//! [`plan`] decides what to do next (purely, from that observation alone),
//! [`task`] is the vocabulary of things that can be done, and [`exec`] does
//! them. This module holds the pool pair and the denomination arithmetic
//! they share.

pub mod exec;
pub mod plan;
pub mod state;
pub mod step;
pub mod task;

/// Transparent, Sapling, Orchard and Ironwood, by pool index.
pub const POOL_NAMES: [&str; 4] = ["Transparent", "Sapling", "Orchard", "Ironwood"];

/// The display name of a pool index.
pub fn pool_name(pool: u8) -> &'static str {
    POOL_NAMES.get(pool as usize).copied().unwrap_or("Unknown")
}

/// Which pool a migration moves notes out of, and which it moves them into.
///
/// Both are shielded pool indices (1 Sapling, 2 Orchard, 3 Ironwood). When
/// they are equal the run is split-only: it denominates the pool's notes for
/// a later move and makes no hop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolPair {
    pub source: u8,
    pub destination: u8,
}

impl PoolPair {
    /// The pair the migration was built for, and the default of the
    /// GraphQL `stepMigration`.
    pub const ORCHARD_TO_IRONWOOD: PoolPair = PoolPair {
        source: 2,
        destination: 3,
    };

    pub fn new(source: u8, destination: u8) -> Self {
        Self {
            source,
            destination,
        }
    }

    /// A split-only run: denominate the source pool, never hop.
    pub fn is_split_only(&self) -> bool {
        self.source == self.destination
    }

    /// Why this pair cannot run at a height where Ironwood is (or is not)
    /// active, or `None` if it can.
    ///
    /// Transparent is never a side: a transparent input publishes its address
    /// and amount, and a transparent output deshields, so denominating and
    /// pacing would protect nothing. Ironwood retires Orchard as a
    /// destination, and does not exist before it activates. NU8 closes
    /// Sapling to value from other pools (`sapling_closed`).
    pub fn unavailable(&self, ironwood_active: bool, sapling_closed: bool) -> Option<String> {
        for pool in [self.source, self.destination] {
            if !(1..=3).contains(&pool) {
                return Some(format!(
                    "{} is not a shielded pool the migration can use",
                    pool_name(pool)
                ));
            }
        }
        if ironwood_active && self.destination == 2 && !self.is_split_only() {
            return Some(
                "Orchard no longer accepts migrated notes now that Ironwood is active".into(),
            );
        }
        if sapling_closed && self.destination == 1 && !self.is_split_only() {
            return Some("Sapling no longer accepts migrated notes now that NU8 is active".into());
        }
        if !ironwood_active && (self.source == 3 || self.destination == 3) {
            return Some("Ironwood is not active yet".into());
        }
        None
    }
}

/// Minimum spendable chunk: 100 logical actions at `cost_per_action`
/// (500,000 zats at the legacy fee, 100,000 after ZIP 2009). Below this
/// threshold, non-SD notes are left alone — splitting them would cost more
/// in fees than the value recovered.
pub const fn min_sd(cost_per_action: u64) -> u64 {
    100 * cost_per_action
}

/// Maximum number of non-SD notes to split in a single transaction.
/// Caps transaction size to avoid oversized bundles that nodes reject.
pub(crate) const MAX_SPLIT_INPUTS: usize = 50;

/// Maximum migration anchor interval specified by the migration protocol.
pub const ANCHOR_BUCKET_SIZE: u32 = 144;

/// Zcash's target block spacing, used to scale the anchor interval to the
/// selected migration speed.
#[cfg(any(feature = "flutter", test))]
const TARGET_BLOCK_SPACING_MS: u64 = 75_000;

/// Fee padding embedded in each standard denomination.
/// Covers the hop's one source input (2 logical actions once padded, with no
/// change) and its one destination output (2 actions, padded) = 4 logical
/// actions at `cost_per_action`, whichever shielded pools the hop joins:
/// 20,000 zats at the legacy fee, 4,000 after ZIP 2009.
///
/// The pad follows the marginal fee, so a note denominated before the
/// ZIP 2009 switch no longer matches [`is_sd`] after it: the migration
/// treats it as an ordinary note and splits it again at the new pad.
pub(crate) const fn sd_fee_pad(cost_per_action: u64) -> u64 {
    4 * cost_per_action
}

/// The leading digits of the standard denominations, largest first: every
/// denomination is one of these times a power of ten, the 1-2-5 series other
/// wallets migrate with too, so their hops and ours look alike.
const SD_DIGITS: [u64; 3] = [5, 2, 1];

/// Decompose a total amount into standard denomination notes with embedded fees.
///
/// Each standard denomination is `m·10^k + P` for `m` in 1, 2, 5, `k ≥ 5`,
/// and P the fee pad `p`: …, 520_000, 220_000, 120_000 at the legacy pad.
///
/// Greedy from largest to smallest, which for a 1-2-5 series takes the
/// fewest notes: a digit 9 becomes 5 + 2 + 2. Returns sparse `(denom, count)`
/// pairs and any leftover below the smallest denomination.
pub fn decompose_to_sd(total: u64, p: u64) -> (Vec<(u64, u8)>, u64) {
    let d_min = 10u64.pow(5) + p; // 120_000 at the legacy pad
    let k_min = 5u32;
    let k_max = 16u32; // 5·10^15 + P covers 21M ZEC
    let mut result = Vec::new();
    let mut remainder = total;

    for k in (k_min..k_max).rev() {
        for m in SD_DIGITS {
            if remainder < d_min {
                return (result, remainder);
            }
            let d = m * 10u64.pow(k) + p;
            let count = (remainder / d) as u8;
            remainder %= d;
            if count > 0 {
                result.push((d, count));
            }
        }
    }

    (result, remainder)
}

/// Check whether `value` is a standard denomination: exactly `m·10^k` for `m`
/// in 1, 2, 5 and `k ≥ 5`. A hop mints its destination note at the pure
/// denomination; source SD notes include an additional fee pad, see
/// [`is_sd`].
pub fn is_pure_sd(value: u64) -> bool {
    value >= 100_000 && value % 100_000 == 0 && {
        let mut x = value / 100_000;
        while x % 10 == 0 {
            x /= 10;
        }
        SD_DIGITS.contains(&x)
    }
}

/// Check whether `value` is a fee-inclusive standard denomination,
/// `m·10^k + p` for the fee pad `p` (120_000, 220_000, 520_000, 1_020_000, …
/// at the legacy pad).
pub fn is_sd(value: u64, p: u64) -> bool {
    value > p && is_pure_sd(value - p)
}

/// Scale the anchor interval to the selected migration speed.
#[cfg(any(feature = "flutter", test))]
pub(crate) fn migration_anchor_bucket_size(mean_delay_ms: u64) -> u32 {
    let blocks =
        mean_delay_ms.saturating_add(TARGET_BLOCK_SPACING_MS - 1) / TARGET_BLOCK_SPACING_MS;
    u32::try_from(blocks)
        .unwrap_or(u32::MAX)
        .clamp(1, ANCHOR_BUCKET_SIZE)
}

/// Return the first migration anchor boundary at or above `height`.
pub(crate) fn next_anchor_bucket_height(height: u32, bucket_size: u32) -> u32 {
    let remainder = height % bucket_size;
    if remainder == 0 {
        height
    } else {
        height.saturating_add(bucket_size - remainder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pay::fee::{LEGACY_COST_PER_ACTION, REDUCED_COST_PER_ACTION};

    /// The legacy fee pad, 20_000: the tests' denominations are m·10^k + 20_000.
    const PAD: u64 = sd_fee_pad(LEGACY_COST_PER_ACTION);

    #[test]
    fn test_is_sd() {
        // PAD = 20_000, so SD = m·10^k + 20_000 for m in 1, 2, 5
        assert!(!is_sd(10_001, PAD)); // not a multiple of 10,000
        assert!(!is_sd(20_001, PAD)); // (20001-20000) % 100000 = 1 ≠ 0
        assert!(is_sd(120_000, PAD)); // 10^5 + 20_000
        assert!(is_sd(1_020_000, PAD)); // 10^6 + 20_000
        assert!(is_sd(10_020_000, PAD)); // 10^7 + 20_000
        assert!(!is_sd(1_000_000, PAD)); // missing +base
        assert!(!is_sd(120_001, PAD)); // (120001-20000) % 100000 = 1 ≠ 0
                                       // Old P=10_000 values are no longer SD
        assert!(!is_sd(110_000, PAD));
        assert!(!is_sd(1_010_000, PAD));
        // The 2 and 5 of each decade.
        assert!(is_sd(220_000, PAD));
        assert!(is_sd(520_000, PAD));
        assert!(is_sd(2_020_000, PAD));
        assert!(is_sd(50_020_000, PAD));
        assert!(!is_sd(320_000, PAD));
        assert!(!is_sd(420_000, PAD));
        assert!(!is_sd(920_000, PAD));
    }

    #[test]
    fn test_is_pure_sd() {
        for v in [
            100_000,
            200_000,
            500_000,
            1_000_000,
            2_000_000,
            5_000_000,
            20_000_000_000,
        ] {
            assert!(is_pure_sd(v), "{v}");
        }
        for v in [0, 50_000, 300_000, 400_000, 700_000, 1_100_000, 2_500_000] {
            assert!(!is_pure_sd(v), "{v}");
        }
    }

    /// Each decade takes at most three notes: 9 = 5 + 2 + 2.
    #[test]
    fn test_decompose_takes_the_fewest_notes() {
        let p = 0;
        let (pairs, leftover) = decompose_to_sd(900_000, p);
        assert_eq!(pairs, vec![(500_000, 1), (200_000, 2)]);
        assert_eq!(leftover, 0);
        let (pairs, _) = decompose_to_sd(8_800_000, p);
        assert_eq!(
            pairs,
            vec![
                (5_000_000, 1),
                (2_000_000, 1),
                (1_000_000, 1),
                (500_000, 1),
                (200_000, 1),
                (100_000, 1)
            ]
        );
        for digit in 1..=9u64 {
            let (pairs, leftover) = decompose_to_sd(digit * 100_000, p);
            let notes: u64 = pairs.iter().map(|&(_, c)| c as u64).sum();
            assert!(notes <= 3, "{digit}: {pairs:?}");
            assert_eq!(leftover, 0);
        }
    }

    /// After ZIP 2009 the pad is 4_000: the new denominations are
    /// m·10^k + 4_000, and a note padded at the legacy fee is no longer one.
    #[test]
    fn test_pad_follows_the_marginal_fee() {
        let pad = sd_fee_pad(REDUCED_COST_PER_ACTION);
        assert_eq!(pad, 4_000);
        assert_eq!(min_sd(REDUCED_COST_PER_ACTION), 100_000);
        assert!(is_sd(104_000, pad));
        assert!(is_sd(1_004_000, pad));
        assert!(!is_sd(120_000, pad), "a legacy-pad note is re-split");
        let (pairs, leftover) = decompose_to_sd(550_000, pad);
        assert_eq!(pairs, vec![(504_000, 1)]);
        assert_eq!(leftover, 46_000);
    }

    #[test]
    fn test_pair_validity_across_activation() {
        let pair = |s, d| PoolPair::new(s, d);
        // After Ironwood: anything shielded, except into Orchard.
        assert!(pair(2, 3).unavailable(true, false).is_none());
        assert!(pair(1, 3).unavailable(true, false).is_none());
        assert!(pair(3, 1).unavailable(true, false).is_none());
        assert!(pair(2, 1).unavailable(true, false).is_none());
        assert!(pair(1, 2).unavailable(true, false).is_some());
        assert!(pair(3, 2).unavailable(true, false).is_some());
        // Split-only Orchard is still a split, not a move into Orchard.
        assert!(pair(2, 2).unavailable(true, false).is_none());
        // Before Ironwood: Sapling and Orchard only.
        assert!(pair(1, 2).unavailable(false, false).is_none());
        assert!(pair(2, 1).unavailable(false, false).is_none());
        assert!(pair(1, 1).unavailable(false, false).is_none());
        assert!(pair(2, 3).unavailable(false, false).is_some());
        assert!(pair(3, 3).unavailable(false, false).is_some());
        // From NU8 nothing moves into Sapling; its own split still runs, and
        // it can be left.
        assert!(pair(3, 1).unavailable(true, true).is_some());
        assert!(pair(2, 1).unavailable(true, true).is_some());
        assert!(pair(1, 1).unavailable(true, true).is_none());
        assert!(pair(1, 3).unavailable(true, true).is_none());
        assert!(pair(2, 3).unavailable(true, true).is_none());
        // Never transparent, on either side.
        for active in [false, true] {
            assert!(pair(0, 3).unavailable(active, false).is_some());
            assert!(pair(1, 0).unavailable(active, false).is_some());
            assert!(pair(0, 0).unavailable(active, false).is_some());
            assert!(pair(4, 1).unavailable(active, false).is_some());
        }
    }

    #[test]
    fn test_next_anchor_bucket_height() {
        assert_eq!(next_anchor_bucket_height(0, 144), 0);
        assert_eq!(next_anchor_bucket_height(1, 144), 144);
        assert_eq!(next_anchor_bucket_height(143, 144), 144);
        assert_eq!(next_anchor_bucket_height(144, 144), 144);
        assert_eq!(next_anchor_bucket_height(145, 144), 288);
        assert_eq!(next_anchor_bucket_height(145, 4), 148);
    }

    #[test]
    fn test_migration_anchor_bucket_size() {
        assert_eq!(migration_anchor_bucket_size(60_000), 1);
        assert_eq!(migration_anchor_bucket_size(900_000), 12);
        assert_eq!(migration_anchor_bucket_size(3_600_000), 48);
        assert_eq!(migration_anchor_bucket_size(10_800_000), 144);
        assert_eq!(migration_anchor_bucket_size(u64::MAX), 144);
    }

    #[test]
    fn test_decompose_below_min_denom() {
        // Below d_min (120_000).
        let (pairs, leftover) = decompose_to_sd(10_000, PAD);
        assert!(pairs.is_empty());
        assert_eq!(leftover, 10_000);
    }

    #[test]
    fn test_decompose_zero() {
        let (pairs, leftover) = decompose_to_sd(0, PAD);
        assert!(pairs.is_empty());
        assert_eq!(leftover, 0);
    }

    #[test]
    fn test_decompose_exact_sd() {
        // 120_000 = 10^5 + 20_000.
        let (pairs, leftover) = decompose_to_sd(120_000, PAD);
        assert_eq!(pairs, vec![(120_000, 1)]);
        assert_eq!(leftover, 0);
    }

    #[test]
    fn test_decompose_multiple() {
        // 2 × 220_000 = 440_000, leftover 60_000: 520_000 does not fit.
        let (pairs, leftover) = decompose_to_sd(500_000, PAD);
        assert_eq!(pairs, vec![(220_000, 2)]);
        assert_eq!(leftover, 60_000);
    }

    #[test]
    fn test_decompose_two_positions() {
        // 1_140_000 → 1×1_020_000 + 1×120_000.
        let (pairs, leftover) = decompose_to_sd(1_140_000, PAD);
        assert_eq!(pairs, vec![(1_020_000, 1), (120_000, 1)]);
        assert_eq!(leftover, 0);
    }

    #[test]
    fn test_decompose_with_remainder() {
        // 130_000 → 1×120_000, leftover 10_000 (below d_min).
        let (pairs, leftover) = decompose_to_sd(130_000, PAD);
        assert_eq!(pairs, vec![(120_000, 1)]);
        assert_eq!(leftover, 10_000);
    }

    /// Round-trip invariant: sum(denom × count) + leftover ≡ original total.
    #[test]
    fn test_decompose_round_trip() {
        let cases = &[0, 10_000, 120_000, 500_000, 1_140_000, 130_000, 5_000_000];
        for &total in cases {
            let (pairs, leftover) = decompose_to_sd(total, PAD);
            let represented: u64 = pairs.iter().map(|&(d, c)| d * c as u64).sum();
            assert_eq!(
                represented + leftover,
                total,
                "round-trip failed for total={total}"
            );
        }
    }
}
