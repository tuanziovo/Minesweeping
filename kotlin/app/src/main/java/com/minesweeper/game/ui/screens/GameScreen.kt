package com.minesweeper.game.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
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
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.CenterFocusStrong
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.EmojiEvents
import androidx.compose.material.icons.filled.Flag
import androidx.compose.material.icons.filled.Lightbulb
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AlertDialog
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material.icons.filled.TouchApp
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import com.minesweeper.game.core.ActionMode
import com.minesweeper.game.core.AppearanceMode
import com.minesweeper.game.core.formatMs
import com.minesweeper.game.ui.board.BoardAnimator
import com.minesweeper.game.ui.board.BoardCanvas
import com.minesweeper.game.ui.board.CellAnimKind
import com.minesweeper.game.ui.board.boardGestures
import com.minesweeper.game.ui.state.AppUiState
import com.minesweeper.game.ui.state.GameViewModel
import com.minesweeper.game.ui.theme.LocalAppPalette
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class)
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
    val board = uiState.board
    var modalDismissed by remember(board.gameId, board.gameOver) { mutableStateOf(false) }
    var warningDismissed by remember(board.gameId) { mutableStateOf(false) }
    var showRestartConfirm by remember { mutableStateOf(false) }

    // Track diffs to drive BoardAnimator wave/reveal/flag/unflag/explode animations
    var prevRevealed by remember(board.gameId) { mutableStateOf(BooleanArray(0)) }
    var prevFlagged by remember(board.gameId) { mutableStateOf(BooleanArray(0)) }
    var prevExploded by remember(board.gameId) { mutableStateOf<Int?>(null) }

    LaunchedEffect(board.gameId, board.revealed, board.flagged, board.explodedIndex, board.hintCellIndex) {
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
        board.hintCellIndex?.let { hIdx ->
            boardAnimator.trigger(hIdx, CellAnimKind.HINT_FLASH, nowMs)
        }
        prevRevealed = board.revealed.copyOf()
        prevFlagged = board.flagged.copyOf()
        prevExploded = board.explodedIndex
    }

    // Track replay diffs for subtle step reveal animations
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

    val flagCount = remember(board.flagged) { board.flagged.count { it } }

    Scaffold(
        modifier = Modifier.systemBarsPadding(),
        containerColor = palette.bg,
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = palette.s1),
                title = {
                    if (replay.active) {
                        Text("回放 · ${replay.stepIndex + 1}/${replay.stepCount}", fontWeight = FontWeight.SemiBold)
                    } else {
                        Text("${board.difficulty.displayName} · ${board.mode.displayName}", fontWeight = FontWeight.SemiBold)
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
                        IconButton(onClick = {
                            if (uiState.settings.confirmRestart && !board.firstClick && !board.gameOver) {
                                showRestartConfirm = true
                            } else {
                                viewModel.restartCurrentGame()
                            }
                        }) {
                            Icon(Icons.Default.Refresh, contentDescription = "重开")
                        }
                        IconButton(onClick = onOpenSettings) {
                            Icon(Icons.Default.Settings, contentDescription = "快捷设置")
                        }
                    }
                },
            )
        },
        bottomBar = {
            if (replay.active) {
                Surface(color = palette.s1, tonalElevation = 2.dp) {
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
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                IconButton(
                                    onClick = { viewModel.stepReplayBy(-1) },
                                    enabled = replay.stepIndex > 0,
                                ) {
                                    Icon(Icons.Default.SkipPrevious, contentDescription = "上一步")
                                }
                                FilledIconButton(onClick = { viewModel.toggleReplayPlay() }) {
                                    Icon(
                                        if (replay.playing) Icons.Default.Pause else Icons.Default.PlayArrow,
                                        contentDescription = "播放/暂停",
                                    )
                                }
                                IconButton(
                                    onClick = { viewModel.stepReplayBy(1) },
                                    enabled = replay.stepIndex < replay.stepCount - 1,
                                ) {
                                    Icon(Icons.Default.SkipNext, contentDescription = "下一步")
                                }
                            }
                            Text(replay.actionLabel, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                            Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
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
                val isSwap = uiState.settings.actionMode == ActionMode.SWAP
                Surface(color = palette.s1, tonalElevation = 2.dp) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceEvenly,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        FilledTonalIconButton(
                            onClick = { viewModel.toggleActionMode() },
                            colors = if (isSwap) {
                                IconButtonDefaults.filledTonalIconButtonColors(
                                    containerColor = MaterialTheme.colorScheme.primaryContainer,
                                    contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                                )
                            } else {
                                IconButtonDefaults.filledTonalIconButtonColors()
                            },
                        ) {
                            Icon(
                                if (isSwap) Icons.Default.Flag else Icons.Default.TouchApp,
                                contentDescription = if (isSwap) "当前插旗模式" else "当前翻开模式",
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
            // Persistent #warning-bar when no-guess generation falls back to random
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

            // Rounded capsule #top-bar stats row
            if (!replay.active) {
                val secs = board.timeMs / 1000L
                val cs = ((board.timeMs % 1000L) / 10L).toInt()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    HudCapsule(
                        label = "雷",
                        valueText = board.minesRemaining.toString(),
                        accent = palette.boom,
                        modifier = Modifier.weight(1f),
                    )
                    HudTimerCapsule(
                        seconds = secs,
                        centis = cs,
                        modifier = Modifier.weight(1.35f),
                    )
                    HudCapsule(
                        label = "旗",
                        valueText = flagCount.toString(),
                        accent = palette.flag,
                        modifier = Modifier.weight(1f),
                    )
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
                        modifier = Modifier
                            .fillMaxSize()
                            .boardGestures(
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
                        modifier = Modifier
                            .fillMaxSize()
                            .boardGestures(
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
                                    // Chord preview highlight when pressing a revealed number cell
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
        val latestHasReplay = uiState.meta.hist.firstOrNull()?.rp != null
        SettlementModal(
            win = settlement.win,
            newRecord = settlement.newRecord,
            recorded = settlement.recorded,
            timeMs = board.timeMs,
            bv3 = board.bv3,
            bv3PerSec = board.bv3PerSec,
            ioe = board.ioe,
            hasReplay = latestHasReplay,
            reduceMotion = uiState.reduceMotionEffective,
            onDismiss = { modalDismissed = true },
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

@Composable
private fun HudCapsule(
    label: String,
    valueText: String,
    accent: Color,
    modifier: Modifier = Modifier,
) {
    val palette = LocalAppPalette.current
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(12.dp))
            .background(palette.s2)
            .padding(horizontal = 10.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = valueText,
            style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
            fontWeight = FontWeight.ExtraBold,
            color = accent,
        )
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun HudTimerCapsule(
    seconds: Long,
    centis: Int,
    modifier: Modifier = Modifier,
) {
    val palette = LocalAppPalette.current
    val csText = if (seconds > 0 || centis > 0) String.format(Locale.ROOT, ".%02d", centis) else ""
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(12.dp))
            .background(palette.s2)
            .padding(horizontal = 10.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = buildAnnotatedString {
                withStyle(SpanStyle(fontWeight = FontWeight.ExtraBold, fontSize = 18.sp)) {
                    append(seconds.toString())
                }
                if (csText.isNotEmpty()) {
                    withStyle(
                        SpanStyle(
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        ),
                    ) {
                        append(csText)
                    }
                }
            },
            style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
        )
        Text(
            text = "用时",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun SettlementModal(
    win: Boolean,
    newRecord: Boolean,
    recorded: Boolean,
    timeMs: Long,
    bv3: Int,
    bv3PerSec: Double,
    ioe: Double,
    hasReplay: Boolean,
    reduceMotion: Boolean,
    onDismiss: () -> Unit,
    onWatchReplay: () -> Unit,
    onRestart: () -> Unit,
    onHome: () -> Unit,
) {
    val palette = LocalAppPalette.current
    val scaleAnim = remember { Animatable(if (reduceMotion) 1f else 0.92f) }
    val alphaAnim = remember { Animatable(if (reduceMotion) 1f else 0f) }
    val iconScale = remember { Animatable(if (reduceMotion) 1f else 0.55f) }

    LaunchedEffect(Unit) {
        if (!reduceMotion) {
            scaleAnim.animateTo(1f, tween(240, easing = FastOutSlowInEasing))
            alphaAnim.animateTo(1f, tween(200))
            iconScale.animateTo(1f, tween(340, easing = FastOutSlowInEasing))
        }
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth(0.9f)
                .graphicsLayer {
                    scaleX = scaleAnim.value
                    scaleY = scaleAnim.value
                    alpha = alphaAnim.value
                },
            shape = RoundedCornerShape(28.dp),
            color = palette.s1,
            tonalElevation = 8.dp,
        ) {
            Column(
                modifier = Modifier.padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(68.dp)
                        .graphicsLayer {
                            scaleX = iconScale.value
                            scaleY = iconScale.value
                        }
                        .clip(RoundedCornerShape(22.dp))
                        .background(if (win) MaterialTheme.colorScheme.primaryContainer else palette.mineBg),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = if (win) Icons.Default.EmojiEvents else Icons.Default.Warning,
                        contentDescription = null,
                        tint = if (win) MaterialTheme.colorScheme.onPrimaryContainer else palette.mineFg,
                        modifier = Modifier.size(36.dp),
                    )
                }

                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        text = if (win) "挑战成功！" else "踩雷了",
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight = FontWeight.ExtraBold,
                    )
                    if (newRecord) {
                        Text(
                            text = "新纪录！",
                            style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.primary,
                            fontWeight = FontWeight.Bold,
                        )
                    } else if (!recorded) {
                        Text(
                            text = "本局使用了撤销或提示，不计入正式成绩",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }

                // 2x2 stat cards
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ModalStatCard("用时", formatMs(timeMs), Modifier.weight(1f))
                    ModalStatCard("3BV", bv3.toString(), Modifier.weight(1f))
                }
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ModalStatCard("3BV/s", String.format(Locale.ROOT, "%.2f", bv3PerSec), Modifier.weight(1f))
                    ModalStatCard("IOE", String.format(Locale.ROOT, "%.2f", ioe), Modifier.weight(1f))
                }

                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        onClick = onRestart,
                        modifier = Modifier.fillMaxWidth().height(48.dp),
                        shape = CircleShape,
                    ) {
                        Text("再来一局", fontWeight = FontWeight.Bold)
                    }
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(
                            onClick = onDismiss,
                            modifier = Modifier.weight(1f),
                            shape = CircleShape,
                        ) {
                            Text("查看棋盘")
                        }
                        if (hasReplay) {
                            FilledTonalButton(
                                onClick = onWatchReplay,
                                modifier = Modifier.weight(1f),
                                shape = CircleShape,
                            ) {
                                Text("查看回放")
                            }
                        } else {
                            TextButton(
                                onClick = onHome,
                                modifier = Modifier.weight(1f),
                            ) {
                                Text("返回主页")
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ModalStatCard(label: String, value: String, modifier: Modifier = Modifier) {
    val palette = LocalAppPalette.current
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(16.dp))
            .background(palette.s2)
            .padding(vertical = 10.dp, horizontal = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(modifier = Modifier.height(2.dp))
        Text(
            text = value,
            style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
            fontWeight = FontWeight.ExtraBold,
        )
    }

}
