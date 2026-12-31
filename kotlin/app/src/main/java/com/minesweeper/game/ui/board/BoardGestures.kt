package com.minesweeper.game.ui.board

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
import kotlin.math.hypot
import kotlin.math.min

/**
 * Unified board gesture modifier handling:
 * - Single tap (reveal or chord if tapping an already revealed number)
 * - Configurable long press (flag / question mark)
 * - Two-finger pinch zoom & clamped drag pan
 *
 * Uses [rememberCoroutineScope] for the long-press timer so we never invoke
 * `coroutineScope {}` inside Compose's restricted `AwaitPointerEventScope`.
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
): Modifier = composed {
    val curScale by rememberUpdatedState(scale)
    val curOffset by rememberUpdatedState(offset)
    val curDelay by rememberUpdatedState(longPressDelayMs)
    val curTransform by rememberUpdatedState(onTransform)
    val curTap by rememberUpdatedState(onTapCell)
    val curLongPress by rememberUpdatedState(onLongPressCell)
    val scope = rememberCoroutineScope()

    pointerInput(rows, cols) {
        if (rows <= 0 || cols <= 0) return@pointerInput

        fun hitTest(pos: Offset): Pair<Int, Int>? {
            val pad = 12f
            val availW = (size.width - pad * 2f).coerceAtLeast(1f)
            val availH = (size.height - pad * 2f).coerceAtLeast(1f)
            val cellSize = min(availW / cols, availH / rows) * curScale
            val boardW = cellSize * cols
            val boardH = cellSize * rows
            val originX = (size.width - boardW) / 2f + curOffset.x
            val originY = (size.height - boardH) / 2f + curOffset.y
            val c = ((pos.x - originX) / cellSize).toInt()
            val r = ((pos.y - originY) / cellSize).toInt()
            return if (r in 0 until rows && c in 0 until cols) r to c else null
        }

        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            val startPos = down.position
            var longPressed = false
            var movedBeyondSlop = false
            var multiTouch = false
            val slop = viewConfiguration.touchSlop

            val longPressJob = scope.launch {
                delay(curDelay.coerceIn(100L, 1000L))
                if (!movedBeyondSlop && !multiTouch) {
                    hitTest(startPos)?.let { (r, c) ->
                        longPressed = true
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
                        if (!longPressed && !movedBeyondSlop && !multiTouch) {
                            hitTest(startPos)?.let { (r, c) -> curTap(r, c) }
                        }
                        break
                    }
                    if (pressed.size >= 2) {
                        multiTouch = true
                        longPressJob.cancel()
                        val zoom = event.calculateZoom()
                        val pan = event.calculatePan()
                        val nextScale = (curScale * zoom).coerceIn(0.8f, 4.0f)
                        val maxPanX = size.width * (nextScale - 0.5f) * 0.5f
                        val maxPanY = size.height * (nextScale - 0.5f) * 0.5f
                        val clamped = Offset(
                            x = (curOffset.x + pan.x).coerceIn(-maxPanX, maxPanX),
                            y = (curOffset.y + pan.y).coerceIn(-maxPanY, maxPanY),
                        )
                        curTransform(nextScale, clamped)
                        event.changes.forEach { it.consume() }
                    } else {
                        val curPos = pressed[0].position
                        val dist = hypot(curPos.x - startPos.x, curPos.y - startPos.y)
                        if (!multiTouch && dist > slop) {
                            movedBeyondSlop = true
                            longPressJob.cancel()
                            val pan = event.calculatePan()
                            if (curScale > 1.05f) {
                                val maxPanX = size.width * (curScale - 0.5f) * 0.5f
                                val maxPanY = size.height * (curScale - 0.5f) * 0.5f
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
            }
        }
    }
}
