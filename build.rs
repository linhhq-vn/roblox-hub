// Nhúng icon logo vào file .exe (hiện ở Explorer, thanh tiêu đề, taskbar).
fn main() {
    // Thứ tự khớp với Season::icon_id trong src/season.rs. Số 1 là logo thường.
    let seasonal = ["iconNoel", "iconTetHoliday", "iconSummer", "iconTrungThu", "iconHalloween"];
    for name in ["icon"].iter().chain(&seasonal) {
        println!("cargo:rerun-if-changed=assets/{name}.ico");
    }
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        // Explorer lấy logo số 1, các số sau là logo theo mùa.
        res.set_icon("assets/icon.ico");
        for (i, name) in seasonal.iter().enumerate() {
            res.set_icon_with_id(&format!("assets/{name}.ico"), &(i + 2).to_string());
        }
        res.set("ProductName", "Roblox Hub");
        res.set("FileDescription", "Roblox Hub - Multi-window manager");
        if let Err(e) = res.compile() {
            // Không có rc.exe thì vẫn build được, chỉ thiếu icon.
            println!("cargo:warning=Không nhúng được icon: {e}");
        }
    }
}
