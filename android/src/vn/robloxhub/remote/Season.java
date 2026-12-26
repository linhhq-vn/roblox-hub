package vn.robloxhub.remote;

import android.content.Context;

import java.util.Calendar;
import java.util.Scanner;

/** Mùa theo ngày trên điện thoại, đọc res/raw/lich.txt (chép từ assets/lich.txt). Giống src/season.rs. */
final class Season {
    /** Các năm mà tháng Chạp ngay trước Tết đủ 30 ngày, giống CHAP_DU trên hub. */
    private static final int[] CHAP_DU = {2033, 2034, 2035, 2036, 2037, 2038, 2042, 2043, 2044, 2045, 2046, 2047, 2048};

    /** "noel", "tet", "he", "trungthu", "halloween" hoặc "" ngoài các mùa. */
    static String now(Context context) {
        Calendar c = Calendar.getInstance();
        int day = (c.get(Calendar.MONTH) + 1) * 100 + c.get(Calendar.DAY_OF_MONTH);
        int full = c.get(Calendar.YEAR) * 10000 + day;
        try (Scanner lines = new Scanner(context.getResources().openRawResource(R.raw.lich), "UTF-8")) {
            while (lines.hasNextLine()) {
                String[] w = lines.nextLine().trim().split("\\s+");
                if (w.length < 3 || w[0].startsWith("#")) continue;
                // Dài hơn 5 ký tự là có ghi năm.
                int today = w[1].length() > 5 ? full : day;
                int from = Integer.parseInt(w[1].replace("-", ""));
                int to = Integer.parseInt(w[2].replace("-", ""));
                // from > to là đợt vắt qua năm mới (Noel).
                boolean inside = from <= to ? today >= from && today <= to : today >= from || today <= to;
                if (inside) return w[0];
            }
        }
        return "";
    }

    /** Chủ đề mùa (tên file) đang bị khóa vì chưa đến mùa. */
    static boolean locked(String theme, String season) {
        String name = theme.toLowerCase(java.util.Locale.ROOT);
        boolean seasonal = name.equals("noel") || name.equals("tet") || name.equals("he")
                || name.equals("trungthu") || name.equals("halloween");
        return seasonal && !name.equals(season);
    }

    /** Năm cần chúc: từ 20h ngày 29 tháng Chạp đến hết mùng 3 Tết. 0 = không chúc. */
    static int newYear(Context context) {
        Calendar c = Calendar.getInstance();
        long today = dayNumber(c.get(Calendar.YEAR), c.get(Calendar.MONTH) + 1, c.get(Calendar.DAY_OF_MONTH));
        int hour = c.get(Calendar.HOUR_OF_DAY);
        try (Scanner lines = new Scanner(context.getResources().openRawResource(R.raw.lich), "UTF-8")) {
            while (lines.hasNextLine()) {
                String[] w = lines.nextLine().trim().split("\\s+");
                if (w.length < 3 || !w[0].equals("tet")) continue;
                String[] date = w[1].split("-");
                if (date.length != 3) continue;
                int year = Integer.parseInt(date[0]);
                long since = today - dayNumber(year, Integer.parseInt(date[1]), Integer.parseInt(date[2]));
                int first = 6;
                for (int full : CHAP_DU) if (full == year) first = 5;
                if ((since == first && hour >= 20) || (since > first && since <= 9)) return year;
            }
        }
        return 0;
    }

    private static long dayNumber(long year, long month, long day) {
        long y = month <= 2 ? year - 1 : year;
        long m = (month + 9) % 12;
        return 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day;
    }
}
