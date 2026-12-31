# MinesweeperKotlin · 纯 Kotlin 扫雷

除保留 `web/` 单文件网页版及双端 JSON 备份互通外，Android 客户端已从 Rust + egui + OpenGL ES 全量重构为纯 Kotlin + Jetpack Compose（无 Rust / NDK / WebView）。

## 技术栈

- **Android / Kotlin**：AGP 8.5.2、Kotlin 2.0.21、Gradle 8.7、`minSdk = 24`、`targetSdk = 35`
- **UI**：Jetpack Compose BOM (`2024.09.03`)、Material 3、动态取色（Android 12+）与轻量自研 HCT/Tonal 色板（低版本与自定义主色）、Compose Canvas 棋盘、`pointerInput` 手势
- **状态与并发**：`StateFlow` + `ViewModel` + Coroutines（`Dispatchers.Default` 后台求解与可取消无猜生成）
- **存储与序列化**：DataStore Preferences + 原子 JSON 文件 + `kotlinx-serialization-json` + SAF (`OpenDocument` / `CreateDocument`)
- **音频与震动**：`AudioTrack` 程序合成零资源短音效 + `VibrationEffect`（兼容 API 24–25）
- **网页版**：保留 [`web/index.html`](web/index.html) 与 `pages.yml` 部署流程，导出/导入 JSON 与原生端互通

## 目录结构

```
MinesweeperKotlin/
├── .github/workflows/          # ci.yml（单测/Lint）、build-apk.yml（签名 Release/Debug APK）、pages.yml
├── gradle/libs.versions.toml   # 统一依赖版本管理
├── app/
│   ├── build.gradle.kts        # 纯 Kotlin + Compose 构建配置（无 NDK/so）
│   ├── proguard-rules.pro      # 保留 kotlinx.serialization 生成类
│   └── src/
│       ├── main/java/com/minesweeper/game/
│       │   ├── MainActivity.kt / MinesweeperApp.kt
│       │   ├── core/           # 纯 JVM：Models / GameEngine / Solver / ReplayController / Mcu
│       │   ├── data/           # StorageRepository / BackupCodec
│       │   ├── platform/       # SoundManager / HapticsManager
│       │   └── ui/             # theme / board / navigation / state / 7 个 screens
│       └── test/java/com/minesweeper/game/
│           ├── GameEngineTest.kt
│           ├── SolverTest.kt
│           └── SettingsMigrationTest.kt
├── tests/                      # web_solver_smoke.cjs / web_gestures.cjs
└── web/                        # 网页版单文件
```

## 构建与运行

直接用 **Android Studio** 打开本目录并等待 Gradle Sync，或使用命令行（需 JDK 17 + Gradle 8.7）：

```bash
gradle testDebugUnitTest lintDebug
gradle assembleDebug
```

## CI 签名

`.github/workflows/build-apk.yml` 沿用原仓库 4 个 Secrets（`ANDROID_KEYSTORE_BASE64`、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD`）且保持 `applicationId = "com.minesweeper.game"`，新包可直接覆盖安装旧版；未配置 Secrets 时自动回退 Debug 构建。
