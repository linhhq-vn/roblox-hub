//! Chủ đề đọc từ thư mục theme/ cạnh file exe. roblox-hub-theme.txt ghi tên chủ đề đang dùng.

macro_rules! colors {
    ($($id:ident $key:literal $(=> $parent:ident)?,)*) => {
        #[derive(Clone, Copy)]
        pub enum C { $($id),* }
        /// (khóa trong file, màu chung dùng khi không ghi). Màu chung đứng trước màu riêng.
        const KEYS: &[(&str, Option<C>)] = &[$(($key, colors!(@p $($parent)?))),*];
    };
    (@p) => { None };
    (@p $p:ident) => { Some(C::$p) };
}

colors! {
    NenHub "nen_hub",
    NenBang "nen_bang",
    NenO "nen_o",
    Vien "vien",
    VienMem "vien_mem",
    Chu "chu",
    ChuPhu "chu_phu",
    NenThe "nen_the",
    Nut "nut",
    NutDam "nut_dam",
    MauNhan "mau_nhan",
    ChuTrenNhan "chu_tren_nhan",
    VienChon "vien_chon",
    Xanh "xanh",
    Do "do",
    Tim "tim",
    NenMo "nen_mo",
    ChuMo "chu_mo",
    NumCongTac "num_cong_tac",
    ThanhTren "thanh_tren" => NenBang,
    ThanhTrangThai "thanh_trang_thai" => NenBang,
    Sidebar "sidebar" => NenBang,
    DauO "dau_o" => NenBang,
    TheTaiKhoan "the_tai_khoan" => NenThe,
    NutThanhTren "nut_thanh_tren" => Nut,
    ChuNutThanhTren "chu_nut_thanh_tren" => Chu,
    NutRender "nut_render" => MauNhan,
    NutLuoiChon "nut_luoi_chon" => MauNhan,
    ChuLuoiChon "chu_luoi_chon" => ChuTrenNhan,
    NhanSlot "nhan_slot" => MauNhan,
    NutO "nut_o" => NutDam,
    ChuNutO "chu_nut_o" => Chu,
    NutMoLai "nut_mo_lai" => Do,
    ChuNutMoLai "chu_nut_mo_lai" => ChuTrenNhan,
    NutThemTaiKhoan "nut_them_tai_khoan" => MauNhan,
    ChuNutThemTaiKhoan "chu_nut_them_tai_khoan" => ChuTrenNhan,
    NutMo "nut_mo" => MauNhan,
    ChuNutMo "chu_nut_mo" => ChuTrenNhan,
    NutPhu "nut_phu" => NutDam,
    ChuNutPhu "chu_nut_phu" => Chu,
    ChuNutDangNhapLai "chu_nut_dang_nhap_lai" => Do,
    NutBanMoi "nut_ban_moi" => MauNhan,
    ChuNutBanMoi "chu_nut_ban_moi" => ChuTrenNhan,
    CongTacBat "cong_tac_bat" => MauNhan,
    CongTacTat "cong_tac_tat" => VienMem,
}

const COUNT: usize = KEYS.len();

const BUILT_IN: [(&str, &str); 9] = [
    ("system", include_str!("../theme/system.theme")),
    ("dark", include_str!("../theme/dark.theme")),
    ("light", include_str!("../theme/light.theme")),
    ("oneDark", include_str!("../theme/oneDark.theme")),
    ("noel", include_str!("../theme/noel.theme")),
    ("tet", include_str!("../theme/tet.theme")),
    ("he", include_str!("../theme/he.theme")),
    ("trungthu", include_str!("../theme/trungthu.theme")),
    ("halloween", include_str!("../theme/halloween.theme")),
];

fn built_in(name: &str) -> Option<&'static str> {
    BUILT_IN.iter().find(|b| b.0.eq_ignore_ascii_case(name)).map(|b| b.1)
}

/// Giá trị của một dòng "khóa=giá trị".
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .filter(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim())
        .last()
}

/// "#RRGGBB", phần sau dấu cách được coi là ghi chú.
fn color(v: &str) -> Option<u32> {
    let hex = v.split_whitespace().next()?.strip_prefix('#')?;
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(hex, 16).ok())
        .flatten()
}

/// File kiểu system.theme trỏ sang file khác theo chế độ sáng/tối của Windows.
fn redirect(text: &str, windows_light: bool) -> Option<&str> {
    value(text, if windows_light { "sang" } else { "toi" })
}

/// Đọc màu từ một file. Trả về (màu 0xRRGGBB, nền tối?, các khóa ghi sai).
fn parse(text: &str) -> ([u32; COUNT], bool, Vec<&'static str>) {
    let dark = value(text, "kieu") != Some("sang");
    let base = built_in(if dark { "dark" } else { "light" }).unwrap_or_default();
    let mut colors = [0u32; COUNT];
    let mut bad = Vec::new();
    for (i, (key, parent)) in KEYS.iter().enumerate() {
        let own = value(text, key).and_then(|v| {
            let c = color(v);
            if c.is_none() {
                bad.push(*key);
            }
            c
        });
        colors[i] = own.unwrap_or_else(|| match parent {
            Some(p) => colors[*p as usize],
            None => value(base, key).and_then(color).unwrap_or(0),
        });
    }
    (colors, dark, bad)
}

#[test]
fn reads_themes() {
    for (name, text) in &BUILT_IN[1..] {
        let (_, _, bad) = parse(text);
        assert!(bad.is_empty(), "{name}: {bad:?}");
        assert!(KEYS.iter().filter(|k| k.1.is_none()).all(|k| value(text, k.0).is_some()), "{name}");
    }
    let (c, dark, bad) = parse("kieu=sang\nmau_nhan=#ff0000\nnut_mo=#00ff00\nchu=xanh\n");
    assert!(!dark);
    assert_eq!(c[C::MauNhan as usize], 0xff0000);
    assert_eq!(c[C::NutThemTaiKhoan as usize], 0xff0000);
    assert_eq!(c[C::NutMo as usize], 0x00ff00);
    assert_eq!(c[C::Chu as usize], 0x0f172a);
    assert_eq!(bad, ["chu"]);
    let system = built_in("system").unwrap();
    assert_eq!(redirect(system, true), Some("light"));
    assert_eq!(redirect(system, false), Some("dark"));
}

// ── Windows ──

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::SystemTime;

use super::*;

type Stamp = (String, bool, Option<SystemTime>, Option<String>, Option<SystemTime>);

thread_local! {
    static COLORS: Cell<[u32; COUNT]> = const { Cell::new([0; COUNT]) };
    static DARK: Cell<bool> = const { Cell::new(true) };
    static NAME: RefCell<String> = const { RefCell::new(String::new()) };
    static STAMP: RefCell<Option<Stamp>> = const { RefCell::new(None) };
}

pub fn get(c: C) -> COLORREF {
    let v = COLORS.get()[c as usize];
    rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn dark() -> bool {
    DARK.get()
}

pub fn current() -> String {
    NAME.with(|n| n.borrow().clone())
}

fn beside_exe(name: &str) -> Option<PathBuf> {
    std::env::current_exe().ok().map(|p| p.with_file_name(name))
}

pub fn folder() -> Option<PathBuf> {
    beside_exe("theme")
}

fn path(name: &str) -> Option<PathBuf> {
    folder().map(|d| d.join(format!("{name}.theme")))
}

/// Tạo các file mẫu còn thiếu. File đã có thì không bao giờ ghi đè.
fn write_missing() {
    let Some(dir) = folder() else {
        return;
    };
    let _ = std::fs::create_dir_all(dir);
    for (name, text) in BUILT_IN {
        if season::theme_unlocked(name).is_some() {
            continue;
        }
        if let Some(p) = path(name).filter(|p| !p.exists()) {
            let _ = std::fs::write(p, text);
        }
    }
}

fn read(name: &str) -> Option<String> {
    // Chủ đề mùa gắn cứng trong exe, không đọc file ngoài.
    if season::theme_unlocked(name).is_some() {
        return built_in(name).map(String::from);
    }
    path(name)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .or_else(|| built_in(name).map(String::from))
}

fn chosen() -> String {
    let saved = beside_exe("roblox-hub-theme.txt")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let name = saved.trim_start_matches('\u{feff}').trim();
    // Hết mùa thì dùng chủ đề hệ thống; lựa chọn vẫn lưu, năm sau đúng mùa lại dùng.
    if name.is_empty() || season::theme_unlocked(name) == Some(false) { "system".into() } else { name.to_string() }
}

/// Đọc lại nếu tên chủ đề, chế độ của Windows hoặc file đã đổi. true = màu có thể đã đổi.
pub fn reload() -> bool {
    let name = chosen();
    let light = system_is_light();
    // Chọn "theo hệ thống" thì đến mùa nào dùng chủ đề mùa đó.
    let effective = match season::theme_name() {
        Some(seasonal) if name.eq_ignore_ascii_case("system") => seasonal.to_string(),
        _ => name.clone(),
    };
    let modified = |n: &str| path(n).and_then(|p| p.metadata().ok()?.modified().ok());
    // Chỉ xem giờ sửa file; chưa đổi gì thì khỏi đọc nội dung.
    let unchanged = STAMP.with(|s| {
        s.borrow().as_ref().is_some_and(|(name, was_light, time, target, target_time)| {
            *name == effective
                && *was_light == light
                && *time == modified(&effective)
                && *target_time == target.as_deref().and_then(modified)
        })
    });
    if unchanged {
        return false;
    }
    let first = read(&effective);
    let target = first.as_deref().and_then(|t| redirect(t, light)).map(String::from);
    let stamp = (
        effective.clone(),
        light,
        modified(&effective),
        target.clone(),
        target.as_deref().and_then(modified),
    );
    STAMP.with(|s| *s.borrow_mut() = Some(stamp));
    let used = target.unwrap_or(effective);
    let text = read(&used).unwrap_or_else(|| {
        log_event(&format!("Không đọc được theme/{used}.theme, dùng tạm chủ đề theo hệ thống"));
        built_in(if light { "light" } else { "dark" }).unwrap_or_default().to_string()
    });
    let (colors, dark, bad) = parse(&text);
    if !bad.is_empty() {
        log_event(&format!("theme/{used}.theme: màu viết sai ở {}", bad.join(", ")));
    }
    COLORS.set(colors);
    DARK.set(dark);
    NAME.with(|n| *n.borrow_mut() = name);
    true
}

pub fn load() {
    write_missing();
    reload();
}

pub fn choose(name: &str) {
    if let Some(p) = beside_exe("roblox-hub-theme.txt") {
        let _ = std::fs::write(p, name);
    }
    reload();
}

/// Vị trí cố định ở đầu menu; chủ đề khác xếp sau.
fn rank(name: &str) -> usize {
    const TOP: [&str; 5] = ["system", "light", "dark", "oneDark", "tokyoNight"];
    TOP.iter().position(|t| t.eq_ignore_ascii_case(name)).unwrap_or(TOP.len())
}

/// Tên hiện trong menu của một chủ đề; chỉ đọc đúng file đó.
pub fn title(name: &str) -> String {
    read(name)
        .and_then(|t| value(&t, "ten").map(String::from))
        .unwrap_or_else(|| name.to_string())
}

/// (tên file, tên hiện trong menu) của mọi chủ đề đang có.
pub fn list() -> Vec<(String, String)> {
    write_missing();
    let mut names: Vec<String> = folder()
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("theme")))
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    // Bỏ file chủ đề mùa còn sót trên đĩa, rồi chỉ thêm chủ đề đang đúng mùa.
    names.retain(|n| season::theme_unlocked(n).is_none());
    names.extend(BUILT_IN.iter().filter(|b| season::theme_unlocked(b.0) == Some(true)).map(|b| b.0.to_string()));
    // Năm chủ đề quen đứng đầu, còn lại theo ngày file được tạo trong thư mục.
    names.sort_by_cached_key(|n| {
        let created = path(n).and_then(|p| {
            let meta = p.metadata().ok()?;
            meta.created().or_else(|_| meta.modified()).ok()
        });
        (rank(n), created, n.to_lowercase())
    });
    names
        .into_iter()
        .map(|n| {
            let title = read(&n).and_then(|t| value(&t, "ten").map(String::from));
            (n.clone(), title.unwrap_or(n))
        })
        .collect()
}
