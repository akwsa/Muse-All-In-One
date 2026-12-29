package app.museallinone.android.core

import android.content.ContentValues
import android.content.Context
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.util.Base64
import android.webkit.CookieManager
import android.webkit.MimeTypeMap
import androidx.webkit.JavaScriptReplyProxy
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLDecoder
import java.util.UUID
import java.util.concurrent.Executors
import org.json.JSONArray
import org.json.JSONObject

/**
 * Unduhan ke folder Unduhan HP. Tidak memakai DownloadManager Android: ia
 * meneruskan cookie login ke alamat lain kalau servernya mengalihkan unduhan.
 * Berkas baru muncul di folder Unduhan setelah utuh.
 */
class Downloads(context: Context, private val say: (String) -> Unit) {
    private val app = context.applicationContext
    private val main = Handler(Looper.getMainLooper())

    private class FromPage(val file: File, val name: String?, val out: FileOutputStream, var size: Long = 0)

    private val fromPage = HashMap<String, FromPage>()

    /** [name] = nama dari halaman, kalau ada. */
    fun web(url: String, name: String?, disposition: String?, mime: String?, agent: String, cookies: CookieManager) {
        say("Unduhan dimulai")
        work {
            val temp = temp()
            try {
                var next = url
                var hops = 0
                while (true) {
                    // Aturan yang sama dengan halaman: tidak pernah ke jaringan rumah atau tanpa https.
                    if (Native.ask("link", "url" to next, "popup" to true).optJSONObject("ok")?.optString("go") != "app") {
                        throw IOException("alamatnya tidak aman")
                    }
                    val connection = URL(next).openConnection() as HttpURLConnection
                    try {
                        connection.instanceFollowRedirects = false
                        connection.connectTimeout = 20_000
                        connection.readTimeout = 60_000
                        connection.setRequestProperty("User-Agent", agent)
                        connection.setRequestProperty("Accept-Encoding", "identity")
                        // Diambil ulang di setiap alamat: hanya cookie milik alamat itu.
                        cookies.getCookie(next)?.let { connection.setRequestProperty("Cookie", it) }
                        val code = connection.responseCode
                        if (code in setOf(301, 302, 303, 307, 308)) {
                            if (++hops > 10) throw IOException("terlalu sering dialihkan")
                            next = URL(URL(next), connection.getHeaderField("Location") ?: throw IOException("alamatnya hilang")).toString()
                            continue
                        }
                        if (code != 200) throw IOException("server menjawab $code")
                        val size = connection.inputStream.use { input -> temp.outputStream().use { input.copyTo(it) } }
                        val whole = connection.contentLengthLong
                        if (whole >= 0 && size != whole) throw IOException("koneksinya terputus")
                        save(
                            temp,
                            next,
                            nameIn(connection.getHeaderField("Content-Disposition") ?: disposition) ?: name,
                            connection.contentType ?: mime,
                        )
                        break
                    } finally {
                        connection.disconnect()
                    }
                }
            } finally {
                temp.delete()
            }
        }
    }

    /** Berkas yang isinya sudah ada di alamatnya sendiri (`data:`). */
    fun data(url: String, name: String?) = work {
        val head = url.substringBefore(',').removePrefix("data:")
        val body = url.substringAfter(',')
        val temp = temp()
        try {
            temp.writeBytes(
                if (head.endsWith(";base64")) Base64.decode(URLDecoder.decode(body.replace("+", "%2B"), "UTF-8"), Base64.DEFAULT)
                else URLDecoder.decode(body.replace("+", "%2B"), "ISO-8859-1").toByteArray(Charsets.ISO_8859_1)
            )
            save(temp, "", name, head.substringBefore(';'))
        } finally {
            temp.delete()
        }
    }

    /** Menyiapkan tempat untuk berkas buatan halaman. Hasil: tandanya. */
    fun expect(name: String?): String {
        val id = UUID.randomUUID().toString()
        val file = temp()
        fromPage[id] = FromPage(file, name, file.outputStream())
        return id
    }

    /** Satu potong dari `send.js`. Potongan berikutnya diminta setelah yang ini tersimpan. */
    fun piece(message: JSONObject, reply: JavaScriptReplyProxy) {
        val id = message.optString("id")
        val file = fromPage[id] ?: return
        val last = !message.has("piece")
        if (last) fromPage.remove(id)
        work(onError = { fromPage.remove(id); file.out.close(); file.file.delete() }) {
            if (!last) {
                val bytes = Base64.decode(message.getString("piece"), Base64.DEFAULT)
                file.out.write(bytes)
                file.size += bytes.size
                main.post { reply.postMessage(id) }
                return@work
            }
            file.out.close()
            try {
                if (!message.optBoolean("done") || message.optLong("size") != file.size) {
                    throw IOException("halamannya berhenti mengirim")
                }
                save(file.file, "", file.name, message.optString("type"))
            } finally {
                file.file.delete()
            }
        }
    }

    /** Halamannya ditutup: potongan sisanya tidak akan datang. */
    fun forgetPage() {
        for (file in fromPage.values) {
            file.out.close()
            file.file.delete()
        }
        if (fromPage.isNotEmpty()) say("Unduhan berhenti karena halamannya ditutup")
        fromPage.clear()
    }

    private fun temp(): File {
        val dir = File(app.cacheDir, "unduhan")
        dir.mkdirs()
        return File.createTempFile("unduhan", null, dir)
    }

    private fun work(onError: () -> Unit = {}, block: () -> Unit) = pool.execute {
        try {
            block()
        } catch (e: Exception) {
            val reason = (e as? IOException)?.message ?: "ada yang salah"
            main.post {
                onError()
                say("Unduhan gagal: $reason")
            }
        }
    }

    private fun save(temp: File, url: String, suggested: String?, mime: String?) {
        val head = temp.inputStream().use { input -> ByteArray(4096).let { it.copyOf(maxOf(0, input.read(it))) } }
        val name = Native.ask(
            "fileName",
            "url" to url,
            "suggested" to suggested,
            "mime" to mime,
            "head" to JSONArray(head.map { it.toInt() and 0xff }),
        ).getString("ok")
        // Jenis yang cocok dengan namanya, supaya Android tidak menambah akhiran kedua.
        val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
        val resolver = app.contentResolver
        val target = resolver.insert(
            MediaStore.Downloads.EXTERNAL_CONTENT_URI,
            ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, name)
                put(MediaStore.Downloads.MIME_TYPE, type ?: "application/octet-stream")
                put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
                put(MediaStore.Downloads.IS_PENDING, 1)
            },
        ) ?: throw IOException("folder Unduhan tidak bisa dipakai")
        try {
            val out = resolver.openOutputStream(target) ?: throw IOException("folder Unduhan tidak bisa dipakai")
            out.use { temp.inputStream().use { input -> input.copyTo(it) } }
            resolver.update(target, ContentValues().apply { put(MediaStore.Downloads.IS_PENDING, 0) }, null, null)
        } catch (e: Exception) {
            resolver.delete(target, null, null)
            throw e
        }
        main.post { say("Unduhan selesai: $name") }
    }

    private fun nameIn(disposition: String?): String? {
        val text = disposition ?: return null
        Regex("""filename\*\s*=\s*UTF-8'[^']*'([^;]+)""", RegexOption.IGNORE_CASE).find(text)?.let {
            return runCatching { URLDecoder.decode(it.groupValues[1].trim().replace("+", "%2B"), "UTF-8") }.getOrNull()
        }
        val plain = Regex("""filename\s*=\s*(?:"([^"]+)"|([^;]+))""", RegexOption.IGNORE_CASE).find(text) ?: return null
        return plain.groupValues[1].ifEmpty { plain.groupValues[2] }.trim()
    }

    companion object {
        /** Satu antrean: potongan berkas tersimpan berurutan dan HP tidak dibebani. */
        private val pool = Executors.newSingleThreadExecutor()

        /** Sisa unduhan yang terputus saat aplikasi dimatikan. */
        fun cleanUp(context: Context) {
            val dir = File(context.applicationContext.cacheDir, "unduhan")
            pool.execute { dir.deleteRecursively() }
        }
    }
}
