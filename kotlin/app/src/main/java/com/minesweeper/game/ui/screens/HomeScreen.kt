package com.minesweeper.game.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.BarChart
import androidx.compose.material.icons.filled.EmojiEvents
import androidx.compose.material.icons.filled.Flag
import androidx.compose.material.icons.filled.Palette
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Today
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.Difficulty
import com.minesweeper.game.core.GameMode
import com.minesweeper.game.core.formatMs
import com.minesweeper.game.ui.navigation.Routes
import com.minesweeper.game.ui.state.AppUiState
import com.minesweeper.game.ui.theme.LocalAppPalette

@Composable
fun HomeScreen(
    uiState: AppUiState,
    onStartGame: (Difficulty, GameMode) -> Unit,
    onContinue: () -> Unit,
    onDaily: () -> Unit,
    onNavigate: (String) -> Unit,
) {
    val palette = LocalAppPalette.current
    var selectedMode by remember(uiState.settings.mode) { mutableStateOf(uiState.settings.mode) }
    val bestMap = if (selectedMode == GameMode.NO_GUESS) uiState.meta.bestNg else uiState.meta.best

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bg)
            .systemBarsPadding()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Spacer(modifier = Modifier.height(10.dp))
        Text(
            text = "扫雷",
            style = MaterialTheme.typography.displaySmall,
            fontWeight = FontWeight.ExtraBold,
        )

        if (uiState.hasSavedGame) {
            Button(
                onClick = onContinue,
                modifier = Modifier.fillMaxWidth().height(54.dp),
                shape = CircleShape,
            ) {
                Icon(Icons.Default.PlayArrow, contentDescription = null)
                Spacer(modifier = Modifier.padding(4.dp))
                Text("继续上次对局", fontWeight = FontWeight.Bold)
            }
        }

        // Segmented mode selector pill
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(CircleShape)
                .background(palette.s2)
                .padding(4.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            GameMode.entries.forEach { mode ->
                FilterChip(
                    selected = selectedMode == mode,
                    onClick = { selectedMode = mode },
                    label = { Text(mode.displayName, fontWeight = FontWeight.SemiBold) },
                    modifier = Modifier.weight(1f),
                    shape = CircleShape,
                )
            }
        }

        // Difficulty cards with best times
        val diffs = listOf(
            Triple(Difficulty.EASY, "简单", "9 × 9 · 10 雷"),
            Triple(Difficulty.MEDIUM, "中等", "16 × 16 · 40 雷"),
            Triple(Difficulty.HARD, "困难", "16 × 30 · 99 雷"),
            Triple(
                Difficulty.CUSTOM,
                "自定义",
                "${uiState.settings.customRows} × ${uiState.settings.customCols} · ${uiState.settings.customMines} 雷",
            ),
        )
        diffs.forEach { (diff, title, subtitle) ->
            val bestKey = when (diff) {
                Difficulty.EASY -> "easy"
                Difficulty.MEDIUM -> "medium"
                Difficulty.HARD -> "hard"
                Difficulty.CUSTOM, Difficulty.SCREEN, Difficulty.CAMP, Difficulty.DAILY -> null
            }
            val bestText = bestKey?.let { bestMap[it] }?.let { "最佳 ${formatMs(it)}" }

            Card(
                onClick = { onStartGame(diff, selectedMode) },
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(20.dp),
                colors = CardDefaults.cardColors(containerColor = palette.s2),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                        Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        if (bestText != null) {
                            Text(
                                text = bestText,
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.primary,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                        Icon(Icons.Default.PlayArrow, contentDescription = "开始")
                    }
                }
            }
        }

        FilledTonalButton(
            onClick = onDaily,
            modifier = Modifier.fillMaxWidth().height(48.dp),
            shape = CircleShape,
        ) {
            Icon(Icons.Default.Today, contentDescription = null)
            Spacer(modifier = Modifier.padding(4.dp))
            Text("每日挑战（无猜）", fontWeight = FontWeight.SemiBold)
        }

        // Quick navigation grid
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(
                onClick = { onNavigate(Routes.CAMPAIGN) },
                modifier = Modifier.weight(1f),
                shape = CircleShape,
            ) {
                Icon(Icons.Default.Flag, contentDescription = null)
                Spacer(modifier = Modifier.padding(3.dp))
                Text("战役")
            }
            OutlinedButton(
                onClick = { onNavigate(Routes.STATS) },
                modifier = Modifier.weight(1f),
                shape = CircleShape,
            ) {
                Icon(Icons.Default.BarChart, contentDescription = null)
                Spacer(modifier = Modifier.padding(3.dp))
                Text("统计")
            }
        }

        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(
                onClick = { onNavigate(Routes.ACHIEVEMENTS) },
                modifier = Modifier.weight(1f),
                shape = CircleShape,
            ) {
                Icon(Icons.Default.EmojiEvents, contentDescription = null)
                Spacer(modifier = Modifier.padding(3.dp))
                Text("成就")
            }
            OutlinedButton(
                onClick = { onNavigate(Routes.THEME) },
                modifier = Modifier.weight(1f),
                shape = CircleShape,
            ) {
                Icon(Icons.Default.Palette, contentDescription = null)
                Spacer(modifier = Modifier.padding(3.dp))
                Text("主题")
            }
        }

        OutlinedButton(
            onClick = { onNavigate(Routes.SETTINGS) },
            modifier = Modifier.fillMaxWidth(),
            shape = CircleShape,
        ) {
            Icon(Icons.Default.Settings, contentDescription = null)
            Spacer(modifier = Modifier.padding(3.dp))
            Text("设置与备份")
        }
    }
}
