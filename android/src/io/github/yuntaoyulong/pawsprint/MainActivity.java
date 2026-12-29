package io.github.yuntaoyulong.pawsprint;

import android.Manifest;
import android.app.*;
import android.content.*;
import android.content.pm.PackageManager;
import android.graphics.*;
import android.net.Uri;
import android.os.*;
import android.provider.Settings;
import android.view.*;
import android.widget.*;
import static io.github.yuntaoyulong.pawsprint.Ui.*;

public final class MainActivity extends Activity {
    private Frames atlas;
    private Portrait portrait;
    private SharedPreferences prefs;
    private TextView status, button, hint;
    private Switch snap;
    private final TextView[] sizes = new TextView[3];
    private boolean awaitingOverlay;
    private int preview;

    private int d(int n) { return dp(this,n); }
    private void add(LinearLayout box,View child,int height,int gap) {
        LinearLayout.LayoutParams params=new LinearLayout.LayoutParams(MATCH,height>0?d(height):height);
        params.topMargin=d(gap);
        box.addView(child,params);
    }
    @Override public void onCreate(Bundle saved) {
        super.onCreate(saved);
        prefs=prefs(this);
        atlas=new Frames(this);
        awaitingOverlay=saved!=null && saved.getBoolean("overlay");
        if (Build.VERSION.SDK_INT>=30) getWindow().setDecorFitsSystemWindows(false);
        ScrollView page=new ScrollView(this);
        page.setFillViewport(true);
        page.setOverScrollMode(View.OVER_SCROLL_IF_CONTENT_SCROLLS);
        if (Build.VERSION.SDK_INT>=30) {
            page.setOnApplyWindowInsetsListener((v,insets)->{
                Insets i=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout());
                v.setPadding(i.left,i.top,i.right,i.bottom);
                return insets;
            });
        }
        LinearLayout body=line(this,true);
        body.setGravity(Gravity.TOP);
        int pad=Math.max(20,(getResources().getConfiguration().screenWidthDp-454)/2);
        body.setPadding(d(pad),d(20),d(pad),d(22));
        page.addView(body, MATCH,WRAP);

        LinearLayout title=line(this,false);
        TextView name=label(this,"面条和糯糯",25,INK,true);
        title.addView(name,grow(WRAP));
        status=label(this,"",12,PINE,true);
        status.setPadding(d(11),d(7),d(11),d(7));
        title.addView(status);
        add(body,title,WRAP,0);

        portrait=new Portrait(this,atlas);
        portrait.setOnClickListener(v->{
            int[] rows={20,21,23,35,41,24};
            portrait.play(rows[preview++ % rows.length]);
        });
        add(body,portrait,Math.min(244, Math.max(164,
                (getResources().getConfiguration().screenWidthDp-2*pad)*59/100)),16);
        button=label(this,"开启悬浮窗",17,MILK,true);
        button.setGravity(Gravity.CENTER);
        add(body,button,54,16);
        hint=label(this,"",13,MUTED,false);
        hint.setLineSpacing(d(2),1);
        hint.setGravity(Gravity.CENTER);
        add(body,hint,WRAP,10);

        LinearLayout options=line(this,true);
        options.setBackground(rounded(this,MILK,21));
        options.setPadding(d(17),d(2),d(13),d(2));
        LinearLayout choose=line(this,false);
        choose.addView(label(this,"猫咪大小",15,INK,true),grow(WRAP));
        LinearLayout segments=line(this,false);
        segments.setBackground(rounded(this,0xffeef1e9,20));
        segments.setPadding(d(3),d(3),d(3),d(3));
        for(int i=0;i<3;i++) {
            sizes[i]=label(this,new String[]{"小","中","大"}[i],14,INK,true);
            sizes[i].setGravity(Gravity.CENTER);
            segments.addView(sizes[i],d(42),d(32));
        }
        choose.addView(segments);
        add(options,choose,63,0);
        View divider=new View(this); divider.setBackgroundColor(LINE);
        options.addView(divider,MATCH,1);
        LinearLayout dock=line(this,false);
        dock.addView(label(this,"松手自动贴边",15,INK,true),grow(WRAP));
        snap=new Switch(this);
        snap.setContentDescription("松手自动贴边");
        snap.setChecked(prefs.getBoolean("snap",true));
        snap.setOnCheckedChangeListener((b,on)->{
            prefs.edit().putBoolean("snap",on).apply();
            PetService.adjust();
        });
        dock.setOnClickListener(v->snap.toggle());
        dock.addView(snap);
        add(options,dock,60,0);
        add(body,options,WRAP,20);
        updateSizes();

        add(body,label(this,"和它们玩",16,INK,true),WRAP,23);
        LinearLayout guide=line(this,false);
        String[] top={"拖动","单击","双击","长按"};
        String[] note={"跟手跑","逗猫","喂食","开菜单"};
        for(int i=0;i<4;i++) {
            LinearLayout item=line(this,true);
            item.setGravity(Gravity.CENTER);
            item.addView(label(this,top[i],14,PINE,true),WRAP,WRAP);
            TextView sub=label(this,note[i],12,MUTED,false);
            sub.setPadding(0,d(6),0,0); item.addView(sub,WRAP,WRAP);
            guide.addView(item,grow(d(68)));
            if(i<3) {
                View split=new View(this); split.setBackgroundColor(0xffd5e1d6);
                guide.addView(split,1,d(26));
            }
        }
        guide.setBackground(rounded(this,0xffe8eee4,18));
        add(body,guide,WRAP,11);
        TextView caption=label(this,"轻点上图试玩。长按浮窗可收成猫爪，轻点展开。",13,MUTED,false);
        caption.setLineSpacing(d(3),1);
        add(body,caption,WRAP,12);
        setContentView(page);
    }
    private void updateSizes() {
        int choice=prefs.getInt("size",1);
        for(int i=0;i<3;i++) {
            final int n=i;
            TextView v=sizes[i];
            v.setSelected(choice==i);
            v.setTextColor(choice==i?MILK:MUTED);
            tap(v,choice==i?PINE:0,18,click->{
                prefs.edit().putInt("size",n).apply();
                updateSizes();
                PetService.adjust();
            });
        }
    }
    private void refresh() {
        boolean enabled=PetService.running();
        status.setText(enabled?"●  陪伴中":"未开启");
        status.setTextColor(enabled?PINE:MUTED);
        status.setBackground(rounded(this,enabled?MINT:0xffe9eae2,18));
        button.setText(enabled?"关闭悬浮窗":"开启悬浮窗");
        button.setTextColor(enabled?PINE:MILK);
        tap(button,enabled?MINT:PINE,18,v->{
            if(PetService.running()) {
                stopService(new Intent(this,PetService.class));
            } else if(!Settings.canDrawOverlays(this)) {
                awaitingOverlay=true;
                try {
                    startActivity(new Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                            Uri.parse("package:"+getPackageName())));
                } catch(ActivityNotFoundException unavailable) {
                    awaitingOverlay=false;
                    Toast.makeText(this,"请在系统设置中为面条和糯糯开启悬浮窗权限",Toast.LENGTH_LONG).show();
                }
            } else enable();
        });
        hint.setText(enabled?"切到其他应用，两只猫也会跟着你。":
            Settings.canDrawOverlays(this)?"已获得悬浮窗权限，随时可以开启。":"请在系统设置里为「面条和糯糯」开启悬浮窗权限");
    }
    private void enable() {
        if(Build.VERSION.SDK_INT>=33 && !prefs.getBoolean("asked",false)
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)!=PackageManager.PERMISSION_GRANTED) {
            prefs.edit().putBoolean("asked",true).apply();
            requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS},21);
        } else startCats();
    }
    @Override public void onRequestPermissionsResult(int request,String[] permissions,int[] results) {
        super.onRequestPermissionsResult(request,permissions,results);
        if(request==21 && !isFinishing()) startCats();
    }
    private void startCats() {
        if(!Settings.canDrawOverlays(this)) { refresh(); return; }
        try {
            startForegroundService(new Intent(this,PetService.class));
        } catch(IllegalStateException | SecurityException e) {
            Toast.makeText(this,"系统未允许启动，请检查悬浮窗和后台运行设置。",Toast.LENGTH_LONG).show();
        }
    }
    @Override protected void onSaveInstanceState(Bundle state) {
        state.putBoolean("overlay",awaitingOverlay);
        super.onSaveInstanceState(state);
    }
    @Override protected void onResume() {
        super.onResume();
        PetService.listener=this::refresh;
        refresh();
        if(awaitingOverlay) {
            awaitingOverlay=false;
            if(Settings.canDrawOverlays(this)) enable();
        }
    }
    @Override protected void onPause() {
        PetService.listener=null;
        super.onPause();
    }
    @Override protected void onStop() {
        super.onStop();
        atlas.clear();
    }
}
