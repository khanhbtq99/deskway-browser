// Gắn icon vào Deskway.exe để Windows hiện đúng icon ở thanh tác vụ, Explorer và lối tắt.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon/deskway.ico");
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon/deskway.ico");
            res.set("FileDescription", "Deskway");
            res.set("ProductName", "Deskway");
            if let Err(e) = res.compile() {
                println!("cargo:warning=Không gắn được icon: {e}");
            }
        }
    }
}
