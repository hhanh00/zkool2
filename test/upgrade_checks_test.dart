import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/store.dart';

// The upgrade checks the pages read follow the height the wallet has synced
// to, so a session open across an activation switches without a restart
// (#1740). Offline, and on a cold wallet, they assume the latest upgrade.

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

/// Answers as the wallet does on regtest: Ironwood activates at 250 and NU8
/// closes Sapling at 350, for a transaction built for the block after the
/// height; without a height, both are active.
class _Api implements RustLibApi {
  final heights = <int?>[];

  /// What the server answers for the tip; null makes the call fail.
  int? tip;

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  Future<bool> crateApiNetworkIsIronwoodActive({int? height, required Coin c}) async {
    heights.add(height);
    return height == null || height + 1 >= 250;
  }

  @override
  Future<bool> crateApiNetworkIsSaplingClosed({int? height, required Coin c}) async =>
      height == null || height + 1 >= 350;

  @override
  Future<int> crateApiNetworkGetCurrentHeight({required Coin c}) async {
    final h = tip;
    if (h == null) throw AnyhowException('connection refused');
    return h;
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

bool _offline = false;

class _Settings extends AppSettingsNotifier {
  @override
  Future<AppSettings> build() async => AppSettings(
        dbName: '',
        net: '',
        isLightNode: false,
        lwd: '',
        blockExplorer: '',
        syncInterval: '0', // autosync off: nothing polls the height
        feePerAction: '',
        transport: 0,
        proxy: '',
        coingecko: '',
        recovery: false,
        needPin: false,
        pinUnlockedAt: DateTime(2026),
        offline: _offline,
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

Account _account(int id, int height) => Account(
      coin: 2,
      id: id,
      name: 'a$id',
      aindex: 0,
      dindex: 0,
      useInternal: false,
      birth: 1,
      folder: const Folder(id: 0, name: ''),
      position: 0,
      hidden: false,
      saved: true,
      enabled: true,
      internal: false,
      incomingOnly: false,
      fixedInternalChange: false,
      hw: 0,
      frost: false,
      height: height,
      time: 0,
      balance: BigInt.zero,
    );

void main() {
  final api = _Api();
  var accounts = <Account>[];
  setUpAll(() {
    RustLib.initMock(api: api);
    coinContext.set(coin: _FakeCoin());
  });
  setUp(() {
    api.heights.clear();
    api.tip = null;
    accounts = [];
    _offline = false;
  });

  /// A wallet whose checks the pages keep alive for the session, as they do.
  ProviderContainer wallet() {
    final container = ProviderContainer(overrides: [
      appSettingsProvider.overrideWith(_Settings.new),
      getAccountsProvider.overrideWith((ref) async => accounts),
    ]);
    addTearDown(container.dispose);
    container.listen(ironwoodActiveProvider, (_, __) {});
    container.listen(saplingClosedProvider, (_, __) {});
    return container;
  }

  Future<(bool, bool)> checks(ProviderContainer container) async => (
        await container.read(ironwoodActiveProvider.future),
        await container.read(saplingClosedProvider.future),
      );

  /// The accounts reload after a sync, as the synchronizer has them do.
  void synced(ProviderContainer container, List<int> heights) {
    accounts = [for (final (i, h) in heights.indexed) _account(i + 1, h)];
    container.invalidate(getAccountsProvider);
  }

  test('the checks follow the highest height the wallet has synced to', () async {
    accounts = [_account(1, 248), _account(2, 100)];
    final container = wallet();
    expect(await checks(container), (false, false));

    synced(container, [249, 100]);
    expect(await checks(container), (true, false), reason: 'the last block before Ironwood');
    synced(container, [249, 348]);
    expect(await checks(container), (true, false));
    synced(container, [349, 348]);
    expect(await checks(container), (true, true), reason: 'the last block before NU8');

    expect(api.heights, [248, 249, 348, 349], reason: 'no server call');
  });

  test('the checks move while a sync runs', () async {
    accounts = [_account(1, 200)];
    final container = wallet();
    expect(await checks(container), (false, false));

    final sync = container.read(synchronizerProvider.notifier);
    sync.begin(accounts, 400, SyncKind.manual);
    sync.update(249, 0);
    expect(await checks(container), (true, false));
    sync.update(349, 0);
    expect(await checks(container), (true, true));
  });

  test('offline, the checks assume the latest upgrade even with accounts', () async {
    // A cold wallet never syncs: its accounts stay at their birth heights.
    _offline = true;
    accounts = [_account(1, 100)];
    api.tip = 100;
    final container = wallet();
    expect(await checks(container), (true, true));
    expect(api.heights, [null]);

    _offline = false;
    container.invalidate(appSettingsProvider);
    expect(await checks(container), (false, false), reason: 'back online, the synced height counts');
  });

  test('offline with no account, the checks assume the latest upgrade', () async {
    _offline = true;
    api.tip = 100;
    final container = wallet();
    expect(await checks(container), (true, true));
    expect(api.heights, [null]);
  });

  test('online with no account, the checks answer for the server tip', () async {
    api.tip = 248;
    final container = wallet();
    expect(await checks(container), (false, false));
    expect(api.heights, [248]);
  });

  test('online with no account and no server answer, the checks assume the latest upgrade', () async {
    final container = wallet();
    expect(await checks(container), (true, true));
    expect(api.heights, [null]);
  });
}
