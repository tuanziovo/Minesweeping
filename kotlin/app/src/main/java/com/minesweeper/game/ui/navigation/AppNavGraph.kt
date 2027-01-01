package com.minesweeper.game.ui.navigation

import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.minesweeper.game.ui.screens.AchievementsScreen
import com.minesweeper.game.ui.screens.CampaignScreen
import com.minesweeper.game.ui.screens.GameScreen
import com.minesweeper.game.ui.screens.HomeScreen
import com.minesweeper.game.ui.screens.SettingsScreen
import com.minesweeper.game.ui.screens.StatsScreen
import com.minesweeper.game.ui.screens.ThemeScreen
import com.minesweeper.game.ui.state.GameViewModel
import com.minesweeper.game.ui.theme.ExpressiveMotion
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition

object Routes {
    const val HOME = "home"
    const val GAME = "game"
    const val STATS = "stats"
    const val CAMPAIGN = "campaign"
    const val ACHIEVEMENTS = "achievements"
    const val SETTINGS = "settings"
    const val THEME = "theme"
}

@Composable
fun AppNavGraph(
    viewModel: GameViewModel,
    onExportBackup: () -> Unit,
    onImportBackup: () -> Unit,
    navController: NavHostController = rememberNavController(),
) {
    val uiState by viewModel.uiState.collectAsStateWithLifecycle()

    NavHost(
        navController = navController,
        startDestination = Routes.HOME,
        enterTransition = {
            if (uiState.reduceMotionEffective) EnterTransition.None
            else fadeIn(ExpressiveMotion.defaultEffects()) +
                scaleIn(initialScale = 0.96f, animationSpec = ExpressiveMotion.floatDefaultSpatial())
        },
        exitTransition = {
            if (uiState.reduceMotionEffective) ExitTransition.None
            else fadeOut(ExpressiveMotion.fastEffects()) +
                scaleOut(targetScale = 0.98f, animationSpec = ExpressiveMotion.floatFastSpatial())
        },
        popEnterTransition = {
            if (uiState.reduceMotionEffective) EnterTransition.None
            else fadeIn(ExpressiveMotion.defaultEffects()) +
                scaleIn(initialScale = 0.98f, animationSpec = ExpressiveMotion.floatDefaultSpatial())
        },
        popExitTransition = {
            if (uiState.reduceMotionEffective) ExitTransition.None
            else fadeOut(ExpressiveMotion.fastEffects()) +
                scaleOut(targetScale = 0.95f, animationSpec = ExpressiveMotion.floatFastSpatial())
        },
    ) {
        composable(Routes.HOME) {
            HomeScreen(
                uiState = uiState,
                onStartGame = { diff, mode ->
                    viewModel.startNewGame(diff, mode)
                    navController.navigate(Routes.GAME) { launchSingleTop = true }
                },
                onContinue = {
                    viewModel.continueSavedGame {
                        navController.navigate(Routes.GAME) { launchSingleTop = true }
                    }
                },
                onDaily = {
                    viewModel.startDailyChallenge()
                    navController.navigate(Routes.GAME) { launchSingleTop = true }
                },
                onNavigate = { route -> navController.navigate(route) { launchSingleTop = true } },
                onClearStatusMessage = { viewModel.clearStatusMessage() },
            )
        }
        composable(Routes.GAME) {
            GameScreen(
                uiState = uiState,
                viewModel = viewModel,
                onOpenSettings = { navController.navigate(Routes.SETTINGS) },
                onBack = {
                    if (uiState.replay.active) viewModel.closeReplay()
                    navController.popBackStack()
                },
            )
        }
        composable(Routes.STATS) {
            StatsScreen(
                meta = uiState.meta,
                onBack = { navController.popBackStack() },
                onWatchReplay = { entry ->
                    entry.rp?.let { rp ->
                        if (viewModel.openReplay(entry.r, entry.c, rp)) {
                            navController.navigate(Routes.GAME)
                        }
                    }
                },
            )
        }
        composable(Routes.CAMPAIGN) {
            CampaignScreen(
                completedCount = uiState.meta.camp,
                onBack = { navController.popBackStack() },
                onPlayLevel = { idx ->
                    viewModel.startCampaignLevel(idx)
                    navController.navigate(Routes.GAME)
                },
            )
        }
        composable(Routes.ACHIEVEMENTS) {
            AchievementsScreen(
                meta = uiState.meta,
                onBack = { navController.popBackStack() },
            )
        }
        composable(Routes.SETTINGS) {
            SettingsScreen(
                settings = uiState.settings,
                statusMessage = uiState.statusMessage,
                onClearStatusMessage = { viewModel.clearStatusMessage() },
                onUpdateSettings = { viewModel.updateSettings(it) },
                onExportBackup = onExportBackup,
                onImportBackup = onImportBackup,
                onOpenTheme = { navController.navigate(Routes.THEME) },
                onApplyAndRestart = {
                    if (uiState.replay.active) viewModel.closeReplay()
                    viewModel.startNewGame()
                    navController.navigate(Routes.GAME) {
                        popUpTo(Routes.HOME) { inclusive = false }
                        launchSingleTop = true
                    }
                },
                onGoHome = {
                    if (uiState.replay.active) viewModel.closeReplay()
                    navController.popBackStack(Routes.HOME, inclusive = false)
                },
                onBack = { navController.popBackStack() },
            )
        }
        composable(Routes.THEME) {
            ThemeScreen(
                theme = uiState.theme,
                onUpdateTheme = { viewModel.updateTheme(it) },
                onBack = { navController.popBackStack() },
            )
        }
    }
}
