package io.clipdrop.app.data

import android.content.Context
import android.os.Build
import java.util.UUID
import kotlin.random.Random

class SettingsStore(context: Context) {
    private val prefs = context.getSharedPreferences("clipdrop_settings", Context.MODE_PRIVATE)

    val deviceId: String
        get() {
            var id = prefs.getString("device_id", null)
            if (id.isNullOrBlank()) {
                id = UUID.randomUUID().toString()
                prefs.edit().putString("device_id", id).apply()
            }
            return id
        }

    var deviceName: String
        get() = prefs.getString("device_name", null)
            ?.takeIf { it.isNotBlank() }
            ?: "${Build.MANUFACTURER} ${Build.MODEL}".trim()
        set(value) = prefs.edit().putString("device_name", value.trim()).apply()

    var port: Int
        get() = prefs.getInt("port", 48765).let { if (it in 1024..65535) it else 48765 }
        set(value) = prefs.edit().putInt("port", value).apply()

    var pin: String
        get() {
            var p = prefs.getString("pin", null)
            if (p.isNullOrBlank()) {
                p = generatePin()
                prefs.edit().putString("pin", p).apply()
            }
            return p
        }
        set(value) = prefs.edit().putString("pin", value.trim()).apply()

    var language: String
        get() = prefs.getString("language", null)
            ?.takeIf { it == "en" || it == "ru" }
            ?: if (java.util.Locale.getDefault().language.lowercase().startsWith("ru")) "ru" else "en"
        set(value) = prefs.edit().putString("language", value).apply()

    fun regeneratePin(): String {
        val p = generatePin()
        pin = p
        return p
    }

    private fun generatePin(): String {
        return Random.nextInt(100000, 999999).toString()
    }
}
