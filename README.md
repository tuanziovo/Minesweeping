# Minesweeping · 扫雷

Material Design 3 风格扫雷，**双版本并行**：

| 版本 | 技术栈 | 入口 |
|---|---|---|
| 🌐 网页版 | HTML / Canvas / 原生 JS | `index.html` → [在线试玩](https://tuanziovo.github.io/Minesweeping/) |
| 📱 Android 原生版 | **Rust + egui + OpenGL ES**（零 WebView） | `src/` + `android/` → [下载 APK](#-下载-apk) |

两个版本功能对齐、玩法一致，数据各自独立存储（网页版用 localStorage，原生版用应用私有目录）。

---

## ✨ 功能特性

- **难度**：简单 9×9 / 中等 16×16 / 困难 16×30 / 自定义 5–100 / 屏幕自适应
- **模式**：传统模式、无猜模式（求解器生成）、每日挑战（日期种子）、战役闯关（8 关递进）
- **交互**：移动端点按翻开 / 长按插旗 / 双指缩放 / 拖拽平移；桌面端左右中键快开 + 全键盘操作
- **统计**：3BV、3BV/s、IOE、最佳成绩、胜率、10 项成就系统
- **辅助**：50 步撤销、智能提示、对局录制与 0.5×–4× 倍速回放播放器
- **主题**：12 套预设配色 + 自定义 HEX 主色、跟随系统 / 浅色 / 深色、OLED 纯黑、经典 / 色盲友好 / 高对比数字配色

---

## 🎯 视觉等价：Rust 版如何做到与网页版一致

原生版不是“照着功能重写一个差不多的界面”，而是把网页版的 CSS 与 Canvas
绘制逻辑逐项翻译成 Rust，目标是一像素不差。关键差异点与处理方式：

### 1. 页面架构同构，不用小弹窗

网页版是「整屏 overlay + 居中面板」而不是弹窗：

| 网页版 | 旧错误的做法 | 现在 |
|---|---|---|
| `#home` / `#sub` | `egui::Window` 小窗 + 系统标题栏 | 整屏铺满，`max-width:560px` 居中 |
| `#settings-overlay` | `egui::Window` | 居中面板 560px，头部自绘，无标题栏 |
| `#modal` | `Window` + `ui.label` 堆文字 | 居中 420px，图标 72×72 r24，2 列统计卡 |

`egui::Window` 会带上与网页版完全不同的边框、标题栏、阴影和内边距，
这就是“看着不像”的首因。现在全部改为 `ctx.layer_painter` 自绘。

### 2. 图标：真 SVG 路径，不用 emoji

网页版用 31 个内联 SVG（Material Symbols）。旧版用 `📊 🏆 🎨 ⚙ 💣` emoji，
字形、字重、对齐全部不可控。

`svg.rs` 直接解析 SVG path 的 `d` 字符串（与 `index.html` **逐字符一致**）：

- 支持 `M L H V C S Q T A Z`，绝对与相对指令
- 椭圆弧按 SVG 规范 F.6.5 实现
- 贝塞尔自适应扁平化
- 关键点：**epaint 自带的路径填充是扇形三角化**（`add_triangle(idx, idx+i-1, idx+i)`），
  对调色板、奖杯、齿轮这类**凹多边形 + 带洞**路径会渲染错误，
  因此引入 `earcutr` 自行三角化，并按 SVG nonzero 规则通过环的包含关系分层、
  绕向配对决定洞的镂空。

### 3. 棋盘：`drawCellBase` 逐参数对齐

| 参数 | 网页版 | Rust |
|---|---|---|
| 格子圆角 | `clamp(round(0.22*cs), 2, 10)` | 同 |
| 数字字号 | `max(5, round(0.56*cs))` | 同 |
| 未翻开阴影 | `rgba(0,0,0,.09)` 下移 1px | 同 |
| 未翻开描边 | 1px，内缩 0.5 | 同 |
| 数字基线 | 偏下 `0.05*fontPx` | 同 |
| 数字字重 | 800 | 同 |
| 旗帜 | `FLAG_POLY` 10 点单位坐标，`0.6*cs` | 同 |
| 地雷 | 8 射线 + 主圆 r5.8 + 高光椭圆 | 同 |
| 翻开动画 | `0.26s` 缩放 `0.62→1.06→1` | 同（线性插值） |
| 插旗动画 | `0.18s` 缩放 `0→1.18→1` 旋转 `-35°→7°→0` | 同 |
| 拔旗动画 | `0.12s` 缩放 `0.84→1.045→1` | 同 |
| 爆炸动画 | `0.35s` 缩放 `1→1.25→0.96→1` | 同 |
| 地雷显现 | `0.12s` alpha `0.45→1` | 同 |

### 4. 主题：`buildThemeTokens` 算法级复刻

网页版的主色不是简单赋值，而是从 HEX 主色派生整套 HSL 色阶（`p / pc / sc / tc /
bg / s0..s4 / onv / out …`）。`theme.rs` 把这个函数完整翻译，因此**任意自定义
HEX 主色**下两版配色一致。

同时修正了旧版两处错误：

- 经典数字色板 `#1E64D8` → 正确值 `#1565C0`
- 关键帧插值误用 ease-out → 网页版是**线性插值**

### 5. 颜色混合语义

网页版大量用 `color-mix(in srgb, A P%, B)`。Rust 端提供
`theme::mix_color(a, b, p)` / `mix_opaque(a, b, p)` 两个函数，语义与 CSS 一致，
逐处替换而不是近似。

---

## 📱 下载 APK

### 方式一：直接下载已发布版本（推荐）

前往 [**Releases**](https://github.com/tuanziovo/Minesweeping/releases/latest) 页面，
下载最新的 `MinesweeperRust-v2.1.0-release.apk`（已用固定密钥签名，可直接覆盖安装升级）。

| 项目 | 值 |
|---|---|
| 文件 | `MinesweeperRust-v2.1.0-release.apk` |
| 签名 | **固定 release 签名**（keystore 见「签名」章节；每次构建同一把密钥） |
| 架构 | `arm64-v8a` / `armeabi-v7a` / `x86_64` |
| 体积 | 见 Release 页或 CI 的 Build Report |

### 方式二：从 Actions 产物下载

每次推送到 `main` 都会自动构建，无需本地环境：

1. 前往 [**Actions**](https://github.com/tuanziovo/Minesweeping/actions) 页面
2. 选择最近一次 **Build Rust Android APK** 运行
3. 在页面底部 **Artifacts** 下载 `minesweeper-rust-apk`
4. 解压得到 `MinesweeperRust-v<版本号>-release.apk`

也可以直接推送版本标签触发 Release：

```bash
git tag v2.1.0
git push --tags
```

会自动创建 [Releases](https://github.com/tuanziovo/Minesweeping/releases) 并附上带版本号的 APK。

> APK 为 **debug 签名**，仅供测试安装。正式分发请配置 release 签名（见下方"签名"）。

---

## 🏗️ 项目结构

```
.
├── index.html              # 网页版单文件实现（Canvas 渲染）
├── Cargo.toml              # Rust 项目配置（cdylib + 桌面端 bin）
├── Cargo.lock
├── src/                    # Rust 原生版源码
│   ├── lib.rs              # Android NativeActivity 入口 (android_main)
│   ├── main.rs             # 桌面端入口（cargo run --release）
│   ├── models.rs           # 数据模型、战役关卡、成就定义
│   ├── game.rs             # 核心状态机、波纹动画、撤销栈、回放录制
│   ├── solver.rs           # 布雷、3BV 计算、子集消元求解器、多线程无猜生成
│   ├── renderer.rs         # 棋盘逐像素渲染（drawCellBase 全参数对齐）
│   ├── svg.rs              # SVG path 解析 + earcut 三角化 + 31 个图标
│   ├── svg_tests.rs        # SVG 解析/三角化单元测试（18 项）
│   ├── md3.rs              # MD3 组件库（逐条 CSS 规则翻译）
│   ├── ui_pages.rs         # #home / #sub / #modal 页面骨架
│   ├── ui_settings.rs      # 设置 / 成就 / 战役 / 战绩 / 主题 / 回放
│   ├── ui.rs               # 顶栏 / 棋盘交互 / 页面分发
│   ├── theme.rs            # buildThemeTokens 精确复刻 + 12 套预设
│   ├── audio.rs            # 纯 Rust PCM 合成 + JNI AudioTrack / Vibrator
│   ├── replay.rs           # 回放播放器
│   └── storage.rs          # 跨平台 JSON 持久化
├── android/                # 原生 Android Gradle 工程
│   ├── build.gradle
│   ├── settings.gradle
│   ├── gradle.properties
│   └── app/
│       ├── build.gradle
│       └── src/main/
│           ├── AndroidManifest.xml
│           └── res/        # 应用图标与字符串资源
├── .github/workflows/
│   └── build-apk.yml       # APK 自动构建工作流
└── .gitignore
```

---

## 🔨 本地开发

### 桌面端运行调试（最快）

无需 Android 环境，直接跑原生窗口：

```bash
cargo run --release
```

### 本地构建 APK

需要：Rust toolchain（`rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`）、`cargo-ndk`、Android SDK + NDK、JDK 17、Gradle。

```bash
cargo install cargo-ndk
./build-apk.sh
```

产物：`android/app/build/outputs/apk/debug/app-debug.apk`

### GitHub Actions

推送到 `main` / `master` 分支自动构建；也可在 Actions 页面手动触发（workflow_dispatch）。

---

## 🔐 签名

已配置**固定签名**：仓库 Secrets 中预置了 keystore（别名 `minesweeper`），每次 CI 构建的 release APK 使用同一把密钥签名，可直接覆盖安装升级。

| Secret | 说明 |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | keystore 文件的 base64（`base64 -w0 release.keystore`） |
| `ANDROID_KEYSTORE_PASSWORD` | keystore 密码 |
| `ANDROID_KEY_ALIAS` | 密钥别名 |
| `ANDROID_KEY_PASSWORD` | 密钥密码 |

工作流会自动解码 keystore、注入 `signingConfigs` 并输出签名后的 release APK。

> ⚠️ **务必备份 keystore**（本地备份：`/sdcard/Download/DSH-Go/minesweeper-release.keystore`）。丢失后无法再产出相同签名的 APK，已安装用户只能卸载重装。

---

## 🦀 Rust 版本与升级路径

当前工具链：**stable**（CI 用 `dtolnay/rust-toolchain@stable`，本地开发建议 ≥ 1.85，`edition 2021`）。

升级建议：
- 保持 `Cargo.lock` 提交到仓库，CI 用 `--locked` 构建，保证可复现；
- 升级 Rust 版本时先本地 `cargo update` + 全量 `cargo test`，再同步 CI 的 toolchain pin（如需锁定版本，把 `@stable` 改为 `@<具体版本>`）；
- `eframe`/`egui` 大版本升级可能引入绘制 API 变化，升级前对照 README「视觉等价」章节回归验证。

---

## 📄 许可证

MIT
