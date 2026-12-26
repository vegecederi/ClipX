use super::*;
use clipx_platform::storage::{DestinationPathStatus, DiskVolumeInfo, VolumeStatus};
use clipx_storage::usage::{StorageUsageReport, calculate_storage_usage};

const LOW_SPACE_BYTES: u64 = 10 * 1024 * 1024 * 1024;
const CRITICAL_SPACE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub(crate) const REFRESH_ROTATION_MS: u64 = 600;

/// Returns milliseconds needed to complete the current full 360° rotation cycle,
/// guaranteeing at least one complete rotation even when a query finishes instantly.
pub(crate) fn remaining_rotation_ms(elapsed_ms: u64, period_ms: u64) -> u64 {
    if period_ms == 0 {
        return 0;
    }
    if elapsed_ms == 0 {
        return period_ms;
    }
    let rem = elapsed_ms % period_ms;
    if rem == 0 { 0 } else { period_ms - rem }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StorageBarLevel {
    Normal,
    Warning,
    Critical,
}

pub(crate) fn storage_bar_level(info: &DiskVolumeInfo) -> StorageBarLevel {
    let pct = info.used_fraction() * 100.0;
    if pct >= 95.0 || info.available_bytes < CRITICAL_SPACE_BYTES {
        StorageBarLevel::Critical
    } else if pct >= 85.0 || info.available_bytes < LOW_SPACE_BYTES {
        StorageBarLevel::Warning
    } else {
        StorageBarLevel::Normal
    }
}

pub(crate) fn storage_bar_color(level: StorageBarLevel, p: Palette) -> Hsla {
    match level {
        StorageBarLevel::Normal => p.accent,
        StorageBarLevel::Warning => p.warn,
        StorageBarLevel::Critical => p.bad,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StorageVolumeEntry {
    pub key: String,
    pub status: VolumeStatus,
    pub primary_path: PathBuf,
    pub is_global: bool,
    pub profile_names: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StorageSnapshot {
    pub volumes: Vec<StorageVolumeEntry>,
    pub usage: StorageUsageReport,
}

/// Computes a stable cache key for all configured download destinations (global + custom profiles).
pub(crate) fn destinations_cache_key(prefs: &Settings) -> String {
    let mut parts = Vec::with_capacity(prefs.download_profiles.len() + 1);
    let global = if prefs.folder.as_os_str().is_empty() {
        clipx_platform::default_downloads_dir()
    } else {
        prefs.folder.clone()
    };
    parts.push(format!("global:{}", global.display()));
    for pr in &prefs.download_profiles {
        if !pr.use_default_folder {
            parts.push(format!(
                "prof:{}:{}:{}",
                pr.id,
                pr.name,
                pr.custom_folder.display()
            ));
        }
    }
    parts.join("|")
}

/// Translates a non-mutating `DestinationPathStatus` into a concise localized warning message.
pub(crate) fn destination_status_message(status: &DestinationPathStatus) -> Option<String> {
    match status {
        DestinationPathStatus::Ok => None,
        DestinationPathStatus::Empty => Some(i18n::t("profile-dest-empty")),
        DestinationPathStatus::Disconnected => Some(i18n::t("profile-dest-disconnected")),
        DestinationPathStatus::NotWritable => Some(i18n::t("profile-dest-not-writable")),
        DestinationPathStatus::NotADirectory | DestinationPathStatus::Invalid(_) => {
            Some(i18n::t("profile-dest-invalid"))
        }
    }
}

/// Aggregates deduplicated storage volume entries purely from ClipX's configured destinations
/// (global default folder + profiles with custom folders). Never lists unrelated system disks.
pub(crate) fn collect_volume_entries(
    global_folder: &std::path::Path,
    custom_profiles: &[(String, PathBuf)],
    mut query: impl FnMut(&std::path::Path) -> VolumeStatus,
) -> Vec<StorageVolumeEntry> {
    let mut entries: Vec<StorageVolumeEntry> = Vec::new();
    let mut push = |path: &std::path::Path, is_global: bool, profile_name: Option<&str>| {
        if path.as_os_str().is_empty() {
            return;
        }
        let status = query(path);
        let key = match &status {
            VolumeStatus::Available(info) => info.volume_id.clone(),
            VolumeStatus::DisconnectedOrMissing { path, .. }
            | VolumeStatus::Unavailable { path, .. } => {
                format!("path:{}", path.to_string_lossy().to_ascii_lowercase())
            }
        };
        if let Some(existing) = entries.iter_mut().find(|e| e.key == key) {
            if is_global && !existing.is_global {
                existing.is_global = true;
                existing.primary_path = path.to_path_buf();
            }
            if let Some(name) = profile_name
                && !existing.profile_names.iter().any(|n| n == name)
            {
                existing.profile_names.push(name.to_string());
            }
        } else {
            let mut profile_names = Vec::new();
            if let Some(name) = profile_name {
                profile_names.push(name.to_string());
            }
            entries.push(StorageVolumeEntry {
                key,
                status,
                primary_path: path.to_path_buf(),
                is_global,
                profile_names,
            });
        }
    };

    push(global_folder, true, None);
    for (name, path) in custom_profiles {
        if !path.as_os_str().is_empty() {
            push(path, false, Some(name.as_str()));
        }
    }
    // Keep the global default volume highlighted first.
    entries.sort_by_key(|e| !e.is_global);
    entries
}

/// Runs all filesystem volume queries and managed storage usage accounting.
/// MUST be executed on a background thread, never on the UI render thread.
pub(crate) fn compute_storage_snapshot(
    data_dir: PathBuf,
    global_folder: PathBuf,
    custom_profiles: Vec<(String, PathBuf)>,
    jobs: Vec<Job>,
) -> StorageSnapshot {
    let volumes = collect_volume_entries(
        &global_folder,
        &custom_profiles,
        clipx_platform::storage::query_volume_for_path,
    );
    let mut temp_roots = Vec::with_capacity(custom_profiles.len() + 1);
    temp_roots.push(global_folder);
    for (_, p) in &custom_profiles {
        if !p.as_os_str().is_empty() {
            temp_roots.push(p.clone());
        }
    }
    let usage = calculate_storage_usage(&data_dir, &jobs, &temp_roots);
    StorageSnapshot { volumes, usage }
}

/// Schedules an async non-mutating check for `path` and caches the result in `AppController`.
pub(crate) fn request_destination_check(path: PathBuf, cx: &mut App) {
    if path.as_os_str().is_empty() {
        return;
    }
    {
        let c = cx.global_mut::<AppController>();
        if c.dest_status_pending.contains(&path) || c.dest_status_cache.contains_key(&path) {
            return;
        }
        c.dest_status_pending.insert(path.clone());
    }
    let bg = cx.background_executor().clone();
    cx.spawn(async move |cx| {
        let p_check = path.clone();
        let status = bg
            .spawn(async move { clipx_platform::storage::check_destination_status(&p_check) })
            .await;
        cx.update(|cx| {
            let c = cx.global_mut::<AppController>();
            c.dest_status_pending.remove(&path);
            c.dest_status_cache.insert(path, status);
            cx.refresh_windows();
        });
    })
    .detach();
}

/// Drops a cached destination status (e.g. after picking or editing a folder) and re-checks async.
pub(crate) fn recheck_destination(path: PathBuf, cx: &mut App) {
    if path.as_os_str().is_empty() {
        return;
    }
    cx.global_mut::<AppController>()
        .dest_status_cache
        .remove(&path);
    request_destination_check(path, cx);
}

impl Screen {
    pub(crate) fn invalidate_storage(&mut self) {
        self.storage_dirty = true;
    }

    pub(crate) fn ensure_storage_loaded(&mut self, cx: &mut Context<Self>) {
        if self.storage_loading {
            return;
        }
        if self.storage_snapshot.is_none() || self.storage_dirty {
            self.refresh_storage(cx);
        }
    }

    pub(crate) fn refresh_storage(&mut self, cx: &mut Context<Self>) {
        // Prevent overlapping refreshes from repeated clicks.
        if self.storage_loading {
            return;
        }
        self.storage_generation = self.storage_generation.wrapping_add(1);
        self.storage_spin_token = self.storage_spin_token.wrapping_add(1);
        let generation = self.storage_generation;
        let spin_token = self.storage_spin_token;
        let reduce = self.prefs.reduce || cx.reduce_motion();
        self.storage_loading = true;
        self.storage_dirty = false;
        self.storage_refresh_spin_active = !reduce;
        self.storage_spin_started_at = Some(std::time::Instant::now());

        let data_dir = clipx_platform::directories().0;
        let global_folder = if self.prefs.folder.as_os_str().is_empty() {
            clipx_platform::default_downloads_dir()
        } else {
            self.prefs.folder.clone()
        };
        let custom_profiles: Vec<(String, PathBuf)> = self
            .prefs
            .download_profiles
            .iter()
            .filter(|pr| !pr.use_default_folder && !pr.custom_folder.as_os_str().is_empty())
            .map(|pr| (pr.name.clone(), pr.custom_folder.clone()))
            .collect();
        let jobs = self.jobs.clone();
        let bg = cx.background_executor().clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let snapshot = bg
                .spawn(async move {
                    compute_storage_snapshot(data_dir, global_folder, custom_profiles, jobs)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                // Discard stale results if another refresh superseded this task.
                if s.storage_generation != generation {
                    return;
                }
                s.storage_snapshot = Some(snapshot);
                s.storage_loading = false;
                let cur_reduce = s.prefs.reduce || cx.reduce_motion();
                if cur_reduce || !s.storage_refresh_spin_active {
                    s.storage_refresh_spin_active = false;
                    s.storage_spin_started_at = None;
                    cx.notify();
                    return;
                }
                let elapsed_ms = s
                    .storage_spin_started_at
                    .map(|t| t.elapsed().as_millis() as u64)
                    .unwrap_or(0);
                let rem_ms = remaining_rotation_ms(elapsed_ms, REFRESH_ROTATION_MS);
                if rem_ms == 0 {
                    s.storage_refresh_spin_active = false;
                    s.storage_spin_started_at = None;
                    cx.notify();
                    return;
                }
                let bg_timer = cx.background_executor().clone();
                cx.spawn(async move |this2, cx2| {
                    bg_timer.timer(Duration::from_millis(rem_ms)).await;
                    let _ = this2.update(cx2, |s2, cx2| {
                        if s2.storage_spin_token == spin_token && !s2.storage_loading {
                            s2.storage_refresh_spin_active = false;
                            s2.storage_spin_started_at = None;
                            cx2.notify();
                        }
                    });
                })
                .detach();
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn storage_sections(&self, p: Palette, cx: &Context<Self>) -> Vec<Div> {
        let mono = mono_font(cx);
        let secondary = secondary_font(cx);
        let reduce = self.prefs.reduce || cx.reduce_motion();
        let loading = self.storage_loading;
        let spinning = self.storage_refresh_spin_active && !reduce;

        let refresh_icon: AnyElement = if spinning {
            icon("refresh-cw")
                .size(px(13.))
                .text_color(if loading { p.dim } else { p.text_secondary })
                .with_animation(
                    ("storage-refresh-spin", self.storage_spin_token as usize),
                    Animation::new(Duration::from_millis(REFRESH_ROTATION_MS)).repeat(),
                    |i, t| i.rotate(Radians(t * std::f32::consts::TAU)),
                )
                .into_any_element()
        } else {
            icon("refresh-cw")
                .size(px(13.))
                .text_color(if loading { p.dim } else { p.text_secondary })
                .into_any_element()
        };
        let refresh_btn = row()
            .id("storage-refresh-btn")
            .h(px(28.))
            .px(px(10.))
            .gap(px(6.))
            .flex_shrink_0()
            .items_center()
            .rounded(px(6.))
            .border_1()
            .border_color(p.line)
            .bg(p.elevated)
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if loading { p.dim } else { p.text })
            .when(!loading, |r| {
                r.cursor_pointer()
                    .hover(|d| d.bg(p.hover).border_color(p.line_active))
                    .active(|d| d.bg(p.selected))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.refresh_storage(cx);
                    }))
            })
            .child(refresh_icon)
            .child(div().flex_shrink_0().child(i18n::t("storage-refresh")));

        let disk_header = crate::panel::settings_section_header(
            i18n::t("settings-sub-storage-disk"),
            Some(refresh_btn.into_any_element()),
            p,
            cx,
        );

        let mut disk_cards = col().w_full().gap(px(10.));
        if let Some(ref snapshot) = self.storage_snapshot {
            for (idx, entry) in snapshot.volumes.iter().enumerate() {
                disk_cards = disk_cards.child(render_volume_card(
                    idx,
                    entry,
                    p,
                    mono.clone(),
                    secondary.clone(),
                    reduce,
                ));
            }
        } else {
            disk_cards = disk_cards.child(
                div()
                    .w_full()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(p.line.opacity(0.78))
                    .bg(p.rail)
                    .px(px(16.))
                    .py(px(20.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        icon("hard-drive")
                            .size(px(16.))
                            .text_color(p.dim)
                            .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .font_family(secondary.clone())
                            .text_size(px(12.5))
                            .text_color(p.dim)
                            .child(i18n::t("storage-refreshing")),
                    ),
            );
        }

        let disk_section = col()
            .w_full()
            .flex_shrink_0()
            .gap(px(8.))
            .child(disk_header)
            .child(disk_cards);

        // Section 2: ClipX storage usage
        let usage = self
            .storage_snapshot
            .as_ref()
            .map(|s| &s.usage)
            .cloned()
            .unwrap_or_default();
        let has_snapshot = self.storage_snapshot.is_some();

        let usage_rows: &[(&str, &str, u64)] = &[
            ("film", "storage-usage-videos", usage.videos_bytes),
            ("music", "storage-usage-audio", usage.audio_bytes),
            (
                "list-video",
                "storage-usage-playlists",
                usage.playlists_bytes,
            ),
            ("file", "storage-usage-other", usage.other_bytes),
            ("database", "storage-usage-cache", usage.cache_bytes),
            ("hourglass", "storage-usage-temp", usage.temp_bytes),
        ];

        let mut usage_card = div()
            .w_full()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line.opacity(0.78))
            .bg(p.rail)
            .overflow_hidden();

        for (i, &(glyph, key, bytes)) in usage_rows.iter().enumerate() {
            let val_text = if has_snapshot {
                i18n::fmt_bytes(bytes)
            } else {
                "—".into()
            };
            usage_card = usage_card.child(
                row()
                    .w_full()
                    .h(px(42.))
                    .px(px(16.))
                    .gap(px(10.))
                    .items_center()
                    .justify_between()
                    .when(i > 0, |d| d.border_t_1().border_color(p.line.opacity(0.5)))
                    .child(
                        row()
                            .gap(px(10.))
                            .items_center()
                            .min_w_0()
                            .child(icon(glyph).size(px(14.)).text_color(p.dim).flex_shrink_0())
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(p.text)
                                    .truncate()
                                    .child(i18n::t(key)),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_family(mono.clone())
                            .text_size(px(12.5))
                            .text_color(p.text_secondary)
                            .child(val_text),
                    ),
            );
        }

        let total_text = if has_snapshot {
            i18n::fmt_bytes(usage.total_bytes)
        } else {
            "—".into()
        };
        usage_card = usage_card.child(
            row()
                .w_full()
                .h(px(46.))
                .px(px(16.))
                .gap(px(10.))
                .items_center()
                .justify_between()
                .border_t_1()
                .border_color(p.line)
                .bg(p.bg.opacity(0.35))
                .child(
                    row()
                        .gap(px(10.))
                        .items_center()
                        .child(
                            icon("hard-drive")
                                .size(px(14.))
                                .text_color(p.accent)
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(i18n::t("storage-usage-total")),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(mono)
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(total_text),
                ),
        );

        let usage_section = col()
            .w_full()
            .flex_shrink_0()
            .gap(px(8.))
            .child(crate::panel::settings_section_header(
                i18n::t("settings-sub-storage-usage"),
                None,
                p,
                cx,
            ))
            .child(usage_card)
            .child(
                div()
                    .px(px(2.))
                    .font_family(secondary)
                    .text_size(px(11.5))
                    .text_color(p.dim)
                    .child(i18n::t("storage-usage-note")),
            );

        vec![disk_section, usage_section]
    }
}

fn render_volume_card(
    idx: usize,
    entry: &StorageVolumeEntry,
    p: Palette,
    mono: SharedString,
    secondary: SharedString,
    reduce: bool,
) -> Div {
    let open_path = entry.primary_path.clone();
    let display_path = entry.primary_path.display().to_string();
    let open_btn = Button::new(SharedString::from(format!("storage-open-{idx}")))
        .small()
        .outline()
        .rounded(px(6.))
        .h(px(28.))
        .px(px(10.))
        .flex_shrink_0()
        .icon(icon("folder-open").size(px(13.)))
        .label(i18n::t("storage-open-folder"))
        .on_click(move |_, _, _| {
            if open_path.exists() {
                clipx_platform::open(open_path.clone());
            }
        });

    let mut card = div()
        .w_full()
        .rounded(px(10.))
        .border_1()
        .border_color(if entry.is_global {
            p.accent.opacity(0.45)
        } else {
            p.line.opacity(0.78)
        })
        .bg(p.rail)
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(12.));

    let used_by_label = (!entry.profile_names.is_empty()).then(|| {
        i18n::t_args(
            "storage-used-by",
            &[("profiles", entry.profile_names.join(", ").into())],
        )
    });

    match &entry.status {
        VolumeStatus::Available(info) => {
            let level = storage_bar_level(info);
            let fill_color = storage_bar_color(level, p);
            let used_pct = info.used_fraction();
            let pct_label = i18n::fmt_percent(used_pct * 100.0);
            let warn_badge = match level {
                StorageBarLevel::Normal => None,
                StorageBarLevel::Warning => Some((i18n::t("storage-low-space-warn"), p.warn)),
                StorageBarLevel::Critical => Some((i18n::t("storage-critical-space-warn"), p.bad)),
            };
            let track_color = p.line_active.opacity(if p.is_dark { 0.45 } else { 0.55 });
            let bar_fill: Option<AnyElement> = if used_pct <= 0.0 {
                None
            } else if used_pct >= 1.0 {
                Some(
                    div()
                        .h_full()
                        .w_full()
                        .rounded_full()
                        .bg(fill_color)
                        .into_any_element(),
                )
            } else {
                Some(
                    div()
                        .h_full()
                        .min_w(px(9.))
                        .rounded_full()
                        .bg(fill_color)
                        .with_spring(
                            ("storage-bar", idx),
                            link_bar_spring(used_pct, reduce),
                            |d, t| d.w(relative(t.clamp(0.0, 1.0))),
                        )
                        .into_any_element(),
                )
            };

            let header = row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    row()
                        .min_w_0()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            icon("hard-drive")
                                .size(px(15.))
                                .text_color(if entry.is_global { p.accent } else { p.dim })
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .text_size(px(13.5))
                                .line_height(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .truncate()
                                .child(info.label.clone()),
                        )
                        .when(entry.is_global, |r| {
                            r.child(
                                div()
                                    .flex_shrink_0()
                                    .h(px(20.))
                                    .px(px(8.))
                                    .flex()
                                    .items_center()
                                    .rounded_full()
                                    .bg(p.accent.opacity(0.16))
                                    .text_size(px(10.5))
                                    .line_height(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.accent)
                                    .child(i18n::t("storage-badge-global")),
                            )
                        })
                        .when(info.read_only, |r| {
                            r.child(
                                div()
                                    .flex_shrink_0()
                                    .h(px(20.))
                                    .px(px(8.))
                                    .flex()
                                    .items_center()
                                    .rounded_full()
                                    .bg(p.warn.opacity(0.16))
                                    .text_size(px(10.5))
                                    .line_height(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.warn)
                                    .child(i18n::t("storage-read-only")),
                            )
                        }),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(mono.clone())
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if level == StorageBarLevel::Normal {
                            p.text_secondary
                        } else {
                            fill_color
                        })
                        .child(pct_label),
                );

            let prominent = row()
                .w_full()
                .flex_wrap()
                .items_end()
                .justify_between()
                .gap_x(px(12.))
                .gap_y(px(6.))
                .child(
                    row()
                        // GPUI 0.3 / Taffy aligns mixed-size text boxes by box bottom when
                        // measuring custom fonts; explicit 1:1 line-height + descender compensation
                        // (`0.22 * (26 - 13) ≈ 3px`) locks `"available"` to the numeric baseline
                        // consistently across all bundled primary/secondary fonts and resizes.
                        .items_end()
                        .gap(px(8.))
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(26.))
                                .line_height(px(26.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child(i18n::fmt_bytes(info.available_bytes)),
                        )
                        .child(
                            div()
                                .font_family(secondary.clone())
                                .text_size(px(13.))
                                .line_height(px(13.))
                                .pb(px(3.))
                                .text_color(p.dim)
                                .child(i18n::t("storage-available")),
                        ),
                )
                .when_some(warn_badge, |r, (msg, color)| {
                    r.child(
                        row()
                            .flex_shrink_0()
                            .gap(px(5.))
                            .pb(px(2.))
                            .items_center()
                            .child(
                                icon("triangle-alert")
                                    .size(px(13.))
                                    .flex_shrink_0()
                                    .text_color(color),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(14.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(color)
                                    .child(msg),
                            ),
                    )
                });

            let bar = div()
                .relative()
                .w_full()
                .h(px(9.))
                .rounded_full()
                .overflow_hidden()
                .bg(track_color)
                .when_some(bar_fill, |d, el| d.child(el));

            let legend = row()
                .w_full()
                .flex_wrap()
                .gap(px(14.))
                .items_center()
                .justify_between()
                .child(
                    row()
                        .gap(px(14.))
                        .items_center()
                        .child(
                            row()
                                .gap(px(6.))
                                .items_center()
                                .child(div().size(px(8.)).rounded_full().bg(fill_color))
                                .child(
                                    div()
                                        .font_family(secondary.clone())
                                        .text_size(px(11.5))
                                        .text_color(p.dim)
                                        .child(format!(
                                            "{}: {}",
                                            i18n::t("storage-used"),
                                            i18n::fmt_bytes(info.used_bytes)
                                        )),
                                ),
                        )
                        .child(
                            row()
                                .gap(px(6.))
                                .items_center()
                                .child(div().size(px(8.)).rounded_full().bg(track_color))
                                .child(
                                    div()
                                        .font_family(secondary.clone())
                                        .text_size(px(11.5))
                                        .text_color(p.dim)
                                        .child(format!(
                                            "{}: {}",
                                            i18n::t("storage-free"),
                                            i18n::fmt_bytes(info.available_bytes)
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(11.5))
                        .text_color(p.text_secondary)
                        .child(format!(
                            "{}: {}",
                            i18n::t("storage-total"),
                            i18n::fmt_bytes(info.total_bytes)
                        )),
                );

            card = card.child(header).child(prominent).child(bar).child(legend);
        }
        VolumeStatus::DisconnectedOrMissing { .. } | VolumeStatus::Unavailable { .. } => {
            let msg_key = match entry.status {
                VolumeStatus::DisconnectedOrMissing { .. } => "storage-volume-disconnected",
                _ => "storage-volume-unavailable",
            };
            card = card.child(
                row()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        icon("triangle-alert")
                            .size(px(16.))
                            .text_color(p.warn)
                            .flex_shrink_0(),
                    )
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(i18n::t(msg_key)),
                            )
                            .when_some(used_by_label.clone(), |c, label| {
                                c.child(
                                    div()
                                        .font_family(secondary.clone())
                                        .text_size(px(11.5))
                                        .text_color(p.dim)
                                        .truncate()
                                        .child(label),
                                )
                            }),
                    ),
            );
        }
    }

    let path_tip = display_path.clone();
    card.when_some(
        if matches!(entry.status, VolumeStatus::Available(_)) {
            used_by_label
        } else {
            None
        },
        |c, label| {
            c.child(
                div()
                    .font_family(secondary.clone())
                    .text_size(px(11.5))
                    .text_color(p.dim)
                    .truncate()
                    .child(label),
            )
        },
    )
    .child(
        row()
            .w_full()
            .pt(px(8.))
            .border_t_1()
            .border_color(p.line.opacity(0.5))
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .id(SharedString::from(format!("storage-path-{idx}")))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(mono)
                    .text_size(px(11.5))
                    .text_color(p.dim)
                    .tooltip(crate::widgets::tooltip(path_tip))
                    .child(display_path),
            )
            .when(entry.primary_path.exists(), |r| r.child(open_btn)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_vol(id: &str, total: u64, available: u64) -> VolumeStatus {
        VolumeStatus::Available(DiskVolumeInfo {
            volume_id: id.into(),
            label: id.into(),
            mount_point: PathBuf::from("/"),
            total_bytes: total,
            available_bytes: available,
            used_bytes: total.saturating_sub(available),
            read_only: false,
        })
    }

    #[::core::prelude::v1::test]
    fn deduplicates_volumes_highlights_global_and_keeps_disconnected_separate() {
        let global = PathBuf::from("/home/u/Downloads");
        let profs = vec![
            ("Music".into(), PathBuf::from("/home/u/Music")),
            ("Archive".into(), PathBuf::from("/mnt/ext/Archive")),
            ("Backup".into(), PathBuf::from("/mnt/ext/Backup")),
            ("Offline".into(), PathBuf::from("/run/media/u/Unplugged")),
        ];
        let entries = collect_volume_entries(&global, &profs, |path| {
            let s = path.to_string_lossy();
            if s.starts_with("/home") {
                sample_vol("dev:home", 500, 300)
            } else if s.starts_with("/mnt/ext") {
                sample_vol("dev:ext", 1000, 600)
            } else {
                VolumeStatus::DisconnectedOrMissing {
                    path: path.to_path_buf(),
                    reason: "not mounted".into(),
                }
            }
        });

        assert_eq!(entries.len(), 3);
        assert!(entries[0].is_global);
        assert_eq!(entries[0].key, "dev:home");
        assert_eq!(entries[0].profile_names, vec!["Music"]);
        assert_eq!(entries[1].key, "dev:ext");
        assert_eq!(entries[1].profile_names, vec!["Archive", "Backup"]);
        assert!(matches!(
            entries[2].status,
            VolumeStatus::DisconnectedOrMissing { .. }
        ));
        assert_eq!(entries[2].profile_names, vec!["Offline"]);
    }

    #[::core::prelude::v1::test]
    fn storage_bar_level_switches_to_warning_and_critical_thresholds() {
        let gb = 1024 * 1024 * 1024u64;
        let normal = DiskVolumeInfo {
            volume_id: "a".into(),
            label: "a".into(),
            mount_point: PathBuf::from("/"),
            total_bytes: 200 * gb,
            available_bytes: 100 * gb,
            used_bytes: 100 * gb,
            read_only: false,
        };
        assert_eq!(storage_bar_level(&normal), StorageBarLevel::Normal);

        let warn_pct = DiskVolumeInfo {
            available_bytes: 25 * gb,
            used_bytes: 175 * gb,
            ..normal.clone()
        };
        assert_eq!(storage_bar_level(&warn_pct), StorageBarLevel::Warning);

        let warn_abs = DiskVolumeInfo {
            total_bytes: 20 * gb,
            available_bytes: 8 * gb,
            used_bytes: 12 * gb,
            ..normal.clone()
        };
        assert_eq!(storage_bar_level(&warn_abs), StorageBarLevel::Warning);

        let crit = DiskVolumeInfo {
            available_bytes: gb,
            used_bytes: 199 * gb,
            ..normal
        };
        assert_eq!(storage_bar_level(&crit), StorageBarLevel::Critical);
    }

    #[::core::prelude::v1::test]
    fn destinations_cache_key_changes_when_global_or_profile_folder_changes() {
        let mut prefs = Settings {
            folder: PathBuf::from("/tmp/a"),
            ..Default::default()
        };
        prefs.ensure_valid_profiles();
        let k1 = destinations_cache_key(&prefs);
        prefs.folder = PathBuf::from("/tmp/b");
        let k2 = destinations_cache_key(&prefs);
        assert_ne!(k1, k2);
        prefs.active_profile_mut().use_default_folder = false;
        prefs.active_profile_mut().custom_folder = PathBuf::from("/tmp/custom");
        let k3 = destinations_cache_key(&prefs);
        assert_ne!(k2, k3);
    }

    #[::core::prelude::v1::test]
    fn refresh_rotation_completes_at_least_one_full_turn() {
        assert_eq!(remaining_rotation_ms(0, REFRESH_ROTATION_MS), 600);
        assert_eq!(remaining_rotation_ms(120, REFRESH_ROTATION_MS), 480);
        assert_eq!(remaining_rotation_ms(599, REFRESH_ROTATION_MS), 1);
        assert_eq!(remaining_rotation_ms(600, REFRESH_ROTATION_MS), 0);
        assert_eq!(remaining_rotation_ms(750, REFRESH_ROTATION_MS), 450);
    }
}
