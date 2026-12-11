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
  bool crateApiKeyIsValidAddress({required String address, required Coin c}) => address == 'good' || address == 'pq' || address == 't';

  @override
  bool crateApiKeyIsValidTransparentAddress({required String address, required Coin c}) => address == 't';

  @override
  bool crateApiKeyIsPostQuantumAddress({required String address, required Coin c}) => address == 'pq';

  @override
  List<Recipient>? crateApiPayParsePaymentUri({required String uri}) => null;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

void main() {
  setUpAll(() => RustLib.initMock(api: _Api()));

  test('a post-quantum address can be paid, but takes no memo', () {
    expect(validAddress('pq'), isNull);
    expect(validAddressOrPaymentURI('pq'), isNull);
    expect(takesMemo('pq', c: _FakeCoin()), isFalse);
    expect(takesMemo('t', c: _FakeCoin()), isFalse);
    expect(takesMemo('good', c: _FakeCoin()), isTrue);
  });

  test('a field for messages refuses addresses without memos', () {
    expect(validMemoAddress('good'), isNull);
    expect(validMemoAddress(''), isNull);
    expect(validMemoAddress('bad'), 'Invalid Address');
    for (final address in ['pq', 't']) {
      expect(validMemoAddress(address), 'This address cannot receive memos');
    }
  });

  test('other addresses keep their result', () {
    expect(validAddress('good'), isNull);
    expect(validAddressOrPaymentURI('good'), isNull);
    expect(validAddress('bad'), 'Invalid Address');
    expect(validAddressOrPaymentURI('bad'), 'Invalid Address or Payment URI');
  });
}
