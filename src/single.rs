//! Chỉ một hub chạy, thông điệp giữa hai bản hub, phím Ctrl+số và chế độ ẩn danh.
use super::*;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading as th;
use windows::Win32::UI::WindowsAndMessaging as wm;

const WM_HUB_SHOW: u32 = wm::WM_APP + 30;
const WM_HUB_QUIT: u32 = wm::WM_APP + 31;
pub const WM_HUB_SLOT: u32 = wm::WM_APP + 32;
const PROP: PCWSTR = w!("RobloxHubVersion");

fn version() -> usize {
    let mut p = env!("CARGO_PKG_VERSION").split('.').map(|v| v.parse::<usize>().unwrap_or(0));
    let mut next = || p.next().unwrap_or(0);
    (next() << 32) | (next() << 16) | next()
}

/// Gắn số phiên bản lên cửa sổ chính để bản mở sau đọc được.
pub fn mark(main: HWND) {
    unsafe {
        let _ = wm::SetPropW(main, PROP, HANDLE(version() as *mut c_void));
    }
}

/// Cửa sổ của hub đang chạy: bản GPUI nhận ra qua số phiên bản đã gắn, bản cũ qua tên lớp.
fn find_hub() -> Option<HWND> {
    unsafe {
        let mut after = HWND::default();
        while let Ok(w) = wm::FindWindowExW(HWND::default(), after, w!("Zed::Window"), PCWSTR::null()) {
            if !wm::GetPropW(w, PROP).is_invalid() {
                return Some(w);
            }
            after = w;
        }
        wm::FindWindowW(w!("RobloxHubMain"), PCWSTR::null()).ok()
    }
}

/// false = đã có hub lo việc này, tiến trình hiện tại phải thoát.
pub fn claim() -> bool {
    unsafe {
        // Giữ suốt đời tiến trình; Windows tự đóng khi thoát.
        let _mutex = th::CreateMutexW(None, false, w!("RobloxHubSingle"));
        let another = GetLastError() == ERROR_ALREADY_EXISTS;
        let mut found = find_hub();
        // Hai bản mở gần như cùng lúc: chờ bản kia tạo xong cửa sổ.
        for _ in 0..50 {
            if found.is_some() || !another {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            found = find_hub();
        }
        let Some(old) = found else {
            return true;
        };
        let theirs = wm::GetPropW(old, PROP).0 as usize;
        if theirs >= version() {
            let mut pid = 0;
            GetWindowThreadProcessId(old, Some(&mut pid));
            let _ = wm::AllowSetForegroundWindow(pid);
            let _ = wm::PostMessageW(old, WM_HUB_SHOW, WPARAM(0), LPARAM(0));
            return false;
        }
        if theirs != 0 {
            let mut pid = 0;
            GetWindowThreadProcessId(old, Some(&mut pid));
            let process = th::OpenProcess(th::PROCESS_SYNCHRONIZE, false, pid);
            let _ = wm::PostMessageW(old, WM_HUB_QUIT, WPARAM(0), LPARAM(0));
            if let Ok(p) = process {
                let done = th::WaitForSingleObject(p, 10_000).0 == 0;
                let _ = CloseHandle(p);
                if done {
                    return true;
                }
            }
        }
        // Bản cũ chưa biết nhận yêu cầu thoát, hoặc không chịu thoát.
        msgbox::show(
            HWND::default(),
            w!("Hub bản cũ đang chạy. Bấm chuột phải vào biểu tượng ở khay, chọn Thoát, rồi mở lại bản này."),
            w!("Roblox Hub"),
            MB_OK,
        );
        false
    }
}

pub fn anon() -> bool {
    ini_get("anon").as_deref() == Some("1")
}

pub fn toggle_anon() {
    ini_set("anon", if anon() { "0" } else { "1" });
}

/// Che mọi "@tên" trong một dòng.
fn hide_handles(text: &str) -> String {
    let mut out = String::new();
    let mut hiding = false;
    for c in text.chars() {
        if hiding && (c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        hiding = c == '@';
        out.push(c);
        if hiding {
            out.push_str("••••••");
        }
    }
    out
}

#[test]
fn hides_handles() {
    assert_eq!(hide_handles("@Ab_1 đã vào"), "@•••••• đã vào");
}

fn secret_names() -> Vec<String> {
    let mut names: Vec<String> = accounts::list().into_iter().map(|a| a.name).collect();
    names.extend(roblox_watch::seen_names());
    // Tên dài thay trước, để tên ngắn không cắt mất một phần.
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    names
}

/// Che cả khung nhật ký; chỉ đọc danh sách tên một lần.
pub fn mask_all(lines: Vec<String>) -> Vec<String> {
    if !anon() {
        return lines;
    }
    let names = secret_names();
    lines
        .into_iter()
        .map(|l| names.iter().fold(hide_handles(&l), |l, n| l.replace(n, "••••••")))
        .collect()
}

/// Che tên tài khoản khi đang bật ẩn danh.
pub fn mask(text: &str) -> String {
    let mut out = text.to_string();
    if anon() {
        for n in secret_names() {
            out = out.replace(&n, "••••••");
        }
    }
    out
}

/// Ctrl+1..9: đưa bàn phím sang ô tương ứng.
pub fn focus_slot(idx: usize) {
    if prompt::is_open() || msgbox::is_open() || pin::locked() {
        return;
    }
    let target = with_state_ref(|st| st.embedded.iter().find(|e| e.slot == idx).map(|e| e.hwnd))
        .flatten();
    if let Some(w) = target {
        panes::follow(w);
        force_foreground(hwnd_of(w));
        LAST_FOCUS.set(w);
        notify_activation(hwnd_of(w), true);
    }
}

/// Thông điệp gửi tới cửa sổ chính. true = đã xử lý.
pub fn handle(hwnd: HWND, msg: u32, wp: WPARAM) -> bool {
    match msg {
        WM_HUB_SHOW => {
            log_event("Mở hub: có người chạy thêm một bản hub");
            tray::show(hwnd);
        }
        WM_HUB_QUIT => tray::quit(hwnd),
        WM_HUB_SLOT => focus_slot(wp.0),
        _ => return false,
    }
    true
}
