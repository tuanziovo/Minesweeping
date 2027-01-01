package com.minesweeper.game.ui.screens

import com.minesweeper.game.ui.theme.LocalUiStyle
import androidx.compose.material3.TextButton
import androidx.compose.material3.AlertDialog
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.ActionMode
import com.minesweeper.game.core.Difficulty
import com.minesweeper.game.core.GameMode
import com.minesweeper.game.core.Settings
import com.minesweeper.game.ui.theme.LocalAppPalette
import java.util.Locale
import androidx.compose.foundation.selection.toggleable
import androidx.compose.ui.semantics.Role

/**
 * Web-aligned SettingsScreen with nested `s2` outer card + `s3` inner list rows,
 * segmented mode/action pills, difficulty selector (including SCREEN adaptive),
 * custom apply button, home shortcut, JSON backup, and red-outlined reset button.
 */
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
    onApplyAndRestart: () -> Unit,
    onGoHome: () -> Unit,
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

    var showResetConfirm by remember { mutableStateOf(false) }
    var rowsText by remember(settings.customRows) { mutableStateOf(settings.customRows.toString()) }
    var colsText by remember(settings.customCols) { mutableStateOf(settings.customCols.toString()) }
    var minesText by remember(settings.customMines) { mutableStateOf(settings.customMines.toString()) }
    val draftR = rowsText.toIntOrNull()?.coerceIn(5, 100) ?: settings.customRows
    val draftC = colsText.toIntOrNull()?.coerceIn(5, 100) ?: settings.customCols
    val maxMines = (draftR * draftC - 9).coerceAtLeast(1)
    val draftM = minesText.toIntOrNull()?.coerceIn(1, maxMines) ?: settings.customMines.coerceAtMost(maxMines)
    val density = draftM.toDouble() / (draftR * draftC).coerceAtLeast(1)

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
            // 难度
            SettingsSectionCard(title = "难度") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(18.dp))
                        .background(palette.s3),
                ) {
                    val diffOptions = listOf(
                        Difficulty.EASY to "简单 (9×9 · 10雷)",
                        Difficulty.MEDIUM to "中等 (16×16 · 40雷)",
                        Difficulty.HARD to "困难 (16×30 · 99雷)",
                        Difficulty.SCREEN to "屏幕自适应",
                        Difficulty.CUSTOM to "自定义",
                    )
                    diffOptions.forEachIndexed { i, (diff, label) ->
                        val selected = settings.difficulty == diff
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onUpdateSettings(settings.copy(difficulty = diff)) }
                                .padding(horizontal = 14.dp, vertical = 12.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                label,
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                                color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                            )
                            if (selected) {
                                Icon(
                                    Icons.Default.Check,
                                    contentDescription = "已选中",
                                    tint = MaterialTheme.colorScheme.primary,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                        if (i < diffOptions.lastIndex) {
                            HorizontalDivider(color = palette.cellBorder)
                        }
                    }
                }

                // Custom 3-column inputs + density hint + apply button
                if (settings.difficulty == Difficulty.CUSTOM) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(18.dp))
                            .background(palette.s3)
                            .padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedTextField(
                                value = rowsText,
                                onValueChange = { rowsText = it.filter { ch -> ch.isDigit() } },
                                label = { Text("行 (5-100)") },
                                isError = rowsText.toIntOrNull()?.let { it !in 5..100 } == true,
                                singleLine = true,
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                modifier = Modifier.weight(1f),
                            )
                            OutlinedTextField(
                                value = colsText,
                                onValueChange = { colsText = it.filter { ch -> ch.isDigit() } },
                                label = { Text("列 (5-100)") },
                                isError = colsText.toIntOrNull()?.let { it !in 5..100 } == true,
                                singleLine = true,
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                modifier = Modifier.weight(1f),
                            )
                            OutlinedTextField(
                                value = minesText,
                                onValueChange = { minesText = it.filter { ch -> ch.isDigit() } },
                                label = { Text("雷 (1-$maxMines)") },
                                isError = minesText.toIntOrNull()?.let { it !in 1..maxMines } == true,
                                singleLine = true,
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                modifier = Modifier.weight(1f),
                            )
                        }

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
                                palette.s2,
                                MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(hintBg)
                                .padding(horizontal = 10.dp, vertical = 6.dp),
                        ) {
                            Text(hintText, style = MaterialTheme.typography.labelMedium, color = hintFg)
                        }

                        OutlinedButton(
                            onClick = {
                                onUpdateSettings(
                                    settings.copy(
                                        difficulty = Difficulty.CUSTOM,
                                        customRows = draftR,
                                        customCols = draftC,
                                        customMines = draftM,
                                    ),
                                )
                            },
                            modifier = Modifier.fillMaxWidth(),
                            shape = CircleShape,
                        ) {
                            Text("保存自定义参数", fontWeight = FontWeight.SemiBold)
                        }
                    }
                }

                Button(
                    onClick = {
                        if (settings.difficulty == Difficulty.CUSTOM) {
                            onUpdateSettings(
                                settings.copy(
                                    difficulty = Difficulty.CUSTOM,
                                    customRows = draftR,
                                    customCols = draftC,
                                    customMines = draftM,
                                ),
                            )
                        }
                        onApplyAndRestart()
                    },
                    modifier = Modifier.fillMaxWidth(),
                    shape = CircleShape,
                ) {
                    Text("应用并重开", fontWeight = FontWeight.Bold)
                }
            }

            // 规则
            SettingsSectionCard(title = "规则") {
                SegmentedPillRow(
                    options = listOf(GameMode.TRADITIONAL to "传统", GameMode.NO_GUESS to "无猜"),
                    selected = settings.mode,
                    onSelect = { onUpdateSettings(settings.copy(mode = it)) },
                )
                if (settings.mode == GameMode.NO_GUESS) {
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        var draftNgTimeout by remember(settings.noGuessTimeSeconds) { mutableStateOf(settings.noGuessTimeSeconds) }
                        Text(
                            "无猜生成超时：${String.format(Locale.ROOT, "%.1f", draftNgTimeout)} 秒",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Slider(
                            value = draftNgTimeout,
                            onValueChange = { draftNgTimeout = it },
                            onValueChangeFinished = { onUpdateSettings(settings.copy(noGuessTimeSeconds = draftNgTimeout)) },
                            valueRange = 0.1f..30f,
                        )
                    }
                }
            }

            // 操作
            SettingsSectionCard(title = "操作") {
                SegmentedPillRow(
                    options = listOf(ActionMode.NORMAL to "左开右标", ActionMode.SWAP to "右开左标"),
                    selected = settings.actionMode,
                    onSelect = { onUpdateSettings(settings.copy(actionMode = it)) },
                )
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    var draftLongPress by remember(settings.longPressDelayMs) { mutableStateOf(settings.longPressDelayMs.toFloat()) }
                    Text(
                        "长按插旗延迟：${draftLongPress.toLong()} ms",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Slider(
                        value = draftLongPress,
                        onValueChange = { draftLongPress = it },
                        onValueChangeFinished = { onUpdateSettings(settings.copy(longPressDelayMs = draftLongPress.toLong())) },
                        valueRange = 100f..1000f,
                    )
                }
            }

            // 偏好
            SettingsSectionCard(title = "偏好") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(18.dp))
                        .background(palette.s3)
                        .padding(horizontal = 14.dp, vertical = 4.dp),
                ) {
                    SwitchRow("音效", settings.soundEnabled) {
                        onUpdateSettings(settings.copy(soundEnabled = it))
                    }
                    HorizontalDivider(color = palette.cellBorder)
                    SwitchRow("震动反馈", settings.hapticsEnabled) {
                        onUpdateSettings(settings.copy(hapticsEnabled = it))
                    }
                    if (settings.hapticsEnabled) {
                        Column(
                            modifier = Modifier.padding(bottom = 6.dp),
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            var draftHaptics by remember(settings.hapticsIntensity) { mutableStateOf(settings.hapticsIntensity.coerceIn(0.4f, 1.35f)) }
                            Text(
                                "震动强度：${(draftHaptics * 100).toInt()}%",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Slider(
                                value = draftHaptics,
                                onValueChange = { draftHaptics = it },
                                onValueChangeFinished = { onUpdateSettings(settings.copy(hapticsIntensity = draftHaptics)) },
                                valueRange = 0.4f..1.35f,
                            )
                        }
                    }
                    HorizontalDivider(color = palette.cellBorder)
                    SwitchRow("重开前二次确认", settings.confirmRestart) {
                        onUpdateSettings(settings.copy(confirmRestart = it))
                    }
                    HorizontalDivider(color = palette.cellBorder)
                    SwitchRow("减少动画", settings.reduceMotion) {
                        onUpdateSettings(settings.copy(reduceMotion = it))
                    }
                    HorizontalDivider(color = palette.cellBorder)
                    SwitchRow("允许问号标记", settings.questionMarkEnabled) {
                        onUpdateSettings(settings.copy(questionMarkEnabled = it))
                    }
                }
            }

            // 其他
            SettingsSectionCard(title = "其他") {
                OutlinedButton(
                    onClick = onOpenTheme,
                    modifier = Modifier.fillMaxWidth(),
                    shape = CircleShape,
                ) {
                    Text("界面风格（MD3 / MIUIx）")
                }
                OutlinedButton(
                    onClick = onGoHome,
                    modifier = Modifier.fillMaxWidth(),
                    shape = CircleShape,
                ) {
                    Text("返回主页")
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
                OutlinedButton(
                    onClick = { showResetConfirm = true },
                    modifier = Modifier.fillMaxWidth(),
                    shape = CircleShape,
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.error),
                ) {
                    Text("重置游戏与操作偏好", color = MaterialTheme.colorScheme.error, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }

    if (showResetConfirm) {
        AlertDialog(
            onDismissRequest = { showResetConfirm = false },
            title = { Text("重置游戏与操作偏好？") },
            text = { Text("游戏与操作偏好将恢复为默认值；主题外观、战绩与成就不会被删除。") },
            confirmButton = {
                TextButton(
                    onClick = {
                        showResetConfirm = false
                        onUpdateSettings(Settings())
                    }
                ) { Text("确认重置") }
            },
            dismissButton = {
                TextButton(onClick = { showResetConfirm = false }) { Text("取消") }
            },
        )
    }
}

@Composable
private fun <T> SegmentedPillRow(
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
) {
    val palette = LocalAppPalette.current
    val style = LocalUiStyle.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(style.buttonShape)
            .background(palette.s3)
            .padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        options.forEach { (value, label) ->
            val active = selected == value
            Row(
                modifier = Modifier
                    .weight(1f)
                    .clip(style.buttonShape)
                    .background(if (active) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent)
                    .clickable { onSelect(value) }
                    .padding(vertical = 8.dp),
                horizontalArrangement = Arrangement.Center,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                    color = if (active) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
                )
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
    val style = LocalUiStyle.current
    Surface(
        shape = style.cardShape,
        color = palette.s2,
        tonalElevation = style.cardTonalElevation,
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
        modifier = Modifier
            .fillMaxWidth()
            .toggleable(value = checked, role = Role.Switch, onValueChange = onCheckedChange)
            .padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
        Switch(checked = checked, onCheckedChange = null)
    }
}
