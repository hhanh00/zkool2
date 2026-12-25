import 'dart:async';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:collection/collection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:zkool/src/rust/api/coin.dart';
import 'package:zkool/main.dart';
import 'package:zkool/src/rust/api/db.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/error_display.dart';
import 'package:zkool/router.dart';
import 'package:zkool/widgets/privacy_choice.dart';
import 'package:zkool/widgets/whats_new.dart';

class SplashPage extends ConsumerStatefulWidget {
  const SplashPage({super.key});

  @override
  ConsumerState<SplashPage> createState() => SplashPageState();
}

class SplashPageState extends ConsumerState<SplashPage> {
  bool? openDatabaseSuccess;
  int? _restoredAccount;

  @override
  void initState() {
    super.initState();
    runLogListener();
    LifecycleWatcher.instance.init();
    Future(tryOpenDatabase);
  }

  @override
  Widget build(BuildContext context) {
    if (openDatabaseSuccess != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) async {
        if (!openDatabaseSuccess!)
          GoRouter.of(context).go('/database_manager');
        else {
          final account = _restoredAccount;
          if (account != null) {
            GoRouter.of(context).go(accountRoute("/", account));
          } else {
            GoRouter.of(context).go("/accounts");
          }
        }
      });
    }
    return Center(
      child: Image.asset(
        "misc/icon.png",
        width: 200,
      ),
    );
  }

  void tryOpenDatabase() async {
    String? password;
    // A fresh handle: the wallet's network comes from the wallet itself,
    // never from the one that was open before a switch.
    var c = Coin();
    final missing = await missingPreferredDatabase();
    if (missing != null) {
      // Opening the path would create an empty wallet under the old name.
      if (mounted) await showMessage(context, "Wallet '$missing' was not found", title: "Database Manager");
      if (mounted) setState(() => openDatabaseSuccess = false);
      return;
    }
    while (true) {
      final settings = await ref.read(appSettingsProvider.future);
      final dbName = settings.dbName;
      final dbFilepath = await getFullDatabasePath(dbName);
      logger.i("dbFilepath: $dbFilepath");
      try {
        c = await c.openDatabase(dbFilepath: dbFilepath, password: password);
        break;
      } catch (e) {
        logger.e(e);
        // On the first attempt (password is null, i.e. no password was provided),
        // skip the error dialog and go straight to the password prompt.
        // Only show the error dialog if the user already entered a password that was wrong.
        if (password != null && mounted) {
          await ErrorDialog.show(context, error: e);
        }
        password = await inputPassword(context, title: "Enter Database Password for $dbName", btnCancelText: "Database Manager");
        if (password == null) {
          setState(() => openDatabaseSuccess = false);
          return;
        }
      }
    }
    coinContext.set(coin: c);
    final hasDb = ref.read(hasDbProvider.notifier);
    hasDb.setHasDb();
    ref.invalidate(appSettingsProvider);
    // Restore persisted account ID from the Rust DB
    final savedIdStr = await getProp(key: "selected_account", c: c);
    final savedId = int.tryParse(savedIdStr ?? "") ?? 0;
    ref.read(selectedAccountIdProvider.notifier).set(savedId);
    ref.invalidate(getAccountsProvider);
    ref.invalidate(missingDetailsProvider);
    final accounts = await ref.read(getAccountsProvider.future);
    final account = accounts.firstWhereOrNull((a) => a.id == savedId);
    _restoredAccount = account?.id;
    final news = await whatsNewToOffer(hasAccounts: accounts.any((a) => !a.internal));
    ref.read(whatsNewOfferProvider.notifier).set(news);

    var settings = await ref.read(appSettingsProvider.future);
    if (accounts.isEmpty) {
      if (!mounted) return;
      // Before anything connects.
      if (await choosePrivacy(context, settings, c: c)) {
        ref.invalidate(appSettingsProvider);
        settings = await ref.read(appSettingsProvider.future);
      }
      if (!mounted) return;
    }
    if (settings.vault && !settings.offline) {
      // initialize the Vault via provider
      await ref.read(vaultProvider.future);
    }
    logger.i("LWD ${settings.lwd}, account ${account?.id}");
    c = withConnection(c, settings);
    coinContext.set(coin: c);
    ref.read(walletBackgroundProvider).open(settings);
    setState(() => openDatabaseSuccess = true);
  }
}

/// The wallet named by the `database` preference when its file is gone, for
/// instance renamed or deleted by another install sharing the preferences,
/// or the preferences restored without the files. Null when the file is there,
/// or when nothing is preferred yet: the first start creates the default
/// wallet, and the manager sets the preference once a wallet is picked.
Future<String?> missingPreferredDatabase() async {
  final prefs = SharedPreferencesAsync();
  final name = await prefs.getString("database");
  if (name == null) return null;
  final path = await getFullDatabasePath(name);
  return File(path).existsSync() ? null : name;
}
