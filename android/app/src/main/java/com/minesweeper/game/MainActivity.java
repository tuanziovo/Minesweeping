package com.minesweeper.game;

import android.app.Activity;
import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.net.Uri;
import android.database.ContentObserver;
import android.graphics.Insets;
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

    private static native boolean canHandleSystemBack();
    private static native boolean onSystemBackPressed();
    private static native void onFileImportResult(String content);
    private static native void onPlatformStateChanged(
            boolean active, boolean visible, boolean reduceMotion, int left, int top, int right, int bottom);

    private boolean resumed;
    private boolean bridgeReady;
    private boolean reduceMotion;
    private static final String PENDING_EXPORT = "pending-export.json";
    private volatile boolean exportInFlight;
    private static final int MAX_JSON_BYTES = 16 * 1024 * 1024;
    // 进程级单线程：文件读写不占 UI 线程，Activity 重建也不会中断。
    private static final ExecutorService IO = Executors.newSingleThreadExecutor();
    private ContentObserver animationObserver;
    private final ViewTreeObserver.OnGlobalLayoutListener layoutListener =
            new ViewTreeObserver.OnGlobalLayoutListener() {
                @Override
                public void onGlobalLayout() {
                    publishPlatformState();
                }
            };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState); // NativeActivity loads the JNI library here.
        bridgeReady = true;
        getWindow().getDecorView().getViewTreeObserver().addOnGlobalLayoutListener(layoutListener);
        animationObserver = new ContentObserver(new Handler(getMainLooper())) {
            @Override
            public void onChange(boolean selfChange) {
                readAnimationPreference();
                publishPlatformState();
            }
        };
        // Accessibility "Remove animations" is represented by animator scale 0.
        // Reading this setting needs no WRITE_SETTINGS permission.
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
    }

    @Override
    protected void onPause() {
        resumed = false;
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
        if (animationObserver != null) {
            getContentResolver().unregisterContentObserver(animationObserver);
        }
        View decor = getWindow().getDecorView();
        if (decor.getViewTreeObserver().isAlive()) {
            decor.getViewTreeObserver().removeOnGlobalLayoutListener(layoutListener);
        }
        super.onDestroy();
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
            // Insets are window-relative, whereas egui draws the native content.
            // Avoid adding navigation/status-bar padding twice in non-edge-to-edge windows.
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
        onPlatformStateChanged(resumed && hasWindowFocus(), resumed, reduceMotion, left, top, right, bottom);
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
                } catch (Throwable ignored) {
                }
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
        } catch (InterruptedException ignored) {
        }
        return result[0];
    }

    public void exportJsonToFile(final String suggestedName, final String jsonContent) {
        if (jsonContent == null) {
            return;
        }
        if (exportInFlight) {
            showToast("已有导出任务在进行中");
            return;
        }
        exportInFlight = true;
        IO.execute(new Runnable() {
            @Override
            public void run() {
                // 先落盘：选择器打开期间进程被回收也不丢内容。
                try (OutputStream os = new FileOutputStream(pendingExportFile())) {
                    os.write(jsonContent.getBytes(StandardCharsets.UTF_8));
                } catch (Throwable e) {
                    exportInFlight = false;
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
                            pendingExportFile().delete();
                            exportInFlight = false;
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
                    try {
                        writeExport(uri);
                    } finally {
                        exportInFlight = false;
                    }
                } else if (uri != null) {
                    readImport(uri);
                }
            }
        });
    }

    private File pendingExportFile() {
        return new File(getCacheDir(), PENDING_EXPORT);
    }

    private void writeExport(Uri uri) {
        File source = pendingExportFile();
        try {
            if (uri == null) {
                return; // 用户取消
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

    // TODO(REV-13): 升级 targetSdk 至 Android 16+ / 启用 Predictive Back 时迁移至 OnBackInvokedDispatcher (API 33+)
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
