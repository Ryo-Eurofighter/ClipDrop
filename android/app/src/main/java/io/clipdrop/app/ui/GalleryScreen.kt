package io.clipdrop.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DeleteSweep
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import io.clipdrop.app.data.ClipItem
import io.clipdrop.app.ui.theme.AccentRed
import io.clipdrop.app.ui.theme.DangerRed
import io.clipdrop.app.ui.theme.SurfaceDark
import io.clipdrop.app.ui.theme.SurfaceVariantDark
import io.clipdrop.app.ui.theme.TextMuted
import io.clipdrop.app.ui.theme.TextPrimary

enum class MediaFilter(val label: String) {
    ALL("All"),
    VIDEOS("Videos"),
    PHOTOS("Photos")
}

@Composable
fun GalleryScreen(
    clips: List<ClipItem>,
    lang: String,
    onRefresh: () -> Unit,
    onOpenClip: (ClipItem) -> Unit,
    onClearAll: () -> Unit
) {
    val isRu = lang == "ru"
    var filter by remember { mutableStateOf(MediaFilter.ALL) }
    var showConfirmClear by remember { mutableStateOf(false) }

    val filtered = remember(clips, filter) {
        when (filter) {
            MediaFilter.ALL -> clips
            MediaFilter.VIDEOS -> clips.filter { it.isVideo }
            MediaFilter.PHOTOS -> clips.filter { !it.isVideo }
        }
    }

    val totalBytes = remember(clips) { clips.sumOf { it.sizeBytes } }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Column {
                Text(
                    text = "DCIM/ClipDrop",
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.Bold,
                    color = TextPrimary
                )
                Text(
                    text = if (isRu) "${clips.size} файлов · ${formatSize(totalBytes)}" else "${clips.size} items · ${formatSize(totalBytes)}",
                    fontSize = 12.sp,
                    color = TextMuted
                )
            }
            Row {
                IconButton(onClick = onRefresh) {
                    Icon(Icons.Default.Refresh, contentDescription = "Refresh", tint = TextPrimary)
                }
                if (clips.isNotEmpty()) {
                    IconButton(onClick = { showConfirmClear = true }) {
                        Icon(
                            Icons.Default.DeleteSweep,
                            contentDescription = "Clear all",
                            tint = DangerRed
                        )
                    }
                }
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            MediaFilter.entries.forEach { f ->
                FilterChip(
                    selected = filter == f,
                    onClick = { filter = f },
                    label = {
                        Text(
                            when (f) {
                                MediaFilter.ALL -> if (isRu) "Все" else "All"
                                MediaFilter.VIDEOS -> if (isRu) "Видео" else "Videos"
                                MediaFilter.PHOTOS -> if (isRu) "Фото" else "Photos"
                            }
                        )
                    },
                    colors = FilterChipDefaults.filterChipColors(
                        selectedContainerColor = AccentRed.copy(alpha = 0.2f),
                        selectedLabelColor = AccentRed,
                        containerColor = SurfaceDark,
                        labelColor = TextMuted
                    )
                )
            }
        }

        Spacer(Modifier.height(10.dp))

        if (filtered.isEmpty()) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(32.dp),
                contentAlignment = Alignment.Center
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        text = if (isRu) "Пока пусто" else "No clips yet",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = TextPrimary
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = if (isRu) "Включи приём на вкладке «Связь» и отправь клип с ПК." else "Turn on Receiver in the Connect tab and send a clip from ClipDrop on Windows.",
                        fontSize = 13.sp,
                        color = TextMuted
                    )
                }
            }
        } else {
            LazyVerticalGrid(
                columns = GridCells.Fixed(3),
                contentPadding = PaddingValues(12.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier.fillMaxSize()
            ) {
                items(filtered, key = { "${it.isVideo}_${it.id}" }) { item ->
                    ClipTile(item = item, onClick = { onOpenClip(item) })
                }
            }
        }
    }

    if (showConfirmClear) {
        AlertDialog(
            onDismissRequest = { showConfirmClear = false },
            containerColor = SurfaceVariantDark,
            title = { Text(if (isRu) "Очистить DCIM/ClipDrop?" else "Clear DCIM/ClipDrop?", color = TextPrimary) },
            text = {
                Text(
                    if (isRu) "Удалить все ${clips.size} файлов (${formatSize(totalBytes)}) с телефона?"
                    else "This deletes all ${clips.size} received clips and screenshots (${formatSize(totalBytes)}) from your phone.",
                    color = TextMuted
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showConfirmClear = false
                        onClearAll()
                    }
                ) {
                    Text(if (isRu) "Удалить всё" else "Delete All", color = DangerRed, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showConfirmClear = false }) {
                    Text(if (isRu) "Отмена" else "Cancel", color = TextPrimary)
                }
            }
        )
    }
}

@Composable
private fun ClipTile(item: ClipItem, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .aspectRatio(1f)
            .clip(RoundedCornerShape(6.dp))
            .background(SurfaceDark)
            .clickable(onClick = onClick)
    ) {
        AsyncImage(
            model = item.uri,
            contentDescription = item.displayName,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize()
        )
        if (item.isVideo) {
            Row(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(6.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .background(Color.Black.copy(alpha = 0.65f))
                    .padding(horizontal = 5.dp, vertical = 2.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Icon(
                    Icons.Default.PlayArrow,
                    contentDescription = null,
                    tint = Color.White,
                    modifier = Modifier.size(12.dp)
                )
                if (item.durationMs > 0) {
                    Spacer(Modifier.width(2.dp))
                    Text(
                        text = formatDuration(item.durationMs),
                        fontSize = 10.sp,
                        color = Color.White,
                        fontWeight = FontWeight.Medium
                    )
                }
            }
        } else {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(6.dp)
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(Color.White.copy(alpha = 0.7f))
            )
        }
    }
}

private fun formatDuration(ms: Long): String {
    val totalSec = ms / 1000
    val m = totalSec / 60
    val s = totalSec % 60
    return String.format("%d:%02d", m, s)
}

fun formatSize(bytes: Long): String {
    if (bytes <= 0) return "0 MB"
    val kb = bytes / 1024.0
    if (kb < 1024) return String.format("%.0f KB", kb)
    val mb = kb / 1024.0
    if (mb < 1024) return String.format("%.1f MB", mb)
    return String.format("%.2f GB", mb / 1024.0)
}
