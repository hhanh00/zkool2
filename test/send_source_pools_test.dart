import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:zkool/pages/send.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/sync.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/pay.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/pool_select.dart';

// The Send page's source-pool selector offers only the pools that hold an
// unspent note, ZEC or asset: a pool with nothing to spend is no choice,
// and once Ironwood is active a migrated account's Orchard pool is
// usually such a pool (#1700).

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  List<int> notePools = [];

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  Future<String> crateApiPayBuildPuri({required List<Recipient> recipients}) async => 'zcash:u1recipient';

  @override
  bool crateApiKeyIsTexAddress({required String address, required Coin c}) => false;

  @override
  Future<List<TxNote>> crateApiAccountListNotes({required int account, required Coin c}) async => [
        for (final (i, pool) in notePools.indexed)
          TxNote(id: i, pool: pool, height: 100, tx: i, scope: 0, value: BigInt.one, locked: false, assetDisplay: 'ZEC'),
      ];

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Unlocked extends Lifecycle {
  @override
  Future<bool> build() async => false;
}

Account _account() => Account(
      coin: 0,
      id: 1,
      name: 'account',
      aindex: 0,
      dindex: 0,
      useInternal: true,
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
  TestWidgetsFlutterBinding.ensureInitialized();
  final api = _Api();
  setUpAll(() {
    RustLib.initMock(api: api);
    coinContext.set(coin: _FakeCoin());
  });
  tearDownAll(RustLib.dispose);

  Future<void> pumpSend2(WidgetTester tester) async {
    await tester.pumpWidget(ProviderScope(
      overrides: [
        lifecycleProvider.overrideWith(_Unlocked.new),
        getCategoriesProvider.overrideWith((ref) async => []),
        accountProvider(1).overrideWith((ref) async => AccountData(
              account: _account(),
              pool: 15,
              balance: PoolBalance(field0: Uint64List.fromList([0, 0, 0, 0])),
              transactions: [],
              memos: [],
              notes: [],
              zsas: [],
            )),
      ],
      child: MaterialApp(
        home: Send2Page(
          [Recipient(address: 'u1recipient', amount: BigInt.from(1000), assetBase: Uint8List(32))],
          account: 1,
        ),
      ),
    ));
    await tester.pumpAndSettle();
  }

  test('the pools with notes form a pool mask', () {
    TxNote note(int pool) => TxNote(id: 0, pool: pool, height: 0, tx: 0, scope: 0, value: BigInt.zero, locked: false, assetDisplay: '');
    expect(poolsWithNotes([]), 0);
    expect(poolsWithNotes([note(1), note(3), note(3)]), 2 | 8);
  });

  testWidgets('the source pools hide every pool without a note', (tester) async {
    api.notePools = [1, 3, 3]; // Sapling and Ironwood
    await pumpSend2(tester);

    expect(find.text('Sap'), findsOneWidget);
    expect(find.text('Iwd'), findsOneWidget);
    expect(find.text('Trp'), findsNothing);
    expect(find.text('Orc'), findsNothing, reason: 'Orchard holds no note');
    final selector = tester.widget<PoolSelect>(find.byType(PoolSelect));
    expect(selector.value, 2 | 8, reason: 'every pool shown starts selected');
  });

  testWidgets('the source pools disappear when no pool holds a note', (tester) async {
    api.notePools = [];
    await pumpSend2(tester);

    expect(find.byType(PoolSelect), findsNothing);
    expect(find.text('Source Pools'), findsNothing);
    expect(find.text('Recipient Pays Fee'), findsOneWidget, reason: 'the rest of the page is there');
  });
}
