package com.bailangvvkruner.opassistant;

import android.app.Activity;
import android.os.Handler;
import android.os.Looper;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;

/**
 * Owns a tiny transparent EditText on the Android UI thread so the system
 * keyboard (IME) can deliver text through a real InputConnection.
 *
 * Rust/egui runs on a separate native thread, so every View operation is
 * marshalled to the main looper. Text is mirrored into a volatile field that
 * the Rust poll loop can read safely from its own thread.
 */
public final class ImeBridge {
    private final Activity activity;
    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private EditText edit;
    private volatile String latest = "";

    public ImeBridge(Activity activity) {
        this.activity = activity;
    }

    private void ensureEdit() {
        if (edit != null) {
            return;
        }
        EditText e = new EditText(activity);
        e.setBackgroundColor(0);
        e.setTextColor(0);
        e.setCursorVisible(false);
        e.setTextSize(1.0f);
        e.setPadding(0, 0, 0, 0);
        e.setSingleLine(true);
        e.setFocusable(true);
        e.setFocusableInTouchMode(true);
        e.setVisibility(View.VISIBLE);
        e.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {
            }

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {
            }

            @Override
            public void afterTextChanged(Editable s) {
                latest = s.toString();
            }
        });
        ViewGroup decor = (ViewGroup) activity.getWindow().getDecorView();
        decor.addView(e, new ViewGroup.LayoutParams(1, 1));
        edit = e;
    }

    private InputMethodManager imm() {
        return (InputMethodManager) activity.getSystemService("input_method");
    }

    private void setEditText(String text) {
        String value = text == null ? "" : text;
        edit.setText(value);
        edit.setSelection(value.length());
        latest = value;
    }

    public void focus(final int inputType, final int imeOptions, final String text) {
        final String value = text == null ? "" : text;
        latest = value;
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                ensureEdit();
                edit.setVisibility(View.VISIBLE);
                edit.setInputType(inputType);
                edit.setImeOptions(imeOptions);
                setEditText(value);
                edit.requestFocus();
                InputMethodManager manager = imm();
                if (manager != null) {
                    manager.showSoftInput(edit, 0);
                }
            }
        });
    }

    public void show() {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                ensureEdit();
                edit.setVisibility(View.VISIBLE);
                edit.requestFocus();
                InputMethodManager manager = imm();
                if (manager != null) {
                    manager.showSoftInput(edit, 0);
                }
            }
        });
    }

    public void setText(final String text) {
        final String value = text == null ? "" : text;
        latest = value;
        mainHandler.post(new Runnable() {
            @Override
            public void run() {
                if (edit == null) {
                    return;
                }
                setEditText(value);
            }
        });
    }

    public String getText() {
        return latest;
    }

    public void hide() {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (edit == null) {
                    return;
                }
                InputMethodManager manager = imm();
                if (manager != null) {
                    manager.hideSoftInputFromWindow(edit.getWindowToken(), 0);
                }
                edit.clearFocus();
                edit.setVisibility(View.GONE);
            }
        });
    }
}
