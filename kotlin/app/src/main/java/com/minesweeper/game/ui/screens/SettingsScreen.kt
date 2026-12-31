package com.minesweeper.game.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.Settings
import java.util.Locale
import kotlin.math.roundToInt

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(
    settings: Settings,
    statusMessage: String?,
    onClearStatusMessage: () -> Unit,
    onUpdateSettings: (Settings) -> Unit,
    onExportBackup: () -> Unit,
    onImportBackup: () -> Unit,
    onOpenTheme: () -> Unit,
    onBack: () -> Unit,
) {
    val snackbarHostState = remember { SnackbarHostState() }
    LaunchedEffect(statusMessage) {
        statusMessage?.let { msg ->
            snackbarHostState.showSnackbar(msg)
            onClearStatusMessage()
        }
    }

    Scaffold(
        modifier = Modifier.systemBarsPadding(),
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            TopAppBar(
                title = { Text("设置与备份") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "返回")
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
                .padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            SwitchRow("音效", settings.soundEnabled) {
                onUpdateSettings(settings.copy(soundEnabled = it))
            }
            SwitchRow("震动反馈", settings.hapticsEnabled) {
                onUpdateSettings(settings.copy(hapticsEnabled = it))
            }
            SwitchRow("减少动画", settings.reduceMotion) {
                onUpdateSettings(settings.copy(reduceMotion = it))
            }
            SwitchRow("允许问号标记", settings.questionMarkEnabled) {
                onUpdateSettings(settings.copy(questionMarkEnabled = it))
            }

            HorizontalDivider()

            Column {
                Text("长按插旗延迟：${settings.longPressDelayMs} ms", style = MaterialTheme.typography.bodyMedium)
                Slider(
                    value = settings.longPressDelayMs.toFloat(),
                    onValueChange = { onUpdateSettings(settings.copy(longPressDelayMs = it.toLong())) },
                    valueRange = 100f..1000f,
                )
            }

            Column {
                Text("无猜生成超时：${String.format(Locale.ROOT, "%.1f", settings.noGuessTimeSeconds)} 秒", style = MaterialTheme.typography.bodyMedium)
                Slider(
                    value = settings.noGuessTimeSeconds,
                    onValueChange = { onUpdateSettings(settings.copy(noGuessTimeSeconds = it)) },
                    valueRange = 1f..30f,
                )
            }

            HorizontalDivider()

            Text("自定义棋盘", style = MaterialTheme.typography.titleSmall)
            Column {
                Text("行数：${settings.customRows}")
                Slider(
                    value = settings.customRows.toFloat(),
                    onValueChange = { onUpdateSettings(settings.copy(customRows = it.roundToInt())) },
                    valueRange = 5f..40f,
                )
            }
            Column {
                Text("列数：${settings.customCols}")
                Slider(
                    value = settings.customCols.toFloat(),
                    onValueChange = { onUpdateSettings(settings.copy(customCols = it.roundToInt())) },
                    valueRange = 5f..40f,
                )
            }
            val maxMines = (settings.customRows * settings.customCols - 9).coerceAtLeast(1).coerceAtMost(300)
            Column {
                Text("雷数：${settings.customMines}")
                Slider(
                    value = settings.customMines.coerceAtMost(maxMines).toFloat(),
                    onValueChange = { onUpdateSettings(settings.copy(customMines = it.roundToInt())) },
                    valueRange = 1f..maxMines.toFloat(),
                )
            }

            HorizontalDivider()

            OutlinedButton(onClick = onOpenTheme, modifier = Modifier.fillMaxWidth()) {
                Text("主题与配色设置")
            }

            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Button(onClick = onExportBackup, modifier = Modifier.weight(1f)) {
                    Text("导出 JSON")
                }
                OutlinedButton(onClick = onImportBackup, modifier = Modifier.weight(1f)) {
                    Text("导入 JSON")
                }
            }
        }
    }
}

@Composable
private fun SwitchRow(label: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, style = MaterialTheme.typography.bodyLarge)
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}
