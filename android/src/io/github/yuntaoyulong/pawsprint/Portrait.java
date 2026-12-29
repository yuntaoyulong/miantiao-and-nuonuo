package io.github.yuntaoyulong.pawsprint;

import android.content.Context;
import android.graphics.*;
import android.os.SystemClock;
import android.view.View;
import static io.github.yuntaoyulong.pawsprint.Ui.*;

/** A little sunlit window. Preview interactions before granting access. */
final class Portrait extends View {
    private final Frames frames;
    private final Bitmap portrait;
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final PetMotion motion = new PetMotion(0);
    private long until;
    private final Path edge = new Path();
    private final RectF dst = new RectF();
    private final Runnable refresh = this::invalidate;

    Portrait(Context context, Frames atlas) {
        super(context);
        frames = atlas;
        portrait = atlas.load("greeting.png");
        setContentDescription("面条和糯糯，轻点预览不同动作");
    }
    void play(int row) {
        long now = SystemClock.uptimeMillis();
        motion.play(row, now);
        until = now + (row == 23 ? 6750 : row == 21 ? 2960 : row == 24 ? 4000 :
                row == 20 ? 2400 : row == 35 ? 760 : 1520);
        invalidate();
    }
    @Override protected void onDetachedFromWindow() {
        removeCallbacks(refresh);
        super.onDetachedFromWindow();
    }
    private void hill(Canvas c, float w, float h, int color, float a, float b, float d) {
        edge.reset();
        edge.moveTo(0,h*a);
        edge.cubicTo(w*.36f,h*b, w*.68f,h*(d+.18f),w,h*d);
        edge.lineTo(w,h);
        edge.lineTo(0,h);
        edge.close();
        p.setColor(color);
        c.drawPath(edge,p);
    }
    private void sprig(Canvas c, float x, float base, float height, int shade, int side) {
        c.save();
        c.translate(x,base);
        c.scale(side*height, height);
        p.setColor(shade);
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeWidth(.018f);
        edge.reset(); edge.moveTo(0,0); edge.quadTo(.11f,-.52f,-.20f,-.92f);
        c.drawPath(edge,p);
        p.setStyle(Paint.Style.FILL);
        for (int i=0; i<5; i++) {
            float t = .25f + .16f*i;
            c.save(); c.translate(.22f*t-.42f*t*t,-t);
            c.rotate(i==4 ? -38 : i%2==0 ? 39 : -63);
            c.drawOval(-.075f,-.34f,.075f,0,p);
            c.restore();
        }
        c.restore();
    }
    @Override protected void onDraw(Canvas c) {
        float w=getWidth(),h=getHeight();
        int radius=dp(getContext(),24);
        edge.reset();
        edge.addRoundRect(0,0,w,h,radius,radius,Path.Direction.CW);
        c.save();
        c.clipPath(edge);
        p.setShader(new LinearGradient(0,0,0,h,0xfff6dfb8,0xffffefd3,Shader.TileMode.CLAMP));
        c.drawRect(0,0,w,h,p);
        p.setShader(null);
        p.setColor(0xfffff9db); c.drawCircle(w*.79f,h*.29f,h*.16f,p);
        hill(c,w,h,0xffe3cca0,.47f,.37f,.43f);
        hill(c,w,h,0xffc5c69f,.64f,.56f,.34f);
        hill(c,w,h,0xffa5b797,.55f,.42f,.64f);
        sprig(c,w*.078f,h*.88f,h*.43f,0xff709681,1);
        sprig(c,w*.94f,h*.91f,h*.38f,0xff658b79,-1);
        sprig(c,w*.865f,h*.89f,h*.24f,0xff83a68a,1);
        hill(c,w,h,0xffebe3c9,.82f,.72f,.77f);
        p.setColor(0x1e634532);
        c.drawOval(w*.22f,h*.82f,w*.78f,h*.91f,p);
        long now=SystemClock.uptimeMillis();
        removeCallbacks(refresh);
        if (now < until) {
            frames.draw(c,motion.cell(now),w*.5f,h*.44f,Math.min(w*.72f,h*1.06f));
            postDelayed(refresh,Math.min(until-now,motion.delay(now)));
        } else {
            float dw=Math.min(h*1.17f,w*.695f);
            dst.set((w-dw)/2,h*.884f-dw*portrait.getHeight()/portrait.getWidth(),(w+dw)/2,h*.884f);
            p.setAlpha(255);
            c.drawBitmap(portrait,null,dst,p);
        }
        c.restore();
    }
}
