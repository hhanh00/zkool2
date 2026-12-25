// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'voting_store.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;

/// @nodoc
mixin _$VotingStoreProblem {
  bool get inUse;
  String get message;

  /// Create a copy of VotingStoreProblem
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $VotingStoreProblemCopyWith<VotingStoreProblem> get copyWith =>
      _$VotingStoreProblemCopyWithImpl<VotingStoreProblem>(
          this as VotingStoreProblem, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as VotingStoreProblem;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is VotingStoreProblem &&
            (identical(other.inUse, _this.inUse) ||
                other.inUse == _this.inUse) &&
            (identical(other.message, _this.message) ||
                other.message == _this.message));
  }

  @override
  int get hashCode {
    final _this = this as VotingStoreProblem;
    return Object.hash(runtimeType, _this.inUse, _this.message);
  }

  @override
  String toString() {
    final _this = this as VotingStoreProblem;
    return 'VotingStoreProblem(inUse: ${_this.inUse}, message: ${_this.message})';
  }
}

/// @nodoc
abstract mixin class $VotingStoreProblemCopyWith<$Res> {
  factory $VotingStoreProblemCopyWith(
          VotingStoreProblem value, $Res Function(VotingStoreProblem) _then) =
      _$VotingStoreProblemCopyWithImpl;
  @useResult
  $Res call({bool inUse, String message});
}

/// @nodoc
class _$VotingStoreProblemCopyWithImpl<$Res>
    implements $VotingStoreProblemCopyWith<$Res> {
  _$VotingStoreProblemCopyWithImpl(this._self, this._then);

  final VotingStoreProblem _self;
  final $Res Function(VotingStoreProblem) _then;

  /// Create a copy of VotingStoreProblem
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? inUse = null,
    Object? message = null,
  }) {
    return _then(VotingStoreProblem(
      inUse: null == inUse
          ? _self.inUse
          : inUse // ignore: cast_nullable_to_non_nullable
              as bool,
      message: null == message
          ? _self.message
          : message // ignore: cast_nullable_to_non_nullable
              as String,
    ));
  }
}

/// Adds pattern-matching-related methods to [VotingStoreProblem].
extension VotingStoreProblemPatterns on VotingStoreProblem {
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
    TResult Function(_VotingStoreProblem value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingStoreProblem() when $default != null:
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
    TResult Function(_VotingStoreProblem value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingStoreProblem():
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
    TResult? Function(_VotingStoreProblem value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingStoreProblem() when $default != null:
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
    TResult Function(bool inUse, String message)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingStoreProblem() when $default != null:
        return $default(_that.inUse, _that.message);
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
    TResult Function(bool inUse, String message) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingStoreProblem():
        return $default(_that.inUse, _that.message);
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
    TResult? Function(bool inUse, String message)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingStoreProblem() when $default != null:
        return $default(_that.inUse, _that.message);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _VotingStoreProblem implements VotingStoreProblem {
  const _VotingStoreProblem({required this.inUse, required this.message});

  @override
  final bool inUse;
  @override
  final String message;

  /// Create a copy of VotingStoreProblem
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$VotingStoreProblemCopyWith<_VotingStoreProblem> get copyWith =>
      __$VotingStoreProblemCopyWithImpl<_VotingStoreProblem>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _VotingStoreProblem &&
            (identical(other.inUse, inUse) || other.inUse == inUse) &&
            (identical(other.message, message) || other.message == message));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, inUse, message);
  }

  @override
  String toString() {
    return 'VotingStoreProblem(inUse: $inUse, message: $message)';
  }
}

/// @nodoc
abstract mixin class _$VotingStoreProblemCopyWith<$Res>
    implements $VotingStoreProblemCopyWith<$Res> {
  factory _$VotingStoreProblemCopyWith(
          _VotingStoreProblem value, $Res Function(_VotingStoreProblem) _then) =
      __$VotingStoreProblemCopyWithImpl;
  @override
  @useResult
  $Res call({bool inUse, String message});
}

/// @nodoc
class __$VotingStoreProblemCopyWithImpl<$Res>
    implements _$VotingStoreProblemCopyWith<$Res> {
  __$VotingStoreProblemCopyWithImpl(this._self, this._then);

  final _VotingStoreProblem _self;
  final $Res Function(_VotingStoreProblem) _then;

  /// Create a copy of VotingStoreProblem
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? inUse = null,
    Object? message = null,
  }) {
    return _then(_VotingStoreProblem(
      inUse: null == inUse
          ? _self.inUse
          : inUse // ignore: cast_nullable_to_non_nullable
              as bool,
      message: null == message
          ? _self.message
          : message // ignore: cast_nullable_to_non_nullable
              as String,
    ));
  }
}

// dart format on
