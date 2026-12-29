package app.museallinone.android.core

import android.annotation.SuppressLint
import android.app.Activity
import android.net.Uri
import android.net.http.SslError
import android.os.Message
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.webkit.CookieManager
import android.webkit.PermissionRequest
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.ScriptHandler
import androidx.webkit.WebViewCompat

/** Yang perlu diketahui dan dijawab mesin tentang halaman yang sedang terbuka. */
interface PageHost {
    val activity: Activity

    /** Tempat memasang halaman. */
    val frame: FrameLayout

    fun status(status: PageStatus)

    fun address(url: String)

    /** Halaman baru mulai dimuat: kartu yang tadi terlihat sudah tidak ada. */
    fun started()

    /** Pesan dari skrip halaman Muse. [origin] dipastikan oleh Android. */
    fun message(origin: String, text: String, reply: JavaScriptReplyProxy)

    /** true = boleh dibuka di dalam aplikasi. */
    fun mayOpen(url: String, popup: Boolean, tapped: Boolean): Boolean

    fun download(view: WebView, url: String, disposition: String?, mime: String?)

    fun pickFiles(params: WebChromeClient.FileChooserParams, done: ValueCallback<Array<Uri>>)

    fun popup(host: String?)

    fun say(text: String)
}

/**
 * Halaman Muse milik satu akun, dengan login di profilnya sendiri, dan paling
 * banyak satu jendela kecil yang dibuka halaman itu (menyambungkan layanan).
 */
@SuppressLint("SetJavaScriptEnabled", "RequiresFeature")
class Page(
    private val host: PageHost,
    private val profile: String,
    private val origins: Set<String>,
    script: String,
    private val popupScript: String,
) {
    private val view = newView()
    private var popup: WebView? = null
    private var scripts: ScriptHandler
    private var failed = false

    val userAgent: String get() = view.settings.userAgentString
    val address: String get() = view.url ?: ""
    val cookies: CookieManager get() = WebViewCompat.getProfile(view).cookieManager

    fun isMain(other: WebView) = other === view

    init {
        WebViewCompat.addWebMessageListener(view, "museAio", origins) { _, message, origin, mainFrame, reply ->
            val text = message.data
            if (mainFrame && text != null) host.message(origin.toString(), text, reply)
        }
        scripts = WebViewCompat.addDocumentStartJavaScript(view, script, origins)
        view.settings.setSupportMultipleWindows(true)
        view.webViewClient = MainClient()
        view.webChromeClient = MainChrome()
        host.frame.addView(view, 0, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
    }

    private fun newView(): WebView {
        val view = WebView(host.activity)
        // Harus sebelum apa pun: setelah halaman dibuka profil tidak bisa diganti.
        WebViewCompat.setProfile(view, profile)
        view.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            builtInZoomControls = true
            displayZoomControls = false
        }
        view.setDownloadListener { url, _, disposition, mime, _ -> host.download(view, url, disposition, mime) }
        return view
    }

    fun load(url: String) {
        closePopup()
        view.loadUrl(url)
    }

    fun reload() {
        closePopup()
        view.reload()
    }

    fun run(script: String, answer: ValueCallback<String>? = null) = view.evaluateJavascript(script, answer)

    /** Dipakai halaman berikutnya; halaman yang sekarang diberi tahu lewat [run]. */
    fun replaceScript(script: String) {
        scripts.remove()
        scripts = WebViewCompat.addDocumentStartJavaScript(view, script, origins)
    }

    fun back(): Boolean {
        val small = popup
        when {
            small != null -> if (small.canGoBack()) small.goBack() else closePopup()
            view.canGoBack() -> view.goBack()
            else -> return false
        }
        return true
    }

    fun pause() {
        popup?.onPause()
        view.onPause()
        cookies.flush()
    }

    fun resume() {
        view.onResume()
        popup?.onResume()
    }

    fun close(alive: Boolean = true) {
        closePopup()
        if (alive) cookies.flush()
        remove(view)
    }

    fun closePopup() {
        val small = popup ?: return
        popup = null
        remove(small)
        host.popup(null)
    }

    private fun remove(view: WebView) {
        host.frame.removeView(view)
        view.destroy()
    }

    private inner class MainClient : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) =
            refuses(request, popup = false)

        override fun onPageStarted(view: WebView, url: String, favicon: android.graphics.Bitmap?) {
            failed = false
            host.started()
            host.status(PageStatus.LOADING)
        }

        override fun onPageCommitVisible(view: WebView, url: String) = ready()

        override fun onPageFinished(view: WebView, url: String) = ready()

        private fun ready() {
            if (!failed) host.status(PageStatus.READY)
        }

        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (request.isForMainFrame) fail()
        }

        override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
            handler.cancel()
            if (view.url == null || error.url == view.url) fail()
        }

        private fun fail() {
            failed = true
            host.status(PageStatus.FAILED)
        }

        override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) = host.address(url)

        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            host.status(PageStatus.CRASHED)
            return true
        }
    }

    /** Bingkai di dalam halaman mengikuti aturan peramban; hanya halamannya sendiri yang diperiksa. */
    private fun refuses(request: WebResourceRequest, popup: Boolean): Boolean {
        val url = request.url.toString()
        if (!request.isForMainFrame) return request.url.scheme !in setOf("https", "about", "blob", "data")
        return !host.mayOpen(url, popup, request.hasGesture())
    }

    private open inner class Chrome : WebChromeClient() {
        override fun onShowFileChooser(
            view: WebView,
            done: ValueCallback<Array<Uri>>,
            params: FileChooserParams,
        ): Boolean {
            host.pickFiles(params, done)
            return true
        }

        override fun onPermissionRequest(request: PermissionRequest) {
            request.deny()
            host.say("Mikrofon dan kamera belum bisa dipakai di aplikasi ini.")
        }
    }

    private inner class MainChrome : Chrome() {
        override fun onCreateWindow(view: WebView, isDialog: Boolean, tapped: Boolean, result: Message): Boolean {
            if (!tapped) return false
            closePopup()
            val small = newView()
            WebViewCompat.addDocumentStartJavaScript(small, popupScript, origins)
            small.settings.setSupportMultipleWindows(false)
            small.webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) =
                    refuses(request, popup = true)

                override fun onPageStarted(view: WebView, url: String, favicon: android.graphics.Bitmap?) =
                    host.popup(Uri.parse(url).host ?: "")

                override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                    closePopup()
                    return true
                }
            }
            small.webChromeClient = object : Chrome() {
                override fun onCloseWindow(window: WebView) = closePopup()
            }
            popup = small
            host.frame.addView(small, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            host.popup("")
            (result.obj as WebView.WebViewTransport).webView = small
            result.sendToTarget()
            return true
        }
    }
}
