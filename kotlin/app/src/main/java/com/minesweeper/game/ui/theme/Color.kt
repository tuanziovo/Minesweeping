package com.minesweeper.game.ui.theme

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import com.minesweeper.game.core.NumberPaletteKind

data class ThemePreset(
    val id: String,
    val name: String,
    val seedHex: String,
)

/**
 * Exact preset names and seed colors aligned with Web `PRESETS`.
 */
val THEME_PRESETS: List<ThemePreset> = listOf(
    ThemePreset("default", "经典紫", "#6750A4"),
    ThemePreset("ocean", "海洋蓝", "#1E88E5"),
    ThemePreset("forest", "森林绿", "#2E7D32"),
    ThemePreset("sakura", "樱花粉", "#D81B60"),
    ThemePreset("sunset", "日落橙", "#EF6C00"),
    ThemePreset("mint", "薄荷青", "#00897B"),
    ThemePreset("indigo", "靛蓝", "#3949AB"),
    ThemePreset("coffee", "咖啡棕", "#6D4C41"),
    ThemePreset("ruby", "宝石红", "#C62828"),
    ThemePreset("slate", "石墨灰", "#607D8B"),
    ThemePreset("lime", "青柠", "#689F38"),
    ThemePreset("sky", "天空", "#039BE5"),
)

/**
 * Five-level surface hierarchy (s0-s4) plus semantic gameplay tokens
 * matching Web `:root`, `body.dark`, and `AMOLED_CSS`.
 */
@Immutable
data class AppPalette(
    val s0: Color,
    val s1: Color,
    val s2: Color,
    val s3: Color,
    val s4: Color,
    val bg: Color,
    val surfaceDim: Color,
    val surfaceBright: Color,
    val hidden: Color,
    val open: Color,
    val hover: Color,
    val flaggedBg: Color,
    val questionBg: Color,
    val mineBg: Color,
    val mineFg: Color,
    val flag: Color,
    val boom: Color,
    val wrong: Color,
    val warn: Color,
    val warnSoft: Color,
    val cellBorder: Color,
    val wrapBg: Color,
    val isDark: Boolean,
)

fun buildDefaultLightPalette(): AppPalette = AppPalette(
    s0 = Color(0xFFFBF3F9),
    s1 = Color(0xFFF0E2ED),
    s2 = Color(0xFFEBDAE8),
    s3 = Color(0xFFE4CFE0),
    s4 = Color(0xFFDCC4D8),
    bg = Color(0xFFF2E7F0),
    surfaceDim = Color(0xFFE0CFDD),
    surfaceBright = Color(0xFFF6ECF4),
    hidden = Color(0xFFE4CFE0),
    open = Color(0xFFFBF3F9),
    hover = Color(0xFFE0CFDD),
    flaggedBg = Color(0xFFF9E5E8),
    questionBg = Color(0xFFECE3F7),
    mineBg = Color(0xFFF9DEDC),
    mineFg = Color(0xFF410E0B),
    flag = Color(0xFFE53935),
    boom = Color(0xFFB3261E),
    wrong = Color(0xFFB3261E),
    warn = Color(0xFFE65100),
    warnSoft = Color(0xFFFFF3E0),
    cellBorder = Color(0x17332B38), // rgba(51,43,56,0.09)
    wrapBg = Color(0xFFF0E2ED),
    isDark = false,
)

fun buildDefaultDarkPalette(amoled: Boolean): AppPalette = if (amoled) {
    AppPalette(
        s0 = Color(0xFF000000),
        s1 = Color(0xFF0C0C0C),
        s2 = Color(0xFF111111),
        s3 = Color(0xFF171717),
        s4 = Color(0xFF1E1E1E),
        bg = Color(0xFF000000),
        surfaceDim = Color(0xFF000000),
        surfaceBright = Color(0xFF2A2A2A),
        hidden = Color(0xFF1E1E1E),
        open = Color(0xFF0C0C0C),
        hover = Color(0xFF2A2A2A),
        flaggedBg = Color(0xFF2B1416),
        questionBg = Color(0xFF1E1A2A),
        mineBg = Color(0xFF3E1618),
        mineFg = Color(0xFFFFDAD6),
        flag = Color(0xFFEF5350),
        boom = Color(0xFFB3261E),
        wrong = Color(0xFFF2B8B5),
        warn = Color(0xFFFFB74D),
        warnSoft = Color(0xFF2C1E0B),
        cellBorder = Color(0x1FFFFFFF),
        wrapBg = Color(0xFF111111),
        isDark = true,
    )
} else {
    AppPalette(
        s0 = Color(0xFF0F0D13),
        s1 = Color(0xFF1D1B20),
        s2 = Color(0xFF211F26),
        s3 = Color(0xFF2B2930),
        s4 = Color(0xFF36343B),
        bg = Color(0xFF141218),
        surfaceDim = Color(0xFF141218),
        surfaceBright = Color(0xFF3B383E),
        hidden = Color(0xFF2B2930),
        open = Color(0xFF0F0D13),
        hover = Color(0xFF3B383E),
        flaggedBg = Color(0xFF3B1F24),
        questionBg = Color(0xFF2B223C),
        mineBg = Color(0xFF5C1D1A),
        mineFg = Color(0xFFF9DEDC),
        flag = Color(0xFFEF4444),
        boom = Color(0xFFB3261E),
        wrong = Color(0xFFF2B8B5),
        warn = Color(0xFFFDD663),
        warnSoft = Color(0xFF3E2723),
        cellBorder = Color(0x17E6E0E9), // rgba(230,224,233,0.09)
        wrapBg = Color(0xFF1D1B20),
        isDark = true,
    )
}

val LocalAppPalette = staticCompositionLocalOf<AppPalette> { buildDefaultLightPalette() }

/**
 * Exact number color palettes aligned with Web `NUM_PALS` and `:root` `--n1..--n8`.
 */
fun numberColors(kind: NumberPaletteKind, dark: Boolean): List<Color> = when (kind) {
    NumberPaletteKind.CLASSIC -> if (dark) {
        listOf(
            Color(0xFF82B1FF), // 1 (--n1)
            Color(0xFF81C784), // 2 (--n2)
            Color(0xFFEF9A9A), // 3 (--n3)
            Color(0xFFCE93D8), // 4 (--n4)
            Color(0xFFF48FB1), // 5 (--n5)
            Color(0xFF4DB6AC), // 6 (--n6)
            Color(0xFFB0BEC5), // 7 (--n7)
            Color(0xFF90A4AE), // 8 (--n8)
        )
    } else {
        listOf(
            Color(0xFF1565C0), // 1 (--n1)
            Color(0xFF2E7D32), // 2 (--n2)
            Color(0xFFC62828), // 3 (--n3)
            Color(0xFF6A1B9A), // 4 (--n4)
            Color(0xFFAD1457), // 5 (--n5)
            Color(0xFF00695C), // 6 (--n6)
            Color(0xFF37474F), // 7 (--n7)
            Color(0xFF546E7A), // 8 (--n8)
        )
    }

    NumberPaletteKind.COLORBLIND -> if (dark) {
        listOf(
            Color(0xFF56B4E9), // 1
            Color(0xFF4CD1A0), // 2
            Color(0xFFFF9A57), // 3
            Color(0xFFE0A3D0), // 4
            Color(0xFFF0C24B), // 5
            Color(0xFF6FD6E8), // 6
            Color(0xFFE0E0E0), // 7
            Color(0xFFB0B0B0), // 8
        )
    } else {
        listOf(
            Color(0xFF0072B2), // 1
            Color(0xFF007A5A), // 2
            Color(0xFFD55E00), // 3
            Color(0xFF8E3B8E), // 4
            Color(0xFFB07A00), // 5
            Color(0xFF00829B), // 6
            Color(0xFF333333), // 7
            Color(0xFF6B6B6B), // 8
        )
    }

    NumberPaletteKind.HIGH_CONTRAST -> if (dark) {
        listOf(
            Color(0xFF8AB4FF), // 1
            Color(0xFF66FF66), // 2
            Color(0xFFFF8080), // 3
            Color(0xFFE080FF), // 4
            Color(0xFFFFB366), // 5
            Color(0xFF66FFFF), // 6
            Color(0xFFFFFFFF), // 7
            Color(0xFFC0C0C0), // 8
        )
    } else {
        listOf(
            Color(0xFF0000FF), // 1
            Color(0xFF007000), // 2
            Color(0xFFE00000), // 3
            Color(0xFF800080), // 4
            Color(0xFF800000), // 5
            Color(0xFF007070), // 6
            Color(0xFF000000), // 7
            Color(0xFF404040), // 8
        )
    }
}
