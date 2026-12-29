package app.museallinone.android

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import app.museallinone.android.core.Engine
import app.museallinone.android.ui.AppUi

class MainActivity : Activity() {
    private lateinit var engine: Engine

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Halaman uji hanya untuk paket debug; paket rilis selalu membuka muse.ai.
        engine = Engine(this, if (BuildConfig.DEBUG) intent.getStringExtra("testHome") else null)
        val ui = AppUi(this, engine)
        engine.ui = ui
        setContentView(ui.root)
        engine.start()
    }

    override fun onResume() {
        super.onResume()
        engine.resume()
    }

    override fun onPause() {
        engine.pause()
        super.onPause()
    }

    override fun onDestroy() {
        engine.stop()
        super.onDestroy()
    }

    @Deprecated("Cukup untuk semua versi Android selama targetSdk 35")
    override fun onActivityResult(request: Int, code: Int, data: Intent?) = engine.result(request, code, data)

    @Deprecated("Cukup untuk semua versi Android selama targetSdk 35")
    override fun onBackPressed() {
        // Ke belakang saja, bukan ditutup: halaman yang terbuka tidak perlu dimuat ulang.
        if (!engine.ui.onBack() && !engine.back()) moveTaskToBack(true)
    }
}
