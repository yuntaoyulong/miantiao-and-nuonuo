package io.github.yuntaoyulong.pawsprint;

import android.animation.ValueAnimator;
import android.content.*;
import android.graphics.*;
import android.graphics.drawable.Drawable;
import android.os.*;
import android.util.DisplayMetrics;
import android.view.*;
import android.view.animation.DecelerateInterpolator;
import android.widget.*;
import static android.view.WindowManager.LayoutParams.*;
import static io.github.yuntaoyulong.pawsprint.Ui.*;

/** Only the pet and, while open, the small control strip receive touch input. */
final class FloatingPet extends View {
    private final WindowManager wm;
    private final SharedPreferences prefs;
    private final WindowManager.LayoutParams box;
    private final Rect area=new Rect();
    private final Frames atlas;
    private final PetMotion motion=new PetMotion(now());
    private final Drawable paw;
    private final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Runnable stop;
    private final int slop;
    private float density;
    private View menu;
    private ValueAnimator slide;
    private boolean compact, added, moved, held, pressed, waitTap;
    private float downX,downY;
    private int startX,startY,turn;
    private final Runnable tick=this::invalidate;
    private final Runnable dismiss=this::hideMenu;
    private final Runnable oneTap=()->{
        waitTap=false;
        int[] rows={33,34,35,38,42,20};
        play(rows[turn++ % rows.length]);
    };
    private final Runnable hold=()->{
        if(pressed && !moved) {
            held=true;
            performLongClick();
        }
    };

    private static long now() { return SystemClock.uptimeMillis(); }
    private int d(float n) { return dp(getContext(),n); }
    private static int clamp(int n,int min,int max) { return Math.max(min,Math.min(n,max)); }

    FloatingPet(Context c,Runnable onStop) {
        super(c);
        stop=onStop;
        wm=c.getSystemService(WindowManager.class);
        prefs=prefs(c);
        atlas=new Frames(c);
        paw=c.getDrawable(R.drawable.paw);
        slop=ViewConfiguration.get(c).getScaledTouchSlop();
        box=params("PawSprint",1,1);
        setClickable(true);
        setLongClickable(true);
        setOnLongClickListener(v->{
            cancelTaps();
            performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
            showMenu();
            return true;
        });
        setOnClickListener(v->{
            if(compact) collapse(false);
            else if(waitTap) {
                cancelTaps();
                play(23);
            } else {
                waitTap=true;
                postDelayed(oneTap,ViewConfiguration.getDoubleTapTimeout());
            }
        });
        motion.play(20,now());
    }
    private WindowManager.LayoutParams params(String name,int width,int height) {
        WindowManager.LayoutParams lp=new WindowManager.LayoutParams(width,height,
                TYPE_APPLICATION_OVERLAY,FLAG_NOT_FOCUSABLE|FLAG_NOT_TOUCH_MODAL|FLAG_LAYOUT_IN_SCREEN,
                PixelFormat.TRANSLUCENT);
        lp.gravity=Gravity.TOP|Gravity.LEFT;
        lp.setTitle(name);
        if(Build.VERSION.SDK_INT>=30) {
            lp.setFitInsetsTypes(0);
            lp.layoutInDisplayCutoutMode=LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        } else if(Build.VERSION.SDK_INT>=28) {
            lp.layoutInDisplayCutoutMode=LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        }
        return lp;
    }
    void attach() {
        configure();
        wm.addView(this,box);
        added=true;
    }
    void detach() {
        cancel();
        removeCallbacks(tick);
        atlas.clear();
        if(added) { added=false; wm.removeViewImmediate(this); }
    }
    void visible(boolean on) {
        if(!on) {
            cancel();
            removeCallbacks(tick);
            setVisibility(INVISIBLE);
            atlas.clear();
        } else {
            setVisibility(VISIBLE);
            invalidate();
        }
    }
    private void cancelTaps() {
        waitTap=false;
        removeCallbacks(oneTap);
        removeCallbacks(hold);
    }
    private void cancel() {
        if(slide!=null) { slide.cancel(); slide=null; }
        cancelTaps();
        hideMenu();
        pressed=false;
        motion.release(now());
    }
    private void safeArea() {
        density=getResources().getDisplayMetrics().density;
        if(Build.VERSION.SDK_INT>=30) {
            WindowMetrics metrics=wm.getCurrentWindowMetrics();
            Rect bounds=metrics.getBounds();
            WindowInsets bars=metrics.getWindowInsets();
            Insets i=bars.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars()|
                WindowInsets.Type.displayCutout()|WindowInsets.Type.mandatorySystemGestures());
            area.set(i.left,i.top,bounds.width()-i.right,bounds.height()-i.bottom);
        } else {
            DisplayMetrics display=new DisplayMetrics();
            wm.getDefaultDisplay().getRealMetrics(display);
            WindowInsets i=getRootWindowInsets();
            area.set(i==null?0:i.getStableInsetLeft(),i==null?d(28):i.getStableInsetTop(),
                    display.widthPixels-(i==null?0:i.getStableInsetRight()),
                    display.heightPixels-(i==null?d(48):i.getStableInsetBottom()));
        }
        area.inset(d(4),d(5));
    }
    void configure() {
        cancel();
        safeArea();
        int size=d(compact ? 44 : SIZES[clamp(prefs.getInt("size",1),0,2)]);
        box.width=box.height=Math.min(size,Math.min(area.width(),area.height()));
        float x=prefs.getFloat("x",1f),y=prefs.getFloat("y",.20f);
        if(prefs.getBoolean("snap",true) || compact) x=x<.5f?0f:1f;
        box.x=area.left+Math.round((area.width()-box.width)*x);
        box.y=area.top+Math.round((area.height()-box.height)*y);
        setContentDescription(compact?"猫爪，轻点展开":"面条和糯糯，点按逗猫，双击喂食，长按打开菜单");
        if(added) update();
        invalidate();
    }
    @Override public WindowInsets onApplyWindowInsets(WindowInsets insets) {
        Rect old=new Rect(area);
        safeArea();
        if(added && !old.equals(area)) post(this::configure);
        return insets;
    }
    private void update() {
        if(!added) return;
        try { wm.updateViewLayout(this,box); }
        catch(SecurityException | WindowManager.BadTokenException e) { stop.run(); }
    }
    private void save() {
        float x=(box.x-area.left)/(float)Math.max(1,area.width()-box.width);
        float y=(box.y-area.top)/(float)Math.max(1,area.height()-box.height);
        prefs.edit().putFloat("x",x).putFloat("y",y).apply();
    }
    private void collapse(boolean on) {
        compact=on;
        configure();
        if(!on) play(20);
    }
    private void play(int row) {
        motion.play(row,now());
        invalidate();
    }
    @Override protected void onDraw(Canvas c) {
        removeCallbacks(tick);
        if(!added || getVisibility()!=VISIBLE) return;
        if(compact) {
            float half=getWidth()/2f;
            ink.setColor(0xc2225348);
            c.drawCircle(half,half,half-d(2),ink);
            ink.setStyle(Paint.Style.STROKE);
            ink.setStrokeWidth(d(1));
            ink.setColor(0x7affffff);
            c.drawCircle(half,half,half-d(2),ink);
            ink.setStyle(Paint.Style.FILL);
            paw.setBounds(d(10),d(10),getWidth()-d(10),getHeight()-d(10));
            paw.draw(c);
            return;
        }
        long t=now();
        atlas.draw(c,motion.cell(t),getWidth()/2f,getHeight()/2f,getWidth());
        postDelayed(tick,Math.max(16,motion.delay(t)));
    }

    private void moveTo(int x,int y) {
        x=clamp(x,area.left,area.right-box.width);
        y=clamp(y,area.top,area.bottom-box.height);
        if(x==box.x && y==box.y) return;
        if(!compact) motion.move((x-box.x)/density,(y-box.y)/density,now());
        box.x=x; box.y=y;
        update(); invalidate();
    }
    private void finishDrag() {
        motion.release(now());
        invalidate();
        save();
    }
    private void settle() {
        int edge=box.x+box.width/2<area.centerX()?area.left:area.right-box.width;
        if((!compact && !prefs.getBoolean("snap",true)) || Math.abs(edge-box.x)<d(2)) {
            finishDrag(); return;
        }
        slide=ValueAnimator.ofInt(box.x,edge);
        slide.setDuration(clamp((int)(125+Math.abs(edge-box.x)/density),140,320));
        slide.setInterpolator(new DecelerateInterpolator());
        slide.addUpdateListener(anim->{
            moveTo((Integer)anim.getAnimatedValue(),box.y);
            if(anim.getAnimatedFraction()>=1f) finishDrag();
        });
        slide.start();
    }
    @Override public boolean onTouchEvent(MotionEvent event) {
        int action=event.getActionMasked();
        if(action==MotionEvent.ACTION_DOWN) {
            if(slide!=null) { slide.cancel(); slide=null; }
            hideMenu();
            downX=event.getRawX(); downY=event.getRawY();
            startX=box.x; startY=box.y;
            moved=held=false; pressed=true;
            removeCallbacks(oneTap);
            postDelayed(hold,ViewConfiguration.getLongPressTimeout());
            return true;
        }
        if(!pressed) return true;
        if(action==MotionEvent.ACTION_CANCEL || action==MotionEvent.ACTION_POINTER_DOWN) {
            boolean drag=moved;
            cancel();
            if(drag) settle();
            return true;
        }
        if(action!=MotionEvent.ACTION_MOVE && action!=MotionEvent.ACTION_UP) return true;
        float dx=event.getRawX()-downX,dy=event.getRawY()-downY;
        if(!held && !moved && dx*dx+dy*dy>slop*slop) {
            cancelTaps();
            moved=true;
            motion.begin(now());
        }
        if(moved) moveTo(startX+Math.round(dx),startY+Math.round(dy));
        if(action==MotionEvent.ACTION_UP) {
            pressed=false;
            removeCallbacks(hold);
            if(moved) settle();
            else if(!held) performClick();
        }
        return true;
    }

    private void hideMenu() {
        removeCallbacks(dismiss);
        if(menu!=null) { wm.removeViewImmediate(menu); menu=null; }
    }
    private void showMenu() {
        hideMenu();
        Context c=getContext();
        LinearLayout group=line(c,false);
        android.graphics.drawable.GradientDrawable panel=rounded(c,0xdd18332e,24);
        panel.setStroke(d(1),0x4cffffff);
        group.setBackground(panel);
        group.setPadding(d(5),d(4),d(5),d(4));
        String[] captions={"喂食","玩球","睡觉",compact?"展开":"收起","关闭"};
        int width=Math.min(d(276),area.width()),height=d(56);
        for(int i=0;i<captions.length;i++) {
            final int index=i;
            TextView item=label(c,captions[i],14,i==4?0xffffc6ae:MILK,true);
            item.setGravity(Gravity.CENTER);
            tap(item,0,18,v->{
                hideMenu();
                if(index==4) { stop.run(); return; }
                if(index==3) { collapse(!compact); return; }
                if(compact) collapse(false);
                play(new int[]{23,21,24}[index]);
            });
            group.addView(item,grow(MATCH));
        }
        WindowManager.LayoutParams lp=params("PawSprint actions",width,height);
        lp.flags |= FLAG_WATCH_OUTSIDE_TOUCH;
        lp.x=clamp(box.x+(box.width-width)/2,area.left,area.right-width);
        int above=box.y-height-d(5);
        lp.y=above>=area.top?above:box.y+box.height+d(5);
        group.setOnTouchListener((v,e)->{
            if(e.getActionMasked()==MotionEvent.ACTION_OUTSIDE) post(dismiss);
            return false;
        });
        try {
            wm.addView(group,lp);
            menu=group;
            postDelayed(dismiss,5500);
        } catch(SecurityException | WindowManager.BadTokenException e) { stop.run(); }
    }
}
