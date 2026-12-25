//! Async adapter over the voting crate's blocking sidecar API.
//!
//! `zcash_voting` is synchronous and owns its own rusqlite sidecar database,
//! on an encrypted connection from [`super::store`]. Every call therefore runs on a blocking thread:
//! the crate's HTTP transport drives its own Tokio runtime internally, and
//! `Runtime::block_on` panics inside an async task but is fine on a
//! `spawn_blocking` thread.
//!
//! zkool never lends the crate a `WalletDb`. It supplies its own notes,
//! keys and Merkle witnesses, so only the caller-supplied half of the crate's
//! API is used here.

use std::{path::PathBuf, sync::Arc};

use anyhow::{Context as _, Result};
use zcash_voting::delegate::{ensure_round_context, DelegationLwdInputs};
use zcash_voting::prelude::{
    bundle_notes_for_index_for_round, BundlePolicy, Decision, DelegationKeys, DraftVote, Network,
    NoteInfo, PreparedDelegationBundle, VotingDb, VotingError, WitnessData,
};

use super::store;
use crate::api::coin::Coin;

/// One wallet's handle on the voting sidecar database.
///
/// `VotingDb` is `Send + Sync` (its connection sits behind a mutex), so the
/// handle is cheap to clone and safe to move onto blocking threads. The crate
/// keeps one connection per sidecar path, so cloning this does not open a
/// second connection.
#[derive(Clone)]
pub struct VotingSidecar {
    db: Arc<VotingDb>,
}

/// Why the voting store of a wallet does not open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreProblem {
    /// Another program holds it: nothing is wrong with the store.
    pub in_use: bool,
    pub message: String,
}

/// Opens the voting store of `c`'s wallet to see that it can be, and tells
/// what is wrong if not.
pub async fn store_problem(c: &Coin) -> Result<Option<StoreProblem>> {
    // The handle is dropped at once, so the id it is scoped to is not used.
    let Err(error) = VotingSidecar::open(c, "check".to_string()).await else {
        return Ok(None);
    };
    let in_use = error
        .downcast_ref::<VotingError>()
        .is_some_and(|e| matches!(e, VotingError::DbBusy { .. }));
    Ok(Some(StoreProblem {
        in_use,
        message: format!("{error:#}"),
    }))
}

impl VotingSidecar {
    /// A shareable handle on the sidecar connection for assemblers that need
    /// the database by value (the round driver's executor, for instance).
    pub fn db(&self) -> Arc<VotingDb> {
        Arc::clone(&self.db)
    }

    #[cfg(test)]
    pub(super) fn from_db_for_test(db: VotingDb) -> Self {
        Self { db: Arc::new(db) }
    }

    /// Opens the voting store of `c`'s wallet and binds it to `wallet_id`,
    /// creating the store on first use.
    ///
    /// The open and the crate's migrations touch the filesystem, so this
    /// runs off the async executor like every other call here.
    pub async fn open(c: &Coin, wallet_id: String) -> Result<Self> {
        let wallet = PathBuf::from(&c.db_filepath);
        let path = store::store_path(&wallet);
        let context = format!("Cannot open the voting data in {}", path.display());
        let mut connection = c.get_connection().await?;
        let key = store::store_key(&mut connection, &wallet)
            .await
            .with_context(|| context.clone())?;
        drop(connection);
        let db = tokio::task::spawn_blocking(move || {
            // The crate names a store by its canonical path, which needs
            // the folder.
            let _ = std::fs::create_dir_all(store::store_dir(&wallet));
            VotingDb::open_sidecar_with(&path, &wallet_id, || {
                store::open_connection(&wallet, &key)
            })
        })
        .await?
        .context(context)?;
        Ok(Self { db })
    }

    /// Runs one blocking voting-crate call on a blocking thread.
    ///
    /// This is the only way this module touches the crate: the closure takes
    /// the database by reference, so callers cannot accidentally hold the
    /// handle across an await point while the connection mutex is locked.
    pub async fn run<T, F>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&VotingDb) -> Result<T, VotingError> + Send + 'static,
        T: Send + 'static,
    {
        let db = Arc::clone(&self.db);
        Ok(tokio::task::spawn_blocking(move || f(&db)).await??)
    }

    /// Stores Merkle inclusion witnesses zkool computed from its own note
    /// commitment tree.
    ///
    /// This replaces the crate's `ensure_witnesses`/`note_witnesses` helpers,
    /// which read the wallet through `zcash_client_sqlite`. The crate still
    /// validates each witness against the stored round params, so a witness
    /// built against the wrong anchor is rejected here rather than at proof
    /// time.
    pub async fn store_witnesses(
        &self,
        round_id: String,
        bundle_index: u32,
        witnesses: Vec<WitnessData>,
    ) -> Result<()> {
        self.run(move |db| db.store_witnesses(&round_id, bundle_index, &witnesses))
            .await
    }

    /// Atomically persists proposal decisions before execution begins.
    /// Entries contain the proposal id, decision, and declared option count.
    pub async fn save_ballot(
        &self,
        round_id: String,
        network: Network,
        intents: Vec<(u32, Decision, u32)>,
    ) -> Result<()> {
        self.run(move |db| db.set_ballot_intents(&round_id, network, &intents))
            .await
    }

    /// Converts persisted ballot decisions into vote drafts for the later
    /// submission workflow. Skipped proposals are omitted; commitment fields
    /// are filled by the bundle preparation step.
    pub async fn submit_vote(
        &self,
        round_id: String,
        proposals: Vec<(u32, u32)>,
    ) -> Result<Vec<DraftVote>> {
        self.run(move |db| {
            let decisions = db.ballot_intents(&round_id)?;
            let mut drafts = Vec::new();
            for (proposal_id, num_options) in proposals {
                let Some((_, decision)) = decisions.iter().find(|(id, _)| *id == proposal_id)
                else {
                    continue;
                };
                if let Decision::Choice(choice) = decision {
                    drafts.push(DraftVote {
                        proposal_id,
                        choice: *choice,
                        num_options,
                        vc_tree_position: 0,
                        single_share: false,
                    });
                }
            }
            Ok(drafts)
        })
        .await
    }

    /// Prepares one delegation bundle from caller-supplied notes and witnesses.
    ///
    /// Mirrors the crate's own `prepare_delegation_bundle` with the two
    /// wallet-database steps replaced: the scanned height and note selection
    /// come from zkool, and the witnesses are stored directly instead of being
    /// regenerated from a `WalletDb`.
    #[allow(clippy::too_many_arguments)]
    pub async fn prepare_delegation_bundle(
        &self,
        lwd: DelegationLwdInputs,
        session_json: Option<String>,
        round_note_infos: Vec<NoteInfo>,
        delegation_keys: DelegationKeys,
        witnesses: Vec<WitnessData>,
        bundle_index: u32,
        bundle_policy: BundlePolicy,
    ) -> Result<PreparedDelegationBundle> {
        self.run(move |db| {
            let DelegationLwdInputs {
                round_params,
                resolved_round_name,
                anchor_tree_state_bytes,
                branch_id_provider,
                network,
            } = lwd;

            ensure_round_context(
                db,
                network,
                &round_params,
                &resolved_round_name,
                session_json.as_deref(),
            )?;
            // `None`, not `session_json`: the context call above already
            // applied it, and the crate's own prepare path passes `None` here.
            db.ensure_round(network, &round_params, None)?;

            let round_id = round_params.vote_round_id.clone();
            let layout = db.ensure_bundles_with_skipped_suffix_with_policy(
                &round_id,
                &round_note_infos,
                bundle_policy,
            )?;
            let bundle_note_infos = bundle_notes_for_index_for_round(
                &round_note_infos,
                &layout,
                bundle_index,
                db,
                &round_id,
            )?;

            // Witnesses must land before any proof step reads them; the crate
            // validates them against the round params stored above.
            db.store_witnesses(&round_id, bundle_index, &witnesses)?;

            Ok(PreparedDelegationBundle {
                round_id,
                round_params,
                bundle_index,
                layout,
                bundle_note_infos,
                delegation_keys,
                branch_id_provider,
                anchor_tree_state_bytes,
                network,
                round_name: resolved_round_name,
            })
        })
        .await
    }
}
