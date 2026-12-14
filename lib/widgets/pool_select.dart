import 'package:flutter/material.dart';

/// A pool multi-selector. Controlled: it shows [value] and nothing else,
/// so a page that sets its state only once an async fetch completes keeps
/// the selector in step with what it displays. Pass [enabled] as 0 to
/// refuse input while such a fetch is in flight. Pools outside [visible]
/// have no segment at all; pools outside [enabled] show one, greyed out.
class PoolSelect extends StatelessWidget {
  final int enabled;
  final int value;
  final int visible;
  /// Several pools at once (the default), or at most one: then `value` is
  /// the chosen pool's bit, or 0 for none.
  final bool multiSelect;
  final void Function(int v)? onChanged;
  const PoolSelect({
    super.key,
    required this.enabled,
    required this.value,
    required this.onChanged,
    this.visible = 15,
    this.multiSelect = true,
  });

  static const _labels = {
    Pool.transparent: 'Trp',
    Pool.sapling: 'Sap',
    Pool.orchard: 'Orc',
    Pool.ironwood: 'Iwd',
  };

  @override
  Widget build(BuildContext context) {
    final onChanged = this.onChanged;

    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        SegmentedButton<Pool>(
          style: SegmentedButton.styleFrom(
            backgroundColor: Colors.grey[200],
            foregroundColor: Colors.red,
            selectedForegroundColor: Colors.white,
            selectedBackgroundColor: Colors.green,
          ),
          multiSelectionEnabled: multiSelect,
          emptySelectionAllowed: !multiSelect,
          showSelectedIcon: false,
          segments: <ButtonSegment<Pool>>[
            for (final pool in Pool.values)
              if (visible & pool.bit != 0)
                ButtonSegment<Pool>(
                  value: pool,
                  label: Text(_labels[pool]!),
                  enabled: enabled & pool.bit != 0,
                ),
          ],
          selected: poolsOf(value & visible),
          onSelectionChanged: onChanged != null
              ? (Set<Pool> newSelection) => onChanged(poolMask(newSelection))
              : null,
        ),
      ],
    );
  }
}

enum Pool { transparent, sapling, orchard, ironwood }

extension PoolBit on Pool {
  int get bit => 1 << index;
}

int poolMask(Iterable<Pool> pools) =>
    pools.fold(0, (mask, pool) => mask | pool.bit);

Set<Pool> poolsOf(int mask) =>
    Pool.values.where((p) => mask & p.bit != 0).toSet();

/// [pools] with the shared Orchard/Ironwood receiver on the Ironwood bit,
/// for the selector once Ironwood is active (Orchard can no longer receive).
/// With [either], an Ironwood bit already set also counts, as it does for
/// the pools an account supports.
int ironwoodSegments(int pools, {bool either = false}) {
  final shared = either ? Pool.orchard.bit | Pool.ironwood.bit : Pool.orchard.bit;
  final rest = pools & (Pool.transparent.bit | Pool.sapling.bit);
  return rest | (pools & shared != 0 ? Pool.ironwood.bit : 0);
}

/// The inverse of [ironwoodSegments]: the selector's Ironwood segment back on
/// the Orchard bit that getAddresses reads.
int orchardReceiverBits(int segments) {
  final rest = segments & (Pool.transparent.bit | Pool.sapling.bit);
  return rest | (segments & Pool.ironwood.bit != 0 ? Pool.orchard.bit : 0);
}

/// The pools of a key as selector segments, with the key Orchard and Ironwood
/// share on one segment: Ironwood once it is active, Orchard before. Either
/// bit in [pools] selects it, since which one a key carries depends on its
/// kind (a Ledger account has the Ironwood bit, any other the Orchard one).
int sharedKeySegments(int pools, {required bool ironwoodActive}) {
  final rest = pools & (Pool.transparent.bit | Pool.sapling.bit);
  final shared = pools & (Pool.orchard.bit | Pool.ironwood.bit) != 0;
  return rest | (shared ? (ironwoodActive ? Pool.ironwood.bit : Pool.orchard.bit) : 0);
}

/// The inverse of [sharedKeySegments]: the shared segment back on the bit
/// [keyPools] has for it, which is the one account creation reads.
int sharedKeyBits(int segments, int keyPools) {
  final rest = segments & (Pool.transparent.bit | Pool.sapling.bit);
  final shared = segments & (Pool.orchard.bit | Pool.ironwood.bit) != 0;
  return rest | (shared ? keyPools & (Pool.orchard.bit | Pool.ironwood.bit) : 0);
}
