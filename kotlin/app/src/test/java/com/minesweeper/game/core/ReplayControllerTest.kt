package com.minesweeper.game.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ReplayControllerTest {

    @Test
    fun replaySeekForwardAndBackwardReconstructsStateAndWrongFlags() {
        val ctrl = ReplayController()
        val data = ReplayData(
            v = 1,
            b = "01m011000", // 3x3 with mine at index 2
            steps = listOf(
                ReplayStep(t = 100L, a = "插旗", p = 0, c = "0:2"),
                ReplayStep(t = 300L, a = "翻开", p = 3, c = "3:1"),
                ReplayStep(t = 600L, a = "踩雷", p = 2, c = "2:1"),
            ),
        )
        assertTrue(ctrl.open(rows = 3, cols = 3, replay = data))
        assertEquals(3, ctrl.stepCount)
        assertEquals(2.toByte(), ctrl.state[0])

        ctrl.seekTo(2, pause = true)
        assertEquals(2, ctrl.shownIndex)
        assertEquals(2, ctrl.explodedIndex)
        assertTrue(ctrl.wrongFlags[0])
        assertNotNull(ctrl.interpolatedCursor())

        // Seek backwards resets terminal loss flags cleanly
        ctrl.seekTo(0, pause = true)
        assertEquals(0, ctrl.shownIndex)
        assertEquals(null, ctrl.explodedIndex)
        assertFalse(ctrl.wrongFlags[0])
        assertEquals(0.toByte(), ctrl.state[3])
    }
}
