use std::process::Command;

fn cmd_out(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?;
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn lock_version(lock: &str, pkg: &str) -> String {
    let needle = format!("name = \"{pkg}\"");
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == needle {
            for next in lines.by_ref() {
                let t = next.trim();
                if let Some(v) = t
                    .strip_prefix("version = \"")
                    .and_then(|s| s.strip_suffix('"'))
                {
                    return v.to_string();
                }
                if t.starts_with("[[package]]") {
                    break;
                }
            }
        }
    }
    "unknown".into()
}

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

    println!("cargo:rerun-if-changed=../../Cargo.lock");
    println!("cargo:rerun-if-changed=../../.git/HEAD");

    let git_commit =
        cmd_out("git", &["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let rustc_ver = cmd_out("rustc", &["--version"]).unwrap_or_else(|| "unknown".into());
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "unknown".into());
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_else(|_| "unknown".into());
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_else(|_| "unknown".into());

    println!("cargo:rustc-env=CLIPX_GIT_COMMIT={git_commit}");
    println!("cargo:rustc-env=CLIPX_RUSTC_VERSION={rustc_ver}");
    println!("cargo:rustc-env=CLIPX_BUILD_PROFILE={profile}");
    println!("cargo:rustc-env=CLIPX_TARGET_ARCH={arch}");
    println!("cargo:rustc-env=CLIPX_TARGET_OS={os}");

    let lock = std::fs::read_to_string("../../../Cargo.lock").unwrap_or_default();
    println!(
        "cargo:rustc-env=CLIPX_VER_GPUI={}",
        lock_version(&lock, "gpui")
    );
    println!(
        "cargo:rustc-env=CLIPX_VER_GPUI_COMPONENT={}",
        lock_version(&lock, "gpui-component")
    );
    println!(
        "cargo:rustc-env=CLIPX_VER_TOKIO={}",
        lock_version(&lock, "tokio")
    );
    println!(
        "cargo:rustc-env=CLIPX_VER_RUSQLITE={}",
        lock_version(&lock, "rusqlite")
    );
}
