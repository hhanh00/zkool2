import 'package:flutter/material.dart';
import 'package:gap/gap.dart';

/// One part of the text behind "Learn more": several points are bullets.
typedef LearnMoreSection = ({String title, List<String> points});

/// The text button under a one line explanation: it opens the rest in a
/// bottom sheet, so a phone does not have to show it all.
class LearnMore extends StatelessWidget {
  final String title;
  final List<LearnMoreSection> sections;
  const LearnMore({super.key, required this.title, required this.sections});

  @override
  Widget build(BuildContext context) => Align(
        alignment: AlignmentDirectional.centerStart,
        child: TextButton(
          style: TextButton.styleFrom(padding: EdgeInsets.zero),
          onPressed: () => _show(context),
          child: const Text("Learn more"),
        ),
      );

  Future<void> _show(BuildContext context) => showModalBottomSheet<void>(
        context: context,
        isScrollControlled: true,
        useSafeArea: true,
        showDragHandle: true,
        builder: (context) {
          final tt = Theme.of(context).textTheme;
          return SafeArea(
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(20, 0, 20, 20),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(title, style: tt.titleLarge),
                  for (final section in sections) ...[
                    const Gap(16),
                    Text(section.title, style: tt.titleSmall),
                    for (final point in section.points) ...[
                      const Gap(4),
                      if (section.points.length == 1)
                        Text(point)
                      else
                        Row(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [const Text("•"), const Gap(8), Expanded(child: Text(point))],
                        ),
                    ],
                  ],
                  const Gap(16),
                  Align(
                    alignment: AlignmentDirectional.centerEnd,
                    child: FilledButton(onPressed: () => Navigator.of(context).pop(), child: const Text("Got it")),
                  ),
                ],
              ),
            ),
          );
        },
      );
}
