//! Mùa lễ hiện tại, đọc từ assets/lich.txt (nhúng vào exe lúc build).

const CALENDAR: &str = include_str!("../assets/lich.txt");

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Season {
    #[default]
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

/// Chủ đề mùa chỉ mở đúng mùa của nó. None = không phải chủ đề mùa.
pub fn theme_unlocked(name: &str) -> Option<bool> {
    let season = match name.to_ascii_lowercase().as_str() {
        "noel" => Season::Noel,
        "tet" => Season::Tet,
        "he" => Season::Summer,
        "trungthu" => Season::MidAutumn,
        "halloween" => Season::Halloween,
        _ => return None,
    };
    Some(now() == season)
}

/// Chủ đề của mùa đang diễn ra, None ngoài các mùa.
pub fn theme_name() -> Option<&'static str> {
    match now() {
        Season::Normal => None,
        Season::Noel => Some("noel"),
        Season::Tet => Some("tet"),
        Season::Summer => Some("he"),
        Season::MidAutumn => Some("trungthu"),
        Season::Halloween => Some("halloween"),
    }
}

/// Số ngày tính từ một mốc cố định, để trừ hai ngày với nhau.
fn day_number(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let m = (month + 9) % 12;
    365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day
}

/// Các năm mà tháng Chạp ngay trước Tết đủ 30 ngày, nên ngày 29 cách mùng 1 hai ngày.
const CHAP_DU: [i64; 13] = [2033, 2034, 2035, 2036, 2037, 2038, 2042, 2043, 2044, 2045, 2046, 2047, 2048];

/// Năm mới cần chúc: từ 20h ngày 29 tháng Chạp đến hết mùng 3 Tết.
/// Mùng 1 là ngày đầu của dòng "tet" trong lich.txt cộng 7.
fn new_year_at(year: u32, month: u32, day: u32, hour: u32) -> Option<u32> {
    let today = day_number(year.into(), month.into(), day.into());
    CALENDAR.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        if words.next() != Some("tet") {
            return None;
        }
        let mut date = words.next()?.split('-').map(|v| v.parse::<i64>().ok());
        let (y, m, d) = (date.next()??, date.next()??, date.next()??);
        let since = today - day_number(y, m, d);
        let first = if CHAP_DU.contains(&y) { 5 } else { 6 };
        ((since == first && hour >= 20) || (first + 1..=9).contains(&since)).then_some(y as u32)
    })
}

/// Năm cần chúc theo giờ trên máy. Bản chạy thử: đặt biến CHUC_TET=1 để xem trước.
pub fn new_year() -> Option<u32> {
    if cfg!(debug_assertions) && std::env::var_os("CHUC_TET").is_some() {
        return Some(2027);
    }
    let time = local_time();
    new_year_at(time[0].into(), time[1].into(), time[3].into(), time[4].into())
}

#[test]
fn new_year_window() {
    assert_eq!(new_year_at(2027, 2, 5, 19), None);
    assert_eq!(new_year_at(2027, 2, 5, 20), Some(2027));
    assert_eq!(new_year_at(2027, 2, 8, 23), Some(2027));
    assert_eq!(new_year_at(2027, 2, 9, 0), None);
    // Chạp 2032 đủ 30 ngày: mở từ 20h ngày 29, tức hai hôm trước mùng 1 (31/01/2033).
    assert_eq!(new_year_at(2033, 1, 29, 20), Some(2033));
    assert_eq!(new_year_at(2033, 1, 30, 8), Some(2033));
}

fn local_time() -> [u16; 8] {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut time = [0u16; 8];
    unsafe { GetLocalTime(&mut time) };
    time
}

/// Mùa theo ngày trên máy.
pub fn now() -> Season {
    let time = local_time();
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
