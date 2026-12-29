//! Hiệu ứng mùa lễ: Noel có tuyết và dây đèn, Tết có hoa đào, hoa mai, lì xì, pháo hoa và dây đèn lồng,
//! Hè có bong bóng nước, lá dừa, vỏ sò và dây cờ.
//! Không tạo cửa sổ riêng cho bông tuyết
//! (nhiều cửa sổ chuyển động làm khựng cả chuột). Mỗi cửa sổ, nút của hub cất một bản hình sạch
//! khi vẽ; mỗi nhịp chỉ chép lại vài ô nhỏ từ bản đó rồi phủ bông tuyết lên. Ô game không cất.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::UI::WindowsAndMessaging as wm;

use super::season::{self, Season};
use super::{C, c_bg, fill, ini_get, ini_set, labels, mix, scale_of, theme, ui};

const COUNT: usize = 45;
const TICK_MS: u32 = 40;
/// Số nhịp giữa hai lần đèn đổi sáng.
const BLINK: u32 = 15;
/// Pháo hoa: số chùm, số tia mỗi chùm, số nhịp giữa hai lần nổ của một chùm và số nhịp một lần nổ.
const BURSTS: usize = 3;
const SPARKS: usize = 16;
const PERIOD: u32 = 150;
const LIFE: u32 = 36;
/// Chỗ cất hạt đang ẩn, ngoài mọi cửa sổ.
const HIDDEN: f32 = -1000.0;

struct Flake {
    bitmap: gdi::HBITMAP,
    size: i32,
    x: f32,
    y: f32,
    /// Độ đục khi vẽ, tia pháo hoa mờ dần.
    alpha: u8,
}

#[derive(Default)]
struct Scene {
    dark: bool,
    season: Season,
    flakes: Vec<Flake>,
    tick: u32,
    layers: HashMap<isize, Layer>,
}

/// Bản hình sạch (chưa có tuyết) của một cửa sổ.
struct Layer {
    bitmap: gdi::HBITMAP,
    w: i32,
    h: i32,
    /// Chỗ từng bông đang nằm trên cửa sổ này, để xóa đúng cả khi cửa sổ vừa bị kéo đi.
    drawn: Vec<RECT>,
}

impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            let _ = gdi::DeleteObject(self.bitmap);
        }
    }
}

thread_local! {
    static SCENE: RefCell<Scene> = RefCell::new(Scene::default());
    static MAIN: Cell<isize> = const { Cell::new(0) };
    static SNOW_ON: Cell<bool> = const { Cell::new(true) };
    static LIGHTS_ON: Cell<bool> = const { Cell::new(true) };
    static SEASON: Cell<Season> = const { Cell::new(Season::Normal) };
    static GREETING: Cell<Option<u32>> = const { Cell::new(None) };
}

/// Mùa này có hiệu ứng hay không.
fn festive() -> bool {
    SEASON.get() != Season::Normal
}

fn tet() -> bool {
    SEASON.get() == Season::Tet
}

fn summer() -> bool {
    SEASON.get() == Season::Summer
}

/// Hè, Trung Thu, Halloween: hạt đông (bong bóng, đom đóm, lá khô); còn lại là vật riêng.
fn bubble(i: usize) -> bool {
    !matches!(i % 9, 1 | 4)
}

/// Tên, mô tả hai công tắc theo mùa. Các mùa dùng chung trạng thái bật/tắt.
pub fn snow_name() -> &'static str {
    match SEASON.get() {
        Season::Tet => "Hoa, lì xì, bánh chưng, pháo hoa",
        Season::Summer => "Bong bóng, lá dừa và vỏ sò",
        Season::MidAutumn => "Đom đóm, lá vàng và bánh trung thu",
        Season::Halloween => "Dơi, bí ngô và lá khô",
        _ => "Tuyết rơi",
    }
}

pub fn lights_name() -> &'static str {
    match SEASON.get() {
        Season::Tet => "Dây đèn lồng",
        Season::Summer => "Dây cờ mùa hè",
        Season::MidAutumn => "Đèn ông sao",
        Season::Halloween => "Dây đèn bí ngô",
        _ => "Dây đèn Noel",
    }
}

pub fn snow_enabled() -> bool {
    SNOW_ON.get()
}

/// Mùa đang hiển thị.
pub fn season() -> Season {
    SEASON.get()
}

pub fn main_window() -> HWND {
    HWND(MAIN.get() as *mut c_void)
}

pub fn lights_enabled() -> bool {
    LIGHTS_ON.get()
}

pub fn toggle_snow() {
    flip(&SNOW_ON, "tuyet");
}

pub fn toggle_lights() {
    flip(&LIGHTS_ON, "den_noel");
}

fn flip(flag: &'static std::thread::LocalKey<Cell<bool>>, key: &str) {
    let on = !flag.get();
    flag.set(on);
    ini_set(key, if on { "1" } else { "0" });
    repaint();
}

fn repaint() {
    let old: Vec<isize> = SCENE.with(|s| s.try_borrow_mut().map(|mut s| s.layers.drain().map(|l| l.0).collect()).unwrap_or_default());
    unsafe {
        for raw in old {
            let _ = gdi::InvalidateRect(HWND(raw as *mut c_void), None, false);
        }
        let flags = gdi::RDW_INVALIDATE | gdi::RDW_ALLCHILDREN;
        let _ = gdi::RedrawWindow(HWND(MAIN.get() as *mut c_void), None, None, flags);
    }
}

pub fn start(main: HWND) {
    MAIN.set(main.0 as isize);
    SNOW_ON.set(ini_get("tuyet").as_deref() != Some("0"));
    LIGHTS_ON.set(ini_get("den_noel").as_deref() != Some("0"));
    SEASON.set(season::now());
    ui::set_window_icon(super::gpui_vo::vo());
    unsafe {
        wm::SetTimer(HWND::default(), 0, TICK_MS, Some(tick));
    }
}

/// Số "ngẫu nhiên" 0..1 cố định theo i, đủ để rải bông tuyết.
fn random(i: usize, salt: u32) -> f32 {
    let mut v = (i as u32 + 1).wrapping_mul(2654435761) ^ salt.wrapping_mul(40503);
    v ^= v >> 15;
    v = v.wrapping_mul(2246822519);
    (v >> 8) as f32 / (1u32 << 24) as f32
}

/// Cả vùng trong cửa sổ chính.
fn area(main: HWND) -> RECT {
    let mut rc = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(main, &mut rc);
    }
    rc
}

/// Mép dưới của thanh trên, nơi treo đèn.
fn bar(s: f32) -> i32 {
    (labels::size("/thanh_tren/cao") * s) as i32
}

/// Tạo bông tuyết khi cần, làm lại khi chủ đề đổi giữa sáng và tối.
fn prepare(scene: &mut Scene, main: HWND, s: f32) {
    let dark = theme::dark();
    if !scene.flakes.is_empty() && scene.dark == dark && scene.season == SEASON.get() {
        return;
    }
    for flake in scene.flakes.drain(..) {
        unsafe {
            let _ = gdi::DeleteObject(flake.bitmap);
        }
    }
    scene.dark = dark;
    scene.season = SEASON.get();
    let rc = area(main);
    // Trung Thu nhiều hạt hơn vì đom đóm nhỏ và chớp tắt.
    let count = if SEASON.get() == Season::MidAutumn { 72 } else { COUNT };
    scene.flakes = (0..count)
        .filter_map(|i| {
            // Cứ 5 bông thì 1 bông to có sáu cánh, còn lại là chấm mờ.
            let base = if i % 5 == 0 { 11.0 + 4.0 * random(i, 1) } else { 3.0 + 4.0 * random(i, 1) };
            let mut size = (base * s) as i32;
            // Cứ 9 cái thì có 1 bao lì xì.
            let season = SEASON.get();
            let bitmap = if matches!(season, Season::MidAutumn | Season::Halloween) {
                let autumn = season == Season::MidAutumn;
                let tilt = (random(i, 4) - 0.5) * 1.6;
                let base = match (i % 9, autumn) {
                    (1, false) => 26.0, // dơi
                    (1, true) => 15.0,  // lá vàng
                    (4, _) => 17.0,     // bánh trung thu, bí ngô
                    (0, true) => 22.0,  // đèn trời
                    (_, true) => 11.0,  // đom đóm
                    (_, false) => 10.0, // lá khô
                };
                size = ((base + 4.0 * random(i, 1)) * s) as i32;
                bitmap_from(size, |x, y| {
                    let mid = size as f32 / 2.0;
                    let (x, y) = ((x - mid) / mid, (y - mid) / mid);
                    match (i % 9, autumn) {
                        (0, true) => lantern_pixel(x, y, mid),
                        (4, true) => cake_pixel(x, y, mid),
                        (4, false) => pumpkin_pixel(x, y, mid),
                        (1, false) => bat_pixel(x, y, mid),
                        (1, true) => leaf_pixel(x, y, tilt, mid, (235.0, 180.0, 40.0)),
                        (_, true) => {
                            // Lõi sáng, quầng mờ xung quanh.
                            let far = x.hypot(y);
                            let core = if far < 0.35 { 1.0 } else { (1.0 - far).max(0.0) * 0.9 };
                            (255.0, 230.0, 90.0, core)
                        }
                        (_, false) => leaf_pixel(x, y, tilt, mid, (185.0, 105.0, 45.0)),
                    }
                })?
            } else if summer() {
                let tilt = (random(i, 4) - 0.5) * 1.2;
                let base = match i % 9 {
                    1 => 18.0, // lá dừa
                    4 => 15.0, // vỏ sò
                    _ => 6.0,
                };
                size = ((base + if bubble(i) { 9.0 } else { 4.0 } * random(i, 1)) * s) as i32;
                bitmap_from(size, |x, y| {
                    let mid = size as f32 / 2.0;
                    let (x, y) = ((x - mid) / mid, (y - mid) / mid);
                    match i % 9 {
                        1 => leaf_pixel(x, y, tilt, mid, (45.0, 165.0, 80.0)),
                        4 => shell_pixel(x, y, tilt, mid),
                        _ => bubble_pixel(x, y, dark, mid),
                    }
                })?
            } else if tet() && i % 9 == 7 {
                size = ((21.0 + 5.0 * random(i, 1)) * s) as i32;
                let tilt = (random(i, 4) - 0.5) * 0.9;
                bitmap_from(size, |x, y| {
                    let mid = size as f32 / 2.0;
                    chung_pixel((x - mid) / mid, (y - mid) / mid, tilt, mid)
                })?
            } else if tet() && i % 9 == 4 {
                size = ((20.0 + 5.0 * random(i, 1)) * s) as i32;
                let tilt = (random(i, 4) - 0.5) * 0.9;
                bitmap_from(size, |x, y| envelope_pixel(x, y, tilt, size as f32))?
            } else if tet() {
                // Cứ 4 cái thì 1 bông đủ năm cánh, còn lại là cánh rời. Đào và mai xen kẽ.
                let flower = i % 4 == 0;
                let base = if flower { 12.0 + 4.0 * random(i, 1) } else { 6.0 + 3.0 * random(i, 1) };
                size = (base * s) as i32;
                let angle = random(i, 4) * std::f32::consts::TAU;
                let mai = if flower { i % 8 == 0 } else { i % 2 == 1 };
                bitmap_from(size, |x, y| petal_pixel(x, y, flower, mai, angle, dark, size as f32))?
            } else {
                flake_bitmap(size, i % 5 == 0, dark)?
            };
            Some(Flake {
                bitmap,
                size,
                x: random(i, 2) * rc.right as f32,
                y: random(i, 3) * rc.bottom as f32,
                alpha: 255,
            })
        })
        .collect();
    if tet() {
        // Tia pháo hoa nằm sau các hạt rơi, mỗi chùm một màu.
        const COLORS: [(f32, f32, f32); BURSTS] = [(255.0, 200.0, 40.0), (255.0, 70.0, 70.0), (60.0, 200.0, 120.0)];
        let size = (7.0 * s) as i32;
        for k in 0..BURSTS * SPARKS {
            let (r, g, b) = COLORS[k / SPARKS];
            let mid = size as f32 / 2.0;
            let dot = bitmap_from(size, |x, y| (r, g, b, ((1.0 - (x - mid).hypot(y - mid) / mid) * 2.0).clamp(0.0, 1.0)));
            if let Some(bitmap) = dot {
                scene.flakes.push(Flake { bitmap, size, x: HIDDEN, y: HIDDEN, alpha: 255 });
            }
        }
    }
}

/// Vị trí tia thứ `k` ở nhịp `now`: (x, y, độ đục), None khi chùm của nó đang nghỉ.
fn spark(k: usize, now: u32, width: f32, height: f32, s: f32) -> Option<(f32, f32, u8)> {
    let burst = k / SPARKS;
    // Ba chùm nổ lệch nhau.
    let time = now.wrapping_add(burst as u32 * PERIOD / BURSTS as u32);
    let age = time % PERIOD;
    if age >= LIFE {
        return None;
    }
    let round = (time / PERIOD) as usize;
    let seed = round.wrapping_mul(BURSTS).wrapping_add(burst);
    let (cx, cy) = (width * (0.1 + 0.8 * random(seed, 5)), height * (0.15 + 0.45 * random(seed, 6)));
    let t = age as f32 / LIFE as f32;
    // Bung nhanh rồi chậm dần, sau đó rơi nhẹ xuống.
    let spread = (1.0 - (1.0 - t) * (1.0 - t)) * 90.0 * s;
    let angle = (k % SPARKS) as f32 / SPARKS as f32 * std::f32::consts::TAU;
    // Xen kẽ tia dài và tia ngắn để chùm không thành một vòng tròn.
    let reach = if k % 2 == 0 { spread } else { spread * 0.6 };
    let alpha = ((1.0 - t * t) * 255.0) as u8;
    Some((cx + angle.cos() * reach, cy + angle.sin() * reach + t * t * 30.0 * s, alpha))
}

/// Bánh chưng: hình vuông lá dong xanh, buộc lạt vàng mỗi chiều hai sợi.
fn chung_pixel(x: f32, y: f32, tilt: f32, mid: f32) -> (f32, f32, f32, f32) {
    let (sin, cos) = tilt.sin_cos();
    let (u, v) = (x * cos + y * sin, y * cos - x * sin);
    let alpha = ((0.72 - u.abs().max(v.abs())) * mid + 0.5).clamp(0.0, 1.0);
    let tie = (u.abs() - 0.24).abs() < 0.07 || (v.abs() - 0.24).abs() < 0.07;
    let (r, g, b) = if tie {
        (245.0, 222.0, 140.0)
    } else if u.abs().max(v.abs()) > 0.6 || ((u + v) * 4.0).rem_euclid(1.0) < 0.18 {
        (40.0, 115.0, 45.0) // mép gói và gân lá
    } else {
        (75.0, 165.0, 60.0)
    };
    (r, g, b, alpha)
}

/// Bao lì xì: thân đỏ, nắp đỏ sẫm viền vàng, đồng xu vàng ở giữa. x, y là điểm ảnh.
fn envelope_pixel(x: f32, y: f32, tilt: f32, size: f32) -> (f32, f32, f32, f32) {
    let mid = size / 2.0;
    let (x, y) = ((x - mid) / mid, (y - mid) / mid);
    let (sin, cos) = tilt.sin_cos();
    let (u, v) = (x * cos + y * sin, y * cos - x * sin);
    let alpha = ((0.56 - u.abs()).min(0.82 - v.abs()) * mid + 0.5).clamp(0.0, 1.0);
    let flap = -0.32 - u * u * 0.9;
    let (r, g, b) = if u.hypot(v - flap) < 0.2 || (v - flap).abs() < 0.07 {
        (255.0, 205.0, 70.0)
    } else if v < flap {
        (175.0, 20.0, 30.0)
    } else {
        (225.0, 35.0, 40.0)
    };
    (r, g, b, alpha)
}

/// Bong bóng nước: viền tròn mảnh, ruột gần trong suốt, một đốm sáng phía trên bên trái.
/// x, y từ -1 đến 1 tính từ tâm, `mid` là nửa cạnh tính bằng điểm ảnh.
fn bubble_pixel(x: f32, y: f32, dark: bool, mid: f32) -> (f32, f32, f32, f32) {
    let far = x.hypot(y);
    let inside = ((1.0 - far) * mid).clamp(0.0, 1.0);
    if (x + 0.32).hypot(y + 0.36) < 0.2 {
        return (255.0, 255.0, 255.0, 0.95 * inside);
    }
    let (r, g, b) = if dark { (140.0, 215.0, 255.0) } else { (30.0, 135.0, 205.0) };
    let rim = (far * far * far).clamp(0.0, 1.0) * 0.8 + 0.08;
    (r, g, b, rim * inside)
}

/// Lá: phiến dài nhọn hai đầu, mép xẻ răng cưa, gân giữa màu nhạt.
fn leaf_pixel(x: f32, y: f32, tilt: f32, mid: f32, color: (f32, f32, f32)) -> (f32, f32, f32, f32) {
    let (sin, cos) = (tilt + 0.6).sin_cos();
    let (u, v) = (x * cos + y * sin, y * cos - x * sin);
    let notch = 0.65 + 0.35 * ((u + v.abs()) * 3.5).rem_euclid(1.0);
    let half = 0.42 * (1.0 - u * u).max(0.0) * notch;
    let alpha = ((half - v.abs()) * mid + 0.5).clamp(0.0, 1.0);
    if v.abs() < 0.06 {
        (190.0, 220.0, 100.0, alpha)
    } else {
        (color.0, color.1, color.2, alpha)
    }
}

/// Vỏ sò hình quạt, có các khía tỏa ra từ bản lề phía dưới.
fn shell_pixel(x: f32, y: f32, tilt: f32, mid: f32) -> (f32, f32, f32, f32) {
    let (sin, cos) = (tilt * 0.5).sin_cos();
    let (u, v) = (x * cos + y * sin, y * cos - x * sin);
    // Tọa độ cực quanh bản lề.
    let (far, angle) = (u.hypot(0.65 - v), u.atan2(0.65 - v));
    let edge = 1.25 + 0.1 * (angle * 9.0).cos().abs();
    let fan = ((edge - far).min((1.15 - angle.abs()) * far) * mid + 0.5).clamp(0.0, 1.0);
    let hinge = ((0.32 - u.abs()).min(0.14 - (v - 0.65).abs()) * mid + 0.5).clamp(0.0, 1.0);
    let groove = (angle * 4.5).sin().abs() < 0.22 && far > 0.3;
    let (r, g, b) = if groove { (225.0, 120.0, 95.0) } else { (255.0, 180.0, 145.0) };
    (r, g, b, fan.max(hinge))
}

/// Đèn trời: thân giấy cam đỏ phình ở trên, miệng vàng ở đáy.
fn lantern_pixel(x: f32, y: f32, mid: f32) -> (f32, f32, f32, f32) {
    let half = 0.68 - 0.22 * (y + 0.3).max(0.0) - 0.5 * (-y - 0.45).max(0.0);
    let alpha = ((half - x.abs()).min(0.88 - y.abs()) * mid + 0.5).clamp(0.0, 1.0);
    let (r, g, b) = if y > 0.62 {
        (255.0, 225.0, 100.0)
    } else {
        let glow = (y + 0.9) * 0.5;
        (245.0, 80.0 + 100.0 * glow, 35.0)
    };
    (r, g, b, alpha)
}

/// Bánh trung thu: mép lượn sóng, vòng và hoa văn in nổi.
fn cake_pixel(x: f32, y: f32, mid: f32) -> (f32, f32, f32, f32) {
    let (far, angle) = (x.hypot(y), y.atan2(x));
    let alpha = ((0.86 + 0.1 * (angle * 5.0).cos().abs() - far) * mid + 0.5).clamp(0.0, 1.0);
    let print = (far - 0.6).abs() < 0.08 || (far < 0.4 && (angle * 2.0).cos().abs() > 0.9);
    let (r, g, b) = if print { (150.0, 80.0, 20.0) } else { (222.0, 145.0, 45.0) };
    (r, g, b, alpha)
}

/// Bí ngô mặt cười: thân cam có múi, cuống xanh.
fn pumpkin_pixel(x: f32, y: f32, mid: f32) -> (f32, f32, f32, f32) {
    let body = (1.0 - (x / 0.95).hypot((y - 0.12) / 0.75)) * 0.7;
    let stem = (0.13 - x.abs()).min(0.25 - (y + 0.68).abs());
    let alpha = (body.max(stem) * mid + 0.5).clamp(0.0, 1.0);
    let eye = (x.abs() - 0.35).abs() < 0.14 - (y - 0.02) && y > -0.14 && y < 0.02;
    let mouth = x.abs() < 0.5 && (y - 0.45 + x * x * 0.7).abs() < 0.09;
    let (r, g, b) = if body <= 0.0 {
        (80.0, 150.0, 60.0)
    } else if eye || mouth {
        (60.0, 20.0, 0.0)
    } else if (x.abs() - 0.5).abs() < 0.05 {
        (210.0, 95.0, 10.0)
    } else {
        (255.0, 135.0, 25.0)
    };
    (r, g, b, alpha)
}

/// Dơi: hai cánh mép dưới lượn sóng, đầu có tai.
fn bat_pixel(x: f32, y: f32, mid: f32) -> (f32, f32, f32, f32) {
    let u = x.abs();
    let top = -0.35 + 0.25 * (u * 3.0).sin().abs() * u;
    let bottom = 0.05 + 0.3 * (u * 7.5).sin().abs() * (1.0 - u * 0.5);
    let wing = (y - top).min(bottom - y).min(0.98 - u);
    let head = 0.24 - x.hypot(y + 0.12);
    let ear = (0.08 - (u - 0.13).abs()).min(y + 0.5).min(-0.2 - y);
    let alpha = (wing.max(head).max(ear) * mid + 0.5).clamp(0.0, 1.0);
    (155.0, 105.0, 215.0, alpha)
}

/// Treo đồ trang trí theo một sợi dây: đèn ông sao (Trung Thu) hoặc bí ngô (Halloween).
unsafe fn hanging(hdc: gdi::HDC, top: i32, width: i32, s: f32, tick: u32) {
    let px = |v: f32| (v * s) as i32;
    let step = px(52.0).max(1);
    let star = SEASON.get() == Season::MidAutumn;
    let rgb = |v: u32| windows::Win32::Foundation::COLORREF(v); // 0x00BBGGRR
    unsafe {
        let pen = gdi::CreatePen(gdi::PS_SOLID, px(1.0).max(1), theme::get(C::ChuPhu));
        let old = gdi::SelectObject(hdc, pen);
        let _ = gdi::MoveToEx(hdc, 0, top + px(1.0), None);
        let _ = gdi::LineTo(hdc, width, top + px(1.0));
        for i in 0..width / step + 1 {
            let mid = i * step + step / 2;
            let dim = (i as u32 + tick / BLINK) % 2 == 0;
            let color = if star && i % 2 == 0 { rgb(0x3030E8) } else if star { rgb(0x30CCFF) } else { rgb(0x1E86FF) };
            let color = if dim { mix(color, c_bg(), 30) } else { color };
            if star {
                let brush = gdi::CreateSolidBrush(color);
                let before = gdi::SelectObject(hdc, brush);
                let points: [POINT; 10] = std::array::from_fn(|k| {
                    let (sin, cos) = (k as f32 * 36.0).to_radians().sin_cos();
                    let far = if k % 2 == 0 { 7.5 } else { 3.2 };
                    POINT { x: mid + px(sin * far), y: top + px(8.5 - cos * far) }
                });
                let _ = gdi::Polygon(hdc, &points);
                gdi::SelectObject(hdc, before);
                let _ = gdi::DeleteObject(brush);
            } else {
                let part = |left: f32, from: f32, w: f32, h: f32, round: f32, color| {
                    let r = RECT { left: mid + px(left), top: top + px(from), right: mid + px(left + w), bottom: top + px(from + h) };
                    ui::round_box(hdc, &r, px(round), color, color);
                };
                part(-1.0, 1.0, 2.0, 4.0, 0.0, rgb(0x3C9650)); // cuống
                part(-7.0, 4.0, 14.0, 11.0, 10.0, color); // quả
                part(-4.0, 7.0, 2.0, 2.0, 0.0, rgb(0x00143C)); // mắt
                part(2.0, 7.0, 2.0, 2.0, 0.0, rgb(0x00143C));
                part(-3.0, 11.0, 6.0, 1.5, 0.0, rgb(0x00143C)); // miệng
            }
        }
        gdi::SelectObject(hdc, old);
        let _ = gdi::DeleteObject(pen);
    }
}

/// Dây cờ tam giác nhiều màu. Cao không quá 16px như dây đèn.
unsafe fn flags(hdc: gdi::HDC, top: i32, width: i32, s: f32, _: u32) {
    const COLORS: [u32; 4] = [0x6B6BFF, 0x3DD5FF, 0xE0C030, 0x70C850]; // COLORREF: 0x00BBGGRR
    let px = |v: f32| (v * s) as i32;
    let step = px(24.0).max(1);
    unsafe {
        let pen = gdi::CreatePen(gdi::PS_SOLID, px(1.0).max(1), theme::get(C::ChuPhu));
        let old_pen = gdi::SelectObject(hdc, pen);
        for i in 0..width / step + 1 {
            let x = i * step;
            let brush = gdi::CreateSolidBrush(windows::Win32::Foundation::COLORREF(COLORS[i as usize % COLORS.len()]));
            let old_brush = gdi::SelectObject(hdc, brush);
            let old = gdi::SelectObject(hdc, gdi::GetStockObject(gdi::NULL_PEN));
            let corners = [
                POINT { x: x + px(3.0), y: top + px(1.0) },
                POINT { x: x + step - px(2.0), y: top + px(1.0) },
                POINT { x: x + step / 2, y: top + px(15.0) },
            ];
            let _ = gdi::Polygon(hdc, &corners);
            gdi::SelectObject(hdc, old);
            gdi::SelectObject(hdc, old_brush);
            let _ = gdi::DeleteObject(brush);
        }
        let _ = gdi::MoveToEx(hdc, 0, top + px(1.0), None);
        let _ = gdi::LineTo(hdc, width, top + px(1.0));
        gdi::SelectObject(hdc, old_pen);
        let _ = gdi::DeleteObject(pen);
    }
}

fn flake_bitmap(size: i32, crystal: bool, dark: bool) -> Option<gdi::HBITMAP> {
    // Nền sáng thì bông màu xanh nhạt, trắng sẽ không thấy.
    let (r, g, b) = if dark { (255.0, 255.0, 255.0) } else { (125.0, 165.0, 210.0) };
    let mid = size as f32 / 2.0;
    bitmap_from(size, |x, y| {
        let p = (x, y);
        let alpha = if crystal {
            let near = (0..6)
                .map(|k| {
                    let (sin, cos) = (k as f32 * 60.0).to_radians().sin_cos();
                    ui::distance(p, (mid, mid), (mid + (mid - 1.0) * cos, mid + (mid - 1.0) * sin))
                })
                .fold(f32::MAX, f32::min);
            (size as f32 / 14.0 + 0.5 - near).clamp(0.0, 1.0) * 0.8
        } else {
            (1.0 - (p.0 - mid).hypot(p.1 - mid) / mid).clamp(0.0, 0.5) * 1.7
        };
        (r, g, b, alpha)
    })
}

/// Màu và độ trong tại một điểm của bông hoa (hoặc cánh rời). x, y từ -1 đến 1 tính từ tâm.
fn petal(x: f32, y: f32, flower: bool, mai: bool, angle: f32, dark: bool) -> (f32, f32, f32, f32) {
    // Mai vàng, đào hồng. Nền sáng thì đậm hơn để còn thấy.
    let (r, g, b) = match (mai, dark) {
        (true, true) => (255.0, 208.0, 40.0),
        (true, false) => (235.0, 170.0, 0.0),
        (false, true) => (255.0, 140.0, 175.0),
        (false, false) => (230.0, 85.0, 135.0),
    };
    let soft = |edge: f32| (edge * 8.0).clamp(0.0, 1.0);
    if flower {
        let far = x.hypot(y);
        if far < 0.24 {
            // Nhụy.
            return if mai { (215.0, 90.0, 0.0, 1.0) } else { (255.0, 215.0, 90.0, 1.0) };
        }
        let edge = 0.56 + 0.42 * ((y.atan2(x) + angle) * 2.5).cos().abs().sqrt();
        // Gần nhụy nhạt hơn một chút.
        let pale = (1.0 - far).clamp(0.0, 1.0) * 0.35;
        let part = |c: f32| c + (255.0 - c) * pale;
        (part(r), part(g), part(b), soft(edge - far))
    } else {
        // Cánh rời: hình bầu dục nằm nghiêng.
        let (sin, cos) = angle.sin_cos();
        let (u, v) = (x * cos + y * sin, y * cos - x * sin);
        (r, g, b, soft(1.0 - u.hypot(v * 1.7)) * 0.9)
    }
}

fn petal_pixel(x: f32, y: f32, flower: bool, mai: bool, angle: f32, dark: bool, size: f32) -> (f32, f32, f32, f32) {
    let mid = size / 2.0;
    petal((x - mid) / mid, (y - mid) / mid, flower, mai, angle, dark)
}

/// Bitmap vuông có độ trong; `pixel` trả (đỏ, lục, lam, độ đục) tại tâm từng điểm ảnh.
fn bitmap_from(size: i32, pixel: impl Fn(f32, f32) -> (f32, f32, f32, f32)) -> Option<gdi::HBITMAP> {
    let info = gdi::BITMAPINFO {
        bmiHeader: gdi::BITMAPINFOHEADER {
            biSize: std::mem::size_of::<gdi::BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let mut bits: *mut c_void = std::ptr::null_mut();
        let dib = gdi::CreateDIBSection(None, &info, gdi::DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        for (i, out) in pixels.iter_mut().enumerate() {
            let (r, g, b, alpha) = pixel((i as i32 % size) as f32 + 0.5, (i as i32 / size) as f32 + 0.5);
            // AlphaBlend cần màu đã nhân sẵn với độ trong.
            let part = |c: f32| (c * alpha) as u32;
            *out = part(255.0) << 24 | part(r) << 16 | part(g) << 8 | part(b);
        }
        Some(dib)
    }
}

fn rect_of(f: &Flake) -> RECT {
    let (left, top) = (f.x as i32, f.y as i32);
    RECT { left, top, right: left + f.size, bottom: top + f.size }
}

unsafe fn blend(hdc: gdi::HDC, source: gdi::HDC, f: &Flake, x: i32, y: i32) {
    let how = gdi::BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: f.alpha, AlphaFormat: 1 };
    unsafe {
        let old = gdi::SelectObject(source, f.bitmap);
        let _ = gdi::GdiAlphaBlend(hdc, x, y, f.size, f.size, source, 0, 0, f.size, f.size, how);
        gdi::SelectObject(source, old);
    }
}

/// Dây đèn: dây võng và bóng nhiều màu, chớp xen kẽ.
unsafe fn lights(hdc: gdi::HDC, top: i32, width: i32, s: f32, tick: u32) {
    const COLORS: [u32; 4] = [0x5F5AFF, 0x66D1FF, 0x8AC34C, 0xFFA95A]; // COLORREF: 0x00BBGGRR
    let px = |v: f32| (v * s) as i32;
    let step = px(36.0).max(1);
    unsafe {
        let pen = gdi::CreatePen(gdi::PS_SOLID, px(1.0).max(1), theme::get(C::ChuPhu));
        let old = gdi::SelectObject(hdc, pen);
        for i in 0..width / step + 1 {
            let x = i * step;
            let _ = gdi::MoveToEx(hdc, x, top, None);
            let _ = gdi::LineTo(hdc, x + step / 2, top + px(3.0));
            let _ = gdi::LineTo(hdc, x + step, top);
            let mut color = windows::Win32::Foundation::COLORREF(COLORS[i as usize % COLORS.len()]);
            if (i as u32 + tick / BLINK) % 2 == 0 {
                color = mix(color, c_bg(), 45);
            }
            let left = x + step / 2 - px(3.0);
            let bulb = RECT { left, top: top + px(3.0), right: left + px(6.0), bottom: top + px(11.0) };
            ui::round_box(hdc, &bulb, px(6.0), color, color);
        }
        gdi::SelectObject(hdc, old);
        let _ = gdi::DeleteObject(pen);
    }
}

/// Dây đèn lồng đỏ viền vàng, sáng tối xen kẽ. Cao không quá 16px để không đè lên ô game.
unsafe fn lanterns(hdc: gdi::HDC, top: i32, width: i32, s: f32, tick: u32) {
    let px = |v: f32| (v * s) as i32;
    let step = px(48.0).max(1);
    let rgb = |v: u32| windows::Win32::Foundation::COLORREF(v); // 0x00BBGGRR
    let (red, gold) = (rgb(0x2A26E0), rgb(0x2EC4FF));
    unsafe {
        let pen = gdi::CreatePen(gdi::PS_SOLID, px(1.0).max(1), theme::get(C::ChuPhu));
        let old = gdi::SelectObject(hdc, pen);
        for i in 0..width / step + 1 {
            let x = i * step;
            let _ = gdi::MoveToEx(hdc, x, top, None);
            let _ = gdi::LineTo(hdc, x + step / 2, top + px(2.0));
            let _ = gdi::LineTo(hdc, x + step, top);
            let body = if (i as u32 + tick / BLINK) % 2 == 0 { mix(red, c_bg(), 25) } else { red };
            let mid = x + step / 2;
            let part = |w: f32, from: f32, to: f32, round: f32, color| {
                let r = RECT { left: mid - px(w / 2.0), top: top + px(from), right: mid + px(w / 2.0), bottom: top + px(to) };
                ui::round_box(hdc, &r, px(round), color, color);
            };
            part(12.0, 3.0, 13.0, 10.0, body); // thân đèn
            part(6.0, 2.0, 4.0, 0.0, gold); // nắp trên
            part(6.0, 12.0, 14.0, 0.0, gold); // đế
            part(2.0, 14.0, 16.0, 0.0, gold); // tua
        }
        gdi::SelectObject(hdc, old);
        let _ = gdi::DeleteObject(pen);
    }
}

/// Dây đèn là một phần nền của cửa sổ chính, vẽ trước khi cất bản sạch.
pub fn paint_lights(main: HWND, hdc: gdi::HDC) {
    // Trăng rằm là phong cảnh nền, tắt cùng công tắc vật rơi.
    if SEASON.get() == Season::MidAutumn && SNOW_ON.get() {
        unsafe { moon(hdc, scale_of(main)) };
    }
    if !festive() || !LIGHTS_ON.get() {
        return;
    }
    let s = scale_of(main);
    let tick = SCENE.with(|c| c.try_borrow().map_or(0, |c| c.tick));
    let draw = match SEASON.get() {
        Season::Tet => lanterns,
        Season::Summer => flags,
        Season::MidAutumn | Season::Halloween => hanging,
        _ => lights,
    };
    unsafe { draw(hdc, bar(s), area(main).right, s, tick) };
}

/// Trăng rằm có quầng sáng và vài vết lõm, nằm góc trên bên trái, dưới dây đèn.
unsafe fn moon(hdc: gdi::HDC, s: f32) {
    let size = (170.0 * s) as i32;
    let mid = size as f32 / 2.0;
    let bitmap = bitmap_from(size, |x, y| {
        let (x, y) = ((x - mid) / mid, (y - mid) / mid);
        let far = x.hypot(y);
        const DISC: f32 = 0.62;
        if far > DISC + 0.02 {
            // Quầng sáng nhạt dần ra ngoài.
            let glow = ((1.0 - far) / (1.0 - DISC)).clamp(0.0, 1.0);
            return (255.0, 215.0, 110.0, glow * glow * 0.5);
        }
        // Các vết lõm: (tâm x, tâm y, bán kính).
        let dark = [(-0.2, -0.18, 0.17), (0.17, 0.08, 0.12), (-0.08, 0.27, 0.09), (0.26, -0.27, 0.07)]
            .iter()
            .any(|&(cx, cy, r)| (x - cx).hypot(y - cy) < r);
        let (r, g, b) = if dark { (240.0, 200.0, 105.0) } else { (255.0, 232.0, 150.0) };
        (r, g, b, 1.0)
    });
    let Some(bitmap) = bitmap else { return };
    let flake = Flake { bitmap, size, x: 0.0, y: 0.0, alpha: 255 };
    unsafe {
        let source = gdi::CreateCompatibleDC(hdc);
        blend(hdc, source, &flake, (20.0 * s) as i32, bar(s) + (14.0 * s) as i32);
        let _ = gdi::DeleteDC(source);
        let _ = gdi::DeleteObject(bitmap);
    }
}

/// Góc trên trái của `window`, tính theo tọa độ cửa sổ chính.
fn offset(window: HWND, main: HWND) -> (i32, i32) {
    let (mut a, mut b) = (POINT::default(), POINT::default());
    unsafe {
        let _ = gdi::ClientToScreen(window, &mut a);
        let _ = gdi::ClientToScreen(main, &mut b);
    }
    (a.x - b.x, a.y - b.y)
}

fn shift(r: RECT, x: i32, y: i32) -> RECT {
    RECT { left: r.left - x, top: r.top - y, right: r.right - x, bottom: r.bottom - y }
}

/// Gọi ngay trước khi chép bộ đệm của một cửa sổ lên màn hình: cất bản sạch rồi phủ tuyết.
pub fn layer(window: HWND, hdc: gdi::HDC, w: i32, h: i32) {
    if !festive() || !SNOW_ON.get() || w <= 0 || h <= 0 {
        return;
    }
    let main = HWND(MAIN.get() as *mut c_void);
    let (ox, oy) = offset(window, main);
    SCENE.with(|cell| {
        let Ok(mut scene) = cell.try_borrow_mut() else {
            return;
        };
        prepare(&mut scene, main, scale_of(main));
        unsafe {
            let source = gdi::CreateCompatibleDC(hdc);
            // Cửa sổ không đổi cỡ thì dùng lại bitmap cũ, khỏi tạo mới mỗi lần vẽ.
            let cu = scene.layers.remove(&(window.0 as isize)).filter(|l| l.w == w && l.h == h);
            let bitmap = match cu {
                Some(mut l) => {
                    // Lấy bitmap ra, để Drop của Layer không xóa mất nó.
                    std::mem::take(&mut l.bitmap)
                }
                None => gdi::CreateCompatibleBitmap(hdc, w, h),
            };
            let old = gdi::SelectObject(source, bitmap);
            let _ = gdi::BitBlt(source, 0, 0, w, h, hdc, 0, 0, gdi::SRCCOPY);
            gdi::SelectObject(source, old);
            let drawn = scene.flakes.iter().map(|f| shift(rect_of(f), ox, oy)).collect::<Vec<_>>();
            for (f, at) in scene.flakes.iter().zip(&drawn) {
                blend(hdc, source, f, at.left, at.top);
            }
            scene.layers.insert(window.0 as isize, Layer { bitmap, w, h, drawn });
            let _ = gdi::DeleteDC(source);
        }
    });
}

/// DC và bitmap nháp, tạo một lần cho mỗi cửa sổ ở mỗi nhịp thay vì cho từng bông.
struct Scratch {
    clean: gdi::HDC,
    memory: gdi::HDC,
    source: gdi::HDC,
    bitmap: gdi::HBITMAP,
    first: gdi::HGDIOBJ,
    w: i32,
    h: i32,
}

impl Scratch {
    unsafe fn new(screen: gdi::HDC) -> Self {
        unsafe {
            let memory = gdi::CreateCompatibleDC(screen);
            let bitmap = gdi::CreateCompatibleBitmap(screen, 64, 64);
            let first = gdi::SelectObject(memory, bitmap);
            Scratch {
                clean: gdi::CreateCompatibleDC(screen),
                memory,
                source: gdi::CreateCompatibleDC(screen),
                bitmap,
                first,
                w: 64,
                h: 64,
            }
        }
    }

    /// Nới bitmap nháp khi ô cần vẽ to hơn.
    unsafe fn fit(&mut self, screen: gdi::HDC, w: i32, h: i32) {
        if w <= self.w && h <= self.h {
            return;
        }
        (self.w, self.h) = (w.max(self.w), h.max(self.h));
        unsafe {
            let bitmap = gdi::CreateCompatibleBitmap(screen, self.w, self.h);
            gdi::SelectObject(self.memory, bitmap);
            let _ = gdi::DeleteObject(self.bitmap);
            self.bitmap = bitmap;
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        unsafe {
            gdi::SelectObject(self.memory, self.first);
            let _ = gdi::DeleteObject(self.bitmap);
            let _ = gdi::DeleteDC(self.source);
            let _ = gdi::DeleteDC(self.memory);
            let _ = gdi::DeleteDC(self.clean);
        }
    }
}

/// Chép ô `r` từ bản sạch, phủ bông tuyết (nếu có) rồi đưa lên cửa sổ, không nháy.
unsafe fn patch(screen: gdi::HDC, scratch: &mut Scratch, layer: &Layer, r: RECT, flake: Option<(&Flake, i32, i32)>) {
    let r = RECT { left: r.left.max(0), top: r.top.max(0), right: r.right.min(layer.w), bottom: r.bottom.min(layer.h) };
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    unsafe {
        scratch.fit(screen, w, h);
        let old_clean = gdi::SelectObject(scratch.clean, layer.bitmap);
        let _ = gdi::BitBlt(scratch.memory, 0, 0, w, h, scratch.clean, r.left, r.top, gdi::SRCCOPY);
        if let Some((f, x, y)) = flake {
            blend(scratch.memory, scratch.source, f, x - r.left, y - r.top);
        }
        let _ = gdi::BitBlt(screen, r.left, r.top, w, h, scratch.memory, 0, 0, gdi::SRCCOPY);
        gdi::SelectObject(scratch.clean, old_clean);
    }
}

thread_local! {
    /// Đứng yên tới lúc này.
    static HUSH: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

/// Người dùng đang lăn chuột: tạm dừng tuyết một lát.
pub fn hush() {
    HUSH.set(Some(std::time::Instant::now() + std::time::Duration::from_millis(500)));
}

unsafe extern "system" fn tick(_: HWND, _: u32, _: usize, _: u32) {
    // Đang kéo thẻ thì đứng yên một lúc, nhường luồng giao diện cho khối đang kéo.
    // Đang giữ chuột trái (tô chữ, kéo cửa sổ) cũng đứng yên.
    let held = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) } < 0;
    let start = std::time::Instant::now();
    if held || super::sidebar::dragging() || super::slotdrag::active() || HUSH.get().is_some_and(|t| start < t) {
        return;
    }
    super::do_lag::do_viec("hieu_ung_mua", nhip);
    // Nhịp vừa rồi nặng (máy đang bận) thì nghỉ bù, để tuyết không chiếm quá khoảng 1/10 thời gian.
    let spent = start.elapsed();
    if spent.as_millis() >= 8 {
        HUSH.set(Some(std::time::Instant::now() + spent * 9));
    }
}

fn nhip() {
    let main = HWND(MAIN.get() as *mut c_void);
    // Vài giây xem lịch một lần là đủ để tự bật tắt khi sang mùa.
    let now = SCENE.with(|c| {
        c.try_borrow_mut().map_or(1, |mut c| {
            c.tick = c.tick.wrapping_add(1);
            c.tick
        })
    });
    // Đến 20h đêm giao thừa hoặc hết mùng 3 thì vẽ lại để hiện hay ẩn lời chúc.
    if now % 128 == 0 && GREETING.replace(season::new_year()) != season::new_year() {
        unsafe {
            let _ = gdi::InvalidateRect(main, None, false);
        }
    }
    if now % 128 == 0 && SEASON.get() != season::now() {
        SEASON.set(season::now());
        // Sang mùa khi hub đang mở: đổi luôn logo, kể cả lúc đang ẩn dưới khay.
        ui::set_window_icon(super::gpui_vo::vo());
        super::tray::refresh_icon(super::gpui_vo::vo());
        repaint();
    }
    // Trước khi thoát sớm, để hình được ẩn khi hub thu nhỏ hay hết mùa.
    // Dò cửa sổ che hình góc khá tốn, 5 lần mỗi giây là đủ.
    if now % 5 == 0 {
        super::decor::sync_game_corners(super::gpui_vo::vo());
    }
    unsafe {
        if !festive() || !wm::IsWindowVisible(main).as_bool() || wm::IsIconic(super::gpui_vo::vo()).as_bool() {
            return;
        }
        // Đèn đổi sáng: cửa sổ chính chỉ cần vẽ lại dải dưới thanh trên.
        if LIGHTS_ON.get() && now % BLINK == 0 {
            let s = scale_of(main);
            let strip = RECT { top: bar(s), bottom: bar(s) + (17.0 * s) as i32, ..area(main) };
            let _ = gdi::InvalidateRect(main, Some(&strip), false);
        }
        if !SNOW_ON.get() {
            return;
        }
    }
    SCENE.with(|cell| {
        let Ok(mut scene) = cell.try_borrow_mut() else {
            return;
        };
        let s = scale_of(main);
        prepare(&mut scene, main, s);
        let bounds = area(main);
        let step = now as f32 * 0.04;
        let Scene { flakes, layers, .. } = &mut *scene;
        layers.retain(|&raw, _| unsafe { wm::IsWindow(HWND(raw as *mut c_void)).as_bool() });
        for (i, f) in flakes.iter_mut().enumerate() {
            if tet() && i >= COUNT {
                let (width, height) = (bounds.right as f32, bounds.bottom as f32);
                (f.x, f.y, f.alpha) = spark(i - COUNT, now, width, height, s).unwrap_or((HIDDEN, HIDDEN, 0));
                continue;
            }
            // Bong bóng bay lên, hết mép trên thì nổi lại từ đáy.
            if summer() && bubble(i) {
                f.y -= (0.4 + f.size as f32 / (14.0 * s)) * s;
                f.x += (step + i as f32).sin() * 0.4 * s;
                if f.y < -(f.size as f32) {
                    f.y = bounds.bottom as f32;
                    f.x = random(i, now) * bounds.right as f32;
                }
                continue;
            }
            // Đèn trời bay lên chậm.
            if SEASON.get() == Season::MidAutumn && i % 9 == 0 {
                f.y -= 0.7 * s;
                f.x += (step * 0.5 + i as f32).sin() * 0.4 * s;
                if f.y < -(f.size as f32) {
                    f.y = bounds.bottom as f32;
                    f.x = random(i, now) * bounds.right as f32;
                }
                continue;
            }
            // Đom đóm lượn quanh và chớp sáng.
            if SEASON.get() == Season::MidAutumn && bubble(i) {
                let phase = step + i as f32 * 1.7;
                f.x = (f.x + phase.sin() * 0.8 * s).rem_euclid((bounds.right as f32).max(1.0));
                f.y = (f.y + (phase * 0.7).cos() * 0.6 * s).rem_euclid((bounds.bottom as f32).max(1.0));
                f.alpha = (150.0 + 105.0 * (phase * 2.0).sin()) as u8;
                continue;
            }
            // Dơi bay ngang, nhấp nhô.
            if SEASON.get() == Season::Halloween && i % 9 == 1 {
                f.x += 2.0 * s;
                f.y += (step * 3.0 + i as f32).sin() * 1.2 * s;
                if f.x > bounds.right as f32 {
                    f.x = -(f.size as f32);
                    f.y = random(i, now) * bounds.bottom as f32 * 0.7;
                }
                continue;
            }
            // Bông to rơi nhanh hơn một chút và lắc qua lại.
            f.y += (0.6 + f.size as f32 / (9.0 * s)) * s;
            f.x += (step + i as f32).sin() * 0.5 * s;
            if f.y > bounds.bottom as f32 {
                f.y = -(f.size as f32);
                f.x = random(i, now) * bounds.right as f32;
            }
        }
        for (&raw, layer) in layers.iter_mut() {
            let window = HWND(raw as *mut c_void);
            unsafe {
                if !wm::IsWindowVisible(window).as_bool() {
                    continue;
                }
                let (ox, oy) = offset(window, main);
                let flags = gdi::DCX_CACHE | gdi::DCX_CLIPCHILDREN | gdi::DCX_CLIPSIBLINGS;
                let screen = gdi::GetDCEx(window, None, flags);
                let mut scratch = Scratch::new(screen);
                for (i, f) in flakes.iter().enumerate() {
                    let Some(&before) = layer.drawn.get(i) else {
                        continue;
                    };
                    let after = shift(rect_of(f), ox, oy);
                    layer.drawn[i] = after;
                    let flake = Some((f, after.left, after.top));
                    // Rơi lại từ trên thì xóa chỗ cũ riêng, còn lại gộp chỗ cũ và mới.
                    if (after.top - before.top).abs() > f.size {
                        patch(screen, &mut scratch, layer, before, None);
                        patch(screen, &mut scratch, layer, after, flake);
                    } else {
                        let both = RECT {
                            left: before.left.min(after.left),
                            top: before.top.min(after.top),
                            right: before.right.max(after.right),
                            bottom: before.bottom.max(after.bottom),
                        };
                        patch(screen, &mut scratch, layer, both, flake);
                    }
                }
                drop(scratch);
                gdi::ReleaseDC(window, screen);
            }
        }
    });
}
