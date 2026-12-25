import 'dart:async';

import 'package:flutter/material.dart';
import 'package:zkool/src/rust/api/openalias.dart';
import 'package:zkool/src/rust/pay.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/error_display.dart';

/// A pending OpenAlias lookup that the user can stop waiting for. The
/// wallet ends it on its own after 20 s, or 60 s over Tor, Nym or a proxy.
class OpenaliasLookup {
  final String alias;
  final _cancelled = Completer<void>();

  OpenaliasLookup(this.alias);

  void cancel() {
    if (!_cancelled.isCompleted) _cancelled.complete();
  }

  /// The result, or null once cancelled: what comes after that is dropped.
  Future<OpenAliasResolution?> run() => Future.any([
        resolveOpenalias(alias: alias, c: coinContext.coin),
        _cancelled.future.then((_) => null),
      ]);
}

/// Runs [lookup] and returns its recipients, at least one; null when it was
/// cancelled, failed, or the user refused an answer without DNSSEC. A
/// failure is shown. Neither it nor the question opens once [active] is
/// false: the page is gone, or locked. [onDone] runs as soon as the lookup
/// itself is over.
Future<List<Recipient>?> openaliasRecipients(
  BuildContext context,
  OpenaliasLookup lookup, {
  required bool Function() active,
  VoidCallback? onDone,
}) async {
  final OpenAliasResolution? result;
  try {
    result = await lookup.run().whenComplete(() => onDone?.call());
  } catch (e) {
    if (active() && context.mounted) await showException(context, errorDisplayText(e));
    return null;
  }
  if (result == null || !active() || !context.mounted) return null;
  if (result.dnssecStatus != 'verified') {
    final confirmed = await confirmDialog(
      context,
      title: 'DNSSEC not available',
      message: 'The domain for ${lookup.alias} does not support DNSSEC. '
          'The response could not be cryptographically verified. '
          'Proceed anyway?',
    );
    if (!confirmed || !active()) return null;
  }
  return result.recipients;
}

/// Says that [alias] is being looked up, with a button to stop waiting.
class OpenaliasProgress extends StatelessWidget {
  final String alias;
  final VoidCallback onCancel;

  const OpenaliasProgress({required this.alias, required this.onCancel, super.key});

  @override
  Widget build(BuildContext context) => SafeArea(
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
          child: Row(
            children: [
              Expanded(child: Text("Looking up $alias…", overflow: TextOverflow.ellipsis)),
              TextButton(onPressed: onCancel, child: const Text("Cancel")),
            ],
          ),
        ),
      );
}
