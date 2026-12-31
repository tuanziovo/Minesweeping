package com.minesweeper.game.ui.screens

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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.Difficulty
import com.minesweeper.game.core.GameMode
import com.minesweeper.game.ui.navigation.Routes
import com.minesweeper.game.ui.state.AppUiState

@Composable
fun HomeScreen(
    uiState: AppUiState,
    onStartGame: (Difficulty, GameMode) -> Unit,
    onContinue: () -> Unit,
    onDaily: () -> Unit,
    onNavigate: (String) -> Unit,
) {
    var selectedMode by remember(uiState.settings.mode) { mutableStateOf(uiState.settings.mode) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .systemBarsPadding()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Spacer(modifier = Modifier.height(8.dp))
        Text(
            text = "扫雷",
            style = MaterialTheme.typography.headlineLarge,
            fontWeight = FontWeight.Bold,
        )
        Text(
            text = "纯 Kotlin + Jetpack Compose",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        if (uiState.hasSavedGame) {
            Button(
                onClick = onContinue,
                modifier = Modifier.fillMaxWidth().height(52.dp),
            ) {
                Icon(Icons.Default.PlayArrow, contentDescription = null)
                Spacer(modifier = Modifier.padding(4.dp))
                Text("继续上次对局")
            }
        }

        // Mode selector
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            GameMode.entries.forEach { mode ->
                FilterChip(
                    selected = selectedMode == mode,
                    onClick = { selectedMode = mode },
                    label = { Text(mode.displayName) },
                )
            }
        }

        // Difficulty cards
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
            Card(
                onClick = { onStartGame(diff, selectedMode) },
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column {
                        Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                        Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Icon(Icons.Default.PlayArrow, contentDescription = "开始")
                }
            }
        }

        FilledTonalButton(
            onClick = onDaily,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Icon(Icons.Default.Today, contentDescription = null)
            Spacer(modifier = Modifier.padding(4.dp))
            Text("每日挑战（无猜）")
        }

        // Secondary navigation grid
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(
                onClick = { onNavigate(Routes.CAMPAIGN) },
                modifier = Modifier.weight(1f),
            ) {
                Icon(Icons.Default.Flag, contentDescription = null)
                Spacer(modifier = Modifier.padding(3.dp))
                Text("战役")
            }
            OutlinedButton(
                onClick = { onNavigate(Routes.STATS) },
                modifier = Modifier.weight(1f),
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
            ) {
                Icon(Icons.Default.EmojiEvents, contentDescription = null)
                Spacer(modifier = Modifier.padding(3.dp))
                Text("成就")
            }
            OutlinedButton(
                onClick = { onNavigate(Routes.THEME) },
                modifier = Modifier.weight(1f),
            ) {
                Icon(Icons.Default.Palette, contentDescription = null)
                Spacer(modifier = Modifier.padding(3.dp))
                Text("主题")
            }
        }

        OutlinedButton(
            onClick = { onNavigate(Routes.SETTINGS) },
            modifier = Modifier.fillMaxWidth(),
        ) {
            Icon(Icons.Default.Settings, contentDescription = null)
            Spacer(modifier = Modifier.padding(3.dp))
            Text("设置与备份")
        }
    }
}
