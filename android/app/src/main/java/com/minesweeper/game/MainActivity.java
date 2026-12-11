package com.minesweeper.game;

import android.app.AlertDialog;
import android.app.NativeActivity;
import android.content.Context;
import android.content.DialogInterface;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.TextView;

public class MainActivity extends NativeActivity {
    private static native void onNumberInputResult(int fieldId, String value);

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
