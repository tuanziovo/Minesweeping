package com.minesweeper.game.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlin.random.Random

/**
 * Pure JVM sound event signals emitted by [GameEngine].
 * Mapped to Android SoundPool/Haptics in platform layer.
 */
enum class GameSoundEvent {
    OPEN,
    CHORD,
    FLAG,
    UNFLAG,
    QUESTION,
    UNDO,
    HINT,
    WIN,
    LOSE,
    ACHIEVEMENT,
}

enum class WaveAnimKind {
    REVEAL,
    MINE_REVEAL,
    FLAG_REVEAL,
}

data class WaveItem(
    val index: Int,
    val delayMs: Float,
    val kind: WaveAnimKind,
)

data class UndoSnapshot(
    val bits: ByteArray,
    val flagCount: Int,
    val revealedCount: Int,
    val mines: Int,
    val usefulClicks: Int,
    val timeMs: Long,
    val gameOver: Boolean,
) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is UndoSnapshot) return false
        return bits.contentEquals(other.bits) &&
            flagCount == other.flagCount &&
            revealedCount == other.revealedCount &&
            mines == other.mines &&
            usefulClicks == other.usefulClicks &&
            timeMs == other.timeMs &&
            gameOver == other.gameOver
    }

    override fun hashCode(): Int {
        var result = bits.contentHashCode()
        result = 31 * result + flagCount
        result = 31 * result + revealedCount
        result = 31 * result + mines
        result = 31 * result + usefulClicks
        result = 31 * result + timeMs.hashCode()
        result = 31 * result + gameOver.hashCode()
        return result
    }
}

data class SettlementInfo(
    val win: Boolean,
    val cheated: Boolean,
    val undoUsed: Boolean,
    val recorded: Boolean,
    val newRecord: Boolean,
    val unlockedAchievements: List<Int> = emptyList(),
)

@Serializable
data class ActiveRun(
    @SerialName("is_daily")
    val isDaily: Boolean = false,
    @SerialName("is_campaign")
    val isCampaign: Boolean = false,
    @SerialName("daily_date")
    val dailyDate: String = "",
    @SerialName("campaign_level")
    val campaignLevel: Int = 0,
    val seed: Long? = null,
)

@Serializable
data class SavedGame(
    val v: Int = 1,
    val difficulty: Difficulty,
    val mode: GameMode,
    @SerialName("base_difficulty")
    val baseDifficulty: Difficulty,
    @SerialName("base_mode")
    val baseMode: GameMode,
    val rows: Int,
    val cols: Int,
    val mines: Int,
    val board: List<Int>,
    val revealed: List<Boolean>,
    val flagged: List<Boolean>,
    val questioned: List<Boolean>,
    @SerialName("time_ms")
    val timeMs: Long,
    val cheated: Boolean,
    @SerialName("undo_used")
    val undoUsed: Boolean,
    @SerialName("noguess_fallback")
    val noGuessFallback: Boolean,
    @SerialName("hints_used")
    val hintsUsed: Int,
    val bv3: Int,
    @SerialName("useful_clicks")
    val usefulClicks: Int,
    @SerialName("active_run")
    val activeRun: ActiveRun? = null,
)

data class BoardSnapshot(
    val gameId: Long,
    val boardVersion: Long,
    val difficulty: Difficulty,
    val mode: GameMode,
    val rows: Int,
    val cols: Int,
    val mines: Int,
    val board: IntArray,
    val revealed: BooleanArray,
    val flagged: BooleanArray,
    val questioned: BooleanArray,
    val wrongFlags: BooleanArray,
    val flagCount: Int,
    val revealedCount: Int,
    val nonMineCount: Int,
    val firstClick: Boolean,
    val placing: Boolean,
    val gameOver: Boolean,
    val timerRunning: Boolean,
    val timeMs: Long,
    val canUndo: Boolean,
    val undoCount: Int,
    val cheated: Boolean,
    val undoUsed: Boolean,
    val noGuessFallback: Boolean,
    val hintsUsed: Int,
    val bv3: Int,
    val usefulClicks: Int,
    val explodedIndex: Int?,
    val hintCellIndex: Int?,
    val settlement: SettlementInfo?,
    val activeRun: ActiveRun?,
    val toastMessage: String?,
    val waveItems: List<WaveItem>,
) {
    val minesRemaining: Int get() = mines - flagCount

    val bv3PerSec: Double
        get() {
            val secs = timeMs / 1000.0
            return if (secs > 0.001 && bv3 > 0) bv3 / secs else 0.0
        }

    val ioe: Double
        get() = if (usefulClicks > 0 && bv3 > 0) {
            (bv3.toDouble() / usefulClicks.toDouble()).coerceAtMost(1.0)
        } else {
            0.0
        }

    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is BoardSnapshot) return false
        return gameId == other.gameId &&
            boardVersion == other.boardVersion &&
            difficulty == other.difficulty &&
            mode == other.mode &&
            rows == other.rows &&
            cols == other.cols &&
            mines == other.mines &&
            board.contentEquals(other.board) &&
            revealed.contentEquals(other.revealed) &&
            flagged.contentEquals(other.flagged) &&
            questioned.contentEquals(other.questioned) &&
            wrongFlags.contentEquals(other.wrongFlags) &&
            flagCount == other.flagCount &&
            revealedCount == other.revealedCount &&
            nonMineCount == other.nonMineCount &&
            firstClick == other.firstClick &&
            placing == other.placing &&
            gameOver == other.gameOver &&
            timerRunning == other.timerRunning &&
            timeMs == other.timeMs &&
            canUndo == other.canUndo &&
            undoCount == other.undoCount &&
            cheated == other.cheated &&
            undoUsed == other.undoUsed &&
            noGuessFallback == other.noGuessFallback &&
            hintsUsed == other.hintsUsed &&
            bv3 == other.bv3 &&
            usefulClicks == other.usefulClicks &&
            explodedIndex == other.explodedIndex &&
            hintCellIndex == other.hintCellIndex &&
            settlement == other.settlement &&
            activeRun == other.activeRun &&
            toastMessage == other.toastMessage &&
            waveItems == other.waveItems
    }

    override fun hashCode(): Int {
        var result = gameId.hashCode()
        result = 31 * result + boardVersion.hashCode()
        result = 31 * result + rows
        result = 31 * result + cols
        result = 31 * result + mines
        result = 31 * result + board.contentHashCode()
        result = 31 * result + revealed.contentHashCode()
        result = 31 * result + flagged.contentHashCode()
        result = 31 * result + questioned.contentHashCode()
        result = 31 * result + wrongFlags.contentHashCode()
        result = 31 * result + timeMs.hashCode()
        return result
    }
}

data class EngineActionResult(
    val changed: Boolean = false,
    val events: List<GameSoundEvent> = emptyList(),
    val updatedMeta: MetaData? = null,
    val shouldClearSavedGame: Boolean = false,
    val shouldSaveGame: Boolean = false,
    val toastMessage: String? = null,
    val replayData: ReplayData? = null,
    val revealValue: Int? = null,
)

/**
 * Pure Kotlin game state machine for Minesweeper.
 * Zero Android dependencies so unit tests execute fast on the JVM.
 */
class GameEngine(
    initialSettings: Settings = Settings(),
    private val clockMs: () -> Long = { System.currentTimeMillis() },
) {
    var difficulty: Difficulty = initialSettings.difficulty
        private set
    var mode: GameMode = initialSettings.mode
        private set
    var baseDifficulty: Difficulty = initialSettings.difficulty
        private set
    var baseMode: GameMode = initialSettings.mode
        private set
    var rows: Int = 16
        private set
    var cols: Int = 16
        private set
    var mines: Int = 40
        private set

    private var board: IntArray = IntArray(0)
    private var revealed: BooleanArray = BooleanArray(0)
    private var flagged: BooleanArray = BooleanArray(0)
    private var questioned: BooleanArray = BooleanArray(0)
    private var wrongFlags: BooleanArray = BooleanArray(0)

    var flagCount: Int = 0
        private set
    var revealedCount: Int = 0
        private set
    var nonMineCount: Int = 0
        private set

    var firstClick: Boolean = true
        private set
    var placing: Boolean = false
        private set
    var gameOver: Boolean = false
        private set
    var timerRunning: Boolean = false
        private set

    private var baseTimeMs: Long = 0L
    private var timerAnchorMs: Long? = null

    var gameId: Long = 1L
        private set
    var boardVersion: Long = 0L
        private set

    private val undoStack = ArrayDeque<UndoSnapshot>()
    var settlement: SettlementInfo? = null
        private set
    var cheated: Boolean = false
        private set
    var undoUsed: Boolean = false
        private set
    var noGuessFallback: Boolean = false
        private set
    var hintsUsed: Int = 0
        private set
    var bv3: Int = 0
        private set
    var usefulClicks: Int = 0
        private set

    var explodedIndex: Int? = null
        private set
    var hintCellIndex: Int? = null
        private set
    var activeRun: ActiveRun? = null
        private set

    private var undoConfirmAtMs: Long? = null
    private var toastMessage: String? = null
    private var lastWaveItems: List<WaveItem> = emptyList()
    private var countedGameId: Long = 0L

    private val replaySteps = mutableListOf<ReplayStep>()
    private val replayTrack = mutableListOf<List<Double>>()
    private var replayLastState: ByteArray = ByteArray(0)

    init {
        val cfg = configFor(initialSettings.difficulty, initialSettings, 16 to 16)
        resetInternal(cfg, initialSettings.difficulty, initialSettings.mode, null, initialSettings.difficulty, initialSettings.mode)
    }

    fun currentTimeMs(): Long {
        val anchor = timerAnchorMs
        return if (timerRunning && anchor != null) {
            (baseTimeMs + (clockMs() - anchor)).coerceAtLeast(baseTimeMs).coerceAtMost(9_999_000L)
        } else {
            baseTimeMs.coerceAtMost(9_999_000L)
        }
    }

    fun startTimer() {
        if (!timerRunning && !gameOver) {
            timerRunning = true
            timerAnchorMs = clockMs()
        }
    }

    fun stopTimer() {
        if (timerRunning) {
            baseTimeMs = currentTimeMs()
            timerRunning = false
            timerAnchorMs = null
        }
    }

    fun newGame(
        settings: Settings,
        difficultyOverride: Difficulty? = null,
        modeOverride: GameMode? = null,
        screenDims: Pair<Int, Int> = 16 to 16,
    ) {
        val diff = difficultyOverride ?: settings.difficulty
        val gameMode = modeOverride ?: settings.mode
        val cfg = configFor(diff, settings, screenDims)
        resetInternal(cfg, diff, gameMode, null, diff, gameMode)
    }

    fun startCampaignLevel(levelIndex: Int, currentSettings: Settings, maxUnlockedLevel: Int = CAMPAIGN_LEVELS.lastIndex) {
        val cap = maxUnlockedLevel.coerceIn(0, CAMPAIGN_LEVELS.lastIndex)
        val safeIdx = levelIndex.coerceIn(0, cap)
        val lvl = CAMPAIGN_LEVELS[safeIdx]
        val cfg = BoardConfig.sanitize(lvl.rows, lvl.cols, lvl.mines)
        val lvlMode = if (lvl.noGuess) GameMode.NO_GUESS else GameMode.TRADITIONAL
        val run = ActiveRun(isCampaign = true, campaignLevel = safeIdx)
        resetInternal(cfg, Difficulty.CAMP, lvlMode, run, currentSettings.difficulty, currentSettings.mode)
    }

    fun startDailyChallenge(dateKey: String, seed: Long, currentSettings: Settings) {
        val cfg = BoardConfig(rows = 16, cols = 16, mines = 40)
        val run = ActiveRun(isDaily = true, dailyDate = dateKey, seed = seed)
        resetInternal(cfg, Difficulty.DAILY, GameMode.TRADITIONAL, run, currentSettings.difficulty, currentSettings.mode)
    }

    private fun resetInternal(
        cfg: BoardConfig,
        diff: Difficulty,
        gameMode: GameMode,
        run: ActiveRun?,
        baseDiff: Difficulty,
        baseM: GameMode,
    ) {
        rows = cfg.rows
        cols = cfg.cols
        mines = cfg.mines
        val n = rows * cols
        difficulty = diff
        mode = gameMode
        baseDifficulty = baseDiff
        baseMode = baseM
        board = IntArray(n)
        revealed = BooleanArray(n)
        flagged = BooleanArray(n)
        questioned = BooleanArray(n)
        wrongFlags = BooleanArray(n)
        flagCount = 0
        revealedCount = 0
        nonMineCount = (n - mines).coerceAtLeast(0)
        firstClick = true
        placing = false
        gameOver = false
        timerRunning = false
        baseTimeMs = 0L
        timerAnchorMs = null
        gameId += 1L
        boardVersion = 0L
        undoStack.clear()
        settlement = null
        cheated = false
        undoUsed = false
        noGuessFallback = false
        hintsUsed = 0
        bv3 = 0
        usefulClicks = 0
        explodedIndex = null
        hintCellIndex = null
        activeRun = run
        undoConfirmAtMs = null
        toastMessage = null
        lastWaveItems = emptyList()
        replaySteps.clear()
        replayTrack.clear()
        replayLastState = ByteArray(n)
    }

    fun canUndo(): Boolean =
        !firstClick &&
            !placing &&
            !(gameOver && settlement?.win == true) &&
            undoStack.isNotEmpty()

    fun setPlacing(value: Boolean) {
        placing = value
    }

    fun setHintCell(index: Int?, consumeHint: Boolean = true) {
        hintCellIndex = index
        if (index != null && consumeHint) {
            hintsUsed += 1
            cheated = true
        }
    }

    fun clearToast() {
        toastMessage = null
    }

    /**
     * Installs a pre-generated board (e.g. from async [Solver] or standard random generation)
     * and immediately reveals the first-click coordinate.
     */
    fun applyGeneratedBoardAndReveal(
        generatedBoard: IntArray,
        startRow: Int,
        startCol: Int,
        fallbackUsed: Boolean,
        settings: Settings,
        meta: MetaData,
    ): EngineActionResult {
        if (!firstClick || generatedBoard.size != rows * cols || startRow !in 0 until rows || startCol !in 0 until cols) {
            placing = false
            return EngineActionResult(changed = false)
        }
        board = generatedBoard.copyOf()
        mines = board.count { it == -1 }
        nonMineCount = (rows * cols - mines).coerceAtLeast(0)
        bv3 = calculate3BV(board, rows, cols)
        firstClick = false
        placing = false
        noGuessFallback = fallbackUsed
        startReplay()
        startTimer()
        return revealInternal(startRow, startCol, settings, meta, isFirstReveal = true)
    }

    /**
     * Direct reveal entry point. If [firstClick] is true, generates a standard safe-zone board
     * immediately unless the caller uses async generation via [applyGeneratedBoardAndReveal].
     */
    fun revealCell(
        r: Int,
        c: Int,
        settings: Settings,
        meta: MetaData,
        randomSeed: Long? = null,
    ): EngineActionResult {
        if (r !in 0 until rows || c !in 0 until cols) return EngineActionResult()
        val idx = r * cols + c
        if (flagged[idx] || revealed[idx] || placing || gameOver) return EngineActionResult()

        if (firstClick) {
            val seed = randomSeed ?: activeRun?.seed
            val generated = generateStandardBoard(rows, cols, mines, r, c, seed)
            val fallback = mode == GameMode.NO_GUESS
            return applyGeneratedBoardAndReveal(generated, r, c, fallbackUsed = fallback, settings, meta)
        }
        return revealInternal(r, c, settings, meta, isFirstReveal = false)
    }

    private fun revealInternal(
        r: Int,
        c: Int,
        settings: Settings,
        meta: MetaData,
        isFirstReveal: Boolean,
    ): EngineActionResult {
        if (r !in 0 until rows || c !in 0 until cols) return EngineActionResult()
        val idx = r * cols + c
        if (flagged[idx] || revealed[idx] || gameOver) return EngineActionResult()

        if (!isFirstReveal) {
            pushUndo()
        }
        hintCellIndex = null
        usefulClicks += 1

        val events = mutableListOf<GameSoundEvent>()
        val wave = mutableListOf<WaveItem>()

        if (board[idx] == -1) {
            revealed[idx] = true
            revealedCount += 1
            explodedIndex = idx
            boardVersion += 1L
            val settled = settleGame(win = false, meta = meta, wave = wave)
            events += GameSoundEvent.LOSE
            lastWaveItems = wave
            captureReplayStep("踩雷", force = true, r to c)
            return EngineActionResult(
                changed = true,
                events = events,
                updatedMeta = settled.first,
                shouldClearSavedGame = true,
                replayData = buildReplayData(),
            )
        }

        // BFS flood fill for zeros
        val queue = ArrayDeque<Int>()
        val visitedDist = HashMap<Int, Int>()
        queue.add(idx)
        visitedDist[idx] = 0
        revealed[idx] = true
        questioned[idx] = false
        revealedCount += 1

        while (queue.isNotEmpty()) {
            val cur = queue.removeFirst()
            val curDist = visitedDist[cur] ?: 0
            val cr = cur / cols
            val cc = cur % cols
            wave += WaveItem(cur, (curDist * 22f).coerceAtMost(240f), WaveAnimKind.REVEAL)
            if (board[cur] == 0) {
                forEachNeighbor(cr, cc, rows, cols) { nr, nc ->
                    val ni = nr * cols + nc
                    if (!revealed[ni] && !flagged[ni] && board[ni] != -1) {
                        revealed[ni] = true
                        questioned[ni] = false
                        revealedCount += 1
                        visitedDist[ni] = curDist + 1
                        queue.add(ni)
                    }
                }
            }
        }

        lastWaveItems = wave
        boardVersion += 1L

        if (revealedCount >= nonMineCount) {
            val settled = settleGame(win = true, meta = meta, wave = wave)
            events += GameSoundEvent.WIN
            if (settled.second.unlockedAchievements.isNotEmpty()) {
                events += GameSoundEvent.ACHIEVEMENT
            }
            captureReplayStep("翻开", force = true, r to c)
            return EngineActionResult(
                changed = true,
                events = events,
                updatedMeta = settled.first,
                shouldClearSavedGame = true,
                replayData = buildReplayData(),
            )
        }

        events += GameSoundEvent.OPEN
        captureReplayStep("翻开", force = false, r to c)
        return EngineActionResult(
            changed = true,
            events = events,
            shouldSaveGame = true,
            revealValue = board[idx].coerceIn(0, 8),
        )
    }

    fun toggleFlag(r: Int, c: Int, settings: Settings): EngineActionResult {
        if (r !in 0 until rows || c !in 0 until cols) return EngineActionResult()
        val idx = r * cols + c
        if (firstClick || revealed[idx] || placing || gameOver) return EngineActionResult()

        pushUndo()
        val events = mutableListOf<GameSoundEvent>()
        if (flagged[idx]) {
            flagged[idx] = false
            flagCount = (flagCount - 1).coerceAtLeast(0)
            if (settings.questionMarkEnabled) {
                questioned[idx] = true
                events += GameSoundEvent.QUESTION
            } else {
                events += GameSoundEvent.UNFLAG
            }
        } else if (questioned[idx]) {
            questioned[idx] = false
            events += GameSoundEvent.UNFLAG
        } else {
            flagged[idx] = true
            flagCount += 1
            events += GameSoundEvent.FLAG
        }
        boardVersion += 1L
        captureReplayStep("标记", force = true, r to c)
        return EngineActionResult(
            changed = true,
            events = events,
            shouldSaveGame = true,
        )
    }

    fun chordCell(r: Int, c: Int, settings: Settings, meta: MetaData): EngineActionResult {
        if (r !in 0 until rows || c !in 0 until cols) return EngineActionResult()
        val idx = r * cols + c
        if (firstClick || !revealed[idx] || placing || gameOver) return EngineActionResult()
        val target = board[idx]
        if (target <= 0) return EngineActionResult()

        var adjFlags = 0
        val targets = mutableListOf<Pair<Int, Int>>()
        forEachNeighbor(r, c, rows, cols) { nr, nc ->
            val ni = nr * cols + nc
            if (flagged[ni]) adjFlags += 1
            else if (!revealed[ni]) targets += nr to nc
        }
        if (adjFlags != target || targets.isEmpty()) return EngineActionResult()

        pushUndo()
        hintCellIndex = null
        usefulClicks += 1

        val events = mutableListOf<GameSoundEvent>()
        val wave = mutableListOf<WaveItem>()
        var hitMineIdx: Int? = null

        for ((nr, nc) in targets) {
            val ni = nr * cols + nc
            if (revealed[ni] || flagged[ni]) continue
            if (board[ni] == -1) {
                revealed[ni] = true
                revealedCount += 1
                hitMineIdx = ni
            } else {
                val queue = ArrayDeque<Int>()
                val distMap = HashMap<Int, Int>()
                queue.add(ni)
                distMap[ni] = 0
                revealed[ni] = true
                questioned[ni] = false
                revealedCount += 1
                while (queue.isNotEmpty()) {
                    val cur = queue.removeFirst()
                    val dist = distMap[cur] ?: 0
                    wave += WaveItem(cur, (dist * 20f).coerceAtMost(200f), WaveAnimKind.REVEAL)
                    if (board[cur] == 0) {
                        val cr = cur / cols
                        val cc = cur % cols
                        forEachNeighbor(cr, cc, rows, cols) { zr, zc ->
                            val zi = zr * cols + zc
                            if (!revealed[zi] && !flagged[zi] && board[zi] != -1) {
                                revealed[zi] = true
                                questioned[zi] = false
                                revealedCount += 1
                                distMap[zi] = dist + 1
                                queue.add(zi)
                            }
                        }
                    }
                }
            }
        }

        lastWaveItems = wave
        boardVersion += 1L

        if (hitMineIdx != null) {
            explodedIndex = hitMineIdx
            val settled = settleGame(win = false, meta = meta, wave = wave)
            events += GameSoundEvent.LOSE
            captureReplayStep("双击踩雷", force = true, (hitMineIdx / cols) to (hitMineIdx % cols))
            return EngineActionResult(
                changed = true,
                events = events,
                updatedMeta = settled.first,
                shouldClearSavedGame = true,
                replayData = buildReplayData(),
            )
        }

        if (revealedCount >= nonMineCount) {
            val settled = settleGame(win = true, meta = meta, wave = wave)
            events += GameSoundEvent.WIN
            if (settled.second.unlockedAchievements.isNotEmpty()) {
                events += GameSoundEvent.ACHIEVEMENT
            }
            captureReplayStep("和弦", force = true, r to c)
            return EngineActionResult(
                changed = true,
                events = events,
                updatedMeta = settled.first,
                shouldClearSavedGame = true,
                replayData = buildReplayData(),
            )
        }

        events += GameSoundEvent.CHORD
        captureReplayStep("和弦", force = false, r to c)
        return EngineActionResult(
            changed = true,
            events = events,
            shouldSaveGame = true,
        )
    }

    fun performUndo(): EngineActionResult {
        if (!canUndo()) return EngineActionResult()
        val now = clockMs()
        if (!undoUsed && (undoConfirmAtMs == null || now - undoConfirmAtMs!! > 3000L)) {
            undoConfirmAtMs = now
            toastMessage = "撤销后不计成绩，再点一次确认"
            return EngineActionResult(toastMessage = toastMessage)
        }
        undoConfirmAtMs = null
        toastMessage = null
        hintCellIndex = null
        boardVersion += 1L
        val snap = undoStack.removeLast()
        val wasOver = gameOver
        if (wasOver && !snap.gameOver) {
            settlement = null
            explodedIndex = null
            wrongFlags = BooleanArray(rows * cols)
        }
        cheated = true
        undoUsed = true
        for (i in snap.bits.indices) {
            if (i < revealed.size) {
                val b = snap.bits[i].toInt()
                revealed[i] = (b and 1) != 0
                flagged[i] = (b and 2) != 0
                questioned[i] = (b and 4) != 0
            }
        }
        flagCount = snap.flagCount
        revealedCount = snap.revealedCount
        mines = snap.mines
        usefulClicks = snap.usefulClicks
        baseTimeMs = snap.timeMs
        gameOver = snap.gameOver
        if (wasOver && !snap.gameOver) {
            timerRunning = false
            timerAnchorMs = null
            startTimer()
        } else if (timerRunning) {
            timerAnchorMs = clockMs()
        }
        captureReplayStep("撤销", force = false, null)
        return EngineActionResult(
            changed = true,
            events = listOf(GameSoundEvent.UNDO),
            shouldSaveGame = !gameOver,
        )
    }

    private fun pushUndo() {
        if (firstClick) return
        val bits = ByteArray(revealed.size) { i ->
            var b = 0
            if (revealed[i]) b = b or 1
            if (flagged[i]) b = b or 2
            if (questioned[i]) b = b or 4
            b.toByte()
        }
        undoStack.addLast(
            UndoSnapshot(
                bits = bits,
                flagCount = flagCount,
                revealedCount = revealedCount,
                mines = mines,
                usefulClicks = usefulClicks,
                timeMs = currentTimeMs(),
                gameOver = gameOver,
            )
        )
        while (undoStack.size > MAX_UNDO_STEPS) {
            undoStack.removeFirst()
        }
    }

    private fun settleGame(
        win: Boolean,
        meta: MetaData,
        wave: MutableList<WaveItem>,
    ): Pair<MetaData, SettlementInfo> {
        stopTimer()
        gameOver = true
        val n = rows * cols
        if (win) {
            for (i in 0 until n) {
                if (board[i] == -1 && !flagged[i]) {
                    flagged[i] = true
                    questioned[i] = false
                    flagCount += 1
                    wave += WaveItem(i, 40f, WaveAnimKind.FLAG_REVEAL)
                }
            }
        } else {
            for (i in 0 until n) {
                if (board[i] == -1 && !revealed[i] && !flagged[i]) {
                    revealed[i] = true
                    revealedCount += 1
                    wave += WaveItem(i, 60f, WaveAnimKind.MINE_REVEAL)
                }
                if (flagged[i] && board[i] != -1) {
                    wrongFlags[i] = true
                }
            }
        }

        val elapsedMs = currentTimeMs()
        val isNoGuess = mode == GameMode.NO_GUESS && !noGuessFallback
        val recorded = !cheated && !undoUsed && countedGameId != gameId
        var updatedMeta = meta
        var newRecord = false
        val newlyUnlocked = mutableListOf<Int>()

        if (recorded) {
            countedGameId = gameId
            val oldUnlocked = ACHIEVEMENTS.indices.filter { achievementProgress(it, meta).first }.toSet()
            val played = meta.played + 1
            val wins = if (win) meta.wins + 1 else meta.wins
            val mpT = if (!isNoGuess) {
                ModePair(meta.mpTraditional.played + 1, meta.mpTraditional.wins + if (win) 1 else 0)
            } else meta.mpTraditional
            val mpN = if (isNoGuess) {
                ModePair(meta.mpNoGuess.played + 1, meta.mpNoGuess.wins + if (win) 1 else 0)
            } else meta.mpNoGuess

            val best = meta.best.toMutableMap()
            val bestNg = meta.bestNg.toMutableMap()
            val daily = meta.daily.toMutableMap()
            var ngWins = meta.ng
            var cleanWins = meta.clean
            var campProgress = meta.camp

            if (win) {
                if (isNoGuess) {
                    if (difficulty == Difficulty.EASY || difficulty == Difficulty.MEDIUM || difficulty == Difficulty.HARD) {
                        ngWins += 1
                        val prev = bestNg[difficulty.key]
                        if (prev == null || elapsedMs < prev) {
                            bestNg[difficulty.key] = elapsedMs
                            newRecord = true
                        }
                    }
                } else {
                    if (difficulty == Difficulty.EASY || difficulty == Difficulty.MEDIUM || difficulty == Difficulty.HARD) {
                        val prev = best[difficulty.key]
                        if (prev == null || elapsedMs < prev) {
                            best[difficulty.key] = elapsedMs
                            newRecord = true
                        }
                    }
                }
                if (difficulty == Difficulty.MEDIUM && !cheated && !undoUsed && hintsUsed == 0) {
                    cleanWins += 1
                }
                activeRun?.let { run ->
                    if (run.isDaily && run.dailyDate.isNotBlank()) {
                        val prev = daily[run.dailyDate]
                        if (prev == null || elapsedMs < prev) {
                            daily[run.dailyDate] = elapsedMs
                        }
                    }
                    if (run.isCampaign && run.campaignLevel in CAMPAIGN_LEVELS.indices) {
                        val requiresNoGuess = CAMPAIGN_LEVELS[run.campaignLevel].noGuess
                        val modeOk = if (requiresNoGuess) {
                            mode == GameMode.NO_GUESS && !noGuessFallback
                        } else {
                            true
                        }
                        if (modeOk) {
                            val nextLvl = (run.campaignLevel + 1).coerceAtMost(CAMPAIGN_LEVELS.size)
                            if (nextLvl > campProgress) campProgress = nextLvl
                        }
                    }
                }
            }

            val entry = HistoryEntry(
                t = clockMs(),
                d = difficulty,
                m = if (isNoGuess) "noguess" else "traditional",
                w = win,
                ms = elapsedMs,
                r = rows,
                c = cols,
                n = mines,
                x = cheated,
                f = noGuessFallback,
                rp = buildReplayData(),
            )
            val newHist = (listOf(entry) + meta.hist).take(200)
            val candidate = meta.copy(
                played = played,
                wins = wins,
                ng = ngWins,
                clean = cleanWins,
                best = best,
                bestNg = bestNg,
                mpTraditional = mpT,
                mpNoGuess = mpN,
                hist = newHist,
                daily = daily,
                camp = campProgress,
            )
            val achMap = meta.ach.toMutableMap()
            ACHIEVEMENTS.indices.forEach { idx ->
                val done = achievementProgress(idx, candidate).first
                if (done && idx !in oldUnlocked) {
                    newlyUnlocked += idx
                    achMap[idx.toString()] = clockMs()
                }
            }
            updatedMeta = candidate.copy(ach = achMap)
        }

        val info = SettlementInfo(
            win = win,
            cheated = cheated,
            undoUsed = undoUsed,
            recorded = recorded,
            newRecord = newRecord,
            unlockedAchievements = newlyUnlocked,
        )
        settlement = info
        return updatedMeta to info
    }

    private fun startReplay() {
        val n = rows * cols
        replaySteps.clear()
        replaySteps += ReplayStep(t = 0L, a = "开始", c = "", p = -1)
        replayTrack.clear()
        replayLastState = ByteArray(n)
    }

    fun pushReplayPosition(x: Double, y: Double, snap: Boolean): Long {
        if (replaySteps.isEmpty() || (replayTrack.size >= 8000 && !snap)) {
            return currentTimeMs()
        }
        val rx = (x * 1000.0).roundToInt() / 1000.0
        val ry = (y * 1000.0).roundToInt() / 1000.0
        val stamp = currentTimeMs()
        val last = replayTrack.lastOrNull()
        if (last != null && hypot(rx - last[1], ry - last[2]) < 0.025) {
            if (snap) {
                val t = maxOf(last[0].toLong(), stamp)
                replayTrack[replayTrack.lastIndex] = listOf(t.toDouble(), rx, ry)
                return t
            }
            return last[0].toLong()
        }
        val t = maxOf((last?.get(0)?.toLong() ?: -1L) + 1L, stamp)
        replayTrack += listOf(t.toDouble(), rx, ry)
        return t
    }

    private fun captureReplayStep(action: String, force: Boolean, pos: Pair<Int, Int>?) {
        if (replaySteps.isEmpty() || firstClick) return
        val n = rows * cols
        val st = ByteArray(n)
        val diff = StringBuilder()
        for (i in 0 until n) {
            val code: Byte = when {
                flagged[i] -> 2
                questioned[i] -> 3
                revealed[i] -> 1
                else -> 0
            }
            st[i] = code
            if (code != replayLastState[i]) {
                if (diff.isNotEmpty()) diff.append(',')
                diff.append(i.toString(36)).append(':').append(code.toInt())
            }
        }
        if (diff.isEmpty() && !force) return
        if (replaySteps.size >= 10_000 && !force) return
        var stepTime = currentTimeMs()
        var cellPos = -1
        if (pos != null && pos.first in 0 until rows && pos.second in 0 until cols) {
            cellPos = pos.first * cols + pos.second
            val ct = pushReplayPosition(pos.second + 0.5, pos.first + 0.5, snap = true)
            stepTime = maxOf(stepTime, ct)
        }
        replaySteps += ReplayStep(t = stepTime, a = action, c = diff.toString(), p = cellPos)
        replayLastState = st
    }

    fun buildReplayData(): ReplayData? {
        if (board.isEmpty() || replaySteps.isEmpty()) return null
        val encoded = buildString(board.size) {
            for (v in board) {
                append(if (v == -1) 'm' else ('0' + v))
            }
        }
        return ReplayData(
            v = 1,
            b = encoded,
            track = replayTrack.toList(),
            steps = replaySteps.toList(),
        )
    }

    fun toSavedGame(): SavedGame? {
        if (firstClick || placing || gameOver) return null
        return SavedGame(
            v = 1,
            difficulty = difficulty,
            mode = mode,
            baseDifficulty = baseDifficulty,
            baseMode = baseMode,
            rows = rows,
            cols = cols,
            mines = mines,
            board = board.toList(),
            revealed = revealed.toList(),
            flagged = flagged.toList(),
            questioned = questioned.toList(),
            timeMs = currentTimeMs(),
            cheated = cheated,
            undoUsed = undoUsed,
            noGuessFallback = noGuessFallback,
            hintsUsed = hintsUsed,
            bv3 = bv3,
            usefulClicks = usefulClicks,
            activeRun = activeRun,
        )
    }

    fun restoreSavedGame(saved: SavedGame): Boolean {
        val r = saved.rows
        val c = saved.cols
        if (r !in 5..100 || c !in 5..100) return false
        val n = r * c
        if (saved.board.size != n ||
            saved.revealed.size != n ||
            saved.flagged.size != n ||
            saved.questioned.size != n
        ) return false
        val actualMines = saved.board.count { it == -1 }
        if (actualMines <= 0 || actualMines >= n || actualMines != saved.mines) return false
        if (saved.board.any { it !in -1..8 }) return false
        for (row in 0 until r) {
            for (col in 0 until c) {
                val i = row * c + col
                if (saved.board[i] == -1) continue
                var count = 0
                forEachNeighbor(row, col, r, c) { nr, nc ->
                    if (saved.board[nr * c + nc] == -1) count += 1
                }
                if (saved.board[i] != count) return false
            }
        }

        val rev = BooleanArray(n) { saved.revealed[it] }
        val flg = BooleanArray(n) { saved.flagged[it] }
        val qst = BooleanArray(n) { saved.questioned[it] }
        for (i in 0 until n) {
            if (rev[i]) {
                if (saved.board[i] == -1) return false
                flg[i] = false
                qst[i] = false
            } else if (flg[i]) {
                qst[i] = false
            }
        }
        saved.activeRun?.let { run ->
            if (run.isCampaign && run.campaignLevel !in CAMPAIGN_LEVELS.indices) return false
        }
        val revCount = rev.count { it }
        val nonMines = n - actualMines
        if (revCount == 0 || revCount >= nonMines) return false

        difficulty = saved.difficulty
        mode = saved.mode
        baseDifficulty = saved.baseDifficulty
        baseMode = saved.baseMode
        rows = r
        cols = c
        mines = actualMines
        board = saved.board.toIntArray()
        revealed = rev
        flagged = flg
        questioned = qst
        wrongFlags = BooleanArray(n)
        flagCount = flg.count { it }
        revealedCount = revCount
        nonMineCount = nonMines
        firstClick = false
        placing = false
        gameOver = false
        timerRunning = false
        baseTimeMs = saved.timeMs.coerceIn(0L, 9_999_000L)
        timerAnchorMs = null
        gameId += 1L
        boardVersion = 0L
        undoStack.clear()
        settlement = null
        cheated = saved.cheated
        undoUsed = saved.undoUsed
        noGuessFallback = saved.noGuessFallback
        hintsUsed = saved.hintsUsed
        bv3 = if (saved.bv3 > 0) saved.bv3 else calculate3BV(board, rows, cols)
        usefulClicks = saved.usefulClicks
        explodedIndex = null
        hintCellIndex = null
        activeRun = saved.activeRun
        toastMessage = null
        lastWaveItems = emptyList()
        startReplay()
        // Sync baseline replayLastState to restored board so first move doesn't emit a full-board fake diff
        for (i in 0 until n) {
            replayLastState[i] = when {
                flagged[i] -> 2
                questioned[i] -> 3
                revealed[i] -> 1
                else -> 0
            }
        }
        return true
    }

    fun snapshot(): BoardSnapshot = BoardSnapshot(
        gameId = gameId,
        boardVersion = boardVersion,
        difficulty = difficulty,
        mode = mode,
        rows = rows,
        cols = cols,
        mines = mines,
        board = board.copyOf(),
        revealed = revealed.copyOf(),
        flagged = flagged.copyOf(),
        questioned = questioned.copyOf(),
        wrongFlags = wrongFlags.copyOf(),
        flagCount = flagCount,
        revealedCount = revealedCount,
        nonMineCount = nonMineCount,
        firstClick = firstClick,
        placing = placing,
        gameOver = gameOver,
        timerRunning = timerRunning,
        timeMs = currentTimeMs(),
        canUndo = canUndo(),
        undoCount = undoStack.size,
        cheated = cheated,
        undoUsed = undoUsed,
        noGuessFallback = noGuessFallback,
        hintsUsed = hintsUsed,
        bv3 = bv3,
        usefulClicks = usefulClicks,
        explodedIndex = explodedIndex,
        hintCellIndex = hintCellIndex,
        settlement = settlement,
        activeRun = activeRun,
        toastMessage = toastMessage,
        waveItems = lastWaveItems,
    )

    companion object {
        const val MAX_UNDO_STEPS = 50

        fun configFor(diff: Difficulty, settings: Settings, screenDims: Pair<Int, Int>): BoardConfig =
            when (diff) {
                Difficulty.EASY, Difficulty.MEDIUM, Difficulty.HARD ->
                    diff.presetConfig() ?: BoardConfig()
                Difficulty.CUSTOM -> BoardConfig.sanitize(
                    settings.customRows,
                    settings.customCols,
                    settings.customMines,
                )
                Difficulty.SCREEN -> {
                    val r = screenDims.first.coerceIn(5, 100)
                    val c = screenDims.second.coerceIn(5, 100)
                    val cells = r * c
                    val t = ((cells - 81f) / 399f).coerceIn(0f, 1f)
                    val ratio = 0.12f + 0.086f * t
                    BoardConfig.sanitize(r, c, (cells * ratio).roundToInt())
                }
                Difficulty.CAMP, Difficulty.DAILY -> BoardConfig()
            }

        inline fun forEachNeighbor(
            r: Int,
            c: Int,
            rows: Int,
            cols: Int,
            action: (Int, Int) -> Unit,
        ) {
            val rMin = (r - 1).coerceAtLeast(0)
            val rMax = (r + 1).coerceAtMost(rows - 1)
            val cMin = (c - 1).coerceAtLeast(0)
            val cMax = (c + 1).coerceAtMost(cols - 1)
            for (nr in rMin..rMax) {
                for (nc in cMin..cMax) {
                    if (nr != r || nc != c) {
                        action(nr, nc)
                    }
                }
            }
        }

        fun generateStandardBoard(
            rows: Int,
            cols: Int,
            mines: Int,
            safeRow: Int,
            safeCol: Int,
            seed: Long? = null,
        ): IntArray {
            val n = rows * cols
            val board = IntArray(n)
            val safeZone = BooleanArray(n)
            safeZone[safeRow * cols + safeCol] = true
            forEachNeighbor(safeRow, safeCol, rows, cols) { nr, nc ->
                safeZone[nr * cols + nc] = true
            }
            val candidates = ArrayList<Int>(n)
            for (i in 0 until n) {
                if (!safeZone[i]) candidates += i
            }
            val rng = if (seed != null) Random(seed) else Random.Default
            candidates.shuffle(rng)
            val count = mines.coerceIn(1, candidates.size.coerceAtLeast(1))
            for (i in 0 until count.coerceAtMost(candidates.size)) {
                board[candidates[i]] = -1
            }
            for (r in 0 until rows) {
                for (c in 0 until cols) {
                    val idx = r * cols + c
                    if (board[idx] == -1) continue
                    var adj = 0
                    forEachNeighbor(r, c, rows, cols) { nr, nc ->
                        if (board[nr * cols + nc] == -1) adj += 1
                    }
                    board[idx] = adj
                }
            }
            return board
        }

        fun calculate3BV(board: IntArray, rows: Int, cols: Int): Int {
            val n = rows * cols
            val visited = BooleanArray(n)
            var count = 0
            val queue = ArrayDeque<Int>()
            for (i in 0 until n) {
                if (board[i] == 0 && !visited[i]) {
                    count += 1
                    visited[i] = true
                    queue.add(i)
                    while (queue.isNotEmpty()) {
                        val cur = queue.removeFirst()
                        val cr = cur / cols
                        val cc = cur % cols
                        forEachNeighbor(cr, cc, rows, cols) { nr, nc ->
                            val ni = nr * cols + nc
                            if (!visited[ni] && board[ni] != -1) {
                                visited[ni] = true
                                if (board[ni] == 0) queue.add(ni)
                            }
                        }
                    }
                }
            }
            for (i in 0 until n) {
                if (board[i] > 0 && !visited[i]) {
                    count += 1
                }
            }
            return count
        }
    }
}
