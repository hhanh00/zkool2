package cc.methyl.zkool

import android.content.Context
import android.os.Build
import android.os.Bundle
import io.flutter.embedding.android.FlutterFragmentActivity

class MainActivity: FlutterFragmentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        // Before Flutter starts, so no Dart code can open a connection
        // first. The same library Dart loads later; loading it here binds
        // its JNI functions to this class.
        System.loadLibrary("rlz")
        initPlatformVerifier(applicationContext)
        super.onCreate(savedInstanceState)
        // Recents would otherwise show the last screen, balance included,
        // to anyone who sees the phone (#1718). Unlike FLAG_SECURE, this
        // keeps screenshots working. Older versions have no equivalent.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            setRecentsScreenshotEnabled(false)
        }
    }

    // rust/src/android.rs
    private external fun initPlatformVerifier(context: Context)
}
