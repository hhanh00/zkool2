import 'package:awesome_dialog/awesome_dialog.dart';
import 'package:flex_color_scheme/flex_color_scheme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_passkey_service/pigeons/messages.g.dart' show PasskeyException;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter/services.dart';
import 'package:flutter_form_builder/flutter_form_builder.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:form_builder_validators/form_builder_validators.dart';
import 'package:gap/gap.dart';
import 'package:go_router/go_router.dart';
import 'package:package_info_plus/package_info_plus.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:url_launcher/url_launcher.dart';

import 'package:zkool/router.dart';
import 'package:zkool/src/rust/api/details.dart';
import 'package:zkool/src/rust/api/init.dart';
import 'package:zkool/src/rust/api/sapling.dart';
import 'package:zkool/src/rust/api/account.dart';
import 'package:zkool/src/rust/net/pir.dart';
import 'package:zkool/store.dart';
import 'package:zkool/utils.dart';
import 'package:zkool/widgets/attention_banner.dart';
import 'package:zkool/widgets/connection_line.dart';
import 'package:zkool/widgets/learn_more.dart';
import 'package:zkool/widgets/privacy_choice.dart';
import 'package:zkool/widgets/error_display.dart';
import 'package:zkool/widgets/vault_account_picker.dart';
import 'package:zkool/widgets/whats_new.dart';
import 'package:zkool/vault.dart';
import 'package:zkool/main.dart';

class SettingsPage extends ConsumerStatefulWidget {
  /// Opens at the private transaction details.
  final bool showDetails;
  const SettingsPage({this.showDetails = false, super.key});

  @override
  ConsumerState<SettingsPage> createState() => SettingsPageState();
}

class SettingsPageState extends ConsumerState<SettingsPage> with RouteAware {
  AppSettings? settings;

  @override
  void initState() {
    super.initState();
    Future(() async {
      final settings = await ref.read(appSettingsProvider.future);
      setState(() => this.settings = settings);
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final route = ModalRoute.of(context);
    if (route is PageRoute) {
      routeObserver.subscribe(this, route);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (settings == null) return blank(context);
    return SettingsForm(
      settings!,
      showDetails: widget.showDetails,
      // Keep a snapshot of the latest edits; the changes are applied only
      // when leaving this page (see didPop), matching the sub-page pattern.
      onChanged: (settings) => this.settings = settings,
    );
  }

  @override
  void didPop() {
    super.didPop();
    final s = settings;
    if (s != null) {
      _save(ref.read(appSettingsProvider.notifier), s);
    }
  }

  /// The page is gone by the time the save runs, so a failure is reported
  /// through the app navigator, and the provider reloads what was actually
  /// stored rather than keeping the draft that was only half written (#1511).
  Future<void> _save(AppSettingsNotifier notifier, AppSettings s) async {
    try {
      await notifier.save(s);
    } catch (e) {
      showSnackbar("Settings were not saved: $e");
      notifier.reload();
    }
  }
}

class SettingsForm extends ConsumerStatefulWidget {
  final void Function(AppSettings) onChanged;
  final AppSettings settings; // original settings
  final bool showDetails;
  const SettingsForm(this.settings, {super.key, this.showDetails = false, required this.onChanged});
  @override
  ConsumerState<SettingsForm> createState() => SettingsFormState();
}

class SettingsFormState extends ConsumerState<SettingsForm> {
  final formKey = GlobalKey<FormBuilderState>();
  late AppSettings settings = widget.settings; // updated settings

  String dbFullPath = "";
  String versionString = "";
  bool saplingDownloaded = false;
  bool saplingDownloading = false;
  final _detailsKey = GlobalKey();

  @override
  void initState() {
    super.initState();
    if (widget.showDetails) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        final details = _detailsKey.currentContext;
        if (details != null) Scrollable.ensureVisible(details);
      });
    }
    _checkSaplingParams();
    Future(() async {
      dbFullPath = await getFullDatabasePath(settings.dbName);
      final packageInfo = await PackageInfo.fromPlatform();
      final version = packageInfo.version;
      final buildNumber = packageInfo.buildNumber;
      versionString = "$version+$buildNumber";
      setState(() {});
    });
  }

  void _checkSaplingParams() {
    final status = checkSaplingParams();
    saplingDownloaded = status.downloaded;
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    // The page stays usable while locked, but the controls that could
    // defeat the lock or reach seeds and the wallet file refuse input, and
    // a proxy credential is not readable (#1572).
    final locked = ref.watch(lifecycleProvider).value ?? false;

    return Scaffold(
      appBar: AppBar(
        title: Text("Settings"),
        actions: [
          Tooltip(
            message: "Open the App Log",
            child: IconButton(tooltip: "View Log", onPressed: () => onOpenLog(context), icon: Icon(Icons.description)),
          ),
          IconButton(tooltip: "Lock", onPressed: () => lockApp(ref), icon: Icon(Icons.lock)),
          IconButton(tooltip: "Theme", onPressed: onTheme, icon: Icon(Icons.palette)),
          IconButton(tooltip: "Database Manager", onPressed: locked ? null : onDatabaseManager, icon: Icon(Icons.folder)),
        ],
      ),
      body: SingleChildScrollView(
        child: FormBuilder(
          key: formKey,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(8, 0, 8, 8),
            child: Column(
              children: [
                Tooltip(
                  message: "The network of this database, chosen when it was created",
                  child: Padding(
                    padding: const EdgeInsets.symmetric(vertical: 12),
                    child: Row(
                      children: [
                        const Expanded(child: Text("Network")),
                        Text(networkLabelFor(settings.net)),
                      ],
                    ),
                  ),
                ),
                _presets(context),
                Tooltip(
                  message: "Whether the server is a light node or not",
                  child: FormBuilderSwitch(
                    name: "light",
                    title: Text("Light Node"),
                    initialValue: settings.isLightNode,
                    onChanged: onChangedIsLightNode,
                  ),
                ),
                Tooltip(
                  message: "Node server to connect to",
                  child: Row(
                    children: [
                      Expanded(
                        child: FormBuilderTextField(
                          name: "lwd",
                          decoration: InputDecoration(
                            labelText: "${settings.isLightNode ? 'Light' : 'Full'} Node Server",
                            errorText: serverTransportError(lwd: settings.lwd, transport: settings.transport),
                            errorMaxLines: 3,
                          ),
                          initialValue: settings.lwd,
                          onChanged: onChangedLWD,
                        ),
                      ),
                      IconButton(
                        tooltip: "Select from server list",
                        icon: const Icon(Icons.list),
                        onPressed: () async {
                          final choice = await GoRouter.of(context).push<ServerChoice>("/lwd_select");
                          if (choice != null) onSelectedServer(choice);
                        },
                      ),
                    ],
                  ),
                ),
                // The choices Private and Direct stand for.
                if (_isCustom) Column(key: const ValueKey("custom_connection"), children: _connection(context, locked: locked)),
                _fetchDetails(context),
                // Only Mainnet has a private details server.
                if (_isCustom && settings.net == "mainnet")
                  Column(key: const ValueKey("custom_private_details"), children: _privateDetails(context)),
                Tooltip(
                  message: "URL of the voting config source. The wallet fetches "
                      "and authenticates the static config, then the dynamic "
                      "config it points to, and caches the resolved result.",
                  child: Row(
                    children: [
                      Expanded(
                        child: FormBuilderTextField(
                          name: "voting_config_url",
                          decoration: const InputDecoration(
                            labelText: "Voting Config URL",
                            hintText: "https://…/voting-config.json",
                          ),
                          initialValue: settings.votingConfigUrl,
                          onChanged: onChangedVotingConfigUrl,
                        ),
                      ),
                    ],
                  ),
                ),
                Gap(16),
                Tooltip(
                  message: "Network fee per logical action, in zatoshis. Leave empty to follow the network schedule "
                      "(5000, then 1000 from the ZIP 2009 switch). A value lower than what nodes accept gets "
                      "transactions dropped.",
                  child: FormBuilderTextField(
                    name: "fee_per_action",
                    decoration: const InputDecoration(labelText: "Fee per action (zatoshis)", hintText: "automatic"),
                    initialValue: settings.feePerAction,
                    onChanged: onChangedFeePerAction,
                    validator: (v) => (v == null || v.isEmpty || (int.tryParse(v) ?? 0) > 0) ? null : "Must be a positive integer",
                    keyboardType: TextInputType.number,
                    inputFormatters: [FilteringTextInputFormatter.digitsOnly],
                  ),
                ),
                Gap(16),
                Tooltip(
                  message: "AutoSync interval in blocks, 0 for off. Accounts that are behind by more than this value will start synchronization",
                  child: FormBuilderTextField(
                    name: "autosync",
                    decoration: const InputDecoration(labelText: "AutoSync Interval"),
                    initialValue: settings.syncInterval,
                    onChanged: onChangedSyncInterval,
                    validator: FormBuilderValidators.integer(),
                    keyboardType: TextInputType.number,
                    inputFormatters: [FilteringTextInputFormatter.digitsOnly],
                  ),
                ),
                Gap(8),
                Tooltip(
                  message: "Ask for device pin when app opens",
                  child: Row(
                    children: [
                      Expanded(child: Text("Pin Lock")),
                      Switch(value: settings.needPin, onChanged: locked ? null : onPinLockChanged),
                    ],
                  ),
                ),
                Gap(8),
                Tooltip(
                  message: "Toggle offline mode",
                  child: FormBuilderSwitch(name: "offline", title: Text("Offline"), initialValue: settings.offline, onChanged: onOfflineChanged),
                ),
                Gap(8),
                Tooltip(
                  message: "Toggle auto update of market price",
                  child: FormBuilderSwitch(name: "fx", title: Text("Auto Fetch Market Price"), initialValue: settings.getFx, onChanged: onGetFxChanged),
                ),
                Gap(8),
                Tooltip(
                  message: "CoinGecko API Key. Register for an account on their website",
                  child: FormBuilderTextField(
                    name: "coingecko",
                    decoration: InputDecoration(
                      label: Text("CoinGecko API Key"),
                    ),
                    initialValue: settings.coingecko,
                    onChanged: onChangedCoingecko,
                  ),
                ),
                Gap(8),
                GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: onCurrency,
                  child: Row(
                    children: [
                      Expanded(child: Text("Currency")),
                      Text(settings.currency.toUpperCase()),
                      Icon(Icons.chevron_right),
                    ],
                  ),
                ),
                Gap(8),
                Tooltip(
                  message: "Block Explorer URL",
                  child: FormBuilderTextField(
                    name: "block_explorer",
                    decoration: InputDecoration(
                      label: Text("Block Explorer"),
                    ),
                    initialValue: settings.blockExplorer,
                    onChanged: onChangedBlockExplorer,
                  ),
                ),
                Gap(8),
                Tooltip(
                  message: "Use QR Codes for file transmission between devices",
                  child: Row(children: [
                    Expanded(child: Text("File Transmission via QR Codes")),
                    SizedBox(width: 40, child: IconButton(onPressed: onQR, icon: Icon(Icons.chevron_right)))
                  ]),
                ),
                Gap(8),
                if (settings.expertMode)
                  Row(
                    children: [
                      Expanded(child: Text("Cloud Vault")),
                      Switch(value: settings.vault, onChanged: locked ? null : onChangedVault),
                    ],
                  ),
                if (settings.expertMode && settings.vault)
                  Row(children: [
                    Expanded(child: Text("Recover Accounts from Vault")),
                    SizedBox(
                      width: 40,
                      child: IconButton(
                        onPressed: locked ? null : onVaultRecover,
                        icon: Icon(Icons.chevron_right),
                      ),
                    ),
                  ]),
                if (settings.expertMode && settings.vault)
                  Row(children: [
                    Expanded(child: Text("Compress Vault")),
                    SizedBox(
                      width: 40,
                      child: IconButton(
                        onPressed: locked ? null : onVaultCompress,
                        icon: Icon(Icons.auto_fix_high),
                      ),
                    ),
                  ]),
                Gap(8),
                Tooltip(
                  message: "Sapling proving parameters (required for shielded transactions). "
                      "They download automatically on first use (~49 MB).",
                  child: Row(children: [
                    Expanded(child: Text("Sapling Parameters")),
                    if (saplingDownloaded)
                      Row(mainAxisSize: MainAxisSize.min, children: [
                        Icon(Icons.check_circle, color: Colors.green, size: 20),
                        Gap(4),
                        Text("Downloaded", style: TextStyle(color: Colors.green)),
                      ])
                    else ...[
                      Text("Not Downloaded", style: TextStyle(color: Colors.orange.shade700)),
                      Gap(8),
                      if (saplingDownloading)
                        SizedBox(
                          width: 20,
                          height: 20,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      else
                        IconButton(
                          tooltip: "Download Sapling Parameters",
                          icon: Icon(Icons.download),
                          onPressed: onDownloadSaplingParams,
                        ),
                    ],
                  ]),
                ),
                Gap(8),
                Tooltip(
                  message: "Install and manage memo parsing plugins",
                  child: Row(children: [
                    Expanded(child: Text("Plugin Manager")),
                    SizedBox(width: 40, child: IconButton(onPressed: () => GoRouter.of(context).push("/settings/plugins"), icon: Icon(Icons.extension))),
                  ]),
                ),
                Gap(8),
                Tooltip(
                  message: "Show the latest news again the next time the wallet opens",
                  child: Row(children: [
                    Expanded(child: Text("What's New")),
                    TextButton(onPressed: onResetWhatsNew, child: Text("Reset")),
                  ]),
                ),
                Gap(16),
                CopyableText(dbFullPath, style: t.bodySmall),
                Gap(8),
                GestureDetector(
                  onLongPress: () async {
                    final prefs = SharedPreferencesAsync();
                    final newExpertMode = !settings.expertMode;
                    await prefs.setBool("expert_mode", newExpertMode);
                    setExpertMode(enabled: newExpertMode);
                    setState(() {
                      settings = settings.copyWith(expertMode: newExpertMode);
                      widget.onChanged(settings);
                    });
                  },
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      Text(versionString),
                      if (settings.expertMode) ...[
                        Gap(8),
                        Text("expert", style: t.bodySmall?.copyWith(color: Colors.grey)),
                      ],
                    ],
                  ),
                ),
                Gap(8),
                const MarketChartAttribution(),
              ],
            ),
          ),
        ),
      ),
    );
  }

  void onOpenLog(BuildContext context) async {
    await GoRouter.of(context).push("/log");
  }

  void onChangedDatabaseName(String? value) async {
    if (value == null) return;
    setState(() {
      settings = settings.copyWith(dbName: value);
      widget.onChanged(settings);
    });
  }

  void onChangedLWD(String? value) async {
    if (value == null) return;
    setState(() {
      settings = settings.copyWith(
        lwd: value,
        transport: transportForServer(lwd: value, transport: settings.transport),
      );
      widget.onChanged(settings);
    });
  }

  /// A pick from the server list: the URL and the transport it implies go
  /// into the draft together and are saved when the user leaves the page,
  /// like every other setting. The list page itself changes nothing.
  void onSelectedServer(ServerChoice choice) {
    final fields = formKey.currentState!.fields;
    fields["light"]!.didChange(true);
    fields["lwd"]!.didChange(choice.url);
    setState(() {
      settings = choice.applyTo(settings);
      widget.onChanged(settings);
    });
  }

  void onChangedCoingecko(String? value) async {
    if (value == null) return;
    setState(() {
      settings = settings.copyWith(coingecko: value);
      widget.onChanged(settings);
    });
  }

  void onChangedBlockExplorer(String? value) async {
    if (value == null) return;
    setState(() {
      settings = settings.copyWith(blockExplorer: value);
      widget.onChanged(settings);
    });
  }

  onChangedIsLightNode(bool? value) async {
    if (value == null) return;
    setState(() {
      settings = settings.copyWith(isLightNode: value);
      widget.onChanged(settings);
    });
  }

  void onChangedProxy(String? value) async {
    if (value == null) return;
    setState(() {
      settings = settings.copyWith(proxy: value);
      widget.onChanged(settings);
    });
  }

  /// The preset the settings amount to; null for Custom. Worked out, never
  /// stored.
  PrivacyPreset? get _preset => PrivacyPreset.of(settings);

  /// Custom was picked, or the page opened on it or on one of its controls:
  /// they stay on screen, whatever they are set to, until a preset is picked.
  late bool _customPicked = widget.showDetails || _preset == null;
  bool get _isCustom => _customPicked || _preset == null;

  void onChangedPreset(Set<PrivacyPreset?> selection) {
    final preset = selection.first;
    setState(() {
      _customPicked = preset == null;
      if (preset == null) return; // the controls show, and nothing changes
      settings = preset.applyTo(settings);
      // The address is hidden: one that would be refused can't stay behind.
      final details = settings.privateDetails;
      if (privateDetailsServerError(server: details.server) != null) {
        final server = widget.settings.privateDetails.server;
        settings = settings.copyWith(privateDetails: PrivateDetails(mode: details.mode, server: server));
      }
      widget.onChanged(settings);
    });
  }

  Widget _presets(BuildContext context) {
    final preset = _isCustom ? null : _preset;
    return Tooltip(
      message: "How this wallet connects, and what the server can learn from it",
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 8),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            FittedBox(
              fit: BoxFit.scaleDown,
              alignment: Alignment.centerLeft,
              child: SegmentedButton<PrivacyPreset?>(
                key: const ValueKey("privacy_preset"),
                segments: [
                  for (final preset in PrivacyPreset.values) ButtonSegment(value: preset, label: Text(preset.label)),
                  const ButtonSegment(value: null, label: Text("Custom")),
                ],
                selected: {preset},
                onSelectionChanged: onChangedPreset,
              ),
            ),
            if (preset != null) ...[
              const Gap(8),
              Text(preset.explanation(mainnet: settings.net == "mainnet")),
              PrivacyPreset.learnMore(mainnet: settings.net == "mainnet"),
            ],
          ],
        ),
      ),
    );
  }

  /// What the presets set, one by one.
  List<Widget> _connection(BuildContext context, {required bool locked}) => [
    Padding(
      padding: const EdgeInsets.symmetric(vertical: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const Text("Connection type"),
          const Gap(8),
          FittedBox(
            fit: BoxFit.scaleDown,
            alignment: Alignment.centerLeft,
            child: SegmentedButton<int>(
              segments: const [
                ButtonSegment(value: 0, label: Text("Direct")),
                ButtonSegment(value: 1, label: Text("Tor")),
                ButtonSegment(value: 2, label: Text("Nym")),
                ButtonSegment(value: 3, label: Text("Proxy")),
              ],
              selected: {settings.transport},
              onSelectionChanged: onChangedTransport,
            ),
          ),
          const Gap(8),
          Text(
            switch (settings.transport) {
              0 => "The server sees your IP address.",
              1 => "Hides your IP address from the server. Slower.",
              nymTransport => "Hides your IP address from the server. Slowest.",
              3 => "The server sees the proxy's address. The proxy sees yours.",
              final other => throw StateError("unknown transport $other"),
            },
          ),
          if (settings.transport == nymTransport) const AttentionBanner(nymWarning),
          if (settings.transport == 3)
            FormBuilderTextField(
              // It comes and goes, like the private details server.
              key: const ValueKey("proxy"),
              name: "proxy",
              decoration: const InputDecoration(
                labelText: "HTTP / SOCKS5 Proxy",
                hintText: "socks5h://127.0.0.1:9050",
                helperText: "socks5://, socks5h://, http:// or https://",
              ),
              initialValue: settings.proxy,
              enabled: !locked,
              obscureText: locked,
              onChanged: onChangedProxy,
            ),
          const LearnMore(
            title: "Connection type",
            sections: [
              (title: "Direct", points: ["Connects straight to the server. It can see your IP address."]),
              (
                title: "Tor",
                points: [
                  "Connects through the Tor client built into the wallet. The server can't see your IP address. "
                      "Connecting takes longer, especially the first time.",
                ],
              ),
              (
                title: "Nym",
                points: [
                  "Connects through the Nym mixnet. The server can't see your IP address. Nym support is experimental "
                      "and currently has low performance: requests time out, and a sync can stop before it is done.",
                ],
              ),
              (
                title: "Proxy",
                points: ["Connects through your own proxy. The server sees the proxy's address, and the proxy sees yours."],
              ),
              (
                title: "Server addresses",
                points: [
                  "An .onion address only works through Tor, and a nym:// address only through Nym. Traffic to them "
                      "never leaves that network. The wallet does not connect to them any other way.",
                ],
              ),
            ],
          ),
        ],
      ),
    ),
      ];

  /// When the details are fetched; [_privateDetails] is how.
  Widget _fetchDetails(BuildContext context) => Tooltip(
        key: _detailsKey,
        message: "When the wallet fetches the memo, recipient and fee of your transactions",
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const Text("Fetch transaction details"),
              const Gap(8),
              FittedBox(
                fit: BoxFit.scaleDown,
                alignment: Alignment.centerLeft,
                child: SegmentedButton<bool>(
                  key: const ValueKey("manual_details"),
                  segments: const [
                    ButtonSegment(value: false, label: Text("Automatic")),
                    ButtonSegment(value: true, label: Text("Manual")),
                  ],
                  selected: {settings.manualDetails},
                  onSelectionChanged: onChangedManualDetails,
                ),
              ),
              const Gap(8),
              Text(
                settings.manualDetails
                    ? "Memos, recipients and fees stay missing until you fetch them."
                    : "Fetched after each sync, including any still missing.",
              ),
            ],
          ),
        ),
      );

  void onChangedManualDetails(Set<bool> selection) {
    setState(() {
      settings = settings.copyWith(manualDetails: selection.first);
      widget.onChanged(settings);
    });
  }

  List<Widget> _privateDetails(BuildContext context) {
    final details = settings.privateDetails;
    final explanation = switch (details.mode) {
      PirMode.off => "The server can tell which transactions and transparent addresses are yours.",
      PirMode.whenPossible => "Looked up privately when it can be. The server can tell the rest are yours.",
      PirMode.always => "Looked up privately. Never falls back to a public lookup.",
    };
    return [
      Tooltip(
        message: "How the wallet fetches the memo, recipient and fee of your transactions, and the history of your transparent addresses",
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const Text("Private transaction details"),
              const Gap(8),
              FittedBox(
                fit: BoxFit.scaleDown,
                alignment: Alignment.centerLeft,
                child: SegmentedButton<PirMode>(
                  segments: const [
                    ButtonSegment(value: PirMode.off, label: Text("Off")),
                    ButtonSegment(value: PirMode.whenPossible, label: Text("When possible")),
                    ButtonSegment(value: PirMode.always, label: Text("Always")),
                  ],
                  selected: {details.mode},
                  onSelectionChanged: onChangedDetailsMode,
                ),
              ),
              const Gap(8),
              Text(explanation),
              const LearnMore(
                title: "Private transaction details",
                sections: [
                  (
                    title: "What is looked up",
                    points: ["The memo, recipient and fee of your transactions, and the history of your transparent addresses."],
                  ),
                  (
                    title: "Off",
                    points: [
                      "The server is asked for each transaction by its id and for each transparent address's history, "
                          "so it can tell which ones are yours.",
                    ],
                  ),
                  (
                    title: "When possible",
                    points: [
                      "Lookups don't reveal which ones are yours.",
                      "Sapling and Orchard payment details can't be looked up privately, so they are requested by id.",
                      "If the private lookup of your transparent addresses fails, the sync stops and asks you before a public one.",
                      "A transparent payment whose recipients can't all be looked up waits for you to fetch it.",
                    ],
                  ),
                  (
                    title: "Always",
                    points: [
                      "Lookups don't reveal which ones are yours.",
                      "Sapling and Orchard payments stay without details until you fetch them yourself.",
                      "If the private lookup of your transparent addresses fails, the sync stops with an error.",
                    ],
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
      if (details.mode != PirMode.off)
        Tooltip(
          // It comes and goes: without a key, the field below would be taken
          // for it and rebuilt.
          key: const ValueKey("private_details_server"),
          message: "The server that answers the private lookups. Leave empty for the default one",
          child: FormBuilderTextField(
            name: "private_details_server",
            decoration: const InputDecoration(
              labelText: "Private details server",
              hintText: "https://rpc.fastz.cash",
              // The hint is the server in use when the field is empty.
              floatingLabelBehavior: FloatingLabelBehavior.always,
            ),
            initialValue: details.server,
            autovalidateMode: AutovalidateMode.onUserInteraction,
            validator: (v) => privateDetailsServerError(server: v ?? ""),
            onChanged: onChangedDetailsServer,
          ),
        ),
    ];
  }

  void onChangedDetailsMode(Set<PirMode> selection) {
    final mode = selection.first;
    var server = settings.privateDetails.server;
    // Off hides the address: one that would be refused can't stay behind it,
    // and have Off refused as well.
    if (mode == PirMode.off && privateDetailsServerError(server: server) != null) {
      server = widget.settings.privateDetails.server;
    }
    _setPrivateDetails(PrivateDetails(mode: mode, server: server));
  }

  void onChangedDetailsServer(String? value) {
    _setPrivateDetails(PrivateDetails(mode: settings.privateDetails.mode, server: value?.trim() ?? ""));
  }

  void _setPrivateDetails(PrivateDetails details) {
    setState(() {
      settings = settings.copyWith(privateDetails: details);
      widget.onChanged(settings);
    });
  }

  void onChangedVotingConfigUrl(String? value) async {
    if (value == null) return;
    setState(() {
      settings = settings.copyWith(votingConfigUrl: value);
      widget.onChanged(settings);
    });
  }

  void onChangedTransport(Set<int> selection) {
    setState(() {
      settings = settings.copyWith(transport: selection.first);
      widget.onChanged(settings);
    });
  }

  onTheme() async {
    await GoRouter.of(context).push("/settings/theme", extra: ((String, bool) v) {
      final (paletteName, darkMode) = v;
      setState(() {
        settings = settings.copyWith(paletteName: paletteName, darkMode: darkMode);
        widget.onChanged(settings);
      });
    });
  }

  onCurrency() async {
    await GoRouter.of(context).push("/settings/currency", extra: (String newCurrency) {
      setState(() {
        settings = settings.copyWith(currency: newCurrency);
        widget.onChanged(settings);
      });
    });
  }

  onQR() async {
    await GoRouter.of(context).push("/settings/qr", extra: (QRSettings qrSettings) {
      setState(() {
        settings = settings.copyWith(qrSettings: qrSettings);
        widget.onChanged(settings);
      });
    });
  }

  onPinLockChanged(bool? value) async {
    if (value == null) return;
    final authenticated = await onUnlock(ref);
    if (!authenticated) return;
    setState(() {
      settings = settings.copyWith(needPin: value);
      widget.onChanged(settings);
    });
  }

  onOfflineChanged(bool? value) async {
    if (value == null) return;
    setState(() {
      settings = settings.copyWith(offline: value);
      widget.onChanged(settings);
    });
  }

  onGetFxChanged(bool? value) async {
    if (value == null) return;
    setState(() {
      settings = settings.copyWith(getFx: value);
      widget.onChanged(settings);
    });
  }

  onChangedVault(bool? value) async {
    if (value == null) return;
    final authenticated = await onUnlock(ref);
    if (!authenticated) return;
    if (value) {
      // Vault is activating...
      final tt = Theme.of(context).textTheme;
      // Ask for confirmation from the user
      final confirmed = await confirmDialog(context,
          title: "",
          message: "",
          body: Padding(
            padding: EdgeInsetsGeometry.all(8),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Center(child: Text("Enable Vault", style: tt.titleMedium)),
                const Gap(16),
                Divider(),
                const Gap(16),
                Text("Your vault keys will be stored securely in the Cloud:", style: tt.bodyMedium),
                const Gap(16),
                Row(
                  children: [
                    Icon(Icons.lock_outline, size: 18, color: Colors.green.shade700),
                    const Gap(8),
                    Text("End-to-end encrypted", style: tt.titleSmall?.copyWith(color: Colors.green.shade700)),
                  ],
                ),
                const Gap(4),
                Text("Your account keys are encrypted. Only you can decrypt them.", style: tt.bodySmall),
                const Gap(12),
                Row(
                  children: [
                    Icon(Icons.cloud_outlined, size: 18, color: Colors.blue.shade700),
                    const Gap(8),
                    Text("Google Drive (app data only)", style: tt.titleSmall?.copyWith(color: Colors.blue.shade700)),
                  ],
                ),
                const Gap(4),
                Text("Backups go to app-specific storage — not your entire Drive.", style: tt.bodySmall),
                if (passkeySupported) ...[
                  const Gap(12),
                  Row(
                    children: [
                      Icon(Icons.fingerprint, size: 18, color: Colors.orange.shade700),
                      const Gap(8),
                      Text("Biometric protection", style: tt.titleSmall?.copyWith(color: Colors.orange.shade700)),
                    ],
                  ),
                  const Gap(4),
                  Text("Face ID / Touch ID protects your vault on this device.", style: tt.bodySmall),
                ],
              ],
            ),
          ));

      try {
        if (!confirmed) return;

        final vault = ref.read(vaultProvider.notifier);
        // Always show the Google account picker when enabling the vault.
        // The OS caches credentials so app restart still works silently.
        await (await ref.read(vaultProvider.future)).signIn(silent: false);
        // newVault is true iff there is a local master file
        final newVault = !(await vault.hasVault());
        logger.i("[Vault] enable: newVault=$newVault");

        String? password;
        if (newVault) {
          if (!mounted) return;
          // no vault at all, create a new one. Ask for the master password MP
          final p = await inputPassword(context, title: "Create Vault Password", repeated: true, required: true);
          if (p == null) return;
          password = p; // now we have MP
          try {
            logger.i("[Vault] enable: initializing new vault");
            await vault.initialize(password);
          } catch (e) {
            logger.e("[Vault] enable: initialization failed: $e");
            await vault.deleteLocalVault(); // revert the creation of the vault
            if (mounted) await ErrorDialog.show(context, error: e);
            return;
          }
        }

        if (passkeySupported) {
          logger.i("[Vault] enable: starting passkey authentication flow");
          Uint8List? prf;
          bool needsDeviceRegistration = true;

          // Always show the picker - let user select a key (including remote via QR)
          try {
            logger.i("[Vault] enable: showing passkey picker");
            prf = await authenticatePasskey();
            logger.i("[Vault] enable: got PRF from passkey, verifying against vault");

            // Verify the PRF can decrypt the vault
            if (!newVault) {
              try {
                final vaultBytes = await vault.downloadVaultBytes();
                await vault.recoverWithPrf(vaultBytes: vaultBytes, prf: prf);
                logger.i("[Vault] enable: passkey PRF verified OK, vault decrypted successfully");
                needsDeviceRegistration = false;
              } catch (e) {
                logger.w("[Vault] enable: passkey PRF cannot decrypt vault: $e, proceeding without passkey registration");
                needsDeviceRegistration = false;
              }
            }
          } on PasskeyException catch (e) {
            logger.i("[Vault] enable: passkey picker cancelled or failed (${e.errorType}): ${e.message}");
            // User cancelled or error - offer to register a new key
            if (!mounted) return;

            final registerNewKey = await confirmDialog(
              context,
              title: "Register New Passkey?",
              message: "No passkey was selected. Would you like to register a new passkey for this vault?",
            );

            if (!registerNewKey) {
              logger.i("[Vault] enable: user declined to register new key, proceeding without passkey registration");
              needsDeviceRegistration = false;
            }

            // Prompt for Master Password before allowing registration
            if (!mounted) return;
            final p = await inputPassword(context, title: "Master Password Required", required: true);
            if (p == null) return;
            password = p;

            // Register new passkey
            logger.i("[Vault] enable: registering new passkey");
            final registration = await registerPasskey();
            if (registration == null) {
              logger.i("[Vault] enable: passkey registration returned null (already exists?)");
              if (!newVault) {
                // Try to authenticate with existing passkey
                prf = await authenticatePasskey();
                final vaultBytes = await vault.downloadVaultBytes();
                await vault.recoverWithPrf(vaultBytes: vaultBytes, prf: prf);
                needsDeviceRegistration = false;
              }
            } else {
              prf = await authenticatePasskey();
              logger.i("[Vault] enable: new passkey registered and authenticated");
            }
          }

          if (needsDeviceRegistration) {
            if (password == null) {
              if (!mounted) return;
              final p = await inputPassword(context, title: "Vault Password", required: true);
              if (p == null) return;
              password = p;
            }
            prf ??= await authenticatePasskey();
            logger.i("[Vault] enable: registering device with PRF");
            await vault.registerDevice(password: password, prf: prf);
          }
        } else {
          logger.i("[Vault] enable: passkey not supported on this platform, skipping device registration");
        }

        if (!mounted) return;
        await showMessage(context, "Vault activated");
      } on AnyhowException catch (e) {
        if (mounted) await showException(context, e.message);
        return;
      } on PasskeyException catch (e) {
        logger.e("[Vault] enable: passkey error (${e.errorType}): ${e.message}");
        if (mounted) await showException(context, "Passkey error: ${e.message}");
        return;
      }
    } else {
      // Vault is deactivating: sign out of Google so the next enable
      // shows the account picker (allows switching to a different user).
      try {
        await ref.read(vaultProvider.notifier).signOut();
      } catch (e) {
        logger.w("[Vault] disable: signOut failed: $e");
      }
    }
    setState(() {
      settings = settings.copyWith(vault: value);
      widget.onChanged(settings);
    });
  }

  void onVaultRecover() async {
    // 1. Try passkey first - always show picker explicitly (local & remote)
    Uint8List? prf;
    if (passkeySupported) {
      try {
        logger.i("[Recover] step 1: showing passkey picker");
        prf = await authenticatePasskey();
        logger.i("[Recover] step 1: got PRF from passkey");
      } on PasskeyException catch (e) {
        logger.i("[Recover] step 1: passkey cancelled or failed (${e.errorType}), falling back to master password");
        // Passkey cancelled or failed - will fall back to master password below
      }
    }

    // Show loading spinner during async operations (download + PRF recovery)
    AwesomeDialog? loadingDialog;
    if (mounted) loadingDialog = showLoadingDialog(context, "Recovering vault...");

    // 2. Download vault bytes once
    Uint8List vaultBytes;
    try {
      logger.i("[Recover] step 2: downloading vault bytes");
      vaultBytes = await ref.read(vaultProvider.notifier).downloadVaultBytes();
      logger.i("[Recover] step 2: downloaded ${vaultBytes.length} bytes");
    } on AnyhowException catch (e) {
      logger.e("[Recover] step 2: download failed: $e");
      loadingDialog?.dismiss();
      if (mounted) await showException(context, e.message);
      return;
    } catch (e) {
      logger.e("[Recover] step 2: download failed: $e");
      loadingDialog?.dismiss();
      if (mounted) await ErrorDialog.show(context, error: e);
      return;
    }

    // 3. Try PRF recovery
    List? recovered;
    if (prf != null) {
      try {
        logger.i("[Recover] step 3: trying PRF recovery");
        recovered = await ref.read(vaultProvider.notifier).recoverWithPrf(vaultBytes: vaultBytes, prf: prf);
        logger.i('[Recover] step 3: PRF recovery succeeded, ${recovered.length} accounts');
      } catch (e) {
        // PRF recovery failed, fall through to password
        logger.i('[Recover] step 3: PRF recovery failed: $e');
      }
    }

    // 4. Fall back to password recovery
    String? masterPassword;
    bool recoveredViaPassword = false;
    if (recovered == null) {
      loadingDialog?.dismiss();
      logger.i("[Recover] step 4: prompting for password");
      if (!mounted) return;
      masterPassword = await inputPassword(context, title: "Vault Password", required: true);
      if (masterPassword == null) return;
      // Show spinner for the password decryption step
      if (mounted) loadingDialog = showLoadingDialog(context, "Decrypting accounts...");
      try {
        logger.i("[Recover] step 4: recovering with password");
        recovered = await ref.read(vaultProvider.notifier).recoverVault(vaultBytes: vaultBytes, masterPassword: masterPassword);
        logger.i("[Recover] step 4: recovered ${recovered.length} accounts");
        recoveredViaPassword = true;
      } on AnyhowException catch (e) {
        logger.e("[Recover] step 4: password recovery failed: $e");
        loadingDialog?.dismiss();
        if (mounted) await showException(context, e.message);
        return;
      }
    }

    loadingDialog?.dismiss();

    if (!mounted) return;
    final existingAccounts = await ref.read(getAccountsProvider.future);

    // Show account picker — let user choose which accounts to restore
    final selected = await showVaultAccountPicker(
      context,
      accounts: recovered.cast<RestoredAccount>(),
    );
    if (selected == null || selected.isEmpty) return;

    final coin = coinContext.coin;
    final ctx = context;
    AwesomeDialog? dialog;
    try {
      dialog = showLoadingDialog(ctx, "Importing ${selected.length} account(s)...");
      for (final ra in selected) {
        // find existing account matching seed + aindex
        final match = existingAccounts.where((a) => a.seed == ra.seed && a.aindex == ra.aindex).firstOrNull;
        if (match != null) {
          // seed exists — only update name and birth height
          await updateAccount(
            update: AccountUpdate(
              coin: coin.coin,
              id: match.id,
              name: ra.name,
              birth: ra.birthHeight,
              folder: match.folder.id,
            ),
            c: coin,
          );
        } else {
          // create new account from seed
          await newAccount(
            na: NewAccount(
              name: ra.name,
              restore: true,
              key: ra.seed,
              aindex: ra.aindex,
              birth: ra.birthHeight,
              folder: "",
              useInternal: ra.useInternal,
              internal: false,
              hw: 0,
            ),
            c: coin,
          );
        }
      }
      ref.invalidate(getAccountsProvider);
      dialog.dismiss();

      // 5. If recovered via password, offer to register a passkey for this device
      if (recoveredViaPassword && passkeySupported && mounted) {
        final registerKey = await confirmDialog(
          context,
          title: "Register Passkey?",
          message: "Do you want to register a passkey for this device so you can recover without a password next time?",
        );
        if (registerKey && mounted) {
          try {
            final registration = await registerPasskey();
            Uint8List? prf;
            if (registration == null) {
              // Passkey already exists, just authenticate
              prf = await authenticatePasskey();
            } else {
              prf = await authenticatePasskey();
            }
            if (mounted) {
              await ref.read(vaultProvider.notifier).registerDevice(
                    password: masterPassword!,
                    prf: prf,
                  );
            }
          } catch (e) {
            logger.w("[Recover] passkey registration failed: $e");
          }
        }
      }

      if (mounted) await showMessage(context, "Vault recovery completed");
    } on AnyhowException catch (e) {
      dialog?.dismiss();
      if (mounted) await showException(context, e.message);
    }
  }

  void onVaultCompress() async {
    final authenticated = await onUnlock(ref);
    if (!authenticated) return;
    if (!mounted) return;

    // 1. Guard: refuse if DB has accounts
    final existingAccounts = await ref.read(getAccountsProvider.future);
    if (existingAccounts.isNotEmpty) {
      if (mounted) {
        await showException(
          context,
          "The local database must be empty before compressing the vault. "
          "Please delete all accounts first.",
        );
      }
      return;
    }

    // 2. Enter current master password
    final password = await inputPassword(
      context,
      title: "Current Vault Password",
      required: true,
    );
    if (password == null) return;
    if (!mounted) return;

    // 3. Download and decrypt vault
    Uint8List vaultBytes;
    List<RestoredAccount> recovered;
    AwesomeDialog? compressLoading = showLoadingDialog(context, "Downloading vault...");
    try {
      vaultBytes = await ref.read(vaultProvider.notifier).downloadVaultBytes();
      recovered = await ref.read(vaultProvider.notifier).recoverVault(vaultBytes: vaultBytes, masterPassword: password);
      compressLoading.dismiss();
    } catch (e) {
      compressLoading.dismiss();
      if (mounted) {
        // A Rust error already says what failed ("Cannot recover the accounts
        // from the vault: ..."); the download's errors do not.
        await showException(context, e is AnyhowException ? errorRawText(e) : "Failed to decrypt vault: $e");
      }
      return;
    }

    if (recovered.isEmpty) {
      if (mounted) {
        await showException(context, "No accounts found in the vault.");
      }
      return;
    }
    if (!mounted) return;

    // 4. Show account list → confirm (reuse recovery's picker)
    final selected = await showVaultAccountPicker(
      context,
      accounts: recovered,
    );
    if (selected == null || selected.isEmpty) return;
    if (!mounted) return;

    // 5. Enter new master password
    final newPassword = await inputPassword(
      context,
      title: "New Vault Password",
      repeated: true,
      required: true,
    );
    if (newPassword == null) return;
    if (!mounted) return;

    // 6. Ask: sign into a different Google account?
    final switchAccount = await confirmDialog(
      context,
      title: "Switch Google Account?",
      message: "Do you want to create the new vault on a different Google account?",
    );
    if (!mounted) return;

    if (switchAccount) {
      await ref.read(vaultProvider.notifier).signOut();
      await ref.read(vaultProvider.notifier).signIn();
      if (!mounted) return;
    }

    // 7. Create fresh vault and store accounts
    final coin = coinContext.coin;
    AwesomeDialog? compressDialog;
    try {
      compressDialog = showLoadingDialog(context, "Creating fresh vault...");
      await ref.read(vaultProvider.notifier).deleteLocalVault();
      await ref.read(vaultProvider.notifier).resetDevicePart();
      await ref.read(vaultProvider.notifier).initialize(newPassword);

      // Get vault for direct (non-debounced) store
      final vault = await ref.read(vaultProvider.future);
      final pk = (await vault.masterPk)!;
      for (final ra in selected) {
        await vault.storeAccount(
          name: ra.name,
          seed: ra.seed,
          aindex: ra.aindex,
          useInternal: ra.useInternal,
          birthHeight: roundBirthHeight(height: ra.birthHeight),
          pk: pk,
        );
        // Import into local DB
        await newAccount(
          na: NewAccount(
            name: ra.name,
            restore: true,
            key: ra.seed,
            aindex: ra.aindex,
            birth: ra.birthHeight,
            folder: "",
            useInternal: ra.useInternal,
            internal: false,
            hw: 0,
          ),
          c: coin,
        );
      }
      ref.invalidate(getAccountsProvider);
      compressDialog.dismiss();
      if (mounted) {
        await showMessage(
          context,
          "Vault compressed successfully. Your accounts have been restored.",
        );
      }
    } on AnyhowException catch (e) {
      compressDialog?.dismiss();
      if (mounted) await showException(context, e.message);
    }
  }

  onChangedFeePerAction(String? value) async {
    if (value == null) return;
    // Empty is automatic; otherwise only a positive integer is kept.
    if (value.isNotEmpty && (int.tryParse(value) ?? 0) <= 0) return;
    setState(() {
      settings = settings.copyWith(feePerAction: value);
      widget.onChanged(settings);
    });
  }

  onChangedSyncInterval(String? value) async {
    if (value == null) return;
    if (int.tryParse(value) == null) {
      return;
    }
    setState(() {
      settings = settings.copyWith(syncInterval: value);
      widget.onChanged(settings);
    });
    // Apply the interval at once: saved, so the height poll reads it on its
    // next tick, and a positive one (re)starts autoSync while 0 stops it.
    final interval = int.tryParse(value) ?? 0;
    await ref.read(appSettingsProvider.notifier).setSyncInterval(value);
    ref.read(walletBackgroundProvider).setSyncInterval(interval);
  }

  void onDatabaseManager() async {
    final confirmed = await confirmDialog(
      context,
      title: "Database Manager",
      message: "The Database Manager will open when you restart the app. Do you want to schedule it now?",
    );
    if (confirmed) {
      final prefs = SharedPreferencesAsync();
      await prefs.setBool("recovery", true);
      await showMessage(context, "Restart the app to enter the database manager");
    }
  }

  Future<void> onResetWhatsNew() async {
    await resetWhatsNew();
    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text("What's new will show at the next launch")));
  }

  Future<void> onDownloadSaplingParams() async {
    setState(() => saplingDownloading = true);
    try {
      await downloadSaplingParams(c: coinContext.coin);
      if (mounted) {
        showSnackbar('Sapling parameters downloaded successfully');
        setState(() {
          saplingDownloaded = true;
          saplingDownloading = false;
        });
      }
    } on AnyhowException catch (e) {
      if (mounted) {
        await showException(context, e.message);
        setState(() => saplingDownloading = false);
      }
    } catch (e) {
      if (mounted) {
        await ErrorDialog.show(context, error: e);
        setState(() => saplingDownloading = false);
      }
    }
  }
}

typedef VoidFunction<T> = void Function(T);

class SettingsQRPage extends ConsumerStatefulWidget {
  final VoidFunction<QRSettings> onClose;
  const SettingsQRPage({required this.onClose, super.key});

  @override
  ConsumerState<SettingsQRPage> createState() => SettingsQRPageState();
}

class SettingsQRPageState extends ConsumerState<SettingsQRPage> with RouteAware {
  final formKey = GlobalKey<FormBuilderState>();
  QRSettings? settings;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final route = ModalRoute.of(context);
    if (route is PageRoute) {
      routeObserver.subscribe(this, route);
    }
  }

  @override
  void didPop() {
    super.didPop();
    onPop();
  }

  @override
  Widget build(BuildContext context) {
    final settingsAV = ref.watch(appSettingsProvider);
    final t = Theme.of(context).textTheme;
    return Scaffold(
      appBar: AppBar(title: Text("Settings")),
      body: settingsAV.when(
        loading: () => blank(context),
        error: (error, stack) => showError(error),
        data: (settings) {
          final qrSettings = settings.qrSettings;
          return SingleChildScrollView(
            child: Padding(
              padding: EdgeInsetsGeometry.symmetric(horizontal: 8),
              child: FormBuilder(
                key: formKey,
                child: Column(
                  children: [
                    Card(
                      elevation: 1,
                      margin: EdgeInsets.all(8),
                      child: Padding(
                        padding: EdgeInsetsGeometry.all(8),
                        child: Column(
                          children: [
                            Text("QR Codes", style: t.titleMedium),
                            Gap(16),
                            FormBuilderSwitch(name: "enabled", initialValue: qrSettings.enabled, title: Text("Enabled")),
                            Gap(8),
                            FormBuilderSlider(
                              name: "size",
                              decoration: InputDecoration(
                                label: Text("QR Code Size"),
                              ),
                              initialValue: qrSettings.size,
                              min: 10,
                              max: 40,
                              divisions: 30,
                            ),
                            Gap(16),
                            FormBuilderSlider(
                              name: "ecLevel",
                              decoration: InputDecoration(
                                label: Text("Error Correction Level"),
                                helper: Text(
                                  "higher ECL is more robust but takes more space",
                                ),
                              ),
                              initialValue: qrSettings.ecLevel.toDouble(),
                              min: 0,
                              max: 3,
                              divisions: 3,
                            ),
                            Gap(16),
                            FormBuilderTextField(
                              name: "delay",
                              decoration: InputDecoration(
                                label: Text("Duration between QR codes (ms)"),
                              ),
                              initialValue: qrSettings.delay.toString(),
                              validator: FormBuilderValidators.integer(),
                              keyboardType: TextInputType.number,
                              inputFormatters: [
                                FilteringTextInputFormatter.digitsOnly,
                              ],
                            ),
                          ],
                        ),
                      ),
                    ),
                    Card(
                      elevation: 1,
                      child: Padding(
                        padding: EdgeInsetsGeometry.all(8),
                        child: Column(
                          children: [
                            Text("Fountain Codes", style: t.titleMedium),
                            Gap(8),
                            FormBuilderTextField(
                              name: "repair",
                              decoration: InputDecoration(
                                label: Text("Repair Packets"),
                              ),
                              initialValue: qrSettings.repair.toString(),
                              validator: FormBuilderValidators.integer(),
                              keyboardType: TextInputType.number,
                              inputFormatters: [
                                FilteringTextInputFormatter.digitsOnly,
                              ],
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          );
        },
      ),
    );
  }

  void onPop() {
    final form = formKey.currentState!;
    if (form.validate()) {
      final fields = form.fields;
      final enabled = fields["enabled"]!.value as bool;
      final size = fields["size"]!.value as double;
      final ecLevel = fields["ecLevel"]!.value as double;
      final delay = int.parse(fields["delay"]!.value as String);
      final repair = int.parse(fields["repair"]!.value as String);
      final settings = QRSettings(
        enabled: enabled,
        size: size,
        ecLevel: ecLevel.toInt(),
        delay: delay,
        repair: repair,
      );
      widget.onClose(settings);
    }
  }
}

class SettingsThemePage extends ConsumerStatefulWidget {
  final VoidFunction<(String, bool)> onClose;
  const SettingsThemePage({required this.onClose, super.key});

  @override
  ConsumerState<SettingsThemePage> createState() => _SettingsThemePageState();
}

class _SettingsThemePageState extends ConsumerState<SettingsThemePage> with RouteAware {
  String? _paletteName;
  bool? _darkMode;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final route = ModalRoute.of(context);
    if (route is PageRoute) {
      routeObserver.subscribe(this, route);
    }
  }

  @override
  void didPop() {
    super.didPop();
    widget.onClose((_paletteName!, _darkMode!));
  }

  @override
  Widget build(BuildContext context) {
    final settingsAV = ref.watch(appSettingsProvider);
    final t = Theme.of(context).textTheme;
    return Scaffold(
      appBar: AppBar(title: Text("Theme")),
      body: settingsAV.when(
        loading: () => blank(context),
        error: (error, stack) => showError(error),
        data: (settings) {
          _paletteName ??= settings.paletteName;
          _darkMode ??= settings.darkMode;
          final scheme = FlexScheme.values.firstWhere(
            (s) => s.name == _paletteName,
            orElse: () => FlexScheme.blue,
          );
          final cs = FlexColorScheme.light(scheme: scheme).colorScheme!;
          return SingleChildScrollView(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text("Appearance", style: t.titleMedium),
                  Gap(16),
                  SwitchListTile(
                    title: Text("Dark Mode"),
                    value: _darkMode!,
                    onChanged: (v) async {
                      setState(() => _darkMode = v);
                      await ref.read(appSettingsProvider.notifier).setTheme(_paletteName!, v);
                    },
                    secondary: Icon(_darkMode! ? Icons.dark_mode : Icons.light_mode),
                  ),
                  Gap(16),
                  Text("Color Scheme", style: t.titleMedium),
                  Gap(8),
                  Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: FlexScheme.values.map((s) {
                      final sc = FlexColorScheme.light(scheme: s).colorScheme!;
                      final selected = _paletteName == s.name;
                      return ElevatedButton(
                        onPressed: () async {
                          setState(() => _paletteName = s.name);
                          await ref.read(appSettingsProvider.notifier).setTheme(s.name, _darkMode!);
                        },
                        style: ElevatedButton.styleFrom(
                          foregroundColor: selected ? Colors.white : sc.onPrimary,
                          backgroundColor: sc.primary,
                          side: selected ? const BorderSide(color: Colors.white, width: 2) : null,
                          elevation: selected ? 4 : 0,
                        ),
                        child: Text(s.name),
                      );
                    }).toList(),
                  ),
                  Gap(16),
                  // Preview
                  Text("Preview", style: t.titleMedium),
                  Gap(8),
                  Container(
                    padding: const EdgeInsets.all(16),
                    decoration: BoxDecoration(
                      color: cs.surface,
                      borderRadius: BorderRadius.circular(12),
                      border: Border.all(color: cs.outline.withAlpha(50)),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Icon(Icons.circle, color: cs.primary, size: 16),
                            Gap(8),
                            Text("Primary", style: t.bodyLarge?.copyWith(color: cs.primary)),
                          ],
                        ),
                        Gap(8),
                        Row(
                          children: [
                            Icon(Icons.circle, color: cs.secondary, size: 16),
                            Gap(8),
                            Text("Secondary", style: t.bodyLarge?.copyWith(color: cs.secondary)),
                          ],
                        ),
                        Gap(8),
                        Row(
                          children: [
                            Icon(Icons.circle, color: cs.error, size: 16),
                            Gap(8),
                            Text("Error", style: t.bodyLarge?.copyWith(color: cs.error)),
                          ],
                        ),
                        Gap(12),
                        ElevatedButton(
                          onPressed: () {},
                          style: ElevatedButton.styleFrom(backgroundColor: cs.primary, foregroundColor: cs.onPrimary),
                          child: Text("Sample Button"),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          );
        },
      ),
    );
  }
}

/// The attribution the market chart's rendering code requires: it is
/// derived from TradingView Lightweight Charts™ (Apache-2.0, see the NOTICE
/// of swm_chart), whose terms ask for a visible credit with a link.
class MarketChartAttribution extends StatelessWidget {
  const MarketChartAttribution({super.key});

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context).textTheme;
    return Center(
      child: InkWell(
        onTap: () => launchUrl(Uri.parse("https://www.tradingview.com/"), mode: LaunchMode.externalApplication),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
          child: Text(
            "Market chart derived from TradingView Lightweight Charts™",
            style: t.bodySmall?.copyWith(color: Colors.grey, decoration: TextDecoration.underline),
            textAlign: TextAlign.center,
          ),
        ),
      ),
    );
  }
}
