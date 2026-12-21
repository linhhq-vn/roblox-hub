// src/system_window.rs — ô ID game trên thanh công cụ và khung Nhật ký ở đáy hub.
use super::*;
use std::cell::Cell;
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::UI::WindowsAndMessaging as wm;

use windows::Win32::UI::Input::KeyboardAndMouse as km;

pub const ID_GAME_BOX: usize = 1022;
const ID_FILTER: usize = 1023;
const TABS: [&str; 4] = ["Tất cả", "Thông tin", "Cảnh báo", "Lỗi"];

thread_local! {
    static PANEL: Cell<isize> = const { Cell::new(0) };
    static GAME: Cell<isize> = const { Cell::new(0) };
    static FILTER: Cell<isize> = const { Cell::new(0) };
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static TAB: Cell<usize> = const { Cell::new(0) };
    /// Dòng đang tô: (dòng bắt đầu kéo, dòng hiện tại).
    static SEL: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    static DRAG: Cell<bool> = const { Cell::new(false) };
    static WHEEL: Cell<i32> = const { Cell::new(0) };
    static FIRST: Cell<usize> = const { Cell::new(0) };
    static SCROLL: Cell<usize> = const { Cell::new(0) };
    static CLEARED: Cell<usize> = const { Cell::new(0) };
    static TEXT: RefCell<String> = const { RefCell::new(String::new()) };
    static FRAME: Cell<(i32, i32, i32, i32)> = const { Cell::new((0, 0, 0, 0)) };
    static EDIT_PROC: Cell<isize> = const { Cell::new(0) };
}

pub fn refont() {
    for h in [GAME.get(), FILTER.get()] {
        unsafe {
            // WM_SETFONT
            wm::SendMessageW(hwnd_of(h), 0x0030, WPARAM(FONT.get() as usize), LPARAM(1));
        }
    }
}

fn selected() -> Option<(usize, usize)> {
    SEL.get().map(|(a, b)| (a.min(b), a.max(b)))
}

/// Dòng (trong danh sách đang lọc) nằm ở tọa độ y.
fn line_at(panel: HWND, y: i32) -> Option<usize> {
    let s = scale_of(panel);
    let row = (20.0 * s) as i32;
    let top = (38.0 * s) as i32;
    let count = visible_lines().len();
    (y >= top && count > 0).then(|| (FIRST.get() + ((y - top) / row) as usize).min(count - 1))
}

pub fn is_open() -> bool {
    OPEN.get()
}

fn window_text(h: isize) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { wm::GetWindowTextW(hwnd_of(h), &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// Số thuần hoặc link game. Chuỗi rỗng nghĩa là chỉ mở Roblox.
fn parse_place_id(input: &str) -> Option<String> {
    let t = input.trim();
    if t.is_empty() {
        return Some(String::new());
    }
    let rest = ["games/", "placeId="]
        .iter()
        .find_map(|k| t.split_once(k).map(|(_, r)| r))
        .unwrap_or(t);
    let id: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    (!id.is_empty()).then_some(id)
}

/// Gõ tới đâu lưu tới đó (chỉ khi hợp lệ).
pub fn game_changed() {
    unsafe {
        // Vẽ lại cả ô để chữ gợi ý không còn sót.
        let _ = gdi::InvalidateRect(hwnd_of(GAME.get()), None, true);
    }
    if let Some(id) = parse_place_id(&window_text(GAME.get())) {
        ini_set("place_id", &id);
    }
}

pub fn edit_colors(wp: WPARAM) -> LRESULT {
    unsafe {
        let hdc = gdi::HDC(wp.0 as *mut c_void);
        gdi::SetTextColor(hdc, c_text());
        gdi::SetBkColor(hdc, c_btn());
        gdi::SetDCBrushColor(hdc, c_btn());
        LRESULT(gdi::GetStockObject(gdi::DC_BRUSH).0 as isize)
    }
}

unsafe fn child(parent: HWND, class: PCWSTR, text: &str, style: u32, id: usize) -> HWND {
    unsafe {
        let w = wide_z(text);
        let h = wm::CreateWindowExW(
            wm::WINDOW_EX_STYLE(0),
            class,
            PCWSTR(w.as_ptr()),
            wm::WS_CHILD | wm::WINDOW_STYLE(style),
            0,
            0,
            0,
            0,
            parent,
            wm::HMENU(id as *mut c_void),
            GetModuleHandleW(None).unwrap_or_default(),
            None,
        )
        .unwrap_or_default();
        // WM_SETFONT
        wm::SendMessageW(h, 0x0030, WPARAM(FONT.get() as usize), LPARAM(1));
        h
    }
}

/// Gọi một lần khi tạo cửa sổ chính.
pub fn create(main: HWND) {
    unsafe {
        let class = wm::WNDCLASSEXW {
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
            hCursor: wm::LoadCursorW(None, wm::IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubLog"),
            ..Default::default()
        };
        wm::RegisterClassExW(&class);
        // 0x80 = ES_AUTOHSCROLL, 0x00800000 = WS_BORDER
        let id = ini_get("place_id").unwrap_or_default();
        let game = child(main, w!("EDIT"), &id, 0x80, ID_GAME_BOX);
        GAME.set(game.0 as isize);
        add_hint(game);
        let _ = wm::ShowWindow(game, wm::SW_SHOWNA);
        let panel = child(main, w!("RobloxHubLog"), "", wm::WS_CLIPCHILDREN.0, 1024);
        PANEL.set(panel.0 as isize);
        let filter = child(panel, w!("EDIT"), "", 0x80 | 0x0080_0000, ID_FILTER);
        FILTER.set(filter.0 as isize);
        add_hint(filter);
        let _ = wm::ShowWindow(filter, wm::SW_SHOWNA);
        wm::SetTimer(panel, 1, 1000, None);
    }
}

pub fn place_game_box(x: i32, y: i32, w: i32, h: i32) {
    FRAME.set((x, y, x + w, y + h));
    unsafe {
        // Ô nhập một dòng không tự canh giữa dọc, nên đặt nó thấp bằng dòng chữ, giữa khung.
        let edit = hwnd_of(GAME.get());
        let s = scale_of(edit);
        let pad = (10.0 * s) as i32;
        let th = (18.0 * s) as i32;
        let _ = wm::MoveWindow(edit, x + pad, y + (h - th) / 2, w - 2 * pad, th, true);
    }
}

pub fn game_frame() -> RECT {
    let (left, top, right, bottom) = FRAME.get();
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

/// EDIT có vẽ thêm chữ gợi ý khi trống (EM_SETCUEBANNER cần manifest nên không hiện).
unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let old = std::mem::transmute::<isize, wm::WNDPROC>(EDIT_PROC.get());
        let result = wm::CallWindowProcW(old, hwnd, msg, wp, lp);
        if msg == wm::WM_PAINT && wm::GetWindowTextLengthW(hwnd) == 0 {
            let hint = if hwnd.0 as isize == GAME.get() {
                "Nhập ID hoặc link game"
            } else {
                "Lọc dòng"
            };
            let mut rc = RECT::default();
            let _ = wm::GetClientRect(hwnd, &mut rc);
            rc.left += 3;
            let hdc = gdi::GetDC(hwnd);
            draw_text(
                hdc,
                hint,
                &rc,
                c_muted(),
                false,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            gdi::ReleaseDC(hwnd, hdc);
        }
        result
    }
}

unsafe fn add_hint(edit: HWND) {
    unsafe {
        let old = wm::SetWindowLongPtrW(edit, wm::GWLP_WNDPROC, edit_proc as *const () as isize);
        EDIT_PROC.set(old);
    }
}

pub fn place_panel(x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let panel = hwnd_of(PANEL.get());
        if OPEN.get() {
            let _ = wm::MoveWindow(panel, x, y, w, h, true);
            let _ = wm::ShowWindow(panel, wm::SW_SHOWNA);
            refresh();
            let _ = gdi::InvalidateRect(panel, None, false);
        } else {
            let _ = wm::ShowWindow(panel, wm::SW_HIDE);
        }
    }
}

pub fn toggle() {
    OPEN.set(!OPEN.get());
    with_state(layout);
}

/// Chỉ lấy phần log từ lần "Hub khởi động" gần nhất (file log vẫn giữ các phiên cũ).
fn current_session(log: &str) -> &str {
    let start = log
        .rfind("] Hub khởi động")
        .map_or(0, |i| log[..i].rfind('\n').map_or(0, |n| n + 1));
    &log[start..]
}

fn refresh() {
    let text = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::read_to_string(p.with_file_name("roblox-hub.log")).ok())
        .unwrap_or_default();
    let text = current_session(&text).to_string();
    if TEXT.with(|t| *t.borrow() != text) {
        if text.lines().count() < CLEARED.get() {
            CLEARED.set(0);
        }
        TEXT.with(|t| *t.borrow_mut() = text);
        repaint();
    }
}

fn repaint() {
    unsafe {
        let _ = gdi::InvalidateRect(hwnd_of(PANEL.get()), None, false);
    }
}

/// 1 = thông tin, 2 = cảnh báo, 3 = lỗi.
fn level(line: &str) -> usize {
    let l = line.to_lowercase();
    if l.contains("lỗi") || l.contains("không được") || l.contains("panic") {
        3
    } else if l.contains("cảnh báo") || l.contains("biến mất") {
        2
    } else {
        1
    }
}

fn visible_lines() -> Vec<String> {
    let needle = window_text(FILTER.get()).to_lowercase();
    let tab = TAB.get();
    TEXT.with(|t| {
        t.borrow()
            .lines()
            .skip(CLEARED.get())
            .filter(|l| tab == 0 || level(l) == tab)
            .filter(|l| l.to_lowercase().contains(&needle))
            .map(String::from)
            .collect()
    })
}

/// Vị trí các tab và ba nút (Chép, Xóa, Đóng) trên thanh đầu khung.
fn header(panel: HWND, width: i32) -> ([RECT; 4], [RECT; 3]) {
    let s = scale_of(panel);
    let px = |v: i32| (v as f32 * s) as i32;
    let r = |x: i32, w: i32| RECT {
        left: x,
        top: px(5),
        right: x + w,
        bottom: px(29),
    };
    let tabs = [
        r(px(80), px(64)),
        r(px(146), px(80)),
        r(px(228), px(80)),
        r(px(310), px(46)),
    ];
    let buttons = [
        r(width - px(164), px(52)),
        r(width - px(108), px(52)),
        r(width - px(52), px(44)),
    ];
    (tabs, buttons)
}

fn paint(panel: HWND) {
    unsafe {
        let mut ps = gdi::PAINTSTRUCT::default();
        let screen = gdi::BeginPaint(panel, &mut ps);
        let mut rc = RECT::default();
        let _ = wm::GetClientRect(panel, &mut rc);
        let hdc = gdi::CreateCompatibleDC(screen);
        let bmp = gdi::CreateCompatibleBitmap(screen, rc.right.max(1), rc.bottom.max(1));
        let old = gdi::SelectObject(hdc, bmp);
        let s = scale_of(panel);
        let px = |v: i32| (v as f32 * s) as i32;
        fill(hdc, &rc, c_panel());
        fill(hdc, &RECT { bottom: 1, ..rc }, c_border());
        fill(
            hdc,
            &RECT {
                top: px(34),
                bottom: px(34) + 1,
                ..rc
            },
            c_border(),
        );
        let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
        let title = RECT {
            left: px(14),
            top: 0,
            right: px(80),
            bottom: px(34),
        };
        draw_text(
            hdc,
            "Nhật ký",
            &title,
            c_text(),
            true,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let (tabs, buttons) = header(panel, rc.right);
        for (i, r) in tabs.iter().enumerate() {
            let on = TAB.get() == i;
            if on {
                round_box(hdc, r, px(8), c_btn_down(), c_btn_down());
            }
            draw_text(
                hdc,
                TABS[i],
                r,
                if on { c_text() } else { c_muted() },
                on,
                center,
            );
        }
        for (r, label) in buttons.iter().zip(["Chép", "Xóa", "✕"]) {
            draw_text(hdc, label, r, c_muted(), false, center);
        }
        let lines = visible_lines();
        let row = px(20);
        let fit = ((rc.bottom - px(40)) / row).max(1) as usize;
        let scroll = SCROLL.get().min(lines.len().saturating_sub(fit));
        SCROLL.set(scroll);
        let end = lines.len() - scroll;
        let mut y = px(38);
        let first = end.saturating_sub(fit);
        FIRST.set(first);
        for (i, line) in lines[first..end].iter().enumerate() {
            if selected().is_some_and(|(a, b)| (a..=b).contains(&(first + i))) {
                let r = RECT {
                    left: px(6),
                    top: y,
                    right: rc.right - px(6),
                    bottom: y + row,
                };
                fill(hdc, &r, c_btn_down());
            }
            let (time, msg) = line.split_once("] ").unwrap_or(("", line));
            let color = match level(line) {
                3 => c_red(),
                2 => c_purple(),
                _ => c_green(),
            };
            let flags = DT_LEFT | DT_VCENTER | DT_SINGLELINE | gdi::DT_NOPREFIX;
            let t = RECT {
                left: px(14),
                top: y,
                right: px(94),
                bottom: y + row,
            };
            draw_text(
                hdc,
                time.trim_start_matches('[').trim(),
                &t,
                c_muted(),
                false,
                flags,
            );
            let m = RECT {
                left: px(96),
                right: rc.right - px(10),
                ..t
            };
            draw_text(hdc, msg, &m, color, false, flags | gdi::DT_END_ELLIPSIS);
            y += row;
        }
        let _ = gdi::BitBlt(screen, 0, 0, rc.right, rc.bottom, hdc, 0, 0, gdi::SRCCOPY);
        gdi::SelectObject(hdc, old);
        let _ = gdi::DeleteObject(bmp);
        let _ = gdi::DeleteDC(hdc);
        let _ = gdi::EndPaint(panel, &ps);
    }
}

/// Chép các dòng đang hiện: đưa vào một ô EDIT ẩn rồi gửi WM_COPY.
fn copy(panel: HWND) {
    unsafe {
        let mut lines = visible_lines();
        if let Some((a, b)) = selected().filter(|(_, b)| *b < lines.len()) {
            lines = lines[a..=b].to_vec();
        }
        let text = lines.join("\r\n");
        // 0x4 = ES_MULTILINE
        let tmp = child(panel, w!("EDIT"), &text, 0x4, 0);
        // EM_SETSEL (chọn hết) rồi WM_COPY
        wm::SendMessageW(tmp, 0x00B1, WPARAM(0), LPARAM(-1));
        wm::SendMessageW(tmp, 0x0301, WPARAM(0), LPARAM(0));
        let _ = wm::DestroyWindow(tmp);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            wm::WM_PAINT => paint(hwnd),
            wm::WM_ERASEBKGND => return LRESULT(1),
            wm::WM_TIMER => {
                if OPEN.get() {
                    refresh();
                }
            }
            wm::WM_SIZE => {
                let s = scale_of(hwnd);
                let px = |v: i32| (v as f32 * s) as i32;
                let width = (lp.0 & 0xFFFF) as i32;
                let w = px(190);
                let _ = wm::MoveWindow(
                    hwnd_of(FILTER.get()),
                    width - px(172) - w,
                    px(6),
                    w,
                    px(22),
                    true,
                );
            }
            // EN_CHANGE của ô lọc
            wm::WM_COMMAND if wp.0 & 0xFFFF == ID_FILTER && wp.0 >> 16 == 0x300 => {
                SCROLL.set(0);
                SEL.set(None);
                let _ = gdi::InvalidateRect(hwnd_of(FILTER.get()), None, true);
                repaint();
            }
            wm::WM_CTLCOLOREDIT => return edit_colors(wp),
            wm::WM_MOUSEWHEEL => {
                // Cộng dồn: một nấc chuột (120) = 2 dòng, touchpad gửi số nhỏ thì đi từ từ.
                let total = WHEEL.get() + ((wp.0 >> 16) as u16 as i16) as i32;
                let lines = total / 60;
                WHEEL.set(total % 60);
                if lines != 0 {
                    SCROLL.set(SCROLL.get().saturating_add_signed(lines as isize));
                    repaint();
                }
            }
            wm::WM_MOUSEMOVE if DRAG.get() => {
                let y = (lp.0 >> 16 & 0xFFFF) as i16 as i32;
                if let (Some((start, _)), Some(i)) = (SEL.get(), line_at(hwnd, y)) {
                    SEL.set(Some((start, i)));
                    repaint();
                }
            }
            wm::WM_LBUTTONUP => {
                DRAG.set(false);
                let _ = km::ReleaseCapture();
            }
            // Ctrl+C
            wm::WM_KEYDOWN if wp.0 == 0x43 && km::GetKeyState(0x11) < 0 => copy(hwnd),
            wm::WM_LBUTTONDOWN => {
                let (x, y) = (
                    (lp.0 & 0xFFFF) as i16 as i32,
                    (lp.0 >> 16 & 0xFFFF) as i16 as i32,
                );
                let mut rc = RECT::default();
                let _ = wm::GetClientRect(hwnd, &mut rc);
                let (tabs, buttons) = header(hwnd, rc.right);
                let hit = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
                if let Some(i) = tabs.iter().position(hit) {
                    TAB.set(i);
                    SEL.set(None);
                    SCROLL.set(0);
                    repaint();
                } else if hit(&buttons[0]) {
                    copy(hwnd);
                } else if hit(&buttons[1]) {
                    // Chỉ xóa khỏi khung đang xem, file log vẫn giữ nguyên.
                    SEL.set(None);
                    CLEARED.set(TEXT.with(|t| t.borrow().lines().count()));
                    repaint();
                } else if hit(&buttons[2]) {
                    toggle();
                } else if let Some(i) = line_at(hwnd, y) {
                    let _ = km::SetFocus(hwnd);
                    km::SetCapture(hwnd);
                    DRAG.set(true);
                    SEL.set(Some((i, i)));
                    repaint();
                }
            }
            _ => return wm::DefWindowProcW(hwnd, msg, wp, lp),
        }
        LRESULT(0)
    }
}
