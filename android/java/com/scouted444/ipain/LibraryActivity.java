/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package com.scouted444.ipain;

import android.app.ActivityManager;
import android.app.AlertDialog;
import android.app.ApplicationExitInfo;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.util.Log;
import android.view.KeyEvent;
import android.view.View;
import android.widget.ScrollView;
import android.widget.Toast;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.RandomAccessFile;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/** The window with all apps. See src/launcher/android.rs for the other side. */
public class LibraryActivity extends IPainActivity {
    private static final String TAG = "iPain";
    private static final int PICK_FILES = 0x8001;
    private static final int PLAY = 0x8002;
    private static final int SHOW_TEXT = 0x8003;
    private static final int PIN = 0x8004;
    private static final int SET_PINNED = 0x8005;
    private static final int SAVE_FILE = 0x8006;
    private static final int PICK_SAVE = 0x8007;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        // What was being copied when iPain was closed is incomplete.
        File[] files = folder().listFiles();
        if (files != null) {
            for (File file : files) {
                if (file.getName().endsWith(".part")) {
                    file.delete();
                }
            }
        }
        receive(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        receive(intent);
    }

    /** Add an app that has been opened with iPain in a file manager. */
    private void receive(Intent intent) {
        if (intent != null && Intent.ACTION_VIEW.equals(intent.getAction())) {
            Uri uri = intent.getData();
            if (uri != null) {
                copy(List.of(uri));
            }
            // It would happen again after turning the screen.
            intent.setAction(null);
        }
    }

    @Override
    protected void onBack() {
        onNativeKeyDown(KeyEvent.KEYCODE_BACK);
        onNativeKeyUp(KeyEvent.KEYCODE_BACK);
    }

    @Override
    protected long timeToEnd() {
        return 0;
    }

    private File folder() {
        return new File(getExternalFilesDir(null), "incoming");
    }

    private String[] readRequest() {
        File file = new File(getExternalFilesDir(null), "request.txt");
        try (FileInputStream in = new FileInputStream(file)) {
            byte[] data = new byte[(int) file.length()];
            int length = in.read(data);
            return new String(data, 0, Math.max(length, 0), StandardCharsets.UTF_8).split("\n");
        } catch (IOException e) {
            Log.e(TAG, "Can't read the request", e);
            return new String[0];
        }
    }

    @Override
    protected boolean onUnhandledMessage(int command, Object param) {
        switch (command) {
            case PICK_FILES: {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                // There's no type for .ipa files.
                intent.setType("*/*");
                intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                pick(intent, PICK_FILES);
                return true;
            }
            case SAVE_FILE: {
                String[] request = readRequest();
                if (request.length == 2) {
                    // Android can end iPain while the user is picking.
                    getPreferences(0).edit().putString("export", request[0]).apply();
                    Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType("application/zip");
                    intent.putExtra(Intent.EXTRA_TITLE, request[1]);
                    pick(intent, SAVE_FILE);
                }
                return true;
            }
            case PICK_SAVE: {
                String[] request = readRequest();
                if (request.length == 1) {
                    // It would overwrite the save when it ends.
                    GameActivity.endAll(this);
                    getPreferences(0).edit().putString("import", request[0]).apply();
                    Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType("*/*");
                    pick(intent, PICK_SAVE);
                }
                return true;
            }
            case PLAY: {
                GameActivity.start(this, readRequest(), 0);
                return true;
            }
            case PIN: {
                String[] request = readRequest();
                if (request.length >= 6 && !Shortcuts.pin(this, request)) {
                    toast(getString(R.string.no_shortcuts));
                }
                return true;
            }
            case SET_PINNED: {
                String[] request = readRequest();
                if (request.length == 2) {
                    Shortcuts.setEnabled(this, request[0], request[1].equals("yes"));
                }
                return true;
            }
            case SHOW_TEXT: {
                String[] request = readRequest();
                if (request.length > 0) {
                    showLog(readEnd(new File(request[0])) + lastEnd());
                }
                return true;
            }
            default:
                return false;
        }
    }

    private void pick(Intent intent, int request) {
        try {
            startActivityForResult(intent, request);
        } catch (android.content.ActivityNotFoundException e) {
            toast(getString(R.string.no_file_picker));
        }
    }

    private static void copy(InputStream from, OutputStream to) throws IOException {
        byte[] buffer = new byte[1 << 18];
        int length;
        while ((length = from.read(buffer)) > 0) {
            to.write(buffer, 0, length);
        }
    }

    private void exportTo(Uri uri) {
        File file = new File(getPreferences(0).getString("export", ""));
        new Thread(() -> {
            // "t" is for files that exist already and are longer.
            try (InputStream in = new FileInputStream(file);
                    OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
                copy(in, out);
            } catch (IOException | RuntimeException e) {
                Log.e(TAG, "Can't export a save", e);
                toast(getString(R.string.export_failed));
                return;
            }
            file.delete();
            toast(getString(R.string.save_exported));
        }).start();
    }

    private void importFrom(Uri uri) {
        String app = getPreferences(0).getString("import", "");
        new Thread(() -> {
            File folder = folder();
            folder.mkdirs();
            File part = new File(folder, app + ".save.part");
            try (InputStream in = getContentResolver().openInputStream(uri);
                    OutputStream out = new FileOutputStream(part)) {
                copy(in, out);
            } catch (IOException | RuntimeException e) {
                Log.e(TAG, "Can't copy a save", e);
                part.delete();
                toast(getString(R.string.copy_failed, nameOf(uri)));
                return;
            }
            part.renameTo(new File(folder, app + ".save"));
        }).start();
    }

    private void showLog(String text) {
        AlertDialog dialog =
                new AlertDialog.Builder(this)
                        .setMessage(text)
                        .setPositiveButton(android.R.string.ok, null)
                        .setNeutralButton(R.string.share, (view, button) -> share(text))
                        .show();
        // What went wrong is at the end.
        View message = dialog.findViewById(android.R.id.message);
        if (message != null && message.getParent().getParent() instanceof ScrollView) {
            ScrollView scroll = (ScrollView) message.getParent().getParent();
            scroll.post(() -> scroll.scrollTo(0, message.getBottom()));
        } else if (message != null && message.getParent() instanceof ScrollView) {
            ScrollView scroll = (ScrollView) message.getParent();
            scroll.post(() -> scroll.scrollTo(0, message.getBottom()));
        }
    }

    private void share(String text) {
        Intent intent = new Intent(Intent.ACTION_SEND);
        intent.setType("text/plain");
        intent.putExtra(Intent.EXTRA_TEXT, text);
        startActivity(Intent.createChooser(intent, null));
    }

    /** What Android says about why the last app ended, if that wasn't normal. */
    private String lastEnd() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            return "";
        }
        ActivityManager manager = getSystemService(ActivityManager.class);
        for (ApplicationExitInfo info :
                manager.getHistoricalProcessExitReasons(getPackageName(), 0, 8)) {
            if (!info.getProcessName().endsWith(":game")) {
                continue;
            }
            int reason = info.getReason();
            if (reason == ApplicationExitInfo.REASON_EXIT_SELF) {
                return "";
            }
            String name =
                    reason == ApplicationExitInfo.REASON_LOW_MEMORY
                            ? "not enough memory"
                            : reason == ApplicationExitInfo.REASON_CRASH_NATIVE
                                    ? "crash"
                                    : "reason " + reason;
            return "\nAndroid: " + name + ", status " + info.getStatus()
                    + (info.getDescription() != null ? ", " + info.getDescription() : "")
                    + ", " + info.getRss() / 1024 + " MB used\n";
        }
        return "";
    }

    /** Get the last part of a file, which is where problems are. */
    private static String readEnd(File path) {
        try (RandomAccessFile file = new RandomAccessFile(path, "r")) {
            int size = (int) Math.min(file.length(), 20000);
            file.seek(file.length() - size);
            byte[] data = new byte[size];
            file.readFully(data);
            return new String(data, StandardCharsets.UTF_8);
        } catch (IOException e) {
            return e.toString();
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (result != RESULT_OK || data == null) {
            return;
        }
        if (request == SAVE_FILE && data.getData() != null) {
            exportTo(data.getData());
        } else if (request == PICK_SAVE && data.getData() != null) {
            importFrom(data.getData());
        }
        if (request != PICK_FILES) {
            return;
        }
        List<Uri> uris = new ArrayList<>();
        ClipData several = data.getClipData();
        if (several != null) {
            for (int i = 0; i < several.getItemCount(); i++) {
                uris.add(several.getItemAt(i).getUri());
            }
        } else if (data.getData() != null) {
            uris.add(data.getData());
        }
        copy(uris);
    }

    private String nameOf(Uri uri) {
        String[] columns = {OpenableColumns.DISPLAY_NAME};
        try (Cursor cursor = getContentResolver().query(uri, columns, null, null, null)) {
            if (cursor != null && cursor.moveToFirst() && cursor.getString(0) != null) {
                return cursor.getString(0);
            }
        } catch (RuntimeException e) {
            Log.w(TAG, "Can't get the name of a file", e);
        }
        String last = uri.getLastPathSegment();
        return last != null ? last : "app.ipa";
    }

    /** Copy files to where the native part looks for new ones. */
    private void copy(List<Uri> uris) {
        toast(getString(R.string.copying));
        new Thread(() -> {
            for (Uri uri : uris) {
                String name = nameOf(uri).replaceAll("[^A-Za-z0-9._-]", "_");
                if (!name.toLowerCase().endsWith(".ipa")) {
                    toast(getString(R.string.not_an_app, name));
                    continue;
                }
                name = name.substring(0, name.length() - 4);
                File folder = folder();
                folder.mkdirs();
                File part = new File(folder, name + ".part");
                try (InputStream in = getContentResolver().openInputStream(uri);
                        OutputStream out = new FileOutputStream(part)) {
                    copy(in, out);
                } catch (IOException | RuntimeException e) {
                    Log.e(TAG, "Can't copy a file", e);
                    part.delete();
                    toast(getString(R.string.copy_failed, name));
                    continue;
                }
                part.renameTo(new File(folder, name + ".ipa"));
            }
        }).start();
    }

    private void toast(String text) {
        runOnUiThread(() -> Toast.makeText(this, text, Toast.LENGTH_LONG).show());
    }
}
