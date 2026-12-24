//! Báo bản mới: hỏi GitHub Releases lúc mở hub và 6 giờ một lần. Bấm vào dòng báo thì tải,
//! kiểm tra mã SHA-256, thay file exe rồi mở lại.

use std::cell::{Cell, RefCell};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging as wm;

use super::*;

const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// Kết quả từ luồng nền: số phiên bản mới hơn bản đang chạy.
static FOUND: Mutex<Option<String>> = Mutex::new(None);

thread_local! {
    static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
    static SHOWN: RefCell<String> = const { RefCell::new(String::new()) };
    /// Vị trí dòng báo trên thanh trạng thái, để bấm vào.
    static CHIP: Cell<(i32, i32, i32, i32)> = const { Cell::new((0, 0, 0, 0)) };
}

pub fn enabled() -> bool {
    ini_get("bao_ban_moi").as_deref() != Some("0")
}

pub fn toggle() {
    ini_set("bao_ban_moi", if enabled() { "0" } else { "1" });
    LAST.set(None);
}

fn parse(v: &str) -> Option<(u64, u64, u64)> {
    let mut p = v.trim().trim_start_matches('v').split('.').map(|x| x.parse().ok());
    Some((p.next()??, p.next()??, p.next()??))
}

fn newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(a), Some(b)) if a > b)
}

#[test]
fn compares_versions() {
    assert!(newer("v0.1.10", "0.1.9"));
    assert!(!newer("v0.1.9", "0.1.9"));
    assert!(!newer("linh tinh", "0.1.9"));
}

pub fn found() -> Option<String> {
    if !enabled() {
        return None;
    }
    FOUND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

const DOWNLOAD: &str = "https://github.com/linhhq-vn/roblox-hub/releases/download";
const NO_WINDOW: u32 = 0x0800_0000;

/// Kết quả tải: đường dẫn file exe mới đã kiểm tra, hoặc lý do hỏng.
static READY: Mutex<Option<Result<PathBuf, String>>> = Mutex::new(None);

thread_local! {
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

/// Mã trong SHA256SUMS.txt của file `name`.
fn expected_sum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (sum, file) = l.trim().split_once(char::is_whitespace)?;
        (file.trim() == name && sum.len() == 64).then(|| sum.to_lowercase())
    })
}

/// Dòng mã trong kết quả của certutil (các dòng còn lại theo ngôn ngữ Windows).
fn printed_sum(output: &str) -> Option<String> {
    output.lines().find_map(|l| {
        let l: String = l.chars().filter(|c| !c.is_whitespace()).collect();
        (l.len() == 64 && l.chars().all(|c| c.is_ascii_hexdigit())).then(|| l.to_lowercase())
    })
}

#[test]
fn reads_sums() {
    let a = "a".repeat(64);
    assert_eq!(expected_sum(&format!("{a}  x.exe\r\n"), "x.exe"), Some(a.clone()));
    assert_eq!(expected_sum(&format!("{a}  x.zip"), "x.exe"), None);
    assert_eq!(printed_sum(&format!("SHA256 hash of x:\r\n{}\r\nOK", a.to_uppercase())), Some(a));
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("curl.exe")
        .args(["-sfL", "--max-time", "180"])
        .args(args)
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    out.status.success().then_some(out.stdout).ok_or_else(|| "không tải được từ GitHub".into())
}

fn fetch(tag: &str, to: &Path) -> Result<(), String> {
    let name = format!("RobloxHub-{tag}-windows-x64.exe");
    let sums = curl(&[&format!("{DOWNLOAD}/{tag}/SHA256SUMS.txt")])?;
    let want = expected_sum(&String::from_utf8_lossy(&sums), &name).ok_or("bản này không có mã kiểm tra")?;
    curl(&["-o", &to.to_string_lossy(), &format!("{DOWNLOAD}/{tag}/{name}")])?;
    let out = Command::new("certutil.exe")
        .arg("-hashfile")
        .arg(to)
        .arg("SHA256")
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if printed_sum(&String::from_utf8_lossy(&out.stdout)) != Some(want) {
        return Err("file tải về không khớp mã kiểm tra".into());
    }
    Ok(())
}

/// Hỏi rồi tải bản mới ở luồng nền.
pub fn install(main: HWND) {
    let Some(tag) = found() else { return };
    // Tên phiên bản đi vào địa chỉ tải nên phải đúng dạng số.
    if BUSY.get() || parse(&tag).is_none() || !tag.chars().all(|c| c == 'v' || c == '.' || c.is_ascii_digit()) {
        return;
    }
    let text = wide_z(&format!(
        "Tải {tag}, thay bản v{} đang chạy rồi mở lại hub?\nCửa sổ Roblox vẫn giữ nguyên.",
        env!("CARGO_PKG_VERSION")
    ));
    let answer = unsafe {
        wm::MessageBoxW(main, PCWSTR(text.as_ptr()), w!("Roblox Hub"), wm::MB_YESNO | wm::MB_ICONQUESTION)
    };
    if answer != wm::IDYES {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    BUSY.set(true);
    set_status(format!("Đang tải {tag}…"));
    std::thread::spawn(move || {
        let new = exe.with_extension("new");
        let result = fetch(&tag, &new).map(|_| new.clone());
        if result.is_err() {
            let _ = std::fs::remove_file(&new);
        }
        *READY.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
    });
}

/// Đổi tên exe đang chạy (Windows cho phép), đưa file mới vào chỗ cũ rồi mở.
fn swap(new: &Path) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let old = exe.with_extension("old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old)?;
    let started = std::fs::rename(new, &exe).and_then(|_| Command::new(&exe).spawn().map(drop));
    if started.is_err() {
        // Trả lại bản cũ.
        let _ = std::fs::rename(&old, &exe);
    }
    started
}

fn finish(main: HWND) {
    let Some(result) = READY.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    BUSY.set(false);
    match result.and_then(|new| swap(&new).map_err(|e| e.to_string())) {
        Ok(()) => {
            log_event("Đã tải bản mới, mở lại hub");
            tray::quit(main);
        }
        Err(e) => {
            let text = format!("Không cập nhật được: {e}");
            log_event(&format!("Lỗi cập nhật: {e}"));
            set_status(text);
            tray::open_releases(main);
        }
    }
}

/// Gọi theo nhịp của cửa sổ chính.
pub fn tick(main: HWND) {
    finish(main);
    if !enabled() {
        return;
    }
    if LAST.get().is_none_or(|t| t.elapsed() >= EVERY) {
        // Lần đầu sau khi mở hub: dọn file exe cũ của lần cập nhật trước.
        if LAST.get().is_none()
            && let Ok(exe) = std::env::current_exe()
        {
            let _ = std::fs::remove_file(exe.with_extension("old"));
        }
        LAST.set(Some(Instant::now()));
        std::thread::spawn(|| {
            let body = accounts::get_text("api.github.com", "/repos/linhhq-vn/roblox-hub/releases/latest");
            let tag = body.as_deref().and_then(|b| accounts::json_value(b, "tag_name"));
            if let Some(tag) = tag.filter(|t| newer(t, env!("CARGO_PKG_VERSION"))) {
                *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(tag.to_string());
            }
        });
    }
    if let Some(tag) = found()
        && SHOWN.with(|s| *s.borrow() != tag)
    {
        SHOWN.with(|s| *s.borrow_mut() = tag.clone());
        let text = format!("Có bản mới {tag}");
        log_event(&text);
        tray::notify(main, &text);
        unsafe {
            let _ = InvalidateRect(main, None, false);
        }
    }
}

pub fn set_chip(r: RECT) {
    CHIP.set((r.left, r.top, r.right, r.bottom));
}

fn chip() -> RECT {
    let (left, top, right, bottom) = CHIP.get();
    RECT { left, top, right, bottom }
}

pub fn hit(p: POINT) -> bool {
    found().is_some() && ui::inside(&chip(), p)
}
