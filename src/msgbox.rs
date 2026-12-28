//! Hộp thông báo và hỏi Có/Không vẽ theo chủ đề, dùng thay MessageBox của Windows.

use std::cell::Cell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::*;

thread_local! {
    static OPEN: Cell<u32> = const { Cell::new(0) };
}

/// Đang có hộp: hub tạm ngưng chuột ảo, Hover và Ctrl+số.
pub fn is_open() -> bool {
    OPEN.get() > 0
}

struct State {
    text: Vec<u16>,
    ask: bool,
    mark: &'static str,
    /// Nút đang được chọn bằng bàn phím: 0 = OK/Có, 1 = Không.
    focus: usize,
    answer: Option<wm::MESSAGEBOX_RESULT>,
}

const WIDTH: f32 = 420.0;
const PAD: f32 = 20.0;
const ICON: f32 = 32.0;
const BTN_W: f32 = 96.0;
const BTN_H: f32 = 32.0;

fn text_frame(s: f32, height: i32) -> RECT {
    let left = ((PAD + ICON + 14.0) * s) as i32;
    let top = (PAD * s) as i32;
    RECT { left, top, right: ((WIDTH - PAD) * s) as i32, bottom: top + height }
}

/// Khung các nút, canh phải ở đáy.
fn buttons(client: &RECT, s: f32, ask: bool) -> Vec<RECT> {
    let px = |v: f32| (v * s) as i32;
    let count = if ask { 2 } else { 1 };
    (0..count)
        .map(|i| {
            let right = client.right - px(PAD) - (count - 1 - i) * (px(BTN_W) + px(10.0));
            let bottom = client.bottom - px(14.0);
            RECT { left: right - px(BTN_W), top: bottom - px(BTN_H), right, bottom }
        })
        .collect()
}

fn text_height(text: &[u16], s: f32) -> i32 {
    let mut r = text_frame(s, 0);
    let mut buf = text.to_vec();
    unsafe {
        let dc = gdi::GetDC(HWND::default());
        let old = gdi::SelectObject(dc, gdi::HFONT(FONT_FULL.get() as *mut c_void));
        gdi::DrawTextW(dc, &mut buf, &mut r, gdi::DT_WORDBREAK | gdi::DT_NOPREFIX | gdi::DT_CALCRECT);
        gdi::SelectObject(dc, old);
        gdi::ReleaseDC(HWND::default(), dc);
    }
    r.bottom - r.top
}

/// Cùng tham số với MessageBoxW. KHÔNG gọi bên trong with_state.
pub unsafe fn show(
    owner: HWND,
    text: PCWSTR,
    title: PCWSTR,
    flags: wm::MESSAGEBOX_STYLE,
) -> wm::MESSAGEBOX_RESULT {
    unsafe {
        // Hộp báo lúc khởi động hiện trước cửa sổ chính: chưa có chủ đề và chữ.
        if FONT.get() == 0 {
            theme::load();
            make_fonts(GetDpiForSystem());
        }
        let ask = flags.0 & 0xF == wm::MB_YESNO.0;
        let icon = flags.0 & 0xF0;
        let mark = if icon == wm::MB_ICONERROR.0 {
            "×"
        } else if icon == wm::MB_ICONQUESTION.0 {
            "?"
        } else if icon == wm::MB_ICONWARNING.0 {
            "!"
        } else {
            "i"
        };
        let cancel = if ask { wm::IDNO } else { wm::IDOK };
        let mut state = State {
            text: text.as_wide().to_vec(),
            ask,
            mark,
            // MB_DEFBUTTON2: Enter không được tự đồng ý.
            focus: usize::from(ask && flags.0 & 0xF00 == wm::MB_DEFBUTTON2.0),
            answer: None,
        };
        let state_ptr: *mut State = &mut state;

        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = wm::WNDCLASSEXW {
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            hCursor: wm::LoadCursorW(None, wm::IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubMessage"),
            ..Default::default()
        };
        wm::RegisterClassExW(&class);
        // Hub đang ẩn hoặc thu nhỏ thì không gắn chủ, nếu không hộp cũng bị ẩn theo.
        let shown = owner != HWND::default()
            && wm::IsWindowVisible(owner).as_bool()
            && !wm::IsIconic(owner).as_bool();
        let s = if shown { scale_of(owner) } else { GetDpiForSystem() as f32 / 96.0 };
        let body = text_height(&(*state_ptr).text, s).max((ICON * s) as i32);
        let style = wm::WS_POPUP | wm::WS_CAPTION | wm::WS_SYSMENU;
        let mut size = RECT {
            left: 0,
            top: 0,
            right: (WIDTH * s) as i32,
            bottom: body + ((PAD + 22.0 + BTN_H + 14.0) * s) as i32,
        };
        let _ = wm::AdjustWindowRectEx(&mut size, style, false, wm::WS_EX_TOPMOST | wm::WS_EX_DLGMODALFRAME);
        let (width, height) = (size.right - size.left, size.bottom - size.top);
        let mut at = RECT {
            left: 0,
            top: 0,
            right: wm::GetSystemMetrics(wm::SM_CXSCREEN),
            bottom: wm::GetSystemMetrics(wm::SM_CYSCREEN),
        };
        if shown {
            let _ = wm::GetWindowRect(owner, &mut at);
        }
        let Ok(window) = wm::CreateWindowExW(
            wm::WS_EX_TOPMOST | wm::WS_EX_DLGMODALFRAME,
            w!("RobloxHubMessage"),
            title,
            style,
            (at.left + at.right - width) / 2,
            (at.top + at.bottom - height) / 2,
            width,
            height,
            if shown { owner } else { HWND::default() },
            None,
            instance,
            None,
        ) else {
            return cancel;
        };
        wm::SetWindowLongPtrW(window, wm::GWLP_USERDATA, state_ptr as isize);
        OPEN.set(OPEN.get() + 1);
        vm_reset();
        apply_titlebar(window);
        // Chủ đã bị khóa sẵn (hộp chồng hộp) thì để hộp ngoài mở khóa.
        let disabled = shown && !km::EnableWindow(owner, false).as_bool();
        let _ = wm::ShowWindow(window, wm::SW_SHOW);
        let _ = wm::SetForegroundWindow(window);

        let mut msg = wm::MSG::default();
        while (*state_ptr).answer.is_none() && wm::IsWindow(window).as_bool() {
            if !wm::GetMessageW(&mut msg, None, 0, 0).as_bool() {
                // WM_QUIT: trả lại cho vòng lặp chính.
                wm::PostQuitMessage(msg.wParam.0 as i32);
                break;
            }
            let _ = wm::TranslateMessage(&msg);
            wm::DispatchMessageW(&msg);
        }
        // Mở khóa chủ trước khi hủy hộp, để Windows trả foreground đúng cửa sổ.
        if disabled {
            let _ = km::EnableWindow(owner, true);
        }
        if wm::IsWindow(window).as_bool() {
            wm::SetWindowLongPtrW(window, wm::GWLP_USERDATA, 0);
            let _ = wm::DestroyWindow(window);
        }
        OPEN.set(OPEN.get() - 1);
        (*state_ptr).answer.unwrap_or(cancel)
    }
}

unsafe fn paint(hdc: gdi::HDC, hwnd: HWND, rc: RECT, state: &State) {
    unsafe {
        let s = scale_of(hwnd);
        let px = |v: f32| (v * s) as i32;
        fill(hdc, &rc, c_panel());
        let mark = RECT { left: px(PAD), top: px(PAD), right: px(PAD + ICON), bottom: px(PAD + ICON) };
        ui::round_box(hdc, &mark, px(ICON), c_accent(), c_accent());
        let center = gdi::DT_CENTER | gdi::DT_VCENTER | gdi::DT_SINGLELINE;
        draw_text(hdc, state.mark, &mark, c_on_accent(), true, center);

        let buttons = buttons(&rc, s, state.ask);
        let body = buttons[0].top - px(22.0) - px(PAD);
        let text = String::from_utf16_lossy(&state.text);
        draw_text(hdc, &text, &text_frame(s, body), c_text(), false, gdi::DT_WORDBREAK | gdi::DT_NOPREFIX);

        let labels: &[&str] = if state.ask { &["Có", "Không"] } else { &["OK"] };
        for (i, (r, label)) in buttons.iter().zip(labels).enumerate() {
            let (bg, fg) = if i == state.focus { (c_accent(), c_on_accent()) } else { (c_btn(), c_text()) };
            ui::round_box(hdc, r, px(ui::BUTTON), bg, bg);
            draw_text(hdc, label, r, fg, false, center);
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let ptr = wm::GetWindowLongPtrW(hwnd, wm::GWLP_USERDATA) as *mut State;
        if ptr.is_null() {
            return wm::DefWindowProcW(hwnd, msg, wp, lp);
        }
        let yes = if (*ptr).ask { wm::IDYES } else { wm::IDOK };
        let no = if (*ptr).ask { wm::IDNO } else { wm::IDOK };
        // PostMessageW đánh thức vòng lặp khi câu trả lời đến từ tin được gửi thẳng.
        let done = |result| {
            (*ptr).answer = Some(result);
            let _ = wm::PostMessageW(hwnd, wm::WM_NULL, WPARAM(0), LPARAM(0));
        };
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_SETCURSOR
                if ui::hand_if(hwnd, wp.0, |p| {
                    let mut rc = RECT::default();
                    let _ = wm::GetClientRect(hwnd, &mut rc);
                    buttons(&rc, scale_of(hwnd), (*ptr).ask).iter().any(|r| ui::inside(r, p))
                }) => LRESULT(1),
            wm::WM_PAINT => {
                ui::buffered(hwnd, |hdc, rc| with_full_fonts(|| paint(hdc, hwnd, rc, &*ptr)));
                LRESULT(0)
            }
            wm::WM_LBUTTONUP => {
                let p = POINT {
                    x: (lp.0 & 0xFFFF) as i16 as i32,
                    y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
                };
                let mut rc = RECT::default();
                let _ = wm::GetClientRect(hwnd, &mut rc);
                let all = buttons(&rc, scale_of(hwnd), (*ptr).ask);
                if let Some(i) = all.iter().position(|r| ui::inside(r, p)) {
                    done(if i == 0 { yes } else { no });
                }
                LRESULT(0)
            }
            wm::WM_KEYDOWN => {
                match km::VIRTUAL_KEY(wp.0 as u16) {
                    km::VK_RETURN | km::VK_SPACE => done(if (*ptr).focus == 0 { yes } else { no }),
                    km::VK_ESCAPE => done(no),
                    km::VK_TAB | km::VK_LEFT | km::VK_RIGHT if (*ptr).ask => {
                        (*ptr).focus ^= 1;
                        let _ = gdi::InvalidateRect(hwnd, None, false);
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            wm::WM_CLOSE => {
                done(no);
                LRESULT(0)
            }
            _ => wm::DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
