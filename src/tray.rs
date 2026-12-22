// src/tray.rs — biểu tượng ở khay hệ thống: đóng cửa sổ hub thì hub chạy nền.
use super::*;
use std::cell::Cell;
use windows::Win32::UI::Shell as sh;
use windows::Win32::UI::WindowsAndMessaging as wm;

/// Điền link trang tải (vd "https://github.com/ten/repo/releases"). Để trống thì mục này bị mờ.
const GITHUB_URL: &str = "https://github.com/linhhq-vn/roblox-hub/releases";
const WM_TRAY: u32 = wm::WM_APP + 20;

thread_local! {
    static ADDED: Cell<bool> = const { Cell::new(false) };
    static QUIT: Cell<bool> = const { Cell::new(false) };
}

fn data(hwnd: HWND) -> sh::NOTIFYICONDATAW {
    sh::NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<sh::NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

pub fn add(hwnd: HWND) {
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let mut d = data(hwnd);
        d.uFlags = sh::NIF_ICON | sh::NIF_MESSAGE | sh::NIF_TIP;
        d.uCallbackMessage = WM_TRAY;
        d.hIcon = wm::LoadIconW(inst, PCWSTR(1 as *const u16))
            .or_else(|_| wm::LoadIconW(None, wm::IDI_APPLICATION))
            .unwrap_or_default();
        for (to, from) in d.szTip.iter_mut().zip("Roblox Hub".encode_utf16()) {
            *to = from;
        }
        ADDED.set(sh::Shell_NotifyIconW(sh::NIM_ADD, &d).as_bool());
    }
}

pub fn remove(hwnd: HWND) {
    unsafe {
        let _ = sh::Shell_NotifyIconW(sh::NIM_DELETE, &data(hwnd));
    }
}

/// true = bấm X chỉ ẩn hub. Không có biểu tượng khay thì X vẫn thoát như cũ.
pub fn hide_instead_of_close() -> bool {
    ADDED.get() && !QUIT.get()
}

/// Thoát hẳn (không chỉ ẩn xuống khay).
pub fn quit(hwnd: HWND) {
    QUIT.set(true);
    unsafe {
        wm::SendMessageW(hwnd, wm::WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// Bong bóng thông báo, chỉ khi hub đang ẩn hoặc thu nhỏ.
pub fn notify(main: HWND, text: &str) {
    unsafe {
        if !ADDED.get() || (wm::IsWindowVisible(main).as_bool() && !wm::IsIconic(main).as_bool()) {
            return;
        }
        let mut d = data(main);
        d.uFlags = sh::NIF_INFO;
        d.dwInfoFlags = sh::NIIF_WARNING;
        // Chừa ô cuối làm ký tự kết thúc.
        for (to, from) in d.szInfo.iter_mut().take(255).zip(single::mask(text).encode_utf16()) {
            *to = from;
        }
        for (to, from) in d.szInfoTitle.iter_mut().zip("Roblox Hub".encode_utf16()) {
            *to = from;
        }
        let _ = sh::Shell_NotifyIconW(sh::NIM_MODIFY, &d);
    }
}

pub fn show(hwnd: HWND) {
    unsafe {
        let cmd = if wm::IsIconic(hwnd).as_bool() {
            wm::SW_RESTORE
        } else {
            wm::SW_SHOW
        };
        let _ = wm::ShowWindow(hwnd, cmd);
        let _ = wm::SetForegroundWindow(hwnd);
    }
}

fn menu(hwnd: HWND) {
    unsafe {
        let Ok(m) = wm::CreatePopupMenu() else {
            return;
        };
        let visible = wm::IsWindowVisible(hwnd).as_bool();
        let item = |id: usize, text: &str, enabled: bool| {
            let w = wide_z(text);
            let flags = if enabled {
                wm::MF_STRING
            } else {
                wm::MF_GRAYED
            };
            let _ = wm::AppendMenuW(m, flags, id, PCWSTR(w.as_ptr()));
        };
        let line = || {
            let _ = wm::AppendMenuW(m, wm::MF_SEPARATOR, 0, PCWSTR::null());
        };
        item(
            1,
            if visible {
                "Ẩn hub (chạy nền)"
            } else {
                "Mở hub"
            },
            true,
        );
        item(2, "Xem nhật ký", true);
        item(3, "Thêm tài khoản", true);
        item(7, "Đóng tất cả Roblox", true);
        item(4, "Nhúng lại cửa sổ đã tách", true);
        line();
        item(
            0,
            &format!("Phiên bản {}", env!("CARGO_PKG_VERSION")),
            false,
        );
        item(5, "Tải phiên bản mới (GitHub)", !GITHUB_URL.is_empty());
        line();
        item(6, "Thoát", true);
        let mut pt = POINT::default();
        let _ = wm::GetCursorPos(&mut pt);
        let _ = wm::SetForegroundWindow(hwnd);
        let picked = wm::TrackPopupMenu(
            m,
            wm::TPM_RETURNCMD | wm::TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = wm::DestroyMenu(m);
        match picked.0 {
            1 if visible => {
                vm_reset();
                let _ = wm::ShowWindow(hwnd, wm::SW_HIDE);
            }
            1 => show(hwnd),
            2 => {
                show(hwnd);
                if !system_window::is_open() {
                    system_window::toggle();
                }
            }
            3 => {
                show(hwnd);
                wm::SendMessageW(hwnd, wm::WM_COMMAND, WPARAM(ID_LAUNCH), LPARAM(0));
            }
            4 => {
                show(hwnd);
                with_state(|st| {
                    reembed(st);
                    layout(st);
                });
            }
            5 => {
                let url = wide_z(GITHUB_URL);
                sh::ShellExecuteW(
                    hwnd,
                    w!("open"),
                    PCWSTR(url.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    wm::SW_SHOWNORMAL,
                );
            }
            7 => {
                let answer = wm::MessageBoxW(
                    hwnd,
                    w!("Đóng tất cả Roblox đang chạy? Game chưa lưu sẽ mất."),
                    w!("Roblox Hub"),
                    wm::MB_YESNO | wm::MB_ICONQUESTION,
                );
                if answer == wm::IDYES {
                    kill_all_roblox();
                }
            }
            6 => {
                QUIT.set(true);
                wm::SendMessageW(hwnd, wm::WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            _ => {}
        }
    }
}

pub fn handle(hwnd: HWND, msg: u32, lp: LPARAM) -> bool {
    if msg != WM_TRAY {
        return false;
    }
    match lp.0 as u32 {
        wm::WM_LBUTTONUP => show(hwnd),
        wm::WM_RBUTTONUP => menu(hwnd),
        _ => {}
    }
    true
}
