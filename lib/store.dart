import 'dart:async';
import 'dart:math';
import 'package:collection/collection.dart';
import 'package:convert/convert.dart';
import 'package:easy_debounce/easy_debounce.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:gap/gap.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:toastification/toastification.dart';
import 'package:flutter/material.dart';
import 'package:zkool/main.dart';
import 'package:zkool/router.dart';
import 'package:zkool/services/block_height_service.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/contacts.dart';
import 'package:zkool/src/rust/api/db.dart';
import 'package:zkool/src/rust/api/details.dart';
import 'package:zkool/src/rust/api/init.dart';
import 'package:zkool/src/rust/api/mempool.dart';
import 'package:zkool/src/rust/api/network.dart';
import 'package:zkool/src/rust/api/pay.dart' as pay_api;
import 'package:zkool/src/rust/api/plugin.dart' as plugin_api;
import 'package:zkool/src/rust/api/sweep.dart';
import 'package:zkool/src/rust/api/sync.dart';
import 'package:zkool/src/rust/api/voting_drive.dart';
import 'package:zkool/src/rust/api/zsa.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/error_display.dart';
import 'package:zkool/widgets/private_lookup.dart';
import 'package:zkool/widgets/sync_status.dart';
import 'package:zkool/vault.dart';
import 'package:zkool/widgets/theme.dart';
import 'package:zkool/widgets/whats_new.dart';

part 'store.g.dart';
part 'store.freezed.dart';

@riverpod
class HasDb extends _$HasDb {
  @override
  bool build() => false;

  void setHasDb() {
    state = true;
  }
}

/// The account the account page last opened, persisted so the next launch
/// returns to it. Pages receive their account through the route (see
/// `accountRoute`); this is only the launch default.
@Riverpod(keepAlive: true)
class SelectedAccountId extends _$SelectedAccountId {
  @override
  int build() => 0;

  Future<void> set(int account) async {
    state = account;
    await putProp(key: "selected_account", value: account.toString(), c: coinContext.coin);
  }
}

/// The summary of what changed in this release, waiting for the first page
/// the user sees once the wallet is open; null when there is none to show.
@Riverpod(keepAlive: true)
class WhatsNewOffer extends _$WhatsNewOffer {
  @override
  WhatsNew? build() => null;

  void set(WhatsNew? news) => state = news;
}

// Singleton coin context - not a provider, just a data container for Rust
class CoinContext {
  Coin _coin = Coin();

  Coin get coin => _coin;

  void set({required Coin coin}) {
    _coin = coin;
  }
}

final coinContext = CoinContext();

/// The transport setting for the Nym mixnet.
const nymTransport = 2;

/// Whether `url` is an onion service.
bool isOnionServer(String url) => (Uri.tryParse(url.trim())?.host ?? "").toLowerCase().endsWith(".onion");

/// Why the server `lwd` can't be reached over `transport`, or null when it
/// can: an onion service needs Tor, its own or behind the proxy, and a
/// `nym://` one Nym. The wallet handle refuses these pairs too.
String? serverTransportError({required String lwd, required int transport}) {
  if (isValidNymUrl(url: lwd)) return transport == nymTransport ? null : "This address only works through Nym";
  if (lwd.trim().toLowerCase().startsWith("nym://")) return "Not a valid Nym address";
  if (isOnionServer(lwd) && transport != 1 && transport != 3) return "This address only works through Tor";
  return null;
}

/// The transport once the server `lwd` is entered: the one its address needs
/// when `transport` can't reach it, else `transport`. So an ordinary server
/// entered after a Nym one stays on Nym, never Direct (#1803).
int transportForServer({required String lwd, required int transport}) {
  if (serverTransportError(lwd: lwd, transport: transport) == null) return transport;
  if (isValidNymUrl(url: lwd)) return nymTransport;
  return isOnionServer(lwd) ? 1 : transport;
}

/// Set to "true" in a wallet saved since the transport is the user's choice
/// with any server.
const transportChosenProp = "transport_chosen";

/// `c` with the connection the settings choose. Until this is applied, the
/// wallet handle refuses every connection, and it does so offline too: no
/// caller can reach the network over a transport the user did not choose
/// (#1785).
Coin withConnection(Coin c, AppSettings settings) => c
    .setLwd(url: settings.lwd, serverType: settings.isLightNode ? 0 : 1)
    .setProxy(proxy: settings.proxy)
    .setTransport(transport: settings.transport)
    .setOffline(offline: settings.offline);

/// The settings whose connection the open wallet uses; null until one is
/// applied. Not the settings themselves: those load before the wallet's own
/// are known, and may be reloaded without being applied (#1803).
@Riverpod(keepAlive: true)
class ConnectionInUse extends _$ConnectionInUse {
  @override
  AppSettings? build() => null;

  /// Makes `c` the open wallet, with the connection of `settings`.
  void apply(Coin c, AppSettings settings) {
    coinContext.set(coin: withConnection(c, settings));
    state = settings;
  }
}

final blockHeightService = BlockHeightService(
  fetchHeight: () => getCurrentHeight(c: coinContext.coin),
);

/// Who asked for a sync. The height poll starts auto syncs; the user starts
/// manual ones. They fail differently: an auto sync stops and the next
/// schedule retries, a manual sync retries with a growing delay (#1474).
enum SyncKind { auto, manual }

@freezed
sealed class SyncState with _$SyncState {
  factory SyncState({
    required int start,
    required int end,
    required int height,
    required int time,
    required List<Account> accounts,
    @Default(false) bool cancelling,
    /// Null while nothing is running or waiting to retry.
    SyncKind? kind,
    /// The retry about to run, or running until it makes progress, 1-based;
    /// 0 otherwise.
    @Default(0) int attempt,
    /// Why the last run failed, while waiting for the next; null otherwise.
    String? failure,
    /// What is left of that wait, counted down.
    @Default(0) int retryInSeconds,
    /// The attempt, of [lookupAttempts], at a private lookup of the
    /// transparent addresses; 0 when there is none in progress.
    @Default(0) int lookupAttempt,
    @Default(0) int lookupAttempts,
  }) = _SyncState;
}

@riverpod
class SyncStateAccount extends _$SyncStateAccount {
  @override
  /// Null for an account that is gone: a deleted account's row is still on
  /// screen, removed with an animation, after the accounts reload (#1681).
  Future<SyncProgressAccount?> build(int accountId) async {
    final accounts = await ref.watch(getAccountsProvider.future);
    final account = accounts.firstWhereOrNull((a) => a.id == accountId);
    if (account == null) return null;
    final ss = ref.watch(synchronizerProvider);
    // No range while a sync waits to try again, or starts to.
    if (ss.end > 0 && ss.accounts.any((a) => a.id == account.id)) {
      return SyncProgressAccount(
        account: account,
        start: max(ss.start, account.height),
        end: ss.end,
        height: max(ss.height, account.height),
        time: max(ss.time, account.time),
      );
    } else {
      return SyncProgressAccount(
        account: account,
        start: 0,
        end: 0,
        height: account.height,
        time: account.time,
      );
    }
  }

  void updateHeight(int height, int time) {
    state = state.whenData((s) => s?.copyWith(height: height, time: time));
  }
}

@freezed
sealed class SyncProgressAccount with _$SyncProgressAccount {
  const SyncProgressAccount._();

  factory SyncProgressAccount({
    required Account account,
    required int start,
    required int end,
    required int height,
    required int time,
  }) = _SyncProgressAccount;

  double progress() => (height - start) / (end - start);
}

class ProgressWidget extends ConsumerWidget {
  final Account account;
  final double? width;
  final TextStyle? style;

  /// Whether the height turns red when the last sync is old.
  final bool warnWhenOld;
  final Widget Function(BuildContext context, SyncProgressAccount status, TextStyle? style) builder;
  const ProgressWidget(
    this.account, {
    super.key,
    this.width,
    this.style,
    this.warnWhenOld = true,
    required this.builder,
  });

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final ssAV = ref.watch(syncStateAccountProvider(account.id));
    if (ssAV case AsyncError(:final error)) return showError(error);
    // While the provider loads, the widget keeps its size: the previous
    // value when the provider is refreshing, else the account's stored
    // height, which is what the provider returns for an account that is
    // not syncing. The stored height also stands in for an account that is
    // gone, while its deleted row animates out. A placeholder of another size here made the account
    // list vibrate at the end of a bounce (#1636): the provider is
    // auto-disposed, so a row leaving and re-entering the list's build
    // window changed height on its first frame, moving the list extent
    // under the bounce.
    final ss = ssAV.value ??
        SyncProgressAccount(
          account: account,
          start: 0,
          end: 0,
          height: account.height,
          time: account.time,
        );
    final t = Theme.of(context);
    final timestamp = DateTime.fromMillisecondsSinceEpoch(ss.time * 1000);
    final syncAge = DateTime.now().difference(timestamp);
    final old = syncAge > Duration(minutes: 30);
    final s = style ?? TextStyle();
    final s2 = old && warnWhenOld ? s.copyWith(color: Colors.red) : s;

    return IntrinsicHeight(
        child: SizedBox(
      child: Stack(
        children: [
          if (ss.start != ss.end)
            Positioned.fill(
              child: LinearProgressIndicator(
                color: t.colorScheme.primary.withAlpha(128),
                value: ss.progress(),
              ),
            ),
          builder(context, ss, s2),
        ],
      ),
    ));
  }
}

class SmallProgressWidget extends StatelessWidget {
  final Account account;
  final TextStyle? style;
  const SmallProgressWidget(this.account, {this.style, super.key});
  @override
  Widget build(BuildContext context) {
    final progress = ProgressWidget(
      account,
      style: style,
      // A disabled account is expected to fall behind.
      warnWhenOld: account.enabled,
      // On one line, whatever it says: the rows of the list keep their
      // height (#1636).
      builder: (context, status, style) => Consumer(
        builder: (context, ref, _) => Text(
          ref.watch(synchronizerProvider.select((s) => shortSyncStatus(s, account.id))) ?? "${status.height}",
          style: style,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
        ),
      ),
    );
    if (account.enabled) return progress;
    return Row(
      children: [
        const Tooltip(
          message: "Disabled: not included in global sync",
          child: Icon(Icons.sync_disabled, size: 14),
        ),
        const Gap(4),
        Flexible(
          child: Consumer(
            builder: (context, ref, child) {
              // It can still be synced by selecting it.
              final syncing = ref.watch(synchronizerProvider.select((s) => s.kind != null && s.accounts.any((a) => a.id == account.id)));
              return Opacity(opacity: syncing ? 1.0 : disabledAccountOpacity, child: child);
            },
            child: progress,
          ),
        ),
      ],
    );
  }
}

class HeroProgressWidget extends StatelessWidget {
  final Account account;
  const HeroProgressWidget(this.account, {super.key});

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    Widget child = ProgressWidget(account, builder: (context, status, style) {
      return Center(
          child: Text.rich(
        TextSpan(
          children: [
            TextSpan(text: "${status.height}", style: t.bodyLarge!.merge(style)),
            if (status.end - status.height > 0)
              TextSpan(
                text: " tip-${status.end - status.height}",
                style: t.labelSmall,
              ),
          ],
        ),
      ));
    });

    return DisplayPanel(child: child);
  }
}

// AppStore get appStore => AppStoreBase.instance;

@riverpod
class SelectedFolder extends _$SelectedFolder {
  @override
  Folder? build() {
    return null;
  }

  void selectFolder(Folder folder) {
    state = folder;
  }

  void unselect() {
    state = null;
  }
}

@Riverpod(keepAlive: true)
Future<List<Account>> getAccounts(Ref ref) async {
  final c = coinContext.coin;
  final as = await listAccounts(c: c);
  return as;
}

/// The ZIP 317 marginal fee, in zatoshis per logical action, that a
/// transaction sent now pays: the "Fee per action" setting if set, else
/// ZIP 2009's schedule at the current height. A ZEC note below it is dust.
@riverpod
Future<BigInt> currentFeePerAction(Ref ref) async {
  // Re-read when the override is saved or the chain moves.
  await ref.watch(appSettingsProvider.future);
  final height = await ref.watch(currentHeightProvider.future) ?? blockHeightService.lastHeight ?? 0;
  return await pay_api.feePerAction(height: height, c: coinContext.coin);
}

@riverpod
Future<List<Folder>> getFolders(Ref ref) async {
  final c = coinContext.coin;
  return await listFolders(c: c);
}

@riverpod
Future<List<Category>> getCategories(Ref ref) async {
  final c = coinContext.coin;
  return await listCategories(c: c);
}

@riverpod
Future<List<Contact>> getContacts(Ref ref) async {
  final c = coinContext.coin;
  return await listContacts(c: c);
}

@riverpod
Future<List<ContactMatch>> contactsForAddress(Ref ref, String address) async {
  if (address.isEmpty) return [];
  final c = coinContext.coin;
  return await findContactsForAddress(address: address, c: c);
}

@riverpod
Future<AccountData> account(Ref ref, int id) async {
  final c = coinContext.coin;
  final accounts = await ref.watch(getAccountsProvider.future);
  final account = accounts.firstWhere((a) => a.id == id);
  final poolBalance = await balance(account: id, c: c);
  final pool = await getAccountPools(account: id, c: c);
  final frostParams = await getAccountFrostParams(account: id, c: c);
  final transactions = await listTxHistory(account: id, c: c);
  final memos = await listMemos(account: id, c: c);
  final notes = await listNotes(account: id, c: c);
  final zsas = await listZsaHoldings(account: id, c: c);
  zsas.sort((a, b) {
    final nameA = a.assetName.isNotEmpty ? a.assetName : hex.encode(a.assetDescHash.sublist(0, 4));
    final nameB = b.assetName.isNotEmpty ? b.assetName : hex.encode(b.assetDescHash.sublist(0, 4));
    return nameA.toLowerCase().compareTo(nameB.toLowerCase());
  });

  return AccountData(
    account: account,
    balance: poolBalance,
    pool: pool,
    transactions: transactions,
    memos: memos,
    notes: notes,
    zsas: zsas,
    frostParams: frostParams,
  );
}

@freezed
sealed class AccountData with _$AccountData {
  factory AccountData({
    required Account account,
    required int pool,
    required PoolBalance balance,
    required List<Tx> transactions,
    required List<Memo> memos,
    required List<TxNote> notes,
    required List<ZsaHolding> zsas,
    FrostParams? frostParams,
  }) = _AccountData;
}

/// The server a wallet uses until its owner picks one, by the network name
/// the Rust side reports (`mainnet`, `testnet`, `regnet`, `zsa`). The regtest
/// one is the lightwalletd of the local test stack.
String defaultServerFor(String net) => switch (net) {
      "testnet" => "https://testnet.zec.rocks",
      "regnet" => "http://localhost:8137",
      "zsa" => "https://zsa.methyl.cc",
      _ => "https://zec.rocks",
    };

/// The name of the network for the user, by the name the Rust side reports;
/// the same as the choices when a database is created.
String networkLabelFor(String net) => switch (net) {
      "mainnet" => "Mainnet",
      "testnet" => "Testnet",
      "regnet" => "Regtest",
      "zsa" => "ZSA Regtest",
      _ => net,
    };

/// The block explorer link template for a wallet without one of its own.
/// Empty on the regtests, which have no explorer: the transaction page then
/// shows no link.
String defaultBlockExplorerFor(String net) => switch (net) {
      "testnet" => "https://testnet.zecblock.com/tx/{txid}",
      "regnet" || "zsa" => "",
      _ => "https://zecblock.com/tx/{txid}",
    };

@Riverpod(keepAlive: true)
class AppSettingsNotifier extends _$AppSettingsNotifier {
  @override
  Future<AppSettings> build() async {
    final c = coinContext.coin;
    final hasDb = ref.watch(hasDbProvider);
    final prefs = SharedPreferencesAsync();
    String dbName = await prefs.getString("database") ?? defaultDbName;
    final needPin = await prefs.getBool("pin_lock") ?? false;
    final offline = await prefs.getBool("offline") ?? false;
    final proxy = (hasDb ? await getProp(key: "proxy", c: c) : null) ?? "";
    // Transport: 0 = direct, 1 = Tor (arti), 2 = Nym mixnet, 3 = proxy.
    // Each wallet has its own (#1785). One without it keeps what applied
    // before: the app-wide preference, no longer written, then the legacy
    // use_tor bool / proxy-implies-proxy behavior.
    final storedTransport = hasDb ? await getProp(key: "transport", c: c) : null;
    final savedTransport = int.tryParse(storedTransport ?? "") ??
        await prefs.getInt("transport") ??
        ((await prefs.getBool("use_tor") ?? false)
            ? 1
            : proxy.isNotEmpty
                ? 3
                : 0);
    final getFx = await prefs.getBool("get_fx") ?? false;
    final coingecko = await prefs.getString("coingecko") ?? "";
    final recovery = await prefs.getBool("recovery") ?? false;
    final net = (hasDb ? await getNetworkName(c: c) : null) ?? "mainnet";
    final isLightNode = (hasDb ? await getProp(key: "is_light_node", c: c) : null) ?? "true";
    final lwd = (hasDb ? await getProp(key: "lwd", c: c) : null) ?? defaultServerFor(net);
    // Wallets used to reach a nym:// server over Nym whatever transport they
    // stored (#1803): they stay on Nym. The next save stores it.
    final transportChosen = (hasDb ? await getProp(key: transportChosenProp, c: c) : null) == "true";
    final transport = !transportChosen && isValidNymUrl(url: lwd) ? nymTransport : savedTransport;
    final syncInterval = (hasDb ? await getProp(key: "sync_interval", c: c) : null) ?? "30";
    final votingConfigUrl =
        (hasDb ? await getProp(key: "voting_config_url", c: c) : null) ?? "";
    final privateDetails = hasDb ? await getPrivateDetails(c: c) : const PrivateDetails(mode: PirMode.off, server: "");
    final manualDetails = (hasDb ? await getProp(key: manualDetailsProp, c: c) : null) == "true";
    // Fee per logical action, in zatoshis. Empty means automatic (ZIP 2009).
    final feePerAction = (hasDb ? await getProp(key: "fee_per_action", c: c) : null) ?? "";
    final blockExplorer = (hasDb ? await getProp(key: "block_explorer", c: c) : null) ?? defaultBlockExplorerFor(net);
    final qrEnabled = (hasDb ? await getProp(key: "qr_enabled", c: c) : null) ?? "false";
    final qrSize = (hasDb ? await getProp(key: "qr_size", c: c) : null) ?? "20";
    final qrEC = (hasDb ? await getProp(key: "qr_ecLevel", c: c) : null) ?? "1";
    final qrDelay = (hasDb ? await getProp(key: "qr_delay", c: c) : null) ?? "500";
    final qrRepair = (hasDb ? await getProp(key: "qr_repair", c: c) : null) ?? "2";
    final qrSettings = QRSettings(
      enabled: qrEnabled == "true",
      size: double.parse(qrSize),
      ecLevel: int.parse(qrEC),
      delay: int.parse(qrDelay),
      repair: int.parse(qrRepair),
    );
    final vault = await prefs.getBool("vault") ?? false;
    final expertMode = await prefs.getBool("expert_mode") ?? false;
    setExpertMode(enabled: expertMode);
    final paletteName = await prefs.getString("palette_name") ?? 'blue';
    final darkMode = await prefs.getBool("dark_mode") ?? true;
    final txTableMode = await prefs.getBool("tx_table_mode") ?? false;
    final marketInterval = await prefs.getString("market_interval") ?? "1d";
    final marketStyle = await prefs.getString("market_style") ?? "candles";
    final collapsePoolBalances =
        (hasDb ? await getProp(key: "collapse_pool_balances", c: c) : null) == "true";
    final currency = (hasDb ? await getProp(key: "currency", c: c) : null) ?? "usd";

    return AppSettings(
      dbName: dbName,
      net: net,
      isLightNode: isLightNode == "true",
      lwd: lwd,
      needPin: needPin,
      pinUnlockedAt: DateTime.now(),
      offline: offline,
      transport: transport,
      proxy: proxy,
      getFx: getFx,
      coingecko: coingecko,
      recovery: recovery,
      syncInterval: syncInterval,
      feePerAction: feePerAction,
      blockExplorer: blockExplorer,
      qrSettings: qrSettings,
      vault: vault,
      expertMode: expertMode,
      paletteName: paletteName,
      darkMode: darkMode,
      votingConfigUrl: votingConfigUrl,
      privateDetails: privateDetails,
      manualDetails: manualDetails,
      transactionTableMode: txTableMode,
      collapsePoolBalances: collapsePoolBalances,
      currency: currency,
      marketInterval: marketInterval,
      marketStyle: marketStyle,
    );
  }

  void unlock() {
    state = state.whenData((s) => s.copyWith(
          pinUnlockedAt: DateTime.now(),
        ));
  }

  Future<void> setTheme(String paletteName, bool darkMode) async {
    final prefs = SharedPreferencesAsync();
    await prefs.setString("palette_name", paletteName);
    await prefs.setBool("dark_mode", darkMode);
    state = state.whenData((s) => s.copyWith(
          paletteName: paletteName,
          darkMode: darkMode,
        ));
  }

  Future<void> setTransactionViewMode(bool tableMode) async {
    final prefs = SharedPreferencesAsync();
    await prefs.setBool("tx_table_mode", tableMode);
    state = state.whenData((s) => s.copyWith(
          transactionTableMode: tableMode,
        ));
  }

  /// The market chart's interval (a Binance kline interval) and style (a
  /// `MarketChartStyle` name), remembered across opens of the page.
  Future<void> setMarketChart({required String interval, required String style}) async {
    final prefs = SharedPreferencesAsync();
    await prefs.setString("market_interval", interval);
    await prefs.setString("market_style", style);
    state = state.whenData((s) => s.copyWith(
          marketInterval: interval,
          marketStyle: style,
        ));
  }

  Future<void> setCollapsePoolBalances(bool collapsed) async {
    await putProp(key: "collapse_pool_balances", value: collapsed.toString(), c: coinContext.coin);
    state = state.whenData((s) => s.copyWith(
          collapsePoolBalances: collapsed,
        ));
  }

  Future<void> setVotingConfigUrl(String url) async {
    await putProp(key: "voting_config_url", value: url, c: coinContext.coin);
    state = state.whenData((s) => s.copyWith(
          votingConfigUrl: url,
        ));
  }

  /// The auto sync interval in blocks, "0" for off, saved at once: the
  /// height poll reads it on every tick.
  Future<void> setSyncInterval(String interval) async {
    await putProp(key: "sync_interval", value: interval, c: coinContext.coin);
    state = state.whenData((s) => s.copyWith(
          syncInterval: interval,
        ));
  }

  /// Reloads the settings from the preferences and the database, for a
  /// caller whose save failed part-way and whose draft no longer tells
  /// what is stored.
  void reload() => ref.invalidateSelf();

  /// Persist all settings to prefs/DB props and apply live coin changes
  /// (lwd/transport/proxy). Called once when leaving the settings page.
  /// A failed write throws: nothing after it is written, the live coin is
  /// left as it was, and the caller reports it (#1511).
  Future<void> save(AppSettings settings) async {
    final c = coinContext.coin;
    final previous = state.value;
    final prefs = SharedPreferencesAsync();
    await prefs.setString("database", settings.dbName);
    await putProp(key: "is_light_node", value: settings.isLightNode.toString(), c: c);
    await putProp(key: "lwd", value: settings.lwd, c: c);
    await putProp(key: "block_explorer", value: settings.blockExplorer, c: c);
    await putProp(key: "fee_per_action", value: settings.feePerAction, c: c);
    await putProp(key: "sync_interval", value: settings.syncInterval, c: c);
    await prefs.setBool("pin_lock", settings.needPin);
    await prefs.setBool("offline", settings.offline);
    await putProp(key: "transport", value: settings.transport.toString(), c: c);
    await putProp(key: transportChosenProp, value: "true", c: c);
    await putProp(key: "proxy", value: settings.proxy, c: c);
    await prefs.setBool("get_fx", settings.getFx);
    await prefs.setString("coingecko", settings.coingecko);
    await putProp(key: "qr_enabled", value: settings.qrSettings.enabled.toString(), c: c);
    await putProp(key: "qr_size", value: settings.qrSettings.size.toString(), c: c);
    await putProp(key: "qr_ecLevel", value: settings.qrSettings.ecLevel.toString(), c: c);
    await putProp(key: "qr_delay", value: settings.qrSettings.delay.toString(), c: c);
    await putProp(key: "qr_repair", value: settings.qrSettings.repair.toString(), c: c);
    await prefs.setBool("vault", settings.vault);
    await prefs.setBool("expert_mode", settings.expertMode);
    await prefs.setString("palette_name", settings.paletteName);
    await prefs.setBool("dark_mode", settings.darkMode);
    await prefs.setString("market_interval", settings.marketInterval);
    await prefs.setString("market_style", settings.marketStyle);
    await putProp(key: "currency", value: settings.currency, c: c);
    await putProp(key: "collapse_pool_balances", value: settings.collapsePoolBalances.toString(), c: c);
    await putProp(key: "voting_config_url", value: settings.votingConfigUrl, c: c);
    await putProp(key: manualDetailsProp, value: settings.manualDetails.toString(), c: c);
    final refused = await _savePrivateDetails(settings.privateDetails, c);
    if (refused != null) settings = settings.copyWith(privateDetails: refused);
    ref.read(connectionInUseProvider.notifier).apply(c, settings);
    ref.read(priceProvider.notifier).follow(settings);
    state = AsyncValue.data(settings);
    // The setting and the transport are part of why details are missing.
    ref.invalidate(missingDetailsProvider);
    // What runs keeps the connection it opened, to the old server over the
    // old transport (#1785): the sync ends, and the height poll, stopped
    // while offline, starts the next one.
    if (previous == null || !previous.sameConnection(settings)) {
      ref.read(walletBackgroundProvider).reconnect();
    }
  }

  /// An address that can't be used is refused as a whole, and must not take
  /// the other settings with it: returns the setting that stays.
  Future<PrivateDetails?> _savePrivateDetails(PrivateDetails wanted, Coin c) async {
    final stored = state.value?.privateDetails;
    if (stored == null || wanted == stored) return null;
    try {
      await setPrivateDetails(settings: wanted, c: c);
      return null;
    } on AnyhowException catch (e) {
      showSnackbar("Private transaction details were not changed: ${compactAnyhowError(e.message)}");
      return stored;
    }
  }
}

@Riverpod(keepAlive: true)
class PriceNotifier extends _$PriceNotifier {
  @override
  double? build() => null;

  void setPrice(double price) {
    state = price;
  }

  Timer? fetchFxTimer;
  String _lastApi = "";
  String _lastCurrency = "usd";

  /// Fetches the price as `settings` say. Called when a wallet opens and at
  /// every save, once the connection they choose is applied: loading the
  /// settings used to fetch it, ahead of the transport (#1785).
  void follow(AppSettings settings) =>
      setAutoFetchFx(settings.getFx && !settings.offline, settings.coingecko, settings.currency);

  /// Every call replaces the timer: the opening of a wallet and every save
  /// call this, and each used to add a periodic fetch that ran until the
  /// process exited. The timer is installed before the first fetch, so a
  /// disable that lands during that fetch cancels the timer that exists
  /// instead of being undone by one created afterwards (#1530).
  void setAutoFetchFx(bool autoGetFx, String api, String currency) async {
    _lastApi = api;
    _lastCurrency = currency;
    fetchFxTimer?.cancel();
    fetchFxTimer = null;
    if (autoGetFx) {
      fetchFxTimer = Timer.periodic(Duration(minutes: 1), (_) async {
        await fetch(_lastApi, _lastCurrency);
      });
      await fetch(api, currency);
    }
  }

  Future<double?> fetch(String api, String currency) async {
    try {
      final p = await getCoingeckoPrice(api: api, currency: currency, c: coinContext.coin);
      setPrice(p);
      return p;
    } catch (_) {
      return null;
    }
  }
}

@Riverpod(keepAlive: true)
class SupportedCurrenciesNotifier extends _$SupportedCurrenciesNotifier {
  @override
  Future<List<String>> build() async {
    final settings = await ref.watch(appSettingsProvider.future);
    return await getSupportedVsCurrencies(api: settings.coingecko, c: coinContext.coin);
  }
}

/// The wallet's property that leaves the details to the user. The Rust side
/// reads it.
const manualDetailsProp = "manual_details";

@freezed
sealed class AppSettings with _$AppSettings {
  factory AppSettings({
    required String dbName,
    required String net,
    required bool isLightNode,
    required String lwd,
    required String blockExplorer,
    required String syncInterval, // in blocks
    required String feePerAction, // zatoshis per logical action, empty = automatic
    required int transport,
    required String proxy,
    required String coingecko,
    required bool recovery,
    required bool needPin,
    required DateTime pinUnlockedAt,
    required bool offline,
    required bool getFx,
    required QRSettings qrSettings,
    required bool vault,
    required bool expertMode,
    required String paletteName,
    required bool darkMode,
    required bool transactionTableMode,
    required bool collapsePoolBalances,
    required String currency,
    required String votingConfigUrl,
    @Default(PrivateDetails(mode: PirMode.off, server: "")) PrivateDetails privateDetails,
    @Default(false) bool manualDetails, // details are fetched only when the user asks
    required String marketInterval,
    required String marketStyle,
  }) = _AppSettings;
}

extension AppSettingsConnection on AppSettings {
  /// Whether the wallet reaches the same server the same way, or not at all.
  bool sameConnection(AppSettings other) =>
      lwd == other.lwd &&
      isLightNode == other.isLightNode &&
      transport == other.transport &&
      proxy == other.proxy &&
      offline == other.offline;
}

/// A pick from the server list page: the server URL and, when the server
/// dictates one, the transport to use with it. The list page returns it and
/// changes nothing itself; the settings page applies it to its draft, which
/// is saved when the user leaves, like every other setting (#1581).
@freezed
sealed class ServerChoice with _$ServerChoice {
  const ServerChoice._();

  const factory ServerChoice({
    required String url,
    /// 1 for a Tor (.onion) server, 2 for a Nym endpoint, null to keep the
    /// draft's transport.
    int? transport,
  }) = _ServerChoice;

  /// The choice for an entry of the public lightwalletd list.
  factory ServerChoice.forServer(LWDInfo server) {
    var url = server.url;
    // Ensure the URL has a scheme (defense in depth).
    if (!url.startsWith('https://') && !url.startsWith('http://')) {
      final scheme = server.isTor ? 'http' : 'https';
      url = '$scheme://$url';
    }
    return ServerChoice(url: url, transport: server.isTor ? 1 : null);
  }

  /// A mixnet-native (nym://) endpoint: the transport is Nym, and stays Nym
  /// when an ordinary server is picked later, rather than Direct (#1803).
  factory ServerChoice.nym(String url) => ServerChoice(url: url, transport: nymTransport);

  /// The draft with this choice applied. The list only has light nodes, so
  /// the light node switch goes on with the URL: a lightwalletd URL saved
  /// with the switch off would be handed to the Zebra client (#1557).
  AppSettings applyTo(AppSettings settings) => settings.copyWith(
        lwd: url,
        isLightNode: true,
        transport: transport ?? settings.transport,
      );
}

@Riverpod(keepAlive: true)
class LogNotifier extends _$LogNotifier {
  @override
  List<String> build() {
    return [];
  }

  void append(String logLine) {
    state.add(logLine);
  }
}

@Riverpod(keepAlive: true)
class CurrentHeight extends _$CurrentHeight {
  int? _cachedHeight;
  DateTime? _lastFetch;
  static const _ttl = Duration(seconds: 15);

  @override
  Future<int?> build() async {
    _cachedHeight = blockHeightService.lastHeight;
    return _cachedHeight;
  }

  /// Get current height, cached up to 15s. Respects offline mode.
  /// Set [force] to true to bypass the TTL cache.
  Future<int?> fetch({bool force = false}) async {
    final settings = await ref.read(appSettingsProvider.future);
    if (settings.offline) {
      return _cachedHeight;
    }
    if (!force) {
      final now = DateTime.now();
      if (_cachedHeight != null && _lastFetch != null && now.difference(_lastFetch!) < _ttl) {
        return _cachedHeight;
      }
    }
    return await _doFetch();
  }

  Future<int?> _doFetch() async {
    _cachedHeight = await blockHeightService.fetchCurrent();
    _lastFetch = DateTime.now();
    state = AsyncData(_cachedHeight);
    return _cachedHeight;
  }

  void updateFromService(int height) {
    _cachedHeight = height;
    _lastFetch = DateTime.now();
    state = AsyncData(height);
  }
}

Mempool mempool = Mempool();

// Collections stay unmodifiable: the state must be replaced, never changed in
// place, or Riverpod sees an equal state and notifies no listener (#1738).
@freezed
sealed class MempoolState with _$MempoolState {
  factory MempoolState({
    required bool running,
    required Map<int, int> unconfirmedFunds,
    required List<(String, String, int)> unconfirmedTx,
  }) = _MempoolState;
}

@Riverpod(keepAlive: true)
class MempoolNotifier extends _$MempoolNotifier {
  @override
  MempoolState build() {
    return MempoolState(running: false, unconfirmedFunds: {}, unconfirmedTx: []);
  }

  /// The run that owns the connection; an older one leaves its loop.
  int _run = 0;

  /// Listens to the mempool of the open wallet, in place of the previous
  /// listener. The wallet handle is read once: a change of its connection
  /// settings calls this again (#1785).
  Future<void> runMempoolListener() async {
    final c = coinContext.coin;
    final run = await _endRun();

    while (run == _run) {
      final settings = await ref.read(appSettingsProvider.future);
      if (run != _run || settings.offline) return;
      try {
        state = MempoolState(running: true, unconfirmedFunds: {}, unconfirmedTx: []);

        final comp = Completer<void>();
        void complete() {
          if (!comp.isCompleted) comp.complete();
        }

        mempool.run(c: c).listen(
              (msg) {
                // What was still queued when another run took over.
                if (run != _run) return;
                if (msg is MempoolMsg_TxId) {
                  final mempoolTx = msg.field0; // txid hash
                  final amounts = mempoolTx.amounts; // list of (account id, name, value unconfirmed)
                  final size = mempoolTx.size; // size in bytes of the tx
                  addTx(mempoolTx.txid, amounts, size);
                }
                if (msg is MempoolMsg_BlockHeight) {
                  clear();
                }
              },
              onDone: complete,
              onError: (_) => complete(),
            );
        await comp.future; // wait for the stream to complete
      } catch (e) {
        logger.w("Mempool listener failed: $e");
      }
      if (run != _run) return;
      await Future.delayed(Duration(seconds: 5));
    }
  }

  /// Ends the listener and forgets what it found.
  Future<void> stopMempoolListener() async {
    await _endRun();
  }

  /// Ends the current run and returns the number of the next one.
  Future<int> _endRun() async {
    final run = ++_run;
    state = MempoolState(running: false, unconfirmedFunds: {}, unconfirmedTx: []);
    await mempool.cancel();
    return run;
  }

  void addTx(String txId, List<MempoolAmount> unconfirmedValues, int size) {
    final unconfirmed = unconfirmedValues.map((a) => "${a.name} ${zatToString(BigInt.from(a.value))}").join(", ");
    // New collections: an updated copy of the old ones would compare equal to
    // them, and Riverpod notifies only when the state changes (#1738).
    final unconfirmedTx = [...state.unconfirmedTx, (txId, unconfirmed, size)];

    final unconfirmedFunds = {...state.unconfirmedFunds};
    for (var a in unconfirmedValues) {
      final account = a.account;
      final amount = a.value;
      unconfirmedFunds.update(
        account,
        (value) => value + amount,
        ifAbsent: () => amount,
      );
    }
    state = state.copyWith(unconfirmedTx: unconfirmedTx, unconfirmedFunds: unconfirmedFunds);
  }

  void clear() {
    state = state.copyWith(unconfirmedFunds: {}, unconfirmedTx: []);
  }
}

void runLogListener() async {
  final stream = setLogStream();
  final scope = ProviderScope.containerOf(appKey.currentContext!);
  final log = scope.read(logProvider.notifier);
  stream.listen((m) {
    log.append(m.message);
    if (m.span == "transaction") {
      toastification.show(
        description: Text(m.message),
        margin: EdgeInsets.all(8),
        borderRadius: BorderRadius.circular(8),
        animationDuration: Durations.long1,
        autoCloseDuration: Duration(seconds: 3),
      );
    }
  });
}

// Need a mempool provider to inform accounts
// that their balance may have changed due to
// new txs in the mempool

//   // Only settings from SharedPreferences
//   // This is called before getting the database

//   Future<void> loadSettings() async {
//     net = await getNetworkName();
//     lwd = await getProp(key: "lwd") ?? lwd;
//     syncInterval = await getProp(key: "sync_interval") ?? syncInterval;
//     blockExplorer = await getProp(key: "block_explorer") ?? blockExplorer;
//   }

/// Accounts whose last sync stopped because their transparent addresses could
/// not be looked up privately, and why.
class PrivateLookupFailure {
  final List<Account> accounts;
  final String reason;

  const PrivateLookupFailure(this.accounts, this.reason);
}

/// The failure waiting for the user, until a sync of its accounts succeeds;
/// null when there is none.
@Riverpod(keepAlive: true)
class FailedPrivateLookup extends _$FailedPrivateLookup {
  @override
  PrivateLookupFailure? build() => null;

  void failed(List<Account> accounts, String reason) {
    final ids = accounts.map((a) => a.id).toSet();
    final others = state?.accounts.where((a) => !ids.contains(a.id)) ?? const <Account>[];
    state = PrivateLookupFailure([...others, ...accounts], reason);
  }

  void synced(List<Account> accounts) {
    final failure = state;
    if (failure == null) return;
    final ids = accounts.map((a) => a.id).toSet();
    final left = failure.accounts.where((a) => !ids.contains(a.id)).toList();
    state = left.isEmpty ? null : PrivateLookupFailure(left, failure.reason);
  }
}

/// Accounts asked for while a sync was running, merged by id, with the
/// highest height requested.
class _SyncRequest {
  /// The user agreed to look the transparent addresses of these accounts up
  /// publicly: never merged with a request without it.
  final bool publicLookup;

  _SyncRequest({required this.publicLookup});

  final accounts = <int, Account>{};
  int? height;
  /// Manual once any merged request was manual: a user asked.
  SyncKind kind = SyncKind.auto;
}

@Riverpod(keepAlive: true)
class SynchronizerNotifier extends _$SynchronizerNotifier {
  /// Retries a manual sync makes before giving up.
  static const maxRetries = 10;

  /// True for the whole of a `startSynchronize` call: the run, its backoff
  /// waits, and the queued requests after it. A request made meanwhile is
  /// queued, never run alongside (V12 F-2).
  bool syncInProgress = false;
  StreamSubscription<int>? _autoSyncSubscription;
  /// Syncs asked for while one was running; they run when it ends.
  final _pending = <_SyncRequest>[];
  StreamSubscription<SyncEvent>? syncProgressSubscription;
  int retryCount = 0;
  /// Completes to end a backoff wait early, on cancel.
  Completer<void>? _waiting;
  /// The wait before manual retry number `attempt`. A field so tests can
  /// shorten it.
  Duration Function(int attempt) retryDelay = defaultRetryDelay;

  /// 30 s plus a random part that doubles with each attempt, up to 2^10 s.
  static Duration defaultRetryDelay(int attempt) =>
      Duration(seconds: 30 + Random().nextInt(pow(2, min(attempt, 10)).toInt()));

  @override
  SyncState build() {
    ref.onDispose(() {
      unawaited(_autoSyncSubscription?.cancel());
    });
    return SyncState(
      start: 0,
      end: 0,
      height: 0,
      time: 0,
      accounts: [],
    );
  }

  void begin(List<Account> accounts, int endHeight, SyncKind kind) {
    final minAccount = accounts.fold((0, 0), (a, b) {
      if (b.height < a.$1) return (b.height, b.time);
      return a;
    });
    state = SyncState(
      start: minAccount.$1,
      end: endHeight,
      height: minAccount.$1,
      accounts: accounts,
      time: minAccount.$2,
      kind: kind,
      attempt: retryCount,
    );
  }

  void update(int height, int time) {
    state = state.copyWith(height: height, time: time, attempt: 0, lookupAttempt: 0);
  }

  /// The private lookup of a range is at this attempt; the next height ends it.
  void privateLookup(int attempt, int attempts) {
    state = state.copyWith(lookupAttempt: attempt, lookupAttempts: attempts);
  }

  void end() {
    state = SyncState(
      start: 0,
      end: 0,
      height: 0,
      time: 0,
      accounts: [],
    );
  }

  /// Stops the sync in progress, whatever its kind: the run in Rust is asked
  /// to stop, a backoff wait ends now, and the queue is dropped. The kind
  /// decides what the page does next; see `cancelSyncFromPage`.
  Future<void> cancelSynchronization() async {
    if (!syncInProgress || state.cancelling) return;
    state = state.copyWith(cancelling: true);
    _pending.clear();
    _endWait();
    // This signals Rust; the sync mutation owns cleanup once Rust exits.
    await cancelSync(c: coinContext.coin);
  }

  /// Sync `accounts`. While a sync is running the request is queued and runs
  /// when it ends, merged with any other request made meanwhile; a
  /// cancellation drops the queue. Manual unless the caller is the height
  /// poll. [publicLookup] is the user's agreement to look the transparent
  /// addresses of [accounts] up publicly, for this sync only.
  Future<void> startSynchronize(
    List<Account> accounts, {
    int? currentHeight,
    SyncKind kind = SyncKind.manual,
    bool publicLookup = false,
  }) async {
    if (syncInProgress) {
      if (!state.cancelling) _queueRequest(accounts, currentHeight, kind, publicLookup);
      return;
    }
    syncInProgress = true;
    try {
      await _runSynchronize(accounts, currentHeight: currentHeight, kind: kind, publicLookup: publicLookup);
      while (_pending.isNotEmpty) {
        final next = _pending.removeAt(0);
        await _runSynchronize(
          next.accounts.values.toList(),
          currentHeight: next.height,
          kind: next.kind,
          publicLookup: next.publicLookup,
        );
      }
    } finally {
      syncInProgress = false;
      end();
    }
  }

  void _queueRequest(List<Account> accounts, int? currentHeight, SyncKind kind, bool publicLookup) {
    var pending = _pending.firstWhereOrNull((r) => r.publicLookup == publicLookup);
    if (pending == null) {
      pending = _SyncRequest(publicLookup: publicLookup);
      _pending.add(pending);
    }
    for (final account in accounts) {
      pending.accounts[account.id] = account;
    }
    if (currentHeight != null) {
      pending.height = max(pending.height ?? currentHeight, currentHeight);
    }
    if (kind == SyncKind.manual) pending.kind = SyncKind.manual;
  }

  /// Ends the backoff wait now, if there is one: the next attempt starts.
  void retryNow() => _endWait();

  void _endWait() {
    if (_waiting case final waiting? when !waiting.isCompleted) waiting.complete();
  }

  /// Waits out a backoff, counting it down, unless a cancel or
  /// [retryNow] ends it first; false when cancelled.
  Future<bool> _wait(Duration delay) async {
    final waiting = Completer<void>();
    _waiting = waiting;
    final end = Timer(delay, _endWait);
    final countdown = Timer.periodic(const Duration(seconds: 1), (_) {
      if (ref.mounted) state = state.copyWith(retryInSeconds: max(0, state.retryInSeconds - 1));
    });
    await waiting.future;
    end.cancel();
    countdown.cancel();
    _waiting = null;
    return !state.cancelling;
  }

  Future<void> _runSynchronize(
    List<Account> accounts, {
    int? currentHeight,
    required SyncKind kind,
    required bool publicLookup,
  }) async {
    final c = coinContext.coin;
    final settings = ref.read(appSettingsProvider).requireValue;
    if (settings.offline) return;

    retryCount = 0;
    var requestedHeight = currentHeight;

    while (true) {
      late Duration delay;
      late String failure;
      String? lookupFailure;
      try {
        logger.i("Starting Synchronization");
        final syncHeight = requestedHeight ?? await blockHeightService.fetchCurrent();
        requestedHeight = null;
        if (state.cancelling) return;

        begin(accounts, syncHeight, kind);

        final progress = synchronize(
          accounts: accounts.map((a) => a.id).toList(),
          currentHeight: syncHeight,
          checkpointAge: 500_000,
          fast: true,
          publicLookup: publicLookup,
          c: c,
        );
        await syncProgressSubscription?.cancel();

        final done = Completer<void>();
        SyncOutcome? outcome;
        syncProgressSubscription = progress.listen(
          (event) {
            switch (event) {
              case SyncEvent_Progress(:final height, :final time):
                retryCount = 0;
                update(height, time);
              case SyncEvent_PrivateLookup(:final attempt, :final attempts):
                privateLookup(attempt, attempts);
              case SyncEvent_PrivateLookupFailed(:final reason):
                lookupFailure = reason;
              case SyncEvent_Finished(outcome: final finished):
                outcome = finished;
            }
          },
          onError: (e) {
            done.completeError(e is AnyhowException ? e : AnyhowException(e.toString()));
          },
          onDone: () {
            done.complete();
          },
          cancelOnError: true,
        );

        await done.future;

        // Rust cancellation closes normally, just like a successful sync.
        if (state.cancelling) return;
        switch (outcome) {
          case SyncOutcome_Skipped():
            // Another sync held the lock: nothing ran, nothing to report.
            logger.i("Synchronization skipped: another sync is running");
            return;
          case SyncOutcome_Cancelled():
            logger.i("Synchronization cancelled");
            return;
          default:
        }
        if (lookupFailure case final reason?) {
          logger.w("Synchronization stopped, the private lookup failed: $reason");
          ref.read(failedPrivateLookupProvider.notifier).failed(accounts, reason);
          // The notice tells; the next schedule tries privately again.
          if (kind == SyncKind.auto) return;
        } else {
          logger.i("Synchronization Completed");
          ref.read(failedPrivateLookupProvider.notifier).synced(accounts);
          // Fetch tx details in the background for all accounts
          unawaited(Future(() async {
            try {
              await fetchTxDetails(accounts: accounts.map((a) => a.id).toList(), c: c);
            } on AnyhowException catch (e) {
              logger.e("Error fetching tx details: $e");
            }
            // A pass that failed may have got some, and knows why it failed.
            if (!ref.mounted) return;
            ref.invalidate(accountProvider);
            ref.invalidate(getTxDetailsProvider);
            ref.invalidate(missingDetailsProvider);
          }));
          return;
        }
      } on AnyhowException catch (e) {
        if (kind == SyncKind.auto) {
          // Progress so far is committed; the next schedule picks it up.
          logger.w("Auto sync interrupted: $e");
          if (WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) {
            showSnackbar("Synchronization interrupted; it will retry at the next schedule");
          }
          return;
        }
        retryCount++;
        if (retryCount > maxRetries) {
          logger.e("Sync error: $e\n\nGiving up after $maxRetries retries");
          final context = navigatorKey.currentContext;
          if (context != null && context.mounted) {
            await ErrorDialog.show(
              context,
              error: e,
              customMessage: "Synchronization failed $maxRetries times in a row. Check the server and try again.",
            );
          }
          return;
        }
        delay = retryDelay(retryCount);
        failure = errorDisplayText(e).replaceFirst("Cannot synchronize: ", "");
        logger.e("Sync error: $e\n\nRetrying in ${delay.inSeconds} seconds (attempt $retryCount of $maxRetries)");
      } finally {
        end();
        ref.invalidate(getAccountsProvider);
        ref.invalidate(accountProvider);
        await syncProgressSubscription?.cancel();
        syncProgressSubscription = null;
      }
      if (lookupFailure case final reason?) {
        // Asked at once: another try is the user's choice, not a backoff.
        final choice = await _askAboutLookup(accounts, reason);
        if (choice == null) return;
        publicLookup = choice == PrivateLookupChoice.goPublic;
        retryCount = 0;
        continue;
      }
      // The wait is visible on the page, with its cancel button live.
      state = state.copyWith(
        kind: kind,
        accounts: accounts,
        attempt: retryCount,
        failure: failure,
        retryInSeconds: delay.inSeconds,
      );
      if (!await _wait(delay)) return;
      state = state.copyWith(failure: null, retryInSeconds: 0);
    }
  }

  /// What to do about a private lookup that failed; null for nothing, also
  /// when there is no page to ask on or it is locked: the notice stays.
  Future<PrivateLookupChoice?> _askAboutLookup(List<Account> accounts, String reason) async {
    final context = navigatorKey.currentContext;
    if (context == null || !context.mounted || (ref.read(lifecycleProvider).value ?? false)) return null;
    return await askPrivateLookup(
      context,
      reason: reason,
      accounts: accounts,
      canGoPublic: ref.read(appSettingsProvider).requireValue.privateDetails.mode == PirMode.whenPossible,
    );
  }

  Future<void> autoSync({bool now = false, int? interval}) async {
    final settings = await ref.read(appSettingsProvider.future);
    final effectiveInterval = interval ?? (int.tryParse(settings.syncInterval) ?? 0);

    if (settings.offline || effectiveInterval <= 0) {
      stopAutoSync();
      return;
    }

    if (_autoSyncSubscription == null) {
      var forceFirstHeight = now;
      _autoSyncSubscription = blockHeightService.heights.listen(
        (height) {
          ref.read(currentHeightProvider.notifier).updateFromService(height);
          _queueAutoSync(height, force: forceFirstHeight);
          forceFirstHeight = false;
        },
        onError: (Object error, StackTrace stackTrace) {
          logger.e("Block height polling failed", error: error, stackTrace: stackTrace);
        },
      );
    } else if (now) {
      final height = blockHeightService.lastHeight ?? await blockHeightService.fetchCurrent();
      _queueAutoSync(height, force: true);
    }
  }

  /// Ends the height poll.
  void stopAutoSync() {
    unawaited(_autoSyncSubscription?.cancel());
    _autoSyncSubscription = null;
  }

  /// Autosync requests go through the same queue as manual ones: a request
  /// made while a sync runs is merged and runs next.
  void _queueAutoSync(int height, {required bool force}) {
    unawaited(syncIfNeeded(height, now: force, kind: SyncKind.auto).catchError((Object error, StackTrace stackTrace) {
      logger.e("AutoSync failed", error: error, stackTrace: stackTrace);
    }));
  }

  /// Syncs the enabled accounts that are due, or all of them when `now`.
  /// The kind defaults to manual for `now`, since a user asked, and to auto
  /// otherwise.
  Future<void> syncIfNeeded(int currentHeight, {required bool now, SyncKind? kind}) async {
    final settings = ref.read(appSettingsProvider).requireValue;
    // An interval of 0 means never, not "behind by at least 0 blocks",
    // which every account is: a block-height subscription that outlived
    // the setting must not sync everything on every block.
    final interval = int.tryParse(settings.syncInterval) ?? 0;
    if (!now && interval <= 0) return;
    List<Account> accountsToSync = [];
    final accounts = await ref.read(getAccountsProvider.future);
    for (var account in accounts) {
      if (account.enabled) {
        final height = account.height;
        if (now || currentHeight - height >= interval) {
          logger.i("Sync needed for ${account.name}");
          accountsToSync.add(account);
        }
      }
    }
    if (accountsToSync.isNotEmpty) {
      await startSynchronize(
        accountsToSync,
        currentHeight: currentHeight,
        kind: kind ?? (now ? SyncKind.manual : SyncKind.auto),
      );
    }
  }
}

/// Cancels the sync in progress from a page. The run stops at once. An auto
/// sync then asks whether to turn auto sync off, since the next schedule
/// would otherwise start it again; a manual one just stops.
Future<void> cancelSyncFromPage(BuildContext context, WidgetRef ref) async {
  final kind = ref.read(synchronizerProvider).kind;
  await ref.read(synchronizerProvider.notifier).cancelSynchronization();
  if (kind != SyncKind.auto || !context.mounted) return;
  final disable = await confirmDialog(
    context,
    title: "Disable auto sync?",
    message: "This synchronization was started automatically and will start again at the next "
        "schedule. Turn auto sync off? It can be turned back on in Settings by setting a sync interval.",
    btnOkText: "Disable",
    btnCancelText: "Keep",
  );
  if (!disable) return;
  await ref.read(appSettingsProvider.notifier).setSyncInterval("0");
  await ref.read(synchronizerProvider.notifier).autoSync(interval: 0);
}

final walletBackgroundProvider = Provider((ref) => WalletBackground(ref));

/// What runs on its own for the open wallet: the height poll with its auto
/// syncs, the mempool listener and the price fetch. The splash opens it once
/// the wallet's connection is applied. The poll and the listener wait for the
/// first account: a wallet without one has nothing to look for (#1785).
class WalletBackground {
  final Ref _ref;
  WalletBackground(this._ref);

  bool _running = false;

  void open(AppSettings settings) {
    _ref.read(priceProvider.notifier).follow(settings);
    _ref.container.listen(getAccountsProvider, fireImmediately: true, (_, accounts) {
      final list = accounts.value;
      if (list == null || accounts.isLoading) return;
      _follow(list.isNotEmpty);
    });
  }

  void _follow(bool hasAccounts) {
    if (hasAccounts == _running) return;
    _running = hasAccounts;
    final synchronizer = _ref.read(synchronizerProvider.notifier);
    final mempool = _ref.read(mempoolProvider.notifier);
    if (hasAccounts) {
      unawaited(synchronizer.autoSync());
      unawaited(mempool.runMempoolListener());
    } else {
      synchronizer.stopAutoSync();
      unawaited(mempool.stopMempoolListener());
    }
  }

  /// The connection changed: what runs starts over on the new one.
  void reconnect() {
    if (!_running) return;
    final synchronizer = _ref.read(synchronizerProvider.notifier);
    unawaited(synchronizer.cancelSynchronization());
    unawaited(synchronizer.autoSync());
    unawaited(_ref.read(mempoolProvider.notifier).runMempoolListener());
  }

  /// The auto sync interval changed: 0 ends the height poll.
  void setSyncInterval(int interval) {
    if (_running) unawaited(_ref.read(synchronizerProvider.notifier).autoSync(interval: interval));
  }
}

@Riverpod(keepAlive: true)
class TransparentScan extends _$TransparentScan {
  int gapLimit = 40;
  StreamSubscription? progressSubscription;
  TransparentScanner? scanner;

  @override
  String build() {
    return "";
  }

  bool get running => state.isNotEmpty;

  /// [publicLookup] is the user's agreement to look the addresses up
  /// publicly, for this scan only.
  Future<void> run(
    BuildContext context,
    int account,
    int gapLimit, {
    required void Function() onComplete,
    bool publicLookup = false,
  }) async {
    // One scan at a time: a second Run while one is pending would create a
    // second scanner and leave the first one beyond Stop's reach (#1578).
    // The placeholder flips the dialog to Stop before the first await.
    if (scanner != null || progressSubscription != null) return;
    state = "Starting…";
    String? lookupFailure;
    try {
      final c = coinContext.coin;
      final sc = await TransparentScanner.newInstance();
      scanner = sc;
      final endHeight = await getCurrentHeight(c: c);
      final sub = sc.run(endHeight: endHeight, gapLimit: gapLimit, account: account, publicLookup: publicLookup, c: c);
      progressSubscription = sub.listen(
        (event) {
          switch (event) {
            case ScanEvent_Address(:final address):
              state = address;
            case ScanEvent_PrivateLookup(:final attempt, :final attempts):
              state = privateLookupStatus(attempt, attempts);
            case ScanEvent_PrivateLookupFailed(:final reason):
              lookupFailure = reason;
          }
        },
        onDone: () {
          _ended();
          if (lookupFailure case final reason?) {
            unawaited(_askAboutLookup(context, account, gapLimit, reason, onComplete));
          } else {
            onComplete();
          }
        },
        onError: (e) {
          // The scan's failure arrives here now (#1502); the dialog goes
          // back to Run, as after a completed scan.
          _ended();
          final exception = e as AnyhowException;
          if (context.mounted) showException(context, exception.message);
        },
        cancelOnError: true,
      );
    } on AnyhowException catch (e) {
      _ended();
      if (context.mounted) await showException(context, e.message);
    }
  }

  /// Ready for another scan.
  void _ended() {
    state = "";
    scanner = null;
    progressSubscription = null;
  }

  /// The addresses could not be looked up privately: asks what to do, and
  /// runs the scan again if the user says so. What it had found is stored.
  Future<void> _askAboutLookup(
    BuildContext context,
    int account,
    int gapLimit,
    String reason,
    void Function() onComplete,
  ) async {
    ref.invalidate(accountProvider);
    ref.invalidate(getAccountsProvider);
    final accounts = await ref.read(getAccountsProvider.future);
    final settings = await ref.read(appSettingsProvider.future);
    if (!context.mounted) return;
    final choice = await askPrivateLookup(
      context,
      scan: true,
      reason: reason,
      accounts: accounts.where((a) => a.id == account).toList(),
      canGoPublic: settings.privateDetails.mode == PirMode.whenPossible,
    );
    if (choice == null || !context.mounted) return;
    await run(
      context,
      account,
      gapLimit,
      onComplete: onComplete,
      publicLookup: choice == PrivateLookupChoice.goPublic,
    );
  }

  Future<void> cancel() async {
    final sc = scanner;
    scanner = null;
    if (sc != null) {
      await sc.cancel();
    }
    await progressSubscription?.cancel();
    progressSubscription = null;
    state = "";
  }
}

@riverpod
class GetTxDetails extends _$GetTxDetails {
  @override
  Future<TxAccount> build(int id, int account) async {
    final c = coinContext.coin;
    return await getTxDetails(idTx: id, account: account, c: c);
  }
}

/// The transactions of [account] without details and why, by transaction id.
///
/// Read again when a details pass or a public fetch ends and when the
/// setting changes. Not when a sync brings transactions: the pass that
/// follows is about to fetch theirs, and a warning that comes and goes with
/// every payment would soon be ignored.
@Riverpod(keepAlive: true)
Future<Map<int, MissingDetails>> missingDetails(Ref ref, int account) async {
  final missing = await missingTxDetails(account: account, c: coinContext.coin);
  return {for (final m in missing) m.idTx: m};
}

/// The fetch of details the user asked for; the state is whether one is
/// running. Kept alive so that it finishes, and is not started twice, when
/// the page that asked is left.
@Riverpod(keepAlive: true)
class DetailsFetch extends _$DetailsFetch {
  @override
  bool build(int account) => false;

  /// Ask the wallet's server for the details of one transaction, or of every
  /// one that has none; with [skipPrivate], but those a private lookup may
  /// give. Returns how many it got; throws when it got none.
  Future<int> publicly({int? idTx, bool skipPrivate = false}) =>
      _run((account, c) => fetchTxDetailsPublicly(account: account, idTx: idTx, skipPrivate: skipPrivate, c: c));

  /// Look the details of one transaction up privately, or of every one that
  /// can be. Never followed by a public request. Returns how many it got;
  /// throws when the lookups failed.
  Future<int> privately({int? idTx}) => _run((account, c) => fetchTxDetailsPrivately(account: account, idTx: idTx, c: c));

  Future<int> _run(Future<int> Function(int account, Coin c) fetch) async {
    if (state) return 0;
    // Not the bare name: that is the account provider's function.
    final account = this.account;
    state = true;
    try {
      return await fetch(account, coinContext.coin);
    } finally {
      state = false;
      ref.invalidate(missingDetailsProvider(account));
      ref.invalidate(accountProvider(account));
      ref.invalidate(getTxDetailsProvider);
    }
  }
}

@Riverpod(keepAlive: true)
class Lifecycle extends _$Lifecycle {
  DateTime unlockTime = DateTime.fromMillisecondsSinceEpoch(0);
  bool? locked;

  /// Resolves without a loading frame whenever it can: the splash reads
  /// the settings before any guarded page, so the first state is already
  /// AsyncData and a page's `pinlock.value ?? false` never sees a missing
  /// value as "unlocked" (#1534). Only settings still loading are awaited.
  @override
  FutureOr<bool> build() {
    if (locked case final locked?) return locked;
    if (ref.watch(appSettingsProvider).value case final settings?) {
      locked = settings.needPin;
      return settings.needPin;
    }
    return _awaitSettings();
  }

  Future<bool> _awaitSettings() async {
    final settings = await ref.watch(appSettingsProvider.future);
    locked = settings.needPin;
    return settings.needPin;
  }

  void unlock() {
    unlockTime = DateTime.now();
    locked = false;
    state = AsyncData(false);
  }

  Future<void> lock({bool force = true}) async {
    final settings = await ref.read(appSettingsProvider.future);
    if (!settings.needPin) return;
    if (force || DateTime.now().difference(unlockTime).inSeconds > 30) {
      unlockTime = DateTime.fromMillisecondsSinceEpoch(0);
      locked = true;
      state = AsyncData(true);
    }
  }
}

class LifecycleWatcher with WidgetsBindingObserver {
  static LifecycleWatcher instance = LifecycleWatcher();

  bool disabled = false;

  void init() {
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      final scope = ProviderScope.containerOf(appKey.currentContext!);
      scope.read(lifecycleProvider.notifier).lock(force: false);
    }
    if (state == AppLifecycleState.paused) {
      // Voting driver runs are wallet-scoped background work: stop them at
      // the boundary instead of letting them race the suspended process.
      // The runs are durable and resume on the next round open.
      final scope = ProviderScope.containerOf(appKey.currentContext!);
      scope.read(votingDriveStopAllProvider.notifier).run();
    }
  }
}

@freezed
sealed class AccountsPageData with _$AccountsPageData {
  const factory AccountsPageData({
    required AppSettings settings,
    required List<Account> accounts,
    required double? price,
    required Folder? selectedFolder,
  }) = _AccountsPageData;
}

@riverpod
Future<AccountsPageData> accountsPageData(Ref ref) async {
  final settings = await ref.watch(appSettingsProvider.future);
  final accounts = await ref.watch(getAccountsProvider.future);
  final price = ref.watch(priceProvider);
  final selectedFolder = ref.watch(selectedFolderProvider);

  return AccountsPageData(
    settings: settings,
    accounts: accounts,
    price: price,
    selectedFolder: selectedFolder,
  );
}

// Base account data - accounts + currentAccount
@freezed
sealed class BasicAccountData with _$BasicAccountData {
  const factory BasicAccountData({
    required List<Account> allAccounts,
    required AccountData? currentAccount,
  }) = _BasicAccountData;
}

@riverpod
Future<BasicAccountData> basicAccountData(Ref ref, int account) async {
  final allAccounts = await ref.watch(getAccountsProvider.future);
  final currentAccount = await ref.watch(accountProvider(account).future);

  return BasicAccountData(
    allAccounts: allAccounts,
    currentAccount: currentAccount,
  );
}

// Account page data - extends BasicAccountData with syncState
@freezed
sealed class AccountPageData with _$AccountPageData {
  const factory AccountPageData({
    required List<Account> allAccounts,
    required AccountData? currentAccount,
    required SyncProgressAccount? syncState,
  }) = _AccountPageData;
}

@riverpod
Future<AccountPageData> accountPageData(Ref ref, int account) async {
  final basicData = await ref.watch(basicAccountDataProvider(account).future);
  final accountId = basicData.currentAccount?.account.id;
  final syncState = accountId != null ? await ref.watch(syncStateAccountProvider(accountId).future) : null;

  return AccountPageData(
    allAccounts: basicData.allAccounts,
    currentAccount: basicData.currentAccount,
    syncState: syncState,
  );
}

// Full account page data - extends AccountPageData with price + mempool
@freezed
sealed class FullAccountPageData with _$FullAccountPageData {
  const factory FullAccountPageData({
    required List<Account> allAccounts,
    required AccountData? currentAccount,
    required SyncProgressAccount? syncState,
    required double? price,
    required MempoolState mempool,
  }) = _FullAccountPageData;
}

@riverpod
Future<FullAccountPageData> fullAccountPageData(Ref ref, int account) async {
  final accountData = await ref.watch(accountPageDataProvider(account).future);
  final price = ref.watch(priceProvider);
  final mempool = ref.watch(mempoolProvider);

  return FullAccountPageData(
    allAccounts: accountData.allAccounts,
    currentAccount: accountData.currentAccount,
    syncState: accountData.syncState,
    price: price,
    mempool: mempool,
  );
}

@freezed
sealed class QRSettings with _$QRSettings {
  factory QRSettings({
    required bool enabled,
    required double size,
    required int ecLevel,
    required int delay,
    required int repair,
  }) = _QRSettings;
}

@Riverpod(keepAlive: true)
class VaultNotifier extends _$VaultNotifier {
  @override
  Future<Vault> build() async {
    return Vault.create();
  }

  Future<void> test() async {
    final vault = await future;
    await vault.rustVault.test();
  }

  Future<bool> hasVault() async {
    logger.i("VaultNotifier.hasVault");
    final vault = await future;
    return vault.hasVault();
  }

  Future<Uint8List?> get masterPk async {
    final vault = await future;
    return vault.masterPk;
  }

  Future<void> initialize(String password) async {
    final vault = await future;
    await vault.initialize(password);
  }

  Future<void> deleteLocalVault() async {
    final vault = await future;
    await vault.deleteLocalVault();
  }

  Future<void> resetDevicePart() async {
    final vault = await future;
    await vault.resetDevicePart();
  }

  Future<void> registerDevice({required String password, required Uint8List prf}) async {
    logger.i("VaultNotifier.registerDevice");
    final vault = await future;
    await vault.registerDevice(password: password, prf: prf);
  }

  Future<Uint8List> downloadVaultBytes() async {
    logger.i("VaultNotifier.downloadVaultBytes");
    final vault = await future;
    return vault.downloadVaultBytes();
  }

  Future<List<RestoredAccount>> recoverWithPrf({required Uint8List vaultBytes, required Uint8List prf}) async {
    logger.i("VaultNotifier.recoverWithPrf");
    final vault = await future;
    return vault.recoverWithPrf(vaultBytes: vaultBytes, prf: prf);
  }

  Future<List<RestoredAccount>> recoverVault({required Uint8List vaultBytes, required String masterPassword}) async {
    logger.i("VaultNotifier.recoverVault");
    final vault = await future;
    return vault.recoverVault(vaultBytes: vaultBytes, masterPassword: masterPassword);
  }

  Future<void> storeAccount({required String name, required String seed, required int aindex, required bool useInternal, required int birthHeight}) async {
    EasyDebounce.debounce('vault-store', Duration(milliseconds: 5000), () async {
      logger.i("Storing account into vault: name=$name, aindex=$aindex, useInternal=$useInternal, birthHeight=$birthHeight");
      final vault = await future;
      final pk = (await vault.masterPk)!;
      await vault.storeAccount(name: name, seed: seed, aindex: aindex, useInternal: useInternal, birthHeight: birthHeight, pk: pk);
    });
  }

  Future<void> signOut() async {
    logger.i("VaultNotifier.signOut");
    if (ref.read(votingSubmissionGuardProvider)) {
      throw Exception(
        "A voting submission is in progress. Wait for it to finish before signing out.",
      );
    }
    // Wallet switch: stop this wallet's runs (none live past the guard
    // above).
    ref.read(votingDriveStopAllProvider.notifier).run();
    final vault = await future;
    await vault.signOut();
  }

  Future<void> signIn() async {
    logger.i("VaultNotifier.signIn");
    final vault = await future;
    await vault.signIn(silent: false);
  }
}

// ── Plugin providers ────────────────────────────────────────────────────

@riverpod
Future<List<plugin_api.PluginInfo>> pluginList(Ref ref) async {
  final c = coinContext.coin;
  return await plugin_api.listPlugins(c: c);
}

@riverpod
Future<List<plugin_api.MemoSection>> pluginMemoSections(
  Ref ref,
  List<int> memoBytes,
  Coin c,
) async {
  return await plugin_api.parseMemoWithPlugins(memoBytes: memoBytes, c: c);
}

// ── Migration providers ────────────────────────────────────────────────────

/// The height the upgrade checks answer for, the block after it being the one
/// a transaction is built for; null to assume the latest upgrade the network
/// schedules (#1740).
///
/// The highest height the wallet has synced to, which moves as a sync runs, so
/// a session open across an activation follows it without a server call.
/// Offline it is null even with accounts: a cold wallet never syncs, and its
/// accounts stay at their birth heights. A wallet with no account yet asks
/// the server for the tip once, and assumes the latest upgrade when the
/// server does not answer.
final upgradeCheckHeightProvider = FutureProvider<int?>((ref) async {
  final settings = await ref.watch(appSettingsProvider.future);
  if (settings.offline) return null;
  final accounts = await ref.watch(getAccountsProvider.future);
  if (accounts.isEmpty) {
    try {
      return await ref.read(currentHeightProvider.notifier).fetch();
    } catch (e) {
      logger.w("Current height unavailable: $e");
      return null;
    }
  }
  final syncing = ref.watch(synchronizerProvider.select((s) => s.height));
  return accounts.fold<int>(syncing, (h, a) => max(h, a.height));
});

/// Whether a transaction built now may use Ironwood, at the height of
/// [upgradeCheckHeightProvider].
final ironwoodActiveProvider = FutureProvider<bool>((ref) async {
  final height = await ref.watch(upgradeCheckHeightProvider.future);
  return await isIronwoodActive(height: height, c: coinContext.coin);
});

/// Whether NU8 has closed Sapling to funds from other pools, for a
/// transaction built now, at the height of [upgradeCheckHeightProvider].
final saplingClosedProvider = FutureProvider<bool>((ref) async {
  final height = await ref.watch(upgradeCheckHeightProvider.future);
  return await isSaplingClosed(height: height, c: coinContext.coin);
});

/// The shielded pools whose spending key the account holds, as a pool mask.
final accountSpendPoolsProvider = FutureProvider.family<int, int>((ref, account) async {
  return await getAccountSpendPools(account: account, c: coinContext.coin);
});

/// Whether `account` is offered Note Migration: it must sign locally, many
/// times per run, so viewing, hardware and FROST group accounts are not.
bool canMigrate(Account account, int spendPools) =>
    !account.incomingOnly && account.hw == 0 && !account.frost && spendPools & (2 | 4 | 8) != 0;

// ── Voting round drive providers ────────────────────────────────────────────
//
// Live counterpart of the round driver described in
// docs/voting-submission-orchestration.md: the UI saves only `Decision`
// values; prepare, start, and status polling go through the Rust host
// adapter, and the durable truth lives in the voting sidecar.

/// Blocks destructive wallet actions (account deletion, vault sign-out,
/// wallet removal) while a voting submission run is in flight.
@Riverpod(keepAlive: true)
class VotingSubmissionGuard extends _$VotingSubmissionGuard {
  @override
  bool build() => false;

  void setActive(bool active) {
    state = active;
  }
}

/// The runs live in this process, by round and account: two accounts can
/// take part in the same round at once, each with its own run. The
/// keep-alive job of each (round, account) owns its handle; this index
/// lets the wallet-level stop reach them and keeps the submission guard
/// truthful across rounds.
final Map<String, VotingDrive> _liveVotingDrives = {};

String _liveVotingKey(String roundId, int account) => "$roundId:$account";

void _syncVotingSubmissionGuard(Ref ref) {
  ref
      .read(votingSubmissionGuardProvider.notifier)
      .setActive(_liveVotingDrives.isNotEmpty);
}

/// State of the submission job for one round: an explicit prepare step
/// (eligibility preview), then a run observed through its status stream.
@freezed
sealed class VotingDriveJobState with _$VotingDriveJobState {
  const factory VotingDriveJobState({
    required String stage, // idle|preparing|ready|starting|driving|error
    VotingEligibilityPreview? eligibility,
    /// Last streamed run status; null before the run sent one.
    VotingDriveStatus? status,
    /// Where the round stands in the sidecar, read when the page opened.
    VotingRoundStanding? standing,
    String? error,
  }) = _VotingDriveJobState;
}

/// Submission job for one round. `prepare` persists the bundle layout and
/// returns the eligibility preview the UI shows before the voter commits;
/// `start` hands the round to the Rust run, which casts the votes and then
/// confirms the helper shares on its own task. The job owns the run's handle
/// and its status subscription, like the mempool listener owns the mempool
/// stream, so both outlive the page: leaving the round page does not stop
/// the run, and a page reopened mid-run finds the job still driving.
@Riverpod(keepAlive: true)
class VotingDriveJob extends _$VotingDriveJob {
  String _roundId = "";
  String _roundName = "";
  int _account = 0;
  final VotingDrive _drive = VotingDrive();
  StreamSubscription<VotingDriveStatus>? _statuses;
  /// The voter stopped the run from the page; a reopen then offers "Resume"
  /// instead of resuming by itself. A wallet-level stop does not set it.
  bool _cancelledByUser = false;
  /// A cancel asked while the run was still gathering its inputs, applied
  /// on its first status.
  bool _cancelPending = false;

  @override
  VotingDriveJobState build(String roundId, int account) {
    _roundId = roundId;
    _account = account;
    ref.onDispose(() {
      _statuses?.cancel();
      _drive.cancel();
      _leaveLiveIndex();
    });
    return const VotingDriveJobState(stage: "idle");
  }

  /// Persists the round's bundle layout and records the eligibility preview.
  /// Returns false on failure; the reason is in `state.error`.
  Future<bool> prepare({required String lightwalletdUrl, required String roundName}) async {
    if (state.stage == "preparing" || state.stage == "starting" || state.stage == "driving") {
      return false;
    }
    state = state.copyWith(stage: "preparing", error: null, eligibility: null);
    try {
      final eligibility = await votingPrepareRound(
        roundId: _roundId,
        lightwalletdUrl: lightwalletdUrl,
        roundName: roundName,
        account: _account,
        c: coinContext.coin,
      );
      state = state.copyWith(stage: "ready", eligibility: eligibility);
      return true;
    } on Exception catch (e) {
      state = state.copyWith(stage: "error", error: errorDisplayText(e));
      return false;
    }
  }

  /// Starts the run after the ballot was confirmed. A run already live for
  /// the round is kept rather than duplicated.
  Future<void> start({required String lightwalletdUrl, required String roundName}) async {
    if (state.stage == "starting" || state.stage == "driving") return;
    // The run re-gathers every round input over the network before its
    // first status; reflect the start immediately so the UI is not stuck on
    // the ballot behind a closed dialog.
    state = state.copyWith(stage: "starting", error: null, status: null);
    _roundName = roundName;
    _cancelledByUser = false;
    _cancelPending = false;
    _liveVotingDrives[_liveVotingKey(_roundId, _account)] = _drive;
    _syncVotingSubmissionGuard(ref);
    await _statuses?.cancel();
    _statuses = _drive
        .run(
          roundId: _roundId,
          lightwalletdUrl: lightwalletdUrl,
          roundName: roundName,
          account: _account,
          c: coinContext.coin,
        )
        .listen(_onStatus, onError: _onError, onDone: _onDone);
  }

  /// Cooperatively cancels the run; durable effects stay and a later start
  /// re-plans from the sidecar. The stream delivers the cancelled snapshot
  /// once the step in flight ends.
  void cancel() {
    _cancelledByUser = true;
    if (state.stage == "starting") {
      _cancelPending = true;
    } else {
      _drive.cancel();
    }
  }

  /// Resumes the round's submission when the sidecar says one was started
  /// and is not settled, so a page opened after the app was closed or the
  /// run was stopped at a pause picks the submission up where it left off.
  /// A run that is live, or that the voter cancelled, is left alone.
  Future<void> resume({
    required String lightwalletdUrl,
    required String roundName,
    required List<int> proposalIds,
    bool offline = false,
  }) async {
    if (state.stage == "starting" || state.stage == "preparing") return;
    if (state.stage == "driving" && (state.status?.running ?? true)) return;
    final VotingRoundStanding standing;
    try {
      standing = await votingRoundStanding(
        roundId: _roundId,
        proposalIds: proposalIds,
        account: _account,
        c: coinContext.coin,
      );
    } on Exception catch (e) {
      logger.i("[Voting] standing of $_roundId unavailable: $e");
      return;
    }
    state = state.copyWith(standing: standing);
    if (!standing.workPending || offline || _cancelledByUser) return;
    logger.i("[Voting] resuming the submission of $_roundId");
    await start(lightwalletdUrl: lightwalletdUrl, roundName: roundName);
  }

  void _onStatus(VotingDriveStatus status) {
    state = state.copyWith(stage: "driving", status: status);
    if (_cancelPending) {
      _cancelPending = false;
      _drive.cancel();
    }
    if (!status.running) {
      _stopped();
      // Announced wherever the voter is, like a sent transaction: the run
      // may well have finished while they were on another page.
      final q = status.quiescence;
      if (q == "done") {
        showSnackbar("Votes submitted: $_roundName");
      } else if (q != "cancelled") {
        showSnackbar("Voting $_roundName: ${votingQuiescenceLabel(q)}");
      }
    }
  }

  void _onError(Object error) {
    state = state.copyWith(stage: "error", error: error.toString());
    _stopped();
    showSnackbar("Voting $_roundName failed: $error");
  }

  void _onDone() {
    // A stream that ends without a final snapshot (the Rust side went away)
    // is not a live run either.
    if (state.stage == "starting" || state.stage == "driving") {
      if (state.status?.running ?? true) {
        state = state.copyWith(stage: "error", error: "The submission run ended unexpectedly");
      }
      _stopped();
    }
  }

  void _stopped() {
    _leaveLiveIndex();
    _syncVotingSubmissionGuard(ref);
  }

  /// Removes this job's own run from the live index, and only its own: the
  /// entry is keyed by round and account, but a stale job must not drop a
  /// newer run of the same account either.
  void _leaveLiveIndex() {
    final key = _liveVotingKey(_roundId, _account);
    if (identical(_liveVotingDrives[key], _drive)) _liveVotingDrives.remove(key);
  }
}

/// Headline for a live run's status: its phase while it runs, its stop
/// reason once it stopped.
String votingStatusHeadline(VotingDriveStatus status) {
  if (!status.running) return votingQuiescenceLabel(status.quiescence);
  if (status.phase == "confirming_shares") {
    return "Votes cast, confirming helper shares (${status.sharesConfirmed} of ${status.sharesTotal})";
  }
  return "Submitting votes";
}

/// Friendly headline for a run's stop reason, as formatted in
/// `rust/src/voting/drive.rs`.
String votingQuiescenceLabel(String? quiescence) {
  final q = quiescence;
  if (q == null) return "Submitting votes";
  if (q == "done") return "Votes submitted";
  if (q.startsWith("background_shares")) {
    return "Votes cast, confirming helper shares";
  }
  final closed = RegExp(r'^round_closed\((\d+)\)$').firstMatch(q);
  if (closed != null) {
    return "The round closed with ${closed.group(1)} helper shares unconfirmed";
  }
  final unrecoverable = RegExp(r'^unrecoverable\((\d+)\)$').firstMatch(q);
  if (unrecoverable != null) {
    return "${unrecoverable.group(1)} helper shares could not be delivered";
  }
  if (q == "cancelled") return "Submission cancelled";
  if (q.startsWith("needs_ballot")) return "Ballot incomplete";
  if (q.startsWith("needs_delegation_signatures")) {
    return "Delegation signatures needed";
  }
  if (q == "needs_bundle_setup") return "Bundle setup needed — prepare again";
  if (q == "chain_terminal") return "Chain rejected the submission";
  if (q == "chain_recovery_stalled") {
    return "Submission recovery stalled — try again later";
  }
  if (q == "failures") return "Submission failed";
  if (q.startsWith("pass_budget_exhausted")) return "Paused — resume to continue";
  return q.replaceAll('_', ' ');
}

/// Re-runnable trigger to stop every live run. Backgrounding and wallet
/// switches invoke it so no run outlives its wallet; durable effects stay
/// and a later start re-plans from the sidecar. Each run's job sees the
/// cancelled snapshot on its stream and leaves the live index itself.
@Riverpod(keepAlive: true)
class VotingDriveStopAll extends _$VotingDriveStopAll {
  @override
  void build() {}

  void run() {
    final drives = List.of(_liveVotingDrives.values);
    for (final drive in drives) {
      drive.cancel();
    }
    if (drives.isNotEmpty) {
      logger.i("[Voting] stopped ${drives.length} submission run(s)");
    }
  }
}
