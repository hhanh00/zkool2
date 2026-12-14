"""End-to-end note migration on regtest: split → SD → hop, between pools.

Orchard → Ironwood with the default arguments, Sapling → Ironwood, a
split-only Sapling run, an Orchard split before Ironwood activates, and a
pair the chain no longer allows.

Migration is driven headlessly through the GraphQL `stepMigration` mutation,
which runs one step of the pipeline per call.

Two properties of the system shape this test:

* **Orchard can only be funded before Ironwood activates.** After NU6.3 there
  is no pool-restricted address — `addressByAccount` returns the same string
  for `orchard` and `ironwood` — so a payment lands in Ironwood and legacy
  Orchard notes can no longer be created. The chain must therefore activate
  NU6.3 above the funding height, and a chain cannot be rewound, so both
  subjects are funded up front in a single test rather than one per test.
* **Migration does not synchronize.** The wallet's autosync does that in the
  app, so this driver calls `synchronizeAccount` itself between steps and
  parks the wallet on an anchor boundary before an O→I step can run.

Requires a fresh regtest chain mined into the window between coinbase
maturity (100) and NU6.3 activation (250), so there is spendable coinbase and
Ironwood is not yet live:

    zebrad -c misc/zebra.toml start
    curl --data-binary '{"jsonrpc":"1.0","method":"generate","params":[150]}' \
        -H 'Content-type: application/json' http://127.0.0.1:18232/
    lightwalletd --no-tls-very-insecure --data-dir=./data/regtest \
        --grpc-bind-addr=127.0.0.1:8137 --zcash-conf-path=./misc/zebra.conf
    pytest tests/test_migration.py
"""

import os

import pytest
from gql import GraphQLRequest, gql

from utils import (
    cleanup_test_files,
    dump_server_log,
    create_account,
    get_address,
    get_balance,
    get_current_height,
    kill_existing_zkool_processes,
    mine_blocks,
    start_zkool_instance,
    stop_zkool_instance,
    sync_account,
    wait_for_blocks,
)

# Must match crate::migrate::ANCHOR_BUCKET_SIZE, which step_migration uses.
ANCHOR_BUCKET_SIZE = 144
# Regtest pays the ZIP 2009 fee at every height: 1000 zats per logical action.
COST_PER_ACTION = 1_000
# Must match crate::migrate::min_sd (100 actions), in zats.
MIN_SD = 100 * COST_PER_ACTION
# Must match crate::migrate::sd_fee_pad (4 actions). Every Orchard SD note
# carries this to pay for its own O→I hop, so each migrate step should cost
# exactly this much.
SD_FEE_PAD = 4 * COST_PER_ACTION
# The smallest standard denomination, 10^5 + SD_FEE_PAD.
SD_MIN_DENOM = 100_000 + SD_FEE_PAD
# Migration must not eat an unreasonable share of the balance. Loose, because
# the per-transaction cost is fixed and so weighs heavily on a small wallet.
MAX_FEE_FRACTION = 0.25
# --coin 2: regtest. Passed explicitly; the server would otherwise infer the
# network from the database filename.
REGTEST_COIN = 2
ZATS_PER_ZEC = 100_000_000
# Coinbase maturity: the miner's notes are only spendable this far back.
MATURITY = 100

# NU6.3 (Ironwood) activation. This must agree with BOTH misc/zebra.toml and
# the hardcoded regtest parameters in rust/src/api/coin.rs (nu6_3: 250) — the
# wallet picks its consensus branch id from its own copy, so a chain that
# disagrees rejects every transaction it builds.
NU6_3_HEIGHT = int(os.getenv("NU6_3_HEIGHT", "250"))
# Owns the coinbase: matches miner_address in misc/zebra.toml.
MINER_SEED = os.getenv(
    "MINER_SEED",
    "burger voice warrior danger satoshi you solid atom elite alcohol category "
    "layer able debate culture talk tissue language hip surge fiction paddle "
    "stove voyage",
)

STEP_MIGRATION_MUTATION = gql(
    """
    mutation ($account: Int!, $source: Int, $destination: Int) {
        stepMigration(idAccount: $account, source: $source, destination: $destination) {
            event
            fee
            message
        }
    }
    """
)

NOTES_QUERY = gql(
    """
    query ($account: Int!) {
        notesByAccount(idAccount: $account) {
            pool
            value
        }
    }
    """
)

PAY_FROM_COINBASE_MUTATION = gql(
    """
    mutation ($account: Int!, $address: String!, $amount: BigDecimal!, $confirmations: Int!) {
        pay(
            idAccount: $account
            payment: {
                recipients: [{address: $address, amount: $amount}]
                srcPools: 1
                confirmations: $confirmations
            }
        )
    }
    """
)


def _missing(reason: str):
    """Fail in CI, skip locally: a missing prerequisite must never be green."""
    if os.getenv("CI"):
        pytest.fail(f"prerequisite not met: {reason}")
    pytest.skip(reason)


def is_iw_sd(value: int) -> bool:
    """A pure standard denomination, m * 10^k for m in 1, 2, 5 and k >= 5 —
    mirrors crate::migrate::is_pure_sd.

    A hop mints its note at the bare denomination; the SD_FEE_PAD a source
    SD note carried is consumed by the hop that mints it.
    """
    if value < 100_000 or value % 100_000:
        return False
    x = value // 100_000
    while x % 10 == 0:
        x //= 10
    return x in (1, 2, 5)


def is_padded_sd(value: int) -> bool:
    """A source-pool standard denomination, m * 10^k + SD_FEE_PAD — mirrors
    crate::migrate::is_sd: what a split mints, ready for a later hop."""
    return value > SD_FEE_PAD and is_iw_sd(value - SD_FEE_PAD)


async def assert_migrated(
    client,
    account_id: int,
    funded: int,
    steps: list[tuple[str, int]],
    label: str,
    source: int = 2,
):
    """Check the shape of a finished migration into Ironwood, not just that it
    finished. `source` is the pool the notes came from."""
    fees = sum(fee for _, fee in steps)
    ironwood_notes = await pool_note_values(client, account_id, pool=3)
    leftover_notes = await pool_note_values(client, account_id, pool=source)
    ironwood = sum(ironwood_notes)
    leftover = sum(leftover_notes)
    print(f"{label}: ironwood={ironwood_notes} leftover={leftover_notes} fees={fees}")

    # Ironwood notes exist afterwards, each at a standard denomination.
    assert ironwood_notes, f"{label}: no Ironwood notes after migration"
    for value in ironwood_notes:
        assert is_iw_sd(value), f"{label}: Ironwood note {value} is not a denomination"

    # Whatever is left in the source is below the threshold worth splitting.
    assert leftover < MIN_SD, f"{label}: {leftover} zats still migratable in pool {source}"

    # Migration was not expensive. Each O→I hop is prefunded by the SD_FEE_PAD
    # baked into its note, so it must cost exactly that; the split is the only
    # step whose fee varies with the wallet's shape.
    for event, fee in steps:
        if event == "MigrateComplete":
            assert fee == SD_FEE_PAD, f"{label}: O→I cost {fee}, expected {SD_FEE_PAD}"
    assert fees < funded * MAX_FEE_FRACTION, (
        f"{label}: migration spent {fees} of {funded} "
        f"({fees / funded:.1%}, limit {MAX_FEE_FRACTION:.0%})"
    )

    # Nothing lost, nothing invented.
    assert ironwood + leftover + fees == funded, (
        f"{label}: {ironwood} + {leftover} + {fees} != {funded} funded "
        f"(off by {ironwood + leftover + fees - funded})"
    )


async def orchard_zec_values(client, account_id: int) -> list[int]:
    return await pool_note_values(client, account_id, pool=2)


async def pool_note_values(client, account_id: int, pool: int) -> list[int]:
    """Unspent ZEC note values in `pool` (1 Sapling, 2 Orchard, 3 Ironwood), in zats.

    `notesByAccount` reports values in ZEC, not zats. It exposes no asset
    field to filter ZSA notes by, but ZSA is NU7 and cannot be active on an
    Ironwood (NU6.3) chain, so pool 2 here is always ZEC.
    """
    result = await client.execute_async(
        GraphQLRequest(NOTES_QUERY, variable_values={"account": account_id})
    )
    return [
        round(float(n["value"]) * ZATS_PER_ZEC)
        for n in result["notesByAccount"]
        if int(n["pool"]) == pool
    ]


async def fund(client, rpc_url: str, miner_id: int, address: str, amount: str):
    """Pay `amount` from mature coinbase and confirm it."""
    height = await get_current_height(client)
    result = await client.execute_async(
        GraphQLRequest(
            PAY_FROM_COINBASE_MUTATION,
            variable_values={
                "account": miner_id,
                "address": address,
                "amount": amount,
                "confirmations": MATURITY,
            },
        )
    )
    # `pay` reports broadcast failures in its String result rather than as a
    # GraphQL error, so a txid is the only success signal.
    txid = result["pay"]
    assert "failed" not in txid.lower(), f"pay failed: {txid}"
    await mine_blocks(rpc_url, 3)
    await wait_for_blocks(client, height, 3)
    # Re-sync the payer, or the next payment reselects the UTXO just spent.
    await sync_account(client, miner_id)


async def mine_to_anchor_boundary(client, rpc_url: str) -> int:
    """Mine so the tip lands exactly on an anchor boundary, and return it.

    An O→I is only built when the wallet checkpoint sits on a shared boundary,
    so a caller syncs immediately after this.
    """
    height = await get_current_height(client)
    remainder = height % ANCHOR_BUCKET_SIZE
    needed = ANCHOR_BUCKET_SIZE - remainder if remainder else 0
    if needed:
        await mine_blocks(rpc_url, needed)
        await wait_for_blocks(client, height, needed)
    boundary = await get_current_height(client)
    assert boundary % ANCHOR_BUCKET_SIZE == 0, f"tip {boundary} is not a boundary"
    return boundary


async def step_migration(
    client, account_id: int, source: int | None = None, destination: int | None = None
) -> dict:
    """One `stepMigration`; the pools are left out unless given, so the
    default Orchard → Ironwood pair is what an omitted pair gets."""
    variables = {"account": account_id}
    if source is not None:
        variables["source"] = source
    if destination is not None:
        variables["destination"] = destination
    result = await client.execute_async(
        GraphQLRequest(STEP_MIGRATION_MUTATION, variable_values=variables)
    )
    return result["stepMigration"]


async def drive_migration(
    client,
    rpc_url: str,
    account_id: int,
    source: int | None = None,
    destination: int | None = None,
    max_steps: int = 40,
) -> list[tuple[str, int]]:
    """Run the migration to completion, returning (event, fee) per step.

    Between steps this does what the app's autosync would: park the wallet on
    an anchor boundary, sync, and confirm each broadcast.
    """
    steps: list[tuple[str, int]] = []

    for _ in range(max_steps):
        boundary = await mine_to_anchor_boundary(client, rpc_url)
        await sync_account(client, account_id)

        step = await step_migration(client, account_id, source, destination)
        event = step["event"]
        steps.append((event, step["fee"] or 0))
        print(f"  step -> {event} (fee={step['fee']}) at boundary {boundary}")

        if event == "Complete":
            return steps
        if event in ("Error", "Unavailable"):
            pytest.fail(f"migration reported {event}: {step['message']}")
        if event in ("SplitComplete", "MigrateComplete"):
            height = await get_current_height(client)
            await mine_blocks(rpc_url, 3)
            await wait_for_blocks(client, height, 3)
            await sync_account(client, account_id)

    pytest.fail(f"migration did not finish in {max_steps} steps: {[e for e, _ in steps]}")


@pytest.mark.asyncio
async def test_migration_between_pools(gql_client_factory, rpc_url, zkool_binary, lwd_url):
    """Notes split into standard denominations and move between pools.

    Covers these subjects on one chain:

    0. Before Ironwood, an Orchard split-only run pays the ordinary
       max(spends, outputs) fee: Orchard is priced spends + outputs only once
       Ironwood is active.
    1. A wallet with an ordinary Orchard balance migrates to Ironwood, with
       stepMigration's default pair, and terminates.
    2. A wallet whose Orchard total lands in [MIN_SD, MIN_SD + SD_MIN_DENOM)
       also splits. A flat MIN_SD fee reserve used to be subtracted before
       denominating, which removed every planned output for totals in that
       window: no split was broadcast, no note was spent, and the runner span
       forever on an unchanging wallet while reporting the splitting phase.
    3. A Sapling balance migrates to Ironwood.
    4. A split-only Sapling run denominates the pool and never hops.
    5. Pairs the chain does not allow are refused as Unavailable.
    """
    # A skip is a green build. Anything that means the fixture is wrong must
    # fail in CI rather than quietly passing.
    if not os.path.exists(zkool_binary):
        _missing(f"zkool_graphql binary not found at {zkool_binary}")

    PORT = 8003
    DB_PATH = "/tmp/regtest_migration.db"
    LOG_PATH = "/tmp/graphql_migration.log"
    GRAPHQL_URL = f"http://localhost:{PORT}/graphql"
    process = None

    try:
        await kill_existing_zkool_processes()
        cleanup_test_files(DB_PATH, LOG_PATH)
        process = await start_zkool_instance(
            zkool_binary, DB_PATH, PORT, lwd_url, LOG_PATH, coin=REGTEST_COIN
        )
        assert process.poll() is None, "zkool_graphql failed to start"

        async with gql_client_factory(GRAPHQL_URL) as client:
            height = await get_current_height(client)
            # A transaction is built for the block after the tip.
            if height >= NU6_3_HEIGHT - 1:
                _missing(
                    f"chain is at {height}, the next block is past NU6.3 activation "
                    f"({NU6_3_HEIGHT}): Orchard can no longer be funded. Bring the "
                    "chain up with BLOCKS below the activation height."
                )
            assert height > MATURITY, f"need mature coinbase, chain is only at {height}"

            print("\n=== Fund in Orchard, before Ironwood activates ===")
            miner_id = await create_account(client, "Miner", key=MINER_SEED)
            await sync_account(client, miner_id)
            miner_balance = await get_balance(client, miner_id, pool="transparent")
            print(f"Miner coinbase: {miner_balance}")
            assert float(miner_balance) > 0, "miner has no coinbase to spend"

            ordinary_id = await create_account(client, "Ordinary", key="")
            dead_zone_id = await create_account(client, "DeadZone", key="")
            early_split_id = await create_account(client, "EarlySplit", key="")
            sapling_hop_id = await create_account(client, "SaplingHop", key="")
            sapling_split_id = await create_account(client, "SaplingSplit", key="")

            # 0.0125 ZEC = 1_250_000 zats decomposes to 1_004_000 + 204_000
            # with 42_000 left over: a split, two denominations, and sub-MIN_SD
            # dust once the split's fee is paid. Every SD note costs a full
            # ANCHOR_BUCKET_SIZE of mining and syncing, so keep the count low.
            # 0.0015 ZEC = 150_000 zats decomposes to 1 x 104_000 with 46_000
            # left over: inside the dead zone [MIN_SD, MIN_SD + SD_MIN_DENOM),
            # the shape of the reported stall at the reduced fee.
            # The Sapling subjects reuse the same shapes: 0.0015 ZEC splits
            # into one denomination and hops once, and 0.0125 ZEC splits
            # into two.
            for account_id, pool, amount in (
                (ordinary_id, "orchard", "0.0125"),
                (dead_zone_id, "orchard", "0.0015"),
                (early_split_id, "orchard", "0.0125"),
                (sapling_hop_id, "sapling", "0.0015"),
                (sapling_split_id, "sapling", "0.0125"),
            ):
                address = await get_address(client, account_id, pool=pool)
                await fund(client, rpc_url, miner_id, address, amount)
                await sync_account(client, account_id)

            ordinary_notes = await orchard_zec_values(client, ordinary_id)
            dead_zone_notes = await orchard_zec_values(client, dead_zone_id)
            print(f"Ordinary Orchard notes: {ordinary_notes}")
            print(f"Dead-zone Orchard notes: {dead_zone_notes}")

            # Orchard notes exist before migration — otherwise there is
            # nothing to migrate and every later check is vacuous.
            assert ordinary_notes, "funding did not land in Orchard"
            assert dead_zone_notes, "dead-zone funding did not land in Orchard"
            dead_zone_total = sum(dead_zone_notes)
            assert MIN_SD <= dead_zone_total < MIN_SD + SD_MIN_DENOM, (
                f"total {dead_zone_total} is outside the dead zone; adjust the amount"
            )

            print("\n=== Subject 0: an Orchard split before Ironwood ===")
            # No anchor boundary for a split, so this stays below activation.
            early_notes = await orchard_zec_values(client, early_split_id)
            step = await step_migration(client, early_split_id, source=2, destination=2)
            print(f"  step -> {step}")
            assert step["event"] == "SplitComplete", f"no split before Ironwood: {step}"
            # 0.0125 ZEC splits into 1_004_000 + 204_000 and change: one
            # spend and three outputs, max(1, 3) = 3 actions. Summed, it
            # would be four, and the builder would reject the plan.
            assert step["fee"] == 3 * COST_PER_ACTION, f"pre-Ironwood split fee {step['fee']}"
            height = await get_current_height(client)
            assert height < NU6_3_HEIGHT, f"the split landed at {height}, past activation"
            await mine_blocks(rpc_url, 3)
            await wait_for_blocks(client, height, 3)
            await sync_account(client, early_split_id)
            step = await step_migration(client, early_split_id, source=2, destination=2)
            assert step["event"] == "Complete", f"a split-only run hopped: {step}"
            split_notes = await orchard_zec_values(client, early_split_id)
            print(f"Early split: {early_notes} -> {split_notes}")
            denominations = sorted(v for v in split_notes if is_padded_sd(v))
            assert denominations == [204_000, 1_004_000], f"split into {split_notes}"
            assert sum(split_notes) + 3 * COST_PER_ACTION == sum(early_notes)

            print(f"\n=== Mine past NU6.3 activation ({NU6_3_HEIGHT}) ===")
            height = await get_current_height(client)
            needed = NU6_3_HEIGHT - height + 1
            await mine_blocks(rpc_url, needed)
            await wait_for_blocks(client, height, needed)
            print(f"Height now {await get_current_height(client)}")

            print("\n=== Subject 1: ordinary balance ===")
            steps = await drive_migration(client, rpc_url, ordinary_id)
            events = [event for event, _ in steps]
            print(f"Events: {events}")
            assert "SplitComplete" in events, "no split was ever built"
            assert "MigrateComplete" in events, "nothing reached Ironwood"
            assert events[-1] == "Complete"
            await assert_migrated(client, ordinary_id, sum(ordinary_notes), steps, "ordinary")

            print(f"\n=== Subject 2: dead zone [{MIN_SD}, {MIN_SD + SD_MIN_DENOM}) ===")
            steps = await drive_migration(client, rpc_url, dead_zone_id)
            events = [event for event, _ in steps]
            print(f"Events: {events}")
            assert "SplitComplete" in events, "dead-zone total planned no split"
            assert "MigrateComplete" in events, "dead-zone split never reached Ironwood"
            assert events[-1] == "Complete", "migration did not terminate"
            await assert_migrated(client, dead_zone_id, dead_zone_total, steps, "dead-zone")

            print("\n=== Subject 3: Sapling to Ironwood ===")
            sapling_notes = await pool_note_values(client, sapling_hop_id, pool=1)
            assert sapling_notes, "funding did not land in Sapling"
            steps = await drive_migration(client, rpc_url, sapling_hop_id, source=1, destination=3)
            events = [event for event, _ in steps]
            print(f"Events: {events}")
            assert "SplitComplete" in events, "no Sapling split was built"
            assert "MigrateComplete" in events, "nothing reached Ironwood from Sapling"
            assert events[-1] == "Complete"
            await assert_migrated(
                client, sapling_hop_id, sum(sapling_notes), steps, "sapling", source=1
            )

            print("\n=== Subject 4: a split-only Sapling run ===")
            sapling_notes = await pool_note_values(client, sapling_split_id, pool=1)
            steps = await drive_migration(
                client, rpc_url, sapling_split_id, source=1, destination=1
            )
            events = [event for event, _ in steps]
            print(f"Events: {events}")
            assert events == ["SplitComplete", "Complete"], f"split-only run did {events}"
            split_notes = await pool_note_values(client, sapling_split_id, pool=1)
            print(f"Sapling split: {sapling_notes} -> {split_notes}")
            denominations = sorted(v for v in split_notes if is_padded_sd(v))
            assert denominations == [204_000, 1_004_000], f"split into {split_notes}"
            hopped = await pool_note_values(client, sapling_split_id, pool=3)
            assert not hopped, f"a split-only run hopped: {hopped}"
            assert sum(split_notes) + sum(fee for _, fee in steps) == sum(sapling_notes)

            print("\n=== Subject 5: pairs the chain does not allow ===")
            for source, destination in ((1, 2), (3, 2), (0, 3), (1, 0)):
                step = await step_migration(client, sapling_split_id, source, destination)
                print(f"  {source} -> {destination}: {step}")
                assert step["event"] == "Unavailable", f"{source} -> {destination} ran: {step}"
                assert step["message"], "an unavailable pair says why"
    except Exception:
        dump_server_log(LOG_PATH, "MIGRATION SERVER LOG")
        raise
    finally:
        if process:
            await stop_zkool_instance(process)
        cleanup_test_files(DB_PATH, LOG_PATH)
