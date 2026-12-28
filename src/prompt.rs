//! Hộp nhập một dòng (tên bộ làm việc, mã PIN). Chờ tới khi người dùng trả lời.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::*;

thread_local! {
    static WINDOW: Cell<isize> = const { Cell::new(0) };
    static EDIT: Cell<isize> = const { Cell::new(0) };
    static LABEL: RefCell<String> = const { RefCell::new(String::new()) };
    static ANSWER: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Đang hỏi: hub tạm ngưng chuột ảo, Hover và Ctrl+số.
pub fn is_open() -> bool {
    WINDOW.get() != 0
}

pub fn focus() {
    if is_open() {
        unsafe {
            let _ = wm::SetForegroundWindow(hwnd_of(WINDOW.get()));
        }
    }
}

fn frames(s: f32) -> [RECT; 2] {
    let r = |x: f32, y: f32, w: f32, h: f32| RECT {
        left: (x * s) as i32,
        top: (y * s) as i32,
        right: ((x + w) * s) as i32,
        bottom: ((y + h) * s) as i32,
    };
    [r(16.0, 40.0, 328.0, 32.0), r(244.0, 86.0, 100.0, 32.0)]
}

fn accept(hwnd: HWND) {
    let mut buf = [0u16; 128];
    let n = unsafe { wm::GetWindowTextW(hwnd_of(EDIT.get()), &mut buf) };
    ANSWER.with(|a| *a.borrow_mut() = Some(String::from_utf16_lossy(&buf[..n.max(0) as usize])));
    finish(hwnd);
}

/// Mở khóa chủ TRƯỚC khi hủy hộp, nếu không Windows đưa app khác lên rồi hub mới quay lại (chớp).
fn finish(hwnd: HWND) {
    unsafe {
        if let Ok(owner) = wm::GetWindow(hwnd, wm::GW_OWNER) {
            let _ = km::EnableWindow(owner, true);
        }
        let _ = wm::DestroyWindow(hwnd);
    }
}

/// None = người dùng đóng hộp. KHÔNG gọi bên trong with_state.
/// `pin` = ô chỉ nhận số và che chữ.
pub fn ask(owner: HWND, title: &str, label: &str, pin: bool) -> Option<String> {
    // ES_AUTOHSCROLL, thêm ES_PASSWORD | ES_NUMBER khi nhập PIN.
    ask_with(owner, title, label, if pin { 0x80 | 0x20 | 0x2000 } else { 0x80 })
}

/// Như ask nhưng che chữ và nhận mọi ký tự (mật khẩu).
pub fn ask_secret(owner: HWND, title: &str, label: &str) -> Option<String> {
    ask_with(owner, title, label, 0x80 | 0x20)
}

fn ask_with(owner: HWND, title: &str, label: &str, kind: u32) -> Option<String> {
    if is_open() {
        focus();
        return None;
    }
    LABEL.with(|l| *l.borrow_mut() = label.to_string());
    ANSWER.with(|a| *a.borrow_mut() = None);
    vm_reset();
    let title = wide_z(title);
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = wm::WNDCLASSEXW {
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            hCursor: wm::LoadCursorW(None, wm::IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubPrompt"),
            ..Default::default()
        };
        wm::RegisterClassExW(&class);
        // Hub đang ẩn hoặc thu nhỏ thì không gắn chủ, nếu không hộp cũng bị ẩn theo.
        let shown = wm::IsWindowVisible(owner).as_bool() && !wm::IsIconic(owner).as_bool();
        let s = scale_of(owner);
        let style = wm::WS_POPUP | wm::WS_CAPTION | wm::WS_SYSMENU;
        let mut size = RECT { left: 0, top: 0, right: (360.0 * s) as i32, bottom: (132.0 * s) as i32 };
        let _ = wm::AdjustWindowRectEx(&mut size, style, false, wm::WS_EX_TOPMOST | wm::WS_EX_DLGMODALFRAME);
        let (w, h) = (size.right - size.left, size.bottom - size.top);
        let mut at = RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(wm::SM_CXSCREEN),
            bottom: GetSystemMetrics(wm::SM_CYSCREEN),
        };
        if shown {
            let _ = wm::GetWindowRect(owner, &mut at);
        }
        let Ok(window) = wm::CreateWindowExW(
            wm::WS_EX_TOPMOST | wm::WS_EX_DLGMODALFRAME,
            w!("RobloxHubPrompt"),
            PCWSTR(title.as_ptr()),
            style,
            (at.left + at.right - w) / 2,
            (at.top + at.bottom - h) / 2,
            w,
            h,
            if shown { owner } else { HWND::default() },
            None,
            instance,
            None,
        ) else {
            return None;
        };
        WINDOW.set(window.0 as isize);
        let frame = frames(s)[0];
        let (pad, th) = ((10.0 * s) as i32, (18.0 * s) as i32);
        let edit = wm::CreateWindowExW(
            wm::WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            wm::WS_CHILD | wm::WS_VISIBLE | wm::WINDOW_STYLE(kind),
            frame.left + pad,
            (frame.top + frame.bottom - th) / 2,
            frame.right - frame.left - 2 * pad,
            th,
            window,
            None,
            instance,
            None,
        )
        .unwrap_or_default();
        wm::SendMessageW(edit, 0x0030, WPARAM(FONT.get() as usize), LPARAM(1));
        EDIT.set(edit.0 as isize);
        apply_titlebar(window);
        if shown {
            let _ = km::EnableWindow(owner, false);
        }
        let _ = wm::ShowWindow(window, wm::SW_SHOW);
        let _ = wm::SetForegroundWindow(window);
        let _ = km::SetFocus(edit);

        let mut msg = wm::MSG::default();
        while is_open() {
            if !wm::GetMessageW(&mut msg, None, 0, 0).as_bool() {
                // WM_QUIT: trả lại cho vòng lặp chính.
                wm::PostQuitMessage(msg.wParam.0 as i32);
                break;
            }
            let ours = msg.hwnd == edit || msg.hwnd == window;
            if ours && msg.message == wm::WM_KEYDOWN && msg.wParam.0 == 0x0D {
                accept(window);
            } else if ours && msg.message == wm::WM_KEYDOWN && msg.wParam.0 == 0x1B {
                finish(window);
            } else {
                let _ = wm::TranslateMessage(&msg);
                wm::DispatchMessageW(&msg);
            }
        }
        if shown {
            let _ = km::EnableWindow(owner, true);
            let _ = wm::SetForegroundWindow(owner);
        }
    }
    ANSWER.with(|a| a.borrow_mut().take())
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            wm::WM_PAINT => {
                ui::buffered(hwnd, |hdc, rc| {
                    fill(hdc, &rc, c_panel());
                    let s = scale_of(hwnd);
                    let [frame, button] = frames(s);
                    let above = RECT { top: (12.0 * s) as i32, bottom: frame.top, ..frame };
                    LABEL.with(|l| {
                        draw_text(hdc, &l.borrow(), &above, c_text(), true, DT_LEFT | DT_VCENTER | DT_SINGLELINE)
                    });
                    round_box(hdc, &frame, (ui::BUTTON * s) as i32, c_btn(), c_soft());
                    round_box(hdc, &button, (ui::BUTTON * s) as i32, c_accent(), c_accent());
                    draw_text(hdc, "OK", &button, c_on_accent(), false, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                });
                LRESULT(0)
            }
            wm::WM_CTLCOLOREDIT => system_window::edit_colors(wp),
            wm::WM_SETCURSOR if ui::hand_if(hwnd, wp.0, |p| ui::inside(&frames(scale_of(hwnd))[1], p)) => LRESULT(1),
            wm::WM_LBUTTONUP => {
                let p = POINT {
                    x: (lp.0 & 0xFFFF) as i16 as i32,
                    y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
                };
                if ui::inside(&frames(scale_of(hwnd))[1], p) {
                    accept(hwnd);
                }
                LRESULT(0)
            }
            wm::WM_CLOSE => {
                finish(hwnd);
                LRESULT(0)
            }
            wm::WM_DESTROY => {
                WINDOW.set(0);
                LRESULT(0)
            }
            _ => wm::DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
