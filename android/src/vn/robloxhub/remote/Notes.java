package vn.robloxhub.remote;

import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.os.Build;

/** Dựng thông báo. Kênh thông báo (Android 8+) gọi qua reflection để build được với SDK cũ. */
final class Notes {
    static final String WATCHING = "watching";
    static final String ALERTS = "alerts";

    static void channel(Context c, String id, String name, int importance) {
        if (Build.VERSION.SDK_INT < 26) return;
        try {
            Class<?> type = Class.forName("android.app.NotificationChannel");
            Object channel = type.getConstructor(String.class, CharSequence.class, int.class)
                    .newInstance(id, name, importance);
            NotificationManager.class.getMethod("createNotificationChannel", type)
                    .invoke(c.getSystemService(Context.NOTIFICATION_SERVICE), channel);
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    static Notification build(Context c, String channel, String text) {
        Notification.Builder b = new Notification.Builder(c)
                .setSmallIcon(android.R.drawable.stat_notify_sync)
                .setContentTitle("Roblox Hub")
                .setContentText(text)
                .setStyle(new Notification.BigTextStyle().bigText(text))
                // 0x04000000 = FLAG_IMMUTABLE.
                .setContentIntent(PendingIntent.getActivity(c, 0, new Intent(c, MainActivity.class), 0x04000000));
        if (ALERTS.equals(channel)) b.setAutoCancel(true).setDefaults(Notification.DEFAULT_ALL);
        if (Build.VERSION.SDK_INT >= 26) {
            try {
                Notification.Builder.class.getMethod("setChannelId", String.class).invoke(b, channel);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        }
        return b.build();
    }
}
