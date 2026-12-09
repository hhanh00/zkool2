import 'dart:async';

import 'package:awesome_dialog/awesome_dialog.dart';
import 'package:easy_stepper/easy_stepper.dart';
import 'package:flutter/material.dart';
import 'package:flutter_form_builder/flutter_form_builder.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart';
import 'package:form_builder_validators/form_builder_validators.dart';
import 'package:gap/gap.dart';
import 'package:go_router/go_router.dart';

import 'package:zkool/main.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/frost.dart';
import 'package:zkool/src/rust/api/pay.dart';
import 'package:zkool/src/rust/api/voting.dart' show votingRoundList;
import 'package:zkool/src/rust/api/voting_drive.dart' show votingSignDelegation;
import 'package:zkool/store.dart';
import 'package:zkool/widgets/error_display.dart' show showException;
import 'package:zkool/widgets/protocol_failure.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/router.dart';

class FrostPage1 extends ConsumerStatefulWidget {
  final PcztPackage pczt;
  final int account;

  /// Opened to coordinate: this member is the coordinator by default.
  final bool coordinate;

  /// The voting round whose delegation the group signs, when opened from
  /// the round page (#1341). The bundles' requests are on this wallet's
  /// voting session and [pczt] is the first of them; this member
  /// coordinates, as the signatures go to its voting sidecar.
  final String? delegationRound;
  const FrostPage1(this.pczt, {super.key, required this.account, this.coordinate = false, this.delegationRound});

  @override
  ConsumerState<FrostPage1> createState() => FrostPage1State();
}

Widget buildFrostPage(
  BuildContext context,
  WidgetRef ref, {
  required int account,
  required int index,
  required bool finished,
  required ProtocolDriver driver,
  required Widget child,
}) {
  return Scaffold(
    appBar: AppBar(
      title: const Text("Frost Multi Party Signature"),
      actions: [
        (finished)
            ? IconButton(
                onPressed: () {
                  GoRouter.of(context).go(accountRoute("/", account));
                },
                icon: Icon(Icons.close),
              )
            : IconButton(
                onPressed: () => onCancel(context, ref, driver),
                icon: const Icon(Icons.cancel),
              ),
      ],
    ),
    body: CustomScrollView(
      slivers: [
        PinnedHeaderSliver(child: FrostSteps(currentIndex: index)),
        SliverPadding(
          padding: EdgeInsets.symmetric(horizontal: 8),
          sliver: SliverToBoxAdapter(child: child),
        ),
      ],
    ),
    // Once this member is done, signer or coordinator, a clear way back to
    // the group's account, as on the DKG and transaction pages.
    bottomNavigationBar: finished
        ? SafeArea(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: SizedBox(
                width: double.infinity,
                child: ElevatedButton(
                  onPressed: () => GoRouter.of(context).go(accountRoute("/", account)),
                  child: const Text("Dismiss"),
                ),
              ),
            ),
          )
        : null,
  );
}

class FrostPage1State extends ConsumerState<FrostPage1> {
  late final c = coinContext.coin;
  final formKey = GlobalKey<FormBuilderState>();
  List<Account> accounts = [];
  AccountData? account;
  FrostParams? frostParams;

  @override
  void initState() {
    super.initState();
  }

  @override
  Widget build(BuildContext context) {
    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();

    final accountDataAV = ref.watch(basicAccountDataProvider(widget.account));

    return accountDataAV.when(
      loading: () => blank(context),
      error: (error, stack) => showError(error),
      data: (accountData) {
        // The group's own message accounts are internal: not a funding choice.
        accounts = accountData.allAccounts.where((e) => !e.hidden && !e.internal && !e.frost).toList();
        account = accountData.currentAccount;

        if (frostParams == null) {
          frostParams = account!.frostParams;
          Future(() async {
            final signing = await isSigningInProgress(c: c);
            if (signing) {
              if (context.mounted) {
                WidgetsBinding.instance.addPostFrameCallback((_) {
                  GoRouter.of(context).pushReplacement(accountRoute("/frost2", widget.account));
                });
              }
            }
            setState(() {});
          });
        }

        final delegation = widget.delegationRound != null;
        return Scaffold(
          appBar: AppBar(title: const Text("Frost Multi Party Signature")),
          body: FormBuilder(
            key: formKey,
            child: Column(
              children: [
                if (delegation)
                  const ListTile(
                    leading: Icon(Icons.how_to_vote_outlined),
                    title: Text("Voting delegation"),
                    subtitle: Text("The group signs one bundle after the other. This wallet coordinates: "
                        "it keeps the signatures and casts the ballot."),
                  ),
                ListTile(
                  title: Text("Your Participant ID"),
                  subtitle: Text(frostParams!.id.toString()),
                ),
                Padding(
                  padding: EdgeInsets.symmetric(horizontal: 16),
                  child: Tooltip(
                    message: "Participant ID who is coordinating the multisignature",
                    child: FormBuilderDropdown(
                      name: "coordinator",
                      decoration: const InputDecoration(
                        labelText: "ID of the coordinator",
                      ),
                      initialValue: widget.coordinate || delegation ? frostParams!.id : 1,
                      enabled: !delegation,
                      // Every member of the group, and no one else: the
                      // DKG form allows up to 7 participants.
                      items: List.generate(
                        frostParams!.n,
                        (i) => DropdownMenuItem(
                          value: i + 1,
                          child: Text("${i + 1}"),
                        ),
                      ),
                    ),
                  ),
                ),
                Padding(
                  padding: EdgeInsets.symmetric(horizontal: 16),
                  child: Tooltip(
                    message: "Multisig uses messages in memos. The process needs about ${zatToString((ref.watch(currentFeePerActionProvider).value ?? BigInt.from(5000)) * BigInt.two)} ZEC to pay for the fees. This account is used to pay for them.",
                    child: FormBuilderDropdown(
                      name: "account",
                      decoration: const InputDecoration(
                        labelText: "Funding Account for the FROST messages",
                      ),
                      items: accounts
                          .map(
                            (a) => DropdownMenuItem(
                              value: a.id,
                              child: Text(a.name),
                            ),
                          )
                          .toList(),
                      validator: FormBuilderValidators.required(),
                    ),
                  ),
                ),
                Gap(16),
                ElevatedButton.icon(
                  onPressed: onNext,
                  label: Text("Next"),
                  icon: Icon(Icons.arrow_forward),
                ),
              ],
            ),
          ),
        );
      },
    );
  }

  void onNext() async {
    final form = formKey.currentState!;
    if (form.saveAndValidate()) {
      final coordinator = form.fields["coordinator"]!.value as int;
      final fundingAccount = form.fields["account"]!.value as int;
      if (!await confirmFundingBalance(context, fundingAccount)) return;
      if (!mounted) return;
      if (widget.delegationRound case final round?) {
        // The session of the first bundle not signed yet; each session
        // starts the next when it ends.
        try {
          final bundle = await votingSignDelegation(roundId: round, fundingAccount: fundingAccount, account: widget.account, c: c);
          if (!mounted) return;
          if (bundle == null) {
            await showMessage(context, "The group already signed every bundle of this delegation.", title: "Voting delegation");
            if (mounted) GoRouter.of(context).pop();
            return;
          }
        } on AnyhowException catch (e) {
          if (mounted) await showException(context, e.message);
          return;
        }
      } else {
        await initSign(pczt: widget.pczt, coordinator: coordinator, fundingAccount: fundingAccount, account: widget.account, c: c);
      }
      if (!mounted) return;
      await GoRouter.of(context).pushReplacement(accountRoute("/frost2", widget.account));
    }
  }
}

class FrostPage2 extends ConsumerStatefulWidget {
  final int account;
  const FrostPage2({super.key, required this.account});

  @override
  ConsumerState<FrostPage2> createState() => FrostPage2State();
}

class FrostPage2State extends ConsumerState<FrostPage2> {
  late final c = coinContext.coin;
  // The protocol driver: one Rust task that syncs the funding and frost
  // accounts and advances the signing session on every new block, never
  // twice at once. It runs while this page is open; cancelling it on
  // dispose stops it, and a reopened page resumes where the session left off.
  final ProtocolDriver _driver = ProtocolDriver();
  StreamSubscription<ProtocolStatus>? _statuses;
  String message = "";
  /// The last failed pass, until a pass succeeds.
  ProtocolFailure? failure;
  /// While waiting on the others: how many are in, of how many needed.
  String? progress;
  /// When the current status began, for how long the wait has lasted.
  DateTime waitingSince = DateTime.now();
  int currentIndex = 0;
  bool finished = false;
  /// The coordinator's broadcast transaction, once sent.
  String? txid;
  /// The session signs a voting delegation (#1341), which no one
  /// broadcasts. Asked when the page opens: a member's session is gone once
  /// its part is done.
  bool delegation = false;

  @override
  void initState() {
    super.initState();
    unawaited(signingVotingDelegation(c: c).then((d) {
      if (mounted) setState(() => delegation = d);
    }, onError: (Object _) {}));
    _statuses = _driver.run(c: c).listen(_onStatus, onError: _onError);
  }

  @override
  void dispose() {
    unawaited(_statuses?.cancel());
    _driver.cancel();
    super.dispose();
  }

  void _onStatus(ProtocolStatus status) {
    if (!mounted) return;
    switch (status) {
      case ProtocolStatus_Sign(:final field0):
        // A status is a pass that got somewhere: the failure line goes.
        if (failure != null) setState(() => failure = null);
        final before = message;
        _onSign(field0);
        // A new phase: its wait starts now, and the progress of the last
        // one is over. A wait's progress arrives after its status, so it
        // is set again right after this, each pass, while the wait lasts.
        if (message != before) {
          setState(() {
            waitingSince = DateTime.now();
            progress = null;
          });
        }
      case ProtocolStatus_Dkg():
        break;
      // A failed pass is transient: the next block retries, so warn instead
      // of a modal error, and keep the cause on the page meanwhile.
      case ProtocolStatus_Warning(:final field0):
        showWarningSnackbar(field0);
        _failed(field0);
    }
  }

  // The stream itself failed (it ends on an error): nothing more will come.
  void _onError(Object e) {
    if (!mounted) return;
    final message = e is AnyhowException ? e.message : e.toString();
    showWarningSnackbar(message);
    _failed(message);
  }

  /// Shows what the funding account holds against what a message costs.
  void _shortFunds() async {
    showWarningSnackbar("Not enough funds for the next message; add funds to the funding account");
    final short = await fundingShortfall(c: c);
    if (!mounted || short == null) return;
    setState(() {
      failure = ProtocolFailure.shortFunds(
        zatToString(short.balance),
        zatToString(short.messageCost),
      );
    });
  }

  void _failed(String message) {
    setState(() => failure = failure?.again(message) ?? ProtocolFailure.first(message));
  }

  void _onSign(SigningStatus s) {
    if (s is SigningStatus_AnnouncingCoordinator) {
      setState(() {
        message = "Announcing our mailbox address to the participants";
        currentIndex = 1; // coordinator
      });
    } else if (s is SigningStatus_WaitingForCoordinator) {
      setState(() {
        message = "Waiting for the coordinator to announce its mailbox address";
        currentIndex = 1; // other
      });
    } else if (s is SigningStatus_WaitingForCommitments) {
      setState(() {
        message = "Waiting for other participants to send their commitments";
        currentIndex = 1; // coordinator
      });
    } else if (s is SigningStatus_SendingCommitment) {
      setState(() {
        message = "Sending our commitments to the coordinator";
        currentIndex = 1; // other
      });
    } else if (s is SigningStatus_SendingSigningPackage) {
      setState(() {
        message = "Broadcasting the signing package to all participants";
        currentIndex = 2; // coordinator
      });
    } else if (s is SigningStatus_WaitingForSigningPackage) {
      setState(() {
        message = "Waiting for the signing package from the coordinator";
        currentIndex = 2; // other
      });
    } else if (s is SigningStatus_SendingSignatureShare) {
      setState(() {
        message = "Sending our signature share to the coordinator";
        currentIndex = 3; // other
      });
    } else if (s is SigningStatus_SigningCompleted) {
      final first = !finished;
      setState(() {
        message = "Signing completed";
        currentIndex = FrostSteps.done; // other
        finished = true;
      });
      // The end is easy to miss in a status line that has been changing
      // for a while: say it once, in a popup.
      if (first) {
        unawaited(showMessage(
          context,
          delegation
              ? "Your signature share is on chain. The coordinator puts the group's signature together "
                  "and keeps it for the vote: nothing is broadcast."
              : "Your signature share is on chain. The coordinator assembles the transaction and broadcasts it.",
          title: "Signing completed",
          type: DialogType.success,
        ));
      }
    } else if (s is SigningStatus_SignatureReady) {
      _onDelegationSigned(s);
    } else if (s is SigningStatus_WaitingForSignatureShares) {
      setState(() {
        message = "Waiting for the signature share from the other participants";
        currentIndex = 2; // coordinator
      });
    } else if (s is SigningStatus_PreparingTransaction) {
      setState(() {
        message = "Assembling the transaction";
        currentIndex = 3; // coordinator
      });
    } else if (s is SigningStatus_SendingTransaction) {
      setState(() {
        message = "Sending the transaction to the network";
        currentIndex = 3; // coordinator
      });
    } else if (s is SigningStatus_TransactionSent) {
      final first = !finished;
      setState(() {
        message = "TX ID: ${s.field0}";
        txid = s.field0;
        currentIndex = FrostSteps.done; // coordinator
        finished = true;
      });
      if (first) {
        unawaited(showMessage(
          context,
          "The transaction was sent to the network.\nTX ID: ${s.field0}",
          title: "Transaction sent",
          type: DialogType.success,
        ));
      }
    } else if (s is SigningStatus_WaitProgress) {
      setState(() => progress = "${s.what}: ${s.have} of ${s.of}");
    } else if (s is SigningStatus_ExpiringSoon) {
      setState(() => failure = ProtocolFailure.expiringSoon(s.blocksLeft));
    } else if (s is SigningStatus_Expired) {
      setState(() {
        message = "This transaction expired before the group finished signing. "
            "Prepare a new one and sign it again.";
        finished = true;
      });
    } else if (s is SigningStatus_WaitOwnPublish) {
      setState(() => message = "Waiting for our last message to be mined");
    } else if (s is SigningStatus_WaitingForFunds) {
      // The message could not be funded. The session waits for its own
      // previous message to be mined before sending the next, so this
      // means the funding account is short; the next block retries.
      _shortFunds();
    }
  }

  /// The coordinator's session signed one bundle of a voting delegation
  /// (#1341). The next bundle's session has started already; after the last
  /// one, the round's run goes on and casts the ballot.
  void _onDelegationSigned(SigningStatus_SignatureReady s) {
    if (s.bundlesLeft > 0) {
      setState(() {
        message = "Bundle ${s.bundleIndex + 1} of the voting delegation is signed, ${s.bundlesLeft} left. "
            "The group signs the next one.";
        currentIndex = 0;
      });
      return;
    }
    final first = !finished;
    setState(() {
      message = "The group signed the voting delegation";
      currentIndex = FrostSteps.done;
      finished = true;
    });
    if (!first) return;
    unawaited(_resumeVoting(s.account, s.roundId));
    unawaited(showMessage(
      context,
      "The group signed every bundle of the voting delegation. The submission of your votes goes on: "
      "follow it on the round's page.",
      title: "Delegation signed",
      type: DialogType.success,
    ));
  }

  /// Starts the round's run again, as the GraphQL server does: it stopped
  /// for the signatures, and only this page sees the last one arrive. The
  /// job outlives the page.
  Future<void> _resumeVoting(int account, String roundId) async {
    final job = ref.read(votingDriveJobProvider(roundId, account).notifier);
    final settings = await ref.read(appSettingsProvider.future);
    if (settings.offline) return;
    try {
      final round = (await votingRoundList(account: account, c: c)).where((r) => r.roundId == roundId).firstOrNull;
      if (round == null) {
        showWarningSnackbar("The voting round is no longer listed: open it to resume the submission");
        return;
      }
      await job.start(lightwalletdUrl: settings.lwd, roundName: round.title);
    } on AnyhowException catch (e) {
      showWarningSnackbar("Could not resume the vote: ${e.message}");
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return buildFrostPage(
      context,
      ref,
      account: widget.account,
      index: currentIndex,
      finished: finished,
      driver: _driver,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          // The transaction id is there to be copied; a status is not.
          if (txid != null) CopyableText(message, style: t.bodyLarge) else Text(message, style: t.bodyLarge),
          if (progress != null) Text(waitLine(progress!, waitingSince), style: t.bodyMedium),
          if (failure != null) ProtocolFailureLine(failure!),
        ],
      ),
    );
  }
}

class FrostSteps extends StatelessWidget {
  /// One past the last step, for a session that ended well: the stepper
  /// highlights its active step as the one in progress, so Finalize is drawn
  /// as finished only with the active step beyond it. A session that ended
  /// badly (expired) keeps Finalize highlighted.
  static const done = 4;

  final int currentIndex;

  const FrostSteps({super.key, required this.currentIndex});

  @override
  Widget build(BuildContext context) {
    return EasyStepper(
      activeStep: currentIndex,
      showLoadingAnimation: false,
      stepRadius: 20,
      fitWidth: false,
      steps: [
        EasyStep(
          title: "Participants",
          icon: Icon(Icons.people),
        ),
        EasyStep(
          title: "Nonces",
          icon: Icon(Icons.receipt_long),
        ),
        EasyStep(
          title: "Signatures",
          icon: Icon(Icons.draw),
        ),
        EasyStep(
          title: "Finalize",
          icon: Icon(Icons.flag),
        ),
      ],
    );
  }
}

void onCancel(BuildContext context, WidgetRef ref, ProtocolDriver driver) async {
  final c = coinContext.coin;
  final confirmed = await confirmDialog(
    context,
    title: "Cancel Multi Signature",
    message: "Are you sure you want to cancel the multi signature process?",
  );
  if (!confirmed || !context.mounted) return;
  // The step in flight finishes first, which can take a while.
  final dialog = showLoadingDialog(context, "Cancelling…");
  try {
    await driver.cancelSign(c: c);
  } finally {
    dialog.dismiss();
  }
  if (!context.mounted) return;
  GoRouter.of(context).pop();
}
