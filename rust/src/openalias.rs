use std::sync::OnceLock;

use anyhow::{anyhow, Context, Result};
use hickory_proto::error::ProtoErrorKind;
use hickory_resolver::{
    config::{ResolverConfig, ResolverOpts},
    error::{ResolveError, ResolveErrorKind},
    TokioAsyncResolver,
};
use tracing::{info, warn};
use zcash_address::{ConversionError, TryFromAddress, ZcashAddress};
use zcash_protocol::consensus::NetworkType;

use crate::pay::Recipient;

/// Outcome of DNSSEC validation for an OpenAlias DNS lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnssecStatus {
    /// DNSSEC signatures were present and validated successfully.
    Verified,
    /// The domain has no DNSSEC records (RRSIGs absent) — cannot verify.
    Unsigned,
    /// DNSSEC records exist but validation failed — possible tampering.
    Bogus,
}

// ---------------------------------------------------------------------------
// OA1 record parser (replaces openalias crate)
// ---------------------------------------------------------------------------

/// Minimal parsed OA1 record – only the fields zkool uses.
struct Oa1Record {
    cryptocurrency: String,
    address: String,
    tx_description: Option<String>,
}

impl From<Oa1Record> for Recipient {
    fn from(addr: Oa1Record) -> Self {
        Self {
            address: addr.address,
            user_memo: addr.tx_description,
            ..Default::default()
        }
    }
}

/// Split an OA1 record body on `;` while respecting double-quoted sections
/// (semicolons inside quotes are not separators).
fn split_oa1_pairs(body: &str) -> Vec<&str> {
    let mut pairs = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    let bytes = body.as_bytes();

    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'"' => in_quotes = !in_quotes,
            b';' if !in_quotes => {
                // Trim leading only: a trailing space before `;` may be the
                // second char of a `\ ` escape and belongs to the value.
                let pair = body[start..i].trim_start();
                if !pair.is_empty() {
                    pairs.push(pair);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    let last = body[start..].trim_start();
    if !last.is_empty() {
        pairs.push(last);
    }
    pairs
}

/// Parse a single `key=value` pair from an OA1 record.
///
/// Handles double-quoted values (quotes stripped) and backslash-escaped
/// spaces in unquoted values.
fn parse_oa1_pair(pair: &str) -> Option<(String, String)> {
    let (key, val) = pair.split_once('=')?;
    let key = key.trim().to_string();

    let trimmed = val.trim();
    let val = if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        // Quoted value: strip quotes, decode escaped spaces inside.
        trimmed[1..trimmed.len() - 1].replace("\\ ", " ")
    } else {
        // Unquoted value: decode `\ ` escapes on the raw value.
        unescape_oa1_value(val)
    };

    Some((key, val))
}

/// Decode `\ ` escapes in an unquoted OA1 value.
///
/// Mirrors the openalias-rs grammar (`"\\ "* ... "\\ "*`): unescaped
/// leading/trailing spaces are dropped, but spaces encoded by a trailing
/// `\ ` run survive (e.g. `foo\ ` → `foo `).
fn unescape_oa1_value(raw: &str) -> String {
    let raw = raw.trim_start();
    let mut tail = String::new();
    let mut end = raw.len();
    while raw[..end].ends_with("\\ ") {
        end -= 2;
        tail.push(' ');
    }
    format!("{}{}", raw[..end].trim_end().replace("\\ ", " "), tail)
}

/// Parse an OA1 TXT record string into an [`Oa1Record`].
///
/// Format: `oa1:<crypto> key1=val1; key2="val2"; ...`
fn parse_oa1(input: &str) -> Option<Oa1Record> {
    let input = input.trim();

    // Strip "oa1:" prefix
    let after_prefix = input.strip_prefix("oa1:")?;

    // Extract crypto name (lowercase letters before the first space)
    let (crypto, rest) = after_prefix.split_once(' ')?;
    let crypto = crypto.trim();
    if crypto.is_empty() || !crypto.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }

    let mut address: Option<String> = None;
    let mut tx_description: Option<String> = None;

    for raw_pair in split_oa1_pairs(rest) {
        let (key, val) = parse_oa1_pair(raw_pair)?;
        match key.as_str() {
            "recipient_address" => address = Some(val),
            "tx_description" => tx_description = Some(val),
            // All other keys (recipient_name, tx_amount, tx_payment_id,
            // address_signature, checksum, and custom keys) are ignored as
            // they are not used by zkool.
            _ => {}
        }
    }

    Some(Oa1Record {
        cryptocurrency: crypto.to_string(),
        address: address?,
        tx_description,
    })
}

/// Convert an OpenAlias to an FQDN per the
/// [OpenAlias spec](https://openalias.org#implement):
///
/// 1. Replace `@` with `.` (email-style addressing).
/// 2. Require at least one `.` in the result.
/// 3. Append a trailing dot if absent (FQDN).
fn alias_to_fqdn(alias: &str) -> Option<String> {
    let mut alias = alias.replace('@', ".");
    if alias.contains('.') {
        if !alias.ends_with('.') {
            alias.push('.');
        }
        Some(alias)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Marker type for network validation via `convert_if_network`.
// All `TryFromAddress` methods use the default (return `Unsupported`),
// because we only care whether the network check passes; the receiver
// kinds are left to the planner (see `try_validate_zcash_address`).
// ---------------------------------------------------------------------------

struct NetCheck;

impl TryFromAddress for NetCheck {
    type Error = ();
}

/// Build a `TokioAsyncResolver` from system config (with fallback to Google DNS),
/// optionally enabling DNSSEC validation.
fn build_dns_resolver(secure: bool) -> TokioAsyncResolver {
    let mut opts = ResolverOpts::default();
    if secure {
        opts.validate = true;
        opts.edns0 = true;
    }

    match hickory_resolver::system_conf::read_system_conf() {
        Ok((config, _)) => {
            info!("DNS resolver created from system config (DNSSEC: {secure})");
            TokioAsyncResolver::tokio(config, opts)
        }
        Err(e) => {
            info!(
                "Failed to read system DNS config ({e}); \
                 falling back to Google public DNS (DNSSEC: {secure})"
            );
            TokioAsyncResolver::tokio(ResolverConfig::google(), opts)
        }
    }
}

/// Cached async DNS resolver WITHOUT DNSSEC validation (works for all domains).
fn resolver_insecure() -> &'static TokioAsyncResolver {
    static RESOLVER_INSECURE: OnceLock<TokioAsyncResolver> = OnceLock::new();
    RESOLVER_INSECURE.get_or_init(|| build_dns_resolver(false))
}

/// Cached async DNS resolver WITH DNSSEC validation.
/// Only returns successfully for domains with valid DNSSEC signatures.
fn resolver_secure() -> &'static TokioAsyncResolver {
    static RESOLVER_SECURE: OnceLock<TokioAsyncResolver> = OnceLock::new();
    RESOLVER_SECURE.get_or_init(|| build_dns_resolver(true))
}

/// Check whether a `ResolveError` was caused by the domain lacking DNSSEC
/// records (as opposed to having broken/unverifiable DNSSEC records).
fn is_unsigned_error(err: &ResolveError) -> bool {
    match err.kind() {
        ResolveErrorKind::Proto(proto_err) => {
            matches!(proto_err.kind(), ProtoErrorKind::RrsigsNotPresent { .. })
        }
        _ => false,
    }
}

/// Perform a DNS TXT lookup, trying DNSSEC validation first.
///
/// Returns the lookup result and a [`DnssecStatus`] indicating whether the
/// response was DNSSEC-verified, unsigned, or bogus.
async fn lookup_txt_with_dnssec(
    fqdn: &str,
    alias: &str,
) -> Result<(hickory_resolver::lookup::TxtLookup, DnssecStatus)> {
    match resolver_secure().txt_lookup(fqdn).await {
        Ok(response) => {
            info!("DNSSEC-validated OpenAlias resolution for {alias}");
            Ok((response, DnssecStatus::Verified))
        }
        Err(e) => {
            let status = if is_unsigned_error(&e) {
                warn!(
                    "Domain for OpenAlias {alias} is not DNSSEC-signed; \
                     falling back to insecure DNS resolution"
                );
                DnssecStatus::Unsigned
            } else {
                warn!(
                    "DNSSEC validation failed for OpenAlias {alias}: {e}. \
                     Falling back to insecure DNS resolution — \
                     the response may have been tampered with"
                );
                DnssecStatus::Bogus
            };
            let response = resolver_insecure()
                .txt_lookup(fqdn)
                .await
                .with_context(|| format!("DNS lookup failed for OpenAlias: {alias}"))?;
            Ok((response, status))
        }
    }
}

/// Perform async DNS TXT lookup and parse OA1 records into [`Oa1Record`]s.
/// Returns the parsed records along with the DNSSEC validation status.
async fn lookup_oa1_records(alias: &str) -> Result<(Vec<Oa1Record>, DnssecStatus)> {
    let fqdn = alias_to_fqdn(alias).ok_or_else(|| anyhow!("Invalid OpenAlias name: {alias}"))?;
    info!("Resolving OpenAlias: {alias} → {fqdn}");

    let (response, status) = lookup_txt_with_dnssec(&fqdn, alias).await?;

    let records: Vec<String> = response
        .iter()
        .flat_map(|txt| txt.iter())
        .filter(|s| s.starts_with(b"oa1:"))
        .map(|s| String::from_utf8_lossy(s).to_string())
        .collect();
    info!(
        "OpenAlias DNS returned {} OA1 record(s) for {alias}: {records:?}",
        records.len()
    );

    let mut addrs = Vec::new();
    for r in &records {
        match parse_oa1(r) {
            Some(addr) => addrs.push(addr),
            None => info!("OpenAlias failed to parse OA1 record for {alias}: {r}"),
        }
    }
    info!("OpenAlias parsed {} address(es) for {alias}", addrs.len());

    Ok((addrs, status))
}

/// Resolve an OpenAlias name and return all found cryptocurrency addresses
/// as [`Recipient`]s, along with the DNSSEC validation status.
///
/// Performs async DNS TXT lookup and parses OA1 records.
pub async fn resolve(alias: &str) -> Result<(Vec<Recipient>, DnssecStatus)> {
    let (addrs, status) = lookup_oa1_records(alias).await?;
    let recipients: Vec<Recipient> = addrs.into_iter().map(Into::into).collect();
    info!(
        "OpenAlias {alias} resolved to {} total recipient(s)",
        recipients.len()
    );
    Ok((recipients, status))
}

/// Resolve an OpenAlias name and return only Zcash addresses as [`Recipient`]s,
/// along with the DNSSEC validation status.
/// Filters by the `cryptocurrency` field being "zcash" (case-insensitive).
pub async fn resolve_zcash(alias: &str) -> Result<(Vec<Recipient>, DnssecStatus)> {
    let (addrs, status) = lookup_oa1_records(alias).await?;
    let zcash: Vec<_> = addrs
        .into_iter()
        .filter(|a| a.cryptocurrency.eq_ignore_ascii_case("zcash"))
        .map(Into::into)
        .collect();
    if zcash.is_empty() {
        info!("No Zcash address found in OpenAlias result for {alias}");
        Err(anyhow!("No Zcash address found for OpenAlias: {alias}"))
    } else {
        info!(
            "OpenAlias resolved {alias} to {} Zcash recipient(s): {:?}",
            zcash.len(),
            zcash
        );
        Ok((zcash, status))
    }
}

/// Try to validate that an address string is a syntactically valid Zcash
/// address for the given network type.
///
/// Uses `ZcashAddress::try_from_encoded` for structural validation and
/// `convert_if_network` for the network check, and refuses Sprout, which
/// has not been able to receive funds since Canopy and has no receiver in
/// the planner, and an address with nothing but a post-quantum receiver,
/// which zkool cannot pay yet. Every other kind passes: the planner judges
/// the receivers it can pay (#1542).
/// Returns `Ok(())` if the address is valid for the given network, or an
/// error with details.
pub fn try_validate_zcash_address(address: &str, net: NetworkType) -> Result<()> {
    let addr = ZcashAddress::try_from_encoded(address)
        .map_err(|e| anyhow!("Invalid Zcash address: {e}"))?;
    let is_sprout = addr.is_sprout();

    if let Err(ConversionError::IncorrectNetwork { expected, actual }) =
        addr.convert_if_network::<NetCheck>(net)
    {
        return Err(anyhow!(
            "Address {address} is for {actual:?} but we expected {expected:?}"
        ));
    }
    if is_sprout {
        return Err(anyhow!(
            "Address {address} is a Sprout address, which cannot receive funds"
        ));
    }
    if is_post_quantum_only(address, net) {
        return Err(crate::pay::error::Error::PostQuantumAddress.into());
    }
    Ok(())
}

/// Whether `address` is a unified address for `net` whose only receiver is a
/// post-quantum one (ZIP 273).
pub fn is_post_quantum_only(address: &str, net: NetworkType) -> bool {
    use zcash_address::unified::{Address, Container, Encoding, Receiver};
    let Ok((address_net, _revision, ua)) = Address::decode(address) else {
        return false;
    };
    let items = ua.items();
    address_net == net
        && items.iter().any(|r| matches!(r, Receiver::PqP2sh(_)))
        && !items.iter().any(|r| {
            matches!(
                r,
                Receiver::Orchard(_)
                    | Receiver::Sapling(_)
                    | Receiver::P2pkh(_)
                    | Receiver::P2sh(_)
            )
        })
}

/// Validate that an address string is a syntactically valid Zcash address
/// for the given network type (convenience wrapper returning bool).
pub fn validate_zcash_address(address: &str, net: NetworkType) -> bool {
    try_validate_zcash_address(address, net).is_ok()
}

/// Resolve an OpenAlias name and return validated Zcash [`Recipient`]s for the
/// given network, along with the DNSSEC validation status.
/// Filters by cryptocurrency field AND validates the address
/// string against the network type.
pub async fn resolve_zcash_for_network(
    alias: &str,
    net: NetworkType,
) -> Result<(Vec<Recipient>, DnssecStatus)> {
    let (zcash_addrs, status) = resolve_zcash(alias).await?;
    let total = zcash_addrs.len();
    let valid: Vec<_> = zcash_addrs
        .into_iter()
        .filter(|a| validate_zcash_address(&a.address, net))
        .collect();
    if valid.is_empty() {
        info!(
            "No {net:?} Zcash address found for {alias} \
             ({total} zcash addresses found but none valid for this network)",
        );
        Err(anyhow!(
            "No valid Zcash {net:?} address found for OpenAlias: {alias}"
        ))
    } else {
        info!("OpenAlias {alias} → {valid:?} valid {net:?} recipient(s)");
        Ok((valid, status))
    }
}

/// Get the raw OpenAlias TXT record strings for an alias (without parsing),
/// along with the DNSSEC validation status.
pub async fn resolve_raw(alias: &str) -> Result<(Vec<String>, DnssecStatus)> {
    let fqdn = alias_to_fqdn(alias).ok_or_else(|| anyhow!("Invalid OpenAlias name: {alias}"))?;

    let (response, status) = lookup_txt_with_dnssec(&fqdn, alias).await?;

    Ok((
        response
            .iter()
            .flat_map(|txt| txt.iter())
            .filter(|s| s.starts_with(b"oa1:"))
            .map(|s| String::from_utf8_lossy(s).to_string())
            .collect(),
        status,
    ))
}

/// Validate an OpenAlias name format.
/// Returns `Some(FQDN)` if valid, `None` if invalid.
/// No DNS lookup is performed.
pub fn validate_alias(alias: &str) -> Option<String> {
    alias_to_fqdn(alias).map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alias_to_fqdn_valid() {
        assert!(validate_alias("donate@example.org").is_some());
    }

    #[test]
    fn test_alias_to_fqdn_bare_domain() {
        assert!(validate_alias("nabijaczleweli.xyz").is_some());
    }

    #[test]
    fn test_alias_to_fqdn_spaces_invalid() {
        assert!(validate_alias("not an alias").is_none());
    }

    #[test]
    fn test_validate_zcash_address_garbage() {
        assert!(!validate_zcash_address(
            "not-a-zcash-address",
            NetworkType::Main
        ));
        assert!(!validate_zcash_address(
            "not-a-zcash-address",
            NetworkType::Test
        ));
        assert!(!validate_zcash_address(
            "not-a-zcash-address",
            NetworkType::Regtest
        ));
    }

    /// A base58check address with the given version bytes and payload.
    fn b58(version: [u8; 2], payload: &[u8]) -> String {
        let mut bytes = version.to_vec();
        bytes.extend_from_slice(payload);
        bs58::encode(bytes).with_check().into_string()
    }

    const MAIN_SAPLING: &str =
        "zs1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqpq6d8g";
    const MAIN_UNIFIED: &str =
        "u1qpatys4zruk99pg59gcscrt7y6akvl9vrhcfyhm9yxvxz7h87q6n8cgrzzpe9zru68uq39uhmlpp5uefxu0su5uqyqfe5zp3tycn0ecl";

    #[test]
    fn a_sprout_address_is_refused_with_its_own_message() {
        let sprout = b58([0x16, 0x9a], &[0u8; 64]);
        let err = try_validate_zcash_address(&sprout, NetworkType::Main).unwrap_err();
        assert!(err.to_string().contains("Sprout"), "{err}");
        assert!(!validate_zcash_address(&sprout, NetworkType::Main));
    }

    #[test]
    fn a_wrong_network_address_keeps_the_network_message() {
        let err = try_validate_zcash_address(MAIN_SAPLING, NetworkType::Test).unwrap_err();
        assert!(err.to_string().contains("expected Test"), "{err}");
        // A Sprout address on the wrong network is reported for its network first.
        let sprout = b58([0x16, 0x9a], &[0u8; 64]);
        let err = try_validate_zcash_address(&sprout, NetworkType::Test).unwrap_err();
        assert!(err.to_string().contains("expected Test"), "{err}");
    }

    /// A mainnet address with a post-quantum receiver, and an Orchard one
    /// when `orchard` is given.
    fn pq_address(orchard: Option<orchard::Address>) -> String {
        use zcash_address::unified::{PqP2shReceiver, PqScheme};
        let pq = PqP2shReceiver::from_parts(PqScheme::BONSAI, [7; 32]);
        zcash_keys::address::UnifiedAddress::from_pq_p2sh_receiver(orchard, pq, None, None)
            .encode(&zcash_protocol::consensus::Network::MainNetwork)
    }

    #[test]
    fn a_post_quantum_only_address_is_refused_with_its_own_message() {
        let address = pq_address(None);
        let err = try_validate_zcash_address(&address, NetworkType::Main).unwrap_err();
        assert!(err.to_string().contains("post-quantum"), "{err}");
        assert!(is_post_quantum_only(&address, NetworkType::Main));
        // On the wrong network it is reported for its network.
        let err = try_validate_zcash_address(&address, NetworkType::Test).unwrap_err();
        assert!(err.to_string().contains("expected Test"), "{err}");
        assert!(!is_post_quantum_only(&address, NetworkType::Test));
    }

    #[test]
    fn a_post_quantum_address_with_orchard_passes() {
        let sk = orchard::keys::SpendingKey::from_bytes([7; 32]).unwrap();
        let orchard = orchard::keys::FullViewingKey::from(&sk)
            .address_at(0u32, orchard::keys::Scope::External);
        let address = pq_address(Some(orchard));
        try_validate_zcash_address(&address, NetworkType::Main).unwrap();
        assert!(!is_post_quantum_only(&address, NetworkType::Main));
    }

    #[test]
    fn supported_mainnet_forms_pass() {
        let p2pkh = b58([0x1c, 0xb8], &[0u8; 20]);
        for address in [p2pkh.as_str(), MAIN_SAPLING, MAIN_UNIFIED] {
            try_validate_zcash_address(address, NetworkType::Main)
                .unwrap_or_else(|e| panic!("{address}: {e}"));
        }
    }

    #[test]
    fn test_parse_oa1_simple() {
        let record = "oa1:btc recipient_address=1MoSyGZp3SKpoiXPXfZDFK7cDUFCVtEDeS;";
        let parsed = parse_oa1(record).unwrap();
        assert_eq!(parsed.cryptocurrency, "btc");
        assert_eq!(parsed.address, "1MoSyGZp3SKpoiXPXfZDFK7cDUFCVtEDeS");
        assert_eq!(parsed.tx_description, None);
    }

    #[test]
    fn test_parse_oa1_with_quoted_semicolon() {
        let record = "oa1:btc recipient_address=1addr; recipient_name=\"nabijaczleweli; FOSS\";";
        let parsed = parse_oa1(record).unwrap();
        assert_eq!(parsed.cryptocurrency, "btc");
        assert_eq!(parsed.address, "1addr");
    }

    #[test]
    fn test_parse_oa1_escaped_space() {
        let record = "oa1:btc recipient_address=1addr; tx_description=hello\\ world;";
        let parsed = parse_oa1(record).unwrap();
        assert_eq!(parsed.tx_description, Some("hello world".to_string()));
    }

    #[test]
    fn test_parse_oa1_full() {
        let record = "oa1:btc recipient_address=1MoSyGZp3SKpoiXPXfZDFK7cDUFCVtEDeS; recipient_name=\"nabijaczleweli; FOSS development\"; tx_description=Donation for nabijaczleweli:\\ ; tx_amount=0.1;checksum=D851342C; kaschism=yass;";
        let parsed = parse_oa1(record).unwrap();
        assert_eq!(parsed.cryptocurrency, "btc");
        assert_eq!(parsed.address, "1MoSyGZp3SKpoiXPXfZDFK7cDUFCVtEDeS");
        assert_eq!(
            parsed.tx_description,
            Some("Donation for nabijaczleweli: ".to_string())
        );
    }

    #[test]
    fn test_parse_oa1_not_oa1() {
        assert!(parse_oa1("v=spf1 include:_spf.example.com ~all").is_none());
        assert!(parse_oa1("not an oa1 record").is_none());
    }

    #[test]
    fn test_dnssec_status_variants() {
        // Verify the enum values are distinct
        assert_ne!(DnssecStatus::Verified, DnssecStatus::Unsigned);
        assert_ne!(DnssecStatus::Verified, DnssecStatus::Bogus);
        assert_ne!(DnssecStatus::Unsigned, DnssecStatus::Bogus);

        // Verify Copy/Clone
        let s = DnssecStatus::Verified;
        let _ = s; // Copy
        let _ = s.clone();
    }

    #[test]
    fn test_build_dns_resolver_smoke() {
        // Smoke test: verify the resolvers can be built without panicking
        let _ = build_dns_resolver(true);
        let _ = build_dns_resolver(false);

        // Verify the cached singletons return the same pointer
        let secure = resolver_secure();
        let insecure = resolver_insecure();
        assert!(std::ptr::eq(
            secure as *const _,
            resolver_secure() as *const _,
        ));
        assert!(std::ptr::eq(
            insecure as *const _,
            resolver_insecure() as *const _,
        ));
    }
}
