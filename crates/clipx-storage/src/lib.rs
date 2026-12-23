use anyhow::Result;
use clipx_core::{Job, Settings, State};
use rusqlite::Connection;
use std::{fs, path::PathBuf};
pub struct Store {
    db: Connection,
    config: PathBuf,
}
impl Store {
    pub fn open(dir: PathBuf, folder: PathBuf) -> Result<(Self, Settings, Vec<Job>)> {
        fs::create_dir_all(dir.join("cache"))?;
        let config = dir.join("settings.toml");
        let mut settings: Settings = if config.exists() {
            toml::from_str(&fs::read_to_string(&config)?)?
        } else {
            Settings::default()
        };
        if settings.folder.as_os_str().is_empty() {
            settings.folder = folder
        }
        settings.limit = settings.limit.clamp(1, 8);
        let db = Connection::open(dir.join("history.sqlite"))?;
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS jobs(id INTEGER PRIMARY KEY, payload TEXT NOT NULL);")?;
        let mut jobs = vec![];
        for row in db
            .prepare("SELECT payload FROM jobs ORDER BY id DESC")?
            .query_map([], |r| r.get::<_, String>(0))?
        {
            let mut j: Job = serde_json::from_str(&row?)?;
            if j.state.running() {
                j.state.transition(State::Interrupted);
            }
            jobs.push(j)
        }
        let store = Self { db, config };
        for j in &jobs {
            if j.state == State::Interrupted {
                store.save(j)?
            }
        }
        Ok((store, settings, jobs))
    }
    pub fn save(&self, j: &Job) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO jobs VALUES(?1,?2)",
            (j.id, serde_json::to_string(j)?),
        )?;
        Ok(())
    }
    pub fn remove(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM jobs WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn settings(&self, s: &Settings) -> Result<()> {
        let tmp = self.config.with_extension("tmp");
        fs::write(&tmp, toml::to_string_pretty(s)?)?;
        fs::rename(tmp, &self.config)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restores_v26_2_database_and_wal() -> Result<()> {
        // The fixture was written with SQLite 3.46.0 (libsqlite3-sys 0.30.1).
        // The playlist row is committed in the WAL but not checkpointed.
        let dir = std::env::temp_dir().join(format!("clipx-legacy-db-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join("history.sqlite"),
            include_bytes!("../tests/fixtures/history-v26.2.sqlite"),
        )?;
        fs::write(
            dir.join("history.sqlite-wal"),
            include_bytes!("../tests/fixtures/history-v26.2.sqlite-wal"),
        )?;
        fs::write(
            dir.join("settings.toml"),
            "limit = 3\nsmooth_scrolling = true\n",
        )?;

        let (store, settings, jobs) = Store::open(dir.clone(), dir.join("downloads"))?;
        assert_eq!(settings.limit, 3);
        assert_eq!(jobs.len(), 3);
        let playlist = &jobs[0];
        assert_eq!(playlist.id, 3);
        assert!(playlist.playlist);
        assert_eq!(playlist.playlist_done, 1);
        assert_eq!(playlist.playlist_files[0].title, "Track 1");
        assert_eq!(playlist.state, State::Interrupted);
        assert_eq!(jobs[1].state, State::Completed);
        assert!(jobs[1].history_hidden);
        assert_eq!(jobs[2].file, PathBuf::from("library/video.mp4"));
        store.save(&Job {
            name: "New download".into(),
            id: 4,
            ..Default::default()
        })?;
        drop(store);

        let (store, _, jobs) = Store::open(dir.clone(), dir.join("downloads"))?;
        assert_eq!(jobs.len(), 4);
        assert_eq!(jobs[0].name, "New download");
        let integrity: String = store
            .db
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        assert_eq!(integrity, "ok");
        assert!(rusqlite::version_number() >= 3_054_000);
        drop(store);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn recovery() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("clipx-test-{}", std::process::id()));
        let (store, mut s, _) = Store::open(dir.clone(), "/tmp".into())?;
        assert!(!s.sidebar_collapsed);
        assert!(s.library_expanded);
        assert!(s.types_expanded);
        assert!(s.open_on_double_click);
        assert!(s.open_on_enter);
        assert!(s.accent.is_empty());
        s.limit = 5;
        s.sidebar_collapsed = true;
        s.library_expanded = false;
        s.types_expanded = false;
        s.open_on_double_click = false;
        s.open_on_enter = false;
        s.accent = "#E06C75".into();
        store.settings(&s)?;
        store.save(&Job {
            state: State::Processing,
            ..Default::default()
        })?;
        drop(store);
        let (store, s, j) = Store::open(dir.clone(), "/tmp".into())?;
        assert_eq!(s.limit, 5);
        assert!(s.sidebar_collapsed);
        assert!(!s.library_expanded);
        assert!(!s.types_expanded);
        assert!(!s.open_on_double_click);
        assert!(!s.open_on_enter);
        assert_eq!(s.accent, "#E06C75");
        assert_eq!(j[0].state, State::Interrupted);
        store.remove(0)?;
        drop(store);
        // Verify legacy settings.toml with removed `smooth_scrolling` key still loads cleanly.
        fs::write(
            dir.join("settings.toml"),
            "smooth_scrolling = true\nlimit = 4\n",
        )?;
        let (store, legacy, _) = Store::open(dir.clone(), "/tmp".into())?;
        assert_eq!(legacy.limit, 4);
        assert!(!legacy.terminal.enabled);
        assert!(legacy.sections.general);
        assert!(!legacy.sections.advanced);
        drop(store);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
