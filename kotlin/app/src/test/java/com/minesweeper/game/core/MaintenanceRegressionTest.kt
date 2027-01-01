package com.minesweeper.game.core

import com.minesweeper.game.data.BackupCodec
import com.minesweeper.game.ui.board.BoardAnimator
import com.minesweeper.game.ui.board.CellAnimKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MaintenanceRegressionTest {

    @Test
    fun webBackupCamelCaseAndMpSchemaDecodeProperly() {
        val raw = """
            {
              "version": 1,
              "settings": {
                "difficulty": "custom",
                "mode": "noguess",
                "actionMode": "swap",
                "soundEnabled": false,
                "questionMarkEnabled": true,
                "customRows": 18,
                "customCols": 24,
                "customMines": 60,
                "noguessTimeSeconds": 8.5,
                "longPressDelay": 520,
                "hapticsIntensity": 1.2,
                "confirmRestart": true
              },
              "theme": {
                "preset": "ocean",
                "custom": "#3366FF",
                "nums": "hc"
              },
              "meta": {
                "played": 12,
                "wins": 7,
                "bestNg": { "easy": 12345 },
                "mp": { "t": [4, 2], "n": [8, 5] }
              }
            }
        """.trimIndent()

        val payload = BackupCodec.decodeBackup(raw).getOrThrow()
        assertEquals(ActionMode.SWAP, payload.settings.actionMode)
        assertFalse(payload.settings.soundEnabled)
        assertTrue(payload.settings.questionMarkEnabled)
        assertEquals(18, payload.settings.customRows)
        assertEquals(24, payload.settings.customCols)
        assertEquals(60, payload.settings.customMines)
        assertEquals(8.5f, payload.settings.noGuessTimeSeconds, 0.001f)
        assertEquals(520L, payload.settings.longPressDelayMs)
        assertEquals(1.2f, payload.settings.hapticsIntensity, 0.001f)
        assertTrue(payload.settings.confirmRestart)

        assertEquals("#3366FF", payload.theme.customHex)
        assertEquals(NumberPaletteKind.HIGH_CONTRAST, payload.theme.nums)

        assertEquals(12345L, payload.meta.bestNg["easy"])
        assertEquals(ModePair(played = 4, wins = 2), payload.meta.mpTraditional)
        assertEquals(ModePair(played = 8, wins = 5), payload.meta.mpNoGuess)
    }

    @Test
    fun bareSectionBackupAndEmptyJsonRejectedProperly() {
        val bareTheme = BackupCodec.decodeBackup("""{ "preset": "forest", "nums": "cb" }""").getOrThrow()
        assertEquals("forest", bareTheme.theme.preset)
        assertEquals(NumberPaletteKind.COLORBLIND, bareTheme.theme.nums)

        val empty = BackupCodec.decodeBackup("""{ "foo": "bar" }""")
        assertTrue(empty.isFailure)
    }

    @Test
    fun settingsSanitizedClampsInvalidHapticsIntensity() {
        val nan = Settings(hapticsIntensity = Float.NaN).sanitized()
        assertEquals(1.0f, nan.hapticsIntensity, 0.001f)

        val low = Settings(hapticsIntensity = 0.05f).sanitized()
        assertEquals(0.4f, low.hapticsIntensity, 0.001f)

        val high = Settings(hapticsIntensity = 9.0f).sanitized()
        assertEquals(1.35f, high.hapticsIntensity, 0.001f)
    }

    @Test
    fun boardAnimatorTriggerVersionDoesNotAdvanceOnFrameTick() {
        val animator = BoardAnimator()
        assertEquals(0L, animator.triggerVersion)

        animator.trigger(0, CellAnimKind.REVEAL, nowMs = 100L)
        assertEquals(1L, animator.triggerVersion)

        animator.advanceFrame(116L)
        animator.advanceFrame(132L)
        assertEquals(1L, animator.triggerVersion)

        animator.clearAll()
        assertEquals(2L, animator.triggerVersion)
    }

    @Test
    fun solverFlagsOverFlaggingAsContradiction() {
        val board = intArrayOf(
            1, -1, 1,
            1, 1, 1,
            0, 0, 0,
        )
        val revealed = booleanArrayOf(
            true, false, false,
            false, false, false,
            false, false, false,
        )
        val flagged = booleanArrayOf(
            false, true, true,
            false, false, false,
            false, false, false,
        )
        val res = Solver.analyzeWithRemaining(
            rows = 3,
            cols = 3,
            board = board,
            revealed = revealed,
            flagged = flagged,
            totalMines = 1,
        )
        assertTrue(res.hasContradiction)
    }

    @Test
    fun restoreSavedGameRejectsMismatchedNeighborCounts() {
        val engine = GameEngine()
        val bad = SavedGame(
            difficulty = Difficulty.CUSTOM,
            mode = GameMode.TRADITIONAL,
            baseDifficulty = Difficulty.CUSTOM,
            baseMode = GameMode.TRADITIONAL,
            rows = 5,
            cols = 5,
            mines = 1,
            board = List(25) { idx -> if (idx == 0) -1 else 0 },
            revealed = List(25) { idx -> idx == 24 },
            flagged = List(25) { false },
            questioned = List(25) { false },
            timeMs = 1000L,
            cheated = false,
            undoUsed = false,
            noGuessFallback = false,
            hintsUsed = 0,
            bv3 = 1,
            usefulClicks = 0,
        )
        assertFalse(engine.restoreSavedGame(bad))
    }

    @Test
    fun replayDoesNotDeleteEarlyIncrementalDiffsOver3000Steps() {
        val settings = Settings(difficulty = Difficulty.CUSTOM, customRows = 5, customCols = 5, customMines = 2)
        val engine = GameEngine(settings)
        engine.newGame(settings)
        // 两颗雷 (0,1)/(1,0) 隔离左上角非雷格 (0,0)：首击 (4,4) 翻开其余非雷格后仍有 (0,0) 未翻开，
        // 不会在首击时即胜利终局（单雷棋盘会被一次 flood 全部翻开导致 gameOver，后续操作全部失效）。
        val board = IntArray(25) { 0 }.also {
            it[0] = 2; it[1] = -1; it[2] = 1
            it[5] = -1; it[6] = 2; it[7] = 1
            it[10] = 1; it[11] = 1
        }
        engine.applyGeneratedBoardAndReveal(board, 4, 4, fallbackUsed = false, settings = settings, meta = MetaData())
        repeat(3050) {
            engine.toggleFlag(0, 0, Settings())
        }
        val rp = engine.buildReplayData()!!
        // Step 0 ("开始") + Step 1 (initial flood-fill reveal) must remain intact
        assertTrue(rp.steps.size > 3000)
        assertEquals("开始", rp.steps[0].a)
        assertTrue(rp.steps[1].c.isNotEmpty())
    }
}
