use crate::account_profiles::{self, ProfileAccount};
use std::{cell::RefCell, ffi::c_void, os::windows::process::CommandExt, sync::OnceLock};

#[repr(C)]
struct GdiplusStartupInput {
    version: u32,
    debug_callback: *mut c_void,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}
#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> i32;
    fn GdipLoadImageFromFile(filename: *const u16, image: *mut *mut c_void) -> i32;
    fn GdipGetImageThumbnail(
        image: *mut c_void,
        width: u32,
        height: u32,
        thumbnail: *mut *mut c_void,
        callback: *mut c_void,
        callback_data: *mut c_void,
    ) -> i32;
    fn GdipCreateHBITMAPFromBitmap(
        bitmap: *mut c_void,
        hbitmap: *mut isize,
        background: u32,
    ) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
}
static GDI_PLUS: OnceLock<usize> = OnceLock::new();
thread_local! { static AVATAR_BITMAPS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) }; }

fn gdiplus_ready() -> bool {
    *GDI_PLUS.get_or_init(|| unsafe {
        let input = GdiplusStartupInput {
            version: 1,
            debug_callback: std::ptr::null_mut(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let mut token = 0usize;
        if GdiplusStartup(&mut token, &input, std::ptr::null_mut()) == 0 {
            token
        } else {
            0
        }
    }) != 0
}

fn avatar_bitmap(account: &ProfileAccount) -> Option<isize> {
    let url = account.avatar_url.as_deref()?.strip_prefix("https://")?;
    if url.is_empty() {
        return None;
    }
    let root = std::env::var_os("LOCALAPPDATA")?;
    let dir = std::path::PathBuf::from(root)
        .join("RobloxHub")
        .join("Avatars");
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join(format!("{}.png", account.user_id));
    if !file.exists() || std::fs::metadata(&file).ok()?.len() == 0 {
        let temp = file.with_extension("png.download");
        let full_url = format!("https://{url}");
        let output = std::process::Command::new("curl.exe")
            .args(["-L", "--fail", "--silent", "--max-time", "8", "-o"])
            .arg(&temp)
            .arg(full_url)
            .creation_flags(0x08000000)
            .output()
            .ok()?;
        if !output.status.success() || std::fs::metadata(&temp).ok()?.len() == 0 {
            let _ = std::fs::remove_file(&temp);
            return None;
        }
        if file.exists() {
            let _ = std::fs::remove_file(&file);
        }
        if std::fs::rename(&temp, &file).is_err() {
            let _ = std::fs::remove_file(&temp);
            return None;
        }
    }
    if !gdiplus_ready() {
        return None;
    }
    let path: Vec<u16> = file
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        let mut image = std::ptr::null_mut();
        if GdipLoadImageFromFile(path.as_ptr(), &mut image) != 0 || image.is_null() {
            return None;
        }
        let mut thumb = std::ptr::null_mut();
        let thumb_result = GdipGetImageThumbnail(
            image,
            40,
            40,
            &mut thumb,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        let _ = GdipDisposeImage(image);
        if thumb_result != 0 || thumb.is_null() {
            return None;
        }
        let mut bitmap = 0isize;
        let result = GdipCreateHBITMAPFromBitmap(thumb, &mut bitmap, 0x00161616);
        let _ = GdipDisposeImage(thumb);
        if result == 0 && bitmap != 0 {
            Some(bitmap)
        } else {
            None
        }
    }
}
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    Graphics::Gdi::{BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, PAINTSTRUCT},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowTextW, HMENU,
        IDYES, LWA_ALPHA, MB_ICONWARNING, MB_YESNO, MessageBoxW, SW_HIDE, SW_SHOW, SendMessageW,
        SetLayeredWindowAttributes, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE,
        WM_COMMAND, WM_LBUTTONUP, WM_PAINT, WS_CHILD, WS_EX_LAYERED, WS_VISIBLE,
    },
};
use windows::core::{PCWSTR, w};

const ADD: usize = 1500;
const CLOSE: usize = 1501;
const SAVE_BASE: usize = 1600;
const DELETE_BASE: usize = 1700;
const PLAY_BASE: usize = 1800;

struct Ui {
    hwnd: HWND,
    edits: Vec<HWND>,
}
thread_local! { static UI: RefCell<Option<Ui>> = const { RefCell::new(None) }; static CREATED: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) }; }

fn wz(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
fn child(
    parent: HWND,
    class: PCWSTR,
    title: &str,
    style: WINDOW_STYLE,
    ex: WINDOW_EX_STYLE,
    id: usize,
    x: i32,
    y: i32,
    w_: i32,
    h: i32,
) -> HWND {
    let title = wz(title);
    let hwnd = unsafe {
        CreateWindowExW(
            ex,
            class,
            PCWSTR(title.as_ptr()),
            WS_CHILD | WS_VISIBLE | style,
            x,
            y,
            w_,
            h,
            parent,
            HMENU(id as *mut c_void),
            GetModuleHandleW(None).unwrap_or_default(),
            None,
        )
        .unwrap_or_default()
    };
    if !hwnd.0.is_null() {
        CREATED.with(|items| items.borrow_mut().push(hwnd));
    }
    hwnd
}
fn timestamp(ts: u64) -> String {
    if ts == 0 {
        return "Chưa có thời gian cập nhật".into();
    }
    let days = (ts / 86400) as i64;
    let rem = ts % 86400;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += if month <= 2 { 1 } else { 0 };
    format!(
        "Cập nhật: {year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60
    )
}
fn destroy() {
    UI.with(|cell| {
        cell.borrow_mut().take();
    });
    CREATED.with(|items| {
        for hwnd in items.borrow_mut().drain(..).rev() {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    });
    AVATAR_BITMAPS.with(|items| {
        for bitmap in items.borrow_mut().drain(..) {
            unsafe {
                let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(
                    bitmap as *mut c_void,
                ));
            }
        }
    });
}
pub fn hide() {
    destroy();
}
/// True while the account sidebar panel is drawn on screen. The virtual-mouse
/// hover/click-through logic in main.rs must treat this like the cursor being
/// off the Roblox slot entirely, otherwise clicks on sidebar buttons get
/// swallowed as click-through to the real Roblox window underneath, since the
/// sidebar is only an overlay and doesn't shrink the slot's own geometry.
pub fn is_open() -> bool {
    UI.with(|cell| cell.borrow().is_some())
}
/// Đưa toàn bộ control của sidebar lên lại đầu Z-order. Mỗi lần đổi layout
/// lưới (1x1/2x1/3x3...), main.rs tạo/định lại vị trí các ô Slot, và những
/// cửa sổ đó luôn chen lên TRÊN các control có sẵn (kể cả sidebar) vì
/// CreateWindowExW luôn chèn ở đầu Z-order. Không gọi hàm này thì bất kỳ nút
/// sidebar nào trùng vùng với một ô Slot sẽ bị ô Slot đó che mất và nuốt click.
pub fn raise() {
    if !is_open() {
        return;
    }
    CREATED.with(|items| {
        for &hwnd in items.borrow().iter() {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                        | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
                        | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
                );
            }
        }
    });
}
pub fn show(parent: HWND) -> Result<(), String> {
    destroy();
    let accounts = account_profiles::load_accounts()?;
    let mut rc = RECT::default();
    unsafe {
        GetClientRect(parent, &mut rc).map_err(|e| e.to_string())?;
    }
    let width = (rc.right - rc.left).max(600);
    let height = (rc.bottom - rc.top).max(420);
    let panel_w = 430.min(width - 40);
    // Sit below the toolbar so our controls never land under it (the old
    // y=20 absolute positions used to collide with the "Hệ thống" button).
    let top_margin = ((56.0 * crate::scale_of(parent)).round() as i32 + 8).max(40);
    let body_h = (height - top_margin).max(200);
    // Dim only the area to the LEFT of the panel (the Roblox slots), and only
    // below the toolbar. Covering the panel's own rect too used to let this
    // translucent layer visually sit on top of the panel on some Windows
    // configurations, washing out the whole sidebar instead of just the
    // background behind it.
    let dim_w = (width - panel_w).max(0);
    let mut dim = child(
        parent,
        w!("STATIC"),
        "",
        WINDOW_STYLE(0),
        WS_EX_LAYERED,
        0,
        0,
        top_margin,
        dim_w,
        body_h,
    );
    if !dim.0.is_null() {
        unsafe {
            let _ = SetLayeredWindowAttributes(
                dim,
                windows::Win32::Foundation::COLORREF(0),
                145,
                LWA_ALPHA,
            );
        }
    } else {
        dim = child(
            parent,
            w!("STATIC"),
            "",
            WINDOW_STYLE(0x000A), // SS_BLACKFRAME fallback; see comment above.
            WINDOW_EX_STYLE(0),
            0,
            0,
            top_margin,
            dim_w,
            body_h,
        );
    }
    if dim.0.is_null() {
        return Err("Windows không tạo được cửa sổ phủ nền (CreateWindowExW thất bại).".into());
    }
    // Opaque light backdrop for the panel itself (SS_WHITERECT): a plain,
    // reliably-supported solid fill so the default black button/label text
    // stays readable without needing custom WM_CTLCOLOR handling.
    let panel = child(
        parent,
        w!("STATIC"),
        "",
        WINDOW_STYLE(0x0009),
        WINDOW_EX_STYLE(0),
        0,
        width - panel_w,
        top_margin,
        panel_w,
        body_h,
    );
    let _ = panel;
    child(
        parent,
        w!("STATIC"),
        "TÀI KHOẢN ROBLOX",
        WINDOW_STYLE(0),
        WINDOW_EX_STYLE(0),
        0,
        width - panel_w + 22,
        top_margin + 20,
        panel_w - 44,
        34,
    );
    child(
        parent,
        w!("BUTTON"),
        "+ Thêm tài khoản",
        WINDOW_STYLE(0),
        WINDOW_EX_STYLE(0),
        ADD,
        width - panel_w + 22,
        top_margin + 65,
        180,
        34,
    );
    child(
        parent,
        w!("BUTTON"),
        "Đóng",
        WINDOW_STYLE(0),
        WINDOW_EX_STYLE(0),
        CLOSE,
        width - 100,
        top_margin + 20,
        78,
        32,
    );
    let mut edits = Vec::new();
    let mut y = top_margin + 112;
    for (i, account) in accounts.iter().take(8).enumerate() {
        let card_h = 116;
        let avatar = account
            .display_name
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        let avatar_hwnd = child(
            parent,
            w!("STATIC"),
            &avatar,
            WINDOW_STYLE(0x000E), // SS_BITMAP
            WINDOW_EX_STYLE(0),
            0,
            width - panel_w + 22,
            y + 8,
            40,
            40,
        );
        if let Some(bitmap) = avatar_bitmap(account) {
            unsafe {
                let _ = SendMessageW(avatar_hwnd, 0x0172, WPARAM(0), LPARAM(bitmap));
            }
            AVATAR_BITMAPS.with(|items| items.borrow_mut().push(bitmap));
        }
        let detail = format!(
            "{}  ·  ID: {}\n{}",
            account.display_name,
            account.user_id,
            timestamp(account.updated_at)
        );
        child(
            parent,
            w!("STATIC"),
            &detail,
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
            0,
            width - panel_w + 66,
            y + 3,
            panel_w - 88,
            42,
        );
        let edit = child(
            parent,
            w!("EDIT"),
            &account.display_name,
            WINDOW_STYLE(0x0080),
            WINDOW_EX_STYLE(0),
            0,
            width - panel_w + 22,
            y + 51,
            panel_w - 44,
            25,
        );
        edits.push(edit);
        child(
            parent,
            w!("BUTTON"),
            "Lưu tên",
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
            SAVE_BASE + i,
            width - panel_w + 22,
            y + 82,
            112,
            27,
        );
        child(
            parent,
            w!("BUTTON"),
            "Xóa",
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
            DELETE_BASE + i,
            width - panel_w + 146,
            y + 82,
            78,
            27,
        );
        child(
            parent,
            w!("BUTTON"),
            "Mở Roblox",
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
            PLAY_BASE + i,
            width - panel_w + 234,
            y + 82,
            150,
            27,
        );
        y += card_h;
    }
    if accounts.is_empty() {
        child(
            parent,
            w!("STATIC"),
            "Chưa có tài khoản. Bấm Thêm tài khoản để đăng nhập Roblox.",
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
            0,
            width - panel_w + 22,
            top_margin + 120,
            panel_w - 44,
            60,
        );
    }
    UI.with(|cell| *cell.borrow_mut() = Some(Ui { hwnd: dim, edits }));
    Ok(())
}
pub fn handle_command(parent: HWND, id: usize) -> Option<String> {
    if id == ADD {
        let key = account_profiles::new_profile_key();
        let worker = key.clone();
        std::thread::spawn(move || {
            if let Err(e) =
                crate::account_login::open_profile(&worker, "https://www.roblox.com/login")
            {
                crate::log_event(&format!("Account login failed: {e}"));
            }
        });
        destroy();
        return Some(
            "Đã mở Roblox WebView2; đăng nhập thành công sẽ tự lưu hồ sơ và đóng cửa sổ.".into(),
        );
    }
    if id == CLOSE {
        destroy();
        return Some("Đã đóng danh sách tài khoản.".into());
    }
    if (SAVE_BASE..SAVE_BASE + 8).contains(&id) {
        let index = id - SAVE_BASE;
        let result = UI.with(|cell| {
            let borrowed = cell.borrow();
            let ui = borrowed.as_ref()?;
            let edit = *ui.edits.get(index)?;
            let mut buf = [0u16; 128];
            let len = unsafe { GetWindowTextW(edit, &mut buf) } as usize;
            Some(String::from_utf16_lossy(&buf[..len]))
        });
        if let Some(name) = result {
            return Some(match account_profiles::rename_account(index, &name) {
                Ok(()) => {
                    let _ = show(parent);
                    format!("Đã đổi tên tài khoản thành {name}.")
                }
                Err(e) => format!("Không đổi được tên tài khoản: {e}"),
            });
        }
    }
    if (PLAY_BASE..PLAY_BASE + 8).contains(&id) {
        let index = id - PLAY_BASE;
        let accounts = account_profiles::load_accounts().ok()?;
        let account = accounts.get(index)?;
        let profile_key = account.profile_key.clone();
        let name = account.display_name.clone();
        std::thread::spawn(move || {
            if let Err(e) = crate::account_login::open_account_browser(
                &profile_key,
                "https://www.roblox.com/home",
            ) {
                crate::log_event(&format!("Could not open saved Roblox profile: {e}"));
            }
        });
        return Some(format!(
            "Đã mở hồ sơ {name}. Bấm Play trên trang Roblox để khởi chạy Player; Hub sẽ tự nhận cửa sổ mới nếu Roblox cho phép."
        ));
    }
    if (DELETE_BASE..DELETE_BASE + 8).contains(&id) {
        let index = id - DELETE_BASE;
        let accounts = account_profiles::load_accounts().ok()?;
        let account = accounts.get(index)?;
        let prompt = wz(&format!(
            "Xóa tài khoản {} khỏi Roblox Hub?",
            account.display_name
        ));
        let title = wz("Xác nhận xóa");
        let answer = unsafe {
            MessageBoxW(
                parent,
                PCWSTR(prompt.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_YESNO | MB_ICONWARNING,
            )
        };
        if answer != IDYES {
            return Some("Đã hủy thao tác xóa.".into());
        }
        return Some(match account_profiles::delete_account(index) {
            Ok(removed) => {
                if let Ok(folder) = account_profiles::user_data_dir(&removed.profile_key) {
                    let _ = std::fs::remove_dir_all(folder);
                }
                let _ = show(parent);
                format!("Đã xóa tài khoản {}.", removed.display_name)
            }
            Err(e) => format!("Không xóa được tài khoản: {e}"),
        });
    }
    None
}
