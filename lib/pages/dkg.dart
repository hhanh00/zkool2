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
import 'package:zkool/store.dart';
import 'package:zkool/widgets/frost_notice.dart';
import 'package:zkool/widgets/protocol_failure.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/validators.dart';

Widget buildDKGPage(
  BuildContext context,
  WidgetRef ref, {
  required int index,
  required bool finished,
  required ProtocolDriver driver,
  required Widget child,
}) {
  return Scaffold(
    appBar: AppBar(
      title: const Text("Distributed Key Generation"),
      actions: [
        finished
            ? IconButton(
                onPressed: () => onClose(context),
                icon: const Icon(Icons.close),
              )
            : IconButton(
                onPressed: () => onCancel(context, ref, driver: driver),
                icon: const Icon(Icons.cancel),
              ),
      ],
    ),
    body: CustomScrollView(
      slivers: [
        PinnedHeaderSliver(child: DKGSteps(currentIndex: index)),
        SliverPadding(
          padding: EdgeInsets.symmetric(horizontal: 8),
          sliver: SliverToBoxAdapter(child: FrostNotice.dkg()),
        ),
        SliverPadding(
          padding: EdgeInsets.symmetric(horizontal: 8),
          sliver: SliverToBoxAdapter(child: child),
        ),
      ],
    ),
    // Once the group exists, a clear way out, as on the transaction page.
    bottomNavigationBar: finished
        ? SafeArea(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: SizedBox(
                width: double.infinity,
                child: ElevatedButton(
                  onPressed: () => onClose(context),
                  child: const Text("Dismiss"),
                ),
              ),
            ),
          )
        : null,
  );
}

class DKGPage1 extends ConsumerStatefulWidget {
  const DKGPage1({super.key});

  @override
  ConsumerState<DKGPage1> createState() => DKGPage1State();
}

class DKGPage1State extends ConsumerState<DKGPage1> {
  late final c = coinContext.coin;
  final formKey = GlobalKey<FormBuilderState>();
  List<Account> accounts = [];

  @override
  void initState() {
    super.initState();
    Future(() async {
      // Message accounts of other groups are internal: not a funding choice.
      final accounts = (await ref.read(getAccountsProvider.future)).where((e) => !e.hidden && !e.internal && !e.frost).toList();
      if (!mounted) return;
      final dkgInProgress = await hasDkgParams(c: c);
      // The page may have been left while the setup was pending (#1605).
      if (!mounted) return;
      if (dkgInProgress) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (!mounted) return;
          GoRouter.of(context).pushReplacement("/dkg2");
        });
      }
      setState(() => this.accounts = accounts);
    });
  }

  @override
  Widget build(BuildContext context) {
    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();

    return Scaffold(
      appBar: AppBar(
        title: const Text("Distributed Key Generation"),
        actions: [
          IconButton(
            onPressed: () => onCancel(context, ref),
            icon: const Icon(Icons.cancel),
          ),
        ],
      ),
      body: SingleChildScrollView(
        child: Padding(
          padding: EdgeInsets.symmetric(horizontal: 16),
          child: FormBuilder(
            key: formKey,
            child: Column(
              children: [
                const FrostNotice.dkg(),
                Tooltip(
                  message: "The name of the multisig account, once created. It can be changed later in the Edit Page",
                  child: FormBuilderTextField(
                    name: "name",
                    decoration: const InputDecoration(labelText: "Name"),
                    validator: FormBuilderValidators.required(),
                  ),
                ),
                Tooltip(
                  message: "Number of signers",
                  child: FormBuilderDropdown(
                    name: "participants",
                    decoration: const InputDecoration(
                      labelText: "Number of Participants",
                    ),
                    initialValue: 2,
                    items: List.generate(
                      6,
                      (i) => DropdownMenuItem(
                        value: i + 2,
                        child: Text("${i + 2}"),
                      ),
                    ),
                  ),
                ),
                Tooltip(
                  message: "Every participant should choose a different slot ID",
                  child: FormBuilderDropdown(
                    name: "id",
                    decoration: const InputDecoration(
                      labelText: "Your Participant ID",
                    ),
                    initialValue: 1,
                    items: List.generate(
                      7,
                      (i) => DropdownMenuItem(
                        value: i + 1,
                        child: Text("${i + 1}"),
                      ),
                    ),
                  ),
                ),
                Tooltip(
                  message: "Minimum number of signers",
                  child: FormBuilderDropdown(
                    name: "threshold",
                    decoration: const InputDecoration(
                      labelText: "Number of Signers Required (Threshold)",
                    ),
                    initialValue: 2,
                    items: List.generate(
                      6,
                      (i) => DropdownMenuItem(
                        value: i + 2,
                        child: Text("${i + 2}"),
                      ),
                    ),
                    validator: (v) {
                      final n = formKey.currentState?.fields["participants"]!.value as int;
                      if (v! > n) return "Threshold cannot exceed participants";
                      return null;
                    },
                  ),
                ),
                Tooltip(
                  message: "DKG uses messages in memos. The process needs about ${zatToString((ref.watch(currentFeePerActionProvider).value ?? BigInt.from(5000)) * BigInt.two)} ZEC to pay for the fees. This account is used to pay for them.",
                  child: FormBuilderDropdown(
                    name: "account",
                    decoration: const InputDecoration(
                      labelText: "Funding Account for the DKG messages",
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
                Gap(16),
                ElevatedButton.icon(
                  onPressed: () => onNext(context),
                  label: Text("Next"),
                  icon: Icon(Icons.arrow_forward),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  onNext(BuildContext context) async {
    final form = formKey.currentState!;
    if (form.saveAndValidate()) {
      final name = form.fields["name"]!.value as String;
      final participants = form.fields["participants"]!.value as int;
      final id = form.fields["id"]!.value as int;
      final threshold = form.fields["threshold"]!.value as int;
      final account = form.fields["account"]!.value as int;
      if (!await confirmFundingBalance(context, account)) return;
      if (!context.mounted) return;
      await setDkgParams(
        name: name,
        id: id,
        n: participants,
        t: threshold,
        fundingAccount: account,
        c: c,
      );
      if (!context.mounted) return;
      await GoRouter.of(context).push("/dkg2");
    }
  }
}

class DKGPage2 extends ConsumerStatefulWidget {
  const DKGPage2({super.key});

  @override
  ConsumerState<DKGPage2> createState() => DKGPage2State();
}

class DKGPage2State extends ConsumerState<DKGPage2> {
  late final c = coinContext.coin;
  final formKey = GlobalKey<FormBuilderState>();
  List<String> addresses = [];

  @override
  void initState() {
    super.initState();
    Future(() async {
      await initDkg(c: c);
      if (!mounted) return;
      final addresses = await getDkgAddresses(c: c);
      // The page may have been left while the setup was pending (#1605).
      if (!mounted) return;
      setState(() => this.addresses = addresses);
      final ready = await hasDkgAddresses(c: c);
      if (!mounted || !ready) return;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        GoRouter.of(context).pushReplacement("/dkg3");
      });
    });
  }

  @override
  Widget build(BuildContext context) {
    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();

    return Scaffold(
      appBar: AppBar(
        title: const Text("DKG Addresses"),
        actions: [
          IconButton(
            onPressed: () => onCancel(context, ref),
            icon: const Icon(Icons.cancel),
          ),
        ],
      ),
      body: SingleChildScrollView(
        child: Padding(
          padding: EdgeInsets.symmetric(horizontal: 16),
          child: FormBuilder(
            key: formKey,
            child: Column(
              children: [
                const FrostNotice.dkg(),
                ...addresses.asMap().entries.map((kv) {
                  final i = kv.key;
                  final address = kv.value;

                  return FormBuilderTextField(
                    name: "$i",
                    decoration: InputDecoration(
                      labelText: "Address for Participant #${i + 1}",
                    ),
                    initialValue: address,
                    validator: FormBuilderValidators.compose([
                      FormBuilderValidators.required(),
                      validMemoAddress,
                    ]),
                  );
                }),
                Gap(16),
                ElevatedButton.icon(
                  onPressed: () => onNext(context),
                  label: Text("Next"),
                  icon: Icon(Icons.arrow_forward),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  onNext(BuildContext context) async {
    final form = formKey.currentState!;
    if (form.saveAndValidate()) {
      for (var i = 0; i < addresses.length; i++) {
        final address = form.fields["$i"]!.value as String;
        await setDkgAddress(id: i + 1, address: address, c: c);
      }
      if (!context.mounted) return;
      await GoRouter.of(context).pushReplacement("/dkg3");
    }
  }
}

class DKGPage3 extends ConsumerStatefulWidget {
  const DKGPage3({super.key});

  @override
  ConsumerState<DKGPage3> createState() => DKGPage3State();
}

class DKGPage3State extends ConsumerState<DKGPage3> {
  late final c = coinContext.coin;
  // The protocol driver: one Rust task that syncs the funding and frost
  // accounts and advances the DKG on every new block, never twice at once.
  // It runs while this page is open; cancelling it on dispose stops it, and
  // a reopened page resumes where the session left off.
  final ProtocolDriver _driver = ProtocolDriver();
  StreamSubscription<ProtocolStatus>? _statuses;
  String message = "";
  int index = 0;
  bool finished = false;
  /// The last failed pass, until a pass succeeds.
  ProtocolFailure? failure;
  /// While waiting on the others: how many are in, of how many needed.
  String? progress;
  /// When the current status began, for how long the wait has lasted.
  DateTime waitingSince = DateTime.now();

  @override
  void initState() {
    super.initState();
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
      case ProtocolStatus_Dkg(:final field0):
        // A status is a pass that got somewhere: the failure line goes.
        if (failure != null) setState(() => failure = null);
        final before = message;
        _onDkg(field0);
        // A new phase: its wait starts now, and the progress of the last
        // one is over. A wait's progress arrives after its status, so it
        // is set again right after this, each pass, while the wait lasts.
        if (message != before) {
          setState(() {
            waitingSince = DateTime.now();
            progress = null;
          });
        }
      case ProtocolStatus_Sign():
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

  void _onDkg(DKGStatus s) {
    if (s is DKGStatus_PublishRound0Pkg) {
      setState(() {
        message = "Broadcasting participant keys";
        index = 0;
      });
    } else if (s is DKGStatus_WaitRound0Pkg) {
      setState(() {
        message = "Waiting for other participants to send their keys";
        index = 0;
      });
    } else if (s is DKGStatus_PublishRound1Pkg) {
      setState(() {
        message = "Broadcasting round 1 packages";
        index = 1;
      });
    } else if (s is DKGStatus_WaitRound1Pkg) {
      setState(() {
        message = "Waiting for other participants to send their round 1 packages";
        index = 1;
      });
    } else if (s is DKGStatus_PublishRound2Pkg) {
      setState(() {
        message = "Broadcasting round 2 packages";
        index = 2;
      });
    } else if (s is DKGStatus_WaitRound2Pkg) {
      setState(() {
        message = "Waiting for other participants to send their round 2 packages";
        index = 2;
      });
    } else if (s is DKGStatus_WaitingForFunds) {
      // The round's publish could not be funded. The protocol waits for
      // its own previous message to be mined before sending the next, so
      // this means the funding account is short; the next block retries.
      _shortFunds();
    } else if (s is DKGStatus_WaitProgress) {
      setState(() => progress = "${s.what}: ${s.have} of ${s.of}");
    } else if (s is DKGStatus_WaitOwnPublish) {
      setState(() => message = "Waiting for our last message to be mined");
    } else if (s is DKGStatus_Finalize) {
      setState(() {
        message = "Deriving the shared key";
        index = 3;
      });
    } else if (s is DKGStatus_SharedAddress) {
      final sharedUA = s.field0;
      ref.invalidate(getAccountsProvider);
      final first = !finished;
      setState(() {
        message = "The shared address is: $sharedUA";
        index = DKGSteps.done;
        finished = true;
      });
      // The end is easy to miss in a status line that has been changing
      // for a while: say it once, in a popup. The address stays on the
      // page, where it can be read and copied.
      if (first) {
        unawaited(showMessage(
          context,
          "The group's key is ready. Its shared address is on this page, and the group's account has been created.",
          title: "DKG completed",
          type: DialogType.success,
        ));
      }
    } else if (s is DKGStatus_VersionMismatch) {
      // Terminal: the group cannot agree on one address across builds.
      // The cancel button stays so the user can abandon this DKG.
      setState(() {
        message =
            "Participant ${s.peer} runs DKG version ${s.theirs}, this app "
            "runs version ${s.ours}. The group cannot derive one address. "
            "Update the app on every device, cancel, and start the DKG again.";
        index = 0;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return buildDKGPage(
      context,
      ref,
      index: index,
      finished: finished,
      driver: _driver,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          CopyableText(message, style: t.bodyLarge),
          if (progress != null) Text(waitLine(progress!, waitingSince), style: t.bodyMedium),
          if (failure != null) ProtocolFailureLine(failure!),
        ],
      ),
    );
  }
}

class DKGSteps extends StatelessWidget {
  /// One past the last step, for a DKG that produced the shared key: see
  /// [FrostSteps.done].
  static const done = 4;

  final int currentIndex;

  const DKGSteps({super.key, required this.currentIndex});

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
          title: "Round 1",
          icon: Icon(Icons.mail),
        ),
        EasyStep(
          title: "Round 2",
          icon: Icon(Icons.mail),
        ),
        EasyStep(
          title: "Finalize",
          icon: Icon(Icons.flag),
        ),
      ],
    );
  }
}

void onClose(BuildContext context) => GoRouter.of(context).go("/");

/// [driver] is the page's running driver, if it has one; without one no
/// pass can be running and the DKG is deleted directly.
void onCancel(BuildContext context, WidgetRef ref, {ProtocolDriver? driver}) async {
  final confirmed = await confirmDialog(
    context,
    title: "Cancel DKG",
    message: "Are you sure you want to cancel the DKG process?",
  );
  if (!confirmed || !context.mounted) return;
  final c = coinContext.coin;
  // The step in flight finishes first, which can take a while.
  final dialog = showLoadingDialog(context, "Cancelling…");
  try {
    await (driver ?? ProtocolDriver()).cancelDkg(c: c);
  } finally {
    dialog.dismiss();
  }
  if (!context.mounted) return;
  GoRouter.of(context).pop();
}
