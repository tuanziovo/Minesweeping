# Compose Material 3 迁移骨架（阶段 1 + 2）

此压缩包提供 **Kotlin + Jetpack Compose Material 3 外壳 + Rust JNI 核心引擎** 的起始骨架，不会修改你当前的 `main` 分支（`Minesweeping-v3_1_1-fixed.zip`）。

## 启用步骤（建议在新分支 `feat/compose-md3` 操作）

1. 将本包内的 `android/` 和 `src/platform/compose_jni.rs` 覆盖/复制到仓库根目录。
2. 在 `src/platform/mod.rs` 增加：
   ```rust
   pub mod compose_jni;
   ```
   （注意核对 `storage::init_storage_dir` 的函数名是否与你现有 `src/platform/storage.rs` 一致，如不同改为实际初始化函数。）
3. 在 `android/app/src/main/AndroidManifest.xml` 中先注册 `ComposeMainActivity`（暂不替换 `LAUNCHER`），跑一次 CI 验证 Kotlin/Compose/NDK 全部编译通过。
4. 逐页迁入 `AchievementsScreen`、`TutorialScreen`、`PuzzlesScreen`、`CampaignScreen`、`SettingsScreen`、`GameScreen`；所有 `.webp` 徽章/定式图/纹理/皮肤直接复用 `AssetWebpImage(assetPath = ...)`。
5. 全部页面就绪后再将 `AndroidManifest.xml` 的 `LAUNCHER` 切换到 `ComposeMainActivity`，并移除 Android 构建对 `eframe`/`egui` 的依赖。

## 备注
- 现有 `src/platform/compose_jni.rs` 已对接好 `initEngine`、`getMetaJson`、`getSettingsJson`、`saveSettingsJson`、`markTutorialDone`、`getCampaignSummaryJson`、`getAchievementsJson`；`newGame` / `startCampaign` / `startEndgame` / `cellAction` / `undo` / `requestHint` / `getBoardSnapshotJson` 留待阶段 3 绑定全局 `Mutex<Option<GameState>>` 时一并补齐。
- 当前沙盒未安装 Android SDK / Gradle / rustc，请在本地 Android Studio 或 GitHub Actions 分支构建验证。
