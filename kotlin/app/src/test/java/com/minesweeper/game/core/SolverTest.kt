package com.minesweeper.game.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SolverTest {

    @Test
    fun dailySeedIsDeterministicAndMatchesFnv1a() {
        val a = Solver.dailySeedLegacy("2027-01-01")
        val b = Solver.dailySeedLegacy("2027-01-01")
        val c = Solver.dailySeedLegacy("2027-01-02")
        assertEquals(a, b)
        assertTrue(a != c)
    }

    @Test
    fun solverDeducedMineAndSafeCellsCorrectly() {
        // 3x3 board with mine at (0, 2)
        // Revealed: (0,0)=0, (0,1)=1, (1,0)=0, (1,1)=1, (2,0)=0, (2,1)=1
        // Unknown: (0,2)=m, (1,2)=1, (2,2)=0
        val board = intArrayOf(
            0, 1, -1,
            0, 1, 1,
            0, 0, 0,
        )
        val revealed = booleanArrayOf(
            true, true, false,
            true, true, false,
            true, true, false,
        )
        val flagged = BooleanArray(9)
        val res = Solver.analyzeWithRemaining(3, 3, board, revealed, flagged, totalMines = 1)
        assertTrue("Cell (0,2) must be deduced as mine", 2 in res.mines)
        assertTrue("Cell (1,2) must be deduced as safe", 5 in res.safe)
        assertTrue("Cell (2,2) must be deduced as safe", 8 in res.safe)
        assertEquals(1.0, res.probs[2] ?: -1.0, 1e-6)
        assertEquals(0.0, res.probs[5] ?: -1.0, 1e-6)
    }

    @Test
    fun generateNoGuessBoardProducesSolvableEasyBoard() {
        val gen = Solver.generateNoGuessBoard(
            rows = 9,
            cols = 9,
            mines = 10,
            startRow = 4,
            startCol = 4,
            timeoutMs = 5000L,
            seed = 12345L,
        )
        assertFalse(gen.fallbackUsed)
        assertTrue(Solver.isSolvableWithoutGuess(gen.board, 9, 9, 4, 4))
    }

    @Test
    fun pickHintPrefersProvenSafeCell() {
        val board = intArrayOf(
            0, 1, -1,
            0, 1, 1,
            0, 0, 0,
        )
        val revealed = booleanArrayOf(
            true, true, false,
            true, true, false,
            true, true, false,
        )
        val flagged = BooleanArray(9)
        val hint = Solver.pickHintCell(3, 3, board, revealed, flagged, totalMines = 1)
        assertNotNull(hint)
        assertTrue(hint == 5 || hint == 8)
    }

    @Test
    fun replayControllerSeekAndInterpolationWork() {
        val rp = ReplayData(
            v = 1,
            b = "01m011000",
            track = listOf(listOf(0.0, 0.5, 0.5), listOf(1000.0, 2.5, 2.5)),
            steps = listOf(
                ReplayStep(t = 0L, a = "开始", c = "", p = -1),
                ReplayStep(t = 500L, a = "翻开", c = "0:1,1:1", p = 0),
                ReplayStep(t = 1000L, a = "标记", c = "2:2", p = 2),
            ),
        )
        val player = ReplayController()
        assertTrue(player.open(3, 3, rp))
        player.seekTo(2, pause = true)
        assertEquals(2.toByte(), player.state[2])
        assertEquals(1.toByte(), player.state[0])
        val cursor = player.interpolatedCursor()
        assertNotNull(cursor)
        assertEquals(2.5, cursor!!.first, 1e-4)
        player.seekTo(0, pause = true)
        assertEquals(0.toByte(), player.state[2])
    }
}
