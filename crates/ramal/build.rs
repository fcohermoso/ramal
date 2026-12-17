//! The icon of ramal.exe, which is also the one of its window, and what the
//! Explorer shows in its properties.

fn main() {
    println!("cargo::rerun-if-changed=icons/icon.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("icons/icon.ico")
        .set("ProductName", "Ramal")
        .set("FileDescription", "Ramal")
        .compile()
        .expect("the resources of ramal.exe");
}
