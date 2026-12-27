import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:go_router/go_router.dart';

import 'package:zkool/src/rust/details.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/attention_banner.dart';
import 'package:zkool/widgets/error_display.dart';

/// Why a transaction has no details, to follow a colon.
String missingReasonText(MissingReason reason) => switch (reason) {
      MissingReason_NotFetchedYet() => "not fetched yet",
      MissingReason_Failed(:final error) => compactAnyhowError(error),
      MissingReason_PublicOnly() || MissingReason_RecipientPublicOnly() => "only available with a public request",
    };

/// What a transaction lacks: a transparent payment looked up privately
/// lacks only its recipient.
String missingWhat(MissingReason reason) =>
    reason is MissingReason_RecipientPublicOnly ? "recipient" : "memo, recipient, fee";

/// What one transaction's page and its row in the list say.
String missingDetailsNoticeText(MissingReason reason) => "Details not fetched (${missingWhat(reason)}): ${missingReasonText(reason)}";

String _transactions(int n) => n == 1 ? "1 transaction" : "$n transactions";

/// The folded banner's line.
String missingDetailsSummary(int count) => "${_transactions(count)} without details";

/// What the open banner says of [reasons]: how many transactions have no details,
/// counted by reason. Failures that differ are counted together; each
/// transaction shows its own. What they lack is said once when they all lack
/// the same, and of each reason otherwise.
String missingDetailsText(Iterable<MissingReason> reasons) {
  final errors = reasons.whereType<MissingReason_Failed>().map(missingReasonText).toSet();
  final whats = reasons.map(missingWhat).toSet();
  final counts = <String, int>{};
  for (final reason in reasons) {
    var text = reason is MissingReason_Failed && errors.length > 1
        ? "failed, for different reasons: see each transaction"
        : missingReasonText(reason);
    if (whats.length > 1 && reason is MissingReason_RecipientPublicOnly) text = "$text (recipient only)";
    counts.update(text, (n) => n + 1, ifAbsent: () => 1);
  }
  final what = whats.length == 1 ? whats.single : "memo, recipient, fee";
  final head = "${missingDetailsSummary(reasons.length)} ($what)";
  if (counts.length == 1) return "$head: ${counts.keys.single}";
  return [head, for (final MapEntry(key: text, value: n) in counts.entries) "$n: $text"].join("\n");
}

/// Ask the wallet's server for what is missing, of the transaction [idTx] or
/// of all [count], once the user agreed to what the server learns. With
/// [skipPrivate], all are those a private lookup can't give.
Future<void> fetchDetailsPublicly(
  BuildContext context,
  WidgetRef ref, {
  required int account,
  required int count,
  int? idTx,
  bool skipPrivate = false,
}) async {
  // Outlives the page: the fetch goes on when it is left.
  final fetch = ref.read(detailsFetchProvider(account).notifier);
  final server = ref.read(appSettingsProvider).requireValue.lwd;
  final learns = count == 1
      ? "It will see the transaction's id and can tell that it is yours."
      : "It will see their ids and can tell that they belong to the same wallet.";
  final confirmed = await confirmDialog(
    context,
    title: "Fetch publicly",
    message: "Ask $server for the details of ${_transactions(count)}? $learns",
    btnOkText: "Fetch",
  );
  if (!confirmed || !context.mounted) return;
  await _report(context, count, fetch.publicly(idTx: idTx, skipPrivate: skipPrivate));
}

/// Look up privately what is missing, of the transaction [idTx] or of all
/// [count] that can be. The server learns nothing, so nothing is asked.
Future<void> fetchDetailsPrivately(
  BuildContext context,
  WidgetRef ref, {
  required int account,
  required int count,
  int? idTx,
}) =>
    _report(context, count, ref.read(detailsFetchProvider(account).notifier).privately(idTx: idTx));

/// Tell how the [fetch] of [count] transactions ended.
Future<void> _report(BuildContext context, int count, Future<int> fetch) async {
  try {
    final n = await fetch;
    showSnackbar(n < count ? "Fetched the details of $n of $count transactions" : "Fetched the details of ${_transactions(n)}");
  } on AnyhowException catch (e) {
    if (context.mounted) {
      await showException(context, e.message);
    } else {
      showSnackbar("Details not fetched: ${compactAnyhowError(e.message)}");
    }
  }
}

/// Warns on the account page that transactions have no details, whatever the
/// cause and the setting. Shows nothing when they all have them. One line
/// until it is tapped: it is pinned above the transactions and would take
/// their room; the reasons and the actions are in the open one.
class MissingDetailsBanner extends ConsumerStatefulWidget {
  final int account;

  /// The transactions the page lists: one that was deleted or rewound since
  /// the last pass is not counted.
  final Iterable<int> listed;

  const MissingDetailsBanner({required this.account, required this.listed, super.key});

  @override
  ConsumerState<MissingDetailsBanner> createState() => _MissingDetailsBannerState();
}

class _MissingDetailsBannerState extends ConsumerState<MissingDetailsBanner> {
  bool _expanded = false;

  void _toggle() => setState(() => _expanded = !_expanded);

  @override
  Widget build(BuildContext context) {
    final account = widget.account;
    final missing = ref.watch(missingDetailsProvider(account)).value ?? const {};
    final listed = widget.listed.map((id) => missing[id]).nonNulls.toList();
    final reasons = listed.map((m) => m.reason).toList();
    if (reasons.isEmpty) return const SizedBox.shrink();
    if (!_expanded) return AttentionBanner(missingDetailsSummary(reasons.length), onToggle: _toggle);
    final settings = ref.watch(appSettingsProvider).value;
    final offline = settings?.offline ?? true;
    // Left to the user, each way gets what it is for. Otherwise the passes
    // make the private lookups, and the user is left the public request.
    final manual = settings?.manualDetails ?? false;
    final private = manual ? listed.where((m) => m.private).length : 0;
    final public = listed.length - private;
    void fetchPublicly() => fetchDetailsPublicly(context, ref, account: account, count: public, skipPrivate: manual);
    void fetchPrivately() => fetchDetailsPrivately(context, ref, account: account, count: private);
    return AttentionBanner(
      missingDetailsText(reasons),
      expanded: true,
      onToggle: _toggle,
      secondary: "Change setting",
      onSecondary: () => GoRouter.of(context).push("/settings?show=details"),
      alternative: !offline && private > 0 && public > 0 ? "Fetch all publicly" : null,
      onAlternative: fetchPublicly,
      action: offline ? null : (private > 0 ? "Fetch all privately" : "Fetch all publicly"),
      actionBelow: true,
      busy: ref.watch(detailsFetchProvider(account)),
      onPressed: private > 0 ? fetchPrivately : fetchPublicly,
    );
  }
}

/// The same for one transaction, on its page.
class MissingDetailsNotice extends ConsumerWidget {
  final int account;
  final int idTx;

  const MissingDetailsNotice({required this.account, required this.idTx, super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final missing = ref.watch(missingDetailsProvider(account)).value?[idTx];
    if (missing == null) return const SizedBox.shrink();
    final settings = ref.watch(appSettingsProvider).value;
    final private = missing.private && (settings?.manualDetails ?? false);
    return AttentionBanner(
      missingDetailsNoticeText(missing.reason),
      action: settings?.offline ?? true ? null : (private ? "Fetch privately" : "Fetch publicly"),
      actionBelow: true,
      busy: ref.watch(detailsFetchProvider(account)),
      onPressed: () => private
          ? fetchDetailsPrivately(context, ref, account: account, count: 1, idTx: idTx)
          : fetchDetailsPublicly(context, ref, account: account, count: 1, idTx: idTx),
    );
  }
}

/// Marks a transaction of the list that has no details, with the reason in
/// its tooltip. Nothing when it has them.
class MissingDetailsMarker extends ConsumerWidget {
  final int account;
  final int idTx;

  const MissingDetailsMarker({required this.account, required this.idTx, super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final reason = ref.watch(missingDetailsProvider(account)).value?[idTx]?.reason;
    if (reason == null) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(left: 4),
      child: Tooltip(
        message: missingDetailsNoticeText(reason),
        child: Icon(Icons.warning_amber, size: 16, color: Theme.of(context).colorScheme.onErrorContainer),
      ),
    );
  }
}
