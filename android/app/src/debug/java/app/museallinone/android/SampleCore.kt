package app.museallinone.android

import android.os.Handler
import android.os.Looper
import app.museallinone.android.core.*

/** Data contoh untuk melihat tampilan tanpa akun Muse. Hanya ada di paket debug. */
class SampleCore : Core {
    lateinit var ui: Ui
    private val main = Handler(Looper.getMainLooper())
    private val now get() = System.currentTimeMillis() / 1000
    private var next = 10

    private fun account(name: String, color: Int) = Account(
        id = "contoh-${next++}", name = name, email = null, colorIndex = color,
        status = AgentStatus.UNKNOWN, weeklyUsedPct = null, additionalMillions = null, usageSeenAt = null,
        autoApprove = false, autoApproveWarned = false, allowed = emptyList(), log = emptyList(),
    )

    override var state: AppState = run {
        val first = account("Riset harian", 0).copy(
            email = "riset@contoh.id", status = AgentStatus.WAITING, weeklyUsedPct = 38,
            additionalMillions = 6200, usageSeenAt = now - 90, autoApprove = true, autoApproveWarned = true,
            allowed = listOf(AllowedCard("a1", "Allow Muse to connect to tailnet?", now - 86400)),
            log = listOf(
                LogEntry(now - 300, "github.com", "Allow Muse to open github.com?", "auto"),
                LogEntry(now - 9000, "", "Allow Muse to run this command?", "once"),
            ),
        )
        AppState(
            accounts = listOf(
                first,
                account("Kode", 1).copy(weeklyUsedPct = 97, usageSeenAt = now - 7200),
                account("Account 3", 2),
                account("Nama akun yang sangat panjang sekali untuk menguji baris daftar", 3)
                    .copy(weeklyUsedPct = 100, additionalMillions = 0, usageSeenAt = now - 4 * 86400),
            ),
            activeId = first.id, page = PageStatus.READY,
            pending = listOf(
                PendingCard(
                    "f1", "Allow Muse to delete 14 files in Documents/laporan? This can't be undone.",
                    emptyList(), Reason.SENSITIVE, true, now - 40,
                ),
                PendingCard("f2", "Allow Muse to pay $12.00 at toko.example?", listOf("toko.example"), Reason.PAYMENT, false, now - 20),
            ),
            webViewTooOld = false, version = "0.5.0-contoh",
        )
    }
        private set

    private fun change(next: AppState) {
        state = next
        main.post { ui.render(state) }
    }

    private fun edit(id: String, how: (Account) -> Account) =
        change(state.copy(accounts = state.accounts.map { if (it.id == id) how(it) else it }))

    override fun addAccount(name: String, done: (String?) -> Unit) {
        val added = account(name.trim().ifEmpty { "Account ${state.accounts.size + 1}" }, state.accounts.size % 10)
        change(state.copy(accounts = state.accounts + added, activeId = added.id, page = PageStatus.READY))
        done(null)
    }

    override fun openAccount(id: String) {
        change(state.copy(activeId = id, page = PageStatus.LOADING, pending = emptyList()))
        main.postDelayed({ change(state.copy(page = PageStatus.READY)) }, 900)
    }

    override fun renameAccount(id: String, name: String, done: (String?) -> Unit) {
        if (name.isBlank()) return done("Nama akun tidak boleh kosong.")
        edit(id) { it.copy(name = name.trim()) }
        done(null)
    }

    override fun setEmail(id: String, email: String?, done: (String?) -> Unit) {
        val clean = email?.trim().orEmpty()
        if (clean.isNotEmpty() && '@' !in clean) return done("Alamat email itu tidak lengkap.")
        edit(id) { it.copy(email = clean.ifEmpty { null }) }
        done(null)
    }

    override fun deleteAccount(id: String, done: (String?) -> Unit) {
        val rest = state.accounts.filter { it.id != id }
        val active = if (state.activeId == id) rest.firstOrNull()?.id else state.activeId
        change(state.copy(accounts = rest, activeId = active, page = if (active == null) PageStatus.NONE else PageStatus.READY))
        done(null)
    }

    /** Contoh: bergantian gagal, mati, lalu normal. */
    override fun reload() = change(
        state.copy(
            page = when (state.page) {
                PageStatus.READY -> PageStatus.FAILED
                PageStatus.FAILED -> PageStatus.CRASHED
                else -> PageStatus.READY
            },
        ),
    )

    override fun goHome() = ui.showMessage("Kembali ke halaman awal")

    override fun setAutoApprove(id: String, enabled: Boolean, acknowledged: Boolean, done: (String?) -> Unit) {
        val warned = state.accounts.first { it.id == id }.autoApproveWarned || acknowledged
        if (enabled && !warned) return done("Setujui peringatannya dulu.")
        edit(id) { it.copy(autoApprove = enabled, autoApproveWarned = warned) }
        done(null)
    }

    override fun allowCard(fingerprint: String, text: String, done: (String?) -> Unit) {
        main.postDelayed({
            change(state.copy(pending = state.pending.filter { it.fingerprint != fingerprint }))
            done(null)
        }, 1200)
    }

    override fun forgetAllowed(accountId: String, cardId: String) =
        edit(accountId) { a -> a.copy(allowed = a.allowed.filter { it.id != cardId }) }

    override fun clearLog(accountId: String) = edit(accountId) { it.copy(log = emptyList()) }

    override fun pickAccountsFile(done: (Boolean) -> Unit) = done(true)

    /** Contoh: password "salah" gagal. */
    override fun readAccountsFile(password: String, done: (AccountsFile?, String?) -> Unit) {
        main.postDelayed({
            if (password == "salah") {
                done(null, "Berkas tidak bisa dibuka. Password salah atau berkasnya rusak.")
            } else {
                done(
                    AccountsFile(
                        now - 3 * 86400,
                        listOf(
                            AccountsFile.Entry(0, "Riset harian", "riset@contoh.id", LoginState.OK, true),
                            AccountsFile.Entry(1, "Riset laptop", "laptop@contoh.id", LoginState.OK, false),
                            AccountsFile.Entry(2, "Akun lama", null, LoginState.EXPIRED, false),
                        ),
                    ),
                    null,
                )
            }
        }, 1500)
    }

    override fun importAccounts(indexes: List<Int>, done: (String?) -> Unit) {
        val names = listOf("Riset harian (cadangan)", "Riset laptop", "Akun lama")
        change(state.copy(accounts = state.accounts + indexes.map { account(names[it], (state.accounts.size + it) % 10) }))
        done(null)
    }

    override fun closeAccountsFile() {}

    override fun openDownloads() = ui.showMessage("Contoh: membuka Unduhan")

    override fun updateWebView() = ui.showMessage("Contoh: membuka Play Store")
}
