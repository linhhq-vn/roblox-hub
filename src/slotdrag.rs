//! Kéo ô Roblox bằng thanh tiêu đề, cùng kiểu với kéo thẻ tài khoản.
//!
//! Lúc nhấc ô: vẽ sẵn ảnh từng ô và phủ một tấm lên lưới. Trong lúc kéo chỉ xê dịch ảnh và
//! hình thu nhỏ DWM trên tấm phủ, cửa sổ thật chỉ dời một lần khi thả.

use std::cell::{Cell, RefCell};
use std::time::Instant;

use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_NORMAL};
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;

use super::*;

pub const TIMER: usize = 7;
/// Cỡ của khối đang cầm so với ô thật.
const ZOOM_HELD: f32 = 0.93;

/// Một vị trí trong lưới, toạ độ theo tấm phủ.
struct Cellbox {
    slot: usize,
    rect: RECT,
}

struct Item {
    /// Cửa sổ Roblox trong ô (0 = ô trống).
    game: isize,
    image: gdi::HBITMAP,
    thumb: isize,
    /// Chỗ hình game nằm trong ô, tính từ góc trên trái của ô.
    view: RECT,
    /// Góc trên trái đang hiện (để trượt mượt).
    at: (f32, f32),
}

struct Drag {
    overlay: isize,
    ghost: isize,
    origin: POINT,
    cells: Vec<Cellbox>,
    /// Nội dung ban đầu của từng vị trí, cùng thứ tự với `cells`.
    items: Vec<Item>,
    from: usize,
    to: usize,
    grab: POINT,
    last: Instant,
}

thread_local! {
    /// Đã nhấn vào thanh tiêu đề: (ô, điểm nhấn trên màn hình).
    static PRESS: Cell<Option<(isize, i32, i32)>> = const { Cell::new(None) };
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
}

/// Đang nhấn giữ thanh tiêu đề hoặc đang kéo ô.
pub fn active() -> bool {
    PRESS.get().is_some()
}

/// Gọi khi nhấn chuột vào phần trống của thanh tiêu đề.
pub fn press(slot: HWND) {
    if panes::maxed() != 0 {
        return;
    }
    let mut p = POINT::default();
    unsafe {
        let _ = wm::GetCursorPos(&mut p);
        PRESS.set(Some((slot.0 as isize, p.x, p.y)));
        km::SetCapture(slot);
        wm::SetTimer(slot, TIMER, 15, None);
    }
}

/// Gọi từ WM_MOUSEMOVE, WM_LBUTTONUP và bộ hẹn giờ của ô đang bị nhấn.
/// Tự đọc chuột nên vẫn chạy khi hub không ở foreground.
pub fn step(released: bool) {
    let Some((raw, x, y)) = PRESS.get() else {
        return;
    };
    let slot = hwnd_of(raw);
    let mut p = POINT::default();
    unsafe {
        let _ = wm::GetCursorPos(&mut p);
    }
    let escape = unsafe { km::GetAsyncKeyState(km::VK_ESCAPE.0 as i32) } < 0;
    let gone = hub_hidden(hwnd_of(VM_MAIN.get()));
    if escape || gone {
        end(false);
        return;
    }
    if DRAG.with(|d| d.borrow().is_none()) {
        if released || !any_button_down() {
            end(false);
            return;
        }
        let limit = (6.0 * scale_of(slot)) as i32;
        if (p.x - x).abs() <= limit && (p.y - y).abs() <= limit {
            return;
        }
        if !lift(slot, POINT { x, y }) {
            end(false);
            return;
        }
    }
    frame(p);
    if released || !any_button_down() {
        end(true);
        return;
    }
    unsafe {
        if let Ok(c) = wm::LoadCursorW(None, wm::IDC_SIZEALL) {
            wm::SetCursor(c);
        }
    }
}

/// Lớp cửa sổ cho tấm phủ và khối đang cầm.
fn popup(main: HWND, ex: wm::WINDOW_EX_STYLE, r: RECT) -> Option<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = wm::WNDCLASSEXW {
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            lpszClassName: w!("RobloxHubSlotDrag"),
            ..Default::default()
        };
        wm::RegisterClassExW(&class);
        wm::CreateWindowExW(
            wm::WS_EX_TOOLWINDOW | wm::WS_EX_NOACTIVATE | wm::WS_EX_TOPMOST | ex,
            w!("RobloxHubSlotDrag"),
            PCWSTR::null(),
            wm::WS_POPUP,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            main,
            None,
            instance,
            None,
        )
        .ok()
    }
}

/// Ảnh của cả ô (thanh tiêu đề, viền, trang trí).
/// `at` là khung ô và `game` là vùng game đang hiện, cùng tính theo màn hình.
fn picture(slot: HWND, at: RECT, game: Option<RECT>) -> gdi::HBITMAP {
    let (w, h) = (at.right - at.left, at.bottom - at.top);
    unsafe {
        let screen = gdi::GetDC(None);
        let memory = gdi::CreateCompatibleDC(screen);
        let bmp = gdi::CreateCompatibleBitmap(screen, w.max(1), h.max(1));
        let old = gdi::SelectObject(memory, bmp);
        paint_slot(slot, memory, RECT { left: 0, top: 0, right: w, bottom: h });
        // Hình góc của ô có game là cửa sổ riêng, nằm dưới tấm phủ: phải vẽ vào ảnh.
        if let Some(game) = game {
            decor::draw_game_corners(memory, at, game, scale_of(slot));
        }
        gdi::SelectObject(memory, old);
        let _ = gdi::DeleteDC(memory);
        gdi::ReleaseDC(None, screen);
        bmp
    }
}

fn show_thumb(thumb: isize, at: RECT) {
    if thumb == 0 {
        return;
    }
    let props = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY | DWM_TNP_OPACITY,
        rcDestination: at,
        rcSource: RECT::default(),
        opacity: 255,
        fVisible: BOOL(1),
        fSourceClientAreaOnly: BOOL(1),
    };
    unsafe {
        let _ = DwmUpdateThumbnailProperties(thumb, &props);
    }
}

fn moved(r: RECT, x: i32, y: i32) -> RECT {
    RECT { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y }
}

/// Nhấc ô lên. false = không kéo được.
fn lift(source: HWND, down: POINT) -> bool {
    let idx = unsafe { GetWindowLongPtrW(source, GWLP_USERDATA) } as usize;
    // Bỏ lựa chọn ↻ đang chờ để ảnh các ô không sáng viền.
    SWAP_FROM.set(0);
    // (chỉ số ô, cửa sổ ô, khung trên màn hình, cửa sổ game, vùng game đang hiện)
    let Some((main, found)) = with_state_ref(|st| {
        let found: Vec<(usize, HWND, RECT, isize, Option<RECT>)> = st
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, &h)| {
                let mut r = RECT::default();
                unsafe {
                    if !wm::IsWindowVisible(h).as_bool() || wm::GetWindowRect(h, &mut r).is_err() {
                        return None;
                    }
                }
                let e = st.embedded.iter().find(|e| e.slot == i);
                Some((i, h, r, e.map_or(0, |e| e.hwnd), e.and_then(|e| display_rect(st, e))))
            })
            .collect();
        (st.main, found)
    }) else {
        return false;
    };
    let Some(from) = found.iter().position(|f| f.0 == idx && f.3 != 0) else {
        return false;
    };
    let mut area = found[0].2;
    for f in &found {
        area.left = area.left.min(f.2.left);
        area.top = area.top.min(f.2.top);
        area.right = area.right.max(f.2.right);
        area.bottom = area.bottom.max(f.2.bottom);
    }
    let origin = POINT { x: area.left, y: area.top };
    let Some(overlay) = popup(main, wm::WINDOW_EX_STYLE(0), area) else {
        return false;
    };
    let grab = POINT { x: down.x - found[from].2.left, y: down.y - found[from].2.top };
    let held = found[from].2;
    let (gw, gh) = (
        ((held.right - held.left) as f32 * ZOOM_HELD) as i32,
        ((held.bottom - held.top) as f32 * ZOOM_HELD) as i32,
    );
    let ghost_at = RECT { left: held.left, top: held.top, right: held.left + gw, bottom: held.top + gh };
    let Some(ghost) = popup(main, wm::WS_EX_LAYERED | wm::WS_EX_TRANSPARENT, ghost_at) else {
        unsafe {
            let _ = wm::DestroyWindow(overlay);
        }
        return false;
    };
    let mut cells = Vec::new();
    let mut items = Vec::new();
    for (i, &(slot, h, r, game, view)) in found.iter().enumerate() {
        let local = moved(r, -origin.x, -origin.y);
        let image = picture(h, r, view);
        let view = view.map_or(RECT::default(), |v| moved(v, -r.left, -r.top));
        let target = if i == from { ghost } else { overlay };
        // Kiểu nhúng cửa sổ con không tạo được hình thu nhỏ: ô đó chỉ hiện khung.
        let thumb = if game != 0 {
            unsafe { DwmRegisterThumbnail(target, hwnd_of(game)) }.unwrap_or(0)
        } else {
            0
        };
        if i == from {
            let z = |v: i32| (v as f32 * ZOOM_HELD) as i32;
            show_thumb(thumb, RECT { left: z(view.left), top: z(view.top), right: z(view.right), bottom: z(view.bottom) });
        } else {
            show_thumb(thumb, moved(view, local.left, local.top));
        }
        cells.push(Cellbox { slot, rect: local });
        items.push(Item { game, image, thumb, view, at: (local.left as f32, local.top as f32) });
    }
    DRAG.with(|d| {
        *d.borrow_mut() = Some(Drag {
            overlay: overlay.0 as isize,
            ghost: ghost.0 as isize,
            origin,
            cells,
            items,
            from,
            to: from,
            grab,
            last: Instant::now(),
        })
    });
    unsafe {
        let round = (ui::CARD * scale_of(source)) as i32;
        // Windows giữ luôn vùng này, không tự xóa.
        gdi::SetWindowRgn(ghost, gdi::CreateRoundRectRgn(0, 0, gw + 1, gh + 1, round, round), false);
        let _ = wm::SetLayeredWindowAttributes(ghost, COLORREF(0), 235, wm::LWA_ALPHA);
        let _ = wm::ShowWindow(overlay, wm::SW_SHOWNOACTIVATE);
        let _ = gdi::UpdateWindow(overlay);
        let _ = wm::ShowWindow(ghost, wm::SW_SHOWNOACTIVATE);
        let _ = gdi::UpdateWindow(ghost);
        // Roblox ăn CPU: ưu tiên luồng giao diện trong lúc kéo.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    true
}

/// Thứ tự mới khi kéo vị trí `from` tới `to`: phần tử thứ i là nội dung sẽ nằm ở vị trí i.
/// Đích là ô trống thì chỉ chuyển sang đó; có game thì các ô ở giữa dồn lại nhường chỗ.
fn order(filled: &[bool], from: usize, to: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (0..filled.len()).collect();
    if filled[to] {
        let item = v.remove(from);
        v.insert(to, item);
    } else {
        v.swap(from, to);
    }
    v
}

impl Drag {
    fn order(&self) -> Vec<usize> {
        let filled: Vec<bool> = self.items.iter().map(|i| i.game != 0).collect();
        order(&filled, self.from, self.to)
    }
}

/// Ô bị `held` đè lên nhiều diện tích nhất; `None` nếu không đè ô nào.
fn most_covered(cells: impl Iterator<Item = RECT>, held: RECT) -> Option<usize> {
    let overlap = |c: RECT| {
        let w = (c.right.min(held.right) - c.left.max(held.left)).max(0) as i64;
        let h = (c.bottom.min(held.bottom) - c.top.max(held.top)).max(0) as i64;
        w * h
    };
    cells
        .map(overlap)
        .enumerate()
        .max_by_key(|&(_, area)| area)
        .filter(|&(_, area)| area > 0)
        .map(|(i, _)| i)
}

/// Một khung hình: dời khối đang cầm, đổi chỗ trống và cho các ô khác trượt tới.
fn frame(p: POINT) {
    let mut redraw = None;
    DRAG.with(|d| {
        let mut d = d.borrow_mut();
        let Some(d) = d.as_mut() else { return };
        unsafe {
            let _ = wm::SetWindowPos(
                hwnd_of(d.ghost),
                HWND::default(),
                p.x - (d.grab.x as f32 * ZOOM_HELD) as i32,
                p.y - (d.grab.y as f32 * ZOOM_HELD) as i32,
                0,
                0,
                wm::SWP_NOSIZE | wm::SWP_NOZORDER | wm::SWP_NOACTIVATE,
            );
        }
        // Ô nào bị khối đang cầm che nhiều nhất thì ô đó nhường chỗ (không tính theo đầu chuột).
        let source = d.cells[d.from].rect;
        let left = p.x - (d.grab.x as f32 * ZOOM_HELD) as i32 - d.origin.x;
        let top = p.y - (d.grab.y as f32 * ZOOM_HELD) as i32 - d.origin.y;
        let held = RECT {
            left,
            top,
            right: left + ((source.right - source.left) as f32 * ZOOM_HELD) as i32,
            bottom: top + ((source.bottom - source.top) as f32 * ZOOM_HELD) as i32,
        };
        // Ra ngoài mọi ô thì trả về chỗ cũ.
        let to = most_covered(d.cells.iter().map(|c| c.rect), held).unwrap_or(d.from);
        let mut changed = to != d.to;
        // Đích vừa đổi thì không bỏ qua nhịp này, kẻo thả tay ngay sẽ vào ô cũ.
        if !changed && d.last.elapsed().as_millis() < 10 {
            return;
        }
        let steps = d.last.elapsed().as_secs_f32() / 0.015;
        d.last = Instant::now();
        let slide = 1.0 - 0.55_f32.powf(steps);
        d.to = to;
        for (cell, i) in d.order().into_iter().enumerate() {
            if i == d.from {
                continue;
            }
            let goal = d.cells[cell].rect;
            let goal = (goal.left as f32, goal.top as f32);
            let item = &mut d.items[i];
            if item.at == goal {
                continue;
            }
            changed = true;
            item.at.0 += (goal.0 - item.at.0) * slide;
            item.at.1 += (goal.1 - item.at.1) * slide;
            if (goal.0 - item.at.0).abs() < 0.5 && (goal.1 - item.at.1).abs() < 0.5 {
                item.at = goal;
            }
            show_thumb(item.thumb, moved(item.view, item.at.0 as i32, item.at.1 as i32));
        }
        if changed {
            redraw = Some(d.overlay);
        }
    });
    if let Some(overlay) = redraw {
        unsafe {
            let _ = gdi::InvalidateRect(hwnd_of(overlay), None, false);
            let _ = gdi::UpdateWindow(hwnd_of(overlay));
        }
    }
}

fn blit(hdc: gdi::HDC, image: gdi::HBITMAP, x: i32, y: i32, w: i32, h: i32, zoom: f32) {
    unsafe {
        let from = gdi::CreateCompatibleDC(hdc);
        let old = gdi::SelectObject(from, image);
        if zoom == 1.0 {
            let _ = gdi::BitBlt(hdc, x, y, w, h, from, 0, 0, gdi::SRCCOPY);
        } else {
            gdi::SetStretchBltMode(hdc, gdi::HALFTONE);
            let (dw, dh) = ((w as f32 * zoom) as i32, (h as f32 * zoom) as i32);
            let _ = gdi::StretchBlt(hdc, x, y, dw, dh, from, 0, 0, w, h, gdi::SRCCOPY);
        }
        gdi::SelectObject(from, old);
        let _ = gdi::DeleteDC(from);
    }
}

fn draw(hwnd: HWND, hdc: gdi::HDC, rc: RECT) {
    DRAG.with(|d| {
        let Ok(d) = d.try_borrow() else { return };
        let Some(d) = d.as_ref() else { return };
        let size = |r: RECT| (r.right - r.left, r.bottom - r.top);
        if hwnd.0 as isize == d.ghost {
            let (w, h) = size(d.cells[d.from].rect);
            blit(hdc, d.items[d.from].image, 0, 0, w, h, ZOOM_HELD);
            unsafe {
                let brush = gdi::CreateSolidBrush(c_accent());
                let round = (ui::CARD * scale_of(hwnd)) as i32;
                let edge = gdi::CreateRoundRectRgn(0, 0, rc.right + 1, rc.bottom + 1, round, round);
                let _ = gdi::FrameRgn(hdc, edge, brush, 2, 2);
                let _ = gdi::DeleteObject(edge);
                let _ = gdi::DeleteObject(brush);
            }
            return;
        }
        unsafe { fill(hdc, &rc, c_bg()) };
        let order = d.order();
        // Mọi ô (kể cả ô trống) đều trượt. Vẽ theo lớp: ô trống đứng yên, ô trống đang trượt,
        // rồi các ô có game đè lên trên cùng.
        let home = |i: usize| {
            let cell = order.iter().position(|&x| x == i).unwrap_or(i);
            let r = d.cells[cell].rect;
            d.items[i].at == (r.left as f32, r.top as f32)
        };
        let mut lop: Vec<usize> = (0..d.items.len()).filter(|&i| i != d.from).collect();
        lop.sort_by_key(|&i| if d.items[i].game != 0 { 2 } else { u8::from(!home(i)) });
        for i in lop {
            let item = &d.items[i];
            let (w, h) = size(d.cells[i].rect);
            blit(hdc, item.image, item.at.0 as i32, item.at.1 as i32, w, h, 1.0);
        }
        // Viền chỗ sẽ thả xuống.
        unsafe {
            let r = d.cells[d.to].rect;
            let round = (ui::CARD * scale_of(hwnd)) as i32;
            let region = gdi::CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, round, round);
            let brush = gdi::CreateSolidBrush(c_accent());
            let t = (2.0 * scale_of(hwnd)).max(2.0) as i32;
            let _ = gdi::FrameRgn(hdc, region, brush, t, t);
            let _ = gdi::DeleteObject(region);
            let _ = gdi::DeleteObject(brush);
        }
    });
}

/// Thả ô. `apply` = false thì để nguyên như cũ.
fn end(apply: bool) {
    let Some((raw, ..)) = PRESS.take() else {
        return;
    };
    unsafe {
        let _ = wm::KillTimer(hwnd_of(raw), TIMER);
        let _ = km::ReleaseCapture();
    }
    let Some(d) = DRAG.with(|d| d.borrow_mut().take()) else {
        return;
    };
    if apply && d.to != d.from {
        with_state(|st| {
            // Ghép theo cửa sổ game: trong lúc kéo có cửa sổ đã đóng thì bỏ qua nó.
            let moves: Vec<(isize, usize)> = d
                .order()
                .into_iter()
                .enumerate()
                .filter(|&(_, i)| d.items[i].game != 0)
                .map(|(cell, i)| (d.items[i].game, d.cells[cell].slot))
                .collect();
            // Ô đích vừa bị cửa sổ mới (ngoài danh sách kéo) chiếm thì thôi.
            let taken = st
                .embedded
                .iter()
                .any(|e| !moves.iter().any(|m| m.0 == e.hwnd) && moves.iter().any(|m| m.1 == e.slot));
            if taken {
                return;
            }
            for (game, slot) in moves {
                let Some(i) = st.embedded.iter().position(|e| e.hwnd == game) else {
                    continue;
                };
                if st.embedded[i].slot != slot {
                    st.embedded[i].slot = slot;
                    move_child(st, &st.embedded[i]);
                }
            }
            remember_order(st);
            st.status = format!(
                "Đã chuyển Slot {:02} sang Slot {:02}",
                d.cells[d.from].slot + 1,
                d.cells[d.to].slot + 1
            );
            layout(st);
        });
        // Vẽ xong các ô thật rồi mới cất tấm phủ, để không chớp. Phải làm sau khi with_state
        // đã trả khóa: vẽ lúc còn khóa thì nút và ô không đọc được dữ liệu, ra trống trơn.
        if let Some(windows) = with_state_ref(|st| {
            std::iter::once(super::gpui_vo::khung()).chain(st.slots.iter().copied()).collect::<Vec<HWND>>()
        }) {
            for h in windows {
                unsafe {
                    let _ = gdi::UpdateWindow(h);
                }
            }
        }
    }
    unsafe {
        for item in &d.items {
            if item.thumb != 0 {
                let _ = DwmUnregisterThumbnail(item.thumb);
            }
            let _ = gdi::DeleteObject(item.image);
        }
        let _ = wm::DestroyWindow(hwnd_of(d.ghost));
        let _ = wm::DestroyWindow(hwnd_of(d.overlay));
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_NORMAL);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            wm::WM_ERASEBKGND => LRESULT(1),
            wm::WM_PAINT => {
                ui::buffered_plain(hwnd, |hdc, rc| draw(hwnd, hdc, rc));
                LRESULT(0)
            }
            wm::WM_MOUSEACTIVATE => LRESULT(3), // MA_NOACTIVATE
            _ => wm::DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

#[test]
fn target_is_most_covered_cell() {
    let r = |left, top, right, bottom| RECT { left, top, right, bottom };
    let cells = [r(0, 0, 100, 100), r(110, 0, 210, 100), r(0, 110, 100, 210)];
    let at = |held| most_covered(cells.into_iter(), held);
    assert_eq!(at(r(10, 0, 103, 93)), Some(0));
    assert_eq!(at(r(70, 0, 163, 93)), Some(1));
    assert_eq!(at(r(0, 70, 93, 163)), Some(2));
    assert_eq!(at(r(400, 400, 493, 493)), None);
}
