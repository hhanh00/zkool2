import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show AnyhowException;
import 'package:flutter_test/flutter_test.dart';
import 'package:zkool/router.dart' show navigatorKey;
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/details.dart';
import 'package:zkool/src/rust/api/sync.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/private_lookup.dart';
import 'package:zkool/widgets/sync_status.dart';

// A sync whose private lookup of the transparent addresses fails stops, and
// asks nothing publicly unless the user says so, for that sync only (#1800).

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  final streams = <StreamController<SyncEvent>>[];

  /// The accounts of each sync, and whether it was allowed to go public.
  final requests = <(List<int>, bool)>[];

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  Stream<SyncEvent> crateApiSyncSynchronize({
    required List<int> accounts,
    required int currentHeight,
    required int checkpointAge,
    required bool fast,
    required bool publicLookup,
    required Coin c,
  }) {
    // The async onCancel gives the cancel a future the tester pumps.
    final stream = StreamController<SyncEvent>(onCancel: () async {});
    streams.add(stream);
    requests.add((accounts, publicLookup));
    return stream.stream;
  }

  @override
  Future<int> crateApiNetworkGetCurrentHeight({required Coin c}) async => 100;

  @override
  Future<void> crateApiDetailsFetchTxDetails({required List<int> accounts, required Coin c}) async {}

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Lock extends Lifecycle {
  final bool isLocked;

  _Lock(this.isLocked);

  @override
  Future<bool> build() async => isLocked;
}

class _Settings extends AppSettingsNotifier {
  final PirMode mode;

  _Settings(this.mode);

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
        privateDetails: PrivateDetails(mode: mode, server: ''),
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

const _notice = 'Not synced: the private lookup failed';

void main() {
  final api = _Api();
  setUpAll(() {
    RustLib.initMock(api: api);
    coinContext.set(coin: _FakeCoin());
  });
  tearDownAll(RustLib.dispose);
  setUp(() {
    api.streams.clear();
    api.requests.clear();
  });

  late ProviderContainer container;
  late SynchronizerNotifier synchronizer;
  final accounts = [_account(1, 'Savings'), _account(2, 'Daily')];

  /// A page with the notices of the account list and of account 2, the sync
  /// status of the account page, and the list's for account 1.
  Future<void> open(WidgetTester tester, {PirMode mode = PirMode.whenPossible, bool locked = false}) async {
    await tester.pumpWidget(ProviderScope(
      overrides: [
        appSettingsProvider.overrideWith(() => _Settings(mode)),
        getAccountsProvider.overrideWith((ref) async => accounts),
        lifecycleProvider.overrideWith(() => _Lock(locked)),
      ],
      child: MaterialApp(
        navigatorKey: navigatorKey,
        home: Scaffold(
          body: Consumer(builder: (context, ref, _) {
            ref.watch(lifecycleProvider);
            return Column(children: [
              const PrivateLookupNotice(),
              const PrivateLookupNotice(account: 2),
              const SyncStatus(),
              SizedBox(width: 250, child: SmallProgressWidget(accounts.first)),
            ]);
          }),
        ),
      ),
    ));
    await tester.pumpAndSettle();
    container = ProviderScope.containerOf(tester.element(find.byType(Scaffold)));
    // As the splash does before any page.
    await container.read(appSettingsProvider.future);
    synchronizer = container.read(synchronizerProvider.notifier);
  }

  Future<void> settle(WidgetTester tester) async {
    for (var i = 0; i < 5; i++) {
      await tester.pump(const Duration(milliseconds: 200));
    }
  }

  Future<void> start(WidgetTester tester, List<Account> accounts, {SyncKind kind = SyncKind.manual}) async {
    unawaited(synchronizer.startSynchronize(accounts, currentHeight: 100, kind: kind));
    await settle(tester);
  }

  /// The sync in flight ends, on a failed private lookup or well.
  Future<void> finish(WidgetTester tester, {String? failure}) async {
    final stream = api.streams.last;
    stream.add(failure == null
        ? const SyncEvent.finished(outcome: SyncOutcome.synced(height: 100))
        : SyncEvent.privateLookupFailed(reason: failure));
    unawaited(stream.close());
    await settle(tester);
  }

  testWidgets('a sync the user started asks at once, and goes public for that sync only', (tester) async {
    await open(tester);
    await start(tester, accounts);
    await finish(tester, failure: 'server down');
    expect(find.text('Private lookup failed'), findsOneWidget);
    expect(
      find.text('Your transparent addresses could not be looked up privately: server down. '
          'The sync stopped, and nothing was asked publicly.'),
      findsOneWidget,
    );
    expect(
      find.text('A public lookup shows the server which transparent addresses are yours '
          '(accounts: Savings, Daily). It applies to this sync only.'),
      findsOneWidget,
    );
    expect(api.requests, hasLength(1), reason: 'nothing runs before the answer');

    await tester.tap(find.text('Look up publicly'));
    await settle(tester);
    expect(api.requests.last.$2, isTrue);
    await finish(tester);
    expect(synchronizer.syncInProgress, isFalse);
    expect(find.text(_notice), findsNothing);

    await start(tester, accounts);
    expect(api.requests.last.$2, isFalse, reason: 'the agreement is forgotten');
    await finish(tester);
  });

  testWidgets('Try again looks up privately, and Cancel asks nothing more', (tester) async {
    await open(tester);
    await start(tester, accounts);
    await finish(tester, failure: 'server down');
    await tester.tap(find.text('Try again'));
    await settle(tester);
    await finish(tester, failure: 'still down');
    expect(find.textContaining('still down'), findsOneWidget);
    await tester.tap(find.text('Cancel'));
    await settle(tester);
    expect(api.requests.map((r) => r.$2), [false, false]);
    expect(synchronizer.syncInProgress, isFalse);
    expect(find.text(_notice), findsNWidgets(2));
  });

  testWidgets('with Always no public lookup is offered', (tester) async {
    await open(tester, mode: PirMode.always);
    await start(tester, accounts);
    await finish(tester, failure: 'server down');
    expect(find.text('Try again'), findsOneWidget);
    expect(find.text('Look up publicly'), findsNothing);
    expect(find.textContaining('set Private transaction details to When possible in Settings'), findsOneWidget);
    await tester.tap(find.text('Cancel'));
    await settle(tester);
  });

  testWidgets('an automatic sync shows a notice, not the question, until one succeeds', (tester) async {
    await open(tester);
    await start(tester, [accounts.first], kind: SyncKind.auto);
    await finish(tester, failure: 'server down');
    expect(find.text('Private lookup failed'), findsNothing);
    expect(find.text(_notice), findsOneWidget, reason: 'on the list; account 2 did not fail');

    // The next schedule tries privately again.
    await start(tester, [accounts.first], kind: SyncKind.auto);
    expect(api.requests.last.$1, [1]);
    expect(api.requests.last.$2, isFalse);
    await finish(tester);
    expect(find.text(_notice), findsNothing);
  });

  testWidgets('Resolve asks the question and syncs the accounts that failed', (tester) async {
    await open(tester);
    await start(tester, [accounts.last], kind: SyncKind.auto);
    await finish(tester, failure: 'server down');
    expect(find.text(_notice), findsNWidgets(2));
    await tester.tap(find.text('Resolve').last);
    await settle(tester);
    expect(find.textContaining('(accounts: Daily)'), findsOneWidget);
    await tester.tap(find.text('Look up publicly'));
    await settle(tester);
    expect(api.requests.last.$1, [2]);
    expect(api.requests.last.$2, isTrue);
    await finish(tester);
    expect(find.text(_notice), findsNothing);
  });

  testWidgets('the private lookup and its attempts are shown until the scan goes on', (tester) async {
    await open(tester);
    final height = tester.getSize(find.byType(SmallProgressWidget)).height;
    await start(tester, [accounts.first], kind: SyncKind.auto);
    api.streams.last.add(const SyncEvent.privateLookup(attempt: 1, attempts: 3));
    await settle(tester);
    expect(find.text('Looking up transparent addresses privately'), findsOneWidget);
    expect(find.text('Private lookup'), findsOneWidget);
    api.streams.last.add(const SyncEvent.privateLookup(attempt: 2, attempts: 3));
    await settle(tester);
    expect(
      find.text('Looking up transparent addresses privately: block check failed, attempt 2 of 3'),
      findsOneWidget,
    );
    expect(find.text('Private lookup, attempt 2 of 3'), findsOneWidget);
    expect(tester.getSize(find.byType(SmallProgressWidget)).height, height, reason: 'the row does not move');

    api.streams.last.add(const SyncEvent.progress(height: 150, time: 0));
    await settle(tester);
    expect(find.textContaining('rivate'), findsNothing);
    expect(find.text('150'), findsOneWidget);
    await finish(tester);
  });

  testWidgets('a failed sync counts down to its next attempt, and Retry now skips the wait', (tester) async {
    await open(tester);
    synchronizer.retryDelay = (_) => const Duration(seconds: 30);
    await start(tester, [accounts.first]);
    Future<void> fail() async {
      api.streams.last.addError(AnyhowException('Cannot synchronize\n\nCaused by:\n    connection reset'));
      await tester.pump();
      await tester.pump();
    }

    await fail();
    expect(find.text('Sync failed: connection reset.'), findsOneWidget);
    expect(find.text('Next attempt in 30 s (1 of 10)'), findsOneWidget);
    expect(find.text('Retrying in 30 s (1 of 10)'), findsOneWidget);
    await tester.pump(const Duration(seconds: 6));
    expect(find.text('Next attempt in 24 s (1 of 10)'), findsOneWidget);
    expect(find.text('Retrying in 24 s (1 of 10)'), findsOneWidget);
    expect(api.requests, hasLength(1));

    await tester.tap(find.text('Retry now'));
    await settle(tester);
    expect(api.requests, hasLength(2));
    expect(find.text('Attempt 1 of 10'), findsOneWidget);
    expect(find.text('Retry now'), findsNothing);

    // Without it, the wait runs out by itself.
    await fail();
    expect(find.text('Next attempt in 30 s (2 of 10)'), findsOneWidget);
    await tester.pump(const Duration(seconds: 31));
    await settle(tester);
    expect(api.requests, hasLength(3));
    expect(find.text('Attempt 2 of 10'), findsOneWidget);
    api.streams.last.add(const SyncEvent.progress(height: 150, time: 0));
    await settle(tester);
    expect(find.textContaining('of 10'), findsNothing, reason: 'it makes progress');
    await finish(tester);
  });

  testWidgets('a locked app shows no question over the lock', (tester) async {
    await open(tester, locked: true);
    await start(tester, accounts);
    await finish(tester, failure: 'server down');
    expect(find.text('Private lookup failed'), findsNothing);
    expect(synchronizer.syncInProgress, isFalse);
    expect(find.text(_notice), findsNWidgets(2));
  });
}
