import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge.dart';

import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/pay.dart';
import 'package:zkool/src/rust/pay.dart';

Future<PcztPackage> transferAllBetweenPools({
  required int account,
  required Coin c,
  required int sourcePools,
  required String destinationAddress,
  int? destinationPools,
  bool smartTransparent = false,
}) async {
  if (destinationAddress.isEmpty) {
    throw AnyhowException("Destination address is unavailable.");
  }

  // What a payment can take from these pools: notes worth less than the
  // fee of their own spend left out, and no more post-quantum coins than
  // one transaction spends.
  final amount = await maxSpendable(pools: sourcePools, account: account, c: c);
  if (amount == BigInt.zero) {
    throw AnyhowException("No economically spendable ZEC notes are available.");
  }

  return prepare(
    recipients: [
      Recipient(
        address: destinationAddress,
        amount: amount,
        pools: destinationPools,
        assetBase: Uint8List(32),
      ),
    ],
    options: PaymentOptions(
      srcPools: sourcePools,
      recipientPaysFee: true,
      smartTransparent: smartTransparent,
    ),
    account: account,
    c: c,
  );
}
