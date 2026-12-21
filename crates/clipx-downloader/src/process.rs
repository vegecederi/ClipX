use super::*;
use anyhow::{Context, ensure};
use clipx_platform::{Process, command, executable};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    time::{Duration, Instant},
};
use tokio::io::{AsyncBufReadExt, BufReader};

pub fn valid(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some())
}
pub async fn versions(dir: &Path) -> String {
    let mut results = vec![];
    for (bin, flag) in [
        ("yt-dlp", "--version"),
        ("ffmpeg", "-version"),
        ("ffprobe", "-version"),
    ] {
        let version = match tokio::time::timeout(
            Duration::from_secs(10),
            command(dir, bin).arg(flag).output(),
        )
        .await
        {
            Ok(Ok(out)) if out.status.success() => String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .nth(if bin == "yt-dlp" { 0 } else { 2 })
                .unwrap_or("?")
                .to_string(),
            _ => "Unavailable".into(),
        };
        results.push(format!("{bin}  {version}"));
    }
    results.join("   ·   ")
}
fn base(dir: &Path) -> tokio::process::Command {
    let mut cmd = command(dir, "yt-dlp");
    cmd.args(["--ignore-config", "--no-colors", "--socket-timeout", "20"]);
    if let Some(parent) = executable(dir, "ffmpeg").parent()
        && !parent.as_os_str().is_empty()
    {
        cmd.arg("--ffmpeg-location").arg(parent);
    }
    cmd
}
/// Read both streams while monitoring the process itself. EOF is not an exit
/// notification: grandchildren can inherit a writer even after yt-dlp exits.
async fn supervise(mut child: Process, mut line: impl FnMut(&str) -> Result<()>) -> Result<()> {
    let group = child.0.id();
    let mut stdout = BufReader::new(child.0.stdout.take().context("Missing stdout")?).lines();
    let mut stderr = BufReader::new(child.0.stderr.take().context("Missing stderr")?).lines();
    let mut diagnostic = String::new();
    let status = {
        let mut drain = std::pin::pin!(async {
            let (mut out, mut err) = (true, true);
            while out || err {
                tokio::select! {
                    result=stdout.next_line(),if out=>match result?{
                        Some(text)=>line(&text)?,
                        None=>out=false,
                    },
                    result=stderr.next_line(),if err=>match result?{
                        Some(text) if !text.is_empty()=>diagnostic=text.chars().take(800).collect(),
                        Some(_)=>(),
                        None=>err=false,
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
pub async fn inspect(dir: &Path, url: String) -> Result<Media> {
    ensure!(valid(&url), "Enter an HTTP or HTTPS media URL");
    let child = Process(
        base(dir)
            .args(["-J", "--playlist-items", "1", "--skip-download", "--", &url])
            .spawn()
            .context("Cannot start yt-dlp")?,
    );
    let mut data = String::new();
    supervise(child, |line| {
        data.push_str(line);
        Ok(())
    })
    .await?;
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
    transfer(dir, j, |event| {
        let _ = tx.try_send(event);
    })
    .await
}
pub async fn transfer(dir: &Path, j: &Job, mut emit: impl FnMut(Event)) -> Result<PathBuf> {
    ensure!(
        valid(&j.url) && !j.name.is_empty() && filename(&j.name) == j.name,
        "Invalid URL or filename"
    );
    tokio::fs::create_dir_all(&j.folder).await?;
    let mut cmd = base(dir);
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
    cmd.args([
        "--continue",
        "--no-overwrites",
        "--newline",
        "--progress",
        "--progress-delta",
        "0.25",
        "--progress-template",
        "download:CX:%(progress.{downloaded_bytes,total_bytes,total_bytes_estimate,speed,eta,status})j",
        "--progress-template",
        "postprocess:POST",
        "--print",
        "after_move:FILE:%(filepath)j",
        "--no-simulate",
        "-P",
    ])
    .arg(&staging)
    .args(["-o", &template, "-f", &j.format.selector]);
    if j.format.audio {
        cmd.args(["-x", "--audio-format", &j.output]);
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
    let child = Process(
        cmd.args(["--", &j.url])
            .spawn()
            .context("Cannot start yt-dlp")?,
    );
    let mut files = Vec::<PathBuf>::new();
    let mut last = None;
    supervise(child, |line| {
        if let Some(path) = line.strip_prefix("FILE:") {
            files.push(serde_json::from_str(path).context("Invalid after_move path")?);
        } else if line == "POST" && last.is_some() {
            emit(Event::Processing(j.id));
        } else if let Some(p) = clipx_media::progress(line)
            && (p.fraction >= 1.
                || last.is_none_or(|t: Instant| t.elapsed() > Duration::from_millis(180)))
        {
            last = Some(Instant::now());
            emit(Event::Progress(j.id, p));
        }
        Ok(())
    })
    .await?;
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

/// Fall back to a local frame when the extractor did not provide cover art.
pub async fn poster(dir: &Path, path: &Path, cache: &Path) -> Option<PathBuf> {
    let mut hash = DefaultHasher::new();
    path.hash(&mut hash);
    let dest = cache.join(format!("poster-{:x}.jpg", hash.finish()));
    let mut child = Process(
        command(dir, "ffmpeg")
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
}
