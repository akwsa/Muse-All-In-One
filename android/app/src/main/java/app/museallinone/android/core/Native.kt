package app.museallinone.android.core

import org.json.JSONObject

/** Pintu ke kode Rust di `android/native`. Isinya dijelaskan di `phone.rs`. */
object Native {
    init {
        System.loadLibrary("museaio")
    }

    @JvmStatic
    external fun call(method: String, json: String): String

    /** Jawaban: `ok` atau `error`, dan mungkin `eval`, `changed`, `allowed`. */
    fun ask(method: String, vararg args: Pair<String, Any?>): JSONObject {
        val json = JSONObject().put("now", System.currentTimeMillis() / 1000)
        for ((name, value) in args) json.put(name, value ?: JSONObject.NULL)
        return JSONObject(call(method, json.toString()))
    }
}

fun JSONObject.textOrNull(name: String): String? = if (isNull(name)) null else getString(name)
