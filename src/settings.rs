//! Cửa sổ Cài đặt: menu trái gồm Chung, Giao diện, Nhật ký. Đổi là áp dụng ngay.

use std::cell::Cell;
use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::theme::C;
use super::*;

const WIDTHS: [i32; 3] = [380, 420, 460];
const LIMITS: [u64; 6] = [0, 1024, 1536, 2048, 3072, 4096];
/// Biểu tượng từng trang; tên trang ở ui.json, cùng thứ tự.
const PAGES: [&str; 5] = ["\u{E713}", "\u{E790}", "\u{E7C3}", "\u{E7BA}", "\u{E72E}"];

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
    ThemeFolder,
    Width(i32),
    LogPanel,
    LogFolder,
    LogClear,
    RamLimit(u64),
    Updates,
    PinSet,
    PinRemove,
    PinNow,
}

enum Kind {
    Switch(bool),
    Radio(bool),
    Button(&'static str),
}

thread_local! {
    static WINDOW: Cell<isize> = const { Cell::new(0) };
    static PAGE: Cell<usize> = const { Cell::new(0) };
}

/// Đang mở Cài đặt: hub tạm ngưng chuột ảo và Hover, như khi sửa ghi chú.
pub fn is_open() -> bool {
    WINDOW.get() != 0
}

pub fn sidebar_width() -> i32 {
    ini_get("rong_sidebar")
        .and_then(|v| v.parse().ok())
        .filter(|v| WIDTHS.contains(v))
        .unwrap_or(380)
}

pub fn repaint() {
    if is_open() {
        unsafe {
            let _ = gdi::InvalidateRect(hwnd_of(WINDOW.get()), None, false);
        }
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
            hIcon: ui::app_icon(),
            hIconSm: ui::app_icon(),
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            hCursor: wm::LoadCursorW(None, wm::IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubSettings"),
            ..Default::default()
        };
        wm::RegisterClassExW(&class);
        let s = scale_of(owner);
        let style = wm::WS_POPUP | wm::WS_CAPTION | wm::WS_SYSMENU;
        let mut size = RECT {
            left: 0,
            top: 0,
            right: (640.0 * s) as i32,
            bottom: (516.0 * s) as i32,
        };
        let _ = wm::AdjustWindowRectEx(&mut size, style, false, wm::WINDOW_EX_STYLE(0));
        let (w, h) = (size.right - size.left, size.bottom - size.top);
        let mut at = RECT::default();
        let _ = wm::GetWindowRect(owner, &mut at);
        let Ok(window) = wm::CreateWindowExW(
            wm::WINDOW_EX_STYLE(0),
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
        let _ = wm::ShowWindow(window, wm::SW_SHOW);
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
            let title = theme::list()
                .into_iter()
                .find(|t| t.0.eq_ignore_ascii_case(&name))
                .map_or(name, |t| t.1);
            let mut v = vec![
                (Action::ThemePick, labels::t("/cai_dat/giao_dien/chu_de").replace("{}", &title), labels::t("/cai_dat/giao_dien/chu_de_mo_ta"), Kind::Button(labels::t("/cai_dat/giao_dien/chon"))),
                (Action::ThemeFolder, labels::t("/cai_dat/giao_dien/thu_muc").to_string(), labels::t("/cai_dat/giao_dien/thu_muc_mo_ta"), Kind::Button(labels::t("/cai_dat/giao_dien/mo"))),
            ];
            let now = sidebar_width();
            for width in WIDTHS {
                let name = labels::list("/cai_dat/giao_dien/rong")
                    .iter()
                    .find(|r| r[0].as_str() == Some(width.to_string().as_str()))
                    .and_then(|r| r[1].as_str())
                    .unwrap_or("?");
                let label = format!("{name} ({width})");
                let title = labels::t("/cai_dat/giao_dien/sidebar").replace("{}", &label);
                v.push((Action::Width(width), title, "", Kind::Radio(now == width)));
            }
            v
        }
        3 => {
            let now = perf::limit_mb();
            let mut v: Vec<_> = LIMITS
                .iter()
                .map(|&mb| {
                    let title = if mb == 0 {
                        labels::t("/cai_dat/giam_sat/khong_canh_bao").to_string()
                    } else {
                        labels::t("/cai_dat/giam_sat/canh_bao").replace("{}", &(mb as f32 / 1024.0).to_string())
                    };
                    (Action::RamLimit(mb), title, "", Kind::Radio(now == mb))
                })
                .collect();
            v.push((Action::Updates, labels::t("/cai_dat/giam_sat/ban_moi").into(), labels::t("/cai_dat/giam_sat/ban_moi_mo_ta"), Kind::Switch(update::enabled())));
            v
        }
        4 => {
            let on = pin::enabled();
            let mut v = vec![(
                Action::PinSet,
                labels::t("/cai_dat/bao_mat/ma_pin").into(),
                if on { labels::t("/cai_dat/bao_mat/dang_bat") } else { labels::t("/cai_dat/bao_mat/chua_bat") },
                Kind::Button(if on { labels::t("/cai_dat/bao_mat/doi") } else { labels::t("/cai_dat/bao_mat/dat") }),
            )];
            if on {
                v.push((Action::PinRemove, labels::t("/cai_dat/bao_mat/tat_pin").into(), labels::t("/cai_dat/bao_mat/tat_mo_ta"), Kind::Button(labels::t("/cai_dat/bao_mat/tat"))));
                v.push((Action::PinNow, labels::t("/cai_dat/bao_mat/khoa_ngay").into(), labels::t("/cai_dat/bao_mat/khoa_mo_ta"), Kind::Button(labels::t("/cai_dat/bao_mat/khoa"))));
            }
            v
        }
        _ => vec![
            (Action::LogPanel, labels::t("/cai_dat/nhat_ky/khung").into(), labels::t("/cai_dat/nhat_ky/khung_mo_ta"), Kind::Switch(system_window::is_open())),
            (Action::LogFolder, labels::t("/cai_dat/nhat_ky/thu_muc").into(), labels::t("/cai_dat/nhat_ky/thu_muc_mo_ta"), Kind::Button(labels::t("/cai_dat/nhat_ky/mo"))),
            (Action::LogClear, labels::t("/cai_dat/nhat_ky/xoa").into(), labels::t("/cai_dat/nhat_ky/xoa_mo_ta"), Kind::Button(labels::t("/cai_dat/nhat_ky/nut_xoa"))),
        ],
    };
    let mut top = px(52.0);
    items
        .into_iter()
        .map(|(action, title, sub, kind)| {
            let h = px(if sub.is_empty() { 40.0 } else { 48.0 });
            let rect = rect(px(182.0), top, px(442.0), h);
            // Nhóm độ rộng sidebar cách nhóm chủ đề xa hơn.
            if matches!(action, Action::Width(w) if w == WIDTHS[0]) {
                top += px(12.0);
            }
            let rect = RECT { top, bottom: top + h, ..rect };
            top += h + px(8.0);
            Row { rect, action, title, sub, kind }
        })
        .collect()
}

fn menu_item(s: f32, i: usize) -> RECT {
    let px = |v: f32| (v * s) as i32;
    rect(px(8.0), px(12.0) + i as i32 * px(44.0), px(150.0), px(38.0))
}

fn draw(hdc: gdi::HDC, hwnd: HWND, rc: RECT) {
    let s = scale_of(hwnd);
    let px = |v: f32| (v * s) as i32;
    let left = DT_LEFT | DT_VCENTER | DT_SINGLELINE;
    let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    unsafe {
        fill(hdc, &rc, c_panel());
        fill(hdc, &RECT { right: px(166.0), ..rc }, c_bg());
        for (i, glyph) in PAGES.iter().enumerate() {
            let name = page_name(i);
            let r = menu_item(s, i);
            let on = PAGE.get() == i;
            let base = if on { c_btn_down() } else { c_bg() };
            let bg = ui::state(hwnd, &r, base);
            round_box(hdc, &r, px(ui::BUTTON), bg, bg);
            let color = if on { c_accent() } else { c_text() };
            icon(hdc, glyph, rect(r.left + px(8.0), r.top, px(24.0), r.bottom - r.top), color, px(16.0));
            draw_text(hdc, name, &RECT { left: r.left + px(40.0), ..r }, color, on, left);
        }
        let head = rect(px(182.0), px(12.0), px(442.0), px(32.0));
        draw_text(hdc, page_name(PAGE.get()), &head, c_text(), true, left);

        for row in rows(s) {
            let r = row.rect;
            let bg = ui::state(hwnd, &r, c_card());
            round_box(hdc, &r, px(ui::CARD), bg, bg);
            let mid = (r.top + r.bottom) / 2;
            let title = rect(r.left + px(14.0), r.top, px(330.0), r.bottom - r.top);
            if row.sub.is_empty() {
                draw_text(hdc, &row.title, &title, c_text(), false, left);
            } else {
                let upper = RECT { top: r.top + px(4.0), bottom: mid + px(2.0), ..title };
                let lower = RECT { top: mid, bottom: r.bottom - px(4.0), ..title };
                draw_text(hdc, &row.title, &upper, c_text(), true, left);
                draw_text(hdc, row.sub, &lower, c_muted(), false, left);
            }
            match row.kind {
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
                Kind::Button(label) => {
                    let b = rect(r.right - px(78.0), mid - px(14.0), px(64.0), px(28.0));
                    round_box(hdc, &b, px(ui::BUTTON), c_btn_down(), c_btn_down());
                    draw_text(hdc, label, &b, c_text(), false, center);
                }
            }
        }
    }
}

fn hit(hwnd: HWND, x: i32, y: i32) -> Option<Action> {
    let s = scale_of(hwnd);
    let inside = |r: RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    if let Some(i) = (0..PAGES.len()).find(|&i| inside(menu_item(s, i))) {
        return Some(Action::Page(i));
    }
    rows(s).into_iter().find(|r| inside(r.rect)).map(|r| r.action)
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
        Action::ThemeFolder => {
            theme::list();
            if let Some(dir) = theme::folder() {
                open_folder(hwnd, &dir);
            }
        }
        Action::Width(width) => {
            ini_set("rong_sidebar", &width.to_string());
            with_state(layout);
        }
        Action::RamLimit(mb) => perf::set_limit_mb(mb),
        Action::Updates => update::toggle(),
        Action::PinSet => pin::set(hwnd),
        Action::PinRemove => pin::remove(hwnd),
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
                wm::MessageBoxW(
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
    sidebar::repaint();
    repaint();
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let s = scale_of(hwnd);
    ui::track(hwnd, msg, lp, |p| {
        let menu = (0..PAGES.len()).position(|i| ui::inside(&menu_item(s, i), p));
        let row = rows(s).iter().position(|r| ui::inside(&r.rect, p));
        (menu, row)
    });
    unsafe {
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_PAINT => {
                ui::buffered(hwnd, |hdc, rc| draw(hdc, hwnd, rc));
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
