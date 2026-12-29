package app.museallinone.android.ui

import app.museallinone.android.core.*
import java.text.DateFormat
import java.text.NumberFormat
import java.util.Date
import java.util.Locale

/* Kata-kata yang sama dengan aplikasi laptop. */

private val indonesia = Locale("id", "ID")

fun number(value: Long): String = NumberFormat.getIntegerInstance(indonesia).format(value)

fun date(seconds: Long): String = DateFormat.getDateInstance(DateFormat.LONG, indonesia).format(Date(seconds * 1000))

fun ago(seconds: Long): String {
    val passed = (System.currentTimeMillis() / 1000 - seconds).coerceAtLeast(0)
    return when {
        passed < 60 -> "baru saja"
        passed < 3600 -> "${passed / 60} menit lalu"
        passed < 86400 -> "${passed / 3600} jam lalu"
        else -> "${passed / 86400} hari lalu"
    }
}

fun usage(account: Account): String {
    val left = account.weeklyUsedPct?.let { "Sisa mingguan ${(100 - it).coerceAtLeast(0)}%" }
    val extra = account.additionalMillions?.takeIf { it > 0 }?.let { "tambahan ${number(it)} juta" }
    if (left == null && extra == null) return "Token belum terbaca"
    val seen = account.usageSeenAt
    val old = seen != null && System.currentTimeMillis() / 1000 - seen > 7 * 86400
    return listOfNotNull(
        left,
        extra,
        seen?.let { "dibaca ${ago(it)}" },
        if (old) "angka lama" else null,
    ).joinToString(" · ")
}

const val USAGE_HINT = "Belum ada angka token. Buka Settings › Usage di halaman Muse akun ini sekali."

/** Hanya akun yang dibuka yang berjalan; yang lain tidur. */
fun status(account: Account, state: AppState): String {
    if (account.id != state.activeId || state.webViewTooOld) return "Tidur"
    return when (state.page) {
        PageStatus.LOADING -> "Memuat…"
        PageStatus.FAILED -> "Gagal dimuat"
        PageStatus.CRASHED -> "Halaman berhenti"
        else -> when (account.status) {
            AgentStatus.WORKING -> "Tampaknya bekerja"
            AgentStatus.DONE -> "Tampaknya selesai"
            AgentStatus.QUIET -> "Mungkin macet"
            AgentStatus.WAITING -> "Tampaknya minta izin"
            AgentStatus.IDLE, AgentStatus.UNKNOWN -> "Sedang dibuka"
        }
    }
}

fun mood(account: Account, state: AppState): Mood {
    if (account.id != state.activeId || state.webViewTooOld) return Mood.SLEEPING
    return when (state.page) {
        PageStatus.LOADING -> Mood.LOADING
        PageStatus.FAILED, PageStatus.CRASHED -> Mood.FAILED
        else -> when (account.status) {
            AgentStatus.WORKING -> Mood.LOADING
            AgentStatus.QUIET, AgentStatus.WAITING -> Mood.PUZZLED
            else -> Mood.HAPPY
        }
    }
}

fun reason(value: Reason) = when (value) {
    Reason.PAYMENT -> "Menyangkut uang. Jawab di halaman Muse; aplikasi tidak pernah menekannya."
    Reason.SENSITIVE -> "Menyangkut sandi, kode, penghapusan, atau persetujuan syarat. Baca teksnya dulu sebelum mengizinkan."
    Reason.NETWORK -> "Peringatan: kalau diizinkan, Muse bisa menjangkau komputer lain di jaringan itu."
    Reason.UNCLEAR ->
        "Aplikasi tidak bisa memastikan kartu ini (tidak terbaca utuh, tombolnya tidak biasa, atau sudah ditekan tetapi belum hilang). Periksa di halaman Muse."
}
