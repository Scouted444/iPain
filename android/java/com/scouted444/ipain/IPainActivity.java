/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package com.scouted444.ipain;

import android.view.KeyEvent;
import android.view.View;
import org.libsdl.app.SDLActivity;

/** What the library and running apps have in common. */
abstract class IPainActivity extends SDLActivity {
    @Override
    protected String[] getLibraries() {
        return new String[] {"c++_shared", "SDL2", "main"};
    }

    /** The Back button has been pressed. */
    protected abstract void onBack();

    /**
     * SDL would treat it as a key, or as a button of the gamepad that's built
     * into a handheld. It should do the same everywhere.
     */
    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getKeyCode() != KeyEvent.KEYCODE_BACK) {
            return super.dispatchKeyEvent(event);
        }
        if (event.getAction() == KeyEvent.ACTION_UP && !event.isCanceled()) {
            onBack();
        }
        return true;
    }

    /** Android shows its buttons again after dialogs and other activities. */
    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE);
        }
    }

    /** How long the native part gets for ending by itself, in milliseconds */
    protected abstract long timeToEnd();

    @Override
    protected void onDestroy() {
        super.onDestroy();
        // The native part can only be started once per process.
        if (isFinishing()) {
            new Thread(() -> {
                try {
                    Thread.sleep(timeToEnd());
                } catch (InterruptedException e) {
                    // Then it ends now.
                }
                System.exit(0);
            }).start();
        }
    }
}
