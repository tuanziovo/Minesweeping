package com.minesweeper.game.ui.screens

import com.minesweeper.game.ui.theme.THEME_PRESETS
import com.minesweeper.game.core.McuColorScheme
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.material3.TextButton
import androidx.compose.material3.OutlinedTextField
import android.os.Build
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.AppearanceMode
import com.minesweeper.game.core.DesignSystem
import com.minesweeper.game.core.NumberPaletteKind
import com.minesweeper.game.core.ThemeState
import com.minesweeper.game.ui.board.BoardCanvas
import com.minesweeper.game.ui.theme.LocalAppPalette
import com.minesweeper.game.ui.theme.LocalUiStyle
import com.minesweeper.game.ui.theme.adaptivePressScale

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun ThemeScreen(
    theme: ThemeState,
    onUpdateTheme: (ThemeState) -> Unit,
    onBack: () -> Unit,
) {
    val palette = LocalAppPalette.current
    val style = LocalUiStyle.current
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
            Column {
                TopAppBar(
                    colors = TopAppBarDefaults.topAppBarColors(containerColor = palette.s1),
                    title = { Text("界面风格", fontWeight = FontWeight.Bold) },
                    navigationIcon = {
                        IconButton(onClick = onBack) {
                            Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "返回")
                        }
                    },
                )
                if (style.isMiuix) {
                    HorizontalDivider(color = style.dividerColor, thickness = 0.5.dp)
                }
            }
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            // Hero Dual Design System Switcher: MD3 Expressive vs MIUIx (HyperOS)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "选择设计系统",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                )
                Text(
                    text = "切换将立即改变圆角几何、卡片层次、底栏形态与动效物理。",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(modifier = Modifier.height(2.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    DesignSystemCard(
                        title = "MD3",
                        subtitle = "Google Expressive",
                        features = "胶囊按钮 · 悬浮底栏 · 弹性动效",
                        selected = theme.designSystem == DesignSystem.MD3,
                        isDark = isDark,
                        isMiuixPreview = false,
                        modifier = Modifier.weight(1f),
                        onClick = { onUpdateTheme(theme.copy(designSystem = DesignSystem.MD3)) },
                    )
                    DesignSystemCard(
                        title = "MIUIx",
                        subtitle = "Xiaomi HyperOS",
                        features = "16dp 连续圆角 · 纯净白卡 · 干脆阻尼",
                        selected = theme.designSystem == DesignSystem.MIUIX,
                        isDark = isDark,
                        isMiuixPreview = true,
                        modifier = Modifier.weight(1f),
                        onClick = { onUpdateTheme(theme.copy(designSystem = DesignSystem.MIUIX)) },
                    )
                }
            }

            // Appearance Mode card
            Surface(
                shape = style.cardShape,
                color = palette.s2,
                tonalElevation = style.cardTonalElevation,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text("外观模式", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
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
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("AMOLED 纯黑背景", style = MaterialTheme.typography.bodyMedium)
                            Text(
                                "深色模式下使用 #000000 纯黑底色",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Switch(
                            checked = theme.amoled,
                            onCheckedChange = { onUpdateTheme(theme.copy(amoled = it)) },
                        )
                    }
                    if (theme.designSystem == DesignSystem.MD3 && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        val canUseDynamic = theme.preset == "default" && theme.customHex.isNullOrBlank()
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text("动态取色（Material You）", style = MaterialTheme.typography.bodyMedium)
                                Text(
                                    if (canUseDynamic) "仅 MD3 默认预设下生效，跟随系统壁纸色调" else "当前已使用预设/自定义种子色，切回默认预设后生效",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            Switch(
                                checked = theme.dynamicColor && canUseDynamic,
                                enabled = canUseDynamic,
                                onCheckedChange = { onUpdateTheme(theme.copy(dynamicColor = it)) },
                            )
                        }
                    } else if (theme.designSystem == DesignSystem.MIUIX) {
                        HorizontalDivider(color = style.dividerColor)
                        Text(
                            "MIUIx 模式使用固定 HyperOS 语义色板，暂不启用壁纸动态取色。",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }

            // Theme Color Presets & Custom Seed Hex card
            Surface(
                shape = style.cardShape,
                color = palette.s2,
                tonalElevation = style.cardTonalElevation,
                modifier = Modifier.fillMaxWidth(),
            ) {
                var hexInput by remember(theme.customHex) { mutableStateOf(theme.customHex.orEmpty()) }
                val normalizedHex = hexInput.trim().let { raw ->
                    when {
                        raw.isEmpty() -> null
                        raw.startsWith("#") -> raw.uppercase()
                        else -> "#${raw.uppercase()}"
                    }
                }
                val isHexValid = normalizedHex == null || Regex("^#[0-9A-F]{6}$").matches(normalizedHex)

                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text("主题色板", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
                    if (theme.designSystem == DesignSystem.MIUIX) {
                        Text(
                            "MIUIx 模式优先使用系统语义色板，自定义色板将在切回 MD3 后生效。",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        THEME_PRESETS.forEach { preset ->
                            val swatch = remember(preset.seedHex) {
                                Color(McuColorScheme.parseHexOrNull(preset.seedHex) ?: 0xFF6750A4L)
                            }
                            val selected = theme.customHex == null && theme.preset == preset.id
                            FilterChip(
                                selected = selected,
                                onClick = {
                                    hexInput = ""
                                    onUpdateTheme(theme.copy(preset = preset.id, customHex = null))
                                },
                                leadingIcon = {
                                    Box(
                                        modifier = Modifier
                                            .size(14.dp)
                                            .clip(CircleShape)
                                            .background(swatch)
                                            .border(1.dp, MaterialTheme.colorScheme.outlineVariant, CircleShape),
                                    )
                                },
                                label = { Text(preset.name) },
                            )
                        }
                    }
                    HorizontalDivider(color = style.dividerColor)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        OutlinedTextField(
                            value = hexInput,
                            onValueChange = { hexInput = it },
                            label = { Text("自定义种子色（#RRGGBB）") },
                            singleLine = true,
                            isError = !isHexValid,
                            modifier = Modifier.weight(1f),
                        )
                        TextButton(
                            enabled = isHexValid,
                            onClick = { onUpdateTheme(theme.copy(customHex = normalizedHex)) },
                        ) {
                            Text("应用")
                        }
                        if (theme.customHex != null || hexInput.isNotEmpty()) {
                            TextButton(
                                onClick = {
                                    hexInput = ""
                                    onUpdateTheme(theme.copy(customHex = null))
                                },
                            ) {
                                Text("清除")
                            }
                        }
                    }
                }
            }

            // Number Palette card
            Surface(
                shape = style.cardShape,
                color = palette.s2,
                tonalElevation = style.cardTonalElevation,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text("棋盘数字配色", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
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

            // Live 4x4 Board Preview
            Surface(
                shape = style.cardShape,
                color = palette.s2,
                tonalElevation = style.cardTonalElevation,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text("棋盘实时预览", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(210.dp)
                            .clip(RoundedCornerShape(style.iconBadgeRadius))
                            .background(palette.wrapBg)
                            .padding(8.dp),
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
                            hintCellIndex = null,
                            numberPalette = theme.nums,
                            isDark = isDark,
                            scale = 1f,
                            offset = Offset.Zero,
                            reduceMotion = true,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun DesignSystemCard(
    title: String,
    subtitle: String,
    features: String,
    selected: Boolean,
    isDark: Boolean,
    isMiuixPreview: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val style = LocalUiStyle.current
    val palette = LocalAppPalette.current
    val interaction = remember { MutableInteractionSource() }

    val borderColor by animateColorAsState(
        targetValue = if (selected) MaterialTheme.colorScheme.primary else Color.Transparent,
        animationSpec = style.effectsSpec(),
        label = "dsBorder",
    )

    // Authentic miniature preview colors matching each design system
    val mockBg = when {
        isMiuixPreview && isDark -> Color(0xFF000000)
        isMiuixPreview -> Color(0xFFF7F7F7)
        isDark -> Color(0xFF141218)
        else -> Color(0xFFF2E7F0)
    }
    val mockCard = when {
        isMiuixPreview && isDark -> Color(0xFF242424)
        isMiuixPreview -> Color(0xFFFFFFFF)
        isDark -> Color(0xFF211F26)
        else -> Color(0xFFEBDAE8)
    }
    val mockAccent = when {
        isMiuixPreview && isDark -> Color(0xFF277AF7)
        isMiuixPreview -> Color(0xFF3482FF)
        isDark -> Color(0xFFD0BCFF)
        else -> Color(0xFF6750A4)
    }
    val mockCardRadius = if (isMiuixPreview) 8.dp else 12.dp
    val mockBtnRadius = if (isMiuixPreview) 6.dp else 99.dp

    Surface(
        modifier = modifier
            .adaptivePressScale(interaction)
            .clip(style.cardShape)
            .clickable(interactionSource = interaction, indication = null, onClick = onClick),
        shape = style.cardShape,
        color = palette.s2,
        tonalElevation = if (selected) style.cardTonalElevation else 0.dp,
        border = BorderStroke(
            width = if (selected) 2.dp else 1.dp,
            color = if (selected) borderColor else palette.cellBorder,
        ),
    ) {
        Column(
            modifier = Modifier.padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // Miniature live UI wireframe preview
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(92.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(mockBg)
                    .padding(8.dp),
            ) {
                Column(
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.SpaceBetween,
                ) {
                    // Mock card row
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(32.dp)
                                .clip(RoundedCornerShape(mockCardRadius))
                                .background(mockCard),
                        )
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(32.dp)
                                .clip(RoundedCornerShape(mockCardRadius))
                                .background(mockAccent.copy(alpha = 0.22f)),
                        )
                    }
                    // Mock CTA button
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(0.68f)
                            .height(14.dp)
                            .clip(RoundedCornerShape(mockBtnRadius))
                            .background(mockAccent),
                    )
                    // Mock bottom bar (floating pill for MD3 vs docked bar for MIUIx)
                    if (isMiuixPreview) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(14.dp)
                                .background(mockCard)
                                .border(0.5.dp, if (isDark) Color(0xFF393939) else Color(0xFFE0E0E0)),
                        )
                    } else {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(14.dp)
                                .padding(horizontal = 6.dp)
                                .clip(CircleShape)
                                .background(mockCard),
                        )
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.ExtraBold,
                    )
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.labelSmall,
                        color = mockAccent,
                    )
                }
                if (selected) {
                    Box(
                        modifier = Modifier
                            .size(24.dp)
                            .clip(CircleShape)
                            .background(MaterialTheme.colorScheme.primary),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Default.Check,
                            contentDescription = "已选中",
                            tint = MaterialTheme.colorScheme.onPrimary,
                            modifier = Modifier.size(14.dp),
                        )
                    }
                }
            }

            Text(
                text = features,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}
