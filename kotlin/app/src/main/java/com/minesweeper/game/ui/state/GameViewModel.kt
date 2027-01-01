package com.minesweeper.game.ui.state

import androidx.compose.ui.geometry.Offset
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import com.minesweeper.game.core.ActionMode
import com.minesweeper.game.core.BoardSnapshot
import com.minesweeper.game.core.Difficulty
import com.minesweeper.game.core.EngineActionResult
import com.minesweeper.game.core.GameEngine
import com.minesweeper.game.core.GameMode
import com.minesweeper.game.core.GameSoundEvent
import com.minesweeper.game.core.MetaData
import com.minesweeper.game.core.ReplayController
import com.minesweeper.game.core.ReplayData
import com.minesweeper.game.core.Settings
import com.minesweeper.game.core.Solver
import com.minesweeper.game.core.ThemeState
import com.minesweeper.game.data.BackupCodec
import com.minesweeper.game.data.StorageRepository
import com.minesweeper.game.platform.HapticsManager
import com.minesweeper.game.platform.SoundManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Calendar
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean

data class ReplayUiState(
    val active: Boolean = false,
    val rows: Int = 0,
    val cols: Int = 0,
    val board: IntArray = IntArray(0),
    val revealed: BooleanArray = BooleanArray(0),
    val flagged: BooleanArray = BooleanArray(0),
    val questioned: BooleanArray = BooleanArray(0),
    val wrongFlags: BooleanArray = BooleanArray(0),
    val explodedIndex: Int? = null,
    val stepIndex: Int = 0,
    val stepCount: Int = 0,
    val playing: Boolean = false,
    val speed: Float = 1.0f,
    val actionLabel: String = "",
    val cursor: Pair<Double, Double>? = null,
)

data class AppUiState(
    val initialized: Boolean = false,
    val settings: Settings = Settings(),
    val theme: ThemeState = ThemeState(),
    val meta: MetaData = MetaData(),
    val board: BoardSnapshot = GameEngine().snapshot(),
    val hasSavedGame: Boolean = false,
    val isGeneratingBoard: Boolean = false,
    val isComputingHint: Boolean = false,
    val systemReduceMotion: Boolean = false,
    val boardScale: Float = 1.0f,
    val boardOffset: Offset = Offset.Zero,
    val replay: ReplayUiState = ReplayUiState(),
    val lastReplayData: ReplayData? = null,
    val lastReplayRows: Int = 0,
    val lastReplayCols: Int = 0,
    val statusMessage: String? = null,
) {
    val reduceMotionEffective: Boolean
        get() = settings.reduceMotion || systemReduceMotion
}

class GameViewModel(
    private val storage: StorageRepository,
    private val sound: SoundManager,
    private val haptics: HapticsManager,
) : ViewModel() {

    private val engine = GameEngine()
    private val replayController = ReplayController()

    private val _uiState = MutableStateFlow(AppUiState())
    val uiState: StateFlow<AppUiState> = _uiState.asStateFlow()

    private val _timeMs = MutableStateFlow(0L)
    val timeMs: StateFlow<Long> = _timeMs.asStateFlow()

    private var genJob: Job? = null
    private var genCancel: AtomicBoolean? = null
    private var hintJob: Job? = null
    private var hintCancel: AtomicBoolean? = null
    private var timerJob: Job? = null
    private var replayJob: Job? = null

    init {
        viewModelScope.launch {
            val loadedSettings = storage.loadSettings()
            val loadedTheme = storage.loadTheme()
            val loadedMeta = storage.loadMeta()
            val savedGame = storage.loadSavedGame()
            sound.enabled = loadedSettings.soundEnabled
            haptics.enabled = loadedSettings.hapticsEnabled
            haptics.intensity = loadedSettings.hapticsIntensity
            val current = _uiState.value
            val userAlreadyInteracted = !engine.firstClick || current.settings != Settings() || current.theme != ThemeState()
            if (!userAlreadyInteracted) {
                engine.newGame(loadedSettings)
            }
            _uiState.update { cur ->
                cur.copy(
                    initialized = true,
                    settings = if (cur.settings == Settings()) loadedSettings else cur.settings,
                    theme = if (cur.theme == ThemeState()) loadedTheme else cur.theme,
                    meta = if (cur.meta == MetaData()) loadedMeta else cur.meta,
                    board = if (!userAlreadyInteracted) engine.snapshot() else cur.board,
                    hasSavedGame = if (!userAlreadyInteracted) savedGame != null else cur.hasSavedGame,
                )
            }
        }
        startTimerLoop()
    }

    private fun startTimerLoop() {
        timerJob?.cancel()
        timerJob = viewModelScope.launch {
            while (isActive) {
                if (engine.timerRunning && !engine.gameOver) {
                    delay(50L)
                    _timeMs.value = engine.currentTimeMs()
                } else {
                    delay(200L)
                }
            }
        }
    }

    fun setSystemReduceMotion(reduce: Boolean) {
        _uiState.update { it.copy(systemReduceMotion = reduce) }
    }

    fun clearStatusMessage() {
        _uiState.update { it.copy(statusMessage = null) }
    }

    fun updateBoardTransform(scale: Float, offset: Offset) {
        _uiState.update {
            it.copy(
                boardScale = scale.coerceIn(0.8f, 4.0f),
                boardOffset = offset,
            )
        }
    }

    fun resetBoardView() {
        _uiState.update { it.copy(boardScale = 1.0f, boardOffset = Offset.Zero) }
    }

    fun settleZoom() {
        _uiState.update { cur ->
            if (cur.boardScale <= 1.05f) {
                cur.copy(boardScale = 1.0f, boardOffset = Offset.Zero)
            } else cur
        }
    }

    fun startNewGame(
        difficulty: Difficulty? = null,
        mode: GameMode? = null,
        screenDims: Pair<Int, Int> = 16 to 16,
    ) {
        cancelAsyncTasks()
        val state = _uiState.value
        val nextSettings = state.settings.copy(
            difficulty = difficulty ?: state.settings.difficulty,
            mode = mode ?: state.settings.mode,
        )
        engine.newGame(nextSettings, difficulty, mode, screenDims)
        _timeMs.value = 0L
        _uiState.update {
            it.copy(
                settings = nextSettings,
                board = engine.snapshot(),
                boardScale = 1.0f,
                boardOffset = Offset.Zero,
                isGeneratingBoard = false,
                isComputingHint = false,
                lastReplayData = null,
                lastReplayRows = 0,
                lastReplayCols = 0,
            )
        }
        viewModelScope.launch {
            storage.saveSettings(nextSettings)
            storage.clearSavedGame()
            _uiState.update { it.copy(hasSavedGame = false) }
        }
    }

    fun continueSavedGame(onReady: (() -> Unit)? = null) {
        viewModelScope.launch {
            val saved = storage.loadSavedGame()
            if (saved == null) {
                _uiState.update { it.copy(hasSavedGame = false, statusMessage = "未找到可继续的存档") }
                return@launch
            }
            cancelAsyncTasks()
            if (engine.restoreSavedGame(saved)) {
                engine.startTimer()
                _timeMs.value = engine.currentTimeMs()
                _uiState.update {
                    it.copy(
                        board = engine.snapshot(),
                        boardScale = 1.0f,
                        boardOffset = Offset.Zero,
                        lastReplayData = null,
                        lastReplayRows = 0,
                        lastReplayCols = 0,
                    )
                }
                onReady?.invoke()
            } else {
                storage.clearSavedGame()
                _uiState.update { it.copy(hasSavedGame = false, statusMessage = "存档已损坏，已清理") }
            }
        }
    }

    fun startCampaignLevel(levelIndex: Int) {
        cancelAsyncTasks()
        engine.startCampaignLevel(levelIndex, _uiState.value.settings)
        _timeMs.value = 0L
        _uiState.update {
            it.copy(
                board = engine.snapshot(),
                boardScale = 1.0f,
                boardOffset = Offset.Zero,
                lastReplayData = null,
                lastReplayRows = 0,
                lastReplayCols = 0,
            )
        }
    }

    fun startDailyChallenge() {
        cancelAsyncTasks()
        val cal = Calendar.getInstance()
        val today = String.format(
            Locale.ROOT,
            "%04d-%02d-%02d",
            cal.get(Calendar.YEAR),
            cal.get(Calendar.MONTH) + 1,
            cal.get(Calendar.DAY_OF_MONTH),
        )
        val seed = Solver.dailySeedLegacy(today).toLong()
        engine.startDailyChallenge(today, seed, _uiState.value.settings)
        _timeMs.value = 0L
        _uiState.update {
            it.copy(
                board = engine.snapshot(),
                boardScale = 1.0f,
                boardOffset = Offset.Zero,
                lastReplayData = null,
                lastReplayRows = 0,
                lastReplayCols = 0,
            )
        }
    }

    fun onCellTap(row: Int, col: Int) {
        val state = _uiState.value
        val snap = engine.snapshot()
        if (snap.gameOver || snap.placing) return
        val idx = row * snap.cols + col
        if (idx !in snap.revealed.indices) return

        // Tapping an already revealed number triggers chord
        if (snap.revealed[idx] && snap.board[idx] > 0) {
            applyEngineResult(engine.chordCell(row, col, state.settings, state.meta))
            return
        }

        if (state.settings.actionMode == ActionMode.SWAP && !snap.firstClick) {
            applyEngineResult(engine.toggleFlag(row, col, state.settings))
            return
        }

        if (snap.firstClick && snap.mode == GameMode.NO_GUESS) {
            launchNoGuessGeneration(row, col)
            return
        }

        applyEngineResult(engine.revealCell(row, col, state.settings, state.meta))
    }

    fun onCellLongPress(row: Int, col: Int) {
        val state = _uiState.value
        val snap = engine.snapshot()
        if (snap.gameOver || snap.placing || snap.firstClick) return
        val idx = row * snap.cols + col
        if (idx !in snap.revealed.indices) return
        if (snap.revealed[idx] && snap.board[idx] > 0) {
            applyEngineResult(engine.chordCell(row, col, state.settings, state.meta))
            return
        }
        val res = if (state.settings.actionMode == ActionMode.SWAP) {
            engine.revealCell(row, col, state.settings, state.meta)
        } else {
            engine.toggleFlag(row, col, state.settings)
        }
        applyEngineResult(res)
    }

    private fun launchNoGuessGeneration(startRow: Int, startCol: Int) {
        cancelAsyncTasks()
        val cancel = AtomicBoolean(false)
        genCancel = cancel
        engine.setPlacing(true)
        _uiState.update { it.copy(board = engine.snapshot(), isGeneratingBoard = true) }

        val state = _uiState.value
        val timeoutMs = (state.settings.noGuessTimeSeconds * 1000f).toLong()
        val seed = engine.activeRun?.seed
        val r = engine.rows
        val c = engine.cols
        val m = engine.mines

        lateinit var thisJob: Job
        thisJob = viewModelScope.launch {
            try {
                val generated = withContext(Dispatchers.Default) {
                    Solver.generateNoGuessBoard(r, c, m, startRow, startCol, timeoutMs, seed, cancel)
                }
                if (cancel.get()) return@launch
                val res = engine.applyGeneratedBoardAndReveal(
                    generatedBoard = generated.board,
                    startRow = startRow,
                    startCol = startCol,
                    fallbackUsed = generated.fallbackUsed,
                    settings = _uiState.value.settings,
                    meta = _uiState.value.meta,
                )
                _uiState.update {
                    it.copy(
                        isGeneratingBoard = false,
                        statusMessage = if (generated.fallbackUsed) "无猜生成超时，已自动回退为标准局" else null,
                    )
                }
                applyEngineResult(res)
            } catch (err: Exception) {
                if (!cancel.get() && err !is kotlinx.coroutines.CancellationException) {
                    _uiState.update {
                        it.copy(
                            isGeneratingBoard = false,
                            statusMessage = "棋盘生成失败，请重试",
                        )
                    }
                }
            } finally {
                if (genJob === thisJob) {
                    _uiState.update { it.copy(isGeneratingBoard = false) }
                }
            }
        }
        genJob = thisJob
    }

    fun requestHint() {
        val snap = engine.snapshot()
        if (snap.firstClick || snap.gameOver || snap.placing) return
        hintCancel?.set(true)
        hintJob?.cancel()
        val expectedGameId = snap.gameId
        val expectedVersion = snap.boardVersion
        val cancel = AtomicBoolean(false)
        hintCancel = cancel
        _uiState.update { it.copy(isComputingHint = true) }

        hintJob = viewModelScope.launch {
            val analysis = withContext(Dispatchers.Default) {
                Solver.analyzeWithRemaining(
                    rows = snap.rows,
                    cols = snap.cols,
                    board = snap.board,
                    revealed = snap.revealed,
                    flagged = snap.flagged,
                    totalMines = snap.mines,
                    cancel = cancel,
                )
            }
            if (cancel.get() || engine.gameId != expectedGameId || engine.boardVersion != expectedVersion || engine.gameOver) {
                _uiState.update { it.copy(isComputingHint = false) }
                return@launch
            }
            val hintIdx = if (analysis.hasContradiction) {
                null
            } else {
                analysis.safe.firstOrNull { !snap.revealed[it] && !snap.flagged[it] }
                    ?: analysis.probs.entries
                        .filter { (idx, _) -> !snap.revealed[idx] && !snap.flagged[idx] && idx !in analysis.mines }
                        .minByOrNull { it.value }
                        ?.key
            }
            engine.setHintCell(hintIdx, consumeHint = hintIdx != null)
            if (hintIdx != null) {
                sound.play(GameSoundEvent.HINT)
                haptics.perform(GameSoundEvent.HINT)
                val savedSnapshot = engine.toSavedGame()
                if (savedSnapshot != null) {
                    viewModelScope.launch { storage.saveGame(savedSnapshot) }
                }
            }
            _uiState.update {
                it.copy(
                    isComputingHint = false,
                    board = engine.snapshot(),
                    statusMessage = when {
                        analysis.hasContradiction -> "当前插旗存在矛盾，请检查标雷位置"
                        hintIdx == null -> "当前无可提示格子"
                        else -> null
                    },
                )
            }
        }
    }

    fun performUndo() {
        val res = engine.performUndo()
        applyEngineResult(res)
    }

    fun toggleActionMode() {
        val cur = _uiState.value.settings
        val next = cur.copy(
            actionMode = if (cur.actionMode == ActionMode.NORMAL) ActionMode.SWAP else ActionMode.NORMAL
        )
        updateSettings(next)
    }

    fun updateSettings(newSettings: Settings) {
        val sanitized = newSettings.sanitized()
        sound.enabled = sanitized.soundEnabled
        haptics.enabled = sanitized.hapticsEnabled
        haptics.intensity = sanitized.hapticsIntensity
        _uiState.update { it.copy(settings = sanitized) }
        storage.enqueuePersist { storage.saveSettings(sanitized) }
    }

    fun updateTheme(newTheme: ThemeState) {
        _uiState.update { it.copy(theme = newTheme) }
        storage.enqueuePersist { storage.saveTheme(newTheme) }
    }

    fun exportBackupJson(): String {
        val s = _uiState.value
        return BackupCodec.encodeBackup(s.settings, s.theme, s.meta, pretty = true)
    }

    fun importBackupJson(raw: String) {
        val cur = _uiState.value
        BackupCodec.decodeBackupMerged(raw, cur.settings, cur.theme, cur.meta)
            .onSuccess { payload ->
                sound.enabled = payload.settings.soundEnabled
                haptics.enabled = payload.settings.hapticsEnabled
                haptics.intensity = payload.settings.hapticsIntensity
                _uiState.update {
                    it.copy(
                        settings = payload.settings,
                        theme = payload.theme,
                        meta = payload.meta,
                        statusMessage = "备份导入成功",
                    )
                }
                viewModelScope.launch {
                    storage.backupBeforeImport()
                    storage.saveSettings(payload.settings)
                    storage.saveTheme(payload.theme)
                    storage.saveMeta(payload.meta)
                }
            }
            .onFailure { err ->
                _uiState.update { it.copy(statusMessage = "导入失败：${err.message ?: "格式错误"}") }
            }
    }

    fun openReplay(rows: Int, cols: Int, replayData: ReplayData): Boolean {
        val ok = replayController.open(rows, cols, replayData)
        if (!ok) {
            _uiState.update { it.copy(statusMessage = "该对局没有可用的回放数据") }
            return false
        }
        _uiState.update { it.copy(boardScale = 1.0f, boardOffset = Offset.Zero) }
        syncReplayState()
        startReplayLoop()
        return true
    }

    fun closeReplay() {
        replayJob?.cancel()
        replayController.close()
        _uiState.update { it.copy(replay = ReplayUiState()) }
    }

    fun toggleReplayPlay() {
        replayController.togglePlay()
        syncReplayState()
    }

    fun setReplaySpeed(speed: Float) {
        replayController.setSpeed(speed)
        syncReplayState()
    }

    fun seekReplay(stepIndex: Int) {
        replayController.seekTo(stepIndex, pause = false)
        syncReplayState()
    }

    fun stepReplayBy(delta: Int) {
        if (!replayController.active) return
        val target = (replayController.shownIndex + delta).coerceIn(0, (replayController.stepCount - 1).coerceAtLeast(0))
        replayController.seekTo(target, pause = true)
        syncReplayState()
    }

    fun openLatestReplay(): Boolean {
        val state = _uiState.value
        val directRp = state.lastReplayData
        if (directRp != null && state.lastReplayRows > 0 && state.lastReplayCols > 0) {
            return openReplay(state.lastReplayRows, state.lastReplayCols, directRp)
        }
        val latest = state.meta.hist.firstOrNull() ?: return false
        val rp = latest.rp ?: return false
        return openReplay(latest.r, latest.c, rp)
    }

    private fun startReplayLoop() {
        replayJob?.cancel()
        replayJob = viewModelScope.launch {
            var last = System.currentTimeMillis()
            while (isActive && replayController.active) {
                delay(33L)
                val now = System.currentTimeMillis()
                val dt = now - last
                last = now
                if (replayController.playing) {
                    replayController.tick(dt)
                    syncReplayState()
                }
            }
        }
    }

    private fun syncReplayState() {
        val n = replayController.rows * replayController.cols
        val b = IntArray(n) { i ->
            val ch = replayController.board.getOrNull(i) ?: '0'
            if (ch == 'm') -1 else (ch - '0').coerceIn(0, 8)
        }
        val rev = BooleanArray(n) { i -> replayController.state.getOrElse(i) { 0 } == 1.toByte() }
        val flg = BooleanArray(n) { i -> replayController.state.getOrElse(i) { 0 } == 2.toByte() }
        val qst = BooleanArray(n) { i -> replayController.state.getOrElse(i) { 0 } == 3.toByte() }
        val curIdx = replayController.shownIndex.coerceAtLeast(0)
        _uiState.update {
            it.copy(
                replay = ReplayUiState(
                    active = replayController.active,
                    rows = replayController.rows,
                    cols = replayController.cols,
                    board = b,
                    revealed = rev,
                    flagged = flg,
                    questioned = qst,
                    wrongFlags = replayController.wrongFlags.copyOf(),
                    explodedIndex = replayController.explodedIndex,
                    stepIndex = curIdx,
                    stepCount = replayController.stepCount,
                    playing = replayController.playing,
                    speed = replayController.speed,
                    actionLabel = replayController.actions.getOrElse(curIdx) { "" },
                    cursor = replayController.interpolatedCursor(),
                )
            )
        }
    }

    private fun applyEngineResult(res: EngineActionResult) {
        res.events.forEach { ev ->
            if (ev == GameSoundEvent.OPEN) {
                sound.playReveal((res.revealValue ?: 1).coerceIn(0, 8))
            } else {
                sound.play(ev)
            }
            haptics.perform(ev)
        }
        val snap = engine.snapshot()
        _uiState.update { cur ->
            cur.copy(
                board = snap,
                meta = res.updatedMeta ?: cur.meta,
                lastReplayData = res.replayData ?: if (snap.gameOver) cur.lastReplayData else null,
                lastReplayRows = if (res.replayData != null) snap.rows else if (snap.gameOver) cur.lastReplayRows else 0,
                lastReplayCols = if (res.replayData != null) snap.cols else if (snap.gameOver) cur.lastReplayCols else 0,
                statusMessage = res.toastMessage ?: cur.statusMessage,
                hasSavedGame = when {
                    res.shouldClearSavedGame -> false
                    res.shouldSaveGame -> true
                    else -> cur.hasSavedGame
                },
            )
        }
        val savedSnapshot = if (res.shouldSaveGame && !res.shouldClearSavedGame) {
            engine.toSavedGame()
        } else null
        storage.enqueuePersist {
            res.updatedMeta?.let { storage.saveMeta(it) }
            if (res.shouldClearSavedGame) {
                storage.clearSavedGame()
            } else if (savedSnapshot != null) {
                storage.saveGame(savedSnapshot)
            }
        }
    }

    private fun cancelAsyncTasks() {
        genCancel?.set(true)
        genJob?.cancel()
        hintCancel?.set(true)
        hintJob?.cancel()
    }

    fun pauseTimer() {
        engine.stopTimer()
        _uiState.update { it.copy(board = engine.snapshot()) }
    }

    fun resumeTimer() {
        if (!engine.firstClick && !engine.gameOver && !engine.placing && !_uiState.value.replay.active) {
            engine.startTimer()
            _uiState.update { it.copy(board = engine.snapshot()) }
        }
    }

    fun restartCurrentGame() {
        val run = engine.activeRun
        when {
            run?.isCampaign == true -> startCampaignLevel(run.campaignLevel)
            run?.isDaily == true -> startDailyChallenge()
            else -> startNewGame()
        }
    }

    fun showStatusMessage(msg: String) {
        _uiState.update { it.copy(statusMessage = msg) }
    }

    override fun onCleared() {
        super.onCleared()
        cancelAsyncTasks()
        timerJob?.cancel()
        replayJob?.cancel()
    }

    class Factory(
        private val storage: StorageRepository,
        private val sound: SoundManager,
        private val haptics: HapticsManager,
    ) : ViewModelProvider.Factory {
        @Suppress("UNCHECKED_CAST")
        override fun <T : ViewModel> create(modelClass: Class<T>): T =
            GameViewModel(storage, sound, haptics) as T
    }
}
