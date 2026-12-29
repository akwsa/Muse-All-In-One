package app.museallinone.android

import android.app.Activity
import android.os.Bundle
import android.widget.TextView
import app.museallinone.android.ui.AppUi

/** Tampilan dengan data contoh. Cara membukanya ada di scripts/android-ui.sh. */
class SampleActivity : Activity() {
    private lateinit var ui: AppUi

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val core = SampleCore()
        ui = AppUi(this, core)
        core.ui = ui
        setContentView(ui.root)
        ui.pageHost.addView(TextView(this).apply { text = "Halaman Muse di sini"; setPadding(48, 48, 48, 48) })
        ui.render(core.state)
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(0) { if (!ui.onBack()) finish() }
        }
    }

    @Deprecated("Android 12 ke bawah")
    override fun onBackPressed() {
        if (!ui.onBack()) finish()
    }
}
