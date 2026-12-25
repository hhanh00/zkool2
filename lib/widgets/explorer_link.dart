import 'package:flutter/material.dart';
import 'package:gap/gap.dart';
import 'package:url_launcher/url_launcher.dart';
import 'package:zkool/src/rust/api/db.dart';
import 'package:zkool/src/rust/api/network.dart';
import 'package:zkool/store.dart';

/// Wallet property set once the user does not want to be asked again.
const _explorerAccepted = "explorer_direct_accepted";

/// What the wallet connects through, or null when it connects directly.
String? relayName(AppSettings settings) => isValidNymUrl(url: settings.lwd)
    ? "Nym"
    : switch (settings.transport) {
        1 => "Tor",
        2 => "Nym",
        3 => "the proxy",
        _ => null,
      };

/// Opens a block explorer [url] in the browser. The browser has its own
/// connection, so when the wallet uses Tor, Nym or a proxy the user is asked
/// first (#1801).
Future<void> openExplorerLink(BuildContext context, String url, AppSettings settings) async {
  final c = coinContext.coin;
  final relay = relayName(settings);
  if (relay != null && await getProp(key: _explorerAccepted, c: c) != "true") {
    if (!context.mounted) return;
    var remember = false;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => StatefulBuilder(
        builder: (context, setState) => AlertDialog(
          title: const Text("Open the block explorer?"),
          scrollable: true,
          content: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text("The link opens in your browser, which does not go through $relay as the wallet does. "
                  "The explorer can see your IP address and the transaction you are looking at."),
              const Gap(8),
              CheckboxListTile(
                contentPadding: EdgeInsets.zero,
                controlAffinity: ListTileControlAffinity.leading,
                title: const Text("Don't ask again"),
                value: remember,
                onChanged: (v) => setState(() => remember = v ?? false),
              ),
            ],
          ),
          actions: [
            TextButton(onPressed: () => Navigator.of(context).pop(false), child: const Text("Cancel")),
            FilledButton(onPressed: () => Navigator.of(context).pop(true), child: const Text("Open")),
          ],
        ),
      ),
    );
    if (confirmed != true) return;
    if (remember) await putProp(key: _explorerAccepted, value: "true", c: c);
  }
  await launchUrl(Uri.parse(url));
}
