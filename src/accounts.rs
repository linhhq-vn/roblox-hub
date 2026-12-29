//! Quản lý tài khoản Roblox. Cookie .ROBLOSECURITY được mã hóa bằng DPAPI (gắn với tài khoản
//! Windows hiện tại), lưu ở %APPDATA%\RobloxHub\accounts.dat, chỉ gửi tới roblox.com
//! và KHÔNG bao giờ ghi vào log.

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    GetCookiesCompletedHandler, NavigationCompletedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::{HLOCAL, HWND, LPARAM, LRESULT, LocalFree, RECT, WPARAM};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CryptProtectData, CryptUnprotectData,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR, PWSTR, w};

/// Chờ giữa hai lần mở khi "Mở tất cả", tránh bị Roblox giới hạn tốc độ.
const LAUNCH_GAP: Duration = Duration::from_secs(10);
const LOGIN_TIMER: usize = 1;

#[derive(Clone)]
pub struct Account {
    pub id: u64,
    pub name: String,
    secret: Vec<u8>,
}

/// Kết quả từ luồng mạng gửi về luồng giao diện.
pub enum Event {
    /// Đã có vé: liên kết roblox-player: để mở game. Chứa vé đăng nhập, không ghi log.
    Launch {
        name: String,
        uri: String,
    },
    Error(String),
    /// Roblox không còn nhận cookie của tài khoản này.
    Expired {
        id: u64,
        name: String,
    },
    Added(String),
    LoginFailed(String),
    /// Cửa sổ đăng nhập có cookie nhưng Roblox chưa nhận: giữ cửa sổ mở và thử lại.
    LoginRetry(String),
    /// Ảnh đại diện và tình trạng phiên đăng nhập (expired = None: chưa kiểm tra được).
    Profile {
        id: u64,
        avatar: Option<PathBuf>,
        expired: Option<bool>,
        /// Roblox trả 403: acc bị khóa tạm hoặc đang đòi xác minh.
        blocked: Option<bool>,
    },
    Game {
        place: String,
        name: String,
        icon: Option<PathBuf>,
    },
}

struct Login {
    window: isize,
    controller: Option<ICoreWebView2Controller>,
    view: Option<ICoreWebView2>,
    /// Đang xác minh cookie ở luồng nền.
    checking: bool,
}

thread_local! {
    static LOGIN: RefCell<Option<Login>> = const { RefCell::new(None) };
    static EVENTS: (Sender<Event>, Receiver<Event>) = channel();
}

fn sender() -> Sender<Event> {
    EVENTS.with(|e| e.0.clone())
}

pub fn next_event() -> Option<Event> {
    let event = EVENTS.with(|e| e.1.try_recv().ok())?;
    if let Event::LoginRetry(_) = event {
        let window = LOGIN.with(|l| {
            l.borrow_mut().as_mut().map(|l| {
                l.checking = false;
                l.window
            })
        });
        // Người dùng đã đóng cửa sổ thì bỏ qua sự kiện này.
        let Some(window) = window else {
            return next_event();
        };
        let title = wide("Thêm tài khoản Roblox · Roblox chưa nhận phiên, đang thử lại…");
        unsafe {
            let _ = SetWindowTextW(HWND(window as *mut c_void), PCWSTR(title.as_ptr()));
        }
    }
    if let Event::Added(_) | Event::LoginFailed(_) = event {
        close_login();
    }
    Some(event)
}

/// Cửa sổ đăng nhập đang mở: hub tạm ngưng chuột ảo và Hover.
pub fn login_open() -> bool {
    LOGIN.with(|l| l.borrow().is_some())
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn data_dir(var: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os(var)?).join("RobloxHub");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

// ───────────────────────────── Lưu trữ ─────────────────────────────
pub(crate) fn dpapi(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if protect {
            CryptProtectData(&input, PCWSTR::null(), None, None, None, 0, &mut out).ok()?;
        } else {
            CryptUnprotectData(&input, None, None, None, None, 0, &mut out).ok()?;
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(out.pbData as *mut c_void));
        Some(result)
    }
}

fn file() -> Option<PathBuf> {
    data_dir("APPDATA").map(|d| d.join("accounts.dat"))
}

/// Gọi rất nhiều (cả khi rê chuột), nên chỉ đọc lại khi file đổi.
pub fn list() -> Vec<Account> {
    type Stamp = (std::time::SystemTime, u64);
    static CACHE: std::sync::Mutex<Option<(Stamp, Vec<Account>)>> = std::sync::Mutex::new(None);
    let Some(path) = file() else {
        return Vec::new();
    };
    let stamp = path.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len())));
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((old, accounts)) = cache.as_ref()
        && stamp == Some(*old)
    {
        return accounts.clone();
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let accounts: Vec<Account> = text
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let id = parts.next()?.parse().ok()?;
            let name = parts.next()?.to_string();
            let hex = parts.next()?;
            let secret = (0..hex.len() / 2)
                .map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok())
                .collect::<Option<Vec<u8>>>()?;
            Some(Account { id, name, secret })
        })
        .collect();
    *cache = stamp.map(|s| (s, accounts.clone()));
    accounts
}

fn write(accounts: &[Account]) -> Result<(), String> {
    let text: String = accounts
        .iter()
        .map(|a| {
            let hex: String = a.secret.iter().map(|b| format!("{b:02x}")).collect();
            format!("{}\t{}\t{hex}\n", a.id, a.name)
        })
        .collect();
    let path = file().ok_or("Không tìm thấy thư mục %APPDATA%")?;
    // Ghi ra file tạm rồi đổi tên, để mất điện giữa chừng không làm hỏng danh sách.
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, &path))
        .map_err(|e| format!("Không lưu được tài khoản: {e}"))
}

/// Giữ khi đọc-sửa-ghi accounts.dat, vì nhiều luồng cùng cập nhật.
static STORE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn lock_store() -> std::sync::MutexGuard<'static, ()> {
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}

fn cookie_of(account: &Account) -> Option<String> {
    dpapi(&account.secret, false).and_then(|b| String::from_utf8(b).ok())
}

/// Roblox thỉnh thoảng gửi cookie mới qua Set-Cookie. Lưu lại, nếu không cookie cũ sẽ hết hạn.
fn store_rotated(old: &str, new: &str) {
    let _guard = lock_store();
    let mut all = list();
    let Some(account) = all
        .iter_mut()
        .find(|a| cookie_of(a).as_deref() == Some(old))
    else {
        return;
    };
    let Some(secret) = dpapi(new.as_bytes(), true) else {
        return;
    };
    account.secret = secret;
    let name = account.name.clone();
    match write(&all) {
        Ok(()) => super::log_event(&format!("Đã lưu phiên đăng nhập mới cho {name}")),
        Err(e) => super::log_event(&e),
    }
}

/// Tìm .ROBLOSECURITY mới trong các tiêu đề Set-Cookie của phản hồi.
fn new_cookie(request: *mut c_void) -> Option<String> {
    let mut index = 0u32;
    loop {
        let mut buf = vec![0u16; 8192];
        let mut len = (buf.len() * 2) as u32;
        unsafe {
            WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_SET_COOKIE,
                PCWSTR::null(),
                Some(buf.as_mut_ptr() as *mut c_void),
                &mut len,
                &mut index,
            )
            .ok()?;
        }
        let line = String::from_utf16_lossy(&buf[..len as usize / 2]);
        if let Some(rest) = line.strip_prefix(".ROBLOSECURITY=") {
            let value = rest.split(';').next().unwrap_or_default();
            if value.starts_with("_|WARNING") {
                return Some(value.to_string());
            }
        }
    }
}

pub fn remove(id: u64) -> Result<(), String> {
    let _guard = lock_store();
    let mut all = list();
    all.retain(|a| a.id != id);
    write(&all)
}

/// (id, tên, cookie) của mọi tài khoản giải mã được, chỉ dùng để tạo file sao lưu.
pub fn export() -> Vec<(u64, String, String)> {
    list()
        .into_iter()
        .filter_map(|a| Some((a.id, a.name.clone(), cookie_of(&a)?)))
        .collect()
}

/// Thêm tài khoản từ file sao lưu. Trả về số tài khoản đã ghi.
pub fn import(entries: Vec<(u64, String, String)>, replace: bool) -> Result<usize, String> {
    let _guard = lock_store();
    let mut all = list();
    let mut done = 0;
    for (id, name, cookie) in entries {
        let at = all.iter().position(|a| a.id == id);
        if at.is_some() && !replace {
            continue;
        }
        let secret = dpapi(cookie.as_bytes(), true).ok_or("Không mã hóa được cookie")?;
        let account = Account { id, name, secret };
        match at {
            Some(i) => all[i] = account,
            None => all.push(account),
        }
        done += 1;
    }
    write(&all)?;
    Ok(done)
}

// ───────────────────────────── Gọi Roblox ─────────────────────────────
struct Response {
    status: u32,
    csrf: Option<String>,
    ticket: Option<String>,
    body: Vec<u8>,
}
impl Response {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn response_header(request: *mut c_void, name: &str) -> Option<String> {
    let name = wide(name);
    let mut buf = [0u16; 4096];
    let mut len = std::mem::size_of_val(&buf) as u32;
    unsafe {
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_CUSTOM,
            PCWSTR(name.as_ptr()),
            Some(buf.as_mut_ptr() as *mut c_void),
            &mut len,
            std::ptr::null_mut(),
        )
        .ok()?;
    }
    Some(String::from_utf16_lossy(&buf[..len as usize / 2]))
}

fn headers_text_cookie(headers: &[u16]) -> Option<String> {
    let text = String::from_utf16_lossy(headers);
    let rest = text.split_once("Cookie: .ROBLOSECURITY=")?.1;
    Some(rest.split("\r\n").next()?.to_string())
}

/// Chỉ gọi HTTPS tới các máy chủ roblox.com.
/// Kết nối tới Roblox thỉnh thoảng bị ngắt giữa chừng: thử tối đa 3 lần.
fn request(
    method: &str,
    host: &str,
    path: &str,
    headers: &str,
    body: &[u8],
) -> Result<Response, String> {
    let mut result = request_once(method, host, path, headers, body);
    for wait in [1, 3] {
        if result.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(wait));
        result = request_once(method, host, path, headers, body);
    }
    result
}

fn request_once(
    method: &str,
    host: &str,
    path: &str,
    headers: &str,
    body: &[u8],
) -> Result<Response, String> {
    let fail = |e: windows::core::Error| format!("Lỗi mạng: {e}");
    let (host_w, path_w, method_w) = (wide(host), wide(path), wide(method));
    let headers_w: Vec<u16> = headers.encode_utf16().collect();
    unsafe {
        let session = Handle(WinHttpOpen(
            w!("RobloxHub"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        let connect = Handle(WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), 443, 0));
        let req = Handle(WinHttpOpenRequest(
            connect.0,
            PCWSTR(method_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if req.0.is_null() {
            return Err("Không tạo được kết nối tới Roblox".into());
        }
        // Không theo chuyển hướng, để cookie không bị gửi sang nơi khác.
        let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
        WinHttpSetOption(Some(req.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never))
            .map_err(fail)?;
        // Không có tiêu đề thì phải truyền None: mảng rỗng đưa cho WinHTTP một con trỏ
        // không hợp lệ và làm sập cả hub (0xc0000005).
        let headers = (!headers_w.is_empty()).then_some(headers_w.as_slice());
        let data = (!body.is_empty()).then_some(body.as_ptr() as *const c_void);
        WinHttpSendRequest(
            req.0,
            headers,
            data,
            body.len() as u32,
            body.len() as u32,
            0,
        )
        .map_err(fail)?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).map_err(fail)?;
        let mut status = 0u32;
        let mut len = 4u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut len,
            std::ptr::null_mut(),
        )
        .map_err(fail)?;
        // Chỉ khi đã gửi cookie tới roblox.com mới nhận cookie thay thế.
        let sent = headers_text_cookie(&headers_w);
        if let (Some(old), true) = (sent, host.ends_with(".roblox.com"))
            && let Some(new) = new_cookie(req.0)
            && new != old
        {
            store_rotated(&old, &new);
        }
        let mut text = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let mut read = 0u32;
            WinHttpReadData(
                req.0,
                chunk.as_mut_ptr() as *mut c_void,
                chunk.len() as u32,
                &mut read,
            )
            .map_err(fail)?;
            if read == 0 || text.len() > 2_000_000 {
                break;
            }
            text.extend_from_slice(&chunk[..read as usize]);
        }
        Ok(Response {
            status,
            csrf: response_header(req.0, "x-csrf-token"),
            ticket: response_header(req.0, "rbx-authentication-ticket"),
            body: text,
        })
    }
}

fn base_headers(cookie: &str) -> String {
    format!(
        "Cookie: .ROBLOSECURITY={cookie}\r\nReferer: https://www.roblox.com/\r\nOrigin: https://www.roblox.com\r\n"
    )
}

pub(crate) fn json_value<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    let rest = body.split_once(&format!("\"{key}\":"))?.1.trim_start();
    match rest.strip_prefix('"') {
        Some(s) => s.split('"').next(),
        None => rest.split([',', '}']).next(),
    }
}

/// Kiểm tra cookie và lấy (id, tên đăng nhập).
fn whoami(cookie: &str) -> Result<(u64, String), String> {
    let r = request(
        "GET",
        "users.roblox.com",
        "/v1/users/authenticated",
        &base_headers(cookie),
        &[],
    )?;
    if r.status != 200 {
        // Phản hồi lỗi chỉ có lời giải thích của Roblox, không có cookie.
        let body = r.text();
        let why = json_value(&body, "message").unwrap_or("không rõ lý do");
        return Err(format!(
            "Roblox không nhận phiên đăng nhập (mã {}: {why})",
            r.status
        ));
    }
    let body = r.text();
    let id = json_value(&body, "id").and_then(|v| v.trim().parse().ok());
    let name = json_value(&body, "name");
    match (id, name) {
        (Some(id), Some(name)) => Ok((id, name.to_string())),
        _ => Err("Không đọc được thông tin tài khoản".into()),
    }
}

/// Xin vé đăng nhập dùng một lần.
fn auth_ticket(cookie: &str) -> Result<String, String> {
    let (host, path) = ("auth.roblox.com", "/v1/authentication-ticket/");
    let first = request("POST", host, path, &base_headers(cookie), &[])?;
    // Lần đầu Roblox trả 403 kèm mã CSRF, gửi lại cùng mã đó.
    let r = match first.csrf {
        Some(token) if first.status == 403 => {
            let headers = format!(
                "{}X-CSRF-TOKEN: {token}\r\nContent-Type: application/json\r\n",
                base_headers(cookie)
            );
            request("POST", host, path, &headers, b"{}")?
        }
        _ => first,
    };
    match r.ticket {
        Some(t) if r.status == 200 => Ok(t),
        _ if r.status == 429 => Err("Roblox đang giới hạn tốc độ, chờ một lát rồi thử lại".into()),
        _ => {
            // Phản hồi lỗi chỉ chứa lời giải thích của Roblox, không có cookie hay vé.
            let body = r.text();
            let why = json_value(&body, "message").unwrap_or("không rõ lý do");
            Err(format!(
                "Roblox không cấp vé đăng nhập (mã {}: {why})",
                r.status
            ))
        }
    }
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Trang game mở bằng link server riêng có chứa lệnh joinPrivateGame(placeId, 'accessCode', ...).
fn access_code(cookie: &str, place: &str, link: &str) -> Result<String, String> {
    let r = request(
        "GET",
        "www.roblox.com",
        &format!("/games/{place}?privateServerLinkCode={link}"),
        &base_headers(cookie),
        &[],
    )?;
    let body = r.text();
    body.split_once("joinPrivateGame(")
        .and_then(|(_, rest)| rest.split(['\'', '"']).nth(1))
        .filter(|c| !c.is_empty() && c.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .map(str::to_string)
        .ok_or_else(|| {
            "Không vào được server riêng (link hết hạn, acc không có quyền, hoặc Roblox đổi trang)"
                .into()
        })
}

fn launch_uri(account: &Account, place: Option<&str>) -> Result<String, String> {
    let cookie = dpapi(&account.secret, false)
        .and_then(|b| String::from_utf8(b).ok())
        .ok_or("Không giải mã được (file này chỉ dùng được trên tài khoản Windows đã tạo nó)")?;
    // Server riêng: phải đổi mã trong link thành accessCode trước.
    let private = match place.and_then(|p| p.split_once(':')) {
        Some((id, link)) => Some((id, link, access_code(&cookie, id, link)?)),
        None => None,
    };
    let ticket = auth_ticket(&cookie)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let tracker = 100_000_000_000u64 + account.id % 900_000_000_000;
    let tail = format!("+browsertrackerid:{tracker}+robloxLocale:en_us+gameLocale:en_us+channel:");
    Ok(match place {
        Some(place) => {
            let base = "https://assetgame.roblox.com/game/PlaceLauncher.ashx";
            // "placeId@jobId" = vào đúng server đó.
            let url = match &private {
                None if place.contains('@') => {
                    let (id, job) = place.split_once('@').unwrap_or_default();
                    format!(
                        "{base}?request=RequestGameJob&browserTrackerId={tracker}&placeId={id}&gameId={job}&isPlayTogetherGame=false"
                    )
                }
                Some((id, link, access)) => format!(
                    "{base}?request=RequestPrivateGame&browserTrackerId={tracker}&placeId={id}&accessCode={access}&linkCode={link}"
                ),
                None => format!(
                    "{base}?request=RequestGame&browserTrackerId={tracker}&placeId={place}&isPlayTogetherGame=false"
                ),
            };
            format!(
                "roblox-player:1+launchmode:play+gameinfo:{ticket}+launchtime:{now}+placelauncherurl:{}{tail}",
                encode(&url)
            )
        }
        None => format!("roblox-player:1+launchmode:app+gameinfo:{ticket}+launchtime:{now}{tail}"),
    })
}

/// Chỉ coi là hết phiên khi chính Roblox trả 401 cho câu hỏi "tôi là ai".
fn session_dead(account: &Account) -> bool {
    dpapi(&account.secret, false)
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|c| {
            request(
                "GET",
                "users.roblox.com",
                "/v1/users/authenticated",
                &base_headers(&c),
                &[],
            )
            .ok()
        })
        .is_some_and(|r| r.status == 401)
}

fn latest(account: &Account) -> Account {
    list()
        .into_iter()
        .find(|a| a.id == account.id)
        .unwrap_or_else(|| account.clone())
}

/// Lấy vé ở luồng nền (không làm đứng chuột), lần lượt từng tài khoản.
pub fn launch(accounts: Vec<(Account, Option<String>)>) {
    let tx = sender();
    std::thread::spawn(move || {
        for (i, (account, place)) in accounts.iter().enumerate() {
            if i > 0 {
                std::thread::sleep(LAUNCH_GAP);
            }
            // Đọc lại từ đĩa: cookie có thể vừa được Roblox thay.
            let account = &latest(account);
            let event = match launch_uri(account, place.as_deref()) {
                Ok(uri) => Event::Launch {
                    name: account.name.clone(),
                    uri,
                },
                Err(_) if session_dead(account) => Event::Expired {
                    id: account.id,
                    name: account.name.clone(),
                },
                Err(e) => Event::Error(format!("{}: {e}", account.name)),
            };
            if tx.send(event).is_err() {
                return;
            }
        }
    });
}

// ───────────────────────────── Ảnh và tình trạng ─────────────────────────────
pub(crate) fn get_text(host: &str, path: &str) -> Option<String> {
    let r = request("GET", host, path, "", &[]).ok()?;
    (r.status == 200).then(|| r.text())
}

/// Tải ảnh từ máy chủ ảnh của Roblox (không gửi cookie) vào thư mục đệm.
fn download(url: &str, name: &str) -> Option<PathBuf> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    if !host.ends_with(".rbxcdn.com") {
        return None;
    }
    let r = request("GET", host, &format!("/{path}"), "", &[]).ok()?;
    if r.status != 200 {
        return None;
    }
    let file = data_dir("LOCALAPPDATA")?.join(name);
    std::fs::write(&file, r.body).ok()?;
    Some(file)
}

fn image(api: &str, name: &str) -> Option<PathBuf> {
    let body = get_text("thumbnails.roblox.com", api)?;
    download(json_value(&body, "imageUrl")?, name)
}

/// Kiểm tra phiên đăng nhập và tải ảnh đại diện ở luồng nền.
pub fn refresh(accounts: Vec<Account>) {
    let tx = sender();
    std::thread::spawn(move || {
        for a in accounts {
            let a = latest(&a);
            let cookie = dpapi(&a.secret, false).and_then(|b| String::from_utf8(b).ok());
            let mut blocked = None;
            let expired = match cookie {
                None => Some(true),
                Some(c) => request(
                    "GET",
                    "users.roblox.com",
                    "/v1/users/authenticated",
                    &base_headers(&c),
                    &[],
                )
                .ok()
                .and_then(|r| {
                    blocked = match r.status {
                        200 => Some(false),
                        403 => Some(true),
                        _ => None,
                    };
                    match r.status {
                    200 => Some(false),
                    401 => Some(true),
                    _ => None,
                    }
                }),
            };
            let avatar = image(
                &format!(
                    "/v1/users/avatar-headshot?userIds={}&size=150x150&format=Png",
                    a.id
                ),
                &format!("avatar-{}.png", a.id),
            );
            let _ = tx.send(Event::Profile {
                id: a.id,
                avatar,
                expired,
                blocked,
            });
        }
    });
}

/// Roblox trả "[TITLE UNAVAILABLE]" cho một số game khi hỏi mà không đăng nhập:
/// dùng tên dự phòng, không có thì hỏi lại bằng phiên của một acc trong hub.
fn game_name(universe: &str) -> Option<String> {
    let path = format!("/v1/games?universeIds={universe}");
    let name = |body: String| {
        json_value(&body, "name").map(str::to_string).filter(|n| n != "[TITLE UNAVAILABLE]")
    };
    get_text("games.roblox.com", &path)
        .and_then(name)
        .or_else(|| crate::roblox_watch::known_name(universe).map(String::from))
        .or_else(|| {
            list().iter().take(3).find_map(|a| {
                let cookie = String::from_utf8(dpapi(&latest(a).secret, false)?).ok()?;
                let r = request("GET", "games.roblox.com", &path, &base_headers(&cookie), &[]).ok()?;
                (r.status == 200).then(|| r.text()).and_then(name)
            })
        })
}

/// Tên và ảnh của game đang chọn.
pub fn game_info(place: String) {
    let tx = sender();
    std::thread::spawn(move || {
        let name = get_text(
            "apis.roblox.com",
            &format!("/universes/v1/places/{place}/universe"),
        )
        .and_then(|b| json_value(&b, "universeId").map(|v| v.trim().to_string()))
        .and_then(|u| game_name(&u))
        .unwrap_or_else(|| "Không tải được tên game".into());
        let icon = image(
            &format!("/v1/places/gameicons?placeIds={place}&size=150x150&format=Png"),
            &format!("game-{place}.png"),
        );
        let _ = tx.send(Event::Game { place, name, icon });
    });
}

/// Cách dự phòng: thêm tài khoản bằng .ROBLOSECURITY đang nằm trong clipboard.
/// Chỉ nhận đúng dạng cookie Roblox, đọc xong thì xóa clipboard.
pub fn add_from_clipboard(owner: HWND) -> Result<(), String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    let text = unsafe {
        OpenClipboard(owner).map_err(|_| "Không mở được clipboard")?;
        let mut text = String::new();
        // 13 = CF_UNICODETEXT
        if let Ok(h) = GetClipboardData(13) {
            let memory = HGLOBAL(h.0);
            let p = GlobalLock(memory) as *const u16;
            if !p.is_null() {
                let mut n = 0;
                while n < 8192 && *p.add(n) != 0 {
                    n += 1;
                }
                text = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
                let _ = GlobalUnlock(memory);
            }
        }
        let value = text
            .trim()
            .trim_start_matches(".ROBLOSECURITY=")
            .to_string();
        let valid = value.starts_with("_|WARNING") && !value.contains([';', '\r', '\n']);
        if valid {
            let _ = EmptyClipboard();
        }
        let _ = CloseClipboard();
        valid.then_some(value)
    };
    let cookie = text.ok_or("Clipboard không chứa .ROBLOSECURITY (bắt đầu bằng _|WARNING)")?;
    save_session(cookie, sender(), false);
    Ok(())
}

// ───────────────────────────── Cửa sổ đăng nhập ─────────────────────────────
/// `retry`: cookie lấy từ cửa sổ đăng nhập. Lúc đó trang có thể chưa đăng nhập xong
/// (còn bước xác minh), nên lỗi thì chờ rồi đọc cookie lại thay vì đóng cửa sổ.
fn save_session(cookie: String, tx: Sender<Event>, retry: bool) {
    std::thread::spawn(move || {
        let result = whoami(&cookie).and_then(|(id, name)| {
            let secret = dpapi(cookie.as_bytes(), true).ok_or("Không mã hóa được cookie")?;
            let _guard = lock_store();
            let mut all = list();
            all.retain(|a| a.id != id);
            all.push(Account {
                id,
                name: name.clone(),
                secret,
            });
            write(&all)?;
            Ok(name)
        });
        let _ = tx.send(match result {
            Ok(name) => Event::Added(name),
            Err(e) if retry => {
                std::thread::sleep(Duration::from_secs(3));
                Event::LoginRetry(e)
            }
            Err(e) => Event::LoginFailed(e),
        });
    });
}

fn cookie_manager(view: &ICoreWebView2) -> Option<ICoreWebView2CookieManager> {
    unsafe { view.cast::<ICoreWebView2_2>().ok()?.CookieManager().ok() }
}

/// Mỗi giây: đăng nhập xong (có cookie) thì lưu lại.
fn check_cookie() {
    let view = LOGIN.with(|l| {
        l.borrow()
            .as_ref()
            .filter(|l| !l.checking)
            .and_then(|l| l.view.clone())
    });
    let Some(manager) = view.as_ref().and_then(cookie_manager) else {
        return;
    };
    let handler = GetCookiesCompletedHandler::create(Box::new(|_, cookies| {
        let Some(cookies) = cookies else {
            return Ok(());
        };
        let mut count = 0u32;
        unsafe { cookies.Count(&mut count)? };
        for i in 0..count {
            let cookie = unsafe { cookies.GetValueAtIndex(i)? };
            let mut name = PWSTR::null();
            unsafe { cookie.Name(&mut name)? };
            if take_pwstr(name) != ".ROBLOSECURITY" {
                continue;
            }
            let mut value = PWSTR::null();
            unsafe { cookie.Value(&mut value)? };
            let first = LOGIN.with(|l| {
                l.borrow_mut()
                    .as_mut()
                    .is_some_and(|l| !std::mem::replace(&mut l.checking, true))
            });
            if first {
                save_session(take_pwstr(value), sender(), true);
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = manager.GetCookies(w!("https://www.roblox.com"), &handler);
    }
}

/// Ghi log và hiện trạng thái trên tiêu đề cửa sổ đăng nhập.
fn login_status(hwnd: HWND, text: &str) {
    super::log_event(&format!("Đăng nhập: {text}"));
    let title = wide(&format!("Thêm tài khoản Roblox · {text}"));
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(title.as_ptr()));
    }
}

/// Đóng cửa sổ đăng nhập và xóa cookie khỏi trình duyệt nhúng.
/// Không "đăng xuất", vì đăng xuất sẽ làm cookie vừa lưu mất hiệu lực.
fn close_login() {
    let Some(login) = LOGIN.with(|l| l.borrow_mut().take()) else {
        return;
    };
    unsafe {
        if let Some(manager) = login.view.as_ref().and_then(cookie_manager) {
            let _ = manager.DeleteAllCookies();
        }
        // Đưa hub lên trước khi huỷ WebView2, kẻo Windows chuyển sang cửa sổ app khác.
        {
            use windows::Win32::UI::WindowsAndMessaging as wm;
            let window = HWND(login.window as *mut c_void);
            if let Ok(hub) = wm::GetWindow(window, wm::GW_OWNER) {
                crate::log_event(&format!(
                    "Đóng cửa sổ đăng nhập: hub hiện={} thu nhỏ={}",
                    wm::IsWindowVisible(hub).as_bool(),
                    wm::IsIconic(hub).as_bool()
                ));
                if wm::IsIconic(hub).as_bool() {
                    let _ = wm::ShowWindow(hub, wm::SW_RESTORE);
                }
                let _ = SetForegroundWindow(hub);
            } else {
                crate::log_event("Đóng cửa sổ đăng nhập: không thấy cửa sổ chủ");
            }
        }
        if let Some(controller) = login.controller {
            let _ = controller.Close();
        }
        let _ = DestroyWindow(HWND(login.window as *mut c_void));
    }
}

unsafe extern "system" fn login_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER => {
                check_cookie();
                LRESULT(0)
            }
            WM_SIZE => {
                let controller =
                    LOGIN.with(|l| l.borrow().as_ref().and_then(|l| l.controller.clone()));
                if let Some(c) = controller {
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let _ = c.SetBounds(rc);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                close_login();
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

fn attach_view(hwnd: HWND, controller: ICoreWebView2Controller) -> windows::core::Result<()> {
    // Người dùng đã đóng cửa sổ trong lúc chờ.
    if LOGIN.with(|l| l.borrow().as_ref().map(|l| l.window)) != Some(hwnd.0 as isize) {
        return unsafe { controller.Close() };
    }
    unsafe {
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        controller.SetBounds(rc)?;
        let view = controller.CoreWebView2()?;
        if let Some(manager) = cookie_manager(&view) {
            manager.DeleteAllCookies()?;
        }
        let raw = hwnd.0 as isize;
        let done = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut ok = Default::default();
                args.IsSuccess(&mut ok)?;
                let mut code = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                args.WebErrorStatus(&mut code)?;
                let text = if ok.as_bool() {
                    "đã tải trang (nếu vẫn đen: máy chưa tải được mã của Roblox)".to_string()
                } else {
                    format!("không tải được trang, mã lỗi mạng {}", code.0)
                };
                login_status(HWND(raw as *mut c_void), &text);
            }
            Ok(())
        }));
        let mut token = Default::default();
        view.add_NavigationCompleted(&done, &mut token)?;
        login_status(hwnd, "đang tải trang…");
        view.Navigate(w!("https://www.roblox.com/login"))?;
        // Đưa bàn phím vào trang đăng nhập.
        let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        LOGIN.with(|l| {
            if let Some(l) = l.borrow_mut().as_mut() {
                l.controller = Some(controller);
                l.view = Some(view);
            }
        });
        SetTimer(hwnd, LOGIN_TIMER, 1000, None);
    }
    Ok(())
}

/// Mở cửa sổ đăng nhập trang chính chủ của Roblox (WebView2 có sẵn trên Windows 10/11).
pub fn open_login(owner: HWND) -> Result<(), String> {
    if let Some(window) = LOGIN.with(|l| l.borrow().as_ref().map(|l| l.window)) {
        unsafe {
            let _ = SetForegroundWindow(HWND(window as *mut c_void));
        }
        return Ok(());
    }
    let profile = data_dir("LOCALAPPDATA").ok_or("Không tìm thấy thư mục %LOCALAPPDATA%")?;
    let profile = wide(&profile.join("login").to_string_lossy());
    let fail = |e: windows::core::Error| format!("Không mở được cửa sổ đăng nhập (WebView2): {e}");
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let instance = GetModuleHandleW(None).map_err(fail)?;
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(login_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubLogin"),
            ..Default::default()
        };
        RegisterClassExW(&class);
        let hwnd = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WS_EX_DLGMODALFRAME,
            w!("RobloxHubLogin"),
            w!("Thêm tài khoản Roblox"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            900,
            1000,
            owner,
            None,
            instance,
            None,
        )
        .map_err(fail)?;
        super::apply_titlebar(hwnd);
        LOGIN.with(|l| {
            *l.borrow_mut() = Some(Login {
                window: hwnd.0 as isize,
                controller: None,
                view: None,
                checking: false,
            })
        });
        login_status(hwnd, "đang khởi động trình duyệt…");
        let raw = hwnd.0 as isize;
        let on_environment = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |error, environment| {
                let Some(environment) = environment else {
                    super::log_event(&format!(
                        "Đăng nhập: không tạo được môi trường WebView2: {error:?}"
                    ));
                    close_login();
                    return Ok(());
                };
                let on_controller = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                    move |error, controller| {
                        match controller {
                            Some(c) => {
                                if let Err(e) = attach_view(HWND(raw as *mut c_void), c) {
                                    login_status(HWND(raw as *mut c_void), &format!("lỗi: {e}"));
                                }
                            }
                            None => login_status(
                                HWND(raw as *mut c_void),
                                &format!("không tạo được trình duyệt: {error:?}"),
                            ),
                        }
                        Ok(())
                    },
                ));
                environment.CreateCoreWebView2Controller(HWND(raw as *mut c_void), &on_controller)
            },
        ));
        if let Err(e) = CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            PCWSTR(profile.as_ptr()),
            None,
            &on_environment,
        ) {
            close_login();
            return Err(fail(e));
        }
    }
    Ok(())
}
