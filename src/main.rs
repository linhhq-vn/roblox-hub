#![windows_subsystem = "windows"]
#![allow(dead_code, unused_imports)]

mod mutex_guard;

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
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK,
    MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, SetFocus, VK_CONTROL, VK_LBUTTON, VK_LWIN,
    VK_MBUTTON, VK_RBUTTON, VK_RWIN, VK_SHIFT,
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
const PLACE_ID: &str = "2753915549";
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
const ID_THEME: usize = 1009;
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
fn pick(dark: COLORREF, light: COLORREF) -> COLORREF {
    if THEME_DARK.get() { dark } else { light }
}
// Tối = One Dark Pro, Sáng = One Light.
fn c_bg() -> COLORREF {
    pick(rgb(33, 37, 43), rgb(234, 234, 235))
}
fn c_panel() -> COLORREF {
    pick(rgb(40, 44, 52), rgb(250, 250, 250))
}
fn c_slot() -> COLORREF {
    pick(rgb(30, 34, 40), rgb(226, 226, 228))
}
fn c_border() -> COLORREF {
    pick(rgb(62, 68, 81), rgb(208, 208, 212))
}
fn c_text() -> COLORREF {
    pick(rgb(171, 178, 191), rgb(56, 58, 66))
}
fn c_muted() -> COLORREF {
    pick(rgb(140, 148, 163), rgb(105, 108, 119))
}
fn c_btn() -> COLORREF {
    pick(rgb(44, 49, 58), rgb(236, 236, 238))
}
fn c_btn_down() -> COLORREF {
    pick(rgb(62, 68, 81), rgb(219, 219, 222))
}
fn c_accent() -> COLORREF {
    pick(rgb(97, 175, 239), rgb(56, 108, 230))
}
fn c_green() -> COLORREF {
    pick(rgb(152, 195, 121), rgb(62, 128, 60))
}
fn c_on_accent() -> COLORREF {
    pick(rgb(40, 44, 52), rgb(255, 255, 255))
}
fn c_ring() -> COLORREF {
    pick(rgb(97, 175, 239), rgb(56, 108, 230))
}
fn c_dis_bg() -> COLORREF {
    pick(rgb(35, 39, 46), rgb(232, 232, 234))
}
fn c_dis_text() -> COLORREF {
    pick(rgb(92, 99, 112), rgb(160, 161, 167))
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
        2 => true,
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
            _ => "system",
        };
        let _ = std::fs::write(p, t);
    }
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

fn cycle_theme(st: &mut HubState) {
    THEME_MODE.set((THEME_MODE.get() + 1) % 3);
    resolve_theme();
    save_theme();
    apply_titlebar(st.main);
    st.status = format!(
        "Chủ đề: {}",
        match THEME_MODE.get() {
            1 => "Sáng",
            2 => "Tối",
            _ => "Theo hệ thống",
        }
    );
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

fn make_fonts(dpi: u32) {
    unsafe {
        for cell in [&FONT, &FONT_BOLD] {
            let old = cell.get();
            if old != 0 {
                let _ = DeleteObject(HFONT(old as *mut c_void));
            }
        }
        let height = -((10 * dpi as i32) / 72);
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
                top: 0,
                right: rc.right,
                bottom: ((2.0 * s) as i32).max(1),
            },
            c_accent(),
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
        let seps: Vec<isize> = with_state_ref(|st| {
            st.buttons
                .iter()
                .filter(|b| b.gap_before)
                .map(|b| b.hwnd.0 as isize)
                .collect()
        })
        .unwrap_or_default();
        for h in seps {
            let mut wr = RECT::default();
            let _ = GetWindowRect(HWND(h as *mut c_void), &mut wr);
            let mut sp = POINT {
                x: wr.left,
                y: wr.top,
            };
            let _ = ScreenToClient(hwnd, &mut sp);
            let sx = sp.x - (12.0 * s) as i32;
            fill(
                mem,
                &RECT {
                    left: sx,
                    top: (14.0 * s) as i32,
                    right: sx + 1,
                    bottom: bar_h - (14.0 * s) as i32,
                },
                c_border(),
            );
        }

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
                    "Tự nhúng: {}  ·  {} cửa sổ Roblox",
                    if st.auto_embed { "BẬT" } else { "TẮT" },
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
        ID_LAUNCH => "+  Mở Roblox".into(),
        ID_AUTO => format!("Tự nhúng: {}", if st.auto_embed { "BẬT" } else { "TẮT" }),
        ID_RELEASE => "Trả hết ra".into(),
        ID_MODE => format!("Kiểu: {}", if st.dock_mode { "NEO" } else { "NHÚNG" }),
        ID_RES => match st.render {
            None => "Render: Theo ô".into(),
            Some((w, h)) => format!("Render: {w}×{h}"),
        },
        ID_HOVER => format!("Hover: {}", if st.hover { "BẬT" } else { "TẮT" }),
        ID_SYNC => format!("Đồng bộ: {}", if st.sync { "BẬT" } else { "TẮT" }),
        ID_VMOUSE => match st.vmouse {
            0 => "Chuột ảo: TẮT".into(),
            _ => "Chuột ảo: BẬT".into(),
        },
        ID_THEME => format!(
            "Chủ đề: {}",
            match THEME_MODE.get() {
                1 => "Sáng",
                2 => "Tối",
                _ => "Hệ thống",
            }
        ),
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
        let (label, active, blocked) = with_state_ref(|st| {
            (
                button_label(st, id),
                button_active(st, id),
                grid_blocked(st, id),
            )
        })
        .unwrap_or_default();
        let pressed = dis.itemState.0 & ODS_SELECTED.0 != 0;
        let disabled = blocked || dis.itemState.0 & 0x0004 != 0;
        let bg = if disabled {
            c_dis_bg()
        } else {
            match (active, pressed) {
                (Some(c), false) => c,
                (Some(_), true) => c_btn_down(),
                (None, true) => c_btn_down(),
                (None, false) => c_btn(),
            }
        };
        let focused = dis.itemState.0 & 0x0010 != 0;
        let border = if focused && !disabled {
            c_ring()
        } else if active.is_none() && !pressed && !disabled {
            c_border()
        } else {
            bg
        };
        fill(dis.hDC, &dis.rcItem, c_panel());
        let pen = CreatePen(PS_SOLID, if focused { 2 } else { 1 }, border);
        let brush = CreateSolidBrush(bg);
        let op = SelectObject(dis.hDC, pen);
        let ob = SelectObject(dis.hDC, brush);
        let r = (10.0 * scale_of(dis.hwndItem)) as i32;
        let _ = RoundRect(
            dis.hDC,
            dis.rcItem.left,
            dis.rcItem.top,
            dis.rcItem.right,
            dis.rcItem.bottom,
            r,
            r,
        );
        SelectObject(dis.hDC, ob);
        SelectObject(dis.hDC, op);
        let _ = DeleteObject(pen);
        let _ = DeleteObject(brush);
        draw_text(
            dis.hDC,
            &label,
            &dis.rcItem,
            if disabled {
                c_dis_text()
            } else if active.is_some() && !pressed {
                c_on_accent()
            } else {
                c_text()
            },
            active.is_some() && !disabled,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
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
                if slot_child(hwnd).is_none() && !slot_in_use(hwnd) {
                    let s = scale_of(hwnd);
                    let pen = CreatePen(PS_SOLID, 1, c_border());
                    let brush = CreateSolidBrush(c_slot());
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
            WM_LBUTTONDOWN => LRESULT(0),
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

        // Hàng nút
        let by = px(11);
        let bh = bar_h - 2 * by - 1;
        let mut x = m;
        for b in &st.buttons {
            if b.gap_before {
                x += px(16);
            }
            let wpx = px(b.w);
            let _ = MoveWindow(b.hwnd, x, by, wpx, bh, true);
            x += wpx + px(8);
        }

        // Lưới slot
        let needed = st.embedded.iter().map(|e| e.slot + 1).max().unwrap_or(0);
        let (cols, rows) = eff_grid(st.pref, needed);
        ensure_slots(st, (cols * rows) as usize);
        let area_w = (rc.right - 2 * m).max(100);
        let area_h = (rc.bottom - bar_h - status_h - 2 * m).max(100);
        let slot_w = ((area_w - gap * (cols - 1)) / cols).max(80);
        let slot_h = ((area_h - gap * (rows - 1)) / rows).max(60);
        for (i, slot) in st.slots.iter().enumerate() {
            if (i as i32) < cols * rows {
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
                let sy = if duo {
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

fn embed(st: &mut HubState, raw: isize) -> bool {
    let Some(slot) = (0..MAX_SLOTS).find(|i| !st.embedded.iter().any(|e| e.slot == *i)) else {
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
        if GetWindowRect(slot, &mut r).is_err() || r.right - r.left <= 0 || r.bottom - r.top <= 0 {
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
        if GetWindowRect(slot, &mut r).is_err() {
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
            fVisible: BOOL(1),
            fSourceClientAreaOnly: BOOL(1),
        };
        let _ = DwmUpdateThumbnailProperties(e.thumb, &props);
    }
}

/// Vùng (toạ độ màn hình) mà cửa sổ Roblox đang được hiển thị trên hub.
fn display_rect(st: &HubState, e: &Embedded) -> Option<RECT> {
    unsafe {
        let mut r = RECT::default();
        if e.scaled.is_some() {
            GetWindowRect(st.slots[e.slot], &mut r).ok()?;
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
const EMBED_DELAY: Duration = Duration::from_secs(6);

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
            .collect();
        let prev = std::mem::take(&mut st.seen);
        let found_ids = found.clone();
        for h in found {
            // Cửa sổ phải tồn tại đủ EMBED_DELAY (và thấy ở 2 lượt liên tiếp) mới nhúng,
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
            if prev.contains(&h) && age >= EMBED_DELAY && embed(st, h) {
                changed = true;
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
    if ZOOM.get() != 0 {
        return;
    }
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return;
        }
        if VM_ACTIVE.get() {
            let (vx, vy) = VM_POS.get();
            pt = POINT {
                x: vx as i32,
                y: vy as i32,
            };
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
            for e in &st.embedded {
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

/// Dựng sẵn hình con trỏ mũi tên người dùng đang cài (qua 2 lượt vẽ nền đen / nền trắng để tách alpha).
fn vm_build_cursor() -> bool {
    unsafe {
        let cur = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        if cur.is_invalid() {
            return false;
        }
        let hicon = HICON(cur.0);
        let mut ii = ICONINFO::default();
        if GetIconInfo(hicon, &mut ii).is_err() {
            return false;
        }
        let hot = (ii.xHotspot as i32, ii.yHotspot as i32);
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(ii.hbmMask);
        }
        if !ii.hbmColor.is_invalid() {
            let _ = DeleteObject(ii.hbmColor);
        }
        let size = GetSystemMetrics(SM_CXCURSOR).max(32);
        let screen = GetDC(HWND::default());
        let black = make_dib(screen, size);
        let white = make_dib(screen, size);
        let fin = make_dib(screen, size);
        let ok = if let (Some((bdc, bpx)), Some((wdc, wpx)), Some((fdc, fpx))) = (black, white, fin)
        {
            let n = (size * size) as usize;
            for i in 0..n {
                *wpx.add(i) = 0x00FF_FFFF;
            }
            let _ = DrawIconEx(bdc, 0, 0, hicon, 0, 0, 0, HBRUSH::default(), DI_NORMAL);
            let _ = DrawIconEx(wdc, 0, 0, hicon, 0, 0, 0, HBRUSH::default(), DI_NORMAL);
            for i in 0..n {
                let b = *bpx.add(i);
                let w = *wpx.add(i);
                let bg = ((b >> 8) & 0xFF) as i32;
                let wg = ((w >> 8) & 0xFF) as i32;
                let a = (255 - (wg - bg)).clamp(0, 255) as u32;
                let rgb = if a == 0 { 0 } else { b & 0x00FF_FFFF };
                *fpx.add(i) = (a << 24) | rgb;
            }
            VM_DC.set(fdc.0 as isize);
            VM_HOT.set(hot);
            VM_CSIZE.set(size);
            true
        } else {
            false
        };
        ReleaseDC(HWND::default(), screen);
        ok
    }
}

/// Ẩn con trỏ thật của Windows (thay mọi con trỏ hệ thống bằng con trỏ trong suốt).
fn vm_blank_cursors() {
    if VM_BLANK.get() {
        return;
    }
    VM_BLANK.set(true);
    unsafe {
        let and = [0xFFu8; 128];
        let xor = [0u8; 128];
        let inst = GetModuleHandleW(None).unwrap_or_default();
        for id in [
            32512u32, 32513, 32514, 32515, 32516, 32642, 32643, 32644, 32645, 32646, 32648, 32649,
            32650,
        ] {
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
fn vm_restore_cursors() {
    vm_detach_show();
    if !VM_BLANK.get() {
        return;
    }
    VM_BLANK.set(false);
    vm_reload_cursors();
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
    let away = foreground_is_foreign();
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
    if VM_AWAY.get() || VM_ACTIVE.get() {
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

/// Gọi từ hook chuột. Trả về true nếu nuốt sự kiện di chuyển (hub tự đặt con trỏ thật).
fn vm_move(pt: POINT) -> bool {
    if VM_MODE.get() == 0 || VM_BUSY.get() {
        return false;
    }
    let win = VM_WIN.get();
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

    // Game đang tự khóa/đặt lại chuột (Shift lock, kéo chuột phải xoay camera):
    // không ép vị trí chuột thật nữa, để game tự đọc độ dời, tránh bị rung.
    let locked = VM_ACTIVE.get()
        && VM_LOCK_T
            .get()
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(150));
    if locked {
        let (px, py) = VM_POS.get();
        let (cx, cy) = VM_SYS.get();
        let nx = (px + (pt.x - cx) as f64)
            .max(r.left as f64)
            .min((r.right - 1).max(r.left) as f64);
        let ny = (py + (pt.y - cy) as f64)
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
        vm_click_through(true);
        vm_blank_cursors();
        vm_attach_hide(win);
    } else {
        let (px, py) = VM_POS.get();
        let (cx, cy) = VM_SYS.get();
        VM_POS.set((px + (pt.x - cx) as f64, py + (pt.y - cy) as f64));
    }

    let (px, py) = VM_POS.get();
    let inside =
        px >= r.left as f64 && px < r.right as f64 && py >= r.top as f64 && py < r.bottom as f64;
    unsafe {
        if !inside {
            // Rời ô: trả con trỏ thật về đúng chỗ người dùng đang thấy.
            VM_ACTIVE.set(false);
            vm_click_through(false);
            vm_fake_hide();
            vm_restore_cursors();
            VM_BUSY.set(true);
            let _ = SetCursorPos(px as i32, py as i32);
            VM_BUSY.set(false);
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
        if code == HC_ACTION as i32 && ACTIVE.get() {
            let kb = &*(lp.0 as *const KBDLLHOOKSTRUCT);
            handle_key(wp.0 as u32, kb);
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

fn launch_roblox() -> Result<(), String> {
    let url = wide_z(&format!("roblox://experiences/start?placeId={PLACE_ID}"));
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

// ───────────────────────────── Cửa sổ chính ─────────────────────────────
fn on_create(hwnd: HWND, already_existed: bool) {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let dpi = GetDpiForWindow(hwnd).max(96);
        make_fonts(dpi);

        // Chủ đề (nhớ lựa chọn lần trước) + màu thanh tiêu đề.
        load_theme();
        apply_titlebar(hwnd);

        VM_MAIN.set(hwnd.0 as isize);
        // Nếu lần chạy trước bị tắt đột ngột khi đang ẩn con trỏ thì trả lại bộ con trỏ gốc.
        vm_reload_cursors();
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
            (ID_LAUNCH, 124, false),
            (ID_AUTO, 130, false),
            (ID_RELEASE, 104, false),
            (ID_RES, 150, true),
            (ID_HOVER, 104, false),
            (ID_VMOUSE, 130, false),
            (ID_GRID_AUTO, 60, true),
            (ID_GRID_FIRST, 52, false),
            (ID_GRID_FIRST + 1, 52, false),
            (ID_GRID_FIRST + 2, 52, false),
            (ID_GRID_FIRST + 3, 52, false),
            (ID_GRID_FIRST + 4, 52, false),
            (ID_THEME, 150, true),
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
        };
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
    }
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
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
            WM_TIMER => {
                if wp.0 == TIMER_TICK {
                    if THEME_MODE.get() == 0 && resolve_theme() {
                        apply_titlebar(hwnd);
                        with_state(layout);
                    }
                    with_state(tick);
                } else if wp.0 == TIMER_FOCUS {
                    poll_zoom();
                    poll_stage();
                    if hover_on() {
                        poll_hover();
                    } else {
                        poll_focus();
                    }
                }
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
                } else {
                    DefWindowProcW(hwnd, msg, wp, lp)
                }
            }
            WM_COMMAND => {
                if VM_ACTIVE.get() {
                    return LRESULT(0);
                }
                let id = wp.0 & 0xFFFF;
                with_state(|st| {
                    match id {
                        ID_LAUNCH => {
                            st.status = match launch_roblox() {
                                Ok(()) => "Đang mở Roblox… cửa sổ sẽ tự nhúng khi xuất hiện".into(),
                                Err(e) => format!("Lỗi mở Roblox: {e}"),
                            };
                        }
                        ID_AUTO => {
                            st.auto_embed = !st.auto_embed;
                            st.status = if st.auto_embed {
                                "Bật tự nhúng".into()
                            } else {
                                "Tắt tự nhúng: cửa sổ Roblox mới sẽ mở riêng".into()
                            };
                        }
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
                        ID_THEME => cycle_theme(st),
                        ID_GRID_AUTO => st.pref = None,
                        x if (ID_GRID_FIRST..ID_GRID_FIRST + PRESETS.len()).contains(&x) => {
                            if !grid_blocked(st, x) {
                                st.pref = Some(x - ID_GRID_FIRST);
                            }
                        }
                        _ => {}
                    }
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
            WM_CLOSE => {
                // Trả cửa sổ Roblox ra trước, nếu không chúng sẽ bị đóng cùng hub.
                with_state(release_all);
                let _ = KillTimer(hwnd, TIMER_TICK);
                let _ = KillTimer(hwnd, TIMER_FOCUS);
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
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
    thread_local! {
        static T0: Instant = Instant::now();
    }
    let secs = T0.with(|t| t.elapsed().as_secs_f32());
    if let Ok(p) = std::env::current_exe() {
        use std::io::Write;
        let path = p.with_file_name("roblox-hub.log");
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "[{secs:8.1}s] {msg}");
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

fn main() {
    install_crash_log();
    log_event("Hub khởi động");
    let guard = match RobloxMutexGuard::acquire() {
        Ok(g) => g,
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
            return;
        }
    };
    ALREADY_EXISTED.set(guard.already_existed);
    if guard.already_existed {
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

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    drop(guard);
}
