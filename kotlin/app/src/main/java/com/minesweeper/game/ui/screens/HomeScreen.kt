package com.minesweeper.game.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.material.icons.filled.BarChart
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.EmojiEvents
import androidx.compose.material.icons.filled.Flag
import androidx.compose.material.icons.filled.GridOn
import androidx.compose.material.icons.filled.Palette
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Psychology
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Today
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.minesweeper.game.core.Difficulty
import com.minesweeper.game.core.GameMode
import com.minesweeper.game.core.formatMs
import com.minesweeper.game.ui.navigation.Routes
import com.minesweeper.game.ui.state.AppUiState
import com.minesweeper.game.ui.theme.ExpressiveMotion
import com.minesweeper.game.ui.theme.LocalAppPalette
import com.minesweeper.game.ui.theme.LocalUiStyle
import com.minesweeper.game.ui.theme.adaptivePressScale
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.LaunchedEffect

private data class HomeModeItem(
    val icon: ImageVector,
    val title: String,
    val subtitle: String,
    val featured: Boolean = false,
    val accentBg: Color? = null,
    val accentFg: Color? = null,
    val onClick: () -> Unit,
)

@Composable
fun HomeScreen(
    uiState: AppUiState,
    onStartGame: (Difficulty, GameMode) -> Unit,
    onContinue: () -> Unit,
    onDaily: () -> Unit,
    onNavigate: (String) -> Unit,
    onClearStatusMessage: () -> Unit = {},
) {
    val palette = LocalAppPalette.current
    val style = LocalUiStyle.current
    val snackbarHostState = remember { SnackbarHostState() }
    LaunchedEffect(uiState.statusMessage) {
        uiState.statusMessage?.let { msg ->
            onClearStatusMessage()
            snackbarHostState.showSnackbar(msg)
        }
    }
    val initialDiff = when (uiState.settings.difficulty) {
        Difficulty.EASY, Difficulty.MEDIUM, Difficulty.HARD -> uiState.settings.difficulty
        else -> Difficulty.MEDIUM
    }
    var selectedDiff by rememberSaveable(uiState.settings.difficulty) { mutableStateOf(initialDiff) }

    val (diffHint, bestKey) = when (selectedDiff) {
        Difficulty.EASY -> "9 × 9 · 10 雷" to "easy"
        Difficulty.MEDIUM -> "16 × 16 · 40 雷" to "medium"
        Difficulty.HARD -> "16 × 30 · 99 雷" to "hard"
        else -> "${uiState.settings.customRows} × ${uiState.settings.customCols} · ${uiState.settings.customMines} 雷" to null
    }
    val bestTrad = bestKey?.let { uiState.meta.best[it] }?.let { formatMs(it) }
    val bestNg = bestKey?.let { uiState.meta.bestNg[it] }?.let { formatMs(it) }

    val modes = listOf(
        HomeModeItem(
            icon = Icons.Default.GridOn,
            title = "传统模式",
            subtitle = bestTrad?.let { "最佳 $it" } ?: "经典随机布雷",
            onClick = { onStartGame(selectedDiff, GameMode.TRADITIONAL) },
        ),
        HomeModeItem(
            icon = Icons.Default.Psychology,
            title = "无猜模式",
            subtitle = bestNg?.let { "最佳 $it" } ?: "纯逻辑可解",
            featured = true,
            accentBg = MaterialTheme.colorScheme.primaryContainer,
            accentFg = MaterialTheme.colorScheme.onPrimaryContainer,
            onClick = { onStartGame(selectedDiff, GameMode.NO_GUESS) },
        ),
        HomeModeItem(
            icon = Icons.Default.Today,
            title = "每日挑战",
            subtitle = "每日固定无猜局",
            accentBg = MaterialTheme.colorScheme.tertiaryContainer,
            accentFg = MaterialTheme.colorScheme.onTertiaryContainer,
            onClick = onDaily,
        ),
        HomeModeItem(
            icon = Icons.Default.Flag,
            title = "战役模式",
            subtitle = "已通关 ${uiState.meta.camp} 关",
            onClick = { onNavigate(Routes.CAMPAIGN) },
        ),
        HomeModeItem(
            icon = Icons.Default.Tune,
            title = "自定义棋盘",
            subtitle = "${uiState.settings.customRows} × ${uiState.settings.customCols} · ${uiState.settings.customMines} 雷",
            onClick = { onStartGame(Difficulty.CUSTOM, uiState.settings.mode) },
        ),
    )

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bg)
            .systemBarsPadding(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(
                    start = 16.dp,
                    end = 16.dp,
                    top = 18.dp,
                    bottom = if (style.floatingBottomBar) 96.dp else 80.dp,
                ),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            // Adaptive Brand Header
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(if (style.isMiuix) 48.dp else 52.dp)
                        .clip(style.iconBadgeShape)
                        .background(MaterialTheme.colorScheme.primaryContainer),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Default.Flag,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onPrimaryContainer,
                        modifier = Modifier.size(24.dp),
                    )
                }
                Column {
                    Text(
                        text = "扫雷",
                        style = MaterialTheme.typography.displaySmall,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    Text(
                        text = style.tagline,
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
            }

            if (uiState.hasSavedGame) {
                val continueInteraction = remember { MutableInteractionSource() }
                Button(
                    onClick = onContinue,
                    interactionSource = continueInteraction,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(54.dp)
                        .adaptivePressScale(continueInteraction),
                    shape = style.buttonShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MaterialTheme.colorScheme.primary,
                        contentColor = MaterialTheme.colorScheme.onPrimary,
                    ),
                ) {
                    Icon(Icons.Default.PlayArrow, contentDescription = null, modifier = Modifier.size(22.dp))
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = "继续上次对局",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }

            // Difficulty section (MD3 Connected Button Group vs MIUIx sleek segmented control)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 4.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "难度",
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Surface(
                        shape = style.hudCapsuleShape,
                        color = if (style.isMiuix) palette.s3 else palette.s2,
                    ) {
                        Text(
                            text = diffHint,
                            style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                        )
                    }
                }

                AdaptiveDifficultyGroup(
                    options = listOf(
                        Difficulty.EASY to "简单",
                        Difficulty.MEDIUM to "中等",
                        Difficulty.HARD to "困难",
                    ),
                    selected = selectedDiff,
                    onSelect = { selectedDiff = it },
                )
            }

            Text(
                text = "玩法",
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(start = 4.dp, top = 2.dp),
            )

            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                var i = 0
                while (i < modes.size) {
                    val left = modes[i]
                    val right = modes.getOrNull(i + 1)
                    if (right != null) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            ModeCard(left, Modifier.weight(1f))
                            ModeCard(right, Modifier.weight(1f))
                        }
                    } else {
                        ModeCard(left, Modifier.fillMaxWidth())
                    }
                    i += 2
                }
            }
        }

        // Bottom Navigation: Floating Capsule (MD3 Expressive) vs Full-width Hairline Dock (MIUIx / HyperOS)
        if (style.floatingBottomBar) {
            Surface(
                color = palette.s2,
                shape = CircleShape,
                tonalElevation = 4.dp,
                shadowElevation = 4.dp,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(horizontal = 16.dp, vertical = 14.dp)
                    .fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 8.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    HomeNavTab(Icons.Default.BarChart, "战绩") { onNavigate(Routes.STATS) }
                    HomeNavTab(Icons.Default.EmojiEvents, "成就") { onNavigate(Routes.ACHIEVEMENTS) }
                    HomeNavTab(Icons.Default.Palette, "风格") { onNavigate(Routes.THEME) }
                    HomeNavTab(Icons.Default.Settings, "设置") { onNavigate(Routes.SETTINGS) }
                }
            }
        } else {
            SnackbarHost(
            hostState = snackbarHostState,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 84.dp, start = 16.dp, end = 16.dp),
        )
        Surface(
                color = palette.s1,
                tonalElevation = 0.dp,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth(),
            ) {
                Column {
                    HorizontalDivider(color = style.dividerColor, thickness = 0.5.dp)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 8.dp, vertical = 8.dp),
                        horizontalArrangement = Arrangement.SpaceEvenly,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        HomeNavTab(Icons.Default.BarChart, "战绩") { onNavigate(Routes.STATS) }
                        HomeNavTab(Icons.Default.EmojiEvents, "成就") { onNavigate(Routes.ACHIEVEMENTS) }
                        HomeNavTab(Icons.Default.Palette, "风格") { onNavigate(Routes.THEME) }
                        HomeNavTab(Icons.Default.Settings, "设置") { onNavigate(Routes.SETTINGS) }
                    }
                }
            }
        }
    }
}

@Composable
private fun AdaptiveDifficultyGroup(
    options: List<Pair<Difficulty, String>>,
    selected: Difficulty,
    onSelect: (Difficulty) -> Unit,
) {
    val palette = LocalAppPalette.current
    val style = LocalUiStyle.current
    val containerMod = if (style.isMiuix) {
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(style.segmentOuterRadius))
            .background(palette.s3)
            .padding(3.dp)
    } else {
        Modifier.fillMaxWidth()
    }

    Row(
        modifier = containerMod,
        horizontalArrangement = Arrangement.spacedBy(style.segmentGap),
    ) {
        options.forEachIndexed { index, (diff, label) ->
            val active = selected == diff
            val interaction = remember { MutableInteractionSource() }
            val startRadius by animateDpAsState(
                targetValue = when {
                    style.isMiuix -> if (active) style.segmentInnerRadius else 0.dp
                    active || index == 0 -> style.segmentOuterRadius
                    else -> style.segmentInnerRadius
                },
                animationSpec = style.fastSpatialSpec(),
                label = "segStart",
            )
            val endRadius by animateDpAsState(
                targetValue = when {
                    style.isMiuix -> if (active) style.segmentInnerRadius else 0.dp
                    active || index == options.lastIndex -> style.segmentOuterRadius
                    else -> style.segmentInnerRadius
                },
                animationSpec = style.fastSpatialSpec(),
                label = "segEnd",
            )
            val bgColor by animateColorAsState(
                targetValue = when {
                    style.isMiuix && active -> palette.s1
                    style.isMiuix -> Color.Transparent
                    active -> MaterialTheme.colorScheme.secondaryContainer
                    else -> palette.s2
                },
                animationSpec = style.effectsSpec(),
                label = "segBg",
            )
            val fgColor by animateColorAsState(
                targetValue = when {
                    style.isMiuix && active -> MaterialTheme.colorScheme.primary
                    active -> MaterialTheme.colorScheme.onSecondaryContainer
                    else -> MaterialTheme.colorScheme.onSurfaceVariant
                },
                animationSpec = style.effectsSpec(),
                label = "segFg",
            )
            val shape = RoundedCornerShape(
                topStart = startRadius,
                bottomStart = startRadius,
                topEnd = endRadius,
                bottomEnd = endRadius,
            )

            Row(
                modifier = Modifier
                    .weight(1f)
                    .height(if (style.isMiuix) 42.dp else 48.dp)
                    .adaptivePressScale(interaction)
                    .clip(shape)
                    .background(bgColor)
                    .clickable(interactionSource = interaction, indication = null) { onSelect(diff) },
                horizontalArrangement = Arrangement.Center,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                AnimatedVisibility(
                    visible = active && !style.isMiuix,
                    enter = fadeIn(ExpressiveMotion.fastEffects()) + expandHorizontally(ExpressiveMotion.sizeDefaultSpatial()),
                    exit = fadeOut(ExpressiveMotion.fastEffects()) + shrinkHorizontally(ExpressiveMotion.sizeDefaultSpatial()),
                ) {
                    Row {
                        Icon(
                            imageVector = Icons.Default.Check,
                            contentDescription = null,
                            tint = fgColor,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(modifier = Modifier.width(4.dp))
                    }
                }
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                    color = fgColor,
                )
            }
        }
    }
}

@Composable
private fun ModeCard(
    item: HomeModeItem,
    modifier: Modifier = Modifier,
) {
    val palette = LocalAppPalette.current
    val style = LocalUiStyle.current
    val interaction = remember { MutableInteractionSource() }
    val cardBg = if (!style.isMiuix && item.featured) palette.s3 else palette.s2
    val iconBg = item.accentBg ?: MaterialTheme.colorScheme.secondaryContainer
    val iconFg = item.accentFg ?: MaterialTheme.colorScheme.onSecondaryContainer

    Surface(
        modifier = modifier.adaptivePressScale(interaction),
        shape = style.cardShape,
        color = cardBg,
        tonalElevation = if (item.featured) style.cardTonalElevation else 0.dp,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(interactionSource = interaction, indication = null, onClick = item.onClick)
                .padding(horizontal = 14.dp, vertical = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(style.iconBadgeShape)
                    .background(iconBg),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = item.icon,
                    contentDescription = null,
                    tint = iconFg,
                    modifier = Modifier.size(22.dp),
                )
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = item.title,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Bold,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = item.subtitle,
                    style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
private fun HomeNavTab(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
) {
    val style = LocalUiStyle.current
    val interaction = remember { MutableInteractionSource() }
    Column(
        modifier = Modifier
            .adaptivePressScale(interaction)
            .clip(if (style.isMiuix) RoundedCornerShape(10.dp) else CircleShape)
            .clickable(interactionSource = interaction, indication = null, onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Box(
            modifier = Modifier
                .width(52.dp)
                .height(28.dp)
                .clip(CircleShape)
                .background(
                    if (style.isMiuix) Color.Transparent
                    else MaterialTheme.colorScheme.secondaryContainer.copy(alpha = 0.65f),
                ),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = if (style.isMiuix) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSecondaryContainer,
                modifier = Modifier.size(if (style.isMiuix) 20.dp else 18.dp),
            )
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.SemiBold,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
