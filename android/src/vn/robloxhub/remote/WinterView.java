package vn.robloxhub.remote;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.View;

import java.util.Random;

/** Tuyết rơi và dây đèn Noel phủ trên màn hình. Không nhận chạm. */
final class WinterView extends View {
    private static final int[] BULBS = {0xFFE5484D, 0xFFF2C14E, 0xFF4CC38A, 0xFF5AA9FF};
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final float[][] flakes = new float[45][3];
    private final float dp;
    private boolean snow;
    private boolean lights;

    WinterView(Context c) {
        super(c);
        dp = c.getResources().getDisplayMetrics().density;
        Random random = new Random();
        for (float[] f : flakes) {
            f[0] = random.nextFloat();
            f[1] = random.nextFloat();
            f[2] = 1 + 2 * random.nextFloat();
        }
    }

    void set(boolean snowOn, boolean lightsOn) {
        if (snow == snowOn && lights == lightsOn) return;
        snow = snowOn;
        lights = lightsOn;
        invalidate();
    }

    @Override
    protected void onDraw(Canvas canvas) {
        int w = getWidth(), h = getHeight();
        long now = System.currentTimeMillis();
        if (lights) {
            float step = 22 * dp;
            int lit = (int) (now / 600);
            paint.setStrokeWidth(dp);
            for (int i = 0; i * step < w; i++) {
                float x = i * step + step / 2;
                paint.setColor(0xFF3A5646);
                canvas.drawLine(i * step, dp, x, 4 * dp, paint);
                canvas.drawLine(x, 4 * dp, (i + 1) * step, dp, paint);
                int color = BULBS[i % BULBS.length];
                paint.setColor((i + lit) % 2 == 0 ? color : color & 0x66FFFFFF);
                canvas.drawCircle(x, 7 * dp, 3 * dp, paint);
            }
        }
        if (snow) {
            paint.setColor(0xB0FFFFFF);
            for (float[] f : flakes) {
                f[1] += f[2] * 0.0012f;
                if (f[1] > 1) f[1] = 0;
                float sway = (float) Math.sin(now / 900.0 + f[0] * 20) * 6 * dp;
                canvas.drawCircle(f[0] * w + sway, f[1] * h, f[2] * dp, paint);
            }
        }
        // Chỉ vẽ tiếp khi có hiệu ứng, để không tốn pin.
        if (snow || lights) postInvalidateDelayed(snow ? 40 : 600);
    }
}
