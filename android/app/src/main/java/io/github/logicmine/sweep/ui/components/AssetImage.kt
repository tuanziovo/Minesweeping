package io.github.logicmine.sweep.ui.components

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext

/**
 * 直接用 Android 原生 BitmapFactory 解码 assets/ 下的 .webp 资源，
 * 无需在 Cargo.toml 中引入额外 Rust 图片解码依赖即可盘活：
 * - art/badges/*.webp (36 枚成就徽章)
 * - docs/patterns/*.webp (15 张定式图解)
 * - art/textures/*.webp (6 张棋盘底纹)
 * - art/skins/*/*.webp (12 张棋盘皮肤)
 */
@Composable
fun AssetWebpImage(
    assetPath: String,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    contentScale: ContentScale = ContentScale.Fit,
) {
    val context = LocalContext.current
    val bitmap = remember(assetPath) {
        runCatching {
            context.assets.open(assetPath).use { stream ->
                BitmapFactory.decodeStream(stream)?.asImageBitmap()
            }
        }.getOrNull()
    }
    if (bitmap != null) {
        Image(
            bitmap = bitmap,
            contentDescription = contentDescription,
            modifier = modifier,
            contentScale = contentScale,
        )
    }
}
