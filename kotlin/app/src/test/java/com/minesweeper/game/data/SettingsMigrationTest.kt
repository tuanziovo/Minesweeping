package com.minesweeper.game.data

import com.minesweeper.game.core.ActionMode
import com.minesweeper.game.core.Difficulty
import com.minesweeper.game.core.GameMode
import com.minesweeper.game.core.MetaData
import com.minesweeper.game.core.Settings
import com.minesweeper.game.core.ThemeState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SettingsMigrationTest {

    @Test
    fun legacyHapticsInheritSoundWithoutResettingSettings() {
        for (soundEnabled in listOf(false, true)) {
            val raw = """
                {
                  "difficulty": "custom",
                  "mode": "noguess",
                  "action_mode": "swap",
                  "sound_enabled": $soundEnabled,
                  "question_mark_enabled": true,
                  "custom_rows": 23,
                  "custom_cols": 31,
                  "custom_mines": 99,
                  "noguess_time_seconds": 9.5,
                  "long_press_delay_ms": 675
                }
            """.trimIndent()
            val settings = BackupCodec.decodeSettings(raw).getOrThrow()
            assertEquals(soundEnabled, settings.soundEnabled)
            assertEquals(soundEnabled, settings.hapticsEnabled)
            assertFalse(settings.reduceMotion)
            assertEquals(Difficulty.CUSTOM, settings.difficulty)
            assertEquals(GameMode.NO_GUESS, settings.mode)
            assertEquals(ActionMode.SWAP, settings.actionMode)
            assertTrue(settings.questionMarkEnabled)
            assertEquals(23, settings.customRows)
            assertEquals(31, settings.customCols)
            assertEquals(99, settings.customMines)
            assertEquals(9.5f, settings.noGuessTimeSeconds, 1e-4f)
            assertEquals(675L, settings.longPressDelayMs)
        }
    }

    @Test
    fun independentPreferencesSurviveRoundTrip() {
        for (sound in listOf(false, true)) {
            for (haptics in listOf(false, true)) {
                for (reduceMotion in listOf(false, true)) {
                    val orig = Settings(
                        soundEnabled = sound,
                        hapticsEnabled = haptics,
                        reduceMotion = reduceMotion,
                        customRows = 27,
                    )
                    val encoded = BackupCodec.encodeSettings(orig)
                    val loaded = BackupCodec.decodeSettings(encoded).getOrThrow()
                    assertEquals(sound, loaded.soundEnabled)
                    assertEquals(haptics, loaded.hapticsEnabled)
                    assertEquals(reduceMotion, loaded.reduceMotion)
                    assertEquals(27, loaded.customRows)
                }
            }
        }
    }

    @Test
    fun loadedSettingsAreSanitizedWithinValidBounds() {
        val raw = """
            {
              "custom_rows": 1,
              "custom_cols": 999,
              "custom_mines": 99999,
              "long_press_delay_ms": 10,
              "noguess_time_seconds": 99.9
            }
        """.trimIndent()
        val settings = BackupCodec.decodeSettings(raw).getOrThrow()
        assertEquals(5, settings.customRows)
        assertEquals(100, settings.customCols)
        assertEquals(5 * 100 - 9, settings.customMines)
        assertEquals(100L, settings.longPressDelayMs)
        assertEquals(30.0f, settings.noGuessTimeSeconds, 1e-4f)
    }

    @Test
    fun emptySettingsUseDefaultsAndInvalidTypesAreRejected() {
        val defaults = BackupCodec.decodeSettings("{}").getOrThrow()
        assertTrue(defaults.soundEnabled && defaults.hapticsEnabled)
        assertFalse(defaults.reduceMotion)
        assertEquals(Settings().customRows, defaults.customRows)
        assertTrue(BackupCodec.decodeSettings("""{"haptics_enabled":"false"}""").isFailure)
    }

    @Test
    fun backupPayloadRoundTripPreservesMetaAndTheme() {
        val settings = Settings(difficulty = Difficulty.HARD, mode = GameMode.NO_GUESS)
        val theme = ThemeState(preset = "ocean", customHex = "#1E88E5", amoled = true)
        val meta = MetaData(played = 12, wins = 7, ng = 3, camp = 4)
        val encoded = BackupCodec.encodeBackup(settings, theme, meta)
        val decoded = BackupCodec.decodeBackup(encoded).getOrThrow()
        assertEquals(Difficulty.HARD, decoded.settings.difficulty)
        assertEquals(GameMode.NO_GUESS, decoded.settings.mode)
        assertEquals("ocean", decoded.theme.preset)
        assertTrue(decoded.theme.amoled)
        assertEquals(12, decoded.meta.played)
        assertTrue(encoded.contains("\"version\": 1"))
        assertEquals(4, decoded.meta.camp)
    }
}
