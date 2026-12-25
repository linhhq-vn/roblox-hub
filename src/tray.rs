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
    static MENU_OWNER: Cell<isize> = const { Cell::new(0) };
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
        let mut d = data(hwnd);
        d.uFlags = sh::NIF_ICON | sh::NIF_MESSAGE | sh::NIF_TIP;
        d.uCallbackMessage = WM_TRAY;
        d.hIcon = ui::app_icon(true);
        if d.hIcon.is_invalid() {
            d.hIcon = wm::LoadIconW(None, wm::IDI_APPLICATION).unwrap_or_default();
        }
        for (to, from) in d.szTip.iter_mut().zip("Roblox Hub".encode_utf16()) {
            *to = from;
        }
        ADDED.set(sh::Shell_NotifyIconW(sh::NIM_ADD, &d).as_bool());
    }
}

/// Đổi logo ở khay khi sang mùa.
pub fn refresh_icon(hwnd: HWND) {
    if !ADDED.get() {
        return;
    }
    let mut d = data(hwnd);
    d.uFlags = sh::NIF_ICON;
    d.hIcon = ui::app_icon(true);
    unsafe {
        let _ = sh::Shell_NotifyIconW(sh::NIM_MODIFY, &d);
    }
}

/// Ctrl+Alt+H: ẩn hub xuống khay, bấm lần nữa thì hiện. Dùng được cả khi đang ở app khác.
pub fn add_hotkey(hwnd: HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse as km;
    let keys = km::MOD_CONTROL | km::MOD_ALT | km::MOD_NOREPEAT;
    if unsafe { km::RegisterHotKey(hwnd, 1, keys, u32::from(b'H')) }.is_err() {
        log_event("Lỗi: không đăng ký được phím Ctrl+Alt+H (app khác đang dùng)");
    }
}

pub fn toggle(hwnd: HWND) {
    let shown = unsafe { wm::IsWindowVisible(hwnd).as_bool() && !wm::IsIconic(hwnd).as_bool() };
    if shown {
        hide(hwnd);
        audio::silence();
    } else {
        show(hwnd);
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
    remote::event(text);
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

/// Ẩn hub xuống khay: trả chuột và đưa mọi cửa sổ Roblox ra khỏi màn hình.
pub fn hide(hwnd: HWND) {
    dropdown::close();
    settings::close();
    pin::lock();
    vm_reset();
    with_state_ref(|st| {
        for e in st.embedded.iter().filter(|e| e.docked) {
            panes::park(hwnd_of(e.hwnd));
        }
    });
    unsafe {
        let _ = wm::ShowWindow(hwnd, wm::SW_HIDE);
    }
    with_state(reposition_docked);
}

pub fn show(hwnd: HWND) {
    if !pin::unlock(hwnd) {
        return;
    }
    unsafe {
        let cmd = if wm::IsIconic(hwnd).as_bool() {
            wm::SW_RESTORE
        } else {
            wm::SW_SHOW
        };
        let _ = wm::ShowWindow(hwnd, cmd);
        let _ = wm::SetForegroundWindow(hwnd);
    }
    with_state(reposition_docked);
}

pub fn open_releases(hwnd: HWND) {
    let url = wide_z(GITHUB_URL);
    unsafe {
        sh::ShellExecuteW(
            hwnd,
            w!("open"),
            PCWSTR(url.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            wm::SW_SHOWNORMAL,
        );
    }
}

/// Cửa sổ ẩn đứng tên cho menu khay. Menu cần một cửa sổ ở foreground thì bấm ra ngoài mới
/// tự đóng; dùng cửa sổ chính sẽ kéo hub lên trước. Giữ lại tới khi thoát, vì hủy cửa sổ
/// đang active thì Windows có thể chuyển active sang hub.
fn menu_owner() -> Option<HWND> {
    unsafe {
        let old = hwnd_of(MENU_OWNER.get());
        if wm::IsWindow(old).as_bool() {
            return Some(old);
        }
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let owner = wm::CreateWindowExW(
            wm::WS_EX_TOOLWINDOW,
            w!("STATIC"),
            PCWSTR::null(),
            wm::WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            inst,
            None,
        )
        .ok()?;
        MENU_OWNER.set(owner.0 as isize);
        Some(owner)
    }
}

fn menu(hwnd: HWND) {
    use dropdown::Item;
    unsafe {
        let visible = wm::IsWindowVisible(hwnd).as_bool();
        let toggle = if visible { "Ẩn hub (chạy nền)" } else { "Mở hub" };
        // Cùng kiểu danh sách với trong hub nên màu đi theo chủ đề.
        let items = vec![
            Item::new(1, toggle),
            Item::new(2, "Xem nhật ký"),
            Item::new(3, "Thêm tài khoản"),
            Item::new(7, "Đóng tất cả Roblox"),
            Item::new(4, "Nhúng lại cửa sổ đã tách"),
            Item {
                separated: true,
                disabled: true,
                ..Item::new(0, format!("Phiên bản {}", env!("CARGO_PKG_VERSION")))
            },
            Item { disabled: GITHUB_URL.is_empty(), ..Item::new(5, "Tải phiên bản mới (GitHub)") },
            Item { separated: true, ..Item::new(6, "Thoát") },
        ];
        let mut pt = POINT::default();
        let _ = wm::GetCursorPos(&mut pt);
        let state = if !visible {
            "đang ẩn"
        } else if wm::IsIconic(hwnd).as_bool() {
            "đang thu nhỏ"
        } else {
            "đang hiện"
        };
        log_event(&format!("Menu khay: mở (hub {state})"));
        // Cửa sổ phụ nằm ở góc (0, 0) nên tọa độ client của nó trùng tọa độ màn hình.
        let Some(owner) = menu_owner() else {
            log_event("Menu khay: không tạo được cửa sổ phụ");
            return;
        };
        let _ = wm::SetForegroundWindow(owner);
        let picked = dropdown::show_left_of(owner, pt, items).unwrap_or(0);
        if picked != 0 {
            log_event(&format!("Menu khay: chọn mục {picked}"));
        } else {
            log_event("Menu khay: đóng, không chọn");
        }
        // Mọi việc ngoài "Ẩn hub" đều phải mở khóa trước.
        if picked != 0 && !(picked == 1 && visible) && !pin::unlock(hwnd) {
            return;
        }
        match picked {
            1 if visible => hide(hwnd),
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
            5 => open_releases(hwnd),
            7 => {
                let answer = msgbox::show(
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
        wm::WM_LBUTTONUP => {
            log_event("Mở hub: bấm chuột trái biểu tượng khay");
            show(hwnd);
        }
        wm::WM_RBUTTONUP => menu(hwnd),
        _ => {}
    }
    true
}
