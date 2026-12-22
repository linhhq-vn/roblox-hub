//! Phóng to một ô ra toàn lưới (bấm đúp thanh tiêu đề).

use std::cell::Cell;

use super::*;

thread_local! {
    /// Cửa sổ Roblox đang được phóng to (0 = không). Nhớ theo cửa sổ nên đổi chỗ ô không ảnh hưởng.
    static MAXED: Cell<isize> = const { Cell::new(0) };
}

pub fn maxed() -> isize {
    MAXED.get()
}

/// Cửa sổ này đang bị ô phóng to che mất.
pub fn covered(raw: isize) -> bool {
    let m = MAXED.get();
    m != 0 && m != raw
}

pub fn clear() {
    MAXED.set(0);
}

/// Ô của cửa sổ đang phóng to. Cửa sổ đó không còn trong lưới thì thu về.
pub fn maxed_slot(st: &HubState) -> Option<usize> {
    let slot = st
        .embedded
        .iter()
        .find(|e| e.hwnd == MAXED.get())
        .map(|e| e.slot);
    if slot.is_none() {
        MAXED.set(0);
    }
    slot
}

/// Đổi ô phóng to. Trả chuột ảo trước, nếu không cửa sổ cũ còn nằm lại dưới hub.
fn set(st: &mut HubState, raw: isize) {
    let staged = VM_WIN.get();
    if staged != 0 {
        vm_place(staged, false);
    }
    vm_reset();
    MAXED.set(raw);
    layout(st);
}

/// Bấm đúp thanh tiêu đề ô: phóng to, bấm đúp lần nữa thì thu về.
pub fn toggle(slot: HWND) {
    let idx = unsafe { GetWindowLongPtrW(slot, GWLP_USERDATA) } as usize;
    with_state(|st| {
        let Some(raw) = st.embedded.iter().find(|e| e.slot == idx).map(|e| e.hwnd) else {
            return;
        };
        if MAXED.get() == raw {
            st.status = format!("Đã thu Slot {:02} về lưới", idx + 1);
            set(st, 0);
        } else {
            st.status = format!(
                "Phóng to Slot {:02} · bấm đúp thanh tiêu đề để thu về",
                idx + 1
            );
            set(st, raw);
        }
    });
}

/// Ctrl+số khi đang phóng to: chuyển ô phóng to sang cửa sổ đó.
pub fn follow(raw: isize) {
    if MAXED.get() != 0 && MAXED.get() != raw {
        with_state(|st| {
            if let Some(slot) = st.embedded.iter().find(|e| e.hwnd == raw).map(|e| e.slot) {
                st.status = format!("Phóng to Slot {:02} · bấm đúp thanh tiêu đề để thu về", slot + 1);
                set(st, raw);
            }
        });
    }
}

/// Đỗ cửa sổ kiểu Neo của ô bị che ra ngoài màn hình (không ẩn, để không kẹt ở trạng thái ẩn).
pub fn park(h: HWND) {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return;
        }
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN) - (r.right - r.left + 64);
        if r.left == x {
            return;
        }
        let _ = SetWindowPos(
            h,
            HWND::default(),
            x,
            r.top,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}
