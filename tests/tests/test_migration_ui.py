"""Sapling to Ironwood note migration, in the real app.

The app (integration_test/migration_ui_test.dart) restores a fixed seed,
picks Sapling → Ironwood on the migrate page at the fastest speed, and runs
the migration until the page reports it complete: a split, a hop, and the
wait for the hop to confirm. This side funds the seed's Sapling address,
keeps the chain moving (a block for every broadcast, and one every few
seconds otherwise, for the wallet's autosync and the hop's anchor wait),
and checks from its own wallet on the same seed that the Sapling funds
reached Ironwood.

Sapling can still be funded after Ironwood activates, so unlike
test_migration.py this runs on the shared UI-test chain. The seed is fixed,
so on a long-lived chain it carries earlier runs' notes: the checks are
relative to what the seed held before this run.
"""

import asyncio
import contextlib
import os
import shutil
from decimal import Decimal

import pytest
from dkg import DkgParticipant, Rendezvous, app_documents_dir, demand_miner, launch_flutter_test
from gql import GraphQLRequest, gql
from test_frost_upgrade import SYNC, sync_until_done, wait_ready
from test_uivk import addresses, create, pay
from utils import dump_server_log, kill_existing_zkool_processes

DEFAULT_PORT = 8000
LWD_URL = "http://localhost:8137"
FLUTTER_LOG = "/tmp/migration_ui_flutter.log"
BUILD_TIMEOUT = 2400
# Ultra Fast paces each cycle by a random delay of a minute on average,
# capped at four; a run is a split, a hop and two confirmations.
BUDGET_SECONDS = 1800
# Used by this test only: its Sapling and Ironwood notes are this test's.
MNEMONIC = "all all all all all all all all all all all all"
# 150_000 zats: one 104_000 denomination after the split, and change below
# the 100_000 worth splitting, at 1_000 zats per logical action.
FUND = "0.0015"
# The smallest denomination a hop mints into Ironwood, in ZEC.
SMALLEST_DENOMINATION = Decimal("0.001")
# crate::migrate::min_sd at 1_000 zats per action: less is left alone.
MIN_SD = Decimal("0.001")

BALANCE = gql(
    "query ($account: Int!) { balanceByAccount(idAccount: $account) { sapling ironwood } }"
)


async def pools(wallet: DkgParticipant, account: int) -> tuple[Decimal, Decimal]:
    """(Sapling, Ironwood) balance of `account`, in ZEC."""
    result = await wallet.execute(GraphQLRequest(BALANCE, variable_values={"account": account}))
    b = result["balanceByAccount"]
    return Decimal(b["sapling"]), Decimal(b["ironwood"])


@pytest.mark.dkg_ui
@pytest.mark.asyncio
async def test_migration_flutter_ui(rpc_url, seed, zkool_binary):
    if not seed:
        pytest.skip("SEED not set")
    if not os.path.exists(zkool_binary):
        pytest.skip(f"zkool_graphql binary not found at {zkool_binary}")
    docs_dir = app_documents_dir()
    if not os.path.isdir(docs_dir):
        pytest.skip(f"app documents directory {docs_dir} not found")
    if shutil.which(os.getenv("FLUTTER_BIN", "flutter")) is None:
        pytest.skip("flutter not on PATH")

    ui_db_path = os.path.join(docs_dir, "regtest_migration_ui.db")
    rendezvous = Rendezvous(os.path.join(docs_dir, "dkg_ui_rendezvous"))
    wallet = DkgParticipant(DEFAULT_PORT, "/tmp/regtest_migration_ui_funder.db", LWD_URL)
    flutter = None
    miner = None

    try:
        await kill_existing_zkool_processes()
        rendezvous.setup()
        for stale in (ui_db_path, FLUTTER_LOG):
            if os.path.exists(stale):
                os.remove(stale)

        print("=== Step 1: Fund the seed's Sapling address ===")
        wallet.start(zkool_binary)
        await wait_ready(wallet)
        main = await create(wallet, "Main", seed)
        await wallet.execute(GraphQLRequest(SYNC, variable_values={"account": main}))
        # The app sends the split's change to the seed's internal address:
        # this view scans it too, or the Sapling check would undercount.
        subject = await create(wallet, "Subject", MNEMONIC, use_internal=True)
        await sync_until_done(wallet, subject)
        sapling_before, ironwood_before = await pools(wallet, subject)
        print(f"Before: Sapling {sapling_before}, Ironwood {ironwood_before}")
        sapling_address = (await addresses(wallet, subject))["sapling"]
        await pay(wallet, rpc_url, main, sapling_address, FUND)
        await sync_until_done(wallet, subject)
        sapling_funded, _ = await pools(wallet, subject)
        assert sapling_funded >= sapling_before + Decimal(FUND), "funding did not land in Sapling"

        print("\n=== Step 2: Launch the app ===")
        rendezvous.write_config(
            db_path=ui_db_path,
            lwd=LWD_URL,
            mnemonic=MNEMONIC,
            sapling=str(sapling_funded),
            smallest=str(SMALLEST_DENOMINATION),
        )
        flutter = await launch_flutter_test("migration_ui_test.dart", rendezvous, FLUTTER_LOG)
        await rendezvous.poll_ui("phase", timeout=BUILD_TIMEOUT, process=flutter)

        print("\n=== Step 3: The app migrates Sapling to Ironwood ===")
        # Once the app is on the migrate page: a block for each broadcast,
        # and one every few seconds otherwise, as autosync and the
        # migration's waits both move on new blocks. Earlier, with a sync on
        # every block, the restored account would never show its sync button.
        await rendezvous.poll_ui("mine", timeout=BUDGET_SECONDS, process=flutter)
        miner = asyncio.create_task(demand_miner(rpc_url, idle_fallback=5))
        await rendezvous.poll_ui("done", timeout=BUDGET_SECONDS, process=flutter)
        returncode = await asyncio.wait_for(flutter.wait(), timeout=300)
        assert returncode == 0, f"flutter test failed with {returncode}, see {FLUTTER_LOG}"

        print("\n=== Step 4: The funds are in Ironwood ===")
        await sync_until_done(wallet, subject)
        sapling_after, ironwood_after = await pools(wallet, subject)
        print(f"After: Sapling {sapling_after}, Ironwood {ironwood_after}")
        # Every unsplit note went into one split, so what stays is below the
        # threshold worth splitting; at least one hop reached Ironwood.
        assert sapling_after < MIN_SD, f"{sapling_after} ZEC still migratable in Sapling"
        assert ironwood_after >= ironwood_before + SMALLEST_DENOMINATION, "nothing reached Ironwood"
        print("\n=== ✅ Sapling migrated to Ironwood through the app ===")
    except Exception:
        ui = rendezvous.read_ui()
        print(f"\nLast phase: {ui.get('phase')}\nLast step: {ui.get('step')}")
        dump_server_log(FLUTTER_LOG, "FLUTTER TEST LOG")
        dump_server_log(f"/tmp/graphql_{DEFAULT_PORT}.log", "FUNDING WALLET")
        raise
    finally:
        if miner is not None:
            miner.cancel()
            await asyncio.gather(miner, return_exceptions=True)
        if flutter is not None and flutter.returncode is None:
            flutter.terminate()
            with contextlib.suppress(asyncio.TimeoutError):
                await asyncio.wait_for(flutter.wait(), timeout=30)
        await wallet.stop()
        rendezvous.cleanup()
        if os.path.exists(ui_db_path):
            os.remove(ui_db_path)
