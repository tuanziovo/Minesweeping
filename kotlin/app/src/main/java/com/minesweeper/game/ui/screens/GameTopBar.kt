package com.minesweeper.game.ui.screens

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.CenterFocusStrong
import androidx.compose.material.icons.filled.Flag
import androidx.compose.material.icons.filled.Lightbulb
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.TouchApp
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.minesweeper.game.ui.theme.ExpressiveMotion
import androidx.compose.material3.HorizontalDivider
import com.minesweeper.game.ui.theme.LocalAppPalette
import com.minesweeper.game.ui.theme.LocalUiStyle
import com.minesweeper.game.ui.theme.adaptivePressScale
import java.util.Locale
import androidx.compose.foundation.layout.heightIn

@Composable
fun GameTopBar(
    replayActive: Boolean,
    replayStepIndex: Int,
    replayStepCount: Int,
    minesRemaining: Int,
    flagCount: Int,
    seconds: Long,
    centis: Int,
    canUndo: Boolean,
    canHint: Boolean,
    isSwapMode: Boolean,
    isZoomed: Boolean,
    onBack: () -> Unit,
    onToggleMode: () -> Unit,
    onUndo: () -> Unit,
    onHint: () -> Unit,
    onResetView: () -> Unit,
    onRestart: () -> Unit,
    onOpenSettings: () -> Unit,
) {
    val palette = LocalAppPalette.current
    val style = LocalUiStyle.current
    Surface(color = palette.s1, tonalElevation = style.cardTonalElevation, shadowElevation = if (style.isMiuix) 0.dp else 1.dp) {
        Column {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 60.dp)
                .padding(horizontal = 8.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            if (replayActive) {
                IconButton(onClick = onBack, modifier = Modifier.size(38.dp)) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "返回")
                }
                Text(
                    text = "回放 · ${replayStepIndex + 1}/$replayStepCount",
                    style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.weight(1f),
                )
                if (isZoomed) {
                    FilledTonalIconButton(onClick = onResetView, modifier = Modifier.size(34.dp)) {
                        Icon(Icons.Default.CenterFocusStrong, contentDescription = "重置视图", modifier = Modifier.size(18.dp))
                    }
                }
            } else {
                Row(
                    modifier = Modifier.weight(1f),
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    HudCapsule(
                        label = "雷",
                        valueText = minesRemaining.toString(),
                        accent = palette.boom,
                        containerColor = if (minesRemaining < 0) palette.mineBg else palette.s2,
                        modifier = Modifier.weight(1f),
                    )
                    HudTimerCapsule(
                        seconds = seconds,
                        centis = centis,
                        modifier = Modifier.weight(1.45f),
                    )
                    HudCapsule(
                        label = "旗",
                        valueText = flagCount.toString(),
                        accent = palette.flag,
                        icon = Icons.Default.Flag,
                        containerColor = palette.s2,
                        modifier = Modifier.weight(1f),
                    )
                }

                Row(
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val modeBg by animateColorAsState(
                        targetValue = if (isSwapMode) palette.flaggedBg else Color.Transparent,
                        animationSpec = ExpressiveMotion.fastEffects(),
                        label = "modeBg",
                    )
                    val modeFg by animateColorAsState(
                        targetValue = if (isSwapMode) palette.flag else MaterialTheme.colorScheme.onSurface,
                        animationSpec = ExpressiveMotion.fastEffects(),
                        label = "modeFg",
                    )
                    IconButton(
                        onClick = onToggleMode,
                        modifier = Modifier
                            .size(38.dp)
                            .clip(CircleShape)
                            .background(modeBg),
                    ) {
                        Icon(
                            imageVector = if (isSwapMode) Icons.Default.Flag else Icons.Default.TouchApp,
                            contentDescription = if (isSwapMode) "当前插旗模式，点击切换" else "当前翻开模式，点击切换",
                            tint = modeFg,
                            modifier = Modifier.size(17.dp),
                        )
                    }
                    IconButton(
                        onClick = onUndo,
                        enabled = canUndo,
                        modifier = Modifier.size(38.dp),
                    ) {
                        Icon(Icons.AutoMirrored.Filled.Undo, contentDescription = "撤销", modifier = Modifier.size(17.dp))
                    }
                    IconButton(
                        onClick = onHint,
                        enabled = canHint,
                        modifier = Modifier.size(38.dp),
                    ) {
                        Icon(Icons.Default.Lightbulb, contentDescription = "提示", modifier = Modifier.size(17.dp))
                    }
                    if (isZoomed) {
                        IconButton(
                            onClick = onResetView,
                            modifier = Modifier.size(38.dp),
                        ) {
                            Icon(Icons.Default.CenterFocusStrong, contentDescription = "重置视图", modifier = Modifier.size(17.dp))
                        }
                    }
                    val restartInteraction = remember { MutableInteractionSource() }
                    FilledIconButton(
                        onClick = onRestart,
                        interactionSource = restartInteraction,
                        shape = if (style.isMiuix) RoundedCornerShape(10.dp) else CircleShape,
                        colors = IconButtonDefaults.filledIconButtonColors(
                            containerColor = MaterialTheme.colorScheme.primary,
                            contentColor = MaterialTheme.colorScheme.onPrimary,
                        ),
                        modifier = Modifier
                            .size(34.dp)
                            .adaptivePressScale(restartInteraction),
                    ) {
                        Icon(Icons.Default.Refresh, contentDescription = "重开", modifier = Modifier.size(17.dp))
                    }
                    IconButton(
                        onClick = onOpenSettings,
                        modifier = Modifier.size(38.dp),
                    ) {
                        Icon(Icons.Default.Settings, contentDescription = "设置", modifier = Modifier.size(17.dp))
                    }
                }
            }
        }
            if (style.isMiuix) {
                HorizontalDivider(color = style.dividerColor, thickness = 0.5.dp)
            }
        }
    }
}

@Composable
private fun HudCapsule(
    label: String,
    valueText: String,
    accent: Color,
    containerColor: Color,
    icon: ImageVector? = null,
    modifier: Modifier = Modifier,
) {
    val style = LocalUiStyle.current
    Column(
        modifier = modifier
            .clip(style.hudCapsuleShape)
            .background(containerColor)
            .padding(horizontal = 4.dp, vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
            if (icon != null) {
                Icon(icon, contentDescription = null, tint = accent, modifier = Modifier.size(11.dp))
            }
            Text(
                text = valueText,
                style = MaterialTheme.typography.titleSmall.copy(fontFeatureSettings = "tnum"),
                fontWeight = FontWeight.ExtraBold,
                color = accent,
            )
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun HudTimerCapsule(
    seconds: Long,
    centis: Int,
    modifier: Modifier = Modifier,
) {
    val style = LocalUiStyle.current
    val csText = if (seconds > 0 || centis > 0) String.format(Locale.ROOT, ".%02d", centis) else ""
    Column(
        modifier = modifier
            .clip(style.hudCapsuleShape)
            .background(MaterialTheme.colorScheme.secondaryContainer.copy(alpha = 0.72f))
            .padding(horizontal = 4.dp, vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = buildAnnotatedString {
                withStyle(
                    SpanStyle(
                        fontWeight = FontWeight.ExtraBold,
                        fontSize = 14.sp,
                        color = MaterialTheme.colorScheme.onSecondaryContainer,
                    ),
                ) {
                    append(seconds.toString())
                }
                if (csText.isNotEmpty()) {
                    withStyle(
                        SpanStyle(
                            fontWeight = FontWeight.Bold,
                            fontSize = 10.sp,
                            color = MaterialTheme.colorScheme.onSecondaryContainer.copy(alpha = 0.75f),
                        ),
                    ) {
                        append(csText)
                    }
                }
            },
            style = MaterialTheme.typography.titleSmall.copy(fontFeatureSettings = "tnum"),
        )
        Text(
            text = "用时",
            style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp),
            color = MaterialTheme.colorScheme.onSecondaryContainer.copy(alpha = 0.75f),
        )
    }
}
