import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart';
import 'package:gap/gap.dart';
import 'package:go_router/go_router.dart';

import 'package:zkool/main.dart' show PinLock, appKey, logger;
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/migrate.dart';
import 'package:zkool/store.dart';
import 'package:zkool/transfer.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/error_display.dart';
import 'package:zkool/router.dart';

class MigratePage extends ConsumerStatefulWidget {
  final int account;
  const MigratePage({super.key, required this.account});

  @override
  ConsumerState<MigratePage> createState() => _MigratePageState();
}

class _MigratePageState extends ConsumerState<MigratePage> with WidgetsBindingObserver {
  StreamSubscription<MigrationStatus>? _sub;
  StreamSubscription<int>? _blockHeightSubscription;
  MigrationStatus? _status;
  Timer? _countdown;
  int _countdownSecs = 0;
  bool _hasCountdown = false;
  bool _started = false;
  bool _didShowCompleteDialog = false;
  bool _handlingLeave = false;
  double _speedIndex = 1; // default: Fast (15m)

  static const _targetBlockSpacingMs = 75000;
  static const _speedLabels = ["Ultra Fast", "Fast", "Medium", "Slow"];
  static const _speedMeanMs = [
    60000,
    12 * _targetBlockSpacingMs,
    48 * _targetBlockSpacingMs,
    144 * _targetBlockSpacingMs,
  ];
  static const _speedDescriptions = [
    "~1m between steps",
    "~15m between steps",
    "~1h between steps",
    "~3h between steps",
  ];

  Stream<MigrationStatus> _runCancellableMigration({
    required BigInt meanDelayMs,
  }) {
    final migration = NoteMigration();
    final source = migration.run(
      account: widget.account,
      c: coinContext.coin,
      source: 2,
      destination: 3,
      meanDelayMs: meanDelayMs,
    );
    StreamSubscription<MigrationStatus>? sourceSubscription;
    late final StreamController<MigrationStatus> controller;

    controller = StreamController<MigrationStatus>(
      onListen: () {
        sourceSubscription = source.listen(
          (status) {
            _updateBlockHeightSubscription(migration, status);
            controller.add(status);
          },
          onError: (Object error, StackTrace stackTrace) {
            unawaited(_stopBlockHeightSubscription());
            controller.addError(error, stackTrace);
          },
          onDone: () {
            unawaited(_stopBlockHeightSubscription());
            controller.close();
          },
        );
      },
      onPause: () => sourceSubscription?.pause(),
      onResume: () => sourceSubscription?.resume(),
      onCancel: () async {
        await Future.wait([
          migration.cancel(),
          if (sourceSubscription != null) sourceSubscription!.cancel(),
          _stopBlockHeightSubscription(),
        ]);
      },
    );

    return controller.stream;
  }

  void _updateBlockHeightSubscription(
    NoteMigration migration,
    MigrationStatus status,
  ) {
    final waitingForBoundary = status.nextAction.startsWith("Waiting for anchor block");
    if (waitingForBoundary) {
      _blockHeightSubscription ??= blockHeightService.heights.listen(
        (height) => migration.updateHeight(height: height),
        onError: (Object error, StackTrace stackTrace) {
          logger.e("Block height polling failed", error: error, stackTrace: stackTrace);
        },
      );
    } else {
      unawaited(_stopBlockHeightSubscription());
    }
  }

  Future<void> _stopBlockHeightSubscription() async {
    final subscription = _blockHeightSubscription;
    _blockHeightSubscription = null;
    await subscription?.cancel();
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  /// Migration does not synchronize. It observes the checkpoint the wallet's
  /// autosync advances, and can only build the Orchard→Ironwood transaction
  /// once that checkpoint lands on a shared anchor block. With autosync off,
  /// or the wallet offline, the checkpoint never moves and the migration would
  /// wait indefinitely — so say why instead of starting.
  Future<String?> _syncPrerequisiteError() async {
    final scope = ProviderScope.containerOf(appKey.currentContext!);
    final settings = await scope.read(appSettingsProvider.future);

    if (settings.offline) {
      return "Migration needs the wallet online. It waits for automatic "
          "synchronization to reach a shared anchor block, and does not "
          "synchronize by itself.\n\nTurn off Offline mode in Settings and "
          "try again.";
    }
    if ((int.tryParse(settings.syncInterval) ?? 0) <= 0) {
      return "Migration needs automatic synchronization enabled. It waits for "
          "the wallet to sync to a shared anchor block, and does not "
          "synchronize by itself.\n\nSet a sync interval in Settings and try "
          "again.";
    }
    return null;
  }

  Future<void> _startMigration() async {
    final prerequisite = await _syncPrerequisiteError();
    if (prerequisite != null) {
      if (!mounted) return;
      setState(() => _started = false);
      await showException(context, prerequisite);
      return;
    }
    if (!mounted) return;

    try {
      await _sub?.cancel();
      final meanDelayMs = BigInt.from(_speedMeanMs[_speedIndex.round()]);
      final stream = _runCancellableMigration(meanDelayMs: meanDelayMs);
      _sub = stream.listen(
        (status) {
          if (!mounted) return;
          setState(() => _status = status);

          if (status.nextAction.startsWith('Waiting')) {
            // Parse total seconds and start countdown
            final m = RegExp(r'Waiting (\d+)s').firstMatch(status.nextAction);
            if (m != null) {
              _hasCountdown = true;
              _countdownSecs = int.parse(m.group(1)!);
              _countdown?.cancel();
              _countdown = Timer.periodic(
                const Duration(seconds: 1),
                (_) {
                  if (_countdownSecs > 0) {
                    setState(() => _countdownSecs--);
                  }
                },
              );
            } else {
              _hasCountdown = false;
              _countdown?.cancel();
              _countdown = null;
            }

            ScaffoldMessenger.of(context).showSnackBar(
              SnackBar(
                content: Text(status.nextAction),
                duration: const Duration(seconds: 4),
              ),
            );
          } else {
            _hasCountdown = false;
            _countdown?.cancel();
            _countdown = null;
          }
        },
        onError: (e) {
          if (!mounted) return;
          final message = e is AnyhowException ? e.message : e.toString();
          showException(context, message);
        },
      );
    } on AnyhowException catch (e) {
      if (!mounted) return;
      unawaited(showException(context, e.message));
    }
  }

  Future<void> _startOneShotMigration() async {
    final dust = await ref.read(currentFeePerActionProvider.future);
    if (!mounted) return;
    final confirmed = await confirmDialog(
      context,
      title: "One-Shot Migration",
      message: "This will spend every unlocked Orchard ZEC note worth at least "
          "${zatToString(dust)} ZEC in one transaction and send their total, minus the "
          "network fee, to Ironwood. Smaller notes will remain in Orchard.\n\n"
          "This bypasses the privacy-preserving migration workflow. Continue?",
    );
    if (!confirmed || !mounted) return;

    try {
      final c = coinContext.coin;
      final addresses = await getAddresses(uaPools: 4, account: widget.account, c: c);
      if (!mounted) return;
      final pczt = await transferAllBetweenPools(
        account: widget.account,
        c: c,
        sourcePools: 4,
        destinationAddress: addresses.oaddr ?? "",
        destinationPools: 8,
      );
      if (!mounted) return;

      await GoRouter.of(context).push(accountRoute("/tx", widget.account), extra: pczt);
    } on AnyhowException catch (e) {
      if (!mounted) return;
      await showException(context, e.message);
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _sub?.cancel();
    _sub = null;
    unawaited(_stopBlockHeightSubscription());
    _countdown?.cancel();
    _countdown = null;
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    // Don't restart on resume — the stream keeps running in background.
    // Restarting creates a new Rust task whose first step runs immediately.
  }

  @override
  Widget build(BuildContext context) {
    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();

    final status = _status;

    // Show success dialog once when migration completes
    if (!_didShowCompleteDialog && status?.phase == 'complete') {
      _didShowCompleteDialog = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        showDialog(
          context: context,
          builder: (_) => AlertDialog(
            title: const Text("Migration Complete"),
            content: const Text("All notes have been migrated to Ironwood."),
            actions: [
              TextButton(
                onPressed: () {
                  Navigator.of(context).pop();
                  if (context.mounted) GoRouter.of(context).pop();
                },
                child: const Text("Done"),
              ),
            ],
          ),
        );
      });
    }

    if (status == null) {
      return _withLeaveGuard(
        context,
        confirmLeave: _started,
        child: Scaffold(
          appBar: AppBar(
            leading: BackButton(
              onPressed: () => _requestLeave(
                context,
                confirmLeave: _started,
              ),
            ),
            title: const Text("Note Migration"),
          ),
          body: _started
              ? Center(
                  child: Card(
                    margin: const EdgeInsets.all(24),
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 420),
                      child: const Padding(
                        padding: EdgeInsets.all(24),
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            CircularProgressIndicator(),
                            Gap(20),
                            Text(
                              "Preparing Migration",
                              style: TextStyle(
                                fontSize: 22,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                            Gap(8),
                            Text(
                              "Syncing your wallet and scanning Orchard notes "
                              "before the first migration step. This may take "
                              "a moment.",
                              textAlign: TextAlign.center,
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                )
              : ListView(
                  padding: const EdgeInsets.all(16),
                  children: [
                    Card(
                      child: Padding(
                        padding: const EdgeInsets.all(16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text("Orchard to Ironwood Migration", style: Theme.of(context).textTheme.headlineSmall),
                            const Gap(12),
                            const Text(
                              "This process migrates your Orchard notes to Ironwood "
                              "in two phases:\n\n"
                              "1. Splitting — non-standard notes are split into "
                              "standard denominations that can be migrated "
                              "efficiently.\n\n"
                              "2. Migrating — standard-denomination notes are "
                              "moved one-by-one to Ironwood.\n\n"
                              "The migration runs automatically in the background "
                              "with random delays between steps. You can close "
                              "this page at any time and resume later.\n\n"
                              "Fees apply to each transaction.",
                            ),
                            const Gap(16),
                            // Speed selector
                            Text("Migration Speed", style: Theme.of(context).textTheme.titleMedium),
                            const Gap(8),
                            Row(
                              children: [
                                Expanded(
                                  child: Slider(
                                    value: _speedIndex,
                                    min: 0,
                                    max: 3,
                                    divisions: 3,
                                    label: _speedLabels[_speedIndex.round()],
                                    onChanged: (v) => setState(() => _speedIndex = v),
                                  ),
                                ),
                                SizedBox(
                                  width: 80,
                                  child: Text(
                                    _speedLabels[_speedIndex.round()],
                                    style: Theme.of(context).textTheme.bodyMedium?.copyWith(fontWeight: FontWeight.bold),
                                  ),
                                ),
                              ],
                            ),
                            Text(
                              _speedDescriptions[_speedIndex.round()],
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(color: Theme.of(context).colorScheme.onSurfaceVariant),
                            ),
                            const Gap(12),
                            // Privacy note
                            Card(
                              color: Theme.of(context).colorScheme.surfaceContainerHighest,
                              child: Padding(
                                padding: const EdgeInsets.all(12),
                                child: Row(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Icon(Icons.shield_outlined, size: 20, color: Theme.of(context).colorScheme.onSurfaceVariant),
                                    const Gap(8),
                                    Expanded(
                                      child: Text(
                                        "Faster migration creates transactions closer "
                                        "together, making it easier for an observer "
                                        "to correlate them as part of the same "
                                        "migration. Slower speeds spread "
                                        "transactions out over time, improving "
                                        "privacy.",
                                        style: Theme.of(context).textTheme.bodySmall?.copyWith(color: Theme.of(context).colorScheme.onSurfaceVariant),
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                            ),
                            const Gap(16),
                            Row(
                              children: [
                                Expanded(
                                  child: FilledButton.icon(
                                    onPressed: () {
                                      setState(() => _started = true);
                                      unawaited(_startMigration());
                                    },
                                    icon: const Icon(Icons.play_arrow),
                                    label: const Text("Start Migration"),
                                  ),
                                ),
                                const Gap(12),
                                Expanded(
                                  child: FilledButton.icon(
                                    style: FilledButton.styleFrom(
                                      backgroundColor: Theme.of(context).colorScheme.error,
                                      foregroundColor: Theme.of(context).colorScheme.onError,
                                    ),
                                    onPressed: _startOneShotMigration,
                                    icon: const Icon(Icons.warning_amber_rounded),
                                    label: const Text("One Shot"),
                                  ),
                                ),
                              ],
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
        ),
      );
    }

    final t = Theme.of(context);
    final tt = t.textTheme;
    final phase = status.phase;
    final waiting = status.nextAction.startsWith('Waiting');
    final isComplete = phase == 'complete';
    final isActive = phase == 'splitting' || phase == 'migrating' || waiting;
    final confirmLeave = _started && !isComplete;

    return _withLeaveGuard(
      context,
      confirmLeave: confirmLeave,
      child: Scaffold(
        appBar: AppBar(
          leading: BackButton(
            onPressed: () => _requestLeave(
              context,
              confirmLeave: confirmLeave,
            ),
          ),
          title: const Text("Note Migration"),
          actions: [
            IconButton(
              tooltip: "Close",
              onPressed: () => _requestLeave(
                context,
                confirmLeave: confirmLeave,
              ),
              icon: const Icon(Icons.close),
            ),
          ],
        ),
        body: ListView(
          padding: const EdgeInsets.all(16),
          children: [
            // Phase indicator
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  children: [
                    Icon(
                      isComplete
                          ? Icons.check_circle
                          : isActive
                              ? Icons.sync
                              : Icons.schedule,
                      size: 48,
                      color: isComplete
                          ? Colors.green
                          : isActive
                              ? t.colorScheme.primary
                              : Colors.grey,
                    ),
                    const Gap(8),
                    Text(
                      isComplete
                          ? "Migration Complete"
                          : waiting
                              ? "Waiting..."
                              : isActive
                                  ? "Migrating to Ironwood"
                                  : "Ready to Migrate",
                      style: tt.headlineSmall,
                    ),
                    const Gap(4),
                    Text(
                      waiting
                          ? _hasCountdown
                              ? "Waiting ${_countdownSecs}s..."
                              : status.nextAction
                          : phase == 'splitting'
                              ? "Phase 1: Splitting into standard denominations"
                              : phase == 'migrating'
                                  ? "Phase 2: Migrating notes to Ironwood"
                                  : phase == 'complete'
                                      ? "All notes have been migrated"
                                      : "Start the migration to move your funds",
                      style: tt.bodyMedium?.copyWith(color: t.colorScheme.onSurfaceVariant),
                    ),
                  ],
                ),
              ),
            ),
            const Gap(16),

            // Progress
            if (isActive || isComplete) ...[
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text("Progress", style: tt.titleMedium),
                      const Gap(8),
                      LinearProgressIndicator(value: status.progress),
                    ],
                  ),
                ),
              ),
              const Gap(16),
            ],

            // Note counts — phase-dependent
            if (isActive || isComplete) ...[
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(phase == 'migrating' ? "Migration Progress" : "Orchard Notes", style: tt.titleMedium),
                      const Gap(8),
                      Text(
                        phase == 'migrating'
                            ? "Orchard: ${status.sdNotesCount} SD  |  Ironwood: ${status.destinationSdCount} SD"
                            : "SD: ${status.sdNotesCount}  |  Non-SD: ${status.nonSdNotesCount}",
                        style: tt.bodyLarge,
                      ),
                    ],
                  ),
                ),
              ),
              const Gap(16),
            ],

            // Fee summary
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text("Fees", style: tt.titleMedium),
                    const Gap(8),
                    _feeRow("Split fees", status.splitFees),
                    _feeRow("Migration fees", status.migrateFees),
                    const Divider(),
                    _feeRow("Total", status.totalFees, bold: true),
                  ],
                ),
              ),
            ),
            const Gap(16),

            // Actions
            if (isComplete)
              FilledButton(
                onPressed: () => GoRouter.of(context).pop(),
                child: const Text("Done"),
              ),
          ],
        ),
      ),
    );
  }

  Widget _withLeaveGuard(
    BuildContext context, {
    required bool confirmLeave,
    required Widget child,
  }) {
    return PopScope(
      canPop: !confirmLeave,
      onPopInvokedWithResult: (didPop, _) async {
        if (didPop) return;
        await _requestLeave(context, confirmLeave: confirmLeave);
      },
      child: child,
    );
  }

  Future<void> _requestLeave(
    BuildContext context, {
    required bool confirmLeave,
  }) async {
    if (_handlingLeave) return;
    _handlingLeave = true;
    try {
      if (confirmLeave && !await _confirmLeave(context)) return;
      if (context.mounted) GoRouter.of(context).pop();
    } finally {
      _handlingLeave = false;
    }
  }

  Future<bool> _confirmLeave(BuildContext context) async {
    return confirmDialog(
      context,
      title: "Migration in Progress",
      message: "The migration is still running. Are you sure you want to leave?",
    );
  }

  Widget _feeRow(String label, BigInt zats, {bool bold = false}) {
    final zec = zats.toDouble() / zatsPerZec;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text(label, style: TextStyle(fontWeight: bold ? FontWeight.bold : FontWeight.normal)),
          Text(
            zec.toStringAsFixed(8),
            style: TextStyle(
              fontWeight: bold ? FontWeight.bold : FontWeight.normal,
              fontFamily: 'monospace',
            ),
          ),
        ],
      ),
    );
  }
}
