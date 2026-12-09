#![allow(unused_variables)]

//! Zebra JSON-RPC connector.
//!
//! Handles Sapling, Orchard, and Ironwood (NU6.3) bundle decoding.

use std::{
    io::Read,
    pin::Pin,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use httparse::Status;
use reqwest::Url;
use rustls::{pki_types::ServerName, ClientConfig, RootCertStore};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio_rustls::TlsConnector;
use webpki_roots::TLS_SERVER_ROOTS;
use zcash_primitives::transaction::OrchardBundle;
use zcash_primitives::{block::BlockHeader, transaction::Transaction};

use byteorder::{ReadBytesExt, LE};
use tokio_stream::wrappers::ReceiverStream;
use tonic::async_trait;
use zcash_protocol::consensus::{BlockHeight, BranchId};

const COMPACT_NOTE_SIZE: usize = 52;
/// How long to wait for a connection to a Zebra node to open.
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
/// How long a call waits for the node to send more of its answer.
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// A whole call over Tor or Nym, which bypasses reqwest: circuit, request
/// and the full answer.
const SLOW_CALL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

use crate::{
    api::coin::Network,
    lwd::*,
    net::{ChainUpgradeInfo, LwdServer},
    IntoAnyhow,
};

#[derive(Clone)]
pub struct ZebraClient {
    url: String,
    client: reqwest::Client,
    transport: u8,

    ssl: bool,
    host: String,
    port: u16,
    path: String,
    tls_config: Arc<ClientConfig>,
}

impl ZebraClient {
    pub fn new(network: &Network, url: &str, transport: u8, proxy: &str) -> Result<Self> {
        // Direct/proxy Zebra JSON-RPC uses reqwest; the proxy applies only
        // when the Proxy transport (3) is selected.
        // reqwest natively supports socks5/socks5h/http/https proxy URLs.
        let proxy = crate::net::http::proxy_url(transport, proxy);
        // A node that stops answering fails the call instead of hanging it
        // (#1654). `read_timeout` restarts at each read, so a large block
        // that keeps arriving is not cut off.
        let mut builder = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT);
        if !proxy.is_empty() {
            builder = builder.proxy(reqwest::Proxy::all(proxy).anyhow()?);
        }
        let client = builder.build().anyhow()?;

        let url = Url::parse(url).anyhow()?;
        let host = url.host_str().ok_or(anyhow::anyhow!("No host in URL"))?;
        let port = url
            .port_or_known_default()
            .ok_or(anyhow::anyhow!("No known port"))?;
        let path = url.path();
        let scheme = url.scheme();
        let ssl = match scheme {
            "http" => false,
            "https" => true,
            _ => anyhow::bail!("Unsupported URL scheme"),
        };
        // host: &str, port: u16, uri: &str
        let root_cert_store = RootCertStore::from_iter(TLS_SERVER_ROOTS.iter().cloned());

        let tls_config = ClientConfig::builder()
            .with_root_certificates(root_cert_store)
            .with_no_client_auth(); // We don't need client certificates for standard web browsing

        Ok(Self {
            url: url.to_string(),
            client,
            transport,
            ssl,
            host: host.to_string(),
            port,
            path: path.to_string(),
            tls_config: Arc::new(tls_config),
        })
    }
}

/// `call` over Tor or Nym, failed after [`SLOW_CALL_TIMEOUT`] (#1654).
async fn bounded<T>(call: impl std::future::Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(SLOW_CALL_TIMEOUT, call)
        .await
        .map_err(|_| anyhow::anyhow!("no answer from the node in {SLOW_CALL_TIMEOUT:?}"))?
}

trait AsyncRW: AsyncRead + AsyncWrite {}
impl<T: AsyncRead + AsyncWrite + Send> AsyncRW for T {}

macro_rules! jsonrpc {
    ($client: ident, $method: literal, $params: tt, $ret: ty) => {
        {
            let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
            let req = json!({
                "id": id.to_string(),
                "jsonrpc": "1.0",
                "method": $method,
                "params": $params,
            });
            $client.jsonrpc_impl::<$ret>(req).await
        }
    };
}

impl ZebraClient {
    pub async fn jsonrpc_impl<R>(&self, req: Value) -> Result<R>
    where
        R: for<'de> Deserialize<'de>,
    {
        let rep = match self.transport {
            // Tor and Nym hand a raw stream to post_stream; Direct and
            // Proxy keep the reqwest path.
            1 => {
                bounded(async {
                    let tor_client = crate::api::coin::get_tor_client().await.lock().await;
                    let stream = tor_client.connect((self.host.clone(), self.port)).await?;
                    drop(tor_client);
                    self.post_stream(Box::pin(stream), req).await
                })
                .await?
            }
            #[cfg(feature = "nym")]
            2 => {
                bounded(async {
                    let stream = crate::net::nym::nym_connect(&self.host, self.port).await?;
                    self.post_stream(Box::pin(stream), req).await
                })
                .await?
            }
            #[cfg(not(feature = "nym"))]
            2 => anyhow::bail!("Nym transport is not enabled in this build"),
            _ => {
                let body: Value = self
                    .client
                    .post(&self.url)
                    .json(&req)
                    .send()
                    .await?
                    .error_for_status()?
                    .json::<Value>()
                    .await?;
                if let Some(error) = body.pointer("/error") {
                    if !error.is_null() {
                        let msg = error
                            .pointer("/message")
                            .and_then(|m| m.as_str())
                            .unwrap_or("unknown error");
                        anyhow::bail!("JSON RPC error: {}", msg);
                    }
                }
                body
            }
        };
        let result = rep
            .pointer("/result")
            .ok_or_else(|| anyhow::anyhow!("Missing result field in JSON-RPC response: {rep}"))?;
        let res: R = serde_json::from_value(result.clone())?;
        Ok(res)
    }

    async fn post_stream(
        &self,
        stream: Pin<Box<dyn AsyncRW + Send>>,
        req: Value,
    ) -> Result<Value> {
        let mut stream: Pin<Box<dyn AsyncRW + Send>> = if self.ssl {
            let connector = TlsConnector::from(self.tls_config.clone());
            let server_name: ServerName = self.host.clone().try_into().anyhow()?;
            let tls_stream = connector
                .connect(server_name, stream)
                .await
                .context("TLS handshake failed over transport stream")?;
            Box::pin(tls_stream)
        } else {
            stream
        };

        let request_json = req.to_string();

        stream
            .write_all(format!("POST /{} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{request_json}",
            self.path, self.host).as_bytes())
            .await?;

        stream.flush().await?;

        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await?;

        let mut headers = [httparse::EMPTY_HEADER; 64];
        let mut rep = httparse::Response::new(&mut headers);
        let Status::Complete(offset) = rep.parse(&buf)? else {
            anyhow::bail!("Invalid HTTP response")
        };
        let body = String::from_utf8_lossy(&buf[offset..]);

        let body: Value = serde_json::from_str(&body)?;
        // Return the full body so caller can check /error and extract /result uniformly
        Ok(body)
    }
}

#[async_trait]
impl LwdServer for ZebraClient {
    async fn latest_height(&mut self) -> Result<u32> {
        let block_count = jsonrpc!(self, "getblockcount", [], u32)?;
        Ok(block_count as u32)
    }

    async fn block(&mut self, network: &Network, height: u32) -> Result<CompactBlock> {
        let block_hex = jsonrpc!(self, "getblock", [height.to_string(), 0], String)?;
        let block_bytes = hex::decode(block_hex)
            .map_err(|e| anyhow::anyhow!("Failed to decode block hex: {}", e))?;
        let branch_id = BranchId::for_height(network, BlockHeight::from_u32(height));
        let cb = parse_block(branch_id, height, &block_bytes)?;
        Ok(cb)
    }

    async fn post_transaction(&mut self, height: u32, tx: &[u8]) -> Result<String> {
        let tx_hex = hex::encode(tx);
        let rep = jsonrpc!(self, "sendrawtransaction", [tx_hex], String)?;
        Ok(rep)
    }

    async fn transaction(&mut self, network: &Network, txid: &[u8]) -> Result<(u32, Transaction)> {
        let mut txid = txid.to_vec();
        txid.reverse();
        let tx_hex = hex::encode(txid);
        let rep = jsonrpc!(self, "getrawtransaction", [tx_hex, 1], Value)?;
        let data = rep["hex"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid response from node: No hex field"))?
            .to_string();
        let height = rep["height"]
            .as_u64()
            .ok_or_else(|| anyhow::anyhow!("Invalid response from node: No height field"))?;
        let branch_id = BranchId::for_height(network, BlockHeight::from_u32(height as u32));
        let tx = Transaction::read(&mut hex::decode(data)?.as_slice(), branch_id)?;
        Ok((height as u32, tx))
    }

    type CompactBlockStream = ReceiverStream<Result<CompactBlock>>;
    async fn block_range(
        &mut self,
        network: &Network,
        start: u32,
        end: u32,
    ) -> Result<Self::CompactBlockStream> {
        let (tx, rx) = tokio::sync::mpsc::channel::<Result<CompactBlock>>(10);
        let mut client = self.clone();
        let network = *network;
        tokio::spawn(async move {
            // A failed block fetch is the stream's last item, so the
            // consumer does not take the range for complete (#1474).
            for height in start..=end {
                match client.block(&network, height).await {
                    Ok(cb) => {
                        if tx.send(Ok(cb)).await.is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e)).await;
                        break;
                    }
                }
            }
        });
        Ok(ReceiverStream::new(rx))
    }

    type TransactionStream = ReceiverStream<Result<(u32, Transaction, usize)>>;
    async fn taddress_txs(
        &mut self,
        network: &Network,
        taddress: &str,
        start: u32,
        end: u32,
    ) -> Result<Self::TransactionStream> {
        let req = json!({
            "addresses": [taddress],
            "start": start,
            "end": end
        });
        let rep = jsonrpc!(self, "getaddresstxids", [req], Value)?;
        let txids = rep
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("Invalid response from node: No result field"))?;
        let txids = txids
            .iter()
            .map(|txid| {
                let txid_str = txid
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("Invalid txid in response"))?
                    .to_string();
                Ok::<_, anyhow::Error>(txid_str)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut client = self.clone();
        let network = *network;
        let (txs, rx) = tokio::sync::mpsc::channel::<Result<(u32, Transaction, usize)>>(10);
        tokio::spawn(async move {
            let forward = async {
                for txid in txids.iter() {
                    let mut txid_hex = hex::decode(txid)
                        .map_err(|e| anyhow::anyhow!("Invalid txid hex from node: {}", e))?;
                    txid_hex.reverse();
                    // The consumer dropped the stream (#1481): stop fetching.
                    let (height, tx) = tokio::select! {
                        _ = txs.closed() => break,
                        fetched = client.transaction(&network, &txid_hex) => fetched?,
                    };
                    if txs.send(Ok((height, tx, 0))).await.is_err() {
                        break;
                    }
                }
                Ok::<_, anyhow::Error>(())
            };
            if let Err(e) = forward.await {
                let _ = txs.send(Err(e)).await;
            }
        });

        Ok(ReceiverStream::new(rx))
    }

    async fn mempool_stream(&mut self, network: &Network) -> Result<Self::TransactionStream> {
        let (_, rx) = tokio::sync::mpsc::channel::<Result<(u32, Transaction, usize)>>(10);
        Ok(ReceiverStream::new(rx))
    }

    async fn tree_state(&mut self, height: u32) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
        let res = jsonrpc!(self, "z_gettreestate", [height.to_string()], Value)?;
        let sapling_tree = res["sapling"]["commitments"]["finalState"]
            .as_str()
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Invalid response from node: No sapling commitments final state field"
                )
            })?
            .to_string();
        let orchard_tree = res["orchard"]["commitments"]["finalState"]
            .as_str()
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Invalid response from node: No orchard commitments final state field"
                )
            })?
            .to_string();
        let ironwood_tree = res["ironwood"]["commitments"]["finalState"]
            .as_str()
            .unwrap_or("")
            .to_string();
        Ok((
            hex::decode(sapling_tree)?,
            hex::decode(orchard_tree)?,
            hex::decode(&ironwood_tree).unwrap_or_default(),
        ))
    }

    async fn chain_upgrade_info(&mut self) -> Result<Option<ChainUpgradeInfo>> {
        let info = jsonrpc!(self, "getblockchaininfo", [], Value)?;
        Ok(Some(parse_blockchain_info_upgrade(&info)?))
    }
}

/// Extract [`ChainUpgradeInfo`] from a Zebra/zcashd `getblockchaininfo` JSON result.
pub(crate) fn parse_blockchain_info_upgrade(info: &Value) -> Result<ChainUpgradeInfo> {
    let chain_name = info["chain"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("getblockchaininfo missing chain field"))?
        .to_string();
    let block_height = info["blocks"]
        .as_u64()
        .ok_or_else(|| anyhow::anyhow!("getblockchaininfo missing blocks field"))?;
    let consensus_branch_id = info["consensus"]["chaintip"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    // Pick the earliest pending upgrade strictly above the current tip.
    let mut pending: Option<(u64, String)> = None;
    if let Some(upgrades) = info["upgrades"].as_object() {
        for entry in upgrades.values() {
            let is_pending = entry["status"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("pending"));
            if !is_pending {
                continue;
            }
            let Some(height) = entry["activationheight"].as_u64() else {
                continue;
            };
            let Some(name) = entry["name"].as_str().filter(|s| !s.trim().is_empty()) else {
                continue;
            };
            if height > block_height && pending.as_ref().is_none_or(|(best, _)| height < *best) {
                pending = Some((height, name.to_string()));
            }
        }
    }
    let (upgrade_height, upgrade_name) = pending.unwrap_or((0, String::new()));

    Ok(ChainUpgradeInfo {
        chain_name,
        block_height,
        consensus_branch_id,
        upgrade_name,
        upgrade_height,
    })
}

pub fn parse_block(
    branch_id: BranchId,
    height: u32,
    mut block_bytes: &[u8],
) -> Result<CompactBlock> {
    let bh = BlockHeader::read(&mut block_bytes)
        .map_err(|e| anyhow::anyhow!("Failed to parse block header: {}", e))?;
    let tx_count = read_compact_u32(&mut block_bytes)?;
    let mut vtx = vec![];
    for ivtx in 0..tx_count {
        let tx = Transaction::read(&mut block_bytes, branch_id)?;
        let txid = tx.txid().as_ref().to_vec();
        let tx_data = tx.into_data();
        // Skip fully transparent transactions
        if tx_data.sapling_bundle().is_none()
            && tx_data.orchard_bundle().is_none()
            && tx_data.ironwood_bundle().is_none()
        {
            continue;
        }
        let mut spends = vec![];
        let mut outputs = vec![];
        if let Some(sapling_bundle) = tx_data.sapling_bundle() {
            for spend in sapling_bundle.shielded_spends().iter() {
                spends.push(CompactSaplingSpend {
                    nf: spend.nullifier().0.to_vec(),
                });
            }
            for output in sapling_bundle.shielded_outputs().iter() {
                outputs.push(CompactSaplingOutput {
                    cmu: output.cmu().to_bytes().to_vec(),
                    epk: output.ephemeral_key().0.to_vec(),
                    ciphertext: output.enc_ciphertext().as_ref()[..COMPACT_NOTE_SIZE].to_vec(),
                });
            }
        }
        macro_rules! push_actions {
            ($bundle:expr, $actions:expr) => {{
                let bundle = $bundle;
                for action in bundle.actions().iter() {
                    let ciphertext = action.encrypted_note().enc_ciphertext.as_ref()
                        [..COMPACT_NOTE_SIZE]
                        .to_vec();
                    $actions.push(CompactOrchardAction {
                        nullifier: action.nullifier().to_bytes().to_vec(),
                        cmx: action.cmx().to_bytes().to_vec(),
                        ephemeral_key: action.encrypted_note().epk_bytes.to_vec(),
                        ciphertext,
                    });
                }
            }};
        }
        let mut actions = vec![];
        if let Some(orchard_bundle) = tx_data.orchard_bundle() {
            match orchard_bundle {
                OrchardBundle::OrchardVanilla(b) => push_actions!(b, actions),
                OrchardBundle::OrchardZSA(_b) => {
                    // TODO: ZSA compact action extraction
                }
            }
        }
        let mut ironwood_actions = vec![];
        if let Some(ironwood_bundle) = tx_data.ironwood_bundle() {
            push_actions!(ironwood_bundle, ironwood_actions);
        }

        // Extract ZSA issuance data from the issue bundle.
        let mut issuances = vec![];
        if let Some(ref issue_bundle) = tx_data.issue_bundle() {
            let ik = issue_bundle.ik().encode(); // 33 bytes: algorithm_byte + x-only pubkey
            for action in issue_bundle.actions().iter() {
                let issued_amount: u64 = action.notes().iter().map(|n| n.value().inner()).sum();
                let notes: Vec<CompactIssueNote> = action
                    .notes()
                    .iter()
                    .map(|note| CompactIssueNote {
                        recipient: note.recipient().to_raw_address_bytes().to_vec(),
                        value: note.value().inner(),
                        rho: note.rho().to_bytes().to_vec(),
                        rseed: note.rseed().as_bytes().to_vec(),
                    })
                    .collect();
                issuances.push(CompactIssuance {
                    asset_desc_hash: action.asset_desc_hash().to_vec(),
                    finalize: action.is_finalized(),
                    ik: ik.clone(),
                    issued_amount,
                    notes,
                });
            }
        }

        vtx.push(CompactTx {
            index: ivtx as u64,
            hash: txid,
            spends,
            outputs,
            actions,
            ironwood_actions,
            issuances,
            ..Default::default()
        });
    }

    Ok(CompactBlock {
        height: height as u64,
        hash: bh.hash().0.to_vec(),
        prev_hash: bh.prev_block.0.to_vec(),
        time: bh.time,
        vtx,
        ..Default::default()
    })
}

pub fn read_compact_u32<R: Read>(mut reader: R) -> Result<u32> {
    let tpe = reader
        .read_u8()
        .map_err(|e| anyhow::anyhow!("Failed to read compact u32 type: {}", e))?;
    if tpe < 0xFD {
        return Ok(tpe as u32);
    }
    if tpe == 0xFD {
        return Ok(reader
            .read_u16::<LE>()
            .map_err(|e| anyhow::anyhow!("Failed to read compact u16: {}", e))?
            as u32);
    }
    if tpe == 0xFE {
        return reader
            .read_u32::<LE>()
            .map_err(|e| anyhow::anyhow!("Failed to read compact u32: {}", e));
    }
    anyhow::bail!("Invalid compact u32 type: {tpe}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_blockchain_info_picks_earliest_pending_upgrade() {
        let raw = json!({
            "chain": "main",
            "blocks": 3_600_000,
            "consensus": {
                "chaintip": "77190ad9",
                "nextblock": "77190ad9"
            },
            "upgrades": {
                "77190ad9": {
                    "name": "NU7",
                    "activationheight": 3_543_405,
                    "status": "active"
                },
                "99999999": {
                    "name": "NU9",
                    "activationheight": 3_900_000,
                    "status": "pending"
                },
                "42e13092": {
                    "name": "NU8",
                    "activationheight": 3_700_000,
                    "status": "pending"
                }
            }
        });
        let info = parse_blockchain_info_upgrade(&raw).unwrap();
        assert_eq!(info.chain_name, "main");
        assert_eq!(info.block_height, 3_600_000);
        assert_eq!(info.consensus_branch_id, "77190ad9");
        assert_eq!(info.upgrade_name, "NU8");
        assert_eq!(info.upgrade_height, 3_700_000);
    }

    #[test]
    fn parse_blockchain_info_handles_no_pending_upgrades() {
        let raw = json!({
            "chain": "test",
            "blocks": 4_726_100,
            "consensus": {
                "chaintip": "42e13092"
            },
            "upgrades": {
                "42e13092": {
                    "name": "NU8",
                    "activationheight": 4_726_000,
                    "status": "active"
                }
            }
        });
        let info = parse_blockchain_info_upgrade(&raw).unwrap();
        assert_eq!(info.chain_name, "test");
        assert_eq!(info.block_height, 4_726_100);
        assert_eq!(info.consensus_branch_id, "42e13092");
        assert!(info.upgrade_name.is_empty());
        assert_eq!(info.upgrade_height, 0);
    }
}
