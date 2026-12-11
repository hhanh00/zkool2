import 'package:flutter_test/flutter_test.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/pay.dart';
import 'package:zkool/validators.dart';

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  bool crateApiKeyIsValidAddress({required String address, required Coin c}) => address == 'good';

  @override
  bool crateApiKeyIsPostQuantumAddress({required String address, required Coin c}) => address == 'pq';

  @override
  List<Recipient>? crateApiPayParsePaymentUri({required String uri}) => null;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

void main() {
  setUpAll(() => RustLib.initMock(api: _Api()));

  test('a post-quantum address gets its own message in both address fields', () {
    expect(validAddress('pq'), postQuantumUnsupported);
    expect(validAddressOrPaymentURI('pq'), postQuantumUnsupported);
  });

  test('other addresses keep their result', () {
    expect(validAddress('good'), isNull);
    expect(validAddressOrPaymentURI('good'), isNull);
    expect(validAddress('bad'), 'Invalid Address');
    expect(validAddressOrPaymentURI('bad'), 'Invalid Address or Payment URI');
  });
}
