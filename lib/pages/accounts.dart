import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated_io.dart';
import 'package:gap/gap.dart';
import 'package:go_router/go_router.dart';

import 'package:zkool/main.dart';
import 'package:zkool/pages/account.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/error_display.dart';
import 'package:zkool/widgets/editable_list.dart';
import 'package:zkool/widgets/exchange_rate.dart';
import 'package:zkool/widgets/theme.dart';
import 'package:zkool/widgets/whats_new.dart';
import 'package:zkool/widgets/private_lookup.dart';
import 'package:zkool/router.dart';

class AccountListPage extends ConsumerStatefulWidget {
  const AccountListPage({super.key});

  @override
  ConsumerState<AccountListPage> createState() => AccountListPageState();
}

class AccountListPageState extends ConsumerState<AccountListPage> {
  var includeHidden = false;
  final listKey = GlobalKey<EditableListState<Account>>();

  void refreshHeight(bool fetchPrice) async {
    try {
      await ref.read(currentHeightProvider.notifier).fetch(force: true);
      if (fetchPrice) {
        final settings = ref.read(appSettingsProvider).requireValue;
        final currentPrice = ref.read(priceProvider.notifier);
        await currentPrice.fetch(settings.coingecko, settings.currency);
      }
    } on AnyhowException catch (e) {
      if (mounted) await showException(context, e.message);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;

    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();
    showPendingWhatsNew(context, ref);

    final pageDataAV = ref.watch(accountsPageDataProvider);

    // A reload (the accounts changed, e.g. a delete) keeps the current rows
    // until the new ones arrive, instead of blanking the page and tearing
    // down the list mid-animation (#1681).
    return pageDataAV.when(
      skipLoadingOnReload: true,
      loading: () => blank(context),
      error: (error, stack) => showError(error),
      data: (pageData) {
        final accountList =
            pageData.accounts.where((a) => !a.internal && (includeHidden || !a.hidden) && a.folder.id == (pageData.selectedFolder?.id ?? 0)).toList();

        final currentHeight = ref.watch(currentHeightProvider).value;
        final h = currentHeight != null ? currentHeight.toString() : 'N/A';

        final visibleAccounts = pageData.accounts.where((a) => !a.internal).toList();

        // The account the app is currently on: its row is tinted.
        final currentAccount = ref.watch(selectedAccountIdProvider);
        final currentColor = Theme.of(context).colorScheme.secondaryContainer.withValues(alpha: 0.5);

        return Tooltip(
          message: "List of Accounts. Tap on a row to select. Long tap then drag and drop to reorder",
          child: EditableList<Account>(
            key: listKey,
            items: accountList,
            headerBuilder: (context) => [
              ElevatedButton(
                onPressed: () => Future(() => refreshHeight(true)),
                onLongPress: () => Future(() => refreshHeight(false)),
                child: Text("Height: $h"),
              ),
              const Gap(8),
              if (pageData.price != null) ExchangeRateButton(),
              const Gap(8),
              const PrivateLookupNotice(),
            ],
            builder: (context, index, account, {selected, onSelectChanged}) {
              final isSelected = selected ?? false;
              final avatar = Opacity(
                // The selection check stays at full strength.
                opacity: account.enabled || isSelected ? 1.0 : disabledAccountOpacity,
                child: account.avatar(selected: isSelected, onTap: onSelectChanged),
              );
              final currency = pageData.settings.currency;
              final fiat = pageData.price?.let((p) {
                final f = account.balance.toDouble() * p / zatsPerZec.toDouble();
                return formatFiat(f, currency);
              });
              return Material(
                key: ValueKey(account.id),
                color: account.id == currentAccount ? currentColor : null,
                child: Column(
                  children: [
                    GestureDetector(
                      // Opaque so the WHOLE card (padding + gaps, not just the
                      // text glyphs) is tappable. With the default
                      // deferToChild behavior, taps that land on the empty
                      // space between the avatar and the text fall through and
                      // onOpen is never called.
                      behavior: HitTestBehavior.opaque,
                      child: AccountCard(
                        leading: account.id == 1 ? Tooltip(message: "Tap to select for edit/delete", child: avatar) : avatar,
                        name: account.name,
                        disabled: !account.enabled,
                        balance: zatToText(account.balance, selectable: false, style: tt.titleLarge!.copyWith(fontWeight: FontWeight.w700)),
                        fiat: fiat != null ? Text(fiat, style: tt.titleSmall!.copyWith(color: Colors.green)) : null,
                        height: SmallProgressWidget(account, style: tt.labelSmall),
                      ),
                      onTap: () => onOpen(context, account),
                    ),
                    const Divider(height: 1, indent: 72),
                  ],
                ),
              );
            },
            title: "Account List",
            createBuilder: (context) => GoRouter.of(context).push("/account/new"),
            editBuilder: (context, a) => GoRouter.of(context).push("/account/edit", extra: a),
            deleteBuilder: (context, accounts) async {
              if (ref.read(votingSubmissionGuardProvider)) {
                await showMessage(
                  context,
                  "A voting submission is in progress. Wait for it to finish "
                  "before deleting accounts.",
                );
                return;
              }
              final names = accounts.map((a) => a.name).join(", ");
              final confirmed = await confirmDialog(
                context,
                title: "Delete Account(s)",
                message: "Are you sure you want to delete: $names?",
              );
              if (confirmed) {
                for (var a in accounts) {
                  await deleteAccount(account: a.id, c: coinContext.coin);
                }
                ref.invalidate(getAccountsProvider);
                // The list is pushed over the selected account's page. That
                // page is hidden, so it does not see its account go (#1681);
                // replace the stack so the list becomes the root page, as at
                // startup with no accounts.
                final selected = ref.read(selectedAccountIdProvider);
                if (context.mounted && accounts.any((a) => a.id == selected)) {
                  GoRouter.of(context).go("/accounts");
                }
              }
            },
            isEqual: (a, b) => a.id == b.id,
            onReorder: onReorder,
            buttons: _buildAppBarActions(),
            emptyBuilder: (context) {
              if (visibleAccounts.isNotEmpty) {
                // Folder filter produced an empty list, but accounts exist.
                return Center(
                  child: Text("No accounts in this folder", style: tt.bodyLarge),
                );
              }
              return Center(
                child: Padding(
                  padding: const EdgeInsets.all(32),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(Icons.account_balance_wallet_outlined, size: 64, color: tt.bodySmall?.color),
                      const Gap(16),
                      Text("No accounts yet", style: tt.titleLarge),
                      const Gap(8),
                      Text("Tap the + button to create your first account", style: tt.bodyMedium),
                      const Gap(24),
                      ElevatedButton.icon(
                        onPressed: () => GoRouter.of(context).push("/account/new"),
                        icon: const Icon(Icons.add),
                        label: const Text("New Account"),
                      ),
                    ],
                  ),
                ),
              );
            },
          ),
        );
      },
    );
  }

  onMempool() => GoRouter.of(context).push('/mempool');

  onHide() async {
    final authenticated = await authenticate(reason: "Show/Hide Hidden Accounts");
    if (!authenticated) return;
    setState(() {
      includeHidden = !includeHidden;
    });
  }

  onFolder() async {
    await GoRouter.of(context).push("/folders");
  }

  onCategory() async {
    await GoRouter.of(context).push("/categories");
  }

  onContacts() async {
    await GoRouter.of(context).push("/contacts");
  }

  List<Widget> _buildAppBarActions() {
    return [
      IconButton(onPressed: onSettings, tooltip: "Open Settings", icon: const Icon(Icons.settings)),
      if (ref.watch(synchronizerProvider).kind != null)
        IconButton(
          onPressed: () => cancelSyncFromPage(context, ref),
          tooltip: "Cancel synchronization",
          icon: const Icon(Icons.cancel),
        )
      else
        IconButton(onPressed: onSync, tooltip: "Synchronize all enabled accounts or the accounts currently selected", icon: const Icon(Icons.sync)),
      PopupMenuButton<String>(
        onSelected: (String result) {
          switch (result) {
            case "mempool":
              onMempool();
            case "hide":
              onHide();
            case "category":
              onCategory();
            case "folder":
              onFolder();
            case "contacts":
              onContacts();
          }
        },
        itemBuilder: (BuildContext context) => <PopupMenuEntry<String>>[
          const PopupMenuItem<String>(value: "mempool", child: Text("Mempool")),
          const PopupMenuItem<String>(value: "folder", child: Text("Folders")),
          const PopupMenuItem<String>(value: "category", child: Text("Categories")),
          const PopupMenuItem<String>(value: "contacts", child: Text("Contacts")),
          PopupMenuItem<String>(value: 'hide', child: const Text("Show All")),
        ],
      ),
    ];
  }

  onSync() async {
    try {
      final listState = listKey.currentState;
      if (listState == null) return;
      // if any selection, use the selection, otherwise use the enabled flag
      List<Account> accountToSync = listState.selectedItems;
      if (accountToSync.isEmpty) {
        // no selection, use the enabled flag
        final accounts = await ref.read(getAccountsProvider.future);
        for (var a in accounts) {
          if (a.enabled) accountToSync.add(a);
        }
      }
      final synchronizer = ref.read(synchronizerProvider.notifier);
      await synchronizer.startSynchronize(accountToSync);
    } on AnyhowException catch (e) {
      if (mounted) await showException(context, e.message);
    }
  }

  void onOpen(BuildContext context, Account account) {
    // Invalidate cache to ensure fresh data
    ref.invalidate(accountProvider(account.id));
    GoRouter.of(context).go(accountRoute('/', account.id));
  }

  void onReorder(int oldIndex, int newIndex) async {
    final listState = listKey.currentState!;
    await reorderAccount(
      oldPosition: listState.items[oldIndex].position,
      newPosition: listState.items[newIndex].position,
      c: coinContext.coin,
    );
    ref.invalidate(getAccountsProvider);
  }

  void onSettings() async {
    await GoRouter.of(context).push('/settings');
  }

  void onPrice() {
    GoRouter.of(context).push('/market');
  }
}
