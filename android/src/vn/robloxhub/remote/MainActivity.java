package vn.robloxhub.remote;

import android.app.Activity;
import android.content.ComponentName;
import android.content.pm.PackageManager;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.content.res.ColorStateList;
import android.content.Intent;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.text.InputType;
import android.view.View;
import android.widget.Button;
import android.widget.CompoundButton;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.Scanner;

public class MainActivity extends Activity {
    // Được thay ngay trong theme(): màu của hub khi đã kết nối, chưa có thì theo mùa hoặc sáng/tối của máy.
    private int bg = 0xFF0F1A16, card = 0xFF1B2F26, textColor = 0xFFF6F1E4, muted = 0xFFA9BCAE,
            accent = 0xFFD6333F, onAccent = 0xFFFFFFFF, buttonColor = 0xFF2A4537,
            good = 0xFF4CC38A, bad = 0xFFFF6B6B;
    private ScrollView scroll;
    private SeasonView backdrop, effects;
    private HeaderView header;
    private View sky;
    private Decor.Footer footer;
    private String season = "";
    /** Đủ để lời chúc hai dòng, giống thanh trên 56 px của hub. */
    private static final int BAR_DP = 56;

    private final Handler handler = new Handler();
    private LinearLayout root;
    private TextView state;
    private LinearLayout list;
    private String drawn = "";

    private final Runnable refresh = new Runnable() {
        @Override
        public void run() {
            draw();
            handler.postDelayed(this, 1000);
        }
    };

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        root = column();
        // Chừa chỗ cho dây treo dưới thanh trên.
        root.setPadding(dp(16), dp(22), dp(16), dp(16));
        scroll.addView(root);
        backdrop = new SeasonView(this, true);
        effects = new SeasonView(this, false);
        header = new HeaderView(this);
        sky = new View(this);
        footer = new Decor.Footer(this);
        FrameLayout body = new FrameLayout(this);
        body.addView(scroll);
        LinearLayout page = column();
        page.addView(header, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(BAR_DP)));
        page.addView(body, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1));
        FrameLayout frame = new FrameLayout(this);
        frame.setFitsSystemWindows(true);
        frame.addView(backdrop);
        frame.addView(page);
        frame.addView(effects);
        setContentView(frame);
        show();
    }

    @Override
    protected void onStart() {
        super.onStart();
        Monitor.screenVisible(this, true);
        handler.post(refresh);
    }

    @Override
    protected void onStop() {
        handler.removeCallbacks(refresh);
        Monitor.screenVisible(this, false);
        super.onStop();
        seasonIcon();
    }

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private LinearLayout column() {
        LinearLayout l = new LinearLayout(this);
        l.setOrientation(LinearLayout.VERTICAL);
        return l;
    }

    private TextView text(String s, int size, int color) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(size);
        t.setTextColor(color);
        t.setPadding(0, dp(4), 0, dp(4));
        return t;
    }

    private EditText field(String hint, int type) {
        EditText e = new EditText(this);
        e.setHint(hint);
        e.setInputType(type);
        e.setTextColor(textColor);
        e.setHintTextColor(muted);
        return e;
    }

    private GradientDrawable round(int color) {
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(color);
        shape.setCornerRadius(dp(12));
        return shape;
    }

    private Button button(String s, View.OnClickListener click) {
        return button(s, buttonColor, textColor, click);
    }

    private Button button(String s, int fill, int color, View.OnClickListener click) {
        Button b = new Button(this);
        b.setText(s);
        b.setAllCaps(false);
        b.setTextColor(color);
        b.setBackground(round(fill));
        b.setOnClickListener(click);
        return b;
    }

    /** Màu đọc từ res/raw/theme_*.theme (chép từ thư mục theme/ của hub). */
    private JSONObject builtIn(String name) {
        String[][] keys = {{"nen_hub", "bg"}, {"nen_the", "card"}, {"chu", "text"}, {"chu_phu", "muted"},
                {"mau_nhan", "accent"}, {"chu_tren_nhan", "on_accent"}, {"nut_dam", "button"}, {"xanh", "good"}, {"do", "bad"}};
        JSONObject colors = new JSONObject();
        int file = getResources().getIdentifier("theme_" + name, "raw", getPackageName());
        if (file == 0) return colors;
        try (Scanner lines = new Scanner(getResources().openRawResource(file), "UTF-8")) {
            while (lines.hasNextLine()) {
                String[] pair = lines.nextLine().trim().split("=", 2);
                if (pair.length != 2) continue;
                for (String[] key : keys) {
                    if (key[0].equals(pair[0].trim()) && pair[1].trim().startsWith("#")) {
                        try {
                            colors.put(key[1], Integer.parseInt(pair[1].trim().substring(1), 16));
                        } catch (JSONException | NumberFormatException ignored) {
                        }
                    }
                }
            }
        }
        return colors;
    }

    /** Màu cần dùng: của hub, trừ khi đó là màu mùa đã hết hạn theo lịch. */
    private JSONObject palette() {
        android.content.SharedPreferences p = Monitor.prefs(this);
        String name = p.getString("theme", "system");
        String saved = p.getString("colors", "");
        // "Theo hệ thống" đổi màu theo mùa, nên màu lưu từ mùa trước không còn đúng.
        boolean stale = Season.locked(name, season)
                || (name.equalsIgnoreCase("system") && !season.equals(p.getString("colors_season", season)));
        if (!saved.isEmpty() && !stale) {
            try {
                return new JSONObject(saved);
            } catch (JSONException ignored) {
            }
        }
        if (!season.isEmpty()) return builtIn(season);
        int mode = getResources().getConfiguration().uiMode & android.content.res.Configuration.UI_MODE_NIGHT_MASK;
        return builtIn(mode == android.content.res.Configuration.UI_MODE_NIGHT_YES ? "dark" : "light");
    }

    private boolean theme() {
        JSONObject c = palette();
        int[] now = {pick(c, "bg", bg), pick(c, "card", card), pick(c, "text", textColor), pick(c, "muted", muted),
                pick(c, "accent", accent), pick(c, "on_accent", onAccent), pick(c, "button", buttonColor),
                pick(c, "good", good), pick(c, "bad", bad)};
        boolean changed = now[0] != bg || now[1] != card || now[2] != textColor || now[4] != accent;
        bg = now[0]; card = now[1]; textColor = now[2]; muted = now[3]; accent = now[4];
        onAccent = now[5]; buttonColor = now[6]; good = now[7]; bad = now[8];
        getWindow().setStatusBarColor(card);
        // Nền sáng thì chữ trên thanh trạng thái phải tối.
        boolean light = SeasonView.light(card);
        getWindow().getDecorView().setSystemUiVisibility(light ? View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR : 0);
        // Nền đặt ở khung ngoài cùng để trăng rằm nằm giữa nền và nội dung.
        ((View) backdrop.getParent()).setBackgroundColor(bg);
        return changed;
    }

    /** Lịch mùa quyết định hiệu ứng; công tắc bật hay tắt thì theo hub (chưa biết thì bật). */
    private void decorate() {
        android.content.SharedPreferences p = Monitor.prefs(this);
        boolean snow = p.getBoolean("tuyet", true), lights = p.getBoolean("den_noel", true);
        backdrop.set(season, snow, lights, bg, muted, dp(BAR_DP));
        effects.set(season, snow, lights, bg, muted, dp(BAR_DP));
        header.set(card, textColor, Season.newYear(this), decor());
        footer.set(decor(), !SeasonView.light(bg));
        footer.setVisibility(decor().isEmpty() ? View.GONE : View.VISIBLE);
        // Đêm Trung Thu chừa một khoảng trời cho trăng rằm.
        sky.setVisibility(season.equals("trungthu") && snow ? View.VISIBLE : View.GONE);
    }

    /** Mùa để vẽ hình trang trí; rỗng khi ngoài mùa hoặc tắt công tắc dây đèn. */
    private String decor() {
        return Monitor.prefs(this).getBoolean("den_noel", true) ? season : "";
    }

    /** Nền thẻ có hình trang trí và chừa chỗ để hình không lấn chữ. */
    private void dress(LinearLayout box, int kind, boolean empty, long seed, int side, int vertical) {
        boolean on = !decor().isEmpty();
        box.setBackground(new Decor.Card(this, decor(), card, !SeasonView.light(card), kind, empty, seed));
        int top = on ? dp(vertical + 10) : dp(vertical);
        // Ô tài khoản có hai cặp hình đứng ở đáy.
        int bottom = on ? dp(vertical + (kind == Decor.ACCOUNT ? 34 : 20)) : dp(vertical);
        box.setPadding(dp(side), top, dp(side), bottom);
    }

    private static int pick(JSONObject c, String key, int fallback) {
        return c.has(key) ? 0xFF000000 | c.optInt(key) : fallback;
    }

    private void show() {
        season = Season.now(this);
        theme();
        decorate();
        root.removeAllViews();
        drawn = "";
        state = null;
        list = null;
        if (sky.getParent() != null) ((LinearLayout) sky.getParent()).removeView(sky);
        root.addView(sky, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(160)));
        if (Monitor.paired(this)) showStatus();
        else showPairing();
        if (footer.getParent() != null) ((LinearLayout) footer.getParent()).removeView(footer);
        root.addView(footer, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(84)));
    }

    private void showPairing() {
        root.addView(text("Trên máy tính: Cài đặt → Bảo mật → bật Điện thoại Android, rồi nhập mã hub và PIN vào đây.", 15, muted));
        final EditText id = field("Mã hub (XXXX-XXXX-XXXX-XXXX)",
                InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        final EditText pin = field("Mã PIN của hub",
                InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD);
        final EditText host = field("Địa chỉ máy (chỉ cần khi dùng Tailscale)",
                InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        final TextView result = text("", 15, muted);
        root.addView(id);
        root.addView(pin);
        root.addView(host);
        root.addView(button("Ghép đôi", new View.OnClickListener() {
            @Override
            public void onClick(final View v) {
                final String hub = HubClient.normalizeId(id.getText().toString());
                final String code = pin.getText().toString();
                final String address = host.getText().toString().trim();
                if (hub == null || code.length() < 4) {
                    result.setText("Mã hub gồm 16 ký tự, PIN gồm 4 đến 8 số.");
                    return;
                }
                v.setEnabled(false);
                result.setText("Đang kết nối… Sau đó bấm Có trên máy tính trong 60 giây.");
                new Thread() {
                    @Override
                    public void run() {
                        final String error = pair(hub, code, address);
                        runOnUiThread(new Runnable() {
                            @Override
                            public void run() {
                                if (isFinishing()) return;
                                if (error == null) {
                                    Monitor.screenVisible(MainActivity.this, true);
                                    show();
                                    background(true);
                                } else {
                                    v.setEnabled(true);
                                    result.setText(error);
                                }
                            }
                        });
                    }
                }.start();
            }
        }));
        root.addView(result);
    }

    /** Chạy ở luồng nền. null = thành công. */
    private String pair(String id, String pin, String typed) {
        String host = typed.isEmpty() ? HubClient.discover(id) : typed;
        if (host == null) return "Không tìm thấy hub trong mạng. Thử nhập địa chỉ IP của máy tính.";
        try (HubClient client = new HubClient(host, HubClient.PORT, id, 75000)) {
            JSONObject ask = new JSONObject();
            ask.put("op", "pair");
            ask.put("pin", pin);
            ask.put("name", Build.MANUFACTURER + " " + Build.MODEL);
            ask.put("manufacturer", Build.MANUFACTURER);
            ask.put("model", Build.MODEL);
            JSONObject reply = new JSONObject(client.ask(ask.toString()));
            if (reply.optBoolean("ok")) {
                Monitor.prefs(this).edit().clear()
                        .putString("id", id)
                        .putString("host", host)
                        .putBoolean("auto", typed.isEmpty())
                        .putString("token", reply.getString("token"))
                        .apply();
                return null;
            }
            switch (reply.optString("error")) {
                case "wrong_pin":
                    return "Sai mã PIN.";
                case "locked":
                    return "Đang khóa ghép đôi. Thử lại sau " + reply.optLong("seconds") + " giây.";
                case "rejected":
                    return "Máy tính chưa đồng ý ghép.";
                case "no_pin":
                    return "Hub chưa đặt mã PIN.";
                case "busy":
                    return "Hub đang hỏi một điện thoại khác.";
                case "full":
                    return "Hub đã ghép đủ số điện thoại. Bỏ bớt trong Cài đặt trên máy tính.";
                default:
                    return "Hub từ chối yêu cầu.";
            }
        } catch (Exception e) {
            return "Không kết nối được. Kiểm tra mã hub, mạng và tường lửa Windows.";
        }
    }

    private void showStatus() {
        state = text("", 14, muted);
        root.addView(state);
        list = column();
        root.addView(list);
        Switch notify = toggle("Báo cả khi đã đóng app (tốn pin hơn)", Monitor.prefs(this).getBoolean("background", true));
        notify.setOnCheckedChangeListener(new CompoundButton.OnCheckedChangeListener() {
            @Override
            public void onCheckedChanged(CompoundButton b, boolean on) {
                background(on);
            }
        });
        root.addView(notify, spaced());
        root.addView(button("Quản lý điện thoại đã ghép", new View.OnClickListener() {
            @Override public void onClick(View v) { showPairedDevices(); }
        }), spaced());
        root.addView(button("Bỏ ghép", new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                confirm("Bỏ ghép với hub này?", "Bỏ ghép", new Runnable() {
                    @Override
                    public void run() {
                        stopService(new Intent(MainActivity.this, WatchService.class));
                        Monitor.unpair(MainActivity.this);
                        show();
                    }
                });
            }
        }), spaced());
        if (notify.isChecked()) background(true);
    }

    private void showPairedDevices() {
        final EditText pin = new EditText(this);
        pin.setHint("PIN quản trị Windows");
        pin.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD);
        final AlertDialog dialog = new AlertDialog.Builder(this).setTitle("Xác thực quản trị")
                .setMessage("Nhập PIN quản trị Windows để xem và quản lý thiết bị.").setView(pin)
                .setPositiveButton("Tiếp tục", null).setNegativeButton("Hủy", null).create();
        dialog.setOnShowListener(d -> dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            final String code = pin.getText().toString();
            if (code.length() < 4) { pin.setError("PIN không hợp lệ"); return; }
            dialog.dismiss();
            loadPairedDevices(code);
        }));
        dialog.show();
    }

    private void loadPairedDevices(final String adminPin) {
        Toast.makeText(this, "Đang tải danh sách thiết bị…", Toast.LENGTH_SHORT).show();
        new Thread(() -> {
            String result = null;
            try {
                android.content.SharedPreferences p = Monitor.prefs(this);
                try (HubClient client = new HubClient(p.getString("host", ""), HubClient.PORT,
                        p.getString("id", ""), 10000)) {
                    JSONObject request = new JSONObject(); request.put("op", "devices");
                    request.put("token", p.getString("token", "")); request.put("pin", adminPin);
                    result = client.ask(request.toString());
                }
            } catch (Exception e) { result = "{\"error\":\"network\"}"; }
            final String response = result;
            runOnUiThread(() -> {
                try {
                    JSONObject data = new JSONObject(response);
                    if (!data.optBoolean("ok")) {
                        Toast.makeText(this, "Không lấy được danh sách: " + data.optString("error"), Toast.LENGTH_LONG).show();
                        return;
                    }
                    root.removeAllViews(); root.addView(text("THIẾT BỊ ĐÃ GHÉP (" + data.getJSONArray("devices").length() + ")", 22, textColor));
                    JSONArray devices = data.getJSONArray("devices");
                    for (int i = 0; i < devices.length(); i++) {
                        JSONObject device = devices.getJSONObject(i);
                        final String id = device.optString("id"), name = device.optString("name", "Điện thoại");
                        LinearLayout item = column(); item.setPadding(dp(14), dp(12), dp(14), dp(12)); item.setBackground(round(card));
                        item.addView(text(name, 17, textColor));
                        item.addView(text("Model: " + device.optString("model", device.optString("manufacturer", "Không rõ")), 13, muted));
                        item.addView(text(device.optBoolean("online") ? "● Online" : "● Offline", 14, device.optBoolean("online") ? good : bad));
                        item.addView(text("Heartbeat: " + readableTimestamp(device.optLong("last_seen")) + " · Ghép: " + readableTimestamp(device.optLong("paired_at")), 12, muted));
                        item.addView(button("Thu hồi quyền", v -> confirm("Thu hồi " + name + "? Thiết bị này sẽ phải ghép đôi lại.", "Thu hồi", () -> revokePairedDevice(id, name, adminPin))));
                        root.addView(item, spaced());
                    }
                    root.addView(button("Quay lại", v -> show()), spaced());
                } catch (Exception e) { Toast.makeText(this, "Phản hồi danh sách không hợp lệ", Toast.LENGTH_LONG).show(); }
            });
        }).start();
    }

    private String readableTimestamp(long unixSeconds) {
        if (unixSeconds <= 0) return "Không rõ";
        long millis = unixSeconds * 1000L;
        long delta = Math.max(0L, System.currentTimeMillis() - millis);
        if (delta < 5_000L) return "Vừa xong";
        if (delta < 60_000L) return (delta / 1000L) + " giây trước";
        if (delta < 3_600_000L) return (delta / 60_000L) + " phút trước";
        java.text.SimpleDateFormat format = new java.text.SimpleDateFormat("dd/MM/yyyy HH:mm", java.util.Locale.getDefault());
        return format.format(new java.util.Date(millis));
    }

    private void revokePairedDevice(final String deviceId, final String name, final String adminPin) {
        new Thread(() -> {
            String error = null;
            try {
                android.content.SharedPreferences p = Monitor.prefs(this);
                try (HubClient client = new HubClient(p.getString("host", ""), HubClient.PORT, p.getString("id", ""), 10000)) {
                    JSONObject request = new JSONObject(); request.put("op", "revoke"); request.put("token", p.getString("token", ""));
                    request.put("pin", adminPin); request.put("device_id", deviceId);
                    JSONObject reply = new JSONObject(client.ask(request.toString()));
                    if (!reply.optBoolean("ok")) error = reply.optString("error", "revoke_failed");
                }
            } catch (Exception e) { error = "network"; }
            final String failure = error;
            runOnUiThread(() -> { Toast.makeText(this, failure == null ? "Đã thu hồi: " + name : "Thu hồi thất bại: " + failure, Toast.LENGTH_LONG).show(); if (failure == null) loadPairedDevices(adminPin); });
        }).start();
    }

    private LinearLayout.LayoutParams spaced() {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        params.topMargin = dp(10);
        return params;
    }

    private Switch toggle(String label, boolean on) {
        Switch s = new Switch(this);
        s.setText(label);
        s.setTextSize(15);
        s.setTextColor(textColor);
        s.setPadding(dp(14), dp(8), dp(14), dp(8));
        s.setBackground(round(card));
        s.setChecked(on);
        int[][] states = {{android.R.attr.state_checked}, {}};
        s.setThumbTintList(new ColorStateList(states, new int[] {accent, muted}));
        s.setTrackTintList(new ColorStateList(states, new int[] {accent & 0x80FFFFFF, muted & 0x80FFFFFF}));
        return s;
    }

    private void confirm(String message, String yes, final Runnable then) {
        new AlertDialog.Builder(this)
                .setMessage(message)
                .setPositiveButton(yes, new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface d, int which) {
                        then.run();
                    }
                })
                .setNegativeButton("Hủy", null)
                .show();
    }

    private void send(String action, Object... more) {
        JSONObject command = new JSONObject();
        try {
            command.put("action", action);
            for (int i = 0; i + 1 < more.length; i += 2) command.put((String) more[i], more[i + 1]);
        } catch (JSONException e) {
            return;
        }
        Monitor.send(this, command, new Monitor.Done() {
            @Override
            public void done(final String error) {
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        // Vẽ lại theo hub: công tắc bị từ chối sẽ trở về như cũ.
                        if (error == null) return;
                        drawn = "";
                        Toast.makeText(getApplicationContext(), error, Toast.LENGTH_LONG).show();
                    }
                });
            }
        });
    }

    private View.OnClickListener ask(final String message, final String yes, final String action, final Object... more) {
        return new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                confirm(message, yes, new Runnable() {
                    @Override
                    public void run() {
                        send(action, more);
                    }
                });
            }
        };
    }

    private void draw() {
        // Sang mùa hoặc máy tính đổi chủ đề thì dựng lại cả màn hình bằng màu mới.
        season = Season.now(this);
        if (theme()) show();
        decorate();
        if (!Monitor.paired(this)) {
            if (state != null) show();
            return;
        }
        if (state == null) return;
        boolean ok = Monitor.problem.isEmpty();
        long ago = (System.currentTimeMillis() - Monitor.updated) / 1000;
        state.setText(ok ? "● Đã kết nối · cập nhật " + ago + " giây trước" : Monitor.problem);
        state.setTextColor(ok ? good : bad);
        JSONObject hub = Monitor.last;
        JSONArray switches = hub.optJSONArray("switches");
        String now = "" + Monitor.accounts + ok + hub.optBoolean("control") + switches + hub.optString("theme") + season + decor();
        if (now.equals(drawn)) return;
        drawn = now;
        list.removeAllViews();
        // Thẻ thiết bị theo cùng ngôn ngữ thiết kế với dashboard Windows.
        // Màu lấy từ theme hub đã đồng bộ, không ghi đè theme người dùng.
        list.addView(deviceCard(ok, hub), spaced());
        boolean control = ok && hub.optBoolean("control");
        if (ok && !control) {
            list.addView(text("Đang chỉ xem. Muốn điều khiển: trên máy tính bật Cài đặt → Bảo mật → Cho điện thoại điều khiển.", 13, muted));
        }
        for (int i = 0; i < Monitor.accounts.length(); i++) {
            JSONObject a = Monitor.accounts.optJSONObject(i);
            if (a != null) list.addView(accountCard(a, control, ok), spaced());
        }
        if (!control) return;
        list.addView(button("Tắt tất cả Roblox", bad, 0xFFFFFFFF,
                ask("Tắt mọi Roblox trên máy tính? Game chưa lưu sẽ mất.", "Tắt", "close_all")), spaced());
        list.addView(text("Công tắc", 18, textColor), spaced());
        for (int i = 0; switches != null && i < switches.length(); i++) {
            JSONObject s = switches.optJSONObject(i);
            final String key = s.optString("key");
            if ((key.equals("tuyet") || key.equals("den_noel")) && season.isEmpty()) continue;
            Switch t = toggle(s.optString("name"), s.optBoolean("on"));
            t.setOnCheckedChangeListener(new CompoundButton.OnCheckedChangeListener() {
                @Override
                public void onCheckedChanged(CompoundButton b, boolean on) {
                    // Đổi ngay trên điện thoại, không chờ hub trả lời.
                    if (key.equals("tuyet") || key.equals("den_noel")) {
                        Monitor.prefs(MainActivity.this).edit().putBoolean(key, on).apply();
                    }
                    send("switch", "key", key, "on", on);
                }
            });
            list.addView(t, spaced());
        }
        themeButton(hub);
    }


    /** Thẻ nhận diện điện thoại và trạng thái phiên ghép đôi hiện tại. */
    private View deviceCard(boolean connected, JSONObject hub) {
        LinearLayout box = column();
        dress(box, Decor.DEVICE, false, 3, 16, 14);

        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(android.view.Gravity.CENTER_VERTICAL);
        TextView glyph = text("▣", 25, accent);
        glyph.setPadding(0, 0, dp(12), 0);
        header.addView(glyph);
        LinearLayout titleColumn = column();
        titleColumn.addView(text("THIẾT BỊ ĐANG GHÉP", 11, muted));
        String model = Build.MODEL == null ? "Thiết bị Android" : Build.MODEL.trim();
        titleColumn.addView(text(model.isEmpty() ? "Thiết bị Android" : model, 17, textColor));
        header.addView(titleColumn, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1));

        TextView badge = text(connected ? "● ONLINE" : "● OFFLINE", 11, connected ? good : bad);
        badge.setPadding(dp(9), dp(5), dp(9), dp(5));
        badge.setBackground(round(buttonColor));
        header.addView(badge);
        box.addView(header);

        String maker = Build.MANUFACTURER == null ? "Android" : Build.MANUFACTURER;
        box.addView(text(maker + " · Android " + Build.VERSION.RELEASE, 13, muted));
        String hubId = Monitor.prefs(this).getString("id", "");
        String host = Monitor.prefs(this).getString("host", "");
        box.addView(text("Hub: " + (hubId.isEmpty() ? "—" : hubId), 12, muted));
        if (!host.isEmpty()) box.addView(text("Địa chỉ kết nối: " + host, 12, muted));
        box.addView(text(connected
                ? "Phiên ghép đôi đang hoạt động. Windows có thể thu hồi quyền bất cứ lúc nào."
                : "Mất kết nối với hub. Thiết bị vẫn được ghép; đang thử kết nối lại.",
                12, connected ? good : muted));
        return box;
    }

    private void themeButton(JSONObject hub) {
        JSONArray themes = hub.optJSONArray("themes");
        if (themes == null) return;
        // Chủ đề mùa chỉ hiện đúng mùa của nó theo lịch.
        java.util.ArrayList<String> names = new java.util.ArrayList<>(), shown = new java.util.ArrayList<>();
        for (int i = 0; i < themes.length(); i++) {
            JSONArray t = themes.optJSONArray(i);
            if (t == null || Season.locked(t.optString(0), season)) continue;
            names.add(t.optString(0));
            shown.add(t.optString(1));
        }
        final String[] files = names.toArray(new String[0]);
        final String[] titles = shown.toArray(new String[0]);
        int current = -1;
        for (int i = 0; i < files.length; i++) {
            if (files[i].equalsIgnoreCase(hub.optString("theme"))) current = i;
        }
        final int checked = current;
        list.addView(button("Chủ đề: " + (checked < 0 ? hub.optString("theme") : titles[checked]) + " ▾",
                new View.OnClickListener() {
                    @Override
                    public void onClick(View v) {
                        new AlertDialog.Builder(MainActivity.this)
                                .setSingleChoiceItems(titles, checked, new DialogInterface.OnClickListener() {
                                    @Override
                                    public void onClick(DialogInterface d, int which) {
                                        d.dismiss();
                                        send("theme", "key", files[which]);
                                    }
                                })
                                .show();
                    }
                }), spaced());
    }

    private View accountCard(JSONObject a, boolean control, boolean fresh) {
        LinearLayout box = column();
        boolean open = a.optBoolean("open");
        dress(box, Decor.ACCOUNT, !open, a.optLong("id"), 14, 8);
        String name = a.optString("name");
        String slot = a.isNull("slot") ? "" : " · Ô " + a.optInt("slot");
        box.addView(text(name + slot, 17, textColor));
        String doing = !open ? "Chưa mở" : a.isNull("game") ? "Đang mở" : a.optString("game");
        box.addView(text(doing, 14, open ? good : muted));
        String more = a.isNull("time") ? "" : a.optString("time");
        if (!a.isNull("usage")) more += (more.isEmpty() ? "" : " · ") + a.optString("usage");
        if (!more.isEmpty()) box.addView(text(more, 13, muted));
        // Cửa sổ Roblox không thuộc tài khoản đã lưu thì không có mã để điều khiển.
        if (control && !a.isNull("id")) {
            final long id = a.optLong("id");
            LinearLayout row = new LinearLayout(this);
            LinearLayout.LayoutParams half = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1);
            half.setMargins(0, dp(4), dp(8), dp(4));
            if (open) {
                row.addView(button("Tắt Roblox",
                        ask("Tắt Roblox của " + name + "? Game chưa lưu sẽ mất.", "Tắt", "close", "id", id)), half);
            } else {
                row.addView(button("Mở", accent, onAccent, new View.OnClickListener() {
                    @Override
                    public void onClick(View v) {
                        v.setEnabled(false);
                        send("open", "id", id);
                    }
                }), half);
            }
            row.addView(button("Xóa",
                    ask("Xóa tài khoản " + name + " khỏi hub? Muốn thêm lại phải làm trên máy tính.", "Xóa", "delete", "id", id)), half);
            box.addView(row);
        }
        // Mất kết nối thì số liệu là cũ: làm mờ đi.
        box.setAlpha(fresh ? 1f : 0.45f);
        return box;
    }

    /** Đổi biểu tượng app theo mùa. Gọi lúc rời app vì có máy đóng app khi đổi biểu tượng. */
    private void seasonIcon() {
        String[][] icons = {{"", "LauncherNormal"}, {"noel", "LauncherNoel"}, {"tet", "LauncherTet"},
                {"he", "LauncherHe"}, {"trungthu", "LauncherTrungThu"}, {"halloween", "LauncherHalloween"}};
        String now = Season.now(this);
        // Bật biểu tượng mới trước rồi mới tắt cái cũ, để lúc nào app cũng có biểu tượng.
        for (String[] i : icons) if (i[0].equals(now)) icon(i[1], true);
        for (String[] i : icons) if (!i[0].equals(now)) icon(i[1], false);
    }

    private void icon(String alias, boolean on) {
        PackageManager pm = getPackageManager();
        ComponentName name = new ComponentName(this, getPackageName() + "." + alias);
        int want = on ? PackageManager.COMPONENT_ENABLED_STATE_ENABLED
                : PackageManager.COMPONENT_ENABLED_STATE_DISABLED;
        if (pm.getComponentEnabledSetting(name) != want) {
            pm.setComponentEnabledSetting(name, want, PackageManager.DONT_KILL_APP);
        }
    }

    private void background(boolean on) {
        Monitor.prefs(this).edit().putBoolean("background", on).apply();
        Intent service = new Intent(this, WatchService.class);
        if (on) {
            if (Build.VERSION.SDK_INT >= 33) {
                requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 1);
            }
            try {
                startService(service);
            } catch (IllegalStateException e) {
                // App đang ở nền: lần mở sau showStatus() bật lại.
            }
        } else {
            stopService(service);
        }
    }
}
