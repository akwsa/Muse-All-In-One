package app.museallinone.android.ui

import android.content.res.ColorStateList
import android.text.InputType
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.*
import app.museallinone.android.R
import app.museallinone.android.core.*

private fun AppState.find(id: String) = accounts.find { it.id == id }

private fun who(box: LinearLayout, account: Account, mood: Mood) {
    val context = box.context
    val line = context.line()
    context.creatureView(line, account.colorIndex, account.id, mood, 40)
    line.addView(context.text(account.name, 16, bold = true).apply { setPadding(context.dp(10), 0, 0, 0) })
    box.put(line, 12)
}

/** Daftar akun: ketuk untuk membuka, ⋮ untuk menunya. */
class AccountsScreen(private val ui: AppUi) : Screen("Akun") {
    override fun key(state: AppState) = listOf(state.accounts, state.activeId, state.page)

    override fun build(box: LinearLayout, state: AppState): Boolean {
        val context = box.context
        for (account in state.accounts) {
            val active = account.id == state.activeId
            val line = context.line()
            val open = context.line().apply {
                background = context.ripple(if (active) context.color(R.color.selected) else 0)
                setPadding(context.dp(10), context.dp(8), context.dp(8), context.dp(8))
                minimumHeight = context.dp(64)
                isFocusable = true
                isSelected = active
                setOnClickListener {
                    ui.closeAll()
                    if (!active) ui.core.openAccount(account.id)
                }
            }
            context.creatureView(open, account.colorIndex, account.id, mood(account, state), 44)
            val words = context.column().apply { setPadding(context.dp(10), 0, 0, 0) }
            words.addView(context.text(account.name, 16, bold = true))
            words.addView(context.hint(status(account, state)))
            words.addView(context.hint(usage(account)))
            open.addView(words, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            line.addView(open, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            line.addView(
                context.button("⋮") { ui.push(AccountScreen(ui, account.id)) }.apply { contentDescription = "Menu akun ${account.name}" },
                LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { leftMargin = context.dp(6) },
            )
            box.put(line, 6)
        }
        box.put(context.button("Tambah akun", Kind.PRIMARY) { ui.push(AddScreen(ui)) }, 16)
        box.put(context.row("Buka backup dari laptop", "Menambah akun beserta loginnya") { ui.openBackup() }, 8)
        box.put(context.row("Unduhan", "Berkas yang diunduh dari Muse") { ui.core.openDownloads() }, 0)
        box.put(context.row("Tentang aplikasi") { ui.push(AboutScreen()) }, 0)
        return true
    }
}

class AddScreen(private val ui: AppUi) : Screen("Tambah akun") {
    private var typed = ""
    private var error: String? = null

    override fun build(box: LinearLayout, state: AppState): Boolean {
        val context = box.context
        box.put(context.text("Kenalan dulu, mau dipanggil apa? Setelah ditambah, halaman login muse.ai terbuka."), 12)
        box.put(context.field("Nama akun", typed) { typed = it }, 12)
        box.put(context.hint("Boleh dikosongkan."), 4)
        error?.let { box.put(context.warnBox(it)) }
        box.put(
            context.button("Tambah", Kind.PRIMARY) {
                ui.core.addAccount(typed) { failed ->
                    error = failed
                    if (failed == null) ui.closeAll() else ui.refresh(this)
                }
            },
            12,
        )
        return true
    }
}

/** Menu satu akun. */
class AccountScreen(private val ui: AppUi, private val id: String) : Screen("Menu akun") {
    private var error: String? = null

    override fun key(state: AppState) = listOf(state.find(id), state.activeId, state.page)

    override fun build(box: LinearLayout, state: AppState): Boolean {
        val account = state.find(id) ?: return false
        val context = box.context
        val active = state.activeId == id && !state.webViewTooOld
        who(box, account, mood(account, state))
        box.put(context.hint(usage(account)))
        if (account.weeklyUsedPct == null && account.additionalMillions == null) box.put(context.hint(USAGE_HINT), 2)

        if (active) {
            box.put(context.row("Muat ulang halaman") { ui.closeAll(); ui.core.reload() }, 12)
            box.put(context.row("Ke halaman awal Muse") { ui.closeAll(); ui.core.goHome() }, 0)
        } else if (!state.webViewTooOld) {
            box.put(context.button("Buka akun ini", Kind.PRIMARY) { ui.closeAll(); ui.core.openAccount(id) }, 12)
        }

        val auto = Switch(context).apply {
            text = "Izin otomatis"
            textSize = 16f
            setTextColor(context.color(R.color.text))
            minHeight = context.dp(52)
            setPadding(context.dp(12), 0, context.dp(12), 0)
            isChecked = account.autoApprove
            thumbTintList = toggle(0xFFA974FF.toInt(), context.color(R.color.text2))
            trackTintList = toggle(0x80A974FF.toInt(), context.color(R.color.line))
            setOnCheckedChangeListener { _, on -> turn(account, on) }
        }
        box.put(auto, 8)
        box.put(context.hint("Kartu izin biasa langsung diizinkan selagi aplikasi terbuka dan akun ini sedang dibuka.").apply {
            setPadding(context.dp(12), 0, context.dp(12), 0)
        }, 0)
        error?.let { box.put(context.warnBox(it)) }

        val allowed = account.allowed.size
        box.put(context.row("Tidak ditanya lagi", if (allowed == 0) "Kosong" else "$allowed permintaan") {
            ui.push(AllowedScreen(ui, id))
        }, 8)
        box.put(context.row("Riwayat izin", if (account.log.isEmpty()) "Kosong" else "${account.log.size} catatan") {
            ui.push(LogScreen(ui, id))
        }, 0)
        box.put(context.row("Ganti nama", account.name) { ui.push(NameScreen(ui, account)) }, 0)
        box.put(context.row("Email", account.email ?: "Belum diisi") { ui.push(EmailScreen(ui, account)) }, 0)
        box.put(context.row("Hapus akun", color = R.color.danger) { ui.push(DeleteScreen(ui, id)) }, 0)
        return true
    }

    private fun toggle(on: Int, off: Int) =
        ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(on, off))

    private fun turn(account: Account, on: Boolean) {
        if (on && !account.autoApproveWarned) {
            ui.refresh(this)
            ui.push(WarnScreen(ui, id))
            return
        }
        ui.core.setAutoApprove(id, on, false) { failed ->
            error = failed
            ui.refresh(this)
        }
    }
}

/** Peringatan sebelum izin otomatis pertama kali dinyalakan di satu akun. */
class WarnScreen(private val ui: AppUi, private val id: String) : Screen("Izin otomatis") {
    private var error: String? = null

    override fun key(state: AppState) = state.find(id)?.name

    override fun build(box: LinearLayout, state: AppState): Boolean {
        val account = state.find(id) ?: return false
        val context = box.context
        who(box, account, Mood.PUZZLED)
        box.put(context.title("Nyalakan izin otomatis di ${account.name}?"), 12)
        box.put(context.text("Selama menyala, kartu izin di akun ini langsung diizinkan tanpa bertanya, termasuk kirim email dan pesan, posting, dan unggah."))
        for (line in listOf(
            "Hanya jalan selama aplikasi ini terbuka dan akun ini yang sedang dibuka.",
            "Yang tetap ditanyakan: uang; sandi, kode, hapus, dan syarat; sambungan ke jaringan atau komputer lain; dan kartu yang tidak terbaca.",
            "Kartu sensitif atau jaringan yang sudah kamu izinkan tidak ditanyakan lagi.",
            "Bisa salah membaca kartu dan menekan yang tidak kamu maksud.",
            "Bisa melanggar aturan Muse.",
        )) box.put(context.text("•  $line", 15), 6)
        error?.let { box.put(context.warnBox(it)) }
        box.put(
            context.button("Saya paham, nyalakan", Kind.DANGER) {
                ui.core.setAutoApprove(id, true, true) { failed ->
                    error = failed
                    if (failed == null) ui.close(this) else ui.refresh(this)
                }
            },
            16,
        )
        box.put(context.button("Batal") { ui.pop() })
        return true
    }
}

class NameScreen(private val ui: AppUi, account: Account) : Screen("Ganti nama") {
    private val id = account.id
    private var typed = account.name
    private var error: String? = null

    override fun build(box: LinearLayout, state: AppState): Boolean {
        if (state.find(id) == null) return false
        val context = box.context
        box.put(context.field("Nama akun", typed) { typed = it }, 12)
        error?.let { box.put(context.warnBox(it)) }
        box.put(context.button("Simpan", Kind.PRIMARY) {
            ui.core.renameAccount(id, typed) { failed ->
                error = failed
                if (failed == null) ui.close(this) else ui.refresh(this)
            }
        }, 12)
        return true
    }
}

class EmailScreen(private val ui: AppUi, account: Account) : Screen("Email akun") {
    private val id = account.id
    private var email = account.email.orEmpty()
    private var error: String? = null

    override fun build(box: LinearLayout, state: AppState): Boolean {
        if (state.find(id) == null) return false
        val context = box.context
        box.put(context.text("Hanya untuk mengisi kolom email di halaman login Muse. Boleh dikosongkan."), 12)
        box.put(context.field("Email", email, InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS) { email = it }, 12)
        error?.let { box.put(context.warnBox(it)) }
        box.put(context.button("Simpan", Kind.PRIMARY) {
            ui.core.setEmail(id, email) { failed ->
                error = failed
                if (failed == null) ui.close(this) else ui.refresh(this)
            }
        }, 12)
        return true
    }
}

class DeleteScreen(private val ui: AppUi, private val id: String) : Screen("Hapus akun") {
    private var error: String? = null

    override fun key(state: AppState) = state.find(id)?.name

    override fun build(box: LinearLayout, state: AppState): Boolean {
        val account = state.find(id) ?: return false
        val context = box.context
        who(box, account, Mood.SAD)
        box.put(context.title("Hapus akun \"${account.name}\"?"), 12)
        box.put(context.text("Login dan data akun ini di HP ini ikut terhapus. Akun Muse-nya tidak terhapus."))
        error?.let { box.put(context.warnBox(it)) }
        box.put(context.button("Hapus", Kind.DANGER) {
            ui.core.deleteAccount(id) { failed ->
                error = failed
                if (failed == null) ui.closeAll() else ui.refresh(this)
            }
        }, 16)
        box.put(context.button("Batal") { ui.pop() })
        return true
    }
}

class AllowedScreen(private val ui: AppUi, private val id: String) : Screen("Tidak ditanya lagi") {
    override fun key(state: AppState) = state.find(id)?.allowed

    override fun build(box: LinearLayout, state: AppState): Boolean {
        val account = state.find(id) ?: return false
        val context = box.context
        who(box, account, Mood.HAPPY)
        if (account.allowed.isEmpty()) box.put(context.hint("Belum ada. Permintaan yang kamu izinkan lewat aplikasi muncul di sini."), 12)
        for (item in account.allowed) {
            // Teks dari halaman Muse: selalu teks biasa.
            box.put(context.text(item.label), 16)
            box.put(context.hint("diizinkan ${ago(item.at)}"), 2)
            box.put(context.button("Tanyakan lagi") { ui.core.forgetAllowed(id, item.id) }.apply {
                contentDescription = "Tanyakan lagi: ${item.label}"
            }, 6, WRAP_CONTENT)
        }
        return true
    }
}

class LogScreen(private val ui: AppUi, private val id: String) : Screen("Riwayat izin") {
    private var sure = false

    override fun key(state: AppState) = state.find(id)?.log

    override fun build(box: LinearLayout, state: AppState): Boolean {
        val account = state.find(id) ?: return false
        val context = box.context
        who(box, account, Mood.HAPPY)
        if (account.log.isEmpty()) {
            box.put(context.hint("Belum ada kartu yang ditekan aplikasi."), 12)
            return true
        }
        for (entry in account.log) {
            box.put(context.text(entry.summary), 14)
            val how = when (entry.matchedBy) {
                "auto" -> "otomatis"
                "same" -> "pernah kamu izinkan"
                "once" -> "kamu izinkan"
                else -> ""
            }
            box.put(context.hint(listOf(ago(entry.at), entry.site, how).filter { it.isNotEmpty() }.joinToString(" · ")), 2)
        }
        if (sure) box.put(context.warnBox("Riwayat akun ini dihapus dan tidak bisa dikembalikan."), 16)
        box.put(context.button(if (sure) "Ya, kosongkan" else "Kosongkan riwayat", if (sure) Kind.DANGER else Kind.PLAIN) {
            if (sure) {
                sure = false
                ui.core.clearLog(id)
            } else {
                sure = true
                ui.refresh(this)
            }
        }, 16)
        return true
    }
}

/** Kartu izin yang menunggu di akun yang sedang dibuka. */
class DecisionsScreen(private val ui: AppUi) : Screen("Kotak keputusan") {
    private var error: String? = null

    override fun key(state: AppState) = listOf(state.pending.map { it.copy(firstSeen = 0) }, state.activeId)

    override fun build(box: LinearLayout, state: AppState): Boolean {
        val context = box.context
        state.accounts.find { it.id == state.activeId }?.let { who(box, it, Mood.PUZZLED) }
        error?.let { box.put(context.warnBox(it)) }
        if (state.pending.isEmpty()) {
            box.put(context.text("Tidak ada yang menunggu."), 16)
            return true
        }
        box.put(context.hint("Menolak dilakukan di halaman Muse."))
        for (card in state.pending) {
            val item = context.column().apply {
                background = context.shape(context.color(R.color.panel), 18)
                setPadding(context.dp(14), context.dp(6), context.dp(14), context.dp(14))
            }
            // Teks utuh, teks biasa, sebelum boleh diizinkan.
            item.put(context.text(card.text).apply { setTextIsSelectable(true) })
            val tags = card.sites + "terlihat ${ago(card.firstSeen)}"
            item.put(context.hint(tags.joinToString(" · ")))
            item.put(context.warnBox(reason(card.reason)))
            if (card.canAllow) {
                item.put(context.hint("Permintaan yang sama tidak akan ditanya lagi."))
                val busy = card.fingerprint in ui.pressing
                item.put(context.button(if (busy) "Menekan…" else "Izinkan", Kind.PRIMARY) { allow(card) }.apply { busy(busy) })
            }
            item.put(context.button("Jawab di halaman Muse") { ui.closeAll() })
            box.put(item, 12)
        }
        return true
    }

    private fun allow(card: PendingCard) {
        if (!ui.pressing.add(card.fingerprint)) return
        error = null
        ui.refresh(this)
        ui.core.allowCard(card.fingerprint, card.text) { failed ->
            ui.pressing.remove(card.fingerprint)
            error = failed
            if (failed != null) {
                if (ui.isOpen(this)) ui.refresh(this) else ui.showMessage("Kartu tidak diizinkan. $failed")
            } else if (ui.core.state.pending.isEmpty()) {
                ui.showMessage("Diizinkan. Permintaan yang sama tidak akan ditanya lagi.")
                ui.close(this)
            } else {
                ui.refresh(this)
            }
        }
    }
}

/** Langkah 1 buka backup: password berkas (bukan password Muse). */
class PasswordScreen(private val ui: AppUi) : Screen("Buka backup") {
    private var password = ""
    private var busy = false
    private var error: String? = null
    private var movedOn = false

    override fun build(box: LinearLayout, state: AppState): Boolean {
        val context = box.context
        box.put(context.text("Berkas sudah dipilih. Isi password berkas yang kamu buat di laptop, bukan password Muse."), 12)
        box.put(
            context.field("Password berkas", password, InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD) { password = it }
                .apply { isEnabled = !busy },
            12,
        )
        error?.let { box.put(context.warnBox(it)) }
        box.put(context.button(if (busy) "Membuka…" else "Buka", Kind.PRIMARY) { read() }.apply { busy(busy) }, 12)
        return true
    }

    private fun read() {
        if (password.isEmpty()) {
            error = "Isi password berkasnya dulu."
            ui.refresh(this)
            return
        }
        busy = true
        error = null
        ui.refresh(this)
        ui.core.readAccountsFile(password) { file, failed ->
            busy = false
            if (!ui.isOpen(this)) {
                ui.core.closeAccountsFile()
            } else if (file == null) {
                error = failed ?: "Berkas tidak bisa dibuka."
                ui.refresh(this)
            } else {
                movedOn = true
                password = ""
                ui.replace(this, PickScreen(ui, file))
            }
        }
    }

    override fun closed() {
        password = ""
        if (!movedOn) ui.core.closeAccountsFile()
    }
}

/** Langkah 2: pilih akun yang ditambahkan. */
class PickScreen(private val ui: AppUi, private val file: AccountsFile) : Screen("Pilih akun") {
    private val picked = file.accounts.filter { !it.exists }.map { it.index }.toMutableSet()
    private var error: String? = null

    override fun build(box: LinearLayout, state: AppState): Boolean {
        val context = box.context
        box.put(context.hint("Berkas dibuat ${date(file.savedAt)}. Akun yang dicentang ditambahkan; yang sudah ada di HP ini tidak berubah."), 12)
        val add = context.button("Tambahkan", Kind.PRIMARY) { add() }
        fun label() {
            add.text = if (picked.isEmpty()) "Tambahkan" else "Tambahkan ${picked.size} akun"
            add.busy(picked.isEmpty())
        }
        for (entry in file.accounts) {
            val login = when (entry.login) {
                LoginState.OK -> "Login ikut"
                LoginState.EXPIRED -> "Login sudah kedaluwarsa, perlu masuk lagi"
                LoginState.NONE -> "Tanpa login, perlu masuk lagi"
            }
            val note = listOfNotNull(entry.email, login, if (entry.exists) "Nama atau email ini sudah ada di HP ini" else null).joinToString("\n")
            val check = CheckBox(context).apply {
                text = entry.name
                textSize = 16f
                setTextColor(context.color(R.color.text))
                buttonTintList = ColorStateList.valueOf(context.color(R.color.text))
                minHeight = context.dp(48)
                gravity = Gravity.CENTER_VERTICAL
                setPadding(context.dp(8), 0, 0, 0)
                isChecked = entry.index in picked
                setOnCheckedChangeListener { _, on ->
                    if (on) picked.add(entry.index) else picked.remove(entry.index)
                    label()
                }
            }
            box.put(check, 12)
            box.put(context.hint(note).apply { setPadding(context.dp(40), 0, 0, 0) }, 0)
        }
        box.put(context.warnBox("Muse mungkin tetap meminta kode OTP di perangkat ini."), 16)
        error?.let { box.put(context.warnBox(it)) }
        label()
        box.put(add, 12)
        return true
    }

    private fun add() {
        val count = picked.size
        ui.core.importAccounts(picked.sorted()) { failed ->
            if (failed == null) {
                ui.showMessage("$count akun ditambahkan.")
                ui.closeAll()
                ui.push(AccountsScreen(ui))
            } else {
                error = failed
                ui.refresh(this)
            }
        }
    }

    override fun closed() = ui.core.closeAccountsFile()
}

class AboutScreen : Screen("Tentang") {
    override fun build(box: LinearLayout, state: AppState): Boolean {
        val context = box.context
        context.creatureView(box, 0, "halo", Mood.HAPPY, 80, 12)
        box.put(context.title("Muse-All-In-One").apply { gravity = Gravity.CENTER }, 12)
        box.put(context.hint("Versi ${state.version}").apply { gravity = Gravity.CENTER }, 4)
        box.put(context.text("Beberapa akun muse.ai di satu HP, masing-masing dengan loginnya sendiri. Bukan aplikasi resmi Muse."), 16)
        return true
    }
}
