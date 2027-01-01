package com.minesweeper.game.core

/**
 * Pure Kotlin replay playback controller supporting 0.5x - 4x speed,
 * base36 state diffs, timeline seeking, and cursor track interpolation.
 */
class ReplayController {
    var active: Boolean = false
        private set
    var rows: Int = 0
        private set
    var cols: Int = 0
        private set
    var board: String = ""
        private set
    var state: ByteArray = ByteArray(0)
        private set
    var wrongFlags: BooleanArray = BooleanArray(0)
        private set
    var explodedIndex: Int? = null
        private set
    var mineTotal: Int = 0
        private set

    var timeline: LongArray = LongArray(0)
        private set
    var track: List<List<Double>> = emptyList()
        private set
    var actions: List<String> = emptyList()
        private set
    var changes: List<String> = emptyList()
        private set
    var positions: List<Int> = emptyList()
        private set

    var finalTimeMs: Long = 0L
        private set
    var shownIndex: Int = -1
        private set
    var playheadMs: Double = 0.0
        private set
    var playing: Boolean = false
        private set
    var speed: Float = 1.0f
        private set

    val stepCount: Int get() = actions.size

    fun open(rows: Int, cols: Int, replay: ReplayData): Boolean {
        close()
        if (replay.v != 1 || rows <= 0 || cols <= 0 || replay.b.length != rows * cols || replay.steps.isEmpty()) {
            return false
        }
        val n = rows * cols
        val tl = LongArray(replay.steps.size)
        val actList = ArrayList<String>(replay.steps.size)
        val chgList = ArrayList<String>(replay.steps.size)
        val posList = ArrayList<Int>(replay.steps.size)
        var prev: Long? = null

        replay.steps.forEachIndexed { idx, step ->
            var t = step.t
            if (prev != null && t < prev!!) {
                t = prev!!
            }
            tl[idx] = t
            prev = t
            actList += step.a
            chgList += step.c
            posList += step.p
        }

        val resolvedTrack = if (replay.track.isNotEmpty()) {
            replay.track
        } else {
            // Reconstruct visible pointer path from step positions when older replays lack a track
            buildList {
                for (i in posList.indices) {
                    val stored = posList[i]
                    val cell = if (stored in 0 until n) {
                        stored
                    } else {
                        chgList[i]
                            .substringBefore(',')
                            .substringBefore(':', missingDelimiterValue = "")
                            .toIntOrNull(36)
                            ?.takeIf { it in 0 until n }
                    }
                    if (cell != null) {
                        add(
                            listOf(
                                tl[i].toDouble(),
                                (cell % cols).toDouble() + 0.5,
                                (cell / cols).toDouble() + 0.5,
                            )
                        )
                    }
                }
            }
        }

        this.active = true
        this.rows = rows
        this.cols = cols
        this.board = replay.b
        this.state = ByteArray(n)
        this.wrongFlags = BooleanArray(n)
        this.explodedIndex = null
        this.mineTotal = replay.b.count { it == 'm' }
        this.timeline = tl
        this.track = resolvedTrack
        this.actions = actList
        this.changes = chgList
        this.positions = posList
        this.finalTimeMs = tl.lastOrNull() ?: 0L
        this.shownIndex = -1
        this.playheadMs = 0.0
        this.playing = false
        this.speed = 1.0f
        showTo(0)
        return true
    }

    fun close() {
        active = false
        playing = false
    }

    fun setSpeed(multiplier: Float) {
        speed = multiplier.coerceIn(0.5f, 4.0f)
    }

    fun togglePlay() {
        if (!active || actions.isEmpty()) return
        if (playing) {
            playing = false
            return
        }
        if (shownIndex >= actions.lastIndex) {
            playheadMs = timeline.firstOrNull()?.toDouble() ?: 0.0
            showTo(0)
        }
        playing = true
    }

    fun seekTo(stepIndex: Int, pause: Boolean = false) {
        if (!active || actions.isEmpty()) return
        if (pause) playing = false
        val clamped = stepIndex.coerceIn(0, actions.lastIndex)
        playheadMs = timeline[clamped].toDouble()
        showTo(clamped)
    }

    fun tick(deltaMs: Long) {
        if (!active || !playing || timeline.isEmpty()) return
        playheadMs = (playheadMs + deltaMs.coerceAtLeast(0L) * speed.toDouble())
            .coerceAtMost(finalTimeMs.toDouble())
        var idx = shownIndex.coerceAtLeast(0)
        while (idx + 1 < timeline.size && timeline[idx + 1].toDouble() < playheadMs) {
            idx += 1
        }
        if (playheadMs >= finalTimeMs.toDouble()) {
            idx = timeline.lastIndex
            playing = false
        }
        if (idx != shownIndex) {
            showTo(idx)
        }
    }

    fun interpolatedCursor(): Pair<Double, Double>? {
        if (track.isEmpty()) return null
        if (track.size == 1 || playheadMs <= track.first()[0]) {
            return track.first()[1] to track.first()[2]
        }
        if (playheadMs >= track.last()[0]) {
            return track.last()[1] to track.last()[2]
        }
        for (i in 0 until track.lastIndex) {
            val a = track[i]
            val b = track[i + 1]
            if (playheadMs in a[0]..b[0]) {
                val span = (b[0] - a[0]).coerceAtLeast(1e-6)
                val t = (playheadMs - a[0]) / span
                return (a[1] + (b[1] - a[1]) * t) to (a[2] + (b[2] - a[2]) * t)
            }
        }
        return track.last()[1] to track.last()[2]
    }

    private fun showTo(targetIdx: Int) {
        val n = rows * cols
        val clamped = targetIdx.coerceIn(0, actions.lastIndex)
        if (clamped < shownIndex || shownIndex < 0) {
            state = ByteArray(n)
            wrongFlags = BooleanArray(n)
            explodedIndex = null
            shownIndex = -1
        }
        for (i in (shownIndex + 1)..clamped) {
            val chg = changes[i]
            if (chg.isNotEmpty()) {
                for (token in chg.split(',')) {
                    val colon = token.indexOf(':')
                    if (colon <= 0 || colon == token.lastIndex) continue
                    val cellIdx = token.substring(0, colon).toIntOrNull(36) ?: continue
                    val code = token.substring(colon + 1).toIntOrNull() ?: continue
                    if (cellIdx in 0 until n) {
                        state[cellIdx] = code.toByte()
                        if (code == 1 && board[cellIdx] == 'm' && explodedIndex == null) {
                            val clicked = positions.getOrNull(i)
                            explodedIndex = if (clicked != null && clicked in 0 until n && board[clicked] == 'm') {
                                clicked
                            } else {
                                cellIdx
                            }
                        }
                    }
                }
            }
        }
        // Mark wrong flags on terminal loss frame
        for (i in 0 until n) {
            wrongFlags[i] = explodedIndex != null && state[i] == 2.toByte() && board[i] != 'm'
        }
        shownIndex = clamped
    }
}
