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

// What changed, shown when the wallet opens after an update (#1773): the
// history of pages, which of them are offered, and the pages that show them.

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

/// Serves [files] (names in [whatsNewFolder] to text) with an asset
/// manifest that lists them; without [files], has no manifest.
class _Bundle extends CachingAssetBundle {
  final Map<String, String>? files;
  _Bundle(this.files);

  @override
  Future<ByteData> load(String key) async {
    final files = this.files;
    if (files == null) throw FlutterError('no asset $key');
    if (key == 'AssetManifest.bin') {
      return const StandardMessageCodec().encodeMessage({
        for (final name in files.keys)
          '$whatsNewFolder$name': [
            {'asset': '$whatsNewFolder$name'},
          ],
        'assets/tor.svg': [
          {'asset': 'assets/tor.svg'},
        ],
      })!;
    }
    final text = key.startsWith(whatsNewFolder) ? files[key.substring(whatsNewFolder.length)] : null;
    if (text == null) throw FlutterError('no asset $key');
    return ByteData.sublistView(Uint8List.fromList(utf8.encode(text)));
  }
}

String _body(String release) => '### News of $release\n\nMove your Sapling funds to Ironwood.\n';

/// The history with a page for each of [releases], in their order.
_Bundle _history(List<String> releases) => _Bundle({
      for (final (i, r) in releases.indexed) '${(i + 1).toString().padLeft(3, '0')}-$r.md': _body(r),
    });

WhatsNewPage _page(int seq, String release) => WhatsNewPage(seq: seq, release: release, body: _body(release).trim());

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

  group('a page', () {
    test('reads its order and its release from its file name', () {
      final page = WhatsNewPage.parse('001-6.41.md', '\n### Sapling is spend-only\n\n')!;
      expect(page.seq, 1);
      expect(page.release, '6.41');
      expect(page.body, '### Sapling is spend-only');
      expect(WhatsNewPage.parse('012-6.41.1.md', 'x')!.release, '6.41.1');
    });

    test('is refused with another file name', () {
      for (final name in ['6.41.md', '1-6.41.md', '001-6.41.txt', '001-v6.41.md', '001_6.41.md']) {
        expect(WhatsNewPage.parse(name, 'x'), isNull, reason: name);
      }
    });

    test('releases compare as numbers', () {
      expect(compareReleases('6.9', '6.41'), lessThan(0));
      expect(compareReleases('6.41', '6.41.1'), lessThan(0));
      expect(compareReleases('7.0', '6.41'), greaterThan(0));
      expect(compareReleases('6.41', '6.41.0'), 0);
    });

    test('the history bundled with the app is readable and in release order', () async {
      final pages = await loadWhatsNewPages(rootBundle);
      expect(pages, isNotEmpty);
      for (final page in pages) {
        expect(page.release, matches(RegExp(r'^\d+\.\d+(\.\d+)?$')));
        expect(page.body, isNotEmpty, reason: page.release);
      }
      for (var i = 1; i < pages.length; i++) {
        expect(pages[i - 1].seq, greaterThan(pages[i].seq), reason: 'one number per page');
        expect(compareReleases(pages[i - 1].release, pages[i].release), greaterThan(0), reason: 'numbered in release order');
      }
    });

    test('the history is read newest first, without the files that are not pages', () async {
      final pages = await loadWhatsNewPages(_Bundle({'001-6.41.md': 'a', '002-6.42.md': 'b', 'notes.md': 'c'}));
      expect(pages.map((p) => p.release), ['6.42', '6.41']);
    });
  });

  group('what is offered when the wallet opens', () {
    Future<List<String>?> offered(_Bundle bundle, {bool hasAccounts = true}) async =>
        (await whatsNewToOffer(hasAccounts: hasAccounts, bundle: bundle))?.pages.map((p) => p.release).toList();

    test('nothing on a first install, and the newest release counts as read', () async {
      expect(await offered(_history(['6.41', '6.42']), hasAccounts: false), isNull);
      expect(await dismissed(), '6.42');
      resetWhatsNewOffer(); // an account was made, and the wallet opens again
      expect(await offered(_history(['6.41', '6.42'])), isNull);
    });

    test('nothing when the wallet has no account, and what was read stays', () async {
      useInMemoryPrefs({whatsNewDismissedPref: '6.41'});
      expect(await offered(_history(['6.41', '6.42']), hasAccounts: false), isNull);
      expect(await dismissed(), '6.41');
    });

    test('the newest page only, when nothing was read on a wallet with accounts', () async {
      expect(await offered(_history(['6.41', '6.42', '6.43'])), ['6.43']);
      expect(await dismissed(), isNull, reason: 'read only once the box is ticked');
    });

    test('every page since the release last read, newest first', () async {
      useInMemoryPrefs({whatsNewDismissedPref: '6.41'});
      expect(await offered(_history(['6.40', '6.41', '6.42', '6.43'])), ['6.43', '6.42']);
    });

    test('every page, when the release last read is older than the history', () async {
      useInMemoryPrefs({whatsNewDismissedPref: '6.39'});
      expect(await offered(_history(['6.41', '6.42'])), ['6.42', '6.41']);
    });

    test('nothing once the newest release was read', () async {
      useInMemoryPrefs({whatsNewDismissedPref: '6.42'});
      expect(await offered(_history(['6.41', '6.42'])), isNull);
    });

    test('once per launch', () async {
      final bundle = _history(['6.41']);
      expect(await offered(bundle), ['6.41']);
      expect(await offered(bundle), isNull, reason: 'another wallet opened');
    });

    test('nothing, without failing, when the history cannot be read', () async {
      expect(await offered(_Bundle(null)), isNull);
      expect(await offered(_Bundle({'notes.md': 'c'})), isNull);
    });
  });

  group('the first page', () {
    late ProviderContainer container;

    /// [location] with the pages of [releases] offered, newest first, as
    /// the splash does when it opens the wallet.
    Future<void> open(WidgetTester tester, String location, {List<String> releases = const ['6.41'], bool locked = false}) async {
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
      if (releases.isNotEmpty) {
        container.read(whatsNewOfferProvider.notifier).set(WhatsNew([
              for (final (i, r) in releases.indexed) _page(releases.length - i, r),
            ]));
      }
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

    testWidgets('the account list shows what is offered: one page, without a heading', (tester) async {
      await open(tester, '/accounts');
      expect(find.text("What's new"), findsOneWidget);
      expect(find.text('News of 6.41'), findsOneWidget);
      expect(find.text('6.41'), findsNothing);
    });

    testWidgets('several pages show under their releases, newest first', (tester) async {
      await open(tester, '/accounts', releases: ['6.43', '6.42']);
      expect(find.text("What's new"), findsOneWidget);
      final top = [
        for (final text in ['6.43', 'News of 6.43', '6.42', 'News of 6.42']) tester.getTopLeft(find.text(text)).dy
      ];
      expect(top, orderedEquals([...top]..sort()));
    });

    testWidgets('the account page shows it, when the wallet opens on an account', (tester) async {
      await open(tester, accountRoute('/', 1));
      expect(find.text("What's new"), findsOneWidget);
    });

    testWidgets('nothing shows when nothing is offered', (tester) async {
      await open(tester, '/accounts', releases: []);
      expect(find.textContaining("What's new"), findsNothing);
    });

    testWidgets('the PIN comes first', (tester) async {
      await open(tester, '/accounts', locked: true);
      expect(find.text('Locked'), findsOneWidget);
      expect(find.textContaining("What's new"), findsNothing);

      container.read(lifecycleProvider.notifier).unlock();
      await settle(tester);
      expect(find.text("What's new"), findsOneWidget);
    });

    testWidgets('"Do not show again" keeps these releases from showing again', (tester) async {
      await open(tester, '/accounts', releases: ['6.42', '6.41']);
      await close(tester, hide: true);
      expect(find.textContaining("What's new"), findsNothing);
      expect(await tester.runAsync(dismissed), '6.42', reason: 'the newest release shown');

      // Once per launch: the pages do not offer it again.
      unawaited(GoRouter.of(navigatorKey.currentContext!).push(accountRoute('/', 1)));
      await settle(tester);
      expect(find.textContaining("What's new"), findsNothing);

      resetWhatsNewOffer(); // the next launch
      final next = await tester.runAsync(() => whatsNewToOffer(hasAccounts: true, bundle: _history(['6.41', '6.42'])));
      expect(next, isNull);
    });

    testWidgets('closed without the box, it shows again at the next launch', (tester) async {
      await open(tester, '/accounts');
      await close(tester, hide: false);
      expect(find.textContaining("What's new"), findsNothing);
      expect(await tester.runAsync(dismissed), isNull);

      resetWhatsNewOffer(); // the next launch
      final next = await tester.runAsync(() => whatsNewToOffer(hasAccounts: true, bundle: _history(['6.41'])));
      expect(next?.release, '6.41');
    });
  });
}

Future<void> settle(WidgetTester tester) async {
  for (var i = 0; i < 20; i++) {
    await tester.pump(const Duration(milliseconds: 100));
  }
}
