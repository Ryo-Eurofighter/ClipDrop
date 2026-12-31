package io.clipdrop.app.network

import io.clipdrop.app.data.SettingsStore
import org.json.JSONObject
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetSocketAddress
import java.util.concurrent.atomic.AtomicBoolean

class DiscoveryResponder(private val settings: SettingsStore) {
    private val running = AtomicBoolean(false)
    private var socket: DatagramSocket? = null
    private var thread: Thread? = null

    fun start() {
        if (!running.compareAndSet(false, true)) return
        thread = Thread {
            try {
                val sock = DatagramSocket(null).apply {
                    reuseAddress = true
                    bind(InetSocketAddress(DISCOVERY_PORT))
                }
                socket = sock
                val buf = ByteArray(2048)

                while (running.get()) {
                    val packet = DatagramPacket(buf, buf.size)
                    sock.receive(packet)
                    val msg = String(packet.data, 0, packet.length, Charsets.UTF_8)
                    val json = runCatching { JSONObject(msg) }.getOrNull() ?: continue
                    if (json.optString("type") == "clipdrop_discover") {
                        val reply = JSONObject().apply {
                            put("type", "clipdrop_device")
                            put("version", 1)
                            put("name", settings.deviceName)
                            put("port", settings.port)
                            put("device_id", settings.deviceId)
                        }.toString().toByteArray(Charsets.UTF_8)

                        val outPacket = DatagramPacket(
                            reply,
                            reply.size,
                            packet.address,
                            packet.port
                        )
                        sock.send(outPacket)
                    }
                }
            } catch (_: Throwable) {
                // Socket closed on stop()
            } finally {
                running.set(false)
            }
        }.apply {
            isDaemon = true
            name = "ClipDrop-Discovery"
            start()
        }
    }

    fun stop() {
        running.set(false)
        runCatching { socket?.close() }
        socket = null
        thread = null
    }

    companion object {
        const val DISCOVERY_PORT = 48766
    }
}
