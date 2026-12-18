package io.github.logicmine.sweep

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import io.github.logicmine.sweep.platform.AndroidPlatformBridge
import io.github.logicmine.sweep.ui.screens.AchievementsScreen
import io.github.logicmine.sweep.ui.screens.GameScreen
import io.github.logicmine.sweep.ui.screens.HomeScreen
import io.github.logicmine.sweep.ui.screens.SettingsScreen
import io.github.logicmine.sweep.ui.screens.TutorialScreen
import io.github.logicmine.sweep.ui.theme.SweepTheme
import org.json.JSONObject

/**
 * Jetpack Compose Material 3 主入口（当前与 MainActivity.java 并存以便安全验证）。
 * 真机回归通过后在 AndroidManifest.xml 中将 LAUNCHER 切换为此 Activity。
 */
class ComposeMainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        AndroidPlatformBridge.init(this)
        NativeBridge.initEngine(filesDir.absolutePath)

        setContent {
            val navController = rememberNavController()
            var activeGameJson by remember { mutableStateOf(NativeBridge.getBoardSnapshotJson()) }

            SweepTheme {
                NavHost(navController = navController, startDestination = "home") {
                    composable("home") {
                        val summary = remember {
                            runCatching { JSONObject(NativeBridge.getCampaignSummaryJson()) }
                                .getOrElse { JSONObject() }
                        }
                        HomeScreen(
                            canContinue = true,
                            campaignPassed = summary.optInt("passed", 0),
                            campaignStars = summary.optInt("stars", 0),
                            onContinue = {
                                activeGameJson = NativeBridge.getBoardSnapshotJson()
                                navController.navigate("game")
                            },
                            onSelectMode = { mode ->
                                activeGameJson = when (mode) {
                                    "noguess" -> NativeBridge.newGame(16, 16, 40, "noguess")
                                    "tutorial" -> {
                                        navController.navigate("tutorial")
                                        return@HomeScreen
                                    }
                                    else -> NativeBridge.newGame(16, 16, 40, "traditional")
                                }
                                navController.navigate("game")
                            },
                            onNavigate = { route ->
                                when (route) {
                                    "achievements", "settings", "tutorial" -> navController.navigate(route)
                                    else -> {}
                                }
                            },
                        )
                    }
                    composable("achievements") {
                        AchievementsScreen(onBack = { navController.popBackStack() })
                    }
                    composable("tutorial") {
                        TutorialScreen(onBack = { navController.popBackStack() })
                    }
                    composable("settings") {
                        SettingsScreen(onBack = { navController.popBackStack() })
                    }
                    composable("game") {
                        GameScreen(
                            initialSnapshotJson = activeGameJson,
                            onBack = { navController.popBackStack() },
                        )
                    }
                }
            }
        }
    }

    override fun onPause() {
        super.onPause()
        AndroidPlatformBridge.pauseBgm()
    }

    override fun onDestroy() {
        AndroidPlatformBridge.releaseBgm()
        super.onDestroy()
    }
}
