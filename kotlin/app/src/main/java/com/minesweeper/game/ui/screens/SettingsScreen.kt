package com.minesweeper.game.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.Settings
import com.minesweeper.game.ui.theme.LocalAppPalette
import java.util.Locale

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
    val palette = LocalAppPalette.current
    val snackbarHostState = remember { SnackbarHostState() }
    LaunchedEffect(statusMessage) {
        statusMessage?.let { msg ->
            snackbarHostState.showSnackbar(msg)
            onClearStatusMessage()
        }
    }

    var rowsText by remember(settings.customRows) { mutableStateOf(settings.customRows.toString()) }
    var colsText by remember(settings.customCols) { mutableStateOf(settings.customCols.toString()) }
    var minesText by remember(settings.customMines) { mutableStateOf(settings.customMines.toString()) }
    val maxMines = (settings.customRows * settings.customCols - 9).coerceAtLeast(1).coerceAtMost(300)
    val density = settings.customMines.toDouble() / (settings.customRows * settings.customCols).coerceAtLeast(1)

    Scaffold(
        modifier = Modifier.systemBarsPadding(),
        containerColor = palette.bg,
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = palette.s1),
                title = { Text("设置与备份", fontWeight = FontWeight.SemiBold) },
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
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            SettingsSectionCard(title = "偏好") {
                SwitchRow("音效", settings.soundEnabled) {
                    onUpdateSettings(settings.copy(soundEnabled = it))
                }
                SwitchRow("震动反馈", settings.hapticsEnabled) {
                    onUpdateSettings(settings.copy(hapticsEnabled = it))
                }
                if (settings.hapticsEnabled) {
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            "震动强度：${(settings.hapticsIntensity * 100).toInt()}%",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Slider(
                            value = settings.hapticsIntensity.coerceIn(0.4f, 1.35f),
                            onValueChange = { onUpdateSettings(settings.copy(hapticsIntensity = it)) },
                            valueRange = 0.4f..1.35f,
                        )
                    }
                }
                SwitchRow("重开前二次确认", settings.confirmRestart) {
                    onUpdateSettings(settings.copy(confirmRestart = it))
                }
                SwitchRow("减少动画", settings.reduceMotion) {
                    onUpdateSettings(settings.copy(reduceMotion = it))
                }
                SwitchRow("允许问号标记", settings.questionMarkEnabled) {
                    onUpdateSettings(settings.copy(questionMarkEnabled = it))
                }
            }

            SettingsSectionCard(title = "操作与规则") {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("长按插旗延迟：${settings.longPressDelayMs} ms", style = MaterialTheme.typography.bodyMedium)
                    Slider(
                        value = settings.longPressDelayMs.toFloat(),
                        onValueChange = { onUpdateSettings(settings.copy(longPressDelayMs = it.toLong())) },
                        valueRange = 100f..1000f,
                    )
                }
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        "无猜生成超时：${String.format(Locale.ROOT, "%.1f", settings.noGuessTimeSeconds)} 秒",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Slider(
                        value = settings.noGuessTimeSeconds,
                        onValueChange = { onUpdateSettings(settings.copy(noGuessTimeSeconds = it)) },
                        valueRange = 1f..30f,
                    )
                }
            }

            SettingsSectionCard(title = "自定义棋盘") {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = rowsText,
                        onValueChange = { raw ->
                            rowsText = raw.filter { it.isDigit() }
                            rowsText.toIntOrNull()?.let { v ->
                                val r = v.coerceIn(5, 40)
                                val cap = (r * settings.customCols - 9).coerceIn(1, 300)
                                onUpdateSettings(settings.copy(customRows = r, customMines = settings.customMines.coerceAtMost(cap)))
                            }
                        },
                        label = { Text("行 (5-40)") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedTextField(
                        value = colsText,
                        onValueChange = { raw ->
                            colsText = raw.filter { it.isDigit() }
                            colsText.toIntOrNull()?.let { v ->
                                val c = v.coerceIn(5, 40)
                                val cap = (settings.customRows * c - 9).coerceIn(1, 300)
                                onUpdateSettings(settings.copy(customCols = c, customMines = settings.customMines.coerceAtMost(cap)))
                            }
                        },
                        label = { Text("列 (5-40)") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedTextField(
                        value = minesText,
                        onValueChange = { raw ->
                            minesText = raw.filter { it.isDigit() }
                            minesText.toIntOrNull()?.let { v ->
                                onUpdateSettings(settings.copy(customMines = v.coerceIn(1, maxMines)))
                            }
                        },
                        label = { Text("雷 (≤$maxMines)") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f),
                    )
                }

                // Mine density risk hint
                val pct = density * 100.0
                val (hintText, hintBg, hintFg) = when {
                    pct >= 35.0 -> Triple(
                        "雷密度 ${String.format(Locale.ROOT, "%.1f%%", pct)}（极高，无猜模式可能频繁超时）",
                        palette.mineBg,
                        palette.mineFg,
                    )
                    pct >= 25.0 -> Triple(
                        "雷密度 ${String.format(Locale.ROOT, "%.1f%%", pct)}（较高，难度显著上升）",
                        palette.warnSoft,
                        palette.warn,
                    )
                    else -> Triple(
                        "雷密度 ${String.format(Locale.ROOT, "%.1f%%", pct)}（适中）",
                        palette.s3,
                        MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(hintBg)
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                ) {
                    Text(hintText, style = MaterialTheme.typography.labelMedium, color = hintFg)
                }
            }

            SettingsSectionCard(title = "其他") {
                OutlinedButton(
                    onClick = onOpenTheme,
                    modifier = Modifier.fillMaxWidth(),
                    shape = CircleShape,
                ) {
                    Text("主题与配色设置")
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Button(
                        onClick = onExportBackup,
                        modifier = Modifier.weight(1f),
                        shape = CircleShape,
                    ) {
                        Text("导出 JSON")
                    }
                    OutlinedButton(
                        onClick = onImportBackup,
                        modifier = Modifier.weight(1f),
                        shape = CircleShape,
                    ) {
                        Text("导入 JSON")
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingsSectionCard(
    title: String,
    content: @Composable ColumnScope.() -> Unit,
) {
    val palette = LocalAppPalette.current
    Surface(
        shape = RoundedCornerShape(24.dp),
        color = palette.s2,
        tonalElevation = 1.dp,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier = Modifier
                        .size(8.dp)
                        .clip(CircleShape)
                        .background(MaterialTheme.colorScheme.primary),
                )
                Spacer(modifier = Modifier.width(10.dp))
                Text(
                    text = title,
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.primary,
                    fontWeight = FontWeight.ExtraBold,
                )
            }
            content()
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
