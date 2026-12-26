package vn.robloxhub.remote;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONArray;
import org.json.JSONObject;

/** Hỏi trạng thái hub vài giây một lần khi app đang mở hoặc đang chạy nền. */
final class Monitor {
    interface Listener {
        void onEvent(String text);
    }

    private static final long EVERY_MS = 5000;

    static volatile JSONArray accounts = new JSONArray();
    /** Rỗng = đang kết nối tốt. */
    static volatile String problem = "Đang kết nối…";
    static volatile long updated;
    /** Câu trả lời trạng thái mới nhất: công tắc, chủ đề, màu. */
    static volatile JSONObject last = new JSONObject();
    private static final Object WAKE = new Object();
    private static boolean poked;
    static volatile Listener listener;

    private static Thread thread;
    private static boolean screen;
    private static boolean service;

    static synchronized void screenVisible(Context c, boolean on) {
        screen = on;
        update(c);
    }

    static synchronized void serviceRunning(Context c, boolean on) {
        service = on;
        update(c);
    }

    static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences("hub", Context.MODE_PRIVATE);
    }

    static boolean paired(Context c) {
        return prefs(c).contains("token");
    }

    static synchronized void unpair(Context c) {
        prefs(c).edit().clear().apply();
        accounts = new JSONArray();
        last = new JSONObject();
        problem = "Đang kết nối…";
        updated = 0;
        update(c);
    }

    private static synchronized void update(Context c) {
        boolean want = (screen || service) && paired(c);
        if (want && thread == null) {
            final Context app = c.getApplicationContext();
            thread = new Thread() {
                @Override
                public void run() {
                    loop(app, this);
                }
            };
            thread.start();
        } else if (!want && thread != null) {
            thread.interrupt();
            thread = null;
        }
    }

    private static synchronized boolean current(Thread t) {
        return thread == t;
    }

    private static void loop(Context c, Thread self) {
        HubClient client = null;
        while (current(self)) {
            SharedPreferences p = prefs(c);
            String id = p.getString("id", "");
            String host = p.getString("host", "");
            try {
                if (client == null) client = new HubClient(host, HubClient.PORT, id, 10000);
                JSONObject ask = new JSONObject();
                ask.put("op", "status");
                ask.put("token", p.getString("token", ""));
                ask.put("since", p.getLong("seq", 0));
                JSONObject reply = new JSONObject(client.ask(ask.toString()));
                if (!current(self)) break;
                if (!reply.optBoolean("ok")) {
                    if ("DEVICE_UNPAIRED".equals(reply.optString("error")) || "unpaired".equals(reply.optString("error"))) {
                        unpair(c);
                        problem = "Thiết bị đã bị thu hồi. Hãy ghép đôi lại.";
                    } else {
                        problem = "Hub từ chối yêu cầu";
                    }
                } else {
                    apply(c, p, reply);
                }
            } catch (Exception e) {
                if (client != null) client.close();
                client = null;
                problem = "Không kết nối được hub. Hub có đang mở và cùng mạng không?";
                // Máy tính đổi IP trong mạng nhà: tìm lại theo mã hub.
                if (p.getBoolean("auto", false)) {
                    String found = HubClient.discover(id);
                    if (found != null && current(self)) p.edit().putString("host", found).apply();
                }
            }
            try {
                synchronized (WAKE) {
                    // Đang xem app thì hỏi dày hơn để thấy thay đổi từ máy tính.
                    if (!poked) WAKE.wait(screen ? 2000 : EVERY_MS);
                    poked = false;
                }
            } catch (InterruptedException e) {
                break;
            }
        }
        if (client != null) client.close();
    }

    interface Done {
        /** null = thành công. Gọi ở luồng nền. */
        void done(String error);
    }

    /** Gửi một lệnh điều khiển trên kết nối riêng rồi hỏi lại trạng thái ngay. */
    static void send(Context c, final JSONObject command, final Done done) {
        final SharedPreferences p = prefs(c);
        new Thread() {
            @Override
            public void run() {
                String error;
                try (HubClient client = new HubClient(p.getString("host", ""), HubClient.PORT, p.getString("id", ""), 15000)) {
                    command.put("op", "cmd");
                    command.put("token", p.getString("token", ""));
                    JSONObject reply = new JSONObject(client.ask(command.toString()));
                    if (reply.optBoolean("ok")) error = null;
                    else if ("bad_request".equals(reply.optString("error"))) error = "Hub trên máy tính là bản cũ.";
                    else {
                        error = reply.optString("message", "Hub đã bỏ ghép điện thoại này.");
                        if ("DEVICE_UNPAIRED".equals(reply.optString("error")) || "unpaired".equals(reply.optString("error"))) {
                            unpair(c);
                            problem = "Thiết bị đã bị thu hồi. Hãy ghép đôi lại.";
                        }
                    }
                } catch (Exception e) {
                    error = "Không gửi được, kiểm tra kết nối.";
                }
                synchronized (WAKE) {
                    poked = true;
                    WAKE.notifyAll();
                }
                done.done(error);
            }
        }.start();
    }

    private static void apply(Context c, SharedPreferences p, JSONObject reply) {
        long boot = reply.optLong("boot");
        long seq = reply.optLong("seq");
        boolean first = !p.contains("boot");
        if (!first && p.getLong("boot", 0) != boot) {
            // Hub mở lại: số thứ tự đếm từ đầu, lần sau lấy lại toàn bộ.
            p.edit().putLong("boot", boot).putLong("seq", 0).apply();
        } else {
            JSONArray events = reply.optJSONArray("events");
            // Lần đầu sau khi ghép: không báo lại chuyện cũ.
            for (int i = 0; !first && events != null && i < events.length(); i++) {
                Listener l = listener;
                JSONObject event = events.optJSONObject(i);
                if (l != null && event != null) l.onEvent(event.optString("text"));
            }
            // Đang chạy nền mới có người báo; chưa có thì giữ lại để báo sau.
            if (first || listener != null) p.edit().putLong("boot", boot).putLong("seq", seq).apply();
        }
        JSONArray list = reply.optJSONArray("accounts");
        accounts = list == null ? new JSONArray() : list;
        last = reply;
        JSONObject colors = reply.optJSONObject("colors");
        if (colors != null) {
            // Nhớ tên chủ đề và mùa lúc nhận màu, để lúc mất kết nối không giữ màu mùa đã qua.
            p.edit().putString("colors", colors.toString()).putString("theme", reply.optString("theme", "system"))
                    .putString("colors_season", Season.now(c)).apply();
        }
        // Công tắc hiệu ứng theo hub, nhớ lại để dùng khi mất kết nối.
        JSONArray switches = reply.optJSONArray("switches");
        for (int i = 0; switches != null && i < switches.length(); i++) {
            JSONObject s = switches.optJSONObject(i);
            String key = s == null ? "" : s.optString("key");
            if (key.equals("tuyet") || key.equals("den_noel")) p.edit().putBoolean(key, s.optBoolean("on")).apply();
        }
        updated = System.currentTimeMillis();
        problem = "";
    }
}
