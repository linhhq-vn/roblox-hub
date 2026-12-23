// src/roblox_watch.rs — theo dõi tiến trình Roblox và nhật ký của Roblox để ghi: mở/đóng, vào/thoát game.
use super::log_event;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::time::Duration;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

/// Tài khoản (user id) -> game đang chơi, đọc từ log của Roblox.
static GAMES: std::sync::Mutex<std::collections::BTreeMap<u64, String>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

fn games() -> std::sync::MutexGuard<'static, std::collections::BTreeMap<u64, String>> {
    GAMES.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn game_of(user: u64) -> Option<String> {
    games().get(&user).cloned()
}

/// Tài khoản đã đóng Roblox: bỏ tên game cũ (bị tắt ngang thì log không có dòng thoát).
pub fn forget(user: u64) {
    games().remove(&user);
}

/// Người chơi của một cửa sổ (theo PID), đọc từ log.
#[derive(Clone, Default, PartialEq)]
pub struct Seen {
    pub uid: u64,
    pub name: String,
    pub game: Option<String>,
    pub avatar: Option<PathBuf>,
}

static SEEN: std::sync::Mutex<std::collections::BTreeMap<u32, Seen>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

pub fn seen(pid: u32) -> Option<Seen> {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).get(&pid).cloned()
}

pub fn seen_names() -> Vec<String> {
    let map = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    map.values().map(|s| s.name.clone()).filter(|n| !n.is_empty()).collect()
}

/// Giờ tạo tiến trình, cùng đơn vị (FILETIME) với giờ tạo file.
fn started(pid: u32) -> Option<u64> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let [mut c, mut e, mut k, mut u] = [FILETIME::default(); 4];
        let ok: bool = GetProcessTimes(p, &mut c, &mut e, &mut k, &mut u).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| (c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64)
    }
}

/// File log này của tiến trình nào. Không chắc thì None.
// shortcut: ghép theo giờ tạo; nếu hay trượt thì chuyển sang Restart Manager (hỏi ai đang giữ file).
fn owner(log: &PathBuf, pids: &HashSet<u32>) -> Option<u32> {
    use std::os::windows::fs::MetadataExt;
    const SEC: u64 = 10_000_000;
    let made = std::fs::metadata(log).ok()?.creation_time();
    let starts: Vec<(u32, u64)> = pids.iter().filter_map(|&p| Some((p, started(p)?))).collect();
    let (pid, at) = *starts
        .iter()
        .filter(|(_, at)| *at <= made + 2 * SEC && made <= *at + 30 * SEC)
        .max_by_key(|(_, at)| *at)?;
    let twin = starts.iter().any(|&(p, t)| p != pid && t.abs_diff(at) < 3 * SEC);
    (!twin).then_some(pid)
}

fn avatar_of(uid: &str) -> Option<PathBuf> {
    let file = std::env::temp_dir().join(format!("roblox-hub-{uid}.png"));
    if !file.exists() {
        let url = format!("https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={uid}&size=48x48&format=Png");
        let image = fetch(&url, "imageUrl")?;
        std::process::Command::new("curl.exe")
            .args(["-s", "--max-time", "5", "-o"])
            .arg(&file)
            .arg(image)
            .creation_flags(0x0800_0000)
            .status()
            .ok()?;
    }
    file.exists().then_some(file)
}

const EXE: &str = "RobloxPlayerBeta.exe";

/// PID của mọi RobloxPlayerBeta.exe đang chạy. None = không đọc được danh sách.
pub fn roblox_pids() -> Option<HashSet<u32>> {
    let mut pids = HashSet::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let len = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(EXE) {
                pids.insert(e.th32ProcessID);
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    Some(pids)
}

fn log_dir() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Roblox")
            .join("logs"),
    )
}

fn player_logs() -> Vec<(PathBuf, u64)> {
    let Some(dir) = log_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.contains("_Player_") && n.ends_with(".log")
        })
        // Mở file để lấy kích thước thật: số trong thư mục có thể chậm khi Roblox đang ghi.
        .filter_map(|e| {
            let len = std::fs::File::open(e.path()).ok()?.metadata().ok()?.len();
            Some((e.path(), len))
        })
        .collect()
}

#[derive(Default)]
struct Session {
    offset: u64,
    job: String,
    place: String,
    user: String,
    uid: u64,
    in_game: bool,
    pid: Option<u32>,
    /// Đang đọc lại log cũ: không ghi vào nhật ký.
    quiet: bool,
}

/// Chữ số ngay sau `key`.
fn number_after<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.split_once(key)?.1.trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// Dòng "! Joining game 'job' place 123 at ip" -> (job, place).
fn parse_joining(line: &str) -> Option<(&str, &str)> {
    let rest = line.split_once("! Joining game '")?.1;
    let (job, rest) = rest.split_once('\'')?;
    Some((job, number_after(rest, "place ")?))
}

fn is_leaving(line: &str) -> bool {
    line.contains("Time to disconnect replication data") || line.contains("leaveUGCGameInternal")
}

/// Giá trị chuỗi của khóa "name" đầu tiên trong JSON.
fn json_str(json: &str, key: &str) -> Option<String> {
    let mut chars = json.split_once(&format!("\"{key}\":\""))?.1.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            _ => out.push(c),
        }
    }
    None
}

/// Hỏi API công khai của Roblox bằng curl.exe có sẵn trong Windows 10/11.
fn fetch(url: &str, key: &str) -> Option<String> {
    let out = std::process::Command::new("curl.exe")
        .args(["-s", "--max-time", "5", url])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .ok()?;
    json_str(&String::from_utf8_lossy(&out.stdout), key)
}

/// Tên dự phòng theo universe ID (một mã chung cho mọi "biển" của game).
fn known_name(universe: &str) -> Option<&'static str> {
    match universe {
        "994732206" => Some("Blox Fruits"),
        _ => None,
    }
}

fn handle_line(s: &mut Session, line: &str, names: &mut HashMap<String, String>) {
    let mut name_of = |url: String| {
        if let Some(n) = names.get(&url) {
            return Some(n.clone());
        }
        let n = fetch(&url, "name")?;
        names.insert(url, n.clone());
        Some(n)
    };
    if let Some((job, place)) = parse_joining(line) {
        s.job = job.to_string();
        s.place = place.to_string();
    } else if line.contains("Report game_join_loadtime") {
        if let Some(id) = number_after(line, "userid:") {
            s.uid = id.parse().unwrap_or(0);
            s.user = name_of(format!("https://users.roblox.com/v1/users/{id}"))
                .map_or(format!("ID {id}"), |n| format!("@{n}"));
        }
        let game = number_after(line, "universeid:").map_or_else(
            || "(không lấy được tên)".into(),
            |id| {
                name_of(format!(
                    "https://games.roblox.com/v1/games?universeIds={id}"
                ))
                // Roblox ẩn tên một số game khi hỏi mà không đăng nhập.
                .filter(|n| n != "[TITLE UNAVAILABLE]")
                .or_else(|| known_name(id).map(String::from))
                .unwrap_or_else(|| format!("Game ID {id}"))
            },
        );
        s.in_game = true;
        games().insert(s.uid, game.clone());
        if let Some(pid) = s.pid {
            let seen = Seen {
                uid: s.uid,
                name: s.user.trim_start_matches('@').to_string(),
                game: Some(game.clone()),
                avatar: avatar_of(&s.uid.to_string()),
            };
            SEEN.lock().unwrap_or_else(|e| e.into_inner()).insert(pid, seen);
        }
        if s.quiet {
            return;
        }
        log_event(&format!(
            "{} đã vào game: {game} | place {} | Server: {}",
            s.user, s.place, s.job
        ));
    } else if s.in_game && is_leaving(line) {
        s.in_game = false;
        games().remove(&s.uid);
        if let Some(pid) = s.pid
            && let Some(v) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&pid)
        {
            v.game = None;
        }
        if s.quiet {
            return;
        }
        log_event(&format!("{} đã thoát game hoặc đổi phòng", s.user));
    }
}

/// Đọc các dòng mới (đã ghi trọn) của một file log.
fn read_new(path: &PathBuf, offset: &mut u64) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    f.seek(SeekFrom::Start(*offset)).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    let end = buf.iter().rposition(|b| *b == b'\n')? + 1;
    *offset += end as u64;
    Some(String::from_utf8_lossy(&buf[..end]).into_owned())
}

/// Chạy luồng nền, gọi một lần khi hub khởi động.
pub fn start() {
    std::thread::spawn(|| {
        // Log cũ: chỉ đọc lại (im lặng) nếu cửa sổ của nó còn chạy.
        let alive = roblox_pids().unwrap_or_default();
        let mut sessions: HashMap<PathBuf, Session> = player_logs()
            .into_iter()
            .map(|(p, len)| {
                let pid = owner(&p, &alive);
                let offset = if pid.is_some() { 0 } else { len };
                let s = Session { offset, pid, quiet: pid.is_some(), ..Default::default() };
                (p, s)
            })
            .collect();
        let mut names = HashMap::new();
        let mut running = HashSet::new();
        loop {
            if let Some(now) = roblox_pids() {
                for pid in running.difference(&now) {
                    log_event(&format!("{EXE} đã đóng (PID {pid})"));
                }
                for pid in now.difference(&running) {
                    log_event(&format!("Đã thấy {EXE} đang chạy (PID {pid})"));
                }
                SEEN.lock().unwrap_or_else(|e| e.into_inner()).retain(|p, _| now.contains(p));
                running = now;
            }
            for (path, len) in player_logs() {
                let s = sessions.entry(path.clone()).or_default();
                if len <= s.offset {
                    continue;
                }
                if s.pid.is_none() {
                    s.pid = owner(&path, &running);
                }
                if let Some(text) = read_new(&path, &mut s.offset) {
                    for line in text.lines() {
                        handle_line(s, line, &mut names);
                    }
                    s.quiet = false;
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}
