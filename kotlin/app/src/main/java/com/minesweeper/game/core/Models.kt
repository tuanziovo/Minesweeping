package com.minesweeper.game.core

import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.longOrNull
import java.util.Locale
import kotlin.math.floor
import kotlin.math.round

@Serializable
enum class Difficulty {
    @SerialName("easy")
    EASY,

    @SerialName("medium")
    MEDIUM,

    @SerialName("hard")
    HARD,

    @SerialName("custom")
    CUSTOM,

    @SerialName("screen")
    SCREEN,

    @SerialName("camp")
    CAMP,

    @SerialName("daily")
    DAILY;

    val key: String
        get() = when (this) {
            EASY -> "easy"
            MEDIUM -> "medium"
            HARD -> "hard"
            CUSTOM -> "custom"
            SCREEN -> "screen"
            CAMP -> "camp"
            DAILY -> "daily"
        }

    val displayName: String
        get() = when (this) {
            EASY -> "简单"
            MEDIUM -> "中等"
            HARD -> "困难"
            CUSTOM -> "自定义"
            SCREEN -> "适应屏幕"
            CAMP -> "战役"
            DAILY -> "每日挑战"
        }

    fun presetConfig(): BoardConfig? = when (this) {
        EASY -> BoardConfig(rows = 9, cols = 9, mines = 10)
        MEDIUM -> BoardConfig(rows = 16, cols = 16, mines = 40)
        HARD -> BoardConfig(rows = 16, cols = 30, mines = 99)
        else -> null
    }
}

@Serializable
enum class GameMode {
    @SerialName("traditional")
    TRADITIONAL,

    @SerialName("noguess")
    NO_GUESS;

    val displayName: String
        get() = when (this) {
            TRADITIONAL -> "传统"
            NO_GUESS -> "无猜"
        }
}

@Serializable
enum class ActionMode {
    @SerialName("normal")
    NORMAL,

    @SerialName("swap")
    SWAP;
}

@Serializable
data class BoardConfig(
    val rows: Int = 16,
    val cols: Int = 16,
    val mines: Int = 40,
) {
    companion object {
        fun sanitize(rows: Int, cols: Int, mines: Int): BoardConfig {
            val r = rows.coerceIn(5, 100)
            val c = cols.coerceIn(5, 100)
            val maxMines = (r * c - 9).coerceAtLeast(1)
            val m = mines.coerceIn(1, maxMines)
            return BoardConfig(rows = r, cols = c, mines = m)
        }
    }
}

@Serializable
enum class AppearanceMode {
    @SerialName("auto")
    AUTO,

    @SerialName("light")
    LIGHT,

    @SerialName("dark")
    DARK;
}

@Serializable
enum class NumberPaletteKind {
    @SerialName("classic")
    CLASSIC,

    @SerialName("colorblind")
    COLORBLIND,

    @SerialName("highcontrast")
    HIGH_CONTRAST;
}

@Serializable
enum class DesignSystem {
    @SerialName("md3")
    MD3,

    @SerialName("miuix")
    MIUIX;
}

@Serializable
data class ThemeState(
    @SerialName("design_system")
    val designSystem: DesignSystem = DesignSystem.MD3,
    val preset: String = "default",
    @SerialName("custom_hex")
    val customHex: String? = null,
    val amoled: Boolean = false,
    val nums: NumberPaletteKind = NumberPaletteKind.CLASSIC,
    val appearance: AppearanceMode = AppearanceMode.AUTO,
    @SerialName("dynamic_color")
    val dynamicColor: Boolean = false,
)

@Serializable
data class Settings(
    val difficulty: Difficulty = Difficulty.MEDIUM,
    val mode: GameMode = GameMode.TRADITIONAL,
    @SerialName("action_mode")
    val actionMode: ActionMode = ActionMode.NORMAL,
    @SerialName("sound_enabled")
    val soundEnabled: Boolean = true,
    @SerialName("haptics_enabled")
    val hapticsEnabled: Boolean = true,
    @SerialName("reduce_motion")
    val reduceMotion: Boolean = false,
    @SerialName("question_mark_enabled")
    val questionMarkEnabled: Boolean = false,
    @SerialName("custom_rows")
    val customRows: Int = 12,
    @SerialName("custom_cols")
    val customCols: Int = 16,
    @SerialName("custom_mines")
    val customMines: Int = 20,
    @SerialName("noguess_time_seconds")
    val noGuessTimeSeconds: Float = 6.0f,
    @SerialName("long_press_delay_ms")
    val longPressDelayMs: Long = 350L,
    @SerialName("haptics_intensity")
    val hapticsIntensity: Float = 1.0f,
    @SerialName("confirm_restart")
    val confirmRestart: Boolean = false,
) {
    fun sanitized(): Settings {
        val r = customRows.coerceIn(5, 100)
        val c = customCols.coerceIn(5, 100)
        val maxMines = (r * c - 9).coerceAtLeast(1)
        val m = customMines.coerceIn(1, maxMines)
        val delay = longPressDelayMs.coerceIn(100L, 1000L)
        val timeoutRaw = if (noGuessTimeSeconds.isFinite()) noGuessTimeSeconds else DEFAULT_NO_GUESS_SECONDS
        val timeout = (round(timeoutRaw.coerceIn(0.1f, 30.0f) * 10f) / 10f)
        val hapticsRaw = if (hapticsIntensity.isFinite()) hapticsIntensity else 1.0f
        val haptics = (round(hapticsRaw.coerceIn(0.4f, 1.35f) * 100f) / 100f)
        return copy(
            customRows = r,
            customCols = c,
            customMines = m,
            longPressDelayMs = delay,
            noGuessTimeSeconds = timeout,
            hapticsIntensity = haptics,
        )
    }

    companion object {
        const val DEFAULT_NO_GUESS_SECONDS = 6.0f
    }
}

/**
 * Migration wire format matching Rust `SettingsWire`:
 * absent `haptics_enabled` inherits `sound_enabled` without resetting other fields.
 */
@Serializable
data class SettingsWire(
    val difficulty: Difficulty = Difficulty.MEDIUM,
    val mode: GameMode = GameMode.TRADITIONAL,
    @SerialName("action_mode")
    val actionMode: ActionMode = ActionMode.NORMAL,
    @SerialName("sound_enabled")
    val soundEnabled: Boolean = true,
    @SerialName("haptics_enabled")
    @Serializable(with = StrictBooleanSerializer::class)
    val hapticsEnabled: Boolean? = null,
    @SerialName("reduce_motion")
    val reduceMotion: Boolean = false,
    @SerialName("question_mark_enabled")
    val questionMarkEnabled: Boolean = false,
    @SerialName("custom_rows")
    val customRows: Int = 12,
    @SerialName("custom_cols")
    val customCols: Int = 16,
    @SerialName("custom_mines")
    val customMines: Int = 20,
    @SerialName("noguess_time_seconds")
    val noGuessTimeSeconds: Float = Settings.DEFAULT_NO_GUESS_SECONDS,
    @SerialName("long_press_delay_ms")
    val longPressDelayMs: Long = 350L,
    @SerialName("haptics_intensity")
    val hapticsIntensity: Float = 1.0f,
    @SerialName("confirm_restart")
    val confirmRestart: Boolean = false,
) {
    fun toSettings(): Settings = Settings(
        difficulty = difficulty,
        mode = mode,
        actionMode = actionMode,
        soundEnabled = soundEnabled,
        hapticsEnabled = hapticsEnabled ?: soundEnabled,
        reduceMotion = reduceMotion,
        questionMarkEnabled = questionMarkEnabled,
        customRows = customRows,
        customCols = customCols,
        customMines = customMines,
        noGuessTimeSeconds = noGuessTimeSeconds,
        longPressDelayMs = longPressDelayMs,
        hapticsIntensity = hapticsIntensity,
        confirmRestart = confirmRestart,
    ).sanitized()
}

object StrictBooleanSerializer : KSerializer<Boolean> {
    override val descriptor: SerialDescriptor =
        PrimitiveSerialDescriptor("StrictBoolean", PrimitiveKind.BOOLEAN)

    override fun serialize(encoder: Encoder, value: Boolean) {
        encoder.encodeBoolean(value)
    }

    override fun deserialize(decoder: Decoder): Boolean {
        if (decoder is JsonDecoder) {
            val element = decoder.decodeJsonElement()
            val prim = element as? JsonPrimitive
                ?: throw SerializationException("Expected JSON boolean")
            if (prim.isString) {
                throw SerializationException("Expected JSON boolean, got string: $element")
            }
            return prim.booleanOrNull
                ?: throw SerializationException("Expected JSON boolean, got: $element")
        }
        return decoder.decodeBoolean()
    }
}

object BoolOrIntSerializer : KSerializer<Boolean> {
    override val descriptor: SerialDescriptor =
        PrimitiveSerialDescriptor("BoolOrInt", PrimitiveKind.BOOLEAN)

    override fun serialize(encoder: Encoder, value: Boolean) {
        encoder.encodeBoolean(value)
    }

    override fun deserialize(decoder: Decoder): Boolean {
        if (decoder is JsonDecoder) {
            val element = decoder.decodeJsonElement()
            val prim = element as? JsonPrimitive
                ?: throw SerializationException("Expected boolean or 0/1 integer")
            prim.booleanOrNull?.let { return it }
            prim.longOrNull?.let { return it != 0L }
            prim.intOrNull?.let { return it != 0 }
            throw SerializationException("Expected boolean or 0/1 integer, got: $element")
        }
        return decoder.decodeBoolean()
    }
}

@Serializable
data class ReplayStep(
    val t: Long,
    val a: String,
    val c: String,
    val p: Int,
)

@Serializable
data class ReplayData(
    val v: Int = 1,
    val b: String,
    val track: List<List<Double>> = emptyList(),
    val steps: List<ReplayStep> = emptyList(),
)

@Serializable
data class HistoryEntry(
    val t: Long,
    val d: Difficulty,
    val m: String,
    @Serializable(with = BoolOrIntSerializer::class)
    val w: Boolean,
    val ms: Long,
    val r: Int,
    val c: Int,
    val n: Int,
    @Serializable(with = BoolOrIntSerializer::class)
    val x: Boolean = false,
    @Serializable(with = BoolOrIntSerializer::class)
    val f: Boolean = false,
    val rp: ReplayData? = null,
)

@Serializable
data class ModePair(
    val played: Int = 0,
    val wins: Int = 0,
)

@Serializable
data class MetaData(
    val played: Int = 0,
    val wins: Int = 0,
    val ng: Int = 0,
    val clean: Int = 0,
    val best: Map<String, Long> = emptyMap(),
    @SerialName("best_ng")
    val bestNg: Map<String, Long> = emptyMap(),
    @SerialName("mp_t")
    val mpTraditional: ModePair = ModePair(),
    @SerialName("mp_n")
    val mpNoGuess: ModePair = ModePair(),
    val hist: List<HistoryEntry> = emptyList(),
    val daily: Map<String, Long> = emptyMap(),
    val camp: Int = 0,
    val ach: Map<String, Long> = emptyMap(),
)

data class CampaignLevel(
    val rows: Int,
    val cols: Int,
    val mines: Int,
    val noGuess: Boolean,
)

val CAMPAIGN_LEVELS: List<CampaignLevel> = listOf(
    CampaignLevel(8, 8, 8, false),
    CampaignLevel(9, 9, 12, false),
    CampaignLevel(12, 12, 22, false),
    CampaignLevel(14, 14, 34, true),
    CampaignLevel(16, 16, 45, false),
    CampaignLevel(16, 20, 58, true),
    CampaignLevel(16, 30, 85, false),
    CampaignLevel(20, 30, 115, true),
)

data class AchievementDef(
    val name: String,
    val desc: String,
    val target: Int? = null,
)

val ACHIEVEMENTS: List<AchievementDef> = listOf(
    AchievementDef("首胜", "赢得第一局", null),
    AchievementDef("十胜", "累计获胜 10 局", 10),
    AchievementDef("五十局", "累计对局 50 局", 50),
    AchievementDef("快手", "简单难度 30 秒内通关", null),
    AchievementDef("困难通关", "通关一次困难难度", null),
    AchievementDef("无猜通关", "赢得一局无猜模式", null),
    AchievementDef("不求助", "不用撤销和提示通关中等", null),
    AchievementDef("连续三天", "每日挑战连续完成 3 天", 3),
    AchievementDef("战役过半", "通过战役前 4 关", 4),
    AchievementDef("战役通关", "通过战役全部 8 关", 8),
)

private fun parseIsoDateToEpochDay(dateStr: String): Long? {
    val parts = dateStr.trim().split('-')
    if (parts.size != 3) return null
    val y = parts[0].toLongOrNull() ?: return null
    val m = parts[1].toLongOrNull() ?: return null
    val d = parts[2].toLongOrNull() ?: return null
    if (y !in 1970..9999 || m !in 1..12) return null
    val isLeap = (y % 4L == 0L && y % 100L != 0L) || (y % 400L == 0L)
    val maxDay = when (m.toInt()) {
        2 -> if (isLeap) 29L else 28L
        4, 6, 9, 11 -> 30L
        else -> 31L
    }
    if (d !in 1..maxDay) return null
    // Howard Hinnant's civil-to-days algorithm (pure integer, API 24+ safe)
    val yy = y - if (m <= 2L) 1L else 0L
    val era = if (yy >= 0L) yy / 400L else (yy - 399L) / 400L
    val yoe = yy - era * 400L
    val mp = m + if (m > 2L) -3L else 9L
    val doy = (153L * mp + 2L) / 5L + d - 1L
    val doe = yoe * 365L + yoe / 4L - yoe / 100L + doy
    return era * 146097L + doe - 719468L
}

fun maxDailyStreak(daily: Map<String, Long>): Int {
    val days = daily.keys
        .mapNotNull { key -> parseIsoDateToEpochDay(key) }
        .distinct()
        .sorted()
    if (days.isEmpty()) return 0
    var best = 1
    var cur = 1
    for (i in 1 until days.size) {
        if (days[i] - days[i - 1] == 1L) {
            cur += 1
        } else {
            cur = 1
        }
        if (cur > best) best = cur
    }
    return best
}

enum class AchievementId(val legacyIndex: Int) {
    FIRST_WIN(0),
    TEN_WINS(1),
    FIFTY_GAMES(2),
    SPEED_EASY(3),
    HARD_WIN(4),
    FIRST_NO_GUESS(5),
    CLEAN_WIN(6),
    DAILY_STREAK_3(7),
    CAMP_HALF(8),
    CAMP_CLEAR(9);

    companion object {
        fun fromLegacyIndex(idx: Int): AchievementId? = entries.find { it.legacyIndex == idx }
    }
}

fun achievementProgress(id: AchievementId, meta: MetaData): Pair<Boolean, Int> = when (id) {
    AchievementId.FIRST_WIN -> (meta.wins >= 1) to meta.wins
    AchievementId.TEN_WINS -> (meta.wins >= 10) to meta.wins
    AchievementId.FIFTY_GAMES -> (meta.played >= 50) to meta.played
    AchievementId.SPEED_EASY -> {
        val bestT = meta.best["easy"] ?: Long.MAX_VALUE
        val bestN = meta.bestNg["easy"] ?: Long.MAX_VALUE
        (minOf(bestT, bestN) <= 30_000L) to 0
    }
    AchievementId.HARD_WIN -> (meta.best.containsKey("hard") || meta.bestNg.containsKey("hard")) to 0
    AchievementId.FIRST_NO_GUESS -> (meta.ng >= 1) to meta.ng
    AchievementId.CLEAN_WIN -> (meta.clean >= 1) to meta.clean
    AchievementId.DAILY_STREAK_3 -> {
        val s = maxDailyStreak(meta.daily)
        (s >= 3) to s
    }
    AchievementId.CAMP_HALF -> (meta.camp >= 4) to meta.camp
    AchievementId.CAMP_CLEAR -> (meta.camp >= 8) to meta.camp
}

fun achievementProgress(idx: Int, meta: MetaData): Pair<Boolean, Int> {
    val id = AchievementId.fromLegacyIndex(idx) ?: return false to 0
    return achievementProgress(id, meta)
}

fun formatSeconds(s: Long): String = if (s < 60L) {
    s.toString()
} else {
    "${s / 60L}:${(s % 60L).toString().padStart(2, '0')}"
}

fun formatMs(ms: Long): String {
    val s = ms.toDouble() / 1000.0
    return if (s >= 60.0) {
        val mins = floor(s / 60.0).toLong()
        val rem = s - mins * 60.0
        String.format(Locale.ROOT, "%d:%04.1f", mins, rem)
    } else {
        String.format(Locale.ROOT, "%.1f 秒", s)
    }
}
