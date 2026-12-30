# Android 验证记录

验证日期：2026-12-12，下列时间均为 UTC+08:00。

## 通过项目

| 项目 | 命令 / 条件 | 结果与时间 |
| --- | --- | --- |
| Java Activity | JDK 17；官方 Android API 34；`javac -Xlint:all -classpath "$ANDROID_34_JAR" -d "$VALIDATION_CLASSES" android/app/src/main/java/com/minesweeper/game/MainActivity.java` | exit 0，无警告；产物时间 17:55:10 |
| Rust Android 分支 | `cargo check --lib --target aarch64-linux-android --locked` | exit 0；18:03 前完成并确认，覆盖 JNI 与 Android 专用代码的类型检查 |
| 新增单测 | 随库测试统一执行 | 新增 8 项全部通过：设置迁移/往返、声音与触感解耦、减少动画、后台往返累计时间、重绘 context 重注册 |

收尾复核：2026-12-12 18:48（UTC+08:00）再次执行 `cargo check --lib --target aarch64-linux-android --locked`，exit 0，覆盖重绘 context 修复后的代码。最终桌面测试与截图结果见同目录的交付说明。

Java 编译依赖官方 Android 34 platform archive，按官方仓库 SHA1 校验后使用；验证工具包和编译产物放在工程之外。

## JNI 与生命周期审查

- Java 侧库名 `minesweeper_apk` 与 manifest / Rust 库名一致；静态 `System.loadLibrary` 登记 Java 类加载器，原生状态回调只在 `super.onCreate()` 完成并置 `bridgeReady` 后发出。
- Java 的 `onPlatformStateChanged(boolean, boolean, int, int, int, int)` 与 Rust 导出符号及 JNI 参数类型一致。编译检查通过，但最终 `.so` 链接、动态符号解析仍需 APK 启动验证。
- active 定义为 resumed 且窗口有焦点，原生数字输入框等暂时夺走焦点也会暂停游戏。重复相同状态不会重复累计；后台往返发生在两帧之间时，generation 和累计 inactive 时长仍会保留。读取当前未结束区间只修改返回快照，避免重复计入缓存。
- 回调修改共享状态后先释放锁再请求重绘；销毁时先发布 inactive，再关闭桥接并移除观察器。普通暂停/恢复路径未发现明显的重复计时和锁重入风险。
- 重绘 context 由进程级 `OnceLock` 改为 `Mutex<Option<egui::Context>>`，新 context 注册会替换旧值，回调先释放锁再重绘。重注册与回调无锁测试通过；系统窗口/刘海安全区、旋转和 Activity 重建仍需真机验证。

## APK 构建可行性与未覆盖范围

- 检查了 AGP 8.5.2 使用的官方 Linux aapt2（8.5.2-11315950），ELF 架构是 x86_64，而当前验证主机是 ARM64，所以官方构建依赖没法在本机直接跑完整资源打包，只装 ARM64 JDK 不够。
- 官方 NDK 下载页有 r31-beta1 的 Linux ARM64 版本，但和现有工程链的兼容性没验证，也解决不了旧 AGP 的 aapt2 架构问题。本轮没有安装大型 NDK、兼容层或修改构建链。
- 未执行 native `.so` 链接、APK assemble、设备安装和运行验证；完整 APK 的直接验证路径仍是 x86_64 Linux 构建环境。本轮未触发 CI、推送或发布。

参考：[官方 NDK 主机说明](https://developer.android.com/ndk/guides/other_build_systems)、[NDK 下载页](https://developer.android.com/ndk/downloads)、[验证用的官方 aapt2](https://dl.google.com/dl/android/maven2/com/android/tools/build/aapt2/8.5.2-11315950/aapt2-8.5.2-11315950-linux.jar)。
