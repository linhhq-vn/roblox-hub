//! GĐ 3: GPUI vẽ thanh trên và thanh trạng thái. Khung GDI bị khoét hai dải này (SetWindowRgn)
//! nên toạ độ cũ giữ nguyên; nút GDI vẫn còn (ẩn) để giữ id, chỗ đứng và chỗ mở dropdown.
use super::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use gpui::{Context, MouseButton, Rgba, SharedString, Window, canvas, div, img, prelude::*, px, rgb, uniform_list};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::UI::WindowsAndMessaging as wm;

/// Bật khi GĐ 4 chuyển xong sidebar sang GPUI.
const SIDEBAR_GPUI: bool = false;

type O = [i32; 4];

#[derive(Clone, PartialEq, Default)]
struct Nut {
    id: usize,
    hwnd: isize,
    o: O,
    chu: String,
    mau: [u32; 3],
    cham: bool,
    khoa: bool,
}

#[derive(Clone, PartialEq, Default)]
struct Anh {
    rong: i32,
    cao: i32,
    tren: i32,
    duoi: i32,
    khung_id: O,
    sidebar: O,
    sidebar_top: i32,
    cards: Vec<sidebar::GpuiCard>,
    season: season::Season,
    theme_name: String,
    snow_on: bool,
    lights_on: bool,
    frame: u32,
    /// Chiều cao dải dây đèn dưới thanh trên (0 = không treo).
    dai: i32,
    blink: u32,
    /// Cửa sổ con của khung nằm trong dải đó: khung vẫn phải giữ lại phần này.
    che: Vec<O>,
    day: u32,
    nut: Vec<Nut>,
    trai: String,
    phai: String,
    chip: Option<(O, String)>,
    /// nền thanh trên, thanh dưới, viền, chữ mờ, chấm, nền chip, chữ chip, nền nhóm
    mau: [u32; 9],
    co: i32,
}

fn so(c: COLORREF) -> u32 {
    let v = c.0;
    ((v & 0xFF) << 16) | (v & 0xFF00) | ((v >> 16) & 0xFF)
}

fn chup() -> Option<Anh> {
    let (vo, khung) = (gpui_vo::vo(), gpui_vo::khung());
    if khung.is_invalid() || unsafe { IsIconic(vo).as_bool() } {
        return None;
    }
    with_state_ref(|st| unsafe {
        let mut rc = RECT::default();
        let _ = GetClientRect(khung, &mut rc);
        let s = scale_of(vo);
        let trong = |r: RECT| {
            let mut p = POINT { x: r.left, y: r.top };
            let _ = gdi::ScreenToClient(khung, &mut p);
            [p.x, p.y, r.right - r.left, r.bottom - r.top]
        };
        let tren = (labels::size("/thanh_tren/cao") * s) as i32;
        let nut = st
            .buttons
            .iter()
            .map(|b| {
                let id = GetDlgCtrlID(b.hwnd) as usize;
                let khoa = grid_blocked(st, id);
                let (bg, fg, vien, _) = button_colors(id, button_active(st, id).is_some(), khoa);
                let mut r = RECT::default();
                let _ = GetWindowRect(b.hwnd, &mut r);
                Nut {
                    id,
                    hwnd: b.hwnd.0 as isize,
                    o: trong(r),
                    chu: match id {
                        // Hai nút này vẽ hình (`day_den::icon`), không dùng chữ.
                        ID_SYS | ID_SETTINGS => String::new(),
                        _ => button_label(st, id).to_string(),
                    },
                    mau: [so(bg), so(fg), so(vien)],
                    cham: [ID_AUTO, ID_HOVER, ID_SOUND, ID_VMOUSE, ID_LOCK, ID_RES].contains(&id),
                    khoa,
                }
            })
            .collect();
        let duoi = (32.0 * s) as i32;
        let chip = update::found().map(|tag| {
            let w = (330.0 * s) as i32;
            let phai = rc.right - ((14.0 + 290.0) * s) as i32;
            let y = rc.bottom - duoi + (4.0 * s) as i32;
            let h = duoi - (8.0 * s) as i32;
            update::set_chip(RECT { left: phai - w, top: y, right: phai, bottom: y + h });
            ([phai - w, y, w, h], format!("Có bản mới {tag} · bấm để xem trên GitHub"))
        });
        let f = system_window::game_frame();
        // Snapshot dữ liệu trước render; GPUI chỉ dựng các thẻ nằm trong viewport.
        let side = sidebar::gpui_bounds(vo);
        // Khi sidebar còn vẽ bằng GDI thì danh sách GPUI bị che, dựng ra chỉ tốn công.
        let cards = if SIDEBAR_GPUI { sidebar::gpui_cards() } else { Vec::new() };
        let season = snow::season();
        let snow_on = snow::snow_enabled();
        let lights_on = snow::lights_enabled();
        let festive = season != season::Season::Normal;
        let dai = if lights_on && festive { (day_den::STRIP * s).ceil() as i32 } else { 0 };
        let mut che = Vec::new();
        if dai > 0 {
            let mut con = wm::GetWindow(khung, wm::GW_CHILD).unwrap_or_default();
            while !con.is_invalid() {
                if IsWindowVisible(con).as_bool() {
                    let mut r = RECT::default();
                    let _ = GetWindowRect(con, &mut r);
                    let o = trong(r);
                    if o[1] < tren + dai && o[1] + o[3] > tren {
                        che.push(o);
                    }
                }
                con = wm::GetWindow(con, wm::GW_HWNDNEXT).unwrap_or_default();
            }
        }
        Anh {
            rong: rc.right,
            cao: rc.bottom,
            tren,
            duoi,
            khung_id: [f.left, f.top, f.right - f.left, f.bottom - f.top],
            sidebar: side,
            sidebar_top: sidebar::gpui_list_top(),
            cards,
            season,
            theme_name: theme::current(),
            snow_on,
            lights_on,
            // Chỉ đổi theo thời gian khi có thứ chuyển động, để đứng yên thì GPUI không vẽ lại.
            frame: if snow_on && festive {
                (SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() / 80) as u32
            } else {
                0
            },
            dai,
            blink: if dai > 0 { snow::blink() } else { 0 },
            che,
            day: so(theme::get(C::ChuPhu)),
            nut,
            trai: st.status.to_string(),
            phai: format!(
                "Lưới: {}  •  {} cửa sổ Roblox",
                eff_preset_idx(st).map_or("Auto", |i| PRESETS[i].2),
                st.embedded.len()
            ),
            chip,
            mau: [
                so(theme::get(C::ThanhTren)),
                so(theme::get(C::ThanhTrangThai)),
                so(c_border()),
                so(c_muted()),
                so(if st.embedded.is_empty() { c_muted() } else { c_green() }),
                so(theme::get(C::NutBanMoi)),
                so(theme::get(C::ChuNutBanMoi)),
                so(c_bg()),
                so(theme::get(C::ChuPhu)),
            ],
            co: (FIT.get() * 100.0) as i32,
        }
    })
}

/// Khoét hai thanh khỏi khung (trừ ô ID game) để phần GPUI bên dưới lộ ra và nhận chuột.
fn khoet(a: &Anh) {
    unsafe {
        let vung = gdi::CreateRectRgn(0, a.tren, a.rong, a.cao - a.duoi);
        let [x, y, w, h] = a.khung_id;
        let o_id = gdi::CreateRectRgn(x, y, x + w, y + h);
        gdi::CombineRgn(vung, vung, o_id, gdi::RGN_OR);
        let _ = gdi::DeleteObject(o_id);
        let [sx, sy, sw, sh] = a.sidebar;
        if sw > 0 && sh > 0 {
            let side = gdi::CreateRectRgn(sx, sy, sx + sw, sy + sh);
            gdi::CombineRgn(vung, vung, side, gdi::RGN_OR);
            let _ = gdi::DeleteObject(side);
        }
        // Dải dây đèn: để GPUI lộ ra, trừ chỗ các cửa sổ con (ô, sidebar) đang đè lên.
        if a.dai > 0 {
            let dai = gdi::CreateRectRgn(0, a.tren, a.rong, a.tren + a.dai);
            for [x, y, w, h] in &a.che {
                let con = gdi::CreateRectRgn(*x, *y, x + w, y + h);
                gdi::CombineRgn(dai, dai, con, gdi::RGN_DIFF);
                let _ = gdi::DeleteObject(con);
            }
            gdi::CombineRgn(vung, vung, dai, gdi::RGN_DIFF);
            let _ = gdi::DeleteObject(dai);
        }
        // Windows giữ luôn `vung`, không được xoá.
        gdi::SetWindowRgn(gpui_vo::khung(), vung, true);
    }
}

pub struct Thanh {
    anh: Anh,
}

impl Thanh {
    pub fn moi(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(60)).await;
                // Đang kéo thẻ hoặc kéo ô: dây đèn đứng yên, nhường luồng giao diện cho khối đang kéo.
                if crate::sidebar::dragging() || crate::slotdrag::active() {
                    continue;
                }
                // Chụp và khoét ngoài lượt cập nhật view, tránh Windows gọi ngược vào GPUI.
                let moi = chup();
                let ok = this.update(cx, |t, cx| match moi {
                    Some(a) if a != t.anh => {
                        let doi = (a.rong, a.cao, a.tren, a.duoi, a.khung_id, a.sidebar, a.dai, &a.che)
                            != (t.anh.rong, t.anh.cao, t.anh.tren, t.anh.duoi, t.anh.khung_id, t.anh.sidebar, t.anh.dai, &t.anh.che);
                        t.anh = a;
                        cx.notify();
                        doi.then(|| t.anh.clone())
                    }
                    _ => None,
                });
                match ok {
                    Ok(Some(a)) => khoet(&a),
                    Ok(None) => {}
                    Err(_) => break,
                }
            }
        })
        .detach();
        Thanh { anh: Anh::default() }
    }
}

fn gui(toi: HWND, msg: u32, wp: usize, lp: isize) {
    // Gửi hoãn: xử lý cũ có thể mở hộp thoại, không được chạy ngay trong sự kiện GPUI.
    unsafe {
        let _ = PostMessageW(toi, msg, WPARAM(wp), LPARAM(lp));
    }
}

impl Render for Thanh {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let a = &self.anh;
        let k = window.scale_factor();
        let d = move |v: i32| px(v as f32 / k);
        let o = move |r: O| div().absolute().left(d(r[0])).top(d(r[1])).w(d(r[2])).h(d(r[3]));
        let [tren, duoi, vien, mo, cham, nen_chip, chu_chip, nhom, _] = a.mau.map(rgb);
        let chu = px(13.0 * a.co as f32 / 100.0);

        let mut goc = div()
            .size_full()
            .relative()
            .font_family("Segoe UI")
            .text_size(chu)
            // Nền đặc: dùng trực tiếp màu theme, không alpha-composite với nền Win32.
            .child(o([0, 0, a.rong, a.tren]).bg(tren))
            .child(o([0, a.cao - a.duoi, a.rong, a.duoi]).bg(duoi).border_t_1().border_color(vien));

        // Cụm sprite giữa thanh trên lấy đúng Set::header của decor.rs gốc.
        // Không vẽ sprite ở hai góc thanh trên.
        if a.lights_on && a.season != season::Season::Normal {
            let header: [(&str, f32); 3] = match a.season {
                season::Season::Noel => [("holly", 26.0), ("chuong", 40.0), ("holly", 26.0)],
                season::Season::Tet => [("phao", 24.0), ("lixi", 40.0), ("phao", 24.0)],
                season::Season::Summer => [("sao_bien", 28.0), ("mat_troi", 40.0), ("dua_hau", 34.0)],
                season::Season::MidAutumn => [("banh", 28.0), ("den_sao", 36.0), ("ca_chep", 36.0)],
                season::Season::Halloween => [("doi", 40.0), ("bi_ngo", 36.0), ("doi", 40.0)],
                season::Season::Normal => unreachable!(),
            };
            let mut spans: Vec<(i32, i32)> = a.nut.iter().filter(|n| n.o[2] > 0)
                .map(|n| (n.o[0], n.o[0] + n.o[2])).collect();
            spans.sort_unstable();
            if let Some((left, right)) = spans.windows(2)
                .map(|p| (p[0].1, p[1].0)).max_by_key(|g| g.1 - g.0)
                .filter(|(left, right)| right - left >= (36.0 * k) as i32)
            {
                let total = header.iter().map(|(_, w)| (w * k) as i32 + (8.0 * k) as i32).sum::<i32>() - (8.0 * k) as i32;
                let mut x = (left + right - total) / 2;
                for (name, width) in header {
                    let file = format!("{}/assets/trang_tri/{}.png", env!("CARGO_MANIFEST_DIR"), name);
                    let w = (width * k) as i32;
                    let h = (a.tren as f32 * 0.88) as i32;
                    goc = goc.child(o([x, (a.tren - h) / 2, w, h]).child(
                        img(std::path::PathBuf::from(file)).size_full().object_fit(gpui::ObjectFit::Contain)
                    ));
                    x += w + (8.0 * k) as i32;
                }
            }
        }
        // Dây đèn treo dưới thanh trên; tuyết vẽ sau nên rơi trước dây.
        if a.dai > 0 {
            let (season, blink, day, nen) = (a.season, a.blink, a.day, a.mau[7]);
            goc = goc.child(o([0, a.tren, a.rong, a.dai]).bg(nhom).child(
                canvas(|_, _, _| (), move |bounds, _, window, _| {
                    day_den::paint(window, bounds, season, blink, day, nen);
                })
                .size_full(),
            ));
        }
        if a.snow_on && a.season != season::Season::Normal {
            for i in 0..24u32 {
                let x = ((i.wrapping_mul(97).wrapping_add(a.frame.wrapping_mul(3))) % (a.rong.max(1) as u32)) as i32;
                let y = ((i.wrapping_mul(31).wrapping_add(a.frame.wrapping_mul(2))) % ((a.tren + a.dai).max(1) as u32)) as i32;
                let size = if i % 5 == 0 { (4.0 * k) as i32 } else { (2.0 * k).max(1.0) as i32 };
                goc = goc.child(o([x, y, size, size]).rounded_full()
                    .bg(rgb(if i % 4 == 0 { 0xd8efff } else { 0xffffff }))
                    .opacity(if i % 3 == 0 { 0.72 } else { 0.95 }));
            }
        }
        // Nền bo góc quanh từng nhóm nút (trừ nhật ký, Cài đặt).
        let n = a.nut.len().saturating_sub(2);
        for nut in &a.nut[..n] {
            let le = (4.0 * k) as i32;
            let [x, y, w, h] = nut.o;
            goc = goc.child(o([x - le, y - le, w + 2 * le, h + 2 * le]).bg(nhom).rounded_md());
        }
        for nut in &a.nut {
            let [bg, fg, bd]: [Rgba; 3] = nut.mau.map(rgb);
            let (id, hwnd) = (nut.id, nut.hwnd);
            let chu: SharedString = if nut.cham {
                format!("●  {}", nut.chu).into()
            } else {
                nut.chu.clone().into()
            };
            let mut e = o(nut.o)
                .id(("nut", id))
                .flex()
                .items_center()
                .justify_center()
                .whitespace_nowrap()
                .rounded_md()
                .border_1()
                .border_color(bd)
                .bg(bg)
                .text_color(fg);
            e = if id == ID_SYS || id == ID_SETTINGS {
                let (gear, color) = (id == ID_SETTINGS, nut.mau[1]);
                let side = px(20.0 * a.co as f32 / 100.0);
                e.child(
                    canvas(|_, _, _| (), move |bounds, _, window, _| {
                        day_den::icon(window, bounds, gear, color);
                    })
                    .w(side)
                    .h(side),
                )
            } else {
                e.child(chu)
            };
            if !nut.khoa {
                e = e.cursor_pointer().hover(|s| s.opacity(0.85)).active(|s| s.opacity(0.7));
            }
            // Nút bị khoá vẫn gửi lệnh như bản cũ (hàm xử lý tự quyết).
            goc = goc.child(e.on_click(move |_, _, _| gui(gpui_vo::vo(), WM_COMMAND, id, hwnd)));
        }

        let cao_duoi = a.duoi;
        let y = a.cao - cao_duoi;
        let le = (14.0 * k) as i32;
        let cham_co = (8.0 * k) as i32;
        goc = goc
            .child(o([le, y + (cao_duoi - cham_co) / 2, cham_co, cham_co]).rounded_full().bg(cham))
            .child(
                o([le + 2 * cham_co, y, a.rong - 2 * le - 2 * cham_co, cao_duoi])
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .text_color(mo)
                    .child(div().flex_1().min_w_0().truncate().child(a.trai.clone()))
                    .child(div().whitespace_nowrap().child(a.phai.clone())),
            );
        if let Some((r, t)) = &a.chip {
            let giua = ((r[1] + r[3] / 2) << 16 | (r[0] + r[2] / 2) & 0xFFFF) as isize;
            goc = goc.child(
                o(*r)
                    .id("ban-moi")
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .bg(nen_chip)
                    .text_color(chu_chip)
                    .cursor_pointer()
                    .child(t.clone())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, _| gui(gpui_vo::khung(), WM_LBUTTONUP, 0, giua)),
            );
        }

        // Sidebar GPUI: uniform_list chỉ dựng thẻ đang nằm trong viewport.
        // Ảnh được tải qua image resource của GPUI, không đọc đĩa trong render.
        let [sx, sy, sw, sh] = a.sidebar;
        if sw > 0 && sh > 0 {
            let cards = a.cards.clone();
            let list_top = sy + a.sidebar_top;
            let list_height = (sh - a.sidebar_top).max(0);
            if list_height > 0 && !cards.is_empty() {
                let list = uniform_list(
                    "gpui-sidebar-accounts",
                    cards.len(),
                    move |range, _, _| {
                        range.map(|index| {
                            let card = &cards[index];
                            let mut row = div()
                                .id(card.id)
                                .h(px(76.0))
                                .w_full()
                                .mb(px(7.0))
                                .px_2()
                                .py_2()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_3()
                                .rounded_lg()
                                .bg(rgb(0x1b352b))
                                .text_color(rgb(0xd7e6dc));
                            if let Some(path) = card.avatar.clone() {
                                row = row.child(
                                    img(path)
                                        .w(px(46.0))
                                        .h(px(46.0))
                                        .rounded_full(),
                                );
                            } else {
                                let initial = card.name.chars().next().unwrap_or('?').to_string();
                                row = row.child(
                                    div()
                                        .w(px(46.0))
                                        .h(px(46.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_full()
                                        .bg(rgb(0x294b3b))
                                        .child(initial),
                                );
                            }
                            let mut details = div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .truncate()
                                        .child(card.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(rgb(0x9ab4a4))
                                        .truncate()
                                        .child(card.status.clone()),
                                );
                            if !card.usage.is_empty() {
                                details = details.child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(rgb(0xaec9b8))
                                        .truncate()
                                        .child(card.usage.clone()),
                                );
                            }
                            if !card.game.is_empty() {
                                details = details.child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(rgb(0x8fc7a5))
                                        .truncate()
                                        .child(card.game.clone()),
                                );
                            }
                            row.child(details)
                        }).collect::<Vec<_>>()
                    },
                )
                .w(d(sw))
                .h(d(list_height));
                goc = goc.child(o([sx, list_top, sw, list_height]).child(list));
            }
        }
        goc
    }
}

