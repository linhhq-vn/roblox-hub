use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_INVALID_HANDLE, GetLastError, HANDLE,
};
use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
use windows::core::{PCWSTR, w};

/// Giữ 2 tên khóa của Roblox suốt thời gian hub chạy để Roblox cho phép mở nhiều cửa sổ:
/// "ROBLOX_singletonMutex" (tên cũ) và "ROBLOX_singletonEvent" (bản Roblox hiện tại còn kiểm tra).
/// Tên "...Event" được hub cố ý tạo dưới dạng MUTEX để Roblox không tạo được event cùng tên.
pub struct RobloxMutexGuard {
    mutex: HANDLE,
    /// None = Roblox đang chạy đã tạo event này trước, hub chưa chiếm được.
    event: Option<HANDLE>,
    /// true nếu đã có chương trình khác (thường là Roblox) giữ khóa trước hub.
    pub already_existed: bool,
}

unsafe impl Send for RobloxMutexGuard {}
unsafe impl Sync for RobloxMutexGuard {}

/// Trả về (handle, đã tồn tại trước).
fn create(name: PCWSTR, own: bool) -> windows::core::Result<(HANDLE, bool)> {
    unsafe {
        let handle = CreateMutexW(None, own, name)?;
        let existed = GetLastError() == ERROR_ALREADY_EXISTS;
        if own && existed {
            // Đã có sẵn: thử lấy quyền sở hữu nếu đang không ai giữ (không chờ).
            let _ = WaitForSingleObject(handle, 0);
        }
        Ok((handle, existed))
    }
}

impl RobloxMutexGuard {
    // Hub phải LÀM CHỦ mutex (không chỉ tạo ra), nếu không cửa sổ Roblox đầu sẽ giành lấy.
    pub fn acquire() -> Result<Self, String> {
        let (mutex, existed) = create(w!("ROBLOX_singletonMutex"), true)
            .map_err(|e| format!("Failed to create mutex: {e}"))?;
        let mut guard = Self {
            mutex,
            event: None,
            already_existed: existed,
        };
        if !guard.claim_event()? {
            guard.already_existed = true;
        }
        Ok(guard)
    }

    /// Thử chiếm "ROBLOX_singletonEvent" nếu chưa chiếm được. Trả về true nếu hub đang giữ nó.
    pub fn claim_event(&mut self) -> Result<bool, String> {
        if self.event.is_some() {
            return Ok(true);
        }
        match create(w!("ROBLOX_singletonEvent"), false) {
            Ok((handle, _)) => {
                self.event = Some(handle);
                Ok(true)
            }
            // Tên đang là một EVENT (do Roblox tạo) nên không tạo mutex trùng tên được.
            Err(e) if e.code() == ERROR_INVALID_HANDLE.to_hresult() => Ok(false),
            Err(e) => Err(format!("Failed to claim singleton event: {e}")),
        }
    }
}

impl Drop for RobloxMutexGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.mutex);
            if let Some(event) = self.event {
                let _ = CloseHandle(event);
            }
        }
    }
}
