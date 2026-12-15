"""Crossing into NU8 on regtest: what the wallet sends, refuses and reads.

Starts under NU7, pays, mines across the activation height and pays again.
NU8 changes four things for the wallet:

- The consensus branch id, which a transaction must be signed for. The
  version stays v6 unless the caller asks for v7 (ZIP 248).
- No payment may add value to the Sapling pool (ZIP 219). Sapling funds can
  still move within Sapling, or leave it.
- Anyone may send v7, so the wallet must see a v7 payment in the mempool, in
  a mined block, and when an account is restored from its seed.
- A post-quantum address (ZIP 273) can be paid. That takes a v7 transaction,
  which the wallet picks by itself.
- An account with a seed has its own post-quantum addresses. What they
  receive is seen in the mempool, in a block and on restore, kept apart from
  the transparent balance, spent only when nothing else pays, and shielded.

Needs a chain below NU8 activation, as example/sh/mine.sh leaves it with
BLOCKS=300. The height must agree in misc/zebra.toml and
rust/src/api/coin.rs.
"""

import asyncio
import os
from decimal import Decimal

import pytest
from gql import GraphQLRequest, gql
from gql.transport.exceptions import TransportQueryError
from test_nu7 import NU7_BRANCH_ID, V6_HEADER, rpc
from utils import (
    cleanup_test_files,
    create_account,
    dump_server_log,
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

PORT = 8000
DB_PATH = "/tmp/regtest_nu8.db"
LOG_PATH = "/tmp/graphql_nu8.log"
GRAPHQL_URL = f"http://localhost:{PORT}/graphql"

NU8_HEIGHT = 350
NU8_BRANCH_ID = 0x42E13092
V7_HEADER = 0x80000007

# An account of this test's own, with only transparent funds. It is restored
# under another id at the end, so it needs a seed phrase that is known here.
RECEIVER_SEED = (
    "legal winner thank year wave sausage worth useful legal winner thank year wave sausage "
    "worth useful legal winner thank year wave sausage worth title"
)
TRANSPARENT = 1

# An account that receives on its own post-quantum address, restored at the
# end like the one above.
QUANTUM_SEED = "letter advice cage absurd amount doctor acoustic avoid letter advice cage above"

# A post-quantum receiver only: the Bonsai scheme and the commitment 07..07,
# which nobody can spend.
POST_QUANTUM = (
    "turegtest1p5kkxn5h2sltmrktdxsr7sexdvaqwuyc6dmr4ytxf8s0ufaluhkhx5lyh86kxg354trvxaxmpp6s0m34"
    "qqxpyxj8"
)

PAY = gql(
    """
    mutation ($account: Int!, $payment: Payment!) {
        pay(idAccount: $account, payment: $payment)
    }
    """
)
UNCONFIRMED = gql(
    """
    query ($account: Int!) {
        unconfirmedByAccount(idAccount: $account) { txid value }
    }
    """
)

DETAILS = gql(
    """
    query ($account: Int!, $txid: String!) {
        transactionById(idAccount: $account, txid: $txid) {
            value
            fee
            outputs { pool vout value address }
        }
    }
    """
)


async def wait_unconfirmed(client, account: int, txid: str) -> Decimal:
    """The value the mempool monitor reports for `txid`, once it has seen it."""
    request = GraphQLRequest(UNCONFIRMED, variable_values={"account": account})
    for _ in range(60):
        for tx in (await client.execute_async(request))["unconfirmedByAccount"]:
            if tx["txid"] == txid:
                return Decimal(tx["value"])
        await asyncio.sleep(1)
    raise AssertionError(f"{txid} never appeared as unconfirmed for account {account}")


@pytest.mark.asyncio
async def test_crossing_into_nu8(gql_client_factory, rpc_url, seed, zkool_binary, lwd_url):
    if not seed:
        pytest.skip("SEED not set")
    if not os.path.exists(zkool_binary):
        pytest.skip(f"zkool_graphql binary not found at {zkool_binary}")

    async def next_branch() -> int:
        consensus = (await rpc(rpc_url, "getblockchaininfo", []))["consensus"]
        return int(consensus["nextblock"], 16)

    # A chain already past the activation cannot show the crossing.
    assert await next_branch() == NU7_BRANCH_ID, "this test must start below NU8 activation"

    process = None
    try:
        await kill_existing_zkool_processes()
        process = await start_zkool_instance(
            zkool_binary, DB_PATH, PORT, lwd_url, LOG_PATH, coin=2
        )
        async with gql_client_factory(GRAPHQL_URL) as client:
            funding = await create_account(client, "Funding", key=seed)
            payee = await create_account(client, "Payee")
            receiver = await create_account(client, "Receiver", key=RECEIVER_SEED)
            # Made now: the mempool monitor reads the accounts' addresses
            # when a block arrives, so a later account is not watched yet.
            quantum = await create_account(client, "Quantum", key=QUANTUM_SEED)
            accounts = [funding, payee, receiver, quantum]

            async def sync_all():
                for account in accounts:
                    await sync_account(client, account)

            async def send(sender: int, recipient: str, amount: str, **options) -> str:
                payment = {"recipients": [{"address": recipient, "amount": amount}], **options}
                result = await client.execute_async(
                    GraphQLRequest(PAY, variable_values={"account": sender, "payment": payment})
                )
                return result["pay"]

            async def mine(blocks: int = 1) -> int:
                height = await get_current_height(client)
                await mine_blocks(rpc_url, blocks)
                await wait_for_blocks(client, height, blocks)
                return height + blocks

            async def confirm(txid: str, version: int, branch: int):
                """Mine `txid` and check what it was signed as."""
                height = await mine()
                tx = await rpc(rpc_url, "getrawtransaction", [txid, 1])
                assert tx.get("height") == height, f"{txid} was not mined: {tx.get('height')}"
                # v5 and later start with the version, the version group id
                # and the consensus branch id, 4 bytes each.
                raw = bytes.fromhex(tx["hex"])
                got = tuple(int.from_bytes(raw[i : i + 4], "little") for i in (0, 8))
                print(f"{txid}: version {got[0]:#x}, branch {got[1]:#x}")
                assert got == (version, branch)
                await sync_all()

            await sync_all()
            payee_ironwood = await get_address(client, payee)
            payee_sapling = await get_address(client, payee, pool="sapling")
            payee_transparent = await get_address(client, payee, pool="transparent")
            receiver_transparent = await get_address(client, receiver, pool="transparent")

            print("\n=== Under NU7: v6 only, and Sapling still takes Ironwood funds ===")
            with pytest.raises(TransportQueryError, match="NU8"):
                await send(funding, payee_ironwood, "0.01", useV7=True)
            await confirm(
                await send(funding, payee_ironwood, "0.05"), V6_HEADER, NU7_BRANCH_ID
            )
            await confirm(
                await send(payee, payee_sapling, "0.02"), V6_HEADER, NU7_BRANCH_ID
            )
            assert await get_balance(client, payee, pool="sapling") == "0.02000000"

            with pytest.raises(TransportQueryError, match="post-quantum.*NU8"):
                await send(funding, POST_QUANTUM, "0.01")

            print("\n=== Reach the last block before the activation height ===")
            tip = await get_current_height(client)
            assert tip < NU8_HEIGHT - 1, tip
            await mine(NU8_HEIGHT - 1 - tip)
            assert await get_current_height(client) == NU8_HEIGHT - 1
            assert await next_branch() == NU8_BRANCH_ID
            await sync_all()

            # Built at the last NU7 block for the first NU8 one (#1739).
            print("\n=== Under NU8: an ordinary payment is still v6 ===")
            # Spends what was received under NU7.
            await confirm(
                await send(funding, payee_ironwood, "0.03"), V6_HEADER, NU8_BRANCH_ID
            )
            await confirm(
                await send(funding, payee_transparent, "0.04"), V6_HEADER, NU8_BRANCH_ID
            )
            assert await get_balance(client, payee, pool="transparent") == "0.04000000"

            print("\n=== Sapling can be emptied, not filled ===")
            with pytest.raises(TransportQueryError, match="no longer allows"):
                await send(payee, payee_sapling, "0.03")
            # Within Sapling, with the fee paid from it.
            sapling = Decimal(await get_balance(client, payee, pool="sapling"))
            await confirm(await send(payee, payee_sapling, "0.01"), V6_HEADER, NU8_BRANCH_ID)
            kept = Decimal(await get_balance(client, payee, pool="sapling"))
            assert Decimal("0.01") <= kept < sapling, f"Sapling went from {sapling} to {kept}"

            print("\n=== v7 on request, with a shielded proof ===")
            before = Decimal(await get_balance(client, payee))
            txid = await send(funding, payee_ironwood, "0.01", useV7=True)
            assert await wait_unconfirmed(client, payee, txid) == Decimal("0.01")
            await confirm(txid, V7_HEADER, NU8_BRANCH_ID)
            assert Decimal(await get_balance(client, payee)) == before + Decimal("0.01")

            print("\n=== A transparent v7 payment is seen before and after it is mined ===")
            # The whole transparent balance, so nothing in it is shielded.
            txid = await send(
                payee,
                receiver_transparent,
                "0.04",
                srcPools=TRANSPARENT,
                recipientPaysFee=True,
                useV7=True,
            )
            pending = await wait_unconfirmed(client, receiver, txid)
            assert Decimal("0.039") < pending < Decimal("0.04"), pending
            tx = await rpc(rpc_url, "getrawtransaction", [txid, 1])
            assert len(tx["vin"]) == 1 and len(tx["vout"]) == 1, tx
            await confirm(txid, V7_HEADER, NU8_BRANCH_ID)
            held = Decimal(await get_balance(client, receiver, pool="transparent"))
            assert held == pending
            assert Decimal(await get_balance(client, payee, pool="transparent")) == 0

            print("\n=== A restored account finds the v7 payment ===")
            restored = await create_account(client, "Restored", key=RECEIVER_SEED)
            accounts.append(restored)
            await sync_account(client, restored)
            assert Decimal(await get_balance(client, restored, pool="transparent")) == held

            print("\n=== What v7 paid can be spent ===")
            await confirm(
                await send(receiver, payee_ironwood, "0.02"), V6_HEADER, NU8_BRANCH_ID
            )
            for account in (receiver, restored):
                left = Decimal(await get_balance(client, account, pool="total"))
                assert 0 < left < held - Decimal("0.02"), f"unexpected change: {left}"

            print("\n=== A post-quantum address is paid from any pool, as v7 ===")
            # From Ironwood with shielded change, then from a transparent
            # balance with transparent change.
            await confirm(
                await send(funding, payee_transparent, "0.05"), V6_HEADER, NU8_BRANCH_ID
            )
            for sender, options in [(funding, {}), (payee, {"srcPools": TRANSPARENT})]:
                before = Decimal(await get_balance(client, sender, pool="total"))
                txid = await send(sender, POST_QUANTUM, "0.01", **options)
                await confirm(txid, V7_HEADER, NU8_BRANCH_ID)
                details = await client.execute_async(
                    GraphQLRequest(DETAILS, variable_values={"account": sender, "txid": txid})
                )
                details = details["transactionById"]
                paid = [o for o in details["outputs"] if o["address"] == POST_QUANTUM]
                assert len(paid) == 1, details
                assert (paid[0]["pool"], Decimal(paid[0]["value"])) == (0, Decimal("0.01"))
                # Numbered after the legacy outputs: the transparent change.
                assert paid[0]["vout"] == (1 if options else 0), details
                spent = before - Decimal(await get_balance(client, sender, pool="total"))
                assert spent == Decimal("0.01") + Decimal(details["fee"]), details

            print("\n=== The wallet's own post-quantum address receives ===")
            quantum_pq = await get_address(client, quantum, pool="postQuantum")
            quantum_ironwood = await get_address(client, quantum)
            assert quantum_pq.startswith("turegtest1"), quantum_pq
            # ZIP 333 starts them at key index 0, whatever the index of the
            # account's other addresses (#1751).
            assert await get_address(client, quantum, pool="postQuantumIndex") == 0

            async def balances(account: int) -> tuple[Decimal, Decimal, Decimal]:
                return tuple(
                    [
                        Decimal(await get_balance(client, account, pool=pool))
                        for pool in ("transparent", "postQuantum", "total")
                    ]
                )

            for _ in range(2):
                txid = await send(funding, quantum_pq, "0.1")
                assert await wait_unconfirmed(client, quantum, txid) == Decimal("0.1")
                await confirm(txid, V7_HEADER, NU8_BRANCH_ID)
            assert await balances(quantum) == (0, Decimal("0.2"), Decimal("0.2"))

            print("\n=== A post-quantum coin is spent when nothing else pays ===")
            await confirm(await send(quantum, payee_ironwood, "0.05"), V7_HEADER, NU8_BRANCH_ID)
            # The change stays post-quantum: the account has nothing else.
            transparent, pq, total = await balances(quantum)
            assert transparent == 0, transparent
            assert pq == total, (pq, total)
            # 10 logical actions for the post-quantum input under ZIP 317
            # Revision 3 (its 7,903 bytes at 800 a piece) and 2 for Ironwood,
            # 1,000 zatoshis each on regtest.
            assert total == Decimal("0.15") - Decimal("0.00012"), total

            print("\n=== ... and not while the other funds pay ===")
            await confirm(await send(funding, quantum_ironwood, "0.05"), V6_HEADER, NU8_BRANCH_ID)
            await confirm(await send(quantum, payee_ironwood, "0.01"), V6_HEADER, NU8_BRANCH_ID)
            assert (await balances(quantum))[1] == pq

            print("\n=== A restored account finds its post-quantum coins ===")
            restored_quantum = await create_account(client, "Quantum restored", key=QUANTUM_SEED)
            accounts.append(restored_quantum)
            await sync_account(client, restored_quantum)
            assert await balances(restored_quantum) == await balances(quantum)

            print("\n=== Post-quantum coins are shielded ===")
            txid = await send(
                quantum,
                quantum_ironwood,
                str(pq),
                srcPools=TRANSPARENT,
                recipientPaysFee=True,
            )
            await confirm(txid, V7_HEADER, NU8_BRANCH_ID)
            _, pq, total = await balances(quantum)
            assert pq == 0, pq
            assert total > Decimal("0.18"), total
    except BaseException:
        dump_server_log(LOG_PATH)
        raise
    finally:
        await stop_zkool_instance(process)
        cleanup_test_files(DB_PATH, LOG_PATH)
