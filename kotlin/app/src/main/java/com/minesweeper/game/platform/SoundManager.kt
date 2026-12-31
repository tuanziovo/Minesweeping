package com.minesweeper.game.platform

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.os.Handler
import android.os.Looper
import com.minesweeper.game.core.GameSoundEvent
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.PI
import kotlin.math.exp
import kotlin.math.sin
import kotlin.random.Random

/**
 * Pure Kotlin procedural sound synthesizer using [AudioTrack] PCM buffers,
 * matching the zero-asset design of the original Rust `audio.rs`.
 * Thread-safe cache via [ConcurrentHashMap] and explicit main-looper [Handler]
 * for reliable [AudioTrack] completion callbacks and resource release.
 */
class SoundManager {
    private val sampleRate = 22_050
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val mainHandler = Handler(Looper.getMainLooper())
    private val cache = ConcurrentHashMap<GameSoundEvent, ShortArray>()

    @Volatile
    var enabled: Boolean = true

    init {
        scope.launch {
            cache[GameSoundEvent.OPEN] = synthTone(520.0, 680.0, 0.045, 0.22)
            cache[GameSoundEvent.CHORD] = synthChord(listOf(440.0, 660.0), 0.065, 0.18)
            cache[GameSoundEvent.FLAG] = synthTone(380.0, 560.0, 0.055, 0.22)
            cache[GameSoundEvent.UNFLAG] = synthTone(460.0, 310.0, 0.050, 0.18)
            cache[GameSoundEvent.QUESTION] = synthTone(500.0, 590.0, 0.050, 0.16)
            cache[GameSoundEvent.UNDO] = synthTone(340.0, 260.0, 0.060, 0.18)
            cache[GameSoundEvent.HINT] = synthChord(listOf(660.0, 880.0), 0.11, 0.20)
            cache[GameSoundEvent.WIN] = synthArpeggio(listOf(523.25, 659.25, 783.99, 1046.5), 0.075, 0.24)
            cache[GameSoundEvent.LOSE] = synthExplosion(0.28, 0.34)
            cache[GameSoundEvent.ACHIEVEMENT] = synthArpeggio(listOf(587.33, 783.99, 987.77), 0.085, 0.22)
        }
    }

    fun play(event: GameSoundEvent) {
        if (!enabled) return
        val pcm = cache[event] ?: return
        scope.launch {
            playPcm(pcm)
        }
    }

    private fun playPcm(samples: ShortArray) {
        var track: AudioTrack? = null
        try {
            val byteLen = samples.size * 2
            val built = AudioTrack.Builder()
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_GAME)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build()
                )
                .setAudioFormat(
                    AudioFormat.Builder()
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                        .setSampleRate(sampleRate)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .build()
                )
                .setBufferSizeInBytes(byteLen.coerceAtLeast(1024))
                .setTransferMode(AudioTrack.MODE_STATIC)
                .build()
            track = built
            built.write(samples, 0, samples.size)
            built.setNotificationMarkerPosition(samples.size)
            built.setPlaybackPositionUpdateListener(
                object : AudioTrack.OnPlaybackPositionUpdateListener {
                    override fun onMarkerReached(t: AudioTrack) {
                        releaseTrack(t)
                    }

                    override fun onPeriodicNotification(t: AudioTrack) = Unit
                },
                mainHandler,
            )
            // Fallback timed release in case notification marker is skipped on some devices
            val durationMs = ((samples.size.toDouble() / sampleRate) * 1000.0).toLong() + 180L
            mainHandler.postDelayed({ releaseTrack(built) }, durationMs)
            built.play()
        } catch (_: Throwable) {
            track?.let { releaseTrack(it) }
        }
    }

    private fun releaseTrack(track: AudioTrack) {
        runCatching {
            if (track.playState == AudioTrack.PLAYSTATE_PLAYING) {
                track.stop()
            }
        }
        runCatching { track.release() }
    }

    private fun synthTone(startHz: Double, endHz: Double, durationSec: Double, gain: Double): ShortArray {
        val count = (sampleRate * durationSec).toInt().coerceAtLeast(1)
        val out = ShortArray(count)
        var phase = 0.0
        for (i in 0 until count) {
            val t = i.toDouble() / count.toDouble()
            val freq = startHz + (endHz - startHz) * t
            phase += 2.0 * PI * freq / sampleRate
            val env = exp(-t * 6.5) * (1.0 - exp(-t * 60.0))
            val sample = (sin(phase) * env * gain).coerceIn(-1.0, 1.0)
            out[i] = (sample * Short.MAX_VALUE).toInt().toShort()
        }
        return out
    }

    private fun synthChord(freqs: List<Double>, durationSec: Double, gain: Double): ShortArray {
        val count = (sampleRate * durationSec).toInt().coerceAtLeast(1)
        val out = ShortArray(count)
        val scale = gain / freqs.size.coerceAtLeast(1)
        for (i in 0 until count) {
            val t = i.toDouble() / sampleRate
            val p = i.toDouble() / count.toDouble()
            val env = exp(-p * 5.0) * (1.0 - exp(-p * 55.0))
            var sum = 0.0
            for (f in freqs) {
                sum += sin(2.0 * PI * f * t)
            }
            out[i] = ((sum * env * scale).coerceIn(-1.0, 1.0) * Short.MAX_VALUE).toInt().toShort()
        }
        return out
    }

    private fun synthArpeggio(notes: List<Double>, noteSec: Double, gain: Double): ShortArray {
        val noteSamples = (sampleRate * noteSec).toInt().coerceAtLeast(1)
        val out = ShortArray(noteSamples * notes.size)
        notes.forEachIndexed { idx, freq ->
            val offset = idx * noteSamples
            for (i in 0 until noteSamples) {
                val p = i.toDouble() / noteSamples.toDouble()
                val t = i.toDouble() / sampleRate
                val env = exp(-p * 4.5) * (1.0 - exp(-p * 70.0))
                val sample = (sin(2.0 * PI * freq * t) * env * gain).coerceIn(-1.0, 1.0)
                out[offset + i] = (sample * Short.MAX_VALUE).toInt().toShort()
            }
        }
        return out
    }

    private fun synthExplosion(durationSec: Double, gain: Double): ShortArray {
        val count = (sampleRate * durationSec).toInt().coerceAtLeast(1)
        val out = ShortArray(count)
        var phase = 0.0
        for (i in 0 until count) {
            val p = i.toDouble() / count.toDouble()
            val freq = 140.0 * (1.0 - p * 0.72)
            phase += 2.0 * PI * freq / sampleRate
            val noise = Random.nextDouble(-1.0, 1.0)
            val env = exp(-p * 4.2)
            val sample = ((sin(phase) * 0.55 + noise * 0.45) * env * gain).coerceIn(-1.0, 1.0)
            out[i] = (sample * Short.MAX_VALUE).toInt().toShort()
        }
        return out
    }
}
