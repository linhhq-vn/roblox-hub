//! Bộ làm việc: kiểu lưới, tài khoản theo ô và ID game (%APPDATA%\RobloxHub\workspaces.tsv).

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::*;

/// Chờ cửa sổ của tài khoản hiện ra tối đa chừng này.
const WAIT: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, PartialEq, Debug)]
pub struct Workspace {
    pub name: String,
    /// Chỉ số trong PRESETS; None = Auto.
    grid: Option<usize>,
    place: String,
    /// (ô, ID tài khoản)
    seats: Vec<(usize, u64)>,
}

thread_local! {
    /// (tên tài khoản, ô muốn vào, hạn chờ)
    static WANTED: RefCell<Vec<(String, usize, Instant)>> = const { RefCell::new(Vec::new()) };
}

/// Cửa sổ sắp mở của tài khoản này phải vào ô này.
pub fn want(name: &str, slot: usize) {
    WANTED.with(|w| {
        let mut w = w.borrow_mut();
        w.retain(|(n, s, _)| n != name && *s != slot);
        w.push((name.to_string(), slot, Instant::now() + WAIT));
    });
}

pub fn wanted(name: &str) -> Option<usize> {
    WANTED.with(|w| {
        let mut w = w.borrow_mut();
        w.retain(|x| x.2 > Instant::now());
        w.iter().find(|x| x.0 == name).map(|x| x.1)
    })
}

/// Các ô đang giữ chỗ cho tài khoản khác.
pub fn reserved(except: &str) -> Vec<usize> {
    WANTED.with(|w| w.borrow().iter().filter(|x| x.0 != except).map(|x| x.1).collect())
}

pub fn arrived(name: &str) {
    WANTED.with(|w| w.borrow_mut().retain(|x| x.0 != name));
}

fn file() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("RobloxHub");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("workspaces.tsv"))
}

fn line(w: &Workspace) -> String {
    let grid = w.grid.map_or("auto".to_string(), |g| g.to_string());
    let seats: Vec<String> = w.seats.iter().map(|(s, id)| format!("{s}:{id}")).collect();
    format!("{}\t{grid}\t{}\t{}\n", w.name, w.place, seats.join(","))
}

fn parse(line: &str) -> Option<Workspace> {
    let mut p = line.split('\t');
    let name = p.next().filter(|n| !n.is_empty())?.to_string();
    let grid = p.next()?.parse().ok().filter(|g| *g < PRESETS.len());
    let place = p.next()?.to_string();
    let seats = p
        .next()?
        .split(',')
        .filter_map(|s| {
            let (slot, id) = s.split_once(':')?;
            Some((slot.parse().ok().filter(|s| *s < MAX_SLOTS)?, id.parse().ok()?))
        })
        .collect();
    Some(Workspace { name, grid, place, seats })
}

#[test]
fn round_trip() {
    let w = Workspace { name: "Farm tối".into(), grid: None, place: "123".into(), seats: vec![(0, 7), (3, 9)] };
    assert_eq!(parse(line(&w).trim_end_matches('\n')), Some(w));
}

pub fn load() -> Vec<Workspace> {
    file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
        .lines()
        .filter_map(parse)
        .collect()
}

fn store(all: &[Workspace]) -> bool {
    let text: String = all.iter().map(line).collect();
    file().is_some_and(|p| {
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(tmp, p)).is_ok()
    })
}

fn confirm(owner: HWND, text: &str) -> bool {
    let text = wide_z(text);
    let flags = wm::MB_YESNO | wm::MB_ICONQUESTION;
    unsafe { wm::MessageBoxW(owner, PCWSTR(text.as_ptr()), w!("Roblox Hub"), flags) == wm::IDYES }
}

/// Tên tài khoản đã lưu đang chơi trong một cửa sổ (mở từ hub hoặc bằng Roblox).
fn account_of(raw: isize, saved: &[accounts::Account]) -> Option<String> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd_of(raw), Some(&mut pid)) };
    ACCOUNT_PIDS.with(|m| m.borrow().get(&pid).cloned()).or_else(|| {
        let uid = roblox_watch::seen(pid)?.uid;
        saved.iter().find(|a| a.id == uid).map(|a| a.name.clone())
    })
}

/// Lưu những gì đang hiện trên lưới.
pub fn save_current(owner: HWND) {
    let saved = accounts::list();
    let (grid, windows) = with_state_ref(|st| {
        (st.pref, st.embedded.iter().map(|e| (e.slot, e.hwnd)).collect::<Vec<_>>())
    })
    .unwrap_or_default();
    let mut seats: Vec<(usize, u64)> = windows
        .into_iter()
        .filter_map(|(slot, raw)| {
            let name = account_of(raw, &saved)?;
            saved.iter().find(|a| a.name == name).map(|a| (slot, a.id))
        })
        .collect();
    seats.sort();
    if seats.is_empty() {
        set_status("Chưa có cửa sổ nào của tài khoản đã lưu để tạo bộ làm việc".into());
        return;
    }
    let Some(name) = prompt::ask(owner, "Lưu bộ làm việc", "Tên bộ làm việc", false) else {
        return;
    };
    let name = name.replace(['\t', '\r', '\n'], " ").trim().to_string();
    if name.is_empty() {
        return;
    }
    let mut all = load();
    if all.iter().any(|w| w.name == name) && !confirm(owner, &format!("Ghi đè bộ \"{name}\"?")) {
        return;
    }
    let place = ini_get("place_id").unwrap_or_default();
    let new = Workspace { name: name.clone(), grid, place, seats };
    let count = new.seats.len();
    match all.iter_mut().find(|w| w.name == name) {
        Some(old) => *old = new,
        None => all.push(new),
    }
    set_status(if store(&all) {
        format!("Đã lưu bộ \"{name}\" ({count} tài khoản)")
    } else {
        "Không lưu được bộ làm việc".into()
    });
}

pub fn remove(owner: HWND, name: &str) {
    if confirm(owner, &format!("Xóa bộ làm việc \"{name}\"? Tài khoản không bị xóa.")) {
        let mut all = load();
        all.retain(|w| w.name != name);
        store(&all);
        set_status(format!("Đã xóa bộ \"{name}\""));
    }
}

/// Đặt lại lưới và ID game, chuyển cửa sổ đang có về đúng ô, mở các tài khoản còn thiếu.
pub fn open(name: &str) {
    let Some(set) = load().into_iter().find(|w| w.name == name) else {
        return;
    };
    let saved = accounts::list();
    let seats: Vec<(usize, accounts::Account)> = set
        .seats
        .iter()
        .filter_map(|&(slot, id)| saved.iter().find(|a| a.id == id).map(|a| (slot, a.clone())))
        .collect();
    let running = open_accounts();
    // Trả chuột ảo trước khi đổi ô.
    let staged = VM_WIN.get();
    if staged != 0 {
        vm_place(staged, false);
    }
    vm_reset();
    panes::clear();
    // Sau vm_reset: lúc chuột ảo đang chạy, hub bỏ qua WM_COMMAND của ô ID game.
    if !set.place.is_empty() {
        system_window::set_game(&set.place);
    }
    with_state(|st| {
        st.pref = set.grid;
        // Muốn cửa sổ vào đúng ô thì Tự nhúng phải bật.
        st.auto_embed = true;
        DETACHED.with(|d| d.borrow_mut().clear());
        ini_set("tu_nhung", "1");
        for (slot, account) in &seats {
            let found = st
                .embedded
                .iter()
                .position(|e| account_of(e.hwnd, &saved).as_deref() == Some(account.name.as_str()));
            let Some(from) = found else {
                continue;
            };
            let old = st.embedded[from].slot;
            if old == *slot {
                continue;
            }
            ensure_slots(st, slot + 1);
            if let Some(to) = st.embedded.iter().position(|e| e.slot == *slot) {
                st.embedded[to].slot = old;
                move_child(st, &st.embedded[to]);
            }
            st.embedded[from].slot = *slot;
            move_child(st, &st.embedded[from]);
        }
        remember_order(st);
        save_settings(st);
        layout(st);
    });
    let mut missing = Vec::new();
    for (slot, account) in seats {
        if !running.contains(&account.name) && sidebar::can_launch(account.id) {
            want(&account.name, slot);
            missing.push(account);
        }
    }
    let count = missing.len();
    if count > 0 {
        start_accounts(missing);
    }
    set_status(format!("Bộ \"{name}\": mở thêm {count} tài khoản"));
}
