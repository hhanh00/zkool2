// A FROST group signs its voting delegation (#1341). These tests check what
// the pages show for it, with the Rust side mocked: the member's view of a
// loaded delegation request.
import 'dart:async';
import 'dart:typed_data' show Uint8List;

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart' show Uint64List;
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:zkool/pages/tx.dart';
import 'package:zkool/router.dart' show navigatorKey;
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/frost.dart';
import 'package:zkool/src/rust/api/pay.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/lib.dart';
import 'package:zkool/src/rust/pay.dart';
import 'package:zkool/store.dart';

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  /// What the loaded file is: a delegation, or a payment when null.
  VotingDelegationSummary? summary;
  int groupChecks = 0;

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  TxPlan crateApiPayToPlan({required PcztPackage package, required Coin c}) => TxPlan(
        height: 0,
        inputs: const [],
        outputs: const [],
        fee: BigInt.zero,
        canSign: package.canSign,
        canBroadcast: package.canBroadcast,
      );

  @override
  VotingDelegationSummary? crateApiFrostVotingDelegationSummary({required PcztPackage pczt}) => summary;

  @override
  Future<void> crateApiFrostCheckGroupPczt({required int account, required PcztPackage pczt, required Coin c}) async =>
      groupChecks++;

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
        marketInterval: '1d',
        marketStyle: 'candles',
      );
}

Account _account({required bool frost}) => Account(
      coin: 0,
      id: 1,
      name: frost ? 'Group' : 'Mine',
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
      hw: 0,
      frost: frost,
      height: 100,
      time: 0,
      balance: BigInt.zero,
    );

/// A request file as the loader returns it: signable, never broadcast.
PcztPackage _loaded() => PcztPackage(
      pczt: Uint8List(0),
      nSpends: UsizeArray4(Uint64List.fromList([0, 0, 0, 1])),
      saplingIndices: Uint64List(0),
      orchardIndices: Uint64List(0),
      ironwoodIndices: Uint64List.fromList([0]),
      canSign: true,
      canBroadcast: false,
      isIssuance: false,
    );

void main() {
  late _Api api;
  setUpAll(() {
    api = _Api();
    RustLib.initMock(api: api);
  });
  setUp(() {
    api.summary = null;
    api.groupChecks = 0;
  });
  tearDownAll(RustLib.dispose);

  /// Opens the transaction page on [_loaded] for a FROST account or not;
  /// /frost1 records that it was reached.
  Future<void> openTx(WidgetTester tester, {required bool frost}) async {
    // The app has its settings loaded before any page reads them.
    final router = GoRouter(navigatorKey: navigatorKey, routes: [
      GoRoute(
        path: '/',
        builder: (context, state) => Consumer(builder: (context, ref, _) {
          final settings = ref.watch(appSettingsProvider);
          return Scaffold(body: Text(settings.hasValue ? 'Home' : 'Loading'));
        }),
      ),
      GoRoute(path: '/tx', builder: (context, state) => TxPage(_loaded(), account: 1)),
      GoRoute(path: '/frost1', builder: (context, state) => const Scaffold(body: Text('Frost page 1'))),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [
        lifecycleProvider.overrideWith(_Unlocked.new),
        appSettingsProvider.overrideWith(_Settings.new),
        getAccountsProvider.overrideWith((ref) async => [_account(frost: frost)]),
      ],
      child: MaterialApp.router(routerConfig: router),
    ));
    await tester.pumpAndSettle();
    expect(find.text('Home'), findsOneWidget);
    unawaited(router.push<void>('/tx'));
    await tester.pumpAndSettle();
  }

  testWidgets('a member sees the round and weight a delegation states, and co-signs it', (tester) async {
    api.summary = VotingDelegationSummary(
      memo: 'I am authorizing this hotkey managed by my wallet to vote on FROST Group Poll.\nAmount: 1.50000000 ZEC.',
      roundName: 'FROST Group Poll',
      weight: BigInt.from(150000000),
    );
    await openTx(tester, frost: true);
    expect(find.text('Voting Delegation'), findsOneWidget);
    expect(find.text('Group'), findsOneWidget);
    expect(find.text('FROST Group Poll'), findsOneWidget);
    expect(find.textContaining('1.5'), findsOneWidget);
    expect(find.textContaining('cannot be broadcast'), findsOneWidget);
    // No payment action is offered for a delegation.
    expect(find.byIcon(Icons.send), findsNothing);
    expect(find.byIcon(Icons.save), findsNothing);

    await tester.tap(find.text('Co-sign'));
    await tester.pumpAndSettle();
    expect(api.groupChecks, 1);
    expect(find.text('Frost page 1'), findsOneWidget);
  });

  testWidgets('a delegation whose memo states no round shows the memo', (tester) async {
    api.summary = const VotingDelegationSummary(memo: 'something else');
    await openTx(tester, frost: true);
    expect(find.text('Voting Delegation'), findsOneWidget);
    expect(find.text('something else'), findsOneWidget);
    expect(find.text('Co-sign'), findsOneWidget);
  });

  testWidgets('an account that is no group cannot co-sign a delegation', (tester) async {
    api.summary = VotingDelegationSummary(roundName: 'Poll', weight: BigInt.one);
    await openTx(tester, frost: false);
    expect(find.text('Voting Delegation'), findsOneWidget);
    expect(find.text('Co-sign'), findsNothing);
    expect(find.textContaining('Only a FROST group account'), findsOneWidget);
  });

  testWidgets('a payment keeps the transaction page', (tester) async {
    await openTx(tester, frost: true);
    expect(find.text('Transaction'), findsOneWidget);
    expect(find.text('Voting Delegation'), findsNothing);
  });
}
