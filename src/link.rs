//! Máy chủ cho app điện thoại: TLS, ghép đôi bằng mã hub + PIN, xem trạng thái.
//! Không dính gì tới Windows (phần đó ở remote.rs) nên chạy thử được ở mọi máy.
//!
//! An toàn:
//! - Mã hub là 80 bit đầu của SHA-256 chứng chỉ TLS. Điện thoại chỉ nói chuyện với máy có
//!   đúng chứng chỉ đó, nên PIN không bao giờ gửi tới máy giả.
//! - Ghép đôi cần đúng PIN VÀ người dùng bấm đồng ý trên máy tính. Sau đó mỗi điện thoại
//!   dùng một khóa riêng; hub chỉ lưu bản băm của khóa.
//! - Chỉ nhận kết nối từ mạng nội bộ và Tailscale.
//! - Không có lệnh nào trả về cookie hay mật khẩu.
//!
//! Giao thức: mỗi dòng một đối tượng JSON, hỏi một dòng đáp một dòng.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::{Value, json};

pub const PORT: u16 = 47800;
pub const DISCOVERY_PORT: u16 = 47801;
const MAX_TRIES: u32 = 5;
const LOCKOUT: Duration = Duration::from_secs(15 * 60);
const AFTER_REJECT: Duration = Duration::from_secs(60);
const MAX_DEVICES: usize = 8;
const MAX_CONNECTIONS: usize = 16;
const MAX_PER_ADDRESS: usize = 4;
const MAX_LINE: u64 = 4096;

/// Những gì máy chủ cần từ hub.
pub trait Host: Send + Sync + 'static {
    /// None = hub chưa đặt PIN.
    fn check_pin(&self, pin: &str) -> Option<bool>;
    /// Hỏi người dùng trên máy tính; chờ tới khi có câu trả lời.
    fn approve(&self, phone: &str, address: &str) -> bool;
    /// Trạng thái hiện tại và các thông báo có số thứ tự lớn hơn `since`.
    fn status(&self, since: u64) -> Value;
    /// Lệnh điều khiển từ điện thoại đã ghép. Err là câu báo cho người dùng.
    fn command(&self, request: &Value) -> Result<(), String>;
    fn save_devices(&self, text: &str);
    fn log(&self, text: &str);
}

pub struct Identity {
    pub cert: Vec<u8>,
    /// Khóa riêng PKCS#8. Lưu xuống đĩa thì phải mã hóa.
    pub key: Vec<u8>,
}

impl Identity {
    pub fn generate() -> Option<Identity> {
        let made = rcgen::generate_simple_self_signed(vec!["roblox-hub".to_string()]).ok()?;
        Some(Identity {
            cert: made.cert.der().to_vec(),
            key: made.signing_key.serialize_der(),
        })
    }

    /// Mã hub dạng XXXX-XXXX-XXXX-XXXX. App tính lại y như vậy (HubId.java).
    pub fn hub_id(&self) -> String {
        hub_id(&self.cert)
    }
}

pub fn hub_id(cert: &[u8]) -> String {
    // Base32 bỏ các ký tự dễ nhầm: 0/O, 1/I.
    const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let hash = digest(&SHA256, cert);
    let mut bits = 0u128;
    for &b in &hash.as_ref()[..10] {
        bits = bits << 8 | b as u128;
    }
    let mut out = String::new();
    for i in 0..16 {
        if i > 0 && i % 4 == 0 {
            out.push('-');
        }
        out.push(ALPHABET[(bits >> (75 - 5 * i) & 31) as usize] as char);
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn token_hash(token: &str) -> String {
    hex(digest(&SHA256, token.as_bytes()).as_ref())
}

/// Chỉ mạng nội bộ, chính máy này và Tailscale (100.64.0.0/10).
pub fn allowed(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_private() || v4.is_loopback() || v4.is_link_local() || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(_) => false,
    }
}

#[derive(Clone)]
struct Device {
    hash: String,
    name: String,
    manufacturer: String,
    model: String,
    paired_at: u64,
    last_seen: u64,
}

impl Device {
    fn persisted(&self) -> Value {
        json!({
            "hash": self.hash, "name": self.name, "manufacturer": self.manufacturer,
            "model": self.model, "paired_at": self.paired_at, "last_seen": self.last_seen
        })
    }
}

#[derive(Default)]
struct Guard {
    fails: u32,
    blocked: Option<Instant>,
    asking: bool,
    devices: Vec<Device>,
    open: HashMap<IpAddr, usize>,
    last_saved: Option<Instant>,
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn clean_field(value: &str, max: usize) -> String {
    value.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
}

pub struct Server {
    host: Arc<dyn Host>,
    id: String,
    guard: Mutex<Guard>,
    stop: AtomicBool,
}

fn fail(error: &str) -> Value {
    json!({ "ok": false, "error": error })
}

impl Server {
    /// `devices` là nội dung đã lưu; đọc cả định dạng tab cũ để tương thích.
    pub fn new(host: Arc<dyn Host>, id: String, devices: &str) -> Arc<Server> {
        let devices = devices.lines().filter_map(|line| {
            if let Ok(v) = serde_json::from_str::<Value>(line) {
                let hash = v["hash"].as_str()?.to_string();
                if hash.len() != 64 { return None; }
                return Some(Device {
                    hash,
                    name: clean_field(v["name"].as_str().unwrap_or("Điện thoại"), 40),
                    manufacturer: clean_field(v["manufacturer"].as_str().unwrap_or(""), 40),
                    model: clean_field(v["model"].as_str().unwrap_or(""), 60),
                    paired_at: v["paired_at"].as_u64().unwrap_or(0),
                    last_seen: v["last_seen"].as_u64().unwrap_or(0),
                });
            }
            let (hash, name) = line.split_once('\t')?;
            (hash.len() == 64).then(|| Device {
                hash: hash.into(), name: clean_field(name, 40), manufacturer: String::new(),
                model: String::new(), paired_at: 0, last_seen: 0
            })
        }).collect();
        Arc::new(Server {
            host,
            id,
            guard: Mutex::new(Guard { devices, ..Default::default() }),
            stop: AtomicBool::new(false),
        })
    }

    fn guard(&self) -> MutexGuard<'_, Guard> {
        self.guard.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn device_count(&self) -> usize {
        self.guard().devices.len()
    }

    fn persist(&self, g: &mut Guard) {
        let saved = g.devices.iter().map(|d| d.persisted().to_string()).collect::<Vec<_>>().join("\n");
        self.host.save_devices(&saved);
        g.last_saved = Some(Instant::now());
    }

    /// Danh sách thiết bị; online chỉ khi heartbeat trong 60 giây gần nhất.
    pub fn devices(&self) -> Value {
        let now = unix_now();
        let g = self.guard();
        Value::Array(g.devices.iter().map(|d| json!({
            "id": d.hash, "name": d.name, "manufacturer": d.manufacturer, "model": d.model,
            "paired_at": d.paired_at, "last_seen": d.last_seen,
            "online": d.last_seen > 0 && now.saturating_sub(d.last_seen) <= 60
        })).collect())
    }

    /// Thu hồi đúng một thiết bị theo ID opaque (bản băm token), các thiết bị khác giữ nguyên.
    pub fn revoke_device(&self, id: &str) -> bool {
        let mut g = self.guard();
        let before = g.devices.len();
        g.devices.retain(|d| d.hash != id);
        if g.devices.len() == before { return false; }
        self.persist(&mut g);
        true
    }

    /// Bỏ mọi điện thoại đã ghép. Các yêu cầu tiếp theo trên kết nối cũ bị từ chối.
    pub fn forget_devices(&self) {
        let mut g = self.guard();
        g.devices.clear();
        self.persist(&mut g);
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Xử lý một dòng yêu cầu.
    pub fn answer(&self, line: &str, peer: IpAddr) -> Value {
        let Ok(request) = serde_json::from_str::<Value>(line) else {
            return fail("bad_request");
        };
        let text = |key: &str| request[key].as_str().unwrap_or_default();
        match text("op") {
            "pair" => self.pair(text("pin"), text("name"), text("manufacturer"), text("model"), peer),
            "devices" | "revoke" => {
                let hash = token_hash(text("token"));
                let mut g = self.guard();
                if !g.devices.iter().any(|d| d.hash == hash) { return fail("DEVICE_UNPAIRED"); }
                if !self.host.check_pin(text("pin")).unwrap_or(false) { return fail("wrong_pin"); }
                if text("op") == "devices" {
                    return json!({"ok": true, "devices": g.devices.iter().map(|d| json!({
                        "id": d.hash, "name": d.name, "manufacturer": d.manufacturer,
                        "model": d.model, "paired_at": d.paired_at, "last_seen": d.last_seen,
                        "online": unix_now().saturating_sub(d.last_seen) <= 60
                    })).collect::<Vec<_>>()});
                }
                let id = text("device_id");
                let before = g.devices.len();
                g.devices.retain(|d| d.hash != id);
                if before == g.devices.len() { return fail("DEVICE_NOT_FOUND"); }
                self.persist(&mut g);
                json!({"ok": true})
            }
            op @ ("status" | "cmd") => {
                let hash = token_hash(text("token"));
                if op == "cmd" {
                    // Giữ khóa xác thực trong suốt lệnh: thu hồi sẽ đợi lệnh hiện tại kết thúc.
                    // Khi revoke_device trả về, không còn lệnh đã xác thực nào đang chạy.
                    let mut g = self.guard();
                    let Some(device) = g.devices.iter_mut().find(|d| d.hash == hash) else {
                        return fail("DEVICE_UNPAIRED");
                    };
                    device.last_seen = unix_now();
                    if g.last_saved.is_none_or(|at| at.elapsed() >= Duration::from_secs(30)) {
                        self.persist(&mut g);
                    }
                    return match self.host.command(&request) {
                        Ok(()) => json!({ "ok": true }),
                        Err(message) => {
                            let mut reply = fail("refused");
                            reply["message"] = json!(message);
                            reply
                        }
                    };
                }
                {
                    let mut g = self.guard();
                    let Some(device) = g.devices.iter_mut().find(|d| d.hash == hash) else {
                        return fail("DEVICE_UNPAIRED");
                    };
                    device.last_seen = unix_now();
                    if g.last_saved.is_none_or(|at| at.elapsed() >= Duration::from_secs(30)) {
                        self.persist(&mut g);
                    }
                }
                let mut reply = self.host.status(request["since"].as_u64().unwrap_or(0));
                reply["ok"] = json!(true);
                reply
            }
            _ => fail("bad_request"),
        }
    }

    fn pair(&self, pin: &str, name: &str, manufacturer: &str, model: &str, peer: IpAddr) -> Value {
        let name = clean_field(name, 40);
        let name = if name.is_empty() { "Điện thoại".into() } else { name };
        let manufacturer = clean_field(manufacturer, 40);
        let model = clean_field(model, 60);
        {
            // Giữ khóa suốt lúc kiểm PIN để nhiều kết nối song song không lách được giới hạn.
            let mut g = self.guard();
            if let Some(left) = g.blocked.and_then(|t| t.checked_duration_since(Instant::now())) {
                let mut reply = fail("locked");
                reply["seconds"] = json!(left.as_secs() + 1);
                return reply;
            }
            if g.asking {
                return fail("busy");
            }
            if g.devices.len() >= MAX_DEVICES {
                return fail("full");
            }
            match self.host.check_pin(pin) {
                None => return fail("no_pin"),
                Some(false) => {
                    g.fails += 1;
                    if g.fails >= MAX_TRIES {
                        g.fails = 0;
                        g.blocked = Some(Instant::now() + LOCKOUT);
                        self.host.log("Điện thoại nhập sai PIN nhiều lần, khóa ghép đôi 15 phút");
                    }
                    return fail("wrong_pin");
                }
                Some(true) => {
                    g.fails = 0;
                    g.asking = true;
                }
            }
        }
        let yes = self.host.approve(&name, &peer.to_string());
        let mut bytes = [0u8; 32];
        let made = SystemRandom::new().fill(&mut bytes).is_ok();
        let mut g = self.guard();
        g.asking = false;
        if !yes || !made || self.stopped() {
            g.blocked = Some(Instant::now() + AFTER_REJECT);
            return fail("rejected");
        }
        let token = hex(&bytes);
        g.devices.push(Device {
            hash: token_hash(&token), name: name.clone(), manufacturer, model,
            paired_at: unix_now(), last_seen: unix_now(),
        });
        self.persist(&mut g);
        drop(g);
        self.host.log(&format!("Đã ghép điện thoại: {name}"));
        json!({ "ok": true, "token": token })
    }

    /// Nhận kết nối TLS tới khi shutdown(). Trả về ngay, chạy ở luồng riêng.
    // Nhà cung cấp "ring": đủ cho TLS trong mạng nội bộ và biên dịch được bằng cả MSVC lẫn MinGW.
    #[allow(deprecated)]
    pub fn serve(self: &Arc<Self>, listener: TcpListener, identity: &Identity) -> Result<(), String> {
        let tls = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(identity.cert.clone())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(identity.key.clone())),
            )
            .map_err(|e| e.to_string())?;
        let tls = Arc::new(tls);
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let server = self.clone();
        std::thread::spawn(move || {
            while !server.stopped() {
                match listener.accept() {
                    Ok((stream, address)) => server.clone().accept(stream, address, tls.clone()),
                    Err(_) => std::thread::sleep(Duration::from_millis(100)),
                }
            }
        });
        Ok(())
    }

    fn accept(self: Arc<Self>, stream: TcpStream, address: SocketAddr, tls: Arc<rustls::ServerConfig>) {
        let ip = address.ip();
        if !allowed(ip) {
            return;
        }
        {
            let mut g = self.guard();
            let total: usize = g.open.values().sum();
            let mine = g.open.get(&ip).copied().unwrap_or(0);
            if total >= MAX_CONNECTIONS || mine >= MAX_PER_ADDRESS {
                return;
            }
            g.open.insert(ip, mine + 1);
        }
        std::thread::spawn(move || {
            let _ = self.talk(stream, ip, tls);
            let mut g = self.guard();
            if let Some(n) = g.open.get_mut(&ip) {
                *n -= 1;
                if *n == 0 {
                    g.open.remove(&ip);
                }
            }
        });
    }

    fn talk(&self, stream: TcpStream, ip: IpAddr, tls: Arc<rustls::ServerConfig>) -> std::io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let session = rustls::ServerConnection::new(tls).map_err(std::io::Error::other)?;
        let mut channel = BufReader::new(rustls::StreamOwned::new(session, stream));
        let started = Instant::now();
        while !self.stopped() && started.elapsed() < Duration::from_secs(600) {
            let mut line = String::new();
            let n = (&mut channel).take(MAX_LINE).read_line(&mut line)?;
            // Hết dữ liệu, hoặc dòng dài quá mức cho phép.
            if n == 0 || !line.ends_with('\n') || self.stopped() {
                break;
            }
            let mut reply = self.answer(line.trim(), ip).to_string();
            reply.push('\n');
            let out = channel.get_mut();
            out.write_all(reply.as_bytes())?;
            out.flush()?;
        }
        Ok(())
    }

    /// Trả lời app đang tìm hub trong mạng LAN: "RHUB?<mã>" -> "RHUB!<cổng>".
    pub fn discover(self: &Arc<Self>, socket: UdpSocket, port: u16) {
        let server = self.clone();
        let _ = socket.set_read_timeout(Some(Duration::from_secs(1)));
        std::thread::spawn(move || {
            let mut buf = [0u8; 64];
            while !server.stopped() {
                let Ok((n, from)) = socket.recv_from(&mut buf) else {
                    continue;
                };
                if allowed(from.ip()) && buf[..n] == *format!("RHUB?{}", server.id).as_bytes() {
                    let _ = socket.send_to(format!("RHUB!{port}").as_bytes(), from);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        yes: bool,
        saved: Mutex<String>,
    }

    impl Host for Fake {
        fn check_pin(&self, pin: &str) -> Option<bool> {
            Some(pin == "2468")
        }
        fn approve(&self, _: &str, _: &str) -> bool {
            self.yes
        }
        fn status(&self, since: u64) -> Value {
            json!({ "since": since })
        }
        fn command(&self, request: &Value) -> Result<(), String> {
            if request["action"] == json!("open") { Ok(()) } else { Err("không".into()) }
        }
        fn save_devices(&self, text: &str) {
            *self.saved.lock().unwrap() = text.into();
        }
        fn log(&self, _: &str) {}
    }

    fn server(yes: bool) -> (Arc<Server>, Arc<Fake>) {
        let host = Arc::new(Fake { yes, saved: Mutex::new(String::new()) });
        (Server::new(host.clone(), "X".into(), ""), host)
    }

    const PEER: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);

    fn pair(s: &Server, pin: &str) -> Value {
        s.answer(&json!({ "op": "pair", "pin": pin, "name": "máy\tthử" }).to_string(), PEER)
    }

    #[test]
    fn pairs_then_reads_status() {
        let (s, host) = server(true);
        let token = pair(&s, "2468")["token"].as_str().unwrap().to_string();
        let ask = json!({ "op": "status", "token": token, "since": 7 }).to_string();
        assert_eq!(s.answer(&ask, PEER), json!({ "ok": true, "since": 7 }));
        let saved = host.saved.lock().unwrap().clone();
        assert!(!saved.contains(&token), "chỉ lưu bản băm");
        // Mở lại hub: điện thoại đã ghép vẫn dùng được, xóa rồi thì không.
        let again = Server::new(host.clone(), "X".into(), &saved);
        assert_eq!(again.answer(&ask, PEER)["ok"], json!(true));
        again.forget_devices();
        assert_eq!(again.answer(&ask, PEER)["error"], json!("DEVICE_UNPAIRED"));
    }

    #[test]
    fn commands_need_a_paired_phone() {
        let (s, _) = server(true);
        let token = pair(&s, "2468")["token"].as_str().unwrap().to_string();
        let cmd = |t: &str, a: &str| s.answer(&json!({ "op": "cmd", "token": t, "action": a }).to_string(), PEER);
        assert_eq!(cmd("sai", "open")["error"], json!("DEVICE_UNPAIRED"));
        assert_eq!(cmd(&token, "open"), json!({ "ok": true }));
        assert_eq!(cmd(&token, "xx")["message"], json!("không"));
        s.forget_devices();
        assert_eq!(cmd(&token, "open")["error"], json!("DEVICE_UNPAIRED"));
    }

    #[test]
    fn revoking_one_device_invalidates_its_old_token_and_preserves_others() {
        let (s, host) = server(true);
        let first = s.answer(&json!({
            "op": "pair", "pin": "2468", "name": "Samsung", "manufacturer": "Samsung", "model": "SM-S911B"
        }).to_string(), PEER);
        let second = s.answer(&json!({
            "op": "pair", "pin": "2468", "name": "Xiaomi", "manufacturer": "Xiaomi", "model": "23021RAAEG"
        }).to_string(), PEER);
        let token_a = first["token"].as_str().unwrap().to_string();
        let token_b = second["token"].as_str().unwrap().to_string();
        let devices = s.devices();
        assert_eq!(devices.as_array().unwrap().len(), 2);
        assert_eq!(devices[0]["model"], json!("SM-S911B"));
        let id_a = devices[0]["id"].as_str().unwrap().to_string();
        assert!(s.revoke_device(&id_a));
        assert_eq!(s.device_count(), 1);
        assert_eq!(s.answer(&json!({"op":"status","token":token_a}).to_string(), PEER)["error"], json!("DEVICE_UNPAIRED"));
        assert_eq!(s.answer(&json!({"op":"status","token":token_b}).to_string(), PEER)["ok"], json!(true));
        let persisted = host.saved.lock().unwrap().clone();
        let restored = Server::new(host.clone(), "X".into(), &persisted);
        assert_eq!(restored.device_count(), 1);
        assert_eq!(restored.answer(&json!({"op":"status","token":token_a}).to_string(), PEER)["error"], json!("DEVICE_UNPAIRED"));
        assert_eq!(restored.answer(&json!({"op":"status","token":token_b}).to_string(), PEER)["ok"], json!(true));
    }

    #[test]
    fn locks_after_wrong_pins() {
        let (s, _) = server(true);
        for _ in 0..MAX_TRIES {
            assert_eq!(pair(&s, "0000")["error"], json!("wrong_pin"));
        }
        assert_eq!(pair(&s, "2468")["error"], json!("locked"));
    }

    #[test]
    fn rejection_gives_no_token() {
        let (s, _) = server(false);
        let r = pair(&s, "2468");
        assert_eq!(r["error"], json!("rejected"));
        assert!(r["token"].is_null());
        assert_eq!(s.device_count(), 0);
    }

    #[test]
    fn only_local_addresses() {
        for ip in ["192.168.1.5", "10.0.0.2", "172.16.3.4", "100.100.1.1", "127.0.0.1"] {
            assert!(allowed(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "100.128.0.1", "172.32.0.1", "::1"] {
            assert!(!allowed(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn id_has_fixed_shape() {
        let id = hub_id(b"chung chi");
        assert_eq!(id.len(), 19);
        assert_eq!(id, hub_id(b"chung chi"));
        assert_ne!(id, hub_id(b"chung chi khac"));
    }
}
