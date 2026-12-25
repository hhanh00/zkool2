import 'package:awesome_dialog/awesome_dialog.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:gap/gap.dart';
import 'package:zkool/utils.dart';

/// A widget that displays an error with a button that copies it
class ErrorDisplay extends StatelessWidget {
  final Object error;
  final String? customMessage;

  const ErrorDisplay({
    super.key,
    required this.error,
    this.customMessage,
  });

  String get _errorMessage => errorDisplayText(customMessage ?? error);

  void _copyToClipboard(BuildContext context) {
    Clipboard.setData(ClipboardData(text: 'Error: $_errorMessage'));
    ScaffoldMessenger.of(context).showSnackBar(
      const SnackBar(
        content: Text('Error details copied to clipboard'),
        duration: Duration(seconds: 2),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final textTheme = theme.textTheme;

    return Container(
      margin: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(16),
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            colorScheme.errorContainer.withAlpha(51),
            colorScheme.errorContainer.withAlpha(26),
          ],
          stops: const [0.0, 0.6],
        ),
        border: Border.all(
          color: colorScheme.error.withAlpha(51),
          width: 1,
        ),
        boxShadow: [
          BoxShadow(
            color: colorScheme.error.withAlpha(20),
            blurRadius: 12,
            offset: const Offset(0, 6),
          ),
        ],
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          // Header section
          Container(
            padding: const EdgeInsets.all(16),
            decoration: BoxDecoration(
              color: colorScheme.error.withAlpha(13),
              borderRadius: const BorderRadius.only(
                topLeft: Radius.circular(16),
                topRight: Radius.circular(16),
              ),
            ),
            child: Row(
              children: [
                Icon(
                  Icons.error_outline,
                  color: colorScheme.error,
                  size: 28,
                ),
                const Gap(12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        'Error',
                        style: textTheme.titleMedium?.copyWith(
                          color: colorScheme.error,
                          fontWeight: FontWeight.bold,
                        ),
                      ),
                      const Gap(4),
                      SelectableText(
                        _errorMessage,
                        style: textTheme.bodyMedium?.copyWith(
                          color: colorScheme.onErrorContainer,
                        ),
                        textAlign: TextAlign.center,
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),

          // Action buttons
          Container(
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(
              color: colorScheme.error.withAlpha(13),
              borderRadius: const BorderRadius.only(
                bottomLeft: Radius.circular(16),
                bottomRight: Radius.circular(16),
              ),
            ),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                TextButton.icon(
                  onPressed: () => _copyToClipboard(context),
                  icon: const Icon(Icons.copy, size: 18),
                  label: const Text('Copy'),
                  style: TextButton.styleFrom(
                    foregroundColor: colorScheme.error,
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

/// A dialog wrapper for displaying errors using AwesomeDialog
class ErrorDialog extends StatelessWidget {
  final Object error;
  final String? customMessage;

  const ErrorDialog({
    super.key,
    required this.error,
    this.customMessage,
  });

  @override
  Widget build(BuildContext context) {
    return Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 600, maxHeight: 600),
        child: ErrorDisplay(
          error: error,
          customMessage: customMessage,
        ),
      ),
    );
  }

  /// Show the error dialog using AwesomeDialog.
  ///
  /// The message is the compact form of [customMessage] (or of [error]: an
  /// anyhow error's context chain, see [errorDisplayText]), with a Copy
  /// button for the full error text.
  static Future<void> show(
    BuildContext context, {
    required Object error,
    String? customMessage,
  }) {
    final rawMessage = customMessage ?? errorRawText(error);

    return AwesomeDialog(
      context: context,
      dialogType: DialogType.error,
      animType: AnimType.rightSlide,
      body: _ErrorDialogBody(rawMessage: rawMessage),
      btnOkOnPress: () {},
      autoDismiss: true,
    ).show();
  }
}

/// The body of [ErrorDialog]: the compact message and a Copy button. The
/// body is capped at 60% of the screen height and scrolls inside that cap, so
/// the dialog's Ok button (laid out below the body by AwesomeDialog) is
/// always visible (#1368).
class _ErrorDialogBody extends StatelessWidget {
  final String rawMessage;

  const _ErrorDialogBody({required this.rawMessage});

  /// What Copy puts on the clipboard: the raw, uncompacted message, so a bug
  /// report keeps every line of the error's cause chain.
  void _copy(BuildContext context) {
    Clipboard.setData(ClipboardData(text: rawMessage));
    ScaffoldMessenger.of(context).showSnackBar(
      const SnackBar(
        content: Text('Error details copied to clipboard'),
        duration: Duration(seconds: 2),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final textTheme = theme.textTheme;
    final maxHeight = MediaQuery.sizeOf(context).height * 0.6;

    return ConstrainedBox(
      constraints: BoxConstraints(maxHeight: maxHeight),
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: SelectableText(
                compactAnyhowError(rawMessage),
                style: textTheme.bodyMedium?.copyWith(
                  color: colorScheme.onSurface,
                ),
                textAlign: TextAlign.center,
              ),
            ),
            const Gap(8),
            TextButton.icon(
              onPressed: () => _copy(context),
              icon: const Icon(Icons.copy, size: 16),
              label: const Text('Copy'),
              style: TextButton.styleFrom(
                foregroundColor: colorScheme.error,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// A card-style widget for inline error display
class ErrorCard extends StatelessWidget {
  final Object error;
  final String? customMessage;
  final VoidCallback? onRetry;
  final String retryText;

  const ErrorCard({
    super.key,
    required this.error,
    this.customMessage,
    this.onRetry,
    this.retryText = 'Retry',
  });

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;

    return Container(
      margin: const EdgeInsets.all(16),
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: colorScheme.errorContainer.withAlpha(51),
        borderRadius: BorderRadius.circular(12),
        border: Border.all(
          color: colorScheme.error.withAlpha(77),
          width: 1,
        ),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              Icon(
                Icons.error_outline,
                color: colorScheme.error,
              ),
              const Gap(12),
              Expanded(
                child: SelectableText(
                  errorDisplayText(customMessage ?? error),
                  style: theme.textTheme.bodyMedium?.copyWith(
                    color: colorScheme.onErrorContainer,
                  ),
                ),
              ),
            ],
          ),
          if (onRetry != null) ...[
            const Gap(12),
            Align(
              alignment: Alignment.centerRight,
              child: ElevatedButton(
                onPressed: onRetry,
                child: Text(retryText),
              ),
            ),
          ],
        ],
      ),
    );
  }
}

/// Show an exception in a dialog using ErrorDialog
Future<void> showException(
  BuildContext context,
  String message,
) {
  return ErrorDialog.show(
    context,
    error: Exception(message),
    customMessage: message,
  );
}
