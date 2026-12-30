//! Thanh bên phải: game đang chọn và danh sách tài khoản. Bật/tắt bằng nút "Tài khoản".

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_NORMAL,
};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::Graphics::GdiPlus as gp;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::theme::C;
use super::*;

const ID_SEARCH: usize = 2001;
const ID_JOB: usize = 2002;
/// Chỗ cho ô Job ID và dòng kết quả, nằm giữa thẻ game và hai hàng nút.
const JOB_ROWS: f32 = 60.0;

/// Kết quả kiểm tra Job ID đang nhập.
#[derive(Clone, Default, PartialEq)]
enum JobState {
    #[default]
    Empty,
    BadFormat,
    Checking,
    Done(extra::Lookup),
}

#[derive(Clone, Default)]
struct JobCheck {
    place: String,
    job: String,
    state: JobState,
}

thread_local! {
    static JOB_EDIT: Cell<isize> = const { Cell::new(0) };
    static JOB: RefCell<JobCheck> = RefCell::new(JobCheck::default());
}

static JOB_RESULT: std::sync::Mutex<Option<(String, String, extra::Lookup)>> =
    std::sync::Mutex::new(None);

/// Job ID có dạng 8-4-4-4-12 ký tự hex. Chặn chữ lạ trước khi ghép vào đường dẫn.
fn parse_job(input: &str) -> Option<String> {
    let t = input.trim().to_ascii_lowercase();
    let ok = t.len() == 36
        && t.bytes().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        });
    ok.then_some(t)
}

#[test]
fn reads_job_id() {
    let id = "0f8fad5b-d9cb-469f-a165-70867728950e";
    assert_eq!(
        parse_job(&format!("  {}  ", id.to_uppercase())).as_deref(),
        Some(id)
    );
    assert_eq!(parse_job("0f8fad5b-d9cb-469f-a165-70867728950&"), None);
    assert_eq!(parse_job("abc"), None);
}

/// Đọc lại ô Job ID (và ID game); có gì đổi thì kiểm tra lại ở luồng nền.
fn job_changed() {
    let place = current_place();
    let edit = hwnd_of(JOB_EDIT.get());
    let mut buf = [0u16; 64];
    let n = unsafe { wm::GetWindowTextW(edit, &mut buf) };
    let text = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    unsafe {
        if km::IsWindowEnabled(edit).as_bool() == place.is_empty() {
            let _ = km::EnableWindow(edit, !place.is_empty());
        }
        let _ = gdi::InvalidateRect(edit, None, true);
    }
    let parsed = parse_job(&text);
    let state = if place.is_empty() || text.trim().is_empty() {
        JobState::Empty
    } else if parsed.is_none() {
        JobState::BadFormat
    } else {
        JobState::Checking
    };
    let job = parsed.unwrap_or_default();
    JOB.with(|j| {
        *j.borrow_mut() = JobCheck {
            place: place.clone(),
            job: job.clone(),
            state: state.clone(),
        }
    });
    if state == JobState::Checking {
        std::thread::spawn(move || {
            let found = extra::look_up(&place, &job, 10);
            *JOB_RESULT.lock().unwrap_or_else(|e| e.into_inner()) = Some((place, job, found));
        });
    }
    repaint();
}

/// Gọi mỗi giây: nhận kết quả kiểm tra, và kiểm tra lại khi ID game đổi.
fn check_job() {
    if !OPEN.get() {
        return;
    }
    let result = JOB_RESULT.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some((place, job, found)) = result {
        // Kết quả của Job ID cũ thì bỏ.
        JOB.with(|j| {
            let mut j = j.borrow_mut();
            if j.place == place && j.job == job {
                j.state = JobState::Done(found);
            }
        });
        repaint();
    }
    if JOB.with(|j| j.borrow().place != current_place()) {
        job_changed();
    }
}

/// Server mà tài khoản đang ở, nếu log Roblox đã cho biết Job ID.
fn server_of(user: u64) -> Option<roblox_watch::Playing> {
    roblox_watch::playing(user).filter(|p| !p.job.is_empty())
}

/// "placeId@jobId" khi Job ID dùng được: tìm thấy, hoặc Roblox không cho biết.
fn join_target() -> Option<String> {
    JOB.with(|j| {
        let j = j.borrow();
        matches!(
            j.state,
            JobState::Done(extra::Lookup::Found(..) | extra::Lookup::Unknown)
        )
        .then(|| format!("{}@{}", j.place, j.job))
    })
}

/// Có Job ID và acc này chưa ở đúng server đó.
fn can_join(user: u64) -> bool {
    join_target()
        .is_some_and(|t| server_of(user).is_none_or(|p| !t.ends_with(&format!("@{}", p.job))))
}

/// Dòng chữ dưới ô Job ID và có nên tô đỏ không.
fn job_line() -> (String, bool) {
    if current_place().is_empty() {
        return (String::new(), false);
    }
    match JOB.with(|j| j.borrow().state.clone()) {
        JobState::Empty => ("Nhập Job ID để hiện nút Join".into(), false),
        JobState::BadFormat => ("Job ID không đúng dạng".into(), true),
        JobState::Checking => ("Đang kiểm tra server…".into(), false),
        JobState::Done(extra::Lookup::Found(playing, max)) => {
            (format!("Có server này · {playing}/{max} người"), false)
        }
        JobState::Done(extra::Lookup::Missing) => ("Không có server công khai này".into(), true),
        JobState::Done(extra::Lookup::Unknown) => {
            ("Chưa kiểm tra được, vẫn Join được".into(), false)
        }
    }
}

fn job_frame(s: f32, width: i32) -> RECT {
    let px = |v: f32| (v * s) as i32;
    let pad = px(labels::size("/sidebar/le"));
    rect(
        pad,
        px(48.0) + px(68.0) + px(8.0),
        width - 2 * pad,
        px(32.0),
    )
}

#[derive(Clone, Copy)]
enum Action {
    Close,
    Add,
    OpenAll,
    Launch(u64),
    /// Mở tài khoản vào server theo Job ID đang nhập.
    Join(u64),
    /// Chép Job ID của server tài khoản này (user id) đang chơi, và điền vào ô.
    CopyJob(u64),
    /// FPS và đồ họa của một acc (user id), 0 = cửa sổ mở bằng Roblox.
    Fps(u64),
    /// Bấm ảnh game: chọn trong các game yêu thích.
    PickGame,
    Login,
    Delete(u64),
    Edit(u64),
    PickGroup,
    More,
    CloseAll,
    OpenRoblox,
    FoldHub,
    FoldOutside,
    Kill(u32),
    /// Đóng Roblox của một tài khoản trong hub.
    CloseOne(u64),
    /// Nút mờ, không bấm được.
    Disabled,
}

#[derive(Default, Clone)]
struct Profile {
    avatar: Option<PathBuf>,
    expired: bool,
    blocked: bool,
}

#[derive(Default, Clone)]
struct Game {
    place: String,
    name: String,
    icon: Option<PathBuf>,
}

thread_local! {
    static PANEL: Cell<isize> = const { Cell::new(0) };
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static SCROLL: Cell<i32> = const { Cell::new(0) };
    /// (chiều cao danh sách, mép trên danh sách) của lần dựng bố cục gần nhất.
    static METRICS: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    /// Đang kéo thanh cuộn: chỗ nắm trên nút kéo.
    static BAR: Cell<Option<i32>> = const { Cell::new(None) };
    static GDIPLUS: Cell<usize> = const { Cell::new(0) };
    static LIST: RefCell<Vec<accounts::Account>> = const { RefCell::new(Vec::new()) };
    static PROFILES: RefCell<HashMap<u64, Profile>> = RefCell::new(HashMap::new());
    static GAME: RefCell<Game> = RefCell::new(Game::default());
    static RUNNING: RefCell<std::collections::HashSet<String>> = RefCell::new(Default::default());
    static NOTES: RefCell<notes::Notes> = RefCell::new(Default::default());
    /// Nhóm đang lọc; rỗng = tất cả.
    static GROUP: RefCell<String> = const { RefCell::new(String::new()) };
    static STATES: RefCell<String> = const { RefCell::new(String::new()) };
    static FOLD: Cell<(bool, bool)> = const { Cell::new((false, false)) };
    static EDIT: Cell<isize> = const { Cell::new(0) };
    static SEARCH: RefCell<String> = const { RefCell::new(String::new()) };
    /// Thứ tự thẻ do người dùng kéo thả (ID tài khoản).
    static ORDER: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    /// Đang kéo: (ID hoặc PID, điểm bắt đầu x, y, đã kéo đủ xa, thẻ thuộc ngăn "Mở bằng Roblox").
    static PULL: Cell<Option<(u64, i32, i32, bool, bool)>> = const { Cell::new(None) };
    /// Thứ tự thẻ ngăn "Mở bằng Roblox" (PID). Chỉ nhớ trong lần chạy này.
    static OUTSIDE_ORDER: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static TICKS: Cell<u32> = const { Cell::new(0) };
    /// Điểm bắt đầu danh sách; từ đây trở xuống do GPUI vẽ, panel GDI được khoét.
    static GPUI_LIST_TOP: Cell<i32> = const { Cell::new(214) };
}

fn panel() -> HWND {
    hwnd_of(PANEL.get())
}

pub fn is_open() -> bool {
    OPEN.get()
}

/// Mép trên danh sách tính từ panel; vùng phía dưới do GPUI đảm nhiệm.
pub fn gpui_list_top() -> i32 {
    GPUI_LIST_TOP.get()
}

/// Dữ liệu bất biến cho lớp GPUI. Được chụp ngoài render; đường dẫn ảnh chỉ
/// chuyển sang bộ nạp ảnh GPUI, không đọc file trong vòng lặp dựng danh sách.
#[derive(Clone, Default, PartialEq)]
pub struct GpuiCard {
    pub id: u64,
    pub name: String,
    pub avatar: Option<PathBuf>,
    pub usage: String,
    pub status: String,
    pub game: String,
}

pub fn gpui_bounds(parent: HWND) -> [i32; 4] {
    if !OPEN.get() {
        return [0; 4];
    }
    unsafe {
        let mut r = RECT::default();
        if wm::GetWindowRect(panel(), &mut r).is_err() {
            return [0; 4];
        }
        let mut p = POINT {
            x: r.left,
            y: r.top,
        };
        let _ = gdi::ScreenToClient(parent, &mut p);
        [p.x, p.y, r.right - r.left, r.bottom - r.top]
    }
}

pub fn gpui_cards() -> Vec<GpuiCard> {
    if !OPEN.get() {
        return Vec::new();
    }
    visible()
        .into_iter()
        .map(|account| {
            let profile =
                PROFILES.with(|p| p.borrow().get(&account.id).cloned().unwrap_or_default());
            let (mut status, _) = state_of(&account, &profile);
            if let Some(slot) = slot_of(&account) {
                status = format!("Slot {:02} · {status}", slot + 1);
            }
            let game = roblox_watch::game_of(account.id).unwrap_or_default();
            GpuiCard {
                id: account.id,
                name: single::mask(&account.name),
                avatar: profile.avatar.filter(|_| !single::anon()),
                usage: usage_of(&account.name).unwrap_or_default(),
                status,
                game,
            }
        })
        .collect()
}

pub fn repaint() {
    if let Some(sheet) = VIEW.with(|view| view.borrow_mut().take()) {
        unsafe {
            let _ = gdi::DeleteObject(sheet.bmp);
        }
    }
    unsafe {
        let _ = gdi::RedrawWindow(
            panel(),
            None,
            None,
            gdi::RDW_INVALIDATE | gdi::RDW_UPDATENOW | gdi::RDW_ALLCHILDREN,
        );
    }
}

/// Chỉ đổi vị trí cuộn: dùng lại bitmap đã cache, không dựng lại toàn bộ card.
fn repaint_cached() {
    unsafe {
        let _ = gdi::InvalidateRect(panel(), None, false);
    }
}

/// Vẽ đồng bộ sau khi kết thúc kéo: tránh giữ lại khung cũ của thẻ ở vị trí nguồn.
fn repaint_now() {
    repaint();
    unsafe {
        let flags = gdi::RDW_INVALIDATE | gdi::RDW_UPDATENOW | gdi::RDW_ALLCHILDREN;
        let _ = gdi::RedrawWindow(panel(), None, None, flags);
    }
}

pub fn create(main: HWND) {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = wm::WNDCLASSEXW {
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            hCursor: wm::LoadCursorW(None, wm::IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("RobloxHubSide"),
            ..Default::default()
        };
        wm::RegisterClassExW(&class);
        let h = wm::CreateWindowExW(
            wm::WINDOW_EX_STYLE(0),
            w!("RobloxHubSide"),
            w!(""),
            wm::WS_CHILD | wm::WS_CLIPCHILDREN,
            0,
            0,
            0,
            0,
            main,
            None,
            instance,
            None,
        )
        .unwrap_or_default();
        PANEL.set(h.0 as isize);
        EDIT.set(system_window::search_box(h, ID_SEARCH).0 as isize);
        JOB_EDIT.set(system_window::job_box(h, ID_JOB).0 as isize);
        let _ = km::EnableWindow(hwnd_of(JOB_EDIT.get()), !current_place().is_empty());
        let input = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0usize;
        gp::GdiplusStartup(&mut token, &input, std::ptr::null_mut());
        GDIPLUS.set(token);
        // Mỗi giây: ID game trên thanh trên đổi thì tải lại tên và ảnh.
        wm::SetTimer(h, 1, 1000, None);
        // Hỏi Roblox ngay khi mở hub, để nhận cookie mới nếu có.
        accounts::refresh(accounts::list());
    }
}

pub fn place(x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        if w > 0 {
            let _ = wm::MoveWindow(panel(), x, y, w, h, false);
            let s = scale_of(panel());
            // Khoét phần danh sách khỏi panel Win32 để bề mặt GPUI phía sau lộ ra.
            // Phần header và các ô nhập/nút phía trên vẫn do panel cũ quản lý.
            let list_top = build(panel()).list_top.max(0).min(h);
            GPUI_LIST_TOP.set(list_top);
            // Giữ HWND panel nguyên chiều cao; không SetWindowRgn ở đây.
            // GPUI sibling phải được đặt đúng full-client bounds và hiện rõ phía trên.
            let khung = super::gpui_vo::khung();
            let mut parent_rc = RECT::default();
            let parent = wm::GetParent(panel()).unwrap_or_default();
            let _ = wm::GetClientRect(parent, &mut parent_rc);
            let _ = wm::SetWindowPos(
                khung,
                HWND_TOP,
                0,
                0,
                parent_rc.right,
                parent_rc.bottom,
                wm::SWP_NOACTIVATE | wm::SWP_SHOWWINDOW,
            );
            let _ = wm::ShowWindow(khung, wm::SW_SHOWNA);
            let frame = search_frame(s, w);
            let (pad, th) = ((10.0 * s) as i32, (18.0 * s) as i32);
            let edit = hwnd_of(EDIT.get());
            wm::SendMessageW(edit, 0x0030, WPARAM(FONT.get() as usize), LPARAM(1));
            let _ = wm::MoveWindow(
                edit,
                frame.left + pad,
                (frame.top + frame.bottom - th) / 2,
                frame.right - frame.left - 2 * pad,
                th,
                true,
            );
            let job = job_frame(s, w);
            let job_edit = hwnd_of(JOB_EDIT.get());
            wm::SendMessageW(job_edit, 0x0030, WPARAM(FONT.get() as usize), LPARAM(1));
            let _ = wm::MoveWindow(
                job_edit,
                job.left + pad,
                (job.top + job.bottom - th) / 2,
                job.right - job.left - 2 * pad,
                th,
                true,
            );
            let _ = wm::ShowWindow(panel(), wm::SW_SHOWNA);
            // Chỉ đánh dấu: các ô chưa dời xong, vẽ ngay ở đây chỉ làm chậm và lệch hình.
            if let Some(sheet) = VIEW.with(|v| v.borrow_mut().take()) {
                let _ = gdi::DeleteObject(sheet.bmp);
            }
            let _ = gdi::RedrawWindow(
                panel(),
                None,
                None,
                gdi::RDW_INVALIDATE | gdi::RDW_ALLCHILDREN,
            );
        } else {
            let _ = wm::ShowWindow(panel(), wm::SW_HIDE);
        }
    }
}

pub fn toggle() {
    OPEN.set(!OPEN.get());
    if OPEN.get() {
        GAME.with(|g| g.borrow_mut().place.clear());
        reload();
        check_game();
        check_job();
        check_running();
    }
    with_state(layout);
}

/// Nút "Thêm tài khoản" trên thanh công cụ và trong menu khay.
pub fn add_account() {
    if !OPEN.get() {
        toggle();
    }
    run(Action::Add);
}

/// Đọc lại danh sách, kiểm tra phiên và tải ảnh.
pub fn reload() {
    let list = accounts::list();
    // Vừa đăng nhập lại thì bỏ dấu hết hạn cũ.
    PROFILES.with(|p| p.borrow_mut().values_mut().for_each(|v| v.expired = false));
    LIST.with(|l| *l.borrow_mut() = list.clone());
    ORDER.with(|o| *o.borrow_mut() = load_order_ids());
    reload_notes();
    accounts::refresh(list);
    repaint();
}

/// Báo ở khay khi một acc vừa chuyển sang trạng thái xấu.
fn alert(id: u64, what: &str) {
    if let Some(a) = accounts::list().into_iter().find(|a| a.id == id) {
        let main = super::gpui_vo::vo();
        tray::notify(main, &format!("{}: {what}", a.name));
    }
}

pub fn set_profile(id: u64, avatar: Option<PathBuf>, expired: Option<bool>) {
    let was = PROFILES.with(|p| p.borrow().get(&id).is_some_and(|p| p.expired));
    if expired == Some(true) && !was {
        alert(id, "hết phiên đăng nhập");
    }
    PROFILES.with(|p| {
        let mut p = p.borrow_mut();
        let entry = p.entry(id).or_default();
        if avatar.is_some() {
            entry.avatar = avatar;
        }
        if let Some(e) = expired {
            entry.expired = e;
        }
    });
    repaint();
}

pub fn set_blocked(id: u64, blocked: bool) {
    let was = PROFILES.with(|p| p.borrow().get(&id).is_some_and(|p| p.blocked));
    if blocked && !was {
        alert(id, "bị khóa hoặc cần xác minh");
    }
    PROFILES.with(|p| p.borrow_mut().entry(id).or_default().blocked = blocked);
    repaint();
}

pub fn set_blocked_by_name(name: &str, blocked: bool) {
    if let Some(a) = accounts::list().into_iter().find(|a| a.name == name) {
        set_blocked(a.id, blocked);
    }
}

pub fn reload_notes() {
    NOTES.with(|n| *n.borrow_mut() = notes::load());
    // Nhóm đang lọc không còn ai thì quay về tất cả.
    if !groups().contains(&GROUP.with(|g| g.borrow().clone())) {
        GROUP.with(|g| g.borrow_mut().clear());
    }
    repaint();
}

fn note_of(id: u64) -> notes::Note {
    NOTES.with(|n| n.borrow().get(&id).cloned().unwrap_or_default())
}

fn groups() -> Vec<String> {
    let mut all: Vec<String> = LIST.with(|l| {
        l.borrow()
            .iter()
            .map(|a| note_of(a.id).group)
            .filter(|g| !g.is_empty())
            .collect()
    });
    all.sort();
    all.dedup();
    all
}

/// Tài khoản thuộc nhóm đang lọc, cùng nhóm đứng cạnh nhau, chưa có nhóm ở cuối.
fn visible() -> Vec<accounts::Account> {
    let group = GROUP.with(|g| g.borrow().clone());
    let mut list = LIST.with(|l| l.borrow().clone());
    list.retain(|a| group.is_empty() || note_of(a.id).group == group);
    let search = SEARCH.with(|s| s.borrow().clone());
    list.retain(|a| {
        let n = note_of(a.id);
        matches(&search, &[&a.name, &n.group, &n.note])
    });
    let order = keep_order();
    // Chỉ xếp theo thứ tự đã nhớ: sửa nhóm, ghi chú, đăng nhập lại không làm thẻ đổi chỗ.
    list.sort_by_cached_key(|a| {
        order
            .iter()
            .position(|id| *id == a.id)
            .unwrap_or(usize::MAX)
    });
    list
}

/// Mọi từ đã gõ đều phải có trong tên, nhóm hoặc ghi chú. Không phân biệt hoa thường.
fn matches(search: &str, fields: &[&str]) -> bool {
    let all = fields.join(" ").to_lowercase();
    search
        .to_lowercase()
        .split_whitespace()
        .all(|word| all.contains(word))
}

/// Đưa `from` tới đúng vị trí của `to`.
fn moved(mut ids: Vec<u64>, from: u64, to: u64) -> Vec<u64> {
    let find = |ids: &[u64], id| ids.iter().position(|x| *x == id);
    if let (Some(a), Some(b)) = (find(&ids, from), find(&ids, to)) {
        ids.remove(a);
        ids.insert(b, from);
    }
    ids
}

#[test]
fn search_and_reorder() {
    assert!(matches("an FARM", &["An123", "Farm", ""]));
    assert!(!matches("binh", &["An123", "", ""]));
    assert_eq!(moved(vec![1, 2, 3], 1, 3), vec![2, 3, 1]);
    assert_eq!(moved(vec![1, 2, 3], 3, 1), vec![3, 1, 2]);
}

fn order_path() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("RobloxHub");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("order.txt"))
}

fn load_order_ids() -> Vec<u64> {
    order_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.parse().ok())
        .collect()
}

/// Nhớ chỗ của mọi tài khoản. Lần đầu giữ thứ tự đang có; tài khoản thêm sau lên đầu.
fn keep_order() -> Vec<u64> {
    thread_local!(static SEEDED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    let mut order = ORDER.with(|o| o.borrow().clone());
    let all = LIST.with(|l| l.borrow().clone());
    let new: Vec<u64> = all
        .iter()
        .map(|a| a.id)
        .filter(|id| !order.contains(id))
        .collect();
    if all.is_empty() {
        return order;
    }
    let first = !SEEDED.replace(true);
    if new.is_empty() {
        return order;
    }
    if first {
        order.extend(new);
    } else {
        order.splice(0..0, new);
    }
    ORDER.with(|o| *o.borrow_mut() = order.clone());
    if let Some(path) = order_path() {
        let text: Vec<String> = order.iter().map(u64::to_string).collect();
        let _ = std::fs::write(path, text.join("\n"));
    }
    order
}

fn drop_card(from: u64, to: u64, merge: bool) {
    if from == to {
        return;
    }
    // Thả vào giữa thẻ = gom chung nhóm; thả ở mép = xếp cạnh thẻ đó (theo nhóm của nó).
    let mut group = note_of(to).group;
    if merge && group.is_empty() {
        let all = groups();
        group = (1..)
            .map(|i| format!("Nhóm {i}"))
            .find(|g| !all.contains(g))
            .unwrap_or_default();
        if let Err(e) = notes::set_group(to, &group) {
            return status(format!("Không lưu được nhóm: {e}"));
        }
    }
    if note_of(from).group != group {
        if let Err(e) = notes::set_group(from, &group) {
            return status(format!("Không lưu được nhóm: {e}"));
        }
    }
    reload_notes();
    // Thứ tự đầy đủ, kể cả những thẻ đang bị lọc đi.
    let mut all = LIST.with(|l| l.borrow().iter().map(|a| a.id).collect::<Vec<_>>());
    let order = ORDER.with(|o| o.borrow().clone());
    all.sort_by_key(|id| order.iter().position(|x| x == id).unwrap_or(usize::MAX));
    let all = moved(all, from, to);
    if let Some(p) = order_path() {
        let text: String = all.iter().map(|id| format!("{id}\n")).collect();
        if std::fs::write(p, text).is_err() {
            status("Không lưu được thứ tự tài khoản".into());
        }
    }
    ORDER.with(|o| *o.borrow_mut() = all);
    repaint();
}

/// Cả danh sách vẽ sẵn một lần lúc nhấc thẻ. Trong lúc kéo chỉ chép các mảnh ảnh này,
/// không dựng lại bố cục hay vẽ lại chữ và ảnh đại diện.
struct Sheet {
    bmp: gdi::HBITMAP,
    size: (i32, i32),
    list_top: i32,
    pad: i32,
    card: (i32, i32),
    content: i32,
    pitch: i32,
    head_h: i32,
    heads: Vec<i32>,
    /// (ID hoặc PID, thuộc ngăn "Mở bằng Roblox", vị trí y khi chưa cuộn).
    cards: Vec<(u64, bool, i32)>,
}

impl Sheet {
    fn ids(&self, outside: bool) -> Vec<u64> {
        self.cards
            .iter()
            .filter(|c| c.1 == outside)
            .map(|c| c.0)
            .collect()
    }
    fn first(&self, outside: bool) -> i32 {
        self.cards
            .iter()
            .find(|c| c.1 == outside)
            .map_or(0, |c| c.2)
    }
}

/// Vẽ toàn bộ danh sách (kể cả phần đang cuộn khuất) vào một ảnh.
fn snapshot(hwnd: HWND) -> Sheet {
    let scroll = SCROLL.replace(0);
    let layout = build(hwnd);
    let s = layout.s;
    let px = |v: f32| (v * s) as i32;
    let mut rc = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(hwnd, &mut rc);
    }
    rc.right = rc.right.max(1);
    rc.bottom = rc
        .bottom
        .max(layout.list_top + layout.content + px(8.0))
        .max(1);
    let bmp = unsafe {
        let screen = gdi::GetDC(hwnd);
        let memory = gdi::CreateCompatibleDC(screen);
        let bmp = gdi::CreateCompatibleBitmap(screen, rc.right, rc.bottom);
        let old = gdi::SelectObject(memory, bmp);
        draw(memory, hwnd, rc);
        gdi::SelectObject(memory, old);
        let _ = gdi::DeleteDC(memory);
        gdi::ReleaseDC(hwnd, screen);
        bmp
    };
    SCROLL.set(scroll);
    let pad = px(labels::size("/sidebar/le"));
    let card_h = labels::size("/the/cao");
    let mut cards: Vec<(u64, bool, i32)> = section(&layout, false)
        .iter()
        .map(|c| (c.1, false, c.0.top))
        .collect();
    cards.extend(section(&layout, true).iter().map(|c| (c.1, true, c.0.top)));
    Sheet {
        bmp,
        size: (rc.right, rc.bottom),
        list_top: layout.list_top,
        pad,
        card: (rc.right - 2 * pad, px(card_h)),
        content: layout.content,
        pitch: px(card_h + 8.0).max(1),
        head_h: px(28.0),
        heads: layout.heads.iter().map(|h| h.0.top).collect(),
        cards,
    }
}

thread_local! {
    /// Ảnh dùng trong lúc đang lăn chuột (không kéo thẻ).
    static VIEW: std::cell::RefCell<Option<Sheet>> = const { std::cell::RefCell::new(None) };
}
const VIEW_TIMER: usize = 3;
thread_local! {
    /// Lần lăn chuột gần nhất. Đang lăn thì nhịp 1 giây không được dựng lại cả danh sách.
    static LAN_LUC: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
}

fn dang_lan() -> bool {
    LAN_LUC.get().is_some_and(|t| t.elapsed().as_millis() < 800)
}

/// Bỏ ảnh lăn, lần vẽ sau dựng lại như thường.
fn drop_view(hwnd: HWND) {
    if let Some(sheet) = VIEW.with(|v| v.borrow_mut().take()) {
        unsafe {
            let _ = wm::KillTimer(hwnd, VIEW_TIMER);
            let _ = gdi::DeleteObject(sheet.bmp);
        }
        repaint();
    }
}

/// Khung tài khoản ghép từ ảnh vẽ sẵn, lúc đang kéo hoặc đang lăn.
fn compose(hdc: gdi::HDC, rc: RECT, sheet: &Sheet, lift: Option<&Lift>) {
    let scroll = SCROLL.get();
    let (w, h) = sheet.card;
    let round = (ui::CARD * scale_of(panel())) as i32;
    unsafe {
        fill(hdc, &rc, theme::get(C::Sidebar));
        let from = gdi::CreateCompatibleDC(hdc);
        let old = gdi::SelectObject(from, sheet.bmp);
        let first = lift.map_or(0, |l| sheet.first(l.outside));
        let mut merge = None;
        for &(id, outside, y) in &sheet.cards {
            let mut at = y;
            if let Some(l) = lift.filter(|l| l.outside == outside) {
                if id == l.id {
                    continue;
                }
                if let Some(slot) = l.at.get(&id) {
                    at = first + (*slot * sheet.pitch as f32) as i32;
                }
            }
            let screen_y = at - scroll;
            if screen_y + h <= sheet.list_top || screen_y >= rc.bottom {
                continue;
            }
            let _ = gdi::BitBlt(
                hdc,
                sheet.pad,
                screen_y,
                w,
                h,
                from,
                sheet.pad,
                y,
                gdi::SRCCOPY,
            );
            if !outside && lift.is_some_and(|l| l.merge == Some(id)) {
                merge = Some(at - scroll);
            }
        }
        for &y in &sheet.heads {
            let screen_y = y - scroll;
            if screen_y + sheet.head_h <= sheet.list_top || screen_y >= rc.bottom {
                continue;
            }
            let _ = gdi::BitBlt(
                hdc,
                0,
                screen_y,
                sheet.size.0,
                sheet.head_h,
                from,
                0,
                y,
                gdi::SRCCOPY,
            );
        }
        if let Some(top) = merge {
            let region = gdi::CreateRoundRectRgn(
                sheet.pad,
                top,
                sheet.pad + w + 1,
                top + h + 1,
                round,
                round,
            );
            let brush = gdi::CreateSolidBrush(c_accent());
            let t = (3.0 * scale_of(panel())) as i32;
            let _ = gdi::FrameRgn(hdc, region, brush, t, t);
            let _ = gdi::DeleteObject(brush);
            let _ = gdi::DeleteObject(region);
        }
        // Phần đầu che các thẻ đang cuộn lên.
        let _ = gdi::BitBlt(
            hdc,
            0,
            0,
            sheet.size.0,
            sheet.list_top,
            from,
            0,
            0,
            gdi::SRCCOPY,
        );
        fill(hdc, &RECT { right: 1, ..rc }, c_border());
        gdi::SelectObject(from, old);
        let _ = gdi::DeleteDC(from);
    }
}

/// Thanh cuộn của danh sách, nằm trong lề phải.
fn scroll_bar(hwnd: HWND) -> Option<ui::Bar> {
    let (content, list_top) = METRICS.get();
    let s = scale_of(hwnd);
    let px = |v: f32| (v * s) as i32;
    let mut rc = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(hwnd, &mut rc);
    }
    let track = RECT {
        left: rc.right - px(10.0),
        top: list_top,
        right: rc.right - px(4.0),
        bottom: rc.bottom - px(4.0),
    };
    ui::Bar::new(track, content, rc.bottom - list_top, SCROLL.get(), s)
}

fn draw_bar(hwnd: HWND, hdc: gdi::HDC) {
    if let Some(bar) = scroll_bar(hwnd) {
        bar.draw(hdc);
    }
}

/// Lúc cuộn chỉ xê dịch ảnh vẽ sẵn.
fn ensure_view(hwnd: HWND) {
    if VIEW.with(|v| v.borrow().is_none()) {
        let sheet = snapshot(hwnd);
        VIEW.with(|v| *v.borrow_mut() = Some(sheet));
    }
}

fn drag_bar(hwnd: HWND, y: i32, grab: i32) {
    if let Some(bar) = scroll_bar(hwnd) {
        ensure_view(hwnd);
        let to = bar.pos(y, grab);
        if to != SCROLL.get() {
            SCROLL.set(to);
            repaint_cached();
            // Vẽ ngay: chuột di liên tục thì WM_PAINT bị xếp sau, kéo sẽ khựng.
            unsafe {
                let _ = gdi::UpdateWindow(hwnd);
            }
        }
    }
}

fn end_bar(hwnd: HWND) {
    if BAR.take().is_some() {
        unsafe {
            let _ = km::ReleaseCapture();
            wm::SetTimer(hwnd, VIEW_TIMER, 1500, None);
        }
    }
}

/// Thẻ đang được nhấc lên.
struct Lift {
    /// Lúc chạy khung hình gần nhất.
    last: std::time::Instant,
    sheet: Sheet,
    id: u64,
    /// Thẻ của ngăn "Mở bằng Roblox" (khi đó `id` là PID).
    outside: bool,
    /// Cỡ đã vẽ vào cửa sổ nổi; chưa đổi thì chỉ cần dời cửa sổ.
    drawn: f32,
    /// Ảnh chụp nguyên khối thẻ.
    image: gdi::HBITMAP,
    size: (i32, i32),
    /// Chỗ nắm, tính từ góc trên trái của thẻ.
    grab: POINT,
    /// Chỗ đang nhường cho thẻ cầm trên tay. None = ra ngoài danh sách, các thẻ dồn kín.
    gap: Option<usize>,
    /// Thẻ vừa tránh ra và lúc nó tránh: giữ yên thì gom nhóm với nó.
    pushed: Option<(u64, std::time::Instant)>,
    /// Cỡ đang vẽ của khối (1.0 = nguyên cỡ).
    zoom: f32,
    /// Cửa sổ nổi đang hiện khối thẻ.
    window: isize,
    /// Thẻ sẽ gom chung nhóm nếu thả lúc này.
    merge: Option<u64>,
    /// Vị trí đang hiện của các thẻ còn lại, tính theo số ô (để trượt mượt).
    at: std::collections::HashMap<u64, f32>,
}

thread_local! {
    static LIFT: std::cell::RefCell<Option<Lift>> = const { std::cell::RefCell::new(None) };
}

const LIFT_TIMER: usize = 2;

/// Đang giữ một thẻ: lúc này các ô Roblox không được giành chuột hay focus.
pub fn dragging() -> bool {
    PULL.get().is_some()
}

/// Ngăn đang kéo: ô của từng thẻ kèm ID (hoặc PID).
fn section(layout: &Layout, outside: bool) -> Vec<(RECT, u64)> {
    if outside {
        layout.outside.iter().map(|c| (c.0, c.1 as u64)).collect()
    } else {
        layout.cards.iter().map(|c| (c.0, c.1.id)).collect()
    }
}

/// Chụp nguyên thẻ rồi nhấc lên.
fn lift(hwnd: HWND, id: u64, outside: bool, down: POINT) {
    let layout = build(hwnd);
    let cards = section(&layout, outside);
    let Some(index) = cards.iter().position(|c| c.1 == id) else {
        return;
    };
    let card = cards[index].0;
    drop_view(hwnd);
    let sheet = snapshot(hwnd);
    let Some(source_y) = sheet
        .cards
        .iter()
        .find(|c| c.0 == id && c.1 == outside)
        .map(|c| c.2)
    else {
        unsafe {
            let _ = gdi::DeleteObject(sheet.bmp);
        }
        return;
    };
    let size = sheet.card;
    let at = sheet
        .ids(outside)
        .into_iter()
        .enumerate()
        .filter(|c| c.1 != id)
        .map(|(i, c)| (c, i as f32))
        .collect();
    let image = unsafe {
        let screen = gdi::GetDC(hwnd);
        let whole = gdi::CreateCompatibleDC(screen);
        let old_whole = gdi::SelectObject(whole, sheet.bmp);
        let part = gdi::CreateCompatibleDC(screen);
        let image = gdi::CreateCompatibleBitmap(screen, size.0, size.1);
        let old_part = gdi::SelectObject(part, image);
        let _ = gdi::BitBlt(
            part,
            0,
            0,
            size.0,
            size.1,
            whole,
            sheet.pad,
            source_y,
            gdi::SRCCOPY,
        );
        gdi::SelectObject(part, old_part);
        gdi::SelectObject(whole, old_whole);
        let _ = gdi::DeleteDC(part);
        let _ = gdi::DeleteDC(whole);
        gdi::ReleaseDC(hwnd, screen);
        image
    };
    let grab = POINT {
        x: down.x - card.left,
        y: down.y - card.top,
    };
    let Ok(window) = (unsafe {
        wm::CreateWindowExW(
            wm::WS_EX_LAYERED
                | wm::WS_EX_TRANSPARENT
                | wm::WS_EX_NOACTIVATE
                | wm::WS_EX_TOOLWINDOW
                | wm::WS_EX_TOPMOST,
            w!("STATIC"),
            PCWSTR::null(),
            wm::WS_POPUP,
            0,
            0,
            0,
            0,
            super::gpui_vo::vo(),
            None,
            None,
            None,
        )
    }) else {
        unsafe {
            let _ = gdi::DeleteObject(sheet.bmp);
            let _ = gdi::DeleteObject(image);
        }
        return;
    };
    let window = window.0 as isize;
    LIFT.with(|l| {
        *l.borrow_mut() = Some(Lift {
            last: std::time::Instant::now(),
            sheet,
            window,
            id,
            outside,
            drawn: 0.0,
            image,
            size,
            grab,
            gap: Some(index),
            pushed: None,
            zoom: 1.0,
            merge: None,
            at,
        })
    });
    unsafe {
        wm::SetTimer(hwnd, LIFT_TIMER, 15, None);
        // Roblox ăn CPU: ưu tiên luồng giao diện trong lúc kéo.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
}

/// Con trỏ đi tới đâu: qua mép một thẻ thì thẻ đó tránh ra, vào giữa thì gom nhóm.
fn lift_move(p: POINT) {
    LIFT.with(|l| {
        let mut l = l.borrow_mut();
        let Some(l) = l.as_mut() else { return };
        let ids = l.sheet.ids(l.outside);
        let count = ids.len();
        if count == 0 {
            return;
        }
        let pitch = l.sheet.pitch;
        let start = l.sheet.first(l.outside) - SCROLL.get();
        let center = p.y - l.grab.y + l.size.1 / 2;
        let in_column = (p.x - l.grab.x - l.sheet.pad).abs() <= l.size.0 / 2;
        let inside =
            in_column && center >= start - pitch / 2 && center < start + count as i32 * pitch;
        let gap = inside.then(|| (((center - start).max(0) / pitch) as usize).min(count - 1));
        if gap == l.gap {
            return;
        }
        let others: Vec<u64> = ids.into_iter().filter(|&i| i != l.id).collect();
        let moved_card = gap.and_then(|g| match l.gap {
            Some(old) if g > old => others.get(g - 1),
            _ => others.get(g),
        });
        // Ngăn "Mở bằng Roblox" chỉ đổi chỗ, không gom nhóm.
        l.pushed = moved_card
            .filter(|_| !l.outside)
            .map(|&id| (id, std::time::Instant::now()));
        l.merge = None;
        l.gap = gap;
    });
}

/// Mỗi nhịp: các thẻ còn lại trượt dần về chỗ mới. Trả về true nếu khung cần vẽ lại.
fn lift_step() -> bool {
    let mut changed = false;
    LIFT.with(|l| {
        let mut l = l.borrow_mut();
        let Some(l) = l.as_mut() else { return };
        // Trượt theo thời gian thật: máy có rớt nhịp thì thẻ vẫn tới chỗ đúng lúc.
        let now_at = std::time::Instant::now();
        let steps = now_at.duration_since(l.last).as_secs_f32() / 0.015;
        l.last = now_at;
        let slide = 1.0 - 0.55_f32.powf(steps);
        l.zoom += (0.93 - l.zoom) * slide;
        if (l.zoom - 0.93).abs() < 0.003 {
            l.zoom = 0.93;
        }
        let merge_before = l.merge;
        l.merge = l
            .pushed
            .filter(|p| p.1.elapsed().as_millis() >= 700)
            .map(|p| p.0);
        for (j, id) in l
            .sheet
            .ids(l.outside)
            .iter()
            .filter(|&&i| i != l.id)
            .enumerate()
        {
            let goal = match l.gap {
                Some(gap) if j >= gap => j + 1,
                _ => j,
            } as f32;
            let now = l.at.entry(*id).or_insert(goal);
            if *now != goal {
                changed = true;
                *now += (goal - *now) * slide;
                if (goal - *now).abs() < 0.01 {
                    *now = goal;
                }
            }
        }
        changed |= merge_before != l.merge;
    });
    changed
}

/// Một khung hình khi đang kéo. Gọi cả từ chuột lẫn bộ hẹn giờ: kéo nhanh thì tin chuột
/// đến liên tục, WM_TIMER và WM_PAINT (ưu tiên thấp) bị đẩy lùi nên các thẻ đứng khựng.
fn frame(hwnd: HWND) {
    let due = LIFT.with(|l| {
        l.borrow()
            .as_ref()
            .is_some_and(|l| l.last.elapsed().as_millis() >= 10)
    });
    if !due {
        show_ghost();
        return;
    }
    let mut p = POINT::default();
    unsafe {
        let _ = wm::GetCursorPos(&mut p);
        let _ = gdi::ScreenToClient(hwnd, &mut p);
    }
    crate::snow::hush();
    lift_move(p);
    let changed = lift_step();
    show_ghost();
    if changed {
        // Không dùng repaint(): nó bắt cả ô lọc và ô Job ID vẽ lại mỗi khung hình nên chúng nháy.
        repaint_cached();
        // Vẽ ngay, không đợi hàng đợi thông điệp rảnh.
        unsafe {
            let _ = gdi::UpdateWindow(hwnd);
        }
    }
}

/// Đặt thẻ xuống. `commit` = false khi bị hủy giữa chừng.
fn lift_end(hwnd: HWND, commit: bool) {
    let Some(l) = LIFT.with(|l| l.borrow_mut().take()) else {
        return;
    };
    unsafe {
        let _ = wm::KillTimer(hwnd, LIFT_TIMER);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_NORMAL);
        let _ = gdi::DeleteObject(l.image);
        let _ = gdi::DeleteObject(l.sheet.bmp);
        // Ẩn ngay lớp ảnh nổi trước khi hủy để DWM không giữ khung kéo cũ.
        let ghost = hwnd_of(l.window);
        let _ = wm::ShowWindow(ghost, wm::SW_HIDE);
        let _ = wm::DestroyWindow(ghost);
    }
    if commit && l.outside {
        let ids: Vec<u64> = section(&build(hwnd), true).iter().map(|c| c.1).collect();
        if let Some(&to) = l.gap.and_then(|g| ids.get(g)) {
            OUTSIDE_ORDER.with(|o| *o.borrow_mut() = moved(ids.clone(), l.id, to));
        }
    } else if commit {
        match l.merge {
            Some(to) => drop_card(l.id, to, true),
            None => {
                if let Some(to) = l.gap.and_then(|g| build(hwnd).cards.get(g).map(|c| c.1.id)) {
                    drop_card(l.id, to, false);
                }
            }
        }
    }
    repaint_now();
}

/// Menu chuột phải của một thẻ tài khoản.
fn card_menu(hwnd: HWND, id: u64, p: POINT) {
    use dropdown::Item;
    let Some(a) = LIST.with(|l| l.borrow().iter().find(|a| a.id == id).cloned()) else {
        return;
    };
    let open = open_accounts().contains(&a.name);
    let all = groups();
    let sub = group_items(&note_of(id).group, &all, 1000);
    let items = vec![
        Item::new(1, if open { "Đóng Roblox" } else { "Mở" }),
        Item::new(2, "Sửa"),
        Item {
            sub,
            ..Item::new(3, "Nhóm")
        },
        Item::new(4, "FPS và đồ họa"),
        Item {
            separated: true,
            ..Item::new(5, "Xóa")
        },
    ];
    let at = RECT {
        left: p.x,
        top: p.y,
        right: p.x,
        bottom: p.y,
    };
    match dropdown::show(hwnd, at, at, items).unwrap_or(0) {
        1 => run(if open {
            Action::CloseOne(id)
        } else {
            Action::Launch(id)
        }),
        2 => run(Action::Edit(id)),
        4 => run(Action::Fps(id)),
        5 => run(Action::Delete(id)),
        n if n >= 1000 => {
            let main = super::gpui_vo::vo();
            assign_group(main, &a, &all, n - 1000);
            repaint();
        }
        _ => {}
    }
}

/// Con trỏ theo bộ Windows đang dùng: bàn tay khi rê, con trỏ di chuyển khi đang kéo.
fn hand(closed: bool) {
    unsafe {
        let id = if closed {
            wm::IDC_SIZEALL
        } else {
            wm::IDC_HAND
        };
        if let Ok(c) = wm::LoadCursorW(None, id) {
            wm::SetCursor(c);
        }
    }
}

/// Đặt cửa sổ nổi chứa khối thẻ theo con trỏ, để nó nằm trên mọi thứ.
fn show_ghost() {
    LIFT.with(|l| {
        let mut l = l.borrow_mut();
        let Some(l) = l.as_mut() else { return };
        let window = hwnd_of(l.window);
        // Cỡ khối không đổi: chỉ dời cửa sổ theo chuột, không vẽ lại ảnh.
        if l.drawn == l.zoom {
            unsafe {
                let mut p = POINT::default();
                let _ = wm::GetCursorPos(&mut p);
                let _ = wm::SetWindowPos(
                    window,
                    HWND::default(),
                    p.x - (l.grab.x as f32 * l.zoom) as i32,
                    p.y - (l.grab.y as f32 * l.zoom) as i32,
                    0,
                    0,
                    wm::SWP_NOSIZE | wm::SWP_NOZORDER | wm::SWP_NOACTIVATE,
                );
            }
            return;
        }
        l.drawn = l.zoom;
        let (w, h) = l.size;
        let (dw, dh) = ((w as f32 * l.zoom) as i32, (h as f32 * l.zoom) as i32);
        let round = (ui::CARD * scale_of(panel())) as i32;
        unsafe {
            let mut p = POINT::default();
            let _ = wm::GetCursorPos(&mut p);
            let at = POINT {
                x: p.x - (l.grab.x as f32 * l.zoom) as i32,
                y: p.y - (l.grab.y as f32 * l.zoom) as i32,
            };
            let screen = gdi::GetDC(None);
            let from = gdi::CreateCompatibleDC(screen);
            let to = gdi::CreateCompatibleDC(screen);
            let small = gdi::CreateCompatibleBitmap(screen, dw, dh);
            let old_from = gdi::SelectObject(from, l.image);
            let old_to = gdi::SelectObject(to, small);
            gdi::SetStretchBltMode(to, gdi::HALFTONE);
            let _ = gdi::StretchBlt(to, 0, 0, dw, dh, from, 0, 0, w, h, gdi::SRCCOPY);
            let edge = gdi::CreateRoundRectRgn(0, 0, dw + 1, dh + 1, round, round);
            let brush = gdi::CreateSolidBrush(c_accent());
            let _ = gdi::FrameRgn(to, edge, brush, 2, 2);
            let _ = gdi::DeleteObject(brush);
            // Windows giữ luôn vùng này, không tự xóa.
            gdi::SetWindowRgn(window, edge, false);
            let blend = gdi::BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 245,
                AlphaFormat: 0,
            };
            let _ = wm::UpdateLayeredWindow(
                window,
                None,
                Some(&at),
                Some(&windows::Win32::Foundation::SIZE { cx: dw, cy: dh }),
                to,
                Some(&POINT::default()),
                windows::Win32::Foundation::COLORREF(0),
                Some(&blend),
                wm::ULW_ALPHA,
            );
            let _ = wm::ShowWindow(window, wm::SW_SHOWNOACTIVATE);
            gdi::SelectObject(from, old_from);
            gdi::SelectObject(to, old_to);
            let _ = gdi::DeleteObject(small);
            let _ = gdi::DeleteDC(from);
            let _ = gdi::DeleteDC(to);
            gdi::ReleaseDC(None, screen);
        }
    });
}

/// Menu chuột phải của cửa sổ mở bằng Roblox.
fn outside_menu(hwnd: HWND, pid: u32, p: POINT) {
    use dropdown::Item;
    let items = vec![Item::new(1, "Đóng Roblox"), Item::new(2, "FPS và đồ họa")];
    let at = RECT {
        left: p.x,
        top: p.y,
        right: p.x,
        bottom: p.y,
    };
    match dropdown::show(hwnd, at, at, items).unwrap_or(0) {
        1 => run(Action::Kill(pid)),
        2 => run(Action::Fps(lag::OUTSIDE)),
        _ => {}
    }
}

fn card_at(hwnd: HWND, p: POINT) -> Option<u64> {
    let layout = build(hwnd);
    if p.y < layout.list_top {
        return None;
    }
    layout
        .cards
        .iter()
        .find(|c| ui::inside(&c.0, p))
        .map(|c| c.1.id)
}

/// Thẻ nắm kéo được ở điểm này: (ID hoặc PID, thuộc ngăn "Mở bằng Roblox").
fn grab_at(hwnd: HWND, p: POINT) -> Option<(u64, bool)> {
    let layout = build(hwnd);
    if p.y < layout.list_top {
        return None;
    }
    [false, true].into_iter().find_map(|outside| {
        section(&layout, outside)
            .iter()
            .find(|c| ui::inside(&c.0, p))
            .map(|c| (c.1, outside))
    })
}

fn search_frame(s: f32, width: i32) -> RECT {
    let px = |v: f32| (v * s) as i32;
    let pad = px(labels::size("/sidebar/le"));
    let rows = labels::size("/sidebar/nut_cao") + labels::size("/sidebar/nut_hang_hai_cao") + 16.0;
    rect(
        pad,
        px(48.0) + px(68.0) + px(8.0) + px(JOB_ROWS) + px(rows),
        width - 2 * pad,
        px(32.0),
    )
}

/// Dòng trạng thái của một tài khoản và có nên tô đỏ không.
fn state_of(a: &accounts::Account, p: &Profile) -> (String, bool) {
    if p.expired {
        ("Hết phiên".into(), true)
    } else if p.blocked {
        ("Bị khóa hoặc cần xác minh".into(), true)
    } else if RUNNING.with(|r| r.borrow().contains(&a.name)) {
        match roblox_watch::game_of(a.id) {
            Some(game) => (format!("Đang chơi: {game}"), false),
            None => ("Đang mở".into(), false),
        }
    } else if was_launched(&a.name) {
        ("Đã thoát".into(), false)
    } else {
        ("Chưa mở".into(), false)
    }
}

pub fn set_game(place: String, name: String, icon: Option<PathBuf>) {
    GAME.with(|g| {
        let mut g = g.borrow_mut();
        if g.place == place {
            g.name = name;
            g.icon = icon;
        }
    });
    repaint();
}

fn current_place() -> String {
    ini_get("place_id")
        .filter(|v| v.parse::<u64>().is_ok())
        .unwrap_or_default()
}

/// Cập nhật nút "Đang mở" khi Roblox được mở hoặc đóng.
fn check_running() {
    if !OPEN.get() {
        return;
    }
    let now = open_accounts();
    RUNNING.with(|r| *r.borrow_mut() = now);
    let mut states = String::new();
    for a in LIST.with(|l| l.borrow().clone()) {
        if !RUNNING.with(|r| r.borrow().contains(&a.name)) {
            roblox_watch::forget(a.id);
        }
        let p = PROFILES.with(|p| p.borrow().get(&a.id).cloned().unwrap_or_default());
        states += &state_of(&a, &p).0;
        states.push('\n');
    }
    for pid in outside_pids() {
        let seen = roblox_watch::seen(pid).unwrap_or_default();
        states += &format!("{pid} {} {:?}\n", seen.name, seen.game);
    }
    if STATES.with(|s| *s.borrow() != states) {
        STATES.with(|s| *s.borrow_mut() = states);
        repaint();
    }
}

fn check_game() {
    if !OPEN.get() {
        return;
    }
    let place = current_place();
    if GAME.with(|g| g.borrow().place == place) {
        return;
    }
    GAME.with(|g| {
        *g.borrow_mut() = Game {
            place: place.clone(),
            name: "Đang tải…".into(),
            icon: None,
        }
    });
    if !place.is_empty() {
        accounts::game_info(place);
    }
    repaint();
}

fn rect(l: i32, t: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: l,
        top: t,
        right: l + w,
        bottom: t + h,
    }
}

/// Thêm nút vào hàng thao tác của thẻ. Các nút được xếp tuần tự theo chiều ngang,
/// thay vì neo riêng lẻ vào hai mép (cách cũ làm Join đè lên Sửa ở Sidebar 380 px).
fn card_button(
    buttons: &mut Vec<(RECT, Action, &'static str)>,
    x: &mut i32,
    y: i32,
    width: f32,
    height: i32,
    scale: f32,
    action: Action,
    label: &'static str,
) {
    let w = (width * scale).round() as i32;
    buttons.push((rect(*x, y, w, height), action, label));
    *x += w + (4.0 * scale).round() as i32;
}

/// Toàn bộ vị trí nút, dùng chung cho vẽ và bấm.
struct Layout {
    s: f32,
    game: RECT,
    list_top: i32,
    buttons: Vec<(RECT, Action, &'static str)>,
    cards: Vec<(RECT, accounts::Account, Profile)>,
    heads: Vec<(RECT, String)>,
    outside: Vec<(RECT, u32)>,
    content: i32,
}

fn build(hwnd: HWND) -> Layout {
    let s = scale_of(hwnd);
    let px = |v: f32| (v * s) as i32;
    let mut rc = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(hwnd, &mut rc);
    }
    let pad = px(labels::size("/sidebar/le"));
    let inner = rc.right - 2 * pad;
    let mut buttons = vec![(
        rect(rc.right - pad - px(28.0), px(10.0), px(28.0), px(28.0)),
        Action::Close,
        "✕",
    )];
    let game = rect(pad, px(48.0), inner, px(68.0));
    buttons.push((game_icon(game, s), Action::PickGame, ""));
    let y = game.bottom + px(8.0) + px(JOB_ROWS);
    let half = (inner - px(8.0)) / 2;
    let main_h = labels::size("/sidebar/nut_cao");
    let (row_y, row_h) = (
        y + px(main_h + 8.0),
        px(labels::size("/sidebar/nut_hang_hai_cao")),
    );
    let card_h = labels::size("/the/cao");
    let button_h = labels::size("/the/nut_cao");
    // Hàng nút trong thẻ luôn cách đáy thẻ 4.
    let button_y = card_h - button_h - 4.0;
    buttons.push((
        rect(pad, y, half, px(main_h)),
        Action::Add,
        labels::t("/sidebar/them"),
    ));
    buttons.push((
        rect(pad + half + px(8.0), y, half, px(main_h)),
        Action::OpenRoblox,
        labels::t("/sidebar/mo_roblox"),
    ));
    // Hàng hai: ba nút hay dùng và "⋯" cho phần còn lại.
    let all = GROUP.with(|g| g.borrow().is_empty());
    let more = px(34.0);
    let third = (inner - more - px(24.0)) / 3;
    let searching = SEARCH.with(|s| !s.borrow().trim().is_empty());
    let (open_label, close_label) = match (searching, all) {
        (true, _) => (labels::t("/sidebar/mo_loc"), labels::t("/sidebar/dong_loc")),
        (false, true) => (
            labels::t("/sidebar/mo_tat_ca"),
            labels::t("/sidebar/dong_tat_ca"),
        ),
        (false, false) => (
            labels::t("/sidebar/mo_nhom"),
            labels::t("/sidebar/dong_nhom"),
        ),
    };
    let row = [
        (Action::OpenAll, open_label),
        (Action::CloseAll, close_label),
        (Action::PickGroup, labels::t("/sidebar/nhom")),
    ];
    for (i, (action, label)) in row.into_iter().enumerate() {
        let x = pad + i as i32 * (third + px(8.0));
        buttons.push((rect(x, row_y, third, row_h), action, label));
    }
    buttons.push((
        rect(rc.right - pad - more, row_y, more, row_h),
        Action::More,
        "⋯",
    ));
    let list_top = search_frame(s, rc.right).bottom + px(8.0);
    let mut cards = Vec::new();
    let (fold_hub, fold_out) = FOLD.get();
    let mut heads = Vec::new();
    let mut at = list_top - SCROLL.get();
    let mut head = |at: &mut i32,
                    fold: bool,
                    title: &str,
                    count: usize,
                    action: Action,
                    buttons: &mut Vec<(RECT, Action, &'static str)>| {
        let r = rect(pad, *at, inner, px(28.0));
        if *at >= list_top {
            buttons.push((r, action, ""));
        }
        let arrow = if fold { "▸" } else { "▾" };
        heads.push((r, format!("{arrow}  {title} ({count})")));
        *at += px(34.0);
    };
    let mut list = visible();
    head(
        &mut at,
        fold_hub,
        labels::t("/sidebar/ngan_hub"),
        list.len(),
        Action::FoldHub,
        &mut buttons,
    );
    if fold_hub {
        list.clear();
    }
    let first = at;
    for a in list {
        let mut top = at;
        at += px(card_h + 8.0);
        LIFT.with(|l| {
            if let Some(l) = l.borrow().as_ref() {
                if a.id == l.id {
                    top = -100_000;
                } else if let Some(slot) = l.at.get(&a.id) {
                    top = first + (*slot * px(card_h + 8.0) as f32) as i32;
                }
            }
        });
        let card = rect(pad, top, inner, px(card_h));
        let profile = PROFILES.with(|p| p.borrow().get(&a.id).cloned().unwrap_or_default());
        // Thẻ cuộn khuất dưới các nút phía trên thì không bấm được.
        if top + px(20.0) >= list_top {
            let by = top + px(button_y);
            let mut bx = card.left + px(68.0);
            let pending = lag::pending(&a.name) || super::account_pending(&a.name);
            if pending {
                card_button(
                    &mut buttons,
                    &mut bx,
                    by,
                    72.0,
                    px(button_h),
                    s,
                    Action::Disabled,
                    labels::t("/sidebar/dang_mo"),
                );
                if has_hub_window(&a.name) {
                    card_button(
                        &mut buttons,
                        &mut bx,
                        by,
                        42.0,
                        px(button_h),
                        s,
                        Action::CloseOne(a.id),
                        labels::t("/sidebar/dong"),
                    );
                }
            } else if profile.expired {
                card_button(
                    &mut buttons,
                    &mut bx,
                    by,
                    44.0,
                    px(button_h),
                    s,
                    Action::Disabled,
                    labels::t("/sidebar/mo"),
                );
                card_button(
                    &mut buttons,
                    &mut bx,
                    by,
                    80.0,
                    px(button_h),
                    s,
                    Action::Login,
                    labels::t("/sidebar/dang_nhap_lai"),
                );
            } else if RUNNING.with(|r| r.borrow().contains(&a.name)) {
                let (action, label) = if server_of(a.id).is_some() {
                    (Action::CopyJob(a.id), labels::t("/sidebar/lay_job"))
                } else {
                    (Action::Disabled, labels::t("/sidebar/dang_mo"))
                };
                card_button(
                    &mut buttons,
                    &mut bx,
                    by,
                    72.0,
                    px(button_h),
                    s,
                    action,
                    label,
                );
                // Chỉ cửa sổ do hub mở; cửa sổ mở bằng Roblox có nút Đóng ở ngăn dưới.
                if has_hub_window(&a.name) {
                    card_button(
                        &mut buttons,
                        &mut bx,
                        by,
                        42.0,
                        px(button_h),
                        s,
                        Action::CloseOne(a.id),
                        labels::t("/sidebar/dong"),
                    );
                }
                if !profile.blocked && can_join(a.id) {
                    card_button(
                        &mut buttons,
                        &mut bx,
                        by,
                        42.0,
                        px(button_h),
                        s,
                        Action::Join(a.id),
                        labels::t("/sidebar/join"),
                    );
                }
            } else {
                card_button(
                    &mut buttons,
                    &mut bx,
                    by,
                    44.0,
                    px(button_h),
                    s,
                    Action::Launch(a.id),
                    labels::t("/sidebar/mo"),
                );
                if !profile.blocked && join_target().is_some() {
                    card_button(
                        &mut buttons,
                        &mut bx,
                        by,
                        44.0,
                        px(button_h),
                        s,
                        Action::Join(a.id),
                        labels::t("/sidebar/join"),
                    );
                }
            }
            card_button(
                &mut buttons,
                &mut bx,
                by,
                40.0,
                px(button_h),
                s,
                Action::Edit(a.id),
                labels::t("/sidebar/sua"),
            );
            card_button(
                &mut buttons,
                &mut bx,
                by,
                40.0,
                px(button_h),
                s,
                Action::Delete(a.id),
                labels::t("/sidebar/xoa"),
            );
            buttons.push((fps_frame(card, s), Action::Fps(a.id), ""));
        }
        cards.push((card, a, profile));
    }
    let mut pids = outside_pids();
    let order = OUTSIDE_ORDER.with(|o| o.borrow().clone());
    pids.sort_by_key(|&p| {
        (
            order
                .iter()
                .position(|&x| x == p as u64)
                .unwrap_or(usize::MAX),
            p,
        )
    });
    head(
        &mut at,
        fold_out,
        labels::t("/sidebar/ngan_ngoai"),
        pids.len(),
        Action::FoldOutside,
        &mut buttons,
    );
    if fold_out {
        pids.clear();
    }
    let mut outside = Vec::new();
    let first_out = at;
    for pid in pids {
        let mut top = at;
        LIFT.with(|l| {
            if let Some(l) = l.borrow().as_ref().filter(|l| l.outside) {
                if pid as u64 == l.id {
                    top = -100_000;
                } else if let Some(slot) = l.at.get(&(pid as u64)) {
                    top = first_out + (*slot * px(card_h + 8.0) as f32) as i32;
                }
            }
        });
        let card = rect(pad, top, inner, px(card_h));
        if top + px(20.0) >= list_top {
            buttons.push((fps_frame(card, s), Action::Fps(lag::OUTSIDE), ""));
            // Cùng vị trí và cỡ nút với thẻ tài khoản trong hub.
            let (x, by) = (card.left + px(68.0), top + px(button_y));
            if let Some(seen) = roblox_watch::seen(pid).filter(|v| server_of(v.uid).is_some()) {
                buttons.push((
                    rect(x, by, px(84.0), px(button_h)),
                    Action::CopyJob(seen.uid),
                    labels::t("/sidebar/lay_job"),
                ));
            }
            buttons.push((
                rect(x + px(92.0), by, px(56.0), px(button_h)),
                Action::Kill(pid),
                labels::t("/sidebar/dong"),
            ));
            let known = roblox_watch::uid_of_window(pid)
                .filter(|&u| LIST.with(|l| l.borrow().iter().any(|a| a.id == u)));
            if let Some(uid) = known.filter(|&u| can_join(u)) {
                buttons.push((
                    rect(x + px(154.0), by, px(52.0), px(button_h)),
                    Action::Join(uid),
                    labels::t("/sidebar/join"),
                ));
            }
        }
        outside.push((card, pid));
        at += px(card_h + 8.0);
    }
    METRICS.set((at + SCROLL.get() - list_top, list_top));
    Layout {
        heads,
        outside,
        content: at + SCROLL.get() - list_top,
        s,
        game,
        list_top,
        buttons,
        cards,
    }
}

fn game_icon(card: RECT, s: f32) -> RECT {
    let px = |v: f32| (v * s) as i32;
    rect(
        card.left + px(10.0),
        card.top + px(10.0),
        px(48.0),
        px(48.0),
    )
}

fn draw_image(hdc: gdi::HDC, path: Option<&Path>, r: RECT, round: bool) {
    round_box(
        hdc,
        &r,
        if round {
            r.right - r.left
        } else {
            ui::BUTTON as i32
        },
        c_btn_down(),
        c_btn_down(),
    );
    let Some(path) = path else {
        return;
    };
    let Some(bitmap) = cached_bitmap(path) else {
        return;
    };
    unsafe {
        let mut info = gdi::BITMAP::default();
        gdi::GetObjectW(
            bitmap,
            std::mem::size_of::<gdi::BITMAP>() as i32,
            Some(&mut info as *mut _ as *mut c_void),
        );
        let saved = gdi::SaveDC(hdc);
        if round {
            let region = gdi::CreateEllipticRgn(r.left, r.top, r.right, r.bottom);
            gdi::SelectClipRgn(hdc, region);
            let _ = gdi::DeleteObject(region);
        }
        let source = gdi::CreateCompatibleDC(hdc);
        let old = gdi::SelectObject(source, bitmap);
        gdi::SetStretchBltMode(hdc, gdi::HALFTONE);
        let _ = gdi::StretchBlt(
            hdc,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            source,
            0,
            0,
            info.bmWidth,
            info.bmHeight,
            gdi::SRCCOPY,
        );
        gdi::SelectObject(source, old);
        let _ = gdi::DeleteDC(source);
        let _ = gdi::RestoreDC(hdc, saved);
    }
}

/// Ảnh đã giải mã, để mỗi lần rê chuột không phải đọc lại file. File đổi thì đọc lại.
/// Chuyển sang HBITMAP rồi bỏ ảnh GDI+ ngay, nên file không bị giữ khóa.
fn cached_bitmap(path: &Path) -> Option<gdi::HBITMAP> {
    type Key = (PathBuf, Option<std::time::SystemTime>, u32);
    thread_local! {
        static IMAGES: RefCell<HashMap<Key, gdi::HBITMAP>> = RefCell::new(HashMap::new());
    }
    // Vùng trong suốt của ảnh lấy màu nền ô ảnh. COLORREF là BGR, GDI+ cần ARGB.
    let c = c_btn_down().0;
    let background = 0xFF00_0000 | (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF);
    let modified = path.metadata().and_then(|m| m.modified()).ok();
    let key = (path.to_path_buf(), modified, background);
    if let Some(found) = IMAGES.with(|i| i.borrow().get(&key).copied()) {
        return Some(found);
    }
    let file = wide_z(&path.to_string_lossy());
    let mut bitmap = gdi::HBITMAP::default();
    unsafe {
        let mut image: *mut gp::GpBitmap = std::ptr::null_mut();
        if gp::GdipCreateBitmapFromFile(PCWSTR(file.as_ptr()), &mut image).0 != 0 || image.is_null()
        {
            return None;
        }
        let status = gp::GdipCreateHBITMAPFromBitmap(image, &mut bitmap, background).0;
        gp::GdipDisposeImage(image.cast());
        if status != 0 {
            return None;
        }
    }
    IMAGES.with(|i| {
        let mut i = i.borrow_mut();
        if i.len() >= 64 {
            for (_, old) in i.drain() {
                unsafe {
                    let _ = gdi::DeleteObject(old);
                }
            }
        }
        i.insert(key, bitmap);
    });
    Some(bitmap)
}

fn draw(hdc: gdi::HDC, hwnd: HWND, rc: RECT) {
    let layout = build(hwnd);
    let s = layout.s;
    let px = |v: f32| (v * s) as i32;
    let left = DT_LEFT | DT_VCENTER | DT_SINGLELINE | gdi::DT_END_ELLIPSIS;
    let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    unsafe {
        fill(hdc, &rc, theme::get(C::Sidebar));
    }

    for (card, account, profile) in &layout.cards {
        round_box(
            hdc,
            card,
            px(ui::CARD),
            theme::get(C::TheTaiKhoan),
            theme::get(C::TheTaiKhoan),
        );
        let avatar = rect(
            card.left + px(10.0),
            card.top + px(12.0),
            px(48.0),
            px(48.0),
        );
        let picture = profile.avatar.as_deref().filter(|_| !single::anon());
        draw_image(hdc, picture, avatar, true);
        crate::decor::avatar_gift(hdc, avatar, *card);
        let name = rect(
            card.left + px(68.0),
            card.top + px(8.0),
            card.right - card.left - px(214.0),
            px(22.0),
        );
        draw_text_at(
            hdc,
            &single::mask(&account.name),
            name,
            c_text(),
            true,
            left,
        );
        if let Some(usage) = usage_of(&account.name) {
            draw_usage(hdc, &usage, *card, name, s);
        }
        let line = |y: f32| {
            rect(
                card.left + px(68.0),
                card.top + px(y),
                card.right - card.left - px(180.0),
                px(18.0),
            )
        };
        let (mut state, bad) = state_of(account, profile);
        if let Some(slot) = slot_of(account) {
            state = format!("Slot {:02} · {state}", slot + 1);
        }
        // Thời gian đứng trước tên game để tên dài không che mất.
        if !bad
            && RUNNING.with(|r| r.borrow().contains(&account.name))
            && let Some(time) = roblox_watch::time_in_game(account.id)
        {
            // Đã có thời gian thì bỏ chữ "Đang chơi", chừa chỗ cho Sea và tên game.
            let game =
                roblox_watch::game_of(account.id).unwrap_or_else(|| state_of(account, profile).0);
            state = match slot_of(account) {
                Some(slot) => format!("Slot {:02} · {time} · {game}", slot + 1),
                None => format!("{time} · {game}"),
            };
        }
        let color = if bad { c_red() } else { c_muted() };
        draw_text_at(hdc, &state, line(28.0), color, false, left);
        let n = note_of(account.id);
        let own = match n.place.split_once(':') {
            Some((id, _)) => format!("Server riêng {id}  "),
            None if n.place.is_empty() => String::new(),
            None => format!("Game {}  ", n.place),
        };
        let text = match (n.group.is_empty(), n.note.is_empty()) {
            (true, _) => n.note,
            (false, true) => format!("[{}]", n.group),
            (false, false) => format!("[{}] {}", n.group, n.note),
        };
        let text = own + &text;
        draw_text_at(hdc, &text, line(45.0), c_text(), false, left);
    }

    for &(card, pid) in &layout.outside {
        round_box(
            hdc,
            &card,
            px(ui::CARD),
            theme::get(C::TheTaiKhoan),
            theme::get(C::TheTaiKhoan),
        );
        let seen = roblox_watch::seen(pid).unwrap_or_default();
        let avatar = rect(
            card.left + px(10.0),
            card.top + px(12.0),
            px(48.0),
            px(48.0),
        );
        let picture = roblox_watch::avatar_of_window(pid);
        draw_image(
            hdc,
            picture.as_deref().filter(|_| !single::anon()),
            avatar,
            true,
        );
        crate::decor::avatar_gift(hdc, avatar, card);
        let line = |y: f32| {
            rect(
                card.left + px(68.0),
                card.top + px(y),
                card.right - card.left - px(180.0),
                px(18.0),
            )
        };
        let name = roblox_watch::name_of_window(pid)
            .map_or_else(|| format!("Roblox • PID {pid}"), |n| single::mask(&n));
        // Tên chừa chỗ bên phải cho RAM và CPU, giống thẻ tài khoản trong hub.
        let top = RECT {
            right: card.right - px(166.0),
            ..line(8.0)
        };
        let top = RECT {
            bottom: top.top + px(22.0),
            ..top
        };
        draw_text_at(hdc, &name, top, c_text(), true, left);
        if let Some(usage) = perf::usage(pid) {
            draw_usage(hdc, &usage, card, top, s);
        }
        let game = match seen.game {
            Some(game) => match roblox_watch::time_in_game(seen.uid) {
                Some(time) => format!("{time} · {game}"),
                None => format!("Đang chơi: {game}"),
            },
            None => "Chưa vào game".into(),
        };
        let slot = with_state_ref(|st| {
            st.embedded
                .iter()
                .find(|e| {
                    let mut p = 0;
                    unsafe { wm::GetWindowThreadProcessId(hwnd_of(e.hwnd), Some(&mut p)) };
                    p == pid
                })
                .map(|e| e.slot)
        })
        .flatten();
        // Số ô đứng chung dòng với game, chừa hàng dưới cho nút.
        let info = slot.map_or_else(|| game.clone(), |s| format!("Slot {:02} · {game}", s + 1));
        draw_text_at(hdc, &info, line(28.0), c_muted(), false, left);
    }
    for (r, text) in &layout.heads {
        draw_text_at(hdc, text, *r, c_text(), true, left);
    }

    // Phần đầu vẽ sau để che thẻ đang cuộn lên.
    unsafe {
        fill(
            hdc,
            &RECT {
                bottom: layout.list_top,
                ..rc
            },
            theme::get(C::Sidebar),
        );
        fill(hdc, &RECT { right: 1, ..rc }, c_border());
    }
    let pad = px(labels::size("/sidebar/le"));
    let group = GROUP.with(|g| g.borrow().clone());
    let heading = if group.is_empty() {
        "Tài khoản".to_string()
    } else {
        format!("Nhóm: {group}")
    };
    if group.is_empty() {
        crate::decor::paint(hwnd, hdc, crate::decor::Spot::Sidebar);
    }
    draw_text_at(
        hdc,
        &heading,
        rect(pad, px(10.0), px(200.0), px(28.0)),
        c_text(),
        true,
        left,
    );

    let g = layout.game;
    round_box(
        hdc,
        &g,
        px(ui::CARD),
        theme::get(C::TheTaiKhoan),
        theme::get(C::TheTaiKhoan),
    );
    let game = GAME.with(|x| x.borrow().clone());
    let icon = game_icon(g, s);
    draw_image(hdc, game.icon.as_deref(), icon, false);
    crate::decor::game_hat(hdc, icon);
    let text_w = g.right - g.left - px(78.0);
    let (title, sub) = if game.place.is_empty() {
        (
            "Chưa chọn game".to_string(),
            "Nhập ID ở thanh trên".to_string(),
        )
    } else {
        (
            game.name.clone(),
            format!("ID {} · bấm ảnh để đổi", game.place),
        )
    };
    draw_text_at(
        hdc,
        &title,
        rect(g.left + px(68.0), g.top + px(10.0), text_w, px(26.0)),
        c_text(),
        true,
        left,
    );
    draw_text_at(
        hdc,
        &sub,
        rect(g.left + px(68.0), g.top + px(36.0), text_w, px(22.0)),
        c_muted(),
        false,
        left,
    );

    let frame = search_frame(s, rc.right);
    round_box(hdc, &frame, px(ui::BUTTON), c_btn(), c_soft());
    let job = job_frame(s, rc.right);
    round_box(hdc, &job, px(ui::BUTTON), c_btn(), c_soft());
    let (line, bad) = job_line();
    let at = rect(
        job.left,
        job.bottom + px(2.0),
        job.right - job.left,
        px(18.0),
    );
    draw_text_at(
        hdc,
        &line,
        at,
        if bad { c_red() } else { c_muted() },
        false,
        left,
    );

    for (r, action, label) in &layout.buttons {
        // Ảnh game và đầu ngăn đã vẽ sẵn, không tô nền nút đè lên.
        if matches!(
            action,
            Action::FoldHub | Action::FoldOutside | Action::PickGame
        ) {
            continue;
        }
        let (bg, fg) = match action {
            Action::Add => (
                theme::get(C::NutThemTaiKhoan),
                theme::get(C::ChuNutThemTaiKhoan),
            ),
            Action::Launch(_) | Action::Join(_) => (theme::get(C::NutMo), theme::get(C::ChuNutMo)),
            Action::Login => (theme::get(C::NutPhu), theme::get(C::ChuNutDangNhapLai)),
            Action::Disabled => (
                mix(theme::get(C::NutPhu), theme::get(C::TheTaiKhoan), 45),
                c_muted(),
            ),
            _ => (theme::get(C::NutPhu), theme::get(C::ChuNutPhu)),
        };
        let bg = match action {
            Action::Disabled => bg,
            _ => ui::state(hwnd, r, bg),
        };
        round_box(hdc, r, px(ui::BUTTON), bg, bg);
        match action {
            Action::Fps(id) => {
                draw_text_at(hdc, &fps_label(lag::profile(*id)), *r, fg, false, center)
            }
            _ => draw_text_at(hdc, label, *r, fg, false, center),
        }
    }
}

/// Icon RAM kèm "x GB · y%" ở góc trên bên phải thẻ, ngang hàng với tên.
fn draw_usage(hdc: gdi::HDC, usage: &str, card: RECT, name: RECT, s: f32) {
    let px = |v: f32| (v * s) as i32;
    let at = RECT {
        left: card.right - px(140.0),
        right: card.right - px(8.0),
        ..name
    };
    perf::ram_icon(hdc, at.left - px(20.0), (at.top + at.bottom) / 2, s);
    draw_text_at(
        hdc,
        usage,
        at,
        c_muted(),
        false,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
}

fn draw_text_at(
    hdc: gdi::HDC,
    text: &str,
    r: RECT,
    color: windows::Win32::Foundation::COLORREF,
    bold: bool,
    format: gdi::DRAW_TEXT_FORMAT,
) {
    unsafe { draw_text(hdc, text, &r, color, bold, format) }
}

fn hit(hwnd: HWND, lp: LPARAM) -> Option<Action> {
    let x = (lp.0 & 0xFFFF) as i16 as i32;
    let y = (lp.0 >> 16 & 0xFFFF) as i16 as i32;
    build(hwnd)
        .buttons
        .iter()
        .filter(|(_, a, _)| !matches!(a, Action::Disabled))
        .find(|(r, _, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
        .map(|(_, a, _)| *a)
}

fn status(text: String) {
    log_event(&text);
    set_status(text);
}

/// Ô đang hiện cửa sổ của tài khoản này (mở từ hub hoặc bằng Roblox).
fn slot_of(account: &accounts::Account) -> Option<usize> {
    with_state_ref(|st| {
        st.embedded.iter().find_map(|e| {
            let mut pid = 0;
            unsafe { wm::GetWindowThreadProcessId(hwnd_of(e.hwnd), Some(&mut pid)) };
            let ours = match ACCOUNT_PIDS.with(|m| m.borrow().get(&pid).cloned()) {
                Some(name) => name == account.name,
                None => roblox_watch::uid_of_window(pid) == Some(account.id),
            };
            ours.then_some(e.slot)
        })
    })
    .flatten()
}

fn usage_of(name: &str) -> Option<String> {
    ACCOUNT_PIDS.with(|m| {
        m.borrow()
            .iter()
            .filter(|(_, n)| n.as_str() == name)
            .find_map(|(pid, _)| perf::usage(*pid))
    })
}

/// Xổ danh sách ngay dưới nút của hành động `of` trong sidebar.
fn drop_from(of: fn(&Action) -> bool, items: Vec<dropdown::Item>) -> Option<usize> {
    let view = panel();
    let button = build(view).buttons.iter().find(|b| of(&b.1)).map(|b| b.0)?;
    dropdown::show(view, button, button, items)
}

/// Danh sách "⋯": các việc ít dùng.
fn more_menu(main: HWND) {
    use dropdown::Item;
    let sets: Vec<_> = workspace::load().into_iter().take(100).collect();
    // Bộ làm việc: 100.. = mở, 200.. = xóa.
    let playing = sources();
    let mut joins: Vec<Item> = playing
        .iter()
        .enumerate()
        .map(|(i, s)| {
            Item::new(
                300 + i,
                format!("Theo {} · {}", single::mask(&s.1), s.2.game),
            )
        })
        .collect();
    if joins.is_empty() {
        joins.push(Item::new(299, labels::t("/menu/chua_ai")));
    }
    let mut hours: Vec<Item> = [1, 2, 4]
        .iter()
        .map(|&h| {
            Item::new(
                400 + h,
                labels::t("/menu/sau_gio").replace("{}", &h.to_string()),
            )
        })
        .collect();
    if extra::timer_on() {
        hours.push(Item {
            separated: true,
            ..Item::new(400, labels::t("/menu/tat_hen"))
        });
    }
    let history = games::visits();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut recent: Vec<Item> = history
        .iter()
        .enumerate()
        .map(|(i, v)| {
            // 4 ký tự đầu Job ID để phân biệt các server của cùng một game.
            let short: String = v.job.chars().take(4).collect();
            // Tối đa hai tên, còn lại đếm số, để menu không quá rộng.
            let mut who = v
                .users
                .iter()
                .take(2)
                .map(|u| single::mask(u))
                .collect::<Vec<_>>()
                .join(", ");
            if v.users.len() > 2 {
                who += &format!(" +{}", v.users.len() - 2);
            }
            if !who.is_empty() {
                who += " · ";
            }
            let game = games::with_sea(&v.game, &v.place);
            Item::new(
                500 + i,
                format!("{who}{game} #{short} · {}", ago(now.saturating_sub(v.seen))),
            )
        })
        .collect();
    if recent.is_empty() {
        recent.push(Item::new(599, labels::t("/menu/chua_co_server")));
    }
    // Chung cho mọi acc: 600.. = mức FPS, 610.. = mức đồ họa, 620.. = renderer.
    let common = lag::common();
    let mut speed: Vec<Item> = lag::FPS_CHOICES
        .iter()
        .enumerate()
        .map(|(i, &fps)| Item {
            checked: fps == common.fps,
            ..Item::new(600 + i, fps_name(fps))
        })
        .collect();
    speed.extend(preset_items(610, common.preset));
    speed.push(Item {
        separated: true,
        checked: lag::textures_removed(),
        ..Item::new(630, labels::t("/menu/xoa_van"))
    });
    let current = lag::renderer();
    let mut renderers: Vec<Item> = lag::Renderer::ALL
        .into_iter()
        .zip(["/menu/ve_tu_dong", "/menu/ve_d3d11", "/menu/ve_vulkan"])
        .enumerate()
        .map(|(i, (r, label))| Item {
            checked: r == current,
            ..Item::new(620 + i, labels::t(label))
        })
        .collect();
    // Thứ tự, tên và vạch ngăn lấy từ ui.json; mã số và menu con gắn theo "ma".
    let mut items: Vec<Item> = labels::list("/menu_them")
        .iter()
        .filter_map(|entry| {
            let (id, sub) = match labels::field(entry, "ma") {
                "cookie" => (1, Vec::new()),
                "cai_dat" => (2, Vec::new()),
                "fps" => (12, std::mem::take(&mut speed)),
                "ve" => (13, std::mem::take(&mut renderers)),
                "cung_server" => (5, std::mem::take(&mut joins)),
                "tim_server" => (9, Vec::new()),
                "lich_su" => (10, std::mem::take(&mut recent)),
                "gian_cach" => (11, Vec::new()),
                "chup" => (6, Vec::new()),
                "hen_gio" => (7, std::mem::take(&mut hours)),
                "thoi_gian" => (8, Vec::new()),
                "luu_bo" => (3, Vec::new()),
                _ => return None,
            };
            let separated = entry["vach"].as_bool().unwrap_or(false);
            let checked = id == 11 && lag::stagger();
            Some(Item {
                separated,
                sub,
                checked,
                ..Item::new(id, labels::field(entry, "ten"))
            })
        })
        .collect();
    for (i, set) in sets.iter().enumerate() {
        items.push(Item::new(
            100 + i,
            labels::t("/menu/mo_bo").replace("{}", &set.name),
        ));
    }
    if !sets.is_empty() {
        let remove = sets.iter().enumerate().map(|(i, s)| {
            Item::new(
                200 + i,
                format!("{}: {}", labels::t("/sidebar/xoa"), s.name),
            )
        });
        items.push(Item {
            sub: remove.collect(),
            ..Item::new(4, labels::t("/menu/xoa_bo"))
        });
    }
    let picked = drop_from(|a| matches!(a, Action::More), items);
    match picked {
        Some(1) => match accounts::add_from_clipboard(main) {
            Ok(()) => status("Đang kiểm tra cookie vừa dán…".into()),
            Err(e) => status(e),
        },
        Some(2) => settings::open(main),
        Some(n @ 600..=612) => {
            if n >= 610 {
                let preset = lag::Preset::ALL[n - 610];
                lag::set_all(|p| lag::Profile { preset, ..p });
            } else if let Some(&fps) = lag::FPS_CHOICES.get(n - 600) {
                lag::set_all(|p| lag::Profile { fps, ..p });
            }
            status("Đã lưu cho mọi acc. Cửa sổ đang chạy cần đóng rồi mở lại".into());
            repaint();
        }
        Some(630) => {
            let on = !lag::textures_removed();
            status(match lag::set_textures_removed(on) {
                Ok(()) if on => "Đã xóa vân bề mặt. Cửa sổ đang chạy cần đóng rồi mở lại".into(),
                Ok(()) => "Đã trả lại vân bề mặt. Cửa sổ đang chạy cần đóng rồi mở lại".into(),
                Err(e) => e.into(),
            });
        }
        Some(n @ 620..=622) => {
            lag::set_renderer(lag::Renderer::ALL[n - 620]);
            status("Đã lưu renderer. Cửa sổ đang chạy cần đóng rồi mở lại".into());
        }
        Some(3) => workspace::save_current(main),
        Some(6) => shot::take_all(),
        Some(n @ 300..400) => {
            if let Some(source) = playing.get(n - 300) {
                join_same_server(source);
            }
        }
        Some(n @ 400..500) => extra::set_timer(n as u64 - 400),
        Some(8) => extra::show_stats(main),
        Some(9) => join_roomy_server(),
        Some(11) => ini_set("gian_cach", if lag::stagger() { "0" } else { "1" }),
        Some(n @ 500..600) => {
            if let Some(v) = history.get(n - 500) {
                fill_job(&v.place, &v.job);
                status("Đã điền server vừa chơi. Còn mở thì bấm Join ở thẻ tài khoản".into());
            }
        }
        Some(n @ 100..200) => {
            if let Some(set) = sets.get(n - 100) {
                workspace::open(&set.name);
            }
        }
        Some(n @ 200..300) => {
            if let Some(set) = sets.get(n - 200) {
                workspace::remove(main, &set.name);
            }
        }
        _ => {}
    }
}

fn ago(secs: u64) -> String {
    if secs < 60 {
        "vừa xong".into()
    } else {
        format!("{} trước", roblox_watch::duration_text(secs))
    }
}

/// Điền ID game và ô Job ID; hub tự kiểm tra server còn mở không.
fn fill_job(place: &str, job: &str) {
    // Điền ID game trước: ô Job ID kiểm tra theo ID game đang có.
    system_window::set_game(place);
    let text = wide_z(job);
    unsafe {
        let _ = wm::SetWindowTextW(hwnd_of(JOB_EDIT.get()), PCWSTR(text.as_ptr()));
    }
}

/// Bảng chọn game yêu thích. Mã mục: 1 = thêm game đang chọn, 100.. = chọn, 200.. = bỏ.
fn pick_game() {
    use dropdown::Item;
    let place = current_place();
    let list = games::favorites();
    let mut items: Vec<Item> = list
        .iter()
        .enumerate()
        .map(|(i, f)| Item {
            checked: f.place == place,
            ..Item::new(100 + i, f.name.clone())
        })
        .collect();
    if !place.is_empty() && !list.iter().any(|f| f.place == place) {
        items.push(Item {
            separated: !list.is_empty(),
            ..Item::new(1, labels::t("/menu/them_yeu_thich"))
        });
    }
    if !list.is_empty() {
        let remove = list
            .iter()
            .enumerate()
            .map(|(i, f)| Item::new(200 + i, f.name.clone()))
            .collect();
        items.push(Item {
            separated: true,
            sub: remove,
            ..Item::new(2, labels::t("/menu/bo_yeu_thich"))
        });
    }
    if items.is_empty() {
        items.push(Item::new(3, labels::t("/menu/chua_co_game")));
    }
    match drop_from(|a| matches!(a, Action::PickGame), items) {
        Some(1) => {
            let game = GAME.with(|g| g.borrow().clone());
            let loaded = game.place == place
                && !matches!(
                    game.name.as_str(),
                    "" | "Đang tải…" | "Không tải được tên game"
                );
            let name = if loaded {
                game.name
            } else {
                format!("Game {place}")
            };
            match games::add_favorite(&place, &name) {
                Ok(()) => status(format!("Đã thêm {name} vào game yêu thích")),
                Err(e) => status(e.into()),
            }
        }
        Some(n @ 100..200) => {
            if let Some(f) = list.get(n - 100) {
                system_window::set_game(&f.place);
                check_game();
                check_job();
                status(format!("Đã đổi sang {}", f.name));
            }
        }
        Some(n @ 200..300) => {
            if let Some(f) = list.get(n - 200) {
                match games::remove_favorite(&f.place) {
                    Ok(()) => status(format!("Đã bỏ {} khỏi game yêu thích", f.name)),
                    Err(e) => status(e.into()),
                }
            }
        }
        _ => {}
    }
}

fn fps_name(fps: u32) -> String {
    match fps {
        0 => labels::t("/menu/fps_giu").into(),
        9999 => labels::t("/menu/fps_khong_gioi_han").into(),
        n => format!("{n} FPS"),
    }
}

/// Nút FPS nằm ngay trên "Sửa" và "Xóa".
fn fps_frame(card: RECT, s: f32) -> RECT {
    let px = |v: f32| (v * s) as i32;
    rect(
        card.right - px(104.0),
        card.top + px(33.0),
        px(96.0),
        px(26.0),
    )
}

fn fps_label(p: lag::Profile) -> String {
    let fps = match p.fps {
        0 => "FPS".to_string(),
        9999 => "Max FPS".to_string(),
        n => format!("{n} FPS"),
    };
    match p.preset {
        lag::Preset::Theo => format!("{fps} ▾"),
        lag::Preset::CanBang => format!("{fps} · vừa"),
        lag::Preset::SieuNhe => format!("{fps} · nhẹ"),
    }
}

/// Ba mục chọn mức đồ họa, mã bắt đầu từ `first`, theo thứ tự `lag::Preset::ALL`.
fn preset_items(first: usize, now: lag::Preset) -> impl Iterator<Item = dropdown::Item> {
    lag::Preset::ALL
        .into_iter()
        .zip([
            "/menu/do_hoa_theo",
            "/menu/do_hoa_can_bang",
            "/menu/do_hoa_sieu_nhe",
        ])
        .enumerate()
        .map(move |(i, (preset, label))| dropdown::Item {
            separated: i == 0,
            checked: preset == now,
            ..dropdown::Item::new(first + i, labels::t(label))
        })
}

/// Bảng FPS của một thẻ. Mã mục: 1.. = mức đồ họa, 100.. = mức FPS.
fn fps_menu(id: u64) {
    use dropdown::Item;
    let now = lag::profile(id);
    let mut items: Vec<Item> = lag::FPS_CHOICES
        .iter()
        .enumerate()
        .map(|(i, &fps)| Item {
            checked: fps == now.fps,
            ..Item::new(100 + i, fps_name(fps))
        })
        .collect();
    items.extend(preset_items(1, now.preset));
    let view = panel();
    let Some(button) = build(view)
        .buttons
        .iter()
        .find(|b| matches!(b.1, Action::Fps(x) if x == id))
        .map(|b| b.0)
    else {
        return;
    };
    let new = match dropdown::show(view, button, button, items) {
        Some(n @ 1..=3) => lag::Profile {
            preset: lag::Preset::ALL[n - 1],
            ..now
        },
        Some(n @ 100..200) => match lag::FPS_CHOICES.get(n - 100) {
            Some(&fps) => lag::Profile { fps, ..now },
            None => return,
        },
        _ => return,
    };
    status("Đã lưu. Đóng rồi mở lại cửa sổ để áp dụng".into());
    lag::set_profile(id, new);
    repaint();
    let running = if id == lag::OUTSIDE {
        !outside_pids().is_empty()
    } else {
        let open = open_accounts();
        accounts::list()
            .iter()
            .any(|a| a.id == id && open.contains(&a.name))
    };
    if running && new != now {
        unsafe {
            msgbox::show(
                wm::GetAncestor(view, wm::GA_ROOT),
                w!(
                    "Cửa sổ đang chạy vẫn giữ FPS và đồ họa cũ, vì Roblox chỉ đọc lúc khởi động.\n\nHãy đóng cửa sổ đó rồi mở lại."
                ),
                w!("Roblox Hub"),
                wm::MB_OK | wm::MB_ICONINFORMATION,
            );
        }
    }
}

/// Bảng chọn: lọc theo nhóm, hoặc đặt nhóm cho một tài khoản.
fn pick_group(main: HWND) {
    use dropdown::Item;
    let all = groups();
    let list = LIST.with(|l| l.borrow().clone());
    let now = GROUP.with(|g| g.borrow().clone());
    let mut items = vec![Item {
        checked: now.is_empty(),
        ..Item::new(1, labels::t("/menu/tat_ca_tk"))
    }];
    for (i, g) in all.iter().enumerate() {
        items.push(Item {
            checked: *g == now,
            ..Item::new(2 + i, g.clone())
        });
    }
    for (i, a) in list.iter().enumerate() {
        let text = labels::t("/menu/dat_nhom").replace("{}", &single::mask(&a.name));
        let sub = group_items(&note_of(a.id).group, &all, 10_000 + i * 1000);
        items.push(Item {
            separated: i == 0,
            sub,
            ..Item::new(1000 + i, text)
        });
    }
    let picked = drop_from(|a| matches!(a, Action::PickGroup), items).unwrap_or(0);
    if picked >= 10_000 {
        if let Some(a) = list.get((picked - 10_000) / 1000) {
            assign_group(main, a, &all, picked % 1000);
        }
    } else if picked > 0 {
        let group = picked.checked_sub(2).and_then(|i| all.get(i)).cloned();
        GROUP.with(|g| *g.borrow_mut() = group.unwrap_or_default());
        SCROLL.set(0);
        repaint();
    }
}

/// Menu con của một tài khoản. Mã mục: base+1 = nhóm mới, base+2 = bỏ nhóm, base+10.. = nhóm đã có.
fn group_items(now: &str, all: &[String], base: usize) -> Vec<dropdown::Item> {
    use dropdown::Item;
    let mut items: Vec<Item> = all
        .iter()
        .enumerate()
        .map(|(i, g)| Item {
            checked: g == now,
            ..Item::new(base + 10 + i, g.clone())
        })
        .collect();
    items.push(Item {
        separated: !all.is_empty(),
        ..Item::new(base + 1, labels::t("/menu/nhom_moi"))
    });
    if !now.is_empty() {
        items.push(Item::new(base + 2, labels::t("/menu/bo_nhom")));
    }
    items
}

fn assign_group(main: HWND, a: &accounts::Account, all: &[String], code: usize) {
    let group = match code {
        1 => return notes::edit(main, a.id, &a.name),
        2 => "",
        n => match n.checked_sub(10).and_then(|i| all.get(i)) {
            Some(g) => g,
            None => return,
        },
    };
    match notes::set_group(a.id, group) {
        Ok(()) => reload_notes(),
        Err(e) => status(format!("Không lưu được nhóm: {e}")),
    }
}

/// (id, tên, đang chơi gì) của các tài khoản đang trong game, gồm cả cửa sổ mở bằng Roblox.
fn sources() -> Vec<(u64, String, roblox_watch::Playing)> {
    let open = open_accounts();
    let mut sources: Vec<(u64, String, roblox_watch::Playing)> = LIST
        .with(|l| l.borrow().clone())
        .iter()
        .filter(|a| open.contains(&a.name))
        .filter_map(|a| Some((a.id, a.name.clone(), roblox_watch::playing(a.id)?)))
        .filter(|s| !s.2.job.is_empty())
        .collect();
    for pid in outside_pids() {
        if let Some(v) = roblox_watch::seen(pid)
            && !sources.iter().any(|s| s.0 == v.uid)
            && let Some(p) = roblox_watch::playing(v.uid)
            && !p.job.is_empty()
        {
            sources.push((v.uid, v.name, p));
        }
    }
    sources
}

/// Mở các tài khoản đang hiện trong bảng vào server của `source`.
fn join_same_server((id, _, playing): &(u64, String, roblox_watch::Playing)) {
    let open = open_accounts();
    let targets: Vec<_> = visible()
        .into_iter()
        .filter(|a| a.id != *id && !open.contains(&a.name) && can_launch(a.id))
        .collect();
    if targets.is_empty() {
        status("Không còn tài khoản nào để mở (đang mở sẵn, hết phiên hoặc bị khóa)".into());
        return;
    }
    // Acc nguồn có link server riêng của đúng game này thì đi bằng link đó.
    let private = note_of(*id).place;
    // Server riêng không có trong danh sách công khai nên không xem được chỗ.
    if private
        .split_once(':')
        .is_some_and(|(p, _)| p == playing.place)
    {
        start_accounts_at(targets, Some(private));
    } else {
        extra::join(targets, playing.place.clone(), playing.job.clone());
    }
}

/// Tìm một server còn đủ chỗ cho mọi tài khoản đang hiện (lọc bằng nhóm hoặc ô tìm), rồi mở vào đó.
fn join_roomy_server() {
    let place = current_place();
    if place.is_empty() {
        status("Nhập ID game trước".into());
        return;
    }
    let open = open_accounts();
    let targets: Vec<_> = visible()
        .into_iter()
        .filter(|a| !open.contains(&a.name) && can_launch(a.id))
        .collect();
    if targets.is_empty() {
        status("Không còn tài khoản nào để mở (đang mở sẵn, hết phiên hoặc bị khóa)".into());
        return;
    }
    extra::join_roomy(targets, place);
}

/// Acc này có nên tự mở lại không.
pub fn can_launch(id: u64) -> bool {
    !PROFILES.with(|p| p.borrow().get(&id).is_some_and(|p| p.expired || p.blocked))
}

fn run(action: Action) {
    let main = super::gpui_vo::vo();
    let find = |id| LIST.with(|l| l.borrow().iter().find(|a| a.id == id).cloned());
    match action {
        Action::Disabled => {}
        Action::Close => toggle(),
        Action::OpenRoblox => match open_roblox() {
            Ok(()) => status("Đang mở Roblox…".into()),
            Err(e) => status(e),
        },
        Action::FoldHub | Action::FoldOutside => {
            let (mut a, mut b) = FOLD.get();
            if matches!(action, Action::FoldHub) {
                a = !a
            } else {
                b = !b
            }
            FOLD.set((a, b));
            SCROLL.set(0);
            repaint();
        }
        Action::Kill(pid) => {
            let answer = unsafe {
                msgbox::show(
                    main,
                    w!("Đóng cửa sổ Roblox này? Game chưa lưu sẽ mất."),
                    w!("Roblox Hub"),
                    wm::MB_YESNO | wm::MB_ICONQUESTION,
                )
            };
            // Chỉ đóng khi PID vẫn là Roblox.
            if answer == wm::IDYES && outside_pids().contains(&pid) && close_pid(pid) {
                vm_reset();
                status("Đã đóng 1 cửa sổ Roblox".into());
            }
        }
        Action::CloseOne(id) => {
            let Some(a) = find(id) else {
                return;
            };
            let text = wide_z(&format!(
                "Đóng Roblox của {}? Game chưa lưu sẽ mất.",
                single::mask(&a.name)
            ));
            let answer = unsafe {
                msgbox::show(
                    main,
                    PCWSTR(text.as_ptr()),
                    w!("Roblox Hub"),
                    wm::MB_YESNO | wm::MB_ICONQUESTION,
                )
            };
            if answer == wm::IDYES && close_accounts(std::slice::from_ref(&a.name)) > 0 {
                status(format!("Đã đóng Roblox của {}", a.name));
                repaint();
            }
        }
        Action::Add | Action::Login => {
            if let Err(e) = accounts::open_login(main) {
                status(e);
            }
        }
        Action::More => more_menu(main),
        Action::OpenAll => {
            let list: Vec<_> = visible()
                .into_iter()
                .filter(|a| {
                    !PROFILES.with(|p| {
                        p.borrow()
                            .get(&a.id)
                            .is_some_and(|p| p.expired || p.blocked)
                    })
                })
                .collect();
            if !list.is_empty() {
                start_accounts(list);
            }
        }
        Action::CopyJob(user) => {
            if let Some(p) = server_of(user) {
                system_window::copy_text(panel(), &p.job);
                fill_job(&p.place, &p.job);
                status("Đã chép Job ID và điền vào ô".into());
            }
        }
        Action::Join(id) => {
            if let (Some(a), Some(target)) = (find(id), join_target()) {
                if lag::pending(&a.name) || account_pending(&a.name) {
                    status(format!(
                        "{} đang được mở hoặc đang chờ, không gửi Join lần nữa",
                        a.name
                    ));
                    return;
                }
                if !open_accounts().contains(&a.name) {
                    start_accounts_at(vec![a], Some(target));
                    return;
                }
                let text = wide_z(&format!(
                    "Đóng Roblox của {} rồi vào server này?",
                    single::mask(&a.name)
                ));
                let answer = unsafe {
                    msgbox::show(
                        main,
                        PCWSTR(text.as_ptr()),
                        w!("Roblox Hub"),
                        wm::MB_YESNO | wm::MB_ICONQUESTION,
                    )
                };
                if answer != wm::IDYES {
                    return;
                }
                let mut closed = close_accounts(std::slice::from_ref(&a.name));
                for pid in outside_pids() {
                    if roblox_watch::uid_of_window(pid) == Some(a.id) && close_pid(pid) {
                        closed += 1;
                    }
                }
                if closed > 0 {
                    launch_now(vec![a], Some(target));
                }
            }
        }
        Action::Launch(id) => {
            if let Some(a) = find(id) {
                start_accounts(vec![a]);
            }
        }
        Action::Edit(id) => {
            if let Some(a) = find(id) {
                notes::edit(main, a.id, &a.name);
            }
        }
        Action::PickGroup => pick_group(main),
        Action::PickGame => pick_game(),
        Action::Fps(id) => fps_menu(id),
        Action::CloseAll => {
            let shown = visible();
            // Đang lọc theo nhóm hoặc từ khóa thì chỉ đóng cửa sổ của các acc đang hiện.
            let filtered = !GROUP.with(|g| g.borrow().is_empty())
                || !SEARCH.with(|s| s.borrow().trim().is_empty());
            let ids: Vec<u64> = shown.iter().map(|a| a.id).collect();
            let names: Vec<String> = shown.into_iter().map(|a| a.name).collect();
            let answer = unsafe {
                msgbox::show(
                    main,
                    if filtered {
                        w!(
                            "Đóng Roblox của các tài khoản đang hiện trong bảng? Game chưa lưu sẽ mất."
                        )
                    } else {
                        w!(
                            "Đóng tất cả cửa sổ Roblox, kể cả cửa sổ mở bằng Roblox? Game chưa lưu sẽ mất."
                        )
                    },
                    w!("Roblox Hub"),
                    wm::MB_YESNO | wm::MB_ICONQUESTION,
                )
            };
            if answer == wm::IDYES {
                // Bỏ cả những acc còn đang chờ tới lượt mở.
                lag::cancel(Some(&names));
                let mut closed = close_accounts(&names);
                for pid in outside_pids() {
                    let wanted = !filtered
                        || roblox_watch::uid_of_window(pid).is_some_and(|u| ids.contains(&u));
                    if wanted && close_pid(pid) {
                        closed += 1;
                    }
                }
                vm_reset();
                status(format!("Đã đóng {closed} cửa sổ Roblox"));
                repaint();
            }
        }
        Action::Delete(id) => {
            let Some(a) = find(id) else {
                return;
            };
            let text = wide_z(&format!("Xóa tài khoản {} khỏi hub?", a.name));
            let answer = unsafe {
                msgbox::show(
                    main,
                    PCWSTR(text.as_ptr()),
                    w!("Roblox Hub"),
                    wm::MB_YESNO | wm::MB_ICONQUESTION,
                )
            };
            if answer == wm::IDYES {
                match accounts::remove(id) {
                    Ok(()) => {
                        lag::set_profile(id, lag::Profile::default());
                        status(format!("Đã xóa {}", a.name));
                        reload();
                    }
                    Err(e) => status(e),
                }
            }
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Rê chuột hỏi hai điểm (cũ và mới): chỉ dựng bố cục một lần.
    let layout = std::cell::OnceCell::new();
    // Đang kéo thẻ thì không dò nút đang rê: mỗi lần dò là dựng lại cả bố cục.
    if LIFT.with(|l| l.try_borrow().is_ok_and(|l| l.is_none()))
        && VIEW.with(|v| v.try_borrow().is_ok_and(|v| v.is_none()))
    {
        ui::track(hwnd, msg, lp, |p| {
            layout
                .get_or_init(|| build(hwnd))
                .buttons
                .iter()
                .position(|(r, _, _)| ui::inside(r, p))
        });
    }
    unsafe {
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_PAINT => {
                if LIFT.with(|l| l.borrow().is_some()) {
                    super::do_lag::do_viec("ve_khi_keo", || {
                        ui::buffered_plain(hwnd, |hdc, rc| {
                            LIFT.with(|l| {
                                if let Some(l) = l.borrow().as_ref() {
                                    compose(hdc, rc, &l.sheet, Some(l));
                                    draw_bar(hwnd, hdc);
                                }
                            });
                        });
                    });
                } else if VIEW.with(|v| v.borrow().is_some()) {
                    super::do_lag::do_viec("ve_khi_lan", || {
                        ui::buffered_plain(hwnd, |hdc, rc| {
                            VIEW.with(|v| {
                                if let Some(sheet) = v.borrow().as_ref() {
                                    compose(hdc, rc, sheet, None);
                                    draw_bar(hwnd, hdc);
                                }
                            });
                        });
                    });
                } else {
                    super::do_lag::do_viec("ve_khung_tai_khoan", || {
                        ensure_view(hwnd);
                        let cached = VIEW.with(|view| {
                            view.borrow()
                                .as_ref()
                                .map(|sheet| {
                                    ui::buffered_plain(hwnd, |hdc, rc| {
                                        compose(hdc, rc, sheet, None);
                                        draw_bar(hwnd, hdc);
                                    });
                                })
                                .is_some()
                        });
                        if !cached {
                            ui::buffered(hwnd, |hdc, rc| {
                                draw(hdc, hwnd, rc);
                                draw_bar(hwnd, hdc);
                            });
                        }
                    });
                }
                LRESULT(0)
            }
            // Ô Job ID đang khóa thì Windows hỏi màu bằng WM_CTLCOLORSTATIC.
            wm::WM_CTLCOLOREDIT | wm::WM_CTLCOLORSTATIC => system_window::edit_colors(wp),
            wm::WM_COMMAND if wp.0 & 0xFFFF == ID_JOB => {
                if wp.0 >> 16 == 0x300 {
                    job_changed();
                }
                LRESULT(0)
            }
            wm::WM_COMMAND if wp.0 & 0xFFFF == ID_SEARCH => {
                // 0x300 = EN_CHANGE.
                if wp.0 >> 16 == 0x300 {
                    let mut buf = [0u16; 128];
                    let edit = hwnd_of(EDIT.get());
                    let n = wm::GetWindowTextW(edit, &mut buf);
                    SEARCH.with(|s| {
                        *s.borrow_mut() = String::from_utf16_lossy(&buf[..n.max(0) as usize])
                    });
                    SCROLL.set(0);
                    let _ = gdi::InvalidateRect(edit, None, true);
                    repaint();
                }
                LRESULT(0)
            }
            wm::WM_LBUTTONDOWN => {
                let p = POINT {
                    x: (lp.0 & 0xFFFF) as i16 as i32,
                    y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
                };
                if let Some(bar) = scroll_bar(hwnd).filter(|b| b.hit(p)) {
                    let grab = bar.grab(p.y);
                    let _ = wm::KillTimer(hwnd, VIEW_TIMER);
                    BAR.set(Some(grab));
                    km::SetCapture(hwnd);
                    drag_bar(hwnd, p.y, grab);
                    return LRESULT(0);
                }
                drop_view(hwnd);
                if hit(hwnd, lp).is_none()
                    && let Some((id, outside)) = grab_at(hwnd, p)
                {
                    PULL.set(Some((id, p.x, p.y, false, outside)));
                    km::SetCapture(hwnd);
                    hand(true);
                }
                LRESULT(0)
            }
            wm::WM_MOUSEMOVE => {
                if let Some(grab) = BAR.get() {
                    drag_bar(hwnd, (lp.0 >> 16 & 0xFFFF) as i16 as i32, grab);
                } else if let Some((id, x, y, far, outside)) = PULL.get() {
                    let p = POINT {
                        x: (lp.0 & 0xFFFF) as i16 as i32,
                        y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
                    };
                    let limit = (6.0 * scale_of(hwnd)) as i32;
                    let far = far || (p.x - x).abs() > limit || (p.y - y).abs() > limit;
                    PULL.set(Some((id, x, y, far, outside)));
                    if far {
                        if LIFT.with(|l| l.borrow().is_none()) {
                            lift(hwnd, id, outside, POINT { x, y });
                            repaint();
                        }
                        // Chỉ dời khối đang cầm. Chỗ trống và khung do bộ hẹn giờ lo.
                        frame(hwnd);
                        hand(true);
                    }
                }
                LRESULT(0)
            }
            wm::WM_CAPTURECHANGED => {
                end_bar(hwnd);
                if PULL.take().is_some() {
                    lift_end(hwnd, false);
                    repaint();
                }
                LRESULT(0)
            }
            wm::WM_RBUTTONUP => {
                drop_view(hwnd);
                let p = POINT {
                    x: (lp.0 & 0xFFFF) as i16 as i32,
                    y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
                };
                if let Some(id) = card_at(hwnd, p) {
                    card_menu(hwnd, id, p);
                } else {
                    let layout = build(hwnd);
                    let found = layout
                        .outside
                        .iter()
                        .find(|c| ui::inside(&c.0, p))
                        .map(|c| c.1);
                    if let Some(pid) = found.filter(|_| p.y >= layout.list_top) {
                        outside_menu(hwnd, pid, p);
                    }
                }
                LRESULT(0)
            }
            wm::WM_LBUTTONUP => {
                if BAR.get().is_some() {
                    end_bar(hwnd);
                    return LRESULT(0);
                }
                // Lấy trạng thái kéo trước: ReleaseCapture gửi ngay WM_CAPTURECHANGED.
                if let Some((_, _, _, far, _)) = PULL.take() {
                    let _ = km::ReleaseCapture();
                    if far {
                        // Chốt chỗ thả theo đúng điểm nhả, không đợi bộ hẹn giờ.
                        let mut p = POINT::default();
                        let _ = wm::GetCursorPos(&mut p);
                        let _ = gdi::ScreenToClient(hwnd, &mut p);
                        lift_move(p);
                        lift_end(hwnd, true);
                        return LRESULT(0);
                    }
                }
                if let Some(action) = hit(hwnd, lp) {
                    run(action);
                }
                LRESULT(0)
            }
            wm::WM_SETCURSOR => {
                let mut p = POINT::default();
                let _ = wm::GetCursorPos(&mut p);
                let _ = gdi::ScreenToClient(hwnd, &mut p);
                let packed = LPARAM(((p.y as u16 as isize) << 16) | p.x as u16 as isize);
                if scroll_bar(hwnd).is_some_and(|b| b.hit(p)) || hit(hwnd, packed).is_some() {
                    set_hand_cursor();
                    LRESULT(1)
                } else if grab_at(hwnd, p).is_some() {
                    hand(false);
                    LRESULT(1)
                } else {
                    wm::DefWindowProcW(hwnd, msg, wp, lp)
                }
            }
            wm::WM_MOUSEWHEEL => {
                crate::snow::hush();
                let mut delta = ((wp.0 >> 16) as u16 as i16) as i32;
                // Gộp mọi nấc đang chờ thành một lần vẽ, thả tay là dừng.
                let mut more = wm::MSG::default();
                while wm::PeekMessageW(
                    &mut more,
                    hwnd,
                    wm::WM_MOUSEWHEEL,
                    wm::WM_MOUSEWHEEL,
                    wm::PM_REMOVE,
                )
                .as_bool()
                {
                    delta += ((more.wParam.0 >> 16) as u16 as i16) as i32;
                }
                let mut rc = RECT::default();
                let _ = wm::GetClientRect(hwnd, &mut rc);
                let held = LIFT.with(|l| {
                    l.borrow()
                        .as_ref()
                        .map(|l| (l.sheet.content, l.sheet.list_top))
                });
                let (content, list_top) = held.unwrap_or_else(|| {
                    ensure_view(hwnd);
                    wm::SetTimer(hwnd, VIEW_TIMER, 1500, None);
                    VIEW.with(|v| {
                        v.borrow()
                            .as_ref()
                            .map_or((0, 0), |s| (s.content, s.list_top))
                    })
                });
                let max = (content - (rc.bottom - list_top)).max(0);
                LAN_LUC.set(Some(std::time::Instant::now()));
                SCROLL.set((SCROLL.get() - delta / 2).clamp(0, max));
                repaint_cached();
                // Vẽ ngay như lúc kéo thanh cuộn, không để WM_PAINT xếp sau.
                let _ = gdi::UpdateWindow(hwnd);
                LRESULT(0)
            }
            wm::WM_TIMER if wp.0 == VIEW_TIMER => {
                if BAR.get().is_none() {
                    drop_view(hwnd);
                }
                LRESULT(0)
            }
            wm::WM_TIMER if wp.0 == LIFT_TIMER => {
                frame(hwnd);
                LRESULT(0)
            }
            // Đang kéo thẻ: hoãn việc định kỳ để khối bám sát chuột.
            wm::WM_TIMER if dragging() || BAR.get().is_some() => LRESULT(0),
            wm::WM_TIMER => {
                super::do_lag::do_viec("perf", perf::tick);
                super::do_lag::do_viec("remote", remote::tick);
                super::do_lag::do_viec("extra", || {
                    extra::tick(super::gpui_vo::vo());
                });
                if OPEN.get() && !dang_lan() {
                    repaint();
                }
                super::do_lag::do_viec("check_game", check_game);
                super::do_lag::do_viec("check_job", check_job);
                super::do_lag::do_viec("check_running", check_running);
                // Hub chạy nền lâu: 6 giờ hỏi Roblox một lần để giữ cookie còn mới.
                TICKS.set(TICKS.get() + 1);
                if TICKS.get() >= 6 * 60 * 60 {
                    TICKS.set(0);
                    accounts::refresh(accounts::list());
                }
                LRESULT(0)
            }
            _ => wm::DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
