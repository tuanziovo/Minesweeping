package com.minesweeper.game;

import android.app.AlertDialog;
import android.app.NativeActivity;
import android.content.Context;
import android.content.DialogInterface;
import android.content.res.Configuration;
import android.database.ContentObserver;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.provider.Settings;
import android.view.DisplayCutout;
import android.view.View;
import android.view.ViewTreeObserver;
import android.view.WindowInsets;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.TextView;

public class MainActivity extends NativeActivity {
    static {
        // Register with the Java class loader as well as NativeActivity's native
        // loader, so Java->Rust JNI callbacks are resolvable from the first call.
        System.loadLibrary("minesweeper_apk");
    }

    private static native void onNumberInputResult(int fieldId, String value);
    private static native void onPlatformStateChanged(
            boolean active, boolean reduceMotion, int left, int top, int right, int bottom);

    private boolean resumed;
    private boolean bridgeReady;
    private boolean reduceMotion;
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
        onPlatformStateChanged(resumed && hasWindowFocus(), reduceMotion, left, top, right, bottom);
    }


    public void showNumberInputDialog(
            final int fieldId,
            final String title,
            final String initialValue,
            final boolean allowDecimal) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (isFinishing()) {
                    return;
                }
                final EditText input = new EditText(MainActivity.this);
                int inputType = InputType.TYPE_CLASS_NUMBER;
                if (allowDecimal) {
                    inputType |= InputType.TYPE_NUMBER_FLAG_DECIMAL;
                }
                input.setInputType(inputType);
                input.setSingleLine(true);
                input.setImeOptions(EditorInfo.IME_ACTION_DONE);
                if (initialValue != null) {
                    input.setText(initialValue);
                    input.selectAll();
                }

                float density = getResources().getDisplayMetrics().density;
                int padH = Math.round(24f * density);
                int padTop = Math.round(12f * density);
                FrameLayout container = new FrameLayout(MainActivity.this);
                container.setPadding(padH, padTop, padH, 0);
                container.addView(input);

                AlertDialog.Builder builder = new AlertDialog.Builder(MainActivity.this);
                builder.setTitle(title);
                builder.setView(container);
                builder.setPositiveButton("确定", new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface dialog, int which) {
                        onNumberInputResult(fieldId, input.getText().toString());
                    }
                });
                builder.setNegativeButton("取消", new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface dialog, int which) {
                        dialog.cancel();
                    }
                });

                final AlertDialog dialog = builder.create();
                input.setOnEditorActionListener(new TextView.OnEditorActionListener() {
                    @Override
                    public boolean onEditorAction(TextView v, int actionId, KeyEvent event) {
                        if (actionId == EditorInfo.IME_ACTION_DONE
                                || (event != null
                                        && event.getKeyCode() == KeyEvent.KEYCODE_ENTER
                                        && event.getAction() == KeyEvent.ACTION_DOWN)) {
                            onNumberInputResult(fieldId, input.getText().toString());
                            dialog.dismiss();
                            return true;
                        }
                        return false;
                    }
                });

                if (dialog.getWindow() != null) {
                    dialog.getWindow().setSoftInputMode(
                            WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE);
                }
                dialog.show();
                input.requestFocus();
                input.post(new Runnable() {
                    @Override
                    public void run() {
                        InputMethodManager imm = (InputMethodManager) getSystemService(
                                Context.INPUT_METHOD_SERVICE);
                        if (imm != null) {
                            imm.showSoftInput(input, InputMethodManager.SHOW_IMPLICIT);
                        }
                    }
                });
            }
        });
    }
}
