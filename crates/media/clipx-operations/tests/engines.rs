//! Drives the real engines with the system's FFmpeg; skipped where there is none.

use clipx_core::{
    Settings,
    media_ops::{
        MediaError, MediaOperations, MediaRequest, NewCompression, NewConversion, NewTrim,
        OperationDelivery, OperationEventKind, OperationState,
    },
};
use clipx_operations::MediaHub;
use std::{path::Path, time::Duration};

/// A mono 16-bit PCM file of silence.
fn write_wav(path: &Path, seconds: u32) {
    let data = 8_000 * 2 * seconds;
    let mut bytes = Vec::new();
    bytes.extend(b"RIFF");
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    for value in [16u32.to_le_bytes().as_slice(), &1u16.to_le_bytes()] {
        bytes.extend(value);
    }
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(8_000u32.to_le_bytes());
    bytes.extend(16_000u32.to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    bytes.resize(bytes.len() + data as usize, 0);
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn requests_run_on_the_engines_and_never_overwrite() {
    if ["ffmpeg", "ffprobe"].iter().any(|tool| {
        std::process::Command::new(tool)
            .arg("-version")
            .output()
            .is_err()
    }) {
        eprintln!("skipped: FFmpeg is not installed");
        return;
    }
    let root = std::env::temp_dir().join(format!("clipx-ops-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let input = root.join("tone.wav");
    write_wav(&input, 3);
    let mut settings = Settings {
        api_media_folders: vec![root.clone()],
        ..Default::default()
    };
    settings.converter.output_dir = root.join("out");
    settings.compressor.output_dir = root.join("out");
    settings.trimmer.output_dir = root.clone();

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let converter = clipx_converter::start(&runtime, settings.clone(), root.join("data"));
    let compressor =
        clipx_compressor::start_compressor(&runtime, settings.clone(), root.join("data"));
    let (hub, ui, _cmp) = MediaHub::attach(
        runtime.handle(),
        converter,
        compressor,
        move || settings.clone(),
        Vec::new,
    );

    runtime.block_on(async {
        let mut events = hub.subscribe();
        let conversion = MediaRequest::Convert(NewConversion {
            input: input.clone(),
            format: "flac".into(),
            ..Default::default()
        });
        let first = hub.start(conversion.clone()).await.unwrap();
        assert_eq!(first.id, "convert-1");
        let compression = hub
            .start(MediaRequest::Compress(NewCompression {
                input: input.clone(),
                ..Default::default()
            }))
            .await
            .unwrap();
        // The source stays untouched although the trim is named after it.
        let trim = hub
            .start(MediaRequest::Trim(NewTrim {
                input: input.clone(),
                start_secs: 0.0,
                end_secs: 1.0,
                lossless: true,
                name: Some("tone".into()),
            }))
            .await
            .unwrap();

        let ids = [first.id.clone(), compression.id, trim.id.clone()];
        let mut completed = Vec::new();
        let wait = async {
            while completed.len() < ids.len() {
                let Some(OperationDelivery::Event(event)) = events.next().await else {
                    panic!("events ended");
                };
                assert_ne!(
                    event.kind,
                    OperationEventKind::Failed,
                    "{:?}",
                    event.operation
                );
                if event.kind == OperationEventKind::Completed {
                    completed.push(event.operation.id.clone());
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(60), wait)
            .await
            .expect("operations did not finish");

        let output = |id: &str| hub.get(id).unwrap().output.unwrap();
        assert!(output(&first.id).ends_with("tone.flac"));
        assert!(output(&trim.id).ends_with("tone (2).wav"));
        assert_eq!(std::fs::metadata(&input).unwrap().len(), 48_044);

        // Converting again picks another name, and the finished job cannot be cancelled.
        let again = hub.start(conversion).await.unwrap();
        let mut finished = hub.get(&again.id).unwrap();
        for _ in 0..600 {
            if finished.state.finished() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
            finished = hub.get(&again.id).unwrap();
        }
        assert_eq!(finished.state, OperationState::Completed);
        assert!(finished.output.unwrap().ends_with("tone (2).flac"));
        assert!(matches!(
            hub.cancel(again.id).await,
            Err(MediaError::Conflict(_))
        ));
        assert!(matches!(
            hub.cancel("trim-99".into()).await,
            Err(MediaError::NotFound)
        ));

        let outside = hub
            .start(MediaRequest::Convert(NewConversion {
                input: std::env::current_exe().unwrap(),
                format: "mp3".into(),
                ..Default::default()
            }))
            .await;
        assert!(matches!(outside, Err(MediaError::ForbiddenPath)));
        hub.dismiss(&trim.id);
        assert!(hub.get(&trim.id).is_none());
    });
    // The interface still receives the engines' own events.
    assert!(!ui.rx.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn quitting_cancels_running_work_and_leaves_no_partial_files() {
    if ["ffmpeg", "ffprobe"].iter().any(|tool| {
        std::process::Command::new(tool)
            .arg("-version")
            .output()
            .is_err()
    }) {
        eprintln!("skipped: FFmpeg is not installed");
        return;
    }
    let root = std::env::temp_dir().join(format!("clipx-quit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("out")).unwrap();
    // Long enough that the work cannot finish before the shutdown.
    let input = root.join("long.wav");
    write_wav(&input, 3_600);
    let mut settings = Settings {
        api_media_folders: vec![root.clone()],
        ..Default::default()
    };
    settings.converter.output_dir = root.join("out");

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let converter = clipx_converter::start(&runtime, settings.clone(), root.join("data"));
    let compressor =
        clipx_compressor::start_compressor(&runtime, settings.clone(), root.join("data"));
    let (hub, _ui, _cmp) = MediaHub::attach(
        runtime.handle(),
        converter,
        compressor,
        move || settings.clone(),
        Vec::new,
    );

    runtime.block_on(async {
        let started = hub
            .start(MediaRequest::Convert(NewConversion {
                input: input.clone(),
                format: "opus".into(),
                ..Default::default()
            }))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
        hub.shutdown().await;
        assert_eq!(
            hub.get(&started.id).unwrap().state,
            OperationState::Cancelled
        );
    });
    assert_eq!(std::fs::read_dir(root.join("out")).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&root);
}
