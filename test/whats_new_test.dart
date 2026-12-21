import 'dart:async';
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:zkool/pages/account.dart';
import 'package:zkool/pages/accounts.dart';
import 'package:zkool/router.dart' show AccountRouteState, accountRoute, navigatorKey;
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/whats_new.dart';

import 'platform_fakes.dart';

// The summary of what changed, shown when the wallet opens after an update
// (#1773): which summary is offered, and the pages that show it.

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  Future<bool> crateApiZsaIsZsaAvailable({required Coin c}) async => false;

  @override
  Future<void> crateApiDbPutProp({required String key, required String value, required Coin c}) async {}

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

/// Serves [text] as the summary asset; throws when it is null.
class _Bundle extends CachingAssetBundle {
  final String? text;
  _Bundle(this.text);

  @override
  Future<ByteData> load(String key) async {
    if (key != whatsNewAsset || text == null) throw FlutterError('no asset $key');
    return ByteData.sublistView(Uint8List.fromList(utf8.encode(text!)));
  }
}

String _summary(String release) => '---\nrelease: $release\n---\n\n### Sapling is spend-only\n\nMove your Sapling funds to Ironwood.\n';

class _Settings extends AppSettingsNotifier {
  @override
  Future<AppSettings> build() async => AppSettings(
        dbName: '',
        net: 'mainnet',
        isLightNode: false,
        lwd: '',
        blockExplorer: '',
        syncInterval: '0',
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

/// Starts locked, as with the PIN lock on, until [Lifecycle.unlock]. Like
/// the real one once the splash has read the settings, it has a value from
/// the first frame (#1534).
class _Locked extends Lifecycle {
  @override
  FutureOr<bool> build() => locked ?? true;
}

class _Unlocked extends Lifecycle {
  @override
  Future<bool> build() async => false;
}

Account _account(int id) => Account(
      coin: 0,
      id: id,
      name: 'Account $id',
      aindex: 0,
      dindex: 0,
      useInternal: false,
      birth: 1,
      folder: const Folder(id: 0, name: ''),
      position: id,
      hidden: false,
      saved: true,
      enabled: true,
      internal: false,
      hw: 0,
      height: 1,
      time: 0,
      balance: BigInt.zero,
      incomingOnly: false,
      frost: false,
      fixedInternalChange: false,
    );

void main() {
  setUpAll(() => RustLib.initMock(api: _Api()));
  tearDownAll(RustLib.dispose);
  setUp(() {
    useInMemoryPrefs({});
    resetWhatsNewOffer();
  });

  Future<String?> dismissed() => SharedPreferencesAsync().getString(whatsNewDismissedPref);

  group('the summary', () {
    test('reads its release and its body', () {
      final news = WhatsNew.parse(_summary('6.41'))!;
      expect(news.release, '6.41');
      expect(news.body, startsWith('### Sapling is spend-only'));
    });

    test('is refused without a release', () {
      expect(WhatsNew.parse('### Sapling is spend-only\n'), isNull);
      expect(WhatsNew.parse('---\nversion: 6.41\n---\nbody\n'), isNull);
    });

    test('bundled with the app is readable', () async {
      final news = WhatsNew.parse(await rootBundle.loadString(whatsNewAsset));
      expect(news, isNotNull);
      expect(news!.release, matches(RegExp(r'^\d+\.\d+$')));
      expect(news.body, isNotEmpty);
    });
  });

  group('what is offered when the wallet opens', () {
    test('nothing when the wallet has no account', () async {
      expect(await whatsNewToOffer(hasAccounts: false, bundle: _Bundle(_summary('6.41'))), isNull);
    });

    test('the summary, once per launch', () async {
      final bundle = _Bundle(_summary('6.41'));
      expect((await whatsNewToOffer(hasAccounts: true, bundle: bundle))?.release, '6.41');
      expect(await whatsNewToOffer(hasAccounts: true, bundle: bundle), isNull, reason: 'another wallet opened');
    });

    test('nothing once this release was dismissed for good', () async {
      useInMemoryPrefs({whatsNewDismissedPref: '6.41'});
      expect(await whatsNewToOffer(hasAccounts: true, bundle: _Bundle(_summary('6.41'))), isNull);
    });

    test("the next release's summary after an older one was dismissed", () async {
      useInMemoryPrefs({whatsNewDismissedPref: '6.41'});
      expect((await whatsNewToOffer(hasAccounts: true, bundle: _Bundle(_summary('6.42'))))?.release, '6.42');
    });

    test('nothing, without failing, when the summary cannot be read', () async {
      expect(await whatsNewToOffer(hasAccounts: true, bundle: _Bundle(null)), isNull);
      resetWhatsNewOffer();
      expect(await whatsNewToOffer(hasAccounts: true, bundle: _Bundle('no release')), isNull);
    });
  });

  group('the first page', () {
    late ProviderContainer container;

    /// [location] with the summary of [release] offered, as the splash
    /// does when it opens the wallet.
    Future<void> open(WidgetTester tester, String location, {String? release = '6.41', bool locked = false}) async {
      final router = GoRouter(navigatorKey: navigatorKey, initialLocation: location, routes: [
        GoRoute(path: '/', builder: (context, state) => AccountViewPage(account: state.accountIdOrNull!)),
        GoRoute(path: '/accounts', builder: (context, state) => const AccountListPage()),
      ]);
      addTearDown(router.dispose);
      container = ProviderContainer(overrides: [
        appSettingsProvider.overrideWith(_Settings.new),
        lifecycleProvider.overrideWith(locked ? _Locked.new : _Unlocked.new),
        getAccountsProvider.overrideWith((ref) async => [_account(1)]),
        fullAccountPageDataProvider(1).overrideWith((ref) => Completer<FullAccountPageData>().future),
      ]);
      addTearDown(container.dispose);
      if (release != null) container.read(whatsNewOfferProvider.notifier).set(WhatsNew.parse(_summary(release)));
      await tester.pumpWidget(UncontrolledProviderScope(
        container: container,
        child: MaterialApp.router(routerConfig: router),
      ));
      await settle(tester);
    }

    Future<void> close(WidgetTester tester, {required bool hide}) async {
      if (hide) await tester.tap(find.text('Do not show again'));
      await tester.pump();
      await tester.tap(find.text('Close'));
      await settle(tester);
    }

    testWidgets('the account list shows what is offered', (tester) async {
      await open(tester, '/accounts');
      expect(find.text("What's new in 6.41"), findsOneWidget);
      expect(find.text('Sapling is spend-only'), findsOneWidget);
    });

    testWidgets('the account page shows it, when the wallet opens on an account', (tester) async {
      await open(tester, accountRoute('/', 1));
      expect(find.text("What's new in 6.41"), findsOneWidget);
    });

    testWidgets('nothing shows when nothing is offered', (tester) async {
      await open(tester, '/accounts', release: null);
      expect(find.textContaining("What's new"), findsNothing);
    });

    testWidgets('the PIN comes first', (tester) async {
      await open(tester, '/accounts', locked: true);
      expect(find.text('Locked'), findsOneWidget);
      expect(find.textContaining("What's new"), findsNothing);

      container.read(lifecycleProvider.notifier).unlock();
      await settle(tester);
      expect(find.text("What's new in 6.41"), findsOneWidget);
    });

    testWidgets('"Do not show again" keeps this release from showing again', (tester) async {
      await open(tester, '/accounts');
      await close(tester, hide: true);
      expect(find.textContaining("What's new"), findsNothing);
      expect(await tester.runAsync(dismissed), '6.41');

      // Once per launch: the pages do not offer it again.
      unawaited(GoRouter.of(navigatorKey.currentContext!).push(accountRoute('/', 1)));
      await settle(tester);
      expect(find.textContaining("What's new"), findsNothing);

      resetWhatsNewOffer(); // the next launch
      final next = await tester.runAsync(() => whatsNewToOffer(hasAccounts: true, bundle: _Bundle(_summary('6.41'))));
      expect(next, isNull);
    });

    testWidgets('closed without the box, it shows again at the next launch', (tester) async {
      await open(tester, '/accounts');
      await close(tester, hide: false);
      expect(find.textContaining("What's new"), findsNothing);
      expect(await tester.runAsync(dismissed), isNull);

      resetWhatsNewOffer(); // the next launch
      final next = await tester.runAsync(() => whatsNewToOffer(hasAccounts: true, bundle: _Bundle(_summary('6.41'))));
      expect(next?.release, '6.41');
    });
  });
}

Future<void> settle(WidgetTester tester) async {
  for (var i = 0; i < 20; i++) {
    await tester.pump(const Duration(milliseconds: 100));
  }
}
