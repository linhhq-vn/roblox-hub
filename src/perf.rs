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
    static USAGE: RefCell<HashMap<u32, (u64, Instant, String, u64)>> = RefCell::new(HashMap::new());
    /// PID đang bị hạ ưu tiên.
    static SLOWED: RefCell<std::collections::HashSet<u32>> = RefCell::new(Default::default());
    static HISTORY: RefCell<HashMap<String, Vec<Instant>>> = RefCell::new(HashMap::new());
    static DUE: RefCell<Vec<(String, Instant)>> = const { RefCell::new(Vec::new()) };
    /// PID đã vượt ngưỡng RAM.
    static OVER: RefCell<std::collections::HashSet<u32>> = RefCell::new(Default::default());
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
        let cpu = u.get(&pid).map_or(0.0, |(before, at, _, _)| {
            used.saturating_sub(*before) as f64 / 1e7 / now.duration_since(*at).as_secs_f64() / cores
                * 100.0
        });
        let gb = memory.WorkingSetSize as f64 / (1u64 << 30) as f64;
        let mb = memory.WorkingSetSize as u64 >> 20;
        u.insert(pid, (used, now, format!("{gb:.1} GB · {cpu:.0}%"), mb));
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
        check_memory(&shown);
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

/// Ngưỡng cảnh báo RAM của một cửa sổ, tính bằng MB; 0 = tắt.
pub fn limit_mb() -> u64 {
    ini_get("canh_bao_ram").and_then(|v| v.parse().ok()).unwrap_or(0)
}

pub fn set_limit_mb(mb: u64) {
    ini_set("canh_bao_ram", &mb.to_string());
    let shown: Vec<u32> = with_state_ref(|st| st.embedded.iter().map(|e| pid_of(e.hwnd)).collect())
        .unwrap_or_default();
    check_memory(&shown);
}

/// Đã vượt thì phải xuống dưới 90% ngưỡng mới hết đỏ, để không nhấp nháy quanh ngưỡng.
fn is_over(mb: u64, limit: u64, was: bool) -> bool {
    limit > 0 && (mb > limit || (was && mb * 10 > limit * 9))
}

#[test]
fn memory_threshold() {
    assert!(is_over(2100, 2048, false));
    assert!(is_over(1900, 2048, true));
    assert!(!is_over(1900, 2048, false));
    assert!(!is_over(9000, 0, true));
}

fn check_memory(shown: &[u32]) {
    let limit = limit_mb();
    let mut changed = false;
    for &pid in shown {
        let mb = USAGE.with(|u| u.borrow().get(&pid).map_or(0, |v| v.3));
        let was = OVER.with(|o| o.borrow().contains(&pid));
        let now = is_over(mb, limit, was);
        if now == was {
            continue;
        }
        changed = true;
        OVER.with(|o| {
            let mut o = o.borrow_mut();
            if now {
                o.insert(pid);
            } else {
                o.remove(&pid);
            }
        });
        if now {
            let name = ACCOUNT_PIDS
                .with(|m| m.borrow().get(&pid).cloned())
                .unwrap_or_else(|| format!("PID {pid}"));
            let text = format!("{name}: Roblox dùng {:.1} GB RAM", mb as f32 / 1024.0);
            log_event(&text);
            tray::notify(hwnd_of(VM_MAIN.get()), &text);
            set_status(text);
        }
    }
    OVER.with(|o| o.borrow_mut().retain(|p| shown.contains(p)));
    if changed {
        with_state(layout);
    }
}

pub fn slot_over(idx: usize) -> bool {
    let pid = with_state_ref(|st| st.embedded.iter().find(|e| e.slot == idx).map(|e| pid_of(e.hwnd)))
        .flatten();
    pid.is_some_and(|p| OVER.with(|o| o.borrow().contains(&p)))
}

/// Nút "Mở lại" trên ô: đóng Roblox của ô đó rồi mở lại sau vài giây, vào đúng ô cũ.
pub fn reopen(slot: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::WindowsAndMessaging as wm;
    let idx = unsafe { GetWindowLongPtrW(slot, GWLP_USERDATA) } as usize;
    let Some(pid) = with_state_ref(|st| st.embedded.iter().find(|e| e.slot == idx).map(|e| pid_of(e.hwnd)))
        .flatten()
    else {
        return;
    };
    let name = ACCOUNT_PIDS.with(|m| m.borrow().get(&pid).cloned());
    if let Some(n) = &name
        && !accounts::list().iter().any(|a| a.name == *n && sidebar::can_launch(a.id))
    {
        set_status(format!("{n}: cần đăng nhập lại hoặc xác minh, chưa đóng game"));
        return;
    }
    let answer = unsafe {
        wm::MessageBoxW(
            hwnd_of(VM_MAIN.get()),
            windows::core::w!("Đóng rồi mở lại Roblox ở ô này? Game chưa lưu sẽ mất."),
            windows::core::w!("Roblox Hub"),
            wm::MB_YESNO | wm::MB_ICONQUESTION,
        )
    };
    // Trong lúc hỏi, Roblox có thể đã tự đóng.
    let alive = roblox_watch::roblox_pids().is_some_and(|p| p.contains(&pid));
    if answer != wm::IDYES || !alive || !close_pid(pid) {
        return;
    }
    vm_reset();
    if let Some(n) = &name {
        workspace::want(n, idx);
    }
    // Tên rỗng = cửa sổ mở bằng Roblox.
    DUE.with(|d| {
        d.borrow_mut()
            .push((name.unwrap_or_default(), Instant::now() + Duration::from_secs(3)))
    });
    set_status(format!("Đang mở lại Roblox ở Slot {:02}…", idx + 1));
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
    if ready.iter().any(|n: &String| n.is_empty())
        && let Err(e) = open_roblox()
    {
        set_status(e);
    }
    let list: Vec<_> = accounts::list()
        .into_iter()
        .filter(|a| ready.contains(&a.name) && sidebar::can_launch(a.id))
        .collect();
    if !list.is_empty() {
        start_accounts(list);
    }
}
