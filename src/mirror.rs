//! Con trỏ "bóng" ở các ô khác khi bật Đồng bộ.
use std::cell::RefCell;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreatePolygonRgn, CreateSolidBrush, SetWindowRgn, WINDING};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

thread_local! {
    static GHOSTS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn create() -> Option<HWND> {
    unsafe {
        let inst = GetModuleHandleW(None).ok()?;
        let class = w!("HubMirrorCursor");
        // Đăng ký lại lần sau chỉ trả lỗi, không sao.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst.into(),
            lpszClassName: class,
            hbrBackground: CreateSolidBrush(COLORREF(0x0000_C8FF)),
            ..Default::default()
        });
        let h = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class, w!(""), WS_POPUP, 0, 0, 16, 22, None, None, inst, None,
        )
        .ok()?;
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 230, LWA_ALPHA);
        let arrow = [(0, 0), (0, 19), (5, 15), (8, 22), (12, 20), (9, 14), (15, 14)]
            .map(|(x, y)| POINT { x, y });
        SetWindowRgn(h, CreatePolygonRgn(&arrow, WINDING), false);
        Some(h)
    }
}

/// Hiện con trỏ bóng tại các điểm màn hình `at`, ẩn những cái thừa.
pub fn show(at: &[POINT]) {
    GHOSTS.with(|g| {
        let mut g = g.borrow_mut();
        while g.len() < at.len() {
            let Some(h) = create() else { break };
            g.push(h);
        }
        for (i, &h) in g.iter().enumerate() {
            unsafe {
                match at.get(i) {
                    Some(p) => {
                        let _ = SetWindowPos(h, HWND_TOPMOST, p.x, p.y, 0, 0,
                            SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                    }
                    None => {
                        let _ = ShowWindow(h, SW_HIDE);
                    }
                }
            }
        }
    });
}

/// Đưa các con trỏ bóng đang hiện lên trên cùng (hub vừa được đặt topmost sẽ che mất).
pub fn raise() {
    GHOSTS.with(|g| {
        for &h in g.borrow().iter() {
            unsafe {
                if IsWindowVisible(h).as_bool() {
                    let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
    });
}
