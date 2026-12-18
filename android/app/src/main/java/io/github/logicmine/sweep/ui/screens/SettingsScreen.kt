package io.github.logicmine.sweep.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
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
import androidx.compose.ui.unit.dp
import io.github.logicmine.sweep.NativeBridge
import io.github.logicmine.sweep.platform.AndroidPlatformBridge
import org.json.JSONObject

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(onBack: () -> Unit) {
    val initial = remember {
        runCatching { JSONObject(NativeBridge.getSettingsJson()) }.getOrElse { JSONObject() }
    }
    var soundEnabled by remember { mutableStateOf(initial.optBoolean("sound_enabled", true)) }
    var hapticsEnabled by remember { mutableStateOf(initial.optBoolean("haptics_enabled", true)) }
    var reduceMotion by remember { mutableStateOf(initial.optBoolean("reduce_motion", false)) }
    var questionMark by remember { mutableStateOf(initial.optBoolean("question_mark_enabled", false)) }
    var sfxPack by remember { mutableStateOf(initial.optString("sfx_pack", "mechanical")) }
    var bgmTrack by remember { mutableStateOf(initial.optString("bgm_track", "off")) }
    var bgmVolume by remember { mutableFloatStateOf(initial.optDouble("bgm_volume", 0.35).toFloat()) }

    fun persist() {
        val obj = JSONObject(initial.toString())
        obj.put("sound_enabled", soundEnabled)
        obj.put("haptics_enabled", hapticsEnabled)
        obj.put("reduce_motion", reduceMotion)
        obj.put("question_mark_enabled", questionMark)
        obj.put("sfx_pack", sfxPack)
        obj.put("bgm_track", bgmTrack)
        obj.put("bgm_volume", bgmVolume.toDouble())
        NativeBridge.saveSettingsJson(obj.toString())
        AndroidPlatformBridge.setBgm(bgmTrack, bgmVolume, soundEnabled)
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("设置") },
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
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(16.dp)) {
                    ToggleRow("音效", soundEnabled) { soundEnabled = it; persist() }
                    ToggleRow("触感反馈", hapticsEnabled) { hapticsEnabled = it; persist() }
                    ToggleRow("减少动画", reduceMotion) { reduceMotion = it; persist() }
                    ToggleRow("问号标记", questionMark) { questionMark = it; persist() }
                }
            }

            ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text("音效包（点击试听）", style = MaterialTheme.typography.titleMedium)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(
                            "mechanical" to "机械",
                            "electronic" to "电子",
                            "soft" to "柔和",
                            "wooden" to "木质",
                        ).forEach { (id, label) ->
                            FilterChip(
                                selected = sfxPack == id,
                                onClick = {
                                    sfxPack = id
                                    persist()
                                    if (soundEnabled) {
                                        AndroidPlatformBridge.playSfx(id, "tap", 0.85f, 1.0f)
                                    }
                                },
                                label = { Text(label) },
                            )
                        }
                    }

                    Text("环境音", style = MaterialTheme.typography.titleMedium)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(
                            "off" to "关闭",
                            "minimal_piano" to "钢琴",
                            "rain_loop" to "雨声",
                        ).forEach { (id, label) ->
                            FilterChip(
                                selected = bgmTrack == id,
                                onClick = { bgmTrack = id; persist() },
                                label = { Text(label) },
                            )
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text("环境音量", style = MaterialTheme.typography.bodyMedium)
                        Text("${(bgmVolume * 100).toInt()}%", style = MaterialTheme.typography.labelLarge)
                    }
                    Slider(
                        value = bgmVolume,
                        onValueChange = { bgmVolume = it },
                        onValueChangeFinished = { persist() },
                    )
                }
            }
        }
    }
}

@Composable
private fun ToggleRow(label: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(label, style = MaterialTheme.typography.bodyLarge)
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}
