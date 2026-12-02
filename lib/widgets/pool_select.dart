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
