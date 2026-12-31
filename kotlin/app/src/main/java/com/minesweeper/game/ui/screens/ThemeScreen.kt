package com.minesweeper.game.ui.screens

import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.AppearanceMode
import com.minesweeper.game.core.McuColorScheme
import com.minesweeper.game.core.NumberPaletteKind
import com.minesweeper.game.core.ThemeState
import com.minesweeper.game.ui.board.BoardCanvas
import com.minesweeper.game.ui.theme.LocalAppPalette
import com.minesweeper.game.ui.theme.THEME_PRESETS
import androidx.compose.material3.TopAppBarDefaults

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun ThemeScreen(
    theme: ThemeState,
    onUpdateTheme: (ThemeState) -> Unit,
    onBack: () -> Unit,
) {
    val palette = LocalAppPalette.current
    var hexInput by remember(theme.customHex) { mutableStateOf(theme.customHex.orEmpty()) }
    val systemDark = isSystemInDarkTheme()
    val isDark = when (theme.appearance) {
        AppearanceMode.AUTO -> systemDark
        AppearanceMode.LIGHT -> false
        AppearanceMode.DARK -> true
    }

    val previewBoard = remember {
        intArrayOf(
            0, 1, -1, 1,
            1, 2, 1, 1,
            1, -1, 2, 0,
            1, 2, 3, -1,
        )
    }
    val previewRevealed = remember {
        booleanArrayOf(
            true, true, false, true,
            true, true, true, true,
            false, false, true, true,
            false, false, false, false,
        )
    }
    val previewFlagged = remember {
        booleanArrayOf(
            false, false, true, false,
            false, false, false, false,
            false, true, false, false,
            false, false, false, false,
        )
    }
    val previewQuestioned = remember {
        booleanArrayOf(
            false, false, false, false,
            false, false, false, false,
            true, false, false, false,
            false, false, false, false,
        )
    }
    val previewWrong = remember { BooleanArray(16) }

    Scaffold(
        modifier = Modifier.systemBarsPadding(),
        containerColor = palette.bg,
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = palette.s1),
                title = { Text("主题与配色") },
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
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            Text("实时棋盘预览", style = MaterialTheme.typography.titleMedium)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(176.dp),
                contentAlignment = Alignment.Center,
            ) {
                BoardCanvas(
                    rows = 4,
                    cols = 4,
                    board = previewBoard,
                    revealed = previewRevealed,
                    flagged = previewFlagged,
                    questioned = previewQuestioned,
                    wrongFlags = previewWrong,
                    explodedIndex = null,
                    hintCellIndex = 12,
                    numberPalette = theme.nums,
                    isDark = isDark,
                    scale = 1f,
                    offset = Offset.Zero,
                    reduceMotion = true,
                    modifier = Modifier.size(164.dp),
                )
            }

            Text("预设主题", style = MaterialTheme.typography.titleMedium)
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                THEME_PRESETS.forEach { preset ->
                    val argb = McuColorScheme.parseHexOrNull(preset.seedHex) ?: 0xFF6750A4L
                    val selected = theme.customHex == null && theme.preset == preset.id
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier = Modifier.clickable {
                            hexInput = ""
                            onUpdateTheme(theme.copy(preset = preset.id, customHex = null))
                        },
                    ) {
                        Box(
                            modifier = Modifier
                                .size(44.dp)
                                .clip(CircleShape)
                                .background(Color(argb))
                                .then(
                                    if (selected) {
                                        Modifier.border(2.5.dp, MaterialTheme.colorScheme.onSurface, CircleShape)
                                    } else {
                                        Modifier
                                    },
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (selected) {
                                Icon(Icons.Default.Check, contentDescription = "已选中", tint = Color.White)
                            }
                        }
                        Text(preset.name, style = MaterialTheme.typography.labelSmall)
                    }
                }
            }

            OutlinedTextField(
                value = hexInput,
                onValueChange = { input ->
                    hexInput = input
                    val parsed = McuColorScheme.parseHexOrNull(input)
                    if (input.isBlank()) {
                        onUpdateTheme(theme.copy(customHex = null))
                    } else if (parsed != null) {
                        onUpdateTheme(theme.copy(customHex = input.trim()))
                    }
                },
                label = { Text("自定义主色（例如 #6750A4）") },
                isError = hexInput.isNotBlank() && McuColorScheme.parseHexOrNull(hexInput) == null,
                supportingText = {
                    if (hexInput.isNotBlank() && McuColorScheme.parseHexOrNull(hexInput) == null) {
                        Text("请输入有效的 #RGB 或 #RRGGBB 色值")
                    }
                },
                singleLine = true,
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth(),
            )

            Text("外观模式", style = MaterialTheme.typography.titleMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                listOf(
                    AppearanceMode.AUTO to "跟随系统",
                    AppearanceMode.LIGHT to "浅色",
                    AppearanceMode.DARK to "深色",
                ).forEach { (mode, label) ->
                    FilterChip(
                        selected = theme.appearance == mode,
                        onClick = { onUpdateTheme(theme.copy(appearance = mode)) },
                        label = { Text(label) },
                    )
                }
            }

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("跟随壁纸动态色", style = MaterialTheme.typography.bodyLarge)
                        Text(
                            "仅在默认“经典紫”预设时生效",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Switch(
                        checked = theme.dynamicColor,
                        onCheckedChange = { onUpdateTheme(theme.copy(dynamicColor = it)) },
                    )
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("OLED 纯黑背景", style = MaterialTheme.typography.bodyLarge)
                Switch(
                    checked = theme.amoled,
                    onCheckedChange = { onUpdateTheme(theme.copy(amoled = it)) },
                )
            }

            Text("数字配色", style = MaterialTheme.typography.titleMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                listOf(
                    NumberPaletteKind.CLASSIC to "经典",
                    NumberPaletteKind.COLORBLIND to "色盲友好",
                    NumberPaletteKind.HIGH_CONTRAST to "高对比",
                ).forEach { (kind, label) ->
                    FilterChip(
                        selected = theme.nums == kind,
                        onClick = { onUpdateTheme(theme.copy(nums = kind)) },
                        label = { Text(label) },
                    )
                }
            }
        }
    }
}
