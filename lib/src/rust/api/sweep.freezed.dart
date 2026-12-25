// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'sweep.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;

/// @nodoc
mixin _$ScanEvent {
  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType && other is ScanEvent);
  }

  @override
  int get hashCode => runtimeType.hashCode;

  @override
  String toString() {
    return 'ScanEvent()';
  }
}

/// @nodoc
class $ScanEventCopyWith<$Res> {
  $ScanEventCopyWith(ScanEvent _, $Res Function(ScanEvent) __);
}

/// Adds pattern-matching-related methods to [ScanEvent].
extension ScanEventPatterns on ScanEvent {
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
  TResult maybeMap<TResult extends Object?>({
    TResult Function(ScanEvent_Address value)? address,
    TResult Function(ScanEvent_PrivateLookup value)? privateLookup,
    TResult Function(ScanEvent_PrivateLookupFailed value)? privateLookupFailed,
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case ScanEvent_Address() when address != null:
        return address(_that);
      case ScanEvent_PrivateLookup() when privateLookup != null:
        return privateLookup(_that);
      case ScanEvent_PrivateLookupFailed() when privateLookupFailed != null:
        return privateLookupFailed(_that);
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
  TResult map<TResult extends Object?>({
    required TResult Function(ScanEvent_Address value) address,
    required TResult Function(ScanEvent_PrivateLookup value) privateLookup,
    required TResult Function(ScanEvent_PrivateLookupFailed value)
        privateLookupFailed,
  }) {
    final _that = this;
    switch (_that) {
      case ScanEvent_Address():
        return address(_that);
      case ScanEvent_PrivateLookup():
        return privateLookup(_that);
      case ScanEvent_PrivateLookupFailed():
        return privateLookupFailed(_that);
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
  TResult? mapOrNull<TResult extends Object?>({
    TResult? Function(ScanEvent_Address value)? address,
    TResult? Function(ScanEvent_PrivateLookup value)? privateLookup,
    TResult? Function(ScanEvent_PrivateLookupFailed value)? privateLookupFailed,
  }) {
    final _that = this;
    switch (_that) {
      case ScanEvent_Address() when address != null:
        return address(_that);
      case ScanEvent_PrivateLookup() when privateLookup != null:
        return privateLookup(_that);
      case ScanEvent_PrivateLookupFailed() when privateLookupFailed != null:
        return privateLookupFailed(_that);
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
  TResult maybeWhen<TResult extends Object?>({
    TResult Function(String address)? address,
    TResult Function(int attempt, int attempts)? privateLookup,
    TResult Function(String reason)? privateLookupFailed,
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case ScanEvent_Address() when address != null:
        return address(_that.address);
      case ScanEvent_PrivateLookup() when privateLookup != null:
        return privateLookup(_that.attempt, _that.attempts);
      case ScanEvent_PrivateLookupFailed() when privateLookupFailed != null:
        return privateLookupFailed(_that.reason);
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
  TResult when<TResult extends Object?>({
    required TResult Function(String address) address,
    required TResult Function(int attempt, int attempts) privateLookup,
    required TResult Function(String reason) privateLookupFailed,
  }) {
    final _that = this;
    switch (_that) {
      case ScanEvent_Address():
        return address(_that.address);
      case ScanEvent_PrivateLookup():
        return privateLookup(_that.attempt, _that.attempts);
      case ScanEvent_PrivateLookupFailed():
        return privateLookupFailed(_that.reason);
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
  TResult? whenOrNull<TResult extends Object?>({
    TResult? Function(String address)? address,
    TResult? Function(int attempt, int attempts)? privateLookup,
    TResult? Function(String reason)? privateLookupFailed,
  }) {
    final _that = this;
    switch (_that) {
      case ScanEvent_Address() when address != null:
        return address(_that.address);
      case ScanEvent_PrivateLookup() when privateLookup != null:
        return privateLookup(_that.attempt, _that.attempts);
      case ScanEvent_PrivateLookupFailed() when privateLookupFailed != null:
        return privateLookupFailed(_that.reason);
      case _:
        return null;
    }
  }
}

/// @nodoc

class ScanEvent_Address extends ScanEvent {
  const ScanEvent_Address({required this.address}) : super._();

  final String address;

  /// Create a copy of ScanEvent
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $ScanEvent_AddressCopyWith<ScanEvent_Address> get copyWith =>
      _$ScanEvent_AddressCopyWithImpl<ScanEvent_Address>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is ScanEvent_Address &&
            (identical(other.address, address) || other.address == address));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, address);
  }

  @override
  String toString() {
    return 'ScanEvent.address(address: $address)';
  }
}

/// @nodoc
abstract mixin class $ScanEvent_AddressCopyWith<$Res>
    implements $ScanEventCopyWith<$Res> {
  factory $ScanEvent_AddressCopyWith(
          ScanEvent_Address value, $Res Function(ScanEvent_Address) _then) =
      _$ScanEvent_AddressCopyWithImpl;
  @useResult
  $Res call({String address});
}

/// @nodoc
class _$ScanEvent_AddressCopyWithImpl<$Res>
    implements $ScanEvent_AddressCopyWith<$Res> {
  _$ScanEvent_AddressCopyWithImpl(this._self, this._then);

  final ScanEvent_Address _self;
  final $Res Function(ScanEvent_Address) _then;

  /// Create a copy of ScanEvent
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  $Res call({
    Object? address = null,
  }) {
    return _then(ScanEvent_Address(
      address: null == address
          ? _self.address
          : address // ignore: cast_nullable_to_non_nullable
              as String,
    ));
  }
}

/// @nodoc

class ScanEvent_PrivateLookup extends ScanEvent {
  const ScanEvent_PrivateLookup({required this.attempt, required this.attempts})
      : super._();

  final int attempt;
  final int attempts;

  /// Create a copy of ScanEvent
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $ScanEvent_PrivateLookupCopyWith<ScanEvent_PrivateLookup> get copyWith =>
      _$ScanEvent_PrivateLookupCopyWithImpl<ScanEvent_PrivateLookup>(
          this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is ScanEvent_PrivateLookup &&
            (identical(other.attempt, attempt) || other.attempt == attempt) &&
            (identical(other.attempts, attempts) ||
                other.attempts == attempts));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, attempt, attempts);
  }

  @override
  String toString() {
    return 'ScanEvent.privateLookup(attempt: $attempt, attempts: $attempts)';
  }
}

/// @nodoc
abstract mixin class $ScanEvent_PrivateLookupCopyWith<$Res>
    implements $ScanEventCopyWith<$Res> {
  factory $ScanEvent_PrivateLookupCopyWith(ScanEvent_PrivateLookup value,
          $Res Function(ScanEvent_PrivateLookup) _then) =
      _$ScanEvent_PrivateLookupCopyWithImpl;
  @useResult
  $Res call({int attempt, int attempts});
}

/// @nodoc
class _$ScanEvent_PrivateLookupCopyWithImpl<$Res>
    implements $ScanEvent_PrivateLookupCopyWith<$Res> {
  _$ScanEvent_PrivateLookupCopyWithImpl(this._self, this._then);

  final ScanEvent_PrivateLookup _self;
  final $Res Function(ScanEvent_PrivateLookup) _then;

  /// Create a copy of ScanEvent
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  $Res call({
    Object? attempt = null,
    Object? attempts = null,
  }) {
    return _then(ScanEvent_PrivateLookup(
      attempt: null == attempt
          ? _self.attempt
          : attempt // ignore: cast_nullable_to_non_nullable
              as int,
      attempts: null == attempts
          ? _self.attempts
          : attempts // ignore: cast_nullable_to_non_nullable
              as int,
    ));
  }
}

/// @nodoc

class ScanEvent_PrivateLookupFailed extends ScanEvent {
  const ScanEvent_PrivateLookupFailed({required this.reason}) : super._();

  final String reason;

  /// Create a copy of ScanEvent
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $ScanEvent_PrivateLookupFailedCopyWith<ScanEvent_PrivateLookupFailed>
      get copyWith => _$ScanEvent_PrivateLookupFailedCopyWithImpl<
          ScanEvent_PrivateLookupFailed>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is ScanEvent_PrivateLookupFailed &&
            (identical(other.reason, reason) || other.reason == reason));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, reason);
  }

  @override
  String toString() {
    return 'ScanEvent.privateLookupFailed(reason: $reason)';
  }
}

/// @nodoc
abstract mixin class $ScanEvent_PrivateLookupFailedCopyWith<$Res>
    implements $ScanEventCopyWith<$Res> {
  factory $ScanEvent_PrivateLookupFailedCopyWith(
          ScanEvent_PrivateLookupFailed value,
          $Res Function(ScanEvent_PrivateLookupFailed) _then) =
      _$ScanEvent_PrivateLookupFailedCopyWithImpl;
  @useResult
  $Res call({String reason});
}

/// @nodoc
class _$ScanEvent_PrivateLookupFailedCopyWithImpl<$Res>
    implements $ScanEvent_PrivateLookupFailedCopyWith<$Res> {
  _$ScanEvent_PrivateLookupFailedCopyWithImpl(this._self, this._then);

  final ScanEvent_PrivateLookupFailed _self;
  final $Res Function(ScanEvent_PrivateLookupFailed) _then;

  /// Create a copy of ScanEvent
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  $Res call({
    Object? reason = null,
  }) {
    return _then(ScanEvent_PrivateLookupFailed(
      reason: null == reason
          ? _self.reason
          : reason // ignore: cast_nullable_to_non_nullable
              as String,
    ));
  }
}

// dart format on
