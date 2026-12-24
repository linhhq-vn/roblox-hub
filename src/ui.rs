//! Phần giao diện dùng chung: hộp bo góc mịn, trạng thái rê chuột/nhấn, logo cửa sổ.

use std::cell::Cell;
use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::PCWSTR;

use super::{c_text, fill, mix};

/// Đường kính góc (đơn vị 96 dpi): thẻ và ô bo 12, nút bo 8.
pub const CARD: f32 = 24.0;
pub const BUTTON: f32 = 16.0;

thread_local! {
    /// Cửa sổ đang có chuột và vị trí chuột trong cửa sổ đó.
    static HOT: Cell<(isize, i32, i32)> = const { Cell::new((0, 0, 0)) };
    static BUTTON_PROC: Cell<isize> = const { Cell::new(0) };
}

/// Logo đã nhúng vào exe bằng build.rs (tài nguyên số 1).
pub fn app_icon() -> wm::HICON {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        wm::LoadIconW(instance, PCWSTR(1 as *const u16)).unwrap_or_default()
    }
}

/// Hộp bo góc khử răng cưa. `diameter` là đường kính góc, như RoundRect của GDI.
pub fn round_box(hdc: gdi::HDC, r: &RECT, diameter: i32, bg: COLORREF, border: COLORREF) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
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
