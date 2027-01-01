use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProgressUpdate {
    pub out_time_secs: Option<f64>,
    pub speed: Option<String>,
    pub speed_factor: Option<f64>,
    pub ended: bool,
}

/// Parses a single key=value line from FFmpeg `-progress pipe:1`.
/// Returns `true` when the block ends (`progress=continue` or `progress=end`).
pub fn parse_ffmpeg_progress_line(line: &str, acc: &mut ProgressUpdate) -> bool {
    let Some((key, val)) = line.trim().split_once('=') else {
        return false;
    };
    let val = val.trim();
    match key.trim() {
        "out_time_us" | "out_time_ms" => {
            if let Ok(us) = val.parse::<i64>()
                && us >= 0
            {
                // Note: FFmpeg reports out_time_ms in microseconds despite the name.
                acc.out_time_secs = Some(us as f64 / 1_000_000.0);
            }
            false
        }
        "speed" => {
            if val != "N/A" && !val.is_empty() {
                acc.speed = Some(val.to_string());
                if let Some(num) = val
                    .strip_suffix('x')
                    .and_then(|s| s.trim().parse::<f64>().ok())
                    && num > 0.0
                {
                    acc.speed_factor = Some(num);
                }
            }
            false
        }
        "progress" => {
            if val == "end" {
                acc.ended = true;
            }
            true
        }
        _ => false,
    }
}

/// Builds a temporary output file path inside `output_dir` for an in-flight FFmpeg job.
pub fn build_temp_path(
    prefix: &str,
    output_dir: &Path,
    job_id: i64,
    attempt: u32,
    ext: &str,
) -> PathBuf {
    let safe_ext = ext.trim_start_matches('.').to_ascii_lowercase();
    output_dir.join(format!(".{prefix}-{job_id}-{attempt}.{safe_ext}"))
}

/// Atomically moves `temp_path` to `final_path`, falling back to copy + remove across filesystems.
/// Cleans up `temp_path` on failure.
pub async fn finalize_temp_file(temp_path: &Path, final_path: &Path) -> Result<(), String> {
    if let Err(e) = tokio::fs::rename(temp_path, final_path).await {
        if let Err(ce) = tokio::fs::copy(temp_path, final_path).await {
            let _ = tokio::fs::remove_file(temp_path).await;
            return Err(format!("Failed to finalize output file: {e} / {ce}"));
        }
        let _ = tokio::fs::remove_file(temp_path).await;
    }
    Ok(())
}

/// Moves `temp` to the name `pick` chooses, without ever replacing a file: the name is
/// claimed atomically first, so two jobs finishing together cannot pick the same one.
pub async fn finalize_unique(temp: &Path, pick: impl Fn() -> PathBuf) -> Result<PathBuf, String> {
    for _ in 0..100 {
        let candidate = pick();
        match tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
            .await
        {
            Ok(claim) => {
                drop(claim);
                if let Err(message) = finalize_temp_file(temp, &candidate).await {
                    let _ = tokio::fs::remove_file(&candidate).await;
                    return Err(message);
                }
                return Ok(candidate);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("Failed to create the output file: {e}")),
        }
    }
    Err("Could not find a free output name".into())
}

/// Appends the encoder-specific quality argument (CRF/CQ/QP/global_quality) to FFmpeg argv.
pub fn push_video_quality_args(args: &mut Vec<String>, venc: &str, crf: u32) {
    let q = crf.clamp(0, 51).to_string();
    if venc.ends_with("_nvenc") {
        args.push("-cq".into());
        args.push(q);
    } else if venc.ends_with("_qsv") {
        args.push("-global_quality".into());
        args.push(q);
    } else if venc.ends_with("_vaapi") {
        args.push("-qp".into());
        args.push(q);
    } else if venc.ends_with("_amf") {
        args.push("-qp_i".into());
        args.push(q.clone());
        args.push("-qp_p".into());
        args.push(q);
    } else if venc == "libvpx-vp9" || venc == "libaom-av1" {
        args.push("-crf".into());
        args.push(q);
        args.push("-b:v".into());
        args.push("0".into());
    } else if matches!(venc, "libx264" | "libx265" | "libsvtav1") {
        args.push("-crf".into());
        args.push(q);
    }
}
