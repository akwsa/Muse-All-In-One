package app.museallinone.android.core

import android.view.View
import android.view.ViewGroup

/*
 * Kontrak antara kode inti (core) dan tampilan (ui). Aturannya ada di
 * Docs/KONTRAK.md bagian 8. Berkas ini milik KEPALA RUMAH.
 */

/** Perkiraan dari halaman Muse, bukan angka resmi. Akun yang tidak dibuka selalu UNKNOWN. */
enum class AgentStatus {
    UNKNOWN,
    IDLE,
    WORKING,

    /** Baru selesai. */
    DONE,

    /** Bekerja, tetapi halamannya tidak berubah lebih dari 30 menit. Bisa jadi tugas panjang. */
    QUIET,

    /** Menunggu izin pengguna. */
    WAITING,
}

enum class PageStatus {
    /** Belum ada akun yang dibuka. */
    NONE,
    LOADING,
    READY,

    /** Gagal dimuat, misalnya tidak ada internet. Tawarkan [Core.reload]. */
    FAILED,

    /** Proses halaman mati. Tawarkan [Core.reload]. */
    CRASHED,
}

data class Account(
    val id: String,
    val name: String,
    /** Hanya untuk mengisi kolom email di halaman login Muse. */
    val email: String?,
    /** 0 sampai 9. Warna yang sama dengan aplikasi laptop. */
    val colorIndex: Int,
    val status: AgentStatus,
    /** Persen mingguan terpakai. null = belum pernah terbaca, jangan tampilkan 0. */
    val weeklyUsedPct: Int?,
    /** Token tambahan tersisa, dalam juta. null = belum terbaca. */
    val additionalMillions: Long?,
    /** Detik. Kapan angka token terakhir terbaca. */
    val usageSeenAt: Long?,
    val autoApprove: Boolean,
    /** Peringatan izin otomatis sudah pernah disetujui di akun ini. */
    val autoApproveWarned: Boolean,
    /** Kartu yang tidak ditanya lagi. */
    val allowed: List<AllowedCard>,
    /** Riwayat kartu yang ditekan aplikasi, terbaru dulu. */
    val log: List<LogEntry>,
)

data class AllowedCard(val id: String, val label: String, val at: Long)

data class LogEntry(
    /** Detik. */
    val at: Long,
    /** Kosong kalau kartunya tidak menyebut situs. */
    val site: String,
    val summary: String,
    /** Ditekan karena kamu mengizinkannya sendiri ("once") atau otomatis ("auto", "same"). */
    val matchedBy: String,
)

/** Alasan sebuah kartu ditanyakan. Artinya sama dengan `reason` di aplikasi laptop. */
enum class Reason { SENSITIVE, NETWORK, PAYMENT, UNCLEAR }

/** Kartu di akun yang sedang dibuka yang menunggu keputusan. */
data class PendingCard(
    val fingerprint: String,
    /** Teks utuh kartunya. Tampilkan semuanya sebelum pengguna mengizinkan. */
    val text: String,
    val sites: List<String>,
    val reason: Reason,
    /** false = hanya bisa dijawab di halaman Muse. */
    val canAllow: Boolean,
    val firstSeen: Long,
)

data class AppState(
    val accounts: List<Account>,
    /** Akun yang sedang dibuka. null hanya kalau tidak ada akun. */
    val activeId: String?,
    val page: PageStatus,
    val pending: List<PendingCard>,
    /**
     * Android System WebView di HP ini terlalu lama untuk memisahkan login.
     * Tidak ada akun yang dibuka. Tawarkan [Core.updateWebView].
     */
    val webViewTooOld: Boolean,
    val version: String,
    /**
     * Halaman Muse membuka jendela kecil (misalnya menyambungkan Gmail) yang
     * menutupi halamannya. Isinya alamat situs jendela itu, "" selama belum
     * diketahui, null = tidak ada. Tampilkan alamatnya dan tombol tutup.
     */
    val popupHost: String? = null,
)

enum class LoginState { OK, EXPIRED, NONE }

/** Isi backup profil dari laptop. */
data class AccountsFile(val savedAt: Long, val accounts: List<Entry>) {
    data class Entry(
        val index: Int,
        val name: String,
        val email: String?,
        val login: LoginState,
        /** Nama atau email yang sama sudah ada di HP ini. Jangan dicentang dari awal. */
        val exists: Boolean,
    )
}

/**
 * Semua yang bisa diminta tampilan. Panggil dari thread utama.
 * Parameter `done` menerima null kalau berhasil, atau pesan siap tampil.
 * Perubahan data selalu datang lewat [Ui.render].
 */
interface Core {
    /** Data terbaru. Sama dengan yang terakhir dikirim ke [Ui.render]. */
    val state: AppState

    /** Nama kosong = "Account (angka)". Akun baru langsung dibuka. */
    fun addAccount(name: String, done: (String?) -> Unit = {})

    /** Membuka akun lain. Akun yang tadinya terbuka berhenti. */
    fun openAccount(id: String)

    fun renameAccount(id: String, name: String, done: (String?) -> Unit = {})

    /** null atau kosong = hapus email. */
    fun setEmail(id: String, email: String?, done: (String?) -> Unit = {})

    /** Menghapus akun beserta loginnya di HP ini. UI wajib konfirmasi. */
    fun deleteAccount(id: String, done: (String?) -> Unit = {})

    fun reload()

    /** Menutup jendela kecil, lihat [AppState.popupHost]. */
    fun closePopup() {}

    /** Kembali ke halaman awal Muse di akun yang terbuka. */
    fun goHome()

    /**
     * Pertama kali per akun wajib `acknowledged = true`, setelah pengguna
     * menyetujui peringatannya. Tanpa itu tidak ada yang berubah.
     */
    fun setAutoApprove(id: String, enabled: Boolean, acknowledged: Boolean, done: (String?) -> Unit = {})

    /**
     * Menekan satu kartu yang baru dibaca pengguna, lalu mengingatnya.
     * [text] = [PendingCard.text] persis seperti yang ditampilkan.
     * Jawabannya bisa sampai 8 detik.
     */
    fun allowCard(fingerprint: String, text: String, done: (String?) -> Unit)

    fun forgetAllowed(accountId: String, cardId: String)

    fun clearLog(accountId: String)

    /** Membuka pemilih berkas HP. `done(false)` kalau dibatalkan. */
    fun pickAccountsFile(done: (Boolean) -> Unit)

    /** Membuka berkas yang tadi dipilih. Tidak mengubah apa pun. Bisa beberapa detik. */
    fun readAccountsFile(password: String, done: (AccountsFile?, String?) -> Unit)

    /** Menambah akun yang dipilih. Akun yang sudah ada tidak berubah. */
    fun importAccounts(indexes: List<Int>, done: (String?) -> Unit)

    /** Lupakan berkas dan isinya. Panggil saat layar buka backup ditutup. */
    fun closeAccountsFile()

    /** Membuka aplikasi Unduhan milik HP. */
    fun openDownloads()

    /** Membuka halaman pembaruan Android System WebView. */
    fun updateWebView()
}

/** Yang disediakan tampilan lewat `ui/AppUi.kt`: `class AppUi(activity: Activity, core: Core) : Ui`. */
interface Ui {
    /** Dipasang sebagai isi activity. */
    val root: View

    /**
     * Tempat halaman Muse. Kode inti memasang dan melepas halamannya sendiri;
     * tampilan tidak menambah anak di sini. Taruh layar gagal atau memuat di atasnya.
     */
    val pageHost: ViewGroup

    fun render(state: AppState)

    /** Pesan singkat, misalnya "Unduhan selesai: foto.jpg". */
    fun showMessage(text: String)

    /**
     * Tombol kembali. true = tampilan menutup dialog atau panelnya sendiri.
     * false = kode inti memundurkan halaman Muse.
     */
    fun onBack(): Boolean
}
