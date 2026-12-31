# Minesweeping · 扫雷

一个扫雷项目，多个版本同时维护：网页版、Android Rust 版和 Android Kotlin 版。玩法、界面逻辑基本对齐，数据各存各的；原生版设置页支持 JSON 导入/导出，跟网页版互通。

| 版本 | 技术栈 | 入口 |
|---|---|---|
| 网页版 | HTML / Canvas / 原生 JS，单文件直接打开 | [`web/index.html`](web/index.html) · [在线试玩](https://tuanziovo.github.io/Minesweeping/) |
| Android Rust 版 | Rust + egui + OpenGL ES，没有 WebView | [`src/`](src) + [`android/`](android) · [下载 APK](https://github.com/tuanziovo/Minesweeping/releases/latest) |
| Android Kotlin 版（`kotlin` 分支） | 纯 Kotlin + Jetpack Compose，Material 3，无 Rust / NDK / WebView | [kotlin 分支 · `kotlin/`](https://github.com/tuanziovo/Minesweeping/tree/kotlin/kotlin) · [说明](kotlin/README.md) |

原生版是按网页版逐项移植的，颜色、布局、动画和手势细节对照见 [docs/design.md](docs/design.md)。

## 能玩什么

- 难度：9×9、16×16、16×30、自定义 5–100，以及按屏幕尺寸自适应
- 模式：传统、无猜（求解器生成）、每日挑战、战役 8 关
- 操作：手机端点按翻开、长按插旗、双指缩放；桌面端左右中键加键盘
- 统计：3BV、3BV/s、IOE、最佳用时、胜率、10 项成就
- 辅助：50 步撤销、智能提示、对局录制与回放（0.5×–4×）
- 主题：12 套预设，也能自己调主色；浅色 / 深色 / OLED，数字配色可换
- 数据：未完成对局自动保存；战绩、设置、主题可 JSON 导入/导出，双端互通

## 目录

```
web/                网页版单文件
src/                Rust 源码
  core/             玩法与数据（game / models / solver / replay / mcu）
  ui/               界面与绘制（ui / ui_pages / ui_settings / md3 / renderer / svg / theme）
  platform/         平台适配（storage / audio / android_input）
android/            Android Gradle 工程（AGP 8.5.2，minSdk 24 / targetSdk 34）
docs/               视觉对照细节、求解器升级进度
tests/              回归测试（图层、布局、网页手势、求解器冒烟）
examples/           离屏渲染截图工具（capture.rs）
verification/       旧版验证记录和截图
.github/workflows/  ci.yml 跑检查，build-apk.yml 打 APK，pages.yml 发网页，ci-kotlin.yml 跑 Kotlin 单测
```

> `kotlin/` 目录（Kotlin 版源码）只存在于 `kotlin` 分支，`main` 分支不含。

## 本地跑

网页版不需要构建，浏览器直接打开 `web/index.html` 就行。

桌面端需要 Rust stable（edition 2021）：

```bash
cargo run --release
```

Android 交叉编译需要 Rust、cargo-ndk、Android NDK、JDK 17 和 Gradle（仓库没带 gradlew，CI 用的是 Gradle 8.7 + AGP 8.5.2）：

```bash
cargo install cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o android/app/src/main/jniLibs build --release --locked
cd android && gradle assembleDebug
```

## CI 与发布

- 推送到 `main`：跑 CI（clippy、release 测试、网页测试），构建 arm64-v8a 单 ABI 的 APK 存为 artifact，同时把 `web/` 部署到 GitHub Pages
- 推送到 `kotlin` 分支：跑 Kotlin 单测（ci-kotlin.yml，`kotlin/**` 变更时触发）
- 打 `v*` 标签：arm64-v8a / armeabi-v7a / x86_64 三个 ABI 全量构建，自动创建 Release 并附上 APK
- 配齐签名 Secrets 时出正式签名的 release 包，缺了就回退 debug 包

## 测试

```bash
cargo test --locked
cargo clippy --lib --tests --locked
node tests/web_solver_smoke.cjs
node tests/web_gestures.cjs   # 需要先 npm install --no-save playwright
```

- `cargo test`：核心逻辑单测，外加两套集成测试：`tests/layer_regression.rs`（弹窗隐藏重开后仍在上层且可点击）、`tests/layout_regression.rs`（无头 egui 检查绘制边界、热区和滚动可达性）
- `web_solver_smoke.cjs`：零依赖，不需要浏览器，验证求解器声音性和概率精度
- `web_gestures.cjs`：用 Playwright 跑缩放、平移、回放白球和切后台暂停

## 签名

CI 用仓库 Secrets 里的固定 keystore 签 release APK（`ANDROID_KEYSTORE_BASE64` / `ANDROID_KEYSTORE_PASSWORD` / `ANDROID_KEY_ALIAS` / `ANDROID_KEY_PASSWORD`），这样新包能直接覆盖安装。keystore 自己留好备份，丢了就没法出同签名包。

## 文档

- [docs/design.md](docs/design.md)：原生版与网页版的视觉对照细节
- [docs/upgrade-status.md](docs/upgrade-status.md)：无猜求解器升级进度
- [CHANGELOG.md](CHANGELOG.md)：各版本改动
- [CHECKLIST_STATUS.md](CHECKLIST_STATUS.md)：修复清单逐项状态
- [verification/](verification)：v2.2.x 时期的验证记录和截图

## 许可证

MIT
