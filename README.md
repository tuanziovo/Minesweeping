# Minesweeping · 扫雷

一个扫雷项目，两个版本同时维护：网页版和 Android 原生版。玩法、界面逻辑基本对齐，数据各存各的，原生版设置页支持 JSON 导入/导出，跟网页版互通。

| 版本 | 技术栈 | 入口 |
|---|---|---|
| 网页版 | HTML / Canvas / 原生 JS，单文件直接打开 | [`web/index.html`](web/index.html) · [在线试玩](https://tuanziovo.github.io/Minesweeping/) |
| Android 原生版 | Rust + egui + OpenGL ES，没有 WebView | [`src/`](src) + [`android/`](android) · [下载 APK](https://github.com/tuanziovo/Minesweeping/releases/latest) |

原生版是按网页版逐项移植的，颜色、布局、动画和手势细节对照见 [docs/design.md](docs/design.md)。

## 能玩什么

- 难度：9×9、16×16、16×30、自定义 5–100，以及按屏幕尺寸自适应
- 模式：传统、无猜（求解器生成）、每日挑战、战役 8 关
- 操作：手机端点按翻开、长按插旗、双指缩放；桌面端左右中键加键盘
- 统计：3BV、3BV/s、IOE、最佳用时、胜率、10 项成就
- 辅助：50 步撤销、智能提示、对局录制与回放（0.5×–4×）
- 主题：12 套预设，也能自己调主色；浅色 / 深色 / OLED，数字配色可换

## 目录

```
web/              网页版单文件
src/              Rust 源码
  core/           玩法与数据（game / models / solver / replay / mcu）
  ui/             界面与绘制（ui / ui_pages / ui_settings / md3 / renderer / svg / theme）
  platform/       平台适配（storage / audio / android_input）
android/          Android Gradle 工程
docs/             设计与进度说明
tests/            回归测试（布局、网页手势、求解器冒烟）
verification/     旧版验证记录和截图
.github/          工作流：build-apk.yml 打 APK，pages.yml 发网页，ci.yml 跑检查
```

## 本地跑

桌面端最快：

```bash
cargo run --release
```

网页版直接用浏览器打开 `web/index.html` 就行，不需要构建。

Android 交叉编译：

```bash
cargo install cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o android/app/src/main/jniLibs build --release --locked
cd android && gradle assembleDebug
```

推送到 `main` 会自动构建 APK、部署网页版并跑 CI；打 `v*` 标签会自动创建 Release 并附上 APK。

## 测试

```bash
cargo test --locked
cargo clippy --lib --tests --locked
node tests/web_solver_smoke.cjs
node tests/web_gestures.cjs   # 需要 npm install --no-save playwright
```

`web_solver_smoke.cjs` 不依赖浏览器，主要验证求解器声音性和概率精度；`web_gestures.cjs` 用 Playwright 跑缩放、平移、回放白球和切后台暂停。

## 签名

CI 用仓库 Secrets 里的固定 keystore 签 release APK（`ANDROID_KEYSTORE_BASE64` / `ANDROID_KEYSTORE_PASSWORD` / `ANDROID_KEY_ALIAS` / `ANDROID_KEY_PASSWORD`），这样新包能直接覆盖安装。keystore 自己留好备份，丢了就没法出同签名包。

## 许可证

MIT
