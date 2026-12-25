package vn.robloxhub.remote;

import android.app.NotificationManager;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.IBinder;
import android.os.PowerManager;

/** Chạy nền để vẫn báo khi đã đóng app. */
public class WatchService extends Service implements Monitor.Listener {
    private PowerManager.WakeLock lock;
    private int next = 2;

    @Override
    public void onCreate() {
        super.onCreate();
        Notes.channel(this, Notes.WATCHING, "Đang theo dõi", 2);
        Notes.channel(this, Notes.ALERTS, "Tài khoản bị văng", 4);
        startForeground(1, Notes.build(this, Notes.WATCHING, "Đang theo dõi hub"));
        // Không giữ CPU thì tắt màn hình là ngừng hỏi hub.
        PowerManager power = (PowerManager) getSystemService(Context.POWER_SERVICE);
        lock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "robloxhub:watch");
        lock.acquire();
        Monitor.listener = this;
        Monitor.serviceRunning(this, true);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        return START_STICKY;
    }

    @Override
    public void onEvent(String text) {
        NotificationManager manager = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        manager.notify(next++, Notes.build(this, Notes.ALERTS, text));
    }

    @Override
    public void onDestroy() {
        Monitor.listener = null;
        Monitor.serviceRunning(this, false);
        if (lock.isHeld()) lock.release();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
