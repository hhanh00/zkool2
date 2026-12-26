import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_form_builder/flutter_form_builder.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:zkool/pages/account.dart';
import 'package:zkool/router.dart' show navigatorKey, routeObserver;
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart' show birthHeightHelper;

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  final updates = <AccountUpdate>[];
  final resets = <int>[];

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  int crateApiAccountRoundBirthHeight({required int height}) => height < 1000 ? 1 : height - height % 1000;

  @override
  Future<void> crateApiAccountUpdateAccount({required AccountUpdate update, required Coin c}) async {
    updates.add(update);
  }

  @override
  Future<void> crateApiAccountResetSync({required int id, required Coin c}) async {
    resets.add(id);
  }

  // The page looks up the FROST parameters to offer the ZIP 2005 upgrade;
  // these accounts are not FROST accounts.
  @override
  Future<FrostParams?> crateApiAccountGetAccountFrostParams({required int account, required Coin c}) async => null;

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
        offline: true,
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
      );
}

Account _account({int id = 1, int birth = 100, bool fixedInternalChange = false}) => Account(
      coin: 3,
      id: id,
      name: 'Original',
      aindex: 0,
      dindex: 0,
      useInternal: false,
      birth: birth,
      folder: const Folder(id: 0, name: ''),
      position: 0,
      hidden: false,
      saved: true,
      enabled: true,
      internal: false,
      incomingOnly: false,
      fixedInternalChange: fixedInternalChange,
      hw: 0,
      height: 100,
      time: 0,
      balance: BigInt.zero,
      frost: false,
    );

const fixedInternalChangeTooltip =
    'Fixed by the key type: Ledger, incoming-only and single transparent key accounts cannot switch';

void main() {
  late _Api api;
  var accountLoads = 0;
  setUpAll(() {
    api = _Api();
    RustLib.initMock(api: api);
  });
  setUp(() {
    accountLoads = 0;
    api.updates.clear();
    api.resets.clear();
  });
  tearDownAll(RustLib.dispose);

  Future<GoRouter> openEditor(WidgetTester tester, {List<Account>? accounts}) async {
    final key = GlobalKey<AccountEditPageState>();
    final router = GoRouter(navigatorKey: navigatorKey, observers: [routeObserver], routes: [
      GoRoute(
        path: '/',
        builder: (context, state) => const Scaffold(body: Text('Account list')),
      ),
      GoRoute(
        path: '/edit',
        builder: (context, state) => AccountEditPage(accounts ?? [_account()], key: key),
        onExit: (context, state) => key.currentState?.confirmLeave() ?? true,
      ),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [
        lifecycleProvider.overrideWith(_Unlocked.new),
        appSettingsProvider.overrideWith(_Settings.new),
        getFoldersProvider.overrideWith((ref) async => []),
        getAccountsProvider.overrideWith((ref) async {
          accountLoads++;
          return [];
        }),
      ],
      child: MaterialApp.router(
        routerConfig: router,
        // As in the app, something outside the pages watches the accounts. A
        // page below another one is paused and would not schedule a refresh.
        builder: (context, child) => Consumer(
          builder: (context, ref, _) {
            ref.watch(getAccountsProvider);
            return child!;
          },
        ),
      ),
    ));
    unawaited(router.push<void>('/edit'));
    await tester.pumpAndSettle();
    return router;
  }

  testWidgets('unchanged account leaves without a prompt or update', (tester) async {
    final router = await openEditor(tester);
    router.pop();
    await tester.pumpAndSettle();
    expect(find.text('Account list'), findsOneWidget);
    expect(api.updates, isEmpty);
  });

  // The page is removed while the navigator rebuilds, when no provider may
  // schedule a refresh.
  testWidgets('leaving reloads the account list without an exception', (tester) async {
    final router = await openEditor(tester);
    expect(accountLoads, 1);
    router.pop();
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    expect(find.text('Account list'), findsOneWidget);
    expect(accountLoads, 2);
  });

  testWidgets('edits stay local; stay blocks exit and discard leaves without saving', (tester) async {
    final router = await openEditor(tester);
    await tester.enterText(find.byType(TextField).first, 'Draft');
    expect(api.updates, isEmpty);
    router.pop();
    await tester.pumpAndSettle();
    await tester.tap(find.text('Stay'));
    await tester.pumpAndSettle();
    expect(find.text('Account Edit'), findsOneWidget);
    expect(find.text('Draft'), findsOneWidget);
    router.go('/');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Leave without saving'));
    await tester.pumpAndSettle();
    expect(find.text('Account list'), findsOneWidget);
    expect(api.updates, isEmpty);
    expect(api.resets, isEmpty);
  });

  testWidgets('saving a name change does not reset sync data', (tester) async {
    final router = await openEditor(tester);
    await tester.enterText(find.byType(TextField).first, 'Renamed');
    router.pop();
    await tester.pumpAndSettle();
    expect(find.textContaining('clear the affected accounts'), findsNothing);
    await tester.tap(find.text('Save and leave'));
    await tester.pumpAndSettle();
    expect(api.updates.single.name, 'Renamed');
    expect(api.resets, isEmpty);
  });

  testWidgets('invalid birth height keeps the form open without saving', (tester) async {
    final router = await openEditor(tester);
    await tester.enterText(find.byType(TextField).at(1), '');
    router.pop();
    await tester.pumpAndSettle();
    await tester.tap(find.text('Save and leave'));
    await tester.pumpAndSettle();
    expect(find.text('Account Edit'), findsOneWidget);
    expect(find.text('Enter a valid birth height'), findsOneWidget);
    expect(api.updates, isEmpty);
    expect(api.resets, isEmpty);
  });

  testWidgets('birth height changes warn and reset only after save confirmation', (tester) async {
    final router = await openEditor(tester);
    await tester.enterText(find.byType(TextField).at(1), '2500750');
    expect(api.updates, isEmpty);
    expect(api.resets, isEmpty);
    router.pop();
    await tester.pumpAndSettle();
    expect(find.textContaining('clear the affected accounts'), findsOneWidget);
    await tester.tap(find.text('Save and leave'));
    await tester.pumpAndSettle();
    expect(api.updates.single.birth, 2500000);
    expect(api.resets, [1]);
    expect(find.text('Account list'), findsOneWidget);
  });

  testWidgets('a birth height that rounds to the stored one changes nothing (#1787)', (tester) async {
    final router = await openEditor(tester, accounts: [_account(birth: 2500000)]);
    expect(find.text(birthHeightHelper), findsOneWidget);
    await tester.enterText(find.byType(TextField).at(1), '2500750');
    router.pop();
    await tester.pumpAndSettle();
    expect(find.text('Account list'), findsOneWidget, reason: 'nothing to confirm');
    expect(api.updates, isEmpty);
    expect(api.resets, isEmpty);
  });

  testWidgets('an exact birth height from before the rounding stays when something else changes', (tester) async {
    final router = await openEditor(tester, accounts: [_account(birth: 2500750)]);
    await tester.enterText(find.byType(TextField).first, 'Renamed');
    router.pop();
    await tester.pumpAndSettle();
    expect(find.textContaining('clear the affected accounts'), findsNothing);
    await tester.tap(find.text('Save and leave'));
    await tester.pumpAndSettle();
    expect(api.updates.single.birth, isNull);
    expect(api.resets, isEmpty);
  });

  testWidgets('internal change is staged and reset on confirmed exit', (tester) async {
    final router = await openEditor(tester);
    await tester.tap(find.text('Use Internal Change'));
    await tester.pump();
    expect(api.updates, isEmpty);
    router.pop();
    await tester.pumpAndSettle();
    expect(find.textContaining('clear the affected accounts'), findsOneWidget);
    await tester.tap(find.text('Save and leave'));
    await tester.pumpAndSettle();
    expect(api.updates.single.useInternal, true);
    expect(api.resets, [1]);
  });

  bool internalChangeEnabled(WidgetTester tester) => tester
      .widget<FormBuilderCheckbox>(
          find.byWidgetPredicate((w) => w is FormBuilderCheckbox && w.name == 'useInternal'))
      .enabled;

  testWidgets('internal change can be switched when the key allows it', (tester) async {
    await openEditor(tester);
    expect(internalChangeEnabled(tester), isTrue);
    expect(find.byTooltip('Use an internal address for change (ZIP 316)'), findsOneWidget);
  });

  testWidgets('internal change is disabled when the key type fixes it', (tester) async {
    final router = await openEditor(tester, accounts: [_account(fixedInternalChange: true)]);
    expect(internalChangeEnabled(tester), isFalse);
    expect(find.byTooltip(fixedInternalChangeTooltip), findsOneWidget);
    await tester.tap(find.text('Use Internal Change'));
    await tester.pump();
    router.pop();
    await tester.pumpAndSettle();
    expect(find.text('Account list'), findsOneWidget, reason: 'nothing changed, so nothing to confirm');
    expect(api.updates, isEmpty);
  });

  testWidgets('a selection with one fixed account disables internal change for all', (tester) async {
    await openEditor(tester, accounts: [_account(), _account(id: 2, fixedInternalChange: true)]);
    expect(internalChangeEnabled(tester), isFalse);
    expect(find.byTooltip(fixedInternalChangeTooltip), findsOneWidget);
  });
}
