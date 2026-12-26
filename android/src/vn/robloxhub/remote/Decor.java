package vn.robloxhub.remote;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.RectF;
import android.graphics.drawable.Drawable;
import android.view.View;

import java.io.DataInputStream;
import java.io.IOException;
import java.util.HashMap;

/**
 * Hình trang trí theo mùa, cùng bộ hình và cách xếp như src/decor.rs của hub Windows.
 * Ô tài khoản = ô game, thẻ thiết bị = sidebar, chân trang = nhật ký. Bật tắt theo công tắc dây đèn.
 */
final class Decor {
    static final int ACCOUNT = 0, DEVICE = 1;

    private static final Paint IMAGE = new Paint(Paint.FILTER_BITMAP_FLAG);
    private static final HashMap<String, Bitmap> CACHE = new HashMap<>();

    /** Tên hình, bề rộng trên Windows (96 dpi), lật ngang. */
    private static final class Item {
        final String name;
        final float width;
        final boolean mirror;

        Item(String name, float width, boolean mirror) {
            this.name = name;
            this.width = width;
            this.mirror = mirror;
        }
    }

    private static final class Set {
        Item topLeft, topRight;
        Item[] bottomLeft, bottomRight, header, sidebar, log, standing;
    }

    private static Item a(String name, float width) {
        return new Item(name, width, false);
    }

    private static Item m(String name, float width) {
        return new Item(name, width, true);
    }

    private static Item[] of(Item... items) {
        return items;
    }

    private static Set set(String season) {
        Set s = new Set();
        switch (season) {
            case "noel":
                s.topLeft = a("goc_noel", 140);
                s.topRight = m("goc_noel", 140);
                s.bottomLeft = of(a("cay", 84), a("qua", 48));
                s.bottomRight = of(a("qua", 58), a("keo", 40));
                s.header = of(a("holly", 26), a("chuong", 40), a("holly", 26));
                s.sidebar = of(a("mu", 30), a("qua", 22));
                s.log = of(a("cay", 54), a("qua", 36));
                s.standing = of(a("cay", 96), a("qua", 60), a("keo", 44));
                return s;
            case "tet":
                s.topLeft = a("canh_mai", 160);
                s.topRight = m("canh_dao", 160);
                s.bottomLeft = of(a("lixi", 90), a("thoi_vang", 60));
                s.bottomRight = of(a("phao", 56), a("lixi", 66));
                s.header = of(a("phao", 24), a("lixi", 40), a("phao", 24));
                s.sidebar = of(a("lixi", 28), a("xu", 22));
                s.log = of(a("thoi_vang", 50), a("xu", 30));
                s.standing = of(a("thoi_vang", 72), a("lixi", 84), a("xu", 48));
                return s;
            case "he":
                s.topLeft = a("goc_dua", 165);
                s.topRight = a("mat_troi", 100);
                s.bottomLeft = of(a("bong", 76), a("sao_bien", 50));
                s.bottomRight = of(a("kem", 60), a("dua_hau", 80));
                s.header = of(a("sao_bien", 28), a("mat_troi", 40), a("dua_hau", 34));
                s.sidebar = of(a("kem", 24), a("sao_bien", 26));
                s.log = of(a("dua_hau", 54), a("bong", 36));
                s.standing = of(a("bong", 74), a("dua_hau", 86), a("kem", 56));
                return s;
            case "trungthu":
                // Góc trên trái để trống như Windows (đã có trăng rằm).
                s.topRight = a("ca_chep", 100);
                s.bottomLeft = of(a("tho", 90), a("banh", 54));
                s.bottomRight = of(a("den_sao", 80), a("banh", 58));
                s.header = of(a("banh", 28), a("den_sao", 36), a("ca_chep", 36));
                s.sidebar = of(a("tho", 26), a("banh", 24));
                s.log = of(a("banh", 40), a("tho", 40));
                s.standing = of(a("tho", 90), a("banh", 56), a("banh", 44));
                return s;
            case "halloween":
                s.topLeft = a("mang_nhen", 140);
                s.topRight = m("mang_nhen", 140);
                s.bottomLeft = of(a("bi_ngo", 92), a("dau_lau", 46));
                s.bottomRight = of(a("bi_ngo", 74), a("ma", 52));
                s.header = of(a("doi", 40), a("bi_ngo", 36), m("doi", 40));
                s.sidebar = of(a("mu_phu_thuy", 30), a("ma", 22));
                s.log = of(a("ma", 34), a("bi_ngo", 46));
                s.standing = of(a("bi_ngo", 92), a("ma", 58), a("bi_ngo", 62));
                return s;
            default:
                return null;
        }
    }

    /** Đọc res/raw/tt_*: rộng u16, cao u16 (little-endian), rồi RGBA. */
    private static Bitmap bitmap(Context c, String name) {
        Bitmap cached = CACHE.get(name);
        if (cached != null) return cached;
        int id = c.getResources().getIdentifier("tt_" + name, "raw", c.getPackageName());
        if (id == 0) return null;
        try (DataInputStream in = new DataInputStream(c.getResources().openRawResource(id))) {
            int w = in.readUnsignedByte() | in.readUnsignedByte() << 8;
            int h = in.readUnsignedByte() | in.readUnsignedByte() << 8;
            byte[] data = new byte[w * h * 4];
            in.readFully(data);
            int[] pixels = new int[w * h];
            for (int i = 0; i < pixels.length; i++) {
                pixels[i] = (data[i * 4 + 3] & 255) << 24 | (data[i * 4] & 255) << 16
                        | (data[i * 4 + 1] & 255) << 8 | (data[i * 4 + 2] & 255);
            }
            Bitmap made = Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888);
            CACHE.put(name, made);
            return made;
        } catch (IOException e) {
            return null;
        }
    }

    private static float height(Bitmap b, float width) {
        return width * b.getHeight() / b.getWidth();
    }

    private static void draw(Canvas canvas, Bitmap b, float x, float y, float width, boolean mirror) {
        RectF to = new RectF(x, y, x + width, y + height(b, width));
        canvas.save();
        if (mirror) canvas.scale(-1, 1, to.centerX(), to.centerY());
        canvas.drawBitmap(b, null, to, IMAGE);
        canvas.restore();
    }

    /** Ba hình bên phải thanh trên, chỉ vẽ khi không có lời chúc năm mới. */
    static void header(Context c, Canvas canvas, String season, float left, float right, float barHeight) {
        Set set = set(season);
        if (set == null) return;
        float dp = c.getResources().getDisplayMetrics().density;
        float x = right - 12 * dp;
        for (int i = set.header.length - 1; i >= 0; i--) {
            Item item = set.header[i];
            Bitmap b = bitmap(c, item.name);
            if (b == null) continue;
            float w = item.width * dp;
            float limit = barHeight - 12 * dp;
            if (height(b, w) > limit) w *= limit / height(b, w);
            x -= w;
            if (x < left + 8 * dp) return;
            draw(canvas, b, x, (barHeight - height(b, w)) / 2, w, item.mirror);
            x -= 8 * dp;
        }
    }

    /** Nền thẻ bo góc kèm hình ở các góc. Nằm dưới chữ và nút nên không che gì. */
    static final class Card extends Drawable {
        private final Context context;
        private final String season;
        private final Set set;
        private final int color, kind;
        private final boolean empty, dark;
        private final float dp;
        private final long seed;
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private Bitmap snow;

        Card(Context c, String season, int color, boolean dark, int kind, boolean empty, long seed) {
            context = c;
            this.season = season;
            this.set = Decor.set(season);
            this.color = color;
            this.dark = dark;
            this.kind = kind;
            this.empty = empty;
            this.seed = seed;
            dp = c.getResources().getDisplayMetrics().density;
        }

        @Override
        public void draw(Canvas canvas) {
            RectF r = new RectF(getBounds());
            paint.setColor(color);
            canvas.drawRoundRect(r, 12 * dp, 12 * dp, paint);
            if (set == null) return;
            canvas.save();
            Path clip = new Path();
            clip.addRoundRect(r, 12 * dp, 12 * dp, Path.Direction.CW);
            canvas.clipPath(clip);
            canvas.translate(r.left, r.top);
            float w = r.width(), h = r.height();
            if (kind == ACCOUNT) account(canvas, w, h);
            else row(canvas, set.sidebar, w - 8 * dp, h - 4 * dp, dp);
            if (season.equals("noel")) snow(canvas, (int) w);
            canvas.restore();
        }

        private void account(Canvas canvas, float w, float h) {
            // Thẻ điện thoại nhỏ hơn ô game nhiều: thu hình còn chừng nửa cỡ Windows.
            float k = dp * 0.45f;
            corner(canvas, set.topLeft, 0, k, w);
            corner(canvas, set.topRight, 1, k, w);
            if (empty && (season.equals("trungthu") || season.equals("halloween"))) {
                Bitmap b = bitmap(context, season.equals("trungthu") ? "den_sao" : "nhen");
                if (b != null) Decor.draw(canvas, b, w * 0.62f, 0, 30 * dp, false);
            }
            // Hai cặp đứng ở đáy, xếp từ góc đi vào giữa.
            float at = 6 * dp;
            for (Item item : set.bottomLeft) {
                Bitmap b = bitmap(context, item.name);
                if (b == null) continue;
                float wide = item.width * k;
                Decor.draw(canvas, b, at, h - 2 * dp - height(b, wide), wide, item.mirror);
                at += wide + 3 * dp;
            }
            row(canvas, set.bottomRight, w - 6 * dp, h - 2 * dp, k);
        }

        private void corner(Canvas canvas, Item item, int side, float k, float w) {
            if (item == null) return;
            Bitmap b = bitmap(context, item.name);
            if (b == null) return;
            float wide = item.width * k;
            Decor.draw(canvas, b, side == 0 ? 0 : w - wide, 0, wide, item.mirror);
        }

        /** Xếp từ phải sang trái, đáy tại `bottom`. */
        private void row(Canvas canvas, Item[] items, float right, float bottom, float k) {
            float x = right;
            for (Item item : items) {
                Bitmap b = bitmap(context, item.name);
                if (b == null) continue;
                float wide = item.width * k;
                x -= wide;
                Decor.draw(canvas, b, x, bottom - height(b, wide), wide, item.mirror);
                x -= 3 * dp;
            }
        }

        private void snow(Canvas canvas, int width) {
            int inset = (int) (6 * dp), w = width - inset * 2;
            if (w <= 0) return;
            if (snow == null || snow.getWidth() != w) snow = snowBitmap(w, dp, (int) (seed % 8), dark);
            canvas.drawBitmap(snow, inset, 0, IMAGE);
        }

        @Override
        public void setAlpha(int alpha) {
        }

        @Override
        public void setColorFilter(ColorFilter filter) {
        }

        @Override
        public int getOpacity() {
            return PixelFormat.TRANSLUCENT;
        }
    }

    /** Chân trang: đồ đứng bên trái, hình của khung nhật ký bên phải. */
    static final class Footer extends View {
        private String season = "";
        private boolean dark = true;
        private Bitmap snow;

        Footer(Context c) {
            super(c);
        }

        void set(String seasonNow, boolean darkNow) {
            if (season.equals(seasonNow) && dark == darkNow) return;
            season = seasonNow;
            dark = darkNow;
            snow = null;
            invalidate();
        }

        @Override
        protected void onDraw(Canvas canvas) {
            Set set = Decor.set(season);
            if (set == null) return;
            float dp = getResources().getDisplayMetrics().density;
            float w = getWidth(), bottom = getHeight() - 6 * dp, x = 0;
            float right = w;
            for (Item item : set.log) {
                Bitmap b = bitmap(getContext(), item.name);
                if (b == null) continue;
                float wide = item.width * dp * 0.8f;
                right -= wide;
                Decor.draw(canvas, b, right, bottom - height(b, wide), wide, item.mirror);
                right -= 4 * dp;
            }
            for (Item item : set.standing) {
                Bitmap b = bitmap(getContext(), item.name);
                if (b == null) continue;
                float wide = item.width * dp * 0.6f;
                if (x + wide > right - 12 * dp) break;
                Decor.draw(canvas, b, x, bottom - height(b, wide), wide, item.mirror);
                x += wide + 6 * dp;
            }
            if (season.equals("noel") && w > 0) {
                if (snow == null || snow.getWidth() != (int) w) snow = snowBitmap((int) w, dp * 0.8f, 5, dark);
                canvas.drawBitmap(snow, 0, getHeight() - 11 * dp, IMAGE);
            }
        }
    }

    // ── Dải tuyết đọng, chuyển từ src/snowcap.rs ──

    private static float random(int i, int seed) {
        int v = i * (int) 2654435761L ^ (seed + 1) * (int) 2246822519L;
        v ^= v >>> 15;
        v *= (int) 3266489917L;
        v ^= v >>> 13;
        return (v >>> 8) / (float) (1 << 24);
    }

    private static float noise(float x, int seed) {
        int i = (int) Math.floor(x);
        float t = x - i;
        t = t * t * (3 - 2 * t);
        return random(i, seed) * (1 - t) + random(i + 1, seed) * t;
    }

    private static float clamp(float v) {
        return Math.max(0, Math.min(1, v));
    }

    private static Bitmap snowBitmap(int w, float unit, int seed, boolean dark) {
        int h = (int) Math.ceil(17 * unit);
        float[] tint = dark ? new float[] {178, 204, 232} : new float[] {140, 176, 216};
        int[] out = new int[w * h];
        for (int x = 0; x < w; x++) {
            float u = x / unit;
            float depth = 3 + 4.5f * noise(u / 38, seed) + 2 * noise(u / 13, seed + 7) + 0.6f * noise(u / 4, seed + 13);
            int cell = (int) Math.floor(u / 46);
            for (int c = cell - 1; c <= cell + 1; c++) {
                if (random(c, seed + 21) < 0.65f) {
                    float centre = (c + 0.2f + 0.6f * random(c, seed + 22)) * 46;
                    float half = 4 + 5 * random(c, seed + 23);
                    float d = (u - centre) / half;
                    if (Math.abs(d) < 1) depth += (2 + 5 * random(c, seed + 24)) * (float) Math.pow(1 - d * d, 0.8);
                }
            }
            float end = clamp(Math.min(x, w - 1 - x) / unit / 22);
            float bottom = Math.min(depth * (float) Math.sqrt(end) * unit, h - 1);
            float top = noise(u / 9, seed + 31) * 1.3f * unit * end + (1 - end) * 1.5f * unit;
            for (int y = 0; y < h; y++) {
                float py = y + 0.5f;
                float alpha = clamp(py - top + 0.5f) * clamp((bottom - py) / (1.4f * unit) + 0.5f);
                if (alpha <= 0) continue;
                float shade = (float) Math.pow(clamp((py - top) / Math.max(bottom - top, 1)), 1.8);
                float grain = (random(y * 8191 + x, seed + 41) - 0.5f) * 10;
                int color = (int) (alpha * 255) << 24;
                for (int i = 0; i < 3; i++) {
                    color |= (int) Math.max(0, Math.min(255, 255 + (tint[i] - 255) * shade + grain)) << (16 - i * 8);
                }
                // createBitmap nhận màu chưa nhân độ trong.
                out[y * w + x] = color;
            }
        }
        return Bitmap.createBitmap(out, w, h, Bitmap.Config.ARGB_8888);
    }
}
