// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'voting_drive.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;

/// @nodoc
mixin _$VotingDelegationRequest {
  int get bundleIndex;
  int get bundleCount;
  BigInt get delegatedWeightZatoshi;
  BigInt get eligibleWeightZatoshi;
  String get displayMemo;
  PcztPackage get package;

  /// Create a copy of VotingDelegationRequest
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $VotingDelegationRequestCopyWith<VotingDelegationRequest> get copyWith =>
      _$VotingDelegationRequestCopyWithImpl<VotingDelegationRequest>(
          this as VotingDelegationRequest, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as VotingDelegationRequest;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is VotingDelegationRequest &&
            (identical(other.bundleIndex, _this.bundleIndex) ||
                other.bundleIndex == _this.bundleIndex) &&
            (identical(other.bundleCount, _this.bundleCount) ||
                other.bundleCount == _this.bundleCount) &&
            (identical(other.delegatedWeightZatoshi,
                    _this.delegatedWeightZatoshi) ||
                other.delegatedWeightZatoshi == _this.delegatedWeightZatoshi) &&
            (identical(
                    other.eligibleWeightZatoshi, _this.eligibleWeightZatoshi) ||
                other.eligibleWeightZatoshi == _this.eligibleWeightZatoshi) &&
            (identical(other.displayMemo, _this.displayMemo) ||
                other.displayMemo == _this.displayMemo) &&
            (identical(other.package, _this.package) ||
                other.package == _this.package));
  }

  @override
  int get hashCode {
    final _this = this as VotingDelegationRequest;
    return Object.hash(
        runtimeType,
        _this.bundleIndex,
        _this.bundleCount,
        _this.delegatedWeightZatoshi,
        _this.eligibleWeightZatoshi,
        _this.displayMemo,
        _this.package);
  }

  @override
  String toString() {
    final _this = this as VotingDelegationRequest;
    return 'VotingDelegationRequest(bundleIndex: ${_this.bundleIndex}, bundleCount: ${_this.bundleCount}, delegatedWeightZatoshi: ${_this.delegatedWeightZatoshi}, eligibleWeightZatoshi: ${_this.eligibleWeightZatoshi}, displayMemo: ${_this.displayMemo}, package: ${_this.package})';
  }
}

/// @nodoc
abstract mixin class $VotingDelegationRequestCopyWith<$Res> {
  factory $VotingDelegationRequestCopyWith(VotingDelegationRequest value,
          $Res Function(VotingDelegationRequest) _then) =
      _$VotingDelegationRequestCopyWithImpl;
  @useResult
  $Res call(
      {int bundleIndex,
      int bundleCount,
      BigInt delegatedWeightZatoshi,
      BigInt eligibleWeightZatoshi,
      String displayMemo,
      PcztPackage package});

  $PcztPackageCopyWith<$Res> get package;
}

/// @nodoc
class _$VotingDelegationRequestCopyWithImpl<$Res>
    implements $VotingDelegationRequestCopyWith<$Res> {
  _$VotingDelegationRequestCopyWithImpl(this._self, this._then);

  final VotingDelegationRequest _self;
  final $Res Function(VotingDelegationRequest) _then;

  /// Create a copy of VotingDelegationRequest
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? bundleIndex = null,
    Object? bundleCount = null,
    Object? delegatedWeightZatoshi = null,
    Object? eligibleWeightZatoshi = null,
    Object? displayMemo = null,
    Object? package = null,
  }) {
    return _then(VotingDelegationRequest(
      bundleIndex: null == bundleIndex
          ? _self.bundleIndex
          : bundleIndex // ignore: cast_nullable_to_non_nullable
              as int,
      bundleCount: null == bundleCount
          ? _self.bundleCount
          : bundleCount // ignore: cast_nullable_to_non_nullable
              as int,
      delegatedWeightZatoshi: null == delegatedWeightZatoshi
          ? _self.delegatedWeightZatoshi
          : delegatedWeightZatoshi // ignore: cast_nullable_to_non_nullable
              as BigInt,
      eligibleWeightZatoshi: null == eligibleWeightZatoshi
          ? _self.eligibleWeightZatoshi
          : eligibleWeightZatoshi // ignore: cast_nullable_to_non_nullable
              as BigInt,
      displayMemo: null == displayMemo
          ? _self.displayMemo
          : displayMemo // ignore: cast_nullable_to_non_nullable
              as String,
      package: null == package
          ? _self.package
          : package // ignore: cast_nullable_to_non_nullable
              as PcztPackage,
    ));
  }

  /// Create a copy of VotingDelegationRequest
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $PcztPackageCopyWith<$Res> get package {
    return $PcztPackageCopyWith<$Res>(_self.package, (value) {
      return _then(_self.copyWith(package: value));
    });
  }
}

/// Adds pattern-matching-related methods to [VotingDelegationRequest].
extension VotingDelegationRequestPatterns on VotingDelegationRequest {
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
    TResult Function(_VotingDelegationRequest value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingDelegationRequest() when $default != null:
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
    TResult Function(_VotingDelegationRequest value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDelegationRequest():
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
    TResult? Function(_VotingDelegationRequest value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDelegationRequest() when $default != null:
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
            int bundleIndex,
            int bundleCount,
            BigInt delegatedWeightZatoshi,
            BigInt eligibleWeightZatoshi,
            String displayMemo,
            PcztPackage package)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingDelegationRequest() when $default != null:
        return $default(
            _that.bundleIndex,
            _that.bundleCount,
            _that.delegatedWeightZatoshi,
            _that.eligibleWeightZatoshi,
            _that.displayMemo,
            _that.package);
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
            int bundleIndex,
            int bundleCount,
            BigInt delegatedWeightZatoshi,
            BigInt eligibleWeightZatoshi,
            String displayMemo,
            PcztPackage package)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDelegationRequest():
        return $default(
            _that.bundleIndex,
            _that.bundleCount,
            _that.delegatedWeightZatoshi,
            _that.eligibleWeightZatoshi,
            _that.displayMemo,
            _that.package);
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
            int bundleIndex,
            int bundleCount,
            BigInt delegatedWeightZatoshi,
            BigInt eligibleWeightZatoshi,
            String displayMemo,
            PcztPackage package)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDelegationRequest() when $default != null:
        return $default(
            _that.bundleIndex,
            _that.bundleCount,
            _that.delegatedWeightZatoshi,
            _that.eligibleWeightZatoshi,
            _that.displayMemo,
            _that.package);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _VotingDelegationRequest implements VotingDelegationRequest {
  const _VotingDelegationRequest(
      {required this.bundleIndex,
      required this.bundleCount,
      required this.delegatedWeightZatoshi,
      required this.eligibleWeightZatoshi,
      required this.displayMemo,
      required this.package});

  @override
  final int bundleIndex;
  @override
  final int bundleCount;
  @override
  final BigInt delegatedWeightZatoshi;
  @override
  final BigInt eligibleWeightZatoshi;
  @override
  final String displayMemo;
  @override
  final PcztPackage package;

  /// Create a copy of VotingDelegationRequest
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$VotingDelegationRequestCopyWith<_VotingDelegationRequest> get copyWith =>
      __$VotingDelegationRequestCopyWithImpl<_VotingDelegationRequest>(
          this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _VotingDelegationRequest &&
            (identical(other.bundleIndex, bundleIndex) ||
                other.bundleIndex == bundleIndex) &&
            (identical(other.bundleCount, bundleCount) ||
                other.bundleCount == bundleCount) &&
            (identical(other.delegatedWeightZatoshi, delegatedWeightZatoshi) ||
                other.delegatedWeightZatoshi == delegatedWeightZatoshi) &&
            (identical(other.eligibleWeightZatoshi, eligibleWeightZatoshi) ||
                other.eligibleWeightZatoshi == eligibleWeightZatoshi) &&
            (identical(other.displayMemo, displayMemo) ||
                other.displayMemo == displayMemo) &&
            (identical(other.package, package) || other.package == package));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, bundleIndex, bundleCount,
        delegatedWeightZatoshi, eligibleWeightZatoshi, displayMemo, package);
  }

  @override
  String toString() {
    return 'VotingDelegationRequest(bundleIndex: $bundleIndex, bundleCount: $bundleCount, delegatedWeightZatoshi: $delegatedWeightZatoshi, eligibleWeightZatoshi: $eligibleWeightZatoshi, displayMemo: $displayMemo, package: $package)';
  }
}

/// @nodoc
abstract mixin class _$VotingDelegationRequestCopyWith<$Res>
    implements $VotingDelegationRequestCopyWith<$Res> {
  factory _$VotingDelegationRequestCopyWith(_VotingDelegationRequest value,
          $Res Function(_VotingDelegationRequest) _then) =
      __$VotingDelegationRequestCopyWithImpl;
  @override
  @useResult
  $Res call(
      {int bundleIndex,
      int bundleCount,
      BigInt delegatedWeightZatoshi,
      BigInt eligibleWeightZatoshi,
      String displayMemo,
      PcztPackage package});

  @override
  $PcztPackageCopyWith<$Res> get package;
}

/// @nodoc
class __$VotingDelegationRequestCopyWithImpl<$Res>
    implements _$VotingDelegationRequestCopyWith<$Res> {
  __$VotingDelegationRequestCopyWithImpl(this._self, this._then);

  final _VotingDelegationRequest _self;
  final $Res Function(_VotingDelegationRequest) _then;

  /// Create a copy of VotingDelegationRequest
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? bundleIndex = null,
    Object? bundleCount = null,
    Object? delegatedWeightZatoshi = null,
    Object? eligibleWeightZatoshi = null,
    Object? displayMemo = null,
    Object? package = null,
  }) {
    return _then(_VotingDelegationRequest(
      bundleIndex: null == bundleIndex
          ? _self.bundleIndex
          : bundleIndex // ignore: cast_nullable_to_non_nullable
              as int,
      bundleCount: null == bundleCount
          ? _self.bundleCount
          : bundleCount // ignore: cast_nullable_to_non_nullable
              as int,
      delegatedWeightZatoshi: null == delegatedWeightZatoshi
          ? _self.delegatedWeightZatoshi
          : delegatedWeightZatoshi // ignore: cast_nullable_to_non_nullable
              as BigInt,
      eligibleWeightZatoshi: null == eligibleWeightZatoshi
          ? _self.eligibleWeightZatoshi
          : eligibleWeightZatoshi // ignore: cast_nullable_to_non_nullable
              as BigInt,
      displayMemo: null == displayMemo
          ? _self.displayMemo
          : displayMemo // ignore: cast_nullable_to_non_nullable
              as String,
      package: null == package
          ? _self.package
          : package // ignore: cast_nullable_to_non_nullable
              as PcztPackage,
    ));
  }

  /// Create a copy of VotingDelegationRequest
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $PcztPackageCopyWith<$Res> get package {
    return $PcztPackageCopyWith<$Res>(_self.package, (value) {
      return _then(_self.copyWith(package: value));
    });
  }
}

/// @nodoc
mixin _$VotingDriveStatus {
  String get roundId;
  String get phase;
  bool get running;
  BigInt get dispatches;
  int get completedProposals;
  int get totalProposals;
  int get remainingObligations;
  int get sharesConfirmed;
  int get sharesTotal;
  String? get quiescence;
  List<String> get failures;

  /// Create a copy of VotingDriveStatus
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $VotingDriveStatusCopyWith<VotingDriveStatus> get copyWith =>
      _$VotingDriveStatusCopyWithImpl<VotingDriveStatus>(
          this as VotingDriveStatus, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as VotingDriveStatus;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is VotingDriveStatus &&
            (identical(other.roundId, _this.roundId) ||
                other.roundId == _this.roundId) &&
            (identical(other.phase, _this.phase) ||
                other.phase == _this.phase) &&
            (identical(other.running, _this.running) ||
                other.running == _this.running) &&
            (identical(other.dispatches, _this.dispatches) ||
                other.dispatches == _this.dispatches) &&
            (identical(other.completedProposals, _this.completedProposals) ||
                other.completedProposals == _this.completedProposals) &&
            (identical(other.totalProposals, _this.totalProposals) ||
                other.totalProposals == _this.totalProposals) &&
            (identical(
                    other.remainingObligations, _this.remainingObligations) ||
                other.remainingObligations == _this.remainingObligations) &&
            (identical(other.sharesConfirmed, _this.sharesConfirmed) ||
                other.sharesConfirmed == _this.sharesConfirmed) &&
            (identical(other.sharesTotal, _this.sharesTotal) ||
                other.sharesTotal == _this.sharesTotal) &&
            (identical(other.quiescence, _this.quiescence) ||
                other.quiescence == _this.quiescence) &&
            const DeepCollectionEquality()
                .equals(other.failures, _this.failures));
  }

  @override
  int get hashCode {
    final _this = this as VotingDriveStatus;
    return Object.hash(
        runtimeType,
        _this.roundId,
        _this.phase,
        _this.running,
        _this.dispatches,
        _this.completedProposals,
        _this.totalProposals,
        _this.remainingObligations,
        _this.sharesConfirmed,
        _this.sharesTotal,
        _this.quiescence,
        const DeepCollectionEquality().hash(_this.failures));
  }

  @override
  String toString() {
    final _this = this as VotingDriveStatus;
    return 'VotingDriveStatus(roundId: ${_this.roundId}, phase: ${_this.phase}, running: ${_this.running}, dispatches: ${_this.dispatches}, completedProposals: ${_this.completedProposals}, totalProposals: ${_this.totalProposals}, remainingObligations: ${_this.remainingObligations}, sharesConfirmed: ${_this.sharesConfirmed}, sharesTotal: ${_this.sharesTotal}, quiescence: ${_this.quiescence}, failures: ${_this.failures})';
  }
}

/// @nodoc
abstract mixin class $VotingDriveStatusCopyWith<$Res> {
  factory $VotingDriveStatusCopyWith(
          VotingDriveStatus value, $Res Function(VotingDriveStatus) _then) =
      _$VotingDriveStatusCopyWithImpl;
  @useResult
  $Res call(
      {String roundId,
      String phase,
      bool running,
      BigInt dispatches,
      int completedProposals,
      int totalProposals,
      int remainingObligations,
      int sharesConfirmed,
      int sharesTotal,
      String? quiescence,
      List<String> failures});
}

/// @nodoc
class _$VotingDriveStatusCopyWithImpl<$Res>
    implements $VotingDriveStatusCopyWith<$Res> {
  _$VotingDriveStatusCopyWithImpl(this._self, this._then);

  final VotingDriveStatus _self;
  final $Res Function(VotingDriveStatus) _then;

  /// Create a copy of VotingDriveStatus
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? roundId = null,
    Object? phase = null,
    Object? running = null,
    Object? dispatches = null,
    Object? completedProposals = null,
    Object? totalProposals = null,
    Object? remainingObligations = null,
    Object? sharesConfirmed = null,
    Object? sharesTotal = null,
    Object? quiescence = freezed,
    Object? failures = null,
  }) {
    return _then(VotingDriveStatus(
      roundId: null == roundId
          ? _self.roundId
          : roundId // ignore: cast_nullable_to_non_nullable
              as String,
      phase: null == phase
          ? _self.phase
          : phase // ignore: cast_nullable_to_non_nullable
              as String,
      running: null == running
          ? _self.running
          : running // ignore: cast_nullable_to_non_nullable
              as bool,
      dispatches: null == dispatches
          ? _self.dispatches
          : dispatches // ignore: cast_nullable_to_non_nullable
              as BigInt,
      completedProposals: null == completedProposals
          ? _self.completedProposals
          : completedProposals // ignore: cast_nullable_to_non_nullable
              as int,
      totalProposals: null == totalProposals
          ? _self.totalProposals
          : totalProposals // ignore: cast_nullable_to_non_nullable
              as int,
      remainingObligations: null == remainingObligations
          ? _self.remainingObligations
          : remainingObligations // ignore: cast_nullable_to_non_nullable
              as int,
      sharesConfirmed: null == sharesConfirmed
          ? _self.sharesConfirmed
          : sharesConfirmed // ignore: cast_nullable_to_non_nullable
              as int,
      sharesTotal: null == sharesTotal
          ? _self.sharesTotal
          : sharesTotal // ignore: cast_nullable_to_non_nullable
              as int,
      quiescence: freezed == quiescence
          ? _self.quiescence
          : quiescence // ignore: cast_nullable_to_non_nullable
              as String?,
      failures: null == failures
          ? _self.failures
          : failures // ignore: cast_nullable_to_non_nullable
              as List<String>,
    ));
  }
}

/// Adds pattern-matching-related methods to [VotingDriveStatus].
extension VotingDriveStatusPatterns on VotingDriveStatus {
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
    TResult Function(_VotingDriveStatus value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingDriveStatus() when $default != null:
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
    TResult Function(_VotingDriveStatus value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDriveStatus():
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
    TResult? Function(_VotingDriveStatus value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDriveStatus() when $default != null:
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
            String roundId,
            String phase,
            bool running,
            BigInt dispatches,
            int completedProposals,
            int totalProposals,
            int remainingObligations,
            int sharesConfirmed,
            int sharesTotal,
            String? quiescence,
            List<String> failures)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingDriveStatus() when $default != null:
        return $default(
            _that.roundId,
            _that.phase,
            _that.running,
            _that.dispatches,
            _that.completedProposals,
            _that.totalProposals,
            _that.remainingObligations,
            _that.sharesConfirmed,
            _that.sharesTotal,
            _that.quiescence,
            _that.failures);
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
            String roundId,
            String phase,
            bool running,
            BigInt dispatches,
            int completedProposals,
            int totalProposals,
            int remainingObligations,
            int sharesConfirmed,
            int sharesTotal,
            String? quiescence,
            List<String> failures)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDriveStatus():
        return $default(
            _that.roundId,
            _that.phase,
            _that.running,
            _that.dispatches,
            _that.completedProposals,
            _that.totalProposals,
            _that.remainingObligations,
            _that.sharesConfirmed,
            _that.sharesTotal,
            _that.quiescence,
            _that.failures);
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
            String roundId,
            String phase,
            bool running,
            BigInt dispatches,
            int completedProposals,
            int totalProposals,
            int remainingObligations,
            int sharesConfirmed,
            int sharesTotal,
            String? quiescence,
            List<String> failures)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingDriveStatus() when $default != null:
        return $default(
            _that.roundId,
            _that.phase,
            _that.running,
            _that.dispatches,
            _that.completedProposals,
            _that.totalProposals,
            _that.remainingObligations,
            _that.sharesConfirmed,
            _that.sharesTotal,
            _that.quiescence,
            _that.failures);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _VotingDriveStatus implements VotingDriveStatus {
  const _VotingDriveStatus(
      {required this.roundId,
      required this.phase,
      required this.running,
      required this.dispatches,
      required this.completedProposals,
      required this.totalProposals,
      required this.remainingObligations,
      required this.sharesConfirmed,
      required this.sharesTotal,
      this.quiescence,
      required List<String> failures})
      : _failures = failures;

  @override
  final String roundId;
  @override
  final String phase;
  @override
  final bool running;
  @override
  final BigInt dispatches;
  @override
  final int completedProposals;
  @override
  final int totalProposals;
  @override
  final int remainingObligations;
  @override
  final int sharesConfirmed;
  @override
  final int sharesTotal;
  @override
  final String? quiescence;
  final List<String> _failures;
  @override
  List<String> get failures {
    if (_failures is EqualUnmodifiableListView) return _failures;
    // ignore: implicit_dynamic_type
    return EqualUnmodifiableListView(_failures);
  }

  /// Create a copy of VotingDriveStatus
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$VotingDriveStatusCopyWith<_VotingDriveStatus> get copyWith =>
      __$VotingDriveStatusCopyWithImpl<_VotingDriveStatus>(this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _VotingDriveStatus &&
            (identical(other.roundId, roundId) || other.roundId == roundId) &&
            (identical(other.phase, phase) || other.phase == phase) &&
            (identical(other.running, running) || other.running == running) &&
            (identical(other.dispatches, dispatches) ||
                other.dispatches == dispatches) &&
            (identical(other.completedProposals, completedProposals) ||
                other.completedProposals == completedProposals) &&
            (identical(other.totalProposals, totalProposals) ||
                other.totalProposals == totalProposals) &&
            (identical(other.remainingObligations, remainingObligations) ||
                other.remainingObligations == remainingObligations) &&
            (identical(other.sharesConfirmed, sharesConfirmed) ||
                other.sharesConfirmed == sharesConfirmed) &&
            (identical(other.sharesTotal, sharesTotal) ||
                other.sharesTotal == sharesTotal) &&
            (identical(other.quiescence, quiescence) ||
                other.quiescence == quiescence) &&
            const DeepCollectionEquality().equals(other.failures, _failures));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        roundId,
        phase,
        running,
        dispatches,
        completedProposals,
        totalProposals,
        remainingObligations,
        sharesConfirmed,
        sharesTotal,
        quiescence,
        const DeepCollectionEquality().hash(_failures));
  }

  @override
  String toString() {
    return 'VotingDriveStatus(roundId: $roundId, phase: $phase, running: $running, dispatches: $dispatches, completedProposals: $completedProposals, totalProposals: $totalProposals, remainingObligations: $remainingObligations, sharesConfirmed: $sharesConfirmed, sharesTotal: $sharesTotal, quiescence: $quiescence, failures: $failures)';
  }
}

/// @nodoc
abstract mixin class _$VotingDriveStatusCopyWith<$Res>
    implements $VotingDriveStatusCopyWith<$Res> {
  factory _$VotingDriveStatusCopyWith(
          _VotingDriveStatus value, $Res Function(_VotingDriveStatus) _then) =
      __$VotingDriveStatusCopyWithImpl;
  @override
  @useResult
  $Res call(
      {String roundId,
      String phase,
      bool running,
      BigInt dispatches,
      int completedProposals,
      int totalProposals,
      int remainingObligations,
      int sharesConfirmed,
      int sharesTotal,
      String? quiescence,
      List<String> failures});
}

/// @nodoc
class __$VotingDriveStatusCopyWithImpl<$Res>
    implements _$VotingDriveStatusCopyWith<$Res> {
  __$VotingDriveStatusCopyWithImpl(this._self, this._then);

  final _VotingDriveStatus _self;
  final $Res Function(_VotingDriveStatus) _then;

  /// Create a copy of VotingDriveStatus
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? roundId = null,
    Object? phase = null,
    Object? running = null,
    Object? dispatches = null,
    Object? completedProposals = null,
    Object? totalProposals = null,
    Object? remainingObligations = null,
    Object? sharesConfirmed = null,
    Object? sharesTotal = null,
    Object? quiescence = freezed,
    Object? failures = null,
  }) {
    return _then(_VotingDriveStatus(
      roundId: null == roundId
          ? _self.roundId
          : roundId // ignore: cast_nullable_to_non_nullable
              as String,
      phase: null == phase
          ? _self.phase
          : phase // ignore: cast_nullable_to_non_nullable
              as String,
      running: null == running
          ? _self.running
          : running // ignore: cast_nullable_to_non_nullable
              as bool,
      dispatches: null == dispatches
          ? _self.dispatches
          : dispatches // ignore: cast_nullable_to_non_nullable
              as BigInt,
      completedProposals: null == completedProposals
          ? _self.completedProposals
          : completedProposals // ignore: cast_nullable_to_non_nullable
              as int,
      totalProposals: null == totalProposals
          ? _self.totalProposals
          : totalProposals // ignore: cast_nullable_to_non_nullable
              as int,
      remainingObligations: null == remainingObligations
          ? _self.remainingObligations
          : remainingObligations // ignore: cast_nullable_to_non_nullable
              as int,
      sharesConfirmed: null == sharesConfirmed
          ? _self.sharesConfirmed
          : sharesConfirmed // ignore: cast_nullable_to_non_nullable
              as int,
      sharesTotal: null == sharesTotal
          ? _self.sharesTotal
          : sharesTotal // ignore: cast_nullable_to_non_nullable
              as int,
      quiescence: freezed == quiescence
          ? _self.quiescence
          : quiescence // ignore: cast_nullable_to_non_nullable
              as String?,
      failures: null == failures
          ? _self._failures
          : failures // ignore: cast_nullable_to_non_nullable
              as List<String>,
    ));
  }
}

/// @nodoc
mixin _$VotingEligibilityPreview {
  int get noteCount;
  BigInt get eligibleWeightZatoshi;
  bool get isEligible;
  BigInt get privacyTrimDroppedValueZatoshi;
  int get skippedSuffixBundles;
  int get skippedSuffixNotes;
  BigInt get skippedSuffixValueZatoshi;

  /// Create a copy of VotingEligibilityPreview
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $VotingEligibilityPreviewCopyWith<VotingEligibilityPreview> get copyWith =>
      _$VotingEligibilityPreviewCopyWithImpl<VotingEligibilityPreview>(
          this as VotingEligibilityPreview, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as VotingEligibilityPreview;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is VotingEligibilityPreview &&
            (identical(other.noteCount, _this.noteCount) ||
                other.noteCount == _this.noteCount) &&
            (identical(
                    other.eligibleWeightZatoshi, _this.eligibleWeightZatoshi) ||
                other.eligibleWeightZatoshi == _this.eligibleWeightZatoshi) &&
            (identical(other.isEligible, _this.isEligible) ||
                other.isEligible == _this.isEligible) &&
            (identical(other.privacyTrimDroppedValueZatoshi,
                    _this.privacyTrimDroppedValueZatoshi) ||
                other.privacyTrimDroppedValueZatoshi ==
                    _this.privacyTrimDroppedValueZatoshi) &&
            (identical(
                    other.skippedSuffixBundles, _this.skippedSuffixBundles) ||
                other.skippedSuffixBundles == _this.skippedSuffixBundles) &&
            (identical(other.skippedSuffixNotes, _this.skippedSuffixNotes) ||
                other.skippedSuffixNotes == _this.skippedSuffixNotes) &&
            (identical(other.skippedSuffixValueZatoshi,
                    _this.skippedSuffixValueZatoshi) ||
                other.skippedSuffixValueZatoshi ==
                    _this.skippedSuffixValueZatoshi));
  }

  @override
  int get hashCode {
    final _this = this as VotingEligibilityPreview;
    return Object.hash(
        runtimeType,
        _this.noteCount,
        _this.eligibleWeightZatoshi,
        _this.isEligible,
        _this.privacyTrimDroppedValueZatoshi,
        _this.skippedSuffixBundles,
        _this.skippedSuffixNotes,
        _this.skippedSuffixValueZatoshi);
  }

  @override
  String toString() {
    final _this = this as VotingEligibilityPreview;
    return 'VotingEligibilityPreview(noteCount: ${_this.noteCount}, eligibleWeightZatoshi: ${_this.eligibleWeightZatoshi}, isEligible: ${_this.isEligible}, privacyTrimDroppedValueZatoshi: ${_this.privacyTrimDroppedValueZatoshi}, skippedSuffixBundles: ${_this.skippedSuffixBundles}, skippedSuffixNotes: ${_this.skippedSuffixNotes}, skippedSuffixValueZatoshi: ${_this.skippedSuffixValueZatoshi})';
  }
}

/// @nodoc
abstract mixin class $VotingEligibilityPreviewCopyWith<$Res> {
  factory $VotingEligibilityPreviewCopyWith(VotingEligibilityPreview value,
          $Res Function(VotingEligibilityPreview) _then) =
      _$VotingEligibilityPreviewCopyWithImpl;
  @useResult
  $Res call(
      {int noteCount,
      BigInt eligibleWeightZatoshi,
      bool isEligible,
      BigInt privacyTrimDroppedValueZatoshi,
      int skippedSuffixBundles,
      int skippedSuffixNotes,
      BigInt skippedSuffixValueZatoshi});
}

/// @nodoc
class _$VotingEligibilityPreviewCopyWithImpl<$Res>
    implements $VotingEligibilityPreviewCopyWith<$Res> {
  _$VotingEligibilityPreviewCopyWithImpl(this._self, this._then);

  final VotingEligibilityPreview _self;
  final $Res Function(VotingEligibilityPreview) _then;

  /// Create a copy of VotingEligibilityPreview
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? noteCount = null,
    Object? eligibleWeightZatoshi = null,
    Object? isEligible = null,
    Object? privacyTrimDroppedValueZatoshi = null,
    Object? skippedSuffixBundles = null,
    Object? skippedSuffixNotes = null,
    Object? skippedSuffixValueZatoshi = null,
  }) {
    return _then(VotingEligibilityPreview(
      noteCount: null == noteCount
          ? _self.noteCount
          : noteCount // ignore: cast_nullable_to_non_nullable
              as int,
      eligibleWeightZatoshi: null == eligibleWeightZatoshi
          ? _self.eligibleWeightZatoshi
          : eligibleWeightZatoshi // ignore: cast_nullable_to_non_nullable
              as BigInt,
      isEligible: null == isEligible
          ? _self.isEligible
          : isEligible // ignore: cast_nullable_to_non_nullable
              as bool,
      privacyTrimDroppedValueZatoshi: null == privacyTrimDroppedValueZatoshi
          ? _self.privacyTrimDroppedValueZatoshi
          : privacyTrimDroppedValueZatoshi // ignore: cast_nullable_to_non_nullable
              as BigInt,
      skippedSuffixBundles: null == skippedSuffixBundles
          ? _self.skippedSuffixBundles
          : skippedSuffixBundles // ignore: cast_nullable_to_non_nullable
              as int,
      skippedSuffixNotes: null == skippedSuffixNotes
          ? _self.skippedSuffixNotes
          : skippedSuffixNotes // ignore: cast_nullable_to_non_nullable
              as int,
      skippedSuffixValueZatoshi: null == skippedSuffixValueZatoshi
          ? _self.skippedSuffixValueZatoshi
          : skippedSuffixValueZatoshi // ignore: cast_nullable_to_non_nullable
              as BigInt,
    ));
  }
}

/// Adds pattern-matching-related methods to [VotingEligibilityPreview].
extension VotingEligibilityPreviewPatterns on VotingEligibilityPreview {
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
    TResult Function(_VotingEligibilityPreview value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingEligibilityPreview() when $default != null:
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
    TResult Function(_VotingEligibilityPreview value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingEligibilityPreview():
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
    TResult? Function(_VotingEligibilityPreview value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingEligibilityPreview() when $default != null:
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
            int noteCount,
            BigInt eligibleWeightZatoshi,
            bool isEligible,
            BigInt privacyTrimDroppedValueZatoshi,
            int skippedSuffixBundles,
            int skippedSuffixNotes,
            BigInt skippedSuffixValueZatoshi)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingEligibilityPreview() when $default != null:
        return $default(
            _that.noteCount,
            _that.eligibleWeightZatoshi,
            _that.isEligible,
            _that.privacyTrimDroppedValueZatoshi,
            _that.skippedSuffixBundles,
            _that.skippedSuffixNotes,
            _that.skippedSuffixValueZatoshi);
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
            int noteCount,
            BigInt eligibleWeightZatoshi,
            bool isEligible,
            BigInt privacyTrimDroppedValueZatoshi,
            int skippedSuffixBundles,
            int skippedSuffixNotes,
            BigInt skippedSuffixValueZatoshi)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingEligibilityPreview():
        return $default(
            _that.noteCount,
            _that.eligibleWeightZatoshi,
            _that.isEligible,
            _that.privacyTrimDroppedValueZatoshi,
            _that.skippedSuffixBundles,
            _that.skippedSuffixNotes,
            _that.skippedSuffixValueZatoshi);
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
            int noteCount,
            BigInt eligibleWeightZatoshi,
            bool isEligible,
            BigInt privacyTrimDroppedValueZatoshi,
            int skippedSuffixBundles,
            int skippedSuffixNotes,
            BigInt skippedSuffixValueZatoshi)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingEligibilityPreview() when $default != null:
        return $default(
            _that.noteCount,
            _that.eligibleWeightZatoshi,
            _that.isEligible,
            _that.privacyTrimDroppedValueZatoshi,
            _that.skippedSuffixBundles,
            _that.skippedSuffixNotes,
            _that.skippedSuffixValueZatoshi);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _VotingEligibilityPreview implements VotingEligibilityPreview {
  const _VotingEligibilityPreview(
      {required this.noteCount,
      required this.eligibleWeightZatoshi,
      required this.isEligible,
      required this.privacyTrimDroppedValueZatoshi,
      required this.skippedSuffixBundles,
      required this.skippedSuffixNotes,
      required this.skippedSuffixValueZatoshi});

  @override
  final int noteCount;
  @override
  final BigInt eligibleWeightZatoshi;
  @override
  final bool isEligible;
  @override
  final BigInt privacyTrimDroppedValueZatoshi;
  @override
  final int skippedSuffixBundles;
  @override
  final int skippedSuffixNotes;
  @override
  final BigInt skippedSuffixValueZatoshi;

  /// Create a copy of VotingEligibilityPreview
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$VotingEligibilityPreviewCopyWith<_VotingEligibilityPreview> get copyWith =>
      __$VotingEligibilityPreviewCopyWithImpl<_VotingEligibilityPreview>(
          this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _VotingEligibilityPreview &&
            (identical(other.noteCount, noteCount) ||
                other.noteCount == noteCount) &&
            (identical(other.eligibleWeightZatoshi, eligibleWeightZatoshi) ||
                other.eligibleWeightZatoshi == eligibleWeightZatoshi) &&
            (identical(other.isEligible, isEligible) ||
                other.isEligible == isEligible) &&
            (identical(other.privacyTrimDroppedValueZatoshi,
                    privacyTrimDroppedValueZatoshi) ||
                other.privacyTrimDroppedValueZatoshi ==
                    privacyTrimDroppedValueZatoshi) &&
            (identical(other.skippedSuffixBundles, skippedSuffixBundles) ||
                other.skippedSuffixBundles == skippedSuffixBundles) &&
            (identical(other.skippedSuffixNotes, skippedSuffixNotes) ||
                other.skippedSuffixNotes == skippedSuffixNotes) &&
            (identical(other.skippedSuffixValueZatoshi,
                    skippedSuffixValueZatoshi) ||
                other.skippedSuffixValueZatoshi == skippedSuffixValueZatoshi));
  }

  @override
  int get hashCode {
    return Object.hash(
        runtimeType,
        noteCount,
        eligibleWeightZatoshi,
        isEligible,
        privacyTrimDroppedValueZatoshi,
        skippedSuffixBundles,
        skippedSuffixNotes,
        skippedSuffixValueZatoshi);
  }

  @override
  String toString() {
    return 'VotingEligibilityPreview(noteCount: $noteCount, eligibleWeightZatoshi: $eligibleWeightZatoshi, isEligible: $isEligible, privacyTrimDroppedValueZatoshi: $privacyTrimDroppedValueZatoshi, skippedSuffixBundles: $skippedSuffixBundles, skippedSuffixNotes: $skippedSuffixNotes, skippedSuffixValueZatoshi: $skippedSuffixValueZatoshi)';
  }
}

/// @nodoc
abstract mixin class _$VotingEligibilityPreviewCopyWith<$Res>
    implements $VotingEligibilityPreviewCopyWith<$Res> {
  factory _$VotingEligibilityPreviewCopyWith(_VotingEligibilityPreview value,
          $Res Function(_VotingEligibilityPreview) _then) =
      __$VotingEligibilityPreviewCopyWithImpl;
  @override
  @useResult
  $Res call(
      {int noteCount,
      BigInt eligibleWeightZatoshi,
      bool isEligible,
      BigInt privacyTrimDroppedValueZatoshi,
      int skippedSuffixBundles,
      int skippedSuffixNotes,
      BigInt skippedSuffixValueZatoshi});
}

/// @nodoc
class __$VotingEligibilityPreviewCopyWithImpl<$Res>
    implements _$VotingEligibilityPreviewCopyWith<$Res> {
  __$VotingEligibilityPreviewCopyWithImpl(this._self, this._then);

  final _VotingEligibilityPreview _self;
  final $Res Function(_VotingEligibilityPreview) _then;

  /// Create a copy of VotingEligibilityPreview
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? noteCount = null,
    Object? eligibleWeightZatoshi = null,
    Object? isEligible = null,
    Object? privacyTrimDroppedValueZatoshi = null,
    Object? skippedSuffixBundles = null,
    Object? skippedSuffixNotes = null,
    Object? skippedSuffixValueZatoshi = null,
  }) {
    return _then(_VotingEligibilityPreview(
      noteCount: null == noteCount
          ? _self.noteCount
          : noteCount // ignore: cast_nullable_to_non_nullable
              as int,
      eligibleWeightZatoshi: null == eligibleWeightZatoshi
          ? _self.eligibleWeightZatoshi
          : eligibleWeightZatoshi // ignore: cast_nullable_to_non_nullable
              as BigInt,
      isEligible: null == isEligible
          ? _self.isEligible
          : isEligible // ignore: cast_nullable_to_non_nullable
              as bool,
      privacyTrimDroppedValueZatoshi: null == privacyTrimDroppedValueZatoshi
          ? _self.privacyTrimDroppedValueZatoshi
          : privacyTrimDroppedValueZatoshi // ignore: cast_nullable_to_non_nullable
              as BigInt,
      skippedSuffixBundles: null == skippedSuffixBundles
          ? _self.skippedSuffixBundles
          : skippedSuffixBundles // ignore: cast_nullable_to_non_nullable
              as int,
      skippedSuffixNotes: null == skippedSuffixNotes
          ? _self.skippedSuffixNotes
          : skippedSuffixNotes // ignore: cast_nullable_to_non_nullable
              as int,
      skippedSuffixValueZatoshi: null == skippedSuffixValueZatoshi
          ? _self.skippedSuffixValueZatoshi
          : skippedSuffixValueZatoshi // ignore: cast_nullable_to_non_nullable
              as BigInt,
    ));
  }
}

/// @nodoc
mixin _$VotingRoundStanding {
  bool get submissionStarted;
  bool get votesCast;
  int get sharesConfirmed;
  int get sharesTotal;
  bool get workPending;

  /// Create a copy of VotingRoundStanding
  /// with the given fields replaced by the non-null parameter values.
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  $VotingRoundStandingCopyWith<VotingRoundStanding> get copyWith =>
      _$VotingRoundStandingCopyWithImpl<VotingRoundStanding>(
          this as VotingRoundStanding, _$identity);

  @override
  bool operator ==(Object other) {
    final _this = this as VotingRoundStanding;
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is VotingRoundStanding &&
            (identical(other.submissionStarted, _this.submissionStarted) ||
                other.submissionStarted == _this.submissionStarted) &&
            (identical(other.votesCast, _this.votesCast) ||
                other.votesCast == _this.votesCast) &&
            (identical(other.sharesConfirmed, _this.sharesConfirmed) ||
                other.sharesConfirmed == _this.sharesConfirmed) &&
            (identical(other.sharesTotal, _this.sharesTotal) ||
                other.sharesTotal == _this.sharesTotal) &&
            (identical(other.workPending, _this.workPending) ||
                other.workPending == _this.workPending));
  }

  @override
  int get hashCode {
    final _this = this as VotingRoundStanding;
    return Object.hash(runtimeType, _this.submissionStarted, _this.votesCast,
        _this.sharesConfirmed, _this.sharesTotal, _this.workPending);
  }

  @override
  String toString() {
    final _this = this as VotingRoundStanding;
    return 'VotingRoundStanding(submissionStarted: ${_this.submissionStarted}, votesCast: ${_this.votesCast}, sharesConfirmed: ${_this.sharesConfirmed}, sharesTotal: ${_this.sharesTotal}, workPending: ${_this.workPending})';
  }
}

/// @nodoc
abstract mixin class $VotingRoundStandingCopyWith<$Res> {
  factory $VotingRoundStandingCopyWith(
          VotingRoundStanding value, $Res Function(VotingRoundStanding) _then) =
      _$VotingRoundStandingCopyWithImpl;
  @useResult
  $Res call(
      {bool submissionStarted,
      bool votesCast,
      int sharesConfirmed,
      int sharesTotal,
      bool workPending});
}

/// @nodoc
class _$VotingRoundStandingCopyWithImpl<$Res>
    implements $VotingRoundStandingCopyWith<$Res> {
  _$VotingRoundStandingCopyWithImpl(this._self, this._then);

  final VotingRoundStanding _self;
  final $Res Function(VotingRoundStanding) _then;

  /// Create a copy of VotingRoundStanding
  /// with the given fields replaced by the non-null parameter values.
  @pragma('vm:prefer-inline')
  @override
  $Res call({
    Object? submissionStarted = null,
    Object? votesCast = null,
    Object? sharesConfirmed = null,
    Object? sharesTotal = null,
    Object? workPending = null,
  }) {
    return _then(VotingRoundStanding(
      submissionStarted: null == submissionStarted
          ? _self.submissionStarted
          : submissionStarted // ignore: cast_nullable_to_non_nullable
              as bool,
      votesCast: null == votesCast
          ? _self.votesCast
          : votesCast // ignore: cast_nullable_to_non_nullable
              as bool,
      sharesConfirmed: null == sharesConfirmed
          ? _self.sharesConfirmed
          : sharesConfirmed // ignore: cast_nullable_to_non_nullable
              as int,
      sharesTotal: null == sharesTotal
          ? _self.sharesTotal
          : sharesTotal // ignore: cast_nullable_to_non_nullable
              as int,
      workPending: null == workPending
          ? _self.workPending
          : workPending // ignore: cast_nullable_to_non_nullable
              as bool,
    ));
  }
}

/// Adds pattern-matching-related methods to [VotingRoundStanding].
extension VotingRoundStandingPatterns on VotingRoundStanding {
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
    TResult Function(_VotingRoundStanding value)? $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingRoundStanding() when $default != null:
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
    TResult Function(_VotingRoundStanding value) $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingRoundStanding():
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
    TResult? Function(_VotingRoundStanding value)? $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingRoundStanding() when $default != null:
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
    TResult Function(bool submissionStarted, bool votesCast,
            int sharesConfirmed, int sharesTotal, bool workPending)?
        $default, {
    required TResult orElse(),
  }) {
    final _that = this;
    switch (_that) {
      case _VotingRoundStanding() when $default != null:
        return $default(_that.submissionStarted, _that.votesCast,
            _that.sharesConfirmed, _that.sharesTotal, _that.workPending);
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
    TResult Function(bool submissionStarted, bool votesCast,
            int sharesConfirmed, int sharesTotal, bool workPending)
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingRoundStanding():
        return $default(_that.submissionStarted, _that.votesCast,
            _that.sharesConfirmed, _that.sharesTotal, _that.workPending);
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
    TResult? Function(bool submissionStarted, bool votesCast,
            int sharesConfirmed, int sharesTotal, bool workPending)?
        $default,
  ) {
    final _that = this;
    switch (_that) {
      case _VotingRoundStanding() when $default != null:
        return $default(_that.submissionStarted, _that.votesCast,
            _that.sharesConfirmed, _that.sharesTotal, _that.workPending);
      case _:
        return null;
    }
  }
}

/// @nodoc

class _VotingRoundStanding implements VotingRoundStanding {
  const _VotingRoundStanding(
      {required this.submissionStarted,
      required this.votesCast,
      required this.sharesConfirmed,
      required this.sharesTotal,
      required this.workPending});

  @override
  final bool submissionStarted;
  @override
  final bool votesCast;
  @override
  final int sharesConfirmed;
  @override
  final int sharesTotal;
  @override
  final bool workPending;

  /// Create a copy of VotingRoundStanding
  /// with the given fields replaced by the non-null parameter values.
  @override
  @JsonKey(includeFromJson: false, includeToJson: false)
  @pragma('vm:prefer-inline')
  _$VotingRoundStandingCopyWith<_VotingRoundStanding> get copyWith =>
      __$VotingRoundStandingCopyWithImpl<_VotingRoundStanding>(
          this, _$identity);

  @override
  bool operator ==(Object other) {
    return identical(this, other) ||
        (other.runtimeType == runtimeType &&
            other is _VotingRoundStanding &&
            (identical(other.submissionStarted, submissionStarted) ||
                other.submissionStarted == submissionStarted) &&
            (identical(other.votesCast, votesCast) ||
                other.votesCast == votesCast) &&
            (identical(other.sharesConfirmed, sharesConfirmed) ||
                other.sharesConfirmed == sharesConfirmed) &&
            (identical(other.sharesTotal, sharesTotal) ||
                other.sharesTotal == sharesTotal) &&
            (identical(other.workPending, workPending) ||
                other.workPending == workPending));
  }

  @override
  int get hashCode {
    return Object.hash(runtimeType, submissionStarted, votesCast,
        sharesConfirmed, sharesTotal, workPending);
  }

  @override
  String toString() {
    return 'VotingRoundStanding(submissionStarted: $submissionStarted, votesCast: $votesCast, sharesConfirmed: $sharesConfirmed, sharesTotal: $sharesTotal, workPending: $workPending)';
  }
}

/// @nodoc
abstract mixin class _$VotingRoundStandingCopyWith<$Res>
    implements $VotingRoundStandingCopyWith<$Res> {
  factory _$VotingRoundStandingCopyWith(_VotingRoundStanding value,
          $Res Function(_VotingRoundStanding) _then) =
      __$VotingRoundStandingCopyWithImpl;
  @override
  @useResult
  $Res call(
      {bool submissionStarted,
      bool votesCast,
      int sharesConfirmed,
      int sharesTotal,
      bool workPending});
}

/// @nodoc
class __$VotingRoundStandingCopyWithImpl<$Res>
    implements _$VotingRoundStandingCopyWith<$Res> {
  __$VotingRoundStandingCopyWithImpl(this._self, this._then);

  final _VotingRoundStanding _self;
  final $Res Function(_VotingRoundStanding) _then;

  /// Create a copy of VotingRoundStanding
  /// with the given fields replaced by the non-null parameter values.
  @override
  @pragma('vm:prefer-inline')
  $Res call({
    Object? submissionStarted = null,
    Object? votesCast = null,
    Object? sharesConfirmed = null,
    Object? sharesTotal = null,
    Object? workPending = null,
  }) {
    return _then(_VotingRoundStanding(
      submissionStarted: null == submissionStarted
          ? _self.submissionStarted
          : submissionStarted // ignore: cast_nullable_to_non_nullable
              as bool,
      votesCast: null == votesCast
          ? _self.votesCast
          : votesCast // ignore: cast_nullable_to_non_nullable
              as bool,
      sharesConfirmed: null == sharesConfirmed
          ? _self.sharesConfirmed
          : sharesConfirmed // ignore: cast_nullable_to_non_nullable
              as int,
      sharesTotal: null == sharesTotal
          ? _self.sharesTotal
          : sharesTotal // ignore: cast_nullable_to_non_nullable
              as int,
      workPending: null == workPending
          ? _self.workPending
          : workPending // ignore: cast_nullable_to_non_nullable
              as bool,
    ));
  }
}

// dart format on
