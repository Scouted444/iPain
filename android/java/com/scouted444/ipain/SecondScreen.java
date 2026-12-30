/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package com.scouted444.ipain;

import android.app.Activity;
import android.app.Presentation;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Point;
import android.hardware.display.DisplayManager;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.util.Log;
import android.view.Display;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import java.nio.ByteBuffer;

/**
 * Shows things about the game on the other screen of handhelds with two of them.
 * What there is to see gets drawn by src/companion.rs.
 */
final class SecondScreen implements DisplayManager.DisplayListener {
    private static final int INTERVAL = 100;

    private final Activity activity;
    private final DisplayManager manager;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Runnable update = this::update;
    private Screen screen;
    private boolean isVisible;

    private static native boolean isSupported();

    private static native void setWanted(boolean isWanted);

    /** Positions are relative to the width of the screen. */
    private static native void touch(int action, float x, float y);

    /** Returns false if nothing has changed. */
    private static native boolean draw(int width, int height, boolean isNew, ByteBuffer pixels);

    SecondScreen(Activity activity) {
        this.activity = activity;
        manager = activity.getSystemService(DisplayManager.class);
    }

    void start() {
        isVisible = true;
        manager.registerDisplayListener(this, main);
        update();
    }

    void stop() {
        isVisible = false;
        manager.unregisterDisplayListener(this);
        update();
    }

    @Override
    public void onDisplayAdded(int id) {
        update();
    }

    @Override
    public void onDisplayRemoved(int id) {
        if (screen != null && screen.getDisplay().getDisplayId() == id) {
            hide();
        }
        update();
    }

    /** For example when it's turned on. That can be later than the game coming back. */
    @Override
    public void onDisplayChanged(int id) {
        update();
    }

    private void hide() {
        if (screen != null) {
            Screen old = screen;
            screen = null;
            setWanted(false);
            old.dismiss();
        }
    }

    private void update() {
        main.removeCallbacks(update);
        if (!isVisible) {
            hide();
            return;
        }
        if (screen != null) {
            return;
        }
        Display display = findDisplay();
        if (display == null) {
            return;
        }
        if (!isSupported()) {
            // It's only known when the app has started.
            main.postDelayed(update, 500);
            return;
        }
        Screen next = new Screen(activity, display);
        try {
            next.show();
        } catch (RuntimeException e) {
            Log.w("iPain", "Can't use the second screen", e);
            isVisible = false;
            return;
        }
        screen = next;
        // Android can also remove it by itself.
        next.setOnDismissListener(dialog -> {
            if (screen == next) {
                screen = null;
                setWanted(false);
                main.postDelayed(update, 500);
            }
        });
        setWanted(true);
    }

    private Display findDisplay() {
        int own = activity.getWindowManager().getDefaultDisplay().getDisplayId();
        Display found = null;
        for (Display display : manager.getDisplays()) {
            if (display.getDisplayId() == own || display.getState() == Display.STATE_OFF) {
                continue;
            }
            // Televisions should keep showing the game.
            Point size = new Point();
            display.getRealSize(size);
            float shape = (float) Math.max(size.x, size.y) / Math.min(size.x, size.y);
            if (Math.abs(shape - 16 / 9.0f) < 0.02f) {
                continue;
            }
            boolean isMeant = (display.getFlags() & Display.FLAG_PRESENTATION) != 0;
            if (found == null || isMeant && (found.getFlags() & Display.FLAG_PRESENTATION) == 0) {
                found = display;
            }
        }
        return found;
    }

    private static final class Screen extends Presentation {
        Screen(Activity activity, Display display) {
            super(activity, display, R.style.Fullscreen);
        }

        @Override
        protected void onCreate(Bundle state) {
            super.onCreate(state);
            // Otherwise the game would get no buttons anymore after a touch here.
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                    | WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            View content = new Content(this);
            content.setSystemUiVisibility(View.SYSTEM_UI_FLAG_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_LAYOUT_STABLE);
            setContentView(content);
        }
    }

    /** Everything native happens on a thread of its own. */
    private static final class Content extends View implements Runnable {
        private HandlerThread thread;
        private Handler handler;
        // These belong to the thread.
        private int width;
        private int height;
        private boolean isNew;
        private ByteBuffer pixels;
        /** Locked while it's used */
        private Bitmap bitmap;

        Content(Presentation screen) {
            super(screen.getContext());
        }

        @Override
        protected void onAttachedToWindow() {
            super.onAttachedToWindow();
            thread = new HandlerThread("second screen");
            thread.start();
            handler = new Handler(thread.getLooper());
        }

        @Override
        protected void onDetachedFromWindow() {
            handler.removeCallbacksAndMessages(null);
            thread.quit();
            super.onDetachedFromWindow();
        }

        @Override
        protected void onSizeChanged(int newWidth, int newHeight, int oldWidth, int oldHeight) {
            if (newWidth <= 0 || newHeight <= 0) {
                return;
            }
            handler.post(() -> {
                width = newWidth;
                height = newHeight;
                isNew = true;
                pixels = ByteBuffer.allocateDirect(width * height * 4);
                run();
            });
        }

        /** Draw it if something has changed. */
        @Override
        public void run() {
            handler.removeCallbacks(this);
            handler.postDelayed(this, INTERVAL);
            if (pixels == null || !SecondScreen.draw(width, height, isNew, pixels)) {
                return;
            }
            isNew = false;
            synchronized (this) {
                if (bitmap == null || bitmap.getWidth() != width || bitmap.getHeight() != height) {
                    bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
                    bitmap.setHasAlpha(false);
                }
                pixels.rewind();
                bitmap.copyPixelsFromBuffer(pixels);
            }
            postInvalidate();
        }

        @Override
        protected void onDraw(Canvas canvas) {
            synchronized (this) {
                if (bitmap != null) {
                    canvas.drawBitmap(bitmap, 0, 0, null);
                }
            }
        }

        @Override
        public boolean onTouchEvent(MotionEvent event) {
            int action = event.getActionMasked();
            if (action > MotionEvent.ACTION_CANCEL || getWidth() == 0) {
                return true;
            }
            float x = event.getX() / getWidth();
            float y = event.getY() / getWidth();
            handler.post(() -> SecondScreen.touch(action, x, y));
            // Once for all movements that are waiting
            handler.removeCallbacks(this);
            handler.post(this);
            return true;
        }
    }
}
