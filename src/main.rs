#![windows_subsystem = "windows"]
#![allow(dead_code, unused_imports)]

mod accounts;
mod audio;
mod backup;
mod banner;
mod day_den;
mod decor;
mod do_lag;
mod dropdown;
mod extra;
mod games;
mod gpui_vo;
mod labels;
mod lag;
mod link;
mod msgbox;
mod mutex_guard;
mod notes;
mod panes;
mod perf;
mod pin;
mod prompt;
mod remote;
mod roblox_watch;
mod season;
mod settings;
mod shot;
mod sidebar;
mod single;
mod slotdrag;
mod snow;
mod snowcap;
mod stats;
mod system_window;
mod thanh;
mod theme;
mod tray;
mod ui;
mod update;
mod vault;
mod workspace;

use mutex_guard::RobloxMutexGuard;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::time::{Duration, Instant};
use theme::C;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DWMWA_CAPTION_COLOR,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DwmRegisterThumbnail, DwmSetWindowAttribute,
    DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::Win32::Graphics::Gdi::Polygon;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateDIBSection, DIB_RGB_COLORS, GetDC, HBITMAP, HBRUSH, ReleaseDC,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, ClientToScreen,
    CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateRectRgn,
    CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, HDC, HFONT,
    HRGN, IntersectClipRect, InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, RoundRect,
    SRCCOPY, ScreenToClient, SelectClipRgn, SelectObject, SetBkMode, SetTextColor, SetWindowRgn,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK,
    MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, SetFocus, VK_CONTROL, VK_LBUTTON, VK_LSHIFT, VK_LWIN,
    VK_MBUTTON, VK_MENU, VK_RBUTTON, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_TAB,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::ShowCursor;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CWP_SKIPINVISIBLE, CWP_SKIPTRANSPARENT, CallNextHookEx,
    ChildWindowFromPointEx, GetForegroundWindow, GetSystemMetrics, HC_ACTION, HHOOK, HWND_TOP,
    KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT, PostMessageW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOSIZE, SetCursorPos, SetForegroundWindow,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use windows::Win32::UI::WindowsAndMessaging::{CS_DBLCLKS, WM_LBUTTONDBLCLK};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateCursor, DI_NORMAL, DrawIconEx, GetIconInfo, HICON, ICONINFO, SM_CXCURSOR, SPI_SETCURSORS,
    SYSTEM_CURSOR_ID, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetSystemCursor, SystemParametersInfoW,
    ULW_ALPHA, UpdateLayeredWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GA_ROOT,
    GW_CHILD, GWL_EXSTYLE, GWL_STYLE, GWLP_HWNDPARENT, GWLP_USERDATA, GetAncestor, GetClassNameW,
    GetClientRect, GetCursorPos, GetDlgCtrlID, GetMessageW, GetWindow, GetWindowLongPtrW,
    GetWindowRect, GetWindowThreadProcessId, IDC_ARROW, IsChild, IsHungAppWindow, IsIconic,
    IsWindow, IsWindowVisible, IsZoomed, KillTimer, LoadCursorW, MB_ICONERROR, MB_OK, MSG,
    MoveWindow, PostQuitMessage, RegisterClassExW, SMTO_ABORTIFHUNG, SW_HIDE, SW_RESTORE,
    SW_SHOWMAXIMIZED, SW_SHOWNA, SW_SHOWNORMAL, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SendMessageTimeoutW, SetParent, SetTimer,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_ACTIVATE, WM_ACTIVATEAPP, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_DPICHANGED,
    WM_DRAWITEM, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOVE, WM_PAINT, WM_PARENTNOTIFY,
    WM_RBUTTONDOWN, WM_SETFOCUS, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_CHILD,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME,
    WS_EX_NOPARENTNOTIFY, WS_EX_STATICEDGE, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
    WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE, WindowFromPoint,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_CREATE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW, OBJID_WINDOW,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HCURSOR, HWND_NOTOPMOST, HWND_TOPMOST, LWA_ALPHA, LWA_COLORKEY, SWP_NOMOVE, SetCursor,
    SetLayeredWindowAttributes, WM_SETCURSOR, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};
use windows::core::{PCWSTR, w};

// ───────────────────────────── Cấu hình ─────────────────────────────
/// Giới hạn an toàn (số ô tối đa); lưới tự mở rộng khi cần.
const MAX_SLOTS: usize = 100;
const INIT_SLOTS: usize = 4;
/// Chỉ gửi thông báo "đang active" (WM_ACTIVATE/WM_ACTIVATEAPP) cho cửa sổ Roblox được focus.
/// TUYỆT ĐỐI không gửi thông báo "inactive": Roblox sẽ bỏ qua click sau đó.
/// Nếu vẫn lỗi click thì thử đổi thành false.
const FAKE_ACTIVATE: bool = true;
/// Chu kỳ quét cửa sổ Roblox mới (ms). Cửa sổ phải xuất hiện 2 lượt liên tiếp mới được nhúng.
const TIMER_MS: u32 = 400;

const ID_LAUNCH: usize = 1001;
const ID_AUTO: usize = 1002;
const ID_RELEASE: usize = 1003;
const ID_MODE: usize = 1004;
const ID_RES: usize = 1005;
const ID_HOVER: usize = 1006;
const ID_SYNC: usize = 1007;
const ID_VMOUSE: usize = 1008;
const ID_SETTINGS: usize = 1009;
const ID_ACCOUNTS: usize = 1030;
const ID_SOUND: usize = 1031;
const ID_SAVE_GAME: usize = 1032;
const ID_SYS: usize = 1021;
const ID_LOCK: usize = 1020;
const ID_GRID_AUTO: usize = 1010;
const ID_GRID_FIRST: usize = 1011; // 1011.. = PRESETS[0..]
const TIMER_TICK: usize = 1;
const TIMER_FOCUS: usize = 2;

const PRESETS: [(i32, i32, &str); 5] = [
    (1, 1, "1×1"),
    (2, 1, "2×1"),
    (2, 2, "2×2"),
    (3, 2, "3×2"),
    (3, 3, "3×3"),
];

// ───────────────────────────── Màu (GDI = 0x00BBGGRR) ─────────────────────────────
const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}
/// Pha màu c lên nền bg theo phần trăm (thay cho rgba trong mẫu).
fn mix(c: COLORREF, bg: COLORREF, pct: u32) -> COLORREF {
    let f = |sh: u32| (((c.0 >> sh & 255) * pct + (bg.0 >> sh & 255) * (100 - pct)) / 100) << sh;
    COLORREF(f(0) | f(8) | f(16))
}
fn c_bg() -> COLORREF {
    theme::get(C::NenHub)
}
fn c_panel() -> COLORREF {
    theme::get(C::NenBang)
}
fn c_slot() -> COLORREF {
    theme::get(C::NenO)
}
fn c_border() -> COLORREF {
    theme::get(C::Vien)
}
fn c_soft() -> COLORREF {
    theme::get(C::VienMem)
}
fn c_text() -> COLORREF {
    theme::get(C::Chu)
}
fn c_muted() -> COLORREF {
    theme::get(C::ChuPhu)
}
fn c_card() -> COLORREF {
    theme::get(C::NenThe)
}
fn c_btn() -> COLORREF {
    theme::get(C::Nut)
}
fn c_btn_down() -> COLORREF {
    theme::get(C::NutDam)
}
fn c_accent() -> COLORREF {
    theme::get(C::MauNhan)
}
fn c_green() -> COLORREF {
    theme::get(C::Xanh)
}
fn c_red() -> COLORREF {
    theme::get(C::Do)
}
fn c_purple() -> COLORREF {
    theme::get(C::Tim)
}
fn c_on_accent() -> COLORREF {
    theme::get(C::ChuTrenNhan)
}
fn c_ring() -> COLORREF {
    theme::get(C::VienChon)
}
fn c_dis_bg() -> COLORREF {
    theme::get(C::NenMo)
}
fn c_dis_text() -> COLORREF {
    theme::get(C::ChuMo)
}

fn system_is_light() -> bool {
    unsafe {
        let mut data: u32 = 0;
        let mut size: u32 = 4;
        let r = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut c_void),
            Some(&mut size),
        );
        r.0 == 0 && data != 0
    }
}

// ───────────────────────────── Cài đặt (roblox-hub.ini) ─────────────────────────────
fn ini_path() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("roblox-hub.ini"))
}

/// Nội dung roblox-hub.ini giữ trong bộ nhớ: giao diện hỏi cài đặt mỗi lần vẽ và rê chuột.
static INI: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn ini_text() -> String {
    let mut cache = INI.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .get_or_insert_with(|| {
            ini_path()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .unwrap_or_default()
        })
        .clone()
}

fn ini_get(key: &str) -> Option<String> {
    // Tìm thẳng trong bản nhớ tạm, không sao chép cả file mỗi lần hỏi.
    let find = |text: &str| {
        text.lines()
            .filter_map(|l| l.split_once('='))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim().to_string())
    };
    if let Some(text) = INI.lock().unwrap_or_else(|e| e.into_inner()).as_deref() {
        return find(text);
    }
    // Lần đầu: để ini_text() đọc file rồi nhớ lại.
    find(&ini_text())
}

/// Ghi một khóa vào roblox-hub.ini, giữ nguyên các dòng khác.
fn ini_set(key: &str, value: &str) {
    let Some(p) = ini_path() else {
        return;
    };
    let mut lines: Vec<String> = ini_text()
        .lines()
        .filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != key))
        .map(String::from)
        .collect();
    lines.push(format!("{key}={value}"));
    let text = lines.join("\n") + "\n";
    let _ = std::fs::write(p, &text);
    *INI.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
}

fn load_settings(st: &mut HubState) {
    st.render = match ini_get("render").as_deref() {
        Some("720") => Some((1280, 720)),
        Some("1080") => Some((1920, 1080)),
        _ => None,
    };
    // Chuột ảo chỉ dùng được khi Render bật.
    st.vmouse = if st.render.is_some() && ini_get("chuot_ao").as_deref() == Some("1") {
        2
    } else {
        0
    };
    st.hover = ini_get("hover").as_deref() != Some("0");
    st.auto_embed = ini_get("tu_nhung").as_deref() != Some("0");
    st.pref = ini_get("luoi")
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|i| *i < PRESETS.len());
}

fn save_settings(st: &HubState) {
    let render = match st.render {
        Some((1280, _)) => "720",
        Some(_) => "1080",
        None => "0",
    };
    let grid = st.pref.map_or("auto".to_string(), |i| i.to_string());
    // Chỉ ghi các khóa của mình: ghi đè cả file sẽ làm mất anon, saver, rejoin, am_theo_o.
    ini_set("render", render);
    ini_set("chuot_ao", if st.vmouse > 0 { "1" } else { "0" });
    ini_set("hover", if st.hover { "1" } else { "0" });
    ini_set("luoi", &grid);
    ini_set("giu_khoa", if st.lock { "1" } else { "0" });
}

fn apply_titlebar(hwnd: HWND) {
    ui::round_window(hwnd);
    unsafe {
        let on: i32 = theme::dark() as i32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &on as *const i32 as *const c_void,
            4,
        );
        let cap = c_panel();
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &cap as *const COLORREF as *const c_void,
            4,
        );
    }
}

/// Vẽ lại mọi thứ sau khi màu đổi. Gọi ngoài with_state.
fn retheme_all(hwnd: HWND) {
    apply_titlebar(hwnd);
    with_state(layout);
    system_window::retheme();
    sidebar::repaint();
    unsafe {
        let flags = windows::Win32::Graphics::Gdi::RDW_INVALIDATE
            | windows::Win32::Graphics::Gdi::RDW_UPDATENOW
            | windows::Win32::Graphics::Gdi::RDW_ALLCHILDREN;
        let _ = windows::Win32::Graphics::Gdi::RedrawWindow(hwnd, None, None, flags);
        let _ = windows::Win32::Graphics::Gdi::RedrawWindow(gpui_vo::khung(), None, None, flags);
    }
}

// ───────────────────────────── State ─────────────────────────────
struct Embedded {
    hwnd: isize,
    /// true: cửa sổ vẫn là top-level (giữ input), được đặt đè lên ô + owner = hub.
    docked: bool,
    slot: usize,
    old_style: isize,
    old_ex: isize,
    old_rect: RECT,
    /// Some((w,h)): cửa sổ Roblox thật chạy ở độ phân giải này (đặt ngoài màn hình),
    /// hub chỉ hiển thị bản thu nhỏ bằng DWM thumbnail.
    scaled: Option<(i32, i32)>,
    thumb: isize,
    /// Toạ độ X nơi cửa sổ thật được đỗ ngoài màn hình.
    park_x: i32,
}

struct Btn {
    hwnd: HWND,
    w: i32,
    gap_before: bool,
}

struct HubState {
    main: HWND,
    slots: Vec<HWND>,
    buttons: Vec<Btn>,
    /// None = Auto (tự co theo số cửa sổ), Some(i) = ép tối thiểu PRESETS[i].
    pref: Option<usize>,
    auto_embed: bool,
    /// true = kiểu NEO (khuyên dùng, giữ input); false = kiểu NHÚNG thật bằng SetParent.
    dock_mode: bool,
    embedded: Vec<Embedded>,
    seen: Vec<isize>,
    status: String,
    own_pid: u32,
    /// None = Theo ô (như cũ). Some((w,h)) = render ở w×h rồi thu nhỏ vào ô.
    render: Option<(i32, i32)>,
    /// Di chuột vào ô nào thì ô đó nhận phím, không cần click.
    hover: bool,
    /// Thao tác ở 1 cửa sổ thì các cửa sổ khác làm theo.
    sync: bool,
    /// Chuột ảo cho Render: 0 = tắt, 1 = kiểu 1, 2 = kiểu 2 (hub cho chuột xuyên qua).
    vmouse: u8,
    /// Hub có đang giữ ROBLOX_singletonMutex không.
    lock: bool,
}

thread_local! {
    /// Khóa ROBLOX_singletonMutex đang giữ (None = không giữ). Chỉ dùng ở luồng giao diện.
    static LOCK: RefCell<Option<RobloxMutexGuard>> = const { RefCell::new(None) };
}

/// Bật hoặc tắt khóa. Trả về true nếu lúc bật thì khóa đã có chương trình khác tạo trước.
fn set_lock(on: bool) -> Result<bool, String> {
    if !on {
        LOCK.with(|l| l.borrow_mut().take());
        log_event("Không giữ ROBLOX_singletonMutex");
        return Ok(false);
    }
    let guard = RobloxMutexGuard::acquire()?;
    let existed = guard.already_existed;
    LOCK.with(|l| *l.borrow_mut() = Some(guard));
    log_event(&format!(
        "Giữ khóa Roblox (đã có chương trình khác giữ trước: {existed})"
    ));
    Ok(existed)
}

/// Gọi trước khi mở Roblox: nếu lúc bật khóa Roblox còn đang chạy thì nay thử chiếm lại.
/// Trả về false nếu khóa đang bật nhưng Roblox khác vẫn giữ.
fn retry_lock() -> bool {
    LOCK.with(|l| match l.borrow_mut().as_mut() {
        Some(guard) => guard.claim_event().unwrap_or_else(|e| {
            log_event(&format!("Lỗi chiếm ROBLOX_singletonEvent: {e}"));
            false
        }),
        None => true,
    })
}

thread_local! {
    static DETACHED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
}

thread_local! {
    static STATE: RefCell<Option<HubState>> = const { RefCell::new(None) };
    static FONT: Cell<isize> = const { Cell::new(0) };
    static FONT_BOLD: Cell<isize> = const { Cell::new(0) };
    /// Chữ cỡ đầy đủ, không co theo FIT: dùng cho menu và hộp thoại.
    static FONT_FULL: Cell<isize> = const { Cell::new(0) };
    static FONT_FULL_BOLD: Cell<isize> = const { Cell::new(0) };
    static LAST_FOCUS: Cell<isize> = const { Cell::new(0) };
    /// true khi cần hook chuột/phím (đang đồng bộ hoặc có cửa sổ thu nhỏ).
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static DRAG: Cell<isize> = const { Cell::new(0) };
    static BTN: Cell<u32> = const { Cell::new(0) };
    /// Các nút chuột đang giữ mà cú nhấn bắt đầu ở ngoài ô Roblox.
    static HUB_HELD: Cell<u32> = const { Cell::new(0) };
    static LAST_HOVER: Cell<isize> = const { Cell::new(0) };
    static LAST_MOVE: Cell<Option<Instant>> = const { Cell::new(None) };
    static PRESSED: RefCell<[bool; 256]> = const { RefCell::new([false; 256]) };
    static HOOKS: Cell<(isize, isize)> = const { Cell::new((0, 0)) };
    static HOVER_ON: Cell<bool> = const { Cell::new(true) };
    static IN_NOTIFY: Cell<bool> = const { Cell::new(false) };
    /// Bỏ qua TIMER_FOCUS tái nhập khi một lượt xử lý trước vẫn đang chạy.
    static IN_FOCUS_TIMER: Cell<bool> = const { Cell::new(false) };
}

fn with_state<R>(f: impl FnOnce(&mut HubState) -> R) -> Option<R> {
    STATE.with(|s| {
        let mut g = s.try_borrow_mut().ok()?;
        let st = g.as_mut()?;
        Some(f(st))
    })
}

fn with_state_ref<R>(f: impl FnOnce(&HubState) -> R) -> Option<R> {
    STATE.with(|s| {
        let g = s.try_borrow().ok()?;
        let st = g.as_ref()?;
        Some(f(st))
    })
}

fn hwnd_of(raw: isize) -> HWND {
    HWND(raw as *mut c_void)
}

fn scale_of(hwnd: HWND) -> f32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ───────────────────────────── Vẽ ─────────────────────────────
unsafe fn fill(hdc: HDC, rc: &RECT, color: COLORREF) {
    unsafe {
        let b = CreateSolidBrush(color);
        FillRect(hdc, rc, b);
        let _ = DeleteObject(b);
    }
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    rc: &RECT,
    color: COLORREF,
    bold: bool,
    flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    // Chuỗi rỗng: con trỏ của Vec rỗng không trỏ vào đâu, DrawTextW sẽ sập (0xc0000005).
    if text.is_empty() {
        return;
    }
    unsafe {
        let font = if bold { FONT_BOLD.get() } else { FONT.get() };
        let old = SelectObject(hdc, HFONT(font as *mut c_void));
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, color);
        let mut w = wide(text);
        let mut r = *rc;
        DrawTextW(hdc, &mut w, &mut r, flags);
        SelectObject(hdc, old);
    }
}

thread_local! {
    /// Tỉ lệ thu nhỏ thanh công cụ và chữ khi cửa sổ hẹp.
    static FIT: Cell<f32> = const { Cell::new(1.0) };
}

/// Có cửa sổ đã tách còn sống, hoặc đã trả hết ra.
fn can_reembed(st: &HubState) -> bool {
    (!st.auto_embed && st.embedded.is_empty())
        || DETACHED.with(|d| {
            d.borrow().iter().any(|h| unsafe {
                windows::Win32::UI::WindowsAndMessaging::IsWindow(hwnd_of(*h)).as_bool()
            })
        })
}

fn reembed(st: &mut HubState) {
    DETACHED.with(|d| d.borrow_mut().clear());
    st.auto_embed = true;
    st.status = "Đang nhúng lại các cửa sổ Roblox".into();
}

fn make_fonts(dpi: u32) {
    unsafe {
        for cell in [&FONT, &FONT_BOLD, &FONT_FULL, &FONT_FULL_BOLD] {
            let old = cell.get();
            if old != 0 {
                let _ = DeleteObject(HFONT(old as *mut c_void));
            }
        }
        let full = (10 * dpi as i32) / 72;
        let height = -(full as f32 * FIT.get()).round() as i32;
        let mk = |height: i32, weight: i32| {
            CreateFontW(
                height,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                CLEARTYPE_QUALITY.0 as u32,
                0,
                w!("Segoe UI"),
            )
        };
        FONT.set(mk(height, 400).0 as isize);
        FONT_BOLD.set(mk(height, 600).0 as isize);
        FONT_FULL.set(mk(-full, 400).0 as isize);
        FONT_FULL_BOLD.set(mk(-full, 600).0 as isize);
    }
}

/// Đo và vẽ bằng chữ cỡ đầy đủ, dù thanh công cụ đang co vì cửa sổ hẹp.
fn with_full_fonts<R>(f: impl FnOnce() -> R) -> R {
    let font = FONT.replace(FONT_FULL.get());
    let bold = FONT_BOLD.replace(FONT_FULL_BOLD.get());
    let result = f();
    FONT.set(font);
    FONT_BOLD.set(bold);
    result
}

thread_local! {
    /// Hai hình đệm của cửa sổ chính: (nền đã vẽ, khung để phủ tuyết, rộng, cao).
    static HINH_DEM: Cell<(isize, isize, i32, i32)> = const { Cell::new((0, 0, 0, 0)) };
}

/// Lấy hai hình đệm đúng cỡ. `true` = vừa tạo mới, phải vẽ lại toàn bộ.
unsafe fn hinh_dem(hdc: HDC, w: i32, h: i32) -> (HBITMAP, HBITMAP, bool) {
    let bitmap = |raw: isize| HBITMAP(raw as *mut c_void);
    let (nen, khung, cu_w, cu_h) = HINH_DEM.get();
    if nen != 0 && khung != 0 && (cu_w, cu_h) == (w, h) {
        return (bitmap(nen), bitmap(khung), false);
    }
    unsafe {
        for cu in [nen, khung] {
            if cu != 0 {
                let _ = DeleteObject(bitmap(cu));
            }
        }
        let nen = CreateCompatibleBitmap(hdc, w, h);
        let khung = CreateCompatibleBitmap(hdc, w, h);
        HINH_DEM.set((nen.0 as isize, khung.0 as isize, w, h));
        (nen, khung, true)
    }
}

fn paint_main(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let s = scale_of(hwnd);
        let bar_h = (labels::size("/thanh_tren/cao") * s) as i32;
        let status_h = (32.0 * s) as i32;

        let (w, h) = (rc.right.max(1), rc.bottom.max(1));
        let (nen, khung, moi) = hinh_dem(hdc, w, h);
        let mem = CreateCompatibleDC(hdc);
        let old = SelectObject(mem, nen);
        // Hình đệm còn giữ lần vẽ trước: chỉ vẽ lại vùng Windows báo đã đổi.
        if !moi {
            let p = ps.rcPaint;
            IntersectClipRect(mem, p.left, p.top, p.right, p.bottom);
        }

        fill(mem, &rc, c_bg());
        fill(
            mem,
            &RECT {
                left: 0,
                top: 0,
                right: rc.right,
                bottom: bar_h,
            },
            theme::get(C::ThanhTren),
        );
        fill(
            mem,
            &RECT {
                left: 0,
                top: bar_h - 1,
                right: rc.right,
                bottom: bar_h,
            },
            c_border(),
        );

        fill(
            mem,
            &RECT {
                left: 0,
                top: rc.bottom - status_h,
                right: rc.right,
                bottom: rc.bottom,
            },
            theme::get(C::ThanhTrangThai),
        );
        fill(
            mem,
            &RECT {
                left: 0,
                top: rc.bottom - status_h,
                right: rc.right,
                bottom: rc.bottom - status_h + 1,
            },
            c_border(),
        );
        let btns: Vec<(isize, bool)> = with_state_ref(|st| {
            st.buttons
                .iter()
                .map(|b| (b.hwnd.0 as isize, b.gap_before))
                .collect()
        })
        .unwrap_or_default();
        let mut groups: Vec<RECT> = Vec::new();
        // Bỏ hai nút cuối (nhật ký, Cài đặt): đứng riêng.
        for (h, first) in btns.iter().take(btns.len().saturating_sub(2)) {
            let mut wr = RECT::default();
            let _ = GetWindowRect(HWND(*h as *mut c_void), &mut wr);
            let mut a = POINT {
                x: wr.left,
                y: wr.top,
            };
            let _ = ScreenToClient(hwnd, &mut a);
            let p = (4.0 * s) as i32;
            let r = RECT {
                left: a.x - p,
                top: a.y - p,
                right: a.x + wr.right - wr.left + p,
                bottom: a.y + wr.bottom - wr.top + p,
            };
            match groups.last_mut() {
                Some(g) if !*first => g.right = r.right,
                _ => groups.push(r),
            }
        }
        for g in &groups {
            round_box(mem, g, (ui::CARD * s) as i32, c_bg(), c_bg());
        }
        // Khung bo góc quanh ô nhập ID game.
        let frame = system_window::game_frame();
        let ring = system_window::game_border();
        round_box(mem, &frame, (ui::BUTTON * s) as i32, c_btn(), ring);

        let pad = (14.0 * s) as i32;
        let dot = (8.0 * s) as i32;
        let count = with_state_ref(|st| st.embedded.len()).unwrap_or(0);
        {
            let col = if count > 0 { c_green() } else { c_muted() };
            let pen = CreatePen(PS_SOLID, 1, col);
            let brush = CreateSolidBrush(col);
            let op = SelectObject(mem, pen);
            let ob = SelectObject(mem, brush);
            let cy = rc.bottom - status_h / 2;
            let _ = RoundRect(mem, pad, cy - dot / 2, pad + dot, cy + dot / 2, dot, dot);
            SelectObject(mem, ob);
            SelectObject(mem, op);
            let _ = DeleteObject(pen);
            let _ = DeleteObject(brush);
        }
        let status_rc = RECT {
            left: pad + dot + (8.0 * s) as i32,
            top: rc.bottom - status_h,
            right: rc.right - pad,
            bottom: rc.bottom,
        };
        let (left, right) = with_state_ref(|st| {
            (
                st.status.clone(),
                format!(
                    "Lưới: {}  •  {} cửa sổ Roblox",
                    eff_preset_idx(st).map_or("Auto", |i| PRESETS[i].2),
                    st.embedded.len()
                ),
            )
        })
        .unwrap_or_default();
        draw_text(
            mem,
            &left,
            &status_rc,
            c_muted(),
            false,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if let Some(tag) = update::found() {
            let w = (330.0 * s) as i32;
            let edge = status_rc.right - (290.0 * s) as i32;
            let chip = RECT {
                left: edge - w,
                top: status_rc.top + (4.0 * s) as i32,
                right: edge,
                bottom: status_rc.bottom - (4.0 * s) as i32,
            };
            round_box(
                mem,
                &chip,
                (ui::BUTTON * s) as i32,
                theme::get(C::NutBanMoi),
                theme::get(C::NutBanMoi),
            );
            let text = format!("Có bản mới {tag} · bấm để xem trên GitHub");
            draw_text(
                mem,
                &text,
                &chip,
                theme::get(C::ChuNutBanMoi),
                false,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            update::set_chip(chip);
        }
        draw_text(
            mem,
            &right,
            &status_rc,
            c_muted(),
            false,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        let slot_rects: Vec<RECT> = with_state_ref(|st| {
            st.slots
                .iter()
                .filter(|slot| IsWindowVisible(**slot).as_bool())
                .map(|slot| {
                    let mut r = RECT::default();
                    let _ = GetWindowRect(*slot, &mut r);
                    let mut a = POINT {
                        x: r.left,
                        y: r.top,
                    };
                    let _ = ScreenToClient(hwnd, &mut a);
                    RECT {
                        left: a.x,
                        top: a.y,
                        right: a.x + r.right - r.left,
                        bottom: a.y + r.bottom - r.top,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
        decor::paint(hwnd, mem, decor::Spot::Main(&groups, &slot_rects));
        banner::paint(mem, &groups, bar_h, s);
        snow::paint_moon(hwnd, mem);
        SelectClipRgn(mem, HRGN::default());
        // Tuyết phủ lên bản chép, để hình đệm nền luôn sạch.
        let tren = CreateCompatibleDC(hdc);
        let old_tren = SelectObject(tren, khung);
        let _ = BitBlt(tren, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        snow::layer(hwnd, tren, rc.right, rc.bottom);
        let _ = BitBlt(hdc, 0, 0, rc.right, rc.bottom, tren, 0, 0, SRCCOPY);
        SelectObject(tren, old_tren);
        let _ = DeleteDC(tren);
        SelectObject(mem, old);
        let _ = DeleteDC(mem);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn button_label(st: &HubState, id: usize) -> String {
    match id {
        ID_LAUNCH => "+  Thêm tài khoản".into(),
        ID_AUTO => format!("Tự nhúng: {}", if st.auto_embed { "BẬT" } else { "TẮT" }),
        ID_RELEASE if can_reembed(st) => labels::t("/thanh_tren/nhung_lai").into(),
        ID_RELEASE => labels::t("/thanh_tren/tra_ra").into(),
        ID_MODE => format!("Kiểu: {}", if st.dock_mode { "NEO" } else { "NHÚNG" }),
        ID_RES => match st.render {
            None => format!(
                "{}: {}",
                labels::t("/thanh_tren/render"),
                labels::t("/thanh_tren/theo_o")
            ),
            Some((w, h)) => format!("{}: {w}×{h}", labels::t("/thanh_tren/render")),
        },
        ID_HOVER => format!("Hover: {}", if st.hover { "BẬT" } else { "TẮT" }),
        ID_SOUND => format!(
            "Âm theo ô: {}",
            if audio::enabled() { "BẬT" } else { "TẮT" }
        ),
        ID_SYNC => format!("Đồng bộ: {}", if st.sync { "BẬT" } else { "TẮT" }),
        ID_VMOUSE => match st.vmouse {
            0 => "Chuột ảo: TẮT".into(),
            _ => "Chuột ảo: BẬT".into(),
        },
        ID_LOCK => format!("Khóa: {}", if st.lock { "BẬT" } else { "TẮT" }),
        ID_SAVE_GAME => labels::t("/thanh_tren/luu").into(),
        ID_SETTINGS => String::new(),
        ID_ACCOUNTS => labels::t("/thanh_tren/tai_khoan").to_string(),
        ID_SYS => String::new(),
        ID_GRID_AUTO => labels::t("/thanh_tren/luoi_tu_dong").into(),
        _ => PRESETS
            .get(id.wrapping_sub(ID_GRID_FIRST))
            .map(|p| p.2.to_string())
            .unwrap_or_default(),
    }
}

/// Nút lưới nhỏ hơn số ô đang cần (trừ 3×3) thì coi như bị khóa.
fn grid_blocked(st: &HubState, id: usize) -> bool {
    if !(ID_GRID_FIRST..ID_GRID_FIRST + PRESETS.len()).contains(&id) {
        return false;
    }
    let k = id - ID_GRID_FIRST;
    let needed = st.embedded.iter().map(|e| e.slot + 1).max().unwrap_or(0);
    k != PRESETS.len() - 1 && ((PRESETS[k].0 * PRESETS[k].1) as usize) < needed
}

fn eff_preset_idx(st: &HubState) -> Option<usize> {
    let needed = st.embedded.iter().map(|e| e.slot + 1).max().unwrap_or(0);
    let start = st.pref.unwrap_or(0).min(PRESETS.len() - 1);
    (start..PRESETS.len()).find(|&i| (PRESETS[i].0 * PRESETS[i].1) as usize >= needed)
}

fn button_active(st: &HubState, id: usize) -> Option<COLORREF> {
    match id {
        ID_AUTO if st.auto_embed => Some(c_green()),
        ID_HOVER if st.hover => Some(c_green()),
        ID_SOUND if audio::enabled() => Some(c_green()),
        ID_LOCK if st.lock => Some(c_green()),
        ID_SYNC if st.sync => Some(c_green()),
        ID_VMOUSE if st.vmouse > 0 => Some(c_green()),
        ID_RES if st.render.is_some() => Some(c_accent()),
        ID_GRID_AUTO if st.pref.is_none() => Some(c_accent()),
        ID_GRID_FIRST..=1015
            if st.pref.is_some() && eff_preset_idx(st) == Some(id - ID_GRID_FIRST) =>
        {
            Some(c_accent())
        }
        ID_LAUNCH => Some(c_accent()),
        _ => None,
    }
}

/// Màu (nền, chữ, viền, nền ngoài) của nút, chung cho GDI và GPUI.
fn button_colors(id: usize, on: bool, blocked: bool) -> (COLORREF, COLORREF, COLORREF, COLORREF) {
    let grid = (ID_GRID_AUTO..=1015).contains(&id);
    let toggle = [ID_AUTO, ID_HOVER, ID_SOUND, ID_VMOUSE, ID_LOCK, ID_RES].contains(&id);
    let parent = if id == ID_SETTINGS || id == ID_SYS {
        theme::get(C::ThanhTren)
    } else {
        c_bg()
    };
    let tint = |c: COLORREF| (mix(c, parent, 15), c, mix(c, parent, 35));
    let (bg, fg, border) = if blocked {
        (parent, mix(c_dis_text(), parent, 55), parent)
    } else if grid && on {
        (
            theme::get(C::NutLuoiChon),
            theme::get(C::ChuLuoiChon),
            theme::get(C::NutLuoiChon),
        )
    } else if grid {
        (parent, c_text(), parent)
    } else if toggle && on {
        tint(if id == ID_LOCK {
            c_red()
        } else if id == ID_RES {
            theme::get(C::NutRender)
        } else {
            c_green()
        })
    } else {
        let back = theme::get(C::NutThanhTren);
        let front = if toggle {
            c_muted()
        } else {
            theme::get(C::ChuNutThanhTren)
        };
        (back, front, back)
    };
    (bg, fg, border, parent)
}

fn draw_button(dis: &DRAWITEMSTRUCT) {
    unsafe {
        let id = dis.CtlID as usize;
        let (label, on, blocked) = with_state_ref(|st| {
            (
                button_label(st, id),
                button_active(st, id).is_some(),
                grid_blocked(st, id),
            )
        })
        .unwrap_or_default();
        let pressed = dis.itemState.0 & ODS_SELECTED.0 != 0;
        let toggle = [ID_AUTO, ID_HOVER, ID_SOUND, ID_VMOUSE, ID_LOCK, ID_RES].contains(&id);
        let (mut bg, fg, mut border, parent) = button_colors(id, on, blocked);
        if !blocked && (pressed || ui::is_hot(dis.hwndItem)) {
            bg = mix(c_text(), bg, if pressed { 18 } else { 9 });
            if border != c_ring() {
                border = bg;
            }
        }
        if dis.itemState.0 & 0x0010 != 0 && !blocked {
            border = c_ring();
        }
        // Vẽ cả nút ra bộ đệm rồi chép lên một lần để không nháy.
        let r = dis.rcItem;
        let (w, h) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
        let hdc = CreateCompatibleDC(dis.hDC);
        let bitmap = CreateCompatibleBitmap(dis.hDC, w, h);
        let old = SelectObject(hdc, bitmap);
        fill(hdc, &r, parent);
        let s = scale_of(dis.hwndItem);
        round_box(hdc, &r, (ui::BUTTON * s) as i32, bg, border);
        let mut text_rc = r;
        if toggle {
            let d = (7.0 * s) as i32;
            let x = r.left + (11.0 * s) as i32;
            let y = (r.top + r.bottom - d) / 2;
            let dot = RECT {
                left: x,
                top: y,
                right: x + d,
                bottom: y + d,
            };
            round_box(hdc, &dot, d, fg, fg);
            text_rc.left = dot.right;
        }
        if id == ID_SETTINGS {
            ui::page_icon(
                hdc,
                0,
                ((r.left + r.right) / 2, (r.top + r.bottom) / 2),
                s,
                fg,
            );
        } else if id == ID_SYS {
            ui::prompt_icon(hdc, ((r.left + r.right) / 2, (r.top + r.bottom) / 2), s, fg);
        }
        draw_text(
            hdc,
            &label,
            &text_rc,
            fg,
            true,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        snow::layer(dis.hwndItem, hdc, r.right, r.bottom);
        let _ = BitBlt(
            dis.hDC,
            r.left,
            r.top,
            w,
            r.bottom - r.top,
            hdc,
            r.left,
            r.top,
            SRCCOPY,
        );
        SelectObject(hdc, old);
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(hdc);
    }
}

use ui::round_box;

fn header_h(slot: HWND) -> i32 {
    (labels::size("/dau_o/cao") * scale_of(slot)) as i32
}

/// Lề chừa quanh game (đơn vị 96 dpi). Đủ rộng để game không che viền ở góc bo tròn.
const FRAME_INSET: f32 = 5.0;

/// Chừa thanh tiêu đề và lề viền khỏi khung của ô.
fn inset(slot: HWND, r: &mut RECT) {
    let i = (FRAME_INSET * scale_of(slot)).ceil() as i32;
    r.left += i;
    r.right -= i;
    r.bottom -= i;
    r.top += header_h(slot);
}

/// Vùng dành cho Roblox trong ô (toạ độ màn hình), nằm dưới thanh tiêu đề của ô.
fn content_rect(slot: HWND, r: &mut RECT) -> bool {
    unsafe {
        if GetWindowRect(slot, r).is_err() {
            return false;
        }
    }
    inset(slot, r);
    true
}

/// Như trên nhưng theo toạ độ client của ô, cho cửa sổ con ở kiểu NHÚNG.
fn content_client(slot: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(slot, &mut r);
    }
    inset(slot, &mut r);
    r
}

thread_local! {
    /// Cửa sổ đang chờ đổi chỗ (0 = không).
    static SWAP_FROM: Cell<isize> = const { Cell::new(0) };
}

/// Nút vuông ↻ đứng trước nút Tách.
fn swap_button(slot: HWND, width: i32) -> RECT {
    let s = scale_of(slot);
    let px = |v: f32| (v * s) as i32;
    let (pop, _) = header_buttons(slot, width);
    RECT {
        left: pop.left - px(26.0),
        right: pop.left - px(6.0),
        ..pop
    }
}

/// Nút Chụp đứng trước nút ↻.
fn shot_button(slot: HWND, width: i32) -> RECT {
    let s = scale_of(slot);
    let px = |v: f32| (v * s) as i32;
    let swap = swap_button(slot, width);
    RECT {
        left: swap.left - px(50.0),
        right: swap.left - px(6.0),
        ..swap
    }
}

/// Nút "Mở lại" hiện trước nút Chụp khi cửa sổ vượt ngưỡng RAM.
fn reopen_button(slot: HWND, width: i32) -> RECT {
    let s = scale_of(slot);
    let px = |v: f32| (v * s) as i32;
    let shot = shot_button(slot, width);
    RECT {
        left: shot.left - px(66.0),
        right: shot.left - px(6.0),
        ..shot
    }
}

/// Dòng trên đầu ô theo log Roblox, kèm thời gian đã chơi; None = chưa vào game.
fn game_in(pid: u32) -> Option<String> {
    let text = |user: u64, game: String| match roblox_watch::time_in_game(user) {
        Some(time) => format!("{time} · Đang chơi: {game}"),
        None => format!("Đang chơi: {game}"),
    };
    if let Some(seen) = roblox_watch::seen(pid) {
        return seen.game.map(|game| text(seen.uid, game));
    }
    // Không ghép được log với PID: cửa sổ do hub mở thì vẫn biết tài khoản.
    let name = ACCOUNT_PIDS.with(|m| m.borrow().get(&pid).cloned())?;
    let account = accounts::list().into_iter().find(|a| a.name == name)?;
    Some(text(account.id, roblox_watch::game_of(account.id)?))
}

/// Bấm ↻: chọn cửa sổ; bấm lại chính nó: hủy; bấm ↻ ở ô khác: hai cửa sổ đổi chỗ.
fn swap_click(slot: HWND) {
    with_state(|st| {
        let idx = unsafe { GetWindowLongPtrW(slot, GWLP_USERDATA) } as usize;
        let source = SWAP_FROM.get();
        let Some(to) = st.embedded.iter().position(|e| e.slot == idx) else {
            // Ô trống: chuyển cửa sổ đã chọn sang đây.
            if let Some(from) = st.embedded.iter().position(|e| e.hwnd == source) {
                SWAP_FROM.set(0);
                let other = st.embedded[from].slot;
                st.embedded[from].slot = idx;
                move_child(st, &st.embedded[from]);
                remember_order(st);
                st.status = format!("Đã chuyển Slot {:02} sang Slot {:02}", other + 1, idx + 1);
                layout(st);
            }
            return;
        };
        match st.embedded.iter().position(|e| e.hwnd == source) {
            None => {
                // Ô đang phóng to che hết ô khác thì thu về trước.
                panes::clear();
                SWAP_FROM.set(st.embedded[to].hwnd);
                st.status = "Bấm ↻ ở ô muốn đổi chỗ, hoặc bấm lại nút cũ để hủy".into();
            }
            Some(from) if from == to => {
                SWAP_FROM.set(0);
                st.status = "Đã hủy đổi chỗ".into();
            }
            Some(from) => {
                SWAP_FROM.set(0);
                let other = st.embedded[from].slot;
                st.embedded[from].slot = idx;
                st.embedded[to].slot = other;
                for e in [&st.embedded[from], &st.embedded[to]] {
                    move_child(st, e);
                }
                remember_order(st);
                st.status = format!("Đã đổi Slot {:02} và Slot {:02}", other + 1, idx + 1);
            }
        }
        layout(st);
    });
}

/// Kiểu NHÚNG thật thì phải chuyển cửa sổ con sang ô mới.
fn move_child(st: &HubState, e: &Embedded) {
    if e.docked || e.scaled.is_some() {
        return;
    }
    let parent = st.slots[e.slot];
    unsafe {
        let _ = SetParent(hwnd_of(e.hwnd), parent);
        let rc = content_client(parent);
        let _ = SetWindowPos(
            hwnd_of(e.hwnd),
            HWND::default(),
            rc.left,
            rc.top,
            rc.right - rc.left,
            rc.bottom - rc.top,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// Đã bấm ↻ và đang chờ chọn ô đích.
fn swapping(st: &HubState) -> bool {
    st.embedded.iter().any(|e| e.hwnd == SWAP_FROM.get())
}

/// Hai nút ở góc phải thanh tiêu đề ô: (Tách, ✕).
fn header_buttons(slot: HWND, width: i32) -> (RECT, RECT) {
    let s = scale_of(slot);
    let px = |v: f32| (v * s) as i32;
    let close = RECT {
        left: width - px(34.0),
        top: (header_h(slot) - px(20.0)) / 2,
        right: width - px(8.0),
        bottom: (header_h(slot) + px(20.0)) / 2,
    };
    let pop = RECT {
        left: close.left - px(50.0),
        right: close.left - px(6.0),
        ..close
    };
    (pop, close)
}

/// Tách (close = false) hoặc đóng (close = true) cửa sổ trong một ô.
fn slot_action(slot: HWND, close: bool) {
    with_state(|st| {
        let idx = unsafe { GetWindowLongPtrW(slot, GWLP_USERDATA) } as usize;
        let Some(i) = st.embedded.iter().position(|e| e.slot == idx) else {
            return;
        };
        let e = st.embedded.remove(i);
        DETACHED.with(|d| d.borrow_mut().push(e.hwnd));
        st.status = if !close {
            release_one(&e);
            format!("Đã tách cửa sổ ở Slot {:02}", idx + 1)
        } else if kill_roblox(&e) {
            format!("Đã tắt game ở Slot {:02}", idx + 1)
        } else {
            release_one(&e);
            format!(
                "Không tắt được game ở Slot {:02}, đã tách ra ngoài",
                idx + 1
            )
        };
        layout(st);
    });
}

/// Giấu cửa sổ của tiến trình sắp tắt, để lúc đóng nó không chớp lên màn hình.
/// Cửa sổ đang treo thì bỏ qua, nếu không hub bị treo theo.
fn hide_roblox_windows(pid: u32) {
    let _buoc = do_lag::buoc("hide_roblox_windows");
    use windows::Win32::UI::WindowsAndMessaging::{self as wm, IsHungAppWindow};
    vm_reset();
    with_state(|st| {
        let before = st.embedded.len();
        st.embedded.retain(|e| {
            let mut owner = 0;
            unsafe { GetWindowThreadProcessId(hwnd_of(e.hwnd), Some(&mut owner)) };
            if owner == pid && e.thumb != 0 {
                unsafe {
                    let _ = DwmUnregisterThumbnail(e.thumb);
                }
            }
            owner != pid
        });
        if st.embedded.len() != before {
            layout(st);
        }
    });
    for raw in find_roblox_windows(std::process::id()) {
        let h = hwnd_of(raw);
        let mut owner = 0;
        unsafe {
            GetWindowThreadProcessId(h, Some(&mut owner));
            if owner == pid && !IsHungAppWindow(h).as_bool() {
                // Đẩy ra ngoài màn hình rồi mới ẩn. Gửi bất đồng bộ để không phải đợi Roblox trả lời.
                let x = GetSystemMetrics(SM_XVIRTUALSCREEN) - 8000;
                let _ = SetWindowPos(
                    h,
                    HWND::default(),
                    x,
                    0,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | wm::SWP_ASYNCWINDOWPOS,
                );
                let _ = wm::ShowWindowAsync(h, SW_HIDE);
            }
        }
    }
}

/// Tắt mọi tiến trình Roblox đang chạy (mục trong menu khay).
fn kill_all_roblox() {
    lag::cancel(None);
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    let mut closed = 0;
    for pid in roblox_watch::roblox_pids().unwrap_or_default() {
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
                continue;
            };
            do_lag::do_viec("an_cua_so_game", || hide_roblox_windows(pid));
            if do_lag::do_viec("tat_game", || TerminateProcess(process, 0).is_ok()) {
                closed += 1;
            }
            let _ = windows::Win32::Foundation::CloseHandle(process);
        }
    }
    vm_reset();
    let text = format!("Đã đóng {closed} Roblox");
    log_event(&text);
    set_status(text);
}

/// Tắt hẳn tiến trình Roblox của một ô. WM_CLOSE không đủ: Roblox chỉ thu xuống khay.
fn kill_roblox(e: &Embedded) -> bool {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd_of(e.hwnd), Some(&mut pid));
        // Chỉ tắt đúng tiến trình Roblox, không đụng chương trình khác.
        if !roblox_watch::roblox_pids().is_some_and(|p| p.contains(&pid)) {
            return false;
        }
        let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
            return false;
        };
        do_lag::do_viec("an_cua_so_game", || hide_roblox_windows(pid));
        let ok = do_lag::do_viec("tat_game", || TerminateProcess(process, 0).is_ok());
        let _ = windows::Win32::Foundation::CloseHandle(process);
        if ok {
            if e.thumb != 0 {
                let _ = DwmUnregisterThumbnail(e.thumb);
            }
            if ZOOM.get() == e.hwnd {
                ZOOM.set(0);
            }
            vm_reset();
            log_event(&format!("Đã tắt game bằng nút ✕ (PID {pid})"));
        }
        ok
    }
}

// ───────────────────────────── Slot (cửa sổ con chứa Roblox) ─────────────────────────────
fn send_timeout(h: HWND, msg: u32, wp: usize, lp: isize) {
    unsafe {
        let _ = SendMessageTimeoutW(h, msg, WPARAM(wp), LPARAM(lp), SMTO_ABORTIFHUNG, 100, None);
    }
}

fn notify_activation(child: HWND, active: bool) {
    if !FAKE_ACTIVATE || !active || IN_NOTIFY.get() || !responds(child) {
        return;
    }
    // Chỉ xếp thông điệp vào hàng đợi của Roblox, tuyệt đối không chờ UI thread của game.
    IN_NOTIFY.set(true);
    let tid = unsafe { GetCurrentThreadId() } as isize;
    unsafe {
        let _ = PostMessageW(child, WM_ACTIVATEAPP, WPARAM(active as usize), LPARAM(tid));
        let _ = PostMessageW(child, WM_ACTIVATE, WPARAM(active as usize), LPARAM(0));
    }
    IN_NOTIFY.set(false);
}

fn focus_child(child: HWND) {
    unsafe {
        if !IsWindow(child).as_bool() {
            return;
        }
        let _ = SetFocus(child);
        notify_activation(child, true);
        LAST_FOCUS.set(child.0 as isize);
    }
}

fn slot_child(slot: HWND) -> Option<HWND> {
    unsafe {
        GetWindow(slot, GW_CHILD)
            .ok()
            .filter(|c| !c.is_invalid() && IsWindow(*c).as_bool())
    }
}

fn slot_in_use(slot: HWND) -> bool {
    let idx = unsafe { GetWindowLongPtrW(slot, GWLP_USERDATA) } as usize;
    with_state_ref(|st| st.embedded.iter().any(|e| e.slot == idx)).unwrap_or(false)
}

/// (ô, cửa sổ game nếu là kiểu neo, vùng game đang hiện trên màn hình) của các ô có game.
/// `None` = trạng thái đang bận.
fn game_views() -> Option<Vec<(HWND, Option<HWND>, RECT)>> {
    with_state_ref(|st| {
        st.embedded
            .iter()
            .filter_map(|e| {
                let slot = *st.slots.get(e.slot)?;
                Some((
                    slot,
                    e.docked.then(|| hwnd_of(e.hwnd)),
                    display_rect(st, e)?,
                ))
            })
            .collect()
    })
}

fn set_hand_cursor() {
    use windows::Win32::UI::WindowsAndMessaging::IDC_HAND;
    unsafe {
        if let Ok(c) = LoadCursorW(None, IDC_HAND) {
            SetCursor(c);
        }
    }
}

/// Nút nào ở đầu ô đang nằm dưới điểm `p`.
fn slot_hot(slot: HWND, p: POINT) -> Option<usize> {
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(slot, &mut rc);
    }
    let (pop, close) = header_buttons(slot, rc.right);
    let all = [
        pop,
        close,
        swap_button(slot, rc.right),
        shot_button(slot, rc.right),
    ];
    all.iter().position(|r| ui::inside(r, p))
}

/// Vẽ cả một ô. Dùng cho cửa sổ ô và ảnh lúc kéo ô.
fn paint_slot(hwnd: HWND, hdc: windows::Win32::Graphics::Gdi::HDC, rc: RECT) {
    unsafe {
        let card = (ui::CARD * scale_of(hwnd)) as i32;
        fill(hdc, &rc, c_bg());
        round_box(hdc, &rc, card, c_slot(), c_slot());
        if slot_in_use(hwnd) {
            let s = scale_of(hwnd);
            let px = |v: f32| (v * s) as i32;
            let h = header_h(hwnd);
            let idx = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as usize;
            let head = RECT { bottom: h, ..rc };
            // Đang chọn ô để đổi chỗ: các ô khác sáng lên.
            let source = SWAP_FROM.get();
            let (waiting, mine) = with_state_ref(|st| {
                (
                    st.embedded.iter().any(|e| e.hwnd == source),
                    st.embedded
                        .iter()
                        .any(|e| e.hwnd == source && e.slot == idx),
                )
            })
            .unwrap_or((false, false));
            let target = waiting && !mine;
            // Đầu ô bo hai góc trên; phần dưới giữ màu ô.
            let top_bg = if target {
                mix(c_accent(), c_panel(), 30)
            } else {
                theme::get(C::DauO)
            };
            let over = perf::slot_over(idx);
            let top_bg = if over {
                mix(c_red(), theme::get(C::DauO), 28)
            } else {
                top_bg
            };
            // Viền bao cả ô: đang chọn chỗ đổi thì màu nhấn, vượt RAM thì đỏ.
            let frame = if target {
                Some(c_accent())
            } else if over {
                Some(c_red())
            } else {
                None
            };
            let w = if frame.is_some() { px(2.0).max(2) } else { 0 };
            if let Some(color) = frame {
                round_box(hdc, &rc, card, color, color);
            }
            let inner = RECT {
                left: w,
                top: w,
                right: rc.right - w,
                bottom: rc.bottom - w,
            };
            let round = card - 2 * w;
            if frame.is_some() {
                round_box(hdc, &inner, round, c_slot(), c_slot());
            }
            let tall = RECT {
                bottom: h + card / 2,
                ..inner
            };
            round_box(hdc, &tall, round, top_bg, top_bg);
            fill(hdc, &RECT { top: h, ..tall }, c_slot());
            decor::paint(hwnd, hdc, decor::Spot::Slot { empty: false });
            let badge = RECT {
                left: px(8.0),
                top: px(6.0),
                right: px(70.0),
                bottom: h - px(6.0),
            };
            let tint = mix(theme::get(C::NhanSlot), theme::get(C::DauO), 15);
            round_box(hdc, &badge, px(ui::BUTTON), tint, tint);
            let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
            draw_text(
                hdc,
                &format!("SLOT {:02}", idx + 1),
                &badge,
                theme::get(C::NhanSlot),
                true,
                center,
            );
            let pid = with_state_ref(|st| {
                st.embedded.iter().find(|e| e.slot == idx).map(|e| {
                    let mut pid = 0u32;
                    GetWindowThreadProcessId(hwnd_of(e.hwnd), Some(&mut pid));
                    pid
                })
            })
            .flatten()
            .unwrap_or(0);
            let shot = shot_button(hwnd, rc.right);
            let again = reopen_button(hwnd, rc.right);
            let title = RECT {
                left: badge.right + px(8.0),
                right: if over { again.left } else { shot.left } - px(6.0),
                ..head
            };
            let label = ACCOUNT_PIDS.with(|m| match m.borrow().get(&pid) {
                Some(name) => name.clone(),
                None => roblox_watch::name_of_window(pid)
                    .unwrap_or_else(|| format!("Roblox • PID {pid}")),
            });
            // Đo bề rộng chữ để xếp: tên, RAM, rồi tên game.
            let width = |text: &str, font: isize| {
                let mut size = SIZE::default();
                let old = SelectObject(hdc, HFONT(font as *mut c_void));
                let _ = windows::Win32::Graphics::Gdi::GetTextExtentPoint32W(
                    hdc,
                    &wide(text),
                    &mut size,
                );
                SelectObject(hdc, old);
                size.cx
            };
            let mut game_left =
                title.left + width(&single::mask(&label), FONT_BOLD.get()) + px(14.0);
            if let Some(usage) = perf::usage(pid) {
                let x = game_left - px(2.0);
                perf::ram_icon(hdc, x, (title.top + title.bottom) / 2, scale_of(hwnd));
                let at = RECT {
                    left: x + px(22.0),
                    ..title
                };
                draw_text(
                    hdc,
                    &usage,
                    &at,
                    c_text(),
                    false,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                game_left = at.left + width(&usage, FONT.get()) + px(14.0);
            }
            let mut text_end = game_left;
            // Ô quá hẹp thì bỏ, không đè lên các nút.
            if title.right - game_left > px(48.0) {
                let at = RECT {
                    left: game_left,
                    ..title
                };
                let text = match game_in(pid) {
                    Some(text) => text,
                    None => "Chưa vào game".into(),
                };
                draw_text(
                    hdc,
                    &text,
                    &at,
                    c_muted(),
                    false,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                text_end = game_left + width(&text, FONT.get()) + px(10.0);
            }
            let label = single::mask(&label);
            draw_text(
                hdc,
                &label,
                &title,
                c_text(),
                true,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            if over {
                let bg = ui::state(hwnd, &again, theme::get(C::NutMoLai));
                round_box(hdc, &again, px(ui::BUTTON), bg, bg);
                draw_text(
                    hdc,
                    "Mở lại",
                    &again,
                    theme::get(C::ChuNutMoLai),
                    false,
                    center,
                );
            }
            let free = RECT {
                left: text_end,
                ..title
            };
            decor::paint(hwnd, hdc, decor::Spot::SlotHead(free));
            let swap = swap_button(hwnd, rc.right);
            let (bg, fg) = if target {
                (c_accent(), c_on_accent())
            } else if mine {
                (theme::get(C::NutO), c_accent())
            } else {
                (theme::get(C::NutO), theme::get(C::ChuNutO))
            };
            let bg = ui::state(hwnd, &swap, bg);
            round_box(hdc, &swap, px(ui::BUTTON), bg, bg);
            draw_text(hdc, "↻", &swap, fg, true, center);
            let (pop, close) = header_buttons(hwnd, rc.right);
            for (r, label) in [(shot, "Chụp"), (pop, "Tách"), (close, "✕")] {
                let bg = ui::state(hwnd, &r, theme::get(C::NutO));
                round_box(hdc, &r, px(ui::BUTTON), bg, bg);
                draw_text(hdc, label, &r, theme::get(C::ChuNutO), false, center);
            }
        }
        if slot_child(hwnd).is_none() && !slot_in_use(hwnd) {
            let s = scale_of(hwnd);
            let moving = with_state_ref(swapping).unwrap_or(false);
            let edge = if moving { c_accent() } else { c_soft() };
            let pen = CreatePen(windows::Win32::Graphics::Gdi::PS_DASH, 1, edge);
            let brush = CreateSolidBrush(c_panel());
            let op = SelectObject(hdc, pen);
            let ob = SelectObject(hdc, brush);
            let round = ui::scaled_corner(card);
            let _ = RoundRect(hdc, 0, 0, rc.right, rc.bottom, round, round);
            SelectObject(hdc, ob);
            SelectObject(hdc, op);
            let _ = DeleteObject(pen);
            let _ = DeleteObject(brush);
            decor::paint(hwnd, hdc, decor::Spot::Slot { empty: true });

            let idx = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as usize;
            let mid = rc.bottom / 2;
            if rc.bottom > (170.0 * s) as i32 {
                let d = (44.0 * s) as i32;
                let cx = rc.right / 2;
                let cy = mid - (56.0 * s) as i32;
                let pen = CreatePen(PS_SOLID, 1, c_border());
                let brush = CreateSolidBrush(c_panel());
                let op = SelectObject(hdc, pen);
                let ob = SelectObject(hdc, brush);
                let _ = RoundRect(hdc, cx - d / 2, cy - d / 2, cx + d / 2, cy + d / 2, d, d);
                SelectObject(hdc, ob);
                SelectObject(hdc, op);
                let _ = DeleteObject(pen);
                let _ = DeleteObject(brush);
                let plus = RECT {
                    left: cx - d / 2,
                    top: cy - d / 2,
                    right: cx + d / 2,
                    bottom: cy + d / 2,
                };
                draw_text(
                    hdc,
                    "+",
                    &plus,
                    c_muted(),
                    true,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            let top = RECT {
                left: rc.left,
                top: mid - (30.0 * s) as i32,
                right: rc.right,
                bottom: mid,
            };
            let bot = RECT {
                left: rc.left,
                top: mid + (2.0 * s) as i32,
                right: rc.right,
                bottom: mid + (30.0 * s) as i32,
            };
            draw_text(
                hdc,
                &format!("SLOT {:02}", idx + 1),
                &top,
                c_text(),
                true,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            draw_text(
                hdc,
                if moving {
                    "Bấm vào đây để chuyển cửa sổ sang ô này"
                } else {
                    "Trống · mở Roblox sẽ tự nhúng vào đây"
                },
                &bot,
                if moving { c_accent() } else { c_muted() },
                false,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
        decor::paint(hwnd, hdc, decor::Spot::SlotTop);
    }
}

unsafe extern "system" fn slot_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    ui::track(hwnd, msg, lp, |p| slot_hot(hwnd, p));
    unsafe {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                // Ô game: không phủ tuyết.
                do_lag::do_viec("ve_o", || {
                    ui::buffered_plain(hwnd, |hdc, rc| paint_slot(hwnd, hdc, rc));
                });
                LRESULT(0)
            }
            WM_SIZE => {
                let _ = InvalidateRect(hwnd, None, true);
                if let Some(child) = slot_child(hwnd) {
                    let rc = content_client(hwnd);
                    let _ = SetWindowPos(
                        child,
                        HWND::default(),
                        rc.left,
                        rc.top,
                        rc.right - rc.left,
                        rc.bottom - rc.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    let _ = windows::Win32::Graphics::Gdi::RedrawWindow(
                        child,
                        None,
                        None,
                        windows::Win32::Graphics::Gdi::RDW_INVALIDATE
                            | windows::Win32::Graphics::Gdi::RDW_UPDATENOW
                            | windows::Win32::Graphics::Gdi::RDW_ALLCHILDREN,
                    );
                }
                LRESULT(0)
            }
            // Người dùng click vào cửa sổ Roblox bên trong slot -> chuyển focus bàn phím cho nó.
            WM_PARENTNOTIFY => {
                let ev = (wp.0 & 0xFFFF) as u32;
                if ev == WM_LBUTTONDOWN || ev == WM_RBUTTONDOWN || ev == WM_MBUTTONDOWN {
                    if let Some(child) = slot_child(hwnd) {
                        focus_child(child);
                    }
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            // Click vào ô (ảnh thu nhỏ) không được kích hoạt hub, nếu không bàn phím sẽ rơi về hub.
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if slot_in_use(hwnd) {
                    let (x, y) = (
                        (lp.0 & 0xFFFF) as i16 as i32,
                        (lp.0 >> 16 & 0xFFFF) as i16 as i32,
                    );
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let (pop, close) = header_buttons(hwnd, rc.right);
                    let hit = |r: RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
                    if hit(pop) || hit(close) {
                        slot_action(hwnd, hit(close));
                    } else if hit(swap_button(hwnd, rc.right)) {
                        swap_click(hwnd);
                    } else if hit(shot_button(hwnd, rc.right)) {
                        shot::take(hwnd);
                    } else if perf::slot_over(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as usize)
                        && hit(reopen_button(hwnd, rc.right))
                    {
                        perf::reopen(hwnd);
                    } else if msg == WM_LBUTTONDBLCLK && y >= 0 && y < header_h(hwnd) {
                        panes::toggle(hwnd);
                    } else if y >= 0 && y < header_h(hwnd) {
                        slotdrag::press(hwnd);
                    }
                } else {
                    swap_click(hwnd);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE if slotdrag::active() => {
                slotdrag::step(false);
                LRESULT(0)
            }
            WM_LBUTTONUP if slotdrag::active() => {
                slotdrag::step(true);
                LRESULT(0)
            }
            windows::Win32::UI::WindowsAndMessaging::WM_TIMER if wp.0 == slotdrag::TIMER => {
                slotdrag::step(false);
                LRESULT(0)
            }
            // Rê vào nút hoặc thanh tiêu đề (nắm kéo được) thì hiện bàn tay.
            WM_SETCURSOR => {
                let mut p = POINT::default();
                if !slot_in_use(hwnd) && with_state_ref(swapping) == Some(true) {
                    set_hand_cursor();
                    return LRESULT(1);
                }
                if slot_in_use(hwnd)
                    && GetCursorPos(&mut p).is_ok()
                    && ScreenToClient(hwnd, &mut p).as_bool()
                {
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let (pop, close) = header_buttons(hwnd, rc.right);
                    let swap = swap_button(hwnd, rc.right);
                    if point_in(&pop, p)
                        || point_in(&close, p)
                        || point_in(&swap, p)
                        || point_in(&shot_button(hwnd, rc.right), p)
                        || (perf::slot_over(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as usize)
                            && point_in(&reopen_button(hwnd, rc.right), p))
                        || (p.y >= 0 && p.y < header_h(hwnd) && panes::maxed() == 0)
                    {
                        set_hand_cursor();
                        return LRESULT(1);
                    }
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_MOUSEACTIVATE => LRESULT(3), // MA_NOACTIVATE
            WM_SETFOCUS => {
                if let Some(child) = slot_child(hwnd) {
                    focus_child(child);
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

// ───────────────────────────── Bố cục ─────────────────────────────
fn eff_grid(pref: Option<usize>, needed: usize) -> (i32, i32) {
    let start = pref.unwrap_or(0).min(PRESETS.len() - 1);
    for p in &PRESETS[start..] {
        if (p.0 * p.1) as usize >= needed {
            return (p.0, p.1);
        }
    }
    // Vượt các preset: tự xếp lưới gần vuông (10 cửa sổ -> 4×3, 26 -> 6×5 ...).
    let n = needed.max(1) as i32;
    let cols = (n as f32).sqrt().ceil() as i32;
    let rows = (n + cols - 1) / cols;
    (cols, rows)
}

fn create_slot(parent: HWND, idx: usize) -> HWND {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let sh = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("RobloxHubSlot"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
            0,
            0,
            10,
            10,
            parent,
            None,
            instance,
            None,
        )
        .unwrap_or_default();
        SetWindowLongPtrW(sh, GWLP_USERDATA, idx as isize);
        sh
    }
}

fn ensure_slots(st: &mut HubState, n: usize) {
    let n = n.min(MAX_SLOTS);
    while st.slots.len() < n {
        let i = st.slots.len();
        st.slots.push(create_slot(gpui_vo::khung(), i));
    }
}

fn layout(st: &mut HubState) {
    let _buoc = do_lag::buoc("layout");
    do_lag::do_viec("doi_bo_cuc", || layout_now(st));
}

fn layout_now(st: &mut HubState) {
    snow::hush();
    unsafe {
        let hwnd = st.main;
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let s = scale_of(hwnd);
        let px = |v: i32| (v as f32 * s).round() as i32;
        let size = |path| labels::size(path) as i32;
        let bar_h = px(size("/thanh_tren/cao"));
        let status_h = px(32);
        let m = px(12);
        let gap = px(12);

        // Hàng nút: tổng bề rộng cần có (chưa thu nhỏ), rồi co cho vừa cửa sổ.
        let (input, space) = (size("/thanh_tren/o_id_game"), size("/thanh_tren/cach_nut"));
        let need: i32 = 24
            + input
            + 16
            + st.buttons
                .iter()
                .map(|b| b.w + space + if b.gap_before { 8 } else { 0 })
                .sum::<i32>();
        let fit = (rc.right as f32 / (need as f32 * s)).clamp(0.55, 1.0);
        if (fit - FIT.get()).abs() > 0.005 {
            FIT.set(fit);
            make_fonts((s * 96.0).round() as u32);
            system_window::refont();
        }
        let bx = |v: i32| (v as f32 * s * fit).floor() as i32;
        let by = px(size("/thanh_tren/le_doc"));
        let bh = bar_h - 2 * by - 1;
        // Ô ID game đứng đầu thanh.
        system_window::place_game_box(m, by, bx(input), bh);
        // Chừa khoảng trống giữa ô ID game và nút đầu tiên.
        let mut x = m + bx(input) + bx(16);
        let right: i32 = st
            .buttons
            .iter()
            .skip_while(|b| GetDlgCtrlID(b.hwnd) != ID_GRID_AUTO as i32)
            .map(|b| bx(b.w) + bx(space) + if b.gap_before { bx(8) } else { 0 })
            .sum::<i32>()
            - bx(16);
        for b in &st.buttons {
            if b.gap_before {
                x += bx(8);
                if b.w == 60 {
                    x = x.max(rc.right - m - right);
                }
            }
            let wpx = bx(b.w);
            // Nhật ký và Cài đặt đứng ngoài nhóm: cao bằng khung nhóm (nút + viền 4 mỗi phía).
            let id = GetDlgCtrlID(b.hwnd) as usize;
            let grow = if id == ID_SYS || id == ID_SETTINGS {
                (4.0 * s) as i32
            } else {
                0
            };
            let _ = MoveWindow(b.hwnd, x, by - grow, wpx, bh + 2 * grow, true);
            x += wpx + bx(space);
        }

        // Lưới slot
        let moving = swapping(st);
        let mut needed = st.embedded.iter().map(|e| e.slot + 1).max().unwrap_or(0);
        if moving {
            needed = needed.max(st.embedded.len() + 1);
        }
        let (cols, rows) = eff_grid(st.pref, needed);
        ensure_slots(st, (cols * rows) as usize);
        let side_w = if sidebar::is_open() {
            px(settings::sidebar_width()).min(rc.right / 2)
        } else {
            0
        };
        let area_w = (rc.right - 2 * m - side_w).max(100);
        let log_h = if system_window::is_open() {
            px(240).min(rc.bottom / 2)
        } else {
            0
        };
        system_window::place_panel(0, rc.bottom - status_h - log_h, rc.right, log_h);
        sidebar::place(
            rc.right - side_w,
            bar_h,
            side_w,
            (rc.bottom - bar_h - status_h - log_h).max(0),
        );
        let area_h = (rc.bottom - bar_h - status_h - log_h - 2 * m).max(100);
        let slot_w = ((area_w - gap * (cols - 1)) / cols).max(80);
        let slot_h = ((area_h - gap * (rows - 1)) / rows).max(60);
        let maxed = panes::maxed_slot(st);
        let mut slot_moves: Vec<(HWND, i32, i32, i32, i32)> = Vec::new();
        for (i, slot) in st.slots.iter().enumerate() {
            if let Some(m_slot) = maxed {
                if i == m_slot {
                    slot_moves.push((*slot, m, bar_h + m, area_w, area_h));
                } else {
                    let _ = ShowWindow(*slot, SW_HIDE);
                }
            } else if (i as i32) < cols * rows {
                let c = i as i32 % cols;
                let r = i as i32 / cols;
                let tri = !moving && cols == 2 && rows == 2 && needed == 3;
                let duo = !moving && cols == 2 && rows == 2 && needed == 2;
                if (tri && i == 3) || (duo && i >= 2) {
                    let _ = ShowWindow(*slot, SW_HIDE);
                    continue;
                }
                let wide = cols == 2 && rows == 1 && st.render.is_some();
                let slot_h = if wide {
                    slot_h.min(slot_w * 9 / 16 + px(size("/dau_o/cao")))
                } else {
                    slot_h
                };
                let sy = if duo || wide {
                    bar_h + m + (area_h - slot_h) / 2
                } else {
                    bar_h + m + r * (slot_h + gap)
                };
                let sx = if tri && i == 2 {
                    m + (area_w - slot_w) / 2
                } else {
                    m + c * (slot_w + gap)
                };
                slot_moves.push((*slot, sx, sy, slot_w, slot_h));
            } else {
                let _ = ShowWindow(*slot, SW_HIDE);
            }
        }
        if !slot_moves.is_empty() {
            let mut batch_ok = false;
            if let Ok(mut batch) = windows::Win32::UI::WindowsAndMessaging::BeginDeferWindowPos(
                slot_moves.len() as i32,
            ) {
                batch_ok = true;
                for (slot, x, y, w, h) in &slot_moves {
                    match windows::Win32::UI::WindowsAndMessaging::DeferWindowPos(
                        batch,
                        *slot,
                        HWND::default(),
                        *x,
                        *y,
                        *w,
                        *h,
                        windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE
                            | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                            | windows::Win32::UI::WindowsAndMessaging::SWP_SHOWWINDOW,
                    ) {
                        Ok(next) => batch = next,
                        Err(_) => {
                            batch_ok = false;
                            break;
                        }
                    }
                }
                if batch_ok {
                    batch_ok =
                        windows::Win32::UI::WindowsAndMessaging::EndDeferWindowPos(batch).is_ok();
                }
            }
            if !batch_ok {
                for (slot, x, y, w, h) in slot_moves {
                    let _ = SetWindowPos(
                        slot,
                        HWND::default(),
                        x,
                        y,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
                    );
                }
            }
        }
        // Bắt khung và mọi ô vẽ lại. Thiếu bước này thì hình nền, viền chọn ô và chữ trong ô
        // còn nguyên hình cũ cho tới khi có thứ khác (tuyết, rê chuột) vô tình vẽ đè.
        // Chỉ đánh dấu, không ép vẽ ngay: đang giữ khóa trạng thái thì ô sẽ ra trống trơn.
        let _ = InvalidateRect(gpui_vo::khung(), None, false);
        for slot in &st.slots {
            let _ = InvalidateRect(*slot, None, true);
        }
        settings::repaint();
    }
    ACTIVE.set(st.sync || st.embedded.iter().any(|e| e.scaled.is_some()));
    reposition_docked(st);
    // Hình góc của ô có game phải đọc trạng thái, mà ở đây đang giữ khóa: gửi lại cho mình.
    unsafe {
        let _ = PostMessageW(st.main, WM_SYNC_CORNERS, WPARAM(0), LPARAM(0));
    }
}

// ───────────────────────────── Nhúng / trả cửa sổ Roblox ─────────────────────────────
unsafe extern "system" fn enum_roblox(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut cls);
        if n <= 0 {
            return BOOL(1);
        }
        let name = String::from_utf16_lossy(&cls[..n as usize]);
        // Cửa sổ game Roblox Player có class "WINDOWSCLIENT".
        if name != "WINDOWSCLIENT" {
            return BOOL(1);
        }
        let ctx = &mut *(lparam.0 as *mut (u32, Vec<isize>));
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != ctx.0 {
            ctx.1.push(hwnd.0 as isize);
        }
    }
    BOOL(1)
}

fn find_roblox_windows(own_pid: u32) -> Vec<isize> {
    let _buoc = do_lag::buoc("find_roblox_windows");
    let mut ctx: (u32, Vec<isize>) = (own_pid, Vec::new());
    unsafe {
        let _ = EnumWindows(Some(enum_roblox), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.1
}

// ───────────────────────────── Giấu cửa sổ mới cho tới khi vào ô ─────────────────────────────
thread_local! {
    /// Cửa sổ vừa mở, đang được giấu chờ nhúng.
    static WAITING: RefCell<Vec<Waiting>> = const { RefCell::new(Vec::new()) };
}

struct Waiting {
    raw: isize,
    /// Vị trí và kiểu mở rộng gốc.
    rect: RECT,
    ex: isize,
    since: Instant,
    /// Đang trong suốt.
    clear: bool,
}

/// Quá lâu mà chưa vào được ô thì trả cửa sổ về chỗ cũ.
const WAIT_MAX: Duration = Duration::from_secs(20);

/// Hub còn muốn nhúng cửa sổ mới không. Luồng giấu sớm không đọc được trạng thái hub.
static HIDE_NEW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Cửa sổ luồng giấu sớm đã làm trong suốt: hwnd -> (kiểu mở rộng gốc, lúc giấu).
static EARLY: std::sync::Mutex<std::collections::BTreeMap<isize, (isize, Instant)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

fn early() -> std::sync::MutexGuard<'static, std::collections::BTreeMap<isize, (isize, Instant)>> {
    EARLY.lock().unwrap_or_else(|e| e.into_inner())
}

/// Luồng chỉ làm một việc: thấy cửa sổ Roblox mới là làm trong suốt ngay, không xếp hàng
/// sau việc vẽ của giao diện (nguyên nhân cửa sổ kịp nháy trắng).
fn start_early_hide() {
    std::thread::spawn(|| unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG};
        let _hook = SetWinEventHook(
            EVENT_OBJECT_CREATE,
            EVENT_OBJECT_SHOW,
            None,
            Some(early_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }
    });
}

unsafe extern "system" fn early_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // Mỗi cửa sổ chỉ xét một lần: hub tự ẩn/hiện lúc nhúng thì không được giấu lại.
    thread_local!(static DONE: RefCell<std::collections::HashSet<isize>> = RefCell::default());
    if !(event == EVENT_OBJECT_CREATE || event == EVENT_OBJECT_SHOW)
        || object != OBJID_WINDOW.0
        || child != 0
        || hwnd.is_invalid()
        || !HIDE_NEW.load(std::sync::atomic::Ordering::Relaxed)
    {
        return;
    }
    unsafe {
        if GetAncestor(hwnd, GA_ROOT) != hwnd || !is_roblox_window(hwnd) {
            return;
        }
        let raw = hwnd.0 as isize;
        if !DONE.with(|d| d.borrow_mut().insert(raw)) {
            return;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if ex as u32 & WS_EX_LAYERED.0 == 0 {
            early().insert(raw, (ex, Instant::now()));
            hide_clear(hwnd);
        }
    }
}

/// Cửa sổ game, hoặc cửa sổ chờ đủ to của Roblox (không tính hộp báo lỗi).
fn is_roblox_window(hwnd: HWND) -> bool {
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    let mut cls = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut cls) };
    let class = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
    if class == "#32770" {
        return false;
    }
    if class != "WINDOWSCLIENT" {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut r) }.is_err()
            || r.right - r.left < 200
            || r.bottom - r.top < 120
        {
            return false;
        }
    }
    let mut pid = 0u32;
    let mut path = [0u16; 520];
    let mut len = path.len() as u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = windows::Win32::Foundation::CloseHandle(process);
        ok.is_ok()
            && String::from_utf16_lossy(&path[..len as usize]).ends_with("RobloxPlayerBeta.exe")
    }
}

/// Trả lại những cửa sổ đã giấu sớm mà rốt cuộc hub không nhận (hoặc hub đang thoát).
fn restore_early(embedded: &[isize], all: bool) {
    let _buoc = do_lag::buoc("restore_early");
    let waiting: Vec<isize> = WAITING.with(|w| w.borrow().iter().map(|x| x.raw).collect());
    let mut tra_lai: Vec<(isize, isize)> = Vec::new();
    early().retain(|&raw, &mut (ex, since)| {
        if embedded.contains(&raw) || !unsafe { IsWindow(hwnd_of(raw)) }.as_bool() {
            return false;
        }
        if !all && (waiting.contains(&raw) || since.elapsed() < WAIT_MAX) {
            return true;
        }
        tra_lai.push((raw, ex));
        false
    });
    // SetWindowLongPtrW chờ tiến trình Roblox trả lời nên không gọi trên luồng giao diện,
    // cũng không gọi khi đang giữ khóa EARLY. Lúc thoát (all) thì gọi tại chỗ cho chắc.
    let tra = move || {
        for (raw, ex) in tra_lai {
            if all && !responds(hwnd_of(raw)) {
                continue;
            }
            unsafe {
                SetWindowLongPtrW(hwnd_of(raw), GWL_EXSTYLE, ex);
            }
        }
    };
    if all {
        tra();
    } else {
        std::thread::spawn(tra);
    }
}

/// Windows báo ngay khi có cửa sổ hiện lên hoặc di chuyển, sớm hơn vòng quét 400ms.
thread_local! {
    /// Giới hạn việc sửa cửa sổ Roblox do bão EVENT_OBJECT_LOCATIONCHANGE.
    static LAST_GUARD: std::cell::RefCell<std::collections::HashMap<isize, Instant>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

unsafe extern "system" fn window_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    if ![
        EVENT_OBJECT_CREATE,
        EVENT_OBJECT_SHOW,
        EVENT_OBJECT_LOCATIONCHANGE,
    ]
    .contains(&event)
        || object != OBJID_WINDOW.0
        || child != 0
        || hwnd.is_invalid()
    {
        return;
    }
    unsafe {
        let mut cls = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut cls);
        if n <= 0 {
            return;
        }
        let class = String::from_utf16_lossy(&cls[..n as usize]);
        if class != "WINDOWSCLIENT" {
            // Cửa sổ chờ (splash) của tiến trình Roblox chưa có ô: cũng giấu.
            if event == EVENT_OBJECT_SHOW && is_splash(hwnd, &class) {
                park_new(hwnd.0 as isize);
            }
            return;
        }
        if event != EVENT_OBJECT_CREATE {
            let raw = hwnd.0 as isize;
            let tracked =
                with_state_ref(|st| st.embedded.iter().any(|e| e.hwnd == raw)) == Some(true);
            if tracked {
                let run_guard = LAST_GUARD.with(|last| {
                    let now = Instant::now();
                    let mut last = last.borrow_mut();
                    if last.get(&raw).is_some_and(|previous| {
                        now.duration_since(*previous) < Duration::from_millis(150)
                    }) {
                        false
                    } else {
                        last.retain(|_, previous| {
                            now.duration_since(*previous) < Duration::from_secs(10)
                        });
                        last.insert(raw, now);
                        true
                    }
                });
                if !run_guard {
                    return;
                }
            }
            if guard_embedded(raw) {
                return;
            }
        }
        // Lúc mới tạo cửa sổ chưa hiện: làm trong suốt luôn để không kịp chớp.
        let visible = IsWindowVisible(hwnd).as_bool();
        if IsIconic(hwnd).as_bool() || (!visible && event != EVENT_OBJECT_CREATE) {
            return;
        }
    }
    park_new(hwnd.0 as isize);
}

/// Cửa sổ khác (không phải cửa sổ game) của một Roblox chưa được nhúng, đủ to để người ta thấy.
fn is_splash(hwnd: HWND, class: &str) -> bool {
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    // #32770 là hộp báo lỗi của Windows: phải để người dùng thấy.
    if class == "#32770" || unsafe { GetAncestor(hwnd, GA_ROOT) } != hwnd {
        return false;
    }
    let mut r = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut r) }.is_err()
        || r.right - r.left < 200
        || r.bottom - r.top < 120
    {
        return false;
    }
    let mut pid = 0u32;
    let mut path = [0u16; 520];
    let mut len = path.len() as u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = windows::Win32::Foundation::CloseHandle(process);
        if ok.is_err() {
            return false;
        }
    }
    if !String::from_utf16_lossy(&path[..len as usize]).ends_with("RobloxPlayerBeta.exe") {
        return false;
    }
    let same_pid = |raw: isize| {
        let mut owner = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd_of(raw), Some(&mut owner)) };
        owner == pid
    };
    let free = with_state_ref(|st| !st.embedded.iter().any(|e| same_pid(e.hwnd))) == Some(true)
        && !DETACHED.with(|d| d.borrow().iter().any(|&w| same_pid(w)));
    if free && !WAITING.with(|w| w.borrow().iter().any(|x| x.raw == hwnd.0 as isize)) {
        log_event(&format!(
            "Cửa sổ phụ của Roblox (giấu nếu sẽ nhúng): class={class} {}",
            window_brief(hwnd.0 as isize)
        ));
    }
    free
}

/// Cửa sổ đã thu nhỏ vào ô mà Roblox tự đổi (đăng nhập lại, toàn màn hình) thì sửa ngay,
/// không đợi vòng quét. true = cửa sổ này đang ở trong ô.
fn guard_embedded(raw: isize) -> bool {
    let Some(Some((scaled, park_x, vmouse, render_size))) = with_state_ref(|st| {
        st.embedded
            .iter()
            .find(|e| e.hwnd == raw)
            .map(|e| (e.scaled.is_some(), e.park_x, st.vmouse, e.scaled))
    }) else {
        return false;
    };
    if !scaled {
        return true;
    }
    let h = hwnd_of(raw);
    unsafe {
        // Cửa sổ render phải luôn giữ lớp trong suốt/toolwindow khi chuột ảo được bật.
        if vmouse > 0 {
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let required = WS_EX_LAYERED.0 | WS_EX_TOOLWINDOW.0;
            if ex & required != required {
                let _ = SetWindowLongPtrW(h, GWL_EXSTYLE, (ex | required) as isize);
                log_event("Roblox tự bỏ trạng thái trong suốt, hub đã đặt lại");
            }
            // Roblox đôi khi giữ WS_EX_LAYERED nhưng tự reset alpha; luôn ép lại mức 1.
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA);
        }

        let (rw, rh) = render_size.unwrap_or((0, 0));
        let (ox, _) = stage_origin();
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_ok() {
            let active_here = VM_ACTIVE.get() && VM_WIN.get() == raw;

            // Roblox có thể tự đổi kích thước khi đổi tài khoản/tải lại UI.
            // Giữ đúng kích thước render, nhưng không đẩy cửa sổ đang được chuột ảo
            // điều khiển ra khỏi vị trí tương tác hiện tại.
            if rw > 0 && rh > 0 && (r.right - r.left != rw || r.bottom - r.top != rh) {
                let x = if active_here { r.left } else { park_x };
                let y = if active_here { r.top } else { 0 };
                let _ = SetWindowPos(
                    h,
                    HWND::default(),
                    x,
                    y,
                    rw,
                    rh,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
                log_event(&format!("Đã khôi phục kích thước Roblox về {rw}×{rh}"));
            }

            // r.right > ox nghĩa là Roblox tự nhảy ra màn hình. Cửa sổ đang được
            // chuột ảo điều khiển được phép nằm dưới Hub; mọi trường hợp khác phải đỗ lại.
            if park_x < ox && r.right > ox && !active_here {
                log_event(&format!(
                    "Roblox tự nhảy ra màn hình ({}×{}), hub đã đưa về",
                    r.right - r.left,
                    r.bottom - r.top
                ));
                vm_park(raw);
            }
        }
    }
    true
}

/// Thêm hoặc bỏ nút của một cửa sổ trên taskbar.
fn taskbar_button(h: HWND, show: bool) {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Shell::{ITaskbarList, TaskbarList};
    thread_local!(static LIST: std::cell::OnceCell<Option<ITaskbarList>> = const { std::cell::OnceCell::new() });
    LIST.with(|list| {
        let list = list.get_or_init(|| unsafe {
            let list: ITaskbarList =
                CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok()?;
            list.HrInit().ok()?;
            Some(list)
        });
        if let Some(list) = list {
            unsafe {
                let _ = if show {
                    list.AddTab(h)
                } else {
                    list.DeleteTab(h)
                };
            }
        }
    });
}

/// Cửa sổ sắp được nhúng thì đỗ ra ngoài màn hình, để nó không đè lên hub trong lúc chờ.
fn park_new(raw: isize) {
    let wanted = with_state_ref(|st| {
        st.auto_embed
            && !st.embedded.iter().any(|e| e.hwnd == raw)
            && !DETACHED.with(|d| d.borrow().contains(&raw))
            && pick_slot(st, raw).is_some()
    });
    if wanted != Some(true) {
        return;
    }
    let h = hwnd_of(raw);
    let mut r = RECT::default();
    if unsafe { GetWindowRect(h, &mut r) }.is_err() {
        return;
    }
    let keep = WAITING.with(|w| {
        let mut w = w.borrow_mut();
        if let Some(x) = w.iter().find(|x| x.raw == raw) {
            // Đã trả về vì chờ quá lâu thì thôi, không giấu nữa.
            let keep = x.since.elapsed() < WAIT_MAX;
            // Roblox đặt lại kiểu cửa sổ trong lúc tải thì làm trong suốt lại.
            if keep && x.clear {
                hide_clear(h);
            }
            return keep;
        }
        let now_ex = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) };
        // Luồng giấu sớm đã đổi kiểu rồi thì lấy lại kiểu gốc nó nhớ.
        let ex = early().get(&raw).map_or(now_ex, |e| e.0);
        // Cửa sổ vốn đã trong suốt kiểu riêng thì không đụng vào độ mờ của nó.
        let clear = ex as u32 & WS_EX_LAYERED.0 == 0;
        if clear {
            hide_clear(h);
        }
        w.push(Waiting {
            raw,
            rect: r,
            ex,
            since: Instant::now(),
            clear,
        });
        true
    });
    // Gỡ nút taskbar mỗi lần: nút được tạo lúc cửa sổ hiện, có thể sau lần gỡ đầu.
    if keep {
        taskbar_button(h, false);
    }
    let ox = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    if keep && r.right > ox {
        unsafe {
            let _ = SetWindowPos(
                h,
                HWND::default(),
                ox - (r.right - r.left + 64),
                r.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
}

/// Trong suốt hoàn toàn, không nút taskbar, không có trong Alt+Tab.
fn hide_clear(h: HWND) {
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let want = (ex | WS_EX_LAYERED.0 | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0;
        if ex != want {
            SetWindowLongPtrW(h, GWL_EXSTYLE, want as isize);
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
        }
    }
}

/// Bỏ trạng thái trong suốt.
fn unclear(x: &mut Waiting) {
    if std::mem::take(&mut x.clear) {
        unsafe {
            SetWindowLongPtrW(hwnd_of(x.raw), GWL_EXSTYLE, x.ex);
        }
    }
}

fn show_again(raw: isize, r: RECT) {
    unsafe {
        let _ = SetWindowPos(
            hwnd_of(raw),
            HWND::default(),
            r.left,
            r.top,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// Trả về chỗ cũ những cửa sổ chờ quá lâu (all = trả hết, khi thoát hub).
fn unpark_waiting(embedded: &[isize], all: bool) {
    let _buoc = do_lag::buoc("unpark_waiting");
    WAITING.with(|w| {
        w.borrow_mut().retain_mut(|x| {
            if embedded.contains(&x.raw) || !unsafe { IsWindow(hwnd_of(x.raw)) }.as_bool() {
                return false;
            }
            if all || x.since.elapsed() >= WAIT_MAX {
                unclear(x);
                let mut now = RECT::default();
                if unsafe { GetWindowRect(hwnd_of(x.raw), &mut now) }.is_ok()
                    && now.right <= unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) }
                {
                    show_again(x.raw, x.rect);
                }
                taskbar_button(hwnd_of(x.raw), true);
            }
            !all
        })
    });
}

// ───────────────────────────── Thứ tự ô (roblox-hub.slots) ─────────────────────────────
fn order_file() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("roblox-hub.slots"))
}

fn load_order() -> Vec<(String, usize)> {
    order_file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (key, slot) = l.split_once('\t')?;
            Some((key.to_string(), slot.parse().ok()?))
        })
        .collect()
}

/// Cửa sổ được nhận ra theo tên tài khoản; cửa sổ mở ngoài hub thì theo PID.
fn window_key(raw: isize) -> String {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd_of(raw), Some(&mut pid));
    }
    ACCOUNT_PIDS.with(|m| match m.borrow().get(&pid) {
        Some(name) => name.clone(),
        None => format!("pid:{pid}"),
    })
}

fn remember_order(st: &HubState) {
    let _buoc = do_lag::buoc("remember_order");
    let mut order = load_order();
    for e in &st.embedded {
        let key = window_key(e.hwnd);
        order.retain(|(k, s)| *k != key && *s != e.slot);
        order.push((key, e.slot));
    }
    if let Some(p) = order_file() {
        let text: String = order.iter().map(|(k, s)| format!("{k}\t{s}\n")).collect();
        let _ = std::fs::write(p, text);
    }
}

/// Không còn tiến trình Roblox nào thì quên thứ tự.
fn forget_order_if_idle() {
    let _buoc = do_lag::buoc("forget_order_if_idle");
    let Some(p) = order_file().filter(|p| p.exists()) else {
        return;
    };
    if roblox_watch::roblox_pids().is_some_and(|pids| pids.is_empty()) {
        let _ = std::fs::remove_file(p);
    }
}

/// Ô cũ của cửa sổ này; chưa có thì lấy ô trống không phải chỗ của cửa sổ đang chạy khác.
fn pick_slot(st: &HubState, raw: isize) -> Option<usize> {
    let _buoc = do_lag::buoc("pick_slot");
    let key = window_key(raw);
    let order = load_order();
    let free = |i: usize| !st.embedded.iter().any(|e| e.slot == i);
    if let Some(s) = workspace::wanted(&key).filter(|s| *s < MAX_SLOTS && free(*s)) {
        workspace::arrived(&key);
        return Some(s);
    }
    let held = workspace::reserved(&key);
    if let Some(&(_, s)) = order.iter().find(|(k, _)| *k == key) {
        if s < MAX_SLOTS && free(s) && !held.contains(&s) {
            return Some(s);
        }
    }
    let names = open_accounts();
    let pids = roblox_watch::roblox_pids().unwrap_or_default();
    let shown: Vec<String> = st.embedded.iter().map(|e| window_key(e.hwnd)).collect();
    let reserved: Vec<usize> = order
        .iter()
        .filter(|(k, _)| *k != key && !shown.contains(k))
        .filter(|(k, _)| match k.strip_prefix("pid:") {
            Some(pid) => pid.parse().is_ok_and(|p: u32| pids.contains(&p)),
            None => names.contains(k),
        })
        .map(|(_, s)| *s)
        .chain(held.iter().copied())
        .collect();
    (0..MAX_SLOTS)
        .find(|&i| free(i) && !reserved.contains(&i))
        .or_else(|| (0..MAX_SLOTS).find(|&i| free(i)))
}

fn embed(st: &mut HubState, raw: isize) -> bool {
    let _buoc = do_lag::buoc("embed");
    let Some(slot) = pick_slot(st, raw) else {
        st.status = format!("Hết slot (tối đa {MAX_SLOTS} cửa sổ)");
        return false;
    };
    let h = hwnd_of(raw);
    {
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(h, Some(&mut pid));
        }
        log_event(&format!(
            "Nhúng hwnd={raw:#x} pid={pid} vào Slot {:02}",
            slot + 1
        ));
    }
    unsafe {
        if !IsWindow(h).as_bool() {
            return false;
        }
        // Đưa về trạng thái thường trước khi lưu style/rect.
        if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let original = WAITING.with(|w| {
            w.borrow_mut().iter_mut().find(|x| x.raw == raw).map(|x| {
                unclear(x);
                x.rect
            })
        });
        let old_style = GetWindowLongPtrW(h, GWL_STYLE);
        let mut old_ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        // Lần trước hub tắt ngang thì cửa sổ còn trong suốt: đừng lưu lại trạng thái đó.
        if old_ex as u32 & WS_EX_LAYERED.0 != 0 {
            old_ex &= !((WS_EX_LAYERED.0 | WS_EX_TOOLWINDOW.0) as isize);
        }
        let mut old_rect = RECT::default();
        let _ = GetWindowRect(h, &mut old_rect);
        // Cửa sổ lấy lúc mới tạo có thể chưa có kích thước: khi đó giữ vị trí hiện tại.
        if let Some(r) = original.filter(|r| r.right > r.left) {
            old_rect = r;
        }

        // Cập nhật bố cục để slot có kích thước thật trước khi nhúng.
        let docked = st.dock_mode && st.render.is_none();
        panes::clear();
        st.embedded.push(Embedded {
            hwnd: raw,
            docked,
            slot,
            old_style,
            old_ex,
            old_rect,
            scaled: st.render,
            thumb: 0,
            park_x: 0,
        });
        layout(st);

        let slot_hwnd = st.slots[slot];

        if let Some((rw, rh)) = st.render {
            // Kiểu THU NHỎ: cửa sổ Roblox thật chạy ở rw×rh, đặt ngoài màn hình;
            // hub hiển thị bản thu nhỏ trực tiếp (DWM thumbnail) nên HUD/nút co đúng tỉ lệ.
            let mut style = old_style as u32;
            style &= !(WS_CAPTION.0
                | WS_THICKFRAME.0
                | WS_SYSMENU.0
                | WS_MINIMIZEBOX.0
                | WS_MAXIMIZEBOX.0);
            style |= WS_POPUP.0 | WS_VISIBLE.0;
            let _ = SetWindowLongPtrW(h, GWL_STYLE, style as isize);
            let mut ex = (old_ex as u32) & !WS_EX_APPWINDOW.0;
            if st.vmouse > 0 {
                ex |= WS_EX_TOOLWINDOW.0 | WS_EX_LAYERED.0;
                // Phải ẩn rồi hiện lại thì taskbar mới bỏ nút.
                let _ = ShowWindow(h, SW_HIDE);
            }
            let _ = SetWindowLongPtrW(h, GWL_EXSTYLE, ex as isize);
            if st.vmouse > 0 {
                // Gần như trong suốt mà vẫn nhận chuột (alpha 0 thì không nhận).
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA);
            }
            // Owner giữ Roblox phía sau Hub; vm_enter chỉ tạm bỏ owner khi
            // đưa game xuống ngay dưới cửa sổ Hub để nhận chuột ảo.
            let _ = SetWindowLongPtrW(h, GWLP_HWNDPARENT, st.main.0 as isize);
            let off_x = GetSystemMetrics(SM_XVIRTUALSCREEN) - (rw + 64);
            let _ = SetWindowPos(
                h,
                HWND::default(),
                off_x,
                0,
                rw,
                rh,
                SWP_NOZORDER
                    | SWP_NOACTIVATE
                    | SWP_FRAMECHANGED
                    | SWP_SHOWWINDOW
                    | SWP_ASYNCWINDOWPOS,
            );
            match DwmRegisterThumbnail(st.main, h) {
                Ok(t) => {
                    if let Some(e) = st.embedded.last_mut() {
                        e.thumb = t;
                        e.park_x = off_x;
                    }
                }
                Err(_) => {
                    if let Some(e) = st.embedded.pop() {
                        release_one(&e);
                    }
                    layout(st);
                    st.status = "Không tạo được thumbnail DWM cho cửa sổ Roblox".into();
                    return false;
                }
            }
            layout(st);
            st.status = format!("Đã thu nhỏ Roblox ({rw}×{rh}) vào Slot {:02}", slot + 1);
            return true;
        }

        if docked {
            // Kiểu NEO: giữ cửa sổ Roblox là top-level (để nó vẫn nhận chuột/phím như bình thường),
            // bỏ viền, đặt owner = hub (luôn nằm trên hub, không có nút taskbar, thu nhỏ theo hub).
            let mut style = old_style as u32;
            style &= !(WS_CAPTION.0
                | WS_THICKFRAME.0
                | WS_SYSMENU.0
                | WS_MINIMIZEBOX.0
                | WS_MAXIMIZEBOX.0);
            style |= WS_POPUP.0 | WS_VISIBLE.0;
            let _ = SetWindowLongPtrW(h, GWL_STYLE, style as isize);
            let ex = (old_ex as u32) & !WS_EX_APPWINDOW.0;
            let _ = SetWindowLongPtrW(h, GWL_EXSTYLE, ex as isize);
            let _ = SetWindowLongPtrW(h, GWLP_HWNDPARENT, st.main.0 as isize);
            place_docked(h, slot_hwnd, true);
            st.status = format!("Đã neo Roblox vào Slot {:02}", slot + 1);
            return true;
        }

        if SetParent(h, slot_hwnd).is_err() {
            st.embedded.pop();
            layout(st);
            return false;
        }

        // Top-level -> child: bỏ khung/tiêu đề, bỏ WS_POPUP, thêm WS_CHILD (làm SAU SetParent).
        let mut style = old_style as u32;
        style &= !(WS_CAPTION.0
            | WS_THICKFRAME.0
            | WS_SYSMENU.0
            | WS_MINIMIZEBOX.0
            | WS_MAXIMIZEBOX.0
            | WS_POPUP.0);
        style |= WS_CHILD.0 | WS_VISIBLE.0 | WS_CLIPSIBLINGS.0;
        let _ = SetWindowLongPtrW(h, GWL_STYLE, style as isize);

        let mut ex = old_ex as u32;
        ex &= !(WS_EX_APPWINDOW.0
            | WS_EX_WINDOWEDGE.0
            | WS_EX_CLIENTEDGE.0
            | WS_EX_DLGMODALFRAME.0
            | WS_EX_STATICEDGE.0
            | WS_EX_NOPARENTNOTIFY.0);
        let _ = SetWindowLongPtrW(h, GWL_EXSTYLE, ex as isize);

        let rc = content_client(slot_hwnd);
        let _ = SetWindowPos(
            h,
            HWND::default(),
            rc.left,
            rc.top,
            (rc.right - rc.left).max(160),
            (rc.bottom - rc.top).max(90),
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
        );
        let _ = InvalidateRect(slot_hwnd, None, true);
    }
    st.status = format!("Đã nhúng Roblox vào Slot {:02}", slot + 1);
    true
}

/// Kiểm tra tức thì trạng thái cửa sổ, không gửi thông điệp và không chờ tiến trình Roblox.
fn responds(h: HWND) -> bool {
    let _buoc = do_lag::buoc("responds");
    unsafe { IsWindow(h).as_bool() && !IsHungAppWindow(h).as_bool() }
}

fn place_docked(h: HWND, slot: HWND, frame: bool) {
    unsafe {
        let mut r = RECT::default();
        if !content_rect(slot, &mut r) || r.right - r.left <= 0 || r.bottom - r.top <= 0 {
            return;
        }
        let mut flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
        if frame {
            flags |= SWP_FRAMECHANGED | SWP_SHOWWINDOW;
        }
        // Hub ẩn ở khay: cửa sổ neo không tự ẩn theo, nên đỗ nó ra ngoài màn hình.
        let x = if IsWindowVisible(GetAncestor(slot, GA_ROOT)).as_bool() {
            r.left
        } else {
            GetSystemMetrics(SM_XVIRTUALSCREEN) - (r.right - r.left + 64)
        };
        let _ = SetWindowPos(
            h,
            HWND::default(),
            x,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            flags,
        );
    }
}

fn reposition_docked(st: &mut HubState) {
    let _buoc = do_lag::buoc("reposition_docked");
    unsafe {
        if IsIconic(st.main).as_bool() {
            return;
        }
        for e in &st.embedded {
            if e.scaled.is_some() {
                update_thumb(st.main, st.slots[e.slot], e);
            } else if e.docked && panes::covered(e.hwnd) {
                panes::park(hwnd_of(e.hwnd));
            } else if e.docked {
                place_docked(hwnd_of(e.hwnd), st.slots[e.slot], false);
            }
        }
    }
}

/// Kích thước client thật của cửa sổ Roblox (fallback: kích thước yêu cầu).
fn real_size(e: &Embedded) -> (i32, i32) {
    let fb = e.scaled.unwrap_or((1280, 720));
    unsafe {
        let mut rc = RECT::default();
        if GetClientRect(hwnd_of(e.hwnd), &mut rc).is_ok() && rc.right > 0 && rc.bottom > 0 {
            (rc.right, rc.bottom)
        } else {
            fb
        }
    }
}

/// Khung vừa khít (giữ tỉ lệ) trong ô: (x, y, w, h) theo toạ độ client của ô.
fn fit(sw: i32, sh: i32, rw: i32, rh: i32) -> (i32, i32, i32, i32) {
    let mut w = sw.max(1);
    let mut h = w * rh / rw.max(1);
    if h > sh {
        h = sh.max(1);
        w = h * rw / rh.max(1);
    }
    ((sw - w) / 2, (sh - h) / 2, w.max(1), h.max(1))
}

fn update_thumb(main: HWND, slot: HWND, e: &Embedded) {
    if e.scaled.is_none() || e.thumb == 0 {
        return;
    }
    let (rw, rh) = real_size(e);
    unsafe {
        let mut r = RECT::default();
        if !content_rect(slot, &mut r) {
            return;
        }
        let mut pt = POINT {
            x: r.left,
            y: r.top,
        };
        let _ = ScreenToClient(main, &mut pt);
        let (ox, oy, w, h) = fit(r.right - r.left, r.bottom - r.top, rw, rh);
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION
                | DWM_TNP_VISIBLE
                | DWM_TNP_SOURCECLIENTAREAONLY
                | DWM_TNP_OPACITY,
            rcDestination: RECT {
                left: pt.x + ox,
                top: pt.y + oy,
                right: pt.x + ox + w,
                bottom: pt.y + oy + h,
            },
            rcSource: RECT::default(),
            opacity: 255,
            fVisible: BOOL(!panes::covered(e.hwnd) as i32),
            fSourceClientAreaOnly: BOOL(1),
        };
        let _ = DwmUpdateThumbnailProperties(e.thumb, &props);
    }
}

/// Vùng (toạ độ màn hình) mà cửa sổ Roblox đang được hiển thị trên hub.
fn display_rect(st: &HubState, e: &Embedded) -> Option<RECT> {
    if panes::covered(e.hwnd) {
        return None;
    }
    unsafe {
        let mut r = RECT::default();
        if e.scaled.is_some() {
            if !content_rect(st.slots[e.slot], &mut r) {
                return None;
            }
            let (rw, rh) = real_size(e);
            let (ox, oy, w, h) = fit(r.right - r.left, r.bottom - r.top, rw, rh);
            Some(RECT {
                left: r.left + ox,
                top: r.top + oy,
                right: r.left + ox + w,
                bottom: r.top + oy + h,
            })
        } else {
            GetWindowRect(hwnd_of(e.hwnd), &mut r).ok()?;
            Some(r)
        }
    }
}

fn release_one(e: &Embedded) {
    let _buoc = do_lag::buoc("release_one");
    unsafe {
        let h = hwnd_of(e.hwnd);
        if !IsWindow(h).as_bool() {
            return;
        }
        if e.thumb != 0 {
            let _ = DwmUnregisterThumbnail(e.thumb);
        }
        let _ = SetWindowRgn(h, HRGN::default(), false);
        VM_REMEMBER.with_borrow_mut(|v| v.retain(|w| *w != e.hwnd));
        if e.scaled.is_some() {
            let _ = ShowWindow(h, SW_HIDE);
            // Có thể đang "luôn trên cùng" vì từng nằm ngay dưới hub.
            let _ = SetWindowPos(
                h,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        if ZOOM.get() == e.hwnd {
            ZOOM.set(0);
        }
        if e.docked || e.scaled.is_some() {
            let _ = SetWindowLongPtrW(h, GWLP_HWNDPARENT, 0);
        } else {
            let _ = SetParent(h, HWND::default());
        }
        let _ = SetWindowLongPtrW(h, GWL_STYLE, e.old_style);
        let _ = SetWindowLongPtrW(h, GWL_EXSTYLE, e.old_ex);
        let w = (e.old_rect.right - e.old_rect.left).max(960);
        let hh = (e.old_rect.bottom - e.old_rect.top).max(540);
        let _ = SetWindowPos(
            h,
            HWND::default(),
            e.old_rect.left,
            e.old_rect.top,
            w,
            hh,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
        );
        taskbar_button(h, true);
    }
}

fn release_all(st: &mut HubState) {
    let _buoc = do_lag::buoc("release_all");
    vm_reset();
    unpark_waiting(&[], true);
    restore_early(&[], true);
    let items: Vec<Embedded> = st.embedded.drain(..).collect();
    for e in &items {
        release_one(e);
    }
    LAST_FOCUS.set(0);
    layout(st);
}

thread_local! {
    /// Lần đầu thấy mỗi cửa sổ Roblox chưa được nhúng.
    static FIRST_SEEN: RefCell<Vec<(isize, Instant)>> = const { RefCell::new(Vec::new()) };
}
/// Số giây chờ trước khi nhúng cửa sổ mới (cho_nhung trong roblox-hub.ini, mặc định 0).
fn embed_delay() -> Duration {
    let _buoc = do_lag::buoc("embed_delay");
    static DELAY: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();
    *DELAY.get_or_init(|| {
        let secs = ini_get("cho_nhung").and_then(|v| v.parse::<u64>().ok());
        Duration::from_secs(secs.unwrap_or(0))
    })
}

fn window_brief(raw: isize) -> String {
    let _buoc = do_lag::buoc("window_brief");
    let h = hwnd_of(raw);
    let mut pid = 0u32;
    let mut title = [0u16; 128];
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        let n = windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(h, &mut title);
        format!(
            "pid={pid} tiêu đề=\"{}\"",
            String::from_utf16_lossy(&title[..n.max(0) as usize])
        )
    }
}

fn tick(st: &mut HubState) {
    let _buoc = do_lag::buoc("tick");
    suppress_discord_overlays();
    forget_order_if_idle();
    let before = st.embedded.len();
    let mut gone_slot: Option<usize> = None;
    st.embedded.retain(|e| unsafe {
        let alive = IsWindow(hwnd_of(e.hwnd)).as_bool();
        if !alive {
            gone_slot = Some(e.slot);
        }
        if !alive && e.thumb != 0 {
            let _ = DwmUnregisterThumbnail(e.thumb);
        }
        alive
    });
    let mut changed = st.embedded.len() != before;
    if changed {
        log_event(&format!(
            "Cửa sổ ở Slot {:02} đã biến mất. Cửa sổ Roblox còn thấy: {}",
            gone_slot.map(|n| n + 1).unwrap_or(0),
            describe_roblox_windows(st.own_pid)
        ));
        st.status = match gone_slot {
            Some(n) => format!(
                "Cửa sổ Roblox ở Slot {:02} đã tự đóng (hub không đóng nó)",
                n + 1
            ),
            None => "Một cửa sổ Roblox đã đóng".into(),
        };
    }

    if st.auto_embed && !pin::starting() {
        let found: Vec<isize> = find_roblox_windows(st.own_pid)
            .into_iter()
            .filter(|h| !st.embedded.iter().any(|e| e.hwnd == *h))
            .filter(|h| !DETACHED.with(|d| d.borrow().contains(h)))
            .collect();
        let prev = std::mem::take(&mut st.seen);
        let found_ids = found.clone();
        // Mỗi nhịp nhúng một cửa sổ, để mở nhiều Roblox cùng lúc không dồn hết vào một lần.
        let mut embedded_now = false;
        for h in found {
            // Cửa sổ phải tồn tại đủ embed_delay() (và thấy ở 2 lượt liên tiếp) mới nhúng,
            // để Roblox kịp khởi động xong, tránh đụng vào cửa sổ chỉ sống vài giây.
            let age = FIRST_SEEN.with(|f| {
                let mut f = f.borrow_mut();
                if let Some((_, t)) = f.iter().find(|(k, _)| *k == h) {
                    t.elapsed()
                } else {
                    f.push((h, Instant::now()));
                    log_event(&format!(
                        "Thấy cửa sổ Roblox mới hwnd={h:#x} {}",
                        window_brief(h)
                    ));
                    Duration::ZERO
                }
            });
            if !embedded_now
                && prev.contains(&h)
                && age >= embed_delay()
                && responds(hwnd_of(h))
                && embed(st, h)
            {
                embedded_now = true;
                changed = true;
                remember_order(st);
                continue;
            }
            st.seen.push(h);
        }
        FIRST_SEEN.with(|f| f.borrow_mut().retain(|(k, _)| found_ids.contains(k)));
    } else {
        st.seen.clear();
    }

    let inside: Vec<isize> = st.embedded.iter().map(|e| e.hwnd).collect();
    unpark_waiting(&inside, false);
    restore_early(&inside, false);
    HIDE_NEW.store(
        st.auto_embed && !pin::starting() && st.embedded.len() < MAX_SLOTS,
        std::sync::atomic::Ordering::Relaxed,
    );

    if changed {
        layout(st);
    } else {
        reposition_docked(st);
    }
}

/// Hỏi vòng 30ms: nếu đang giữ chuột và con trỏ nằm trên một cửa sổ Roblox đã nhúng
/// (kể cả control con bên trong nó) thì chuyển focus bàn phím sang cửa sổ đó.
fn poll_focus() {
    if ZOOM.get() != 0 || mouse_reserved() {
        return;
    }
    unsafe {
        let down = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
            .iter()
            .any(|k| (GetAsyncKeyState(k.0 as i32) as u16) & 0x8000 != 0);
        if !down {
            return;
        }
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return;
        }
        let under = WindowFromPoint(pt);
        if under.is_invalid() {
            return;
        }
        let Some(target) = with_state_ref(|st| {
            if GetAncestor(under, GA_ROOT) != st.main {
                return None;
            }
            st.embedded
                .iter()
                .find(|e| {
                    let h = hwnd_of(e.hwnd);
                    h == under || IsChild(h, under).as_bool()
                })
                .map(|e| e.hwnd)
        })
        .flatten() else {
            return;
        };
        if target != LAST_FOCUS.get() {
            focus_child(hwnd_of(target));
        }
    }
}

// ───────────────────────────── Hover = nhận phím ─────────────────────────────
fn hover_on() -> bool {
    HOVER_ON.get()
}

/// Ép một cửa sổ (kể cả của process khác) lên foreground, không cần click.
fn force_foreground(h: HWND) {
    unsafe {
        if !IsWindow(h).as_bool() {
            return;
        }
        let fg = GetForegroundWindow();
        if fg == h {
            return;
        }
        let cur = GetCurrentThreadId();
        let fg_tid = if fg.is_invalid() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        // Nối luồng nhập vào một Roblox đang bận là hub đứng theo nó.
        // Luồng đang được chuột ảo nối thì để yên: gỡ ra là con trỏ thật hiện lại.
        let attached = fg_tid != 0
            && fg_tid != cur
            && fg_tid != VM_ATT_TID.get()
            && responds(fg)
            && AttachThreadInput(cur, fg_tid, true).as_bool();
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if attached {
            let _ = AttachThreadInput(cur, fg_tid, false);
        }
    }
}

enum Hover {
    Outside,
    Hub,
    Slot(isize),
}

thread_local! {
    /// Lúc bắt đầu thấy không có cửa sổ foreground nào.
    static FG_LOST: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Windows đang chuyển cửa sổ (chưa có foreground): chỉ đợi một lúc ngắn. Mất focus lâu hơn thì
/// chạy tiếp để đưa focus lại cho Roblox, vì bấm vào ô không kích hoạt hub nên focus không tự về.
fn foreground_switching() -> bool {
    if !unsafe { GetForegroundWindow() }.is_invalid() {
        FG_LOST.set(None);
        return false;
    }
    let since = FG_LOST.get().unwrap_or_else(Instant::now);
    FG_LOST.set(Some(since));
    since.elapsed() < Duration::from_millis(300)
}

/// Mỗi 30ms: con trỏ vào ô nào thì ô đó (cửa sổ Roblox thật) nhận phím; ra khỏi ô thì hub nhận.
/// Con trỏ ra ngoài hub (sang app khác) thì không đụng vào focus.
fn poll_hover() {
    // Đang Alt+Tab, đang ở app khác, hoặc con trỏ đang lướt qua khe giữa hai ô: không đụng focus.
    if ZOOM.get() != 0
        || mouse_reserved()
        || foreground_switching()
        || accounts::login_open()
        || notes::is_open()
        || settings::is_open()
        || prompt::is_open()
        || msgbox::is_open()
        || dropdown::is_open()
        || vm_suspended()
        || foreground_is_foreign()
        || hub_hidden(hwnd_of(VM_MAIN.get()))
    {
        return;
    }
    unsafe {
        // Chuột ảo đang dùng thì biết chắc ô nào. Dò bằng WindowFromPoint ở đây hay nhảy qua lại,
        // làm Roblox bị kích hoạt liên tục và con trỏ cứ quay về mũi tên.
        if VM_ACTIVE.get() {
            let win = VM_WIN.get();
            if win != 0 && win != LAST_HOVER.get() {
                LAST_HOVER.set(win);
                let _ = with_state_ref(|st| release_pressed(st, win));
                force_foreground(hwnd_of(win));
                LAST_FOCUS.set(win);
                notify_activation(hwnd_of(win), true);
                // force_foreground có thể đã gỡ liên kết luồng của chuột ảo: nối lại.
                vm_detach_show();
                vm_attach_hide(win);
            }
            return;
        }
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return;
        }
        let under = WindowFromPoint(pt);
        let root = if under.is_invalid() {
            HWND::default()
        } else {
            GetAncestor(under, GA_ROOT)
        };
        let (main, decision) = with_state_ref(|st| {
            if IsIconic(st.main).as_bool() {
                return (st.main, Hover::Outside);
            }
            let over_hub = root == st.main || st.embedded.iter().any(|e| hwnd_of(e.hwnd) == root);
            if !over_hub {
                return (st.main, Hover::Outside);
            }
            for e in st.embedded.iter().filter(|e| !panes::covered(e.hwnd)) {
                let mut r = RECT::default();
                if GetWindowRect(st.slots[e.slot], &mut r).is_ok()
                    && pt.x >= r.left
                    && pt.x < r.right
                    && pt.y >= r.top
                    && pt.y < r.bottom
                {
                    return (st.main, Hover::Slot(e.hwnd));
                }
            }
            (st.main, Hover::Hub)
        })
        .unwrap_or((HWND::default(), Hover::Outside));

        let key = match decision {
            Hover::Slot(h) => h,
            Hover::Hub => main.0 as isize,
            Hover::Outside => 0,
        };
        if key == LAST_HOVER.get() {
            return;
        }
        LAST_HOVER.set(key);
        if key == 0 {
            return;
        }
        let _ = with_state_ref(|st| release_pressed(st, key));
        let target = hwnd_of(key);
        force_foreground(target);
        if key != main.0 as isize {
            LAST_FOCUS.set(key);
            notify_activation(target, true);
        }
    }
}

// ───────────────────────────── Hook chuột / phím (thu nhỏ + đồng bộ) ─────────────────────────────
fn point_in(r: &RECT, pt: POINT) -> bool {
    pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom
}

fn pack(x: i32, y: i32) -> LPARAM {
    let x = x.clamp(-32768, 32767) as i16 as u16 as u32;
    let y = y.clamp(-32768, 32767) as i16 as u16 as u32;
    LPARAM(((y << 16) | x) as isize)
}

// ───────────────────────────── Phóng to ô khi cần (chế độ Render) ─────────────────────────────
thread_local! {
    /// Cửa sổ Roblox thu nhỏ đang được phóng lên kích thước thật (0 = không có).
    static ZOOM: Cell<isize> = const { Cell::new(0) };
    static ZOOM_OUT: Cell<Option<Instant>> = const { Cell::new(None) };
    static ZOOM_AT: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn zoom_out_hwnd(st: &HubState, raw: isize) {
    if let Some(e) = st.embedded.iter().find(|e| e.hwnd == raw) {
        unsafe {
            let _ = SetWindowPos(
                hwnd_of(raw),
                HWND::default(),
                e.park_x,
                0,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
    ZOOM.set(0);
    ZOOM_OUT.set(None);
    LAST_HOVER.set(0);
}

/// Bấm vào ô thu nhỏ -> đưa cửa sổ Roblox thật ra, đúng kích thước thật, ngay chỗ con trỏ.
/// Đây là cửa sổ bình thường nên chuột, cuộn, kéo, xoay camera đều là input thật.
fn zoom_slot(st: &mut HubState, idx: usize) {
    let Some((raw, size)) = st
        .embedded
        .iter()
        .find(|e| e.slot == idx && e.scaled.is_some())
        .map(|e| (e.hwnd, real_size(e)))
    else {
        return;
    };
    let cur = ZOOM.get();
    if cur == raw {
        return;
    }
    if cur != 0 {
        zoom_out_hwnd(st, cur);
    }
    unsafe {
        let (rw, rh) = size;
        let mut r = RECT::default();
        let _ = GetWindowRect(st.main, &mut r);
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let x = (pt.x - rw / 2).min(r.right - rw).max(r.left);
        let y = (pt.y - rh / 2).min(r.bottom - rh).max(r.top);
        let h = hwnd_of(raw);
        let _ = SetWindowPos(h, HWND_TOP, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        ZOOM.set(raw);
        ZOOM_OUT.set(None);
        ZOOM_AT.set(Some(Instant::now()));
        force_foreground(h);
    }
    LAST_FOCUS.set(raw);
    st.status = format!(
        "Phóng to Slot {:02} · rời chuột ra ngoài khung để thu lại",
        idx + 1
    );
}

/// Chuột rời khỏi cửa sổ đang phóng (và không giữ nút nào) quá ~0,5s thì thu về ô.
fn poll_zoom() {
    let z = ZOOM.get();
    if z == 0 {
        return;
    }
    unsafe {
        let h = hwnd_of(z);
        if !IsWindow(h).as_bool() {
            ZOOM.set(0);
            return;
        }
        if let Some(t) = ZOOM_AT.get() {
            if t.elapsed() < Duration::from_millis(800) {
                return;
            }
        }
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return;
        }
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let down = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
            .iter()
            .any(|k| (GetAsyncKeyState(k.0 as i32) as u16) & 0x8000 != 0);
        if point_in(&r, pt) || down {
            ZOOM_OUT.set(None);
            return;
        }
        let now = Instant::now();
        let since = match ZOOM_OUT.get() {
            Some(t) => t,
            None => {
                ZOOM_OUT.set(Some(now));
                now
            }
        };
        if now.duration_since(since) > Duration::from_millis(500) {
            let _ = with_state_ref(|st| zoom_out_hwnd(st, z));
        }
    }
}

// ───────────────────────────── Chuột ảo (Render) ─────────────────────────────
// Chuột thật không bị dời. Cửa sổ Roblox thật (1920×1080, gần như trong suốt) nằm ngay dưới hub và
// được dời theo sao cho điểm cần bấm nằm đúng dưới chuột; hub cho chuột xuyên qua và vẽ con trỏ giả.
const KEY_COLOR: COLORREF = rgb(255, 0, 255);

thread_local! {
    static VM_MODE: Cell<u8> = const { Cell::new(0) };
    static VM_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static VM_WIN: Cell<isize> = const { Cell::new(0) };
    /// Đã gửi WM_VM_STAGE, chưa xử lý (gộp các sự kiện di chuột).
    static VM_POSTED: Cell<bool> = const { Cell::new(false) };
    static VM_FAKE: Cell<isize> = const { Cell::new(0) };
    static VM_MAIN: Cell<isize> = const { Cell::new(0) };
    /// DC chứa hình con trỏ của người dùng (đã dựng sẵn, có alpha). 0 = không dựng được.
    static VM_DC: Cell<isize> = const { Cell::new(0) };
    static VM_HOT: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static VM_CSIZE: Cell<i32> = const { Cell::new(32) };
    static VM_AWAY: Cell<bool> = const { Cell::new(false) };
    static VM_ATT_TID: Cell<u32> = const { Cell::new(0) };
    static VM_ATT_N: Cell<i32> = const { Cell::new(0) };
}

thread_local! {
    /// Game đang khoá chuột (Shift lock); giá trị là lúc gần nhất còn thấy chuột ở giữa.
    static VM_PINNED: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Các cửa sổ đang Shift lock lúc chuột rời ô: vào lại thì hiện khoá ngay.
    static VM_REMEMBER: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    /// Vừa bấm Alt+Tab hoặc phím Windows: hub nhường chuột và focus.
    static VM_SUSPEND: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Game không kéo chuột về giữa lâu hơn mức này là đã tự thả (mở menu...).
const UNPIN_MS: u64 = 250;
/// Sau khi bấm Shift, các mốc hub xê con trỏ để kiểm lại game có khoá chuột không.
const PROBE_MS: [u64; 2] = [80, 220];
/// Sau khi nhả Alt hoặc phím Windows, chờ Windows đổi cửa sổ xong.
const SUSPEND_MS: u64 = 600;

fn vm_suspended() -> bool {
    let Some(t) = VM_SUSPEND.get() else {
        return false;
    };
    let held = [VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        .any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
    if held {
        VM_SUSPEND.set(Some(Instant::now()));
        return true;
    }
    if t.elapsed() < Duration::from_millis(SUSPEND_MS) {
        return true;
    }
    VM_SUSPEND.set(None);
    false
}

#[derive(Clone, Copy)]
struct Probe {
    since: Instant,
    tries: usize,
    /// Đang xê thử: vị trí chuột trước khi xê.
    back: Option<POINT>,
    /// Trong lúc xê thử có thấy game kéo chuột về tâm.
    seen: bool,
}

thread_local! {
    static VM_PROBE: Cell<Option<Probe>> = const { Cell::new(None) };
}

/// Vùng hiển thị và kích thước thật của một cửa sổ đang thu nhỏ.
fn vm_view(win: isize) -> Option<(RECT, (i32, i32))> {
    with_state_ref(|st| {
        st.embedded
            .iter()
            .find(|e| e.hwnd == win && e.scaled.is_some())
            .and_then(|e| display_rect(st, e).map(|r| (r, real_size(e))))
    })
    .flatten()
}

fn middle(r: &RECT) -> POINT {
    POINT {
        x: (r.left + r.right) / 2,
        y: (r.top + r.bottom) / 2,
    }
}

/// Tâm game trùng tâm ô: game kéo chuột về đâu thì chuột vẫn nằm trong ô.
fn vm_center_game(win: isize, r: &RECT, (rw, rh): (i32, i32)) {
    let c = middle(r);
    unsafe {
        let _ = SetWindowPos(
            hwnd_of(win),
            HWND::default(),
            c.x - rw / 2,
            c.y - rh / 2,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Con trỏ giả nằm đúng chỗ chuột thật, mang hình game đang đặt.
fn vm_cursor_at(p: POINT) {
    vm_pick_cursor();
    vm_fake_show(p.x, p.y);
}

/// Bấm Shift: đổi hình ngay. Chỉ lúc bật mới kiểm lại, vì có game dùng Shift để chạy.
fn vm_shift() {
    if !VM_ACTIVE.get() {
        // Hover tắt: chuột ở ngoài nhưng game vẫn giữ phím, chỉ cần nhớ lại.
        let fg = unsafe { GetForegroundWindow() }.0 as isize;
        if vm_view(fg).is_some() {
            VM_REMEMBER.with_borrow_mut(|v| match v.iter().position(|w| *w == fg) {
                Some(i) => {
                    v.remove(i);
                }
                None => v.push(fg),
            });
        }
        return;
    }
    let win = VM_WIN.get();
    let Some((r, size)) = vm_view(win) else {
        return;
    };
    if VM_PINNED.take().is_some() {
        VM_PROBE.set(None);
        vm_arrow_shape();
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_ok() {
            vm_cursor_at(p);
        }
    } else {
        vm_center_game(win, &r, size);
        VM_PINNED.set(Some(Instant::now()));
        vm_show_lock();
        VM_PROBE.set(Some(Probe {
            since: Instant::now(),
            tries: 0,
            back: None,
            seen: false,
        }));
    }
}

/// Trả về true khi đang xê thử hoặc game đang khoá chuột: lúc đó không dời game, không rời ô.
fn vm_locked(p: POINT) -> bool {
    let win = VM_WIN.get();
    let Some((r, size)) = vm_view(win) else {
        return false;
    };
    let c = middle(&r);
    let near = |d: i32| (p.x - c.x).abs() <= d && (p.y - c.y).abs() <= d;
    if let Some(mut probe) = VM_PROBE.get() {
        if let Some(back) = probe.back {
            probe.seen |= near(3);
            if probe.since.elapsed() < Duration::from_millis(60) {
                VM_PROBE.set(Some(probe));
                return true;
            }
            let tries = probe.tries + 1;
            VM_PROBE.set((tries < PROBE_MS.len()).then_some(Probe {
                since: Instant::now(),
                tries,
                back: None,
                seen: false,
            }));
            if probe.seen {
                VM_PINNED.set(Some(Instant::now()));
                vm_show_lock();
                return true;
            }
            VM_PINNED.set(None);
            vm_arrow_shape();
            unsafe {
                let _ = SetCursorPos(back.x, back.y);
            }
            return false;
        }
        if probe.since.elapsed() >= Duration::from_millis(PROBE_MS[probe.tries])
            && !any_button_down()
        {
            // Xê chuột khỏi tâm: đang khoá thì game kéo về ngay.
            vm_center_game(win, &r, size);
            VM_PROBE.set(Some(Probe {
                since: Instant::now(),
                back: Some(p),
                ..probe
            }));
            unsafe {
                let _ = SetCursorPos(c.x + 10, c.y);
            }
            return true;
        }
    }
    let Some(t) = VM_PINNED.get() else {
        return false;
    };
    if near(80) {
        VM_PINNED.set(Some(Instant::now()));
    } else if t.elapsed() > Duration::from_millis(UNPIN_MS) {
        VM_PINNED.set(None);
        vm_arrow_shape();
        return false;
    }
    vm_show_lock();
    true
}

/// Dưới điểm này là hub (hoặc cửa sổ của nó), không phải menu, hộp thoại hay app khác đè lên.
fn hub_under(st: &HubState, pt: POINT) -> bool {
    unsafe {
        let under = WindowFromPoint(pt);
        if under.is_invalid() {
            return false;
        }
        let root = GetAncestor(under, GA_ROOT);
        root == st.main
            || root.0 as isize == VM_FAKE.get()
            || st.embedded.iter().any(|e| hwnd_of(e.hwnd) == root)
    }
}

/// Ô (đang thu nhỏ) chứa điểm này.
fn scaled_at(pt: POINT) -> Option<isize> {
    with_state_ref(|st| {
        st.embedded
            .iter()
            .find(|e| e.scaled.is_some() && display_rect(st, e).is_some_and(|r| point_in(&r, pt)))
            .map(|e| e.hwnd)
    })
    .flatten()
}

fn stage_origin() -> (i32, i32) {
    unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
        )
    }
}

/// Đỗ cửa sổ Roblox ra ngoài màn hình và bỏ "luôn trên cùng".
fn vm_park(raw: isize) {
    let _buoc = do_lag::buoc("vm_park");
    let park =
        with_state_ref(|st| st.embedded.iter().find(|e| e.hwnd == raw).map(|e| e.park_x)).flatten();
    let Some(park_x) = park else {
        return;
    };
    unsafe {
        let h = hwnd_of(raw);
        let main = hwnd_of(VM_MAIN.get());
        let _ = SetWindowLongPtrW(h, GWLP_HWNDPARENT, main.0 as isize);
        let _ = SetWindowPos(
            h,
            HWND_NOTOPMOST,
            park_x,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// Điểm trên màn hình mà góc trên trái game phải nằm, để điểm cần bấm ở đúng dưới chuột `p`.
fn game_origin(p: POINT, r: &RECT, (rw, rh): (i32, i32)) -> (i32, i32) {
    let x = p.x.clamp(r.left, (r.right - 1).max(r.left));
    let y = p.y.clamp(r.top, (r.bottom - 1).max(r.top));
    let gx = (x - r.left) * rw / (r.right - r.left).max(1);
    let gy = (y - r.top) * rh / (r.bottom - r.top).max(1);
    (x - gx, y - gy)
}

fn vm_fake_show(x: i32, y: i32) {
    let f = VM_FAKE.get();
    if f == 0 {
        return;
    }
    unsafe {
        let dc = VM_DC.get();
        if dc != 0 {
            let (hx, hy) = VM_HOT.get();
            let sz = VM_CSIZE.get();
            let dst = POINT {
                x: x - hx,
                y: y - hy,
            };
            let size = SIZE { cx: sz, cy: sz };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                hwnd_of(f),
                HDC::default(),
                Some(&dst),
                Some(&size),
                HDC(dc as *mut c_void),
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            let _ = SetWindowPos(
                hwnd_of(f),
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        } else {
            let _ = SetWindowPos(
                hwnd_of(f),
                HWND_TOPMOST,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

fn make_dib(screen: HDC, size: i32) -> Option<(HDC, *mut u32)> {
    unsafe {
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            return None;
        }
        let dc = CreateCompatibleDC(screen);
        if dc.is_invalid() {
            return None;
        }
        SelectObject(dc, bmp);
        Some((dc, bits as *mut u32))
    }
}

/// Mã các con trỏ hệ thống của Windows (mũi tên, chữ I, bàn tay, kéo giãn...).
const SYSTEM_CURSORS: [u32; 13] = [
    32512, 32513, 32514, 32515, 32516, 32642, 32643, 32644, 32645, 32646, 32648, 32649, 32650,
];

#[derive(Clone, Copy)]
struct CursorImg {
    dc: isize,
    hot: (i32, i32),
    size: i32,
}

thread_local! {
    /// Hình đã dựng theo từng handle con trỏ. None = con trỏ trong suốt / không dựng được.
    static CURSORS: RefCell<std::collections::HashMap<isize, Option<CursorImg>>> =
        RefCell::new(std::collections::HashMap::new());
    /// Handle của hình đang vẽ.
    static VM_SHAPE: Cell<isize> = const { Cell::new(0) };
}

/// Bề rộng thật của một con trỏ.
fn cursor_width(cur: HCURSOR) -> i32 {
    use windows::Win32::Graphics::Gdi::{BITMAP, GetObjectW};
    unsafe {
        let mut ii = ICONINFO::default();
        if GetIconInfo(HICON(cur.0), &mut ii).is_err() {
            return 0;
        }
        let bmp = if ii.hbmColor.is_invalid() {
            ii.hbmMask
        } else {
            ii.hbmColor
        };
        let mut b = BITMAP::default();
        let n = GetObjectW(
            bmp,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut b as *mut _ as *mut c_void),
        );
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(ii.hbmMask);
        }
        if !ii.hbmColor.is_invalid() {
            let _ = DeleteObject(ii.hbmColor);
        }
        if n > 0 { b.bmWidth.min(256) } else { 0 }
    }
}

/// Đọc đúng file con trỏ người dùng đã chọn (HKCU\Control Panel\Cursors) và dựng hình từ file đó.
fn user_cursor_image(id: u32) -> Option<CursorImg> {
    use windows::Win32::System::Registry::RRF_RT_REG_SZ;
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyCursor, IMAGE_CURSOR, LR_LOADFROMFILE, LoadImageW,
    };
    let name = match id {
        32512 => "Arrow",
        32513 => "IBeam",
        32514 => "Wait",
        32515 => "Crosshair",
        32516 => "UpArrow",
        32642 => "SizeNWSE",
        32643 => "SizeNESW",
        32644 => "SizeWE",
        32645 => "SizeNS",
        32646 => "SizeAll",
        32648 => "No",
        32649 => "Hand",
        32650 => "AppStarting",
        _ => return None,
    };
    let key = wide_z("Control Panel\\Cursors");
    let value = wide_z(name);
    let mut path = [0u16; 520];
    let mut bytes = std::mem::size_of_val(&path) as u32;
    unsafe {
        // REG_EXPAND_SZ (%SystemRoot%...) được Windows tự mở rộng.
        if RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(path.as_mut_ptr() as *mut c_void),
            Some(&mut bytes),
        )
        .is_err()
            || path[0] == 0
        {
            return None;
        }
        let base_name = wide_z("CursorBaseSize");
        let mut base = 32u32;
        let mut n = 4u32;
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(base_name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut base as *mut u32 as *mut c_void),
            Some(&mut n),
        );
        let size = (base.clamp(16, 256) * GetDpiForSystem().max(96) / 96) as i32;
        let h = LoadImageW(
            None,
            PCWSTR(path.as_ptr()),
            IMAGE_CURSOR,
            size,
            size,
            LR_LOADFROMFILE,
        )
        .ok()?;
        let cur = HCURSOR(h.0);
        let img = build_cursor_image(cur);
        let _ = DestroyCursor(cur);
        img
    }
}

/// Dựng hình một con trỏ (qua 2 lượt vẽ nền đen / nền trắng để tách alpha).
fn build_cursor_image(cur: HCURSOR) -> Option<CursorImg> {
    unsafe {
        let hicon = HICON(cur.0);
        let mut ii = ICONINFO::default();
        GetIconInfo(hicon, &mut ii).ok()?;
        let hot = (ii.xHotspot as i32, ii.yHotspot as i32);
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(ii.hbmMask);
        }
        if !ii.hbmColor.is_invalid() {
            let _ = DeleteObject(ii.hbmColor);
        }
        // Con trỏ custom có thể to hơn cỡ mặc định: lấy cỡ thật để không bị cắt hình.
        let size = cursor_width(cur).max(GetSystemMetrics(SM_CXCURSOR)).max(32);
        let screen = GetDC(HWND::default());
        let black = make_dib(screen, size);
        let white = make_dib(screen, size);
        let fin = make_dib(screen, size);
        ReleaseDC(HWND::default(), screen);
        let (Some((bdc, bpx)), Some((wdc, wpx)), Some((fdc, fpx))) = (black, white, fin) else {
            return None;
        };
        let n = (size * size) as usize;
        for i in 0..n {
            *wpx.add(i) = 0x00FF_FFFF;
        }
        let _ = DrawIconEx(bdc, 0, 0, hicon, 0, 0, 0, HBRUSH::default(), DI_NORMAL);
        let _ = DrawIconEx(wdc, 0, 0, hicon, 0, 0, 0, HBRUSH::default(), DI_NORMAL);
        let mut visible = false;
        for i in 0..n {
            let b = *bpx.add(i);
            let w = *wpx.add(i);
            let bg = ((b >> 8) & 0xFF) as i32;
            let wg = ((w >> 8) & 0xFF) as i32;
            let a = (255 - (wg - bg)).clamp(0, 255) as u32;
            // Điểm "đảo màu" (chữ I kiểu cũ): vẽ đen để còn thấy trên nền sáng.
            let rgb = if a == 0 || wg < bg {
                0
            } else {
                b & 0x00FF_FFFF
            };
            visible |= a != 0;
            *fpx.add(i) = (a << 24) | rgb;
        }
        // Chỉ giữ lại DC kết quả, bỏ 2 DC tạm.
        let _ = DeleteDC(bdc);
        let _ = DeleteDC(wdc);
        visible.then_some(CursorImg {
            dc: fdc.0 as isize,
            hot,
            size,
        })
    }
}

fn use_cursor(handle: isize, img: CursorImg) {
    VM_SHAPE.set(handle);
    VM_DC.set(img.dc);
    VM_HOT.set(img.hot);
    VM_CSIZE.set(img.size);
}

/// Dựng sẵn mọi con trỏ hệ thống TRƯỚC khi chúng bị thay bằng hình trong suốt.
fn vm_build_cursor() -> bool {
    for id in SYSTEM_CURSORS {
        let Ok(cur) = (unsafe { LoadCursorW(None, PCWSTR(id as usize as *const u16)) }) else {
            continue;
        };
        // Ưu tiên file con trỏ của người dùng, không có thì lấy con trỏ Windows đang nạp.
        let from_file = user_cursor_image(id);
        log_event(&format!(
            "Con trỏ {id}: {}",
            if from_file.is_some() {
                "lấy từ file của người dùng"
            } else {
                "lấy từ Windows"
            }
        ));
        let img = from_file.or_else(|| build_cursor_image(cur));
        CURSORS.with(|c| c.borrow_mut().insert(cur.0 as isize, img));
        if id == 32512 {
            if let Some(img) = img {
                use_cursor(cur.0 as isize, img);
            }
        }
    }
    VM_DC.get() != 0
}

/// Đánh dấu con trỏ giả đang mang hình khóa chuột.
const LOCK_SHAPE: isize = -1;

thread_local! {
    static LOCK_IMG: Cell<Option<CursorImg>> = const { Cell::new(None) };
}

/// Hình Shift lock trong bản Roblox đang cài. Không đọc được thì vẽ vòng tròn có chấm giữa.
fn lock_image() -> Option<CursorImg> {
    if let Some(img) = LOCK_IMG.get() {
        return Some(img);
    }
    let img = roblox_lock_texture().or_else(|| {
        dib_image(32, |x, y| {
            let d = (((x - 16) * (x - 16) + (y - 16) * (y - 16)) as f64).sqrt();
            if d <= 2.5 || (9.0..=11.0).contains(&d) {
                0xFFFF_FFFF
            } else if d <= 3.5 || (8.0..=12.0).contains(&d) {
                0xFF00_0000
            } else {
                0
            }
        })
    });
    LOCK_IMG.set(img);
    img
}

/// Dựng ảnh con trỏ vuông từ hàm trả màu ARGB của từng điểm.
fn dib_image(size: i32, argb: impl Fn(i32, i32) -> u32) -> Option<CursorImg> {
    let screen = unsafe { GetDC(HWND::default()) };
    let dib = make_dib(screen, size);
    unsafe {
        ReleaseDC(HWND::default(), screen);
    }
    let (dc, bits) = dib?;
    for y in 0..size {
        for x in 0..size {
            let c = argb(x, y);
            let a = c >> 24;
            // UpdateLayeredWindow cần màu đã nhân sẵn với alpha.
            let mul = |shift: u32| ((c >> shift & 0xFF) * a / 255) << shift;
            unsafe {
                *bits.add((y * size + x) as usize) = (a << 24) | mul(16) | mul(8) | mul(0);
            }
        }
    }
    Some(CursorImg {
        dc: dc.0 as isize,
        hot: (size / 2, size / 2),
        size,
    })
}

fn roblox_lock_texture() -> Option<CursorImg> {
    use windows::Win32::Graphics::GdiPlus as gp;
    let file = roblox_exe()?
        .parent()?
        .join("content\\textures\\MouseLockedCursor.png");
    let path = wide_z(&file.to_string_lossy());
    unsafe {
        let mut bmp: *mut gp::GpBitmap = std::ptr::null_mut();
        if gp::GdipCreateBitmapFromFile(PCWSTR(path.as_ptr()), &mut bmp).0 != 0 || bmp.is_null() {
            return None;
        }
        let (mut w, mut h) = (0u32, 0u32);
        gp::GdipGetImageWidth(bmp.cast(), &mut w);
        gp::GdipGetImageHeight(bmp.cast(), &mut h);
        let size = w.max(h) as i32;
        let img = if (1..=256).contains(&size) {
            dib_image(size, |x, y| {
                let mut c = 0u32;
                if (x as u32) < w && (y as u32) < h {
                    gp::GdipBitmapGetPixel(bmp, x, y, &mut c);
                }
                c
            })
        } else {
            None
        };
        gp::GdipDisposeImage(bmp.cast());
        img
    }
}

/// Đang Shift lock: hiện hình khóa chuột đúng giữa ô, như trong cửa sổ Roblox thật.
fn vm_show_lock() {
    let win = VM_WIN.get();
    let rect = with_state_ref(|st| {
        st.embedded
            .iter()
            .find(|e| e.hwnd == win)
            .and_then(|e| display_rect(st, e))
    })
    .flatten();
    // VM_DC = 0 nghĩa là đang dùng mũi tên vẽ tay, không đổi hình được.
    match (rect, lock_image()) {
        (Some(r), Some(img)) if VM_DC.get() != 0 => {
            use_cursor(LOCK_SHAPE, img);
            vm_fake_show((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        }
        _ => vm_fake_hide(),
    }
}

/// Đổi từ hình khóa chuột về mũi tên.
fn vm_arrow_shape() {
    if VM_SHAPE.get() != LOCK_SHAPE {
        return;
    }
    let Ok(arrow) = (unsafe { LoadCursorW(None, PCWSTR(32512usize as *const u16)) }) else {
        return;
    };
    let handle = arrow.0 as isize;
    // Lúc đang ẩn con trỏ, LoadCursorW trả cùng một handle hệ thống nên tra lại được.
    if let Some(img) = CURSORS.with(|c| c.borrow().get(&handle).copied().flatten()) {
        use_cursor(handle, img);
    }
}

fn guess_cursor(cur: HCURSOR) -> usize {
    let mut ii = ICONINFO::default();
    unsafe {
        if GetIconInfo(HICON(cur.0), &mut ii).is_err() {
            return 32512;
        }
        let _ = DeleteObject(ii.hbmMask);
        let _ = DeleteObject(ii.hbmColor);
    }
    match (ii.xHotspot, ii.yHotspot) {
        (0..=3, 0..=3) => 32512, // mũi tên
        (_, 0..=6) => 32649,     // bàn tay
        _ => 32513,              // chữ I
    }
}

/// Đổi hình con trỏ giả theo con trỏ Roblox đang đặt. Trả về true nếu hình đã đổi.
fn vm_pick_cursor() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{CURSORINFO, GetCursorInfo};
    let mut info = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetCursorInfo(&mut info) }.is_err() || info.hCursor.is_invalid() {
        // Vừa tắt Shift lock thì game còn đang giấu con trỏ: về mũi tên của người dùng.
        let locked = VM_SHAPE.get() == LOCK_SHAPE;
        vm_arrow_shape();
        return locked;
    }
    let handle = info.hCursor.0 as isize;
    // Chỉ dùng hình trong bộ con trỏ của người dùng. Handle lạ là con trỏ riêng của Roblox:
    // đoán loại theo điểm nhọn.
    // Con trỏ "đang chờ" (32514) và "đang khởi chạy" (32650) cũng thay bằng mũi tên:
    // nhiều Roblox chạy nặng làm Windows báo bận liên tục.
    let busy = [32514usize, 32650].iter().any(|&id| {
        unsafe { LoadCursorW(None, PCWSTR(id as *const u16)) }.is_ok_and(|c| c.0 as isize == handle)
    });
    let handle = if !busy && CURSORS.with(|c| c.borrow().contains_key(&handle)) {
        handle
    } else {
        let kind = if busy {
            32512
        } else {
            guess_cursor(info.hCursor)
        };
        match unsafe { LoadCursorW(None, PCWSTR(kind as *const u16)) } {
            Ok(arrow) => arrow.0 as isize,
            Err(_) => return false,
        }
    };
    if handle == VM_SHAPE.get() {
        return false;
    }
    let Some(img) = CURSORS.with(|c| c.borrow().get(&handle).copied().flatten()) else {
        return false;
    };
    use_cursor(handle, img);
    true
}

/// Nối hàng đợi chuột/phím của hub với luồng của cửa sổ Roblox rồi ẩn con trỏ ở đó,
/// để con trỏ thật vô hình kể cả khi Roblox tự đặt hình con trỏ riêng.
fn vm_attach_hide(win: isize) {
    let _buoc = do_lag::buoc("vm_attach_hide");
    if VM_ATT_TID.get() != 0 || win == 0 {
        return;
    }
    unsafe {
        let tid = GetWindowThreadProcessId(hwnd_of(win), None);
        let cur = GetCurrentThreadId();
        if tid == 0 || tid == cur || !responds(hwnd_of(win)) {
            return;
        }
        if AttachThreadInput(cur, tid, true).as_bool() {
            VM_ATT_TID.set(tid);
            let mut n = 0;
            loop {
                let c = ShowCursor(false);
                n += 1;
                if c < 0 || n >= 8 {
                    break;
                }
            }
            VM_ATT_N.set(n);
        }
    }
}

fn vm_detach_show() {
    let _buoc = do_lag::buoc("vm_detach_show");
    let tid = VM_ATT_TID.get();
    if tid == 0 {
        return;
    }
    unsafe {
        for _ in 0..VM_ATT_N.get() {
            ShowCursor(true);
        }
        let _ = AttachThreadInput(GetCurrentThreadId(), tid, false);
    }
    VM_ATT_TID.set(0);
    VM_ATT_N.set(0);
}

/// File đánh dấu của bản cũ: còn file này nghĩa là hub đã ẩn con trỏ mà chưa kịp trả lại.
fn cursor_marker() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("roblox-hub.cursor"))
}

fn vm_restore_cursors() {
    vm_arrow_shape();
    VM_PINNED.set(None);
    vm_detach_show();
}

fn vm_reload_cursors() {
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETCURSORS,
            0,
            None,
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
}

/// Nhận diện cửa sổ overlay của các bản Discord desktop, không đụng cửa sổ chat chính.
fn is_discord_overlay(hwnd: HWND) -> bool {
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    if hwnd.is_invalid() || !unsafe { IsWindow(hwnd) }.as_bool() {
        return false;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 {
        return false;
    }
    let mut path = [0u16; 520];
    let mut len = path.len() as u32;
    let is_discord = unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = windows::Win32::Foundation::CloseHandle(process);
        if ok.is_err() {
            false
        } else {
            let exe = std::path::Path::new(&String::from_utf16_lossy(&path[..len as usize]))
                .file_name()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            matches!(
                exe.as_str(),
                "discord.exe" | "discordptb.exe" | "discordcanary.exe"
            )
        }
    };
    if !is_discord {
        return false;
    }

    let mut title = [0u16; 256];
    let n = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, &mut title) };
    let title = String::from_utf16_lossy(&title[..n.max(0) as usize]).to_ascii_lowercase();
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    title.contains("discord overlay")
        || ((style & WS_POPUP.0 != 0 || ex & (WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0) != 0)
            && style & WS_MAXIMIZEBOX.0 == 0)
}

unsafe extern "system" fn enum_discord_overlay(hwnd: HWND, _: LPARAM) -> BOOL {
    if is_discord_overlay(hwnd) && unsafe { IsWindowVisible(hwnd) }.as_bool() && responds(hwnd) {
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            let _ = SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                (ex | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) as isize,
            );
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindowAsync(hwnd, SW_HIDE);
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN) - 8000;
            let _ = SetWindowPos(
                hwnd,
                HWND_TOP,
                x,
                GetSystemMetrics(SM_YVIRTUALSCREEN) - 8000,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
    BOOL(1)
}

fn suppress_discord_overlays() {
    let _buoc = do_lag::buoc("suppress_discord_overlays");
    unsafe {
        let _ = EnumWindows(Some(enum_discord_overlay), LPARAM(0));
    }
}

/// Cập nhật cấu hình Discord nếu tìm được entry Roblox và overlay đang bật.
fn disable_discord_roblox_overlay_config() {
    fn update_json(path: &std::path::Path) {
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let Ok(mut json) = serde_json::from_slice::<serde_json::Value>(&data) else {
            return;
        };
        fn walk(v: &mut serde_json::Value) -> bool {
            match v {
                serde_json::Value::Object(map) => {
                    let identified = map.iter().any(|(k, val)| {
                        let k = k.to_ascii_lowercase();
                        let text = val.as_str().unwrap_or("").to_ascii_lowercase();
                        (k.contains("exe") || k.contains("name") || k.contains("application"))
                            && (text.contains("robloxplayerbeta.exe") || text == "roblox")
                    });
                    let mut changed = false;
                    if identified && map.get("overlay").and_then(|x| x.as_bool()) == Some(true) {
                        map.insert("overlay".into(), serde_json::Value::Bool(false));
                        changed = true;
                    }
                    for value in map.values_mut() {
                        changed |= walk(value);
                    }
                    changed
                }
                serde_json::Value::Array(a) => a.iter_mut().fold(false, |c, x| walk(x) || c),
                _ => false,
            }
        }
        if walk(&mut json) {
            if let Ok(encoded) = serde_json::to_vec_pretty(&json) {
                let tmp = path.with_extension("json.robloxhub.tmp");
                if std::fs::write(&tmp, encoded).is_ok() {
                    let _ = std::fs::rename(&tmp, path);
                    let _ = std::fs::remove_file(tmp);
                }
            }
        }
    }
    let mut roots = Vec::new();
    if let Some(p) = std::env::var_os("APPDATA") {
        let d = std::path::PathBuf::from(p).join("discord");
        roots.push(d.join("settings.json"));
        roots.push(d);
    }
    if let Some(p) = std::env::var_os("LOCALAPPDATA") {
        let d = std::path::PathBuf::from(p);
        if let Ok(entries) = std::fs::read_dir(&d) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                if name == "discord" || name == "discordptb" || name == "discordcanary" {
                    roots.push(e.path().join("settings.json"));
                    roots.push(e.path());
                }
            }
        }
    }
    let mut files = std::collections::BTreeSet::new();
    for root in roots {
        if root.is_file() {
            files.insert(root);
            continue;
        }
        if !root.is_dir() {
            continue;
        }
        fn collect_games(
            dir: &std::path::Path,
            depth: usize,
            files: &mut std::collections::BTreeSet<std::path::PathBuf>,
        ) {
            if depth == 0 {
                return;
            }
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && path.file_name().is_some_and(|n| n == "games.json") {
                    files.insert(path);
                } else if path.is_dir() {
                    collect_games(&path, depth - 1, files);
                }
            }
        }
        collect_games(&root, 6, &mut files);
    }
    for p in files {
        update_json(&p);
    }
}

/// Đang ở app khác (Alt+Tab, taskbar...) thì hub phải nhường: bỏ topmost, đỗ cửa sổ Roblox lại.
fn foreground_is_foreign() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return false;
        }
        if is_discord_overlay(fg) {
            return false;
        }
        let root = GetAncestor(fg, GA_ROOT);
        let root = if root.is_invalid() { fg } else { root };
        if root.0 as isize == VM_FAKE.get() {
            return false;
        }
        with_state_ref(|st| root != st.main && !st.embedded.iter().any(|e| hwnd_of(e.hwnd) == root))
            .unwrap_or(false)
    }
}

/// Bỏ "luôn trên cùng" sẽ đẩy hub lên đầu các cửa sổ thường, che mất app vừa chuyển sang.
/// Xếp hub xuống ngay dưới app đó. Bỏ qua desktop và cửa sổ topmost (taskbar, bảng Alt+Tab).
fn put_hub_behind_foreground() {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() || GetWindowLongPtrW(fg, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 {
            return;
        }
        let mut name = [0u16; 32];
        let n = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(fg, &mut name) as usize;
        let class = String::from_utf16_lossy(&name[..n]);
        if class == "Progman" || class == "WorkerW" {
            return;
        }
        let _ = SetWindowPos(
            hwnd_of(VM_MAIN.get()),
            fg,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

fn set_hub_topmost(on: bool) {
    let m = VM_MAIN.get();
    if m == 0 {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd_of(m),
            if on { HWND_TOPMOST } else { HWND_NOTOPMOST },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

fn vm_fake_hide() {
    let f = VM_FAKE.get();
    if f != 0 {
        unsafe {
            let _ = ShowWindow(hwnd_of(f), SW_HIDE);
        }
    }
}

/// Hub đang ẩn xuống khay hoặc thu nhỏ: không được đụng tới chuột, phím và cửa sổ Roblox.
fn hub_hidden(main: HWND) -> bool {
    unsafe { !IsWindowVisible(main).as_bool() || IsIconic(main).as_bool() }
}

/// Kiểu 2: cho hub trong suốt với chuột để chuột thật chạm thẳng vào cửa sổ Roblox bên dưới.
fn vm_click_through(on: bool) {
    let m = VM_MAIN.get();
    if m == 0 {
        return;
    }
    unsafe {
        let h = hwnd_of(m);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let both = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
        if on {
            let _ = SetWindowLongPtrW(h, GWL_EXSTYLE, (ex | both) as isize);
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        } else if ex & both != 0 {
            let _ = SetWindowLongPtrW(h, GWL_EXSTYLE, (ex & !both) as isize);
        }
    }
}

fn vm_reset() {
    let staged = VM_WIN.replace(0);
    if VM_PINNED.take().is_some() && staged != 0 {
        VM_REMEMBER.with_borrow_mut(|v| v.push(staged));
    }
    VM_PROBE.set(None);
    VM_ACTIVE.set(false);
    // Cửa sổ đang nằm dưới hub phải ra khỏi màn hình, nếu không nó lộ ra khi hub ẩn.
    if staged != 0 {
        vm_park(staged);
    }
    vm_click_through(false);
    vm_fake_hide();
    vm_restore_cursors();
    // Quên ô đang rê, để poll_hover đưa focus lại cho Roblox. Giữ giá trị cũ thì sau Alt+Tab
    // chuột ảo bật lại mà cửa sổ không được kích hoạt.
    LAST_HOVER.set(0);
}

/// Chuột ra khỏi ô: bật Hover thì game thôi nhận phím.
fn vm_leave() {
    let game = VM_WIN.get();
    let had_keys = unsafe { GetForegroundWindow() }.0 as isize == game;
    vm_reset();
    if hover_on() && had_keys {
        force_foreground(hwnd_of(VM_MAIN.get()));
    }
}

/// Chuột vừa vào một ô: đưa game của ô đó xuống ngay dưới hub, đúng chỗ, rồi cho chuột xuyên qua.
fn vm_enter(p: POINT) {
    let _buoc = do_lag::buoc("vm_enter");
    if any_button_down() {
        return;
    }
    let Some(win) = scaled_at(p) else { return };
    let Some((r, size)) = vm_view(win) else {
        return;
    };
    // Chỉ khi thật sự thấy hub dưới chuột (không bị menu hay app khác đè).
    if with_state_ref(|st| hub_under(st, p)) != Some(true) {
        return;
    }
    let main = hwnd_of(VM_MAIN.get());
    let game = hwnd_of(win);
    VM_WIN.set(win);
    VM_ACTIVE.set(true);
    set_hub_topmost(true);
    let (x, y) = game_origin(p, &r, size);
    unsafe {
        let _ = SetWindowLongPtrW(game, GWLP_HWNDPARENT, 0);
        let _ = SetWindowPos(
            game,
            main,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
    let locked = VM_REMEMBER.with_borrow_mut(|v| {
        let had = v.contains(&win);
        v.retain(|w| *w != win);
        had
    });
    if locked {
        vm_center_game(win, &r, size);
    }
    vm_click_through(true);
    // Chuột không tới được game thì cú bấm sẽ lọt xuống cửa sổ khác: ra ngay.
    if unsafe { GetAncestor(WindowFromPoint(p), GA_ROOT) } != game {
        vm_reset();
        return;
    }
    vm_attach_hide(win);
    vm_cursor_at(p);
    if locked {
        // Roblox vẫn giữ Shift lock khi ra ngoài, như cửa sổ thật.
        VM_PINNED.set(Some(Instant::now()));
        vm_show_lock();
    }
}

/// Chuột vừa di hoặc tới nhịp: vào, đi theo hoặc ra khỏi ô.
fn vm_follow() {
    if BTN.get() != 0 && !any_button_down() {
        BTN.set(0);
        DRAG.set(0);
    }
    let mut p = POINT::default();
    if unsafe { GetCursorPos(&mut p) }.is_err() {
        return;
    }
    if !VM_ACTIVE.get() {
        vm_enter(p);
        return;
    }
    if vm_locked(p) {
        return;
    }
    let win = VM_WIN.get();
    let view = vm_view(win);
    let Some((r, size)) = view.filter(|(r, _)| point_in(r, p) || any_button_down()) else {
        vm_leave();
        vm_enter(p);
        return;
    };
    let game = hwnd_of(win);
    unsafe {
        // Game phải nằm ngay dưới hub.
        let main = hwnd_of(VM_MAIN.get());
        use windows::Win32::UI::WindowsAndMessaging::{GW_HWNDNEXT, GetWindow};
        if GetWindow(main, GW_HWNDNEXT).ok() != Some(game) {
            let _ = SetWindowPos(
                game,
                main,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
        // Đang xoay camera (giữ chuột phải/giữa): giữ nguyên cửa sổ.
        let turning = [VK_RBUTTON, VK_MBUTTON]
            .iter()
            .any(|k| GetAsyncKeyState(k.0 as i32) < 0);
        if !turning {
            let (x, y) = game_origin(p, &r, size);
            let mut current = RECT::default();
            let needs_move =
                GetWindowRect(game, &mut current).is_err() || current.left != x || current.top != y;
            if needs_move {
                let _ = SetWindowPos(
                    game,
                    HWND::default(),
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
        }
    }
    vm_cursor_at(p);
}

/// Hub luôn nằm trên cùng khi dùng chuột ảo, để cửa sổ Roblox thật (đang nằm dưới) không lộ ra.
fn apply_topmost(st: &HubState) {
    let mode_on = st.vmouse > 0 && st.render.is_some();
    VM_MODE.set(if mode_on { st.vmouse } else { 0 });
    let on = mode_on && st.embedded.iter().any(|e| e.thumb != 0);
    vm_reset();
    VM_AWAY.set(false);
    unsafe {
        let _ = SetWindowPos(
            st.main,
            if on { HWND_TOPMOST } else { HWND_NOTOPMOST },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Chỉ cửa sổ đang dùng chuột ảo (hoặc đang phóng) được ở trên màn hình. Cửa sổ nào còn
/// sót lại (đổi cài đặt giữa chừng, Roblox tự dời) thì đỗ ra ngoài.
fn vm_sweep() {
    let keep = [VM_WIN.get(), ZOOM.get()];
    let (ox, _) = stage_origin();
    let stray = with_state_ref(|st| {
        st.embedded
            .iter()
            .filter(|e| e.scaled.is_some() && e.park_x < ox && !keep.contains(&e.hwnd))
            .filter(|e| {
                let mut r = RECT::default();
                unsafe { GetWindowRect(hwnd_of(e.hwnd), &mut r) }.is_ok() && r.right > ox
            })
            .map(|e| e.hwnd)
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    for raw in stray {
        vm_park(raw);
    }
}

/// Mỗi 30ms: ô nào đang ở dưới con trỏ thì cửa sổ Roblox của ô đó lên sân khấu, các ô khác đỗ ngoài màn hình.
fn poll_stage() {
    vm_sweep();
    // Không có cửa sổ foreground (đang chuyển cửa sổ): đợi nhịp sau.
    if VM_MODE.get() == 0 || mouse_reserved() || foreground_switching() {
        return;
    }
    let away = hub_hidden(hwnd_of(VM_MAIN.get()))
        || vm_suspended()
        || foreground_is_foreign()
        || accounts::login_open()
        || notes::is_open()
        || settings::is_open()
        || prompt::is_open()
        || msgbox::is_open()
        || dropdown::is_open();
    if away && !VM_AWAY.get() {
        vm_reset();
        VM_AWAY.set(true);
        let ex = unsafe { GetWindowLongPtrW(hwnd_of(VM_MAIN.get()), GWL_EXSTYLE) } as u32;
        if ex & WS_EX_TOPMOST.0 != 0 {
            set_hub_topmost(false);
            if foreground_is_foreign() {
                put_hub_behind_foreground();
            }
        }
        return;
    }
    if !away {
        VM_AWAY.set(false);
        // Kiểm tra trạng thái thật: hub mà tụt xuống dưới thì cửa sổ Roblox đè lên nó.
        let ex = unsafe { GetWindowLongPtrW(hwnd_of(VM_MAIN.get()), GWL_EXSTYLE) } as u32;
        let has_game = with_state_ref(|st| st.embedded.iter().any(|e| e.thumb != 0)) == Some(true);
        if has_game != (ex & WS_EX_TOPMOST.0 != 0) {
            set_hub_topmost(has_game);
        }
    }
    if !VM_AWAY.get() {
        vm_follow();
    }
}

/// Gọi từ hook chuột: không làm việc nặng trong hook, chỉ báo vòng thông điệp.
fn vm_move() {
    if VM_MODE.get() != 0 && !VM_POSTED.replace(true) {
        let main = hwnd_of(VM_MAIN.get());
        if unsafe { PostMessageW(main, WM_VM_STAGE, WPARAM(0), LPARAM(0)) }.is_err() {
            VM_POSTED.set(false);
        }
    }
}

unsafe extern "system" fn cursor_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                fill(hdc, &rc, KEY_COLOR);
                let pen = CreatePen(PS_SOLID, 1, rgb(0, 0, 0));
                let brush = CreateSolidBrush(rgb(255, 255, 255));
                let op = SelectObject(hdc, pen);
                let ob = SelectObject(hdc, brush);
                let base = [
                    (0, 0),
                    (0, 17),
                    (4, 13),
                    (7, 20),
                    (9, 19),
                    (6, 12),
                    (12, 12),
                ];
                let pts: Vec<POINT> = base
                    .iter()
                    .map(|(x, y)| POINT {
                        x: x * 3 / 2,
                        y: y * 3 / 2,
                    })
                    .collect();
                let _ = Polygon(hdc, &pts);
                SelectObject(hdc, ob);
                SelectObject(hdc, op);
                let _ = DeleteObject(pen);
                let _ = DeleteObject(brush);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

const WM_SYNC_JOB: u32 = WM_APP + 1;
const WM_VM_SUSPEND: u32 = WM_APP + 2;
const WM_VM_STAGE: u32 = WM_APP + 3;
const WM_PIN_CHECK: u32 = WM_APP + 4;
const WM_VM_SHIFT: u32 = WM_APP + 5;
// 6 và 7 đã dùng trong gpui_vo.rs.
const WM_SYNC_CORNERS: u32 = WM_APP + 8;

#[derive(Clone, Copy)]
enum JobKind {
    /// 0 = trái, 1 = phải, 2 = giữa
    Click(u8),
    Wheel(i32),
}

#[derive(Clone, Copy)]
struct Job {
    /// Cửa sổ Roblox nơi người dùng thao tác.
    src: isize,
    kind: JobKind,
    fx: f32,
    fy: f32,
}

thread_local! {
    static JOBS: RefCell<Vec<Job>> = const { RefCell::new(Vec::new()) };
}

/// Đẩy việc sang luồng chính (không làm nặng trong hook chuột).
fn queue_job(job: Job) {
    let main = with_state_ref(|st| st.main.0 as isize).unwrap_or(0);
    if main == 0 {
        return;
    }
    let first = JOBS.with(|j| {
        let mut j = j.borrow_mut();
        if let JobKind::Wheel(d) = job.kind {
            if let Some(last) = j.last_mut() {
                if let JobKind::Wheel(ld) = last.kind {
                    if last.src == job.src {
                        last.kind = JobKind::Wheel(ld + d);
                        return false;
                    }
                }
            }
        }
        j.push(job);
        j.len() == 1
    });
    if first {
        unsafe {
            let _ = PostMessageW(hwnd_of(main), WM_SYNC_JOB, WPARAM(0), LPARAM(0));
        }
    }
}

fn nap(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn send_mouse(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32, data: u32) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

/// Đưa con trỏ THẬT tới điểm màn hình `p` (kèm sự kiện di chuột để app nhận hover).
fn abs_move(p: POINT) {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2);
        let nx = ((p.x - vx) as i64 * 65535 / (vw - 1) as i64) as i32;
        let ny = ((p.y - vy) as i64 * 65535 / (vh - 1) as i64) as i32;
        send_mouse(
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
            nx,
            ny,
            0,
        );
    }
}

fn btn_flags(b: u8) -> (MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS) {
    match b {
        1 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        2 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
    }
}

/// Gửi 1 thao tác chuột THẬT vào cửa sổ Roblox `e` tại vị trí tỉ lệ (fx, fy).
fn deliver(st: &HubState, e: &Embedded, job: &Job, orig: POINT) {
    unsafe {
        let h = hwnd_of(e.hwnd);
        if !IsWindow(h).as_bool() || e.scaled.is_some() {
            return;
        }
        let fx = job.fx.clamp(0.0, 1.0);
        let fy = job.fy.clamp(0.0, 1.0);
        let target: POINT;
        let mut teleported = false;
        if e.scaled.is_some() {
            // Cửa sổ thu nhỏ nằm ngoài màn hình: đưa nó ra dưới con trỏ trong tích tắc để nhận chuột thật.
            let (cw, ch) = real_size(e);
            let x = orig.x - (fx * cw as f32).round() as i32;
            let y = orig.y - (fy * ch as f32).round() as i32;
            // Chỉ để lộ một ô nhỏ xíu (7×7 px) ngay dưới con trỏ, phần còn lại của cửa sổ bị cắt bỏ
            // nên không còn thấy cả khung Roblox bật ra.
            let cx = (fx * cw as f32).round() as i32;
            let cy = (fy * ch as f32).round() as i32;
            let rgn = CreateRectRgn(cx - 3, cy - 3, cx + 4, cy + 4);
            let _ = SetWindowRgn(h, rgn, false);
            let _ = SetWindowPos(h, HWND_TOP, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            nap(15);
            target = orig;
            teleported = true;
        } else {
            let Some(r) = display_rect(st, e) else {
                return;
            };
            target = POINT {
                x: r.left + (fx * (r.right - r.left) as f32) as i32,
                y: r.top + (fy * (r.bottom - r.top) as f32) as i32,
            };
        }
        abs_move(target);
        nap(12);
        match job.kind {
            JobKind::Click(b) => {
                let (down, up) = btn_flags(b);
                send_mouse(down, 0, 0, 0);
                nap(15);
                send_mouse(up, 0, 0, 0);
                nap(10);
            }
            JobKind::Wheel(d) => {
                send_mouse(MOUSEEVENTF_WHEEL, 0, 0, d as u32);
                nap(10);
            }
        }
        if teleported {
            let _ = SetWindowPos(
                h,
                HWND::default(),
                e.park_x,
                0,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            // Bỏ vùng cắt để bản thu nhỏ trong ô hiển thị đầy đủ trở lại.
            let _ = SetWindowRgn(h, HRGN::default(), false);
        }
    }
}

fn run_jobs(st: &HubState) {
    let jobs: Vec<Job> = JOBS.with(|j| std::mem::take(&mut *j.borrow_mut()));
    let Some(last) = jobs.last().copied() else {
        return;
    };
    unsafe {
        let mut orig = POINT::default();
        let _ = GetCursorPos(&mut orig);
        for job in &jobs {
            for e in &st.embedded {
                let is_src = e.hwnd == job.src;
                let want = e.scaled.is_none() && !is_src && st.sync;
                if want {
                    deliver(st, e, job, orig);
                }
            }
        }
        abs_move(orig);
        if last.src != 0 {
            force_foreground(hwnd_of(last.src));
        }
    }
}

fn any_button_down() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
        .iter()
        .any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

/// Đang kéo thứ gì đó bắt đầu ngoài ô Roblox (thẻ, chữ trong nhật ký, thanh cuộn, cửa sổ...):
/// lúc này ô Roblox không được giành chuột hay focus.
fn mouse_reserved() -> bool {
    if HUB_HELD.get() != 0 && !any_button_down() {
        HUB_HELD.set(0);
    }
    HUB_HELD.get() != 0 || sidebar::dragging() || slotdrag::active()
}

/// Gọi từ hook chuột, trước mọi xử lý khác: ghi nhớ cú nhấn bắt đầu ở đâu.
fn track_press(msg: u32, pt: POINT) {
    let (bit, down) = match msg {
        WM_LBUTTONDOWN => (0x01, true),
        WM_RBUTTONDOWN => (0x02, true),
        WM_MBUTTONDOWN => (0x10, true),
        WM_LBUTTONUP => (0x01, false),
        WM_RBUTTONUP => (0x02, false),
        WM_MBUTTONUP => (0x10, false),
        _ => return,
    };
    if !down {
        HUB_HELD.set(HUB_HELD.get() & !bit);
        return;
    }
    // Lúc này Windows chưa tính cú nhấn mới, nên chỉ thấy các nút đã giữ từ trước.
    let others = any_button_down();
    if !others {
        HUB_HELD.set(0);
    }
    if HUB_HELD.get() != 0 {
        HUB_HELD.set(HUB_HELD.get() | bit);
        return;
    }
    // Đang dùng chuột ảo hoặc đang giữ nút trong game: cú nhấn thuộc về Roblox.
    if VM_ACTIVE.get() || (others && BTN.get() != 0) {
        return;
    }
    let on_slot = with_state_ref(|st| {
        hub_under(st, pt)
            && st
                .embedded
                .iter()
                .any(|e| display_rect(st, e).is_some_and(|r| point_in(&r, pt)))
    })
    .unwrap_or(true);
    if !on_slot {
        HUB_HELD.set(bit);
    }
}

/// Trả về true nếu phải NUỐT sự kiện (cửa sổ thu nhỏ: hub tự gửi lại chuột thật vào cửa sổ Roblox).
fn handle_mouse(msg: u32, pt: POINT, data: u32) -> bool {
    // Đang kéo bắt đầu từ ngoài ô: không bắt chuột cho Roblox, kể cả lúc nhả trên ô.
    if mouse_reserved() {
        return false;
    }
    let (bit, btn, is_down, is_up) = match msg {
        WM_LBUTTONDOWN => (0x01, 0u8, true, false),
        WM_RBUTTONDOWN => (0x02, 1, true, false),
        WM_MBUTTONDOWN => (0x10, 2, true, false),
        WM_LBUTTONUP => (0x01, 0, false, true),
        WM_RBUTTONUP => (0x02, 1, false, true),
        WM_MBUTTONUP => (0x10, 2, false, true),
        WM_MOUSEWHEEL => (0, 0, false, false),
        _ => return false,
    };
    if is_down {
        BTN.set(BTN.get() | bit);
    } else if is_up {
        BTN.set(BTN.get() & !bit);
    }
    let drag = DRAG.get();
    let mut swallow = false;
    let _ = with_state_ref(|st| unsafe {
        let si = if drag != 0 {
            st.embedded.iter().position(|e| e.hwnd == drag)
        } else {
            let under = WindowFromPoint(pt);
            let root = if under.is_invalid() {
                HWND::default()
            } else {
                GetAncestor(under, GA_ROOT)
            };
            if root == st.main || st.embedded.iter().any(|e| hwnd_of(e.hwnd) == root) {
                st.embedded
                    .iter()
                    .position(|e| display_rect(st, e).is_some_and(|r| point_in(&r, pt)))
            } else {
                None
            }
        };
        let Some(si) = si else {
            return;
        };
        let src = &st.embedded[si];
        let scaled = src.scaled.is_some();
        if scaled || !st.sync {
            return;
        }
        let Some(rect) = display_rect(st, src) else {
            return;
        };
        let w = (rect.right - rect.left).max(1) as f32;
        let h = (rect.bottom - rect.top).max(1) as f32;
        let fx = (pt.x - rect.left) as f32 / w;
        let fy = (pt.y - rect.top) as f32 / h;
        if msg == WM_MOUSEWHEEL {
            let d = (data >> 16) as u16 as i16 as i32;
            queue_job(Job {
                src: src.hwnd,
                kind: JobKind::Wheel(d),
                fx,
                fy,
            });
            swallow = scaled;
            return;
        }
        if is_down {
            DRAG.set(src.hwnd);
            swallow = scaled;
        } else if is_up && drag != 0 {
            // Cả cú click được gửi lại khi nhả chuột.
            queue_job(Job {
                src: src.hwnd,
                kind: JobKind::Click(btn),
                fx,
                fy,
            });
            swallow = scaled;
        }
    });
    if is_up && BTN.get() == 0 {
        DRAG.set(0);
    }
    swallow
}

/// Chẩn đoán "bấm vào game không ăn": ghi trạng thái chuột lúc nhấn trái lên một ô có Roblox.
fn log_click(pt: POINT) {
    let found = with_state_ref(|st| {
        st.embedded.iter().find_map(|e| {
            let mut r = RECT::default();
            (unsafe { GetWindowRect(st.slots[e.slot], &mut r) }.is_ok() && point_in(&r, pt))
                .then_some((e.slot, e.hwnd))
        })
    })
    .flatten();
    let Some((slot, game)) = found else { return };
    log_event(&format!(
        "BẤM Slot {:02}: chuột ảo={} bật={} đúng ô={} giữ={} kéo={} tạm nhường={} app khác={} game đang focus={} phóng={} nút={}",
        slot + 1,
        VM_MODE.get(),
        VM_ACTIVE.get(),
        VM_WIN.get() == game,
        HUB_HELD.get(),
        slotdrag::active() || sidebar::dragging(),
        VM_SUSPEND.get().is_some(),
        foreground_is_foreign(),
        unsafe { GetForegroundWindow() } == hwnd_of(game),
        ZOOM.get() != 0,
        BTN.get(),
    ));
}

unsafe extern "system" fn mouse_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let ms = &*(lp.0 as *const MSLLHOOKSTRUCT);
            // Bỏ qua sự kiện do chính hub gửi (INJECTED) để không bị lặp.
            let own = ms.flags & 1 == 0;
            if own {
                do_lag::do_tre(ms.time);
                let msg = wp.0 as u32;
                let up = matches!(msg, WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP);
                if msg == WM_LBUTTONDOWN {
                    log_click(ms.pt);
                }
                // Ghi nhớ trước khi xét: cú nhả cuối vẫn thuộc về lần kéo đang dở.
                let was_held = up && HUB_HELD.get() != 0;
                track_press(msg, ms.pt);
                // Lúc đang nhấn xuống Windows chưa tính nút đó, nên đọc thẳng cờ.
                let held = if matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
                    HUB_HELD.get() != 0
                } else {
                    was_held || mouse_reserved()
                };
                if held {
                    return CallNextHookEx(HHOOK::default(), code, wp, lp);
                }
            }
            if !ACTIVE.get() {
                return CallNextHookEx(HHOOK::default(), code, wp, lp);
            }
            if own {
                if wp.0 as u32 == WM_MOUSEMOVE {
                    vm_move();
                }
                if handle_mouse(wp.0 as u32, ms.pt, ms.mouseData) {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(HHOOK::default(), code, wp, lp)
    }
}

fn key_lparam(kb: &KBDLLHOOKSTRUCT, up: bool, repeat: bool) -> LPARAM {
    let scan = kb.scanCode & 0xFF;
    let ext = kb.flags.0 & 0x01;
    let alt = (kb.flags.0 >> 5) & 0x01;
    let mut v: u32 = 1 | (scan << 16) | (ext << 24) | (alt << 29);
    if repeat || up {
        v |= 1 << 30;
    }
    if up {
        v |= 1 << 31;
    }
    LPARAM(v as isize)
}

fn handle_key(msg: u32, kb: &KBDLLHOOKSTRUCT) {
    let vk = kb.vkCode;
    if vk > 255 || vk == VK_LWIN.0 as u32 || vk == VK_RWIN.0 as u32 {
        return;
    }
    let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    if !(up || msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) {
        return;
    }
    let repeat = PRESSED.with(|p| {
        let mut p = p.borrow_mut();
        let was = p[vk as usize];
        p[vk as usize] = !up;
        was && !up
    });
    let _ = with_state_ref(|st| unsafe {
        if !st.sync {
            return;
        }
        let fg = GetForegroundWindow().0 as isize;
        if !st.embedded.iter().any(|e| e.hwnd == fg) {
            return;
        }
        let lp = key_lparam(kb, up, repeat);
        for e in st.embedded.iter().filter(|e| e.hwnd != fg) {
            let _ = PostMessageW(hwnd_of(e.hwnd), msg, WPARAM(vk as usize), lp);
        }
    });
}

/// Cửa sổ Roblox trong ô không có mặt trong danh sách Alt+Tab. Nó đang giữ focus thì Alt+Tab
/// chỉ quay về hub, hub lại đưa focus cho Roblox, nên không sang được app khác.
/// Gọi trong hook, trước khi Windows xử lý phím Tab.
fn focus_hub_for_alt_tab() {
    let fg = unsafe { GetForegroundWindow() }.0 as isize;
    if with_state_ref(|st| st.embedded.iter().any(|e| e.hwnd == fg)) != Some(true) {
        return;
    }
    vm_reset();
    force_foreground(hwnd_of(VM_MAIN.get()));
}

unsafe extern "system" fn kbd_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let kb = &*(lp.0 as *const KBDLLHOOKSTRUCT);
            let msg = wp.0 as u32;
            // 0x10 = phím do phần mềm gửi (INJECTED).
            if kb.flags.0 & 0x10 == 0 {
                do_lag::do_tre(kb.time);
            }
            let ctrl = windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x11) < 0;
            if ctrl
                && (0x31..=0x39).contains(&kb.vkCode)
                && !foreground_is_foreign()
                && !hub_hidden(hwnd_of(VM_MAIN.get()))
            {
                if msg == WM_KEYDOWN {
                    let slot = (kb.vkCode - 0x31) as usize;
                    let main = hwnd_of(VM_MAIN.get());
                    let _ = PostMessageW(main, single::WM_HUB_SLOT, WPARAM(slot), LPARAM(0));
                }
                return LRESULT(1);
            }
            if !ACTIVE.get() {
                return CallNextHookEx(HHOOK::default(), code, wp, lp);
            }
            let alt_tab = kb.vkCode == VK_TAB.0 as u32 && kb.flags.0 & 0x20 != 0;
            let win_key = kb.vkCode == VK_LWIN.0 as u32 || kb.vkCode == VK_RWIN.0 as u32;
            if (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) && (alt_tab || win_key) {
                VM_SUSPEND.set(Some(Instant::now()));
                let _ = PostMessageW(hwnd_of(VM_MAIN.get()), WM_VM_SUSPEND, WPARAM(0), LPARAM(0));
                if alt_tab {
                    focus_hub_for_alt_tab();
                }
            }
            let shift = kb.vkCode == VK_LSHIFT.0 as u32 || kb.vkCode == VK_RSHIFT.0 as u32;
            // Chỉ lần nhấn đầu (không tính lặp phím).
            if msg == WM_KEYDOWN
                && shift
                && VM_MODE.get() != 0
                && GetAsyncKeyState(kb.vkCode as i32) >= 0
            {
                let _ = PostMessageW(hwnd_of(VM_MAIN.get()), WM_VM_SHIFT, WPARAM(0), LPARAM(0));
            }
            handle_key(msg, kb);
        }
        CallNextHookEx(HHOOK::default(), code, wp, lp)
    }
}

/// Nhả mọi phím đang giữ ở các cửa sổ khác `except` (tránh kẹt phím khi đổi cửa sổ / tắt đồng bộ).
fn release_pressed_all(st: &HubState) {
    let down: Vec<u32> = PRESSED.with(|p| {
        p.borrow()
            .iter()
            .enumerate()
            .filter(|(_, d)| **d)
            .map(|(i, _)| i as u32)
            .collect()
    });
    for vk in down {
        let lp = LPARAM((1u32 | (1 << 30) | (1 << 31)) as isize);
        for e in &st.embedded {
            unsafe {
                let _ = PostMessageW(hwnd_of(e.hwnd), WM_KEYUP, WPARAM(vk as usize), lp);
            }
        }
    }
}

fn release_pressed(st: &HubState, except: isize) {
    if !st.sync {
        return;
    }
    let down: Vec<u32> = PRESSED.with(|p| {
        p.borrow()
            .iter()
            .enumerate()
            .filter(|(_, d)| **d)
            .map(|(i, _)| i as u32)
            .collect()
    });
    for vk in down {
        let lp = LPARAM((1u32 | (1 << 30) | (1 << 31)) as isize);
        for e in st.embedded.iter().filter(|e| e.hwnd != except) {
            unsafe {
                let _ = PostMessageW(hwnd_of(e.hwnd), WM_KEYUP, WPARAM(vk as usize), lp);
            }
        }
    }
}

/// Đường dẫn RobloxPlayerBeta.exe: theo giao thức roblox-player, không có thì lấy bản mới nhất trong Versions.
fn roblox_exe() -> Option<std::path::PathBuf> {
    use windows::Win32::System::Registry::RRF_RT_REG_SZ;
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Classes\\roblox-player\\shell\\open\\command"),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            Some(&mut size),
        )
    };
    if r.0 == 0 {
        let cmd = String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]);
        if let Some(path) = cmd.split('"').nth(1).map(std::path::PathBuf::from) {
            if path.ends_with("RobloxPlayerBeta.exe") && path.exists() {
                return Some(path);
            }
        }
    }
    let versions = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("Roblox")
        .join("Versions");
    std::fs::read_dir(versions)
        .ok()?
        .flatten()
        .map(|d| d.path().join("RobloxPlayerBeta.exe"))
        .filter(|p| p.exists())
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

/// Chờ ở luồng nền để ghi tiến trình vừa mở sống được bao lâu và thoát với mã nào.
fn log_exit(mut child: std::process::Child, name: String) {
    let start = Instant::now();
    std::thread::spawn(move || {
        let pid = child.id();
        let result = match child.wait() {
            Ok(status) => {
                // Mã khác 0 là thoát bất thường; nút đóng của hub thoát với mã 0.
                if !status.success() {
                    perf::crashed(name);
                }
                status.to_string()
            }
            Err(e) => format!("không đọc được mã thoát: {e}"),
        };
        log_event(&format!(
            "Tiến trình PID {pid} đã thoát sau {:.1} giây ({result})",
            start.elapsed().as_secs_f32()
        ));
    });
}

// ───────────────────────────── Tài khoản ─────────────────────────────
thread_local! {
    /// PID tiến trình Roblox hub mở -> tên tài khoản.
    static ACCOUNT_PIDS: RefCell<std::collections::HashMap<u32, String>> =
        RefCell::new(load_account_pids());
    /// Tài khoản đang xin vé (chưa có tiến trình) -> thời điểm thôi chờ.
    static PENDING: RefCell<std::collections::HashMap<String, Instant>> =
        RefCell::new(std::collections::HashMap::new());
}

/// Nhớ PID của từng tài khoản qua lần tắt mở hub.
fn account_pids_file() -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("RobloxHub");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("running.txt"))
}

fn load_account_pids() -> std::collections::HashMap<u32, String> {
    let Some(text) = account_pids_file().and_then(|p| std::fs::read_to_string(p).ok()) else {
        return Default::default();
    };
    let alive = roblox_watch::roblox_pids().unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let (pid, name) = line.split_once('\t')?;
            let pid: u32 = pid.parse().ok()?;
            alive.contains(&pid).then(|| {
                roblox_watch::opened_by_hub(pid, name);
                (pid, name.to_string())
            })
        })
        .collect()
}

/// PID Roblox đang chạy.
fn alive_pids() -> std::collections::HashSet<u32> {
    // Liệt kê tiến trình khá chậm, mà sidebar gọi hàm này mỗi lần chuột di chuyển.
    thread_local! {
        static SEEN: RefCell<Option<(Instant, std::collections::HashSet<u32>)>> =
            const { RefCell::new(None) };
    }
    SEEN.with(|s| {
        let mut s = s.borrow_mut();
        match &*s {
            Some((t, pids)) if t.elapsed() < Duration::from_millis(500) => pids.clone(),
            _ => {
                let pids = roblox_watch::roblox_pids().unwrap_or_default();
                *s = Some((Instant::now(), pids.clone()));
                pids
            }
        }
    })
}

/// Tài khoản này đang có cửa sổ Roblox do hub mở.
fn has_hub_window(name: &str) -> bool {
    let alive = alive_pids();
    ACCOUNT_PIDS.with(|m| {
        m.borrow()
            .iter()
            .any(|(p, n)| n == name && alive.contains(p))
    })
}

/// Cửa sổ Roblox không do hub mở bằng tài khoản đã lưu.
fn outside_pids() -> Vec<u32> {
    let alive = alive_pids();
    let mut pids: Vec<u32> = ACCOUNT_PIDS.with(|m| {
        let m = m.borrow();
        alive.into_iter().filter(|p| !m.contains_key(p)).collect()
    });
    pids.sort();
    pids
}

/// Mở Roblox bình thường để tự đăng nhập trong đó.
fn open_roblox() -> Result<(), String> {
    // Cửa sổ mở bằng tay dùng mức đặt cho nhóm "Mở bằng Roblox".
    lag::before_manual_open();
    let exe = roblox_exe().ok_or("Không tìm thấy Roblox trên máy")?;
    retry_lock();
    let mut cmd = std::process::Command::new(&exe);
    cmd.arg("--app");
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    do_lag::do_viec("mo_roblox", || cmd.spawn())
        .map(drop)
        .map_err(|e| format!("Lỗi mở Roblox: {e}"))
}

fn close_pid(pid: u32) -> bool {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
            return false;
        };
        do_lag::do_viec("an_cua_so_game", || hide_roblox_windows(pid));
        let ok = do_lag::do_viec("tat_game", || TerminateProcess(process, 0).is_ok());
        let _ = windows::Win32::Foundation::CloseHandle(process);
        ok
    }
}

/// Tên các tài khoản đang mở hoặc đang được mở.
fn open_accounts() -> std::collections::HashSet<String> {
    // Dùng danh sách nhớ tạm 500 ms, không liệt kê tiến trình lại mỗi lần gọi.
    let alive = alive_pids();
    let now = Instant::now();
    let mut names: std::collections::HashSet<String> = ACCOUNT_PIDS.with(|m| {
        m.borrow()
            .iter()
            .filter(|(pid, _)| alive.contains(pid))
            .map(|(_, name)| name.clone())
            .collect()
    });
    // Acc đã lưu nhưng đang chơi ở cửa sổ mở bằng Roblox: tính là đang mở.
    let uids: Vec<u64> = outside_pids()
        .into_iter()
        .filter_map(roblox_watch::uid_of_window)
        .collect();
    if !uids.is_empty() {
        names.extend(
            accounts::list()
                .into_iter()
                .filter(|a| uids.contains(&a.id))
                .map(|a| a.name),
        );
    }
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        p.retain(|_, until| *until > now);
        names.extend(p.keys().cloned());
    });
    names
}

/// Tài khoản này đã từng được hub mở trong phiên Windows đang theo dõi.
fn was_launched(name: &str) -> bool {
    ACCOUNT_PIDS.with(|m| m.borrow().values().any(|n| n == name))
}

/// Tắt tiến trình Roblox của các tài khoản này (chỉ những cửa sổ hub đã mở).
fn close_accounts(names: &[String]) -> usize {
    let alive = roblox_watch::roblox_pids().unwrap_or_default();
    let pids: Vec<u32> = ACCOUNT_PIDS.with(|m| {
        m.borrow()
            .iter()
            .filter(|(pid, name)| alive.contains(pid) && names.contains(name))
            .map(|(pid, _)| *pid)
            .collect()
    });
    let closed = pids.into_iter().filter(|&p| close_pid(p)).count();
    if closed > 0 {
        vm_reset();
    }
    closed
}

fn set_status(text: String) {
    let text = single::mask(&text);
    with_state(|st| {
        st.status = text;
        layout(st);
    });
}

fn start_accounts(list: Vec<accounts::Account>) {
    start_accounts_at(list, None);
}

/// `target` thay cho game riêng và ô ID game (dùng cho "Vào cùng server").
fn start_accounts_at(list: Vec<accounts::Account>, target: Option<String>) {
    // Một tài khoản chỉ mở một cửa sổ.
    let open = open_accounts();
    let (skipped, list): (Vec<_>, Vec<_>) = list.into_iter().partition(|a| open.contains(&a.name));
    if list.is_empty() {
        if let Some(a) = skipped.first() {
            set_status(format!("{} đang mở rồi", a.name));
        }
        return;
    }
    launch_now(list, target);
}

/// Xin vé rồi mở, không kiểm tra đang mở hay chưa (dùng ngay sau khi đóng cửa sổ cũ).
fn launch_now(list: Vec<accounts::Account>, target: Option<String>) {
    retry_lock();
    let global = ini_get("place_id").filter(|v| v.parse::<u64>().is_ok());
    let notes = notes::load();
    set_status(format!(
        "Đang xin vé đăng nhập cho {} tài khoản…",
        list.len()
    ));
    lag::launch(
        list.into_iter()
            .map(|a| {
                let own = notes.get(&a.id).map(|n| n.place.clone());
                let place = target
                    .clone()
                    .or_else(|| own.filter(|p| !p.is_empty()))
                    .or_else(|| global.clone());
                (a, place)
            })
            .collect(),
    );
}

/// Coi như đang mở trong lúc chờ Roblox lên, để không mở trùng.
fn mark_pending(names: Vec<String>) {
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        for (i, name) in names.into_iter().enumerate() {
            let wait = Duration::from_secs(30 + 10 * i as u64);
            p.insert(name, Instant::now() + wait);
        }
    });
}

/// Đang lấy vé hoặc vừa khởi chạy: khóa nút Join để tránh mở lặp trong lúc PID chưa cập nhật.
fn account_pending(name: &str) -> bool {
    let now = Instant::now();
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        p.retain(|_, until| *until > now);
        p.contains_key(name)
    })
}

/// Mở Roblox bằng liên kết có vé đăng nhập. KHÔNG ghi liên kết vào log.
fn launch_with_ticket(name: &str, uri: &str) -> Result<(), String> {
    if let Some(exe) = roblox_exe() {
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg(uri);
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        let child = do_lag::do_viec("mo_roblox", || cmd.spawn()).map_err(|e| e.to_string())?;
        ACCOUNT_PIDS.with(|m| {
            let mut m = m.borrow_mut();
            m.insert(child.id(), name.to_string());
            roblox_watch::opened_by_hub(child.id(), name);
            if let Some(path) = account_pids_file() {
                let text: String = m.iter().map(|(p, n)| format!("{p}\t{n}\n")).collect();
                let _ = std::fs::write(path, text);
            }
        });
        // Giữ cờ chờ tới khi tiến trình được nhận diện hoặc hết hạn; nếu bỏ ngay
        // sau spawn, nút Join có thể bật lại trước khi danh sách PID kịp cập nhật.
        log_event(&format!("Mở Roblox cho {name} (PID {})", child.id()));
        log_exit(child, name.to_string());
        return Ok(());
    }
    let url = wide_z(uri);
    let r = unsafe {
        ShellExecuteW(
            HWND::default(),
            w!("open"),
            PCWSTR(url.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecute lỗi {}", r.0 as isize))
    }
}

fn poll_accounts() {
    while let Some(event) = accounts::next_event() {
        let status = match event {
            accounts::Event::Profile {
                id,
                avatar,
                expired,
                blocked,
            } => {
                // Cập nhật riêng dữ liệu sidebar; không layout lại lưới slot.
                sidebar::set_profile(id, avatar, expired);
                if let Some(b) = blocked {
                    sidebar::set_blocked(id, b);
                }
                continue;
            }
            accounts::Event::Game { place, name, icon } => {
                // Thay thông tin game không làm thay đổi số cửa sổ đang nhúng.
                sidebar::set_game(place, name, icon);
                continue;
            }
            accounts::Event::Launch { name, uri } => match launch_with_ticket(&name, &uri) {
                Ok(()) => {
                    sidebar::set_blocked_by_name(&name, false);
                    format!("Đang mở Roblox bằng {name}…")
                }
                Err(e) => {
                    lag::failed(&name);
                    format!("Lỗi mở Roblox cho {name}: {e}")
                }
            },
            accounts::Event::Expired { id, name } => {
                lag::failed(&name);
                PENDING.with(|p| p.borrow_mut().remove(&name));
                sidebar::set_profile(id, None, Some(true));
                format!("{name}: hết phiên, bấm Đăng nhập lại")
            }
            accounts::Event::Added(name) => {
                sidebar::reload();
                format!("Đã thêm tài khoản {name}")
            }
            accounts::Event::Error(e) | accounts::Event::LoginFailed(e) => {
                // Lỗi xin vé có dạng "tên: … (mã 403: …)".
                if let Some((name, _)) = e.split_once(": ") {
                    lag::failed(name);
                }
                if let Some((name, why)) = e.split_once(": ")
                    && why.contains("(mã 403")
                {
                    sidebar::set_blocked_by_name(name, true);
                }
                PENDING.with(|p| {
                    p.borrow_mut()
                        .retain(|name, _| !e.starts_with(&format!("{name}:")))
                });
                format!("Lỗi: {e}")
            }
            accounts::Event::LoginRetry(e) => {
                let text = format!("Lỗi: {e}. Hoàn tất đăng nhập trong cửa sổ, hub sẽ tự thử lại");
                // Cùng một lỗi lặp lại thì không ghi thêm vào nhật ký.
                if with_state_ref(|st| st.status == text) == Some(true) {
                    continue;
                }
                text
            }
        };
        log_event(&status);
        set_status(status);
    }
}

// ───────────────────────────── Cửa sổ chính ─────────────────────────────
fn on_create(hwnd: HWND, already_existed: bool) {
    lag::unlock();
    tray::add(hwnd);
    tray::add_hotkey(hwnd);
    single::mark(hwnd);
    std::thread::spawn(disable_discord_roblox_overlay_config);
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let dpi = GetDpiForWindow(hwnd).max(96);
        make_fonts(dpi);

        // Chủ đề (nhớ lựa chọn lần trước) + màu thanh tiêu đề.
        theme::load();
        apply_titlebar(hwnd);

        VM_MAIN.set(hwnd.0 as isize);
        // Nếu lần chạy trước bị tắt đột ngột khi đang ẩn con trỏ thì trả lại bộ con trỏ gốc.
        if let Some(p) = cursor_marker().filter(|p| p.exists()) {
            vm_reload_cursors();
            let _ = std::fs::remove_file(p);
        }
        let have_cursor_image = vm_build_cursor();
        let fake = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            w!("RobloxHubCursor"),
            w!(""),
            WS_POPUP,
            0,
            0,
            24,
            36,
            HWND::default(),
            None,
            instance,
            None,
        )
        .unwrap_or_default();
        if !have_cursor_image {
            // Không dựng được hình con trỏ của bạn: dùng mũi tên vẽ tay (khoá màu).
            let _ = SetLayeredWindowAttributes(fake, KEY_COLOR, 0, LWA_COLORKEY);
        }
        VM_FAKE.set(fake.0 as isize);

        let mut slots = Vec::new();
        for i in 0..INIT_SLOTS {
            slots.push(create_slot(gpui_vo::khung(), i));
        }

        let nut = |name: &str| labels::size(&format!("/thanh_tren/nut/{name}")) as i32;
        let defs: Vec<(usize, i32, bool)> = vec![
            (ID_SAVE_GAME, nut("luu_game"), false),
            (ID_RELEASE, nut("tra_ra"), true),
            (ID_RES, nut("render"), false),
            (ID_ACCOUNTS, nut("tai_khoan"), true),
            (ID_GRID_AUTO, nut("luoi_tu_dong"), true),
            (ID_GRID_FIRST, nut("luoi"), false),
            (ID_GRID_FIRST + 1, nut("luoi"), false),
            (ID_GRID_FIRST + 2, nut("luoi"), false),
            (ID_GRID_FIRST + 3, nut("luoi"), false),
            (ID_GRID_FIRST + 4, nut("luoi"), false),
            (ID_SYS, nut("nhat_ky"), true),
            (ID_SETTINGS, nut("cai_dat"), false),
        ];

        let mut buttons = Vec::new();
        for (id, wd, gap_before) in defs {
            let bh = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(0x0B), // BS_OWNERDRAW
                0,
                0,
                10,
                10,
                gpui_vo::khung(),
                windows::Win32::UI::WindowsAndMessaging::HMENU(id as *mut c_void),
                instance,
                None,
            )
            .unwrap_or_default();
            ui::watch_button(bh);
            buttons.push(Btn {
                hwnd: bh,
                w: wd,
                gap_before,
            });
        }

        let status = if already_existed {
            "⚠ Đã có Roblox chạy trước hub: đóng hết Roblox rồi mở lại hub để mở nhiều cửa sổ"
                .to_string()
        } else {
            "Sẵn sàng · cứ mở Roblox, cửa sổ sẽ tự vào đúng ô của hub".to_string()
        };
        let mut st = HubState {
            main: hwnd,
            slots,
            buttons,
            pref: None,
            auto_embed: true,
            dock_mode: true,
            embedded: Vec::new(),
            seen: Vec::new(),
            status,
            own_pid: std::process::id(),
            render: None,
            hover: true,
            sync: false,
            vmouse: 0,
            lock: LOCK.with(|l| l.borrow().is_some()),
        };
        system_window::create(gpui_vo::khung());
        sidebar::create(gpui_vo::khung());
        load_settings(&mut st);
        HOVER_ON.set(st.hover);
        apply_topmost(&st);
        layout(&mut st);
        STATE.with(|s| *s.borrow_mut() = Some(st));
        SetTimer(gpui_vo::khung(), TIMER_TICK, TIMER_MS, None);
        SetTimer(gpui_vo::khung(), TIMER_FOCUS, 80, None);
        snow::start(gpui_vo::khung());

        let mh = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), instance, 0)
            .map(|h| h.0 as isize)
            .unwrap_or(0);
        let kh = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kbd_hook), instance, 0)
            .map(|h| h.0 as isize)
            .unwrap_or(0);
        HOOKS.set((mh, kh));
        let _ = SetWinEventHook(
            EVENT_OBJECT_CREATE,
            EVENT_OBJECT_LOCATIONCHANGE,
            None,
            Some(window_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        start_early_hide();
        audio::start();
    }
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if single::handle(hwnd, msg, wp) {
            return LRESULT(0);
        }
        if tray::handle(hwnd, msg, lp) {
            return LRESULT(0);
        }
        match msg {
            // 0x0312 = WM_HOTKEY: phím ẩn nhanh.
            0x0312 => {
                tray::toggle(hwnd);
                LRESULT(0)
            }
            WM_SIZE => {
                // 1 = SIZE_MINIMIZED.
                if wp.0 == 1 {
                    pin::lock();
                } else if pin::locked() && !pin::starting() && IsWindowVisible(hwnd).as_bool() {
                    let _ = PostMessageW(hwnd, WM_PIN_CHECK, WPARAM(0), LPARAM(0));
                }
                with_state(layout);
                LRESULT(0)
            }
            WM_MOVE => {
                with_state(reposition_docked);
                // Hình góc là cửa sổ riêng: dời theo hub ngay, không chờ nhịp sau.
                decor::sync_game_corners(hwnd);
                LRESULT(0)
            }
            windows::Win32::UI::WindowsAndMessaging::WM_CTLCOLOREDIT => {
                system_window::edit_colors(wp)
            }
            WM_TIMER => {
                if wp.0 == TIMER_TICK && (sidebar::dragging() || slotdrag::active()) {
                    // Đang kéo thẻ: để nhịp sau làm.
                } else if wp.0 == TIMER_TICK {
                    // Đổi chế độ của Windows hoặc lưu file theme là áp dụng ngay.
                    do_lag::do_viec("theme", || {
                        if theme::reload() {
                            retheme_all(hwnd);
                        }
                    });
                    do_lag::do_viec("tick", || {
                        with_state(tick);
                    });
                    do_lag::do_viec("update", || update::tick(hwnd));
                    do_lag::bao_cao();
                } else if wp.0 == TIMER_FOCUS {
                    if !IN_FOCUS_TIMER.replace(true) {
                        do_lag::do_viec("poll_accounts", poll_accounts);
                        do_lag::do_viec("poll_zoom", poll_zoom);
                        do_lag::do_viec("poll_stage", poll_stage);
                        do_lag::do_viec("audio", audio::poll);
                        do_lag::do_viec("shot", shot::poll);
                        if hover_on() {
                            do_lag::do_viec("poll_hover", poll_hover);
                        } else {
                            do_lag::do_viec("poll_focus", poll_focus);
                        }
                        IN_FOCUS_TIMER.set(false);
                    }
                }
                LRESULT(0)
            }
            WM_SYNC_CORNERS => {
                decor::sync_game_corners(hwnd);
                LRESULT(0)
            }
            WM_VM_SHIFT => {
                vm_shift();
                LRESULT(0)
            }
            WM_VM_SUSPEND | WM_VM_STAGE => {
                VM_POSTED.set(false);
                poll_stage();
                LRESULT(0)
            }
            WM_SYNC_JOB => {
                let _ = with_state_ref(run_jobs);
                LRESULT(0)
            }
            WM_DRAWITEM => {
                let dis = &*(lp.0 as *const DRAWITEMSTRUCT);
                draw_button(dis);
                LRESULT(1)
            }
            WM_LBUTTONUP => {
                let p = POINT {
                    x: (lp.0 & 0xFFFF) as i16 as i32,
                    y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
                };
                if update::hit(p) {
                    tray::open_releases(hwnd);
                }
                LRESULT(0)
            }
            WM_PIN_CHECK => {
                if !pin::unlock(hwnd) {
                    tray::hide(hwnd);
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                if VM_ACTIVE.get() {
                    return LRESULT(0);
                }
                let id = wp.0 & 0xFFFF;
                if id == system_window::ID_GAME_BOX {
                    if wp.0 >> 16 == 0x300 {
                        system_window::game_changed();
                    }
                    return LRESULT(0);
                }
                if id == ID_SAVE_GAME {
                    system_window::save_game();
                    return LRESULT(0);
                }
                if id == ID_SYS {
                    system_window::toggle();
                    return LRESULT(0);
                }
                if id == ID_LAUNCH {
                    // Mở bảng Tài khoản rồi mở luôn cửa sổ đăng nhập.
                    sidebar::add_account();
                    return LRESULT(0);
                }
                if id == ID_ACCOUNTS {
                    sidebar::toggle();
                    return LRESULT(0);
                }
                if id == ID_SETTINGS {
                    if settings::is_open() {
                        settings::close();
                    } else {
                        settings::open(hwnd);
                    }
                    return LRESULT(0);
                }
                with_state(|st| {
                    match id {
                        ID_AUTO => {
                            st.auto_embed = !st.auto_embed;
                            if st.auto_embed {
                                DETACHED.with(|d| d.borrow_mut().clear());
                            }
                            ini_set("tu_nhung", if st.auto_embed { "1" } else { "0" });
                            st.status = if st.auto_embed {
                                "Bật tự nhúng".into()
                            } else {
                                "Tắt tự nhúng: cửa sổ Roblox mới sẽ mở riêng".into()
                            };
                        }
                        ID_RELEASE if can_reembed(st) => reembed(st),
                        ID_RELEASE => {
                            st.auto_embed = false;
                            release_all(st);
                            st.status =
                                "Đã trả toàn bộ cửa sổ Roblox ra ngoài (tự nhúng đã tắt)".into();
                        }
                        ID_MODE => {
                            release_all(st);
                            st.dock_mode = !st.dock_mode;
                            st.status = if st.dock_mode {
                                "Kiểu NEO: cửa sổ Roblox giữ nguyên input, nằm khít trong ô".into()
                            } else {
                                "Kiểu NHÚNG: SetParent thật (Roblox có thể không nhận click)".into()
                            };
                        }
                        ID_RES => {
                            release_all(st);
                            st.render = match st.render {
                                None => Some((1280, 720)),
                                Some((1280, 720)) => Some((1920, 1080)),
                                _ => None,
                            };
                            st.status = match st.render {
                                None => "Render theo kích thước ô (như cũ)".to_string(),
                                Some((w, h)) => format!(
                                    "Render {w}×{h} thu nhỏ vào ô · bật \"Chuột ảo\" trong Cài đặt để dùng chuột · cửa sổ Roblox sẽ tự vào lại sau ~1s"
                                ),
                            };
                            apply_topmost(st);
                        }
                        ID_HOVER => {
                            st.hover = !st.hover;
                            HOVER_ON.set(st.hover);
                            LAST_HOVER.set(0);
                            st.status = if st.hover {
                                "Hover: di chuột vào ô nào là ô đó nhận phím".into()
                            } else {
                                "Hover tắt: cần click vào ô để nhận phím".into()
                            };
                        }
                        ID_SOUND => {
                            audio::toggle();
                            st.status = if audio::enabled() {
                                "Âm theo ô: chỉ ô đang rê chuột có tiếng".into()
                            } else {
                                "Âm theo ô tắt: mọi cửa sổ có tiếng".into()
                            };
                        }
                        ID_VMOUSE if st.vmouse == 0 && st.render.is_none() => {
                            st.status =
                                "Chuột ảo chỉ dùng được khi Render đang bật: bấm Render 1920×1080 trước"
                                    .into();
                        }
                        ID_VMOUSE => {
                            release_all(st);
                            st.vmouse = if st.vmouse == 0 { 2 } else { 0 };
                            apply_topmost(st);
                            st.status = match st.vmouse {
                                0 => "Chuột ảo TẮT".to_string(),
                                _ => "Chuột ảo BẬT: rê chuột vào ô là dùng được như cửa sổ thật"
                                    .to_string(),
                            };
                            if st.vmouse > 0 && st.render.is_none() {
                                st.status
                                    .push_str(" · cần bật Render 1280×720 hoặc 1920×1080");
                            }
                        }
                        ID_SYNC => {
                            st.sync = !st.sync;
                            if st.sync {
                                st.status =
                                    "Đồng bộ BẬT: thao tác ở 1 cửa sổ, các cửa sổ khác làm theo"
                                        .into();
                            } else {
                                release_pressed_all(st);
                                st.status = "Đồng bộ TẮT".into();
                            }
                        }
                        ID_LOCK => match set_lock(!st.lock) {
                            Ok(existed) => {
                                st.lock = !st.lock;
                                st.status = if !st.lock {
                                    "Khóa TẮT: launcher hoặc Roblox tự lo việc mở nhiều cửa sổ"
                                        .into()
                                } else if existed {
                                    "Khóa BẬT nhưng Roblox đã chạy trước: thoát hết Roblox (cả ở khay) rồi mở lại"
                                        .into()
                                } else {
                                    "Khóa BẬT: hub đang giữ khóa của Roblox".into()
                                };
                            }
                            Err(e) => st.status = format!("Không đổi được khóa: {e}"),
                        },
                        ID_GRID_AUTO => st.pref = None,
                        x if (ID_GRID_FIRST..ID_GRID_FIRST + PRESETS.len()).contains(&x) => {
                            if !grid_blocked(st, x) {
                                st.pref = Some(x - ID_GRID_FIRST);
                            }
                        }
                        _ => {}
                    }
                    save_settings(st);
                    layout(st);
                });
                LRESULT(0)
            }
            WM_ACTIVATE => {
                let state = (wp.0 & 0xFFFF) as u32;
                if state != 0 && !IsWindowVisible(hwnd).as_bool() {
                    log_event("Hub đang ẩn nhưng được kích hoạt");
                }
                let last = LAST_FOCUS.get();
                if state != 0 && last != 0 && !hover_on() && IsWindow(hwnd_of(last)).as_bool() {
                    focus_child(hwnd_of(last));
                }
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let dpi = (wp.0 & 0xFFFF) as u32;
                make_fonts(dpi.max(96));
                with_state(layout);
                LRESULT(0)
            }
            WM_CLOSE if tray::hide_instead_of_close() => {
                tray::hide(hwnd);
                LRESULT(0)
            }
            WM_CLOSE => {
                // Trả cửa sổ Roblox ra trước, nếu không chúng sẽ bị đóng cùng hub.
                with_state(release_all);
                let _ = KillTimer(gpui_vo::khung(), TIMER_TICK);
                let _ = KillTimer(gpui_vo::khung(), TIMER_FOCUS);
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                tray::remove(hwnd);
                audio::shutdown();
                perf::restore();
                lag::cancel(None);
                lag::restore();
                remote::stop();
                vm_restore_cursors();
                let (mh, kh) = HOOKS.get();
                for h in [mh, kh] {
                    if h != 0 {
                        let _ = UnhookWindowsHookEx(HHOOK(h as *mut c_void));
                    }
                }
                for cell in [&FONT, &FONT_BOLD] {
                    let f = cell.get();
                    if f != 0 {
                        let _ = DeleteObject(HFONT(f as *mut c_void));
                    }
                }
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

thread_local! {
    static ALREADY_EXISTED: Cell<bool> = const { Cell::new(false) };
}

/// Ghi nhật ký sự kiện vào roblox-hub.log cạnh file chạy (thời gian tính từ lúc hub mở).
fn log_event(msg: &str) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(&mut t) };
    if let Ok(p) = std::env::current_exe() {
        use std::io::Write;
        let path = p.with_file_name("roblox-hub.log");
        // Quá 1 MB thì chuyển sang file .old (ghi đè bản cũ), tổng không quá khoảng 2 MB.
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1_000_000) {
            let _ = std::fs::rename(&path, path.with_extension("log.old"));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            // Ghi một lần cả dòng để hai luồng không chen chữ vào nhau.
            let line = format!("[{:02}:{:02}:{:02}] {msg}\n", t[4], t[5], t[6]);
            let _ = f.write_all(line.as_bytes());
        }
    }
}

fn describe_roblox_windows(own_pid: u32) -> String {
    let _buoc = do_lag::buoc("describe_roblox_windows");
    let list: Vec<String> = find_roblox_windows(own_pid)
        .into_iter()
        .map(|h| {
            let mut pid = 0u32;
            unsafe {
                GetWindowThreadProcessId(hwnd_of(h), Some(&mut pid));
            }
            format!("hwnd={h:#x} pid={pid}")
        })
        .collect();
    if list.is_empty() {
        "không có".into()
    } else {
        list.join("; ")
    }
}

/// Ghi lỗi panic vào roblox-hub-crash.log cạnh file chạy (app không có cửa sổ console nên không thấy lỗi).
fn install_crash_log() {
    std::panic::set_hook(Box::new(|info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let text = format!("{info}\n{bt}\n\n");
        if let Ok(p) = std::env::current_exe() {
            use std::io::Write;
            let path = p.with_file_name("roblox-hub-crash.log");
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = f.write_all(text.as_bytes());
            }
        }
    }));
}

/// Lỗi sập kiểu 0xc0000005 không phải panic: ghi mã lỗi, module và ngăn xếp vào roblox-hub-crash.log.
/// Chỉ ghi địa chỉ và tên hàm, không ghi dữ liệu nên không lộ cookie hay vé.
fn install_native_crash_log() {
    #[repr(C)]
    struct Record {
        code: u32,
        flags: u32,
        next: *const c_void,
        address: *const c_void,
    }
    #[repr(C)]
    struct Pointers {
        record: *const Record,
        context: *const c_void,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(
            filter: Option<unsafe extern "system" fn(*const Pointers) -> i32>,
        ) -> *const c_void;
        fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
    }
    unsafe extern "system" fn filter(info: *const Pointers) -> i32 {
        let record = unsafe { &*(*info).record };
        let mut module = std::ptr::null_mut();
        let mut name = [0u16; 260];
        // 0x4 = tìm module theo địa chỉ, 0x2 = không tăng số tham chiếu.
        let len = unsafe {
            if GetModuleHandleExW(0x4 | 0x2, record.address, &mut module) != 0 {
                GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32)
            } else {
                0
            }
        };
        let text = format!(
            "SẬP: mã {:#010x} tại {:p}, module {} (+{:#x})",
            record.code,
            record.address,
            String::from_utf16_lossy(&name[..len as usize]),
            (record.address as usize).wrapping_sub(module as usize),
        );
        log_event(&text);
        if let Ok(p) = std::env::current_exe() {
            use std::io::Write;
            let path = p.with_file_name("roblox-hub-crash.log");
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = writeln!(f, "{text}");
                let _ = writeln!(f, "{}\n", std::backtrace::Backtrace::force_capture());
            }
        }
        0 // Để Windows xử lý tiếp như cũ.
    }
    unsafe {
        SetUnhandledExceptionFilter(Some(filter));
    }
}

fn main() {
    // Đặt trước mọi hộp thoại, kể cả hộp báo lúc khởi động.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    install_crash_log();
    install_native_crash_log();
    if !single::claim() {
        return;
    }
    log_event("Hub khởi động");
    // Hook chuột chạy trên tiến trình này: ưu tiên cao để không bị 5-9 cửa sổ Roblox làm trễ.
    unsafe {
        use windows::Win32::System::Threading::{
            GetCurrentProcess, HIGH_PRIORITY_CLASS, SetPriorityClass,
        };
        let _ = SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
    }
    do_lag::khoi_dong_giam_sat();
    roblox_watch::start();
    // Mặc định KHÔNG giữ khóa: launcher hỗ trợ nhiều cửa sổ tự lo việc này.
    // Bật bằng nút "Khóa" trên hub (được nhớ trong roblox-hub.ini).
    let already_existed = match set_lock(ini_get("giu_khoa").as_deref() == Some("1")) {
        Ok(existed) => existed,
        Err(e) => {
            let body = wide_z(&format!("Không giữ được ROBLOX_singletonMutex:\n{e}"));
            unsafe {
                msgbox::show(
                    HWND::default(),
                    PCWSTR(body.as_ptr()),
                    w!("RobloxHub"),
                    MB_OK | MB_ICONERROR,
                );
            }
            false
        }
    };
    ALREADY_EXISTED.set(already_existed);
    if already_existed {
        log_event("CẢNH BÁO: ROBLOX_singletonMutex đã tồn tại, Roblox đang chạy trước hub");
        let body = wide_z(
            "Đã có Roblox chạy trước hub (kể cả ở khay hệ thống, cạnh đồng hồ).\n\n\
             Hub không giữ được khóa nên cửa sổ Roblox mở thêm sẽ tự đóng.\n\n\
             Cách sửa: chuột phải biểu tượng Roblox ở khay và chọn thoát, hoặc kết thúc \
             RobloxPlayerBeta.exe trong Task Manager. Sau đó mở lại hub trước khi mở Roblox.",
        );
        unsafe {
            msgbox::show(
                HWND::default(),
                PCWSTR(body.as_ptr()),
                w!("Roblox Hub"),
                MB_OK | windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
            );
        }
    }

    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();

        let slot_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(slot_proc),
            hInstance: instance.into(),
            hCursor: cursor,
            lpszClassName: w!("RobloxHubSlot"),
            ..Default::default()
        };
        RegisterClassExW(&slot_class);

        let cursor_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(cursor_proc),
            hInstance: instance.into(),
            lpszClassName: w!("RobloxHubCursor"),
            ..Default::default()
        };
        RegisterClassExW(&cursor_class);
    }
    gpui_vo::chay();
    LOCK.with(|l| l.borrow_mut().take());
}
