import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:intl/intl.dart';
import 'package:zkool/main.dart';
import 'package:zkool/pages/tx.dart';
import 'package:zkool/router.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/transaction.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/external_link.dart';
import 'package:zkool/widgets/missing_details.dart';
import 'package:zkool/widgets/plugin_memo_view.dart';

class TxViewPage extends ConsumerStatefulWidget {
  final int idTx;
  final int account;
  const TxViewPage(this.idTx, {super.key, required this.account});

  @override
  ConsumerState<TxViewPage> createState() => TxViewPageState();
}

class TxViewPageState extends ConsumerState<TxViewPage> with RouteAware {
  AccountData? account;
  int? idx;
  List<Category>? categoryList;
  late final c = coinContext.coin;

  // The price as typed in the Price field, once it has been edited: the
  // fiat amount follows the field rather than the saved transaction, and
  // a cleared or unparsable field leaves it without a price.
  ({double? price})? _priceEdit;

  // A memo, price or category was saved: the account page underneath shows
  // them too, and reloads once this page is popped. A save that lands after
  // the pop (a memo committed by the focus loss the pop causes) reloads it
  // then, through the container: the page may be disposed by that time.
  bool _edited = false;
  bool _popped = false;
  late ProviderContainer _container;

  // Memo inline editing state
  bool _editingMemo = false;
  late final TextEditingController _memoController = TextEditingController();
  late final FocusNode _memoFocusNode = FocusNode();

  @override
  void initState() {
    super.initState();
    _memoFocusNode.addListener(_onMemoFocusChange);
    Future(() async {
      final account = await ref.read(accountProvider(widget.account).future);
      int? idx = account.transactions.indexWhere((tx) => tx.id == widget.idTx);
      if (idx < 0) throw Error();
      final categoryList = await ref.read(getCategoriesProvider.future);
      setState(() {
        this.idx = idx;
        this.account = account;
        this.categoryList = categoryList;
      });
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _container = ProviderScope.containerOf(context, listen: false);
    final route = ModalRoute.of(context);
    if (route is PageRoute) {
      routeObserver.subscribe(this, route);
    }
  }

  @override
  void didPop() {
    super.didPop();
    _popped = true;
    if (_edited) _reloadAccount();
  }

  void _markEdited() {
    _edited = true;
    if (_popped) _reloadAccount();
  }

  void _reloadAccount() => _container.invalidate(accountProvider(widget.account));

  @override
  void dispose() {
    routeObserver.unsubscribe(this);
    _memoFocusNode.removeListener(_onMemoFocusChange);
    _memoController.dispose();
    _memoFocusNode.dispose();
    super.dispose();
  }

  void _onMemoFocusChange() {
    if (!_memoFocusNode.hasFocus && _editingMemo) {
      _commitMemoEditing();
    }
  }

  void _startMemoEditing(TxAccount txd) {
    final firstTextMemo = txd.memos.map((m) => m.memo).firstWhere((m) => m != null && m.isNotEmpty, orElse: () => null);
    _memoController.text = txd.userMemo ?? firstTextMemo ?? '';
    _memoController.selection = TextSelection.fromPosition(
      TextPosition(offset: _memoController.text.length),
    );
    _editingMemo = true;
    _memoFocusNode.requestFocus();
    setState(() {});
  }

  Future<void> _commitMemoEditing() async {
    _editingMemo = false;
    if (!mounted) return;
    final txd = ref.read(getTxDetailsProvider(widget.idTx, widget.account)).value;
    if (txd == null) return;

    final newText = _memoController.text.trim();
    // Compute the effective memo before editing
    final firstTextMemo = txd.memos.map((m) => m.memo).firstWhere((m) => m != null && m.isNotEmpty, orElse: () => null);
    final oldText = txd.userMemo ?? firstTextMemo ?? '';

    setState(() {});

    if (newText == oldText) return;

    if (newText.isEmpty) {
      await setUserMemo(txid: txd.txid, memo: null, account: widget.account, c: c);
    } else {
      await setUserMemo(txid: txd.txid, memo: newText, account: widget.account, c: c);
    }
    _markEdited();
    if (mounted) ref.invalidate(getTxDetailsProvider(widget.idTx, widget.account));
  }

  @override
  Widget build(BuildContext context) {
    if (account == null || idx == null) return blank(context);

    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();

    final tx = account!.transactions[idx!];
    final txDetailsAV = ref.watch(getTxDetailsProvider(tx.id, widget.account));

    return Scaffold(
      appBar: AppBar(
        title: Text("Transaction"),
        actions: [
          if (idx != null) IconButton(onPressed: idx! > 0 ? onPrev : null, icon: Icon(Icons.chevron_left)),
          if (idx != null) IconButton(onPressed: idx! < account!.transactions.length - 1 ? onNext : null, icon: Icon(Icons.chevron_right)),
        ],
      ),
      body: txDetailsAV.when(
        loading: () => blank(context),
        error: (error, stack) => showError(error),
        data: (txDetails) => SingleChildScrollView(
            child: Padding(
                padding: EdgeInsets.fromLTRB(8, 0, 8, 8),
                child: Column(
                  children: show(txDetails),
                ))),
      ),
    );
  }

  Future<void> onPrev() async {
    await gotoToTx(idx! - 1);
  }

  Future<void> onNext() async {
    await gotoToTx(idx! + 1);
  }

  Future<void> gotoToTx(int newIdx) async {
    setState(() {
      idx = newIdx;
      _priceEdit = null;
    });
  }

  List<Widget> show(TxAccount txd) {
    final t = Theme.of(context).textTheme;
    // ZEC totals (idAsset == null)
    final zecSpent = txd.spends.where((n) => n.idAsset == null).map((n) => n.value).fold(BigInt.zero, (a, b) => a + b);
    final zecReceived = txd.notes.where((n) => n.idAsset == null).map((n) => n.value).fold(BigInt.zero, (a, b) => a + b);

    // ZSA totals grouped by assetDisplay
    final zsaSpent = <String, BigInt>{};
    for (final n in txd.spends.where((n) => n.idAsset != null)) {
      zsaSpent.update(n.assetDisplay, (v) => v + n.value, ifAbsent: () => n.value);
    }
    final zsaReceived = <String, BigInt>{};
    for (final n in txd.notes.where((n) => n.idAsset != null)) {
      zsaReceived.update(n.assetDisplay, (v) => v + n.value, ifAbsent: () => n.value);
    }

    // Compute net per ZSA asset
    final zsaNet = <String, BigInt>{};
    for (final entry in zsaReceived.entries) {
      final spent = zsaSpent[entry.key] ?? BigInt.zero;
      zsaNet[entry.key] = entry.value - spent;
    }
    for (final entry in zsaSpent.entries) {
      if (!zsaNet.containsKey(entry.key)) {
        zsaNet[entry.key] = -entry.value;
      }
    }

    final categories = [DropdownMenuEntry(value: null, label: "Unknown"), ...categoryList!.map((c) => DropdownMenuEntry(value: c.id, label: c.name))];

    final settings = ref.watch(appSettingsProvider).value;
    final blockExplorer = settings?.blockExplorer ?? "";
    final price = _priceEdit != null ? _priceEdit!.price : txd.price;
    final currency = settings?.currency;

    return [
      MissingDetailsNotice(account: widget.account, idTx: txd.id),
      ListTile(
        title: Text("Transaction ID"),
        subtitle: CopyableText(txIdToString(txd.txid)),
        // The regtests have no explorer, and an empty template is no link.
        trailing: blockExplorer.isEmpty
            ? null
            : IconButton(onPressed: () => openBlockExplorer(txd.txid), icon: Icon(Icons.open_in_browser)),
      ),
      ListTile(
        title: Text("Block Height"),
        subtitle: CopyableText(txd.height.toString()),
      ),
      ListTile(
        title: Text("Timestamp"),
        subtitle: CopyableText(exactTimeToString(txd.time)),
      ),
      ListTile(
        title: Text("Amount Spent"),
        subtitle: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            zatToText(zecSpent, selectable: true),
            ...zsaSpent.entries.map((e) => Text("${e.value} ${e.key}")),
          ],
        ),
      ),
      ListTile(
        title: Text("Amount Received"),
        subtitle: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            zatToText(zecReceived, selectable: true),
            ...zsaReceived.entries.map((e) => Text("${e.value} ${e.key}")),
          ],
        ),
      ),
      ListTile(
        title: Text("Amount Transacted (ZEC)"),
        subtitle: zatToText(zecReceived - zecSpent, selectable: true),
      ),
      ...zsaNet.entries.map((e) => ListTile(
            title: Text("Amount Transacted (${e.key})"),
            subtitle: Text(e.value.toString()),
          )),
      if (price != null && currency != null)
        ListTile(
          title: Text("Amount Transacted (${currency.toUpperCase()})"),
          subtitle: CopyableText(formatFiat((zecReceived - zecSpent).toDouble() / 1e8 * price, currency)),
        ),
      ListTile(
        title: Text("Price"),
        subtitle: txd.price != null
            ? TextFormField(
                key: ValueKey(txd.id),
                initialValue: doubleToString(txd.price!, decimals: 3),
                onChanged: (v) => onPriceChanged(txd.id, v),
                keyboardType: TextInputType.numberWithOptions(decimal: true),
              )
            : Text("N/A"),
      ),
      ListTile(
        title: Text("Category"),
        subtitle: DropdownMenu(initialSelection: txd.category, onSelected: (v) => onChangeTxCategory(txd.id, v), dropdownMenuEntries: categories),
      ),
      ListTile(
        title: Text("Memo"),
        subtitle: _editingMemo
            ? TextField(
                controller: _memoController,
                focusNode: _memoFocusNode,
                maxLines: null,
                minLines: 2,
                textInputAction: TextInputAction.newline,
                onEditingComplete: _commitMemoEditing,
                decoration: const InputDecoration(
                  isDense: true,
                  border: OutlineInputBorder(),
                ),
              )
            : GestureDetector(
                onLongPress: () => _startMemoEditing(txd),
                child: Text(
                  txd.userMemo ?? _firstTextMemo(txd) ?? "—",
                  style: txd.userMemo != null && txd.userMemo!.isNotEmpty
                      ? TextStyle(
                          color: Colors.orange.shade700,
                          fontWeight: FontWeight.w500,
                        )
                      : null,
                ),
              ),
      ),
      Divider(),
      if (txd.spends.isNotEmpty) Text("Spent Notes", style: t.titleSmall),
      ...txd.spends.expand(
        (n) => [
          ListTile(title: Text("Pool"), subtitle: CopyableText(poolToString(n.pool))),
          ListTile(title: Text("Asset"), subtitle: CopyableText(n.assetDisplay)),
          ListTile(
            title: Text("Value"),
            subtitle: n.idAsset != null ? Text(n.value.toString()) : zatToText(n.value, selectable: true),
          ),
          Divider(),
        ],
      ),
      if (txd.notes.isNotEmpty) Text("Received Notes", style: t.titleSmall),
      ...txd.notes.expand(
        (n) => [
          ListTile(title: Text("Pool"), subtitle: CopyableText(poolToString(n.pool))),
          ListTile(title: Text("Asset"), subtitle: CopyableText(n.assetDisplay)),
          ListTile(
            title: Text("Value"),
            subtitle: n.idAsset != null ? Text(n.value.toString()) : zatToText(n.value, selectable: true),
          ),
          Divider(),
        ],
      ),
      if (txd.outputs.isNotEmpty) Text("Outputs", style: t.titleSmall),
      ...txd.outputs.expand(
        (n) => [
          ListTile(title: Text("Pool"), subtitle: CopyableText(poolToString(n.pool))),
          ListTile(
            title: Text("Address"),
            subtitle: n.contactName != null
                ? Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(n.contactName!, style: TextStyle(fontWeight: FontWeight.bold)),
                      CopyableText(n.address),
                    ],
                  )
                : CopyableText(n.address),
          ),
          ListTile(
            title: Text("Value"),
            subtitle: zatToText(n.value, selectable: true),
          ),
          Divider(),
        ],
      ),
      if (txd.memos.isNotEmpty) Text("Memos", style: t.titleSmall),
      ...txd.memos.expand(
        (m) => [
          ListTile(title: Text("Pool"), subtitle: CopyableText(poolToString(m.pool))),
          ListTile(
            title: Text("Memo"),
            subtitle: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                CopyableText(m.memo ?? "<Binary Content>"),
                PluginMemoView(m.memoBytes),
              ],
            ),
          ),
          Divider(),
        ],
      ),
    ];
  }

  void openBlockExplorer(Uint8List txid) async {
    final settings = ref.read(appSettingsProvider).requireValue;
    final blockExplorer = settings.blockExplorer;
    final url = blockExplorer.replaceAll("{net}", settings.net).replaceAll("{txid}", txIdToString(txid));
    await openExternalLink(context, ExternalLink.explorer, url, settings);
  }

  void onPriceChanged(int id, String? v) async {
    final double? price;
    try {
      price = v?.let(((v) => v.isNotEmpty ? NumberFormat().parse(v).toDouble() : null));
    } on FormatException {
      // Not a number yet: no fiat amount, and nothing to save.
      setState(() => _priceEdit = (price: null));
      return;
    }
    setState(() => _priceEdit = (price: price));
    await setTxPrice(id: id, price: price, c: c);
    _markEdited();
  }

  void onChangeTxCategory(int id, int? category) async {
    await setTxCategory(id: id, category: category, c: c);
    _markEdited();
  }

  String? _firstTextMemo(TxAccount txd) {
    for (final m in txd.memos) {
      if (m.memo != null && m.memo!.isNotEmpty) return m.memo;
    }
    return null;
  }
}
