//! Chụp ảnh một ô, lưu PNG vào Pictures\RobloxHub\<tên tài khoản>.

use std::sync::Mutex;

use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::Graphics::GdiPlus as gp;
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Pictures, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, IsHungAppWindow};

use super::*;

/// Kết quả chờ luồng giao diện đọc.
static DONE: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn pictures() -> Option<std::path::PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const c_void));
        path.map(std::path::PathBuf::from)
    }
}

/// Tên thư mục hợp lệ trên Windows.
fn safe_name(name: &str) -> String {
    let out: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let out = out.trim_end_matches(['.', ' ']);
    if out.is_empty() {
        "Khac".into()
    } else {
        out.into()
    }
}

pub(crate) fn file_name() -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(&mut t) };
    // năm, tháng, thứ, ngày, giờ, phút, giây, mili giây
    format!(
        "{}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}.png",
        t[0], t[1], t[3], t[4], t[5], t[6], t[7]
    )
}

/// Bấm nút Chụp trên thanh tiêu đề ô.
pub fn take(slot: HWND) {
    take_slot(unsafe { GetWindowLongPtrW(slot, GWLP_USERDATA) } as usize);
}

/// Chụp mọi ô đang có cửa sổ.
pub fn take_all() {
    let used: Vec<usize> =
        with_state_ref(|st| st.embedded.iter().map(|e| e.slot).collect()).unwrap_or_default();
    if used.is_empty() {
        set_status("Chưa có ô nào để chụp".into());
    }
    used.into_iter().for_each(take_slot);
}

fn take_slot(idx: usize) {
    let Some(raw) =
        with_state_ref(|st| st.embedded.iter().find(|e| e.slot == idx).map(|e| e.hwnd)).flatten()
    else {
        return;
    };
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd_of(raw), Some(&mut pid));
    }
    let name = ACCOUNT_PIDS
        .with(|m| m.borrow().get(&pid).cloned())
        .unwrap_or_else(|| format!("Roblox PID {pid}"));
    // Chụp ở luồng riêng: Roblox bận thì hub không đứng theo.
    std::thread::spawn(move || {
        let text = match save(raw, &name) {
            Ok(path) => {
                log_event(&format!("Đã chụp Slot {:02}", idx + 1));
                format!("Đã lưu ảnh: {}", path.display())
            }
            Err(e) => format!("Không chụp được Slot {:02}: {e}", idx + 1),
        };
        DONE.lock().unwrap_or_else(|e| e.into_inner()).push(text);
    });
}

/// Gọi từ bộ hẹn giờ: đưa kết quả lên thanh trạng thái.
pub fn poll() {
    let done = std::mem::take(&mut *DONE.lock().unwrap_or_else(|e| e.into_inner()));
    for text in done {
        set_status(text);
    }
}

fn save(raw: isize, name: &str) -> Result<std::path::PathBuf, String> {
    let dir = pictures()
        .ok_or("không tìm thấy thư mục Pictures")?
        .join("RobloxHub")
        .join(safe_name(name));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(file_name());
    let h = hwnd_of(raw);
    unsafe {
        if IsHungAppWindow(h).as_bool() {
            return Err("Roblox đang không phản hồi".into());
        }
        let mut rc = RECT::default();
        GetClientRect(h, &mut rc).map_err(|e| e.to_string())?;
        if rc.right <= 0 || rc.bottom <= 0 {
            return Err("cửa sổ chưa có hình".into());
        }
        let screen = gdi::GetDC(HWND::default());
        let dc = gdi::CreateCompatibleDC(screen);
        let bmp = gdi::CreateCompatibleBitmap(screen, rc.right, rc.bottom);
        let old = gdi::SelectObject(dc, bmp);
        // 1 = PW_CLIENTONLY, 2 = PW_RENDERFULLCONTENT (lấy được cả hình DirectX).
        let drawn = PrintWindow(h, dc, PRINT_WINDOW_FLAGS(1 | 2)).as_bool();
        gdi::SelectObject(dc, old);
        let result = if drawn {
            write_png(bmp, &path)
        } else {
            Err("Windows không trả về hình".into())
        };
        let _ = gdi::DeleteObject(bmp);
        let _ = gdi::DeleteDC(dc);
        gdi::ReleaseDC(HWND::default(), screen);
        result.map(|_| path)
    }
}

unsafe fn write_png(bmp: gdi::HBITMAP, path: &std::path::Path) -> Result<(), String> {
    // Bộ mã hóa PNG có sẵn của GDI+.
    let png = windows::core::GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
    let file = wide_z(&path.to_string_lossy());
    unsafe {
        let mut token = 0usize;
        let input = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        if gp::GdiplusStartup(&mut token, &input, std::ptr::null_mut()) != gp::Ok {
            return Err("không khởi động được GDI+".into());
        }
        let mut image: *mut gp::GpBitmap = std::ptr::null_mut();
        let mut status =
            gp::GdipCreateBitmapFromHBITMAP(bmp, gdi::HPALETTE::default(), &mut image);
        if status == gp::Ok {
            status = gp::GdipSaveImageToFile(
                image.cast(),
                PCWSTR(file.as_ptr()),
                &png,
                std::ptr::null(),
            );
            gp::GdipDisposeImage(image.cast());
        }
        gp::GdiplusShutdown(token);
        if status == gp::Ok {
            Ok(())
        } else {
            Err(format!("không ghi được file (GDI+ {})", status.0))
        }
    }
}
