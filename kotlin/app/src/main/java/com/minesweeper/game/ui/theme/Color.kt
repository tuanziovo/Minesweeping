package com.minesweeper.game.ui.theme

import androidx.compose.ui.graphics.Color
import com.minesweeper.game.core.NumberPaletteKind

data class ThemePreset(
    val id: String,
    val name: String,
    val seedHex: String,
)

val THEME_PRESETS: List<ThemePreset> = listOf(
    ThemePreset("default", "默认蓝", "#3B82F6"),
    ThemePreset("ocean", "深海青", "#0891B2"),
    ThemePreset("emerald", "翠绿", "#10B981"),
    ThemePreset("forest", "松林", "#15803D"),
    ThemePreset("amber", "琥珀", "#D97706"),
    ThemePreset("sunset", "晚霞", "#EA580C"),
    ThemePreset("rose", "玫瑰", "#E11D48"),
    ThemePreset("lavender", "薰衣草", "#7C3AED"),
    ThemePreset("indigo", "靛青", "#4F46E5"),
    ThemePreset("slate", "石板灰", "#475569"),
    ThemePreset("teal", "青碧", "#0D9488"),
    ThemePreset("berry", "浆果紫", "#9333EA"),
)

fun numberColors(kind: NumberPaletteKind, dark: Boolean): List<Color> = when (kind) {
    NumberPaletteKind.CLASSIC -> if (dark) {
        listOf(
            Color(0xFF60A5FA), // 1
            Color(0xFF4ADE80), // 2
            Color(0xFFF87171), // 3
            Color(0xFF818CF8), // 4
            Color(0xFFFB923C), // 5
            Color(0xFF2DD4BF), // 6
            Color(0xFFE2E8F0), // 7
            Color(0xFF94A3B8), // 8
        )
    } else {
        listOf(
            Color(0xFF1D4ED8), // 1
            Color(0xFF15803D), // 2
            Color(0xFFDC2626), // 3
            Color(0xFF4338CA), // 4
            Color(0xFF9A3412), // 5
            Color(0xFF0F766E), // 6
            Color(0xFF1E293B), // 7
            Color(0xFF475569), // 8
        )
    }

    NumberPaletteKind.COLORBLIND -> listOf(
        Color(0xFF0072B2), // 1
        Color(0xFF009E73), // 2
        Color(0xFFD55E00), // 3
        Color(0xFFCC79A7), // 4
        Color(0xFFE69F00), // 5
        Color(0xFF56B4E9), // 6
        if (dark) Color(0xFFF8FAFC) else Color(0xFF0F172A), // 7
        if (dark) Color(0xFFCBD5E1) else Color(0xFF475569), // 8
    )

    NumberPaletteKind.HIGH_CONTRAST -> if (dark) {
        listOf(
            Color(0xFF93C5FD),
            Color(0xFF86EFAC),
            Color(0xFFFCA5A5),
            Color(0xFFC4B5FD),
            Color(0xFFFCD34D),
            Color(0xFF67E8F9),
            Color(0xFFFFFFFF),
            Color(0xFFE5E7EB),
        )
    } else {
        listOf(
            Color(0xFF0000CC),
            Color(0xFF006600),
            Color(0xFFCC0000),
            Color(0xFF330066),
            Color(0xFF663300),
            Color(0xFF005566),
            Color(0xFF000000),
            Color(0xFF333333),
        )
    }
}
