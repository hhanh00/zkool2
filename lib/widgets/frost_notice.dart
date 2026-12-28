import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:zkool/store.dart';
import 'package:zkool/widgets/attention_banner.dart';
import 'package:zkool/widgets/external_link.dart';

const frostNoticeUrl = "https://zfnd.org/frost-on-zcash-stop-new-deployments-and-move-funds-out-of-frost-multisigs/";

/// The Zcash Foundation's notice of December 2026 against FROST, on top of
/// every DKG and FROST signing page and on a group's account page. It warns
/// only: a group has to sign once more to move its funds out.
class FrostNotice extends ConsumerWidget {
  final String text;

  /// For the pages that create a group.
  const FrostNotice.dkg({super.key})
      : text = "Creating a FROST group is no longer recommended. The Zcash Foundation advises against new groups "
            "and asks anyone with funds in one to move them out now.";

  /// For a group's account page and the pages that sign for it.
  const FrostNotice.signing({super.key})
      : text = "FROST is no longer recommended. The Zcash Foundation asks groups to move their funds out now, "
            "to a regular Ironwood account: a future network upgrade may leave no way to spend them.";

  @override
  Widget build(BuildContext context, WidgetRef ref) => AttentionBanner(
        text,
        action: "More information",
        actionBelow: true,
        onPressed: () async {
          final settings = await ref.read(appSettingsProvider.future);
          if (!context.mounted) return;
          await openExternalLink(context, ExternalLink.frostNotice, frostNoticeUrl, settings);
        },
      );
}
