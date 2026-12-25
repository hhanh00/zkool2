import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_form_builder/flutter_form_builder.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:zkool/pages/contact_editor.dart';
import 'package:zkool/router.dart' show navigatorKey;
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/openalias.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/pay.dart';
import 'package:zkool/store.dart';

import 'platform_fakes.dart';

// Importing the addresses of an OpenAlias into a contact (#1801).

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  late Completer<OpenAliasResolution> lookup;

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  Future<OpenAliasResolution> crateApiOpenaliasResolveOpenalias({required String alias, required Coin c}) => lookup.future;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Unlocked extends Lifecycle {
  @override
  Future<bool> build() async => false;
}

OpenAliasResolution _resolution(String status) => OpenAliasResolution(
      recipients: [Recipient(address: 'u1alice', amount: BigInt.zero, assetBase: Uint8List(32))],
      dnssecStatus: status,
    );

void main() {
  final api = _Api();
  // The dialogs have a Rive header, which cannot load under flutter test.
  setUpAll(silenceRiveHeaders);
  setUpAll(() => RustLib.initMock(api: api));
  tearDownAll(RustLib.dispose);

  /// Opens the editor and asks for `alice@example.org`.
  Future<void> import(WidgetTester tester) async {
    // Made here: outside of the test's zone, completing it would do nothing.
    api.lookup = Completer();
    final router = GoRouter(navigatorKey: navigatorKey, routes: [
      GoRoute(path: '/', builder: (context, state) => const ContactEditPage()),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [lifecycleProvider.overrideWith(_Unlocked.new)],
      child: MaterialApp.router(routerConfig: router),
    ));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Import from OpenAlias'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(EditableText).last, 'alice@example.org');
    await tester.tap(find.text('Ok'));
    await tester.pumpAndSettle();
    expect(find.text('Looking up alice@example.org…'), findsOneWidget);
  }

  Finder address(String text) => find.descendant(of: find.byType(FormBuilder), matching: find.text(text));

  testWidgets('the addresses found are added', (tester) async {
    await import(tester);
    api.lookup.complete(_resolution('verified'));
    await tester.pumpAndSettle();
    expect(find.textContaining('Looking up'), findsNothing);
    expect(address('u1alice'), findsOneWidget);
  });

  testWidgets('without DNSSEC the user is asked first', (tester) async {
    await import(tester);
    api.lookup.complete(_resolution('unsigned'));
    await tester.pumpAndSettle();
    expect(find.textContaining('does not support DNSSEC'), findsOneWidget);
    expect(address('u1alice'), findsNothing);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(address('u1alice'), findsNothing);
  });

  testWidgets('Cancel drops the lookup', (tester) async {
    await import(tester);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(find.textContaining('Looking up'), findsNothing);
    api.lookup.complete(_resolution('verified'));
    await tester.pumpAndSettle();
    expect(address('u1alice'), findsNothing);
    expect(find.byType(ContactEditPage), findsOneWidget);
  });

  testWidgets('a failure is shown', (tester) async {
    await import(tester);
    api.lookup.completeError(AnyhowException('No DNS server answered'));
    await tester.pumpAndSettle();
    expect(find.textContaining('Looking up'), findsNothing);
    expect(find.textContaining('No DNS server answered'), findsOneWidget);
  });
}
