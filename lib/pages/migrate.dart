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
import 'package:zkool/widgets/pool_select.dart';
import 'package:zkool/router.dart';

/// Display names by pool index (0 Transparent … 3 Ironwood).
const _poolNames = ["Transparent", "Sapling", "Orchard", "Ironwood"];

String _poolName(int pool) => pool >= 0 && pool < _poolNames.length ? _poolNames[pool] : "Unknown";

/// The shielded pools a migration may use, by index.
const _shieldedPools = [1, 2, 3];

/// What moving (account, source, destination) is expected to cost, made
/// again whenever the account's notes change.
final _estimateProvider = FutureProvider.autoDispose.family<MigrationEstimate, (int, int, int)>((ref, key) async {
  final (account, source, destination) = key;
  await ref.watch(accountProvider(account).future);
  return estimateMigration(account: account, source: source, destination: destination, c: coinContext.coin);
});

class MigratePage extends ConsumerStatefulWidget {
  final int account;
  /// The (source, destination) pools to start with, by index; null leaves
  /// both to the user.
  final (int, int)? pair;
  const MigratePage({super.key, required this.account, this.pair});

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
  int? _source;
  int? _destination;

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
    required int sourcePool,
    required int destinationPool,
    required BigInt meanDelayMs,
  }) {
    final migration = NoteMigration();
    final source = migration.run(
      account: widget.account,
      c: coinContext.coin,
      source: sourcePool,
      destination: destinationPool,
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
    // Both waits end on the next block the height service reports.
    final waitingForBoundary =
        status.nextAction.startsWith("Waiting for anchor block") || status.nextAction.startsWith("Waiting for confirmation");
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
    _source = widget.pair?.$1;
    _destination = widget.pair?.$2;
  }

  /// Migration follows the chain: it syncs its account on each block it
  /// waits through, for its own transactions to confirm and for a shared
  /// anchor block. Offline, it would wait indefinitely — so say why instead
  /// of starting. Autosync is not needed.
  Future<String?> _syncPrerequisiteError() async {
    final scope = ProviderScope.containerOf(appKey.currentContext!);
    final settings = await scope.read(appSettingsProvider.future);

    if (settings.offline) {
      return "Migration needs the wallet online. It follows the chain to "
          "confirm its transactions and to reach a shared anchor block."
          "\n\nTurn off Offline mode in Settings and try again.";
    }
    return null;
  }

  Future<void> _startMigration(int sourcePool, int destinationPool) async {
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
      final stream = _runCancellableMigration(
        sourcePool: sourcePool,
        destinationPool: destinationPool,
        meanDelayMs: meanDelayMs,
      );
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

  Future<void> _startOneShotMigration(int sourcePool, int destinationPool) async {
    final dust = await ref.read(currentFeePerActionProvider.future);
    if (!mounted) return;
    final from = _poolName(sourcePool);
    final to = _poolName(destinationPool);
    final confirmed = await confirmDialog(
      context,
      title: "One-Shot Migration",
      message: "This will spend every unlocked $from ZEC note worth at least "
          "${zatToString(dust)} ZEC in one transaction and send their total, minus the "
          "network fee, to $to. Smaller notes will remain in $from.\n\n"
          "This bypasses the privacy-preserving migration workflow. Continue?",
    );
    if (!confirmed || !mounted) return;

    try {
      final c = coinContext.coin;
      // Sapling has its own receiver; Orchard and Ironwood share one.
      final sapling = destinationPool == 1;
      final addresses = await getAddresses(uaPools: sapling ? 2 : 4, account: widget.account, c: c);
      if (!mounted) return;
      final pczt = await transferAllBetweenPools(
        account: widget.account,
        c: c,
        sourcePools: 1 << sourcePool,
        destinationAddress: (sapling ? addresses.saddr : addresses.oaddr) ?? "",
        destinationPools: 1 << destinationPool,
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
    if (!_didShowCompleteDialog && status != null && status.phase == 'complete') {
      _didShowCompleteDialog = true;
      final splitOnly = status.sourcePool == status.destinationPool;
      final from = _poolName(status.sourcePool);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        showDialog(
          context: context,
          builder: (_) => AlertDialog(
            title: Text(splitOnly ? "Split Complete" : "Migration Complete"),
            content: Text(
              splitOnly
                  ? "Your $from notes are split into standard denominations, ready for a later migration."
                  : "All unlocked notes have been migrated to ${_poolName(status.destinationPool)}.",
            ),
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
      final ironwoodActive = ref.watch(ironwoodActiveProvider).value ?? false;
      final saplingClosed = ref.watch(saplingClosedProvider).value ?? false;
      final spendPoolsValue = ref.watch(accountSpendPoolsProvider(widget.account));
      final spendPools = spendPoolsValue.value ?? 0;
      final notes = ref.watch(accountProvider(widget.account)).value?.notes ?? const <TxNote>[];

      // Only pairs the run will accept, between pools this account can
      // spend from: the planner's own rule decides.
      bool runs(int source, int destination) =>
          migrationPairUnavailable(source: source, destination: destination, ironwoodActive: ironwoodActive, saplingClosed: saplingClosed) == null;
      int mask(Iterable<int> pools) => pools.fold(0, (m, p) => m | (1 << p));
      final keyed = _shieldedPools.where((p) => spendPools & (1 << p) != 0).toList();
      final sources = keyed.where((p) => keyed.any((q) => runs(p, q))).toList();
      final destinations = keyed.where((q) => sources.any((p) => runs(p, q))).toList();
      final source = sources.contains(_source) ? _source : null;
      final destination = destinations.contains(_destination) && (source == null || runs(source, _destination!)) ? _destination : null;
      final unlocked = source == null
          ? BigInt.zero
          : notes.where((n) => n.pool == source && !n.locked && n.idAsset == null).fold(BigInt.zero, (total, n) => total + n.value);
      // Locked notes stay where they are: the run plans nothing with them.
      final lockedNotes = source == null ? const <TxNote>[] : notes.where((n) => n.pool == source && n.locked && n.idAsset == null).toList();
      final lockedValue = lockedNotes.fold(BigInt.zero, (total, n) => total + n.value);
      final canStart = source != null && destination != null && unlocked > BigInt.zero;
      final splitOnly = source != null && source == destination;
      final heading = source != null && destination != null
          ? splitOnly
              ? "Split ${_poolName(source)} Notes"
              : "${_poolName(source)} to ${_poolName(destination)} Migration"
          : "Note Migration";
      final hint = sources.isEmpty
          ? spendPoolsValue.hasValue
              ? "This account has no pool it can migrate from."
              : null
          : source != null && unlocked == BigInt.zero
              ? "No unlocked ${_poolName(source)} notes to migrate. Notes awaiting confirmation, "
                  "locked by you, or locked by a pending transaction, count once they clear."
              : null;
      int? poolOf(int bit) => bit == 0 ? null : bit.bitLength - 1;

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
                      child: Padding(
                        padding: const EdgeInsets.all(24),
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            const CircularProgressIndicator(),
                            const Gap(20),
                            const Text(
                              "Preparing Migration",
                              style: TextStyle(
                                fontSize: 22,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                            const Gap(8),
                            Text(
                              "Syncing your wallet and scanning "
                              "${_poolName(_source ?? 2)} notes before the "
                              "first migration step. This may take a moment.",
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
                            Text(heading, style: Theme.of(context).textTheme.headlineSmall),
                            const Gap(12),
                            const Text(
                              "This process moves your notes from one shielded "
                              "pool to another in two phases:\n\n"
                              "1. Splitting — non-standard notes are split into "
                              "standard denominations within the source pool, "
                              "so they can be migrated efficiently.\n\n"
                              "2. Migrating — standard-denomination notes are "
                              "moved one-by-one to the destination pool.\n\n"
                              "Choosing the same pool for both only splits, so "
                              "the notes are ready for a later migration.\n\n"
                              "The migration runs automatically in the background "
                              "with random delays between steps. You can close "
                              "this page at any time and resume later.\n\n"
                              "Fees apply to each transaction.",
                            ),
                            const Gap(16),
                            // A segmented button needs a segment: no picker
                            // while the pools load, or when there are none.
                            if (sources.isNotEmpty) ...[
                              Text("From", style: Theme.of(context).textTheme.titleMedium),
                              const Gap(8),
                              PoolSelect(
                                key: const Key("migrate_source"),
                                multiSelect: false,
                                visible: mask(sources),
                                enabled: mask(sources),
                                value: source == null ? 0 : 1 << source,
                                onChanged: (v) => setState(() => _source = poolOf(v)),
                              ),
                              const Gap(12),
                              Text("To", style: Theme.of(context).textTheme.titleMedium),
                              const Gap(8),
                              PoolSelect(
                                key: const Key("migrate_destination"),
                                multiSelect: false,
                                visible: mask(destinations),
                                enabled: mask(destinations.where((q) => source == null || runs(source, q))),
                                value: destination == null ? 0 : 1 << destination,
                                onChanged: (v) => setState(() => _destination = poolOf(v)),
                              ),
                            ],
                            if (hint != null) ...[
                              const Gap(8),
                              Text(
                                hint,
                                style: Theme.of(context).textTheme.bodySmall?.copyWith(color: Theme.of(context).colorScheme.error),
                              ),
                            ],
                            if (canStart) ...[
                              const Gap(12),
                              _estimateView(
                                context,
                                ref.watch(_estimateProvider((widget.account, source, destination))),
                                from: _poolName(source),
                                to: _poolName(destination),
                                splitOnly: splitOnly,
                                lockedCount: lockedNotes.length,
                                lockedValue: lockedValue,
                              ),
                            ],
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
                                    onPressed: canStart
                                        ? () {
                                            setState(() {
                                              _started = true;
                                              _source = source;
                                              _destination = destination;
                                            });
                                            unawaited(_startMigration(source, destination));
                                          }
                                        : null,
                                    icon: const Icon(Icons.play_arrow),
                                    label: const Text("Start Migration"),
                                  ),
                                ),
                                // One Shot moves everything at once, which a
                                // split-only run has nowhere to do.
                                if (!splitOnly) ...[
                                  const Gap(12),
                                  Expanded(
                                    child: FilledButton.icon(
                                      style: FilledButton.styleFrom(
                                        backgroundColor: Theme.of(context).colorScheme.error,
                                        foregroundColor: Theme.of(context).colorScheme.onError,
                                      ),
                                      onPressed: canStart ? () => _startOneShotMigration(source, destination) : null,
                                      icon: const Icon(Icons.warning_amber_rounded),
                                      label: const Text("One Shot"),
                                    ),
                                  ),
                                ],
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
    final from = _poolName(status.sourcePool);
    final to = _poolName(status.destinationPool);
    final splitOnly = status.sourcePool == status.destinationPool;
    final waiting = status.nextAction.startsWith('Waiting');
    final isComplete = phase == 'complete';
    // The pair cannot run (an upgrade retired it): the run has ended.
    final unavailable = phase == 'unavailable';
    final isFinished = isComplete || unavailable;
    final isActive = phase == 'splitting' || phase == 'migrating' || waiting;
    final confirmLeave = _started && !isFinished;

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
                      unavailable
                          ? Icons.block
                          : isComplete
                              ? Icons.check_circle
                              : isActive
                                  ? Icons.sync
                                  : Icons.schedule,
                      size: 48,
                      color: unavailable
                          ? t.colorScheme.error
                          : isComplete
                              ? Colors.green
                              : isActive
                                  ? t.colorScheme.primary
                                  : Colors.grey,
                    ),
                    const Gap(8),
                    Text(
                      unavailable
                          ? "Migration Stopped"
                          : isComplete
                              ? splitOnly
                                  ? "Split Complete"
                                  : "Migration Complete"
                              : waiting
                                  ? "Waiting..."
                                  : isActive
                                      ? splitOnly
                                          ? "Splitting $from Notes"
                                          : "Migrating to $to"
                                      : "Ready to Migrate",
                      style: tt.headlineSmall,
                    ),
                    const Gap(4),
                    Text(
                      unavailable
                          ? status.unavailableReason ?? ""
                          : waiting
                              ? _hasCountdown
                                  ? "Waiting ${_countdownSecs}s..."
                                  : status.nextAction
                              : phase == 'splitting'
                                  ? "Phase 1: Splitting into standard denominations"
                                  : phase == 'migrating'
                                      ? "Phase 2: Migrating notes to $to"
                                      : phase == 'complete'
                                          ? splitOnly
                                              ? "$from notes are in standard denominations"
                                              : "All unlocked notes have been migrated"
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
                      Text(phase == 'migrating' ? "Migration Progress" : "$from Notes", style: tt.titleMedium),
                      const Gap(8),
                      Text(
                        phase == 'migrating'
                            ? "$from: ${status.sdNotesCount} SD  |  $to: ${status.destinationSdCount} SD"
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
                    _feeRow("Spent", status.totalFees, bold: true),
                    // The rest of the run, simulated from the wallet each
                    // step; nothing is left once it has finished.
                    if (!isFinished) ...[
                      _feeRow("Remaining (est.)", status.remaining.splitFees + status.remaining.hopFees),
                      _feeRow("Total (est.)", status.totalFees + status.remaining.splitFees + status.remaining.hopFees, bold: true),
                    ],
                  ],
                ),
              ),
            ),
            const Gap(16),

            // Actions
            if (isFinished)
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

  /// The setup page's forecast of the chosen run: its fees, what reaches
  /// the destination and what stays behind too small to split.
  Widget _estimateView(
    BuildContext context,
    AsyncValue<MigrationEstimate> estimate, {
    required String from,
    required String to,
    required bool splitOnly,
    required int lockedCount,
    required BigInt lockedValue,
  }) {
    final tt = Theme.of(context).textTheme;
    final muted = tt.bodySmall?.copyWith(color: Theme.of(context).colorScheme.onSurfaceVariant);
    final e = estimate.value;
    if (e == null) {
      return Text(estimate.hasError ? "The fees could not be estimated." : "Estimating fees...", style: muted);
    }
    String plural(int n, String what) => "$n $what${n == 1 ? "" : "s"}";
    final steps = [
      plural(e.splits, "split"),
      if (!splitOnly) plural(e.hops, "hop"),
    ].join(", ");
    return Column(
      key: const Key("migrate_estimate"),
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text("Estimated", style: tt.titleMedium),
        const Gap(4),
        _feeRow("Fees ($steps)", e.splitFees + e.hopFees, bold: true),
        if (!splitOnly) _feeRow("To $to", e.moved),
        if (e.leftBehind > BigInt.zero) _feeRow("Left in $from", e.leftBehind),
        // With this row the block adds up to the pool's balance.
        if (lockedCount > 0) ...[
          _feeRow("Locked in $from (${plural(lockedCount, "note")})", lockedValue),
          const Gap(4),
          Text(
            "Locked notes are not ${splitOnly ? "split" : "migrated"}. Unlock them in the Notes tab to include them; "
            "a note locked by a pending transaction unlocks once it confirms.",
            key: const Key("migrate_locked_warning"),
            style: tt.bodySmall?.copyWith(color: Theme.of(context).colorScheme.error),
          ),
        ],
        const Gap(4),
        Text("At today's fee, from the notes the wallet holds now.", style: muted),
      ],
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
