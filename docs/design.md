# 原生版与网页版的实现对照

原生版界面按网页版逐项对照实现：布局、颜色、动画参数都从 `web/index.html` 的 CSS 和 Canvas 代码翻译过来，不靠目测调。改界面前先来这份文档核对两边的对应关系和参数取值。

源码位置：`src/ui/{theme,svg,renderer,md3,ui_pages}.rs`。

## 1. 页面架构同构

网页版是整屏 overlay + 居中面板，不是弹窗。Rust 端一律 `ctx.layer_painter` 自绘：

| 网页版 | 实现 |
|---|---|
| `#home` / `#sub` | 整屏铺满，`max-width:560px` 居中 |
| `#settings-overlay` | 居中面板 560px，头部自绘，无标题栏 |
| `#modal` | 居中 420px，图标 72×72 r24，2 列统计卡 |

`egui::Window` 自带的边框/标题栏/阴影与网页版差异大，故弃用。

## 2. 图标：SVG 路径

31 个内联 Material Symbols，`d` 字符串与 `web/index.html` 逐字符一致。
`svg.rs` 支持 `M L H V C S Q T A Z` 及相对指令，椭圆弧按 SVG F.6.5 实现，贝塞尔自适应扁平化。

epaint 自带填充是扇形三角化，凹多边形 + 带洞路径会画错，因此用 `earcutr` 自行三角化，
按 nonzero 规则以环的包含关系分层、绕向配对决定镂空。

## 3. 棋盘 `drawCellBase` 参数

| 参数 | 取值 |
|---|---|
| 格子圆角 | `clamp(round(0.22*cs), 2, 10)` |
| 数字字号 / 基线 / 字重 | `max(5, round(0.56*cs))` / 下移 `0.05*fontPx` / 800 |
| 未翻开阴影 | `rgba(0,0,0,.09)`，下移 1px；1px 描边内缩 0.5 |
| 旗帜 / 地雷 | `FLAG_POLY` 10 点单位坐标 `0.6*cs`；8 射线 + 主圆 r5.8 + 高光椭圆 |
| 翻开动画 | 0.26s，缩放 0.62→1.06→1 |
| 插旗 / 拔旗 | 0.18s 缩放 0→1.18→1 旋转 -35°→7°→0；拔旗 0.12s 0.84→1.045→1 |
| 爆炸 / 地雷显现 | 0.35s 1→1.25→0.96→1；0.12s alpha 0.45→1 |

## 4. 主题

`theme.rs` 完整复刻网页版 `buildThemeTokens()`：从 HEX 主色派生 HSL 色阶
（`p / pc / sc / tc / bg / s0..s4 / onv / out …`），任意自定义主色下两版配色一致。

已修正旧版两处偏差：经典数字色板 `#1E64D8` → `#1565C0`；关键帧误用 ease-out → 线性插值。

## 5. 颜色混合

网页版大量使用 `color-mix(in srgb, A P%, B)`，Rust 端对应
`theme::mix_color(a, b, p)` / `mix_opaque(a, b, p)`，逐处替换而非近似。
