package com.minidrop.app.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

enum class ThemeMode(val key: String) {
    DARK("dark"),
    LIGHT("light"),
    SYSTEM("system");

    companion object {
        fun fromKey(key: String?): ThemeMode =
            entries.firstOrNull { it.key == key } ?: DARK
    }
}

@Immutable
data class ShadcnColors(
    val background: Color,
    val foreground: Color,
    val card: Color,
    val popover: Color,
    val primary: Color,
    val primaryForeground: Color,
    val secondary: Color,
    val secondaryForeground: Color,
    val muted: Color,
    val mutedForeground: Color,
    val accent: Color,
    val destructive: Color,
    val destructiveForeground: Color,
    val border: Color,
    val input: Color,
    val ring: Color,
    val outgoingBubble: Color,
    val outgoingForeground: Color,
    val outgoingBorder: Color,
    val incomingBubble: Color,
    val incomingForeground: Color,
    val success: Color,
    val successBg: Color,
    val warning: Color,
    val warningBg: Color
)

val DarkShadcnColors = ShadcnColors(
    background = Color(0xFF09090B),
    foreground = Color(0xFFFAFAFA),
    card = Color(0xFF0E0E11),
    popover = Color(0xFF09090B),
    primary = Color(0xFFFAFAFA),
    primaryForeground = Color(0xFF18181B),
    secondary = Color(0xFF27272A),
    secondaryForeground = Color(0xFFFAFAFA),
    muted = Color(0xFF18181B),
    mutedForeground = Color(0xFFA1A1AA),
    accent = Color(0xFF27272A),
    destructive = Color(0xFFDC2626),
    destructiveForeground = Color(0xFFFAFAFA),
    border = Color(0xFF27272A),
    input = Color(0xFF27272A),
    ring = Color(0xFFD4D4D8),
    outgoingBubble = Color(0xFF27272A),
    outgoingForeground = Color(0xFFFAFAFA),
    outgoingBorder = Color(0xFF3F3F46),
    incomingBubble = Color(0xFF111114),
    incomingForeground = Color(0xFFFAFAFA),
    success = Color(0xFF22C55E),
    successBg = Color(0xFF052E16),
    warning = Color(0xFFF59E0B),
    warningBg = Color(0xFF451A03)
)

val LightShadcnColors = ShadcnColors(
    background = Color(0xFFFFFFFF),
    foreground = Color(0xFF09090B),
    card = Color(0xFFFFFFFF),
    popover = Color(0xFFFFFFFF),
    primary = Color(0xFF18181B),
    primaryForeground = Color(0xFFFAFAFA),
    secondary = Color(0xFFF4F4F5),
    secondaryForeground = Color(0xFF18181B),
    muted = Color(0xFFF4F4F5),
    mutedForeground = Color(0xFF71717A),
    accent = Color(0xFFF4F4F5),
    destructive = Color(0xFFEF4444),
    destructiveForeground = Color(0xFFFAFAFA),
    border = Color(0xFFE4E4E7),
    input = Color(0xFFE4E4E7),
    ring = Color(0xFF18181B),
    outgoingBubble = Color(0xFF18181B),
    outgoingForeground = Color(0xFFFAFAFA),
    outgoingBorder = Color(0xFF18181B),
    incomingBubble = Color(0xFFFFFFFF),
    incomingForeground = Color(0xFF09090B),
    success = Color(0xFF16A34A),
    successBg = Color(0xFFDCFCE7),
    warning = Color(0xFFD97706),
    warningBg = Color(0xFFFEF3C7)
)

val LocalShadcnColors = staticCompositionLocalOf { DarkShadcnColors }

object ShadcnTheme {
    val colors: ShadcnColors
        @Composable
        @ReadOnlyComposable
        get() = LocalShadcnColors.current
}

@Composable
fun ShadcnTheme(
    darkTheme: Boolean,
    content: @Composable () -> Unit
) {
    val colors = if (darkTheme) DarkShadcnColors else LightShadcnColors
    val materialScheme = if (darkTheme) {
        darkColorScheme(
            primary = colors.primary,
            onPrimary = colors.primaryForeground,
            secondary = colors.secondary,
            onSecondary = colors.secondaryForeground,
            background = colors.background,
            onBackground = colors.foreground,
            surface = colors.card,
            onSurface = colors.foreground,
            surfaceVariant = colors.muted,
            onSurfaceVariant = colors.mutedForeground,
            outline = colors.border,
            error = colors.destructive,
            onError = colors.destructiveForeground
        )
    } else {
        lightColorScheme(
            primary = colors.primary,
            onPrimary = colors.primaryForeground,
            secondary = colors.secondary,
            onSecondary = colors.secondaryForeground,
            background = colors.background,
            onBackground = colors.foreground,
            surface = colors.card,
            onSurface = colors.foreground,
            surfaceVariant = colors.muted,
            onSurfaceVariant = colors.mutedForeground,
            outline = colors.border,
            error = colors.destructive,
            onError = colors.destructiveForeground
        )
    }

    CompositionLocalProvider(LocalShadcnColors provides colors) {
        MaterialTheme(
            colorScheme = materialScheme,
            content = content
        )
    }
}
