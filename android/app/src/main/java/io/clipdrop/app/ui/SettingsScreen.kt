package io.clipdrop.app.ui

import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.BatteryChargingFull
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import io.clipdrop.app.BuildConfig
import io.clipdrop.app.updater.AppUpdater
import io.clipdrop.app.updater.UpdateInfo
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.clipdrop.app.data.SettingsStore
import io.clipdrop.app.ui.theme.AccentRed
import io.clipdrop.app.ui.theme.BorderDark
import io.clipdrop.app.ui.theme.OkGreen
import io.clipdrop.app.ui.theme.SurfaceDark
import io.clipdrop.app.ui.theme.SurfaceVariantDark
import io.clipdrop.app.ui.theme.TextMuted
import io.clipdrop.app.ui.theme.TextPrimary
import java.net.Inet4Address
import java.net.NetworkInterface

@Composable
fun SettingsScreen(
    settings: SettingsStore,
    isRunning: Boolean,
    lang: String,
    onChangeLang: (String) -> Unit,
    onToggleService: (Boolean) -> Unit
) {
    val isRu = lang == "ru"
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var pin by remember { mutableStateOf(settings.pin) }
    var deviceName by remember { mutableStateOf(settings.deviceName) }
    var portText by remember { mutableStateOf(settings.port.toString()) }
    var checkingUpdate by remember { mutableStateOf(false) }
    var downloadingUpdate by remember { mutableStateOf(false) }
    var updateInfo by remember { mutableStateOf<UpdateInfo?>(null) }
    var updateStatus by remember { mutableStateOf<String?>(null) }
    val ips = remember { getLocalIpv4Addresses() }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        Text(
            text = if (isRu) "Подключение ПК" else "Connect PC",
            fontSize = 22.sp,
            fontWeight = FontWeight.Bold,
            color = TextPrimary
        )

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (lang == "en") {
                Button(
                    onClick = { onChangeLang("en") },
                    colors = ButtonDefaults.buttonColors(containerColor = AccentRed)
                ) { Text("English") }
                OutlinedButton(onClick = { onChangeLang("ru") }) { Text("Русский") }
            } else {
                OutlinedButton(onClick = { onChangeLang("en") }) { Text("English") }
                Button(
                    onClick = { onChangeLang("ru") },
                    colors = ButtonDefaults.buttonColors(containerColor = AccentRed)
                ) { Text("Русский") }
            }
        }

        // Service card
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .border(1.dp, BorderDark, RoundedCornerShape(8.dp))
                .padding(16.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(
                        modifier = Modifier
                            .size(10.dp)
                            .clip(CircleShape)
                            .background(if (isRunning) OkGreen else TextMuted)
                    )
                    Spacer(Modifier.width(10.dp))
                    Column {
                        Text(
                            text = if (isRunning) {
                                if (isRu) "Приём включён" else "Receiver Active"
                            } else {
                                if (isRu) "Приём остановлен" else "Receiver Stopped"
                            },
                            fontWeight = FontWeight.SemiBold,
                            color = TextPrimary
                        )
                        Text(
                            text = if (isRu) "Сохраняет в DCIM/ClipDrop" else "Saves straight to DCIM/ClipDrop",
                            fontSize = 12.sp,
                            color = TextMuted
                        )
                    }
                }
                Switch(
                    checked = isRunning,
                    onCheckedChange = onToggleService,
                    colors = SwitchDefaults.colors(
                        checkedThumbColor = TextPrimary,
                        checkedTrackColor = OkGreen
                    )
                )
            }
        }

        // Pairing info card
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .border(1.dp, BorderDark, RoundedCornerShape(8.dp))
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Text(
                text = if (isRu) "Данные для подключения" else "Pairing details",
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                color = TextMuted
            )

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(SurfaceVariantDark)
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column {
                    Text("6-Digit PIN", fontSize = 11.sp, color = TextMuted)
                    Text(
                        text = pin,
                        fontSize = 28.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        letterSpacing = 4.sp,
                        color = AccentRed
                    )
                }
                IconButton(onClick = { pin = settings.regeneratePin() }) {
                    Icon(
                        Icons.Default.Refresh,
                        contentDescription = "New PIN",
                        tint = TextPrimary
                    )
                }
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(SurfaceVariantDark)
                    .padding(12.dp)
            ) {
                Text("Local IP Address", fontSize = 11.sp, color = TextMuted)
                if (ips.isEmpty()) {
                    Text("Connect to Wi-Fi or VPN", color = TextPrimary, fontSize = 14.sp)
                } else {
                    ips.forEach { ip ->
                        Text(
                            text = "$ip:${settings.port}",
                            fontFamily = FontFamily.Monospace,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = TextPrimary
                        )
                    }
                }
            }
        }

        // Device customization
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .border(1.dp, BorderDark, RoundedCornerShape(8.dp))
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Text(
                text = if (isRu) "Настройки устройства" else "Device settings",
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                color = TextMuted
            )
            OutlinedTextField(
                value = deviceName,
                onValueChange = { deviceName = it },
                label = { Text(if (isRu) "Имя устройства" else "Device name") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth()
            )
            OutlinedTextField(
                value = portText,
                onValueChange = { portText = it.filter { ch -> ch.isDigit() } },
                label = { Text(if (isRu) "Порт приёма (48765)" else "Receiver port (default 48765)") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth()
            )
            Button(
                onClick = {
                    settings.deviceName = deviceName
                    portText.toIntOrNull()?.takeIf { it in 1024..65535 }?.let {
                        settings.port = it
                    }
                    if (isRunning) {
                        onToggleService(false)
                        onToggleService(true)
                    }
                },
                colors = ButtonDefaults.buttonColors(containerColor = AccentRed),
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(if (isRu) "Сохранить и перезапустить" else "Save & Restart Receiver", fontWeight = FontWeight.SemiBold)
            }
        }

        // Updates card
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .border(1.dp, BorderDark, RoundedCornerShape(8.dp))
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text(
                text = if (isRu) "Обновления (v${BuildConfig.VERSION_NAME})" else "Updates (v${BuildConfig.VERSION_NAME})",
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                color = TextMuted
            )
            OutlinedButton(
                enabled = !checkingUpdate && !downloadingUpdate,
                onClick = {
                    checkingUpdate = true
                    updateStatus = if (isRu) "Проверяю..." else "Checking..."
                    scope.launch {
                        val res = withContext(Dispatchers.IO) { AppUpdater.checkForUpdate() }
                        checkingUpdate = false
                        res.onSuccess { info ->
                            updateInfo = info
                            updateStatus = if (info != null) {
                                if (isRu) "Доступна версия v${info.version}" else "Update available: v${info.version}"
                            } else {
                                if (isRu) "Установлена последняя версия" else "You're on the latest version"
                            }
                        }.onFailure { err ->
                            updateStatus = err.message ?: "Error"
                        }
                    }
                },
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(if (isRu) "Проверить обновления" else "Check for updates")
            }
            updateInfo?.let { info ->
                Button(
                    enabled = !downloadingUpdate,
                    onClick = {
                        downloadingUpdate = true
                        updateStatus = if (isRu) "Скачиваю v${info.version}..." else "Downloading v${info.version}..."
                        scope.launch {
                            val res = withContext(Dispatchers.IO) {
                                AppUpdater.downloadAndInstall(context, info)
                            }
                            downloadingUpdate = false
                            res.onFailure { err ->
                                updateStatus = err.message ?: "Download failed"
                            }
                        }
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = AccentRed),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text(
                        if (isRu) "Скачать и установить v${info.version}"
                        else "Download & install v${info.version}",
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
            updateStatus?.let { msg ->
                Text(text = msg, fontSize = 12.sp, color = TextMuted)
            }
        }

        // Battery hint
        OutlinedButton(
            onClick = {
                context.startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
            },
            modifier = Modifier.fillMaxWidth()
        ) {
            Icon(Icons.Default.BatteryChargingFull, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
            Text(if (isRu) "Настройки оптимизации батареи" else "Battery optimization settings")
        }

        Spacer(Modifier.height(16.dp))
    }
}

private fun getLocalIpv4Addresses(): List<String> {
    return runCatching {
        NetworkInterface.getNetworkInterfaces().toList()
            .filter { it.isUp && !it.isLoopback }
            .flatMap { it.inetAddresses.toList() }
            .filterIsInstance<Inet4Address>()
            .filter { !it.isLoopbackAddress }
            .mapNotNull { it.hostAddress }
            .distinct()
    }.getOrDefault(emptyList())
}
