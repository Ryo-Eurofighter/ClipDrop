package io.clipdrop.app.network

import android.content.Context
import android.net.wifi.WifiManager
import io.clipdrop.app.data.SettingsStore
import org.json.JSONObject
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetSocketAddress
import java.util.concurrent.atomic.AtomicBoolean

class DiscoveryResponder(
    private val context: Context,
    private val settings: SettingsStore
) {
    private val running = AtomicBoolean(false)
    private var socket: DatagramSocket? = null
    private var multicastLock: WifiManager.MulticastLock? = null

    fun start() {
        if (!running.compareAndSet(false, true)) return

        runCatching {
            val wm = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
            multicastLock = wm?.createMulticastLock("clipdrop_discovery")?.apply {
                setReferenceCounted(false)
                acquire()
            }
        }

        Thread {
            try {
                val sock = DatagramSocket(null).apply {
                    reuseAddress = true
                    broadcast = true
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
                releaseLock()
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
        releaseLock()
    }

    private fun releaseLock() {
        runCatching {
            if (multicastLock?.isHeld == true) {
                multicastLock?.release()
            }
        }
        multicastLock = null
    }

    companion object {
        const val DISCOVERY_PORT = 48766
    }
}
