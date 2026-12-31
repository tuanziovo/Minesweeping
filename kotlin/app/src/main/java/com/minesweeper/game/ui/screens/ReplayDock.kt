package com.minesweeper.game.ui.screens

import com.minesweeper.game.ui.theme.LocalUiStyle
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.minesweeper.game.ui.theme.LocalAppPalette

private val REPLAY_SPEEDS = listOf(0.5f, 1.0f, 2.0f, 4.0f)

/**
 * Compact Web-aligned `.rp-dock`:
 * `[Prev] [Play/Pause flex:1] [Next] [Speed Cycle]` so narrow phones never overflow.
 */
@Composable
fun ReplayDock(
    stepIndex: Int,
    stepCount: Int,
    playing: Boolean,
    speed: Float,
    actionLabel: String,
    onSeek: (Int) -> Unit,
    onStepBy: (Int) -> Unit,
    onTogglePlay: () -> Unit,
    onSetSpeed: (Float) -> Unit,
) {
    val palette = LocalAppPalette.current
    val style = LocalUiStyle.current
    val nextSpeed = REPLAY_SPEEDS.let { list ->
        val idx = list.indexOfFirst { it == speed }
        list[(idx + 1) % list.size]
    }
    val speedLabel = if (speed % 1f == 0f) "${speed.toInt()}x" else "${speed}x"

    Surface(color = palette.s1, tonalElevation = style.cardTonalElevation, shape = style.cardShape) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (actionLabel.isNotEmpty()) {
                Text(
                    text = actionLabel,
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            if (stepCount > 1) {
                Slider(
                    value = stepIndex.toFloat(),
                    onValueChange = { onSeek(it.toInt()) },
                    valueRange = 0f..(stepCount - 1).toFloat(),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                FilledTonalIconButton(
                    onClick = { onStepBy(-1) },
                    enabled = stepIndex > 0,
                ) {
                    Icon(Icons.Default.SkipPrevious, contentDescription = "上一步")
                }
                Button(
                    onClick = onTogglePlay,
                    modifier = Modifier.weight(1f).height(44.dp),
                    shape = CircleShape,
                ) {
                    Icon(
                        if (playing) Icons.Default.Pause else Icons.Default.PlayArrow,
                        contentDescription = null,
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(if (playing) "暂停" else "播放", fontWeight = FontWeight.Bold)
                }
                FilledTonalIconButton(
                    onClick = { onStepBy(1) },
                    enabled = stepIndex < stepCount - 1,
                ) {
                    Icon(Icons.Default.SkipNext, contentDescription = "下一步")
                }
                FilledTonalButton(
                    onClick = { onSetSpeed(nextSpeed) },
                    shape = CircleShape,
                ) {
                    Text(
                        text = speedLabel,
                        style = MaterialTheme.typography.labelLarge.copy(fontFeatureSettings = "tnum"),
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
        }
    }
}
