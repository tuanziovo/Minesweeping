package io.github.logicmine.sweep.ui.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.Undo
import androidx.compose.material.icons.outlined.CenterFocusStrong
import androidx.compose.material.icons.outlined.Flag
import androidx.compose.material.icons.outlined.Lightbulb
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.TouchApp
import androidx.compose.material3.BottomAppBar
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import io.github.logicmine.sweep.NativeBridge
import io.github.logicmine.sweep.platform.AndroidPlatformBridge
import org.json.JSONObject

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun GameScreen(
    initialSnapshotJson: String,
    onBack: () -> Unit,
) {
    var snapJson by remember { mutableStateOf(initialSnapshotJson) }
    var flagMode by remember { mutableStateOf(false) }
    var scale by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }

    val snap = remember(snapJson) { runCatching { JSONObject(snapJson) }.getOrElse { JSONObject() } }
    val rows = snap.optInt("rows", 9).coerceAtLeast(1)
    val cols = snap.optInt("cols", 9).coerceAtLeast(1)
    val mines = snap.optInt("mines", 10)
    val flagCount = snap.optInt("flagCount", 0)
    val timeSec = snap.optLong("timeMs", 0L) / 1000L
    val gameOver = snap.optBoolean("gameOver", false)
    val win = snap.optBoolean("win", false)
    val fog = snap.optBoolean("fog", false)
    val cellsArr = snap.optJSONArray("cells")

    val surfaceUnrevealed = MaterialTheme.colorScheme.surfaceContainerHighest
    val surfaceRevealed = MaterialTheme.colorScheme.surfaceContainerLow
    val flagColor = MaterialTheme.colorScheme.error
    val mineColor = MaterialTheme.colorScheme.errorContainer

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                        Text("雷 ${mines - flagCount}")
                        Text("${timeSec}s")
                    }
                },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = "返回")
                    }
                },
                actions = {
                    IconButton(onClick = { snapJson = NativeBridge.newGame(rows, cols, mines, "traditional") }) {
                        Icon(Icons.Outlined.Refresh, contentDescription = "重开")
                    }
                },
            )
        },
        bottomBar = {
            BottomAppBar {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    FilledTonalIconButton(onClick = { flagMode = !flagMode }) {
                        Icon(
                            if (flagMode) Icons.Outlined.Flag else Icons.Outlined.TouchApp,
                            contentDescription = if (flagMode) "插旗模式" else "翻开模式",
                        )
                    }
                    IconButton(onClick = { snapJson = NativeBridge.undo() }) {
                        Icon(Icons.AutoMirrored.Outlined.Undo, contentDescription = "撤销")
                    }
                    IconButton(onClick = { snapJson = NativeBridge.requestHint() }) {
                        Icon(Icons.Outlined.Lightbulb, contentDescription = "提示")
                    }
                    IconButton(onClick = { scale = 1f; offset = Offset.Zero }) {
                        Icon(Icons.Outlined.CenterFocusStrong, contentDescription = "复位视图")
                    }
                }
            }
        },
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .pointerInput(Unit) {
                    detectTransformGestures { _, pan, zoom, _ ->
                        scale = (scale * zoom).coerceIn(0.6f, 3.5f)
                        offset += pan
                    }
                }
                .pointerInput(rows, cols, flagMode, scale, offset) {
                    detectTapGestures(
                        onTap = { pos ->
                            val cellSize = minOf(size.width / cols.toFloat(), size.height / rows.toFloat()) * scale
                            val bw = cellSize * cols
                            val bh = cellSize * rows
                            val ox = (size.width - bw) / 2f + offset.x
                            val oy = (size.height - bh) / 2f + offset.y
                            val c = ((pos.x - ox) / cellSize).toInt()
                            val r = ((pos.y - oy) / cellSize).toInt()
                            if (r in 0 until rows && c in 0 until cols) {
                                AndroidPlatformBridge.vibrate(12L)
                                snapJson = NativeBridge.cellAction(r, c, if (flagMode) 1 else 0)
                            }
                        },
                        onLongPress = { pos ->
                            val cellSize = minOf(size.width / cols.toFloat(), size.height / rows.toFloat()) * scale
                            val bw = cellSize * cols
                            val bh = cellSize * rows
                            val ox = (size.width - bw) / 2f + offset.x
                            val oy = (size.height - bh) / 2f + offset.y
                            val c = ((pos.x - ox) / cellSize).toInt()
                            val r = ((pos.y - oy) / cellSize).toInt()
                            if (r in 0 until rows && c in 0 until cols) {
                                AndroidPlatformBridge.vibrate(24L)
                                snapJson = NativeBridge.cellAction(r, c, 1)
                            }
                        },
                    )
                },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val cellSize = minOf(size.width / cols.toFloat(), size.height / rows.toFloat()) * scale
                val bw = cellSize * cols
                val bh = cellSize * rows
                val ox = (size.width - bw) / 2f + offset.x
                val oy = (size.height - bh) / 2f + offset.y
                val gap = (cellSize * 0.06f).coerceIn(1f, 3f)

                for (r in 0 until rows) {
                    for (c in 0 until cols) {
                        val code = cellsArr?.optInt(r * cols + c, 0) ?: 0
                        val color = when (code) {
                            1 -> flagColor
                            3 -> mineColor
                            in 4..12 -> surfaceRevealed
                            else -> surfaceUnrevealed
                        }
                        drawRoundRect(
                            color = color,
                            topLeft = Offset(ox + c * cellSize + gap, oy + r * cellSize + gap),
                            size = Size(cellSize - gap * 2, cellSize - gap * 2),
                            cornerRadius = CornerRadius(4f, 4f),
                        )
                    }
                }
                if (fog) {
                    drawRect(
                        brush = Brush.radialGradient(
                            colors = listOf(Color.Transparent, Color.Black.copy(alpha = 0.72f)),
                            center = center,
                            radius = size.minDimension * 0.45f,
                        ),
                        size = size,
                    )
                }
            }
        }
    }

    if (gameOver) {
        ModalBottomSheet(onDismissRequest = onBack) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 24.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = if (win) "胜利！" else "踩雷了",
                    style = MaterialTheme.typography.headlineSmall,
                )
                Text("用时 ${timeSec}s · ${rows}×${cols} · $mines 雷")
            }
        }
    }
}
