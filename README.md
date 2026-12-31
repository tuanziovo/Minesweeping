# Minesweeping · 扫雷

一个扫雷项目，两个版本同时维护：网页版和 Android Kotlin 版。玩法、界面逻辑基本对齐，数据各存各的；设置页支持 JSON 导入/导出，跟网页版互通。

| 版本 | 技术栈 | 入口 |
|---|---|---|
| 网页版 | HTML / Canvas / 原生 JS，单文件直接打开 | [`web/index.html`](web/index.html) · [在线试玩](https://tuanziovo.github.io/Minesweeping/) |
| Android 版 | 纯 Kotlin + Jetpack Compose + Material 3，无 Rust / NDK / WebView | [`kotlin/`](kotlin) · [说明](kotlin/README.md) |

Kotlin 版按网页版逐项对齐，JSON 备份与网页版互通。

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
kotlin/             Android Kotlin 版（纯 Kotlin + Jetpack Compose，Gradle 工程）
tests/              网页测试（手势、求解器冒烟）
.github/workflows/  ci-kotlin.yml 跑 Kotlin 单测，build-apk.yml 打 APK，pages.yml 发网页
```

> 历史上的 Rust + egui 原生版已下线，源码保留在 git 历史中（`kotlin` 分支及更早的 `main` 提交均可追溯）；[CHANGELOG.md](CHANGELOG.md) 里 v2.2.x 及之前的条目为该时期的记录。

## 本地跑

网页版不需要构建，浏览器直接打开 `web/index.html` 就行。

Android 版需要 JDK 17 + Gradle 8.7（AGP 8.5.2 / Kotlin 2.0.21，依赖版本统一在 `kotlin/gradle/libs.versions.toml`）：

```bash
cd kotlin
gradle testDebugUnitTest lintDebug
gradle assembleDebug
```

也可以直接用 Android Studio 打开 `kotlin/` 目录等待 Gradle Sync。

## CI 与发布

- 推送到 `main`（`kotlin/**` 变更）：跑 Kotlin 单测（ci-kotlin.yml），构建签名 APK 存为 artifact（build-apk.yml），同时把 `web/` 部署到 GitHub Pages
- 打 `v*` 标签：自动创建 Release 并附上 APK
- 配齐签名 Secrets（`ANDROID_KEYSTORE_BASE64` / `ANDROID_KEYSTORE_PASSWORD` / `ANDROID_KEY_ALIAS` / `ANDROID_KEY_PASSWORD`）时出正式签名包，缺了就回退 debug 包；`applicationId = "com.minesweeper.game"` 保持不变，新包可直接覆盖安装旧版。keystore 自己留好备份，丢了就没法出同签名包

## 测试

```bash
cd kotlin && gradle testDebugUnitTest
node tests/web_solver_smoke.cjs
node tests/web_gestures.cjs   # 需要先 npm install --no-save playwright
```

- Kotlin 单测：`GameEngineTest`（玩法引擎）、`SolverTest`（求解器推断与无猜生成）、`SettingsMigrationTest`（设置迁移与类型校验）
- `web_solver_smoke.cjs`：零依赖，不需要浏览器，验证求解器声音性和概率精度
- `web_gestures.cjs`：用 Playwright 跑缩放、平移、回放白球和切后台暂停

## 文档

- [kotlin/README.md](kotlin/README.md)：Kotlin 版技术栈、目录结构与构建说明
- [CHANGELOG.md](CHANGELOG.md)：各版本改动（v2.2.x 及之前为 Rust 版时期，历史记录）

## 许可证

MIT
