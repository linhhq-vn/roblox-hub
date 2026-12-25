//! Mùa lễ hiện tại, đọc từ assets/lich.txt (nhúng vào exe lúc build).

const CALENDAR: &str = include_str!("../assets/lich.txt");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Season {
    Normal,
    Noel,
    Tet,
    Summer,
    MidAutumn,
    Halloween,
}

impl Season {
    /// Số của icon nhúng trong exe, khớp với build.rs.
    pub fn icon_id(self) -> usize {
        self as usize + 1
    }
}

fn at(year: u32, month: u32, day: u32) -> Season {
    let full = year * 10000 + month * 100 + day;
    for line in CALENDAR.lines() {
        let mut words = line.split_whitespace();
        let season = match words.next() {
            Some("noel") => Season::Noel,
            Some("tet") => Season::Tet,
            Some("he") => Season::Summer,
            Some("trungthu") => Season::MidAutumn,
            Some("halloween") => Season::Halloween,
            _ => continue,
        };
        let (Some(from), Some(to)) = (words.next(), words.next()) else {
            continue;
        };
        // Dài hơn 5 ký tự là có ghi năm.
        let today = if from.len() > 5 { full } else { full % 10000 };
        let number = |s: &str| s.replace('-', "").parse::<u32>();
        let (Ok(from), Ok(to)) = (number(from), number(to)) else {
            continue;
        };
        // from > to là đợt vắt qua năm mới (Noel).
        let inside = if from <= to { today >= from && today <= to } else { today >= from || today <= to };
        if inside {
            return season;
        }
    }
    Season::Normal
}

/// Mùa theo ngày trên máy.
pub fn now() -> Season {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut time = [0u16; 8];
    unsafe { GetLocalTime(&mut time) };
    // SYSTEMTIME: năm, tháng, thứ, ngày, ...
    at(time[0].into(), time[1].into(), time[3].into())
}

#[test]
fn calendar() {
    use Season::*;
    let cases = [
        ((2026, 11, 30), Normal),
        ((2026, 12, 1), Noel),
        ((2027, 1, 2), Noel),
        ((2027, 1, 3), Normal),
        ((2027, 1, 30), Tet),
        ((2027, 2, 10), Tet),
        ((2027, 2, 11), Normal),
        ((2027, 5, 31), Summer),
        ((2027, 8, 31), Summer),
        ((2027, 9, 1), MidAutumn),
        ((2027, 9, 16), MidAutumn),
        ((2027, 9, 17), Normal),
        ((2027, 10, 15), Halloween),
        ((2027, 11, 1), Halloween),
        ((2027, 11, 2), Normal),
        ((2027, 12, 1), Noel),
        ((2028, 1, 2), Noel),
        ((2028, 2, 1), Normal),
    ];
    for ((y, m, d), want) in cases {
        assert_eq!(at(y, m, d), want, "{d}/{m}/{y}");
    }
}
