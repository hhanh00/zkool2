import 'dart:async';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:path_provider_platform_interface/path_provider_platform_interface.dart';
import 'package:zkool/main.dart' show appKey;
import 'package:zkool/pages/splash.dart';
import 'package:zkool/router.dart' show navigatorKey;
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/details.dart';
import 'package:zkool/src/rust/api/init.dart';
import 'package:zkool/src/rust/api/mempool.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/privacy_choice.dart';

import 'platform_fakes.dart';

// What the app requests while the splash opens a wallet, and over which
// transport: nothing may go out before the wallet's own is applied (#1785).

/// The handle of the wallet in [file], with the transport applied to it.
class _Coin implements Coin {
  final String file;
  final int? transport;
  _Coin(this.file, [this.transport]);

  @override
  Future<Coin> openDatabase({required String dbFilepath, String? password}) async =>
      _Coin(dbFilepath.split('/').last.replaceFirst('.db', ''), transport);
  @override
  Coin setTransport({required int transport}) => _Coin(file, transport);
  @override
  Coin setLwd({required int serverType, required String url}) => this;
  @override
  Coin setProxy({required String proxy}) => this;
  @override
  Coin setOffline({required bool offline}) => this;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Mempool implements Mempool {
  final _Api api;
  _Mempool(this.api);
  @override
  Future<void> cancel() async {}
  @override
  Stream<MempoolMsg> run({required Coin c}) {
    api.record('mempool', c);
    return StreamController<MempoolMsg>().stream;
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  @override
  bool crateApiNetworkIsValidNymUrl({required String url}) => url.startsWith('nym://');

  /// The properties and accounts of each wallet.
  final props = <String, Map<String, String>>{};
  final accounts = <String, List<Account>>{};
  final networks = <String, String>{};
  final details = <String, PrivateDetails>{};

  /// Each request: what, for which wallet, over which transport.
  final requests = <String>[];
  void record(String what, Coin c) => requests.add('$what ${(c as _Coin).file} ${c.transport ?? "unset"}');
  /// The properties of a wallet the question writes.
  Map<String, String> connection(String wallet) => {
        for (final e in props[wallet]!.entries)
          if (e.key == 'transport' || e.key == privacyAskedProp) e.key: e.value,
      };
  Iterable<String> of(String what) => requests.where((r) => r.startsWith('$what '));

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _Coin('none');
  @override
  Stream<LogMessage> crateApiInitSetLogStream() => StreamController<LogMessage>().stream;
  @override
  void crateApiInitSetExpertMode({required bool enabled}) {}

  @override
  Future<String?> crateApiDbGetProp({required String key, required Coin c}) async => props[(c as _Coin).file]?[key];
  @override
  Future<void> crateApiDbPutProp({required String key, required String value, required Coin c}) async =>
      props.putIfAbsent((c as _Coin).file, () => {})[key] = value;
  @override
  Future<String> crateApiNetworkGetNetworkName({required Coin c}) async => networks[(c as _Coin).file] ?? 'mainnet';
  @override
  Future<PrivateDetails> crateApiDetailsGetPrivateDetails({required Coin c}) async =>
      details[(c as _Coin).file] ?? const PrivateDetails(mode: PirMode.off, server: '');
  @override
  Future<void> crateApiDetailsSetPrivateDetails({required PrivateDetails settings, required Coin c}) async =>
      details[(c as _Coin).file] = settings;
  @override
  Future<List<Account>> crateApiAccountListAccounts({required Coin c}) async => accounts[(c as _Coin).file] ?? [];

  @override
  Future<double> crateApiNetworkGetCoingeckoPrice({required String api, required String currency, required Coin c}) async {
    record('price', c);
    return 1.0;
  }

  @override
  Future<int> crateApiNetworkGetCurrentHeight({required Coin c}) async {
    record('height', c);
    return 100;
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

/// Synced to the tip, so that no sync starts.
Account _account(int id) => Account(
      coin: 0,
      id: id,
      name: 'a$id',
      aindex: 0,
      dindex: 0,
      useInternal: false,
      birth: 1,
      folder: const Folder(id: 0, name: ''),
      position: 0,
      hidden: false,
      saved: true,
      enabled: true,
      internal: false,
      incomingOnly: false,
      fixedInternalChange: false,
      hw: 0,
      frost: false,
      height: 100,
      time: 0,
      balance: BigInt.zero,
    );

void main() {
  final api = _Api();
  late Directory dir;
  late GoRouter router;

  setUpAll(() {
    silenceRiveHeaders();
    RustLib.initMock(api: api);
  });
  tearDownAll(RustLib.dispose);

  setUp(() {
    dir = Directory.systemTemp.createTempSync('zkool-splash-');
    PathProviderPlatform.instance = FakePathProvider(dir);
    api.requests.clear();
    api.props.clear();
    api.accounts.clear();
    api.networks.clear();
    api.details.clear();
    mempool = _Mempool(api);
  });
  tearDown(() => dir.deleteSync(recursive: true));

  /// Waits, in both the test's time and the real one, which assets need.
  Future<void> settle(WidgetTester tester) async {
    for (var i = 0; i < 12; i++) {
      await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 5)));
      await tester.pump(const Duration(milliseconds: 100));
    }
  }

  void addWallet(String name, {required int transport, bool hasAccount = true}) {
    File('${dir.path}/$name.db').writeAsStringSync('');
    api.props[name] = {'transport': '$transport', 'privacy_asked': 'true'};
    api.accounts[name] = [if (hasAccount) _account(1)];
  }

  /// A wallet just created: no property, no account.
  void newWallet(String name, {String? network, Map<String, String> props = const {}}) {
    File('${dir.path}/$name.db').writeAsStringSync('');
    api.props[name] = {...props};
    if (network != null) api.networks[name] = network;
  }

  Future<ProviderContainer> start(WidgetTester tester, {bool asks = false}) async {
    router = GoRouter(navigatorKey: navigatorKey, initialLocation: '/splash', routes: [
      GoRoute(path: '/', builder: (context, state) => const Scaffold(body: Text('open'))),
      GoRoute(path: '/splash', builder: (context, state) => const SplashPage()),
      GoRoute(path: '/accounts', builder: (context, state) => const Scaffold(body: Text('open'))),
      GoRoute(path: '/account', builder: (context, state) => const Scaffold(body: Text('open'))),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(child: MaterialApp.router(key: appKey, routerConfig: router)));
    await settle(tester);
    expect(find.text('open'), asks ? findsNothing : findsOneWidget);
    expect(find.byType(PrivacyDialog), asks ? findsOneWidget : findsNothing);
    return ProviderScope.containerOf(appKey.currentContext!);
  }

  /// Ends the timers, which the test must not leave behind.
  Future<void> stop(WidgetTester tester, ProviderContainer container) async {
    container.read(priceProvider.notifier).setAutoFetchFx(false, '', '');
    container.read(synchronizerProvider.notifier).stopAutoSync();
    await tester.pump(const Duration(seconds: 10));
  }

  for (final (name, transport) in [('direct', 0), ('tor', 1)]) {
    testWidgets('the price is fetched once the transport of the wallet is applied: $name', (tester) async {
      useInMemoryPrefs({'database': name, 'get_fx': true});
      addWallet(name, transport: transport);
      final container = await start(tester);
      expect(api.of('price'), ['price $name $transport']);
      await tester.pump(const Duration(minutes: 1));
      expect(api.of('price'), hasLength(2), reason: 'the timer runs');
      expect(api.of('price').toSet(), {'price $name $transport'});
      await stop(tester, container);
    });
  }

  testWidgets('offline, no price is fetched', (tester) async {
    useInMemoryPrefs({'database': 'direct', 'get_fx': true, 'offline': true});
    addWallet('direct', transport: 0);
    final container = await start(tester);
    await tester.pump(const Duration(minutes: 1));
    expect(api.requests, isEmpty);
    await stop(tester, container);
  });

  testWidgets('the poll and the mempool listener use the transport of the wallet', (tester) async {
    useInMemoryPrefs({'database': 'tor'});
    addWallet('tor', transport: 1);
    final container = await start(tester);
    expect(api.requests, unorderedEquals(['height tor 1', 'mempool tor 1']));
    await tester.pump(const Duration(seconds: 10));
    expect(api.of('height'), ['height tor 1', 'height tor 1'], reason: 'the poll runs');
    expect(api.of('mempool'), hasLength(1));
    await stop(tester, container);
  });

  testWidgets('nothing runs before the first account, nor after the last', (tester) async {
    useInMemoryPrefs({'database': 'empty'});
    addWallet('empty', transport: 1, hasAccount: false);
    final container = await start(tester);
    await tester.pump(const Duration(seconds: 30));
    expect(api.requests, isEmpty);

    // Neither a new sync interval nor another connection starts them.
    final settings = await container.read(appSettingsProvider.future);
    await container.read(appSettingsProvider.notifier).save(settings.copyWith(proxy: 'socks5h://p:1'));
    container.read(walletBackgroundProvider).setSyncInterval(10);
    await tester.pump(const Duration(seconds: 30));
    expect(api.requests, isEmpty);

    api.accounts['empty'] = [_account(1)];
    container.invalidate(getAccountsProvider);
    await settle(tester);
    expect(api.requests.toSet(), {'height empty 1', 'mempool empty 1'});

    api.accounts['empty'] = [];
    container.invalidate(getAccountsProvider);
    await settle(tester);
    api.requests.clear();
    await tester.pump(const Duration(seconds: 30));
    expect(api.requests, isEmpty);
    await stop(tester, container);
  });

  group('a new wallet asks how to connect, before anything does', () {
    /// Opens it with a price to fetch, and leaves the question unanswered.
    Future<ProviderContainer> ask(WidgetTester tester, {String? network, Map<String, Object> prefs = const {}}) async {
      useInMemoryPrefs({'database': 'new', 'get_fx': true, ...prefs});
      newWallet('new', network: network);
      final container = await start(tester, asks: true);
      await tester.pump(const Duration(minutes: 1));
      expect(api.requests, isEmpty);
      expect(container.read(connectionInUseProvider), isNull, reason: 'none is chosen yet (#1803)');
      return container;
    }

    Future<void> answer(WidgetTester tester) async {
      await tester.tap(find.text('Continue'));
      await settle(tester);
      expect(find.text('open'), findsOneWidget);
    }

    testWidgets('Private is preselected: Tor, private details always', (tester) async {
      final container = await ask(tester);
      expect(find.textContaining('which transactions are yours'), findsOneWidget);
      await tester.tap(find.text('Learn more'));
      await settle(tester);
      expect(find.textContaining('A sync stops with an error'), findsOneWidget);
      await tester.tap(find.text('Got it'));
      await settle(tester);
      await answer(tester);
      expect(api.connection('new'), {'transport': '1', 'privacy_asked': 'true'});
      expect(api.details['new']!.mode, PirMode.always);
      expect(api.requests, ['price new 1']);
      final settings = container.read(appSettingsProvider).requireValue;
      expect(settings.transport, 1);
      expect(container.read(connectionInUseProvider), settings);
      expect(settings.privateDetails.mode, PirMode.always);
      await stop(tester, container);
    });

    testWidgets('Direct', (tester) async {
      // Tor, last chosen in another wallet, does not decide for this one.
      final container = await ask(tester, prefs: {'transport': 1});
      await tester.tap(find.text('Direct'));
      await tester.pump();
      await answer(tester);
      expect(api.connection('new'), {'transport': '0', 'privacy_asked': 'true'});
      expect(api.details['new']!.mode, PirMode.off);
      expect(api.requests, ['price new 0']);
      await stop(tester, container);
    });

    testWidgets('off Mainnet, Private is Tor alone', (tester) async {
      final container = await ask(tester, network: 'testnet');
      expect(find.text('Hides your IP address. Slower.'), findsOneWidget);
      await tester.tap(find.text('Learn more'));
      await settle(tester);
      expect(find.textContaining('through Tor'), findsOneWidget);
      expect(find.textContaining('A sync stops with an error'), findsNothing);
      await tester.tap(find.text('Got it'));
      await settle(tester);
      await answer(tester);
      expect(api.connection('new'), {'transport': '1', 'privacy_asked': 'true'});
      expect(api.details, isEmpty);
      await stop(tester, container);
    });

    testWidgets('it cannot be dismissed', (tester) async {
      final container = await ask(tester);
      await tester.tapAt(const Offset(2, 2));
      await tester.binding.handlePopRoute();
      await settle(tester);
      expect(find.byType(PrivacyDialog), findsOneWidget);
      expect(api.connection('new'), isEmpty);
      await answer(tester);
      await stop(tester, container);
    });

    testWidgets('offline too', (tester) async {
      final container = await ask(tester, prefs: {'offline': true});
      await answer(tester);
      expect(api.props['new']!['privacy_asked'], 'true');
      expect(api.requests, isEmpty);
      await stop(tester, container);
    });

    testWidgets('it fits a small phone with large text', (tester) async {
      tester.view.physicalSize = const Size(320, 480);
      tester.view.devicePixelRatio = 1;
      tester.platformDispatcher.textScaleFactorTestValue = 1.5;
      addTearDown(tester.view.reset);
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
      final container = await ask(tester);
      expect(tester.takeException(), isNull);
      await answer(tester);
      await stop(tester, container);
    });
  });

  testWidgets('a wallet with an account is not asked', (tester) async {
    useInMemoryPrefs({'database': 'old'});
    newWallet('old');
    api.accounts['old'] = [_account(1)];
    final container = await start(tester);
    expect(api.connection('old'), isEmpty);
    await stop(tester, container);
  });

  testWidgets('a wallet already asked is not asked again', (tester) async {
    useInMemoryPrefs({'database': 'asked'});
    addWallet('asked', transport: 1, hasAccount: false);
    final container = await start(tester);
    await stop(tester, container);
  });

  testWidgets('a wallet on a local server is direct and not asked', (tester) async {
    // Tor, last chosen in another wallet, does not reach it.
    useInMemoryPrefs({'database': 'local', 'transport': 1});
    newWallet('local', network: 'regnet');
    final container = await start(tester);
    expect(api.connection('local'), {'transport': '0'});
    expect(container.read(appSettingsProvider).requireValue.transport, 0);
    await stop(tester, container);
  });

  testWidgets('it is asked once its server is another', (tester) async {
    useInMemoryPrefs({'database': 'local'});
    newWallet('local', network: 'regnet', props: {'transport': '0', 'lwd': 'https://zebra.example'});
    final container = await start(tester, asks: true);
    await tester.tap(find.text('Continue'));
    await settle(tester);
    await stop(tester, container);
  });

  test('local servers', () {
    for (final url in ['http://localhost:8137', 'http://LOCALHOST', 'http://127.0.0.1:9067', 'http://127.1.2.3', 'http://[::1]:9067']) {
      expect(isLocalServer(url), isTrue, reason: url);
    }
    for (final url in ['https://zec.rocks', 'http://192.168.1.5:9067', 'https://localhost.example', 'nym://a.b@c', '', 'http://[bad']) {
      expect(isLocalServer(url), isFalse, reason: url);
    }
  });
}
