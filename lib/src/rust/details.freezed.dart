// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'details.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;

/// @nodoc
mixin _$MissingReason {
  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType && other is MissingReason);
  }

  @override
  int get hashCode => runtimeType.hashCode;

  @override
  String toString() {
    return 'MissingReason()';
  }
}

/// @nodoc
class $MissingReasonCopyWith<$Res> {
  $MissingReasonCopyWith(MissingReason _, $Res Function(MissingReason) __);
}

/// Adds pattern-matching-related methods to [MissingReason].
extension MissingReasonPatterns on MissingReason {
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
    TResult Function(MissingReason_NotFetchedYet value)? notFetchedYet,
    TResult Function(MissingReason_Failed value)? failed,
    TResult Function(MissingReason_PublicOnly value)? publicOnly,
    TResult Function(MissingReason_RecipientPublicOnly value)?
        recipientPublicOnly,
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case MissingReason_NotFetchedYet() when notFetchedYet != null:
        return notFetchedYet(_that);
      case MissingReason_Failed() when failed != null:
        return failed(_that);
      case MissingReason_PublicOnly() when publicOnly != null:
        return publicOnly(_that);
      case MissingReason_RecipientPublicOnly() when recipientPublicOnly != null:
        return recipientPublicOnly(_that);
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
    required TResult Function(MissingReason_NotFetchedYet value) notFetchedYet,
    required TResult Function(MissingReason_Failed value) failed,
    required TResult Function(MissingReason_PublicOnly value) publicOnly,
    required TResult Function(MissingReason_RecipientPublicOnly value)
        recipientPublicOnly,
  }) {
    final _that = this;
    switch (_that) {
      case MissingReason_NotFetchedYet():
        return notFetchedYet(_that);
      case MissingReason_Failed():
        return failed(_that);
      case MissingReason_PublicOnly():
        return publicOnly(_that);
      case MissingReason_RecipientPublicOnly():
        return recipientPublicOnly(_that);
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
    TResult? Function(MissingReason_NotFetchedYet value)? notFetchedYet,
    TResult? Function(MissingReason_Failed value)? failed,
    TResult? Function(MissingReason_PublicOnly value)? publicOnly,
    TResult? Function(MissingReason_RecipientPublicOnly value)?
        recipientPublicOnly,
  }) {
    final _that = this;
    switch (_that) {
      case MissingReason_NotFetchedYet() when notFetchedYet != null:
        return notFetchedYet(_that);
      case MissingReason_Failed() when failed != null:
        return failed(_that);
      case MissingReason_PublicOnly() when publicOnly != null:
        return publicOnly(_that);
      case MissingReason_RecipientPublicOnly() when recipientPublicOnly != null:
        return recipientPublicOnly(_that);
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
    TResult Function()? notFetchedYet,
    TResult Function(String error)? failed,
    TResult Function()? publicOnly,
    TResult Function()? recipientPublicOnly,
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case MissingReason_NotFetchedYet() when notFetchedYet != null:
        return notFetchedYet();
      case MissingReason_Failed() when failed != null:
        return failed(_that.error);
      case MissingReason_PublicOnly() when publicOnly != null:
        return publicOnly();
      case MissingReason_RecipientPublicOnly() when recipientPublicOnly != null:
        return recipientPublicOnly();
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
    required TResult Function() notFetchedYet,
    required TResult Function(String error) failed,
    required TResult Function() publicOnly,
    required TResult Function() recipientPublicOnly,
  }) {
    final _that = this;
    switch (_that) {
      case MissingReason_NotFetchedYet():
        return notFetchedYet();
      case MissingReason_Failed():
        return failed(_that.error);
      case MissingReason_PublicOnly():
        return publicOnly();
      case MissingReason_RecipientPublicOnly():
        return recipientPublicOnly();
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
    TResult? Function()? notFetchedYet,
    TResult? Function(String error)? failed,
    TResult? Function()? publicOnly,
    TResult? Function()? recipientPublicOnly,
  }) {
    final _that = this;
    switch (_that) {
      case MissingReason_NotFetchedYet() when notFetchedYet != null:
        return notFetchedYet();
      case MissingReason_Failed() when failed != null:
        return failed(_that.error);
      case MissingReason_PublicOnly() when publicOnly != null:
        return publicOnly();
      case MissingReason_RecipientPublicOnly() when recipientPublicOnly != null:
        return recipientPublicOnly();
      case _:
        return null;
    }
  }
}

/// @nodoc

class MissingReason_NotFetchedYet extends MissingReason {
  const MissingReason_NotFetchedYet() : super._();

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is MissingReason_NotFetchedYet);
  }

  @override
  int get hashCode => runtimeType.hashCode;

  @override
  String toString() {
    return 'MissingReason.notFetchedYet()';
  }
}

/// @nodoc

class MissingReason_Failed extends MissingReason {
  const MissingReason_Failed({required this.error}) : super._();

  final String error;

  /// Create a copy of MissingReason
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $MissingReason_FailedCopyWith<MissingReason_Failed> get copyWith =>
      _$MissingReason_FailedCopyWithImpl<MissingReason_Failed>(
          this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is MissingReason_Failed &&
            (identical(other.error, error) || other.error == error));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, error);
  }

  @override
  String toString() {
    return 'MissingReason.failed(error: $error)';
  }
}

/// @nodoc
abstract mixin class $MissingReason_FailedCopyWith<$Res>
    implements $MissingReasonCopyWith<$Res> {
  factory $MissingReason_FailedCopyWith(MissingReason_Failed value,
          $Res Function(MissingReason_Failed) _then) =
      _$MissingReason_FailedCopyWithImpl;
  @useResult
  $Res call({String error});
}

/// @nodoc
class _$MissingReason_FailedCopyWithImpl<$Res>
    implements $MissingReason_FailedCopyWith<$Res> {
  _$MissingReason_FailedCopyWithImpl(this._self, this._then);

  final MissingReason_Failed _self;
  final $Res Function(MissingReason_Failed) _then;

  /// Create a copy of MissingReason
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  $Res call({
    Object? error = null,
  }) {
    return _then(MissingReason_Failed(
      error: null == error
          ? _self.error
          : error // ignore: cast_nullable_to_non_nullable
              as String,
    ));
  }
}

/// @nodoc

class MissingReason_PublicOnly extends MissingReason {
  const MissingReason_PublicOnly() : super._();

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType && other is MissingReason_PublicOnly);
  }

  @override
  int get hashCode => runtimeType.hashCode;

  @override
  String toString() {
    return 'MissingReason.publicOnly()';
  }
}

/// @nodoc

class MissingReason_RecipientPublicOnly extends MissingReason {
  const MissingReason_RecipientPublicOnly() : super._();

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is MissingReason_RecipientPublicOnly);
  }

  @override
  int get hashCode => runtimeType.hashCode;

  @override
  String toString() {
    return 'MissingReason.recipientPublicOnly()';
  }
}

// dart format on
