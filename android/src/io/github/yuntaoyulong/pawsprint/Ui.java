package io.github.yuntaoyulong.pawsprint;

import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.content.res.ColorStateList;
import android.util.LruCache;
import android.view.*;
import android.widget.*;
import java.io.IOException;
import java.io.InputStream;

final class Ui {
    static final int INK = 0xff1c342e, PINE = 0xff225348, MUTED = 0xff62736b;
    static final int MILK = 0xfffffef9, MINT = 0xffdeebdc, LINE = 0xffe5e7df;
    static final int MATCH = -1, WRAP = -2;
    static final int[] SIZES = {60, 80, 104};
    static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences("home", Context.MODE_PRIVATE);
    }
    static int dp(Context c, float n) {
        return Math.round(c.getResources().getDisplayMetrics().density * n);
    }
    static GradientDrawable rounded(Context c, int colour, int radius) {
        GradientDrawable bg = new GradientDrawable();
        bg.setCornerRadius(dp(c, radius));
        bg.setColor(colour);
        return bg;
    }
    static void tap(View view, int colour, int radius, View.OnClickListener handler) {
        Context c = view.getContext();
        view.setBackground(new RippleDrawable(ColorStateList.valueOf(0x22769a8b),
                rounded(c, colour, radius), rounded(c, 0xffffffff, radius)));
        view.setOnClickListener(handler);
        view.setFocusable(true);
    }
    static TextView label(Context c, String text, int size, int colour, boolean bold) {
        TextView v = new TextView(c);
        v.setText(text);
        v.setTextSize(size);
        v.setTextColor(colour);
        v.setGravity(Gravity.CENTER_VERTICAL);
        v.setIncludeFontPadding(false);
        if (bold) v.setTypeface(Typeface.DEFAULT_BOLD);
        return v;
    }
    static LinearLayout line(Context c, boolean vertical) {
        LinearLayout row = new LinearLayout(c);
        row.setOrientation(vertical ? LinearLayout.VERTICAL : LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        return row;
    }
    static LinearLayout.LayoutParams grow(int h) {
        return new LinearLayout.LayoutParams(0, h, 1);
    }
    static final class Frames {
        private final Context context;
        private final LruCache<Integer, Bitmap> cache = new LruCache<>(6);
        private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG | Paint.ANTI_ALIAS_FLAG);
        private final Rect src = new Rect();
        private final RectF dest = new RectF();
        Frames(Context c) { context = c.getApplicationContext(); }
        Bitmap load(String file) {
            try (InputStream stream = context.getAssets().open(file)) {
                return BitmapFactory.decodeStream(stream);
            } catch (IOException e) { throw new IllegalStateException(file, e); }
        }
        void draw(Canvas canvas, int cell, float cx, float cy, float size) {
            int row = cell / 8, left = (cell % 8) * 128;
            Bitmap map = cache.get(row);
            if (map == null) {
                map = load("rows/" + row + ".png");
                cache.put(row, map);
            }
            src.set(left, 0, left + 128, 128);
            float r = size / 2;
            dest.set(cx - r, cy - r, cx + r, cy + r);
            canvas.drawBitmap(map, src, dest, paint);
        }
        void clear() { cache.evictAll(); }
    }
}
