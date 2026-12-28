import 'dart:async';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_form_builder/flutter_form_builder.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:package_info_plus/package_info_plus.dart';
import 'package:path_provider_platform_interface/path_provider_platform_interface.dart';
import 'package:zkool/pages/account.dart';
import 'package:zkool/pages/tx_view.dart';
import 'package:zkool/router.dart';
import 'package:zkool/settings.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/details.dart';
import 'package:zkool/src/rust/api/sapling.dart';
import 'package:zkool/src/rust/api/sync.dart';
import 'package:zkool/src/rust/details.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/frost_notice.dart';
import 'package:zkool/widgets/privacy_choice.dart';
import 'package:zkool/widgets/missing_details.dart';
import 'package:zkool/widgets/connection_line.dart';

import 'platform_fakes.dart';

// How the user learns that transactions have no details, and decides how
// they are fetched (#1769): the setting, the banner on the account page and
// the notice on the transaction page.

class _FakeCoin implements Coin {
  @override
  Coin setLwd({required int serverType, required String url}) => this;
  @override
  Coin setTransport({required int transport}) => this;
  @override
  Coin setProxy({required String proxy}) => this;
  @override
  Coin setOffline({required bool offline}) => this;
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  Map<int, MissingReason> missing = {};
  PrivateDetails stored = const PrivateDetails(mode: PirMode.off, server: '');
  final props = <String, String>{};
  final publicFetches = <(int, int?)>[];

  /// The transactions a private lookup may give, and the lookups asked for.
  Set<int> private = {};
  final privateFetches = <(int, int?)>[];

  /// Whether each public fetch left out what a private lookup may give.
  final skips = <bool>[];

  /// Holds the public fetch until completed; its error is the fetch's.
  Completer<void>? gate;
  final passes = <List<int>>[];
  Object? passError;
  late StreamController<SyncEvent> sync;

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  SaplingParamsStatus crateApiSaplingCheckSaplingParams() => const SaplingParamsStatus(downloaded: true);

  @override
  bool crateApiNetworkIsValidNymUrl({required String url}) => url.startsWith('nym://');

  @override
  Future<bool> crateApiZsaIsZsaAvailable({required Coin c}) async => false;

  @override
  Future<int> crateApiNetworkGetCurrentHeight({required Coin c}) async => 200;

  @override
  Future<void> crateApiDbPutProp({required String key, required String value, required Coin c}) async => props[key] = value;

  @override
  String? crateApiDetailsPrivateDetailsServerError({required String server}) =>
      server.isEmpty || server.startsWith('https://') ? null : 'the server address must start with https://';

  @override
  Future<void> crateApiDetailsSetPrivateDetails({required PrivateDetails settings, required Coin c}) async {
    final error = crateApiDetailsPrivateDetailsServerError(server: settings.server);
    if (error != null) throw AnyhowException(error);
    stored = settings;
  }

  @override
  Future<List<MissingDetails>> crateApiDetailsMissingTxDetails({required int account, required Coin c}) async =>
      [for (final MapEntry(key: id, value: reason) in missing.entries) MissingDetails(idTx: id, reason: reason, private: private.contains(id))];

  @override
  Future<int> crateApiDetailsFetchTxDetailsPublicly({
    required int account,
    int? idTx,
    required bool skipPrivate,
    required Coin c,
  }) async {
    publicFetches.add((account, idTx));
    skips.add(skipPrivate);
    return _fetch((id) => idTx == null ? !skipPrivate || !private.contains(id) : id == idTx);
  }

  @override
  Future<int> crateApiDetailsFetchTxDetailsPrivately({required int account, int? idTx, required Coin c}) async {
    privateFetches.add((account, idTx));
    return _fetch((id) => private.contains(id) && (idTx == null || id == idTx));
  }

  Future<int> _fetch(bool Function(int) wanted) async {
    await gate?.future;
    final before = missing.length;
    missing = {...missing}..removeWhere((id, _) => wanted(id));
    return before - missing.length;
  }

  @override
  Future<void> crateApiDetailsFetchTxDetails({required List<int> accounts, required Coin c}) async {
    passes.add(accounts);
    await gate?.future;
    if (passError case final e?) throw e;
  }

  @override
  Stream<SyncEvent> crateApiSyncSynchronize({
    required List<int> accounts,
    required int currentHeight,
    required int checkpointAge,
    required bool fast,
    required bool publicLookup,
    required Coin c,
  }) =>
      (sync = StreamController<SyncEvent>()).stream;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Unlocked extends Lifecycle {
  @override
  Future<bool> build() async => false;
}

AppSettings _draft({
  String net = 'mainnet',
  bool offline = false,
  int transport = 0,
  String lwd = 'https://zec.rocks',
  PrivateDetails details = const PrivateDetails(mode: PirMode.off, server: ''),
  bool tableMode = false,
  bool manual = false,
}) =>
    AppSettings(
      dbName: 'zkool',
      net: net,
      isLightNode: true,
      lwd: lwd,
      blockExplorer: '',
      syncInterval: '0',
      feePerAction: '',
      transport: transport,
      proxy: '',
      coingecko: '',
      recovery: false,
      needPin: false,
      pinUnlockedAt: DateTime(2026),
      offline: offline,
      getFx: false,
      qrSettings: QRSettings(enabled: false, size: 100, ecLevel: 0, delay: 0, repair: 0),
      vault: false,
      expertMode: false,
      paletteName: 'blue',
      darkMode: false,
      transactionTableMode: tableMode,
      collapsePoolBalances: true,
      currency: 'usd',
      votingConfigUrl: '',
      privateDetails: details,
      manualDetails: manual,
      marketInterval: '1d',
      marketStyle: 'candles',
    );

class _Settings extends AppSettingsNotifier {
  final AppSettings settings;
  _Settings(this.settings);
  @override
  Future<AppSettings> build() async => settings;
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

Tx _tx(int id) => Tx(
      id: id,
      account: 1,
      txid: Uint8List(32)..[0] = id,
      height: 100,
      time: 1700000000,
      value: PlatformInt64Util.from(1000),
      fee: PlatformInt64Util.from(0),
      zsaValue: PlatformInt64Util.from(0),
      assetDisplay: 'ZEC',
      isUserMemo: false,
    );

const _notYet = MissingReason.notFetchedYet();
const _publicOnly = MissingReason.publicOnly();
const _recipientOnly = MissingReason.recipientPublicOnly();
MissingReason _failed(String error) => MissingReason.failed(error: error);

void main() {
  final api = _Api();
  setUpAll(() {
    RustLib.initMock(api: api);
    silenceRiveHeaders();
    PathProviderPlatform.instance = FakePathProvider(Directory.systemTemp.createTempSync('zkool-details'));
    PackageInfo.setMockInitialValues(
      appName: 'zkool',
      packageName: 'zkool',
      version: '0.0.0',
      buildNumber: '0',
      buildSignature: '',
      installerStore: null,
    );
  });
  tearDownAll(RustLib.dispose);
  setUp(() {
    coinContext.set(coin: _FakeCoin());
    useInMemoryPrefs({});
    api
      ..missing = {}
      ..private = {}
      ..stored = const PrivateDetails(mode: PirMode.off, server: '')
      ..gate = null
      ..passError = null;
    api.props.clear();
    api.publicFetches.clear();
    api.privateFetches.clear();
    api.skips.clear();
    api.passes.clear();
  });

  ProviderContainer container(AppSettings settings, {List<int> transactions = const [1, 2, 3], FrostParams? frostParams, int orchard = 0}) {
    final account = _account();
    final c = ProviderContainer(overrides: [
      lifecycleProvider.overrideWith(_Unlocked.new),
      appSettingsProvider.overrideWith(() => _Settings(settings)),
      getAccountsProvider.overrideWith((ref) async => [account]),
      getCategoriesProvider.overrideWith((ref) async => []),
      ironwoodActiveProvider.overrideWith((ref) async => true),
      accountSpendPoolsProvider.overrideWith((ref, id) async => 15),
      currentFeePerActionProvider.overrideWith((ref) async => BigInt.from(5000)),
      syncStateAccountProvider.overrideWith(_NoSync.new),
      accountProvider.overrideWith((ref, id) async => AccountData(
            account: account,
            pool: 15,
            balance: PoolBalance(field0: Uint64List(4)..[2] = BigInt.from(orchard)),
            frostParams: frostParams,
            transactions: transactions.map(_tx).toList(),
            memos: const [],
            notes: const [],
            zsas: const [],
          )),
      getTxDetailsProvider.overrideWith(_Details.new),
    ]);
    addTearDown(c.dispose);
    return c;
  }

  Future<void> settle(WidgetTester tester) async {
    for (var i = 0; i < 12; i++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
  }

  Future<GoRouter> open(WidgetTester tester, ProviderContainer c, String location) async {
    await tester.binding.setSurfaceSize(const Size(400, 900));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final router = GoRouter(navigatorKey: navigatorKey, observers: [routeObserver], initialLocation: location, routes: [
      GoRoute(path: '/account', builder: (context, state) => const AccountViewPage(account: 1)),
      GoRoute(path: '/tx', builder: (context, state) => const TxViewPage(2, account: 1)),
      GoRoute(
        path: '/settings',
        builder: (context, state) => SettingsPage(showDetails: state.uri.queryParameters['show'] == 'details'),
      ),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp.router(routerConfig: router),
    ));
    await settle(tester);
    return router;
  }

  for (final (name, version, recoverable) in [('legacy', 1, false), ('ZIP 2005', 2, true)]) {
    testWidgets('a $name FROST group carries the notice against FROST, and no other move', (tester) async {
      final group = FrostParams(id: 1, n: 3, t: 2, dkgVersion: version, quantumRecoverable: recoverable);
      await open(tester, container(_draft(), frostParams: group, orchard: 100000), '/account');
      expect(find.byType(FrostNotice), findsOneWidget);
      expect(find.text('Upgrade'), findsNothing);
      expect(find.textContaining('Orchard pool'), findsNothing);
    });
  }

  testWidgets('an account of a single key has no FROST notice', (tester) async {
    await open(tester, container(_draft()), '/account');
    expect(find.byType(FrostNotice), findsNothing);
  });

  Finder field(String name) => find.byWidgetPredicate((w) => w is FormBuilderTextField && w.name == name, skipOffstage: false);
  Future<void> unfold(WidgetTester tester) async {
    await tester.tap(find.textContaining('without details'));
    await settle(tester);
  }

  final server = field('private_details_server');
  Finder mode(String label) => find.text(label, skipOffstage: false);
  SegmentedButton<PirMode> modes(WidgetTester tester) =>
      tester.widget(find.byType(SegmentedButton<PirMode>, skipOffstage: false));

  group('the banner text', () {
    test('one reason shares the line', () {
      expect(missingDetailsText([_notYet]), '1 transaction without details (memo, recipient, fee): not fetched yet');
      expect(missingDetailsText([_failed('busy'), _failed('busy')]),
          '2 transactions without details (memo, recipient, fee): busy');
    });

    test('several are counted one by one', () {
      expect(
          missingDetailsText([_publicOnly, _failed('busy'), _publicOnly]),
          '3 transactions without details (memo, recipient, fee)\n'
          '2: only available with a public request\n'
          '1: busy');
    });

    test('transparent payments lack only their recipient (#1788)', () {
      expect(missingDetailsText([_recipientOnly, _recipientOnly]),
          '2 transactions without details (recipient): only available with a public request');
      expect(
          missingDetailsText([_recipientOnly, _publicOnly]),
          '2 transactions without details (memo, recipient, fee)\n'
          '1: only available with a public request (recipient only)\n'
          '1: only available with a public request');
    });

    test('failures that differ are counted together', () {
      final text = missingDetailsText([_failed('a'), _failed('b'), _notYet]);
      expect(text, contains('2: failed, for different reasons'));
      expect(text, contains('1: not fetched yet'));
    });
  });

  group('the account page', () {
    testWidgets('has no banner when nothing is missing', (tester) async {
      await open(tester, container(_draft()), '/account');
      expect(find.textContaining('Transaction History'), findsOneWidget);
      expect(find.textContaining('without details'), findsNothing);
    });

    testWidgets('warns with the setting off too, about the transactions it lists', (tester) async {
      api.missing = {1: _notYet, 3: _notYet, 9: _notYet};
      await open(tester, container(_draft()), '/account');
      expect(find.textContaining('2 transactions without details'), findsOneWidget, reason: 'transaction 9 is gone');
    });

    for (final tableMode in [false, true]) {
      testWidgets('marks the transactions without details ${tableMode ? 'in the table' : 'in the list'}, with the reason',
          (tester) async {
        api.missing = {1: _notYet, 3: _recipientOnly};
        await open(tester, container(_draft(tableMode: tableMode)), '/account');
        final markers = find.descendant(of: find.byType(MissingDetailsMarker), matching: find.byIcon(Icons.warning_amber));
        expect(markers, findsNWidgets(2), reason: 'transaction 2 has its details');
        expect(find.byTooltip('Details not fetched (memo, recipient, fee): not fetched yet'), findsOneWidget);
        expect(find.byTooltip('Details not fetched (recipient): only available with a public request'), findsOneWidget);
      });
    }

    testWidgets('fetches all publicly after one confirmation', (tester) async {
      api.missing = {1: _publicOnly, 2: _failed('busy')};
      api.gate = Completer();
      await open(tester, container(_draft()), '/account');
      await unfold(tester);

      await tester.tap(find.text('Fetch all publicly'));
      await settle(tester);
      expect(find.textContaining('Ask https://zec.rocks for the details of 2 transactions?'), findsOneWidget);
      expect(find.textContaining('belong to the same wallet'), findsOneWidget);
      await tester.tap(find.text('Cancel'));
      await settle(tester);
      expect(api.publicFetches, isEmpty);

      await tester.tap(find.text('Fetch all publicly'));
      await settle(tester);
      await tester.tap(find.text('Fetch'));
      await settle(tester);
      expect(api.publicFetches, [(1, null)]);
      expect(find.text('Fetch all publicly'), findsNothing, reason: 'the button waits for the fetch');

      api.gate!.complete();
      await settle(tester);
      expect(find.textContaining('without details'), findsNothing);
      expect(find.text('Fetched the details of 2 transactions'), findsOneWidget);
    });

    testWidgets('a fetch that fails says so and keeps the banner', (tester) async {
      api.missing = {1: _notYet};
      api.gate = Completer();
      await open(tester, container(_draft()), '/account');
      await unfold(tester);
      await tester.tap(find.text('Fetch all publicly'));
      await settle(tester);
      await tester.tap(find.text('Fetch'));
      await settle(tester);
      api.gate!.completeError(AnyhowException('server down'));
      await settle(tester);
      expect(find.textContaining('server down'), findsOneWidget);
      expect(find.text('Fetch all publicly'), findsOneWidget);
    });

    testWidgets('offline, the banner has no button', (tester) async {
      api.missing = {1: _notYet};
      await open(tester, container(_draft(offline: true)), '/account');
      await unfold(tester);
      expect(find.textContaining('not fetched yet'), findsOneWidget);
      expect(find.text('Fetch all publicly'), findsNothing);
    });

    testWidgets('the banner is one line until it is tapped, and folds back', (tester) async {
      api.missing = {1: _publicOnly, 2: _failed('busy')};
      await open(tester, container(_draft()), '/account');
      expect(find.text('2 transactions without details'), findsOneWidget);
      expect(find.textContaining('busy'), findsNothing);
      expect(find.text('Fetch all publicly'), findsNothing);

      await unfold(tester);
      expect(find.textContaining('1: only available with a public request\n1: busy'), findsOneWidget);
      expect(find.text('Fetch all publicly'), findsOneWidget);

      await unfold(tester);
      expect(find.text('2 transactions without details'), findsOneWidget);
      expect(find.text('Fetch all publicly'), findsNothing);
    });

    testWidgets('the banner leads to the setting', (tester) async {
      api.missing = {1: _publicOnly};
      await open(tester, container(_draft()), '/account');
      await unfold(tester);
      await tester.tap(find.text('Change setting'));
      await settle(tester);
      expect(find.text('Private transaction details').hitTestable(), findsOneWidget, reason: 'scrolled into view');
    });

    testWidgets('away from Mainnet too, where only when they are fetched can be set', (tester) async {
      api.missing = {1: _notYet};
      await open(tester, container(_draft(net: 'testnet')), '/account');
      await unfold(tester);
      expect(find.text('Fetch all publicly'), findsOneWidget);
      await tester.tap(find.text('Change setting'));
      await settle(tester);
      expect(find.text('Fetch transaction details').hitTestable(), findsOneWidget);
    });
  });

  group('with the details left to the user', () {
    final all = find.text('Fetch all privately');
    final allPublicly = find.text('Fetch all publicly');

    testWidgets('each button fetches what it says, and only the public one asks', (tester) async {
      api
        ..missing = {1: _notYet, 2: _publicOnly, 3: _notYet}
        ..private = {1, 3};
      await open(tester, container(_draft(manual: true)), '/account');
      await unfold(tester);
      expect(allPublicly, findsOneWidget);
      await tester.tap(all);
      await settle(tester);
      expect(api.privateFetches, [(1, null)], reason: 'no confirmation');
      expect(find.text('Fetched the details of 2 transactions'), findsOneWidget);
      expect(api.missing.keys, [2]);
      expect(all, findsNothing, reason: 'nothing left to look up');

      await tester.tap(allPublicly);
      await settle(tester);
      expect(find.textContaining('for the details of 1 transaction?'), findsOneWidget);
      await tester.tap(find.text('Fetch'));
      await settle(tester);
      expect(api.publicFetches, [(1, null)]);
      expect(api.missing, isEmpty);
    });

    testWidgets('the public fetch leaves out what can be looked up privately', (tester) async {
      api
        ..missing = {1: _notYet, 2: _publicOnly}
        ..private = {1};
      await open(tester, container(_draft(manual: true)), '/account');
      await unfold(tester);
      await tester.tap(allPublicly);
      await settle(tester);
      expect(find.textContaining('for the details of 1 transaction?'), findsOneWidget);
      await tester.tap(find.text('Fetch'));
      await settle(tester);
      expect(api.skips, [true]);
      expect(api.missing.keys, [1]);
    });

    testWidgets('only the public button shows when no private lookup can give them', (tester) async {
      api.missing = {1: _notYet};
      await open(tester, container(_draft(manual: true)), '/account');
      await unfold(tester);
      expect(all, findsNothing);
      expect(allPublicly, findsOneWidget);
    });

    testWidgets('offline, there is no button', (tester) async {
      api
        ..missing = {1: _notYet, 2: _publicOnly}
        ..private = {1};
      await open(tester, container(_draft(manual: true, offline: true)), '/account');
      await unfold(tester);
      expect(all, findsNothing);
      expect(allPublicly, findsNothing);
    });

    testWidgets('the transaction page looks that one up, and not before it is asked to', (tester) async {
      api
        ..missing = {1: _notYet, 2: _notYet}
        ..private = {1, 2};
      await open(tester, container(_draft(manual: true)), '/tx');
      expect(api.privateFetches, isEmpty, reason: 'opening the page asks for nothing');
      expect(find.text('Fetch publicly'), findsNothing);
      await tester.tap(find.text('Fetch privately'));
      await settle(tester);
      expect(api.privateFetches, [(1, 2)]);
      expect(api.publicFetches, isEmpty);
      expect(find.textContaining('Details not fetched'), findsNothing);
    });

    testWidgets('a lookup that fails says so and keeps its button', (tester) async {
      api
        ..missing = {2: _notYet}
        ..private = {2}
        ..gate = Completer();
      await open(tester, container(_draft(manual: true)), '/tx');
      await tester.tap(find.text('Fetch privately'));
      await settle(tester);
      api.gate!.completeError(AnyhowException('server busy'));
      await settle(tester);
      expect(find.textContaining('server busy'), findsOneWidget);
      expect(find.text('Fetch privately'), findsOneWidget);
    });
  });

  testWidgets('left to the passes, what a private lookup may give still offers the public request', (tester) async {
    api
      ..missing = {2: _failed('busy')}
      ..private = {2};
    await open(tester, container(_draft()), '/tx');
    expect(find.text('Fetch publicly'), findsOneWidget);
    expect(find.text('Fetch privately'), findsNothing);
  });

  testWidgets('the transaction page gives the reason and fetches that one', (tester) async {
    api.missing = {1: _publicOnly, 2: _failed('the private details server is busy')};
    await open(tester, container(_draft()), '/tx');
    expect(find.textContaining('Details not fetched (memo, recipient, fee): the private details server is busy'), findsOneWidget);

    await tester.tap(find.text('Fetch publicly'));
    await settle(tester);
    expect(find.textContaining('for the details of 1 transaction? It will see the transaction\'s id'), findsOneWidget);
    await tester.tap(find.text('Fetch'));
    await settle(tester);
    expect(api.publicFetches, [(1, 2)]);
    expect(find.textContaining('Details not fetched'), findsNothing);
    expect(api.missing.keys, [1], reason: 'the other one is left alone');
  });

  group('the setting', () {
    testWidgets('saves the mode and the server when the page is left', (tester) async {
      final router = await open(tester, container(_draft()), '/account');
      unawaited(router.push('/settings?show=details'));
      await settle(tester);
      expect(server, findsNothing, reason: 'no server to name while off');

      await tester.tap(mode('Always'));
      await settle(tester);
      expect(server, findsOneWidget);
      await tester.enterText(server, 'https://pir.example');
      await settle(tester);
      expect(api.stored.mode, PirMode.off, reason: 'saved on leaving, like every setting');
      router.pop();
      await settle(tester);
      expect(api.stored, const PrivateDetails(mode: PirMode.always, server: 'https://pir.example'));
    });

    testWidgets('an address that cannot be used is flagged, then refused without losing the rest', (tester) async {
      final c = container(_draft(details: const PrivateDetails(mode: PirMode.whenPossible, server: '')));
      final router = await open(tester, c, '/account');
      unawaited(router.push('/settings?show=details'));
      await settle(tester);
      await tester.enterText(server, 'http://pir.example');
      await settle(tester);
      expect(find.text('the server address must start with https://'), findsOneWidget);
      await tester.enterText(field('autosync'), '77');
      router.pop();
      await settle(tester);

      expect(find.textContaining('Private transaction details were not changed'), findsOneWidget);
      expect(api.props['sync_interval'], '77');
      final settings = c.read(appSettingsProvider).requireValue;
      expect(settings.syncInterval, '77');
      expect(settings.privateDetails, const PrivateDetails(mode: PirMode.whenPossible, server: ''));
    });

    testWidgets('can be turned off over an address that would be refused', (tester) async {
      final c = container(_draft(details: const PrivateDetails(mode: PirMode.always, server: '')));
      final router = await open(tester, c, '/account');
      unawaited(router.push('/settings?show=details'));
      await settle(tester);
      await tester.enterText(server, 'nonsense');
      await settle(tester);
      await tester.tap(mode('Off'));
      await settle(tester);
      router.pop();
      await settle(tester);
      expect(c.read(appSettingsProvider).requireValue.privateDetails.mode, PirMode.off);
      expect(api.stored.mode, PirMode.off);
    });

    testWidgets('applies with Nym, by transport or by server address (#1790)', (tester) async {
      const details = PrivateDetails(mode: PirMode.always, server: '');
      for (final draft in [_draft(transport: 2, details: details), _draft(transport: 2, lwd: 'nym://a.b@c', details: details)]) {
        await open(tester, container(draft), '/settings');
        expect(modes(tester).onSelectionChanged, isNotNull);
        expect(modes(tester).selected, {PirMode.always});
        expect(find.textContaining('Never falls back to a public lookup', skipOffstage: false), findsOneWidget);
        expect(find.textContaining('Not used with Nym', skipOffstage: false), findsNothing);
        await tester.pumpWidget(const SizedBox());
      }
    });

    for (final net in ['mainnet', 'testnet']) {
      testWidgets('when to fetch is there on $net with a preset, and is saved on leaving', (tester) async {
        final c = container(_draft(net: net));
        final router = await open(tester, c, '/account');
        unawaited(router.push('/settings'));
        await settle(tester);
        final manual = find.text('Manual', skipOffstage: false);
        await tester.ensureVisible(manual);
        await settle(tester);
        await tester.tap(manual);
        await settle(tester);
        expect(find.textContaining('stay missing until you fetch them'), findsOneWidget);
        router.pop();
        await settle(tester);
        expect(api.props['manual_details'], 'true');
        expect(c.read(appSettingsProvider).requireValue.manualDetails, isTrue);
      });
    }

    testWidgets('is only there on Mainnet', (tester) async {
      await open(tester, container(_draft(net: 'testnet')), '/settings');
      expect(find.text('Private transaction details', skipOffstage: false), findsNothing);
      expect(find.text('Testnet'), findsOneWidget, reason: 'the page says which network it is');
    });
  });

  // Private, Direct or Custom, at the top of the settings (#1785).
  group('the connection toggle', () {
    final toggle = find.byKey(const ValueKey('privacy_preset'));
    final controls = find.byKey(const ValueKey('custom_connection'));
    SegmentedButton<PrivacyPreset?> button(WidgetTester tester) => tester.widget(toggle);
    Future<void> pick(WidgetTester tester, String label) async {
      await tester.tap(find.descendant(of: toggle, matching: find.text(label)));
      await settle(tester);
    }

    const always = PrivateDetails(mode: PirMode.always, server: '');
    const whenPossible = PrivateDetails(mode: PirMode.whenPossible, server: '');
    const off = PrivateDetails(mode: PirMode.off, server: '');

    testWidgets('shows what the settings amount to', (tester) async {
      final cases = <(AppSettings, PrivacyPreset?)>[
        (_draft(transport: 1, details: always), PrivacyPreset.private),
        (_draft(transport: 0, details: off), PrivacyPreset.direct),
        (_draft(transport: 1, details: off), null),
        (_draft(transport: 0, details: always), null),
        (_draft(transport: 2, details: always), null),
        (_draft(transport: 3, details: off), null),
        // It may ask the server publicly: not what Private promises.
        (_draft(transport: 1, details: whenPossible), null),
        (_draft(net: 'testnet', transport: 1), PrivacyPreset.private),
        (_draft(net: 'testnet', transport: 0), PrivacyPreset.direct),
      ];
      for (final (draft, preset) in cases) {
        await open(tester, container(draft), '/settings');
        expect(button(tester).selected, {preset});
        expect(controls, preset == null ? findsOneWidget : findsNothing);
        if (preset != null) expect(find.text(preset.explanation(mainnet: draft.net == 'mainnet')), findsOneWidget);
        await tester.pumpWidget(const SizedBox());
      }
    });

    testWidgets('a preset sets both, and is saved on leaving', (tester) async {
      const server = 'https://pir.example';
      final c = container(_draft(transport: 3, details: const PrivateDetails(mode: PirMode.off, server: server)));
      final router = await open(tester, c, '/account');
      unawaited(router.push('/settings'));
      await settle(tester);
      await pick(tester, 'Private');
      expect(controls, findsNothing);
      router.pop();
      await settle(tester);
      expect(c.read(appSettingsProvider).requireValue.transport, 1);
      expect(api.props['transport'], '1');
      expect(api.stored, const PrivateDetails(mode: PirMode.always, server: server), reason: 'the address stays');

      unawaited(router.push('/settings'));
      await settle(tester);
      expect(button(tester).selected, {PrivacyPreset.private});
      await pick(tester, 'Direct');
      router.pop();
      await settle(tester);
      expect(api.props['transport'], '0');
      expect(api.stored.mode, PirMode.off);
    });

    testWidgets('Custom shows the controls and changes nothing', (tester) async {
      final c = container(_draft(transport: 1, details: always));
      final router = await open(tester, c, '/account');
      unawaited(router.push('/settings'));
      await settle(tester);
      await pick(tester, 'Custom');
      expect(button(tester).selected, {null});
      expect(controls, findsOneWidget);
      // They stay while they are used, even once they amount to a preset.
      await tester.tap(mode('When possible'));
      await settle(tester);
      await tester.tap(mode('Always'));
      await settle(tester);
      expect(controls, findsOneWidget);
      router.pop();
      await settle(tester);
      expect(c.read(appSettingsProvider).requireValue.transport, 1);
      unawaited(router.push('/settings'));
      await settle(tester);
      expect(button(tester).selected, {PrivacyPreset.private}, reason: 'worked out again, not stored');
    });

    testWidgets('warns that Nym is experimental while it is chosen', (tester) async {
      final warning = find.text(nymWarning, skipOffstage: false);
      await open(tester, container(_draft(transport: 1, details: off)), '/settings');
      expect(warning, findsNothing);
      for (final (label, matcher) in [('Nym', findsOneWidget), ('Tor', findsNothing)]) {
        final segment = find.descendant(of: find.byType(SegmentedButton<int>), matching: find.text(label));
        await tester.ensureVisible(segment);
        await tester.tap(segment);
        await settle(tester);
        expect(warning, matcher, reason: label);
      }
      await tester.pumpWidget(const SizedBox());
      await open(tester, container(_draft(transport: 2, lwd: 'nym://a.b@c')), '/settings');
      expect(warning, findsOneWidget, reason: 'a Nym server');
    });

    testWidgets('the proxy address shows with the proxy only, and is kept', (tester) async {
      final proxy = field('proxy');
      final c = container(_draft(transport: 3, details: off));
      final router = await open(tester, c, '/account');
      unawaited(router.push('/settings'));
      await settle(tester);
      Future<void> transport(String label) async {
        final segment = find.descendant(of: find.byType(SegmentedButton<int>), matching: find.text(label));
        await tester.ensureVisible(segment);
        await tester.tap(segment);
        await settle(tester);
      }

      await tester.ensureVisible(proxy);
      await tester.enterText(proxy, 'socks5h://p:1');
      await transport('Tor');
      expect(proxy, findsNothing);
      await transport('Proxy');
      expect(find.descendant(of: proxy, matching: find.text('socks5h://p:1')), findsOneWidget);
      await transport('Tor');
      router.pop();
      await settle(tester);
      expect(c.read(appSettingsProvider).requireValue.proxy, 'socks5h://p:1');
    });

    testWidgets('Learn more opens the rest of each explanation, on a small phone too', (tester) async {
      await open(tester, container(_draft(transport: 1, details: off)), '/settings');
      await tester.binding.setSurfaceSize(const Size(320, 480));
      await settle(tester);
      final buttons = find.text('Learn more', skipOffstage: false);
      expect(buttons, findsNWidgets(2));
      for (final (i, text) in ['Nym support is experimental and', 'Sapling and Orchard payment details'].indexed) {
        expect(find.textContaining(text), findsNothing);
        await tester.ensureVisible(buttons.at(i));
        await tester.tap(buttons.at(i));
        await settle(tester);
        expect(find.textContaining(text), findsOneWidget);
        await tester.ensureVisible(find.text('Got it'));
        await settle(tester);
        await tester.tap(find.text('Got it'));
        await settle(tester);
        expect(find.textContaining(text), findsNothing);
      }
      expect(tester.takeException(), isNull);
    });

    // An onion service and a Nym address follow the same rules.
    for (final (url, own, label, error) in [
      ('nym://a.b@c', 2, 'Nym', 'This address only works through Nym'),
      ('http://a.onion:9067', 1, 'Tor', 'This address only works through Tor'),
    ]) {
      testWidgets('typing $url selects its type, which stays free to change', (tester) async {
        final c = container(_draft(transport: 0, details: whenPossible)); // no preset: the selector stays
        final router = await open(tester, c, '/account');
        unawaited(router.push('/settings'));
        await settle(tester);
        final lwd = field('lwd');
        final types = find.byType(SegmentedButton<int>, skipOffstage: false);
        await tester.ensureVisible(lwd);
        await tester.enterText(lwd, url);
        await settle(tester);
        expect(tester.widget<SegmentedButton<int>>(types).selected, {own});
        expect(find.text(error, skipOffstage: false), findsNothing);
        expect(button(tester).onSelectionChanged, isNotNull);

        Future<void> type(String label) async {
          final segment = find.descendant(of: types, matching: find.text(label, skipOffstage: false), skipOffstage: false);
          await tester.ensureVisible(segment);
          await tester.tap(segment);
          await settle(tester);
        }

        await type('Direct');
        expect(find.text(error, skipOffstage: false), findsOneWidget);
        await type(label);
        expect(find.text(error, skipOffstage: false), findsNothing);
        await type('Direct');
        router.pop();
        await settle(tester);
        expect(api.props['transport'], '0', reason: 'saved as chosen; the wallet refuses to connect');
        expect(api.props['transport_chosen'], 'true');
      });
    }

    testWidgets('an ordinary server entered after a Nym one stays on Nym, never Direct (#1803)', (tester) async {
      final c = container(_draft(transport: 1, details: off));
      final router = await open(tester, c, '/account');
      unawaited(router.push('/settings'));
      await settle(tester);
      final lwd = find.byWidgetPredicate((w) => w is FormBuilderTextField && w.name == 'lwd', skipOffstage: false);
      final transport = find.byType(SegmentedButton<int>, skipOffstage: false);
      await tester.ensureVisible(lwd);
      await tester.enterText(lwd, 'nym://a.b@c');
      await settle(tester);
      expect(tester.widget<SegmentedButton<int>>(transport).selected, {2}, reason: 'the selector shows Nym');
      await tester.enterText(lwd, 'https://zec.rocks');
      await settle(tester);
      router.pop();
      await settle(tester);
      expect(api.props['lwd'], 'https://zec.rocks');
      expect(api.props['transport'], '2');
    });

    testWidgets('a preset does not keep an address that would be refused', (tester) async {
      final c = container(_draft(details: whenPossible));
      final router = await open(tester, c, '/account');
      unawaited(router.push('/settings'));
      await settle(tester);
      await tester.enterText(server, 'nonsense');
      await settle(tester);
      await pick(tester, 'Private');
      router.pop();
      await settle(tester);
      expect(api.stored, always);
    });
  });

  // A banner that came with every payment and went a few seconds later would
  // be noise: it waits for the pass that follows the sync.
  test('what is missing is read again when the pass after a sync ends, even one that failed', () async {
    TestWidgetsFlutterBinding.ensureInitialized();
    final c = container(_draft());
    await c.read(appSettingsProvider.future);
    expect(await c.read(missingDetailsProvider(1).future), isEmpty);

    api.missing = {4: _failed('server down')};
    api.gate = Completer();
    api.passError = AnyhowException('server down');
    final sync = c.read(synchronizerProvider.notifier).startSynchronize([_account()], currentHeight: 200);
    await Future<void>.delayed(Duration.zero);
    unawaited(api.sync.close());
    await sync;
    await Future<void>.delayed(Duration.zero);
    expect(api.passes, [
      [1],
    ]);
    expect(await c.read(missingDetailsProvider(1).future), isEmpty, reason: 'the pass is still running');

    api.gate!.complete();
    await Future<void>.delayed(Duration.zero);
    final missing = await c.read(missingDetailsProvider(1).future);
    expect(missing.map((id, m) => MapEntry(id, m.reason)), api.missing);
  });
}

class _NoSync extends SyncStateAccount {
  @override
  Future<SyncProgressAccount?> build(int accountId) async =>
      SyncProgressAccount(account: _account(), start: 100, end: 100, height: 100, time: 0);
}

class _Details extends GetTxDetails {
  @override
  Future<TxAccount> build(int id, int account) async => TxAccount(
        id: id,
        account: account,
        txid: Uint8List(32),
        height: 100,
        time: 1700000000,
        notes: const [],
        spends: const [],
        outputs: const [],
        memos: const [],
      );
}
