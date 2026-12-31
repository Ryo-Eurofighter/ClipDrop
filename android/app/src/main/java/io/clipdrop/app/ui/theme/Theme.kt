package io.clipdrop.app.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Muted graphite palette matching the Windows desktop app
val BgDark = Color(0xFF18191C)
val SurfaceDark = Color(0xFF202226)
val SurfaceVariantDark = Color(0xFF141518)
val BorderDark = Color(0xFF2D3036)
val AccentRed = Color(0xFF4F8CFF) // calm steel-blue primary accent
val OkGreen = Color(0xFF3FB980)
val DangerRed = Color(0xFFDC6060)
val TextPrimary = Color(0xFFE6E8EC)
val TextMuted = Color(0xFF9096A2)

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
