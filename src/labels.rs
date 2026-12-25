//! Nhãn, menu, danh sách cài đặt và kích thước đọc từ ui/ui.json (nhúng lúc build). Web demo đọc cùng file.

use std::sync::OnceLock;

use serde_json::Value;

const SOURCE: &str = include_str!("../ui/ui.json");

fn root() -> &'static Value {
    static UI: OnceLock<Value> = OnceLock::new();
    UI.get_or_init(|| {
        serde_json::from_str(SOURCE.trim_start_matches('\u{feff}')).expect("ui/ui.json sai cú pháp")
    })
}

/// Chữ tại đường dẫn kiểu "/sidebar/mo". Sai đường dẫn thì hiện "?".
pub fn t(path: &str) -> &'static str {
    root().pointer(path).and_then(Value::as_str).unwrap_or("?")
}

/// Số đo (đơn vị 96 dpi) trong "kich_thuoc", ví dụ "/the/cao".
pub fn size(path: &str) -> f32 {
    number(root().pointer("/kich_thuoc").and_then(|k| k.pointer(path)), path)
}

fn number(value: Option<&Value>, path: &str) -> f32 {
    value.and_then(Value::as_f64).unwrap_or_else(|| panic!("ui/ui.json thiếu kích thước {path}")) as f32
}

pub fn list(path: &str) -> &'static [Value] {
    root().pointer(path).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

pub fn field(item: &'static Value, key: &str) -> &'static str {
    item[key].as_str().unwrap_or("")
}

#[test]
fn ui_json_is_complete() {
    assert_eq!(list("/cai_dat/trang").len(), 5);
    assert_eq!(list("/cai_dat/chung").len(), 8);
    assert_eq!(list("/menu_them").len(), 10);
    assert_eq!(t("/sidebar/mo"), "Mở");
    for path in [
        "/thanh_tren/cao", "/thanh_tren/le_doc", "/thanh_tren/o_id_game", "/thanh_tren/cach_nut",
        "/thanh_tren/nut/luu_game", "/thanh_tren/nut/tra_ra", "/thanh_tren/nut/render", "/thanh_tren/nut/tai_khoan",
        "/thanh_tren/nut/luoi_tu_dong", "/thanh_tren/nut/luoi", "/thanh_tren/nut/nhat_ky",
        "/thanh_tren/nut/cai_dat", "/dau_o/cao", "/sidebar/le", "/sidebar/nut_cao",
        "/sidebar/nut_hang_hai_cao", "/the/cao", "/the/nut_cao", "/cai_dat/rong", "/cai_dat/cao",
        "/cai_dat/menu_rong", "/cai_dat/dong_cao", "/cai_dat/dong_don_cao", "/cai_dat/cach_dong",
    ] {
        assert!(size(path) > 0.0, "{path}");
    }
    assert_eq!(list("/kich_thuoc/sidebar/rong").len(), list("/cai_dat/giao_dien/ten_rong").len());
}
