# Minesweeping · 扫雷

Material Design 3 风格扫雷，双版本并行：

| 版本 | 技术栈 | 入口 |
|---|---|---|
| 网页版 | HTML / Canvas / 原生 JS | [`web/index.html`](web/index.html) · [在线试玩](https://tuanziovo.github.io/Minesweeping/) |
| Android 原生版 | Rust + egui + OpenGL ES（零 WebView） | [`src/`](src) + [`android/`](android) · [下载 APK](https://github.com/tuanziovo/Minesweeping/releases/latest) |

两版功能与玩法一致，数据各自存储（网页版 localStorage，原生版应用私有目录），支持在原生版设置页通过 JSON 导入/导出与网页版互通。
原生版是按网页版 CSS / Canvas 逐项翻译的移植实现，对照细节见 [docs/design.md](docs/design.md)。

## 功能

- 难度：9×9 / 16×16 / 16×30 / 自定义 5–100 / 屏幕自适应
- 模式：传统、无猜（求解器生成）、每日挑战、战役 8 关
- 交互：移动端点按翻开、长按插旗、双指缩放；桌面端左右中键 + 全键盘
- 统计：3BV、3BV/s、IOE、最佳成绩、胜率、10 项成就
- 辅助：50 步撤销、智能提示、对局录制与回放（0.5×–4×）
- 主题：12 套预设 + 自定义主色、浅色/深色/OLED、数字配色方案

## 目录

```
web/         网页版单文件实现
src/         Rust 源码
  core/        玩法与数据（game / models / solver / replay / mcu）
  ui/          界面与绘制（ui / ui_pages / ui_settings / md3 / renderer / svg / theme）
  platform/    平台适配（storage / audio / android_input）
android/     Android Gradle 工程
docs/        设计与结构说明
tests/       版面回归测试（无头 egui）
.github/     CI：build-apk.yml 构建 APK，pages.yml 发布网页版
```

## 构建

桌面端（最快验证）：

```bash
cargo run --release
```

Android：

```bash
cargo install cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o android/app/src/main/jniLibs build --release --locked
cd android && gradle assembleDebug
```

推送到 `main` 会自动构建 APK、部署网页版；打 `v*` 标签会自动创建 Release 并附 APK。

## 签名

仓库 Secrets 预置固定 keystore（`ANDROID_KEYSTORE_BASE64` / `ANDROID_KEYSTORE_PASSWORD` /
`ANDROID_KEY_ALIAS` / `ANDROID_KEY_PASSWORD`），CI 构建的 release APK 可直接覆盖安装升级。
请自行备份 keystore，丢失后无法产出同签名安装包。

## 许可证

MIT
