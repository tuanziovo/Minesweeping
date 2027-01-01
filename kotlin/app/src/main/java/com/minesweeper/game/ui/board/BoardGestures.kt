package com.minesweeper.game.ui.board

import kotlinx.coroutines.isActive
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.min

/**
 * Pure hit-test function for mapping pointer coordinates to a board cell.
 * Uses full cell bounds (including visual gap edge) for forgiving touch accuracy.
 */
fun hitTestBoardCell(
    posX: Float,
    posY: Float,
    width: Float,
    height: Float,
    rows: Int,
    cols: Int,
    scale: Float,
    offsetX: Float,
    offsetY: Float,
    pad: Float = 4f,
): Pair<Int, Int>? {
    if (rows <= 0 || cols <= 0 || width <= 0f || height <= 0f || scale <= 0f) return null
    val availW = (width - pad * 2f).coerceAtLeast(1f)
    val availH = (height - pad * 2f).coerceAtLeast(1f)
    val cellSize = min(availW / cols, availH / rows) * scale
    val boardW = cellSize * cols
    val boardH = cellSize * rows
    val originX = (width - boardW) / 2f + offsetX
    val originY = (height - boardH) / 2f + offsetY
    val c = floor((posX - originX) / cellSize).toInt()
    val r = floor((posY - originY) / cellSize).toInt()
    return if (r in 0 until rows && c in 0 until cols) r to c else null
}

/**
 * Unified board gesture modifier handling:
 * - Press start / end callbacks (drives pressing animation & chord preview)
 * - Single tap (reveal or chord if tapping an already revealed number)
 * - Configurable long press (flag / question mark)
 * - Two-finger pinch zoom & clamped drag pan
 */
fun Modifier.boardGestures(
    rows: Int,
    cols: Int,
    scale: Float,
    offset: Offset,
    longPressDelayMs: Long,
    onTransform: (newScale: Float, newOffset: Offset) -> Unit,
    onTapCell: (row: Int, col: Int) -> Unit,
    onLongPressCell: (row: Int, col: Int) -> Unit,
    onPressStart: (row: Int, col: Int) -> Unit = { _, _ -> },
    onPressEnd: () -> Unit = {},
    onTransformEnd: () -> Unit = {},
): Modifier = composed {
    val curScale by rememberUpdatedState(scale)
    val curOffset by rememberUpdatedState(offset)
    val curDelay by rememberUpdatedState(longPressDelayMs)
    val curTransform by rememberUpdatedState(onTransform)
    val curTap by rememberUpdatedState(onTapCell)
    val curLongPress by rememberUpdatedState(onLongPressCell)
    val curPressStart by rememberUpdatedState(onPressStart)
    val curPressEnd by rememberUpdatedState(onPressEnd)
    val curTransformEnd by rememberUpdatedState(onTransformEnd)
    val scope = rememberCoroutineScope()

    pointerInput(rows, cols) {
        if (rows <= 0 || cols <= 0) return@pointerInput

        fun hitTest(pos: Offset): Pair<Int, Int>? = hitTestBoardCell(
            posX = pos.x,
            posY = pos.y,
            width = size.width.toFloat(),
            height = size.height.toFloat(),
            rows = rows,
            cols = cols,
            scale = curScale,
            offsetX = curOffset.x,
            offsetY = curOffset.y,
        )

        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            val startPos = down.position
            var longPressed = false
            var movedBeyondSlop = false
            var multiTouch = false
            var prevPointerCount = 1
            val slop = viewConfiguration.touchSlop

            hitTest(startPos)?.let { (r, c) -> curPressStart(r, c) }

            val longPressJob = scope.launch {
                delay(curDelay.coerceIn(100L, 1000L))
                if (isActive && !movedBeyondSlop && !multiTouch) {
                    hitTest(startPos)?.let { (r, c) ->
                        longPressed = true
                        curPressEnd()
                        curLongPress(r, c)
                    }
                }
            }

            try {
                while (true) {
                    val event = awaitPointerEvent()
                    val pressed = event.changes.filter { it.pressed }
                    if (pressed.isEmpty()) {
                        longPressJob.cancel()
                        curPressEnd()
                        if (multiTouch) {
                            curTransformEnd()
                        } else if (!longPressed && !movedBeyondSlop) {
                            hitTest(startPos)?.let { (r, c) -> curTap(r, c) }
                        }
                        break
                    }
                    if (pressed.size >= 2) {
                        multiTouch = true
                        longPressJob.cancel()
                        curPressEnd()
                        val zoom = event.calculateZoom()
                        val pan = event.calculatePan()
                        val centroid = event.calculateCentroid()
                        val center = Offset(size.width * 0.5f, size.height * 0.5f)
                        val oldScale = curScale
                        val nextScale = (oldScale * zoom).coerceIn(0.8f, 4.0f)
                        val ratio = if (oldScale > 0f) nextScale / oldScale else 1f
                        val focusOffset = centroid - center
                        val adjustedOffset = (curOffset - focusOffset) * ratio + focusOffset + pan
                        val maxPanX = (size.width * (nextScale - 1f) * 0.5f).coerceAtLeast(0f)
                        val maxPanY = (size.height * (nextScale - 1f) * 0.5f).coerceAtLeast(0f)
                        val clamped = Offset(
                            x = adjustedOffset.x.coerceIn(-maxPanX, maxPanX),
                            y = adjustedOffset.y.coerceIn(-maxPanY, maxPanY),
                        )
                        curTransform(nextScale, clamped)
                        event.changes.forEach { it.consume() }
                    } else {
                        val pointerCountChanged = pressed.size != prevPointerCount
                        prevPointerCount = pressed.size
                        val curPos = pressed[0].position
                        val dist = hypot(curPos.x - startPos.x, curPos.y - startPos.y)
                        if (multiTouch || dist > slop) {
                            movedBeyondSlop = true
                            longPressJob.cancel()
                            curPressEnd()
                            val pan = if (pointerCountChanged) Offset.Zero else event.calculatePan()
                            if (curScale > 1.05f && pan != Offset.Zero) {
                                val maxPanX = (size.width * (curScale - 1f) * 0.5f).coerceAtLeast(0f)
                                val maxPanY = (size.height * (curScale - 1f) * 0.5f).coerceAtLeast(0f)
                                val clamped = Offset(
                                    x = (curOffset.x + pan.x).coerceIn(-maxPanX, maxPanX),
                                    y = (curOffset.y + pan.y).coerceIn(-maxPanY, maxPanY),
                                )
                                curTransform(curScale, clamped)
                                event.changes.forEach { it.consume() }
                            }
                        }
                    }
                }
            } finally {
                longPressJob.cancel()
                curPressEnd()
            }
        }
    }
}
