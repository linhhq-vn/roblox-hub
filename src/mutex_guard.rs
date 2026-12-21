use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::PCWSTR;

/// Giữ mutex "ROBLOX_singletonMutex" suốt thời gian hub chạy để Roblox cho phép mở nhiều cửa sổ.
pub struct RobloxMutexGuard {
    handle: HANDLE,
    /// true nếu mutex đã tồn tại trước khi hub tạo (tức là đã có Roblox chạy trước hub).
    pub already_existed: bool,
}

unsafe impl Send for RobloxMutexGuard {}
unsafe impl Sync for RobloxMutexGuard {}

impl RobloxMutexGuard {
    pub fn acquire() -> Result<Self, String> {
        let name: Vec<u16> = "ROBLOX_singletonMutex\0".encode_utf16().collect();
        unsafe {
            let handle = CreateMutexW(None, true, PCWSTR(name.as_ptr()))
                .map_err(|e| format!("Failed to create mutex: {e}"))?;
            // ERROR_ALREADY_EXISTS = 183
            let already_existed = GetLastError().0 == 183;
            Ok(Self {
                handle,
                already_existed,
            })
        }
    }
}

impl Drop for RobloxMutexGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}
