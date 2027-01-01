package com.minesweeper.game.ui.theme

import androidx.compose.ui.graphics.lerp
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
import com.minesweeper.game.core.DesignSystem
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
    val isMiuix = themeState.designSystem == DesignSystem.MIUIX
    val customSeed = McuColorScheme.parseHexOrNull(themeState.customHex)
    val presetHex = THEME_PRESETS.find { it.id == themeState.preset }?.seedHex
    val isDefaultClassic = customSeed == null && themeState.preset == "default"
    val presetSeed = McuColorScheme.parseHexOrNull(presetHex) ?: 0xFF6750A4L

    val useDynamic = !isMiuix && themeState.dynamicColor && isDefaultClassic && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S

    val uiStyle = remember(themeState.designSystem, useDark) {
        buildUiStyleTokens(themeState.designSystem, useDark)
    }

    val scheme: ColorScheme = when {
        isMiuix -> buildMiuixScheme(useDark, themeState.amoled)
        useDynamic -> {
            val dyn = if (useDark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
            if (useDark && themeState.amoled) {
                dyn.copy(
                    background = Color.Black,
                    surface = Color(0xFF0C0C0C),
                    surfaceVariant = Color(0xFF171717),
                    surfaceContainerLowest = Color.Black,
                    surfaceContainerLow = Color(0xFF0C0C0C),
                    surfaceContainer = Color(0xFF111111),
                    surfaceContainerHigh = Color(0xFF171717),
                    surfaceContainerHighest = Color(0xFF1E1E1E),
                )
            } else dyn
        }
        isDefaultClassic -> buildClassicPurpleScheme(useDark, themeState.amoled)
        customSeed != null -> buildMcuScheme(customSeed, useDark, themeState.amoled)
        else -> buildMcuScheme(presetSeed, useDark, themeState.amoled)
    }

    val appPalette = remember(scheme, useDark, themeState.amoled, isDefaultClassic, isMiuix) {
        when {
            isMiuix -> buildMiuixPalette(useDark, themeState.amoled)
            isDefaultClassic && !useDynamic -> {
                if (useDark) buildDefaultDarkPalette(themeState.amoled)
                else buildDefaultLightPalette()
            }
            useDark && themeState.amoled -> buildDefaultDarkPalette(amoled = true).copy(
                s2 = scheme.surfaceContainer,
                s3 = scheme.surfaceContainerHigh,
                s4 = scheme.surfaceContainerHighest,
                hidden = scheme.surfaceContainerHigh,
            )
            useDark -> buildDefaultDarkPalette(amoled = false).copy(
                s0 = scheme.surfaceContainerLowest,
                s1 = scheme.surfaceContainerLow,
                s2 = scheme.surfaceContainer,
                s3 = scheme.surfaceContainerHigh,
                s4 = scheme.surfaceContainerHighest,
                bg = scheme.background,
                hidden = scheme.surfaceContainerHigh,
                open = scheme.surfaceContainerLowest,
                wrapBg = scheme.surfaceContainerLow,
            )
            else -> buildDefaultLightPalette().copy(
                s0 = scheme.surfaceContainerLowest,
                s1 = scheme.surfaceContainerLow,
                s2 = scheme.surfaceContainer,
                s3 = scheme.surfaceContainerHigh,
                s4 = scheme.surfaceContainerHighest,
                bg = scheme.background,
                hidden = scheme.surfaceContainerHigh,
                open = scheme.surfaceContainerLowest,
                wrapBg = scheme.surfaceContainerLow,
            )
        }
    }

    CompositionLocalProvider(
        LocalAppPalette provides appPalette,
        LocalUiStyle provides uiStyle,
    ) {
        MaterialTheme(
            colorScheme = scheme,
            typography = MinesweeperTypography,
            shapes = uiStyle.m3Shapes,
            content = content,
        )
    }
}

/**
 * Authentic Xiaomi MIUIx (HyperOS) palette sourced directly from
 * `miuix/miuix-ui/.../theme/Colors.kt`.
 */
private fun buildMiuixScheme(dark: Boolean, amoled: Boolean): ColorScheme = if (dark) {
    val bg = if (amoled) Color.Black else Color(0xFF000000)
    val card = if (amoled) Color(0xFF141414) else Color(0xFF242424)
    val high = if (amoled) Color(0xFF1E1E1E) else Color(0xFF292929)
    val highest = if (amoled) Color(0xFF282828) else Color(0xFF2D2D2D)
    darkColorScheme(
        primary = Color(0xFF277AF7),
        onPrimary = Color(0xFFFFFFFF),
        primaryContainer = Color(0xFF2B3B54),
        onPrimaryContainer = Color(0xFF8AB4FF),
        secondary = Color(0xFF505050),
        onSecondary = Color(0xFFF2F2F2),
        secondaryContainer = Color(0xFF2B3B54),
        onSecondaryContainer = Color(0xFF8AB4FF),
        tertiary = Color(0xFF5DAAFF),
        onTertiary = Color(0xFF00244D),
        tertiaryContainer = Color(0xFF233246),
        onTertiaryContainer = Color(0xFF7CB8FF),
        surface = card,
        surfaceVariant = high,
        surfaceContainerLowest = bg,
        surfaceContainerLow = if (amoled) Color(0xFF0A0A0A) else Color(0xFF141414),
        surfaceContainer = card,
        surfaceContainerHigh = high,
        surfaceContainerHighest = highest,
        onSurface = Color(0xFFF2F2F2),
        onSurfaceVariant = Color(0xB3FFFFFF),
        background = bg,
        onBackground = Color(0xE6FFFFFF),
        outline = Color(0xFF404040),
        outlineVariant = Color(0xFF393939),
        error = Color(0xFFF12522),
    )
} else {
    lightColorScheme(
        primary = Color(0xFF3482FF),
        onPrimary = Color(0xFFFFFFFF),
        primaryContainer = Color(0xFFEAF2FF),
        onPrimaryContainer = Color(0xFF3482FF),
        secondary = Color(0xFFE6E6E6),
        onSecondary = Color(0xFF303030),
        secondaryContainer = Color(0xFFEAF2FF),
        onSecondaryContainer = Color(0xFF3482FF),
        tertiary = Color(0xFF0D84FF),
        onTertiary = Color(0xFFFFFFFF),
        tertiaryContainer = Color(0xFFEAF2FF),
        onTertiaryContainer = Color(0xFF0D84FF),
        surface = Color(0xFFFFFFFF),
        surfaceVariant = Color(0xFFF0F0F0),
        surfaceContainerLowest = Color(0xFFFFFFFF),
        surfaceContainerLow = Color(0xFFFFFFFF),
        surfaceContainer = Color(0xFFFFFFFF),
        surfaceContainerHigh = Color(0xFFF0F0F0),
        surfaceContainerHighest = Color(0xFFE8E8E8),
        onSurface = Color(0xFF111111),
        onSurfaceVariant = Color(0x99000000),
        background = Color(0xFFF7F7F7),
        onBackground = Color(0xFF111111),
        outline = Color(0xFFD9D9D9),
        outlineVariant = Color(0xFFE0E0E0),
        error = Color(0xFFE94634),
    )
}

private fun buildMiuixPalette(dark: Boolean, amoled: Boolean): AppPalette = if (dark) {
    val bg = if (amoled) Color.Black else Color(0xFF000000)
    val card = if (amoled) Color(0xFF141414) else Color(0xFF242424)
    val elevated = if (amoled) Color(0xFF1F1F1F) else Color(0xFF2D2D2D)
    AppPalette(
        s0 = bg,
        s1 = card,
        s2 = card,
        s3 = elevated,
        s4 = Color(0xFF383838),
        bg = bg,
        surfaceDim = bg,
        surfaceBright = elevated,
        hidden = Color(0xFF2D2D2D),
        open = Color(0xFF161616),
        hover = Color(0xFF383838),
        flaggedBg = Color(0xFF3A1818),
        questionBg = Color(0xFF1D2C42),
        mineBg = Color(0xFF471514),
        mineFg = Color(0xFFFFDAD6),
        flag = Color(0xFFF12522),
        boom = Color(0xFFF12522),
        wrong = Color(0xFFFFB4AB),
        warn = Color(0xFFFFA726),
        warnSoft = Color(0xFF33210B),
        cellBorder = Color(0x1FFFFFFF),
        wrapBg = card,
        isDark = true,
    )
} else {
    AppPalette(
        s0 = Color(0xFFFFFFFF),
        s1 = Color(0xFFFFFFFF),
        s2 = Color(0xFFFFFFFF),
        s3 = Color(0xFFF0F0F0),
        s4 = Color(0xFFE8E8E8),
        bg = Color(0xFFF7F7F7),
        surfaceDim = Color(0xFFEDEDED),
        surfaceBright = Color(0xFFFFFFFF),
        hidden = Color(0xFFE8E8E8),
        open = Color(0xFFFFFFFF),
        hover = Color(0xFFDCDCDC),
        flaggedBg = Color(0xFFFDECEB),
        questionBg = Color(0xFFEAF2FF),
        mineBg = Color(0xFFFDF0EE),
        mineFg = Color(0xFFE94634),
        flag = Color(0xFFE94634),
        boom = Color(0xFFE94634),
        wrong = Color(0xFFE94634),
        warn = Color(0xFFEF6C00),
        warnSoft = Color(0xFFFFF3E0),
        cellBorder = Color(0x14000000),
        wrapBg = Color(0xFFFFFFFF),
        isDark = false,
    )
}

private fun buildClassicPurpleScheme(dark: Boolean, amoled: Boolean): ColorScheme = if (dark) {
    val p = buildDefaultDarkPalette(amoled)
    darkColorScheme(
        primary = Color(0xFFD0BCFF),
        onPrimary = Color(0xFF381E72),
        primaryContainer = Color(0xFF4F378B),
        onPrimaryContainer = Color(0xFFEADDFF),
        secondary = Color(0xFFCCC2DC),
        onSecondary = Color(0xFF332D41),
        secondaryContainer = Color(0xFF4A4458),
        onSecondaryContainer = Color(0xFFE8DEF8),
        tertiary = Color(0xFFEFB8C8),
        onTertiary = Color(0xFF492532),
        tertiaryContainer = Color(0xFF633B48),
        onTertiaryContainer = Color(0xFFFFD8E4),
        surface = p.s1,
        surfaceVariant = p.s3,
        surfaceContainerLowest = p.s0,
        surfaceContainerLow = p.s1,
        surfaceContainer = p.s2,
        surfaceContainerHigh = p.s3,
        surfaceContainerHighest = p.s4,
        onSurface = Color(0xFFE6E1E5),
        onSurfaceVariant = Color(0xFFCAC4D0),
        background = p.bg,
        outline = Color(0xFF938F99),
        outlineVariant = Color(0xFF49454F),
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
        onSecondary = Color(0xFFFFFFFF),
        secondaryContainer = Color(0xFFE8DEF8),
        onSecondaryContainer = Color(0xFF1D192B),
        tertiary = Color(0xFF7D5260),
        onTertiary = Color(0xFFFFFFFF),
        tertiaryContainer = Color(0xFFFFD8E4),
        onTertiaryContainer = Color(0xFF31111D),
        surface = p.s1,
        surfaceVariant = p.s3,
        surfaceContainerLowest = p.s0,
        surfaceContainerLow = p.s1,
        surfaceContainer = p.s2,
        surfaceContainerHigh = p.s3,
        surfaceContainerHighest = p.s4,
        onSurface = Color(0xFF332B38),
        onSurfaceVariant = Color(0xFF564B5C),
        background = p.bg,
        outline = Color(0xFF79747E),
        outlineVariant = Color(0xFFCBC4CF),
        error = p.boom,
    )
}

private fun buildMcuScheme(seedArgb: Long, dark: Boolean, amoled: Boolean): ColorScheme {
    val tonal = McuColorScheme.generateTonalScheme(seedArgb, dark, amoled)
    return if (dark) {
        val baseSurface = if (amoled) Color(0xFF0C0C0C) else Color(tonal.surfaceArgb)
        val baseVariant = if (amoled) Color(0xFF171717) else Color(tonal.surfaceVariantArgb)
        val onSurfaceColor = Color(tonal.onSurfaceArgb)
        darkColorScheme(
            primary = Color(tonal.primaryArgb),
            onPrimary = Color(tonal.onPrimaryArgb),
            primaryContainer = Color(tonal.primaryContainerArgb),
            onPrimaryContainer = Color(tonal.onPrimaryContainerArgb),
            secondary = Color(tonal.secondaryArgb),
            secondaryContainer = Color(tonal.secondaryContainerArgb),
            onSecondaryContainer = onSurfaceColor,
            surface = baseSurface,
            surfaceVariant = baseVariant,
            surfaceContainerLowest = if (amoled) Color.Black else Color(tonal.backgroundArgb),
            surfaceContainerLow = baseSurface,
            surfaceContainer = lerp(baseSurface, baseVariant, 0.55f),
            surfaceContainerHigh = if (amoled) Color(0xFF1E1E1E) else baseVariant,
            surfaceContainerHighest = if (amoled) Color(0xFF282828) else lerp(baseVariant, Color.White, 0.08f),
            onSurface = onSurfaceColor,
            onSurfaceVariant = onSurfaceColor.copy(alpha = 0.74f),
            background = if (amoled) Color.Black else Color(tonal.backgroundArgb),
            onBackground = onSurfaceColor,
            outline = Color(tonal.outlineArgb),
            outlineVariant = Color(tonal.outlineArgb).copy(alpha = 0.5f),
        )
    } else {
        val baseSurface = Color(tonal.surfaceArgb)
        val baseVariant = Color(tonal.surfaceVariantArgb)
        val onSurfaceColor = Color(tonal.onSurfaceArgb)
        lightColorScheme(
            primary = Color(tonal.primaryArgb),
            onPrimary = Color(tonal.onPrimaryArgb),
            primaryContainer = Color(tonal.primaryContainerArgb),
            onPrimaryContainer = Color(tonal.onPrimaryContainerArgb),
            secondary = Color(tonal.secondaryArgb),
            secondaryContainer = Color(tonal.secondaryContainerArgb),
            onSecondaryContainer = onSurfaceColor,
            surface = baseSurface,
            surfaceVariant = baseVariant,
            surfaceContainerLowest = Color(0xFFFFFFFF),
            surfaceContainerLow = Color(tonal.backgroundArgb),
            surfaceContainer = lerp(baseSurface, baseVariant, 0.35f),
            surfaceContainerHigh = lerp(baseSurface, baseVariant, 0.7f),
            surfaceContainerHighest = baseVariant,
            onSurface = onSurfaceColor,
            onSurfaceVariant = onSurfaceColor.copy(alpha = 0.72f),
            background = Color(tonal.backgroundArgb),
            onBackground = onSurfaceColor,
            outline = Color(tonal.outlineArgb),
            outlineVariant = Color(tonal.outlineArgb).copy(alpha = 0.45f),
        )
    }
}
