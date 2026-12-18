package io.github.logicmine.sweep.platform

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.media.SoundPool
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager

/**
 * 独立于 Activity 的 Android 平台服务层（绑定 ApplicationContext），
 * 供 ComposeMainActivity 与后续小组件共用。
 */
object AndroidPlatformBridge {
    private var appContext: Context? = null
    private var soundPool: SoundPool? = null
    private var loadedSfxPack: String = ""
    private val sfxMap = mutableMapOf<String, Int>()
    private val loadedSfxIds = mutableSetOf<Int>()

    private var bgmPlayer: MediaPlayer? = null
    private var loadedBgmTrack: String = ""

    private val sfxNames = listOf(
        "tap", "open", "wave", "flag", "unflag", "question",
        "chord", "boom", "win", "unlock", "error", "undo", "hint", "select",
    )

    @Synchronized
    fun init(context: Context) {
        if (appContext == null) {
            appContext = context.applicationContext
        }
    }

    @Synchronized
    private fun ensureSoundPool(): SoundPool? {
        if (soundPool != null) return soundPool
        val attrs = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_GAME)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
            .build()
        soundPool = SoundPool.Builder()
            .setMaxStreams(8)
            .setAudioAttributes(attrs)
            .build()
            .apply {
                setOnLoadCompleteListener { _, sampleId, status ->
                    if (status == 0) {
                        synchronized(this@AndroidPlatformBridge) {
                            loadedSfxIds.add(sampleId)
                        }
                    }
                }
            }
        return soundPool
    }

    @Synchronized
    fun loadSfxPack(packId: String): Boolean {
        val ctx = appContext ?: return false
        if (packId.isEmpty()) return false
        val sp = ensureSoundPool() ?: return false
        if (packId == loadedSfxPack && sfxMap.isNotEmpty()) return true

        sfxMap.values.forEach { id ->
            sp.unload(id)
            loadedSfxIds.remove(id)
        }
        sfxMap.clear()

        var loaded = 0
        for (name in sfxNames) {
            val path = "audio/$packId/$name.ogg"
            runCatching {
                ctx.assets.openFd(path).use { afd ->
                    val sid = sp.load(afd, 1)
                    if (sid != 0) {
                        sfxMap[name] = sid
                        loaded++
                    }
                }
            }
        }
        loadedSfxPack = if (loaded > 0) packId else ""
        return loaded == sfxNames.size
    }

    @Synchronized
    fun playSfx(packId: String, sfxName: String, volume: Float = 0.85f, rate: Float = 1.0f): Boolean {
        val sp = ensureSoundPool() ?: return false
        if (packId.isNotEmpty() && packId != loadedSfxPack) {
            loadSfxPack(packId)
        }
        val sid = sfxMap[sfxName] ?: return false
        if (!loadedSfxIds.contains(sid)) return false
        val v = volume.coerceIn(0f, 1f)
        val r = rate.coerceIn(0.5f, 2.0f)
        return sp.play(sid, v, v, 1, 0, r) != 0
    }

    @Synchronized
    fun setBgm(trackName: String, volume: Float, enabled: Boolean) {
        val ctx = appContext ?: return
        val v = volume.coerceIn(0f, 1f)
        if (!enabled || trackName.isEmpty() || trackName == "off") {
            pauseBgm()
            return
        }
        if (trackName != loadedBgmTrack || bgmPlayer == null) {
            releaseBgm()
            val path = "audio/bgm/$trackName.opus"
            runCatching {
                ctx.assets.openFd(path).use { afd ->
                    bgmPlayer = MediaPlayer().apply {
                        setDataSource(afd.fileDescriptor, afd.startOffset, afd.length)
                        isLooping = true
                        setVolume(v, v)
                        prepare()
                        start()
                    }
                    loadedBgmTrack = trackName
                }
            }
        } else {
            bgmPlayer?.setVolume(v, v)
            if (bgmPlayer?.isPlaying == false) {
                bgmPlayer?.start()
            }
        }
    }

    @Synchronized
    fun pauseBgm() {
        runCatching { bgmPlayer?.takeIf { it.isPlaying }?.pause() }
    }

    @Synchronized
    fun releaseBgm() {
        runCatching { bgmPlayer?.stop() }
        runCatching { bgmPlayer?.release() }
        bgmPlayer = null
        loadedBgmTrack = ""
    }

    fun vibrate(durationMs: Long = 18L) {
        val ctx = appContext ?: return
        runCatching {
            val vib = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                (ctx.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? VibratorManager)?.defaultVibrator
            } else {
                @Suppress("DEPRECATION")
                ctx.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
            } ?: return
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                vib.vibrate(VibrationEffect.createOneShot(durationMs.coerceIn(5L, 200L), VibrationEffect.DEFAULT_AMPLITUDE))
            } else {
                @Suppress("DEPRECATION")
                vib.vibrate(durationMs.coerceIn(5L, 200L))
            }
        }
    }

    fun copyText(label: String, text: String) {
        val ctx = appContext ?: return
        val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
        cm.setPrimaryClip(ClipData.newPlainText(label, text))
    }
}
