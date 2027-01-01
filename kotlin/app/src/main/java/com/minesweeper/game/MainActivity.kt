package com.minesweeper.game

import android.os.Bundle
import android.provider.Settings as AndroidSettings
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.viewmodel.compose.viewModel
import com.minesweeper.game.ui.navigation.AppNavGraph
import com.minesweeper.game.ui.state.GameViewModel
import com.minesweeper.game.core.ThemeState
import com.minesweeper.game.ui.theme.MinesweeperTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class MainActivity : ComponentActivity() {
    private var gameViewModelRef: GameViewModel? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        val app = application as MinesweeperApp

        setContent {
            val viewModel: GameViewModel = viewModel(
                factory = GameViewModel.Factory(app.storage, app.sound, app.haptics)
            )
            gameViewModelRef = viewModel

            // Subscribe ONLY to theme slice so 200ms timer ticks never recompose the root theme tree
            val themeFlow = remember(viewModel) {
                viewModel.uiState.map { it.theme }.distinctUntilChanged()
            }
            val initialTheme = remember(app) { app.storage.loadThemeSync() }
            val themeState by themeFlow.collectAsStateWithLifecycle(initialValue = initialTheme)

            val exportLauncher = rememberLauncherForActivityResult(
                contract = ActivityResultContracts.CreateDocument("application/json")
            ) { uri ->
                if (uri != null) {
                    val jsonText = viewModel.exportBackupJson()
                    lifecycleScope.launch {
                        val result = withContext(Dispatchers.IO) {
                            runCatching {
                                contentResolver.openOutputStream(uri)?.use { stream ->
                                    stream.write(jsonText.toByteArray(Charsets.UTF_8))
                                } ?: error("无法打开目标文件")
                            }
                        }
                        result
                            .onSuccess { viewModel.showStatusMessage("备份已导出") }
                            .onFailure { err -> viewModel.showStatusMessage("导出失败：${err.message ?: "IO 错误"}") }
                    }
                }
            }

            val importLauncher = rememberLauncherForActivityResult(
                contract = ActivityResultContracts.OpenDocument()
            ) { uri ->
                if (uri != null) {
                    lifecycleScope.launch {
                        val result = withContext(Dispatchers.IO) {
                            runCatching {
                                contentResolver.openInputStream(uri)?.use { stream ->
                                    val maxBytes = 2 * 1024 * 1024
                                    val buf = ByteArray(8192)
                                    val out = java.io.ByteArrayOutputStream()
                                    var total = 0
                                    while (true) {
                                        val n = stream.read(buf)
                                        if (n <= 0) break
                                        total += n
                                        if (total > maxBytes) error("备份文件过大（超过 2MB 上限）")
                                        out.write(buf, 0, n)
                                    }
                                    out.toByteArray().toString(Charsets.UTF_8)
                                } ?: error("无法读取所选文件")
                            }
                        }
                        result
                            .onSuccess { raw -> viewModel.importBackupJson(raw) }
                            .onFailure { err -> viewModel.showStatusMessage("导入失败：${err.message ?: "IO 错误"}") }
                    }
                }
            }

            MinesweeperTheme(themeState = themeState) {
                Surface(modifier = Modifier.fillMaxSize()) {
                    AppNavGraph(
                        viewModel = viewModel,
                        onExportBackup = { exportLauncher.launch("minesweeper-backup.json") },
                        onImportBackup = { importLauncher.launch(arrayOf("application/json", "*/*")) },
                    )
                }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        val reduceMotion = runCatching {
            val scale = AndroidSettings.Global.getFloat(
                contentResolver,
                AndroidSettings.Global.ANIMATOR_DURATION_SCALE,
                1.0f,
            )
            scale == 0f
        }.getOrDefault(false)
        gameViewModelRef?.setSystemReduceMotion(reduceMotion)
    }

    override fun onPause() {
        super.onPause()
        gameViewModelRef?.pauseTimer()
    }
}
