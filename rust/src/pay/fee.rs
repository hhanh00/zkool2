use anyhow::Result;
use sqlx::SqliteConnection;
use zcash_primitives::transaction::fees::{
    transparent::InputSize,
    zip317::{self, GRACE_ACTIONS, P2PKH_STANDARD_OUTPUT_SIZE, V7_P2PKH_STANDARD_INPUT_SIZE},
};
use zcash_protocol::{
    consensus::{BlockHeight, NetworkUpgrade, Parameters},
    value::Zatoshis,
};

use crate::api::coin::Network;

/// ZIP 317 marginal fee before ZIP 2009: 5000 zatoshis per logical action.
pub const LEGACY_COST_PER_ACTION: u64 = 5000;

/// ZIP 2009 marginal fee: 1000 zatoshis per logical action.
pub const REDUCED_COST_PER_ACTION: u64 = 1000;

/// Mainnet height from which wallets adopt the ZIP 2009 fee
/// (`FEE_REDUCTION_HEIGHT` in ZIP 317 revision 2).
pub const MAINNET_FEE_REDUCTION_HEIGHT: u32 = 3_590_000;

/// Testnet height from which wallets adopt the ZIP 2009 fee: the Testnet
/// NU7 activation height.
pub const TESTNET_FEE_REDUCTION_HEIGHT: u32 = 4_465_026;

/// Wallet property holding the user's fee-per-action override, in zatoshis.
/// Absent, empty or zero means automatic.
pub const FEE_OVERRIDE_PROP: &str = "fee_per_action";

/// The ZIP 317 marginal fee, in zatoshis per logical action, for a
/// transaction expected to land at `target_height`.
///
/// `override_fee` wins when set: it is the user's setting, and later the
/// value a node reports. Otherwise ZIP 2009's schedule applies: Mainnet and
/// Testnet switch from 5000 to 1000 at their reduction heights, regtest is
/// 1000 at every height like zebra's test-network rule, and the ZSA regtest
/// stays at 5000 because its node fork predates the reduction.
///
/// This is the single place the fee per action is decided: the planner,
/// the builder's fee rule, the dust floors and the migration denominations
/// all read it, so they cannot disagree.
pub fn cost_per_action(network: &Network, target_height: u32, override_fee: Option<u64>) -> u64 {
    if let Some(fee) = override_fee.filter(|fee| *fee > 0) {
        return fee;
    }
    let reduction_height = match network {
        Network::Main => MAINNET_FEE_REDUCTION_HEIGHT,
        Network::Test => TESTNET_FEE_REDUCTION_HEIGHT,
        Network::Regtest(_) => 0,
        Network::ZsaRegtest(_) => return LEGACY_COST_PER_ACTION,
    };
    if target_height >= reduction_height {
        REDUCED_COST_PER_ACTION
    } else {
        LEGACY_COST_PER_ACTION
    }
}

/// The user's fee-per-action override from the wallet properties, if any.
pub async fn fee_override(connection: &mut SqliteConnection) -> Result<Option<u64>> {
    Ok(crate::db::get_prop(connection, FEE_OVERRIDE_PROP)
        .await?
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|fee| *fee > 0))
}

/// [`cost_per_action`] for `target_height`, honouring the wallet's override.
pub async fn resolve_cost_per_action(
    network: &Network,
    connection: &mut SqliteConnection,
    target_height: u32,
) -> Result<u64> {
    let override_fee = fee_override(connection).await?;
    Ok(cost_per_action(network, target_height, override_fee))
}

/// The fee rule the builder checks a plan against: ZIP 317 with the marginal
/// fee the plan was priced at, and the transparent input pricing of
/// [`InputPricing`]. The builder requires the plan's fee to match this rule
/// exactly, so it must be built from the same `cost_per_action`, and
/// `v7_legacy_inputs` must be the number of P2PKH inputs when the
/// transaction is v7, and 0 otherwise.
pub fn fee_rule(cost_per_action: u64, v7_legacy_inputs: usize) -> FeeRule {
    FeeRule {
        cost_per_action,
        v7_legacy_inputs,
    }
}

/// ZIP 317 as zebra 8.0.0-rc.1 enforces it (#1736): the library's rule, with
/// 160 bytes of transparent input per action from NU8, and the 2-byte
/// `TransparentSighashInfo` of each legacy input of a v7 transaction counted.
/// The builder's input sizes leave those 2 bytes out.
pub struct FeeRule {
    cost_per_action: u64,
    v7_legacy_inputs: usize,
}

impl zcash_primitives::transaction::fees::FeeRule for FeeRule {
    type Error = <zip317::FeeRule as zcash_primitives::transaction::fees::FeeRule>::Error;

    fn fee_required<P: Parameters>(
        &self,
        params: &P,
        target_height: BlockHeight,
        transparent_input_sizes: impl IntoIterator<Item = InputSize>,
        transparent_output_sizes: impl IntoIterator<Item = usize>,
        sapling_input_count: usize,
        sapling_output_count: usize,
        orchard_action_count: usize,
        ironwood_action_count: usize,
    ) -> std::result::Result<Zatoshis, Self::Error> {
        let rule = zip317::FeeRule::non_standard(
            Zatoshis::const_from_u64(self.cost_per_action),
            GRACE_ACTIONS,
            input_bytes_per_action(params, target_height) as usize,
            P2PKH_STANDARD_OUTPUT_SIZE,
        )
        .expect("the input and output sizes are non-zero");
        // The builder sizes a compressed-key input of a v7 transaction at its
        // exact 151 bytes. The planner counts the 150-byte standard size and
        // the sighash info on top, one byte more: price it the same here.
        let v7 = self.v7_legacy_inputs > 0;
        let planned = (P2PKH_INPUT_SIZE + V7_SIGHASH_INFO_SIZE) as usize;
        let transparent_input_sizes = transparent_input_sizes.into_iter().map(|size| match size {
            InputSize::Legacy(V7_P2PKH_STANDARD_INPUT_SIZE) if v7 => InputSize::Legacy(planned),
            size => size,
        });
        rule.fee_required(
            params,
            target_height,
            transparent_input_sizes,
            transparent_output_sizes,
            sapling_input_count,
            sapling_output_count,
            orchard_action_count,
            ironwood_action_count,
        )
    }
}

/// Bytes of transparent input ZIP 317 counts as one logical action before
/// NU8 (`p2pkh_standard_input_size`).
pub const INPUT_BYTES_PER_ACTION: u64 = 150;

/// Bytes of transparent input ZIP 317 Revision 3 counts as one logical
/// action from NU8, for transactions of every version.
pub const NU8_INPUT_BYTES_PER_ACTION: u64 = 160;

/// Post-quantum input bytes ZIP 317 Revision 3 counts as one legacy input
/// byte from NU8: a logical action is 160 legacy bytes or 800 post-quantum
/// ones (ZIP 273).
pub const PQ_BYTES_PER_LEGACY_BYTE: u64 = 5;

/// Size of the `TransparentSighashInfo` a v7 transaction carries for each
/// legacy (P2PKH) input (ZIP 248), which ZIP 317 counts with the input. A
/// post-quantum input's size already holds it.
pub const V7_SIGHASH_INFO_SIZE: u64 = 2;

/// Bytes of transparent input per logical action in a transaction for
/// `height`: 160 once NU8 is active there, 150 before.
pub fn input_bytes_per_action<P: Parameters>(params: &P, height: BlockHeight) -> u64 {
    if params.is_nu_active(NetworkUpgrade::Nu8, height) {
        NU8_INPUT_BYTES_PER_ACTION
    } else {
        INPUT_BYTES_PER_ACTION
    }
}

/// How ZIP 317 prices the transparent inputs of one transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputPricing {
    /// Bytes of transparent input per logical action: see
    /// [`input_bytes_per_action`].
    pub bytes_per_action: u64,
    /// The transaction is v7 whatever coins it spends: v7 was asked for, or
    /// an output is post-quantum. Spending a post-quantum coin also makes it
    /// v7.
    pub v7: bool,
}

impl InputPricing {
    /// The pricing before NU8: 150 bytes per action, and no v7.
    pub const BEFORE_NU8: Self = Self {
        bytes_per_action: INPUT_BYTES_PER_ACTION,
        v7: false,
    };

    /// The pricing of a transaction for `height`, v7 already when `v7`.
    pub fn at<P: Parameters>(params: &P, height: u32, v7: bool) -> Self {
        Self {
            bytes_per_action: input_bytes_per_action(params, BlockHeight::from_u32(height)),
            v7,
        }
    }

    /// Logical actions for `legacy` P2PKH inputs of `size` bytes in all and
    /// post-quantum inputs of `pq_size` bytes in all. Spending a post-quantum
    /// coin makes the transaction v7, and in a v7 transaction each P2PKH
    /// input counts [`V7_SIGHASH_INFO_SIZE`] more bytes. From NU8 a
    /// post-quantum byte weighs one [`PQ_BYTES_PER_LEGACY_BYTE`]th of a
    /// legacy one, and the two are added before rounding.
    pub fn input_actions(&self, size: u64, legacy: u64, pq_size: u64) -> u64 {
        let sighash_info = if self.v7 || pq_size > 0 {
            V7_SIGHASH_INFO_SIZE * legacy
        } else {
            0
        };
        let weight = self.pq_bytes_per_legacy_byte();
        (weight * (size + sighash_info) + pq_size).div_ceil(weight * self.bytes_per_action)
    }

    /// Post-quantum input bytes that count as one legacy input byte: 5 from
    /// NU8, 1 before.
    fn pq_bytes_per_legacy_byte(&self) -> u64 {
        if self.bytes_per_action == NU8_INPUT_BYTES_PER_ACTION {
            PQ_BYTES_PER_LEGACY_BYTE
        } else {
            1
        }
    }

    /// Logical actions one post-quantum input costs on its own: 10 from NU8,
    /// 53 before. A coin worth less than that many actions' fee cannot pay
    /// for its own spend.
    pub fn pq_input_actions(&self) -> u64 {
        self.input_actions(0, 0, PQ_INPUT_SIZE)
    }
}

/// The value below which a post-quantum coin cannot pay for its own spend in
/// a transaction for `height`: [`InputPricing::pq_input_actions`] actions at
/// `cost_per_action`.
pub fn pq_dust<P: Parameters>(params: &P, height: u32, cost_per_action: u64) -> u64 {
    InputPricing::at(params, height, true).pq_input_actions() * cost_per_action
}

/// ZIP 317 size of a P2PKH input spending a compressed-key coin: the standard
/// size that both the planner and the builder price such an input at.
pub const P2PKH_INPUT_SIZE: u64 = 150;

/// ZIP 317 size of a P2PKH input spending an uncompressed-key coin: its exact
/// size with a maximal signature (36 prevout + 1 + 74 signature push + 66 key
/// push + 4 sequence), as the builder prices it. Only 31 more than the
/// standard size because that one rounds the compressed input's 149 bytes up.
pub const P2PKH_UNCOMPRESSED_INPUT_SIZE: u64 = 181;

/// ZIP 317 size of a P2PKH output, the unit transparent outputs are priced in.
pub const P2PKH_OUTPUT_SIZE: u64 = P2PKH_STANDARD_OUTPUT_SIZE as u64;

/// ZIP 317 size of a post-quantum output (ZIP 273): its value and its
/// receiver's scheme and commitment.
pub const PQ_OUTPUT_SIZE: u64 = 42;

/// ZIP 317 size of a post-quantum input spending a coin of a single Bonsai
/// key (ZIP 273): its 7,812-byte signature and the key's script, as the
/// builder prices it.
pub const PQ_INPUT_SIZE: u64 = 7_903;

/// The most post-quantum coins one transaction spends. A transaction may be
/// at most 320,000 bytes: 38 of these inputs take 300,314 bytes, which leaves
/// room for the rest of it.
pub const MAX_PQ_INPUTS: usize = 38;

/// ZIP 317 size of a transparent input: a post-quantum one, or a P2PKH one
/// by a compressed or an uncompressed key.
pub fn transparent_input_size(post_quantum: bool, uncompressed: bool) -> u64 {
    if post_quantum {
        PQ_INPUT_SIZE
    } else if uncompressed {
        P2PKH_UNCOMPRESSED_INPUT_SIZE
    } else {
        P2PKH_INPUT_SIZE
    }
}

/// Whether a P2PKH `scriptSig` reveals an uncompressed (65-byte) public key.
pub fn script_sig_pushes_uncompressed_key(script_sig: &zcash_transparent::address::Script) -> bool {
    use zcash_script::{opcode::PossiblyBad, Opcode};
    script_sig.0.parse().last().is_some_and(
        |op| matches!(op, Ok(PossiblyBad::Good(Opcode::PushValue(pv))) if pv.value().len() == 65),
    )
}

/// ZIP-317 creation cost per new asset, in equivalent logical actions.
/// Zebra currently uses 0; this matches the upstream `FeeRule::standard()`
/// constant but may diverge on networks where zebra configures it differently.
pub const CREATION_COST: u64 = 0;

#[derive(Clone, Debug)]
pub struct FeeManager {
    /// Marginal fee, in zatoshis per logical action: see [`cost_per_action`].
    pub cost_per_action: u64,
    pub num_inputs: [u8; 4],
    pub num_outputs: [u8; 4],
    /// How the transparent inputs are priced: see [`InputPricing`].
    pub pricing: InputPricing,
    /// Total ZIP 317 size of the transparent inputs, in bytes. ZIP 317 prices
    /// transparent inputs by size, not by count: a coin held by an
    /// uncompressed key takes a bigger `scriptSig`.
    pub t_in_size: u64,
    /// Number of P2PKH inputs: each counts 2 more bytes in a v7 transaction.
    pub legacy_inputs: u64,
    /// A post-quantum coin is spent, which makes the transaction v7.
    pub spends_post_quantum: bool,
    /// Total size of the post-quantum inputs, in bytes. `t_in_size` leaves
    /// them out: ZIP 317 Revision 3 weighs them differently.
    pub pq_in_size: u64,
    /// Total ZIP 317 size of the transparent outputs, in bytes. They are also
    /// priced by size (`ceil(t_out_size / 34)` actions): a post-quantum output
    /// is bigger than a P2PKH one, and a P2SH one is smaller.
    pub t_out_size: u64,
    /// Logical actions contributed by the issue bundle (ZIP-317).
    /// Equal to `total_issue_note_count + CREATION_COST * asset_creation_count`.
    pub issuance_actions: u64,
    /// In migration mode (O→O self-sends), the Orchard V3 bundle disables
    /// cross-address transfers, so actions are `spends + outputs` instead
    /// of `max(spends, outputs)`.
    pub migration: bool,
}

impl FeeManager {
    /// An empty fee manager pricing actions at `cost_per_action`, and
    /// transparent inputs by `pricing`.
    pub fn new(cost_per_action: u64, pricing: InputPricing) -> Self {
        Self {
            cost_per_action,
            num_inputs: [0; 4],
            num_outputs: [0; 4],
            pricing,
            t_in_size: 0,
            legacy_inputs: 0,
            spends_post_quantum: false,
            pq_in_size: 0,
            t_out_size: 0,
            issuance_actions: 0,
            migration: false,
        }
    }

    // Add an input; a transparent one spends a compressed-key coin.
    pub fn add_input(&mut self, pool: u8) {
        if pool == 0 {
            self.add_transparent_input(false);
        } else {
            self.num_inputs[pool as usize] += 1;
        }
    }

    // Add a P2PKH input, priced by the key encoding its coin commits to.
    pub fn add_transparent_input(&mut self, uncompressed: bool) {
        self.add_transparent_input_size(if uncompressed {
            P2PKH_UNCOMPRESSED_INPUT_SIZE
        } else {
            P2PKH_INPUT_SIZE
        });
        self.legacy_inputs += 1;
    }

    /// Add a post-quantum input of `size` bytes.
    pub fn add_pq_input(&mut self, size: u64) {
        self.num_inputs[0] = self.num_inputs[0].saturating_add(1);
        self.pq_in_size += size;
        self.spends_post_quantum = true;
    }

    fn add_transparent_input_size(&mut self, size: u64) {
        self.num_inputs[0] = self.num_inputs[0].saturating_add(1);
        self.t_in_size += size;
    }

    // Add an output; a transparent one is P2PKH.
    pub fn add_output(&mut self, pool: u8) {
        if pool == 0 {
            self.add_transparent_output(P2PKH_OUTPUT_SIZE);
        } else {
            self.num_outputs[pool as usize] += 1;
        }
    }

    /// Add a transparent output of `size` bytes.
    pub fn add_transparent_output(&mut self, size: u64) {
        self.num_outputs[0] = self.num_outputs[0].saturating_add(1);
        self.t_out_size += size;
    }

    /// Add logical actions from the issue bundle.
    /// `issue_note_count` — total number of issue notes across all issue actions.
    /// `asset_creation_count` — number of new assets being created (first issuance).
    pub fn add_issuance_actions(&mut self, issue_note_count: u64, asset_creation_count: u64) {
        self.issuance_actions += issue_note_count + CREATION_COST * asset_creation_count;
    }

    // Return the current amount of fees
    pub fn fee(&self) -> u64 {
        let t = self
            .pricing
            .input_actions(self.t_in_size, self.legacy_inputs, self.pq_in_size)
            .max(self.t_out_size.div_ceil(P2PKH_OUTPUT_SIZE));
        let s = if self.num_inputs[1] > 0 || self.num_outputs[1] > 0 {
            // if any sapling, # bundle outputs = max(2, # outputs)
            // if any input, # bundle inputs = max(1, # inputs)
            // # logical sapling = max(# bundle in, bundle out) =
            // max(2, # inputs, # outputs)
            // I O -> BI BO -> L
            // 0 0 -> 0  0  -> 0
            // 1 0 -> 1  2  -> 2
            // 0 1 -> 0  2  -> 2
            // 1 1 -> 1  2  -> 2
            // 2 1 -> 2  1  -> 2
            // etc.
            //
            // basically it is max(# inputs, # outputs, 2) unless there
            // is no input or output
            self.num_inputs[1].max(self.num_outputs[1]).max(2)
        } else {
            0
        };
        let o = if self.num_inputs[2] > 0 || self.num_outputs[2] > 0 {
            if self.migration {
                (self.num_inputs[2] as u64 + self.num_outputs[2] as u64).max(2)
            } else {
                self.num_inputs[2].max(self.num_outputs[2]).max(2) as u64
            }
        } else {
            0
        };
        let i = if self.num_inputs[3] > 0 || self.num_outputs[3] > 0 {
            // Ironwood has same padding as Orchard: min 2 actions
            self.num_inputs[3].max(self.num_outputs[3]).max(2)
        } else {
            0
        };
        let f = (t + s as u64 + o + i as u64).max(2); // minimum 2 logical actions
                                                             // Issuance actions are counted by the builder as orchard actions,
                                                             // so we don't add them separately here. The issuance counts are
                                                             // informational for logging only.
        f as u64 * self.cost_per_action
    }

    #[allow(dead_code)]
    fn min_actions_padding(a: u8) -> u8 {
        if a == 0 {
            0
        } else {
            a.max(2)
        }
    }
}

impl std::fmt::Display for FeeManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "fee: {}:{} {}:{} {}:{} {}:{} issuance:{}",
            self.num_inputs[0],
            self.num_outputs[0],
            self.num_inputs[1],
            self.num_outputs[1],
            self.num_inputs[2],
            self.num_outputs[2],
            self.num_inputs[3],
            self.num_outputs[3],
            self.issuance_actions,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use secp256k1::{PublicKey, SecretKey};
    use zcash_primitives::transaction::fees::transparent::{InputSize, InputView};
    use zcash_protocol::value::Zatoshis;
    use zcash_script::script::Code;
    use zcash_transparent::{
        address::{Script, TransparentAddress},
        builder::{SpendInfo, TransparentInputInfo},
        bundle::{OutPoint, TxOut},
        util::hash160,
    };

    /// The sizes the planner prices transparent inputs at must be the ones
    /// the builder prices them at: `build_for_pczt` checks the fee the plan
    /// paid against its own and refuses any difference as missing change.
    #[test]
    fn input_sizes_match_the_builder() {
        let sk = SecretKey::from_secret_bytes([1; 32]).unwrap();
        let pk = PublicKey::from_secret_key(&sk);
        let size = |pubkey_bytes: &[u8]| {
            let addr = TransparentAddress::PublicKeyHash(hash160::hash(pubkey_bytes));
            let coin = TxOut::new(Zatoshis::const_from_u64(10_000), addr.script().into());
            let input = TransparentInputInfo::from_parts(
                OutPoint::new([0; 32], 0),
                coin,
                SpendInfo::P2pkh { pubkey: pk },
            )
            .unwrap();
            match InputView::serialized_size(&input, zcash_primitives::transaction::TxVersion::V6) {
                InputSize::Legacy(n) => n as u64,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(size(&pk.serialize()), P2PKH_INPUT_SIZE);
        assert_eq!(
            size(&pk.serialize_uncompressed()),
            P2PKH_UNCOMPRESSED_INPUT_SIZE
        );
    }

    /// A post-quantum input is priced the way the builder prices it, which
    /// is 53 logical actions before NU8 and 10 from it, and 38 of them fit
    /// in a transaction.
    #[test]
    fn the_post_quantum_input_size_matches_the_builder() {
        use zcash_transparent::{
            builder::PqInputInfo,
            bundle::pq::{self, bonsai::PublicKey},
        };
        let pk = PublicKey::from_bytes(&[7; 40]).unwrap();
        let body = pk.single_key_body();
        let coin = pq::Output::new(
            Zatoshis::const_from_u64(1_000_000),
            pq::Scheme::BONSAI,
            pq::Commitment::from_body(&body),
        );
        let input =
            PqInputInfo::from_parts(OutPoint::new([0; 32], 0), coin, Code(body.to_vec())).unwrap();
        assert_eq!(
            InputView::serialized_size(&input, zcash_primitives::transaction::TxVersion::V7),
            InputSize::Pq(PQ_INPUT_SIZE as usize)
        );
        assert_eq!(InputPricing::BEFORE_NU8.pq_input_actions(), 53);
        let nu8 = InputPricing { bytes_per_action: NU8_INPUT_BYTES_PER_ACTION, v7: true };
        assert_eq!(nu8.pq_input_actions(), 10);
        assert!(PQ_INPUT_SIZE * MAX_PQ_INPUTS as u64 <= 300_400);
    }

    /// ZIP 317 sums the input sizes before rounding: one uncompressed-key
    /// input costs two transparent actions, two cost three, five cost seven.
    #[test]
    fn uncompressed_inputs_are_priced_by_size() {
        let fee = |n: usize| {
            let mut fm = FeeManager::new(LEGACY_COST_PER_ACTION, InputPricing::BEFORE_NU8);
            for _ in 0..n {
                fm.add_transparent_input(true);
            }
            fm.add_output(0);
            fm.fee()
        };
        assert_eq!(fee(1), 2 * LEGACY_COST_PER_ACTION);
        assert_eq!(fee(2), 3 * LEGACY_COST_PER_ACTION);
        assert_eq!(fee(5), 7 * LEGACY_COST_PER_ACTION);

        // Compressed-key inputs stay one action each.
        let mut fm = FeeManager::new(LEGACY_COST_PER_ACTION, InputPricing::BEFORE_NU8);
        for _ in 0..3 {
            fm.add_input(0);
        }
        fm.add_output(0);
        assert_eq!(fm.fee(), 3 * LEGACY_COST_PER_ACTION);
    }

    /// ZIP 317 sums the output sizes before rounding: a post-quantum output
    /// alone costs two actions, and 17 P2SH outputs cost one less than 17.
    #[test]
    fn transparent_outputs_are_priced_by_size() {
        let fee = |sizes: &[u64]| {
            let mut fm = FeeManager::new(LEGACY_COST_PER_ACTION, InputPricing::BEFORE_NU8);
            for size in sizes {
                fm.add_transparent_output(*size);
            }
            for _ in 0..2 {
                fm.add_input(3); // two Ironwood actions, above the minimum
            }
            fm.fee() / LEGACY_COST_PER_ACTION - 2
        };
        assert_eq!(fee(&[P2PKH_OUTPUT_SIZE]), 1);
        assert_eq!(fee(&[42]), 2);
        assert_eq!(fee(&[42, P2PKH_OUTPUT_SIZE]), 3);
        assert_eq!(fee(&[42; 4]), 5);
        assert_eq!(fee(&[32; 17]), 16);
    }

    /// The fee scales with the marginal fee: the same shape costs one fifth
    /// after ZIP 2009.
    #[test]
    fn fee_follows_the_marginal_fee() {
        let fee = |cost| {
            let mut fm = FeeManager::new(cost, InputPricing::BEFORE_NU8);
            fm.add_input(2);
            fm.add_output(2);
            fm.add_output(2);
            fm.fee()
        };
        // One Orchard spend and two outputs pad to two actions.
        assert_eq!(fee(LEGACY_COST_PER_ACTION), 10_000);
        assert_eq!(fee(REDUCED_COST_PER_ACTION), 2_000);
    }

    /// ZIP 2009: Mainnet and Testnet switch at their reduction heights,
    /// regtest is always reduced, the ZSA regtest never is, and a positive
    /// override wins everywhere.
    #[test]
    fn cost_per_action_follows_zip_2009() {
        let regtest = crate::api::coin::network_for_coin(2);
        let zsa = crate::api::coin::network_for_coin(3);
        let cases: &[(&Network, u32, u64)] = &[
            (&Network::Main, MAINNET_FEE_REDUCTION_HEIGHT - 1, LEGACY_COST_PER_ACTION),
            (&Network::Main, MAINNET_FEE_REDUCTION_HEIGHT, REDUCED_COST_PER_ACTION),
            (&Network::Test, TESTNET_FEE_REDUCTION_HEIGHT - 1, LEGACY_COST_PER_ACTION),
            (&Network::Test, TESTNET_FEE_REDUCTION_HEIGHT, REDUCED_COST_PER_ACTION),
            (&regtest, 0, REDUCED_COST_PER_ACTION),
            (&zsa, u32::MAX, LEGACY_COST_PER_ACTION),
        ];
        for &(network, height, expected) in cases {
            assert_eq!(cost_per_action(network, height, None), expected, "{network:?} @ {height}");
            assert_eq!(cost_per_action(network, height, Some(0)), expected, "zero override is automatic");
            assert_eq!(cost_per_action(network, height, Some(777)), 777, "override wins");
        }
    }

    /// The builder's rule prices a plan exactly as the fee manager does, at
    /// either marginal fee.
    #[test]
    fn fee_rule_matches_the_fee_manager() {
        use zcash_primitives::transaction::fees::FeeRule as _;
        for cost in [LEGACY_COST_PER_ACTION, REDUCED_COST_PER_ACTION] {
            let rule = fee_rule(cost, 0);
            let required = rule
                .fee_required(
                    &Network::Main,
                    zcash_protocol::consensus::BlockHeight::from_u32(1),
                    std::iter::empty::<InputSize>(),
                    std::iter::empty::<usize>(),
                    0,
                    0,
                    2,
                    0,
                )
                .unwrap();
            let mut fm = FeeManager::new(cost, InputPricing::BEFORE_NU8);
            fm.add_input(2);
            fm.add_output(2);
            fm.add_output(2);
            assert_eq!(required.into_u64(), fm.fee());
        }
    }

    /// Regtest activates NU8 at height 350.
    const REGTEST_NU8: u32 = 350;

    /// The fees the builder's rule and the fee manager ask, at 1,000 per
    /// action, for transparent inputs (`compressed` and `uncompressed`
    /// P2PKH, `pq` post-quantum), one P2PKH output and two Ironwood
    /// actions, in a transaction for regtest `height`, v7 when `v7` or
    /// when it spends a post-quantum coin.
    fn rule_and_manager(
        height: u32,
        compressed: usize,
        uncompressed: usize,
        pq: usize,
        v7: bool,
    ) -> (u64, u64) {
        use zcash_primitives::transaction::fees::FeeRule as _;
        let regtest = crate::api::coin::network_for_coin(2);
        let cost = REDUCED_COST_PER_ACTION;
        let is_v7 = v7 || pq > 0;
        // The sizes the builder reports: in v7 a compressed-key input is its
        // exact 151 bytes, and an uncompressed-key one carries its 2 bytes
        // of sighash info.
        let (compressed_size, uncompressed_size) = if is_v7 {
            (
                V7_P2PKH_STANDARD_INPUT_SIZE as u64,
                P2PKH_UNCOMPRESSED_INPUT_SIZE + V7_SIGHASH_INFO_SIZE,
            )
        } else {
            (P2PKH_INPUT_SIZE, P2PKH_UNCOMPRESSED_INPUT_SIZE)
        };
        let sizes = std::iter::repeat_n(compressed_size, compressed)
            .chain(std::iter::repeat_n(uncompressed_size, uncompressed))
            .map(|size| InputSize::Legacy(size as usize))
            .chain(std::iter::repeat_n(InputSize::Pq(PQ_INPUT_SIZE as usize), pq));
        let legacy = if is_v7 { compressed + uncompressed } else { 0 };
        let rule = fee_rule(cost, legacy)
            .fee_required(
                &regtest,
                zcash_protocol::consensus::BlockHeight::from_u32(height),
                sizes,
                [P2PKH_OUTPUT_SIZE as usize],
                0,
                0,
                0,
                2,
            )
            .unwrap()
            .into_u64();

        let mut fm = FeeManager::new(cost, InputPricing::at(&regtest, height, v7));
        for _ in 0..compressed {
            fm.add_transparent_input(false);
        }
        for _ in 0..uncompressed {
            fm.add_transparent_input(true);
        }
        for _ in 0..pq {
            fm.add_pq_input(PQ_INPUT_SIZE);
        }
        fm.add_output(0);
        fm.add_output(3);
        (rule, fm.fee())
    }

    /// The builder's rule and the planner's pricing agree on ZIP 317
    /// Revision 3 from NU8, and on the old rule before it (#1736).
    #[test]
    fn revision_3_prices_transparent_inputs_from_nu8() {
        let at = REGTEST_NU8;
        let before = REGTEST_NU8 - 1;
        // (height, compressed, uncompressed, pq, v7, actions with the two
        // Ironwood ones)
        let cases = [
            // One post-quantum coin: 7,903 bytes at 800 per action.
            (at, 0, 0, 1, true, 10 + 2),
            (before, 0, 0, 1, true, 53 + 2),
            // 16 compressed-key coins: 2,400 bytes, 2,432 in v7.
            (at, 16, 0, 0, false, 15 + 2),
            (at, 16, 0, 0, true, 16 + 2),
            (before, 16, 0, 0, false, 16 + 2),
            // One uncompressed-key coin in v7: 183 bytes.
            (at, 0, 1, 0, true, 2 + 2),
            // P2PKH coins beside a post-quantum one count their 2 bytes, and
            // each of their bytes weighs 5 post-quantum ones:
            // 5 × 16 × 152 + 7,903 = 20,063, 26 actions of 800 where
            // 16 × 150 would give 25.
            (at, 16, 0, 1, false, 26 + 2),
        ];
        for (height, compressed, uncompressed, pq, v7, actions) in cases {
            let (rule, manager) = rule_and_manager(height, compressed, uncompressed, pq, v7);
            let case = format!("@{height}: {compressed}+{uncompressed}+{pq}pq v7={v7}");
            assert_eq!(rule, manager, "{case}");
            assert_eq!(rule, actions * REDUCED_COST_PER_ACTION, "{case}");
        }
    }

    /// Before NU8 nothing changes: 150 bytes per action, 53 for a
    /// post-quantum input.
    #[test]
    fn inputs_are_priced_as_before_until_nu8() {
        let regtest = crate::api::coin::network_for_coin(2);
        assert_eq!(InputPricing::at(&Network::Main, 3_000_000, false), InputPricing::BEFORE_NU8);
        assert_eq!(
            InputPricing::at(&regtest, REGTEST_NU8 - 1, false),
            InputPricing::BEFORE_NU8
        );
        assert_eq!(
            InputPricing::at(&regtest, REGTEST_NU8, false).bytes_per_action,
            NU8_INPUT_BYTES_PER_ACTION
        );
        // The ZSA regtest has no NU8.
        let zsa = crate::api::coin::network_for_coin(3);
        assert_eq!(InputPricing::at(&zsa, u32::MAX, false), InputPricing::BEFORE_NU8);
    }

    /// A post-quantum coin is dust below the fee of its own spend: 10
    /// actions from NU8, 53 before.
    #[test]
    fn the_post_quantum_dust_follows_the_divisor() {
        let regtest = crate::api::coin::network_for_coin(2);
        let cost = REDUCED_COST_PER_ACTION;
        assert_eq!(pq_dust(&regtest, REGTEST_NU8 - 1, cost), 53 * cost);
        assert_eq!(pq_dust(&regtest, REGTEST_NU8, cost), 10 * cost);
    }

    #[test]
    fn script_sig_reveals_the_key_encoding() {
        let script = |key_len: usize| {
            let sig = vec![0u8; 71];
            let mut bytes = vec![sig.len() as u8];
            bytes.extend(&sig);
            bytes.push(key_len as u8);
            bytes.extend(vec![2u8; key_len]);
            Script(Code(bytes))
        };
        assert!(!script_sig_pushes_uncompressed_key(&script(33)));
        assert!(script_sig_pushes_uncompressed_key(&script(65)));
    }
}
