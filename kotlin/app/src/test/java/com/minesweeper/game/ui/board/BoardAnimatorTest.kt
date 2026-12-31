package com.minesweeper.game.ui.board

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BoardAnimatorTest {

    @Test
    fun waveDelaysScaleWithDistanceAndCleanUpAfterDuration() {
        val anim = BoardAnimator()
        anim.triggerWave(
            coords = listOf(0 to 0, 0 to 3),
            cols = 4,
            originRow = 0,
            originCol = 0,
            kind = CellAnimKind.REVEAL,
            nowMs = 1000L,
            stepDelayMs = 20L,
        )
        assertEquals(2, anim.activeCount())
        val near = anim.entryFor(0)!!
        val far = anim.entryFor(3)!!
        assertEquals(0L, near.delayMs)
        assertEquals(60L, far.delayMs)
        assertTrue(anim.hasActiveAnimations(1050L))
        assertFalse(anim.hasActiveAnimations(2000L))
        assertEquals(0, anim.activeCount())
    }

    @Test
    fun pressingAndChordHintsTrackAndClearCleanly() {
        val anim = BoardAnimator()
        anim.setPressing(5)
        anim.setChordHints(listOf(0, 1, 4), matched = true)
        assertEquals(5, anim.pressingIndex)
        assertTrue(anim.chordHintMatched)
        assertEquals(3, anim.chordHints.size)

        anim.setPressing(null)
        anim.clearChordHints()
        assertNull(anim.pressingIndex)
        assertFalse(anim.chordHintMatched)
        assertTrue(anim.chordHints.isEmpty())
    }
}
