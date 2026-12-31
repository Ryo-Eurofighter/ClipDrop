package io.clipdrop.app.network

import android.content.Context
import io.clipdrop.app.data.MediaRepository
import io.clipdrop.app.data.SettingsStore
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.InputStream
import java.io.OutputStream
import java.net.ServerSocket
import java.net.Socket
import java.net.URLDecoder
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

class HttpReceiver(
    private val context: Context,
    private val settings: SettingsStore,
    private val onClipReceived: (filename: String, bytes: Long) -> Unit
) {
    private val running = AtomicBoolean(false)
    private var serverSocket: ServerSocket? = null
    private val pool = Executors.newCachedThreadPool()

    fun start() {
        if (!running.compareAndSet(false, true)) return
        Thread {
            try {
                val ss = ServerSocket(settings.port).apply {
                    reuseAddress = true
                }
                serverSocket = ss
                while (running.get()) {
                    val client = ss.accept()
                    pool.execute { handleClient(client) }
                }
            } catch (_: Throwable) {
                // Closed on stop()
            } finally {
                running.set(false)
            }
        }.apply {
            isDaemon = true
            name = "ClipDrop-HttpServer"
            start()
        }
    }

    fun stop() {
        running.set(false)
        runCatching { serverSocket?.close() }
        serverSocket = null
    }

    private fun handleClient(socket: Socket) {
        socket.use { s ->
            s.soTimeout = 300_000
            val input = BufferedInputStream(s.getInputStream(), 64 * 1024)
            val output = s.getOutputStream()

            val requestLine = readAsciiLine(input) ?: return
            val parts = requestLine.split(" ")
            if (parts.size < 2) return
            val method = parts[0].uppercase()
            val path = parts[1].substringBefore("?")

            val headers = mutableMapOf<String, String>()
            while (true) {
                val line = readAsciiLine(input) ?: break
                if (line.isEmpty()) break
                val colon = line.indexOf(':')
                if (colon > 0) {
                    val k = line.substring(0, colon).trim().lowercase()
                    val v = line.substring(colon + 1).trim()
                    headers[k] = v
                }
            }

            when {
                method == "GET" && path == "/api/v1/ping" -> {
                    val body = JSONObject().apply {
                        put("app", "ClipDrop")
                        put("version", 1)
                        put("name", settings.deviceName)
                        put("device_id", settings.deviceId)
                    }.toString()
                    writeJson(output, 200, "OK", body)
                }

                method == "POST" && path == "/api/v1/upload" -> {
                    handleUpload(headers, input, output)
                }

                else -> {
                    writeJson(output, 404, "Not Found", """{"ok":false,"error":"Not found"}""")
                }
            }
        }
    }

    private fun handleUpload(
        headers: Map<String, String>,
        input: InputStream,
        output: OutputStream
    ) {
        val providedPin = headers["x-clipdrop-pin"] ?: ""
        if (providedPin != settings.pin) {
            writeJson(output, 401, "Unauthorized", """{"ok":false,"error":"Invalid PIN"}""")
            return
        }

        val rawName = headers["x-clipdrop-filename"] ?: ""
        val filename = runCatching {
            URLDecoder.decode(rawName, "UTF-8")
        }.getOrDefault(rawName)

        if (filename.isBlank() || !MediaRepository.isSupportedFilename(filename)) {
            writeJson(output, 400, "Bad Request", """{"ok":false,"error":"Unsupported filename"}""")
            return
        }

        val contentLength = headers["content-length"]?.toLongOrNull()
        if (contentLength == null || contentLength <= 0) {
            writeJson(output, 400, "Bad Request", """{"ok":false,"error":"Missing Content-Length"}""")
            return
        }

        val mime = headers["content-type"] ?: "application/octet-stream"
        try {
            val (_, written) = MediaRepository.saveIncomingStream(
                context = context,
                filename = filename,
                mimeType = mime,
                input = input,
                expectedLength = contentLength
            )
            onClipReceived(filename, written)
            val body = JSONObject().apply {
                put("ok", true)
                put("filename", filename)
                put("bytes", written)
            }.toString()
            writeJson(output, 200, "OK", body)
        } catch (t: Throwable) {
            val body = JSONObject().apply {
                put("ok", false)
                put("error", t.message ?: "Storage error")
            }.toString()
            writeJson(output, 500, "Internal Server Error", body)
        }
    }

    private fun readAsciiLine(input: InputStream): String? {
        val sb = StringBuilder()
        while (true) {
            val b = input.read()
            if (b == -1) {
                return if (sb.isEmpty()) null else sb.toString()
            }
            if (b == '\n'.code) {
                if (sb.isNotEmpty() && sb[sb.length - 1] == '\r') {
                    sb.deleteCharAt(sb.length - 1)
                }
                return sb.toString()
            }
            if (sb.length < 8192) {
                sb.append(b.toChar())
            }
        }
    }

    private fun writeJson(output: OutputStream, status: Int, reason: String, json: String) {
        val bytes = json.toByteArray(Charsets.UTF_8)
        val headers = buildString {
            append("HTTP/1.1 $status $reason\r\n")
            append("Content-Type: application/json; charset=utf-8\r\n")
            append("Content-Length: ${bytes.size}\r\n")
            append("Connection: close\r\n\r\n")
        }.toByteArray(Charsets.US_ASCII)
        output.write(headers)
        output.write(bytes)
        output.flush()
    }
}
