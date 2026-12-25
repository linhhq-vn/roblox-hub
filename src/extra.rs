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

/// (tên, đang chơi gì) của các tài khoản đang ở trong game.
fn playing_now() -> Vec<(String, roblox_watch::Playing)> {
    let open = open_accounts();
    let mut list: Vec<(String, roblox_watch::Playing)> = accounts::list()
        .into_iter()
        .filter(|a| open.contains(&a.name))
        .filter_map(|a| Some((a.name, roblox_watch::playing(a.id)?)))
        .collect();
    list.extend(
        outside_pids()
            .into_iter()
            .filter_map(roblox_watch::seen)
            .filter_map(|s| Some((s.name, roblox_watch::playing(s.uid)?))),
    );
    list
}

fn record() {
    let now = unix_now();
    let current = playing_now();
    let servers = current
        .iter()
        .filter(|(_, p)| !p.job.is_empty())
        .map(|(name, p)| games::Visit {
            place: p.place.clone(),
            job: p.job.clone(),
            seen: now,
            game: p.game.clone(),
            users: vec![name.clone()],
        })
        .collect();
    if !games::remember(servers) {
        log_event("Lỗi: không lưu được lịch sử server");
    }
    let playing: Vec<(String, u64)> = current
        .into_iter()
        .filter_map(|(name, p)| Some((name, p.since?)))
        .collect();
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
        msgbox::show(main, PCWSTR(text.as_ptr()), w!("Thời gian chơi"), wm::MB_OK);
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

/// Server đầu tiên trong trang còn ít nhất `need` chỗ: (jobId, số chỗ trống).
fn roomy_server(body: &str, need: u64) -> Option<(String, u64)> {
    body.split("\"id\":\"").skip(1).find_map(|one| {
        let number = |key| accounts::json_value(one, key)?.trim().parse::<u64>().ok();
        let free = number("maxPlayers")?.saturating_sub(number("playing")?);
        (free >= need).then(|| Some((one.split('"').next()?.to_string(), free)))?
    })
}

#[test]
fn picks_server_with_room() {
    let body = r#"{"data":[{"id":"a","maxPlayers":12,"playing":11},{"id":"b","maxPlayers":12,"playing":8}]}"#;
    assert_eq!(roomy_server(body, 1), Some(("a".into(), 1)));
    assert_eq!(roomy_server(body, 3), Some(("b".into(), 4)));
    assert_eq!(roomy_server(body, 5), None);
}

/// Server đã tìm được: (jobId, số chỗ trống), hoặc lý do không có.
static ROOMY: Mutex<Option<Result<(String, u64), &'static str>>> = Mutex::new(None);

/// Dò danh sách server công khai (đông trước, bỏ server đầy), tối đa 5 trang.
fn find_roomy(place: &str, need: u64) -> Result<(String, u64), &'static str> {
    let mut cursor = String::new();
    for _ in 0..5 {
        let path = format!("/v1/games/{place}/servers/Public?sortOrder=Desc&excludeFullGames=true&limit=100{cursor}");
        let body = accounts::get_text("games.roblox.com", &path)
            .ok_or("Không lấy được danh sách server, thử lại sau ít phút")?;
        if let Some(found) = roomy_server(&body, need) {
            return Ok(found);
        }
        let Some(next) = body
            .split_once("\"nextPageCursor\":\"")
            .and_then(|(_, rest)| rest.split('"').next())
        else {
            break;
        };
        cursor = format!("&cursor={next}");
    }
    Err("Không thấy server nào đủ chỗ cho cả nhóm")
}

/// Tìm ở luồng nền. `tick` đọc kết quả rồi mở.
pub fn join_roomy(list: Vec<accounts::Account>, place: String) {
    if WAITING.with(|w| w.borrow().is_some()) {
        set_status("Đang xem server, chờ một chút".into());
        return;
    }
    let need = list.len() as u64;
    WAITING.with(|w| *w.borrow_mut() = Some((list, place.clone())));
    set_status(format!("Đang tìm server còn {need} chỗ…"));
    std::thread::spawn(move || {
        let found = find_roomy(&place, need);
        *ROOMY.lock().unwrap_or_else(|e| e.into_inner()) = Some(found);
    });
}

fn tick_roomy() {
    let Some(found) = ROOMY.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    let Some((list, place)) = WAITING.with(|w| w.borrow_mut().take()) else {
        return;
    };
    match found {
        Ok((job, free)) => {
            log_event(&format!("Tìm được server còn {free} chỗ cho {} tài khoản: {job}", list.len()));
            start_accounts_at(list, Some(format!("{place}@{job}")));
        }
        Err(why) => {
            log_event(why);
            set_status(why.into());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lookup {
    /// (đang chơi, tối đa).
    Found(u64, u64),
    /// Đã dò hết danh sách mà không thấy.
    Missing,
    /// Lỗi mạng, Roblox chặn vì hỏi nhiều, hoặc game quá nhiều server.
    Unknown,
}

/// Hỏi danh sách server công khai (đông trước), tối đa `pages` trang, mỗi trang 100.
pub fn look_up(place: &str, job: &str, pages: usize) -> Lookup {
    let mut cursor = String::new();
    for _ in 0..pages {
        let path = format!("/v1/games/{place}/servers/Public?sortOrder=Desc&limit=100{cursor}");
        let Some(body) = accounts::get_text("games.roblox.com", &path) else {
            break;
        };
        if let Some((playing, max)) = find_server(&body, job) {
            return Lookup::Found(playing, max);
        }
        if body.contains("\"nextPageCursor\":null") {
            return Lookup::Missing;
        }
        let Some(next) = body
            .split_once("\"nextPageCursor\":\"")
            .and_then(|(_, rest)| rest.split('"').next())
        else {
            break;
        };
        cursor = format!("&cursor={next}");
    }
    Lookup::Unknown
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
        let found = match look_up(&place, &job, 5) {
            Lookup::Found(playing, max) => Some((playing, max)),
            _ => None,
        };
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
                msgbox::show(main, PCWSTR(text.as_ptr()), w!("Roblox Hub"), wm::MB_YESNO | wm::MB_ICONQUESTION)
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
    tick_roomy();
    lag::tick();
    stats::tick();
}
