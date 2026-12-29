//! Báo bản mới: hỏi GitHub Releases lúc mở hub và 6 giờ một lần. Bấm vào dòng báo thì mở
//! trang release trên GitHub để người dùng tự tải (hub chưa có chữ ký số).

use std::cell::{Cell, RefCell};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;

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

/// Gọi theo nhịp của cửa sổ chính.
pub fn tick(main: HWND) {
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
            let _ = InvalidateRect(super::gpui_vo::khung(), None, false);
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
