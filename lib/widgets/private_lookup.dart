import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:gap/gap.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/attention_banner.dart';

/// What the user does about a private lookup that failed (#1800).
enum PrivateLookupChoice { tryAgain, goPublic }

/// Says that the transparent addresses of [accounts] could not be looked up
/// privately, and asks what to do; null for nothing. A public lookup is
/// offered only with [canGoPublic], and holds for one sync or [scan].
Future<PrivateLookupChoice?> askPrivateLookup(
  BuildContext context, {
  required String reason,
  required List<Account> accounts,
  required bool canGoPublic,
  bool scan = false,
}) {
  final run = scan ? "scan" : "sync";
  final names = accounts.map((a) => a.name).join(", ");
  return showDialog<PrivateLookupChoice>(
    context: context,
    builder: (context) {
      void choose(PrivateLookupChoice? choice) => Navigator.of(context).pop(choice);
      return AlertDialog(
        title: const Text("Private lookup failed"),
        scrollable: true,
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text("Your transparent addresses could not be looked up privately: ${_sentence(reason)} "
                "The $run stopped, and nothing was asked publicly."),
            const Gap(16),
            Text(canGoPublic
                ? "A public lookup shows the server which transparent addresses are yours (accounts: $names). "
                    "It applies to this $run only."
                : "To be able to choose a public lookup, set Private transaction details to When possible in Settings."),
          ],
        ),
        actions: [
          TextButton(onPressed: () => choose(null), child: const Text("Cancel")),
          if (canGoPublic)
            TextButton(
              onPressed: () => choose(PrivateLookupChoice.goPublic),
              child: const Text("Look up publicly"),
            ),
          FilledButton(
            onPressed: () => choose(PrivateLookupChoice.tryAgain),
            child: const Text("Try again"),
          ),
        ],
      );
    },
  );
}

/// [reason] with one period at its end.
String _sentence(String reason) {
  final text = reason.trim();
  return text.endsWith(".") ? text : "$text.";
}

/// Tells that the last sync of [account], or of any account when null,
/// stopped because of its private lookup, with the way to resolve it.
/// Nothing when it did not.
class PrivateLookupNotice extends ConsumerWidget {
  final int? account;

  const PrivateLookupNotice({this.account, super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final failure = ref.watch(failedPrivateLookupProvider);
    if (failure == null) return const SizedBox.shrink();
    final mode = ref.watch(appSettingsProvider).value?.privateDetails.mode;
    // Turned off since: the next sync makes no private lookup.
    if (mode == PirMode.off) return const SizedBox.shrink();
    // As they are now: one may have been deleted since.
    final ids = failure.accounts.map((a) => a.id).toSet();
    final accounts = (ref.watch(getAccountsProvider).value ?? const []).where((a) => ids.contains(a.id)).toList();
    if (!accounts.any((a) => account == null || a.id == account)) return const SizedBox.shrink();
    return AttentionBanner(
      "Not synced: the private lookup failed",
      action: "Resolve",
      busy: ref.watch(synchronizerProvider.select((s) => s.kind != null)),
      onPressed: () async {
        final synchronizer = ref.read(synchronizerProvider.notifier);
        final choice = await askPrivateLookup(
          context,
          reason: failure.reason,
          accounts: accounts,
          canGoPublic: mode == PirMode.whenPossible,
        );
        if (choice == null) return;
        await synchronizer.startSynchronize(accounts, publicLookup: choice == PrivateLookupChoice.goPublic);
      },
    );
  }
}
