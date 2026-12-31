package com.minesweeper.game.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.BarChart
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.EmojiEvents
import androidx.compose.material.icons.filled.Flag
import androidx.compose.material.icons.filled.GridOn
import androidx.compose.material.icons.filled.Palette
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Psychology
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Today
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.Difficulty
import com.minesweeper.game.core.GameMode
import com.minesweeper.game.core.formatMs
import com.minesweeper.game.ui.navigation.Routes
import com.minesweeper.game.ui.state.AppUiState
import com.minesweeper.game.ui.theme.LocalAppPalette

private data class HomeModeItem(
    val icon: ImageVector,
    val title: String,
    val subtitle: String,
    val onClick: () -> Unit,
)

@Composable
fun HomeScreen(
    uiState: AppUiState,
    onStartGame: (Difficulty, GameMode) -> Unit,
    onContinue: () -> Unit,
    onDaily: () -> Unit,
    onNavigate: (String) -> Unit,
) {
    val palette = LocalAppPalette.current
    val initialDiff = when (uiState.settings.difficulty) {
        Difficulty.EASY, Difficulty.MEDIUM, Difficulty.HARD -> uiState.settings.difficulty
        else -> Difficulty.MEDIUM
    }
    var selectedDiff by remember(uiState.settings.difficulty) { mutableStateOf(initialDiff) }

    val (diffHint, bestKey) = when (selectedDiff) {
        Difficulty.EASY -> "9 × 9 · 10 雷" to "easy"
        Difficulty.MEDIUM -> "16 × 16 · 40 雷" to "medium"
        Difficulty.HARD -> "16 × 30 · 99 雷" to "hard"
        else -> "${uiState.settings.customRows} × ${uiState.settings.customCols} · ${uiState.settings.customMines} 雷" to null
    }
    val bestTrad = bestKey?.let { uiState.meta.best[it] }?.let { formatMs(it) }
    val bestNg = bestKey?.let { uiState.meta.bestNg[it] }?.let { formatMs(it) }

    val modes = listOf(
        HomeModeItem(
            icon = Icons.Default.GridOn,
            title = "传统模式",
            subtitle = bestTrad?.let { "最佳 $it" } ?: "经典随机布雷",
            onClick = { onStartGame(selectedDiff, GameMode.TRADITIONAL) },
        ),
        HomeModeItem(
            icon = Icons.Default.Psychology,
            title = "无猜模式",
            subtitle = bestNg?.let { "最佳 $it" } ?: "纯逻辑可解",
            onClick = { onStartGame(selectedDiff, GameMode.NO_GUESS) },
        ),
        HomeModeItem(
            icon = Icons.Default.Today,
            title = "每日挑战",
            subtitle = "每日固定无猜局",
            onClick = onDaily,
        ),
        HomeModeItem(
            icon = Icons.Default.Flag,
            title = "战役模式",
            subtitle = "已通关 ${uiState.meta.camp} 关",
            onClick = { onNavigate(Routes.CAMPAIGN) },
        ),
        HomeModeItem(
            icon = Icons.Default.Tune,
            title = "自定义棋盘",
            subtitle = "${uiState.settings.customRows} × ${uiState.settings.customCols} · ${uiState.settings.customMines} 雷",
            onClick = { onStartGame(Difficulty.CUSTOM, uiState.settings.mode) },
        ),
    )

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bg)
            .systemBarsPadding(),
    ) {
        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = "扫雷",
                style = MaterialTheme.typography.displaySmall,
                fontWeight = FontWeight.ExtraBold,
            )

            if (uiState.hasSavedGame) {
                Button(
                    onClick = onContinue,
                    modifier = Modifier.fillMaxWidth().height(52.dp),
                    shape = CircleShape,
                ) {
                    Icon(Icons.Default.PlayArrow, contentDescription = null)
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("继续上次对局", fontWeight = FontWeight.Bold)
                }
            }

            Text(
                text = "难度",
                style = MaterialTheme.typography.labelLarge,
                fontWeight = FontWeight.SemiBold,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(start = 4.dp, top = 4.dp),
            )

            // .seg 3-segment difficulty pill with checkmark
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(CircleShape)
                    .background(palette.s2)
                    .padding(4.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                listOf(
                    Difficulty.EASY to "简单",
                    Difficulty.MEDIUM to "中等",
                    Difficulty.HARD to "困难",
                ).forEach { (diff, label) ->
                    val active = selectedDiff == diff
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clip(CircleShape)
                            .background(
                                if (active) MaterialTheme.colorScheme.secondaryContainer
                                else palette.s2,
                            )
                            .clickable { selectedDiff = diff }
                            .padding(vertical = 10.dp),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (active) {
                            Icon(
                                imageVector = Icons.Default.Check,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSecondaryContainer,
                                modifier = Modifier.size(16.dp),
                            )
                            Spacer(modifier = Modifier.width(4.dp))
                        }
                        Text(
                            text = label,
                            style = MaterialTheme.typography.labelLarge,
                            fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                            color = if (active) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }

            // .home-hint
            Text(
                text = diffHint,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 4.dp),
            )

            Text(
                text = "玩法",
                style = MaterialTheme.typography.labelLarge,
                fontWeight = FontWeight.SemiBold,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(start = 4.dp, top = 4.dp),
            )

            // .home-grid 2-column mode cards (odd last item spans full width)
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                var i = 0
                while (i < modes.size) {
                    val left = modes[i]
                    val right = modes.getOrNull(i + 1)
                    if (right != null) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            ModeCard(left, Modifier.weight(1f))
                            ModeCard(right, Modifier.weight(1f))
                        }
                    } else {
                        ModeCard(left, Modifier.fillMaxWidth())
                    }
                    i += 2
                }
            }
        }

        // Fixed bottom .home-nav bar with 4 capsule-highlighted tabs
        Surface(color = palette.s2, modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceAround,
            ) {
                HomeNavTab(Icons.Default.BarChart, "战绩") { onNavigate(Routes.STATS) }
                HomeNavTab(Icons.Default.EmojiEvents, "成就") { onNavigate(Routes.ACHIEVEMENTS) }
                HomeNavTab(Icons.Default.Palette, "主题") { onNavigate(Routes.THEME) }
                HomeNavTab(Icons.Default.Settings, "设置") { onNavigate(Routes.SETTINGS) }
            }
        }
    }
}

@Composable
private fun ModeCard(
    item: HomeModeItem,
    modifier: Modifier = Modifier,
) {
    val palette = LocalAppPalette.current
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(16.dp))
            .background(palette.s3)
            .clickable(onClick = item.onClick)
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(
            modifier = Modifier
                .size(40.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(MaterialTheme.colorScheme.secondaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = item.icon,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSecondaryContainer,
                modifier = Modifier.size(22.dp),
            )
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = item.title,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = item.subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun HomeNavTab(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .clip(RoundedCornerShape(16.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp, vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Box(
            modifier = Modifier
                .width(56.dp)
                .height(26.dp)
                .clip(RoundedCornerShape(13.dp))
                .background(androidx.compose.ui.graphics.Color.Transparent),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = MaterialTheme.colorScheme.onSecondaryContainer,
                modifier = Modifier.size(18.dp),
            )
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.SemiBold,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
