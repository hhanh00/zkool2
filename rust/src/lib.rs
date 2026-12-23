use anyhow::Error;
use lwd::compact_tx_streamer_client::CompactTxStreamerClient;
use tokio_stream::wrappers::ReceiverStream;
use zcash_primitives::transaction::Transaction;

use crate::{lwd::CompactBlock, net::LwdServer};
#[cfg(feature = "flutter")]
use frb_generated::StreamSink;

pub mod account;
#[cfg(target_os = "android")]
mod android;
pub mod api;
pub mod bip38;
pub mod budget;
pub mod contacts;
pub mod db;
pub mod details;
#[cfg(feature = "flutter")]
mod frb_generated;
pub mod frost;
#[cfg(feature = "graphql")]
pub mod graphql;
pub mod io;
pub mod key;
pub mod key_tree;
pub mod keys;
pub mod ledger;
pub mod lwd;
pub mod market;
pub mod memo;
pub mod mempool;
pub mod migrate;
pub mod near_intents;
pub mod net;
pub mod openalias;
pub mod pay;
pub mod plugin;
pub mod recover;
pub mod sync;
pub mod transparent_keys;
pub mod vault;
pub mod voting;
pub mod warp;

pub type Hash32 = [u8; 32];
pub type GRPCClient =
    CompactTxStreamerClient<crate::net::idle::IdleTimeout<tonic::transport::Channel>>;
pub type Client = Box<
    dyn LwdServer<
        CompactBlockStream = ReceiverStream<anyhow::Result<CompactBlock>>,
        TransactionStream = ReceiverStream<anyhow::Result<(u32, Transaction, usize)>>,
    >,
>;

#[macro_export]
macro_rules! tiu {
    ($x: expr) => {
        $x.try_into().unwrap()
    };
}

pub trait IntoAnyhow<T> {
    fn anyhow(self) -> Result<T, anyhow::Error>;
}

impl<T, E> IntoAnyhow<T> for Result<T, E>
where
    E: std::error::Error + Send + Sync + 'static,
{
    fn anyhow(self) -> Result<T, anyhow::Error> {
        self.map_err(anyhow::Error::new)
    }
}

/// Run an API function's body and put `what` in front of its error: the
/// first link of the context chain the app shows ("Cannot prepare the
/// payment: Not enough spendable funds: ..."). The body is a block, so every
/// `?` in it gets the context, not only its last call.
pub(crate) async fn with_context<T, C>(
    what: C,
    body: impl std::future::Future<Output = anyhow::Result<T>>,
) -> anyhow::Result<T>
where
    C: std::fmt::Display + Send + Sync + 'static,
{
    anyhow::Context::context(body.await, what)
}

/// [`with_context`] for a synchronous body.
pub(crate) fn with_context_sync<T, C>(what: C, body: impl FnOnce() -> anyhow::Result<T>) -> anyhow::Result<T>
where
    C: std::fmt::Display + Send + Sync + 'static,
{
    anyhow::Context::context(body(), what)
}

pub trait Sink<V>: Clone {
    fn send(&self, value: V) -> impl std::future::Future<Output = ()> + Send;
    fn send_error(&self, e: Error) -> impl std::future::Future<Output = ()> + Send;
}

#[cfg(feature = "flutter")]
impl<T: Clone + frb_generated::SseEncode + Send + Sync> Sink<T> for StreamSink<T> {
    async fn send(&self, value: T) {
        let _ = self.add(value);
    }

    async fn send_error(&self, error: Error) {
        let _ = self.add_error(error);
    }
}

impl<T: Send + Sync + std::fmt::Debug> Sink<T> for () {
    async fn send(&self, _value: T) {}
    async fn send_error(&self, _error: Error) {}
}

/// A channel sender: what the sync driver carries a sync's progress in. A
/// receiver already dropped loses the values, like `()`.
impl<T: Send + Sync> Sink<T> for tokio::sync::mpsc::Sender<T> {
    async fn send(&self, value: T) {
        let _ = tokio::sync::mpsc::Sender::send(self, value).await;
    }

    async fn send_error(&self, error: Error) {
        tracing::error!("Error: {error}");
    }
}
