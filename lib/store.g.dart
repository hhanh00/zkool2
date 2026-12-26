// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'store.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning

@ProviderFor(HasDb)
final hasDbProvider = HasDbProvider._();

final class HasDbProvider extends $NotifierProvider<HasDb, bool> {
  HasDbProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'hasDbProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$hasDbHash();

  @$internal
  @override
  HasDb create() => HasDb();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(bool value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<bool>(value),
    );
  }
}

String _$hasDbHash() => r'ef7efd1b03e4e711b6d25b8c20fd8c687ce2b5f0';

abstract class _$HasDb extends $Notifier<bool> {
  bool build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<bool, bool>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<bool, bool>, bool, Object?, Object?>;
    return element.handleCreate(ref, build);
  }
}

/// The account the account page last opened, persisted so the next launch
/// returns to it. Pages receive their account through the route (see
/// `accountRoute`); this is only the launch default.

@ProviderFor(SelectedAccountId)
final selectedAccountIdProvider = SelectedAccountIdProvider._();

/// The account the account page last opened, persisted so the next launch
/// returns to it. Pages receive their account through the route (see
/// `accountRoute`); this is only the launch default.
final class SelectedAccountIdProvider
    extends $NotifierProvider<SelectedAccountId, int> {
  /// The account the account page last opened, persisted so the next launch
  /// returns to it. Pages receive their account through the route (see
  /// `accountRoute`); this is only the launch default.
  SelectedAccountIdProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'selectedAccountIdProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$selectedAccountIdHash();

  @$internal
  @override
  SelectedAccountId create() => SelectedAccountId();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(int value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<int>(value),
    );
  }
}

String _$selectedAccountIdHash() => r'ef55f6cf79a2b42d1942ad84ced7902950ab20d8';

/// The account the account page last opened, persisted so the next launch
/// returns to it. Pages receive their account through the route (see
/// `accountRoute`); this is only the launch default.

abstract class _$SelectedAccountId extends $Notifier<int> {
  int build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<int, int>;
    final element = ref.element
        as $ClassProviderElement<AnyNotifier<int, int>, int, Object?, Object?>;
    return element.handleCreate(ref, build);
  }
}

/// The summary of what changed in this release, waiting for the first page
/// the user sees once the wallet is open; null when there is none to show.

@ProviderFor(WhatsNewOffer)
final whatsNewOfferProvider = WhatsNewOfferProvider._();

/// The summary of what changed in this release, waiting for the first page
/// the user sees once the wallet is open; null when there is none to show.
final class WhatsNewOfferProvider
    extends $NotifierProvider<WhatsNewOffer, WhatsNew?> {
  /// The summary of what changed in this release, waiting for the first page
  /// the user sees once the wallet is open; null when there is none to show.
  WhatsNewOfferProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'whatsNewOfferProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$whatsNewOfferHash();

  @$internal
  @override
  WhatsNewOffer create() => WhatsNewOffer();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(WhatsNew? value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<WhatsNew?>(value),
    );
  }
}

String _$whatsNewOfferHash() => r'14bad95530ddef577cde07593796f2be53997070';

/// The summary of what changed in this release, waiting for the first page
/// the user sees once the wallet is open; null when there is none to show.

abstract class _$WhatsNewOffer extends $Notifier<WhatsNew?> {
  WhatsNew? build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<WhatsNew?, WhatsNew?>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<WhatsNew?, WhatsNew?>, WhatsNew?, Object?, Object?>;
    return element.handleCreate(ref, build);
  }
}

/// The settings whose connection the open wallet uses; null until one is
/// applied. Not the settings themselves: those load before the wallet's own
/// are known, and may be reloaded without being applied (#1803).

@ProviderFor(ConnectionInUse)
final connectionInUseProvider = ConnectionInUseProvider._();

/// The settings whose connection the open wallet uses; null until one is
/// applied. Not the settings themselves: those load before the wallet's own
/// are known, and may be reloaded without being applied (#1803).
final class ConnectionInUseProvider
    extends $NotifierProvider<ConnectionInUse, AppSettings?> {
  /// The settings whose connection the open wallet uses; null until one is
  /// applied. Not the settings themselves: those load before the wallet's own
  /// are known, and may be reloaded without being applied (#1803).
  ConnectionInUseProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'connectionInUseProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$connectionInUseHash();

  @$internal
  @override
  ConnectionInUse create() => ConnectionInUse();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(AppSettings? value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<AppSettings?>(value),
    );
  }
}

String _$connectionInUseHash() => r'3018f6e45cec20291dc4cf3c2a9d1b2951bdb6e3';

/// The settings whose connection the open wallet uses; null until one is
/// applied. Not the settings themselves: those load before the wallet's own
/// are known, and may be reloaded without being applied (#1803).

abstract class _$ConnectionInUse extends $Notifier<AppSettings?> {
  AppSettings? build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AppSettings?, AppSettings?>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<AppSettings?, AppSettings?>,
        AppSettings?,
        Object?,
        Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(SyncStateAccount)
final syncStateAccountProvider = SyncStateAccountFamily._();

final class SyncStateAccountProvider
    extends $AsyncNotifierProvider<SyncStateAccount, SyncProgressAccount?> {
  SyncStateAccountProvider._(
      {required SyncStateAccountFamily super.from, required int super.argument})
      : super(
          retry: null,
          name: r'syncStateAccountProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$syncStateAccountHash();

  @override
  String toString() {
    return r'syncStateAccountProvider'
        ''
        '($argument)';
  }

  @$internal
  @override
  SyncStateAccount create() => SyncStateAccount();

  @override
  bool operator ==(Object other) {
    return other is SyncStateAccountProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$syncStateAccountHash() => r'8ead22bdcb5053de245a11d69e92d0570d1df351';

final class SyncStateAccountFamily extends $Family
    with
        $ClassFamilyOverride<SyncStateAccount, AsyncValue<SyncProgressAccount?>,
            SyncProgressAccount?, FutureOr<SyncProgressAccount?>, int> {
  SyncStateAccountFamily._()
      : super(
          retry: null,
          name: r'syncStateAccountProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: true,
        );

  SyncStateAccountProvider call(
    int accountId,
  ) =>
      SyncStateAccountProvider._(argument: accountId, from: this);

  @override
  String toString() => r'syncStateAccountProvider';
}

abstract class _$SyncStateAccount extends $AsyncNotifier<SyncProgressAccount?> {
  late final _$args = ref.$arg as int;
  int get accountId => _$args;

  FutureOr<SyncProgressAccount?> build(
    int accountId,
  );
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref
        as $Ref<AsyncValue<SyncProgressAccount?>, SyncProgressAccount?>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<AsyncValue<SyncProgressAccount?>, SyncProgressAccount?>,
        AsyncValue<SyncProgressAccount?>,
        Object?,
        Object?>;
    return element.handleCreate(
        ref,
        () => build(
              _$args,
            ));
  }
}

@ProviderFor(SelectedFolder)
final selectedFolderProvider = SelectedFolderProvider._();

final class SelectedFolderProvider
    extends $NotifierProvider<SelectedFolder, Folder?> {
  SelectedFolderProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'selectedFolderProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$selectedFolderHash();

  @$internal
  @override
  SelectedFolder create() => SelectedFolder();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(Folder? value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<Folder?>(value),
    );
  }
}

String _$selectedFolderHash() => r'745eadd2ecba8f4f49e125e11c2255b2d1949317';

abstract class _$SelectedFolder extends $Notifier<Folder?> {
  Folder? build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<Folder?, Folder?>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<Folder?, Folder?>, Folder?, Object?, Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(getAccounts)
final getAccountsProvider = GetAccountsProvider._();

final class GetAccountsProvider extends $FunctionalProvider<
        AsyncValue<List<Account>>, List<Account>, FutureOr<List<Account>>>
    with $FutureModifier<List<Account>>, $FutureProvider<List<Account>> {
  GetAccountsProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'getAccountsProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$getAccountsHash();

  @$internal
  @override
  $FutureProviderElement<List<Account>> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<List<Account>> create(Ref ref) {
    return getAccounts(ref);
  }
}

String _$getAccountsHash() => r'4628dce465555f59311a5f3232bb00fbfb6e428c';

/// The ZIP 317 marginal fee, in zatoshis per logical action, that a
/// transaction sent now pays: the "Fee per action" setting if set, else
/// ZIP 2009's schedule at the current height. A ZEC note below it is dust.

@ProviderFor(currentFeePerAction)
final currentFeePerActionProvider = CurrentFeePerActionProvider._();

/// The ZIP 317 marginal fee, in zatoshis per logical action, that a
/// transaction sent now pays: the "Fee per action" setting if set, else
/// ZIP 2009's schedule at the current height. A ZEC note below it is dust.

final class CurrentFeePerActionProvider
    extends $FunctionalProvider<AsyncValue<BigInt>, BigInt, FutureOr<BigInt>>
    with $FutureModifier<BigInt>, $FutureProvider<BigInt> {
  /// The ZIP 317 marginal fee, in zatoshis per logical action, that a
  /// transaction sent now pays: the "Fee per action" setting if set, else
  /// ZIP 2009's schedule at the current height. A ZEC note below it is dust.
  CurrentFeePerActionProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'currentFeePerActionProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$currentFeePerActionHash();

  @$internal
  @override
  $FutureProviderElement<BigInt> $createElement($ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<BigInt> create(Ref ref) {
    return currentFeePerAction(ref);
  }
}

String _$currentFeePerActionHash() =>
    r'fb2152aee230b0269bd93f9688e4da4aeb591146';

@ProviderFor(getFolders)
final getFoldersProvider = GetFoldersProvider._();

final class GetFoldersProvider extends $FunctionalProvider<
        AsyncValue<List<Folder>>, List<Folder>, FutureOr<List<Folder>>>
    with $FutureModifier<List<Folder>>, $FutureProvider<List<Folder>> {
  GetFoldersProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'getFoldersProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$getFoldersHash();

  @$internal
  @override
  $FutureProviderElement<List<Folder>> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<List<Folder>> create(Ref ref) {
    return getFolders(ref);
  }
}

String _$getFoldersHash() => r'2458237b23db05d19a7b49856e9987542680249e';

@ProviderFor(getCategories)
final getCategoriesProvider = GetCategoriesProvider._();

final class GetCategoriesProvider extends $FunctionalProvider<
        AsyncValue<List<Category>>, List<Category>, FutureOr<List<Category>>>
    with $FutureModifier<List<Category>>, $FutureProvider<List<Category>> {
  GetCategoriesProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'getCategoriesProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$getCategoriesHash();

  @$internal
  @override
  $FutureProviderElement<List<Category>> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<List<Category>> create(Ref ref) {
    return getCategories(ref);
  }
}

String _$getCategoriesHash() => r'b936c571d89ff2ede483f5239881ba90219af321';

@ProviderFor(getContacts)
final getContactsProvider = GetContactsProvider._();

final class GetContactsProvider extends $FunctionalProvider<
        AsyncValue<List<Contact>>, List<Contact>, FutureOr<List<Contact>>>
    with $FutureModifier<List<Contact>>, $FutureProvider<List<Contact>> {
  GetContactsProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'getContactsProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$getContactsHash();

  @$internal
  @override
  $FutureProviderElement<List<Contact>> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<List<Contact>> create(Ref ref) {
    return getContacts(ref);
  }
}

String _$getContactsHash() => r'e751c15648be7db79565969c43b1be3a0ac566de';

@ProviderFor(contactsForAddress)
final contactsForAddressProvider = ContactsForAddressFamily._();

final class ContactsForAddressProvider extends $FunctionalProvider<
        AsyncValue<List<ContactMatch>>,
        List<ContactMatch>,
        FutureOr<List<ContactMatch>>>
    with
        $FutureModifier<List<ContactMatch>>,
        $FutureProvider<List<ContactMatch>> {
  ContactsForAddressProvider._(
      {required ContactsForAddressFamily super.from,
      required String super.argument})
      : super(
          retry: null,
          name: r'contactsForAddressProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$contactsForAddressHash();

  @override
  String toString() {
    return r'contactsForAddressProvider'
        ''
        '($argument)';
  }

  @$internal
  @override
  $FutureProviderElement<List<ContactMatch>> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<List<ContactMatch>> create(Ref ref) {
    final argument = this.argument as String;
    return contactsForAddress(
      ref,
      argument,
    );
  }

  @override
  bool operator ==(Object other) {
    return other is ContactsForAddressProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$contactsForAddressHash() =>
    r'3154c6f4ddf9d4e141da6f70d5a086d79afdc348';

final class ContactsForAddressFamily extends $Family
    with $FunctionalFamilyOverride<FutureOr<List<ContactMatch>>, String> {
  ContactsForAddressFamily._()
      : super(
          retry: null,
          name: r'contactsForAddressProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: true,
        );

  ContactsForAddressProvider call(
    String address,
  ) =>
      ContactsForAddressProvider._(argument: address, from: this);

  @override
  String toString() => r'contactsForAddressProvider';
}

@ProviderFor(account)
final accountProvider = AccountFamily._();

final class AccountProvider extends $FunctionalProvider<AsyncValue<AccountData>,
        AccountData, FutureOr<AccountData>>
    with $FutureModifier<AccountData>, $FutureProvider<AccountData> {
  AccountProvider._(
      {required AccountFamily super.from, required int super.argument})
      : super(
          retry: null,
          name: r'accountProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$accountHash();

  @override
  String toString() {
    return r'accountProvider'
        ''
        '($argument)';
  }

  @$internal
  @override
  $FutureProviderElement<AccountData> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<AccountData> create(Ref ref) {
    final argument = this.argument as int;
    return account(
      ref,
      argument,
    );
  }

  @override
  bool operator ==(Object other) {
    return other is AccountProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$accountHash() => r'fdbd9cc7fd127d371560a116cb72cb4317a3e0d5';

final class AccountFamily extends $Family
    with $FunctionalFamilyOverride<FutureOr<AccountData>, int> {
  AccountFamily._()
      : super(
          retry: null,
          name: r'accountProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: true,
        );

  AccountProvider call(
    int id,
  ) =>
      AccountProvider._(argument: id, from: this);

  @override
  String toString() => r'accountProvider';
}

@ProviderFor(AppSettingsNotifier)
final appSettingsProvider = AppSettingsNotifierProvider._();

final class AppSettingsNotifierProvider
    extends $AsyncNotifierProvider<AppSettingsNotifier, AppSettings> {
  AppSettingsNotifierProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'appSettingsProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$appSettingsNotifierHash();

  @$internal
  @override
  AppSettingsNotifier create() => AppSettingsNotifier();
}

String _$appSettingsNotifierHash() =>
    r'875a5cacb91ba38f01f684afc8ac254fcc08802c';

abstract class _$AppSettingsNotifier extends $AsyncNotifier<AppSettings> {
  FutureOr<AppSettings> build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AsyncValue<AppSettings>, AppSettings>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<AsyncValue<AppSettings>, AppSettings>,
        AsyncValue<AppSettings>,
        Object?,
        Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(PriceNotifier)
final priceProvider = PriceNotifierProvider._();

final class PriceNotifierProvider
    extends $NotifierProvider<PriceNotifier, double?> {
  PriceNotifierProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'priceProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$priceNotifierHash();

  @$internal
  @override
  PriceNotifier create() => PriceNotifier();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(double? value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<double?>(value),
    );
  }
}

String _$priceNotifierHash() => r'4c3b883a5a0cb7514c713384fbb8009844e04a90';

abstract class _$PriceNotifier extends $Notifier<double?> {
  double? build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<double?, double?>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<double?, double?>, double?, Object?, Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(SupportedCurrenciesNotifier)
final supportedCurrenciesProvider = SupportedCurrenciesNotifierProvider._();

final class SupportedCurrenciesNotifierProvider
    extends $AsyncNotifierProvider<SupportedCurrenciesNotifier, List<String>> {
  SupportedCurrenciesNotifierProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'supportedCurrenciesProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$supportedCurrenciesNotifierHash();

  @$internal
  @override
  SupportedCurrenciesNotifier create() => SupportedCurrenciesNotifier();
}

String _$supportedCurrenciesNotifierHash() =>
    r'45e340c75ec9222b285919bf0c006302020e3501';

abstract class _$SupportedCurrenciesNotifier
    extends $AsyncNotifier<List<String>> {
  FutureOr<List<String>> build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AsyncValue<List<String>>, List<String>>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<AsyncValue<List<String>>, List<String>>,
        AsyncValue<List<String>>,
        Object?,
        Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(LogNotifier)
final logProvider = LogNotifierProvider._();

final class LogNotifierProvider
    extends $NotifierProvider<LogNotifier, List<String>> {
  LogNotifierProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'logProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$logNotifierHash();

  @$internal
  @override
  LogNotifier create() => LogNotifier();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(List<String> value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<List<String>>(value),
    );
  }
}

String _$logNotifierHash() => r'6b5eec2c62a37ad6e6eff3b197288e47e9ea932d';

abstract class _$LogNotifier extends $Notifier<List<String>> {
  List<String> build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<List<String>, List<String>>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<List<String>, List<String>>,
        List<String>,
        Object?,
        Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(CurrentHeight)
final currentHeightProvider = CurrentHeightProvider._();

final class CurrentHeightProvider
    extends $AsyncNotifierProvider<CurrentHeight, int?> {
  CurrentHeightProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'currentHeightProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$currentHeightHash();

  @$internal
  @override
  CurrentHeight create() => CurrentHeight();
}

String _$currentHeightHash() => r'0710021baa0ed9a9ad29fc8d49cefd60f3712134';

abstract class _$CurrentHeight extends $AsyncNotifier<int?> {
  FutureOr<int?> build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AsyncValue<int?>, int?>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<AsyncValue<int?>, int?>,
        AsyncValue<int?>,
        Object?,
        Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(MempoolNotifier)
final mempoolProvider = MempoolNotifierProvider._();

final class MempoolNotifierProvider
    extends $NotifierProvider<MempoolNotifier, MempoolState> {
  MempoolNotifierProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'mempoolProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$mempoolNotifierHash();

  @$internal
  @override
  MempoolNotifier create() => MempoolNotifier();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(MempoolState value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<MempoolState>(value),
    );
  }
}

String _$mempoolNotifierHash() => r'4c9a4190292b23be8e4499f6e55ecaaef62e0d7d';

abstract class _$MempoolNotifier extends $Notifier<MempoolState> {
  MempoolState build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<MempoolState, MempoolState>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<MempoolState, MempoolState>,
        MempoolState,
        Object?,
        Object?>;
    return element.handleCreate(ref, build);
  }
}

/// The failure waiting for the user, until a sync of its accounts succeeds;
/// null when there is none.

@ProviderFor(FailedPrivateLookup)
final failedPrivateLookupProvider = FailedPrivateLookupProvider._();

/// The failure waiting for the user, until a sync of its accounts succeeds;
/// null when there is none.
final class FailedPrivateLookupProvider
    extends $NotifierProvider<FailedPrivateLookup, PrivateLookupFailure?> {
  /// The failure waiting for the user, until a sync of its accounts succeeds;
  /// null when there is none.
  FailedPrivateLookupProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'failedPrivateLookupProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$failedPrivateLookupHash();

  @$internal
  @override
  FailedPrivateLookup create() => FailedPrivateLookup();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(PrivateLookupFailure? value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<PrivateLookupFailure?>(value),
    );
  }
}

String _$failedPrivateLookupHash() =>
    r'c3763d997a91c214ea1135415f4d896039e77a41';

/// The failure waiting for the user, until a sync of its accounts succeeds;
/// null when there is none.

abstract class _$FailedPrivateLookup extends $Notifier<PrivateLookupFailure?> {
  PrivateLookupFailure? build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<PrivateLookupFailure?, PrivateLookupFailure?>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<PrivateLookupFailure?, PrivateLookupFailure?>,
        PrivateLookupFailure?,
        Object?,
        Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(SynchronizerNotifier)
final synchronizerProvider = SynchronizerNotifierProvider._();

final class SynchronizerNotifierProvider
    extends $NotifierProvider<SynchronizerNotifier, SyncState> {
  SynchronizerNotifierProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'synchronizerProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$synchronizerNotifierHash();

  @$internal
  @override
  SynchronizerNotifier create() => SynchronizerNotifier();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(SyncState value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<SyncState>(value),
    );
  }
}

String _$synchronizerNotifierHash() =>
    r'4fc307a48639efc1b319e5bfaba13399711b9d27';

abstract class _$SynchronizerNotifier extends $Notifier<SyncState> {
  SyncState build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<SyncState, SyncState>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<SyncState, SyncState>, SyncState, Object?, Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(TransparentScan)
final transparentScanProvider = TransparentScanProvider._();

final class TransparentScanProvider
    extends $NotifierProvider<TransparentScan, String> {
  TransparentScanProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'transparentScanProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$transparentScanHash();

  @$internal
  @override
  TransparentScan create() => TransparentScan();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(String value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<String>(value),
    );
  }
}

String _$transparentScanHash() => r'2720693f21515d7fd56590cd141e835d3d98303d';

abstract class _$TransparentScan extends $Notifier<String> {
  String build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<String, String>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<String, String>, String, Object?, Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(GetTxDetails)
final getTxDetailsProvider = GetTxDetailsFamily._();

final class GetTxDetailsProvider
    extends $AsyncNotifierProvider<GetTxDetails, TxAccount> {
  GetTxDetailsProvider._(
      {required GetTxDetailsFamily super.from,
      required (
        int,
        int,
      )
          super.argument})
      : super(
          retry: null,
          name: r'getTxDetailsProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$getTxDetailsHash();

  @override
  String toString() {
    return r'getTxDetailsProvider'
        ''
        '$argument';
  }

  @$internal
  @override
  GetTxDetails create() => GetTxDetails();

  @override
  bool operator ==(Object other) {
    return other is GetTxDetailsProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$getTxDetailsHash() => r'6edd60a3c0893b12c3e584dd7fa8b539c7a68e00';

final class GetTxDetailsFamily extends $Family
    with
        $ClassFamilyOverride<
            GetTxDetails,
            AsyncValue<TxAccount>,
            TxAccount,
            FutureOr<TxAccount>,
            (
              int,
              int,
            )> {
  GetTxDetailsFamily._()
      : super(
          retry: null,
          name: r'getTxDetailsProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: true,
        );

  GetTxDetailsProvider call(
    int id,
    int account,
  ) =>
      GetTxDetailsProvider._(argument: (
        id,
        account,
      ), from: this);

  @override
  String toString() => r'getTxDetailsProvider';
}

abstract class _$GetTxDetails extends $AsyncNotifier<TxAccount> {
  late final _$args = ref.$arg as (
    int,
    int,
  );
  int get id => _$args.$1;
  int get account => _$args.$2;

  FutureOr<TxAccount> build(
    int id,
    int account,
  );
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AsyncValue<TxAccount>, TxAccount>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<AsyncValue<TxAccount>, TxAccount>,
        AsyncValue<TxAccount>,
        Object?,
        Object?>;
    return element.handleCreate(
        ref,
        () => build(
              _$args.$1,
              _$args.$2,
            ));
  }
}

/// Why transactions of [account] have no details, by transaction id.
///
/// Read again when a details pass or a public fetch ends and when the
/// setting changes. Not when a sync brings transactions: the pass that
/// follows is about to fetch theirs, and a warning that comes and goes with
/// every payment would soon be ignored.

@ProviderFor(missingDetails)
final missingDetailsProvider = MissingDetailsFamily._();

/// Why transactions of [account] have no details, by transaction id.
///
/// Read again when a details pass or a public fetch ends and when the
/// setting changes. Not when a sync brings transactions: the pass that
/// follows is about to fetch theirs, and a warning that comes and goes with
/// every payment would soon be ignored.

final class MissingDetailsProvider extends $FunctionalProvider<
        AsyncValue<Map<int, MissingReason>>,
        Map<int, MissingReason>,
        FutureOr<Map<int, MissingReason>>>
    with
        $FutureModifier<Map<int, MissingReason>>,
        $FutureProvider<Map<int, MissingReason>> {
  /// Why transactions of [account] have no details, by transaction id.
  ///
  /// Read again when a details pass or a public fetch ends and when the
  /// setting changes. Not when a sync brings transactions: the pass that
  /// follows is about to fetch theirs, and a warning that comes and goes with
  /// every payment would soon be ignored.
  MissingDetailsProvider._(
      {required MissingDetailsFamily super.from, required int super.argument})
      : super(
          retry: null,
          name: r'missingDetailsProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$missingDetailsHash();

  @override
  String toString() {
    return r'missingDetailsProvider'
        ''
        '($argument)';
  }

  @$internal
  @override
  $FutureProviderElement<Map<int, MissingReason>> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<Map<int, MissingReason>> create(Ref ref) {
    final argument = this.argument as int;
    return missingDetails(
      ref,
      argument,
    );
  }

  @override
  bool operator ==(Object other) {
    return other is MissingDetailsProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$missingDetailsHash() => r'ac5f5b49dc2d7534dd9ffcfed1d9a108e306c6e1';

/// Why transactions of [account] have no details, by transaction id.
///
/// Read again when a details pass or a public fetch ends and when the
/// setting changes. Not when a sync brings transactions: the pass that
/// follows is about to fetch theirs, and a warning that comes and goes with
/// every payment would soon be ignored.

final class MissingDetailsFamily extends $Family
    with $FunctionalFamilyOverride<FutureOr<Map<int, MissingReason>>, int> {
  MissingDetailsFamily._()
      : super(
          retry: null,
          name: r'missingDetailsProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: false,
        );

  /// Why transactions of [account] have no details, by transaction id.
  ///
  /// Read again when a details pass or a public fetch ends and when the
  /// setting changes. Not when a sync brings transactions: the pass that
  /// follows is about to fetch theirs, and a warning that comes and goes with
  /// every payment would soon be ignored.

  MissingDetailsProvider call(
    int account,
  ) =>
      MissingDetailsProvider._(argument: account, from: this);

  @override
  String toString() => r'missingDetailsProvider';
}

/// The public fetch of details the user asked for; the state is whether one
/// is running. Kept alive so that it finishes, and is not started twice, when
/// the page that asked is left.

@ProviderFor(PublicDetailsFetch)
final publicDetailsFetchProvider = PublicDetailsFetchFamily._();

/// The public fetch of details the user asked for; the state is whether one
/// is running. Kept alive so that it finishes, and is not started twice, when
/// the page that asked is left.
final class PublicDetailsFetchProvider
    extends $NotifierProvider<PublicDetailsFetch, bool> {
  /// The public fetch of details the user asked for; the state is whether one
  /// is running. Kept alive so that it finishes, and is not started twice, when
  /// the page that asked is left.
  PublicDetailsFetchProvider._(
      {required PublicDetailsFetchFamily super.from,
      required int super.argument})
      : super(
          retry: null,
          name: r'publicDetailsFetchProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$publicDetailsFetchHash();

  @override
  String toString() {
    return r'publicDetailsFetchProvider'
        ''
        '($argument)';
  }

  @$internal
  @override
  PublicDetailsFetch create() => PublicDetailsFetch();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(bool value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<bool>(value),
    );
  }

  @override
  bool operator ==(Object other) {
    return other is PublicDetailsFetchProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$publicDetailsFetchHash() =>
    r'980b306e85d6cb676f40df9a4d7037708442b6e0';

/// The public fetch of details the user asked for; the state is whether one
/// is running. Kept alive so that it finishes, and is not started twice, when
/// the page that asked is left.

final class PublicDetailsFetchFamily extends $Family
    with $ClassFamilyOverride<PublicDetailsFetch, bool, bool, bool, int> {
  PublicDetailsFetchFamily._()
      : super(
          retry: null,
          name: r'publicDetailsFetchProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: false,
        );

  /// The public fetch of details the user asked for; the state is whether one
  /// is running. Kept alive so that it finishes, and is not started twice, when
  /// the page that asked is left.

  PublicDetailsFetchProvider call(
    int account,
  ) =>
      PublicDetailsFetchProvider._(argument: account, from: this);

  @override
  String toString() => r'publicDetailsFetchProvider';
}

/// The public fetch of details the user asked for; the state is whether one
/// is running. Kept alive so that it finishes, and is not started twice, when
/// the page that asked is left.

abstract class _$PublicDetailsFetch extends $Notifier<bool> {
  late final _$args = ref.$arg as int;
  int get account => _$args;

  bool build(
    int account,
  );
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<bool, bool>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<bool, bool>, bool, Object?, Object?>;
    return element.handleCreate(
        ref,
        () => build(
              _$args,
            ));
  }
}

@ProviderFor(Lifecycle)
final lifecycleProvider = LifecycleProvider._();

final class LifecycleProvider extends $AsyncNotifierProvider<Lifecycle, bool> {
  LifecycleProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'lifecycleProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$lifecycleHash();

  @$internal
  @override
  Lifecycle create() => Lifecycle();
}

String _$lifecycleHash() => r'5bc175f3a43c8bc1e1bd11662f15698c4a061ef9';

abstract class _$Lifecycle extends $AsyncNotifier<bool> {
  FutureOr<bool> build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AsyncValue<bool>, bool>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<AsyncValue<bool>, bool>,
        AsyncValue<bool>,
        Object?,
        Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(accountsPageData)
final accountsPageDataProvider = AccountsPageDataProvider._();

final class AccountsPageDataProvider extends $FunctionalProvider<
        AsyncValue<AccountsPageData>,
        AccountsPageData,
        FutureOr<AccountsPageData>>
    with $FutureModifier<AccountsPageData>, $FutureProvider<AccountsPageData> {
  AccountsPageDataProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'accountsPageDataProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$accountsPageDataHash();

  @$internal
  @override
  $FutureProviderElement<AccountsPageData> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<AccountsPageData> create(Ref ref) {
    return accountsPageData(ref);
  }
}

String _$accountsPageDataHash() => r'e37b6e048a3a3938c9c2b03ae41328036271956d';

@ProviderFor(basicAccountData)
final basicAccountDataProvider = BasicAccountDataFamily._();

final class BasicAccountDataProvider extends $FunctionalProvider<
        AsyncValue<BasicAccountData>,
        BasicAccountData,
        FutureOr<BasicAccountData>>
    with $FutureModifier<BasicAccountData>, $FutureProvider<BasicAccountData> {
  BasicAccountDataProvider._(
      {required BasicAccountDataFamily super.from, required int super.argument})
      : super(
          retry: null,
          name: r'basicAccountDataProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$basicAccountDataHash();

  @override
  String toString() {
    return r'basicAccountDataProvider'
        ''
        '($argument)';
  }

  @$internal
  @override
  $FutureProviderElement<BasicAccountData> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<BasicAccountData> create(Ref ref) {
    final argument = this.argument as int;
    return basicAccountData(
      ref,
      argument,
    );
  }

  @override
  bool operator ==(Object other) {
    return other is BasicAccountDataProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$basicAccountDataHash() => r'3cc4b47523156d8ff7ea917ceb8eda9424e31f3f';

final class BasicAccountDataFamily extends $Family
    with $FunctionalFamilyOverride<FutureOr<BasicAccountData>, int> {
  BasicAccountDataFamily._()
      : super(
          retry: null,
          name: r'basicAccountDataProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: true,
        );

  BasicAccountDataProvider call(
    int account,
  ) =>
      BasicAccountDataProvider._(argument: account, from: this);

  @override
  String toString() => r'basicAccountDataProvider';
}

@ProviderFor(accountPageData)
final accountPageDataProvider = AccountPageDataFamily._();

final class AccountPageDataProvider extends $FunctionalProvider<
        AsyncValue<AccountPageData>, AccountPageData, FutureOr<AccountPageData>>
    with $FutureModifier<AccountPageData>, $FutureProvider<AccountPageData> {
  AccountPageDataProvider._(
      {required AccountPageDataFamily super.from, required int super.argument})
      : super(
          retry: null,
          name: r'accountPageDataProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$accountPageDataHash();

  @override
  String toString() {
    return r'accountPageDataProvider'
        ''
        '($argument)';
  }

  @$internal
  @override
  $FutureProviderElement<AccountPageData> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<AccountPageData> create(Ref ref) {
    final argument = this.argument as int;
    return accountPageData(
      ref,
      argument,
    );
  }

  @override
  bool operator ==(Object other) {
    return other is AccountPageDataProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$accountPageDataHash() => r'ac586da8719bf779a4c6531029a41097c8ae99af';

final class AccountPageDataFamily extends $Family
    with $FunctionalFamilyOverride<FutureOr<AccountPageData>, int> {
  AccountPageDataFamily._()
      : super(
          retry: null,
          name: r'accountPageDataProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: true,
        );

  AccountPageDataProvider call(
    int account,
  ) =>
      AccountPageDataProvider._(argument: account, from: this);

  @override
  String toString() => r'accountPageDataProvider';
}

@ProviderFor(fullAccountPageData)
final fullAccountPageDataProvider = FullAccountPageDataFamily._();

final class FullAccountPageDataProvider extends $FunctionalProvider<
        AsyncValue<FullAccountPageData>,
        FullAccountPageData,
        FutureOr<FullAccountPageData>>
    with
        $FutureModifier<FullAccountPageData>,
        $FutureProvider<FullAccountPageData> {
  FullAccountPageDataProvider._(
      {required FullAccountPageDataFamily super.from,
      required int super.argument})
      : super(
          retry: null,
          name: r'fullAccountPageDataProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$fullAccountPageDataHash();

  @override
  String toString() {
    return r'fullAccountPageDataProvider'
        ''
        '($argument)';
  }

  @$internal
  @override
  $FutureProviderElement<FullAccountPageData> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<FullAccountPageData> create(Ref ref) {
    final argument = this.argument as int;
    return fullAccountPageData(
      ref,
      argument,
    );
  }

  @override
  bool operator ==(Object other) {
    return other is FullAccountPageDataProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$fullAccountPageDataHash() =>
    r'2bd1df3ea9210ab5767ea2cec12ec9ee9d1025be';

final class FullAccountPageDataFamily extends $Family
    with $FunctionalFamilyOverride<FutureOr<FullAccountPageData>, int> {
  FullAccountPageDataFamily._()
      : super(
          retry: null,
          name: r'fullAccountPageDataProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: true,
        );

  FullAccountPageDataProvider call(
    int account,
  ) =>
      FullAccountPageDataProvider._(argument: account, from: this);

  @override
  String toString() => r'fullAccountPageDataProvider';
}

@ProviderFor(VaultNotifier)
final vaultProvider = VaultNotifierProvider._();

final class VaultNotifierProvider
    extends $AsyncNotifierProvider<VaultNotifier, Vault> {
  VaultNotifierProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'vaultProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$vaultNotifierHash();

  @$internal
  @override
  VaultNotifier create() => VaultNotifier();
}

String _$vaultNotifierHash() => r'd03519cc36e3593ab5db748ca6a1217fbb26fa50';

abstract class _$VaultNotifier extends $AsyncNotifier<Vault> {
  FutureOr<Vault> build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AsyncValue<Vault>, Vault>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<AsyncValue<Vault>, Vault>,
        AsyncValue<Vault>,
        Object?,
        Object?>;
    return element.handleCreate(ref, build);
  }
}

@ProviderFor(pluginList)
final pluginListProvider = PluginListProvider._();

final class PluginListProvider extends $FunctionalProvider<
        AsyncValue<List<plugin_api.PluginInfo>>,
        List<plugin_api.PluginInfo>,
        FutureOr<List<plugin_api.PluginInfo>>>
    with
        $FutureModifier<List<plugin_api.PluginInfo>>,
        $FutureProvider<List<plugin_api.PluginInfo>> {
  PluginListProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'pluginListProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$pluginListHash();

  @$internal
  @override
  $FutureProviderElement<List<plugin_api.PluginInfo>> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<List<plugin_api.PluginInfo>> create(Ref ref) {
    return pluginList(ref);
  }
}

String _$pluginListHash() => r'f396f236f61820f586848210e153f83881ad09c1';

@ProviderFor(pluginMemoSections)
final pluginMemoSectionsProvider = PluginMemoSectionsFamily._();

final class PluginMemoSectionsProvider extends $FunctionalProvider<
        AsyncValue<List<plugin_api.MemoSection>>,
        List<plugin_api.MemoSection>,
        FutureOr<List<plugin_api.MemoSection>>>
    with
        $FutureModifier<List<plugin_api.MemoSection>>,
        $FutureProvider<List<plugin_api.MemoSection>> {
  PluginMemoSectionsProvider._(
      {required PluginMemoSectionsFamily super.from,
      required (
        List<int>,
        Coin,
      )
          super.argument})
      : super(
          retry: null,
          name: r'pluginMemoSectionsProvider',
          isAutoDispose: true,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$pluginMemoSectionsHash();

  @override
  String toString() {
    return r'pluginMemoSectionsProvider'
        ''
        '$argument';
  }

  @$internal
  @override
  $FutureProviderElement<List<plugin_api.MemoSection>> $createElement(
          $ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<List<plugin_api.MemoSection>> create(Ref ref) {
    final argument = this.argument as (
      List<int>,
      Coin,
    );
    return pluginMemoSections(
      ref,
      argument.$1,
      argument.$2,
    );
  }

  @override
  bool operator ==(Object other) {
    return other is PluginMemoSectionsProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$pluginMemoSectionsHash() =>
    r'ecd47c3bc96fdf29a00b04a6d8b8f97742208824';

final class PluginMemoSectionsFamily extends $Family
    with
        $FunctionalFamilyOverride<
            FutureOr<List<plugin_api.MemoSection>>,
            (
              List<int>,
              Coin,
            )> {
  PluginMemoSectionsFamily._()
      : super(
          retry: null,
          name: r'pluginMemoSectionsProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: true,
        );

  PluginMemoSectionsProvider call(
    List<int> memoBytes,
    Coin c,
  ) =>
      PluginMemoSectionsProvider._(argument: (
        memoBytes,
        c,
      ), from: this);

  @override
  String toString() => r'pluginMemoSectionsProvider';
}

/// Blocks destructive wallet actions (account deletion, vault sign-out,
/// wallet removal) while a voting submission run is in flight.

@ProviderFor(VotingSubmissionGuard)
final votingSubmissionGuardProvider = VotingSubmissionGuardProvider._();

/// Blocks destructive wallet actions (account deletion, vault sign-out,
/// wallet removal) while a voting submission run is in flight.
final class VotingSubmissionGuardProvider
    extends $NotifierProvider<VotingSubmissionGuard, bool> {
  /// Blocks destructive wallet actions (account deletion, vault sign-out,
  /// wallet removal) while a voting submission run is in flight.
  VotingSubmissionGuardProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'votingSubmissionGuardProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$votingSubmissionGuardHash();

  @$internal
  @override
  VotingSubmissionGuard create() => VotingSubmissionGuard();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(bool value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<bool>(value),
    );
  }
}

String _$votingSubmissionGuardHash() =>
    r'7fbcb88ac8361aa94083e9d98321f96c521a2777';

/// Blocks destructive wallet actions (account deletion, vault sign-out,
/// wallet removal) while a voting submission run is in flight.

abstract class _$VotingSubmissionGuard extends $Notifier<bool> {
  bool build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<bool, bool>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<bool, bool>, bool, Object?, Object?>;
    return element.handleCreate(ref, build);
  }
}

/// Submission job for one round. `prepare` persists the bundle layout and
/// returns the eligibility preview the UI shows before the voter commits;
/// `start` hands the round to the Rust run, which casts the votes and then
/// confirms the helper shares on its own task. The job owns the run's handle
/// and its status subscription, like the mempool listener owns the mempool
/// stream, so both outlive the page: leaving the round page does not stop
/// the run, and a page reopened mid-run finds the job still driving.

@ProviderFor(VotingDriveJob)
final votingDriveJobProvider = VotingDriveJobFamily._();

/// Submission job for one round. `prepare` persists the bundle layout and
/// returns the eligibility preview the UI shows before the voter commits;
/// `start` hands the round to the Rust run, which casts the votes and then
/// confirms the helper shares on its own task. The job owns the run's handle
/// and its status subscription, like the mempool listener owns the mempool
/// stream, so both outlive the page: leaving the round page does not stop
/// the run, and a page reopened mid-run finds the job still driving.
final class VotingDriveJobProvider
    extends $NotifierProvider<VotingDriveJob, VotingDriveJobState> {
  /// Submission job for one round. `prepare` persists the bundle layout and
  /// returns the eligibility preview the UI shows before the voter commits;
  /// `start` hands the round to the Rust run, which casts the votes and then
  /// confirms the helper shares on its own task. The job owns the run's handle
  /// and its status subscription, like the mempool listener owns the mempool
  /// stream, so both outlive the page: leaving the round page does not stop
  /// the run, and a page reopened mid-run finds the job still driving.
  VotingDriveJobProvider._(
      {required VotingDriveJobFamily super.from,
      required (
        String,
        int,
      )
          super.argument})
      : super(
          retry: null,
          name: r'votingDriveJobProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$votingDriveJobHash();

  @override
  String toString() {
    return r'votingDriveJobProvider'
        ''
        '$argument';
  }

  @$internal
  @override
  VotingDriveJob create() => VotingDriveJob();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(VotingDriveJobState value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<VotingDriveJobState>(value),
    );
  }

  @override
  bool operator ==(Object other) {
    return other is VotingDriveJobProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$votingDriveJobHash() => r'cd5a1079992e214d95f8aef51934666784b55da0';

/// Submission job for one round. `prepare` persists the bundle layout and
/// returns the eligibility preview the UI shows before the voter commits;
/// `start` hands the round to the Rust run, which casts the votes and then
/// confirms the helper shares on its own task. The job owns the run's handle
/// and its status subscription, like the mempool listener owns the mempool
/// stream, so both outlive the page: leaving the round page does not stop
/// the run, and a page reopened mid-run finds the job still driving.

final class VotingDriveJobFamily extends $Family
    with
        $ClassFamilyOverride<
            VotingDriveJob,
            VotingDriveJobState,
            VotingDriveJobState,
            VotingDriveJobState,
            (
              String,
              int,
            )> {
  VotingDriveJobFamily._()
      : super(
          retry: null,
          name: r'votingDriveJobProvider',
          dependencies: null,
          $allTransitiveDependencies: null,
          isAutoDispose: false,
        );

  /// Submission job for one round. `prepare` persists the bundle layout and
  /// returns the eligibility preview the UI shows before the voter commits;
  /// `start` hands the round to the Rust run, which casts the votes and then
  /// confirms the helper shares on its own task. The job owns the run's handle
  /// and its status subscription, like the mempool listener owns the mempool
  /// stream, so both outlive the page: leaving the round page does not stop
  /// the run, and a page reopened mid-run finds the job still driving.

  VotingDriveJobProvider call(
    String roundId,
    int account,
  ) =>
      VotingDriveJobProvider._(argument: (
        roundId,
        account,
      ), from: this);

  @override
  String toString() => r'votingDriveJobProvider';
}

/// Submission job for one round. `prepare` persists the bundle layout and
/// returns the eligibility preview the UI shows before the voter commits;
/// `start` hands the round to the Rust run, which casts the votes and then
/// confirms the helper shares on its own task. The job owns the run's handle
/// and its status subscription, like the mempool listener owns the mempool
/// stream, so both outlive the page: leaving the round page does not stop
/// the run, and a page reopened mid-run finds the job still driving.

abstract class _$VotingDriveJob extends $Notifier<VotingDriveJobState> {
  late final _$args = ref.$arg as (
    String,
    int,
  );
  String get roundId => _$args.$1;
  int get account => _$args.$2;

  VotingDriveJobState build(
    String roundId,
    int account,
  );
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<VotingDriveJobState, VotingDriveJobState>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<VotingDriveJobState, VotingDriveJobState>,
        VotingDriveJobState,
        Object?,
        Object?>;
    return element.handleCreate(
        ref,
        () => build(
              _$args.$1,
              _$args.$2,
            ));
  }
}

/// Re-runnable trigger to stop every live run. Backgrounding and wallet
/// switches invoke it so no run outlives its wallet; durable effects stay
/// and a later start re-plans from the sidecar. Each run's job sees the
/// cancelled snapshot on its stream and leaves the live index itself.

@ProviderFor(VotingDriveStopAll)
final votingDriveStopAllProvider = VotingDriveStopAllProvider._();

/// Re-runnable trigger to stop every live run. Backgrounding and wallet
/// switches invoke it so no run outlives its wallet; durable effects stay
/// and a later start re-plans from the sidecar. Each run's job sees the
/// cancelled snapshot on its stream and leaves the live index itself.
final class VotingDriveStopAllProvider
    extends $NotifierProvider<VotingDriveStopAll, void> {
  /// Re-runnable trigger to stop every live run. Backgrounding and wallet
  /// switches invoke it so no run outlives its wallet; durable effects stay
  /// and a later start re-plans from the sidecar. Each run's job sees the
  /// cancelled snapshot on its stream and leaves the live index itself.
  VotingDriveStopAllProvider._()
      : super(
          from: null,
          argument: null,
          retry: null,
          name: r'votingDriveStopAllProvider',
          isAutoDispose: false,
          dependencies: null,
          $allTransitiveDependencies: null,
        );

  @override
  String debugGetCreateSourceHash() => _$votingDriveStopAllHash();

  @$internal
  @override
  VotingDriveStopAll create() => VotingDriveStopAll();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(void value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<void>(value),
    );
  }
}

String _$votingDriveStopAllHash() =>
    r'c780396697a6bd180706666e1ae62b95f09286bc';

/// Re-runnable trigger to stop every live run. Backgrounding and wallet
/// switches invoke it so no run outlives its wallet; durable effects stay
/// and a later start re-plans from the sidecar. Each run's job sees the
/// cancelled snapshot on its stream and leaves the live index itself.

abstract class _$VotingDriveStopAll extends $Notifier<void> {
  void build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<void, void>;
    final element = ref.element as $ClassProviderElement<
        AnyNotifier<void, void>, void, Object?, Object?>;
    return element.handleCreate(ref, build);
  }
}
