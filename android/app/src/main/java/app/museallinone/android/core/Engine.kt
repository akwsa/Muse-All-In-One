package app.museallinone.android.core

import android.annotation.SuppressLint
import android.app.Activity
import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.webkit.MimeTypeMap
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import app.museallinone.android.BuildConfig
import java.util.concurrent.Executors
import org.json.JSONArray
import org.json.JSONObject

/**
 * Menjalankan aplikasi: aturan dan data ada di Rust ([Native]), halaman di
 * [Page], tampilan di [Ui]. Hanya satu akun yang berjalan.
 */
@SuppressLint("RequiresFeature")
class Engine(override val activity: Activity, private val testHome: String?) : Core, PageHost {
    lateinit var ui: Ui
    override val frame: FrameLayout get() = ui.pageHost as FrameLayout

    private val main = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor()
    private val downloads = Downloads(activity) { say(it) }

    private var page: Page? = null
    private var liveId: String? = null
    private var home = ""
    private var visible = false
    private var gone = false
    private var startError: String? = null
    private val waiting = HashMap<String, (String?) -> Unit>()

    private var pickedText: String? = null
    private var picked: ((Boolean) -> Unit)? = null
    private var upload: ValueCallback<Array<Uri>>? = null

    override var state = AppState(emptyList(), null, PageStatus.NONE, emptyList(), false, BuildConfig.VERSION_NAME)
        private set

    private val origins: Set<String>
        get() = setOfNotNull("https://muse.ai", "https://*.muse.ai", testHome?.let { originOf(it) })

    // ---------- hidup aplikasi ----------

    fun start() {
        Downloads.cleanUp(activity)
        if (!NEEDED.all { WebViewFeature.isFeatureSupported(it) }) {
            state = state.copy(webViewTooOld = true)
            ui.render(state)
            return
        }
        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        val answer = Native.ask("start", "dir" to activity.filesDir.path, "testHome" to testHome)
        startError = answer.textOrNull("error")
        startError?.let {
            ui.render(state)
            say(it)
            return
        }
        removeOldProfiles()
        refresh()
        state.activeId?.let { show(it) }
    }

    fun resume() {
        visible = true
        page?.resume()
        if (page != null) tell("seen")
    }

    fun pause() {
        visible = false
        page?.pause()
    }

    fun stop() {
        gone = true
        closePage()
        worker.shutdown()
        main.removeCallbacksAndMessages(null)
    }

    /** true = halaman Muse mundur satu langkah. */
    fun back(): Boolean = page?.back() ?: false

    /** Login akun yang sudah dihapus. Tidak bisa saat dipakai, jadi sisanya dibersihkan di awal. */
    private fun removeOldProfiles() {
        val known = Native.ask("profiles").optJSONArray("ok")?.strings() ?: return
        val store = ProfileStore.getInstance()
        for (name in store.allProfileNames) {
            if (name.startsWith("akun-") && name !in known) runCatching { store.deleteProfile(name) }
        }
    }

    // ---------- menghubungi Rust ----------

    /** Menjalankan akibatnya juga. Hasil: jawabannya, atau pesan salah lewat [failed]. */
    private fun tell(method: String, vararg args: Pair<String, Any?>, failed: (String) -> Unit = {}): JSONObject? {
        val answer = Native.ask(method, *args)
        answer.textOrNull("script")?.let { page?.replaceScript(it) }
        answer.optJSONArray("eval")?.strings()?.forEach { page?.run(it) }
        if (answer.optBoolean("changed")) refresh()
        answer.optJSONObject("allowed")?.let {
            waiting.remove(it.getString("fingerprint"))?.invoke(if (it.getBoolean("clicked")) null else MISSED)
        }
        val error = answer.textOrNull("error") ?: return answer
        failed(startError ?: error)
        return null
    }

    private fun simple(done: (String?) -> Unit, method: String, vararg args: Pair<String, Any?>) {
        if (tell(method, *args) { done(it) } != null) done(null)
    }

    private fun refresh(status: PageStatus = state.page) {
        val data = Native.ask("state").optJSONObject("ok") ?: return
        val accounts = data.getJSONArray("accounts").objects().map(::account)
        state = state.copy(
            accounts = accounts,
            activeId = data.textOrNull("activeId"),
            page = if (accounts.isEmpty()) PageStatus.NONE else status,
            pending = data.getJSONArray("pending").objects().map(::card),
        )
        ui.render(state)
    }

    // ---------- akun ----------

    private fun show(id: String) {
        if (id == liveId && page != null) return
        closePage()
        val answer = tell("open", "id" to id) { say(it) }?.getJSONObject("ok") ?: return
        liveId = id
        home = answer.getString("home")
        val opened = Page(this, answer.getString("profile"), origins, answer.getString("script"), answer.getString("popupScript"))
        page = opened
        if (!visible) opened.pause()
        refresh(PageStatus.LOADING)
        opened.load(answer.getString("url"))
    }

    private fun closePage(alive: Boolean = true) {
        val old = page ?: return
        page = null
        liveId = null
        old.close(alive)
        downloads.forgetPage()
        Native.ask("left")
        waiting.values.toList().also { waiting.clear() }.forEach { it(MISSED) }
    }

    override fun addAccount(name: String, done: (String?) -> Unit) {
        val id = tell("add", "name" to name) { done(it) }?.getString("ok") ?: return
        show(id)
        done(null)
    }

    override fun openAccount(id: String) = show(id)

    override fun renameAccount(id: String, name: String, done: (String?) -> Unit) =
        simple(done, "rename", "id" to id, "name" to name)

    override fun setEmail(id: String, email: String?, done: (String?) -> Unit) =
        simple(done, "email", "id" to id, "email" to email)

    override fun deleteAccount(id: String, done: (String?) -> Unit) {
        if (id == liveId) closePage()
        val answer = tell("delete", "id" to id) { done(it) }?.getJSONObject("ok")
        if (answer != null) {
            // Profil yang tadi terpakai baru bisa dihapus saat aplikasi dibuka lagi; isinya hilang sekarang.
            val store = ProfileStore.getInstance()
            store.getProfile(answer.getString("profile"))?.let {
                it.cookieManager.removeAllCookies(null)
                it.cookieManager.flush()
                it.webStorage.deleteAllData()
            }
            runCatching { store.deleteProfile(answer.getString("profile")) }
            done(null)
        }
        if (page == null) state.activeId?.let { show(it) }
    }

    override fun reload() {
        val open = page
        when {
            open == null -> state.activeId?.let { show(it) }
            open.address.isEmpty() -> open.load(home)
            else -> {
                refresh(PageStatus.LOADING)
                open.reload()
            }
        }
    }

    override fun goHome() {
        if (page == null) state.activeId?.let { show(it) }
        page?.load(home)
    }

    // ---------- izin otomatis ----------

    override fun setAutoApprove(id: String, enabled: Boolean, acknowledged: Boolean, done: (String?) -> Unit) =
        simple(done, "autoApprove", "id" to id, "enabled" to enabled, "acknowledged" to acknowledged)

    override fun allowCard(fingerprint: String, text: String, done: (String?) -> Unit) {
        waiting.remove(fingerprint)?.invoke(MISSED)
        waiting[fingerprint] = done
        val ok = tell("allow", "fingerprint" to fingerprint, "text" to text) { waiting.remove(fingerprint)?.invoke(it) }
        if (ok == null) return
        main.postDelayed({
            if (waiting[fingerprint] === done) {
                waiting.remove(fingerprint)
                done("Halaman Muse belum menjawab. Periksa kartunya di halaman itu.")
            }
        }, 8_000)
    }

    override fun forgetAllowed(accountId: String, cardId: String) {
        tell("forgetAllowed", "id" to accountId, "fingerprint" to cardId) { say(it) }
    }

    override fun clearLog(accountId: String) {
        tell("clearLog", "id" to accountId) { say(it) }
    }

    // ---------- backup dari laptop ----------

    override fun pickAccountsFile(done: (Boolean) -> Unit) {
        picked = done
        // Akhiran berkasnya buatan sendiri, jadi Android tidak mengenal jenisnya.
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        if (!launch(intent, PICK_ACCOUNTS)) {
            picked = null
            done(false)
        }
    }

    private fun accountsFilePicked(uri: Uri?) {
        val done = picked ?: return
        picked = null
        if (uri == null) return done(false)
        background({
            activity.contentResolver.openInputStream(uri)!!.use { input ->
                val out = java.io.ByteArrayOutputStream()
                val piece = ByteArray(64 * 1024)
                while (out.size() <= MAX_FILE) {
                    val size = input.read(piece)
                    if (size < 0) break
                    out.write(piece, 0, size)
                }
                if (out.size() > MAX_FILE) null else out.toString("UTF-8")
            }
        }) { text ->
            pickedText = text
            if (text == null) say("Berkas itu tidak bisa dibaca, atau bukan backup profil.")
            done(text != null)
        }
    }

    override fun readAccountsFile(password: String, done: (AccountsFile?, String?) -> Unit) {
        val text = pickedText ?: return done(null, "Pilih berkasnya lagi.")
        background({ Native.ask("readFile", "text" to text, "password" to password) }) { answer ->
            val file = answer?.optJSONObject("ok")
            if (file == null) {
                done(null, startError ?: answer?.textOrNull("error") ?: "Berkas itu tidak bisa dibuka.")
            } else {
                done(accountsFile(file), null)
            }
        }
    }

    override fun importAccounts(indexes: List<Int>, done: (String?) -> Unit) {
        val plan = tell("prepareImport", "indexes" to JSONArray(indexes)) { done(it) }?.getJSONArray("ok")?.objects() ?: return
        val ready = JSONArray(plan.map { JSONArray(listOf(it.getInt("index"), it.getString("id"))) })
        val jars = plan.map { ProfileStore.getInstance().getOrCreateProfile(it.getString("profile")).cookieManager }
        var left = 1
        var refused = 0
        fun oneDone() {
            if (--left > 0 || gone) return
            jars.forEach { it.flush() }
            tell("finishImport", "text" to ready.toString()) { done(it) } ?: return
            if (refused > 0) say("Sebagian login tidak bisa dibawa. Masuk lagi di akun yang memintanya.")
            done(null)
            if (page == null) state.activeId?.let { show(it) }
        }
        plan.forEachIndexed { at, account ->
            val cookies = account.getJSONArray("cookies")
            for (i in 0 until cookies.length()) {
                val cookie = cookies.getJSONArray(i)
                left++
                jars[at].setCookie(cookie.getString(0), cookie.getString(1)) { kept ->
                    if (!kept) refused++
                    oneDone()
                }
            }
        }
        oneDone()
    }

    override fun closeAccountsFile() {
        pickedText = null
        Native.ask("closeFile")
    }

    // ---------- halaman ----------

    override fun status(status: PageStatus) {
        if (status == PageStatus.CRASHED) {
            main.post {
                closePage(alive = false)
                refresh(PageStatus.CRASHED)
            }
        } else if (page != null && status != state.page) {
            state = state.copy(page = status)
            ui.render(state)
        }
    }

    override fun popup(host: String?) {
        if (gone || host == state.popupHost) return
        state = state.copy(popupHost = host)
        ui.render(state)
    }

    override fun closePopup() {
        page?.closePopup()
    }

    override fun address(url: String) {
        liveId?.let { tell("page", "id" to it, "url" to url) }
    }

    override fun started() {
        downloads.forgetPage()
        tell("reloaded")
    }

    override fun message(origin: String, text: String, reply: JavaScriptReplyProxy) {
        if (text.startsWith("{")) {
            runCatching { JSONObject(text) }.getOrNull()?.let { downloads.piece(it, reply) }
            return
        }
        val id = liveId ?: return
        val address = page?.address.orEmpty()
        // Android yang memastikan asalnya; alamat lengkapnya hanya untuk nama chat.
        tell("signal", "id" to id, "url" to if (address.startsWith("$origin/")) address else origin, "path" to text)
    }

    override fun mayOpen(url: String, popup: Boolean, tapped: Boolean): Boolean {
        val answer = Native.ask("link", "url" to url, "popup" to popup).optJSONObject("ok") ?: return false
        when (answer.getString("go")) {
            "app" -> return true
            "browser" -> if (tapped) view(answer.getString("url"))
        }
        return false
    }

    override fun download(view: WebView, url: String, disposition: String?, mime: String?) {
        val open = page ?: return
        if (!open.isMain(view)) {
            if (url.startsWith("https:")) downloads.web(url, null, disposition, mime, open.userAgent, open.cookies)
            else say("Berkas dari jendela kecil ini belum bisa diunduh.")
            return
        }
        val quoted = JSONObject.quote(url)
        open.run("window.__museAioFile ? __museAioFile.name($quoted) : ''") { answer ->
            if (page !== open) return@run
            val name = runCatching { JSONArray("[$answer]").getString(0) }.getOrNull()?.takeIf { it.isNotBlank() }
            when {
                url.startsWith("blob:") -> {
                    say("Unduhan dimulai")
                    val id = downloads.expect(name)
                    open.run("window.__museAioFile && __museAioFile.send('$id', $quoted)")
                }
                url.startsWith("data:") -> downloads.data(url, name)
                else -> downloads.web(url, name, disposition, mime, open.userAgent, open.cookies)
            }
        }
    }

    override fun pickFiles(params: WebChromeClient.FileChooserParams, done: ValueCallback<Array<Uri>>) {
        upload?.onReceiveValue(null)
        upload = done
        val types = params.acceptTypes.flatMap { it.split(',') }.map { it.trim() }.filter { it.isNotEmpty() }
            .map { if (it.startsWith(".")) MimeTypeMap.getSingleton().getMimeTypeFromExtension(it.drop(1).lowercase()) else it }
        val intent = Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        // Satu jenis yang tidak dikenal Android: tampilkan semua berkas daripada menyembunyikannya.
        if (types.isNotEmpty() && null !in types) intent.putExtra(Intent.EXTRA_MIME_TYPES, types.toTypedArray())
        intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, params.mode == WebChromeClient.FileChooserParams.MODE_OPEN_MULTIPLE)
        if (!launch(intent, PICK_UPLOAD)) uploadPicked(null)
    }

    private fun uploadPicked(data: Intent?) {
        val clip = data?.clipData
        val files = if (clip != null) (0 until clip.itemCount).map { clip.getItemAt(it).uri } else listOfNotNull(data?.data)
        // Hanya berkas dari aplikasi lain; `file:` bisa menunjuk ke data aplikasi ini sendiri.
        upload?.onReceiveValue(files.filter { it.scheme == "content" }.toTypedArray().takeIf { it.isNotEmpty() })
        upload = null
    }

    fun result(request: Int, code: Int, data: Intent?) {
        val answer = data.takeIf { code == Activity.RESULT_OK }
        when (request) {
            PICK_ACCOUNTS -> accountsFilePicked(answer?.data)
            PICK_UPLOAD -> uploadPicked(answer)
        }
    }

    override fun say(text: String) {
        if (!gone) ui.showMessage(text)
    }

    // ---------- aplikasi lain ----------

    override fun openDownloads() {
        if (!launch(Intent(DownloadManager.ACTION_VIEW_DOWNLOADS))) say("Buka aplikasi File, lalu folder Unduhan.")
    }

    override fun updateWebView() {
        val name = WebViewCompat.getCurrentWebViewPackage(activity)?.packageName ?: "com.google.android.webview"
        if (!launch(Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=$name")))) {
            view("https://play.google.com/store/apps/details?id=$name")
        }
    }

    private fun view(url: String) {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).addCategory(Intent.CATEGORY_BROWSABLE)
        if (!launch(intent)) say("Tidak ada peramban di HP ini untuk membuka tautan itu.")
    }

    private fun launch(intent: Intent, request: Int = -1): Boolean = try {
        activity.startActivityForResult(intent, request)
        true
    } catch (_: ActivityNotFoundException) {
        false
    }

    private fun <T> background(work: () -> T, then: (T?) -> Unit) = worker.execute {
        val result = runCatching(work).getOrNull()
        main.post { if (!gone) then(result) }
    }

    companion object {
        private val NEEDED = listOf(
            WebViewFeature.MULTI_PROFILE,
            WebViewFeature.WEB_MESSAGE_LISTENER,
            WebViewFeature.DOCUMENT_START_SCRIPT,
        )
        private const val PICK_ACCOUNTS = 1
        private const val PICK_UPLOAD = 2
        private const val MAX_FILE = 16 * 1024 * 1024
        private const val MISSED = "Kartunya sudah berubah atau hilang, jadi tidak ditekan. Periksa di halaman Muse."

        private fun originOf(url: String) = Uri.parse(url).let { "${it.scheme}://${it.encodedAuthority}" }

        private fun account(json: JSONObject) = Account(
            id = json.getString("id"),
            name = json.getString("name"),
            email = json.textOrNull("email"),
            colorIndex = json.getInt("colorIndex"),
            status = when (json.getString("status")) {
                "idle" -> AgentStatus.IDLE
                "working" -> AgentStatus.WORKING
                "done" -> AgentStatus.DONE
                "stuck" -> AgentStatus.QUIET
                "waiting-approval" -> AgentStatus.WAITING
                else -> AgentStatus.UNKNOWN
            },
            weeklyUsedPct = if (json.isNull("weeklyUsedPct")) null else json.getInt("weeklyUsedPct"),
            additionalMillions = json.longOrNull("additionalMillions"),
            usageSeenAt = json.longOrNull("usageSeenAt"),
            autoApprove = json.getBoolean("autoApprove"),
            autoApproveWarned = json.getBoolean("autoApproveWarned"),
            allowed = json.getJSONArray("allowed").objects().map {
                AllowedCard(it.getString("id"), it.getString("label"), it.getLong("ts"))
            },
            log = json.getJSONArray("log").objects().map {
                LogEntry(it.getLong("ts"), it.getString("site"), it.getString("summary"), it.getString("matchedBy"))
            },
        )

        private fun card(json: JSONObject) = PendingCard(
            fingerprint = json.getString("fingerprint"),
            text = json.getString("text"),
            sites = json.getJSONArray("sites").strings(),
            reason = when (json.getString("reason")) {
                "sensitive" -> Reason.SENSITIVE
                "network" -> Reason.NETWORK
                "payment" -> Reason.PAYMENT
                else -> Reason.UNCLEAR
            },
            canAllow = json.getBoolean("canAllow"),
            firstSeen = json.getLong("firstSeen"),
        )

        private fun accountsFile(json: JSONObject) = AccountsFile(
            json.getLong("savedAt"),
            json.getJSONArray("accounts").objects().map {
                AccountsFile.Entry(
                    index = it.getInt("index"),
                    name = it.getString("name"),
                    email = it.textOrNull("email"),
                    login = when (it.getString("login")) {
                        "ok" -> LoginState.OK
                        "expired" -> LoginState.EXPIRED
                        else -> LoginState.NONE
                    },
                    exists = it.getBoolean("exists"),
                )
            },
        )
    }
}

private fun JSONObject.longOrNull(name: String): Long? = if (isNull(name)) null else getLong(name)

private fun JSONArray.strings(): List<String> = (0 until length()).map { getString(it) }

private fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }
