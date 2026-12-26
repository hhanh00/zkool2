import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:zkool/pages/lwd_select.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/network.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/store.dart';

import 'server_choice_test.dart' show draft, server;

// The Nym endpoint is a row of the server list, as the onion services are.

class _Coin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  FutureOr<List<LWDInfo>> Function() list = () => [];

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _Coin();
  @override
  Future<List<LWDInfo>> crateApiNetworkQueryLwdList({required Coin c}) async => list();
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Settings extends AppSettingsNotifier {
  final String net;
  _Settings(this.net);
  @override
  Future<AppSettings> build() async => draft().copyWith(net: net);
}

void main() {
  final api = _Api();
  setUpAll(() => RustLib.initMock(api: api));
  tearDownAll(RustLib.dispose);

  final nym = find.text(defaultNymUrl);

  Future<List<ServerChoice?>> open(WidgetTester tester, {String net = 'mainnet'}) async {
    await tester.binding.setSurfaceSize(const Size(400, 800));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final picked = <ServerChoice?>[];
    await tester.pumpWidget(ProviderScope(
      key: UniqueKey(),
      overrides: [appSettingsProvider.overrideWith(() => _Settings(net))],
      child: MaterialApp(
        home: Builder(
          builder: (context) => TextButton(
            onPressed: () async =>
                picked.add(await Navigator.of(context).push(MaterialPageRoute<ServerChoice>(builder: (_) => const LWDSelectPage()))),
            child: const Text('open'),
          ),
        ),
      ),
    ));
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    return picked;
  }

  testWidgets('the Nym row is picked like the others', (tester) async {
    api.list = () => [server('https://zec.rocks:443')];
    final picked = await open(tester);
    expect(find.text('https://zec.rocks:443'), findsOneWidget);
    expect(find.text('2 servers'), findsOneWidget);
    await tester.tap(nym);
    await tester.pumpAndSettle();
    expect(picked.single, ServerChoice.nym(defaultNymUrl));
    expect(tester.takeException(), isNull);
  });

  testWidgets('it is there when the list is empty or fails', (tester) async {
    api.list = () => [];
    await open(tester);
    expect(find.text('No servers available'), findsOneWidget);
    expect(nym, findsOneWidget);
    api.list = () => throw Exception('no network');
    await open(tester);
    expect(find.textContaining('no network'), findsOneWidget);
    expect(nym, findsOneWidget);
  });

  testWidgets('it is not there off Mainnet, nor among the offline servers', (tester) async {
    api.list = () => [server('https://zec.rocks:443')];
    await open(tester, net: 'testnet');
    expect(nym, findsNothing);
    await open(tester);
    await tester.tap(find.text('Offline'));
    await tester.pumpAndSettle();
    expect(nym, findsNothing);
  });
}
