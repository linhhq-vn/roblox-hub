//! Danh sách xổ xuống ngay dưới nút, vẽ theo chủ đề. Bấm lại nút, bấm ra ngoài hoặc Esc thì đóng.

use std::cell::{Cell, RefCell};
use std::time::Instant;

use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;

use super::*;

#[derive(Clone)]
pub struct Item {
    pub id: usize,
    pub text: String,
    pub checked: bool,
    /// Hiện mờ, không chọn được.
    pub disabled: bool,
    /// Kẻ một đường ngăn phía trên mục này.
    pub separated: bool,
    /// Menu con mở bên cạnh, menu mẹ vẫn giữ.
    pub sub: Vec<Item>,
}

impl Item {
    pub fn new(id: usize, text: impl Into<String>) -> Self {
        Item { id, text: text.into(), checked: false, disabled: false, separated: false, sub: Vec::new() }
    }
}

/// Số dòng hiện cùng lúc; nhiều hơn thì lăn chuột.
const ROWS: usize = 12;

/// 0 = menu mẹ, 1 = menu con.
#[derive(Default)]
struct Level {
    window: isize,
    items: Vec<Item>,
    first: usize,
    hover: Option<usize>,
}

thread_local! {
    static LEVELS: RefCell<[Level; 2]> = RefCell::new(Default::default());
    /// Mục của menu mẹ đang mở menu con.
    static PARENT: Cell<usize> = const { Cell::new(0) };
    static PICKED: Cell<Option<usize>> = const { Cell::new(None) };
    static DONE: Cell<bool> = const { Cell::new(false) };
    static HELD: Cell<bool> = const { Cell::new(false) };
    /// Đang kéo thanh cuộn: chỗ nắm trên nút kéo.
    static BAR: Cell<Option<i32>> = const { Cell::new(None) };
    static TRIGGER: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    /// Vừa đóng do nhấn chuột vào chính nút mở: cú nhấn đó không được mở lại.
    static SKIP: Cell<Option<(RECT, Instant)>> = const { Cell::new(None) };
    /// Menu khay: chừa dải trang trí theo mùa ở trên.
    static FESTIVE: Cell<bool> = const { Cell::new(false) };
}

fn banner(s: f32) -> i32 {
    if FESTIVE.get() && crate::decor::has_menu_art() { (46.0 * s) as i32 } else { 0 }
}

fn with<R>(level: usize, f: impl FnOnce(&mut Level) -> R) -> R {
    LEVELS.with(|l| f(&mut l.borrow_mut()[level]))
}

fn window_of(level: usize) -> HWND {
    hwnd_of(with(level, |l| l.window))
}

pub fn is_open() -> bool {
    with(0, |l| l.window != 0)
}

/// Yêu cầu đóng; vòng lặp trong `show` sẽ hủy cửa sổ.
pub fn close() {
    if is_open() {
        DONE.set(true);
        unsafe {
            let _ = wm::PostMessageW(window_of(0), wm::WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
}

fn to_screen(window: HWND, r: RECT) -> RECT {
    let mut a = POINT { x: r.left, y: r.top };
    let mut b = POINT { x: r.right, y: r.bottom };
    unsafe {
        let _ = gdi::ClientToScreen(window, &mut a);
        let _ = gdi::ClientToScreen(window, &mut b);
    }
    RECT { left: a.x, top: a.y, right: b.x, bottom: b.y }
}

fn row_height(s: f32) -> i32 {
    (32.0 * s) as i32
}

fn padding(s: f32) -> i32 {
    (4.0 * s) as i32
}

fn text_width(window: HWND, text: &str) -> i32 {
    let text = wide(text);
    let mut size = windows::Win32::Foundation::SIZE::default();
    unsafe {
        let dc = gdi::GetDC(window);
        let old = gdi::SelectObject(dc, gdi::HFONT(FONT_FULL.get() as *mut c_void));
        let _ = gdi::GetTextExtentPoint32W(dc, &text, &mut size);
        gdi::SelectObject(dc, old);
        gdi::ReleaseDC(window, dc);
    }
    size.cx
}

/// Bề rộng và cao của một menu.
fn size(owner: HWND, items: &[Item]) -> (i32, i32) {
    let s = scale_of(owner);
    let widest = items.iter().map(|i| text_width(owner, &i.text)).max().unwrap_or(0);
    // Danh sách dài thì chừa thêm chỗ cho thanh cuộn.
    let extra = if items.len() > ROWS { (10.0 * s) as i32 } else { 0 };
    let width = (widest + (52.0 * s) as i32 + extra).max((200.0 * s) as i32);
    let lines = items.iter().filter(|i| i.separated).count() as i32;
    let height = items.len().min(ROWS) as i32 * row_height(s)
        + lines * padding(s) * 2
        + padding(s) * 2
        + banner(s);
    (width, height)
}

fn work_area(at: &RECT) -> RECT {
    let mut monitor = gdi::MONITORINFO {
        cbSize: std::mem::size_of::<gdi::MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let screen = gdi::MonitorFromRect(at, gdi::MONITOR_DEFAULTTONEAREST);
        let _ = gdi::GetMonitorInfoW(screen, &mut monitor);
    }
    monitor.rcWork
}

/// Tạo cửa sổ cho một menu và ghi vào `level`.
fn create(level: usize, owner: HWND, items: Vec<Item>, x: i32, y: i32, ex: wm::WINDOW_EX_STYLE) -> Option<HWND> {
    let (width, height) = size(owner, &items);
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        with(level, |l| *l = Level { items, ..Default::default() });
        let window = wm::CreateWindowExW(
            wm::WS_EX_TOOLWINDOW | wm::WS_EX_TOPMOST | ex,
            w!("RobloxHubDropdown"),
            PCWSTR::null(),
            wm::WS_POPUP,
            x,
            y,
            width,
            height,
            owner,
            None,
            instance,
            None,
        )
        .ok()?;
        with(level, |l| l.window = window.0 as isize);
        ui::round_window(window);
        Some(window)
    }
}

fn close_sub() {
    let window = window_of(1);
    with(1, |l| *l = Level::default());
    unsafe {
        if wm::IsWindow(window).as_bool() {
            let _ = wm::DestroyWindow(window);
        }
    }
}

/// Mở menu con của mục `index`, bên trái menu mẹ; hết chỗ thì bên phải.
fn open_sub(index: usize) {
    if window_of(1) != HWND::default() && PARENT.get() == index {
        return;
    }
    close_sub();
    let parent = window_of(0);
    let Some(items) = with(0, |l| l.items.get(index).map(|i| i.sub.clone())) else {
        return;
    };
    let Some(row) = layout(parent).into_iter().find(|r| r.0 == index).map(|r| r.1) else {
        return;
    };
    if items.is_empty() {
        return;
    }
    unsafe {
        let owner = wm::GetWindow(parent, wm::GW_OWNER).unwrap_or_default();
        let (width, height) = size(owner, &items);
        let mut at = RECT::default();
        let _ = wm::GetWindowRect(parent, &mut at);
        let work = work_area(&at);
        let s = scale_of(owner);
        let left = at.left - width + padding(s);
        let x = if left >= work.left { left } else { at.right - padding(s) };
        let y = (to_screen(parent, row).top - padding(s)).min(work.bottom - height).max(work.top);
        PARENT.set(index);
        // NOACTIVATE: menu mẹ giữ focus và bàn phím.
        if let Some(child) = create(1, owner, items, x, y, wm::WS_EX_NOACTIVATE) {
            let _ = wm::ShowWindow(child, wm::SW_SHOWNA);
        }
    }
}

fn over_menu(p: POINT) -> bool {
    (0..2).any(|level| {
        let mut r = RECT::default();
        let window = window_of(level);
        window != HWND::default()
            && unsafe { wm::GetWindowRect(window, &mut r) }.is_ok()
            && ui::inside(&r, p)
    })
}

/// Nút chuột vừa được nhấn kể từ lần hỏi trước.
fn clicked() -> bool {
    let mut held = false;
    let mut tapped = false;
    for key in [km::VK_LBUTTON, km::VK_RBUTTON, km::VK_MBUTTON] {
        let state = unsafe { km::GetAsyncKeyState(key.0 as i32) };
        held |= state < 0;
        tapped |= state & 1 != 0;
    }
    let before = HELD.replace(held);
    (held && !before) || tapped
}

/// Bấm ngoài mọi menu thì đóng. Cần vì bấm vào ô game hoặc phần không nhận focus của hub
/// không làm menu mất focus.
fn check_outside() {
    if !clicked() || DONE.get() {
        return;
    }
    let mut p = POINT::default();
    unsafe {
        let _ = wm::GetCursorPos(&mut p);
    }
    if !over_menu(p) {
        if ui::inside(&TRIGGER.get(), p) {
            SKIP.set(Some((TRIGGER.get(), Instant::now())));
        }
        close();
    }
}

/// Hiện danh sách tại điểm `at` (tọa độ client của `owner_view`), dùng cho menu chuột phải.
pub fn show_at(owner_view: HWND, at: POINT, items: Vec<Item>) -> Option<usize> {
    let (width, _) = size(unsafe { wm::GetAncestor(owner_view, wm::GA_ROOT) }, &items);
    let button = RECT { left: at.x, top: at.y, right: at.x + width, bottom: at.y };
    let trigger = RECT { left: at.x, top: at.y, right: at.x, bottom: at.y };
    show(owner_view, button, trigger, items)
}

/// Như `show_at` nhưng menu nằm bên trái điểm bấm, dùng cho biểu tượng ở khay.
pub fn show_left_of(owner_view: HWND, at: POINT, items: Vec<Item>) -> Option<usize> {
    let anchor = RECT { left: at.x, top: at.y, right: at.x, bottom: at.y };
    FESTIVE.set(true);
    let picked = show(owner_view, anchor, anchor, items);
    FESTIVE.set(false);
    picked
}

/// Hiện danh sách dưới `button`, chờ người dùng chọn. `trigger` là vùng bấm để mở (bấm lại
/// vào đó thì đóng). Cả hai theo tọa độ client của `owner_view`.
pub fn show(owner_view: HWND, button: RECT, trigger: RECT, items: Vec<Item>) -> Option<usize> {
    let trigger = to_screen(owner_view, trigger);
    if let Some((r, at)) = SKIP.take()
        && r == trigger
        && at.elapsed().as_millis() < 1500
    {
        return None;
    }
    if is_open() {
        close();
        return None;
    }
    if items.is_empty() {
        return None;
    }
    unsafe {
        let owner = wm::GetAncestor(owner_view, wm::GA_ROOT);
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = wm::WNDCLASSEXW {
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            style: wm::CS_DROPSHADOW,
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            hCursor: wm::LoadCursorW(None, wm::IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubDropdown"),
            ..Default::default()
        };
        wm::RegisterClassExW(&class);

        let s = scale_of(owner);
        let anchor = to_screen(owner_view, button);
        let (width, height) = size(owner, &items);
        let work = work_area(&anchor);
        let x = (anchor.right - width).min(work.right - width).max(work.left);
        let below = anchor.bottom + padding(s);
        // Không đủ chỗ phía dưới thì xổ lên trên.
        let y = if below + height > work.bottom {
            (anchor.top - padding(s) - height).max(work.top)
        } else {
            below
        };

        PICKED.set(None);
        DONE.set(false);
        BAR.set(None);
        TRIGGER.set(trigger);
        let window = create(0, owner, items, x, y, wm::WINDOW_EX_STYLE(0))?;
        let _ = wm::ShowWindow(window, wm::SW_SHOW);
        let _ = wm::SetForegroundWindow(window);
        // Xóa dấu của cú nhấn vừa mở menu.
        HELD.set(true);
        clicked();
        wm::SetTimer(window, 1, 20, None);

        let mut msg = wm::MSG::default();
        while !DONE.get() && wm::IsWindow(window).as_bool() && wm::IsWindowVisible(window).as_bool()
        {
            let got = wm::GetMessageW(&mut msg, None, 0, 0).0;
            if got <= 0 {
                // 0 = WM_QUIT: trả lại cho vòng lặp chính.
                if got == 0 {
                    wm::PostQuitMessage(msg.wParam.0 as i32);
                }
                break;
            }
            let _ = wm::TranslateMessage(&msg);
            wm::DispatchMessageW(&msg);
        }
        close_sub();
        // Chọn xong hoặc Esc thì trả foreground; bấm ra ngoài thì để nguyên.
        if wm::GetForegroundWindow() == window {
            let _ = wm::SetForegroundWindow(owner);
        }
        with(0, |l| *l = Level::default());
        if wm::IsWindow(window).as_bool() {
            let _ = wm::DestroyWindow(window);
        }
    }
    PICKED.take()
}

fn level_of(hwnd: HWND) -> usize {
    usize::from(hwnd == window_of(1))
}

/// (mục, khung của mục) đang hiện, theo tọa độ client của danh sách.
fn layout(hwnd: HWND) -> Vec<(usize, RECT)> {
    let s = scale_of(hwnd);
    let mut rc = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(hwnd, &mut rc);
    }
    with(level_of(hwnd), |l| {
        let gutter = if l.items.len() > ROWS { (10.0 * s) as i32 } else { 0 };
        let mut top = padding(s) + banner(s);
        let first = l.first;
        l.items
            .iter()
            .enumerate()
            .skip(first)
            .take(ROWS)
            .map(|(i, item)| {
                if item.separated {
                    top += padding(s) * 2;
                }
                let r = RECT {
                    left: padding(s),
                    top,
                    right: rc.right - padding(s) - gutter,
                    bottom: top + row_height(s),
                };
                top = r.bottom;
                (i, r)
            })
            .collect()
    })
}

fn draw(hdc: gdi::HDC, hwnd: HWND, rc: RECT) {
    let s = scale_of(hwnd);
    let px = |v: f32| (v * s) as i32;
    unsafe {
        fill(hdc, &rc, c_panel());
        // Viền đi theo góc mà Windows cắt cho menu.
        ui::round_box(hdc, &rc, px(ui::BUTTON), c_panel(), c_soft());
    }
    if banner(s) > 0 {
        crate::decor::tray_menu(hdc, rc, s, banner(s));
    }
    let format = gdi::DT_LEFT | gdi::DT_VCENTER | gdi::DT_SINGLELINE | gdi::DT_NOPREFIX;
    let level = level_of(hwnd);
    let open = (level == 0 && window_of(1) != HWND::default()).then(|| PARENT.get());
    for (i, r) in layout(hwnd) {
        with(level, |l| {
            let item = &l.items[i];
            let hover = !item.disabled && (l.hover == Some(i) || open == Some(i));
            unsafe {
                if item.separated {
                    let y = r.top - padding(s);
                    let line = RECT { left: r.left + px(6.0), top: y, right: r.right - px(6.0), bottom: y + 1 };
                    fill(hdc, &line, c_soft());
                }
                if hover {
                    ui::round_box(hdc, &r, px(ui::BUTTON), c_btn_down(), c_btn_down());
                }
                if item.checked {
                    let mark = RECT { left: r.left + px(10.0), ..r };
                    draw_text(hdc, "✓", &mark, c_accent(), true, format);
                }
                let text = RECT { left: r.left + px(30.0), right: r.right - px(8.0), ..r };
                let color = if item.disabled {
                    mix(c_muted(), c_panel(), 50)
                } else if item.checked {
                    c_accent()
                } else {
                    c_text()
                };
                draw_text(hdc, &item.text, &text, color, item.checked, format);
            }
        });
    }
    if banner(s) > 0 {
        crate::decor::tray_menu_foot(hdc, rc, s, row_height(s));
    }
    if let Some(bar) = scroll_bar(level, rc, s) {
        bar.draw(hdc);
    }
}

/// Thanh cuộn bên phải, chỉ có khi danh sách dài hơn số dòng hiện được.
fn scroll_bar(level: usize, rc: RECT, s: f32) -> Option<ui::Bar> {
    let (len, first) = with(level, |l| (l.items.len() as i32, l.first as i32));
    let (pad, row) = (padding(s), row_height(s));
    let track = RECT {
        left: rc.right - (9.0 * s) as i32,
        top: rc.top + pad + banner(s),
        right: rc.right - (3.0 * s) as i32,
        bottom: rc.bottom - pad,
    };
    ui::Bar::new(track, len * row, ROWS as i32 * row, first * row, s)
}

fn bar_of(hwnd: HWND) -> Option<ui::Bar> {
    let mut rc = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(hwnd, &mut rc);
    }
    scroll_bar(level_of(hwnd), rc, scale_of(hwnd))
}

fn drag_bar(hwnd: HWND, y: i32, grab: i32) {
    let Some(bar) = bar_of(hwnd) else {
        return;
    };
    let level = level_of(hwnd);
    if level == 0 {
        close_sub();
    }
    let row = row_height(scale_of(hwnd)).max(1);
    with(level, |l| {
        let last = l.items.len().saturating_sub(ROWS);
        l.first = (((bar.pos(y, grab) + row / 2) / row) as usize).min(last);
        l.hover = None;
    });
    repaint(hwnd);
}

fn item_at(hwnd: HWND, lp: LPARAM) -> Option<usize> {
    let p = POINT {
        x: (lp.0 & 0xFFFF) as i16 as i32,
        y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
    };
    layout(hwnd).into_iter().find(|(_, r)| ui::inside(r, p)).map(|(i, _)| i)
}

/// Chọn một mục; mục có menu con thì mở menu con.
fn choose(level: usize, index: usize) {
    let found = with(level, |l| l.items.get(index).filter(|i| !i.disabled).map(|i| (i.id, !i.sub.is_empty())));
    let Some((id, has_sub)) = found else {
        return;
    };
    if has_sub {
        open_sub(index);
        repaint(window_of(0));
    } else {
        PICKED.set(Some(id));
        close();
    }
}

fn repaint(hwnd: HWND) {
    unsafe {
        let _ = gdi::InvalidateRect(hwnd, None, false);
    }
}

fn key_down(key: km::VIRTUAL_KEY) {
    // Phím đi vào menu con khi trong đó đang có mục được chọn.
    let level = usize::from(with(1, |l| l.window != 0 && l.hover.is_some()));
    let (len, first, hover) = with(level, |l| (l.items.len(), l.first, l.hover));
    if key == km::VK_ESCAPE {
        if window_of(1) != HWND::default() {
            close_sub();
            repaint(window_of(0));
        } else {
            close();
        }
    } else if key == km::VK_RETURN {
        if let Some(i) = hover {
            choose(level, i);
        }
    } else if (key == km::VK_LEFT || key == km::VK_RIGHT) && level == 0 {
        if let Some(i) = hover {
            open_sub(i);
            with(1, |l| l.hover = (l.window != 0).then_some(0));
            repaint(window_of(1));
        }
    } else if key == km::VK_LEFT || key == km::VK_RIGHT {
        close_sub();
        repaint(window_of(0));
    } else if (key == km::VK_DOWN || key == km::VK_UP) && len > 0 {
        let next = match hover {
            None => first,
            Some(i) if key == km::VK_DOWN => (i + 1) % len,
            Some(i) => (i + len - 1) % len,
        };
        with(level, |l| {
            l.hover = Some(next);
            if next < l.first {
                l.first = next;
            } else if next >= l.first + ROWS {
                l.first = next + 1 - ROWS;
            }
        });
        repaint(window_of(level));
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let level = level_of(hwnd);
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_PAINT => {
                ui::buffered(hwnd, |hdc, rc| with_full_fonts(|| draw(hdc, hwnd, rc)));
                LRESULT(0)
            }
            // MA_NOACTIVATE cho menu con.
            wm::WM_MOUSEACTIVATE if level == 1 => LRESULT(3),
            wm::WM_LBUTTONDOWN => {
                let p = POINT {
                    x: (lp.0 & 0xFFFF) as i16 as i32,
                    y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
                };
                if let Some(bar) = bar_of(hwnd).filter(|b| b.hit(p)) {
                    let grab = bar.grab(p.y);
                    km::SetCapture(hwnd);
                    BAR.set(Some(grab));
                    drag_bar(hwnd, p.y, grab);
                }
                LRESULT(0)
            }
            wm::WM_CAPTURECHANGED => {
                BAR.set(None);
                LRESULT(0)
            }
            wm::WM_SETCURSOR
                if ui::hand_if(hwnd, wp.0, |p| {
                    bar_of(hwnd).is_some_and(|b| b.hit(p)) || layout(hwnd).into_iter().any(|(i, r)| ui::inside(&r, p) && with(level, |l| l.items.get(i).is_some_and(|x| !x.disabled)))
                }) => LRESULT(1),
            wm::WM_TIMER => {
                check_outside();
                LRESULT(0)
            }
            wm::WM_MOUSEMOVE => {
                if let Some(grab) = BAR.get() {
                    drag_bar(hwnd, (lp.0 >> 16 & 0xFFFF) as i16 as i32, grab);
                    return LRESULT(0);
                }
                let now = item_at(hwnd, lp);
                if with(level, |l| std::mem::replace(&mut l.hover, now)) != now {
                    // Rê sang mục khác của menu mẹ: đổi hoặc đóng menu con.
                    if level == 0
                        && let Some(i) = now
                    {
                        if with(0, |l| l.items[i].sub.is_empty()) {
                            close_sub();
                        } else {
                            open_sub(i);
                        }
                    }
                    repaint(hwnd);
                }
                LRESULT(0)
            }
            wm::WM_LBUTTONUP => {
                if BAR.take().is_some() {
                    let _ = km::ReleaseCapture();
                    return LRESULT(0);
                }
                if let Some(i) = item_at(hwnd, lp) {
                    choose(level, i);
                }
                LRESULT(0)
            }
            wm::WM_MOUSEWHEEL => {
                let up = ((wp.0 >> 16) as u16 as i16) > 0;
                close_sub();
                with(0, |l| {
                    let last = l.items.len().saturating_sub(ROWS);
                    l.first = if up { l.first.saturating_sub(1) } else { (l.first + 1).min(last) };
                    l.hover = None;
                });
                repaint(window_of(0));
                LRESULT(0)
            }
            wm::WM_KEYDOWN => {
                key_down(km::VIRTUAL_KEY(wp.0 as u16));
                LRESULT(0)
            }
            // WA_INACTIVE: chuyển sang cửa sổ khác (ví dụ Alt+Tab).
            wm::WM_ACTIVATE if level == 0 && wp.0 & 0xFFFF == 0 => {
                if !DONE.get() {
                    let mut p = POINT::default();
                    let _ = wm::GetCursorPos(&mut p);
                    let pressed = km::GetAsyncKeyState(km::VK_LBUTTON.0 as i32) < 0;
                    if pressed && ui::inside(&TRIGGER.get(), p) {
                        SKIP.set(Some((TRIGGER.get(), Instant::now())));
                    }
                    close();
                }
                LRESULT(0)
            }
            _ => wm::DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
