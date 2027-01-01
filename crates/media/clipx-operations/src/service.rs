//! Validates remote requests and hands them to the engines.

use crate::{MediaHub, paths::resolve_input};
use clipx_compressor::{
    COMPRESS_AUDIO_BITRATES, COMPRESS_AUDIO_CODECS, COMPRESS_VIDEO_AUDIO_CODECS,
    COMPRESS_VIDEO_BITRATES, COMPRESS_VIDEO_CODECS, CompressKind, CompressionConfig,
    CompressionMode, CompressorRequest,
};
use clipx_converter::{
    ConversionConfig, ConverterRequest, MediaCategory, OutputFormat, RESOLUTION_OPTIONS,
    VIDEO_FPS_OPTIONS,
    formats::{AUDIO_BITRATE_OPTIONS, VIDEO_BITRATE_OPTIONS},
};
use clipx_core::{
    Settings,
    media_ops::{
        MediaError, MediaOperations, MediaRequest, NewCompression, NewConversion, NewTrim,
        Operation, OperationEvents, OperationFuture, OperationKind,
    },
};
use clipx_media::SourceMediaInfo;
use clipx_trimmer::{ExportRequest, Tools, TrimMethod};
use std::{path::PathBuf, time::Duration};

/// Unfinished operations accepted before new remote requests are refused.
const MAX_ACTIVE: usize = 32;
const ENGINE_TIMEOUT: Duration = Duration::from_secs(10);

fn invalid(why: impl Into<String>) -> MediaError {
    MediaError::InvalidRequest(why.into())
}

/// The value must be one of the choices the interface offers.
fn choose(
    name: &str,
    value: Option<String>,
    allowed: &[&str],
) -> Result<Option<String>, MediaError> {
    match value {
        Some(v) if !allowed.contains(&v.as_str()) => Err(invalid(format!(
            "{name} must be one of: {}",
            allowed.join(", ")
        ))),
        other => Ok(other),
    }
}

fn require_enabled(enabled: bool, tool: &str) -> Result<(), MediaError> {
    if enabled {
        Ok(())
    } else {
        Err(MediaError::Conflict(format!(
            "the {tool} is turned off in ClipX settings"
        )))
    }
}

fn folder_or(configured: &std::path::Path, default: fn() -> PathBuf) -> PathBuf {
    if configured.as_os_str().is_empty() {
        default()
    } else {
        configured.to_path_buf()
    }
}

fn conversion_config(
    request: NewConversion,
    info: &SourceMediaInfo,
    settings: &Settings,
) -> Result<ConversionConfig, MediaError> {
    let format = OutputFormat::ALL
        .into_iter()
        .find(|f| f.ext() == request.format)
        .ok_or_else(|| {
            let all: Vec<_> = OutputFormat::ALL.iter().map(|f| f.ext()).collect();
            invalid(format!("format must be one of: {}", all.join(", ")))
        })?;
    let audio_only = format.category() == MediaCategory::Audio;
    if audio_only && !info.has_audio {
        return Err(MediaError::Unprocessable("input has no audio".into()));
    }
    if !audio_only && !info.has_video {
        return Err(MediaError::Unprocessable(
            "input has no video; choose an audio format".into(),
        ));
    }
    let mut config = ConversionConfig::default();
    config.sanitize_for_format(format);
    config.accel_mode = settings.converter.accel_mode;
    config.output_dir = folder_or(
        &settings.converter.output_dir,
        clipx_platform::default_converted_dir,
    );

    let video = format.category() == MediaCategory::Video;
    let reject = |set: bool, name: &str, applies: bool| {
        if set && !applies {
            Err(invalid(format!("{name} does not apply to this format")))
        } else {
            Ok(())
        }
    };
    reject(request.resolution.is_some(), "resolution", !audio_only)?;
    reject(request.fps.is_some(), "fps", !audio_only)?;
    reject(request.video_codec.is_some(), "video_codec", video)?;
    reject(request.video_bitrate.is_some(), "video_bitrate", video)?;
    reject(
        request.audio_codec.is_some(),
        "audio_codec",
        video || audio_only,
    )?;
    reject(
        request.audio_bitrate.is_some(),
        "audio_bitrate",
        video || audio_only,
    )?;
    reject(
        request.quality.is_some(),
        "quality",
        video || format == OutputFormat::Webp,
    )?;
    reject(
        request.remux_only == Some(true),
        "remux_only",
        format.supports_remux(),
    )?;

    if let Some(v) = choose("resolution", request.resolution, RESOLUTION_OPTIONS)? {
        config.resolution = v;
    }
    if let Some(v) = choose("fps", request.fps, VIDEO_FPS_OPTIONS)? {
        config.fps = v;
    }
    if let Some(v) = choose("video_codec", request.video_codec, format.video_codecs())? {
        config.video_codec = v;
    }
    if let Some(v) = choose("audio_codec", request.audio_codec, format.audio_codecs())? {
        config.audio_codec = v;
    }
    if let Some(v) = choose(
        "video_bitrate",
        request.video_bitrate,
        VIDEO_BITRATE_OPTIONS,
    )? {
        config.video_bitrate = v;
    }
    if let Some(v) = choose(
        "audio_bitrate",
        request.audio_bitrate,
        AUDIO_BITRATE_OPTIONS,
    )? {
        config.audio_bitrate = v;
    }
    if let Some(quality) = request.quality {
        let range = if video { 0..=51 } else { 1..=100 };
        if !range.contains(&quality) {
            return Err(invalid(format!(
                "quality must be {} to {}",
                range.start(),
                range.end()
            )));
        }
        config.quality_crf = Some(quality);
    }
    config.remux_only = request.remux_only.unwrap_or(config.remux_only);
    config.preserve_metadata = request
        .preserve_metadata
        .unwrap_or(config.preserve_metadata);
    config.preserve_subtitles = request
        .preserve_subtitles
        .unwrap_or(config.preserve_subtitles)
        && format.supports_subtitles();
    Ok(config)
}

fn compression_config(
    request: NewCompression,
    info: &SourceMediaInfo,
    settings: &Settings,
) -> Result<CompressionConfig, MediaError> {
    let kind = CompressKind::from_source(info);
    let mode = match request.mode.as_deref() {
        None | Some("balanced") => CompressionMode::Balanced,
        Some("quality") => CompressionMode::Quality,
        Some("max_compression") => CompressionMode::MaxCompression,
        Some(_) => {
            return Err(invalid(
                "mode must be one of: quality, balanced, max_compression",
            ));
        }
    };
    let mut config = CompressionConfig::for_source(
        info,
        settings.converter.accel_mode,
        folder_or(
            &settings.compressor.output_dir,
            clipx_platform::default_compressed_dir,
        ),
    );
    config.apply_mode(mode, kind, info);

    if kind != CompressKind::Video
        && (request.video_codec.is_some()
            || request.video_bitrate.is_some()
            || request.target_size_mb.is_some()
            || request.resolution.is_some()
            || request.fps.is_some())
    {
        return Err(invalid("video options do not apply to an audio input"));
    }
    if let Some(v) = choose("video_codec", request.video_codec, COMPRESS_VIDEO_CODECS)? {
        config.video_codec = v;
    }
    if let Some(v) = choose(
        "video_bitrate",
        request.video_bitrate,
        COMPRESS_VIDEO_BITRATES,
    )? {
        config.video_bitrate = v;
    }
    if let Some(v) = choose("resolution", request.resolution, RESOLUTION_OPTIONS)? {
        config.resolution = v;
    }
    if let Some(v) = choose("fps", request.fps, VIDEO_FPS_OPTIONS)? {
        config.fps = v;
    }
    let codecs = if kind == CompressKind::Video {
        COMPRESS_VIDEO_AUDIO_CODECS
    } else {
        COMPRESS_AUDIO_CODECS
    };
    if let Some(v) = choose("audio_codec", request.audio_codec, codecs)? {
        config.audio_codec = v;
    }
    if let Some(v) = choose(
        "audio_bitrate",
        request.audio_bitrate,
        COMPRESS_AUDIO_BITRATES,
    )? {
        config.audio_bitrate = v;
    }
    if let Some(mb) = request.target_size_mb {
        if !(mb.is_finite() && (0.1..=1_000_000.0).contains(&mb)) {
            return Err(invalid("target_size_mb must be 0.1 to 1000000"));
        }
        config.target_size_mb = Some(mb);
    }
    Ok(config)
}

fn trim_request(
    request: NewTrim,
    info: SourceMediaInfo,
    settings: &Settings,
) -> Result<ExportRequest, MediaError> {
    let (start, end) = (request.start_secs, request.end_secs);
    if !(start.is_finite() && end.is_finite() && start >= 0.0 && end > start) {
        return Err(invalid("start and end must satisfy 0 <= start < end"));
    }
    if !(info.has_video || info.has_audio) || info.duration_secs <= 0.0 {
        return Err(MediaError::Unprocessable(
            "input has no video or audio to trim".into(),
        ));
    }
    // Durations are reported with limited precision.
    if end > info.duration_secs + 0.5 {
        return Err(invalid(format!(
            "end is past the {:.3} s duration",
            info.duration_secs
        )));
    }
    let name = request.name.unwrap_or_default();
    if name.chars().count() > 100 || name.contains(['/', '\\']) || name.contains("..") {
        return Err(invalid(
            "name must be a file name of up to 100 characters, without folders",
        ));
    }
    Ok(ExportRequest {
        tools: Tools {
            bin_dir: settings.binaries.clone(),
            ffmpeg: settings.ffmpeg_path.clone(),
            ffprobe: settings.ffprobe_path.clone(),
        },
        info,
        start,
        end,
        method: if request.lossless {
            TrimMethod::Lossless
        } else {
            TrimMethod::Accurate
        },
        output_dir: folder_or(
            &settings.trimmer.output_dir,
            clipx_platform::default_trimmed_dir,
        ),
        name,
    })
}

impl MediaHub {
    async fn create(
        &self,
        request: MediaRequest,
        granted: Vec<PathBuf>,
    ) -> Result<Operation, MediaError> {
        let settings = (self.settings)();
        let (input, kind) = match &request {
            MediaRequest::Convert(r) => {
                require_enabled(settings.converter.enabled, "Converter")?;
                (r.input.clone(), OperationKind::Convert)
            }
            MediaRequest::Compress(r) => {
                require_enabled(settings.compressor.enabled, "Compressor")?;
                (r.input.clone(), OperationKind::Compress)
            }
            MediaRequest::Trim(r) => {
                require_enabled(settings.trimmer.enabled, "Trimmer")?;
                (r.input.clone(), OperationKind::Trim)
            }
        };
        let _lookup = self.lookups.try_acquire().map_err(|_| MediaError::Busy)?;
        let mut downloaded = (self.downloaded)();
        downloaded.extend(granted);
        let checked = settings.clone();
        let input =
            tokio::task::spawn_blocking(move || resolve_input(&input, &checked, &downloaded))
                .await
                .map_err(|_| MediaError::Unavailable)??;

        let info = clipx_media::probe_media(&settings.binaries, &settings.ffprobe_path, &input)
            .await
            .map_err(|_| MediaError::Unprocessable("the media could not be read".into()))?;
        // Held until the job is listed, so the checks below see every earlier request.
        let _submitting = self.submitting.lock().await;
        let active: Vec<Operation> = self
            .snapshot()
            .into_iter()
            .filter(|o| !o.state.finished())
            .collect();
        if active.len() >= MAX_ACTIVE {
            return Err(MediaError::Busy);
        }
        if kind != OperationKind::Trim && active.iter().any(|o| o.kind == kind && o.input == input)
        {
            return Err(MediaError::Conflict(
                "this file already has an unfinished operation of this kind".into(),
            ));
        }
        match request {
            MediaRequest::Convert(mut r) => {
                r.input = input;
                let config = conversion_config(r, &info, &settings)?;
                let (reply, id) = async_channel::bounded(1);
                self.submit(kind, id, async {
                    self.converter
                        .send(ConverterRequest::Submit(
                            Box::new(info),
                            Box::new(config),
                            reply,
                        ))
                        .await
                        .is_ok()
                })
                .await
            }
            MediaRequest::Compress(r) => {
                let config = compression_config(r, &info, &settings)?;
                let (reply, id) = async_channel::bounded(1);
                self.submit(kind, id, async {
                    self.compressor
                        .send(CompressorRequest::Submit(
                            Box::new(info),
                            Box::new(config),
                            reply,
                        ))
                        .await
                        .is_ok()
                })
                .await
            }
            MediaRequest::Trim(r) => Ok(self.start_trim(trim_request(r, info, &settings)?)),
        }
    }

    /// Sends a job to an engine and waits until it appears in the snapshot.
    async fn submit(
        &self,
        kind: OperationKind,
        id: async_channel::Receiver<i64>,
        send: impl Future<Output = bool>,
    ) -> Result<Operation, MediaError> {
        // Subscribed first, so the job's first event cannot be missed.
        let mut events = self.receiver();
        let work = async {
            if !send.await {
                return None;
            }
            let id = format!("{}-{}", kind.prefix(), id.recv().await.ok()?);
            self.wait_for(&mut events, &id, |_| true).await
        };
        tokio::time::timeout(ENGINE_TIMEOUT, work)
            .await
            .ok()
            .flatten()
            .ok_or(MediaError::Unavailable)
    }

    async fn wait_for(
        &self,
        events: &mut Box<dyn OperationEvents>,
        id: &str,
        done: impl Fn(&Operation) -> bool,
    ) -> Option<Operation> {
        loop {
            if let Some(found) = self.find(id).filter(&done) {
                return Some(found);
            }
            // Any delivery, including a lag notice, is a reason to look again.
            events.next().await?;
        }
    }

    async fn stop(&self, id: String) -> Result<Operation, MediaError> {
        let operation = self.find(&id).ok_or(MediaError::NotFound)?;
        if operation.state.finished() {
            return Err(MediaError::Conflict("the operation already ended".into()));
        }
        let mut events = self.receiver();
        let number = id.rsplit('-').next().and_then(|n| n.parse::<i64>().ok());
        let sent = match operation.kind {
            OperationKind::Convert => match number {
                Some(n) => self
                    .converter
                    .send(ConverterRequest::Cancel(n))
                    .await
                    .is_ok(),
                None => false,
            },
            OperationKind::Compress => match number {
                Some(n) => self
                    .compressor
                    .send(CompressorRequest::Cancel(n))
                    .await
                    .is_ok(),
                None => false,
            },
            OperationKind::Trim => self.cancel_trim(&id),
        };
        if !sent {
            return Err(MediaError::Unavailable);
        }
        let ended = self.wait_for(&mut events, &id, |o| o.state.finished());
        // A slow FFmpeg exit still counts as accepted; the state follows on the stream.
        match tokio::time::timeout(Duration::from_secs(5), ended).await {
            Ok(Some(operation)) => Ok(operation),
            _ => self.find(&id).ok_or(MediaError::NotFound),
        }
    }

    /// Runs `work` on the hub's runtime, so callers on any executor can await it.
    fn run(
        &self,
        work: impl Future<Output = Result<Operation, MediaError>> + Send + 'static,
    ) -> OperationFuture {
        let task = self.runtime.spawn(work);
        Box::pin(async move { task.await.unwrap_or(Err(MediaError::Unavailable)) })
    }
}

impl MediaOperations for MediaHub {
    fn list(&self) -> Vec<Operation> {
        self.snapshot()
    }

    fn get(&self, id: &str) -> Option<Operation> {
        self.find(id)
    }

    fn start(&self, request: MediaRequest) -> OperationFuture {
        self.start_granted(request, Vec::new())
    }

    fn start_granted(&self, request: MediaRequest, granted: Vec<PathBuf>) -> OperationFuture {
        let hub = self.clone();
        self.run(async move { hub.create(request, granted).await })
    }

    fn cancel(&self, id: String) -> OperationFuture {
        let hub = self.clone();
        self.run(async move { hub.stop(id).await })
    }

    fn dismiss(&self, id: &str) {
        self.dismiss_trim(id);
    }

    fn subscribe(&self) -> Box<dyn OperationEvents> {
        self.receiver()
    }
}
