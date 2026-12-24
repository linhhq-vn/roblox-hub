//! Âm lượng theo ô: tắt tiếng mọi cửa sổ Roblox đã nhúng, chỉ để tiếng ô đang rê chuột.
//! Việc gọi Core Audio chạy ở luồng riêng để không làm trễ hook chuột.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::JoinHandle;

use windows::Win32::Media::Audio as au;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::core::Interface;

use super::*;

#[derive(Clone, Default, PartialEq)]
struct Want {
    on: bool,
    /// PID của các cửa sổ đang nằm trong ô.
    managed: HashSet<u32>,
    /// PID được nghe tiếng (0 = không ô nào).
    audible: u32,
    /// Ẩn nhanh: tắt tiếng mọi Roblox.
    all: bool,
}

enum Cmd {
    Set(Want),
    Quit,
}

thread_local! {
    static WORKER: RefCell<Option<(Sender<Cmd>, JoinHandle<()>)>> = const { RefCell::new(None) };
    static LAST: RefCell<Want> = RefCell::new(Want::default());
    static ENABLED: Cell<Option<bool>> = const { Cell::new(None) };
    static SILENT: Cell<bool> = const { Cell::new(false) };
}

/// Tắt tiếng mọi Roblox cho tới khi hub hiện lại.
pub fn silence() {
    SILENT.set(true);
}

/// Nhớ trong bộ nhớ vì được hỏi mỗi 30 ms.
pub fn enabled() -> bool {
    ENABLED.get().unwrap_or_else(|| {
        let on = ini_get("am_theo_o").as_deref() == Some("1");
        ENABLED.set(Some(on));
        on
    })
}

pub fn toggle() {
    let on = !enabled();
    ENABLED.set(Some(on));
    ini_set("am_theo_o", if on { "1" } else { "0" });
}

/// Còn file này nghĩa là hub đã tắt tiếng Roblox mà chưa chắc đã bật lại.
/// Windows nhớ trạng thái tắt tiếng theo chương trình, nên phải trả lại kể cả sau khi hub bị tắt ngang.
fn marker() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("roblox-hub.audio"))
}

pub fn start() {
    let (tx, rx) = mpsc::channel::<Cmd>();
    let handle = std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut want = Want::default();
        loop {
            // Không có lệnh mới thì 0,5 giây áp lại một lần: Roblox tạo phiên âm thanh trễ.
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(Cmd::Set(w)) => want = w,
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => break,
            }
            apply(&want);
        }
        apply(&Want::default());
    });
    WORKER.with(|w| *w.borrow_mut() = Some((tx, handle)));
}

/// Gọi khi thoát hub: bật tiếng lại cho mọi Roblox rồi mới đi.
pub fn shutdown() {
    if let Some((tx, handle)) = WORKER.with(|w| w.borrow_mut().take()) {
        let _ = tx.send(Cmd::Quit);
        let _ = handle.join();
    }
}

/// Cửa sổ Roblox của ô đang ở dưới con trỏ. None = đang ở khe giữa hai ô, giữ nguyên.
fn hovered() -> Option<isize> {
    // Chuột ảo đặt con trỏ thật ở chỗ khác, nên phải hỏi nó đang ở ô nào.
    if VM_ACTIVE.get() {
        return Some(VM_WIN.get());
    }
    if VM_GAP.get().is_some() {
        return None;
    }
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_err() {
            return Some(0);
        }
        let under = WindowFromPoint(pt);
        if under.is_invalid() {
            return Some(0);
        }
        let root = GetAncestor(under, GA_ROOT);
        with_state_ref(|st| {
            if hub_hidden(st.main)
                || (root != st.main && !st.embedded.iter().any(|e| hwnd_of(e.hwnd) == root))
            {
                return 0;
            }
            st.embedded
                .iter()
                .filter(|e| !panes::covered(e.hwnd))
                .find(|e| {
                    let mut r = RECT::default();
                    GetWindowRect(st.slots[e.slot], &mut r).is_ok() && point_in(&r, pt)
                })
                .map_or(0, |e| e.hwnd)
        })
    }
}

/// Gọi từ bộ hẹn giờ 30 ms.
pub fn poll() {
    let on = enabled();
    let mut want = Want {
        on,
        ..Default::default()
    };
    // Hub hiện lại (bằng phím tắt hay từ khay) thì có tiếng lại.
    if SILENT.get() && with_state_ref(|st| hub_hidden(st.main)) == Some(false) {
        SILENT.set(false);
    }
    if SILENT.get() {
        want.on = true;
        want.all = true;
    } else if on {
        let pid_of = |raw: isize| {
            let mut pid = 0u32;
            unsafe {
                GetWindowThreadProcessId(hwnd_of(raw), Some(&mut pid));
            }
            pid
        };
        let Some(managed) = with_state_ref(|st| {
            st.embedded
                .iter()
                .map(|e| pid_of(e.hwnd))
                .collect::<HashSet<u32>>()
        }) else {
            return;
        };
        want.managed = managed;
        want.audible = match hovered() {
            Some(0) => 0,
            Some(win) => pid_of(win),
            None => LAST.with(|l| l.borrow().audible),
        };
    }
    if LAST.with(|l| *l.borrow() == want) {
        return;
    }
    LAST.with(|l| *l.borrow_mut() = want.clone());
    WORKER.with(|w| {
        if let Some((tx, _)) = w.borrow().as_ref() {
            let _ = tx.send(Cmd::Set(want));
        }
    });
}

fn apply(want: &Want) {
    let marker = marker();
    let dirty = marker.as_ref().is_some_and(|p| p.exists());
    if !want.on && !dirty {
        return;
    }
    let Some(roblox) = roblox_watch::roblox_pids().filter(|p| !p.is_empty()) else {
        // Không có Roblox nào: giữ file đánh dấu để lần sau bật tiếng lại.
        return;
    };
    // Ghi dấu trước khi tắt tiếng, lỡ hub bị tắt ngang giữa chừng.
    if want.on
        && !dirty
        && let Some(p) = &marker
    {
        let _ = std::fs::write(p, "");
    }
    match unsafe { set_mutes(want, &roblox) } {
        Ok(found) => {
            if !want.on
                && found > 0
                && let Some(p) = &marker
            {
                let _ = std::fs::remove_file(p);
            }
        }
        Err(e) => {
            static LOGGED: std::sync::Once = std::sync::Once::new();
            LOGGED.call_once(|| log_event(&format!("Lỗi chỉnh âm lượng: {e}")));
        }
    }
}

/// Trả về số phiên âm thanh Roblox đã chỉnh được.
unsafe fn set_mutes(want: &Want, roblox: &HashSet<u32>) -> windows::core::Result<usize> {
    let mut found = 0;
    unsafe {
        let list: au::IMMDeviceEnumerator =
            CoCreateInstance(&au::MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = list.EnumAudioEndpoints(au::eRender, au::DEVICE_STATE_ACTIVE)?;
        // Duyệt mọi thiết bị phát: Roblox có thể không dùng thiết bị mặc định.
        for d in 0..devices.GetCount()? {
            // Một thiết bị lỗi thì bỏ qua, không làm hỏng các thiết bị còn lại.
            let Ok(sessions) = devices
                .Item(d)
                .and_then(|x| x.Activate::<au::IAudioSessionManager2>(CLSCTX_ALL, None))
                .and_then(|m| m.GetSessionEnumerator())
            else {
                continue;
            };
            for i in 0..sessions.GetCount()? {
                let Ok(control) = sessions
                    .GetSession(i)
                    .and_then(|s| s.cast::<au::IAudioSessionControl2>())
                else {
                    continue;
                };
                let Ok(pid) = control.GetProcessId() else {
                    continue;
                };
                if !roblox.contains(&pid) {
                    continue;
                }
                let Ok(volume) = control.cast::<au::ISimpleAudioVolume>() else {
                    continue;
                };
                // Cửa sổ đã tách khỏi ô (hoặc tính năng tắt) thì có tiếng như thường.
                let mute = want.all
                    || (want.on && want.managed.contains(&pid) && pid != want.audible);
                if volume.GetMute().is_ok_and(|m| m.as_bool() == mute)
                    || volume.SetMute(mute, std::ptr::null()).is_ok()
                {
                    found += 1;
                }
            }
        }
    }
    Ok(found)
}
