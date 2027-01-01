use clipx_compressor::{
    CompressKind, CompressionConfig, CompressionMode, CompressorEvent, CompressorRequest,
    CompressorState, SizeEstimate, build_compress_args, estimate_compressed_size, reduction_stats,
    resolve_compressed_output_path, start_compressor,
};
use clipx_core::{AccelMode, Settings};
use clipx_media::{FfmpegCapabilities, SourceMediaInfo};
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

fn has_ffmpeg() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success())
        && Command::new("ffprobe")
            .arg("-version")
            .output()
            .is_ok_and(|o| o.status.success())
}

fn pick_fixture_encoder() -> &'static str {
    let out = Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output()
        .expect("list ffmpeg encoders");
    let text = String::from_utf8_lossy(&out.stdout);
    for enc in ["libx264", "libopenh264", "mpeg4"] {
        if text
            .lines()
            .any(|l| l.split_whitespace().nth(1).is_some_and(|n| n == enc))
        {
            return enc;
        }
    }
    "mpeg4"
}

fn gen_video(dir: &Path, name: &str, secs: f32) -> PathBuf {
    let out = dir.join(name);
    let enc = pick_fixture_encoder();
    let st = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            &format!("testsrc=duration={secs}:size=320x240:rate=24"),
            "-f",
            "lavfi",
            "-i",
            &format!("sine=frequency=440:duration={secs}"),
            "-c:v",
            enc,
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&out)
        .status()
        .unwrap();
    assert!(st.success(), "video fixture failed with {enc}");
    out
}

fn gen_wav(dir: &Path, name: &str) -> PathBuf {
    let out = dir.join(name);
    let st = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=2.0",
            "-ar",
            "44100",
            "-ac",
            "2",
        ])
        .arg(&out)
        .status()
        .unwrap();
    assert!(st.success(), "wav fixture failed");
    out
}

fn gen_png(dir: &Path, name: &str) -> PathBuf {
    let out = dir.join(name);
    let st = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=0.1:size=320x240:rate=10",
            "-frames:v",
            "1",
            "-pix_fmt",
            "rgba",
        ])
        .arg(&out)
        .status()
        .unwrap();
    assert!(st.success(), "png fixture failed");
    out
}

async fn wait_finished(
    rx: &async_channel::Receiver<CompressorEvent>,
    expected: usize,
    timeout: Duration,
) -> Vec<clipx_compressor::CompressorJob> {
    let mut latest = std::collections::HashMap::<i64, clipx_compressor::CompressorJob>::new();
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(200), rx.recv()).await {
            Ok(Ok(CompressorEvent::JobUpdated(j))) => {
                latest.insert(j.id, *j);
                let done = latest
                    .values()
                    .filter(|j| {
                        matches!(
                            j.state,
                            CompressorState::Completed
                                | CompressorState::Failed
                                | CompressorState::Cancelled
                        )
                    })
                    .count();
                if done >= expected {
                    break;
                }
            }
            Ok(Ok(_)) => {}
            Ok(Err(_)) => break,
            Err(_) => {}
        }
    }
    latest.into_values().collect()
}

#[test]
fn size_estimate_and_conflict_avoidance_unit() {
    let src = SourceMediaInfo {
        path: PathBuf::from("/tmp/clip.mp4"),
        ext: "mp4".into(),
        has_video: true,
        has_audio: true,
        duration_secs: 10.0,
        size_bytes: 20_000_000,
        ..Default::default()
    };
    let crf_cfg = CompressionConfig::default();
    assert_eq!(
        estimate_compressed_size(&src, &crf_cfg),
        SizeEstimate::Unavailable
    );

    let br_cfg = CompressionConfig {
        video_bitrate: "2M".into(),
        audio_bitrate: "128k".into(),
        ..Default::default()
    };
    assert!(matches!(
        estimate_compressed_size(&src, &br_cfg),
        SizeEstimate::Estimated {
            is_target: false,
            ..
        }
    ));

    let tgt_cfg = CompressionConfig {
        target_size_mb: Some(5.0),
        ..Default::default()
    };
    assert!(matches!(
        estimate_compressed_size(&src, &tgt_cfg),
        SizeEstimate::Estimated {
            is_target: true,
            ..
        }
    ));

    let (pct, saved) = reduction_stats(1000, 400);
    assert!((pct - 60.0).abs() < 0.01);
    assert_eq!(saved, 600);

    let dir = std::env::temp_dir().join(format!("clipx-cmp-conflict-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let p1 = resolve_compressed_output_path(&src.path, &dir, "mp4");
    std::fs::write(&p1, b"x").unwrap();
    let p2 = resolve_compressed_output_path(&src.path, &dir, "mp4");
    assert_ne!(p1, p2);
    assert!(p2.file_name().unwrap().to_string_lossy().contains("(2)"));
    let _ = std::fs::remove_dir_all(&dir);

    let caps = FfmpegCapabilities::default();
    let (args, _, _) = build_compress_args(&src, &p2, &br_cfg, &caps, true);
    assert!(args.iter().any(|a| a == "/tmp/clip.mp4"));
}

#[test]
fn real_ffmpeg_compress_video_audio_batch_rejects_images_and_cancel() {
    if !has_ffmpeg() {
        eprintln!("Skipping real FFmpeg compressor test");
        return;
    }
    let root = std::env::temp_dir().join(format!("clipx-cmp-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let out_dir = root.join("out");
    std::fs::create_dir_all(&root).unwrap();

    let vid = gen_video(&root, "sample.mp4", 1.5);
    let long_vid = gen_video(&root, "long.mp4", 6.0);
    let wav = gen_wav(&root, "tone.wav");
    let png = gen_png(&root, "graphic.png");
    let invalid = root.join("corrupt.mp4");
    std::fs::write(&invalid, b"not a real video").unwrap();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();

    rt.block_on(async {
        let mut settings = Settings::default();
        settings.converter.max_concurrent = 2;
        let client = start_compressor(&rt, settings, root.join("data"));

        // 1. Add batch (video + audio + png + invalid file). Images are refused at intake.
        client
            .tx
            .send(CompressorRequest::AddFiles(
                vec![vid.clone(), wav.clone(), png.clone(), invalid.clone()],
                out_dir.clone(),
            ))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(800)).await;

        client.tx.send(CompressorRequest::StartAll).await.unwrap();
        let jobs = wait_finished(&client.rx, 2, Duration::from_secs(40)).await;
        assert_eq!(
            jobs.len(),
            2,
            "expected 2 valid jobs (png refused at intake, invalid rejected on probe)"
        );
        assert!(
            jobs.iter().all(|j| j.source.path != png),
            "image files must never become compressor jobs"
        );
        for j in &jobs {
            assert_eq!(
                j.state,
                CompressorState::Completed,
                "job failed: {:?}",
                j.error
            );
            let out = j.output_path.as_ref().unwrap();
            assert!(out.is_file());
            assert!(j.final_size_bytes.unwrap_or(0) > 0);
            assert!(j.source.path.is_file(), "original must be preserved");
            if j.kind == CompressKind::Audio {
                assert!(
                    j.final_size_bytes.unwrap() < j.source.size_bytes,
                    "WAV -> compressed audio must be smaller"
                );
            }
        }

        // 2. Re-compress video -> name conflict avoidance
        let vid_job = jobs.iter().find(|j| j.kind == CompressKind::Video).unwrap();
        let first_out = vid_job.output_path.clone().unwrap();
        let mut cfg2 = vid_job.config.clone();
        cfg2.accel_mode = AccelMode::Software;
        cfg2.apply_mode(
            CompressionMode::MaxCompression,
            CompressKind::Video,
            &vid_job.source,
        );
        client
            .tx
            .send(CompressorRequest::StartOne(vid_job.id, Box::new(cfg2)))
            .await
            .unwrap();
        let jobs2 = wait_finished(&client.rx, 1, Duration::from_secs(20)).await;
        let second_out = jobs2[0].output_path.clone().unwrap();
        assert_ne!(first_out, second_out);
        assert!(first_out.is_file() && second_out.is_file());

        // 3. Cancellation leaves zero temp files
        client
            .tx
            .send(CompressorRequest::ClearCompleted)
            .await
            .unwrap();
        client
            .tx
            .send(CompressorRequest::AddFiles(
                vec![long_vid.clone()],
                out_dir.clone(),
            ))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
        client.tx.send(CompressorRequest::StartAll).await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        client.tx.send(CompressorRequest::CancelAll).await.unwrap();
        let cancelled = wait_finished(&client.rx, 1, Duration::from_secs(10)).await;
        assert_eq!(cancelled[0].state, CompressorState::Cancelled);

        let leftover: Vec<_> = std::fs::read_dir(&out_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".clipx-cmp-"))
            .collect();
        assert!(leftover.is_empty(), "leftover temp files: {:?}", leftover);

        client.tx.send(CompressorRequest::Quit).await.unwrap();
    });

    rt.shutdown_timeout(Duration::from_secs(2));
    let _ = std::fs::remove_dir_all(&root);
}
