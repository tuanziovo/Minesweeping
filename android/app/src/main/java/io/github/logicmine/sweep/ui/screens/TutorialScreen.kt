package io.github.logicmine.sweep.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import io.github.logicmine.sweep.NativeBridge
import io.github.logicmine.sweep.ui.components.AssetWebpImage
import org.json.JSONObject

private data class LessonItem(
    val id: Int,
    val title: String,
    val tip: String,
    val diagramAsset: String,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TutorialScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    val lessons = remember {
        runCatching {
            val raw = context.assets.open("puzzles/tutorial_15.json").bufferedReader().use { it.readText() }
            val arr = JSONObject(raw).getJSONArray("lessons")
            List(arr.length()) { i ->
                val o = arr.getJSONObject(i)
                LessonItem(
                    id = o.optInt("id"),
                    title = o.optString("title"),
                    tip = o.optString("tip"),
                    diagramAsset = o.optString("diagram_asset"),
                )
            }
        }.getOrDefault(emptyList())
    }
    var completed by remember {
        val set = mutableSetOf<Int>()
        runCatching {
            val meta = JSONObject(NativeBridge.getMetaJson())
            val arr = meta.optJSONArray("tutorials_cleared")
            if (arr != null) {
                for (i in 0 until arr.length()) {
                    set.add(arr.optInt(i))
                }
            }
        }
        mutableStateOf(set.toSet())
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("定式学堂 · ${completed.size}/${lessons.size}") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = "返回")
                    }
                },
            )
        },
    ) { innerPadding ->
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            items(lessons, key = { it.id }) { lesson ->
                val done = completed.contains(lesson.id)
                ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text(
                            text = "${lesson.id}. ${lesson.title}",
                            style = MaterialTheme.typography.titleMedium,
                        )
                        if (lesson.diagramAsset.isNotEmpty()) {
                            AssetWebpImage(
                                assetPath = lesson.diagramAsset,
                                contentDescription = lesson.title,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(140.dp),
                                contentScale = ContentScale.Fit,
                            )
                        }
                        Text(
                            text = lesson.tip,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.End,
                        ) {
                            FilledTonalButton(
                                onClick = {
                                    if (NativeBridge.markTutorialDone(lesson.id)) {
                                        completed = completed + lesson.id
                                    }
                                },
                                enabled = !done,
                            ) {
                                if (done) {
                                    Icon(Icons.Outlined.CheckCircle, contentDescription = null)
                                }
                                Text(if (done) "已掌握" else "标记已掌握")
                            }
                        }
                    }
                }
            }
        }
    }
}
