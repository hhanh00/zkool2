//! Stateless send-time resolution of allowlisted unscheduled network upgrades.
//!
//! ## Trust model and scope boundaries
//!
//! - **Stateless & stack-scoped:** Global [`Network`] is never mutated and no
//!   runtime upgrade heights are persisted. Each send, sweep, migration, or
//!   broadcast resolves a stack-scoped [`RuntimeNetwork`] from fresh server
//!   upgrade metadata (`GetLightdInfo` on lightwalletd, `getblockchaininfo` on
//!   Zebra).
//! - **Dormant when empty:** When [`RPC_UPGRADE_ALLOWLIST`] has no unscheduled
//!   upgrades for the network (or on `ZsaRegtest`, which is always immune),
//!   callers delegate straight to `client.latest_height()` with zero extra RPCs.
//! - **Public 2-of-3 quorum on advertised upgrades:** Mainnet `https` reviewed
//!   operators (`zec.rocks`, `zec.stardust.rest`, `fastz.cash`) and built-in
//!   community public endpoints require agreement from at least two distinct
//!   reviewed operators (with tips within [`MAX_QUORUM_TIP_DRIFT_BLOCKS`])
//!   before accepting an advertised active or pending upgrade. Peer probes
//!   strictly honor `Coin`'s configured transport (Direct / Tor / Proxy).
//! - **Privacy & pinned backends:** Non-Mainnet, custom hosts/ports, `.onion`
//!   endpoints, Nym mixnet (`nym://` or `transport == 2`), and Zebra JSON-RPC
//!   (`server_type != 0`) are classified as `PinnedSingleServer` and never issue
//!   peer probes.
//! - **Cold boot after activation:** An active allowlisted `consensusBranchId`
//!   works without any prior pending announcement by activating the upgrade on
//!   the stack-scoped [`RuntimeNetwork`] at `floor + 1` (immediately after the
//!   highest statically known preceding upgrade).

use std::fmt;
use std::time::Duration;

use anyhow::{anyhow, bail, Result};
use futures::stream::{FuturesUnordered, StreamExt};
use tonic::transport::Uri;
use zcash_primitives::transaction::Transaction;
use zcash_protocol::consensus::{
    BlockHeight, BranchId, NetworkType, NetworkUpgrade, OrchardMode, Parameters,
};

use crate::api::coin::{Coin, Network};
use crate::net::ChainUpgradeInfo;
use crate::Client;

/// Compiled-in unscheduled network upgrades eligible for stateless send-time
/// activation from RPC metadata.
pub(crate) const RPC_UPGRADE_ALLOWLIST: &[NetworkUpgrade] = &[NetworkUpgrade::Nu8];

/// Nodes reject a transaction that expires within this many blocks of the next
/// block as expiring soon.
pub(crate) const TX_EXPIRING_SOON_BLOCKS: u32 = 3;

pub(crate) const SEND_HOLD_MESSAGE: &str =
    "Transactions can't be sent this close to the network upgrade. Try again after it activates.";

const MIN_PUBLIC_OPERATOR_AGREEMENT: usize = 2;
const MAX_QUORUM_TIP_DRIFT_BLOCKS: u32 = 5;
const QUORUM_PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const SLOW_QUORUM_PROBE_TIMEOUT: Duration = Duration::from_secs(15);

const STARDUST_PROBE_URLS: &[&str] = &[
    "https://us.zec.stardust.rest:443",
    "https://eu.zec.stardust.rest:443",
];
const ZEC_ROCKS_PROBE_URLS: &[&str] = &["https://zec.rocks:443", "https://eu.zec.rocks:443"];
const ZCASH_LABS_PROBE_URLS: &[&str] = &[
    "https://rpc.fastz.cash:443",
    "https://eu.fastz.cash:443",
];

/// Stack-scoped [`Parameters`] for a single send, sweep, or broadcast check.
///
/// Overrides at most one allowlisted unscheduled upgrade without mutating
/// global [`Network`] state.
#[derive(Clone, Copy, Debug)]
pub struct RuntimeNetwork {
    base: Network,
    upgrade_override: Option<(NetworkUpgrade, BlockHeight)>,
}

impl RuntimeNetwork {
    pub fn from_base(base: Network) -> Self {
        Self {
            base,
            upgrade_override: None,
        }
    }

    pub fn with_upgrade_activation(
        base: Network,
        upgrade: NetworkUpgrade,
        activation_height: BlockHeight,
    ) -> Self {
        Self {
            base,
            upgrade_override: Some((upgrade, activation_height)),
        }
    }

    pub fn base(&self) -> &Network {
        &self.base
    }
}

impl Parameters for RuntimeNetwork {
    fn network_type(&self) -> NetworkType {
        self.base.network_type()
    }

    fn activation_height(&self, nu: NetworkUpgrade) -> Option<BlockHeight> {
        if let Some((overridden, height)) = self.upgrade_override {
            if overridden == nu {
                return Some(height);
            }
        }
        self.base.activation_height(nu)
    }

    fn orchard_mode(&self) -> OrchardMode {
        self.base.orchard_mode()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ResolvedSendNetwork {
    pub network: RuntimeNetwork,
    pub tip_height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PublicOperator {
    Stardust,
    ZecRocks,
    ZcashLabs,
}

impl PublicOperator {
    const ALL: [Self; 3] = [Self::Stardust, Self::ZecRocks, Self::ZcashLabs];

    fn probe_urls(self) -> &'static [&'static str] {
        match self {
            Self::Stardust => STARDUST_PROBE_URLS,
            Self::ZecRocks => ZEC_ROCKS_PROBE_URLS,
            Self::ZcashLabs => ZCASH_LABS_PROBE_URLS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EndpointTrust {
    ReviewedPublic(PublicOperator),
    CommunityPublic,
    PinnedSingleServer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UpgradeClaim {
    None,
    Active(NetworkUpgrade),
    Pending {
        upgrade: NetworkUpgrade,
        activation_height: u32,
    },
}

impl fmt::Display for UpgradeClaim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => write!(f, "none"),
            Self::Active(nu) => write!(f, "active {nu}"),
            Self::Pending {
                upgrade,
                activation_height,
            } => write!(f, "pending {upgrade} at height {activation_height}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ParsedObservation {
    tip_height: u32,
    claim: UpgradeClaim,
}

pub(crate) fn preceding_upgrade(nu: NetworkUpgrade) -> Option<NetworkUpgrade> {
    match nu {
        NetworkUpgrade::Overwinter => None,
        NetworkUpgrade::Sapling => Some(NetworkUpgrade::Overwinter),
        NetworkUpgrade::Blossom => Some(NetworkUpgrade::Sapling),
        NetworkUpgrade::Heartwood => Some(NetworkUpgrade::Blossom),
        NetworkUpgrade::Canopy => Some(NetworkUpgrade::Heartwood),
        NetworkUpgrade::Nu5 => Some(NetworkUpgrade::Canopy),
        NetworkUpgrade::Nu6 => Some(NetworkUpgrade::Nu5),
        NetworkUpgrade::Nu6_1 => Some(NetworkUpgrade::Nu6),
        NetworkUpgrade::Nu6_2 => Some(NetworkUpgrade::Nu6_1),
        NetworkUpgrade::Nu6_3 => Some(NetworkUpgrade::Nu6_2),
        NetworkUpgrade::Zsa => Some(NetworkUpgrade::Nu6_2),
        NetworkUpgrade::Nu7 => Some(NetworkUpgrade::Nu6_3),
        NetworkUpgrade::Nu8 => Some(NetworkUpgrade::Nu7),
    }
}

/// Whether consensus branch `earlier` strictly precedes `later`.
pub(crate) fn branch_precedes(earlier: BranchId, later: BranchId) -> bool {
    if earlier == later {
        return false;
    }
    let Some(later_nu) = later.network_upgrade() else {
        return false;
    };
    let Some(earlier_nu) = earlier.network_upgrade() else {
        return true; // Sprout precedes every upgrade.
    };
    let mut cursor = preceding_upgrade(later_nu);
    while let Some(nu) = cursor {
        if nu == earlier_nu {
            return true;
        }
        cursor = preceding_upgrade(nu);
    }
    false
}

/// Highest statically-known activation height on `network` strictly preceding
/// `upgrade` (excluding any `u32::MAX` inactive sentinel).
pub(crate) fn highest_known_activation_before(
    network: Network,
    upgrade: NetworkUpgrade,
) -> Option<u32> {
    let mut best = None;
    let mut cursor = preceding_upgrade(upgrade);
    while let Some(nu) = cursor {
        if let Some(height) = network.activation_height(nu).map(u32::from) {
            if height != u32::MAX {
                best = Some(best.map_or(height, |prev: u32| prev.max(height)));
            }
        }
        cursor = preceding_upgrade(nu);
    }
    best
}

/// The first upgrade activation strictly after `height`, if one is scheduled.
pub(crate) fn next_activation_after<P: Parameters>(
    network: &P,
    height: BlockHeight,
) -> Option<BlockHeight> {
    match BranchId::for_height(network, height).height_bounds(network) {
        Some((_, Some(next))) => Some(next),
        _ => None,
    }
}

/// Whether a block at `height` uses a different consensus branch from a
/// transaction targeting `target_height`.
pub(crate) fn crosses<P: Parameters>(network: &P, target_height: u32, height: u32) -> bool {
    BranchId::for_height(network, BlockHeight::from_u32(target_height))
        != BranchId::for_height(network, BlockHeight::from_u32(height))
}

/// `expiry` capped at the last block of the consensus branch active at
/// `target_height`.
pub(crate) fn cap_expiry_at_branch_end<P: Parameters>(
    network: &P,
    target_height: BlockHeight,
    expiry: BlockHeight,
) -> BlockHeight {
    next_activation_after(network, target_height)
        .map_or(expiry, |next| expiry.min((next - 1).max(target_height)))
}

/// Refuses a transaction whose capped expiry is so close to the next upgrade
/// that nodes would reject it as expiring soon.
pub(crate) fn ensure_send_outside_upgrade_edge<P: Parameters>(
    network: &P,
    target_height: BlockHeight,
    expiry_height: BlockHeight,
) -> Result<()> {
    let capped = cap_expiry_at_branch_end(network, target_height, expiry_height);
    if capped < target_height + TX_EXPIRING_SOON_BLOCKS {
        bail!("{SEND_HOLD_MESSAGE}");
    }
    Ok(())
}

/// Pre-broadcast guard for an extracted transaction against the server's fresh
/// `tip_height` and resolved `network`:
/// - Rejects transactions signed for a strictly older consensus branch.
/// - Rejects transactions whose consensus branch is not yet active at
///   `tip_height + 1` (fresh-tip future-branch guard, F-163).
/// - Rejects transactions that are expired or expiring within
///   [`TX_EXPIRING_SOON_BLOCKS`] of `tip_height + 1` (after capping at the
///   current branch's end).
pub(crate) fn ensure_tx_not_expired_or_obsolete<P: Parameters>(
    network: &P,
    tx: &Transaction,
    tip_height: u32,
) -> Result<()> {
    let next_height = tip_height.saturating_add(1);
    let next_block = BlockHeight::from_u32(next_height);
    let expected_branch = BranchId::for_height(network, next_block);
    let tx_branch = tx.consensus_branch_id();

    if branch_precedes(tx_branch, expected_branch) {
        bail!(
            "Transaction was signed for an obsolete consensus branch ({tx_branch:?}) before the network upgrade; recreate and sign it again"
        );
    }
    if tx_branch != expected_branch {
        bail!(
            "Transaction consensus branch ({tx_branch:?}) is not yet active at next block {next_height} (expected {expected_branch:?}); try again after activation or switch server"
        );
    }

    let expiry_height = u32::from(tx.expiry_height());
    let effective_expiry = if expiry_height == 0 {
        next_activation_after(network, next_block)
            .map_or(0, |next| u32::from((next - 1).max(next_block)))
    } else {
        u32::from(cap_expiry_at_branch_end(
            network,
            next_block,
            BlockHeight::from_u32(expiry_height),
        ))
    };

    if effective_expiry != 0
        && u64::from(next_height) + u64::from(TX_EXPIRING_SOON_BLOCKS) > u64::from(effective_expiry)
    {
        if tip_height < effective_expiry
            && crosses(network, effective_expiry, effective_expiry.saturating_add(1))
        {
            bail!("{SEND_HOLD_MESSAGE}");
        }
        bail!(
            "Transaction has expired or is expiring too soon (expiry {effective_expiry}, chain tip {tip_height}); recreate and sign it again"
        );
    }

    Ok(())
}

/// Resolve the stack-scoped [`RuntimeNetwork`] and live chain tip height for a
/// single send, sweep, or broadcast operation.
///
/// When [`RPC_UPGRADE_ALLOWLIST`] has no unscheduled upgrades for `coin`'s
/// network (including always on `ZsaRegtest`), this delegates directly to
/// `client.latest_height()` with zero extra RPCs.
pub(crate) async fn resolve_send_network(
    coin: &Coin,
    client: &mut Client,
) -> Result<ResolvedSendNetwork> {
    resolve_send_network_with_allowlist(coin, client, RPC_UPGRADE_ALLOWLIST).await
}

async fn resolve_send_network_with_allowlist(
    coin: &Coin,
    client: &mut Client,
    allowlist: &[NetworkUpgrade],
) -> Result<ResolvedSendNetwork> {
    let network = coin.network();
    let eligible = unscheduled_allowlist(network, allowlist);
    if eligible.is_empty() {
        let tip_height = client.latest_height().await?;
        return Ok(ResolvedSendNetwork {
            network: RuntimeNetwork::from_base(network),
            tip_height,
        });
    }
    resolve_with_policy(coin, client, &eligible, None).await
}

async fn resolve_with_policy(
    coin: &Coin,
    client: &mut Client,
    eligible: &[NetworkUpgrade],
    peer_override: Option<(EndpointTrust, Vec<Vec<String>>)>,
) -> Result<ResolvedSendNetwork> {
    let network = coin.network();
    let Some(info) = client.chain_upgrade_info().await? else {
        let tip_height = client.latest_height().await?;
        return Ok(ResolvedSendNetwork {
            network: RuntimeNetwork::from_base(network),
            tip_height,
        });
    };

    let selected = parse_observation(network, eligible, &info)?;
    if matches!(selected.claim, UpgradeClaim::None) {
        return Ok(ResolvedSendNetwork {
            network: RuntimeNetwork::from_base(network),
            tip_height: selected.tip_height,
        });
    }

    let (trust, peer_groups) = peer_override.unwrap_or_else(|| {
        let trust = classify_endpoint(network, coin.server_type, coin.transport, &coin.url);
        (trust, default_peer_groups(trust))
    });

    if !matches!(trust, EndpointTrust::PinnedSingleServer) {
        let initial_votes = usize::from(matches!(trust, EndpointTrust::ReviewedPublic(_)));
        verify_public_quorum(coin, network, eligible, selected, initial_votes, &peer_groups)
            .await?;
    }

    Ok(ResolvedSendNetwork {
        network: apply_claim(network, selected.claim)?,
        tip_height: selected.tip_height,
    })
}

async fn verify_public_quorum(
    coin: &Coin,
    network: Network,
    eligible: &[NetworkUpgrade],
    selected: ParsedObservation,
    initial_votes: usize,
    peer_groups: &[Vec<String>],
) -> Result<()> {
    let mut pending: FuturesUnordered<_> = peer_groups
        .iter()
        .map(|urls| probe_operator_group(coin, network, eligible, selected, urls))
        .collect();

    let mut votes = initial_votes;
    let mut remaining = pending.len();
    while let Some(agreed) = pending.next().await {
        remaining -= 1;
        if agreed {
            votes += 1;
            if votes >= MIN_PUBLIC_OPERATOR_AGREEMENT {
                return Ok(());
            }
        }
        if votes + remaining < MIN_PUBLIC_OPERATOR_AGREEMENT {
            break;
        }
    }

    bail!(
        "Could not confirm advertised network upgrade ({}) across independent public servers; try again or switch server",
        selected.claim
    )
}

async fn probe_operator_group(
    coin: &Coin,
    network: Network,
    eligible: &[NetworkUpgrade],
    selected: ParsedObservation,
    urls: &[String],
) -> bool {
    let timeout = if coin.transport == 0 {
        QUORUM_PROBE_TIMEOUT
    } else {
        SLOW_QUORUM_PROBE_TIMEOUT
    };
    for url in urls {
        let Ok(info) = coin.probe_lwd_upgrade_info(url, timeout).await else {
            continue;
        };
        let Ok(peer) = parse_observation(network, eligible, &info) else {
            continue;
        };
        let tips_close =
            peer.tip_height.abs_diff(selected.tip_height) <= MAX_QUORUM_TIP_DRIFT_BLOCKS;
        if tips_close && claims_agree(selected, peer) {
            return true;
        }
    }
    false
}

/// Whether `selected` and `peer` agree on the same upgrade claim, tolerating
/// the 1–2 block activation boundary where one server has crossed `A`
/// (`Active(nu)`) while another is still just below `A` (`Pending { nu, A }`).
fn claims_agree(selected: ParsedObservation, peer: ParsedObservation) -> bool {
    if selected.claim == peer.claim {
        return true;
    }
    match (selected.claim, peer.claim) {
        (
            UpgradeClaim::Active(s_nu),
            UpgradeClaim::Pending {
                upgrade: p_nu,
                activation_height,
            },
        ) => s_nu == p_nu && activation_height <= selected.tip_height.saturating_add(1),
        (
            UpgradeClaim::Pending {
                upgrade: s_nu,
                activation_height,
            },
            UpgradeClaim::Active(p_nu),
        ) => s_nu == p_nu && activation_height <= peer.tip_height.saturating_add(1),
        _ => false,
    }
}

pub(crate) fn unscheduled_allowlist(
    network: Network,
    allowlist: &[NetworkUpgrade],
) -> Vec<NetworkUpgrade> {
    if matches!(network, Network::ZsaRegtest(_)) {
        return Vec::new();
    }
    allowlist
        .iter()
        .copied()
        .filter(|&nu| network.activation_height(nu).is_none())
        .collect()
}

fn classify_endpoint(
    network: Network,
    server_type: u8,
    transport: u8,
    url: &str,
) -> EndpointTrust {
    if !matches!(network, Network::Main) {
        return EndpointTrust::PinnedSingleServer;
    }
    if server_type != 0 || transport == 2 {
        return EndpointTrust::PinnedSingleServer;
    }
    if url.trim().to_ascii_lowercase().starts_with("nym://") {
        return EndpointTrust::PinnedSingleServer;
    }
    let Some((scheme, host, port)) = normalized_endpoint(url) else {
        return EndpointTrust::PinnedSingleServer;
    };
    if scheme != "https" || host.ends_with(".onion") {
        return EndpointTrust::PinnedSingleServer;
    }
    match (host.as_str(), port) {
        ("us.zec.stardust.rest" | "eu.zec.stardust.rest" | "kr.zec.stardust.rest", 443) => {
            EndpointTrust::ReviewedPublic(PublicOperator::Stardust)
        }
        ("zec.rocks" | "eu.zec.rocks" | "na.zec.rocks" | "sa.zec.rocks" | "ap.zec.rocks", 443) => {
            EndpointTrust::ReviewedPublic(PublicOperator::ZecRocks)
        }
        (
            "rpc.fastz.cash" | "eu.fastz.cash" | "na.fastz.cash" | "sa.fastz.cash"
            | "ap.fastz.cash",
            443,
        ) => EndpointTrust::ReviewedPublic(PublicOperator::ZcashLabs),
        ("z3.deepikaw.xyz" | "zprivacy.online", 443) | ("lwd.zcashexplorer.app", 9067) => {
            EndpointTrust::CommunityPublic
        }
        _ => EndpointTrust::PinnedSingleServer,
    }
}

fn default_peer_groups(trust: EndpointTrust) -> Vec<Vec<String>> {
    match trust {
        EndpointTrust::PinnedSingleServer => Vec::new(),
        EndpointTrust::ReviewedPublic(selected_op) => PublicOperator::ALL
            .into_iter()
            .filter(|&op| op != selected_op)
            .map(|op| op.probe_urls().iter().map(|s| (*s).to_string()).collect())
            .collect(),
        EndpointTrust::CommunityPublic => PublicOperator::ALL
            .into_iter()
            .map(|op| op.probe_urls().iter().map(|s| (*s).to_string()).collect())
            .collect(),
    }
}

fn normalized_endpoint(url: &str) -> Option<(String, String, u16)> {
    let uri = url.trim().parse::<Uri>().ok()?;
    let scheme = uri.scheme_str()?.to_ascii_lowercase();
    let host = uri.host()?.trim_end_matches('.').to_ascii_lowercase();
    let default_port = match scheme.as_str() {
        "https" => 443,
        "http" => 80,
        _ => return None,
    };
    Some((scheme, host, uri.port_u16().unwrap_or(default_port)))
}

fn chain_name_matches(network: Network, chain_name: &str) -> bool {
    let name = chain_name.trim().to_ascii_lowercase();
    match network {
        Network::Main => matches!(name.as_str(), "main" | "mainnet"),
        Network::Test => matches!(name.as_str(), "test" | "testnet"),
        Network::Regtest(_) | Network::ZsaRegtest(_) => name == "regtest",
    }
}

fn parse_observation(
    network: Network,
    eligible: &[NetworkUpgrade],
    info: &ChainUpgradeInfo,
) -> Result<ParsedObservation> {
    if !chain_name_matches(network, &info.chain_name) {
        bail!(
            "server chainName {:?} does not match {:?}",
            info.chain_name,
            network
        );
    }
    let tip_height = u32::try_from(info.block_height)
        .map_err(|_| anyhow!("server blockHeight exceeds u32"))?;
    if tip_height == 0 {
        bail!("server returned blockHeight 0");
    }

    if let Some(upgrade) = parse_branch_id_upgrade(&info.consensus_branch_id)? {
        if eligible.contains(&upgrade) {
            let floor = require_floor(network, upgrade)?;
            if tip_height <= floor {
                bail!(
                    "server claimed {upgrade} active at tip {tip_height} <= prior upgrade {floor}"
                );
            }
            return Ok(ParsedObservation {
                tip_height,
                claim: UpgradeClaim::Active(upgrade),
            });
        }
    }

    if let Some(upgrade) = match_allowlisted_upgrade_name(&info.upgrade_name, eligible) {
        if info.upgrade_height > u64::from(tip_height) {
            if let Ok(activation_height) = u32::try_from(info.upgrade_height) {
                let floor = require_floor(network, upgrade)?;
                if activation_height <= floor {
                    bail!(
                        "server claimed {upgrade} pending at {activation_height} <= prior upgrade {floor}"
                    );
                }
                return Ok(ParsedObservation {
                    tip_height,
                    claim: UpgradeClaim::Pending {
                        upgrade,
                        activation_height,
                    },
                });
            }
        }
    }

    Ok(ParsedObservation {
        tip_height,
        claim: UpgradeClaim::None,
    })
}

fn require_floor(network: Network, upgrade: NetworkUpgrade) -> Result<u32> {
    highest_known_activation_before(network, upgrade)
        .ok_or_else(|| anyhow!("no preceding upgrade height for {upgrade}"))
}

fn parse_branch_id_upgrade(raw: &str) -> Result<Option<NetworkUpgrade>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    let branch_u32 = u32::from_str_radix(hex, 16)
        .map_err(|_| anyhow!("invalid consensusBranchId {raw:?}"))?;
    Ok(BranchId::try_from(branch_u32)
        .ok()
        .and_then(|branch| branch.network_upgrade()))
}

fn normalize_upgrade_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn match_allowlisted_upgrade_name(
    raw_name: &str,
    eligible: &[NetworkUpgrade],
) -> Option<NetworkUpgrade> {
    let normalized = normalize_upgrade_name(raw_name);
    (!normalized.is_empty()).then(|| {
        eligible
            .iter()
            .copied()
            .find(|nu| normalize_upgrade_name(&nu.to_string()) == normalized)
    })?
}

fn apply_claim(network: Network, claim: UpgradeClaim) -> Result<RuntimeNetwork> {
    match claim {
        UpgradeClaim::None => Ok(RuntimeNetwork::from_base(network)),
        UpgradeClaim::Active(upgrade) => {
            let synthetic_height = require_floor(network, upgrade)?
                .checked_add(1)
                .ok_or_else(|| anyhow!("activation height overflow"))?;
            Ok(RuntimeNetwork::with_upgrade_activation(
                network,
                upgrade,
                BlockHeight::from_u32(synthetic_height),
            ))
        }
        UpgradeClaim::Pending {
            upgrade,
            activation_height,
        } => Ok(RuntimeNetwork::with_upgrade_activation(
            network,
            upgrade,
            BlockHeight::from_u32(activation_height),
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::pin::Pin;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    use tokio_stream::Stream;
    use tonic::{async_trait, Request, Response, Status};
    use zcash_primitives::transaction::{Authorized, TransactionData, TxVersion};
    use zcash_protocol::value::Zatoshis;

    use super::*;
    use crate::api::coin::network_for_coin;
    use crate::lwd::{
        compact_tx_streamer_client::CompactTxStreamerClient,
        compact_tx_streamer_server::{CompactTxStreamer, CompactTxStreamerServer},
        *,
    };
    use crate::net::idle::IdleTimeout;

    type EmptyStream<T> = Pin<Box<dyn Stream<Item = std::result::Result<T, Status>> + Send>>;

    struct MockInfoLwd {
        info: LightdInfo,
        info_calls: Arc<AtomicUsize>,
        latest_calls: Arc<AtomicUsize>,
    }

    #[async_trait]
    impl CompactTxStreamer for MockInfoLwd {
        type GetBlockRangeStream = EmptyStream<CompactBlock>;
        type GetTaddressTxidsStream = EmptyStream<RawTransaction>;
        type GetMempoolTxStream = EmptyStream<CompactTx>;
        type GetMempoolStreamStream = EmptyStream<RawTransaction>;
        type GetAddressUtxosStreamStream = EmptyStream<GetAddressUtxosReply>;
        type GetSubtreeRootsStream = EmptyStream<SubtreeRoot>;

        async fn get_latest_block(
            &self,
            _: Request<ChainSpec>,
        ) -> std::result::Result<Response<BlockId>, Status> {
            self.latest_calls.fetch_add(1, Ordering::SeqCst);
            Ok(Response::new(BlockId {
                height: self.info.block_height,
                hash: vec![],
            }))
        }

        async fn get_lightd_info(
            &self,
            _: Request<Empty>,
        ) -> std::result::Result<Response<LightdInfo>, Status> {
            self.info_calls.fetch_add(1, Ordering::SeqCst);
            Ok(Response::new(self.info.clone()))
        }

        async fn get_block(&self, _: Request<BlockId>) -> std::result::Result<Response<CompactBlock>, Status> { unimplemented!() }
        async fn get_block_range(&self, _: Request<BlockRange>) -> std::result::Result<Response<Self::GetBlockRangeStream>, Status> { unimplemented!() }
        async fn get_transaction(&self, _: Request<TxFilter>) -> std::result::Result<Response<RawTransaction>, Status> { unimplemented!() }
        async fn send_transaction(&self, _: Request<RawTransaction>) -> std::result::Result<Response<SendResponse>, Status> { unimplemented!() }
        async fn get_taddress_txids(&self, _: Request<TransparentAddressBlockFilter>) -> std::result::Result<Response<Self::GetTaddressTxidsStream>, Status> { unimplemented!() }
        async fn get_taddress_balance(&self, _: Request<AddressList>) -> std::result::Result<Response<Balance>, Status> { unimplemented!() }
        async fn get_taddress_balance_stream(&self, _: Request<tonic::Streaming<Address>>) -> std::result::Result<Response<Balance>, Status> { unimplemented!() }
        async fn get_mempool_tx(&self, _: Request<Exclude>) -> std::result::Result<Response<Self::GetMempoolTxStream>, Status> { unimplemented!() }
        async fn get_mempool_stream(&self, _: Request<Empty>) -> std::result::Result<Response<Self::GetMempoolStreamStream>, Status> { unimplemented!() }
        async fn get_tree_state(&self, _: Request<BlockId>) -> std::result::Result<Response<TreeState>, Status> { unimplemented!() }
        async fn get_address_utxos(&self, _: Request<GetAddressUtxosArg>) -> std::result::Result<Response<GetAddressUtxosReplyList>, Status> { unimplemented!() }
        async fn get_subtree_roots(&self, _: Request<GetSubtreeRootsArg>) -> std::result::Result<Response<Self::GetSubtreeRootsStream>, Status> { unimplemented!() }
        async fn get_address_utxos_stream(&self, _: Request<GetAddressUtxosArg>) -> std::result::Result<Response<Self::GetAddressUtxosStreamStream>, Status> { unimplemented!() }
        async fn ping(&self, _: Request<crate::lwd::Duration>) -> std::result::Result<Response<PingResponse>, Status> { unimplemented!() }
    }

    struct MockServerHandle {
        url: String,
        client: Client,
        info_calls: Arc<AtomicUsize>,
        latest_calls: Arc<AtomicUsize>,
        task: tokio::task::JoinHandle<()>,
    }

    impl Drop for MockServerHandle {
        fn drop(&mut self) {
            self.task.abort();
        }
    }

    impl MockServerHandle {
        async fn start(info: LightdInfo) -> Self {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let info_calls = Arc::new(AtomicUsize::new(0));
            let latest_calls = Arc::new(AtomicUsize::new(0));
            let svc = CompactTxStreamerServer::new(MockInfoLwd {
                info,
                info_calls: info_calls.clone(),
                latest_calls: latest_calls.clone(),
            });
            let task = tokio::spawn(async move {
                let _ = tonic::transport::Server::builder()
                    .add_service(svc)
                    .serve_with_incoming(tonic::transport::server::TcpIncoming::from(listener))
                    .await;
            });
            let url = format!("http://{addr}");
            let channel = tonic::transport::Endpoint::from_shared(url.clone())
                .unwrap()
                .connect()
                .await
                .unwrap();
            let grpc = CompactTxStreamerClient::new(IdleTimeout::new(
                channel,
                std::time::Duration::from_secs(10),
            ));
            let client: Client = Box::new(crate::net::lwd::LwdClient::new(grpc));
            Self {
                url,
                client,
                info_calls,
                latest_calls,
                task,
            }
        }
    }

    fn lightd_info(
        chain_name: &str,
        tip: u64,
        branch: BranchId,
        upgrade_name: &str,
        upgrade_height: u64,
    ) -> LightdInfo {
        LightdInfo {
            chain_name: chain_name.to_string(),
            block_height: tip,
            consensus_branch_id: format!("{:08x}", u32::from(branch)),
            upgrade_name: upgrade_name.to_string(),
            upgrade_height,
            ..Default::default()
        }
    }

    fn dummy_tx(branch: BranchId, expiry_height: u32) -> Transaction {
        TransactionData::<Authorized>::from_parts(
            TxVersion::V5,
            branch,
            0,
            BlockHeight::from_u32(expiry_height),
            Zatoshis::ZERO,
            None,
            None,
            None,
            None,
        )
        .freeze()
        .unwrap()
    }

    #[test]
    fn allowlist_and_endpoint_trust_rules() {
        let regtest = network_for_coin(2);
        let zsa = network_for_coin(3);

        assert!(unscheduled_allowlist(Network::Main, &[NetworkUpgrade::Nu7]).is_empty());
        assert!(unscheduled_allowlist(Network::Test, &[NetworkUpgrade::Nu7]).is_empty());
        assert_eq!(
            unscheduled_allowlist(regtest, &[NetworkUpgrade::Nu7]),
            vec![NetworkUpgrade::Nu7]
        );
        // ZSA regtest is always immune to RPC upgrade activation.
        assert!(unscheduled_allowlist(zsa, &[NetworkUpgrade::Nu7]).is_empty());
        assert_eq!(RuntimeNetwork::from_base(zsa).orchard_mode(), OrchardMode::Zsa);

        // Reviewed public operators on mainnet https:443.
        assert_eq!(
            classify_endpoint(Network::Main, 0, 0, "https://EU.ZEC.STARDUST.REST.:443"),
            EndpointTrust::ReviewedPublic(PublicOperator::Stardust)
        );
        assert_eq!(
            classify_endpoint(Network::Main, 0, 0, "https://zec.rocks"),
            EndpointTrust::ReviewedPublic(PublicOperator::ZecRocks)
        );
        assert_eq!(
            classify_endpoint(Network::Main, 0, 0, "https://rpc.fastz.cash:443"),
            EndpointTrust::ReviewedPublic(PublicOperator::ZcashLabs)
        );
        // Community public endpoints.
        assert_eq!(
            classify_endpoint(Network::Main, 0, 0, "https://lwd.zcashexplorer.app:9067"),
            EndpointTrust::CommunityPublic
        );
        // Tor transport (1) or proxy (3) on public mainnet still classifies as public
        // and routes probes through the same transport.
        assert_eq!(
            classify_endpoint(Network::Main, 0, 1, "https://zec.rocks:443"),
            EndpointTrust::ReviewedPublic(PublicOperator::ZecRocks)
        );
        // Privacy-sensitive and non-catalog endpoints stay PinnedSingleServer.
        for (net, server_type, transport, url) in [
            (Network::Main, 0, 0, "https://custom.fastz.cash:443"),
            (Network::Main, 0, 0, "https://rpc.fastz.cash:9067"),
            (Network::Main, 0, 0, "http://rpc.fastz.cash:443"),
            (Network::Main, 0, 1, "https://abcdef123456.onion:443"),
            (Network::Main, 0, 2, "https://zec.rocks:443"),
            (Network::Main, 0, 0, "nym://recipient.key@gateway"),
            (Network::Main, 1, 0, "https://zec.rocks:443"),
            (Network::Test, 0, 0, "https://testnet.zec.rocks:443"),
            (regtest, 0, 0, "http://127.0.0.1:9067"),
        ] {
            assert_eq!(
                classify_endpoint(net, server_type, transport, url),
                EndpointTrust::PinnedSingleServer,
                "expected PinnedSingleServer for ({net:?}, {server_type}, {transport}, {url})"
            );
        }
    }

    #[test]
    fn observation_parsing_and_expiry_cap() {
        let regtest = network_for_coin(2);
        let eligible = [NetworkUpgrade::Nu7];
        let floor = highest_known_activation_before(regtest, NetworkUpgrade::Nu7).unwrap();
        assert_eq!(floor, 250);

        // Cold-boot active upgrade (no upgradeName/upgradeHeight) activates at floor + 1.
        let active_info = ChainUpgradeInfo::from(lightd_info(
            "regtest",
            u64::from(floor + 100),
            BranchId::Nu7,
            "",
            0,
        ));
        let active = parse_observation(regtest, &eligible, &active_info).unwrap();
        assert_eq!(active.claim, UpgradeClaim::Active(NetworkUpgrade::Nu7));
        let active_net = apply_claim(regtest, active.claim).unwrap();
        assert_eq!(
            BranchId::for_height(&active_net, BlockHeight::from_u32(floor + 101)),
            BranchId::Nu7
        );

        // Pending upgrade normalizes separators ("NU7", "Nu-7", "nu_7") and caps expiry.
        for label in ["NU7", "Nu-7", "nu_7"] {
            let pending_info = ChainUpgradeInfo::from(lightd_info(
                "regtest",
                u64::from(floor + 100),
                BranchId::Nu6_3,
                label,
                u64::from(floor + 110),
            ));
            let pending = parse_observation(regtest, &eligible, &pending_info).unwrap();
            assert_eq!(
                pending.claim,
                UpgradeClaim::Pending {
                    upgrade: NetworkUpgrade::Nu7,
                    activation_height: floor + 110,
                }
            );
            let pending_net = apply_claim(regtest, pending.claim).unwrap();
            assert_eq!(
                cap_expiry_at_branch_end(
                    &pending_net,
                    BlockHeight::from_u32(floor + 101),
                    BlockHeight::from_u32(floor + 141),
                ),
                BlockHeight::from_u32(floor + 109)
            );
            // Inside the 3-block hold window before activation (tip = A - 4 => target = A - 3 => capped = A - 1 < target + 3).
            assert!(ensure_send_outside_upgrade_edge(
                &pending_net,
                BlockHeight::from_u32(floor + 107),
                BlockHeight::from_u32(floor + 147),
            )
            .is_err());
            // Just outside the hold window (target = A - 4 => capped = A - 1 == target + 3).
            assert!(ensure_send_outside_upgrade_edge(
                &pending_net,
                BlockHeight::from_u32(floor + 106),
                BlockHeight::from_u32(floor + 146),
            )
            .is_ok());
        }

        // Stale pending ignored; invalid chain/height/hex rejected.
        let stale = ChainUpgradeInfo::from(lightd_info(
            "regtest",
            u64::from(floor + 110),
            BranchId::Nu6_3,
            "NU7",
            u64::from(floor + 110),
        ));
        assert_eq!(
            parse_observation(regtest, &eligible, &stale).unwrap().claim,
            UpgradeClaim::None
        );
        let at_floor = ChainUpgradeInfo::from(lightd_info(
            "regtest",
            u64::from(floor),
            BranchId::Nu7,
            "",
            0,
        ));
        assert!(parse_observation(regtest, &eligible, &at_floor).is_err());
        let wrong_chain = ChainUpgradeInfo {
            chain_name: "main".to_string(),
            block_height: u64::from(floor + 10),
            ..Default::default()
        };
        assert!(parse_observation(regtest, &eligible, &wrong_chain).is_err());
        let zero_height = ChainUpgradeInfo {
            chain_name: "regtest".to_string(),
            block_height: 0,
            ..Default::default()
        };
        assert!(parse_observation(regtest, &eligible, &zero_height).is_err());
    }

    #[test]
    fn broadcast_guards_reject_stale_and_future_branches() {
        let regtest = network_for_coin(2);
        let pending_nu7 = RuntimeNetwork::with_upgrade_activation(
            regtest,
            NetworkUpgrade::Nu7,
            BlockHeight::from_u32(400),
        );

        // Strictly older branch (Nu6_3) rejected once tip reaches A - 1 (next block = A = Nu7).
        let old_tx = dummy_tx(BranchId::Nu6_3, 450);
        let err = ensure_tx_not_expired_or_obsolete(&pending_nu7, &old_tx, 399).unwrap_err();
        assert!(err.to_string().contains("obsolete"), "{err}");

        // Future branch (Nu7) rejected before activation (F-163 fresh-tip guard).
        let future_tx = dummy_tx(BranchId::Nu7, 450);
        let err = ensure_tx_not_expired_or_obsolete(&pending_nu7, &future_tx, 398).unwrap_err();
        assert!(err.to_string().contains("not yet active"), "{err}");
        // Accepted once next block is A (tip = 399 => next = 400).
        assert!(ensure_tx_not_expired_or_obsolete(&pending_nu7, &future_tx, 399).is_ok());

        // Current branch tx inside hold window before A is rejected.
        let err = ensure_tx_not_expired_or_obsolete(&pending_nu7, &old_tx, 396).unwrap_err();
        assert!(err.to_string().contains("network upgrade"), "{err}");
        // Outside hold window (tip = 395 => next = 396, capped = 399 >= 396 + 3) is accepted.
        assert!(ensure_tx_not_expired_or_obsolete(&pending_nu7, &old_tx, 395).is_ok());
    }

    #[tokio::test]
    async fn dormant_allowlist_uses_zero_extra_rpcs() {
        let mut server = MockServerHandle::start(lightd_info(
            "main",
            3_600_000,
            BranchId::Nu7,
            "",
            0,
        ))
        .await;
        let coin = Coin::new(Some(0)).set_lwd(0, server.url.clone()).unwrap();
        // When allowlist is empty, GetLightdInfo is never called.
        let resolved = resolve_send_network_with_allowlist(&coin, &mut server.client, &[])
            .await
            .unwrap();
        assert_eq!(resolved.tip_height, 3_600_000);
        assert_eq!(server.latest_calls.load(Ordering::SeqCst), 1);
        assert_eq!(server.info_calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn quorum_claims_agree_across_activation_boundary() {
        let active_at_500 = ParsedObservation {
            tip_height: 500,
            claim: UpgradeClaim::Active(NetworkUpgrade::Nu7),
        };
        let pending_at_499_for_500 = ParsedObservation {
            tip_height: 499,
            claim: UpgradeClaim::Pending {
                upgrade: NetworkUpgrade::Nu7,
                activation_height: 500,
            },
        };
        let pending_at_498_for_500 = ParsedObservation {
            tip_height: 498,
            claim: UpgradeClaim::Pending {
                upgrade: NetworkUpgrade::Nu7,
                activation_height: 500,
            },
        };
        let pending_at_499_for_502 = ParsedObservation {
            tip_height: 499,
            claim: UpgradeClaim::Pending {
                upgrade: NetworkUpgrade::Nu7,
                activation_height: 502,
            },
        };
        let pending_different_nu = ParsedObservation {
            tip_height: 499,
            claim: UpgradeClaim::Pending {
                upgrade: NetworkUpgrade::Nu6_3,
                activation_height: 500,
            },
        };

        // Active vs Pending{A}: agrees when A <= active_tip + 1.
        assert!(claims_agree(active_at_500, pending_at_499_for_500));
        assert!(claims_agree(active_at_500, pending_at_498_for_500));
        assert!(!claims_agree(active_at_500, pending_at_499_for_502));
        assert!(!claims_agree(active_at_500, pending_different_nu));

        // Pending{A} vs Active: agrees when A <= peer_active_tip + 1.
        assert!(claims_agree(pending_at_499_for_500, active_at_500));
        assert!(claims_agree(pending_at_498_for_500, active_at_500));
        assert!(!claims_agree(pending_at_499_for_502, active_at_500));
        assert!(!claims_agree(pending_different_nu, active_at_500));
    }

    #[tokio::test]
    async fn quorum_boundary_tolerance_in_both_directions() {
        let mut active_selected = MockServerHandle::start(lightd_info(
            "regtest",
            500,
            BranchId::Nu7,
            "",
            0,
        ))
        .await;
        let mut pending_selected = MockServerHandle::start(lightd_info(
            "regtest",
            499,
            BranchId::Nu6_3,
            "NU7",
            500,
        ))
        .await;
        let pending_peer = MockServerHandle::start(lightd_info(
            "regtest",
            499,
            BranchId::Nu6_3,
            "NU7",
            500,
        ))
        .await;
        let active_peer = MockServerHandle::start(lightd_info(
            "regtest",
            500,
            BranchId::Nu7,
            "",
            0,
        ))
        .await;
        let far_pending_peer = MockServerHandle::start(lightd_info(
            "regtest",
            499,
            BranchId::Nu6_3,
            "NU7",
            510,
        ))
        .await;

        let eligible = [NetworkUpgrade::Nu7];

        // Selected is Active(Nu7) at 500, peer is Pending{Nu7, 500} at 499 => agrees.
        let coin_active = Coin::new(Some(2))
            .set_lwd(0, active_selected.url.clone())
            .unwrap();
        let resolved = resolve_with_policy(
            &coin_active,
            &mut active_selected.client,
            &eligible,
            Some((
                EndpointTrust::ReviewedPublic(PublicOperator::Stardust),
                vec![vec![pending_peer.url.clone()]],
            )),
        )
        .await
        .unwrap();
        assert_eq!(
            BranchId::for_height(&resolved.network, BlockHeight::from_u32(501)),
            BranchId::Nu7
        );

        // Selected is Active(Nu7) at 500, peer is Pending{Nu7, 510} at 499 => rejected.
        assert!(resolve_with_policy(
            &coin_active,
            &mut active_selected.client,
            &eligible,
            Some((
                EndpointTrust::ReviewedPublic(PublicOperator::Stardust),
                vec![vec![far_pending_peer.url.clone()]],
            )),
        )
        .await
        .is_err());

        // Selected is Pending{Nu7, 500} at 499, peer is Active(Nu7) at 500 => agrees.
        let coin_pending = Coin::new(Some(2))
            .set_lwd(0, pending_selected.url.clone())
            .unwrap();
        let resolved = resolve_with_policy(
            &coin_pending,
            &mut pending_selected.client,
            &eligible,
            Some((
                EndpointTrust::ReviewedPublic(PublicOperator::Stardust),
                vec![vec![active_peer.url.clone()]],
            )),
        )
        .await
        .unwrap();
        assert_eq!(
            resolved.network.activation_height(NetworkUpgrade::Nu7),
            Some(BlockHeight::from_u32(500))
        );
    }

    #[tokio::test]
    async fn proxy_transport_with_empty_proxy_fails_closed_on_quorum_probe() {
        let server = MockServerHandle::start(lightd_info(
            "main",
            3_600_000,
            BranchId::Nu7,
            "",
            0,
        ))
        .await;
        for empty_proxy in ["", "   "] {
            let coin = Coin::new(Some(0))
                .set_transport(3)
                .unwrap()
                .set_proxy(empty_proxy.to_string())
                .unwrap();
            let err = coin
                .probe_lwd_upgrade_info(&server.url, std::time::Duration::from_secs(5))
                .await
                .unwrap_err();
            assert!(err.to_string().contains("proxy"), "{err}");
        }
        assert_eq!(server.info_calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn quorum_enforces_two_operators_fallback_and_pinned_skips_peers() {
        let tip = 500u32;
        let mut selected = MockServerHandle::start(lightd_info(
            "regtest",
            u64::from(tip),
            BranchId::Nu7,
            "",
            0,
        ))
        .await;
        let agreeing = MockServerHandle::start(lightd_info(
            "regtest",
            u64::from(tip + 2),
            BranchId::Nu7,
            "",
            0,
        ))
        .await;
        let disagreeing = MockServerHandle::start(lightd_info(
            "regtest",
            u64::from(tip),
            BranchId::Nu6_3,
            "",
            0,
        ))
        .await;
        let stale = MockServerHandle::start(lightd_info(
            "regtest",
            u64::from(tip - MAX_QUORUM_TIP_DRIFT_BLOCKS - 5),
            BranchId::Nu7,
            "",
            0,
        ))
        .await;

        let coin = Coin::new(Some(2)).set_lwd(0, selected.url.clone()).unwrap();
        let eligible = [NetworkUpgrade::Nu7];

        // 1. Pinned single server activates on cold boot with zero peer calls.
        let resolved = resolve_with_policy(
            &coin,
            &mut selected.client,
            &eligible,
            Some((
                EndpointTrust::PinnedSingleServer,
                vec![vec![disagreeing.url.clone()]],
            )),
        )
        .await
        .unwrap();
        assert_eq!(
            BranchId::for_height(&resolved.network, BlockHeight::from_u32(tip + 1)),
            BranchId::Nu7
        );
        assert_eq!(disagreeing.info_calls.load(Ordering::SeqCst), 0);

        // 2. Public 2-of-3 quorum passes when one other reviewed operator agrees.
        assert!(resolve_with_policy(
            &coin,
            &mut selected.client,
            &eligible,
            Some((
                EndpointTrust::ReviewedPublic(PublicOperator::Stardust),
                vec![vec![agreeing.url.clone()], vec![disagreeing.url.clone()]],
            )),
        )
        .await
        .is_ok());

        // 3. Single compromised public server without peer agreement is refused.
        assert!(resolve_with_policy(
            &coin,
            &mut selected.client,
            &eligible,
            Some((
                EndpointTrust::ReviewedPublic(PublicOperator::Stardust),
                vec![
                    vec![disagreeing.url.clone()],
                    vec![disagreeing.url.clone()],
                ],
            )),
        )
        .await
        .is_err());

        // 4. F-164: Stale or disagreeing first regional URL falls back to an agreeing
        // alternate endpoint for the same operator.
        assert!(resolve_with_policy(
            &coin,
            &mut selected.client,
            &eligible,
            Some((
                EndpointTrust::ReviewedPublic(PublicOperator::Stardust),
                vec![
                    vec![stale.url.clone(), agreeing.url.clone()],
                    vec![disagreeing.url.clone()],
                ],
            )),
        )
        .await
        .is_ok());
        assert!(resolve_with_policy(
            &coin,
            &mut selected.client,
            &eligible,
            Some((
                EndpointTrust::ReviewedPublic(PublicOperator::Stardust),
                vec![
                    vec![disagreeing.url.clone(), agreeing.url.clone()],
                    vec![disagreeing.url.clone()],
                ],
            )),
        )
        .await
        .is_ok());
    }

    #[test]
    fn mainnet_statelessly_activates_allowlisted_nu8_and_testnet_is_static() {
        assert_eq!(RPC_UPGRADE_ALLOWLIST, &[NetworkUpgrade::Nu8]);
        assert_eq!(u32::from(BranchId::Nu8), 0x42e1_3092);
        assert!(branch_precedes(BranchId::Nu7, BranchId::Nu8));
        assert!(!branch_precedes(BranchId::Nu8, BranchId::Nu7));

        // Testnet NU8 is statically scheduled at 4_726_000 (not unscheduled).
        assert_eq!(
            Network::Test.activation_height(NetworkUpgrade::Nu8),
            Some(BlockHeight::from_u32(4_726_000))
        );
        assert!(unscheduled_allowlist(Network::Test, RPC_UPGRADE_ALLOWLIST).is_empty());

        // ZSA regtest stays immune to NU8 RPC activation.
        assert!(unscheduled_allowlist(network_for_coin(3), RPC_UPGRADE_ALLOWLIST).is_empty());

        // Mainnet NU8 is unscheduled and eligible for stateless RPC activation.
        let eligible = unscheduled_allowlist(Network::Main, RPC_UPGRADE_ALLOWLIST);
        assert_eq!(eligible, vec![NetworkUpgrade::Nu8]);
        let nu7 = u32::from(Network::Main.activation_height(NetworkUpgrade::Nu7).unwrap());
        let nu8 = nu7 + 50_000;

        // Pending announcement ("NU8", "Nu-8", "nu_8") activates at upgradeHeight and caps expiry.
        for label in ["NU8", "Nu-8", "nu_8"] {
            let pending_info = ChainUpgradeInfo::from(lightd_info(
                "main",
                u64::from(nu8 - 100),
                BranchId::Nu7,
                label,
                u64::from(nu8),
            ));
            let pending = parse_observation(Network::Main, &eligible, &pending_info).unwrap();
            let pending_net = apply_claim(Network::Main, pending.claim).unwrap();
            assert_eq!(
                BranchId::for_height(&pending_net, BlockHeight::from_u32(nu8 - 1)),
                BranchId::Nu7
            );
            assert_eq!(
                BranchId::for_height(&pending_net, BlockHeight::from_u32(nu8)),
                BranchId::Nu8
            );
            assert_eq!(
                cap_expiry_at_branch_end(
                    &pending_net,
                    BlockHeight::from_u32(nu8 - 50),
                    BlockHeight::from_u32(nu8 + 70),
                ),
                BlockHeight::from_u32(nu8 - 1)
            );
        }

        // Cold boot after activation via consensusBranchId 42e13092.
        let active_info = ChainUpgradeInfo::from(lightd_info(
            "main",
            u64::from(nu8 + 10),
            BranchId::Nu8,
            "",
            0,
        ));
        let active = parse_observation(Network::Main, &eligible, &active_info).unwrap();
        let active_net = apply_claim(Network::Main, active.claim).unwrap();
        assert_eq!(
            BranchId::for_height(&active_net, BlockHeight::from_u32(nu8 + 11)),
            BranchId::Nu8
        );
    }
}
