use tonic::async_trait;

use crate::ledger::{HwKind, LedgerApp};

/// Placeholder device for accounts that cannot perform device operations:
/// software accounts and builds without the `ledger` feature.
pub struct StubLedger {
    kind: HwKind,
}

impl StubLedger {
    pub fn software() -> Self {
        Self {
            kind: HwKind::Software,
        }
    }

    pub fn official() -> Self {
        Self {
            kind: HwKind::Official,
        }
    }
}

#[async_trait]
impl LedgerApp for StubLedger {
    fn kind(&self) -> HwKind {
        self.kind
    }
}
