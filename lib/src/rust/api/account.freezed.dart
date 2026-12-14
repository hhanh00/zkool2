// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'account.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;

/// @nodoc
mixin _$Account {
  int get coin;
  int get id;
  String get name;
  String? get seed;
  String? get passphrase;
  int get aindex;
  int get dindex;
  Uint8List? get icon;
  bool get useInternal;
  int get birth;
  Folder get folder;
  int get position;
  bool get hidden;
  bool get saved;
  bool get enabled;
  bool get internal;
  int get hw;
  int get height;
  int get time;
  BigInt get balance;
  bool get incomingOnly;
  bool get frost;
  bool get fixedInternalChange;

  /// Create a copy of Account
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $AccountCopyWith<Account> get copyWith =>
      _$AccountCopyWithImpl<Account>(this as Account, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as Account;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is Account &&
            (identical(other.coin, _this.coin) || other.coin == _this.coin) &&
            (identical(other.id, _this.id) || other.id == _this.id) &&
            (identical(other.name, _this.name) || other.name == _this.name) &&
            (identical(other.seed, _this.seed) || other.seed == _this.seed) &&
            (identical(other.passphrase, _this.passphrase) ||
                other.passphrase == _this.passphrase) &&
            (identical(other.aindex, _this.aindex) ||
                other.aindex == _this.aindex) &&
            (identical(other.dindex, _this.dindex) ||
                other.dindex == _this.dindex) &&
            const DeepCollectionEquality().equals(other.icon, _this.icon) &&
            (identical(other.useInternal, _this.useInternal) ||
                other.useInternal == _this.useInternal) &&
            (identical(other.birth, _this.birth) ||
                other.birth == _this.birth) &&
            (identical(other.folder, _this.folder) ||
                other.folder == _this.folder) &&
            (identical(other.position, _this.position) ||
                other.position == _this.position) &&
            (identical(other.hidden, _this.hidden) ||
                other.hidden == _this.hidden) &&
            (identical(other.saved, _this.saved) ||
                other.saved == _this.saved) &&
            (identical(other.enabled, _this.enabled) ||
                other.enabled == _this.enabled) &&
            (identical(other.internal, _this.internal) ||
                other.internal == _this.internal) &&
            (identical(other.hw, _this.hw) || other.hw == _this.hw) &&
            (identical(other.height, _this.height) ||
                other.height == _this.height) &&
            (identical(other.time, _this.time) || other.time == _this.time) &&
            (identical(other.balance, _this.balance) ||
                other.balance == _this.balance) &&
            (identical(other.incomingOnly, _this.incomingOnly) ||
                other.incomingOnly == _this.incomingOnly) &&
            (identical(other.frost, _this.frost) ||
                other.frost == _this.frost) &&
            (identical(other.fixedInternalChange, _this.fixedInternalChange) ||
                other.fixedInternalChange == _this.fixedInternalChange));
  }

  @override
  int get hashCode {
    final _this = this as Account;
    return Object.hashAll([
      runtimeType,
      _this.coin,
      _this.id,
      _this.name,
      _this.seed,
      _this.passphrase,
      _this.aindex,
      _this.dindex,
      const DeepCollectionEquality().hash(_this.icon),
      _this.useInternal,
      _this.birth,
      _this.folder,
      _this.position,
      _this.hidden,
      _this.saved,
      _this.enabled,
      _this.internal,
      _this.hw,
      _this.height,
      _this.time,
      _this.balance,
      _this.incomingOnly,
      _this.frost,
      _this.fixedInternalChange
    ]);
  }

  @override
  String toString() {
    final _this = this as Account;
    return 'Account(coin: ${_this.coin}, id: ${_this.id}, name: ${_this.name}, seed: ${_this.seed}, passphrase: ${_this.passphrase}, aindex: ${_this.aindex}, dindex: ${_this.dindex}, icon: ${_this.icon}, useInternal: ${_this.useInternal}, birth: ${_this.birth}, folder: ${_this.folder}, position: ${_this.position}, hidden: ${_this.hidden}, saved: ${_this.saved}, enabled: ${_this.enabled}, internal: ${_this.internal}, hw: ${_this.hw}, height: ${_this.height}, time: ${_this.time}, balance: ${_this.balance}, incomingOnly: ${_this.incomingOnly}, frost: ${_this.frost}, fixedInternalChange: ${_this.fixedInternalChange})';
  }
}

/// @nodoc
abstract mixin class $AccountCopyWith<$Res> {
  factory $AccountCopyWith(Account value, $Res Function(Account) _then) =
      _$AccountCopyWithImpl;
  @useResult
  $Res call(
      {int coin,
      int id,
      String name,
      String? seed,
      String? passphrase,
      int aindex,
      int dindex,
      Uint8List? icon,
      bool useInternal,
      int birth,
      Folder folder,
      int position,
      bool hidden,
      bool saved,
      bool enabled,
      bool internal,
      int hw,
      int height,
      int time,
      BigInt balance,
      bool incomingOnly,
      bool frost,
      bool fixedInternalChange});

  $FolderCopyWith<$Res> get folder;
}

/// @nodoc
class _$AccountCopyWithImpl<$Res> implements $AccountCopyWith<$Res> {
  _$AccountCopyWithImpl(this._self, this._then);

  final Account _self;
  final $Res Function(Account) _then;

  /// Create a copy of Account
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? coin = null,
    Object? id = null,
    Object? name = null,
    Object? seed = freezed,
    Object? passphrase = freezed,
    Object? aindex = null,
    Object? dindex = null,
    Object? icon = freezed,
    Object? useInternal = null,
    Object? birth = null,
    Object? folder = null,
    Object? position = null,
    Object? hidden = null,
    Object? saved = null,
    Object? enabled = null,
    Object? internal = null,
    Object? hw = null,
    Object? height = null,
    Object? time = null,
    Object? balance = null,
    Object? incomingOnly = null,
    Object? frost = null,
    Object? fixedInternalChange = null,
  }) {
    return _then(Account(
      coin: null == coin
          ? _self.coin
          : coin // ignore: cast_nullable_to_non_nullable
              as int,
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      name: null == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String,
      seed: freezed == seed
          ? _self.seed
          : seed // ignore: cast_nullable_to_non_nullable
              as String?,
      passphrase: freezed == passphrase
          ? _self.passphrase
          : passphrase // ignore: cast_nullable_to_non_nullable
              as String?,
      aindex: null == aindex
          ? _self.aindex
          : aindex // ignore: cast_nullable_to_non_nullable
              as int,
      dindex: null == dindex
          ? _self.dindex
          : dindex // ignore: cast_nullable_to_non_nullable
              as int,
      icon: freezed == icon
          ? _self.icon
          : icon // ignore: cast_nullable_to_non_nullable
              as Uint8List?,
      useInternal: null == useInternal
          ? _self.useInternal
          : useInternal // ignore: cast_nullable_to_non_nullable
              as bool,
      birth: null == birth
          ? _self.birth
          : birth // ignore: cast_nullable_to_non_nullable
              as int,
      folder: null == folder
          ? _self.folder
          : folder // ignore: cast_nullable_to_non_nullable
              as Folder,
      position: null == position
          ? _self.position
          : position // ignore: cast_nullable_to_non_nullable
              as int,
      hidden: null == hidden
          ? _self.hidden
          : hidden // ignore: cast_nullable_to_non_nullable
              as bool,
      saved: null == saved
          ? _self.saved
          : saved // ignore: cast_nullable_to_non_nullable
              as bool,
      enabled: null == enabled
          ? _self.enabled
          : enabled // ignore: cast_nullable_to_non_nullable
              as bool,
      internal: null == internal
          ? _self.internal
          : internal // ignore: cast_nullable_to_non_nullable
              as bool,
      hw: null == hw
          ? _self.hw
          : hw // ignore: cast_nullable_to_non_nullable
              as int,
      height: null == height
          ? _self.height
          : height // ignore: cast_nullable_to_non_nullable
              as int,
      time: null == time
          ? _self.time
          : time // ignore: cast_nullable_to_non_nullable
              as int,
      balance: null == balance
          ? _self.balance
          : balance // ignore: cast_nullable_to_non_nullable
              as BigInt,
      incomingOnly: null == incomingOnly
          ? _self.incomingOnly
          : incomingOnly // ignore: cast_nullable_to_non_nullable
              as bool,
      frost: null == frost
          ? _self.frost
          : frost // ignore: cast_nullable_to_non_nullable
              as bool,
      fixedInternalChange: null == fixedInternalChange
          ? _self.fixedInternalChange
          : fixedInternalChange // ignore: cast_nullable_to_non_nullable
              as bool,
    ));
  }

  /// Create a copy of Account
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $FolderCopyWith<$Res> get folder {
    return $FolderCopyWith<$Res>(_self.folder, (value) {
      return _then(_self.copyWith(folder: value));
    });
  }
}

/// Adds pattern-matching-related methods to [Account].
extension AccountPatterns on Account {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_Account value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Account() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_Account value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Account():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_Account value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Account() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(
            int coin,
            int id,
            String name,
            String? seed,
            String? passphrase,
            int aindex,
            int dindex,
            Uint8List? icon,
            bool useInternal,
            int birth,
            Folder folder,
            int position,
            bool hidden,
            bool saved,
            bool enabled,
            bool internal,
            int hw,
            int height,
            int time,
            BigInt balance,
            bool incomingOnly,
            bool frost,
            bool fixedInternalChange)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Account() when $default != null:
        return $default(
            _that.coin,
            _that.id,
            _that.name,
            _that.seed,
            _that.passphrase,
            _that.aindex,
            _that.dindex,
            _that.icon,
            _that.useInternal,
            _that.birth,
            _that.folder,
            _that.position,
            _that.hidden,
            _that.saved,
            _that.enabled,
            _that.internal,
            _that.hw,
            _that.height,
            _that.time,
            _that.balance,
            _that.incomingOnly,
            _that.frost,
            _that.fixedInternalChange);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(
            int coin,
            int id,
            String name,
            String? seed,
            String? passphrase,
            int aindex,
            int dindex,
            Uint8List? icon,
            bool useInternal,
            int birth,
            Folder folder,
            int position,
            bool hidden,
            bool saved,
            bool enabled,
            bool internal,
            int hw,
            int height,
            int time,
            BigInt balance,
            bool incomingOnly,
            bool frost,
            bool fixedInternalChange)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Account():
        return $default(
            _that.coin,
            _that.id,
            _that.name,
            _that.seed,
            _that.passphrase,
            _that.aindex,
            _that.dindex,
            _that.icon,
            _that.useInternal,
            _that.birth,
            _that.folder,
            _that.position,
            _that.hidden,
            _that.saved,
            _that.enabled,
            _that.internal,
            _that.hw,
            _that.height,
            _that.time,
            _that.balance,
            _that.incomingOnly,
            _that.frost,
            _that.fixedInternalChange);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(
            int coin,
            int id,
            String name,
            String? seed,
            String? passphrase,
            int aindex,
            int dindex,
            Uint8List? icon,
            bool useInternal,
            int birth,
            Folder folder,
            int position,
            bool hidden,
            bool saved,
            bool enabled,
            bool internal,
            int hw,
            int height,
            int time,
            BigInt balance,
            bool incomingOnly,
            bool frost,
            bool fixedInternalChange)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Account() when $default != null:
        return $default(
            _that.coin,
            _that.id,
            _that.name,
            _that.seed,
            _that.passphrase,
            _that.aindex,
            _that.dindex,
            _that.icon,
            _that.useInternal,
            _that.birth,
            _that.folder,
            _that.position,
            _that.hidden,
            _that.saved,
            _that.enabled,
            _that.internal,
            _that.hw,
            _that.height,
            _that.time,
            _that.balance,
            _that.incomingOnly,
            _that.frost,
            _that.fixedInternalChange);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _Account implements Account {
  const _Account(
      {required this.coin,
      required this.id,
      required this.name,
      this.seed,
      this.passphrase,
      required this.aindex,
      required this.dindex,
      this.icon,
      required this.useInternal,
      required this.birth,
      required this.folder,
      required this.position,
      required this.hidden,
      required this.saved,
      required this.enabled,
      required this.internal,
      required this.hw,
      required this.height,
      required this.time,
      required this.balance,
      required this.incomingOnly,
      required this.frost,
      required this.fixedInternalChange});

  @override
  final int coin;
  @override
  final int id;
  @override
  final String name;
  @override
  final String? seed;
  @override
  final String? passphrase;
  @override
  final int aindex;
  @override
  final int dindex;
  @override
  final Uint8List? icon;
  @override
  final bool useInternal;
  @override
  final int birth;
  @override
  final Folder folder;
  @override
  final int position;
  @override
  final bool hidden;
  @override
  final bool saved;
  @override
  final bool enabled;
  @override
  final bool internal;
  @override
  final int hw;
  @override
  final int height;
  @override
  final int time;
  @override
  final BigInt balance;
  @override
  final bool incomingOnly;
  @override
  final bool frost;
  @override
  final bool fixedInternalChange;

  /// Create a copy of Account
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$AccountCopyWith<_Account> get copyWith =>
      __$AccountCopyWithImpl<_Account>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _Account &&
            (identical(other.coin, coin) || other.coin == coin) &&
            (identical(other.id, id) || other.id == id) &&
            (identical(other.name, name) || other.name == name) &&
            (identical(other.seed, seed) || other.seed == seed) &&
            (identical(other.passphrase, passphrase) ||
                other.passphrase == passphrase) &&
            (identical(other.aindex, aindex) || other.aindex == aindex) &&
            (identical(other.dindex, dindex) || other.dindex == dindex) &&
            const DeepCollectionEquality().equals(other.icon, icon) &&
            (identical(other.useInternal, useInternal) ||
                other.useInternal == useInternal) &&
            (identical(other.birth, birth) || other.birth == birth) &&
            (identical(other.folder, folder) || other.folder == folder) &&
            (identical(other.position, position) ||
                other.position == position) &&
            (identical(other.hidden, hidden) || other.hidden == hidden) &&
            (identical(other.saved, saved) || other.saved == saved) &&
            (identical(other.enabled, enabled) || other.enabled == enabled) &&
            (identical(other.internal, internal) ||
                other.internal == internal) &&
            (identical(other.hw, hw) || other.hw == hw) &&
            (identical(other.height, height) || other.height == height) &&
            (identical(other.time, time) || other.time == time) &&
            (identical(other.balance, balance) || other.balance == balance) &&
            (identical(other.incomingOnly, incomingOnly) ||
                other.incomingOnly == incomingOnly) &&
            (identical(other.frost, frost) || other.frost == frost) &&
            (identical(other.fixedInternalChange, fixedInternalChange) ||
                other.fixedInternalChange == fixedInternalChange));
  }

  @override
  int get hashCode {
    return Object.hashAll([
      runtimeType,
      coin,
      id,
      name,
      seed,
      passphrase,
      aindex,
      dindex,
      const DeepCollectionEquality().hash(icon),
      useInternal,
      birth,
      folder,
      position,
      hidden,
      saved,
      enabled,
      internal,
      hw,
      height,
      time,
      balance,
      incomingOnly,
      frost,
      fixedInternalChange
    ]);
  }

  @override
  String toString() {
    return 'Account(coin: $coin, id: $id, name: $name, seed: $seed, passphrase: $passphrase, aindex: $aindex, dindex: $dindex, icon: $icon, useInternal: $useInternal, birth: $birth, folder: $folder, position: $position, hidden: $hidden, saved: $saved, enabled: $enabled, internal: $internal, hw: $hw, height: $height, time: $time, balance: $balance, incomingOnly: $incomingOnly, frost: $frost, fixedInternalChange: $fixedInternalChange)';
  }
}

/// @nodoc
abstract mixin class _$AccountCopyWith<$Res> implements $AccountCopyWith<$Res> {
  factory _$AccountCopyWith(_Account value, $Res Function(_Account) _then) =
      __$AccountCopyWithImpl;
  @override
  @useResult
  $Res call(
      {int coin,
      int id,
      String name,
      String? seed,
      String? passphrase,
      int aindex,
      int dindex,
      Uint8List? icon,
      bool useInternal,
      int birth,
      Folder folder,
      int position,
      bool hidden,
      bool saved,
      bool enabled,
      bool internal,
      int hw,
      int height,
      int time,
      BigInt balance,
      bool incomingOnly,
      bool frost,
      bool fixedInternalChange});

  @override
  $FolderCopyWith<$Res> get folder;
}

/// @nodoc
class __$AccountCopyWithImpl<$Res> implements _$AccountCopyWith<$Res> {
  __$AccountCopyWithImpl(this._self, this._then);

  final _Account _self;
  final $Res Function(_Account) _then;

  /// Create a copy of Account
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? coin = null,
    Object? id = null,
    Object? name = null,
    Object? seed = freezed,
    Object? passphrase = freezed,
    Object? aindex = null,
    Object? dindex = null,
    Object? icon = freezed,
    Object? useInternal = null,
    Object? birth = null,
    Object? folder = null,
    Object? position = null,
    Object? hidden = null,
    Object? saved = null,
    Object? enabled = null,
    Object? internal = null,
    Object? hw = null,
    Object? height = null,
    Object? time = null,
    Object? balance = null,
    Object? incomingOnly = null,
    Object? frost = null,
    Object? fixedInternalChange = null,
  }) {
    return _then(_Account(
      coin: null == coin
          ? _self.coin
          : coin // ignore: cast_nullable_to_non_nullable
              as int,
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      name: null == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String,
      seed: freezed == seed
          ? _self.seed
          : seed // ignore: cast_nullable_to_non_nullable
              as String?,
      passphrase: freezed == passphrase
          ? _self.passphrase
          : passphrase // ignore: cast_nullable_to_non_nullable
              as String?,
      aindex: null == aindex
          ? _self.aindex
          : aindex // ignore: cast_nullable_to_non_nullable
              as int,
      dindex: null == dindex
          ? _self.dindex
          : dindex // ignore: cast_nullable_to_non_nullable
              as int,
      icon: freezed == icon
          ? _self.icon
          : icon // ignore: cast_nullable_to_non_nullable
              as Uint8List?,
      useInternal: null == useInternal
          ? _self.useInternal
          : useInternal // ignore: cast_nullable_to_non_nullable
              as bool,
      birth: null == birth
          ? _self.birth
          : birth // ignore: cast_nullable_to_non_nullable
              as int,
      folder: null == folder
          ? _self.folder
          : folder // ignore: cast_nullable_to_non_nullable
              as Folder,
      position: null == position
          ? _self.position
          : position // ignore: cast_nullable_to_non_nullable
              as int,
      hidden: null == hidden
          ? _self.hidden
          : hidden // ignore: cast_nullable_to_non_nullable
              as bool,
      saved: null == saved
          ? _self.saved
          : saved // ignore: cast_nullable_to_non_nullable
              as bool,
      enabled: null == enabled
          ? _self.enabled
          : enabled // ignore: cast_nullable_to_non_nullable
              as bool,
      internal: null == internal
          ? _self.internal
          : internal // ignore: cast_nullable_to_non_nullable
              as bool,
      hw: null == hw
          ? _self.hw
          : hw // ignore: cast_nullable_to_non_nullable
              as int,
      height: null == height
          ? _self.height
          : height // ignore: cast_nullable_to_non_nullable
              as int,
      time: null == time
          ? _self.time
          : time // ignore: cast_nullable_to_non_nullable
              as int,
      balance: null == balance
          ? _self.balance
          : balance // ignore: cast_nullable_to_non_nullable
              as BigInt,
      incomingOnly: null == incomingOnly
          ? _self.incomingOnly
          : incomingOnly // ignore: cast_nullable_to_non_nullable
              as bool,
      frost: null == frost
          ? _self.frost
          : frost // ignore: cast_nullable_to_non_nullable
              as bool,
      fixedInternalChange: null == fixedInternalChange
          ? _self.fixedInternalChange
          : fixedInternalChange // ignore: cast_nullable_to_non_nullable
              as bool,
    ));
  }

  /// Create a copy of Account
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $FolderCopyWith<$Res> get folder {
    return $FolderCopyWith<$Res>(_self.folder, (value) {
      return _then(_self.copyWith(folder: value));
    });
  }
}

/// @nodoc
mixin _$AccountUpdate {
  int get coin;
  int get id;
  String? get name;
  Uint8List? get icon;
  int? get birth;
  int get folder;
  bool? get hidden;
  bool? get enabled;
  bool? get useInternal;

  /// Create a copy of AccountUpdate
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $AccountUpdateCopyWith<AccountUpdate> get copyWith =>
      _$AccountUpdateCopyWithImpl<AccountUpdate>(
          this as AccountUpdate, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as AccountUpdate;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is AccountUpdate &&
            (identical(other.coin, _this.coin) || other.coin == _this.coin) &&
            (identical(other.id, _this.id) || other.id == _this.id) &&
            (identical(other.name, _this.name) || other.name == _this.name) &&
            const DeepCollectionEquality().equals(other.icon, _this.icon) &&
            (identical(other.birth, _this.birth) ||
                other.birth == _this.birth) &&
            (identical(other.folder, _this.folder) ||
                other.folder == _this.folder) &&
            (identical(other.hidden, _this.hidden) ||
                other.hidden == _this.hidden) &&
            (identical(other.enabled, _this.enabled) ||
                other.enabled == _this.enabled) &&
            (identical(other.useInternal, _this.useInternal) ||
                other.useInternal == _this.useInternal));
  }

  @override
  int get hashCode {
    final _this = this as AccountUpdate;
    return Object.hash(
        runtimeType,
        _this.coin,
        _this.id,
        _this.name,
        const DeepCollectionEquality().hash(_this.icon),
        _this.birth,
        _this.folder,
        _this.hidden,
        _this.enabled,
        _this.useInternal);
  }

  @override
  String toString() {
    final _this = this as AccountUpdate;
    return 'AccountUpdate(coin: ${_this.coin}, id: ${_this.id}, name: ${_this.name}, icon: ${_this.icon}, birth: ${_this.birth}, folder: ${_this.folder}, hidden: ${_this.hidden}, enabled: ${_this.enabled}, useInternal: ${_this.useInternal})';
  }
}

/// @nodoc
abstract mixin class $AccountUpdateCopyWith<$Res> {
  factory $AccountUpdateCopyWith(
          AccountUpdate value, $Res Function(AccountUpdate) _then) =
      _$AccountUpdateCopyWithImpl;
  @useResult
  $Res call(
      {int coin,
      int id,
      String? name,
      Uint8List? icon,
      int? birth,
      int folder,
      bool? hidden,
      bool? enabled,
      bool? useInternal});
}

/// @nodoc
class _$AccountUpdateCopyWithImpl<$Res>
    implements $AccountUpdateCopyWith<$Res> {
  _$AccountUpdateCopyWithImpl(this._self, this._then);

  final AccountUpdate _self;
  final $Res Function(AccountUpdate) _then;

  /// Create a copy of AccountUpdate
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? coin = null,
    Object? id = null,
    Object? name = freezed,
    Object? icon = freezed,
    Object? birth = freezed,
    Object? folder = null,
    Object? hidden = freezed,
    Object? enabled = freezed,
    Object? useInternal = freezed,
  }) {
    return _then(AccountUpdate(
      coin: null == coin
          ? _self.coin
          : coin // ignore: cast_nullable_to_non_nullable
              as int,
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      name: freezed == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String?,
      icon: freezed == icon
          ? _self.icon
          : icon // ignore: cast_nullable_to_non_nullable
              as Uint8List?,
      birth: freezed == birth
          ? _self.birth
          : birth // ignore: cast_nullable_to_non_nullable
              as int?,
      folder: null == folder
          ? _self.folder
          : folder // ignore: cast_nullable_to_non_nullable
              as int,
      hidden: freezed == hidden
          ? _self.hidden
          : hidden // ignore: cast_nullable_to_non_nullable
              as bool?,
      enabled: freezed == enabled
          ? _self.enabled
          : enabled // ignore: cast_nullable_to_non_nullable
              as bool?,
      useInternal: freezed == useInternal
          ? _self.useInternal
          : useInternal // ignore: cast_nullable_to_non_nullable
              as bool?,
    ));
  }
}

/// Adds pattern-matching-related methods to [AccountUpdate].
extension AccountUpdatePatterns on AccountUpdate {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_AccountUpdate value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _AccountUpdate() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_AccountUpdate value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountUpdate():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_AccountUpdate value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountUpdate() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(
            int coin,
            int id,
            String? name,
            Uint8List? icon,
            int? birth,
            int folder,
            bool? hidden,
            bool? enabled,
            bool? useInternal)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _AccountUpdate() when $default != null:
        return $default(
            _that.coin,
            _that.id,
            _that.name,
            _that.icon,
            _that.birth,
            _that.folder,
            _that.hidden,
            _that.enabled,
            _that.useInternal);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(
            int coin,
            int id,
            String? name,
            Uint8List? icon,
            int? birth,
            int folder,
            bool? hidden,
            bool? enabled,
            bool? useInternal)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountUpdate():
        return $default(
            _that.coin,
            _that.id,
            _that.name,
            _that.icon,
            _that.birth,
            _that.folder,
            _that.hidden,
            _that.enabled,
            _that.useInternal);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(
            int coin,
            int id,
            String? name,
            Uint8List? icon,
            int? birth,
            int folder,
            bool? hidden,
            bool? enabled,
            bool? useInternal)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountUpdate() when $default != null:
        return $default(
            _that.coin,
            _that.id,
            _that.name,
            _that.icon,
            _that.birth,
            _that.folder,
            _that.hidden,
            _that.enabled,
            _that.useInternal);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _AccountUpdate implements AccountUpdate {
  const _AccountUpdate(
      {required this.coin,
      required this.id,
      this.name,
      this.icon,
      this.birth,
      required this.folder,
      this.hidden,
      this.enabled,
      this.useInternal});

  @override
  final int coin;
  @override
  final int id;
  @override
  final String? name;
  @override
  final Uint8List? icon;
  @override
  final int? birth;
  @override
  final int folder;
  @override
  final bool? hidden;
  @override
  final bool? enabled;
  @override
  final bool? useInternal;

  /// Create a copy of AccountUpdate
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$AccountUpdateCopyWith<_AccountUpdate> get copyWith =>
      __$AccountUpdateCopyWithImpl<_AccountUpdate>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _AccountUpdate &&
            (identical(other.coin, coin) || other.coin == coin) &&
            (identical(other.id, id) || other.id == id) &&
            (identical(other.name, name) || other.name == name) &&
            const DeepCollectionEquality().equals(other.icon, icon) &&
            (identical(other.birth, birth) || other.birth == birth) &&
            (identical(other.folder, folder) || other.folder == folder) &&
            (identical(other.hidden, hidden) || other.hidden == hidden) &&
            (identical(other.enabled, enabled) || other.enabled == enabled) &&
            (identical(other.useInternal, useInternal) ||
                other.useInternal == useInternal));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        coin,
        id,
        name,
        const DeepCollectionEquality().hash(icon),
        birth,
        folder,
        hidden,
        enabled,
        useInternal);
  }

  @override
  String toString() {
    return 'AccountUpdate(coin: $coin, id: $id, name: $name, icon: $icon, birth: $birth, folder: $folder, hidden: $hidden, enabled: $enabled, useInternal: $useInternal)';
  }
}

/// @nodoc
abstract mixin class _$AccountUpdateCopyWith<$Res>
    implements $AccountUpdateCopyWith<$Res> {
  factory _$AccountUpdateCopyWith(
          _AccountUpdate value, $Res Function(_AccountUpdate) _then) =
      __$AccountUpdateCopyWithImpl;
  @override
  @useResult
  $Res call(
      {int coin,
      int id,
      String? name,
      Uint8List? icon,
      int? birth,
      int folder,
      bool? hidden,
      bool? enabled,
      bool? useInternal});
}

/// @nodoc
class __$AccountUpdateCopyWithImpl<$Res>
    implements _$AccountUpdateCopyWith<$Res> {
  __$AccountUpdateCopyWithImpl(this._self, this._then);

  final _AccountUpdate _self;
  final $Res Function(_AccountUpdate) _then;

  /// Create a copy of AccountUpdate
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? coin = null,
    Object? id = null,
    Object? name = freezed,
    Object? icon = freezed,
    Object? birth = freezed,
    Object? folder = null,
    Object? hidden = freezed,
    Object? enabled = freezed,
    Object? useInternal = freezed,
  }) {
    return _then(_AccountUpdate(
      coin: null == coin
          ? _self.coin
          : coin // ignore: cast_nullable_to_non_nullable
              as int,
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      name: freezed == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String?,
      icon: freezed == icon
          ? _self.icon
          : icon // ignore: cast_nullable_to_non_nullable
              as Uint8List?,
      birth: freezed == birth
          ? _self.birth
          : birth // ignore: cast_nullable_to_non_nullable
              as int?,
      folder: null == folder
          ? _self.folder
          : folder // ignore: cast_nullable_to_non_nullable
              as int,
      hidden: freezed == hidden
          ? _self.hidden
          : hidden // ignore: cast_nullable_to_non_nullable
              as bool?,
      enabled: freezed == enabled
          ? _self.enabled
          : enabled // ignore: cast_nullable_to_non_nullable
              as bool?,
      useInternal: freezed == useInternal
          ? _self.useInternal
          : useInternal // ignore: cast_nullable_to_non_nullable
              as bool?,
    ));
  }
}

/// @nodoc
mixin _$Category {
  int get id;
  String get name;
  bool get isIncome;

  /// Create a copy of Category
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $CategoryCopyWith<Category> get copyWith =>
      _$CategoryCopyWithImpl<Category>(this as Category, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as Category;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is Category &&
            (identical(other.id, _this.id) || other.id == _this.id) &&
            (identical(other.name, _this.name) || other.name == _this.name) &&
            (identical(other.isIncome, _this.isIncome) ||
                other.isIncome == _this.isIncome));
  }

  @override
  int get hashCode {
    final _this = this as Category;
    return Object.hash(runtimeType, _this.id, _this.name, _this.isIncome);
  }

  @override
  String toString() {
    final _this = this as Category;
    return 'Category(id: ${_this.id}, name: ${_this.name}, isIncome: ${_this.isIncome})';
  }
}

/// @nodoc
abstract mixin class $CategoryCopyWith<$Res> {
  factory $CategoryCopyWith(Category value, $Res Function(Category) _then) =
      _$CategoryCopyWithImpl;
  @useResult
  $Res call({int id, String name, bool isIncome});
}

/// @nodoc
class _$CategoryCopyWithImpl<$Res> implements $CategoryCopyWith<$Res> {
  _$CategoryCopyWithImpl(this._self, this._then);

  final Category _self;
  final $Res Function(Category) _then;

  /// Create a copy of Category
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? id = null,
    Object? name = null,
    Object? isIncome = null,
  }) {
    return _then(Category(
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      name: null == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String,
      isIncome: null == isIncome
          ? _self.isIncome
          : isIncome // ignore: cast_nullable_to_non_nullable
              as bool,
    ));
  }
}

/// Adds pattern-matching-related methods to [Category].
extension CategoryPatterns on Category {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_Category value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Category() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_Category value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Category():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_Category value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Category() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(int id, String name, bool isIncome)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Category() when $default != null:
        return $default(_that.id, _that.name, _that.isIncome);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(int id, String name, bool isIncome) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Category():
        return $default(_that.id, _that.name, _that.isIncome);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(int id, String name, bool isIncome)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Category() when $default != null:
        return $default(_that.id, _that.name, _that.isIncome);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _Category implements Category {
  const _Category(
      {required this.id, required this.name, required this.isIncome});

  @override
  final int id;
  @override
  final String name;
  @override
  final bool isIncome;

  /// Create a copy of Category
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$CategoryCopyWith<_Category> get copyWith =>
      __$CategoryCopyWithImpl<_Category>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _Category &&
            (identical(other.id, id) || other.id == id) &&
            (identical(other.name, name) || other.name == name) &&
            (identical(other.isIncome, isIncome) ||
                other.isIncome == isIncome));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, id, name, isIncome);
  }

  @override
  String toString() {
    return 'Category(id: $id, name: $name, isIncome: $isIncome)';
  }
}

/// @nodoc
abstract mixin class _$CategoryCopyWith<$Res>
    implements $CategoryCopyWith<$Res> {
  factory _$CategoryCopyWith(_Category value, $Res Function(_Category) _then) =
      __$CategoryCopyWithImpl;
  @override
  @useResult
  $Res call({int id, String name, bool isIncome});
}

/// @nodoc
class __$CategoryCopyWithImpl<$Res> implements _$CategoryCopyWith<$Res> {
  __$CategoryCopyWithImpl(this._self, this._then);

  final _Category _self;
  final $Res Function(_Category) _then;

  /// Create a copy of Category
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? id = null,
    Object? name = null,
    Object? isIncome = null,
  }) {
    return _then(_Category(
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      name: null == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String,
      isIncome: null == isIncome
          ? _self.isIncome
          : isIncome // ignore: cast_nullable_to_non_nullable
              as bool,
    ));
  }
}

/// @nodoc
mixin _$Folder {
  int get id;
  String get name;

  /// Create a copy of Folder
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $FolderCopyWith<Folder> get copyWith =>
      _$FolderCopyWithImpl<Folder>(this as Folder, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as Folder;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is Folder &&
            (identical(other.id, _this.id) || other.id == _this.id) &&
            (identical(other.name, _this.name) || other.name == _this.name));
  }

  @override
  int get hashCode {
    final _this = this as Folder;
    return Object.hash(runtimeType, _this.id, _this.name);
  }

  @override
  String toString() {
    final _this = this as Folder;
    return 'Folder(id: ${_this.id}, name: ${_this.name})';
  }
}

/// @nodoc
abstract mixin class $FolderCopyWith<$Res> {
  factory $FolderCopyWith(Folder value, $Res Function(Folder) _then) =
      _$FolderCopyWithImpl;
  @useResult
  $Res call({int id, String name});
}

/// @nodoc
class _$FolderCopyWithImpl<$Res> implements $FolderCopyWith<$Res> {
  _$FolderCopyWithImpl(this._self, this._then);

  final Folder _self;
  final $Res Function(Folder) _then;

  /// Create a copy of Folder
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? id = null,
    Object? name = null,
  }) {
    return _then(Folder(
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      name: null == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String,
    ));
  }
}

/// Adds pattern-matching-related methods to [Folder].
extension FolderPatterns on Folder {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_Folder value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Folder() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_Folder value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Folder():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_Folder value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Folder() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(int id, String name)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Folder() when $default != null:
        return $default(_that.id, _that.name);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(int id, String name) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Folder():
        return $default(_that.id, _that.name);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(int id, String name)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Folder() when $default != null:
        return $default(_that.id, _that.name);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _Folder implements Folder {
  const _Folder({required this.id, required this.name});

  @override
  final int id;
  @override
  final String name;

  /// Create a copy of Folder
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$FolderCopyWith<_Folder> get copyWith =>
      __$FolderCopyWithImpl<_Folder>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _Folder &&
            (identical(other.id, id) || other.id == id) &&
            (identical(other.name, name) || other.name == name));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, id, name);
  }

  @override
  String toString() {
    return 'Folder(id: $id, name: $name)';
  }
}

/// @nodoc
abstract mixin class _$FolderCopyWith<$Res> implements $FolderCopyWith<$Res> {
  factory _$FolderCopyWith(_Folder value, $Res Function(_Folder) _then) =
      __$FolderCopyWithImpl;
  @override
  @useResult
  $Res call({int id, String name});
}

/// @nodoc
class __$FolderCopyWithImpl<$Res> implements _$FolderCopyWith<$Res> {
  __$FolderCopyWithImpl(this._self, this._then);

  final _Folder _self;
  final $Res Function(_Folder) _then;

  /// Create a copy of Folder
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? id = null,
    Object? name = null,
  }) {
    return _then(_Folder(
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      name: null == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String,
    ));
  }
}

/// @nodoc
mixin _$FrostParams {
  int get id;
  int get n;
  int get t;
  int get dkgVersion;
  int? get sibling;
  bool get quantumRecoverable;

  /// Create a copy of FrostParams
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $FrostParamsCopyWith<FrostParams> get copyWith =>
      _$FrostParamsCopyWithImpl<FrostParams>(this as FrostParams, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as FrostParams;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is FrostParams &&
            (identical(other.id, _this.id) || other.id == _this.id) &&
            (identical(other.n, _this.n) || other.n == _this.n) &&
            (identical(other.t, _this.t) || other.t == _this.t) &&
            (identical(other.dkgVersion, _this.dkgVersion) ||
                other.dkgVersion == _this.dkgVersion) &&
            (identical(other.sibling, _this.sibling) ||
                other.sibling == _this.sibling) &&
            (identical(other.quantumRecoverable, _this.quantumRecoverable) ||
                other.quantumRecoverable == _this.quantumRecoverable));
  }

  @override
  int get hashCode {
    final _this = this as FrostParams;
    return Object.hash(runtimeType, _this.id, _this.n, _this.t,
        _this.dkgVersion, _this.sibling, _this.quantumRecoverable);
  }

  @override
  String toString() {
    final _this = this as FrostParams;
    return 'FrostParams(id: ${_this.id}, n: ${_this.n}, t: ${_this.t}, dkgVersion: ${_this.dkgVersion}, sibling: ${_this.sibling}, quantumRecoverable: ${_this.quantumRecoverable})';
  }
}

/// @nodoc
abstract mixin class $FrostParamsCopyWith<$Res> {
  factory $FrostParamsCopyWith(
          FrostParams value, $Res Function(FrostParams) _then) =
      _$FrostParamsCopyWithImpl;
  @useResult
  $Res call(
      {int id,
      int n,
      int t,
      int dkgVersion,
      int? sibling,
      bool quantumRecoverable});
}

/// @nodoc
class _$FrostParamsCopyWithImpl<$Res> implements $FrostParamsCopyWith<$Res> {
  _$FrostParamsCopyWithImpl(this._self, this._then);

  final FrostParams _self;
  final $Res Function(FrostParams) _then;

  /// Create a copy of FrostParams
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? id = null,
    Object? n = null,
    Object? t = null,
    Object? dkgVersion = null,
    Object? sibling = freezed,
    Object? quantumRecoverable = null,
  }) {
    return _then(FrostParams(
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      n: null == n
          ? _self.n
          : n // ignore: cast_nullable_to_non_nullable
              as int,
      t: null == t
          ? _self.t
          : t // ignore: cast_nullable_to_non_nullable
              as int,
      dkgVersion: null == dkgVersion
          ? _self.dkgVersion
          : dkgVersion // ignore: cast_nullable_to_non_nullable
              as int,
      sibling: freezed == sibling
          ? _self.sibling
          : sibling // ignore: cast_nullable_to_non_nullable
              as int?,
      quantumRecoverable: null == quantumRecoverable
          ? _self.quantumRecoverable
          : quantumRecoverable // ignore: cast_nullable_to_non_nullable
              as bool,
    ));
  }
}

/// Adds pattern-matching-related methods to [FrostParams].
extension FrostParamsPatterns on FrostParams {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_FrostParams value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _FrostParams() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_FrostParams value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _FrostParams():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_FrostParams value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _FrostParams() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(int id, int n, int t, int dkgVersion, int? sibling,
            bool quantumRecoverable)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _FrostParams() when $default != null:
        return $default(_that.id, _that.n, _that.t, _that.dkgVersion,
            _that.sibling, _that.quantumRecoverable);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(int id, int n, int t, int dkgVersion, int? sibling,
            bool quantumRecoverable)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _FrostParams():
        return $default(_that.id, _that.n, _that.t, _that.dkgVersion,
            _that.sibling, _that.quantumRecoverable);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(int id, int n, int t, int dkgVersion, int? sibling,
            bool quantumRecoverable)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _FrostParams() when $default != null:
        return $default(_that.id, _that.n, _that.t, _that.dkgVersion,
            _that.sibling, _that.quantumRecoverable);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _FrostParams implements FrostParams {
  const _FrostParams(
      {required this.id,
      required this.n,
      required this.t,
      required this.dkgVersion,
      this.sibling,
      required this.quantumRecoverable});

  @override
  final int id;
  @override
  final int n;
  @override
  final int t;
  @override
  final int dkgVersion;
  @override
  final int? sibling;
  @override
  final bool quantumRecoverable;

  /// Create a copy of FrostParams
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$FrostParamsCopyWith<_FrostParams> get copyWith =>
      __$FrostParamsCopyWithImpl<_FrostParams>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _FrostParams &&
            (identical(other.id, id) || other.id == id) &&
            (identical(other.n, n) || other.n == n) &&
            (identical(other.t, t) || other.t == t) &&
            (identical(other.dkgVersion, dkgVersion) ||
                other.dkgVersion == dkgVersion) &&
            (identical(other.sibling, sibling) || other.sibling == sibling) &&
            (identical(other.quantumRecoverable, quantumRecoverable) ||
                other.quantumRecoverable == quantumRecoverable));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType, id, n, t, dkgVersion, sibling, quantumRecoverable);
  }

  @override
  String toString() {
    return 'FrostParams(id: $id, n: $n, t: $t, dkgVersion: $dkgVersion, sibling: $sibling, quantumRecoverable: $quantumRecoverable)';
  }
}

/// @nodoc
abstract mixin class _$FrostParamsCopyWith<$Res>
    implements $FrostParamsCopyWith<$Res> {
  factory _$FrostParamsCopyWith(
          _FrostParams value, $Res Function(_FrostParams) _then) =
      __$FrostParamsCopyWithImpl;
  @override
  @useResult
  $Res call(
      {int id,
      int n,
      int t,
      int dkgVersion,
      int? sibling,
      bool quantumRecoverable});
}

/// @nodoc
class __$FrostParamsCopyWithImpl<$Res> implements _$FrostParamsCopyWith<$Res> {
  __$FrostParamsCopyWithImpl(this._self, this._then);

  final _FrostParams _self;
  final $Res Function(_FrostParams) _then;

  /// Create a copy of FrostParams
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? id = null,
    Object? n = null,
    Object? t = null,
    Object? dkgVersion = null,
    Object? sibling = freezed,
    Object? quantumRecoverable = null,
  }) {
    return _then(_FrostParams(
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      n: null == n
          ? _self.n
          : n // ignore: cast_nullable_to_non_nullable
              as int,
      t: null == t
          ? _self.t
          : t // ignore: cast_nullable_to_non_nullable
              as int,
      dkgVersion: null == dkgVersion
          ? _self.dkgVersion
          : dkgVersion // ignore: cast_nullable_to_non_nullable
              as int,
      sibling: freezed == sibling
          ? _self.sibling
          : sibling // ignore: cast_nullable_to_non_nullable
              as int?,
      quantumRecoverable: null == quantumRecoverable
          ? _self.quantumRecoverable
          : quantumRecoverable // ignore: cast_nullable_to_non_nullable
              as bool,
    ));
  }
}

/// @nodoc
mixin _$KeyFace {
  String get label;
  String? get value;
  String? get note;

  /// Create a copy of KeyFace
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $KeyFaceCopyWith<KeyFace> get copyWith =>
      _$KeyFaceCopyWithImpl<KeyFace>(this as KeyFace, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as KeyFace;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is KeyFace &&
            (identical(other.label, _this.label) ||
                other.label == _this.label) &&
            (identical(other.value, _this.value) ||
                other.value == _this.value) &&
            (identical(other.note, _this.note) || other.note == _this.note));
  }

  @override
  int get hashCode {
    final _this = this as KeyFace;
    return Object.hash(runtimeType, _this.label, _this.value, _this.note);
  }

  @override
  String toString() {
    final _this = this as KeyFace;
    return 'KeyFace(label: ${_this.label}, value: ${_this.value}, note: ${_this.note})';
  }
}

/// @nodoc
abstract mixin class $KeyFaceCopyWith<$Res> {
  factory $KeyFaceCopyWith(KeyFace value, $Res Function(KeyFace) _then) =
      _$KeyFaceCopyWithImpl;
  @useResult
  $Res call({String label, String? value, String? note});
}

/// @nodoc
class _$KeyFaceCopyWithImpl<$Res> implements $KeyFaceCopyWith<$Res> {
  _$KeyFaceCopyWithImpl(this._self, this._then);

  final KeyFace _self;
  final $Res Function(KeyFace) _then;

  /// Create a copy of KeyFace
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? label = null,
    Object? value = freezed,
    Object? note = freezed,
  }) {
    return _then(KeyFace(
      label: null == label
          ? _self.label
          : label // ignore: cast_nullable_to_non_nullable
              as String,
      value: freezed == value
          ? _self.value
          : value // ignore: cast_nullable_to_non_nullable
              as String?,
      note: freezed == note
          ? _self.note
          : note // ignore: cast_nullable_to_non_nullable
              as String?,
    ));
  }
}

/// Adds pattern-matching-related methods to [KeyFace].
extension KeyFacePatterns on KeyFace {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_KeyFace value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _KeyFace() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_KeyFace value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _KeyFace():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_KeyFace value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _KeyFace() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(String label, String? value, String? note)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _KeyFace() when $default != null:
        return $default(_that.label, _that.value, _that.note);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(String label, String? value, String? note) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _KeyFace():
        return $default(_that.label, _that.value, _that.note);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(String label, String? value, String? note)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _KeyFace() when $default != null:
        return $default(_that.label, _that.value, _that.note);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _KeyFace implements KeyFace {
  const _KeyFace({required this.label, this.value, this.note});

  @override
  final String label;
  @override
  final String? value;
  @override
  final String? note;

  /// Create a copy of KeyFace
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$KeyFaceCopyWith<_KeyFace> get copyWith =>
      __$KeyFaceCopyWithImpl<_KeyFace>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _KeyFace &&
            (identical(other.label, label) || other.label == label) &&
            (identical(other.value, value) || other.value == value) &&
            (identical(other.note, note) || other.note == note));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, label, value, note);
  }

  @override
  String toString() {
    return 'KeyFace(label: $label, value: $value, note: $note)';
  }
}

/// @nodoc
abstract mixin class _$KeyFaceCopyWith<$Res> implements $KeyFaceCopyWith<$Res> {
  factory _$KeyFaceCopyWith(_KeyFace value, $Res Function(_KeyFace) _then) =
      __$KeyFaceCopyWithImpl;
  @override
  @useResult
  $Res call({String label, String? value, String? note});
}

/// @nodoc
class __$KeyFaceCopyWithImpl<$Res> implements _$KeyFaceCopyWith<$Res> {
  __$KeyFaceCopyWithImpl(this._self, this._then);

  final _KeyFace _self;
  final $Res Function(_KeyFace) _then;

  /// Create a copy of KeyFace
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? label = null,
    Object? value = freezed,
    Object? note = freezed,
  }) {
    return _then(_KeyFace(
      label: null == label
          ? _self.label
          : label // ignore: cast_nullable_to_non_nullable
              as String,
      value: freezed == value
          ? _self.value
          : value // ignore: cast_nullable_to_non_nullable
              as String?,
      note: freezed == note
          ? _self.note
          : note // ignore: cast_nullable_to_non_nullable
              as String?,
    ));
  }
}

/// @nodoc
mixin _$KeyNode {
  String get name;
  bool get summary;
  KeyFace get secret;
  KeyFace get viewing;
  String? get detail;
  List<KeyNode> get children;

  /// Create a copy of KeyNode
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $KeyNodeCopyWith<KeyNode> get copyWith =>
      _$KeyNodeCopyWithImpl<KeyNode>(this as KeyNode, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as KeyNode;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is KeyNode &&
            (identical(other.name, _this.name) || other.name == _this.name) &&
            (identical(other.summary, _this.summary) ||
                other.summary == _this.summary) &&
            (identical(other.secret, _this.secret) ||
                other.secret == _this.secret) &&
            (identical(other.viewing, _this.viewing) ||
                other.viewing == _this.viewing) &&
            (identical(other.detail, _this.detail) ||
                other.detail == _this.detail) &&
            const DeepCollectionEquality()
                .equals(other.children, _this.children));
  }

  @override
  int get hashCode {
    final _this = this as KeyNode;
    return Object.hash(
        runtimeType,
        _this.name,
        _this.summary,
        _this.secret,
        _this.viewing,
        _this.detail,
        const DeepCollectionEquality().hash(_this.children));
  }

  @override
  String toString() {
    final _this = this as KeyNode;
    return 'KeyNode(name: ${_this.name}, summary: ${_this.summary}, secret: ${_this.secret}, viewing: ${_this.viewing}, detail: ${_this.detail}, children: ${_this.children})';
  }
}

/// @nodoc
abstract mixin class $KeyNodeCopyWith<$Res> {
  factory $KeyNodeCopyWith(KeyNode value, $Res Function(KeyNode) _then) =
      _$KeyNodeCopyWithImpl;
  @useResult
  $Res call(
      {String name,
      bool summary,
      KeyFace secret,
      KeyFace viewing,
      String? detail,
      List<KeyNode> children});

  $KeyFaceCopyWith<$Res> get secret;
  $KeyFaceCopyWith<$Res> get viewing;
}

/// @nodoc
class _$KeyNodeCopyWithImpl<$Res> implements $KeyNodeCopyWith<$Res> {
  _$KeyNodeCopyWithImpl(this._self, this._then);

  final KeyNode _self;
  final $Res Function(KeyNode) _then;

  /// Create a copy of KeyNode
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? name = null,
    Object? summary = null,
    Object? secret = null,
    Object? viewing = null,
    Object? detail = freezed,
    Object? children = null,
  }) {
    return _then(KeyNode(
      name: null == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String,
      summary: null == summary
          ? _self.summary
          : summary // ignore: cast_nullable_to_non_nullable
              as bool,
      secret: null == secret
          ? _self.secret
          : secret // ignore: cast_nullable_to_non_nullable
              as KeyFace,
      viewing: null == viewing
          ? _self.viewing
          : viewing // ignore: cast_nullable_to_non_nullable
              as KeyFace,
      detail: freezed == detail
          ? _self.detail
          : detail // ignore: cast_nullable_to_non_nullable
              as String?,
      children: null == children
          ? _self.children
          : children // ignore: cast_nullable_to_non_nullable
              as List<KeyNode>,
    ));
  }

  /// Create a copy of KeyNode
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $KeyFaceCopyWith<$Res> get secret {
    return $KeyFaceCopyWith<$Res>(_self.secret, (value) {
      return _then(_self.copyWith(secret: value));
    });
  }

  /// Create a copy of KeyNode
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $KeyFaceCopyWith<$Res> get viewing {
    return $KeyFaceCopyWith<$Res>(_self.viewing, (value) {
      return _then(_self.copyWith(viewing: value));
    });
  }
}

/// Adds pattern-matching-related methods to [KeyNode].
extension KeyNodePatterns on KeyNode {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_KeyNode value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _KeyNode() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_KeyNode value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _KeyNode():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_KeyNode value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _KeyNode() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(String name, bool summary, KeyFace secret, KeyFace viewing,
            String? detail, List<KeyNode> children)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _KeyNode() when $default != null:
        return $default(_that.name, _that.summary, _that.secret, _that.viewing,
            _that.detail, _that.children);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(String name, bool summary, KeyFace secret, KeyFace viewing,
            String? detail, List<KeyNode> children)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _KeyNode():
        return $default(_that.name, _that.summary, _that.secret, _that.viewing,
            _that.detail, _that.children);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(String name, bool summary, KeyFace secret,
            KeyFace viewing, String? detail, List<KeyNode> children)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _KeyNode() when $default != null:
        return $default(_that.name, _that.summary, _that.secret, _that.viewing,
            _that.detail, _that.children);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _KeyNode implements KeyNode {
  const _KeyNode(
      {required this.name,
      required this.summary,
      required this.secret,
      required this.viewing,
      this.detail,
      required List<KeyNode> children})
      : _children = children;

  @override
  final String name;
  @override
  final bool summary;
  @override
  final KeyFace secret;
  @override
  final KeyFace viewing;
  @override
  final String? detail;
  final List<KeyNode> _children;
  @override
  List<KeyNode> get children {
    if (_children is EqualUnmodifiableListView) return _children;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_children);
  }

  /// Create a copy of KeyNode
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$KeyNodeCopyWith<_KeyNode> get copyWith =>
      __$KeyNodeCopyWithImpl<_KeyNode>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _KeyNode &&
            (identical(other.name, name) || other.name == name) &&
            (identical(other.summary, summary) || other.summary == summary) &&
            (identical(other.secret, secret) || other.secret == secret) &&
            (identical(other.viewing, viewing) || other.viewing == viewing) &&
            (identical(other.detail, detail) || other.detail == detail) &&
            const DeepCollectionEquality().equals(other.children, _children));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, name, summary, secret, viewing, detail,
        const DeepCollectionEquality().hash(_children));
  }

  @override
  String toString() {
    return 'KeyNode(name: $name, summary: $summary, secret: $secret, viewing: $viewing, detail: $detail, children: $children)';
  }
}

/// @nodoc
abstract mixin class _$KeyNodeCopyWith<$Res> implements $KeyNodeCopyWith<$Res> {
  factory _$KeyNodeCopyWith(_KeyNode value, $Res Function(_KeyNode) _then) =
      __$KeyNodeCopyWithImpl;
  @override
  @useResult
  $Res call(
      {String name,
      bool summary,
      KeyFace secret,
      KeyFace viewing,
      String? detail,
      List<KeyNode> children});

  @override
  $KeyFaceCopyWith<$Res> get secret;
  @override
  $KeyFaceCopyWith<$Res> get viewing;
}

/// @nodoc
class __$KeyNodeCopyWithImpl<$Res> implements _$KeyNodeCopyWith<$Res> {
  __$KeyNodeCopyWithImpl(this._self, this._then);

  final _KeyNode _self;
  final $Res Function(_KeyNode) _then;

  /// Create a copy of KeyNode
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? name = null,
    Object? summary = null,
    Object? secret = null,
    Object? viewing = null,
    Object? detail = freezed,
    Object? children = null,
  }) {
    return _then(_KeyNode(
      name: null == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String,
      summary: null == summary
          ? _self.summary
          : summary // ignore: cast_nullable_to_non_nullable
              as bool,
      secret: null == secret
          ? _self.secret
          : secret // ignore: cast_nullable_to_non_nullable
              as KeyFace,
      viewing: null == viewing
          ? _self.viewing
          : viewing // ignore: cast_nullable_to_non_nullable
              as KeyFace,
      detail: freezed == detail
          ? _self.detail
          : detail // ignore: cast_nullable_to_non_nullable
              as String?,
      children: null == children
          ? _self._children
          : children // ignore: cast_nullable_to_non_nullable
              as List<KeyNode>,
    ));
  }

  /// Create a copy of KeyNode
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $KeyFaceCopyWith<$Res> get secret {
    return $KeyFaceCopyWith<$Res>(_self.secret, (value) {
      return _then(_self.copyWith(secret: value));
    });
  }

  /// Create a copy of KeyNode
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $KeyFaceCopyWith<$Res> get viewing {
    return $KeyFaceCopyWith<$Res>(_self.viewing, (value) {
      return _then(_self.copyWith(viewing: value));
    });
  }
}

/// @nodoc
mixin _$Memo {
  int get id;
  int get idTx;
  Uint8List get txid;
  int? get idNote;
  int get pool;
  int get height;
  int get vout;
  int get time;
  Uint8List get memoBytes;
  String? get memo;
  bool get isUserMemo;

  /// Create a copy of Memo
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $MemoCopyWith<Memo> get copyWith =>
      _$MemoCopyWithImpl<Memo>(this as Memo, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as Memo;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is Memo &&
            (identical(other.id, _this.id) || other.id == _this.id) &&
            (identical(other.idTx, _this.idTx) || other.idTx == _this.idTx) &&
            const DeepCollectionEquality().equals(other.txid, _this.txid) &&
            (identical(other.idNote, _this.idNote) ||
                other.idNote == _this.idNote) &&
            (identical(other.pool, _this.pool) || other.pool == _this.pool) &&
            (identical(other.height, _this.height) ||
                other.height == _this.height) &&
            (identical(other.vout, _this.vout) || other.vout == _this.vout) &&
            (identical(other.time, _this.time) || other.time == _this.time) &&
            const DeepCollectionEquality()
                .equals(other.memoBytes, _this.memoBytes) &&
            (identical(other.memo, _this.memo) || other.memo == _this.memo) &&
            (identical(other.isUserMemo, _this.isUserMemo) ||
                other.isUserMemo == _this.isUserMemo));
  }

  @override
  int get hashCode {
    final _this = this as Memo;
    return Object.hash(
        runtimeType,
        _this.id,
        _this.idTx,
        const DeepCollectionEquality().hash(_this.txid),
        _this.idNote,
        _this.pool,
        _this.height,
        _this.vout,
        _this.time,
        const DeepCollectionEquality().hash(_this.memoBytes),
        _this.memo,
        _this.isUserMemo);
  }

  @override
  String toString() {
    final _this = this as Memo;
    return 'Memo(id: ${_this.id}, idTx: ${_this.idTx}, txid: ${_this.txid}, idNote: ${_this.idNote}, pool: ${_this.pool}, height: ${_this.height}, vout: ${_this.vout}, time: ${_this.time}, memoBytes: ${_this.memoBytes}, memo: ${_this.memo}, isUserMemo: ${_this.isUserMemo})';
  }
}

/// @nodoc
abstract mixin class $MemoCopyWith<$Res> {
  factory $MemoCopyWith(Memo value, $Res Function(Memo) _then) =
      _$MemoCopyWithImpl;
  @useResult
  $Res call(
      {int id,
      int idTx,
      Uint8List txid,
      int? idNote,
      int pool,
      int height,
      int vout,
      int time,
      Uint8List memoBytes,
      String? memo,
      bool isUserMemo});
}

/// @nodoc
class _$MemoCopyWithImpl<$Res> implements $MemoCopyWith<$Res> {
  _$MemoCopyWithImpl(this._self, this._then);

  final Memo _self;
  final $Res Function(Memo) _then;

  /// Create a copy of Memo
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? id = null,
    Object? idTx = null,
    Object? txid = null,
    Object? idNote = freezed,
    Object? pool = null,
    Object? height = null,
    Object? vout = null,
    Object? time = null,
    Object? memoBytes = null,
    Object? memo = freezed,
    Object? isUserMemo = null,
  }) {
    return _then(Memo(
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      idTx: null == idTx
          ? _self.idTx
          : idTx // ignore: cast_nullable_to_non_nullable
              as int,
      txid: null == txid
          ? _self.txid
          : txid // ignore: cast_nullable_to_non_nullable
              as Uint8List,
      idNote: freezed == idNote
          ? _self.idNote
          : idNote // ignore: cast_nullable_to_non_nullable
              as int?,
      pool: null == pool
          ? _self.pool
          : pool // ignore: cast_nullable_to_non_nullable
              as int,
      height: null == height
          ? _self.height
          : height // ignore: cast_nullable_to_non_nullable
              as int,
      vout: null == vout
          ? _self.vout
          : vout // ignore: cast_nullable_to_non_nullable
              as int,
      time: null == time
          ? _self.time
          : time // ignore: cast_nullable_to_non_nullable
              as int,
      memoBytes: null == memoBytes
          ? _self.memoBytes
          : memoBytes // ignore: cast_nullable_to_non_nullable
              as Uint8List,
      memo: freezed == memo
          ? _self.memo
          : memo // ignore: cast_nullable_to_non_nullable
              as String?,
      isUserMemo: null == isUserMemo
          ? _self.isUserMemo
          : isUserMemo // ignore: cast_nullable_to_non_nullable
              as bool,
    ));
  }
}

/// Adds pattern-matching-related methods to [Memo].
extension MemoPatterns on Memo {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_Memo value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Memo() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_Memo value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Memo():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_Memo value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Memo() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(
            int id,
            int idTx,
            Uint8List txid,
            int? idNote,
            int pool,
            int height,
            int vout,
            int time,
            Uint8List memoBytes,
            String? memo,
            bool isUserMemo)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Memo() when $default != null:
        return $default(
            _that.id,
            _that.idTx,
            _that.txid,
            _that.idNote,
            _that.pool,
            _that.height,
            _that.vout,
            _that.time,
            _that.memoBytes,
            _that.memo,
            _that.isUserMemo);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(
            int id,
            int idTx,
            Uint8List txid,
            int? idNote,
            int pool,
            int height,
            int vout,
            int time,
            Uint8List memoBytes,
            String? memo,
            bool isUserMemo)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Memo():
        return $default(
            _that.id,
            _that.idTx,
            _that.txid,
            _that.idNote,
            _that.pool,
            _that.height,
            _that.vout,
            _that.time,
            _that.memoBytes,
            _that.memo,
            _that.isUserMemo);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(
            int id,
            int idTx,
            Uint8List txid,
            int? idNote,
            int pool,
            int height,
            int vout,
            int time,
            Uint8List memoBytes,
            String? memo,
            bool isUserMemo)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Memo() when $default != null:
        return $default(
            _that.id,
            _that.idTx,
            _that.txid,
            _that.idNote,
            _that.pool,
            _that.height,
            _that.vout,
            _that.time,
            _that.memoBytes,
            _that.memo,
            _that.isUserMemo);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _Memo implements Memo {
  const _Memo(
      {required this.id,
      required this.idTx,
      required this.txid,
      this.idNote,
      required this.pool,
      required this.height,
      required this.vout,
      required this.time,
      required this.memoBytes,
      this.memo,
      required this.isUserMemo});

  @override
  final int id;
  @override
  final int idTx;
  @override
  final Uint8List txid;
  @override
  final int? idNote;
  @override
  final int pool;
  @override
  final int height;
  @override
  final int vout;
  @override
  final int time;
  @override
  final Uint8List memoBytes;
  @override
  final String? memo;
  @override
  final bool isUserMemo;

  /// Create a copy of Memo
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$MemoCopyWith<_Memo> get copyWith =>
      __$MemoCopyWithImpl<_Memo>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _Memo &&
            (identical(other.id, id) || other.id == id) &&
            (identical(other.idTx, idTx) || other.idTx == idTx) &&
            const DeepCollectionEquality().equals(other.txid, txid) &&
            (identical(other.idNote, idNote) || other.idNote == idNote) &&
            (identical(other.pool, pool) || other.pool == pool) &&
            (identical(other.height, height) || other.height == height) &&
            (identical(other.vout, vout) || other.vout == vout) &&
            (identical(other.time, time) || other.time == time) &&
            const DeepCollectionEquality().equals(other.memoBytes, memoBytes) &&
            (identical(other.memo, memo) || other.memo == memo) &&
            (identical(other.isUserMemo, isUserMemo) ||
                other.isUserMemo == isUserMemo));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        id,
        idTx,
        const DeepCollectionEquality().hash(txid),
        idNote,
        pool,
        height,
        vout,
        time,
        const DeepCollectionEquality().hash(memoBytes),
        memo,
        isUserMemo);
  }

  @override
  String toString() {
    return 'Memo(id: $id, idTx: $idTx, txid: $txid, idNote: $idNote, pool: $pool, height: $height, vout: $vout, time: $time, memoBytes: $memoBytes, memo: $memo, isUserMemo: $isUserMemo)';
  }
}

/// @nodoc
abstract mixin class _$MemoCopyWith<$Res> implements $MemoCopyWith<$Res> {
  factory _$MemoCopyWith(_Memo value, $Res Function(_Memo) _then) =
      __$MemoCopyWithImpl;
  @override
  @useResult
  $Res call(
      {int id,
      int idTx,
      Uint8List txid,
      int? idNote,
      int pool,
      int height,
      int vout,
      int time,
      Uint8List memoBytes,
      String? memo,
      bool isUserMemo});
}

/// @nodoc
class __$MemoCopyWithImpl<$Res> implements _$MemoCopyWith<$Res> {
  __$MemoCopyWithImpl(this._self, this._then);

  final _Memo _self;
  final $Res Function(_Memo) _then;

  /// Create a copy of Memo
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? id = null,
    Object? idTx = null,
    Object? txid = null,
    Object? idNote = freezed,
    Object? pool = null,
    Object? height = null,
    Object? vout = null,
    Object? time = null,
    Object? memoBytes = null,
    Object? memo = freezed,
    Object? isUserMemo = null,
  }) {
    return _then(_Memo(
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      idTx: null == idTx
          ? _self.idTx
          : idTx // ignore: cast_nullable_to_non_nullable
              as int,
      txid: null == txid
          ? _self.txid
          : txid // ignore: cast_nullable_to_non_nullable
              as Uint8List,
      idNote: freezed == idNote
          ? _self.idNote
          : idNote // ignore: cast_nullable_to_non_nullable
              as int?,
      pool: null == pool
          ? _self.pool
          : pool // ignore: cast_nullable_to_non_nullable
              as int,
      height: null == height
          ? _self.height
          : height // ignore: cast_nullable_to_non_nullable
              as int,
      vout: null == vout
          ? _self.vout
          : vout // ignore: cast_nullable_to_non_nullable
              as int,
      time: null == time
          ? _self.time
          : time // ignore: cast_nullable_to_non_nullable
              as int,
      memoBytes: null == memoBytes
          ? _self.memoBytes
          : memoBytes // ignore: cast_nullable_to_non_nullable
              as Uint8List,
      memo: freezed == memo
          ? _self.memo
          : memo // ignore: cast_nullable_to_non_nullable
              as String?,
      isUserMemo: null == isUserMemo
          ? _self.isUserMemo
          : isUserMemo // ignore: cast_nullable_to_non_nullable
              as bool,
    ));
  }
}

/// @nodoc
mixin _$NewAccount {
  Uint8List? get icon;
  String get name;
  bool get restore;
  String get key;
  String? get passphrase;
  Uint8List? get fingerprint;
  int get aindex;
  int? get birth;
  String get folder;
  int? get pools;
  bool? get useInternal;
  bool get internal;
  int get hw;

  /// Create a copy of NewAccount
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $NewAccountCopyWith<NewAccount> get copyWith =>
      _$NewAccountCopyWithImpl<NewAccount>(this as NewAccount, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as NewAccount;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is NewAccount &&
            const DeepCollectionEquality().equals(other.icon, _this.icon) &&
            (identical(other.name, _this.name) || other.name == _this.name) &&
            (identical(other.restore, _this.restore) ||
                other.restore == _this.restore) &&
            (identical(other.key, _this.key) || other.key == _this.key) &&
            (identical(other.passphrase, _this.passphrase) ||
                other.passphrase == _this.passphrase) &&
            const DeepCollectionEquality()
                .equals(other.fingerprint, _this.fingerprint) &&
            (identical(other.aindex, _this.aindex) ||
                other.aindex == _this.aindex) &&
            (identical(other.birth, _this.birth) ||
                other.birth == _this.birth) &&
            (identical(other.folder, _this.folder) ||
                other.folder == _this.folder) &&
            (identical(other.pools, _this.pools) ||
                other.pools == _this.pools) &&
            (identical(other.useInternal, _this.useInternal) ||
                other.useInternal == _this.useInternal) &&
            (identical(other.internal, _this.internal) ||
                other.internal == _this.internal) &&
            (identical(other.hw, _this.hw) || other.hw == _this.hw));
  }

  @override
  int get hashCode {
    final _this = this as NewAccount;
    return Object.hash(
        runtimeType,
        const DeepCollectionEquality().hash(_this.icon),
        _this.name,
        _this.restore,
        _this.key,
        _this.passphrase,
        const DeepCollectionEquality().hash(_this.fingerprint),
        _this.aindex,
        _this.birth,
        _this.folder,
        _this.pools,
        _this.useInternal,
        _this.internal,
        _this.hw);
  }

  @override
  String toString() {
    final _this = this as NewAccount;
    return 'NewAccount(icon: ${_this.icon}, name: ${_this.name}, restore: ${_this.restore}, key: ${_this.key}, passphrase: ${_this.passphrase}, fingerprint: ${_this.fingerprint}, aindex: ${_this.aindex}, birth: ${_this.birth}, folder: ${_this.folder}, pools: ${_this.pools}, useInternal: ${_this.useInternal}, internal: ${_this.internal}, hw: ${_this.hw})';
  }
}

/// @nodoc
abstract mixin class $NewAccountCopyWith<$Res> {
  factory $NewAccountCopyWith(
          NewAccount value, $Res Function(NewAccount) _then) =
      _$NewAccountCopyWithImpl;
  @useResult
  $Res call(
      {Uint8List? icon,
      String name,
      bool restore,
      String key,
      String? passphrase,
      Uint8List? fingerprint,
      int aindex,
      int? birth,
      String folder,
      int? pools,
      bool? useInternal,
      bool internal,
      int hw});
}

/// @nodoc
class _$NewAccountCopyWithImpl<$Res> implements $NewAccountCopyWith<$Res> {
  _$NewAccountCopyWithImpl(this._self, this._then);

  final NewAccount _self;
  final $Res Function(NewAccount) _then;

  /// Create a copy of NewAccount
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? icon = freezed,
    Object? name = null,
    Object? restore = null,
    Object? key = null,
    Object? passphrase = freezed,
    Object? fingerprint = freezed,
    Object? aindex = null,
    Object? birth = freezed,
    Object? folder = null,
    Object? pools = freezed,
    Object? useInternal = freezed,
    Object? internal = null,
    Object? hw = null,
  }) {
    return _then(NewAccount(
      icon: freezed == icon
          ? _self.icon
          : icon // ignore: cast_nullable_to_non_nullable
              as Uint8List?,
      name: null == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String,
      restore: null == restore
          ? _self.restore
          : restore // ignore: cast_nullable_to_non_nullable
              as bool,
      key: null == key
          ? _self.key
          : key // ignore: cast_nullable_to_non_nullable
              as String,
      passphrase: freezed == passphrase
          ? _self.passphrase
          : passphrase // ignore: cast_nullable_to_non_nullable
              as String?,
      fingerprint: freezed == fingerprint
          ? _self.fingerprint
          : fingerprint // ignore: cast_nullable_to_non_nullable
              as Uint8List?,
      aindex: null == aindex
          ? _self.aindex
          : aindex // ignore: cast_nullable_to_non_nullable
              as int,
      birth: freezed == birth
          ? _self.birth
          : birth // ignore: cast_nullable_to_non_nullable
              as int?,
      folder: null == folder
          ? _self.folder
          : folder // ignore: cast_nullable_to_non_nullable
              as String,
      pools: freezed == pools
          ? _self.pools
          : pools // ignore: cast_nullable_to_non_nullable
              as int?,
      useInternal: freezed == useInternal
          ? _self.useInternal
          : useInternal // ignore: cast_nullable_to_non_nullable
              as bool?,
      internal: null == internal
          ? _self.internal
          : internal // ignore: cast_nullable_to_non_nullable
              as bool,
      hw: null == hw
          ? _self.hw
          : hw // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }
}

/// Adds pattern-matching-related methods to [NewAccount].
extension NewAccountPatterns on NewAccount {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_NewAccount value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _NewAccount() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_NewAccount value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _NewAccount():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_NewAccount value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _NewAccount() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(
            Uint8List? icon,
            String name,
            bool restore,
            String key,
            String? passphrase,
            Uint8List? fingerprint,
            int aindex,
            int? birth,
            String folder,
            int? pools,
            bool? useInternal,
            bool internal,
            int hw)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _NewAccount() when $default != null:
        return $default(
            _that.icon,
            _that.name,
            _that.restore,
            _that.key,
            _that.passphrase,
            _that.fingerprint,
            _that.aindex,
            _that.birth,
            _that.folder,
            _that.pools,
            _that.useInternal,
            _that.internal,
            _that.hw);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(
            Uint8List? icon,
            String name,
            bool restore,
            String key,
            String? passphrase,
            Uint8List? fingerprint,
            int aindex,
            int? birth,
            String folder,
            int? pools,
            bool? useInternal,
            bool internal,
            int hw)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _NewAccount():
        return $default(
            _that.icon,
            _that.name,
            _that.restore,
            _that.key,
            _that.passphrase,
            _that.fingerprint,
            _that.aindex,
            _that.birth,
            _that.folder,
            _that.pools,
            _that.useInternal,
            _that.internal,
            _that.hw);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(
            Uint8List? icon,
            String name,
            bool restore,
            String key,
            String? passphrase,
            Uint8List? fingerprint,
            int aindex,
            int? birth,
            String folder,
            int? pools,
            bool? useInternal,
            bool internal,
            int hw)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _NewAccount() when $default != null:
        return $default(
            _that.icon,
            _that.name,
            _that.restore,
            _that.key,
            _that.passphrase,
            _that.fingerprint,
            _that.aindex,
            _that.birth,
            _that.folder,
            _that.pools,
            _that.useInternal,
            _that.internal,
            _that.hw);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _NewAccount implements NewAccount {
  const _NewAccount(
      {this.icon,
      required this.name,
      required this.restore,
      required this.key,
      this.passphrase,
      this.fingerprint,
      required this.aindex,
      this.birth,
      required this.folder,
      this.pools,
      this.useInternal,
      required this.internal,
      required this.hw});

  @override
  final Uint8List? icon;
  @override
  final String name;
  @override
  final bool restore;
  @override
  final String key;
  @override
  final String? passphrase;
  @override
  final Uint8List? fingerprint;
  @override
  final int aindex;
  @override
  final int? birth;
  @override
  final String folder;
  @override
  final int? pools;
  @override
  final bool? useInternal;
  @override
  final bool internal;
  @override
  final int hw;

  /// Create a copy of NewAccount
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$NewAccountCopyWith<_NewAccount> get copyWith =>
      __$NewAccountCopyWithImpl<_NewAccount>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _NewAccount &&
            const DeepCollectionEquality().equals(other.icon, icon) &&
            (identical(other.name, name) || other.name == name) &&
            (identical(other.restore, restore) || other.restore == restore) &&
            (identical(other.key, key) || other.key == key) &&
            (identical(other.passphrase, passphrase) ||
                other.passphrase == passphrase) &&
            const DeepCollectionEquality()
                .equals(other.fingerprint, fingerprint) &&
            (identical(other.aindex, aindex) || other.aindex == aindex) &&
            (identical(other.birth, birth) || other.birth == birth) &&
            (identical(other.folder, folder) || other.folder == folder) &&
            (identical(other.pools, pools) || other.pools == pools) &&
            (identical(other.useInternal, useInternal) ||
                other.useInternal == useInternal) &&
            (identical(other.internal, internal) ||
                other.internal == internal) &&
            (identical(other.hw, hw) || other.hw == hw));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        const DeepCollectionEquality().hash(icon),
        name,
        restore,
        key,
        passphrase,
        const DeepCollectionEquality().hash(fingerprint),
        aindex,
        birth,
        folder,
        pools,
        useInternal,
        internal,
        hw);
  }

  @override
  String toString() {
    return 'NewAccount(icon: $icon, name: $name, restore: $restore, key: $key, passphrase: $passphrase, fingerprint: $fingerprint, aindex: $aindex, birth: $birth, folder: $folder, pools: $pools, useInternal: $useInternal, internal: $internal, hw: $hw)';
  }
}

/// @nodoc
abstract mixin class _$NewAccountCopyWith<$Res>
    implements $NewAccountCopyWith<$Res> {
  factory _$NewAccountCopyWith(
          _NewAccount value, $Res Function(_NewAccount) _then) =
      __$NewAccountCopyWithImpl;
  @override
  @useResult
  $Res call(
      {Uint8List? icon,
      String name,
      bool restore,
      String key,
      String? passphrase,
      Uint8List? fingerprint,
      int aindex,
      int? birth,
      String folder,
      int? pools,
      bool? useInternal,
      bool internal,
      int hw});
}

/// @nodoc
class __$NewAccountCopyWithImpl<$Res> implements _$NewAccountCopyWith<$Res> {
  __$NewAccountCopyWithImpl(this._self, this._then);

  final _NewAccount _self;
  final $Res Function(_NewAccount) _then;

  /// Create a copy of NewAccount
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? icon = freezed,
    Object? name = null,
    Object? restore = null,
    Object? key = null,
    Object? passphrase = freezed,
    Object? fingerprint = freezed,
    Object? aindex = null,
    Object? birth = freezed,
    Object? folder = null,
    Object? pools = freezed,
    Object? useInternal = freezed,
    Object? internal = null,
    Object? hw = null,
  }) {
    return _then(_NewAccount(
      icon: freezed == icon
          ? _self.icon
          : icon // ignore: cast_nullable_to_non_nullable
              as Uint8List?,
      name: null == name
          ? _self.name
          : name // ignore: cast_nullable_to_non_nullable
              as String,
      restore: null == restore
          ? _self.restore
          : restore // ignore: cast_nullable_to_non_nullable
              as bool,
      key: null == key
          ? _self.key
          : key // ignore: cast_nullable_to_non_nullable
              as String,
      passphrase: freezed == passphrase
          ? _self.passphrase
          : passphrase // ignore: cast_nullable_to_non_nullable
              as String?,
      fingerprint: freezed == fingerprint
          ? _self.fingerprint
          : fingerprint // ignore: cast_nullable_to_non_nullable
              as Uint8List?,
      aindex: null == aindex
          ? _self.aindex
          : aindex // ignore: cast_nullable_to_non_nullable
              as int,
      birth: freezed == birth
          ? _self.birth
          : birth // ignore: cast_nullable_to_non_nullable
              as int?,
      folder: null == folder
          ? _self.folder
          : folder // ignore: cast_nullable_to_non_nullable
              as String,
      pools: freezed == pools
          ? _self.pools
          : pools // ignore: cast_nullable_to_non_nullable
              as int?,
      useInternal: freezed == useInternal
          ? _self.useInternal
          : useInternal // ignore: cast_nullable_to_non_nullable
              as bool?,
      internal: null == internal
          ? _self.internal
          : internal // ignore: cast_nullable_to_non_nullable
              as bool,
      hw: null == hw
          ? _self.hw
          : hw // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }
}

/// @nodoc
mixin _$Seed {
  String get mnemonic;
  String get phrase;
  int get aindex;

  /// Create a copy of Seed
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $SeedCopyWith<Seed> get copyWith =>
      _$SeedCopyWithImpl<Seed>(this as Seed, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as Seed;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is Seed &&
            (identical(other.mnemonic, _this.mnemonic) ||
                other.mnemonic == _this.mnemonic) &&
            (identical(other.phrase, _this.phrase) ||
                other.phrase == _this.phrase) &&
            (identical(other.aindex, _this.aindex) ||
                other.aindex == _this.aindex));
  }

  @override
  int get hashCode {
    final _this = this as Seed;
    return Object.hash(runtimeType, _this.mnemonic, _this.phrase, _this.aindex);
  }

  @override
  String toString() {
    final _this = this as Seed;
    return 'Seed(mnemonic: ${_this.mnemonic}, phrase: ${_this.phrase}, aindex: ${_this.aindex})';
  }
}

/// @nodoc
abstract mixin class $SeedCopyWith<$Res> {
  factory $SeedCopyWith(Seed value, $Res Function(Seed) _then) =
      _$SeedCopyWithImpl;
  @useResult
  $Res call({String mnemonic, String phrase, int aindex});
}

/// @nodoc
class _$SeedCopyWithImpl<$Res> implements $SeedCopyWith<$Res> {
  _$SeedCopyWithImpl(this._self, this._then);

  final Seed _self;
  final $Res Function(Seed) _then;

  /// Create a copy of Seed
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? mnemonic = null,
    Object? phrase = null,
    Object? aindex = null,
  }) {
    return _then(Seed(
      mnemonic: null == mnemonic
          ? _self.mnemonic
          : mnemonic // ignore: cast_nullable_to_non_nullable
              as String,
      phrase: null == phrase
          ? _self.phrase
          : phrase // ignore: cast_nullable_to_non_nullable
              as String,
      aindex: null == aindex
          ? _self.aindex
          : aindex // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }
}

/// Adds pattern-matching-related methods to [Seed].
extension SeedPatterns on Seed {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_Seed value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Seed() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_Seed value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Seed():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_Seed value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Seed() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(String mnemonic, String phrase, int aindex)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Seed() when $default != null:
        return $default(_that.mnemonic, _that.phrase, _that.aindex);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(String mnemonic, String phrase, int aindex) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Seed():
        return $default(_that.mnemonic, _that.phrase, _that.aindex);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(String mnemonic, String phrase, int aindex)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Seed() when $default != null:
        return $default(_that.mnemonic, _that.phrase, _that.aindex);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _Seed implements Seed {
  const _Seed(
      {required this.mnemonic, required this.phrase, required this.aindex});

  @override
  final String mnemonic;
  @override
  final String phrase;
  @override
  final int aindex;

  /// Create a copy of Seed
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$SeedCopyWith<_Seed> get copyWith =>
      __$SeedCopyWithImpl<_Seed>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _Seed &&
            (identical(other.mnemonic, mnemonic) ||
                other.mnemonic == mnemonic) &&
            (identical(other.phrase, phrase) || other.phrase == phrase) &&
            (identical(other.aindex, aindex) || other.aindex == aindex));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, mnemonic, phrase, aindex);
  }

  @override
  String toString() {
    return 'Seed(mnemonic: $mnemonic, phrase: $phrase, aindex: $aindex)';
  }
}

/// @nodoc
abstract mixin class _$SeedCopyWith<$Res> implements $SeedCopyWith<$Res> {
  factory _$SeedCopyWith(_Seed value, $Res Function(_Seed) _then) =
      __$SeedCopyWithImpl;
  @override
  @useResult
  $Res call({String mnemonic, String phrase, int aindex});
}

/// @nodoc
class __$SeedCopyWithImpl<$Res> implements _$SeedCopyWith<$Res> {
  __$SeedCopyWithImpl(this._self, this._then);

  final _Seed _self;
  final $Res Function(_Seed) _then;

  /// Create a copy of Seed
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? mnemonic = null,
    Object? phrase = null,
    Object? aindex = null,
  }) {
    return _then(_Seed(
      mnemonic: null == mnemonic
          ? _self.mnemonic
          : mnemonic // ignore: cast_nullable_to_non_nullable
              as String,
      phrase: null == phrase
          ? _self.phrase
          : phrase // ignore: cast_nullable_to_non_nullable
              as String,
      aindex: null == aindex
          ? _self.aindex
          : aindex // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }
}

/// @nodoc
mixin _$Tx {
  int get id;
  int get account;
  Uint8List get txid;
  int get height;
  int get time;
  PlatformInt64 get value;
  PlatformInt64 get fee;
  int? get tpe;
  String? get category;
  PlatformInt64 get zsaValue;
  int? get assetId;
  String get assetDisplay;
  double? get price;
  String? get memo;
  bool get isUserMemo;
  String? get contactName;

  /// Create a copy of Tx
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $TxCopyWith<Tx> get copyWith => _$TxCopyWithImpl<Tx>(this as Tx, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as Tx;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is Tx &&
            (identical(other.id, _this.id) || other.id == _this.id) &&
            (identical(other.account, _this.account) ||
                other.account == _this.account) &&
            const DeepCollectionEquality().equals(other.txid, _this.txid) &&
            (identical(other.height, _this.height) ||
                other.height == _this.height) &&
            (identical(other.time, _this.time) || other.time == _this.time) &&
            (identical(other.value, _this.value) ||
                other.value == _this.value) &&
            (identical(other.fee, _this.fee) || other.fee == _this.fee) &&
            (identical(other.tpe, _this.tpe) || other.tpe == _this.tpe) &&
            (identical(other.category, _this.category) ||
                other.category == _this.category) &&
            (identical(other.zsaValue, _this.zsaValue) ||
                other.zsaValue == _this.zsaValue) &&
            (identical(other.assetId, _this.assetId) ||
                other.assetId == _this.assetId) &&
            (identical(other.assetDisplay, _this.assetDisplay) ||
                other.assetDisplay == _this.assetDisplay) &&
            (identical(other.price, _this.price) ||
                other.price == _this.price) &&
            (identical(other.memo, _this.memo) || other.memo == _this.memo) &&
            (identical(other.isUserMemo, _this.isUserMemo) ||
                other.isUserMemo == _this.isUserMemo) &&
            (identical(other.contactName, _this.contactName) ||
                other.contactName == _this.contactName));
  }

  @override
  int get hashCode {
    final _this = this as Tx;
    return Object.hash(
        runtimeType,
        _this.id,
        _this.account,
        const DeepCollectionEquality().hash(_this.txid),
        _this.height,
        _this.time,
        _this.value,
        _this.fee,
        _this.tpe,
        _this.category,
        _this.zsaValue,
        _this.assetId,
        _this.assetDisplay,
        _this.price,
        _this.memo,
        _this.isUserMemo,
        _this.contactName);
  }

  @override
  String toString() {
    final _this = this as Tx;
    return 'Tx(id: ${_this.id}, account: ${_this.account}, txid: ${_this.txid}, height: ${_this.height}, time: ${_this.time}, value: ${_this.value}, fee: ${_this.fee}, tpe: ${_this.tpe}, category: ${_this.category}, zsaValue: ${_this.zsaValue}, assetId: ${_this.assetId}, assetDisplay: ${_this.assetDisplay}, price: ${_this.price}, memo: ${_this.memo}, isUserMemo: ${_this.isUserMemo}, contactName: ${_this.contactName})';
  }
}

/// @nodoc
abstract mixin class $TxCopyWith<$Res> {
  factory $TxCopyWith(Tx value, $Res Function(Tx) _then) = _$TxCopyWithImpl;
  @useResult
  $Res call(
      {int id,
      int account,
      Uint8List txid,
      int height,
      int time,
      PlatformInt64 value,
      PlatformInt64 fee,
      int? tpe,
      String? category,
      PlatformInt64 zsaValue,
      int? assetId,
      String assetDisplay,
      double? price,
      String? memo,
      bool isUserMemo,
      String? contactName});
}

/// @nodoc
class _$TxCopyWithImpl<$Res> implements $TxCopyWith<$Res> {
  _$TxCopyWithImpl(this._self, this._then);

  final Tx _self;
  final $Res Function(Tx) _then;

  /// Create a copy of Tx
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? id = null,
    Object? account = null,
    Object? txid = null,
    Object? height = null,
    Object? time = null,
    Object? value = null,
    Object? fee = null,
    Object? tpe = freezed,
    Object? category = freezed,
    Object? zsaValue = null,
    Object? assetId = freezed,
    Object? assetDisplay = null,
    Object? price = freezed,
    Object? memo = freezed,
    Object? isUserMemo = null,
    Object? contactName = freezed,
  }) {
    return _then(Tx(
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      account: null == account
          ? _self.account
          : account // ignore: cast_nullable_to_non_nullable
              as int,
      txid: null == txid
          ? _self.txid
          : txid // ignore: cast_nullable_to_non_nullable
              as Uint8List,
      height: null == height
          ? _self.height
          : height // ignore: cast_nullable_to_non_nullable
              as int,
      time: null == time
          ? _self.time
          : time // ignore: cast_nullable_to_non_nullable
              as int,
      value: null == value
          ? _self.value
          : value // ignore: cast_nullable_to_non_nullable
              as PlatformInt64,
      fee: null == fee
          ? _self.fee
          : fee // ignore: cast_nullable_to_non_nullable
              as PlatformInt64,
      tpe: freezed == tpe
          ? _self.tpe
          : tpe // ignore: cast_nullable_to_non_nullable
              as int?,
      category: freezed == category
          ? _self.category
          : category // ignore: cast_nullable_to_non_nullable
              as String?,
      zsaValue: null == zsaValue
          ? _self.zsaValue
          : zsaValue // ignore: cast_nullable_to_non_nullable
              as PlatformInt64,
      assetId: freezed == assetId
          ? _self.assetId
          : assetId // ignore: cast_nullable_to_non_nullable
              as int?,
      assetDisplay: null == assetDisplay
          ? _self.assetDisplay
          : assetDisplay // ignore: cast_nullable_to_non_nullable
              as String,
      price: freezed == price
          ? _self.price
          : price // ignore: cast_nullable_to_non_nullable
              as double?,
      memo: freezed == memo
          ? _self.memo
          : memo // ignore: cast_nullable_to_non_nullable
              as String?,
      isUserMemo: null == isUserMemo
          ? _self.isUserMemo
          : isUserMemo // ignore: cast_nullable_to_non_nullable
              as bool,
      contactName: freezed == contactName
          ? _self.contactName
          : contactName // ignore: cast_nullable_to_non_nullable
              as String?,
    ));
  }
}

/// Adds pattern-matching-related methods to [Tx].
extension TxPatterns on Tx {
  /// A variant of `map` that fallback to returning `orElse`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeMap<TResult extends Object?>(
    TResult Function(_Tx value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Tx() when $default != null:
        return $default(_that);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// Callbacks receives the raw object, upcasted.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case final Subclass2 value:
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult map<TResult extends Object?>(
    TResult Function(_Tx value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Tx():
        return $default(_that);
    }
  }

  /// A variant of `map` that fallback to returning `null`.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case final Subclass value:
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? mapOrNull<TResult extends Object?>(
    TResult? Function(_Tx value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Tx() when $default != null:
        return $default(_that);
      case _:
        return null;
    }
  }

  /// A variant of `when` that fallback to an `orElse` callback.
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return orElse();
  /// }
  /// ```

  @optionalTypeArgs
  TResult maybeWhen<TResult extends Object?>(
    TResult Function(
            int id,
            int account,
            Uint8List txid,
            int height,
            int time,
            PlatformInt64 value,
            PlatformInt64 fee,
            int? tpe,
            String? category,
            PlatformInt64 zsaValue,
            int? assetId,
            String assetDisplay,
            double? price,
            String? memo,
            bool isUserMemo,
            String? contactName)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _Tx() when $default != null:
        return $default(
            _that.id,
            _that.account,
            _that.txid,
            _that.height,
            _that.time,
            _that.value,
            _that.fee,
            _that.tpe,
            _that.category,
            _that.zsaValue,
            _that.assetId,
            _that.assetDisplay,
            _that.price,
            _that.memo,
            _that.isUserMemo,
            _that.contactName);
      case _:
        return orElse();
    }
  }

  /// A `switch`-like method, using callbacks.
  ///
  /// As opposed to `map`, this offers destructuring.
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case Subclass2(:final field2):
  ///     return ...;
  /// }
  /// ```

  @optionalTypeArgs
  TResult when<TResult extends Object?>(
    TResult Function(
            int id,
            int account,
            Uint8List txid,
            int height,
            int time,
            PlatformInt64 value,
            PlatformInt64 fee,
            int? tpe,
            String? category,
            PlatformInt64 zsaValue,
            int? assetId,
            String assetDisplay,
            double? price,
            String? memo,
            bool isUserMemo,
            String? contactName)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Tx():
        return $default(
            _that.id,
            _that.account,
            _that.txid,
            _that.height,
            _that.time,
            _that.value,
            _that.fee,
            _that.tpe,
            _that.category,
            _that.zsaValue,
            _that.assetId,
            _that.assetDisplay,
            _that.price,
            _that.memo,
            _that.isUserMemo,
            _that.contactName);
    }
  }

  /// A variant of `when` that fallback to returning `null`
  ///
  /// It is equivalent to doing:
  /// ```dart
  /// switch (sealedClass) {
  ///   case Subclass(:final field):
  ///     return ...;
  ///   case _:
  ///     return null;
  /// }
  /// ```

  @optionalTypeArgs
  TResult? whenOrNull<TResult extends Object?>(
    TResult? Function(
            int id,
            int account,
            Uint8List txid,
            int height,
            int time,
            PlatformInt64 value,
            PlatformInt64 fee,
            int? tpe,
            String? category,
            PlatformInt64 zsaValue,
            int? assetId,
            String assetDisplay,
            double? price,
            String? memo,
            bool isUserMemo,
            String? contactName)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _Tx() when $default != null:
        return $default(
            _that.id,
            _that.account,
            _that.txid,
            _that.height,
            _that.time,
            _that.value,
            _that.fee,
            _that.tpe,
            _that.category,
            _that.zsaValue,
            _that.assetId,
            _that.assetDisplay,
            _that.price,
            _that.memo,
            _that.isUserMemo,
            _that.contactName);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _Tx implements Tx {
  const _Tx(
      {required this.id,
      required this.account,
      required this.txid,
      required this.height,
      required this.time,
      required this.value,
      required this.fee,
      this.tpe,
      this.category,
      required this.zsaValue,
      this.assetId,
      required this.assetDisplay,
      this.price,
      this.memo,
      required this.isUserMemo,
      this.contactName});

  @override
  final int id;
  @override
  final int account;
  @override
  final Uint8List txid;
  @override
  final int height;
  @override
  final int time;
  @override
  final PlatformInt64 value;
  @override
  final PlatformInt64 fee;
  @override
  final int? tpe;
  @override
  final String? category;
  @override
  final PlatformInt64 zsaValue;
  @override
  final int? assetId;
  @override
  final String assetDisplay;
  @override
  final double? price;
  @override
  final String? memo;
  @override
  final bool isUserMemo;
  @override
  final String? contactName;

  /// Create a copy of Tx
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$TxCopyWith<_Tx> get copyWith => __$TxCopyWithImpl<_Tx>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _Tx &&
            (identical(other.id, id) || other.id == id) &&
            (identical(other.account, account) || other.account == account) &&
            const DeepCollectionEquality().equals(other.txid, txid) &&
            (identical(other.height, height) || other.height == height) &&
            (identical(other.time, time) || other.time == time) &&
            (identical(other.value, value) || other.value == value) &&
            (identical(other.fee, fee) || other.fee == fee) &&
            (identical(other.tpe, tpe) || other.tpe == tpe) &&
            (identical(other.category, category) ||
                other.category == category) &&
            (identical(other.zsaValue, zsaValue) ||
                other.zsaValue == zsaValue) &&
            (identical(other.assetId, assetId) || other.assetId == assetId) &&
            (identical(other.assetDisplay, assetDisplay) ||
                other.assetDisplay == assetDisplay) &&
            (identical(other.price, price) || other.price == price) &&
            (identical(other.memo, memo) || other.memo == memo) &&
            (identical(other.isUserMemo, isUserMemo) ||
                other.isUserMemo == isUserMemo) &&
            (identical(other.contactName, contactName) ||
                other.contactName == contactName));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        id,
        account,
        const DeepCollectionEquality().hash(txid),
        height,
        time,
        value,
        fee,
        tpe,
        category,
        zsaValue,
        assetId,
        assetDisplay,
        price,
        memo,
        isUserMemo,
        contactName);
  }

  @override
  String toString() {
    return 'Tx(id: $id, account: $account, txid: $txid, height: $height, time: $time, value: $value, fee: $fee, tpe: $tpe, category: $category, zsaValue: $zsaValue, assetId: $assetId, assetDisplay: $assetDisplay, price: $price, memo: $memo, isUserMemo: $isUserMemo, contactName: $contactName)';
  }
}

/// @nodoc
abstract mixin class _$TxCopyWith<$Res> implements $TxCopyWith<$Res> {
  factory _$TxCopyWith(_Tx value, $Res Function(_Tx) _then) = __$TxCopyWithImpl;
  @override
  @useResult
  $Res call(
      {int id,
      int account,
      Uint8List txid,
      int height,
      int time,
      PlatformInt64 value,
      PlatformInt64 fee,
      int? tpe,
      String? category,
      PlatformInt64 zsaValue,
      int? assetId,
      String assetDisplay,
      double? price,
      String? memo,
      bool isUserMemo,
      String? contactName});
}

/// @nodoc
class __$TxCopyWithImpl<$Res> implements _$TxCopyWith<$Res> {
  __$TxCopyWithImpl(this._self, this._then);

  final _Tx _self;
  final $Res Function(_Tx) _then;

  /// Create a copy of Tx
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? id = null,
    Object? account = null,
    Object? txid = null,
    Object? height = null,
    Object? time = null,
    Object? value = null,
    Object? fee = null,
    Object? tpe = freezed,
    Object? category = freezed,
    Object? zsaValue = null,
    Object? assetId = freezed,
    Object? assetDisplay = null,
    Object? price = freezed,
    Object? memo = freezed,
    Object? isUserMemo = null,
    Object? contactName = freezed,
  }) {
    return _then(_Tx(
      id: null == id
          ? _self.id
          : id // ignore: cast_nullable_to_non_nullable
              as int,
      account: null == account
          ? _self.account
          : account // ignore: cast_nullable_to_non_nullable
              as int,
      txid: null == txid
          ? _self.txid
          : txid // ignore: cast_nullable_to_non_nullable
              as Uint8List,
      height: null == height
          ? _self.height
          : height // ignore: cast_nullable_to_non_nullable
              as int,
      time: null == time
          ? _self.time
          : time // ignore: cast_nullable_to_non_nullable
              as int,
      value: null == value
          ? _self.value
          : value // ignore: cast_nullable_to_non_nullable
              as PlatformInt64,
      fee: null == fee
          ? _self.fee
          : fee // ignore: cast_nullable_to_non_nullable
              as PlatformInt64,
      tpe: freezed == tpe
          ? _self.tpe
          : tpe // ignore: cast_nullable_to_non_nullable
              as int?,
      category: freezed == category
          ? _self.category
          : category // ignore: cast_nullable_to_non_nullable
              as String?,
      zsaValue: null == zsaValue
          ? _self.zsaValue
          : zsaValue // ignore: cast_nullable_to_non_nullable
              as PlatformInt64,
      assetId: freezed == assetId
          ? _self.assetId
          : assetId // ignore: cast_nullable_to_non_nullable
              as int?,
      assetDisplay: null == assetDisplay
          ? _self.assetDisplay
          : assetDisplay // ignore: cast_nullable_to_non_nullable
              as String,
      price: freezed == price
          ? _self.price
          : price // ignore: cast_nullable_to_non_nullable
              as double?,
      memo: freezed == memo
          ? _self.memo
          : memo // ignore: cast_nullable_to_non_nullable
              as String?,
      isUserMemo: null == isUserMemo
          ? _self.isUserMemo
          : isUserMemo // ignore: cast_nullable_to_non_nullable
              as bool,
      contactName: freezed == contactName
          ? _self.contactName
          : contactName // ignore: cast_nullable_to_non_nullable
              as String?,
    ));
  }
}

// dart format on
