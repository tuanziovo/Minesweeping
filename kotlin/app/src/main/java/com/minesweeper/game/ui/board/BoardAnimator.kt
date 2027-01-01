package com.minesweeper.game.ui.board

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.setValue
import kotlin.math.hypot
import androidx.compose.runtime.mutableStateOf

enum class CellAnimKind(val durationMs: Long) {
    REVEAL(260L),
    FLAG(180L),
    UNFLAG(120L),
    EXPLODE(600L),
    MINE_REVEAL(120L),
    HINT_FLASH(1000L),
}

data class CellAnimEntry(
    val kind: CellAnimKind,
    val startMs: Long,
    val delayMs: Long = 0L,
) {
    fun progressAt(nowMs: Long): Float {
        val elapsed = nowMs - startMs - delayMs
        if (elapsed < 0L) return -1f
        return (elapsed.toFloat() / kind.durationMs.toFloat()).coerceIn(0f, 1f)
    }

    fun isFinished(nowMs: Long): Boolean = nowMs >= startMs + delayMs + kind.durationMs
}

/**
 * Standalone animation state machine extracted from `GameViewModel` so live
 * reveal waves, flag pops, explosion ripples, pressing states, and chord hints
 * run independently of ViewModel state snapshots.
 */
@Stable
class BoardAnimator {
    private val activeAnims = HashMap<Int, CellAnimEntry>()
    var pressingIndex: Int? by mutableStateOf(null)
        private set
    val chordHints = HashSet<Int>()
    var chordHintMatched: Boolean by mutableStateOf(false)
        private set
    var frameTickMs by mutableLongStateOf(0L)
        private set
    var triggerVersion by mutableLongStateOf(0L)
        private set

    fun trigger(cellIndex: Int, kind: CellAnimKind, nowMs: Long, delayMs: Long = 0L) {
        activeAnims[cellIndex] = CellAnimEntry(kind = kind, startMs = nowMs, delayMs = delayMs)
        frameTickMs = nowMs
        triggerVersion += 1L
    }

    fun triggerWave(
        coords: List<Pair<Int, Int>>,
        cols: Int,
        originRow: Int,
        originCol: Int,
        kind: CellAnimKind,
        nowMs: Long,
        stepDelayMs: Long = 22L,
        maxDelayMs: Long = 320L,
    ) {
        for ((r, c) in coords) {
            val idx = r * cols + c
            val dist = hypot((r - originRow).toDouble(), (c - originCol).toDouble())
            val delay = (dist * stepDelayMs).toLong().coerceAtMost(maxDelayMs)
            activeAnims[idx] = CellAnimEntry(kind = kind, startMs = nowMs, delayMs = delay)
        }
        frameTickMs = nowMs
        triggerVersion += 1L
    }

    fun setPressing(index: Int?) {
        pressingIndex = index
    }

    fun setChordHints(indices: Collection<Int>, matched: Boolean) {
        chordHints.clear()
        chordHints.addAll(indices)
        chordHintMatched = matched
    }

    fun clearChordHints() {
        chordHints.clear()
        chordHintMatched = false
    }

    fun clearActiveSilent() {
        activeAnims.clear()
    }

    fun clearAll() {
        activeAnims.clear()
        pressingIndex = null
        chordHints.clear()
        chordHintMatched = false
        triggerVersion += 1L
    }

    fun entryFor(cellIndex: Int): CellAnimEntry? = activeAnims[cellIndex]

    fun hasActiveAnimations(nowMs: Long): Boolean {
        val it = activeAnims.entries.iterator()
        while (it.hasNext()) {
            if (it.next().value.isFinished(nowMs)) {
                it.remove()
            }
        }
        return activeAnims.isNotEmpty()
    }

    fun advanceFrame(nowMs: Long): Boolean {
        frameTickMs = nowMs
        return hasActiveAnimations(nowMs)
    }

    fun activeCount(): Int = activeAnims.size
}
