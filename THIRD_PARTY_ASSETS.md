# 第三方资源与授权登记（THIRD_PARTY_ASSETS.md）

本文件逐条记录 3.0 版本随包打包或构建期引入的字体、音频、美术、题库与开源依赖授权信息，确保符合 Google Play 及国内应用商店上架合规要求。

> **获取脚本**：联网环境运行 `bash scripts/fetch_github_assets.sh` 可自动拉取下方已核验的 GitHub 开源/CC0 字体与音效源，并在打包前运行 `python3 scripts/audit_assets.py --strict-media` 做全量校验。

## 1. 字体资源（`android/app/src/main/assets/fonts/`）

| 文件名 | 目标体量 | GitHub 来源 / 发行版 | 许可证 | 用途 | 状态 |
|---|---:|---|---|---|---|
| `noto_sc_regular.ttf` | ≈ 2.2 MB | [notofonts/noto-cjk](https://github.com/notofonts/noto-cjk/releases) (`Sans2.004/08_NotoSansCJKsc.zip`, 经 `pyftsubset` 裁剪) | SIL OFL 1.1 | 全局 UI 常规字重 | 待执行脚本填充 |
| `noto_sc_bold.ttf` | ≈ 2.3 MB | [notofonts/noto-cjk](https://github.com/notofonts/noto-cjk/releases) (`Sans2.004/08_NotoSansCJKsc.zip`, 经 `pyftsubset` 裁剪) | SIL OFL 1.1 | 标题 / 按钮 / 强调字重 | 待执行脚本填充 |
| `num_mono_bold.ttf` | ≈ 1.0 MB | [JetBrains/JetBrainsMono](https://github.com/JetBrains/JetBrainsMono/releases) (`v2.304/JetBrainsMono-2.304.zip`, `JetBrainsMono-Bold.ttf`) | SIL OFL 1.1 | 棋盘数字 1–8、计时器、3BV | 待执行脚本填充 |

运行时回退策略：内置字体优先 → Android `/system/fonts/` 系统字体兜底 → egui 默认字体。

## 2. 音频资源（`android/app/src/main/assets/audio/`）

| 类别 | 文件 / 数量 | 规格 | GitHub 来源 | 许可证 | 状态 |
|---|---|---|---|---|---|
| 音效包（主参考） | `mechanical/` 等 4 套，每套 14 个 OGG | 44.1 kHz 单声道 Vorbis，去首尾静音，-14 LUFS | [Calinou/kenney-ui-audio](https://github.com/Calinou/kenney-ui-audio)（Kenney UI Audio 包）；其余包可搭配 Kenney Impact / Interface Sounds 目录 [TMHSDigital/Free-Game-Dev-Assets](https://github.com/TMHSDigital/Free-Game-Dev-Assets/blob/main/catalog/audio/kenney-impact-sounds.md) | CC0 1.0 Universal | 待执行脚本填充 |
| 环境音 × 2 | `bgm/rain_loop.opus`, `bgm/minimal_piano.opus` | 64 kbps 单声道 Opus，90–120 s 无缝循环 | 参考 [remvze/moodist](https://github.com/remvze/moodist)（**注意**：该仓库混用 CC0 与 Pixabay 许可，正式上架前仅挑选 CC0 单曲并留存凭证） | CC0 1.0（筛选后） | 待筛选并转码 |

14 个音效文件与 13 个 `SoundEvent` 映射：`Reveal` 按 `count <= 1` / `count > 1` 拆分为 `reveal_single.ogg` 与 `reveal_chord.ogg`，其余 12 个事件一一对应（`flag.ogg`, `unflag.ogg`, `undo.ogg`, `question.ogg`, `deny.ogg`, `hint.ogg`, `new_game.ogg`, `explode.ogg`, `win.ogg`, `tap.ogg`, `select.ogg`, `unlock.ogg`）。

## 3. 美术资源（`android/app/src/main/assets/art/` & `docs/patterns/`）

| 类别 | 目录 / 数量 | 规格 | 来源 | 许可证 | 状态 |
|---|---|---|---|---|---|
| 背景微纹理 × 6 | `art/textures/*.webp` | WebP，4%–10% 低对比叠加，≈ 2.5 MB | 自制 / CC0 | CC0 / 自有版权 | 待填充二进制 |
| 棋盘皮肤 × 4 | `art/skins/{metal,bomb,buoy,neon}/*.webp` | 128×128 透明 WebP，≈ 2.0 MB | 自制 / CC0 | CC0 / 自有版权 | 待填充二进制 |
| 成就/章节勋章 × 36 | `art/badges/*.webp` | 192×192 WebP，按页懒加载 + LRU，≈ 2.5 MB | 自制 / CC0 | CC0 / 自有版权 | 待填充二进制 |
| 定式速查图解卡 | `docs/patterns/*.webp` | 720px 宽 WebP，≈ 1.2 MB | 自制 | 自有版权 | 待填充二进制 |

## 4. 题库与本地化（`android/app/src/main/assets/puzzles/` & `i18n/`）

| 文件 | 内容 | 来源 | 许可证 | 状态 |
|---|---|---|---|---|
| `puzzles/campaign.json` | 5 章 × 50 关战役配置 | 自制 | 自有版权 | 已随包提供 |
| `puzzles/achievements.json` | 6 类 × 36 项成就配置 | 自制 | 自有版权 | 已随包提供 |
| `puzzles/tutorial_15.json` | 15 关交互式定式学堂 | 自制 | 自有版权 | 已随包提供 |
| `puzzles/endgames_1000.json` | 1,000 道无猜残局库（由 `examples/gen_puzzles.rs` 生成并二次验证） | 算法生成 | 自有版权 | 待 CI 生成并提交 |
| `i18n/{zh-CN,zh-TW,en,ja}.json` | 四语种界面文案包 | 自制 | 自有版权 | 已随包提供 |

## 5. 核心开源代码依赖

| Crate / 库 | 许可证 | 用途 |
|---|---|---|
| `eframe` / `egui` 0.29 | MIT / Apache-2.0 | UI 与 OpenGL ES 渲染 |
| `serde` / `serde_json` 1.0 | MIT / Apache-2.0 | 存档与题库/i18n 序列化 |
| `rand` 0.8 | MIT / Apache-2.0 | 棋盘与随机种子生成 |
| `chrono` 0.4 | MIT / Apache-2.0 | 每日挑战与回放时间戳 |
| `earcutr` 0.5 | ISC | SVG 多边形三角剖分 |
| `android-activity` 0.6 / `winit` 0.30 | MIT / Apache-2.0 | Android NativeActivity 桥接 |
| `jni` 0.21 / `ndk-context` 0.1 | MIT / Apache-2.0 | Java / Rust JNI 互操作 |
