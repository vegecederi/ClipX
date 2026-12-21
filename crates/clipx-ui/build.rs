fn main() {
    // Fedora separates the linker name from the runtime library. Use the
    // installed ABI on native builds if only the versioned file exists.
    #[cfg(target_os = "linux")]
    if std::env::var("HOST") == std::env::var("TARGET") {
        let lib = std::path::Path::new("/usr/lib64/libxkbcommon-x11.so");
        let runtime = lib.with_extension("so.0");
        if !lib.exists() && runtime.is_file() {
            let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
            let link = dir.join("libxkbcommon-x11.so");
            if !link.exists() {
                std::os::unix::fs::symlink(runtime, link).unwrap();
            }
            println!("cargo:rustc-link-search=native={}", dir.display());
        }
    }
}
