"""A FROST group votes (#1341): the group signs the voting delegation.

The 4-of-4 group of test_dkg holds six Ironwood notes at the snapshot, so
its delegation has two bundles. Participant #2 coordinates: it submits the
ballot, the round run stops for the delegation signatures, it prepares one
signing request per bundle and starts the first signing session, and each
session starts the next. The other members sign every request with
frostSign. Once the last bundle is signed the server resumes the run, which
casts the ballot.

The voting services come from tests/tools/voting_stack.sh, which needs the
binaries its skill describes (.claude/skills/voting-stack/SKILL.md); the
test is skipped without them. It brings the stack up on a snapshot past the
group's funding and leaves it up afterwards.

Run it after test_dkg, on a regtest chain with the SEED wallet funded:

    .venv/bin/python -m pytest tests/test_dkg.py tests/test_frost_voting.py -v -s
"""

import asyncio
import contextlib
import os
import subprocess

import pytest
from dkg import DkgParticipant, demand_miner, wait_ready
from gql import GraphQLRequest, gql
from gql.transport.exceptions import TransportQueryError
from test_key_import import create
from utils import get_current_height, kill_existing_zkool_processes, mine_blocks, wait_for_blocks

N = 4
COORDINATOR = 2
DEFAULT_PORT = 8000
PORT_BASE = 8001
LWD_URL = "http://localhost:8137"
TOOLS = os.path.join(os.path.dirname(__file__), "..", "tools")
VOTING_STACK = os.path.join(TOOLS, "voting_stack.sh")
REPO_ROOT = os.path.abspath(os.path.join(TOOLS, "..", ".."))
ROUND_TITLE = "FROST Group Poll"
# Six notes: five fill the first bundle, the sixth makes a second one.
NOTES = 6
NOTE_VALUE = "0.25"
# Long enough to sign two bundles and cast; the helper shares are not waited on.
VOTE_DURATION = 1800
TIMEOUT = 1500

SYNC = gql("mutation ($account: Int!) { synchronizeAccount(idAccount: $account) }")
ADDRESS = gql("query ($account: Int!) { addressByAccount(idAccount: $account) { ironwood } }")
PAY = gql(
    """
    mutation ($account: Int!, $recipients: [Recipient!]!) {
        pay(idAccount: $account, payment: {recipients: $recipients})
    }
    """
)
SET_CONFIG = gql("mutation ($url: String!) { setVotingConfigUrl(url: $url) }")
ROUNDS = gql(
    """
    query ($account: Int!) {
        votingRounds(idAccount: $account) { roundId title proposals { proposalId options } }
    }
    """
)
SUBMIT = gql(
    """
    mutation ($account: Int!, $round: String!, $selections: [VotingSelectionInput!]!) {
        submitVote(idAccount: $account, roundId: $round, selections: $selections) { failures }
    }
    """
)
STATUS = gql(
    """
    query ($account: Int!, $round: String!) {
        votingSubmissionStatus(idAccount: $account, roundId: $round) {
            phase running completedProposals totalProposals sharesConfirmed sharesTotal
            quiescence failures
        }
    }
    """
)
PREPARE = gql(
    """
    mutation ($account: Int!, $round: String!) {
        prepareVotingDelegation(idAccount: $account, roundId: $round) {
            bundleIndex weight signingState pczt
        }
    }
    """
)
REQUESTS = gql(
    """
    query ($account: Int!, $round: String!) {
        votingDelegationRequests(idAccount: $account, roundId: $round) {
            bundleIndex signingState
        }
    }
    """
)
SIGN_DELEGATION = gql(
    """
    mutation ($account: Int!, $round: String!, $funding: Int!) {
        signVotingDelegation(idAccount: $account, roundId: $round, messageAccount: $funding)
    }
    """
)
FROST_SIGN = gql(
    """
    mutation ($account: Int!, $coordinator: Int!, $funding: Int!, $pczt: String!) {
        frostSign(idAccount: $account, idCoordinator: $coordinator, messageAccount: $funding, pczt: $pczt)
    }
    """
)


class SharesUndelivered(Exception):
    """The run stopped with shares the helpers never received (#1726)."""


def stack_env() -> dict[str, str]:
    """What tests/tools/voting_stack.sh wrote for its clients."""
    values = {}
    with open(os.path.join(REPO_ROOT, "data", "voting", "voting.env")) as f:
        for line in f:
            key, _, value = line.strip().partition("=")
            values[key] = value.strip("'")
    return values


def stack(*args) -> str:
    return subprocess.run(
        [VOTING_STACK, *args], check=True, capture_output=True, text=True, cwd=REPO_ROOT
    ).stdout


async def until(condition, what: str, timeout: int = TIMEOUT, interval: int = 5):
    """Polls `condition` until it returns a truthy value, which is returned."""
    for _ in range(timeout // interval):
        value = await condition()
        if value:
            return value
        await asyncio.sleep(interval)
    raise TimeoutError(f"timed out waiting for {what}")


async def sign_every_bundle(member: DkgParticipant, bundles: list[dict]):
    """A member signs the requests one at a time: a wallet has one signing
    session, so the next starts once the member's part of the last is done."""
    for bundle in bundles:

        async def started():
            try:
                await member.execute(
                    GraphQLRequest(
                        FROST_SIGN,
                        variable_values={
                            "account": member.frost_account,
                            "coordinator": COORDINATOR,
                            "funding": member.funding_account,
                            "pczt": bundle["pczt"],
                        },
                    )
                )
                return True
            except TransportQueryError as e:
                if "signing session is in progress" in str(e):
                    return False
                raise

        await until(started, f"member #{member.id} to start bundle {bundle['bundleIndex']}")
        print(f"Member #{member.id} signs bundle {bundle['bundleIndex']}")


@pytest.mark.xfail(
    reason="#1726: the run stops with HelperDeliveryIncomplete and never sends the remaining shares",
    raises=SharesUndelivered,
    strict=True,
)
@pytest.mark.asyncio
async def test_frost_group_votes(rpc_url, seed, zkool_binary):
    if not seed:
        pytest.skip("SEED not set")
    if not os.path.exists(zkool_binary):
        pytest.skip(f"zkool_graphql binary not found at {zkool_binary}")
    for binary in ("svoted", "nf-server", "voting-config"):
        if not os.path.exists(os.path.join(REPO_ROOT, "tools", "voting", binary)):
            pytest.skip(f"tools/voting/{binary} missing: see .claude/skills/voting-stack/SKILL.md")
    for i in range(1, N + 1):
        if not DkgParticipant(0, f"/tmp/regtest_dkg_test_{i}.db", "").get_frost_account_id():
            pytest.skip("DKG not completed. Run test_dkg first to create the group.")

    funder = DkgParticipant(DEFAULT_PORT, "/tmp/regtest_frost_voting_funder.db", LWD_URL)
    members = [
        DkgParticipant(PORT_BASE + i - 1, f"/tmp/regtest_dkg_test_{i}.db", LWD_URL, id=i)
        for i in range(1, N + 1)
    ]
    coordinator = members[COORDINATOR - 1]
    miner = None
    saved_ca_env = os.environ.get("ZKOOL_EXTRA_ROOT_CERT_PATH")

    async def mine_and_wait(blocks: int = 1):
        client = await funder.get_client()
        height = await get_current_height(client)
        await mine_blocks(rpc_url, blocks)
        await wait_for_blocks(client, height, blocks)

    try:
        await kill_existing_zkool_processes()
        # The servers trust the stack's throwaway CA from their start.
        os.environ["ZKOOL_EXTRA_ROOT_CERT_PATH"] = stack("ca").strip()

        print("=== Step 1: The funder and the group's members ===")
        funder.start(zkool_binary)
        await wait_ready(funder)
        main = await create(funder, "Main", seed)
        await funder.execute(GraphQLRequest(SYNC, variable_values={"account": main}))
        for member in members:
            member.start(zkool_binary, remove_db=False)
            await wait_ready(member)
            member.frost_account = member.get_frost_account_id()
            member.funding_account = member.get_funding_account_id()
        group_address = (
            await coordinator.execute(
                GraphQLRequest(ADDRESS, variable_values={"account": coordinator.frost_account})
            )
        )["addressByAccount"]["ironwood"]

        print(f"\n=== Step 2: {NOTES} notes to the group, gas for its messages ===")
        funding_addresses = []
        for member in members:
            result = await member.execute(
                GraphQLRequest(ADDRESS, variable_values={"account": member.funding_account})
            )
            funding_addresses.append(result["addressByAccount"]["ironwood"])
        await funder.execute(
            GraphQLRequest(
                PAY,
                variable_values={
                    "account": main,
                    "recipients": [{"address": a, "amount": "0.01"} for a in funding_addresses],
                },
            )
        )
        await mine_and_wait()
        for _ in range(NOTES):
            await funder.execute(GraphQLRequest(SYNC, variable_values={"account": main}))
            await funder.execute(
                GraphQLRequest(
                    PAY,
                    variable_values={
                        "account": main,
                        "recipients": [{"address": group_address, "amount": NOTE_VALUE}],
                    },
                )
            )
            await mine_and_wait()

        print("\n=== Step 3: A round on a snapshot past the funding ===")
        client = await funder.get_client()
        height = await get_current_height(client)
        snapshot = (height // 10 + 1) * 10
        await mine_and_wait(snapshot - height)
        stack("up", "--snapshot", str(snapshot), "--title", ROUND_TITLE, "--duration", str(VOTE_DURATION))
        env = stack_env()
        print(f"Round \"{ROUND_TITLE}\" at snapshot {snapshot}")
        await coordinator.execute(
            GraphQLRequest(SET_CONFIG, variable_values={"url": env["VOTING_CONFIG_URL"]})
        )
        await coordinator.execute(
            GraphQLRequest(SYNC, variable_values={"account": coordinator.frost_account})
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

        print("\n=== Step 4: The coordinator votes; the run waits for the group ===")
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

        print("\n=== Step 5: The group signs the delegation, bundle by bundle ===")
        bundles = (await coordinator.execute(GraphQLRequest(PREPARE, variable_values=variables)))[
            "prepareVotingDelegation"
        ]
        print(f"Bundles: {[(b['bundleIndex'], b['weight'], b['signingState']) for b in bundles]}")
        assert len(bundles) == 2, bundles
        assert all(b["signingState"] == "pending" and b["pczt"] for b in bundles), bundles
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
        await asyncio.gather(
            *(sign_every_bundle(m, bundles) for m in members if m is not coordinator)
        )

        async def signed():
            requests = (
                await coordinator.execute(GraphQLRequest(REQUESTS, variable_values=variables))
            )["votingDelegationRequests"]
            states = [r["signingState"] for r in requests]
            print(f"Bundle states: {states}")
            return all(state == "signed" for state in states)

        await until(signed, "the group to sign every bundle", interval=10)

        print("\n=== Step 6: The run resumes and casts the ballot ===")

        async def cast():
            s = await status()
            print(f"Run: {s}")
            if s["failures"] and all(f.startswith("HelperDeliveryIncomplete") for f in s["failures"]):
                raise SharesUndelivered(s)
            assert s["failures"] == [], s
            return (
                not s["running"]
                and s["totalProposals"] > 0
                and s["completedProposals"] == s["totalProposals"]
                and s["sharesTotal"] > 0
                and s["sharesConfirmed"] == s["sharesTotal"]
            )

        await until(cast, "the ballot to be cast and its shares confirmed", interval=10)
        print("\n=== ✅ The group's delegation is signed, its ballot cast, its shares confirmed ===")
    finally:
        if miner is not None:
            miner.cancel()
            with contextlib.suppress(asyncio.CancelledError):
                await miner
        if saved_ca_env is None:
            os.environ.pop("ZKOOL_EXTRA_ROOT_CERT_PATH", None)
        else:
            os.environ["ZKOOL_EXTRA_ROOT_CERT_PATH"] = saved_ca_env
        for member in members:
            await member.stop()
        await funder.stop()
