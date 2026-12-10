//! Build script: on Windows, embeds `assets/pecchi.ico` into the `.exe`, so
//! Explorer, the taskbar and the Desktop / Start-menu shortcuts show
//! Pecchi's mark. Other systems need nothing here.

fn main() {
    println!("cargo:rerun-if-changed=assets/pecchi.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/pecchi.ico");
        if let Err(e) = res.compile() {
            // A missing resource compiler shouldn't stop the build; the exe
            // just gets Windows' default icon.
            println!("cargo:warning=couldn't embed the icon: {e}");
        }
    }
}
