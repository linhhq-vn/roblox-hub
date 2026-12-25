//! Bảng chỉ số của Roblox (Shift+F1..F5). Roblox tắt chúng mỗi lần vào server mới, nên hub
//! bấm lại phím giúp. Phím chỉ tới được cửa sổ đang có con trỏ bàn phím.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;

use super::*;

/// (bit, phím F, tên trong menu)
const ITEMS: [(u8, km::VIRTUAL_KEY, &str); 5] = [
    (1, km::VK_F5, "FPS và tóm tắt (Shift+F5)"),
    (2, km::VK_F2, "Đồ họa (Shift+F2)"),
    (4, km::VK_F3, "Mạng (Shift+F3)"),
    (8, km::VK_F4, "Vật lý (Shift+F4)"),
    (16, km::VK_F1, "Bộ nhớ và chung (Shift+F1)"),
];

/// Chờ game dựng xong rồi mới bấm.
const SETTLE: u64 = 6;

thread_local! {
    /// PID -> (giờ vào server, các bảng đã bật trong server đó).
    static DONE: RefCell<HashMap<u32, (u64, u8)>> = RefCell::new(HashMap::new());
    static STARTED: u64 = now();
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn mask() -> u8 {
    ini_get("chi_so").and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Dòng trong Cài đặt.
pub fn title() -> String {
    let count = mask().count_ones();
    let state = if count == 0 { "Tắt".to_string() } else { format!("{count} bảng") };
    format!("Chỉ số trong game: {state}")
}

pub fn menu_items() -> Vec<dropdown::Item> {
    let on = mask();
    ITEMS
        .iter()
        .map(|&(bit, _, name)| dropdown::Item {
            checked: on & bit != 0,
            ..dropdown::Item::new(bit as usize, name)
        })
        .collect()
}

pub fn toggle(bit: usize) {
    ini_set("chi_so", &(mask() ^ bit as u8).to_string());
}

fn key(vk: km::VIRTUAL_KEY, up: bool) -> km::INPUT {
    let scan = unsafe { km::MapVirtualKeyW(vk.0 as u32, km::MAPVK_VK_TO_VSC) } as u16;
    let flags = if up { km::KEYEVENTF_KEYUP } else { km::KEYBD_EVENT_FLAGS(0) };
    km::INPUT {
        r#type: km::INPUT_KEYBOARD,
        Anonymous: km::INPUT_0 {
            ki: km::KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

/// Gọi mỗi giây.
pub fn tick() {
    let started = STARTED.with(|s| *s);
    // Đang đồng bộ thì phím sẽ bị nhân sang mọi cửa sổ.
    if with_state_ref(|st| st.sync).unwrap_or(true) {
        return;
    }
    let mut pid = 0;
    unsafe {
        wm::GetWindowThreadProcessId(wm::GetForegroundWindow(), Some(&mut pid));
    }
    let Some(since) = roblox_watch::seen(pid).and_then(|s| s.play).and_then(|p| p.since) else {
        return;
    };
    // Vào server trước khi hub chạy thì không biết bảng đang bật hay tắt: không bấm.
    if since < started || now() < since + SETTLE {
        return;
    }
    let applied = DONE.with(|d| d.borrow().get(&pid).filter(|v| v.0 == since).map_or(0, |v| v.1));
    let want = mask();
    let change = want ^ applied;
    let held = [km::VK_SHIFT, km::VK_CONTROL, km::VK_MENU, km::VK_LWIN]
        .iter()
        .any(|k| unsafe { km::GetAsyncKeyState(k.0 as i32) } < 0);
    if change == 0 || held {
        return;
    }
    let mut keys = vec![key(km::VK_LSHIFT, false)];
    for &(bit, vk, _) in &ITEMS {
        if change & bit != 0 {
            keys.push(key(vk, false));
            keys.push(key(vk, true));
        }
    }
    keys.push(key(km::VK_LSHIFT, true));
    unsafe {
        km::SendInput(&keys, std::mem::size_of::<km::INPUT>() as i32);
    }
    DONE.with(|d| d.borrow_mut().insert(pid, (since, want)));
}
