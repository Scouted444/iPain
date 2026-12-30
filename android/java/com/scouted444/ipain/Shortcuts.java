/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package com.scouted444.ipain;

import android.content.Context;
import android.content.Intent;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.Shader;
import android.graphics.Typeface;
import android.graphics.drawable.Icon;
import android.util.Log;
import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;

/** Apps on the home screen. See src/launcher/android.rs for the requests. */
class Shortcuts {
    private static String idOf(String path) {
        return new File(path).getName();
    }

    /** Let the launcher ask the user. Returns false if it can't do that. */
    static boolean pin(Context context, String[] request) {
        ShortcutManager manager = context.getSystemService(ShortcutManager.class);
        if (manager == null || !manager.isRequestPinShortcutSupported()) {
            return false;
        }
        String path = request[0];
        String name = request[2].trim().isEmpty() ? idOf(path) : request[2];
        try {
            int width = Integer.parseInt(request[4]);
            int height = Integer.parseInt(request[5]);
            byte[] pixels = Files.readAllBytes(new File(request[3]).toPath());
            Bitmap icon = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
            icon.copyPixelsFromBuffer(ByteBuffer.wrap(pixels));
            boolean needsLetter = request.length > 6 && request[6].equals("letter");
            Bitmap drawn = draw(icon, needsLetter ? name.substring(0, 1).toUpperCase() : "");

            Intent intent = new Intent(context, ShortcutActivity.class);
            intent.setAction(Intent.ACTION_MAIN);
            intent.putExtra(ShortcutActivity.APP, path);
            intent.putExtra(ShortcutActivity.LOG, request[1]);
            ShortcutInfo shortcut =
                    new ShortcutInfo.Builder(context, idOf(path))
                            .setShortLabel(name)
                            .setIcon(Icon.createWithAdaptiveBitmap(drawn))
                            .setIntent(intent)
                            .build();
            // It could have been removed from iPain before.
            manager.enableShortcuts(Collections.singletonList(shortcut.getId()));
            return manager.requestPinShortcut(shortcut, null);
        } catch (IOException | RuntimeException e) {
            Log.e("iPain", "Can't make a shortcut", e);
            return false;
        }
    }

    /** Make the icon gray if the app isn't in iPain anymore. */
    static void setEnabled(Context context, String path, boolean isEnabled) {
        ShortcutManager manager = context.getSystemService(ShortcutManager.class);
        if (manager == null) {
            return;
        }
        List<String> ids = Collections.singletonList(idOf(path));
        try {
            if (isEnabled) {
                manager.enableShortcuts(ids);
            } else {
                manager.disableShortcuts(ids, context.getString(R.string.app_is_gone));
            }
        } catch (RuntimeException e) {
            Log.w("iPain", "Can't change a shortcut", e);
        }
    }

    /**
     * Launchers cut a circle or another shape out of the middle, which is two
     * thirds of the picture. The rest only shows when it moves.
     */
    private static Bitmap draw(Bitmap icon, String letter) {
        int size = 432;
        float edge = size / 6f;
        Bitmap picture = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(picture);
        Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG | Paint.ANTI_ALIAS_FLAG);
        // Around the icon, the colors of its edge go on.
        fillCorners(icon);
        Shader.TileMode clamp = Shader.TileMode.CLAMP;
        BitmapShader shader = new BitmapShader(icon, clamp, clamp);
        Matrix matrix = new Matrix();
        matrix.setScale((size - 2 * edge) / icon.getWidth(), (size - 2 * edge) / icon.getHeight());
        matrix.postTranslate(edge, edge);
        shader.setLocalMatrix(matrix);
        paint.setShader(shader);
        canvas.drawPaint(paint);
        paint.setShader(null);
        if (!letter.isEmpty()) {
            paint.setColor(Color.WHITE);
            paint.setTypeface(Typeface.DEFAULT_BOLD);
            paint.setTextAlign(Paint.Align.CENTER);
            paint.setTextSize(size * 0.33f);
            float middle = (paint.ascent() + paint.descent()) / 2;
            canvas.drawText(letter, size / 2f, size / 2f - middle, paint);
        }
        return picture;
    }

    /** Icons have round corners in iPain, but here the launcher cuts them. */
    private static void fillCorners(Bitmap icon) {
        int width = icon.getWidth();
        int height = icon.getHeight();
        int[] row = new int[width];
        for (int y = 0; y < height; y++) {
            icon.getPixels(row, 0, width, 0, y, width, 1);
            int left = 0;
            while (left < width && Color.alpha(row[left]) < 255) {
                left++;
            }
            if (left == width) {
                continue;
            }
            int right = width - 1;
            while (Color.alpha(row[right]) < 255) {
                right--;
            }
            Arrays.fill(row, 0, left, row[left]);
            Arrays.fill(row, right + 1, width, row[right]);
            icon.setPixels(row, 0, width, 0, y, width, 1);
        }
    }
}
