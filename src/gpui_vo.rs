//! GĐ 2: GPUI tạo cửa sổ ngoài cùng ("vỏ"), còn toàn bộ giao diện GDI cũ nằm trong một cửa sổ
//! con phủ kín ("khung"). Vỏ lo taskbar, khay, phím ẩn, DWM thumbnail, làm chủ cửa sổ Roblox.
//! Khung lo vẽ, chứa nút, ô slot, thanh bên, nhật ký.
use super::*;
use crate::thanh;
use std::cell::Cell;
use gpui::{
    App, Bounds, Context, TitlebarOptions, Window, WindowBounds, WindowOptions, div, prelude::*,
    px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging as wm;

const WM_KHOI_TAO: u32 = WM_APP + 6;
const WM_VE_LAI: u32 = WM_APP + 7;

thread_local! {
    static KHUNG: Cell<isize> = const { Cell::new(0) };
    static DA_KHOI_TAO: Cell<bool> = const { Cell::new(false) };
}

/// Cửa sổ con chứa giao diện cũ: cha của nút và ô slot, nơi cần gọi vẽ lại.
pub fn khung() -> HWND {
    hwnd_of(KHUNG.get())
}

/// Cửa sổ ngoài cùng do GPUI tạo.
pub fn vo() -> HWND {
    hwnd_of(VM_MAIN.get())
}

/// Cách 1 (mặc định): GPUI giữ DirectComposition, khung là cửa sổ con layered.
/// Cách 2 (`gpui_ve=2` trong roblox-hub.ini): tắt DirectComposition, khung là cửa sổ con thường.
fn cach_2() -> bool {
    ini_get("gpui_ve").as_deref() == Some("2")
}

/// Mở cửa sổ và chạy vòng lặp thông điệp. Trả về khi hub thoát.
pub fn chay() {
    if cach_2() {
        // Gọi lúc chưa có luồng nào đọc biến môi trường cùng thời điểm.
        unsafe { std::env::set_var("GPUI_DISABLE_DIRECT_COMPOSITION", "true") };
    }
    gpui_platform::application().run(|cx: &mut App| {
        let title = format!("Roblox Hub v{}", env!("CARGO_PKG_VERSION"));
        let bounds = Bounds::centered(None, size(px(1200.0), px(720.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(title.into()),
                    ..Default::default()
                }),
                // Chỉ hiện sau khi qua mã PIN.
                show: false,
                focus: false,
                ..Default::default()
            },
            |window, cx| {
                let hwnd = match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
                    Ok(RawWindowHandle::Win32(h)) => HWND(h.hwnd.get() as *mut c_void),
                    _ => HWND::default(),
                };
                unsafe {
                    let ok = !hwnd.is_invalid()
                        && SetWindowSubclass(hwnd, Some(vo_proc), 1, 0).as_bool()
                        // Khởi tạo sau, ngoài lượt GPUI đang giữ dữ liệu: có hộp hỏi PIN.
                        && PostMessageW(hwnd, WM_KHOI_TAO, WPARAM(0), LPARAM(0)).is_ok();
                    if !ok {
                        log_event("Lỗi: không gắn được vào cửa sổ GPUI");
                        wm::PostQuitMessage(1);
                    }
                }
                cx.new(thanh::Thanh::moi)
            },
        )
        .detach_and_log_err(cx);
    });
}

fn khoi_tao(vo: HWND) {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        VM_MAIN.set(vo.0 as isize);
        let style = GetWindowLongPtrW(vo, GWL_STYLE);
        SetWindowLongPtrW(vo, GWL_STYLE, style | WS_CLIPCHILDREN.0 as isize);
        let k = GetDpiForWindow(vo).max(96) as f32 / 96.0;
        let _ = SetWindowPos(
            vo,
            HWND::default(),
            (80.0 * k) as i32,
            (60.0 * k) as i32,
            (1500.0 * k) as i32,
            (900.0 * k) as i32,
            SWP_NOZORDER | SWP_NOACTIVATE | wm::SWP_FRAMECHANGED,
        );

        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(khung_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubMain"),
            ..Default::default()
        };
        RegisterClassExW(&class);
        let mut rc = RECT::default();
        let _ = GetClientRect(vo, &mut rc);
        let ex = if cach_2() { WINDOW_EX_STYLE(0) } else { WS_EX_LAYERED };
        let khung = CreateWindowExW(
            ex,
            w!("RobloxHubMain"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | wm::WS_CLIPSIBLINGS,
            0,
            0,
            rc.right,
            rc.bottom,
            vo,
            None,
            instance,
            None,
        );
        let khung = match khung {
            Ok(k) if ex.0 == 0 || SetLayeredWindowAttributes(k, COLORREF(0), 255, wm::LWA_ALPHA).is_ok() => k,
            _ => {
                log_event("Lỗi: không tạo được cửa sổ con layered, chuyển sang gpui_ve=2");
                ini_set("gpui_ve", "2");
                msgbox::show(
                    HWND::default(),
                    w!("Cách vẽ 1 không chạy trên máy này. Hub đã chuyển sang cách 2, hãy mở lại hub."),
                    w!("Roblox Hub"),
                    MB_OK | MB_ICONERROR,
                );
                wm::PostQuitMessage(1);
                return;
            }
        };
        KHUNG.set(khung.0 as isize);
        DA_KHOI_TAO.set(true);
        on_create(vo, ALREADY_EXISTED.get());
        // Vòng lặp thông điệp giờ là của GPUI nên gắn việc lọc phím bằng hook của luồng này.
        let _ = SetWindowsHookExW(
            wm::WH_GETMESSAGE,
            Some(loc_thong_diep),
            None,
            windows::Win32::System::Threading::GetCurrentThreadId(),
        );
        log_event(if cach_2() { "Cửa sổ GPUI, cách vẽ 2" } else { "Cửa sổ GPUI, cách vẽ 1" });
        if pin::unlock_at_start(vo) {
            let _ = ShowWindow(vo, SW_SHOWMAXIMIZED);
            log_event("Cửa sổ hub đã hiện");
        } else {
            tray::quit(vo);
        }
    }
}

/// Thay phần việc trước đây làm trong vòng lặp thông điệp của hub.
unsafe extern "system" fn loc_thong_diep(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        // 1 = PM_REMOVE: chỉ xét thông điệp thật sự được lấy ra.
        if code >= 0 && wp.0 == 1 {
            let msg = &mut *(lp.0 as *mut MSG);
            if system_window::leave_input(msg, vo()) {
                msg.message = wm::WM_NULL;
            }
        }
        wm::CallNextHookEx(HHOOK::default(), code, wp, lp)
    }
}

/// Thông điệp của cửa sổ GPUI. Cái nào của hub thì đưa cho `main_proc`, còn lại trả cho GPUI.
unsafe extern "system" fn vo_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    unsafe {
        if msg == wm::WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(vo_proc), 1);
            return DefSubclassProc(hwnd, msg, wp, lp);
        }
        if msg == WM_KHOI_TAO {
            khoi_tao(hwnd);
            return LRESULT(0);
        }
        if !DA_KHOI_TAO.get() {
            return DefSubclassProc(hwnd, msg, wp, lp);
        }
        match msg {
            // Sau khi đổi cỡ hoặc hiện lên, bề mặt của khung layered được tạo lại: cửa sổ con
            // nào không tự vẽ lại (ô ID game) sẽ đen thui, nên bảo tất cả vẽ lại.
            WM_VE_LAI => {
                let flags = gdi::RDW_INVALIDATE | gdi::RDW_ERASE | gdi::RDW_FRAME | gdi::RDW_ALLCHILDREN;
                let _ = gdi::RedrawWindow(khung(), None, None, flags);
                LRESULT(0)
            }
            // Phím ẩn, khay, bản hub thứ hai, việc hub tự gửi cho mình.
            0x0312 | WM_APP..=0xBFFF => main_proc(hwnd, msg, wp, lp),
            wm::WM_COMMAND | wm::WM_CLOSE | wm::WM_ACTIVATE => main_proc(hwnd, msg, wp, lp),
            wm::WM_SIZE => {
                let r = DefSubclassProc(hwnd, msg, wp, lp);
                // 1 = SIZE_MINIMIZED.
                if wp.0 != 1 {
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let _ = MoveWindow(khung(), 0, 0, rc.right, rc.bottom, false);
                }
                main_proc(hwnd, msg, wp, lp);
                let _ = PostMessageW(hwnd, WM_VE_LAI, WPARAM(0), LPARAM(0));
                r
            }
            wm::WM_MOVE | wm::WM_DPICHANGED => {
                let r = DefSubclassProc(hwnd, msg, wp, lp);
                main_proc(hwnd, msg, wp, lp);
                r
            }
            wm::WM_SETTINGCHANGE => {
                let r = DefSubclassProc(hwnd, msg, wp, lp);
                // GPUI đổi thanh tiêu đề theo Windows; đặt lại theo chủ đề của hub.
                apply_titlebar(hwnd);
                r
            }
            // Bấm trên taskbar để mở lại hub đang thu nhỏ: hỏi PIN trước. 0x0112 = WM_SYSCOMMAND.
            0x0112 if matches!(wp.0 & 0xFFF0, 0xF120 | 0xF030) && IsIconic(hwnd).as_bool() => {
                if pin::unlock(hwnd) {
                    DefSubclassProc(hwnd, msg, wp, lp)
                } else {
                    LRESULT(0)
                }
            }
            // 0x0018 = WM_SHOWWINDOW. Ghi lại mỗi lần hub từ ẩn thành hiện.
            0x0018 if wp.0 != 0 => {
                log_event("Cửa sổ hub được hiện");
                // Lúc này cửa sổ chưa hiện hẳn nên gửi việc vẽ lại vào hàng đợi.
                let _ = PostMessageW(hwnd, WM_VE_LAI, WPARAM(0), LPARAM(0));
                DefSubclassProc(hwnd, msg, wp, lp)
            }
            wm::WM_MOUSEACTIVATE if VM_ACTIVE.get() => LRESULT(3),
            wm::WM_SETCURSOR if VM_ACTIVE.get() && VM_MODE.get() == 1 => {
                SetCursor(HCURSOR::default());
                LRESULT(1)
            }
            // Con trỏ của cửa sổ con: trả 0 để nó tự đặt, không cho GPUI đè thành mũi tên.
            wm::WM_SETCURSOR if wp.0 != hwnd.0 as usize => LRESULT(0),
            wm::WM_DESTROY => {
                main_proc(hwnd, msg, wp, lp);
                DefSubclassProc(hwnd, msg, wp, lp)
            }
            _ => DefSubclassProc(hwnd, msg, wp, lp),
        }
    }
}

unsafe extern "system" fn khung_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_PAINT => {
                do_lag::do_viec("ve_cua_so_chinh", || paint_main(hwnd));
                LRESULT(0)
            }
            wm::WM_TIMER
            | wm::WM_COMMAND
            | wm::WM_DRAWITEM
            | wm::WM_CTLCOLOREDIT
            | wm::WM_LBUTTONUP => main_proc(vo(), msg, wp, lp),
            wm::WM_MOUSEACTIVATE if VM_ACTIVE.get() => LRESULT(3),
            wm::WM_SETCURSOR => {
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
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
