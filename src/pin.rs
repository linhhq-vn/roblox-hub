//! Khóa hub bằng mã PIN. Chỉ ngăn người dùng chung máy bấm vào hub, không thay cho
//! tài khoản Windows riêng: ai xóa được %APPDATA%\RobloxHub\pin.dat là gỡ được khóa.
//! KHÔNG ghi PIN vào log.

use std::cell::Cell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::*;

const MAX_TRIES: u32 = 5;
const WAIT: Duration = Duration::from_secs(30);

thread_local! {
    static LOCKED: Cell<bool> = const { Cell::new(false) };
    /// Đang hỏi PIN lúc khởi động: chưa nhúng cửa sổ nào.
    static STARTING: Cell<bool> = const { Cell::new(false) };
    /// Đang ở giữa lúc hỏi (kể cả hộp báo sai): không mở hộp thứ hai.
    static ASKING: Cell<bool> = const { Cell::new(false) };
    static FAILS: Cell<u32> = const { Cell::new(0) };
    static BLOCKED: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn file() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("RobloxHub");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("pin.dat"))
}

/// Đã đặt mã PIN (dù khóa đang bật hay tắt). Ghép điện thoại chỉ cần cái này.
pub fn has_pin() -> bool {
    file().is_some_and(|p| p.exists())
}

/// Có file này là người dùng đã tắt khóa; mã PIN vẫn giữ để bật lại.
fn off_file() -> Option<PathBuf> {
    Some(file()?.with_file_name("pin.off"))
}

/// Khóa đang bật: hỏi PIN khi mở hub và trước việc nhạy cảm.
pub fn enabled() -> bool {
    has_pin() && !off_file().is_some_and(|p| p.exists())
}

pub fn locked() -> bool {
    LOCKED.get() && enabled()
}

pub fn starting() -> bool {
    STARTING.get()
}

pub fn lock() {
    LOCKED.set(enabled());
}

fn say(owner: HWND, text: &str) {
    let text = wide_z(text);
    unsafe {
        msgbox::show(owner, PCWSTR(text.as_ptr()), w!("Roblox Hub"), wm::MB_ICONWARNING | wm::MB_TOPMOST);
    }
}

/// Hỏi tới khi đúng (true) hoặc người dùng đóng hộp (false).
fn check(owner: HWND, label: &str) -> bool {
    if ASKING.replace(true) {
        prompt::focus();
        return false;
    }
    let ok = ask_until_right(owner, label);
    ASKING.set(false);
    ok
}

fn ask_until_right(owner: HWND, label: &str) -> bool {
    loop {
        if let Some(left) = BLOCKED.get().and_then(|t| t.checked_duration_since(Instant::now())) {
            say(owner, &format!("Nhập sai quá {MAX_TRIES} lần. Thử lại sau {} giây.", left.as_secs() + 1));
            return false;
        }
        let Some(typed) = prompt::ask(owner, "Roblox Hub", label, true) else {
            return false;
        };
        let saved = file()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|d| accounts::dpapi(&d, false));
        if saved.as_deref() == Some(typed.as_bytes()) {
            FAILS.set(0);
            return true;
        }
        FAILS.set(FAILS.get() + 1);
        if FAILS.get() >= MAX_TRIES {
            FAILS.set(0);
            BLOCKED.set(Some(Instant::now() + WAIT));
            log_event("Khóa PIN: nhập sai nhiều lần, chờ 30 giây");
        } else {
            say(owner, "Sai mã PIN.");
        }
    }
}

/// Mở khóa nếu đang khóa. KHÔNG gọi bên trong with_state.
pub fn unlock(owner: HWND) -> bool {
    if !locked() {
        return true;
    }
    if prompt::is_open() {
        prompt::focus();
        return false;
    }
    let ok = check(owner, "Nhập mã PIN để mở hub");
    if ok {
        LOCKED.set(false);
    }
    ok
}

/// So PIN mà không hỏi gì (cho điện thoại ghép đôi). None = chưa đặt PIN. Gọi được từ mọi luồng.
pub fn matches(typed: &str) -> Option<bool> {
    let saved = std::fs::read(file()?).ok().and_then(|d| accounts::dpapi(&d, false))?;
    Some(saved == typed.as_bytes())
}

/// Hỏi PIN trước một việc nhạy cảm. Chưa đặt PIN thì cho qua.
pub fn confirm(owner: HWND) -> bool {
    !enabled() || check(owner, "Nhập mã PIN để tiếp tục")
}

/// Gọi một lần lúc mở hub, trước khi hiện cửa sổ.
pub fn unlock_at_start(owner: HWND) -> bool {
    lock();
    STARTING.set(true);
    let ok = unlock(owner);
    STARTING.set(false);
    ok
}

/// Đặt hoặc đổi PIN.
pub fn set(owner: HWND) {
    let had = has_pin();
    if had && !check(owner, "Nhập PIN hiện tại") {
        return;
    }
    let Some(new) = prompt::ask(owner, "Đặt mã PIN", "PIN mới (4 đến 8 chữ số)", true) else {
        return;
    };
    if !(4..=8).contains(&new.len()) || !new.bytes().all(|b| b.is_ascii_digit()) {
        say(owner, "PIN phải gồm 4 đến 8 chữ số.");
        return;
    }
    if prompt::ask(owner, "Đặt mã PIN", "Nhập lại PIN mới", true).as_deref() != Some(new.as_str()) {
        say(owner, "Hai lần nhập không giống nhau, PIN chưa đổi.");
        return;
    }
    let saved = accounts::dpapi(new.as_bytes(), true)
        .zip(file())
        .is_some_and(|(data, path)| std::fs::write(path, data).is_ok());
    // Đặt lần đầu thì bật khóa luôn; đổi PIN thì giữ nguyên trạng thái bật/tắt.
    if saved && !had {
        if let Some(p) = off_file() {
            let _ = std::fs::remove_file(p);
        }
    }
    set_status(if saved { "Đã đặt mã PIN" } else { "Không lưu được mã PIN" }.into());
}

/// Bật hoặc tắt khóa mà không xóa mã PIN. Tắt thì phải nhập PIN.
pub fn toggle(owner: HWND) {
    let Some(off) = off_file() else {
        return;
    };
    if !enabled() {
        let on = std::fs::remove_file(off).is_ok();
        set_status(if on { "Đã bật khóa PIN" } else { "Không bật được khóa PIN" }.into());
    } else if check(owner, "Nhập PIN hiện tại để tắt khóa") {
        let saved = std::fs::write(off, b"").is_ok();
        if saved {
            LOCKED.set(false);
        }
        set_status(if saved { "Đã tắt khóa PIN, mã PIN vẫn được giữ" } else { "Không tắt được khóa PIN" }.into());
    }
}
