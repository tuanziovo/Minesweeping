package com.minesweeper.game.ui.board

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BoardGesturesTest {

    @Test
    fun hitTestMapsCenterAndCornersAccurately() {
        val hitCenter = hitTestBoardCell(
            posX = 200f,
            posY = 200f,
            width = 400f,
            height = 400f,
            rows = 4,
            cols = 4,
            scale = 1f,
            offsetX = 0f,
            offsetY = 0f,
            pad = 0f,
        )
        assertEquals(2 to 2, hitCenter)

        val hitTopLeft = hitTestBoardCell(
            posX = 10f,
            posY = 10f,
            width = 400f,
            height = 400f,
            rows = 4,
            cols = 4,
            scale = 1f,
            offsetX = 0f,
            offsetY = 0f,
            pad = 0f,
        )
        assertEquals(0 to 0, hitTopLeft)

        val hitBottomRight = hitTestBoardCell(
            posX = 390f,
            posY = 390f,
            width = 400f,
            height = 400f,
            rows = 4,
            cols = 4,
            scale = 1f,
            offsetX = 0f,
            offsetY = 0f,
            pad = 0f,
        )
        assertEquals(3 to 3, hitBottomRight)
    }

    @Test
    fun hitTestReturnsNullOutsideBoardBounds() {
        val miss = hitTestBoardCell(
            posX = -5f,
            posY = 50f,
            width = 400f,
            height = 400f,
            rows = 4,
            cols = 4,
            scale = 1f,
            offsetX = 0f,
            offsetY = 0f,
            pad = 0f,
        )
        assertNull(miss)
    }
}
