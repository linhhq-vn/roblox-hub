package vn.robloxhub.remote;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.view.View;

import java.util.ArrayList;

/**
 * Hiệu ứng mùa lễ, chuyển nguyên từ src/snow.rs của hub Windows: cùng số hạt, kích thước, màu và cách bay.
 * Lớp `back` nằm dưới nội dung (trăng rằm), lớp còn lại phủ lên trên (dây treo và hạt). Không nhận chạm.
 */
final class SeasonView extends View {
    private static final int COUNT = 45, TICK_MS = 40, BLINK = 15;
    private static final int BURSTS = 3, SPARKS = 16, PERIOD = 150, LIFE = 36;
    private static final float HIDDEN = -1000, TAU = (float) (Math.PI * 2);

    private static final class Flake {
        Bitmap bitmap;
        float x, y;
        int size, alpha = 255;
    }

    private interface Pixel {
        /** {đỏ, lục, lam, độ đục 0..1} tại tâm một điểm ảnh. */
        float[] at(float x, float y);
    }

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint image = new Paint();
    private final ArrayList<Flake> flakes = new ArrayList<>();
    private final float s;
    private final boolean back;
    private String season = "";
    private boolean snow, lights, dark = true;
    private int bg, muted, barHeight;
    /** Mùa và nền lúc tạo hạt, đổi thì tạo lại. */
    private String made = "";
    private Bitmap moon;
    private long started;
    private int tick;

    SeasonView(Context c, boolean back) {
        super(c);
        this.back = back;
        s = c.getResources().getDisplayMetrics().density;
    }

    /** `barHeight` = mép dưới của thanh trên, nơi treo đèn. */
    void set(String seasonNow, boolean snowOn, boolean lightsOn, int bgColor, int mutedColor, int bar) {
        boolean darkNow = !light(bgColor);
        if (season.equals(seasonNow) && snow == snowOn && lights == lightsOn && bg == bgColor
                && muted == mutedColor && barHeight == bar) return;
        season = seasonNow;
        snow = snowOn;
        lights = lightsOn;
        bg = bgColor;
        muted = mutedColor;
        barHeight = bar;
        dark = darkNow;
        invalidate();
    }

    static boolean light(int color) {
        return ((color >> 16 & 255) * 3 + (color >> 8 & 255) * 6 + (color & 255)) / 10 > 150;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        int w = getWidth(), h = getHeight();
        if (season.isEmpty() || w <= 0 || h <= 0) return;
        if (back) {
            // Trăng rằm là phong cảnh nền, tắt cùng công tắc vật rơi.
            if (season.equals("trungthu") && snow) moon(canvas);
            return;
        }
        long now = System.currentTimeMillis();
        if (started == 0) started = now;
        int target = (int) ((now - started) / TICK_MS);
        if (snow) {
            prepare(w, h);
            // Vắng lâu (app vừa mở lại) thì không chạy bù.
            if (target - tick > 5 || target < tick) tick = target - 1;
            while (tick < target) step(++tick, w, h);
        } else {
            tick = target;
        }
        if (lights) {
            if (season.equals("tet")) lanterns(canvas, w);
            else if (season.equals("he")) flags(canvas, w);
            else if (season.equals("trungthu") || season.equals("halloween")) hanging(canvas, w);
            else garland(canvas, w);
        }
        if (snow) {
            for (Flake f : flakes) {
                image.setAlpha(f.alpha);
                canvas.drawBitmap(f.bitmap, (int) f.x, (int) f.y, image);
            }
        }
        // Chỉ vẽ tiếp khi có hiệu ứng, để không tốn pin.
        if (snow) postInvalidateDelayed(TICK_MS);
        else if (lights) postInvalidateDelayed(BLINK * TICK_MS);
    }

    /** Số "ngẫu nhiên" 0..1 cố định theo i, đủ để rải hạt. */
    private static float random(int i, int salt) {
        int v = (i + 1) * (int) 2654435761L ^ salt * 40503;
        v ^= v >>> 15;
        v *= (int) 2246822519L;
        return (v >>> 8) / (float) (1 << 24);
    }

    private static boolean bubble(int i) {
        return i % 9 != 1 && i % 9 != 4;
    }

    private void prepare(int w, int h) {
        String key = season + dark;
        if (key.equals(made)) return;
        made = key;
        flakes.clear();
        boolean autumn = season.equals("trungthu");
        // Trung Thu nhiều hạt hơn vì đom đóm nhỏ và chớp tắt.
        int count = autumn ? 72 : COUNT;
        for (int i = 0; i < count; i++) {
            Flake f = particle(i);
            f.x = random(i, 2) * w;
            f.y = random(i, 3) * h;
            flakes.add(f);
        }
        if (season.equals("tet")) {
            // Tia pháo hoa nằm sau các hạt rơi, mỗi chùm một màu.
            final int[][] colors = {{255, 200, 40}, {255, 70, 70}, {60, 200, 120}};
            int size = (int) (7 * s);
            final float mid = size / 2f;
            for (int k = 0; k < BURSTS * SPARKS; k++) {
                final int[] c = colors[k / SPARKS];
                Flake f = new Flake();
                f.size = size;
                f.x = f.y = HIDDEN;
                f.bitmap = bitmap(size, (x, y) -> rgba(c[0], c[1], c[2],
                        clamp((1 - hypot(x - mid, y - mid) / mid) * 2)));
                flakes.add(f);
            }
        }
    }

    private Flake particle(final int i) {
        final Flake f = new Flake();
        final boolean isDark = dark;
        if (season.equals("trungthu") || season.equals("halloween")) {
            final boolean autumn = season.equals("trungthu");
            final float tilt = (random(i, 4) - 0.5f) * 1.6f;
            float base;
            if (i % 9 == 1) base = autumn ? 15 : 26; // lá vàng, dơi
            else if (i % 9 == 4) base = 17; // bánh trung thu, bí ngô
            else if (i % 9 == 0 && autumn) base = 22; // đèn trời
            else base = autumn ? 11 : 10; // đom đóm, lá khô
            f.size = (int) ((base + 4 * random(i, 1)) * s);
            final float mid = f.size / 2f;
            f.bitmap = bitmap(f.size, (px, py) -> {
                float x = (px - mid) / mid, y = (py - mid) / mid;
                if (i % 9 == 0 && autumn) return lantern(x, y, mid);
                if (i % 9 == 4) return autumn ? cake(x, y, mid) : pumpkin(x, y, mid);
                if (i % 9 == 1) return autumn ? leaf(x, y, tilt, mid, 235, 180, 40) : bat(x, y, mid);
                if (autumn) {
                    // Lõi sáng, quầng mờ xung quanh.
                    float far = hypot(x, y);
                    return rgba(255, 230, 90, far < 0.35f ? 1 : Math.max(1 - far, 0) * 0.9f);
                }
                return leaf(x, y, tilt, mid, 185, 105, 45);
            });
        } else if (season.equals("he")) {
            final float tilt = (random(i, 4) - 0.5f) * 1.2f;
            float base = i % 9 == 1 ? 18 : i % 9 == 4 ? 15 : 6; // lá dừa, vỏ sò, bong bóng
            f.size = (int) ((base + (bubble(i) ? 9 : 4) * random(i, 1)) * s);
            final float mid = f.size / 2f;
            f.bitmap = bitmap(f.size, (px, py) -> {
                float x = (px - mid) / mid, y = (py - mid) / mid;
                if (i % 9 == 1) return leaf(x, y, tilt, mid, 45, 165, 80);
                if (i % 9 == 4) return shell(x, y, tilt, mid);
                return water(x, y, isDark, mid);
            });
        } else if (season.equals("tet") && (i % 9 == 7 || i % 9 == 4)) {
            final boolean cake = i % 9 == 7; // bánh chưng, còn lại là lì xì
            f.size = (int) (((cake ? 21 : 20) + 5 * random(i, 1)) * s);
            final float tilt = (random(i, 4) - 0.5f) * 0.9f;
            final float mid = f.size / 2f;
            f.bitmap = bitmap(f.size, (px, py) -> {
                float x = (px - mid) / mid, y = (py - mid) / mid;
                return cake ? chung(x, y, tilt, mid) : envelope(x, y, tilt, mid);
            });
        } else if (season.equals("tet")) {
            // Cứ 4 cái thì 1 bông đủ năm cánh, còn lại là cánh rời. Đào và mai xen kẽ.
            final boolean flower = i % 4 == 0;
            float base = flower ? 12 + 4 * random(i, 1) : 6 + 3 * random(i, 1);
            f.size = (int) (base * s);
            final float angle = random(i, 4) * TAU;
            final boolean mai = flower ? i % 8 == 0 : i % 2 == 1;
            final float mid = f.size / 2f;
            f.bitmap = bitmap(f.size, (px, py) ->
                    petal((px - mid) / mid, (py - mid) / mid, flower, mai, angle, isDark));
        } else {
            // Noel: cứ 5 bông thì 1 bông to có sáu cánh, còn lại là chấm mờ.
            final boolean crystal = i % 5 == 0;
            f.size = (int) ((crystal ? 11 + 4 * random(i, 1) : 3 + 4 * random(i, 1)) * s);
            final int size = f.size;
            final float mid = size / 2f;
            f.bitmap = bitmap(size, (x, y) -> {
                float alpha;
                if (crystal) {
                    float near = Float.MAX_VALUE;
                    for (int k = 0; k < 6; k++) {
                        double a = Math.toRadians(k * 60);
                        near = Math.min(near, distance(x, y, mid, mid,
                                mid + (mid - 1) * (float) Math.cos(a), mid + (mid - 1) * (float) Math.sin(a)));
                    }
                    alpha = clamp(size / 14f + 0.5f - near) * 0.8f;
                } else {
                    alpha = Math.max(0, Math.min(0.5f, 1 - hypot(x - mid, y - mid) / mid)) * 1.7f;
                }
                // Nền sáng thì bông màu xanh nhạt, trắng sẽ không thấy.
                return isDark ? rgba(255, 255, 255, alpha) : rgba(125, 165, 210, alpha);
            });
        }
        return f;
    }

    /** Một nhịp 40 ms, giống hàm tick của hub. */
    private void step(int now, int w, int h) {
        float step = now * 0.04f;
        for (int i = 0; i < flakes.size(); i++) {
            Flake f = flakes.get(i);
            if (season.equals("tet") && i >= COUNT) {
                spark(f, i - COUNT, now, w, h);
                continue;
            }
            // Bong bóng bay lên, hết mép trên thì nổi lại từ đáy.
            if (season.equals("he") && bubble(i)) {
                f.y -= (0.4f + f.size / (14 * s)) * s;
                f.x += sin(step + i) * 0.4f * s;
                rise(f, i, now, w, h);
                continue;
            }
            // Đèn trời bay lên chậm.
            if (season.equals("trungthu") && i % 9 == 0) {
                f.y -= 0.7f * s;
                f.x += sin(step * 0.5f + i) * 0.4f * s;
                rise(f, i, now, w, h);
                continue;
            }
            // Đom đóm lượn quanh và chớp sáng.
            if (season.equals("trungthu") && bubble(i)) {
                float phase = step + i * 1.7f;
                f.x = wrap(f.x + sin(phase) * 0.8f * s, w);
                f.y = wrap(f.y + (float) Math.cos(phase * 0.7f) * 0.6f * s, h);
                f.alpha = (int) (150 + 105 * sin(phase * 2));
                continue;
            }
            // Dơi bay ngang, nhấp nhô.
            if (season.equals("halloween") && i % 9 == 1) {
                f.x += 2 * s;
                f.y += sin(step * 3 + i) * 1.2f * s;
                if (f.x > w) {
                    f.x = -f.size;
                    f.y = random(i, now) * h * 0.7f;
                }
                continue;
            }
            // Hạt to rơi nhanh hơn một chút và lắc qua lại.
            f.y += (0.6f + f.size / (9 * s)) * s;
            f.x += sin(step + i) * 0.5f * s;
            if (f.y > h) {
                f.y = -f.size;
                f.x = random(i, now) * w;
            }
        }
    }

    private void rise(Flake f, int i, int now, int w, int h) {
        if (f.y < -f.size) {
            f.y = h;
            f.x = random(i, now) * w;
        }
    }

    private void spark(Flake f, int k, int now, int width, int height) {
        int burst = k / SPARKS;
        // Ba chùm nổ lệch nhau.
        int time = now + burst * PERIOD / BURSTS;
        int age = time % PERIOD;
        if (age >= LIFE) {
            f.x = f.y = HIDDEN;
            f.alpha = 0;
            return;
        }
        int seed = time / PERIOD * BURSTS + burst;
        float cx = width * (0.1f + 0.8f * random(seed, 5)), cy = height * (0.15f + 0.45f * random(seed, 6));
        float t = age / (float) LIFE;
        // Bung nhanh rồi chậm dần, sau đó rơi nhẹ xuống.
        float spread = (1 - (1 - t) * (1 - t)) * 90 * s;
        float angle = (k % SPARKS) / (float) SPARKS * TAU;
        // Xen kẽ tia dài và tia ngắn để chùm không thành một vòng tròn.
        float reach = k % 2 == 0 ? spread : spread * 0.6f;
        f.x = cx + (float) Math.cos(angle) * reach;
        f.y = cy + sin(angle) * reach + t * t * 30 * s;
        f.alpha = (int) ((1 - t * t) * 255);
    }

    // ── Dây treo dưới thanh trên ──

    /** Pha `percent`% màu với nền, để làm bóng đèn tối đi. */
    private int dim(int color, int percent) {
        int out = 0xFF000000;
        for (int shift = 0; shift <= 16; shift += 8) {
            out |= ((color >> shift & 255) * percent + (bg >> shift & 255) * (100 - percent)) / 100 << shift;
        }
        return out;
    }

    private void stroke(int color) {
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(Math.max(1, (int) s));
        paint.setColor(color);
    }

    private void box(Canvas canvas, float left, float top, float width, float height, float round, int color) {
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(color);
        float radius = Math.min(round / 2, Math.min(width, height) / 2);
        canvas.drawRoundRect(new RectF(left, top, left + width, top + height), radius, radius, paint);
    }

    private void polygon(Canvas canvas, float[] xy, int color) {
        Path path = new Path();
        path.moveTo(xy[0], xy[1]);
        for (int i = 2; i < xy.length; i += 2) path.lineTo(xy[i], xy[i + 1]);
        path.close();
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(color);
        canvas.drawPath(path, paint);
    }

    private boolean blinking(int i) {
        return (i + tick / BLINK) % 2 == 0;
    }

    /** Dây đèn Noel: dây võng và bóng bốn màu, chớp xen kẽ. */
    private void garland(Canvas canvas, int width) {
        final int[] colors = {0xFFFF5A5F, 0xFFFFD166, 0xFF4CC38A, 0xFF5AA9FF};
        float step = 36 * s, top = barHeight;
        for (int i = 0; i <= width / step; i++) {
            float x = i * step;
            stroke(muted);
            canvas.drawLine(x, top, x + step / 2, top + 3 * s, paint);
            canvas.drawLine(x + step / 2, top + 3 * s, x + step, top, paint);
            int color = colors[i % colors.length];
            box(canvas, x + step / 2 - 3 * s, top + 3 * s, 6 * s, 8 * s, 6 * s, blinking(i) ? dim(color, 45) : color);
        }
    }

    private void lanterns(Canvas canvas, int width) {
        final int red = 0xFFE0262A, gold = 0xFFFFC42E;
        float step = 48 * s, top = barHeight;
        for (int i = 0; i <= width / step; i++) {
            float x = i * step, mid = x + step / 2;
            stroke(muted);
            canvas.drawLine(x, top, mid, top + 2 * s, paint);
            canvas.drawLine(mid, top + 2 * s, x + step, top, paint);
            box(canvas, mid - 6 * s, top + 3 * s, 12 * s, 10 * s, 10 * s, blinking(i) ? dim(red, 25) : red); // thân đèn
            box(canvas, mid - 3 * s, top + 2 * s, 6 * s, 2 * s, 0, gold); // nắp trên
            box(canvas, mid - 3 * s, top + 12 * s, 6 * s, 2 * s, 0, gold); // đế
            box(canvas, mid - s, top + 14 * s, 2 * s, 2 * s, 0, gold); // tua
        }
    }

    /** Đèn ông sao (Trung Thu) hoặc bí ngô (Halloween). */
    private void hanging(Canvas canvas, int width) {
        float step = 52 * s, top = barHeight;
        boolean star = season.equals("trungthu");
        stroke(muted);
        canvas.drawLine(0, top + s, width, top + s, paint);
        for (int i = 0; i <= width / step; i++) {
            float mid = i * step + step / 2;
            int color = star ? (i % 2 == 0 ? 0xFFE83030 : 0xFFFFCC30) : 0xFFFF861E;
            if (blinking(i)) color = dim(color, 30);
            if (star) {
                float[] points = new float[20];
                for (int k = 0; k < 10; k++) {
                    double a = Math.toRadians(k * 36);
                    float far = k % 2 == 0 ? 7.5f : 3.2f;
                    points[k * 2] = mid + (float) Math.sin(a) * far * s;
                    points[k * 2 + 1] = top + (8.5f - (float) Math.cos(a) * far) * s;
                }
                polygon(canvas, points, color);
                stroke(muted);
                paint.setStrokeJoin(Paint.Join.MITER);
                Path edge = new Path();
                edge.moveTo(points[0], points[1]);
                for (int k = 2; k < 20; k += 2) edge.lineTo(points[k], points[k + 1]);
                edge.close();
                canvas.drawPath(edge, paint);
            } else {
                box(canvas, mid - s, top + s, 2 * s, 4 * s, 0, 0xFF50963C); // cuống
                box(canvas, mid - 7 * s, top + 4 * s, 14 * s, 11 * s, 10 * s, color); // quả
                box(canvas, mid - 4 * s, top + 7 * s, 2 * s, 2 * s, 0, 0xFF3C1400); // mắt
                box(canvas, mid + 2 * s, top + 7 * s, 2 * s, 2 * s, 0, 0xFF3C1400);
                box(canvas, mid - 3 * s, top + 11 * s, 6 * s, 1.5f * s, 0, 0xFF3C1400); // miệng
            }
        }
    }

    /** Dây cờ tam giác nhiều màu. */
    private void flags(Canvas canvas, int width) {
        final int[] colors = {0xFFFF6B6B, 0xFFFFD53D, 0xFF30C0E0, 0xFF50C870};
        float step = 24 * s, top = barHeight;
        for (int i = 0; i <= width / step; i++) {
            float x = i * step;
            polygon(canvas, new float[] {x + 3 * s, top + s, x + step - 2 * s, top + s, x + step / 2, top + 15 * s},
                    colors[i % colors.length]);
        }
        stroke(muted);
        canvas.drawLine(0, top + s, width, top + s, paint);
    }

    /** Trăng rằm có quầng sáng và vài vết lõm, góc trên bên trái, dưới dây đèn. */
    private void moon(Canvas canvas) {
        if (moon == null) {
            final int size = (int) (170 * s);
            final float mid = size / 2f, disc = 0.62f;
            final float[][] craters = {{-0.2f, -0.18f, 0.17f}, {0.17f, 0.08f, 0.12f}, {-0.08f, 0.27f, 0.09f}, {0.26f, -0.27f, 0.07f}};
            moon = bitmap(size, (px, py) -> {
                float x = (px - mid) / mid, y = (py - mid) / mid;
                float far = hypot(x, y);
                if (far > disc + 0.02f) {
                    float glow = clamp((1 - far) / (1 - disc));
                    return rgba(255, 215, 110, glow * glow * 0.5f);
                }
                for (float[] c : craters) {
                    if (hypot(x - c[0], y - c[1]) < c[2]) return rgba(240, 200, 105, 1);
                }
                return rgba(255, 232, 150, 1);
            });
        }
        canvas.drawBitmap(moon, (int) (20 * s), barHeight + (int) (14 * s), image);
    }

    // ── Hình từng loại hạt. x, y từ -1 đến 1 tính từ tâm, `mid` là nửa cạnh tính bằng điểm ảnh. ──

    private static float[] rgba(float r, float g, float b, float a) {
        return new float[] {r, g, b, a};
    }

    private static Bitmap bitmap(int size, Pixel pixel) {
        int[] pixels = new int[size * size];
        for (int i = 0; i < pixels.length; i++) {
            float[] c = pixel.at(i % size + 0.5f, i / size + 0.5f);
            pixels[i] = (int) (255 * clamp(c[3])) << 24 | (int) c[0] << 16 | (int) c[1] << 8 | (int) c[2];
        }
        return Bitmap.createBitmap(pixels, size, size, Bitmap.Config.ARGB_8888);
    }

    private static float clamp(float v) {
        return Math.max(0, Math.min(1, v));
    }

    private static float hypot(float x, float y) {
        return (float) Math.hypot(x, y);
    }

    private static float sin(float v) {
        return (float) Math.sin(v);
    }

    private static float wrap(float v, float size) {
        float m = v % size;
        return m < 0 ? m + size : m;
    }

    private static float distance(float px, float py, float ax, float ay, float bx, float by) {
        float dx = bx - ax, dy = by - ay;
        float t = clamp(((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy));
        return hypot(px - ax - t * dx, py - ay - t * dy);
    }

    /** Bánh chưng: hình vuông lá dong xanh, buộc lạt vàng mỗi chiều hai sợi. */
    private static float[] chung(float x, float y, float tilt, float mid) {
        float sin = sin(tilt), cos = (float) Math.cos(tilt);
        float u = x * cos + y * sin, v = y * cos - x * sin;
        float alpha = clamp((0.72f - Math.max(Math.abs(u), Math.abs(v))) * mid + 0.5f);
        if (Math.abs(Math.abs(u) - 0.24f) < 0.07f || Math.abs(Math.abs(v) - 0.24f) < 0.07f) {
            return rgba(245, 222, 140, alpha);
        }
        if (Math.max(Math.abs(u), Math.abs(v)) > 0.6f || wrap((u + v) * 4, 1) < 0.18f) {
            return rgba(40, 115, 45, alpha); // mép gói và gân lá
        }
        return rgba(75, 165, 60, alpha);
    }

    /** Bao lì xì: thân đỏ, nắp đỏ sẫm viền vàng, đồng xu vàng ở giữa. */
    private static float[] envelope(float x, float y, float tilt, float mid) {
        float sin = sin(tilt), cos = (float) Math.cos(tilt);
        float u = x * cos + y * sin, v = y * cos - x * sin;
        float alpha = clamp(Math.min(0.56f - Math.abs(u), 0.82f - Math.abs(v)) * mid + 0.5f);
        float flap = -0.32f - u * u * 0.9f;
        if (hypot(u, v - flap) < 0.2f || Math.abs(v - flap) < 0.07f) return rgba(255, 205, 70, alpha);
        if (v < flap) return rgba(175, 20, 30, alpha);
        return rgba(225, 35, 40, alpha);
    }

    /** Bong bóng nước: viền tròn mảnh, ruột gần trong suốt, một đốm sáng phía trên bên trái. */
    private static float[] water(float x, float y, boolean dark, float mid) {
        float far = hypot(x, y);
        float inside = clamp((1 - far) * mid);
        if (hypot(x + 0.32f, y + 0.36f) < 0.2f) return rgba(255, 255, 255, 0.95f * inside);
        float rim = clamp(far * far * far) * 0.8f + 0.08f;
        return dark ? rgba(140, 215, 255, rim * inside) : rgba(30, 135, 205, rim * inside);
    }

    /** Lá: phiến dài nhọn hai đầu, mép xẻ răng cưa, gân giữa màu nhạt. */
    private static float[] leaf(float x, float y, float tilt, float mid, int r, int g, int b) {
        float sin = sin(tilt + 0.6f), cos = (float) Math.cos(tilt + 0.6f);
        float u = x * cos + y * sin, v = y * cos - x * sin;
        float notch = 0.65f + 0.35f * wrap((u + Math.abs(v)) * 3.5f, 1);
        float half = 0.42f * Math.max(1 - u * u, 0) * notch;
        float alpha = clamp((half - Math.abs(v)) * mid + 0.5f);
        return Math.abs(v) < 0.06f ? rgba(190, 220, 100, alpha) : rgba(r, g, b, alpha);
    }

    /** Vỏ sò hình quạt, có các khía tỏa ra từ bản lề phía dưới. */
    private static float[] shell(float x, float y, float tilt, float mid) {
        float sin = sin(tilt * 0.5f), cos = (float) Math.cos(tilt * 0.5f);
        float u = x * cos + y * sin, v = y * cos - x * sin;
        float far = hypot(u, 0.65f - v), angle = (float) Math.atan2(u, 0.65f - v);
        float edge = 1.25f + 0.1f * Math.abs((float) Math.cos(angle * 9));
        float fan = clamp(Math.min(edge - far, (1.15f - Math.abs(angle)) * far) * mid + 0.5f);
        float hinge = clamp(Math.min(0.32f - Math.abs(u), 0.14f - Math.abs(v - 0.65f)) * mid + 0.5f);
        float alpha = Math.max(fan, hinge);
        boolean groove = Math.abs(sin(angle * 4.5f)) < 0.22f && far > 0.3f;
        return groove ? rgba(225, 120, 95, alpha) : rgba(255, 180, 145, alpha);
    }

    /** Đèn trời: thân giấy cam đỏ phình ở trên, miệng vàng ở đáy. */
    private static float[] lantern(float x, float y, float mid) {
        float half = 0.68f - 0.22f * Math.max(y + 0.3f, 0) - 0.5f * Math.max(-y - 0.45f, 0);
        float alpha = clamp(Math.min(half - Math.abs(x), 0.88f - Math.abs(y)) * mid + 0.5f);
        if (y > 0.62f) return rgba(255, 225, 100, alpha);
        float glow = (y + 0.9f) * 0.5f;
        return rgba(245, Math.max(0, 80 + 100 * glow), 35, alpha);
    }

    /** Bánh trung thu: mép lượn sóng, vòng và hoa văn in nổi. */
    private static float[] cake(float x, float y, float mid) {
        float far = hypot(x, y), angle = (float) Math.atan2(y, x);
        float alpha = clamp((0.86f + 0.1f * Math.abs((float) Math.cos(angle * 5)) - far) * mid + 0.5f);
        boolean print = Math.abs(far - 0.6f) < 0.08f || (far < 0.4f && Math.abs((float) Math.cos(angle * 2)) > 0.9f);
        return print ? rgba(150, 80, 20, alpha) : rgba(222, 145, 45, alpha);
    }

    /** Bí ngô mặt cười: thân cam có múi, cuống xanh. */
    private static float[] pumpkin(float x, float y, float mid) {
        float body = (1 - hypot(x / 0.95f, (y - 0.12f) / 0.75f)) * 0.7f;
        float stem = Math.min(0.13f - Math.abs(x), 0.25f - Math.abs(y + 0.68f));
        float alpha = clamp(Math.max(body, stem) * mid + 0.5f);
        boolean eye = Math.abs(Math.abs(x) - 0.35f) < 0.14f - (y - 0.02f) && y > -0.14f && y < 0.02f;
        boolean mouth = Math.abs(x) < 0.5f && Math.abs(y - 0.45f + x * x * 0.7f) < 0.09f;
        if (body <= 0) return rgba(80, 150, 60, alpha);
        if (eye || mouth) return rgba(60, 20, 0, alpha);
        if (Math.abs(Math.abs(x) - 0.5f) < 0.05f) return rgba(210, 95, 10, alpha);
        return rgba(255, 135, 25, alpha);
    }

    /** Dơi: hai cánh mép dưới lượn sóng, đầu có tai. */
    private static float[] bat(float x, float y, float mid) {
        float u = Math.abs(x);
        float top = -0.35f + 0.25f * Math.abs(sin(u * 3)) * u;
        float bottom = 0.05f + 0.3f * Math.abs(sin(u * 7.5f)) * (1 - u * 0.5f);
        float wing = Math.min(Math.min(y - top, bottom - y), 0.98f - u);
        float head = 0.24f - hypot(x, y + 0.12f);
        float ear = Math.min(Math.min(0.08f - Math.abs(u - 0.13f), y + 0.5f), -0.2f - y);
        return rgba(155, 105, 215, clamp(Math.max(Math.max(wing, head), ear) * mid + 0.5f));
    }

    /** Bông hoa mai, hoa đào hoặc cánh rời. */
    private static float[] petal(float x, float y, boolean flower, boolean mai, float angle, boolean dark) {
        // Mai vàng, đào hồng. Nền sáng thì đậm hơn để còn thấy.
        float r = mai ? (dark ? 255 : 235) : (dark ? 255 : 230);
        float g = mai ? (dark ? 208 : 170) : (dark ? 140 : 85);
        float b = mai ? (dark ? 40 : 0) : (dark ? 175 : 135);
        if (flower) {
            float far = hypot(x, y);
            if (far < 0.24f) return mai ? rgba(215, 90, 0, 1) : rgba(255, 215, 90, 1); // nhụy
            float edge = 0.56f + 0.42f * (float) Math.sqrt(Math.abs(Math.cos((Math.atan2(y, x) + angle) * 2.5)));
            // Gần nhụy nhạt hơn một chút.
            float pale = clamp(1 - far) * 0.35f;
            return rgba(r + (255 - r) * pale, g + (255 - g) * pale, b + (255 - b) * pale, clamp((edge - far) * 8));
        }
        // Cánh rời: hình bầu dục nằm nghiêng.
        float sin = sin(angle), cos = (float) Math.cos(angle);
        float u = x * cos + y * sin, v = y * cos - x * sin;
        return rgba(r, g, b, clamp((1 - hypot(u, v * 1.7f)) * 8) * 0.9f);
    }
}
