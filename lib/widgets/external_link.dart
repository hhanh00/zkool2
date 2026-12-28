import 'package:flutter/material.dart';
import 'package:gap/gap.dart';
import 'package:url_launcher/url_launcher.dart';
import 'package:zkool/src/rust/api/db.dart';
import 'package:zkool/store.dart';

/// A link the wallet shows, opened in the browser. Each kind is accepted on
/// its own: agreeing to the explorer says nothing about an address that the
/// sender of a memo chose.
enum ExternalLink {
  explorer("explorer_direct_accepted", "Open the block explorer?"),
  memo("memo_link_direct_accepted", "Open the link of this memo?"),
  frostNotice("frost_notice_direct_accepted", "Open the Zcash Foundation's website?");

  /// Wallet property set once the user does not want to be asked again.
  final String acceptedKey;
  final String title;

  const ExternalLink(this.acceptedKey, this.title);
}

/// What the wallet connects through, or null when it connects directly.
String? relayName(AppSettings settings) => switch (settings.transport) {
      1 => "Tor",
      nymTransport => "Nym",
      3 => "proxy",
      _ => null,
    };

/// Opens [url] in the browser. The browser has its own
/// connection, so when the wallet uses Tor, Nym or a proxy the user is asked
/// first (#1801).
Future<void> openExternalLink(BuildContext context, ExternalLink kind, String url, AppSettings settings) async {
  final c = coinContext.coin;
  final relay = relayName(settings);
  if (relay != null && await getProp(key: kind.acceptedKey, c: c) != "true") {
    if (!context.mounted) return;
    var remember = false;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => StatefulBuilder(
        builder: (context, setState) => AlertDialog(
          title: Text(kind.title),
          scrollable: true,
          content: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text("The link opens in your browser, not over the wallet's $relay connection. "
                  "${switch (kind) {
                ExternalLink.explorer => "The explorer will see your browser's IP address and the transaction you are looking at.",
                ExternalLink.memo => "The site will see your browser's IP address. The sender of the memo may have chosen this link to learn it.",
                ExternalLink.frostNotice => "The site will see your browser's IP address.",
              }}"),
              if (kind == ExternalLink.memo) ...[const Gap(8), Text(url)],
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
    if (remember) await putProp(key: kind.acceptedKey, value: "true", c: c);
  }
  await launchUrl(Uri.parse(url));
}
