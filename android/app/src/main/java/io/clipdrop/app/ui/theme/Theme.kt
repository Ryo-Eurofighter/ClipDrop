package io.clipdrop.app.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

val BgDark = Color(0xFF0A0A0C)
val SurfaceDark = Color(0xFF131318)
val SurfaceVariantDark = Color(0xFF1C1C24)
val BorderDark = Color(0xFF282834)
val AccentRed = Color(0xFFEF4444)
val OkGreen = Color(0xFF22C55E)
val TextPrimary = Color(0xFFF3F3F7)
val TextMuted = Color(0xFF8B8B99)

private val ClipDropColors = darkColorScheme(
    primary = AccentRed,
    onPrimary = Color.White,
    background = BgDark,
    onBackground = TextPrimary,
    surface = SurfaceDark,
    onSurface = TextPrimary,
    surfaceVariant = SurfaceVariantDark,
    onSurfaceVariant = TextMuted,
    outline = BorderDark
)

@Composable
fun ClipDropTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = ClipDropColors,
        content = content
    )
}
