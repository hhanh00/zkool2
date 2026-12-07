//! Start-up hooks that `MainActivity` calls over JNI.

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::JObject;
use jni::EnvUnowned;

/// Hands rustls-platform-verifier the JVM and the application context.
/// The Nym client's HTTPS calls (reqwest 0.13) check certificates with the
/// platform verifier, which panics on Android until this has run, so the
/// Nym transport and `nym://` servers could not start. A failure is thrown
/// back to Kotlin as a `RuntimeException`.
#[no_mangle]
pub extern "system" fn Java_cc_methyl_zkool_MainActivity_initPlatformVerifier<'caller>(
    mut unowned_env: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    context: JObject<'caller>,
) {
    unowned_env
        .with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .resolve::<ThrowRuntimeExAndDefault>()
}
