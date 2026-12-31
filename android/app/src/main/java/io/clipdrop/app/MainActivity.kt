package io.clipdrop.app

import android.Manifest
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PhotoLibrary
import androidx.compose.material.icons.filled.Wifi
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.clipdrop.app.data.ClipItem
import io.clipdrop.app.data.MediaRepository
import io.clipdrop.app.data.SettingsStore
import io.clipdrop.app.service.ClipDropService
import io.clipdrop.app.ui.GalleryScreen
import io.clipdrop.app.ui.SettingsScreen
import io.clipdrop.app.ui.ViewerScreen
import io.clipdrop.app.ui.theme.BgDark
import io.clipdrop.app.ui.theme.ClipDropTheme
import io.clipdrop.app.ui.theme.SurfaceDark
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

class MainActivity : ComponentActivity() {
    private val permissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()
    ) {
        MediaRepository.notifyChanged()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        requestAppPermissions()

        val settings = SettingsStore(this)
        ClipDropService.start(this)

        setContent {
            ClipDropTheme {
                var selectedTab by remember { mutableIntStateOf(0) }
                var openClip by remember { mutableStateOf<ClipItem?>(null) }
                var clips by remember { mutableStateOf<List<ClipItem>>(emptyList()) }
                var lang by remember { mutableStateOf(settings.language) }
                val isRu = lang == "ru"

                val mediaVersion by MediaRepository.mediaVersion.collectAsState()
                val isRunning by ClipDropService.isRunning.collectAsState()

                LaunchedEffect(mediaVersion) {
                    clips = withContext(Dispatchers.IO) {
                        MediaRepository.listClips(this@MainActivity)
                    }
                }

                if (openClip != null) {
                    ViewerScreen(
                        item = openClip!!,
                        onBack = { openClip = null },
                        onDelete = { item ->
                            MediaRepository.deleteClip(this@MainActivity, item)
                            openClip = null
                        }
                    )
                } else {
                    Scaffold(
                        containerColor = BgDark,
                        bottomBar = {
                            NavigationBar(containerColor = SurfaceDark) {
                                NavigationBarItem(
                                    selected = selectedTab == 0,
                                    onClick = { selectedTab = 0 },
                                    icon = { Icon(Icons.Default.PhotoLibrary, contentDescription = null) },
                                    label = { Text(if (isRu) "Галерея" else "Gallery") }
                                )
                                NavigationBarItem(
                                    selected = selectedTab == 1,
                                    onClick = { selectedTab = 1 },
                                    icon = { Icon(Icons.Default.Wifi, contentDescription = null) },
                                    label = { Text(if (isRu) "Связь" else "Connect") }
                                )
                            }
                        }
                    ) { innerPadding ->
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .padding(innerPadding)
                        ) {
                            when (selectedTab) {
                                0 -> GalleryScreen(
                                    clips = clips,
                                    lang = lang,
                                    onRefresh = { MediaRepository.notifyChanged() },
                                    onOpenClip = { openClip = it },
                                    onClearAll = { MediaRepository.deleteAll(this@MainActivity) }
                                )
                                1 -> SettingsScreen(
                                    settings = settings,
                                    isRunning = isRunning,
                                    lang = lang,
                                    onChangeLang = { next ->
                                        settings.language = next
                                        lang = next
                                    },
                                    onToggleService = { enable ->
                                        if (enable) ClipDropService.start(this@MainActivity)
                                        else ClipDropService.stop(this@MainActivity)
                                    }
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    private fun requestAppPermissions() {
        val perms = mutableListOf<String>()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            perms.add(Manifest.permission.POST_NOTIFICATIONS)
            perms.add(Manifest.permission.READ_MEDIA_IMAGES)
            perms.add(Manifest.permission.READ_MEDIA_VIDEO)
        } else {
            perms.add(Manifest.permission.READ_EXTERNAL_STORAGE)
        }
        permissionLauncher.launch(perms.toTypedArray())
    }
}
