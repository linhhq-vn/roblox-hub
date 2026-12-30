//! Hình vẽ bằng đường nét của GPUI: dây đèn các mùa dưới thanh trên, icon Nhật ký và Cài đặt.
use gpui::{
    Bounds, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point, StrokeOptions, Window, fill,
    point, px, rgb,
};

use super::season::Season;

/// Chiều cao dải treo đèn (đơn vị 96 dpi). Hình thấp nhất là đế đèn lồng và ngôi sao (16).
pub const STRIP: f32 = 17.0;

/// Toạ độ 96 dpi tính từ góc trên trái vùng vẽ. GPUI tự nhân theo DPI.
struct Pen<'a> {
    window: &'a mut Window,
    origin: Point<Pixels>,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        point(self.origin.x + px(x), self.origin.y + px(y))
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, round: f32, color: u32) {
        let bounds = Bounds::from_corners(self.at(x, y), self.at(x + w, y + h));
        self.window.paint_quad(fill(bounds, rgb(color)).corner_radii(px(round)));
    }

    fn polygon(&mut self, points: &[(f32, f32)], color: u32) {
        let points: Vec<_> = points.iter().map(|&(x, y)| self.at(x, y)).collect();
        let mut path = PathBuilder::fill();
        path.add_polygon(&points, true);
        if let Ok(path) = path.build() {
            self.window.paint_path(path, rgb(color));
        }
    }

    fn line(&mut self, points: &[(f32, f32)], width: f32, color: u32) {
        let style = StrokeOptions {
            line_width: width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        let mut path = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(style));
        for (i, &(x, y)) in points.iter().enumerate() {
            if i == 0 {
                path.move_to(self.at(x, y));
            } else {
                path.line_to(self.at(x, y));
            }
        }
        if let Ok(path) = path.build() {
            self.window.paint_path(path, rgb(color));
        }
    }
}

/// Pha `pct` phần trăm màu `color` với nền (cả hai là 0xRRGGBB).
fn mix(color: u32, bg: u32, pct: u32) -> u32 {
    let part = |shift: u32| ((color >> shift & 255) * pct + (bg >> shift & 255) * (100 - pct)) / 100;
    part(16) << 16 | part(8) << 8 | part(0)
}

/// Dây đèn chạy hết bề ngang `bounds`. `blink` đổi thì bóng sáng tối đổi chỗ.
pub fn paint(window: &mut Window, bounds: Bounds<Pixels>, season: Season, blink: u32, wire: u32, bg: u32) {
    let width = f32::from(bounds.size.width);
    let mut p = Pen { window, origin: bounds.origin };
    let step: f32 = match season {
        Season::Tet => 48.0,
        Season::Summer => 24.0,
        Season::MidAutumn | Season::Halloween => 52.0,
        _ => 36.0,
    };
    let count = (width / step) as u32 + 1;
    let end = count as f32 * step;
    // Dây võng (Noel, Tết) hoặc dây thẳng.
    let dip = match season {
        Season::Summer | Season::MidAutumn | Season::Halloween => None,
        Season::Tet => Some(2.0),
        _ => Some(3.0),
    };
    let points: Vec<(f32, f32)> = match dip {
        Some(dip) => (0..=2 * count)
            .map(|k| (k as f32 * step / 2.0, if k % 2 == 0 { 0.5 } else { dip }))
            .collect(),
        None => vec![(0.0, 1.5), (end, 1.5)],
    };
    p.line(&points, 1.0, wire);

    for i in 0..count {
        let x = i as f32 * step;
        let mid = x + step / 2.0;
        let dim = (i + blink) % 2 == 0;
        match season {
            Season::Tet => {
                let (red, gold) = (0xE0262A, 0xFFC42E);
                let body = if dim { mix(red, bg, 25) } else { red };
                p.rect(mid - 6.0, 3.0, 12.0, 10.0, 4.5, body);
                p.rect(mid - 3.0, 2.0, 6.0, 2.0, 0.0, gold);
                p.rect(mid - 3.0, 12.0, 6.0, 2.0, 0.0, gold);
                p.rect(mid - 1.0, 14.0, 2.0, 2.0, 0.0, gold);
            }
            Season::Summer => {
                const COLORS: [u32; 4] = [0xFF6B6B, 0xFFD53D, 0x30C0E0, 0x50C870];
                let color = COLORS[i as usize % COLORS.len()];
                p.polygon(&[(x + 3.0, 1.0), (x + step - 2.0, 1.0), (mid, 15.0)], color);
            }
            Season::MidAutumn => {
                let color = if i % 2 == 0 { 0xE83030 } else { 0xFFCC30 };
                let color = if dim { mix(color, bg, 30) } else { color };
                let star: [(f32, f32); 10] = std::array::from_fn(|k| {
                    let (sin, cos) = (k as f32 * 36.0).to_radians().sin_cos();
                    let far = if k % 2 == 0 { 7.5 } else { 3.2 };
                    (mid + sin * far, 8.5 - cos * far)
                });
                p.polygon(&star, color);
            }
            Season::Halloween => {
                let color = if dim { mix(0xFF861E, bg, 30) } else { 0xFF861E };
                p.rect(mid - 1.0, 1.0, 2.0, 4.0, 0.0, 0x50963C); // cuống
                p.rect(mid - 7.0, 4.0, 14.0, 11.0, 5.0, color); // quả
                p.rect(mid - 4.0, 7.0, 2.0, 2.0, 0.0, 0x3C1400); // mắt
                p.rect(mid + 2.0, 7.0, 2.0, 2.0, 0.0, 0x3C1400);
                p.rect(mid - 3.0, 11.0, 6.0, 1.5, 0.0, 0x3C1400); // miệng
            }
            _ => {
                const COLORS: [u32; 4] = [0xFF5A5F, 0xFFD166, 0x4CC38A, 0x5AA9FF];
                let color = COLORS[i as usize % COLORS.len()];
                let color = if dim { mix(color, bg, 45) } else { color };
                p.rect(mid - 3.0, 3.0, 6.0, 8.0, 3.0, color);
            }
        }
    }
}

/// Icon trong ô vuông `bounds`, thiết kế trên lưới 20×20.
/// `gear` = bánh răng (Cài đặt), ngược lại là dấu nhắc `>_` (Nhật ký).
pub fn icon(window: &mut Window, bounds: Bounds<Pixels>, gear: bool, color: u32) {
    let k = f32::from(bounds.size.width) / 20.0;
    let mut p = Pen { window, origin: bounds.origin };
    if !gear {
        p.line(&[(3.5 * k, 4.5 * k), (9.0 * k, 10.0 * k), (3.5 * k, 15.5 * k)], 2.3 * k, color);
        p.line(&[(11.0 * k, 15.5 * k), (17.0 * k, 15.5 * k)], 2.3 * k, color);
        return;
    }
    // 8 răng hình thang quanh vành, khoét lỗ tròn ở giữa (tô kiểu chẵn-lẻ).
    let polar = |radius: f32, degrees: f32| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        p.at((10.0 + radius * cos) * k, (10.0 + radius * sin) * k)
    };
    let teeth: Vec<_> = (0..8)
        .flat_map(|i| {
            let a = i as f32 * 45.0;
            [(6.8, a - 16.0), (9.2, a - 10.0), (9.2, a + 10.0), (6.8, a + 16.0)]
        })
        .map(|(r, a)| polar(r, a))
        .collect();
    let hole: Vec<_> = (0..24).map(|i| polar(3.2, i as f32 * 15.0)).collect();
    let mut path = PathBuilder::fill();
    path.add_polygon(&teeth, true);
    path.add_polygon(&hole, true);
    if let Ok(path) = path.build() {
        p.window.paint_path(path, rgb(color));
    }
}
