import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:zkool/pages/tx.dart';
import 'package:zkool/src/rust/api/mempool.dart';
import 'package:zkool/store.dart';

// A mempool transaction must reach the account page and the Mempool page as
// it arrives. `addTx` used to update the state's own map and list and pass
// them back to `copyWith`: the new state compared equal to the old one, and
// Riverpod, which notifies only on a change, told no listener (#1738).

class _Unlocked extends Lifecycle {
  @override
  Future<bool> build() async => false;
}

MempoolAmount _amount(int account, int value) => MempoolAmount(account: account, name: "Account $account", value: value);

void main() {
  test("each transaction and each new block notifies the listeners", () {
    final container = ProviderContainer();
    addTearDown(container.dispose);
    final states = <MempoolState>[];
    container.listen(mempoolProvider, (_, next) => states.add(next));
    final mempool = container.read(mempoolProvider.notifier);

    mempool.addTx("tx1", [_amount(1, 1000)], 250);
    mempool.addTx("tx2", [_amount(1, 500), _amount(2, 700)], 300);
    expect(states, hasLength(2));
    expect(states[0].unconfirmedFunds, {1: 1000});
    expect(states[1].unconfirmedFunds, {1: 1500, 2: 700});
    expect(states[1].unconfirmedTx.map((tx) => tx.$1), ["tx1", "tx2"]);

    mempool.clear();
    expect(states, hasLength(3));
    expect(states[2].unconfirmedFunds, isEmpty);
    expect(states[2].unconfirmedTx, isEmpty);
  });

  test("the state cannot be changed in place", () {
    final container = ProviderContainer();
    addTearDown(container.dispose);
    container.read(mempoolProvider.notifier).addTx("tx1", [_amount(1, 1000)], 250);
    final state = container.read(mempoolProvider);
    expect(() => state.unconfirmedFunds[1] = 0, throwsUnsupportedError);
    expect(() => state.unconfirmedTx.clear(), throwsUnsupportedError);
  });

  // The page data must be recomputed: when it was not, its stale copy still
  // showed the amount, through the map `addTx` changed in place, but nothing
  // told the page to rebuild.
  test("the account page data is recomputed with the unconfirmed amount", () async {
    final container = ProviderContainer(
      overrides: [
        accountPageDataProvider(1).overrideWith(
          (ref) async => const AccountPageData(allAccounts: [], currentAccount: null, syncState: null),
        ),
      ],
    );
    addTearDown(container.dispose);
    final page = fullAccountPageDataProvider(1);
    final shown = <int?>[];
    container.listen(page, (_, next) {
      if (next case AsyncData(:final value)) shown.add(value.mempool.unconfirmedFunds[1]);
    });
    await container.read(page.future);
    expect(shown, [null]);

    container.read(mempoolProvider.notifier).addTx("tx1", [_amount(1, 1000)], 250);
    await container.read(page.future);
    expect(shown, [null, 1000]);
  });

  testWidgets("an open Mempool page lists a transaction as it arrives", (tester) async {
    final container = ProviderContainer(overrides: [lifecycleProvider.overrideWith(_Unlocked.new)]);
    addTearDown(container.dispose);
    await tester.pumpWidget(UncontrolledProviderScope(
      container: container,
      child: const MaterialApp(home: MempoolPage()),
    ));
    await tester.pumpAndSettle();
    expect(find.byType(ListTile), findsNothing);

    container.read(mempoolProvider.notifier).addTx("tx1", [_amount(1, 1000)], 250);
    await tester.pumpAndSettle();
    expect(find.byType(ListTile), findsOneWidget);
    expect(find.text("tx1"), findsOneWidget);
  });
}
