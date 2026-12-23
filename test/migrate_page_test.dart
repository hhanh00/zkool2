import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show Uint64List;
import 'package:flutter_test/flutter_test.dart';
import 'package:zkool/pages/migrate.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/migrate.dart';
import 'package:zkool/src/rust/api/sync.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/pool_select.dart';

// The migrate page asks which pool to move notes out of and into (#1703).
// It lists only pools the account can spend from and pairs the run accepts,
// starts with neither chosen, and keeps Start disabled until both are and
// the source holds an unlocked note.

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  /// Mirrors `PoolPair::unavailable` in rust/src/migrate/mod.rs, whose own
  /// tests pin the rule; here it only feeds the page.
  @override
  String? crateApiMigrateMigrationPairUnavailable({required int source, required int destination, required bool ironwoodActive, required bool saplingClosed}) {
    if (![source, destination].every((p) => p >= 1 && p <= 3)) return "not shielded";
    if (ironwoodActive && destination == 2 && source != destination) return "Orchard retired";
    if (saplingClosed && destination == 1 && source != destination) return "Sapling closed";
    if (!ironwoodActive && (source == 3 || destination == 3)) return "Ironwood not active";
    return null;
  }

  /// One split and two hops, or the split alone for a split-only run.
  @override
  Future<MigrationEstimate> crateApiMigrateEstimateMigration(
      {required int account, required int source, required int destination, required Coin c}) async {
    final splitOnly = source == destination;
    return MigrationEstimate(
      splits: 1,
      splitFees: BigInt.from(4000),
      hops: splitOnly ? 0 : 2,
      hopFees: BigInt.from(splitOnly ? 0 : 8000),
      moved: BigInt.from(splitOnly ? 0 : 200000),
      leftBehind: BigInt.from(38000),
    );
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Unlocked extends Lifecycle {
  @override
  Future<bool> build() async => false;
}

Account _account() => Account(
      coin: 0,
      id: 1,
      name: 'account',
      aindex: 0,
      dindex: 0,
      useInternal: true,
      birth: 100,
      folder: const Folder(id: 0, name: ''),
      position: 0,
      hidden: false,
      saved: true,
      enabled: true,
      internal: false,
      incomingOnly: false,
      fixedInternalChange: false,
      frost: false,
      hw: 0,
      height: 100,
      time: 0,
      balance: BigInt.zero,
    );

TxNote _note(int id, int pool, {int value = 200000, bool locked = false}) =>
    TxNote(id: id, pool: pool, height: 100, tx: id, scope: 0, value: BigInt.from(value), locked: locked, assetDisplay: 'ZEC');

/// Sapling, Orchard and Ironwood spending keys.
const _allKeys = 2 | 4 | 8;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() => RustLib.initMock(api: _Api()));
  tearDownAll(RustLib.dispose);

  Future<void> open(
    WidgetTester tester, {
    List<TxNote> notes = const [],
    int spendPools = _allKeys,
    bool ironwoodActive = true,
    bool saplingClosed = false,
    (int, int)? pair,
  }) async {
    await tester.binding.setSurfaceSize(const Size(800, 1600));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    await tester.pumpWidget(ProviderScope(
      overrides: [
        lifecycleProvider.overrideWith(_Unlocked.new),
        ironwoodActiveProvider.overrideWith((ref) async => ironwoodActive),
        saplingClosedProvider.overrideWith((ref) async => saplingClosed),
        accountSpendPoolsProvider(1).overrideWith((ref) async => spendPools),
        accountProvider(1).overrideWith((ref) async => AccountData(
              account: _account(),
              pool: 15,
              balance: PoolBalance(field0: Uint64List.fromList([0, 0, 0, 0])),
              transactions: [],
              memos: [],
              notes: notes,
              zsas: [],
            )),
      ],
      child: MaterialApp(home: MigratePage(account: 1, pair: pair)),
    ));
    await tester.pumpAndSettle();
  }

  SegmentedButton<Pool> picker(String key) =>
      find.descendant(of: find.byKey(Key(key)), matching: find.byType(SegmentedButton<Pool>)).evaluate().single.widget as SegmentedButton<Pool>;

  /// The pools a picker shows, and which of them can be chosen.
  Set<Pool> shown(String key) => picker(key).segments.map((s) => s.value).toSet();
  Set<Pool> choosable(String key) => picker(key).segments.where((s) => s.enabled).map((s) => s.value).toSet();

  Future<void> choose(WidgetTester tester, String key, String label) async {
    await tester.tap(find.descendant(of: find.byKey(Key(key)), matching: find.text(label)));
    await tester.pumpAndSettle();
  }

  ButtonStyleButton button(String label) =>
      find.ancestor(of: find.text(label), matching: find.byWidgetPredicate((w) => w is ButtonStyleButton)).evaluate().first.widget
          as ButtonStyleButton;
  bool enabled(String label) => button(label).onPressed != null;

  testWidgets('nothing is chosen at first and Start waits for a pair', (tester) async {
    await open(tester, notes: [_note(1, 1)]);
    expect(picker('migrate_source').selected, isEmpty);
    expect(picker('migrate_destination').selected, isEmpty);
    expect(find.text('Note Migration'), findsWidgets);
    expect(enabled('Start Migration'), isFalse);

    await choose(tester, 'migrate_source', 'Sap');
    expect(enabled('Start Migration'), isFalse, reason: 'no destination yet');
    await choose(tester, 'migrate_destination', 'Iwd');
    expect(find.text('Sapling to Ironwood Migration'), findsOneWidget);
    expect(enabled('Start Migration'), isTrue);
    expect(enabled('One Shot'), isTrue);
  });

  testWidgets('after Ironwood, Orchard takes only its own split', (tester) async {
    await open(tester, notes: [_note(1, 1), _note(2, 2)]);
    expect(shown('migrate_source'), {Pool.sapling, Pool.orchard, Pool.ironwood});
    expect(shown('migrate_destination'), {Pool.sapling, Pool.orchard, Pool.ironwood});

    await choose(tester, 'migrate_source', 'Sap');
    expect(choosable('migrate_destination'), {Pool.sapling, Pool.ironwood}, reason: 'Sapling cannot move into Orchard');
    await choose(tester, 'migrate_source', 'Orc');
    expect(choosable('migrate_destination'), {Pool.sapling, Pool.orchard, Pool.ironwood});
  });

  testWidgets('after NU8, Sapling takes only its own split', (tester) async {
    await open(tester, notes: [_note(1, 1), _note(2, 3)], saplingClosed: true);
    expect(shown('migrate_source'), {Pool.sapling, Pool.orchard, Pool.ironwood});

    await choose(tester, 'migrate_source', 'Iwd');
    expect(choosable('migrate_destination'), {Pool.ironwood}, reason: 'nothing moves into Sapling');
    await choose(tester, 'migrate_source', 'Sap');
    expect(choosable('migrate_destination'), {Pool.sapling, Pool.ironwood}, reason: 'Sapling can still be left');
  });

  testWidgets('before Ironwood, Ironwood is not offered', (tester) async {
    await open(tester, notes: [_note(1, 1)], ironwoodActive: false);
    expect(shown('migrate_source'), {Pool.sapling, Pool.orchard});
    expect(shown('migrate_destination'), {Pool.sapling, Pool.orchard});
    await choose(tester, 'migrate_source', 'Sap');
    await choose(tester, 'migrate_destination', 'Orc');
    expect(find.text('Sapling to Orchard Migration'), findsOneWidget);
    expect(enabled('Start Migration'), isTrue);
  });

  testWidgets('pools without a spending key are left out', (tester) async {
    await open(tester, notes: [_note(1, 1)], spendPools: 4 | 8);
    expect(shown('migrate_source'), {Pool.orchard, Pool.ironwood});
    expect(shown('migrate_destination'), {Pool.orchard, Pool.ironwood});
  });

  testWidgets('the same pool on both sides only splits, without One Shot', (tester) async {
    await open(tester, notes: [_note(1, 1)]);
    await choose(tester, 'migrate_source', 'Sap');
    await choose(tester, 'migrate_destination', 'Sap');
    expect(find.text('Split Sapling Notes'), findsOneWidget);
    expect(enabled('Start Migration'), isTrue);
    expect(find.text('One Shot'), findsNothing);
  });

  testWidgets('a source with no unlocked note says so and cannot start', (tester) async {
    // Its only Sapling note is locked by a pending transaction; the Orchard
    // note is an asset, not ZEC.
    final asset = TxNote(
        id: 2, pool: 2, height: 100, tx: 2, scope: 0, value: BigInt.from(500), locked: false, idAsset: 7, assetDisplay: 'TOK');
    await open(tester, notes: [_note(1, 1, locked: true), asset]);
    await choose(tester, 'migrate_source', 'Sap');
    await choose(tester, 'migrate_destination', 'Iwd');
    expect(find.textContaining('No unlocked Sapling notes to migrate'), findsOneWidget);
    expect(enabled('Start Migration'), isFalse);
    expect(enabled('One Shot'), isFalse);

    await choose(tester, 'migrate_source', 'Orc');
    expect(find.textContaining('No unlocked Orchard notes to migrate'), findsOneWidget);
    expect(enabled('Start Migration'), isFalse);
  });

  testWidgets('a chosen pair shows what the run is expected to cost', (tester) async {
    await open(tester, notes: [_note(1, 1)]);
    expect(find.byKey(const Key('migrate_estimate')), findsNothing, reason: 'no pair yet');
    await choose(tester, 'migrate_source', 'Sap');
    await choose(tester, 'migrate_destination', 'Iwd');
    expect(find.byKey(const Key('migrate_estimate')), findsOneWidget);
    expect(find.text('Fees (1 split, 2 hops)'), findsOneWidget);
    expect(find.text('0.00012000'), findsOneWidget, reason: 'the split and hop fees together');
    expect(find.text('To Ironwood'), findsOneWidget);
    expect(find.text('0.00200000'), findsOneWidget);
    expect(find.text('Left in Sapling'), findsOneWidget);

    await choose(tester, 'migrate_destination', 'Sap');
    expect(find.text('Fees (1 split)'), findsOneWidget, reason: 'a split-only run has no hops');
    expect(find.text('To Sapling'), findsNothing);
  });

  testWidgets('no locked row when nothing is locked', (tester) async {
    await open(tester, notes: [_note(1, 1), _note(2, 2, locked: true)]);
    await choose(tester, 'migrate_source', 'Sap');
    await choose(tester, 'migrate_destination', 'Iwd');
    expect(find.byKey(const Key('migrate_estimate')), findsOneWidget);
    expect(find.byKey(const Key('migrate_locked_warning')), findsNothing);
  });

  testWidgets('locked notes are shown as staying behind', (tester) async {
    // Two locked Sapling notes; the locked Orchard note is not the source's.
    await open(tester, notes: [_note(1, 1), _note(2, 1, value: 100000, locked: true), _note(3, 1, value: 25000, locked: true), _note(4, 2, locked: true)]);
    await choose(tester, 'migrate_source', 'Sap');
    await choose(tester, 'migrate_destination', 'Iwd');
    expect(find.text('Locked in Sapling (2 notes)'), findsOneWidget);
    expect(find.text('0.00125000'), findsOneWidget);
    expect(find.textContaining('Locked notes are not migrated.'), findsOneWidget);

    await choose(tester, 'migrate_destination', 'Sap');
    expect(find.textContaining('Locked notes are not split.'), findsOneWidget);
  });

  testWidgets('no estimate without an unlocked note to move', (tester) async {
    await open(tester, notes: [_note(1, 1, locked: true)]);
    await choose(tester, 'migrate_source', 'Sap');
    await choose(tester, 'migrate_destination', 'Iwd');
    expect(find.byKey(const Key('migrate_estimate')), findsNothing);
  });

  testWidgets('the Orchard banner opens it on Orchard to Ironwood', (tester) async {
    await open(tester, notes: [_note(1, 2)], pair: (2, 3));
    expect(picker('migrate_source').selected, {Pool.orchard});
    expect(picker('migrate_destination').selected, {Pool.ironwood});
    expect(find.text('Orchard to Ironwood Migration'), findsOneWidget);
    expect(enabled('Start Migration'), isTrue);
  });

  testWidgets('an account with no spending key is told so', (tester) async {
    await open(tester, spendPools: 0);
    expect(find.byType(PoolSelect), findsNothing);
    expect(find.text('This account has no pool it can migrate from.'), findsOneWidget);
    expect(enabled('Start Migration'), isFalse);
  });
}
