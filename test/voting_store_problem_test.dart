import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:zkool/pages/voting.dart';
import 'package:zkool/router.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/voting.dart';
import 'package:zkool/src/rust/api/voting_store.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/store.dart';

import 'platform_fakes.dart';

// Voting data that does not open is reported on the voting page, which
// offers to erase it, unless another program is using it (#1795).

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  VotingStoreProblem? problem;
  Object? eraseError;
  int erased = 0;
  int listed = 0;

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();
  @override
  Future<VotingStoreProblem?> crateApiVotingStoreVotingStoreCheck({required Coin c}) async => problem;
  @override
  Future<void> crateApiVotingStoreVotingStoreErase({required Coin c}) async {
    if (eraseError case final error?) throw error;
    erased++;
    problem = null;
  }

  @override
  Future<List<VotingRoundListItem>> crateApiVotingVotingRoundList({required int account, required Coin c}) async {
    listed++;
    return [];
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Unlocked extends Lifecycle {
  @override
  Future<bool> build() async => false;
}

void main() {
  final api = _Api();
  setUpAll(() {
    silenceRiveHeaders();
    RustLib.initMock(api: api);
  });
  tearDownAll(RustLib.dispose);
  setUp(() {
    api
      ..problem = null
      ..eraseError = null
      ..erased = 0
      ..listed = 0;
  });

  const title = "Voting data can't be opened";
  const damaged = VotingStoreProblem(inUse: false, message: 'file is not a database');

  Future<void> open(WidgetTester tester) async {
    final router = GoRouter(navigatorKey: navigatorKey, routes: [
      GoRoute(path: '/', builder: (context, state) => const VotingPage(account: 1)),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [lifecycleProvider.overrideWith(_Unlocked.new)],
      child: MaterialApp.router(routerConfig: router),
    ));
    await tester.pumpAndSettle();
  }

  testWidgets('voting data that opens is not mentioned', (tester) async {
    await open(tester);
    expect(find.text('No voting rounds'), findsOneWidget);
    expect(find.text(title), findsNothing);
  });

  testWidgets('damaged voting data can be erased, and voting starts over', (tester) async {
    api.problem = damaged;
    await open(tester);
    expect(find.text(title), findsOneWidget);
    expect(find.textContaining('every account in this wallet'), findsOneWidget);
    expect(find.textContaining('funds are not affected'), findsOneWidget);
    expect(api.listed, 0, reason: 'no server is asked');

    await tester.tap(find.text('Erase voting data').last);
    await tester.pumpAndSettle();
    expect(api.erased, 1);
    expect(find.text('No voting rounds'), findsOneWidget);
  });

  testWidgets('declined, it is kept, and offered again from the page', (tester) async {
    api.problem = damaged;
    await open(tester);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(find.text(title), findsNothing);
    expect(api.erased, 0);
    expect(find.text('file is not a database'), findsOneWidget);
    expect(find.text('No voting rounds'), findsNothing);

    await tester.tap(find.text('Erase voting data'));
    await tester.pumpAndSettle();
    expect(find.text(title), findsOneWidget);
    await tester.tap(find.text('Erase voting data').last);
    await tester.pumpAndSettle();
    expect(api.erased, 1);
  });

  testWidgets('voting data in use can only be tried again', (tester) async {
    api.problem = const VotingStoreProblem(inUse: true, message: 'database is locked');
    await open(tester);
    expect(find.text('database is locked'), findsOneWidget);
    expect(find.text('Erase voting data'), findsNothing);

    api.problem = null;
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    expect(find.text('No voting rounds'), findsOneWidget);
    expect(api.erased, 0);
  });

  testWidgets('an erase that fails is reported', (tester) async {
    api
      ..problem = damaged
      ..eraseError = Exception('disk is read-only');
    await open(tester);
    await tester.tap(find.text('Erase voting data').last);
    await tester.pumpAndSettle();
    expect(find.textContaining('disk is read-only'), findsOneWidget);
  });
}
