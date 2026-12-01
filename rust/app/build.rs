//! Embeds the app icon in the Windows executable, so Explorer, the taskbar and Alt+Tab show it.
//! The icon is rust/app/assets/icon/etcherust.ico (made from the logo's badge).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/etcherust.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winres::WindowsResource::new();
        resource.set_icon("assets/icon/etcherust.ico");
        resource.compile().expect("embed the app icon in the executable");
    }
}
