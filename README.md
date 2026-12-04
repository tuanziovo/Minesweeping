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

## 📱 下载 APK

由 GitHub Actions 自动构建，无需本地环境：

1. 前往 [**Actions**](https://github.com/tuanziovo/Minesweeping/actions) 页面
2. 选择最近一次 **Build Rust Android APK** 运行
3. 在页面底部 **Artifacts** 下载 `minesweeper-rust-debug-apk`
4. 解压得到 `MinesweeperRust-v2.0.0-debug.apk`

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
│   ├── renderer.rs         # GPU 棋盘与矢量图标渲染
│   ├── ui.rs               # 主页 / 顶栏 / 设置 / 结算 / 战绩 / 成就 / 战役 / 主题 / 回放
│   ├── theme.rs            # HSL 主题引擎 + WCAG 对比度自适应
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

当前工作流输出 **debug 签名** APK。要发布正式版，在仓库 **Settings → Secrets and variables → Actions** 添加：

| Secret | 说明 |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | keystore 文件的 base64（`base64 -w0 release.keystore`） |
| `ANDROID_KEYSTORE_PASSWORD` | keystore 密码 |
| `ANDROID_KEY_ALIAS` | 密钥别名 |
| `ANDROID_KEY_PASSWORD` | 密钥密码 |

工作流会自动解码 keystore、注入 `signingConfigs` 并输出签名后的 release APK。

---

## 📄 许可证

MIT
