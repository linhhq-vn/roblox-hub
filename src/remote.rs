//! Nối máy chủ điện thoại (link.rs) với hub: đọc trạng thái, phát hiện acc bị văng,
//! hỏi đồng ý ghép đôi. Mặc định tắt, bật ở Cài đặt → Bảo mật, cần đặt mã PIN trước.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::net::{TcpListener, UdpSocket};
use std::path::PathBuf;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::*;

const APPROVE_WAIT: Duration = Duration::from_secs(60);
const MAX_EVENTS: usize = 50;
/// Vẫn mở Roblox nhưng ra khỏi game lâu chừng này thì báo (chuyển server thường ngắn hơn).
const OUT_OF_GAME: Duration = Duration::from_secs(60);

struct Shared {
    status: Value,
    events: VecDeque<(u64, u64, String)>,
    seq: u64,
    /// Lúc hub mở, để app biết số thứ tự thông báo đã đếm lại từ đầu.
    boot: u64,
    asking: Option<(String, String, Instant, SyncSender<bool>)>,
    commands: Vec<Command>,
}

/// Lệnh từ điện thoại đang chờ luồng giao diện làm.
struct Command {
    request: Value,
    at: Instant,
    reply: SyncSender<Result<(), String>>,
}

/// Quá lâu chừng này thì điện thoại đã được báo là hub bận: bỏ lệnh, không làm muộn.
const COMMAND_WAIT: Duration = Duration::from_secs(8);

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    status: Value::Null,
    events: VecDeque::new(),
    seq: 0,
    boot: 0,
    asking: None,
    commands: Vec::new(),
});

fn shared() -> MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
struct Watch {
    in_game: bool,
    left: Option<Instant>,
}

thread_local! {
    static SERVER: RefCell<Option<(Arc<link::Server>, String)>> = const { RefCell::new(None) };
    static WATCH: RefCell<HashMap<String, Watch>> = RefCell::new(HashMap::new());
    static RETRY: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Acc vừa bị chính điện thoại đóng: đừng báo ngược lại là bị đóng.
    static QUIET: RefCell<HashMap<String, Instant>> = RefCell::new(HashMap::new());
    static THEMES: RefCell<Option<(Instant, Value)>> = const { RefCell::new(None) };
}

fn unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn file(name: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("RobloxHub");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join(name))
}

struct Hub;

impl link::Host for Hub {
    fn check_pin(&self, typed: &str) -> Option<bool> {
        pin::matches(typed)
    }

    fn approve(&self, phone: &str, address: &str) -> bool {
        let (send, receive) = sync_channel(1);
        shared().asking = Some((phone.into(), address.into(), Instant::now(), send));
        let answer = receive.recv_timeout(APPROVE_WAIT).unwrap_or(false);
        shared().asking = None;
        answer
    }

    fn status(&self, since: u64) -> Value {
        let s = shared();
        let mut reply = s.status.clone();
        if !reply.is_object() {
            reply = json!({ "accounts": [] });
        }
        let events: Vec<Value> = s
            .events
            .iter()
            .filter(|e| e.0 > since)
            .map(|(seq, at, text)| json!({ "seq": seq, "at": at, "text": text }))
            .collect();
        reply["events"] = json!(events);
        reply["seq"] = json!(s.seq);
        reply["boot"] = json!(s.boot);
        reply
    }

    fn command(&self, request: &Value) -> Result<(), String> {
        let (send, receive) = sync_channel(1);
        {
            let mut s = shared();
            if s.commands.len() >= 8 {
                return Err("Hub đang bận, thử lại sau".into());
            }
            s.commands.push(Command { request: request.clone(), at: Instant::now(), reply: send });
        }
        receive
            .recv_timeout(COMMAND_WAIT + Duration::from_secs(2))
            .unwrap_or_else(|_| Err("Hub chưa trả lời, kiểm tra lại trên máy tính".into()))
    }

    fn save_devices(&self, text: &str) {
        if file("remote-devices.txt").is_none_or(|p| std::fs::write(p, text).is_err()) {
            log_event("Không lưu được danh sách điện thoại đã ghép");
        }
    }

    fn log(&self, text: &str) {
        log_event(text);
    }
}

/// Ghi một thông báo cho điện thoại. Gọi ở mọi chỗ hub báo ra khay.
pub fn event(text: &str) {
    let text = single::mask(text);
    let mut s = shared();
    s.seq += 1;
    let entry = (s.seq, unix(), text);
    s.events.push_back(entry);
    if s.events.len() > MAX_EVENTS {
        s.events.pop_front();
    }
}

/// Người dùng muốn bật (còn chạy được hay không tùy đã đặt PIN).
pub fn wanted() -> bool {
    ini_get("dien_thoai").as_deref() == Some("1")
}

pub fn toggle(owner: HWND) {
    if wanted() {
        ini_set("dien_thoai", "0");
        stop();
    } else if pin::confirm(owner) {
        ini_set("dien_thoai", "1");
        RETRY.set(None);
        start();
    }
}

/// Điện thoại được bật/tắt, mở, đóng, xóa (mặc định chỉ được xem).
pub fn control() -> bool {
    ini_get("dien_thoai_dk").as_deref() == Some("1")
}

pub fn toggle_control(owner: HWND) {
    if control() {
        ini_set("dien_thoai_dk", "0");
    } else if pin::confirm(owner) {
        ini_set("dien_thoai_dk", "1");
    }
}

/// Mã hub để nhập trên điện thoại; None = máy chủ chưa chạy.
pub fn hub_id() -> Option<String> {
    SERVER.with(|s| s.borrow().as_ref().map(|s| s.1.clone()))
}

pub fn device_count() -> usize {
    SERVER.with(|s| s.borrow().as_ref().map_or(0, |s| s.0.device_count()))
}

/// Thông tin thiết bị đã ghép để cửa sổ Cài đặt hiển thị.
pub fn devices() -> Vec<Value> {
    SERVER.with(|s| s.borrow().as_ref().map_or_else(Vec::new, |s| {
        s.0.devices().as_array().cloned().unwrap_or_default()
    }))
}

/// Thu hồi riêng một thiết bị sau xác nhận và PIN quản trị.
pub fn revoke_device(owner: HWND, id: &str, name: &str) {
    let text = wide_z(&format!("Thu hồi quyền của {name}? Thiết bị này sẽ phải ghép đôi lại. Các điện thoại khác không bị ảnh hưởng."));
    let yes = unsafe {
        msgbox::show(owner, PCWSTR(text.as_ptr()), w!("Roblox Hub"),
            wm::MB_YESNO | wm::MB_ICONWARNING | wm::MB_DEFBUTTON2)
    } == wm::IDYES;
    if !yes || !pin::confirm(owner) { return; }
    let revoked = SERVER.with(|s| s.borrow().as_ref().is_some_and(|s| s.0.revoke_device(id)));
    if revoked {
        log_event(&format!("Đã thu hồi quyền điện thoại: {}", single::mask(name)));
        settings::refresh();
    } else {
        set_status("Thiết bị không còn trong danh sách hoặc đã được thu hồi".into());
    }
}

pub fn forget_devices(owner: HWND) {
    if !pin::confirm(owner) {
        return;
    }
    SERVER.with(|s| {
        if let Some(s) = s.borrow().as_ref() {
            s.0.forget_devices();
        }
    });
    log_event("Đã bỏ mọi điện thoại đã ghép");
}

/// Chứng chỉ và khóa của máy này, tạo ở lần bật đầu tiên. Khóa riêng mã hóa bằng DPAPI.
fn identity() -> Option<link::Identity> {
    let (cert_path, key_path) = (file("remote.crt")?, file("remote.key")?);
    let saved = std::fs::read(&cert_path).ok().zip(
        std::fs::read(&key_path).ok().and_then(|k| accounts::dpapi(&k, false)),
    );
    if let Some((cert, key)) = saved {
        return Some(link::Identity { cert, key });
    }
    let new = link::Identity::generate()?;
    std::fs::write(&key_path, accounts::dpapi(&new.key, true)?).ok()?;
    std::fs::write(&cert_path, &new.cert).ok()?;
    Some(new)
}

fn start() {
    RETRY.set(Some(Instant::now() + Duration::from_secs(10)));
    let started = (|| -> Result<(Arc<link::Server>, String), String> {
        let identity = identity().ok_or("không tạo được chứng chỉ")?;
        let listener = TcpListener::bind(("0.0.0.0", link::PORT))
            .map_err(|e| format!("cổng {} đang bận: {e}", link::PORT))?;
        let devices = file("remote-devices.txt")
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        let id = identity.hub_id();
        let server = link::Server::new(Arc::new(Hub), id.clone(), &devices);
        server.serve(listener, &identity)?;
        // Không mở được cổng dò tìm thì điện thoại vẫn nhập địa chỉ máy bằng tay được.
        match UdpSocket::bind(("0.0.0.0", link::DISCOVERY_PORT)) {
            Ok(socket) => server.discover(socket, link::PORT),
            Err(e) => log_event(&format!("Không mở được cổng dò tìm: {e}")),
        }
        Ok((server, id))
    })();
    match started {
        Ok(server) => {
            {
                let mut s = shared();
                if s.boot == 0 {
                    s.boot = unix();
                }
            }
            SERVER.with(|s| *s.borrow_mut() = Some(server));
            log_event("Đã bật kết nối điện thoại (Windows có thể hỏi quyền tường lửa)");
        }
        Err(e) => {
            let text = format!("Không bật được kết nối điện thoại: {e}");
            log_event(&text);
            set_status(text);
        }
    }
}

pub fn stop() {
    if let Some((server, _)) = SERVER.with(|s| s.borrow_mut().take()) {
        server.shutdown();
        log_event("Đã tắt kết nối điện thoại");
    }
    WATCH.with(|w| w.borrow_mut().clear());
}

/// Gọi mỗi giây ở luồng giao diện.
pub fn tick() {
    let want = wanted() && pin::has_pin();
    let running = SERVER.with(|s| s.borrow().is_some());
    if !want {
        if running {
            stop();
        }
        return;
    }
    if !running {
        if RETRY.get().is_none_or(|t| Instant::now() >= t) {
            start();
        }
        return;
    }
    let done = run_commands();
    update_status();
    // Trả lời sau khi cập nhật, để lần hỏi kế của điện thoại thấy ngay kết quả.
    for (reply, result) in done {
        let _ = reply.try_send(result);
    }
    ask_pairing();
}

fn run_commands() -> Vec<(SyncSender<Result<(), String>>, Result<(), String>)> {
    let waiting = std::mem::take(&mut shared().commands);
    waiting
        .into_iter()
        .filter(|c| c.at.elapsed() < COMMAND_WAIT)
        .map(|c| (c.reply, run(&c.request)))
        .collect()
}

/// Các công tắc điện thoại đổi được: (mã, tên, đang bật).
fn switches() -> Vec<(&'static str, &'static str, bool)> {
    let (auto, hover, vmouse, lock) = with_state_ref(|st| (st.auto_embed, st.hover, st.vmouse > 0, st.lock))
        .unwrap_or_default();
    vec![
        ("tu_nhung", "Tự nhúng", auto),
        ("hover", "Hover", hover),
        ("chuot_ao", "Chuột ảo", vmouse),
        ("am_theo_o", "Âm theo ô", audio::enabled()),
        ("khoa", "Khóa", lock),
        ("tiet_kiem", "Tiết kiệm", perf::saver()),
        ("vao_lai", "Tự vào lại", perf::rejoin()),
        ("an_danh", "Ẩn danh", single::anon()),
        ("tuyet", snow::snow_name(), snow::snow_enabled()),
        ("den_noel", snow::lights_name(), snow::lights_enabled()),
    ]
}

fn run(request: &Value) -> Result<(), String> {
    if !control() {
        return Err("Máy tính đang tắt quyền điều khiển".into());
    }
    if msgbox::is_open() || prompt::is_open() {
        return Err("Trên máy tính đang mở một hộp hỏi, trả lời xong rồi thử lại".into());
    }
    let text = |key: &str| request[key].as_str().unwrap_or_default();
    let main = hwnd_of(VM_MAIN.get());
    let account = || {
        let id = request["id"].as_u64();
        accounts::list()
            .into_iter()
            .find(|a| Some(a.id) == id)
            .ok_or_else(|| "Không còn tài khoản này".to_string())
    };
    match text("action") {
        "switch" => {
            let want = request["on"].as_bool().ok_or("Lệnh sai")?;
            let key = text("key");
            let now = switches().into_iter().find(|s| s.0 == key).ok_or("Lệnh sai")?.2;
            if now != want {
                let toolbar = |id| unsafe {
                    wm::SendMessageW(main, wm::WM_COMMAND, WPARAM(id), LPARAM(0));
                };
                match key {
                    "tu_nhung" => toolbar(ID_AUTO),
                    "hover" => toolbar(ID_HOVER),
                    "chuot_ao" => toolbar(ID_VMOUSE),
                    "am_theo_o" => toolbar(ID_SOUND),
                    "khoa" => toolbar(ID_LOCK),
                    "tiet_kiem" => perf::toggle_saver(),
                    "vao_lai" => perf::toggle_rejoin(),
                    "an_danh" => {
                        single::toggle_anon();
                        system_window::retheme();
                    }
                    "tuyet" => snow::toggle_snow(),
                    "den_noel" => snow::toggle_lights(),
                    _ => return Err("Lệnh sai".into()),
                }
                if switches().into_iter().any(|s| s.0 == key && s.2 != want) {
                    return Err("Không đổi được, xem thanh trạng thái trên máy tính".into());
                }
            }
        }
        "theme" => {
            // Chỉ nhận tên có trong danh sách, không để điện thoại chỉ đường dẫn file.
            let name = text("key");
            if !theme::list().iter().any(|t| t.0 == name) {
                return Err("Không có chủ đề này".into());
            }
            theme::choose(name);
            retheme_all(main);
        }
        "open" => start_accounts(vec![account()?]),
        "close" => {
            let a = account()?;
            let names = vec![a.name.clone()];
            lag::cancel(Some(&names));
            hush(&a.name);
            let mut closed = close_accounts(&names);
            for pid in outside_pids() {
                if roblox_watch::seen(pid).is_some_and(|v| v.uid == a.id) && close_pid(pid) {
                    closed += 1;
                }
            }
            if closed == 0 {
                return Err("Tài khoản này chưa mở".into());
            }
            log_event(&format!("Điện thoại đã đóng Roblox của {}", a.name));
        }
        "close_all" => {
            for name in WATCH.with(|w| w.borrow().keys().cloned().collect::<Vec<_>>()) {
                hush(&name);
            }
            log_event("Điện thoại yêu cầu đóng mọi Roblox");
            kill_all_roblox();
        }
        "delete" => {
            let a = account()?;
            accounts::remove(a.id)?;
            lag::set_profile(a.id, lag::Profile::default());
            sidebar::reload();
            log_event(&format!("Điện thoại đã xóa tài khoản {}", a.name));
        }
        _ => return Err("Hub bản này chưa có lệnh đó".into()),
    }
    sidebar::repaint();
    settings::refresh();
    Ok(())
}

fn hush(name: &str) {
    QUIET.with(|q| q.borrow_mut().insert(name.to_string(), Instant::now()));
}

/// Màu của chủ đề đang dùng, để app vẽ giống máy tính.
fn colors() -> Value {
    // COLORREF là 0x00BBGGRR, app cần RRGGBB.
    let rgb = |c: C| {
        let v = theme::get(c).0;
        (v & 0xFF) << 16 | (v & 0xFF00) | (v >> 16 & 0xFF)
    };
    json!({
        "bg": rgb(C::NenHub), "card": rgb(C::NenThe), "text": rgb(C::Chu), "muted": rgb(C::ChuPhu),
        "accent": rgb(C::MauNhan), "on_accent": rgb(C::ChuTrenNhan), "button": rgb(C::NutDam),
        "good": rgb(C::Xanh), "bad": rgb(C::Do),
    })
}

fn themes() -> Value {
    THEMES.with(|t| {
        let mut t = t.borrow_mut();
        match &*t {
            Some((at, list)) if at.elapsed() < Duration::from_secs(10) => list.clone(),
            _ => {
                let list = json!(theme::list());
                *t = Some((Instant::now(), list.clone()));
                list
            }
        }
    })
}

/// Đang có điện thoại xin ghép: hỏi người ngồi ở máy. Mặc định là "Không".
fn ask_pairing() {
    if msgbox::is_open() || prompt::is_open() {
        return;
    }
    let Some((phone, address, asked, answer)) = shared().asking.take() else {
        return;
    };
    if asked.elapsed() >= APPROVE_WAIT {
        return;
    }
    let text = wide_z(&format!(
        "Điện thoại \"{phone}\" ({address}) đã nhập đúng PIN và muốn ghép với hub này.\n\n\
         Nó sẽ xem được tên tài khoản và trạng thái; nếu bạn bật quyền điều khiển thì mở, đóng, xóa được. Chỉ bấm Có nếu đó là điện thoại của bạn."
    ));
    let main = hwnd_of(VM_MAIN.get());
    let flags = wm::MB_YESNO | wm::MB_ICONQUESTION | wm::MB_DEFBUTTON2 | wm::MB_TOPMOST;
    let yes = unsafe { msgbox::show(main, PCWSTR(text.as_ptr()), w!("Roblox Hub"), flags) } == wm::IDYES;
    // Hết 60 giây thì bên kia đã bỏ cuộc, gửi không tới cũng không sao.
    let _ = answer.try_send(yes && asked.elapsed() < APPROVE_WAIT);
}

fn update_status() {
    let alive = alive_pids();
    // PID -> tên, cho cả cửa sổ hub mở lẫn cửa sổ mở bằng Roblox.
    let mut pids: HashMap<u32, String> = ACCOUNT_PIDS.with(|m| {
        m.borrow()
            .iter()
            .filter(|(pid, _)| alive.contains(pid))
            .map(|(p, n)| (*p, n.clone()))
            .collect()
    });
    let saved = accounts::list();
    for pid in outside_pids() {
        let name = match roblox_watch::seen(pid) {
            Some(v) => saved.iter().find(|a| a.id == v.uid).map_or(v.name, |a| a.name.clone()),
            None => String::new(),
        };
        let name = if name.is_empty() { format!("Roblox (PID {pid})") } else { name };
        pids.insert(pid, name);
    }
    let slots: HashMap<u32, usize> = with_state_ref(|st| {
        st.embedded
            .iter()
            .map(|e| {
                let mut pid = 0;
                unsafe {
                    GetWindowThreadProcessId(hwnd_of(e.hwnd), Some(&mut pid));
                }
                (pid, e.slot + 1)
            })
            .collect()
    })
    .unwrap_or_default();

    let mut names: Vec<String> = saved.iter().map(|a| a.name.clone()).collect();
    let mut outside: Vec<&String> = pids.values().filter(|n| !names.contains(n)).collect();
    outside.sort();
    names.extend(outside.into_iter().cloned().collect::<Vec<_>>());

    let mut list = Vec::new();
    for name in &names {
        let pid = pids.iter().find(|(_, n)| *n == name).map(|(p, _)| *p);
        let uid = saved
            .iter()
            .find(|a| a.name == *name)
            .map(|a| a.id)
            .or_else(|| pid.and_then(roblox_watch::seen).map(|v| v.uid));
        let playing = pid.and(uid).and_then(roblox_watch::playing);
        watch(name, pid.is_some(), playing.is_some());
        list.push(json!({
            "id": saved.iter().find(|a| a.name == *name).map(|a| a.id),
            "name": single::mask(name),
            "open": pid.is_some(),
            "slot": pid.and_then(|p| slots.get(&p)),
            "game": playing.as_ref().map(|p| games::with_sea(&p.game, &p.place)),
            "time": playing.as_ref().and(uid).and_then(roblox_watch::time_in_game),
            "usage": pid.and_then(perf::usage),
        }));
    }
    // Cửa sổ ngoài không phải acc đã lưu biến mất khỏi danh sách khi đóng.
    let gone: Vec<String> = WATCH.with(|w| w.borrow().keys().filter(|k| !names.contains(k)).cloned().collect());
    for name in gone {
        watch(&name, false, false);
    }
    let switches: Vec<Value> = switches()
        .into_iter()
        .map(|(key, name, on)| json!({ "key": key, "name": name, "on": on }))
        .collect();
    let status = json!({
        "accounts": list,
        "control": control(),
        "switches": switches,
        "theme": theme::current(),
        "themes": themes(),
        "colors": colors(),
    });
    shared().status = status;
}

/// So với giây trước để biết acc vừa đóng hoặc vừa rơi khỏi game.
fn watch(name: &str, open: bool, in_game: bool) {
    let message = WATCH.with(|w| {
        let mut w = w.borrow_mut();
        if !open {
            let quiet = QUIET.with(|q| q.borrow().get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(15)));
            return w.remove(name).filter(|_| !quiet).map(|_| format!("{name}: Roblox đã đóng"));
        }
        let now = w.entry(name.to_string()).or_default();
        if in_game {
            *now = Watch { in_game: true, left: None };
        } else if now.in_game && now.left.get_or_insert_with(Instant::now).elapsed() >= OUT_OF_GAME {
            *now = Watch::default();
            return Some(format!("{name}: không còn trong game (có thể bị văng)"));
        }
        None
    });
    if let Some(text) = message {
        event(&text);
    }
}
