use anyhow::Result;
#[cfg(feature = "flutter")]
use tokio::runtime::Runtime;
pub use tokio_util::sync::CancellationToken;

use crate::api::coin::Coin;
use crate::with_context;
#[cfg(feature = "flutter")]
use crate::frb_generated::StreamSink;
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

#[cfg(feature = "flutter")]
async fn run_mempool(
    mempool_sink: StreamSink<MempoolMsg>,
    cancel_token: CancellationToken,
    c: &Coin,
) -> Result<()> {
    let mut connection = c.get_connection().await?;
    let r = crate::mempool::run_mempool(
        mempool_sink,
        &c.network(),
        &mut connection,
        &mut c.client().await?,
        &c.url,
        cancel_token,
    )
    .await;
    match r {
        Ok(_) => {}
        Err(e) => {
            tracing::error!("Error running mempool: {:#}", e);
            return Err(e);
        }
    }
    Ok(())
}

#[cfg_attr(feature = "flutter", frb)]
#[derive(Clone, Debug)]
pub struct MempoolNote {
    pub account: u32,
    pub name: String,
    pub value: i64,
    pub pool: u8,
    pub scope: u8,
    pub diversifier: Option<Vec<u8>>,
    pub diversifier_index: Option<i64>,
    pub address: Option<String>,
    pub memo: Option<String>,
}

#[cfg_attr(feature = "flutter", frb)]
#[derive(Clone)]
pub struct MempoolAmount {
    pub account: u32,
    pub name: String,
    pub value: i64,
}

#[cfg_attr(feature = "flutter", frb)]
#[derive(Clone)]
pub struct MempoolTx {
    pub txid: String,
    pub amounts: Vec<MempoolAmount>,
    pub notes: Vec<MempoolNote>,
    pub size: u32,
}

#[cfg_attr(feature = "flutter", frb)]
#[derive(Clone)]
pub enum MempoolMsg {
    BlockHeight(u32),
    TxId(MempoolTx),
}

#[cfg_attr(feature = "flutter", frb(opaque))]
pub struct Mempool {
    #[cfg(feature = "flutter")]
    runtime: Runtime,
    cancel_token: Option<CancellationToken>,
}

impl Mempool {
    #[cfg_attr(feature = "flutter", frb(sync))]
    pub fn new() -> Self {
        Mempool {
            #[cfg(feature = "flutter")]
            runtime: tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("Failed to create tokio runtime"),
            cancel_token: None,
        }
    }

    #[cfg(feature = "flutter")]
    pub fn run(&mut self, mempool_sink: StreamSink<MempoolMsg>, c: &Coin) -> Result<()> {
        let ct = self.next_run();
        // Borrow the handle: taking `Coin` by value makes the bridge move and
        // dispose the caller's Dart handle, which is the app-wide one.
        let c = c.clone();
        self.runtime.spawn(async move {
            // Cancelled at any point: a run still connecting must not reach
            // the server after the transport changed (#1785).
            let run = run_mempool(mempool_sink, ct.clone(), &c);
            if let Some(Err(e)) = ct.run_until_cancelled(run).await {
                tracing::error!("Error running mempool: {:#}", e);
            }
        });
        Ok(())
    }

    pub fn cancel(&mut self) -> Result<()> {
        if let Some(token) = self.cancel_token.take() {
            token.cancel();
        }
        Ok(())
    }

    // The token of a new run, which ends the previous one: replaced without
    // being cancelled, that one kept its connection for ever (#1785).
    #[cfg(any(feature = "flutter", test))]
    fn next_run(&mut self) -> CancellationToken {
        if let Some(previous) = self.cancel_token.take() {
            previous.cancel();
        }
        let token = CancellationToken::new();
        self.cancel_token = Some(token.clone());
        token
    }
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn get_mempool_tx(tx_id: &str, c: &Coin) -> Result<Vec<u8>> {
    with_context("Cannot read the mempool transaction", async {
        let mut client = c.client().await?;
        let tx = crate::mempool::get_mempool_tx(&c.network(), &mut client, tx_id).await?;
        let mut tx_bytes = vec![];
        tx.write(&mut tx_bytes)?;

        Ok(tx_bytes)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_run_ends_the_previous_one() {
        let mut mempool = Mempool::new();
        let first = mempool.next_run();
        assert!(!first.is_cancelled());
        let second = mempool.next_run();
        assert!(first.is_cancelled());
        assert!(!second.is_cancelled());
        mempool.cancel().unwrap();
        assert!(second.is_cancelled());
    }
}
