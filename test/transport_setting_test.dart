import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/details.dart';
import 'package:zkool/src/rust/api/mempool.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/store.dart';

import 'platform_fakes.dart';

// The transport belongs to the wallet. It was an app-wide preference, so a
// new wallet took the one last chosen in any other (#1785).

/// A wallet with its own properties.
class _Wallet implements Coin {
  final Map<String, String> props;
  _Wallet(this.props);

  @override
  Coin setLwd({required int serverType, required String url}) => this;
  @override
  Coin setTransport({required int transport}) => this;
  @override
  Coin setProxy({required String proxy}) => this;
  @override
  Coin setOffline({required bool offline}) => this;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Mempool implements Mempool {
  @override
  Future<void> cancel() async {}
  @override
  Stream<MempoolMsg> run({required Coin c}) => const Stream.empty();
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  @override
  bool crateApiNetworkIsValidNymUrl({required String url}) => url.startsWith('nym://');

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _Wallet({});
  @override
  Future<void> crateApiDbPutProp({required String key, required String value, required Coin c}) async =>
      (c as _Wallet).props[key] = value;
  @override
  Future<String?> crateApiDbGetProp({required String key, required Coin c}) async => (c as _Wallet).props[key];
  @override
  Future<String> crateApiNetworkGetNetworkName({required Coin c}) async => "mainnet";
  @override
  Future<PrivateDetails> crateApiDetailsGetPrivateDetails({required Coin c}) async =>
      const PrivateDetails(mode: PirMode.off, server: "");
  @override
  Future<int> crateApiNetworkGetCurrentHeight({required Coin c}) async => 100;
  @override
  void crateApiInitSetExpertMode({required bool enabled}) {}

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

/// The settings of the wallet with `props`, as the app loads them.
Future<(ProviderContainer, AppSettings)> _open(Map<String, String> props) async {
  coinContext.set(coin: _Wallet(props));
  final container = ProviderContainer();
  addTearDown(container.dispose);
  container.read(hasDbProvider.notifier).setHasDb();
  return (container, await container.read(appSettingsProvider.future));
}

void main() {
  setUpAll(() => RustLib.initMock(api: _Api()));
  tearDownAll(RustLib.dispose);
  setUp(() => mempool = _Mempool());

  test("the wallet's own transport wins over the old preference", () async {
    useInMemoryPrefs({"transport": 1, "use_tor": true});
    expect((await _open({"transport": "0"})).$2.transport, 0);
    expect((await _open({"transport": "2", "proxy": "socks5h://p:1"})).$2.transport, 2);
  });

  test("a wallet without one keeps the transport it had", () async {
    const proxy = {"proxy": "socks5h://p:1"};
    useInMemoryPrefs({"transport": 2, "use_tor": true});
    expect((await _open({...proxy})).$2.transport, 2, reason: "the old preference");
    useInMemoryPrefs({"use_tor": true});
    expect((await _open({...proxy})).$2.transport, 1, reason: "use_tor");
    useInMemoryPrefs({});
    expect((await _open({...proxy})).$2.transport, 3, reason: "a proxy address");
    expect((await _open({})).$2.transport, 0, reason: "direct");
  });

  test("saving writes the open wallet's transport and no other's", () async {
    useInMemoryPrefs({"transport": 1});
    final first = <String, String>{};
    final (container, settings) = await _open(first);
    await container.read(appSettingsProvider.notifier).save(settings.copyWith(transport: 2, offline: true));
    expect(first["transport"], "2");
    expect(container.read(connectionInUseProvider)?.transport, 2, reason: "a save applies the connection (#1803)");
    expect(container.read(connectionInUseProvider)?.offline, isTrue);
    expect(await SharedPreferencesAsync().getInt("transport"), 1, reason: "the preference is no longer written");
    expect((await _open({})).$2.transport, 1, reason: "another wallet is not changed");
  });

  test("a nym:// server stored with another transport loads as Nym, and is saved so (#1803)", () async {
    useInMemoryPrefs({});
    for (final stored in ["0", "1", "3"]) {
      final props = {"lwd": "nym://a.b@c", "transport": stored};
      final (container, settings) = await _open(props);
      expect(settings.transport, 2);
      await container.read(appSettingsProvider.notifier).save(settings);
      expect(props["transport"], "2");
    }
  });

  test("a mismatch the user saved stays as it is, and is not turned into Nym", () async {
    useInMemoryPrefs({});
    final props = {"lwd": "nym://a.b@c"};
    final (container, settings) = await _open(props);
    expect(settings.transport, 2, reason: "a wallet from before the choice");
    await container.read(appSettingsProvider.notifier).save(settings.copyWith(transport: 1));
    expect((await _open(props)).$2.transport, 1);
  });

  test("the transports that reach a server", () {
    const nym = "This address only works through Nym";
    const tor = "This address only works through Tor";
    for (final (lwd, errors) in [
      ("https://zec.rocks", [null, null, null, null]),
      ("https://a.onion.example", [null, null, null, null]),
      ("nym://a.b@c", [nym, nym, null, nym]),
      // A proxy may lead to Tor.
      ("http://A.onion:9067", [tor, null, tor, null]),
    ]) {
      for (final (transport, error) in errors.indexed) {
        expect(serverTransportError(lwd: lwd, transport: transport), error, reason: "$lwd over $transport");
      }
    }
    expect(transportForServer(lwd: "nym://a.b@c", transport: 0), 2);
    expect(transportForServer(lwd: "http://a.onion", transport: 0), 1);
    expect(transportForServer(lwd: "http://a.onion", transport: 3), 3);
    expect(transportForServer(lwd: "https://zec.rocks", transport: 2), 2);
  });
}
