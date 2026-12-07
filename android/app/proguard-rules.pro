# rustls-platform-verifier calls these classes from Rust over JNI, which R8
# cannot see.
-keep, includedescriptorclasses class org.rustls.platformverifier.** { *; }
