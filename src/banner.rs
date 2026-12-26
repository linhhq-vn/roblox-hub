//! Lời chúc năm mới ở khoảng trống giữa thanh trên.
//! Hiện từ 20h đêm cuối năm âm lịch đến hết mùng 3 Tết.

use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi as gdi;
use windows::core::{PCWSTR, w};

use super::{season, theme, wide};

fn font(height: i32, weight: i32, italic: u32, face: PCWSTR) -> gdi::HFONT {
    // 1 = DEFAULT_CHARSET, 5 = CLEARTYPE_QUALITY.
    unsafe { gdi::CreateFontW(-height, 0, 0, 0, weight, italic, 0, 0, 1, 0, 0, 5, 0, face) }
}

pub fn paint(hdc: gdi::HDC, groups: &[RECT], bar_h: i32, s: f32) {
    let Some(year) = season::new_year() else { return };
    // Khoảng trống rộng nhất giữa hai cụm nút.
    let mut edges: Vec<(i32, i32)> = groups.iter().map(|r| (r.left, r.right)).collect();
    edges.sort();
    let gap = edges.windows(2).map(|p| (p[0].1, p[1].0)).max_by_key(|g| g.1 - g.0);
    let Some((left, right)) = gap else { return };
    let room = right - left - (24.0 * s) as i32;
    if room < (170.0 * s) as i32 {
        return; // Cửa sổ quá hẹp.
    }

    const CAN: [&str; 10] = ["Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý"];
    const CHI: [&str; 12] = ["Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi"];
    let (can, chi) = (CAN[(year as usize + 6) % 10], CHI[(year as usize + 8) % 12]);
    let lines = [
        (format!("Happy New Year {year}"), 0.42, 700, 0, 0.36, w!("Segoe Script")),
        (format!("✿  Chúc mừng năm mới {can} {chi}  ✿"), 0.29, 700, 1, 0.77, w!("Cambria")),
    ];
    // Vàng kim bóng đỏ trên nền tối, đỏ son bóng vàng trên nền sáng (COLORREF: 0x00BBGGRR).
    let (face_color, shadow) = if theme::dark() { (0x4FD6FF, 0x14149A) } else { (0x1E1EC8, 0x8CDCFF) };

    unsafe {
        gdi::SetBkMode(hdc, gdi::TRANSPARENT);
        for (text, part, weight, italic, middle, face) in lines {
            let height = (bar_h as f32 * part) as i32;
            let mut chosen = font(height, weight, italic, face);
            let old = gdi::SelectObject(hdc, chosen);
            let (plain, mut size) = (wide(&text), SIZE::default());
            let _ = gdi::GetTextExtentPoint32W(hdc, &plain, &mut size);
            // Chữ dài hơn chỗ trống thì thu nhỏ cho vừa.
            if size.cx > room {
                gdi::SelectObject(hdc, old);
                let _ = gdi::DeleteObject(chosen);
                chosen = font(height * room / size.cx, weight, italic, face);
                gdi::SelectObject(hdc, chosen);
                let _ = gdi::GetTextExtentPoint32W(hdc, &plain, &mut size);
            }
            let x = (left + right - size.cx) / 2;
            let top = (bar_h as f32 * middle) as i32 - size.cy / 2;
            let offset = (1.5 * s).max(1.0) as i32;
            let buffer = plain;
            for (move_by, color) in [(offset, shadow), (0, face_color)] {
                gdi::SetTextColor(hdc, COLORREF(color));
                let _ = gdi::TextOutW(hdc, x + move_by, top + move_by, &buffer);
            }
            gdi::SelectObject(hdc, old);
            let _ = gdi::DeleteObject(chosen);
        }
    }
}
