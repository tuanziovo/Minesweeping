package com.minesweeper.game.ui.board

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import com.minesweeper.game.core.NumberPaletteKind
import com.minesweeper.game.ui.theme.numberColors
import kotlin.math.min

/**
 * Pure Compose Canvas renderer for both live gameplay and replay frames.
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
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val numPalette = remember(numberPalette, isDark) { numberColors(numberPalette, isDark) }
    val unrevealedColor = colors.surfaceVariant
    val revealedColor = colors.surface
    val borderColor = colors.outline.copy(alpha = 0.28f)
    val flagColor = Color(0xFFEF4444)
    val mineColor = if (isDark) Color(0xFFE2E8F0) else Color(0xFF1E293B)
    val explodeBg = Color(0xFFDC2626).copy(alpha = 0.85f)
    val hintColor = colors.primary

    val textPaint = remember {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            textAlign = Paint.Align.CENTER
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
    }

    Canvas(modifier = modifier.fillMaxSize()) {
        if (rows <= 0 || cols <= 0) return@Canvas
        val pad = 12f
        val availW = (size.width - pad * 2f).coerceAtLeast(1f)
        val availH = (size.height - pad * 2f).coerceAtLeast(1f)
        val baseCell = min(availW / cols, availH / rows)
        val cellSize = baseCell * scale
        val boardW = cellSize * cols
        val boardH = cellSize * rows
        val originX = (size.width - boardW) / 2f + offset.x
        val originY = (size.height - boardH) / 2f + offset.y
        val gap = (cellSize * 0.06f).coerceIn(1f, 3.5f)
        val inner = (cellSize - gap).coerceAtLeast(1f)
        val radius = CornerRadius((cellSize * 0.14f).coerceIn(2f, 8f))

        textPaint.textSize = (cellSize * 0.56f).coerceAtLeast(8f)
        val textBaselineOffset = (textPaint.descent() + textPaint.ascent()) / 2f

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

                val bg = when {
                    explodedIndex == idx -> explodeBg
                    isRev -> revealedColor
                    else -> unrevealedColor
                }
                drawRoundRect(
                    color = bg,
                    topLeft = Offset(x, y),
                    size = Size(inner, inner),
                    cornerRadius = radius,
                )
                drawRoundRect(
                    color = borderColor,
                    topLeft = Offset(x, y),
                    size = Size(inner, inner),
                    cornerRadius = radius,
                    style = Stroke(width = 1f),
                )

                val cx = x + inner / 2f
                val cy = y + inner / 2f

                if (isRev) {
                    if (value == -1) {
                        val mRadius = inner * 0.24f
                        drawCircle(
                            color = if (explodedIndex == idx) Color.White else mineColor,
                            radius = mRadius,
                            center = Offset(cx, cy),
                        )
                    } else if (value in 1..8) {
                        textPaint.color = numPalette[value - 1].toArgb()
                        drawContext.canvas.nativeCanvas.drawText(
                            value.toString(),
                            cx,
                            cy - textBaselineOffset,
                            textPaint,
                        )
                    }
                } else if (isFlag) {
                    val poleX = cx - inner * 0.14f
                    drawLine(
                        color = mineColor,
                        start = Offset(poleX, cy + inner * 0.28f),
                        end = Offset(poleX, cy - inner * 0.26f),
                        strokeWidth = (inner * 0.07f).coerceAtLeast(1.5f),
                    )
                    val flagPath = Path().apply {
                        moveTo(poleX, cy - inner * 0.26f)
                        lineTo(poleX + inner * 0.36f, cy - inner * 0.10f)
                        lineTo(poleX, cy + inner * 0.06f)
                        close()
                    }
                    drawPath(path = flagPath, color = flagColor)
                    if (isWrong) {
                        drawLine(
                            color = Color(0xFFDC2626),
                            start = Offset(x + inner * 0.18f, y + inner * 0.18f),
                            end = Offset(x + inner * 0.82f, y + inner * 0.82f),
                            strokeWidth = (inner * 0.1f).coerceAtLeast(2f),
                        )
                        drawLine(
                            color = Color(0xFFDC2626),
                            start = Offset(x + inner * 0.82f, y + inner * 0.18f),
                            end = Offset(x + inner * 0.18f, y + inner * 0.82f),
                            strokeWidth = (inner * 0.1f).coerceAtLeast(2f),
                        )
                    }
                } else if (isQst) {
                    textPaint.color = colors.onSurfaceVariant.toArgb()
                    drawContext.canvas.nativeCanvas.drawText(
                        "?",
                        cx,
                        cy - textBaselineOffset,
                        textPaint,
                    )
                }

                if (hintCellIndex == idx && !isRev) {
                    drawRoundRect(
                        color = hintColor,
                        topLeft = Offset(x + 1f, y + 1f),
                        size = Size((inner - 2f).coerceAtLeast(1f), (inner - 2f).coerceAtLeast(1f)),
                        cornerRadius = radius,
                        style = Stroke(width = (cellSize * 0.09f).coerceIn(2f, 5f)),
                    )
                }
            }
        }

        // Replay pointer dot
        if (replayCursor != null) {
            val rx = originX + (replayCursor.first.toFloat() * cellSize)
            val ry = originY + (replayCursor.second.toFloat() * cellSize)
            drawCircle(
                color = Color.White.copy(alpha = 0.92f),
                radius = (cellSize * 0.22f).coerceIn(5f, 16f),
                center = Offset(rx, ry),
            )
            drawCircle(
                color = hintColor,
                radius = (cellSize * 0.22f).coerceIn(5f, 16f),
                center = Offset(rx, ry),
                style = Stroke(width = 2.5f),
            )
        }
    }
}
