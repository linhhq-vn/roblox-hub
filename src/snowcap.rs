//! Điểm ảnh của một dải tuyết đọng trên mép ngang: dày mỏng không đều, có chỗ chảy xệ,
//! đáy ngả xanh xám, hai đầu thon lại. Trả ARGB đã nhân sẵn độ trong, theo hàng từ trên xuống.

fn random(i: i32, seed: u32) -> f32 {
    let mut v = (i as u32).wrapping_mul(2654435761) ^ seed.wrapping_add(1).wrapping_mul(2246822519);
    v ^= v >> 15;
    v = v.wrapping_mul(3266489917);
    v ^= v >> 13;
    (v >> 8) as f32 / (1u32 << 24) as f32
}

/// Nhiễu mượt 0..1.
fn noise(x: f32, seed: u32) -> f32 {
    let i = x.floor() as i32;
    let t = x - i as f32;
    let t = t * t * (3.0 - 2.0 * t);
    random(i, seed) * (1.0 - t) + random(i + 1, seed) * t
}

/// `unit` = số điểm ảnh ứng với 1 đơn vị ở 96 dpi; `tint` = màu đáy.
pub fn pixels(w: i32, h: i32, unit: f32, seed: u32, tint: (f32, f32, f32)) -> Vec<u32> {
    let mut out = vec![0u32; (w.max(0) * h.max(0)) as usize];
    for x in 0..w {
        let u = x as f32 / unit;
        // Đống lớn, gợn nhỏ, thỉnh thoảng một giọt xệ xuống.
        let mut depth = 3.0 + 4.5 * noise(u / 38.0, seed) + 2.0 * noise(u / 13.0, seed + 7) + 0.6 * noise(u / 4.0, seed + 13);
        let cell = (u / 46.0).floor() as i32;
        for c in cell - 1..=cell + 1 {
            if random(c, seed + 21) < 0.65 {
                let centre = (c as f32 + 0.2 + 0.6 * random(c, seed + 22)) * 46.0;
                let half = 4.0 + 5.0 * random(c, seed + 23);
                let d = (u - centre) / half;
                if d.abs() < 1.0 {
                    depth += (2.0 + 5.0 * random(c, seed + 24)) * (1.0 - d * d).powf(0.8);
                }
            }
        }
        // Hai đầu thon lại.
        let end = ((x.min(w - 1 - x) as f32 / unit) / 22.0).clamp(0.0, 1.0);
        let bottom = (depth * end.sqrt() * unit).min(h as f32 - 1.0);
        let top = noise(u / 9.0, seed + 31) * 1.3 * unit * end + (1.0 - end) * 1.5 * unit;
        for y in 0..h {
            let py = y as f32 + 0.5;
            let alpha = (py - top + 0.5).clamp(0.0, 1.0) * ((bottom - py) / (1.4 * unit) + 0.5).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            // Trắng ở trên, ngả dần sang màu bóng ở đáy, lấm tấm hạt.
            let shade = ((py - top) / (bottom - top).max(1.0)).clamp(0.0, 1.0).powf(1.8);
            let grain = (random(y * 8191 + x, seed + 41) - 0.5) * 10.0;
            let part = |t: f32| ((255.0 + (t - 255.0) * shade + grain).clamp(0.0, 255.0) * alpha) as u32;
            out[(y * w + x) as usize] = ((alpha * 255.0) as u32) << 24 | part(tint.0) << 16 | part(tint.1) << 8 | part(tint.2);
        }
    }
    out
}
