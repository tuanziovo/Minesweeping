package com.minesweeper.game.data

import com.minesweeper.game.core.MetaData
import com.minesweeper.game.core.Settings
import com.minesweeper.game.core.SettingsWire
import com.minesweeper.game.core.ThemeState
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/**
 * Backup payload matching original Rust/web JSON export schema (`"version": 1`).
 */
@Serializable
data class BackupPayload(
    val version: Int = 1,
    val settings: Settings = Settings(),
    val theme: ThemeState = ThemeState(),
    val meta: MetaData = MetaData(),
)

/**
 * Pure JVM JSON codec for settings, metadata, theme, and cross-platform backups.
 * Keeps `ignoreUnknownKeys = true` for forward compatibility while normalizing
 * Web (`web/index.html`) camelCase/legacy fields into the Kotlin wire schema.
 */
object BackupCodec {
    private const val MAX_HISTORY_ENTRIES = 200

    val json: Json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = false
        prettyPrint = false
    }

    val prettyJson: Json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = false
        prettyPrint = true
    }

    fun encodeSettings(settings: Settings): String =
        json.encodeToString(settings.sanitized())

    fun decodeSettings(raw: String): Result<Settings> = runCatching {
        val elem = json.parseToJsonElement(raw)
        if (elem !is JsonObject) {
            throw IllegalArgumentException("设置格式无效：根节点必须是 JSON 对象")
        }
        json.decodeFromJsonElement<SettingsWire>(normalizeSettingsObject(elem)).toSettings()
    }

    fun encodeTheme(theme: ThemeState): String =
        json.encodeToString(theme)

    fun decodeTheme(raw: String): Result<ThemeState> = runCatching {
        val elem = json.parseToJsonElement(raw)
        if (elem !is JsonObject) {
            throw IllegalArgumentException("主题格式无效：根节点必须是 JSON 对象")
        }
        json.decodeFromJsonElement<ThemeState>(normalizeThemeObject(elem))
    }

    fun encodeMeta(meta: MetaData): String =
        json.encodeToString(meta)

    fun decodeMeta(raw: String): Result<MetaData> = runCatching {
        val elem = json.parseToJsonElement(raw)
        if (elem !is JsonObject) {
            throw IllegalArgumentException("战绩格式无效：根节点必须是 JSON 对象")
        }
        decodeNormalizedMeta(elem)
    }

    fun encodeBackup(
        settings: Settings,
        theme: ThemeState,
        meta: MetaData,
        pretty: Boolean = true,
    ): String {
        val payload = BackupPayload(
            version = 1,
            settings = settings.sanitized(),
            theme = theme,
            meta = meta,
        )
        return if (pretty) prettyJson.encodeToString(payload) else json.encodeToString(payload)
    }

    /**
     * Decodes a full, partial, or bare-section backup JSON (supports `"version": 1`,
     * legacy `"v": 1`, Web camelCase fields, `mp: {t,n}`, and `nums: "cb"/"hc"`).
     * Missing top-level sections preserve [currentSettings], [currentTheme], and [currentMeta].
     */
    fun decodeBackupMerged(
        raw: String,
        currentSettings: Settings = Settings(),
        currentTheme: ThemeState = ThemeState(),
        currentMeta: MetaData = MetaData(),
    ): Result<BackupPayload> = runCatching {
        val root: JsonElement = json.parseToJsonElement(raw)
        if (root !is JsonObject) {
            throw IllegalArgumentException("备份文件格式无效：根节点必须是 JSON 对象")
        }
        val ver = root["version"]?.jsonPrimitive?.intOrNull
            ?: root["v"]?.jsonPrimitive?.intOrNull
            ?: 1
        if (ver < 1 || ver > 1) {
            throw IllegalArgumentException("不支持的备份版本：v$ver（当前支持 v1）")
        }

        val hasEnvelope = root["settings"] is JsonObject ||
            root["theme"] is JsonObject ||
            root["meta"] is JsonObject

        var matched = false
        var settings = currentSettings
        var theme = currentTheme
        var meta = currentMeta

        fun mergeJson(base: JsonObject, patch: JsonObject): JsonObject = buildJsonObject {
            base.forEach { (k, v) -> put(k, v) }
            patch.forEach { (k, v) -> put(k, v) }
        }

        fun mergeSettings(obj: JsonObject): Settings {
            val base = json.parseToJsonElement(encodeSettings(currentSettings)) as JsonObject
            val normalized = normalizeSettingsObject(obj)
            return json.decodeFromJsonElement<SettingsWire>(mergeJson(base, normalized)).toSettings()
        }

        fun mergeTheme(obj: JsonObject): ThemeState {
            val base = json.parseToJsonElement(encodeTheme(currentTheme)) as JsonObject
            val normalized = normalizeThemeObject(obj)
            return json.decodeFromJsonElement<ThemeState>(mergeJson(base, normalized))
        }

        fun mergeMeta(obj: JsonObject): MetaData {
            val base = json.parseToJsonElement(encodeMeta(currentMeta)) as JsonObject
            val normalized = normalizeMetaObject(obj)
            return decodeNormalizedMeta(mergeJson(base, normalized))
        }

        if (hasEnvelope) {
            (root["settings"] as? JsonObject)?.let { obj ->
                settings = mergeSettings(obj)
                matched = true
            }
            (root["theme"] as? JsonObject)?.let { obj ->
                theme = mergeTheme(obj)
                matched = true
            }
            (root["meta"] as? JsonObject)?.let { obj ->
                meta = mergeMeta(obj)
                matched = true
            }
        } else if (looksLikeMeta(root)) {
            meta = mergeMeta(root)
            matched = true
        } else if (looksLikeSettings(root)) {
            settings = mergeSettings(root)
            matched = true
        } else if (looksLikeTheme(root)) {
            theme = mergeTheme(root)
            matched = true
        }

        if (!matched) {
            throw IllegalArgumentException("未识别的备份数据格式")
        }

        BackupPayload(
            version = ver.coerceAtLeast(1),
            settings = settings,
            theme = theme,
            meta = meta,
        )
    }

    fun decodeBackup(raw: String): Result<BackupPayload> =
        decodeBackupMerged(raw)

    private fun decodeNormalizedMeta(obj: JsonObject): MetaData {
        val normalized = normalizeMetaObject(obj)
        val decoded = json.decodeFromJsonElement<MetaData>(normalized)
        val safeHist = decoded.hist
            .filter { it.t > 0L && it.ms >= 0L && it.r in 1..200 && it.c in 1..200 }
            .take(MAX_HISTORY_ENTRIES)
        return decoded.copy(
            played = decoded.played.coerceAtLeast(0),
            wins = decoded.wins.coerceAtLeast(0),
            camp = decoded.camp.coerceIn(0, 8),
            best = decoded.best.filterValues { it >= 0L },
            bestNg = decoded.bestNg.filterValues { it >= 0L },
            daily = decoded.daily.filterValues { it >= 0L },
            hist = safeHist,
        )
    }

    private fun normalizeSettingsObject(src: JsonObject): JsonObject = buildJsonObject {
        src.forEach { (k, v) -> put(k, v) }
        copyAliasIfAbsent(src, "actionMode", "action_mode")
        copyAliasIfAbsent(src, "soundEnabled", "sound_enabled")
        copyAliasIfAbsent(src, "hapticsEnabled", "haptics_enabled")
        copyAliasIfAbsent(src, "reduceMotion", "reduce_motion")
        copyAliasIfAbsent(src, "questionMarkEnabled", "question_mark_enabled")
        copyAliasIfAbsent(src, "customRows", "custom_rows")
        copyAliasIfAbsent(src, "customCols", "custom_cols")
        copyAliasIfAbsent(src, "customMines", "custom_mines")
        copyAliasIfAbsent(src, "noguessTimeSeconds", "noguess_time_seconds")
        copyAliasIfAbsent(src, "longPressDelay", "long_press_delay_ms")
        copyAliasIfAbsent(src, "longPressDelayMs", "long_press_delay_ms")
        copyAliasIfAbsent(src, "hapticsIntensity", "haptics_intensity")
        copyAliasIfAbsent(src, "confirmRestart", "confirm_restart")
    }

    private fun normalizeThemeObject(src: JsonObject): JsonObject = buildJsonObject {
        src.forEach { (k, v) -> put(k, v) }
        copyAliasIfAbsent(src, "custom", "custom_hex")
        copyAliasIfAbsent(src, "designSystem", "design_system")
        copyAliasIfAbsent(src, "dynamicColor", "dynamic_color")
        val rawNums = (src["nums"] as? JsonPrimitive)?.content
        when (rawNums) {
            "cb" -> put("nums", "colorblind")
            "hc", "high_contrast" -> put("nums", "highcontrast")
        }
    }

    private fun normalizeMetaObject(src: JsonObject): JsonObject = buildJsonObject {
        src.forEach { (k, v) -> put(k, v) }
        copyAliasIfAbsent(src, "bestNg", "best_ng")
        val mp = src["mp"] as? JsonObject
        if (mp != null) {
            if ("mp_t" !in src) {
                arrayToModePair(mp["t"])?.let { put("mp_t", it) }
            }
            if ("mp_n" !in src) {
                arrayToModePair(mp["n"])?.let { put("mp_n", it) }
            }
        }
    }

    private fun arrayToModePair(elem: JsonElement?): JsonObject? {
        val arr = elem as? JsonArray ?: return null
        if (arr.size < 2) return null
        val played = (arr[0] as? JsonPrimitive)?.intOrNull ?: return null
        val wins = (arr[1] as? JsonPrimitive)?.intOrNull ?: return null
        return buildJsonObject {
            put("played", played.coerceAtLeast(0))
            put("wins", wins.coerceAtLeast(0))
        }
    }

    private fun kotlinx.serialization.json.JsonObjectBuilder.copyAliasIfAbsent(
        src: JsonObject,
        legacyKey: String,
        targetKey: String,
    ) {
        if (targetKey !in src && legacyKey in src) {
            put(targetKey, src[legacyKey]!!)
        }
    }

    private fun looksLikeMeta(obj: JsonObject): Boolean =
        "played" in obj || "wins" in obj || "hist" in obj || "best" in obj || "bestNg" in obj || "best_ng" in obj ||
            "mp" in obj || "mp_t" in obj || "mp_n" in obj || "camp" in obj || "ach" in obj

    private fun looksLikeSettings(obj: JsonObject): Boolean =
        "difficulty" in obj || "actionMode" in obj || "action_mode" in obj ||
            "customRows" in obj || "custom_rows" in obj ||
            "longPressDelay" in obj || "long_press_delay_ms" in obj ||
            "hapticsIntensity" in obj || "haptics_intensity" in obj

    private fun looksLikeTheme(obj: JsonObject): Boolean =
        "preset" in obj || "custom" in obj || "custom_hex" in obj || "amoled" in obj ||
            "nums" in obj || "appearance" in obj || "design_system" in obj || "designSystem" in obj
}
