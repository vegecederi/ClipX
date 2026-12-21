use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub folder: PathBuf,
    pub limit: usize,
    pub video: String,
    pub audio: String,
    pub quality: u32,
    pub clipboard: bool,
    pub notifications: bool,
    pub theme: String,
    pub reduce: bool,
    pub minimize: bool,
    pub binaries: PathBuf,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: PathBuf::new(),
            limit: 2,
            video: "mp4".into(),
            audio: "mp3".into(),
            quality: 1080,
            clipboard: false,
            notifications: true,
            theme: "Dark".into(),
            reduce: false,
            minimize: false,
            binaries: PathBuf::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Format {
    pub selector: String,
    pub ext: String,
    pub quality: String,
    pub height: u32,
    pub audio: bool,
    pub bytes: Option<u64>,
    pub merge: bool,
}
#[derive(Debug, Clone, Default)]
pub struct Media {
    pub url: String,
    pub title: String,
    pub author: String,
    pub site: String,
    pub duration: u64,
    pub thumb: String,
    pub playlist: bool,
    pub formats: Vec<Format>,
    pub subs: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum State {
    #[default]
    Queued,
    Downloading,
    Processing,
    Paused,
    Interrupted,
    Cancelled,
    Failed,
    Completed,
}
impl State {
    pub fn retryable(self) -> bool {
        matches!(
            self,
            Self::Paused | Self::Interrupted | Self::Failed | Self::Cancelled
        )
    }
    /// Only a resumed job can leave a stopped state. Repeated transitions are no-ops.
    pub fn transition(&mut self, next: Self) -> bool {
        use State::*;
        let allowed = match (*self, next) {
            (Queued, Downloading | Paused | Cancelled) => true,
            (Downloading, Processing) | (Processing, Downloading) => true,
            (s, Completed | Interrupted | Paused | Failed | Cancelled) => s.running(),
            (s, Queued) => s.retryable(),
            _ => false,
        };
        if allowed {
            *self = next;
        }
        allowed
    }
    pub fn running(self) -> bool {
        matches!(self, Self::Downloading | Self::Processing)
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Job {
    pub id: i64,
    pub url: String,
    pub name: String,
    pub folder: PathBuf,
    pub thumbnail: PathBuf,
    pub format: Format,
    pub output: String,
    pub sub: String,
    pub playlist: bool,
    pub state: State,
    pub error: String,
    pub file: PathBuf,
}
#[derive(Debug, Clone, Copy, Default)]
pub struct Progress {
    pub fraction: f32,
    pub speed: f64,
    pub eta: Option<u64>,
}
pub fn filename(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(100)
        .collect::<String>()
        .trim_matches([' ', '.'])
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_stays_in_its_directory() {
        for name in ["../test", r"C:\foo\bar", "a/b", "my\nvideo"] {
            assert_eq!(
                std::path::Path::new(&filename(name)).components().count(),
                1
            );
        }
        assert_eq!(filename(" .. "), "");
        assert_eq!(filename("Vídeo № 3"), "Vídeo № 3");
    }
}

#[cfg(test)]
mod lifecycle {
    use super::State::*;
    #[test]
    fn late_and_duplicate_events() {
        let mut s = Queued;
        assert!(!s.transition(Completed));
        for step in [Downloading, Processing, Downloading, Processing, Completed] {
            assert!(s.transition(step))
        }
        for late in [
            Completed,
            Downloading,
            Processing,
            Failed,
            Cancelled,
            Queued,
            Paused,
        ] {
            assert!(!s.transition(late));
            assert_eq!(s, Completed)
        }
    }
    #[test]
    fn stopped_jobs_require_explicit_retry() {
        for stop in [Failed, Paused, Cancelled, Interrupted] {
            let mut s = Processing;
            assert!(s.transition(stop));
            assert!(!s.transition(Completed));
            assert!(!s.transition(Downloading));
            assert!(s.transition(Queued));
            assert!(s.transition(Downloading));
        }
    }
}
