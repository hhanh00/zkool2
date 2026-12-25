//! FRB API for the voting data of a wallet that does not open (#1795).

use std::path::Path;

use anyhow::{bail, Result};
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

use crate::api::coin::Coin;
use crate::voting::{sidecar::store_problem, store};
use crate::with_context;

/// Why the voting data of the wallet does not open.
#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VotingStoreProblem {
    /// Another program has it open. Nothing is wrong with it, and trying
    /// again later is enough.
    pub in_use: bool,
    pub message: String,
}

/// Opens the voting data of the wallet, and tells what is wrong if it does
/// not open. Nothing connects.
#[cfg_attr(feature = "flutter", frb)]
pub async fn voting_store_check(c: &Coin) -> Result<Option<VotingStoreProblem>> {
    with_context("Cannot check the voting data", async {
        Ok(store_problem(c).await?.map(|problem| VotingStoreProblem {
            in_use: problem.in_use,
            message: problem.message,
        }))
    })
    .await
}

/// Deletes the voting data of every account of the wallet, so that voting
/// starts over. Only data that does not open is deleted.
#[cfg_attr(feature = "flutter", frb)]
pub async fn voting_store_erase(c: &Coin) -> Result<()> {
    with_context("Cannot erase the voting data", async {
        match store_problem(c).await? {
            None => bail!("nothing is wrong with it"),
            Some(problem) if problem.in_use => bail!("another program has it open"),
            Some(_) => {}
        }
        let mut connection = c.get_connection().await?;
        store::erase(&mut connection, Path::new(&c.db_filepath)).await
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_voting_data_that_does_not_open_is_erased() {
        let dir = std::env::temp_dir().join(format!("zkool-erase-{:x}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let wallet = dir.join("wallet.db");
        let c = Coin::new(None)
            .open_database(wallet.to_string_lossy().into_owned(), None)
            .await
            .unwrap();
        assert_eq!(voting_store_check(&c).await.unwrap(), None);
        let path = store::store_path(&wallet);
        let good = std::fs::read(&path).unwrap();
        assert!(voting_store_erase(&c).await.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), good);

        std::fs::write(&path, vec![7; 8192]).unwrap();
        let problem = voting_store_check(&c).await.unwrap().unwrap();
        assert!(!problem.in_use, "{problem:?}");
        voting_store_erase(&c).await.unwrap();
        assert_eq!(voting_store_check(&c).await.unwrap(), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
