//! Task execution: the side effects, and nothing else.
//!
//! Every decision has already been made by the time control reaches here — a
//! task arrives naming exactly what to do, and these functions carry it out.
//! Keeping the effects behind this boundary is what makes the decision path
//! testable without a chain.
//!
//! Only the two broadcasts live here. `WaitDelay` and `WaitBoundary` consume
//! time rather than touching the wallet, so the driver schedules them; a
//! durable-execution engine would own them as timers instead.
//!
//! Nothing here synchronizes. The Flutter run syncs its account through the
//! wallet's sync driver while it waits (`api::migrate`), as the FROST
//! protocol driver does before each pass; a GraphQL caller syncs before
//! `stepMigration`.

use anyhow::Result;

use super::{pool_name, PoolPair};
use crate::{
    account::get_account_full_address,
    api::coin::Coin,
    db::get_account_hw,
    pay::{
        plan::{plan_transaction, PaymentRequest, PlanMode},
        pool::PoolMask,
        sign::sign,
        Recipient,
    },
};

/// Broadcast a split within `pool`: consume `inputs`, mint `outputs` as
/// standard denominations back to the wallet's own address, in that pool.
///
/// Returns the fee paid. The inputs are locked as part of the broadcast, so a
/// re-planned split cannot select them again.
pub async fn split(
    c: &Coin,
    account: u32,
    pool: u8,
    inputs: &[u32],
    outputs: &[(u64, u8)],
) -> Result<u64> {
    let mut connection = c.get_connection().await?;
    let mut client = c.client().await?;
    let resolved = crate::net::rpc_upgrades::resolve_send_network(c, &mut client).await?;
    let own_address = own_address(c, account, &mut connection).await?;

    let mut recipients: Vec<Recipient> = Vec::new();
    for &(denom, count) in outputs {
        for _ in 0..count {
            recipients.push(Recipient {
                address: own_address.clone(),
                amount: denom,
                pools: Some(PoolMask::from_pool(pool).0),
                ..Recipient::default()
            });
        }
    }

    tracing::info!(
        "Migration split in {}: {} non-SD notes → {} SD outputs",
        pool_name(pool),
        inputs.len(),
        recipients.len(),
    );

    let request = PaymentRequest {
        recipients,
        src_pools: PoolMask::from_pool(pool).0,
        ..Default::default()
    };
    let mode = PlanMode::Migration {
        notes: inputs.to_vec(),
        anchor: None,
    };
    let pczt = plan_transaction(
        &resolved.network,
        resolved.tip_height,
        &mut connection,
        &mut client,
        account,
        &request,
        &mode,
    )
    .await?;

    broadcast(c, account, &mut connection, pczt).await
}

/// Broadcast the hop: spend one source SD note at `anchor`, mint `amount`
/// into the destination pool.
///
/// Returns the fee paid.
pub async fn migrate(
    c: &Coin,
    account: u32,
    pair: PoolPair,
    note: u32,
    amount: u64,
    anchor: u32,
) -> Result<u64> {
    let mut connection = c.get_connection().await?;
    let mut client = c.client().await?;
    let resolved = crate::net::rpc_upgrades::resolve_send_network(c, &mut client).await?;
    let own_address = own_address(c, account, &mut connection).await?;

    // One destination output; the dummy actions that pad both bundles are
    // added by the builder.
    let recipients = vec![Recipient {
        address: own_address,
        amount,
        pools: Some(PoolMask::from_pool(pair.destination).0),
        ..Recipient::default()
    }];

    tracing::info!(
        "Migration: {} note id={} → {} amount={}, anchor={}",
        pool_name(pair.source),
        note,
        pool_name(pair.destination),
        amount,
        anchor,
    );

    let request = PaymentRequest {
        recipients,
        src_pools: PoolMask::from_pool(pair.source).0,
        ..Default::default()
    };
    let mode = PlanMode::Migration {
        notes: vec![note],
        anchor: Some(anchor),
    };
    let pczt = plan_transaction(
        &resolved.network,
        resolved.tip_height,
        &mut connection,
        &mut client,
        account,
        &request,
        &mode,
    )
    .await?;

    broadcast(c, account, &mut connection, pczt).await
}

/// Sign, extract, send, and lock the inputs. Returns the fee.
///
/// Locking is what makes a re-planned task safe: the spent notes drop out of
/// the next observation, so the stale task fails its precondition rather than
/// producing a second transaction over the same inputs. A crash between the
/// send and the lock leaves that window open — closing it needs the two to
/// commit together, which is what a durable-execution transaction step buys.
async fn broadcast(
    c: &Coin,
    account: u32,
    connection: &mut sqlx::SqliteConnection,
    pczt: crate::api::pay::PcztPackage,
) -> Result<u64> {
    let network = c.network();
    let fee = crate::pay::TxPlan::from_package(&network, &pczt)
        .map(|p| p.fee)
        .unwrap_or(0);
    let pczt = sign(&network, &mut *connection, account, pczt, &()).await?;
    // The step runs outside the sync session: the lock goes through the
    // sync driver, after the post.
    let _txid = crate::api::pay::broadcast(&pczt, account, c).await?;
    Ok(fee)
}

async fn own_address(
    c: &Coin,
    account: u32,
    connection: &mut sqlx::SqliteConnection,
) -> Result<String> {
    let network = c.network();
    let hw = get_account_hw(&mut *connection, account).await?;
    get_account_full_address(&network, &mut *connection, account, 0, hw).await
}
