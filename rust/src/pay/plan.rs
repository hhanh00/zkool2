use std::{collections::HashMap, convert::Infallible, str::FromStr as _, sync::LazyLock};

use anyhow::{anyhow, Result};

use itertools::Itertools;
use orchard::{
    circuit::ProvingKey,
    keys::Scope,
    note::AssetBase,
    value::NoteValue,
    Address,
};
use pczt::{
    roles::{
        creator::Creator, io_finalizer::IoFinalizer, issuer::Issuer,
        tx_extractor::TransactionExtractor, updater::Updater,
    },
    Pczt,
};
use rand::rngs::SysRng;
use rand_core::Rng;
use rand_core::UnwrapErr;
use sapling_crypto::PaymentAddress;
use sqlx::{sqlite::SqliteRow, Row, SqliteConnection};
use tracing::{event, info, span, Level};
use zcash_address::{
    unified::{PqP2shReceiver, Receiver},
    ConversionError, TryFromAddress, ZcashAddress,
};
use zcash_keys::{
    address::{TransparentReceiver, UnifiedAddress},
    encoding::AddressCodec as _,
};
use zcash_note_encryption::Domain;
use zcash_primitives::transaction::{
    builder::{BuildConfig, Builder, BundlePadding, default_tx_expiry_delta},
    fees::transparent::OutputView as _,
    TxId, TxVersion,
};
use zcash_proofs::prover::LocalTxProver;
use zcash_protocol::{
    consensus::{BlockHeight, BranchId, NetworkType, NetworkUpgrade, Parameters},
    memo::{Memo, MemoBytes},
    value::Zatoshis,
};
use zcash_protocol::{PoolType, ShieldedPool};
use zcash_transparent::{
    address::TransparentAddress,
    builder::{PqInputInfo, SpendInfo, TransparentInputInfo},
    bundle::{pq, TxOut},
    pczt::Bip32Derivation,
};
use zip321::{Payment, TransactionRequest};

use crate::{
    api::{coin::Network, issuance::IssuanceInfo, pay::PcztPackage},
    keys::SaplingFullViewingKey,
    pay::{
        error::{LeftOut, LeftOutReason, Shortfall, ShortfallLead},
        fee::{fee_rule, pq_dust, resolve_cost_per_action, InputPricing, MAX_PQ_INPUTS},
        material::{SpendMaterial, TreeEdges},
        pool::{PoolMask, NUM_POOLS},
        prepare::to_zec,
        solve, DecomposedRecipient, InputNote, ReceiverOption, Recipient, RecipientState,
    },
    Client,
};

use zcash_primitives::transaction::zsa_builder::ZsaBuilder;

fn attach_orchard_asset_names<D: Domain>(
    mut updater: orchard::pczt::Updater<'_, D>,
    asset_names: &HashMap<[u8; 32], String>,
) -> Result<(), orchard::pczt::UpdaterError> {
    for index in 0..updater.bundle().actions().len() {
        let (spend_name, output_name) = {
            let action = &updater.bundle().actions()[index];
            (
                action
                    .spend()
                    .asset()
                    .and_then(|asset| asset_names.get(&asset.to_bytes()).cloned()),
                action
                    .output()
                    .asset()
                    .and_then(|asset| asset_names.get(&asset.to_bytes()).cloned()),
            )
        };

        updater.update_action_with(index, |mut action| {
            if let Some(name) = spend_name {
                action.set_spend_proprietary("asset_name".to_string(), name.into_bytes());
            }
            if let Some(name) = output_name {
                action.set_output_proprietary("asset_name".to_string(), name.into_bytes());
            }
            Ok(())
        })?;
    }
    Ok(())
}

pub fn is_tex(network: &Network, address: &str) -> Result<bool> {
    let zaddress = ZcashAddress::from_str(address)?;
    let zaddress: zcash_keys::address::Address =
        zaddress.convert_if_network(network.network_type()).unwrap();

    let is_tex = matches!(zaddress, zcash_keys::address::Address::Tex(_));
    Ok(is_tex)
}

pub async fn build_puri(recipients: &[Recipient]) -> Result<String> {
    // make a payment uri
    let payments = recipients
        .iter()
        .map(|r| {
            let address = ZcashAddress::from_str(&r.address)?;
            let amount = Zatoshis::const_from_u64(r.amount);
            let memo = encode_memo(r)?;
            // Refused for a memo to an address that cannot take one, or a
            // zero-valued transparent output.
            Payment::new(address, Some(amount), memo, None, None, vec![])
                .map_err(|e| anyhow!("invalid payment to {}: {e}", r.address))
        })
        .collect::<Result<Vec<_>>>()?;
    let puri = TransactionRequest::new(payments)?;
    let puri = puri.to_uri();

    Ok(puri)
}

fn build_zsa_builder(info: &IssuanceInfo, oaddress: orchard::Address) -> Result<ZsaBuilder> {
    let mut zsa = ZsaBuilder::new(info.isk.clone());
    zsa.add_issue_output(
        info.desc_hash,
        oaddress,
        NoteValue::from_raw(info.amount),
        info.first_issuance,
        &mut UnwrapErr(SysRng),
    )
    .map_err(|e| anyhow!("Failed to add issue output: {e:?}"))?;
    if info.finalize {
        zsa.finalize_asset(&info.desc_hash)
            .map_err(|e| anyhow!("Failed to finalize asset: {e:?}"))?;
    }
    Ok(zsa)
}

/// Decompose a Zcash address into its individual shielded receivers.
/// - UA address → S/O/I receivers (transparent stripped)
/// - Pre-ironwood: Ironwood removed → max S/O
/// - Post-ironwood: Orchard removed → max S/I
/// - Single-pool address → 1 receiver as-is
/// - UA with nothing shielded but a post-quantum receiver → that receiver
/// Returns 1 or 2 ReceiverOptions (OR alternatives).
/// Prefer O/I over S, returning exactly 1 shielded receiver.
fn decompose_address(
    address: &str,
    network: &Network,
    ironwood_active: bool,
) -> Result<ReceiverOption> {
    // Decode as unified address (works for UAs and single-pool shielded)
    if let Ok(ua) = UnifiedAddress::decode(network, address) {
        // Prefer Orchard/Ironwood over Sapling
        if let Some(orchard) = ua.orchard() {
            return Ok(ReceiverOption {
                receiver: Receiver::Orchard(orchard.to_raw_address_bytes()),
                pool: if ironwood_active { 3 } else { 2 },
                remaining: 0,
            });
        }
        if let Some(sapling) = ua.sapling() {
            return Ok(ReceiverOption {
                receiver: Receiver::Sapling(sapling.to_bytes()),
                pool: 1,
                remaining: 0,
            });
        }
        // Transparent last: a P2PKH or P2SH receiver, or a post-quantum one
        // (ZIP 273). A UA holds at most one of them, and one without a
        // shielded receiver is a Revision 2 `tu` address.
        if let Some(transparent) = ua.transparent() {
            let receiver = match transparent {
                TransparentReceiver::Legacy(TransparentAddress::PublicKeyHash(hash)) => {
                    Receiver::P2pkh(*hash)
                }
                TransparentReceiver::Legacy(TransparentAddress::ScriptHash(hash)) => {
                    Receiver::P2sh(*hash)
                }
                TransparentReceiver::PqP2sh(pq) => Receiver::PqP2sh(*pq),
            };
            return Ok(ReceiverOption {
                receiver,
                pool: 0,
                remaining: 0,
            });
        }
        anyhow::bail!("Address has no supported receivers");
    }

    // Fallback: single-pool address (transparent, sapling, orchard).
    // UnifiedAddress::decode only handles Bech32m UA containers, so
    // regtest Sapling (Bech32) and transparent (Base58) addresses
    // must be decoded individually via the AddressCodec trait.
    let zaddr = ZcashAddress::try_from_encoded(address)?;

    if zaddr.can_receive_as(PoolType::Transparent) {
        let receiver = match zaddr.convert_if_network(network.network_type()) {
            Ok(zcash_keys::address::Address::Tex(data)) => Receiver::P2pkh(data),
            _ => {
                let taddr = TransparentAddress::decode(network, address)
                    .map_err(|e| anyhow!("Failed to decode transparent address: {e:?}"))?;
                match taddr {
                    TransparentAddress::PublicKeyHash(hash) => Receiver::P2pkh(hash),
                    TransparentAddress::ScriptHash(hash) => Receiver::P2sh(hash),
                }
            }
        };
        return Ok(ReceiverOption {
            receiver,
            pool: 0,
            remaining: 0,
        });
    }

    if zaddr.can_receive_as(PoolType::Shielded(ShieldedPool::Sapling)) {
        let sapling = PaymentAddress::decode(network, address)
            .map_err(|e| anyhow!("Failed to decode sapling address: {e}"))?;
        return Ok(ReceiverOption {
            receiver: Receiver::Sapling(sapling.to_bytes()),
            pool: 1,
            remaining: 0,
        });
    }

    if zaddr.can_receive_as(PoolType::Shielded(ShieldedPool::Orchard)) {
        // Orchard single-pool addresses — re-decode through UA
        let ua = UnifiedAddress::decode(network, address)
            .map_err(|e| anyhow!("Failed to decode orchard address: {e}"))?;
        let orchard = ua
            .orchard()
            .ok_or_else(|| anyhow!("Address has no orchard receiver"))?;
        return Ok(ReceiverOption {
            receiver: Receiver::Orchard(orchard.to_raw_address_bytes()),
            pool: if ironwood_active { 3 } else { 2 },
            remaining: 0,
        });
    }

    anyhow::bail!("Unrecognized address pool");
}

/// Whether `e` (anywhere in its cause chain) is the transient
/// [`Error::NoFeasibleSelection`] raised by [`plan_transaction`]. The FROST
/// rounds use this to treat "the change we just spent is not mined yet" as a
/// wait instead of a hard error; the chain is walked so wrapping the error in
/// `.context(..)` does not hide it.
pub fn is_no_feasible_selection(e: &anyhow::Error) -> bool {
    e.chain().any(|c| {
        matches!(
            c.downcast_ref::<crate::pay::error::Error>(),
            Some(crate::pay::error::Error::NoFeasibleSelection(_))
        )
    })
}

/// What to pay: the recipients and the constraints on funding them.
#[derive(Clone, Debug, Default)]
pub struct PaymentRequest {
    pub recipients: Vec<Recipient>,
    /// Pools the inputs may come from (a `PoolMask`).
    pub src_pools: u8,
    /// Deduct the fee from the first recipient instead of adding it on top.
    pub recipient_pays_fee: bool,
    /// Only spend notes at least this many blocks old.
    pub confirmations: u32,
    /// Budget category to record on the transaction.
    pub category: Option<u32>,
    /// Build a v7 transaction (ZIP 248) even if the payment does not need one.
    /// Only a post-quantum output does; everything else is v6, which stays
    /// valid under NU8, because a recipient's wallet that was not updated
    /// cannot read v7.
    pub use_v7: bool,
}

/// How many blocks past the planning height a FROST group's transaction stays
/// valid. An ordinary spend keeps the builder's [`default_tx_expiry_delta`]
/// (40 blocks, or 120 from NU7 under ZIP 218): it is signed and sent at once.
/// A group transaction waits on people: commitments, the signing package and
/// the signature shares each take a mined memo, and the members sit on
/// separate devices between rounds.
/// 3456 blocks is a day at NU7's 25-second blocks (three days at 75 seconds),
/// well inside the 10,000-block lookback the session accounts scan with.
/// Neither consensus nor zebra's mempool caps how far ahead an expiry may be
/// (only `nExpiryHeight < 500000000`), and zebra drops a transaction once the
/// tip reaches its expiry height.
pub const FROST_TX_EXPIRY_DELTA: u32 = 3456;

/// How a transaction is planned. The modes are exclusive, so the
/// combinations that cannot happen cannot be written.
#[derive(Clone)]
pub enum PlanMode<'a> {
    /// Fund the recipients from the account's spendable notes.
    Standard,
    /// Shield the whole balance of one transparent address, picked at
    /// random, to the first recipient; the recipient amount is ignored.
    ShieldOneAddress,
    /// Spend exactly `notes` (a split, or an Orchard-to-Ironwood hop),
    /// against `anchor` when given; it must equal the account's checkpoint.
    Migration { notes: Vec<u32>, anchor: Option<u32> },
    /// Issue a ZSA asset to the issuer; recipients are not used.
    Issuance(&'a IssuanceInfo),
}

impl<'a> PlanMode<'a> {
    pub fn is_migration(&self) -> bool {
        matches!(self, PlanMode::Migration { .. })
    }

    pub fn issuance(&self) -> Option<&'a IssuanceInfo> {
        match self {
            PlanMode::Issuance(info) => Some(info),
            _ => None,
        }
    }

    /// The notes a migration restricts selection to.
    pub fn preselected(&self) -> Option<&[u32]> {
        match self {
            PlanMode::Migration { notes, .. } => Some(notes),
            _ => None,
        }
    }

    pub fn anchor(&self) -> Option<u32> {
        match self {
            PlanMode::Migration { anchor, .. } => *anchor,
            _ => None,
        }
    }
}

/// Inputs to the pure planning core [`plan_outputs`].
///
/// Carries everything the note-selection and output-planning logic needs
/// without touching the DB, the network client, or the prover. `input_pools`
/// and `height` are the only values [`plan_transaction`] must fetch first;
/// the request and mode are passed straight through. Isolating this state is
/// what lets the selection logic be unit-tested deterministically.
pub(crate) struct PlanInputs<'a> {
    pub network: &'a Network,
    /// The height the transaction is built for: [`target_height`] of the tip.
    pub height: u32,
    /// Marginal fee, in zatoshis per logical action, the plan is priced at:
    /// [`crate::pay::fee::cost_per_action`] at `height`.
    pub cost_per_action: u64,
    pub input_pools: Vec<Vec<InputNote>>,
    pub request: PaymentRequest,
    pub mode: PlanMode<'a>,
}

/// Result of the pure planning core: the selected inputs (with `remaining`
/// stamped on consumed notes), the recipient/change outputs, and the derived
/// quantities the builder half of [`plan_transaction`] still needs.
pub(crate) struct PlanOutputs {
    pub input_pools: Vec<Vec<InputNote>>,
    pub recipient_states: Vec<RecipientState>,
    pub change: u64,
    pub change_pool: u8,
    /// Planned ZIP-317 fee. The builder recomputes the on-chain fee from its
    /// own `FeeRule`, so this is not consumed by `plan_transaction`; it is
    /// exposed for tests and callers that want to inspect the plan.
    #[allow(dead_code)]
    pub fee: u64,
    /// The marginal fee the plan was priced at; the builder's fee rule is
    /// built from it so the two agree exactly.
    pub cost_per_action: u64,
    pub has_pool: [bool; NUM_POOLS],
    pub ironwood_active: bool,
    pub orchard_note_version: orchard::NoteVersion,
    pub price: Option<f64>,
    /// Build the transaction as v7, not v6: it was asked for (see
    /// [`PaymentRequest::use_v7`]) or an output is post-quantum.
    pub use_v7: bool,
    /// An output is post-quantum (ZIP 273).
    pub pays_post_quantum: bool,
}

/// Pure note-selection and output-planning core of [`plan_transaction`].
///
/// Runs everything between "notes have been fetched" and "fetch tree states and
/// build the PCZT": source-pool masking, the smart-transparent / max-amount
/// transform, address decomposition, dust filtering, the [`solve::select_notes`]
/// coin-selection call, and the recipient/change/fee accounting. It performs no
/// I/O, so its behaviour is fully determined by [`PlanInputs`] and can be tested
/// without a database, network client, or proving keys.
/// How many distinct ZSA assets one payment may name: the solver's asset
/// index is a `u8` with 0 reserved for ZEC.
pub const MAX_ZSA_ASSETS: usize = u8::MAX as usize - 1;

/// The height a transaction is built for when the chain tip is `tip`: the
/// first block that can mine it. Its consensus branch, fee schedule and pool
/// rules are those of that block, which differ from the tip's when the tip is
/// the last block before a network upgrade (#1739).
pub fn target_height(tip: u32) -> u32 {
    tip.saturating_add(1)
}

/// The height the UI's upgrade checks answer for: the block after `height`,
/// or, without one, a height past every upgrade the network schedules, so
/// they are all active (#1740). A wallet that cannot see the chain, such as a
/// cold wallet, assumes the latest upgrade.
pub fn upgrade_check_height(height: Option<u32>) -> u32 {
    height.map_or(u32::MAX, target_height)
}

/// Whether a transaction built at `height` may use Ironwood (NU6.3).
pub fn is_ironwood_active(network: &Network, height: u32) -> bool {
    network.is_nu_active(NetworkUpgrade::Nu6_3, BlockHeight::from_u32(height))
}

/// Whether a transaction built at `height` may no longer add value to the
/// Sapling pool (ZIP 219, from NU8). It may still spend Sapling notes, and pay
/// or take change in Sapling up to what it spends there.
pub fn is_sapling_closed(network: &Network, height: u32) -> bool {
    network.is_nu_active(NetworkUpgrade::Nu8, BlockHeight::from_u32(height))
}

/// The funds left out of a plan, per asset and reason, for a [`Shortfall`].
#[derive(Default)]
struct LeftOutTally(HashMap<[u8; 32], Vec<LeftOut>>);

impl LeftOutTally {
    /// Counts `amount` of the asset `asset_base` (empty or zero for ZEC) as
    /// left out for `reason`. Unconfirmed funds keep the longest wait.
    fn add(&mut self, asset_base: &[u8], reason: LeftOutReason, amount: u64) {
        let asset: [u8; 32] = asset_base.try_into().unwrap_or([0u8; 32]);
        let entries = self.0.entry(asset).or_default();
        match entries.iter_mut().find(|e| e.reason.rank() == reason.rank()) {
            Some(e) => {
                e.amount += amount;
                if let (
                    LeftOutReason::Unconfirmed { blocks },
                    LeftOutReason::Unconfirmed { blocks: more },
                ) = (&mut e.reason, reason)
                {
                    *blocks = (*blocks).max(more);
                }
            }
            None => entries.push(LeftOut { reason, amount }),
        }
    }

    /// What was left out of `asset`, in the order the filters run.
    fn take(&mut self, asset: &[u8; 32]) -> Vec<LeftOut> {
        let mut entries = self.0.remove(asset).unwrap_or_default();
        entries.retain(|e| e.amount > 0);
        entries.sort_by_key(|e| e.reason.rank());
        entries
    }
}

pub(crate) fn plan_outputs(inp: PlanInputs) -> Result<PlanOutputs> {
    let PlanInputs {
        network,
        height,
        cost_per_action,
        mut input_pools,
        request,
        mode,
    } = inp;
    let PaymentRequest {
        recipients,
        src_pools,
        recipient_pays_fee,
        confirmations,
        use_v7,
        ..
    } = request;
    let smart_transparent = matches!(mode, PlanMode::ShieldOneAddress);
    let migration = mode.is_migration();
    let issuance = mode.issuance();
    if let PlanMode::Migration { notes, .. } = &mode {
        anyhow::ensure!(!notes.is_empty(), "a migration must name the notes to spend");
    }
    let preselected = mode.preselected();

    // Preselected filter: restrict to specific note IDs (e.g. migration).
    // First, so that the notes a migration never wanted are not reported
    // as left out.
    if let Some(ids) = preselected {
        for pool in 0..NUM_POOLS {
            input_pools[pool].retain(|n| ids.contains(&n.id));
        }
    }

    // Each note left out is counted once, under the first reason that
    // applies, to say why when the payment falls short.
    let mut left_out = LeftOutTally::default();
    let max_height = height.saturating_sub(confirmations);
    for pool in 0..NUM_POOLS {
        let allowed = src_pools & (1 << pool) != 0;
        input_pools[pool].retain(|n| {
            let reason = if n.locked {
                LeftOutReason::Locked
            } else if !allowed {
                LeftOutReason::OtherPool
            } else if n.height > max_height {
                LeftOutReason::Unconfirmed {
                    blocks: (n.height + confirmations).saturating_sub(height),
                }
            } else {
                return true;
            };
            left_out.add(&n.asset_base, reason, n.amount);
            false
        });
    }

    // A post-quantum coin worth less than its own spend's fee is dust.
    let pq_dust = pq_dust(network, height, cost_per_action);
    let (mut input_pools, recipients, recipient_pays_fee) = if smart_transparent {
        let mut notes = std::mem::take(&mut input_pools[0]);
        notes.retain(|n| {
            let dust = n.post_quantum && n.amount < pq_dust;
            if dust {
                left_out.add(&n.asset_base, LeftOutReason::Dust, n.amount);
            }
            !dust
        });
        // Group by taddress, pick one random address to shield
        notes.sort_by_key(|n| n.taddress);
        let groups: Vec<Vec<InputNote>> = notes
            .into_iter()
            .chunk_by(|n| n.taddress)
            .into_iter()
            .map(|(_, group)| group.collect())
            .collect();
        let notes = if groups.is_empty() {
            vec![]
        } else {
            let i = UnwrapErr(SysRng).next_u32() as usize % groups.len();
            let mut notes = groups[i].clone();
            // A post-quantum address shields as many of its coins as one
            // transaction can spend, the largest first.
            if notes.iter().any(|n| n.post_quantum) {
                notes.sort_by_key(|n| std::cmp::Reverse(n.amount));
                notes.truncate(MAX_PQ_INPUTS);
            }
            notes
        };
        let max = notes.iter().map(|n| n.amount).sum::<u64>();
        let recipient = Recipient {
            amount: max,
            ..recipients.first().cloned().unwrap_or_default()
        };
        let mut pools = vec![vec![]; NUM_POOLS as usize];
        pools[0] = notes;
        (pools, vec![recipient], true)
    } else {
        (input_pools, recipients, recipient_pays_fee)
    };

    let ironwood_active = is_ironwood_active(network, height);
    let orchard_note_version =
        if BranchId::for_height(network, BlockHeight::from_u32(height)) == BranchId::Zsa {
            orchard::NoteVersion::V3ZSA
        } else {
            orchard::NoteVersion::V2
        };
    let decomposed: Vec<DecomposedRecipient> = recipients
        .iter()
        .map(|r| {
            let asset_base = if r.asset_base.is_empty() {
                [0u8; 32].to_vec()
            } else {
                r.asset_base.clone()
            };
            Ok(DecomposedRecipient {
                address: r.address.clone(),
                receiver: decompose_address(&r.address, network, ironwood_active)?,
                amount: r.amount,
                remaining: r.amount,
                memo: r.user_memo.clone(),
                memo_bytes: r.memo_bytes.clone(),
                asset_base,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    // ZSA and Ironwood are mutually exclusive (different V6 version group IDs).
    let has_zsa = decomposed
        .iter()
        .any(|d| d.asset_base != [0u8; 32].to_vec())
        || issuance.is_some();
    if has_zsa && ironwood_active {
        anyhow::bail!("ZSA and Ironwood are incompatible");
    }

    // Build asset list for solver: index 0 = ZEC, indices 1+ = ZSA (sorted)
    let zec_key = [0u8; 32];
    let zsa_assets: Vec<[u8; 32]> = decomposed
        .iter()
        .filter(|d| d.asset_base != zec_key.to_vec())
        .map(|d| d.asset_base.clone())
        .sorted()
        .dedup()
        .filter_map(|b| b.try_into().ok())
        .collect();
    // The solver indexes assets in a `u8`, 0 being ZEC: 255 would overflow
    // its per-asset vectors and 256 would wrap onto the ZEC slot (#1476).
    if zsa_assets.len() > MAX_ZSA_ASSETS {
        anyhow::bail!(
            "a payment may name at most {MAX_ZSA_ASSETS} distinct ZSA assets (got {})",
            zsa_assets.len()
        );
    }

    // Compute weighted average price from recipients that have a price set
    let mut total_amount = 0;
    let mut total_fiat = 0.0;
    for r in &recipients {
        if let Some(p) = r.price {
            total_fiat += p * r.amount as f64;
            total_amount += r.amount;
        }
    }
    let price = if total_amount != 0 {
        Some(total_fiat / total_amount as f64)
    } else {
        None
    };

    // Remove ZEC dust notes (too small to pay for a single logical action).
    // ZSA amounts are denominated in their own asset and cannot pay fees, so
    // comparing them against the zatoshi fee threshold is meaningless.
    let before_dust: [usize; NUM_POOLS] = std::array::from_fn(|p| input_pools[p].len());
    for pool in input_pools.iter_mut() {
        pool.retain(|n| {
            let is_zec = n.asset_base.is_empty() || n.asset_base.iter().all(|&byte| byte == 0);
            let dust = if n.post_quantum { pq_dust } else { cost_per_action };
            let keep = !is_zec || n.amount >= dust;
            if !keep {
                left_out.add(&n.asset_base, LeftOutReason::Dust, n.amount);
            }
            keep
        });
    }
    info!(
        "plan: after dust filter — t:{}→{}, s:{}→{}, o:{}→{}, iw:{}→{}",
        before_dust[0],
        input_pools[0].len(),
        before_dust[1],
        input_pools[1].len(),
        before_dust[2],
        input_pools[2].len(),
        before_dust[3],
        input_pools[3].len(),
    );

    // Build asset→index lookup: 0 = ZEC, 1+ = index into zsa_assets
    let zsa_index: HashMap<[u8; 32], u8> = zsa_assets
        .iter()
        .enumerate()
        .map(|(i, a)| (*a, (i + 1) as u8))
        .collect();

    // Clone for move-capture in closures below
    let zi = zsa_index.clone();

    fn resolve_asset_index(
        asset_base: &Vec<u8>,
        zec_key: [u8; 32],
        zsa_index: &HashMap<[u8; 32], u8>,
    ) -> u8 {
        let asset_bytes: [u8; 32] = asset_base.clone().try_into().unwrap_or(zec_key);
        if asset_bytes == zec_key {
            0
        } else {
            zsa_index.get(&asset_bytes).copied().unwrap_or(0)
        }
    }

    // ── Coin selection via solve::select_notes ─────────────────────────────
    // Stamp asset_index on notes: 0 = ZEC, 1+ = index into zsa_assets
    let select_notes_input: Vec<solve::Note> = input_pools
        .iter()
        .enumerate()
        .flat_map(|(pool, notes)| {
            let zi = zi.clone();
            notes.iter().enumerate().filter_map(move |(idx, n)| {
                // Classify by the note's real asset: ZEC → 0, a recipient ZSA
                // asset → its solver index. A ZSA note whose asset is NOT one of
                // the recipient assets can't fund this payment (it isn't ZEC and
                // has no matching output), so drop it from the candidate set.
                // Mapping it to index 0 (the old `unwrap_or(0)` behaviour) let the
                // solver treat it as spendable ZEC: it would then "pay" the fee
                // with phantom ZEC while the builder spent the note as its real
                // asset, leaving that asset over-spent and the ZEC change unbacked
                // (Orchard IO-finalize → ValueCommitMismatch).
                let asset_bytes: [u8; 32] = n.asset_base.clone().try_into().unwrap_or(zec_key);
                let asset_index = if asset_bytes == zec_key {
                    0
                } else {
                    match zi.get(&asset_bytes) {
                        Some(&i) => i,
                        None => return None,
                    }
                };
                Some(solve::Note {
                    pool: pool as u8,
                    amount: n.amount,
                    pool_index: idx,
                    uncompressed: n.uncompressed,
                    post_quantum: n.post_quantum,
                    asset_index,
                })
            })
        })
        .collect();

    // Compute pool preference per recipient once: with no hint, the pool
    // decompose_address picked; with one, the best of its pools the address
    // can receive in. A hint the address cannot meet, an empty one included,
    // is an error rather than a later panic when the output is built.
    let pool_prefs: Vec<u8> = recipients
        .iter()
        .zip(decomposed.iter())
        .map(|(r, dr)| match r.pools {
            None => Ok(dr.receiver.pool),
            Some(p) => {
                let receivable = PoolMask::from_address(&r.address)?;
                PoolMask(p & receivable.0)
                    .to_best_pool()
                    .ok_or_else(|| anyhow!("Address has no receiver in the requested pools"))
            }
        })
        .collect::<Result<_>>()?;

    // A post-quantum output needs a v7 transaction and is bigger than a
    // P2PKH one, which the fee depends on.
    let mut pays_post_quantum = false;
    let select_outputs: Vec<solve::Output> = pool_prefs
        .iter()
        .zip(decomposed.iter())
        .map(|(&pool, dr)| {
            let asset_index = resolve_asset_index(&dr.asset_base, zec_key, &zsa_index);
            let t_size = if pool == 0 {
                let to = get_transparent_receiver(network, &dr.address)?;
                pays_post_quantum |= matches!(to, TransparentReceiver::PqP2sh(_));
                transparent_output_size(&to)
            } else {
                0
            };
            Ok(solve::Output {
                pool,
                amount: dr.amount,
                asset_index,
                t_size,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    info!(
        "plan: calling select_notes — {} input notes, {} outputs, migration={}, recipient_pays_fee={}, first_recipient={}",
        select_notes_input.len(), select_outputs.len(), migration, recipient_pays_fee,
        recipients.first().map(|r| r.amount).unwrap_or(0)
    );
    for o in &select_outputs {
        info!("plan: output pool={} amount={}", o.pool, o.amount);
    }

    // ZSA assets only exist in Orchard, so a ZSA bundle (assets or an
    // issuance) takes its ZEC change there; the solver prices that pool
    // and no other, so the fee it returns is the fee of the change it
    // chose (#1562). The ZEC change output satisfies ZIP-226 (no dummy
    // needed).
    let change_pools = if has_zsa {
        1 << 2
    } else {
        solve::ALL_CHANGE_POOLS
    };
    // A migration's Orchard bundle is priced `spends + outputs` only once
    // Ironwood is active: its V3 bundle cannot pair a spend with an output.
    // Before that, an Orchard split pairs them like any other payment, and
    // the builder checks the fee exactly.
    // Post-quantum coins are spent only when the others do not pay: each
    // costs 50 logical actions (53 before NU8). Then the largest that fit in a transaction
    // are offered, and never to pay a TEX address, which takes only funds
    // from P2PKH coins (ZIP 320).
    let (mut pq_notes, other_notes): (Vec<solve::Note>, Vec<solve::Note>) =
        select_notes_input.into_iter().partition(|n| n.post_quantum);
    let pays_tex = recipients
        .iter()
        .any(|r| is_tex(network, &r.address).unwrap_or(false));
    if pays_tex {
        for n in pq_notes.drain(..) {
            left_out.add(&[], LeftOutReason::PostQuantumTex, n.amount);
        }
    }
    pq_notes.sort_by_key(|n| std::cmp::Reverse(n.amount));
    let n_pq_offered = pq_notes.len().min(MAX_PQ_INPUTS);
    // The transaction is v7 when asked for or when it pays a post-quantum
    // output; the solver adds the case where it spends a post-quantum coin.
    let pricing = InputPricing::at(network, height, use_v7 || pays_post_quantum);
    let select = |n_pq: usize, sapling_closed| {
        let notes = other_notes
            .iter()
            .chain(&pq_notes[..n_pq])
            .cloned()
            .collect::<Vec<_>>();
        solve::select_notes(
            &notes,
            &select_outputs,
            cost_per_action,
            pricing,
            migration && ironwood_active,
            recipient_pays_fee,
            recipients.first().map(|r| r.amount).unwrap_or(0),
            change_pools,
            sapling_closed,
        )
    };
    let select_last_resort = |sapling_closed| {
        select(0, sapling_closed).or_else(|| {
            if n_pq_offered > 0 {
                select(n_pq_offered, sapling_closed)
            } else {
                None
            }
        })
    };
    let sapling_closed = is_sapling_closed(network, height);
    let selection = select_last_resort(sapling_closed).ok_or_else(|| {
        // Tell a wallet that is short of funds from one that has them, but
        // would have to move some into Sapling, or spend more post-quantum
        // coins than a transaction holds.
        if sapling_closed && select_last_resort(false).is_some() {
            crate::pay::error::Error::SaplingPoolClosed
        } else if pq_notes.len() > n_pq_offered && select(pq_notes.len(), sapling_closed).is_some()
        {
            crate::pay::error::Error::TooManyPostQuantumCoins(MAX_PQ_INPUTS)
        } else {
            // Say why: price spending every note that was offered, and
            // lead with the first of an asset short of itself, ZEC short of
            // the amount (and fee), or a fee the amount cannot pay.
            let candidates = other_notes.iter().chain(&pq_notes).cloned().collect::<Vec<_>>();
            let all = solve::spend_all(
                &candidates,
                &select_outputs,
                cost_per_action,
                pricing,
                migration && ironwood_active,
                change_pools,
            );
            let needed = |asset: u8| {
                select_outputs
                    .iter()
                    .filter(|o| o.asset_index == asset)
                    .map(|o| o.amount)
                    .sum::<u64>()
            };
            let spendable = |asset: usize| all.spendable.get(asset).copied().unwrap_or(0);
            let zec_needed = needed(0);
            let first_amount = recipients.first().map(|r| r.amount).unwrap_or(0);
            let short_asset = zsa_assets
                .iter()
                .enumerate()
                .map(|(i, a)| (a, needed(i as u8 + 1), spendable(i + 1)))
                .find(|(_, needed, spendable)| spendable < needed);
            let (asset, lead) = if let Some((asset, needed, spendable)) = short_asset {
                let name = recipients
                    .iter()
                    .find(|r| r.asset_base == asset.to_vec())
                    .and_then(|r| r.asset_name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| format!("asset {}…", &hex::encode(asset)[..8]));
                let lead = ShortfallLead::Asset {
                    name,
                    needed,
                    spendable,
                };
                (*asset, lead)
            } else {
                let lead = if !recipient_pays_fee || spendable(0) < zec_needed {
                    ShortfallLead::Zec {
                        amount: zec_needed,
                        fee: if recipient_pays_fee { 0 } else { all.fee },
                        spendable: spendable(0),
                    }
                } else if smart_transparent {
                    ShortfallLead::ShieldFee {
                        amount: first_amount,
                        fee: all.fee,
                    }
                } else {
                    ShortfallLead::FeeOverAmount {
                        amount: first_amount,
                        fee: all.fee,
                    }
                };
                (zec_key, lead)
            };
            // The amount a recipient pays the fee from is the user's: no
            // funds left out would make it cover the fee.
            let left_out = match lead {
                ShortfallLead::FeeOverAmount { .. } => vec![],
                _ => left_out.take(&asset),
            };
            crate::pay::error::Error::NoFeasibleSelection(Box::new(Shortfall { lead, left_out }))
        }
    })?;
    // A post-quantum input, like a post-quantum output, needs v7.
    let spends_post_quantum = selection.inputs.iter().any(|n| n.post_quantum);
    let use_v7 = use_v7 || pays_post_quantum || spends_post_quantum;

    info!(
        "plan: select_notes succeeded — fee={}, change_pool={}, selected_inputs={}",
        selection.fee,
        selection.change_pool,
        selection.inputs.len()
    );

    // Mark selected notes as fully consumed (select_notes uses 0/1 knapsack)
    for pool in 0..NUM_POOLS {
        for &idx in &selection.per_pool_indices[pool] {
            input_pools[pool][idx].remaining = 0;
        }
    }

    let change_pool = selection.change_pool;

    // ── Compute ZSA change amounts ───────────────────────────────────────
    // Per-asset: sum of selected ZSA notes minus required ZSA outputs.
    let mut zsa_changes: Vec<([u8; 32], u64)> = vec![];
    if has_zsa {
        let mut zsa_selected: HashMap<[u8; 32], u64> = HashMap::new();
        // Pool 2 (Orchard) is where ZSA notes live
        for &idx in &selection.per_pool_indices[2] {
            let note = &input_pools[2][idx];
            let asset_bytes: [u8; 32] = note.asset_base.clone().try_into().unwrap_or(zec_key);
            if asset_bytes != zec_key {
                *zsa_selected.entry(asset_bytes).or_default() += note.amount;
            }
        }
        for asset in &zsa_assets {
            let selected = *zsa_selected.get(asset).unwrap_or(&0);
            let needed: u64 = decomposed
                .iter()
                .filter(|d| d.asset_base == asset.to_vec())
                .map(|d| d.amount)
                .sum();
            if selected > needed {
                zsa_changes.push((*asset, selected - needed));
            }
        }
    }

    // ── Build RecipientStates ────────────────────────────────────────────
    let mut recipient_states: Vec<RecipientState> = pool_prefs
        .iter()
        .zip(decomposed.iter())
        .map(|(&pool, dr)| {
            RecipientState {
                recipient: Recipient {
                    address: dr.address.clone(),
                    amount: dr.amount,
                    asset_base: dr.asset_base.clone(),
                    memo_bytes: dr.memo_bytes.clone(),
                    user_memo: dr.memo.clone(),
                    ..Default::default()
                },
                remaining: 0, // fully funded by select_notes
                pool_mask: PoolMask::from_pool(pool),
                asset_base: dr.asset_base.clone(),
            }
        })
        .collect();

    // Append ZSA change outputs (ZIP-226: ZEC outputs before ZSA outputs)
    for (asset, change_amount) in &zsa_changes {
        recipient_states.push(RecipientState {
            recipient: Recipient {
                address: String::new(), // filled in below with change_address
                amount: *change_amount,
                asset_base: asset.to_vec(),
                ..Recipient::default()
            },
            remaining: 0,
            pool_mask: PoolMask::from_pool(2), // ZSA always Orchard
            asset_base: asset.to_vec(),
        });
    }

    // ── Fee, totals, and change (select_notes already validated feasibility) ─
    // Issuance actions add separate logical actions on top of regular pool
    // actions (ZIP-233). First issuance: 2 notes (reference + real), reissuance: 1.
    let issuance_fee = issuance
        .map(|info| if info.first_issuance { 2 } else { 1 } * cost_per_action)
        .unwrap_or(0);
    let fee = selection.fee + issuance_fee;
    info!("Fee (select_notes + issuance): {}", to_zec(fee));

    // When the recipient pays the fee, deduct it from the first recipient
    // so the sender only needs to cover (total_output - fee), matching the
    // solver's target of `output_sum` (without fee).
    if recipient_pays_fee {
        if let Some(first) = recipient_states.first_mut() {
            first.recipient.amount = first.recipient.amount.saturating_sub(fee);
        }
    }

    let total_output: u64 = recipient_states.iter().map(|r| r.recipient.amount).sum();
    let total_input: u64 = selection.inputs.iter().map(|n| n.amount).sum();
    let change = total_input.saturating_sub(total_output + fee);

    info!(
        "change: {}, pool: {change_pool}, fee: {}",
        to_zec(change),
        to_zec(fee)
    );

    // ── Log outputs ──────────────────────────────────────────────────────
    for r in &recipient_states {
        info!(
            "address: {}, pool: {}, amount: {}",
            r.recipient.address,
            r.pool_mask.to_best_pool().unwrap(),
            to_zec(r.recipient.amount)
        );
    }

    // Determine which pools are active in this transaction
    let mut has_pool = [false; NUM_POOLS as usize];
    for pool in 1..NUM_POOLS {
        let p = pool as u8;
        has_pool[pool] = input_pools[pool].iter().any(|inp| inp.is_used())
            || recipient_states
                .iter()
                .any(|r| r.pool_mask.to_best_pool() == Some(p))
            || change_pool == p;
    }
    has_pool[3] &= ironwood_active;
    // ZSA assets only exist in Orchard pool; ensure pool 2 is active
    // when ZSA is present (covers issuance-only case with no ZSA notes).
    has_pool[2] |= has_zsa;

    Ok(PlanOutputs {
        input_pools,
        recipient_states,
        change,
        change_pool,
        fee,
        cost_per_action,
        has_pool,
        ironwood_active,
        orchard_note_version,
        price,
        use_v7,
        pays_post_quantum,
    })
}

/// Plan a transaction for `request` in `mode` and build its unsigned PCZT.
pub async fn plan_transaction(
    network: &Network,
    connection: &mut SqliteConnection,
    client: &mut Client,
    account: u32,
    request: &PaymentRequest,
    mode: &PlanMode<'_>,
) -> Result<PcztPackage> {
    // An incoming-only account has no spending or nullifier keys: its notes
    // may well be spent already, and nothing could sign for them.
    anyhow::ensure!(
        !crate::db::is_incoming_only(connection, account).await?,
        "This account sees incoming payments only; it cannot spend"
    );
    let input_pools = fetch_unspent_notes_by_pool(connection, account).await?;
    let height = target_height(client.latest_height().await?);
    let cost_per_action = resolve_cost_per_action(network, connection, height).await?;
    let migration = mode.is_migration();
    let issuance = mode.issuance();
    let category = request.category;

    // ── Note selection and output planning (pure; unit-tested) ────────────
    let plan = plan_outputs(PlanInputs {
        network,
        height,
        cost_per_action,
        input_pools,
        request: request.clone(),
        mode: mode.clone(),
    })?;
    if plan.use_v7 {
        check_can_use_v7(network, connection, account, height, plan.pays_post_quantum).await?;
    }

    // ── Fetch tree states and anchors ────────────────────────────────────
    let h = crate::sync::get_db_height(connection, account).await?;
    let anchor_height = mode.anchor().unwrap_or(h.height);
    anyhow::ensure!(
        anchor_height <= h.height,
        "Anchor height {anchor_height} is ahead of checkpoint {}",
        h.height,
    );
    anyhow::ensure!(
        !migration || anchor_height == h.height,
        "Migration anchor {anchor_height} no longer matches checkpoint {}",
        h.height,
    );
    let (ts, to, ti) = crate::sync::get_tree_state(network, client, anchor_height).await?;
    let edges = TreeEdges::new(&ts, &to, &ti, h.height, anchor_height < h.height);

    // ── Load what the spends need ────────────────────────────────────────
    let material =
        SpendMaterial::load(network, connection, account, &plan.spend_selection(), &edges)
            .await?;

    let expiry_delta = if crate::frost::is_group_account(connection, account).await? {
        FROST_TX_EXPIRY_DELTA
    } else {
        default_tx_expiry_delta(BranchId::for_height(network, BlockHeight::from_u32(height)))
    };
    assemble_pczt(network, height, plan, &material, issuance, category, expiry_delta)
}

/// Why `account` cannot be given a v7 transaction at `height`, as an error.
/// It names the post-quantum address when that is what needs v7.
async fn check_can_use_v7(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    height: u32,
    pays_post_quantum: bool,
) -> Result<()> {
    let refuse = |v7: &'static str, post_quantum: &'static str| -> Result<()> {
        if pays_post_quantum {
            Err(crate::pay::error::Error::PostQuantumAddress(post_quantum).into())
        } else {
            Err(anyhow!(v7))
        }
    };
    if !network.is_nu_active(NetworkUpgrade::Nu8, BlockHeight::from_u32(height)) {
        return refuse(
            "v7 transactions are not valid before NU8 activates",
            "cannot be paid before the NU8 network upgrade activates",
        );
    }
    let hw = crate::db::get_account_hw(connection, account).await?;
    if crate::ledger::HwKind::from_hw(hw).is_ledger() {
        return refuse(
            "a Ledger account cannot sign a v7 transaction",
            "a Ledger account cannot pay yet",
        );
    }
    if crate::frost::is_group_account(connection, account).await? {
        return refuse(
            "a FROST group cannot sign a v7 transaction",
            "a FROST group cannot pay yet",
        );
    }
    Ok(())
}

/// Build the unsigned PCZT for `plan` out of `material`, targeting
/// `target_height` and expiring `expiry_delta` blocks after it. Touches
/// neither the database nor the network: everything a spend or an output
/// needs was loaded ahead of time.
pub(crate) fn assemble_pczt(
    network: &Network,
    target_height: u32,
    plan: PlanOutputs,
    material: &SpendMaterial,
    issuance: Option<&IssuanceInfo>,
    category: Option<u32>,
    expiry_delta: u32,
) -> Result<PcztPackage> {
    let PlanOutputs {
        mut recipient_states,
        change,
        change_pool,
        cost_per_action,
        has_pool,
        ironwood_active,
        price,
        use_v7,
        ..
    } = plan;
    let SpendMaterial {
        sapling_vk: svk,
        orchard_vk: ovk,
        can_sign,
        change_address,
        transparent_change_address,
        dindex,
        anchors,
        asset_names,
        ..
    } = material;
    let zec_key = [0u8; 32];

    // Fill in ZSA change output addresses
    for rs in &mut recipient_states {
        if rs.recipient.address.is_empty() && rs.asset_base != zec_key.to_vec() {
            rs.recipient.address = change_address.clone();
        }
    }

    // ── Build transaction ────────────────────────────────────────────────
    let build_config = BuildConfig::Standard {
        sapling_anchor: if has_pool[1] {
            sapling_crypto::Anchor::from_bytes(anchors.sapling).into_option()
        } else {
            None
        },
        orchard_anchor: if has_pool[2] {
            orchard::Anchor::from_bytes(anchors.orchard).into_option()
        } else {
            None
        },
        ironwood_anchor: if has_pool[3] {
            orchard::Anchor::from_bytes(anchors.ironwood).into_option()
        } else {
            None
        },
        orchard_padding: BundlePadding::DEFAULT,
        ironwood_padding: BundlePadding::DEFAULT,
    };
    let mut builder = Builder::new(network, BlockHeight::from_u32(target_height), build_config)
        .with_expiry_height(BlockHeight::from_u32(target_height.saturating_add(expiry_delta)));
    if use_v7 {
        builder.propose_version::<Infallible>(TxVersion::V7)?;
    }

    event!(Level::INFO, "Adding Inputs");

    let n_spends: [usize; NUM_POOLS as usize] = [
        material.transparent.len(),
        material.sapling.len(),
        material.orchard.len(),
        material.ironwood.len(),
    ];

    for utxo in &material.transparent {
        let addr = TransparentAddress::PublicKeyHash(utxo.pubkey_hash());
        let coin = TxOut::new(Zatoshis::from_u64(utxo.amount)?, addr.script().into());
        builder.add_transparent_input(
            TransparentInputInfo::from_parts(
                utxo.outpoint.clone(),
                coin,
                SpendInfo::P2pkh {
                    pubkey: utxo.pubkey,
                },
            )
            .map_err(|e: zcash_transparent::builder::Error| anyhow!(e))?,
        );
    }
    for utxo in &material.post_quantum {
        let body = utxo.public_key.single_key_body();
        let coin = pq::Output::new(
            Zatoshis::from_u64(utxo.amount)?,
            pq::Scheme::BONSAI,
            pq::Commitment::from_body(&body),
        );
        builder.add_transparent_pq_input(
            PqInputInfo::from_parts(utxo.outpoint.clone(), coin, zcash_script::script::Code(body.to_vec()))
                .map_err(|e| anyhow!("post-quantum input {:?}: {e:?}", utxo.outpoint))?,
        );
    }
    for spend in &material.sapling {
        let fvk = svk
            .as_ref()
            .ok_or_else(|| anyhow!("No sapling key for spend"))?
            .to_fvk(spend.scope);
        builder.add_sapling_spend::<Infallible>(
            fvk,
            spend.note.clone(),
            spend.merkle_path.clone(),
        )?;
    }
    let orchard_fvk = || {
        ovk.clone()
            .ok_or_else(|| anyhow!("No orchard key for spend"))
    };
    for spend in &material.orchard {
        builder.add_orchard_spend::<Infallible>(
            orchard_fvk()?,
            spend.note,
            spend.merkle_path.clone(),
        )?;
    }
    for spend in &material.ironwood {
        builder.add_ironwood_spend::<Infallible>(
            orchard_fvk()?,
            spend.note,
            spend.merkle_path.clone(),
        )?;
    }

    // ── Add outputs ──────────────────────────────────────────────────────
    event!(Level::INFO, "Adding Outputs");
    let mut n_outputs: [usize; NUM_POOLS as usize] = [0; NUM_POOLS as usize];
    // The addresses of the post-quantum outputs, in output order.
    let mut pq_addresses: Vec<String> = vec![];

    for r in &recipient_states {
        let pool = r.pool_mask.to_best_pool().unwrap();
        let value = Zatoshis::from_u64(r.recipient.amount)?;
        let memo = encode_memo(&r.recipient)?.unwrap_or(MemoBytes::empty());

        n_outputs[pool as usize] += 1;
        match pool {
            0 => {
                if value != Zatoshis::ZERO {
                    match get_transparent_receiver(network, &r.recipient.address)? {
                        TransparentReceiver::Legacy(to) => builder
                            .add_transparent_output(&to, value)
                            .map_err(|e: zcash_transparent::builder::Error| anyhow!(e))?,
                        TransparentReceiver::PqP2sh(to) => {
                            builder.add_transparent_pq_output(pq_output(&to, value));
                            pq_addresses.push(r.recipient.address.clone());
                        }
                    }
                }
            }
            1 => {
                let to = get_sapling_address(network, &r.recipient.address)?;
                builder.add_sapling_output::<Infallible>(
                    svk.as_ref().map(|svk| svk.to_ovk(Scope::External)),
                    to,
                    value,
                    memo,
                )?;
            }
            2 => {
                let to = get_orchard_address(network, &r.recipient.address)?;
                let asset_base = if r.asset_base == [0u8; 32].to_vec() {
                    AssetBase::zatoshi()
                } else {
                    let asset_bytes: [u8; 32] =
                        r.asset_base.clone().try_into().map_err(|v: Vec<u8>| {
                            anyhow!("Invalid asset_base length: expected 32, got {}", v.len())
                        })?;
                    Option::from(AssetBase::from_bytes(&asset_bytes)).ok_or_else(|| {
                        anyhow!("Invalid asset_base bytes: {}", hex::encode(&asset_bytes))
                    })?
                };
                if ironwood_active {
                    // O->O self-send: use change output to avoid dummy-spend
                    // fee inflation (Orchard V3 disables cross-address transfers).
                    if let Some(ref fvk) = ovk {
                        builder.add_orchard_change_output_with_asset::<Infallible>(
                            fvk.clone(),
                            Some(fvk.to_ovk(Scope::External)),
                            to,
                            value,
                            asset_base,
                            MemoBytes::empty(),
                        )?;
                    } else {
                        anyhow::bail!("No orchard key for migration change output");
                    }
                } else {
                    builder.add_orchard_output_with_asset::<Infallible>(
                        ovk.as_ref().map(|ovk| ovk.to_ovk(Scope::External)),
                        to,
                        value,
                        asset_base,
                        memo,
                    )?;
                }
            }
            3 => {
                let to = get_orchard_address(network, &r.recipient.address)?;
                builder.add_ironwood_output::<Infallible>(
                    ovk.as_ref().map(|ovk| ovk.to_ovk(Scope::External)),
                    to,
                    value,
                    memo,
                )?;
            }
            _ => {}
        }
    }

    // ── Add change output ────────────────────────────────────────────────
    if change > 0 {
        let change_addr = transparent_change_address
            .clone()
            .unwrap_or_else(|| change_address.clone());
        match change_pool {
            // Post-quantum when the transaction spends a post-quantum coin
            // (see `SpendMaterial::transparent_change_address`).
            0 => match get_transparent_receiver(network, &change_addr)? {
                TransparentReceiver::Legacy(to) => builder
                    .add_transparent_output(&to, Zatoshis::const_from_u64(change))
                    .map_err(|e: zcash_transparent::builder::Error| anyhow!(e))?,
                TransparentReceiver::PqP2sh(to) => {
                    builder.add_transparent_pq_output(pq_output(
                        &to,
                        Zatoshis::const_from_u64(change),
                    ));
                    pq_addresses.push(change_addr);
                }
            },
            1 => {
                let to = get_sapling_address(network, &change_addr)?;
                builder.add_sapling_output::<Infallible>(
                    svk.as_ref().map(|svk| svk.to_ovk(Scope::External)),
                    to,
                    Zatoshis::const_from_u64(change),
                    MemoBytes::empty(),
                )?;
            }
            2 => {
                let to = get_orchard_address(network, &change_addr)?;
                if ironwood_active {
                    if let Some(ref fvk) = ovk {
                        builder.add_orchard_change_output::<Infallible>(
                            fvk.clone(),
                            Some(fvk.to_ovk(Scope::External)),
                            to,
                            Zatoshis::const_from_u64(change),
                            MemoBytes::empty(),
                        )?;
                    } else {
                        anyhow::bail!("No orchard key for change output");
                    }
                } else {
                    builder.add_orchard_output::<Infallible>(
                        ovk.as_ref().map(|ovk| ovk.to_ovk(Scope::External)),
                        to,
                        Zatoshis::const_from_u64(change),
                        MemoBytes::empty(),
                    )?;
                }
            }
            3 => {
                let to = get_orchard_address(network, &change_addr)?;
                if let Some(ref fvk) = ovk {
                    builder.add_ironwood_output::<Infallible>(
                        Some(fvk.to_ovk(Scope::External)),
                        to,
                        Zatoshis::const_from_u64(change),
                        MemoBytes::empty(),
                    )?;
                } else {
                    anyhow::bail!("No orchard key for ironwood change output");
                }
            }
            _ => {}
        }
    }

    // ── Build PCZT ───────────────────────────────────────────────────────
    info!("Building");
    event!(Level::INFO, "Preparing PCZT");

    // Attach ZsaBuilder before build_for_pczt for fee computation (ZIP-317)
    if let Some(info) = issuance {
        let oaddress = ovk
            .as_ref()
            .ok_or_else(|| anyhow!("No orchard key for issuance"))?
            .address_at(*dindex, Scope::External);
        let zsa = build_zsa_builder(info, oaddress)?;
        builder.set_zsa_builder(zsa);
    }

    // A v7 transaction carries 2 more bytes for each P2PKH input, which the
    // planner priced and the rule adds to the builder's input sizes.
    let v7_legacy_inputs = if use_v7 { material.transparent.len() } else { 0 };
    let r = builder.build_for_pczt(
        UnwrapErr(SysRng),
        &fee_rule(cost_per_action, v7_legacy_inputs),
    )?;
    let sapling_meta = &r.sapling_meta;
    let ironwood_meta = &r.ironwood_meta;

    let pczt = Creator::build_from_parts(r.pczt_parts).unwrap();
    info!("Created");

    let mut asset_names = asset_names.clone();
    for recipient in &recipient_states {
        if let (Ok(asset_base), Some(asset_name)) = (
            recipient.asset_base.as_slice().try_into(),
            recipient.recipient.asset_name.as_ref(),
        ) {
            if !asset_name.is_empty() {
                asset_names.insert(asset_base, asset_name.clone());
            }
        }
    }

    let updater = Updater::new(pczt).map_err(|e| anyhow::anyhow!("invalid PCZT: {e:?}"))?;
    let updater = updater
        .update_transparent_with(|mut u| {
            for (i, utxo) in material.transparent.iter().enumerate() {
                u.update_input_with(i, |mut u| {
                    let derivation_path = vec![utxo.scope, utxo.dindex];
                    let path = Bip32Derivation::parse([0u8; 32], derivation_path).unwrap();
                    u.set_bip32_derivation(utxo.pubkey.serialize(), path);
                    u.set_proprietary("scope".to_string(), utxo.scope.to_le_bytes().to_vec());
                    u.set_proprietary("dindex".to_string(), utxo.dindex.to_le_bytes().to_vec());
                    u.set_proprietary("address".to_string(), utxo.address.clone().into_bytes());
                    u.set_proprietary("uncompressed".to_string(), vec![utxo.uncompressed as u8]);
                    u.set_hash160_preimage(utxo.pubkey_bytes());
                    Ok(())
                })?;
            }
            for (i, address) in pq_addresses.into_iter().enumerate() {
                u.update_pq_output_with(i, |mut output| {
                    output.set_user_address(address);
                    Ok(())
                })?;
            }
            Ok(())
        })
        .unwrap();

    let updater = updater
        .update_sapling_with(|mut u| {
            for (c_input, spend) in material.sapling.iter().enumerate() {
                let bundle_index = sapling_meta.spend_index(c_input).unwrap();
                u.update_spend_with(bundle_index, |mut u| {
                    u.set_proprietary("scope".to_string(), spend.scope.to_le_bytes().to_vec());
                    Ok(())
                })?;
            }
            Ok(())
        })
        .unwrap();

    let updater =
        if BranchId::for_height(network, BlockHeight::from_u32(target_height)) == BranchId::Zsa {
            updater.update_orchard_zsa_with(|u| attach_orchard_asset_names(u, &asset_names))
        } else {
            updater.update_orchard_with(|u| attach_orchard_asset_names(u, &asset_names))
        }
        .map_err(|error| anyhow!("Failed to attach Orchard asset names: {error:?}"))?;

    let pczt = updater.finish();

    // Issuer phase 1: build the AwaitingSighash issue bundle
    let pczt = if let Some(info) = issuance {
        let oaddress = ovk
            .as_ref()
            .ok_or_else(|| anyhow!("No orchard key for issuance"))?
            .address_at(*dindex, Scope::External);
        let zsa_builder = build_zsa_builder(info, oaddress)?;
        Issuer::new(pczt)
            .build_awaiting_sighash(zsa_builder, UnwrapErr(SysRng))
            .map_err(|e| anyhow!("Issuer (phase 1) failed: {e:?}"))?
    } else {
        pczt
    };

    let finalizer = IoFinalizer::new(pczt);
    let pczt = if let Some(info) = issuance {
        let (pczt, shielded_sighash) = finalizer.finalize_io_zsa(UnwrapErr(SysRng)).unwrap();
        // Issuer phase 2: sign the issue bundle
        Issuer::new(pczt)
            .sign(&info.isk, shielded_sighash)
            .map_err(|e| anyhow!("Issuer (phase 2/sign) failed: {e:?}"))?
    } else {
        finalizer.finalize_io(UnwrapErr(SysRng)).unwrap()
    };
    info!("IO Finalized");

    let orchard_indices = pczt
        .orchard()
        .actions()
        .iter()
        .enumerate()
        .filter_map(|(index, action)| action.spend().spend_auth_sig().is_none().then_some(index))
        .collect();
    let pczt_package = PcztPackage {
        pczt: pczt.serialize().unwrap(),
        n_spends: [n_spends[0], n_spends[1], n_spends[2], n_spends[3]],
        sapling_indices: (0..n_spends[1])
            .map(|n| sapling_meta.spend_index(n).unwrap())
            .collect(),
        orchard_indices,
        ironwood_indices: (0..n_spends[3])
            .map(|n| ironwood_meta.spend_action_index(n).unwrap())
            .collect(),
        can_sign: *can_sign,
        can_broadcast: false,
        price,
        category,
        is_issuance: issuance.is_some(),
    };

    Ok(pczt_package)
}
fn encode_memo(recipient: &Recipient) -> Result<Option<MemoBytes>> {
    let text_memo = recipient
        .user_memo
        .as_ref()
        .map(|s| Memo::from_str(s))
        .transpose()?
        .map(MemoBytes::from);
    let byte_memo = recipient
        .memo_bytes
        .as_ref()
        .map(|mb| MemoBytes::from_bytes(mb))
        .transpose()?;
    let memo = text_memo.or(byte_memo);
    Ok(memo)
}

/// The txid of the transaction a PCZT becomes once signed. Since ZIP 244
/// the txid commits to the effects only, not to proofs or signatures, so
/// it is fixed as soon as the PCZT's inputs and outputs are final: signing
/// cannot change it. Building the same payment again gives a new txid.
pub fn pczt_txid(package: &PcztPackage) -> Result<TxId> {
    let pczt = Pczt::parse(&package.pczt).map_err(|error| anyhow!("invalid PCZT: {error:?}"))?;
    pczt.txid()
        .map_err(|error| anyhow!("the PCZT has no final txid: {error:?}"))
}

pub async fn extract_transaction(package: &PcztPackage) -> Result<Vec<u8>> {
    let span = span!(Level::INFO, "transaction");
    span.in_scope(|| {
        info!("Building tx");
    });

    let pczt = Pczt::parse(&package.pczt)
        .map_err(|error| anyhow!("failed to parse PCZT for extraction: {error:?}"))?;
    crate::pay::sign::validate_package(package, &pczt)?;

    let sapling_vks = if has_sapling(&pczt) {
        Some(get_sapling_prover().await?.verifying_keys())
    } else {
        None
    };
    let mut tx_extractor = TransactionExtractor::new(pczt);
    if let Some((svk, ovk)) = sapling_vks.as_ref() {
        tx_extractor = tx_extractor.with_sapling(svk, ovk);
    }
    match tx_extractor.extract(UnwrapErr(SysRng)) {
        Ok(tx) => {
            if let Some(bundle) = tx.sapling_bundle() {
                let vb: i64 = (*bundle.value_balance()).into();
                info!(
                    "Sapling verify OK: spends={} outputs={} valueBalance={}",
                    bundle.shielded_spends().len(),
                    bundle.shielded_outputs().len(),
                    vb
                );
            }
            let mut tx_bytes = vec![];
            tx.write(&mut tx_bytes).unwrap();
            info!("Tx Extracted");
            span.in_scope(|| {
                info!("Tx Ready - {} bytes", tx_bytes.len());
            });
            return Ok(tx_bytes);
        }
        Err(e) => {
            info!("Extraction failed: {:?}", e);
            return Err(anyhow!("Extraction failed: {:?}", e));
        }
    }
}

struct MyTransparentAddress(TransparentAddress);
impl TryFromAddress for MyTransparentAddress {
    type Error = ();

    fn try_from_unified(
        _net: NetworkType,
        data: zcash_address::unified::Address,
    ) -> std::result::Result<Self, ConversionError<Self::Error>> {
        let ua = UnifiedAddress::try_from(data).unwrap();
        ua.transparent()
            .and_then(|receiver| receiver.legacy())
            .map(|v| MyTransparentAddress(*v))
            .ok_or(ConversionError::User(()))
    }

    fn try_from_transparent_p2pkh(
        _net: NetworkType,
        data: [u8; 20],
    ) -> Result<Self, ConversionError<Self::Error>> {
        Ok(MyTransparentAddress(TransparentAddress::PublicKeyHash(
            data,
        )))
    }

    fn try_from_tex(
        _net: NetworkType,
        data: [u8; 20],
    ) -> std::result::Result<Self, ConversionError<Self::Error>> {
        Ok(MyTransparentAddress(TransparentAddress::PublicKeyHash(
            data,
        )))
    }

    fn try_from_transparent_p2sh(
        _net: NetworkType,
        data: [u8; 20],
    ) -> std::result::Result<Self, ConversionError<Self::Error>> {
        Ok(MyTransparentAddress(TransparentAddress::ScriptHash(data)))
    }
}

/// The receiver in `address`, a payee's or a stored one, that a transparent
/// output pays.
pub(crate) fn get_transparent_receiver(network: &Network, address: &str) -> Result<TransparentReceiver> {
    if let Ok(ua) = UnifiedAddress::decode(network, address) {
        if let Some(pq) = ua.pq_p2sh() {
            return Ok(TransparentReceiver::PqP2sh(*pq));
        }
    }
    get_transparent_address(network, address).map(TransparentReceiver::Legacy)
}

/// The post-quantum output (ZIP 273) that pays `value` to `receiver`.
fn pq_output(receiver: &PqP2shReceiver, value: Zatoshis) -> pq::Output<Zatoshis> {
    pq::Output::new(
        value,
        pq::Scheme::from_byte(receiver.scheme().to_u8()),
        pq::Commitment::from_bytes(*receiver.commitment()),
    )
}

/// The size in bytes ZIP 317 prices an output to `receiver` at.
fn transparent_output_size(receiver: &TransparentReceiver) -> u64 {
    let size = match receiver {
        TransparentReceiver::Legacy(to) => {
            TxOut::new(Zatoshis::ZERO, to.script().into()).serialized_size()
        }
        TransparentReceiver::PqP2sh(to) => pq_output(to, Zatoshis::ZERO).serialized_size(),
    };
    size as u64
}

fn get_transparent_address(network: &Network, address: &str) -> Result<TransparentAddress> {
    let addr = ZcashAddress::try_from_encoded(address)?;
    if addr.can_receive_as(zcash_protocol::PoolType::Transparent) {
        // A post-quantum receiver also counts as transparent, but has no
        // legacy address.
        let taddr: MyTransparentAddress = addr
            .convert_if_network(network.network_type())
            .map_err(|_| anyhow!("Not a P2PKH or P2SH address for this network: {address}"))?;
        return Ok(taddr.0);
    }
    anyhow::bail!("Invalid transparent address: {address}");
}

fn get_sapling_address(network: &Network, address: &str) -> Result<PaymentAddress> {
    if let Ok(addr) = PaymentAddress::decode(network, address) {
        return Ok(addr);
    }
    if let Ok(addr) = UnifiedAddress::decode(network, address) {
        let addr = addr
            .sapling()
            .ok_or_else(|| anyhow!("Address has no sapling receiver: {address}"))?;
        Ok(*addr)
    } else {
        anyhow::bail!("Invalid sapling address: {address}");
    }
}

fn get_orchard_address(network: &Network, address: &str) -> Result<Address> {
    if let Ok(addr) = UnifiedAddress::decode(network, address) {
        let addr = addr
            .orchard()
            .ok_or_else(|| anyhow!("Address has no orchard receiver: {address}"))?;
        Ok(*addr)
    } else {
        anyhow::bail!("Invalid orchard address: {address}");
    }
}

pub async fn fetch_unspent_notes_grouped_by_pool(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<Vec<InputNote>> {
    let unspent_notes = sqlx::query(
        "SELECT a.id_note, a.height, a.pool, a.value, a.id_asset, a.taddress,
                COALESCE(ast.asset_base, X'0000000000000000000000000000000000000000000000000000000000000000') as asset_base,
                COALESCE(t.uncompressed, FALSE) as uncompressed,
                COALESCE(t.scope, 0) = 2 as post_quantum
        FROM notes a
        LEFT JOIN spends b ON a.id_note = b.id_note
        LEFT JOIN assets ast ON a.id_asset = ast.id_asset
        LEFT JOIN transparent_address_accounts t ON a.taddress = t.id_taddress
        WHERE b.id_note IS NULL AND a.account = ?
        AND locked = 0
        ORDER BY a.pool",
    )
    .bind(account)
    .map(|row: SqliteRow| {
        let id_note: u32 = row.get(0);
        let height: u32 = row.get(1);
        let pool: u8 = row.get(2);
        let value: i64 = row.get(3);
        let id_asset: Option<i64> = row.get(4);
        let taddress: Option<i64> = row.get(5);
        let asset_base: Vec<u8> = row.get(6);
        let uncompressed: bool = row.get(7);
        let post_quantum: bool = row.get(8);
        InputNote {
            id: id_note,
            height,
            amount: value as u64,
            remaining: value as u64,
            pool,
            id_asset: id_asset.map(|v| v as u32),
            asset_base,
            taddress: taddress.map(|v| v as u32),
            uncompressed,
            post_quantum,
            locked: false,
        }
    })
    .fetch_all(connection)
    .await?;

    Ok(unspent_notes)
}

pub async fn fetch_unspent_notes_by_pool(
    connection: &mut SqliteConnection,
    account: u32,
) -> Result<Vec<Vec<InputNote>>> {
    let unspent_notes = sqlx::query(
        "SELECT a.id_note, a.height, a.pool, a.value, a.id_asset, a.taddress,
                COALESCE(ast.asset_base, X'0000000000000000000000000000000000000000000000000000000000000000') as asset_base,
                COALESCE(t.uncompressed, FALSE) as uncompressed,
                COALESCE(t.scope, 0) = 2 as post_quantum,
                a.locked
        FROM notes a
        LEFT JOIN spends b ON a.id_note = b.id_note
        LEFT JOIN assets ast ON a.id_asset = ast.id_asset
        LEFT JOIN transparent_address_accounts t ON a.taddress = t.id_taddress
        WHERE b.id_note IS NULL AND a.account = ?",
    )
    .bind(account)
    .map(|row: SqliteRow| {
        let id_note: u32 = row.get(0);
        let height: u32 = row.get(1);
        let pool: u8 = row.get(2);
        let value: i64 = row.get(3);
        let id_asset: Option<i64> = row.get(4);
        let taddress: Option<i64> = row.get(5);
        let asset_base: Vec<u8> = row.get(6);
        let uncompressed: bool = row.get(7);
        let post_quantum: bool = row.get(8);
        let locked: bool = row.get(9);
        InputNote {
            id: id_note,
            height,
            amount: value as u64,
            remaining: value as u64,
            pool,
            id_asset: id_asset.map(|v| v as u32),
            asset_base,
            taddress: taddress.map(|v| v as u32),
            uncompressed,
            post_quantum,
            locked,
        }
    })
    .fetch_all(connection)
    .await?;

    let mut result: Vec<Vec<InputNote>> = vec![vec![]; NUM_POOLS as usize];
    for note in unspent_notes {
        let pool = note.pool as usize;
        anyhow::ensure!(pool < NUM_POOLS, "unexpected pool {pool}");
        result[pool].push(note);
    }
    Ok(result)
}

/// Whether `pczt` has a Sapling spend or output. Only then are the Sapling
/// parameters needed: an empty bundle is neither proved nor verified.
pub(crate) fn has_sapling(pczt: &Pczt) -> bool {
    !pczt.sapling().spends().is_empty() || !pczt.sapling().outputs().is_empty()
}

/// How long the Sapling parameters may take to download.
pub(crate) const SAPLING_PARAMS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

/// Whether `pczt` needs the Sapling parameters and they are not on disk.
fn sapling_params_missing(pczt: &Pczt) -> bool {
    has_sapling(pczt) && !crate::api::sapling::check_sapling_params().downloaded
}

/// Downloads the Sapling parameters over `route`, the wallet's transport,
/// when `pczt` has a Sapling spend or output and they are not on disk. Every
/// caller that signs or extracts a PCZT runs it first: [`get_sapling_prover`]
/// only reads them from disk.
pub(crate) async fn ensure_sapling_params(route: &crate::net::http::Route, pczt: &Pczt) -> Result<()> {
    if sapling_params_missing(pczt) {
        crate::api::sapling::download_sapling_params_over(route)
            .await
            .map_err(|error| error.context("Cannot download the Sapling parameters"))?;
    }
    Ok(())
}

/// [`ensure_sapling_params`] for `package`, over the transport of the wallet
/// `c`. A package that does not parse is left to the signer to refuse.
pub(crate) async fn ensure_sapling_params_for(
    c: &crate::api::coin::Coin,
    package: &PcztPackage,
) -> Result<()> {
    let Ok(pczt) = Pczt::parse(&package.pczt) else {
        return Ok(());
    };
    if !sapling_params_missing(&pczt) {
        return Ok(());
    }
    ensure_sapling_params(&c.route(SAPLING_PARAMS_TIMEOUT)?, &pczt).await
}

pub async fn get_sapling_prover() -> Result<&'static LocalTxProver> {
    static PROVER: tokio::sync::OnceCell<LocalTxProver> = tokio::sync::OnceCell::const_new();
    PROVER
        .get_or_try_init(|| async {
            #[cfg(feature = "bundled-sapling-params")]
            {
                // Parameters compiled into the binary — never touch disk or network.
                return Ok(LocalTxProver::bundled());
            }
            #[cfg(not(feature = "bundled-sapling-params"))]
            {
                let params_dir = crate::api::sapling::resolve_params_dir().ok_or_else(|| {
                    anyhow::anyhow!("Failed to resolve Sapling parameters directory")
                })?;
                let spend_path = params_dir.join(zcash_proofs::SAPLING_SPEND_NAME);
                let output_path = params_dir.join(zcash_proofs::SAPLING_OUTPUT_NAME);

                // Never downloaded here: no wallet handle reaches this far,
                // so a download would bypass the wallet's transport. The
                // callers fetch them first, with ensure_sapling_params.
                anyhow::ensure!(
                    spend_path.exists() && output_path.exists(),
                    "the Sapling parameters are not downloaded"
                );
                Ok(LocalTxProver::new(&spend_path, &output_path))
            }
        })
        .await
}
pub static ORCHARD_VANILLA_PK: LazyLock<ProvingKey> =
    LazyLock::new(|| ProvingKey::build(orchard::circuit::OrchardCircuitVersion::FixedPostNu6_2));
pub static ORCHARD_ZSA_PK: LazyLock<ProvingKey> = LazyLock::new(|| ProvingKey::build_zsa());
pub static IRONWOOD_PK: LazyLock<ProvingKey> =
    LazyLock::new(|| ProvingKey::build(orchard::circuit::OrchardCircuitVersion::PostNu6_3));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OrchardProvingKeyKind {
    Vanilla,
    Zsa,
    Ironwood,
}

fn orchard_proving_key_kind(branch_id: BranchId) -> OrchardProvingKeyKind {
    match branch_id {
        BranchId::Zsa => OrchardProvingKeyKind::Zsa,
        BranchId::Nu6_3 | BranchId::Nu7 | BranchId::Nu8 => OrchardProvingKeyKind::Ironwood,
        // Listed, so that the next upgrade does not compile until its circuit
        // is chosen here.
        BranchId::Sprout
        | BranchId::Overwinter
        | BranchId::Sapling
        | BranchId::Blossom
        | BranchId::Heartwood
        | BranchId::Canopy
        | BranchId::Nu5
        | BranchId::Nu6
        | BranchId::Nu6_1
        | BranchId::Nu6_2 => OrchardProvingKeyKind::Vanilla,
    }
}

pub(crate) fn get_orchard_pk(consensus_branch_id: u32) -> Result<&'static ProvingKey> {
    // ZSA and Ironwood are mutually exclusive hard forks with different
    // V6 version group IDs and circuit versions.
    let branch_id = BranchId::try_from(consensus_branch_id)
        .map_err(|_| anyhow!("unsupported consensus branch ID: {consensus_branch_id:#x}"))?;
    Ok(match orchard_proving_key_kind(branch_id) {
        OrchardProvingKeyKind::Vanilla => &ORCHARD_VANILLA_PK,
        OrchardProvingKeyKind::Zsa => &ORCHARD_ZSA_PK,
        OrchardProvingKeyKind::Ironwood => &IRONWOOD_PK,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{orchard_proving_key_kind, BranchId, OrchardProvingKeyKind};

    #[test]
    fn ironwood_activation_selects_ironwood_orchard_proving_key() {
        assert_eq!(
            orchard_proving_key_kind(BranchId::Nu6_3),
            OrchardProvingKeyKind::Ironwood,
        );
        assert_eq!(
            orchard_proving_key_kind(BranchId::Nu6_2),
            OrchardProvingKeyKind::Vanilla,
        );
    }

    #[test]
    fn zsa_selects_zsa_orchard_proving_key() {
        assert_eq!(
            orchard_proving_key_kind(BranchId::Zsa),
            OrchardProvingKeyKind::Zsa,
        );
    }

    #[test]
    fn official_nu7_selects_ironwood_not_zsa() {
        assert_eq!(
            orchard_proving_key_kind(BranchId::Nu7),
            OrchardProvingKeyKind::Ironwood,
        );
        assert_eq!(
            orchard_proving_key_kind(BranchId::Nu8),
            OrchardProvingKeyKind::Ironwood,
        );
    }

    #[test]
    fn coin_three_retains_deployed_zsa_branch_id() {
        let zsa_network = crate::api::coin::Coin::new(Some(3)).network();
        let branch = BranchId::for_height(
            &zsa_network,
            zcash_protocol::consensus::BlockHeight::from_u32(1),
        );
        assert_eq!(branch, BranchId::Zsa);
        assert_eq!(u32::from(branch), 0x7719_0ad8);
        assert_ne!(branch, BranchId::Nu7);
    }

    #[test]
    fn tex_addresses_are_detected() {
        use super::is_tex;
        use crate::api::coin::Network;
        // Test vectors from zcash_address encoding.rs (same hash as the
        // t1.../tm... P2PKH addresses on the same line).
        assert!(is_tex(&Network::Main, "tex1s2rt77ggv6q989lr49rkgzmh5slsksa9khdgte").unwrap());
        assert!(!is_tex(&Network::Main, "t1VmmGiyjVNeCjxDZzg7vZmd99WyzVby9yC").unwrap());
        assert!(is_tex(
            &Network::Test,
            "textest1qyqszqgpqyqszqgpqyqszqgpqyqszqgpfcjgfy"
        )
        .unwrap());
        assert!(!is_tex(&Network::Test, "tm9ofD7kHR7AF8MsJomEzLqGcrLCBkD9gDj").unwrap());
    }

    // ------------------------------------------------------------------
    // Fixtures and helpers for the pure planning-core tests below.
    // These exercise `plan_outputs` — the note-selection and output-planning
    // logic lifted out of `plan_transaction` — with no DB, client, or prover.
    // ------------------------------------------------------------------
    // ------------------------------------------------------------------
    // `assemble_pczt` with fabricated material: no DB, client, or prover.
    // Transparent-only, so no merkle paths or anchors are needed.
    // ------------------------------------------------------------------
    pub(crate) mod assembly {
        use super::super::*;
        use crate::pay::fee::LEGACY_COST_PER_ACTION;
        use zcash_primitives::transaction::builder::BLOSSOM_DEFAULT_TX_EXPIRY_DELTA;
        use crate::pay::material::{Anchors, PqPublicKey, PqUtxo, SpendMaterial, Utxo};
        use crate::pay::pool::ALL_POOLS;
        use secp256k1::{PublicKey, SecretKey};
        use zcash_transparent::bundle::OutPoint;

        const COIN: u64 = 1_000_000;
        const PAID: u64 = 100_000;

        /// Regtest activates Ironwood (NU6.3) at height 250, where the
        /// builder's suggested transaction version becomes v6.
        fn regtest() -> Network {
            crate::api::coin::Coin::new(Some(2)).network()
        }

        fn pubkey() -> PublicKey {
            let sk = SecretKey::from_secret_bytes([1u8; 32]).unwrap();
            PublicKey::from_secret_key(&sk)
        }

        fn utxo(network: &Network) -> Utxo {
            let mut utxo = Utxo {
                outpoint: OutPoint::new([7u8; 32], 1),
                amount: COIN,
                pubkey: pubkey(),
                scope: 0,
                dindex: 3,
                address: String::new(),
                uncompressed: false,
            };
            utxo.address = TransparentAddress::PublicKeyHash(utxo.pubkey_hash()).encode(network);
            utxo
        }

        fn change_address(network: &Network) -> String {
            TransparentAddress::PublicKeyHash([9u8; 20]).encode(network)
        }

        fn recipient_address(network: &Network) -> String {
            TransparentAddress::PublicKeyHash([5u8; 20]).encode(network)
        }

        /// The post-quantum address the loader gives for transparent change
        /// when a post-quantum coin is spent.
        fn pq_change_address(network: &Network) -> String {
            use zcash_address::unified::PqScheme;
            let receiver = PqP2shReceiver::from_parts(PqScheme::BONSAI, [3; 32]);
            UnifiedAddress::from_pq_p2sh_receiver(None, receiver, None, None).encode(network)
        }

        /// One transparent coin paying one transparent recipient, with
        /// transparent change.
        fn transparent_plan(network: &Network, height: u32) -> PlanOutputs {
            let recipient = Recipient {
                address: recipient_address(network),
                amount: PAID,
                ..Recipient::default()
            };
            transparent_plan_for(network, height, vec![recipient])
        }

        fn transparent_plan_for(
            network: &Network,
            height: u32,
            recipients: Vec<Recipient>,
        ) -> PlanOutputs {
            let mut input_pools = vec![vec![]; NUM_POOLS];
            input_pools[0].push(InputNote {
                id: 1,
                height: 100,
                amount: COIN,
                remaining: COIN,
                pool: 0,
                id_asset: None,
                asset_base: vec![],
                taddress: Some(1),
                uncompressed: false,
                post_quantum: false,
                locked: false,
            });
            let plan = plan_outputs(PlanInputs {
                network,
                height,
                cost_per_action: LEGACY_COST_PER_ACTION,
                input_pools,
                request: PaymentRequest {
                    recipients,
                    src_pools: ALL_POOLS,
                    ..Default::default()
                },
                mode: PlanMode::Standard,
            })
            .unwrap();
            assert_eq!(plan.change_pool, 0, "transparent change expected");
            assert!(plan.change > 0);
            plan
        }

        fn material(network: &Network, can_sign: bool) -> SpendMaterial {
            SpendMaterial {
                transparent: vec![utxo(network)],
                post_quantum: vec![],
                sapling: vec![],
                orchard: vec![],
                ironwood: vec![],
                sapling_vk: None,
                orchard_vk: None,
                can_sign,
                change_address: change_address(network),
                transparent_change_address: Some(change_address(network)),
                dindex: 3,
                anchors: Anchors {
                    sapling: [0u8; 32],
                    orchard: [0u8; 32],
                    ironwood: [0u8; 32],
                },
                asset_names: HashMap::new(),
            }
        }

        /// A planner-built package spending one transparent coin, for the
        /// signer tests that mutate it.
        pub(crate) fn transparent_package() -> PcztPackage {
            transparent_package_at(300, false)
        }

        fn assemble_at(height: u32, use_v7: bool) -> Result<PcztPackage> {
            let n = regtest();
            let mut plan = transparent_plan(&n, height);
            plan.use_v7 = use_v7;
            let m = material(&n, true);
            assemble_pczt(&n, height, plan, &m, None, Some(4), BLOSSOM_DEFAULT_TX_EXPIRY_DELTA)
        }

        /// The same package built at `height`, as v7 when `use_v7`.
        pub(crate) fn transparent_package_at(height: u32, use_v7: bool) -> PcztPackage {
            assemble_at(height, use_v7).unwrap()
        }

        /// The address [`transparent_package`] pays, and how much.
        pub(crate) fn paid() -> (String, u64) {
            (recipient_address(&regtest()), PAID)
        }

        /// A transparent coin paid to a Sapling address: a package whose
        /// only Sapling part is an output.
        pub(crate) fn sapling_output_package() -> PcztPackage {
            let n = regtest();
            let sapling = sapling_crypto::zip32::ExtendedSpendingKey::master(&[3u8; 32])
                .unwrap()
                .default_address()
                .1
                .encode(&n);
            let recipient = Recipient {
                address: sapling,
                amount: PAID,
                ..Recipient::default()
            };
            let plan = transparent_plan_for(&n, 300, vec![recipient]);
            let m = material(&n, true);
            assemble_pczt(&n, 300, plan, &m, None, None, BLOSSOM_DEFAULT_TX_EXPIRY_DELTA).unwrap()
        }

        /// A payment without a Sapling spend or output does not need the
        /// Sapling parameters, and is extracted without their verifying
        /// keys; one with a Sapling output needs them.
        #[test]
        fn only_a_sapling_payment_needs_the_sapling_parameters() {
            let package = transparent_package();
            assert!(!has_sapling(&Pczt::parse(&package.pczt).unwrap()));
            signed_tx(&package);

            let pczt = Pczt::parse(&sapling_output_package().pczt).unwrap();
            assert!(pczt.sapling().spends().is_empty());
            assert!(has_sapling(&pczt));
        }

        /// The parameters are fetched only for a payment with Sapling, and
        /// only when they are not on disk. The route goes through a proxy
        /// on a closed local port, so every request fails without leaving
        /// the machine, and a payment that succeeds over it fetched nothing.
        #[tokio::test]
        async fn the_sapling_parameters_are_fetched_only_when_needed() {
            let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let proxy = format!("http://{}", closed.local_addr().unwrap());
            drop(closed);
            let dead = crate::net::http::Route::new(3, &proxy, std::time::Duration::from_secs(1)).unwrap();
            let transparent = Pczt::parse(&transparent_package().pczt).unwrap();
            ensure_sapling_params(&dead, &transparent).await.unwrap();

            let sapling = Pczt::parse(&sapling_output_package().pczt).unwrap();
            let on_disk = crate::api::sapling::check_sapling_params().downloaded;
            let fetched = ensure_sapling_params(&dead, &sapling).await;
            assert_eq!(fetched.is_ok(), on_disk, "{fetched:?}");
        }

        /// That payment signed and extracted, as a node would serve it.
        pub(crate) fn transparent_tx_at(height: u32, use_v7: bool) -> Vec<u8> {
            signed_tx(&transparent_package_at(height, use_v7))
        }

        fn signed_tx(package: &PcztPackage) -> Vec<u8> {
            use pczt::roles::{signer::Signer, spend_finalizer::SpendFinalizer};
            let pczt = Pczt::parse(&package.pczt).unwrap();
            let inputs = pczt.transparent().inputs().len();
            let mut signer = Signer::new(pczt).unwrap();
            let sk = SecretKey::from_secret_bytes([1u8; 32]).unwrap();
            // Every transparent coin of the fixtures is held by `pubkey()`.
            for index in 0..inputs {
                let sighash = signer.transparent_sighash(index).unwrap();
                let sig = secp256k1::ecdsa::sign(secp256k1::Message::from_digest(sighash), &sk);
                signer.append_transparent_signature(index, sig).unwrap();
            }
            let pczt = SpendFinalizer::new(signer.finish()).finalize_spends().unwrap();
            let tx = TransactionExtractor::new(pczt).extract(UnwrapErr(SysRng)).unwrap();
            let mut bytes = vec![];
            tx.write(&mut bytes).unwrap();
            bytes
        }

        /// A payment to the post-quantum `address` at height 360, signed and
        /// extracted: its output 0 is the change and output 1 the payment.
        pub(crate) fn post_quantum_tx(address: &str) -> Vec<u8> {
            let n = regtest();
            let recipient = Recipient {
                address: address.to_string(),
                amount: PAID,
                ..Recipient::default()
            };
            let plan = transparent_plan_for(&n, 360, vec![recipient]);
            let m = material(&n, true);
            let package =
                assemble_pczt(&n, 360, plan, &m, None, None, BLOSSOM_DEFAULT_TX_EXPIRY_DELTA)
                    .unwrap();
            signed_tx(&package)
        }

        /// A payment of PAID at height 360 from one post-quantum coin worth
        /// COIN, held by the key `public_key`, as the planner builds it.
        pub(crate) fn post_quantum_spend_package(public_key: &[u8]) -> PcztPackage {
            let n = regtest();
            let mut input_pools = vec![vec![]; NUM_POOLS];
            input_pools[0].push(InputNote {
                id: 1,
                height: 355,
                amount: COIN,
                remaining: COIN,
                pool: 0,
                id_asset: None,
                asset_base: vec![],
                taddress: Some(1),
                uncompressed: false,
                post_quantum: true,
                locked: false,
            });
            let plan = plan_outputs(PlanInputs {
                network: &n,
                height: 360,
                cost_per_action: LEGACY_COST_PER_ACTION,
                input_pools,
                request: PaymentRequest {
                    recipients: vec![Recipient {
                        address: recipient_address(&n),
                        amount: PAID,
                        ..Recipient::default()
                    }],
                    src_pools: ALL_POOLS,
                    ..Default::default()
                },
                mode: PlanMode::Standard,
            })
            .unwrap();
            assert!(plan.use_v7);
            let mut m = material(&n, true);
            m.transparent.clear();
            m.post_quantum.push(PqUtxo {
                outpoint: OutPoint::new([9u8; 32], 0),
                amount: COIN,
                public_key: PqPublicKey::from_bytes(public_key).unwrap(),
            });
            m.transparent_change_address = Some(pq_change_address(&n));
            assemble_pczt(&n, 360, plan, &m, None, None, BLOSSOM_DEFAULT_TX_EXPIRY_DELTA).unwrap()
        }

        /// `n` compressed-key coins of 100,000 paying one zatoshi more than
        /// `n - 1` of them hold, so that all are spent, planned and built at
        /// height 360, after NU8. The builder refuses a plan whose fee is not
        /// exactly its own.
        fn legacy_inputs_package(n: usize, use_v7: bool) -> (u64, PcztPackage) {
            const VALUE: u64 = 100_000;
            let net = regtest();
            let mut input_pools = vec![vec![]; NUM_POOLS];
            let mut m = material(&net, true);
            m.transparent.clear();
            for i in 0..n {
                input_pools[0].push(InputNote {
                    id: i as u32 + 1,
                    height: 100,
                    amount: VALUE,
                    remaining: VALUE,
                    pool: 0,
                    id_asset: None,
                    asset_base: vec![],
                    taddress: Some(1),
                    uncompressed: false,
                    post_quantum: false,
                    locked: false,
                });
                m.transparent.push(Utxo {
                    outpoint: OutPoint::new([7u8; 32], i as u32),
                    amount: VALUE,
                    ..utxo(&net)
                });
            }
            let plan = plan_outputs(PlanInputs {
                network: &net,
                height: 360,
                cost_per_action: LEGACY_COST_PER_ACTION,
                input_pools,
                request: PaymentRequest {
                    recipients: vec![Recipient {
                        address: recipient_address(&net),
                        amount: (n as u64 - 1) * VALUE + 1,
                        ..Recipient::default()
                    }],
                    src_pools: ALL_POOLS,
                    use_v7,
                    ..Default::default()
                },
                mode: PlanMode::Standard,
            })
            .unwrap();
            let used = plan.input_pools[0].iter().filter(|n| n.is_used()).count();
            assert_eq!(used, n, "every coin is needed");
            assert_eq!(plan.change_pool, 0);
            let fee = plan.fee;
            let package =
                assemble_pczt(&net, 360, plan, &m, None, None, BLOSSOM_DEFAULT_TX_EXPIRY_DELTA)
                    .unwrap();
            (fee, package)
        }

        /// ZIP 317 logical actions of a transparent-only transaction as
        /// zebra 8.0.0-rc.1 counts them from NU8 (`conventional_actions`):
        /// each input at its serialized size, 2 bytes more in v7, per 160
        /// bytes, and each output at its serialized size, per 34 bytes.
        ///
        /// The fixtures' signer grinds for a short R, so its inputs are 148
        /// bytes. Another signer's may be 149, with a 72-byte DER signature:
        /// a `scriptSig` counts at least that.
        fn zebra_actions(tx: &[u8]) -> u64 {
            // Pushes of a 72-byte signature with its sighash type, and of a
            // compressed key.
            const LONGEST_SCRIPT_SIG: u64 = 1 + 73 + 1 + 33;
            use zcash_primitives::transaction::fees::transparent::OutputView as _;
            let tx = crate::net::read_transaction(&mut &tx[..], BranchId::Nu8).unwrap();
            let sighash_info = if tx.version() == TxVersion::V7 { 2 } else { 0 };
            let bundle = tx.transparent_bundle().unwrap();
            let inputs: u64 = bundle
                .vin()
                .iter()
                .map(|input| {
                    let script =
                        (input.script_sig().0 .0.len() as u64).max(LONGEST_SCRIPT_SIG);
                    assert!(script < 253, "a one-byte CompactSize");
                    36 + 1 + script + 4 + sighash_info
                })
                .sum();
            let outputs: u64 = bundle.vout().iter().map(|o| o.serialized_size() as u64).sum();
            inputs.div_ceil(160).max(outputs.div_ceil(34)).max(2)
        }

        /// From NU8, 16 compressed-key inputs cost 15 actions in v6, and 16
        /// in v7, which counts 2 more bytes for each (#1736).
        #[test]
        fn legacy_inputs_are_priced_by_revision_3_after_nu8() {
            for (use_v7, actions) in [(false, 15), (true, 16)] {
                let (fee, _) = legacy_inputs_package(16, use_v7);
                assert_eq!(fee, actions * LEGACY_COST_PER_ACTION, "v7: {use_v7}");
            }
        }

        /// A signed payment never pays less than zebra asks for, whatever
        /// the number of inputs and the version.
        #[test]
        fn a_payment_never_pays_less_than_zebra_asks() {
            for n in [1, 2, 3, 8, 15, 16] {
                for use_v7 in [false, true] {
                    let (fee, package) = legacy_inputs_package(n, use_v7);
                    let zebra = zebra_actions(&signed_tx(&package)) * LEGACY_COST_PER_ACTION;
                    assert!(fee >= zebra, "{n} inputs, v7: {use_v7}: pays {fee}, zebra asks {zebra}");
                }
            }
        }

        /// Seven P2PKH coins beside a post-quantum one count their 2 v7 bytes
        /// each: 7 × 152 + 7,903 = 8,967 bytes, 57 actions where 56 without
        /// them. The solver adds them when it picks the post-quantum coin,
        /// and the builder agrees.
        #[test]
        fn legacy_coins_beside_a_post_quantum_one_count_their_sighash_info() {
            use crate::pay::fee::REDUCED_COST_PER_ACTION;
            const LEGACY: u64 = 100_000;
            const PQ: u64 = 1_000_000;
            let net = regtest();
            let note = |id: u32, amount: u64, post_quantum: bool| InputNote {
                id,
                height: 100,
                amount,
                remaining: amount,
                pool: 0,
                id_asset: None,
                asset_base: vec![],
                taddress: Some(if post_quantum { 2 } else { 1 }),
                uncompressed: false,
                post_quantum,
                locked: false,
            };
            let mut input_pools = vec![vec![]; NUM_POOLS];
            let mut m = material(&net, true);
            m.transparent.clear();
            for i in 0..7u32 {
                input_pools[0].push(note(i + 1, LEGACY, false));
                m.transparent.push(Utxo {
                    outpoint: OutPoint::new([7u8; 32], i),
                    amount: LEGACY,
                    ..utxo(&net)
                });
            }
            input_pools[0].push(note(8, PQ, true));
            m.post_quantum.push(PqUtxo {
                outpoint: OutPoint::new([9u8; 32], 0),
                amount: PQ,
                public_key: PqPublicKey::from_bytes(&[7; 40]).unwrap(),
            });
            m.transparent_change_address = Some(pq_change_address(&net));
            // Six P2PKH coins and the post-quantum one fall short.
            let plan = plan_outputs(PlanInputs {
                network: &net,
                height: 360,
                cost_per_action: REDUCED_COST_PER_ACTION,
                input_pools,
                request: PaymentRequest {
                    recipients: vec![Recipient {
                        address: recipient_address(&net),
                        amount: 1_600_000,
                        ..Recipient::default()
                    }],
                    src_pools: ALL_POOLS,
                    ..Default::default()
                },
                mode: PlanMode::Standard,
            })
            .unwrap();
            assert!(plan.use_v7);
            assert_eq!(plan.input_pools[0].iter().filter(|n| n.is_used()).count(), 8);
            // 5 × 7 × 152 + 7,903 = 13,223 weighted bytes: 17 actions of 800.
            assert_eq!(plan.fee, 17 * REDUCED_COST_PER_ACTION);
            assemble_pczt(&net, 360, plan, &m, None, None, BLOSSOM_DEFAULT_TX_EXPIRY_DELTA)
                .unwrap();
        }

        /// Pays `recipients` at height 360 from `legacy` P2PKH coins and,
        /// with `post_quantum`, one post-quantum coin, with the change
        /// address the loader picks for them. Every coin must be spent.
        /// Returns the plan's change and fee, and the built package.
        fn change_package(
            legacy: &[u64],
            post_quantum: Option<u64>,
            recipients: Vec<Recipient>,
        ) -> (u64, u64, PcztPackage) {
            use crate::pay::fee::REDUCED_COST_PER_ACTION;
            let net = regtest();
            let note = |id: u32, amount: u64, post_quantum: bool| InputNote {
                id,
                height: 100,
                amount,
                remaining: amount,
                pool: 0,
                id_asset: None,
                asset_base: vec![],
                taddress: Some(if post_quantum { 2 } else { 1 }),
                uncompressed: false,
                post_quantum,
                locked: false,
            };
            let mut input_pools = vec![vec![]; NUM_POOLS];
            let mut m = material(&net, true);
            m.transparent.clear();
            for (i, &amount) in legacy.iter().enumerate() {
                input_pools[0].push(note(i as u32 + 1, amount, false));
                m.transparent.push(Utxo {
                    outpoint: OutPoint::new([7u8; 32], i as u32),
                    amount,
                    ..utxo(&net)
                });
            }
            if let Some(amount) = post_quantum {
                input_pools[0].push(note(100, amount, true));
                m.post_quantum.push(PqUtxo {
                    outpoint: OutPoint::new([9u8; 32], 0),
                    amount,
                    public_key: PqPublicKey::from_bytes(&[7; 40]).unwrap(),
                });
                m.transparent_change_address = Some(pq_change_address(&net));
            }
            let plan = plan_outputs(PlanInputs {
                network: &net,
                height: 360,
                cost_per_action: REDUCED_COST_PER_ACTION,
                input_pools,
                request: PaymentRequest {
                    recipients,
                    src_pools: ALL_POOLS,
                    ..Default::default()
                },
                mode: PlanMode::Standard,
            })
            .unwrap();
            let coins = legacy.len() + post_quantum.iter().count();
            assert_eq!(
                plan.input_pools[0].iter().filter(|n| n.is_used()).count(),
                coins
            );
            assert_eq!(plan.change_pool, 0, "transparent change expected");
            let (change, fee) = (plan.change, plan.fee);
            let package = assemble_pczt(
                &net,
                360,
                plan,
                &m,
                None,
                None,
                BLOSSOM_DEFAULT_TX_EXPIRY_DELTA,
            )
            .unwrap();
            (change, fee, package)
        }

        fn pay(amount: u64) -> Vec<Recipient> {
            vec![Recipient {
                address: recipient_address(&regtest()),
                amount,
                ..Recipient::default()
            }]
        }

        /// The change of a payment spending a post-quantum coin, alone or
        /// beside a P2PKH one, is a post-quantum output; with P2PKH coins
        /// only, a P2PKH one (#1737). The builder takes the plan's fee, which
        /// it refuses unless exactly its own.
        #[test]
        fn transparent_change_is_post_quantum_when_a_post_quantum_coin_is_spent() {
            use crate::pay::TxPlan;
            let net = regtest();
            let cases = [
                (vec![], Some(COIN), pay(PAID), pq_change_address(&net)),
                (vec![PAID], Some(COIN), pay(COIN), pq_change_address(&net)),
                (vec![COIN], None, pay(PAID), change_address(&net)),
            ];
            for (legacy, post_quantum, recipients, expected) in cases {
                let (change, _, package) = change_package(&legacy, post_quantum, recipients);
                let pczt = Pczt::parse(&package.pczt).unwrap();
                let bundle = pczt.transparent();
                let post_quantum_change = post_quantum.is_some();
                assert_eq!(bundle.pq_outputs().len(), post_quantum_change as usize);
                // The recipient's P2PKH output, and the change if it is P2PKH.
                assert_eq!(bundle.outputs().len(), 2 - post_quantum_change as usize);
                let shown = TxPlan::from_package(&net, &package).unwrap();
                let shown_change: Vec<_> = shown
                    .outputs
                    .iter()
                    .filter(|o| o.address == expected)
                    .collect();
                assert_eq!(shown_change.len(), 1, "{legacy:?} {post_quantum:?}");
                assert_eq!((shown_change[0].pool, shown_change[0].amount), (0, change));
            }
        }

        /// The post-quantum change is priced at its 42 bytes. Beside 49 P2PKH
        /// outputs, 1,708 bytes are 51 actions, one more than the 50 of the
        /// post-quantum input and of 50 P2PKH outputs.
        #[test]
        fn a_post_quantum_change_is_priced_at_its_size() {
            use crate::pay::fee::{PQ_OUTPUT_SIZE, REDUCED_COST_PER_ACTION};
            let pq = PqP2shReceiver::from_parts(zcash_address::unified::PqScheme::BONSAI, [3; 32]);
            assert_eq!(
                transparent_output_size(&TransparentReceiver::PqP2sh(pq)),
                PQ_OUTPUT_SIZE
            );
            let recipients = vec![
                Recipient {
                    address: recipient_address(&regtest()),
                    amount: 10_000,
                    ..Recipient::default()
                };
                49
            ];
            let (_, fee, _) = change_package(&[], Some(COIN), recipients);
            assert_eq!(fee, 51 * REDUCED_COST_PER_ACTION);
        }

        /// Version and consensus branch follow the height, and v7 is only
        /// built when asked for.
        #[test]
        fn a_payment_is_v6_unless_v7_is_asked_for() {
            let header = |package: PcztPackage| {
                let pczt = Pczt::parse(&package.pczt).unwrap();
                let g = pczt.global();
                (*g.tx_version(), BranchId::try_from(*g.consensus_branch_id()).unwrap())
            };
            assert_eq!(header(transparent_package_at(349, false)), (6, BranchId::Nu7));
            assert_eq!(header(transparent_package_at(350, false)), (6, BranchId::Nu8));
            assert_eq!(header(transparent_package_at(350, true)), (7, BranchId::Nu8));
            assert!(assemble_at(349, true).is_err(), "v7 is not valid before NU8");
        }

        /// A transaction is built for the block after the tip: at the last
        /// block before NU8 (350), it already carries NU8's branch ID (#1739).
        #[test]
        fn a_payment_carries_the_branch_of_the_block_after_the_tip() {
            let branch = |tip| {
                let package = transparent_package_at(target_height(tip), false);
                let pczt = Pczt::parse(&package.pczt).unwrap();
                BranchId::try_from(*pczt.global().consensus_branch_id()).unwrap()
            };
            assert_eq!(branch(348), BranchId::Nu7);
            assert_eq!(branch(349), BranchId::Nu8);
            assert_eq!(branch(350), BranchId::Nu8);
        }

        /// The upgrade checks the migration and the UI read answer for the
        /// block after the tip: Ironwood activates at 250 and NU8 closes
        /// Sapling at 350 on regtest.
        #[test]
        fn the_upgrade_checks_answer_for_the_block_after_the_tip() {
            let n = regtest();
            let ironwood = |tip| is_ironwood_active(&n, target_height(tip));
            let sapling_closed = |tip| is_sapling_closed(&n, target_height(tip));
            assert_eq!(
                (ironwood(248), ironwood(249), ironwood(250)),
                (false, true, true)
            );
            assert_eq!(
                (
                    sapling_closed(348),
                    sapling_closed(349),
                    sapling_closed(350)
                ),
                (false, true, true)
            );
        }

        /// Without a height, the checks assume every upgrade the network
        /// schedules: Ironwood and NU8, on regtest and on mainnet.
        #[test]
        fn without_a_height_the_upgrade_checks_assume_the_latest_scheduled_upgrade() {
            let latest = upgrade_check_height(None);
            let n = regtest();
            assert!(is_ironwood_active(&n, latest));
            assert!(is_sapling_closed(&n, latest));
            let main = crate::api::coin::Coin::new(Some(0)).network();
            assert!(is_ironwood_active(&main, latest));
            assert!(is_sapling_closed(&main, latest));
            assert_eq!(upgrade_check_height(Some(249)), 250);
        }

        /// The output, the fee and the address shown all follow the receiver.
        /// The builder refuses a plan whose fee is not exactly its own.
        #[test]
        fn a_post_quantum_payment_is_built_signed_and_shown() {
            use crate::pay::TxPlan;
            use zcash_address::unified::PqScheme;
            let n = regtest();
            let receiver = PqP2shReceiver::from_parts(PqScheme::BONSAI, [7; 32]);
            // The sender was given an expiry with the address.
            let address = UnifiedAddress::from_pq_p2sh_receiver(
                None,
                receiver,
                Some(BlockHeight::from_u32(1_000_000)),
                None,
            )
            .encode(&n);
            for (count, outputs_fee) in [(1, 3), (2, 4)] {
                let recipients = vec![
                    Recipient {
                        address: address.clone(),
                        amount: PAID / 2,
                        ..Recipient::default()
                    };
                    count
                ];
                let plan = transparent_plan_for(&n, 360, recipients);
                // 42 bytes each and 34 for the change, in units of 34.
                assert_eq!(plan.fee, outputs_fee * LEGACY_COST_PER_ACTION);
                let fee = plan.fee;
                let m = material(&n, true);
                let package =
                    assemble_pczt(&n, 360, plan, &m, None, None, BLOSSOM_DEFAULT_TX_EXPIRY_DELTA)
                        .unwrap();

                let shown = TxPlan::from_package(&n, &package).unwrap();
                assert_eq!(shown.fee, fee);
                let paid: Vec<_> =
                    shown.outputs.iter().filter(|o| o.address == address).collect();
                assert_eq!(paid.len(), count);
                assert!(paid.iter().all(|o| (o.pool, o.amount) == (0, PAID / 2)));

                let tx = crate::net::read_transaction(
                    &mut &signed_tx(&package)[..],
                    BranchId::Nu8,
                )
                .unwrap();
                assert_eq!(tx.version(), TxVersion::V7);
                let bundle = tx.transparent_bundle().unwrap();
                assert_eq!(bundle.vout().len(), 1, "the change");
                let value = Zatoshis::const_from_u64(PAID / 2);
                assert_eq!(bundle.pq_outputs(), vec![pq_output(&receiver, value); count]);
            }
        }

        #[test]
        fn a_transparent_spend_is_recorded_for_its_signer() {
            let n = regtest();
            let plan = transparent_plan(&n, 300);
            let change = plan.change;
            let m = material(&n, true);
            let package = assemble_pczt(
                &n,
                300,
                plan,
                &m,
                None,
                Some(4),
                BLOSSOM_DEFAULT_TX_EXPIRY_DELTA,
            )
            .unwrap();

            assert_eq!(package.n_spends, [1, 0, 0, 0]);
            assert!(package.sapling_indices.is_empty());
            assert!(package.orchard_indices.is_empty());
            assert!(package.ironwood_indices.is_empty());
            assert!(package.can_sign);
            assert!(!package.can_broadcast);
            assert!(!package.is_issuance);
            assert_eq!(package.category, Some(4));

            let pczt = Pczt::parse(&package.pczt).unwrap();
            let inputs = pczt.transparent().inputs();
            assert_eq!(inputs.len(), 1);
            let input = &inputs[0];
            assert_eq!(*input.prevout_txid(), [7u8; 32]);
            assert_eq!(*input.prevout_index(), 1);
            assert_eq!(*input.value(), COIN);
            let proprietary = input.proprietary();
            assert_eq!(proprietary["scope"], 0u32.to_le_bytes().to_vec());
            assert_eq!(proprietary["dindex"], 3u32.to_le_bytes().to_vec());
            assert_eq!(proprietary["address"], m.transparent[0].address.as_bytes());
            assert_eq!(proprietary["uncompressed"], vec![0u8]);

            // The recipient and the change, each to its own script.
            let outputs = pczt.transparent().outputs();
            assert_eq!(outputs.len(), 2);
            let paid = outputs.iter().find(|o| *o.value() == PAID).expect("recipient output");
            let changed = outputs.iter().find(|o| *o.value() == change).expect("change output");
            let script = |pkh: [u8; 20]| -> Vec<u8> {
                let script = TransparentAddress::PublicKeyHash(pkh).script();
                zcash_script::script::Code::serialize(&script.0)
            };
            assert_eq!(*paid.script_pubkey(), script([5u8; 20]));
            assert_eq!(*changed.script_pubkey(), script([9u8; 20]));
        }

        #[test]
        fn a_watch_only_spend_yields_an_unsignable_package() {
            let n = regtest();
            let plan = transparent_plan(&n, 300);
            let m = material(&n, false);
            let package = assemble_pczt(
                &n,
                300,
                plan,
                &m,
                None,
                None,
                BLOSSOM_DEFAULT_TX_EXPIRY_DELTA,
            )
            .unwrap();
            assert!(!package.can_sign);
        }

        #[test]
        fn the_expiry_sits_the_requested_delta_past_the_target_height() {
            let n = regtest();
            let expiry = |delta: u32| {
                let plan = transparent_plan(&n, 300);
                let m = material(&n, true);
                let package = assemble_pczt(&n, 300, plan, &m, None, None, delta).unwrap();
                *Pczt::parse(&package.pczt).unwrap().global().expiry_height()
            };
            assert_eq!(expiry(BLOSSOM_DEFAULT_TX_EXPIRY_DELTA), 340);
            assert_eq!(expiry(FROST_TX_EXPIRY_DELTA), 300 + FROST_TX_EXPIRY_DELTA);
        }
    }

    mod planning {
        use super::super::*;
        use crate::pay::fee::LEGACY_COST_PER_ACTION;
        use crate::api::coin::Network;
        use crate::pay::pool::{ALL_POOLS, POOL_ORCHARD, POOL_SAPLING};
        use zcash_keys::address::UnifiedAddress;

        // Mainnet single-pool address fixtures.
        const T_ADDR: &str = "t1VmmGiyjVNeCjxDZzg7vZmd99WyzVby9yC";
        const S_ADDR: &str =
            "zs157m24pkqcq09edxz9p0p653xcsfpdpcspcad5wkkp3pq29hvc7h2uvs7wncakwqtl6jqkxn939p";
        const TEX_ADDR: &str = "tex1s2rt77ggv6q989lr49rkgzmh5slsksa9khdgte";

        fn net() -> Network {
            Network::Main
        }

        /// A deterministic Orchard address derived from a fixed spending key.
        fn orchard_addr() -> orchard::Address {
            let sk = orchard::keys::SpendingKey::from_bytes([7u8; 32])
                .into_option()
                .expect("valid orchard spending key");
            let fvk = orchard::keys::FullViewingKey::from(&sk);
            fvk.address_at(0u32, orchard::keys::Scope::External)
        }

        fn sapling_addr() -> sapling_crypto::PaymentAddress {
            sapling_crypto::PaymentAddress::decode(&net(), S_ADDR).expect("valid sapling address")
        }

        /// Orchard-only unified address.
        fn ua_orchard() -> String {
            UnifiedAddress::from_receivers(Some(orchard_addr()), None, None, None, None)
                .unwrap()
                .encode(&net())
        }

        /// Sapling-only unified address (still a UA container).
        fn ua_sapling() -> String {
            UnifiedAddress::from_receivers(None, Some(sapling_addr()), None, None, None)
                .unwrap()
                .encode(&net())
        }

        /// Unified address with a post-quantum receiver, and an Orchard one
        /// when `orchard` is given.
        fn ua_pq(orchard: Option<orchard::Address>) -> String {
            use zcash_address::unified::{PqP2shReceiver, PqScheme};
            let pq = PqP2shReceiver::from_parts(PqScheme::BONSAI, [7; 32]);
            UnifiedAddress::from_pq_p2sh_receiver(orchard, pq, None, None).encode(&net())
        }

        /// Mixed unified address carrying Orchard + Sapling receivers.
        fn ua_mixed() -> String {
            UnifiedAddress::from_receivers(
                Some(orchard_addr()),
                Some(sapling_addr()),
                None,
                None,
                None,
            )
            .unwrap()
            .encode(&net())
        }

        /// Unified address with the transparent receiver `t`, and a Sapling
        /// one when `sapling` is given. Without it, it encodes as `tu`.
        fn ua_transparent(
            t: TransparentAddress,
            sapling: Option<sapling_crypto::PaymentAddress>,
        ) -> String {
            UnifiedAddress::from_receivers(None, sapling, Some(t), None, None)
                .unwrap()
                .encode(&net())
        }

        fn note(id: u32, pool: u8, amount: u64, height: u32) -> InputNote {
            InputNote {
                id,
                height,
                amount,
                remaining: amount,
                pool,
                id_asset: None,
                asset_base: vec![],
                taddress: (pool == 0).then_some(0),
                uncompressed: false,
                post_quantum: false,
                locked: false,
            }
        }

        /// Wrap flat notes into the per-pool layout `plan_outputs` expects.
        fn pools(notes: Vec<InputNote>) -> Vec<Vec<InputNote>> {
            let mut p = vec![vec![]; NUM_POOLS];
            for n in notes {
                p[n.pool as usize].push(n);
            }
            p
        }

        fn recipient(address: &str, amount: u64) -> Recipient {
            Recipient {
                address: address.to_string(),
                amount,
                ..Recipient::default()
            }
        }

        /// Default `PlanInputs` for a plain (non-ZSA, non-migration) send at a
        /// mainnet height where neither Ironwood nor NU7 is active.
        fn plan_inputs<'a>(
            network: &'a Network,
            input_pools: Vec<Vec<InputNote>>,
            recipients: Vec<Recipient>,
        ) -> PlanInputs<'a> {
            PlanInputs {
                network,
                height: 1_000_000,
                cost_per_action: LEGACY_COST_PER_ACTION,
                input_pools,
                request: PaymentRequest {
                    recipients,
                    src_pools: ALL_POOLS,
                    ..Default::default()
                },
                mode: PlanMode::Standard,
            }
        }

        fn selected_ids(out: &PlanOutputs) -> Vec<u32> {
            out.input_pools
                .iter()
                .flatten()
                .filter(|n| n.is_used())
                .map(|n| n.id)
                .collect()
        }

        fn total_selected(out: &PlanOutputs) -> u64 {
            out.input_pools
                .iter()
                .flatten()
                .filter(|n| n.is_used())
                .map(|n| n.amount)
                .sum()
        }

        // Broad invariants every feasible plan must satisfy — the cheapest way
        // to catch the "subtle" over/under-spend bugs.
        fn assert_plan_balances(out: &PlanOutputs) {
            let total_output: u64 = out
                .recipient_states
                .iter()
                .map(|r| r.recipient.amount)
                .sum();
            let total_input = total_selected(out);
            assert!(
                total_input >= total_output + out.fee,
                "inputs {total_input} must cover outputs {total_output} + fee {}",
                out.fee
            );
            assert_eq!(
                out.change,
                total_input - total_output - out.fee,
                "change must reconcile inputs, outputs and fee",
            );
            // No selected ZEC note may sit below the per-action dust threshold.
            for n in out.input_pools.iter().flatten().filter(|n| n.is_used()) {
                let is_zec = n.asset_base.is_empty() || n.asset_base.iter().all(|&b| b == 0);
                if is_zec {
                    assert!(n.amount >= LEGACY_COST_PER_ACTION, "dust note {} selected", n.id);
                }
            }
        }

        // ---- Address decomposition: pool selection, UA single & mixed, TEX ----

        #[test]
        fn decompose_transparent_and_tex_target_pool_zero() {
            let n = net();
            assert_eq!(decompose_address(T_ADDR, &n, false).unwrap().pool, 0);
            let tex = decompose_address(TEX_ADDR, &n, false).unwrap();
            assert_eq!(tex.pool, 0);
            assert!(matches!(tex.receiver, Receiver::P2pkh(_)));
        }

        #[test]
        fn decompose_sapling_targets_pool_one() {
            assert_eq!(decompose_address(S_ADDR, &net(), false).unwrap().pool, 1);
        }

        #[test]
        fn decompose_ua_single_orchard_and_sapling() {
            let n = net();
            assert_eq!(decompose_address(&ua_orchard(), &n, false).unwrap().pool, 2);
            assert_eq!(decompose_address(&ua_sapling(), &n, false).unwrap().pool, 1);
        }

        #[test]
        fn a_post_quantum_only_address_is_paid_as_v7() {
            let address = ua_pq(None);
            let option = decompose_address(&address, &net(), true).unwrap();
            assert_eq!(option.pool, 0);
            assert!(matches!(option.receiver, Receiver::PqP2sh(_)));

            let n = net();
            let notes = pools(vec![note(1, 2, 1_000_000, 100)]);
            let out =
                plan_outputs(plan_inputs(&n, notes, vec![recipient(&address, 100_000)])).unwrap();
            assert!(out.use_v7 && out.pays_post_quantum);
            assert_eq!(out.change_pool, 2);
            // Its 42 bytes are two outputs' worth of fee, on top of the two
            // Orchard actions.
            assert_eq!(out.fee, 4 * LEGACY_COST_PER_ACTION);
            assert_plan_balances(&out);
        }

        #[test]
        fn a_post_quantum_address_with_orchard_is_paid_through_orchard() {
            let address = ua_pq(Some(orchard_addr()));
            let option = decompose_address(&address, &net(), true).unwrap();
            assert_eq!(option.pool, 3);

            let n = net();
            let notes = pools(vec![note(1, 2, 1_000_000, 100)]);
            let out =
                plan_outputs(plan_inputs(&n, notes, vec![recipient(&address, 100_000)])).unwrap();
            assert!(!out.use_v7 && !out.pays_post_quantum);
            assert_eq!(out.fee, 2 * LEGACY_COST_PER_ACTION);
        }

        /// A transparent-only unified address is paid like the `t1…` address
        /// it holds (#1733).
        #[test]
        fn a_transparent_only_unified_address_is_paid_like_its_p2pkh_address() {
            let n = net();
            let t = TransparentAddress::decode(&n, T_ADDR).unwrap();
            let TransparentAddress::PublicKeyHash(hash) = t else {
                panic!("T_ADDR is P2PKH");
            };
            let address = ua_transparent(t, None);
            assert!(address.starts_with("tu1"), "{address}");

            let option = decompose_address(&address, &n, true).unwrap();
            assert_eq!(option.pool, 0);
            assert!(matches!(option.receiver, Receiver::P2pkh(h) if h == hash));

            let notes = || pools(vec![note(1, 2, 1_000_000, 100)]);
            let plan = |a: &str| {
                plan_outputs(plan_inputs(&n, notes(), vec![recipient(a, 100_000)])).unwrap()
            };
            let out = plan(&address);
            assert_eq!(out.recipient_states[0].pool_mask.to_best_pool(), Some(0));
            assert!(!out.use_v7 && !out.pays_post_quantum);
            assert_eq!(out.fee, plan(T_ADDR).fee);
            assert_plan_balances(&out);
        }

        #[test]
        fn a_transparent_only_unified_address_with_p2sh_is_paid_to_the_script() {
            let n = net();
            let address = ua_transparent(TransparentAddress::ScriptHash([3; 20]), None);
            assert!(address.starts_with("tu1"), "{address}");

            let option = decompose_address(&address, &n, true).unwrap();
            assert_eq!(option.pool, 0);
            assert!(matches!(option.receiver, Receiver::P2sh(h) if h == [3; 20]));
        }

        /// The mainnet address of #1733: a single P2PKH receiver.
        #[test]
        fn the_reported_transparent_only_address_decomposes() {
            let address = "tu1z5h8yjxzkn89ztuej4nqjr57wtegvez2trx4hfml5qm7jp3uvyhtakyltdeu7qr0h5p";
            let option = decompose_address(address, &net(), false).unwrap();
            assert_eq!(option.pool, 0);
            assert!(matches!(option.receiver, Receiver::P2pkh(_)));
        }

        #[test]
        fn a_unified_address_with_sapling_and_p2pkh_is_paid_through_sapling() {
            let n = net();
            let t = TransparentAddress::decode(&n, T_ADDR).unwrap();
            let address = ua_transparent(t, Some(sapling_addr()));
            let option = decompose_address(&address, &n, true).unwrap();
            assert_eq!(option.pool, 1);
            assert!(matches!(option.receiver, Receiver::Sapling(_)));
        }

        /// Plans one payment of `address` with the pool hint `hints`.
        fn plan_with_hint(address: &str, hints: u8) -> Result<PlanOutputs> {
            let n = net();
            let mut r = recipient(address, 100_000);
            r.pools = Some(hints);
            plan_outputs(plan_inputs(&n, pools(vec![note(1, 2, 1_000_000, 100)]), vec![r]))
        }

        /// A hint naming only pools the address lacks is an error, not a
        /// panic when the output is built.
        #[test]
        fn a_pool_hint_the_address_cannot_receive_is_refused() {
            let t = TransparentAddress::decode(&net(), T_ADDR).unwrap();
            for address in [T_ADDR.to_string(), ua_transparent(t, None)] {
                let err = plan_with_hint(&address, PoolMask::from_pool(1).0)
                    .err()
                    .expect("refused");
                assert!(
                    err.to_string().contains("no receiver in the requested pools"),
                    "{address}: {err}"
                );
            }
        }

        /// A hint of several pools keeps those the address has and takes the
        /// best of them.
        #[test]
        fn a_pool_hint_is_narrowed_to_the_pools_of_the_address() {
            let out = plan_with_hint(&ua_sapling(), POOL_SAPLING | POOL_ORCHARD).unwrap();
            assert_eq!(out.recipient_states[0].pool_mask.to_best_pool(), Some(1));
            assert_plan_balances(&out);
        }

        /// No hint is `None`; an empty one names no pool at all.
        #[test]
        fn an_empty_pool_hint_is_refused() {
            let err = plan_with_hint(&ua_sapling(), 0).err().expect("refused");
            assert!(err.to_string().contains("no receiver in the requested pools"), "{err}");
        }

        /// A coin of the wallet's post-quantum address `taddress`.
        fn pq_note(id: u32, amount: u64, taddress: u32) -> InputNote {
            InputNote {
                taddress: Some(taddress),
                post_quantum: true,
                ..note(id, 0, amount, 100)
            }
        }

        /// Post-quantum coins are spent only when the other coins do not
        /// pay, and then the spend is v7 and each costs 53 actions before NU8.
        #[test]
        fn post_quantum_coins_are_spent_last() {
            let n = net();
            let notes = || pools(vec![note(1, 2, 300_000, 100), pq_note(2, 5_000_000, 1)]);
            let out =
                plan_outputs(plan_inputs(&n, notes(), vec![recipient(T_ADDR, 100_000)])).unwrap();
            assert_eq!(selected_ids(&out), vec![1]);
            assert!(!out.use_v7);

            let out =
                plan_outputs(plan_inputs(&n, notes(), vec![recipient(T_ADDR, 1_000_000)]))
                    .unwrap();
            assert!(selected_ids(&out).contains(&2));
            assert!(out.use_v7);
            assert_plan_balances(&out);
            assert!(out.fee >= InputPricing::BEFORE_NU8.pq_input_actions() * LEGACY_COST_PER_ACTION);
        }

        /// A post-quantum coin worth less than its own spend's fee is left out.
        #[test]
        fn a_post_quantum_coin_below_its_fee_is_dust() {
            let n = net();
            let dust = InputPricing::BEFORE_NU8.pq_input_actions() * LEGACY_COST_PER_ACTION - 1;
            let notes = pools(vec![note(1, 2, 100_000, 100), pq_note(2, dust, 1)]);
            let result = plan_outputs(plan_inputs(&n, notes, vec![recipient(T_ADDR, 150_000)]));
            assert_eq!(
                shortfall(result).left_out,
                vec![LeftOut { reason: LeftOutReason::Dust, amount: dust }]
            );
        }

        /// A TEX address takes only funds from P2PKH coins (ZIP 320).
        #[test]
        fn post_quantum_coins_never_pay_a_tex_address() {
            let n = net();
            let notes = pools(vec![pq_note(1, 5_000_000, 1)]);
            let s = shortfall(plan_outputs(plan_inputs(&n, notes, vec![recipient(TEX_ADDR, 100_000)])));
            assert!(matches!(s.lead, ShortfallLead::Zec { spendable: 0, .. }), "{s:?}");
            assert_eq!(
                s.left_out,
                vec![LeftOut { reason: LeftOutReason::PostQuantumTex, amount: 5_000_000 }]
            );
        }

        /// A payment that needs more post-quantum coins than a transaction
        /// spends is refused with a hint to shield them, and one that the
        /// largest of them pay goes through.
        #[test]
        fn a_payment_takes_at_most_38_post_quantum_coins() {
            let n = net();
            let coin = 10_000_000;
            let notes = || {
                pools(
                    (0..MAX_PQ_INPUTS as u32 + 2)
                        .map(|i| pq_note(i + 1, coin + i as u64, 1))
                        .collect(),
                )
            };
            // More than the 38 largest hold, less than all 40 do after fees.
            let too_much = coin * (2 * MAX_PQ_INPUTS as u64 + 1) / 2;
            let result = plan_outputs(plan_inputs(&n, notes(), vec![recipient(T_ADDR, too_much)]));
            assert!(matches!(
                result.err().and_then(|e| e.downcast::<crate::pay::error::Error>().ok()),
                Some(crate::pay::error::Error::TooManyPostQuantumCoins(MAX_PQ_INPUTS))
            ));

            let out = plan_outputs(plan_inputs(&n, notes(), vec![recipient(T_ADDR, 30 * coin)]))
                .unwrap();
            assert!(selected_ids(&out).len() <= MAX_PQ_INPUTS);
            assert!(selected_ids(&out).iter().all(|&id| id > 2), "the smallest are left");
            assert_plan_balances(&out);
        }

        /// Shielding a post-quantum address sweeps its 38 largest coins.
        #[test]
        fn shielding_a_post_quantum_address_takes_its_largest_coins() {
            let n = net();
            let coin = 1_000_000;
            let notes = pools(
                (0..MAX_PQ_INPUTS as u32 + 2)
                    .map(|i| pq_note(i + 1, coin + i as u64, 1))
                    .collect(),
            );
            let mut input = plan_inputs(&n, notes, vec![recipient(S_ADDR, 0)]);
            input.mode = PlanMode::ShieldOneAddress;
            let out = plan_outputs(input).unwrap();
            let mut ids = selected_ids(&out);
            ids.sort();
            assert_eq!(ids, (3..=MAX_PQ_INPUTS as u32 + 2).collect::<Vec<_>>());
            assert!(out.use_v7);
            assert_eq!(out.change, 0);
            assert_plan_balances(&out);
        }

        /// What v7 cannot be used for is named after the address, since the
        /// user never asked for v7.
        #[tokio::test]
        async fn a_post_quantum_payment_is_refused_where_v7_is() {
            use sqlx::Connection as _;
            let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
            crate::db::create_schema(&mut db).await.unwrap();
            for (id, hw) in [(1, 0u8), (2, crate::ledger::HwKind::Official as u8)] {
                sqlx::query(
                    "INSERT INTO accounts(id_account, name, aindex, dindex, def_dindex, birth,
                     position, use_internal, hidden, saved, hw)
                     VALUES (?, 'a', 0, 0, 0, 0, 0, 0, 0, 0, ?)",
                )
                .bind(id)
                .bind(hw)
                .execute(&mut db)
                .await
                .unwrap();
            }
            let n = crate::api::coin::network_for_coin(2);
            let mut check = async |account, height, pq| {
                check_can_use_v7(&n, &mut db, account, height, pq)
                    .await
                    .map_err(|e| e.to_string())
            };
            assert_eq!(check(1, 350, true).await, Ok(()));
            let e = check(1, 349, true).await.unwrap_err();
            assert!(e.contains("post-quantum") && e.contains("NU8"), "{e}");
            let e = check(1, 349, false).await.unwrap_err();
            assert!(!e.contains("post-quantum") && e.contains("NU8"), "{e}");
            let e = check(2, 350, true).await.unwrap_err();
            assert!(e.contains("post-quantum") && e.contains("Ledger"), "{e}");
        }

        #[test]
        fn decompose_ua_mixed_prefers_orchard() {
            let n = net();
            // Mixed O+S UA prefers the Orchard receiver.
            assert_eq!(decompose_address(&ua_mixed(), &n, false).unwrap().pool, 2);
            // When Ironwood is active the same receiver routes to pool 3.
            assert_eq!(decompose_address(&ua_mixed(), &n, true).unwrap().pool, 3);
        }

        #[test]
        fn ua_orchard_routes_output_through_orchard_pool() {
            let n = net();
            let ua = ua_orchard();
            let input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 1_000_000, 100)]),
                vec![recipient(&ua, 100_000)],
            );
            let out = plan_outputs(input).unwrap();
            assert_eq!(out.recipient_states.len(), 1);
            assert_eq!(out.recipient_states[0].pool_mask.to_best_pool(), Some(2));
            assert_plan_balances(&out);
        }

        #[test]
        fn explicit_pool_hint_overrides_address_pool() {
            let n = net();
            // Mixed UA would default to Orchard, but an explicit Sapling hint
            // (bit 1) forces the output into the Sapling pool.
            let mut r = recipient(&ua_mixed(), 100_000);
            r.pools = Some(0b0010);
            let input = plan_inputs(&n, pools(vec![note(1, 2, 1_000_000, 100)]), vec![r]);
            let out = plan_outputs(input).unwrap();
            assert_eq!(out.recipient_states[0].pool_mask.to_best_pool(), Some(1));
        }

        // ---- Source pool selection ----

        #[test]
        fn src_pools_mask_restricts_candidate_notes() {
            let n = net();
            // Notes in every pool, but only Orchard (bit 2) is allowed.
            let mut input = plan_inputs(
                &n,
                pools(vec![
                    note(1, 0, 1_000_000, 100),
                    note(2, 1, 1_000_000, 100),
                    note(3, 2, 1_000_000, 100),
                    note(4, 3, 1_000_000, 100),
                ]),
                vec![recipient(S_ADDR, 100_000)],
            );
            input.request.src_pools = 0b0100; // Orchard only
            let out = plan_outputs(input).unwrap();
            // Every selected note must come from the Orchard pool.
            for id in selected_ids(&out) {
                assert_eq!(id, 3, "only the Orchard note may be selected");
            }
            assert!(!selected_ids(&out).is_empty());
            assert_plan_balances(&out);
        }

        #[test]
        fn confirmations_filter_excludes_unconfirmed_notes() {
            let n = net();
            // The only funding note is above max_height (height - confirmations),
            // so no feasible selection exists.
            let mut input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 1_000_000, 999_999)]),
                vec![recipient(S_ADDR, 100_000)],
            );
            input.height = 1_000_000;
            input.request.confirmations = 10; // max_height = 999_990 < note height
            assert_eq!(
                shortfall(plan_outputs(input)).left_out,
                vec![LeftOut {
                    reason: LeftOutReason::Unconfirmed { blocks: 9 },
                    amount: 1_000_000
                }]
            );
        }

        #[test]
        fn a_migration_must_name_its_notes() {
            let n = net();
            let mut input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 1_000_000, 100)]),
                vec![recipient(S_ADDR, 100_000)],
            );
            input.mode = PlanMode::Migration {
                notes: vec![],
                anchor: None,
            };
            let err = plan_outputs(input).err().expect("the plan must be rejected");
            assert!(err.to_string().contains("name the notes"), "{err}");
        }

        #[test]
        fn zsa_is_rejected_once_ironwood_is_active() {
            // Regtest activates Ironwood (NU6.3) at height 250.
            let n = crate::api::coin::Coin::new(Some(2)).network();
            let ua = UnifiedAddress::from_receivers(Some(orchard_addr()), None, None, None, None)
                .unwrap()
                .encode(&n);
            let mut r = recipient(&ua, 100_000);
            r.asset_base = vec![1u8; 32];
            let mut input = plan_inputs(&n, pools(vec![note(1, 2, 1_000_000, 100)]), vec![r]);
            input.height = 300;
            let err = plan_outputs(input).err().expect("the plan must be rejected");
            assert!(err.to_string().contains("Ironwood"), "{err}");
        }

        /// `count` distinct ZSA assets, one note and one recipient each, plus
        /// a ZEC note for the fee.
        fn zsa_payment(n: &Network, count: usize) -> PlanInputs<'_> {
            let ua = UnifiedAddress::from_receivers(Some(orchard_addr()), None, None, None, None)
                .unwrap()
                .encode(n);
            let mut notes = vec![note(1, 2, 100_000_000, 100)];
            let mut recipients = vec![];
            for i in 0..count {
                let asset_base = {
                    let mut b = [0u8; 32];
                    b[0] = (i + 1) as u8;
                    b[1] = (i >> 8) as u8 + 1;
                    b.to_vec()
                };
                let mut nt = note(2 + i as u32, 2, 1, 100);
                nt.id_asset = Some(1 + i as u32);
                nt.asset_base = asset_base.clone();
                notes.push(nt);
                let mut r = recipient(&ua, 1);
                r.asset_base = asset_base;
                recipients.push(r);
            }
            plan_inputs(n, pools(notes), recipients)
        }

        #[test]
        fn a_zsa_payment_takes_orchard_change_from_the_solver() {
            // One ZSA asset paid from an Orchard note, with a transparent
            // note that would make transparent change the cheaper pick:
            // the solver itself lands the change in Orchard.
            let n = net();
            let ua = UnifiedAddress::from_receivers(Some(orchard_addr()), None, None, None, None)
                .unwrap()
                .encode(&n);
            let mut asset_note = note(2, 2, 10, 100);
            asset_note.id_asset = Some(1);
            asset_note.asset_base = vec![1u8; 32];
            let mut r = recipient(&ua, 10);
            r.asset_base = vec![1u8; 32];
            let input = plan_inputs(
                &n,
                pools(vec![note(1, 0, 100_000_000, 100), asset_note]),
                vec![r],
            );
            let out = plan_outputs(input).unwrap();
            assert_eq!(out.change_pool, 2);
        }

        #[test]
        fn a_payment_naming_the_maximum_number_of_assets_plans() {
            let n = net();
            let out = plan_outputs(zsa_payment(&n, MAX_ZSA_ASSETS)).unwrap();
            assert_eq!(out.change_pool, 2);
        }

        #[test]
        fn a_payment_naming_one_asset_too_many_is_refused_before_the_solver() {
            let n = net();
            let err = plan_outputs(zsa_payment(&n, MAX_ZSA_ASSETS + 1))
                .err()
                .expect("the plan must be rejected");
            assert!(err.to_string().contains("at most 254"), "{err}");
        }

        /// An Orchard self-send in migration mode: one note, one output and
        /// the change. Before Ironwood the bundle pairs the spend with an
        /// output (2 actions); after it they are summed (3).
        #[test]
        fn a_migration_prices_orchard_by_ironwood_activation() {
            // Regtest activates Ironwood (NU6.3) at height 250.
            let n = crate::api::coin::Coin::new(Some(2)).network();
            let ua = UnifiedAddress::from_receivers(Some(orchard_addr()), None, None, None, None)
                .unwrap()
                .encode(&n);
            let fee_at = |height: u32| {
                let mut r = recipient(&ua, 120_000);
                r.pools = Some(PoolMask::from_pool(2).0);
                let mut input = plan_inputs(&n, pools(vec![note(1, 2, 1_000_000, 100)]), vec![r]);
                input.height = height;
                input.mode = PlanMode::Migration {
                    notes: vec![1],
                    anchor: None,
                };
                let out = plan_outputs(input).unwrap();
                assert_eq!(out.change_pool, 2);
                out.fee
            };
            assert_eq!(fee_at(200), 2 * LEGACY_COST_PER_ACTION);
            assert_eq!(fee_at(300), 3 * LEGACY_COST_PER_ACTION);
        }

        #[test]
        fn preselected_restricts_to_given_note_ids() {
            let n = net();
            let ids = [2u32];
            let mut input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 1_000_000, 100), note(2, 2, 1_000_000, 100)]),
                vec![recipient(S_ADDR, 100_000)],
            );
            input.mode = PlanMode::Migration {
                notes: ids.to_vec(),
                anchor: None,
            };
            let out = plan_outputs(input).unwrap();
            // Note 1 was filtered out entirely; only note 2 survives as a candidate.
            let remaining: Vec<u32> = out.input_pools.iter().flatten().map(|n| n.id).collect();
            assert_eq!(remaining, vec![2]);
        }

        // ---- Max amount (send-all) ----

        #[test]
        fn smart_transparent_sends_full_taddress_balance() {
            let n = net();
            // Two t-notes on the same taddress form a single shielding group.
            let mut input = plan_inputs(
                &n,
                pools(vec![note(1, 0, 300_000, 100), note(2, 0, 200_000, 100)]),
                vec![recipient(S_ADDR, 0)],
            );
            input.mode = PlanMode::ShieldOneAddress;
            let out = plan_outputs(input).unwrap();
            // Everything is swept: the whole 500_000 becomes input, the recipient
            // absorbs the fee, and no change is left behind.
            assert_eq!(total_selected(&out), 500_000);
            assert_eq!(out.recipient_states.len(), 1);
            assert_eq!(out.recipient_states[0].recipient.amount, 500_000 - out.fee);
            assert_eq!(out.change, 0);
            assert_plan_balances(&out);
        }

        #[test]
        fn recipient_pays_fee_send_all_leaves_no_change() {
            let n = net();
            // Send the entire single-note balance with the recipient paying the fee.
            let mut input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 1_000_000, 100)]),
                vec![recipient(&ua_orchard(), 1_000_000)],
            );
            input.request.recipient_pays_fee = true;
            let out = plan_outputs(input).unwrap();
            assert_eq!(total_selected(&out), 1_000_000);
            assert_eq!(
                out.recipient_states[0].recipient.amount,
                1_000_000 - out.fee
            );
            assert_eq!(out.change, 0);
            assert_plan_balances(&out);
        }

        // ---- Memos ----

        #[test]
        fn encode_memo_prefers_text_then_bytes() {
            // Text memo wins.
            let mut r = Recipient::default();
            r.user_memo = Some("hello".to_string());
            r.memo_bytes = Some(vec![1, 2, 3]);
            assert!(encode_memo(&r).unwrap().is_some());

            // Bytes memo used when no text.
            let mut r = Recipient::default();
            r.memo_bytes = Some(vec![0xf6]); // canonical empty-memo byte
            assert!(encode_memo(&r).unwrap().is_some());

            // Nothing set → no memo.
            assert!(encode_memo(&Recipient::default()).unwrap().is_none());
        }

        /// zip321 refuses a memo to an address that cannot carry one; that
        /// is an error for the caller, not a panic (#1355).
        #[tokio::test]
        async fn build_puri_refuses_a_memo_to_a_transparent_address() {
            let mut r = recipient(T_ADDR, 10_000);
            r.user_memo = Some("hello".to_string());
            let err = build_puri(&[r]).await.unwrap_err();
            assert!(err.to_string().contains("invalid payment to"), "{err}");

            let r = recipient(T_ADDR, 10_000);
            assert!(build_puri(&[r]).await.is_ok());
        }

        #[test]
        fn memos_are_routed_to_the_right_recipient() {
            let n = net();
            let mut r0 = recipient(S_ADDR, 100_000);
            r0.user_memo = Some("first".to_string());
            let mut r1 = recipient(&ua_orchard(), 100_000);
            r1.user_memo = Some("second".to_string());
            let input = plan_inputs(&n, pools(vec![note(1, 2, 2_000_000, 100)]), vec![r0, r1]);
            let out = plan_outputs(input).unwrap();
            assert_eq!(
                out.recipient_states[0].recipient.user_memo.as_deref(),
                Some("first")
            );
            assert_eq!(
                out.recipient_states[1].recipient.user_memo.as_deref(),
                Some("second")
            );
        }

        // ---- Multiple recipients ----

        #[test]
        fn multi_recipient_across_pools_builds_one_output_each() {
            let n = net();
            let input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 5_000_000, 100)]),
                vec![
                    recipient(S_ADDR, 700_000),        // Sapling output
                    recipient(&ua_orchard(), 300_000), // Orchard output
                    recipient(T_ADDR, 200_000),        // transparent output
                ],
            );
            let out = plan_outputs(input).unwrap();
            assert_eq!(out.recipient_states.len(), 3);
            assert_eq!(out.recipient_states[0].pool_mask.to_best_pool(), Some(1));
            assert_eq!(out.recipient_states[1].pool_mask.to_best_pool(), Some(2));
            assert_eq!(out.recipient_states[2].pool_mask.to_best_pool(), Some(0));
            assert_plan_balances(&out);
        }

        #[test]
        fn recipient_pays_fee_deducts_from_first_recipient_only() {
            let n = net();
            let input = {
                let mut i = plan_inputs(
                    &n,
                    pools(vec![note(1, 2, 5_000_000, 100)]),
                    vec![
                        recipient(S_ADDR, 1_000_000),
                        recipient(&ua_orchard(), 500_000),
                    ],
                );
                i.request.recipient_pays_fee = true;
                i
            };
            let out = plan_outputs(input).unwrap();
            assert_eq!(
                out.recipient_states[0].recipient.amount,
                1_000_000 - out.fee,
                "fee comes out of the first recipient",
            );
            assert_eq!(
                out.recipient_states[1].recipient.amount, 500_000,
                "later recipients are untouched",
            );
            assert_plan_balances(&out);
        }

        // ---- Failure path ----

        /// The [`Shortfall`] a plan that cannot be funded fails with.
        fn shortfall(result: Result<PlanOutputs>) -> Shortfall {
            match result.err().expect("the plan must fail").downcast::<crate::pay::error::Error>() {
                Ok(crate::pay::error::Error::NoFeasibleSelection(s)) => *s,
                other => panic!("expected NoFeasibleSelection, got {other:?}"),
            }
        }

        fn locked(n: InputNote) -> InputNote {
            InputNote { locked: true, ..n }
        }

        /// Locked notes are never spent, even when they would pay.
        #[test]
        fn locked_notes_are_not_spent() {
            let n = net();
            let input = plan_inputs(
                &n,
                pools(vec![locked(note(1, 2, 5_000_000, 100)), note(2, 2, 1_000_000, 100)]),
                vec![recipient(S_ADDR, 100_000)],
            );
            let out = plan_outputs(input).unwrap();
            assert_eq!(selected_ids(&out), vec![2]);
            assert!(out.input_pools.iter().flatten().all(|n| !n.locked));
        }

        /// Short of ZEC: the amount, the fee of spending every spendable
        /// note, what is spendable, and the locked funds.
        #[test]
        fn short_of_funds_names_amounts_and_locked_funds() {
            let n = net();
            let input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 300_000, 100), locked(note(2, 2, 400_000, 100))]),
                vec![recipient(S_ADDR, 1_000_000)],
            );
            let s = shortfall(plan_outputs(input));
            // One Orchard spend, a Sapling output and the change: 2 + 2 actions.
            assert_eq!(
                s.lead,
                ShortfallLead::Zec {
                    amount: 1_000_000,
                    fee: 4 * LEGACY_COST_PER_ACTION,
                    spendable: 300_000
                }
            );
            assert_eq!(s.left_out, vec![LeftOut { reason: LeftOutReason::Locked, amount: 400_000 }]);
        }

        /// Notes worth less than the fee of spending them are all reported
        /// as dust, and nothing is spendable.
        #[test]
        fn a_wallet_of_dust_says_so() {
            let n = net();
            let dust = LEGACY_COST_PER_ACTION - 1;
            let input = plan_inputs(
                &n,
                pools(vec![note(1, 2, dust, 100), note(2, 2, dust, 100), note(3, 1, dust, 100)]),
                vec![recipient(S_ADDR, 1_000)],
            );
            let s = shortfall(plan_outputs(input));
            assert!(matches!(s.lead, ShortfallLead::Zec { amount: 1_000, spendable: 0, .. }), "{s:?}");
            assert_eq!(s.left_out, vec![LeftOut { reason: LeftOutReason::Dust, amount: 3 * dust }]);
        }

        /// Each left-out note is counted once, under the first reason that
        /// applies, and the reasons come in the order the filters run.
        #[test]
        fn left_out_funds_are_counted_once_in_filter_order() {
            let n = net();
            let mut input = plan_inputs(
                &n,
                pools(vec![
                    note(1, 2, 100_000, 100),                     // spendable
                    locked(note(2, 2, 200_000, 100)),             // locked
                    locked(note(3, 1, 300_000, 999_999)),         // locked, though also the rest
                    note(4, 1, 400_000, 100),                     // other pool
                    note(5, 2, 500_000, 999_995),                 // 5 blocks to go
                    note(6, 2, 600_000, 999_999),                 // 9 blocks to go
                    note(7, 2, LEGACY_COST_PER_ACTION - 1, 100),  // dust
                ]),
                vec![recipient(S_ADDR, 10_000_000)],
            );
            input.request.src_pools = 0b0100; // Orchard only
            input.request.confirmations = 10;
            let s = shortfall(plan_outputs(input));
            assert!(matches!(s.lead, ShortfallLead::Zec { spendable: 100_000, .. }), "{s:?}");
            assert_eq!(
                s.left_out,
                vec![
                    LeftOut { reason: LeftOutReason::Locked, amount: 500_000 },
                    LeftOut { reason: LeftOutReason::OtherPool, amount: 400_000 },
                    LeftOut { reason: LeftOutReason::Unconfirmed { blocks: 9 }, amount: 1_100_000 },
                    LeftOut { reason: LeftOutReason::Dust, amount: LEGACY_COST_PER_ACTION - 1 },
                ]
            );
        }

        /// A migration does not report the notes it never meant to spend.
        #[test]
        fn a_migration_leaves_out_only_its_own_notes() {
            let n = net();
            let mut input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 6_000, 100), locked(note(2, 2, 5_000_000, 100))]),
                vec![recipient(S_ADDR, 6_000)],
            );
            input.mode = PlanMode::Migration {
                notes: vec![1],
                anchor: None,
            };
            assert_eq!(shortfall(plan_outputs(input)).left_out, vec![]);
        }

        /// The recipient pays the fee, and it is more than they are sent.
        /// No funds left out would help, so none are listed.
        #[test]
        fn a_fee_over_the_amount_cannot_come_out_of_it() {
            let n = net();
            let mut input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 1_000_000, 100), locked(note(2, 2, 1_000_000, 100))]),
                vec![recipient(S_ADDR, 1_000)],
            );
            input.request.recipient_pays_fee = true;
            let s = shortfall(plan_outputs(input));
            assert_eq!(
                s.lead,
                ShortfallLead::FeeOverAmount {
                    amount: 1_000,
                    fee: 4 * LEGACY_COST_PER_ACTION
                }
            );
            assert_eq!(s.left_out, vec![]);
        }

        /// The recipient pays the fee, and the funds do not cover the amount:
        /// the amount alone is needed.
        #[test]
        fn short_of_the_amount_when_the_recipient_pays_the_fee() {
            let n = net();
            let mut input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 100_000, 100)]),
                vec![recipient(S_ADDR, 1_000_000)],
            );
            input.request.recipient_pays_fee = true;
            assert_eq!(
                shortfall(plan_outputs(input)).lead,
                ShortfallLead::Zec {
                    amount: 1_000_000,
                    fee: 0,
                    spendable: 100_000
                }
            );
        }

        /// Shielding a transparent balance smaller than the shielding fee.
        #[test]
        fn shielding_less_than_the_fee_says_so() {
            let n = net();
            let mut input = plan_inputs(
                &n,
                pools(vec![note(1, 0, 6_000, 100)]),
                vec![recipient(&ua_orchard(), 0)],
            );
            input.mode = PlanMode::ShieldOneAddress;
            // A transparent spend and an Orchard output with the change.
            assert_eq!(
                shortfall(plan_outputs(input)).lead,
                ShortfallLead::ShieldFee {
                    amount: 6_000,
                    fee: 3 * LEGACY_COST_PER_ACTION
                }
            );
        }

        /// An asset payment short of the asset: amounts and left-out funds
        /// in the asset's units, named by the recipient, or by its base.
        #[test]
        fn an_asset_payment_short_of_the_asset_names_it() {
            let n = net();
            let plan = |name: Option<&str>| {
                let asset = |nt: InputNote| InputNote {
                    id_asset: Some(1),
                    asset_base: vec![1u8; 32],
                    ..nt
                };
                let mut r = recipient(&ua_orchard(), 10);
                r.asset_base = vec![1u8; 32];
                r.asset_name = name.map(str::to_string);
                shortfall(plan_outputs(plan_inputs(
                    &n,
                    pools(vec![
                        note(1, 2, 100_000_000, 100),
                        locked(note(2, 2, 1_000_000, 100)),
                        asset(note(3, 2, 5, 100)),
                        locked(asset(note(4, 2, 3, 100))),
                    ]),
                    vec![r],
                )))
            };
            let s = plan(Some("USDZ"));
            assert_eq!(
                s.lead,
                ShortfallLead::Asset {
                    name: "USDZ".to_string(),
                    needed: 10,
                    spendable: 5
                }
            );
            assert_eq!(s.left_out, vec![LeftOut { reason: LeftOutReason::Locked, amount: 3 }]);
            assert!(matches!(plan(None).lead, ShortfallLead::Asset { name, .. } if name == "asset 01010101…"));
        }

        /// An asset payment with the asset, but not the ZEC for its fee.
        #[test]
        fn an_asset_payment_short_of_zec_for_the_fee() {
            let n = net();
            let mut asset_note = note(1, 2, 10, 100);
            asset_note.id_asset = Some(1);
            asset_note.asset_base = vec![1u8; 32];
            let mut r = recipient(&ua_orchard(), 10);
            r.asset_base = vec![1u8; 32];
            let s = shortfall(plan_outputs(plan_inputs(&n, pools(vec![asset_note]), vec![r])));
            assert!(matches!(s.lead, ShortfallLead::Zec { amount: 0, spendable: 0, fee } if fee > 0), "{s:?}");
            assert!(s.to_string().starts_with("Not enough ZEC for the fee"), "{s}");
        }

        #[test]
        fn insufficient_funds_returns_no_feasible_selection() {
            let n = net();
            let input = plan_inputs(
                &n,
                pools(vec![note(1, 2, 50_000, 100)]),
                vec![recipient(S_ADDR, 10_000_000)],
            );
            let err = match plan_outputs(input) {
                Ok(_) => panic!("expected NoFeasibleSelection"),
                Err(e) => e,
            };
            assert!(is_no_feasible_selection(&err));
        }

        /// From NU8 a payment into Sapling from another pool names the
        /// reason; it is not the "wait for change" a FROST round retries on.
        #[test]
        fn funding_sapling_from_another_pool_is_refused_from_nu8() {
            let n = crate::api::coin::Coin::new(Some(2)).network();
            let sapling = sapling_addr().encode(&n);
            let plan_at = |height: u32, note_pool: u8, amount: u64| {
                let mut input = plan_inputs(
                    &n,
                    pools(vec![note(1, note_pool, amount, 100)]),
                    vec![recipient(&sapling, 100_000)],
                );
                input.height = height;
                plan_outputs(input)
            };
            let error = |result: Result<PlanOutputs>| result.err().expect("refused");

            assert_plan_balances(&plan_at(349, 3, 1_000_000).unwrap());
            for pool in [0, 2, 3] {
                let err = error(plan_at(350, pool, 1_000_000));
                assert!(err.to_string().contains("into the Sapling pool"), "{err}");
                assert!(!is_no_feasible_selection(&err));
            }
            assert_plan_balances(&plan_at(350, 1, 1_000_000).unwrap());
            // Short of funds is still just that.
            assert!(is_no_feasible_selection(&error(plan_at(350, 3, 50_000))));
        }

        /// Shielding a transparent address into Sapling is the same move.
        #[test]
        fn shielding_into_sapling_is_refused_from_nu8() {
            let n = crate::api::coin::Coin::new(Some(2)).network();
            let mut input = plan_inputs(
                &n,
                pools(vec![note(1, 0, 1_000_000, 100)]),
                vec![recipient(&sapling_addr().encode(&n), 0)],
            );
            input.height = 350;
            input.mode = PlanMode::ShieldOneAddress;
            let err = plan_outputs(input).err().expect("refused");
            assert!(err.to_string().contains("into the Sapling pool"), "{err}");
        }
    }

    // ------------------------------------------------------------------
    // DB-backed test: the unspent filter in `fetch_unspent_notes_by_pool`,
    // and the lock flag it reads for `plan_outputs`, which leaves locked
    // notes out. Uses an in-memory SQLite so it stays fast.
    // ------------------------------------------------------------------
    mod db {
        use super::super::fetch_unspent_notes_by_pool;
        use sqlx::{Connection, SqliteConnection};

        async fn insert_note(
            conn: &mut SqliteConnection,
            id: u32,
            account: u32,
            pool: u8,
            value: i64,
            locked: bool,
            id_asset: Option<i64>,
        ) {
            sqlx::query(
                "INSERT INTO notes (id_note, height, account, pool, nullifier, tx, value, locked, id_asset)
                 VALUES (?, 100, ?, ?, ?, 0, ?, ?, ?)",
            )
            .bind(id)
            .bind(account)
            .bind(pool)
            .bind(vec![id as u8; 32]) // distinct, non-empty nullifier
            .bind(value)
            .bind(locked)
            .bind(id_asset)
            .execute(&mut *conn)
            .await
            .unwrap();
        }

        #[tokio::test]
        async fn fetch_excludes_spent_and_other_accounts_and_flags_locked() {
            let mut conn = SqliteConnection::connect(":memory:").await.unwrap();
            crate::db::create_schema(&mut conn).await.unwrap();

            // A ZSA asset so we can check the asset_base COALESCE branch.
            let asset_base = vec![0xABu8; 32];
            sqlx::query(
                "INSERT INTO assets (id_asset, asset_desc_hash, ik, asset_base, first_seen_height)
                 VALUES (1, X'00', X'00', ?, 1)",
            )
            .bind(asset_base.clone())
            .execute(&mut conn)
            .await
            .unwrap();

            insert_note(&mut conn, 1, 1, 1, 100_000, false, None).await; // included (Sapling)
            insert_note(&mut conn, 2, 1, 2, 100_000, true, None).await; // included, locked
            insert_note(&mut conn, 3, 1, 2, 100_000, false, None).await; // excluded: spent
            insert_note(&mut conn, 4, 1, 0, 100_000, false, None).await; // included (transparent)
            insert_note(&mut conn, 5, 2, 1, 100_000, false, None).await; // excluded: other account
            insert_note(&mut conn, 6, 1, 2, 100_000, false, Some(1)).await; // included, ZSA asset

            // Note 3 has been spent.
            sqlx::query(
                "INSERT INTO spends (id_note, height, account, pool, tx, value)
                 VALUES (3, 101, 1, 2, 0, 100000)",
            )
            .execute(&mut conn)
            .await
            .unwrap();

            let pools = fetch_unspent_notes_by_pool(&mut conn, 1).await.unwrap();

            let ids: Vec<u32> = pools.iter().flatten().map(|n| n.id).collect();
            assert_eq!(ids, vec![4, 1, 2, 6], "only unspent, own-account notes");
            let locked: Vec<u32> = pools.iter().flatten().filter(|n| n.locked).map(|n| n.id).collect();
            assert_eq!(locked, vec![2], "the lock flag is read");

            // Grouped by pool.
            assert_eq!(pools[0].iter().map(|n| n.id).collect::<Vec<_>>(), vec![4]);
            assert_eq!(pools[1].iter().map(|n| n.id).collect::<Vec<_>>(), vec![1]);
            assert_eq!(pools[2].iter().map(|n| n.id).collect::<Vec<_>>(), vec![2, 6]);

            // asset_base COALESCE: no id_asset → 32-zero ZEC sentinel; id_asset → real base.
            let zec = &pools[1][0];
            assert_eq!(zec.asset_base, vec![0u8; 32]);
            let zsa = &pools[2][1];
            assert_eq!(zsa.asset_base, vec![0xABu8; 32]);
        }
    }
}
