/// A FROST group member co-signs a voting delegation through the Flutter UI.
///
/// Mirrors `frost_ui_test.dart` up to the shared key. Then the headless
/// coordinator (`tests/tests/test_frost_voting_ui.py`) votes, and its round
/// run stops for the group's delegation signatures. The orchestrator hands
/// over one request file per bundle; for each, the app loads it on the send
/// page, checks the delegation page states the round and the bundle's weight,
/// and co-signs it through /frost1 and /frost2.
library;

import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:zkool/main.dart';
import 'package:zkool/pages/tx.dart';
import 'package:zkool/router.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart';

import 'support.dart';

const _completed = "Signing completed";
// A delegation's popup: the coordinator keeps the signature, nothing is broadcast.
const _completedPopup = "Your signature share is on chain. The coordinator puts the group's signature together "
    "and keeps it for the vote: nothing is broadcast.";

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  // ignore: avoid_print
  debugPrint = (String? message, {int? wrapWidth}) => print(message ?? "");

  testWidgets("FROST member co-signs a voting delegation through the Flutter UI", (tester) async {
    final docsDir = await appDocumentsDir();
    final rendezvous = Rendezvous.fromEnvironment(docsDir);
    expect(rendezvous.dir.existsSync(), isTrue,
        reason: "rendezvous dir ${rendezvous.dir.path} missing — "
            "start this test from test_frost_voting_ui.py",);

    final config = rendezvous.readConfig();
    final dbPath = config["db_path"] as String;
    final myId = config["my_id"] as int;
    final coordinator = config["coordinator"] as int;
    final name = config["name"] as String;
    expect(dbPath, contains("regtest"));
    expect(coordinator, isNot(myId), reason: "this test drives a member, not the coordinator");

    final prefs = SharedPreferencesAsync();
    final savedPrefs = await SavedPrefs.forceTestValues(prefs);
    // The requests arrive as files: the open dialog hands out the ones the
    // orchestrator wrote.
    final picker = FakeFileDialogs(Directory("${rendezvous.dir.path}/files"));
    fileDialogs = picker;

    try {
      // ── Phase 1: DKG, to be a member of the group ─────────────────────────
      await tester.runAsync(() async {
        final account = await setUpTestWallet(
          dbPath: dbPath,
          lwd: config["lwd"] as String,
          docsDir: docsDir.path,
        );
        final addresses = await getAddresses(uaPools: 6, account: account, c: coinContext.coin);
        debugPrint("[dkg-ui] funding account $account address ${addresses.oaddr}");
        rendezvous.publish("funding_address", addresses.oaddr!);
      });

      final appRouter = router(true, false, initialLocation: "/dkg1");
      await tester.pumpWidget(ZkoolApp(router: appRouter));
      await tester.pump(const Duration(seconds: 1));

      final container = ProviderScope.containerOf(tester.element(find.byType(MaterialApp)));
      await primeProviders(tester, container);

      final sharedAddress = await driveDkg(
        tester,
        rendezvous,
        name: name,
        n: config["n"] as int,
        t: config["t"] as int,
        myId: myId,
      );
      rendezvous.publish("shared_address", sharedAddress);

      // Leave the DKG page so its protocol driver is cancelled (see
      // frost_ui_test.dart).
      appRouter.go("/accounts");
      await pumpFor(tester, const Duration(seconds: 2));

      container.invalidate(getAccountsProvider);
      final frostAccountId = (await tester.runAsync(() async {
        final accounts = await container.read(getAccountsProvider.future);
        return accounts
            .firstWhere(
              (a) => a.name == name,
              orElse: () => throw StateError("no FROST account named $name after the DKG"),
            )
            .id;
      }))!;
      debugPrint("[dkg-ui] FROST account $frostAccountId");

      // ── Phase 2: the coordinator votes and sends the requests ─────────────
      Map<String, dynamic>? fromOrchestrator;
      await pumpUntil(
        tester,
        () {
          fromOrchestrator = rendezvous.readOrchestrator();
          return fromOrchestrator?["requests"] != null;
        },
        timeout: const Duration(minutes: 30),
        what: "the delegation requests from the coordinator",
      );
      final round = fromOrchestrator!["round"] as String;
      final requests = (fromOrchestrator!["requests"] as List).cast<Map<String, dynamic>>();
      debugPrint("[dkg-ui] ${requests.length} delegation requests for $round");

      // ── Phase 3: co-sign each request, one after the other ────────────────
      for (final (i, request) in requests.indexed) {
        final weight = BigInt.parse(request["weight"] as String);
        appRouter.go(accountRoute("/", frostAccountId));
        await waitForAccountView(tester, name);

        await tapTooltip(tester, "Send funds to one or many addresses");
        await pumpUntil(tester, () => find.byTooltip("Load an unsigned transaction").evaluate().isNotEmpty,
            timeout: shortTimeout, what: "the send page",);
        picker.picks.add(request["file"] as String);
        await tapTooltip(tester, "Load an unsigned transaction");

        // The delegation page, not the payment one: what the signature
        // authorizes, and no way to send it.
        await pumpUntil(tester, () => find.byType(TxPage).evaluate().isNotEmpty && find.text("Co-sign").evaluate().isNotEmpty,
            timeout: const Duration(minutes: 2), what: "the delegation page for request $i",);
        expect(find.text("Voting Delegation"), findsOneWidget);
        expect(find.text(name), findsOneWidget, reason: "the group account");
        expect(find.text(round), findsOneWidget, reason: "the round the memo names");
        expect(find.text("${zatToString(weight)} ZEC"), findsOneWidget, reason: "the bundle's weight");
        expect(find.textContaining("cannot be broadcast"), findsOneWidget);
        expect(find.byTooltip("Save the transaction for the group signers"), findsNothing);
        expect(find.byTooltip("Sign with the group and send"), findsNothing);
        await tester.tap(find.text("Co-sign"));
        await pumpFor(tester, const Duration(seconds: 1));

        await pumpUntil(
          tester,
          () => find.text("ID of the coordinator").evaluate().isNotEmpty,
          timeout: const Duration(minutes: 2),
          what: "FROST page 1 for request $i",
        );
        await selectDropdown(tester, "ID of the coordinator", "$coordinator");
        await selectDropdown(tester, "Funding Account for the FROST messages", "DKG-Fund");
        await tapNext(tester);
        await pumpUntil(
          tester,
          () => find.text("Frost Multi Party Signature").evaluate().isNotEmpty,
          timeout: const Duration(minutes: 2),
          what: "FROST page 2 for request $i",
        );

        // A member is done once its share is on chain: the coordinator
        // aggregates and keeps the signature.
        await awaitStatus(
          tester,
          rendezvous,
          readStatus: () {
            final found = find.byWidgetPredicate((w) => w is Text && _signingStatuses.contains(w.data)).evaluate();
            if (found.isEmpty) return "";
            return (found.first.widget as Text).data!;
          },
          isDone: (s) => s == _completed,
          timeout: const Duration(minutes: 20),
          what: "request $i to be co-signed",
        );
        await answerDialog(tester, _completedPopup, "Ok");
        debugPrint("[dkg-ui] request $i co-signed");
      }
      rendezvous.publish("signed", "${requests.length}");

      await pumpFor(tester, const Duration(seconds: 2));
    } finally {
      fileDialogs = const SystemFileDialogs();
      await savedPrefs.restore(prefs);
    }
  }, timeout: const Timeout(Duration(minutes: 90)));
}

/// The messages FrostPage2 shows while a member signs; used to pick the
/// status Text out of the page without matching the AppBar title or the
/// stepper labels.
const _signingStatuses = [
  "Waiting for our last message to be mined",
  "Waiting for other participants to send their commitments",
  "Sending our commitments to the coordinator",
  "Broadcasting the signing package to all participants",
  "Waiting for the signing package from the coordinator",
  "Sending our signature share to the coordinator",
  _completed,
];
