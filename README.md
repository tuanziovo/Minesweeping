# 扫雷 Android App（纯 Rust 原生重构版）

本项目已从 HTML / CSS / JavaScript + Capacitor WebView **全面重构为纯 Rust 原生 Android 应用**（基于 `eframe` / `egui` + OpenGL ES + Android `NativeActivity`），彻底摆脱 HTML 与 WebView 的性能及内容限制，并支持直接在桌面端（Linux / Windows / macOS）编译运行调试。

## 重构亮点

- **零 HTML / 零 WebView**：不再依赖浏览器内核或 Capacitor 桥接，所有棋盘渲染、波纹动画、UI 弹窗与手势交互均由 Rust + GPU 加速绘制。
- **多线程原生无猜求解器**：使用 Rust 原生线程池（`std::thread`）并行生成无猜棋盘，子集消元 + 连通分量回溯求解性能大幅提升。
- **原生音频与震动反馈**：纯 Rust 实时合成 16-bit PCM 音效并通过 JNI 调用 Android `AudioTrack` 与 `Vibrator` 震动服务。
- **完整保留全部玩法与系统**：
  - 难度：简单 (9×9)、中等 (16×16)、困难 (16×30)、自定义 (5–100)、屏幕自适应
  - 模式：传统模式、无猜模式、每日挑战（日期种子）、战役闯关（8 关）
  - 辅助与回放：3BV / 3BV/s / IOE 统计、最多 50 步撤销、智能提示、对局录制与倍速回放播放器
  - 主题引擎：12 套预设配色、自定义 HEX 主色、跟随系统/浅色/深色、OLED 纯黑、经典/色盲友好/高对比数字配色
  - 成就与战绩：10 项成就系统、本地 JSON 持久化（Android 内部私有存储）

## 目录结构

- `Cargo.toml`：Rust 项目配置（同时支持 Android `cdylib` 与桌面端二进制 `minesweeper`）
- `src/lib.rs`：Android `NativeActivity` (`android_main`) 入口
- `src/main.rs`：桌面端测试入口（`cargo run --release`）
- `src/models.rs`：数据结构、战役关卡、成就与格式化工具
- `src/storage.rs`：跨平台 JSON 本地持久化（Android `getFilesDir()` / 桌面端 `~/.config`）
- `src/theme.rs`：动态 HSL 主题引擎与 WCAG 对比度自适应
- `src/solver.rs`：布雷、3BV 计算、子集消元求解器与多线程无猜生成器
- `src/audio.rs`：纯 Rust PCM 合成器与 Android `AudioTrack` / `Vibrator` JNI 绑定
- `src/game.rs`：核心扫雷状态机、波纹动画、撤销栈与回放录制
- `src/replay.rs`：对局回放播放器
- `src/renderer.rs`：基于 `egui::Painter` 的 GPU 棋盘与矢量图标渲染器
- `src/ui.rs`：主页、顶部状态栏、设置、结算、战绩、成就、战役、主题与回放界面
- `android/`：原生 Android Gradle 工程（含应用图标与 `AndroidManifest.xml`）
- `.github/workflows/build-apk.yml`：GitHub Actions 自动构建 APK 工作流

## 构建 APK

### 方式一：GitHub Actions 自动构建（推荐）

1. 将解压后的所有文件（包含 `.github` 隐藏目录）推送到 GitHub 仓库的 `main` 或 `master` 分支。
2. 打开仓库顶部的 **Actions** 标签页，等待 **Build Rust Android APK** 运行完成。
3. 在运行记录底部的 **Artifacts** 下载 `minesweeper-rust-debug-apk`，解压即可得到 `app-debug.apk`。

### 方式二：本地构建

```bash
# 安装 Android 目标平台与 cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk

# 一键编译 .so 并打包 APK
chmod +x build-apk.sh
./build-apk.sh
```

### 桌面端运行调试

```bash
cargo run --release
```

## 仓库结构（合并版）

本仓库现在同时包含：

| 路径 | 说明 |
|---|---|
| `index.html` | 网页版扫雷（GitHub Pages 在线试玩继续可用） |
| `src/` + `Cargo.toml` | Rust 原生版核心（egui + OpenGL ES） |
| `android/` | 原生 Android Gradle 工程 |
| `.github/workflows/build-apk.yml` | APK 自动构建工作流 |

## 自动构建 APK

推送到 `main` / `master` 分支时自动构建，或在 Actions 页面手动触发（workflow_dispatch）。
构建产物：

- **Artifact**: `minesweeper-rust-debug-apk`（每次构建都生成）
- **Release**: 推送 `v*` 标签（如 `git tag v2.1.0 && git push --tags`）时自动创建 GitHub Release 并附上 `MinesweeperRust-v2.1.0-debug.apk`

安装：下载 APK → 允许安装未知来源 → 安装即可。Debug 签名仅供测试，正式发布请配置 release 签名。

## 与网页版的关系

两者功能对齐、玩法一致、数据互不干扰：

- 网页版：数据存于浏览器 localStorage
- 原生版：数据存于应用私有目录（`settings.json` / `theme.json` / `meta.json`）
