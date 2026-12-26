import 'dart:async';

import 'package:awesome_dialog/awesome_dialog.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_form_builder/flutter_form_builder.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:gap/gap.dart';
import 'package:go_router/go_router.dart';

import 'package:zkool/main.dart';
import 'package:zkool/pages/sweep.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/api/frost.dart';
import 'package:zkool/src/rust/api/key.dart';
import 'package:zkool/src/rust/api/sync.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/error_display.dart';
import 'package:zkool/validators.dart';
import 'package:zkool/widgets/busy_gate.dart';
import 'package:zkool/widgets/frost_generation_select.dart';
import 'package:zkool/widgets/pool_select.dart';
import 'package:zkool/router.dart';

class NewAccountPage extends ConsumerStatefulWidget {
  const NewAccountPage({super.key});

  @override
  ConsumerState<NewAccountPage> createState() => NewAccountPageState();
}

class NewAccountPageState extends ConsumerState<NewAccountPage> with BusyGate {
  late var c = coinContext.coin;
  var name = "";
  var restore = false;
  var key = "";
  var isSeed = false;
  /// An Official Ledger app account: its viewing key comes from the device.
  var ledger = false;
  /// A seed phrase of the (removed) Zondax Ledger app: restored as a regular
  /// account with the Sapling key that app derives, so its funds can move.
  var zondaxSeed = false;

  int getPools() => ledger
      ? Pool.transparent.bit | Pool.ironwood.bit // T+I
      // Asked of the key itself: isSeed is only refreshed by a build.
      : zondaxSeed && isValidPhrase(phrase: key)
          ? Pool.transparent.bit | Pool.sapling.bit // T+S
          // A new account without a key yet gets a fresh seed, which has
          // every pool: offer them all, as the backend's default does.
          : key.isEmpty && !restore
              ? Pool.transparent.bit | Pool.sapling.bit | Pool.orchard.bit
              : getKeyPools(key: key, c: c);

  /// Start the pool choice over from what the key offers now. The form keeps
  /// the value of a field that is off screen, so a choice made for another
  /// key would otherwise be submitted with this one. Off screen the value is
  /// dropped: the field takes the key's pools when it next shows, and until
  /// then the backend applies its default.
  void _resetPools() {
    final pools = getPools();
    final form = formKey.currentState;
    final field = form?.fields["pools"];
    if (field != null && pools != 0) {
      field.didChange(pools);
    } else {
      form?.setInternalFieldValue<int>("pools", null);
    }
  }

  /// Run [change] in a setState, then reset the pool choice if the pools the
  /// key offers changed with it.
  void _setKeyState(VoidCallback change) {
    final before = getPools();
    setState(change);
    if (getPools() != before) _resetPools();
  }
  var isFvk = false;
  // A zkfrost member backup string: restored with the group's viewing key
  // into the legacy account, the ZIP 2005 one, or both (a bit mask, see
  // FrostGeneration). The default follows the generation the key matches.
  var isFrostBackup = false;
  var frostGenerations = FrostGeneration.zip2005.bit;
  var frostUfvk = "";
  var _showAdvanced = false;
  Uint8List? iconBytes;
  final formKey = GlobalKey<FormBuilderState>();

  @override
  Widget build(BuildContext context) {
    final pinlock = ref.watch(lifecycleProvider);
    if (pinlock.value ?? false) return PinLock();

    final ib = iconBytes;
    isSeed = isValidPhrase(phrase: key);
    isFvk = isValidFvk(fvk: key, c: c);
    isFrostBackup = isFrostBackupKey(key);
    final keyPools = getPools(); // 3 is T+S, 9 is T+Ironwood
    // Unknown (loading or offline) counts as not active.
    final ironwoodActive = ref.watch(ironwoodActiveProvider).value ?? false;
    // Orchard and Ironwood share one key: one segment, named after the pool
    // that receives. Pools the key lacks have no segment.
    final segments = sharedKeySegments(keyPools, ironwoodActive: ironwoodActive);

    return Scaffold(
      appBar: AppBar(
        title: const Text("New Account"),
        actions: [
          IconButton(onPressed: onFrost, tooltip: "Start Distributed Key Generation", icon: Icon(Icons.group)),
          IconButton(
            onPressed: onImport,
            tooltip: "Import an account from file",
            icon: Icon(Icons.file_open),
          ),
          IconButton(
            icon: const Icon(Icons.save),
            tooltip: "Save",
            onPressed: busy ? null : onSave,
          ),
        ],
      ),
      // While the key match or the save is pending, nothing on the page can
      // write the fields their result lands in (#1523).
      body: AbsorbPointer(
        absorbing: busy,
        child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12),
        child: SingleChildScrollView(
          child: FormBuilder(
            key: formKey,
            child: Column(
              children: [
                Gap(12),
                Text(
                  "Create a new wallet or restore an existing one",
                  textAlign: TextAlign.center,
                  style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                        color: Theme.of(context).colorScheme.onSurface.withAlpha(150),
                      ),
                ),
                Gap(20),
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(20),
                    child: Column(
                      children: [
                        Stack(
                          children: [
                            Tooltip(
                              message: "Upload a icon",
                              child: CircleAvatar(
                                radius: 60,
                                backgroundImage: ib != null ? Image.memory(ib).image : null,
                                child: ib == null ? Text(initials(name)) : null,
                              ),
                            ),
                            Positioned(
                              right: 0,
                              bottom: 0,
                              child: IconButton.filled(
                                onPressed: onEdit,
                                icon: Icon(Icons.edit),
                              ),
                            ),
                          ],
                        ),
                        Gap(16),
                        Tooltip(
                          message: "Enter a name that identifies this account",
                          child: FormBuilderTextField(
                            name: "name",
                            decoration: const InputDecoration(
                              labelText: "Account Name",
                              prefixIcon: Icon(Icons.person_outline),
                            ),
                            initialValue: name,
                            onChanged: (v) => setState(() => name = v!),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
                Gap(12),
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(20),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Tooltip(
                          message: "Check if you want to restore an existing account",
                          child: FormBuilderSwitch(
                            name: "restore",
                            title: Row(
                              children: [
                                SizedBox(width: 38, child: Icon(Icons.restore, size: 20)),
                                Gap(8),
                                const Text("Restore Account?"),
                              ],
                            ),
                            initialValue: restore,
                            onChanged: (v) => _setKeyState(() => restore = v ?? false),
                          ),
                        ),
                        if (restore) ...[
                          Gap(8),
                          Text(
                            "Enter your seed phrase, private key, or viewing key to restore",
                            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                  color: Theme.of(context).colorScheme.onSurface.withAlpha(120),
                                ),
                          ),
                          Gap(12),
                          Row(
                            children: [
                              Expanded(
                                child: Tooltip(
                                  message:
                                      "Seed phrase (12, 18, 21, 24 words), a Sapling secret key, a viewing key, a unified viewing key, a xpub/xprv transparent key or a BIP-38 key (starting with K or L)",
                                  child: FormBuilderTextField(
                                    name: "key",
                                    decoration: const InputDecoration(
                                      labelText: "Key (Seed Phrase, Private Key, or Viewing Key)",
                                      prefixIcon: Icon(Icons.key),
                                    ),
                                    validator: (s) => validKey(s, restore: restore && !ledger, c: c),
                                    initialValue: key,
                                    onChanged: (v) => _setKeyState(() => key = v!),
                                  ),
                                ),
                              ),
                              Gap(8),
                              Tooltip(
                                message: "Generate a new Seed Phrase",
                                child: IconButton.outlined(
                                  onPressed: onGenerate,
                                  icon: Icon(Icons.refresh),
                                ),
                              ),
                            ],
                          ),
                          if (isFrostBackup) ...[
                            Gap(12),
                            Tooltip(
                              message: "The FROST group's unified full viewing key, from any member's Viewing Keys page",
                              child: FormBuilderTextField(
                                name: "ufvk",
                                decoration: const InputDecoration(
                                  labelText: "Group Viewing Key",
                                  prefixIcon: Icon(Icons.group),
                                ),
                                validator: (s) => (s == null || s.isEmpty) ? "The group's viewing key is required" : null,
                                onChanged: (v) => frostUfvk = v ?? "",
                                // The match runs once editing completes, not on
                                // every keystroke (#1523).
                                onEditingComplete: onFrostUfvkChanged,
                              ),
                            ),
                            Gap(12),
                            Tooltip(
                              message: "Which account(s) to restore. A group upgraded from a legacy address has both; pick both to get the legacy funds back too",
                              child: InputDecorator(
                                decoration: InputDecoration(labelText: "Accounts to restore"),
                                child: Align(
                                  alignment: Alignment.centerRight,
                                  child: FrostGenerationSelect(
                                    initialValue: frostGenerations,
                                    onChanged: (v) => setState(() => frostGenerations = v),
                                  ),
                                ),
                              ),
                            ),
                          ],
                          Gap(12),
                          Tooltip(
                            message: "Block height when the wallet was created. Save synchronization time by skipping blocks before the birth height",
                            child: FormBuilderTextField(
                              name: "birth",
                              decoration: const InputDecoration(
                                labelText: "Birth Height",
                                helperText: birthHeightHelper,
                                helperMaxLines: 2,
                                prefixIcon: Icon(Icons.height),
                              ),
                              keyboardType: TextInputType.number,
                              inputFormatters: [
                                FilteringTextInputFormatter.digitsOnly,
                              ],
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
                Gap(12),
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(20),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        FormBuilderSwitch(
                          name: "advanced",
                          title: Row(
                            children: [
                              SizedBox(width: 38, child: Icon(Icons.tune, size: 20)),
                              Gap(8),
                              const Text("Advanced Options"),
                            ],
                          ),
                          initialValue: _showAdvanced,
                          onChanged: (v) => setState(() => _showAdvanced = v ?? false),
                        ),
                        if (_showAdvanced) ...[
                          Gap(8),
                          Text(
                            "Extra derivation and pool settings",
                            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                  color: Theme.of(context).colorScheme.onSurface.withAlpha(120),
                                ),
                          ),
                          Gap(12),
                          if (ledger)
                            Tooltip(
                              message: "Ledger accounts always use an internal address for the change",
                              child: SwitchListTile(
                                value: true,
                                onChanged: null,
                                contentPadding: EdgeInsets.zero,
                                title: const Text("Use Internal Change"),
                              ),
                            )
                          else if (isSeed || key.isEmpty)
                            Tooltip(
                              message: "Check if you want this account to use an internal address for the change like Zashi (ZIP 316)",
                              child: FormBuilderSwitch(
                                name: "useInternal",
                                initialValue: true,
                                title: const Text("Use Internal Change"),
                              ),
                            ),
                          if (restore) ...[
                            Gap(12),
                            if (isSeed && !ledger && !zondaxSeed)
                              Tooltip(
                                message: "An optional extra word/phrase added to the seed phrase (like in Trezor)",
                                child: FormBuilderTextField(
                                  name: "passphrase",
                                  decoration: const InputDecoration(
                                    labelText: "Extra Passphrase (optional)",
                                    prefixIcon: Icon(Icons.lock_outline),
                                  ),
                                ),
                              ),
                            Gap(12),
                            if (isSeed || ledger)
                              Tooltip(
                                message: "The derivation account index. Usually 0, but could be 1, 2, etc if you have additional accounts under the same seed",
                                child: FormBuilderTextField(
                                  name: "aindex",
                                  decoration: const InputDecoration(
                                    labelText: "Account Index",
                                    prefixIcon: Icon(Icons.tag),
                                  ),
                                  keyboardType: TextInputType.number,
                                  inputFormatters: [
                                    FilteringTextInputFormatter.digitsOnly,
                                  ],
                                ),
                              ),
                          ],
                          // Outside the restore block: a new account chooses
                          // its pools too.
                          Gap(12),
                          if (keyPools != 0)
                            Tooltip(
                              message: "Pools this account can receive funds",
                              child: InputDecorator(
                                decoration: InputDecoration(labelText: "Pools"),
                                child: Align(
                                  alignment: Alignment.centerRight,
                                  child: FormBuilderField<int>(
                                    name: "pools",
                                    initialValue: keyPools,
                                    // The field holds the bits account creation
                                    // reads; only the segments are renamed.
                                    builder: (field) => PoolSelect(
                                      enabled: segments,
                                      visible: segments,
                                      value: sharedKeySegments(field.value ?? keyPools, ironwoodActive: ironwoodActive),
                                      onChanged: (v) => field.didChange(sharedKeyBits(v, keyPools)),
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          if (restore) ...[
                            if (isSeed && !ledger) ...[
                              Gap(12),
                              Tooltip(
                                message: "The seed phrase of the Zondax Ledger app, which is no longer supported. "
                                    "Restores the Sapling key that app derives into a regular account, so its funds can be moved",
                                child: FormBuilderSwitch(
                                  name: "zondaxSeed",
                                  title: const Text("Zondax Ledger Seed (Sapling)"),
                                  initialValue: zondaxSeed,
                                  onChanged: (v) => _setKeyState(() => zondaxSeed = v ?? false),
                                ),
                              ),
                            ],
                            if (!(isSeed && zondaxSeed)) ...[
                              Gap(12),
                              FormBuilderSwitch(
                                name: "ledger",
                                title: Row(
                                  children: [
                                    SizedBox(width: 38, child: Icon(Icons.usb, size: 20)),
                                    Gap(8),
                                    const Text("H/W Ledger"),
                                  ],
                                ),
                                initialValue: ledger,
                                onChanged: (v) => _setKeyState(() => ledger = v ?? false),
                              ),
                            ],
                            if (ledger) ...[
                              if (isSeed) ...[
                                Gap(8),
                                Row(
                                  children: [
                                    Icon(Icons.warning_amber_rounded, size: 16, color: Colors.orange),
                                    Gap(4),
                                    Expanded(
                                      child: Text(
                                        "Official Ledger is discarded: its derivation is identical to a regular account, so this account will be created as a regular seed phrase account",
                                        style: TextStyle(color: Colors.orange, fontSize: 12),
                                      ),
                                    ),
                                  ],
                                ),
                              ],
                            ],
                          ],
                        ],
                      ],
                    ),
                  ),
                ),
                Gap(16),
              ],
            ),
          ),
        ),
      ),
      ),
    );
  }

  void onFrost() => GoRouter.of(context).push("/dkg1");

  void onGenerate() async {
    final seed = generateSeed();
    formKey.currentState!.fields["key"]!.didChange(seed);
  }

  // The save and the key match run under the page's gate: one at a time,
  // the page locked meanwhile, so neither can race the other (#1523).
  void onSave() => runExclusive(_save);

  Future<void> _save() async {
    if (formKey.currentState?.saveAndValidate() ?? false) {
      final currentHeight = await _currentHeight();
      if (!mounted) return;

      // Handle the save logic here
      final formData = formKey.currentState?.value;
      final String? name = formData?["name"];
      final bool? restore = formData?["restore"];
      final bool ledger = formData?["ledger"] as bool? ?? false;
      // 2 is the Official Ledger app; 1 restores a Zondax Ledger seed as a
      // regular account (the Zondax device itself is no longer supported).
      final hw = ledger ? 2 : (zondaxSeed && isSeed ? 1 : 0);
      final String? passphrase = formData?["passphrase"];
      final String? aindex = formData?["aindex"];
      final String? birth = formData?["birth"];
      if (isFrostBackup) {
        await onRestoreFrostBackup(name ?? "", formData?["ufvk"] as String? ?? "", birth);
        return;
      }
      // Without the toggle the key decides, so a value set before the key was
      // pasted does not count.
      final bool showsToggle = isSeed || key.isEmpty;
      final bool? toggled = formData?["useInternal"];
      final bool? useInternal = ledger ? true : (showsToggle ? toggled ?? true : null);
      final int? pools = formData!["pools"];

      final icon = iconBytes;

      final r = restore ?? false;
      // The birth of an account created without one. The tip when the
      // server answers; offline, a new account can fall back to the highest
      // height the wallet has synced to, since it received nothing before it
      // existed and that height is at or below the tip. A restore has no safe
      // default: its history may start anywhere. Never 1, which is a scan
      // from Sapling activation (#1473).
      var defaultBirth = currentHeight;
      if (birth == null && defaultBirth == null && !r) {
        defaultBirth = await _highestSyncedHeight();
        if (!mounted) return;
      }
      if (birth == null && defaultBirth == null) {
        await showException(
          context,
          "The current block height is unknown: the wallet is offline or the server did not answer. "
          "Enter a birth height to create the account.",
        );
        return;
      }
      if (r && birth == null) {
        // The restore is born at the tip: say what that means and where
        // the birth height can be changed afterwards (#1536).
        final confirmed = await confirmDialog(
          context,
          title: "No Birth Height",
          message: "Without a birth height the wallet syncs from the current block "
              "and funds received before today will not appear. "
              "You can set the birth height later in the account editor and resync. Continue?",
        );
        if (!confirmed) return;
      }

      // Rounded here too, not only in newAccount: the block time request
      // below would tell the server the exact height (#1787).
      final bh = roundBirthHeight(height: birth != null ? int.parse(birth) : defaultBirth!);
      AwesomeDialog? dialog;
      try {
        String message = "Please wait while we create the account";
        if (ledger && !isSeed) message += "\nConfirm on your Ledger device";
        if (!mounted) return;
        dialog = showLoadingDialog(context, message);
        final account = await newAccount(
            na: NewAccount(
              icon: icon,
              name: name ?? "",
              restore: r,
              key: key,
              passphrase: passphrase,
              aindex: int.parse(aindex ?? "0"),
              birth: bh,
              folder: "",
              pools: pools,
              useInternal: useInternal,
              internal: false,
              hw: hw,
            ),
            c: c,
          );
        dialog.dismiss();
        dialog = null;
        final settings = ref.read(appSettingsProvider).requireValue;
        try {
          // ignore errors since it's just caching
          if (!settings.offline) await cacheBlockTime(account: account, height: bh, c: c);
        } on AnyhowException catch (_) {}

        // Refresh the account list before switching selection, so the provider
        // graph never sees a selected id that the (stale) list can't resolve.
        ref.invalidate(getAccountsProvider);
        await ref.read(getAccountsProvider.future);

        await ref.read(selectedAccountIdProvider.notifier).set(account);

        if ((key.isNotEmpty && await hasTransparentPubKey(account: account, c: c)) || ledger) {
          if (mounted) await showTransparentScan(ref, context, account);
        }

        final seed = await getAccountSeed(account: account, c: c);
        if (seed != null && settings.vault) {
          await ref.read(vaultProvider.notifier).storeAccount(
                name: name ?? "",
                seed: seed.mnemonic,
                aindex: int.parse(aindex ?? "0"),
                useInternal: useInternal ?? true, // an account with a seed always has the toggle
                birthHeight: bh,
              );
        }
        if (mounted && key.isEmpty && seed != null) {
          await showSeed(context, seed.mnemonic);
        }
        ref.invalidate(getAccountsProvider);
        if (mounted && r && currentHeight != null) {
          final shouldSync = await confirmDialog(
            context,
            title: "Account Imported",
            message: "Account imported successfully. Would you like to synchronize it now?",
          );
          if (shouldSync && mounted) await _syncOnly([account]);
        }
        if (mounted) GoRouter.of(context).go(accountRoute("/", account));
      } on AnyhowException catch (e) {
        if (mounted) await showException(context, e.message);
        dialog?.dismiss();
      }
    }
  }

  /// The generation the pasted key matches is what to restore by default.
  /// The match runs under the page's gate (#1523): the page is locked while
  /// it is pending, so the result cannot land on a key typed in the
  /// meantime, and it is checked against the field before it is applied.
  void onFrostUfvkChanged() {
    final ufvk = frostUfvk.trim();
    if (ufvk.isEmpty) return;
    runExclusive(() async {
      try {
        final matched = await matchFrostBackup(backup: key.trim(), ufvk: ufvk, c: c);
        if (!mounted || frostUfvk.trim() != ufvk) return;
        setState(() => frostGenerations = matched >= 2 ? FrostGeneration.zip2005.bit : FrostGeneration.legacy.bit);
      } on AnyhowException catch (_) {
        // Not a key of this group, or not a key yet; the restore reports it.
      }
    });
  }

  /// The chain tip, fetched now. The cached value is only kept fresh by
  /// autosync, and stays null with autosync off or before its first poll
  /// (#1473). Null offline, or when the server does not answer.
  Future<int?> _currentHeight() async {
    try {
      return await ref.read(currentHeightProvider.notifier).fetch();
    } catch (e) {
      logger.w("Current height unavailable: $e");
      return ref.read(currentHeightProvider).value;
    }
  }

  /// The highest height any account of the wallet has synced to, or null in
  /// a wallet that has never synced.
  Future<int?> _highestSyncedHeight() async {
    final accounts = await ref.read(getAccountsProvider.future);
    int? highest;
    for (final a in accounts) {
      if (a.height > 0 && (highest == null || a.height > highest)) highest = a.height;
    }
    return highest;
  }

  /// Starts a sync of just the accounts this page created: the user said
  /// yes to syncing the new account, not to catching up every other one.
  /// The run fetches its own tip, as the sync button does.
  Future<void> _syncOnly(Iterable<int> ids) async {
    final wanted = ids.toSet();
    final accounts = (await ref.read(getAccountsProvider.future)).where((a) => wanted.contains(a.id)).toList();
    unawaited(ref.read(synchronizerProvider.notifier).startSynchronize(accounts));
  }

  Future<void> onRestoreFrostBackup(String name, String ufvk, String? birth) async {
    if (frostGenerations == 0) {
      await showException(context, "Select at least one account to restore");
      return;
    }
    AwesomeDialog? dialog;
    try {
      dialog = showLoadingDialog(context, "Please wait while we restore the FROST account");
      final restored = await restoreFrostBackup(
        name: name,
        backup: key.trim(),
        ufvk: ufvk.trim(),
        legacy: frostGenerations & FrostGeneration.legacy.bit != 0,
        zip2005: frostGenerations & FrostGeneration.zip2005.bit != 0,
        birth: birth != null ? int.parse(birth) : null,
        c: c,
      );
      dialog.dismiss();
      dialog = null;
      ref.invalidate(getAccountsProvider);
      await ref.read(getAccountsProvider.future);
      // The ZIP 2005 account when both were restored: it is the one to use.
      final account = restored.last.account;
      await ref.read(selectedAccountIdProvider.notifier).set(account);
      final currentHeight = await _currentHeight();
      if (mounted && currentHeight != null) {
        final shouldSync = await confirmDialog(
          context,
          title: "FROST Account Restored",
          message: "${restored.length == 2 ? "Both accounts were" : "The account was"} restored. "
              "Would you like to synchronize now?",
        );
        if (shouldSync && mounted) {
          await _syncOnly(restored.map((r) => r.account));
        }
      }
      if (mounted) GoRouter.of(context).go(accountRoute("/", account));
    } on AnyhowException catch (e) {
      dialog?.dismiss();
      if (mounted) await showException(context, e.message);
    }
  }

  void onEdit() async {
    final icon = await pickImage();
    if (icon != null) {
      final bytes = await icon.readAsBytes();
      setState(() => iconBytes = bytes);
    }
  }

  onImport() async {
    try {
      final data = await openFile(title: "Please select an encrypted account file for import");
      if (data == null) return;
      if (!mounted) return;
      final password = await inputPassword(
        context,
        title: "Import File",
        message: "File Password",
      );
      if (password != null) {
        final moved = await importAccount(passphrase: password, data: data, c: c);
        if (mounted) await showMessage(context, "Account imported successfully");
        if (moved) {
          showSnackbar("The account's current address was changed to the next valid one. Earlier addresses still work.");
        }
        ref.invalidate(getAccountsProvider);
      }
    } on AnyhowException catch (e) {
      logger.e(e);
      if (mounted) await showException(context, e.message);
    }
  }
}
