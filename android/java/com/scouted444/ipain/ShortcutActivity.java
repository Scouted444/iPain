/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package com.scouted444.ipain;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.widget.Toast;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;

/** Starts an app from its icon on the home screen. It doesn't show anything. */
public class ShortcutActivity extends Activity {
    static final String APP = "app";
    static final String LOG = "log";

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        open(getIntent().getStringExtra(APP), getIntent().getStringExtra(LOG));
        finish();
    }

    private void open(String app, String log) {
        if (app == null || !new File(app).exists()) {
            Toast.makeText(this, R.string.app_is_gone, Toast.LENGTH_LONG).show();
            return;
        }
        if (GameActivity.comeBack(this, app)) {
            return;
        }
        // These are the same as in src/launcher.rs.
        List<String> arguments = new ArrayList<>();
        arguments.add(app);
        if (log != null) {
            new File(log).getParentFile().mkdirs();
            arguments.add("--log-file=" + log);
        }
        String picture = readPicture();
        if (picture.equals("fast") || picture.equals("best")) {
            arguments.add("--" + picture + "-picture");
        }
        // Quitting should lead back to the home screen, not to the library.
        int flags = Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK;
        GameActivity.start(this, arguments.toArray(new String[0]), flags);
    }

    /** The setting in the library */
    private String readPicture() {
        File file = new File(getExternalFilesDir(null), "iPain_picture.txt");
        try {
            byte[] data = Files.readAllBytes(file.toPath());
            return new String(data, StandardCharsets.UTF_8).trim();
        } catch (IOException e) {
            return "";
        }
    }
}
