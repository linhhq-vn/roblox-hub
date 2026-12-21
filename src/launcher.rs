// src/launcher.rs
use std::process::Command;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_STYLE, GetWindowLongW, GetWindowRect, GetWindowTextW, IsWindowVisible,
    SWP_FRAMECHANGED, SWP_NOZORDER, SWP_SHOWWINDOW, SendMessageW, SetParent, SetWindowLongW,
    SetWindowPos, WM_CLOSE, WS_CAPTION, WS_CHILD, WS_THICKFRAME, WS_VISIBLE,
};

pub fn launch_roblox_place(place_id: &str) -> Result<(), String> {
    let url = format!("roblox://experiences/start?placeId={place_id}");
    Command::new("cmd")
        .args(["/C", "start", "", &url])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

unsafe extern "system" fn enum_roblox_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut title = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut title);
        if len > 0 {
            let text = String::from_utf16_lossy(&title[..len as usize]);
            if text == "Roblox" || text.starts_with("Roblox") {
                let list = &mut *(lparam.0 as *mut Vec<isize>);
                list.push(hwnd.0 as isize);
            }
        }
    }
    BOOL(1)
}

pub fn find_roblox_windows() -> Vec<isize> {
    let mut handles: Vec<isize> = Vec::new();
    unsafe {
        let ptr = &mut handles as *mut Vec<isize>;
        let _ = EnumWindows(Some(enum_roblox_windows), LPARAM(ptr as isize));
    }
    handles.sort_unstable();
    handles.dedup();
    handles
}

pub fn find_current_process_window() -> Option<isize> {
    let currentPid = std::process::id();
    let mut result: Option<isize> = None;

    unsafe extern "system" fn enum_self(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let (targetPid, found) = &mut *(lparam.0 as *mut (u32, Option<isize>));
            let mut pid = 0u32;
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == *targetPid {
                *found = Some(hwnd.0 as isize);
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    let mut data = (currentPid, None);
    unsafe {
        let ptr = &mut data as *mut (u32, Option<isize>);
        let _ = EnumWindows(Some(enum_self), LPARAM(ptr as isize));
    }
    result = data.1;
    result
}

pub fn close_roblox_window(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    unsafe {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        let _ = SendMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

pub fn embed_roblox_windows(
    columns: i32,
    rows: i32,
    origin_x: i32,
    origin_y: i32,
    area_width: i32,
    area_height: i32,
) -> usize {
    let Some(parentRaw) = find_current_process_window() else {
        return 0;
    };
    let parentHwnd = HWND(parentRaw as *mut core::ffi::c_void);

    let handles = find_roblox_windows();
    let cols = columns.max(1);
    let rows = rows.max(1);
    let slot_w = (area_width / cols).max(320);
    let slot_h = (area_height / rows).max(180);

    let mut cell_w = slot_w;
    let mut cell_h = (cell_w * 9) / 16;
    if cell_h > slot_h {
        cell_h = slot_h;
        cell_w = (cell_h * 16) / 9;
    }

    unsafe {
        for (i, hwnd_raw) in handles.iter().enumerate() {
            if *hwnd_raw == parentRaw {
                continue;
            }
            let hwnd = HWND(*hwnd_raw as *mut core::ffi::c_void);

            let style = GetWindowLongW(hwnd, GWL_STYLE);
            let newStyle = (style & !(WS_CAPTION.0 as i32) & !(WS_THICKFRAME.0 as i32))
                | (WS_CHILD.0 as i32)
                | (WS_VISIBLE.0 as i32);
            let _ = SetWindowLongW(hwnd, GWL_STYLE, newStyle);
            let _ = SetParent(hwnd, parentHwnd);

            let col = (i as i32) % cols;
            let row = (i as i32) / cols;
            let offset_x = (slot_w - cell_w) / 2;
            let offset_y = (slot_h - cell_h) / 2;
            let x = origin_x + col * slot_w + offset_x;
            let y = origin_y + row * slot_h + offset_y;

            let _ = SetWindowPos(
                hwnd,
                None,
                x,
                y,
                cell_w,
                cell_h,
                SWP_NOZORDER | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            );
        }
    }
    handles.len()
}

pub fn arrange_roblox_grid(
    columns: i32,
    rows: i32,
    origin_x: i32,
    origin_y: i32,
    area_width: i32,
    area_height: i32,
) -> usize {
    let handles = find_roblox_windows();
    let cols = columns.max(1);
    let rows = rows.max(1);
    let slot_w = (area_width / cols).max(320);
    let slot_h = (area_height / rows).max(180);

    let mut cell_w = slot_w;
    let mut cell_h = (cell_w * 9) / 16;
    if cell_h > slot_h {
        cell_h = slot_h;
        cell_w = (cell_h * 16) / 9;
    }

    unsafe {
        for (i, hwnd_raw) in handles.iter().enumerate() {
            let col = (i as i32) % cols;
            let row = (i as i32) / cols;
            let offset_x = (slot_w - cell_w) / 2;
            let offset_y = (slot_h - cell_h) / 2;
            let x = origin_x + col * slot_w + offset_x;
            let y = origin_y + row * slot_h + offset_y;
            let hwnd = HWND(*hwnd_raw as *mut core::ffi::c_void);
            let mut rect = RECT::default();
            let _ = GetWindowRect(hwnd, &mut rect);
            let _ = SetWindowPos(
                hwnd,
                None,
                x,
                y,
                cell_w,
                cell_h,
                SWP_NOZORDER | SWP_SHOWWINDOW,
            );
        }
    }
    handles.len()
}
