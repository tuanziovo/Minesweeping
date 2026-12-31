package com.minesweeper.game.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.slideInVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.HistoryEntry
import com.minesweeper.game.core.MetaData
import com.minesweeper.game.core.formatMs
import com.minesweeper.game.ui.theme.LocalAppPalette
import java.util.Locale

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
            enter = fadeIn(tween(180)) + slideInVertically(tween(200)) { 18 },
        ) {
            LazyColumn(
                modifier = Modifier
                    .fillMaxSize()
                    .background(palette.bg)
                    .padding(innerPadding)
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                item {
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(20.dp),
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

                item {
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(20.dp),
                        colors = CardDefaults.cardColors(containerColor = palette.s2),
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text("最佳用时（传统 / 无猜）", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                            listOf("easy" to "简单", "medium" to "中等", "hard" to "困难").forEach { (key, label) ->
                                val t = meta.best[key]?.let { formatMs(it) } ?: "--"
                                val n = meta.bestNg[key]?.let { formatMs(it) } ?: "--"
                                Text("$label：$t  /  $n", style = MaterialTheme.typography.bodyMedium, fontFeatureSettings = "tnum")
                            }
                        }
                    }
                }

                item {
                    Text(
                        text = "最近对局（${meta.hist.size}）",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.padding(top = 8.dp),
                    )
                }

                items(items = meta.hist, key = { "${it.t}_${it.ms}_${it.r}_${it.c}" }) { entry ->
                    val canReplay = entry.rp != null
                    Card(
                        onClick = { if (canReplay) onWatchReplay(entry) },
                        enabled = canReplay,
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(18.dp),
                        colors = CardDefaults.cardColors(containerColor = palette.s2),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column {
                                Text(
                                    text = "${if (entry.w) "胜利" else "失败"} · ${entry.d.displayName} (${entry.r}×${entry.c})",
                                    fontWeight = FontWeight.Medium,
                                )
                                Text(
                                    text = "${formatMs(entry.ms)} · ${if (entry.m == "noguess") "无猜" else "传统"}",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    fontFeatureSettings = "tnum",
                                )
                            }
                            if (canReplay) {
                                IconButton(onClick = { onWatchReplay(entry) }) {
                                    Icon(Icons.Default.PlayArrow, contentDescription = "回放")
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun StatMetric(label: String, value: String) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(value, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold, fontFeatureSettings = "tnum")
        Text(label, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
