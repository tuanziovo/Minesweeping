package io.github.logicmine.sweep;

import android.app.Activity;
import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.res.AssetFileDescriptor;
import android.content.res.Configuration;
import android.database.ContentObserver;
import android.graphics.Insets;
import android.media.AudioAttributes;
import android.media.MediaPlayer;
import android.media.SoundPool;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.provider.Settings;
import android.view.DisplayCutout;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewTreeObserver;
import android.view.WindowInsets;
import android.widget.Toast;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.atomic.AtomicReference;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;

public class MainActivity extends NativeActivity {
    static {
        // Register with the Java class loader as well as NativeActivity's native
        // loader, so Java->Rust JNI callbacks are resolvable from the first call.
        System.loadLibrary("minesweeper_apk");
    }

    private static final int REQ_EXPORT_JSON = 9001;
    private static final int REQ_IMPORT_JSON = 9002;

    private static final String[] SFX_NAMES = new String[] {
        "reveal_single", "reveal_chord", "flag", "unflag", "undo",
        "question", "deny", "hint", "new_game", "explode",
        "win", "tap", "select", "unlock"
    };

    private static native boolean canHandleSystemBack();
    private static native boolean onSystemBackPressed();
    private static native void onFileImportResult(String content);
    private static native void onPlatformStateChanged(
            boolean active, boolean visible, boolean reduceMotion, int left, int top, int right, int bottom);

    private boolean resumed;
    private boolean bridgeReady;
    private boolean reduceMotion;
    private boolean hasPublishedState;
    private boolean lastActive, lastVisible, lastReduceMotion;
    private int lastLeft, lastTop, lastRight, lastBottom;
    private final AtomicReference<File> activeExportFile = new AtomicReference<>();
    private static final int MAX_JSON_BYTES = 16 * 1024 * 1024;
    private static final int MAX_ASSET_BYTES = 16 * 1024 * 1024;
    // 进程级单线程：文件读写不占 UI 线程，Activity 重建也不会中断。
    private static final ExecutorService IO = Executors.newSingleThreadExecutor();
    private ContentObserver animationObserver;

    // 音频：SoundPool（短音效包） + MediaPlayer（无缝环境音流）
    private SoundPool soundPool;
    private final Map<String, Integer> sfxMap = new HashMap<>();
    private final Set<Integer> loadedSfxIds = new HashSet<>();
    private String loadedSfxPack = "";
    private MediaPlayer bgmPlayer;
    private String loadedBgmTrack = "";
    private float bgmVolume = 0.35f;
    private boolean bgmWanted = false;

    private final ViewTreeObserver.OnGlobalLayoutListener layoutListener =
            new ViewTreeObserver.OnGlobalLayoutListener() {
                @Override
                public void onGlobalLayout() {
                    publishPlatformState();
                }
            };

    @Override
    @SuppressWarnings("deprecation")
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState); // NativeActivity loads the JNI library here.
        // API 35 强制 Edge-to-Edge 安全区适配
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
        }
        bridgeReady = true;
        initSoundPool();
        getWindow().getDecorView().getViewTreeObserver().addOnGlobalLayoutListener(layoutListener);
        animationObserver = new ContentObserver(new Handler(getMainLooper())) {
            @Override
            public void onChange(boolean selfChange) {
                readAnimationPreference();
                publishPlatformState();
            }
        };
        try {
            getContentResolver().registerContentObserver(
                    Settings.Global.getUriFor(Settings.Global.ANIMATOR_DURATION_SCALE),
                    false, animationObserver);
        } catch (SecurityException ignored) {
            // Some OEMs restrict observation; onResume still refreshes the value.
        }
        readAnimationPreference();
        publishPlatformState();
    }

    private void initSoundPool() {
        if (soundPool != null) {
            return;
        }
        AudioAttributes attrs = new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_GAME)
                .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                .build();
        soundPool = new SoundPool.Builder()
                .setMaxStreams(8)
                .setAudioAttributes(attrs)
                .build();
        soundPool.setOnLoadCompleteListener(new SoundPool.OnLoadCompleteListener() {
            @Override
            public void onLoadComplete(SoundPool sp, int sampleId, int status) {
                synchronized (MainActivity.this) {
                    if (status == 0) {
                        loadedSfxIds.add(sampleId);
                    }
                }
            }
        });
    }

    private void readAnimationPreference() {
        try {
            reduceMotion = Settings.Global.getFloat(getContentResolver(),
                    Settings.Global.ANIMATOR_DURATION_SCALE, 1f) <= 0f;
        } catch (SecurityException ignored) {
            reduceMotion = false;
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        resumed = true;
        readAnimationPreference();
        publishPlatformState();
        resumeBgmIfWanted();
    }

    @Override
    protected void onPause() {
        resumed = false;
        pauseBgm();
        publishPlatformState();
        super.onPause();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        publishPlatformState();
    }

    @Override
    public void onConfigurationChanged(Configuration configuration) {
        super.onConfigurationChanged(configuration);
        getWindow().getDecorView().post(new Runnable() {
            @Override
            public void run() {
                publishPlatformState();
            }
        });
    }

    @Override
    protected void onDestroy() {
        resumed = false;
        publishPlatformState();
        bridgeReady = false;
        releaseAudio();
        if (animationObserver != null) {
            getContentResolver().unregisterContentObserver(animationObserver);
        }
        View decor = getWindow().getDecorView();
        if (decor.getViewTreeObserver().isAlive()) {
            decor.getViewTreeObserver().removeOnGlobalLayoutListener(layoutListener);
        }
        super.onDestroy();
    }

    private void releaseAudio() {
        if (bgmPlayer != null) {
            try {
                bgmPlayer.stop();
            } catch (Throwable ignored) {}
            try {
                bgmPlayer.release();
            } catch (Throwable ignored) {}
            bgmPlayer = null;
            loadedBgmTrack = "";
        }
        if (soundPool != null) {
            try {
                soundPool.release();
            } catch (Throwable ignored) {}
            soundPool = null;
            sfxMap.clear();
        loadedSfxIds.clear();
            loadedSfxIds.clear();
            loadedSfxPack = "";
        }
    }

    // ---- AssetManager 读取通道（供 Rust jni_bridge 调用）----

    public byte[] readAssetBytes(String assetPath) {
        if (assetPath == null || assetPath.isEmpty()) {
            return null;
        }
        try (InputStream is = getApplicationContext().getAssets().open(assetPath)) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = is.read(buf)) > 0) {
                if (bos.size() + n > MAX_ASSET_BYTES) {
                    return null;
                }
                bos.write(buf, 0, n);
            }
            return bos.toByteArray();
        } catch (IOException ignored) {
            return null;
        }
    }

    // ---- SoundPool 音效包（14 文件，返回 false 表示资源缺失，由 Rust 回退 DSP）----

    public synchronized boolean loadSfxPack(String packId) {
        if (packId == null || packId.isEmpty()) {
            return false;
        }
        initSoundPool();
        if (packId.equals(loadedSfxPack) && !sfxMap.isEmpty()) {
            return true;
        }
        for (Integer id : sfxMap.values()) {
            soundPool.unload(id);
            loadedSfxIds.remove(id);
        }
        sfxMap.clear();
        int loaded = 0;
        for (String name : SFX_NAMES) {
            String path = "audio/" + packId + "/" + name + ".ogg";
            try (AssetFileDescriptor afd = getApplicationContext().getAssets().openFd(path)) {
                int sid = soundPool.load(afd, 1);
                if (sid != 0) {
                    sfxMap.put(name, sid);
                    loaded++;
                }
            } catch (IOException ignored) {
                // Missing asset falls back to Rust DSP synthesizer.
            }
        }
        loadedSfxPack = loaded > 0 ? packId : "";
        return loaded == SFX_NAMES.length;
    }

    public synchronized boolean playSfx(String packId, String sfxName, float volume, float rate) {
        if (sfxName == null) {
            return false;
        }
        if (soundPool == null) {
            initSoundPool();
        }
        if (soundPool == null) {
            return false;
        }
        if (packId != null && !packId.isEmpty() && !packId.equals(loadedSfxPack)) {
            loadSfxPack(packId);
        }
        Integer sid = sfxMap.get(sfxName);
        if (sid == null || !loadedSfxIds.contains(sid)) {
            return false;
        }
        float v = Math.max(0f, Math.min(1f, volume));
        float r = Math.max(0.5f, Math.min(2.0f, rate));
        return soundPool.play(sid, v, v, 1, 0, r) != 0;
    }

    // ---- MediaPlayer 环境音（流式循环播放，跟随前后台暂停/恢复）----

    public synchronized void setAmbientBgm(String trackName, float volume, boolean enabled) {
        bgmVolume = Math.max(0f, Math.min(1f, volume));
        bgmWanted = enabled && trackName != null && !trackName.isEmpty() && !"off".equals(trackName);
        if (!bgmWanted) {
            pauseBgm();
            return;
        }
        if (!trackName.equals(loadedBgmTrack) || bgmPlayer == null) {
            if (bgmPlayer != null) {
                try { bgmPlayer.stop(); } catch (Throwable ignored) {}
                try { bgmPlayer.release(); } catch (Throwable ignored) {}
                bgmPlayer = null;
            }
            String path = "audio/bgm/" + trackName + ".opus";
            try (AssetFileDescriptor afd = getApplicationContext().getAssets().openFd(path)) {
                MediaPlayer mp = new MediaPlayer();
                mp.setAudioAttributes(new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_GAME)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build());
                mp.setDataSource(afd.getFileDescriptor(), afd.getStartOffset(), afd.getLength());
                mp.setLooping(true);
                mp.setVolume(bgmVolume, bgmVolume);
                mp.prepare();
                bgmPlayer = mp;
                loadedBgmTrack = trackName;
            } catch (Throwable ignored) {
                loadedBgmTrack = "";
                bgmPlayer = null;
                return;
            }
        } else {
            bgmPlayer.setVolume(bgmVolume, bgmVolume);
        }
        if (resumed) {
            resumeBgmIfWanted();
        }
    }

    private synchronized void resumeBgmIfWanted() {
        if (bgmWanted && bgmPlayer != null && !bgmPlayer.isPlaying()) {
            try {
                bgmPlayer.setVolume(bgmVolume, bgmVolume);
                bgmPlayer.start();
            } catch (Throwable ignored) {}
        }
    }

    private synchronized void pauseBgm() {
        if (bgmPlayer != null) {
            try {
                if (bgmPlayer.isPlaying()) {
                    bgmPlayer.pause();
                }
            } catch (Throwable ignored) {}
        }
    }

    public void openExternalUrl(final String url) {
        if (url == null || url.isEmpty()) {
            return;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                    startActivity(intent);
                } catch (Throwable ignored) {
                    showToast("无法打开链接");
                }
            }
        });
    }

    @SuppressWarnings("deprecation")
    private void publishPlatformState() {
        if (!bridgeReady) {
            return;
        }
        View decor = getWindow().getDecorView();
        View content = findViewById(android.R.id.content);
        WindowInsets windowInsets = decor.getRootWindowInsets();
        int left = 0, top = 0, right = 0, bottom = 0;
        if (windowInsets != null && content != null && content.getWidth() > 0) {
            if (Build.VERSION.SDK_INT >= 30) {
                Insets insets = windowInsets.getInsets(
                        WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                left = insets.left;
                top = insets.top;
                right = insets.right;
                bottom = insets.bottom;
            } else {
                left = windowInsets.getSystemWindowInsetLeft();
                top = windowInsets.getSystemWindowInsetTop();
                right = windowInsets.getSystemWindowInsetRight();
                bottom = windowInsets.getSystemWindowInsetBottom();
                if (Build.VERSION.SDK_INT >= 28) {
                    DisplayCutout cutout = windowInsets.getDisplayCutout();
                    if (cutout != null) {
                        left = Math.max(left, cutout.getSafeInsetLeft());
                        top = Math.max(top, cutout.getSafeInsetTop());
                        right = Math.max(right, cutout.getSafeInsetRight());
                        bottom = Math.max(bottom, cutout.getSafeInsetBottom());
                    }
                }
            }
            int[] decorLocation = new int[2];
            int[] contentLocation = new int[2];
            decor.getLocationInWindow(decorLocation);
            content.getLocationInWindow(contentLocation);
            int x = contentLocation[0] - decorLocation[0];
            int y = contentLocation[1] - decorLocation[1];
            left = Math.max(0, left - x);
            top = Math.max(0, top - y);
            right = Math.max(0, right - (decor.getWidth() - x - content.getWidth()));
            bottom = Math.max(0, bottom - (decor.getHeight() - y - content.getHeight()));
        }
        boolean activeNow = resumed && hasWindowFocus();
        if (hasPublishedState && activeNow == lastActive && resumed == lastVisible
                && reduceMotion == lastReduceMotion && left == lastLeft
                && top == lastTop && right == lastRight && bottom == lastBottom) {
            return;
        }
        hasPublishedState = true;
        lastActive = activeNow;
        lastVisible = resumed;
        lastReduceMotion = reduceMotion;
        lastLeft = left;
        lastTop = top;
        lastRight = right;
        lastBottom = bottom;
        onPlatformStateChanged(activeNow, resumed, reduceMotion, left, top, right, bottom);
    }

    public void copyToClipboard(final String text) {
        if (text == null) {
            return;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                    if (cm != null) {
                        cm.setPrimaryClip(ClipData.newPlainText("minesweeper", text));
                    }
                } catch (Throwable ignored) {}
            }
        });
    }

    public String readFromClipboard() {
        final String[] result = new String[1];
        final CountDownLatch latch = new CountDownLatch(1);
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                    if (cm != null && cm.hasPrimaryClip()) {
                        ClipData clip = cm.getPrimaryClip();
                        if (clip != null && clip.getItemCount() > 0) {
                            CharSequence cs = clip.getItemAt(0).coerceToText(MainActivity.this);
                            if (cs != null) {
                                result[0] = cs.toString();
                            }
                        }
                    }
                } catch (Throwable ignored) {
                } finally {
                    latch.countDown();
                }
            }
        });
        try {
            latch.await(500, TimeUnit.MILLISECONDS);
        } catch (InterruptedException ignored) {}
        return result[0];
    }

    public void exportJsonToFile(final String suggestedName, final String jsonContent) {
        if (jsonContent == null) {
            return;
        }
        IO.execute(new Runnable() {
            @Override
            public void run() {
                File tmp;
                try {
                    tmp = File.createTempFile("export-", ".json", getCacheDir());
                    activeExportFile.set(tmp);
                } catch (Throwable e) {
                    showToast("导出失败：无法创建临时文件");
                    return;
                }
                try (OutputStream os = new FileOutputStream(tmp)) {
                    os.write(jsonContent.getBytes(StandardCharsets.UTF_8));
                } catch (Throwable e) {
                    showToast("导出失败：无法写入缓存");
                    return;
                }
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        try {
                            Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                            intent.addCategory(Intent.CATEGORY_OPENABLE);
                            intent.setType("application/json");
                            intent.putExtra(Intent.EXTRA_TITLE,
                                    suggestedName != null ? suggestedName : "minesweeper-backup.json");
                            startActivityForResult(intent, REQ_EXPORT_JSON);
                        } catch (Throwable e) {
                            File f = activeExportFile.getAndSet(null); if (f != null) { f.delete(); }
                            showToast("无法打开文件选择器");
                        }
                    }
                });
            }
        });
    }

    public void importJsonFromFile() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType("*/*");
                    intent.putExtra(Intent.EXTRA_MIME_TYPES,
                            new String[] { "application/json", "text/plain", "application/octet-stream" });
                    startActivityForResult(intent, REQ_IMPORT_JSON);
                } catch (Throwable e) {
                    showToast("无法打开文件选择器");
                }
            }
        });
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != REQ_EXPORT_JSON && requestCode != REQ_IMPORT_JSON) {
            return;
        }
        final boolean export = requestCode == REQ_EXPORT_JSON;
        final Uri uri = resultCode == Activity.RESULT_OK && data != null ? data.getData() : null;
        IO.execute(new Runnable() {
            @Override
            public void run() {
                if (export) {
                    writeExport(uri);
                } else if (uri != null) {
                    readImport(uri);
                }
            }
        });
    }

    private void writeExport(Uri uri) {
        File source = activeExportFile.getAndSet(null);
        if (source == null || !source.exists()) {
            return;
        }
        try {
            if (uri == null) {
                return;
            }
            try (InputStream is = new FileInputStream(source);
                    OutputStream os = getContentResolver().openOutputStream(uri, "wt")) {
                if (os == null) {
                    throw new IOException("no output stream");
                }
                byte[] buf = new byte[8192];
                int n;
                while ((n = is.read(buf)) > 0) {
                    os.write(buf, 0, n);
                }
            }
            showToast("导出成功");
        } catch (Throwable e) {
            showToast("导出失败");
        } finally {
            source.delete();
        }
    }

    private void readImport(Uri uri) {
        try (InputStream is = getContentResolver().openInputStream(uri)) {
            if (is == null) {
                throw new IOException("no input stream");
            }
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = is.read(buf)) > 0) {
                if (bos.size() + n > MAX_JSON_BYTES) {
                    showToast("导入失败：文件超过 16MB");
                    return;
                }
                bos.write(buf, 0, n);
            }
            onFileImportResult(new String(bos.toByteArray(), StandardCharsets.UTF_8));
        } catch (Throwable e) {
            showToast("导入失败：无法读取文件");
        }
    }

    private void showToast(final String message) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Toast.makeText(getApplicationContext(), message, Toast.LENGTH_SHORT).show();
            }
        });
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (bridgeReady && event.getKeyCode() == KeyEvent.KEYCODE_BACK) {
            if (event.getAction() == KeyEvent.ACTION_UP) {
                if (onSystemBackPressed()) {
                    return true;
                }
            } else if (event.getAction() == KeyEvent.ACTION_DOWN) {
                if (canHandleSystemBack()) {
                    return true;
                }
            }
        }
        return super.dispatchKeyEvent(event);
    }
}
