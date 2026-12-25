//! Game yêu thích và lịch sử server, lưu trong %APPDATA%\RobloxHub.

use std::path::PathBuf;

const MAX_FAVORITES: usize = 30;
const MAX_VISITS: usize = 10;

#[derive(Clone, PartialEq, Debug)]
pub struct Favorite {
    pub place: String,
    pub name: String,
}

/// Một server đã chơi.
#[derive(Clone, PartialEq, Debug)]
pub struct Visit {
    pub place: String,
    pub job: String,
    /// Lúc thấy lần cuối, giây Unix.
    pub seen: u64,
    pub game: String,
    /// Tên các tài khoản đã ở server này.
    pub users: Vec<String>,
}

/// Blox Fruits: mỗi "biển" là một place riêng trong cùng game.
fn sea(place: &str) -> Option<u8> {
    match place {
        "2753915549" | "85211729168715" => Some(1),
        "4442272183" | "79091703265657" => Some(2),
        "7449423635" | "100117331123089" => Some(3),
        _ => None,
    }
}

/// Tên game kèm "Sea N" ở đầu, để tên dài bị cắt vẫn thấy biển. Gọi lại nhiều lần không lặp.
pub fn with_sea(game: &str, place: &str) -> String {
    match sea(place) {
        Some(n) if !game.starts_with("Sea ") => format!("Sea {n} · {game}"),
        _ => game.to_string(),
    }
}

#[test]
fn names_the_sea() {
    assert_eq!(with_sea("Blox Fruits", "7449423635"), "Sea 3 · Blox Fruits");
    assert_eq!(with_sea("Sea 3 · Blox Fruits", "7449423635"), "Sea 3 · Blox Fruits");
    assert_eq!(with_sea("Game", "1"), "Game");
}

fn file(name: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("RobloxHub");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join(name))
}

fn read(name: &str) -> String {
    file(name)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

/// Ghi ra file tạm rồi đổi tên, để tắt ngang không làm mất file cũ.
fn write(name: &str, text: String) -> bool {
    file(name).is_some_and(|p| {
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, text)
            .and_then(|_| std::fs::rename(tmp, p))
            .is_ok()
    })
}

/// Tên game không được làm vỡ cột của file.
fn clean(text: &str) -> String {
    text.replace(['\t', '\r', '\n'], " ")
}

fn is_place(text: &str) -> bool {
    text.parse::<u64>().is_ok()
}

fn parse_favorites(text: &str) -> Vec<Favorite> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(place, _)| is_place(place))
        .map(|(place, name)| Favorite { place: place.into(), name: name.into() })
        .collect()
}

pub fn favorites() -> Vec<Favorite> {
    parse_favorites(&read("favorites.tsv"))
}

fn save_favorites(list: &[Favorite]) -> bool {
    let text = list
        .iter()
        .map(|f| format!("{}\t{}\n", f.place, clean(&f.name)))
        .collect();
    write("favorites.tsv", text)
}

pub fn add_favorite(place: &str, name: &str) -> Result<(), &'static str> {
    let mut list = favorites();
    if list.iter().any(|f| f.place == place) {
        return Ok(());
    }
    if list.len() >= MAX_FAVORITES {
        return Err("Đã đủ 30 game yêu thích, bỏ bớt rồi thêm");
    }
    list.push(Favorite { place: place.into(), name: name.into() });
    if save_favorites(&list) { Ok(()) } else { Err("Không lưu được game yêu thích") }
}

pub fn remove_favorite(place: &str) -> Result<(), &'static str> {
    let mut list = favorites();
    list.retain(|f| f.place != place);
    if save_favorites(&list) { Ok(()) } else { Err("Không lưu được game yêu thích") }
}

fn parse_visits(text: &str) -> Vec<Visit> {
    text.lines()
        .filter_map(|l| {
            // Cột tên tài khoản thêm sau, file cũ chỉ có 4 cột.
            let mut p = l.splitn(5, '\t');
            let place = p.next()?.to_string();
            let job = p.next()?.to_string();
            let seen = p.next()?.parse().ok()?;
            let game = p.next()?.to_string();
            let users = p.next().unwrap_or("").split(',').filter(|u| !u.is_empty()).map(String::from).collect();
            (is_place(&place) && !job.is_empty()).then_some(Visit { place, job, seen, game, users })
        })
        .collect()
}

/// Server mới nhất đứng đầu, mỗi server một dòng.
fn merge(mut list: Vec<Visit>, now: Vec<Visit>) -> Vec<Visit> {
    for mut v in now {
        // Cùng server: giữ cả tên những acc đã ghi trước đó.
        if let Some(old) = list.iter().find(|old| old.place == v.place && old.job == v.job) {
            for user in &old.users {
                if !v.users.contains(user) {
                    v.users.push(user.clone());
                }
            }
        }
        list.retain(|old| old.place != v.place || old.job != v.job);
        list.insert(0, v);
    }
    list.sort_by_key(|v| std::cmp::Reverse(v.seen));
    list.truncate(MAX_VISITS);
    list
}

/// Các server đã chơi, mới nhất trước.
pub fn visits() -> Vec<Visit> {
    parse_visits(&read("servers.tsv"))
}

/// Ghi các server đang chơi vào lịch sử. false = không lưu được.
pub fn remember(now: Vec<Visit>) -> bool {
    if now.is_empty() {
        return true;
    }
    let text = merge(visits(), now)
        .iter()
        .map(|v| format!("{}\t{}\t{}\t{}\t{}\n", v.place, v.job, v.seen, clean(&v.game), clean(&v.users.join(","))))
        .collect();
    write("servers.tsv", text)
}

#[test]
fn reads_favorites() {
    let list = parse_favorites("1\tA\nxx\tB\nhỏng\n2\tC D\n");
    assert_eq!(list.len(), 2);
    assert_eq!(list[1], Favorite { place: "2".into(), name: "C D".into() });
}

#[test]
fn keeps_newest_servers() {
    let visit = |job: &str, seen| Visit { place: "1".into(), job: job.into(), seen, game: "G".into(), users: vec![format!("u{seen}")] };
    let jobs = |list: &[Visit]| list.iter().map(|v| v.job.clone()).collect::<Vec<_>>();
    let list = merge(vec![visit("b", 20), visit("a", 10)], vec![visit("a", 30)]);
    assert_eq!(jobs(&list), ["a", "b"]);
    assert_eq!(list[0].seen, 30);
    assert_eq!(list[0].users, ["u30", "u10"]);
    assert_eq!(parse_visits("1\ta\t5\tG\ta,b\n")[0].users, ["a", "b"]);
    let many = (0..15).map(|i| visit(&i.to_string(), i)).collect();
    let list = merge(Vec::new(), many);
    assert_eq!(list.len(), MAX_VISITS);
    assert_eq!(list[0].job, "14");
    assert_eq!(parse_visits("1\ta\t5\tTên game\n1\t\t5\tx\nhỏng\n").len(), 1);
}
