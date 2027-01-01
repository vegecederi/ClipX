use super::*;
use crate::guard::Guard;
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

pub fn url_host(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let u = url::Url::parse(trimmed).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let host = u.host_str()?;
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return None;
    }
    Some(host.to_string())
}

pub fn valid(s: &str) -> bool {
    url_host(s).is_some()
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
    let js_runtime = clipx_platform::detect_js_runtime(dir);
    let js_summary = match &js_runtime {
        Some((rt, _)) => rt.to_string(),
        None => "Missing".into(),
    };
    let summary = format!(
        "yt-dlp  {ytdlp_version}   ·   ffmpeg  {ffmpeg_version}   ·   ffprobe  {ffprobe_version}   ·   js  {js_summary}"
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
    super::ytdlp_update::update(s).await
}

/// Arguments that stop yt-dlp from treating a URL as an arbitrary web page or file.
const RESTRICTED_EXTRACTORS: [&str; 2] = ["--use-extractors", "default,-generic"];

/// The filtering proxy for a restricted run. A proxy the user configured takes its
/// place, and then what may be reached is that proxy's policy.
async fn guard_for(s: &Settings, restricted: bool) -> Result<Option<Guard>> {
    let proxy = s.proxy.trim();
    if !restricted || (!proxy.is_empty() && valid_proxy(proxy)) {
        return Ok(None);
    }
    Ok(Some(Guard::start().await?))
}

fn guarded(cmd: &mut tokio::process::Command, guard: Option<&Guard>) {
    let Some(guard) = guard else {
        return;
    };
    cmd.args(["--proxy", &guard.url()]);
    // Child processes such as FFmpeg take the proxy from the environment.
    cmd.env_remove("no_proxy").env_remove("NO_PROXY");
    for name in ["http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY"] {
        cmd.env(name, guard.url());
    }
}

fn base(s: &Settings) -> tokio::process::Command {
    let mut cmd = command_with_override(&s.binaries, &s.ytdlp_path, "yt-dlp");
    cmd.args(["--ignore-config", "--no-colors"]);
    if let Some(parent) = executable_with_override(&s.binaries, &s.ffmpeg_path, "ffmpeg").parent()
        && !parent.as_os_str().is_empty()
    {
        cmd.arg("--ffmpeg-location").arg(parent);
    }
    if let Some((runtime, path)) = clipx_platform::detect_js_runtime(&s.binaries) {
        cmd.args(["--js-runtimes", &format!("{runtime}:{}", path.display())]);
        if clipx_platform::bundled_ytdlp_update_path(&s.binaries, &s.ytdlp_path).is_some() {
            // Official application-bundled releases contain versioned EJS scripts.
            cmd.arg("--no-remote-components");
        } else {
            // External installations may omit the local yt-dlp-ejs package.
            // Retain upstream's versioned/hash-checked fallback for compatibility.
            cmd.args(["--remote-components", "ejs:github"]);
        }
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
fn parse_playlist_item_line(line: &str) -> Option<(usize, usize)> {
    let rest = line.trim().strip_prefix("[download] Downloading item ")?;
    let (idx_str, total_str) = rest.split_once(" of ")?;
    let idx = idx_str.trim().parse::<usize>().ok()?;
    let total = total_str.split_whitespace().next()?.parse::<usize>().ok()?;
    Some((idx, total))
}

async fn run_ytdlp_json(
    s: &Settings,
    args: &[&str],
    url: &str,
    events: Option<&EventBus>,
    label: &str,
    restricted: bool,
) -> Result<serde_json::Value> {
    let mut cmd = base(s);
    let guard = guard_for(s, restricted).await?;
    if restricted {
        cmd.args(RESTRICTED_EXTRACTORS);
        guarded(&mut cmd, guard.as_ref());
    }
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
    let child = Process(cmd.args(args).spawn().context("Cannot start yt-dlp")?);
    let pid = child.0.id();
    let capture = events.is_some();
    if capture && let Some(tx) = events {
        let _ = tx.try_send(Event::Terminal(TerminalChunk {
            session_id: 0,
            title: label.into(),
            pid,
            stream: TerminalStream::App,
            level: TerminalLevel::Info,
            replace_last: false,
            line: format!(
                "[ClipX] {label} started (PID {}) for {}",
                pid.map(|p| p.to_string()).unwrap_or_else(|| "?".into()),
                redact_sensitive(url)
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
                    title: label.into(),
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
                format!("[ClipX] {label} exited (code 0)"),
            ),
            Err(e) => (
                TerminalLevel::Error,
                format!(
                    "[ClipX] {label} failed: {}",
                    cap_terminal_line(&e.to_string())
                ),
            ),
        };
        let _ = tx.try_send(Event::Terminal(TerminalChunk {
            session_id: 0,
            title: label.into(),
            pid,
            stream: TerminalStream::App,
            level,
            replace_last: false,
            line,
        }));
    }
    res?;
    Ok(serde_json::from_str(&data)?)
}

pub async fn inspect(s: &Settings, url: String, events: Option<&EventBus>) -> Result<Media> {
    lookup(s, url, events, false).await
}

/// [`inspect`] for URLs that did not come from the user of the interface.
pub async fn inspect_restricted(s: &Settings, url: String) -> Result<Media> {
    lookup(s, url, None, true).await
}

async fn lookup(
    s: &Settings,
    url: String,
    events: Option<&EventBus>,
    restricted: bool,
) -> Result<Media> {
    ensure!(valid(&url), "Enter an HTTP or HTTPS media URL");
    if is_playlist_url(&url) {
        let flat = run_ytdlp_json(
            s,
            &[
                "-J",
                "--flat-playlist",
                "--yes-playlist",
                "--ignore-errors",
                "--skip-download",
                "--",
                &url,
            ],
            &url,
            events,
            "Playlist lookup",
            restricted,
        )
        .await;
        if let Ok(flat_json) = flat
            && flat_json["entries"].is_array()
        {
            let probe_target = clipx_media::parse_playlist(&flat_json, None, url.clone())
                .entries
                .into_iter()
                .find(|e| !e.unavailable)
                .map(|e| (e.index, e.url));
            let probe_json = match probe_target {
                Some((idx, entry_url)) => {
                    let idx_s = idx.to_string();
                    let by_idx = run_ytdlp_json(
                        s,
                        &[
                            "-J",
                            "--yes-playlist",
                            "--playlist-items",
                            &idx_s,
                            "--skip-download",
                            "--",
                            &url,
                        ],
                        &url,
                        events,
                        "Metadata lookup",
                        restricted,
                    )
                    .await;
                    if let Ok(json) = by_idx {
                        Some(json)
                    } else if valid(&entry_url) {
                        run_ytdlp_json(
                            s,
                            &["-J", "--no-playlist", "--skip-download", "--", &entry_url],
                            &entry_url,
                            events,
                            "Metadata lookup",
                            restricted,
                        )
                        .await
                        .ok()
                    } else {
                        None
                    }
                }
                None => run_ytdlp_json(
                    s,
                    &[
                        "-J",
                        "--yes-playlist",
                        "--playlist-items",
                        "1",
                        "--skip-download",
                        "--",
                        &url,
                    ],
                    &url,
                    events,
                    "Metadata lookup",
                    restricted,
                )
                .await
                .ok(),
            };
            let m = clipx_media::parse_playlist(&flat_json, probe_json.as_ref(), url);
            ensure!(!m.formats.is_empty(), "No downloadable formats found");
            return Ok(m);
        }
    }
    let json = run_ytdlp_json(
        s,
        &["-J", "--playlist-items", "1", "--skip-download", "--", &url],
        &url,
        events,
        "Metadata lookup",
        restricted,
    )
    .await?;
    let m = if json["entries"].is_array() {
        let flat = run_ytdlp_json(
            s,
            &[
                "-J",
                "--flat-playlist",
                "--yes-playlist",
                "--ignore-errors",
                "--skip-download",
                "--",
                &url,
            ],
            &url,
            events,
            "Playlist lookup",
            restricted,
        )
        .await;
        match flat {
            Ok(flat_json) if flat_json["entries"].is_array() => {
                clipx_media::parse_playlist(&flat_json, Some(&json), url)
            }
            _ => clipx_media::parse(&json, url),
        }
    } else {
        clipx_media::parse(&json, url)
    };
    ensure!(!m.formats.is_empty(), "No downloadable formats found");
    Ok(m)
}
pub async fn thumbnail(cache: PathBuf, url: String) -> PathBuf {
    fetch_thumbnail(cache, url, None).await
}

/// [`thumbnail`] for addresses reported by a site the user did not choose: neither the
/// address nor its redirects may lead to this computer or its network.
pub async fn thumbnail_restricted(cache: PathBuf, url: String) -> PathBuf {
    let Ok(guard) = Guard::start().await else {
        return PathBuf::new();
    };
    fetch_thumbnail(cache, url, Some(guard.url())).await
}

async fn fetch_thumbnail(cache: PathBuf, url: String, proxy: Option<String>) -> PathBuf {
    if !valid(&url) {
        return PathBuf::new();
    }
    tokio::task::spawn_blocking(move || -> Result<PathBuf> {
        let mut hash = DefaultHasher::new();
        url.hash(&mut hash);
        let path = cache.join(format!("{:x}.jpg", hash.finish()));
        if !path.exists() {
            let mut request = ureq::get(&url)
                .config()
                .timeout_global(Some(Duration::from_secs(8)));
            if let Some(proxy) = proxy {
                request = request.proxy(Some(ureq::Proxy::new(&proxy)?));
            }
            let bytes = request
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
    clipx_platform::storage::ensure_writable_dir(&j.folder).map_err(|msg| anyhow::anyhow!(msg))?;
    let mut cmd = base(s);
    // Lives until the transfer ends.
    let guard = guard_for(s, j.restricted).await?;
    if j.restricted {
        cmd.args(RESTRICTED_EXTRACTORS);
        guarded(&mut cmd, guard.as_ref());
    }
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
    if j.playlist {
        cmd.args([
            "--ignore-errors",
            "--print",
            "after_move:PLITEM:%(playlist_index)j\t%(title)j\t%(duration)j\t%(filepath)j",
        ]);
    }
    let overwrite_flag = if matches!(
        j.profile_snapshot.as_ref().map(|p| p.duplicate_behavior),
        Some(clipx_core::profiles::DuplicateBehavior::Replace)
    ) {
        "--force-overwrites"
    } else {
        "--no-overwrites"
    };
    cmd.args([
        "--no-quiet",
        overwrite_flag,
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
        let target_audio = if let Some(ref prof) = j.profile_snapshot {
            prof.output_format.as_str()
        } else if s.audio_codec != "Auto" && j.output == "best" {
            s.audio_codec.as_str()
        } else {
            j.output.as_str()
        };
        cmd.args(["-x", "--audio-format", audio_format_name(target_audio)]);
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
    let capture = true;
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
    let mut playlist_meta = std::collections::HashMap::<PathBuf, PlaylistDownloadedItem>::new();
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
            if j.playlist
                && classify_terminal_level(TerminalStream::Stderr, line) == TerminalLevel::Error
            {
                emit(Event::PlaylistItemFailed(j.id));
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
        if let Some(rest) = line.strip_prefix("PLITEM:") {
            if j.playlist {
                let mut parts = rest.splitn(4, '\t');
                if let (Some(idx_j), Some(title_j), Some(dur_j), Some(path_j)) =
                    (parts.next(), parts.next(), parts.next(), parts.next())
                    && let Ok(parsed_path) = serde_json::from_str::<PathBuf>(path_j)
                {
                    let index = serde_json::from_str::<usize>(idx_j)
                        .ok()
                        .unwrap_or(playlist_meta.len() + 1);
                    let title = serde_json::from_str::<String>(title_j)
                        .ok()
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| format!("Item {index}"));
                    let duration = serde_json::from_str::<f64>(dur_j)
                        .ok()
                        .filter(|d| d.is_finite() && *d > 0.0)
                        .map(|d| d as u64)
                        .unwrap_or(0);
                    playlist_meta.insert(
                        parsed_path.clone(),
                        PlaylistDownloadedItem {
                            index,
                            title,
                            duration,
                            file: parsed_path,
                            audio: j.format.audio,
                        },
                    );
                }
            }
        } else if let Some(path) = line.strip_prefix("FILE:") {
            let parsed: PathBuf = serde_json::from_str(path).context("Invalid after_move path")?;
            if j.playlist {
                let bytes = std::fs::metadata(&parsed).map(|m| m.len()).unwrap_or(0);
                emit(Event::PlaylistFileDone { id: j.id, bytes });
            }
            files.push(parsed);
            postprocess_notified = false;
        } else if let Some((idx, total)) = parse_playlist_item_line(line) {
            if j.playlist {
                emit(Event::PlaylistItem {
                    id: j.id,
                    index: idx,
                    total,
                });
            }
            if capture {
                let capped = cap_terminal_line(line);
                emit(Event::Terminal(TerminalChunk {
                    session_id: j.id,
                    title: job_title.clone(),
                    pid,
                    stream: TerminalStream::Stdout,
                    level: TerminalLevel::Info,
                    replace_last: false,
                    line: capped,
                }));
            }
        } else if line.starts_with("CX_POST:") || line == "POST" {
            if last.is_some() && !postprocess_notified {
                postprocess_notified = true;
                emit(Event::Processing(j.id));
            }
        } else if let Some((p, cli_line, is_finished)) = parse_progress_line(line) {
            if (last.is_some()
                || p.fraction > 0.
                || p.speed > 0.
                || p.downloaded_bytes.is_some_and(|b| b > 0))
                && (p.fraction >= 1.
                    || last.is_none_or(|t: Instant| t.elapsed() > Duration::from_millis(180)))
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
    if !j.playlist || files.is_empty() {
        run_res?;
    } else if let Err(e) = &run_res {
        tracing::warn!(job_id = j.id, error = %e, "Playlist completed with some failed/unavailable items");
    }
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
        if j.playlist {
            let mut item = playlist_meta.remove(&path).unwrap_or_else(|| {
                let fname = dest.file_stem().and_then(|s| s.to_str()).unwrap_or("Item");
                let (idx, title) = fname
                    .split_once(" - ")
                    .and_then(|(n, rest)| {
                        n.trim()
                            .parse::<usize>()
                            .ok()
                            .map(|i| (i, rest.to_string()))
                    })
                    .unwrap_or((files.len(), fname.to_string()));
                PlaylistDownloadedItem {
                    index: idx,
                    title,
                    duration: 0,
                    file: dest.clone(),
                    audio: j.format.audio,
                }
            });
            item.file = dest.clone();
            emit(Event::PlaylistItemMoved { id: j.id, item });
        }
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

/// yt-dlp calls Ogg audio by its codec and rejects "ogg".
fn audio_format_name(format: &str) -> &str {
    if format == "ogg" { "vorbis" } else { format }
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
        assert_eq!(p.downloaded_bytes, Some(50));
        assert_eq!(p.total_bytes, Some(100));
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
    async fn progress_never_replaces_a_warning_read_between_two_updates() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("clipx-interleave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root)?;
        let exe = root.join("yt-dlp");
        // The pauses fix the order in which the two pipes are read.
        let script = r#"#!/bin/sh
while [ $# -gt 0 ]; do
  case "$1" in -P) shift; staging="$1" ;; esac
  shift
done
progress() {
  printf 'CX:{"downloaded_bytes":%s,"total_bytes":100,"speed":50,"eta":1,"status":"downloading"}\t[download]  %s.0%%%% of 100.00B\n' "$1" "$1"
}
printf "media" > "$staging/clip.mp4"
progress 20
sleep 0.2
echo "WARNING: between updates" >&2
sleep 0.2
progress 60
progress 80
printf 'FILE:"%s"\n' "$staging/clip.mp4"
"#;
        std::fs::write(&exe, script)?;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755))?;
        let mut settings = Settings {
            binaries: root.clone(),
            ..Default::default()
        };
        settings.terminal.enabled = true;
        let j = Job {
            id: 8,
            url: "https://example.org/watch?v=1".into(),
            folder: root.clone(),
            name: "clip".into(),
            output: "mp4".into(),
            ..Default::default()
        };
        let mut replaced = Vec::new();
        transfer(&settings, &j, |ev| {
            if let Event::Terminal(c) = ev
                && c.line.contains('%')
            {
                replaced.push(c.replace_last);
            }
        })
        .await?;
        assert_eq!(replaced, [false, false, true]);
        std::fs::remove_dir_all(&root)?;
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
# stdout and stderr are separate pipes; let the progress above be read first.
sleep 0.2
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
        // A line may only be replaced while it is still the last one. The order in
        // which the two pipes are read is not fixed, so compare with what came before.
        for pair in prog_chunks.windows(2) {
            let adjacent = chunks
                .windows(2)
                .any(|w| std::ptr::eq(&w[0], pair[0]) && std::ptr::eq(&w[1], pair[1]));
            assert_eq!(pair[1].replace_last, adjacent, "{}", pair[1].line);
        }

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

    #[test]
    fn validates_http_and_https_urls_strictly() {
        assert!(valid("https://example.com/watch?v=1"));
        assert!(valid("  http://youtube.com/watch?v=abc  "));
        assert!(valid("https://sub.domain.org:8443/path"));
        assert!(!valid(""));
        assert!(!valid("   "));
        assert!(!valid("not a url"));
        assert!(!valid("/home/user/video.mp4"));
        assert!(!valid("C:\\Users\\user\\video.mp4"));
        assert!(!valid("file:///etc/passwd"));
        assert!(!valid("ftp://example.com/video.mp4"));
        assert!(!valid("javascript:alert(1)"));
        assert!(!valid("https://"));
    }

    #[test]
    fn parses_ytdlp_playlist_item_progress_line() {
        assert_eq!(
            parse_playlist_item_line("[download] Downloading item 3 of 12"),
            Some((3, 12))
        );
        assert_eq!(
            parse_playlist_item_line("[download] Downloading item 1 of 7\r"),
            Some((1, 7))
        );
        assert_eq!(
            parse_playlist_item_line("[download] 45.2% of 10.00MiB"),
            None
        );
    }

    /// Needs a real yt-dlp: `cargo test -p clipx-downloader -- --ignored restricted_`.
    #[tokio::test]
    #[ignore = "runs the installed yt-dlp"]
    async fn restricted_ytdlp_cannot_reach_local_services() -> Result<()> {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let url = format!(
            "http://127.0.0.1:{}/video.mp4",
            listener.local_addr()?.port()
        );
        let guard = Guard::start().await?;
        let mut cmd = base(&Settings::default());
        guarded(&mut cmd, Some(&guard));
        let output = cmd.args(["-J", "--", &url]).output().await?;
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("403"));
        let reached = tokio::time::timeout(Duration::from_millis(100), listener.accept()).await;
        assert!(reached.is_err(), "the local service was contacted");
        Ok(())
    }

    /// Looks up metadata only; nothing is downloaded.
    #[tokio::test]
    #[ignore = "needs the network"]
    async fn restricted_lookup_of_a_public_video_works_through_the_guard() -> Result<()> {
        let url = "https://www.youtube.com/watch?v=jNQXAC9IVRw".to_owned();
        let media = inspect_restricted(&Settings::default(), url).await?;
        println!(
            "{} ({} s, {} formats)",
            media.title,
            media.duration,
            media.formats.len()
        );
        println!(
            "largest format: {:?} bytes",
            media.formats.iter().filter_map(|f| f.bytes).max()
        );
        assert!(!media.formats.is_empty());
        Ok(())
    }
}
