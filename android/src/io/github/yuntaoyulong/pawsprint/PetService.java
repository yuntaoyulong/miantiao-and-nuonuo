package io.github.yuntaoyulong.pawsprint;

import android.app.*;
import android.content.*;
import android.hardware.display.DisplayManager;
import android.os.*;
import android.provider.Settings;
import android.view.*;
import android.widget.Toast;
import static android.view.WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY;

/** Runs only on explicit start. The process exposes no remote interface. */
public final class PetService extends Service {
    private static final String CHANNEL="companion";
    private static final String STOP="io.github.yuntaoyulong.pawsprint.STOP";
    private static PetService active;
    static Runnable listener;
    private FloatingPet pet;
    private boolean watching;

    static boolean running() { return active!=null; }
    static void adjust() { if(active!=null) active.pet.configure(); }
    private void signal() { if(listener!=null) listener.run(); }

    private final BroadcastReceiver screen = new BroadcastReceiver() {
        @Override public void onReceive(Context c,Intent event) {
            if(pet!=null) pet.visible(unlocked());
        }
    };
    private boolean unlocked() {
        return getSystemService(PowerManager.class).isInteractive() &&
                !getSystemService(KeyguardManager.class).isKeyguardLocked();
    }
    private final Handler main=new Handler(Looper.getMainLooper());
    private final AppOpsManager.OnOpChangedListener permission=(op,pkg)->main.post(()->{
        if(active==this && !Settings.canDrawOverlays(this)) stopSelf();
    });

    private Notification notice() {
        NotificationManager nm=getSystemService(NotificationManager.class);
        NotificationChannel channel=new NotificationChannel(CHANNEL,"桌面陪伴",NotificationManager.IMPORTANCE_LOW);
        channel.setShowBadge(false);
        nm.createNotificationChannel(channel);
        int immutable=PendingIntent.FLAG_UPDATE_CURRENT|PendingIntent.FLAG_IMMUTABLE;
        PendingIntent open=PendingIntent.getActivity(this,0,new Intent(this,MainActivity.class)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP),immutable);
        PendingIntent stop=PendingIntent.getService(this,1,new Intent(this,PetService.class)
                .setAction(STOP),immutable);
        return new Notification.Builder(this,CHANNEL)
            .setSmallIcon(R.drawable.paw).setColor(Ui.PINE)
            .setContentTitle("面条和糯糯正在陪你")
            .setContentText("拖动小猫换位置，长按打开菜单")
            .setContentIntent(open).setOngoing(true).setShowWhen(false)
            .addAction(new Notification.Action.Builder((android.graphics.drawable.Icon)null,"关闭悬浮窗",stop).build())
            .build();
    }
    @Override public int onStartCommand(Intent intent,int flags,int id) {
        if(intent==null || STOP.equals(intent.getAction()) || !Settings.canDrawOverlays(this)) {
            stopSelf();
            return START_NOT_STICKY;
        }
        if(active==this) return START_NOT_STICKY;
        try {
            startForeground(5,notice());
            Context window=this;
            if(Build.VERSION.SDK_INT>=30) {
                Display display=getSystemService(DisplayManager.class).getDisplay(Display.DEFAULT_DISPLAY);
                window=createDisplayContext(display).createWindowContext(TYPE_APPLICATION_OVERLAY,null);
            }
            pet=new FloatingPet(window,this::stopSelf);
            pet.attach();
            IntentFilter screenEvents=new IntentFilter();
            screenEvents.addAction(Intent.ACTION_SCREEN_OFF);
            screenEvents.addAction(Intent.ACTION_SCREEN_ON);
            screenEvents.addAction(Intent.ACTION_USER_PRESENT);
            if(Build.VERSION.SDK_INT>=33) registerReceiver(screen,screenEvents,Context.RECEIVER_NOT_EXPORTED);
            else registerReceiver(screen,screenEvents);
            watching=true;
            getSystemService(AppOpsManager.class).startWatchingMode(
                AppOpsManager.OPSTR_SYSTEM_ALERT_WINDOW,getPackageName(),permission);
            pet.visible(unlocked());
            active=this;
            signal();
        } catch(SecurityException | WindowManager.BadTokenException | IllegalStateException e) {
            android.util.Log.e("PawSprint","Unable to start companion",e);
            Toast.makeText(this,"无法显示小猫，请确认系统已允许悬浮窗。",Toast.LENGTH_LONG).show();
            stopSelf();
        }
        return START_NOT_STICKY;
    }
    @Override public void onConfigurationChanged(android.content.res.Configuration config) {
        super.onConfigurationChanged(config);
        if(pet!=null) pet.configure();
    }
    @Override public IBinder onBind(Intent intent) { return null; }
    @Override public void onDestroy() {
        if(active==this) active=null;
        if(watching) {
            unregisterReceiver(screen);
            getSystemService(AppOpsManager.class).stopWatchingMode(permission);
        }
        main.removeCallbacksAndMessages(null);
        if(pet!=null) pet.detach();
        stopForeground(STOP_FOREGROUND_REMOVE);
        signal();
        super.onDestroy();
    }
}
