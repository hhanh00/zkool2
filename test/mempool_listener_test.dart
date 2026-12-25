import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/mempool.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/store.dart';

import 'platform_fakes.dart';

// One mempool listener at a time, on the connection the wallet is set to: a
// transport changed in Settings used not to reach the running one (#1785).

class _FakeCoin implements Coin {
  final String name;
  _FakeCoin(this.name);

  @override
  Coin setLwd({required int serverType, required String url}) => _FakeCoin("$name $url");
  @override
  Coin setTransport({required int transport}) => _FakeCoin("$name transport=$transport");
  @override
  Coin setProxy({required String proxy}) => this;
  @override
  Coin setOffline({required bool offline}) => _FakeCoin("$name offline=$offline");

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

/// Like the Rust one: a new run and a cancel both end the current stream.
class _FakeMempool implements Mempool {
  final runs = <String>[];
  final streams = <StreamController<MempoolMsg>>[];

  Iterable<StreamController<MempoolMsg>> get open => streams.where((s) => !s.isClosed);

  @override
  Future<void> cancel() async {
    for (final s in open.toList()) {
      unawaited(s.close());
    }
  }

  @override
  Stream<MempoolMsg> run({required Coin c}) {
    unawaited(cancel());
    runs.add((c as _FakeCoin).name);
    final s = StreamController<MempoolMsg>();
    streams.add(s);
    return s.stream;
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  @override
  bool crateApiNetworkIsValidNymUrl({required String url}) => url.startsWith('nym://');

  int syncsCancelled = 0;

  @override
  Future<List<Account>> crateApiAccountListAccounts({required Coin c}) async => [_account()];
  @override
  Future<int> crateApiNetworkGetCurrentHeight({required Coin c}) async => 100;

  @override
  Future<void> crateApiSyncCancelSync({required Coin c}) async => syncsCancelled++;
  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin("none");
  @override
  Future<void> crateApiDbPutProp({required String key, required String value, required Coin c}) async {}
  @override
  Future<String?> crateApiDbGetProp({required String key, required Coin c}) async => null;
  @override
  Future<String> crateApiNetworkGetNetworkName({required Coin c}) async => "mainnet";
  @override
  void crateApiInitSetExpertMode({required bool enabled}) {}

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

/// Synced to the tip, so that no sync starts.
Account _account() => Account(
      coin: 0,
      id: 1,
      name: "a",
      aindex: 0,
      dindex: 0,
      useInternal: false,
      birth: 1,
      folder: const Folder(id: 0, name: ""),
      position: 0,
      hidden: false,
      saved: true,
      enabled: true,
      internal: false,
      incomingOnly: false,
      fixedInternalChange: false,
      hw: 0,
      frost: false,
      height: 100,
      time: 0,
      balance: BigInt.zero,
    );

MempoolMsg _tx(String id) => MempoolMsg.txId(
      MempoolTx(txid: id, amounts: [MempoolAmount(account: 1, name: "a", value: 1000)], notes: [], size: 250),
    );

void main() {
  final api = _Api();
  setUpAll(() => RustLib.initMock(api: api));
  tearDownAll(RustLib.dispose);

  late _FakeMempool fake;
  late ProviderContainer container;
  late MempoolNotifier listener;

  setUp(() async {
    useInMemoryPrefs({});
    fake = _FakeMempool();
    mempool = fake;
    coinContext.set(coin: _FakeCoin("first"));
    container = ProviderContainer();
    await container.read(appSettingsProvider.future);
    listener = container.read(mempoolProvider.notifier);
  });
  tearDown(() async {
    container.read(synchronizerProvider.notifier).stopAutoSync();
    await listener.stopMempoolListener();
    container.dispose();
  });

  test("a new run replaces the listener", () async {
    unawaited(listener.runMempoolListener());
    await pumpEventQueue();
    fake.streams.single.add(_tx("old"));
    await pumpEventQueue();
    expect(container.read(mempoolProvider).unconfirmedTx, hasLength(1));

    coinContext.set(coin: _FakeCoin("second"));
    unawaited(listener.runMempoolListener());
    await pumpEventQueue();
    expect(fake.runs, ["first", "second"]);
    expect(fake.open, hasLength(1));
    expect(container.read(mempoolProvider).unconfirmedTx, isEmpty, reason: "what the first one found is gone");

    // Past the delay before a listener reconnects: the first one has left.
    await Future<void>.delayed(const Duration(seconds: 6));
    expect(fake.runs, ["first", "second"]);
  });

  test("a stopped listener does not reconnect", () async {
    unawaited(listener.runMempoolListener());
    await pumpEventQueue();
    await listener.stopMempoolListener();
    await Future<void>.delayed(const Duration(seconds: 6));
    expect(fake.runs, hasLength(1));
    expect(fake.open, isEmpty);
    expect(container.read(mempoolProvider).running, isFalse);
  });

  test("a saved connection setting restarts the listener, another does not", () async {
    final notifier = container.read(appSettingsProvider.notifier);
    var settings = await container.read(appSettingsProvider.future);
    container.read(walletBackgroundProvider).open(settings);
    await pumpEventQueue();
    expect(fake.runs, hasLength(1));

    settings = settings.copyWith(darkMode: !settings.darkMode);
    await notifier.save(settings);
    await pumpEventQueue();
    expect(fake.runs, hasLength(1));

    settings = settings.copyWith(transport: 1);
    await notifier.save(settings);
    await pumpEventQueue();
    expect(fake.runs, hasLength(2));
    expect(fake.runs.last, contains("transport=1"));
    expect(fake.open, hasLength(1));

    settings = settings.copyWith(offline: true);
    await notifier.save(settings);
    await pumpEventQueue();
    expect(fake.runs, hasLength(2), reason: "offline connects nowhere");
    expect(fake.open, isEmpty);
  });

  // A running sync keeps the connection it opened: over the old transport,
  // or online after the user chose offline mode.
  test("a saved connection setting ends the running sync and reaches the handle", () async {
    final notifier = container.read(appSettingsProvider.notifier);
    final synchronizer = container.read(synchronizerProvider.notifier);
    final settings = await container.read(appSettingsProvider.future);
    container.read(walletBackgroundProvider).open(settings);
    await pumpEventQueue();
    synchronizer.syncInProgress = true;
    addTearDown(() => synchronizer.syncInProgress = false);

    await notifier.save(settings.copyWith(darkMode: !settings.darkMode));
    await pumpEventQueue();
    expect(api.syncsCancelled, 0);

    await notifier.save(settings.copyWith(offline: true));
    await pumpEventQueue();
    expect(api.syncsCancelled, 1);
    expect((coinContext.coin as _FakeCoin).name, endsWith("transport=0 offline=true"));
  });
}
