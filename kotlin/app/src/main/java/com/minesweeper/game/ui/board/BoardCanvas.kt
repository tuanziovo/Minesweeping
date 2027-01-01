package com.minesweeper.game.ui.board

import kotlinx.coroutines.launch
import android.graphics.Paint
import android.graphics.Typeface
import android.os.Build
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale as drawScale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.NumberPaletteKind
import com.minesweeper.game.ui.theme.LocalAppPalette
import com.minesweeper.game.ui.theme.numberColors
import kotlin.math.PI
import kotlin.math.min
import kotlin.math.sin
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics

// Exact Web FLAG_POLY polygon coordinates normalized to [0..1]
private val FLAG_POLY = arrayOf(
    0.12f to 0.00f,
    0.62f to 0.00f,
    0.66f to 0.12f,
    1.00f to 0.12f,
    1.00f to 0.64f,
    0.48f to 0.64f,
    0.44f to 0.52f,
    0.24f to 0.52f,
    0.24f to 1.00f,
    0.12f to 1.00f,
)

/**
 * Pure Compose Canvas renderer matching Web `index.html` visual tokens,
 * exact vector paths (`FLAG_POLY`, `P_MINE_RAYS`, `P_Q`, `P_X`),
 * `#board-wrapper` container, cell animations, wave ripples, and `rpCursorFx`.
 */
@Composable
fun BoardCanvas(
    rows: Int,
    cols: Int,
    board: IntArray,
    revealed: BooleanArray,
    flagged: BooleanArray,
    questioned: BooleanArray,
    wrongFlags: BooleanArray,
    explodedIndex: Int?,
    hintCellIndex: Int?,
    numberPalette: NumberPaletteKind,
    isDark: Boolean,
    scale: Float,
    offset: Offset,
    replayCursor: Pair<Double, Double>? = null,
    animator: BoardAnimator? = null,
    reduceMotion: Boolean = false,
    showWrapper: Boolean = true,
    modifier: Modifier = Modifier,
    gesturesModifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val palette = LocalAppPalette.current
    val numPalette = remember(numberPalette, isDark) { numberColors(numberPalette, isDark) }
    val hintColor = colors.primary

    // board-in entry animation
    val entryAlpha = remember { Animatable(if (reduceMotion) 1f else 0f) }
    val entryScale = remember { Animatable(if (reduceMotion) 1f else 0.98f) }
    LaunchedEffect(rows, cols, reduceMotion) {
        if (reduceMotion) {
            entryAlpha.snapTo(1f)
            entryScale.snapTo(1f)
        } else {
            entryAlpha.snapTo(0f)
            entryScale.snapTo(0.98f)
            launch { entryAlpha.animateTo(1f, tween(180, easing = FastOutSlowInEasing)) }
            launch { entryScale.animateTo(1f, tween(180, easing = FastOutSlowInEasing)) }
        }
    }

    // Drive frames only when new animations are triggered; never restart per frame
    var nowMs by remember { mutableLongStateOf(0L) }
    val animTrigger = animator?.triggerVersion ?: 0L
    LaunchedEffect(animator, animTrigger, reduceMotion) {
        if (animator == null) return@LaunchedEffect
        if (reduceMotion) {
            animator.clearActiveSilent()
            return@LaunchedEffect
        }
        while (true) {
            val frameMs = withFrameNanos { it / 1_000_000L }
            nowMs = frameMs
            if (!animator.advanceFrame(frameMs)) break
        }
    }

    val textPaint = remember {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            textAlign = Paint.Align.CENTER
            fontFeatureSettings = "tnum"
            typeface = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                Typeface.create(Typeface.DEFAULT, 800, false)
            } else {
                Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            }
        }
    }

    val wrapperShape = RoundedCornerShape(12.dp)
    val outerModifier = if (showWrapper) {
        modifier
            .graphicsLayer {
                alpha = entryAlpha.value
                scaleX = entryScale.value
                scaleY = entryScale.value
            }
            .shadow(
                elevation = if (isDark) 6.dp else 2.dp,
                shape = wrapperShape,
                clip = false,
            )
            .clip(wrapperShape)
            .background(palette.wrapBg)
            .border(1.dp, colors.outline.copy(alpha = if (isDark) 0.25f else 0.16f), wrapperShape)
            .padding(8.dp)
    } else {
        modifier
    }

    val revealedCount = remember(revealed) { revealed.count { it } }
    val flaggedCount = remember(flagged) { flagged.count { it } }
    Box(modifier = outerModifier) {
        Canvas(
            modifier = Modifier
                .fillMaxSize()
                .semantics {
                    contentDescription = "扫雷棋盘，${rows}行${cols}列，已翻开${revealedCount}格，已插旗${flaggedCount}格"
                }
                .then(gesturesModifier),
        ) {
            if (rows <= 0 || cols <= 0) return@Canvas
            val pad = 4f
            val availW = (size.width - pad * 2f).coerceAtLeast(1f)
            val availH = (size.height - pad * 2f).coerceAtLeast(1f)
            val baseCell = min(availW / cols, availH / rows)
            val cellSize = baseCell * scale
            val boardW = cellSize * cols
            val boardH = cellSize * rows
            val originX = (size.width - boardW) / 2f + offset.x
            val originY = (size.height - boardH) / 2f + offset.y
            val gap = (cellSize * 0.06f).coerceIn(1.5f, 3.5f)
            val inner = (cellSize - gap).coerceAtLeast(1f)
            val cornerPx = (cellSize * 0.14f).coerceIn(2f, 8f)
            val radius = CornerRadius(cornerPx)

            val baseTextSize = (cellSize * 0.56f).coerceAtLeast(8f)
            val shadowColor = Color(0x17000000) // rgba(0,0,0,0.09)

            for (r in 0 until rows) {
                val y = originY + r * cellSize + gap / 2f
                if (y + inner < 0f || y > size.height) continue
                for (c in 0 until cols) {
                    val x = originX + c * cellSize + gap / 2f
                    if (x + inner < 0f || x > size.width) continue
                    val idx = r * cols + c
                    val isRev = idx < revealed.size && revealed[idx]
                    val isFlag = idx < flagged.size && flagged[idx]
                    val isQst = idx < questioned.size && questioned[idx]
                    val isWrong = idx < wrongFlags.size && wrongFlags[idx]
                    val value = if (idx < board.size) board[idx] else 0
                    val isPressing = animator?.pressingIndex == idx
                    val isChordHint = animator?.chordHints?.contains(idx) == true

                    val animEntry = if (!reduceMotion) animator?.entryFor(idx) else null
                    val animP = animEntry?.progressAt(nowMs) ?: -1f
                    var cellScale = if (isPressing && !isRev) 0.92f else 1f
                    var cellAlpha = 1f
                    var flagScale = 1f
                    var flagRotDeg = 0f

                    if (animEntry != null && animP >= 0f && animP < 1f) {
                        when (animEntry.kind) {
                            CellAnimKind.REVEAL -> {
                                // 0.62 -> 1.06 -> 1.0 pop-in + fade-in (260ms)
                                cellScale = if (animP < 0.7f) {
                                    0.62f + (1.06f - 0.62f) * (animP / 0.7f)
                                } else {
                                    1.06f - 0.06f * ((animP - 0.7f) / 0.3f)
                                }
                                cellAlpha = (animP * 2.2f).coerceIn(0f, 1f)
                            }
                            CellAnimKind.FLAG -> {
                                // 0 -> 1.18 -> 1.0 scale + -35° -> 7° -> 0° rotation (180ms)
                                if (animP < 0.65f) {
                                    val t = animP / 0.65f
                                    flagScale = 1.18f * t
                                    flagRotDeg = -35f + 42f * t
                                } else {
                                    val t = (animP - 0.65f) / 0.35f
                                    flagScale = 1.18f - 0.18f * t
                                    flagRotDeg = 7f * (1f - t)
                                }
                            }
                            CellAnimKind.UNFLAG -> {
                                // 0.84 -> 1.045 -> 1.0 bounce + fade-in (120ms)
                                cellScale = if (animP < 0.6f) {
                                    0.84f + (1.045f - 0.84f) * (animP / 0.6f)
                                } else {
                                    1.045f - 0.045f * ((animP - 0.6f) / 0.4f)
                                }
                                cellAlpha = (0.35f + 0.65f * animP).coerceIn(0f, 1f)
                            }
                            CellAnimKind.EXPLODE -> {
                                // 1 -> 1.25 -> 0.96 -> 1 within first 350ms of 600ms total
                                val ep = (animP * 600f / 350f).coerceIn(0f, 1f)
                                cellScale = when {
                                    ep < 0.35f -> 1f + 0.25f * (ep / 0.35f)
                                    ep < 0.72f -> 1.25f - 0.29f * ((ep - 0.35f) / 0.37f)
                                    else -> 0.96f + 0.04f * ((ep - 0.72f) / 0.28f)
                                }
                            }
                            CellAnimKind.MINE_REVEAL -> {
                                cellScale = 0.72f + 0.28f * animP
                                cellAlpha = (animP * 2f).coerceIn(0f, 1f)
                            }
                            CellAnimKind.HINT_FLASH -> Unit
                        }
                    }

                    val bg = when {
                        explodedIndex == idx -> palette.boom
                        isRev && value == -1 -> palette.mineBg
                        isRev -> palette.open
                        isFlag && isWrong -> palette.mineBg
                        isFlag -> palette.flaggedBg
                        isQst -> palette.questionBg
                        else -> palette.hidden
                    }

                    val cx = x + inner / 2f
                    val cy = y + inner / 2f

                    // Unrevealed bottom shadow layer
                    if (!isRev && !isPressing) {
                        drawRoundRect(
                            color = shadowColor,
                            topLeft = Offset(x, y + (cellSize * 0.045f).coerceIn(1f, 2.5f)),
                            size = Size(inner, inner),
                            cornerRadius = radius,
                        )
                    }

                    withTransform({
                        if (cellScale != 1f) {
                            scale(cellScale, cellScale, pivot = Offset(cx, cy))
                        }
                    }) {
                        drawRoundRect(
                            color = bg.copy(alpha = bg.alpha * cellAlpha),
                            topLeft = Offset(x, y),
                            size = Size(inner, inner),
                            cornerRadius = radius,
                        )
                        drawRoundRect(
                            color = palette.cellBorder,
                            topLeft = Offset(x, y),
                            size = Size(inner, inner),
                            cornerRadius = radius,
                            style = Stroke(width = 1f),
                        )

                        if (isRev) {
                            if (value == -1) {
                                val mineTint = if (explodedIndex == idx) Color.White else palette.mineFg
                                drawMineIcon(cx, cy, inner * 0.63f, mineTint)
                            } else if (value in 1..8) {
                                // Inverse-scale text during reveal animation for crisp typography
                                val inv = if (cellScale > 0.01f) 1f / cellScale else 1f
                                textPaint.textSize = baseTextSize * inv
                                textPaint.color = numPalette[value - 1].toArgb()
                                val baseline = (textPaint.descent() + textPaint.ascent()) / 2f
                                drawContext.canvas.nativeCanvas.drawText(
                                    value.toString(),
                                    cx,
                                    cy - baseline,
                                    textPaint,
                                )
                            }
                        } else if (isFlag) {
                            val alpha = if (isWrong) 0.42f else 1f
                            withTransform({
                                if (flagScale != 1f) scale(flagScale, flagScale, pivot = Offset(cx, cy))
                                if (flagRotDeg != 0f) rotate(flagRotDeg, pivot = Offset(cx, cy))
                            }) {
                                drawFlagPoly(cx, cy, inner * 0.60f, palette.flag.copy(alpha = alpha))
                            }
                            if (isWrong) {
                                drawCrossIcon(cx, cy, inner * 0.66f, palette.wrong)
                            }
                        } else if (isQst) {
                            drawQuestionIcon(cx, cy, inner * 0.60f, hintColor)
                        }
                    }

                    // Explosion expanding ripple ring
                    if (animEntry?.kind == CellAnimKind.EXPLODE && animP in 0f..1f) {
                        val rippleR = inner * (0.4f + animP * 1.4f)
                        drawCircle(
                            color = Color(0xFFB3261E).copy(alpha = (1f - animP) * 0.55f),
                            radius = rippleR,
                            center = Offset(cx, cy),
                            style = Stroke(width = (cellSize * 0.08f).coerceIn(2f, 5f)),
                        )
                    }

                    // Hint / Hint-Flash / Chord Hint-Dim overlay
                    if (hintCellIndex == idx && !isRev) {
                        drawRoundRect(
                            color = hintColor,
                            topLeft = Offset(x + 1f, y + 1f),
                            size = Size((inner - 2f).coerceAtLeast(1f), (inner - 2f).coerceAtLeast(1f)),
                            cornerRadius = radius,
                            style = Stroke(width = (cellSize * 0.09f).coerceIn(2f, 5f)),
                        )
                        if (animEntry?.kind == CellAnimKind.HINT_FLASH && animP in 0f..1f) {
                            val ringScale = 1f + 1.2f * animP // 1.0 -> 2.2
                            val ringSize = inner * ringScale
                            drawRoundRect(
                                color = hintColor.copy(alpha = (1f - animP) * 0.72f),
                                topLeft = Offset(cx - ringSize / 2f, cy - ringSize / 2f),
                                size = Size(ringSize, ringSize),
                                cornerRadius = CornerRadius(cornerPx * ringScale),
                                style = Stroke(width = (cellSize * 0.07f).coerceIn(1.5f, 4f)),
                            )
                        }
                    } else if (isChordHint && !isRev && !isFlag) {
                        val matched = animator?.chordHintMatched == true
                        drawRoundRect(
                            color = if (matched) hintColor.copy(alpha = 0.85f) else colors.outline.copy(alpha = 0.60f),
                            topLeft = Offset(x + 1f, y + 1f),
                            size = Size((inner - 2f).coerceAtLeast(1f), (inner - 2f).coerceAtLeast(1f)),
                            cornerRadius = radius,
                            style = Stroke(width = (cellSize * 0.07f).coerceIn(1.5f, 3.5f)),
                        )
                    }
                }
            }

            // Replay cursor FX (halo ring + inner pointer dot)
            if (replayCursor != null) {
                val rx = originX + (replayCursor.first.toFloat() * cellSize)
                val ry = originY + (replayCursor.second.toFloat() * cellSize)
                val dotR = (cellSize * 0.20f).coerceIn(4.5f, 14f)
                drawCircle(
                    color = hintColor.copy(alpha = 0.22f),
                    radius = dotR * 1.9f,
                    center = Offset(rx, ry),
                )
                drawCircle(
                    color = Color.White.copy(alpha = 0.94f),
                    radius = dotR,
                    center = Offset(rx, ry),
                )
                drawCircle(
                    color = hintColor,
                    radius = dotR,
                    center = Offset(rx, ry),
                    style = HINT_DOT_STROKE,
                )
            }
        }
    }
}

private val HINT_DOT_STROKE = Stroke(width = 2.5f)

private val FLAG_UNIT_PATH: Path by lazy {
    Path().apply {
        FLAG_POLY.forEachIndexed { idx, (px, py) ->
            val x = px - 0.5f
            val y = py - 0.5f
            if (idx == 0) moveTo(x, y) else lineTo(x, y)
        }
        close()
    }
}

private fun DrawScope.drawFlagPoly(cx: Float, cy: Float, size: Float, color: Color) {
    drawContext.canvas.save()
    drawContext.canvas.translate(cx, cy)
    drawContext.canvas.scale(size, size)
    drawPath(path = FLAG_UNIT_PATH, color = color)
    drawContext.canvas.restore()
}

/**
 * Draws Web `P_MINE_RAYS` + central circle + specular highlight ellipse inside a 24x24 viewport.
 */
private fun DrawScope.drawMineIcon(cx: Float, cy: Float, size: Float, color: Color) {
    val s = size / 24f
    translate(left = cx - size / 2f, top = cy - size / 2f) {
        drawScale(scaleX = s, scaleY = s, pivot = Offset.Zero) {
            val rayStroke = Stroke(width = 1.9f, cap = StrokeCap.Round)
            val rays = listOf(
                Offset(12f, 1.5f) to Offset(12f, 4.5f),
                Offset(12f, 19.5f) to Offset(12f, 22.5f),
                Offset(1.5f, 12f) to Offset(4.5f, 12f),
                Offset(19.5f, 12f) to Offset(22.5f, 12f),
                Offset(4.58f, 4.58f) to Offset(6.70f, 6.70f),
                Offset(19.42f, 19.42f) to Offset(17.30f, 17.30f),
                Offset(19.42f, 4.58f) to Offset(17.30f, 6.70f),
                Offset(4.58f, 19.42f) to Offset(6.70f, 17.30f),
            )
            rays.forEach { (a, b) -> drawLine(color = color, start = a, end = b, strokeWidth = rayStroke.width, cap = rayStroke.cap) }
            drawCircle(color = color, radius = 5.8f, center = Offset(12f, 12f))
            withTransform({
                rotate(degrees = -35f, pivot = Offset(9.8f, 9.8f))
            }) {
                drawOval(
                    color = Color.White.copy(alpha = 0.35f),
                    topLeft = Offset(9.8f - 1.6f, 9.8f - 1.0f),
                    size = Size(3.2f, 2.0f),
                )
            }
        }
    }
}

/**
 * Draws Web `P_Q` question mark path inside a 24x24 viewport.
 */
private fun DrawScope.drawQuestionIcon(cx: Float, cy: Float, size: Float, color: Color) {
    val s = size / 24f
    translate(left = cx - size / 2f, top = cy - size / 2f) {
        drawScale(scaleX = s, scaleY = s, pivot = Offset.Zero) {
            val qPath = Path().apply {
                moveTo(9f, 9f)
                cubicTo(9f, 6.8f, 10.6f, 5.5f, 12.2f, 5.5f)
                cubicTo(14.1f, 5.5f, 15.5f, 6.8f, 15.5f, 8.7f)
                cubicTo(15.5f, 10.2f, 14.5f, 11.2f, 13.38f, 12f)
                cubicTo(12.4f, 12.7f, 12f, 13.1f, 12f, 14f)
            }
            drawPath(
                path = qPath,
                color = color,
                style = Stroke(width = 2.2f, cap = StrokeCap.Round),
            )
            drawCircle(color = color, radius = 1.2f, center = Offset(12f, 18f))
        }
    }
}

/**
 * Draws Web `P_X` cross path inside a 24x24 viewport for wrong flags.
 */
private fun DrawScope.drawCrossIcon(cx: Float, cy: Float, size: Float, color: Color) {
    val s = size / 24f
    translate(left = cx - size / 2f, top = cy - size / 2f) {
        drawScale(scaleX = s, scaleY = s, pivot = Offset.Zero) {
            drawLine(color = color, start = Offset(18f, 6f), end = Offset(6f, 18f), strokeWidth = 2.4f, cap = StrokeCap.Round)
            drawLine(color = color, start = Offset(6f, 6f), end = Offset(18f, 18f), strokeWidth = 2.4f, cap = StrokeCap.Round)
        }
    }
}
