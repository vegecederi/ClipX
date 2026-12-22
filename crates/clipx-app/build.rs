fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../packaging/windows/clipx.ico");
        res.set("ProductName", "ClipX");
        res.set("FileDescription", "ClipX");
        res.set("LegalCopyright", "Copyright (c) 2026 vegecederi");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon resource: {e}");
        }
    }
    println!("cargo:rerun-if-changed=../../packaging/windows/clipx.ico");
}
