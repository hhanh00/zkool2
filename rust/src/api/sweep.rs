#[cfg(feature = "flutter")]
use crate::with_context;
use anyhow::Result;
use tokio_util::sync::CancellationToken;

#[cfg(feature = "flutter")]
use crate::frb_generated::StreamSink;
#[cfg(feature = "flutter")]
use crate::{
    api::coin::Coin,
    net::transparent_pir::CHECK_ATTEMPTS,
    sync::{transparent_sweep, PrivateLookupFailed},
};
#[cfg(feature = "flutter")]
use std::sync::Arc;
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

/// What a scan reports.
#[derive(Clone, Debug)]
pub enum ScanEvent {
    /// The address being tried.
    Address { address: String },
    /// The addresses are being looked up privately. Sent again with each
    /// attempt at a block check that failed, from the second on, and with the
    /// first once one worked.
    PrivateLookup { attempt: u32, attempts: u32 },
    /// The scan stopped because the addresses could not be looked up
    /// privately, and nothing was asked publicly: the user is to say what to
    /// do. What it had found is kept. The last event.
    PrivateLookupFailed {
        reason: String,
    },
}

#[cfg_attr(feature = "flutter", frb(opaque))]
pub struct TransparentScanner {
    pub(crate) cancellation_token: CancellationToken,
}

impl TransparentScanner {
    pub fn new() -> Result<Self> {
        Ok(Self {
            cancellation_token: CancellationToken::new(),
        })
    }

    /// Runs the scan to its end, or to a cancel, and returns its result:
    /// a failure reaches the Dart side as the stream's error, and the
    /// stream closes when the scan ends (#1502). Takes `&self` so that
    /// `cancel` is not locked out while the scan runs. `public_lookup` is
    /// the user's agreement to look the addresses up publicly in this scan.
    #[cfg(feature = "flutter")]
    pub async fn run(
        &self,
        events: StreamSink<ScanEvent>,
        end_height: u32,
        gap_limit: u32,
        account: u32,
        public_lookup: bool,
        c: &Coin,
    ) -> Result<()> {
        with_context("Cannot scan the transparent addresses", async {
            let mut connection = c.get_connection().await?;
            let mut client = c.client().await?;
            let (addresses, lookups) = (events.clone(), events.clone());
            let result = transparent_sweep(
                c,
                &mut connection,
                &mut client,
                account,
                end_height,
                gap_limit,
                public_lookup,
                move |address| {
                    let _ = addresses.add(ScanEvent::Address { address });
                },
                Arc::new(move |attempt| {
                    let _ = lookups.add(ScanEvent::PrivateLookup { attempt, attempts: CHECK_ATTEMPTS });
                }),
                self.cancellation_token.clone(),
            )
            .await;
            match result {
                Ok(_) => Ok(()),
                Err(e) => match e.downcast_ref::<PrivateLookupFailed>() {
                    Some(failed) => {
                        let _ = events.add(ScanEvent::PrivateLookupFailed {
                            reason: failed.reason.clone(),
                        });
                        Ok(())
                    }
                    None => Err(e),
                },
            }
        })
        .await
    }

    pub fn cancel(&self) -> Result<()> {
        self.cancellation_token.cancel();
        Ok(())
    }
}
