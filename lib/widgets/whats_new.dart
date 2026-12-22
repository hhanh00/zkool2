import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_markdown_plus/flutter_markdown_plus.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:url_launcher/url_launcher.dart';

import 'package:zkool/main.dart';
import 'package:zkool/store.dart';

/// What changed in one release, as a page of the history the app ships in
/// [whatsNewFolder] (#1773).
class WhatsNewPage {
  /// The page's place in the history: pages are numbered in the order of
  /// their releases.
  final int seq;

  /// The release the page is for, such as "6.41".
  final String release;

  /// Markdown.
  final String body;

  const WhatsNewPage({required this.seq, required this.release, required this.body});

  static final _name = RegExp(r'^(\d{3})-(\d+(?:\.\d+)*)\.md$');

  /// The page in the file [name], such as `001-6.41.md`, with the text
  /// [text]. Null when the name does not have that form.
  static WhatsNewPage? parse(String name, String text) {
    final match = _name.firstMatch(name);
    if (match == null) return null;
    return WhatsNewPage(seq: int.parse(match.group(1)!), release: match.group(2)!, body: text.trim());
  }
}

/// What the wallet shows when it opens after an update: the pages of the
/// releases since the last one the user acknowledged, newest first.
class WhatsNew {
  final List<WhatsNewPage> pages;

  const WhatsNew(this.pages);

  /// The newest release shown: "Do not show again" acknowledges it and
  /// everything before.
  String get release => pages.first.release;

  /// The pages as one Markdown text: a single page as it is, several under
  /// a heading per release.
  String get markdown => pages.length == 1 ? pages.first.body : pages.map((p) => "## ${p.release}\n\n${p.body}").join("\n\n");
}

/// One file per release, named `NNN-<release>.md`: NNN numbers the pages in
/// the order of their releases. A release adds the next page; pages are
/// never rewritten.
const whatsNewFolder = "assets/whats_new/";

/// The preference that holds the newest release whose news the user
/// acknowledged with "Do not show again". In the app's preferences, not in
/// the wallet, so that opening another wallet does not bring it back.
const whatsNewDismissedPref = "whats_new_dismissed";

/// Orders dotted releases by number: 6.9 < 6.41 < 6.41.1.
int compareReleases(String a, String b) {
  List<int> parts(String r) => r.split('.').map((p) => int.tryParse(p) ?? 0).toList();
  final pa = parts(a), pb = parts(b);
  for (var i = 0; i < pa.length || i < pb.length; i++) {
    final c = (i < pa.length ? pa[i] : 0).compareTo(i < pb.length ? pb[i] : 0);
    if (c != 0) return c;
  }
  return 0;
}

/// The pages bundled with the app, newest first. A file whose name is not
/// a page's is logged and left out.
Future<List<WhatsNewPage>> loadWhatsNewPages(AssetBundle bundle) async {
  final manifest = await AssetManifest.loadFromAssetBundle(bundle);
  final pages = <WhatsNewPage>[];
  for (final path in manifest.listAssets().where((a) => a.startsWith(whatsNewFolder))) {
    final name = path.substring(whatsNewFolder.length);
    final page = WhatsNewPage.parse(name, await bundle.loadString(path));
    if (page == null) {
      logger.e("$path is not a what's new page");
      continue;
    }
    pages.add(page);
  }
  pages.sort((a, b) => b.seq.compareTo(a.seq));
  return pages;
}

/// Offered once per launch: opening another wallet does not show it again.
bool _offered = false;

@visibleForTesting
void resetWhatsNewOffer() => _offered = false;

/// The news to show now that the wallet is open: the pages of the releases
/// after the one last acknowledged. None when it was offered already in
/// this launch or when the wallet has no account.
///
/// Nothing was acknowledged yet: on a first install, which has no account,
/// the newest release counts as acknowledged and nothing shows; a wallet
/// with accounts, from an older version or after "Reset What's New", gets
/// the newest page only.
Future<WhatsNew?> whatsNewToOffer({required bool hasAccounts, AssetBundle? bundle}) async {
  if (_offered) return null;
  // Never in the way of opening the wallet.
  try {
    final pages = await loadWhatsNewPages(bundle ?? rootBundle);
    if (pages.isEmpty) {
      logger.e("No what's new page in $whatsNewFolder");
      return null;
    }
    final prefs = SharedPreferencesAsync();
    final acknowledged = await prefs.getString(whatsNewDismissedPref);
    if (!hasAccounts) {
      if (acknowledged == null) await prefs.setString(whatsNewDismissedPref, pages.first.release);
      return null;
    }
    _offered = true;
    if (acknowledged == null) return WhatsNew([pages.first]);
    final since = pages.where((p) => compareReleases(p.release, acknowledged) > 0).toList();
    return since.isEmpty ? null : WhatsNew(since);
  } catch (e) {
    logger.e("What's new not shown: $e");
    return null;
  }
}

/// Forgets what the user acknowledged, so that the newest page shows at the
/// next launch.
Future<void> resetWhatsNew() => SharedPreferencesAsync().remove(whatsNewDismissedPref);

/// Shows the news [WhatsNewOffer] holds, once, on the page that calls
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
      title: const Text("What's new"),
      content: SizedBox(
        width: double.maxFinite,
        child: SingleChildScrollView(
          child: MarkdownBody(
            data: widget.news.markdown,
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
