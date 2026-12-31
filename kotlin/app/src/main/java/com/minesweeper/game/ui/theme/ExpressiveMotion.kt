package com.minesweeper.game.ui.theme

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.SpringSpec
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize

/**
 * Exact spring physics tokens mirroring Material 3 Expressive 1.5.0
 * (`androidx.compose.material3.tokens.ExpressiveMotionTokens`), implemented
 * directly on Compose Animation so the app builds cleanly on AGP 8.5 / compileSdk 35.
 */
object ExpressiveMotion {
    const val DEFAULT_SPATIAL_DAMPING = 0.8f
    const val DEFAULT_SPATIAL_STIFFNESS = 380.0f

    const val FAST_SPATIAL_DAMPING = 0.6f
    const val FAST_SPATIAL_STIFFNESS = 800.0f

    const val SLOW_SPATIAL_DAMPING = 0.8f
    const val SLOW_SPATIAL_STIFFNESS = 200.0f

    const val DEFAULT_EFFECTS_DAMPING = 1.0f
    const val DEFAULT_EFFECTS_STIFFNESS = 1600.0f

    const val FAST_EFFECTS_DAMPING = 1.0f
    const val FAST_EFFECTS_STIFFNESS = 3800.0f

    const val SLOW_EFFECTS_DAMPING = 1.0f
    const val SLOW_EFFECTS_STIFFNESS = 800.0f

    fun <T> defaultSpatial(): SpringSpec<T> = spring(
        dampingRatio = DEFAULT_SPATIAL_DAMPING,
        stiffness = DEFAULT_SPATIAL_STIFFNESS,
    )

    fun <T> fastSpatial(): SpringSpec<T> = spring(
        dampingRatio = FAST_SPATIAL_DAMPING,
        stiffness = FAST_SPATIAL_STIFFNESS,
    )

    fun <T> slowSpatial(): SpringSpec<T> = spring(
        dampingRatio = SLOW_SPATIAL_DAMPING,
        stiffness = SLOW_SPATIAL_STIFFNESS,
    )

    fun <T> defaultEffects(): SpringSpec<T> = spring(
        dampingRatio = DEFAULT_EFFECTS_DAMPING,
        stiffness = DEFAULT_EFFECTS_STIFFNESS,
    )

    fun <T> fastEffects(): SpringSpec<T> = spring(
        dampingRatio = FAST_EFFECTS_DAMPING,
        stiffness = FAST_EFFECTS_STIFFNESS,
    )

    fun <T> slowEffects(): SpringSpec<T> = spring(
        dampingRatio = SLOW_EFFECTS_DAMPING,
        stiffness = SLOW_EFFECTS_STIFFNESS,
    )

    fun floatDefaultSpatial(): SpringSpec<Float> = defaultSpatial()
    fun floatFastSpatial(): SpringSpec<Float> = fastSpatial()
    fun dpFastSpatial(): SpringSpec<Dp> = spring(
        dampingRatio = FAST_SPATIAL_DAMPING,
        stiffness = FAST_SPATIAL_STIFFNESS,
    )
    fun offsetDefaultSpatial(): SpringSpec<IntOffset> = defaultSpatial()
    fun sizeDefaultSpatial(): SpringSpec<IntSize> = defaultSpatial()
    fun bouncyIcon(): SpringSpec<Float> = spring(
        dampingRatio = Spring.DampingRatioMediumBouncy,
        stiffness = Spring.StiffnessMedium,
    )
}

/**
 * Adds subtle M3 Expressive spring press feedback (scale down on press, bounce back on release).
 */
fun Modifier.expressivePressScale(
    interactionSource: MutableInteractionSource,
    pressedScale: Float = 0.96f,
    enabled: Boolean = true,
): Modifier = composed {
    val isPressed by interactionSource.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (isPressed && enabled) pressedScale else 1f,
        animationSpec = ExpressiveMotion.fastSpatial(),
        label = "expressivePressScale",
    )
    this.graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}
