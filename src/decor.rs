//! Hình trang trí ở các góc hub theo mùa (nơ, chuông, hoa mai, lá dừa, đèn ông sao, mạng nhện...).
//! Mỗi ô có đủ bộ hình ở bốn góc, thu phóng theo cỡ ô. Cửa sổ game nằm trên nền ô
//! (ô có WS_CLIPCHILDREN) nên hình không bao giờ che game.

use std::cell::RefCell;
use std::collections::HashMap;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::UI::WindowsAndMessaging as wm;

use super::season::{self, Season};
use super::{labels, scale_of, settings, sidebar, snow, snowcap, system_window};

macro_rules! sprites {
    ($($name:literal),*) => {
        fn data(name: &str) -> &'static [u8] {
            match name {
                $($name => include_bytes!(concat!("../assets/trang_tri/", $name, ".rgba")),)*
                _ => &[],
            }
        }
        #[cfg(test)]
        const NAMES: &[&str] = &[$($name),*];
    };
}

sprites!(
    "banh", "bi_ngo", "bong", "ca_chep", "canh_dao", "canh_mai", "cay", "chuong", "dau_lau", "den_sao", "doi",
    "dua_hau", "goc_dua", "goc_noel", "holly", "kem", "keo", "lixi", "ma", "mang_nhen", "mat_troi", "mu",
    "mu_phu_thuy", "nhen", "phao", "qua", "sao_bien", "tho", "thoi_vang", "xu"
);

/// (tên hình, bề rộng ở 96 dpi, lật ngang)
type Item = (&'static str, f32, bool);

struct Set {
    top_left: Item,
    top_right: Item,
    /// Xếp từ góc đi vào giữa.
    bottom_left: [Item; 2],
    bottom_right: [Item; 2],
    header: [Item; 3],
    sidebar: [Item; 2],
    log: [Item; 2],
}

fn set(season: Season) -> Option<Set> {
    let a = |name, w| (name, w, false);
    let m = |name, w| (name, w, true);
    Some(match season {
        Season::Normal => return None,
        Season::Noel => Set {
            top_left: a("goc_noel", 140.0),
            top_right: m("goc_noel", 140.0),
            bottom_left: [a("cay", 84.0), a("qua", 48.0)],
            bottom_right: [a("qua", 58.0), a("keo", 40.0)],
            header: [a("holly", 26.0), a("chuong", 40.0), a("holly", 26.0)],
            sidebar: [a("mu", 30.0), a("qua", 22.0)],
            log: [a("cay", 54.0), a("qua", 36.0)],
        },
        Season::Tet => Set {
            top_left: a("canh_mai", 160.0),
            top_right: m("canh_dao", 160.0),
            bottom_left: [a("lixi", 90.0), a("thoi_vang", 60.0)],
            bottom_right: [a("phao", 56.0), a("lixi", 66.0)],
            header: [a("phao", 24.0), a("lixi", 40.0), a("phao", 24.0)],
            sidebar: [a("lixi", 28.0), a("xu", 22.0)],
            log: [a("thoi_vang", 50.0), a("xu", 30.0)],
        },
        Season::Summer => Set {
            top_left: a("goc_dua", 165.0),
            top_right: a("mat_troi", 100.0),
            bottom_left: [a("bong", 76.0), a("sao_bien", 50.0)],
            bottom_right: [a("kem", 60.0), a("dua_hau", 80.0)],
            header: [a("sao_bien", 28.0), a("mat_troi", 40.0), a("dua_hau", 34.0)],
            sidebar: [a("kem", 24.0), a("sao_bien", 26.0)],
            log: [a("dua_hau", 54.0), a("bong", 36.0)],
        },
        Season::MidAutumn => Set {
            // Góc trên trái đã có trăng rằm (snow.rs) nên không đặt thêm.
            top_left: a("", 0.0),
            top_right: a("ca_chep", 100.0),
            bottom_left: [a("tho", 90.0), a("banh", 54.0)],
            bottom_right: [a("den_sao", 80.0), a("banh", 58.0)],
            header: [a("banh", 28.0), a("den_sao", 36.0), a("ca_chep", 36.0)],
            sidebar: [a("tho", 26.0), a("banh", 24.0)],
            log: [a("banh", 40.0), a("tho", 40.0)],
        },
        Season::Halloween => Set {
            top_left: a("mang_nhen", 140.0),
            top_right: m("mang_nhen", 140.0),
            bottom_left: [a("bi_ngo", 92.0), a("dau_lau", 46.0)],
            bottom_right: [a("bi_ngo", 74.0), a("ma", 52.0)],
            header: [a("doi", 40.0), a("bi_ngo", 36.0), m("doi", 40.0)],
            sidebar: [a("mu_phu_thuy", 30.0), a("ma", 22.0)],
            log: [a("ma", 34.0), a("bi_ngo", 46.0)],
        },
    })
}

/// Cửa sổ đang vẽ.
pub enum Spot<'a> {
    /// Cửa sổ chính, kèm các cụm nút trên thanh trên và chỗ của các ô đang hiện.
    Main(&'a [RECT], &'a [RECT]),
    /// Nền một ô, vẽ trước chữ. `empty` = ô chưa có game.
    Slot { empty: bool },
    /// Khoảng trống trên thanh tên của ô có game (giữa tên game và các nút).
    SlotHead(RECT),
    /// Dải tuyết trên mép ô, vẽ sau chữ.
    SlotTop,
    Log,
    /// Dải tuyết mép trên nhật ký, vẽ sau cùng. `window` là khung nhật ký hoặc ô nhập nằm trong nó.
    LogTop,
    Sidebar,
}

struct Sprite {
    bitmap: gdi::HBITMAP,
    w: i32,
    h: i32,
}

/// Tạo bitmap 32 bit từ điểm ảnh ARGB đã nhân sẵn độ trong.
fn bitmap(w: i32, h: i32, pixels: &[u32]) -> Option<gdi::HBITMAP> {
    let info = gdi::BITMAPINFO {
        bmiHeader: gdi::BITMAPINFOHEADER {
            biSize: std::mem::size_of::<gdi::BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bitmap = gdi::CreateDIBSection(None, &info, gdi::DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        std::slice::from_raw_parts_mut(bits as *mut u32, pixels.len()).copy_from_slice(pixels);
        Some(bitmap)
    }
}

fn blend(hdc: gdi::HDC, bitmap: gdi::HBITMAP, x: i32, y: i32, w: i32, h: i32) {
    let how = gdi::BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
    unsafe {
        let source = gdi::CreateCompatibleDC(hdc);
        let old = gdi::SelectObject(source, bitmap);
        let _ = gdi::GdiAlphaBlend(hdc, x, y, w, h, source, 0, 0, w, h, how);
        gdi::SelectObject(source, old);
        let _ = gdi::DeleteDC(source);
    }
}

thread_local! {
    static SNOW: RefCell<HashMap<(i32, i32, u32, bool), gdi::HBITMAP>> = RefCell::new(HashMap::new());
    /// Hình đã xoay đang đội trên ảnh game: (tên, bề rộng, hình).
    static TILTED: RefCell<Option<(&'static str, i32, Sprite)>> = const { RefCell::new(None) };
    /// Hình đã thu phóng, khóa theo (tên, bề rộng, lật).
    static CACHE: RefCell<HashMap<(&'static str, i32, bool), Sprite>> = RefCell::new(HashMap::new());
}

/// (rộng, cao, điểm ảnh RGBA). Mỗi file: rộng u16, cao u16, rồi RGBA.
fn decode(name: &str) -> Option<(usize, usize, &'static [u8])> {
    let data = data(name);
    let w = u16::from_le_bytes([*data.first()?, *data.get(1)?]) as usize;
    let h = u16::from_le_bytes([*data.get(2)?, *data.get(3)?]) as usize;
    let pixels = data.get(4..)?;
    (w > 0 && h > 0 && pixels.len() == w * h * 4).then_some((w, h, pixels))
}

/// Cỡ hình khi vẽ rộng `w` điểm ảnh.
fn size_of(name: &str, w: i32) -> (i32, i32) {
    match decode(name) {
        Some((sw, sh, _)) if w > 0 => (w, ((w as usize * sh + sw / 2) / sw).max(1) as i32),
        _ => (0, 0),
    }
}

/// Thu phóng bằng 4×4 mẫu nội suy cho mỗi điểm ảnh (phóng to không bị răng cưa), rồi tạo bitmap có độ trong.
fn make(name: &str, w: i32, mirror: bool) -> Option<Sprite> {
    let (sw, sh, source) = decode(name)?;
    let (w, h) = size_of(name, w);
    if w <= 0 {
        return None;
    }
    let info = gdi::BITMAPINFO {
        bmiHeader: gdi::BITMAPINFOHEADER {
            biSize: std::mem::size_of::<gdi::BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bitmap = gdi::CreateDIBSection(None, &info, gdi::DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let out = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let column = if mirror { w - 1 - x } else { x };
                // Cộng dồn màu đã nhân độ trong, đúng kiểu AlphaBlend cần.
                let mut sum = [0f32; 4];
                for j in 0..4 {
                    for i in 0..4 {
                        let u = ((column as f32 + (i as f32 + 0.5) / 4.0) * sw as f32 / w as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
                        let v = ((y as f32 + (j as f32 + 0.5) / 4.0) * sh as f32 / h as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
                        let (u0, v0) = (u as usize, v as usize);
                        let (fu, fv) = (u - u0 as f32, v - v0 as f32);
                        for (du, dv, weight) in [(0, 0, (1.0 - fu) * (1.0 - fv)), (1, 0, fu * (1.0 - fv)), (0, 1, (1.0 - fu) * fv), (1, 1, fu * fv)] {
                            let p = &source[((v0 + dv).min(sh - 1) * sw + (u0 + du).min(sw - 1)) * 4..][..4];
                            let alpha = p[3] as f32 * weight;
                            for c in 0..3 {
                                sum[c] += p[c] as f32 * alpha / 255.0;
                            }
                            sum[3] += alpha;
                        }
                    }
                }
                let [r, g, b, a] = sum.map(|v| (v / 16.0).round() as u32);
                out[(y * w + x) as usize] = a << 24 | r << 16 | g << 8 | b;
            }
        }
        Some(Sprite { bitmap, w, h })
    }
}

/// Vẽ hình rộng `w` điểm ảnh, góc trên trái tại (x, y).
fn draw(hdc: gdi::HDC, name: &'static str, w: i32, mirror: bool, x: i32, y: i32) {
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        // Đổi cỡ cửa sổ nhiều lần thì bỏ bớt hình cũ.
        if cache.len() > 64 {
            for (_, old) in cache.drain() {
                unsafe {
                    let _ = gdi::DeleteObject(old.bitmap);
                }
            }
        }
        if !cache.contains_key(&(name, w, mirror)) {
            let Some(sprite) = make(name, w, mirror) else { return };
            cache.insert((name, w, mirror), sprite);
        }
        let sprite = &cache[&(name, w, mirror)];
        blend(hdc, sprite.bitmap, x, y, sprite.w, sprite.h);
    });
}

/// Dải tuyết đọng dọc một mép ngang (chỉ Noel), xem snowcap.rs.
fn snow_edge(hdc: gdi::HDC, left: i32, right: i32, y: i32, s: f32, seed: u32) {
    let (w, h) = (right - left, (17.0 * s).ceil() as i32);
    if w <= 0 || h <= 1 {
        return;
    }
    // COLORREF không dùng ở đây: màu đáy là (đỏ, lục, lam).
    let tint = if super::theme::dark() { (178.0, 204.0, 232.0) } else { (140.0, 176.0, 216.0) };
    let key = (w, h, seed % 8, super::theme::dark());
    SNOW.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 32 {
            for (_, old) in cache.drain() {
                unsafe {
                    let _ = gdi::DeleteObject(old);
                }
            }
        }
        let bitmap = match cache.get(&key) {
            Some(&bitmap) => bitmap,
            None => {
                let Some(bitmap) = bitmap(w, h, &snowcap::pixels(w, h, s, key.2, tint)) else { return };
                cache.insert(key, bitmap);
                bitmap
            }
        };
        blend(hdc, bitmap, left, y, w, h);
    });
}

/// Đồ treo và đồ đứng để lấp chỗ trống quanh các ô.
fn filler(season: Season) -> (&'static [(&'static str, f32)], &'static [(&'static str, f32)]) {
    match season {
        Season::Normal => (&[], &[]),
        Season::Noel => (&[("chuong", 58.0), ("holly", 48.0)], &[("cay", 96.0), ("qua", 60.0), ("keo", 44.0), ("qua", 44.0)]),
        Season::Tet => (&[("phao", 48.0), ("lixi", 54.0)], &[("thoi_vang", 72.0), ("lixi", 84.0), ("xu", 48.0)]),
        Season::Summer => (&[("sao_bien", 46.0), ("mat_troi", 62.0)], &[("bong", 74.0), ("dua_hau", 86.0), ("kem", 56.0), ("sao_bien", 52.0)]),
        Season::MidAutumn => (&[("den_sao", 68.0), ("ca_chep", 72.0)], &[("tho", 90.0), ("banh", 56.0), ("banh", 44.0)]),
        Season::Halloween => (&[("nhen", 52.0), ("doi", 62.0)], &[("bi_ngo", 92.0), ("ma", 58.0), ("bi_ngo", 62.0), ("dau_lau", 46.0)]),
    }
}

/// Các khoảng trống của lưới: trên, dưới và hai bên mỗi hàng ô. Lưới đầy (3×3) thì không có.
fn gaps(grid: RECT, slots: &[RECT]) -> Vec<RECT> {
    let (Some(top), Some(bottom)) = (slots.iter().map(|r| r.top).min(), slots.iter().map(|r| r.bottom).max()) else {
        return Vec::new();
    };
    let mut free = vec![RECT { bottom: top, ..grid }, RECT { top: bottom, ..grid }];
    let mut rows: Vec<i32> = slots.iter().map(|r| r.top).collect();
    rows.sort();
    rows.dedup();
    for y in rows {
        let row = || slots.iter().filter(move |r| r.top == y);
        let (Some(left), Some(right), Some(end)) =
            (row().map(|r| r.left).min(), row().map(|r| r.right).max(), row().map(|r| r.bottom).max())
        else {
            continue;
        };
        free.push(RECT { left: grid.left, right: left, top: y, bottom: end });
        free.push(RECT { left: right, right: grid.right, top: y, bottom: end });
    }
    free
}

/// Đồ treo thả từ mép trên, đồ đứng trên mép dưới của một khoảng trống.
fn fill_gap(hdc: gdi::HDC, season: Season, r: RECT, s: f32) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if (w as f32) < 130.0 * s || (h as f32) < 90.0 * s {
        return;
    }
    let (hanging, standing) = filler(season);
    if hanging.is_empty() || standing.is_empty() {
        return;
    }
    // Khoảng thấp thì thu hình lại.
    let k = s * (h as f32 / (260.0 * s)).clamp(0.55, 1.25);
    let count = (w as f32 / (210.0 * s)).round().max(1.0) as i32;
    let step = w / count;
    let thread = unsafe { gdi::CreatePen(gdi::PS_SOLID, s.round().max(1.0) as i32, super::theme::get(super::C::ChuPhu)) };
    for i in 0..count {
        let mid = r.left + step * i + step / 2;
        // Hàng treo: dài ngắn xen kẽ cho đỡ đều tăm tắp.
        let (name, width) = hanging[i as usize % hanging.len()];
        let (pw, ph) = size_of(name, (width * k) as i32);
        let drop = (h as f32 * [0.10, 0.24, 0.16][i as usize % 3]) as i32;
        if drop + ph < h / 2 + ph / 2 {
            unsafe {
                let old = gdi::SelectObject(hdc, thread);
                let _ = gdi::MoveToEx(hdc, mid, r.top, None);
                let _ = gdi::LineTo(hdc, mid, r.top + drop + 2);
                gdi::SelectObject(hdc, old);
            }
            draw(hdc, name, pw, false, mid - pw / 2, r.top + drop);
        }
        // Hàng đứng: lệch so với hàng treo một chút.
        let (name, width) = standing[i as usize % standing.len()];
        let (pw, ph) = size_of(name, (width * k) as i32);
        if ph < h / 2 {
            let x = (mid + step / 5 - pw / 2).min(r.right - pw);
            draw(hdc, name, pw, false, x, r.bottom - ph - (3.0 * s) as i32);
        }
    }
    unsafe {
        let _ = gdi::DeleteObject(thread);
    }
    if season == Season::Noel {
        snow_edge(hdc, r.left, r.right, r.bottom - (7.0 * s) as i32, s * 0.8, 5);
    }
}

/// Gọi sau khi tô nền và trước khi vẽ chữ, để chữ luôn nằm trên hình (riêng `SlotTop` vẽ sau chữ).
/// Tắt cùng công tắc dây đèn trong Cài đặt.
pub fn paint(window: HWND, hdc: gdi::HDC, spot: Spot) {
    let season = snow::season();
    let Some(set) = set(season) else { return };
    if !snow::lights_enabled() {
        return;
    }
    let main = snow::main_window();
    let s = scale_of(main);
    let px = |v: f32| (v * s).round() as i32;
    let mut rc = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(window, &mut rc);
    }
    match spot {
        // Ô có game không vẽ bộ hình lớn (game sẽ cắt cụt): dùng thanh tên và `sync_game_corners`.
        Spot::Slot { empty: false } => {}
        Spot::Slot { empty: true } => rounded(window, hdc, rc, || corners(hdc, season, &set, rc)),
        Spot::SlotHead(free) => head(hdc, &set, free, s),
        Spot::SlotTop => {
            if season == Season::Noel {
                // Mỗi ô một dáng tuyết khác nhau.
                let seed = unsafe { wm::GetWindowLongPtrW(window, wm::GWLP_USERDATA) } as u32;
                // Ô có game: tuyết mỏng để không che tên.
                let thick = if super::slot_in_use(window) { 0.6 } else { 1.25 };
                rounded(window, hdc, rc, || snow_edge(hdc, 0, rc.right, 0, s * thick, seed));
            }
        }
        Spot::Main(groups, slots) => {
            let status_h = px(32.0);
            let log_h = if system_window::is_open() { px(240.0).min(rc.bottom / 2) } else { 0 };
            let side_w = if sidebar::is_open() { px(settings::sidebar_width() as f32).min(rc.right / 2) } else { 0 };
            let grid = RECT {
                left: px(12.0),
                // Chừa dây đèn dưới thanh trên.
                top: px(labels::size("/thanh_tren/cao")) + px(18.0),
                right: rc.right - side_w - px(12.0),
                bottom: rc.bottom - status_h - log_h - px(4.0),
            };
            // Trung Thu có trăng rằm ở góc trên trái, không treo đè lên.
            for mut free in gaps(grid, slots) {
                if season == Season::MidAutumn && free.left < px(200.0) && free.top <= grid.top {
                    free.left = px(200.0);
                }
                fill_gap(hdc, season, free, s);
            }
            // Ba hình giữa thanh trên; nhường chỗ cho lời chúc năm mới.
            let bar_h = (labels::size("/thanh_tren/cao") * s) as i32;
            let mut edges: Vec<(i32, i32)> = groups.iter().map(|r| (r.left, r.right)).collect();
            edges.sort();
            let gap = edges.windows(2).map(|p| (p[0].1, p[1].0)).max_by_key(|g| g.1 - g.0);
            if let Some((left, end)) = gap
                && end - left >= px(150.0)
                && season::new_year().is_none()
            {
                let mut x = (left + end) / 2 - set.header.iter().map(|i| px(i.1)).sum::<i32>() / 2 - px(8.0);
                for item in set.header {
                    let (w, h) = size_of(item.0, px(item.1));
                    // Hình quá cao thì thu lại cho vừa thanh.
                    let limit = bar_h - px(8.0);
                    let w = if h > limit { w * limit / h } else { w };
                    let h = size_of(item.0, w).1;
                    draw(hdc, item.0, w, item.2, x, (bar_h - h) / 2);
                    x += w + px(8.0);
                }
            }
        }
        Spot::LogTop => {
            if season == Season::Noel {
                // Ô nhập là cửa sổ con nên phải vẽ lại đúng phần tuyết rơi lên nó.
                let panel = system_window::panel();
                let mut whole = RECT::default();
                let (mut here, mut origin) = (POINT::default(), POINT::default());
                unsafe {
                    let _ = wm::GetClientRect(panel, &mut whole);
                    let _ = gdi::ClientToScreen(window, &mut here);
                    let _ = gdi::ClientToScreen(panel, &mut origin);
                }
                let (ox, oy) = (here.x - origin.x, here.y - origin.y);
                snow_edge(hdc, -px(30.0) - ox, whole.right + px(30.0) - ox, -oy, s * 1.25, 3);
            }
        }
        Spot::Log => {
            let mut x = rc.right - px(16.0);
            for item in set.log {
                let (w, h) = size_of(item.0, px(item.1));
                draw(hdc, item.0, w, item.2, x - w, rc.bottom - px(4.0) - h);
                x -= w + px(4.0);
            }
        }
        Spot::Sidebar => {
            // Hình đầu (mũ Noel...) đội trên ảnh game, ở đây chỉ còn hình thứ hai.
            let item = set.sidebar[1];
            let w = px(item.1);
            let h = size_of(item.0, w).1;
            draw(hdc, item.0, w, item.2, px(130.0), px(24.0) - h / 2);
        }
    }
}

/// Đang có trang trí mùa để vẽ (đúng mùa và công tắc dây đèn đang bật).
pub fn has_menu_art() -> bool {
    set(snow::season()).is_some() && snow::lights_enabled()
}

/// Bề rộng lớn nhất không quá `w` sao cho hình cao không quá `h`.
fn fit(name: &str, w: i32, h: i32) -> i32 {
    let tall = size_of(name, w).1;
    if tall > h { w * h / tall } else { w }
}

/// Menu khay, dải trên: hình hai góc và ba hình giữa.
pub fn tray_menu(hdc: gdi::HDC, rc: RECT, s: f32, band: i32) {
    let season = snow::season();
    let Some(set) = set(season) else { return };
    let px = |v: f32| (v * s).round() as i32;

    for (right, item) in [(false, set.top_left), (true, set.top_right)] {
        let w = fit(item.0, px(56.0), band);
        let x = if right { rc.right - w } else { rc.left };
        draw(hdc, item.0, w, item.2, x, rc.top);
    }

    let gap = px(8.0);
    let widths = set.header.map(|i| fit(i.0, px(i.1), band - px(12.0)));
    let mut x = (rc.left + rc.right - widths.iter().sum::<i32>() - 2 * gap) / 2;
    for (item, w) in set.header.into_iter().zip(widths) {
        let h = size_of(item.0, w).1;
        draw(hdc, item.0, w, item.2, x, rc.top + (band - h) / 2 + px(2.0));
        x += w + gap;
    }

    if season == Season::Noel {
        snow_edge(hdc, rc.left, rc.right, rc.top, s * 0.8, 2);
    }
}

/// Menu khay, hai hình nhỏ bên phải hàng cuối. Vẽ sau các mục để nền rê chuột không che mất.
pub fn tray_menu_foot(hdc: gdi::HDC, rc: RECT, s: f32, row: i32) {
    let Some(set) = set(snow::season()) else { return };
    let px = |v: f32| (v * s).round() as i32;
    let mut x = rc.right - px(10.0);
    for item in set.log {
        let w = fit(item.0, px(item.1), row);
        let h = size_of(item.0, w).1;
        draw(hdc, item.0, w, item.2, x - w, rc.bottom - px(5.0) - h);
        x -= w + px(4.0);
    }
}

/// Cỡ ô 1×1 trong ảnh mẫu. Bề rộng các hình trong `set` là theo ô cỡ này.
const REF_W: f32 = 1022.0;
const REF_H: f32 = 520.0;

/// Bộ hình của mùa đang bật trang trí.
fn active() -> Option<Set> {
    set(snow::season()).filter(|_| snow::lights_enabled())
}

/// Mũ Noel (mùa khác: hình tương ứng) đội ở góc trên phải ảnh game trong sidebar.
pub fn game_hat(hdc: gdi::HDC, icon: RECT) {
    let Some(set) = active() else { return };
    let item = set.sidebar[0];
    let iw = icon.right - icon.left;
    let ih = icon.bottom - icon.top;
    let mut w = iw * 2 / 3;
    // Hình cao (kem, thỏ) thu lại để không che hết ảnh game.
    let (h, limit) = (size_of(item.0, w).1, ih * 2 / 3);
    if h > limit && h > 0 {
        w = w * limit / h;
    }
    let h = size_of(item.0, w).1;
    // Vành mũ (cách tâm hình 0,3 chiều cao về phía đáy) đặt lên góc trên phải, mũ nghiêng 45° theo góc đó.
    let off = 0.3 * h as f32 * std::f32::consts::FRAC_1_SQRT_2;
    let cx = icon.right as f32 - iw as f32 * 0.14 + off;
    let cy = icon.top as f32 + ih as f32 * 0.14 - off;
    TILTED.with(|cache| {
        let mut cache = cache.borrow_mut();
        if !cache.as_ref().is_some_and(|(n, width, _)| (*n, *width) == (item.0, w)) {
            if let Some((_, _, old)) = cache.take() {
                unsafe {
                    let _ = gdi::DeleteObject(old.bitmap);
                }
            }
            *cache = tilted(item.0, w).map(|sprite| (item.0, w, sprite));
        }
        if let Some((_, _, sprite)) = cache.as_ref() {
            let x = (cx - sprite.w as f32 / 2.0).round() as i32;
            let y = (cy - sprite.h as f32 / 2.0).round() as i32;
            blend(hdc, sprite.bitmap, x, y, sprite.w, sprite.h);
        }
    });
}

/// Hình rộng `w` đã xoay 45° theo chiều kim đồng hồ, khử răng cưa bằng 4×4 mẫu mỗi điểm ảnh.
fn tilted(name: &str, w: i32) -> Option<Sprite> {
    let (sw, sh, source) = decode(name)?;
    let (w, h) = size_of(name, w);
    if w <= 0 {
        return None;
    }
    let turn = std::f32::consts::FRAC_1_SQRT_2;
    let side = ((w + h) as f32 * turn).ceil() as i32;
    let mut pixels = vec![0u32; (side * side) as usize];
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0f32; 4];
            for j in 0..4 {
                for i in 0..4 {
                    let dx = x as f32 + (i as f32 + 0.5) / 4.0 - side as f32 / 2.0;
                    let dy = y as f32 + (j as f32 + 0.5) / 4.0 - side as f32 / 2.0;
                    // Xoay ngược lại để tìm điểm trong hình gốc.
                    let u = ((dx + dy) * turn + w as f32 / 2.0) / w as f32;
                    let v = ((dy - dx) * turn + h as f32 / 2.0) / h as f32;
                    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                        continue;
                    }
                    let at = ((v * sh as f32) as usize).min(sh - 1) * sw + ((u * sw as f32) as usize).min(sw - 1);
                    let p = &source[at * 4..][..4];
                    let alpha = p[3] as f32;
                    for c in 0..3 {
                        sum[c] += p[c] as f32 * alpha / 255.0;
                    }
                    sum[3] += alpha;
                }
            }
            let [r, g, b, a] = sum.map(|v| (v / 16.0).round() as u32);
            pixels[(y * side + x) as usize] = a << 24 | r << 16 | g << 8 | b;
        }
    }
    Some(Sprite { bitmap: bitmap(side, side, &pixels)?, w: side, h: side })
}

/// Hộp quà (mùa khác: hình tương ứng) ngay dưới avatar của thẻ tài khoản.
pub fn avatar_gift(hdc: gdi::HDC, avatar: RECT, card: RECT) {
    let Some(set) = active() else { return };
    let item = set.sidebar[1];
    let room = card.bottom - avatar.bottom - 4;
    let mut w = (avatar.right - avatar.left) * 3 / 5;
    let h = size_of(item.0, w).1;
    if h > room && h > 0 {
        w = w * room.max(0) / h;
    }
    if w > 0 {
        let h = size_of(item.0, w).1;
        draw(hdc, item.0, w, item.2, (avatar.left + avatar.right - w) / 2, avatar.bottom + (room - h) / 2 + 2);
    }
}

/// Chỉ cho vẽ bên trong đường bo tròn của ô, để hình và tuyết không làm vuông góc.
fn rounded(slot: HWND, hdc: gdi::HDC, rc: RECT, paint: impl FnOnce()) {
    let round = super::ui::scaled_corner((super::ui::CARD * scale_of(slot)) as i32);
    unsafe {
        let saved = gdi::SaveDC(hdc);
        let region = gdi::CreateRoundRectRgn(0, 0, rc.right + 1, rc.bottom + 1, round, round);
        let _ = gdi::ExtSelectClipRgn(hdc, region, gdi::RGN_AND);
        let _ = gdi::DeleteObject(region);
        paint();
        let _ = gdi::RestoreDC(hdc, saved);
    }
}

/// Bộ hình bốn góc của một ô trống, to nhỏ theo cỡ ô.
fn corners(hdc: gdi::HDC, season: Season, set: &Set, rc: RECT) {
    let k = (rc.right as f32 / REF_W).min(rc.bottom as f32 / REF_H);
    let px = |v: f32| (v * k).round() as i32;
    let put = |(name, w, mirror): Item, x: i32, y: i32| {
        if w > 0.0 {
            draw(hdc, name, px(w), mirror, x, y);
        }
    };
    put(set.top_left, 0, 0);
    put(set.top_right, rc.right - px(set.top_right.1), 0);
    if season == Season::MidAutumn {
        put(("den_sao", 74.0, false), px(200.0), 0);
    }
    if season == Season::Halloween {
        put(("nhen", 54.0, false), px(190.0), 0);
    }
    // Hai cặp đứng ở đáy, xếp từ góc đi vào giữa.
    for (items, from_right) in [(set.bottom_left, false), (set.bottom_right, true)] {
        let mut at = px(14.0);
        for item in items {
            let (w, h) = size_of(item.0, px(item.1));
            let x = if from_right { rc.right - at - w } else { at };
            put(item, x, rc.bottom - px(4.0) - h);
            at += w + px(4.0);
        }
    }
}

/// Tối đa ba hình nhỏ ở cuối khoảng trống trên thanh tên; hẹp thì bớt, không đè chữ và nút.
fn head(hdc: gdi::HDC, set: &Set, free: RECT, s: f32) {
    let px = |v: f32| (v * s).round() as i32;
    let limit = free.bottom - free.top - px(6.0);
    let mut x = free.right - px(4.0);
    for item in set.header.iter().rev() {
        let mut w = px(item.1 * 0.7);
        let h = size_of(item.0, w).1;
        if h > limit && h > 0 {
            w = w * limit / h;
        }
        let h = size_of(item.0, w).1;
        x -= w;
        if w <= 0 || x < free.left {
            return;
        }
        draw(hdc, item.0, w, item.2, x, free.top + (free.bottom - free.top - h) / 2);
        x -= px(4.0);
    }
}

/// Một hình nổi trên góc game.
struct Corner {
    window: isize,
    /// (tên, rộng, x, y) đang hiện; `None` = đang ẩn.
    shown: Option<(&'static str, i32, i32, i32)>,
}

thread_local! {
    /// Khóa theo (ô, bên phải).
    static CORNERS: RefCell<HashMap<(isize, bool), Corner>> = RefCell::new(HashMap::new());
}

/// Cửa sổ trong suốt, chuột bấm xuyên qua, do hub làm chủ nên luôn nằm trên hub.
fn create_corner(main: HWND) -> Option<HWND> {
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    unsafe {
        wm::CreateWindowExW(
            wm::WS_EX_LAYERED | wm::WS_EX_TRANSPARENT | wm::WS_EX_NOACTIVATE | wm::WS_EX_TOOLWINDOW,
            PCWSTR(class.as_ptr()),
            PCWSTR::null(),
            wm::WS_POPUP,
            0, 0, 0, 0,
            main,
            None,
            None,
            None,
        )
        .ok()
    }
}

/// Đưa hình lên cửa sổ nổi tại (x, y) trên màn hình.
fn show_corner(window: HWND, name: &str, w: i32, x: i32, y: i32) -> bool {
    let Some(sprite) = make(name, w, false) else { return false };
    let blend = gdi::BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
    unsafe {
        let source = gdi::CreateCompatibleDC(None);
        let old = gdi::SelectObject(source, sprite.bitmap);
        // Cập nhật bitmap layered nhưng giữ nguyên vị trí/visibility hiện tại.
        // Sau đó chỉ dời HWND bằng SetWindowPos; tuyệt đối không hide/show sprite
        // đang hiển thị mỗi lần layout thay đổi do Sidebar hoặc Nhật ký.
        let updated = wm::UpdateLayeredWindow(
            window,
            None,
            None,
            Some(&SIZE { cx: sprite.w, cy: sprite.h }),
            source,
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            wm::ULW_ALPHA,
        )
        .is_ok();
        gdi::SelectObject(source, old);
        let _ = gdi::DeleteDC(source);
        let _ = gdi::DeleteObject(sprite.bitmap);
        let moved = wm::SetWindowPos(
            window,
            None,
            x,
            y,
            sprite.w,
            sprite.h,
            wm::SWP_NOACTIVATE | wm::SWP_NOZORDER | wm::SWP_NOREDRAW,
        ).is_ok();
        if !wm::IsWindowVisible(window).as_bool() {
            let _ = wm::ShowWindow(window, wm::SW_SHOWNOACTIVATE);
        }
        let _ = gdi::GdiFlush();
        updated && moved
    }
}

/// Cửa sổ Roblox kiểu neo cũng do hub làm chủ, có thể nổi lên trên hình: chèn hình lên ngay trên nó.
fn keep_above(window: HWND, game: HWND) {
    unsafe {
        let mut above = game;
        for _ in 0..32 {
            match wm::GetWindow(above, wm::GW_HWNDPREV) {
                Ok(next) if next == window => return,
                Ok(next) => above = next,
                Err(_) => break,
            }
        }
        let after = wm::GetWindow(game, wm::GW_HWNDPREV).unwrap_or(wm::HWND_TOP);
        let flags = wm::SWP_NOMOVE | wm::SWP_NOSIZE | wm::SWP_NOACTIVATE;
        let _ = wm::SetWindowPos(window, after, 0, 0, 0, 0, flags);
    }
}

/// (tên, rộng, x, y) của hai hình góc dưới (trái, phải) của ô `rc` đang hiện game ở `game`.
fn game_corner_spots(set: &Set, rc: RECT, game: RECT, s: f32) -> [(&'static str, i32, i32, i32); 2] {
    let px = |v: f32| (v * s).round() as i32;
    [(false, set.bottom_left[0]), (true, set.bottom_right[0])].map(|(right, item)| {
        // Bề rộng ứng với chiều cao cho trước, để hình cao như cây không lấn nhiều hơn hình thấp.
        let wide = |height: i32| height * 1000 / size_of(item.0, 1000).1.max(1);
        let side = if right { rc.right - game.right } else { game.left - rc.left };
        // Giữ hình nhỏ: cao 28. Chỉ khi game chừa lề hai bên mới to theo lề, tới 46.
        let w = side.min(wide(px(46.0))).max(wide(px(28.0)));
        let h = size_of(item.0, w).1;
        let x = if right { rc.right - w - px(3.0) } else { rc.left + px(3.0) };
        (item.0, w, x, rc.bottom - h - px(3.0))
    })
}

/// Vẽ hai hình góc vào ảnh của ô (dùng khi kéo ô, để hình đi theo ô).
/// `rc` và `game` cùng hệ toạ độ; ảnh có góc trên trái tại góc trên trái của `rc`.
pub fn draw_game_corners(hdc: gdi::HDC, rc: RECT, game: RECT, s: f32) {
    let Some(set) = active() else { return };
    for (name, w, x, y) in game_corner_spots(&set, rc, game, s) {
        draw(hdc, name, w, false, x - rc.left, y - rc.top);
    }
}

/// Gọi mỗi nhịp: đặt hình nhỏ ở hai góc dưới của từng ô có game, đi theo cửa sổ hub.
/// Game giữ nguyên cỡ; hình nằm trong phần lề trống nếu có, không thì chỉ lấn một góc nhỏ.
pub fn sync_game_corners(main: HWND) {
    // Đang bận sửa trạng thái thì để nhịp sau.
    let Some(games) = super::game_views() else { return };
    let set = set(snow::season()).filter(|_| {
        snow::lights_enabled()
            && unsafe { wm::IsWindowVisible(main).as_bool() && !wm::IsIconic(main).as_bool() }
    });
    let s = scale_of(main);
    // (ô, bên phải) -> (tên, rộng, x, y, game kiểu neo)
    let mut wanted = HashMap::new();
    // Rê chuột vào một ô thì hub tạm "xuyên chuột" để chạm thẳng vào Roblox phía dưới (và luôn nằm trên cùng).
    // Lúc đó dò cửa sổ dưới điểm sẽ ra thứ nằm sau hub, nên không dùng để đoán bị che.
    let through = unsafe { wm::GetWindowLongPtrW(main, wm::GWL_EXSTYLE) } as u32 & wm::WS_EX_TRANSPARENT.0 != 0;
    for (slot, docked, game) in games {
        let Some(set) = &set else { break };
        let mut rc = RECT::default();
        unsafe {
            if !wm::IsWindowVisible(slot).as_bool() || wm::GetWindowRect(slot, &mut rc).is_err() {
                continue;
            }
        }
        for (right, (name, w, x, y)) in [false, true].into_iter().zip(game_corner_spots(set, rc, game, s)) {
            let h = size_of(name, w).1;
            // Bảng, hộp thoại hay ứng dụng khác đang che chỗ này thì ẩn.
            let under = unsafe { wm::WindowFromPoint(POINT { x: x + w / 2, y: y + h / 2 }) };
            let ours = through
                || under == slot
                || unsafe { wm::IsChild(slot, under).as_bool() }
                || docked == Some(under);
            if ours && w > 0 {
                wanted.insert((slot.0 as isize, right), (name, w, x, y, docked));
            }
        }
    }
    CORNERS.with(|cell| {
        let Ok(mut corners) = cell.try_borrow_mut() else { return };
        for (key, corner) in corners.iter_mut() {
            if !wanted.contains_key(key) && corner.shown.take().is_some() {
                unsafe {
                    let _ = wm::ShowWindow(HWND(corner.window as *mut std::ffi::c_void), wm::SW_HIDE);
                }
            }
        }
        for (key, (name, w, x, y, docked)) in wanted {
            if !corners.contains_key(&key) {
                let Some(window) = create_corner(main) else { continue };
                corners.insert(key, Corner { window: window.0 as isize, shown: None });
            }
            let Some(corner) = corners.get_mut(&key) else { continue };
            let window = HWND(corner.window as *mut std::ffi::c_void);
            if corner.shown != Some((name, w, x, y)) {
                // Giữ sprite đang hiện; cập nhật bitmap và dời HWND tại chỗ.
                // Chỉ ShowWindow bên trong show_corner khi sprite thực sự đang ẩn.
                if show_corner(window, name, w, x, y) {
                    corner.shown = Some((name, w, x, y));
                }
            }
            if let Some(game) = docked {
                keep_above(window, game);
            }
        }
    });
}

#[test]
fn sprites_are_valid() {
    for name in NAMES {
        assert!(decode(name).is_some(), "{name}");
    }
    for season in [Season::Noel, Season::Tet, Season::Summer, Season::MidAutumn, Season::Halloween] {
        let set = set(season).unwrap();
        let all = [set.top_left, set.top_right].into_iter()
            .chain(set.bottom_left).chain(set.bottom_right).chain(set.header).chain(set.sidebar).chain(set.log);
        for (name, w, _) in all {
            assert!(w == 0.0 || decode(name).is_some(), "{name}");
        }
    }
}
