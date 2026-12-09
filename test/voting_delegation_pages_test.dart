// A FROST group signs its voting delegation (#1341). These tests check what
// the pages show for it, with the Rust side mocked: the member's view of a
// loaded delegation request, the coordinator's panel on the round page and
// the signing pages it opens, and what the second signing page says and does
// once a delegation is signed.
import 'dart:async';
import 'dart:typed_data' show Uint8List;

import 'package:flutter/material.dart';
import 'package:flutter_form_builder/flutter_form_builder.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart' show Uint64List;
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:rive/rive.dart' show RiveFile;
import 'package:zkool/pages/frost.dart';
import 'package:zkool/pages/tx.dart';
import 'package:zkool/pages/voting_round.dart';
import 'package:zkool/router.dart' show navigatorKey;
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/src/rust/api/frost.dart';
import 'package:zkool/src/rust/api/pay.dart';
import 'package:zkool/src/rust/api/sync.dart';
import 'package:zkool/src/rust/api/voting.dart';
import 'package:zkool/src/rust/api/voting_drive.dart';
import 'package:zkool/src/rust/frb_generated.dart';
import 'package:zkool/src/rust/lib.dart';
import 'package:zkool/src/rust/pay.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart' show FileDialogs, SystemFileDialogs, fileDialogs;

class _FakeCoin implements Coin {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Api implements RustLibApi {
  /// What the loaded file is: a delegation, or a payment when null.
  VotingDelegationSummary? summary;
  int groupChecks = 0;

  @override
  Coin crateApiCoinCoinNew({int? defaultCoin}) => _FakeCoin();

  @override
  TxPlan crateApiPayToPlan({required PcztPackage package, required Coin c}) => TxPlan(
        height: 0,
        inputs: const [],
        outputs: const [],
        fee: BigInt.zero,
        canSign: package.canSign,
        canBroadcast: package.canBroadcast,
      );

  @override
  VotingDelegationSummary? crateApiFrostVotingDelegationSummary({required PcztPackage pczt}) => summary;

  @override
  Future<void> crateApiFrostCheckGroupPczt({required int account, required PcztPackage pczt, required Coin c}) async =>
      groupChecks++;

  // ── The round page ──
  /// The delegation requests of the bundles the group has yet to sign.
  List<VotingDelegationRequest> requests = [];
  final drives = <_FakeDrive>[];

  @override
  Future<List<VotingSelection>> crateApiVotingVotingLoadSelections(
          {required String roundId, required int account, required Coin c}) async =>
      const [];

  /// A submission started and not settled: opening the page resumes it.
  @override
  Future<VotingRoundStanding> crateApiVotingDriveVotingRoundStanding(
          {required String roundId, required List<int> proposalIds, required int account, required Coin c}) async =>
      const VotingRoundStanding(
          submissionStarted: true, votesCast: false, sharesConfirmed: 0, sharesTotal: 0, workPending: true);

  @override
  VotingDrive crateApiVotingDriveVotingDriveNew() {
    final drive = _FakeDrive();
    drives.add(drive);
    return drive;
  }

  @override
  Future<List<VotingDelegationRequest>> crateApiVotingDriveVotingDelegationRequests(
          {required String roundId,
          required String lightwalletdUrl,
          required String roundName,
          required int account,
          required Coin c}) async =>
      requests;

  /// A request file is the package's bytes.
  @override
  Future<Uint8List> crateApiPayPackTransaction({required PcztPackage pczt}) async => pczt.pczt;

  // ── The signing page ──
  final List<(String, int, int)> delegationSigns = [];
  int initSigns = 0;

  @override
  Future<bool> crateApiFrostIsSigningInProgress({required Coin c}) async => false;

  @override
  Future<PoolBalance> crateApiSyncBalance({required int account, required Coin c}) async =>
      PoolBalance(field0: Uint64List.fromList([0, 0, 0, 100000000]));

  @override
  Future<int?> crateApiVotingDriveVotingSignDelegation(
      {required String roundId, required int fundingAccount, required int account, required Coin c}) async {
    delegationSigns.add((roundId, fundingAccount, account));
    return 0;
  }

  @override
  Future<void> crateApiFrostInitSign(
          {required int coordinator,
          required int fundingAccount,
          required PcztPackage pczt,
          required int account,
          required Coin c}) async =>
      initSigns++;

  // ── The second signing page ──
  /// Whether the session in progress signs a delegation.
  bool signingDelegation = false;
  final protocolDrivers = <_FakeProtocolDriver>[];

  @override
  ProtocolDriver crateApiFrostProtocolDriverNew() {
    final driver = _FakeProtocolDriver();
    protocolDrivers.add(driver);
    return driver;
  }

  @override
  Future<bool> crateApiFrostSigningVotingDelegation({required Coin c}) async => signingDelegation;

  @override
  Future<List<VotingRoundListItem>> crateApiVotingVotingRoundList({required int account, required Coin c}) async =>
      const [_round];

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

/// The signing session's driver, whose statuses the test feeds.
class _FakeProtocolDriver implements ProtocolDriver {
  final statuses = StreamController<ProtocolStatus>(onCancel: () async {});

  @override
  Stream<ProtocolStatus> run({required Coin c}) => statuses.stream;

  @override
  void cancel() {}

  void sign(SigningStatus status) => statuses.add(ProtocolStatus.sign(status));

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

/// A round's drive whose status the test feeds: each run has its stream.
class _FakeDrive implements VotingDrive {
  // A bare controller's cancel never completes under testWidgets.
  StreamController<VotingDriveStatus> statuses = StreamController(onCancel: () async {});
  int runs = 0;
  String? roundName;

  @override
  Stream<VotingDriveStatus> run({
    required String roundId,
    required String lightwalletdUrl,
    required String roundName,
    required int account,
    required Coin c,
  }) {
    this.roundName = roundName;
    if (runs++ > 0) statuses = StreamController(onCancel: () async {});
    return statuses.stream;
  }

  @override
  void cancel() {}

  @override
  bool isRunning() => runs > 0;

  @override
  VotingDriveStatus? status() => null;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

/// Saves into memory what the app would write to disk.
class _Files implements FileDialogs {
  final saved = <String, Uint8List>{};

  @override
  Future<Uint8List?> open({String? title}) async => null;

  @override
  Future<String?> save({String? title, String? fileName, required Uint8List data}) async {
    saved[fileName!] = data;
    return "/saved/$fileName";
  }
}

class _Unlocked extends Lifecycle {
  @override
  Future<bool> build() async => false;
}

class _Settings extends AppSettingsNotifier {
  @override
  Future<AppSettings> build() async => AppSettings(
        dbName: '',
        net: '',
        isLightNode: false,
        lwd: '',
        blockExplorer: '',
        syncInterval: '',
        feePerAction: '',
        transport: 0,
        proxy: '',
        coingecko: '',
        recovery: false,
        needPin: false,
        pinUnlockedAt: DateTime(2026),
        offline: false,
        getFx: false,
        qrSettings: QRSettings(enabled: false, size: 100, ecLevel: 0, delay: 0, repair: 0),
        vault: false,
        expertMode: false,
        paletteName: '',
        darkMode: false,
        transactionTableMode: false,
        collapsePoolBalances: false,
        currency: '',
        votingConfigUrl: '',
        marketInterval: '1d',
        marketStyle: 'candles',
      );
}

Account _account({required bool frost}) => Account(
      coin: 0,
      id: 1,
      name: frost ? 'Group' : 'Mine',
      aindex: 0,
      dindex: 0,
      useInternal: false,
      birth: 100,
      folder: const Folder(id: 0, name: ''),
      position: 0,
      hidden: false,
      saved: true,
      enabled: true,
      internal: false,
      incomingOnly: false,
      fixedInternalChange: false,
      hw: 0,
      frost: frost,
      height: 100,
      time: 0,
      balance: BigInt.zero,
    );

/// A request file as the loader returns it: signable, never broadcast.
PcztPackage _loaded() => PcztPackage(
      pczt: Uint8List(0),
      nSpends: UsizeArray4(Uint64List.fromList([0, 0, 0, 1])),
      saplingIndices: Uint64List(0),
      orchardIndices: Uint64List(0),
      ironwoodIndices: Uint64List.fromList([0]),
      canSign: true,
      canBroadcast: false,
      isIssuance: false,
    );

const _round = VotingRoundListItem(
  roundId: 'round-1',
  title: 'FROST Group Poll',
  status: 'active',
  snapshotHeight: 100,
  bundleCount: 2,
  action: 'vote',
  proposals: [VotingProposalListItem(proposalId: 1, title: 'Proposal', options: ['Yes', 'No'])],
  helperUrls: [],
);

/// The request of bundle [index] of two; its file holds the one byte [index].
VotingDelegationRequest _request(int index, int weight) => VotingDelegationRequest(
      bundleIndex: index,
      bundleCount: 2,
      delegatedWeightZatoshi: BigInt.from(weight),
      eligibleWeightZatoshi: BigInt.from(weight),
      displayMemo: '',
      package: _loaded().copyWith(pczt: Uint8List.fromList([index]), canSign: false),
    );

/// The run stopped for the group's signatures, as the drive reports it.
VotingDriveStatus _needsSignatures() => VotingDriveStatus(
      roundId: _round.roundId,
      phase: 'stopped',
      running: false,
      dispatches: BigInt.zero,
      completedProposals: 0,
      totalProposals: 1,
      remainingObligations: 0,
      sharesConfirmed: 0,
      sharesTotal: 0,
      quiescence: 'needs_delegation_signatures([0, 1])',
      failures: const [],
    );

void main() {
  late _Api api;
  setUpAll(() {
    api = _Api();
    RustLib.initMock(api: api);
    // The signing pages' popups are AwesomeDialogs with a Rive header; take
    // Rive's one initialisation failure in a guarded zone, as the other page
    // tests do.
    runZonedGuarded(() => unawaited(RiveFile.initialize()), (_, __) {});
  });
  setUp(() {
    api.summary = null;
    api.groupChecks = 0;
    api.requests = [];
    api.drives.clear();
    api.delegationSigns.clear();
    api.initSigns = 0;
    api.signingDelegation = false;
    api.protocolDrivers.clear();
  });
  tearDownAll(RustLib.dispose);

  /// Opens the transaction page on [_loaded] for a FROST account or not;
  /// /frost1 records that it was reached.
  Future<void> openTx(WidgetTester tester, {required bool frost}) async {
    // The app has its settings loaded before any page reads them.
    final router = GoRouter(navigatorKey: navigatorKey, routes: [
      GoRoute(
        path: '/',
        builder: (context, state) => Consumer(builder: (context, ref, _) {
          final settings = ref.watch(appSettingsProvider);
          return Scaffold(body: Text(settings.hasValue ? 'Home' : 'Loading'));
        }),
      ),
      GoRoute(path: '/tx', builder: (context, state) => TxPage(_loaded(), account: 1)),
      GoRoute(path: '/frost1', builder: (context, state) => const Scaffold(body: Text('Frost page 1'))),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [
        lifecycleProvider.overrideWith(_Unlocked.new),
        appSettingsProvider.overrideWith(_Settings.new),
        getAccountsProvider.overrideWith((ref) async => [_account(frost: frost)]),
      ],
      child: MaterialApp.router(routerConfig: router),
    ));
    await tester.pumpAndSettle();
    expect(find.text('Home'), findsOneWidget);
    unawaited(router.push<void>('/tx'));
    await tester.pumpAndSettle();
  }

  testWidgets('a member sees the round and weight a delegation states, and co-signs it', (tester) async {
    api.summary = VotingDelegationSummary(
      memo: 'I am authorizing this hotkey managed by my wallet to vote on FROST Group Poll.\nAmount: 1.50000000 ZEC.',
      roundName: 'FROST Group Poll',
      weight: BigInt.from(150000000),
    );
    await openTx(tester, frost: true);
    expect(find.text('Voting Delegation'), findsOneWidget);
    expect(find.text('Group'), findsOneWidget);
    expect(find.text('FROST Group Poll'), findsOneWidget);
    expect(find.textContaining('1.5'), findsOneWidget);
    expect(find.textContaining('cannot be broadcast'), findsOneWidget);
    // No payment action is offered for a delegation.
    expect(find.byIcon(Icons.send), findsNothing);
    expect(find.byIcon(Icons.save), findsNothing);

    await tester.tap(find.text('Co-sign'));
    await tester.pumpAndSettle();
    expect(api.groupChecks, 1);
    expect(find.text('Frost page 1'), findsOneWidget);
  });

  testWidgets('a delegation whose memo states no round shows the memo', (tester) async {
    api.summary = const VotingDelegationSummary(memo: 'something else');
    await openTx(tester, frost: true);
    expect(find.text('Voting Delegation'), findsOneWidget);
    expect(find.text('something else'), findsOneWidget);
    expect(find.text('Co-sign'), findsOneWidget);
  });

  testWidgets('an account that is no group cannot co-sign a delegation', (tester) async {
    api.summary = VotingDelegationSummary(roundName: 'Poll', weight: BigInt.one);
    await openTx(tester, frost: false);
    expect(find.text('Voting Delegation'), findsOneWidget);
    expect(find.text('Co-sign'), findsNothing);
    expect(find.textContaining('Only a FROST group account'), findsOneWidget);
  });

  testWidgets('a payment keeps the transaction page', (tester) async {
    await openTx(tester, frost: true);
    expect(find.text('Transaction'), findsOneWidget);
    expect(find.text('Voting Delegation'), findsNothing);
  });

  /// Opens the round page of [account] and stops its resumed run for the
  /// group's signatures; /frost1 shows what it was opened with.
  Future<GoRouter> openRound(WidgetTester tester, {required bool frost}) async {
    final router = GoRouter(navigatorKey: navigatorKey, routes: [
      GoRoute(
        path: '/',
        builder: (context, state) => Consumer(builder: (context, ref, _) {
          final settings = ref.watch(appSettingsProvider);
          return Scaffold(body: Text(settings.hasValue ? 'Home' : 'Loading'));
        }),
      ),
      GoRoute(path: '/round', builder: (context, state) => const VotingRoundPage(round: _round, account: 1)),
      GoRoute(
        path: '/frost1',
        builder: (context, state) => Scaffold(
          body: Text('Frost page 1 for ${state.uri.queryParameters["round"]}, '
              'bundle ${(state.extra as PcztPackage).pczt.single}'),
        ),
      ),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [
        lifecycleProvider.overrideWith(_Unlocked.new),
        appSettingsProvider.overrideWith(_Settings.new),
        getAccountsProvider.overrideWith((ref) async => [_account(frost: frost)]),
      ],
      child: MaterialApp.router(routerConfig: router),
    ));
    await tester.pumpAndSettle();
    unawaited(router.push<void>('/round'));
    // The resumed run shows an indeterminate progress bar: nothing settles
    // until it stops.
    await _pumpFrames(tester);
    expect(api.drives, hasLength(1), reason: 'opening the round resumes its submission');
    api.drives.single.statuses.add(_needsSignatures());
    await tester.pumpAndSettle();
    expect(find.text('Delegation signatures needed'), findsOneWidget);
    return router;
  }

  testWidgets('the coordinator sees the bundles left, saves their requests and signs with the group', (tester) async {
    final files = _Files();
    fileDialogs = files;
    addTearDown(() => fileDialogs = const SystemFileDialogs());
    // Bundle 1 is signed: the request of bundle 2 is left.
    api.requests = [_request(1, 25000000)];
    await openRound(tester, frost: true);
    expect(find.text('1 of 2 bundles signed by the group'), findsOneWidget);
    expect(find.text('Bundle 2 of 2'), findsOneWidget);
    expect(find.textContaining('0.25'), findsOneWidget);

    await tester.ensureVisible(find.text('Save requests'));
    await tester.tap(find.text('Save requests'));
    await tester.pumpAndSettle();
    expect(files.saved.keys, ['delegation-2-of-2.bin']);
    expect(files.saved['delegation-2-of-2.bin'], [1]);

    await tester.ensureVisible(find.text('Sign with the group'));
    await tester.tap(find.text('Sign with the group'));
    await tester.pumpAndSettle();
    expect(find.text('Frost page 1 for round-1, bundle 1'), findsOneWidget);
  });

  testWidgets('once every bundle is signed, the coordinator resumes the submission', (tester) async {
    await openRound(tester, frost: true);
    expect(find.text('The group signed every bundle of the delegation.'), findsOneWidget);
    await tester.ensureVisible(find.text('Resume submission'));
    await tester.tap(find.text('Resume submission'));
    await _pumpFrames(tester);
    expect(api.drives.single.runs, 2, reason: 'the run starts again');
    expect(find.text('Submitting votes'), findsOneWidget);
  });

  testWidgets('a wallet that is no group has no delegation to coordinate', (tester) async {
    api.requests = [_request(0, 125000000)];
    await openRound(tester, frost: false);
    expect(find.text('Save requests'), findsNothing);
    expect(find.text('Sign with the group'), findsNothing);
  });

  testWidgets('the delegation signing page has this member coordinate', (tester) async {
    final group = _account(frost: true);
    final funding = _account(frost: false).copyWith(id: 2, name: 'Fund');
    final router = GoRouter(navigatorKey: navigatorKey, initialLocation: '/frost1', routes: [
      GoRoute(
        path: '/frost1',
        builder: (context, state) => FrostPage1(_request(0, 1).package, account: 1, delegationRound: 'round-1'),
      ),
      GoRoute(path: '/frost2', builder: (context, state) => const Scaffold(body: Text('Frost page 2'))),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [
        lifecycleProvider.overrideWith(_Unlocked.new),
        currentFeePerActionProvider.overrideWith((ref) async => BigInt.from(5000)),
        basicAccountDataProvider(1).overrideWith((ref) async => BasicAccountData(
              allAccounts: [group, funding],
              currentAccount: AccountData(
                account: group,
                pool: 7,
                balance: PoolBalance(field0: Uint64List(4)),
                transactions: const [],
                memos: const [],
                notes: const [],
                zsas: const [],
                frostParams: const FrostParams(id: 2, n: 3, t: 2, dkgVersion: 2, quantumRecoverable: true),
              ),
            )),
      ],
      child: MaterialApp.router(routerConfig: router),
    ));
    await tester.pumpAndSettle();
    expect(find.text('Voting delegation'), findsOneWidget);
    final coordinator = tester.widget<FormBuilderDropdown<int>>(find.byWidgetPredicate(
        (w) => w is FormBuilderDropdown<int> && w.name == 'coordinator'));
    expect(coordinator.initialValue, 2, reason: 'this member coordinates');
    expect(coordinator.enabled, isFalse, reason: 'no other member may');

    await tester.tap(find.text('Funding Account for the FROST messages'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Fund').last);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Next'));
    await tester.pumpAndSettle();
    expect(api.delegationSigns, [('round-1', 2, 1)]);
    expect(api.initSigns, 0, reason: 'a delegation starts from its requests, not from a transaction');
    expect(find.text('Frost page 2'), findsOneWidget);
  });

  /// Opens the second signing page, the driver of its session in hand.
  Future<_FakeProtocolDriver> openFrost2(WidgetTester tester) async {
    final router = GoRouter(navigatorKey: navigatorKey, initialLocation: '/frost2', routes: [
      GoRoute(path: '/frost2', builder: (context, state) => const FrostPage2(account: 1)),
    ]);
    addTearDown(router.dispose);
    await tester.pumpWidget(ProviderScope(
      overrides: [
        lifecycleProvider.overrideWith(_Unlocked.new),
        appSettingsProvider.overrideWith(_Settings.new),
      ],
      child: MaterialApp.router(routerConfig: router),
    ));
    await _pumpFrames(tester);
    return api.protocolDrivers.single;
  }

  testWidgets('the coordinator follows the bundles, and the vote resumes after the last', (tester) async {
    final driver = await openFrost2(tester);
    driver.sign(const SigningStatus.signatureReady(account: 1, roundId: 'round-1', bundleIndex: 0, bundlesLeft: 1));
    await _pumpFrames(tester);
    expect(find.textContaining('Bundle 1 of the voting delegation is signed, 1 left'), findsOneWidget);
    expect(api.drives, isEmpty, reason: 'the vote waits for the last bundle');

    driver.sign(const SigningStatus.signatureReady(account: 1, roundId: 'round-1', bundleIndex: 1, bundlesLeft: 0));
    await _pumpFrames(tester);
    expect(find.text('The group signed the voting delegation'), findsOneWidget);
    expect(find.textContaining('The submission of your votes goes on'), findsOneWidget);
    expect(api.drives.single.runs, 1, reason: "the round's run starts again");
    expect(api.drives.single.roundName, 'FROST Group Poll');
  });

  testWidgets('a member of a delegation hears that nothing is broadcast', (tester) async {
    api.signingDelegation = true;
    final driver = await openFrost2(tester);
    driver.sign(const SigningStatus.signingCompleted());
    await _pumpFrames(tester);
    expect(find.textContaining('nothing is broadcast'), findsOneWidget);
    expect(find.textContaining('broadcasts it'), findsNothing);
  });

  testWidgets('a member of a payment hears the coordinator broadcasts it', (tester) async {
    final driver = await openFrost2(tester);
    driver.sign(const SigningStatus.signingCompleted());
    await _pumpFrames(tester);
    expect(find.textContaining('broadcasts it'), findsOneWidget);
  });
}

/// A few frames, for pages that animate while a run is live.
Future<void> _pumpFrames(WidgetTester tester) async {
  for (var i = 0; i < 5; i++) {
    await tester.pump(const Duration(milliseconds: 300));
  }
}