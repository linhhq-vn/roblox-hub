#![windows_subsystem = "windows"]
#![allow(dead_code, unused_imports)]

mod accounts;
mod audio;
mod panes;
mod shot;
mod notes;
mod perf;
mod single;
mod mutex_guard;
mod roblox_watch;
mod settings;
mod sidebar;
mod system_window;
mod tray;

use mutex_guard::RobloxMutexGuard;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::time::{Duration, Instant};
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
    HRGN, InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, RoundRect, SRCCOPY,
    ScreenToClient, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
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
use windows::Win32::UI::WindowsAndMessaging::{CS_DBLCLKS, WM_LBUTTONDBLCLK};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CWP_SKIPINVISIBLE, CWP_SKIPTRANSPARENT, CallNextHookEx,
    ChildWindowFromPointEx, GetForegroundWindow, GetSystemMetrics, HC_ACTION, HHOOK, HWND_TOP,
    KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT, PostMessageW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOSIZE, SetCursorPos, SetForegroundWindow,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateCursor, DI_NORMAL, DrawIconEx, GetIconInfo, HICON, ICONINFO, SM_CXCURSOR, SPI_SETCURSORS,
    SYSTEM_CURSOR_ID, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetSystemCursor, SystemParametersInfoW,
    ULW_ALPHA, UpdateLayeredWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GA_ROOT,
    GW_CHILD, GWL_EXSTYLE, GWL_STYLE, GWLP_HWNDPARENT, GWLP_USERDATA, GetAncestor, GetClassNameW,
    GetClientRect, GetCursorPos, GetMessageW, GetWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IDC_ARROW, IsChild, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    KillTimer, LoadCursorW, MB_ICONERROR, MB_OK, MSG, MessageBoxW, MoveWindow, PostQuitMessage,
    RegisterClassExW, SMTO_ABORTIFHUNG, SW_HIDE, SW_RESTORE, SW_SHOWMAXIMIZED, SW_SHOWNA,
    SW_SHOWNORMAL, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SendMessageTimeoutW, SetParent, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE, WM_ACTIVATEAPP,
    WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOVE, WM_PAINT, WM_PARENTNOTIFY, WM_RBUTTONDOWN,
    WM_SETFOCUS, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN,
    WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_EX_NOPARENTNOTIFY,
    WS_EX_STATICEDGE, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPEDWINDOW,
    WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE, WindowFromPoint,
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
// Chủ đề: 0 = theo hệ thống, 1 = sáng, 2 = tối. THEME_DARK là kết quả đã giải quyết.
thread_local! {
    static THEME_MODE: Cell<u8> = const { Cell::new(0) };
    static THEME_DARK: Cell<bool> = const { Cell::new(true) };
}
fn pal(dark: u32, light: u32, one: u32) -> COLORREF {
    let v = if THEME_MODE.get() == 3 {
        one
    } else if THEME_DARK.get() {
        dark
    } else {
        light
    };
    rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
/// Pha màu c lên nền bg theo phần trăm (thay cho rgba trong mẫu).
fn mix(c: COLORREF, bg: COLORREF, pct: u32) -> COLORREF {
    let f = |sh: u32| (((c.0 >> sh & 255) * pct + (bg.0 >> sh & 255) * (100 - pct)) / 100) << sh;
    COLORREF(f(0) | f(8) | f(16))
}
fn c_bg() -> COLORREF {
    pal(0x0c0d10, 0xf1f5f9, 0x1e222a)
}
fn c_panel() -> COLORREF {
    pal(0x14161b, 0xffffff, 0x21252b)
}
fn c_slot() -> COLORREF {
    pal(0x11141c, 0xf8fafc, 0x23272e)
}
fn c_border() -> COLORREF {
    pal(0x282c37, 0xe2e8f0, 0x181a1f)
}
fn c_soft() -> COLORREF {
    pal(0x323846, 0xcbd5e1, 0x3e4451)
}
fn c_text() -> COLORREF {
    pal(0xf3f4f6, 0x0f172a, 0xd7dae0)
}
fn c_muted() -> COLORREF {
    pal(0x6b7280, 0x64748b, 0x7f848e)
}
fn c_btn() -> COLORREF {
    pal(0x1b1e25, 0xf8fafc, 0x2c313a)
}
fn c_btn_down() -> COLORREF {
    pal(0x242832, 0xe2e8f0, 0x353b45)
}
fn c_accent() -> COLORREF {
    pal(0x3b82f6, 0x2563eb, 0x61afef)
}
fn c_green() -> COLORREF {
    pal(0x34d399, 0x059669, 0x98c379)
}
fn c_red() -> COLORREF {
    pal(0xf87171, 0xdc2626, 0xe06c75)
}
fn c_purple() -> COLORREF {
    pal(0xa855f7, 0x7c3aed, 0xc678dd)
}
fn c_on_accent() -> COLORREF {
    pal(0xffffff, 0xffffff, 0x181a1f)
}
fn c_ring() -> COLORREF {
    pal(0x3b82f6, 0x2563eb, 0x61afef)
}
fn c_dis_bg() -> COLORREF {
    pal(0x0c0d10, 0xf1f5f9, 0x1e222a)
}
fn c_dis_text() -> COLORREF {
    pal(0x3f444f, 0xa8b2c0, 0x4b5263)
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

/// Tính lại chủ đề từ lựa chọn hiện tại. Trả về true nếu màu đã đổi.
fn resolve_theme() -> bool {
    let dark = match THEME_MODE.get() {
        1 => false,
        2 | 3 => true,
        _ => !system_is_light(),
    };
    let changed = THEME_DARK.get() != dark;
    THEME_DARK.set(dark);
    changed
}

fn theme_path() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("roblox-hub-theme.txt"))
}

fn load_theme() {
    if let Some(p) = theme_path() {
        if let Ok(t) = std::fs::read_to_string(p) {
            THEME_MODE.set(match t.trim() {
                "light" => 1,
                "dark" => 2,
                "onedark" => 3,
                _ => 0,
            });
        }
    }
    resolve_theme();
}

fn save_theme() {
    if let Some(p) = theme_path() {
        let t = match THEME_MODE.get() {
            1 => "light",
            2 => "dark",
            3 => "onedark",
            _ => "system",
        };
        let _ = std::fs::write(p, t);
    }
}

// ───────────────────────────── Cài đặt (roblox-hub.ini) ─────────────────────────────
fn ini_path() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("roblox-hub.ini"))
}

fn ini_get(key: &str) -> Option<String> {
    let text = std::fs::read_to_string(ini_path()?).ok()?;
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim().to_string())
}

/// Ghi một khóa vào roblox-hub.ini, giữ nguyên các dòng khác.
fn ini_set(key: &str, value: &str) {
    let Some(p) = ini_path() else {
        return;
    };
    let mut lines: Vec<String> = std::fs::read_to_string(&p)
        .unwrap_or_default()
        .lines()
        .filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != key))
        .map(String::from)
        .collect();
    lines.push(format!("{key}={value}"));
    let _ = std::fs::write(p, lines.join("\n") + "\n");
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
    unsafe {
        let on: i32 = THEME_DARK.get() as i32;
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

/// Đổi chủ đề và áp dụng ngay. Gọi ngoài with_state.
fn set_theme(hwnd: HWND, mode: u8) {
    THEME_MODE.set(mode);
    resolve_theme();
    save_theme();
    apply_titlebar(hwnd);
    with_state(layout);
    system_window::retheme();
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
    static LAST_FOCUS: Cell<isize> = const { Cell::new(0) };
    /// true khi cần hook chuột/phím (đang đồng bộ hoặc có cửa sổ thu nhỏ).
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static DRAG: Cell<isize> = const { Cell::new(0) };
    static BTN: Cell<u32> = const { Cell::new(0) };
    static LAST_HOVER: Cell<isize> = const { Cell::new(0) };
    static LAST_MOVE: Cell<Option<Instant>> = const { Cell::new(None) };
    static PRESSED: RefCell<[bool; 256]> = const { RefCell::new([false; 256]) };
    static HOOKS: Cell<(isize, isize)> = const { Cell::new((0, 0)) };
    static HOVER_ON: Cell<bool> = const { Cell::new(true) };
    static IN_NOTIFY: Cell<bool> = const { Cell::new(false) };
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
        for cell in [&FONT, &FONT_BOLD] {
            let old = cell.get();
            if old != 0 {
                let _ = DeleteObject(HFONT(old as *mut c_void));
            }
        }
        let height = -(((10 * dpi as i32) / 72) as f32 * FIT.get()).round() as i32;
        let mk = |weight: i32| {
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
        FONT.set(mk(400).0 as isize);
        FONT_BOLD.set(mk(600).0 as isize);
    }
}

fn paint_main(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let s = scale_of(hwnd);
        let bar_h = (56.0 * s) as i32;
        let status_h = (32.0 * s) as i32;

        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, rc.right.max(1), rc.bottom.max(1));
        let old = SelectObject(mem, bmp);

        fill(mem, &rc, c_bg());
        fill(
            mem,
            &RECT {
                left: 0,
                top: 0,
                right: rc.right,
                bottom: bar_h,
            },
            c_panel(),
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
            c_panel(),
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
        // Bỏ nút đầu (Thêm tài khoản) và nút cuối (Cài đặt): hai nút này đứng riêng.
        for (h, first) in btns.iter().skip(1).take(btns.len().saturating_sub(2)) {
            let mut wr = RECT::default();
            let _ = GetWindowRect(HWND(*h as *mut c_void), &mut wr);
            let mut a = POINT {
                x: wr.left,
                y: wr.top,
            };
            let _ = ScreenToClient(hwnd, &mut a);
            let p = (3.0 * s) as i32;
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
            round_box(mem, g, (14.0 * s) as i32, c_bg(), c_border());
        }
        // Khung bo góc quanh ô nhập ID game.
        let frame = system_window::game_frame();
        let ring = system_window::game_border();
        round_box(mem, &frame, (10.0 * s) as i32, c_btn(), ring);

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
        draw_text(
            mem,
            &right,
            &status_rc,
            c_muted(),
            false,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        let _ = BitBlt(hdc, 0, 0, rc.right, rc.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn button_label(st: &HubState, id: usize) -> String {
    match id {
        ID_LAUNCH => "+  Thêm tài khoản".into(),
        ID_AUTO => format!("Tự nhúng: {}", if st.auto_embed { "BẬT" } else { "TẮT" }),
        ID_RELEASE if can_reembed(st) => "Nhúng lại".into(),
        ID_RELEASE => "Trả tất cả ra".into(),
        ID_MODE => format!("Kiểu: {}", if st.dock_mode { "NEO" } else { "NHÚNG" }),
        ID_RES => match st.render {
            None => "Render: Theo ô".into(),
            Some((w, h)) => format!("Render: {w}×{h}"),
        },
        ID_HOVER => format!("Hover: {}", if st.hover { "BẬT" } else { "TẮT" }),
        ID_SOUND => format!("Âm theo ô: {}", if audio::enabled() { "BẬT" } else { "TẮT" }),
        ID_SYNC => format!("Đồng bộ: {}", if st.sync { "BẬT" } else { "TẮT" }),
        ID_VMOUSE => match st.vmouse {
            0 => "Chuột ảo: TẮT".into(),
            _ => "Chuột ảo: BẬT".into(),
        },
        ID_LOCK => format!("Khóa: {}", if st.lock { "BẬT" } else { "TẮT" }),
        ID_SETTINGS => "Cài đặt".into(),
        ID_ACCOUNTS => "Tài khoản".to_string(),
        ID_SYS => ">_".into(),
        ID_GRID_AUTO => "Auto".into(),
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
        let grid = (ID_GRID_AUTO..=1015).contains(&id);
        let toggle = [ID_AUTO, ID_HOVER, ID_SOUND, ID_VMOUSE, ID_LOCK, ID_RES].contains(&id);
        let parent = if id == ID_LAUNCH || id == ID_SETTINGS {
            c_panel()
        } else {
            c_bg()
        };
        let tint = |c: COLORREF| (mix(c, parent, 15), c, mix(c, parent, 35));
        let (mut bg, fg, mut border) = if blocked {
            (parent, c_dis_text(), parent)
        } else if id == ID_LAUNCH || (grid && on) {
            (c_accent(), c_on_accent(), c_accent())
        } else if grid {
            (parent, c_text(), parent)
        } else if toggle && on {
            tint(if id == ID_LOCK {
                c_red()
            } else if id == ID_RES {
                c_accent()
            } else {
                c_green()
            })
        } else {
            (c_btn(), if toggle { c_muted() } else { c_text() }, c_btn())
        };
        if pressed && !blocked {
            bg = mix(fg, bg, 12);
        }
        if dis.itemState.0 & 0x0010 != 0 && !blocked {
            border = c_ring();
        }
        fill(dis.hDC, &dis.rcItem, parent);
        let s = scale_of(dis.hwndItem);
        let r = dis.rcItem;
        round_box(dis.hDC, &r, (10.0 * s) as i32, bg, border);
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
            round_box(dis.hDC, &dot, d, fg, fg);
            text_rc.left = dot.right;
        }
        if id == ID_SETTINGS {
            let left = r.left + (10.0 * s) as i32;
            let right = left + (20.0 * s) as i32;
            settings::icon(dis.hDC, "\u{E713}", RECT { left, right, ..r }, fg, (15.0 * s) as i32);
            text_rc.left = right;
        }
        draw_text(
            dis.hDC,
            &label,
            &text_rc,
            fg,
            true,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if blocked {
            let (cx, cy, h) = (
                (r.left + r.right) / 2,
                (r.top + r.bottom) / 2,
                (12.0 * s) as i32,
            );
            fill(
                dis.hDC,
                &RECT {
                    left: cx - h,
                    top: cy,
                    right: cx + h,
                    bottom: cy + 1,
                },
                fg,
            );
        }
    }
}

fn round_box(hdc: HDC, r: &RECT, radius: i32, bg: COLORREF, border: COLORREF) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, border);
        let brush = CreateSolidBrush(bg);
        let op = SelectObject(hdc, pen);
        let ob = SelectObject(hdc, brush);
        let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        let _ = DeleteObject(pen);
        let _ = DeleteObject(brush);
    }
}

fn header_h(slot: HWND) -> i32 {
    (30.0 * scale_of(slot)) as i32
}

/// Vùng dành cho Roblox trong ô (toạ độ màn hình), nằm dưới thanh tiêu đề của ô.
fn content_rect(slot: HWND, r: &mut RECT) -> bool {
    unsafe {
        if GetWindowRect(slot, r).is_err() {
            return false;
        }
    }
    r.top += header_h(slot);
    true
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

/// Bấm ↻: chọn cửa sổ; bấm lại chính nó: hủy; bấm ↻ ở ô khác: hai cửa sổ đổi chỗ.
fn swap_click(slot: HWND) {
    with_state(|st| {
        let idx = unsafe { GetWindowLongPtrW(slot, GWLP_USERDATA) } as usize;
        let Some(to) = st.embedded.iter().position(|e| e.slot == idx) else {
            return;
        };
        let source = SWAP_FROM.get();
        match st.embedded.iter().position(|e| e.hwnd == source) {
            None => {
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
                // Kiểu NHÚNG thật thì phải chuyển cửa sổ con sang ô mới.
                for e in [&st.embedded[from], &st.embedded[to]] {
                    if !e.docked && e.scaled.is_none() {
                        let parent = st.slots[e.slot];
                        let mut rc = RECT::default();
                        unsafe {
                            let _ = SetParent(hwnd_of(e.hwnd), parent);
                            let _ = GetClientRect(parent, &mut rc);
                            let _ = SetWindowPos(
                                hwnd_of(e.hwnd),
                                HWND::default(),
                                0,
                                0,
                                rc.right,
                                rc.bottom,
                                SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                            );
                        }
                    }
                }
                remember_order(st);
                st.status = format!("Đã đổi Slot {:02} và Slot {:02}", other + 1, idx + 1);
            }
        }
        layout(st);
    });
}

/// Hai nút ở góc phải thanh tiêu đề ô: (Tách, ✕).
fn header_buttons(slot: HWND, width: i32) -> (RECT, RECT) {
    let s = scale_of(slot);
    let px = |v: f32| (v * s) as i32;
    let close = RECT {
        left: width - px(34.0),
        top: px(5.0),
        right: width - px(8.0),
        bottom: px(25.0),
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

/// Tắt mọi tiến trình Roblox đang chạy (mục trong menu khay).
fn kill_all_roblox() {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    let mut closed = 0;
    for pid in roblox_watch::roblox_pids().unwrap_or_default() {
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
                continue;
            };
            if TerminateProcess(process, 0).is_ok() {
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
        let ok = TerminateProcess(process, 0).is_ok();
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
    if !FAKE_ACTIVATE || !active || IN_NOTIFY.get() {
        return;
    }
    // Roblox phản hồi lại WM_ACTIVATE cho hub -> hub lại gửi -> vòng lặp vô tận. Chặn tái nhập.
    IN_NOTIFY.set(true);
    let tid = unsafe { GetCurrentThreadId() } as isize;
    send_timeout(child, WM_ACTIVATEAPP, active as usize, tid);
    send_timeout(child, WM_ACTIVATE, active as usize, 0);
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

fn set_hand_cursor() {
    use windows::Win32::UI::WindowsAndMessaging::IDC_HAND;
    unsafe {
        if let Ok(c) = LoadCursorW(None, IDC_HAND) {
            SetCursor(c);
        }
    }
}

unsafe extern "system" fn slot_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                fill(hdc, &rc, c_slot());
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
                    if target {
                        let glow = mix(c_accent(), c_panel(), 30);
                        fill(hdc, &head, glow);
                        let edge = px(3.0);
                        for r in [
                            RECT { bottom: edge, ..rc },
                            RECT {
                                top: rc.bottom - edge,
                                ..rc
                            },
                            RECT { right: edge, ..rc },
                            RECT {
                                left: rc.right - edge,
                                ..rc
                            },
                        ] {
                            fill(hdc, &r, c_accent());
                        }
                    } else {
                        fill(hdc, &head, c_panel());
                    }
                    let badge = RECT {
                        left: px(8.0),
                        top: px(6.0),
                        right: px(70.0),
                        bottom: h - px(6.0),
                    };
                    let tint = mix(c_accent(), c_panel(), 15);
                    round_box(hdc, &badge, px(8.0), tint, tint);
                    let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
                    draw_text(
                        hdc,
                        &format!("SLOT {:02}", idx + 1),
                        &badge,
                        c_accent(),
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
                    let title = RECT {
                        left: badge.right + px(8.0),
                        right: shot.left - px(6.0),
                        ..head
                    };
                    let label = ACCOUNT_PIDS.with(|m| match m.borrow().get(&pid) {
                        Some(name) => name.clone(),
                        None => roblox_watch::seen(pid)
                            .map_or_else(|| format!("Roblox • PID {pid}"), |s| s.name),
                    });
                    if let Some(usage) = perf::usage(pid) {
                        // Đo bề rộng tên để đặt icon RAM ngay sau nó.
                        let mut size = windows::Win32::Foundation::SIZE::default();
                        let old = SelectObject(hdc, HFONT(FONT_BOLD.get() as *mut c_void));
                        let _ = windows::Win32::Graphics::Gdi::GetTextExtentPoint32W(
                            hdc,
                            &wide(&single::mask(&label)),
                            &mut size,
                        );
                        SelectObject(hdc, old);
                        let x = title.left + size.cx + px(12.0);
                        perf::ram_icon(hdc, x, (title.top + title.bottom) / 2, scale_of(hwnd));
                        let at = RECT {
                            left: x + px(22.0),
                            ..title
                        };
                        draw_text(hdc, &usage, &at, c_text(), false, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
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
                    let swap = swap_button(hwnd, rc.right);
                    let (bg, fg) = if target {
                        (c_accent(), c_on_accent())
                    } else if mine {
                        (c_btn_down(), c_accent())
                    } else {
                        (c_btn(), c_text())
                    };
                    round_box(hdc, &swap, px(8.0), bg, c_soft());
                    draw_text(hdc, "↻", &swap, fg, true, center);
                    let (pop, close) = header_buttons(hwnd, rc.right);
                    for (r, label) in [(shot, "Chụp"), (pop, "Tách"), (close, "✕")] {
                        round_box(hdc, &r, px(8.0), c_btn(), c_soft());
                        draw_text(hdc, label, &r, c_text(), false, center);
                    }
                }
                if slot_child(hwnd).is_none() && !slot_in_use(hwnd) {
                    let s = scale_of(hwnd);
                    let pen = CreatePen(windows::Win32::Graphics::Gdi::PS_DASH, 1, c_soft());
                    let brush = CreateSolidBrush(c_panel());
                    let op = SelectObject(hdc, pen);
                    let ob = SelectObject(hdc, brush);
                    let r = (12.0 * s) as i32;
                    let _ = RoundRect(hdc, 0, 0, rc.right, rc.bottom, r, r);
                    SelectObject(hdc, ob);
                    SelectObject(hdc, op);
                    let _ = DeleteObject(pen);
                    let _ = DeleteObject(brush);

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
                        let _ =
                            RoundRect(hdc, cx - d / 2, cy - d / 2, cx + d / 2, cy + d / 2, d, d);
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
                        "Trống · mở Roblox sẽ tự nhúng vào đây",
                        &bot,
                        c_muted(),
                        false,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_SIZE => {
                let _ = InvalidateRect(hwnd, None, true);
                if let Some(child) = slot_child(hwnd) {
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let _ = SetWindowPos(
                        child,
                        HWND::default(),
                        0,
                        0,
                        rc.right,
                        rc.bottom,
                        SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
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
                    } else if msg == WM_LBUTTONDBLCLK && y >= 0 && y < header_h(hwnd) {
                        panes::toggle(hwnd);
                    }
                }
                LRESULT(0)
            }
            // Rê vào nút "Tách" / "✕" thì hiện bàn tay.
            WM_SETCURSOR => {
                let mut p = POINT::default();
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
        st.slots.push(create_slot(st.main, i));
    }
}

fn layout(st: &mut HubState) {
    unsafe {
        let hwnd = st.main;
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let s = scale_of(hwnd);
        let px = |v: i32| (v as f32 * s).round() as i32;
        let bar_h = px(56);
        let status_h = px(32);
        let m = px(12);
        let gap = px(12);

        // Hàng nút: tổng bề rộng cần có (chưa thu nhỏ), rồi co cho vừa cửa sổ.
        let need: i32 = 24
            + 228
            + st.buttons
                .iter()
                .map(|b| b.w + 4 + if b.gap_before { 14 } else { 0 })
                .sum::<i32>();
        let fit = (rc.right as f32 / (need as f32 * s)).clamp(0.55, 1.0);
        if (fit - FIT.get()).abs() > 0.005 {
            FIT.set(fit);
            make_fonts((s * 96.0).round() as u32);
            system_window::refont();
        }
        let bx = |v: i32| (v as f32 * s * fit).floor() as i32;
        let by = px(11);
        let bh = bar_h - 2 * by - 1;
        let mut x = m;
        let right: i32 = st
            .buttons
            .iter()
            .skip_while(|b| b.gap_before == false || b.w != 60)
            .map(|b| bx(b.w) + bx(if b.gap_before { 18 } else { 4 }))
            .sum();
        for (n, b) in st.buttons.iter().enumerate() {
            if b.gap_before {
                x += bx(14);
                if b.w == 60 {
                    x = x.max(rc.right - m - right + bx(14));
                }
            }
            let wpx = bx(b.w);
            let _ = MoveWindow(b.hwnd, x, by, wpx, bh, true);
            x += wpx + bx(4);
            if n == 0 {
                // Ô ID game nằm ngay sau nút Mở Roblox.
                system_window::place_game_box(x + bx(4), by, bx(220), bh);
                x += bx(228);
            }
        }

        // Lưới slot
        let needed = st.embedded.iter().map(|e| e.slot + 1).max().unwrap_or(0);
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
        for (i, slot) in st.slots.iter().enumerate() {
            if let Some(m_slot) = maxed {
                if i == m_slot {
                    let _ = MoveWindow(*slot, m, bar_h + m, area_w, area_h, true);
                    let _ = ShowWindow(*slot, SW_SHOWNA);
                    let _ = InvalidateRect(*slot, None, true);
                } else {
                    let _ = ShowWindow(*slot, SW_HIDE);
                }
            } else if (i as i32) < cols * rows {
                let c = i as i32 % cols;
                let r = i as i32 / cols;
                // 3 cửa sổ trong lưới 2×2: xếp tam giác ngược (2 trên, 1 giữa dưới).
                let tri = cols == 2 && rows == 2 && needed == 3;
                // 2 cửa sổ trong lưới 2×2: cùng cỡ ô, nằm giữa theo chiều dọc.
                let duo = cols == 2 && rows == 2 && needed == 2;
                if (tri && i == 3) || (duo && i >= 2) {
                    let _ = ShowWindow(*slot, SW_HIDE);
                    continue;
                }
                let wide = cols == 2 && rows == 1 && st.render.is_some();
                let slot_h = if wide {
                    slot_h.min(slot_w * 9 / 16 + px(30))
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
                let _ = MoveWindow(*slot, sx, sy, slot_w, slot_h, true);
                let _ = ShowWindow(*slot, SW_SHOWNA);
                let _ = InvalidateRect(*slot, None, true);
            } else {
                let _ = ShowWindow(*slot, SW_HIDE);
            }
        }
        let _ = InvalidateRect(hwnd, None, false);
        settings::repaint();
        for b in &st.buttons {
            let _ = InvalidateRect(b.hwnd, None, false);
        }
    }
    ACTIVE.set(st.sync || st.embedded.iter().any(|e| e.scaled.is_some()));
    reposition_docked(st);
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
    let mut ctx: (u32, Vec<isize>) = (own_pid, Vec::new());
    unsafe {
        let _ = EnumWindows(Some(enum_roblox), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.1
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
    let Some(p) = order_file().filter(|p| p.exists()) else {
        return;
    };
    if roblox_watch::roblox_pids().is_some_and(|pids| pids.is_empty()) {
        let _ = std::fs::remove_file(p);
    }
}

/// Ô cũ của cửa sổ này; chưa có thì lấy ô trống không phải chỗ của cửa sổ đang chạy khác.
fn pick_slot(st: &HubState, raw: isize) -> Option<usize> {
    let key = window_key(raw);
    let order = load_order();
    let free = |i: usize| !st.embedded.iter().any(|e| e.slot == i);
    if let Some(&(_, s)) = order.iter().find(|(k, _)| *k == key) {
        if s < MAX_SLOTS && free(s) {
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
        .collect();
    (0..MAX_SLOTS)
        .find(|&i| free(i) && !reserved.contains(&i))
        .or_else(|| (0..MAX_SLOTS).find(|&i| free(i)))
}

fn embed(st: &mut HubState, raw: isize) -> bool {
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
        let old_style = GetWindowLongPtrW(h, GWL_STYLE);
        let old_ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let mut old_rect = RECT::default();
        let _ = GetWindowRect(h, &mut old_rect);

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
                ex |= WS_EX_TOOLWINDOW.0;
            }
            let _ = SetWindowLongPtrW(h, GWL_EXSTYLE, ex as isize);
            if st.vmouse == 0 {
                let _ = SetWindowLongPtrW(h, GWLP_HWNDPARENT, st.main.0 as isize);
            }
            let off_x = GetSystemMetrics(SM_XVIRTUALSCREEN) - (rw + 64);
            let _ = SetWindowPos(
                h,
                HWND::default(),
                off_x,
                0,
                rw,
                rh,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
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

        let mut rc = RECT::default();
        let _ = GetClientRect(slot_hwnd, &mut rc);
        let _ = SetWindowPos(
            h,
            HWND::default(),
            0,
            0,
            rc.right.max(160),
            rc.bottom.max(90),
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
        );
        let _ = InvalidateRect(slot_hwnd, None, true);
    }
    st.status = format!("Đã nhúng Roblox vào Slot {:02}", slot + 1);
    true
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
        let _ = SetWindowPos(
            h,
            HWND::default(),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            flags,
        );
    }
}

fn reposition_docked(st: &mut HubState) {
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
    unsafe {
        let h = hwnd_of(e.hwnd);
        if !IsWindow(h).as_bool() {
            return;
        }
        if e.thumb != 0 {
            let _ = DwmUnregisterThumbnail(e.thumb);
        }
        let _ = SetWindowRgn(h, HRGN::default(), false);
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
    }
}

fn release_all(st: &mut HubState) {
    vm_reset();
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
    static DELAY: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();
    *DELAY.get_or_init(|| {
        let secs = ini_get("cho_nhung").and_then(|v| v.parse::<u64>().ok());
        Duration::from_secs(secs.unwrap_or(0))
    })
}

fn window_brief(raw: isize) -> String {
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

    if st.auto_embed {
        let found: Vec<isize> = find_roblox_windows(st.own_pid)
            .into_iter()
            .filter(|h| !st.embedded.iter().any(|e| e.hwnd == *h))
            .filter(|h| !DETACHED.with(|d| d.borrow().contains(h)))
            .collect();
        let prev = std::mem::take(&mut st.seen);
        let found_ids = found.clone();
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
            if prev.contains(&h) && age >= embed_delay() && embed(st, h) {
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

    if changed {
        layout(st);
    } else {
        reposition_docked(st);
    }
}

/// Hỏi vòng 30ms: nếu đang giữ chuột và con trỏ nằm trên một cửa sổ Roblox đã nhúng
/// (kể cả control con bên trong nó) thì chuyển focus bàn phím sang cửa sổ đó.
fn poll_focus() {
    if ZOOM.get() != 0 {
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
        let attached =
            fg_tid != 0 && fg_tid != cur && AttachThreadInput(cur, fg_tid, true).as_bool();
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

/// Mỗi 30ms: con trỏ vào ô nào thì ô đó (cửa sổ Roblox thật) nhận phím; ra khỏi ô thì hub nhận.
/// Con trỏ ra ngoài hub (sang app khác) thì không đụng vào focus.
fn poll_hover() {
    // Đang Alt+Tab, đang ở app khác, hoặc con trỏ đang lướt qua khe giữa hai ô: không đụng focus.
    if ZOOM.get() != 0
        || accounts::login_open()
        || notes::is_open()
        || settings::is_open()
        || VM_GAP.get().is_some()
        || vm_suspended()
        || foreground_is_foreign()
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
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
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
// Cửa sổ Roblox thật (1920×1080) được đặt trên màn hình, nằm dưới hub. Khi chuột vào một ô,
// hub nuốt chuyển động chuột thật, tự theo dõi vị trí "ảo" trong ô, vẽ con trỏ giả,
// và đặt con trỏ thật vào đúng điểm tương ứng trên cửa sổ Roblox.
const KEY_COLOR: COLORREF = rgb(255, 0, 255);

thread_local! {
    static VM_MODE: Cell<u8> = const { Cell::new(0) };
    static VM_LOCK_T: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
    static VM_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static VM_POS: Cell<(f64, f64)> = const { Cell::new((0.0, 0.0)) };
    static VM_SYS: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static VM_WIN: Cell<isize> = const { Cell::new(0) };
    static VM_BUSY: Cell<bool> = const { Cell::new(false) };
    static VM_FAKE: Cell<isize> = const { Cell::new(0) };
    static VM_MAIN: Cell<isize> = const { Cell::new(0) };
    /// DC chứa hình con trỏ của người dùng (đã dựng sẵn, có alpha). 0 = không dựng được.
    static VM_DC: Cell<isize> = const { Cell::new(0) };
    static VM_HOT: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static VM_CSIZE: Cell<i32> = const { Cell::new(32) };
    static VM_BLANK: Cell<bool> = const { Cell::new(false) };
    static VM_AWAY: Cell<bool> = const { Cell::new(false) };
    static VM_ATT_TID: Cell<u32> = const { Cell::new(0) };
    static VM_ATT_N: Cell<i32> = const { Cell::new(0) };
}

thread_local! {
    /// Con trỏ vừa rời ô, đang ở khe giữa hai ô: con trỏ thật vẫn ẩn thêm một lúc.
    static VM_GAP: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Lần cuối thấy game kéo chuột về giữa cửa sổ (Shift lock).
    static VM_PINNED: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Vừa bấm Alt+Tab hoặc phím Windows: hub nhường chuột và focus.
    static VM_SUSPEND: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Ở khe lâu hơn mức này thì trả con trỏ thật (để bấm nút của hub).
const GAP_MS: u64 = 150;
/// Game ngừng kéo chuột về giữa lâu hơn mức này là đã tắt Shift lock.
const UNPIN_MS: u64 = 200;
/// Sau khi bấm Shift, các mốc hub xê con trỏ để thử xem game còn kéo về không.
const PROBE_MS: [u64; 2] = [60, 320];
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

/// Con trỏ thật đang ở giữa cửa sổ Roblox trong khi hub đã đặt nó ở chỗ khác: game tự kéo về.
fn game_recentered() -> bool {
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    let h = hwnd_of(VM_WIN.get());
    let mut rc = RECT::default();
    let mut now = POINT::default();
    let mut mid = POINT::default();
    unsafe {
        if GetClientRect(h, &mut rc).is_err() || GetCursorPos(&mut now).is_err() {
            return false;
        }
        mid.x = rc.right / 2;
        mid.y = rc.bottom / 2;
        if !ClientToScreen(h, &mut mid).as_bool() {
            return false;
        }
    }
    let (sx, sy) = VM_SYS.get();
    (now.x - mid.x).abs() <= 2
        && (now.y - mid.y).abs() <= 2
        && ((sx - mid.x).abs() > 8 || (sy - mid.y).abs() > 8)
}

thread_local! {
    /// (lúc bấm Shift khi đang khóa chuột, số lần đã thử).
    static VM_PROBE: Cell<Option<(Instant, usize)>> = const { Cell::new(None) };
}

/// Chuột đứng yên thì con trỏ nằm giữa cửa sổ dù game đã thả hay chưa. Xê nó vài điểm:
/// còn khóa thì game kéo về ngay, đã thả thì nó nằm yên và vm_update_pin nhận ra.
fn vm_probe_pin() {
    let Some((t, n)) = VM_PROBE.get() else {
        return;
    };
    if VM_PINNED.get().is_none() || n >= PROBE_MS.len() {
        VM_PROBE.set(None);
        return;
    }
    if t.elapsed() < Duration::from_millis(PROBE_MS[n]) {
        return;
    }
    VM_PROBE.set(Some((t, n + 1)));
    let mut p = POINT::default();
    unsafe {
        if GetCursorPos(&mut p).is_ok() {
            VM_BUSY.set(true);
            let _ = SetCursorPos(p.x + 6, p.y);
            VM_BUSY.set(false);
        }
    }
}

/// Game vừa thả chuột: đặt con trỏ giả đúng chỗ con trỏ thật đang đứng (thường là giữa ô).
fn vm_sync_to_real() {
    let win = VM_WIN.get();
    let info = with_state_ref(|st| {
        st.embedded
            .iter()
            .find(|e| e.hwnd == win)
            .and_then(|e| display_rect(st, e).map(|r| (r, real_size(e))))
    })
    .flatten();
    let mut p = POINT::default();
    let Some((r, (rw, rh))) = info else {
        return;
    };
    if unsafe { GetCursorPos(&mut p) }.is_err() {
        return;
    }
    let (ox, oy) = stage_origin();
    let fx = ((p.x - ox) as f64 / rw.max(1) as f64).clamp(0.0, 0.999);
    let fy = ((p.y - oy) as f64 / rh.max(1) as f64).clamp(0.0, 0.999);
    VM_POS.set((
        r.left as f64 + fx * (r.right - r.left) as f64,
        r.top as f64 + fy * (r.bottom - r.top) as f64,
    ));
    VM_SYS.set((p.x, p.y));
}

/// Trả về true khi game đang khóa chuột: hub không được đặt lại vị trí con trỏ.
fn vm_update_pin() -> bool {
    let was = VM_PINNED.get();
    if game_recentered() {
        if was.is_none() {
            vm_show_lock();
        }
        VM_PINNED.set(Some(Instant::now()));
        return true;
    }
    let Some(t) = was else {
        return false;
    };
    if t.elapsed() < Duration::from_millis(UNPIN_MS) {
        return true;
    }
    VM_PINNED.set(None);
    VM_PROBE.set(None);
    vm_arrow_shape();
    vm_sync_to_real();
    let (x, y) = VM_POS.get();
    vm_fake_show(x as i32, y as i32);
    false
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

/// Đưa cửa sổ Roblox thật lên "sân khấu" (góc trên trái màn hình, nằm dưới hub) hoặc đỗ lại ngoài màn hình.
fn vm_place(raw: isize, on: bool) {
    let park =
        with_state_ref(|st| st.embedded.iter().find(|e| e.hwnd == raw).map(|e| e.park_x)).flatten();
    let Some(park_x) = park else {
        return;
    };
    let (x, y) = if on { stage_origin() } else { (park_x, 0) };
    unsafe {
        let _ = SetWindowPos(
            hwnd_of(raw),
            HWND::default(),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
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

/// Đổi hình con trỏ giả theo con trỏ Roblox đang đặt. Trả về true nếu hình đã đổi.
fn vm_pick_cursor() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{CURSORINFO, GetCursorInfo};
    let mut info = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetCursorInfo(&mut info) }.is_err() || info.hCursor.is_invalid() {
        return false;
    }
    let handle = info.hCursor.0 as isize;
    // Chỉ dùng hình trong bộ con trỏ của người dùng. Handle lạ là con trỏ riêng của Roblox
    // (mũi tên trắng mặc định) thì thay bằng mũi tên của người dùng.
    // Con trỏ "đang chờ" (32514) và "đang khởi chạy" (32650) cũng thay bằng mũi tên:
    // nhiều Roblox chạy nặng làm Windows báo bận liên tục.
    let busy = [32514usize, 32650].iter().any(|&id| {
        unsafe { LoadCursorW(None, PCWSTR(id as *const u16)) }.is_ok_and(|c| c.0 as isize == handle)
    });
    let handle = if !busy && CURSORS.with(|c| c.borrow().contains_key(&handle)) {
        handle
    } else {
        match unsafe { LoadCursorW(None, PCWSTR(32512usize as *const u16)) } {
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

/// Ẩn con trỏ thật của Windows (thay mọi con trỏ hệ thống bằng con trỏ trong suốt).
fn vm_blank_cursors() {
    if VM_BLANK.get() {
        return;
    }
    VM_BLANK.set(true);
    if let Some(p) = cursor_marker() {
        let _ = std::fs::write(p, "1");
    }
    unsafe {
        let and = [0xFFu8; 128];
        let xor = [0u8; 128];
        let inst = GetModuleHandleW(None).unwrap_or_default();
        for id in SYSTEM_CURSORS {
            if let Ok(c) = CreateCursor(
                inst,
                0,
                0,
                32,
                32,
                and.as_ptr() as *const c_void,
                xor.as_ptr() as *const c_void,
            ) {
                let _ = SetSystemCursor(c, SYSTEM_CURSOR_ID(id));
            }
        }
    }
}

/// Nối hàng đợi chuột/phím của hub với luồng của cửa sổ Roblox rồi ẩn con trỏ ở đó,
/// để con trỏ thật vô hình kể cả khi Roblox tự đặt hình con trỏ riêng.
fn vm_attach_hide(win: isize) {
    if VM_ATT_TID.get() != 0 || win == 0 {
        return;
    }
    unsafe {
        let tid = GetWindowThreadProcessId(hwnd_of(win), None);
        let cur = GetCurrentThreadId();
        if tid == 0 || tid == cur {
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

/// Trả lại bộ con trỏ gốc của người dùng.
/// File đánh dấu: còn file này nghĩa là hub đã ẩn con trỏ mà chưa kịp trả lại.
fn cursor_marker() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("roblox-hub.cursor"))
}

fn vm_restore_cursors() {
    vm_arrow_shape();
    VM_GAP.set(None);
    VM_PINNED.set(None);
    vm_detach_show();
    if !VM_BLANK.get() {
        return;
    }
    VM_BLANK.set(false);
    vm_reload_cursors();
    if let Some(p) = cursor_marker() {
        let _ = std::fs::remove_file(p);
    }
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

/// Đang ở app khác (Alt+Tab, taskbar...) thì hub phải nhường: bỏ topmost, đỗ cửa sổ Roblox lại.
fn foreground_is_foreign() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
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
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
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
    vm_drag_clip(false);
    VM_ACTIVE.set(false);
    VM_WIN.set(0);
    vm_click_through(false);
    vm_fake_hide();
    vm_restore_cursors();
    VM_AWAY.set(false);
}

/// Hub luôn nằm trên cùng khi dùng chuột ảo, để cửa sổ Roblox thật (đang nằm dưới) không lộ ra.
fn apply_topmost(st: &HubState) {
    let on = st.vmouse > 0 && st.render.is_some();
    VM_MODE.set(if on { st.vmouse } else { 0 });
    vm_reset();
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

/// Mỗi 30ms: ô nào đang ở dưới con trỏ thì cửa sổ Roblox của ô đó lên sân khấu, các ô khác đỗ ngoài màn hình.
fn poll_stage() {
    if VM_MODE.get() == 0 {
        return;
    }
    let away = vm_suspended() || foreground_is_foreign() || accounts::login_open()
        || notes::is_open()
        || settings::is_open();
    if away && !VM_AWAY.get() {
        let w = VM_WIN.get();
        if w != 0 {
            vm_place(w, false);
        }
        vm_reset();
        VM_AWAY.set(true);
        set_hub_topmost(false);
        return;
    }
    if !away && VM_AWAY.get() {
        VM_AWAY.set(false);
        set_hub_topmost(true);
    }
    if VM_GAP
        .get()
        .is_some_and(|t| t.elapsed() >= Duration::from_millis(GAP_MS))
    {
        vm_fake_hide();
        vm_restore_cursors();
    }
    if VM_AWAY.get() || VM_ACTIVE.get() {
        if VM_ACTIVE.get() {
            vm_probe_pin();
        }
        if VM_ACTIVE.get() && vm_update_pin() {
            return;
        }
        // Roblox đổi hình con trỏ sau khi nhận chuột, nên kiểm tra lại cả khi chuột đứng yên.
        if VM_ACTIVE.get() && vm_pick_cursor() {
            let (x, y) = VM_POS.get();
            vm_fake_show(x as i32, y as i32);
        }
        return;
    }
    let mut pos = POINT::default();
    unsafe {
        if GetCursorPos(&mut pos).is_err() {
            return;
        }
    }
    let target = with_state_ref(|st| unsafe {
        if IsIconic(st.main).as_bool() {
            return 0;
        }
        st.embedded
            .iter()
            .find(|e| e.scaled.is_some() && display_rect(st, e).is_some_and(|r| point_in(&r, pos)))
            .map(|e| e.hwnd)
            .unwrap_or(0)
    })
    .unwrap_or(VM_WIN.get());
    let cur = VM_WIN.get();
    if target == cur {
        return;
    }
    if cur != 0 {
        vm_place(cur, false);
    }
    if target != 0 {
        vm_place(target, true);
    }
    VM_WIN.set(target);
}

thread_local! {
    /// Hub đang tự giới hạn con trỏ (trong lúc giữ chuột phải).
    static VM_CLIPPED: Cell<bool> = const { Cell::new(false) };
}

/// Giữ chuột phải: nhốt con trỏ thật trong cửa sổ Roblox để không văng ra ngoài.
/// Hook chạy trước khi Roblox nhận nút bấm, nên nếu Roblox tự khóa chuột thì lệnh của nó được ưu tiên.
fn vm_drag_clip(on: bool) {
    use windows::Win32::UI::WindowsAndMessaging::ClipCursor;
    if !on {
        if VM_CLIPPED.replace(false) {
            unsafe {
                let _ = ClipCursor(None);
            }
        }
        return;
    }
    if !VM_ACTIVE.get() {
        return;
    }
    let win = VM_WIN.get();
    let Some((rw, rh)) =
        with_state_ref(|st| st.embedded.iter().find(|e| e.hwnd == win).map(real_size)).flatten()
    else {
        return;
    };
    let (ox, oy) = stage_origin();
    let rc = RECT {
        left: ox,
        top: oy,
        right: ox + rw,
        bottom: oy + rh,
    };
    unsafe {
        VM_CLIPPED.set(ClipCursor(Some(&rc)).is_ok());
    }
}

/// Game đang ghim con trỏ bằng ClipCursor (vùng cho phép chỉ còn vài pixel).
fn game_pins_cursor() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetClipCursor;
    let mut rc = RECT::default();
    unsafe { GetClipCursor(&mut rc) }.is_ok() && rc.right - rc.left <= 16
}

/// Gọi từ hook chuột. Trả về true nếu nuốt sự kiện di chuyển (hub tự đặt con trỏ thật).
fn vm_move(pt: POINT) -> bool {
    if VM_MODE.get() == 0 || VM_BUSY.get() {
        return false;
    }
    let win = VM_WIN.get();
    if VM_GAP.get().is_some() && !VM_ACTIVE.get() {
        let over = scaled_at(pt);
        if over != Some(win) || win == 0 {
            // Chưa tới ô nào, hoặc ô mới chưa lên sân khấu: vẫn chỉ hiện con trỏ giả.
            vm_fake_show(pt.x, pt.y);
            if over.is_some() {
                // Đổi cửa sổ ngay ở vòng thông điệp, không làm việc nặng trong hook.
                unsafe {
                    let _ = PostMessageW(hwnd_of(VM_MAIN.get()), WM_VM_STAGE, WPARAM(0), LPARAM(0));
                }
            }
            return false;
        }
    }
    if win == 0 {
        return false;
    }
    let info = match with_state_ref(|st| {
        st.embedded
            .iter()
            .find(|e| e.hwnd == win)
            .and_then(|e| display_rect(st, e).map(|r| (r, real_size(e))))
    }) {
        Some(i) => i,
        None => return false,
    };
    let Some((r, (rw, rh))) = info else {
        if VM_ACTIVE.get() {
            VM_ACTIVE.set(false);
            vm_click_through(false);
            vm_fake_hide();
            vm_restore_cursors();
        }
        return false;
    };

    // Giữ chuột phải (xoay camera) hoặc game đang ghim chuột: cho chuyển động thật đi thẳng
    // vào Roblox, KHÔNG gọi SetCursorPos, con trỏ giả đứng yên tại chỗ.
    if VM_ACTIVE.get() && (vm_update_pin() || BTN.get() & 0x02 != 0 || game_pins_cursor()) {
        return false;
    }

    // Độ dời tính từ vị trí THẬT hiện tại của con trỏ (không phải vị trí hub đặt lần trước),
    // nên lỡ mất một sự kiện hay Roblox tự dời chuột thì con trỏ giả cũng không nhảy.
    let mut now = POINT::default();
    if unsafe { GetCursorPos(&mut now) }.is_err() {
        let (x, y) = VM_SYS.get();
        now = POINT { x, y };
    }

    // Game đang tự đặt lại chuột (Shift lock):
    // không ép vị trí chuột thật nữa, để game tự đọc độ dời, tránh bị rung.
    let locked = VM_ACTIVE.get()
        && VM_LOCK_T
            .get()
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(150));
    if locked {
        let (px, py) = VM_POS.get();
        let nx = (px + (pt.x - now.x) as f64)
            .max(r.left as f64)
            .min((r.right - 1).max(r.left) as f64);
        let ny = (py + (pt.y - now.y) as f64)
            .max(r.top as f64)
            .min((r.bottom - 1).max(r.top) as f64);
        VM_POS.set((nx, ny));
        VM_SYS.set((pt.x, pt.y));
        return false;
    }

    if !VM_ACTIVE.get() {
        if !point_in(&r, pt) {
            return false;
        }
        VM_POS.set((pt.x as f64, pt.y as f64));
        VM_ACTIVE.set(true);
        VM_GAP.set(None);
        vm_click_through(true);
        vm_blank_cursors();
        vm_attach_hide(win);
    } else {
        let (px, py) = VM_POS.get();
        let mut nx = px + (pt.x - now.x) as f64;
        let mut ny = py + (pt.y - now.y) as f64;
        // Đang kéo (giữ chuột trái/giữa): không cho văng ra khỏi ô.
        if BTN.get() & 0x11 != 0 {
            nx = nx.clamp(r.left as f64, (r.right - 1).max(r.left) as f64);
            ny = ny.clamp(r.top as f64, (r.bottom - 1).max(r.top) as f64);
        }
        VM_POS.set((nx, ny));
    }

    let (px, py) = VM_POS.get();
    let inside =
        px >= r.left as f64 && px < r.right as f64 && py >= r.top as f64 && py < r.bottom as f64;
    unsafe {
        if !inside {
            // Rời ô: đưa con trỏ thật (vẫn đang ẩn) về đúng chỗ người dùng đang thấy.
            // Sang ô khác ngay thì không lộ ra; dừng lại ở khe thì poll_stage mới trả con trỏ.
            VM_ACTIVE.set(false);
            VM_GAP.set(Some(Instant::now()));
            vm_click_through(false);
            vm_detach_show();
            VM_BUSY.set(true);
            let _ = SetCursorPos(px as i32, py as i32);
            VM_BUSY.set(false);
            vm_fake_show(px as i32, py as i32);
            let _ = PostMessageW(hwnd_of(VM_MAIN.get()), WM_VM_STAGE, WPARAM(0), LPARAM(0));
            return true;
        }
        let dw = (r.right - r.left).max(1) as f64;
        let dh = (r.bottom - r.top).max(1) as f64;
        let (ox, oy) = stage_origin();
        let mx = ox + (((px - r.left as f64) / dw) * rw as f64) as i32;
        let my = oy + (((py - r.top as f64) / dh) * rh as f64) as i32;
        let mx = mx.clamp(ox, ox + rw - 1);
        let my = my.clamp(oy, oy + rh - 1);
        VM_BUSY.set(true);
        let _ = SetCursorPos(mx, my);
        VM_BUSY.set(false);
        VM_SYS.set((mx, my));
        vm_fake_show(px as i32, py as i32);
    }
    true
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

/// Trả về true nếu phải NUỐT sự kiện (cửa sổ thu nhỏ: hub tự gửi lại chuột thật vào cửa sổ Roblox).
fn handle_mouse(msg: u32, pt: POINT, data: u32) -> bool {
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
    if msg == WM_RBUTTONDOWN {
        vm_drag_clip(true);
    } else if msg == WM_RBUTTONUP {
        vm_drag_clip(false);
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

unsafe extern "system" fn mouse_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && ACTIVE.get() {
            let ms = &*(lp.0 as *const MSLLHOOKSTRUCT);
            // Bỏ qua sự kiện do chính hub gửi (INJECTED) để không bị lặp.
            if ms.flags & 1 != 0 {
                // Chuột do app khác đặt (không phải hub): game đang tự canh giữa chuột.
                if wp.0 as u32 == WM_MOUSEMOVE
                    && VM_ACTIVE.get()
                    && !VM_BUSY.get()
                    && (ms.pt.x, ms.pt.y) != VM_SYS.get()
                {
                    VM_LOCK_T.set(Some(std::time::Instant::now()));
                    VM_SYS.set((ms.pt.x, ms.pt.y));
                }
            } else {
                if wp.0 as u32 == WM_MOUSEMOVE && vm_move(ms.pt) {
                    return LRESULT(1);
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

unsafe extern "system" fn kbd_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let kb = &*(lp.0 as *const KBDLLHOOKSTRUCT);
            let msg = wp.0 as u32;
            let ctrl = windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x11) < 0;
            if ctrl && (0x31..=0x39).contains(&kb.vkCode) && !foreground_is_foreign() {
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
            }
            let shift = kb.vkCode == VK_LSHIFT.0 as u32 || kb.vkCode == VK_RSHIFT.0 as u32;
            if msg == WM_KEYDOWN && shift && VM_PINNED.get().is_some() && VM_PROBE.get().is_none() {
                VM_PROBE.set(Some((Instant::now(), 0)));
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
            alive.contains(&pid).then(|| (pid, name.to_string()))
        })
        .collect()
}

/// Cửa sổ Roblox không do hub mở bằng tài khoản đã lưu.
fn outside_pids() -> Vec<u32> {
    let alive = roblox_watch::roblox_pids().unwrap_or_default();
    let mut pids: Vec<u32> = ACCOUNT_PIDS.with(|m| {
        let m = m.borrow();
        alive.into_iter().filter(|p| !m.contains_key(p)).collect()
    });
    pids.sort();
    pids
}

/// Mở Roblox bình thường để tự đăng nhập trong đó.
fn open_roblox() -> Result<(), String> {
    let exe = roblox_exe().ok_or("Không tìm thấy Roblox trên máy")?;
    retry_lock();
    let mut cmd = std::process::Command::new(&exe);
    cmd.arg("--app");
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd.spawn().map(drop).map_err(|e| format!("Lỗi mở Roblox: {e}"))
}

fn close_pid(pid: u32) -> bool {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
            return false;
        };
        let ok = TerminateProcess(process, 0).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(process);
        ok
    }
}

/// Tên các tài khoản đang mở hoặc đang được mở.
fn open_accounts() -> std::collections::HashSet<String> {
    let alive = roblox_watch::roblox_pids().unwrap_or_default();
    let now = Instant::now();
    let mut names: std::collections::HashSet<String> = ACCOUNT_PIDS.with(|m| {
        m.borrow()
            .iter()
            .filter(|(pid, _)| alive.contains(pid))
            .map(|(_, name)| name.clone())
            .collect()
    });
    // Acc đã lưu nhưng đang chơi ở cửa sổ mở bằng Roblox: tính là đang mở.
    let uids: Vec<u64> = outside_pids().into_iter().filter_map(|p| roblox_watch::seen(p).map(|s| s.uid)).collect();
    if !uids.is_empty() {
        names.extend(accounts::list().into_iter().filter(|a| uids.contains(&a.id)).map(|a| a.name));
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
    // Một tài khoản chỉ mở một cửa sổ.
    let open = open_accounts();
    let (skipped, list): (Vec<_>, Vec<_>) = list.into_iter().partition(|a| open.contains(&a.name));
    if list.is_empty() {
        if let Some(a) = skipped.first() {
            set_status(format!("{} đang mở rồi", a.name));
        }
        return;
    }
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        for (i, a) in list.iter().enumerate() {
            let wait = Duration::from_secs(30 + 10 * i as u64);
            p.insert(a.name.clone(), Instant::now() + wait);
        }
    });
    retry_lock();
    let global = ini_get("place_id").filter(|v| v.parse::<u64>().is_ok());
    let notes = notes::load();
    set_status(format!(
        "Đang xin vé đăng nhập cho {} tài khoản…",
        list.len()
    ));
    accounts::launch(
        list.into_iter()
            .map(|a| {
                let own = notes.get(&a.id).map(|n| n.place.clone());
                let place = own.filter(|p| !p.is_empty()).or_else(|| global.clone());
                (a, place)
            })
            .collect(),
    );
}

/// Mở Roblox bằng liên kết có vé đăng nhập. KHÔNG ghi liên kết vào log.
fn launch_with_ticket(name: &str, uri: &str) -> Result<(), String> {
    if let Some(exe) = roblox_exe() {
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg(uri);
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        let child = cmd.spawn().map_err(|e| e.to_string())?;
        ACCOUNT_PIDS.with(|m| {
            let mut m = m.borrow_mut();
            m.insert(child.id(), name.to_string());
            if let Some(path) = account_pids_file() {
                let text: String = m.iter().map(|(p, n)| format!("{p}\t{n}\n")).collect();
                let _ = std::fs::write(path, text);
            }
        });
        PENDING.with(|p| p.borrow_mut().remove(name));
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
                sidebar::set_profile(id, avatar, expired);
                if let Some(b) = blocked {
                    sidebar::set_blocked(id, b);
                }
                continue;
            }
            accounts::Event::Game { place, name, icon } => {
                sidebar::set_game(place, name, icon);
                continue;
            }
            accounts::Event::Launch { name, uri } => match launch_with_ticket(&name, &uri) {
                Ok(()) => {
                    sidebar::set_blocked_by_name(&name, false);
                    format!("Đang mở Roblox bằng {name}…")
                }
                Err(e) => format!("Lỗi mở Roblox cho {name}: {e}"),
            },
            accounts::Event::Expired { id, name } => {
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
    tray::add(hwnd);
    single::mark(hwnd);
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let dpi = GetDpiForWindow(hwnd).max(96);
        make_fonts(dpi);

        // Chủ đề (nhớ lựa chọn lần trước) + màu thanh tiêu đề.
        load_theme();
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
            slots.push(create_slot(hwnd, i));
        }

        let defs: Vec<(usize, i32, bool)> = vec![
            (ID_LAUNCH, 156, false),
            (ID_AUTO, 138, true),
            (ID_RELEASE, 104, false),
            (ID_RES, 164, true),
            (ID_HOVER, 116, true),
            (ID_SOUND, 138, false),
            (ID_VMOUSE, 140, false),
            (ID_LOCK, 110, false),
            (ID_ACCOUNTS, 130, true),
            (ID_GRID_AUTO, 60, true),
            (ID_GRID_FIRST, 52, false),
            (ID_GRID_FIRST + 1, 52, false),
            (ID_GRID_FIRST + 2, 52, false),
            (ID_GRID_FIRST + 3, 52, false),
            (ID_GRID_FIRST + 4, 52, false),
            (ID_SYS, 46, true),
            (ID_SETTINGS, 120, true),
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
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::HMENU(id as *mut c_void),
                instance,
                None,
            )
            .unwrap_or_default();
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
        system_window::create(hwnd);
        sidebar::create(hwnd);
        load_settings(&mut st);
        HOVER_ON.set(st.hover);
        apply_topmost(&st);
        layout(&mut st);
        STATE.with(|s| *s.borrow_mut() = Some(st));
        SetTimer(hwnd, TIMER_TICK, TIMER_MS, None);
        SetTimer(hwnd, TIMER_FOCUS, 30, None);

        let mh = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), instance, 0)
            .map(|h| h.0 as isize)
            .unwrap_or(0);
        let kh = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kbd_hook), instance, 0)
            .map(|h| h.0 as isize)
            .unwrap_or(0);
        HOOKS.set((mh, kh));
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
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                paint_main(hwnd);
                LRESULT(0)
            }
            WM_SIZE => {
                with_state(layout);
                LRESULT(0)
            }
            WM_MOVE => {
                with_state(reposition_docked);
                LRESULT(0)
            }
            windows::Win32::UI::WindowsAndMessaging::WM_CTLCOLOREDIT => {
                system_window::edit_colors(wp)
            }
            WM_TIMER => {
                if wp.0 == TIMER_TICK {
                    if THEME_MODE.get() == 0 && resolve_theme() {
                        apply_titlebar(hwnd);
                        with_state(layout);
                        system_window::retheme();
                    }
                    with_state(tick);
                } else if wp.0 == TIMER_FOCUS {
                    poll_accounts();
                    poll_zoom();
                    poll_stage();
                    audio::poll();
                    shot::poll();
                    if hover_on() {
                        poll_hover();
                    } else {
                        poll_focus();
                    }
                }
                LRESULT(0)
            }
            WM_VM_SUSPEND | WM_VM_STAGE => {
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
            WM_MOUSEACTIVATE => {
                if VM_ACTIVE.get() {
                    LRESULT(3)
                } else {
                    DefWindowProcW(hwnd, msg, wp, lp)
                }
            }
            WM_SETCURSOR => {
                if VM_ACTIVE.get() && VM_MODE.get() == 1 {
                    SetCursor(HCURSOR::default());
                    LRESULT(1)
                } else if with_state_ref(|st| {
                    st.buttons
                        .iter()
                        .any(|b| b.hwnd.0 as usize == wp.0 && IsWindowEnabled(b.hwnd).as_bool())
                })
                .unwrap_or(false)
                {
                    set_hand_cursor();
                    LRESULT(1)
                } else {
                    DefWindowProcW(hwnd, msg, wp, lp)
                }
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
                    settings::open(hwnd);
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
                                    "Render {w}×{h} thu nhỏ vào ô · bật \"Chuột ảo\" để thử dùng chuột · cửa sổ Roblox sẽ tự vào lại sau ~1s"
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
                let last = LAST_FOCUS.get();
                if state != 0 && last != 0 && !hover_on() && IsWindow(hwnd_of(last)).as_bool() {
                    focus_child(hwnd_of(last));
                }
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let dpi = (wp.0 & 0xFFFF) as u32;
                make_fonts(dpi.max(96));
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                with_state(layout);
                LRESULT(0)
            }
            WM_CLOSE if tray::hide_instead_of_close() => {
                settings::close();
                vm_reset();
                let _ = ShowWindow(hwnd, SW_HIDE);
                LRESULT(0)
            }
            WM_CLOSE => {
                // Trả cửa sổ Roblox ra trước, nếu không chúng sẽ bị đóng cùng hub.
                with_state(release_all);
                let _ = KillTimer(hwnd, TIMER_TICK);
                let _ = KillTimer(hwnd, TIMER_FOCUS);
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                tray::remove(hwnd);
                audio::shutdown();
                perf::restore();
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

unsafe extern "system" fn main_proc_create(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        on_create(hwnd, ALREADY_EXISTED.get());
        return LRESULT(0);
    }
    unsafe { main_proc(hwnd, msg, wp, lp) }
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
    roblox_watch::start();
    // Mặc định KHÔNG giữ khóa: launcher hỗ trợ nhiều cửa sổ tự lo việc này.
    // Bật bằng nút "Khóa" trên hub (được nhớ trong roblox-hub.ini).
    let already_existed = match set_lock(ini_get("giu_khoa").as_deref() == Some("1")) {
        Ok(existed) => existed,
        Err(e) => {
            let body = wide_z(&format!("Không giữ được ROBLOX_singletonMutex:\n{e}"));
            unsafe {
                MessageBoxW(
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
            MessageBoxW(
                HWND::default(),
                PCWSTR(body.as_ptr()),
                w!("Roblox Hub"),
                MB_OK | windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
            );
        }
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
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

        let main_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(main_proc_create),
            hInstance: instance.into(),
            hCursor: cursor,
            lpszClassName: w!("RobloxHubMain"),
            // Icon logo nhúng vào exe bằng build.rs (tài nguyên số 1).
            hIcon: windows::Win32::UI::WindowsAndMessaging::LoadIconW(
                instance,
                PCWSTR(1 as *const u16),
            )
            .unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassExW(&main_class);

        let cursor_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(cursor_proc),
            hInstance: instance.into(),
            lpszClassName: w!("RobloxHubCursor"),
            ..Default::default()
        };
        RegisterClassExW(&cursor_class);

        let k = GetDpiForSystem() as f32 / 96.0;
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            w!("RobloxHubMain"),
            &windows::core::HSTRING::from(format!("Roblox Hub v{}", env!("CARGO_PKG_VERSION"))),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (80.0 * k) as i32,
            (60.0 * k) as i32,
            (1500.0 * k) as i32,
            (900.0 * k) as i32,
            HWND::default(),
            None,
            instance,
            None,
        );
        let Ok(hwnd) = hwnd else {
            return;
        };
        let _ = ShowWindow(hwnd, SW_SHOWMAXIMIZED);
        log_event("Cửa sổ hub đã hiện");

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    LOCK.with(|l| l.borrow_mut().take());
}
