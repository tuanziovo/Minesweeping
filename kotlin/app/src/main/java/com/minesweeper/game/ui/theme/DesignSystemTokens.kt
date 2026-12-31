package com.minesweeper.game.ui.theme

import androidx.compose.animation.core.SpringSpec
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Shapes
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.DesignSystem

/**
 * Structural, surface, and motion tokens differentiating Google Material 3 Expressive
 * from Xiaomi MIUIx (HyperOS). Authentic MIUIx values are sourced from `miuix-main.zip`:
 * - Light: primary #3482FF, bg #F7F7F7, card #FFFFFF, divider #E0E0E0, error #E94634
 * - Dark:  primary #277AF7, bg #000000, card #242424, divider #393939, error #F12522
 * - CardDefaults.CornerRadius = 16.dp, ButtonDefaults.CornerRadius = 16.dp
 */
@Immutable
data class UiStyleTokens(
    val designSystem: DesignSystem,
    val displayName: String,
    val tagline: String,
    val cardRadius: Dp,
    val modalRadius: Dp,
    val buttonRadius: Dp,
    val iconBadgeRadius: Dp,
    val hudCapsuleRadius: Dp,
    val segmentOuterRadius: Dp,
    val segmentInnerRadius: Dp,
    val segmentGap: Dp,
    val floatingBottomBar: Boolean,
    val cardTonalElevation: Dp,
    val dividerColor: Color,
    val pressScale: Float,
    val pressDamping: Float,
    val pressStiffness: Float,
    val spatialDamping: Float,
    val spatialStiffness: Float,
    val effectsDamping: Float,
    val effectsStiffness: Float,
) {
    val isMiuix: Boolean get() = designSystem == DesignSystem.MIUIX
    val cardShape: Shape get() = RoundedCornerShape(cardRadius)
    val modalShape: Shape get() = RoundedCornerShape(modalRadius)
    val buttonShape: Shape get() = RoundedCornerShape(buttonRadius)
    val iconBadgeShape: Shape get() = RoundedCornerShape(iconBadgeRadius)
    val hudCapsuleShape: Shape get() = RoundedCornerShape(hudCapsuleRadius)

    val m3Shapes: Shapes
        get() = if (isMiuix) {
            Shapes(
                extraSmall = RoundedCornerShape(6.dp),
                small = RoundedCornerShape(10.dp),
                medium = RoundedCornerShape(16.dp),
                large = RoundedCornerShape(16.dp),
                extraLarge = RoundedCornerShape(20.dp),
            )
        } else {
            MinesweeperShapes
        }

    fun <T> spatialSpec(): SpringSpec<T> = spring(
        dampingRatio = spatialDamping,
        stiffness = spatialStiffness,
    )

    fun <T> fastSpatialSpec(): SpringSpec<T> = spring(
        dampingRatio = pressDamping,
        stiffness = pressStiffness,
    )

    fun <T> effectsSpec(): SpringSpec<T> = spring(
        dampingRatio = effectsDamping,
        stiffness = effectsStiffness,
    )
}

fun buildUiStyleTokens(designSystem: DesignSystem, isDark: Boolean): UiStyleTokens = when (designSystem) {
    DesignSystem.MD3 -> UiStyleTokens(
        designSystem = DesignSystem.MD3,
        displayName = "Material 3 Expressive",
        tagline = "Material 3 Expressive",
        cardRadius = 24.dp,
        modalRadius = 32.dp,
        buttonRadius = 999.dp,
        iconBadgeRadius = 16.dp,
        hudCapsuleRadius = 14.dp,
        segmentOuterRadius = 26.dp,
        segmentInnerRadius = 8.dp,
        segmentGap = 3.dp,
        floatingBottomBar = true,
        cardTonalElevation = 2.dp,
        dividerColor = Color.Transparent,
        pressScale = 0.96f,
        pressDamping = ExpressiveMotion.FAST_SPATIAL_DAMPING,
        pressStiffness = ExpressiveMotion.FAST_SPATIAL_STIFFNESS,
        spatialDamping = ExpressiveMotion.DEFAULT_SPATIAL_DAMPING,
        spatialStiffness = ExpressiveMotion.DEFAULT_SPATIAL_STIFFNESS,
        effectsDamping = ExpressiveMotion.DEFAULT_EFFECTS_DAMPING,
        effectsStiffness = ExpressiveMotion.DEFAULT_EFFECTS_STIFFNESS,
    )

    DesignSystem.MIUIX -> UiStyleTokens(
        designSystem = DesignSystem.MIUIX,
        displayName = "MIUIx",
        tagline = "MIUIx · HyperOS",
        cardRadius = 16.dp,
        modalRadius = 20.dp,
        buttonRadius = 16.dp,
        iconBadgeRadius = 12.dp,
        hudCapsuleRadius = 10.dp,
        segmentOuterRadius = 14.dp,
        segmentInnerRadius = 10.dp,
        segmentGap = 2.dp,
        floatingBottomBar = false,
        cardTonalElevation = 0.dp,
        dividerColor = if (isDark) Color(0xFF393939) else Color(0xFFE0E0E0),
        pressScale = 0.975f,
        pressDamping = 0.92f,
        pressStiffness = 700.0f,
        spatialDamping = 0.92f,
        spatialStiffness = 500.0f,
        effectsDamping = 1.0f,
        effectsStiffness = 2200.0f,
    )
}

val LocalUiStyle = staticCompositionLocalOf<UiStyleTokens> {
    buildUiStyleTokens(DesignSystem.MD3, isDark = false)
}

/**
 * Adaptive press feedback that automatically uses bouncy spring for MD3 Expressive
 * and crisp, taut damped motion for MIUIx / HyperOS.
 */
fun Modifier.adaptivePressScale(
    interactionSource: MutableInteractionSource,
    enabled: Boolean = true,
): Modifier = composed {
    val style = LocalUiStyle.current
    val isPressed by interactionSource.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (isPressed && enabled) style.pressScale else 1f,
        animationSpec = style.fastSpatialSpec(),
        label = "adaptivePressScale",
    )
    this.graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}
