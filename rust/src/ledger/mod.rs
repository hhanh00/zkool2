use anyhow::Result;
use sqlx::SqliteConnection;

use tonic::async_trait;

use crate::api::coin::Network;
use crate::api::pay::{PcztPackage, SigningEvent};
use crate::Sink;

pub mod error;
pub type LedgerError = error::Error;
pub type LedgerResult<T> = std::result::Result<T, LedgerError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HwKind {
    Software = 0,
    // 1 was the Zondax Ledger app, removed once the network stopped
    // accepting the v4 transactions it signs: stored accounts are converted
    // to view-only software accounts at startup (`create_schema`).
    Official = 2,
}

impl HwKind {
    pub fn from_hw(hw: u8) -> Self {
        match hw {
            2 => HwKind::Official,
            _ => HwKind::Software,
        }
    }

    pub fn is_ledger(self) -> bool {
        self != HwKind::Software
    }
}

pub mod mock;

cfg_if::cfg_if! {
    if #[cfg(feature="ledger")] {
        pub mod transport;
        pub mod official;
        pub mod official_sign;

        #[cfg(test)]
        mod tests;
        #[cfg(test)]
        mod voting_tests;
    }
}

#[async_trait]
pub trait LedgerApp: Send + Sync {
    fn kind(&self) -> HwKind;

    async fn get_ufvk(&self, _network: &Network, _aindex: u32) -> Result<String> {
        anyhow::bail!("not supported by this Ledger app")
    }
}

/// Concrete enum dispatch for hardware-wallet operations.
///
/// All address-import and signing operations funnel through a single
/// `LedgerHandle` value so adding a new wallet app only requires a new
/// variant here rather than separate dispatch points in `get_ledger` and
/// `sign_ledger_pczt`.
pub enum LedgerHandle {
    Stub(mock::StubLedger),
    #[cfg(feature = "ledger")]
    Official(official::OfficialApp),
}

impl LedgerHandle {
    pub fn from_hw(hw: u8) -> Self {
        match HwKind::from_hw(hw) {
            HwKind::Official => {
                cfg_if::cfg_if! {
                    if #[cfg(feature = "ledger")] {
                        Self::Official(official::OfficialApp {})
                    } else {
                        Self::Stub(mock::StubLedger::official())
                    }
                }
            }
            HwKind::Software => Self::Stub(mock::StubLedger::software()),
        }
    }

    pub fn kind(&self) -> HwKind {
        match self {
            Self::Stub(s) => s.kind(),
            #[cfg(feature = "ledger")]
            Self::Official(o) => o.kind(),
        }
    }

    pub async fn get_ufvk(&self, network: &Network, aindex: u32) -> Result<String> {
        match self {
            Self::Stub(s) => s.get_ufvk(network, aindex).await,
            #[cfg(feature = "ledger")]
            Self::Official(o) => o.get_ufvk(network, aindex).await,
        }
    }

    #[cfg_attr(not(feature = "ledger"), allow(unused_variables))]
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
        match self {
            Self::Stub(_) => anyhow::bail!("signing not supported: {}", self.kind().error_msg()),
            #[cfg(feature = "ledger")]
            Self::Official(o) => o.sign_pczt(network, sink, connection, account, package).await,
        }
    }
}

impl HwKind {
    fn error_msg(self) -> &'static str {
        match self {
            HwKind::Software => "account is not a hardware wallet",
            HwKind::Official => "this build has no Ledger support",
        }
    }
}
