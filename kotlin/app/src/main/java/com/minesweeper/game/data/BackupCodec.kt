package com.minesweeper.game.data

import com.minesweeper.game.core.MetaData
import com.minesweeper.game.core.Settings
import com.minesweeper.game.core.SettingsWire
import com.minesweeper.game.core.ThemeState
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive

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
 * Keeps `ignoreUnknownKeys = true` for forward compatibility while rejecting malformed types.
 */
object BackupCodec {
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
        val wire = json.decodeFromString<SettingsWire>(raw)
        wire.toSettings()
    }

    fun encodeTheme(theme: ThemeState): String =
        json.encodeToString(theme)

    fun decodeTheme(raw: String): Result<ThemeState> = runCatching {
        json.decodeFromString<ThemeState>(raw)
    }

    fun encodeMeta(meta: MetaData): String =
        json.encodeToString(meta)

    fun decodeMeta(raw: String): Result<MetaData> = runCatching {
        json.decodeFromString<MetaData>(raw)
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
     * Decodes a full or partial backup JSON (supports both `"version": 1` and legacy `"v": 1`).
     * Missing top-level sections preserve [currentSettings], [currentTheme], and [currentMeta]
     * instead of overwriting them with empty defaults.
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
        val settings = root["settings"]?.let { elem ->
            json.decodeFromJsonElement<SettingsWire>(elem).toSettings()
        } ?: currentSettings
        val theme = root["theme"]?.let { elem ->
            json.decodeFromJsonElement<ThemeState>(elem)
        } ?: currentTheme
        val meta = root["meta"]?.let { elem ->
            json.decodeFromJsonElement<MetaData>(elem)
        } ?: currentMeta

        BackupPayload(
            version = ver.coerceAtLeast(1),
            settings = settings,
            theme = theme,
            meta = meta,
        )
    }

    fun decodeBackup(raw: String): Result<BackupPayload> =
        decodeBackupMerged(raw)
}
