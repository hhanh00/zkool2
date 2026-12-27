// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'store.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;

/// @nodoc
mixin _$SyncState {
  int get start;
  int get end;
  int get height;
  int get time;
  List<Account> get accounts;
  bool get cancelling;

  /// Null while nothing is running or waiting to retry.
  SyncKind? get kind;

  /// The retry about to run, or running until it makes progress, 1-based;
  /// 0 otherwise.
  int get attempt;

  /// Why the last run failed, while waiting for the next; null otherwise.
  String? get failure;

  /// What is left of that wait, counted down.
  int get retryInSeconds;

  /// The attempt, of [lookupAttempts], at a private lookup of the
  /// transparent addresses; 0 when there is none in progress.
  int get lookupAttempt;
  int get lookupAttempts;

  /// Create a copy of SyncState
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $SyncStateCopyWith<SyncState> get copyWith =>
      _$SyncStateCopyWithImpl<SyncState>(this as SyncState, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as SyncState;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is SyncState &&
            (identical(other.start, _this.start) ||
                other.start == _this.start) &&
            (identical(other.end, _this.end) || other.end == _this.end) &&
            (identical(other.height, _this.height) ||
                other.height == _this.height) &&
            (identical(other.time, _this.time) || other.time == _this.time) &&
            const DeepCollectionEquality()
                .equals(other.accounts, _this.accounts) &&
            (identical(other.cancelling, _this.cancelling) ||
                other.cancelling == _this.cancelling) &&
            (identical(other.kind, _this.kind) || other.kind == _this.kind) &&
            (identical(other.attempt, _this.attempt) ||
                other.attempt == _this.attempt) &&
            (identical(other.failure, _this.failure) ||
                other.failure == _this.failure) &&
            (identical(other.retryInSeconds, _this.retryInSeconds) ||
                other.retryInSeconds == _this.retryInSeconds) &&
            (identical(other.lookupAttempt, _this.lookupAttempt) ||
                other.lookupAttempt == _this.lookupAttempt) &&
            (identical(other.lookupAttempts, _this.lookupAttempts) ||
                other.lookupAttempts == _this.lookupAttempts));
  }

  @override
  int get hashCode {
    final _this = this as SyncState;
    return Object.hash(
        runtimeType,
        _this.start,
        _this.end,
        _this.height,
        _this.time,
        const DeepCollectionEquality().hash(_this.accounts),
        _this.cancelling,
        _this.kind,
        _this.attempt,
        _this.failure,
        _this.retryInSeconds,
        _this.lookupAttempt,
        _this.lookupAttempts);
  }

  @override
  String toString() {
    final _this = this as SyncState;
    return 'SyncState(start: ${_this.start}, end: ${_this.end}, height: ${_this.height}, time: ${_this.time}, accounts: ${_this.accounts}, cancelling: ${_this.cancelling}, kind: ${_this.kind}, attempt: ${_this.attempt}, failure: ${_this.failure}, retryInSeconds: ${_this.retryInSeconds}, lookupAttempt: ${_this.lookupAttempt}, lookupAttempts: ${_this.lookupAttempts})';
  }
}

/// @nodoc
abstract mixin class $SyncStateCopyWith<$Res> {
  factory $SyncStateCopyWith(SyncState value, $Res Function(SyncState) _then) =
      _$SyncStateCopyWithImpl;
  @useResult
  $Res call(
      {int start,
      int end,
      int height,
      int time,
      List<Account> accounts,
      bool cancelling,
      SyncKind? kind,
      int attempt,
      String? failure,
      int retryInSeconds,
      int lookupAttempt,
      int lookupAttempts});
}

/// @nodoc
class _$SyncStateCopyWithImpl<$Res> implements $SyncStateCopyWith<$Res> {
  _$SyncStateCopyWithImpl(this._self, this._then);

  final SyncState _self;
  final $Res Function(SyncState) _then;

  /// Create a copy of SyncState
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? start = null,
    Object? end = null,
    Object? height = null,
    Object? time = null,
    Object? accounts = null,
    Object? cancelling = null,
    Object? kind = freezed,
    Object? attempt = null,
    Object? failure = freezed,
    Object? retryInSeconds = null,
    Object? lookupAttempt = null,
    Object? lookupAttempts = null,
  }) {
    return _then(SyncState(
      start: null == start
          ? _self.start
          : start // ignore: cast_nullable_to_non_nullable
              as int,
      end: null == end
          ? _self.end
          : end // ignore: cast_nullable_to_non_nullable
              as int,
      height: null == height
          ? _self.height
          : height // ignore: cast_nullable_to_non_nullable
              as int,
      time: null == time
          ? _self.time
          : time // ignore: cast_nullable_to_non_nullable
              as int,
      accounts: null == accounts
          ? _self.accounts
          : accounts // ignore: cast_nullable_to_non_nullable
              as List<Account>,
      cancelling: null == cancelling
          ? _self.cancelling
          : cancelling // ignore: cast_nullable_to_non_nullable
              as bool,
      kind: freezed == kind
          ? _self.kind
          : kind // ignore: cast_nullable_to_non_nullable
              as SyncKind?,
      attempt: null == attempt
          ? _self.attempt
          : attempt // ignore: cast_nullable_to_non_nullable
              as int,
      failure: freezed == failure
          ? _self.failure
          : failure // ignore: cast_nullable_to_non_nullable
              as String?,
      retryInSeconds: null == retryInSeconds
          ? _self.retryInSeconds
          : retryInSeconds // ignore: cast_nullable_to_non_nullable
              as int,
      lookupAttempt: null == lookupAttempt
          ? _self.lookupAttempt
          : lookupAttempt // ignore: cast_nullable_to_non_nullable
              as int,
      lookupAttempts: null == lookupAttempts
          ? _self.lookupAttempts
          : lookupAttempts // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }
}

/// Adds pattern-matching-related methods to [SyncState].
extension SyncStatePatterns on SyncState {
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
    TResult Function(_SyncState value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _SyncState() when $default != null:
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
    TResult Function(_SyncState value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _SyncState():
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
    TResult? Function(_SyncState value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _SyncState() when $default != null:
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
            int start,
            int end,
            int height,
            int time,
            List<Account> accounts,
            bool cancelling,
            SyncKind? kind,
            int attempt,
            String? failure,
            int retryInSeconds,
            int lookupAttempt,
            int lookupAttempts)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _SyncState() when $default != null:
        return $default(
            _that.start,
            _that.end,
            _that.height,
            _that.time,
            _that.accounts,
            _that.cancelling,
            _that.kind,
            _that.attempt,
            _that.failure,
            _that.retryInSeconds,
            _that.lookupAttempt,
            _that.lookupAttempts);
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
            int start,
            int end,
            int height,
            int time,
            List<Account> accounts,
            bool cancelling,
            SyncKind? kind,
            int attempt,
            String? failure,
            int retryInSeconds,
            int lookupAttempt,
            int lookupAttempts)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _SyncState():
        return $default(
            _that.start,
            _that.end,
            _that.height,
            _that.time,
            _that.accounts,
            _that.cancelling,
            _that.kind,
            _that.attempt,
            _that.failure,
            _that.retryInSeconds,
            _that.lookupAttempt,
            _that.lookupAttempts);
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
            int start,
            int end,
            int height,
            int time,
            List<Account> accounts,
            bool cancelling,
            SyncKind? kind,
            int attempt,
            String? failure,
            int retryInSeconds,
            int lookupAttempt,
            int lookupAttempts)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _SyncState() when $default != null:
        return $default(
            _that.start,
            _that.end,
            _that.height,
            _that.time,
            _that.accounts,
            _that.cancelling,
            _that.kind,
            _that.attempt,
            _that.failure,
            _that.retryInSeconds,
            _that.lookupAttempt,
            _that.lookupAttempts);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _SyncState implements SyncState {
  _SyncState(
      {required this.start,
      required this.end,
      required this.height,
      required this.time,
      required List<Account> accounts,
      this.cancelling = false,
      this.kind,
      this.attempt = 0,
      this.failure,
      this.retryInSeconds = 0,
      this.lookupAttempt = 0,
      this.lookupAttempts = 0})
      : _accounts = accounts;

  @override
  final int start;
  @override
  final int end;
  @override
  final int height;
  @override
  final int time;
  final List<Account> _accounts;
  @override
  List<Account> get accounts {
    if (_accounts is EqualUnmodifiableListView) return _accounts;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_accounts);
  }

  @override
  @JsonKey()
  final bool cancelling;

  /// Null while nothing is running or waiting to retry.
  @override
  final SyncKind? kind;

  /// The retry about to run, or running until it makes progress, 1-based;
  /// 0 otherwise.
  @override
  @JsonKey()
  final int attempt;

  /// Why the last run failed, while waiting for the next; null otherwise.
  @override
  final String? failure;

  /// What is left of that wait, counted down.
  @override
  @JsonKey()
  final int retryInSeconds;

  /// The attempt, of [lookupAttempts], at a private lookup of the
  /// transparent addresses; 0 when there is none in progress.
  @override
  @JsonKey()
  final int lookupAttempt;
  @override
  @JsonKey()
  final int lookupAttempts;

  /// Create a copy of SyncState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$SyncStateCopyWith<_SyncState> get copyWith =>
      __$SyncStateCopyWithImpl<_SyncState>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _SyncState &&
            (identical(other.start, start) || other.start == start) &&
            (identical(other.end, end) || other.end == end) &&
            (identical(other.height, height) || other.height == height) &&
            (identical(other.time, time) || other.time == time) &&
            const DeepCollectionEquality().equals(other.accounts, _accounts) &&
            (identical(other.cancelling, cancelling) ||
                other.cancelling == cancelling) &&
            (identical(other.kind, kind) || other.kind == kind) &&
            (identical(other.attempt, attempt) || other.attempt == attempt) &&
            (identical(other.failure, failure) || other.failure == failure) &&
            (identical(other.retryInSeconds, retryInSeconds) ||
                other.retryInSeconds == retryInSeconds) &&
            (identical(other.lookupAttempt, lookupAttempt) ||
                other.lookupAttempt == lookupAttempt) &&
            (identical(other.lookupAttempts, lookupAttempts) ||
                other.lookupAttempts == lookupAttempts));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        start,
        end,
        height,
        time,
        const DeepCollectionEquality().hash(_accounts),
        cancelling,
        kind,
        attempt,
        failure,
        retryInSeconds,
        lookupAttempt,
        lookupAttempts);
  }

  @override
  String toString() {
    return 'SyncState(start: $start, end: $end, height: $height, time: $time, accounts: $accounts, cancelling: $cancelling, kind: $kind, attempt: $attempt, failure: $failure, retryInSeconds: $retryInSeconds, lookupAttempt: $lookupAttempt, lookupAttempts: $lookupAttempts)';
  }
}

/// @nodoc
abstract mixin class _$SyncStateCopyWith<$Res>
    implements $SyncStateCopyWith<$Res> {
  factory _$SyncStateCopyWith(
          _SyncState value, $Res Function(_SyncState) _then) =
      __$SyncStateCopyWithImpl;
  @override
  @useResult
  $Res call(
      {int start,
      int end,
      int height,
      int time,
      List<Account> accounts,
      bool cancelling,
      SyncKind? kind,
      int attempt,
      String? failure,
      int retryInSeconds,
      int lookupAttempt,
      int lookupAttempts});
}

/// @nodoc
class __$SyncStateCopyWithImpl<$Res> implements _$SyncStateCopyWith<$Res> {
  __$SyncStateCopyWithImpl(this._self, this._then);

  final _SyncState _self;
  final $Res Function(_SyncState) _then;

  /// Create a copy of SyncState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? start = null,
    Object? end = null,
    Object? height = null,
    Object? time = null,
    Object? accounts = null,
    Object? cancelling = null,
    Object? kind = freezed,
    Object? attempt = null,
    Object? failure = freezed,
    Object? retryInSeconds = null,
    Object? lookupAttempt = null,
    Object? lookupAttempts = null,
  }) {
    return _then(_SyncState(
      start: null == start
          ? _self.start
          : start // ignore: cast_nullable_to_non_nullable
              as int,
      end: null == end
          ? _self.end
          : end // ignore: cast_nullable_to_non_nullable
              as int,
      height: null == height
          ? _self.height
          : height // ignore: cast_nullable_to_non_nullable
              as int,
      time: null == time
          ? _self.time
          : time // ignore: cast_nullable_to_non_nullable
              as int,
      accounts: null == accounts
          ? _self._accounts
          : accounts // ignore: cast_nullable_to_non_nullable
              as List<Account>,
      cancelling: null == cancelling
          ? _self.cancelling
          : cancelling // ignore: cast_nullable_to_non_nullable
              as bool,
      kind: freezed == kind
          ? _self.kind
          : kind // ignore: cast_nullable_to_non_nullable
              as SyncKind?,
      attempt: null == attempt
          ? _self.attempt
          : attempt // ignore: cast_nullable_to_non_nullable
              as int,
      failure: freezed == failure
          ? _self.failure
          : failure // ignore: cast_nullable_to_non_nullable
              as String?,
      retryInSeconds: null == retryInSeconds
          ? _self.retryInSeconds
          : retryInSeconds // ignore: cast_nullable_to_non_nullable
              as int,
      lookupAttempt: null == lookupAttempt
          ? _self.lookupAttempt
          : lookupAttempt // ignore: cast_nullable_to_non_nullable
              as int,
      lookupAttempts: null == lookupAttempts
          ? _self.lookupAttempts
          : lookupAttempts // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }
}

/// @nodoc
mixin _$SyncProgressAccount {
  Account get account;
  int get start;
  int get end;
  int get height;
  int get time;

  /// Create a copy of SyncProgressAccount
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $SyncProgressAccountCopyWith<SyncProgressAccount> get copyWith =>
      _$SyncProgressAccountCopyWithImpl<SyncProgressAccount>(
          this as SyncProgressAccount, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as SyncProgressAccount;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is SyncProgressAccount &&
            (identical(other.account, _this.account) ||
                other.account == _this.account) &&
            (identical(other.start, _this.start) ||
                other.start == _this.start) &&
            (identical(other.end, _this.end) || other.end == _this.end) &&
            (identical(other.height, _this.height) ||
                other.height == _this.height) &&
            (identical(other.time, _this.time) || other.time == _this.time));
  }

  @override
  int get hashCode {
    final _this = this as SyncProgressAccount;
    return Object.hash(runtimeType, _this.account, _this.start, _this.end,
        _this.height, _this.time);
  }

  @override
  String toString() {
    final _this = this as SyncProgressAccount;
    return 'SyncProgressAccount(account: ${_this.account}, start: ${_this.start}, end: ${_this.end}, height: ${_this.height}, time: ${_this.time})';
  }
}

/// @nodoc
abstract mixin class $SyncProgressAccountCopyWith<$Res> {
  factory $SyncProgressAccountCopyWith(
          SyncProgressAccount value, $Res Function(SyncProgressAccount) _then) =
      _$SyncProgressAccountCopyWithImpl;
  @useResult
  $Res call({Account account, int start, int end, int height, int time});

  $AccountCopyWith<$Res> get account;
}

/// @nodoc
class _$SyncProgressAccountCopyWithImpl<$Res>
    implements $SyncProgressAccountCopyWith<$Res> {
  _$SyncProgressAccountCopyWithImpl(this._self, this._then);

  final SyncProgressAccount _self;
  final $Res Function(SyncProgressAccount) _then;

  /// Create a copy of SyncProgressAccount
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? account = null,
    Object? start = null,
    Object? end = null,
    Object? height = null,
    Object? time = null,
  }) {
    return _then(SyncProgressAccount(
      account: null == account
          ? _self.account
          : account // ignore: cast_nullable_to_non_nullable
              as Account,
      start: null == start
          ? _self.start
          : start // ignore: cast_nullable_to_non_nullable
              as int,
      end: null == end
          ? _self.end
          : end // ignore: cast_nullable_to_non_nullable
              as int,
      height: null == height
          ? _self.height
          : height // ignore: cast_nullable_to_non_nullable
              as int,
      time: null == time
          ? _self.time
          : time // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }

  /// Create a copy of SyncProgressAccount
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AccountCopyWith<$Res> get account {
    return $AccountCopyWith<$Res>(_self.account, (value) {
      return _then(_self.copyWith(account: value));
    });
  }
}

/// Adds pattern-matching-related methods to [SyncProgressAccount].
extension SyncProgressAccountPatterns on SyncProgressAccount {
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
    TResult Function(_SyncProgressAccount value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _SyncProgressAccount() when $default != null:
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
    TResult Function(_SyncProgressAccount value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _SyncProgressAccount():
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
    TResult? Function(_SyncProgressAccount value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _SyncProgressAccount() when $default != null:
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
    TResult Function(Account account, int start, int end, int height, int time)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _SyncProgressAccount() when $default != null:
        return $default(
            _that.account, _that.start, _that.end, _that.height, _that.time);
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
    TResult Function(Account account, int start, int end, int height, int time)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _SyncProgressAccount():
        return $default(
            _that.account, _that.start, _that.end, _that.height, _that.time);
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
            Account account, int start, int end, int height, int time)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _SyncProgressAccount() when $default != null:
        return $default(
            _that.account, _that.start, _that.end, _that.height, _that.time);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _SyncProgressAccount extends SyncProgressAccount {
  _SyncProgressAccount(
      {required this.account,
      required this.start,
      required this.end,
      required this.height,
      required this.time})
      : super._();

  @override
  final Account account;
  @override
  final int start;
  @override
  final int end;
  @override
  final int height;
  @override
  final int time;

  /// Create a copy of SyncProgressAccount
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$SyncProgressAccountCopyWith<_SyncProgressAccount> get copyWith =>
      __$SyncProgressAccountCopyWithImpl<_SyncProgressAccount>(
          this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _SyncProgressAccount &&
            (identical(other.account, account) || other.account == account) &&
            (identical(other.start, start) || other.start == start) &&
            (identical(other.end, end) || other.end == end) &&
            (identical(other.height, height) || other.height == height) &&
            (identical(other.time, time) || other.time == time));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, account, start, end, height, time);
  }

  @override
  String toString() {
    return 'SyncProgressAccount(account: $account, start: $start, end: $end, height: $height, time: $time)';
  }
}

/// @nodoc
abstract mixin class _$SyncProgressAccountCopyWith<$Res>
    implements $SyncProgressAccountCopyWith<$Res> {
  factory _$SyncProgressAccountCopyWith(_SyncProgressAccount value,
          $Res Function(_SyncProgressAccount) _then) =
      __$SyncProgressAccountCopyWithImpl;
  @override
  @useResult
  $Res call({Account account, int start, int end, int height, int time});

  @override
  $AccountCopyWith<$Res> get account;
}

/// @nodoc
class __$SyncProgressAccountCopyWithImpl<$Res>
    implements _$SyncProgressAccountCopyWith<$Res> {
  __$SyncProgressAccountCopyWithImpl(this._self, this._then);

  final _SyncProgressAccount _self;
  final $Res Function(_SyncProgressAccount) _then;

  /// Create a copy of SyncProgressAccount
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? account = null,
    Object? start = null,
    Object? end = null,
    Object? height = null,
    Object? time = null,
  }) {
    return _then(_SyncProgressAccount(
      account: null == account
          ? _self.account
          : account // ignore: cast_nullable_to_non_nullable
              as Account,
      start: null == start
          ? _self.start
          : start // ignore: cast_nullable_to_non_nullable
              as int,
      end: null == end
          ? _self.end
          : end // ignore: cast_nullable_to_non_nullable
              as int,
      height: null == height
          ? _self.height
          : height // ignore: cast_nullable_to_non_nullable
              as int,
      time: null == time
          ? _self.time
          : time // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }

  /// Create a copy of SyncProgressAccount
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AccountCopyWith<$Res> get account {
    return $AccountCopyWith<$Res>(_self.account, (value) {
      return _then(_self.copyWith(account: value));
    });
  }
}

/// @nodoc
mixin _$AccountData {
  Account get account;
  int get pool;
  PoolBalance get balance;
  List<Tx> get transactions;
  List<Memo> get memos;
  List<TxNote> get notes;
  List<ZsaHolding> get zsas;
  FrostParams? get frostParams;

  /// Create a copy of AccountData
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $AccountDataCopyWith<AccountData> get copyWith =>
      _$AccountDataCopyWithImpl<AccountData>(this as AccountData, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as AccountData;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is AccountData &&
            (identical(other.account, _this.account) ||
                other.account == _this.account) &&
            (identical(other.pool, _this.pool) || other.pool == _this.pool) &&
            (identical(other.balance, _this.balance) ||
                other.balance == _this.balance) &&
            const DeepCollectionEquality()
                .equals(other.transactions, _this.transactions) &&
            const DeepCollectionEquality().equals(other.memos, _this.memos) &&
            const DeepCollectionEquality().equals(other.notes, _this.notes) &&
            const DeepCollectionEquality().equals(other.zsas, _this.zsas) &&
            (identical(other.frostParams, _this.frostParams) ||
                other.frostParams == _this.frostParams));
  }

  @override
  int get hashCode {
    final _this = this as AccountData;
    return Object.hash(
        runtimeType,
        _this.account,
        _this.pool,
        _this.balance,
        const DeepCollectionEquality().hash(_this.transactions),
        const DeepCollectionEquality().hash(_this.memos),
        const DeepCollectionEquality().hash(_this.notes),
        const DeepCollectionEquality().hash(_this.zsas),
        _this.frostParams);
  }

  @override
  String toString() {
    final _this = this as AccountData;
    return 'AccountData(account: ${_this.account}, pool: ${_this.pool}, balance: ${_this.balance}, transactions: ${_this.transactions}, memos: ${_this.memos}, notes: ${_this.notes}, zsas: ${_this.zsas}, frostParams: ${_this.frostParams})';
  }
}

/// @nodoc
abstract mixin class $AccountDataCopyWith<$Res> {
  factory $AccountDataCopyWith(
          AccountData value, $Res Function(AccountData) _then) =
      _$AccountDataCopyWithImpl;
  @useResult
  $Res call(
      {Account account,
      int pool,
      PoolBalance balance,
      List<Tx> transactions,
      List<Memo> memos,
      List<TxNote> notes,
      List<ZsaHolding> zsas,
      FrostParams? frostParams});

  $AccountCopyWith<$Res> get account;
  $FrostParamsCopyWith<$Res>? get frostParams;
}

/// @nodoc
class _$AccountDataCopyWithImpl<$Res> implements $AccountDataCopyWith<$Res> {
  _$AccountDataCopyWithImpl(this._self, this._then);

  final AccountData _self;
  final $Res Function(AccountData) _then;

  /// Create a copy of AccountData
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? account = null,
    Object? pool = null,
    Object? balance = null,
    Object? transactions = null,
    Object? memos = null,
    Object? notes = null,
    Object? zsas = null,
    Object? frostParams = freezed,
  }) {
    return _then(AccountData(
      account: null == account
          ? _self.account
          : account // ignore: cast_nullable_to_non_nullable
              as Account,
      pool: null == pool
          ? _self.pool
          : pool // ignore: cast_nullable_to_non_nullable
              as int,
      balance: null == balance
          ? _self.balance
          : balance // ignore: cast_nullable_to_non_nullable
              as PoolBalance,
      transactions: null == transactions
          ? _self.transactions
          : transactions // ignore: cast_nullable_to_non_nullable
              as List<Tx>,
      memos: null == memos
          ? _self.memos
          : memos // ignore: cast_nullable_to_non_nullable
              as List<Memo>,
      notes: null == notes
          ? _self.notes
          : notes // ignore: cast_nullable_to_non_nullable
              as List<TxNote>,
      zsas: null == zsas
          ? _self.zsas
          : zsas // ignore: cast_nullable_to_non_nullable
              as List<ZsaHolding>,
      frostParams: freezed == frostParams
          ? _self.frostParams
          : frostParams // ignore: cast_nullable_to_non_nullable
              as FrostParams?,
    ));
  }

  /// Create a copy of AccountData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AccountCopyWith<$Res> get account {
    return $AccountCopyWith<$Res>(_self.account, (value) {
      return _then(_self.copyWith(account: value));
    });
  }

  /// Create a copy of AccountData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $FrostParamsCopyWith<$Res>? get frostParams {
    if (_self.frostParams == null) {
      return null;
    }

    return $FrostParamsCopyWith<$Res>(_self.frostParams!, (value) {
      return _then(_self.copyWith(frostParams: value));
    });
  }
}

/// Adds pattern-matching-related methods to [AccountData].
extension AccountDataPatterns on AccountData {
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
    TResult Function(_AccountData value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _AccountData() when $default != null:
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
    TResult Function(_AccountData value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountData():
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
    TResult? Function(_AccountData value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountData() when $default != null:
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
            Account account,
            int pool,
            PoolBalance balance,
            List<Tx> transactions,
            List<Memo> memos,
            List<TxNote> notes,
            List<ZsaHolding> zsas,
            FrostParams? frostParams)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _AccountData() when $default != null:
        return $default(
            _that.account,
            _that.pool,
            _that.balance,
            _that.transactions,
            _that.memos,
            _that.notes,
            _that.zsas,
            _that.frostParams);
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
            Account account,
            int pool,
            PoolBalance balance,
            List<Tx> transactions,
            List<Memo> memos,
            List<TxNote> notes,
            List<ZsaHolding> zsas,
            FrostParams? frostParams)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountData():
        return $default(
            _that.account,
            _that.pool,
            _that.balance,
            _that.transactions,
            _that.memos,
            _that.notes,
            _that.zsas,
            _that.frostParams);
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
            Account account,
            int pool,
            PoolBalance balance,
            List<Tx> transactions,
            List<Memo> memos,
            List<TxNote> notes,
            List<ZsaHolding> zsas,
            FrostParams? frostParams)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountData() when $default != null:
        return $default(
            _that.account,
            _that.pool,
            _that.balance,
            _that.transactions,
            _that.memos,
            _that.notes,
            _that.zsas,
            _that.frostParams);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _AccountData implements AccountData {
  _AccountData(
      {required this.account,
      required this.pool,
      required this.balance,
      required List<Tx> transactions,
      required List<Memo> memos,
      required List<TxNote> notes,
      required List<ZsaHolding> zsas,
      this.frostParams})
      : _transactions = transactions,
        _memos = memos,
        _notes = notes,
        _zsas = zsas;

  @override
  final Account account;
  @override
  final int pool;
  @override
  final PoolBalance balance;
  final List<Tx> _transactions;
  @override
  List<Tx> get transactions {
    if (_transactions is EqualUnmodifiableListView) return _transactions;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_transactions);
  }

  final List<Memo> _memos;
  @override
  List<Memo> get memos {
    if (_memos is EqualUnmodifiableListView) return _memos;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_memos);
  }

  final List<TxNote> _notes;
  @override
  List<TxNote> get notes {
    if (_notes is EqualUnmodifiableListView) return _notes;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_notes);
  }

  final List<ZsaHolding> _zsas;
  @override
  List<ZsaHolding> get zsas {
    if (_zsas is EqualUnmodifiableListView) return _zsas;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_zsas);
  }

  @override
  final FrostParams? frostParams;

  /// Create a copy of AccountData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$AccountDataCopyWith<_AccountData> get copyWith =>
      __$AccountDataCopyWithImpl<_AccountData>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _AccountData &&
            (identical(other.account, account) || other.account == account) &&
            (identical(other.pool, pool) || other.pool == pool) &&
            (identical(other.balance, balance) || other.balance == balance) &&
            const DeepCollectionEquality()
                .equals(other.transactions, _transactions) &&
            const DeepCollectionEquality().equals(other.memos, _memos) &&
            const DeepCollectionEquality().equals(other.notes, _notes) &&
            const DeepCollectionEquality().equals(other.zsas, _zsas) &&
            (identical(other.frostParams, frostParams) ||
                other.frostParams == frostParams));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        account,
        pool,
        balance,
        const DeepCollectionEquality().hash(_transactions),
        const DeepCollectionEquality().hash(_memos),
        const DeepCollectionEquality().hash(_notes),
        const DeepCollectionEquality().hash(_zsas),
        frostParams);
  }

  @override
  String toString() {
    return 'AccountData(account: $account, pool: $pool, balance: $balance, transactions: $transactions, memos: $memos, notes: $notes, zsas: $zsas, frostParams: $frostParams)';
  }
}

/// @nodoc
abstract mixin class _$AccountDataCopyWith<$Res>
    implements $AccountDataCopyWith<$Res> {
  factory _$AccountDataCopyWith(
          _AccountData value, $Res Function(_AccountData) _then) =
      __$AccountDataCopyWithImpl;
  @override
  @useResult
  $Res call(
      {Account account,
      int pool,
      PoolBalance balance,
      List<Tx> transactions,
      List<Memo> memos,
      List<TxNote> notes,
      List<ZsaHolding> zsas,
      FrostParams? frostParams});

  @override
  $AccountCopyWith<$Res> get account;
  @override
  $FrostParamsCopyWith<$Res>? get frostParams;
}

/// @nodoc
class __$AccountDataCopyWithImpl<$Res> implements _$AccountDataCopyWith<$Res> {
  __$AccountDataCopyWithImpl(this._self, this._then);

  final _AccountData _self;
  final $Res Function(_AccountData) _then;

  /// Create a copy of AccountData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? account = null,
    Object? pool = null,
    Object? balance = null,
    Object? transactions = null,
    Object? memos = null,
    Object? notes = null,
    Object? zsas = null,
    Object? frostParams = freezed,
  }) {
    return _then(_AccountData(
      account: null == account
          ? _self.account
          : account // ignore: cast_nullable_to_non_nullable
              as Account,
      pool: null == pool
          ? _self.pool
          : pool // ignore: cast_nullable_to_non_nullable
              as int,
      balance: null == balance
          ? _self.balance
          : balance // ignore: cast_nullable_to_non_nullable
              as PoolBalance,
      transactions: null == transactions
          ? _self._transactions
          : transactions // ignore: cast_nullable_to_non_nullable
              as List<Tx>,
      memos: null == memos
          ? _self._memos
          : memos // ignore: cast_nullable_to_non_nullable
              as List<Memo>,
      notes: null == notes
          ? _self._notes
          : notes // ignore: cast_nullable_to_non_nullable
              as List<TxNote>,
      zsas: null == zsas
          ? _self._zsas
          : zsas // ignore: cast_nullable_to_non_nullable
              as List<ZsaHolding>,
      frostParams: freezed == frostParams
          ? _self.frostParams
          : frostParams // ignore: cast_nullable_to_non_nullable
              as FrostParams?,
    ));
  }

  /// Create a copy of AccountData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AccountCopyWith<$Res> get account {
    return $AccountCopyWith<$Res>(_self.account, (value) {
      return _then(_self.copyWith(account: value));
    });
  }

  /// Create a copy of AccountData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $FrostParamsCopyWith<$Res>? get frostParams {
    if (_self.frostParams == null) {
      return null;
    }

    return $FrostParamsCopyWith<$Res>(_self.frostParams!, (value) {
      return _then(_self.copyWith(frostParams: value));
    });
  }
}

/// @nodoc
mixin _$AppSettings {
  String get dbName;
  String get net;
  bool get isLightNode;
  String get lwd;
  String get blockExplorer;
  String get syncInterval;
  String get feePerAction;
  int get transport;
  String get proxy;
  String get coingecko;
  bool get recovery;
  bool get needPin;
  DateTime get pinUnlockedAt;
  bool get offline;
  bool get getFx;
  QRSettings get qrSettings;
  bool get vault;
  bool get expertMode;
  String get paletteName;
  bool get darkMode;
  bool get transactionTableMode;
  bool get collapsePoolBalances;
  String get currency;
  String get votingConfigUrl;
  PrivateDetails get privateDetails;
  bool get manualDetails;
  String get marketInterval;
  String get marketStyle;

  /// Create a copy of AppSettings
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $AppSettingsCopyWith<AppSettings> get copyWith =>
      _$AppSettingsCopyWithImpl<AppSettings>(this as AppSettings, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as AppSettings;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is AppSettings &&
            (identical(other.dbName, _this.dbName) ||
                other.dbName == _this.dbName) &&
            (identical(other.net, _this.net) || other.net == _this.net) &&
            (identical(other.isLightNode, _this.isLightNode) ||
                other.isLightNode == _this.isLightNode) &&
            (identical(other.lwd, _this.lwd) || other.lwd == _this.lwd) &&
            (identical(other.blockExplorer, _this.blockExplorer) ||
                other.blockExplorer == _this.blockExplorer) &&
            (identical(other.syncInterval, _this.syncInterval) ||
                other.syncInterval == _this.syncInterval) &&
            (identical(other.feePerAction, _this.feePerAction) ||
                other.feePerAction == _this.feePerAction) &&
            (identical(other.transport, _this.transport) ||
                other.transport == _this.transport) &&
            (identical(other.proxy, _this.proxy) ||
                other.proxy == _this.proxy) &&
            (identical(other.coingecko, _this.coingecko) ||
                other.coingecko == _this.coingecko) &&
            (identical(other.recovery, _this.recovery) ||
                other.recovery == _this.recovery) &&
            (identical(other.needPin, _this.needPin) ||
                other.needPin == _this.needPin) &&
            (identical(other.pinUnlockedAt, _this.pinUnlockedAt) ||
                other.pinUnlockedAt == _this.pinUnlockedAt) &&
            (identical(other.offline, _this.offline) ||
                other.offline == _this.offline) &&
            (identical(other.getFx, _this.getFx) ||
                other.getFx == _this.getFx) &&
            (identical(other.qrSettings, _this.qrSettings) ||
                other.qrSettings == _this.qrSettings) &&
            (identical(other.vault, _this.vault) ||
                other.vault == _this.vault) &&
            (identical(other.expertMode, _this.expertMode) ||
                other.expertMode == _this.expertMode) &&
            (identical(other.paletteName, _this.paletteName) ||
                other.paletteName == _this.paletteName) &&
            (identical(other.darkMode, _this.darkMode) ||
                other.darkMode == _this.darkMode) &&
            (identical(
                    other.transactionTableMode, _this.transactionTableMode) ||
                other.transactionTableMode == _this.transactionTableMode) &&
            (identical(
                    other.collapsePoolBalances, _this.collapsePoolBalances) ||
                other.collapsePoolBalances == _this.collapsePoolBalances) &&
            (identical(other.currency, _this.currency) ||
                other.currency == _this.currency) &&
            (identical(other.votingConfigUrl, _this.votingConfigUrl) ||
                other.votingConfigUrl == _this.votingConfigUrl) &&
            (identical(other.privateDetails, _this.privateDetails) ||
                other.privateDetails == _this.privateDetails) &&
            (identical(other.manualDetails, _this.manualDetails) ||
                other.manualDetails == _this.manualDetails) &&
            (identical(other.marketInterval, _this.marketInterval) ||
                other.marketInterval == _this.marketInterval) &&
            (identical(other.marketStyle, _this.marketStyle) ||
                other.marketStyle == _this.marketStyle));
  }

  @override
  int get hashCode {
    final _this = this as AppSettings;
    return Object.hashAll([
      runtimeType,
      _this.dbName,
      _this.net,
      _this.isLightNode,
      _this.lwd,
      _this.blockExplorer,
      _this.syncInterval,
      _this.feePerAction,
      _this.transport,
      _this.proxy,
      _this.coingecko,
      _this.recovery,
      _this.needPin,
      _this.pinUnlockedAt,
      _this.offline,
      _this.getFx,
      _this.qrSettings,
      _this.vault,
      _this.expertMode,
      _this.paletteName,
      _this.darkMode,
      _this.transactionTableMode,
      _this.collapsePoolBalances,
      _this.currency,
      _this.votingConfigUrl,
      _this.privateDetails,
      _this.manualDetails,
      _this.marketInterval,
      _this.marketStyle
    ]);
  }

  @override
  String toString() {
    final _this = this as AppSettings;
    return 'AppSettings(dbName: ${_this.dbName}, net: ${_this.net}, isLightNode: ${_this.isLightNode}, lwd: ${_this.lwd}, blockExplorer: ${_this.blockExplorer}, syncInterval: ${_this.syncInterval}, feePerAction: ${_this.feePerAction}, transport: ${_this.transport}, proxy: ${_this.proxy}, coingecko: ${_this.coingecko}, recovery: ${_this.recovery}, needPin: ${_this.needPin}, pinUnlockedAt: ${_this.pinUnlockedAt}, offline: ${_this.offline}, getFx: ${_this.getFx}, qrSettings: ${_this.qrSettings}, vault: ${_this.vault}, expertMode: ${_this.expertMode}, paletteName: ${_this.paletteName}, darkMode: ${_this.darkMode}, transactionTableMode: ${_this.transactionTableMode}, collapsePoolBalances: ${_this.collapsePoolBalances}, currency: ${_this.currency}, votingConfigUrl: ${_this.votingConfigUrl}, privateDetails: ${_this.privateDetails}, manualDetails: ${_this.manualDetails}, marketInterval: ${_this.marketInterval}, marketStyle: ${_this.marketStyle})';
  }
}

/// @nodoc
abstract mixin class $AppSettingsCopyWith<$Res> {
  factory $AppSettingsCopyWith(
          AppSettings value, $Res Function(AppSettings) _then) =
      _$AppSettingsCopyWithImpl;
  @useResult
  $Res call(
      {String dbName,
      String net,
      bool isLightNode,
      String lwd,
      String blockExplorer,
      String syncInterval,
      String feePerAction,
      int transport,
      String proxy,
      String coingecko,
      bool recovery,
      bool needPin,
      DateTime pinUnlockedAt,
      bool offline,
      bool getFx,
      QRSettings qrSettings,
      bool vault,
      bool expertMode,
      String paletteName,
      bool darkMode,
      bool transactionTableMode,
      bool collapsePoolBalances,
      String currency,
      String votingConfigUrl,
      PrivateDetails privateDetails,
      bool manualDetails,
      String marketInterval,
      String marketStyle});

  $QRSettingsCopyWith<$Res> get qrSettings;
}

/// @nodoc
class _$AppSettingsCopyWithImpl<$Res> implements $AppSettingsCopyWith<$Res> {
  _$AppSettingsCopyWithImpl(this._self, this._then);

  final AppSettings _self;
  final $Res Function(AppSettings) _then;

  /// Create a copy of AppSettings
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? dbName = null,
    Object? net = null,
    Object? isLightNode = null,
    Object? lwd = null,
    Object? blockExplorer = null,
    Object? syncInterval = null,
    Object? feePerAction = null,
    Object? transport = null,
    Object? proxy = null,
    Object? coingecko = null,
    Object? recovery = null,
    Object? needPin = null,
    Object? pinUnlockedAt = null,
    Object? offline = null,
    Object? getFx = null,
    Object? qrSettings = null,
    Object? vault = null,
    Object? expertMode = null,
    Object? paletteName = null,
    Object? darkMode = null,
    Object? transactionTableMode = null,
    Object? collapsePoolBalances = null,
    Object? currency = null,
    Object? votingConfigUrl = null,
    Object? privateDetails = null,
    Object? manualDetails = null,
    Object? marketInterval = null,
    Object? marketStyle = null,
  }) {
    return _then(AppSettings(
      dbName: null == dbName
          ? _self.dbName
          : dbName // ignore: cast_nullable_to_non_nullable
              as String,
      net: null == net
          ? _self.net
          : net // ignore: cast_nullable_to_non_nullable
              as String,
      isLightNode: null == isLightNode
          ? _self.isLightNode
          : isLightNode // ignore: cast_nullable_to_non_nullable
              as bool,
      lwd: null == lwd
          ? _self.lwd
          : lwd // ignore: cast_nullable_to_non_nullable
              as String,
      blockExplorer: null == blockExplorer
          ? _self.blockExplorer
          : blockExplorer // ignore: cast_nullable_to_non_nullable
              as String,
      syncInterval: null == syncInterval
          ? _self.syncInterval
          : syncInterval // ignore: cast_nullable_to_non_nullable
              as String,
      feePerAction: null == feePerAction
          ? _self.feePerAction
          : feePerAction // ignore: cast_nullable_to_non_nullable
              as String,
      transport: null == transport
          ? _self.transport
          : transport // ignore: cast_nullable_to_non_nullable
              as int,
      proxy: null == proxy
          ? _self.proxy
          : proxy // ignore: cast_nullable_to_non_nullable
              as String,
      coingecko: null == coingecko
          ? _self.coingecko
          : coingecko // ignore: cast_nullable_to_non_nullable
              as String,
      recovery: null == recovery
          ? _self.recovery
          : recovery // ignore: cast_nullable_to_non_nullable
              as bool,
      needPin: null == needPin
          ? _self.needPin
          : needPin // ignore: cast_nullable_to_non_nullable
              as bool,
      pinUnlockedAt: null == pinUnlockedAt
          ? _self.pinUnlockedAt
          : pinUnlockedAt // ignore: cast_nullable_to_non_nullable
              as DateTime,
      offline: null == offline
          ? _self.offline
          : offline // ignore: cast_nullable_to_non_nullable
              as bool,
      getFx: null == getFx
          ? _self.getFx
          : getFx // ignore: cast_nullable_to_non_nullable
              as bool,
      qrSettings: null == qrSettings
          ? _self.qrSettings
          : qrSettings // ignore: cast_nullable_to_non_nullable
              as QRSettings,
      vault: null == vault
          ? _self.vault
          : vault // ignore: cast_nullable_to_non_nullable
              as bool,
      expertMode: null == expertMode
          ? _self.expertMode
          : expertMode // ignore: cast_nullable_to_non_nullable
              as bool,
      paletteName: null == paletteName
          ? _self.paletteName
          : paletteName // ignore: cast_nullable_to_non_nullable
              as String,
      darkMode: null == darkMode
          ? _self.darkMode
          : darkMode // ignore: cast_nullable_to_non_nullable
              as bool,
      transactionTableMode: null == transactionTableMode
          ? _self.transactionTableMode
          : transactionTableMode // ignore: cast_nullable_to_non_nullable
              as bool,
      collapsePoolBalances: null == collapsePoolBalances
          ? _self.collapsePoolBalances
          : collapsePoolBalances // ignore: cast_nullable_to_non_nullable
              as bool,
      currency: null == currency
          ? _self.currency
          : currency // ignore: cast_nullable_to_non_nullable
              as String,
      votingConfigUrl: null == votingConfigUrl
          ? _self.votingConfigUrl
          : votingConfigUrl // ignore: cast_nullable_to_non_nullable
              as String,
      privateDetails: null == privateDetails
          ? _self.privateDetails
          : privateDetails // ignore: cast_nullable_to_non_nullable
              as PrivateDetails,
      manualDetails: null == manualDetails
          ? _self.manualDetails
          : manualDetails // ignore: cast_nullable_to_non_nullable
              as bool,
      marketInterval: null == marketInterval
          ? _self.marketInterval
          : marketInterval // ignore: cast_nullable_to_non_nullable
              as String,
      marketStyle: null == marketStyle
          ? _self.marketStyle
          : marketStyle // ignore: cast_nullable_to_non_nullable
              as String,
    ));
  }

  /// Create a copy of AppSettings
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $QRSettingsCopyWith<$Res> get qrSettings {
    return $QRSettingsCopyWith<$Res>(_self.qrSettings, (value) {
      return _then(_self.copyWith(qrSettings: value));
    });
  }
}

/// Adds pattern-matching-related methods to [AppSettings].
extension AppSettingsPatterns on AppSettings {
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
    TResult Function(_AppSettings value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _AppSettings() when $default != null:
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
    TResult Function(_AppSettings value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AppSettings():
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
    TResult? Function(_AppSettings value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AppSettings() when $default != null:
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
            String dbName,
            String net,
            bool isLightNode,
            String lwd,
            String blockExplorer,
            String syncInterval,
            String feePerAction,
            int transport,
            String proxy,
            String coingecko,
            bool recovery,
            bool needPin,
            DateTime pinUnlockedAt,
            bool offline,
            bool getFx,
            QRSettings qrSettings,
            bool vault,
            bool expertMode,
            String paletteName,
            bool darkMode,
            bool transactionTableMode,
            bool collapsePoolBalances,
            String currency,
            String votingConfigUrl,
            PrivateDetails privateDetails,
            bool manualDetails,
            String marketInterval,
            String marketStyle)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _AppSettings() when $default != null:
        return $default(
            _that.dbName,
            _that.net,
            _that.isLightNode,
            _that.lwd,
            _that.blockExplorer,
            _that.syncInterval,
            _that.feePerAction,
            _that.transport,
            _that.proxy,
            _that.coingecko,
            _that.recovery,
            _that.needPin,
            _that.pinUnlockedAt,
            _that.offline,
            _that.getFx,
            _that.qrSettings,
            _that.vault,
            _that.expertMode,
            _that.paletteName,
            _that.darkMode,
            _that.transactionTableMode,
            _that.collapsePoolBalances,
            _that.currency,
            _that.votingConfigUrl,
            _that.privateDetails,
            _that.manualDetails,
            _that.marketInterval,
            _that.marketStyle);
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
            String dbName,
            String net,
            bool isLightNode,
            String lwd,
            String blockExplorer,
            String syncInterval,
            String feePerAction,
            int transport,
            String proxy,
            String coingecko,
            bool recovery,
            bool needPin,
            DateTime pinUnlockedAt,
            bool offline,
            bool getFx,
            QRSettings qrSettings,
            bool vault,
            bool expertMode,
            String paletteName,
            bool darkMode,
            bool transactionTableMode,
            bool collapsePoolBalances,
            String currency,
            String votingConfigUrl,
            PrivateDetails privateDetails,
            bool manualDetails,
            String marketInterval,
            String marketStyle)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AppSettings():
        return $default(
            _that.dbName,
            _that.net,
            _that.isLightNode,
            _that.lwd,
            _that.blockExplorer,
            _that.syncInterval,
            _that.feePerAction,
            _that.transport,
            _that.proxy,
            _that.coingecko,
            _that.recovery,
            _that.needPin,
            _that.pinUnlockedAt,
            _that.offline,
            _that.getFx,
            _that.qrSettings,
            _that.vault,
            _that.expertMode,
            _that.paletteName,
            _that.darkMode,
            _that.transactionTableMode,
            _that.collapsePoolBalances,
            _that.currency,
            _that.votingConfigUrl,
            _that.privateDetails,
            _that.manualDetails,
            _that.marketInterval,
            _that.marketStyle);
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
            String dbName,
            String net,
            bool isLightNode,
            String lwd,
            String blockExplorer,
            String syncInterval,
            String feePerAction,
            int transport,
            String proxy,
            String coingecko,
            bool recovery,
            bool needPin,
            DateTime pinUnlockedAt,
            bool offline,
            bool getFx,
            QRSettings qrSettings,
            bool vault,
            bool expertMode,
            String paletteName,
            bool darkMode,
            bool transactionTableMode,
            bool collapsePoolBalances,
            String currency,
            String votingConfigUrl,
            PrivateDetails privateDetails,
            bool manualDetails,
            String marketInterval,
            String marketStyle)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AppSettings() when $default != null:
        return $default(
            _that.dbName,
            _that.net,
            _that.isLightNode,
            _that.lwd,
            _that.blockExplorer,
            _that.syncInterval,
            _that.feePerAction,
            _that.transport,
            _that.proxy,
            _that.coingecko,
            _that.recovery,
            _that.needPin,
            _that.pinUnlockedAt,
            _that.offline,
            _that.getFx,
            _that.qrSettings,
            _that.vault,
            _that.expertMode,
            _that.paletteName,
            _that.darkMode,
            _that.transactionTableMode,
            _that.collapsePoolBalances,
            _that.currency,
            _that.votingConfigUrl,
            _that.privateDetails,
            _that.manualDetails,
            _that.marketInterval,
            _that.marketStyle);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _AppSettings implements AppSettings {
  _AppSettings(
      {required this.dbName,
      required this.net,
      required this.isLightNode,
      required this.lwd,
      required this.blockExplorer,
      required this.syncInterval,
      required this.feePerAction,
      required this.transport,
      required this.proxy,
      required this.coingecko,
      required this.recovery,
      required this.needPin,
      required this.pinUnlockedAt,
      required this.offline,
      required this.getFx,
      required this.qrSettings,
      required this.vault,
      required this.expertMode,
      required this.paletteName,
      required this.darkMode,
      required this.transactionTableMode,
      required this.collapsePoolBalances,
      required this.currency,
      required this.votingConfigUrl,
      this.privateDetails = const PrivateDetails(mode: PirMode.off, server: ""),
      this.manualDetails = false,
      required this.marketInterval,
      required this.marketStyle});

  @override
  final String dbName;
  @override
  final String net;
  @override
  final bool isLightNode;
  @override
  final String lwd;
  @override
  final String blockExplorer;
  @override
  final String syncInterval;
  @override
  final String feePerAction;
  @override
  final int transport;
  @override
  final String proxy;
  @override
  final String coingecko;
  @override
  final bool recovery;
  @override
  final bool needPin;
  @override
  final DateTime pinUnlockedAt;
  @override
  final bool offline;
  @override
  final bool getFx;
  @override
  final QRSettings qrSettings;
  @override
  final bool vault;
  @override
  final bool expertMode;
  @override
  final String paletteName;
  @override
  final bool darkMode;
  @override
  final bool transactionTableMode;
  @override
  final bool collapsePoolBalances;
  @override
  final String currency;
  @override
  final String votingConfigUrl;
  @override
  @JsonKey()
  final PrivateDetails privateDetails;
  @override
  @JsonKey()
  final bool manualDetails;
  @override
  final String marketInterval;
  @override
  final String marketStyle;

  /// Create a copy of AppSettings
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$AppSettingsCopyWith<_AppSettings> get copyWith =>
      __$AppSettingsCopyWithImpl<_AppSettings>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _AppSettings &&
            (identical(other.dbName, dbName) || other.dbName == dbName) &&
            (identical(other.net, net) || other.net == net) &&
            (identical(other.isLightNode, isLightNode) ||
                other.isLightNode == isLightNode) &&
            (identical(other.lwd, lwd) || other.lwd == lwd) &&
            (identical(other.blockExplorer, blockExplorer) ||
                other.blockExplorer == blockExplorer) &&
            (identical(other.syncInterval, syncInterval) ||
                other.syncInterval == syncInterval) &&
            (identical(other.feePerAction, feePerAction) ||
                other.feePerAction == feePerAction) &&
            (identical(other.transport, transport) ||
                other.transport == transport) &&
            (identical(other.proxy, proxy) || other.proxy == proxy) &&
            (identical(other.coingecko, coingecko) ||
                other.coingecko == coingecko) &&
            (identical(other.recovery, recovery) ||
                other.recovery == recovery) &&
            (identical(other.needPin, needPin) || other.needPin == needPin) &&
            (identical(other.pinUnlockedAt, pinUnlockedAt) ||
                other.pinUnlockedAt == pinUnlockedAt) &&
            (identical(other.offline, offline) || other.offline == offline) &&
            (identical(other.getFx, getFx) || other.getFx == getFx) &&
            (identical(other.qrSettings, qrSettings) ||
                other.qrSettings == qrSettings) &&
            (identical(other.vault, vault) || other.vault == vault) &&
            (identical(other.expertMode, expertMode) ||
                other.expertMode == expertMode) &&
            (identical(other.paletteName, paletteName) ||
                other.paletteName == paletteName) &&
            (identical(other.darkMode, darkMode) ||
                other.darkMode == darkMode) &&
            (identical(other.transactionTableMode, transactionTableMode) ||
                other.transactionTableMode == transactionTableMode) &&
            (identical(other.collapsePoolBalances, collapsePoolBalances) ||
                other.collapsePoolBalances == collapsePoolBalances) &&
            (identical(other.currency, currency) ||
                other.currency == currency) &&
            (identical(other.votingConfigUrl, votingConfigUrl) ||
                other.votingConfigUrl == votingConfigUrl) &&
            (identical(other.privateDetails, privateDetails) ||
                other.privateDetails == privateDetails) &&
            (identical(other.manualDetails, manualDetails) ||
                other.manualDetails == manualDetails) &&
            (identical(other.marketInterval, marketInterval) ||
                other.marketInterval == marketInterval) &&
            (identical(other.marketStyle, marketStyle) ||
                other.marketStyle == marketStyle));
  }

  @override
  int get hashCode {
    return Object.hashAll([
      runtimeType,
      dbName,
      net,
      isLightNode,
      lwd,
      blockExplorer,
      syncInterval,
      feePerAction,
      transport,
      proxy,
      coingecko,
      recovery,
      needPin,
      pinUnlockedAt,
      offline,
      getFx,
      qrSettings,
      vault,
      expertMode,
      paletteName,
      darkMode,
      transactionTableMode,
      collapsePoolBalances,
      currency,
      votingConfigUrl,
      privateDetails,
      manualDetails,
      marketInterval,
      marketStyle
    ]);
  }

  @override
  String toString() {
    return 'AppSettings(dbName: $dbName, net: $net, isLightNode: $isLightNode, lwd: $lwd, blockExplorer: $blockExplorer, syncInterval: $syncInterval, feePerAction: $feePerAction, transport: $transport, proxy: $proxy, coingecko: $coingecko, recovery: $recovery, needPin: $needPin, pinUnlockedAt: $pinUnlockedAt, offline: $offline, getFx: $getFx, qrSettings: $qrSettings, vault: $vault, expertMode: $expertMode, paletteName: $paletteName, darkMode: $darkMode, transactionTableMode: $transactionTableMode, collapsePoolBalances: $collapsePoolBalances, currency: $currency, votingConfigUrl: $votingConfigUrl, privateDetails: $privateDetails, manualDetails: $manualDetails, marketInterval: $marketInterval, marketStyle: $marketStyle)';
  }
}

/// @nodoc
abstract mixin class _$AppSettingsCopyWith<$Res>
    implements $AppSettingsCopyWith<$Res> {
  factory _$AppSettingsCopyWith(
          _AppSettings value, $Res Function(_AppSettings) _then) =
      __$AppSettingsCopyWithImpl;
  @override
  @useResult
  $Res call(
      {String dbName,
      String net,
      bool isLightNode,
      String lwd,
      String blockExplorer,
      String syncInterval,
      String feePerAction,
      int transport,
      String proxy,
      String coingecko,
      bool recovery,
      bool needPin,
      DateTime pinUnlockedAt,
      bool offline,
      bool getFx,
      QRSettings qrSettings,
      bool vault,
      bool expertMode,
      String paletteName,
      bool darkMode,
      bool transactionTableMode,
      bool collapsePoolBalances,
      String currency,
      String votingConfigUrl,
      PrivateDetails privateDetails,
      bool manualDetails,
      String marketInterval,
      String marketStyle});

  @override
  $QRSettingsCopyWith<$Res> get qrSettings;
}

/// @nodoc
class __$AppSettingsCopyWithImpl<$Res> implements _$AppSettingsCopyWith<$Res> {
  __$AppSettingsCopyWithImpl(this._self, this._then);

  final _AppSettings _self;
  final $Res Function(_AppSettings) _then;

  /// Create a copy of AppSettings
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? dbName = null,
    Object? net = null,
    Object? isLightNode = null,
    Object? lwd = null,
    Object? blockExplorer = null,
    Object? syncInterval = null,
    Object? feePerAction = null,
    Object? transport = null,
    Object? proxy = null,
    Object? coingecko = null,
    Object? recovery = null,
    Object? needPin = null,
    Object? pinUnlockedAt = null,
    Object? offline = null,
    Object? getFx = null,
    Object? qrSettings = null,
    Object? vault = null,
    Object? expertMode = null,
    Object? paletteName = null,
    Object? darkMode = null,
    Object? transactionTableMode = null,
    Object? collapsePoolBalances = null,
    Object? currency = null,
    Object? votingConfigUrl = null,
    Object? privateDetails = null,
    Object? manualDetails = null,
    Object? marketInterval = null,
    Object? marketStyle = null,
  }) {
    return _then(_AppSettings(
      dbName: null == dbName
          ? _self.dbName
          : dbName // ignore: cast_nullable_to_non_nullable
              as String,
      net: null == net
          ? _self.net
          : net // ignore: cast_nullable_to_non_nullable
              as String,
      isLightNode: null == isLightNode
          ? _self.isLightNode
          : isLightNode // ignore: cast_nullable_to_non_nullable
              as bool,
      lwd: null == lwd
          ? _self.lwd
          : lwd // ignore: cast_nullable_to_non_nullable
              as String,
      blockExplorer: null == blockExplorer
          ? _self.blockExplorer
          : blockExplorer // ignore: cast_nullable_to_non_nullable
              as String,
      syncInterval: null == syncInterval
          ? _self.syncInterval
          : syncInterval // ignore: cast_nullable_to_non_nullable
              as String,
      feePerAction: null == feePerAction
          ? _self.feePerAction
          : feePerAction // ignore: cast_nullable_to_non_nullable
              as String,
      transport: null == transport
          ? _self.transport
          : transport // ignore: cast_nullable_to_non_nullable
              as int,
      proxy: null == proxy
          ? _self.proxy
          : proxy // ignore: cast_nullable_to_non_nullable
              as String,
      coingecko: null == coingecko
          ? _self.coingecko
          : coingecko // ignore: cast_nullable_to_non_nullable
              as String,
      recovery: null == recovery
          ? _self.recovery
          : recovery // ignore: cast_nullable_to_non_nullable
              as bool,
      needPin: null == needPin
          ? _self.needPin
          : needPin // ignore: cast_nullable_to_non_nullable
              as bool,
      pinUnlockedAt: null == pinUnlockedAt
          ? _self.pinUnlockedAt
          : pinUnlockedAt // ignore: cast_nullable_to_non_nullable
              as DateTime,
      offline: null == offline
          ? _self.offline
          : offline // ignore: cast_nullable_to_non_nullable
              as bool,
      getFx: null == getFx
          ? _self.getFx
          : getFx // ignore: cast_nullable_to_non_nullable
              as bool,
      qrSettings: null == qrSettings
          ? _self.qrSettings
          : qrSettings // ignore: cast_nullable_to_non_nullable
              as QRSettings,
      vault: null == vault
          ? _self.vault
          : vault // ignore: cast_nullable_to_non_nullable
              as bool,
      expertMode: null == expertMode
          ? _self.expertMode
          : expertMode // ignore: cast_nullable_to_non_nullable
              as bool,
      paletteName: null == paletteName
          ? _self.paletteName
          : paletteName // ignore: cast_nullable_to_non_nullable
              as String,
      darkMode: null == darkMode
          ? _self.darkMode
          : darkMode // ignore: cast_nullable_to_non_nullable
              as bool,
      transactionTableMode: null == transactionTableMode
          ? _self.transactionTableMode
          : transactionTableMode // ignore: cast_nullable_to_non_nullable
              as bool,
      collapsePoolBalances: null == collapsePoolBalances
          ? _self.collapsePoolBalances
          : collapsePoolBalances // ignore: cast_nullable_to_non_nullable
              as bool,
      currency: null == currency
          ? _self.currency
          : currency // ignore: cast_nullable_to_non_nullable
              as String,
      votingConfigUrl: null == votingConfigUrl
          ? _self.votingConfigUrl
          : votingConfigUrl // ignore: cast_nullable_to_non_nullable
              as String,
      privateDetails: null == privateDetails
          ? _self.privateDetails
          : privateDetails // ignore: cast_nullable_to_non_nullable
              as PrivateDetails,
      manualDetails: null == manualDetails
          ? _self.manualDetails
          : manualDetails // ignore: cast_nullable_to_non_nullable
              as bool,
      marketInterval: null == marketInterval
          ? _self.marketInterval
          : marketInterval // ignore: cast_nullable_to_non_nullable
              as String,
      marketStyle: null == marketStyle
          ? _self.marketStyle
          : marketStyle // ignore: cast_nullable_to_non_nullable
              as String,
    ));
  }

  /// Create a copy of AppSettings
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $QRSettingsCopyWith<$Res> get qrSettings {
    return $QRSettingsCopyWith<$Res>(_self.qrSettings, (value) {
      return _then(_self.copyWith(qrSettings: value));
    });
  }
}

/// @nodoc
mixin _$ServerChoice {
  String get url;

  /// 1 for a Tor (.onion) server, 2 for a Nym endpoint, null to keep the
  /// draft's transport.
  int? get transport;

  /// Create a copy of ServerChoice
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $ServerChoiceCopyWith<ServerChoice> get copyWith =>
      _$ServerChoiceCopyWithImpl<ServerChoice>(
          this as ServerChoice, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as ServerChoice;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is ServerChoice &&
            (identical(other.url, _this.url) || other.url == _this.url) &&
            (identical(other.transport, _this.transport) ||
                other.transport == _this.transport));
  }

  @override
  int get hashCode {
    final _this = this as ServerChoice;
    return Object.hash(runtimeType, _this.url, _this.transport);
  }

  @override
  String toString() {
    final _this = this as ServerChoice;
    return 'ServerChoice(url: ${_this.url}, transport: ${_this.transport})';
  }
}

/// @nodoc
abstract mixin class $ServerChoiceCopyWith<$Res> {
  factory $ServerChoiceCopyWith(
          ServerChoice value, $Res Function(ServerChoice) _then) =
      _$ServerChoiceCopyWithImpl;
  @useResult
  $Res call({String url, int? transport});
}

/// @nodoc
class _$ServerChoiceCopyWithImpl<$Res> implements $ServerChoiceCopyWith<$Res> {
  _$ServerChoiceCopyWithImpl(this._self, this._then);

  final ServerChoice _self;
  final $Res Function(ServerChoice) _then;

  /// Create a copy of ServerChoice
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? url = null,
    Object? transport = freezed,
  }) {
    return _then(ServerChoice(
      url: null == url
          ? _self.url
          : url // ignore: cast_nullable_to_non_nullable
              as String,
      transport: freezed == transport
          ? _self.transport
          : transport // ignore: cast_nullable_to_non_nullable
              as int?,
    ));
  }
}

/// Adds pattern-matching-related methods to [ServerChoice].
extension ServerChoicePatterns on ServerChoice {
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
    TResult Function(_ServerChoice value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _ServerChoice() when $default != null:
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
    TResult Function(_ServerChoice value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _ServerChoice():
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
    TResult? Function(_ServerChoice value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _ServerChoice() when $default != null:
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
    TResult Function(String url, int? transport)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _ServerChoice() when $default != null:
        return $default(_that.url, _that.transport);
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
    TResult Function(String url, int? transport) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _ServerChoice():
        return $default(_that.url, _that.transport);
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
    TResult? Function(String url, int? transport)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _ServerChoice() when $default != null:
        return $default(_that.url, _that.transport);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _ServerChoice extends ServerChoice {
  const _ServerChoice({required this.url, this.transport}) : super._();

  @override
  final String url;

  /// 1 for a Tor (.onion) server, 2 for a Nym endpoint, null to keep the
  /// draft's transport.
  @override
  final int? transport;

  /// Create a copy of ServerChoice
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$ServerChoiceCopyWith<_ServerChoice> get copyWith =>
      __$ServerChoiceCopyWithImpl<_ServerChoice>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _ServerChoice &&
            (identical(other.url, url) || other.url == url) &&
            (identical(other.transport, transport) ||
                other.transport == transport));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, url, transport);
  }

  @override
  String toString() {
    return 'ServerChoice(url: $url, transport: $transport)';
  }
}

/// @nodoc
abstract mixin class _$ServerChoiceCopyWith<$Res>
    implements $ServerChoiceCopyWith<$Res> {
  factory _$ServerChoiceCopyWith(
          _ServerChoice value, $Res Function(_ServerChoice) _then) =
      __$ServerChoiceCopyWithImpl;
  @override
  @useResult
  $Res call({String url, int? transport});
}

/// @nodoc
class __$ServerChoiceCopyWithImpl<$Res>
    implements _$ServerChoiceCopyWith<$Res> {
  __$ServerChoiceCopyWithImpl(this._self, this._then);

  final _ServerChoice _self;
  final $Res Function(_ServerChoice) _then;

  /// Create a copy of ServerChoice
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? url = null,
    Object? transport = freezed,
  }) {
    return _then(_ServerChoice(
      url: null == url
          ? _self.url
          : url // ignore: cast_nullable_to_non_nullable
              as String,
      transport: freezed == transport
          ? _self.transport
          : transport // ignore: cast_nullable_to_non_nullable
              as int?,
    ));
  }
}

/// @nodoc
mixin _$MempoolState {
  bool get running;
  Map<int, int> get unconfirmedFunds;
  List<
      (
        String,
        String,
        int,
      )> get unconfirmedTx;

  /// Create a copy of MempoolState
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $MempoolStateCopyWith<MempoolState> get copyWith =>
      _$MempoolStateCopyWithImpl<MempoolState>(
          this as MempoolState, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as MempoolState;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is MempoolState &&
            (identical(other.running, _this.running) ||
                other.running == _this.running) &&
            const DeepCollectionEquality()
                .equals(other.unconfirmedFunds, _this.unconfirmedFunds) &&
            const DeepCollectionEquality()
                .equals(other.unconfirmedTx, _this.unconfirmedTx));
  }

  @override
  int get hashCode {
    final _this = this as MempoolState;
    return Object.hash(
        runtimeType,
        _this.running,
        const DeepCollectionEquality().hash(_this.unconfirmedFunds),
        const DeepCollectionEquality().hash(_this.unconfirmedTx));
  }

  @override
  String toString() {
    final _this = this as MempoolState;
    return 'MempoolState(running: ${_this.running}, unconfirmedFunds: ${_this.unconfirmedFunds}, unconfirmedTx: ${_this.unconfirmedTx})';
  }
}

/// @nodoc
abstract mixin class $MempoolStateCopyWith<$Res> {
  factory $MempoolStateCopyWith(
          MempoolState value, $Res Function(MempoolState) _then) =
      _$MempoolStateCopyWithImpl;
  @useResult
  $Res call(
      {bool running,
      Map<int, int> unconfirmedFunds,
      List<
              (
                String,
                String,
                int,
              )>
          unconfirmedTx});
}

/// @nodoc
class _$MempoolStateCopyWithImpl<$Res> implements $MempoolStateCopyWith<$Res> {
  _$MempoolStateCopyWithImpl(this._self, this._then);

  final MempoolState _self;
  final $Res Function(MempoolState) _then;

  /// Create a copy of MempoolState
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? running = null,
    Object? unconfirmedFunds = null,
    Object? unconfirmedTx = null,
  }) {
    return _then(MempoolState(
      running: null == running
          ? _self.running
          : running // ignore: cast_nullable_to_non_nullable
              as bool,
      unconfirmedFunds: null == unconfirmedFunds
          ? _self.unconfirmedFunds
          : unconfirmedFunds // ignore: cast_nullable_to_non_nullable
              as Map<int, int>,
      unconfirmedTx: null == unconfirmedTx
          ? _self.unconfirmedTx
          : unconfirmedTx // ignore: cast_nullable_to_non_nullable
              as List<
                  (
                    String,
                    String,
                    int,
                  )>,
    ));
  }
}

/// Adds pattern-matching-related methods to [MempoolState].
extension MempoolStatePatterns on MempoolState {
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
    TResult Function(_MempoolState value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _MempoolState() when $default != null:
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
    TResult Function(_MempoolState value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _MempoolState():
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
    TResult? Function(_MempoolState value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _MempoolState() when $default != null:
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
            bool running,
            Map<int, int> unconfirmedFunds,
            List<
                    (
                      String,
                      String,
                      int,
                    )>
                unconfirmedTx)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _MempoolState() when $default != null:
        return $default(
            _that.running, _that.unconfirmedFunds, _that.unconfirmedTx);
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
            bool running,
            Map<int, int> unconfirmedFunds,
            List<
                    (
                      String,
                      String,
                      int,
                    )>
                unconfirmedTx)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _MempoolState():
        return $default(
            _that.running, _that.unconfirmedFunds, _that.unconfirmedTx);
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
            bool running,
            Map<int, int> unconfirmedFunds,
            List<
                    (
                      String,
                      String,
                      int,
                    )>
                unconfirmedTx)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _MempoolState() when $default != null:
        return $default(
            _that.running, _that.unconfirmedFunds, _that.unconfirmedTx);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _MempoolState implements MempoolState {
  _MempoolState(
      {required this.running,
      required Map<int, int> unconfirmedFunds,
      required List<
              (
                String,
                String,
                int,
              )>
          unconfirmedTx})
      : _unconfirmedFunds = unconfirmedFunds,
        _unconfirmedTx = unconfirmedTx;

  @override
  final bool running;
  final Map<int, int> _unconfirmedFunds;
  @override
  Map<int, int> get unconfirmedFunds {
    if (_unconfirmedFunds is EqualUnmodifiableMapView) return _unconfirmedFunds;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableMapView(_unconfirmedFunds);
  }

  final List<
      (
        String,
        String,
        int,
      )> _unconfirmedTx;
  @override
  List<
      (
        String,
        String,
        int,
      )> get unconfirmedTx {
    if (_unconfirmedTx is EqualUnmodifiableListView) return _unconfirmedTx;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_unconfirmedTx);
  }

  /// Create a copy of MempoolState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$MempoolStateCopyWith<_MempoolState> get copyWith =>
      __$MempoolStateCopyWithImpl<_MempoolState>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _MempoolState &&
            (identical(other.running, running) || other.running == running) &&
            const DeepCollectionEquality()
                .equals(other.unconfirmedFunds, _unconfirmedFunds) &&
            const DeepCollectionEquality()
                .equals(other.unconfirmedTx, _unconfirmedTx));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        running,
        const DeepCollectionEquality().hash(_unconfirmedFunds),
        const DeepCollectionEquality().hash(_unconfirmedTx));
  }

  @override
  String toString() {
    return 'MempoolState(running: $running, unconfirmedFunds: $unconfirmedFunds, unconfirmedTx: $unconfirmedTx)';
  }
}

/// @nodoc
abstract mixin class _$MempoolStateCopyWith<$Res>
    implements $MempoolStateCopyWith<$Res> {
  factory _$MempoolStateCopyWith(
          _MempoolState value, $Res Function(_MempoolState) _then) =
      __$MempoolStateCopyWithImpl;
  @override
  @useResult
  $Res call(
      {bool running,
      Map<int, int> unconfirmedFunds,
      List<
              (
                String,
                String,
                int,
              )>
          unconfirmedTx});
}

/// @nodoc
class __$MempoolStateCopyWithImpl<$Res>
    implements _$MempoolStateCopyWith<$Res> {
  __$MempoolStateCopyWithImpl(this._self, this._then);

  final _MempoolState _self;
  final $Res Function(_MempoolState) _then;

  /// Create a copy of MempoolState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? running = null,
    Object? unconfirmedFunds = null,
    Object? unconfirmedTx = null,
  }) {
    return _then(_MempoolState(
      running: null == running
          ? _self.running
          : running // ignore: cast_nullable_to_non_nullable
              as bool,
      unconfirmedFunds: null == unconfirmedFunds
          ? _self._unconfirmedFunds
          : unconfirmedFunds // ignore: cast_nullable_to_non_nullable
              as Map<int, int>,
      unconfirmedTx: null == unconfirmedTx
          ? _self._unconfirmedTx
          : unconfirmedTx // ignore: cast_nullable_to_non_nullable
              as List<
                  (
                    String,
                    String,
                    int,
                  )>,
    ));
  }
}

/// @nodoc
mixin _$AccountsPageData {
  AppSettings get settings;
  List<Account> get accounts;
  double? get price;
  Folder? get selectedFolder;

  /// Create a copy of AccountsPageData
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $AccountsPageDataCopyWith<AccountsPageData> get copyWith =>
      _$AccountsPageDataCopyWithImpl<AccountsPageData>(
          this as AccountsPageData, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as AccountsPageData;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is AccountsPageData &&
            (identical(other.settings, _this.settings) ||
                other.settings == _this.settings) &&
            const DeepCollectionEquality()
                .equals(other.accounts, _this.accounts) &&
            (identical(other.price, _this.price) ||
                other.price == _this.price) &&
            (identical(other.selectedFolder, _this.selectedFolder) ||
                other.selectedFolder == _this.selectedFolder));
  }

  @override
  int get hashCode {
    final _this = this as AccountsPageData;
    return Object.hash(
        runtimeType,
        _this.settings,
        const DeepCollectionEquality().hash(_this.accounts),
        _this.price,
        _this.selectedFolder);
  }

  @override
  String toString() {
    final _this = this as AccountsPageData;
    return 'AccountsPageData(settings: ${_this.settings}, accounts: ${_this.accounts}, price: ${_this.price}, selectedFolder: ${_this.selectedFolder})';
  }
}

/// @nodoc
abstract mixin class $AccountsPageDataCopyWith<$Res> {
  factory $AccountsPageDataCopyWith(
          AccountsPageData value, $Res Function(AccountsPageData) _then) =
      _$AccountsPageDataCopyWithImpl;
  @useResult
  $Res call(
      {AppSettings settings,
      List<Account> accounts,
      double? price,
      Folder? selectedFolder});

  $AppSettingsCopyWith<$Res> get settings;
  $FolderCopyWith<$Res>? get selectedFolder;
}

/// @nodoc
class _$AccountsPageDataCopyWithImpl<$Res>
    implements $AccountsPageDataCopyWith<$Res> {
  _$AccountsPageDataCopyWithImpl(this._self, this._then);

  final AccountsPageData _self;
  final $Res Function(AccountsPageData) _then;

  /// Create a copy of AccountsPageData
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? settings = null,
    Object? accounts = null,
    Object? price = freezed,
    Object? selectedFolder = freezed,
  }) {
    return _then(AccountsPageData(
      settings: null == settings
          ? _self.settings
          : settings // ignore: cast_nullable_to_non_nullable
              as AppSettings,
      accounts: null == accounts
          ? _self.accounts
          : accounts // ignore: cast_nullable_to_non_nullable
              as List<Account>,
      price: freezed == price
          ? _self.price
          : price // ignore: cast_nullable_to_non_nullable
              as double?,
      selectedFolder: freezed == selectedFolder
          ? _self.selectedFolder
          : selectedFolder // ignore: cast_nullable_to_non_nullable
              as Folder?,
    ));
  }

  /// Create a copy of AccountsPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AppSettingsCopyWith<$Res> get settings {
    return $AppSettingsCopyWith<$Res>(_self.settings, (value) {
      return _then(_self.copyWith(settings: value));
    });
  }

  /// Create a copy of AccountsPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $FolderCopyWith<$Res>? get selectedFolder {
    if (_self.selectedFolder == null) {
      return null;
    }

    return $FolderCopyWith<$Res>(_self.selectedFolder!, (value) {
      return _then(_self.copyWith(selectedFolder: value));
    });
  }
}

/// Adds pattern-matching-related methods to [AccountsPageData].
extension AccountsPageDataPatterns on AccountsPageData {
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
    TResult Function(_AccountsPageData value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _AccountsPageData() when $default != null:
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
    TResult Function(_AccountsPageData value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountsPageData():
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
    TResult? Function(_AccountsPageData value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountsPageData() when $default != null:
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
    TResult Function(AppSettings settings, List<Account> accounts,
            double? price, Folder? selectedFolder)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _AccountsPageData() when $default != null:
        return $default(
            _that.settings, _that.accounts, _that.price, _that.selectedFolder);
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
    TResult Function(AppSettings settings, List<Account> accounts,
            double? price, Folder? selectedFolder)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountsPageData():
        return $default(
            _that.settings, _that.accounts, _that.price, _that.selectedFolder);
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
    TResult? Function(AppSettings settings, List<Account> accounts,
            double? price, Folder? selectedFolder)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountsPageData() when $default != null:
        return $default(
            _that.settings, _that.accounts, _that.price, _that.selectedFolder);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _AccountsPageData implements AccountsPageData {
  const _AccountsPageData(
      {required this.settings,
      required List<Account> accounts,
      required this.price,
      required this.selectedFolder})
      : _accounts = accounts;

  @override
  final AppSettings settings;
  final List<Account> _accounts;
  @override
  List<Account> get accounts {
    if (_accounts is EqualUnmodifiableListView) return _accounts;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_accounts);
  }

  @override
  final double? price;
  @override
  final Folder? selectedFolder;

  /// Create a copy of AccountsPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$AccountsPageDataCopyWith<_AccountsPageData> get copyWith =>
      __$AccountsPageDataCopyWithImpl<_AccountsPageData>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _AccountsPageData &&
            (identical(other.settings, settings) ||
                other.settings == settings) &&
            const DeepCollectionEquality().equals(other.accounts, _accounts) &&
            (identical(other.price, price) || other.price == price) &&
            (identical(other.selectedFolder, selectedFolder) ||
                other.selectedFolder == selectedFolder));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, settings,
        const DeepCollectionEquality().hash(_accounts), price, selectedFolder);
  }

  @override
  String toString() {
    return 'AccountsPageData(settings: $settings, accounts: $accounts, price: $price, selectedFolder: $selectedFolder)';
  }
}

/// @nodoc
abstract mixin class _$AccountsPageDataCopyWith<$Res>
    implements $AccountsPageDataCopyWith<$Res> {
  factory _$AccountsPageDataCopyWith(
          _AccountsPageData value, $Res Function(_AccountsPageData) _then) =
      __$AccountsPageDataCopyWithImpl;
  @override
  @useResult
  $Res call(
      {AppSettings settings,
      List<Account> accounts,
      double? price,
      Folder? selectedFolder});

  @override
  $AppSettingsCopyWith<$Res> get settings;
  @override
  $FolderCopyWith<$Res>? get selectedFolder;
}

/// @nodoc
class __$AccountsPageDataCopyWithImpl<$Res>
    implements _$AccountsPageDataCopyWith<$Res> {
  __$AccountsPageDataCopyWithImpl(this._self, this._then);

  final _AccountsPageData _self;
  final $Res Function(_AccountsPageData) _then;

  /// Create a copy of AccountsPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? settings = null,
    Object? accounts = null,
    Object? price = freezed,
    Object? selectedFolder = freezed,
  }) {
    return _then(_AccountsPageData(
      settings: null == settings
          ? _self.settings
          : settings // ignore: cast_nullable_to_non_nullable
              as AppSettings,
      accounts: null == accounts
          ? _self._accounts
          : accounts // ignore: cast_nullable_to_non_nullable
              as List<Account>,
      price: freezed == price
          ? _self.price
          : price // ignore: cast_nullable_to_non_nullable
              as double?,
      selectedFolder: freezed == selectedFolder
          ? _self.selectedFolder
          : selectedFolder // ignore: cast_nullable_to_non_nullable
              as Folder?,
    ));
  }

  /// Create a copy of AccountsPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AppSettingsCopyWith<$Res> get settings {
    return $AppSettingsCopyWith<$Res>(_self.settings, (value) {
      return _then(_self.copyWith(settings: value));
    });
  }

  /// Create a copy of AccountsPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $FolderCopyWith<$Res>? get selectedFolder {
    if (_self.selectedFolder == null) {
      return null;
    }

    return $FolderCopyWith<$Res>(_self.selectedFolder!, (value) {
      return _then(_self.copyWith(selectedFolder: value));
    });
  }
}

/// @nodoc
mixin _$BasicAccountData {
  List<Account> get allAccounts;
  AccountData? get currentAccount;

  /// Create a copy of BasicAccountData
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $BasicAccountDataCopyWith<BasicAccountData> get copyWith =>
      _$BasicAccountDataCopyWithImpl<BasicAccountData>(
          this as BasicAccountData, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as BasicAccountData;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is BasicAccountData &&
            const DeepCollectionEquality()
                .equals(other.allAccounts, _this.allAccounts) &&
            (identical(other.currentAccount, _this.currentAccount) ||
                other.currentAccount == _this.currentAccount));
  }

  @override
  int get hashCode {
    final _this = this as BasicAccountData;
    return Object.hash(
        runtimeType,
        const DeepCollectionEquality().hash(_this.allAccounts),
        _this.currentAccount);
  }

  @override
  String toString() {
    final _this = this as BasicAccountData;
    return 'BasicAccountData(allAccounts: ${_this.allAccounts}, currentAccount: ${_this.currentAccount})';
  }
}

/// @nodoc
abstract mixin class $BasicAccountDataCopyWith<$Res> {
  factory $BasicAccountDataCopyWith(
          BasicAccountData value, $Res Function(BasicAccountData) _then) =
      _$BasicAccountDataCopyWithImpl;
  @useResult
  $Res call({List<Account> allAccounts, AccountData? currentAccount});

  $AccountDataCopyWith<$Res>? get currentAccount;
}

/// @nodoc
class _$BasicAccountDataCopyWithImpl<$Res>
    implements $BasicAccountDataCopyWith<$Res> {
  _$BasicAccountDataCopyWithImpl(this._self, this._then);

  final BasicAccountData _self;
  final $Res Function(BasicAccountData) _then;

  /// Create a copy of BasicAccountData
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? allAccounts = null,
    Object? currentAccount = freezed,
  }) {
    return _then(BasicAccountData(
      allAccounts: null == allAccounts
          ? _self.allAccounts
          : allAccounts // ignore: cast_nullable_to_non_nullable
              as List<Account>,
      currentAccount: freezed == currentAccount
          ? _self.currentAccount
          : currentAccount // ignore: cast_nullable_to_non_nullable
              as AccountData?,
    ));
  }

  /// Create a copy of BasicAccountData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AccountDataCopyWith<$Res>? get currentAccount {
    if (_self.currentAccount == null) {
      return null;
    }

    return $AccountDataCopyWith<$Res>(_self.currentAccount!, (value) {
      return _then(_self.copyWith(currentAccount: value));
    });
  }
}

/// Adds pattern-matching-related methods to [BasicAccountData].
extension BasicAccountDataPatterns on BasicAccountData {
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
    TResult Function(_BasicAccountData value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _BasicAccountData() when $default != null:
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
    TResult Function(_BasicAccountData value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _BasicAccountData():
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
    TResult? Function(_BasicAccountData value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _BasicAccountData() when $default != null:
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
    TResult Function(List<Account> allAccounts, AccountData? currentAccount)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _BasicAccountData() when $default != null:
        return $default(_that.allAccounts, _that.currentAccount);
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
    TResult Function(List<Account> allAccounts, AccountData? currentAccount)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _BasicAccountData():
        return $default(_that.allAccounts, _that.currentAccount);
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
    TResult? Function(List<Account> allAccounts, AccountData? currentAccount)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _BasicAccountData() when $default != null:
        return $default(_that.allAccounts, _that.currentAccount);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _BasicAccountData implements BasicAccountData {
  const _BasicAccountData(
      {required List<Account> allAccounts, required this.currentAccount})
      : _allAccounts = allAccounts;

  final List<Account> _allAccounts;
  @override
  List<Account> get allAccounts {
    if (_allAccounts is EqualUnmodifiableListView) return _allAccounts;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_allAccounts);
  }

  @override
  final AccountData? currentAccount;

  /// Create a copy of BasicAccountData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$BasicAccountDataCopyWith<_BasicAccountData> get copyWith =>
      __$BasicAccountDataCopyWithImpl<_BasicAccountData>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _BasicAccountData &&
            const DeepCollectionEquality()
                .equals(other.allAccounts, _allAccounts) &&
            (identical(other.currentAccount, currentAccount) ||
                other.currentAccount == currentAccount));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType,
        const DeepCollectionEquality().hash(_allAccounts), currentAccount);
  }

  @override
  String toString() {
    return 'BasicAccountData(allAccounts: $allAccounts, currentAccount: $currentAccount)';
  }
}

/// @nodoc
abstract mixin class _$BasicAccountDataCopyWith<$Res>
    implements $BasicAccountDataCopyWith<$Res> {
  factory _$BasicAccountDataCopyWith(
          _BasicAccountData value, $Res Function(_BasicAccountData) _then) =
      __$BasicAccountDataCopyWithImpl;
  @override
  @useResult
  $Res call({List<Account> allAccounts, AccountData? currentAccount});

  @override
  $AccountDataCopyWith<$Res>? get currentAccount;
}

/// @nodoc
class __$BasicAccountDataCopyWithImpl<$Res>
    implements _$BasicAccountDataCopyWith<$Res> {
  __$BasicAccountDataCopyWithImpl(this._self, this._then);

  final _BasicAccountData _self;
  final $Res Function(_BasicAccountData) _then;

  /// Create a copy of BasicAccountData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? allAccounts = null,
    Object? currentAccount = freezed,
  }) {
    return _then(_BasicAccountData(
      allAccounts: null == allAccounts
          ? _self._allAccounts
          : allAccounts // ignore: cast_nullable_to_non_nullable
              as List<Account>,
      currentAccount: freezed == currentAccount
          ? _self.currentAccount
          : currentAccount // ignore: cast_nullable_to_non_nullable
              as AccountData?,
    ));
  }

  /// Create a copy of BasicAccountData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AccountDataCopyWith<$Res>? get currentAccount {
    if (_self.currentAccount == null) {
      return null;
    }

    return $AccountDataCopyWith<$Res>(_self.currentAccount!, (value) {
      return _then(_self.copyWith(currentAccount: value));
    });
  }
}

/// @nodoc
mixin _$AccountPageData {
  List<Account> get allAccounts;
  AccountData? get currentAccount;
  SyncProgressAccount? get syncState;

  /// Create a copy of AccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $AccountPageDataCopyWith<AccountPageData> get copyWith =>
      _$AccountPageDataCopyWithImpl<AccountPageData>(
          this as AccountPageData, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as AccountPageData;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is AccountPageData &&
            const DeepCollectionEquality()
                .equals(other.allAccounts, _this.allAccounts) &&
            (identical(other.currentAccount, _this.currentAccount) ||
                other.currentAccount == _this.currentAccount) &&
            (identical(other.syncState, _this.syncState) ||
                other.syncState == _this.syncState));
  }

  @override
  int get hashCode {
    final _this = this as AccountPageData;
    return Object.hash(
        runtimeType,
        const DeepCollectionEquality().hash(_this.allAccounts),
        _this.currentAccount,
        _this.syncState);
  }

  @override
  String toString() {
    final _this = this as AccountPageData;
    return 'AccountPageData(allAccounts: ${_this.allAccounts}, currentAccount: ${_this.currentAccount}, syncState: ${_this.syncState})';
  }
}

/// @nodoc
abstract mixin class $AccountPageDataCopyWith<$Res> {
  factory $AccountPageDataCopyWith(
          AccountPageData value, $Res Function(AccountPageData) _then) =
      _$AccountPageDataCopyWithImpl;
  @useResult
  $Res call(
      {List<Account> allAccounts,
      AccountData? currentAccount,
      SyncProgressAccount? syncState});

  $AccountDataCopyWith<$Res>? get currentAccount;
  $SyncProgressAccountCopyWith<$Res>? get syncState;
}

/// @nodoc
class _$AccountPageDataCopyWithImpl<$Res>
    implements $AccountPageDataCopyWith<$Res> {
  _$AccountPageDataCopyWithImpl(this._self, this._then);

  final AccountPageData _self;
  final $Res Function(AccountPageData) _then;

  /// Create a copy of AccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? allAccounts = null,
    Object? currentAccount = freezed,
    Object? syncState = freezed,
  }) {
    return _then(AccountPageData(
      allAccounts: null == allAccounts
          ? _self.allAccounts
          : allAccounts // ignore: cast_nullable_to_non_nullable
              as List<Account>,
      currentAccount: freezed == currentAccount
          ? _self.currentAccount
          : currentAccount // ignore: cast_nullable_to_non_nullable
              as AccountData?,
      syncState: freezed == syncState
          ? _self.syncState
          : syncState // ignore: cast_nullable_to_non_nullable
              as SyncProgressAccount?,
    ));
  }

  /// Create a copy of AccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AccountDataCopyWith<$Res>? get currentAccount {
    if (_self.currentAccount == null) {
      return null;
    }

    return $AccountDataCopyWith<$Res>(_self.currentAccount!, (value) {
      return _then(_self.copyWith(currentAccount: value));
    });
  }

  /// Create a copy of AccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $SyncProgressAccountCopyWith<$Res>? get syncState {
    if (_self.syncState == null) {
      return null;
    }

    return $SyncProgressAccountCopyWith<$Res>(_self.syncState!, (value) {
      return _then(_self.copyWith(syncState: value));
    });
  }
}

/// Adds pattern-matching-related methods to [AccountPageData].
extension AccountPageDataPatterns on AccountPageData {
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
    TResult Function(_AccountPageData value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _AccountPageData() when $default != null:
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
    TResult Function(_AccountPageData value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountPageData():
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
    TResult? Function(_AccountPageData value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountPageData() when $default != null:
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
    TResult Function(List<Account> allAccounts, AccountData? currentAccount,
            SyncProgressAccount? syncState)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _AccountPageData() when $default != null:
        return $default(
            _that.allAccounts, _that.currentAccount, _that.syncState);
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
    TResult Function(List<Account> allAccounts, AccountData? currentAccount,
            SyncProgressAccount? syncState)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountPageData():
        return $default(
            _that.allAccounts, _that.currentAccount, _that.syncState);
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
    TResult? Function(List<Account> allAccounts, AccountData? currentAccount,
            SyncProgressAccount? syncState)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _AccountPageData() when $default != null:
        return $default(
            _that.allAccounts, _that.currentAccount, _that.syncState);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _AccountPageData implements AccountPageData {
  const _AccountPageData(
      {required List<Account> allAccounts,
      required this.currentAccount,
      required this.syncState})
      : _allAccounts = allAccounts;

  final List<Account> _allAccounts;
  @override
  List<Account> get allAccounts {
    if (_allAccounts is EqualUnmodifiableListView) return _allAccounts;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_allAccounts);
  }

  @override
  final AccountData? currentAccount;
  @override
  final SyncProgressAccount? syncState;

  /// Create a copy of AccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$AccountPageDataCopyWith<_AccountPageData> get copyWith =>
      __$AccountPageDataCopyWithImpl<_AccountPageData>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _AccountPageData &&
            const DeepCollectionEquality()
                .equals(other.allAccounts, _allAccounts) &&
            (identical(other.currentAccount, currentAccount) ||
                other.currentAccount == currentAccount) &&
            (identical(other.syncState, syncState) ||
                other.syncState == syncState));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        const DeepCollectionEquality().hash(_allAccounts),
        currentAccount,
        syncState);
  }

  @override
  String toString() {
    return 'AccountPageData(allAccounts: $allAccounts, currentAccount: $currentAccount, syncState: $syncState)';
  }
}

/// @nodoc
abstract mixin class _$AccountPageDataCopyWith<$Res>
    implements $AccountPageDataCopyWith<$Res> {
  factory _$AccountPageDataCopyWith(
          _AccountPageData value, $Res Function(_AccountPageData) _then) =
      __$AccountPageDataCopyWithImpl;
  @override
  @useResult
  $Res call(
      {List<Account> allAccounts,
      AccountData? currentAccount,
      SyncProgressAccount? syncState});

  @override
  $AccountDataCopyWith<$Res>? get currentAccount;
  @override
  $SyncProgressAccountCopyWith<$Res>? get syncState;
}

/// @nodoc
class __$AccountPageDataCopyWithImpl<$Res>
    implements _$AccountPageDataCopyWith<$Res> {
  __$AccountPageDataCopyWithImpl(this._self, this._then);

  final _AccountPageData _self;
  final $Res Function(_AccountPageData) _then;

  /// Create a copy of AccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? allAccounts = null,
    Object? currentAccount = freezed,
    Object? syncState = freezed,
  }) {
    return _then(_AccountPageData(
      allAccounts: null == allAccounts
          ? _self._allAccounts
          : allAccounts // ignore: cast_nullable_to_non_nullable
              as List<Account>,
      currentAccount: freezed == currentAccount
          ? _self.currentAccount
          : currentAccount // ignore: cast_nullable_to_non_nullable
              as AccountData?,
      syncState: freezed == syncState
          ? _self.syncState
          : syncState // ignore: cast_nullable_to_non_nullable
              as SyncProgressAccount?,
    ));
  }

  /// Create a copy of AccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AccountDataCopyWith<$Res>? get currentAccount {
    if (_self.currentAccount == null) {
      return null;
    }

    return $AccountDataCopyWith<$Res>(_self.currentAccount!, (value) {
      return _then(_self.copyWith(currentAccount: value));
    });
  }

  /// Create a copy of AccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $SyncProgressAccountCopyWith<$Res>? get syncState {
    if (_self.syncState == null) {
      return null;
    }

    return $SyncProgressAccountCopyWith<$Res>(_self.syncState!, (value) {
      return _then(_self.copyWith(syncState: value));
    });
  }
}

/// @nodoc
mixin _$FullAccountPageData {
  List<Account> get allAccounts;
  AccountData? get currentAccount;
  SyncProgressAccount? get syncState;
  double? get price;
  MempoolState get mempool;

  /// Create a copy of FullAccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $FullAccountPageDataCopyWith<FullAccountPageData> get copyWith =>
      _$FullAccountPageDataCopyWithImpl<FullAccountPageData>(
          this as FullAccountPageData, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as FullAccountPageData;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is FullAccountPageData &&
            const DeepCollectionEquality()
                .equals(other.allAccounts, _this.allAccounts) &&
            (identical(other.currentAccount, _this.currentAccount) ||
                other.currentAccount == _this.currentAccount) &&
            (identical(other.syncState, _this.syncState) ||
                other.syncState == _this.syncState) &&
            (identical(other.price, _this.price) ||
                other.price == _this.price) &&
            (identical(other.mempool, _this.mempool) ||
                other.mempool == _this.mempool));
  }

  @override
  int get hashCode {
    final _this = this as FullAccountPageData;
    return Object.hash(
        runtimeType,
        const DeepCollectionEquality().hash(_this.allAccounts),
        _this.currentAccount,
        _this.syncState,
        _this.price,
        _this.mempool);
  }

  @override
  String toString() {
    final _this = this as FullAccountPageData;
    return 'FullAccountPageData(allAccounts: ${_this.allAccounts}, currentAccount: ${_this.currentAccount}, syncState: ${_this.syncState}, price: ${_this.price}, mempool: ${_this.mempool})';
  }
}

/// @nodoc
abstract mixin class $FullAccountPageDataCopyWith<$Res> {
  factory $FullAccountPageDataCopyWith(
          FullAccountPageData value, $Res Function(FullAccountPageData) _then) =
      _$FullAccountPageDataCopyWithImpl;
  @useResult
  $Res call(
      {List<Account> allAccounts,
      AccountData? currentAccount,
      SyncProgressAccount? syncState,
      double? price,
      MempoolState mempool});

  $AccountDataCopyWith<$Res>? get currentAccount;
  $SyncProgressAccountCopyWith<$Res>? get syncState;
  $MempoolStateCopyWith<$Res> get mempool;
}

/// @nodoc
class _$FullAccountPageDataCopyWithImpl<$Res>
    implements $FullAccountPageDataCopyWith<$Res> {
  _$FullAccountPageDataCopyWithImpl(this._self, this._then);

  final FullAccountPageData _self;
  final $Res Function(FullAccountPageData) _then;

  /// Create a copy of FullAccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? allAccounts = null,
    Object? currentAccount = freezed,
    Object? syncState = freezed,
    Object? price = freezed,
    Object? mempool = null,
  }) {
    return _then(FullAccountPageData(
      allAccounts: null == allAccounts
          ? _self.allAccounts
          : allAccounts // ignore: cast_nullable_to_non_nullable
              as List<Account>,
      currentAccount: freezed == currentAccount
          ? _self.currentAccount
          : currentAccount // ignore: cast_nullable_to_non_nullable
              as AccountData?,
      syncState: freezed == syncState
          ? _self.syncState
          : syncState // ignore: cast_nullable_to_non_nullable
              as SyncProgressAccount?,
      price: freezed == price
          ? _self.price
          : price // ignore: cast_nullable_to_non_nullable
              as double?,
      mempool: null == mempool
          ? _self.mempool
          : mempool // ignore: cast_nullable_to_non_nullable
              as MempoolState,
    ));
  }

  /// Create a copy of FullAccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AccountDataCopyWith<$Res>? get currentAccount {
    if (_self.currentAccount == null) {
      return null;
    }

    return $AccountDataCopyWith<$Res>(_self.currentAccount!, (value) {
      return _then(_self.copyWith(currentAccount: value));
    });
  }

  /// Create a copy of FullAccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $SyncProgressAccountCopyWith<$Res>? get syncState {
    if (_self.syncState == null) {
      return null;
    }

    return $SyncProgressAccountCopyWith<$Res>(_self.syncState!, (value) {
      return _then(_self.copyWith(syncState: value));
    });
  }

  /// Create a copy of FullAccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $MempoolStateCopyWith<$Res> get mempool {
    return $MempoolStateCopyWith<$Res>(_self.mempool, (value) {
      return _then(_self.copyWith(mempool: value));
    });
  }
}

/// Adds pattern-matching-related methods to [FullAccountPageData].
extension FullAccountPageDataPatterns on FullAccountPageData {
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
    TResult Function(_FullAccountPageData value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _FullAccountPageData() when $default != null:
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
    TResult Function(_FullAccountPageData value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _FullAccountPageData():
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
    TResult? Function(_FullAccountPageData value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _FullAccountPageData() when $default != null:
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
            List<Account> allAccounts,
            AccountData? currentAccount,
            SyncProgressAccount? syncState,
            double? price,
            MempoolState mempool)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _FullAccountPageData() when $default != null:
        return $default(_that.allAccounts, _that.currentAccount,
            _that.syncState, _that.price, _that.mempool);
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
    TResult Function(List<Account> allAccounts, AccountData? currentAccount,
            SyncProgressAccount? syncState, double? price, MempoolState mempool)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _FullAccountPageData():
        return $default(_that.allAccounts, _that.currentAccount,
            _that.syncState, _that.price, _that.mempool);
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
            List<Account> allAccounts,
            AccountData? currentAccount,
            SyncProgressAccount? syncState,
            double? price,
            MempoolState mempool)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _FullAccountPageData() when $default != null:
        return $default(_that.allAccounts, _that.currentAccount,
            _that.syncState, _that.price, _that.mempool);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _FullAccountPageData implements FullAccountPageData {
  const _FullAccountPageData(
      {required List<Account> allAccounts,
      required this.currentAccount,
      required this.syncState,
      required this.price,
      required this.mempool})
      : _allAccounts = allAccounts;

  final List<Account> _allAccounts;
  @override
  List<Account> get allAccounts {
    if (_allAccounts is EqualUnmodifiableListView) return _allAccounts;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_allAccounts);
  }

  @override
  final AccountData? currentAccount;
  @override
  final SyncProgressAccount? syncState;
  @override
  final double? price;
  @override
  final MempoolState mempool;

  /// Create a copy of FullAccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$FullAccountPageDataCopyWith<_FullAccountPageData> get copyWith =>
      __$FullAccountPageDataCopyWithImpl<_FullAccountPageData>(
          this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _FullAccountPageData &&
            const DeepCollectionEquality()
                .equals(other.allAccounts, _allAccounts) &&
            (identical(other.currentAccount, currentAccount) ||
                other.currentAccount == currentAccount) &&
            (identical(other.syncState, syncState) ||
                other.syncState == syncState) &&
            (identical(other.price, price) || other.price == price) &&
            (identical(other.mempool, mempool) || other.mempool == mempool));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        const DeepCollectionEquality().hash(_allAccounts),
        currentAccount,
        syncState,
        price,
        mempool);
  }

  @override
  String toString() {
    return 'FullAccountPageData(allAccounts: $allAccounts, currentAccount: $currentAccount, syncState: $syncState, price: $price, mempool: $mempool)';
  }
}

/// @nodoc
abstract mixin class _$FullAccountPageDataCopyWith<$Res>
    implements $FullAccountPageDataCopyWith<$Res> {
  factory _$FullAccountPageDataCopyWith(_FullAccountPageData value,
          $Res Function(_FullAccountPageData) _then) =
      __$FullAccountPageDataCopyWithImpl;
  @override
  @useResult
  $Res call(
      {List<Account> allAccounts,
      AccountData? currentAccount,
      SyncProgressAccount? syncState,
      double? price,
      MempoolState mempool});

  @override
  $AccountDataCopyWith<$Res>? get currentAccount;
  @override
  $SyncProgressAccountCopyWith<$Res>? get syncState;
  @override
  $MempoolStateCopyWith<$Res> get mempool;
}

/// @nodoc
class __$FullAccountPageDataCopyWithImpl<$Res>
    implements _$FullAccountPageDataCopyWith<$Res> {
  __$FullAccountPageDataCopyWithImpl(this._self, this._then);

  final _FullAccountPageData _self;
  final $Res Function(_FullAccountPageData) _then;

  /// Create a copy of FullAccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? allAccounts = null,
    Object? currentAccount = freezed,
    Object? syncState = freezed,
    Object? price = freezed,
    Object? mempool = null,
  }) {
    return _then(_FullAccountPageData(
      allAccounts: null == allAccounts
          ? _self._allAccounts
          : allAccounts // ignore: cast_nullable_to_non_nullable
              as List<Account>,
      currentAccount: freezed == currentAccount
          ? _self.currentAccount
          : currentAccount // ignore: cast_nullable_to_non_nullable
              as AccountData?,
      syncState: freezed == syncState
          ? _self.syncState
          : syncState // ignore: cast_nullable_to_non_nullable
              as SyncProgressAccount?,
      price: freezed == price
          ? _self.price
          : price // ignore: cast_nullable_to_non_nullable
              as double?,
      mempool: null == mempool
          ? _self.mempool
          : mempool // ignore: cast_nullable_to_non_nullable
              as MempoolState,
    ));
  }

  /// Create a copy of FullAccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $AccountDataCopyWith<$Res>? get currentAccount {
    if (_self.currentAccount == null) {
      return null;
    }

    return $AccountDataCopyWith<$Res>(_self.currentAccount!, (value) {
      return _then(_self.copyWith(currentAccount: value));
    });
  }

  /// Create a copy of FullAccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $SyncProgressAccountCopyWith<$Res>? get syncState {
    if (_self.syncState == null) {
      return null;
    }

    return $SyncProgressAccountCopyWith<$Res>(_self.syncState!, (value) {
      return _then(_self.copyWith(syncState: value));
    });
  }

  /// Create a copy of FullAccountPageData
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $MempoolStateCopyWith<$Res> get mempool {
    return $MempoolStateCopyWith<$Res>(_self.mempool, (value) {
      return _then(_self.copyWith(mempool: value));
    });
  }
}

/// @nodoc
mixin _$QRSettings {
  bool get enabled;
  double get size;
  int get ecLevel;
  int get delay;
  int get repair;

  /// Create a copy of QRSettings
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $QRSettingsCopyWith<QRSettings> get copyWith =>
      _$QRSettingsCopyWithImpl<QRSettings>(this as QRSettings, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as QRSettings;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is QRSettings &&
            (identical(other.enabled, _this.enabled) ||
                other.enabled == _this.enabled) &&
            (identical(other.size, _this.size) || other.size == _this.size) &&
            (identical(other.ecLevel, _this.ecLevel) ||
                other.ecLevel == _this.ecLevel) &&
            (identical(other.delay, _this.delay) ||
                other.delay == _this.delay) &&
            (identical(other.repair, _this.repair) ||
                other.repair == _this.repair));
  }

  @override
  int get hashCode {
    final _this = this as QRSettings;
    return Object.hash(runtimeType, _this.enabled, _this.size, _this.ecLevel,
        _this.delay, _this.repair);
  }

  @override
  String toString() {
    final _this = this as QRSettings;
    return 'QRSettings(enabled: ${_this.enabled}, size: ${_this.size}, ecLevel: ${_this.ecLevel}, delay: ${_this.delay}, repair: ${_this.repair})';
  }
}

/// @nodoc
abstract mixin class $QRSettingsCopyWith<$Res> {
  factory $QRSettingsCopyWith(
          QRSettings value, $Res Function(QRSettings) _then) =
      _$QRSettingsCopyWithImpl;
  @useResult
  $Res call({bool enabled, double size, int ecLevel, int delay, int repair});
}

/// @nodoc
class _$QRSettingsCopyWithImpl<$Res> implements $QRSettingsCopyWith<$Res> {
  _$QRSettingsCopyWithImpl(this._self, this._then);

  final QRSettings _self;
  final $Res Function(QRSettings) _then;

  /// Create a copy of QRSettings
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? enabled = null,
    Object? size = null,
    Object? ecLevel = null,
    Object? delay = null,
    Object? repair = null,
  }) {
    return _then(QRSettings(
      enabled: null == enabled
          ? _self.enabled
          : enabled // ignore: cast_nullable_to_non_nullable
              as bool,
      size: null == size
          ? _self.size
          : size // ignore: cast_nullable_to_non_nullable
              as double,
      ecLevel: null == ecLevel
          ? _self.ecLevel
          : ecLevel // ignore: cast_nullable_to_non_nullable
              as int,
      delay: null == delay
          ? _self.delay
          : delay // ignore: cast_nullable_to_non_nullable
              as int,
      repair: null == repair
          ? _self.repair
          : repair // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }
}

/// Adds pattern-matching-related methods to [QRSettings].
extension QRSettingsPatterns on QRSettings {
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
    TResult Function(_QRSettings value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _QRSettings() when $default != null:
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
    TResult Function(_QRSettings value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _QRSettings():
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
    TResult? Function(_QRSettings value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _QRSettings() when $default != null:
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
            bool enabled, double size, int ecLevel, int delay, int repair)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _QRSettings() when $default != null:
        return $default(_that.enabled, _that.size, _that.ecLevel, _that.delay,
            _that.repair);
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
            bool enabled, double size, int ecLevel, int delay, int repair)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _QRSettings():
        return $default(_that.enabled, _that.size, _that.ecLevel, _that.delay,
            _that.repair);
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
            bool enabled, double size, int ecLevel, int delay, int repair)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _QRSettings() when $default != null:
        return $default(_that.enabled, _that.size, _that.ecLevel, _that.delay,
            _that.repair);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _QRSettings implements QRSettings {
  _QRSettings(
      {required this.enabled,
      required this.size,
      required this.ecLevel,
      required this.delay,
      required this.repair});

  @override
  final bool enabled;
  @override
  final double size;
  @override
  final int ecLevel;
  @override
  final int delay;
  @override
  final int repair;

  /// Create a copy of QRSettings
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$QRSettingsCopyWith<_QRSettings> get copyWith =>
      __$QRSettingsCopyWithImpl<_QRSettings>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _QRSettings &&
            (identical(other.enabled, enabled) || other.enabled == enabled) &&
            (identical(other.size, size) || other.size == size) &&
            (identical(other.ecLevel, ecLevel) || other.ecLevel == ecLevel) &&
            (identical(other.delay, delay) || other.delay == delay) &&
            (identical(other.repair, repair) || other.repair == repair));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, enabled, size, ecLevel, delay, repair);
  }

  @override
  String toString() {
    return 'QRSettings(enabled: $enabled, size: $size, ecLevel: $ecLevel, delay: $delay, repair: $repair)';
  }
}

/// @nodoc
abstract mixin class _$QRSettingsCopyWith<$Res>
    implements $QRSettingsCopyWith<$Res> {
  factory _$QRSettingsCopyWith(
          _QRSettings value, $Res Function(_QRSettings) _then) =
      __$QRSettingsCopyWithImpl;
  @override
  @useResult
  $Res call({bool enabled, double size, int ecLevel, int delay, int repair});
}

/// @nodoc
class __$QRSettingsCopyWithImpl<$Res> implements _$QRSettingsCopyWith<$Res> {
  __$QRSettingsCopyWithImpl(this._self, this._then);

  final _QRSettings _self;
  final $Res Function(_QRSettings) _then;

  /// Create a copy of QRSettings
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? enabled = null,
    Object? size = null,
    Object? ecLevel = null,
    Object? delay = null,
    Object? repair = null,
  }) {
    return _then(_QRSettings(
      enabled: null == enabled
          ? _self.enabled
          : enabled // ignore: cast_nullable_to_non_nullable
              as bool,
      size: null == size
          ? _self.size
          : size // ignore: cast_nullable_to_non_nullable
              as double,
      ecLevel: null == ecLevel
          ? _self.ecLevel
          : ecLevel // ignore: cast_nullable_to_non_nullable
              as int,
      delay: null == delay
          ? _self.delay
          : delay // ignore: cast_nullable_to_non_nullable
              as int,
      repair: null == repair
          ? _self.repair
          : repair // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }
}

/// @nodoc
mixin _$VotingDriveJobState {
  String get stage;
  VotingEligibilityPreview? get eligibility;

  /// Last streamed run status; null before the run sent one.
  VotingDriveStatus? get status;

  /// Where the round stands in the sidecar, read when the page opened.
  VotingRoundStanding? get standing;
  String? get error;

  /// Create a copy of VotingDriveJobState
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $VotingDriveJobStateCopyWith<VotingDriveJobState> get copyWith =>
      _$VotingDriveJobStateCopyWithImpl<VotingDriveJobState>(
          this as VotingDriveJobState, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as VotingDriveJobState;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is VotingDriveJobState &&
            (identical(other.stage, _this.stage) ||
                other.stage == _this.stage) &&
            (identical(other.eligibility, _this.eligibility) ||
                other.eligibility == _this.eligibility) &&
            (identical(other.status, _this.status) ||
                other.status == _this.status) &&
            (identical(other.standing, _this.standing) ||
                other.standing == _this.standing) &&
            (identical(other.error, _this.error) ||
                other.error == _this.error));
  }

  @override
  int get hashCode {
    final _this = this as VotingDriveJobState;
    return Object.hash(runtimeType, _this.stage, _this.eligibility,
        _this.status, _this.standing, _this.error);
  }

  @override
  String toString() {
    final _this = this as VotingDriveJobState;
    return 'VotingDriveJobState(stage: ${_this.stage}, eligibility: ${_this.eligibility}, status: ${_this.status}, standing: ${_this.standing}, error: ${_this.error})';
  }
}

/// @nodoc
abstract mixin class $VotingDriveJobStateCopyWith<$Res> {
  factory $VotingDriveJobStateCopyWith(
          VotingDriveJobState value, $Res Function(VotingDriveJobState) _then) =
      _$VotingDriveJobStateCopyWithImpl;
  @useResult
  $Res call(
      {String stage,
      VotingEligibilityPreview? eligibility,
      VotingDriveStatus? status,
      VotingRoundStanding? standing,
      String? error});

  $VotingEligibilityPreviewCopyWith<$Res>? get eligibility;
  $VotingDriveStatusCopyWith<$Res>? get status;
  $VotingRoundStandingCopyWith<$Res>? get standing;
}

/// @nodoc
class _$VotingDriveJobStateCopyWithImpl<$Res>
    implements $VotingDriveJobStateCopyWith<$Res> {
  _$VotingDriveJobStateCopyWithImpl(this._self, this._then);

  final VotingDriveJobState _self;
  final $Res Function(VotingDriveJobState) _then;

  /// Create a copy of VotingDriveJobState
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? stage = null,
    Object? eligibility = freezed,
    Object? status = freezed,
    Object? standing = freezed,
    Object? error = freezed,
  }) {
    return _then(VotingDriveJobState(
      stage: null == stage
          ? _self.stage
          : stage // ignore: cast_nullable_to_non_nullable
              as String,
      eligibility: freezed == eligibility
          ? _self.eligibility
          : eligibility // ignore: cast_nullable_to_non_nullable
              as VotingEligibilityPreview?,
      status: freezed == status
          ? _self.status
          : status // ignore: cast_nullable_to_non_nullable
              as VotingDriveStatus?,
      standing: freezed == standing
          ? _self.standing
          : standing // ignore: cast_nullable_to_non_nullable
              as VotingRoundStanding?,
      error: freezed == error
          ? _self.error
          : error // ignore: cast_nullable_to_non_nullable
              as String?,
    ));
  }

  /// Create a copy of VotingDriveJobState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $VotingEligibilityPreviewCopyWith<$Res>? get eligibility {
    if (_self.eligibility == null) {
      return null;
    }

    return $VotingEligibilityPreviewCopyWith<$Res>(_self.eligibility!, (value) {
      return _then(_self.copyWith(eligibility: value));
    });
  }

  /// Create a copy of VotingDriveJobState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $VotingDriveStatusCopyWith<$Res>? get status {
    if (_self.status == null) {
      return null;
    }

    return $VotingDriveStatusCopyWith<$Res>(_self.status!, (value) {
      return _then(_self.copyWith(status: value));
    });
  }

  /// Create a copy of VotingDriveJobState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $VotingRoundStandingCopyWith<$Res>? get standing {
    if (_self.standing == null) {
      return null;
    }

    return $VotingRoundStandingCopyWith<$Res>(_self.standing!, (value) {
      return _then(_self.copyWith(standing: value));
    });
  }
}

/// Adds pattern-matching-related methods to [VotingDriveJobState].
extension VotingDriveJobStatePatterns on VotingDriveJobState {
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
    TResult Function(_VotingDriveJobState value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingDriveJobState() when $default != null:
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
    TResult Function(_VotingDriveJobState value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDriveJobState():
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
    TResult? Function(_VotingDriveJobState value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDriveJobState() when $default != null:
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
            String stage,
            VotingEligibilityPreview? eligibility,
            VotingDriveStatus? status,
            VotingRoundStanding? standing,
            String? error)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingDriveJobState() when $default != null:
        return $default(_that.stage, _that.eligibility, _that.status,
            _that.standing, _that.error);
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
            String stage,
            VotingEligibilityPreview? eligibility,
            VotingDriveStatus? status,
            VotingRoundStanding? standing,
            String? error)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDriveJobState():
        return $default(_that.stage, _that.eligibility, _that.status,
            _that.standing, _that.error);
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
            String stage,
            VotingEligibilityPreview? eligibility,
            VotingDriveStatus? status,
            VotingRoundStanding? standing,
            String? error)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDriveJobState() when $default != null:
        return $default(_that.stage, _that.eligibility, _that.status,
            _that.standing, _that.error);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _VotingDriveJobState implements VotingDriveJobState {
  const _VotingDriveJobState(
      {required this.stage,
      this.eligibility,
      this.status,
      this.standing,
      this.error});

  @override
  final String stage;
  @override
  final VotingEligibilityPreview? eligibility;

  /// Last streamed run status; null before the run sent one.
  @override
  final VotingDriveStatus? status;

  /// Where the round stands in the sidecar, read when the page opened.
  @override
  final VotingRoundStanding? standing;
  @override
  final String? error;

  /// Create a copy of VotingDriveJobState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$VotingDriveJobStateCopyWith<_VotingDriveJobState> get copyWith =>
      __$VotingDriveJobStateCopyWithImpl<_VotingDriveJobState>(
          this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _VotingDriveJobState &&
            (identical(other.stage, stage) || other.stage == stage) &&
            (identical(other.eligibility, eligibility) ||
                other.eligibility == eligibility) &&
            (identical(other.status, status) || other.status == status) &&
            (identical(other.standing, standing) ||
                other.standing == standing) &&
            (identical(other.error, error) || other.error == error));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType, stage, eligibility, status, standing, error);
  }

  @override
  String toString() {
    return 'VotingDriveJobState(stage: $stage, eligibility: $eligibility, status: $status, standing: $standing, error: $error)';
  }
}

/// @nodoc
abstract mixin class _$VotingDriveJobStateCopyWith<$Res>
    implements $VotingDriveJobStateCopyWith<$Res> {
  factory _$VotingDriveJobStateCopyWith(_VotingDriveJobState value,
          $Res Function(_VotingDriveJobState) _then) =
      __$VotingDriveJobStateCopyWithImpl;
  @override
  @useResult
  $Res call(
      {String stage,
      VotingEligibilityPreview? eligibility,
      VotingDriveStatus? status,
      VotingRoundStanding? standing,
      String? error});

  @override
  $VotingEligibilityPreviewCopyWith<$Res>? get eligibility;
  @override
  $VotingDriveStatusCopyWith<$Res>? get status;
  @override
  $VotingRoundStandingCopyWith<$Res>? get standing;
}

/// @nodoc
class __$VotingDriveJobStateCopyWithImpl<$Res>
    implements _$VotingDriveJobStateCopyWith<$Res> {
  __$VotingDriveJobStateCopyWithImpl(this._self, this._then);

  final _VotingDriveJobState _self;
  final $Res Function(_VotingDriveJobState) _then;

  /// Create a copy of VotingDriveJobState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? stage = null,
    Object? eligibility = freezed,
    Object? status = freezed,
    Object? standing = freezed,
    Object? error = freezed,
  }) {
    return _then(_VotingDriveJobState(
      stage: null == stage
          ? _self.stage
          : stage // ignore: cast_nullable_to_non_nullable
              as String,
      eligibility: freezed == eligibility
          ? _self.eligibility
          : eligibility // ignore: cast_nullable_to_non_nullable
              as VotingEligibilityPreview?,
      status: freezed == status
          ? _self.status
          : status // ignore: cast_nullable_to_non_nullable
              as VotingDriveStatus?,
      standing: freezed == standing
          ? _self.standing
          : standing // ignore: cast_nullable_to_non_nullable
              as VotingRoundStanding?,
      error: freezed == error
          ? _self.error
          : error // ignore: cast_nullable_to_non_nullable
              as String?,
    ));
  }

  /// Create a copy of VotingDriveJobState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $VotingEligibilityPreviewCopyWith<$Res>? get eligibility {
    if (_self.eligibility == null) {
      return null;
    }

    return $VotingEligibilityPreviewCopyWith<$Res>(_self.eligibility!, (value) {
      return _then(_self.copyWith(eligibility: value));
    });
  }

  /// Create a copy of VotingDriveJobState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $VotingDriveStatusCopyWith<$Res>? get status {
    if (_self.status == null) {
      return null;
    }

    return $VotingDriveStatusCopyWith<$Res>(_self.status!, (value) {
      return _then(_self.copyWith(status: value));
    });
  }

  /// Create a copy of VotingDriveJobState
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $VotingRoundStandingCopyWith<$Res>? get standing {
    if (_self.standing == null) {
      return null;
    }

    return $VotingRoundStandingCopyWith<$Res>(_self.standing!, (value) {
      return _then(_self.copyWith(standing: value));
    });
  }
}

// dart format on
