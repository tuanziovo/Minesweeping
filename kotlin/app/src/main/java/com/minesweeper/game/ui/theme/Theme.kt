package com.minesweeper.game.ui.theme

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import com.minesweeper.game.core.AppearanceMode
import com.minesweeper.game.core.McuColorScheme
import com.minesweeper.game.core.ThemeState

@Composable
fun MinesweeperTheme(
    themeState: ThemeState,
    content: @Composable () -> Unit,
) {
    val systemDark = isSystemInDarkTheme()
    val useDark = when (themeState.appearance) {
        AppearanceMode.AUTO -> systemDark
        AppearanceMode.LIGHT -> false
        AppearanceMode.DARK -> true
    }

    val context = LocalContext.current
    val customSeed = McuColorScheme.parseHexOrNull(themeState.customHex)
    val presetHex = THEME_PRESETS.find { it.id == themeState.preset }?.seedHex
    val isDefaultClassic = customSeed == null && themeState.preset == "default"
    val presetSeed = McuColorScheme.parseHexOrNull(presetHex) ?: 0xFF6750A4L

    val useDynamic = themeState.dynamicColor && isDefaultClassic && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S

    val scheme: ColorScheme = when {
        useDynamic -> {
            val dyn = if (useDark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
            if (useDark && themeState.amoled) {
                dyn.copy(
                    background = Color.Black,
                    surface = Color(0xFF0C0C0C),
                    surfaceVariant = Color(0xFF171717),
                )
            } else dyn
        }
        isDefaultClassic -> buildClassicPurpleScheme(useDark, themeState.amoled)
        customSeed != null -> buildMcuScheme(customSeed, useDark, themeState.amoled)
        else -> buildMcuScheme(presetSeed, useDark, themeState.amoled)
    }

    val appPalette = remember(scheme, useDark, themeState.amoled, isDefaultClassic) {
        when {
            isDefaultClassic && !useDynamic -> {
                if (useDark) buildDefaultDarkPalette(themeState.amoled)
                else buildDefaultLightPalette()
            }
            useDark && themeState.amoled -> buildDefaultDarkPalette(amoled = true)
            useDark -> buildDefaultDarkPalette(amoled = false).copy(
                s0 = scheme.surface,
                s1 = scheme.surfaceVariant,
                bg = scheme.background,
                hidden = scheme.surfaceVariant,
                open = scheme.surface,
                wrapBg = scheme.surfaceVariant,
            )
            else -> buildDefaultLightPalette().copy(
                s0 = scheme.surface,
                s1 = scheme.surfaceVariant,
                bg = scheme.background,
                hidden = scheme.surfaceVariant,
                open = scheme.surface,
                wrapBg = scheme.surfaceVariant,
            )
        }
    }

    CompositionLocalProvider(LocalAppPalette provides appPalette) {
        MaterialTheme(
            colorScheme = scheme,
            content = content,
        )
    }
}

private fun buildClassicPurpleScheme(dark: Boolean, amoled: Boolean): ColorScheme = if (dark) {
    val p = buildDefaultDarkPalette(amoled)
    darkColorScheme(
        primary = Color(0xFFD0BCFF),
        onPrimary = Color(0xFF381E72),
        primaryContainer = Color(0xFF4F378B),
        onPrimaryContainer = Color(0xFFEADDFF),
        secondary = Color(0xFFCCC2DC),
        secondaryContainer = Color(0xFF4A4458),
        surface = p.s1,
        surfaceVariant = p.s3,
        onSurface = Color(0xFFE6E1E5),
        background = p.bg,
        outline = Color(0xFF938F99),
        error = p.boom,
    )
} else {
    val p = buildDefaultLightPalette()
    lightColorScheme(
        primary = Color(0xFF6750A4),
        onPrimary = Color(0xFFFFFFFF),
        primaryContainer = Color(0xFFEADDFF),
        onPrimaryContainer = Color(0xFF21005D),
        secondary = Color(0xFF625B71),
        secondaryContainer = Color(0xFFE8DEF8),
        surface = p.s1,
        surfaceVariant = p.s3,
        onSurface = Color(0xFF332B38),
        background = p.bg,
        outline = Color(0xFF79747E),
        error = p.boom,
    )
}

private fun buildMcuScheme(seedArgb: Long, dark: Boolean, amoled: Boolean): ColorScheme {
    val tonal = McuColorScheme.generateTonalScheme(seedArgb, dark, amoled)
    return if (dark) {
        darkColorScheme(
            primary = Color(tonal.primaryArgb),
            onPrimary = Color(tonal.onPrimaryArgb),
            primaryContainer = Color(tonal.primaryContainerArgb),
            onPrimaryContainer = Color(tonal.onPrimaryContainerArgb),
            secondary = Color(tonal.secondaryArgb),
            secondaryContainer = Color(tonal.secondaryContainerArgb),
            surface = if (amoled) Color(0xFF0C0C0C) else Color(tonal.surfaceArgb),
            surfaceVariant = if (amoled) Color(0xFF171717) else Color(tonal.surfaceVariantArgb),
            onSurface = Color(tonal.onSurfaceArgb),
            background = if (amoled) Color.Black else Color(tonal.backgroundArgb),
            outline = Color(tonal.outlineArgb),
        )
    } else {
        lightColorScheme(
            primary = Color(tonal.primaryArgb),
            onPrimary = Color(tonal.onPrimaryArgb),
            primaryContainer = Color(tonal.primaryContainerArgb),
            onPrimaryContainer = Color(tonal.onPrimaryContainerArgb),
            secondary = Color(tonal.secondaryArgb),
            secondaryContainer = Color(tonal.secondaryContainerArgb),
            surface = Color(tonal.surfaceArgb),
            surfaceVariant = Color(tonal.surfaceVariantArgb),
            onSurface = Color(tonal.onSurfaceArgb),
            background = Color(tonal.backgroundArgb),
            outline = Color(tonal.outlineArgb),
        )
    }
}
