import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:zkool/pages/accounts.dart';
import 'package:zkool/router.dart' show navigatorKey;
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/theme.dart';

// In the account list, the row of a disabled account is dimmed and has a
// sync-off icon, and its height is not red however old it is.

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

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

class _Synchronizer extends SynchronizerNotifier {
  _Synchronizer(this.initial);
  final SyncState initial;

  @override
  SyncState build() => initial;
}

/// Last synced in 1970, so an enabled one is overdue.
Account _account(int id, {required bool enabled}) => Account(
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
      enabled: enabled,
      internal: false,
      hw: 0,
      height: 100 + id,
      time: 0,
      balance: BigInt.zero,
      incomingOnly: false,
      frost: false,
      fixedInternalChange: false,
    );

final _enabled = _account(1, enabled: true);
final _disabled = _account(2, enabled: false);

SyncState _sync({SyncKind? kind, List<Account> accounts = const []}) =>
    SyncState(start: 0, end: 0, height: 0, time: 0, accounts: accounts, kind: kind);

void main() {
  setUpAll(() => RustLib.initMock(api: _Api()));
  tearDownAll(RustLib.dispose);

  Future<void> pumpList(WidgetTester tester, {SyncState? sync}) async {
    final router = GoRouter(navigatorKey: navigatorKey, routes: [
      GoRoute(path: '/', builder: (context, state) => const AccountListPage()),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [
        appSettingsProvider.overrideWith(_Settings.new),
        getAccountsProvider.overrideWith((ref) async => [_enabled, _disabled]),
        synchronizerProvider.overrideWith(() => _Synchronizer(sync ?? _sync())),
      ],
      child: MaterialApp.router(routerConfig: router),
    ));
    await settle(tester);
  }

  Finder card(Account a) => find.ancestor(of: find.text(a.name), matching: find.byType(AccountCard));
  Finder avatar(Account a) => find.descendant(of: card(a), matching: find.byType(CircleAvatar));
  Finder height(Account a) => find.descendant(of: card(a), matching: find.text('${a.height}'));

  /// The opacity [finder] is drawn with inside its card.
  double opacity(WidgetTester tester, Finder finder) => tester
      .widgetList<Opacity>(find.ancestor(of: finder, matching: find.descendant(of: find.byType(AccountCard), matching: find.byType(Opacity))))
      .fold(1.0, (product, o) => product * o.opacity);

  Color? color(WidgetTester tester, Finder finder) => tester.widget<Text>(finder).style?.color;

  testWidgets('an enabled account is at full strength, red when overdue', (tester) async {
    await pumpList(tester);
    for (final part in [find.text(_enabled.name), avatar(_enabled), height(_enabled)]) {
      expect(opacity(tester, part), 1.0);
    }
    expect(color(tester, height(_enabled)), Colors.red);
    expect(find.descendant(of: card(_enabled), matching: find.byIcon(Icons.sync_disabled)), findsNothing);
  });

  testWidgets('a disabled account is dimmed, with a full strength icon and no red', (tester) async {
    await pumpList(tester);
    final balance = find.descendant(of: card(_disabled), matching: find.textContaining('0.0', findRichText: true)).first;
    for (final part in [find.text(_disabled.name), avatar(_disabled), height(_disabled), balance]) {
      expect(opacity(tester, part), disabledAccountOpacity);
    }
    expect(color(tester, height(_disabled)), isNot(Colors.red));
    final icon = find.descendant(of: card(_disabled), matching: find.byIcon(Icons.sync_disabled));
    expect(icon, findsOneWidget);
    expect(opacity(tester, icon), 1.0);
    expect(find.byTooltip('Disabled: not included in global sync'), findsOneWidget);
    // The rows keep one height (#1636).
    expect(tester.getSize(card(_disabled)).height, tester.getSize(card(_enabled)).height);
  });

  testWidgets('the check of a selected disabled account is at full strength', (tester) async {
    await pumpList(tester);
    await tester.tap(avatar(_disabled));
    await settle(tester);
    expect(find.descendant(of: avatar(_disabled), matching: find.byIcon(Icons.check)), findsOneWidget);
    expect(opacity(tester, avatar(_disabled)), 1.0);
    expect(opacity(tester, find.text(_disabled.name)), disabledAccountOpacity);
  });

  testWidgets('the height of a syncing disabled account is at full strength', (tester) async {
    await pumpList(tester, sync: _sync(kind: SyncKind.manual, accounts: [_disabled]));
    expect(opacity(tester, height(_disabled)), 1.0);
    expect(opacity(tester, find.text(_disabled.name)), disabledAccountOpacity);
  });
}

Future<void> settle(WidgetTester tester) async {
  for (var i = 0; i < 20; i++) {
    await tester.pump(const Duration(milliseconds: 100));
  }
}
