use clipx_converter::{
    ConversionConfig, ConverterEvent, ConverterRequest, ConverterState, OutputFormat,
    detect_capabilities, start,
};
use clipx_core::{AccelMode, Settings};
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
            .any(|l| l.split_whitespace().nth(1).is_some_and(|name| name == enc))
        {
            return enc;
        }
    }
    "mpeg4"
}

fn generate_fixture(dir: &Path, name: &str, secs: f32) -> PathBuf {
    let out = dir.join(name);
    let enc = pick_fixture_encoder();
    let status = Command::new("ffmpeg")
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
        .expect("spawn ffmpeg for fixture");
    assert!(status.success(), "fixture generation failed with {enc}");
    out
}

async fn wait_for_states(
    rx: &async_channel::Receiver<ConverterEvent>,
    expected_done: usize,
    timeout: Duration,
) -> Vec<clipx_converter::ConverterJob> {
    let mut latest = std::collections::HashMap::<i64, clipx_converter::ConverterJob>::new();
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(200), rx.recv()).await {
            Ok(Ok(ConverterEvent::JobUpdated(j))) => {
                latest.insert(j.id, *j);
                let finished = latest
                    .values()
                    .filter(|j| {
                        matches!(
                            j.state,
                            ConverterState::Completed
                                | ConverterState::Failed
                                | ConverterState::Cancelled
                        )
                    })
                    .count();
                if finished >= expected_done {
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
fn real_ffmpeg_video_audio_remux_batch_and_cancel() {
    if !has_ffmpeg() {
        eprintln!("Skipping real FFmpeg test: ffmpeg/ffprobe not installed");
        return;
    }
    let root = std::env::temp_dir().join(format!("clipx-conv-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let out_dir = root.join("converted");
    std::fs::create_dir_all(&root).unwrap();
    let input = generate_fixture(&root, "sample.mp4", 1.5);
    let long_input = generate_fixture(&root, "long.mp4", 6.0);

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();

    rt.block_on(async {
        let caps = detect_capabilities(Path::new(""), Path::new("")).await;
        assert!(caps.available);
        assert!(caps.supports_format(OutputFormat::Mp4));
        assert!(caps.supports_format(OutputFormat::Mkv));
        assert!(caps.supports_format(OutputFormat::Mp3));

        let mut settings = Settings::default();
        settings.converter.max_concurrent = 2;
        let client = start(&rt, settings, root.join("data"));

        // 0. Real thumbnail extraction & cache reuse
        let info = clipx_converter::probe_media(Path::new(""), Path::new(""), &input)
            .await
            .expect("probe fixture");
        let thumb_dir = root.join("thumbs");
        let t1 =
            clipx_converter::extract_thumbnail(Path::new(""), Path::new(""), &info, &thumb_dir)
                .await
                .expect("extract thumbnail");
        assert!(t1.is_file() && std::fs::metadata(&t1).unwrap().len() > 0);
        let t2 =
            clipx_converter::extract_thumbnail(Path::new(""), Path::new(""), &info, &thumb_dir)
                .await
                .expect("cached thumbnail");
        assert_eq!(t1, t2);

        // 1. Remux MP4 -> MKV (stream copy, preserve original)
        let remux_cfg = ConversionConfig {
            output_format: OutputFormat::Mkv,
            remux_only: true,
            accel_mode: AccelMode::Software,
            output_dir: out_dir.clone(),
            ..Default::default()
        };
        client
            .tx
            .send(ConverterRequest::AddFiles(
                vec![input.clone()],
                remux_cfg.clone(),
            ))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
        client
            .tx
            .send(ConverterRequest::StartAll(remux_cfg))
            .await
            .unwrap();
        let jobs = wait_for_states(&client.rx, 1, Duration::from_secs(20)).await;
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].state,
            ConverterState::Completed,
            "remux failed: {:?}",
            jobs[0].error
        );
        assert!(input.exists(), "original must be preserved");
        let mkv_out = jobs[0].output_path.clone().unwrap();
        assert!(mkv_out.exists());

        // 2. Real audio extraction (MP4 -> MP3)
        let mut mp3_cfg = ConversionConfig {
            output_format: OutputFormat::Mp3,
            accel_mode: AccelMode::Software,
            output_dir: out_dir.clone(),
            ..Default::default()
        };
        mp3_cfg.sanitize_for_format(OutputFormat::Mp3);
        client
            .tx
            .send(ConverterRequest::StartOne(jobs[0].id, mp3_cfg))
            .await
            .unwrap();
        let audio_jobs = wait_for_states(&client.rx, 1, Duration::from_secs(20)).await;
        assert_eq!(
            audio_jobs[0].state,
            ConverterState::Completed,
            "mp3 failed: {:?}",
            audio_jobs[0].error
        );
        assert_eq!(
            audio_jobs[0]
                .output_path
                .as_ref()
                .unwrap()
                .extension()
                .unwrap(),
            "mp3"
        );

        // 3. Batch conversion with independent formats and destinations
        client
            .tx
            .send(ConverterRequest::ClearCompleted)
            .await
            .unwrap();
        let mut batch_cfg = ConversionConfig {
            output_format: OutputFormat::Mkv,
            resolution: "240".into(),
            accel_mode: AccelMode::Software,
            output_dir: out_dir.clone(),
            ..Default::default()
        };
        batch_cfg.sanitize_for_format(OutputFormat::Mkv);
        client
            .tx
            .send(ConverterRequest::AddFiles(
                vec![input.clone(), long_input.clone()],
                batch_cfg.clone(),
            ))
            .await
            .unwrap();
        let mut batch = Vec::new();
        while batch.len() < 2 {
            let event = tokio::time::timeout(Duration::from_secs(10), client.rx.recv())
                .await
                .unwrap()
                .unwrap();
            if let ConverterEvent::JobUpdated(job) = event
                && job.state == ConverterState::Pending
            {
                let mut config = job.config.clone();
                if job.source.path == long_input {
                    config.sanitize_for_format(OutputFormat::Mp3);
                    config.output_dir = root.join("audio");
                    config.audio_bitrate = "128k".into();
                }
                batch.push((job.id, config));
            }
        }
        let duplicate = batch
            .iter()
            .map(|(id, _)| (*id, batch_cfg.clone()))
            .collect();
        client
            .tx
            .send(ConverterRequest::StartBatch(batch))
            .await
            .unwrap();
        // A second submission cannot overwrite a queued or running snapshot.
        client
            .tx
            .send(ConverterRequest::StartBatch(duplicate))
            .await
            .unwrap();
        let batch_jobs = wait_for_states(&client.rx, 2, Duration::from_secs(40)).await;
        assert!(
            batch_jobs
                .iter()
                .all(|j| j.state == ConverterState::Completed),
            "batch failed: {:?}",
            batch_jobs
        );

        for job in &batch_jobs {
            let path = job.output_path.as_ref().unwrap();
            if job.source.path == long_input {
                assert_eq!(path.parent(), Some(root.join("audio").as_path()));
                assert_eq!(path.extension().unwrap(), "mp3");
                assert_eq!(job.config.audio_bitrate, "128k");
            } else {
                assert_eq!(path.parent(), Some(out_dir.as_path()));
                assert_eq!(path.extension().unwrap(), "mkv");
                assert_eq!(job.config.resolution, "240");
            }
        }

        // 4. Cancellation removes temporary files cleanly
        client
            .tx
            .send(ConverterRequest::ClearCompleted)
            .await
            .unwrap();
        let mut cancel_cfg = ConversionConfig {
            output_format: OutputFormat::Webm,
            accel_mode: AccelMode::Software,
            output_dir: out_dir.clone(),
            ..Default::default()
        };
        cancel_cfg.sanitize_for_format(OutputFormat::Webm);
        client
            .tx
            .send(ConverterRequest::AddFiles(
                vec![long_input.clone()],
                cancel_cfg.clone(),
            ))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
        client
            .tx
            .send(ConverterRequest::StartAll(cancel_cfg))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(120)).await;
        client.tx.send(ConverterRequest::CancelAll).await.unwrap();
        let cancelled = wait_for_states(&client.rx, 1, Duration::from_secs(10)).await;
        assert_eq!(cancelled[0].state, ConverterState::Cancelled);

        // Verify no leftover temp files remain.
        let leftover: Vec<_> = std::fs::read_dir(&out_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".clipx-tmp-"))
            .collect();
        assert!(leftover.is_empty(), "leftover temp files: {:?}", leftover);

        client.tx.send(ConverterRequest::Quit).await.unwrap();
    });

    rt.shutdown_timeout(Duration::from_secs(2));
    let _ = std::fs::remove_dir_all(&root);
}
