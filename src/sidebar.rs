//! Thanh bên phải: game đang chọn và danh sách tài khoản. Bật/tắt bằng nút "Tài khoản".

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};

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

static JOB_RESULT: std::sync::Mutex<Option<(String, String, extra::Lookup)>> = std::sync::Mutex::new(None);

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
    assert_eq!(parse_job(&format!("  {}  ", id.to_uppercase())).as_deref(), Some(id));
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
        *j.borrow_mut() = JobCheck { place: place.clone(), job: job.clone(), state: state.clone() }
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
        matches!(j.state, JobState::Done(extra::Lookup::Found(..) | extra::Lookup::Unknown))
            .then(|| format!("{}@{}", j.place, j.job))
    })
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
        JobState::Done(extra::Lookup::Unknown) => ("Chưa kiểm tra được, vẫn Join được".into(), false),
    }
}

fn job_frame(s: f32, width: i32) -> RECT {
    let px = |v: f32| (v * s) as i32;
    let pad = px(labels::size("/sidebar/le"));
    rect(pad, px(48.0) + px(68.0) + px(8.0), width - 2 * pad, px(32.0))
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
    /// Đang kéo: (ID, điểm bắt đầu x, y, đã kéo đủ xa, thẻ đang nằm dưới chuột).
    static PULL: Cell<Option<(u64, i32, i32, bool, u64)>> = const { Cell::new(None) };
    static TICKS: Cell<u32> = const { Cell::new(0) };
}

fn panel() -> HWND {
    hwnd_of(PANEL.get())
}

pub fn is_open() -> bool {
    OPEN.get()
}

pub fn repaint() {
    unsafe {
        let _ = gdi::InvalidateRect(panel(), None, false);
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
            let _ = wm::MoveWindow(job_edit, job.left + pad, (job.top + job.bottom - th) / 2, job.right - job.left - 2 * pad, th, true);
            let _ = wm::ShowWindow(panel(), wm::SW_SHOWNA);
            repaint();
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
        let main = unsafe { wm::GetParent(panel()) }.unwrap_or_default();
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
    let order = ORDER.with(|o| o.borrow().clone());
    list.sort_by_cached_key(|a| {
        let g = note_of(a.id).group;
        // Tài khoản chưa từng kéo thả đứng sau, giữ thứ tự thêm vào.
        let at = order.iter().position(|id| *id == a.id).unwrap_or(usize::MAX);
        (g.is_empty(), g, at)
    });
    list
}

/// Mọi từ đã gõ đều phải có trong tên, nhóm hoặc ghi chú. Không phân biệt hoa thường.
fn matches(search: &str, fields: &[&str]) -> bool {
    let all = fields.join(" ").to_lowercase();
    search.to_lowercase().split_whitespace().all(|word| all.contains(word))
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

fn drop_card(from: u64, to: u64) {
    if from == to {
        return;
    }
    if note_of(from).group != note_of(to).group {
        status("Chỉ kéo đổi chỗ trong cùng nhóm. Muốn đổi nhóm thì bấm Sửa".into());
        return;
    }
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

fn card_at(hwnd: HWND, p: POINT) -> Option<u64> {
    let layout = build(hwnd);
    if p.y < layout.list_top {
        return None;
    }
    layout.cards.iter().find(|c| ui::inside(&c.0, p)).map(|c| c.1.id)
}

fn search_frame(s: f32, width: i32) -> RECT {
    let px = |v: f32| (v * s) as i32;
    let pad = px(labels::size("/sidebar/le"));
    let rows = labels::size("/sidebar/nut_cao") + labels::size("/sidebar/nut_hang_hai_cao") + 16.0;
    rect(pad, px(48.0) + px(68.0) + px(8.0) + px(JOB_ROWS) + px(rows), width - 2 * pad, px(32.0))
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
    let (row_y, row_h) = (y + px(main_h + 8.0), px(labels::size("/sidebar/nut_hang_hai_cao")));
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
        (false, true) => (labels::t("/sidebar/mo_tat_ca"), labels::t("/sidebar/dong_tat_ca")),
        (false, false) => (labels::t("/sidebar/mo_nhom"), labels::t("/sidebar/dong_nhom")),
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
    let mut head = |at: &mut i32, fold: bool, title: &str, count: usize, action: Action, buttons: &mut Vec<(RECT, Action, &'static str)>| {
        let r = rect(pad, *at, inner, px(28.0));
        if *at >= list_top {
            buttons.push((r, action, ""));
        }
        let arrow = if fold { "▸" } else { "▾" };
        heads.push((r, format!("{arrow}  {title} ({count})")));
        *at += px(34.0);
    };
    let mut list = visible();
    head(&mut at, fold_hub, labels::t("/sidebar/ngan_hub"), list.len(), Action::FoldHub, &mut buttons);
    if fold_hub {
        list.clear();
    }
    for a in list {
        let top = at;
        at += px(card_h + 8.0);
        let card = rect(pad, top, inner, px(card_h));
        let profile = PROFILES.with(|p| p.borrow().get(&a.id).cloned().unwrap_or_default());
        // Thẻ cuộn khuất dưới các nút phía trên thì không bấm được.
        if top + px(20.0) >= list_top {
            let delete = rect(card.right - px(52.0), top + px(button_y), px(44.0), px(button_h));
            let by = top + px(button_y);
            let x = card.left + px(68.0);
            if profile.expired {
                buttons.push((rect(x, by, px(48.0), px(button_h)), Action::Disabled, labels::t("/sidebar/mo")));
                buttons.push((
                    rect(x + px(52.0), by, px(108.0), px(button_h)),
                    Action::Login,
                    labels::t("/sidebar/dang_nhap_lai"),
                ));
            } else if RUNNING.with(|r| r.borrow().contains(&a.name)) {
                let (action, label) = if server_of(a.id).is_some() {
                    (Action::CopyJob(a.id), labels::t("/sidebar/lay_job"))
                } else {
                    (Action::Disabled, labels::t("/sidebar/dang_mo"))
                };
                buttons.push((rect(x, by, px(84.0), px(button_h)), action, label));
                // Chỉ cửa sổ do hub mở; cửa sổ mở bằng Roblox có nút Đóng ở ngăn dưới.
                if has_hub_window(&a.name) {
                    buttons.push((rect(x + px(92.0), by, px(56.0), px(button_h)), Action::CloseOne(a.id), labels::t("/sidebar/dong")));
                }
            } else {
                buttons.push((rect(x, by, px(60.0), px(button_h)), Action::Launch(a.id), labels::t("/sidebar/mo")));
                if !profile.blocked && join_target().is_some() {
                    buttons.push((rect(x + px(68.0), by, px(60.0), px(button_h)), Action::Join(a.id), labels::t("/sidebar/join")));
                }
            }
            let edit = rect(card.right - px(104.0), by, px(44.0), px(button_h));
            buttons.push((edit, Action::Edit(a.id), labels::t("/sidebar/sua")));
            buttons.push((delete, Action::Delete(a.id), labels::t("/sidebar/xoa")));
            buttons.push((fps_frame(card, s), Action::Fps(a.id), ""));
        }
        cards.push((card, a, profile));
    }
    let mut pids = outside_pids();
    head(&mut at, fold_out, labels::t("/sidebar/ngan_ngoai"), pids.len(), Action::FoldOutside, &mut buttons);
    if fold_out {
        pids.clear();
    }
    let mut outside = Vec::new();
    for pid in pids {
        let card = rect(pad, at, inner, px(card_h));
        if at + px(20.0) >= list_top {
            buttons.push((fps_frame(card, s), Action::Fps(lag::OUTSIDE), ""));
            // Cùng vị trí và cỡ nút với thẻ tài khoản trong hub.
            let (x, by) = (card.left + px(68.0), at + px(button_y));
            if let Some(seen) = roblox_watch::seen(pid).filter(|v| server_of(v.uid).is_some()) {
                buttons.push((rect(x, by, px(84.0), px(button_h)), Action::CopyJob(seen.uid), labels::t("/sidebar/lay_job")));
            }
            buttons.push((rect(x + px(92.0), by, px(56.0), px(button_h)), Action::Kill(pid), labels::t("/sidebar/dong")));
        }
        outside.push((card, pid));
        at += px(card_h + 8.0);
    }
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
    rect(card.left + px(10.0), card.top + px(10.0), px(48.0), px(48.0))
}

fn draw_image(hdc: gdi::HDC, path: Option<&Path>, r: RECT, round: bool) {
    round_box(
        hdc,
        &r,
        if round { r.right - r.left } else { ui::BUTTON as i32 },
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
        gdi::GetObjectW(bitmap, std::mem::size_of::<gdi::BITMAP>() as i32, Some(&mut info as *mut _ as *mut c_void));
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
            hdc, r.left, r.top, r.right - r.left, r.bottom - r.top,
            source, 0, 0, info.bmWidth, info.bmHeight, gdi::SRCCOPY,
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
        if gp::GdipCreateBitmapFromFile(PCWSTR(file.as_ptr()), &mut image).0 != 0 || image.is_null() {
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
        round_box(hdc, card, px(ui::CARD), theme::get(C::TheTaiKhoan), theme::get(C::TheTaiKhoan));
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
        draw_text_at(hdc, &single::mask(&account.name), name, c_text(), true, left);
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
        if !bad && RUNNING.with(|r| r.borrow().contains(&account.name))
            && let Some(time) = roblox_watch::time_in_game(account.id)
        {
            // Đã có thời gian thì bỏ chữ "Đang chơi", chừa chỗ cho Sea và tên game.
            let game = roblox_watch::game_of(account.id).unwrap_or_else(|| state_of(account, profile).0);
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
        round_box(hdc, &card, px(ui::CARD), theme::get(C::TheTaiKhoan), theme::get(C::TheTaiKhoan));
        let seen = roblox_watch::seen(pid).unwrap_or_default();
        let avatar = rect(card.left + px(10.0), card.top + px(12.0), px(48.0), px(48.0));
        let picture = roblox_watch::avatar_of_window(pid);
        draw_image(hdc, picture.as_deref().filter(|_| !single::anon()), avatar, true);
        crate::decor::avatar_gift(hdc, avatar, card);
        let line = |y: f32| rect(card.left + px(68.0), card.top + px(y), card.right - card.left - px(180.0), px(18.0));
        let name = roblox_watch::name_of_window(pid)
            .map_or_else(|| format!("Roblox • PID {pid}"), |n| single::mask(&n));
        // Tên chừa chỗ bên phải cho RAM và CPU, giống thẻ tài khoản trong hub.
        let top = RECT { right: card.right - px(166.0), ..line(8.0) };
        let top = RECT { bottom: top.top + px(22.0), ..top };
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
            st.embedded.iter().find(|e| {
                let mut p = 0;
                unsafe { wm::GetWindowThreadProcessId(hwnd_of(e.hwnd), Some(&mut p)) };
                p == pid
            }).map(|e| e.slot)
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
    round_box(hdc, &g, px(ui::CARD), theme::get(C::TheTaiKhoan), theme::get(C::TheTaiKhoan));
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
        (game.name.clone(), format!("ID {} · bấm ảnh để đổi", game.place))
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
    let at = rect(job.left, job.bottom + px(2.0), job.right - job.left, px(18.0));
    draw_text_at(hdc, &line, at, if bad { c_red() } else { c_muted() }, false, left);
    if let Some((from, _, _, true, over)) = PULL.get() {
        let at = |id| layout.cards.iter().position(|c| c.1.id == id);
        if let (Some(a), Some(b)) = (at(from), at(over))
            && a != b
        {
            let card = layout.cards[b].0;
            // Vạch báo chỗ thẻ sẽ nằm: trên thẻ đích khi kéo lên, dưới khi kéo xuống.
            let y = if a > b { card.top - px(5.0) } else { card.bottom + px(2.0) };
            if y >= layout.list_top {
                unsafe { fill(hdc, &RECT { top: y, bottom: y + px(3.0), ..card }, c_accent()) };
            }
        }
    }

    for (r, action, label) in &layout.buttons {
        // Ảnh game và đầu ngăn đã vẽ sẵn, không tô nền nút đè lên.
        if matches!(action, Action::FoldHub | Action::FoldOutside | Action::PickGame) {
            continue;
        }
        let (bg, fg) = match action {
            Action::Add => (theme::get(C::NutThemTaiKhoan), theme::get(C::ChuNutThemTaiKhoan)),
            Action::Launch(_) | Action::Join(_) => (theme::get(C::NutMo), theme::get(C::ChuNutMo)),
            Action::Login => (theme::get(C::NutPhu), theme::get(C::ChuNutDangNhapLai)),
            Action::Disabled => (mix(theme::get(C::NutPhu), theme::get(C::TheTaiKhoan), 45), c_muted()),
            _ => (theme::get(C::NutPhu), theme::get(C::ChuNutPhu)),
        };
        let bg = match action {
            Action::Disabled => bg,
            _ => ui::state(hwnd, r, bg),
        };
        round_box(hdc, r, px(ui::BUTTON), bg, bg);
        match action {
            Action::Fps(id) => draw_text_at(hdc, &fps_label(lag::profile(*id)), *r, fg, false, center),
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
    draw_text_at(hdc, usage, at, c_muted(), false, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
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
                None => roblox_watch::seen(pid).is_some_and(|s| s.uid == account.id),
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
        .map(|(i, s)| Item::new(300 + i, format!("Theo {} · {}", single::mask(&s.1), s.2.game)))
        .collect();
    if joins.is_empty() {
        joins.push(Item::new(299, labels::t("/menu/chua_ai")));
    }
    let mut hours: Vec<Item> = [1, 2, 4]
        .iter()
        .map(|&h| Item::new(400 + h, labels::t("/menu/sau_gio").replace("{}", &h.to_string())))
        .collect();
    if extra::timer_on() {
        hours.push(Item { separated: true, ..Item::new(400, labels::t("/menu/tat_hen")) });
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
            let mut who = v.users.iter().take(2).map(|u| single::mask(u)).collect::<Vec<_>>().join(", ");
            if v.users.len() > 2 {
                who += &format!(" +{}", v.users.len() - 2);
            }
            if !who.is_empty() {
                who += " · ";
            }
            let game = games::with_sea(&v.game, &v.place);
            Item::new(500 + i, format!("{who}{game} #{short} · {}", ago(now.saturating_sub(v.seen))))
        })
        .collect();
    if recent.is_empty() {
        recent.push(Item::new(599, labels::t("/menu/chua_co_server")));
    }
    // Thứ tự, tên và vạch ngăn lấy từ ui.json; mã số và menu con gắn theo "ma".
    let mut items: Vec<Item> = labels::list("/menu_them")
        .iter()
        .filter_map(|entry| {
            let (id, sub) = match labels::field(entry, "ma") {
                "cookie" => (1, Vec::new()),
                "cai_dat" => (2, Vec::new()),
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
            Some(Item { separated, sub, checked, ..Item::new(id, labels::field(entry, "ten")) })
        })
        .collect();
    for (i, set) in sets.iter().enumerate() {
        items.push(Item::new(100 + i, labels::t("/menu/mo_bo").replace("{}", &set.name)));
    }
    if !sets.is_empty() {
        let remove = sets.iter().enumerate().map(|(i, s)| Item::new(200 + i, format!("{}: {}", labels::t("/sidebar/xoa"), s.name)));
        items.push(Item { sub: remove.collect(), ..Item::new(4, labels::t("/menu/xoa_bo")) });
    }
    let picked = drop_from(|a| matches!(a, Action::More), items);
    match picked {
        Some(1) => match accounts::add_from_clipboard(main) {
            Ok(()) => status("Đang kiểm tra cookie vừa dán…".into()),
            Err(e) => status(e),
        },
        Some(2) => settings::open(main),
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
        .map(|(i, f)| Item { checked: f.place == place, ..Item::new(100 + i, f.name.clone()) })
        .collect();
    if !place.is_empty() && !list.iter().any(|f| f.place == place) {
        items.push(Item { separated: !list.is_empty(), ..Item::new(1, labels::t("/menu/them_yeu_thich")) });
    }
    if !list.is_empty() {
        let remove = list.iter().enumerate().map(|(i, f)| Item::new(200 + i, f.name.clone())).collect();
        items.push(Item { separated: true, sub: remove, ..Item::new(2, labels::t("/menu/bo_yeu_thich")) });
    }
    if items.is_empty() {
        items.push(Item::new(3, labels::t("/menu/chua_co_game")));
    }
    match drop_from(|a| matches!(a, Action::PickGame), items) {
        Some(1) => {
            let game = GAME.with(|g| g.borrow().clone());
            let loaded = game.place == place
                && !matches!(game.name.as_str(), "" | "Đang tải…" | "Không tải được tên game");
            let name = if loaded { game.name } else { format!("Game {place}") };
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
    rect(card.right - px(104.0), card.top + px(33.0), px(96.0), px(26.0))
}

fn fps_label(p: lag::Profile) -> String {
    let fps = match p.fps {
        0 => "FPS".to_string(),
        9999 => "Max FPS".to_string(),
        n => format!("{n} FPS"),
    };
    if p.low { format!("{fps} · thấp") } else { format!("{fps} ▾") }
}

/// Bảng FPS của một thẻ. Mã mục: 1 = đồ họa thấp, 100.. = mức FPS.
fn fps_menu(id: u64) {
    use dropdown::Item;
    let now = lag::profile(id);
    let mut items: Vec<Item> = lag::FPS_CHOICES
        .iter()
        .enumerate()
        .map(|(i, &fps)| Item { checked: fps == now.fps, ..Item::new(100 + i, fps_name(fps)) })
        .collect();
    items.push(Item { separated: true, checked: now.low, ..Item::new(1, labels::t("/menu/do_hoa_thap")) });
    let view = panel();
    let Some(button) = build(view).buttons.iter().find(|b| matches!(b.1, Action::Fps(x) if x == id)).map(|b| b.0) else {
        return;
    };
    let new = match dropdown::show(view, button, button, items) {
        Some(1) => lag::Profile { low: !now.low, ..now },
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
        accounts::list().iter().any(|a| a.id == id && open.contains(&a.name))
    };
    if running && new != now {
        unsafe {
            msgbox::show(
                wm::GetAncestor(view, wm::GA_ROOT),
                w!("Cửa sổ đang chạy vẫn giữ FPS và đồ họa cũ, vì Roblox chỉ đọc lúc khởi động.\n\nHãy đóng cửa sổ đó rồi mở lại."),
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
    let mut items = vec![Item { checked: now.is_empty(), ..Item::new(1, labels::t("/menu/tat_ca_tk")) }];
    for (i, g) in all.iter().enumerate() {
        items.push(Item { checked: *g == now, ..Item::new(2 + i, g.clone()) });
    }
    for (i, a) in list.iter().enumerate() {
        let text = labels::t("/menu/dat_nhom").replace("{}", &single::mask(&a.name));
        let sub = group_items(&note_of(a.id).group, &all, 10_000 + i * 1000);
        items.push(Item { separated: i == 0, sub, ..Item::new(1000 + i, text) });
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
        .map(|(i, g)| Item { checked: g == now, ..Item::new(base + 10 + i, g.clone()) })
        .collect();
    items.push(Item { separated: !all.is_empty(), ..Item::new(base + 1, labels::t("/menu/nhom_moi")) });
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
    if private.split_once(':').is_some_and(|(p, _)| p == playing.place) {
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
    !PROFILES.with(|p| {
        p.borrow()
            .get(&id)
            .is_some_and(|p| p.expired || p.blocked)
    })
}

fn run(action: Action) {
    let main = unsafe { wm::GetParent(panel()) }.unwrap_or_default();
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
            if matches!(action, Action::FoldHub) { a = !a } else { b = !b }
            FOLD.set((a, b));
            SCROLL.set(0);
            repaint();
        }
        Action::Kill(pid) => {
            let answer = unsafe {
                msgbox::show(main, w!("Đóng cửa sổ Roblox này? Game chưa lưu sẽ mất."), w!("Roblox Hub"), wm::MB_YESNO | wm::MB_ICONQUESTION)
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
                start_accounts_at(vec![a], Some(target));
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
            let names: Vec<String> = visible().into_iter().map(|a| a.name).collect();
            let answer = unsafe {
                msgbox::show(
                    main,
                    w!("Đóng Roblox của các tài khoản đang hiện trong bảng? Game chưa lưu sẽ mất."),
                    w!("Roblox Hub"),
                    wm::MB_YESNO | wm::MB_ICONQUESTION,
                )
            };
            if answer == wm::IDYES {
                // Bỏ cả những acc còn đang chờ tới lượt mở.
                lag::cancel(Some(&names));
                status(format!("Đã đóng {} cửa sổ Roblox", close_accounts(&names)));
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
    ui::track(hwnd, msg, lp, |p| {
        build(hwnd).buttons.iter().position(|(r, _, _)| ui::inside(r, p))
    });
    unsafe {
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_PAINT => {
                ui::buffered(hwnd, |hdc, rc| draw(hdc, hwnd, rc));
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
                    SEARCH.with(|s| *s.borrow_mut() = String::from_utf16_lossy(&buf[..n.max(0) as usize]));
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
                if hit(hwnd, lp).is_none()
                    && let Some(id) = card_at(hwnd, p)
                {
                    PULL.set(Some((id, p.x, p.y, false, id)));
                    km::SetCapture(hwnd);
                }
                LRESULT(0)
            }
            wm::WM_MOUSEMOVE => {
                if let Some((id, x, y, far, over)) = PULL.get() {
                    let p = POINT {
                        x: (lp.0 & 0xFFFF) as i16 as i32,
                        y: (lp.0 >> 16 & 0xFFFF) as i16 as i32,
                    };
                    let limit = (6.0 * scale_of(hwnd)) as i32;
                    let far = far || (p.x - x).abs() > limit || (p.y - y).abs() > limit;
                    let next = card_at(hwnd, p).unwrap_or(over);
                    PULL.set(Some((id, x, y, far, next)));
                    if far {
                        repaint();
                    }
                }
                LRESULT(0)
            }
            wm::WM_CAPTURECHANGED => {
                if PULL.take().is_some() {
                    repaint();
                }
                LRESULT(0)
            }
            wm::WM_LBUTTONUP => {
                // Lấy trạng thái kéo trước: ReleaseCapture gửi ngay WM_CAPTURECHANGED.
                if let Some((from, _, _, far, over)) = PULL.take() {
                    let _ = km::ReleaseCapture();
                    if far {
                        drop_card(from, over);
                        repaint();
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
                if hit(hwnd, packed).is_some() {
                    set_hand_cursor();
                    LRESULT(1)
                } else {
                    wm::DefWindowProcW(hwnd, msg, wp, lp)
                }
            }
            wm::WM_MOUSEWHEEL => {
                let delta = ((wp.0 >> 16) as u16 as i16) as i32;
                let mut rc = RECT::default();
                let _ = wm::GetClientRect(hwnd, &mut rc);
                let layout = build(hwnd);
                let max = (layout.content - (rc.bottom - layout.list_top)).max(0);
                SCROLL.set((SCROLL.get() - delta / 2).clamp(0, max));
                repaint();
                LRESULT(0)
            }
            wm::WM_TIMER => {
                perf::tick();
                remote::tick();
                extra::tick(wm::GetParent(hwnd).unwrap_or_default());
                if OPEN.get() {
                    repaint();
                }
                check_game();
                check_job();
                check_running();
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
