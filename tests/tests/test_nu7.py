"""Payments under NU7 rules on regtest.

The wallet picks the consensus branch id of a transaction from its own copy
of the activation heights, and a node refuses a transaction signed for any
other upgrade. Nothing else in the suite looks at that id, so this test asks
the node which upgrade is in force, pays from the shielded and transparent
pools, and reads the version and branch id out of the mined transactions.

Needs a chain past NU7 activation, as example/sh/mine.sh leaves it. The
height must agree in misc/zebra.toml and rust/src/api/coin.rs.
"""

import os

import httpx
import pytest

from utils import (
    cleanup_test_files,
    create_account,
    dump_server_log,
    get_address,
    get_balance,
    get_current_height,
    kill_existing_zkool_processes,
    mine_blocks,
    pay,
    start_zkool_instance,
    stop_zkool_instance,
    sync_account,
    wait_for_blocks,
)

PORT = 8000
DB_PATH = "/tmp/regtest_nu7.db"
LOG_PATH = "/tmp/graphql_nu7.log"
GRAPHQL_URL = f"http://localhost:{PORT}/graphql"

NU7_BRANCH_ID = 0x77190AD9
V6_HEADER = 0x80000006


async def rpc(rpc_url: str, method: str, params: list):
    payload = {"jsonrpc": "1.0", "id": "nu7", "method": method, "params": params}
    async with httpx.AsyncClient(timeout=60.0) as client:
        body = (await client.post(rpc_url, json=payload)).json()
    assert body.get("error") is None, f"{method}: {body['error']}"
    return body["result"]


@pytest.mark.asyncio
async def test_payments_under_nu7(gql_client_factory, rpc_url, seed, zkool_binary, lwd_url):
    if not seed:
        pytest.skip("SEED not set")
    if not os.path.exists(zkool_binary):
        pytest.skip(f"zkool_graphql binary not found at {zkool_binary}")

    # A chain that never activates NU7 must fail here, not pass quietly.
    consensus = (await rpc(rpc_url, "getblockchaininfo", []))["consensus"]
    assert int(consensus["nextblock"], 16) == NU7_BRANCH_ID, f"not an NU7 chain: {consensus}"

    process = None
    try:
        await kill_existing_zkool_processes()
        process = await start_zkool_instance(
            zkool_binary, DB_PATH, PORT, lwd_url, LOG_PATH, coin=2
        )
        async with gql_client_factory(GRAPHQL_URL) as client:
            funding = await create_account(client, "Funding", key=seed)
            await sync_account(client, funding)
            payee = await create_account(client, "Payee")

            async def pay_and_mine(sender: int, recipient: str, amount: str):
                txid = await pay(client, sender, [{"address": recipient, "amount": amount}])
                height = await get_current_height(client)
                await mine_blocks(rpc_url, 1)
                await wait_for_blocks(client, height, 1)
                tx = await rpc(rpc_url, "getrawtransaction", [txid, 1])
                assert tx.get("height") == height + 1, f"{txid} was not mined: {tx.get('height')}"
                # A v5 or v6 transaction starts with its version, version
                # group id and consensus branch id, 4 bytes each.
                raw = bytes.fromhex(tx["hex"])
                version, branch_id = (int.from_bytes(raw[i : i + 4], "little") for i in (0, 8))
                print(f"{txid}: version {version:#x}, branch {branch_id:#x}")
                assert version == V6_HEADER
                assert branch_id == NU7_BRANCH_ID
                for account in (funding, payee):
                    await sync_account(client, account)

            print("\n=== Ironwood to Ironwood ===")
            await pay_and_mine(funding, await get_address(client, payee), "0.02")
            assert await get_balance(client, payee) == "0.02000000"

            print("\n=== Ironwood to transparent ===")
            taddress = await get_address(client, payee, pool="transparent")
            await pay_and_mine(funding, taddress, "0.01")
            assert await get_balance(client, payee, pool="transparent") == "0.01000000"

            # More than either pool holds, so it spends a note and a coin
            # that were both received under NU7.
            print("\n=== Spend what NU7 transactions received ===")
            await pay_and_mine(payee, await get_address(client, funding), "0.025")
            left = float(await get_balance(client, payee, pool="total"))
            assert 0 < left < 0.005, f"unexpected change: {left}"
    except BaseException:
        dump_server_log(LOG_PATH)
        raise
    finally:
        await stop_zkool_instance(process)
        cleanup_test_files(DB_PATH, LOG_PATH)
