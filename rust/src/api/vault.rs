#[cfg(feature = "flutter")]
use anyhow::{Context as _, Result};
#[cfg(feature = "flutter")]
use crate::{with_context, with_context_sync};

#[cfg(feature = "flutter")]
use flutter_rust_bridge::{frb, DartFnFuture};

#[cfg(feature = "flutter")]
use crate::vault::{DartVaultIO, Vault};

#[cfg(feature = "flutter")]
#[frb]
pub fn init_vault(
    append: impl Fn(Vec<u8>) -> DartFnFuture<Result<()>> + Send + Sync + 'static,
) -> Result<DartVault> {
    let io_handler = DartVaultIO::new(append);
    let vault = Vault::new(io_handler);
    Ok(DartVault(vault))
}

/// Drop the byte-identical duplicate entries of a vault log, keeping
/// first-seen order. The app merges a device's cloud part with its local
/// file through this on the first append of a session.
#[cfg(feature = "flutter")]
#[frb(sync)]
pub fn dedupe_vault_log(bytes: Vec<u8>) -> Vec<u8> {
    crate::vault::crypto::dedupe_log(&bytes)
}

#[cfg(feature = "flutter")]
#[frb(opaque)]
pub struct DartVault(Vault<DartVaultIO>);

#[cfg(feature = "flutter")]
#[frb]
impl DartVault {
    #[frb]
    pub async fn test(&self) {
        use crate::vault::VaultIO;
        self.0.io_handler.append(vec![1, 2, 3]).await.unwrap();
    }

    #[frb]
    pub async fn set_master_password(
        &self,
        old_password: Option<String>,
        new_password: String,
        old_bytes: Option<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        Vault::<DartVaultIO>::set_master_password(old_password, new_password, old_bytes).await.context("Cannot set the vault password")
    }

    #[frb]
    pub async fn register_device(
        &self,
        init_bytes: Vec<u8>,
        master_password: String,
        device_id_str: String,
        prf_output: Vec<u8>,
    ) -> Result<()> {
        with_context("Cannot register the device with the vault", async {
            let prf = <[u8; 32]>::try_from(prf_output)
                .map_err(|_| anyhow::anyhow!("Invalid PRF output length, expected 32 bytes"))?;
            self.0
                .register_device(init_bytes, master_password, device_id_str, prf)
                .await
        })
        .await
    }

    #[frb]
    pub async fn store_account(
        &self,
        timestamp: u32,
        name: String,
        seed: String,
        aindex: u32,
        use_internal: bool,
        birth_height: u32,
        pk: Vec<u8>,
    ) -> Result<()> {
        with_context("Cannot save the account in the vault", async {
            self.0
                .store_account(
                    timestamp,
                    name,
                    seed,
                    aindex,
                    use_internal,
                    birth_height,
                    pk,
                )
                .await
        })
        .await
    }

    #[frb]
    pub fn recover(
        &self,
        vault_bytes: Vec<u8>,
        master_password: String,
    ) -> Result<Vec<RestoredAccount>> {
        with_context_sync("Cannot recover the accounts from the vault", || {
            let accounts = crate::vault::crypto::recover(&vault_bytes, &master_password)?;
            Ok(accounts)
        })
    }

    #[frb]
    pub fn recover_with_prf(
        &self,
        vault_bytes: Vec<u8>,
        device_id_str: String,
        prf_output: Vec<u8>,
    ) -> Result<Vec<RestoredAccount>> {
        with_context_sync("Cannot recover the accounts from the vault", || {
            let prf = <[u8; 32]>::try_from(prf_output)
                .map_err(|_| anyhow::anyhow!("Invalid PRF output length, expected 32 bytes"))?;
            let accounts = crate::vault::crypto::recover_with_prf(&vault_bytes, &device_id_str, prf)?;
            Ok(accounts)
        })
    }
}

#[derive(Clone)]
pub struct RestoredAccount {
    pub timestamp: u32,
    pub name: String,
    pub seed: String,
    pub aindex: u32,
    pub use_internal: bool,
    pub birth_height: u32,
}
