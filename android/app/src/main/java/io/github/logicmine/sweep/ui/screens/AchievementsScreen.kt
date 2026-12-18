package io.github.logicmine.sweep.ui.screens

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.unit.dp
import io.github.logicmine.sweep.NativeBridge
import io.github.logicmine.sweep.ui.components.AssetWebpImage
import org.json.JSONArray

private data class AchItem(
    val id: String,
    val category: String,
    val title: String,
    val desc: String,
    val target: Int,
    val progress: Int,
    val unlocked: Boolean,
    val badgeAsset: String,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AchievementsScreen(onBack: () -> Unit) {
    val items = remember {
        runCatching {
            val arr = JSONArray(NativeBridge.getAchievementsJson())
            List(arr.length()) { i ->
                val o = arr.getJSONObject(i)
                AchItem(
                    id = o.optString("id"),
                    category = o.optString("category"),
                    title = o.optString("title"),
                    desc = o.optString("desc"),
                    target = o.optInt("target", 1).coerceAtLeast(1),
                    progress = o.optInt("progress", 0),
                    unlocked = o.optBoolean("unlocked", false),
                    badgeAsset = o.optString("badge_asset"),
                )
            }
        }.getOrDefault(emptyList())
    }
    var selectedCat by remember { mutableStateOf("all") }
    val cats = listOf(
        "all" to "全部",
        "wins" to "胜场",
        "speed" to "效率",
        "logic" to "无猜",
        "daily" to "每日",
        "campaign" to "战役",
        "explore" to "探索",
    )
    val filtered = if (selectedCat == "all") items else items.filter { it.category == selectedCat }
    val unlockedCount = items.count { it.unlocked }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("成就 · $unlockedCount/${items.size}") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = "返回")
                    }
                },
            )
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                for ((cid, label) in cats) {
                    FilterChip(
                        selected = selectedCat == cid,
                        onClick = { selectedCat = cid },
                        label = { Text(label) },
                    )
                }
            }
            LazyColumn(
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(filtered, key = { it.id }) { item ->
                    ElevatedCard(
                        modifier = Modifier
                            .fillMaxWidth()
                            .alpha(if (item.unlocked) 1f else 0.72f),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(14.dp),
                        ) {
                            AssetWebpImage(
                                assetPath = item.badgeAsset,
                                contentDescription = item.title,
                                modifier = Modifier
                                    .size(48.dp)
                                    .alpha(if (item.unlocked) 1f else 0.4f),
                            )
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Text(
                                    text = item.title,
                                    style = MaterialTheme.typography.titleMedium,
                                )
                                Text(
                                    text = item.desc,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                if (!item.unlocked && item.target > 1) {
                                    LinearProgressIndicator(
                                        progress = { (item.progress.toFloat() / item.target).coerceIn(0f, 1f) },
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
