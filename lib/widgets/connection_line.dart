import 'dart:math';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:gap/gap.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/store.dart';

/// One half of the line: what it shows, and what it means.
typedef ConnectionFact = ({IconData icon, String label, String explanation});

/// Said wherever Nym is chosen or explained.
const nymWarning = "Nym support is experimental. Syncs can stop early.";

/// How the wallet reaches its server.
ConnectionFact connectionFact(AppSettings settings) {
  if (settings.offline) {
    return (
      icon: Icons.cloud_off,
      label: "Offline",
      explanation: "The wallet is in offline mode and makes no connections.",
    );
  }
  final error = serverTransportError(lwd: settings.lwd, transport: settings.transport);
  if (error != null) {
    return (
      icon: Icons.link_off,
      label: "Not connected",
      explanation: "$error. Change the server or the connection type in Settings.",
    );
  }
  return switch (settings.transport) {
    0 => (
        icon: Icons.link,
        label: "Direct",
        explanation: "Connects straight to the server. It can see your IP address.",
      ),
    1 => (
        icon: Icons.layers,
        label: "Tor",
        explanation: "Connects through Tor. The server can't see your IP address.",
      ),
    nymTransport => (
        icon: Icons.shuffle,
        label: "Nym",
        explanation: "Connects through the Nym mixnet. The server can't see your IP address. $nymWarning",
      ),
    3 => (
        icon: Icons.alt_route,
        label: "Proxy",
        explanation: "Connects through your proxy. The server sees the proxy's address, and the proxy sees yours.",
      ),
    final other => throw StateError("unknown transport $other"),
  };
}

/// How the wallet looks its transactions up; null when the setting has no
/// effect: offline, with a server the wallet can't reach, or on a network
/// without a private details server.
ConnectionFact? lookupFact(AppSettings settings) {
  if (settings.offline || settings.net != "mainnet") return null;
  if (serverTransportError(lwd: settings.lwd, transport: settings.transport) != null) return null;
  return switch (settings.privateDetails.mode) {
    PirMode.always => (
        icon: Icons.visibility_off,
        label: "Private lookups",
        explanation: "Looks up your transactions and transparent addresses without revealing which ones are yours.",
      ),
    PirMode.whenPossible => (
        icon: Icons.tonality,
        label: "Private lookups when possible",
        explanation: "Looks up your transactions and transparent addresses privately when it can. "
            "The server is asked for the others by id, so it can tell those are yours.",
      ),
    PirMode.off => (
        icon: Icons.visibility,
        label: "Public lookups",
        explanation: "Asks the server for your transactions and transparent addresses, so it can tell which ones are yours.",
      ),
  };
}

/// What the line shows, in order.
List<ConnectionFact> connectionFacts(AppSettings settings) {
  final lookup = lookupFact(settings);
  return [connectionFact(settings), if (lookup != null) lookup];
}

/// The server's address, a long one (`nym://`) without its middle.
String shortServer(String url) => url.length <= 48 ? url : "${url.substring(0, 20)}…${url.substring(url.length - 8)}";

/// Puts the line that says how the wallet connects under every page (#1803).
/// It sits above the navigator, so dialogs do not cover it. The line uses the
/// gap the system keeps clear at the bottom of the screen, where there is one.
class ConnectionFrame extends ConsumerStatefulWidget {
  /// The app's navigator, a descendant of this widget: the dialog opens there.
  final GlobalKey<NavigatorState> navigatorKey;
  final Widget child;
  const ConnectionFrame({super.key, required this.navigatorKey, required this.child});

  static const lineHeight = 16.0;

  /// The part of a gesture bar's gap that has to stay clear: the bar and the
  /// space under it.
  static const _gestureBar = 16.0;

  /// A gap higher than this holds buttons, not a gesture bar.
  static const _maxGestureGap = 40.0;

  /// The height kept under the pages when the system keeps `gap` clear.
  static double reservedHeight(double gap) =>
      gap > _maxGestureGap ? gap + lineHeight : max(gap, lineHeight + min(gap, _gestureBar));

  @override
  ConsumerState<ConnectionFrame> createState() => _ConnectionFrameState();
}

class _ConnectionFrameState extends ConsumerState<ConnectionFrame> {
  bool _dialogOpen = false;

  @override
  Widget build(BuildContext context) {
    final applied = ref.watch(connectionInUseProvider);
    // The lock is read only once a wallet is open: read before the settings
    // are loaded, it would show a guarded page for a frame (#1534).
    final settings = applied == null || (ref.watch(lifecycleProvider).value ?? false) ? null : applied;

    final media = MediaQuery.of(context);
    final gap = media.viewPadding.bottom;
    final reserved = settings == null ? gap : ConnectionFrame.reservedHeight(gap);
    // The same tree with and without the line, or the pages would lose their
    // state when it comes and goes.
    return Material(
      color: Theme.of(context).colorScheme.surface,
      child: Stack(
        children: [
          Positioned.fill(
            key: const ValueKey("pages"),
            bottom: reserved,
            child: MediaQuery(
              // The keyboard covers the line first, then the pages.
              data: media.copyWith(
                padding: media.padding.copyWith(bottom: 0),
                viewPadding: media.viewPadding.copyWith(bottom: 0),
                viewInsets: media.viewInsets.copyWith(bottom: max(0, media.viewInsets.bottom - reserved)),
              ),
              child: widget.child,
            ),
          ),
          // After the pages: a route hides what is painted before it from
          // screen readers.
          if (settings != null) Positioned(left: 0, right: 0, bottom: 0, height: reserved, child: _line(context, settings)),
        ],
      ),
    );
  }

  Widget _line(BuildContext context, AppSettings settings) {
    final facts = connectionFacts(settings);
    final t = Theme.of(context);
    final color = t.colorScheme.onSurfaceVariant;
    return Semantics(
      container: true,
      button: true,
      label: "Connection: ${facts.map((f) => f.label).join(", ")}",
      excludeSemantics: true,
      onTap: () => _explain(settings),
      child: InkWell(
        key: const ValueKey("connection_line"),
        // Not a stop of the keyboard: Tab goes through the page.
        canRequestFocus: false,
        onTap: () => _explain(settings),
        child: Align(
          alignment: Alignment.topCenter,
          child: SizedBox(
            height: ConnectionFrame.lineHeight,
            // The height is fixed: larger text shrinks to fit, and the dialog
            // shows it at its size.
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 8),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    for (final (i, fact) in facts.indexed) ...[
                      if (i > 0) Text("  ·  ", style: TextStyle(fontSize: 11, height: 1, color: color)),
                      Icon(fact.icon, size: 12, color: color),
                      const Gap(4),
                      Text(fact.label, style: TextStyle(fontSize: 11, height: 1, color: color)),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Future<void> _explain(AppSettings settings) async {
    final context = widget.navigatorKey.currentContext;
    // The line stays above the dialog, where it can be tapped again.
    if (context == null || _dialogOpen) return;
    _dialogOpen = true;
    try {
      await showDialog<void>(context: context, builder: (_) => ConnectionDialog(settings));
    } finally {
      _dialogOpen = false;
    }
  }
}

/// What the line means. It has no way to the settings: the line is also there
/// in the middle of a payment or a vote.
class ConnectionDialog extends StatelessWidget {
  final AppSettings settings;
  const ConnectionDialog(this.settings, {super.key});

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return AlertDialog(
      title: const Text("Connection"),
      scrollable: true,
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(shortServer(settings.lwd), style: tt.bodySmall),
          for (final fact in connectionFacts(settings)) ...[
            const Gap(16),
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Icon(fact.icon, size: 20),
                const Gap(12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [Text(fact.label, style: tt.titleSmall), Text(fact.explanation)],
                  ),
                ),
              ],
            ),
          ],
        ],
      ),
      actions: [TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text("Close"))],
    );
  }
}
