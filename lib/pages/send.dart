import 'dart:async';
import 'dart:typed_data';

import 'package:collection/collection.dart';
import 'package:convert/convert.dart';
import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter/material.dart';
import 'package:flutter_form_builder/flutter_form_builder.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart';
import 'package:form_builder_validators/form_builder_validators.dart';
import 'package:gap/gap.dart';
import 'package:go_router/go_router.dart';
import 'package:qr_flutter/qr_flutter.dart';

import 'package:awesome_dialog/awesome_dialog.dart';
import 'package:zkool/main.dart';
import 'package:zkool/pages/account.dart';
import 'package:zkool/router.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/key.dart';
import 'package:zkool/src/rust/api/pay.dart';
import 'package:zkool/src/rust/api/sync.dart';
import 'package:zkool/src/rust/api/zsa.dart';
import 'package:zkool/src/rust/pay.dart';
import 'package:zkool/store.dart';
import 'package:zkool/transfer.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/busy_gate.dart';
import 'package:zkool/widgets/error_display.dart';
import 'package:zkool/address_resolver.dart';
import 'package:zkool/validators.dart';
import 'package:zkool/src/rust/api/openalias.dart';
import 'package:zkool/src/rust/api/contacts.dart';
import 'package:zkool/widgets/input_amount.dart';
import 'package:zkool/widgets/pool_select.dart';
import 'package:zkool/widgets/scanner.dart';
import 'package:zkool/widgets/theme.dart';

/// The native ZEC asset base (32 zero bytes).
final zecBase = Uint8List(32);

/// ZEC is the all-zero asset base, whichever array holds it.
bool isZec(Uint8List assetBase) => assetBase.every((b) => b == 0);

/// The pool chips on the Send page. A tap fills in the account's own address
/// for that pool, so empty pools show too, except Orchard once Ironwood is
/// active: Orchard can no longer receive, and the Ironwood chip fills in the
/// same address. Orchard then shows only while it holds funds, and so do
/// the post-quantum coins.
Set<PoolType> sendChipPools(PoolBalance balance, {required bool ironwoodActive}) => {
      for (final pool in PoolType.values)
        if (switch (pool) {
          PoolType.orchard => !ironwoodActive || balance.field0[2] > BigInt.zero,
          PoolType.postQuantum => poolBalanceAt(balance, postQuantumBalance) > BigInt.zero,
          _ => true,
        })
          pool,
    };

/// The pool mask of [notes]: the pools a payment can take funds from.
int poolsWithNotes(Iterable<TxNote> notes) => notes.fold(0, (mask, n) => mask | (1 << n.pool));

class SendPage extends ConsumerStatefulWidget {
  final int account;
  const SendPage({super.key, required this.account});

  @override
  ConsumerState<SendPage> createState() => SendPageState();
}

class SendPageState extends ConsumerState<SendPage> with BusyGate<SendPage> {
  /// Bound on an OpenAlias lookup, so the page's lock always releases.
  static const openaliasTimeout = Duration(seconds: 20);

  late final c = coinContext.coin;
  final formKey = GlobalKey<FormBuilderState>();
  final amountKey = GlobalKey<InputAmountState>();
  List<Recipient> recipients = [];
  bool supportsMemo = false;
  AccountData? account;
  PoolBalance? pbalance;
  Addresses? addresses;
  int? editingIndex;

  String? address;
  String? amount;
  String? memo;
  List<ZsaHolding> zsas = [];
  Uint8List selectedAssetBase = zecBase;
  String? selectedAssetName;
  List<Account> _accountSuggestions = [];
  List<Contact> _contactSuggestions = [];
  var _recipientPaysFee = false;

  @override
  void initState() {
    super.initState();
    Future(() async {
      final c = coinContext.coin;
      final data = (await ref.read(accountProvider(widget.account).future));
      final bal = await balance(account: widget.account, c: c);
      final addrs = await getAddresses(uaPools: data.pool, account: widget.account, c: c);
      final zsaHoldings = await listZsaHoldings(account: widget.account, c: c);

      // Preload contacts for @contactname autocomplete
      try {
        await ref.read(getContactsProvider.future);
      } catch (_) {
        // Contacts failed to load — autocomplete won't show, but send still works
      }

      setState(() {
        account = data;
        pbalance = bal;
        addresses = addrs;
        zsas = zsaHoldings;
      });
    });
  }

  @override
  Widget build(BuildContext context) {
    if (account == null) return blank(context);

    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();

    final c = coinContext.coin;
    final t = Theme.of(context).textTheme;
    final cs = Theme.of(context).colorScheme;

    final balance = pbalance;
    final recipientTiles = recipients
        .mapIndexed(
          (i, r) => ListTile(
            key: ValueKey(i),
            title: Text(r.address),
            subtitle: r.assetBase.every((b) => b == 0) ? zatToText(r.amount, selectable: false) : Text("${r.amount} ${r.assetName!}"),
            trailing: IconButton(
              icon: Icon(Icons.delete),
              onPressed: () => onDelete(i),
            ),
            onTap: () => onEdit(i),
            selectedTileColor: cs.inversePrimary,
            selected: i == editingIndex,
          ),
        )
        .toList();

    supportsMemo = address != null && address!.isNotEmpty == true && validAddress(address) == null && takesMemo(address!, c: c);
    return Scaffold(
      appBar: AppBar(
        title: Text("Recipient"),
        actions: [
          IconButton(tooltip: "Load an unsigned transaction", onPressed: busy ? null : onLoad, icon: Icon(Icons.file_open)),
          IconButton(tooltip: "Clear Form Inputs", onPressed: busy ? null : onClear, icon: Icon(Icons.clear)),
          IconButton(tooltip: "Queue this recipient to create a multi send", onPressed: busy ? null : onAdd, icon: Icon(Icons.add)),
          IconButton(tooltip: "Send transaction (including queued recipients)", onPressed: busy ? null : onSend, icon: Icon(Icons.send)),
        ],
      ),
      // While an OpenAlias lookup (or Add/Send) is pending, nothing on the
      // page can write the fields its result lands in (#1422).
      body: AbsorbPointer(
        absorbing: busy,
        child: SingleChildScrollView(
          child: Padding(
            padding: EdgeInsets.symmetric(horizontal: 8),
            child: FormBuilder(
              key: formKey,
              child: Column(
                children: [
                  ...recipientTiles,
                  if (balance != null)
                    BalanceWidget(
                      balance,
                      onPoolSelected: onPoolSelected,
                      pools: sendChipPools(balance, ironwoodActive: ref.watch(ironwoodActiveProvider).value ?? false),
                    ),
                  Gap(16),
                  OverflowBar(
                    spacing: 16,
                    children: [
                      if (addresses?.taddr != null) IconButton(onPressed: onUnshield, tooltip: "Unshield All", icon: Icon(Icons.lock_open)),
                      if (addresses?.saddr != null || addresses?.oaddr != null) ...[
                        IconButton(onPressed: () => onShield(true), tooltip: "Shield One", icon: Icon(Icons.shield_outlined)),
                        IconButton(onPressed: () => onShield(false), tooltip: "Shield All", icon: Icon(Icons.shield)),
                      ],
                    ],
                  ),
                  if (account!.notes.any((n) => n.locked))
                    Container(
                      color: cs.secondaryContainer,
                      child: Text("Some notes are disabled", style: t.bodyLarge!.copyWith(color: cs.onSecondaryContainer)),
                    ),
                  Row(
                    children: [
                      Expanded(
                        child: Tooltip(
                          message: "Receiver Address (Transparent, Sapling or UA)",
                          child: Focus(
                            canRequestFocus: false,
                            onFocusChange: (v) => {
                              if (!v) onAddressEditComplete(),
                            },
                            // No initialValue bound to `address`, which onChanged
                            // keeps in step with the text: a form reset would
                            // restore it. Everything that sets the address goes
                            // through didChange.
                            child: FormBuilderTextField(
                              name: "address",
                              decoration: InputDecoration(
                                labelText: "Address",
                                suffixIcon: busyShown
                                    ? const Padding(
                                        padding: EdgeInsets.all(12),
                                        child: SizedBox(width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2)),
                                      )
                                    : null,
                              ),
                              validator: FormBuilderValidators.compose([FormBuilderValidators.required(), validAddressOrPaymentURI]),
                              onChanged: onAddressChanged,
                              textInputAction: TextInputAction.next,
                              onEditingComplete: () {
                                _tryResolveOpenalias();
                                FocusScope.of(context).nextFocus();
                              },
                            ),
                          ),
                        ),
                      ),
                      IconButton(tooltip: "Open the QR Scanner", onPressed: onScan, icon: Icon(Icons.qr_code_scanner)),
                    ],
                  ),
                  if (_accountSuggestions.isNotEmpty)
                    _suggestionDropdown(
                      cs,
                      children: _accountSuggestions
                          .map((a) => ListTile(
                                key: ValueKey(a.id),
                                dense: true,
                                leading: a.avatar(),
                                title: Text(a.name),
                                subtitle: Text('Account #${a.id}', style: t.bodySmall),
                                onTap: () => _selectSuggestion(accountAddress(a, c)),
                              ))
                          .toList(),
                    ),
                  if (_contactSuggestions.isNotEmpty)
                    _suggestionDropdown(
                      cs,
                      children: _contactSuggestions
                          .map((c) => ListTile(
                                key: ValueKey(c.id),
                                dense: true,
                                leading: Icon(Icons.person),
                                title: Text(c.name),
                                subtitle: Text(c.addresses.isNotEmpty ? c.addresses.first : 'No address', style: t.bodySmall),
                                onTap: () => _selectSuggestion(Future.value(contactAddress(c))),
                              ))
                          .toList(),
                    ),
                  FormBuilderDropdown<Uint8List>(
                    name: "asset",
                    decoration: const InputDecoration(labelText: "Currency"),
                    initialValue: zecBase,
                    items: [
                      DropdownMenuItem(value: zecBase, child: const Text("ZEC")),
                      ...zsas.map((z) => DropdownMenuItem(
                            value: z.assetBase,
                            child: Text(z.assetName.isNotEmpty ? z.assetName : hex.encode(z.assetDescHash.sublist(0, 8))),
                          )),
                    ],
                    onChanged: (v) {
                      setState(() {
                        selectedAssetBase = v ?? zecBase;
                        selectedAssetName = zsas.firstWhereOrNull((z) => z.assetBase == v)?.assetName;
                      });
                    },
                  ),
                  // No initialValue bound to `amount`: a form reset would
                  // restore the amount last typed or loaded (#1420). Everything
                  // that sets the amount goes through setAmount.
                  InputAmount(
                    key: amountKey,
                    name: "amount",
                    onChanged: (v) => setState(() => amount = v),
                    onMax: selectedAssetBase.every((b) => b == 0) ? onMax : null,
                    showFx: selectedAssetBase.every((b) => b == 0),
                    label: selectedAssetName != null ? "Amount in $selectedAssetName" : "Amount in ZEC",
                  ),
                  Visibility(
                    visible: supportsMemo,
                    maintainState: true,
                    // No initialValue bound to `memo`: a form reset would restore
                    // the text last typed, and the field keeps its state while
                    // hidden for a transparent address (#1355). Edits set it
                    // through didChange.
                    child: FormBuilderTextField(
                      name: "memo",
                      decoration: const InputDecoration(labelText: "Memo"),
                      maxLines: 8,
                      onChanged: (v) => setState(() => memo = v),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  void onLoad() async {
    final appSettings = await ref.read(appSettingsProvider.future);
    List<int>? data;
    if (appSettings.qrSettings.enabled) {
      data = await GoRouter.of(context).push<List<int>>("/scan_animated_qr");
    } else {
      data = await openFile(title: "Please select a transaction to sign");
      if (data == null) return;
    }
    try {
      final pczt = await unpackTransaction(bytes: data!);
      if (!mounted) return;
      GoRouter.of(context).go(accountRoute("/tx", widget.account), extra: pczt.copyWith(canSign: true));
    } on AnyhowException catch (e) {
      if (mounted) await showException(context, e.message);
    }
  }

  void onMax() async {
    final total = await maxSpendable(pools: 15, account: widget.account, c: c);
    final a = zatToString(total);
    amountKey.currentState!.setAmount(a);
    setState(() {
      amount = a;
      _recipientPaysFee = true;
    });
  }

  // Add and Send resolve names and aliases before they use the form, so they
  // run under the page's gate: one at a time, the page locked meanwhile.
  void onAdd() => runExclusive(_add);
  void onSend() => runExclusive(_send);

  Future<void> _add() async {
    // The form holds the edit of a queued tile: Add commits it in place
    // rather than queueing the tile a second time.
    if (editingIndex != null) {
      await finishEditing();
      return;
    }
    final recipient = await validateAndGetRecipient();
    if (recipient != null) {
      setState(() {
        recipients.add(recipient);
      });
      onClear();
    }
  }

  void onShield(bool smartTransparent) async {
    if (!smartTransparent) {
      final confirmed = await confirmDialog(
        context,
        title: 'Shield All Privacy Warning',
        message: 'Shielding all your transparent funds may result in a transaction that links multiple t-addresses.\nPrefer using "Shield One".',
      );
      if (!confirmed) return;
    }
    try {
      final pczt = await transferAllBetweenPools(
        account: widget.account,
        c: c,
        sourcePools: 1,
        destinationAddress: addresses?.oaddr ?? addresses?.saddr ?? "",
        smartTransparent: smartTransparent,
      );

      GoRouter.of(navigatorKey.currentContext!).go(accountRoute("/tx", widget.account), extra: pczt);
    } on AnyhowException catch (e) {
      if (mounted) await showException(context, e.message);
    }
  }

  void onUnshield() async {
    try {
      final pczt = await transferAllBetweenPools(
        account: widget.account,
        c: c,
        sourcePools: 14, // Sapling | Orchard | Ironwood
        destinationAddress: addresses?.taddr ?? "",
      );

      GoRouter.of(navigatorKey.currentContext!).go(accountRoute("/tx", widget.account), extra: pczt);
    } on AnyhowException catch (e) {
      if (mounted) await showException(context, e.message);
    }
  }

  void onEdit(int index) async {
    final currentEditingIndex = editingIndex;
    await finishEditing();
    if (currentEditingIndex != index) {
      editingIndex = index;
      final fields = formKey.currentState!.fields;
      final recipient = recipients[index];
      selectAsset(recipient.assetBase);
      setState(() {
        address = recipient.address;
        amount = amountText(recipient);
        memo = recipient.userMemo;
        fields["address"]!.didChange(address);
        amountKey.currentState!.setAmount(amount!);
        fields["memo"]!.didChange(memo);
      });
    }
  }

  /// The amount of [recipient] as the form shows it: ZEC with its decimals,
  /// an asset in whole units (which is how `validateAndGetRecipient` parses
  /// it back).
  String amountText(Recipient recipient) =>
      isZec(recipient.assetBase) ? zatToString(recipient.amount) : recipient.amount.toString();

  /// Selects [assetBase] in the Currency dropdown and in the fields the next
  /// recipient is built from. A queued recipient or a payment URI brings its
  /// own array, and the dropdown's values are the holdings' arrays compared
  /// by identity: the match is by content. An asset no longer among the
  /// holdings stays selected as it is, so the recipient keeps its asset
  /// (#1416); the dropdown is only moved to a value it has.
  void selectAsset(Uint8List assetBase) {
    final holding = zsas.firstWhereOrNull((z) => listEquals(z.assetBase, assetBase));
    final base = isZec(assetBase) ? zecBase : holding?.assetBase ?? assetBase;
    selectedAssetBase = base;
    selectedAssetName = holding?.assetName;
    if (isZec(base) || holding != null) {
      formKey.currentState!.fields["asset"]!.didChange(base);
    }
  }

  /// Removes the queued recipient at [index].
  ///
  /// The form is the editing surface of the tile at [editingIndex]: deleting
  /// that tile clears the form too, or Send would append the deleted
  /// recipient again from the dirty form (#1420). Deleting any other tile
  /// keeps the edit open; the index follows the edited tile when an earlier
  /// one is removed.
  void onDelete(int index) {
    final editing = editingIndex;
    setState(() {
      recipients.removeAt(index);
      if (editing == index) {
        editingIndex = null;
      } else if (editing != null && editing > index) {
        editingIndex = editing - 1;
      }
    });
    if (editing == index) onClear();
  }

  Future<void> finishEditing() async {
    if (editingIndex != null) {
      final recipient = await validateAndGetRecipient();
      if (recipient != null) recipients[editingIndex!] = recipient;
      editingIndex = null;
      onClear();
    }
  }

  Future<void> _send() async {
    await finishEditing();

    if (formKey.currentState!.isDirty) {
      final recipient = await validateAndGetRecipient();
      if (recipient != null) {
        recipients.add(recipient);
      } else
        return;
    }

    if (!mounted) return;
    onClear();
    if (recipients.isNotEmpty) await GoRouter.of(context).push(accountRoute("/send2", widget.account), extra: (recipients, _recipientPaysFee));
  }

  void onScan() async {
    final address2 = await showScanner(context, validator: validAddressOrPaymentURI);
    if (address2 != null) {
      formKey.currentState!.fields["address"]!.didChange(address2);
      setState(() => address = address2);
    }
  }

  void onAddressChanged(String? v) async {
    if (v == null || v.isEmpty) {
      _clearSuggestions();
      return;
    }
    // Show account suggestions when typing after !
    if (v.startsWith('!')) {
      final query = v.substring(1).toLowerCase();
      final accounts = await ref.read(getAccountsProvider.future);
      setState(() {
        _accountSuggestions = _filterByName(accounts, query);
        _contactSuggestions = [];
      });
    } else if (v.startsWith('@')) {
      // Show contact suggestions when typing after @
      final query = v.substring(1).toLowerCase();
      final contacts = await ref.read(getContactsProvider.future);
      setState(() {
        _contactSuggestions = _filterByName(contacts, query);
        _accountSuggestions = [];
      });
    } else {
      _clearSuggestions();
    }

    final recipients2 = parsePaymentUri(uri: v);
    if (recipients2 != null) {
      if (recipients2.length == 1) {
        final recipient = recipients2.first;
        final fields = formKey.currentState!.fields;
        WidgetsBinding.instance.addPostFrameCallback((_) {
          selectAsset(recipient.assetBase);
          setState(() {
            address = recipient.address;
            fields["address"]!.didChange(address);
            if (recipient.amount > BigInt.zero) {
              amount = amountText(recipient);
              amountKey.currentState!.setAmount(amount!);
            }
            memo = recipient.userMemo;
            fields["memo"]!.didChange(memo);
          });
        });
      } else {
        setState(() => recipients = recipients2);
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (formKey.currentState!.isDirty) onClear();
        });
      }
    }
    setState(() => address = v);
  }

  void onAddressEditComplete() {
    _tryResolveOpenalias();
    if (mounted) setState(() {});
  }

  /// Resolve #alias via OpenAlias DNS. Returns the first [Recipient]
  /// on success, or null if resolution fails (silently) or the user
  /// cancels due to an unverified DNSSEC response.
  Future<Recipient?> _resolveOpenaliasRecipient(String alias) async {
    final c = coinContext.coin;
    try {
      final result = await resolveOpenalias(alias: alias, c: c).timeout(openaliasTimeout);
      if (result.recipients.isEmpty || !mounted) return null;
      if (result.dnssecStatus != 'verified') {
        final (title, message) = switch (result.dnssecStatus) {
          'unsigned' => (
              'DNSSEC not available',
              'The domain for $alias does not support DNSSEC. '
                  'The response could not be cryptographically verified. '
                  'Proceed anyway?',
            ),
          'bogus' => (
              'DNSSEC validation failed',
              'DNSSEC validation FAILED for $alias! '
                  'The response may have been tampered with. '
                  'Proceed at your own risk?',
            ),
          _ => ('Untrusted response', 'Proceed anyway?'),
        };
        final confirmed = await confirmDialog(
          context,
          title: title,
          message: message,
        );
        if (!confirmed) return null;
      }
      return result.recipients.first;
    } on AnyhowException catch (_) {
      return null;
    } on TimeoutException catch (_) {
      return null;
    }
  }

  /// Resolves a `#alias` left in the address field when editing completes.
  ///
  /// The lookup runs under the page's gate (#1422): the page is locked while
  /// it is pending, so the result cannot land on an address typed in the
  /// meantime, and the second trigger of a blur (editing complete, then focus
  /// loss) is dropped rather than resolving, and asking about DNSSEC, twice.
  Future<void> _tryResolveOpenalias() async {
    final addr = formKey.currentState?.fields['address']?.value as String?;
    if (addr == null || !addr.startsWith('#')) return;
    await runExclusive(() async {
      final recipient = await _resolveOpenaliasRecipient(addr.substring(1));
      if (recipient == null || !mounted) return;
      final fields = formKey.currentState?.fields;
      // The scanner opens before the lock and can return under it; what it
      // scanned stays.
      if (fields == null || fields['address']?.value != addr) return;
      fields['address']!.didChange(recipient.address);
      setState(() => address = recipient.address);
      // The memo is the alias's, or none: the field was hidden while the
      // alias was typed, so what it held belongs to an earlier recipient
      // (#1533).
      memo = recipient.userMemo;
      fields['memo']!.didChange(memo);
    });
  }

  Future<Recipient?> validateAndGetRecipient() async {
    final form = formKey.currentState!;
    if (form.saveAndValidate()) {
      var address = form.fields['address']?.value as String;
      final amountValue = form.fields['amount']?.value;
      if (amountValue == null || amountValue.isEmpty) return null;
      final amount = amountValue as String;
      var memo = form.fields['memo']?.value as String?;
      final fxStr = amountKey.currentState!.fx();
      final price = (fxStr != null) ? stringToDecimal(fxStr).toDecimal().toDouble() : null;
      // A reference (`!account`, `@contact`, `#alias`) hides the memo field
      // while it is typed, so whatever the field holds belongs to an earlier
      // recipient: the memo becomes what the reference carries, which is
      // none for an account or a contact (#1533).
      void takeMemo(String? resolved) {
        memo = resolved;
        form.fields['memo']!.didChange(resolved);
      }

      // Resolve !accountname to actual address
      if (address.startsWith('!')) {
        final accounts = await ref.read(getAccountsProvider.future);
        final resolved = await resolveAccountName(address, accounts, c);
        if (resolved == null) {
          if (mounted) {
            final name = referencedName(address, '!') ?? '';
            final several = allNamed(name, accounts, (a) => a.name).length > 1;
            showException(
              context,
              several ? 'Ambiguous account name: $name. Pick it from the list.' : 'Unknown account: $name',
            );
          }
          return null;
        }
        // Warn if sending to own account
        if (addresses != null) {
          final ownAddrs = [addresses!.ua, addresses!.oaddr, addresses!.saddr, addresses!.taddr];
          if (ownAddrs.any((a) => a != null && a == resolved)) {
            final confirmed = await confirmDialog(
              context,
              title: 'Self-Send',
              message: 'You are sending to your own account. Continue?',
            );
            if (!confirmed) return null;
          }
        }
        address = resolved;
        takeMemo(null);
      }

      // Resolve @contactname to actual address
      if (address.startsWith('@')) {
        final contacts = await ref.read(getContactsProvider.future);
        final resolved = resolveContactName(address, contacts);
        if (resolved == null) {
          if (mounted) {
            showException(context, 'Unknown contact: ${address.substring(1)}');
          }
          return null;
        }
        address = resolved;
        takeMemo(null);
      }

      // Resolve #alias via OpenAlias DNS
      if (address.startsWith('#')) {
        final recipient = await _resolveOpenaliasRecipient(address.substring(1));
        if (recipient != null) {
          address = recipient.address;
          form.fields['address']!.didChange(address);
          takeMemo(recipient.userMemo);
        }
      }

      // A transparent recipient takes no memo, and the hidden memo field may
      // still hold one from an earlier recipient (#1355).
      final kept = memo;
      if (kept != null && (kept.isEmpty || !takesMemo(address, c: c))) {
        memo = null;
      }

      logger.i("Send $amount to $address");

      final isZec = selectedAssetBase.every((b) => b == 0);
      final recipient = Recipient(
        address: address,
        amount: isZec ? stringToZat(amount) : BigInt.parse(amount),
        userMemo: memo,
        price: price,
        assetBase: selectedAssetBase,
        assetName: selectedAssetName,
      );
      return recipient;
    }
    return null;
  }

  void onPoolSelected(int pool) {
    final a = addresses;
    if (a == null) return;
    switch (pool) {
      case 0:
        address = (a.taddr ?? "");
        break;
      case 1:
        address = (a.saddr ?? "");
        break;
      case 2:
        address = (a.oaddr ?? "");
        break;
      case 3:
        address = (a.oaddr ?? ""); // Ironwood uses same address as Orchard
        break;
      case postQuantumBalance:
        address = (a.pq ?? "");
        break;
      default:
        logger.w("Unknown pool selected: $pool");
    }
    final addressField = formKey.currentState!.fields["address"]!;
    addressField.didChange(address);
    setState(() {});
  }

  Widget _suggestionDropdown(ColorScheme cs, {required List<Widget> children}) {
    return Container(
      margin: EdgeInsets.only(top: 4),
      decoration: BoxDecoration(
        border: Border.all(color: cs.outline.withAlpha(77)),
        borderRadius: BorderRadius.circular(8),
      ),
      constraints: BoxConstraints(maxHeight: 200),
      child: ListView(shrinkWrap: true, children: children),
    );
  }

  /// Put the address of the suggestion the user tapped in the field: the
  /// item itself, not its name looked up again, which could find another
  /// item of the same name in a different case.
  Future<void> _selectSuggestion(Future<String?> pick) async {
    final resolved = await pick;
    if (resolved == null) return;

    formKey.currentState!.fields["address"]!.didChange(resolved);
    setState(() {
      address = resolved;
      _accountSuggestions = [];
      _contactSuggestions = [];
    });
  }

  List<T> _filterByName<T>(List<T> items, String query) {
    if (query.isEmpty) return items.toList();
    return items.where((item) => (item as dynamic).name.toString().toLowerCase().contains(query)).toList();
  }

  void _clearSuggestions() {
    setState(() {
      _accountSuggestions = [];
      _contactSuggestions = [];
    });
  }

  void onClear() {
    formKey.currentState!.reset();
    setState(() {
      address = null;
      amount = null;
      memo = null;
      // reset() also puts the dropdown back to ZEC through onChanged; the
      // fields do not depend on that.
      selectedAssetBase = zecBase;
      selectedAssetName = null;
      _accountSuggestions = [];
      _contactSuggestions = [];
    });
  }
}

class Send2Page extends ConsumerStatefulWidget {
  final List<Recipient> recipients;
  final bool recipientPaysFee;
  final int account;
  const Send2Page(this.recipients, {super.key, required this.account, this.recipientPaysFee = false});

  @override
  ConsumerState<Send2Page> createState() => Send2PageState();
}

class Send2PageState extends ConsumerState<Send2Page> {
  late final c = coinContext.coin;
  String? txId;
  late final hasTex = widget.recipients.any((r) => isTexAddress(address: r.address, c: c));
  late final hasZsa = widget.recipients.any((r) => !r.assetBase.every((b) => b == 0));
  late var recipientPaysFee = widget.recipientPaysFee;
  int? category;
  var puri = "";
  AccountData? account;
  List<Category>? categories;
  /// The pools holding at least one unspent note, ZEC or asset.
  int notePools = 0;
  final formKey = GlobalKey<FormBuilderState>();

  @override
  void initState() {
    super.initState();
    Future(() async {
      // Payment URIs (ZIP-321) do not support ZSA assets.
      final uri = hasZsa ? "" : await buildPuri(recipients: widget.recipients);
      final categoryList = await ref.read(getCategoriesProvider.future);
      final data = (await ref.read(accountProvider(widget.account).future));
      final notes = await listNotes(account: widget.account, c: c);
      if (!mounted) return;
      setState(() {
        account = data;
        puri = uri;
        categories = categoryList;
        notePools = poolsWithNotes(notes);
      });
    });
  }

  @override
  Widget build(BuildContext context) {
    if (account == null) return blank(context);

    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();

    final categoryItems = [
      DropdownMenuItem(value: null, child: Text("Unknown")),
      ...categories!.map((c) => DropdownMenuItem(value: c.id, child: Text(c.name))),
    ];

    return Scaffold(
      appBar: AppBar(
        title: Text("Extra Options"),
        actions: [
          IconButton(tooltip: "Send (Summary and Confirmation)", onPressed: onSend, icon: Icon(Icons.send)),
        ],
      ),
      body: SingleChildScrollView(
        child: Padding(
          padding: EdgeInsets.symmetric(horizontal: 8),
          child: FormBuilder(
            key: formKey,
            child: Column(
              children: [
                if (!hasTex && account!.pool & notePools != 0)
                  Tooltip(
                    message: "Pools to take funds from. Uncheck any pool you do not want to use",
                    child: InputDecorator(
                      decoration: InputDecoration(labelText: "Source Pools"),
                      child: Align(
                        alignment: Alignment.centerRight,
                        child: FormBuilderField<int>(
                          name: "source pools",
                          initialValue: account!.pool & notePools,
                          builder: (field) => PoolSelect(
                            enabled: account!.pool,
                            visible: account!.pool & notePools,
                            value: field.value!,
                            onChanged: (v) => field.didChange(v),
                          ),
                        ),
                      ),
                    ),
                  ),
                Tooltip(
                  message: "Who pays the fees. Usually, the sender pays the transaction fees. Check if you want the recipient instead",
                  child: FormBuilderSwitch(
                    name: "recipientPaysFee",
                    title: Text("Recipient Pays Fee"),
                    initialValue: widget.recipientPaysFee,
                    onChanged: (v) => setState(() => recipientPaysFee = v!),
                  ),
                ),
                Tooltip(
                  message: "Spending or Income Category (for Budgetting)",
                  child: FormBuilderDropdown(
                    name: "category",
                    decoration: InputDecoration(label: Text("Category")),
                    items: categoryItems,
                    initialValue: null,
                    onChanged: (v) => setState(() => category = v),
                  ),
                ),
                Gap(16),
                Divider(),
                Gap(8),
                if (!hasZsa)
                  InputDecorator(
                    decoration: InputDecoration(
                      label: Text("Payment URI"),
                      suffixIcon: IconButton(
                        tooltip: "Show Payment URI",
                        icon: Icon(Icons.qr_code),
                        onPressed: onUriQr,
                      ),
                    ),
                    child: CopyableText(puri),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  /// Shows a warning dialog when the wallet is not fully synced.
  /// Returns `true` if the user wants to sync first, `false` to skip,
  /// or `null` if the dialog was dismissed.
  Future<bool?> _showSyncWarning(int currentHeight, int accountHeight) async {
    final result = await AwesomeDialog(
      context: context,
      dialogType: DialogType.warning,
      animType: AnimType.rightSlide,
      title: "Sync Warning",
      body: Padding(
        padding: const EdgeInsets.symmetric(vertical: 8),
        child: Text(
          "Your wallet is ${currentHeight - accountHeight} blocks behind the chain tip.\n\n"
          "Sending before syncing may cause the transaction to fail.",
        ),
      ),
      btnOkText: "Sync Now",
      btnOkOnPress: () {},
      btnCancelText: "Skip & Send",
      btnCancelOnPress: () {},
      onDismissCallback: (type) {
        switch (type) {
          case DismissType.btnOk:
            GoRouter.of(context).pop(true); // sync
          case DismissType.btnCancel:
            GoRouter.of(context).pop(false); // skip
          default:
            GoRouter.of(context).pop(null); // dismissed
        }
      },
      dismissOnTouchOutside: false,
      autoDismiss: false,
    ).show();
    return result as bool?;
  }

  void onSend() async {
    final form = formKey.currentState!;
    if (!form.saveAndValidate()) {
      return;
    }

    // Check if wallet is synced before computing the transaction plan
    final currentHeight = ref.read(currentHeightProvider).value;
    final accountHeight = account?.account.height;
    if (currentHeight != null && accountHeight != null && accountHeight < currentHeight) {
      final syncChoice = await _showSyncWarning(currentHeight, accountHeight);
      if (syncChoice == null) return; // user dismissed the dialog
      if (syncChoice) {
        // User chose to sync — await completion, then continue
        showSnackbar("Please wait for wallet to synchronize");
        await ref.read(synchronizerProvider.notifier).syncIfNeeded(currentHeight, now: true, kind: SyncKind.manual);
        if (!mounted) return;
      }
    }

    final srcPools = hasTex ? 1 : (form.fields['source pools']?.value ?? 15);

    try {
      final options = PaymentOptions(
        srcPools: srcPools,
        recipientPaysFee: recipientPaysFee,
        smartTransparent: false,
        category: category,
      );
      final pczt = await prepare(
        recipients: widget.recipients,
        options: options,
        account: widget.account,
        c: c,
      );

      await GoRouter.of(navigatorKey.currentContext!).push(accountRoute("/tx", widget.account), extra: pczt);
    } on AnyhowException catch (e) {
      if (mounted) await showException(context, e.message);
    }
  }

  void onUriQr() async {
    await showDialog(
      context: context,
      barrierDismissible: true,
      builder: (context) {
        return AlertDialog(
          title: Text("Payment URI"),
          content: GestureDetector(
            onTap: () => copyToClipboard(puri),
            child: SizedBox(
              width: 250,
              height: 250,
              child: QrImageView(
                data: puri,
                version: QrVersions.auto,
                backgroundColor: Colors.white,
                size: 200.0,
              ),
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(context).pop(),
              child: Text("Close"),
            ),
          ],
        );
      },
    );
  }
}
