package io.clipdrop.app.updater

import android.content.Context
import android.content.Intent
import androidx.core.content.FileProvider
import io.clipdrop.app.BuildConfig
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

data class UpdateInfo(
    val version: String,
    val downloadUrl: String
)

object AppUpdater {
    private const val LATEST_API =
        "https://api.github.com/repos/Ryo-Eurofighter/ClipDrop/releases/latest"

    private fun parseVersion(v: String): Triple<Int, Int, Int> {
        val parts = v.trim().trimStart('v', 'V').split('.').map { it.toIntOrNull() ?: 0 }
        return Triple(
            parts.getOrElse(0) { 0 },
            parts.getOrElse(1) { 0 },
            parts.getOrElse(2) { 0 }
        )
    }

    private fun isNewer(remote: String, current: String): Boolean {
        val r = parseVersion(remote)
        val c = parseVersion(current)
        if (r.first != c.first) return r.first > c.first
        if (r.second != c.second) return r.second > c.second
        return r.third > c.third
    }

    fun checkForUpdate(): Result<UpdateInfo?> = runCatching {
        val conn = (URL(LATEST_API).openConnection() as HttpURLConnection).apply {
            connectTimeout = 8000
            readTimeout = 10000
            setRequestProperty("Accept", "application/vnd.github+json")
            setRequestProperty("User-Agent", "ClipDrop-Android")
        }
        val body = conn.inputStream.bufferedReader().use { it.readText() }
        conn.disconnect()

        val json = JSONObject(body)
        val tag = json.optString("tag_name", "")
        if (!isNewer(tag, BuildConfig.VERSION_NAME)) return@runCatching null

        val assets = json.optJSONArray("assets") ?: return@runCatching null
        for (i in 0 until assets.length()) {
            val a = assets.getJSONObject(i)
            val name = a.optString("name", "")
            if (name.equals("clipdrop-android.apk", ignoreCase = true)) {
                val url = a.optString("browser_download_url", "")
                if (url.isNotBlank()) {
                    return@runCatching UpdateInfo(
                        version = tag.trimStart('v', 'V'),
                        downloadUrl = url
                    )
                }
            }
        }
        null
    }

    fun downloadAndInstall(context: Context, info: UpdateInfo): Result<Unit> = runCatching {
        val dir = File(context.cacheDir, "updates").apply { mkdirs() }
        val apkFile = File(dir, "clipdrop-android.apk")

        val conn = (URL(info.downloadUrl).openConnection() as HttpURLConnection).apply {
            instanceFollowRedirects = true
            connectTimeout = 10000
            readTimeout = 120000
            setRequestProperty("User-Agent", "ClipDrop-Android")
        }
        conn.inputStream.use { input ->
            apkFile.outputStream().use { out ->
                input.copyTo(out, bufferSize = 64 * 1024)
            }
        }
        conn.disconnect()

        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            apkFile
        )
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(intent)
    }
}
