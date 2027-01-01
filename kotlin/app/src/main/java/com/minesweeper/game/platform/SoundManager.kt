package com.minesweeper.game.platform

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import com.minesweeper.game.core.GameSoundEvent
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.PI
import kotlin.math.exp
import kotlin.math.sin
import kotlin.random.Random

/**
 * Reusable AudioTrack pool procedural synthesizer aligned with Web `NOTE_SINGLE`.
 * Eliminates per-play AudioTrack allocation/release churn, click artifacts, and latency.
 */
class SoundManager {
    private val sampleRate = 22_050
    private val poolSize = 6
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val cache = ConcurrentHashMap<GameSoundEvent, ShortArray>()
    private val noteCache = Array(9) { ShortArray(0) }
    private val pool = arrayOfNulls<AudioTrack>(poolSize)
    private val poolIndex = AtomicInteger(0)
    private val poolLock = Any()

    @Volatile
    var enabled: Boolean = true

    @Volatile
    private var ready: Boolean = false

    companion object {
        // Exact Web NOTE_SINGLE frequencies (G4..A5)
        private val NOTE_SINGLE = doubleArrayOf(392.0, 440.0, 494.0, 523.0, 587.0, 659.0, 698.0, 784.0, 880.0)
    }

    init {
        scope.launch {
            NOTE_SINGLE.forEachIndexed { idx, freq ->
                noteCache[idx] = synthRevealNote(freq)
            }
            cache[GameSoundEvent.OPEN] = noteCache[1]
            cache[GameSoundEvent.CHORD] = synthChord(listOf(523.0, 659.0, 784.0), 0.085, 0.18)
            cache[GameSoundEvent.FLAG] = synthTone(380.0, 560.0, 0.055, 0.22)
            cache[GameSoundEvent.UNFLAG] = synthTone(460.0, 310.0, 0.050, 0.18)
            cache[GameSoundEvent.QUESTION] = synthTone(500.0, 590.0, 0.050, 0.16)
            cache[GameSoundEvent.UNDO] = synthTone(340.0, 260.0, 0.060, 0.18)
            cache[GameSoundEvent.HINT] = synthChord(listOf(660.0, 880.0), 0.11, 0.20)
            cache[GameSoundEvent.WIN] = synthArpeggio(listOf(523.25, 659.25, 783.99, 1046.5), 0.075, 0.24)
            cache[GameSoundEvent.LOSE] = synthExplosion(0.28, 0.34)
            cache[GameSoundEvent.ACHIEVEMENT] = synthArpeggio(listOf(587.33, 783.99, 987.77), 0.085, 0.22)
            ready = true
        }
    }

    fun play(event: GameSoundEvent) {
        if (!enabled || !ready) return
        val pcm = cache[event] ?: return
        scope.launch {
            playOnPool(pcm, pitchJitter = false)
        }
    }

    /**
     * Plays Web-aligned single-cell reveal note (0..8) with +-2% pitch jitter
     * and subtle highpass noise transient.
     */
    fun playReveal(value: Int) {
        if (!enabled || !ready) return
        val idx = value.coerceIn(0, 8)
        val pcm = noteCache[idx]
        if (pcm.isEmpty()) return
        scope.launch {
            playOnPool(pcm, pitchJitter = true)
        }
    }

    @Volatile
    private var released = false

    fun trim() {
        releaseTracksOnly()
    }

    fun release() {
        released = true
        releaseTracksOnly()
    }

    private fun releaseTracksOnly() {
        synchronized(poolLock) {
            for (i in pool.indices) {
                pool[i]?.let { track ->
                    runCatching {
                        if (track.playState == AudioTrack.PLAYSTATE_PLAYING) track.stop()
                    }
                    runCatching { track.release() }
                }
                pool[i] = null
            }
        }
    }

    private fun playOnPool(samples: ShortArray, pitchJitter: Boolean) {
        if (released) return
        val maxBytes = maxOf(samples.size * 2, sampleRate) // reusable buffer capacity
        synchronized(poolLock) {
            if (released) return
            val slot = Math.floorMod(poolIndex.getAndIncrement(), poolSize)
            var track = pool[slot]
            if (track == null || track.state != AudioTrack.STATE_INITIALIZED) {
                track = AudioTrack.Builder()
                    .setAudioAttributes(
                        AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_GAME)
                            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                            .build(),
                    )
                    .setAudioFormat(
                        AudioFormat.Builder()
                            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                            .setSampleRate(sampleRate)
                            .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                            .build(),
                    )
                    .setBufferSizeInBytes(maxBytes)
                    .setTransferMode(AudioTrack.MODE_STATIC)
                    .build()
                pool[slot] = track
            }
            runCatching {
                if (track.playState == AudioTrack.PLAYSTATE_PLAYING) {
                    track.stop()
                }
                track.write(samples, 0, samples.size)
                track.setLoopPoints(0, samples.size, 0)
                if (pitchJitter) {
                    val jitter = 1.0 + 0.02 * (Random.nextDouble() - 0.5)
                    track.playbackRate = (sampleRate * jitter).toInt()
                } else {
                    track.playbackRate = sampleRate
                }
                track.reloadStaticData()
                track.play()
            }
        }
    }

    private fun synthRevealNote(freq: Double): ShortArray {
        val durationSec = 0.11
        val count = (sampleRate * durationSec).toInt().coerceAtLeast(1)
        val noiseCount = (sampleRate * 0.03).toInt().coerceAtLeast(1)
        val out = ShortArray(count)
        var phase1 = 0.0
        var phase2 = 0.0
        var prevNoise = 0.0
        for (i in 0 until count) {
            val t = i.toDouble() / count.toDouble()
            val f = freq * (1.0 - 0.04 * t)
            phase1 += 2.0 * PI * f / sampleRate
            phase2 += 2.0 * PI * (2.0 * f) / sampleRate
            val env = exp(-t * 5.8) * (1.0 - exp(-t * 90.0))
            // Triangle wave approximation + subtle 2nd harmonic
            val tri = (2.0 / PI) * kotlin.math.asin(sin(phase1))
            val harmonic = if (t < 0.55) sin(phase2) * 0.05 * (1.0 - t / 0.55) else 0.0
            var hpNoise = 0.0
            if (i < noiseCount) {
                val raw = Random.nextDouble(-1.0, 1.0)
                // Simple 1st-order highpass filter
                hpNoise = (raw - prevNoise) * 0.5 * 0.10 * (1.0 - i.toDouble() / noiseCount)
                prevNoise = raw
            }
            val sample = (tri * 0.17 * env + harmonic * env + hpNoise).coerceIn(-1.0, 1.0)
            out[i] = (sample * Short.MAX_VALUE).toInt().toShort()
        }
        return out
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
