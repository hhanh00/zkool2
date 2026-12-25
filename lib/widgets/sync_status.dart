import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart';

/// What a private lookup of the transparent addresses is doing.
String privateLookupStatus(int attempt, int attempts) {
  const stage = "Looking up transparent addresses privately";
  return attempt > 1 ? "$stage: block check failed, attempt $attempt of $attempts" : stage;
}

/// The same for a row of the account list, or the retry [account] waits
/// for; null when its height says it all.
String? shortSyncStatus(SyncState sync, int account) {
  if (sync.cancelling || !sync.accounts.any((a) => a.id == account)) return null;
  if (sync.failure != null) {
    return "Retrying in ${sync.retryInSeconds} s (${sync.attempt} of ${SynchronizerNotifier.maxRetries})";
  }
  return switch (sync.lookupAttempt) {
    0 => null,
    1 => "Private lookup",
    final attempt => "Private lookup, attempt $attempt of ${sync.lookupAttempts}",
  };
}

/// What the sync is doing besides moving through the blocks: stopping,
/// waiting to try again and why, or looking addresses up. Nothing otherwise.
class SyncStatus extends ConsumerWidget {
  const SyncStatus({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final sync = ref.watch(synchronizerProvider);
    const retries = SynchronizerNotifier.maxRetries;
    if (sync.cancelling) return const Text("Cancelling Synchronization");
    if (sync.failure case final failure?) {
      return Column(
        children: [
          Text(
            "Sync failed: ${asSentence(failure)}",
            textAlign: TextAlign.center,
            maxLines: 3,
            overflow: TextOverflow.ellipsis,
          ),
          Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Flexible(child: Text("Next attempt in ${sync.retryInSeconds} s (${sync.attempt} of $retries)")),
              TextButton(
                onPressed: ref.read(synchronizerProvider.notifier).retryNow,
                child: const Text("Retry now"),
              ),
            ],
          ),
        ],
      );
    }
    return Column(
      children: [
        if (sync.attempt > 0) Text("Attempt ${sync.attempt} of $retries"),
        if (sync.lookupAttempt > 0)
          Text(privateLookupStatus(sync.lookupAttempt, sync.lookupAttempts), textAlign: TextAlign.center),
      ],
    );
  }
}
