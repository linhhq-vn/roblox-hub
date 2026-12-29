// src/system_window.rs — ô ID game trên thanh công cụ và khung Nhật ký ở đáy hub.
use super::*;
use std::cell::Cell;
use std::sync::Arc;
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::UI::WindowsAndMessaging as wm;

use windows::Win32::UI::Input::KeyboardAndMouse as km;

pub const ID_GAME_BOX: usize = 1022;
const ID_FILTER: usize = 1023;
const TABS: [&str; 5] = ["Tất cả", "Thông tin", "Cảnh báo", "Lỗi", "Thao tác"];

thread_local! {
    static PANEL: Cell<isize> = const { Cell::new(0) };
    static GAME: Cell<isize> = const { Cell::new(0) };
    static FILTER: Cell<isize> = const { Cell::new(0) };
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static TAB: Cell<usize> = const { Cell::new(0) };
    /// Đoạn đang tô: (chỗ bắt đầu kéo, chỗ hiện tại), mỗi chỗ là (dòng, ký tự).
    static SEL: Cell<Option<(Pos, Pos)>> = const { Cell::new(None) };
    static DRAG: Cell<bool> = const { Cell::new(false) };
    /// Đang kéo thanh cuộn: chỗ nắm trên nút kéo.
    static BAR: Cell<Option<i32>> = const { Cell::new(None) };
    /// (số dòng đang lọc, số dòng vừa khung) của lần vẽ gần nhất.
    static SIZE: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    static WHEEL: Cell<i32> = const { Cell::new(0) };
    static FIRST: Cell<usize> = const { Cell::new(0) };
    static SCROLL: Cell<usize> = const { Cell::new(0) };
    static CLEARED: Cell<usize> = const { Cell::new(0) };
    static TEXT: RefCell<String> = const { RefCell::new(String::new()) };
    static LOG_GENERATION: Cell<u64> = const { Cell::new(0) };
    static LOG_CACHE: RefCell<Option<(u64, String, usize, usize, bool, Arc<Vec<String>>)>> = const { RefCell::new(None) };
    static FRAME: Cell<(i32, i32, i32, i32)> = const { Cell::new((0, 0, 0, 0)) };
    static SEARCH: Cell<isize> = const { Cell::new(0) };
    static JOB: Cell<isize> = const { Cell::new(0) };
    static EDIT_PROC: Cell<isize> = const { Cell::new(0) };
}

/// Ô tìm tài khoản ở sidebar, dùng chung kiểu và chữ gợi ý với các ô nhập khác.
pub fn search_box(parent: HWND, id: usize) -> HWND {
    unsafe {
        let edit = child(parent, w!("EDIT"), "", 0x80, id);
        SEARCH.set(edit.0 as isize);
        add_hint(edit);
        let _ = wm::ShowWindow(edit, wm::SW_SHOWNA);
        edit
    }
}

/// Ô nhập Job ID server ở sidebar.
pub fn job_box(parent: HWND, id: usize) -> HWND {
    unsafe {
        let edit = child(parent, w!("EDIT"), "", 0x80, id);
        JOB.set(edit.0 as isize);
        add_hint(edit);
        let _ = wm::ShowWindow(edit, wm::SW_SHOWNA);
        edit
    }
}

/// Gọi trong vòng lặp thông điệp. Ô nhập đang có con trỏ thì: bấm chuột ra chỗ khác
/// trong hub hoặc Enter là thoát ô; Esc ở ô tìm thì xóa chữ rồi thoát.
/// true = đã xử lý, không chuyển tiếp nữa.
pub fn leave_input(msg: &wm::MSG, main: HWND) -> bool {
    let focus = unsafe { km::GetFocus() };
    let raw = focus.0 as isize;
    if raw == 0 || ![GAME.get(), FILTER.get(), SEARCH.get(), JOB.get()].contains(&raw) {
        return false;
    }
    let clicked = matches!(
        msg.message,
        wm::WM_LBUTTONDOWN | wm::WM_RBUTTONDOWN | wm::WM_MBUTTONDOWN | wm::WM_NCLBUTTONDOWN
    ) && msg.hwnd != focus;
    let key = if msg.message == wm::WM_KEYDOWN && msg.hwnd == focus { msg.wParam.0 } else { 0 };
    if key == 0x1B && raw == SEARCH.get() {
        unsafe {
            let _ = wm::SetWindowTextW(focus, w!(""));
        }
    }
    let done = key == 0x0D || key == 0x1B;
    if clicked || done {
        unsafe {
            let _ = km::SetFocus(main);
        }
    }
    // Phím Enter/Esc không chuyển tiếp, để ô nhập không kêu "bíp". Cú bấm vẫn chạy như thường.
    done
}

/// Đặt ID game trên thanh trên (EN_CHANGE sẽ lưu lại).
pub fn set_game(place: &str) {
    let text = wide_z(place);
    unsafe {
        let _ = wm::SetWindowTextW(hwnd_of(GAME.get()), PCWSTR(text.as_ptr()));
    }
}

/// Đổi chủ đề: ô nhập và khung nhật ký là cửa sổ con nên phải tự bảo chúng vẽ lại.
pub fn retheme() {
    for h in [PANEL.get(), GAME.get(), FILTER.get(), SEARCH.get(), JOB.get()] {
        unsafe {
            let _ = gdi::RedrawWindow(
                hwnd_of(h),
                None,
                None,
                gdi::RDW_INVALIDATE | gdi::RDW_UPDATENOW | gdi::RDW_ALLCHILDREN,
            );
        }
    }
}

pub fn refont() {
    for h in [GAME.get(), FILTER.get()] {
        unsafe {
            // WM_SETFONT
            wm::SendMessageW(hwnd_of(h), 0x0030, WPARAM(FONT.get() as usize), LPARAM(1));
        }
    }
}

type Pos = (usize, usize);

/// Đoạn đang tô theo đúng thứ tự trước sau. Bấm mà không kéo thì coi như không tô.
fn selected() -> Option<(Pos, Pos)> {
    SEL.get()
        .filter(|(a, b)| a != b)
        .map(|(a, b)| (a.min(b), a.max(b)))
}

/// Tách dòng log thành giờ và nội dung.
fn split_line(line: &str) -> (&str, &str) {
    let (time, msg) = line.split_once("] ").unwrap_or(("", line));
    (time.trim_start_matches('[').trim(), msg)
}

/// Chữ của một dòng đúng như khi chép ra: "giờ nội dung".
fn line_chars(line: &str) -> Vec<char> {
    let (time, msg) = split_line(line);
    format!("{time} {msg}").chars().collect()
}

fn text_width(hdc: gdi::HDC, chars: &[char]) -> i32 {
    let text: Vec<u16> = chars.iter().collect::<String>().encode_utf16().collect();
    if text.is_empty() {
        return 0;
    }
    let mut size = windows::Win32::Foundation::SIZE::default();
    unsafe {
        let _ = gdi::GetTextExtentPoint32W(hdc, &text, &mut size);
    }
    size.cx
}

/// Hoành độ của ký tự thứ `i`: giờ nằm ở cột trái, nội dung ở cột phải.
fn column_x(hdc: gdi::HDC, s: f32, line: &str, i: usize) -> i32 {
    let px = |v: i32| (v as f32 * s) as i32;
    let chars = line_chars(line);
    let time = split_line(line).0.chars().count();
    let i = i.min(chars.len());
    if i <= time {
        px(14) + text_width(hdc, &chars[..i])
    } else {
        px(96) + text_width(hdc, &chars[time + 1..i])
    }
}

/// Chỗ (dòng trong danh sách đang lọc, ký tự) gần điểm (x, y) nhất.
fn pos_at(panel: HWND, x: i32, y: i32) -> Option<Pos> {
    let s = scale_of(panel);
    let row = (20.0 * s) as i32;
    let top = (38.0 * s) as i32;
    let lines = visible_lines();
    if y < top || lines.is_empty() {
        return None;
    }
    let i = (FIRST.get() + ((y - top) / row) as usize).min(lines.len() - 1);
    let count = line_chars(&lines[i]).len();
    let column = unsafe {
        let hdc = gdi::GetDC(panel);
        let old = gdi::SelectObject(hdc, gdi::HFONT(FONT.get() as *mut c_void));
        let column = (0..=count)
            .min_by_key(|&c| (column_x(hdc, s, &lines[i], c) - x).abs())
            .unwrap_or(0);
        gdi::SelectObject(hdc, old);
        gdi::ReleaseDC(panel, hdc);
        column
    };
    Some((i, column))
}

const EDGE_TIMER: usize = 2;

fn scroll_bar(panel: HWND) -> Option<ui::Bar> {
    let s = scale_of(panel);
    let px = |v: i32| (v as f32 * s) as i32;
    let row = px(20);
    let (len, fit) = SIZE.get();
    let mut rc = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(panel, &mut rc);
    }
    let track = RECT { left: rc.right - px(10), top: px(38), right: rc.right - px(4), bottom: rc.bottom - px(4) };
    ui::Bar::new(track, len as i32 * row, fit as i32 * row, FIRST.get() as i32 * row, s)
}

fn drag_bar(panel: HWND, y: i32, grab: i32) {
    if let Some(bar) = scroll_bar(panel) {
        let row = ((20.0 * scale_of(panel)) as i32).max(1);
        let (len, fit) = SIZE.get();
        let first = ((bar.pos(y, grab) + row / 2) / row) as usize;
        SCROLL.set(len.saturating_sub(fit).saturating_sub(first));
        repaint();
    }
}

/// Đang tô chữ: kéo đoạn tô tới điểm (x, y), ra ngoài khung thì lấy dòng ở mép.
fn extend_selection(panel: HWND, x: i32, y: i32) {
    let s = scale_of(panel);
    let top = (38.0 * s) as i32;
    let mut rc = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(panel, &mut rc);
    }
    let y = y.clamp(top, (rc.bottom - 1).max(top));
    if let (Some((start, _)), Some(end)) = (SEL.get(), pos_at(panel, x, y)) {
        SEL.set(Some((start, end)));
        repaint();
    }
}

/// Đang tô mà chuột ở trên hoặc dưới khung thì tự cuộn, càng xa càng nhanh.
fn edge_scroll(panel: HWND) {
    let s = scale_of(panel);
    let top = (38.0 * s) as i32;
    let row = ((20.0 * s) as i32).max(1);
    let mut p = POINT::default();
    let mut rc = RECT::default();
    unsafe {
        let _ = wm::GetCursorPos(&mut p);
        let _ = gdi::ScreenToClient(panel, &mut p);
        let _ = wm::GetClientRect(panel, &mut rc);
    }
    let lines = if p.y < top {
        1 + (top - p.y) / (row * 3)
    } else if p.y >= rc.bottom {
        -(1 + (p.y - rc.bottom) / (row * 3))
    } else {
        return;
    };
    let (len, fit) = SIZE.get();
    let next = SCROLL.get().saturating_add_signed(lines as isize).min(len.saturating_sub(fit));
    if next != SCROLL.get() {
        SCROLL.set(next);
        repaint();
        unsafe {
            // Vẽ ngay để biết dòng nào đang ở mép.
            let _ = gdi::UpdateWindow(panel);
        }
        extend_selection(panel, p.x, p.y);
    }
}

/// Khung nhật ký.
pub fn panel() -> HWND {
    hwnd_of(PANEL.get())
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
    // Windows báo EN_CHANGE ngay trong lúc tạo ô, khi GAME chưa có: đọc ra rỗng sẽ xóa ID đã lưu.
    if GAME.get() == 0 {
        return;
    }
    unsafe {
        // Vẽ lại cả ô để chữ gợi ý không còn sót.
        let _ = gdi::InvalidateRect(hwnd_of(GAME.get()), None, true);
    }
    if let Some(id) = parse_place_id(&window_text(GAME.get())) {
        ini_set("place_id", &id);
    }
}

/// Nút "Lưu" cạnh ô ID game.
pub fn save_game() {
    let status = match parse_place_id(&window_text(GAME.get())) {
        Some(id) => {
            ini_set("place_id", &id);
            if id.is_empty() { "Đã bỏ ID game đã lưu".into() } else { format!("Đã lưu ID game {id}") }
        }
        None => "ID game không hợp lệ".into(),
    };
    set_status(status);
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
        // 0x80 = ES_AUTOHSCROLL. Không dùng WS_BORDER: khung do hub tự vẽ.
        let id = ini_get("place_id").unwrap_or_default();
        let game = child(main, w!("EDIT"), &id, 0x80, ID_GAME_BOX);
        GAME.set(game.0 as isize);
        add_hint(game);
        let _ = wm::ShowWindow(game, wm::SW_SHOWNA);
        let panel = child(main, w!("RobloxHubLog"), "", wm::WS_CLIPCHILDREN.0, 1024);
        PANEL.set(panel.0 as isize);
        let filter = child(panel, w!("EDIT"), "", 0x80, ID_FILTER);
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

/// Viền khung ô nhập: nổi màu khi đang gõ.
fn border_of(edit: isize) -> COLORREF {
    if unsafe { km::GetFocus() }.0 as isize == edit {
        c_accent()
    } else {
        c_soft()
    }
}

pub fn game_border() -> COLORREF {
    border_of(GAME.get())
}

/// Khung tự vẽ quanh ô lọc, tính theo bề rộng khung nhật ký.
fn filter_frame(panel: HWND, width: i32) -> RECT {
    let s = scale_of(panel);
    let px = |v: i32| (v as f32 * s) as i32;
    RECT {
        left: width - px(172) - px(190),
        top: px(5),
        right: width - px(172),
        bottom: px(29),
    }
}

/// Menu chuột phải của ô nhập, cùng kiểu với các menu khác, thay cho menu mặc định của Windows.
/// Luôn đủ mục; việc chưa làm được thì hiện mờ.
fn edit_menu(edit: HWND, lp: LPARAM) {
    const EM_GETSEL: u32 = 0x00B0;
    const EM_SETSEL: u32 = 0x00B1;
    const EM_CANUNDO: u32 = 0x00C6;
    const EM_UNDO: u32 = 0x00C7;
    const WM_CUT: u32 = 0x0300;
    const WM_COPY: u32 = 0x0301;
    const WM_PASTE: u32 = 0x0302;
    const WM_CLEAR: u32 = 0x0303;
    const CF_UNICODETEXT: u32 = 13;
    let send = |msg, wp: usize, lp: isize| unsafe { wm::SendMessageW(edit, msg, WPARAM(wp), LPARAM(lp)).0 };
    let mut at = POINT {
        x: (lp.0 & 0xFFFF) as i16 as i32,
        y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
    };
    unsafe {
        let _ = km::SetFocus(edit);
        // Gọi bằng bàn phím (phím Menu, Shift+F10) thì không có vị trí chuột.
        if lp.0 as i32 == -1 {
            let mut rc = RECT::default();
            let _ = wm::GetClientRect(edit, &mut rc);
            at = POINT { x: 0, y: rc.bottom };
        } else {
            let _ = gdi::ScreenToClient(edit, &mut at);
        }
    }
    // Trả về vị trí đầu (16 bit thấp) và cuối (16 bit cao) của đoạn đang tô.
    let sel = send(EM_GETSEL, 0, 0);
    let selected = (sel & 0xFFFF) != (sel >> 16 & 0xFFFF);
    let has_text = unsafe { wm::GetWindowTextLengthW(edit) } > 0;
    let can_paste = unsafe {
        windows::Win32::System::DataExchange::IsClipboardFormatAvailable(CF_UNICODETEXT).is_ok()
    };
    // (dùng được, mã, nhãn, có vạch ngăn phía trên)
    let items: Vec<dropdown::Item> = [
        (send(EM_CANUNDO, 0, 0) != 0, 1, "/o_nhap/hoan_tac", false),
        (selected, 2, "/o_nhap/cat", true),
        (selected, 3, "/o_nhap/chep", false),
        (can_paste, 4, "/o_nhap/dan", false),
        (selected, 6, "/o_nhap/xoa", false),
        (has_text, 5, "/o_nhap/chon_het", true),
    ]
    .into_iter()
    .map(|(on, id, label, separated)| dropdown::Item {
        disabled: !on,
        separated,
        ..dropdown::Item::new(id, labels::t(label))
    })
    .collect();
    let picked = dropdown::show_at(edit, at, items);
    if picked.is_some() {
        unsafe {
            let _ = km::SetFocus(edit);
        }
    }
    match picked {
        Some(1) => send(EM_UNDO, 0, 0),
        Some(2) => send(WM_CUT, 0, 0),
        Some(3) => send(WM_COPY, 0, 0),
        Some(4) => send(WM_PASTE, 0, 0),
        Some(5) => send(EM_SETSEL, 0, -1),
        Some(6) => send(WM_CLEAR, 0, 0),
        _ => 0,
    };
}

/// EDIT có vẽ thêm chữ gợi ý khi trống (EM_SETCUEBANNER cần manifest nên không hiện).
unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // WM_CONTEXTMENU: không chuyển cho EDIT, nếu không Windows hiện menu của nó.
    if msg == wm::WM_CONTEXTMENU {
        edit_menu(hwnd, lp);
        return LRESULT(0);
    }
    unsafe {
        let old = std::mem::transmute::<isize, wm::WNDPROC>(EDIT_PROC.get());
        let result = wm::CallWindowProcW(old, hwnd, msg, wp, lp);
        // Được hoặc mất focus: vẽ lại cả chữ lẫn khung bao quanh.
        if msg == wm::WM_SETFOCUS || msg == wm::WM_KILLFOCUS {
            let _ = gdi::InvalidateRect(hwnd, None, true);
            if let Ok(parent) = wm::GetParent(hwnd) {
                let _ = gdi::InvalidateRect(parent, None, false);
            }
        }
        if msg == wm::WM_PAINT && wm::GetWindowTextLengthW(hwnd) == 0 {
            let hint = if hwnd.0 as isize == GAME.get() {
                "Nhập ID hoặc link game"
            } else if hwnd.0 as isize == SEARCH.get() {
                "Gõ để lọc tài khoản, nhóm, ghi chú"
            } else if hwnd.0 as isize == JOB.get() {
                if km::IsWindowEnabled(hwnd).as_bool() { "Dán Job ID server" } else { "Nhập ID game ở trên trước" }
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
        if msg == wm::WM_PAINT && hwnd.0 as isize == FILTER.get() {
            let hdc = gdi::GetDC(hwnd);
            crate::decor::paint(hwnd, hdc, crate::decor::Spot::LogTop);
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
            let _ = wm::SetWindowPos(
                panel,
                wm::HWND_TOP,
                x,
                y,
                w,
                h,
                wm::SWP_NOACTIVATE | wm::SWP_NOOWNERZORDER | wm::SWP_SHOWWINDOW,
            );
            refresh();
            let _ = gdi::RedrawWindow(
                panel,
                None,
                None,
                gdi::RDW_INVALIDATE | gdi::RDW_UPDATENOW | gdi::RDW_ALLCHILDREN,
            );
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
        LOG_GENERATION.set(LOG_GENERATION.get().wrapping_add(1));
        repaint();
    }
}

fn repaint() {
    unsafe {
        let _ = gdi::InvalidateRect(hwnd_of(PANEL.get()), None, false);
    }
}

/// Dòng ghi lại thao tác với hub (và đo độ trễ): chỉ hiện ở tab "Thao tác".
fn is_action(line: &str) -> bool {
    let msg = split_line(line).1;
    ["Chậm:", "Menu khay:", "Mở hub:", "Cửa sổ hub ", "Hub đang ẩn nhưng"]
        .iter()
        .any(|start| msg.starts_with(start))
}

/// 1 = thông tin, 2 = cảnh báo, 3 = lỗi, 4 = thao tác.
fn level(line: &str) -> usize {
    if is_action(line) {
        return 4;
    }
    let l = line.to_lowercase();
    if l.contains("lỗi") || l.contains("không được") || l.contains("panic") {
        3
    } else if l.contains("cảnh báo") || l.contains("biến mất") {
        2
    } else {
        1
    }
}

fn visible_lines() -> Arc<Vec<String>> {
    let needle = window_text(FILTER.get()).to_lowercase();
    let tab = TAB.get();
    let cleared = CLEARED.get();
    let generation = LOG_GENERATION.get();
    let anon = super::single::anon();
    if let Some(cached) = LOG_CACHE.with(|cache| {
        cache.borrow().as_ref().and_then(|(g, n, t, c, a, lines)| {
            (*g == generation && *n == needle && *t == tab && *c == cleared && *a == anon)
                .then(|| lines.clone())
        })
    }) {
        return cached;
    }
    let lines = TEXT.with(|text| {
        text.borrow().lines().skip(cleared)
            .filter(|line| if tab == 0 { level(line) != 4 } else { level(line) == tab })
            .filter(|line| line.to_lowercase().contains(&needle))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    });
    let lines = Arc::new(super::single::mask_all(lines));
    LOG_CACHE.with(|cache| {
        *cache.borrow_mut() = Some((generation, needle, tab, cleared, anon, lines.clone()));
    });
    lines
}

fn raw_lines() -> Vec<String> {
    let needle = window_text(FILTER.get()).to_lowercase();
    let tab = TAB.get();
    TEXT.with(|t| {
        t.borrow()
            .lines()
            .skip(CLEARED.get())
            .filter(|l| if tab == 0 { level(l) != 4 } else { level(l) == tab })
            .filter(|l| l.to_lowercase().contains(&needle))
            .map(String::from)
            .collect()
    })
}

/// Vị trí các tab và ba nút (Chép, Xóa, Đóng) trên thanh đầu khung.
fn header(panel: HWND, width: i32) -> ([RECT; 5], [RECT; 3]) {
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
        r(px(358), px(80)),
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
        crate::decor::paint(panel, hdc, crate::decor::Spot::Log);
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
                round_box(hdc, r, px(16), c_btn_down(), c_btn_down());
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
        let frame = filter_frame(panel, rc.right);
        round_box(hdc, &frame, px(16), c_btn(), border_of(FILTER.get()));
        let lines = visible_lines();
        let row = px(20);
        let fit = ((rc.bottom - px(40)) / row).max(1) as usize;
        let scroll = SCROLL.get().min(lines.len().saturating_sub(fit));
        SCROLL.set(scroll);
        let end = lines.len() - scroll;
        let mut y = px(38);
        let first = end.saturating_sub(fit);
        FIRST.set(first);
        SIZE.set((lines.len(), fit));
        for (i, line) in lines[first..end].iter().enumerate() {
            let (time, msg) = split_line(line);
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
            let m = RECT {
                left: px(96),
                right: rc.right - px(16),
                ..t
            };
            draw_text(hdc, time, &t, c_muted(), false, flags);
            draw_text(hdc, msg, &m, color, false, flags | gdi::DT_END_ELLIPSIS);
            let n = first + i;
            if let Some((a, b)) = selected().filter(|(a, b)| (a.0..=b.0).contains(&n)) {
                let font = gdi::SelectObject(hdc, gdi::HFONT(FONT.get() as *mut c_void));
                let from = if n == a.0 { a.1 } else { 0 };
                let to = if n == b.0 { b.1 } else { usize::MAX };
                let r = RECT {
                    left: column_x(hdc, s, line, from),
                    top: y,
                    right: column_x(hdc, s, line, to).min(rc.right - px(16)),
                    bottom: y + row,
                };
                gdi::SelectObject(hdc, font);
                // Tô nền xanh rồi vẽ lại chữ màu sáng, chỉ trong đoạn được chọn.
                let saved = gdi::SaveDC(hdc);
                gdi::IntersectClipRect(hdc, r.left, r.top, r.right, r.bottom);
                fill(hdc, &r, c_accent());
                draw_text(hdc, time, &t, c_on_accent(), false, flags);
                draw_text(
                    hdc,
                    msg,
                    &m,
                    c_on_accent(),
                    false,
                    flags | gdi::DT_END_ELLIPSIS,
                );
                let _ = gdi::RestoreDC(hdc, saved);
            }
            y += row;
        }
        // Sau chữ và nút, để tuyết đọng đè lên trên.
        crate::decor::paint(panel, hdc, crate::decor::Spot::LogTop);
        if let Some(bar) = scroll_bar(panel) {
            bar.draw(hdc);
        }
        crate::snow::layer(panel, hdc, rc.right, rc.bottom);
        let _ = gdi::BitBlt(screen, 0, 0, rc.right, rc.bottom, hdc, 0, 0, gdi::SRCCOPY);
        gdi::SelectObject(hdc, old);
        let _ = gdi::DeleteObject(bmp);
        let _ = gdi::DeleteDC(hdc);
        let _ = gdi::EndPaint(panel, &ps);
    }
}

/// Chép các dòng đang hiện: đưa vào một ô EDIT ẩn rồi gửi WM_COPY.
fn copy(panel: HWND) {
    let lines = visible_lines();
    let text = match selected().filter(|(_, b)| b.0 < lines.len()) {
        Some((a, b)) => (a.0..=b.0)
            .map(|n| {
                let chars = line_chars(&lines[n]);
                let from = if n == a.0 { a.1 } else { 0 }.min(chars.len());
                let to = if n == b.0 { b.1 } else { chars.len() }.min(chars.len());
                chars[from..to.max(from)].iter().collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\r\n"),
        None => lines.join("\r\n"),
    };
    copy_text(panel, &text);
}

/// Đưa chữ vào clipboard qua một ô EDIT ẩn.
pub fn copy_text(parent: HWND, text: &str) {
    unsafe {
        // 0x4 = ES_MULTILINE
        let tmp = child(parent, w!("EDIT"), text, 0x4, 0);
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
            wm::WM_TIMER if wp.0 == EDGE_TIMER => {
                if DRAG.get() {
                    edge_scroll(hwnd);
                }
            }
            wm::WM_TIMER => {
                // Đang tô chữ thì đợi, để các dòng không trôi dưới chuột.
                if OPEN.get() && !DRAG.get() && BAR.get().is_none() {
                    refresh();
                }
            }
            wm::WM_SIZE => {
                let s = scale_of(hwnd);
                let px = |v: i32| (v as f32 * s) as i32;
                let width = (lp.0 & 0xFFFF) as i32;
                let f = filter_frame(hwnd, width);
                let _ = wm::MoveWindow(
                    hwnd_of(FILTER.get()),
                    f.left + px(8),
                    f.top + px(3),
                    f.right - f.left - px(16),
                    px(18),
                    true,
                );
                let _ = gdi::RedrawWindow(
                    hwnd,
                    None,
                    None,
                    gdi::RDW_INVALIDATE | gdi::RDW_UPDATENOW | gdi::RDW_ALLCHILDREN,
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
                crate::snow::hush();
                // Cộng dồn: một nấc chuột (120) = 2 dòng, touchpad gửi số nhỏ thì đi từ từ.
                let total = WHEEL.get() + ((wp.0 >> 16) as u16 as i16) as i32;
                let lines = total / 60;
                WHEEL.set(total % 60);
                if lines != 0 {
                    SCROLL.set(SCROLL.get().saturating_add_signed(lines as isize));
                    repaint();
                }
            }
            wm::WM_MOUSEMOVE if DRAG.get() || BAR.get().is_some() => {
                let x = (lp.0 & 0xFFFF) as i16 as i32;
                let y = (lp.0 >> 16 & 0xFFFF) as i16 as i32;
                match BAR.get() {
                    Some(grab) => drag_bar(hwnd, y, grab),
                    None => extend_selection(hwnd, x, y),
                }
            }
            wm::WM_LBUTTONUP => {
                let _ = km::ReleaseCapture();
            }
            wm::WM_CAPTURECHANGED => {
                DRAG.set(false);
                BAR.set(None);
                let _ = wm::KillTimer(hwnd, EDGE_TIMER);
            }
            // Con trỏ chữ I trên vùng dòng log.
            wm::WM_SETCURSOR if wp.0 == hwnd.0 as usize => {
                let mut p = windows::Win32::Foundation::POINT::default();
                let _ = wm::GetCursorPos(&mut p);
                let _ = gdi::ScreenToClient(hwnd, &mut p);
                if scroll_bar(hwnd).is_some_and(|b| b.hit(p)) {
                    super::set_hand_cursor();
                    return LRESULT(1);
                }
                if p.y < (38.0 * scale_of(hwnd)) as i32 {
                    let mut rc = RECT::default();
                    let _ = wm::GetClientRect(hwnd, &mut rc);
                    let (tabs, buttons) = header(hwnd, rc.right);
                    if tabs.iter().chain(&buttons).any(|r| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom) {
                        super::set_hand_cursor();
                        return LRESULT(1);
                    }
                    return wm::DefWindowProcW(hwnd, msg, wp, lp);
                }
                wm::SetCursor(wm::LoadCursorW(None, wm::IDC_IBEAM).unwrap_or_default());
                return LRESULT(1);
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
                    LOG_GENERATION.set(LOG_GENERATION.get().wrapping_add(1));
                    repaint();
                } else if hit(&buttons[2]) {
                    toggle();
                } else if let Some(bar) = scroll_bar(hwnd).filter(|b| b.hit(POINT { x, y })) {
                    let grab = bar.grab(y);
                    km::SetCapture(hwnd);
                    BAR.set(Some(grab));
                    drag_bar(hwnd, y, grab);
                } else if let Some(at) = pos_at(hwnd, x, y) {
                    let _ = km::SetFocus(hwnd);
                    km::SetCapture(hwnd);
                    DRAG.set(true);
                    wm::SetTimer(hwnd, EDGE_TIMER, 40, None);
                    SEL.set(Some((at, at)));
                    repaint();
                }
            }
            _ => return wm::DefWindowProcW(hwnd, msg, wp, lp),
        }
        LRESULT(0)
    }
}
