package com.minesweeper.game.data

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.minesweeper.game.core.MetaData
import com.minesweeper.game.core.SavedGame
import com.minesweeper.game.core.Settings
import com.minesweeper.game.core.ThemeState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import java.io.File

private val Context.minesweeperDataStore: DataStore<Preferences> by preferencesDataStore(
    name = "minesweeper_prefs"
)

/**
 * Persists lightweight preferences in Jetpack DataStore and larger payloads
 * (`MetaData` with replay history, in-progress `SavedGame`) as atomic private JSON files
 * with `.bak` rotation and automatic fallback recovery (matching Rust `storage.rs`).
 */
class StorageRepository(private val context: Context) {

    private val settingsKey = stringPreferencesKey("settings_json")
    private val themeKey = stringPreferencesKey("theme_json")
    private val writeMutex = Mutex()
    private val persistScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val persistQueue = Channel<suspend () -> Unit>(Channel.UNLIMITED)

    init {
        persistScope.launch {
            for (task in persistQueue) {
                runCatching { task() }
            }
        }
    }

    fun enqueuePersist(task: suspend () -> Unit) {
        persistQueue.trySend(task)
    }

    private val metaFile: File
        get() = File(context.filesDir, "meta.json")

    private val savedGameFile: File
        get() = File(context.filesDir, "saved_game.json")

    suspend fun loadSettings(): Settings = withContext(Dispatchers.IO) {
        val raw = runCatching {
            context.minesweeperDataStore.data.first()[settingsKey]
        }.getOrNull() ?: return@withContext Settings()
        BackupCodec.decodeSettings(raw).getOrElse { Settings() }
    }

    suspend fun saveSettings(settings: Settings) = withContext(Dispatchers.IO) {
        val encoded = BackupCodec.encodeSettings(settings)
        context.minesweeperDataStore.edit { prefs ->
            prefs[settingsKey] = encoded
        }
    }

    suspend fun loadTheme(): ThemeState = withContext(Dispatchers.IO) {
        val raw = runCatching {
            context.minesweeperDataStore.data.first()[themeKey]
        }.getOrNull() ?: return@withContext ThemeState()
        BackupCodec.decodeTheme(raw).getOrElse { ThemeState() }
    }

    private val themeMirrorPrefs by lazy {
        context.getSharedPreferences("theme_mirror", Context.MODE_PRIVATE)
    }

    fun loadThemeSync(): ThemeState {
        val raw = runCatching { themeMirrorPrefs.getString("theme_json", null) }.getOrNull()
            ?: return ThemeState()
        return BackupCodec.decodeTheme(raw).getOrElse { ThemeState() }
    }

    suspend fun saveTheme(theme: ThemeState) = withContext(Dispatchers.IO) {
        val encoded = BackupCodec.encodeTheme(theme)
        runCatching { themeMirrorPrefs.edit().putString("theme_json", encoded).apply() }
        context.minesweeperDataStore.edit { prefs ->
            prefs[themeKey] = encoded
        }
    }

    suspend fun loadMeta(): MetaData = withContext(Dispatchers.IO) {
        val bak = bakFileFor(metaFile)
        for (candidate in listOf(metaFile, bak)) {
            if (!candidate.exists()) continue
            val raw = runCatching { candidate.readText(Charsets.UTF_8) }.getOrNull() ?: continue
            val parsed = runCatching { BackupCodec.decodeMeta(raw).getOrThrow() }.getOrNull()
            if (parsed != null) {
                if (candidate == bak) {
                    writeMutex.withLock {
                        runCatching { writeAtomicWithBackup(metaFile, raw, rotateExisting = false) }
                    }
                }
                return@withContext parsed
            }
        }
        MetaData()
    }

    suspend fun saveMeta(meta: MetaData) = withContext(Dispatchers.IO) {
        writeMutex.withLock {
            writeAtomicWithBackup(metaFile, BackupCodec.encodeMeta(meta))
        }
    }

    suspend fun backupBeforeImport() = withContext(Dispatchers.IO) {
        writeMutex.withLock {
            if (metaFile.exists()) {
                runCatching {
                    metaFile.copyTo(File(metaFile.parentFile, "${metaFile.name}.pre_import.bak"), overwrite = true)
                }
            }
        }
    }

    suspend fun loadSavedGame(): SavedGame? = withContext(Dispatchers.IO) {
        for (candidate in listOf(savedGameFile, bakFileFor(savedGameFile))) {
            if (!candidate.exists()) continue
            val parsed = runCatching {
                val raw = candidate.readText(Charsets.UTF_8)
                BackupCodec.json.decodeFromString<SavedGame>(raw)
            }.getOrNull()
            if (parsed != null) return@withContext parsed
        }
        null
    }

    suspend fun saveGame(saved: SavedGame) = withContext(Dispatchers.IO) {
        val encoded = BackupCodec.json.encodeToString(saved)
        writeMutex.withLock {
            writeAtomicWithBackup(savedGameFile, encoded)
        }
    }

    suspend fun clearSavedGame() = withContext(Dispatchers.IO) {
        writeMutex.withLock {
            listOf(savedGameFile, bakFileFor(savedGameFile)).forEach { f ->
                if (f.exists()) f.delete()
            }
        }
    }

    private fun bakFileFor(file: File): File =
        File(file.parentFile, "${file.nameWithoutExtension}.bak")

    private fun writeAtomicWithBackup(target: File, content: String, rotateExisting: Boolean = true) {
        target.parentFile?.mkdirs()
        if (rotateExisting && target.exists()) {
            val existingValid = runCatching {
                BackupCodec.json.parseToJsonElement(target.readText(Charsets.UTF_8))
                true
            }.getOrDefault(false)
            if (existingValid) {
                val bak = bakFileFor(target)
                val bakTmp = File(target.parentFile, "${bak.name}.tmp")
                runCatching {
                    target.copyTo(bakTmp, overwrite = true)
                    if (!bakTmp.renameTo(bak)) {
                        bakTmp.copyTo(bak, overwrite = true)
                        bakTmp.delete()
                    }
                }
            }
        }
        val tmp = File(target.parentFile, "${target.name}.tmp")
        tmp.writeText(content, Charsets.UTF_8)
        if (!tmp.renameTo(target)) {
            target.writeText(content, Charsets.UTF_8)
            tmp.delete()
        }
    }
}
