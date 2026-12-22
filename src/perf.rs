//! RAM/CPU từng cửa sổ, chế độ tiết kiệm cho ô không dùng, và tự vào lại khi Roblox sập.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading as th;
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

use super::*;

/// Tối đa số lần tự mở lại một acc trong WINDOW.
const MAX_REJOIN: usize = 3;
const WINDOW: Duration = Duration::from_secs(30 * 60);

static CRASHED: Mutex<Vec<String>> = Mutex::new(Vec::new());

thread_local! {
    /// PID -> (thời gian CPU đã dùng, lúc đo, chữ hiển thị).
    static USAGE: RefCell<HashMap<u32, (u64, Instant, String)>> = RefCell::new(HashMap::new());
    /// PID đang bị hạ ưu tiên.
    static SLOWED: RefCell<std::collections::HashSet<u32>> = RefCell::new(Default::default());
    static HISTORY: RefCell<HashMap<String, Vec<Instant>>> = RefCell::new(HashMap::new());
    static DUE: RefCell<Vec<(String, Instant)>> = const { RefCell::new(Vec::new()) };
    static TICK: Cell<u32> = const { Cell::new(0) };
}

pub fn saver() -> bool {
    ini_get("saver").as_deref() == Some("1")
}

pub fn rejoin() -> bool {
    ini_get("rejoin").as_deref() == Some("1")
}

pub fn toggle_saver() {
    ini_set("saver", if saver() { "0" } else { "1" });
}

pub fn toggle_rejoin() {
    ini_set("rejoin", if rejoin() { "0" } else { "1" });
    DUE.with(|d| d.borrow_mut().clear());
}

pub fn crashed(name: String) {
    CRASHED.lock().unwrap_or_else(|e| e.into_inner()).push(name);
}

pub fn usage(pid: u32) -> Option<String> {
    USAGE.with(|u| u.borrow().get(&pid).map(|v| v.2.clone()))
}

/// Hình thanh RAM nhỏ (bo mạch, chip, chân cắm), rộng 16 x cao 10 theo tỉ lệ `s`.
pub fn ram_icon(hdc: gdi::HDC, x: i32, mid: i32, s: f32) {
    let px = |v: f32| (v * s).round() as i32;
    let top = mid - px(5.0);
    let block = |l: f32, t: f32, w: f32, h: f32, color| {
        let r = RECT {
            left: x + px(l),
            top: top + px(t),
            right: x + px(l + w),
            bottom: top + px(t + h),
        };
        unsafe { fill(hdc, &r, color) };
    };
    block(0.0, 0.0, 16.0, 8.0, c_accent());
    for i in 0..3 {
        block(2.0 + 4.5 * i as f32, 2.0, 3.0, 4.0, c_panel());
    }
    for i in 0..5 {
        block(1.0 + 3.0 * i as f32, 8.0, 2.0, 2.0, c_accent());
    }
}

fn open(pid: u32, access: th::PROCESS_ACCESS_RIGHTS) -> Option<HANDLE> {
    unsafe { th::OpenProcess(access, false, pid).ok() }
}

fn measure(pid: u32) {
    let Some(process) = open(pid, th::PROCESS_QUERY_LIMITED_INFORMATION) else {
        return;
    };
    let mut times = [FILETIME::default(); 4];
    let mut memory = PROCESS_MEMORY_COUNTERS::default();
    let [created, exited, kernel, user] = &mut times;
    let ok = unsafe {
        let ok = th::GetProcessTimes(process, created, exited, kernel, user).is_ok()
            && K32GetProcessMemoryInfo(
                process,
                &mut memory,
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            )
            .as_bool();
        let _ = CloseHandle(process);
        ok
    };
    if !ok {
        return;
    }
    let as_u64 = |t: &FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
    let used = as_u64(&times[2]) + as_u64(&times[3]);
    let now = Instant::now();
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    USAGE.with(|u| {
        let mut u = u.borrow_mut();
        // FILETIME tính bằng 100 ns.
        let cpu = u.get(&pid).map_or(0.0, |(before, at, _)| {
            used.saturating_sub(*before) as f64 / 1e7 / now.duration_since(*at).as_secs_f64() / cores
                * 100.0
        });
        let gb = memory.WorkingSetSize as f64 / (1u64 << 30) as f64;
        u.insert(pid, (used, now, format!("{gb:.1} GB · {cpu:.0}%")));
    });
}

/// Hạ hoặc trả lại mức ưu tiên và chế độ tiết kiệm điện (EcoQoS) của một tiến trình.
fn set_slow(pid: u32, slow: bool) -> bool {
    let Some(process) = open(pid, th::PROCESS_SET_INFORMATION) else {
        return false;
    };
    let state = th::PROCESS_POWER_THROTTLING_STATE {
        Version: th::PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: th::PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: if slow {
            th::PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
    };
    unsafe {
        let class = if slow {
            th::BELOW_NORMAL_PRIORITY_CLASS
        } else {
            th::NORMAL_PRIORITY_CLASS
        };
        let ok = th::SetPriorityClass(process, class).is_ok();
        let _ = th::SetProcessInformation(
            process,
            th::ProcessPowerThrottling,
            &state as *const _ as *const std::ffi::c_void,
            std::mem::size_of_val(&state) as u32,
        );
        let _ = CloseHandle(process);
        ok
    }
}

/// Trả mọi tiến trình về bình thường (khi tắt chế độ hoặc thoát hub).
pub fn restore() {
    for pid in SLOWED.with(|s| std::mem::take(&mut *s.borrow_mut())) {
        set_slow(pid, false);
    }
}

fn pid_of(raw: isize) -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd_of(raw), Some(&mut pid));
    }
    pid
}

/// Gọi mỗi giây.
pub fn tick() {
    TICK.set(TICK.get().wrapping_add(1));
    let Some((windows, slots)) = with_state_ref(|st| {
        let windows: Vec<isize> = st.embedded.iter().map(|e| e.hwnd).collect();
        let slots: Vec<_> = st.embedded.iter().map(|e| st.slots[e.slot]).collect();
        (windows, slots)
    }) else {
        return;
    };

    // Ô đang dùng: ô đang rê chuột, nếu không thì ô nhận phím gần nhất.
    let active = [LAST_HOVER.get(), LAST_FOCUS.get()]
        .into_iter()
        .find(|h| windows.contains(h))
        .map(pid_of);
    // Cửa sổ đã tách khỏi ô thì trả về bình thường.
    let shown: Vec<u32> = windows.iter().map(|&w| pid_of(w)).collect();
    SLOWED.with(|s| {
        s.borrow_mut().retain(|&pid| {
            let keep = shown.contains(&pid);
            if !keep {
                set_slow(pid, false);
            }
            keep
        })
    });
    if saver() {
        for &w in &windows {
            let pid = pid_of(w);
            let want = Some(pid) != active;
            if SLOWED.with(|s| s.borrow().contains(&pid)) != want && set_slow(pid, want) {
                SLOWED.with(|s| {
                    let mut s = s.borrow_mut();
                    if want {
                        s.insert(pid);
                    } else {
                        s.remove(&pid);
                    }
                });
            }
        }
    } else {
        restore();
    }

    if TICK.get() % 3 == 0 {
        for &w in &windows {
            measure(pid_of(w));
        }
        // Chỉ vẽ lại thanh tiêu đề ô.
        for slot in slots {
            let mut rc = RECT::default();
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(slot, &mut rc);
                rc.bottom = (40.0 * scale_of(slot)) as i32;
                let _ = gdi::InvalidateRect(slot, Some(&rc), false);
            }
        }
    }
    check_rejoin();
}

fn check_rejoin() {
    let crashed = std::mem::take(&mut *CRASHED.lock().unwrap_or_else(|e| e.into_inner()));
    let now = Instant::now();
    for name in crashed {
        tray::notify(hwnd_of(VM_MAIN.get()), &format!("{name}: Roblox bị sập"));
        if !rejoin() {
            continue;
        }
        let tries = HISTORY.with(|h| {
            let mut h = h.borrow_mut();
            let list = h.entry(name.clone()).or_default();
            list.retain(|t| now.duration_since(*t) < WINDOW);
            list.push(now);
            list.len()
        });
        if tries > MAX_REJOIN {
            let text = format!("{name}: sập quá {MAX_REJOIN} lần trong 30 phút, không tự mở nữa");
            log_event(&text);
            set_status(text);
            continue;
        }
        let wait = 15 * tries as u64;
        let text = format!("{name}: Roblox sập, mở lại sau {wait} giây (lần {tries}/{MAX_REJOIN})");
        log_event(&text);
        set_status(text);
        DUE.with(|d| d.borrow_mut().push((name, now + Duration::from_secs(wait))));
    }
    let ready: Vec<String> = DUE.with(|d| {
        let mut d = d.borrow_mut();
        let ready = d.iter().filter(|x| x.1 <= now).map(|x| x.0.clone()).collect();
        d.retain(|x| x.1 > now);
        ready
    });
    if ready.is_empty() {
        return;
    }
    let list: Vec<_> = accounts::list()
        .into_iter()
        .filter(|a| ready.contains(&a.name) && sidebar::can_launch(a.id))
        .collect();
    if !list.is_empty() {
        start_accounts(list);
    }
}
