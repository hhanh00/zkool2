// Ledger Zcash app 2.x (LedgerHQ/app-zcash-legacy, CLA 0xE0), the last Zcash
// app for the original Nano S. It is the Bitcoin app (btchip) codebase and
// signs transparent inputs only.
//
// Signing uses the app's untrusted input path: HASH INPUT START with
// P2 = 0x05 and input flag 0x02 (prevout followed by the amount), the flow
// hw-app-btc uses for Zcash v5 transactions. It needs no previous
// transaction, so it avoids GET TRUSTED INPUT, whose 2.4.2 parser expects a
// 3-byte shielded counts packet after the outputs that older hosts do not
// send. The app hashes the input amounts into the ZIP-244 digest, so a wrong
// amount gives an invalid signature, and every signature is checked against
// the PCZT sighash before it is applied.

use std::collections::HashMap;
use std::io::Write as _;

use anyhow::{anyhow, Result};
use byteorder::{WriteBytesExt, BE, LE};
use pczt::roles::{signer::Signer, spend_finalizer::SpendFinalizer, updater::Updater};
use ripemd::{Digest as _, Ripemd160};
use sha2::Sha256;
use sqlx::{Row, SqliteConnection};
use tonic::async_trait;
use zcash_protocol::consensus::NetworkConstants as _;
use zcash_protocol::PoolType;
use zcash_transparent::address::TransparentAddress;
use zcash_transparent::keys::AccountPubKey;

use crate::{
    api::{
        coin::Network,
        pay::{PcztPackage, SigningEvent},
    },
    db::get_account_aindex,
    ledger::{
        transport::{connect_ledger, APDUCommand, Device},
        HwKind, LedgerApp, LedgerError,
    },
    Sink,
};

pub struct LegacyApp {}

const CLA: u8 = 0xE0;
const INS_GET_WALLET_PUBLIC_KEY: u8 = 0x40;
const INS_HASH_INPUT_START: u8 = 0x44;
const INS_HASH_SIGN: u8 = 0x48;
const INS_HASH_INPUT_FINALIZE_FULL: u8 = 0x4A;

const P1_FIRST: u8 = 0x00;
const P1_NEXT: u8 = 0x80;
// First pass of a v5 transaction (NEW_SEGWIT_SAPLING): shows the outputs.
const P2_NEW_SAPLING: u8 = 0x05;
// Per-input passes that reuse the first pass's digests.
const P2_CONTINUE: u8 = 0x80;
const P1_FINALIZE_MORE: u8 = 0x00;
const P1_FINALIZE_LAST: u8 = 0x80;
const INPUT_UNTRUSTED_AMOUNT: u8 = 0x02;

const SW_OK: u16 = 0x9000;
const SW_DENY: u16 = 0x6985;

const HARDENED: u32 = 0x8000_0000;
const SIGHASH_ALL: u8 = 0x01;
const TX_VERSION_V5: u32 = 0x8000_0005;
const VERSION_GROUP_V5: u32 = 0x26A7_270A;
const OUTPUT_CHUNK: usize = 50;

fn write_compact_size(data: &mut Vec<u8>, n: usize) -> Result<()> {
    if n < 253 {
        data.write_u8(n as u8)?;
    } else if n <= 0xFFFF {
        data.write_u8(0xFD)?;
        data.write_u16::<LE>(n as u16)?;
    } else {
        data.write_u8(0xFE)?;
        data.write_u32::<LE>(n as u32)?;
    }
    Ok(())
}

fn write_bip32_path(data: &mut Vec<u8>, path: &[u32]) -> Result<()> {
    data.write_u8(path.len() as u8)?;
    for component in path {
        data.write_u32::<BE>(*component)?;
    }
    Ok(())
}

async fn send<D: Device>(ledger: &D, ins: u8, p1: u8, p2: u8, data: Vec<u8>) -> Result<Vec<u8>> {
    let res = ledger
        .execute(APDUCommand {
            cla: CLA,
            ins,
            p1,
            p2,
            data,
        })
        .await?;
    if res.retcode == SW_DENY {
        anyhow::bail!("the transaction was refused on the Ledger device");
    }
    if res.retcode != SW_OK {
        return Err(LedgerError::Execute(res.retcode, ins).into());
    }
    Ok(res.data)
}

/// The app reports the pubkey uncompressed (65 bytes); zcash t-addresses use
/// the compressed form.
fn compress(pk: &[u8]) -> Result<[u8; 33]> {
    Ok(secp256k1::PublicKey::from_slice(pk)
        .map_err(|e| anyhow!("invalid pubkey from the device: {e}"))?
        .serialize())
}

/// GET WALLET PUBLIC KEY without on-screen display: (compressed pubkey, chain code).
async fn get_public_key<D: Device>(ledger: &D, path: &[u32]) -> Result<([u8; 33], [u8; 32])> {
    let mut data = vec![];
    write_bip32_path(&mut data, path)?;
    let res = send(ledger, INS_GET_WALLET_PUBLIC_KEY, 0x00, 0x00, data).await?;
    let pk_len = *res.first().ok_or_else(|| anyhow!("empty pubkey response"))? as usize;
    let pk = res
        .get(1..1 + pk_len)
        .ok_or_else(|| anyhow!("short pubkey response"))?;
    let address_len = *res
        .get(1 + pk_len)
        .ok_or_else(|| anyhow!("short pubkey response"))? as usize;
    let chain_code_at = 2 + pk_len + address_len;
    let chain_code: [u8; 32] = res
        .get(chain_code_at..chain_code_at + 32)
        .ok_or_else(|| anyhow!("short pubkey response"))?
        .try_into()
        .unwrap();
    Ok((compress(pk)?, chain_code))
}

/// Ask the OS which app is open (BOLOS GET_APP_AND_VERSION), so that a closed
/// app or the wrong app gives a clear error instead of a bare status word.
async fn check_app<D: Device>(ledger: &D) -> Result<()> {
    let res = ledger
        .execute(APDUCommand {
            cla: 0xB0,
            ins: 0x01,
            p1: 0,
            p2: 0,
            data: vec![],
        })
        .await?;
    let app = (res.retcode == SW_OK && res.data.first() == Some(&0x01))
        .then(|| {
            let name_len = *res.data.get(1)? as usize;
            let name = res.data.get(2..2 + name_len)?;
            let version_len = *res.data.get(2 + name_len)? as usize;
            let version = res.data.get(3 + name_len..3 + name_len + version_len)?;
            Some((
                String::from_utf8_lossy(name).to_string(),
                String::from_utf8_lossy(version).to_string(),
            ))
        })
        .flatten();
    match app {
        Some((name, version)) if name == "Zcash" && version.starts_with("2.") => Ok(()),
        Some((name, version)) if name == "Zcash" => anyhow::bail!(
            "this account is for the Zcash 2.x app (original Nano S); the device runs Zcash {version}"
        ),
        _ => anyhow::bail!("open the Zcash app on the Ledger"),
    }
}

fn account_path(coin_type: u32, aindex: u32) -> [u32; 3] {
    [44 | HARDENED, coin_type | HARDENED, aindex | HARDENED]
}

#[async_trait]
impl LedgerApp for LegacyApp {
    fn kind(&self) -> HwKind {
        HwKind::Legacy
    }

    async fn get_transparent_pubkey(
        &self,
        network: &Network,
        aindex: u32,
        scope: u32,
        dindex: u32,
    ) -> Result<(Vec<u8>, TransparentAddress)> {
        let ledger = connect_ledger().await?;
        let [purpose, coin, acct] = account_path(network.coin_type(), aindex);
        let (pk, _) = get_public_key(&ledger, &[purpose, coin, acct, scope, dindex]).await?;
        let pkh: [u8; 20] = Ripemd160::digest(Sha256::digest(pk)).into();
        Ok((pk.to_vec(), TransparentAddress::PublicKeyHash(pkh)))
    }

    async fn get_transparent_account_key(
        &self,
        network: &Network,
        aindex: u32,
    ) -> Result<AccountPubKey> {
        let ledger = connect_ledger().await?;
        check_app(&ledger).await?;
        let (pk, chain_code) =
            get_public_key(&ledger, &account_path(network.coin_type(), aindex)).await?;
        let mut buf = [0u8; 65];
        buf[..32].copy_from_slice(&chain_code);
        buf[32..].copy_from_slice(&pk);
        AccountPubKey::deserialize(&buf).map_err(|e| anyhow!("invalid account key from the device: {e:?}"))
    }
}

struct LegacyInput {
    /// prevout (txid, index), amount and the scriptPubKey length.
    head: Vec<u8>,
    /// scriptPubKey and sequence.
    tail: Vec<u8>,
    path: [u32; 5],
    pk: Vec<u8>,
}

async fn hash_input_start<D: Device>(
    ledger: &D,
    p2: u8,
    header: &[u8],
    inputs: &[&LegacyInput],
) -> Result<()> {
    let mut first = header.to_vec();
    write_compact_size(&mut first, inputs.len())?;
    send(ledger, INS_HASH_INPUT_START, P1_FIRST, p2, first).await?;
    for input in inputs {
        send(ledger, INS_HASH_INPUT_START, P1_NEXT, p2, input.head.clone()).await?;
        send(ledger, INS_HASH_INPUT_START, P1_NEXT, p2, input.tail.clone()).await?;
    }
    Ok(())
}

/// HASH SIGN. Lock time and expiry go big-endian. An empty path only records
/// them for the first pass and returns no signature.
async fn hash_sign<D: Device>(
    ledger: &D,
    path: &[u32],
    lock_time: u32,
    expiry_height: u32,
) -> Result<Vec<u8>> {
    let mut data = vec![];
    write_bip32_path(&mut data, path)?;
    data.write_u8(0x00)?; // no user validation code
    data.write_u32::<BE>(lock_time)?;
    data.write_u8(SIGHASH_ALL)?;
    data.write_u32::<BE>(expiry_height)?;
    send(ledger, INS_HASH_SIGN, 0x00, 0x00, data).await
}

fn parse_signature(res: &[u8]) -> Result<secp256k1::ecdsa::Signature> {
    let (sighash_type, der) = res
        .split_last()
        .ok_or_else(|| anyhow!("empty transparent signature response"))?;
    if *sighash_type != SIGHASH_ALL {
        anyhow::bail!("unexpected transparent sighash type {sighash_type:#x}");
    }
    // The app folds the y-parity into the LSB of the DER SEQUENCE tag.
    let mut der = der.to_vec();
    der[0] &= !0x01;
    let mut sig = secp256k1::ecdsa::Signature::from_der(&der)
        .map_err(|e| anyhow!("invalid DER transparent signature: {e} ({})", hex::encode(&der)))?;
    // The app does not always produce a low-S signature; consensus requires one.
    sig.normalize_s();
    Ok(sig)
}

pub async fn sign_transaction<D: Device + Sync, S>(
    network: &Network,
    connection: &mut SqliteConnection,
    account: u32,
    package: &PcztPackage,
    sink: Option<&S>,
    ledger: &D,
) -> Result<PcztPackage>
where
    S: Sink<SigningEvent> + Sync,
{
    use pczt::Pczt;

    let progress = |msg: String| async move {
        if let Some(sink) = sink {
            sink.send(SigningEvent::Progress(msg)).await;
        }
    };

    progress("Preparing transaction".to_string()).await;

    let pczt = Pczt::parse(&package.pczt)
        .map_err(|error| anyhow!("failed to parse PCZT: {error:?}"))?;
    crate::pay::sign::validate_package(package, &pczt)?;

    if [PoolType::SAPLING, PoolType::ORCHARD, PoolType::IRONWOOD]
        .into_iter()
        .any(|pool| pczt.has_data_in_pool(pool))
    {
        anyhow::bail!("the Zcash 2.x Ledger app can only send to transparent addresses");
    }
    if *pczt.global().tx_version() != 5 {
        anyhow::bail!("only v5 transactions are supported by the Zcash 2.x Ledger app");
    }

    check_app(ledger).await?;

    let coin_type = network.coin_type();
    let aindex = get_account_aindex(connection, account).await?;
    let pks: HashMap<String, Vec<u8>> = sqlx::query(
        "SELECT address, pk FROM transparent_address_accounts WHERE account = ?",
    )
    .bind(account)
    .map(|row: sqlx::sqlite::SqliteRow| (row.get::<String, _>(0), row.get::<Vec<u8>, _>(1)))
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .collect();

    let g = pczt.global();
    let lock_time = g.fallback_lock_time().unwrap_or(0);
    let expiry_height = *g.expiry_height();
    let mut header = vec![];
    header.write_u32::<LE>(TX_VERSION_V5)?;
    header.write_u32::<LE>(VERSION_GROUP_V5)?;
    // The app takes the consensus branch id from the host.
    header.write_u32::<LE>(*g.consensus_branch_id())?;

    let mut inputs = vec![];
    for input in pczt.transparent().inputs() {
        let script = input.script_pubkey();
        // The app's first pass assumes P2PKH scripts (ending in OP_CHECKSIG).
        if script.len() != 25 || script[..3] != [0x76, 0xA9, 0x14] || script[23..] != [0x88, 0xAC] {
            anyhow::bail!("the Zcash 2.x Ledger app can only spend P2PKH inputs");
        }
        let mut head = vec![INPUT_UNTRUSTED_AMOUNT];
        head.write_all(input.prevout_txid())?;
        head.write_u32::<LE>(*input.prevout_index())?;
        head.write_u64::<LE>(*input.value())?;
        write_compact_size(&mut head, script.len())?;
        let mut tail = script.to_vec();
        tail.write_u32::<LE>(input.sequence().unwrap_or(0xFFFF_FFFF))?;

        let proprietary = |key: &str| {
            input
                .proprietary()
                .get(key)
                .ok_or_else(|| anyhow!("transparent input has no {key}"))
        };
        let address = String::from_utf8(proprietary("address")?.clone())
            .map_err(|_| anyhow!("invalid transparent input address"))?;
        let pk = pks
            .get(&address)
            .ok_or_else(|| anyhow!("no pubkey for transparent input {address}"))?
            .clone();
        let le_u32 = |key: &str| -> Result<u32> {
            Ok(u32::from_le_bytes(
                proprietary(key)?
                    .clone()
                    .try_into()
                    .map_err(|_| anyhow!("invalid {key}"))?,
            ))
        };
        let [purpose, coin, acct] = account_path(coin_type, aindex);
        inputs.push(LegacyInput {
            head,
            tail,
            path: [purpose, coin, acct, le_u32("scope")?, le_u32("dindex")?],
            pk,
        });
    }

    let mut outputs = vec![];
    write_compact_size(&mut outputs, pczt.transparent().outputs().len())?;
    for output in pczt.transparent().outputs() {
        outputs.write_u64::<LE>(*output.value())?;
        write_compact_size(&mut outputs, output.script_pubkey().len())?;
        outputs.write_all(output.script_pubkey())?;
    }

    // First pass: every input, then the outputs, which the device shows for
    // review. Untrusted inputs make the app show a one-time warning first.
    progress("Confirm on your Ledger".to_string()).await;
    let all: Vec<&LegacyInput> = inputs.iter().collect();
    hash_input_start(ledger, P2_NEW_SAPLING, &header, &all).await?;
    let chunks: Vec<&[u8]> = outputs.chunks(OUTPUT_CHUNK).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let p1 = if i + 1 == chunks.len() {
            P1_FINALIZE_LAST
        } else {
            P1_FINALIZE_MORE
        };
        send(ledger, INS_HASH_INPUT_FINALIZE_FULL, p1, 0x00, chunk.to_vec()).await?;
    }
    hash_sign(ledger, &[], lock_time, expiry_height).await?;

    // Second pass: one input at a time, signed with its own key.
    let mut tsigs = Vec::with_capacity(inputs.len());
    for (index, input) in inputs.iter().enumerate() {
        progress(format!(
            "Signing transparent input {}/{}",
            index + 1,
            inputs.len()
        ))
        .await;
        hash_input_start(ledger, P2_CONTINUE, &header, &[input]).await?;
        let res = hash_sign(ledger, &input.path, lock_time, expiry_height).await?;
        tsigs.push(parse_signature(&res)?);
    }

    // Apply the signatures. The Signer checks each against the ZIP-244 sighash
    // of the PCZT and refuses one that does not verify.
    progress("Finalizing transaction".to_string()).await;
    let pczt = Updater::new(pczt)
        .update_transparent_with(|mut u| {
            for (i, input) in inputs.iter().enumerate() {
                u.update_input_with(i, |mut u| {
                    u.set_hash160_preimage(input.pk.clone());
                    Ok(())
                })?;
            }
            Ok(())
        })
        .map_err(|error| anyhow!("failed to update the transparent inputs: {error:?}"))?
        .finish();
    let mut signer = Signer::new(pczt).map_err(|error| anyhow!("signer: {error:?}"))?;
    for (index, sig) in tsigs.iter().enumerate() {
        signer
            .append_transparent_signature(index, *sig)
            .map_err(|error| anyhow!("transparent signature {index}: {error:?}"))?;
    }
    let pczt = SpendFinalizer::new(signer.finish())
        .finalize_spends()
        .map_err(|error| anyhow!("failed to finalize spends: {error:?}"))?;

    Ok(PcztPackage {
        pczt: pczt
            .serialize()
            .map_err(|error| anyhow!("failed to serialize PCZT: {error:?}"))?,
        ..package.clone()
    })
}

impl LegacyApp {
    pub async fn sign_pczt<S>(
        &self,
        network: Network,
        sink: &S,
        connection: &mut SqliteConnection,
        account: u32,
        package: PcztPackage,
    ) -> Result<PcztPackage>
    where
        S: Sink<SigningEvent> + Sync,
    {
        let ledger = connect_ledger().await?;
        sign_transaction(&network, connection, account, &package, Some(sink), &ledger).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signature_parity_bit_and_high_s_are_normalized() {
        // DER of (r = 1, s = n - 1) with the app's parity bit set on the tag.
        let mut der = hex::decode(
            "3126020101022100fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364140",
        )
        .unwrap();
        der.push(SIGHASH_ALL);
        let sig = parse_signature(&der).unwrap();
        assert_eq!(hex::encode(sig.serialize_der()), "3006020101020101");
    }

    #[test]
    fn a_non_sighash_all_response_is_refused() {
        assert!(parse_signature(&[0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01, 0x03]).is_err());
    }
}
