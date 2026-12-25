import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:rive/rive.dart' show RiveFile;
import 'package:zkool/pages/sweep.dart';
import 'package:zkool/router.dart' show navigatorKey;
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/details.dart';
import 'package:zkool/src/rust/api/sweep.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/store.dart';

// The transparent scan runs in a keepAlive provider, so closing its dialog
// used to leave the scan running against the account while the editor
// became reachable (#1545). Closing the dialog now cancels a running scan,
// the way Stop does.

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

/// A scanner whose run reports one address and then stays open. Like the
/// real one, cancel only flags the scan; the stream ends on its own later,
/// by which time the page has let go of its subscription. The async
/// onCancel gives the subscription's cancel a future the widget tester
/// pumps; the SDK's default completed future lives in the root zone.
class _FakeScanner implements TransparentScanner {
  int cancels = 0;
  bool? public;
  final progress = StreamController<ScanEvent>(onCancel: () async {});

  @override
  Future<void> cancel() async {
    cancels += 1;
  }

  @override
  Stream<ScanEvent> run({
    required int endHeight,
    required int gapLimit,
    required int account,
    required bool publicLookup,
    required Coin c,
  }) {
    public = publicLookup;
    progress.add(const ScanEvent.address(address: 't1scanning'));
    return progress.stream;
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  final scanners = <_FakeScanner>[];

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  Future<TransparentScanner> crateApiSweepTransparentScannerNew() async {
    final scanner = _FakeScanner();
    scanners.add(scanner);
    return scanner;
  }

  @override
  Future<int> crateApiNetworkGetCurrentHeight({required Coin c}) async => 3123456;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Settings extends AppSettingsNotifier {
  @override
  Future<AppSettings> build() async => AppSettings(
        dbName: '',
        net: '',
        isLightNode: false,
        lwd: '',
        blockExplorer: '',
        syncInterval: '',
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
        marketInterval: "1d",
        marketStyle: "candles",
        privateDetails: const PrivateDetails(mode: PirMode.whenPossible, server: ''),
      );
}

Account _account(int id, String name) => Account(
      coin: 0,
      id: id,
      name: name,
      aindex: 0,
      dindex: 0,
      useInternal: false,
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

void main() {
  late _Api api;
  setUpAll(() {
    api = _Api();
    RustLib.initMock(api: api);
    coinContext.set(coin: _FakeCoin());
    // The dialog is an AwesomeDialog with a Rive header; take Rive's one
    // initialisation failure in a guarded zone, as the other page tests do.
    runZonedGuarded(() => unawaited(RiveFile.initialize()), (_, __) {});
  });
  setUp(() => api.scanners.clear());
  tearDownAll(RustLib.dispose);

  /// Pumps through dialog animations; pumpAndSettle never settles on them.
  Future<void> settle(WidgetTester tester) async {
    for (var i = 0; i < 10; i++) {
      await tester.pump(const Duration(milliseconds: 200));
    }
  }

  late ProviderContainer container;

  Future<void> openDialog(WidgetTester tester) async {
    final router = GoRouter(navigatorKey: navigatorKey, routes: [
      GoRoute(
        path: '/',
        builder: (context, state) => Consumer(builder: (context, ref, _) {
          return Scaffold(
            body: TextButton(
              onPressed: () => showTransparentScan(ref, context, 1),
              child: const Text('Scan'),
            ),
          );
        }),
      ),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [
        getAccountsProvider.overrideWith((ref) async => [_account(1, 'Savings')]),
        appSettingsProvider.overrideWith(_Settings.new),
      ],
      child: MaterialApp.router(routerConfig: router),
    ));
    await tester.pumpAndSettle();
    container = ProviderScope.containerOf(tester.element(find.text('Scan')));
    await tester.tap(find.text('Scan'));
    await settle(tester);
    expect(find.text('Run'), findsOneWidget);
  }

  Future<void> tapDialog(WidgetTester tester, String label) async {
    expect(find.text(label), findsOneWidget);
    await tester.tap(find.text(label));
    await settle(tester);
  }

  testWidgets('closing the dialog cancels a running scan', (tester) async {
    await openDialog(tester);
    await tapDialog(tester, 'Run');
    expect(find.text('Stop'), findsOneWidget, reason: 'the scan is running');
    expect(find.text('t1scanning'), findsOneWidget);

    await tapDialog(tester, 'Close');
    expect(find.text('Stop'), findsNothing, reason: 'the dialog is gone');
    expect(api.scanners.single.cancels, 1);
    final scan = container.read(transparentScanProvider.notifier);
    expect(scan.running, isFalse);
    expect(scan.scanner, isNull);
  });

  testWidgets('closing the dialog with no scan running cancels nothing', (tester) async {
    await openDialog(tester);
    await tapDialog(tester, 'Close');
    expect(api.scanners, isEmpty);
    expect(find.text('Run'), findsNothing);
  });

  testWidgets('a failed private lookup asks before a public scan, and the scan can run again', (tester) async {
    await openDialog(tester);
    await tapDialog(tester, 'Run');
    final first = api.scanners.single;
    expect(first.public, isFalse);
    first.progress.add(const ScanEvent.privateLookup(attempt: 2, attempts: 3));
    await settle(tester);
    expect(find.textContaining('block check failed, attempt 2 of 3'), findsOneWidget);
    first.progress.add(const ScanEvent.privateLookupFailed(reason: 'server down'));
    unawaited(first.progress.close());
    await settle(tester);
    expect(find.textContaining('privately: server down. The scan stopped'), findsOneWidget);
    expect(find.textContaining('(accounts: Savings). It applies to this scan only.'), findsOneWidget);
    expect(find.text('Scan Completed'), findsNothing);

    await tapDialog(tester, 'Look up publicly');
    expect(api.scanners, hasLength(2));
    expect(api.scanners.last.public, isTrue);
    expect(find.text('Stop'), findsOneWidget);

    // The agreement was for that scan.
    unawaited(api.scanners.last.progress.close());
    await settle(tester);
    await tapDialog(tester, 'Run');
    expect(api.scanners, hasLength(3));
    expect(api.scanners.last.public, isFalse);
    await tapDialog(tester, 'Close');
    // The "Scan Completed" toast.
    await tester.pump(const Duration(seconds: 10));
  });
}
