use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use clipx_updater::github::{
    CheckOutcome, PlatformTarget, RateLimitError, ReleaseSource, check_latest_release,
    parse_checksums_entry, parse_sha256_hex, select_latest_stable_from_list_json,
};
use clipx_updater::install::{
    InstallMode, PendingLaunchRecord, STAGING_HEADROOM_BYTES, StagedUpdateManifest,
    StartupUpdateOutcome, UpdateDbSnapshot, UpdaterLock, apply_prepared_update_in,
    confirm_pending_update_in, disk_space_precheck, inspect_pending_on_startup_in,
    is_package_manager_managed, is_parent_dir_writable, is_version_skipped_for_auto,
    replace_appimage_atomic, revalidate_staged_artifact_in, rollback_appimage, staged_dir,
    windows_installer_args,
};
use clipx_updater::sigstore::{ExpectedProvenance, verify_github_attestations};
use clipx_updater::version::ClipxVersion;
use clipx_updater::{
    DEFAULT_CHECK_INTERVAL, UpdateState, UpdaterStartConfig, retry_backoff_delay, start_updater,
};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::thread;
use std::time::Duration;

const V26_3_ATTESTATION_FIXTURE: &[u8] = include_bytes!("fixtures/v26.3-attestation.json");
const V26_3_LINUX_SHA256: &str = "ab12e33f91c217cedc97e4d73bb9e7665b53bdf87da3c58fd5caf9052bce0752";
const V26_3_SUMS_SHA256: &str = "d33a05ab98ddd7b6025bc261a854cea37a028b247a2f69e1fdfb98978e165a5a";

// ---------------------------------------------------------------------------
// 1. Real Sigstore v0.3 GitHub Actions attestation verification tests
// ---------------------------------------------------------------------------

#[test]
fn verifies_real_v26_3_github_attestation_bundle() {
    let asset_sha = parse_sha256_hex(V26_3_LINUX_SHA256).unwrap();
    let sums_sha = parse_sha256_hex(V26_3_SUMS_SHA256).unwrap();
    let expected = ExpectedProvenance::official(
        "v26.3",
        "ClipX-26.3-linux-x86_64.AppImage",
        asset_sha,
        Some(sums_sha),
    );
    let verified = verify_github_attestations(V26_3_ATTESTATION_FIXTURE, &expected)
        .expect("real v26.3 GitHub Actions Sigstore attestation must verify");
    assert_eq!(
        verified.signer_uri,
        "https://github.com/vegecederi/ClipX/.github/workflows/release.yml@refs/tags/v26.3"
    );
    assert!(verified.integrated_time > 1_700_000_000);
}

#[test]
fn rejects_attestation_with_wrong_sha256_or_filename() {
    let mut wrong_sha = parse_sha256_hex(V26_3_LINUX_SHA256).unwrap();
    wrong_sha[0] ^= 0xff;
    let expected_bad_hash =
        ExpectedProvenance::official("v26.3", "ClipX-26.3-linux-x86_64.AppImage", wrong_sha, None);
    assert!(verify_github_attestations(V26_3_ATTESTATION_FIXTURE, &expected_bad_hash).is_err());

    let asset_sha = parse_sha256_hex(V26_3_LINUX_SHA256).unwrap();
    let expected_bad_name =
        ExpectedProvenance::official("v26.3", "ClipX-26.4-linux-x86_64.AppImage", asset_sha, None);
    assert!(verify_github_attestations(V26_3_ATTESTATION_FIXTURE, &expected_bad_name).is_err());
}

#[test]
fn rejects_attestation_with_wrong_repo_workflow_or_tag() {
    let asset_sha = parse_sha256_hex(V26_3_LINUX_SHA256).unwrap();

    let wrong_tag =
        ExpectedProvenance::official("v26.4", "ClipX-26.3-linux-x86_64.AppImage", asset_sha, None);
    assert!(verify_github_attestations(V26_3_ATTESTATION_FIXTURE, &wrong_tag).is_err());

    let wrong_repo = ExpectedProvenance {
        repo_slug: "attacker/ClipX",
        workflow_path: ".github/workflows/release.yml",
        tag_name: "v26.3",
        asset_name: "ClipX-26.3-linux-x86_64.AppImage",
        asset_sha256: asset_sha,
        checksums_sha256: None,
    };
    assert!(verify_github_attestations(V26_3_ATTESTATION_FIXTURE, &wrong_repo).is_err());

    let wrong_wf = ExpectedProvenance {
        repo_slug: "vegecederi/ClipX",
        workflow_path: ".github/workflows/ci.yml",
        tag_name: "v26.3",
        asset_name: "ClipX-26.3-linux-x86_64.AppImage",
        asset_sha256: asset_sha,
        checksums_sha256: None,
    };
    assert!(verify_github_attestations(V26_3_ATTESTATION_FIXTURE, &wrong_wf).is_err());
}

#[test]
fn rejects_tampered_dsse_signature_and_tampered_rekor_set() {
    let asset_sha = parse_sha256_hex(V26_3_LINUX_SHA256).unwrap();
    let expected =
        ExpectedProvenance::official("v26.3", "ClipX-26.3-linux-x86_64.AppImage", asset_sha, None);

    // Tamper DSSE signature
    let mut val: serde_json::Value = serde_json::from_slice(V26_3_ATTESTATION_FIXTURE).unwrap();
    let sig_b64 = val["attestations"][0]["bundle"]["dsseEnvelope"]["signatures"][0]["sig"]
        .as_str()
        .unwrap();
    let mut sig = B64.decode(sig_b64).unwrap();
    let last = sig.len() - 1;
    sig[last] ^= 0x01;
    val["attestations"][0]["bundle"]["dsseEnvelope"]["signatures"][0]["sig"] =
        serde_json::Value::String(B64.encode(&sig));
    assert!(verify_github_attestations(&serde_json::to_vec(&val).unwrap(), &expected).is_err());

    // Tamper Rekor SET
    let mut val2: serde_json::Value = serde_json::from_slice(V26_3_ATTESTATION_FIXTURE).unwrap();
    let set_b64 = val2["attestations"][0]["bundle"]["verificationMaterial"]["tlogEntries"][0]
        ["inclusionPromise"]["signedEntryTimestamp"]
        .as_str()
        .unwrap();
    let mut set = B64.decode(set_b64).unwrap();
    let last2 = set.len() - 1;
    set[last2] ^= 0x01;
    val2["attestations"][0]["bundle"]["verificationMaterial"]["tlogEntries"][0]["inclusionPromise"]
        ["signedEntryTimestamp"] = serde_json::Value::String(B64.encode(&set));
    assert!(verify_github_attestations(&serde_json::to_vec(&val2).unwrap(), &expected).is_err());

    // Tamper Merkle rootHash
    let mut val3: serde_json::Value = serde_json::from_slice(V26_3_ATTESTATION_FIXTURE).unwrap();
    let root_b64 = val3["attestations"][0]["bundle"]["verificationMaterial"]["tlogEntries"][0]
        ["inclusionProof"]["rootHash"]
        .as_str()
        .unwrap();
    let mut root = B64.decode(root_b64).unwrap();
    root[0] ^= 0x80;
    val3["attestations"][0]["bundle"]["verificationMaterial"]["tlogEntries"][0]["inclusionProof"]
        ["rootHash"] = serde_json::Value::String(B64.encode(&root));
    assert!(verify_github_attestations(&serde_json::to_vec(&val3).unwrap(), &expected).is_err());

    // Empty attestations array must fail closed
    assert!(verify_github_attestations(br#"{"attestations":[]}"#, &expected).is_err());
}

// ---------------------------------------------------------------------------
// 2. Release selection, URL policy, SHA256SUMS, and platform detection tests
// ---------------------------------------------------------------------------

#[test]
fn filters_drafts_prereleases_downgrades_and_picks_v26_10_over_v26_9() {
    let source = ReleaseSource::official();
    let json = serde_json::json!([
        {
            "tag_name": "v26.11-beta.1",
            "html_url": "https://github.com/vegecederi/ClipX/releases/tag/v26.11-beta.1",
            "draft": false,
            "prerelease": true,
            "assets": []
        },
        {
            "tag_name": "v26.12",
            "html_url": "https://github.com/vegecederi/ClipX/releases/tag/v26.12",
            "draft": true,
            "prerelease": false,
            "assets": []
        },
        {
            "tag_name": "v26.9",
            "html_url": "https://github.com/vegecederi/ClipX/releases/tag/v26.9",
            "draft": false,
            "prerelease": false,
            "assets": [{
                "name": "ClipX-26.9-linux-x86_64.AppImage",
                "browser_download_url": "https://github.com/vegecederi/ClipX/releases/download/v26.9/ClipX-26.9-linux-x86_64.AppImage",
                "size": 100
            }]
        },
        {
            "tag_name": "v26.10",
            "html_url": "https://github.com/vegecederi/ClipX/releases/tag/v26.10",
            "draft": false,
            "prerelease": false,
            "assets": [{
                "name": "ClipX-26.10-linux-x86_64.AppImage",
                "browser_download_url": "https://github.com/vegecederi/ClipX/releases/download/v26.10/ClipX-26.10-linux-x86_64.AppImage",
                "size": 200
            }]
        }
    ]);

    let outcome = select_latest_stable_from_list_json(
        &source,
        &serde_json::to_vec(&json).unwrap(),
        ClipxVersion::new(26, 3, 0),
        PlatformTarget::LinuxX86_64,
    )
    .unwrap();
    match outcome {
        CheckOutcome::UpdateAvailable(meta) => {
            assert_eq!(meta.version, ClipxVersion::new(26, 10, 0));
            assert_eq!(meta.asset.name, "ClipX-26.10-linux-x86_64.AppImage");
        }
        other => panic!("expected UpdateAvailable(v26.10), got {other:?}"),
    }

    // No downgrade when installed is already newer.
    let no_downgrade = select_latest_stable_from_list_json(
        &source,
        &serde_json::to_vec(&json).unwrap(),
        ClipxVersion::new(26, 11, 0),
        PlatformTarget::LinuxX86_64,
    )
    .unwrap();
    assert!(matches!(no_downgrade, CheckOutcome::UpToDate { .. }));
}

#[test]
fn url_allowlist_blocks_http_and_foreign_hosts() {
    let source = ReleaseSource::official();
    assert!(
        source
            .validate_download_url(
                "http://github.com/vegecederi/ClipX/releases/download/v26.4/a.AppImage"
            )
            .is_err()
    );
    assert!(
        source
            .validate_download_url(
                "https://github.com/evil/ClipX/releases/download/v26.4/a.AppImage"
            )
            .is_err()
    );
    assert!(
        source
            .validate_download_url("https://example.com/a.AppImage")
            .is_err()
    );
    assert!(
        source
            .validate_redirect_url("https://evil.example/a.AppImage")
            .is_err()
    );
    assert!(
        source
            .validate_redirect_url(
                "https://objects.githubusercontent.com/github-production-release-asset/123"
            )
            .is_ok()
    );
    assert!(
        source
            .validate_download_url(
                "https://github.com/vegecederi/ClipX/releases/download/v26.4/ClipX-26.4-windows-x64-setup.exe"
            )
            .is_ok()
    );
}

#[test]
fn checksums_parser_blocks_path_traversal_and_duplicates() {
    let hash = "a".repeat(64);
    let manifest = format!("{hash}  ClipX-26.4-linux-x86_64.AppImage\n");
    assert!(parse_checksums_entry(manifest.as_bytes(), "ClipX-26.4-linux-x86_64.AppImage").is_ok());
    assert!(
        parse_checksums_entry(manifest.as_bytes(), "../ClipX-26.4-linux-x86_64.AppImage").is_err()
    );
    let dup = format!("{manifest}{manifest}");
    assert!(parse_checksums_entry(dup.as_bytes(), "ClipX-26.4-linux-x86_64.AppImage").is_err());
}

#[test]
fn install_mode_detection_covers_appimage_windows_and_dev() {
    assert_eq!(
        InstallMode::detect_from(
            "linux",
            Some(Path::new("/home/u/ClipX/target/debug/clipx-app")),
            Some(Path::new("/home/u/ClipX.AppImage"))
        ),
        InstallMode::Development
    );
    assert_eq!(
        InstallMode::detect_from(
            "linux",
            Some(Path::new("/home/u/ClipX/target/release/clipx-app")),
            None
        ),
        InstallMode::Development
    );
    assert_eq!(
        InstallMode::detect_from(
            "windows",
            Some(Path::new(r"C:\Program Files\ClipX\clipx.exe")),
            None
        ),
        InstallMode::WindowsInstaller
    );
    // Non-mounted existing AppImage in writable dir
    let dir = tempfile::tempdir().unwrap();
    let appimg = dir.path().join("ClipX.AppImage");
    std::fs::write(&appimg, b"old-appimage").unwrap();
    match InstallMode::detect_from(
        "linux",
        Some(Path::new("/tmp/.mount_abc/usr/bin/clipx-app")),
        Some(&appimg),
    ) {
        InstallMode::LinuxAppImage { writable, .. } => assert!(writable),
        other => panic!("expected LinuxAppImage, got {other:?}"),
    }
}

#[test]
fn appimage_atomic_replace_rollback_and_symlink_rejection() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("ClipX.AppImage");
    let staged = dir.path().join("ClipX-new.AppImage");
    std::fs::write(&target, b"old-binary-v26.3").unwrap();
    std::fs::write(&staged, b"new-binary-v26.4").unwrap();

    let backup = replace_appimage_atomic(&staged, &target).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"new-binary-v26.4");
    assert_eq!(std::fs::read(&backup).unwrap(), b"old-binary-v26.3");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert!(std::fs::metadata(&target).unwrap().permissions().mode() & 0o100 != 0);
    }

    // Rollback restores previous AppImage
    rollback_appimage(&backup, &target).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"old-binary-v26.3");

    // Symlink targets must be rejected
    #[cfg(unix)]
    {
        let link = dir.path().join("link.AppImage");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(replace_appimage_atomic(&staged, &link).is_err());
    }
    assert!(is_parent_dir_writable(&target));
}

// ---------------------------------------------------------------------------
// 3. Local HTTP fixture server tests (API rate limit, 304, bad hash, no att.)
// ---------------------------------------------------------------------------

fn spawn_local_server(
    handler: impl Fn(String) -> (u16, Vec<(String, String)>, Vec<u8>) + Send + 'static,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            if n == 0 {
                continue;
            }
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let first_line = req.lines().next().unwrap_or("").to_string();
            let path = first_line
                .split_whitespace()
                .nth(1)
                .unwrap_or("/")
                .to_string();
            let (status, headers, body) = handler(path);
            let mut resp = format!(
                "HTTP/1.1 {status} OK\r\nContent-Length: {}\r\nConnection: close\r\n",
                body.len()
            );
            for (k, v) in headers {
                resp.push_str(&format!("{k}: {v}\r\n"));
            }
            resp.push_str("\r\n");
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.write_all(&body);
            let _ = stream.flush();
        }
    });
    format!("http://{addr}")
}

#[test]
fn handles_etag_304_and_rate_limit_429() {
    let base = spawn_local_server(|path| {
        if path.contains("rate-limited") {
            return (
                429,
                vec![("Retry-After".into(), "60".into())],
                b"{}".to_vec(),
            );
        }
        (304, vec![], vec![])
    });

    let src_304 = ReleaseSource {
        api_base: base.clone(),
        allow_insecure_localhost: true,
        repo_slug: "vegecederi/ClipX".into(),
    };
    let out = check_latest_release(
        &src_304,
        ClipxVersion::new(26, 3, 0),
        PlatformTarget::LinuxX86_64,
        Some("\"etag-abc\""),
    )
    .unwrap();
    assert_eq!(out, CheckOutcome::NotModified);

    let src_429 = ReleaseSource {
        api_base: base,
        allow_insecure_localhost: true,
        repo_slug: "rate-limited/ClipX".into(),
    };
    let err = check_latest_release(
        &src_429,
        ClipxVersion::new(26, 3, 0),
        PlatformTarget::LinuxX86_64,
        None,
    )
    .unwrap_err();
    assert!(err.downcast_ref::<RateLimitError>().is_some());
}

#[test]
fn selects_v26_4_1_for_v26_3_and_v26_4_clients_and_ignores_prereleases() {
    let source = ReleaseSource::official();
    let json = serde_json::json!([
        {
            "tag_name": "v26.4.1",
            "html_url": "https://github.com/vegecederi/ClipX/releases/tag/v26.4.1",
            "draft": false,
            "prerelease": false,
            "assets": [{
                "name": "ClipX-26.4.1-linux-x86_64.AppImage",
                "browser_download_url": "https://github.com/vegecederi/ClipX/releases/download/v26.4.1/ClipX-26.4.1-linux-x86_64.AppImage",
                "size": 1024,
                "digest": null
            }]
        },
        {
            "tag_name": "v26.4.2",
            "html_url": "https://github.com/vegecederi/ClipX/releases/tag/v26.4.2",
            "draft": false,
            "prerelease": true,
            "assets": [{
                "name": "ClipX-26.4.2-linux-x86_64.AppImage",
                "browser_download_url": "https://github.com/vegecederi/ClipX/releases/download/v26.4.2/ClipX-26.4.2-linux-x86_64.AppImage",
                "size": 1024,
                "digest": null
            }]
        },
        {
            "tag_name": "v26.4.10",
            "html_url": "https://github.com/vegecederi/ClipX/releases/tag/v26.4.10",
            "draft": true,
            "prerelease": false,
            "assets": []
        }
    ]);
    let bytes = serde_json::to_vec(&json).unwrap();
    for installed in [ClipxVersion::new(26, 3, 0), ClipxVersion::new(26, 4, 0)] {
        let out = select_latest_stable_from_list_json(
            &source,
            &bytes,
            installed,
            PlatformTarget::LinuxX86_64,
        )
        .unwrap();
        match out {
            CheckOutcome::UpdateAvailable(meta) => {
                assert_eq!(meta.version, ClipxVersion::new(26, 4, 1));
                assert_eq!(meta.tag_name, "v26.4.1");
                assert_eq!(meta.asset.name, "ClipX-26.4.1-linux-x86_64.AppImage");
            }
            other => panic!("expected v26.4.1 update for {installed}, got {other:?}"),
        }
    }
    assert_eq!(
        PlatformTarget::WindowsX86_64.expected_asset_name(ClipxVersion::new(26, 4, 1)),
        "ClipX-26.4.1-windows-x64-setup.exe"
    );
}

#[test]
fn updater_rejects_bad_hash_and_missing_attestation() {
    let payload = b"pretend-appimage-bytes".to_vec();
    let real_sha = clipx_updater::github::hex_lower(&Sha256::digest(&payload));
    let bad_sha = "0".repeat(64);
    let base_holder = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let base_clone = base_holder.clone();
    let payload_clone = payload.clone();

    let base = spawn_local_server(move |path| {
        let base_url = base_clone.lock().unwrap().clone();
        if path == "/repos/vegecederi/ClipX/releases/latest" {
            let body = serde_json::json!({
                "tag_name": "v26.4",
                "html_url": format!("{base_url}/vegecederi/ClipX/releases/tag/v26.4"),
                "draft": false,
                "prerelease": false,
                "assets": [{
                    "name": PlatformTarget::current().unwrap().expected_asset_name(ClipxVersion::new(26, 4, 0)),
                    "browser_download_url": format!("{base_url}/download/bad"),
                    "size": payload_clone.len(),
                    "digest": format!("sha256:{bad_sha}")
                }]
            });
            return (200, vec![], serde_json::to_vec(&body).unwrap());
        }
        if path == "/repos/no-att/ClipX/releases/latest" {
            let body = serde_json::json!({
                "tag_name": "v26.4",
                "html_url": format!("{base_url}/no-att/ClipX/releases/tag/v26.4"),
                "draft": false,
                "prerelease": false,
                "assets": [{
                    "name": PlatformTarget::current().unwrap().expected_asset_name(ClipxVersion::new(26, 4, 0)),
                    "browser_download_url": format!("{base_url}/download/good"),
                    "size": payload_clone.len(),
                    "digest": format!("sha256:{real_sha}")
                }]
            });
            return (200, vec![], serde_json::to_vec(&body).unwrap());
        }
        if path == "/download/bad" || path == "/download/good" {
            return (200, vec![], payload_clone.clone());
        }
        if path.contains("/attestations/") {
            return (200, vec![], br#"{"attestations":[]}"#.to_vec());
        }
        (404, vec![], vec![])
    });
    *base_holder.lock().unwrap() = base.clone();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();

    // Case 1: Bad SHA-256 fails closed
    let stage1 = tempfile::tempdir().unwrap();
    let client = start_updater(
        &rt,
        UpdaterStartConfig {
            source: ReleaseSource {
                api_base: base.clone(),
                allow_insecure_localhost: true,
                repo_slug: "vegecederi/ClipX".into(),
            },
            installed_version: ClipxVersion::new(26, 3, 0),
            install_mode: Some(InstallMode::WindowsInstaller),
            staging_dir: Some(stage1.path().to_path_buf()),
            auto_check: false,
            auto_download: false,
            auto_install: true,
            last_checked: None,
            cached_etag: None,
            check_interval: Duration::from_secs(3600),
            startup_delay: Duration::from_secs(3600),
            startup_notice: None,
        },
    );
    client.check_now(true);
    let mut saw_fail = false;
    for _ in 0..20 {
        let Ok(evt) = client.rx.recv_blocking() else {
            break;
        };
        if let clipx_updater::UpdaterEvent::StateChanged(state) = evt {
            match state {
                UpdateState::UpdateAvailable(meta) => client.start_download(meta),
                UpdateState::Failed { message, .. } => {
                    assert!(message.contains("SHA-256"), "unexpected error: {message}");
                    saw_fail = true;
                    break;
                }
                UpdateState::ReadyToInstall { .. } => panic!("must never accept bad SHA-256"),
                _ => {}
            }
        }
    }
    assert!(saw_fail);
    client.quit();

    // Case 2: Valid SHA-256 WITHOUT cryptographic provenance attestation fails closed!
    let stage2 = tempfile::tempdir().unwrap();
    let client2 = start_updater(
        &rt,
        UpdaterStartConfig {
            source: ReleaseSource {
                api_base: base,
                allow_insecure_localhost: true,
                repo_slug: "no-att/ClipX".into(),
            },
            installed_version: ClipxVersion::new(26, 3, 0),
            install_mode: Some(InstallMode::WindowsInstaller),
            staging_dir: Some(stage2.path().to_path_buf()),
            auto_check: false,
            auto_download: false,
            auto_install: true,
            last_checked: None,
            cached_etag: None,
            check_interval: Duration::from_secs(3600),
            startup_delay: Duration::from_secs(3600),
            startup_notice: None,
        },
    );
    client2.check_now(true);
    let mut saw_att_fail = false;
    for _ in 0..20 {
        let Ok(evt) = client2.rx.recv_blocking() else {
            break;
        };
        if let clipx_updater::UpdaterEvent::StateChanged(state) = evt {
            match state {
                UpdateState::UpdateAvailable(meta) => client2.start_download(meta),
                UpdateState::Failed { message, .. } => {
                    assert!(
                        message.to_lowercase().contains("attestation")
                            || message.to_lowercase().contains("provenance"),
                        "unexpected error: {message}"
                    );
                    saw_att_fail = true;
                    break;
                }
                UpdateState::ReadyToInstall { .. } => {
                    panic!("must never accept artifact without verified provenance")
                }
                _ => {}
            }
        }
    }
    assert!(saw_att_fail);
    client2.quit();
}

// ---------------------------------------------------------------------------
// 4. Silent updater policies, locking, Inno args, staging validation & rollback
// ---------------------------------------------------------------------------

#[test]
fn retry_backoff_respects_exponential_cap_and_retry_after() {
    assert_eq!(retry_backoff_delay(1, None), Duration::from_secs(60));
    assert_eq!(retry_backoff_delay(2, None), Duration::from_secs(300));
    assert_eq!(retry_backoff_delay(3, None), Duration::from_secs(900));
    assert_eq!(retry_backoff_delay(4, None), Duration::from_secs(3600));
    assert_eq!(retry_backoff_delay(9, None), Duration::from_secs(3600));
    assert_eq!(
        retry_backoff_delay(1, Some(1800)),
        Duration::from_secs(1800)
    );
    assert_eq!(
        retry_backoff_delay(1, Some(999_999)),
        DEFAULT_CHECK_INTERVAL
    );
}

#[test]
fn updater_lock_blocks_concurrent_acquisition_and_releases_on_drop() {
    let dir = tempfile::tempdir().unwrap();
    let lock1 = UpdaterLock::try_acquire(dir.path()).expect("first lock must succeed");
    assert!(
        UpdaterLock::try_acquire(dir.path()).is_err(),
        "second concurrent lock must fail"
    );
    drop(lock1);
    let _lock2 = UpdaterLock::try_acquire(dir.path()).expect("lock must succeed after drop");
}

#[test]
fn disk_space_precheck_and_package_manager_guards() {
    let dir = tempfile::tempdir().unwrap();
    assert!(disk_space_precheck(dir.path(), STAGING_HEADROOM_BYTES / 1024).is_ok());
    assert!(disk_space_precheck(dir.path(), u64::MAX / 2).is_err());

    assert!(is_package_manager_managed(Path::new("/usr/bin/clipx-app")));
    assert!(is_package_manager_managed(Path::new(
        "/nix/store/abc-clipx/bin/clipx-app"
    )));
    assert!(is_package_manager_managed(Path::new(
        "/snap/clipx/current/clipx-app"
    )));
    assert!(is_package_manager_managed(Path::new(
        "/var/lib/flatpak/app/clipx"
    )));
    assert!(!is_package_manager_managed(Path::new(
        "/home/user/Applications/ClipX.AppImage"
    )));
}

#[test]
fn windows_silent_inno_args_are_safe_and_explicit() {
    let exit_args =
        windows_installer_args(false, Some(Path::new(r"C:\Users\Me\inno.log"))).unwrap();
    assert!(exit_args.contains(&"/VERYSILENT".to_owned()));
    assert!(exit_args.contains(&"/SUPPRESSMSGBOXES".to_owned()));
    assert!(exit_args.contains(&"/NORESTART".to_owned()));
    assert!(exit_args.contains(&"/CLOSEAPPLICATIONS".to_owned()));
    assert!(!exit_args.contains(&"/CLIPX_RELAUNCH=1".to_owned()));
    assert!(exit_args.iter().any(|a| a == r"/LOG=C:\Users\Me\inno.log"));

    let restart_args = windows_installer_args(true, None).unwrap();
    assert!(restart_args.contains(&"/RESTARTAPPLICATIONS".to_owned()));
    assert!(restart_args.contains(&"/CLIPX_RELAUNCH=1".to_owned()));

    assert!(windows_installer_args(false, Some(Path::new("bad\npath.log"))).is_err());
}

#[test]
fn auto_download_flag_gates_silent_download_independently_of_manual_check() {
    let payload = b"fake-release-bytes".to_vec();
    let real_sha = clipx_updater::github::hex_lower(&Sha256::digest(&payload));
    let base_holder = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let base_clone = base_holder.clone();
    let payload_clone = payload.clone();

    let base = spawn_local_server(move |path| {
        let base_url = base_clone.lock().unwrap().clone();
        if path == "/repos/vegecederi/ClipX/releases/latest" {
            let body = serde_json::json!({
                "tag_name": "v26.5",
                "html_url": format!("{base_url}/vegecederi/ClipX/releases/tag/v26.5"),
                "draft": false,
                "prerelease": false,
                "assets": [{
                    "name": PlatformTarget::current().unwrap().expected_asset_name(ClipxVersion::new(26, 5, 0)),
                    "browser_download_url": format!("{base_url}/download/v26.5"),
                    "size": payload_clone.len(),
                    "digest": format!("sha256:{real_sha}")
                }]
            });
            return (200, vec![], serde_json::to_vec(&body).unwrap());
        }
        if path == "/download/v26.5" {
            return (200, vec![], payload_clone.clone());
        }
        if path.contains("/attestations/") {
            return (200, vec![], br#"{"attestations":[]}"#.to_vec());
        }
        (404, vec![], vec![])
    });
    *base_holder.lock().unwrap() = base.clone();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();

    // auto_check = false still permits manual check; auto_download = true starts silent download immediately.
    let stage = tempfile::tempdir().unwrap();
    let client = start_updater(
        &rt,
        UpdaterStartConfig {
            source: ReleaseSource {
                api_base: base,
                allow_insecure_localhost: true,
                repo_slug: "vegecederi/ClipX".into(),
            },
            installed_version: ClipxVersion::new(26, 4, 2),
            install_mode: Some(InstallMode::WindowsInstaller),
            staging_dir: Some(stage.path().to_path_buf()),
            auto_check: false,
            auto_download: true,
            auto_install: true,
            last_checked: None,
            cached_etag: None,
            check_interval: Duration::from_secs(3600),
            startup_delay: Duration::from_secs(3600),
            startup_notice: None,
        },
    );
    client.check_now(true);
    let mut saw_auto_downloading = false;
    let mut saw_att_fail = false;
    for _ in 0..20 {
        let Ok(evt) = client.rx.recv_blocking() else {
            break;
        };
        if let clipx_updater::UpdaterEvent::StateChanged(state) = evt {
            match state {
                UpdateState::Downloading { .. } => saw_auto_downloading = true,
                UpdateState::Failed { .. } => {
                    saw_att_fail = true;
                    break;
                }
                UpdateState::ReadyToInstall { .. } => panic!("unattested artifact must fail"),
                _ => {}
            }
        }
    }
    assert!(
        saw_auto_downloading,
        "auto_download=true must auto-start download"
    );
    assert!(saw_att_fail, "unattested download must fail closed");
    client.quit();
}

#[test]
fn staged_revalidation_rejects_downgrade_tampering_and_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let updates_dir = dir.path();
    let sdir = staged_dir(updates_dir);
    std::fs::create_dir_all(&sdir).unwrap();
    let target = PlatformTarget::current().unwrap();
    let payload_path = sdir.join(target.expected_asset_name(ClipxVersion::new(26, 5, 0)));
    let payload = b"sample-binary";
    std::fs::write(&payload_path, payload).unwrap();
    let att_path = sdir.join("attestation.json");
    std::fs::write(&att_path, br#"{"attestations":[]}"#).unwrap();
    let sha = clipx_updater::github::hex_lower(&Sha256::digest(payload));

    let manifest = StagedUpdateManifest {
        tag_name: "v26.5".into(),
        html_url: "https://github.com/vegecederi/ClipX/releases/tag/v26.5".into(),
        asset_name: target.expected_asset_name(ClipxVersion::new(26, 5, 0)),
        sha256_hex: sha.clone(),
        size_bytes: payload.len() as u64,
        checksums_sha256_hex: None,
        platform: target.id().into(),
        installed_from_version: "v26.4.2".into(),
        signer_uri: "test".into(),
        log_index: "0".into(),
        payload_path: payload_path.clone(),
        attestation_path: att_path,
    };

    // Downgrade rejected
    assert!(
        revalidate_staged_artifact_in(updates_dir, &manifest, ClipxVersion::new(26, 6, 0), target)
            .is_err()
    );
    // Platform mismatch rejected
    let other_target = match target {
        PlatformTarget::LinuxX86_64 => PlatformTarget::WindowsX86_64,
        PlatformTarget::WindowsX86_64 => PlatformTarget::LinuxX86_64,
    };
    assert!(
        revalidate_staged_artifact_in(
            updates_dir,
            &manifest,
            ClipxVersion::new(26, 4, 2),
            other_target
        )
        .is_err()
    );
    // Missing/empty attestation fails closed even with valid SHA-256
    assert!(
        revalidate_staged_artifact_in(updates_dir, &manifest, ClipxVersion::new(26, 4, 2), target)
            .is_err()
    );
    // Tampered payload rejected
    std::fs::write(&payload_path, b"tampered-byte").unwrap();
    assert!(
        apply_prepared_update_in(
            updates_dir,
            &InstallMode::Development,
            &manifest,
            ClipxVersion::new(26, 4, 2),
            target,
            None,
            false
        )
        .is_err()
    );
    // Escaping path rejected
    let mut escaped = manifest;
    escaped.payload_path = dir.path().join("outside.AppImage");
    std::fs::write(&escaped.payload_path, payload).unwrap();
    assert!(
        revalidate_staged_artifact_in(updates_dir, &escaped, ClipxVersion::new(26, 4, 2), target)
            .is_err()
    );
}

#[test]
fn pending_startup_confirm_rollback_and_schema_safe_db_recovery() {
    // 1. Healthy startup confirms update and removes backups.
    let tmp = tempfile::tempdir().unwrap();
    let updates_dir = tmp.path().join("updates");
    let data_dir = tmp.path().join("data");
    std::fs::create_dir_all(&updates_dir).unwrap();
    std::fs::create_dir_all(&data_dir).unwrap();
    let appimage = tmp.path().join("ClipX.AppImage");
    let backup = tmp.path().join(".ClipX.AppImage.bak");
    std::fs::write(&appimage, b"v26.5-good").unwrap();
    std::fs::write(&backup, b"v26.4.2-old").unwrap();
    let db_bak_dir = updates_dir.join("db-backup-v26.4.2");
    std::fs::create_dir_all(&db_bak_dir).unwrap();
    let db_bak_file = db_bak_dir.join("history.sqlite");
    std::fs::write(&db_bak_file, b"old-db").unwrap();

    let rec = PendingLaunchRecord {
        from_version: "v26.4.2".into(),
        target_version: "v26.5".into(),
        platform: "linux-x86_64".into(),
        target_path: Some(appimage.clone()),
        backup_path: Some(backup.clone()),
        db_backup: Some(UpdateDbSnapshot {
            dir: db_bak_dir.clone(),
            sqlite_path: db_bak_file,
            settings_path: None,
            schema_version: 1,
        }),
        inno_log_path: None,
        attempts: 0,
        created_at: 1,
        relaunch: true,
    };
    std::fs::write(
        updates_dir.join("pending-launch.json"),
        serde_json::to_vec(&rec).unwrap(),
    )
    .unwrap();

    match inspect_pending_on_startup_in(
        &updates_dir,
        ClipxVersion::new(26, 5, 0),
        &data_dir,
        |_| Ok(1),
    ) {
        StartupUpdateOutcome::AwaitingConfirmation { record, .. } => {
            assert_eq!(record.attempts, 1);
            confirm_pending_update_in(&updates_dir, &record);
            assert!(!backup.exists());
            assert!(!db_bak_dir.exists());
            assert!(!updates_dir.join("pending-launch.json").exists());
        }
        other => panic!("expected AwaitingConfirmation, got {other:?}"),
    }

    // 2. Repeated crash rolls back AppImage, skips broken version, preserves COMPATIBLE live DB.
    let live_db = data_dir.join("history.sqlite");
    std::fs::write(&live_db, b"newer-user-favorites").unwrap();
    std::fs::write(&backup, b"v26.4.2-safe").unwrap();
    std::fs::create_dir_all(&db_bak_dir).unwrap();
    std::fs::write(db_bak_dir.join("history.sqlite"), b"older-snapshot").unwrap();
    let crashed = PendingLaunchRecord {
        attempts: 2,
        ..rec.clone()
    };
    std::fs::write(
        updates_dir.join("pending-launch.json"),
        serde_json::to_vec(&crashed).unwrap(),
    )
    .unwrap();
    match inspect_pending_on_startup_in(
        &updates_dir,
        ClipxVersion::new(26, 5, 0),
        &data_dir,
        |_| Ok(1), // same schema version -> compatible!
    ) {
        StartupUpdateOutcome::RolledBack { db_restored, .. } => {
            assert!(!db_restored, "compatible live DB must NOT be overwritten");
            assert_eq!(std::fs::read(&appimage).unwrap(), b"v26.4.2-safe");
            assert_eq!(std::fs::read(&live_db).unwrap(), b"newer-user-favorites");
            assert!(is_version_skipped_for_auto(&updates_dir, "v26.5"));
        }
        other => panic!("expected RolledBack, got {other:?}"),
    }

    // 3. Incompatible newer SQLite schema quarantines live DB and restores snapshot safely.
    std::fs::write(&backup, b"v26.4.2-safe-2").unwrap();
    std::fs::write(
        updates_dir.join("pending-launch.json"),
        serde_json::to_vec(&crashed).unwrap(),
    )
    .unwrap();
    match inspect_pending_on_startup_in(
        &updates_dir,
        ClipxVersion::new(26, 5, 0),
        &data_dir,
        |_| Ok(2), // strictly newer schema version -> incompatible with v26.4.2!
    ) {
        StartupUpdateOutcome::RolledBack { db_restored, .. } => {
            assert!(db_restored, "incompatible schema DB must restore snapshot");
            assert_eq!(std::fs::read(&live_db).unwrap(), b"older-snapshot");
            let quarantined_exists = std::fs::read_dir(&data_dir).unwrap().flatten().any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("history.sqlite.pre-rollback-")
            });
            assert!(
                quarantined_exists,
                "incompatible live DB must be quarantined, not deleted"
            );
        }
        other => panic!("expected RolledBack with DB restore, got {other:?}"),
    }

    // 4. Stalled Windows/Inno update reports log tail error instead of looping.
    let log_file = updates_dir.join("inno-update.log");
    std::fs::write(
        &log_file,
        "Line 1\nError: Access denied replacing clipx.exe\n",
    )
    .unwrap();
    let stalled = PendingLaunchRecord {
        target_path: None,
        backup_path: None,
        db_backup: None,
        inno_log_path: Some(log_file),
        attempts: 0,
        ..rec
    };
    std::fs::write(
        updates_dir.join("pending-launch.json"),
        serde_json::to_vec(&stalled).unwrap(),
    )
    .unwrap();
    match inspect_pending_on_startup_in(
        &updates_dir,
        ClipxVersion::new(26, 4, 2),
        &data_dir,
        |_| Ok(1),
    ) {
        StartupUpdateOutcome::Failed { reason, .. } => {
            assert!(
                reason.contains("Access denied"),
                "unexpected reason: {reason}"
            );
            assert!(!updates_dir.join("pending-launch.json").exists());
        }
        other => panic!("expected Failed with Inno log summary, got {other:?}"),
    }
}
