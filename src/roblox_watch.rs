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
fn json_name(json: &str) -> Option<String> {
    let mut chars = json.split_once("\"name\":\"")?.1.chars();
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
fn fetch_name(url: &str) -> Option<String> {
    let out = std::process::Command::new("curl.exe")
        .args(["-s", "--max-time", "5", url])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .ok()?;
    json_name(&String::from_utf8_lossy(&out.stdout))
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
        let n = fetch_name(&url)?;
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
        log_event(&format!(
            "{} đã vào game: {game} | place {} | Server: {}",
            s.user, s.place, s.job
        ));
    } else if s.in_game && is_leaving(line) {
        s.in_game = false;
        games().remove(&s.uid);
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
        // Bỏ qua nội dung đã có trước khi hub mở.
        let mut sessions: HashMap<PathBuf, Session> = player_logs()
            .into_iter()
            .map(|(p, len)| {
                (
                    p,
                    Session {
                        offset: len,
                        ..Default::default()
                    },
                )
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
                running = now;
            }
            for (path, len) in player_logs() {
                let s = sessions.entry(path.clone()).or_default();
                if len <= s.offset {
                    continue;
                }
                if let Some(text) = read_new(&path, &mut s.offset) {
                    for line in text.lines() {
                        handle_line(s, line, &mut names);
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}
