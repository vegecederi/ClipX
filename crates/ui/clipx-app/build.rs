fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../../packaging/windows/clipx.ico");
        res.set_icon_with_id("../../../packaging/windows/tray.ico", "2");
        res.set("ProductName", "ClipX");
        res.set("FileDescription", "ClipX");
        res.set("LegalCopyright", "Copyright (c) 2026 vegecederi");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon resource: {e}");
        }
    }
    // Windows reserves 1 MB for the main thread, which builds the whole UI, against the
    // usual 8 MB on Linux. Match Linux; this is address space, not committed memory.
    let env = |name| std::env::var(name).unwrap_or_default();
    if env("CARGO_CFG_TARGET_OS") == "windows" {
        let flag = if env("CARGO_CFG_TARGET_ENV") == "msvc" {
            "/STACK:8388608"
        } else {
            "-Wl,--stack,8388608"
        };
        println!("cargo:rustc-link-arg-bins={flag}");
    }
    println!("cargo:rerun-if-changed=../../packaging/windows/clipx.ico");
    println!("cargo:rerun-if-changed=../../packaging/windows/tray.ico");
}
