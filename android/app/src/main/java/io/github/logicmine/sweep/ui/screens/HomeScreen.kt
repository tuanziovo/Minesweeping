package io.github.logicmine.sweep.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material.icons.outlined.CalendarToday
import androidx.compose.material.icons.outlined.EmojiEvents
import androidx.compose.material.icons.outlined.Extension
import androidx.compose.material.icons.outlined.Flag
import androidx.compose.material.icons.outlined.GridOn
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.MenuBook
import androidx.compose.material.icons.outlined.Palette
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LargeTopAppBar
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.unit.dp

data class HomeModeItem(
    val id: String,
    val title: String,
    val subtitle: String,
    val icon: ImageVector,
    val fullSpan: Boolean = false,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(
    canContinue: Boolean,
    campaignPassed: Int,
    campaignStars: Int,
    onContinue: () -> Unit,
    onSelectMode: (String) -> Unit,
    onNavigate: (String) -> Unit,
) {
    val scrollBehavior = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val modes = listOf(
        HomeModeItem("classic", "经典模式", "随机布雷", Icons.Outlined.GridOn),
        HomeModeItem("noguess", "无猜模式", "纯逻辑可解", Icons.Outlined.AutoAwesome),
        HomeModeItem("custom", "自定义棋盘", "自由设雷数", Icons.Outlined.Tune),
        HomeModeItem("daily", "每日挑战", "每日固定局", Icons.Outlined.CalendarToday),
        HomeModeItem("puzzles", "残局精选", "1,000 道无猜残局", Icons.Outlined.Extension),
        HomeModeItem("tutorial", "定式学堂", "15 关图解教学", Icons.Outlined.MenuBook),
        HomeModeItem(
            "campaign",
            "战役闯关",
            "已通过 $campaignPassed / 50 关 · $campaignStars ★",
            Icons.Outlined.Flag,
            fullSpan = true,
        ),
    )

    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = {
            LargeTopAppBar(
                title = { Text("扫雷") },
                scrollBehavior = scrollBehavior,
            )
        },
        bottomBar = {
            NavigationBar {
                NavigationBarItem(
                    selected = false,
                    onClick = { onNavigate("achievements") },
                    icon = { Icon(Icons.Outlined.EmojiEvents, contentDescription = "成就") },
                    label = { Text("成就") },
                )
                NavigationBarItem(
                    selected = false,
                    onClick = { onNavigate("theme") },
                    icon = { Icon(Icons.Outlined.Palette, contentDescription = "主题") },
                    label = { Text("主题") },
                )
                NavigationBarItem(
                    selected = false,
                    onClick = { onNavigate("settings") },
                    icon = { Icon(Icons.Outlined.Settings, contentDescription = "设置") },
                    label = { Text("设置") },
                )
                NavigationBarItem(
                    selected = false,
                    onClick = { onNavigate("about") },
                    icon = { Icon(Icons.Outlined.Info, contentDescription = "关于") },
                    label = { Text("关于") },
                )
            }
        },
    ) { innerPadding ->
        LazyVerticalGrid(
            columns = GridCells.Adaptive(minSize = 156.dp),
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (canContinue) {
                item(span = { GridItemSpan(maxLineSpan) }) {
                    FilledTonalButton(
                        onClick = onContinue,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(52.dp),
                    ) {
                        Icon(Icons.Outlined.PlayArrow, contentDescription = null)
                        Spacer(Modifier.size(8.dp))
                        Text("继续当前游戏")
                    }
                }
            }
            items(
                items = modes,
                key = { it.id },
                span = { item ->
                    if (item.fullSpan) GridItemSpan(maxLineSpan) else GridItemSpan(1)
                },
            ) { item ->
                ElevatedCard(
                    onClick = { onSelectMode(item.id) },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Icon(
                            imageVector = item.icon,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(28.dp),
                        )
                        Column {
                            Text(
                                text = item.title,
                                style = MaterialTheme.typography.titleMedium,
                            )
                            Text(
                                text = item.subtitle,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }
        }
    }
}
