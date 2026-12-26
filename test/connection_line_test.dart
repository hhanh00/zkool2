import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/details.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/connection_line.dart';

// The line under every page that says how the wallet connects (#1803).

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
  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();
  @override
  bool crateApiNetworkIsValidNymUrl({required String url}) => url.startsWith('nym://');
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Lifecycle extends Lifecycle {
  @override
  FutureOr<bool> build() => false;
  void set(bool locked) => state = AsyncData(locked);
}

AppSettings _settings({
  String net = 'mainnet',
  bool offline = false,
  int transport = 1,
  String lwd = 'https://zec.rocks',
  PirMode details = PirMode.always,
}) =>
    AppSettings(
      dbName: 'zkool',
      net: net,
      isLightNode: true,
      lwd: lwd,
      blockExplorer: '',
      syncInterval: '30',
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
      transactionTableMode: false,
      collapsePoolBalances: true,
      currency: 'usd',
      votingConfigUrl: '',
      privateDetails: PrivateDetails(mode: details, server: ''),
      marketInterval: '1d',
      marketStyle: 'candles',
    );

/// A page with state, and a field at its bottom edge.
class _Page extends StatefulWidget {
  const _Page();
  @override
  State<_Page> createState() => _PageState();
}

class _PageState extends State<_Page> {
  int taps = 0;
  @override
  Widget build(BuildContext context) => Scaffold(
        key: const ValueKey('page'),
        body: Align(
          alignment: Alignment.bottomCenter,
          child: TextButton(key: const ValueKey('bottom'), onPressed: () => setState(() => taps++), child: Text('taps $taps')),
        ),
      );
}

void main() {
  setUpAll(() => RustLib.initMock(api: _Api()));
  tearDownAll(RustLib.dispose);

  final line = find.byKey(const ValueKey('connection_line'));
  Finder inLine(String text) => find.descendant(of: line, matching: find.text(text));

  Future<ProviderContainer> pump(WidgetTester tester, {double gap = 0, double textScale = 1}) async {
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = const Size(360, 640);
    tester.view.viewPadding = FakeViewPadding(bottom: gap);
    tester.view.padding = FakeViewPadding(bottom: gap);
    tester.platformDispatcher.textScaleFactorTestValue = textScale;
    addTearDown(tester.view.reset);
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    final container = ProviderContainer(overrides: [lifecycleProvider.overrideWith(_Lifecycle.new)]);
    addTearDown(container.dispose);
    final navigatorKey = GlobalKey<NavigatorState>();
    await tester.pumpWidget(UncontrolledProviderScope(
      container: container,
      child: MaterialApp(
        navigatorKey: navigatorKey,
        builder: (context, child) => ConnectionFrame(navigatorKey: navigatorKey, child: child!),
        home: const _Page(),
      ),
    ));
    return container;
  }

  Future<void> apply(WidgetTester tester, ProviderContainer c, AppSettings settings) async {
    c.read(connectionInUseProvider.notifier).apply(_FakeCoin(), settings);
    await tester.pump();
  }

  testWidgets('names each connection and each way to look transactions up', (tester) async {
    final c = await pump(tester);
    final cases = <(AppSettings, List<String>)>[
      (_settings(transport: 0, details: PirMode.off), ['Direct', 'Public lookups']),
      (_settings(transport: 1), ['Tor', 'Private lookups']),
      (_settings(transport: 2, details: PirMode.whenPossible), ['Nym', 'Private lookups when possible']),
      (_settings(transport: 3), ['Proxy', 'Private lookups']),
      (_settings(transport: 2, lwd: 'nym://a.b@c'), ['Nym', 'Private lookups']),
      (_settings(transport: 0, lwd: 'nym://a.b@c'), ['Not connected']),
      (_settings(transport: 0, lwd: 'http://a.onion:9067'), ['Not connected']),
      (_settings(transport: 1, lwd: 'http://a.onion:9067'), ['Tor', 'Private lookups']),
      (_settings(net: 'testnet'), ['Tor']),
      (_settings(offline: true), ['Offline']),
    ];
    for (final (settings, labels) in cases) {
      await apply(tester, c, settings);
      final texts = tester.widgetList<Text>(find.descendant(of: line, matching: find.byType(Text))).map((t) => t.data!);
      expect(texts.where((t) => t.trim() != '·'), labels);
      expect(find.bySemanticsLabel('Connection: ${labels.join(', ')}'), findsOneWidget);
    }
  });

  testWidgets('is there only with an open, unlocked wallet, and the pages keep their state', (tester) async {
    final c = await pump(tester);
    expect(line, findsNothing);
    await tester.tap(find.text('taps 0'));
    await apply(tester, c, _settings());
    expect(line, findsOneWidget);
    expect(find.text('taps 1'), findsOneWidget);
    final lifecycle = c.read(lifecycleProvider.notifier) as _Lifecycle;
    lifecycle.set(true);
    await tester.pump();
    expect(line, findsNothing);
    lifecycle.set(false);
    await tester.pump();
    expect(line, findsOneWidget);
    expect(find.text('taps 1'), findsOneWidget);
  });

  testWidgets('uses the gap of a gesture bar', (tester) async {
    // The gap, and the height the pages have left of 640.
    for (final (gap, height) in [(0.0, 624.0), (24.0, 608.0), (34.0, 606.0), (48.0, 576.0)]) {
      final c = await pump(tester, gap: gap);
      expect(tester.getSize(find.byKey(const ValueKey('page'))).height, 640 - gap, reason: 'without the line');
      await apply(tester, c, _settings());
      expect(tester.getSize(find.byKey(const ValueKey('page'))).height, height, reason: 'gap $gap');
      expect(tester.getBottomLeft(find.byKey(const ValueKey('bottom'))).dy, lessThanOrEqualTo(height), reason: 'the gap is not kept twice');
      expect(tester.getRect(inLine('Tor')).top, greaterThanOrEqualTo(height));
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('the keyboard covers it and takes no more from the page', (tester) async {
    final c = await pump(tester);
    await apply(tester, c, _settings());
    tester.view.viewInsets = const FakeViewPadding(bottom: 300);
    await tester.pump();
    expect(tester.getBottomLeft(find.byKey(const ValueKey('bottom'))).dy, 340);
  });

  testWidgets('fits a small phone with large text', (tester) async {
    final c = await pump(tester, textScale: 3);
    await apply(tester, c, _settings(transport: 3, details: PirMode.whenPossible));
    expect(tester.getSize(line).height, 16);
    expect(tester.getRect(inLine('Private lookups when possible')).right, lessThanOrEqualTo(360));
    await tester.tap(line);
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
  });

  testWidgets('a tap explains it, once, and the line stays above the dialog', (tester) async {
    final c = await pump(tester);
    await apply(tester, c, _settings(details: PirMode.whenPossible));
    await tester.tap(line);
    await tester.pumpAndSettle();
    expect(find.text('https://zec.rocks'), findsOneWidget);
    expect(find.textContaining("Connects through Tor. The server can't see"), findsOneWidget);
    expect(find.textContaining('asked for the others by id'), findsOneWidget);
    await tester.tap(line);
    await tester.pumpAndSettle();
    expect(find.byType(ConnectionDialog), findsOneWidget);
    await tester.tap(find.text('Close'));
    await tester.pumpAndSettle();
    expect(find.byType(ConnectionDialog), findsNothing);
    await tester.tap(line);
    await tester.pumpAndSettle();
    expect(find.byType(ConnectionDialog), findsOneWidget, reason: 'it opens again');
  });

  testWidgets('the dialog warns that Nym is experimental, and of nothing else', (tester) async {
    final c = await pump(tester);
    for (final (transport, matcher) in [(1, findsNothing), (2, findsOneWidget)]) {
      await apply(tester, c, _settings(transport: transport));
      await tester.tap(line);
      await tester.pumpAndSettle();
      expect(find.textContaining(nymWarning), matcher);
      await tester.tap(find.text('Close'));
      await tester.pumpAndSettle();
    }
  });

  test('a long server address loses its middle', () {
    expect(shortServer('https://zec.rocks:443'), 'https://zec.rocks:443');
    final short = shortServer('nym://${'a' * 44}.${'b' * 44}@${'c' * 44}');
    expect(short, 'nym://${'a' * 14}…${'c' * 8}');
  });
}
