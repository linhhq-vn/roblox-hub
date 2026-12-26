package vn.robloxhub.remote;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.view.View;

/** Thanh trên: tên app, và lời chúc năm mới ở khoảng trống bên phải như src/banner.rs của hub. */
final class HeaderView extends View {
    private static final String[] CAN = {"Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý"};
    private static final String[] CHI = {"Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi"};

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final float dp;
    private int textColor = 0xFFFFFFFF, year;
    private boolean dark = true;
    private String season = "";

    HeaderView(Context c) {
        super(c);
        dp = c.getResources().getDisplayMetrics().density;
    }

    /** `decor` rỗng = ngoài mùa hoặc đã tắt trang trí. */
    void set(int background, int text, int newYear, String decor) {
        season = decor;
        boolean darkNow = !SeasonView.light(background);
        setBackgroundColor(background);
        textColor = text;
        dark = darkNow;
        year = newYear;
        invalidate();
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float w = getWidth(), h = getHeight();
        paint.setTypeface(Typeface.DEFAULT);
        paint.setTextSize(Math.min(24 * dp, h * 0.44f));
        paint.setTextAlign(Paint.Align.LEFT);
        paint.setColor(textColor);
        canvas.drawText("Roblox Hub", 16 * dp, baseline(h / 2), paint);
        float left = 16 * dp + paint.measureText("Roblox Hub");
        if (year == 0) {
            Decor.header(getContext(), canvas, season, left, w, h);
            return;
        }
        float room = w - left - 24 * dp;
        String[] lines = {"Happy New Year " + year,
                "✿  Chúc mừng năm mới " + CAN[(year + 6) % 10] + " " + CHI[(year + 8) % 12] + "  ✿"};
        float[] part = {0.42f, 0.29f}, middle = {0.36f, 0.77f};
        Typeface[] face = {Typeface.create("cursive", Typeface.BOLD), Typeface.create(Typeface.SERIF, Typeface.BOLD_ITALIC)};
        // Vàng kim bóng đỏ trên nền tối, đỏ son bóng vàng trên nền sáng.
        int color = dark ? 0xFFFFD64F : 0xFFC81E1E, shadow = dark ? 0xFF9A1414 : 0xFFFFDC8C;
        paint.setTextAlign(Paint.Align.CENTER);
        for (int i = 0; i < 2; i++) {
            paint.setTypeface(face[i]);
            paint.setTextSize(h * part[i]);
            // Chữ dài hơn chỗ trống thì thu nhỏ cho vừa.
            float wide = paint.measureText(lines[i]);
            if (wide > room) paint.setTextSize(h * part[i] * room / wide);
            float x = (left + w) / 2, y = baseline(h * middle[i]);
            paint.setColor(shadow);
            canvas.drawText(lines[i], x + 1.5f * dp, y + 1.5f * dp, paint);
            paint.setColor(color);
            canvas.drawText(lines[i], x, y, paint);
        }
    }

    private float baseline(float middle) {
        return middle - (paint.ascent() + paint.descent()) / 2;
    }
}
