//! Ghi chú và nhóm của từng tài khoản (%APPDATA%\RobloxHub\notes.tsv) và cửa sổ sửa.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::*;

#[derive(Default, Clone)]
pub struct Note {
    pub group: String,
    pub note: String,
    /// Game riêng: "placeId" hoặc "placeId:mã link server riêng"; rỗng = dùng ô ở thanh trên.
    pub place: String,
}

pub type Notes = BTreeMap<u64, Note>;

thread_local! {
    static WINDOW: Cell<isize> = const { Cell::new(0) };
    static ACCOUNT: Cell<u64> = const { Cell::new(0) };
    static EDITS: Cell<[isize; 3]> = const { Cell::new([0; 3]) };
}

fn file() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("RobloxHub");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("notes.tsv"))
}

pub fn load() -> Notes {
    file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut parts = l.splitn(4, '\t');
            let id = parts.next()?.parse().ok()?;
            let group = parts.next()?.to_string();
            let note = parts.next()?.to_string();
            let place = parts.next().unwrap_or_default().to_string();
            Some((id, Note { group, note, place }))
        })
        .collect()
}

fn save(id: u64, new: Note) -> std::io::Result<()> {
    let mut all = load();
    all.insert(id, new);
    let text: String = all
        .iter()
        .map(|(id, n)| format!("{id}\t{}\t{}\t{}\n", n.group, n.note, n.place))
        .collect();
    let path = file().ok_or(std::io::ErrorKind::NotFound)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}

/// Ghi lại nhóm, ghi chú và game riêng lấy từ file sao lưu.
pub fn restore(id: u64, note: Note) -> std::io::Result<()> {
    save(id, note)
}

/// Đổi nhóm, giữ nguyên ghi chú và game riêng. Rỗng = bỏ khỏi nhóm.
pub fn set_group(id: u64, group: &str) -> std::io::Result<()> {
    let mut note = load().remove(&id).unwrap_or_default();
    note.group = group.to_string();
    save(id, note)
}

/// ID game, link game hoặc link server riêng -> dạng lưu. None = không hiểu được.
fn parse_target(input: &str) -> Option<String> {
    let t = input.trim();
    if t.is_empty() {
        return Some(String::new());
    }
    let take = |s: &str, ok: fn(&char) -> bool| s.chars().take_while(ok).collect::<String>();
    let rest = ["games/", "placeId="]
        .iter()
        .find_map(|k| t.split_once(k).map(|(_, r)| r))
        .unwrap_or(t);
    let place = take(rest, |c| c.is_ascii_digit());
    if place.is_empty() {
        return None;
    }
    match t.split_once("privateServerLinkCode=") {
        Some((_, code)) => {
            let code = take(code, |c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_');
            (!code.is_empty()).then(|| format!("{place}:{code}"))
        }
        None => Some(place),
    }
}

/// Đang sửa ghi chú: hub tạm ngưng chuột ảo và Hover để gõ được.
pub fn is_open() -> bool {
    WINDOW.get() != 0
}

/// Vị trí theo tỉ lệ màn hình: khung ô nhóm, khung ô ghi chú, nút Lưu.
fn frames(s: f32) -> [RECT; 4] {
    let r = |x: f32, y: f32, w: f32, h: f32| RECT {
        left: (x * s) as i32,
        top: (y * s) as i32,
        right: ((x + w) * s) as i32,
        bottom: ((y + h) * s) as i32,
    };
    [
        r(16.0, 34.0, 328.0, 32.0),
        r(16.0, 96.0, 328.0, 32.0),
        r(16.0, 158.0, 328.0, 32.0),
        r(244.0, 204.0, 100.0, 32.0),
    ]
}

pub fn edit(owner: HWND, id: u64, name: &str) {
    if is_open() {
        return;
    }
    let note = load().remove(&id).unwrap_or_default();
    let s = scale_of(owner);
    let title = wide_z(&format!("Ghi chú · {name}"));
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = wm::WNDCLASSEXW {
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            hCursor: wm::LoadCursorW(None, wm::IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubNote"),
            ..Default::default()
        };
        wm::RegisterClassExW(&class);
        let style = wm::WS_POPUP | wm::WS_CAPTION | wm::WS_SYSMENU;
        let mut size = RECT {
            left: 0,
            top: 0,
            right: (360.0 * s) as i32,
            bottom: (250.0 * s) as i32,
        };
        let _ = wm::AdjustWindowRectEx(&mut size, style, false, wm::WS_EX_DLGMODALFRAME);
        let (w, h) = (size.right - size.left, size.bottom - size.top);
        let mut at = RECT::default();
        let _ = wm::GetWindowRect(owner, &mut at);
        let Ok(window) = wm::CreateWindowExW(
            wm::WS_EX_DLGMODALFRAME,
            w!("RobloxHubNote"),
            PCWSTR(title.as_ptr()),
            style,
            (at.left + at.right - w) / 2,
            (at.top + at.bottom - h) / 2,
            w,
            h,
            owner,
            None,
            instance,
            None,
        ) else {
            return;
        };
        WINDOW.set(window.0 as isize);
        ACCOUNT.set(id);
        let mut edits = [0isize; 3];
        let shown = match note.place.split_once(':') {
            Some((place, code)) => {
                format!("https://www.roblox.com/games/{place}?privateServerLinkCode={code}")
            }
            None => note.place.clone(),
        };
        let values = [&note.group, &note.note, &shown];
        for (i, (frame, value)) in frames(s).iter().zip(values).enumerate() {
            let text = wide_z(value);
            let th = (18.0 * s) as i32;
            let pad = (10.0 * s) as i32;
            // 0x80 = ES_AUTOHSCROLL.
            let edit = wm::CreateWindowExW(
                wm::WINDOW_EX_STYLE(0),
                w!("EDIT"),
                PCWSTR(text.as_ptr()),
                wm::WS_CHILD | wm::WS_VISIBLE | wm::WINDOW_STYLE(0x80),
                frame.left + pad,
                (frame.top + frame.bottom - th) / 2,
                frame.right - frame.left - 2 * pad,
                th,
                window,
                None,
                instance,
                None,
            )
            .unwrap_or_default();
            // WM_SETFONT
            wm::SendMessageW(edit, 0x0030, WPARAM(FONT.get() as usize), LPARAM(1));
            edits[i] = edit.0 as isize;
        }
        EDITS.set(edits);
        apply_titlebar(window);
        let _ = wm::ShowWindow(window, wm::SW_SHOW);
        let _ = wm::SetForegroundWindow(window);
    }
}

fn read(edit: isize) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { wm::GetWindowTextW(hwnd_of(edit), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
        .replace(['\t', '\r', '\n'], " ")
        .trim()
        .to_string()
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            wm::WM_SETCURSOR if super::ui::hand_if(hwnd, wp.0, |p| super::ui::inside(&frames(scale_of(hwnd))[3], p)) => LRESULT(1),
            wm::WM_PAINT => {
                ui::buffered(hwnd, |hdc, rc| {
                    fill(hdc, &rc, c_panel());
                    let s = scale_of(hwnd);
                    let [group, note, place, button] = frames(s);
                    for (frame, label) in [
                        (group, "Nhóm"),
                        (note, "Ghi chú"),
                        (place, "Game riêng (ID, link game hoặc link server riêng)"),
                    ] {
                        let above = RECT {
                            top: frame.top - (24.0 * s) as i32,
                            bottom: frame.top,
                            ..frame
                        };
                        draw_text(hdc, label, &above, c_text(), true, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        round_box(hdc, &frame, (ui::BUTTON * s) as i32, c_btn(), c_soft());
                    }
                    round_box(hdc, &button, (ui::BUTTON * s) as i32, c_accent(), c_accent());
                    draw_text(hdc, "Lưu", &button, c_on_accent(), false, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                });
                LRESULT(0)
            }
            wm::WM_CTLCOLOREDIT => system_window::edit_colors(wp),
            wm::WM_LBUTTONUP => {
                let x = (lp.0 & 0xFFFF) as i16 as i32;
                let y = (lp.0 >> 16 & 0xFFFF) as i16 as i32;
                let b = frames(scale_of(hwnd))[3];
                if x >= b.left && x < b.right && y >= b.top && y < b.bottom {
                    let [group, note, place] = EDITS.get();
                    let Some(place) = parse_target(&read(place)) else {
                        msgbox::show(
                            hwnd,
                            w!("Không đọc được ID game. Link dạng roblox.com/share chưa hỗ trợ: mở link đó trên trình duyệt rồi chép địa chỉ có privateServerLinkCode."),
                            w!("Roblox Hub"),
                            wm::MB_ICONWARNING,
                        );
                        return LRESULT(0);
                    };
                    let new = Note {
                        group: read(group),
                        note: read(note),
                        place,
                    };
                    if let Err(e) = save(ACCOUNT.get(), new) {
                        set_status(format!("Không lưu được ghi chú: {e}"));
                    }
                    sidebar::reload_notes();
                    let _ = wm::DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            wm::WM_DESTROY => {
                WINDOW.set(0);
                LRESULT(0)
            }
            _ => wm::DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
