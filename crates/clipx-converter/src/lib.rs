pub mod compress;
pub mod engine;
pub mod formats;
pub mod probe;

pub use compress::{
    COMPRESS_AUDIO_BITRATES, COMPRESS_AUDIO_CODECS, COMPRESS_IMAGE_FORMATS,
    COMPRESS_IMAGE_RESOLUTIONS, COMPRESS_PRESETS, COMPRESS_SAMPLE_RATES,
    COMPRESS_VIDEO_AUDIO_CODECS, COMPRESS_VIDEO_BITRATES, COMPRESS_VIDEO_CODECS, CompressKind,
    CompressionConfig, CompressionMode, CompressorClient, CompressorEvent, CompressorJob,
    CompressorRequest, CompressorState, SizeEstimate, build_compress_args,
    estimate_compressed_size, reduction_stats, resolve_compressed_output_path, start_compressor,
};
pub use engine::{
    ConverterClient, ConverterEvent, ConverterJob, ConverterRequest, ConverterState,
    build_ffmpeg_args, parse_ffmpeg_progress_line, start,
};
pub use formats::{
    ConversionConfig, MediaCategory, OutputFormat, RESOLUTION_OPTIONS, VIDEO_FPS_OPTIONS,
};
pub use probe::{
    FfmpegCapabilities, HwBackend, HwEncoder, SourceMediaInfo, detect_capabilities,
    extract_thumbnail, probe_media, validate_hw_encoder,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ProgressUpdate;
    use clipx_core::AccelMode;
    use std::path::Path;

    #[test]
    fn sanitize_config_removes_incompatible_options_per_category() {
        let mut cfg = ConversionConfig {
            output_format: OutputFormat::Mp4,
            resolution: "1080".into(),
            fps: "60".into(),
            remux_only: true,
            preserve_subtitles: true,
            ..Default::default()
        };
        cfg.sanitize_for_format(OutputFormat::Mp3);
        assert!(cfg.extract_audio);
        assert!(!cfg.remux_only);
        assert_eq!(cfg.resolution, "original");
        assert_eq!(cfg.fps, "original");
        assert!(cfg.video_codec.is_empty());
        assert!(!cfg.preserve_subtitles);
        assert_eq!(cfg.audio_codec, "mp3");

        cfg.sanitize_for_format(OutputFormat::Gif);
        assert!(!cfg.extract_audio);
        assert!(!cfg.remux_only);
        assert!(cfg.audio_codec.is_empty());
        assert_eq!(cfg.fps, "15");
        assert_eq!(cfg.resolution, "480");
        assert!(!cfg.preserve_subtitles);
    }

    #[test]
    fn ffmpeg_progress_parser_reads_out_time_and_speed() {
        let mut acc = ProgressUpdate::default();
        assert!(!parse_ffmpeg_progress_line("out_time_us=1500000", &mut acc));
        assert!(!parse_ffmpeg_progress_line("speed=2.5x", &mut acc));
        assert!(parse_ffmpeg_progress_line("progress=continue", &mut acc));
        assert_eq!(acc.out_time_secs, Some(1.5));
        assert_eq!(acc.speed.as_deref(), Some("2.5x"));
        assert_eq!(acc.speed_factor, Some(2.5));
        assert!(!acc.ended);
        assert!(parse_ffmpeg_progress_line("progress=end", &mut acc));
        assert!(acc.ended);
    }

    #[test]
    fn build_args_uses_stream_copy_for_compatible_remux_and_avoids_shell() {
        let source = SourceMediaInfo {
            path: Path::new("/tmp/my video & $(rm -rf).mp4").to_path_buf(),
            file_name: "my video & $(rm -rf).mp4".into(),
            ext: "mp4".into(),
            has_video: true,
            has_audio: true,
            video_codec: "h264".into(),
            audio_codec: "aac".into(),
            ..Default::default()
        };
        let cfg = ConversionConfig {
            output_format: OutputFormat::Mkv,
            remux_only: true,
            accel_mode: AccelMode::Software,
            ..Default::default()
        };
        let caps = FfmpegCapabilities {
            available: true,
            ..Default::default()
        };
        let (args, enc, hw) = build_ffmpeg_args(
            &source,
            Path::new("/tmp/.clipx-tmp-1.mkv"),
            &cfg,
            &caps,
            false,
        );
        assert_eq!(enc.as_deref(), Some("copy"));
        assert!(!hw);
        assert!(args.windows(2).any(|w| w == ["-c", "copy"]));
        // Path is passed verbatim as a single argv element, never interpolated.
        assert!(args.iter().any(|a| a == "/tmp/my video & $(rm -rf).mp4"));
    }

    #[test]
    fn output_path_never_overwrites_existing_file() {
        let dir = std::env::temp_dir().join(format!("clipx-outpath-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("clip.mp4");
        std::fs::write(&src, b"x").unwrap();
        let p = engine::resolve_output_path(&src, &dir, OutputFormat::Mp4);
        assert_eq!(p.file_name().unwrap(), "clip (2).mp4");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
