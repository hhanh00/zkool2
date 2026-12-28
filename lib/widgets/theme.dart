import 'package:flutter/material.dart';
import 'package:gap/gap.dart';
import 'package:zkool/utils.dart';

class DisplayPanel extends StatelessWidget {
  final Widget? child;
  const DisplayPanel({this.child, super.key});

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;

    return Container(
      width: double.infinity,
      padding: EdgeInsetsGeometry.all(16),
      decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(16),
          gradient: LinearGradient(
            begin: AlignmentGeometry.topCenter,
            end: AlignmentGeometry.bottomCenter,
            colors: [
              cs.surface,
              Color.lerp(cs.surface, cs.primaryContainer, 0.3)!,
            ],
            stops: [0.0, 0.6],
          ),
          boxShadow: [
            BoxShadow(
              color: cs.shadow.withAlpha(30),
              blurRadius: 12,
              offset: Offset(0, 6),
            ),
          ]),
      child: child,
    );
  }
}

class BalanceChip extends StatelessWidget {
  final PoolType pool;
  final String value;
  const BalanceChip(this.pool, this.value, {super.key});

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;

    return Chip(
      label: RichText(
        text: TextSpan(
          children: [
            TextSpan(
              text: "${pool.label} ",
              style: TextStyle(
                fontWeight: FontWeight.w700,
                color: poolTypeColor(pool),
                fontSize: 14,
              ),
            ),
            TextSpan(
              text: value,
              style: TextStyle(
                fontWeight: FontWeight.w400,
                color: cs.primary.withAlpha(180),
                fontSize: 14,
              ),
            ),
          ],
        ),
      ),
      backgroundColor: cs.primary.withAlpha(25),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(20),
        side: BorderSide.none,
      ),
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
      materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
    );
  }
}

class TransactionTile extends StatelessWidget {
  final IconData icon;
  final MaterialColor color;
  final String label;
  final BigInt amount;
  final int date;
  final int id;
  final void Function()? onTap;
  final BigInt? zsaValue;
  final String? zsaLabel;
  final String? contactName;

  /// After the label, e.g. that the transaction has no details.
  final Widget? marker;

  const TransactionTile({
    super.key,
    required this.icon,
    required this.color,
    required this.label,
    required this.amount,
    required this.date,
    required this.id,
    this.onTap,
    this.zsaValue,
    this.zsaLabel,
    this.contactName,
    this.marker,
  });

  @override
  Widget build(BuildContext context) {
    final d = timeToWidget(context, date);
    final hasZsa = zsaValue != null && zsaValue != BigInt.zero;
    return ListTile(
      onTap: onTap,
      leading: Container(
        padding: const EdgeInsets.all(10),
        decoration: BoxDecoration(
          color: color.withAlpha(25),
          borderRadius: BorderRadius.circular(12),
        ),
        child: Icon(icon, color: color),
      ),
      title: contactName != null || marker != null
          ? Row(
              children: [
                Flexible(child: Text(label, overflow: TextOverflow.ellipsis)),
                if (marker != null) marker!,
                if (contactName != null) Text(' → $contactName', style: TextStyle(color: color, fontWeight: FontWeight.w500)),
              ],
            )
          : Text(label),
      subtitle: d,
      trailing: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          if (hasZsa) ...[
            Text(
              "$zsaValue",
              style: TextStyle(
                color: color,
                fontWeight: FontWeight.bold,
                fontSize: 16,
              ),
            ),
            if (zsaLabel != null)
              Text(
                zsaLabel!,
                style: TextStyle(
                  color: Colors.purple,
                  fontWeight: FontWeight.bold,
                  fontSize: 12,
                ),
              ),
          ] else
            Text(
              zatToShortString(amount),
              style: TextStyle(
                color: color,
                fontWeight: FontWeight.bold,
                fontSize: 16,
              ),
            ),
        ],
      ),
    );
  }
}

/// How much of a disabled account's row shows through.
const disabledAccountOpacity = 0.5;

class AccountCard extends StatelessWidget {
  final Widget leading;
  final String name;
  final Widget balance;
  final Widget height;
  final Widget? fiat;

  /// Dims the name and the amounts. [leading] and [height] are left to the
  /// caller: a selected avatar and a running sync stay at full strength.
  final bool disabled;

  const AccountCard({
    super.key,
    required this.leading,
    required this.name,
    required this.balance,
    required this.height,
    required this.fiat,
    this.disabled = false,
  });

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final opacity = disabled ? disabledAccountOpacity : 1.0;
    return Padding(
      padding: const EdgeInsets.all(16),
      child: Row(
        children: [
          leading,
          const Gap(16),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Opacity(
                  opacity: opacity,
                  child: Text(
                    name,
                    style: tt.titleLarge,
                  ),
                ),
                height,
              ],
            ),
          ),
          Opacity(
            opacity: opacity,
            child: Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
              balance,
              if (fiat != null) fiat!,
            ]),
          ),
        ],
      ),
    );
  }
}

enum PoolType {
  transparent("T"),
  sapling("S"),
  orchard("O"),
  ironwood("I"),

  /// Post-quantum coins (ZIP 273). They are transparent coins, held apart
  /// from the T balance.
  postQuantum("PQ");

  final String label;
  const PoolType(this.label);
}

Color poolTypeColor(PoolType pool) {
  switch (pool) {
    case PoolType.transparent:
      return Colors.red;
    case PoolType.sapling:
      return Colors.orange;
    case PoolType.orchard:
      return Colors.green;
    case PoolType.ironwood:
      return Colors.cyan;
    case PoolType.postQuantum:
      return Colors.purple;
  }
}
