import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:data_table_2/data_table_2.dart';
import 'package:zkool/src/rust/api/network.dart';
import 'package:gap/gap.dart';
import 'package:zkool/store.dart';

import '../main.dart';

class LWDSelectPage extends ConsumerStatefulWidget {
  const LWDSelectPage({super.key});

  @override
  ConsumerState<LWDSelectPage> createState() => _LWDSelectPageState();
}

/// Default mixnet-native lightwalletd endpoint (nym-rpc service).
const defaultNymUrl =
    "nym://BbTPrU1gNTsPiieXdC58xkp5QFSHhUUM98BP1Rm2adf9.GKiGLNQB116YszFwbuweeL2GsrfpHpuUzq6JuqFQ8EEE@ZXSDhRTKU5HgMpH8ma78FftvLiKyZ6jWL1e2U7GD7gQ";

class _LWDSelectPageState extends ConsumerState<LWDSelectPage> {
  int _sortColumnIndex = 3; // Uptime
  bool _sortAscending = false; // descending
  bool? _onlineFilter = true; // null = all, true = online, false = offline

  List<LWDInfo>? _servers;
  bool _loading = true;
  String? _error;

  /// Tapping a server only returns the choice; the settings page applies it
  /// to its draft and saves when the user leaves. Nothing is written here.
  void _onSelectServer(LWDInfo server) {
    Navigator.of(context).pop(ServerChoice.forServer(server));
  }

  /// The Nym endpoint is on Mainnet. The public list doesn't have it, so its
  /// row is there whatever becomes of the list.
  bool get _hasNym => ref.watch(appSettingsProvider).value?.net == "mainnet";

  @override
  void initState() {
    super.initState();
    _loadServers();
  }

  Future<void> _loadServers() async {
    try {
      final coin = coinContext.coin;
      final servers = await queryLwdList(c: coin);
      if (!mounted) return;
      setState(() {
        _servers = servers;
        _loading = false;
        _error = null;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _error = e.toString();
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;

    return Scaffold(
      appBar: AppBar(
        title: const Text("Select Lightwalletd Server"),
      ),
      body: _serverList(context, tt),
    );
  }

  Widget _serverList(BuildContext context, TextTheme tt) {
    final servers = _servers ?? const <LWDInfo>[];
    final message = _error != null
        ? "Failed to load server list: $_error"
        : !_loading && servers.isEmpty
            ? "No servers available"
            : null;
    if (!_hasNym && (_loading || message != null)) {
      return Center(
        child: _loading
            ? const CircularProgressIndicator()
            : Padding(
                padding: const EdgeInsets.all(16),
                child: Text(message!, style: tt.bodyLarge, textAlign: TextAlign.center),
              ),
      );
    }

    // Its state is not known: it is not among the offline ones.
    final showNym = _hasNym && _onlineFilter != false;

    // Filter
    final filtered = servers.where((s) {
      if (_onlineFilter == null) return true;
      final isOnline = s.status == "online";
      return _onlineFilter! ? isOnline : !isOnline;
    }).toList();

    // Sort
    filtered.sort((a, b) {
      int cmp;
      switch (_sortColumnIndex) {
        case 0:
          cmp = a.url.compareTo(b.url);
        case 1:
          cmp = a.ping.compareTo(b.ping);
        case 2:
          cmp = a.height.compareTo(b.height);
        case 3:
          cmp = a.uptime.compareTo(b.uptime);
        default:
          cmp = 0;
      }
      return _sortAscending ? cmp : -cmp;
    });

    return Column(
      children: [
        if (_loading) const LinearProgressIndicator(),
        if (message != null) Padding(padding: const EdgeInsets.all(16), child: Text(message, textAlign: TextAlign.center)),
        // Online/offline filter
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          child: Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: 8,
            runSpacing: 4,
            children: [
              SegmentedButton<bool?>(
                segments: const [
                  ButtonSegment<bool?>(
                    value: null,
                    label: Text("All"),
                  ),
                  ButtonSegment<bool?>(
                    value: true,
                    label: Text("Online"),
                    icon: Icon(Icons.circle, color: Colors.green, size: 12),
                  ),
                  ButtonSegment<bool?>(
                    value: false,
                    label: Text("Offline"),
                    icon: Icon(Icons.circle, color: Colors.red, size: 12),
                  ),
                ],
                selected: {_onlineFilter},
                onSelectionChanged: (selected) {
                  _applyFilter(selected.first);
                },
                style: const ButtonStyle(
                  visualDensity: VisualDensity.compact,
                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                ),
              ),
              Text("${filtered.length + (showNym ? 1 : 0)} servers", style: tt.bodySmall),
            ],
          ),
        ),
        // Paginated DataTable
        Expanded(
          child: PaginatedDataTable2(
            key: ValueKey(_onlineFilter),
            sortColumnIndex: _sortColumnIndex,
            sortAscending: _sortAscending,
            headingRowColor: WidgetStateProperty.all(
              Theme.of(context).colorScheme.surfaceContainerHighest,
            ),
            columnSpacing: 12,
            horizontalMargin: 12,
            minWidth: 600,
            fixedLeftColumns: 1,
            rowsPerPage: 10,
            availableRowsPerPage: const [10, 20, 50],
            onRowsPerPageChanged: (_) {},
            columns: [
              DataColumn2(
                label: const Text("Server"),
                onSort: (i, asc) => _onSort(i, asc),
                size: ColumnSize.L,
              ),
              DataColumn2(
                label: const Text("Ping (ms)"),
                numeric: true,
                onSort: (i, asc) => _onSort(i, asc),
                size: ColumnSize.S,
              ),
              DataColumn2(
                label: const Text("Height"),
                numeric: true,
                onSort: (i, asc) => _onSort(i, asc),
                size: ColumnSize.S,
              ),
              DataColumn2(
                label: const Text("Uptime"),
                numeric: true,
                onSort: (i, asc) => _onSort(i, asc),
                size: ColumnSize.S,
              ),
            ],
            source: _LwdDataSource(filtered, context, _onSelectServer, nymUrl: showNym ? defaultNymUrl : null),
          ),
        ),
      ],
    );
  }

  void _applyFilter(bool? filter) {
    logger.i("_applyFilter $filter");
    setState(() => _onlineFilter = filter);
  }

  void _onSort(int columnIndex, bool ascending) {
    setState(() {
      _sortColumnIndex = columnIndex;
      _sortAscending = ascending;
    });
  }
}

class _LwdDataSource extends DataTableSource {
  final List<LWDInfo> servers;
  final BuildContext context;
  final void Function(LWDInfo) onSelect;

  /// The Nym endpoint, the first row; null without one.
  final String? nymUrl;

  _LwdDataSource(this.servers, this.context, this.onSelect, {this.nymUrl});

  DataRow _nymRow(String url) {
    final t = Theme.of(context);
    return DataRow2(
      cells: [
        DataCell(
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => Navigator.of(context).pop(ServerChoice.nym(url)),
            child: Row(
              children: [
                const Icon(Icons.shuffle, size: 16, color: Colors.teal),
                const Gap(8),
                Expanded(
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(url, overflow: TextOverflow.ellipsis),
                      Text(
                        "Nym, experimental",
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: t.textTheme.bodySmall?.copyWith(color: t.colorScheme.error),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
        // The public list has no figures for it.
        for (var i = 0; i < 3; i++) const DataCell(Text("-")),
      ],
    );
  }

  @override
  DataRow? getRow(int index) {
    if (nymUrl != null) {
      if (index == 0) return _nymRow(nymUrl!);
      index--;
    }
    if (index >= servers.length) return null;
    final server = servers[index];
    final isOnline = server.status == "online";
    final tt = Theme.of(context).textTheme;
    return DataRow2(
      cells: [
        DataCell(
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => onSelect(server),
            child: Row(
              children: [
                Icon(
                  Icons.circle,
                  size: 16,
                  color: isOnline ? Colors.green : Colors.red.shade300,
                ),
                if (server.isTor) ...[
                  const Gap(4),
                  const Icon(Icons.shield, size: 14, color: Colors.purple),
                ],
                const Gap(8),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(server.url, overflow: TextOverflow.ellipsis),
                      if (isOnline && server.version.isNotEmpty) Text(server.version, style: tt.bodySmall),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
        DataCell(Text("${server.ping}")),
        DataCell(Text(server.height > 0 ? "${server.height}" : "-")),
        DataCell(Text("${server.uptime}%")),
      ],
    );
  }

  @override
  bool get isRowCountApproximate => false;

  @override
  int get rowCount => servers.length + (nymUrl == null ? 0 : 1);

  @override
  int get selectedRowCount => 0;
}
