package com.minesweeper.game.ui.screens

import com.minesweeper.game.ui.theme.LocalUiStyle
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.slideInVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.HistoryEntry
import com.minesweeper.game.core.MetaData
import com.minesweeper.game.core.formatMs
import com.minesweeper.game.ui.theme.LocalAppPalette
import java.util.Locale

/**
 * Web-aligned StatsScreen with `.st-best` 3-column tiles (`s4` bg)
 * and `.hs-row` history rows (`34x34` win/loss badge + bold `.hs-time` + replay icon).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StatsScreen(
    meta: MetaData,
    onBack: () -> Unit,
    onWatchReplay: (HistoryEntry) -> Unit,
) {
    val palette = LocalAppPalette.current
    val winRate = if (meta.played > 0) (meta.wins * 100.0 / meta.played) else 0.0
    var visible by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { visible = true }

    Scaffold(
        modifier = Modifier.systemBarsPadding(),
        containerColor = palette.bg,
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = palette.s1),
                title = { Text("战绩统计", fontWeight = FontWeight.SemiBold) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "返回")
                    }
                },
            )
        },
    ) { innerPadding ->
        AnimatedVisibility(
            visible = visible,
            enter = fadeIn(tween(180)) + slideInVertically(tween(200)) { 16 },
        ) {
            LazyColumn(
                modifier = Modifier
                    .fillMaxSize()
                    .background(palette.bg)
                    .padding(innerPadding),
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                item {
                    val cardStyle = LocalUiStyle.current
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        shape = cardStyle.cardShape,
                        colors = CardDefaults.cardColors(containerColor = palette.s2),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(16.dp),
                            horizontalArrangement = Arrangement.SpaceEvenly,
                        ) {
                            StatMetric("对局", meta.played.toString())
                            StatMetric("胜场", meta.wins.toString())
                            StatMetric("胜率", String.format(Locale.ROOT, "%.1f%%", winRate))
                            StatMetric("无猜胜", meta.ng.toString())
                        }
                    }
                }

                // .st-best 3-column tiles (传统 & 无猜)
                item {
                    val cardStyle = LocalUiStyle.current
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        shape = cardStyle.cardShape,
                        colors = CardDefaults.cardColors(containerColor = palette.s2),
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text("最佳用时（传统）", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                BestTile("简单", meta.best["easy"]?.let { formatMs(it) } ?: "--", Modifier.weight(1f))
                                BestTile("中等", meta.best["medium"]?.let { formatMs(it) } ?: "--", Modifier.weight(1f))
                                BestTile("困难", meta.best["hard"]?.let { formatMs(it) } ?: "--", Modifier.weight(1f))
                            }
                            Text("最佳用时（无猜）", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                BestTile("简单", meta.bestNg["easy"]?.let { formatMs(it) } ?: "--", Modifier.weight(1f))
                                BestTile("中等", meta.bestNg["medium"]?.let { formatMs(it) } ?: "--", Modifier.weight(1f))
                                BestTile("困难", meta.bestNg["hard"]?.let { formatMs(it) } ?: "--", Modifier.weight(1f))
                            }
                        }
                    }
                }

                item {
                    Text(
                        text = "最近 200 局（${meta.hist.size}）",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.padding(top = 6.dp, start = 4.dp),
                    )
                }

                // .hs-row items
                itemsIndexed(items = meta.hist, key = { idx, it -> "${idx}_${it.t}_${it.ms}_${it.r}_${it.c}" }) { _, entry ->
                    val style = LocalUiStyle.current
                    val canReplay = entry.rp != null
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(style.cardShape)
                            .background(palette.s2)
                            .clickable(enabled = canReplay) { onWatchReplay(entry) }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        // 34x34 rounded win/loss .hs-badge
                        Box(
                            modifier = Modifier
                                .size(34.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(if (entry.w) MaterialTheme.colorScheme.primary else palette.mineBg),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = if (entry.w) "胜" else "负",
                                style = MaterialTheme.typography.labelLarge,
                                fontWeight = FontWeight.Bold,
                                color = if (entry.w) MaterialTheme.colorScheme.onPrimary else palette.mineFg,
                            )
                        }

                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "${entry.d.displayName} · ${entry.r}×${entry.c}",
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = if (entry.m == "noguess") "无猜模式" else "传统模式",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }

                        Text(
                            text = formatMs(entry.ms),
                            style = MaterialTheme.typography.titleSmall.copy(fontFeatureSettings = "tnum"),
                            fontWeight = FontWeight.ExtraBold,
                        )

                        if (canReplay) {
                            IconButton(
                                onClick = { onWatchReplay(entry) },
                                modifier = Modifier.size(32.dp),
                            ) {
                                Icon(Icons.Default.PlayArrow, contentDescription = "回放", modifier = Modifier.size(20.dp))
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun BestTile(label: String, value: String, modifier: Modifier = Modifier) {
    val palette = LocalAppPalette.current
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(palette.s4)
            .padding(vertical = 10.dp, horizontal = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            text = value,
            style = MaterialTheme.typography.titleSmall.copy(fontFeatureSettings = "tnum"),
            fontWeight = FontWeight.ExtraBold,
        )
    }
}

@Composable
private fun StatMetric(label: String, value: String) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(
            value,
            style = MaterialTheme.typography.titleLarge.copy(fontFeatureSettings = "tnum"),
            fontWeight = FontWeight.Bold,
        )
        Text(label, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
