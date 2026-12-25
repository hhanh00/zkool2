import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_form_builder/flutter_form_builder.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:rive/rive.dart' show RiveFile;
import 'package:zkool/pages/new_account.dart';
import 'package:zkool/router.dart' show navigatorKey;
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart' show birthHeightHelper;
import 'package:zkool/widgets/pool_select.dart';

// The new account page needs the chain tip for two things: the default birth
// height, and the offer to sync a restored account. It used to read a cached
// value that only autosync keeps fresh, so with autosync off the offer never
// came and a new account was born at height 1 (#1473). It fetches the tip
// now, and refuses to guess when the fetch fails.

const tip = 3123456;
const viewingKey = 'uviewtest1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq';

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  /// What the server answers for the tip; null makes the call fail.
  int? height = tip;
  final created = <NewAccount>[];
  /// The heights whose block the server was asked for.
  final blockTimes = <int>[];
  /// Accounts the wallet already has.
  var existing = <Account>[];
  /// Whether the pasted key reads as a seed phrase.
  var phrase = false;

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  int crateApiAccountRoundBirthHeight({required int height}) => height < 1000 ? 1 : height - height % 1000;

  @override
  Future<int> crateApiNetworkGetCurrentHeight({required Coin c}) async {
    final h = height;
    if (h == null) throw AnyhowException('connection refused');
    return h;
  }

  // The pasted key is a valid viewing key, not a seed, unless [phrase].
  @override
  bool crateApiKeyIsValidKey({required String key, required Coin c}) => true;
  @override
  bool crateApiKeyIsValidPhrase({required String phrase}) => this.phrase;
  @override
  bool crateApiKeyIsValidFvk({required String fvk, required Coin c}) => false;
  /// The pools of the pasted key; an empty key has none.
  var keyPools = 7;
  @override
  int crateApiKeyGetKeyPools({required String key, required Coin c}) => key.isEmpty ? 0 : keyPools;
  /// Whether Ironwood is active; null makes the check fail.
  bool? ironwood = false;
  @override
  Future<bool> crateApiNetworkIsIronwoodActive({int? height, required Coin c}) async {
    final active = ironwood;
    if (active == null) throw AnyhowException('connection refused');
    return active;
  }

  @override
  Future<int> crateApiAccountNewAccount({required NewAccount na, required Coin c}) async {
    created.add(na);
    return 1;
  }

  @override
  Future<void> crateApiSyncCacheBlockTime({required int account, required int height, required Coin c}) async {
    blockTimes.add(height);
  }
  @override
  Future<bool> crateApiAccountHasTransparentPubKey({required int account, required Coin c}) async => false;
  @override
  Future<Seed?> crateApiAccountGetAccountSeed({required int account, required Coin c}) async => null;
  @override
  Future<void> crateApiDbPutProp({required String key, required String value, required Coin c}) async {}

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Unlocked extends Lifecycle {
  @override
  Future<bool> build() async => false;
}

class _Settings extends AppSettingsNotifier {
  @override
  Future<AppSettings> build() async => AppSettings(
        dbName: '',
        net: '',
        isLightNode: false,
        lwd: '',
        blockExplorer: '',
        syncInterval: '0', // autosync off: nothing polls the height
        feePerAction: '',
        transport: 0,
        proxy: '',
        coingecko: '',
        recovery: false,
        needPin: false,
        pinUnlockedAt: DateTime(2026),
        offline: false,
        getFx: false,
        qrSettings: QRSettings(enabled: false, size: 100, ecLevel: 0, delay: 0, repair: 0),
        vault: false,
        expertMode: false,
        paletteName: '',
        darkMode: false,
        transactionTableMode: false,
        collapsePoolBalances: false,
        currency: '',
        votingConfigUrl: '',
        marketInterval: '1d',
        marketStyle: 'candles',
      );
}

Account _account({int height = tip}) => Account(
      coin: 1,
      id: 1,
      name: 'restored',
      aindex: 0,
      dindex: 0,
      useInternal: false,
      birth: height,
      folder: const Folder(id: 0, name: ''),
      position: 0,
      hidden: false,
      saved: true,
      enabled: true,
      internal: false,
      incomingOnly: true,
      fixedInternalChange: true,
      hw: 0,
      frost: false,
      height: height,
      time: 0,
      balance: BigInt.zero,
    );

void main() {
  late _Api api;
  setUpAll(() {
    api = _Api();
    RustLib.initMock(api: api);
    // The dialogs are AwesomeDialogs with a Rive header; take Rive's one
    // initialisation failure in a guarded zone, as the other page tests do.
    runZonedGuarded(() => unawaited(RiveFile.initialize()), (_, __) {});
  });
  setUp(() {
    api.created.clear();
    api.blockTimes.clear();
    api.existing = [];
    api.phrase = false;
    api.keyPools = 7;
    api.ironwood = false;
  });
  tearDownAll(RustLib.dispose);

  /// Pumps through dialog animations; pumpAndSettle never settles on them.
  Future<void> settle(WidgetTester tester) async {
    for (var i = 0; i < 10; i++) {
      await tester.pump(const Duration(milliseconds: 200));
    }
  }

  Future<void> openPage(WidgetTester tester) async {
    final router = GoRouter(navigatorKey: navigatorKey, routes: [
      GoRoute(
        path: '/',
        builder: (context, state) => Consumer(builder: (context, ref, _) {
          final settings = ref.watch(appSettingsProvider);
          return Scaffold(body: Text(settings.hasValue ? 'Home' : 'Loading'));
        }),
      ),
      GoRoute(path: '/new_account', builder: (context, state) => const NewAccountPage()),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [
        lifecycleProvider.overrideWith(_Unlocked.new),
        appSettingsProvider.overrideWith(_Settings.new),
        getAccountsProvider.overrideWith((ref) async => [...api.existing, if (api.created.isNotEmpty) _account()]),
      ],
      child: MaterialApp.router(routerConfig: router),
    ));
    await tester.pumpAndSettle();
    expect(find.text('Home'), findsOneWidget);
    unawaited(router.push<void>('/new_account'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('Save'), findsOneWidget);
  }

  Finder field(String name) => find.byWidgetPredicate((w) => w is FormBuilderTextField && w.name == name);

  Future<void> fillRestore(WidgetTester tester, {String? birth}) async {
    await tester.tap(find.byWidgetPredicate((w) => w is FormBuilderSwitch && w.name == 'restore'));
    await tester.pumpAndSettle();
    await tester.enterText(field('key'), viewingKey);
    if (birth != null) await tester.enterText(field('birth'), birth);
    await tester.pumpAndSettle();
  }

  Future<void> save(WidgetTester tester) async {
    await tester.tap(find.byTooltip('Save'));
    await settle(tester);
  }

  Future<void> tapDialog(WidgetTester tester, String label) async {
    expect(find.text(label), findsOneWidget);
    await tester.tap(find.text(label));
    await settle(tester);
  }

  // First, while nothing has ever fetched a height: the fallback to the
  // cached value must find nothing either.
  testWidgets('no tip and no birth height: the account is not created', (tester) async {
    api.height = null;
    await openPage(tester);
    await fillRestore(tester);
    await save(tester);

    expect(find.textContaining('Enter a birth height'), findsOneWidget);
    expect(find.text('No Birth Height'), findsNothing, reason: 'the question is moot without a tip');
    expect(api.created, isEmpty);
    await tapDialog(tester, 'Ok');
  });

  testWidgets('no tip: a new account is born at the highest height the wallet has synced to', (tester) async {
    api.height = null;
    api.existing = [_account(height: 2000000)];
    await openPage(tester);
    // Restore off: a new account, nothing to type.
    await save(tester);

    final na = api.created.single;
    expect(na.restore, isFalse);
    expect(na.birth, 2000000);
    expect(find.textContaining('Would you like to synchronize'), findsNothing, reason: 'nothing to sync offline');
    expect(find.text('Home'), findsOneWidget);
  });

  testWidgets('a restored account with no birth height is born at the fetched tip and gets the sync offer',
      (tester) async {
    api.height = tip;
    await openPage(tester);
    await fillRestore(tester);
    await save(tester);

    // The question says what the tip default means and how to undo it
    // (#1536). AwesomeDialog shows a body instead of its title, so the
    // text is what identifies the question.
    expect(find.textContaining('funds received before today will not appear'), findsOneWidget);
    expect(find.textContaining('set the birth height later in the account editor'), findsOneWidget);
    await tapDialog(tester, 'Ok'); // "No Birth Height": sure
    await settle(tester);
    expect(find.textContaining('Would you like to synchronize it now?'), findsOneWidget);
    await tapDialog(tester, 'Cancel');

    final na = api.created.single;
    expect(na.restore, isTrue);
    expect(na.birth, 3123000, reason: 'the tip, rounded down (#1787)');
    expect(api.blockTimes, [3123000]);
    expect(find.text('Home'), findsOneWidget, reason: 'back to the account after the offer');
  });

  testWidgets('declining the no-birth-height question creates nothing and keeps the form', (tester) async {
    api.height = tip;
    await openPage(tester);
    await fillRestore(tester);
    await save(tester);

    expect(find.textContaining('funds received before today will not appear'), findsOneWidget);
    await tapDialog(tester, 'Cancel');
    expect(api.created, isEmpty);
    expect(find.byTooltip('Save'), findsOneWidget, reason: 'still on the form to type a birth height');
  });

  testWidgets('a typed birth height is kept and the sync offer still comes', (tester) async {
    api.height = tip;
    await openPage(tester);
    await fillRestore(tester, birth: '1');
    await save(tester);

    expect(find.text('No Birth Height'), findsNothing);
    expect(find.textContaining('Would you like to synchronize it now?'), findsOneWidget);
    await tapDialog(tester, 'Cancel');
    expect(api.created.single.birth, 1);
  });

  // The server is asked for the block at the birth height: the exact one
  // would tell it when the wallet was created (#1787).
  testWidgets('a typed birth height is rounded down before the server sees it', (tester) async {
    api.height = tip;
    await openPage(tester);
    await fillRestore(tester, birth: '2500750');
    expect(find.text(birthHeightHelper), findsOneWidget);
    expect(find.text('2500750'), findsOneWidget, reason: 'the typed number stays as typed');
    await save(tester);
    await tapDialog(tester, 'Cancel');
    expect(api.created.single.birth, 2500000);
    expect(api.blockTimes, [2500000]);
  });

  group('internal change (#1619)', () {
    Finder toggle() => find.byWidgetPredicate((w) => w is FormBuilderSwitch && w.name == 'useInternal');

    testWidgets('a pasted key with no toggle leaves the setting to the key', (tester) async {
      api.height = tip;
      await openPage(tester);
      await fillRestore(tester, birth: '1');
      await save(tester);
      await tapDialog(tester, 'Cancel');
      expect(api.created.single.useInternal, isNull);
    });

    testWidgets('a toggle changed before the key was pasted does not count', (tester) async {
      api.height = tip;
      await openPage(tester);
      await tester.ensureVisible(find.text('Advanced Options'));
      await tester.tap(find.text('Advanced Options'));
      await tester.pumpAndSettle();
      await tester.ensureVisible(toggle());
      await tester.tap(toggle());
      await tester.pumpAndSettle();
      await fillRestore(tester, birth: '1');
      expect(toggle(), findsNothing, reason: 'the toggle is hidden once a key is in the field');
      await save(tester);
      await tapDialog(tester, 'Cancel');
      expect(api.created.single.useInternal, isNull);
    });

    testWidgets('a new account with no key uses internal change', (tester) async {
      api.height = null;
      api.existing = [_account(height: 2000000)];
      await openPage(tester);
      await save(tester);
      expect(api.created.single.useInternal, isTrue);
    });
  });

  // The Zondax Ledger app is gone; its seed phrase is still restorable as a
  // regular account holding the Sapling key that app derives (#1712).
  testWidgets('a Zondax Ledger seed restores as hw 1 with transparent and sapling pools', (tester) async {
    Finder switchNamed(String name) => find.byWidgetPredicate((w) => w is FormBuilderSwitch && w.name == name);
    api.height = tip;
    api.phrase = true;
    await openPage(tester);
    await fillRestore(tester, birth: '1');
    await tester.ensureVisible(find.text('Advanced Options'));
    await tester.tap(find.text('Advanced Options'));
    await tester.pumpAndSettle();
    expect(field('passphrase'), findsOneWidget);
    expect(switchNamed('ledger'), findsOneWidget);
    await tester.ensureVisible(switchNamed('zondaxSeed'));
    await tester.tap(switchNamed('zondaxSeed'));
    await tester.pumpAndSettle();
    expect(field('passphrase'), findsNothing, reason: 'the Zondax derivation takes no passphrase');
    expect(switchNamed('ledger'), findsNothing, reason: 'not a device account');
    await save(tester);
    await tapDialog(tester, 'Cancel');

    final na = api.created.single;
    expect(na.hw, 1);
    expect(na.pools, 3);
    expect(na.restore, isTrue);
  });

  // Orchard and Ironwood share one key, so the selector has one segment for
  // it, named after the pool that receives; the bits sent do not change
  // (#1741).
  group('pool selector (#1741)', () {
    Finder switchNamed(String name) => find.byWidgetPredicate((w) => w is FormBuilderSwitch && w.name == name);

    Future<void> openAdvanced(WidgetTester tester) async {
      await tester.ensureVisible(find.text('Advanced Options'));
      await tester.tap(find.text('Advanced Options'));
      await tester.pumpAndSettle();
    }

    SegmentedButton<Pool> selector(WidgetTester tester) {
      final button = tester.widget<SegmentedButton<Pool>>(find.byType(SegmentedButton<Pool>));
      expect(button.segments.every((s) => s.enabled), isTrue, reason: 'no dead segment');
      return button;
    }

    /// The selector shows exactly [labels], in order, with [selected] on.
    void expectSelector(WidgetTester tester, List<String> labels, Set<Pool> selected) {
      final button = selector(tester);
      expect(button.segments.map((s) => (s.label as Text).data).toList(), labels);
      expect(button.selected, selected);
    }

    Future<void> tapSegment(WidgetTester tester, String label) async {
      final segment = find.descendant(of: find.byType(SegmentedButton<Pool>), matching: find.text(label));
      await tester.ensureVisible(segment);
      await tester.tap(segment);
      await tester.pumpAndSettle();
    }

    testWidgets('a seed after activation shows Iwd and no Orc, and sends the Orchard bit', (tester) async {
      api.phrase = true;
      api.ironwood = true;
      await openPage(tester);
      await fillRestore(tester, birth: '1');
      await openAdvanced(tester);
      expectSelector(tester, ['Trp', 'Sap', 'Iwd'], {Pool.transparent, Pool.sapling, Pool.ironwood});

      // Off and on again: the segment maps back to the Orchard bit each time.
      await tapSegment(tester, 'Iwd');
      expectSelector(tester, ['Trp', 'Sap', 'Iwd'], {Pool.transparent, Pool.sapling});
      await tapSegment(tester, 'Iwd');
      await save(tester);
      await tapDialog(tester, 'Cancel');
      expect(api.created.single.pools, 7, reason: 'viewing key restores read the Orchard bit only');
    });

    testWidgets('a seed before activation shows Orc and no Iwd', (tester) async {
      api.phrase = true;
      await openPage(tester);
      await fillRestore(tester, birth: '1');
      await openAdvanced(tester);
      expectSelector(tester, ['Trp', 'Sap', 'Orc'], {Pool.transparent, Pool.sapling, Pool.orchard});
      await save(tester);
      await tapDialog(tester, 'Cancel');
      expect(api.created.single.pools, 7);
    });

    testWidgets('an unknown activation state counts as not active', (tester) async {
      api.phrase = true;
      api.ironwood = null;
      await openPage(tester);
      await fillRestore(tester, birth: '1');
      await openAdvanced(tester);
      expectSelector(tester, ['Trp', 'Sap', 'Orc'], {Pool.transparent, Pool.sapling, Pool.orchard});
    });

    testWidgets('a Ledger account still sends transparent and Ironwood', (tester) async {
      api.ironwood = true;
      await openPage(tester);
      await tester.tap(switchNamed('restore'));
      await tester.pumpAndSettle();
      await openAdvanced(tester);
      await tester.ensureVisible(switchNamed('ledger'));
      await tester.tap(switchNamed('ledger'));
      await tester.pumpAndSettle();
      expectSelector(tester, ['Trp', 'Iwd'], {Pool.transparent, Pool.ironwood});
      final pools = tester.state<FormBuilderFieldState>(find.byWidgetPredicate((w) => w is FormBuilderField<int>));
      expect(pools.value, 9);
    });

    testWidgets('a new account with no key chooses its pools', (tester) async {
      api.ironwood = true;
      await openPage(tester);
      await openAdvanced(tester);
      expectSelector(tester, ['Trp', 'Sap', 'Iwd'], {Pool.transparent, Pool.sapling, Pool.ironwood});
      await tapSegment(tester, 'Sap');
      await save(tester);
      final na = api.created.single;
      expect(na.restore, isFalse);
      expect(na.pools, 5, reason: 'transparent and the Orchard bit, no Sapling');
    });

    testWidgets('a restore without a valid key has no selector', (tester) async {
      await openPage(tester);
      await openAdvanced(tester);
      expect(find.byType(SegmentedButton<Pool>), findsOneWidget);
      await tester.tap(switchNamed('restore'));
      await tester.pumpAndSettle();
      expect(find.byType(SegmentedButton<Pool>), findsNothing);
    });

    testWidgets('segments the key lacks are hidden, and a choice made for another key is dropped', (tester) async {
      await openPage(tester);
      await openAdvanced(tester);
      await tapSegment(tester, 'Trp'); // Sapling and Orchard left, for the keyless account
      api.keyPools = 2; // a Sapling key
      await fillRestore(tester, birth: '1');
      expectSelector(tester, ['Sap'], {Pool.sapling});
      await save(tester);
      await tapDialog(tester, 'Cancel');
      expect(api.created.single.pools, 2);
    });
  });
}
