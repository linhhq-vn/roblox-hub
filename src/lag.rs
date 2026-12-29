//! Máy đỡ lag: mức FPS và đồ họa riêng cho từng acc, và mở lần lượt từng acc.
//!
//! Roblox chỉ đọc GlobalBasicSettings_13.xml lúc khởi động và mọi cửa sổ dùng chung file này,
//! nên hub ghi file ngay trước khi mở từng acc, rồi đợi acc đó vào game mới ghi cho acc sau.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::*;

/// 0 = giữ như người dùng đang đặt trong Roblox.
pub const FPS_CHOICES: [u32; 8] = [0, 15, 30, 60, 120, 144, 240, 9999];

const KEYS: [&str; 3] = ["FramerateCap", "SavedQualityLevel", "GraphicsQualityLevel"];
/// Chờ tối đa bấy lâu rồi mở acc tiếp theo, kể cả khi acc trước chưa vào game.
const ENTER_TIMEOUT: Duration = Duration::from_secs(90);
/// Acc không có ID game thì không có lúc "vào game", chỉ chờ cửa sổ lên.
const HOME_WAIT: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Profile {
    pub fps: u32,
    pub low: bool,
}

/// Mã dùng chung cho các cửa sổ mở bằng Roblox: hub không mở chúng nên không tách riêng được.
pub const OUTSIDE: u64 = 0;

type Item = (accounts::Account, Option<String>);

struct Current {
    id: u64,
    name: String,
    has_game: bool,
    /// Giờ Unix lúc mở, để không nhầm với lần chơi cũ.
    at: u64,
    since: Instant,
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Item>> = const { RefCell::new(VecDeque::new()) };
    static CURRENT: RefCell<Option<Current>> = const { RefCell::new(None) };
    /// Vừa mở lần lượt: xong thì ghi lại mức của cửa sổ mở bằng Roblox.
    static DIRTY: Cell<bool> = const { Cell::new(false) };
    /// Đang khóa (chỉ đọc) file cài đặt của Roblox.
    static LOCKED: Cell<bool> = const { Cell::new(false) };
    /// Giữ khóa tới lúc này cho cửa sổ mở bằng nút "Mở Roblox".
    static MANUAL: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub fn stagger() -> bool {
    ini_get("gian_cach").as_deref() == Some("1")
}

/// "fps,thấp" trong ini.
fn parse_profile(text: &str) -> Profile {
    let (fps, low) = text.split_once(',').unwrap_or((text, "0"));
    Profile { fps: fps.parse().unwrap_or(0), low: low == "1" }
}

pub fn profile(id: u64) -> Profile {
    ini_get(&format!("may_{id}"))
        .or_else(|| ini_get("may_chung"))
        .map_or_else(Profile::default, |v| parse_profile(&v))
}

/// Mức chung chọn trong menu "⋯", dùng cho cả acc thêm sau này.
pub fn common() -> Profile {
    ini_get("may_chung").map_or_else(Profile::default, |v| parse_profile(&v))
}

/// Đặt mức chung và áp cho mọi acc. OUTSIDE đi cuối để file được ghi đúng.
pub fn set_all(change: impl Fn(Profile) -> Profile) {
    let p = change(common());
    ini_set("may_chung", &format!("{},{}", p.fps, u8::from(p.low)));
    for a in accounts::list() {
        set_profile(a.id, change(profile(a.id)));
    }
    set_profile(OUTSIDE, change(profile(OUTSIDE)));
}

/// Lưu mức của một acc (hoặc OUTSIDE).
pub fn set_profile(id: u64, p: Profile) {
    ini_set(&format!("may_{id}"), &format!("{},{}", p.fps, u8::from(p.low)));
    if busy() {
        DIRTY.set(true);
    } else if !any_custom() {
        forget_original();
    } else if id == OUTSIDE {
        apply(p);
    }
}

/// Có acc nào đang đặt khác "Theo Roblox" không.
fn any_custom() -> bool {
    ini_text()
        .lines()
        .filter_map(|l| l.split_once('='))
        .any(|(k, v)| k.trim().starts_with("may_") && parse_profile(v.trim()) != Profile::default())
}

// ───────────────────────────── File cài đặt của Roblox ─────────────────────────────

/// Giá trị của thẻ `<... name="key">value<`.
fn read_tag<'a>(xml: &'a str, key: &str) -> Option<&'a str> {
    let rest = xml.split_once(&format!("name=\"{key}\">"))?.1;
    Some(rest.split_once('<')?.0)
}

/// Thay giá trị của thẻ, giữ nguyên phần còn lại. Không có thẻ thì giữ nguyên cả file.
fn set_tag(xml: &str, key: &str, value: &str) -> String {
    let open = format!("name=\"{key}\">");
    let Some(start) = xml.find(&open).map(|i| i + open.len()) else {
        return xml.to_string();
    };
    let Some(end) = xml[start..].find('<').map(|i| start + i) else {
        return xml.to_string();
    };
    format!("{}{value}{}", &xml[..start], &xml[end..])
}

/// `original` là giá trị của người dùng theo thứ tự KEYS; rỗng = file không có thẻ đó.
fn rewrite(xml: &str, original: &[String], want: Profile) -> String {
    let mut out = xml.to_string();
    for (i, key) in KEYS.iter().enumerate() {
        let value = match i {
            0 if want.fps > 0 => want.fps.to_string(),
            1 | 2 if want.low => "1".to_string(),
            _ => original.get(i).cloned().unwrap_or_default(),
        };
        if !value.is_empty() {
            out = set_tag(&out, key, &value);
        }
    }
    out
}

fn settings_file() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Roblox");
    Some(dir.join("GlobalBasicSettings_13.xml"))
}

/// Đồ họa thấp kiểu Bloxstrap/Fishstrap. Chỉ dùng cờ nằm trong danh sách Roblox cho phép.
const LOW_FLAGS: [(&str, &str); 7] = [
    ("DFIntDebugFRMQualityLevelOverride", "1"),
    ("DFFlagTextureQualityOverrideEnabled", "True"),
    ("DFIntTextureQualityOverride", "0"),
    ("FIntDebugForceMSAASamples", "1"),
    ("DFFlagDebugPauseVoxelizer", "True"),
    ("FIntFRMMaxGrassDistance", "0"),
    ("FIntFRMMinGrassDistance", "0"),
];

/// Trộn cờ đồ họa thấp vào file cờ đang có. None = file không phải JSON, không đụng vào.
fn merge_flags(original: &str) -> Option<String> {
    let text = original.trim_start_matches('\u{feff}').trim();
    let mut flags: serde_json::Map<String, serde_json::Value> =
        if text.is_empty() { Default::default() } else { serde_json::from_str(text).ok()? };
    for (key, value) in LOW_FLAGS {
        flags.insert(key.into(), value.into());
    }
    serde_json::to_string_pretty(&flags).ok()
}

/// Ghi (hoặc gỡ) cờ trong mọi bản Roblox đã cài. File của người dùng được cất để trả lại.
fn set_flags(low: bool) {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return };
    let Ok(versions) = std::fs::read_dir(PathBuf::from(local).join("Roblox").join("Versions")) else {
        return;
    };
    for version in versions.flatten().map(|v| v.path()) {
        if !version.join("RobloxPlayerBeta.exe").exists() {
            continue;
        }
        let dir = version.join("ClientSettings");
        let file = dir.join("ClientAppSettings.json");
        // Bản cất rỗng = trước đó không có file.
        let backup = dir.join("ClientAppSettings.hub-goc");
        let done = if low {
            let original = std::fs::read_to_string(&backup)
                .unwrap_or_else(|_| std::fs::read_to_string(&file).unwrap_or_default());
            let Some(new) = merge_flags(&original) else {
                log_event("ClientAppSettings.json đang hỏng, hub không ghi đè");
                continue;
            };
            std::fs::create_dir_all(&dir)
                .and_then(|_| std::fs::write(&backup, &original))
                .and_then(|_| std::fs::write(&file, new))
        } else {
            let Ok(original) = std::fs::read_to_string(&backup) else { continue };
            let back = if original.is_empty() {
                std::fs::remove_file(&file)
            } else {
                std::fs::write(&file, original)
            };
            back.and_then(|_| std::fs::remove_file(&backup))
        };
        if let Err(e) = done {
            log_event(&format!("Không ghi được cờ đồ họa của Roblox: {e}"));
        }
    }
}

/// Ghi mức cần cho lần mở sắp tới. Giá trị gốc được nhớ trong ini để trả lại.
fn write(want: Profile) -> Result<(), &'static str> {
    let saved = ini_get("lag_goc").filter(|v| !v.is_empty());
    let plain = want.fps == 0 && !want.low;
    // Chưa từng sửa và cũng không cần sửa: không đụng vào file.
    if plain && saved.is_none() {
        return Ok(());
    }
    let path = settings_file().ok_or("Không tìm thấy thư mục Roblox")?;
    let xml = std::fs::read_to_string(&path)
        .map_err(|_| "Chưa đọc được cài đặt Roblox. Hãy vào một game một lần rồi thử lại")?;
    if want.fps > 0 && read_tag(&xml, KEYS[0]).is_none() {
        log_event("Cài đặt Roblox chưa có FramerateCap: chỉnh FPS một lần trong menu của Roblox");
    }
    let original: Vec<String> = match &saved {
        Some(s) => s.split(',').map(String::from).collect(),
        None => KEYS.iter().map(|k| read_tag(&xml, k).unwrap_or("").to_string()).collect(),
    };
    if saved.is_none() {
        ini_set("lag_goc", &original.join(","));
    }
    set_flags(want.low);
    let new = rewrite(&xml, &original, want);
    unlock();
    if new != xml {
        let tmp = path.with_extension("hub-tmp");
        std::fs::write(&tmp, new)
            .and_then(|_| std::fs::rename(&tmp, &path))
            .map_err(|_| "Không ghi được cài đặt Roblox (file đang bị khóa?)")?;
    }
    Ok(())
}

fn set_readonly(path: &std::path::Path, on: bool) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    let mut perms = meta.permissions();
    if perms.readonly() == on {
        return false;
    }
    perms.set_readonly(on);
    std::fs::set_permissions(path, perms).is_ok()
}

/// Khóa file trong lúc acc đang vào game, để Roblox đang chạy không ghi đè mức vừa đặt.
/// File người dùng tự khóa sẵn thì không tính, hub không mở khóa nó.
fn lock() {
    if ini_get("lag_goc").is_none_or(|v| v.is_empty()) {
        return;
    }
    if settings_file().is_some_and(|p| set_readonly(&p, true)) {
        LOCKED.set(true);
        ini_set("lag_khoa", "1");
    }
}

/// Gỡ khóa do hub đặt. Gọi cả lúc khởi động, phòng khi hub bị tắt ngang.
pub fn unlock() {
    if !LOCKED.get() && ini_get("lag_khoa").as_deref() != Some("1") {
        return;
    }
    if let Some(p) = settings_file() {
        set_readonly(&p, false);
    }
    LOCKED.set(false);
    ini_set("lag_khoa", "");
}

/// Ghi vào nhật ký giá trị đang nằm trong file, để đối chiếu với trong game.
fn log_values(when: &str) {
    let Some(xml) = settings_file().and_then(|p| std::fs::read_to_string(p).ok()) else {
        return;
    };
    let values: Vec<String> = KEYS
        .iter()
        .map(|k| format!("{k}={}", read_tag(&xml, k).unwrap_or("(không có)")))
        .collect();
    log_event(&format!("{when}: {}", values.join(", ")));
}

fn apply(want: Profile) {
    if let Err(e) = write(want) {
        log_event(e);
        set_status(e.into());
    }
}

/// Trả FPS và đồ họa về như người dùng đã đặt. Đang mở lần lượt thì chưa trả.
pub fn restore() {
    unlock();
    if busy() || ini_get("lag_goc").is_none_or(|v| v.is_empty()) {
        return;
    }
    apply(Profile::default());
}

/// Trước khi mở bằng nút "Mở Roblox": ghi mức của nhóm "Mở bằng Roblox".
pub fn before_manual_open() {
    if !busy() {
        apply(profile(OUTSIDE));
        lock();
        MANUAL.set(Some(Instant::now() + HOME_WAIT));
    }
}

/// Không còn ai đặt riêng: trả file về cũ và quên giá trị đã nhớ.
fn forget_original() {
    match write(Profile::default()) {
        Ok(()) => ini_set("lag_goc", ""),
        Err(e) => set_status(e.into()),
    }
}

// ───────────────────────────── Mở lần lượt ─────────────────────────────

fn busy() -> bool {
    CURRENT.with(|c| c.borrow().is_some()) || QUEUE.with(|q| !q.borrow().is_empty())
}

/// Tài khoản đang được mở hoặc đang nằm trong hàng chờ mở.
pub fn pending(name: &str) -> bool {
    CURRENT.with(|c| c.borrow().as_ref().is_some_and(|c| c.name == name))
        || QUEUE.with(|q| q.borrow().iter().any(|(a, _)| a.name == name))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Mở ngay cả nhóm, hoặc xếp hàng nếu bật giãn cách hay có acc đặt mức riêng.
pub fn launch(items: Vec<Item>) {
    if !(stagger() || any_custom() || busy()) {
        send(items);
        return;
    }
    let waiting = CURRENT.with(|c| c.borrow().as_ref().map(|c| c.id));
    QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        for item in items {
            if Some(item.0.id) != waiting && !q.iter().any(|x| x.0.id == item.0.id) {
                q.push_back(item);
            }
        }
    });
    tick();
}

fn send(items: Vec<Item>) {
    mark_pending(items.iter().map(|(a, _)| a.name.clone()).collect());
    accounts::launch(items);
}

/// Gọi mỗi giây.
pub fn tick() {
    // Acc còn xếp hàng thì giữ chỗ ô đã hẹn (bộ làm việc), không để hết hạn.
    QUEUE.with(|q| {
        for (a, _) in q.borrow().iter() {
            if let Some(slot) = workspace::wanted(&a.name) {
                workspace::want(&a.name, slot);
            }
        }
    });
    let done = CURRENT.with(|c| {
        c.borrow().as_ref().is_some_and(|c| {
            let waited = c.since.elapsed();
            let entered = roblox_watch::playing(c.id)
                .and_then(|p| p.since)
                .is_some_and(|since| since + 5 >= c.at);
            waited >= ENTER_TIMEOUT || if c.has_game { entered } else { waited >= HOME_WAIT }
        })
    });
    if done {
        if let Some(c) = CURRENT.with(|c| c.borrow_mut().take()) {
            log_values(&format!("{} đã lên, file cài đặt", c.name));
        }
    }
    if CURRENT.with(|c| c.borrow().is_some()) {
        return;
    }
    let manual = MANUAL.get().is_some_and(|until| Instant::now() < until);
    if LOCKED.get() && !manual {
        unlock();
    }
    let Some(item) = QUEUE.with(|q| q.borrow_mut().pop_front()) else {
        if DIRTY.replace(false) {
            if any_custom() {
                apply(profile(OUTSIDE));
            } else {
                forget_original();
            }
        }
        return;
    };
    // Người dùng có thể đã tự mở acc này trong lúc chờ.
    if open_accounts().contains(&item.0.name) {
        return;
    }
    apply(profile(item.0.id));
    lock();
    log_values(&format!("Mở {}", item.0.name));
    DIRTY.set(true);
    CURRENT.with(|c| {
        *c.borrow_mut() = Some(Current {
            id: item.0.id,
            name: item.0.name.clone(),
            has_game: item.1.is_some(),
            at: unix_now(),
            since: Instant::now(),
        })
    });
    let left = QUEUE.with(|q| q.borrow().len());
    set_status(format!("Đang mở {} (còn {left} acc chờ)", item.0.name));
    send(vec![item]);
}

/// Acc đang mở bị lỗi (hết phiên, không xin được vé): sang acc tiếp theo.
pub fn failed(name: &str) {
    CURRENT.with(|c| {
        let mut c = c.borrow_mut();
        if c.as_ref().is_some_and(|c| c.name == name) {
            *c = None;
        }
    });
}

/// Bỏ các acc còn đang chờ. None = tất cả.
pub fn cancel(names: Option<&[String]>) {
    let drop = |name: &String| names.is_none_or(|n| n.contains(name));
    QUEUE.with(|q| q.borrow_mut().retain(|(a, _)| !drop(&a.name)));
    CURRENT.with(|c| {
        let mut c = c.borrow_mut();
        if c.as_ref().is_some_and(|c| drop(&c.name)) {
            *c = None;
        }
    });
}

#[test]
fn keeps_user_flags() {
    let out = merge_flags(r#"{"FFlagCuaToi":"True","FIntDebugForceMSAASamples":"4"}"#).unwrap();
    assert!(out.contains("FFlagCuaToi") && out.contains(r#""FIntDebugForceMSAASamples": "1""#));
    assert!(merge_flags("").is_some());
    assert!(merge_flags("hỏng").is_none());
}

#[test]
fn reads_profile() {
    assert_eq!(parse_profile("15,1"), Profile { fps: 15, low: true });
    assert_eq!(parse_profile("9999,0"), Profile { fps: 9999, low: false });
    assert_eq!(parse_profile("hỏng"), Profile::default());
}

#[test]
fn rewrites_only_the_three_tags() {
    let xml = r#"<int name="FramerateCap">60</int><token name="SavedQualityLevel">8</token><int name="GraphicsQualityLevel">17</int><bool name="Fullscreen">false</bool>"#;
    let original: Vec<String> = ["60", "8", "17"].map(String::from).to_vec();
    let low = rewrite(xml, &original, Profile { fps: 15, low: true });
    assert_eq!(read_tag(&low, "FramerateCap"), Some("15"));
    assert_eq!(read_tag(&low, "SavedQualityLevel"), Some("1"));
    assert_eq!(read_tag(&low, "GraphicsQualityLevel"), Some("1"));
    assert_eq!(read_tag(&low, "Fullscreen"), Some("false"));
    assert_eq!(rewrite(&low, &original, Profile { fps: 0, low: false }), xml);
    assert_eq!(set_tag("<a/>", "FramerateCap", "1"), "<a/>");
}
