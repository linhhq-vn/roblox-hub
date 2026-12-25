//! Sao lưu và khôi phục tài khoản (kèm nhóm, ghi chú) bằng file mã hóa mật khẩu.
//! File chứa phiên đăng nhập. KHÔNG ghi mật khẩu hay cookie vào log.

use std::path::PathBuf;

use serde_json::{Value, json};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::Dialogs as dlg;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, PWSTR, w};

use super::*;

const MAX_FILE: u64 = 5 * 1024 * 1024;

fn say(owner: HWND, text: &str, icon: wm::MESSAGEBOX_STYLE) {
    let text = wide_z(text);
    unsafe {
        msgbox::show(owner, PCWSTR(text.as_ptr()), w!("Roblox Hub"), wm::MB_OK | icon);
    }
}

fn yes(owner: HWND, text: &str) -> bool {
    let text = wide_z(text);
    let flags = wm::MB_YESNO | wm::MB_ICONQUESTION | wm::MB_DEFBUTTON2;
    unsafe { msgbox::show(owner, PCWSTR(text.as_ptr()), w!("Roblox Hub"), flags) == wm::IDYES }
}

fn pick_file(owner: HWND, save: bool) -> Option<PathBuf> {
    let mut name = [0u16; 1024];
    if save {
        for (to, from) in name.iter_mut().zip("RobloxHub.rhbackup".encode_utf16()) {
            *to = from;
        }
    }
    let filter: Vec<u16> = "Sao lưu Roblox Hub (*.rhbackup)\0*.rhbackup\0\0".encode_utf16().collect();
    let mut info = dlg::OPENFILENAMEW {
        lStructSize: std::mem::size_of::<dlg::OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(name.as_mut_ptr()),
        nMaxFile: name.len() as u32,
        lpstrDefExt: w!("rhbackup"),
        // NOCHANGEDIR: hộp chọn file không được đổi thư mục làm việc của hub.
        Flags: dlg::OFN_NOCHANGEDIR
            | dlg::OFN_PATHMUSTEXIST
            | if save { dlg::OFN_OVERWRITEPROMPT } else { dlg::OFN_FILEMUSTEXIST },
        ..Default::default()
    };
    vm_reset();
    let ok = unsafe {
        if save {
            dlg::GetSaveFileNameW(&mut info).as_bool()
        } else {
            dlg::GetOpenFileNameW(&mut info).as_bool()
        }
    };
    let end = name.iter().position(|&c| c == 0)?;
    (ok && end > 0).then(|| PathBuf::from(String::from_utf16_lossy(&name[..end])))
}

pub fn export(owner: HWND) {
    if !pin::confirm(owner) {
        return;
    }
    let accounts = accounts::export();
    if accounts.is_empty() {
        say(owner, "Chưa có tài khoản nào để sao lưu.", wm::MB_ICONWARNING);
        return;
    }
    let label = format!("Mật khẩu cho file (ít nhất {} ký tự)", vault::MIN_PASSWORD);
    let Some(password) = prompt::ask_secret(owner, "Sao lưu tài khoản", &label) else {
        return;
    };
    if password.chars().count() < vault::MIN_PASSWORD {
        say(owner, &format!("Mật khẩu cần ít nhất {} ký tự.", vault::MIN_PASSWORD), wm::MB_ICONWARNING);
        return;
    }
    if prompt::ask_secret(owner, "Sao lưu tài khoản", "Nhập lại mật khẩu").as_ref() != Some(&password) {
        say(owner, "Hai lần nhập không giống nhau, chưa tạo file.", wm::MB_ICONWARNING);
        return;
    }
    let Some(path) = pick_file(owner, true) else {
        return;
    };
    let notes = notes::load();
    let list: Vec<Value> = accounts
        .iter()
        .map(|(id, name, cookie)| {
            let n = notes.get(id).cloned().unwrap_or_default();
            json!({ "id": id, "name": name, "cookie": cookie, "group": n.group, "note": n.note, "place": n.place })
        })
        .collect();
    let plain = json!({ "accounts": list }).to_string();
    let saved = vault::seal(&password, plain.as_bytes()).is_some_and(|data| std::fs::write(&path, data).is_ok());
    if saved {
        log_event(&format!("Đã sao lưu {} tài khoản ra file", accounts.len()));
        say(
            owner,
            &format!(
                "Đã sao lưu {} tài khoản.\n\nAi có file này và mật khẩu là vào được các tài khoản đó. Đừng gửi file cho người khác. Quên mật khẩu thì không mở lại được.",
                accounts.len()
            ),
            wm::MB_ICONINFORMATION,
        );
    } else {
        say(owner, "Không ghi được file sao lưu.", wm::MB_ICONERROR);
    }
}

pub fn import(owner: HWND) {
    if !pin::confirm(owner) {
        return;
    }
    let Some(path) = pick_file(owner, false) else {
        return;
    };
    let data = std::fs::metadata(&path)
        .ok()
        .filter(|m| m.len() <= MAX_FILE)
        .and_then(|_| std::fs::read(&path).ok());
    let Some(data) = data else {
        say(owner, "Không đọc được file.", wm::MB_ICONERROR);
        return;
    };
    let Some(password) = prompt::ask_secret(owner, "Khôi phục tài khoản", "Mật khẩu của file sao lưu") else {
        return;
    };
    let plain = match vault::open(&password, &data) {
        Ok(plain) => plain,
        Err(e) => return say(owner, e, wm::MB_ICONWARNING),
    };
    let value: Value = serde_json::from_slice(&plain).unwrap_or_default();
    let entries: Vec<(u64, String, String, notes::Note)> = value["accounts"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|a| {
            let clean = |key: &str| a[key].as_str().unwrap_or_default().replace(['\t', '\r', '\n'], " ");
            let id = a["id"].as_u64()?;
            let name = a["name"].as_str()?;
            let cookie = a["cookie"].as_str()?;
            // Cookie đi vào tiêu đề HTTP: không nhận ký tự xuống dòng hay dấu ";".
            let ok = cookie.starts_with("_|WARNING")
                && !cookie.contains(['\r', '\n', ';', '\0'])
                && !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            let note = notes::Note { group: clean("group"), note: clean("note"), place: clean("place") };
            ok.then(|| (id, name.to_string(), cookie.to_string(), note))
        })
        .collect();
    if entries.is_empty() {
        say(owner, "File không có tài khoản nào.", wm::MB_ICONWARNING);
        return;
    }
    if !yes(owner, &format!("Khôi phục {} tài khoản từ file này?", entries.len())) {
        return;
    }
    let existing: Vec<u64> = accounts::list().iter().map(|a| a.id).collect();
    let same = entries.iter().filter(|e| existing.contains(&e.0)).count();
    let replace = same > 0
        && yes(
            owner,
            &format!("{same} tài khoản đã có trong hub. Thay phiên đăng nhập bằng bản trong file?\n\nBản trong file có thể cũ hơn."),
        );
    let have_notes = notes::load();
    for (id, _, _, note) in &entries {
        if !have_notes.contains_key(id)
            && let Err(e) = notes::restore(*id, note.clone())
        {
            log_event(&format!("Không khôi phục được ghi chú: {e}"));
        }
    }
    let list = entries.into_iter().map(|(id, name, cookie, _)| (id, name, cookie)).collect();
    match accounts::import(list, replace) {
        Ok(n) => {
            sidebar::reload();
            log_event(&format!("Đã khôi phục {n} tài khoản từ file"));
            say(
                owner,
                &format!("Đã khôi phục {n} tài khoản.\n\nTrên máy hoặc mạng khác, Roblox có thể bắt đăng nhập lại."),
                wm::MB_ICONINFORMATION,
            );
        }
        Err(e) => say(owner, &e, wm::MB_ICONERROR),
    }
}
