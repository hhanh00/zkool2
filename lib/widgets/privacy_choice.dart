import 'dart:io';

import 'package:flutter/material.dart';
import 'package:gap/gap.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/db.dart';
import 'package:zkool/src/rust/api/details.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/learn_more.dart';

/// Set to "true" in a wallet whose owner answered the question. The answer
/// itself is not stored: the transport and the private details hold it.
const privacyAskedProp = "privacy_asked";

/// The two ways to connect a new wallet starts with (#1785).
enum PrivacyPreset {
  private("Private", transport: 1, privateDetails: PirMode.always),
  direct("Direct", transport: 0, privateDetails: PirMode.off);

  const PrivacyPreset(this.label, {required this.transport, required this.privateDetails});

  final String label;
  final int transport;

  /// Mainnet only: no other network has a private details server.
  final PirMode privateDetails;

  /// One line; [learnMore] has the rest.
  String explanation({required bool mainnet}) => switch (this) {
        private => mainnet
            ? "Hides your IP address and which transactions are yours. Slower."
            : "Hides your IP address. Slower.",
        direct => "Faster, but the server sees your IP address and what you ask about.",
      };

  static LearnMore learnMore({required bool mainnet}) => LearnMore(
        title: "Private or Direct",
        sections: [
          (
            title: private.label,
            points: [
              "Connects through Tor, so the server can't see your IP address.",
              if (mainnet) ...[
                "Looks up your transactions and transparent addresses without revealing which ones are yours.",
                "Some transactions stay without details until you fetch them yourself.",
                "A sync stops with an error if it can't look up your transparent addresses privately.",
              ],
              "Connecting takes longer, especially the first time.",
            ],
          ),
          (
            title: direct.label,
            points: [
              "Connects straight to the server.",
              "The server sees your IP address, and which transactions and transparent addresses you ask about.",
            ],
          ),
        ],
      );

  /// The preset the settings match exactly, or null.
  static PrivacyPreset? of(AppSettings settings) {
    for (final preset in values) {
      if (preset.applyTo(settings) == settings) return preset;
    }
    return null;
  }

  /// The settings with this preset; the addresses of the proxy and of the
  /// private details server stay, for when they are used again.
  AppSettings applyTo(AppSettings settings) => settings.copyWith(
        transport: transport,
        privateDetails: settings.net == "mainnet"
            ? PrivateDetails(mode: privateDetails, server: settings.privateDetails.server)
            : settings.privateDetails,
      );

  Future<void> save(AppSettings settings, {required Coin c}) async {
    final chosen = applyTo(settings);
    await putProp(key: "transport", value: chosen.transport.toString(), c: c);
    if (settings.net == "mainnet") await setPrivateDetails(settings: chosen.privateDetails, c: c);
  }
}

/// Whether `url` names this machine, which only a direct connection reaches.
bool isLocalServer(String url) {
  final host = Uri.tryParse(url)?.host ?? "";
  if (host.toLowerCase() == "localhost") return true;
  return InternetAddress.tryParse(host)?.isLoopback ?? false;
}

/// Settles how a wallet with no account connects, before anything does: asks
/// its owner, once. Returns whether its settings changed. A wallet on a local
/// server connects directly and is not asked, until it has another server.
Future<bool> choosePrivacy(BuildContext context, AppSettings settings, {required Coin c}) async {
  if (await getProp(key: privacyAskedProp, c: c) == "true") return false;
  if (isLocalServer(settings.lwd)) {
    if (await getProp(key: "transport", c: c) != null) return false;
    await putProp(key: "transport", value: "0", c: c);
    return true;
  }
  if (!context.mounted) return false;
  final preset = await showDialog<PrivacyPreset>(
    context: context,
    barrierDismissible: false,
    builder: (context) => PrivacyDialog(mainnet: settings.net == "mainnet"),
  );
  // Only with the page gone: asked again at the next opening.
  if (preset == null) return false;
  await preset.save(settings, c: c);
  await putProp(key: privacyAskedProp, value: "true", c: c);
  return true;
}

class PrivacyDialog extends StatefulWidget {
  final bool mainnet;
  const PrivacyDialog({super.key, required this.mainnet});

  @override
  State<PrivacyDialog> createState() => _PrivacyDialogState();
}

class _PrivacyDialogState extends State<PrivacyDialog> {
  PrivacyPreset _preset = PrivacyPreset.private;

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: false,
      child: AlertDialog(
        title: const Text("How should this wallet connect?"),
        scrollable: true,
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            RadioGroup<PrivacyPreset>(
              groupValue: _preset,
              onChanged: (preset) => setState(() => _preset = preset ?? _preset),
              child: Column(
                children: [
                  for (final preset in PrivacyPreset.values)
                    RadioListTile<PrivacyPreset>(
                      contentPadding: EdgeInsets.zero,
                      value: preset,
                      title: Text(preset == PrivacyPreset.private ? "${preset.label} (recommended)" : preset.label),
                      subtitle: Text(preset.explanation(mainnet: widget.mainnet)),
                    ),
                ],
              ),
            ),
            PrivacyPreset.learnMore(mainnet: widget.mainnet),
            const Gap(8),
            Text(
              "You can change this later in Settings, which also has Nym and proxy.",
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ],
        ),
        actions: [
          FilledButton(onPressed: () => Navigator.of(context).pop(_preset), child: const Text("Continue")),
        ],
      ),
    );
  }
}
