use super::*;
use anyhow::{Context, ensure};
use clipx_platform::{
    Process, command_with_override, executable_with_override, is_system_managed_binary,
    resolve_executable_path,
};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    time::{Duration, Instant},
};
use tokio::io::AsyncReadExt;

pub fn valid(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some())
}

async fn tool_version(dir: &Path, override_path: &Path, bin: &str, flag: &str) -> String {
    match tokio::time::timeout(
        Duration::from_secs(10),
        command_with_override(dir, override_path, bin)
            .arg(flag)
            .output(),
    )
    .await
    {
        Ok(Ok(out)) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .nth(if bin == "yt-dlp" { 0 } else { 2 })
            .unwrap_or("?")
            .to_string(),
        _ => "Unavailable".into(),
    }
}

pub async fn tool_diagnostics(s: &Settings) -> ToolDiagnostics {
    let dir = &s.binaries;
    let ytdlp_resolved = resolve_executable_path(dir, &s.ytdlp_path, "yt-dlp");
    let ffmpeg_resolved = resolve_executable_path(dir, &s.ffmpeg_path, "ffmpeg");
    let ffprobe_resolved = resolve_executable_path(dir, &s.ffprobe_path, "ffprobe");
    let (ytdlp_version, ffmpeg_version, ffprobe_version) = tokio::join!(
        tool_version(dir, &s.ytdlp_path, "yt-dlp", "--version"),
        tool_version(dir, &s.ffmpeg_path, "ffmpeg", "-version"),
        tool_version(dir, &s.ffprobe_path, "ffprobe", "-version"),
    );
    let ytdlp_can_update = ytdlp_resolved
        .as_deref()
        .is_some_and(|p| !is_system_managed_binary(p));
    let summary = format!(
        "yt-dlp  {ytdlp_version}   ·   ffmpeg  {ffmpeg_version}   ·   ffprobe  {ffprobe_version}"
    );
    ToolDiagnostics {
        ytdlp_path: ytdlp_resolved
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Not found".into()),
        ytdlp_version,
        ytdlp_can_update,
        ffmpeg_path: ffmpeg_resolved
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Not found".into()),
        ffmpeg_version,
        ffprobe_path: ffprobe_resolved
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Not found".into()),
        ffprobe_version,
        summary,
    }
}

pub async fn check_ytdlp_update(s: &Settings) -> Result<String> {
    let resolved = resolve_executable_path(&s.binaries, &s.ytdlp_path, "yt-dlp")
        .context("yt-dlp executable not found")?;
    let current = tool_version(&s.binaries, &s.ytdlp_path, "yt-dlp", "--version").await;
    let managed = is_system_managed_binary(&resolved);
    let note = if managed {
        "Installed via system package manager — update with your system package manager."
    } else {
        "Standalone binary — you can run Update yt-dlp directly."
    };
    Ok(format!(
        "Installed yt-dlp {current} ({}). {note}",
        resolved.display()
    ))
}

pub async fn update_ytdlp(s: &Settings) -> Result<String> {
    let resolved = resolve_executable_path(&s.binaries, &s.ytdlp_path, "yt-dlp")
        .context("yt-dlp executable not found")?;
    ensure!(
        !is_system_managed_binary(&resolved),
        "yt-dlp at {} is managed by the system package manager and will not be overwritten.",
        resolved.display()
    );
    let out = tokio::time::timeout(
        Duration::from_secs(60),
        command_with_override(&s.binaries, &s.ytdlp_path, "yt-dlp")
            .arg("-U")
            .output(),
    )
    .await
    .context("yt-dlp update timed out")?
    .context("Could not execute yt-dlp -U")?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    ensure!(
        out.status.success(),
        "yt-dlp update failed: {}",
        if stderr.is_empty() { stdout } else { stderr }
    );
    let msg = stdout
        .lines()
        .last()
        .filter(|l| !l.is_empty())
        .unwrap_or("yt-dlp is up to date")
        .to_string();
    Ok(msg)
}

fn base(s: &Settings) -> tokio::process::Command {
    let mut cmd = command_with_override(&s.binaries, &s.ytdlp_path, "yt-dlp");
    cmd.args(["--ignore-config", "--no-colors"]);
    if let Some(parent) = executable_with_override(&s.binaries, &s.ffmpeg_path, "ffmpeg").parent()
        && !parent.as_os_str().is_empty()
    {
        cmd.arg("--ffmpeg-location").arg(parent);
    }
    cmd
}
fn cap_terminal_line(raw: &str) -> String {
    let redacted = redact_sensitive(raw);
    if redacted.chars().count() > 2048 {
        let mut s: String = redacted.chars().take(2045).collect();
        s.push_str("...");
        s
    } else {
        redacted
    }
}

struct StreamSplitter {
    buf: Vec<u8>,
    pending_lf: bool,
}

impl StreamSplitter {
    fn new() -> Self {
        Self {
            buf: Vec::new(),
            pending_lf: false,
        }
    }

    /// Feeds raw bytes from stdout/stderr and invokes `on_line(line, ended_with_cr)`
    /// for each complete `\n`, `\r\n`, or standalone `\r` segment.
    ///
    /// When a `\r\n` pair is split across two read chunks, the `\r` is emitted
    /// immediately with `ended_with_cr = true`; when the matching `\n` arrives in
    /// the next chunk, `on_line("", false)` is emitted so callers can clear any
    /// pending carriage-return replacement state without adding a blank line.
    fn push(
        &mut self,
        chunk: &[u8],
        mut on_line: impl FnMut(&str, bool) -> Result<()>,
    ) -> Result<()> {
        let mut i = 0;
        if self.pending_lf {
            self.pending_lf = false;
            if chunk.first() == Some(&b'\n') {
                on_line("", false)?;
                i = 1;
            }
        }
        while i < chunk.len() {
            match chunk[i] {
                b'\n' => {
                    let text = String::from_utf8_lossy(&self.buf);
                    on_line(text.as_ref(), false)?;
                    self.buf.clear();
                    i += 1;
                }
                b'\r' => {
                    let is_crlf = chunk.get(i + 1) == Some(&b'\n');
                    let text = String::from_utf8_lossy(&self.buf);
                    if is_crlf {
                        on_line(text.as_ref(), false)?;
                        self.buf.clear();
                        i += 2;
                    } else {
                        on_line(text.as_ref(), true)?;
                        self.buf.clear();
                        if i + 1 == chunk.len() {
                            self.pending_lf = true;
                        }
                        i += 1;
                    }
                }
                b => {
                    self.buf.push(b);
                    i += 1;
                }
            }
        }
        Ok(())
    }

    fn finish(&mut self, mut on_line: impl FnMut(&str, bool) -> Result<()>) -> Result<()> {
        if !self.buf.is_empty() {
            let text = String::from_utf8_lossy(&self.buf);
            on_line(text.as_ref(), false)?;
            self.buf.clear();
        }
        self.pending_lf = false;
        Ok(())
    }
}

/// Parses a `CX:<json>[\t<cli_line>]` progress line emitted by yt-dlp's
/// `--progress-template download:...`. Returns the structured `Progress`, the
/// optional real yt-dlp CLI progress string, and whether yt-dlp marked this
/// download stream as `finished`.
fn parse_progress_line(line: &str) -> Option<(Progress, Option<&str>, bool)> {
    if !line.starts_with("CX:") {
        return None;
    }
    let (json_part, cli_part) = match line.split_once('\t') {
        Some((json, cli)) => (json, Some(cli.trim_end())),
        None => (line, None),
    };
    let progress = clipx_media::progress(json_part)?;
    let is_finished = json_part
        .strip_prefix("CX:")
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
        .and_then(|v| v["status"].as_str().map(|s| s == "finished"))
        .unwrap_or(false);
    Some((progress, cli_part, is_finished))
}

/// Read both streams while monitoring the process itself. EOF is not an exit
/// notification: grandchildren can inherit a writer even after yt-dlp exits.
/// Handles invalid UTF-8 safely via lossy decoding and splits on `\n`, `\r\n`,
/// and standalone `\r` carriage returns in real time.
async fn supervise(
    mut child: Process,
    mut on_line: impl FnMut(bool, &str, bool) -> Result<()>,
) -> Result<()> {
    let group = child.0.id();
    let mut stdout = child.0.stdout.take().context("Missing stdout")?;
    let mut stderr = child.0.stderr.take().context("Missing stderr")?;
    let mut out_splitter = StreamSplitter::new();
    let mut err_splitter = StreamSplitter::new();
    let mut out_chunk = [0u8; 4096];
    let mut err_chunk = [0u8; 4096];
    let mut diagnostic = String::new();
    let status = {
        let mut drain = std::pin::pin!(async {
            let (mut out, mut err) = (true, true);
            while out || err {
                tokio::select! {
                    result = stdout.read(&mut out_chunk), if out => {
                        let n = result?;
                        if n == 0 {
                            out = false;
                            out_splitter.finish(|line, cr| on_line(false, line, cr))?;
                        } else {
                            out_splitter.push(&out_chunk[..n], |line, cr| on_line(false, line, cr))?;
                        }
                    },
                    result = stderr.read(&mut err_chunk), if err => {
                        let n = result?;
                        if n == 0 {
                            err = false;
                            err_splitter.finish(|line, cr| {
                                if !line.is_empty() {
                                    diagnostic = line.chars().take(800).collect();
                                }
                                on_line(true, line, cr)
                            })?;
                        } else {
                            err_splitter.push(&err_chunk[..n], |line, cr| {
                                if !line.is_empty() {
                                    diagnostic = line.chars().take(800).collect();
                                }
                                on_line(true, line, cr)
                            })?;
                        }
                    }
                }
            }
            Ok::<_, anyhow::Error>(())
        });
        tokio::select! {
            result=&mut drain=>{result?;child.0.wait().await?},
            status=child.0.wait()=>{
                let status=status?;
                // Only bound pipe cleanup AFTER wait has reaped the process. There
                // is no deadline on a running transfer, encoder or postprocessor.
                match tokio::time::timeout(Duration::from_secs(1),&mut drain).await{
                    Ok(result)=>result?,
                    Err(_)=>{
                        tracing::warn!("Inherited yt-dlp pipe still open after exit");
                        clipx_platform::kill_inherited_group(group);
                    },
                }
                status
            }
        }
    };
    ensure!(status.success(), "yt-dlp ({status}): {diagnostic}");
    Ok(())
}
pub async fn inspect(s: &Settings, url: String, events: Option<&Sender<Event>>) -> Result<Media> {
    ensure!(valid(&url), "Enter an HTTP or HTTPS media URL");
    let mut cmd = base(s);
    cmd.args([
        "--socket-timeout",
        &s.socket_timeout.clamp(5, 300).to_string(),
    ]);
    if s.verbose_logging {
        cmd.arg("-v");
    }
    let proxy = s.proxy.trim();
    if !proxy.is_empty() && valid_proxy(proxy) {
        cmd.args(["--proxy", proxy]);
    }
    let child = Process(
        cmd.args(["-J", "--playlist-items", "1", "--skip-download", "--", &url])
            .spawn()
            .context("Cannot start yt-dlp")?,
    );
    let pid = child.0.id();
    let capture = s.terminal.enabled && events.is_some();
    if capture && let Some(tx) = events {
        let _ = tx.try_send(Event::Terminal(TerminalChunk {
            session_id: 0,
            title: "Metadata lookup".into(),
            pid,
            stream: TerminalStream::App,
            level: TerminalLevel::Info,
            replace_last: false,
            line: format!(
                "[ClipX] Metadata lookup started (PID {}) for {}",
                pid.map(|p| p.to_string()).unwrap_or_else(|| "?".into()),
                redact_sensitive(&url)
            ),
        }));
    }
    let mut data = String::new();
    let mut last_replaceable_stream: Option<TerminalStream> = None;
    let res = supervise(child, |is_err, line, ended_with_cr| {
        if is_err {
            if line.is_empty() {
                if !ended_with_cr && last_replaceable_stream == Some(TerminalStream::Stderr) {
                    last_replaceable_stream = None;
                }
                return Ok(());
            }
            if capture && let Some(tx) = events {
                let capped = cap_terminal_line(line);
                let replace_last = last_replaceable_stream == Some(TerminalStream::Stderr);
                let _ = tx.try_send(Event::Terminal(TerminalChunk {
                    session_id: 0,
                    title: "Metadata lookup".into(),
                    pid,
                    stream: TerminalStream::Stderr,
                    level: classify_terminal_level(TerminalStream::Stderr, &capped),
                    replace_last,
                    line: capped,
                }));
                last_replaceable_stream = if ended_with_cr {
                    Some(TerminalStream::Stderr)
                } else {
                    None
                };
            }
        } else {
            data.push_str(line);
        }
        Ok(())
    })
    .await;
    if capture && let Some(tx) = events {
        let (level, line) = match &res {
            Ok(()) => (
                TerminalLevel::Info,
                "[ClipX] Metadata lookup exited (code 0)".into(),
            ),
            Err(e) => (
                TerminalLevel::Error,
                format!(
                    "[ClipX] Metadata lookup failed: {}",
                    cap_terminal_line(&e.to_string())
                ),
            ),
        };
        let _ = tx.try_send(Event::Terminal(TerminalChunk {
            session_id: 0,
            title: "Metadata lookup".into(),
            pid,
            stream: TerminalStream::App,
            level,
            replace_last: false,
            line,
        }));
    }
    res?;
    let m = clipx_media::parse(&serde_json::from_str(&data)?, url);
    ensure!(!m.formats.is_empty(), "No downloadable formats found");
    Ok(m)
}
pub async fn thumbnail(cache: PathBuf, url: String) -> PathBuf {
    if !valid(&url) {
        return PathBuf::new();
    }
    tokio::task::spawn_blocking(move || -> Result<PathBuf> {
        let mut hash = DefaultHasher::new();
        url.hash(&mut hash);
        let path = cache.join(format!("{:x}.jpg", hash.finish()));
        if !path.exists() {
            let bytes = ureq::get(&url)
                .config()
                .timeout_global(Some(Duration::from_secs(8)))
                .build()
                .call()?
                .body_mut()
                .with_config()
                .limit(5_000_000)
                .read_to_vec()?;
            std::fs::write(&path, bytes)?;
        }
        Ok(path)
    })
    .await
    .ok()
    .and_then(Result::ok)
    .unwrap_or_default()
}
#[cfg(test)]
pub async fn download(dir: &Path, j: &Job, tx: &Sender<Event>) -> Result<PathBuf> {
    let settings = Settings {
        binaries: dir.to_path_buf(),
        ..Default::default()
    };
    transfer(&settings, j, |event| {
        let _ = tx.try_send(event);
    })
    .await
}
pub async fn transfer(s: &Settings, j: &Job, mut emit: impl FnMut(Event)) -> Result<PathBuf> {
    ensure!(
        valid(&j.url) && !j.name.is_empty() && filename(&j.name) == j.name,
        "Invalid URL or filename"
    );
    tokio::fs::create_dir_all(&j.folder).await?;
    let mut cmd = base(s);
    let mut hash = DefaultHasher::new();
    (&j.url, &j.format.selector, &j.output, j.id).hash(&mut hash);
    let staging = j.folder.join(format!(".clipx-{:x}", hash.finish()));
    // Even an existing *source* file can be consumed by yt-dlp's audio
    // postprocessor. Keep the entire conversion in a per-job directory.
    tokio::fs::create_dir_all(&staging).await?;
    let staging = tokio::fs::canonicalize(staging).await?;
    let prefix = if j.playlist {
        "%(playlist_index)03d - %(title).100s - "
    } else {
        ""
    };
    let template = format!("{prefix}{}.%(ext)s", j.name.replace('%', "%%"));
    cmd.args(clipx_media::ytdlp_advanced_args(j, s));
    cmd.args([
        "--no-quiet",
        "--no-overwrites",
        "--newline",
        "--progress",
        "--progress-delta",
        "0.25",
        "--progress-template",
        "download:CX:%(progress.{downloaded_bytes,total_bytes,total_bytes_estimate,speed,eta,status})j\t[download] %(progress._default_template)s",
        "--progress-template",
        "postprocess:CX_POST:%(progress.status)s",
        "--print",
        "after_move:FILE:%(filepath)j",
        "--no-simulate",
        "-P",
    ])
    .arg(&staging)
    .args(["-o", &template, "-f", &j.format.selector]);
    if j.format.audio {
        let target_audio = if s.audio_codec != "Auto" && j.output == "best" {
            s.audio_codec.as_str()
        } else {
            j.output.as_str()
        };
        cmd.args(["-x", "--audio-format", target_audio]);
    } else if j.output != j.format.ext || j.format.merge {
        cmd.args([
            "--merge-output-format",
            &j.output,
            "--remux-video",
            &j.output,
        ]);
    }
    if !j.sub.is_empty() {
        cmd.args(["--write-subs", "--write-auto-subs", "--sub-langs", &j.sub]);
    }
    if s.verbose_logging {
        cmd.arg("-v");
        tracing::info!(
            job_id = j.id,
            proxy = %sanitize_proxy_for_log(&s.proxy),
            limit_speed = s.limit_speed,
            fragments = s.concurrent_fragments,
            "Starting yt-dlp transfer"
        );
    }
    let child = Process(
        cmd.args(["--", &j.url])
            .spawn()
            .context("Cannot start yt-dlp")?,
    );
    let pid = child.0.id();
    let capture = s.terminal.enabled;
    let job_title = j.name.clone();
    if capture {
        emit(Event::Terminal(TerminalChunk {
            session_id: j.id,
            title: job_title.clone(),
            pid,
            stream: TerminalStream::App,
            level: TerminalLevel::Info,
            replace_last: false,
            line: format!(
                "[ClipX] Process started (PID {}) · {} -> {}",
                pid.map(|p| p.to_string()).unwrap_or_else(|| "?".into()),
                job_title,
                j.output.to_uppercase()
            ),
        }));
    }
    let mut files = Vec::<PathBuf>::new();
    let mut last = None;
    let mut postprocess_notified = false;
    let mut last_replaceable_stream: Option<TerminalStream> = None;
    let run_res = supervise(child, |is_err, line, ended_with_cr| {
        if is_err {
            if line.is_empty() {
                if !ended_with_cr && last_replaceable_stream == Some(TerminalStream::Stderr) {
                    last_replaceable_stream = None;
                }
                return Ok(());
            }
            if capture {
                let capped = cap_terminal_line(line);
                let replace_last = last_replaceable_stream == Some(TerminalStream::Stderr);
                emit(Event::Terminal(TerminalChunk {
                    session_id: j.id,
                    title: job_title.clone(),
                    pid,
                    stream: TerminalStream::Stderr,
                    level: classify_terminal_level(TerminalStream::Stderr, &capped),
                    replace_last,
                    line: capped,
                }));
                last_replaceable_stream = if ended_with_cr {
                    Some(TerminalStream::Stderr)
                } else {
                    None
                };
            }
            return Ok(());
        }
        if line.is_empty() {
            if !ended_with_cr && last_replaceable_stream == Some(TerminalStream::Stdout) {
                last_replaceable_stream = None;
            }
            return Ok(());
        }
        if let Some(path) = line.strip_prefix("FILE:") {
            files.push(serde_json::from_str(path).context("Invalid after_move path")?);
        } else if line.starts_with("CX_POST:") || line == "POST" {
            if last.is_some() && !postprocess_notified {
                postprocess_notified = true;
                emit(Event::Processing(j.id));
            }
        } else if let Some((p, cli_line, is_finished)) = parse_progress_line(line) {
            if p.fraction >= 1.
                || last.is_none_or(|t: Instant| t.elapsed() > Duration::from_millis(180))
            {
                last = Some(Instant::now());
                emit(Event::Progress(j.id, p));
            }
            if capture
                && let Some(cli) = cli_line
                && !cli.is_empty()
            {
                let capped = cap_terminal_line(cli);
                let replace_last = last_replaceable_stream == Some(TerminalStream::Stdout);
                emit(Event::Terminal(TerminalChunk {
                    session_id: j.id,
                    title: job_title.clone(),
                    pid,
                    stream: TerminalStream::Stdout,
                    level: classify_terminal_level(TerminalStream::Stdout, &capped),
                    replace_last,
                    line: capped,
                }));
                last_replaceable_stream = if is_finished {
                    None
                } else {
                    Some(TerminalStream::Stdout)
                };
            }
        } else if capture {
            let capped = cap_terminal_line(line);
            let replace_last = last_replaceable_stream == Some(TerminalStream::Stdout);
            emit(Event::Terminal(TerminalChunk {
                session_id: j.id,
                title: job_title.clone(),
                pid,
                stream: TerminalStream::Stdout,
                level: classify_terminal_level(TerminalStream::Stdout, &capped),
                replace_last,
                line: capped,
            }));
            last_replaceable_stream = if ended_with_cr {
                Some(TerminalStream::Stdout)
            } else {
                None
            };
        }
        Ok(())
    })
    .await;
    if capture {
        let (level, line) = match &run_res {
            Ok(()) => (
                TerminalLevel::Info,
                "[ClipX] Process exited (code 0)".into(),
            ),
            Err(e) => (
                TerminalLevel::Error,
                format!(
                    "[ClipX] Process failed: {}",
                    cap_terminal_line(&e.to_string())
                ),
            ),
        };
        emit(Event::Terminal(TerminalChunk {
            session_id: j.id,
            title: job_title,
            pid,
            stream: TerminalStream::App,
            level,
            replace_last: false,
            line,
        }));
    }
    run_res?;
    let file = files.last().context("yt-dlp reported no final file")?;
    for path in &files {
        ensure!(
            path.parent() == Some(staging.as_path()),
            "Unexpected output directory"
        );
        let info = tokio::fs::symlink_metadata(path)
            .await
            .context("Final file is missing")?;
        ensure!(
            info.is_file() && info.len() > 0,
            "Missing or empty media file"
        );
    }
    emit(Event::Processing(j.id));
    let mut entries = tokio::fs::read_dir(&staging).await?;
    let mut result = None;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if !entry.file_type().await?.is_file()
            || matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("part" | "ytdl")
            )
        {
            continue;
        }
        let dest = j.folder.join(entry.file_name());
        // Creating a hard link is atomic and never replaces an existing file.
        if let Err(err) = tokio::fs::hard_link(&path, &dest).await {
            if err.kind() == std::io::ErrorKind::AlreadyExists {
                return Err(err).context("File already exists");
            }
            let mut source = tokio::fs::File::open(&path).await?;
            let mut target = tokio::fs::File::create_new(&dest).await?;
            tokio::io::copy(&mut source, &mut target).await?;
            target.sync_all().await?;
        }
        tokio::fs::remove_file(&path).await?;
        if &path == file {
            result = Some(dest)
        }
    }
    let _ = tokio::fs::remove_dir(staging).await;
    let destination = result.context("Missing media file")?;
    let info = tokio::fs::metadata(&destination).await?;
    ensure!(info.is_file() && info.len() > 0, "Invalid destination file");
    Ok(destination)
}

/// Reads real technical metadata of a completed file via FFprobe off the UI thread.
pub async fn probe_file(s: &Settings, path: &Path, existing: &JobMeta, is_audio: bool) -> JobMeta {
    let mut meta = existing.clone();
    if let Ok(info) = tokio::fs::metadata(path).await
        && info.len() > 0
    {
        meta.size_bytes = Some(info.len());
    }
    let Ok(Ok(out)) = tokio::time::timeout(
        Duration::from_secs(10),
        command_with_override(&s.binaries, &s.ffprobe_path, "ffprobe")
            .args([
                "-v",
                "error",
                "-print_format",
                "json",
                "-show_format",
                "-show_streams",
            ])
            .arg(path)
            .output(),
    )
    .await
    else {
        return meta;
    };
    if !out.status.success() {
        return meta;
    }
    if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
        return clipx_media::parse_ffprobe(&json, &meta, is_audio);
    }
    meta
}

/// Fall back to a local frame when the extractor did not provide cover art.
pub async fn poster(s: &Settings, path: &Path, cache: &Path) -> Option<PathBuf> {
    let mut hash = DefaultHasher::new();
    path.hash(&mut hash);
    let dest = cache.join(format!("poster-{:x}.jpg", hash.finish()));
    let mut child = Process(
        command_with_override(&s.binaries, &s.ffmpeg_path, "ffmpeg")
            .args(["-v", "error", "-nostdin", "-y", "-i"])
            .arg(path)
            .args(["-frames:v", "1", "-vf", "scale=320:-2"])
            .arg(&dest)
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok()?,
    );
    let status = tokio::time::timeout(Duration::from_secs(8), child.0.wait())
        .await
        .ok()?
        .ok()?;
    (status.success() && dest.is_file()).then_some(dest)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn classifies_terminal_levels_without_treating_all_stderr_as_error() {
        assert_eq!(
            classify_terminal_level(
                TerminalStream::Stdout,
                "[youtube] Extracting URL: https://x"
            ),
            TerminalLevel::Info
        );
        assert_eq!(
            classify_terminal_level(
                TerminalStream::Stderr,
                "frame=  120 fps=60 q=28.0 size=256KiB time=00:00:02.00 bitrate=1048kbits/s speed=2.0x"
            ),
            TerminalLevel::Info
        );
        assert_eq!(
            classify_terminal_level(
                TerminalStream::Stderr,
                "WARNING: [youtube] Requested format not available"
            ),
            TerminalLevel::Warning
        );
        assert_eq!(
            classify_terminal_level(
                TerminalStream::Stderr,
                "[debug] Encodings: locale UTF-8, fs utf-8"
            ),
            TerminalLevel::Debug
        );
        assert_eq!(
            classify_terminal_level(TerminalStream::Stderr, "ERROR: [youtube] Video unavailable"),
            TerminalLevel::Error
        );
        assert_eq!(
            classify_terminal_level(TerminalStream::Stderr, "Conversion failed!"),
            TerminalLevel::Error
        );
        assert_eq!(
            classify_terminal_level(TerminalStream::App, "[ClipX] Process started (PID 42)"),
            TerminalLevel::Info
        );
        assert_eq!(
            classify_terminal_level(TerminalStream::App, "[ClipX] Process failed: exit status 1"),
            TerminalLevel::Error
        );
    }

    #[test]
    fn stream_splitter_handles_lf_crlf_split_crlf_and_carriage_returns() -> Result<()> {
        let mut s = StreamSplitter::new();
        let mut out = Vec::<(String, bool)>::new();
        s.push(b"line1\nline2\r\nframe=1\rframe=2\rframe=3\n", |l, cr| {
            out.push((l.to_string(), cr));
            Ok(())
        })?;
        // Split CRLF across two chunks
        s.push(b"split\r", |l, cr| {
            out.push((l.to_string(), cr));
            Ok(())
        })?;
        s.push(b"\nafter\ntrailing", |l, cr| {
            out.push((l.to_string(), cr));
            Ok(())
        })?;
        s.finish(|l, cr| {
            out.push((l.to_string(), cr));
            Ok(())
        })?;
        assert_eq!(
            out,
            vec![
                ("line1".into(), false),
                ("line2".into(), false),
                ("frame=1".into(), true),
                ("frame=2".into(), true),
                ("frame=3".into(), false),
                ("split".into(), true),
                ("".into(), false),
                ("after".into(), false),
                ("trailing".into(), false),
            ]
        );
        Ok(())
    }

    #[test]
    fn parse_progress_line_separates_structured_json_and_cli_text() {
        let (p, cli, fin) = parse_progress_line(
            "CX:{\"downloaded_bytes\":50,\"total_bytes\":100,\"speed\":25.0,\"eta\":2,\"status\":\"downloading\"}\t[download]  50.0% of  100.00B at   25.00B/s ETA 00:02",
        )
        .expect("progress line");
        assert!((p.fraction - 0.5).abs() < 1e-6);
        assert_eq!(p.eta, Some(2));
        assert_eq!(
            cli,
            Some("[download]  50.0% of  100.00B at   25.00B/s ETA 00:02")
        );
        assert!(!fin);

        let (p2, cli2, fin2) = parse_progress_line(
            "CX:{\"downloaded_bytes\":100,\"total_bytes\":100,\"status\":\"finished\"}\t[download] 100% of  100.00B in 00:00:04",
        )
        .expect("finished line");
        assert!((p2.fraction - 1.0).abs() < 1e-6);
        assert_eq!(cli2, Some("[download] 100% of  100.00B in 00:00:04"));
        assert!(fin2);

        let (p3, cli3, fin3) =
            parse_progress_line("CX:{\"downloaded_bytes\":25,\"total_bytes_estimate\":50}")
                .expect("legacy line");
        assert!((p3.fraction - 0.5).abs() < 1e-6);
        assert_eq!(cli3, None);
        assert!(!fin3);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[tokio::test]
    async fn inherited_pipes_do_not_hold_the_queue() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("clipx-pipe-{}", std::process::id()));
        std::fs::create_dir_all(&root)?;
        let exe = root.join("yt-dlp");
        // A helper inherits both pipes but the producer has already failed.
        std::fs::write(
            &exe,
            "#!/bin/sh\nsleep 6 &\necho 'ERROR: simulated mux failure' >&2\nexit 9\n",
        )?;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755))?;
        let (tx, _rx) = async_channel::unbounded();
        let j = Job {
            url: "https://example.org/fixture".into(),
            folder: root.clone(),
            name: "sample".into(),
            ..Default::default()
        };
        let result = tokio::time::timeout(Duration::from_secs(3), download(&root, &j, &tx)).await;
        std::fs::remove_dir_all(root)?;
        assert!(
            result?
                .unwrap_err()
                .to_string()
                .contains("simulated mux failure")
        );
        Ok(())
    }

    #[tokio::test]
    async fn terminal_captures_real_ytdlp_cli_without_leaking_internal_markers() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("clipx-term-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root)?;
        let exe = root.join("yt-dlp");
        let script = r#"#!/bin/sh
has_no_quiet=0
staging=""
while [ $# -gt 0 ]; do
  case "$1" in
    --no-quiet) has_no_quiet=1 ;;
    -P) shift; staging="$1" ;;
  esac
  shift
done
if [ "$has_no_quiet" -ne 1 ]; then
  echo "ERROR: missing --no-quiet" >&2
  exit 2
fi
out="$staging/clip.mp4"
printf "media" > "$out"
echo "[generic] Extracting URL: https://user:secret@example.org/watch?v=1&token=abc123"
echo "[info] 1: Downloading 1 format(s): mp4"
echo "[download] Destination: $out"
printf 'CX:{"downloaded_bytes":50,"total_bytes":100,"speed":50,"eta":1,"status":"downloading"}\t[download]  50.0%% of  100.00B at   50.00B/s ETA 00:01\n'
printf 'CX:{"downloaded_bytes":80,"total_bytes":100,"speed":50,"eta":0,"status":"downloading"}\t[download]  80.0%% of  100.00B at   50.00B/s ETA 00:00\n'
printf 'CX:{"downloaded_bytes":100,"total_bytes":100,"speed":50,"eta":0,"status":"finished"}\t[download] 100%% of  100.00B in 00:00:02 at   50.00B/s\n'
echo "CX_POST:started"
echo "POST"
echo "WARNING: [generic] minor warning" >&2
printf 'frame=  10 fps=30 speed=1.0x\rframe=  20 fps=30 speed=1.2x\n' >&2
echo "[Merger] Merging formats into \"$out\""
echo "CX_POST:finished"
printf 'FILE:"%s"\n' "$out"
"#;
        std::fs::write(&exe, script)?;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755))?;
        let mut settings = Settings {
            binaries: root.clone(),
            ..Default::default()
        };
        settings.terminal.enabled = true;
        let j = Job {
            id: 7,
            url: "https://example.org/watch?v=1".into(),
            folder: root.clone(),
            name: "clip".into(),
            output: "mp4".into(),
            format: Format {
                selector: "best".into(),
                ext: "mp4".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut chunks = Vec::new();
        let mut got_progress = false;
        let mut processing_count = 0usize;
        let dest = transfer(&settings, &j, |ev| match ev {
            Event::Terminal(c) => chunks.push(c),
            Event::Progress(_, _) => got_progress = true,
            Event::Processing(_) => processing_count += 1,
            _ => {}
        })
        .await?;
        assert!(dest.is_file());
        assert!(got_progress);
        assert!(processing_count >= 1);

        // Internal markers must never leak into Terminal output.
        for c in &chunks {
            assert!(!c.line.starts_with("CX:"), "leaked CX: {}", c.line);
            assert!(
                !c.line.starts_with("CX_POST:"),
                "leaked CX_POST: {}",
                c.line
            );
            assert_ne!(c.line, "POST", "leaked POST");
            assert!(!c.line.starts_with("FILE:"), "leaked FILE: {}", c.line);
            assert!(
                !c.line.contains("secret") && !c.line.contains("abc123"),
                "unredacted secret in: {}",
                c.line
            );
        }

        // Real yt-dlp CLI lines must be present.
        assert!(
            chunks
                .iter()
                .any(|c| c.line.starts_with("[generic] Extracting URL:"))
        );
        assert!(
            chunks
                .iter()
                .any(|c| c.line.starts_with("[info] 1: Downloading 1 format(s)"))
        );
        assert!(
            chunks
                .iter()
                .any(|c| c.line.starts_with("[download] Destination:"))
        );
        assert!(
            chunks
                .iter()
                .any(|c| c.line.starts_with("[Merger] Merging formats"))
        );

        // Progress updates should replace in-place after the first progress line.
        let prog_chunks: Vec<&TerminalChunk> = chunks
            .iter()
            .filter(|c| c.line.starts_with("[download] ") && c.line.contains('%'))
            .collect();
        assert_eq!(prog_chunks.len(), 3);
        assert!(!prog_chunks[0].replace_last);
        assert!(prog_chunks[1].replace_last);
        assert!(prog_chunks[2].replace_last);

        // Stderr severity: WARNING -> Warning, FFmpeg progress -> Info (with CR replace_last).
        let warn = chunks
            .iter()
            .find(|c| c.line.starts_with("WARNING:"))
            .expect("warning line");
        assert_eq!(warn.stream, TerminalStream::Stderr);
        assert_eq!(warn.level, TerminalLevel::Warning);

        let frames: Vec<&TerminalChunk> = chunks
            .iter()
            .filter(|c| c.line.starts_with("frame="))
            .collect();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].level, TerminalLevel::Info);
        assert!(!frames[0].replace_last);
        assert_eq!(frames[1].level, TerminalLevel::Info);
        assert!(frames[1].replace_last);

        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}
