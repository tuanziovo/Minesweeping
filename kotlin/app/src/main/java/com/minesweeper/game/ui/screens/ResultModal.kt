package com.minesweeper.game.ui.screens

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.EmojiEvents
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.minesweeper.game.core.formatMs
import com.minesweeper.game.ui.theme.LocalAppPalette
import com.minesweeper.game.ui.theme.LocalUiStyle
import kotlinx.coroutines.launch
import java.util.Locale
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll

@Composable
fun ResultModal(
    win: Boolean,
    newRecord: Boolean,
    recorded: Boolean,
    difficultyLabel: String,
    timeMs: Long,
    bv3: Int,
    bv3PerSec: Double,
    ioe: Double,
    canUndo: Boolean,
    hasReplay: Boolean,
    reduceMotion: Boolean,
    unlockedAchievementNames: List<String> = emptyList(),
    onDismiss: () -> Unit,
    onUndo: () -> Unit,
    onWatchReplay: () -> Unit,
    onRestart: () -> Unit,
    onHome: () -> Unit,
) {
    val palette = LocalAppPalette.current
    val style = LocalUiStyle.current
    val scaleAnim = remember { Animatable(if (reduceMotion) 1f else 0.88f) }
    val alphaAnim = remember { Animatable(if (reduceMotion) 1f else 0f) }
    val iconScale = remember { Animatable(if (reduceMotion) 1f else 0.45f) }

    LaunchedEffect(Unit) {
        if (!reduceMotion) {
            launch { scaleAnim.animateTo(1f, style.spatialSpec()) }
            launch { alphaAnim.animateTo(1f, style.effectsSpec()) }
            launch { iconScale.animateTo(1f, style.fastSpatialSpec()) }
        }
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth(0.92f)
                .graphicsLayer {
                    scaleX = scaleAnim.value
                    scaleY = scaleAnim.value
                    alpha = alphaAnim.value
                },
            shape = style.modalShape,
            color = palette.s1,
            tonalElevation = if (style.isMiuix) 0.dp else 8.dp,
            shadowElevation = if (style.isMiuix) 2.dp else 6.dp,
        ) {
            Column(
                modifier = Modifier
                    .heightIn(max = 560.dp)
                    .verticalScroll(rememberScrollState())
                    .padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(76.dp)
                        .graphicsLayer {
                            scaleX = iconScale.value
                            scaleY = iconScale.value
                        }
                        .clip(style.iconBadgeShape)
                        .background(if (win) MaterialTheme.colorScheme.primaryContainer else palette.mineBg),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = if (win) Icons.Default.EmojiEvents else Icons.Default.Warning,
                        contentDescription = null,
                        tint = if (win) MaterialTheme.colorScheme.onPrimaryContainer else palette.mineFg,
                        modifier = Modifier.size(40.dp),
                    )
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = difficultyLabel,
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        if (newRecord) {
                            Box(
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(MaterialTheme.colorScheme.tertiaryContainer)
                                    .padding(horizontal = 10.dp, vertical = 3.dp),
                            ) {
                                Text(
                                    text = "新纪录",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onTertiaryContainer,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                        }
                    }
                    Text(
                        text = formatMs(timeMs),
                        style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                        fontWeight = FontWeight.ExtraBold,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }

                Text(
                    text = if (win) "挑战成功！" else "踩雷了",
                    style = MaterialTheme.typography.headlineMedium.copy(fontSize = 30.sp),
                    fontWeight = FontWeight.ExtraBold,
                )

                if (!recorded) {
                    Text(
                        text = "本局使用了撤销或提示，不计入正式成绩",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }

                if (unlockedAchievementNames.isNotEmpty()) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .background(MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.72f))
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                    ) {
                        Text(
                            text = "解锁成就：" + unlockedAchievementNames.joinToString("、"),
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onPrimaryContainer,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }

                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    ResultStatCard("用时", formatMs(timeMs), Modifier.weight(1f))
                    ResultStatCard("3BV", bv3.toString(), Modifier.weight(1f))
                }
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    ResultStatCard("3BV/s", String.format(Locale.ROOT, "%.2f", bv3PerSec), Modifier.weight(1f))
                    ResultStatCard("IOE", String.format(Locale.ROOT, "%.2f", ioe), Modifier.weight(1f))
                }

                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        onClick = onRestart,
                        modifier = Modifier.fillMaxWidth().height(50.dp),
                        shape = style.buttonShape,
                    ) {
                        Text("再来一局", fontWeight = FontWeight.Bold)
                    }
                    if (!win && canUndo) {
                        FilledTonalButton(
                            onClick = onUndo,
                            modifier = Modifier.fillMaxWidth().height(46.dp),
                            shape = style.buttonShape,
                        ) {
                            Text("撤销最后一步")
                        }
                    }
                    if (hasReplay) {
                        FilledTonalButton(
                            onClick = onWatchReplay,
                            modifier = Modifier.fillMaxWidth().height(46.dp),
                            shape = style.buttonShape,
                        ) {
                            Text("查看回放")
                        }
                    }
                    OutlinedButton(
                        onClick = onHome,
                        modifier = Modifier.fillMaxWidth().height(46.dp),
                        shape = style.buttonShape,
                    ) {
                        Text("主页")
                    }
                    TextButton(
                        onClick = onDismiss,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("关闭")
                    }
                }
            }
        }
    }
}

@Composable
private fun ResultStatCard(label: String, value: String, modifier: Modifier = Modifier) {
    val palette = LocalAppPalette.current
    val style = LocalUiStyle.current
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(if (style.isMiuix) 12.dp else 20.dp))
            .background(palette.s2)
            .padding(vertical = 12.dp, horizontal = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(modifier = Modifier.height(3.dp))
        Text(
            text = value,
            style = MaterialTheme.typography.titleLarge.copy(fontFeatureSettings = "tnum", fontSize = 20.sp),
            fontWeight = FontWeight.ExtraBold,
        )
    }
}
