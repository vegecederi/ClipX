#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod framing;

use clipx_core::native_ipc::{
    AppInfoSnapshot, NATIVE_PROTOCOL_VERSION, NativeOp, NativeRequest, NativeResponse,
    validate_http_url,
};
use clipx_platform::IpcError;
use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

const IPC_TIMEOUT: Duration = Duration::from_secs(4);
const LAUNCH_WAIT_TIMEOUT: Duration = Duration::from_secs(15);
const LAUNCH_POLL_INTERVAL: Duration = Duration::from_millis(150);

fn log_stderr(msg: &str) {
    let _ = io::Write::write_all(
        &mut io::stderr(),
        format!("[clipx-native-host] {msg}\n").as_bytes(),
    );
}

/// Resolves trusted candidate paths for the ClipX Desktop executable.
/// Never reads executable paths or arguments from extension messages.
fn resolve_desktop_executable() -> Option<PathBuf> {
    let bin_name = if cfg!(target_os = "windows") {
        "clipx.exe"
    } else {
        "clipx-app"
    };
    // 1. Sibling of clipx-native-host (standard install / Cargo target / AppDir).
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join(bin_name);
        if sibling.is_file() {
            return Some(sibling);
        }
        #[cfg(target_os = "windows")]
        {
            let alt = dir.join("clipx-app.exe");
            if alt.is_file() {
                return Some(alt);
            }
        }
    }
    // 2. Common per-user install locations (AppImage / local bin).
    #[cfg(target_os = "linux")]
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        for candidate in [
            h.join("AppImages/clipx.appimage"),
            h.join(".local/bin/clipx-app"),
            h.join(".local/bin/clipx"),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    // 3. Explicit PATH lookup for trusted binary names only.
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let full = dir.join(bin_name);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

fn spawn_desktop_app(exe: &Path) -> Result<(), String> {
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NO_WINDOW
        cmd.creation_flags(0x0000_0008 | 0x0800_0000);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to start {}: {e}", exe.display()))
}

fn needs_auto_launch(op: &NativeOp) -> bool {
    matches!(
        op,
        NativeOp::SmartDownload { .. } | NativeOp::CustomDownload { .. } | NativeOp::OpenApp
    )
}

async fn wait_for_desktop_ready(data_dir: &Path) -> bool {
    let start = tokio::time::Instant::now();
    let ping = NativeRequest {
        protocol_version: NATIVE_PROTOCOL_VERSION,
        id: "host-launch-ping".into(),
        action: NativeOp::Ping,
    };
    while start.elapsed() < LAUNCH_WAIT_TIMEOUT {
        if let Ok(resp) =
            clipx_platform::send_ipc_request(data_dir, &ping, Duration::from_secs(1)).await
            && resp.ok
        {
            return true;
        }
        tokio::time::sleep(LAUNCH_POLL_INTERVAL).await;
    }
    false
}

fn is_read_only(op: &NativeOp) -> bool {
    matches!(
        op,
        NativeOp::Ping | NativeOp::GetAppInfo | NativeOp::GetTheme
    )
}

async fn send_with_recovery(
    data_dir: &Path,
    req: &NativeRequest,
) -> Result<NativeResponse, IpcError> {
    let first = clipx_platform::send_ipc_request(data_dir, req, IPC_TIMEOUT).await;
    match first {
        Err(IpcError::Disconnected(ref msg)) if is_read_only(&req.action) => {
            log_stderr(&format!(
                "Transient disconnect for read-only {} — retrying once: {msg}",
                req.id
            ));
            tokio::time::sleep(Duration::from_millis(120)).await;
            clipx_platform::send_ipc_request(data_dir, req, IPC_TIMEOUT).await
        }
        other => other,
    }
}

/// Validates and handles a single parsed `NativeRequest`, returning a structured `NativeResponse`.
async fn handle_request(data_dir: &Path, raw: &[u8]) -> NativeResponse {
    let req: NativeRequest = match serde_json::from_slice(raw) {
        Ok(r) => r,
        Err(e) => {
            let id = serde_json::from_slice::<serde_json::Value>(raw)
                .ok()
                .and_then(|v| v.get("id").and_then(|x| x.as_str()).map(str::to_string))
                .unwrap_or_default();
            return NativeResponse::err(
                id,
                "invalid_request",
                format!("Invalid JSON or unknown operation: {e}"),
            );
        }
    };

    if req.id.is_empty() || req.id.len() > 128 {
        return NativeResponse::err("", "invalid_id", "Request ID must be 1..=128 characters");
    }
    if req.protocol_version != NATIVE_PROTOCOL_VERSION {
        return NativeResponse::err(
            req.id,
            "protocol_mismatch",
            format!(
                "Protocol version {} is not supported by ClipX Native Host (expected {})",
                req.protocol_version, NATIVE_PROTOCOL_VERSION
            ),
        );
    }

    // Strictly validate URLs in the native host before ever touching IPC or launching Desktop.
    let validated_req = match &req.action {
        NativeOp::SmartDownload { url } => match validate_http_url(url) {
            Some(clean) => NativeRequest {
                protocol_version: req.protocol_version,
                id: req.id.clone(),
                action: NativeOp::SmartDownload { url: clean },
            },
            None => {
                return NativeResponse::err(
                    req.id,
                    "invalid_url",
                    "Only valid HTTP and HTTPS URLs are supported",
                );
            }
        },
        NativeOp::CustomDownload { url } => match validate_http_url(url) {
            Some(clean) => NativeRequest {
                protocol_version: req.protocol_version,
                id: req.id.clone(),
                action: NativeOp::CustomDownload { url: clean },
            },
            None => {
                return NativeResponse::err(
                    req.id,
                    "invalid_url",
                    "Only valid HTTP and HTTPS URLs are supported",
                );
            }
        },
        _ => req.clone(),
    };

    // First attempt against an already-running desktop instance (with 1 bounded retry for read-only ops).
    match send_with_recovery(data_dir, &validated_req).await {
        Ok(resp) => return resp,
        Err(IpcError::NotRunning) => {
            if !needs_auto_launch(&validated_req.action) {
                return match validated_req.action {
                    NativeOp::Ping | NativeOp::GetAppInfo => NativeResponse::ok_app_info(
                        validated_req.id,
                        AppInfoSnapshot::current(false),
                    ),
                    _ => NativeResponse::err(
                        validated_req.id,
                        "app_not_running",
                        "ClipX desktop application is not running",
                    ),
                };
            }
        }
        Err(IpcError::Disconnected(msg)) => {
            // Never blindly retry mutating download requests when delivery is unknown.
            log_stderr(&format!("IPC disconnected for {}: {msg}", validated_req.id));
            let code = if is_read_only(&validated_req.action) {
                "connection_unavailable"
            } else {
                "ipc_interrupted"
            };
            return NativeResponse::err(validated_req.id, code, msg);
        }
        Err(IpcError::Timeout) => {
            log_stderr(&format!("IPC timed out for {}", validated_req.id));
            return NativeResponse::err(
                validated_req.id,
                "ipc_timeout",
                "Timed out waiting for ClipX desktop response",
            );
        }
        Err(e) => {
            log_stderr(&format!("IPC error for {}: {e}", validated_req.id));
            return NativeResponse::err(validated_req.id, "connection_unavailable", e.to_string());
        }
    }

    // Explicit user action while ClipX is closed: launch trusted executable once and forward request.
    let Some(exe) = resolve_desktop_executable() else {
        return NativeResponse::err(
            validated_req.id,
            "app_not_installed",
            "ClipX desktop executable could not be found",
        );
    };
    log_stderr(&format!("Auto-launching ClipX desktop: {}", exe.display()));
    if let Err(err) = spawn_desktop_app(&exe) {
        return NativeResponse::err(validated_req.id, "launch_failed", err);
    }
    if !wait_for_desktop_ready(data_dir).await {
        return NativeResponse::err(
            validated_req.id,
            "launch_timeout",
            "ClipX was launched but did not become ready in time",
        );
    }

    match clipx_platform::send_ipc_request(data_dir, &validated_req, IPC_TIMEOUT).await {
        Ok(resp) => resp,
        Err(e) => NativeResponse::err(
            validated_req.id,
            "ipc_error",
            format!("ClipX started but failed to handle the request: {e}"),
        ),
    }
}

fn write_response(stdout: &mut impl io::Write, resp: &NativeResponse) {
    match serde_json::to_vec(resp) {
        Ok(bytes) => {
            if let Err(e) = framing::write_frame(stdout, &bytes) {
                log_stderr(&format!("Failed to write response frame: {e}"));
            }
        }
        Err(e) => log_stderr(&format!("Failed to serialize response: {e}")),
    }
}

#[tokio::main]
async fn main() {
    if std::env::args()
        .skip(1)
        .any(|a| a == "--version" || a == "-V")
    {
        log_stderr(&format!(
            "{} (native-host v{NATIVE_PROTOCOL_VERSION})",
            clipx_core::app_version_cli()
        ));
        return;
    }
    let (data_dir, _) = clipx_platform::directories();
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();

    loop {
        match framing::read_frame(&mut stdin) {
            Ok(raw) => {
                let resp = handle_request(&data_dir, &raw).await;
                write_response(&mut stdout, &resp);
            }
            Err(framing::FrameError::Eof) => break,
            Err(framing::FrameError::TooLarge { len, max }) => {
                let resp = NativeResponse::err(
                    "",
                    "message_too_large",
                    format!("Message of {len} bytes exceeds limit of {max} bytes"),
                );
                write_response(&mut stdout, &resp);
                break;
            }
            Err(framing::FrameError::Truncated) => {
                let resp = NativeResponse::err(
                    "",
                    "incomplete_message",
                    "Received an incomplete Native Messaging frame",
                );
                write_response(&mut stdout, &resp);
                break;
            }
            Err(e) => {
                log_stderr(&format!("stdin read error: {e}"));
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clipx_core::native_ipc::MAX_NATIVE_MESSAGE_BYTES;
    use std::io::Cursor;

    #[test]
    fn framing_round_trip_and_errors() {
        let mut buf = Vec::new();
        framing::write_frame(&mut buf, br#"{"ok":true}"#).unwrap();
        let mut reader = Cursor::new(buf);
        let decoded = framing::read_frame(&mut reader).unwrap();
        assert_eq!(decoded, br#"{"ok":true}"#);
        assert!(matches!(
            framing::read_frame(&mut reader),
            Err(framing::FrameError::Eof)
        ));

        // Truncated header
        let mut short = Cursor::new(vec![1u8, 0]);
        assert!(matches!(
            framing::read_frame(&mut short),
            Err(framing::FrameError::Truncated)
        ));

        // Truncated body
        let mut bad_body = Vec::new();
        bad_body.extend_from_slice(&10u32.to_le_bytes());
        bad_body.extend_from_slice(b"hi");
        assert!(matches!(
            framing::read_frame(&mut Cursor::new(bad_body)),
            Err(framing::FrameError::Truncated)
        ));

        // Oversized frame
        let mut huge = Vec::new();
        huge.extend_from_slice(&((MAX_NATIVE_MESSAGE_BYTES as u32) + 1).to_le_bytes());
        assert!(matches!(
            framing::read_frame(&mut Cursor::new(huge)),
            Err(framing::FrameError::TooLarge { .. })
        ));
    }

    #[tokio::test]
    async fn handles_invalid_json_version_mismatch_unknown_op_and_bad_url() {
        let dir = std::env::temp_dir().join(format!("clipx-nh-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let bad_json = handle_request(&dir, b"{nope").await;
        assert!(!bad_json.ok);
        assert_eq!(bad_json.error_code.as_deref(), Some("invalid_request"));

        let unknown_op = handle_request(
            &dir,
            br#"{"protocol_version":1,"id":"u1","op":"exec_shell","cmd":"id"}"#,
        )
        .await;
        assert!(!unknown_op.ok);
        assert_eq!(unknown_op.id, "u1");
        assert_eq!(unknown_op.error_code.as_deref(), Some("invalid_request"));

        let mismatch =
            handle_request(&dir, br#"{"protocol_version":99,"id":"m1","op":"ping"}"#).await;
        assert!(!mismatch.ok);
        assert_eq!(mismatch.error_code.as_deref(), Some("protocol_mismatch"));

        let bad_url = handle_request(
            &dir,
            br#"{"protocol_version":1,"id":"b1","op":"smart_download","url":"file:///etc/passwd"}"#,
        )
        .await;
        assert!(!bad_url.ok);
        assert_eq!(bad_url.error_code.as_deref(), Some("invalid_url"));

        let cli_flag_url = handle_request(
            &dir,
            br#"{"protocol_version":1,"id":"b2","op":"custom_download","url":"--exec=id"}"#,
        )
        .await;
        assert!(!cli_flag_url.ok);
        assert_eq!(cli_flag_url.error_code.as_deref(), Some("invalid_url"));

        // Ping against stopped desktop returns ok with running=false (never auto-launches).
        let ping_req = br#"{"protocol_version":1,"id":"p1","op":"ping"}"#;
        let ping_resp = handle_request(&dir, ping_req).await;
        // Note: if the real desktop happens to be running in $XDG_RUNTIME_DIR, running may be true;
        // either way, ping MUST succeed and echo the request ID.
        assert!(ping_resp.ok);
        assert_eq!(ping_resp.id, "p1");
        assert!(ping_resp.app_info.is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn end_to_end_ipc_protocol_round_trip() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let dir = std::env::temp_dir().join(format!("clipx-nh-e2e-{}", std::process::id()));
        #[cfg(unix)]
        let sock = {
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir.join("clipx.sock")
        };
        #[cfg(windows)]
        let sock = {
            let _ = &dir;
            PathBuf::from(format!(r"\\.\pipe\clipx-nh-e2e-{}", std::process::id()))
        };

        let clipx_platform::SingleInstance::Primary { guard, rx } =
            clipx_platform::acquire_single_instance_at(&rt, sock.clone()).unwrap()
        else {
            panic!("Expected primary IPC listener");
        };

        clipx_platform::set_live_theme_snapshot(
            clipx_core::native_ipc::ThemeSnapshot::from_theme_id(
                clipx_core::theme::ThemeId::TokyoNight,
                Some(0x7aa2f7),
                true,
            ),
        );

        rt.block_on(async {
            let theme_resp = clipx_platform::send_ipc_request_at(
                &sock,
                &NativeRequest {
                    protocol_version: NATIVE_PROTOCOL_VERSION,
                    id: "t1".into(),
                    action: NativeOp::GetTheme,
                },
                Duration::from_secs(2),
            )
            .await
            .unwrap();
            assert!(theme_resp.ok);
            let theme = theme_resp.theme.unwrap();
            assert_eq!(theme.theme_id, "tokyo-night");
            assert!(theme.reduce_motion);

            let smart_resp = clipx_platform::send_ipc_request_at(
                &sock,
                &NativeRequest {
                    protocol_version: NATIVE_PROTOCOL_VERSION,
                    id: "s1".into(),
                    action: NativeOp::SmartDownload {
                        url: "https://www.youtube.com/watch?v=abc123".into(),
                    },
                },
                Duration::from_secs(2),
            )
            .await
            .unwrap();
            assert!(smart_resp.ok);
            assert_eq!(smart_resp.status.as_deref(), Some("accepted"));
            let ev = rx.recv().await.unwrap();
            assert!(matches!(
                ev,
                clipx_platform::TrayEvent::SmartDownloadUrl(u) if u == "https://www.youtube.com/watch?v=abc123"
            ));

            let custom_resp = clipx_platform::send_ipc_request_at(
                &sock,
                &NativeRequest {
                    protocol_version: NATIVE_PROTOCOL_VERSION,
                    id: "c1".into(),
                    action: NativeOp::CustomDownload {
                        url: "https://vimeo.com/123456".into(),
                    },
                },
                Duration::from_secs(2),
            )
            .await
            .unwrap();
            assert!(custom_resp.ok);
            let ev2 = rx.recv().await.unwrap();
            assert!(matches!(
                ev2,
                clipx_platform::TrayEvent::CustomDownloadUrl(u) if u == "https://vimeo.com/123456"
            ));

            // Re-sending the exact same request ID must be deduplicated cleanly.
            let dup_resp = clipx_platform::send_ipc_request_at(
                &sock,
                &NativeRequest {
                    protocol_version: NATIVE_PROTOCOL_VERSION,
                    id: "c1".into(),
                    action: NativeOp::CustomDownload {
                        url: "https://vimeo.com/123456".into(),
                    },
                },
                Duration::from_secs(2),
            )
            .await
            .unwrap();
            assert!(dup_resp.ok);
            assert_eq!(dup_resp.status.as_deref(), Some("duplicate_ignored"));
            assert!(rx.try_recv().is_err());

            // 10 consecutive ping requests must succeed without dropping the listener.
            for i in 0..10 {
                let r = clipx_platform::send_ipc_request_at(
                    &sock,
                    &NativeRequest {
                        protocol_version: NATIVE_PROTOCOL_VERSION,
                        id: format!("seq-{i}"),
                        action: NativeOp::Ping,
                    },
                    Duration::from_secs(2),
                )
                .await
                .unwrap();
                assert!(r.ok);
            }
        });

        drop(guard);
        drop(rt);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
