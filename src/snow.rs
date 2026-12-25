//! Hiệu ứng mùa lễ: Noel có tuyết và dây đèn, Tết có hoa đào, hoa mai, lì xì, pháo hoa và dây đèn lồng.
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
    tet: bool,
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
}

/// Mùa này có hiệu ứng hay không.
fn festive() -> bool {
    matches!(SEASON.get(), Season::Noel | Season::Tet)
}

fn tet() -> bool {
    SEASON.get() == Season::Tet
}

/// Tên, mô tả hai công tắc theo mùa. Hai mùa dùng chung trạng thái bật/tắt.
pub fn snow_name() -> &'static str {
    if tet() { "Hoa, lì xì và pháo hoa" } else { "Tuyết rơi" }
}

pub fn lights_name() -> &'static str {
    if tet() { "Dây đèn lồng" } else { "Dây đèn Noel" }
}

pub fn snow_enabled() -> bool {
    SNOW_ON.get()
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
    ui::set_window_icon(main);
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
    if !scene.flakes.is_empty() && scene.dark == dark && scene.tet == tet() {
        return;
    }
    for flake in scene.flakes.drain(..) {
        unsafe {
            let _ = gdi::DeleteObject(flake.bitmap);
        }
    }
    scene.dark = dark;
    scene.tet = tet();
    let rc = area(main);
    scene.flakes = (0..COUNT)
        .filter_map(|i| {
            // Cứ 5 bông thì 1 bông to có sáu cánh, còn lại là chấm mờ.
            let base = if i % 5 == 0 { 11.0 + 4.0 * random(i, 1) } else { 3.0 + 4.0 * random(i, 1) };
            let mut size = (base * s) as i32;
            // Cứ 9 cái thì có 1 bao lì xì.
            let bitmap = if tet() && i % 9 == 4 {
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
    if !festive() || !LIGHTS_ON.get() {
        return;
    }
    let s = scale_of(main);
    let tick = SCENE.with(|c| c.try_borrow().map_or(0, |c| c.tick));
    let draw = if tet() { lanterns } else { lights };
    unsafe { draw(hdc, bar(s), area(main).right, s, tick) };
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
            let bitmap = gdi::CreateCompatibleBitmap(hdc, w, h);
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

/// Chép ô `r` từ bản sạch, phủ bông tuyết (nếu có) rồi đưa lên cửa sổ, không nháy.
unsafe fn patch(screen: gdi::HDC, layer: &Layer, r: RECT, flake: Option<(&Flake, i32, i32)>) {
    let r = RECT { left: r.left.max(0), top: r.top.max(0), right: r.right.min(layer.w), bottom: r.bottom.min(layer.h) };
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    unsafe {
        let clean = gdi::CreateCompatibleDC(screen);
        let memory = gdi::CreateCompatibleDC(screen);
        let source = gdi::CreateCompatibleDC(screen);
        let bitmap = gdi::CreateCompatibleBitmap(screen, w, h);
        let old_clean = gdi::SelectObject(clean, layer.bitmap);
        let old = gdi::SelectObject(memory, bitmap);
        let _ = gdi::BitBlt(memory, 0, 0, w, h, clean, r.left, r.top, gdi::SRCCOPY);
        if let Some((f, x, y)) = flake {
            blend(memory, source, f, x - r.left, y - r.top);
        }
        let _ = gdi::BitBlt(screen, r.left, r.top, w, h, memory, 0, 0, gdi::SRCCOPY);
        gdi::SelectObject(memory, old);
        gdi::SelectObject(clean, old_clean);
        let _ = gdi::DeleteObject(bitmap);
        let _ = gdi::DeleteDC(source);
        let _ = gdi::DeleteDC(memory);
        let _ = gdi::DeleteDC(clean);
    }
}

unsafe extern "system" fn tick(_: HWND, _: u32, _: usize, _: u32) {
    let main = HWND(MAIN.get() as *mut c_void);
    // Vài giây xem lịch một lần là đủ để tự bật tắt khi sang mùa.
    let now = SCENE.with(|c| {
        c.try_borrow_mut().map_or(1, |mut c| {
            c.tick = c.tick.wrapping_add(1);
            c.tick
        })
    });
    if now % 128 == 0 && SEASON.get() != season::now() {
        SEASON.set(season::now());
        // Sang mùa khi hub đang mở: đổi luôn logo, kể cả lúc đang ẩn dưới khay.
        ui::set_window_icon(main);
        super::tray::refresh_icon(main);
        repaint();
    }
    unsafe {
        if !festive() || !wm::IsWindowVisible(main).as_bool() || wm::IsIconic(main).as_bool() {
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
            if i >= COUNT {
                let (width, height) = (bounds.right as f32, bounds.bottom as f32);
                (f.x, f.y, f.alpha) = spark(i - COUNT, now, width, height, s).unwrap_or((HIDDEN, HIDDEN, 0));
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
                for (i, f) in flakes.iter().enumerate() {
                    let Some(&before) = layer.drawn.get(i) else {
                        continue;
                    };
                    let after = shift(rect_of(f), ox, oy);
                    layer.drawn[i] = after;
                    let flake = Some((f, after.left, after.top));
                    // Rơi lại từ trên thì xóa chỗ cũ riêng, còn lại gộp chỗ cũ và mới.
                    if (after.top - before.top).abs() > f.size {
                        patch(screen, layer, before, None);
                        patch(screen, layer, after, flake);
                    } else {
                        let both = RECT {
                            left: before.left.min(after.left),
                            top: before.top.min(after.top),
                            right: before.right.max(after.right),
                            bottom: before.bottom.max(after.bottom),
                        };
                        patch(screen, layer, both, flake);
                    }
                }
                gdi::ReleaseDC(window, screen);
            }
        }
    });
}
