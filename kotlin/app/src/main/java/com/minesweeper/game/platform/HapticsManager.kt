package com.minesweeper.game.platform

import android.content.Context
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import com.minesweeper.game.core.GameSoundEvent

/**
 * Distinct native haptic patterns for reveal, flag, chord, undo, win, and mine explosion.
 * Handles API 24-25 legacy fallback cleanly alongside API 26+ [VibrationEffect].
 */
class HapticsManager(context: Context) {

    @Volatile
    var enabled: Boolean = true

    private val vibrator: Vibrator? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        context.getSystemService(VibratorManager::class.java)?.defaultVibrator
    } else {
        @Suppress("DEPRECATION")
        context.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
    }

    fun perform(event: GameSoundEvent) {
        if (!enabled) return
        val v = vibrator ?: return
        if (!v.hasVibrator()) return

        when (event) {
            GameSoundEvent.OPEN -> vibrateOneShot(12L, 80)
            GameSoundEvent.FLAG -> vibrateOneShot(24L, 150)
            GameSoundEvent.UNFLAG, GameSoundEvent.QUESTION -> vibrateOneShot(14L, 90)
            GameSoundEvent.CHORD -> vibrateOneShot(20L, 125)
            GameSoundEvent.UNDO -> vibrateOneShot(18L, 100)
            GameSoundEvent.HINT -> vibrateWaveform(longArrayOf(0L, 18L, 40L, 18L), intArrayOf(0, 110, 0, 140))
            GameSoundEvent.WIN, GameSoundEvent.ACHIEVEMENT ->
                vibrateWaveform(longArrayOf(0L, 28L, 45L, 40L), intArrayOf(0, 140, 0, 190))
            GameSoundEvent.LOSE ->
                vibrateWaveform(longArrayOf(0L, 55L, 35L, 90L), intArrayOf(0, 230, 0, 255))
        }
    }

    private fun vibrateOneShot(durationMs: Long, amplitude: Int) {
        val v = vibrator ?: return
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                v.vibrate(VibrationEffect.createOneShot(durationMs, amplitude.coerceIn(1, 255)))
            } else {
                @Suppress("DEPRECATION")
                v.vibrate(durationMs)
            }
        }
    }

    private fun vibrateWaveform(timings: LongArray, amplitudes: IntArray) {
        val v = vibrator ?: return
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                v.vibrate(VibrationEffect.createWaveform(timings, amplitudes, -1))
            } else {
                @Suppress("DEPRECATION")
                v.vibrate(timings, -1)
            }
        }
    }
}
