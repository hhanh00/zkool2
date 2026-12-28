import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/plugin.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/external_link.dart';
import 'package:zkool/widgets/frost_notice.dart';
import 'package:zkool/widgets/plugin_memo_view.dart';

// Block explorer and memo links open in the browser, outside of the wallet's
// connection (#1801).

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  final props = <String, String>{};

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  bool crateApiNetworkIsValidNymUrl({required String url}) => url.startsWith('nym://');

  @override
  Future<String?> crateApiDbGetProp({required String key, required Coin c}) async => props[key];

  @override
  Future<void> crateApiDbPutProp({required String key, required String value, required Coin c}) async => props[key] = value;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

AppSettings _settings(int transport, String lwd) => AppSettings(
      dbName: '',
      net: 'main',
      isLightNode: true,
      lwd: lwd,
      blockExplorer: '',
      syncInterval: '',
      feePerAction: '',
      transport: transport,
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

class _Settings extends AppSettingsNotifier {
  final int transport;
  _Settings(this.transport);

  @override
  Future<AppSettings> build() async => _settings(transport, 'https://zec.rocks');
}

const _url = 'https://explorer.example/tx/1';

void main() {
  final api = _Api();
  final opened = <String>[];
  setUpAll(() => RustLib.initMock(api: api));
  tearDownAll(RustLib.dispose);

  /// A page with a link, for a wallet connected as given.
  Future<void> open(WidgetTester tester, int transport, {String lwd = 'https://zec.rocks'}) async {
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      const MethodChannel('plugins.flutter.io/url_launcher'),
      (call) async {
        if (call.method == 'launch') opened.add((call.arguments as Map)['url'] as String);
        return true;
      },
    );
    await tester.pumpWidget(MaterialApp(
      home: Builder(
        builder: (context) => TextButton(
          onPressed: () => openExternalLink(context, ExternalLink.explorer, _url, _settings(transport, lwd)),
          child: const Text('link'),
        ),
      ),
    ));
    await tester.tap(find.text('link'));
    await tester.pumpAndSettle();
  }

  setUp(() {
    api.props.clear();
    opened.clear();
  });

  testWidgets('a direct connection opens the link at once', (tester) async {
    await open(tester, 0);
    expect(find.byType(AlertDialog), findsNothing);
    expect(opened, [_url]);
  });

  for (final (transport, lwd, relay) in [
    (1, 'https://zec.rocks', 'Tor'),
    (2, 'https://zec.rocks', 'Nym'),
    (3, 'https://zec.rocks', 'proxy'),
    (2, 'nym://server', 'Nym'),
  ]) {
    testWidgets('transport $transport with $lwd asks first', (tester) async {
      await open(tester, transport, lwd: lwd);
      expect(find.textContaining("not over the wallet's $relay connection"), findsOneWidget);
      expect(opened, isEmpty);
      await tester.tap(find.text('Open'));
      await tester.pumpAndSettle();
      expect(opened, [_url]);

      // Asked again: it was not told otherwise.
      await tester.tap(find.text('link'));
      await tester.pumpAndSettle();
      expect(find.byType(AlertDialog), findsOneWidget);
    });
  }

  testWidgets('Cancel opens nothing and remembers nothing', (tester) async {
    await open(tester, 1);
    await tester.tap(find.text("Don't ask again"));
    await tester.pump();
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(opened, isEmpty);
    expect(api.props, isEmpty);
  });

  testWidgets("Don't ask again holds from the next link on", (tester) async {
    await open(tester, 1);
    await tester.tap(find.text("Don't ask again"));
    await tester.pump();
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('link'));
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsNothing);
    expect(opened, [_url, _url]);
  });

  for (final transport in [0, 1]) {
    testWidgets('the FROST notice opens the announcement, transport $transport', (tester) async {
      await open(tester, 0); // installs the fake browser
      opened.clear();
      await tester.pumpWidget(ProviderScope(
        overrides: [appSettingsProvider.overrideWith(() => _Settings(transport))],
        child: const MaterialApp(home: Scaffold(body: FrostNotice.signing())),
      ));
      await tester.tap(find.text('More information'));
      await tester.pumpAndSettle();
      if (transport != 0) {
        expect(find.text("Open the Zcash Foundation's website?"), findsOneWidget);
        expect(opened, isEmpty);
        await tester.tap(find.text('Open'));
        await tester.pumpAndSettle();
      }
      expect(opened, [frostNoticeUrl]);
    });
  }

  group('a link in a memo', () {
    const url = 'https://sender.example/you';

    /// A memo with a link, shown by a plugin; the link is tapped.
    Future<void> openMemo(WidgetTester tester, int transport) async {
      await open(tester, 0); // installs the fake browser
      opened.clear();
      await tester.pumpWidget(ProviderScope(
        overrides: [
          appSettingsProvider.overrideWith(() => _Settings(transport)),
          pluginMemoSectionsProvider.overrideWith(
            (ref, _) async => const [
              MemoSection(title: 'Memo', headers: ['Link'], rows: [
                MemoRow(cells: [MemoCell(value: url, cellType: 'url')]),
              ]),
            ],
          ),
        ],
        child: MaterialApp(home: Scaffold(body: PluginMemoView(Uint8List.fromList([0xFF])))),
      ));
      await tester.pumpAndSettle();
      await tester.tap(find.text(url));
      await tester.pumpAndSettle();
    }

    testWidgets('opens at once on a direct connection', (tester) async {
      await openMemo(tester, 0);
      expect(opened, [url]);
    });

    testWidgets('asks over Tor, even when the explorer was accepted', (tester) async {
      api.props[ExternalLink.explorer.acceptedKey] = 'true';
      await openMemo(tester, 1);
      expect(find.text('Open the link of this memo?'), findsOneWidget);
      expect(find.descendant(of: find.byType(AlertDialog), matching: find.text(url)), findsOneWidget);
      expect(opened, isEmpty);
      await tester.tap(find.text('Open'));
      await tester.pumpAndSettle();
      expect(opened, [url]);
    });
  });
}
