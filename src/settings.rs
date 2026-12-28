//! Cửa sổ Cài đặt: menu trái gồm Chung, Giao diện, Nhật ký. Đổi là áp dụng ngay.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::theme::C;
use super::*;
use crate::snow;

const LIMITS: [u64; 6] = [0, 1024, 1536, 2048, 3072, 4096];
/// Biểu tượng từng trang; tên trang ở ui.json, cùng thứ tự.
const PAGES: usize = 5;

fn page_name(i: usize) -> &'static str {
    labels::list("/cai_dat/trang").get(i).and_then(|v| v.as_str()).unwrap_or("?")
}

#[derive(Clone, Copy)]
enum Action {
    Page(usize),
    /// Công tắc trùng với nút trên thanh công cụ: gửi đúng lệnh của nút đó.
    Toolbar(usize),
    Saver,
    Rejoin,
    Anon,
    ThemePick,
    CornerPick,
    Snow,
    Lights,
    Stats,
    ThemeFolder,
    WidthPick,
    LogPanel,
    LogFolder,
    LogClear,
    RamPick,
    RamEdit,
    Updates,
    PinSet,
    PinLock,
    PinNow,
    Phone,
    PhoneControl,
    PhoneId,
    PhoneManage,
    PhoneForget,
    BackupSave,
    BackupLoad,
}

enum Kind {
    Switch(bool),
    Radio(bool),
    Button(&'static str),
    /// Ô gõ số kèm nút ▾.
    Field,
    /// Chỉ hiện chữ.
    Info,
}

thread_local! {
    static WINDOW: Cell<isize> = const { Cell::new(0) };
    static PAGE: Cell<usize> = const { Cell::new(0) };
    static RAM_EDIT: Cell<isize> = const { Cell::new(0) };
    static RAM_PROC: Cell<isize> = const { Cell::new(0) };
    static DEVICE_WINDOW: Cell<isize> = const { Cell::new(0) };
    static DEVICE_SCROLL: Cell<i32> = const { Cell::new(0) };
    static DEVICE_ITEMS: RefCell<Vec<serde_json::Value>> = const { RefCell::new(Vec::new()) };
}

/// Điện thoại vừa đổi gì đó: vẽ lại nếu Cài đặt đang mở.
pub fn refresh() {
    if is_open() {
        let window = hwnd_of(WINDOW.get());
        apply_titlebar(window);
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(window, None, false);
        }
    }
}

/// Đang mở Cài đặt: hub tạm ngưng chuột ảo và Hover, như khi sửa ghi chú.
pub fn is_open() -> bool {
    WINDOW.get() != 0
}

/// Các mức độ rộng sidebar; mức đầu là mặc định.
fn widths() -> Vec<i32> {
    labels::list("/kich_thuoc/sidebar/rong")
        .iter()
        .filter_map(|v| v.as_i64().map(|w| w as i32))
        .collect()
}

pub fn sidebar_width() -> i32 {
    let widths = widths();
    ini_get("rong_sidebar")
        .and_then(|v| v.parse().ok())
        .filter(|v| widths.contains(v))
        .or(widths.first().copied())
        .unwrap_or(380)
}

pub fn repaint() {
    if is_open() {
        unsafe {
            let _ = gdi::InvalidateRect(hwnd_of(WINDOW.get()), None, false);
        }
    }
}

fn cloak(window: HWND, on: bool) {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    let value = on as i32;
    unsafe {
        let _ = DwmSetWindowAttribute(window, DWMWA_CLOAK, &value as *const i32 as *const _, 4);
    }
}

pub fn close() {
    if is_open() {
        unsafe {
            let _ = wm::DestroyWindow(hwnd_of(WINDOW.get()));
        }
    }
}

pub fn open(owner: HWND) {
    unsafe {
        if is_open() {
            let _ = wm::SetForegroundWindow(hwnd_of(WINDOW.get()));
            return;
        }
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = wm::WNDCLASSEXW {
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            hCursor: wm::LoadCursorW(None, wm::IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubSettings"),
            ..Default::default()
        };
        wm::RegisterClassExW(&class);
        let s = scale_of(owner);
        let style = wm::WS_POPUP | wm::WS_CAPTION | wm::WS_SYSMENU | wm::WS_CLIPCHILDREN;
        let mut size = RECT {
            left: 0,
            top: 0,
            right: (labels::size("/cai_dat/rong") * s) as i32,
            bottom: (labels::size("/cai_dat/cao") * s) as i32,
        };
        let _ = wm::AdjustWindowRectEx(&mut size, style, false, wm::WS_EX_DLGMODALFRAME);
        let (w, h) = (size.right - size.left, size.bottom - size.top);
        let mut at = RECT::default();
        let _ = wm::GetWindowRect(owner, &mut at);
        let Ok(window) = wm::CreateWindowExW(
            wm::WS_EX_DLGMODALFRAME,
            w!("RobloxHubSettings"),
            PCWSTR(wide_z(labels::t("/cai_dat/tieu_de")).as_ptr()),
            style,
            (at.left + at.right - w) / 2,
            (at.top + at.bottom - h) / 2,
            w,
            h,
            owner,
            None,
            instance,
            None,
        ) else {
            return;
        };
        WINDOW.set(window.0 as isize);
        apply_titlebar(window);
        create_ram_edit(window);
        sync_ram_edit(window);
        // Giấu cửa sổ tới khi vẽ xong khung đầu tiên, để không nháy trắng.
        cloak(window, true);
        let _ = wm::ShowWindow(window, wm::SW_SHOW);
        let _ = gdi::RedrawWindow(window, None, None,
            gdi::RDW_INVALIDATE | gdi::RDW_UPDATENOW | gdi::RDW_ALLCHILDREN);
        cloak(window, false);
        let _ = wm::SetForegroundWindow(window);
    }
}

/// Vẽ một biểu tượng của font Segoe MDL2 Assets vào giữa khung.
pub fn icon(hdc: gdi::HDC, glyph: &str, r: RECT, color: COLORREF, size: i32) {
    let mut text: Vec<u16> = glyph.encode_utf16().collect();
    let mut r = r;
    unsafe {
        let font = gdi::CreateFontW(
            -size, 0, 0, 0, 400, 0, 0, 0,
            gdi::DEFAULT_CHARSET.0 as u32,
            gdi::OUT_DEFAULT_PRECIS.0 as u32,
            gdi::CLIP_DEFAULT_PRECIS.0 as u32,
            gdi::CLEARTYPE_QUALITY.0 as u32,
            0,
            w!("Segoe MDL2 Assets"),
        );
        let old = gdi::SelectObject(hdc, font);
        gdi::SetBkMode(hdc, gdi::TRANSPARENT);
        gdi::SetTextColor(hdc, color);
        gdi::DrawTextW(hdc, &mut text, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        gdi::SelectObject(hdc, old);
        let _ = gdi::DeleteObject(font);
    }
}

struct Row {
    rect: RECT,
    action: Action,
    title: String,
    sub: &'static str,
    kind: Kind,
}

fn rect(l: i32, t: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: l,
        top: t,
        right: l + w,
        bottom: t + h,
    }
}

/// Vị trí các dòng, dùng chung cho vẽ và bấm.
fn rows(s: f32) -> Vec<Row> {
    let px = |v: f32| (v * s) as i32;
    let items: Vec<(Action, String, &'static str, Kind)> = match PAGE.get() {
        0 => {
            let (auto, hover, vmouse, lock, render) = with_state_ref(|st| {
                (st.auto_embed, st.hover, st.vmouse > 0, st.lock, st.render.is_some())
            })
            .unwrap_or_default();
            labels::list("/cai_dat/chung")
                .iter()
                .filter_map(|entry| {
                    let (action, on) = match labels::field(entry, "ma") {
                        "tu_nhung" => (Action::Toolbar(ID_AUTO), auto),
                        "hover" => (Action::Toolbar(ID_HOVER), hover),
                        "chuot_ao" => (Action::Toolbar(ID_VMOUSE), vmouse),
                        "am_theo_o" => (Action::Toolbar(ID_SOUND), audio::enabled()),
                        "khoa" => (Action::Toolbar(ID_LOCK), lock),
                        "tiet_kiem" => (Action::Saver, perf::saver()),
                        "vao_lai" => (Action::Rejoin, perf::rejoin()),
                        "an_danh" => (Action::Anon, single::anon()),
                        _ => return None,
                    };
                    let sub = if matches!(action, Action::Toolbar(ID_VMOUSE)) && !render {
                        labels::t("/cai_dat/chuot_ao_can_render")
                    } else {
                        labels::field(entry, "mo_ta")
                    };
                    Some((action, labels::field(entry, "ten").into(), sub, Kind::Switch(on)))
                })
                .collect()
        }
        1 => {
            let name = theme::current();
            let title = theme::title(&name);
            let mut v = vec![
                (Action::ThemePick, labels::t("/cai_dat/giao_dien/chu_de").replace("{}", &title), labels::t("/cai_dat/giao_dien/chu_de_mo_ta"), Kind::Button(labels::t("/cai_dat/giao_dien/chon"))),
                (Action::ThemeFolder, labels::t("/cai_dat/giao_dien/thu_muc").to_string(), labels::t("/cai_dat/giao_dien/thu_muc_mo_ta"), Kind::Button(labels::t("/cai_dat/giao_dien/mo"))),
            ];
            let now = sidebar_width();
            let label = widths()
                .iter()
                .position(|&w| w == now)
                .map_or_else(|| now.to_string(), width_label);
            let title = labels::t("/cai_dat/giao_dien/sidebar").replace("{}", &label);
            v.push((Action::WidthPick, title, labels::t("/cai_dat/giao_dien/sidebar_mo_ta"), Kind::Button(labels::t("/cai_dat/giao_dien/chon"))));
            let kind = labels::list("/cai_dat/giao_dien/ten_bo_goc").get(ui::corner()).and_then(|v| v.as_str()).unwrap_or("?");
            let title = labels::t("/cai_dat/giao_dien/bo_goc").replace("{}", kind);
            v.push((Action::CornerPick, title, labels::t("/cai_dat/giao_dien/bo_goc_mo_ta"), Kind::Button(labels::t("/cai_dat/giao_dien/chon"))));
            v.push((Action::Stats, stats::title(), "Hub tự bật lại mỗi khi bạn vào server mới", Kind::Button(labels::t("/cai_dat/giao_dien/chon"))));
            v.push((Action::Snow, snow::snow_name().to_string(), "Tự hiện theo mùa lễ", Kind::Switch(snow::snow_enabled())));
            v.push((Action::Lights, snow::lights_name().to_string(), "Cả hình trang trí ở góc, tự hiện theo mùa lễ", Kind::Switch(snow::lights_enabled())));
            v
        }
        3 => {
            let title = labels::t("/cai_dat/giam_sat/tieu_de").to_string();
            let mut v = vec![(Action::RamPick, title, labels::t("/cai_dat/giam_sat/canh_bao_mo_ta"), Kind::Field)];
            v.push((Action::Updates, labels::t("/cai_dat/giam_sat/ban_moi").into(), labels::t("/cai_dat/giam_sat/ban_moi_mo_ta"), Kind::Switch(update::enabled())));
            v
        }
        4 => {
            let on = pin::enabled();
            let has = pin::has_pin();
            let mut v = vec![(
                Action::PinSet,
                labels::t("/cai_dat/bao_mat/ma_pin").into(),
                labels::t(if on { "/cai_dat/bao_mat/dang_bat" } else if has { "/cai_dat/bao_mat/dang_tat" } else { "/cai_dat/bao_mat/chua_bat" }),
                Kind::Button(if has { labels::t("/cai_dat/bao_mat/doi") } else { labels::t("/cai_dat/bao_mat/dat") }),
            )];
            if has {
                v.push((Action::PinLock, labels::t("/cai_dat/bao_mat/khoa_pin").into(), labels::t("/cai_dat/bao_mat/khoa_pin_mo_ta"), Kind::Switch(on)));
            }
            if on {
                v.push((Action::PinNow, labels::t("/cai_dat/bao_mat/khoa_ngay").into(), labels::t("/cai_dat/bao_mat/khoa_mo_ta"), Kind::Button(labels::t("/cai_dat/bao_mat/khoa"))));
            }
            let phone = remote::wanted() && has;
            let hint = labels::t(if has { "/cai_dat/bao_mat/dien_thoai_mo_ta" } else { "/cai_dat/bao_mat/dien_thoai_can_pin" });
            v.push((Action::Phone, labels::t("/cai_dat/bao_mat/dien_thoai").into(), hint, Kind::Switch(phone)));
            if let Some(id) = remote::hub_id().filter(|_| phone) {
                v.push((Action::PhoneControl, labels::t("/cai_dat/bao_mat/dieu_khien").into(), labels::t("/cai_dat/bao_mat/dieu_khien_mo_ta"), Kind::Switch(remote::control())));
                v.push((Action::PhoneId, labels::t("/cai_dat/bao_mat/ma_hub").replace("{}", &id), labels::t("/cai_dat/bao_mat/ma_hub_mo_ta"), Kind::Info));
                let paired = labels::t("/cai_dat/bao_mat/da_ghep").replace("{}", &remote::device_count().to_string());
                v.push((Action::PhoneManage, paired, "Xem tên, model, Online/Offline và thu hồi từng điện thoại", Kind::Button("Quản lý")));
                v.push((Action::PhoneForget, "Bỏ ghép toàn bộ điện thoại".into(), "Thu hồi tất cả thiết bị đã ghép đôi", Kind::Button(labels::t("/cai_dat/bao_mat/bo_het"))));
            }
            v.push((Action::BackupSave, labels::t("/cai_dat/bao_mat/sao_luu").into(), labels::t("/cai_dat/bao_mat/sao_luu_mo_ta"), Kind::Button(labels::t("/cai_dat/bao_mat/tao_file"))));
            v.push((Action::BackupLoad, labels::t("/cai_dat/bao_mat/khoi_phuc").into(), labels::t("/cai_dat/bao_mat/khoi_phuc_mo_ta"), Kind::Button(labels::t("/cai_dat/bao_mat/chon_file"))));
            v
        }
        _ => vec![
            (Action::LogPanel, labels::t("/cai_dat/nhat_ky/khung").into(), labels::t("/cai_dat/nhat_ky/khung_mo_ta"), Kind::Switch(system_window::is_open())),
            (Action::LogFolder, labels::t("/cai_dat/nhat_ky/thu_muc").into(), labels::t("/cai_dat/nhat_ky/thu_muc_mo_ta"), Kind::Button(labels::t("/cai_dat/nhat_ky/mo"))),
            (Action::LogClear, labels::t("/cai_dat/nhat_ky/xoa").into(), labels::t("/cai_dat/nhat_ky/xoa_mo_ta"), Kind::Button(labels::t("/cai_dat/nhat_ky/nut_xoa"))),
        ],
    };
    let (x, width) = content(s);
    let space = px(labels::size("/cai_dat/cach_dong"));
    let mut top = px(52.0);
    items
        .into_iter()
        .map(|(action, title, sub, kind)| {
            let h = px(labels::size(if sub.is_empty() { "/cai_dat/dong_don_cao" } else { "/cai_dat/dong_cao" }));
            let rect = rect(x, top, width, h);
            top += h + space;
            Row { rect, action, title, sub, kind }
        })
        .collect()
}

/// Mép trái và bề rộng phần nội dung, bên phải menu (chừa lề 16).
fn content(s: f32) -> (i32, i32) {
    let px = |v: f32| (v * s) as i32;
    let menu = labels::size("/cai_dat/menu_rong");
    (px(menu + 16.0), px(labels::size("/cai_dat/rong") - menu - 32.0))
}

fn menu_item(s: f32, i: usize) -> RECT {
    let px = |v: f32| (v * s) as i32;
    let width = px(labels::size("/cai_dat/menu_rong") - 16.0);
    rect(px(8.0), px(12.0) + i as i32 * px(44.0), width, px(38.0))
}

fn draw(hdc: gdi::HDC, hwnd: HWND, rc: RECT) {
    let s = scale_of(hwnd);
    let px = |v: f32| (v * s) as i32;
    let left = DT_LEFT | DT_VCENTER | DT_SINGLELINE;
    let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    unsafe {
        fill(hdc, &rc, c_panel());
        fill(hdc, &RECT { right: px(labels::size("/cai_dat/menu_rong")), ..rc }, c_bg());
        for i in 0..PAGES {
            let name = page_name(i);
            let r = menu_item(s, i);
            let on = PAGE.get() == i;
            let base = if on { c_btn_down() } else { c_bg() };
            let bg = ui::state(hwnd, &r, base);
            round_box(hdc, &r, px(ui::BUTTON), bg, bg);
            let color = if on { c_accent() } else { c_text() };
            ui::page_icon(hdc, i, (r.left + px(20.0), (r.top + r.bottom) / 2), s, color);
            draw_text(hdc, name, &RECT { left: r.left + px(40.0), ..r }, color, on, left);
        }
        let (x, width) = content(s);
        let head = rect(x, px(12.0), width, px(32.0));
        draw_text(hdc, page_name(PAGE.get()), &head, c_text(), true, left);

        let rows = rows(s);
        remember(s, &rows);
        for row in rows {
            let r = row.rect;
            let bg = ui::state(hwnd, &r, c_card());
            round_box(hdc, &r, px(ui::CARD), bg, bg);
            let mid = (r.top + r.bottom) / 2;
            let side = if matches!(row.kind, Kind::Field) { 170.0 } else { 112.0 };
            let title = rect(r.left + px(14.0), r.top, r.right - r.left - px(side), r.bottom - r.top);
            if row.sub.is_empty() {
                draw_text(hdc, &row.title, &title, c_text(), false, left);
            } else {
                let upper = RECT { top: r.top + px(4.0), bottom: mid + px(2.0), ..title };
                let lower = RECT { top: mid, bottom: r.bottom - px(4.0), ..title };
                draw_text(hdc, &row.title, &upper, c_text(), true, left);
                draw_text(hdc, row.sub, &lower, c_muted(), false, left);
            }
            match row.kind {
                Kind::Info => {}
                Kind::Switch(on) => {
                    let track = rect(r.right - px(54.0), mid - px(10.0), px(40.0), px(20.0));
                    let color = theme::get(if on { C::CongTacBat } else { C::CongTacTat });
                    round_box(hdc, &track, px(20.0), color, color);
                    let x = if on { track.right - px(17.0) } else { track.left + px(3.0) };
                    let knob = rect(x, mid - px(7.0), px(14.0), px(14.0));
                    let knob_color = theme::get(C::NumCongTac);
                    round_box(hdc, &knob, px(14.0), knob_color, knob_color);
                }
                Kind::Radio(on) => {
                    let dot = rect(r.right - px(32.0), mid - px(8.0), px(16.0), px(16.0));
                    round_box(hdc, &dot, px(16.0), bg, if on { c_accent() } else { c_soft() });
                    if on {
                        let inner = rect(dot.left + px(4.0), dot.top + px(4.0), px(8.0), px(8.0));
                        round_box(hdc, &inner, px(8.0), c_accent(), c_accent());
                    }
                }
                Kind::Field => {
                    let f = field_frame(r, s);
                    round_box(hdc, &f, px(ui::BUTTON), c_btn(), c_soft());
                    let unit = rect(f.right + px(6.0), f.top, px(22.0), f.bottom - f.top);
                    draw_text(hdc, "GB", &unit, c_muted(), false, left);
                    let b = rect(r.right - px(46.0), mid - px(14.0), px(32.0), px(28.0));
                    round_box(hdc, &b, px(ui::BUTTON), c_btn_down(), c_btn_down());
                    draw_text(hdc, "▾", &b, c_text(), false, center);
                }
                Kind::Button(label) => {
                    let b = rect(r.right - px(78.0), mid - px(14.0), px(64.0), px(28.0));
                    round_box(hdc, &b, px(ui::BUTTON), c_btn_down(), c_btn_down());
                    draw_text(hdc, label, &b, c_text(), false, center);
                }
            }
        }
    }
}

type Spot = (RECT, Action, bool);

thread_local! {
    /// (trang, tỉ lệ) và bố cục đã vẽ, để rê chuột không phải tính lại (đọc cả file cài đặt).
    static SPOTS: std::cell::RefCell<Option<((usize, u32), Vec<Spot>)>> = const { std::cell::RefCell::new(None) };
}

fn remember(s: f32, rows: &[Row]) {
    let spots = rows.iter().map(|r| (r.rect, r.action, matches!(r.kind, Kind::Field))).collect();
    SPOTS.set(Some(((PAGE.get(), s.to_bits()), spots)));
}

fn spots(s: f32) -> Vec<Spot> {
    let key = (PAGE.get(), s.to_bits());
    let cached = || SPOTS.with_borrow(|c| c.as_ref().filter(|c| c.0 == key).map(|c| c.1.clone()));
    cached().unwrap_or_else(|| {
        remember(s, &rows(s));
        cached().unwrap_or_default()
    })
}

fn hit(hwnd: HWND, x: i32, y: i32) -> Option<Action> {
    let s = scale_of(hwnd);
    let inside = |r: RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    if let Some(i) = (0..PAGES).find(|&i| inside(menu_item(s, i))) {
        return Some(Action::Page(i));
    }
    let (r, action, field) = spots(s).into_iter().find(|r| inside(r.0))?;
    if field && inside(field_frame(r, s)) {
        return Some(Action::RamEdit);
    }
    Some(action)
}

/// Khung ô gõ số, bên trái chữ "GB" và nút ▾.
fn field_frame(row: RECT, s: f32) -> RECT {
    let px = |v: f32| (v * s) as i32;
    let mid = (row.top + row.bottom) / 2;
    rect(row.right - px(146.0), mid - px(14.0), px(68.0), px(28.0))
}

fn create_ram_edit(window: HWND) {
    unsafe {
        // 0x80 = ES_AUTOHSCROLL, 0x01 = ES_CENTER.
        let Ok(edit) = wm::CreateWindowExW(
            wm::WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            wm::WS_CHILD | wm::WINDOW_STYLE(0x81),
            0,
            0,
            0,
            0,
            window,
            None,
            GetModuleHandleW(None).unwrap_or_default(),
            None,
        ) else {
            return;
        };
        // WM_SETFONT
        wm::SendMessageW(edit, 0x0030, WPARAM(FONT.get() as usize), LPARAM(1));
        let old = wm::SetWindowLongPtrW(edit, wm::GWLP_WNDPROC, ram_proc as *const () as isize);
        RAM_PROC.set(old);
        RAM_EDIT.set(edit.0 as isize);
    }
}

/// Chỉ trang Giám sát mới có ô gõ; chữ trong ô theo ngưỡng đang lưu.
fn sync_ram_edit(window: HWND) {
    let edit = hwnd_of(RAM_EDIT.get());
    let s = scale_of(window);
    let px = |v: f32| (v * s) as i32;
    let row = rows(s).into_iter().find(|r| matches!(r.kind, Kind::Field));
    unsafe {
        let Some(row) = row else {
            let _ = wm::ShowWindow(edit, wm::SW_HIDE);
            return;
        };
        let f = field_frame(row.rect, s);
        let th = px(18.0);
        let _ = wm::MoveWindow(edit, f.left + px(6.0), (f.top + f.bottom - th) / 2, f.right - f.left - px(12.0), th, true);
        let _ = wm::SetWindowTextW(edit, PCWSTR(wide_z(&gb(perf::limit_mb())).as_ptr()));
        let _ = wm::ShowWindow(edit, wm::SW_SHOWNA);
    }
}

/// Lưu số đang gõ. Gõ sai thì trả ô về ngưỡng cũ và báo ở thanh trạng thái.
fn commit_ram(edit: HWND) {
    // Ô chỉ hiện ở trang Giám sát; đang ẩn thì chữ trong đó không phải người dùng gõ.
    if !unsafe { wm::IsWindowVisible(edit) }.as_bool() {
        return;
    }
    let mut buf = [0u16; 32];
    let n = unsafe { wm::GetWindowTextW(edit, &mut buf) };
    let now = perf::limit_mb();
    let typed = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    // Không sửa gì thì giữ nguyên, tránh làm tròn lại ngưỡng.
    if typed == gb(now) {
        return;
    }
    let new = parse_gb(&typed);
    if let Some(mb) = new {
        perf::set_limit_mb(mb);
    } else {
        set_status("Ngưỡng RAM phải từ 0.1 đến 1024 GB, hoặc 0 để tắt".into());
    }
    unsafe {
        let _ = wm::SetWindowTextW(edit, PCWSTR(wide_z(&gb(new.unwrap_or(now))).as_ptr()));
    }
    repaint();
}

unsafe extern "system" fn ram_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            // Enter: lưu. Esc: bỏ số đang gõ. Cả hai đều rời ô.
            wm::WM_KEYDOWN if wp.0 == 0x0D || wp.0 == 0x1B => {
                if wp.0 == 0x1B {
                    let _ = wm::SetWindowTextW(hwnd, PCWSTR(wide_z(&gb(perf::limit_mb())).as_ptr()));
                }
                if let Ok(parent) = wm::GetParent(hwnd) {
                    let _ = km::SetFocus(parent);
                }
                return LRESULT(0);
            }
            // Nuốt ký tự Enter/Esc để ô không kêu "bíp".
            wm::WM_CHAR if wp.0 == 0x0D || wp.0 == 0x1B => return LRESULT(0),
            wm::WM_KILLFOCUS => commit_ram(hwnd),
            _ => {}
        }
        let old: wm::WNDPROC = std::mem::transmute(RAM_PROC.get());
        wm::CallWindowProcW(old, hwnd, msg, wp, lp)
    }
}

fn open_folder(owner: HWND, dir: &std::path::Path) {
    let dir = wide_z(&dir.to_string_lossy());
    unsafe {
        ShellExecuteW(owner, w!("open"), PCWSTR(dir.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

fn pick_theme(hwnd: HWND, main: HWND) {
    let themes = theme::list();
    let now = theme::current();
    let s = scale_of(hwnd);
    let px = |v: f32| (v * s) as i32;
    let Some(row) = rows(s).into_iter().find(|r| matches!(r.action, Action::ThemePick)) else {
        return;
    };
    let r = row.rect;
    let mid = (r.top + r.bottom) / 2;
    let button = rect(r.right - px(78.0), mid - px(14.0), px(64.0), px(28.0));
    let items = themes
        .iter()
        .enumerate()
        .map(|(i, (file, title))| dropdown::Item {
            checked: file.eq_ignore_ascii_case(&now),
            ..dropdown::Item::new(i, title.clone())
        })
        .collect();
    let picked = dropdown::show(hwnd, button, r, items);
    if let Some((file, _)) = picked.and_then(|i| themes.get(i)) {
        theme::choose(file);
        retheme_all(main);
        apply_titlebar(hwnd);
    }
}

/// Xổ danh sách ngay dưới nút "Chọn" của dòng có việc `action`.
fn pick_from(hwnd: HWND, action: fn(&Action) -> bool, items: Vec<dropdown::Item>) -> Option<usize> {
    let s = scale_of(hwnd);
    let px = |v: f32| (v * s) as i32;
    let r = rows(s).into_iter().find(|r| action(&r.action))?.rect;
    let mid = (r.top + r.bottom) / 2;
    let button = rect(r.right - px(78.0), mid - px(14.0), px(64.0), px(28.0));
    dropdown::show(hwnd, button, r, items)
}

fn pick_stats(hwnd: HWND) {
    if let Some(bit) = pick_from(hwnd, |a| matches!(a, Action::Stats), stats::menu_items()) {
        stats::toggle(bit);
    }
}

fn pick_corner(hwnd: HWND, main: HWND) {
    let items = labels::list("/cai_dat/giao_dien/ten_bo_goc")
        .iter()
        .enumerate()
        .map(|(i, name)| dropdown::Item { checked: i == ui::corner(), ..dropdown::Item::new(i, name.as_str().unwrap_or("?")) })
        .collect();
    if let Some(kind) = pick_from(hwnd, |a| matches!(a, Action::CornerPick), items) {
        ui::set_corner(kind);
        retheme_all(main);
        apply_titlebar(hwnd);
    }
}

fn width_label(index: usize) -> String {
    let name = labels::list("/cai_dat/giao_dien/ten_rong")
        .get(index)
        .and_then(|v| v.as_str())
        .unwrap_or("?");
    format!("{name} ({})", widths()[index])
}

fn pick_width(hwnd: HWND) {
    let widths = widths();
    let now = sidebar_width();
    let items = widths
        .iter()
        .enumerate()
        .map(|(i, &w)| dropdown::Item { checked: w == now, ..dropdown::Item::new(i, width_label(i)) })
        .collect();
    let picked = pick_from(hwnd, |a| matches!(a, Action::WidthPick), items);
    if let Some(width) = picked.and_then(|i| widths.get(i)) {
        ini_set("rong_sidebar", &width.to_string());
        with_state(layout);
    }
}

/// MB thành chữ GB, bỏ số 0 thừa: 1536 -> "1.5".
fn gb(mb: u64) -> String {
    let text = format!("{:.2}", mb as f64 / 1024.0);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Đọc số GB người dùng gõ ("2,5", "3 GB") ra MB. 0 = tắt; ngoài 0.1 đến 1024 GB thì bỏ.
fn parse_gb(text: &str) -> Option<u64> {
    let text = text.trim().to_lowercase().replace(',', ".");
    let value: f64 = text.strip_suffix("gb").unwrap_or(&text).trim().parse().ok()?;
    (value == 0.0 || (0.1..=1024.0).contains(&value)).then(|| (value * 1024.0).round() as u64)
}

#[test]
fn ram_input() {
    assert_eq!(parse_gb(" 2,5 GB "), Some(2560));
    assert_eq!(parse_gb("0"), Some(0));
    assert_eq!(parse_gb("-1"), None);
    assert_eq!(parse_gb("abc"), None);
    assert_eq!(gb(1536), "1.5");
    assert_eq!(gb(10240), "10");
}

fn pick_ram(hwnd: HWND) {
    let now = perf::limit_mb();
    let items: Vec<_> = LIMITS
        .iter()
        .enumerate()
        .map(|(i, &mb)| {
            let text = if mb == 0 {
                labels::t("/cai_dat/giam_sat/tat").to_string()
            } else {
                format!("{} GB", gb(mb))
            };
            dropdown::Item { checked: mb == now, ..dropdown::Item::new(i, text) }
        })
        .collect();
    let picked = pick_from(hwnd, |a| matches!(a, Action::RamPick), items);
    if let Some(&mb) = picked.and_then(|i| LIMITS.get(i)) {
        perf::set_limit_mb(mb);
    }
}

fn date_label(timestamp: u64) -> String {
    if timestamp == 0 { return "không rõ".into(); }
    let days = (timestamp / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn unix_seconds() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn manage_devices(hwnd: HWND) {
    let devices = remote::devices();
    if devices.is_empty() {
        set_status("Chưa có điện thoại nào ghép đôi".into());
        return;
    }
    DEVICE_ITEMS.with(|v| *v.borrow_mut() = devices);
    DEVICE_SCROLL.set(0);
    unsafe {
        if DEVICE_WINDOW.get() != 0 {
            let _ = wm::SetForegroundWindow(hwnd_of(DEVICE_WINDOW.get()));
            let _ = gdi::InvalidateRect(hwnd_of(DEVICE_WINDOW.get()), None, false);
            return;
        }
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = wm::WNDCLASSEXW {
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(device_proc),
            hInstance: instance.into(),
            hCursor: wm::LoadCursorW(None, wm::IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubDeviceCards"),
            ..Default::default()
        };
        let _ = wm::RegisterClassExW(&class);
        let mut owner_rect = RECT::default();
        let _ = wm::GetWindowRect(hwnd, &mut owner_rect);
        let width = (560.0 * scale_of(hwnd)) as i32;
        let height = (460.0 * scale_of(hwnd)) as i32;
        let Ok(window) = wm::CreateWindowExW(
            wm::WS_EX_DLGMODALFRAME,
            w!("RobloxHubDeviceCards"),
            w!("Thiết bị điện thoại đã ghép đôi"),
            wm::WS_POPUP | wm::WS_CAPTION | wm::WS_SYSMENU | wm::WS_CLIPCHILDREN,
            (owner_rect.left + owner_rect.right - width) / 2,
            (owner_rect.top + owner_rect.bottom - height) / 2,
            width, height, hwnd, None, instance, None,
        ) else { return; };
        DEVICE_WINDOW.set(window.0 as isize);
        apply_titlebar(window);
        ui::round_window(window);
        let _ = wm::ShowWindow(window, wm::SW_SHOW);
        let _ = wm::SetForegroundWindow(window);
    }
}

fn device_card_rect(index: usize, s: f32) -> RECT {
    let px = |v: f32| (v * s) as i32;
    rect(px(18.0), px(58.0) + index as i32 * px(86.0) - DEVICE_SCROLL.get(), px(508.0), px(76.0))
}

fn device_last_seen(d: &serde_json::Value) -> String {
    let last = d["last_seen"].as_u64().unwrap_or(0);
    if last == 0 { return "Heartbeat cuối: chưa có".into(); }
    let seconds = unix_seconds().saturating_sub(last);
    let age = if seconds < 5 { "vừa xong".to_string() }
        else if seconds < 60 { format!("{seconds} giây trước") }
        else if seconds < 3600 { format!("{} phút trước", seconds / 60) }
        else if seconds < 86_400 { format!("{} giờ trước", seconds / 3600) }
        else { format!("{} ngày trước", seconds / 86_400) };
    format!("Heartbeat cuối: {age}")
}

unsafe extern "system" fn device_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_PAINT => {
                ui::buffered(hwnd, |hdc, rc| {
                    let s = scale_of(hwnd);
                    let px = |v: f32| (v * s) as i32;
                    fill(hdc, &rc, c_panel());
                    let title = rect(px(18.0), px(10.0), px(500.0), px(34.0));
                    draw_text(hdc, "Thiết bị đã ghép đôi", &title, c_text(), true, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                    let mut content = rect(px(14.0), px(52.0), px(520.0), rc.bottom - px(64.0));
                    content.bottom = content.bottom.max(content.top);
                    let count = DEVICE_ITEMS.with(|v| v.borrow().len());
                    let total = count as i32 * px(86.0);
                    let max_scroll = (total - (content.bottom - content.top)).max(0);
                    DEVICE_SCROLL.set(DEVICE_SCROLL.get().clamp(0, max_scroll));
                    DEVICE_ITEMS.with(|items| {
                        for (i, d) in items.borrow().iter().enumerate() {
                            let card = device_card_rect(i, s);
                            if card.bottom <= content.top || card.top >= content.bottom { continue; }
                            round_box(hdc, &card, px(ui::CARD), c_card(), c_soft());
                            let name = d["name"].as_str().unwrap_or("Điện thoại");
                            let model = d["model"].as_str().unwrap_or("");
                            let maker = d["manufacturer"].as_str().unwrap_or("");
                            let detail = if !model.is_empty() && !maker.is_empty() && !name.to_lowercase().contains(&model.to_lowercase()) { format!("{maker} {model}") }
                                else if !model.is_empty() { model.to_string() } else { maker.to_string() };
                            let text_area = rect(card.left + px(14.0), card.top + px(5.0), px(365.0), px(28.0));
                            draw_text(hdc, name, &text_area, c_text(), true, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                            let model_area = rect(card.left + px(14.0), card.top + px(28.0), px(365.0), px(20.0));
                            draw_text(hdc, &detail, &model_area, c_muted(), false, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                            let online = d["online"].as_bool().unwrap_or(false);
                            let dot = rect(card.left + px(14.0), card.top + px(53.0), px(8.0), px(8.0));
                            let status_color = if online { theme::get(C::Xanh) } else { theme::get(C::ChuPhu) };
                            round_box(hdc, &dot, px(8.0), status_color, status_color);
                            let status = rect(card.left + px(27.0), card.top + px(47.0), px(70.0), px(20.0));
                            draw_text(hdc, if online { "Online" } else { "Offline" }, &status, status_color, true, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                            let heartbeat = rect(card.left + px(100.0), card.top + px(47.0), px(260.0), px(20.0));
                            draw_text(hdc, &device_last_seen(d), &heartbeat, c_muted(), false, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                            let revoke = rect(card.right - px(92.0), card.top + px(22.0), px(78.0), px(32.0));
                            round_box(hdc, &revoke, px(ui::BUTTON), theme::get(C::Do), theme::get(C::Do));
                            draw_text(hdc, "Thu hồi", &revoke, c_text(), true, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                        }
                    });
                });
                LRESULT(0)
            }
            wm::WM_MOUSEWHEEL => {
                let delta = ((wp.0 >> 16) as i16 as i32) / 120;
                let s = scale_of(hwnd);
                DEVICE_SCROLL.set((DEVICE_SCROLL.get() - delta * (70.0 * s) as i32).max(0));
                let _ = gdi::InvalidateRect(hwnd, None, false);
                LRESULT(0)
            }
            wm::WM_LBUTTONUP => {
                let x = (lp.0 & 0xFFFF) as i16 as i32;
                let y = (lp.0 >> 16 & 0xFFFF) as i16 as i32;
                let s = scale_of(hwnd);
                let selected = DEVICE_ITEMS.with(|items| items.borrow().iter().enumerate().find_map(|(i, d)| {
                    let card = device_card_rect(i, s);
                    let button = rect(card.right - (92.0 * s) as i32, card.top + (22.0 * s) as i32, (78.0 * s) as i32, (32.0 * s) as i32);
                    (x >= button.left && x < button.right && y >= button.top && y < button.bottom).then(|| (d["id"].as_str().unwrap_or("").to_string(), d["name"].as_str().unwrap_or("Điện thoại").to_string()))
                }));
                if let Some((id, name)) = selected {
                    if !id.is_empty() { remote::revoke_device(hwnd, &id, &name); }
                    DEVICE_ITEMS.with(|items| *items.borrow_mut() = remote::devices());
                    let _ = gdi::InvalidateRect(hwnd, None, false);
                }
                LRESULT(0)
            }
            wm::WM_SETCURSOR => { set_hand_cursor(); LRESULT(1) }
            wm::WM_CLOSE => { let _ = wm::DestroyWindow(hwnd); LRESULT(0) }
            wm::WM_DESTROY => { DEVICE_WINDOW.set(0); LRESULT(0) }
            _ => wm::DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

fn run(hwnd: HWND, action: Action) {
    let Ok(main) = (unsafe { wm::GetWindow(hwnd, wm::GW_OWNER) }) else {
        return;
    };
    match action {
        Action::Page(i) => PAGE.set(i),
        Action::Toolbar(id) => unsafe {
            wm::SendMessageW(main, wm::WM_COMMAND, WPARAM(id), LPARAM(0));
        },
        Action::Saver => perf::toggle_saver(),
        Action::Rejoin => perf::toggle_rejoin(),
        Action::Anon => {
            single::toggle_anon();
            set_status("Đã đổi chế độ ẩn danh".into());
            system_window::retheme();
        }
        Action::ThemePick => pick_theme(hwnd, main),
        Action::CornerPick => pick_corner(hwnd, main),
        Action::Stats => pick_stats(hwnd),
        Action::Snow => snow::toggle_snow(),
        Action::Lights => snow::toggle_lights(),
        Action::ThemeFolder => {
            theme::list();
            if let Some(dir) = theme::folder() {
                open_folder(hwnd, &dir);
            }
        }
        Action::WidthPick => pick_width(hwnd),
        Action::RamPick => pick_ram(hwnd),
        Action::RamEdit => unsafe {
            let edit = hwnd_of(RAM_EDIT.get());
            let _ = km::SetFocus(edit);
            // EM_SETSEL: chọn hết để gõ đè luôn.
            wm::SendMessageW(edit, 0x00B1, WPARAM(0), LPARAM(-1));
            return;
        },
        Action::Updates => update::toggle(),
        Action::PinSet => pin::set(hwnd),
        Action::PinLock => pin::toggle(hwnd),
        Action::Phone => {
            if pin::has_pin() {
                remote::toggle(hwnd);
            } else {
                pin::set(hwnd);
            }
        }
        // Dòng chỉ để đọc mã.
        Action::PhoneId => {}
        Action::PhoneManage => manage_devices(hwnd),
        Action::PhoneControl => remote::toggle_control(hwnd),
        Action::PhoneForget => remote::forget_devices(hwnd),
        Action::BackupSave => backup::export(hwnd),
        Action::BackupLoad => backup::import(hwnd),
        Action::PinNow => {
            tray::hide(main);
            return;
        }
        Action::LogPanel => system_window::toggle(),
        Action::LogFolder => {
            if let Some(dir) = ini_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
                open_folder(hwnd, &dir);
            }
        }
        Action::LogClear => {
            let answer = unsafe {
                msgbox::show(
                    hwnd,
                    w!("Xóa hẳn roblox-hub.log và bản cũ?"),
                    w!("Roblox Hub"),
                    wm::MB_YESNO | wm::MB_ICONQUESTION,
                )
            };
            if answer == wm::IDYES {
                if let Some(ini) = ini_path() {
                    for name in ["roblox-hub.log", "roblox-hub.log.old"] {
                        let _ = std::fs::remove_file(ini.with_file_name(name));
                    }
                }
                log_event("Đã xóa nhật ký cũ");
            }
        }
    }
    sync_ram_edit(hwnd);
    sidebar::repaint();
    repaint();
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let s = scale_of(hwnd);
    ui::track(hwnd, msg, lp, |p| {
        let menu = (0..PAGES).position(|i| ui::inside(&menu_item(s, i), p));
        let row = spots(s).iter().position(|r| ui::inside(&r.0, p));
        (menu, row)
    });
    unsafe {
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_PAINT => {
                ui::buffered(hwnd, |hdc, rc| draw(hdc, hwnd, rc));
                LRESULT(0)
            }
            // Bấm ra ngoài ô gõ thì ô mất con trỏ và tự lưu.
            wm::WM_LBUTTONDOWN => {
                let _ = km::SetFocus(hwnd);
                LRESULT(0)
            }
            wm::WM_CTLCOLOREDIT => system_window::edit_colors(wp),
            wm::WM_CLOSE => {
                commit_ram(hwnd_of(RAM_EDIT.get()));
                let _ = wm::DestroyWindow(hwnd);
                LRESULT(0)
            }
            wm::WM_LBUTTONUP => {
                let x = (lp.0 & 0xFFFF) as i16 as i32;
                let y = (lp.0 >> 16 & 0xFFFF) as i16 as i32;
                if let Some(action) = hit(hwnd, x, y) {
                    run(hwnd, action);
                }
                LRESULT(0)
            }
            wm::WM_SETCURSOR => {
                let mut p = windows::Win32::Foundation::POINT::default();
                let _ = wm::GetCursorPos(&mut p);
                let _ = gdi::ScreenToClient(hwnd, &mut p);
                if hit(hwnd, p.x, p.y).is_some() {
                    set_hand_cursor();
                    LRESULT(1)
                } else {
                    wm::DefWindowProcW(hwnd, msg, wp, lp)
                }
            }
            // Esc đóng cửa sổ.
            wm::WM_KEYDOWN if wp.0 == 0x1B => {
                let _ = wm::DestroyWindow(hwnd);
                LRESULT(0)
            }
            wm::WM_DESTROY => {
                WINDOW.set(0);
                LRESULT(0)
            }
            _ => wm::DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
