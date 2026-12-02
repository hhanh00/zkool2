/// Integration test: a Sapling to Ironwood note migration, through the app.
///
/// A fixed seed is restored and synced. Its Note Migration entry opens the
/// migrate page with no pool chosen; the test picks Sapling → Ironwood, the
/// fastest speed, and starts. The run splits the Sapling notes into a
/// standard denomination, hops it to Ironwood, and waits for the hop to
/// confirm before the page reports the migration complete (#1703). The
/// wallet autosyncs on every block, as the migration needs.
/// `tests/tests/test_migration_ui.py` owns the chain, the funding and the
/// independent check of where the funds ended up.
library;

import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:zkool/main.dart';
import 'package:zkool/router.dart';
import 'package:zkool/src/rust/api/sync.dart';
import 'package:zkool/store.dart';

import 'support.dart';

const _name = "Migrate";

/// crate::migrate::min_sd at 1_000 zats per logical action: what is left
/// below this stays in the source.
final _minSd = BigInt.from(100000);

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  // ignore: avoid_print
  debugPrint = (String? message, {int? wrapWidth}) => print(message ?? "");

  testWidgets("Sapling notes migrate to Ironwood through the pool picker", (tester) async {
    final docsDir = await appDocumentsDir();
    final rendezvous = Rendezvous.fromEnvironment(docsDir);
    expect(rendezvous.dir.existsSync(), isTrue,
        reason: "rendezvous dir ${rendezvous.dir.path} missing — "
            "start this test from test_migration_ui.py",);

    final config = rendezvous.readConfig();
    final dbPath = config["db_path"] as String;
    final mnemonic = config["mnemonic"] as String;
    final sapling = zecToZat(config["sapling"] as String);
    final smallest = zecToZat(config["smallest"] as String);
    expect(dbPath, contains("regtest"));

    final prefs = SharedPreferencesAsync();
    final savedPrefs = await SavedPrefs.forceTestValues(prefs);

    void phase(String name) {
      debugPrint("[migration-ui] phase: $name");
      rendezvous.publish("phase", name);
    }

    // A failure's last log lines can be lost; the rendezvous file survives.
    void step(String what) {
      debugPrint("[migration-ui] step: $what");
      rendezvous.publish("step", what);
    }

    try {
      // Migration only builds a hop once autosync has taken the wallet to
      // an anchor block, and it refuses to start with autosync off.
      await tester.runAsync(() async {
        await openTestWallet(
          dbPath: dbPath,
          lwd: config["lwd"] as String,
          docsDir: docsDir.path,
          props: {"sync_interval": "1"},
        );
      });

      final appRouter = router(true, false, initialLocation: "/accounts");
      await tester.pumpWidget(ZkoolApp(router: appRouter));
      await tester.pump(const Duration(seconds: 1));
      final container = ProviderScope.containerOf(tester.element(find.byType(MaterialApp)));
      await primeProviders(tester, container);
      // The splash starts the height stream and autosync at launch.
      unawaited(container.read(synchronizerProvider.notifier).autoSync());

      // ── Restore the funded seed ──────────────────────────────────────────
      phase("import");
      await importKey(tester, appRouter, name: _name, key: mnemonic, birth: "1");
      final id = (await tester.runAsync(() => accountIds()))![_name]!;
      step("Sapling balance");
      await _waitForPool(tester, id, pool: 1, atLeast: sapling);
      final ironwoodBefore = (await _pools(tester, id))[3];

      // ── Pick the pools and start ─────────────────────────────────────────
      phase("migrate");
      // The chain moves from here on: earlier, a sync on every block keeps
      // the restored account's sync button hidden.
      rendezvous.publish("mine", "on");
      appRouter.go(accountRoute("/", id));
      await waitForAccountView(tester, _name);
      await openMenuItem(tester, "Note Migration");
      await pumpUntil(tester, () => find.byKey(const Key("migrate_source")).evaluate().isNotEmpty,
          timeout: shortTimeout, what: "the pool pickers",);
      expect(find.text("Note Migration"), findsWidgets, reason: "no pair is chosen on opening");
      await _choose(tester, "migrate_source", "Sap");
      await _choose(tester, "migrate_destination", "Iwd");
      expect(find.text("Sapling to Ironwood Migration"), findsOneWidget);
      // The forecast of the run; the seed carries earlier runs' change, so
      // only its shape is checked.
      await pumpUntil(tester, () => find.byKey(const Key("migrate_estimate")).evaluate().isNotEmpty,
          timeout: shortTimeout, what: "the fee estimate",);
      expect(find.textContaining(RegExp(r"^Fees \(1 split, \d+ hops?\)$")), findsOneWidget);
      expect(find.text("To Ironwood"), findsOneWidget);
      // Ultra Fast: a minute between steps on average.
      await tester.drag(find.byType(Slider), const Offset(-2000, 0));
      await pumpFor(tester, const Duration(seconds: 1));
      expect(find.text("Ultra Fast"), findsWidgets);
      // ensureVisible scrolls without laying out: pump before tapping, or the
      // tap lands where the button was before the scroll.
      await tester.ensureVisible(find.text("Start Migration"));
      await pumpFor(tester, const Duration(milliseconds: 500));
      await tester.tap(find.text("Start Migration"));
      await pumpUntil(tester, () => find.byKey(const Key("migrate_source")).evaluate().isEmpty,
          timeout: shortTimeout, what: "the migration to start",);

      // ── Run until the page reports it complete ───────────────────────────
      step("running");
      final deadline = DateTime.now().add(const Duration(minutes: 28));
      var shown = "";
      while (find.text("Migration Complete").evaluate().isEmpty) {
        if (find.text("Migration Stopped").evaluate().isNotEmpty) {
          fail("the migration stopped: ${visibleTexts().join(" | ")}");
        }
        if (DateTime.now().isAfter(deadline)) {
          fail("the migration did not complete: ${visibleTexts().join(" | ")}");
        }
        final now = visibleTexts(limit: 12).join(" | ");
        if (now != shown) {
          shown = now;
          step("running: $now");
        }
        await pumpFor(tester, const Duration(seconds: 2));
      }
      expect(find.text("All notes have been migrated to Ironwood."), findsOneWidget);

      // Complete only once the hop confirmed, so Ironwood already holds it.
      step("Ironwood balance");
      final after = await _pools(tester, id);
      debugPrint("[migration-ui] pools after: $after");
      expect(after[3], greaterThanOrEqualTo(ironwoodBefore + smallest), reason: "the hop reached Ironwood");
      expect(after[1], lessThan(_minSd), reason: "nothing worth splitting is left in Sapling");
      await tester.tap(find.text("Done").last);
      await pumpFor(tester, const Duration(seconds: 1));

      phase("done");
      rendezvous.publish("done", "true");
      await pumpFor(tester, const Duration(seconds: 3));
    } finally {
      await savedPrefs.restore(prefs);
    }
  }, timeout: const Timeout(Duration(minutes: 40)));
}

/// Taps the segment labelled [label] of the pool picker keyed [key].
Future<void> _choose(WidgetTester tester, String key, String label) async {
  final segment = find.descendant(of: find.byKey(Key(key)), matching: find.text(label));
  await tester.ensureVisible(segment);
  await pumpFor(tester, const Duration(milliseconds: 500));
  await tester.tap(segment);
  await pumpFor(tester, const Duration(seconds: 1));
}

/// The account's balance by pool: transparent, Sapling, Orchard, Ironwood.
Future<List<BigInt>> _pools(WidgetTester tester, int id) async {
  final PoolBalance b = (await tester.runAsync(() => balance(account: id, c: coinContext.coin)))!;
  return b.field0.toList();
}

/// Waits until [pool] holds at least [atLeast], syncing now and then.
Future<void> _waitForPool(WidgetTester tester, int id, {required int pool, required BigInt atLeast}) async {
  final deadline = DateTime.now().add(chainTimeout);
  var polls = 0;
  var pools = <BigInt>[];
  while (DateTime.now().isBefore(deadline)) {
    pools = await _pools(tester, id);
    if (pools[pool] >= atLeast) return;
    if (polls++ % 6 == 5) await tapTooltip(tester, "Sync this account");
    await pumpFor(tester, const Duration(seconds: 5));
  }
  fail("pool $pool holds ${pools[pool]}, wanted at least $atLeast");
}
