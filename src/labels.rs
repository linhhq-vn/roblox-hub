//! Nhãn, menu và danh sách cài đặt đọc từ ui/ui.json (nhúng lúc build). Web demo đọc cùng file.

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
    assert_eq!(list("/menu_them").len(), 7);
    assert_eq!(t("/sidebar/mo"), "Mở");
}
