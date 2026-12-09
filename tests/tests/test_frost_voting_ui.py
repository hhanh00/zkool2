"""A FROST group votes with the Flutter app as a member (#1341).

The app (participant #1) runs the DKG wizard with two headless peers, as in
test_frost_ui.py. Participant #2 coordinates the vote headless, as in
test_frost_voting.py: it submits the ballot, the round run stops for the
delegation signatures, it prepares one signing request per bundle and starts
the first signing session. Participant #3 signs every request with frostSign.

The app gets each request as a file, the way a member would: it loads it on
the send page, sees the delegation page with the round and the weight, and
co-signs through the FROST pages, one bundle after the other. Once the last
bundle is signed the coordinator's server resumes the run, which casts the
ballot; the test waits for every share to be confirmed.

The voting services come from tests/tools/voting_stack.sh, as for
test_frost_voting.py; the test is skipped without them.
"""

import asyncio
import contextlib
import os
import shutil

import pytest
from dkg import DkgParticipant, Rendezvous, app_documents_dir, demand_miner, launch_flutter_test
from gql import GraphQLRequest
from test_dkg_ui import (
    ADDRESS_QUERY,
    CREATE_ACCOUNT,
    DKG_NAME_PREFIX,
    DKG_SET_ADDRESS,
    DKG_START,
    DO_DKG,
    LWD_URL,
    PAY,
    PEER_COMPLETION_TIMEOUT,
    SYNC_MUTATION,
    N,
    T,
)
from test_frost_voting import (
    PREPARE,
    REPO_ROOT,
    REQUESTS,
    ROUND_TITLE,
    ROUNDS,
    SET_CONFIG,
    SIGN_DELEGATION,
    STATUS,
    SUBMIT,
    VOTE_DURATION,
    sign_every_bundle,
    stack,
    stack_env,
    until,
)
from utils import (
    dump_server_log,
    get_current_height,
    kill_existing_zkool_processes,
    mine_blocks,
    wait_for_blocks,
)

DEFAULT_PORT = 8000
PORT_BASE = 8002
COORDINATOR_ID = 2
FLUTTER_LOG = "/tmp/frost_voting_ui_flutter.log"
# Six notes: five fill the first bundle, the sixth makes a second one.
NOTES = 6
NOTE_VALUE = "0.25"
# What each member's funding account gets again after the DKG, for the
# signing messages of two bundles.
GAS = "0.01"


@pytest.mark.dkg_ui
@pytest.mark.asyncio
async def test_frost_group_votes_with_app_member(
    graphql_url, rpc_url, seed, zkool_binary, gql_client_factory
):
    """A 3-of-3 group votes; the app co-signs every delegation bundle."""
    if not seed:
        pytest.skip("SEED not set")
    if not os.path.exists(zkool_binary):
        pytest.skip(f"zkool_graphql binary not found at {zkool_binary}")
    for binary in ("svoted", "nf-server", "voting-config"):
        if not os.path.exists(os.path.join(REPO_ROOT, "tools", "voting", binary)):
            pytest.skip(f"tools/voting/{binary} missing: see .claude/skills/voting-stack/SKILL.md")
    docs_dir = app_documents_dir()
    if not os.path.isdir(docs_dir):
        pytest.skip(f"app documents directory {docs_dir} not found")
    if shutil.which(os.getenv("FLUTTER_BIN", "flutter")) is None:
        pytest.skip("flutter not on PATH")

    ui_db_path = os.path.join(docs_dir, "regtest_frost_voting_ui.db")
    rendezvous = Rendezvous(os.path.join(docs_dir, "dkg_ui_rendezvous"))
    files_dir = os.path.join(rendezvous.dir, "files")

    participants: list[DkgParticipant] = []
    funder = None
    flutter = None
    miner = None
    saved_ca_env = os.environ.get("ZKOOL_EXTRA_ROOT_CERT_PATH")

    async def mine_and_wait(blocks: int = 1):
        client = await participants[0].get_client()
        height = await get_current_height(client)
        await mine_blocks(rpc_url, blocks)
        await wait_for_blocks(client, height, blocks)

    try:
        await kill_existing_zkool_processes()
        rendezvous.setup()
        os.makedirs(files_dir)
        for stale in (ui_db_path, FLUTTER_LOG):
            if os.path.exists(stale):
                os.remove(stale)
        # The servers trust the stack's throwaway CA from their start. The
        # app needs nothing from the voting servers: a member only signs.
        os.environ["ZKOOL_EXTRA_ROOT_CERT_PATH"] = stack("ca").strip()

        print("=== Step 1: Start the funding instance and the headless peers ===")
        funder = DkgParticipant(DEFAULT_PORT, "/tmp/regtest_frost_voting_ui_default.db", LWD_URL)
        funder.start(zkool_binary)
        await asyncio.sleep(2)
        for i in range(2, N + 1):
            participant = DkgParticipant(
                PORT_BASE + i - 2, f"/tmp/regtest_frost_voting_ui_{i}.db", LWD_URL, id=i
            )
            participant.start(zkool_binary)
            participants.append(participant)
            print(f"Started participant {i} on port {participant.port}")
            await asyncio.sleep(2)

        print("\n=== Step 2: Create the funded wallet ===")
        async with gql_client_factory(graphql_url) as client:
            result = await client.execute_async(
                GraphQLRequest(CREATE_ACCOUNT, variable_values={"name": "Main", "key": seed})
            )
            main_wallet = int(result["createAccount"])
            await client.execute_async(
                GraphQLRequest(SYNC_MUTATION, variable_values={"account": main_wallet})
            )

        async def pay(recipients: list[dict]):
            async with gql_client_factory(graphql_url) as client:
                await client.execute_async(
                    GraphQLRequest(SYNC_MUTATION, variable_values={"account": main_wallet})
                )
                await client.execute_async(
                    GraphQLRequest(
                        PAY, variable_values={"account": main_wallet, "recipients": recipients}
                    )
                )

        print("\n=== Step 3: Initialize DKG on the headless peers ===")
        for participant in participants:
            result = await participant.execute(
                GraphQLRequest(CREATE_ACCOUNT, variable_values={"name": "DKG-Fund", "key": ""})
            )
            participant.funding_account = int(result["createAccount"])
            result = await participant.execute(
                GraphQLRequest(
                    ADDRESS_QUERY, variable_values={"account": participant.funding_account}
                )
            )
            participant.funding_address = result["addressByAccount"]["ironwood"]
            result = await participant.execute(
                GraphQLRequest(
                    DKG_START,
                    variable_values={
                        "name": f"{DKG_NAME_PREFIX}-{participant.id}",
                        "t": T,
                        "n": N,
                        "funding": participant.funding_account,
                        "id": participant.id,
                    },
                )
            )
            participant.dkg_address = result["dkgStart"]

        print("\n=== Step 4: Launch the Flutter integration test ===")
        rendezvous.write_config(
            db_path=ui_db_path,
            lwd=LWD_URL,
            n=N,
            t=T,
            my_id=1,
            coordinator=COORDINATOR_ID,
            name=f"{DKG_NAME_PREFIX}-1",
        )
        flutter = await launch_flutter_test(
            "frost_voting_member_ui_test.dart", rendezvous, FLUTTER_LOG
        )

        print("\n=== Step 5: Fund every participant ===")
        ui_funding_address = await rendezvous.poll_ui(
            "funding_address", timeout=2400, process=flutter
        )
        funding_addresses = [ui_funding_address] + [p.funding_address for p in participants]
        await pay([{"address": a, "amount": "0.01"} for a in funding_addresses])
        await mine_and_wait(5)
        for participant in participants:
            await participant.execute(
                GraphQLRequest(
                    SYNC_MUTATION, variable_values={"account": participant.funding_account}
                )
            )

        print("\n=== Step 6: Exchange DKG addresses and run the DKG ===")
        ui_dkg_address = await rendezvous.poll_ui("dkg_address", timeout=900, process=flutter)
        all_addresses = {1: ui_dkg_address}
        all_addresses.update({p.id: p.dkg_address for p in participants})
        for participant in participants:
            for other_id, address in all_addresses.items():
                if other_id == participant.id:
                    continue
                await participant.execute(
                    GraphQLRequest(
                        DKG_SET_ADDRESS, variable_values={"id": other_id, "address": address}
                    )
                )
        rendezvous.write_peers({p.id: p.dkg_address for p in participants})

        miner = asyncio.create_task(demand_miner(rpc_url))
        for participant in participants:
            await participant.execute(GraphQLRequest(DO_DKG))

        shared_address = await rendezvous.poll_ui("shared_address", timeout=1800, process=flutter)
        print(f"Shared FROST address: {shared_address}")

        elapsed = 0
        while elapsed < PEER_COMPLETION_TIMEOUT:
            if all(p.get_frost_account_id() for p in participants):
                break
            await asyncio.sleep(10)
            elapsed += 10
        else:
            pytest.fail("the headless peers did not complete the DKG")
        for participant in participants:
            participant.frost_account = participant.get_frost_account_id()
            result = await participant.execute(
                GraphQLRequest(
                    ADDRESS_QUERY, variable_values={"account": participant.frost_account}
                )
            )
            assert result["addressByAccount"]["ironwood"] == shared_address
        miner.cancel()
        await asyncio.gather(miner, return_exceptions=True)
        miner = None
        coordinator = next(p for p in participants if p.id == COORDINATOR_ID)

        print(f"\n=== Step 7: {NOTES} notes to the group, gas for its messages ===")
        await pay([{"address": a, "amount": GAS} for a in funding_addresses])
        await mine_and_wait()
        for _ in range(NOTES):
            await pay([{"address": shared_address, "amount": NOTE_VALUE}])
            await mine_and_wait()

        print("\n=== Step 8: A round on a snapshot past the funding ===")
        client = await participants[0].get_client()
        height = await get_current_height(client)
        snapshot = (height // 10 + 1) * 10
        await mine_and_wait(snapshot - height)
        stack(
            "up",
            "--snapshot",
            str(snapshot),
            "--title",
            ROUND_TITLE,
            "--duration",
            str(VOTE_DURATION),
        )
        env = stack_env()
        print(f'Round "{ROUND_TITLE}" at snapshot {snapshot}')
        await coordinator.execute(
            GraphQLRequest(SET_CONFIG, variable_values={"url": env["VOTING_CONFIG_URL"]})
        )
        await coordinator.execute(
            GraphQLRequest(SYNC_MUTATION, variable_values={"account": coordinator.frost_account})
        )
        rounds = (
            await coordinator.execute(
                GraphQLRequest(ROUNDS, variable_values={"account": coordinator.frost_account})
            )
        )["votingRounds"]
        round_ = next(r for r in rounds if r["title"] == ROUND_TITLE)
        round_id = round_["roundId"]
        selections = [
            {"proposalId": p["proposalId"], "choice": i % len(p["options"])}
            for i, p in enumerate(round_["proposals"])
        ]
        variables = {"account": coordinator.frost_account, "round": round_id}

        async def status():
            return (await coordinator.execute(GraphQLRequest(STATUS, variable_values=variables)))[
                "votingSubmissionStatus"
            ]

        print("\n=== Step 9: The coordinator votes; the run waits for the group ===")
        result = await coordinator.execute(
            GraphQLRequest(SUBMIT, variable_values={**variables, "selections": selections})
        )
        assert result["submitVote"]["failures"] == []

        async def stopped():
            s = await status()
            return s if not s["running"] else None

        s = await until(stopped, "the run to stop for the delegation signatures")
        print(f"Run stopped: {s}")
        assert s["quiescence"].startswith("needs_delegation_signatures"), s
        assert s["failures"] == [], s

        print("\n=== Step 10: The group signs the delegation, the app on every bundle ===")
        bundles = (await coordinator.execute(GraphQLRequest(PREPARE, variable_values=variables)))[
            "prepareVotingDelegation"
        ]
        print(f"Bundles: {[(b['bundleIndex'], b['weight'], b['signingState']) for b in bundles]}")
        assert len(bundles) == 2, bundles
        assert all(b["signingState"] == "pending" and b["pczt"] for b in bundles), bundles
        # Each request as the file a member would be sent.
        requests = []
        for b in bundles:
            path = os.path.join(files_dir, f"delegation-{b['bundleIndex']}.bin")
            with open(path, "wb") as f:
                f.write(bytes.fromhex(b["pczt"]))
            requests.append({"file": path, "weight": b["weight"]})
        miner = asyncio.create_task(demand_miner(rpc_url, idle_fallback=20))
        started = (
            await coordinator.execute(
                GraphQLRequest(
                    SIGN_DELEGATION,
                    variable_values={**variables, "funding": coordinator.funding_account},
                )
            )
        )["signVotingDelegation"]
        assert started == 0
        rendezvous.write_orchestrator(round=ROUND_TITLE, requests=requests)
        others = [p for p in participants if p is not coordinator]
        await asyncio.gather(*(sign_every_bundle(p, bundles) for p in others))
        await rendezvous.poll_ui("signed", timeout=1800, process=flutter)

        async def signed():
            requests = (
                await coordinator.execute(GraphQLRequest(REQUESTS, variable_values=variables))
            )["votingDelegationRequests"]
            states = [r["signingState"] for r in requests]
            print(f"Bundle states: {states}")
            return all(state == "signed" for state in states)

        await until(signed, "the group to sign every bundle", interval=10)
        returncode = await asyncio.wait_for(flutter.wait(), timeout=300)
        assert returncode == 0, f"flutter test failed with {returncode}, see {FLUTTER_LOG}"

        print("\n=== Step 11: The run resumes and casts the ballot ===")

        async def cast():
            s = await status()
            print(f"Run: {s}")
            assert s["failures"] == [], s
            return (
                not s["running"]
                and s["totalProposals"] > 0
                and s["completedProposals"] == s["totalProposals"]
                and s["sharesTotal"] > 0
                and s["sharesConfirmed"] == s["sharesTotal"]
            )

        await until(cast, "the ballot to be cast and its shares confirmed", interval=10)
        print("\n=== ✅ The app co-signed; the ballot is cast, its shares confirmed ===")

    except Exception:
        dump_server_log(FLUTTER_LOG, "FLUTTER TEST LOG")
        for participant in participants:
            dump_server_log(f"/tmp/graphql_{participant.port}.log", f"PARTICIPANT {participant.id}")
        raise

    finally:
        if miner is not None:
            miner.cancel()
            await asyncio.gather(miner, return_exceptions=True)
        if flutter is not None and flutter.returncode is None:
            flutter.terminate()
            with contextlib.suppress(asyncio.TimeoutError):
                await asyncio.wait_for(flutter.wait(), timeout=30)
        if saved_ca_env is None:
            os.environ.pop("ZKOOL_EXTRA_ROOT_CERT_PATH", None)
        else:
            os.environ["ZKOOL_EXTRA_ROOT_CERT_PATH"] = saved_ca_env
        for participant in participants:
            await participant.stop()
        if funder:
            await funder.stop()
        rendezvous.cleanup()
        if os.path.exists(ui_db_path):
            os.remove(ui_db_path)
