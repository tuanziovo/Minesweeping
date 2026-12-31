package com.minesweeper.game

import android.app.Application
import com.minesweeper.game.data.StorageRepository
import com.minesweeper.game.platform.HapticsManager
import com.minesweeper.game.platform.SoundManager

class MinesweeperApp : Application() {
    lateinit var storage: StorageRepository
        private set
    lateinit var sound: SoundManager
        private set
    lateinit var haptics: HapticsManager
        private set

    override fun onCreate() {
        super.onCreate()
        storage = StorageRepository(this)
        sound = SoundManager()
        haptics = HapticsManager(this)
    }
}
