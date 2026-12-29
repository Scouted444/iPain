/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package com.scouted444.ipain;

import android.os.SystemClock;
import android.widget.Toast;

/**
 * Runs an app. This has a process of its own, so the library doesn't notice if
 * an app crashes.
 */
public class GameActivity extends IPainActivity {
    static final String ARGUMENTS = "arguments";

    private long lastBack;

    @Override
    protected long timeToEnd() {
        return 6000;
    }

    @Override
    protected String[] getArguments() {
        String[] arguments = getIntent().getStringArrayExtra(ARGUMENTS);
        return arguments != null ? arguments : new String[0];
    }

    /** The button is easily pressed by accident on a handheld. */
    @Override
    protected void onBack() {
        long now = SystemClock.elapsedRealtime();
        if (now - lastBack < 2500) {
            // The app gets to know this, so it can save.
            finish();
            return;
        }
        lastBack = now;
        Toast.makeText(this, R.string.press_back_again, Toast.LENGTH_SHORT).show();
    }
}
