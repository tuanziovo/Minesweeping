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
    val presetSeed = McuColorScheme.parseHexOrNull(presetHex) ?: 0xFF3B82F6L

    val scheme: ColorScheme = when {
        customSeed != null -> buildMcuScheme(customSeed, useDark, themeState.amoled)
        themeState.preset == "default" && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            val dyn = if (useDark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
            if (useDark && themeState.amoled) {
                dyn.copy(
                    background = Color.Black,
                    surface = Color(0xFF050507),
                )
            } else dyn
        }
        else -> buildMcuScheme(presetSeed, useDark, themeState.amoled)
    }

    MaterialTheme(
        colorScheme = scheme,
        content = content,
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
            surface = Color(tonal.surfaceArgb),
            surfaceVariant = Color(tonal.surfaceVariantArgb),
            onSurface = Color(tonal.onSurfaceArgb),
            background = Color(tonal.backgroundArgb),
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
