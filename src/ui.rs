//! Phần giao diện dùng chung: hộp bo góc mịn, trạng thái rê chuột/nhấn, logo cửa sổ.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, Ordering};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWINDOWATTRIBUTE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::PCWSTR;

use super::{c_muted, c_soft, c_text, fill, ini_get, ini_set, mix};

/// Đường kính góc (đơn vị 96 dpi): thẻ và ô bo 12, nút bo 8.
pub const CARD: f32 = 24.0;
pub const BUTTON: f32 = 16.0;

thread_local! {
    /// Cửa sổ đang có chuột và vị trí chuột trong cửa sổ đó.
    static HOT: Cell<(isize, i32, i32)> = const { Cell::new((0, 0, 0)) };
    static BUTTON_PROC: Cell<isize> = const { Cell::new(0) };
}

/// Kiểu bo góc chọn trong Cài đặt: 0 = vuông, 1 = bo nhẹ, 2 = bo tròn. 255 = chưa đọc file.
static CORNER: AtomicU8 = AtomicU8::new(255);

pub fn corner() -> usize {
    let mut now = CORNER.load(Ordering::Relaxed);
    if now == 255 {
        now = ini_get("bo_goc").and_then(|v| v.parse().ok()).filter(|v| *v <= 2).unwrap_or(2);
        CORNER.store(now, Ordering::Relaxed);
    }
    now as usize
}

pub fn set_corner(kind: usize) {
    let kind = kind.min(2);
    ini_set("bo_goc", &kind.to_string());
    CORNER.store(kind as u8, Ordering::Relaxed);
}

/// Đường kính góc theo kiểu đang chọn.
pub fn scaled_corner(diameter: i32) -> i32 {
    diameter * corner() as i32 / 2
}

/// DWMWA_WINDOW_CORNER_PREFERENCE cho cửa sổ và menu. Windows chỉ cho ba mức: 1 = vuông,
/// 3 = bo nhỏ (4), 2 = bo (8). Windows 10 bỏ qua.
pub fn round_window(window: HWND) {
    let preference: u32 = [1, 3, 2][corner()];
    unsafe {
        let _ = DwmSetWindowAttribute(window, DWMWINDOWATTRIBUTE(33), &preference as *const u32 as *const c_void, 4);
    }
}

/// Một nét: nửa độ dày và các điểm nối nhau, trong khung 18 x 18 (đơn vị 96 dpi).
type Stroke = (f32, Vec<(f32, f32)>);

/// Cung tròn thành đường gấp khúc, góc tính bằng độ, chiều kim đồng hồ từ bên phải.
fn arc(c: (f32, f32), r: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    (0..=24)
        .map(|i| (from + (to - from) * i as f32 / 24.0).to_radians())
        .map(|a| (c.0 + r * a.cos(), c.1 + r * a.sin()))
        .collect()
}

fn dot(x: f32, y: f32, half: f32) -> Stroke {
    (half, vec![(x, y), (x + 0.01, y)])
}

/// Biểu tượng nét dày, đầu tròn. Tự khử răng cưa vì đường của GDI bị răng cưa.
fn strokes(hdc: gdi::HDC, center: (i32, i32), s: f32, color: COLORREF, lines: &[Stroke]) {
    let size = (18.0 * s).ceil() as i32;
    let (left, top) = (center.0 - size / 2, center.1 - size / 2);
    for y in 0..size {
        for x in 0..size {
            let p = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            let inside = lines
                .iter()
                .flat_map(|(half, points)| points.windows(2).map(move |w| half - distance(p, w[0], w[1])))
                .fold(f32::MIN, f32::max);
            let cover = (inside * s + 0.5).clamp(0.0, 1.0);
            if cover > 0.0 {
                unsafe {
                    let under = gdi::GetPixel(hdc, left + x, top + y);
                    let _ = gdi::SetPixelV(hdc, left + x, top + y, mix(color, under, (cover * 100.0) as u32));
                }
            }
        }
    }
}

/// Dấu ">_" kiểu PowerShell.
pub fn prompt_icon(hdc: gdi::HDC, center: (i32, i32), s: f32, color: COLORREF) {
    let lines = [
        (1.35, vec![(2.0, 4.0), (8.5, 9.0), (2.0, 14.0)]),
        (1.35, vec![(10.5, 14.0), (16.0, 14.0)]),
    ];
    strokes(hdc, center, s, color, &lines);
}

/// Biểu tượng menu Cài đặt, theo thứ tự trang: Chung, Giao diện, Nhật ký, Giám sát, Bảo mật.
pub fn page_icon(hdc: gdi::HDC, page: usize, center: (i32, i32), s: f32, color: COLORREF) {
    let lines: Vec<Stroke> = match page {
        0 => {
            let mut v = vec![(1.5, arc((9.0, 9.0), 4.5, 0.0, 360.0))];
            v.extend((0..8).map(|i| {
                let (sin, cos) = (i as f32 * 45.0).to_radians().sin_cos();
                (1.5, vec![(9.0 + 5.2 * cos, 9.0 + 5.2 * sin), (9.0 + 7.1 * cos, 9.0 + 7.1 * sin)])
            }));
            v
        }
        1 => {
            let mut edge = arc((9.0, 9.0), 7.0, 65.0, 360.0);
            edge.extend([(13.6, 10.4), (11.0, 10.8), (10.6, 12.6), (12.0, 15.3)]);
            vec![(1.35, edge), dot(5.4, 9.6, 1.4), dot(7.0, 5.7, 1.4), dot(11.2, 5.7, 1.4)]
        }
        2 => return prompt_icon(hdc, center, s, color),
        3 => vec![
            (1.35, vec![(9.0, 2.0), (16.6, 15.4), (1.4, 15.4), (9.0, 2.0)]),
            (1.4, vec![(9.0, 7.8), (9.0, 9.8)]),
            dot(9.0, 12.7, 1.3),
        ],
        _ => vec![
            (1.35, vec![(3.4, 8.0), (14.6, 8.0), (14.6, 16.0), (3.4, 16.0), (3.4, 8.0)]),
            (1.35, vec![(5.6, 8.0), (5.6, 5.6)]),
            (1.35, arc((9.0, 5.6), 3.4, 180.0, 360.0)),
            (1.35, vec![(12.4, 5.6), (12.4, 8.0)]),
            (1.4, vec![(9.0, 11.2), (9.0, 12.8)]),
        ],
    };
    strokes(hdc, center, s, color, &lines);
}

/// Khoảng cách từ điểm tới đoạn thẳng a-b.
pub fn distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Logo theo mùa đã nhúng vào exe bằng build.rs (xem season.rs).
/// `small` = cỡ cho thanh tiêu đề và khay, ngược lại là cỡ lớn cho taskbar và Alt+Tab.
pub fn app_icon(small: bool) -> wm::HICON {
    let id = crate::season::now().icon_id();
    let (cx, cy) = if small { (wm::SM_CXSMICON, wm::SM_CYSMICON) } else { (wm::SM_CXICON, wm::SM_CYICON) };
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        wm::LoadImageW(
            instance,
            PCWSTR(id as *const u16),
            wm::IMAGE_ICON,
            wm::GetSystemMetrics(cx),
            wm::GetSystemMetrics(cy),
            wm::LR_SHARED,
        )
        .map(|h| wm::HICON(h.0))
        .unwrap_or_default()
    }
}

/// Đặt logo theo mùa cho cửa sổ hub (thanh tiêu đề, taskbar).
pub fn set_window_icon(hwnd: HWND) {
    // ICON_SMALL = 0, ICON_BIG = 1.
    for (kind, small) in [(0, true), (1, false)] {
        let icon = app_icon(small).0 as isize;
        unsafe {
            wm::SendMessageW(hwnd, wm::WM_SETICON, WPARAM(kind), LPARAM(icon));
        }
    }
}

/// Hộp bo góc khử răng cưa. `diameter` là đường kính góc, như RoundRect của GDI.
pub fn round_box(hdc: gdi::HDC, r: &RECT, diameter: i32, bg: COLORREF, border: COLORREF) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    // Hình tròn và viên thuốc (công tắc, chấm chọn) giữ nguyên; chỉ góc của hộp theo cài đặt.
    let diameter = if diameter < w.min(h) { scaled_corner(diameter) } else { diameter };
    let rad = (diameter / 2).min(w / 2).min(h / 2).max(0);
    let part = |left, top, right, bottom, color| unsafe {
        fill(hdc, &RECT { left, top, right, bottom }, color);
    };
    part(r.left + rad, r.top, r.right - rad, r.top + rad, bg);
    part(r.left, r.top + rad, r.right, r.bottom - rad, bg);
    part(r.left + rad, r.bottom - rad, r.right - rad, r.bottom, bg);
    if border != bg {
        part(r.left + rad, r.top, r.right - rad, r.top + 1, border);
        part(r.left + rad, r.bottom - 1, r.right - rad, r.bottom, border);
        part(r.left, r.top + rad, r.left + 1, r.bottom - rad, border);
        part(r.right - 1, r.top + rad, r.right, r.bottom - rad, border);
    }
    if rad > 0 {
        corners(hdc, r, rad, bg, border);
    }
}

/// Khử răng cưa bốn góc. Chép mỗi góc vào một DIB, trộn màu trong bộ nhớ rồi chép trả:
/// GetPixel/SetPixel từng điểm rất chậm, mỗi lần rê chuột là giao diện khựng.
fn corners(hdc: gdi::HDC, r: &RECT, rad: i32, bg: COLORREF, border: COLORREF) {
    let info = gdi::BITMAPINFO {
        bmiHeader: gdi::BITMAPINFOHEADER {
            biSize: std::mem::size_of::<gdi::BITMAPINFOHEADER>() as u32,
            biWidth: rad,
            biHeight: -rad,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    // Điểm ảnh trong DIB là 0x00RRGGBB, ngược thứ tự với COLORREF.
    let swap = |c: u32| (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF);
    unsafe {
        let memory = gdi::CreateCompatibleDC(hdc);
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(dib) = gdi::CreateDIBSection(hdc, &info, gdi::DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = gdi::DeleteDC(memory);
            return;
        };
        let old = gdi::SelectObject(memory, dib);
        for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
            let left = if right { r.right - rad } else { r.left };
            let top = if bottom { r.bottom - rad } else { r.top };
            let _ = gdi::BitBlt(memory, 0, 0, rad, rad, hdc, left, top, gdi::SRCCOPY);
            let _ = gdi::GdiFlush();
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (rad * rad) as usize);
            for dy in 0..rad {
                for dx in 0..rad {
                    let (cx, cy) = ((rad - dx) as f32 - 0.5, (rad - dy) as f32 - 0.5);
                    let d = (cx * cx + cy * cy).sqrt();
                    let cover =
                        |radius: f32| ((radius - d + 0.5).clamp(0.0, 1.0) * 100.0) as u32;
                    let outer = cover(rad as f32);
                    let x = if right { rad - 1 - dx } else { dx };
                    let y = if bottom { rad - 1 - dy } else { dy };
                    let pixel = &mut pixels[(y * rad + x) as usize];
                    let color = mix(bg, border, cover(rad as f32 - 1.0));
                    let under = COLORREF(swap(*pixel));
                    *pixel = swap(mix(color, under, outer).0);
                }
            }
            let _ = gdi::BitBlt(hdc, left, top, rad, rad, memory, 0, 0, gdi::SRCCOPY);
        }
        gdi::SelectObject(memory, old);
        let _ = gdi::DeleteObject(dib);
        let _ = gdi::DeleteDC(memory);
    }
}

/// Vẽ cả cửa sổ ra bộ đệm rồi chép lên một lần để không nháy.
pub fn buffered(hwnd: HWND, draw: impl FnOnce(gdi::HDC, RECT)) {
    buffered_plain(hwnd, |hdc, rc| {
        draw(hdc, rc);
        crate::snow::layer(hwnd, hdc, rc.right, rc.bottom);
    });
}

pub fn buffered_plain(hwnd: HWND, draw: impl FnOnce(gdi::HDC, RECT)) {
    unsafe {
        let mut ps = gdi::PAINTSTRUCT::default();
        let hdc = gdi::BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = wm::GetClientRect(hwnd, &mut rc);
        let memory = gdi::CreateCompatibleDC(hdc);
        let bitmap = gdi::CreateCompatibleBitmap(hdc, rc.right.max(1), rc.bottom.max(1));
        let old = gdi::SelectObject(memory, bitmap);
        draw(memory, rc);
        let _ = gdi::BitBlt(hdc, 0, 0, rc.right, rc.bottom, memory, 0, 0, gdi::SRCCOPY);
        gdi::SelectObject(memory, old);
        let _ = gdi::DeleteObject(bitmap);
        let _ = gdi::DeleteDC(memory);
        let _ = gdi::EndPaint(hwnd, &ps);
    }
}

fn want_leave(hwnd: HWND) {
    let mut event = km::TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<km::TRACKMOUSEEVENT>() as u32,
        dwFlags: km::TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    unsafe {
        let _ = km::TrackMouseEvent(&mut event);
    }
}

/// Gọi ở đầu window proc của cửa sổ tự vẽ nút. `key` cho biết điểm (x, y) đang
/// nằm trên nút nào, để chỉ vẽ lại khi chuột sang nút khác.
pub fn track<K: PartialEq>(hwnd: HWND, msg: u32, lp: LPARAM, key: impl Fn(POINT) -> K) {
    let raw = hwnd.0 as isize;
    let (old, x, y) = HOT.get();
    let redraw = match msg {
        wm::WM_MOUSEMOVE => {
            let now = POINT {
                x: (lp.0 & 0xFFFF) as i16 as i32,
                y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
            };
            HOT.set((raw, now.x, now.y));
            if old != raw {
                if old != 0 {
                    unsafe {
                        let _ = gdi::InvalidateRect(HWND(old as *mut c_void), None, false);
                    }
                }
                want_leave(hwnd);
                true
            } else {
                key(POINT { x, y }) != key(now)
            }
        }
        WM_MOUSELEAVE if old == raw => {
            HOT.set((0, 0, 0));
            true
        }
        wm::WM_LBUTTONDOWN | wm::WM_LBUTTONUP => true,
        _ => false,
    };
    if redraw {
        unsafe {
            let _ = gdi::InvalidateRect(hwnd, None, false);
        }
    }
}

/// Dùng trong WM_SETCURSOR: con trỏ đang ở trên chỗ bấm được thì đổi thành bàn tay.
pub fn hand_if(hwnd: HWND, wp: usize, over: impl FnOnce(POINT) -> bool) -> bool {
    if wp != hwnd.0 as usize {
        return false;
    }
    let mut p = POINT::default();
    unsafe {
        let _ = wm::GetCursorPos(&mut p);
        let _ = gdi::ScreenToClient(hwnd, &mut p);
    }
    let yes = over(p);
    if yes {
        super::set_hand_cursor();
    }
    yes
}

/// Thanh cuộn dọc không có mũi tên. `pos`, `total`, `view` tính bằng pixel.
pub struct Bar {
    pub track: RECT,
    pub thumb: RECT,
    max: i32,
}

impl Bar {
    pub fn new(track: RECT, total: i32, view: i32, pos: i32, s: f32) -> Option<Bar> {
        let len = track.bottom - track.top;
        if total <= view || view <= 0 || len <= 0 {
            return None;
        }
        let size = ((len as i64 * view as i64 / total as i64) as i32)
            .max((28.0 * s) as i32)
            .min(len);
        let max = total - view;
        let top = track.top + ((len - size) as i64 * pos.clamp(0, max) as i64 / max as i64) as i32;
        Some(Bar { track, thumb: RECT { top, bottom: top + size, ..track }, max })
    }

    /// Vùng bấm rộng hơn thanh một chút cho dễ trúng.
    pub fn hit(&self, p: POINT) -> bool {
        let wide = RECT { left: self.track.left - 4, right: self.track.right + 4, ..self.track };
        inside(&wide, p)
    }

    /// Chỗ nắm khi nhấn ở độ cao `y`: trên nút kéo thì giữ nguyên, ngoài nút thì nút nhảy tới đó.
    pub fn grab(&self, y: i32) -> i32 {
        if y >= self.thumb.top && y < self.thumb.bottom {
            y - self.thumb.top
        } else {
            (self.thumb.bottom - self.thumb.top) / 2
        }
    }

    /// Vị trí cuộn khi kéo chuột tới độ cao `y`.
    pub fn pos(&self, y: i32, grab: i32) -> i32 {
        let free = (self.track.bottom - self.track.top) - (self.thumb.bottom - self.thumb.top);
        if free <= 0 {
            return 0;
        }
        let at = (y - grab - self.track.top).clamp(0, free);
        (at as i64 * self.max as i64 / free as i64) as i32
    }

    pub fn draw(&self, hdc: gdi::HDC) {
        let w = self.track.right - self.track.left;
        round_box(hdc, &self.track, w, c_soft(), c_soft());
        round_box(hdc, &self.thumb, w, c_muted(), c_muted());
    }
}

pub fn inside(r: &RECT, p: POINT) -> bool {
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}

/// Màu nền của một nút: sáng lên khi rê chuột, đậm hơn khi nhấn.
pub fn state(hwnd: HWND, r: &RECT, bg: COLORREF) -> COLORREF {
    let (raw, x, y) = HOT.get();
    if raw != hwnd.0 as isize || !inside(r, POINT { x, y }) {
        return bg;
    }
    let down = unsafe { km::GetKeyState(km::VK_LBUTTON.0 as i32) } < 0;
    mix(c_text(), bg, if down { 18 } else { 9 })
}

pub fn is_hot(hwnd: HWND) -> bool {
    HOT.get().0 == hwnd.0 as isize
}

/// Nút BUTTON tự vẽ không báo rê chuột: chen vào window proc của nó.
pub fn watch_button(hwnd: HWND) {
    unsafe {
        let proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT = button_proc;
        let old = wm::SetWindowLongPtrW(hwnd, wm::GWLP_WNDPROC, proc as usize as isize);
        BUTTON_PROC.set(old);
    }
}

unsafe extern "system" fn button_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Nút được vẽ trọn vẹn trong WM_DRAWITEM; xóa nền trước đó chỉ gây nháy.
    if msg == wm::WM_ERASEBKGND {
        return LRESULT(1);
    }
    // Cả nút là một vùng: chỉ cần vẽ lại lúc chuột vào và ra.
    if msg == wm::WM_MOUSEMOVE || msg == WM_MOUSELEAVE {
        track(hwnd, msg, lp, |_| ());
    }
    unsafe {
        let old: wm::WNDPROC = std::mem::transmute(BUTTON_PROC.get());
        wm::CallWindowProcW(old, hwnd, msg, wp, lp)
    }
}
