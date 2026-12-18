package io.github.logicmine.sweep

/**
 * Rust 核心引擎 JNI 桥接（对应 src/platform/compose_jni.rs）。
 * 保持单一真相源：所有棋盘逻辑、无猜求解、战役/残局/定式/成就与存档均在 Rust 侧执行。
 */
object NativeBridge {
    init {
        System.loadLibrary("minesweeper_apk")
    }

    /** 初始化 Rust 存储目录（传入 context.filesDir.absolutePath）。 */
    external fun initEngine(filesDir: String): Boolean

    /** 读取完整元数据 JSON（含 3.0 字段：camp_stars/endgames_cleared/tutorials_cleared/themes_seen/sfx_seen）。 */
    external fun getMetaJson(): String

    /** 读取当前设置 JSON。 */
    external fun getSettingsJson(): String

    /** 保存设置 JSON 并执行 sanitize。 */
    external fun saveSettingsJson(json: String): Boolean

    /** 标记某节定式学堂课程已完成（按 lesson.id 去重）。 */
    external fun markTutorialDone(lessonId: Int): Boolean

    /** 读取当前 50 关战役进度摘要 JSON（passed, total, stars）。 */
    external fun getCampaignSummaryJson(): String

    /** 读取 36 项成就进度 JSON（含 badge_asset 相对路径，由 AssetImage 直接解码渲染）。 */
    external fun getAchievementsJson(): String

    /** 启动新局（mode: "traditional" | "noguess"）。 */
    external fun newGame(rows: Int, cols: Int, mines: Int, mode: String): String

    /** 启动战役关卡（0-based index）。 */
    external fun startCampaign(levelIndex: Int): String

    /** 启动残局（1-based puzzle id）。 */
    external fun startEndgame(puzzleId: Int): String

    /** 对格子执行操作（action: 0=翻开, 1=插旗/问号, 2=双击和弦）。 */
    external fun cellAction(row: Int, col: Int, action: Int): String

    /** 撤销一步（受战役 no_undo 词条约束）。 */
    external fun undo(): String

    /** 请求逻辑提示（受战役 no_hint 词条约束）。 */
    external fun requestHint(): String

    /** 返回当前棋盘渲染快照 JSON。 */
    external fun getBoardSnapshotJson(): String
}
