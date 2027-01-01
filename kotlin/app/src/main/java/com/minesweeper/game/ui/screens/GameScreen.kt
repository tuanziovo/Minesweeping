package com.minesweeper.game.ui.screens

import com.minesweeper.game.core.ACHIEVEMENTS
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import com.minesweeper.game.core.ActionMode
import com.minesweeper.game.core.AppearanceMode
import com.minesweeper.game.ui.board.BoardAnimator
import com.minesweeper.game.ui.board.BoardCanvas
import com.minesweeper.game.ui.board.CellAnimKind
import com.minesweeper.game.ui.board.boardGestures
import com.minesweeper.game.ui.state.AppUiState
import com.minesweeper.game.ui.state.GameViewModel
import com.minesweeper.game.ui.theme.LocalAppPalette
import kotlin.math.abs
import android.app.Activity
import androidx.compose.ui.platform.LocalContext
import androidx.activity.compose.BackHandler
import androidx.compose.runtime.saveable.rememberSaveable

@Composable
fun GameScreen(
    uiState: AppUiState,
    viewModel: GameViewModel,
    onBack: () -> Unit,
    onOpenSettings: () -> Unit = {},
) {
    val snackbarHostState = remember { SnackbarHostState() }
    val palette = LocalAppPalette.current
    val systemDark = isSystemInDarkTheme()
    val isDark = when (uiState.theme.appearance) {
        AppearanceMode.AUTO -> systemDark
        AppearanceMode.LIGHT -> false
        AppearanceMode.DARK -> true
    }

    val boardAnimator = remember { BoardAnimator() }
    val replayAnimator = remember { BoardAnimator() }

    LaunchedEffect(uiState.statusMessage) {
        uiState.statusMessage?.let { msg ->
            viewModel.clearStatusMessage()
            snackbarHostState.showSnackbar(msg)
        }
    }

    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        viewModel.resumeTimer()
    }

    val replayActiveLatest by rememberUpdatedState(uiState.replay.active)
    val context = LocalContext.current
    DisposableEffect(Unit) {
        onDispose {
            val isConfigChange = (context as? Activity)?.isChangingConfigurations == true
            if (isConfigChange) return@onDispose
            if (replayActiveLatest) {
                viewModel.closeReplay()
            } else {
                viewModel.pauseTimer()
            }
        }
    }

    val replay = uiState.replay
    BackHandler(enabled = replay.active) {
        viewModel.closeReplay()
    }
    val board = uiState.board
    var modalDismissed by rememberSaveable(board.gameId, board.gameOver) { mutableStateOf(false) }
    var warningDismissed by rememberSaveable(board.gameId) { mutableStateOf(false) }
    var showRestartConfirm by rememberSaveable { mutableStateOf(false) }

    // Drive BoardAnimator reveal/flag/unflag/explode/hint animations from board diffs
    var prevRevealed by remember(board.gameId) { mutableStateOf(BooleanArray(0)) }
    var prevFlagged by remember(board.gameId) { mutableStateOf(BooleanArray(0)) }
    var prevExploded by remember(board.gameId) { mutableStateOf<Int?>(null) }
    var prevHint by remember(board.gameId) { mutableStateOf<Int?>(null) }

    LaunchedEffect(board.gameId, board.boardVersion, board.explodedIndex, board.hintCellIndex) {
        val nowMs = System.nanoTime() / 1_000_000L
        if (prevRevealed.size == board.revealed.size && prevRevealed.isNotEmpty()) {
            val newlyRevealed = ArrayList<Pair<Int, Int>>()
            for (i in board.revealed.indices) {
                if (board.revealed[i] && !prevRevealed[i]) {
                    newlyRevealed.add((i / board.cols) to (i % board.cols))
                }
            }
            if (newlyRevealed.size > 1) {
                val origin = newlyRevealed.first()
                boardAnimator.triggerWave(
                    coords = newlyRevealed,
                    cols = board.cols,
                    originRow = origin.first,
                    originCol = origin.second,
                    kind = CellAnimKind.REVEAL,
                    nowMs = nowMs,
                )
            } else if (newlyRevealed.size == 1) {
                val (r, c) = newlyRevealed[0]
                boardAnimator.trigger(r * board.cols + c, CellAnimKind.REVEAL, nowMs)
            }
        }
        if (prevFlagged.size == board.flagged.size && prevFlagged.isNotEmpty()) {
            for (i in board.flagged.indices) {
                if (board.flagged[i] && !prevFlagged[i]) {
                    boardAnimator.trigger(i, CellAnimKind.FLAG, nowMs)
                } else if (!board.flagged[i] && prevFlagged[i]) {
                    boardAnimator.trigger(i, CellAnimKind.UNFLAG, nowMs)
                }
            }
        }
        if (board.explodedIndex != null && board.explodedIndex != prevExploded) {
            boardAnimator.trigger(board.explodedIndex, CellAnimKind.EXPLODE, nowMs)
        }
        if (board.hintCellIndex != null && board.hintCellIndex != prevHint) {
            boardAnimator.trigger(board.hintCellIndex, CellAnimKind.HINT_FLASH, nowMs)
        }
        prevRevealed = board.revealed.copyOf()
        prevFlagged = board.flagged.copyOf()
        prevExploded = board.explodedIndex
        prevHint = board.hintCellIndex
    }

    var prevReplayRev by remember(replay.active) { mutableStateOf(BooleanArray(0)) }
    var prevReplayFlg by remember(replay.active) { mutableStateOf(BooleanArray(0)) }
    LaunchedEffect(replay.active, replay.stepIndex) {
        if (!replay.active) return@LaunchedEffect
        val nowMs = System.nanoTime() / 1_000_000L
        if (prevReplayRev.size == replay.revealed.size && replay.cols > 0) {
            for (i in replay.revealed.indices) {
                if (replay.revealed[i] && !prevReplayRev[i]) {
                    replayAnimator.trigger(i, CellAnimKind.REVEAL, nowMs)
                }
            }
        }
        if (prevReplayFlg.size == replay.flagged.size) {
            for (i in replay.flagged.indices) {
                if (replay.flagged[i] && !prevReplayFlg[i]) {
                    replayAnimator.trigger(i, CellAnimKind.FLAG, nowMs)
                }
            }
        }
        prevReplayRev = replay.revealed.copyOf()
        prevReplayFlg = replay.flagged.copyOf()
    }

    val liveTimeMs by viewModel.timeMs.collectAsStateWithLifecycle()
    val effectiveTimeMs = if (board.gameOver || !board.timerRunning) board.timeMs else liveTimeMs
    val flagCount = board.flagCount
    val secs = effectiveTimeMs / 1000L
    val cs = ((effectiveTimeMs % 1000L) / 10L).toInt()
    val isZoomed = abs(uiState.boardScale - 1f) > 0.05f || uiState.boardOffset.getDistance() > 4f

    Scaffold(
        modifier = Modifier.systemBarsPadding(),
        containerColor = palette.bg,
        snackbarHost = { SnackbarHost(snackbarHostState) },
        bottomBar = {
            if (replay.active) {
                ReplayDock(
                    stepIndex = replay.stepIndex,
                    stepCount = replay.stepCount,
                    playing = replay.playing,
                    speed = replay.speed,
                    actionLabel = replay.actionLabel,
                    onSeek = { viewModel.seekReplay(it) },
                    onStepBy = { viewModel.stepReplayBy(it) },
                    onTogglePlay = { viewModel.toggleReplayPlay() },
                    onSetSpeed = { viewModel.setReplaySpeed(it) },
                )
            }
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            GameTopBar(
                replayActive = replay.active,
                replayStepIndex = replay.stepIndex,
                replayStepCount = replay.stepCount,
                minesRemaining = board.minesRemaining,
                flagCount = flagCount,
                seconds = secs,
                centis = cs,
                canUndo = board.canUndo,
                canHint = !board.firstClick && !board.gameOver && !uiState.isComputingHint,
                isSwapMode = uiState.settings.actionMode == ActionMode.SWAP,
                isZoomed = isZoomed,
                onBack = onBack,
                onToggleMode = { viewModel.toggleActionMode() },
                onUndo = { viewModel.performUndo() },
                onHint = { viewModel.requestHint() },
                onResetView = { viewModel.resetBoardView() },
                onRestart = {
                    if (uiState.settings.confirmRestart && !board.firstClick && !board.gameOver) {
                        showRestartConfirm = true
                    } else {
                        viewModel.restartCurrentGame()
                    }
                },
                onOpenSettings = onOpenSettings,
            )

            AnimatedVisibility(
                visible = !replay.active && board.noGuessFallback && !warningDismissed,
                enter = expandVertically(),
                exit = shrinkVertically(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(palette.warnSoft)
                        .border(1.dp, palette.warn.copy(alpha = 0.35f))
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                        Icon(
                            Icons.Default.Warning,
                            contentDescription = null,
                            tint = palette.warn,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(
                            text = "无猜模式生成超时，已回退为传统随机布雷。",
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.SemiBold,
                            color = palette.warn,
                        )
                    }
                    IconButton(onClick = { warningDismissed = true }, modifier = Modifier.size(28.dp)) {
                        Icon(
                            Icons.Default.Close,
                            contentDescription = "关闭提示",
                            tint = palette.warn,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }

            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(8.dp),
                contentAlignment = Alignment.Center,
            ) {
                if (replay.active) {
                    BoardCanvas(
                        rows = replay.rows,
                        cols = replay.cols,
                        board = replay.board,
                        revealed = replay.revealed,
                        flagged = replay.flagged,
                        questioned = replay.questioned,
                        wrongFlags = replay.wrongFlags,
                        explodedIndex = replay.explodedIndex,
                        hintCellIndex = null,
                        numberPalette = uiState.theme.nums,
                        isDark = isDark,
                        scale = uiState.boardScale,
                        offset = uiState.boardOffset,
                        replayCursor = replay.cursor,
                        animator = replayAnimator,
                        reduceMotion = uiState.reduceMotionEffective,
                        modifier = Modifier.fillMaxSize(),
                        gesturesModifier = Modifier.boardGestures(
                            rows = replay.rows,
                            cols = replay.cols,
                            scale = uiState.boardScale,
                            offset = uiState.boardOffset,
                            longPressDelayMs = uiState.settings.longPressDelayMs,
                            onTransform = { s, o -> viewModel.updateBoardTransform(s, o) },
                            onTransformEnd = { viewModel.settleZoom() },
                            onTapCell = { _, _ -> },
                            onLongPressCell = { _, _ -> },
                        ),
                    )
                } else {
                    BoardCanvas(
                        rows = board.rows,
                        cols = board.cols,
                        board = board.board,
                        revealed = board.revealed,
                        flagged = board.flagged,
                        questioned = board.questioned,
                        wrongFlags = board.wrongFlags,
                        explodedIndex = board.explodedIndex,
                        hintCellIndex = board.hintCellIndex,
                        numberPalette = uiState.theme.nums,
                        isDark = isDark,
                        scale = uiState.boardScale,
                        offset = uiState.boardOffset,
                        animator = boardAnimator,
                        reduceMotion = uiState.reduceMotionEffective,
                        modifier = Modifier.fillMaxSize(),
                        gesturesModifier = Modifier.boardGestures(
                            rows = board.rows,
                            cols = board.cols,
                            scale = uiState.boardScale,
                            offset = uiState.boardOffset,
                            longPressDelayMs = uiState.settings.longPressDelayMs,
                            onTransform = { s, o -> viewModel.updateBoardTransform(s, o) },
                            onTransformEnd = { viewModel.settleZoom() },
                            onTapCell = { r, c -> viewModel.onCellTap(r, c) },
                                onLongPressCell = { r, c -> viewModel.onCellLongPress(r, c) },
                                onPressStart = { r, c ->
                                    val idx = r * board.cols + c
                                    boardAnimator.setPressing(idx)
                                    if (idx in board.revealed.indices && board.revealed[idx] && board.board[idx] in 1..8) {
                                        val nbs = ArrayList<Int>()
                                        var flaggedAround = 0
                                        for (dr in -1..1) {
                                            for (dc in -1..1) {
                                                if (dr == 0 && dc == 0) continue
                                                val nr = r + dr
                                                val nc = c + dc
                                                if (nr in 0 until board.rows && nc in 0 until board.cols) {
                                                    val ni = nr * board.cols + nc
                                                    if (board.flagged[ni]) flaggedAround++
                                                    else if (!board.revealed[ni]) nbs.add(ni)
                                                }
                                            }
                                        }
                                        boardAnimator.setChordHints(nbs, matched = flaggedAround == board.board[idx])
                                    }
                                },
                                onPressEnd = {
                                    boardAnimator.setPressing(null)
                                    boardAnimator.clearChordHints()
                                },
                            ),
                    )
                }

                if (uiState.isGeneratingBoard || uiState.isComputingHint) {
                    Surface(tonalElevation = 6.dp, shape = MaterialTheme.shapes.medium) {
                        Row(
                            modifier = Modifier.padding(horizontal = 20.dp, vertical = 14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.5.dp)
                            Spacer(modifier = Modifier.width(12.dp))
                            Text(if (uiState.isGeneratingBoard) "正在生成无猜棋盘..." else "正在推导提示...")
                        }
                    }
                }
            }
        }
    }

    val settlement = board.settlement
    if (!replay.active && board.gameOver && settlement != null && !modalDismissed) {
        val latestHasReplay = uiState.lastReplayData != null || uiState.meta.hist.any { it.rp != null }
        val unlockedNames = settlement.unlockedAchievements.mapNotNull { ACHIEVEMENTS.getOrNull(it)?.name }
        ResultModal(
            win = settlement.win,
            newRecord = settlement.newRecord,
            recorded = settlement.recorded,
            difficultyLabel = "${board.difficulty.displayName} · ${board.mode.displayName}",
            timeMs = board.timeMs,
            bv3 = board.bv3,
            bv3PerSec = board.bv3PerSec,
            ioe = board.ioe,
            canUndo = board.canUndo,
            hasReplay = latestHasReplay,
            reduceMotion = uiState.reduceMotionEffective,
            unlockedAchievementNames = unlockedNames,
            onDismiss = { modalDismissed = true },
            onUndo = {
                modalDismissed = true
                viewModel.performUndo()
            },
            onWatchReplay = {
                modalDismissed = true
                viewModel.openLatestReplay()
            },
            onRestart = { viewModel.restartCurrentGame() },
            onHome = onBack,
        )
    }

    if (showRestartConfirm) {
        AlertDialog(
            onDismissRequest = { showRestartConfirm = false },
            title = { Text("确认重新开始？") },
            text = { Text("当前对局进度将会丢失。") },
            confirmButton = {
                TextButton(onClick = {
                    showRestartConfirm = false
                    viewModel.restartCurrentGame()
                }) { Text("重开") }
            },
            dismissButton = {
                TextButton(onClick = { showRestartConfirm = false }) { Text("取消") }
            },
        )
    }
}
