// Nhúng icon logo vào file .exe (hiện ở Explorer, thanh tiêu đề, taskbar).
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Roblox Hub");
        res.set("FileDescription", "Roblox Hub - Multi-window manager");
        if let Err(e) = res.compile() {
            // Không có rc.exe thì vẫn build được, chỉ thiếu icon.
            println!("cargo:warning=Không nhúng được icon: {e}");
        }
    }
}
