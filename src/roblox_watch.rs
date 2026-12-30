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

#[derive(Clone, Default, PartialEq)]
pub struct Playing {
    pub game: String,
    pub place: String,
    /// Mã server (jobId).
    pub job: String,
    /// Lúc vào server, giây Unix, lấy từ dòng log.
    pub since: Option<u64>,
}

/// Tài khoản (user id) -> game đang chơi, đọc từ log của Roblox.
static GAMES: std::sync::Mutex<std::collections::BTreeMap<u64, Playing>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

fn games() -> std::sync::MutexGuard<'static, std::collections::BTreeMap<u64, Playing>> {
    GAMES.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn game_of(user: u64) -> Option<String> {
    playing(user).map(|p| p.game)
}

pub fn playing(user: u64) -> Option<Playing> {
    let direct = games().get(&user).cloned();
    // Cùng acc từng mở ở cửa sổ khác: cửa sổ đó đóng làm mất mục chung, lấy theo cửa sổ còn chạy.
    direct.or_else(|| {
        let map = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        map.values()
            .filter(|s| s.uid == user)
            .filter_map(|s| s.play.clone())
            .max_by_key(|p| p.since)
    })
}

/// Đã ở trong server bao lâu, dạng để hiện trên thẻ.
pub fn time_in_game(user: u64) -> Option<String> {
    let since = playing(user)?.since?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(duration_text(now.saturating_sub(since)))
}

pub fn duration_text(secs: u64) -> String {
    match (secs / 3600, secs / 60 % 60) {
        (0, m) => format!("{m} phút"),
        (h, m) => format!("{h} giờ {m:02} phút"),
    }
}

/// Đầu dòng log Roblox là giờ UTC "2026-12-24T03:10:43.123Z" -> giây Unix.
pub fn log_time(line: &str) -> Option<u64> {
    let part = |from: usize, to: usize| line.get(from..to)?.parse::<u64>().ok();
    if line.get(10..11)? != "T" {
        return None;
    }
    let (y, m, d) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    if y < 1970 || !(1..=12).contains(&m) || d == 0 {
        return None;
    }
    // Đếm ngày theo lịch bắt đầu từ tháng 3 để ngày nhuận nằm cuối năm.
    let y = y - u64::from(m <= 2);
    let day_of_year = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = y * 365 + y / 4 - y / 100 + y / 400 + day_of_year - 719_468;
    Some(days * 86_400 + part(11, 13)? * 3600 + part(14, 16)? * 60 + part(17, 19)?)
}

#[test]
fn time_from_log() {
    assert_eq!(log_time("1970-01-01T00:00:00.000Z,x"), Some(0));
    assert_eq!(log_time("2024-02-29T00:00:00.000Z"), Some(1_709_164_800));
    assert_eq!(log_time("2026-12-24T03:10:43.123Z"), Some(1_798_081_843));
    assert_eq!(log_time("không có giờ"), None);
    assert_eq!(duration_text(59), "0 phút");
    assert_eq!(duration_text(3900), "1 giờ 05 phút");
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
    /// Server cửa sổ này đang ở.
    pub play: Option<Playing>,
}

static SEEN: std::sync::Mutex<std::collections::BTreeMap<u32, Seen>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

pub fn seen(pid: u32) -> Option<Seen> {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).get(&pid).cloned()
}

/// User id của người chơi ở cửa sổ này: theo log, chưa vào game thì theo tài khoản app đang lưu.
pub fn uid_of_window(pid: u32) -> Option<u64> {
    seen(pid)
        .map(|s| s.uid)
        .filter(|&u| u != 0)
        .or_else(|| native().get(&pid).and_then(|(l, _)| l.uid.parse().ok()))
}

pub fn seen_names() -> Vec<String> {
    let map = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let mut names: Vec<String> = map.values().map(|s| s.name.clone()).filter(|n| !n.is_empty()).collect();
    names.extend(native().values().map(|(l, _)| l.name.clone()));
    names
}

/// Tài khoản app Roblox đang lưu trên máy.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Login {
    pub uid: String,
    pub name: String,
}

/// Cửa sổ do hub mở: PID -> tên. Đã biết chủ nên không đoán.
static HUB: std::sync::Mutex<std::collections::BTreeMap<u32, String>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

pub fn opened_by_hub(pid: u32, name: &str) {
    HUB.lock().unwrap_or_else(|e| e.into_inner()).insert(pid, name.to_string());
}

/// Đoán chủ của cửa sổ mở bằng Roblox theo file đăng nhập (chung cho mọi cửa sổ).
#[derive(Default)]
struct Guess {
    started: bool,
    last: Option<Login>,
    known: HashSet<u32>,
    names: std::collections::BTreeMap<u32, Login>,
    /// Số lần liên tiếp đọc file đăng nhập không ra gì.
    misses: u8,
    /// Cửa sổ Roblox người dùng vừa thao tác (foreground gần nhất).
    active: Option<u32>,
}

impl Guess {
    fn update(&mut self, running: &HashSet<u32>, hub: &std::collections::BTreeMap<u32, String>, now: Option<Login>) {
        let outside: Vec<u32> = running.iter().copied().filter(|p| !hub.contains_key(p)).collect();
        self.names.retain(|p, _| outside.contains(p));
        // Cửa sổ ngoài hub người dùng vừa thao tác: nơi vừa đăng xuất / đổi tài khoản.
        let active = self.active.filter(|p| outside.contains(p));
        if now.is_none() {
            // Biết cửa sổ nào thì chỉ bỏ tên cửa sổ đó, giữ tên các cửa sổ khác.
            match active {
                Some(pid) => {
                    self.names.remove(&pid);
                }
                // Đang dùng một cửa sổ do hub mở thì không đụng tới cửa sổ ngoài.
                None if self.active.is_some_and(|p| hub.contains_key(&p)) => {}
                None => self.names.clear(),
            }
        }
        // Tên trùng acc hub đang mở: nhiều khả năng file do lần mở đó ghi.
        let from_hub = now.as_ref().is_some_and(|l| {
            hub.iter().any(|(p, n)| running.contains(p) && n.eq_ignore_ascii_case(&l.name))
        });
        // PID mới là cửa sổ Roblox vừa được mở trong vòng quan sát này.
        // Có thể đã có nhiều cửa sổ ngoài hub; chỉ cần đúng một PID mới là đủ
        // để gắn tài khoản cuối cùng vừa đăng nhập mà không đoán nhầm cửa sổ cũ.
        let fresh: Vec<u32> = outside.iter().copied().filter(|p| !self.known.contains(p)).collect();
        // Chỉ tính là đổi tài khoản khi tên hoặc UserId đổi.
        let changed = self.started
            && now.as_ref().map(|l| (&l.uid, &l.name))
                != self.last.as_ref().map(|l| (&l.uid, &l.name));
        // Một PID mới ngoài HUB vẫn là cửa sổ mới, kể cả tài khoản hiện tại
        // trùng với một tài khoản khác đang mở trong hub. PID do hub mở đã được
        // ghi vào HUB ngay lúc spawn nên không cần chặn theo tên toàn cục.
        if !from_hub || fresh.len() == 1 || (self.started && !fresh.is_empty()) {
            if let Some(login) = now.as_ref() {
                let target = match fresh.as_slice() {
                    // PID mới xuất hiện là cửa sổ vừa được mở. Dùng phiên đăng nhập
                    // hiện tại kể cả khi appStorage.json không đổi (cùng tài khoản).
                    [pid] => Some(*pid),
                    // Chỉ gán lại PID cũ khi có thay đổi tài khoản rõ ràng và
                    // chỉ còn đúng một cửa sổ ngoài hub.
                    [] if changed && outside.len() == 1 => outside.first().copied(),
                    // Nhiều cửa sổ ngoài: tài khoản đổi ở cửa sổ vừa thao tác.
                    [] if changed => active,
                    // Khi hub khởi động, có thể nhận một cửa sổ đã mở sẵn.
                    [] if !self.started && outside.len() == 1 => outside.first().copied(),
                    _ => None,
                };
                if let Some(pid) = target {
                    self.names.insert(pid, login.clone());
                }
                // Mở nhiều Roblox cùng lúc: một lượt quét thấy vài PID mới, tất cả đều
                // đăng nhập bằng phiên đang lưu. Lúc hub vừa bật thì không đoán.
                if self.started && fresh.len() > 1 {
                    for &pid in &fresh {
                        self.names.insert(pid, login.clone());
                    }
                }
            }
        }
        self.known = running.clone();
        self.started = true;
        self.last = now;
    }
}

#[test]
fn guesses_window_owner() {
    let login = |n: &str| Some(Login { uid: "1".into(), name: n.into() });
    let pids = |p: &[u32]| p.iter().copied().collect::<HashSet<u32>>();
    let none = std::collections::BTreeMap::new();
    let hub = std::collections::BTreeMap::from([(1, "a".to_string())]);
    // Hub mở acc a, mở thêm Roblox đang lưu b, rồi đổi qua lại.
    let mut g = Guess::default();
    g.update(&pids(&[1]), &hub, login("a"));
    g.update(&pids(&[1, 2]), &hub, login("b"));
    assert_eq!(g.names[&2].name, "b");
    g.update(&pids(&[1, 2]), &hub, None);
    assert!(g.names.is_empty());
    g.update(&pids(&[1, 2]), &hub, login("c"));
    assert_eq!(g.names[&2].name, "c");
    // Hai cửa sổ ngoài mở sẵn: không đoán.
    let mut g = Guess::default();
    g.update(&pids(&[2, 3]), &none, login("b"));
    assert!(g.names.is_empty());
    // Đóng bớt một cửa sổ không làm cửa sổ còn lại nhận tên trong file.
    g.update(&pids(&[2]), &none, login("b"));
    assert!(g.names.is_empty());

    // Có hai cửa sổ ngoài đã chạy; PID thứ ba xuất hiện cùng lần đổi tài khoản.
    // Chỉ gắn tài khoản mới vào PID mới, không gán lại hai cửa sổ cũ.
    let mut g = Guess::default();
    g.update(&pids(&[2, 3]), &none, login("b"));
    g.update(&pids(&[2, 3, 4]), &none, login("c"));
    assert_eq!(g.names.get(&4).map(|l| l.name.as_str()), Some("c"));
    assert!(!g.names.contains_key(&2) && !g.names.contains_key(&3));

    // Giữ nguyên tên đã nhận diện khi mở thêm cửa sổ thứ ba.
    let mut g = Guess::default();
    g.update(&pids(&[2]), &none, login("b"));
    g.update(&pids(&[2, 3]), &none, login("c"));
    assert_eq!(g.names.get(&2).map(|l| l.name.as_str()), Some("b"));
    assert_eq!(g.names.get(&3).map(|l| l.name.as_str()), Some("c"));

    // Mở cửa sổ mới bằng cùng tài khoản: appStorage.json không đổi,
    // nhưng PID mới vẫn phải nhận đúng tên hiện tại.
    let mut g = Guess::default();
    g.update(&pids(&[2]), &none, login("b"));
    g.update(&pids(&[2, 3]), &none, login("b"));
    assert_eq!(g.names.get(&2).map(|l| l.name.as_str()), Some("b"));
    assert_eq!(g.names.get(&3).map(|l| l.name.as_str()), Some("b"));

    // Ba cửa sổ ngoài hub: đăng xuất rồi đăng nhập acc khác ở cửa sổ 3.
    let mut g = Guess::default();
    g.update(&pids(&[2]), &none, login("a"));
    g.update(&pids(&[2, 3]), &none, login("b"));
    g.update(&pids(&[2, 3, 4]), &none, login("c"));
    g.active = Some(3);
    g.update(&pids(&[2, 3, 4]), &none, None);
    assert!(!g.names.contains_key(&3) && g.names.contains_key(&2) && g.names.contains_key(&4));
    g.update(&pids(&[2, 3, 4]), &none, login("d"));
    assert_eq!(g.names.get(&3).map(|l| l.name.as_str()), Some("d"));
    assert_eq!(g.names.get(&2).map(|l| l.name.as_str()), Some("a"));
    assert_eq!(g.names.get(&4).map(|l| l.name.as_str()), Some("c"));

    // Mở một loạt cửa sổ: nhiều PID mới trong cùng một lượt quét vẫn có tên.
    let mut g = Guess::default();
    g.update(&pids(&[2]), &hub, login("a"));
    g.update(&pids(&[2, 3, 4]), &hub, login("a"));
    assert!([3, 4].iter().all(|p| g.names.get(p).is_some_and(|l| l.name == "a")));

    // Tài khoản hiện tại trùng với một acc đang mở trong hub,
    // nhưng PID ngoài hub mới vẫn cần nhận tên phiên hiện tại.
    let mut g = Guess::default();
    let same_hub = std::collections::BTreeMap::from([(1, "b".to_string())]);
    g.update(&pids(&[1]), &same_hub, login("b"));
    g.update(&pids(&[1, 3]), &same_hub, login("b"));
    assert_eq!(g.names.get(&3).map(|l| l.name.as_str()), Some("b"));
}

/// Tên và ảnh đã đoán cho cửa sổ chưa vào game. Chỉ để hiện, không tính là acc đang mở.
static NATIVE: std::sync::Mutex<std::collections::BTreeMap<u32, (Login, Option<PathBuf>)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

fn native() -> std::sync::MutexGuard<'static, std::collections::BTreeMap<u32, (Login, Option<PathBuf>)>> {
    NATIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Tên người chơi của cửa sổ: theo log, chưa có thì theo tài khoản app đang lưu.
pub fn name_of_window(pid: u32) -> Option<String> {
    seen(pid)
        .map(|s| s.name)
        .filter(|n| !n.is_empty())
        .or_else(|| native().get(&pid).map(|(l, _)| l.name.clone()))
}

pub fn avatar_of_window(pid: u32) -> Option<PathBuf> {
    match seen(pid) {
        Some(s) => s.avatar,
        None => native().get(&pid).and_then(|(_, avatar)| avatar.clone()),
    }
}

fn stored_login() -> Option<Login> {
    let dir = std::env::var_os("LOCALAPPDATA")?;
    let file = PathBuf::from(dir).join("Roblox").join("LocalStorage").join("appStorage.json");
    let text = std::fs::read_to_string(file).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;

    // appStorage có thể đổi cấu trúc giữa các bản Roblox; tìm key đệ quy.
    fn find<'a>(value: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
        match value {
            serde_json::Value::Object(map) => {
                map.get(key).or_else(|| map.values().find_map(|v| find(v, key)))
            }
            serde_json::Value::Array(items) => items.iter().find_map(|v| find(v, key)),
            _ => None,
        }
    }
    fn text_value(value: &serde_json::Value) -> Option<String> {
        match value {
            serde_json::Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        }
    }

    let name = text_value(find(&json, "Username")?)?;
    let uid = find(&json, "UserId").and_then(text_value).unwrap_or_default();
    Some(Login { uid, name })
}

/// PID của cửa sổ đang ở foreground, nếu là Roblox.
fn foreground_roblox(running: &HashSet<u32>) -> Option<u32> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    running.contains(&pid).then_some(pid)
}

fn name_windows(guess: &mut Guess, running: &HashSet<u32>) {
    // Chuyển sang app khác thì vẫn nhớ cửa sổ Roblox dùng gần nhất.
    guess.active = foreground_roblox(running).or(guess.active).filter(|p| running.contains(p));
    let hub = HUB.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // Roblox đang mở thêm cửa sổ thì ghi đè file này, đọc hụt vài lần không phải là đăng xuất.
    let now = match stored_login() {
        Some(mut login) => {
            guess.misses = 0;
            if let Some(last) = guess.last.as_ref().filter(|l| l.name == login.name && login.uid.is_empty()) {
                login.uid = last.uid.clone();
            }
            Some(login)
        }
        None if guess.misses < 5 => {
            guess.misses += 1;
            guess.last.clone()
        }
        None => None,
    };
    let before = guess.names.clone();
    guess.update(running, &hub, now);
    // Đổi tài khoản hoặc đăng xuất: tên đọc từ log game trước đó của cửa sổ này đã cũ.
    {
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        for (pid, login) in &before {
            if guess.names.get(pid).is_none_or(|l| l.name != login.name)
                && seen.get(pid).is_some_and(|s| s.play.is_none())
            {
                seen.remove(pid);
            }
        }
    }
    let old = native().clone();
    // Tải ảnh ngoài khóa để luồng vẽ không phải đợi mạng.
    let fresh: std::collections::BTreeMap<_, _> = guess
        .names
        .iter()
        .map(|(pid, login)| {
            let avatar = match old.get(pid) {
                Some((l, avatar)) if l == login => avatar.clone(),
                _ if login.uid.is_empty() => None,
                _ => avatar_of(&login.uid),
            };
            (*pid, (login.clone(), avatar))
        })
        .collect();
    *native() = fresh;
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

/// Còn tiến trình đang ghi file này không: mở mà không cho ai khác ghi thì sẽ bị từ chối.
fn being_written(log: &PathBuf) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    const SHARING_VIOLATION: i32 = 32;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .open(log)
        .is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION))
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
pub(crate) fn known_name(universe: &str) -> Option<&'static str> {
    match universe {
        "994732206" => Some("Blox Fruits"),
        _ => None,
    }
}

/// Dòng thoát của server cũ có thể được ghi sau khi đã vào server mới (game chuyển khu).
/// `job` và `at` là server và giờ của dòng thoát.
fn stale_leave(now_job: &str, since: Option<u64>, job: &str, at: Option<u64>) -> bool {
    now_job != job || since.zip(at).is_some_and(|(since, at)| at < since + 10)
}

#[test]
fn late_leave_is_ignored() {
    assert!(stale_leave("moi", Some(100), "moi", Some(100)));
    assert!(stale_leave("moi", Some(100), "cu", Some(500)));
    assert!(!stale_leave("moi", Some(100), "moi", Some(500)));
    assert!(!stale_leave("moi", None, "moi", None));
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
        let game = crate::games::with_sea(&game, &s.place);
        s.in_game = true;
        let playing = Playing {
            game: game.clone(),
            place: s.place.clone(),
            job: s.job.clone(),
            since: log_time(line),
        };
        // Đọc lại nhiều file log: không để server cũ đè server mới hơn.
        let older = games().get(&s.uid).is_some_and(|now| now.since > playing.since);
        let window_play = Some(playing.clone());
        if !older {
            games().insert(s.uid, playing);
        }
        if let Some(pid) = s.pid {
            let seen = Seen {
                uid: s.uid,
                name: s.user.trim_start_matches('@').to_string(),
                game: Some(game.clone()),
                avatar: avatar_of(&s.uid.to_string()),
                play: window_play,
            };
            SEEN.lock().unwrap_or_else(|e| e.into_inner()).insert(pid, seen);
        }
        if s.quiet || older {
            return;
        }
        log_event(&format!(
            "{} đã vào game: {game} | place {} | Server: {}",
            s.user, s.place, s.job
        ));
    } else if s.in_game && is_leaving(line) {
        if let Some(pid) = s.pid
            && let Some(v) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&pid)
            && v.play.as_ref().is_some_and(|p| !stale_leave(&p.job, p.since, &s.job, log_time(line)))
        {
            v.game = None;
            v.play = None;
        }
        let stale = games()
            .get(&s.uid)
            .is_some_and(|now| stale_leave(&now.job, now.since, &s.job, log_time(line)));
        if stale {
            return;
        }
        s.in_game = false;
        games().remove(&s.uid);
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
                // Không ghép được PID nhưng Roblox còn đang ghi thì vẫn đọc: biết tài khoản
                // nào đang trong game không cần PID.
                let live = pid.is_some() || (!alive.is_empty() && being_written(&p));
                if live {
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    let who = pid.map_or("không rõ PID".into(), |p| format!("PID {p}"));
                    log_event(&format!("Đọc lại log Roblox {name} ({who})"));
                }
                let offset = if live { 0 } else { len };
                let s = Session { offset, pid, quiet: live, ..Default::default() };
                (p, s)
            })
            .collect();
        let mut names = HashMap::new();
        let mut running = HashSet::new();
        let mut guess = Guess::default();
        loop {
            if let Some(now) = roblox_pids() {
                for pid in running.difference(&now) {
                    log_event(&format!("{EXE} đã đóng (PID {pid})"));
                }
                for pid in now.difference(&running) {
                    log_event(&format!("Đã thấy {EXE} đang chạy (PID {pid})"));
                }
                SEEN.lock().unwrap_or_else(|e| e.into_inner()).retain(|p, seen| {
                    let alive = now.contains(p);
                    if !alive {
                        games().remove(&seen.uid);
                    }
                    alive
                });
                running = now;
            }
            name_windows(&mut guess, &running);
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
