package app.museallinone.android.ui

import android.app.Activity
import android.content.res.Configuration
import android.os.Build
import android.os.SystemClock
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.inputmethod.InputMethodManager
import android.widget.*
import app.museallinone.android.R
import app.museallinone.android.core.*

/** Satu panel yang muncul dari bawah. Isiannya disimpan di objeknya, bukan di tampilannya. */
abstract class Screen(val name: String) {
    /** Panel digambar ulang hanya kalau nilai ini berubah. */
    open fun key(state: AppState): Any? = Unit

    /** false = isinya sudah tidak ada (misalnya akunnya dihapus): panel ditutup. */
    abstract fun build(box: LinearLayout, state: AppState): Boolean

    open fun closed() {}
}

/**
 * Halaman Muse mengisi layar; bilah akun di bawah supaya terjangkau satu tangan.
 * Semua panel dibuat sendiri (bukan AlertDialog) supaya warna, huruf besar, dan
 * tombol kembali berlaku sama.
 */
class AppUi(val activity: Activity, val core: Core) : Ui {
    override val pageHost = FrameLayout(activity)
    private val cover = FrameLayout(activity)
    private val pageArea = FrameLayout(activity)
    private val popupBar = activity.line()
    private val bar = activity.column()
    private val main = activity.column()
    private val layer = FrameLayout(activity)
    private val stack = ArrayList<Screen>()

    /** Kartu yang sedang ditekan, supaya tidak ditekan dua kali walau panelnya ditutup. */
    val pressing = HashSet<String>()
    private var scroll: ScrollView? = null
    private var shown: Screen? = null
    private var shownKey: Any? = null
    private var barKey: Any? = null
    private var coverKey: Any? = null
    private var popupHost: String? = null
    private var night = isNight(activity.resources.configuration)
    private var fontScale = activity.resources.configuration.fontScale
    private var density = activity.resources.configuration.densityDpi

    override val root: View = object : FrameLayout(activity) {
        override fun onConfigurationChanged(config: Configuration) {
            super.onConfigurationChanged(config)
            // Activity tidak dibuat ulang: warna dan ukuran huruf diterapkan di sini.
            post { restyle(config) }
        }
    }.apply {
        pageArea.addView(pageHost, MATCH_PARENT, MATCH_PARENT)
        pageArea.addView(cover, MATCH_PARENT, MATCH_PARENT)
        popupBar.visibility = View.GONE
        main.addView(popupBar, MATCH_PARENT, WRAP_CONTENT)
        main.addView(pageArea, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        main.addView(bar, MATCH_PARENT, WRAP_CONTENT)
        addView(main, MATCH_PARENT, MATCH_PARENT)
        addView(layer, MATCH_PARENT, MATCH_PARENT)
        layer.visibility = View.GONE
        setOnApplyWindowInsetsListener { view, insets -> applyInsets(view, insets) }
    }

    init {
        paint()
    }

    private fun isNight(config: Configuration) =
        config.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES

    @Suppress("DEPRECATION")
    private fun applyInsets(view: View, insets: WindowInsets): WindowInsets =
        if (Build.VERSION.SDK_INT >= 30) {
            val edge = insets.getInsets(
                WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime(),
            )
            view.setPadding(edge.left, edge.top, edge.right, edge.bottom)
            WindowInsets.CONSUMED
        } else {
            view.setPadding(
                insets.systemWindowInsetLeft, insets.systemWindowInsetTop,
                insets.systemWindowInsetRight, insets.systemWindowInsetBottom,
            )
            insets.consumeSystemWindowInsets()
        }

    /** Warna latar dan bilah sistem. */
    @Suppress("DEPRECATION")
    private fun paint() {
        root.setBackgroundColor(activity.color(R.color.panel))
        cover.setBackgroundColor(activity.color(R.color.main))
        val window = activity.window
        window.statusBarColor = activity.color(R.color.panel)
        window.navigationBarColor = activity.color(R.color.panel)
        val light = activity.resources.getBoolean(R.bool.light_bars)
        if (Build.VERSION.SDK_INT >= 30) {
            val mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            window.decorView.windowInsetsController?.setSystemBarsAppearance(if (light) mask else 0, mask)
        } else {
            val mask = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
            val old = window.decorView.systemUiVisibility
            window.decorView.systemUiVisibility = if (light) old or mask else old and mask.inv()
        }
    }

    private fun restyle(config: Configuration) {
        if (isNight(config) == night && config.fontScale == fontScale && config.densityDpi == density) return
        density = config.densityDpi
        night = isNight(config)
        fontScale = config.fontScale
        paint()
        barKey = null
        coverKey = null
        popupHost = null
        shownKey = null
        shown = null
        render(core.state)
    }

    private var downloadToast: Toast? = null
    private var finished = 0
    private var finishedAt = 0L

    override fun showMessage(text: String) {
        // Pesan unduhan saling menggantikan, supaya beberapa unduhan tidak membuat antrean panjang.
        val done = text.startsWith("Unduhan selesai: ")
        val download = done || text == "Unduhan dimulai"
        var message = text
        if (done) {
            val now = SystemClock.elapsedRealtime()
            finished = if (now - finishedAt < 4000) finished + 1 else 1
            finishedAt = now
            if (finished > 1) message = "$finished unduhan selesai"
        }
        if (download) downloadToast?.cancel()
        val toast = Toast.makeText(activity, message, Toast.LENGTH_LONG)
        if (download) downloadToast = toast
        toast.show()
    }

    override fun onBack(): Boolean {
        if (stack.isEmpty()) return false
        pop()
        return true
    }

    override fun render(state: AppState) {
        renderPopup(state)
        renderCover(state)
        renderBar(state)
        renderPanel(state)
    }

    fun push(screen: Screen) {
        hideKeyboard()
        stack.add(screen)
        render(core.state)
    }

    fun pop() {
        if (stack.isEmpty()) return
        hideKeyboard()
        stack.removeAt(stack.lastIndex).closed()
        render(core.state)
    }

    fun closeAll() {
        hideKeyboard()
        while (stack.isNotEmpty()) stack.removeAt(stack.lastIndex).closed()
        render(core.state)
    }

    /** Ganti panel teratas, misalnya langkah berikutnya. */
    fun replace(old: Screen, next: Screen) {
        val at = stack.indexOf(old)
        if (at < 0) return
        hideKeyboard()
        stack.removeAt(at)
        stack.add(at, next)
        render(core.state)
    }

    fun isOpen(screen: Screen) = screen in stack

    fun close(screen: Screen) {
        if (stack.remove(screen)) {
            hideKeyboard()
            screen.closed()
            render(core.state)
        }
    }

    /** Gambar ulang panel teratas karena isiannya sendiri berubah. */
    fun refresh(screen: Screen) {
        if (stack.lastOrNull() !== screen) return
        shownKey = null
        renderPanel(core.state)
    }

    private fun hideKeyboard() {
        val keyboard = activity.getSystemService(InputMethodManager::class.java)
        keyboard.hideSoftInputFromWindow(root.windowToken, 0)
        activity.currentFocus?.clearFocus()
    }

    private fun renderPanel(state: AppState) {
        while (true) {
            val screen = stack.lastOrNull()
            if (screen == null) {
                layer.removeAllViews()
                layer.visibility = View.GONE
                main.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
                main.descendantFocusability = ViewGroup.FOCUS_AFTER_DESCENDANTS
                shown = null
                return
            }
            val key = screen.key(state)
            if (screen === shown && key == shownKey) return
            val keep = if (screen === shown) scroll?.scrollY ?: 0 else 0
            val box = activity.column().apply { setPadding(dp(16), dp(12), dp(16), dp(24)) }
            val head = activity.line()
            head.addView(activity.title(screen.name), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            head.addView(activity.button(if (stack.size > 1) "Kembali" else "Tutup") { pop() })
            box.addView(head, MATCH_PARENT, WRAP_CONTENT)
            if (!screen.build(box, state)) {
                stack.removeAt(stack.lastIndex).closed()
                continue
            }
            show(box, screen.name, keep)
            shown = screen
            shownKey = key
            return
        }
    }

    private fun show(box: LinearLayout, name: String, keep: Int) {
        val view = ScrollView(activity).apply {
            background = activity.shape(activity.color(R.color.main), 24).apply {
                val round = activity.dp(24).toFloat()
                cornerRadii = floatArrayOf(round, round, round, round, 0f, 0f, 0f, 0f)
            }
            clipToOutline = true
            isClickable = true
            accessibilityPaneTitle = name
            addView(box)
        }
        layer.removeAllViews()
        layer.setBackgroundColor(0x99000000.toInt())
        layer.setOnClickListener { pop() }
        layer.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        layer.addView(view, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM).apply {
            topMargin = activity.dp(24)
        })
        layer.visibility = View.VISIBLE
        main.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        main.descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
        if (keep > 0) view.post { view.scrollTo(0, keep) }
        scroll = view
    }

    // ---------- bilah bawah ----------

    private fun renderBar(state: AppState) {
        val account = state.accounts.find { it.id == state.activeId }
        val key = listOf(account, state.page, state.pending.size, state.webViewTooOld, state.accounts.size)
        if (key == barKey) return
        barKey = key
        bar.removeAllViews()
        bar.visibility = if (account == null) View.GONE else View.VISIBLE
        if (account == null) return
        bar.setPadding(activity.dp(8), activity.dp(6), activity.dp(8), activity.dp(6))

        if (state.pending.isNotEmpty()) {
            val label = if (state.pending.size == 1) "1 kartu menunggu keputusanmu" else "${state.pending.size} kartu menunggu keputusanmu"
            bar.put(activity.button(label, Kind.PRIMARY) { push(DecisionsScreen(this)) }, 0)
        }
        val line = activity.line()
        val who = activity.line().apply {
            background = activity.ripple(0)
            minimumHeight = activity.dp(56)
            setPadding(activity.dp(8), activity.dp(4), activity.dp(8), activity.dp(4))
            isFocusable = true
            contentDescription = "${account.name}, ${status(account, state)}. Buka daftar akun"
            setOnClickListener { push(AccountsScreen(this@AppUi)) }
        }
        activity.creatureView(who, account.colorIndex, account.id, mood(account, state), 44)
        val names = activity.column().apply { setPadding(activity.dp(10), 0, 0, 0) }
        names.addView(activity.text(account.name, 16, bold = true).oneLine())
        // Tidak dipotong: di HP sempit atau huruf besar "izin otomatis" tetap terbaca.
        names.addView(activity.hint(status(account, state) + if (account.autoApprove) " · izin otomatis" else ""))
        who.addView(names, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        // Tanda bahwa daftar akun terbuka dari sini.
        who.addView(activity.text("▴", 18, R.color.text2))
        line.addView(who, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        line.addView(
            activity.button("⋮") { push(AccountScreen(this, account.id)) }.apply { contentDescription = "Menu akun ${account.name}" },
            LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { leftMargin = activity.dp(6) },
        )
        bar.put(line, 4)
    }

    private fun TextView.oneLine() = apply {
        maxLines = 1
        ellipsize = android.text.TextUtils.TruncateAt.END
    }

    // ---------- bilah jendela kecil ----------

    /** Alamatnya ditulis utuh, supaya jelas sedang di situs siapa. */
    private fun renderPopup(state: AppState) {
        val host = state.popupHost
        popupBar.visibility = if (host == null) View.GONE else View.VISIBLE
        if (host == popupHost) return
        popupHost = host
        popupBar.removeAllViews()
        if (host == null) return
        popupBar.setPadding(activity.dp(16), activity.dp(4), activity.dp(8), activity.dp(4))
        val address = activity.text(host.ifEmpty { "Memuat…" }, 14, bold = true).apply {
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        popupBar.addView(address, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        popupBar.addView(
            activity.button("Tutup") { core.closePopup() }.apply { contentDescription = "Tutup jendela kecil" },
            LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { leftMargin = activity.dp(8) },
        )
    }

    // ---------- penutup halaman: kosong, memuat, gagal, mati ----------

    private fun renderCover(state: AppState) {
        val account = state.accounts.find { it.id == state.activeId }
        val kind = when {
            state.webViewTooOld -> "old"
            // Jendela kecil ada di pageHost; jangan ditutupi.
            state.popupHost != null -> ""
            account == null -> "empty"
            state.page == PageStatus.LOADING -> "loading"
            state.page == PageStatus.FAILED -> "failed"
            state.page == PageStatus.CRASHED -> "crashed"
            else -> ""
        }
        val key = listOf(kind, account?.id, account?.name)
        if (key == coverKey) return
        coverKey = key
        cover.removeAllViews()
        cover.visibility = if (kind.isEmpty()) View.GONE else View.VISIBLE
        pageHost.importantForAccessibility =
            if (kind.isEmpty()) View.IMPORTANT_FOR_ACCESSIBILITY_AUTO else View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        cover.isClickable = kind.isNotEmpty()
        if (kind.isEmpty()) return

        val box = activity.column().apply {
            gravity = Gravity.CENTER
            setPadding(dp(24), dp(24), dp(24), dp(24))
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        fun say(mood: Mood, title: String, text: String?) {
            activity.creatureView(box, account?.colorIndex ?: 0, account?.id ?: "halo", mood, 96)
            box.put(activity.title(title).apply { gravity = Gravity.CENTER }, 16)
            text?.let { box.put(activity.hint(it).apply { gravity = Gravity.CENTER }) }
        }
        when (kind) {
            "old" -> {
                say(
                    Mood.SAD, "Perbarui WebView dulu",
                    "Android System WebView di HP ini terlalu lama untuk memisahkan login tiap akun, jadi tidak ada akun yang dibuka.",
                )
                box.put(activity.button("Perbarui WebView", Kind.PRIMARY) { core.updateWebView() }, 20)
                box.put(activity.button("Tentang aplikasi") { push(AboutScreen()) })
            }
            "empty" -> {
                say(Mood.HAPPY, "Belum ada akun", "Tambah akun untuk login ke muse.ai, atau bawa akunmu dari laptop.")
                box.put(activity.button("Tambah akun", Kind.PRIMARY) { push(AddScreen(this)) }, 20)
                box.put(activity.button("Buka backup dari laptop") { openBackup() })
                box.put(activity.button("Tentang aplikasi") { push(AboutScreen()) })
            }
            "loading" -> say(Mood.LOADING, "Memuat…", account?.name)
            "failed" -> {
                say(Mood.FAILED, "Halaman Muse gagal dimuat", "Cek internet, lalu coba lagi.")
                box.put(activity.button("Coba lagi", Kind.PRIMARY) { core.reload() }, 20)
            }
            else -> {
                say(Mood.FAILED, "Halaman Muse berhenti", "Loginmu tidak hilang. Muat ulang untuk melanjutkan.")
                box.put(activity.button("Muat ulang", Kind.PRIMARY) { core.reload() }, 20)
            }
        }
        cover.addView(ScrollView(activity).apply { isFillViewport = true; addView(box) })
    }

    fun openBackup() {
        core.pickAccountsFile { picked -> if (picked) push(PasswordScreen(this)) }
    }

}
