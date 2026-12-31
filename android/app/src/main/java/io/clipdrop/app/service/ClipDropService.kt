package io.clipdrop.app.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.IBinder
import androidx.core.app.NotificationCompat
import io.clipdrop.app.MainActivity
import io.clipdrop.app.data.SettingsStore
import io.clipdrop.app.network.DiscoveryResponder
import io.clipdrop.app.network.HttpReceiver
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

class ClipDropService : Service() {
    private var receiver: HttpReceiver? = null
    private var discovery: DiscoveryResponder? = null

    override fun onCreate() {
        super.onCreate()
        createChannels()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopEverything()
            stopSelf()
            return START_NOT_STICKY
        }

        val settings = SettingsStore(this)
        startForeground(NOTIF_ID_SERVICE, buildServiceNotification(settings.port))

        if (receiver == null) {
            receiver = HttpReceiver(this, settings) { filename, bytes ->
                postClipReceivedNotification(filename, bytes)
            }.also { it.start() }
        }
        if (discovery == null) {
            discovery = DiscoveryResponder(this, settings).also { it.start() }
        }

        _isRunning.value = true
        return START_STICKY
    }

    override fun onDestroy() {
        stopEverything()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun stopEverything() {
        receiver?.stop()
        receiver = null
        discovery?.stop()
        discovery = null
        _isRunning.value = false
    }

    private fun createChannels() {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.createNotificationChannel(
            NotificationChannel(
                CHANNEL_SERVICE,
                "ClipDrop Receiver",
                NotificationManager.IMPORTANCE_LOW
            ).apply {
                description = "Keeps the local LAN receiver ready for incoming clips"
            }
        )
        nm.createNotificationChannel(
            NotificationChannel(
                CHANNEL_RECEIVED,
                "New Clips",
                NotificationManager.IMPORTANCE_DEFAULT
            ).apply {
                description = "Alerts when a new clip or screenshot arrives"
            }
        )
    }

    private fun buildServiceNotification(port: Int): Notification {
        val openIntent = Intent(this, MainActivity::class.java)
        val pendingOpen = PendingIntent.getActivity(
            this,
            0,
            openIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        return NotificationCompat.Builder(this, CHANNEL_SERVICE)
            .setSmallIcon(android.R.drawable.stat_sys_download_done)
            .setContentTitle("ClipDrop receiver active")
            .setContentText("Listening on port $port · saving to DCIM/ClipDrop")
            .setOngoing(true)
            .setContentIntent(pendingOpen)
            .build()
    }

    private fun postClipReceivedNotification(filename: String, bytes: Long) {
        val mb = String.format("%.1f MB", bytes / (1024.0 * 1024.0))
        val openIntent = Intent(this, MainActivity::class.java)
        val pendingOpen = PendingIntent.getActivity(
            this,
            1,
            openIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val notif = NotificationCompat.Builder(this, CHANNEL_RECEIVED)
            .setSmallIcon(android.R.drawable.stat_sys_download_done)
            .setContentTitle("New clip received")
            .setContentText("$filename ($mb)")
            .setAutoCancel(true)
            .setContentIntent(pendingOpen)
            .build()

        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.notify((System.currentTimeMillis() and 0x7FFF).toInt(), notif)
    }

    companion object {
        const val ACTION_START = "io.clipdrop.app.START"
        const val ACTION_STOP = "io.clipdrop.app.STOP"
        private const val CHANNEL_SERVICE = "clipdrop_service"
        private const val CHANNEL_RECEIVED = "clipdrop_received"
        private const val NOTIF_ID_SERVICE = 1001

        private val _isRunning = MutableStateFlow(false)
        val isRunning: StateFlow<Boolean> = _isRunning

        fun start(context: Context) {
            val intent = Intent(context, ClipDropService::class.java).apply { action = ACTION_START }
            context.startForegroundService(intent)
        }

        fun stop(context: Context) {
            val intent = Intent(context, ClipDropService::class.java).apply { action = ACTION_STOP }
            context.startService(intent)
        }
    }
}
