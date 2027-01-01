package com.minesweeper.game.core

import kotlin.math.roundToInt

/**
 * Pure Kotlin lightweight Material Color Utilities (HCT / tonal palette)
 * ported conceptually from `src/core/mcu.rs` so custom hex seed colors
 * generate cohesive light/dark Material 3 schemes on all Android versions.
 */
data class TonalColors(
    val primaryArgb: Long,
    val onPrimaryArgb: Long,
    val primaryContainerArgb: Long,
    val onPrimaryContainerArgb: Long,
    val secondaryArgb: Long,
    val secondaryContainerArgb: Long,
    val surfaceArgb: Long,
    val surfaceVariantArgb: Long,
    val onSurfaceArgb: Long,
    val backgroundArgb: Long,
    val outlineArgb: Long,
)

object McuColorScheme {

    fun parseHexOrNull(hex: String?): Long? {
        if (hex.isNullOrBlank()) return null
        val cleaned = hex.trim().removePrefix("#")
        if (!cleaned.matches(Regex("^[0-9a-fA-F]{3}([0-9a-fA-F]{3})?$"))) return null
        val normalized = if (cleaned.length == 3) {
            "${cleaned[0]}${cleaned[0]}${cleaned[1]}${cleaned[1]}${cleaned[2]}${cleaned[2]}"
        } else {
            cleaned
        }
        val rgb = normalized.toLongOrNull(16) ?: return null
        return 0xFF000000L or rgb
    }

    fun generateTonalScheme(seedArgb: Long, dark: Boolean, amoled: Boolean = false): TonalColors {
        val hsl = argbToHsl(seedArgb)
        val hue = hsl[0]
        val baseSat = hsl[1].coerceIn(0.28f, 0.85f)
        val secHue = (hue + 24f) % 360f
        val neutralSat = (baseSat * 0.14f).coerceIn(0.03f, 0.12f)

        return if (dark) {
            val bg = if (amoled) 0xFF000000L else hslToArgb(hue, neutralSat, 0.08f)
            val surface = if (amoled) 0xFF050507L else hslToArgb(hue, neutralSat, 0.11f)
            val surfaceVar = if (amoled) 0xFF141418L else hslToArgb(hue, neutralSat, 0.17f)
            TonalColors(
                primaryArgb = hslToArgb(hue, baseSat, 0.72f),
                onPrimaryArgb = hslToArgb(hue, baseSat, 0.14f),
                primaryContainerArgb = hslToArgb(hue, baseSat * 0.85f, 0.28f),
                onPrimaryContainerArgb = hslToArgb(hue, baseSat * 0.9f, 0.90f),
                secondaryArgb = hslToArgb(secHue, baseSat * 0.55f, 0.72f),
                secondaryContainerArgb = hslToArgb(secHue, baseSat * 0.45f, 0.25f),
                surfaceArgb = surface,
                surfaceVariantArgb = surfaceVar,
                onSurfaceArgb = hslToArgb(hue, neutralSat * 0.4f, 0.92f),
                backgroundArgb = bg,
                outlineArgb = hslToArgb(hue, neutralSat, 0.34f),
            )
        } else {
            TonalColors(
                primaryArgb = hslToArgb(hue, baseSat, 0.42f),
                onPrimaryArgb = 0xFFFFFFFFL,
                primaryContainerArgb = hslToArgb(hue, baseSat * 0.75f, 0.89f),
                onPrimaryContainerArgb = hslToArgb(hue, baseSat * 0.85f, 0.16f),
                secondaryArgb = hslToArgb(secHue, baseSat * 0.45f, 0.40f),
                secondaryContainerArgb = hslToArgb(secHue, baseSat * 0.40f, 0.89f),
                surfaceArgb = hslToArgb(hue, neutralSat * 0.5f, 0.98f),
                surfaceVariantArgb = hslToArgb(hue, neutralSat, 0.92f),
                onSurfaceArgb = hslToArgb(hue, neutralSat * 0.5f, 0.12f),
                backgroundArgb = hslToArgb(hue, neutralSat * 0.4f, 0.97f),
                outlineArgb = hslToArgb(hue, neutralSat * 1.1f, 0.72f),
            )
        }
    }

    /**
     * Converts ARGB to standard HSL color space.
     */
    private fun argbToHsl(argb: Long): FloatArray {
        val r = ((argb shr 16) and 0xFFL).toFloat() / 255f
        val g = ((argb shr 8) and 0xFFL).toFloat() / 255f
        val b = (argb and 0xFFL).toFloat() / 255f
        val max = maxOf(r, g, b)
        val min = minOf(r, g, b)
        val delta = max - min
        val l = (max + min) / 2f
        val s = if (delta == 0f) 0f else delta / (1f - kotlin.math.abs(2f * l - 1f))
        val h = when {
            delta == 0f -> 0f
            max == r -> 60f * (((g - b) / delta) % 6f)
            max == g -> 60f * (((b - r) / delta) + 2f)
            else -> 60f * (((r - g) / delta) + 4f)
        }
        return floatArrayOf((h + 360f) % 360f, s.coerceIn(0f, 1f), l.coerceIn(0f, 1f))
    }

    private fun hslToArgb(h: Float, s: Float, l: Float): Long {
        val hue = (h % 360f + 360f) % 360f
        val sat = s.coerceIn(0f, 1f)
        val lig = l.coerceIn(0f, 1f)
        val c = (1f - kotlin.math.abs(2f * lig - 1f)) * sat
        val x = c * (1f - kotlin.math.abs(((hue / 60f) % 2f) - 1f))
        val m = lig - c / 2f
        val (r1, g1, b1) = when {
            hue < 60f -> Triple(c, x, 0f)
            hue < 120f -> Triple(x, c, 0f)
            hue < 180f -> Triple(0f, c, x)
            hue < 240f -> Triple(0f, x, c)
            hue < 300f -> Triple(x, 0f, c)
            else -> Triple(c, 0f, x)
        }
        val r = ((r1 + m) * 255f).roundToInt().coerceIn(0, 255).toLong()
        val g = ((g1 + m) * 255f).roundToInt().coerceIn(0, 255).toLong()
        val b = ((b1 + m) * 255f).roundToInt().coerceIn(0, 255).toLong()
        return 0xFF000000L or (r shl 16) or (g shl 8) or b
    }
}
