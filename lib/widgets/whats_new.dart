import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_markdown_plus/flutter_markdown_plus.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:url_launcher/url_launcher.dart';

import 'package:zkool/main.dart';
import 'package:zkool/store.dart';

/// What changed in a release, as the app shows it when the wallet opens
/// after an update (#1773).
class WhatsNew {
  /// The release the summary is for, such as "6.41". "Do not show again"
  /// hides this release's summary, not the next one's.
  final String release;

  /// Markdown.
  final String body;

  const WhatsNew({required this.release, required this.body});

  /// The asset's text: a `release:` line between `---` lines, then the body.
  /// Null without the release.
  static WhatsNew? parse(String text) {
    final match = RegExp(r'^---\s*\n(.*?)\n---\s*\n', dotAll: true).firstMatch(text);
    if (match == null) return null;
    final release = RegExp(r'^release:\s*(\S+)\s*$', multiLine: true).firstMatch(match.group(1)!)?.group(1);
    if (release == null) return null;
    return WhatsNew(release: release, body: text.substring(match.end).trim());
  }
}

const whatsNewAsset = "assets/whats_new.md";

/// The preference that holds the release whose summary was dismissed with
/// "Do not show again". In the app's preferences, not in the wallet, so
/// that opening another wallet does not bring it back.
const whatsNewDismissedPref = "whats_new_dismissed";

/// Offered once per launch: opening another wallet does not show it again.
bool _offered = false;

@visibleForTesting
void resetWhatsNewOffer() => _offered = false;

/// The summary to show now that the wallet is open: none when it was
/// offered already in this launch, when the wallet has no account yet, or
/// when it was dismissed for good.
Future<WhatsNew?> whatsNewToOffer({required bool hasAccounts, AssetBundle? bundle}) async {
  if (_offered || !hasAccounts) return null;
  _offered = true;
  // Never in the way of opening the wallet.
  try {
    final news = WhatsNew.parse(await (bundle ?? rootBundle).loadString(whatsNewAsset));
    if (news == null) {
      logger.e("$whatsNewAsset has no release");
      return null;
    }
    final dismissed = await SharedPreferencesAsync().getString(whatsNewDismissedPref);
    return dismissed == news.release ? null : news;
  } catch (e) {
    logger.e("What's new not shown: $e");
    return null;
  }
}

/// Shows the summary [WhatsNewOffer] holds, once, on the page that calls
/// it: the first page the user sees after opening the wallet. Call it when
/// the page is unlocked, so that the PIN comes first.
void showPendingWhatsNew(BuildContext context, WidgetRef ref) {
  final news = ref.watch(whatsNewOfferProvider);
  if (news == null) return;
  WidgetsBinding.instance.addPostFrameCallback((_) {
    // Taken by the first page to get here, and only once.
    if (!context.mounted || ref.read(whatsNewOfferProvider) != news) return;
    ref.read(whatsNewOfferProvider.notifier).set(null);
    showWhatsNew(context, news);
  });
}

Future<void> showWhatsNew(BuildContext context, WhatsNew news) async {
  final hide = await showDialog<bool>(
    context: context,
    builder: (context) => _WhatsNewDialog(news),
  );
  if (hide ?? false) {
    await SharedPreferencesAsync().setString(whatsNewDismissedPref, news.release);
  }
}

class _WhatsNewDialog extends StatefulWidget {
  final WhatsNew news;
  const _WhatsNewDialog(this.news);

  @override
  State<_WhatsNewDialog> createState() => _WhatsNewDialogState();
}

class _WhatsNewDialogState extends State<_WhatsNewDialog> {
  bool _hide = false;

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Text("What's new in ${widget.news.release}"),
      content: SizedBox(
        width: double.maxFinite,
        child: SingleChildScrollView(
          child: MarkdownBody(
            data: widget.news.body,
            onTapLink: (text, href, title) {
              if (href != null) launchUrl(Uri.parse(href), mode: LaunchMode.externalApplication);
            },
          ),
        ),
      ),
      actions: [
        Row(
          children: [
            Expanded(
              child: CheckboxListTile(
                value: _hide,
                onChanged: (v) => setState(() => _hide = v ?? false),
                title: const Text("Do not show again"),
                controlAffinity: ListTileControlAffinity.leading,
                contentPadding: EdgeInsets.zero,
                dense: true,
              ),
            ),
            TextButton(
              onPressed: () => Navigator.of(context).pop(_hide),
              child: const Text("Close"),
            ),
          ],
        ),
      ],
    );
  }
}
