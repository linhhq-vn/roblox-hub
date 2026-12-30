//! Máy đỡ lag: mức FPS và đồ họa riêng cho từng acc, và mở lần lượt từng acc.
//!
//! Roblox chỉ đọc GlobalBasicSettings_13.xml lúc khởi động và mọi cửa sổ dùng chung file này,
//! nên hub ghi file ngay trước khi mở từng acc, rồi đợi acc đó vào game mới ghi cho acc sau.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::*;

/// 0 = giữ như người dùng đang đặt trong Roblox.
pub const FPS_CHOICES: [u32; 8] = [0, 15, 30, 60, 120, 144, 240, 9999];

const KEYS: [&str; 3] = ["FramerateCap", "SavedQualityLevel", "GraphicsQualityLevel"];
/// Chờ tối đa bấy lâu rồi mở acc tiếp theo, kể cả khi acc trước chưa vào game.
const ENTER_TIMEOUT: Duration = Duration::from_secs(90);
/// Acc không có ID game thì không có lúc "vào game", chỉ chờ cửa sổ lên.
const HOME_WAIT: Duration = Duration::from_secs(20);

/// Mức đồ họa của một acc.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Preset {
    #[default]
    Theo,
    CanBang,
    SieuNhe,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::Theo, Preset::CanBang, Preset::SieuNhe];

    /// Số ghi trong ini. 1 vốn là "đồ họa thấp" của bản cũ, nay là siêu nhẹ.
    fn code(self) -> u8 {
        match self {
            Preset::Theo => 0,
            Preset::SieuNhe => 1,
            Preset::CanBang => 2,
        }
    }

    fn flags(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Preset::Theo => &[],
            Preset::CanBang => &BALANCED_FLAGS,
            Preset::SieuNhe => &POTATO_FLAGS,
        }
    }
}

/// Bộ dựng hình, dùng chung cho mọi acc.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Renderer {
    #[default]
    Auto,
    D3d11,
    Vulkan,
}

impl Renderer {
    pub const ALL: [Renderer; 3] = [Renderer::Auto, Renderer::D3d11, Renderer::Vulkan];

    fn code(self) -> &'static str {
        match self {
            Renderer::Auto => "",
            Renderer::D3d11 => "d3d11",
            Renderer::Vulkan => "vulkan",
        }
    }

    fn flag(self) -> Option<&'static str> {
        match self {
            Renderer::Auto => None,
            Renderer::D3d11 => Some("FFlagDebugGraphicsPreferD3D11"),
            Renderer::Vulkan => Some("FFlagDebugGraphicsPreferVulkan"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Profile {
    pub fps: u32,
    pub preset: Preset,
}

pub fn renderer() -> Renderer {
    let saved = ini_get("roblox_ve").unwrap_or_default();
    Renderer::ALL
        .into_iter()
        .find(|r| r.code() == saved)
        .unwrap_or_default()
}

pub fn set_renderer(r: Renderer) {
    ini_set("roblox_ve", r.code());
    if busy() {
        DIRTY.set(true);
    } else {
        apply(profile(OUTSIDE));
    }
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

/// "fps,mức đồ họa" trong ini.
fn parse_profile(text: &str) -> Profile {
    let (fps, level) = text.split_once(',').unwrap_or((text, "0"));
    let preset = Preset::ALL
        .into_iter()
        .find(|p| level.parse() == Ok(p.code()))
        .unwrap_or_default();
    Profile {
        fps: fps.parse().unwrap_or(0),
        preset,
    }
}

fn save_profile(key: &str, p: Profile) {
    ini_set(key, &format!("{},{}", p.fps, p.preset.code()));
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
    save_profile("may_chung", p);
    for a in accounts::list() {
        set_profile(a.id, change(profile(a.id)));
    }
    set_profile(OUTSIDE, change(profile(OUTSIDE)));
}

/// Lưu mức của một acc (hoặc OUTSIDE).
pub fn set_profile(id: u64, p: Profile) {
    save_profile(&format!("may_{id}"), p);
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
            1 | 2 if want.preset == Preset::SieuNhe => "1".to_string(),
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

// Roblox chỉ nhận các cờ trong danh sách cho phép (từ 9/2025), cờ khác bị bỏ qua.
// Thêm cờ mới thì đối chiếu danh sách trước:
// https://devforum.roblox.com/t/allowlist-for-local-client-configuration-via-fast-flags/3966569

/// Giữ hình ảnh ổn: chỉ bỏ cỏ và khử răng cưa.
const BALANCED_FLAGS: [(&str, &str); 3] = [
    ("FIntDebugForceMSAASamples", "0"),
    ("FIntFRMMaxGrassDistance", "0"),
    ("FIntFRMMinGrassDistance", "0"),
];

/// Siêu nhẹ, để treo nhiều acc.
const POTATO_FLAGS: [(&str, &str); 16] = [
    ("DFIntDebugFRMQualityLevelOverride", "1"),
    ("DFFlagTextureQualityOverrideEnabled", "True"),
    ("DFIntTextureQualityOverride", "0"),
    ("FIntDebugForceMSAASamples", "0"),
    ("DFFlagDebugPauseVoxelizer", "True"),
    ("FFlagDebugSkyGray", "True"),
    ("FIntFRMMaxGrassDistance", "0"),
    ("FIntFRMMinGrassDistance", "0"),
    ("DFIntCSGLevelOfDetailSwitchingDistance", "0"),
    ("DFIntCSGLevelOfDetailSwitchingDistanceL12", "0"),
    ("DFIntCSGLevelOfDetailSwitchingDistanceL23", "0"),
    ("DFIntCSGLevelOfDetailSwitchingDistanceL34", "0"),
    ("FIntDebugTextureManagerSkipMips", "-1"),
    ("FFlagDisablePostFx", "True"),
    ("DFFlagDebugRenderForceTechnologyVoxel", "True"),
    ("FIntRenderShadowIntensity", "0"),
];

/// Trộn cờ của hub vào file cờ đang có. None = file không phải JSON, không đụng vào.
/// `fps` = 0 là "Theo Roblox": không ghi cờ FPS.
fn merge_flags(original: &str, preset: Preset, renderer: Renderer, fps: u32) -> Option<String> {
    let text = original.trim_start_matches('\u{feff}').trim();
    let mut flags: serde_json::Map<String, serde_json::Value> = if text.is_empty() {
        Default::default()
    } else {
        serde_json::from_str(text).ok()?
    };
    for &(key, value) in preset.flags() {
        flags.insert(key.into(), value.into());
    }
    if fps > 0 {
        flags.insert("DFIntTaskSchedulerTargetFps".into(), fps.to_string().into());
    }
    if let Some(chosen) = renderer.flag() {
        // Hai cờ chọn renderer cùng bật thì không biết Roblox theo cờ nào.
        for other in ["D3D11", "Vulkan", "OpenGL"] {
            flags.remove(&format!("FFlagDebugGraphicsPrefer{other}"));
        }
        flags.insert(chosen.into(), "True".into());
    }
    serde_json::to_string_pretty(&flags).ok()
}

/// Nội dung file; chưa có file thì là chuỗi rỗng. Lỗi đọc khác thì báo, để không coi nhầm là chưa có.
fn read_or_empty(path: &std::path::Path) -> std::io::Result<String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        other => other,
    }
}

/// Ghi cờ vào một thư mục phiên bản, hoặc trả file cũ nếu không còn cờ nào cần ghi.
fn set_flags_in(
    version: &Path,
    preset: Preset,
    renderer: Renderer,
    fps: u32,
) -> std::io::Result<()> {
    let dir = version.join("ClientSettings");
    let file = dir.join("ClientAppSettings.json");
    // Bản cất rỗng = trước đó không có file.
    let backup = dir.join("ClientAppSettings.hub-goc");
    if preset == Preset::Theo && renderer == Renderer::Auto && fps == 0 {
        if !backup.exists() {
            return Ok(());
        }
        let original = std::fs::read_to_string(&backup)?;
        if !original.is_empty() {
            std::fs::write(&file, original)?;
        } else if file.exists() {
            std::fs::remove_file(&file)?;
        }
        return std::fs::remove_file(&backup);
    }
    let saved = backup.exists();
    let original = read_or_empty(if saved { &backup } else { &file })?;
    let Some(new) = merge_flags(&original, preset, renderer, fps) else {
        log_event("ClientAppSettings.json đang hỏng, hub không ghi đè");
        return Ok(());
    };
    std::fs::create_dir_all(&dir)?;
    if !saved {
        std::fs::write(&backup, &original)?;
    }
    std::fs::write(&file, new)
}

/// Quét lại mỗi lần vì Roblox cập nhật sẽ tạo thư mục mới. Trả mọi bản đang có,
/// thêm thư mục của bản hub đang mở (có thể nằm ngoài %LOCALAPPDATA%, ví dụ Program Files).
fn version_dirs() -> Vec<PathBuf> {
    let mut versions: Vec<PathBuf> = std::env::var_os("LOCALAPPDATA")
        .and_then(|local| {
            std::fs::read_dir(PathBuf::from(local).join("Roblox").join("Versions")).ok()
        })
        .map(|dirs| dirs.flatten().map(|d| d.path()).collect())
        .unwrap_or_default();
    if let Some(dir) = roblox_exe().and_then(|exe| exe.parent().map(PathBuf::from)) {
        if !versions.contains(&dir) {
            versions.push(dir);
        }
    }
    versions.retain(|v| v.join("RobloxPlayerBeta.exe").exists());
    versions
}

fn set_flags(preset: Preset, renderer: Renderer, fps: u32) {
    for version in version_dirs() {
        if let Err(e) = set_flags_in(&version, preset, renderer, fps) {
            log_event(&format!("Không ghi được cờ đồ họa của Roblox: {e}"));
        }
    }
}

/// Ghi mức cần cho lần mở sắp tới. Giá trị gốc được nhớ trong ini để trả lại.
fn write(want: Profile, renderer: Renderer) -> Result<(), &'static str> {
    // Cờ đi trước và độc lập với XML: máy chưa có file cài đặt Roblox vẫn nhận được cờ.
    set_flags(want.preset, renderer, want.fps);
    let saved = ini_get("lag_goc").filter(|v| !v.is_empty());
    let plain = want.fps == 0 && want.preset != Preset::SieuNhe;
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
        None => KEYS
            .iter()
            .map(|k| read_tag(&xml, k).unwrap_or("").to_string())
            .collect(),
    };
    if saved.is_none() {
        ini_set("lag_goc", &original.join(","));
    }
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

// ───────────────────────────── Vân bề mặt ─────────────────────────────

/// Công tắc "Xóa vân bề mặt", dùng chung cho mọi acc.
pub fn textures_removed() -> bool {
    ini_get("xoa_van").as_deref() == Some("1")
}

/// Lưu công tắc rồi áp ngay. Lỗi (thường do Roblox đang giữ file) đã ghi vào nhật ký,
/// và hub thử lại ở lần mở Roblox sau.
pub fn set_textures_removed(on: bool) -> Result<(), &'static str> {
    ini_set("xoa_van", if on { "1" } else { "0" });
    sync_textures()
}

/// Đưa mọi bản Roblox về đúng công tắc. Chưa từng bật hay tắt thì không đụng vào.
fn sync_textures() -> Result<(), &'static str> {
    if ini_get("xoa_van").is_none() {
        return Ok(());
    }
    let on = textures_removed();
    let mut result = Ok(());
    for version in version_dirs() {
        if let Err(e) = set_textures_in(&version, on) {
            log_event(&format!(
                "Cảnh báo: chưa đổi được thư mục textures trong {}: {e}",
                version.display()
            ));
            result = Err("Chưa đổi được vân bề mặt. Hãy đóng mọi Roblox rồi thử lại (xem nhật ký)");
        }
    }
    result
}

/// Bật: cất `textures` thành `textures_bak` rồi để lại thư mục rỗng. Tắt: trả bản cất về.
/// Chỉ xóa `textures` khi đã có `textures_bak`, nên bản gốc không bao giờ mất.
fn set_textures_in(version: &Path, on: bool) -> std::io::Result<()> {
    let pc = version.join("PlatformContent").join("pc");
    let textures = pc.join("textures");
    let backup = pc.join("textures_bak");
    if !on {
        if !backup.is_dir() {
            return Ok(());
        }
        if textures.exists() {
            std::fs::remove_dir_all(&textures)?;
        }
        return std::fs::rename(&backup, &textures);
    }
    if !backup.exists() {
        if !textures.is_dir() {
            return Ok(());
        }
        std::fs::rename(&textures, &backup)?;
    } else if textures.exists() {
        // Đã rỗng sẵn thì thôi.
        if std::fs::read_dir(&textures)?.next().is_none() {
            return Ok(());
        }
        std::fs::remove_dir_all(&textures)?;
    }
    std::fs::create_dir(&textures)
}

fn apply(want: Profile) {
    // Bản Roblox mới cập nhật chưa được xóa vân; lỗi đã ghi nhật ký.
    let _ = sync_textures();
    if let Err(e) = write(want, renderer()) {
        log_event(e);
        set_status(e.into());
    }
}

/// Trả FPS và đồ họa về như người dùng đã đặt. Đang mở lần lượt thì chưa trả.
pub fn restore() {
    unlock();
    if busy() {
        return;
    }
    // Trả cả file cờ, kể cả khi chỉ có renderer được chọn.
    if let Err(e) = write(Profile::default(), Renderer::Auto) {
        log_event(e);
    }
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
    match write(Profile::default(), renderer()) {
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
        // Không acc nào đặt riêng: vẫn ghi lại, vì bản Roblox mới chưa có cờ renderer.
        apply(Profile::default());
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
            waited >= ENTER_TIMEOUT
                || if c.has_game {
                    entered
                } else {
                    waited >= HOME_WAIT
                }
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
    // Cửa sổ vừa mở bằng nút "Mở Roblox" còn đang đọc file, chưa ghi mức của acc khác.
    if manual {
        return;
    }
    if LOCKED.get() {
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
fn writes_requested_low_flags() {
    for preset in [Preset::CanBang, Preset::SieuNhe] {
        for fps in &FPS_CHOICES[1..] {
            let out = merge_flags("", preset, Renderer::Auto, *fps).unwrap();
            assert!(out.contains(r#""FIntDebugForceMSAASamples": "0""#));
            assert!(out.contains(&format!(r#""DFIntTaskSchedulerTargetFps": "{fps}""#)));
        }
    }
    let out = merge_flags("", Preset::SieuNhe, Renderer::Auto, 0).unwrap();
    for flag in [
        r#""FIntDebugTextureManagerSkipMips": "-1""#,
        r#""FFlagDisablePostFx": "True""#,
        r#""DFFlagDebugRenderForceTechnologyVoxel": "True""#,
        r#""FIntRenderShadowIntensity": "0""#,
    ] {
        assert!(out.contains(flag), "thiếu {flag}");
    }
}

#[test]
fn keeps_user_flags() {
    let user = r#"{"FFlagCuaToi":"True","FIntDebugForceMSAASamples":"4","FFlagDebugGraphicsPreferOpenGL":"True"}"#;
    let out = merge_flags(user, Preset::SieuNhe, Renderer::Vulkan, 0).unwrap();
    assert!(out.contains("FFlagCuaToi") && out.contains(r#""FIntDebugForceMSAASamples": "0""#));
    assert!(!out.contains("DFIntTaskSchedulerTargetFps"));
    let fps = merge_flags("", Preset::Theo, Renderer::Auto, 9999).unwrap();
    assert!(fps.contains(r#""DFIntTaskSchedulerTargetFps": "9999""#));
    assert!(out.contains("PreferVulkan") && !out.contains("PreferOpenGL"));
    let only_renderer = merge_flags(user, Preset::Theo, Renderer::Auto, 0).unwrap();
    assert!(only_renderer.contains(r#""FIntDebugForceMSAASamples": "4""#));
    assert!(merge_flags("", Preset::CanBang, Renderer::Auto, 0).is_some());
    assert!(merge_flags("hỏng", Preset::CanBang, Renderer::Auto, 0).is_none());
}

#[test]
fn writes_and_restores_flag_file() {
    let version = std::env::temp_dir().join(format!("rh-co-{}", std::process::id()));
    let file = version
        .join("ClientSettings")
        .join("ClientAppSettings.json");
    std::fs::create_dir_all(&version).unwrap();
    // Chưa có file: tạo, đổi mức, rồi xóa.
    set_flags_in(&version, Preset::SieuNhe, Renderer::Auto, 0).unwrap();
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("DFFlagDebugPauseVoxelizer")
    );
    set_flags_in(&version, Preset::CanBang, Renderer::Auto, 0).unwrap();
    assert!(
        !std::fs::read_to_string(&file)
            .unwrap()
            .contains("DFFlagDebugPauseVoxelizer")
    );
    set_flags_in(&version, Preset::Theo, Renderer::Auto, 0).unwrap();
    assert!(!file.exists());
    // Có file sẵn: trả lại đúng nguyên văn.
    std::fs::write(&file, r#"{"FFlagCuaToi":"True"}"#).unwrap();
    set_flags_in(&version, Preset::Theo, Renderer::D3d11, 0).unwrap();
    set_flags_in(&version, Preset::SieuNhe, Renderer::D3d11, 0).unwrap();
    set_flags_in(&version, Preset::Theo, Renderer::Auto, 0).unwrap();
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        r#"{"FFlagCuaToi":"True"}"#
    );
    std::fs::remove_dir_all(&version).unwrap();
}

#[test]
fn removes_and_restores_textures() {
    let version = std::env::temp_dir().join(format!("rh-van-{}", std::process::id()));
    let textures = version.join("PlatformContent").join("pc").join("textures");
    let file = textures.join("sky").join("a.tex");
    // Không có thư mục gốc thì không tạo gì.
    set_textures_in(&version, true).unwrap();
    assert!(!textures.exists());
    std::fs::create_dir_all(textures.join("sky")).unwrap();
    std::fs::write(&file, "goc").unwrap();
    // Bật hai lần: rỗng, bản cất còn nguyên.
    set_textures_in(&version, true).unwrap();
    set_textures_in(&version, true).unwrap();
    assert_eq!(std::fs::read_dir(&textures).unwrap().count(), 0);
    // Có file mới xuất hiện trong lúc bật thì bị xóa, bản gốc không đổi.
    std::fs::write(textures.join("moi.tex"), "x").unwrap();
    set_textures_in(&version, true).unwrap();
    assert_eq!(std::fs::read_dir(&textures).unwrap().count(), 0);
    set_textures_in(&version, false).unwrap();
    set_textures_in(&version, false).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "goc");
    std::fs::remove_dir_all(&version).unwrap();
}

#[test]
fn reads_profile() {
    assert_eq!(
        parse_profile("15,1"),
        Profile {
            fps: 15,
            preset: Preset::SieuNhe
        }
    );
    assert_eq!(
        parse_profile("30,2"),
        Profile {
            fps: 30,
            preset: Preset::CanBang
        }
    );
    assert_eq!(
        parse_profile("9999,0"),
        Profile {
            fps: 9999,
            preset: Preset::Theo
        }
    );
    assert_eq!(parse_profile("hỏng"), Profile::default());
}

#[test]
fn rewrites_only_the_three_tags() {
    let xml = r#"<int name="FramerateCap">60</int><token name="SavedQualityLevel">8</token><int name="GraphicsQualityLevel">17</int><bool name="Fullscreen">false</bool>"#;
    let original: Vec<String> = ["60", "8", "17"].map(String::from).to_vec();
    let low = rewrite(
        xml,
        &original,
        Profile {
            fps: 15,
            preset: Preset::SieuNhe,
        },
    );
    assert_eq!(read_tag(&low, "FramerateCap"), Some("15"));
    assert_eq!(read_tag(&low, "SavedQualityLevel"), Some("1"));
    assert_eq!(read_tag(&low, "GraphicsQualityLevel"), Some("1"));
    assert_eq!(read_tag(&low, "Fullscreen"), Some("false"));
    assert_eq!(
        rewrite(
            &low,
            &original,
            Profile {
                fps: 0,
                preset: Preset::Theo
            }
        ),
        xml
    );
    assert_eq!(set_tag("<a/>", "FramerateCap", "1"), "<a/>");
}
