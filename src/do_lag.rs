//! Đo lag (Giai đoạn 0): việc nào giữ luồng giao diện lâu, và chuột/phím phải chờ bao lâu.
//! Cứ 10 giây ghi gộp vào nhật ký, chỉ khi có chỗ chậm.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::GetCurrentThreadId;

use super::log_event;

/// Một việc chạy từ ngần này trở lên là đủ để thấy khựng.
const CHAM_MS: u128 = 16;
/// Chuột/phím chờ từ ngần này trở lên mới tính.
const TRE_MS: u32 = 50;
const MOI: Duration = Duration::from_secs(10);

#[derive(Default, Clone, Copy)]
struct Muc {
    lau_nhat: u128,
    /// Cộng dồn, tính bằng micro giây: việc ngắn mà chạy dày vẫn lộ ra.
    tong_us: u128,
    so_lan: u32,
}

/// Cộng dồn từ ngần này trong một kỳ báo cáo (2% thời gian) thì cũng ghi.
const TONG_MS: u128 = 200;

thread_local! {
    static CHAM: RefCell<BTreeMap<&'static str, Muc>> = const { RefCell::new(BTreeMap::new()) };
    static LAN_BAO: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn ghi(ten: &'static str, lau: Duration) {
    CHAM.with(|c| {
        let mut c = c.borrow_mut();
        let muc = c.entry(ten).or_default();
        muc.lau_nhat = muc.lau_nhat.max(lau.as_millis());
        muc.tong_us += lau.as_micros();
        muc.so_lan += 1;
    });
}

/// Chạy `f` và ghi lại thời gian.
pub fn do_viec<R>(ten: &'static str, f: impl FnOnce() -> R) -> R {
    let _buoc = buoc(ten);
    let bat_dau = Instant::now();
    let ket_qua = f();
    ghi(ten, bat_dau.elapsed());
    ket_qua
}

/// Gọi trong hook chuột/phím. `luc` là giờ Windows tạo ra sự kiện.
/// Hook chạy trên luồng giao diện, nên chờ lâu nghĩa là luồng này đang bận.
pub fn do_tre(luc: u32) {
    let tre = unsafe { GetTickCount() }.wrapping_sub(luc);
    // Số quá lớn là do đồng hồ lệch, bỏ qua.
    if (TRE_MS..10_000).contains(&tre) {
        ghi("chuot_phim_phai_cho", Duration::from_millis(tre.into()));
    }
}

/// Gọi từ bộ hẹn giờ.
pub fn bao_cao() {
    NHIP.store(unsafe { GetTickCount() }.max(1), Relaxed);
    let lan_truoc = LAN_BAO.get();
    if lan_truoc.is_some_and(|t| t.elapsed() < MOI) {
        return;
    }
    LAN_BAO.set(Some(Instant::now()));
    let cham = CHAM.with(|c| std::mem::take(&mut *c.borrow_mut()));
    let dong: Vec<String> = cham
        .iter()
        .filter(|(_, m)| m.lau_nhat >= CHAM_MS || m.tong_us >= TONG_MS * 1000)
        .map(|(ten, m)| {
            format!("{ten} {} ms (x{}, tổng {} ms)", m.lau_nhat, m.so_lan, m.tong_us / 1000)
        })
        .collect();
    if dong.is_empty() {
        return;
    }
    log_event(&format!("ĐO LAG 10s: {}", dong.join(", ")));
}

// ---- Giám sát treo: luồng phụ ghi lại luồng giao diện đang kẹt ở bước nào. ----

static LUONG_GD: AtomicU32 = AtomicU32::new(0);
static NHIP: AtomicU32 = AtomicU32::new(0);
static BUOC: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
const TREO_MS: u32 = 5000;

fn ds_buoc() -> std::sync::MutexGuard<'static, Vec<&'static str>> {
    BUOC.lock().unwrap_or_else(|e| e.into_inner())
}

/// Giữ giá trị này trong suốt một bước; ra khỏi phạm vi thì tự bỏ đánh dấu.
pub struct Buoc(bool);

impl Drop for Buoc {
    fn drop(&mut self) {
        if self.0 {
            ds_buoc().pop();
        }
    }
}

/// Đánh dấu bước đang làm. Chỉ tính trên luồng giao diện.
pub fn buoc(ten: &'static str) -> Buoc {
    let dung_luong = unsafe { GetCurrentThreadId() } == LUONG_GD.load(Relaxed);
    if dung_luong {
        ds_buoc().push(ten);
    }
    Buoc(dung_luong)
}

/// Gọi một lần từ luồng giao diện.
pub fn khoi_dong_giam_sat() {
    LUONG_GD.store(unsafe { GetCurrentThreadId() }, Relaxed);
    std::thread::spawn(|| {
        let mut dang_treo = false;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let nhip = NHIP.load(Relaxed);
            if nhip == 0 {
                continue;
            }
            let dung = unsafe { GetTickCount() }.wrapping_sub(nhip);
            // Nhịp vừa cập nhật sau khi đọc giờ thì hiệu số bị quay vòng: bỏ qua.
            let treo = (TREO_MS..u32::MAX / 2).contains(&dung);
            if treo && !dang_treo {
                let buoc = ds_buoc().join(" > ");
                log_event(&format!("TREO: giao diện đứng {dung} ms, bước đang làm: [{buoc}]"));
            } else if !treo && dang_treo {
                log_event("TREO: giao diện chạy lại");
            }
            dang_treo = treo;
        }
    });
}