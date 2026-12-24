//! Hẹn giờ đóng Roblox, thống kê thời gian chơi và xem chỗ trống của server.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::UI::WindowsAndMessaging as wm;

use super::*;

// ───────────────────────────── Hẹn giờ đóng ─────────────────────────────
thread_local! {
    static CLOSE_AT: Cell<Option<Instant>> = const { Cell::new(None) };
    static WARNED: Cell<bool> = const { Cell::new(false) };
    static TITLE: RefCell<String> = const { RefCell::new(String::new()) };
}

pub fn timer_on() -> bool {
    CLOSE_AT.get().is_some()
}

/// 0 = tắt hẹn giờ.
pub fn set_timer(hours: u64) {
    CLOSE_AT.set((hours > 0).then(|| Instant::now() + Duration::from_secs(hours * 3600)));
    WARNED.set(false);
    set_status(match hours {
        0 => "Đã tắt hẹn giờ đóng Roblox".into(),
        h => format!("Sẽ đóng hết Roblox sau {h} giờ"),
    });
}

fn countdown(secs: u64) -> String {
    match (secs / 3600, secs / 60 % 60, secs % 60) {
        (0, m, s) => format!("{m}:{s:02}"),
        (h, m, s) => format!("{h}:{m:02}:{s:02}"),
    }
}

/// Đếm ngược hiện trên tiêu đề cửa sổ để lúc nào cũng thấy.
fn tick_timer(main: HWND) {
    let left = CLOSE_AT.get().map(|at| at.saturating_duration_since(Instant::now()));
    let mut title = format!("Roblox Hub v{}", env!("CARGO_PKG_VERSION"));
    if let Some(left) = left {
        title += &format!(" · Đóng Roblox sau {}", countdown(left.as_secs()));
    }
    // Chỉ ghi khi đổi, tránh vẽ lại thanh tiêu đề mỗi giây.
    if TITLE.with(|t| *t.borrow() != title) {
        let wide = wide_z(&title);
        unsafe {
            let _ = wm::SetWindowTextW(main, PCWSTR(wide.as_ptr()));
        }
        TITLE.with(|t| *t.borrow_mut() = title);
    }
    let Some(left) = left else { return };
    if left.as_secs() == 0 {
        CLOSE_AT.set(None);
        log_event("Hết giờ hẹn: đóng hết Roblox");
        kill_all_roblox();
    } else if left.as_secs() <= 60 && !WARNED.replace(true) {
        let text = "Còn 1 phút nữa sẽ đóng hết Roblox";
        set_status(text.into());
        tray::notify(main, text);
    }
}

// ───────────────────────────── Thời gian chơi ─────────────────────────────
thread_local! {
    static SAMPLED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// (tên, lúc vào server) -> lúc thấy lần cuối; đều là giây Unix.
/// Tính từ lúc vào server nên khớp với số phút trên thẻ, kể cả khi mở hub sau.
type Sessions = BTreeMap<(String, u64), u64>;

fn sessions_file() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("RobloxHub");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("sessions.tsv"))
}

fn load_sessions() -> Sessions {
    sessions_file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let name = p.next()?.to_string();
            Some(((name, p.next()?.parse().ok()?), p.next()?.parse().ok()?))
        })
        .collect()
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Giờ địa phương lệch UTC bao nhiêu giây, làm tròn tới 15 phút.
fn utc_offset() -> i64 {
    let n = shot::file_name();
    let part = |a: usize, b: usize| n.get(a..b).unwrap_or("00");
    let local = format!("{}T{}:{}:{}", part(0, 10), part(11, 13), part(14, 16), part(17, 19));
    let Some(local) = roblox_watch::log_time(&local) else {
        return 0;
    };
    (local as i64 - unix_now() as i64 + 450).div_euclid(900) * 900
}

/// (hôm nay, 7 ngày gần nhất) của một lượt chơi. Lượt qua nửa đêm được chia theo ngày.
fn split(start: u64, end: u64, now: u64, offset: i64) -> (u64, u64) {
    let local = |t: u64| t.saturating_add_signed(offset);
    let today = local(now) / 86_400 * 86_400;
    let part = |from: u64| local(end).saturating_sub(local(start).max(from));
    (part(today), part(today.saturating_sub(6 * 86_400)))
}

#[test]
fn splits_by_day() {
    let day = 86_400;
    // 23:00 hôm trước tới 01:00 hôm nay, giờ địa phương +7.
    let midnight = 100 * day - 7 * 3600;
    assert_eq!(split(midnight - 3600, midnight + 3600, midnight + 7200, 7 * 3600), (3600, 7200));
    assert_eq!(split(midnight - 10 * day, midnight - 9 * day, midnight, 7 * 3600), (0, 0));
}

/// (tên, lúc vào server) của các tài khoản đang ở trong game.
fn in_game() -> Vec<(String, u64)> {
    let open = open_accounts();
    let since = |uid| roblox_watch::playing(uid).and_then(|p| p.since);
    let mut list: Vec<(String, u64)> = accounts::list()
        .into_iter()
        .filter(|a| open.contains(&a.name))
        .filter_map(|a| Some((a.name, since(a.id)?)))
        .collect();
    list.extend(
        outside_pids()
            .into_iter()
            .filter_map(roblox_watch::seen)
            .filter_map(|s| Some((s.name, since(s.uid)?))),
    );
    list
}

fn record() {
    let now = unix_now();
    let playing = in_game();
    if playing.is_empty() {
        return;
    }
    let mut all = load_sessions();
    for key in playing {
        all.insert(key, now);
    }
    let text: String = all
        .iter()
        .filter(|(_, end)| **end + 30 * 86_400 > now)
        .map(|((name, start), end)| format!("{name}\t{start}\t{end}\n"))
        .collect();
    if let Some(p) = sessions_file() {
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, text).and_then(|_| std::fs::rename(tmp, p)).is_err() {
            log_event("Lỗi: không lưu được thời gian chơi");
        }
    }
}

/// 15 giây ghi một lần.
fn tick_stats() {
    if SAMPLED.get().is_none_or(|t| t.elapsed() >= Duration::from_secs(15)) {
        SAMPLED.set(Some(Instant::now()));
        record();
    }
}

pub fn show_stats(main: HWND) {
    record();
    let (now, offset) = (unix_now(), utc_offset());
    // Tên -> (hôm nay, 7 ngày gần nhất).
    let mut sum: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for ((name, start), end) in load_sessions() {
        let (today, week) = split(start, end, now, offset);
        if week > 0 {
            let entry = sum.entry(name).or_default();
            entry.0 += today;
            entry.1 += week;
        }
    }
    let time = roblox_watch::duration_text;
    let mut text: String = sum
        .iter()
        .map(|(name, (today, week))| {
            format!("{}\n    Hôm nay: {}\n    7 ngày: {}\n\n", single::mask(name), time(*today), time(*week))
        })
        .collect();
    if text.is_empty() {
        text = "Chưa có số liệu.\n\n".into();
    }
    text += "Tính các lượt chơi hub đã thấy, từ lúc vào server.";
    let text = wide_z(&text);
    unsafe {
        wm::MessageBoxW(main, PCWSTR(text.as_ptr()), w!("Thời gian chơi"), wm::MB_OK);
    }
}

// ───────────────────────────── Chỗ trống của server ─────────────────────────────
/// (đang chơi, tối đa) của server cần xem. None = không tìm được.
static SLOTS: Mutex<Option<Option<(u64, u64)>>> = Mutex::new(None);

thread_local! {
    static WAITING: RefCell<Option<(Vec<accounts::Account>, String)>> = const { RefCell::new(None) };
}

/// Số người (đang chơi, tối đa) của server `job` trong một trang danh sách server.
fn find_server(body: &str, job: &str) -> Option<(u64, u64)> {
    let rest = body.split_once(&format!("\"id\":\"{job}\""))?.1;
    let one = rest.split("\"id\":\"").next()?;
    let number = |key| accounts::json_value(one, key)?.trim().parse().ok();
    Some((number("playing")?, number("maxPlayers")?))
}

#[test]
fn reads_server_list() {
    let body = r#"{"data":[{"id":"a","maxPlayers":12,"playerTokens":[],"playing":11},{"id":"b","maxPlayers":8,"playing":2}]}"#;
    assert_eq!(find_server(body, "a"), Some((11, 12)));
    assert_eq!(find_server(body, "b"), Some((2, 8)));
    assert_eq!(find_server(body, "c"), None);
}

/// Hỏi danh sách server công khai (đông trước), tối đa 5 trang.
fn look_up(place: &str, job: &str) -> Option<(u64, u64)> {
    let mut cursor = String::new();
    for _ in 0..5 {
        let path = format!("/v1/games/{place}/servers/Public?sortOrder=Desc&limit=100{cursor}");
        let body = accounts::get_text("games.roblox.com", &path)?;
        if let Some(found) = find_server(&body, job) {
            return Some(found);
        }
        let next = body.split_once("\"nextPageCursor\":\"")?.1.split('"').next()?;
        cursor = format!("&cursor={next}");
    }
    None
}

/// Xem chỗ trống ở luồng nền rồi mới mở. `tick` đọc kết quả.
pub fn join(list: Vec<accounts::Account>, place: String, job: String) {
    if WAITING.with(|w| w.borrow().is_some()) {
        set_status("Đang xem server, chờ một chút".into());
        return;
    }
    WAITING.with(|w| *w.borrow_mut() = Some((list, format!("{place}@{job}"))));
    set_status("Đang xem server còn mấy chỗ…".into());
    std::thread::spawn(move || {
        let found = look_up(&place, &job);
        *SLOTS.lock().unwrap_or_else(|e| e.into_inner()) = Some(found);
    });
}

fn tick_join(main: HWND) {
    let Some(found) = SLOTS.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    // Lấy ra trước khi hiện hộp hỏi, vì bộ hẹn giờ vẫn chạy trong lúc hộp mở.
    let Some((list, target)) = WAITING.with(|w| w.borrow_mut().take()) else {
        return;
    };
    if let Some((playing, max)) = found {
        let free = max.saturating_sub(playing);
        if free < list.len() as u64 {
            let text = wide_z(&format!(
                "Server còn {free} chỗ, cần {} chỗ. Vẫn mở?",
                list.len()
            ));
            let answer = unsafe {
                wm::MessageBoxW(main, PCWSTR(text.as_ptr()), w!("Roblox Hub"), wm::MB_YESNO | wm::MB_ICONQUESTION)
            };
            if answer != wm::IDYES {
                return;
            }
        }
    } else {
        log_event("Không xem được số chỗ của server, mở luôn");
    }
    start_accounts_at(list, Some(target));
}

/// Gọi mỗi giây.
pub fn tick(main: HWND) {
    tick_timer(main);
    tick_stats();
    tick_join(main);
}
