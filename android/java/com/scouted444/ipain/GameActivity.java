/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package com.scouted444.ipain;

import android.app.ActivityManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.os.Process;
import android.os.SystemClock;
import android.util.Log;
import android.view.SurfaceHolder;
import android.widget.Toast;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import org.libsdl.app.SDLActivity;
import org.libsdl.app.SDLSurface;

/**
 * Runs an app. This has a process of its own, so the library doesn't notice if
 * an app crashes.
 */
public class GameActivity extends IPainActivity {
    static final String ARGUMENTS = "arguments";

    private long lastBack;
    private SecondScreen secondScreen;

    /**
     * Start an app. Its path is the first argument. One that hasn't ended yet
     * would be in the way.
     */
    static void start(Context context, String[] arguments, int flags) {
        endAll(context);
        Intent intent = new Intent(context, GameActivity.class);
        intent.putExtra(ARGUMENTS, arguments);
        intent.addFlags(flags);
        context.startActivity(intent);
    }

    static void endAll(Context context) {
        for (ActivityManager.RunningAppProcessInfo process : processes(context)) {
            Process.killProcess(process.pid);
        }
    }

    private static List<ActivityManager.RunningAppProcessInfo> processes(Context context) {
        List<ActivityManager.RunningAppProcessInfo> found = new ArrayList<>();
        List<ActivityManager.RunningAppProcessInfo> all =
                context.getSystemService(ActivityManager.class).getRunningAppProcesses();
        if (all != null) {
            for (ActivityManager.RunningAppProcessInfo process : all) {
                if (process.processName.endsWith(":game")) {
                    found.add(process);
                }
            }
        }
        return found;
    }

    /** Go back to an app that's still running. */
    static boolean comeBack(Context context, String app) {
        if (processes(context).isEmpty() || !app.equals(readRunning(context))) {
            return false;
        }
        ActivityManager manager = context.getSystemService(ActivityManager.class);
        for (ActivityManager.AppTask task : manager.getAppTasks()) {
            ComponentName top = task.getTaskInfo().topActivity;
            if (top != null && top.getClassName().equals(GameActivity.class.getName())) {
                task.moveToFront();
                return true;
            }
        }
        return false;
    }

    /** Other processes have to know which app it is. */
    private static File runningFile(Context context) {
        return new File(context.getFilesDir(), "running.txt");
    }

    private static String readRunning(Context context) {
        try {
            byte[] data = Files.readAllBytes(runningFile(context).toPath());
            return new String(data, StandardCharsets.UTF_8);
        } catch (IOException e) {
            return "";
        }
    }

    /** Whether the app is done with what it does before being in the background */
    private static native boolean isAsleep();

    private static native void setHasSurface(boolean hasSurface);

    @Override
    protected SDLSurface createSDLSurface(Context context) {
        return new Surface(context);
    }

    /** See src/sleep.rs. */
    private static class Surface extends SDLSurface {
        Surface(Context context) {
            super(context);
        }

        @Override
        public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
            super.surfaceChanged(holder, format, width, height);
            setHasSurface(true);
        }

        @Override
        public void surfaceDestroyed(SurfaceHolder holder) {
            if (mSDLThread != null) {
                SDLActivity.mNextNativeState = SDLActivity.NativeState.PAUSED;
                SDLActivity.handleNativeState();
                // Android would complain after five seconds.
                long end = SystemClock.uptimeMillis() + 4000;
                while (!isAsleep() && mSDLThread.isAlive() && SystemClock.uptimeMillis() < end) {
                    SystemClock.sleep(10);
                }
                if (!isAsleep()) {
                    Log.w("iPain", "The app isn't ready for a break");
                    setHasSurface(false);
                }
            }
            super.surfaceDestroyed(holder);
        }
    }

    @Override
    protected void onDestroy() {
        // This waits for the native part.
        setHasSurface(true);
        super.onDestroy();
    }

    @Override
    protected void onCreate(Bundle state) {
        String[] arguments = getArguments();
        if (arguments.length > 0) {
            try {
                byte[] data = arguments[0].getBytes(StandardCharsets.UTF_8);
                Files.write(runningFile(this).toPath(), data);
            } catch (IOException e) {
                Log.w("iPain", "Can't save which app is running", e);
            }
        }
        super.onCreate(state);
        if (!mBrokenLibraries) {
            secondScreen = new SecondScreen(this);
        }
    }

    @Override
    protected void onStart() {
        super.onStart();
        if (secondScreen != null) {
            secondScreen.start();
        }
    }

    @Override
    protected void onStop() {
        if (secondScreen != null) {
            secondScreen.stop();
        }
        super.onStop();
    }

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
