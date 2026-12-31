package com.minesweeper.game.ui.screens

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.CenterFocusStrong
import androidx.compose.material.icons.filled.Flag
import androidx.compose.material.icons.filled.Lightbulb
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.TouchApp
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.util.Locale
import com.minesweeper.game.core.ActionMode
import com.minesweeper.game.core.AppearanceMode
import com.minesweeper.game.core.formatMs
import com.minesweeper.game.core.formatSeconds
import com.minesweeper.game.ui.board.BoardCanvas
import com.minesweeper.game.ui.board.boardGestures
import com.minesweeper.game.ui.state.AppUiState
import com.minesweeper.game.ui.state.GameViewModel

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun GameScreen(
    uiState: AppUiState,
    viewModel: GameViewModel,
    onBack: () -> Unit,
) {
    val snackbarHostState = remember { SnackbarHostState() }
    val systemDark = isSystemInDarkTheme()
    val isDark = when (uiState.theme.appearance) {
        AppearanceMode.AUTO -> systemDark
        AppearanceMode.LIGHT -> false
        AppearanceMode.DARK -> true
    }

    LaunchedEffect(uiState.statusMessage) {
        uiState.statusMessage?.let { msg ->
            snackbarHostState.showSnackbar(msg)
            viewModel.clearStatusMessage()
        }
    }

    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        viewModel.resumeTimer()
    }

    val replayActiveLatest by rememberUpdatedState(uiState.replay.active)
    DisposableEffect(Unit) {
        onDispose {
            if (replayActiveLatest) {
                viewModel.closeReplay()
            } else {
                viewModel.pauseTimer()
            }
        }
    }

    val replay = uiState.replay
    var modalDismissed by remember(board.gameId, board.gameOver) { mutableStateOf(false) }
    val board = uiState.board

    Scaffold(
        modifier = Modifier.systemBarsPadding(),
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            TopAppBar(
                title = {
                    if (replay.active) {
                        Text("回放 · ${replay.stepIndex + 1}/${replay.stepCount}")
                    } else {
                        Text("${board.difficulty.displayName} · ${board.mode.displayName}")
                    }
                },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "返回")
                    }
                },
                actions = {
                    IconButton(onClick = { viewModel.resetBoardView() }) {
                        Icon(Icons.Default.CenterFocusStrong, contentDescription = "重置视图")
                    }
                    if (!replay.active) {
                        IconButton(onClick = { viewModel.restartCurrentGame() }) {
                            Icon(Icons.Default.Refresh, contentDescription = "重开")
                        }
                    }
                },
            )
        },
        bottomBar = {
            if (replay.active) {
                Surface(tonalElevation = 2.dp) {
                    Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp)) {
                        if (replay.stepCount > 1) {
                            Slider(
                                value = replay.stepIndex.toFloat(),
                                onValueChange = { viewModel.seekReplay(it.toInt()) },
                                valueRange = 0f..(replay.stepCount - 1).toFloat(),
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            IconButton(onClick = { viewModel.toggleReplayPlay() }) {
                                Icon(
                                    if (replay.playing) Icons.Default.Pause else Icons.Default.PlayArrow,
                                    contentDescription = "播放/暂停",
                                )
                            }
                            Text(replay.actionLabel, style = MaterialTheme.typography.bodyMedium)
                            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                listOf(0.5f, 1.0f, 2.0f, 4.0f).forEach { spd ->
                                    TextButton(onClick = { viewModel.setReplaySpeed(spd) }) {
                                        Text(
                                            text = "${spd}x",
                                            fontWeight = if (replay.speed == spd) FontWeight.Bold else FontWeight.Normal,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                Surface(tonalElevation = 2.dp) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceEvenly,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        FilledTonalIconButton(onClick = { viewModel.toggleActionMode() }) {
                            Icon(
                                if (uiState.settings.actionMode == ActionMode.SWAP) Icons.Default.Flag else Icons.Default.TouchApp,
                                contentDescription = "切换翻开/插旗",
                            )
                        }
                        FilledTonalIconButton(
                            onClick = { viewModel.performUndo() },
                            enabled = board.canUndo,
                        ) {
                            Icon(Icons.AutoMirrored.Filled.Undo, contentDescription = "撤销")
                        }
                        FilledTonalIconButton(
                            onClick = { viewModel.requestHint() },
                            enabled = !board.firstClick && !board.gameOver && !uiState.isComputingHint,
                        ) {
                            Icon(Icons.Default.Lightbulb, contentDescription = "提示")
                        }
                    }
                }
            }
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            if (!replay.active) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 20.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "剩余雷数: ${board.minesRemaining}",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = formatSeconds(board.timeMs / 1000L),
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }

            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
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
                        modifier = Modifier.boardGestures(
                            rows = replay.rows,
                            cols = replay.cols,
                            scale = uiState.boardScale,
                            offset = uiState.boardOffset,
                            longPressDelayMs = uiState.settings.longPressDelayMs,
                            onTransform = { s, o -> viewModel.updateBoardTransform(s, o) },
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
                        modifier = Modifier.boardGestures(
                            rows = board.rows,
                            cols = board.cols,
                            scale = uiState.boardScale,
                            offset = uiState.boardOffset,
                            longPressDelayMs = uiState.settings.longPressDelayMs,
                            onTransform = { s, o -> viewModel.updateBoardTransform(s, o) },
                            onTapCell = { r, c -> viewModel.onCellTap(r, c) },
                            onLongPressCell = { r, c -> viewModel.onCellLongPress(r, c) },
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
        AlertDialog(
            onDismissRequest = { modalDismissed = true },
            title = { Text(if (settlement.win) "挑战成功！" else "踩雷了") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("用时：${formatMs(board.timeMs)}")
                    Text("3BV：${board.bv3}  ·  3BV/s：${String.format(Locale.ROOT, "%.2f", board.bv3PerSec)}")
                    Text("IOE：${String.format(Locale.ROOT, "%.2f", board.ioe)}")
                    if (settlement.newRecord) Text("新纪录！", color = MaterialTheme.colorScheme.primary, fontWeight = FontWeight.Bold)
                    if (!settlement.recorded) Text("本局使用了撤销或提示，不计入正式成绩", color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            },
            confirmButton = {
                TextButton(onClick = { viewModel.restartCurrentGame() }) {
                    Text("再来一局")
                }
            },
            dismissButton = {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TextButton(onClick = { modalDismissed = true }) {
                        Text("查看棋盘")
                    }
                    TextButton(onClick = onBack) {
                        Text("返回主页")
                    }
                }
            },
        )
    }
}
