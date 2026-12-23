//! Cửa sổ Cài đặt: menu trái gồm Chung, Giao diện, Nhật ký. Đổi là áp dụng ngay.

use std::cell::Cell;
use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::*;

const WIDTHS: [(i32, &str); 3] = [(380, "Vừa"), (420, "Rộng"), (460, "Rất rộng")];
const PAGES: [(&str, &str); 3] = [
    ("\u{E713}", "Chung"),
    ("\u{E790}", "Giao diện"),
    ("\u{E7C3}", "Nhật ký"),
];

#[derive(Clone, Copy)]
enum Action {
    Page(usize),
    /// Công tắc trùng với nút trên thanh công cụ: gửi đúng lệnh của nút đó.
    Toolbar(usize),
    Saver,
    Rejoin,
    Anon,
    Theme(u8),
    Width(i32),
    LogPanel,
    LogFolder,
    LogClear,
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
        .filter(|v| WIDTHS.iter().any(|(w, _)| w == v))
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
            bottom: (440.0 * s) as i32,
        };
        let _ = wm::AdjustWindowRectEx(&mut size, style, false, wm::WINDOW_EX_STYLE(0));
        let (w, h) = (size.right - size.left, size.bottom - size.top);
        let mut at = RECT::default();
        let _ = wm::GetWindowRect(owner, &mut at);
        let Ok(window) = wm::CreateWindowExW(
            wm::WINDOW_EX_STYLE(0),
            w!("RobloxHubSettings"),
            w!("Cài đặt"),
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
            let vm_sub = if render {
                "Dùng chuột trên cửa sổ thu nhỏ"
            } else {
                "Cần bật Render trên thanh công cụ trước"
            };
            vec![
                (Action::Toolbar(ID_AUTO), "Tự nhúng".into(), "Cửa sổ Roblox mới tự vào ô", Kind::Switch(auto)),
                (Action::Toolbar(ID_HOVER), "Hover".into(), "Ô đang rê chuột vào nhận phím", Kind::Switch(hover)),
                (Action::Toolbar(ID_VMOUSE), "Chuột ảo".into(), vm_sub, Kind::Switch(vmouse)),
                (Action::Toolbar(ID_LOCK), "Khóa".into(), "Cho phép mở nhiều cửa sổ Roblox", Kind::Switch(lock)),
                (Action::Saver, "Tiết kiệm".into(), "Giảm tải cho máy khi mở nhiều cửa sổ", Kind::Switch(perf::saver())),
                (Action::Rejoin, "Tự vào lại".into(), "Mở lại tài khoản khi bị văng", Kind::Switch(perf::rejoin())),
                (Action::Anon, "Ẩn danh".into(), "Che tên và ảnh tài khoản trong hub", Kind::Switch(single::anon())),
            ]
        }
        1 => {
            let themes = [(0u8, "Theo hệ thống"), (1, "Sáng"), (2, "Tối"), (3, "One Dark Pro")];
            let mut v: Vec<_> = themes
                .iter()
                .map(|&(m, n)| (Action::Theme(m), n.to_string(), "", Kind::Radio(THEME_MODE.get() == m)))
                .collect();
            let now = sidebar_width();
            for (width, name) in WIDTHS {
                let title = format!("Sidebar: {name} ({width})");
                v.push((Action::Width(width), title, "", Kind::Radio(now == width)));
            }
            v
        }
        _ => vec![
            (Action::LogPanel, "Khung nhật ký".into(), "Hiện ở cuối cửa sổ hub", Kind::Switch(system_window::is_open())),
            (Action::LogFolder, "Thư mục log".into(), "Nơi chứa roblox-hub.log", Kind::Button("Mở")),
            (Action::LogClear, "Xóa nhật ký".into(), "Giữ lại roblox-hub-crash.log", Kind::Button("Xóa")),
        ],
    };
    let mut top = px(52.0);
    items
        .into_iter()
        .map(|(action, title, sub, kind)| {
            let h = px(if sub.is_empty() { 40.0 } else { 48.0 });
            let rect = rect(px(182.0), top, px(442.0), h);
            top += h + px(6.0);
            Row { rect, action, title, sub, kind }
        })
        .collect()
}

fn menu_item(s: f32, i: usize) -> RECT {
    let px = |v: f32| (v * s) as i32;
    rect(px(8.0), px(12.0) + i as i32 * px(44.0), px(150.0), px(38.0))
}

fn draw(hdc: gdi::HDC, rc: RECT, s: f32) {
    let px = |v: f32| (v * s) as i32;
    let left = DT_LEFT | DT_VCENTER | DT_SINGLELINE;
    let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    unsafe {
        fill(hdc, &rc, c_bg());
        fill(hdc, &RECT { right: px(166.0), ..rc }, c_panel());
        for (i, (glyph, name)) in PAGES.iter().enumerate() {
            let r = menu_item(s, i);
            let on = PAGE.get() == i;
            if on {
                round_box(hdc, &r, px(8.0), c_btn_down(), c_btn_down());
            }
            let color = if on { c_accent() } else { c_text() };
            icon(hdc, glyph, rect(r.left + px(8.0), r.top, px(24.0), r.bottom - r.top), color, px(16.0));
            draw_text(hdc, name, &RECT { left: r.left + px(40.0), ..r }, color, on, left);
        }
        let head = rect(px(182.0), px(12.0), px(442.0), px(32.0));
        draw_text(hdc, PAGES[PAGE.get()].1, &head, c_text(), true, left);

        for row in rows(s) {
            let r = row.rect;
            round_box(hdc, &r, px(12.0), c_panel(), c_panel());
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
                    let color = if on { c_accent() } else { c_soft() };
                    round_box(hdc, &track, px(20.0), color, color);
                    let x = if on { track.right - px(17.0) } else { track.left + px(3.0) };
                    let knob = rect(x, mid - px(7.0), px(14.0), px(14.0));
                    let white = rgb(255, 255, 255);
                    round_box(hdc, &knob, px(14.0), white, white);
                }
                Kind::Radio(on) => {
                    let dot = rect(r.right - px(32.0), mid - px(8.0), px(16.0), px(16.0));
                    round_box(hdc, &dot, px(16.0), c_bg(), if on { c_accent() } else { c_soft() });
                    if on {
                        let inner = rect(dot.left + px(4.0), dot.top + px(4.0), px(8.0), px(8.0));
                        round_box(hdc, &inner, px(8.0), c_accent(), c_accent());
                    }
                }
                Kind::Button(label) => {
                    let b = rect(r.right - px(78.0), mid - px(14.0), px(64.0), px(28.0));
                    round_box(hdc, &b, px(8.0), c_btn_down(), c_btn_down());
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
        Action::Theme(mode) => {
            set_theme(main, mode);
            apply_titlebar(hwnd);
        }
        Action::Width(width) => {
            ini_set("rong_sidebar", &width.to_string());
            with_state(layout);
        }
        Action::LogPanel => system_window::toggle(),
        Action::LogFolder => {
            if let Some(dir) = ini_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
                let dir = wide_z(&dir.to_string_lossy());
                unsafe {
                    ShellExecuteW(hwnd, w!("open"), PCWSTR(dir.as_ptr()), None, None, SW_SHOWNORMAL);
                }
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
    unsafe {
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_PAINT => {
                let mut ps = gdi::PAINTSTRUCT::default();
                let hdc = gdi::BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = wm::GetClientRect(hwnd, &mut rc);
                // Vẽ ra bộ đệm trước cho khỏi nháy.
                let memory = gdi::CreateCompatibleDC(hdc);
                let bitmap = gdi::CreateCompatibleBitmap(hdc, rc.right.max(1), rc.bottom.max(1));
                let old = gdi::SelectObject(memory, bitmap);
                draw(memory, rc, scale_of(hwnd));
                let _ = gdi::BitBlt(hdc, 0, 0, rc.right, rc.bottom, memory, 0, 0, gdi::SRCCOPY);
                gdi::SelectObject(memory, old);
                let _ = gdi::DeleteObject(bitmap);
                let _ = gdi::DeleteDC(memory);
                let _ = gdi::EndPaint(hwnd, &ps);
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
