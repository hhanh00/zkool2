import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart';
import 'package:gap/gap.dart';
import 'package:go_router/go_router.dart';

import 'package:zkool/main.dart';
import 'package:zkool/pages/sweep.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/sync.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/error_display.dart';
import 'package:zkool/widgets/pool_select.dart';
import 'package:zkool/router.dart';

const postQuantumUnseenMessage = "This server can't see payments to this address. "
    "To find them, switch to a server that can, then reset the account.";

class ReceivePage extends ConsumerStatefulWidget {
  final int account;
  const ReceivePage({super.key, required this.account});

  @override
  ConsumerState<ReceivePage> createState() => ReceivePageState();
}

class ReceivePageState extends ConsumerState<ReceivePage> {
  late final c = coinContext.coin;
  Account? account;
  Addresses? addresses;
  int uaPools = 0;
  int availablePools = 0;
  /// An address fetch is in flight: the pool selector and the new-address
  /// button refuse input until it lands, so the address shown always
  /// belongs to the selection shown (#1483).
  bool loading = false;

  @override
  void initState() {
    super.initState();

    Future(() async {
      final a = await ref.read(accountProvider(widget.account).future);
      final pools = a.pool; // All pools including transparent
      final ironwoodActive = ref.read(ironwoodActiveProvider).value ?? false;
      final defaultPools = defaultUAPools(pools, ironwoodActive: ironwoodActive);
      if (!mounted) return;
      setState(() => loading = true);
      try {
        final addrs = await getAddresses(uaPools: defaultPools, account: widget.account, c: c);
        if (!mounted) return;
        setState(() {
          account = a.account;
          addresses = addrs;
          availablePools = pools;
          uaPools = defaultPools;
        });
      } finally {
        if (mounted) setState(() => loading = false);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    if (account == null) return blank(context);
    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();

    final addresses = this.addresses!;
    // Unknown (loading or offline) counts as not active.
    final ironwoodActive = ref.watch(ironwoodActiveProvider).value ?? false;
    final shieldedName = ironwoodActive ? "Ironwood" : "Orchard / Ironwood";

    return Scaffold(
      appBar: AppBar(
        title: Text("Receive Funds"),
        actions: [
          IconButton(
            tooltip: "View All Addresses",
            onPressed: onViewAddresses,
            icon: Icon(Icons.visibility),
          ),
          IconButton(
            tooltip:
                "Find other transparent addresses. If you restored from a wallet that has address rotation (such as Ledger, Exodus, etc), Tap, then Reset and Sync",
            onPressed: onSweep,
            icon: Icon(Icons.search),
          ),
          IconButton(
            tooltip:
                "Generate a new set of addresses (transparent/sapling and ${ironwoodActive ? "ironwood" : "orchard"}). Previous addresses can still receive funds",
            onPressed: onGenerateAddress,
            icon: Icon(Icons.skip_next),
          ),
        ],
      ),
      body: SingleChildScrollView(
        child: Padding(
          padding: EdgeInsets.symmetric(horizontal: 8),
          child: Column(
            children: [
              if (addresses.saddr != null || addresses.oaddr != null)
                ironwoodActive
                    ? PoolSelect(
                        enabled: loading ? 0 : ironwoodSegments(availablePools, either: true),
                        value: ironwoodSegments(uaPools),
                        visible: 15 & ~Pool.orchard.bit,
                        onChanged: (v) => onChangedUAPools(orchardReceiverBits(v)),
                      )
                    : PoolSelect(
                        enabled: loading ? 0 : availablePools,
                        value: uaPools,
                        onChanged: onChangedUAPools,
                      ),
              if (addresses.ua != null) ...[
                Gap(8),
                ListTile(
                  title: Text("Unified Address"),
                  subtitle: CopyableText(addresses.ua!),
                  trailing: IconButton(
                    tooltip: "Show address as a QR Code",
                    icon: Icon(Icons.qr_code),
                    onPressed: () => onShowQR("Unified Address", addresses.ua!),
                  ),
                ),
              ],
              if (addresses.oaddr != null)
                ListTile(
                  title: Text("$shieldedName Address"),
                  subtitle: CopyableText(addresses.oaddr!),
                  trailing: IconButton(
                    icon: Icon(Icons.qr_code),
                    onPressed: () => onShowQR(ironwoodActive ? "Ironwood" : "Orchard/Ironwood", addresses.oaddr!),
                  ),
                ),
              if (addresses.saddr != null)
                ListTile(
                  title: Text("Sapling Address"),
                  subtitle: CopyableText(addresses.saddr!),
                  trailing: IconButton(
                    icon: Icon(Icons.qr_code),
                    onPressed: () => onShowQR("Sapling", addresses.saddr!),
                  ),
                ),
              if (addresses.taddr != null)
                ListTile(
                  title: Text("Transparent Address"),
                  subtitle: CopyableText(addresses.taddr!),
                  trailing: IconButton(
                    icon: Icon(Icons.qr_code),
                    onPressed: () => onShowQR("Transparent", addresses.taddr!),
                  ),
                ),
              if (addresses.pq != null) ...[
                ListTile(
                  title: Text("Post-Quantum Address"),
                  subtitle: CopyableText(addresses.pq!),
                  trailing: IconButton(
                    tooltip: "Show address as a QR Code",
                    icon: Icon(Icons.qr_code),
                    onPressed: () => onShowQR("Post-Quantum", addresses.pq!),
                  ),
                ),
                // The last sync found that the server refuses post-quantum
                // addresses: it skipped them, so payments to this one stay
                // unseen until a reset on a server that sees them.
                if (serverSeesPostQuantum(c: c) == false)
                  Padding(
                    padding: EdgeInsets.symmetric(horizontal: 16),
                    child: Text(
                      postQuantumUnseenMessage,
                      style: TextStyle(color: Theme.of(context).colorScheme.error),
                    ),
                  ),
              ],
            ],
          ),
        ),
      ),
    );
  }

  /// Fetches the address for a selection and applies selection and address
  /// together once it lands. One fetch at a time (#1483).
  Future<void> loadAddresses(int pools) async {
    if (loading) return;
    setState(() => loading = true);
    try {
      final addrs = await getAddresses(uaPools: pools, account: widget.account, c: c);
      if (!mounted) return;
      setState(() {
        uaPools = pools;
        addresses = addrs;
      });
    } finally {
      if (mounted) setState(() => loading = false);
    }
  }

  void onChangedUAPools(int pools) async {
    await loadAddresses(pools);
  }

  void onGenerateAddress() async {
    if (loading) return;
    try {
      final confirmed = await confirmDialog(context,
          title: "New Addresses", message: "Do you want to generate a new set of addresses? Previous addresses can still receive funds");
      if (!confirmed) return;
      if (!mounted) return;
      final dialog = showLoadingDialog(context, "Please wait for the address generation\nCheck your Ledger");
      setState(() => loading = true);
      try {
        await generateNextDindex(account: widget.account, c: c);
        addresses = await getAddresses(uaPools: uaPools, account: widget.account, c: c);
      } finally {
        if (mounted) setState(() => loading = false);
      }
      dialog.dismiss();
      setState(() {});
    } on AnyhowException catch (e) {
      await showException(context, e.message);
    }
  }

  void onShowQR(String title, String text) {
    GoRouter.of(context).push("/qr", extra: {"title": title, "text": text});
  }

  void onViewAddresses() async {
    final account = widget.account;
    final availablePools = await getAccountPools(account: account, c: c);
    final poolFilter = availablePools; // default: all available
    final txCounts = await fetchAddressTxCount(aggregate: false, poolFilter: poolFilter, account: account, c: c);
    if (!mounted) return;
    await GoRouter.of(context).push(accountRoute("/addresses", widget.account), extra: {
      'txCounts': txCounts,
      'availablePools': availablePools,
      'c': c,
    });
  }

  void onSweep() async {
    await showTransparentScan(ref, context, widget.account);
  }
}

/// The UA pools the Receive page starts with: the shielded ones. Orchard
/// and Ironwood share one receiver, which getAddresses selects with the
/// Orchard bit; once Ironwood is active an Ironwood-only account has it too.
int defaultUAPools(int accountPools, {required bool ironwoodActive}) {
  final shared = ironwoodActive ? Pool.orchard.bit | Pool.ironwood.bit : Pool.orchard.bit;
  return (accountPools & Pool.sapling.bit) | (accountPools & shared != 0 ? Pool.orchard.bit : 0);
}

/// [pools] with the shared Orchard/Ironwood receiver on the Ironwood bit,
/// for the selector once Ironwood is active (Orchard can no longer receive).
/// With [either], an Ironwood bit already set also counts, as it does for
/// the pools an account supports.
int ironwoodSegments(int pools, {bool either = false}) {
  final shared = either ? Pool.orchard.bit | Pool.ironwood.bit : Pool.orchard.bit;
  final rest = pools & (Pool.transparent.bit | Pool.sapling.bit);
  return rest | (pools & shared != 0 ? Pool.ironwood.bit : 0);
}

/// The inverse of [ironwoodSegments]: the selector's Ironwood segment back on
/// the Orchard bit that getAddresses reads.
int orchardReceiverBits(int segments) {
  final rest = segments & (Pool.transparent.bit | Pool.sapling.bit);
  return rest | (segments & Pool.ironwood.bit != 0 ? Pool.orchard.bit : 0);
}

class AddressesPage extends ConsumerStatefulWidget {
  final List<TAddressTxCount> txCounts;
  final int availablePools;
  final Coin c;

  final int account;
  const AddressesPage({super.key, required this.txCounts, required this.availablePools, required this.c, required this.account});

  @override
  ConsumerState<AddressesPage> createState() => _AddressesPageState();
}

class _AddressesPageState extends ConsumerState<AddressesPage> {
  int _usageFilter = 0; // 0=all, 1=used, 2=unused
  int _scopeFilter = 0; // 0=all, 1=external, 2=change
  bool _aggregate = false;
  late Set<int> _selectedPools;
  late List<TAddressTxCount> _txCounts;
  /// A row fetch is in flight: the pool and UA selectors refuse input until
  /// it lands, so the rows shown always match the controls (#1483).
  bool _loading = false;

  static const _poolBits = {0: 1, 1: 2, 2: 4};

  @override
  void initState() {
    super.initState();
    _txCounts = widget.txCounts;
    _selectedPools = {};
    if (widget.availablePools & 1 != 0) _selectedPools.add(0);
    if (widget.availablePools & 2 != 0) _selectedPools.add(1);
    if (widget.availablePools & 4 != 0) _selectedPools.add(2);
  }

  bool _showFilters = true;

  Future<void> _refetch() async {
    if (_loading) return;
    setState(() => _loading = true);
    try {
      final mask = _selectedPools.fold(0, (acc, p) => acc | _poolBits[p]!);
      final txCounts = await fetchAddressTxCount(aggregate: _aggregate, poolFilter: mask, account: widget.account, c: widget.c);
      if (mounted) setState(() => _txCounts = txCounts);
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  void _onPoolsChanged(int v) {
    if (_loading) return;
    final newPools = <int>{};
    if (v & 1 != 0) newPools.add(0);
    if (v & 2 != 0) newPools.add(1);
    if (v & 4 != 0) newPools.add(2);
    if (newPools.isEmpty) return;
    setState(() => _selectedPools = newPools);
    _refetch();
  }

  void _onToggleUA(Set<bool> s) {
    if (_loading) return;
    setState(() => _aggregate = s.first);
    _refetch();
  }

  static const _poolIcons = {0: Icons.visibility, 1: Icons.eco, 2: Icons.park};

  Widget _poolIcon(int pool, double size) {
    final icon = _poolIcons[pool] ?? Icons.help_outline;
    final color = switch (pool) { 0 => Colors.red, 1 => Colors.orange, 2 => Colors.green, _ => Colors.grey };
    return Icon(icon, size: size, color: color);
  }

  ButtonStyle get _segmentedStyle => SegmentedButton.styleFrom(
        backgroundColor: Colors.grey[200],
        foregroundColor: Colors.red,
        selectedForegroundColor: Colors.white,
        selectedBackgroundColor: Colors.green,
      );

  List<TAddressTxCount> _filtered() => _txCounts.where((tx) {
        switch (_scopeFilter) {
          case 1:
            // A post-quantum address (scope 2) receives like an external one.
            if (tx.scope != 0 && tx.scope != 2) return false;
          case 2:
            if (tx.scope != 1) return false;
        }
        switch (_usageFilter) {
          case 1:
            return tx.txCount > 0;
          case 2:
            return tx.txCount == 0;
          default:
            return true;
        }
      }).toList();

  @override
  Widget build(BuildContext context) {
    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();

    final filtered = _filtered();

    return Scaffold(
      appBar: AppBar(title: Text("Addresses")),
      body: Column(
        children: [
          Container(
            padding: EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            color: Theme.of(context).colorScheme.secondaryContainer.withValues(alpha: 0.3),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Center(
                        child: PoolSelect(
                          enabled: _loading ? 0 : widget.availablePools,
                          value: _selectedPools.fold(0, (acc, p) => acc | _poolBits[p]!),
                          onChanged: _onPoolsChanged,
                        ),
                      ),
                    ),
                    IconButton(
                      visualDensity: VisualDensity.compact,
                      tooltip: _showFilters ? "Hide filters" : "Show filters",
                      icon: Icon(_showFilters ? Icons.expand_less : Icons.expand_more),
                      onPressed: () => setState(() => _showFilters = !_showFilters),
                    ),
                  ],
                ),
                if (_showFilters) ...[
                  SizedBox(height: 6),
                  _FilterRow(
                    label: "UA",
                    child: SegmentedButton<bool>(
                      style: _segmentedStyle,
                      showSelectedIcon: false,
                      segments: const [
                        ButtonSegment(value: false, label: Text("Off")),
                        ButtonSegment(value: true, label: Text("On")),
                      ],
                      selected: {_aggregate},
                      onSelectionChanged: _selectedPools.length > 1 && !_loading ? _onToggleUA : null,
                    ),
                  ),
                  SizedBox(height: 6),
                  _FilterRow(
                    label: "Show",
                    child: SegmentedButton<int>(
                      style: _segmentedStyle,
                      showSelectedIcon: false,
                      segments: const [
                        ButtonSegment(value: 0, label: Text("All")),
                        ButtonSegment(value: 1, label: Text("Used")),
                        ButtonSegment(value: 2, label: Text("Unused")),
                      ],
                      selected: {_usageFilter},
                      onSelectionChanged: (s) => setState(() => _usageFilter = s.first),
                    ),
                  ),
                  SizedBox(height: 6),
                  _FilterRow(
                    label: "Scope",
                    child: SegmentedButton<int>(
                      style: _segmentedStyle,
                      showSelectedIcon: false,
                      segments: const [
                        ButtonSegment(value: 0, label: Text("All")),
                        ButtonSegment(value: 1, label: Text("External")),
                        ButtonSegment(value: 2, label: Text("Change")),
                      ],
                      selected: {_scopeFilter},
                      onSelectionChanged: (s) => setState(() => _scopeFilter = s.first),
                    ),
                  ),
                ],
              ],
            ),
          ),
          Expanded(
            child: ListView.builder(
              itemCount: filtered.length,
              itemBuilder: (context, index) {
                final tx = filtered[index];
                final lastUsed = tx.time > 0 ? timeToString(tx.time) : "Never";
                final trimmed = tx.address.length > 20 ? '${tx.address.substring(0, 10)}...${tx.address.substring(tx.address.length - 8)}' : tx.address;
                return ListTile(
                  key: ValueKey(tx.address),
                  leading: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: _aggregate
                        ? [Icon(tx.scope == 1 ? Icons.sync : Icons.call_made, size: 20, color: Colors.grey[600])]
                        : [
                            _poolIcon(tx.pool, 20),
                            SizedBox(width: 4),
                            Icon(tx.scope == 1 ? Icons.sync : Icons.arrow_outward, size: 20),
                          ],
                  ),
                  title: Text(trimmed, style: TextStyle(fontFamily: "monospace")),
                  subtitle: Text(
                    "${tx.scope == 2 ? "PQ · " : _aggregate ? "Unified · " : ""}Idx ${tx.dindex} · ${tx.txCount} txs${tx.time > 0 ? " · $lastUsed" : ""}",
                    style: TextStyle(fontSize: 13),
                  ),
                  trailing: Text(zatToString(tx.amount)),
                  onTap: () => copyToClipboard(tx.address),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}

class _FilterRow extends StatelessWidget {
  final String label;
  final Widget child;
  const _FilterRow({required this.label, required this.child});

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        SizedBox(width: 44, child: Text(label, style: TextStyle(fontWeight: FontWeight.w500, fontSize: 12))),
        Expanded(child: Center(child: child)),
      ],
    );
  }
}
