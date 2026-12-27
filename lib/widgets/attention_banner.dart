import 'package:flutter/material.dart';
import 'package:gap/gap.dart';

/// A warning card for what needs the user's attention on an account, a
/// transaction or a setting, with the action that settles it.
class AttentionBanner extends StatelessWidget {
  final String text;

  /// The button's label; null for a warning without one.
  final String? action;
  final VoidCallback? onPressed;

  /// Another way to settle it, beside the first; for a banner with
  /// [actionBelow]. It waits while either runs.
  final String? alternative;
  final VoidCallback? onAlternative;

  /// A lesser action beside it, for a banner with [actionBelow].
  final String? secondary;
  final VoidCallback? onSecondary;

  /// For a banner that folds: whether it is open, and what a tap on it does.
  /// The caller gives the text and the actions each state shows.
  final bool expanded;
  final VoidCallback? onToggle;

  /// The action is running: the button waits for it.
  final bool busy;

  /// Puts the button under the text, for a text too long to share a line.
  final bool actionBelow;

  const AttentionBanner(
    this.text, {
    this.action,
    this.onPressed,
    this.alternative,
    this.onAlternative,
    this.secondary,
    this.onSecondary,
    this.expanded = false,
    this.onToggle,
    this.busy = false,
    this.actionBelow = false,
    super.key,
  });

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final color = t.colorScheme.onErrorContainer;
    final message = Text(text, style: t.textTheme.bodyMedium?.copyWith(color: color));
    final button = action == null
        ? null
        : FilledButton(
            onPressed: busy ? null : onPressed,
            child: busy ? const SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2)) : Text(action!),
          );
    final line = Row(
      // Level with the first line of a text that has several.
      crossAxisAlignment: actionBelow ? CrossAxisAlignment.start : CrossAxisAlignment.center,
      children: [
        Icon(Icons.warning_amber, color: color),
        const Gap(12),
        Expanded(child: message),
        if (!actionBelow && button != null) ...[const Gap(12), button],
        if (onToggle != null) ...[const Gap(12), Icon(expanded ? Icons.expand_less : Icons.expand_more, color: color)],
      ],
    );
    Widget content = Padding(
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
      child: actionBelow && (button != null || alternative != null || secondary != null)
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                line,
                const Gap(8),
                Wrap(
                  alignment: WrapAlignment.end,
                  spacing: 8,
                  children: [
                    if (secondary != null)
                      TextButton(
                        onPressed: onSecondary,
                        style: TextButton.styleFrom(foregroundColor: color),
                        child: Text(secondary!),
                      ),
                    if (alternative != null) FilledButton.tonal(onPressed: busy ? null : onAlternative, child: Text(alternative!)),
                    if (button != null) button,
                  ],
                ),
              ],
            )
          : line,
    );
    if (onToggle != null) {
      content = Tooltip(
        message: expanded ? "Hide the details" : "Show the details",
        child: InkWell(onTap: onToggle, child: content),
      );
    }
    return Card(
      color: t.colorScheme.errorContainer,
      margin: const EdgeInsets.fromLTRB(0, 8, 0, 8),
      clipBehavior: Clip.antiAlias,
      child: content,
    );
  }
}
