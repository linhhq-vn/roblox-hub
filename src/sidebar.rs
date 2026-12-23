//! Thanh bên phải: game đang chọn và danh sách tài khoản. Bật/tắt bằng nút "Tài khoản".

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::Graphics::GdiPlus as gp;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging as wm;
use windows::core::{PCWSTR, w};

use super::*;

const WIDTH_PAD: f32 = 14.0;
const CARD_H: f32 = 96.0;

#[derive(Clone, Copy)]
enum Action {
    Close,
    Add,
    OpenAll,
    Launch(u64),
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
            wm::WS_CHILD,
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
    list.sort_by_cached_key(|a| {
        let g = note_of(a.id).group;
        (g.is_empty(), g)
    });
    list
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
    let pad = px(WIDTH_PAD);
    let inner = rc.right - 2 * pad;
    let mut buttons = vec![(
        rect(rc.right - pad - px(28.0), px(10.0), px(28.0), px(28.0)),
        Action::Close,
        "✕",
    )];
    let game = rect(pad, px(48.0), inner, px(68.0));
    let y = game.bottom + px(10.0);
    let half = (inner - px(8.0)) / 2;
    buttons.push((
        rect(pad, y, half, px(34.0)),
        Action::Add,
        "+ Thêm tài khoản",
    ));
    buttons.push((
        rect(pad + half + px(8.0), y, half, px(34.0)),
        Action::OpenRoblox,
        "Mở Roblox",
    ));
    // Hàng hai: ba nút hay dùng và "⋯" cho phần còn lại.
    let all = GROUP.with(|g| g.borrow().is_empty());
    let more = px(34.0);
    let third = (inner - more - px(18.0)) / 3;
    let row = [
        (Action::OpenAll, if all { "Mở tất cả" } else { "Mở nhóm" }),
        (Action::CloseAll, if all { "Đóng tất cả" } else { "Đóng nhóm" }),
        (Action::PickGroup, "Nhóm ▾"),
    ];
    for (i, (action, label)) in row.into_iter().enumerate() {
        let x = pad + i as i32 * (third + px(6.0));
        buttons.push((rect(x, y + px(40.0), third, px(28.0)), action, label));
    }
    buttons.push((
        rect(rc.right - pad - more, y + px(40.0), more, px(28.0)),
        Action::More,
        "⋯",
    ));
    let list_top = y + px(82.0);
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
    head(&mut at, fold_hub, "Tài khoản trong hub", list.len(), Action::FoldHub, &mut buttons);
    if fold_hub {
        list.clear();
    }
    for a in list {
        let top = at;
        at += px(CARD_H + 8.0);
        let card = rect(pad, top, inner, px(CARD_H));
        let profile = PROFILES.with(|p| p.borrow().get(&a.id).cloned().unwrap_or_default());
        // Thẻ cuộn khuất dưới các nút phía trên thì không bấm được.
        if top + px(20.0) >= list_top {
            let delete = rect(card.right - px(52.0), top + px(64.0), px(44.0), px(26.0));
            let by = top + px(64.0);
            let x = card.left + px(68.0);
            if profile.expired {
                buttons.push((rect(x, by, px(48.0), px(26.0)), Action::Disabled, "Mở"));
                buttons.push((
                    rect(x + px(52.0), by, px(108.0), px(26.0)),
                    Action::Login,
                    "Đăng nhập lại",
                ));
            } else if RUNNING.with(|r| r.borrow().contains(&a.name)) {
                buttons.push((rect(x, by, px(84.0), px(26.0)), Action::Disabled, "Đang mở"));
            } else {
                buttons.push((rect(x, by, px(60.0), px(26.0)), Action::Launch(a.id), "Mở"));
            }
            let edit = rect(card.right - px(100.0), by, px(44.0), px(26.0));
            buttons.push((edit, Action::Edit(a.id), "Sửa"));
            buttons.push((delete, Action::Delete(a.id), "Xóa"));
        }
        cards.push((card, a, profile));
    }
    let mut pids = outside_pids();
    head(&mut at, fold_out, "Mở bằng Roblox", pids.len(), Action::FoldOutside, &mut buttons);
    if fold_out {
        pids.clear();
    }
    let mut outside = Vec::new();
    for pid in pids {
        let card = rect(pad, at, inner, px(CARD_H));
        if at + px(20.0) >= list_top {
            buttons.push((rect(card.right - px(58.0), at + px(64.0), px(50.0), px(26.0)), Action::Kill(pid), "Đóng"));
        }
        outside.push((card, pid));
        at += px(CARD_H + 8.0);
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

fn draw_image(hdc: gdi::HDC, path: Option<&Path>, r: RECT, round: bool) {
    round_box(
        hdc,
        &r,
        if round { r.right - r.left } else { 8 },
        c_btn(),
        c_soft(),
    );
    let Some(path) = path else {
        return;
    };
    let file = wide_z(&path.to_string_lossy());
    unsafe {
        let mut image: *mut gp::GpImage = std::ptr::null_mut();
        if gp::GdipLoadImageFromFile(PCWSTR(file.as_ptr()), &mut image).0 != 0 || image.is_null() {
            return;
        }
        let saved = gdi::SaveDC(hdc);
        if round {
            let region = gdi::CreateEllipticRgn(r.left, r.top, r.right, r.bottom);
            gdi::SelectClipRgn(hdc, region);
            let _ = gdi::DeleteObject(region);
        }
        let mut graphics: *mut gp::GpGraphics = std::ptr::null_mut();
        if gp::GdipCreateFromHDC(hdc, &mut graphics).0 == 0 {
            gp::GdipDrawImageRectI(
                graphics,
                image,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
            );
            gp::GdipDeleteGraphics(graphics);
        }
        let _ = gdi::RestoreDC(hdc, saved);
        gp::GdipDisposeImage(image);
    }
}

fn draw(hdc: gdi::HDC, hwnd: HWND, rc: RECT) {
    let layout = build(hwnd);
    let s = layout.s;
    let px = |v: f32| (v * s) as i32;
    let left = DT_LEFT | DT_VCENTER | DT_SINGLELINE | gdi::DT_END_ELLIPSIS;
    let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    unsafe {
        fill(hdc, &rc, c_panel());
    }

    for (card, account, profile) in &layout.cards {
        round_box(hdc, card, px(10.0), c_bg(), c_soft());
        let avatar = rect(
            card.left + px(10.0),
            card.top + px(12.0),
            px(48.0),
            px(48.0),
        );
        let picture = profile.avatar.as_deref().filter(|_| !single::anon());
        draw_image(hdc, picture, avatar, true);
        let name = rect(
            card.left + px(68.0),
            card.top + px(8.0),
            card.right - card.left - px(214.0),
            px(22.0),
        );
        draw_text_at(hdc, &single::mask(&account.name), name, c_text(), true, left);
        if let Some(usage) = usage_of(&account.name) {
            let at = RECT {
                left: card.right - px(140.0),
                right: card.right - px(8.0),
                ..name
            };
            perf::ram_icon(hdc, at.left - px(20.0), (at.top + at.bottom) / 2, s);
            draw_text_at(hdc, &usage, at, c_muted(), false, left);
        }
        let line = |y: f32| {
            rect(
                card.left + px(68.0),
                card.top + px(y),
                card.right - card.left - px(76.0),
                px(18.0),
            )
        };
        let (state, bad) = state_of(account, profile);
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
        round_box(hdc, &card, px(10.0), c_bg(), c_soft());
        let seen = roblox_watch::seen(pid).unwrap_or_default();
        let avatar = rect(card.left + px(10.0), card.top + px(12.0), px(48.0), px(48.0));
        draw_image(hdc, seen.avatar.as_deref().filter(|_| !single::anon()), avatar, true);
        let line = |y: f32| rect(card.left + px(68.0), card.top + px(y), card.right - card.left - px(132.0), px(18.0));
        let name = if seen.name.is_empty() { format!("Roblox • PID {pid}") } else { single::mask(&seen.name) };
        draw_text_at(hdc, &name, line(10.0), c_text(), true, left);
        let game = match seen.game {
            Some(game) => format!("Đang chơi: {game}"),
            None => "Chưa vào game".into(),
        };
        draw_text_at(hdc, &game, line(32.0), c_muted(), false, left);
        let slot = with_state_ref(|st| {
            st.embedded.iter().find(|e| {
                let mut p = 0;
                unsafe { wm::GetWindowThreadProcessId(hwnd_of(e.hwnd), Some(&mut p)) };
                p == pid
            }).map(|e| e.slot)
        })
        .flatten();
        let mut info = slot.map_or_else(String::new, |s| format!("Slot {:02}   ", s + 1));
        info += &perf::usage(pid).unwrap_or_default();
        draw_text_at(hdc, &info, line(54.0), c_muted(), false, left);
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
            c_panel(),
        );
        fill(hdc, &RECT { right: 1, ..rc }, c_border());
    }
    let pad = px(WIDTH_PAD);
    let group = GROUP.with(|g| g.borrow().clone());
    let heading = if group.is_empty() {
        "Tài khoản".to_string()
    } else {
        format!("Nhóm: {group}")
    };
    draw_text_at(
        hdc,
        &heading,
        rect(pad, px(10.0), px(200.0), px(28.0)),
        c_text(),
        true,
        left,
    );

    let g = layout.game;
    round_box(hdc, &g, px(10.0), c_bg(), c_soft());
    let game = GAME.with(|x| x.borrow().clone());
    let icon = rect(g.left + px(10.0), g.top + px(10.0), px(48.0), px(48.0));
    draw_image(hdc, game.icon.as_deref(), icon, false);
    let text_w = g.right - g.left - px(78.0);
    let (title, sub) = if game.place.is_empty() {
        (
            "Chưa chọn game".to_string(),
            "Nhập ID ở thanh trên".to_string(),
        )
    } else {
        (game.name.clone(), format!("ID {}", game.place))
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

    for (r, action, label) in &layout.buttons {
        if matches!(action, Action::FoldHub | Action::FoldOutside) {
            continue;
        }
        let (bg, fg) = match action {
            Action::Add | Action::Launch(_) => (c_accent(), c_on_accent()),
            Action::Login => (c_btn(), c_red()),
            Action::Disabled => (c_btn(), c_muted()),
            _ => (c_btn(), c_text()),
        };
        round_box(hdc, r, px(8.0), bg, bg);
        draw_text_at(hdc, label, *r, fg, false, center);
    }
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

fn usage_of(name: &str) -> Option<String> {
    ACCOUNT_PIDS.with(|m| {
        m.borrow()
            .iter()
            .filter(|(_, n)| n.as_str() == name)
            .find_map(|(pid, _)| perf::usage(*pid))
    })
}

/// Menu "⋯": các việc ít dùng.
fn more_menu(main: HWND) {
    let picked = unsafe {
        let Ok(menu) = wm::CreatePopupMenu() else {
            return;
        };
        let _ = wm::AppendMenuW(menu, wm::MF_STRING, 1, w!("Dán cookie từ clipboard"));
        let _ = wm::AppendMenuW(menu, wm::MF_STRING, 2, w!("Cài đặt…"));
        let mut at = POINT::default();
        let _ = wm::GetCursorPos(&mut at);
        let _ = wm::SetForegroundWindow(main);
        let picked = wm::TrackPopupMenu(menu, wm::TPM_RETURNCMD, at.x, at.y, 0, main, None).0;
        let _ = wm::DestroyMenu(menu);
        picked
    };
    match picked {
        1 => match accounts::add_from_clipboard(main) {
            Ok(()) => status("Đang kiểm tra cookie vừa dán…".into()),
            Err(e) => status(e),
        },
        2 => settings::open(main),
        _ => {}
    }
}

/// Bảng chọn: lọc theo nhóm, hoặc đặt nhóm cho một tài khoản.
fn pick_group(main: HWND) {
    let all = groups();
    let list = LIST.with(|l| l.borrow().clone());
    let now = GROUP.with(|g| g.borrow().clone());
    let picked = unsafe {
        let Ok(menu) = wm::CreatePopupMenu() else {
            return;
        };
        let item = |id: usize, text: &str, checked: bool| {
            let text = wide_z(text);
            let flags = if checked { wm::MF_CHECKED } else { wm::MF_STRING };
            let _ = wm::AppendMenuW(menu, flags, id, PCWSTR(text.as_ptr()));
        };
        item(1, "Tất cả tài khoản", now.is_empty());
        for (i, g) in all.iter().enumerate() {
            item(2 + i, g, *g == now);
        }
        let _ = wm::AppendMenuW(menu, wm::MF_SEPARATOR, 0, PCWSTR::null());
        for (i, a) in list.iter().enumerate() {
            item(1000 + i, &format!("Đặt nhóm cho {}…", single::mask(&a.name)), false);
        }
        let mut at = POINT::default();
        let _ = wm::GetCursorPos(&mut at);
        let _ = wm::SetForegroundWindow(main);
        let picked = wm::TrackPopupMenu(menu, wm::TPM_RETURNCMD, at.x, at.y, 0, main, None).0;
        let _ = wm::DestroyMenu(menu);
        picked as usize
    };
    if picked >= 1000 {
        if let Some(a) = list.get(picked - 1000) {
            notes::edit(main, a.id, &a.name);
        }
    } else if picked > 0 {
        let group = picked.checked_sub(2).and_then(|i| all.get(i)).cloned();
        GROUP.with(|g| *g.borrow_mut() = group.unwrap_or_default());
        SCROLL.set(0);
        repaint();
    }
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
                wm::MessageBoxW(main, w!("Đóng cửa sổ Roblox này? Game chưa lưu sẽ mất."), w!("Roblox Hub"), wm::MB_YESNO | wm::MB_ICONQUESTION)
            };
            // Chỉ đóng khi PID vẫn là Roblox.
            if answer == wm::IDYES && outside_pids().contains(&pid) && close_pid(pid) {
                vm_reset();
                status("Đã đóng 1 cửa sổ Roblox".into());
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
        Action::CloseAll => {
            let names: Vec<String> = visible().into_iter().map(|a| a.name).collect();
            let answer = unsafe {
                wm::MessageBoxW(
                    main,
                    w!("Đóng Roblox của các tài khoản đang hiện trong bảng? Game chưa lưu sẽ mất."),
                    w!("Roblox Hub"),
                    wm::MB_YESNO | wm::MB_ICONQUESTION,
                )
            };
            if answer == wm::IDYES {
                status(format!("Đã đóng {} cửa sổ Roblox", close_accounts(&names)));
            }
        }
        Action::Delete(id) => {
            let Some(a) = find(id) else {
                return;
            };
            let text = wide_z(&format!("Xóa tài khoản {} khỏi hub?", a.name));
            let answer = unsafe {
                wm::MessageBoxW(
                    main,
                    PCWSTR(text.as_ptr()),
                    w!("Roblox Hub"),
                    wm::MB_YESNO | wm::MB_ICONQUESTION,
                )
            };
            if answer == wm::IDYES {
                match accounts::remove(id) {
                    Ok(()) => {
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
    unsafe {
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_PAINT => {
                let mut ps = gdi::PAINTSTRUCT::default();
                let hdc = gdi::BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = wm::GetClientRect(hwnd, &mut rc);
                // Vẽ ra bộ đệm trước cho khỏi nháy.
                let memory = gdi::CreateCompatibleDC(hdc);
                let bitmap = gdi::CreateCompatibleBitmap(hdc, rc.right.max(1), rc.bottom.max(1));
                let old = gdi::SelectObject(memory, bitmap);
                draw(memory, hwnd, rc);
                let _ = gdi::BitBlt(hdc, 0, 0, rc.right, rc.bottom, memory, 0, 0, gdi::SRCCOPY);
                gdi::SelectObject(memory, old);
                let _ = gdi::DeleteObject(bitmap);
                let _ = gdi::DeleteDC(memory);
                let _ = gdi::EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            wm::WM_LBUTTONUP => {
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
                if OPEN.get() {
                    repaint();
                }
                check_game();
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
