package com.minesweeper.game.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GameEngineTest {

    @Test
    fun firstClickSafeZoneContainsNoMines() {
        val settings = Settings(difficulty = Difficulty.EASY)
        val engine = GameEngine(settings)
        val meta = MetaData()
        val result = engine.revealCell(4, 4, settings, meta, randomSeed = 42L)
        assertTrue(result.changed)
        val snap = engine.snapshot()
        assertFalse(snap.firstClick)
        for (dr in -1..1) {
            for (dc in -1..1) {
                val idx = (4 + dr) * snap.cols + (4 + dc)
                assertTrue("Expected safe cell at (${4 + dr}, ${4 + dc})", snap.board[idx] != -1)
            }
        }
    }

    @Test
    fun floodFillOpensConnectedZeroRegionAndNumbers() {
        // 5x5 board with a single mine at (4, 4)
        val board = IntArray(25)
        board[24] = -1
        for (r in 0 until 5) {
            for (c in 0 until 5) {
                val idx = r * 5 + c
                if (board[idx] == -1) continue
                var adj = 0
                GameEngine.forEachNeighbor(r, c, 5, 5) { nr, nc ->
                    if (board[nr * 5 + nc] == -1) adj += 1
                }
                board[idx] = adj
            }
        }
        val settings = Settings(difficulty = Difficulty.CUSTOM, customRows = 5, customCols = 5, customMines = 1)
        val engine = GameEngine(settings)
        val res = engine.applyGeneratedBoardAndReveal(board, 0, 0, false, settings, MetaData())
        assertTrue(res.changed)
        val snap = engine.snapshot()
        assertTrue(snap.gameOver)
        assertEquals(true, snap.settlement?.win)
        assertEquals(24, snap.revealedCount)
    }

    @Test
    fun chordOpensNeighborsWhenFlagCountMatches() {
        val board = IntArray(25)
        board[0] = -1
        for (r in 0 until 5) {
            for (c in 0 until 5) {
                val idx = r * 5 + c
                if (board[idx] == -1) continue
                var adj = 0
                GameEngine.forEachNeighbor(r, c, 5, 5) { nr, nc ->
                    if (board[nr * 5 + nc] == -1) adj += 1
                }
                board[idx] = adj
            }
        }
        val settings = Settings(difficulty = Difficulty.CUSTOM, customRows = 5, customCols = 5, customMines = 1)
        val engine = GameEngine(settings)
        engine.applyGeneratedBoardAndReveal(board, 1, 1, false, settings, MetaData())
        engine.toggleFlag(0, 0, settings)
        val chordRes = engine.chordCell(1, 1, settings, MetaData())
        assertTrue(chordRes.changed)
        val snap = engine.snapshot()
        assertTrue(snap.revealed[1])
        assertTrue(snap.revealed[5])
        assertTrue(snap.gameOver)
        assertEquals(true, snap.settlement?.win)
    }

    @Test
    fun undoStackEnforcesFiftyStepLimitAndConfirmation() {
        var now = 1000L
        val settings = Settings(difficulty = Difficulty.EASY, questionMarkEnabled = true)
        val engine = GameEngine(settings, clockMs = { now })
        engine.revealCell(0, 0, settings, MetaData(), randomSeed = 7L)

        // Toggle a safe unrevealed cell more than 50 times
        val target = engine.snapshot().let { s ->
            (0 until s.rows * s.cols).first { !s.revealed[it] }
        }
        val tr = target / 9
        val tc = target % 9
        repeat(60) {
            engine.toggleFlag(tr, tc, settings)
        }
        assertEquals(GameEngine.MAX_UNDO_STEPS, engine.snapshot().undoCount)

        // First undo asks for confirmation
        val firstUndo = engine.performUndo()
        assertFalse(firstUndo.changed)
        assertNotNull(firstUndo.toastMessage)

        // Second undo within 3 seconds executes
        now += 500L
        val secondUndo = engine.performUndo()
        assertTrue(secondUndo.changed)
        assertTrue(engine.snapshot().cheated)
        assertTrue(engine.snapshot().undoUsed)
    }

    @Test
    fun calculate3BVMatchesKnownSingleMineBoard() {
        val board = IntArray(25)
        board[24] = -1
        for (r in 0 until 5) {
            for (c in 0 until 5) {
                val idx = r * 5 + c
                if (board[idx] == -1) continue
                var adj = 0
                GameEngine.forEachNeighbor(r, c, 5, 5) { nr, nc ->
                    if (board[nr * 5 + nc] == -1) adj += 1
                }
                board[idx] = adj
            }
        }
        assertEquals(1, GameEngine.calculate3BV(board, 5, 5))
    }

    @Test
    fun savedGameRoundTripRestoresState() {
        val settings = Settings(difficulty = Difficulty.EASY)
        val engine = GameEngine(settings)
        engine.revealCell(4, 4, settings, MetaData(), randomSeed = 99L)
        val saved = engine.toSavedGame()
        assertNotNull(saved)

        val restored = GameEngine(settings)
        assertTrue(restored.restoreSavedGame(saved!!))
        assertEquals(engine.rows, restored.rows)
        assertEquals(engine.cols, restored.cols)
        assertEquals(engine.mines, restored.mines)
        assertEquals(engine.revealedCount, restored.revealedCount)
    }
}
