pub mod usage;
use anyhow::{Context, Result, ensure};
use clipx_core::{Job, Settings, State};
use rusqlite::{Connection, OpenFlags};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// Current SQLite schema version stored via `PRAGMA user_version`.
/// Version 1 matches the v26.2–v26.4.x table layout (`jobs(id, payload, queue_order)`),
/// keeping rollbacks non-destructive across patch releases.
pub const DB_SCHEMA_VERSION: u32 = 1;

/// Consistent pre-update backup snapshot of user data (`history.sqlite` + `settings.toml`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateDbBackup {
    pub dir: PathBuf,
    pub sqlite_path: PathBuf,
    pub settings_path: Option<PathBuf>,
    pub schema_version: u32,
}

fn sanitize_backup_label(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() || cleaned.contains("..") {
        "previous".to_owned()
    } else {
        cleaned
    }
}

fn copy_file_atomic(src: &Path, dst: &Path) -> Result<()> {
    let parent = dst
        .parent()
        .context("Backup destination has no parent directory")?;
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(
        ".{}.tmp",
        dst.file_name().unwrap_or_default().to_string_lossy()
    ));
    let mut reader = fs::File::open(src).with_context(|| format!("Open {}", src.display()))?;
    let mut writer = fs::File::create(&tmp).with_context(|| format!("Create {}", tmp.display()))?;
    std::io::copy(&mut reader, &mut writer)?;
    writer.flush()?;
    writer.sync_all()?;
    drop(writer);
    fs::rename(&tmp, dst)?;
    Ok(())
}

/// Reads `PRAGMA user_version` from a SQLite file without modifying it.
pub fn read_sqlite_user_version(db_path: &Path) -> Result<u32> {
    ensure!(db_path.is_file(), "SQLite database does not exist");
    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let ver: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    Ok(u32::try_from(ver.max(0)).unwrap_or(0))
}

/// Checkpoints the WAL and creates an atomic pre-update backup of `history.sqlite`
/// and `settings.toml` inside `<data_dir>/updates/db-backup-<from_version>/`.
///
/// Must be called when no active writer holds locks, or safely after `Store` closes.
pub fn backup_data_for_update(
    data_dir: &Path,
    from_version: &str,
) -> Result<Option<UpdateDbBackup>> {
    let db_path = data_dir.join("history.sqlite");
    if !db_path.is_file() {
        return Ok(None);
    }
    let schema_version = {
        let conn = Connection::open(&db_path)?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        let ver: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        u32::try_from(ver.max(0)).unwrap_or(0)
    };
    let label = sanitize_backup_label(from_version);
    let backup_dir = data_dir.join("updates").join(format!("db-backup-{label}"));
    fs::create_dir_all(&backup_dir)?;
    let sqlite_dst = backup_dir.join("history.sqlite");
    copy_file_atomic(&db_path, &sqlite_dst)?;

    let settings_src = data_dir.join("settings.toml");
    let settings_path = if settings_src.is_file() {
        let settings_dst = backup_dir.join("settings.toml");
        copy_file_atomic(&settings_src, &settings_dst)?;
        Some(settings_dst)
    } else {
        None
    };

    Ok(Some(UpdateDbBackup {
        dir: backup_dir,
        sqlite_path: sqlite_dst,
        settings_path,
        schema_version,
    }))
}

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
        settings.ensure_valid_profiles();
        let db = Connection::open(dir.join("history.sqlite"))?;
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS jobs(id INTEGER PRIMARY KEY, payload TEXT NOT NULL);")?;
        // Older libraries use the job ID as their insertion order.
        let has_order: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('jobs') WHERE name='queue_order')",
            [],
            |row| row.get(0),
        )?;
        if !has_order {
            db.execute("ALTER TABLE jobs ADD COLUMN queue_order INTEGER", [])?;
        }
        let schema_ver: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if schema_ver == 0 {
            db.execute_batch(&format!("PRAGMA user_version = {DB_SCHEMA_VERSION};"))?;
        }
        let mut jobs = vec![];
        for row in db
            .prepare("SELECT payload FROM jobs ORDER BY COALESCE(queue_order, id) DESC, id DESC")?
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
            "INSERT INTO jobs(id, payload) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET payload=excluded.payload",
            (j.id, serde_json::to_string(j)?),
        )?;
        Ok(())
    }
    /// Persist the worker's newest-first order atomically, independently of progress updates.
    pub fn save_order(&mut self, jobs: &[Job]) -> Result<()> {
        let tx = self.db.transaction()?;
        {
            let mut update = tx.prepare("UPDATE jobs SET queue_order=?1 WHERE id=?2")?;
            for (rank, job) in jobs.iter().rev().enumerate() {
                update.execute((i64::try_from(rank)? + 1, job.id))?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    pub fn remove(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM jobs WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn db_schema_version(&self) -> Result<u32> {
        let ver: i64 = self
            .db
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        Ok(u32::try_from(ver.max(0)).unwrap_or(0))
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
    #[test]
    fn clippy_settings_survive_the_settings_file() {
        use clipx_core::assistant::AiProvider;
        let mut settings = clipx_core::Settings::default();
        settings.clippy.provider = Some(AiProvider::OpenAiCompatible);
        settings.clippy.temperature = Some(0.5);
        let prefs = settings.clippy.prefs_mut(AiProvider::OpenAiCompatible);
        prefs.model = "local".into();
        prefs.base_url = "http://localhost:1234/v1".into();
        let text = toml::to_string_pretty(&settings).unwrap();
        let read: clipx_core::Settings = toml::from_str(&text).unwrap();
        assert_eq!(read.clippy, settings.clippy);
    }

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
        assert!(!jobs[1].favorite);
        assert_eq!(jobs[2].file, PathBuf::from("library/video.mp4"));
        assert!(!jobs[2].favorite);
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
        assert!(s.open_on_double_click);
        assert!(s.open_on_enter);
        assert!(s.accent.is_empty());
        s.limit = 5;
        s.sidebar_collapsed = true;
        s.library_expanded = false;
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
        assert!(!s.open_on_double_click);
        assert!(!s.open_on_enter);
        assert_eq!(s.accent, "#E06C75");
        assert_eq!(j[0].state, State::Interrupted);
        store.remove(0)?;
        drop(store);
        // Verify legacy settings.toml with removed keys still loads cleanly.
        fs::write(
            dir.join("settings.toml"),
            "smooth_scrolling = true\ntypes_expanded = false\nlast_page = \"Video\"\nlimit = 4\n",
        )?;
        let (store, legacy, _) = Store::open(dir.clone(), "/tmp".into())?;
        assert_eq!(legacy.limit, 4);
        assert!(!legacy.terminal.enabled);
        assert!(legacy.terminal.show_in_sidebar);
        assert!(legacy.converter.enabled);
        assert!(legacy.compressor.enabled);
        assert!(legacy.compressor.output_dir.as_os_str().is_empty());
        assert!(legacy.sections.general);
        assert!(!legacy.sections.advanced);
        drop(store);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn loads_legacy_config_with_removed_clipboard_on_focus_pref() -> Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "clipx-legacy-clipboard-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join("settings.toml"),
            "clipboard = true\nauto_paste_links = false\nvideo = \"mkv\"\n",
        )?;

        let (store, s, _) = Store::open(dir.clone(), dir.join("downloads"))?;
        assert!(!s.auto_paste_links);
        assert_eq!(s.video, "mkv");
        store.settings(&s)?;
        let saved = fs::read_to_string(dir.join("settings.toml"))?;
        assert!(
            !saved
                .lines()
                .any(|l| l.trim_start().starts_with("clipboard "))
        );
        assert!(saved.contains("auto_paste_links = false"));
        drop(store);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn migrates_legacy_smart_prefs_and_persists_profiles() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("clipx-profiles-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join("settings.toml"),
            "video = \"mkv\"\nquality = 2160\nembed_thumbnail = true\n",
        )?;

        let (store, mut s, _) = Store::open(dir.clone(), dir.join("downloads"))?;
        assert!(s.profiles_migrated);
        assert_eq!(s.active_profile_id, clipx_core::profiles::PROFILE_ID_HIGH);
        let active = s.active_profile();
        assert_eq!(active.output_format, "mkv");
        assert_eq!(active.max_resolution, 2160);
        assert!(active.embed_thumbnail);

        let custom_id = s.create_profile(
            "Podcast Audio".into(),
            clipx_core::profiles::ProfileMediaType::Audio,
        );
        s.active_profile_id = custom_id.clone();
        store.settings(&s)?;
        drop(store);

        let (store, reloaded, _) = Store::open(dir.clone(), dir.join("downloads"))?;
        assert_eq!(reloaded.active_profile_id, custom_id);
        assert!(reloaded.profile_by_id(&custom_id).is_some());
        drop(store);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn persists_profile_save_to_and_organize_mode_across_restarts() -> Result<()> {
        use clipx_core::profiles::OrganizeMode;
        let dir = std::env::temp_dir().join(format!("clipx-dest-persist-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (store, mut s, _) = Store::open(dir.clone(), dir.join("downloads"))?;
        let pid = s.create_profile(
            "External".into(),
            clipx_core::profiles::ProfileMediaType::Video,
        );
        let custom_dest = dir.join("custom-vol").join("Mídia");
        let prof = s.profile_by_id_mut(&pid).unwrap();
        prof.use_default_folder = false;
        prof.custom_folder = custom_dest.clone();
        prof.set_organize_mode(OrganizeMode::Disabled);
        store.settings(&s)?;
        drop(store);

        let (store, reloaded, _) = Store::open(dir.clone(), dir.join("downloads"))?;
        let loaded = reloaded.profile_by_id(&pid).unwrap();
        assert!(!loaded.use_default_folder);
        assert_eq!(loaded.custom_folder, custom_dest);
        assert_eq!(loaded.effective_organize_mode(), OrganizeMode::Disabled);
        drop(store);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn persists_favorites_across_restarts_and_survives_clear_history() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("clipx-fav-persist-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (store, _, _) = Store::open(dir.clone(), dir.join("downloads"))?;
        let job = Job {
            id: 42,
            name: "Favorite Clip".into(),
            file: dir.join("downloads/favorite.mp4"),
            state: State::Completed,
            favorite: true,
            ..Default::default()
        };
        store.save(&job)?;
        drop(store);

        let (store, _, jobs) = Store::open(dir.clone(), dir.join("downloads"))?;
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].favorite);
        let mut hidden = jobs[0].clone();
        hidden.history_hidden = true;
        store.save(&hidden)?;
        drop(store);

        let (store, _, reloaded) = Store::open(dir.clone(), dir.join("downloads"))?;
        assert_eq!(reloaded.len(), 1);
        assert!(reloaded[0].history_hidden);
        assert!(reloaded[0].favorite);
        drop(store);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn tracks_schema_version_and_creates_consistent_update_backup() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("clipx-backup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let data_dir = dir.clone();
        let (store, mut s, _) = Store::open(data_dir.clone(), data_dir.join("downloads"))?;
        assert_eq!(store.db_schema_version()?, DB_SCHEMA_VERSION);
        s.updates.auto_download = false;
        s.updates.auto_install = true;
        store.settings(&s)?;
        store.save(&Job {
            id: 7,
            name: "Keep me".into(),
            favorite: true,
            state: State::Completed,
            ..Default::default()
        })?;
        drop(store);

        let backup = backup_data_for_update(&data_dir, "v26.4.2")?.expect("backup must be created");
        assert_eq!(backup.schema_version, DB_SCHEMA_VERSION);
        assert_eq!(
            read_sqlite_user_version(&backup.sqlite_path)?,
            DB_SCHEMA_VERSION
        );
        assert!(backup.settings_path.as_deref().is_some_and(Path::is_file));
        let backup_settings: Settings =
            toml::from_str(&fs::read_to_string(backup.settings_path.unwrap())?)?;
        assert!(!backup_settings.updates.auto_download);
        assert!(backup_settings.updates.auto_install);
        // Verify traversal characters are sanitized out of backup folder names.
        let safe_backup = backup_data_for_update(&data_dir, "../../evil")?.expect("backup created");
        assert!(safe_backup.dir.starts_with(data_dir.join("updates")));
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
