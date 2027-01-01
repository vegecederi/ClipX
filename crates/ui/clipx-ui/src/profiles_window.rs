use super::*;
use clipx_core::profiles::{
    AUDIO_BITRATE_OPTIONS, AUDIO_CODEC_OPTIONS, DownloadProfile, DuplicateBehavior, FPS_OPTIONS,
    PlaylistBehavior, ProfileMediaType, QualityFallback, RESOLUTION_OPTIONS, VIDEO_CODEC_OPTIONS,
    find_builtin_default, supports_chapters, supports_embed_subtitles, supports_thumbnail,
};
use gpui_component::switch::Switch;
use std::rc::Rc;

pub(crate) fn format_profile_format(fmt: &str) -> String {
    if fmt.eq_ignore_ascii_case("auto") {
        i18n::t("profile-format-auto")
    } else {
        fmt.to_ascii_uppercase()
    }
}

pub(crate) fn format_profile_resolution(res: u32) -> String {
    if res == 0 {
        i18n::t("profile-resolution-original")
    } else {
        format!("{res}p")
    }
}

pub(crate) fn format_profile_fps(fps: u32) -> String {
    if fps == 0 {
        i18n::t("profile-fps-original")
    } else {
        format!("{fps} fps")
    }
}

pub(crate) fn format_profile_codec(codec: &str) -> String {
    match codec {
        "auto" => i18n::t("profile-format-auto"),
        "h264" => "H.264".into(),
        "vp9" => "VP9".into(),
        "av1" => "AV1".into(),
        "hevc" => "HEVC".into(),
        "aac" => "AAC".into(),
        "opus" => "Opus".into(),
        "mp3" => "MP3".into(),
        "flac" => "FLAC".into(),
        other => other.to_ascii_uppercase(),
    }
}

pub(crate) fn format_profile_bitrate(kbps: u32) -> String {
    if kbps == 0 {
        i18n::t("profile-bitrate-best")
    } else {
        format!("{kbps} kbps")
    }
}

pub(crate) fn format_audio_quality(q: &str) -> String {
    match q {
        "0" | "" => i18n::t("profile-bitrate-best"),
        "320" => "320 kbps".into(),
        "256" => "256 kbps".into(),
        "192" => "192 kbps".into(),
        "128" => "128 kbps".into(),
        "96" => "96 kbps".into(),
        other => other.to_string(),
    }
}

pub(crate) fn format_priority(priority: DownloadPriority) -> String {
    match priority {
        DownloadPriority::Low => i18n::t("priority-low"),
        DownloadPriority::Normal => i18n::t("priority-normal"),
        DownloadPriority::High => i18n::t("priority-high"),
    }
}

pub(crate) fn format_quality_fallback(fb: QualityFallback) -> String {
    match fb {
        QualityFallback::BestWithinLimits => i18n::t("profile-fallback-best"),
        QualityFallback::Ask => i18n::t("profile-fallback-ask"),
        QualityFallback::Cancel => i18n::t("profile-fallback-cancel"),
    }
}

pub(crate) fn format_playlist_behavior(pb: PlaylistBehavior) -> String {
    match pb {
        PlaylistBehavior::OpenCustom => i18n::t("profile-playlist-custom"),
        PlaylistBehavior::DownloadAll => i18n::t("profile-playlist-all"),
        PlaylistBehavior::Cancel => i18n::t("profile-playlist-cancel"),
    }
}

pub(crate) fn format_duplicate_behavior(db: DuplicateBehavior) -> String {
    match db {
        DuplicateBehavior::Skip => i18n::t("profile-dup-skip"),
        DuplicateBehavior::KeepBoth => i18n::t("profile-dup-keep"),
        DuplicateBehavior::Replace => i18n::t("profile-dup-replace"),
    }
}

/// Returns the 3-column summary displayed in the Unified Download Window for Smart mode:
/// - Video profiles: Format / Quality / Audio
/// - Audio profiles: Format / Bitrate / Metadata
pub(crate) fn profile_summary_columns(profile: &DownloadProfile) -> [(String, String); 3] {
    match profile.media_type {
        ProfileMediaType::Video => {
            let fmt = format_profile_format(&profile.output_format);
            let quality = format_profile_resolution(profile.max_resolution);
            let audio = if profile.audio_codec == "auto" {
                format_profile_codec("auto")
            } else {
                format_profile_codec(&profile.audio_codec)
            };
            [
                (i18n::t("profile-summary-format"), fmt),
                (i18n::t("profile-summary-quality"), quality),
                (i18n::t("profile-summary-audio"), audio),
            ]
        }
        ProfileMediaType::Audio => {
            let fmt = format_profile_format(&profile.output_format);
            let bitrate = if profile.output_format == "flac" || profile.output_format == "wav" {
                i18n::t("profile-bitrate-best")
            } else {
                format_profile_bitrate(profile.audio_bitrate)
            };
            let metadata = if profile.embed_metadata {
                i18n::t("profile-summary-meta-on")
            } else {
                i18n::t("profile-summary-meta-off")
            };
            [
                (i18n::t("profile-summary-format"), fmt),
                (i18n::t("profile-summary-bitrate"), bitrate),
                (i18n::t("profile-summary-metadata"), metadata),
            ]
        }
    }
}

pub(crate) fn default_for_profile(id: &str) -> DownloadProfile {
    find_builtin_default(id).unwrap_or_default()
}

/// Persists updated `Settings` from secondary windows, synchronizes `Screen.prefs`,
/// updates `AppController.prefs`, and refreshes all open windows so Settings, Download
/// Window, and Profile Management stay immediately in sync.
pub(crate) fn persist_prefs(mut prefs: Settings, cx: &mut App) {
    prefs.ensure_valid_profiles();
    let (tx, main_win, screen_weak) = {
        let c = cx.global_mut::<AppController>();
        c.prefs = prefs.clone();
        (c.tx.clone(), c.window, c.screen.clone())
    };
    let _ = tx.try_send(Request::Settings(Box::new(prefs.clone())));
    cx.defer(move |cx| {
        match (main_win, screen_weak) {
            (Some(win), Some(screen_weak)) => {
                let _ = win.update(cx, |_, w, cx| {
                    let _ = screen_weak.update(cx, |s, cx| {
                        s.prefs = prefs.clone();
                        let next_key = crate::storage_settings::destinations_cache_key(&s.prefs);
                        if next_key != s.last_storage_key {
                            s.last_storage_key = next_key;
                            s.invalidate_storage();
                        }
                        let active = s.prefs.active_profile().clone();
                        s.sync_profile_inputs_if_unfocused(&active, w, cx);
                        cx.notify();
                    });
                });
            }
            (_, Some(screen_weak)) => {
                let _ = screen_weak.update(cx, |s, cx| {
                    s.prefs = prefs.clone();
                    let next_key = crate::storage_settings::destinations_cache_key(&s.prefs);
                    if next_key != s.last_storage_key {
                        s.last_storage_key = next_key;
                        s.invalidate_storage();
                    }
                    cx.notify();
                });
            }
            _ => {}
        }
        for pr in &prefs.download_profiles {
            if !pr.use_default_folder && !pr.custom_folder.as_os_str().is_empty() {
                crate::storage_settings::recheck_destination(pr.custom_folder.clone(), cx);
            }
        }
        cx.refresh_windows();
    });
}

/// Puts the values changed from elsewhere into the open editor's text fields.
pub(crate) fn resync_profiles_window(cx: &mut App) {
    let Some(handle) = cx.global::<AppController>().profiles_window else {
        return;
    };
    let _ = handle.update(cx, |root, w, cx| {
        if let Ok(view) = root.view().clone().downcast::<ProfilesView>() {
            view.update(cx, |view, cx| {
                let prefs = cx.global::<AppController>().prefs.clone();
                let profile = prefs
                    .profile_by_id(&view.selected_id)
                    .unwrap_or_else(|| prefs.active_profile());
                view.sync_text_inputs(profile, w, cx);
                cx.notify();
            });
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn profile_row<V: 'static>(
    id: SharedString,
    label: impl Into<SharedString>,
    desc: Option<String>,
    changed: bool,
    control: impl IntoElement,
    p: Palette,
    cx: &Context<V>,
    reset: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> Div {
    let label: SharedString = label.into();
    let reset_tip = i18n::t("action-reset-default");
    let row_id = id.clone();
    let content = row()
        .w_full()
        .min_w_0()
        .min_h(rem_px(48.))
        .px_4()
        .py(px(11.))
        .flex_wrap()
        .gap_x(px(16.))
        .gap_y(px(8.))
        .border_b_1()
        .border_color(p.line.opacity(0.45))
        .justify_between()
        .items_center()
        .child(
            col()
                .flex_1()
                .min_w(px(180.))
                .gap(px(2.))
                .child(
                    row()
                        .w_full()
                        .min_w_0()
                        .gap(px(5.))
                        .items_center()
                        .child(
                            div()
                                .min_w_0()
                                .text_size(rem_px(BODY))
                                .text_color(p.text)
                                .whitespace_normal()
                                .child(label),
                        )
                        .child(div().w(px(26.)).flex_shrink_0().when(changed, |d| {
                            d.child(
                                div()
                                    .id(SharedString::from(format!("reset-{id}")))
                                    .size(px(24.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(5.))
                                    .cursor_pointer()
                                    .focusable()
                                    .tab_stop(true)
                                    .text_color(p.text_secondary)
                                    .hover(|d| d.bg(p.action_hover).text_color(p.text))
                                    .active(|d| d.bg(p.action_active).text_color(p.text))
                                    .focus(|d| d.border_1().border_color(p.accent))
                                    .tooltip(crate::widgets::tooltip(reset_tip.clone()))
                                    .child(icon("undo-2").size(px(14.)))
                                    .on_click(cx.listener(move |v, _, w, cx| {
                                        reset(v, w, cx);
                                    })),
                            )
                        })),
                )
                .when_some(desc, |d, desc_text| {
                    d.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .font_family(secondary_font(cx))
                            .text_size(rem_px(11.5))
                            .text_color(p.dim)
                            .whitespace_normal()
                            .child(desc_text),
                    )
                }),
        )
        .child(div().flex_shrink_0().max_w_full().child(control));
    crate::settings_registry::highlight_row(content, &row_id, p, cx)
}

type ProfileMutateFn<V> =
    Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>, Box<dyn FnOnce(&mut DownloadProfile)>)>;
type ProfileFolderPickerFn<V> = Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>)>;
type ProfileSyncInputsFn<V> = Rc<dyn Fn(&mut V, &DownloadProfile, &mut Window, &mut Context<V>)>;

pub(crate) struct ProfileEditorSpec<'a, V: 'static> {
    pub id_prefix: &'static str,
    pub profile: &'a DownloadProfile,
    pub default_folder: &'a std::path::Path,
    pub filename_input: &'a Entity<InputState>,
    pub sub_lang_input: &'a Entity<InputState>,
    pub mutate: ProfileMutateFn<V>,
    pub pick_folder: ProfileFolderPickerFn<V>,
    pub sync_text_inputs: ProfileSyncInputsFn<V>,
}

/// Builds the 4 rounded configuration containers shared by `Settings → Smart Download`
/// and the standalone Profile Management window:
/// 1. Media settings
/// 2. Metadata & post-processing
/// 3. File & destination
/// 4. Download behavior
pub(crate) fn build_profile_config_groups<V: 'static>(
    spec: ProfileEditorSpec<'_, V>,
    p: Palette,
    cx: &Context<V>,
) -> Vec<Div> {
    let prof = spec.profile;
    let defaults = default_for_profile(&prof.id);
    let prefix = spec.id_prefix;
    let is_video = prof.media_type == ProfileMediaType::Video;
    let is_audio = !is_video;
    let is_lossless_or_high = is_audio
        && (prof.output_format == "flac"
            || prof.output_format == "wav"
            || prof.audio_bitrate >= 256);

    let mutate = spec.mutate;
    let sync_inputs = spec.sync_text_inputs;
    let pick_folder = spec.pick_folder;

    // 1. Media settings
    let media_type_opts = vec![
        i18n::t("profile-media-video"),
        i18n::t("profile-media-audio"),
    ];
    let media_type_label = if is_video {
        media_type_opts[0].clone()
    } else {
        media_type_opts[1].clone()
    };
    let media_type_row = {
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_mt = defaults.media_type;
        profile_row(
            format!("{prefix}-media-type").into(),
            crate::settings_registry::label("profile-media-type"),
            None,
            prof.media_type != def_mt,
            crate::widgets::droplist_settings(
                format!("{prefix}-media-type-dd"),
                media_type_label,
                media_type_opts,
                Some(if is_video { 0 } else { 1 }),
                false,
                false,
                px(200.),
                p,
                cx,
                move |v, i, w, cx| {
                    let next = if i == 0 {
                        ProfileMediaType::Video
                    } else {
                        ProfileMediaType::Audio
                    };
                    m(
                        v,
                        w,
                        cx,
                        Box::new(move |pr| {
                            pr.media_type = next;
                            pr.sanitize();
                        }),
                    );
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                mr(
                    v,
                    w,
                    cx,
                    Box::new(move |pr| {
                        pr.media_type = def_mt;
                        pr.sanitize();
                    }),
                );
            },
        )
    };

    let fmt_opts: &'static [&'static str] = prof.format_options();
    let fmt_labels: Vec<String> = fmt_opts.iter().map(|f| format_profile_format(f)).collect();
    let fmt_selected = fmt_opts.iter().position(|f| *f == prof.output_format);
    let format_row = {
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_fmt = defaults.output_format.clone();
        profile_row(
            format!("{prefix}-format").into(),
            crate::settings_registry::label("profile-format"),
            None,
            prof.output_format != def_fmt,
            crate::widgets::droplist_settings(
                format!("{prefix}-format-dd"),
                format_profile_format(&prof.output_format),
                fmt_labels,
                fmt_selected,
                false,
                false,
                px(240.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = fmt_opts[i].to_string();
                    m(
                        v,
                        w,
                        cx,
                        Box::new(move |pr| {
                            pr.output_format = val;
                            pr.sanitize();
                        }),
                    );
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                let d = def_fmt.clone();
                mr(
                    v,
                    w,
                    cx,
                    Box::new(move |pr| {
                        pr.output_format = d;
                        pr.sanitize();
                    }),
                );
            },
        )
    };

    let mut media_body = col()
        .flex_shrink_0()
        .child(media_type_row)
        .child(format_row);

    if is_video {
        let res_labels: Vec<String> = RESOLUTION_OPTIONS
            .iter()
            .map(|&r| format_profile_resolution(r))
            .collect();
        let res_sel = RESOLUTION_OPTIONS
            .iter()
            .position(|&r| r == prof.max_resolution);
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_res = defaults.max_resolution;
        media_body = media_body.child(profile_row(
            format!("{prefix}-res").into(),
            crate::settings_registry::label("profile-res"),
            None,
            prof.max_resolution != def_res,
            crate::widgets::droplist_settings(
                format!("{prefix}-res-dd"),
                format_profile_resolution(prof.max_resolution),
                res_labels,
                res_sel,
                false,
                false,
                px(240.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = RESOLUTION_OPTIONS[i];
                    m(v, w, cx, Box::new(move |pr| pr.max_resolution = val));
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                mr(v, w, cx, Box::new(move |pr| pr.max_resolution = def_res));
            },
        ));

        let fps_labels: Vec<String> = FPS_OPTIONS.iter().map(|&f| format_profile_fps(f)).collect();
        let fps_sel = FPS_OPTIONS.iter().position(|&f| f == prof.fps_limit);
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_fps = defaults.fps_limit;
        media_body = media_body.child(profile_row(
            format!("{prefix}-fps").into(),
            crate::settings_registry::label("profile-fps"),
            None,
            prof.fps_limit != def_fps,
            crate::widgets::droplist_settings(
                format!("{prefix}-fps-dd"),
                format_profile_fps(prof.fps_limit),
                fps_labels,
                fps_sel,
                false,
                false,
                px(200.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = FPS_OPTIONS[i];
                    m(v, w, cx, Box::new(move |pr| pr.fps_limit = val));
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                mr(v, w, cx, Box::new(move |pr| pr.fps_limit = def_fps));
            },
        ));

        let vc_labels: Vec<String> = VIDEO_CODEC_OPTIONS
            .iter()
            .map(|c| format_profile_codec(c))
            .collect();
        let vc_sel = VIDEO_CODEC_OPTIONS
            .iter()
            .position(|c| *c == prof.video_codec);
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_vc = defaults.video_codec.clone();
        media_body = media_body.child(profile_row(
            format!("{prefix}-vcodec").into(),
            crate::settings_registry::label("profile-vcodec"),
            None,
            prof.video_codec != def_vc,
            crate::widgets::droplist_settings(
                format!("{prefix}-vcodec-dd"),
                format_profile_codec(&prof.video_codec),
                vc_labels,
                vc_sel,
                false,
                false,
                px(220.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = VIDEO_CODEC_OPTIONS[i].to_string();
                    m(v, w, cx, Box::new(move |pr| pr.video_codec = val));
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                let d = def_vc.clone();
                mr(v, w, cx, Box::new(move |pr| pr.video_codec = d));
            },
        ));

        let ac_labels: Vec<String> = AUDIO_CODEC_OPTIONS
            .iter()
            .map(|c| format_profile_codec(c))
            .collect();
        let ac_sel = AUDIO_CODEC_OPTIONS
            .iter()
            .position(|c| *c == prof.audio_codec);
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_ac = defaults.audio_codec.clone();
        media_body = media_body.child(profile_row(
            format!("{prefix}-acodec").into(),
            crate::settings_registry::label("profile-acodec"),
            None,
            prof.audio_codec != def_ac,
            crate::widgets::droplist_settings(
                format!("{prefix}-acodec-dd"),
                format_profile_codec(&prof.audio_codec),
                ac_labels,
                ac_sel,
                false,
                false,
                px(220.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = AUDIO_CODEC_OPTIONS[i].to_string();
                    m(v, w, cx, Box::new(move |pr| pr.audio_codec = val));
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                let d = def_ac.clone();
                mr(v, w, cx, Box::new(move |pr| pr.audio_codec = d));
            },
        ));
    } else if prof.output_format != "flac" && prof.output_format != "wav" {
        let br_labels: Vec<String> = AUDIO_BITRATE_OPTIONS
            .iter()
            .map(|&b| format_profile_bitrate(b))
            .collect();
        let br_sel = AUDIO_BITRATE_OPTIONS
            .iter()
            .position(|&b| b == prof.audio_bitrate);
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_br = defaults.audio_bitrate;
        media_body = media_body.child(profile_row(
            format!("{prefix}-bitrate").into(),
            crate::settings_registry::label("profile-bitrate"),
            None,
            prof.audio_bitrate != def_br,
            crate::widgets::droplist_settings(
                format!("{prefix}-bitrate-dd"),
                format_profile_bitrate(prof.audio_bitrate),
                br_labels,
                br_sel,
                false,
                false,
                px(220.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = AUDIO_BITRATE_OPTIONS[i];
                    m(
                        v,
                        w,
                        cx,
                        Box::new(move |pr| {
                            pr.audio_bitrate = val;
                            pr.audio_quality = val.to_string();
                        }),
                    );
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                mr(
                    v,
                    w,
                    cx,
                    Box::new(move |pr| {
                        pr.audio_bitrate = def_br;
                        pr.audio_quality = def_br.to_string();
                    }),
                );
            },
        ));

        let q_vals = ["0", "320", "256", "192", "128", "96"];
        let q_labels: Vec<String> = q_vals.iter().map(|q| format_audio_quality(q)).collect();
        let q_sel = q_vals.iter().position(|q| *q == prof.audio_quality);
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_q = defaults.audio_quality.clone();
        media_body = media_body.child(profile_row(
            format!("{prefix}-aquality").into(),
            crate::settings_registry::label("profile-aquality"),
            None,
            prof.audio_quality != def_q,
            crate::widgets::droplist_settings(
                format!("{prefix}-aquality-dd"),
                format_audio_quality(&prof.audio_quality),
                q_labels,
                q_sel,
                false,
                false,
                px(220.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = q_vals[i].to_string();
                    m(v, w, cx, Box::new(move |pr| pr.audio_quality = val));
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                let d = def_q.clone();
                mr(v, w, cx, Box::new(move |pr| pr.audio_quality = d));
            },
        ));
    }

    if is_lossless_or_high {
        media_body = media_body.child(
            row()
                .w_full()
                .px_4()
                .py(px(10.))
                .gap(px(8.))
                .items_start()
                .border_b_1()
                .border_color(p.line.opacity(0.45))
                .child(
                    icon("info")
                        .size(px(13.))
                        .mt(px(2.))
                        .flex_shrink_0()
                        .text_color(p.dim),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(secondary_font(cx))
                        .text_size(rem_px(11.5))
                        .line_height(rem_px(16.))
                        .text_color(p.dim)
                        .whitespace_normal()
                        .child(i18n::t("profile-lossless-note")),
                ),
        );
    }

    // 2. Metadata & post-processing
    let mut meta_body = col().flex_shrink_0();
    {
        let lbl = crate::settings_registry::label("profile-embed-meta");
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_v = defaults.embed_metadata;
        meta_body = meta_body.child(profile_row(
            format!("{prefix}-embed-meta").into(),
            lbl.clone(),
            None,
            prof.embed_metadata != def_v,
            Switch::new(SharedString::from(format!("{prefix}-sw-meta")))
                .checked(prof.embed_metadata)
                .color(p.accent)
                .accessibility_label(lbl)
                .tab_stop(true)
                .on_change(cx.listener(move |v, val: &bool, w, cx| {
                    let next = *val;
                    m(v, w, cx, Box::new(move |pr| pr.embed_metadata = next));
                })),
            p,
            cx,
            move |v, w, cx| {
                mr(v, w, cx, Box::new(move |pr| pr.embed_metadata = def_v));
            },
        ));
    }
    if supports_thumbnail(&prof.output_format) {
        let lbl = crate::settings_registry::label("profile-embed-thumb");
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_v = defaults.embed_thumbnail;
        meta_body = meta_body.child(profile_row(
            format!("{prefix}-embed-thumb").into(),
            lbl.clone(),
            None,
            prof.embed_thumbnail != def_v,
            Switch::new(SharedString::from(format!("{prefix}-sw-thumb")))
                .checked(prof.embed_thumbnail)
                .color(p.accent)
                .accessibility_label(lbl)
                .tab_stop(true)
                .on_change(cx.listener(move |v, val: &bool, w, cx| {
                    let next = *val;
                    m(v, w, cx, Box::new(move |pr| pr.embed_thumbnail = next));
                })),
            p,
            cx,
            move |v, w, cx| {
                mr(v, w, cx, Box::new(move |pr| pr.embed_thumbnail = def_v));
            },
        ));
    }
    if supports_chapters(&prof.output_format) {
        let lbl = crate::settings_registry::label("profile-embed-chapters");
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_v = defaults.embed_chapters;
        meta_body = meta_body.child(profile_row(
            format!("{prefix}-embed-chapters").into(),
            lbl.clone(),
            None,
            prof.embed_chapters != def_v,
            Switch::new(SharedString::from(format!("{prefix}-sw-chap")))
                .checked(prof.embed_chapters)
                .color(p.accent)
                .accessibility_label(lbl)
                .tab_stop(true)
                .on_change(cx.listener(move |v, val: &bool, w, cx| {
                    let next = *val;
                    m(v, w, cx, Box::new(move |pr| pr.embed_chapters = next));
                })),
            p,
            cx,
            move |v, w, cx| {
                mr(v, w, cx, Box::new(move |pr| pr.embed_chapters = def_v));
            },
        ));
    }
    if is_video {
        let lbl = crate::settings_registry::label("profile-dl-subs");
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_v = defaults.download_subtitles;
        meta_body = meta_body.child(profile_row(
            format!("{prefix}-dl-subs").into(),
            lbl.clone(),
            None,
            prof.download_subtitles != def_v,
            Switch::new(SharedString::from(format!("{prefix}-sw-dl-subs")))
                .checked(prof.download_subtitles)
                .color(p.accent)
                .accessibility_label(lbl)
                .tab_stop(true)
                .on_change(cx.listener(move |v, val: &bool, w, cx| {
                    let next = *val;
                    m(
                        v,
                        w,
                        cx,
                        Box::new(move |pr| {
                            pr.download_subtitles = next;
                            pr.sanitize();
                        }),
                    );
                })),
            p,
            cx,
            move |v, w, cx| {
                mr(
                    v,
                    w,
                    cx,
                    Box::new(move |pr| {
                        pr.download_subtitles = def_v;
                        pr.sanitize();
                    }),
                );
            },
        ));

        if prof.download_subtitles {
            if supports_embed_subtitles(&prof.output_format) {
                let lbl = crate::settings_registry::label("profile-embed-subs");
                let m = mutate.clone();
                let mr = mutate.clone();
                let def_v = defaults.embed_subtitles;
                meta_body = meta_body.child(profile_row(
                    format!("{prefix}-embed-subs").into(),
                    lbl.clone(),
                    None,
                    prof.embed_subtitles != def_v,
                    Switch::new(SharedString::from(format!("{prefix}-sw-embed-subs")))
                        .checked(prof.embed_subtitles)
                        .color(p.accent)
                        .accessibility_label(lbl)
                        .tab_stop(true)
                        .on_change(cx.listener(move |v, val: &bool, w, cx| {
                            let next = *val;
                            m(v, w, cx, Box::new(move |pr| pr.embed_subtitles = next));
                        })),
                    p,
                    cx,
                    move |v, w, cx| {
                        mr(v, w, cx, Box::new(move |pr| pr.embed_subtitles = def_v));
                    },
                ));
            }
            let mr = mutate.clone();
            let sync = sync_inputs.clone();
            let def_lang = defaults.subtitle_lang.clone();
            let def_snapshot = prof.clone();
            meta_body = meta_body.child(profile_row(
                format!("{prefix}-sub-lang").into(),
                crate::settings_registry::label("profile-sub-lang"),
                None,
                prof.subtitle_lang != def_lang,
                crate::widgets::settings_field(false, p)
                    .w(px(140.))
                    .font_family(mono_font(cx))
                    .child(clipboard::input(
                        spec.sub_lang_input,
                        Input::new(spec.sub_lang_input)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false),
                    )),
                p,
                cx,
                move |v, w, cx| {
                    let d = def_lang.clone();
                    let mut synced = def_snapshot.clone();
                    synced.subtitle_lang = d.clone();
                    mr(v, w, cx, Box::new(move |pr| pr.subtitle_lang = d));
                    sync(v, &synced, w, cx);
                },
            ));
        }
    }

    // 3. File & destination
    let mut file_body = col().flex_shrink_0();
    {
        let save_labels = vec![
            i18n::t("profile-save-default"),
            i18n::t("profile-save-custom"),
        ];
        let save_sel = if prof.use_default_folder {
            Some(0)
        } else {
            Some(1)
        };
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_v = defaults.use_default_folder;
        let save_desc = prof
            .use_default_folder
            .then(|| spec.default_folder.display().to_string());
        let save_label = save_labels[save_sel.unwrap_or(0)].clone();
        file_body = file_body.child(profile_row(
            format!("{prefix}-save-to").into(),
            crate::settings_registry::label("profile-save-to"),
            save_desc,
            prof.use_default_folder != def_v,
            crate::widgets::droplist_settings(
                format!("{prefix}-dd-save-to"),
                save_label,
                save_labels,
                save_sel,
                false,
                false,
                px(200.),
                p,
                cx,
                move |v, i, w, cx| {
                    let use_default = i == 0;
                    m(
                        v,
                        w,
                        cx,
                        Box::new(move |pr| pr.use_default_folder = use_default),
                    );
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                mr(v, w, cx, Box::new(move |pr| pr.use_default_folder = def_v));
            },
        ));
    }
    if !prof.use_default_folder {
        let is_empty = prof.custom_folder.as_os_str().is_empty();
        let cur_folder = if is_empty {
            i18n::t("profile-dest-empty")
        } else {
            prof.custom_folder.display().to_string()
        };
        let path_tip = (!is_empty).then(|| cur_folder.clone());
        let status_warn = if is_empty {
            Some(i18n::t("profile-dest-empty"))
        } else {
            cx.try_global::<AppController>()
                .and_then(|c| c.dest_status_cache.get(&prof.custom_folder))
                .and_then(crate::storage_settings::destination_status_message)
        };
        let has_warn = status_warn.is_some();
        let pf = pick_folder.clone();
        let mr = mutate.clone();
        let def_f = defaults.custom_folder.clone();
        file_body = file_body.child(profile_row(
            format!("{prefix}-custom-folder").into(),
            crate::settings_registry::label("profile-custom-folder"),
            status_warn,
            prof.custom_folder != def_f,
            row()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .id(SharedString::from(format!("{prefix}-custom-folder-box")))
                        .max_w(px(210.))
                        .min_w(px(140.))
                        .h(px(crate::widgets::CONTROL_HEIGHT))
                        .px(px(10.))
                        .rounded(px(crate::widgets::CONTROL_RADIUS))
                        .border_1()
                        .border_color(if has_warn {
                            p.warn.opacity(0.75)
                        } else {
                            p.line
                        })
                        .bg(p.elevated)
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .overflow_hidden()
                        .when_some(path_tip, |d, tip| d.tooltip(crate::widgets::tooltip(tip)))
                        .when(has_warn, |d| {
                            d.child(
                                icon("triangle-alert")
                                    .size(px(12.5))
                                    .flex_shrink_0()
                                    .text_color(p.warn),
                            )
                        })
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(rem_px(12.))
                                .text_color(if is_empty { p.dim } else { p.text })
                                .child(cur_folder),
                        ),
                )
                .child(crate::widgets::with_tooltip(
                    SharedString::from(format!("tip-{prefix}-pick-folder")),
                    i18n::t("tip-choose-folder"),
                    crate::widgets::settings_icon_button(
                        SharedString::from(format!("{prefix}-pick-folder")),
                        "folder-open",
                        p,
                        cx,
                    )
                    .on_click(cx.listener(move |v, _, w, cx| pf(v, w, cx))),
                )),
            p,
            cx,
            move |v, w, cx| {
                let d = def_f.clone();
                mr(v, w, cx, Box::new(move |pr| pr.custom_folder = d));
            },
        ));
    }
    {
        use clipx_core::profiles::OrganizeMode;
        let org_opts = [
            OrganizeMode::InheritGlobal,
            OrganizeMode::Enabled,
            OrganizeMode::Disabled,
        ];
        let org_labels = vec![
            i18n::t("profile-organize-inherit"),
            i18n::t("profile-organize-enabled"),
            i18n::t("profile-organize-disabled"),
        ];
        let cur_mode = prof.effective_organize_mode();
        let def_mode = defaults.effective_organize_mode();
        let org_sel = org_opts.iter().position(|&m| m == cur_mode);
        let m = mutate.clone();
        let mr = mutate.clone();
        let org_label = org_labels[org_sel.unwrap_or(0)].clone();
        file_body = file_body.child(profile_row(
            format!("{prefix}-organize").into(),
            crate::settings_registry::label("profile-organize"),
            None,
            cur_mode != def_mode,
            crate::widgets::droplist_settings(
                format!("{prefix}-dd-org"),
                org_label,
                org_labels,
                org_sel,
                false,
                false,
                px(200.),
                p,
                cx,
                move |v, i, w, cx| {
                    let next = org_opts[i];
                    m(v, w, cx, Box::new(move |pr| pr.set_organize_mode(next)));
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                mr(v, w, cx, Box::new(move |pr| pr.set_organize_mode(def_mode)));
            },
        ));
    }
    {
        let mr = mutate.clone();
        let sync = sync_inputs.clone();
        let def_tpl = defaults.filename_template.clone();
        let tpl_desc = i18n::t_args(
            "profile-filename-template-desc",
            &[("vars", "{title}, {uploader}, {id}".into())],
        );
        let def_snapshot = prof.clone();
        file_body = file_body.child(profile_row(
            format!("{prefix}-template").into(),
            crate::settings_registry::label("profile-template"),
            Some(tpl_desc),
            prof.filename_template != def_tpl,
            crate::widgets::settings_field(false, p)
                .w(px(210.))
                .max_w_full()
                .font_family(mono_font(cx))
                .child(clipboard::input(
                    spec.filename_input,
                    Input::new(spec.filename_input)
                        .small()
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false),
                )),
            p,
            cx,
            move |v, w, cx| {
                let d = def_tpl.clone();
                let mut synced = def_snapshot.clone();
                synced.filename_template = d.clone();
                mr(v, w, cx, Box::new(move |pr| pr.filename_template = d));
                sync(v, &synced, w, cx);
            },
        ));
    }
    {
        let dup_opts = [
            DuplicateBehavior::Skip,
            DuplicateBehavior::KeepBoth,
            DuplicateBehavior::Replace,
        ];
        let dup_labels: Vec<String> = dup_opts
            .iter()
            .map(|&d| format_duplicate_behavior(d))
            .collect();
        let dup_sel = dup_opts.iter().position(|&d| d == prof.duplicate_behavior);
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_dup = defaults.duplicate_behavior;
        file_body = file_body.child(profile_row(
            format!("{prefix}-dup").into(),
            crate::settings_registry::label("profile-dup"),
            None,
            prof.duplicate_behavior != def_dup,
            crate::widgets::droplist_settings(
                format!("{prefix}-dup-dd"),
                format_duplicate_behavior(prof.duplicate_behavior),
                dup_labels,
                dup_sel,
                false,
                false,
                px(200.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = dup_opts[i];
                    m(v, w, cx, Box::new(move |pr| pr.duplicate_behavior = val));
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                mr(
                    v,
                    w,
                    cx,
                    Box::new(move |pr| pr.duplicate_behavior = def_dup),
                );
            },
        ));
    }

    // 4. Download behavior
    let mut beh_body = col().flex_shrink_0();
    {
        let prio_opts = [
            DownloadPriority::Low,
            DownloadPriority::Normal,
            DownloadPriority::High,
        ];
        let prio_labels: Vec<String> = prio_opts.iter().map(|&pr| format_priority(pr)).collect();
        let prio_sel = prio_opts.iter().position(|&pr| pr == prof.priority);
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_p = defaults.priority;
        beh_body = beh_body.child(profile_row(
            format!("{prefix}-priority").into(),
            crate::settings_registry::label("profile-priority"),
            None,
            prof.priority != def_p,
            crate::widgets::droplist_settings(
                format!("{prefix}-priority-dd"),
                format_priority(prof.priority),
                prio_labels,
                prio_sel,
                false,
                false,
                px(200.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = prio_opts[i];
                    m(v, w, cx, Box::new(move |pr| pr.priority = val));
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                mr(v, w, cx, Box::new(move |pr| pr.priority = def_p));
            },
        ));
    }
    {
        let fb_opts = [
            QualityFallback::BestWithinLimits,
            QualityFallback::Ask,
            QualityFallback::Cancel,
        ];
        let fb_labels: Vec<String> = fb_opts
            .iter()
            .map(|&fb| format_quality_fallback(fb))
            .collect();
        let fb_sel = fb_opts.iter().position(|&fb| fb == prof.quality_fallback);
        let m = mutate.clone();
        let mr = mutate.clone();
        let def_fb = defaults.quality_fallback;
        beh_body = beh_body.child(profile_row(
            format!("{prefix}-fallback").into(),
            crate::settings_registry::label("profile-fallback"),
            None,
            prof.quality_fallback != def_fb,
            crate::widgets::droplist_settings(
                format!("{prefix}-fallback-dd"),
                format_quality_fallback(prof.quality_fallback),
                fb_labels,
                fb_sel,
                false,
                false,
                px(220.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = fb_opts[i];
                    m(v, w, cx, Box::new(move |pr| pr.quality_fallback = val));
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                mr(v, w, cx, Box::new(move |pr| pr.quality_fallback = def_fb));
            },
        ));
    }
    {
        let pl_opts = [
            PlaylistBehavior::OpenCustom,
            PlaylistBehavior::DownloadAll,
            PlaylistBehavior::Cancel,
        ];
        let pl_labels: Vec<String> = pl_opts
            .iter()
            .map(|&pb| format_playlist_behavior(pb))
            .collect();
        let pl_sel = pl_opts.iter().position(|&pb| pb == prof.playlist_behavior);
        let m = mutate;
        let mr = m.clone();
        let def_pl = defaults.playlist_behavior;
        beh_body = beh_body.child(profile_row(
            format!("{prefix}-playlist").into(),
            crate::settings_registry::label("profile-playlist"),
            None,
            prof.playlist_behavior != def_pl,
            crate::widgets::droplist_settings(
                format!("{prefix}-playlist-dd"),
                format_playlist_behavior(prof.playlist_behavior),
                pl_labels,
                pl_sel,
                false,
                false,
                px(220.),
                p,
                cx,
                move |v, i, w, cx| {
                    let val = pl_opts[i];
                    m(v, w, cx, Box::new(move |pr| pr.playlist_behavior = val));
                },
            ),
            p,
            cx,
            move |v, w, cx| {
                mr(v, w, cx, Box::new(move |pr| pr.playlist_behavior = def_pl));
            },
        ));
    }

    vec![
        crate::panel::settings_group(i18n::t("profile-section-media"), media_body, None, p, cx),
        crate::panel::settings_group(i18n::t("profile-section-metadata"), meta_body, None, p, cx),
        crate::panel::settings_group(i18n::t("profile-section-file"), file_body, None, p, cx),
        crate::panel::settings_group(i18n::t("profile-section-behavior"), beh_body, None, p, cx),
    ]
}

pub(crate) struct ProfilesView {
    pub selected_id: String,
    renaming_id: Option<String>,
    rename_input: Entity<InputState>,
    filename_input: Entity<InputState>,
    sub_lang_input: Entity<InputState>,
    scroll: ScrollHandle,
    focus: FocusHandle,
}

impl ProfilesView {
    pub fn new(initial_id: Option<String>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = cx.global::<AppController>().prefs.clone();
        let selected_id = initial_id
            .filter(|id| prefs.profile_by_id(id).is_some())
            .unwrap_or_else(|| prefs.active_profile().id.clone());
        let selected = prefs
            .profile_by_id(&selected_id)
            .cloned()
            .unwrap_or_else(|| prefs.active_profile().clone());

        let rename_input =
            cx.new(|cx| InputState::new(w, cx).placeholder(i18n::t("profile-rename")));
        let filename_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("{title}")
                .default_value(selected.filename_template.clone())
        });
        let sub_lang_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("en, pt-BR")
                .default_value(selected.subtitle_lang.clone())
        });

        cx.subscribe_in(
            &rename_input,
            w,
            |v, field, ev: &InputEvent, w, cx| match ev {
                InputEvent::PressEnter { .. } => {
                    v.commit_rename(field.read(cx).value().to_string(), w, cx);
                }
                InputEvent::Blur if v.renaming_id.is_some() => {
                    v.commit_rename(field.read(cx).value().to_string(), w, cx);
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe_in(&filename_input, w, |v, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                let val = field.read(cx).value().to_string();
                v.mutate_selected(cx, move |pr| pr.filename_template = val);
            }
        })
        .detach();

        cx.subscribe_in(&sub_lang_input, w, |v, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                let val = field.read(cx).value().to_string();
                v.mutate_selected(cx, move |pr| pr.subtitle_lang = val);
            }
        })
        .detach();

        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        Self {
            selected_id,
            renaming_id: None,
            rename_input,
            filename_input,
            sub_lang_input,
            scroll: ScrollHandle::new(),
            focus,
        }
    }

    fn sync_text_inputs(&self, prof: &DownloadProfile, w: &mut Window, cx: &mut Context<Self>) {
        let tpl = prof.filename_template.clone();
        let lang = prof.subtitle_lang.clone();
        self.filename_input.update(cx, |inp, cx| {
            if inp.value().as_ref() != tpl {
                inp.set_value(tpl, w, cx);
            }
        });
        self.sub_lang_input.update(cx, |inp, cx| {
            if inp.value().as_ref() != lang {
                inp.set_value(lang, w, cx);
            }
        });
    }

    fn select_profile(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        if self.selected_id == id {
            return;
        }
        self.selected_id = id.clone();
        self.renaming_id = None;
        self.scroll.set_offset(point(px(0.), px(0.)));
        if let Some(prof) = cx
            .global::<AppController>()
            .prefs
            .profile_by_id(&id)
            .cloned()
        {
            self.sync_text_inputs(&prof, w, cx);
        }
        cx.notify();
    }

    fn mutate_selected(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut DownloadProfile)) {
        let mut prefs = cx.global::<AppController>().prefs.clone();
        if let Some(slot) = prefs.profile_by_id_mut(&self.selected_id) {
            f(slot);
            slot.sanitize();
            persist_prefs(prefs, cx);
        }
    }

    fn set_active(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut prefs = cx.global::<AppController>().prefs.clone();
        if prefs.profile_by_id(id).is_some() {
            prefs.active_profile_id = id.to_string();
            persist_prefs(prefs, cx);
        }
    }

    fn create_profile(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut prefs = cx.global::<AppController>().prefs.clone();
        let n = prefs.download_profiles.len() + 1;
        let name = format!("{} {n}", i18n::t("profile-new"));
        let id = prefs.create_profile(name.clone(), ProfileMediaType::Video);
        persist_prefs(prefs, cx);
        self.selected_id = id.clone();
        self.scroll.set_offset(point(px(0.), px(0.)));
        if let Some(prof) = cx
            .global::<AppController>()
            .prefs
            .profile_by_id(&id)
            .cloned()
        {
            self.sync_text_inputs(&prof, w, cx);
        }
        self.start_rename(id, name, w, cx);
    }

    fn duplicate_profile(&mut self, source_id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let mut prefs = cx.global::<AppController>().prefs.clone();
        let Some(new_id) = prefs.duplicate_profile(source_id) else {
            return;
        };
        let cloned = prefs.profile_by_id(&new_id).cloned();
        persist_prefs(prefs, cx);
        self.selected_id = new_id;
        if let Some(prof) = cloned {
            self.sync_text_inputs(&prof, w, cx);
        }
        cx.notify();
    }

    fn reset_profile(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let mut prefs = cx.global::<AppController>().prefs.clone();
        if prefs.reset_builtin_profile(id) {
            let synced = prefs.profile_by_id(id).cloned();
            persist_prefs(prefs, cx);
            if id == self.selected_id
                && let Some(prof) = synced
            {
                self.sync_text_inputs(&prof, w, cx);
            }
            cx.notify();
        }
    }

    fn restore_all(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut prefs = cx.global::<AppController>().prefs.clone();
        prefs.restore_all_builtin_profiles();
        let synced = prefs.profile_by_id(&self.selected_id).cloned();
        persist_prefs(prefs, cx);
        if let Some(prof) = synced {
            self.sync_text_inputs(&prof, w, cx);
        }
        cx.notify();
    }

    fn delete_profile(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let mut prefs = cx.global::<AppController>().prefs.clone();
        if prefs.delete_profile(id) {
            if self.selected_id == id {
                self.selected_id = prefs.active_profile().id.clone();
            }
            let synced = prefs.profile_by_id(&self.selected_id).cloned();
            persist_prefs(prefs, cx);
            if let Some(prof) = synced {
                self.sync_text_inputs(&prof, w, cx);
            }
            cx.notify();
        }
    }

    fn start_rename(
        &mut self,
        id: String,
        current_name: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.renaming_id = Some(id);
        self.rename_input.update(cx, |inp, cx| {
            inp.set_value(current_name, w, cx);
            inp.focus(w, cx);
        });
        cx.notify();
    }

    fn commit_rename(&mut self, raw: String, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.renaming_id.take() else {
            return;
        };
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let mut prefs = cx.global::<AppController>().prefs.clone();
            if let Some(slot) = prefs.profile_by_id_mut(&id) {
                slot.name = trimmed.to_string();
                slot.sanitize();
                persist_prefs(prefs, cx);
            }
        }
        w.focus(&self.focus, cx);
        cx.notify();
    }

    fn pick_folder(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let picker = crate::prompt_for_paths_native(
            w,
            PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(i18n::t("tip-choose-folder").into()),
            },
            cx,
        );
        cx.spawn(async move |this, cx| {
            let result = picker.recv().await;
            let _ = this.update(cx, |v, cx| {
                if let Ok(Ok(Some(mut paths))) = result
                    && let Some(path) = paths.pop()
                {
                    v.mutate_selected(cx, move |pr| pr.custom_folder = path);
                }
            });
        })
        .detach();
    }
}

impl Render for ProfilesView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = cx.global::<AppController>().prefs.clone();
        let active_id = prefs.active_profile_id.clone();
        if prefs.profile_by_id(&self.selected_id).is_none() {
            self.selected_id = prefs.active_profile().id.clone();
        }
        let selected = prefs
            .profile_by_id(&self.selected_id)
            .cloned()
            .unwrap_or_else(|| prefs.active_profile().clone());
        let is_selected_active = selected.id == active_id;
        let can_delete = prefs.download_profiles.len() > 1;
        let default_folder = if prefs.folder.as_os_str().is_empty() {
            clipx_platform::default_downloads_dir()
        } else {
            prefs.folder.clone()
        };
        let p = Palette::for_app(cx);
        let radii = window_frame_radii(w, cx);
        let weak_self = cx.weak_entity();

        let mut list = col()
            .flex_1()
            .gap(px(2.))
            .overflow_y_scrollbar()
            .id("profiles-list-scroll");

        for prof in &prefs.download_profiles {
            let pid = prof.id.clone();
            let pname = prof.name.clone();
            let is_sel = pid == selected.id;
            let is_act = pid == active_id;
            let is_builtin = prof.built_in;
            let is_renaming = self.renaming_id.as_deref() == Some(pid.as_str());

            let row_el = if is_renaming {
                div()
                    .w_full()
                    .h(rem_px(36.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.accent)
                    .child(clipboard::input(
                        &self.rename_input,
                        Input::new(&self.rename_input)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false),
                    ))
                    .into_any_element()
            } else {
                let click_id = pid.clone();
                let ctx_id = pid.clone();
                let ctx_name = pname.clone();
                let w_ctx = weak_self.clone();
                row()
                    .id(SharedString::from(format!("prof-row-{pid}")))
                    .w_full()
                    .min_h(rem_px(36.))
                    .px(px(10.))
                    .py(px(6.))
                    .gap(px(8.))
                    .items_center()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .bg(if is_sel {
                        p.selected
                    } else {
                        gpui::transparent_black()
                    })
                    .text_color(if is_sel { p.text } else { p.dim })
                    .hover(|d| d.bg(p.hover).text_color(p.text))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.select_profile(click_id.clone(), w, cx);
                    }))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(1.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(rem_px(13.))
                                    .font_weight(if is_sel || is_act {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .child(pname),
                            )
                            .when(is_builtin, |d| {
                                d.child(
                                    div()
                                        .text_size(rem_px(10.5))
                                        .text_color(p.dim)
                                        .child(i18n::t("profile-builtin-badge")),
                                )
                            }),
                    )
                    .when(is_act, |d| {
                        d.child(
                            icon("check")
                                .size(px(13.))
                                .flex_shrink_0()
                                .text_color(p.accent),
                        )
                    })
                    .context_menu(move |mut menu, _, _| {
                        let w1 = w_ctx.clone();
                        let w2 = w_ctx.clone();
                        let w3 = w_ctx.clone();
                        let w4 = w_ctx.clone();
                        let w5 = w_ctx.clone();
                        let id1 = ctx_id.clone();
                        let id2 = ctx_id.clone();
                        let id3 = ctx_id.clone();
                        let id4 = ctx_id.clone();
                        let id5 = ctx_id.clone();
                        let nm2 = ctx_name.clone();
                        menu = menu
                            .item(
                                PopupMenuItem::new(i18n::t("profile-set-active"))
                                    .disabled(is_act)
                                    .icon(icon("check").small())
                                    .on_click(move |_, _, cx| {
                                        let _ = w1.update(cx, |v, cx| v.set_active(&id1, cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(i18n::t("profile-rename"))
                                    .icon(icon("pencil").small())
                                    .on_click(move |_, w, cx| {
                                        let _ = w2.update(cx, |v, cx| {
                                            v.start_rename(id2.clone(), nm2.clone(), w, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(i18n::t("profile-duplicate"))
                                    .icon(icon("copy").small())
                                    .on_click(move |_, w, cx| {
                                        let _ = w3.update(cx, |v, cx| {
                                            v.duplicate_profile(&id3, w, cx);
                                        });
                                    }),
                            );
                        if is_builtin {
                            menu = menu.item(
                                PopupMenuItem::new(i18n::t("profile-reset-defaults"))
                                    .icon(icon("rotate-ccw").small())
                                    .on_click(move |_, w, cx| {
                                        let _ = w4.update(cx, |v, cx| {
                                            v.reset_profile(&id4, w, cx);
                                        });
                                    }),
                            );
                        }
                        menu.separator().item(
                            PopupMenuItem::new(i18n::t("profile-delete"))
                                .danger()
                                .disabled(!can_delete)
                                .icon(icon("trash").small())
                                .on_click(move |_, w, cx| {
                                    let _ = w5.update(cx, |v, cx| v.delete_profile(&id5, w, cx));
                                }),
                        )
                    })
                    .into_any_element()
            };
            list = list.child(row_el);
        }

        let sidebar = col()
            .w(px(224.))
            .flex_shrink_0()
            .h_full()
            .bg(p.rail)
            .rounded_tl(radii.top_left)
            .rounded_bl(radii.bottom_left)
            .border_r_1()
            .border_color(p.line)
            .px_3()
            .pt_3()
            .pb_3()
            .gap(px(10.))
            .child(
                Button::new("prof-new-btn")
                    .w_full()
                    .h(rem_px(32.))
                    .outline()
                    .rounded(px(7.))
                    .icon(icon("plus").size(px(14.)))
                    .label(i18n::t("profile-new"))
                    .on_click(cx.listener(|v, _, w, cx| v.create_profile(w, cx))),
            )
            .child(list)
            .child(
                div()
                    .w_full()
                    .pt_2()
                    .border_t_1()
                    .border_color(p.line.opacity(0.6))
                    .child(
                        Button::new("prof-restore-all")
                            .w_full()
                            .small()
                            .ghost()
                            .h(rem_px(30.))
                            .rounded(px(6.))
                            .icon(icon("rotate-ccw").size(px(13.)))
                            .label(i18n::t("profile-restore-all"))
                            .on_click(cx.listener(|v, _, w, cx| v.restore_all(w, cx))),
                    ),
            );

        let breadcrumb = crate::panel::settings_breadcrumb(
            vec![
                SharedString::from(i18n::t("profile-window-title")),
                SharedString::from(selected.name.clone()),
            ],
            p,
            cx,
        );
        let header_bar = TitleBar::new()
            .h(px(46.))
            .bg(p.bg)
            .border_color(p.line.opacity(0.65))
            .rounded_tl(px(0.))
            .rounded_tr(radii.top_right)
            .pl(px(24.))
            .window_controls(!cfg!(target_os = "linux"))
            .child(breadcrumb)
            .when(cfg!(target_os = "linux"), |bar| {
                bar.child(window_controls_row(w, p, |w, cx| {
                    close_profiles_window(w, cx);
                }))
            });
        let header = div()
            .w_full()
            .flex_shrink_0()
            .when(cfg!(target_os = "windows"), |d| {
                d.on_mouse_up(MouseButton::Right, |_, _, _| {
                    clipx_platform::show_native_window_menu_at_cursor();
                })
            })
            .child(fixed_rem(header_bar));

        let sel_id_act = selected.id.clone();
        let sel_id_ren = selected.id.clone();
        let sel_name_ren = selected.name.clone();
        let sel_id_dup = selected.id.clone();
        let sel_id_rst = selected.id.clone();
        let sel_id_del = selected.id.clone();

        let actions_bar = row()
            .w_full()
            .flex_shrink_0()
            .pt_2()
            .pb_1()
            .gap_2()
            .flex_wrap()
            .items_center()
            .justify_between()
            .child(
                row()
                    .gap_2()
                    .items_center()
                    .when(is_selected_active, |r| {
                        r.child(
                            row()
                                .gap(px(5.))
                                .px(px(9.))
                                .h(rem_px(28.))
                                .items_center()
                                .rounded(px(6.))
                                .bg(p.accent.opacity(0.14))
                                .text_color(p.accent)
                                .text_size(rem_px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(icon("check").size(px(12.)))
                                .child(i18n::t("profile-active")),
                        )
                    })
                    .when(!is_selected_active, |r| {
                        r.child(
                            Button::new("prof-act-set")
                                .small()
                                .primary()
                                .h(rem_px(28.))
                                .rounded(px(6.))
                                .icon(icon("check").size(px(12.)))
                                .label(i18n::t("profile-set-active"))
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    v.set_active(&sel_id_act, cx);
                                })),
                        )
                    }),
            )
            .child(
                row()
                    .gap(px(6.))
                    .items_center()
                    .child(
                        Button::new("prof-act-rename")
                            .small()
                            .outline()
                            .h(rem_px(28.))
                            .rounded(px(6.))
                            .icon(icon("pencil").size(px(12.)))
                            .label(i18n::t("profile-rename"))
                            .on_click(cx.listener(move |v, _, w, cx| {
                                v.start_rename(sel_id_ren.clone(), sel_name_ren.clone(), w, cx);
                            })),
                    )
                    .child(
                        Button::new("prof-act-dup")
                            .small()
                            .outline()
                            .h(rem_px(28.))
                            .rounded(px(6.))
                            .icon(icon("copy").size(px(12.)))
                            .label(i18n::t("profile-duplicate"))
                            .on_click(cx.listener(move |v, _, w, cx| {
                                v.duplicate_profile(&sel_id_dup, w, cx);
                            })),
                    )
                    .when(selected.built_in, |r| {
                        r.child(
                            Button::new("prof-act-reset")
                                .small()
                                .outline()
                                .h(rem_px(28.))
                                .rounded(px(6.))
                                .icon(icon("rotate-ccw").size(px(12.)))
                                .label(i18n::t("profile-reset-defaults"))
                                .on_click(cx.listener(move |v, _, w, cx| {
                                    v.reset_profile(&sel_id_rst, w, cx);
                                })),
                        )
                    })
                    .child(
                        Button::new("prof-act-del")
                            .small()
                            .ghost()
                            .h(rem_px(28.))
                            .rounded(px(6.))
                            .disabled(!can_delete)
                            .icon(icon("trash").size(px(12.)))
                            .label(i18n::t("profile-delete"))
                            .on_click(cx.listener(move |v, _, w, cx| {
                                v.delete_profile(&sel_id_del, w, cx);
                            })),
                    ),
            );

        let editor_groups = build_profile_config_groups(
            ProfileEditorSpec {
                id_prefix: "pm",
                profile: &selected,
                default_folder: &default_folder,
                filename_input: &self.filename_input,
                sub_lang_input: &self.sub_lang_input,
                mutate: Rc::new(|v: &mut ProfilesView, _, cx, f| {
                    v.mutate_selected(cx, f);
                }),
                pick_folder: Rc::new(|v: &mut ProfilesView, w, cx| {
                    v.pick_folder(w, cx);
                }),
                sync_text_inputs: Rc::new(|v: &mut ProfilesView, prof, w, cx| {
                    v.sync_text_inputs(prof, w, cx);
                }),
            },
            p,
            cx,
        );

        let scroll = self.scroll.clone();
        let content = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .w_full()
            .relative()
            .child(
                col()
                    .id("profiles-scroll")
                    .size_full()
                    .min_w_0()
                    .px_6()
                    .pt_2()
                    .pb_8()
                    .gap_3()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(actions_bar)
                    .children(editor_groups),
            )
            .child(gpui_component::scroll::Scrollbar::vertical(&scroll));

        let right_pane = col()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .bg(p.bg)
            .rounded_tr(radii.top_right)
            .rounded_br(radii.bottom_right)
            .child(header)
            .child(content);

        with_windows_window_frame(row(), w, p)
            .relative()
            .size_full()
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .overflow_hidden()
            .bg(p.bg)
            .text_color(p.text)
            .font_family(primary_font(cx))
            .text_size(rem_px(BODY))
            .track_focus(&self.focus)
            .key_context("ClipXProfilesWindow")
            .on_action(cx.listener(|v, _: &Dismiss, w, cx| {
                if v.renaming_id.is_some() {
                    v.renaming_id = None;
                    w.focus(&v.focus, cx);
                    cx.notify();
                } else {
                    close_profiles_window(w, cx);
                }
            }))
            .child(sidebar)
            .child(right_pane)
            .when_some(theme_transition::driver(cx), |d, el| d.child(el))
    }
}

fn close_profiles_window(w: &mut Window, cx: &mut App) {
    cx.global_mut::<AppController>().profiles_window = None;
    w.remove_window();
}

const PROFILES_DEFAULT_W: f32 = 920.;
const PROFILES_DEFAULT_H: f32 = 600.;
const PROFILES_MIN_W: f32 = 580.;
const PROFILES_MIN_H: f32 = 420.;

fn resolve_profiles_window_size(visible: Option<(f32, f32)>) -> (f32, f32) {
    match visible {
        Some((avail_w, avail_h)) if avail_w > 0.0 && avail_h > 0.0 => {
            let margin = 48.0;
            let max_w = (avail_w - margin).max(1.0);
            let max_h = (avail_h - margin).max(1.0);
            let w = PROFILES_DEFAULT_W.min(max_w);
            let h = PROFILES_DEFAULT_H.min(max_h);
            (
                w.max(PROFILES_MIN_W.min(max_w)),
                h.max(PROFILES_MIN_H.min(max_h)),
            )
        }
        _ => (PROFILES_DEFAULT_W, PROFILES_DEFAULT_H),
    }
}

pub(crate) fn open_profiles_window(cx: &mut App) {
    if let Some(handle) = cx.global::<AppController>().profiles_window {
        if handle
            .update(cx, |_, w, _cx| {
                #[cfg(not(target_os = "linux"))]
                _cx.activate(true);
                w.activate_window();
            })
            .is_ok()
        {
            return;
        }
        cx.global_mut::<AppController>().profiles_window = None;
    }
    let custom_paths: Vec<PathBuf> = cx
        .global::<AppController>()
        .prefs
        .download_profiles
        .iter()
        .filter(|pr| !pr.use_default_folder && !pr.custom_folder.as_os_str().is_empty())
        .map(|pr| pr.custom_folder.clone())
        .collect();
    for path in custom_paths {
        crate::storage_settings::request_destination_check(path, cx);
    }
    let visible = cx.primary_display().map(|d| {
        let b = d.visible_bounds();
        (f32::from(b.size.width), f32::from(b.size.height))
    });
    let (win_w, win_h) = resolve_profiles_window_size(visible);
    let bounds = Bounds::centered(None, size(px(win_w), px(win_h)), cx);
    let options = WindowOptions {
        app_id: Some("clipx".into()),
        icon: app_window_icon(),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(PROFILES_MIN_W), px(PROFILES_MIN_H))),
        window_decorations: Some(WindowDecorations::Client),
        window_background: WindowBackgroundAppearance::Transparent,
        ..TitleBar::window_options()
    };
    let task = cx.open_window(options, move |w, cx| {
        w.set_window_title(&format!(
            "{} — {}",
            i18n::t("profile-window-title"),
            APP_NAME
        ));
        w.on_window_should_close(cx, |w, cx| {
            cx.global_mut::<AppController>().profiles_window = None;
            w.remove_window();
            false
        });
        let view = cx.new(|cx| ProfilesView::new(None, w, cx));
        cx.new(|cx| Root::new(view, w, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok(handle) = task.await {
            cx.update(|cx| {
                cx.global_mut::<AppController>().profiles_window = Some(handle);
                #[cfg(not(target_os = "linux"))]
                cx.activate(true);
            });
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::profile_summary_columns;
    use clipx_core::profiles::{
        PROFILE_ID_BALANCED, PROFILE_ID_LOSSLESS, PROFILE_ID_MUSIC, find_builtin_default,
    };

    #[::core::prelude::v1::test]
    fn resolve_profiles_window_size_respects_default_and_display_bounds() {
        use super::resolve_profiles_window_size;
        assert_eq!(resolve_profiles_window_size(None), (920.0, 600.0));
        assert_eq!(
            resolve_profiles_window_size(Some((1920.0, 1080.0))),
            (920.0, 600.0)
        );
        assert_eq!(
            resolve_profiles_window_size(Some((800.0, 560.0))),
            (752.0, 512.0)
        );
    }

    #[::core::prelude::v1::test]
    fn profile_summary_columns_match_video_and_audio_layouts() {
        let video = find_builtin_default(PROFILE_ID_BALANCED).unwrap();
        let v_cols = profile_summary_columns(&video);
        assert_eq!(v_cols[0].1, "MP4");
        assert_eq!(v_cols[1].1, "1080p");

        let music = find_builtin_default(PROFILE_ID_MUSIC).unwrap();
        let m_cols = profile_summary_columns(&music);
        assert_eq!(m_cols[0].1, "MP3");
        assert_eq!(m_cols[1].1, "320 kbps");

        let lossless = find_builtin_default(PROFILE_ID_LOSSLESS).unwrap();
        let l_cols = profile_summary_columns(&lossless);
        assert_eq!(l_cols[0].1, "FLAC");
        assert!(!l_cols[1].1.contains("kbps"));
    }
}
