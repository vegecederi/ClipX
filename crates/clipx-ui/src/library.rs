use super::*;
use gpui_component::WindowExt;
pub fn time(sec: u64) -> String {
    if sec >= 3600 {
        format!("{}:{:02}:{:02}", sec / 3600, sec / 60 % 60, sec % 60)
    } else {
        format!("{}:{:02}", sec / 60, sec % 60)
    }
}
pub fn format_bytes(bytes: u64) -> String {
    i18n::fmt_bytes(bytes)
}
/// Formats a UTC Unix timestamp (seconds) as a locale-aware date and time in the system's local timezone.
pub fn format_timestamp(secs: i64) -> String {
    let local = clipx_platform::utc_to_local_secs(secs);
    let sod = local.rem_euclid(86_400);
    let hour = sod / 3600;
    let min = (sod % 3600) / 60;
    format!(
        "{} {hour:02}:{min:02}",
        i18n::fmt_date_unix(local.max(0) as u64)
    )
}
pub fn metadata_summary(j: &Job, prefs: &MetadataPrefs) -> String {
    if !prefs.show_technical {
        return String::new();
    }
    let is_audio = j.media_kind() == MediaKind::Audio;
    let mut parts: Vec<String> = Vec::new();
    if prefs.format && !j.output.is_empty() {
        parts.push(j.output.to_uppercase());
    }
    if prefs.resolution
        && !is_audio
        && let Some(h) = j
            .meta
            .height
            .or_else(|| (j.format.height > 0).then_some(j.format.height))
    {
        parts.push(format!("{h}p"));
    }
    if prefs.fps
        && !is_audio
        && let Some(fps) = j.meta.fps.or(j.format.fps)
        && fps > 0.0
    {
        parts.push(format!("{:.0} FPS", fps.round()));
    }
    if prefs.codecs {
        let vc = if is_audio {
            ""
        } else if !j.meta.video_codec.is_empty() {
            j.meta.video_codec.as_str()
        } else {
            j.format.vcodec.as_str()
        };
        let ac = if !j.meta.audio_codec.is_empty() {
            j.meta.audio_codec.as_str()
        } else {
            j.format.acodec.as_str()
        };
        match (vc.is_empty(), ac.is_empty()) {
            (false, false) => parts.push(format!("{}/{}", vc.to_uppercase(), ac.to_uppercase())),
            (false, true) => parts.push(vc.to_uppercase()),
            (true, false) => {
                if !(prefs.format && ac.eq_ignore_ascii_case(&j.output)) {
                    parts.push(ac.to_uppercase());
                }
            }
            (true, true) => {}
        }
    }
    if prefs.bitrate
        && let Some(br) = j.meta.bitrate_kbps.or(j.format.bitrate_kbps)
        && br > 0
    {
        parts.push(format!("{br} kbps"));
    }
    if prefs.duration
        && let Some(d) = j.meta.duration
        && d > 0
    {
        parts.push(time(d));
    }
    if prefs.file_size
        && let Some(sz) = j.meta.size_bytes.or(j.format.bytes)
        && sz > 0
    {
        parts.push(format_bytes(sz));
    }
    if prefs.author && !j.meta.author.is_empty() {
        parts.push(j.meta.author.clone());
    }
    if prefs.platform && !j.meta.platform.is_empty() {
        parts.push(j.meta.platform.clone());
    }
    if prefs.completion_date
        && j.state == State::Completed
        && let Some(ts) = j.meta.completed_at
    {
        parts.push(format_timestamp(ts));
    }
    parts.join(" · ")
}
fn job_status(job: &Job) -> String {
    match job.availability {
        Availability::Deleted => i18n::t("state-deleted"),
        Availability::Unavailable => i18n::t("state-unavailable"),
        Availability::Available => state_label(job.state),
    }
}

struct CompletedMenuData {
    missing: bool,
    id: i64,
    is_playlist: bool,
    favorite: bool,
    from_history: bool,
    enter_enabled: bool,
    url: String,
    title: String,
    file_path: String,
    folder: PathBuf,
    handle: FocusHandle,
    weak: WeakEntity<Screen>,
    p: Palette,
}

/// Library "Tools" entries share the central local media intake rule (video/audio only).
fn is_tool_media_file(path: &std::path::Path) -> bool {
    path.is_file() && clipx_media::is_supported_media_input(path)
}

/// Extensible media Tools submenu definition so future tools (e.g. Trimmer)
/// can be appended in one place with unified availability rules.
struct ToolsMenuData {
    id: i64,
    can_terminal: bool,
    can_convert: bool,
    can_compress: bool,
    can_trim: bool,
    file_path: PathBuf,
    weak: WeakEntity<Screen>,
    p: Palette,
}

impl ToolsMenuData {
    fn any_available(&self) -> bool {
        self.can_terminal || self.can_convert || self.can_compress || self.can_trim
    }
}

fn tools_submenu(
    menu: gpui_component::menu::PopupMenu,
    data: ToolsMenuData,
    window: &mut Window,
    cx: &mut Context<gpui_component::menu::PopupMenu>,
) -> gpui_component::menu::PopupMenu {
    let any_available = data.any_available();
    let p = data.p;
    let label = i18n::t("ctx-tools");
    if !any_available {
        let empty = gpui_component::menu::PopupMenu::build(window, cx, |sub, _, _| sub);
        return menu.item(
            PopupMenuItem::submenu(label, empty)
                .icon(icon("wrench").small().text_color(p.dim.opacity(0.4)))
                .disabled(true),
        );
    }
    let id = data.id;
    let can_terminal = data.can_terminal;
    let can_convert = data.can_convert;
    let can_compress = data.can_compress;
    let can_trim = data.can_trim;
    let fp_trim = data.file_path.clone();
    let w_trim = data.weak.clone();
    let fp_conv = data.file_path.clone();
    let fp_cmp = data.file_path;
    let w_term = data.weak.clone();
    let w_conv = data.weak.clone();
    let w_cmp = data.weak;
    menu.submenu_with_icon(
        Some(icon("wrench").small()),
        label,
        window,
        cx,
        move |sub, _, _| {
            let fp_conv = fp_conv.clone();
            let fp_trim = fp_trim.clone();
            let w_trim = w_trim.clone();
            let fp_cmp = fp_cmp.clone();
            let w_term = w_term.clone();
            let w_conv = w_conv.clone();
            let w_cmp = w_cmp.clone();
            sub.min_w(px(200.))
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row_enabled(i18n::t("ctx-view-in-terminal"), "", can_terminal, p)
                    })
                    .icon(icon("terminal").small().text_color(if can_terminal {
                        p.dim
                    } else {
                        p.dim.opacity(0.4)
                    }))
                    .disabled(!can_terminal)
                    .accessibility_label(i18n::t("ctx-view-in-terminal"))
                    .on_click(move |_, w, cx| {
                        if !can_terminal {
                            return;
                        }
                        let _ = w_term.update(cx, |s, cx| s.view_in_terminal(id, w, cx));
                    }),
                )
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row_enabled(i18n::t("ctx-convert-media"), "", can_convert, p)
                    })
                    .icon(icon("arrow-left-right").small().text_color(if can_convert {
                        p.dim
                    } else {
                        p.dim.opacity(0.4)
                    }))
                    .disabled(!can_convert)
                    .accessibility_label(i18n::t("ctx-convert-media"))
                    .on_click(move |_, w, cx| {
                        if !can_convert {
                            return;
                        }
                        let _ = w_conv.update(cx, |s, cx| {
                            s.add_files_to_converter(vec![fp_conv.clone()], true, w, cx);
                        });
                    }),
                )
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row_enabled(i18n::t("ctx-compress-media"), "", can_compress, p)
                    })
                    .icon(icon("minimize-2").small().text_color(if can_compress {
                        p.dim
                    } else {
                        p.dim.opacity(0.4)
                    }))
                    .disabled(!can_compress)
                    .accessibility_label(i18n::t("ctx-compress-media"))
                    .on_click(move |_, w, cx| {
                        if !can_compress {
                            return;
                        }
                        let _ = w_cmp.update(cx, |s, cx| {
                            s.add_files_to_compressor(vec![fp_cmp.clone()], true, w, cx);
                        });
                    }),
                )
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row_enabled(i18n::t("ctx-trim-media"), "", can_trim, p)
                    })
                    .icon(icon("scissors").small().text_color(if can_trim {
                        p.dim
                    } else {
                        p.dim.opacity(0.4)
                    }))
                    .disabled(!can_trim)
                    .accessibility_label(i18n::t("ctx-trim-media"))
                    .on_click(move |_, w, cx| {
                        if !can_trim {
                            return;
                        }
                        let _ = w_trim.update(cx, |s, cx| {
                            s.open_in_trimmer(fp_trim.clone(), w, cx);
                        });
                    }),
                )
        },
    )
}

fn populate_completed_menu(
    menu: gpui_component::menu::PopupMenu,
    data: &CompletedMenuData,
    window: &mut Window,
    cx: &mut Context<gpui_component::menu::PopupMenu>,
) -> gpui_component::menu::PopupMenu {
    let id = data.id;
    let p = data.p;
    if data.missing {
        let remove = data.weak.clone();
        let props = data.weak.clone();
        let w_unfav = data.weak.clone();
        let is_fav = data.favorite;
        let url = data.url.clone();
        let copy = url.clone();
        return menu
            .action_context(data.handle.clone())
            .min_w(px(230.))
            .when(is_fav, |m| {
                m.item(
                    PopupMenuItem::new(i18n::t("ctx-remove-favorite"))
                        .icon(icon("star-filled").small().text_color(p.accent))
                        .on_click(move |_, _, cx| {
                            let _ = w_unfav.update(cx, |s, cx| s.set_favorite(id, false, cx));
                        }),
                )
            })
            .item(
                PopupMenuItem::new(i18n::t("ctx-remove-from-list"))
                    .icon(icon("x").small())
                    .on_click(move |_, _, cx| {
                        let _ = remove.update(cx, |s, _| s.send(Request::RemoveMissing(id)));
                    }),
            )
            .when(!url.trim().is_empty(), |m| {
                m.item(
                    PopupMenuItem::new(i18n::t("ctx-copy-original-url"))
                        .icon(icon("copy").small())
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))
                        }),
                )
            })
            .when(clipx_downloader::valid(&url), |m| {
                m.item(
                    PopupMenuItem::new(i18n::t("ctx-download-again"))
                        .icon(icon("download").small())
                        .on_click(move |_, _, cx| {
                            download_window::open_unified_inspect(
                                url.clone(),
                                download_window::DownloadMode::Custom,
                                cx,
                            );
                        }),
                )
            })
            .item(
                PopupMenuItem::new(i18n::t("ctx-properties"))
                    .icon(icon("info").small())
                    .on_click(move |_, w, cx| {
                        let _ = props.update(cx, |s, cx| s.show_properties(id, w, cx));
                    }),
            );
    }
    let w_open = data.weak.clone();
    let w_fav = data.weak.clone();
    let w_rename = data.weak.clone();
    let w_props = data.weak.clone();
    let is_fav = data.favorite;
    let fp_tools = PathBuf::from(data.file_path.clone());
    let tools_cfg = ToolsMenuData {
        id,
        can_terminal: true,
        can_convert: !data.is_playlist && is_tool_media_file(&fp_tools),
        can_compress: !data.is_playlist && is_tool_media_file(&fp_tools),
        can_trim: !data.is_playlist && is_tool_media_file(&fp_tools),
        file_path: fp_tools,
        weak: data.weak.clone(),
        p,
    };
    let w_remove = data.weak.clone();
    let w_delete = data.weak.clone();
    let u1 = data.url.clone();
    let u2 = data.url.clone();
    let u3 = data.url.clone();
    let t1 = data.title.clone();
    let fp = data.file_path.clone();
    let fold = data.folder.clone();
    let open_sc = if data.enter_enabled { "Enter" } else { "" };
    let folder_key = if data.is_playlist {
        "playlist-popover-open-folder"
    } else {
        "ctx-open-folder"
    };
    let del_key = if data.is_playlist {
        "ctx-delete-playlist"
    } else {
        "ctx-delete-file"
    };
    let from_history = data.from_history;
    let mut m = menu.action_context(data.handle.clone()).min_w(px(230.));
    if !data.is_playlist {
        m = m.item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-open-file"), open_sc, p))
                .icon(icon("play").small())
                .accessibility_label(i18n::t("ctx-open-file"))
                .on_click(move |_, w, cx| {
                    let key = (if from_history { "history" } else { "job" }, id);
                    let _ = w_open.update(cx, |s, cx| {
                        s.open_completed_job_with_spinner(key, id, w, cx);
                    });
                }),
        );
    }
    m = m
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t(folder_key), "", p))
                .icon(icon("folder-open").small())
                .accessibility_label(i18n::t(folder_key))
                .on_click(move |_, _, _| clipx_platform::open(fold.clone())),
        )
        .item({
            let (fav_key, fav_glyph, fav_color) = if is_fav {
                ("ctx-remove-favorite", "star-filled", p.accent)
            } else {
                ("ctx-add-favorite", "star", p.dim)
            };
            PopupMenuItem::element(move |_, _| menu_row(i18n::t(fav_key), "", p))
                .icon(icon(fav_glyph).small().text_color(fav_color))
                .accessibility_label(i18n::t(fav_key))
                .on_click(move |_, _, cx| {
                    let _ = w_fav.update(cx, |s, cx| s.set_favorite(id, !is_fav, cx));
                })
        })
        .separator()
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-copy-url"), "Ctrl+C", p))
                .icon(icon("copy").small())
                .accessibility_label(i18n::t("ctx-copy-url"))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(u1.clone()))
                }),
        )
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-copy-title"), "", p))
                .icon(icon("copy").small())
                .accessibility_label(i18n::t("ctx-copy-title"))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(t1.clone()))
                }),
        )
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-copy-path"), "", p))
                .icon(icon("copy").small())
                .accessibility_label(i18n::t("ctx-copy-path"))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(fp.clone()))
                }),
        )
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-open-source"), "", p))
                .icon(icon("external-link").small())
                .accessibility_label(i18n::t("ctx-open-source"))
                .on_click(move |_, _, _| clipx_platform::open(u2.clone().into())),
        )
        .separator()
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-rename"), "F2", p))
                .icon(icon("pencil").small())
                .accessibility_label(i18n::t("ctx-rename"))
                .on_click(move |_, w, cx| {
                    let _ = w_rename.update(cx, |s, cx| {
                        s.selected = HashSet::from([id]);
                        s.edit(w, cx)
                    });
                }),
        )
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-properties"), "Alt+Enter", p))
                .icon(icon("info").small())
                .accessibility_label(i18n::t("ctx-properties"))
                .on_click(move |_, w, cx| {
                    let _ = w_props.update(cx, |s, cx| s.show_properties(id, w, cx));
                }),
        );
    let mut m = tools_submenu(m, tools_cfg, window, cx)
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-download-again"), "", p))
                .icon(icon("download").small())
                .accessibility_label(i18n::t("ctx-download-again"))
                .on_click(move |_, _, cx| {
                    download_window::open_unified_inspect(
                        u3.clone(),
                        download_window::DownloadMode::Custom,
                        cx,
                    );
                }),
        )
        .separator();
    if from_history {
        m = m.item(
            PopupMenuItem::element(move |_, _| {
                menu_row(i18n::t("ctx-remove-from-history"), "Del", p)
            })
            .icon(icon("trash").small())
            .accessibility_label(i18n::t("ctx-remove-from-history"))
            .on_click(move |_, _, cx| {
                let _ = w_remove.update(cx, |s, _| {
                    s.send(Request::RemoveFromHistory(id));
                });
            }),
        );
    } else {
        m = m
            .item(
                PopupMenuItem::element(move |_, _| {
                    menu_row(i18n::t("ctx-remove-from-list"), "", p)
                })
                .icon(icon("x").small())
                .accessibility_label(i18n::t("ctx-remove-from-list"))
                .on_click(move |_, _, cx| {
                    let _ = w_remove.update(cx, |s, _| s.send(Request::Remove(id)));
                }),
            )
            .item(
                PopupMenuItem::new(i18n::t(del_key))
                    .danger()
                    .icon(icon("trash").small())
                    .on_click(move |_, w, cx| {
                        let _ = w_delete.update(cx, |s, cx| s.delete_file_confirm(id, w, cx));
                    }),
            );
    }
    m
}

fn priority_submenu(
    menu: gpui_component::menu::PopupMenu,
    ids: Vec<i64>,
    current: Option<DownloadPriority>,
    weak: WeakEntity<Screen>,
    p: Palette,
    window: &mut Window,
    cx: &mut Context<gpui_component::menu::PopupMenu>,
) -> gpui_component::menu::PopupMenu {
    let items: [(DownloadPriority, &'static str, &'static str); 3] = [
        (DownloadPriority::High, "arrow-up", "priority-high"),
        (DownloadPriority::Normal, "minus", "priority-normal"),
        (DownloadPriority::Low, "arrow-down", "priority-low"),
    ];
    menu.submenu_with_icon(
        Some(icon("gauge").small()),
        i18n::t("ctx-download-priority"),
        window,
        cx,
        move |mut sub, _, _| {
            sub = sub.min_w(px(170.));
            for (prio, glyph, label_key) in items {
                let is_active = current == Some(prio);
                let target_ids = ids.clone();
                let w = weak.clone();
                let ic_color = if prio == DownloadPriority::High {
                    p.accent
                } else {
                    p.dim
                };
                sub = sub.item(
                    PopupMenuItem::element(move |_, _| {
                        row()
                            .w_full()
                            .justify_between()
                            .gap_2()
                            .child(div().text_sm().text_color(p.text).child(i18n::t(label_key)))
                            .when(is_active, |r| {
                                r.child(icon("check").size(px(13.)).text_color(p.accent))
                            })
                    })
                    .icon(icon(glyph).small().text_color(ic_color))
                    .accessibility_label(i18n::t(label_key))
                    .on_click(move |_, _, cx| {
                        let _ = w.update(cx, |s, _| {
                            s.send(Request::SetPriorities(target_ids.clone(), prio));
                        });
                    }),
                );
            }
            sub
        },
    )
}

struct StoppedMenuData {
    id: i64,
    state: State,
    priority: DownloadPriority,
    is_playlist: bool,
    from_history: bool,
    has_retry_timer: bool,
    url: String,
    error_msg: String,
    handle: FocusHandle,
    weak: WeakEntity<Screen>,
    p: Palette,
}

fn populate_stopped_menu(
    menu: gpui_component::menu::PopupMenu,
    data: &StoppedMenuData,
    window: &mut Window,
    cx: &mut Context<gpui_component::menu::PopupMenu>,
) -> gpui_component::menu::PopupMenu {
    let id = data.id;
    let p = data.p;
    let w_retry = data.weak.clone();
    let w_err = data.weak.clone();
    let w_props = data.weak.clone();
    let w_remove = data.weak.clone();
    let tools_cfg = ToolsMenuData {
        id,
        can_terminal: true,
        can_convert: false,
        can_compress: false,
        can_trim: false,
        file_path: PathBuf::new(),
        weak: data.weak.clone(),
        p,
    };
    let w_cancel_retry = data.weak.clone();
    let u1 = data.url.clone();
    let err_msg = data.error_msg.clone();
    let from_history = data.from_history;
    let resume_key = if matches!(data.state, State::Paused | State::Interrupted) {
        "ctx-resume"
    } else {
        "ctx-retry"
    };
    let del_key = if data.is_playlist {
        "ctx-delete-playlist"
    } else {
        "ctx-delete-file"
    };
    let mut m = menu
        .action_context(data.handle.clone())
        .min_w(px(230.))
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t(resume_key), "", p))
                .icon(icon("play").small())
                .accessibility_label(i18n::t(resume_key))
                .on_click(move |_, _, cx| {
                    let _ = w_retry.update(cx, |s, _| s.send(Request::Resume(id)));
                }),
        )
        .when(data.has_retry_timer, |menu| {
            menu.item(
                PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-cancel-retry"), "", p))
                    .icon(icon("circle-stop").small())
                    .accessibility_label(i18n::t("ctx-cancel-retry"))
                    .on_click(move |_, _, cx| {
                        let _ = w_cancel_retry.update(cx, |s, _| s.send(Request::CancelRetry(id)));
                    }),
            )
        });
    if !from_history {
        m = priority_submenu(
            m,
            vec![id],
            Some(data.priority),
            data.weak.clone(),
            p,
            window,
            cx,
        );
    }
    m = m
        .separator()
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-copy-url"), "Ctrl+C", p))
                .icon(icon("copy").small())
                .accessibility_label(i18n::t("ctx-copy-url"))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(u1.clone()))
                }),
        )
        .when(!err_msg.is_empty(), |menu| {
            let err_msg = err_msg.clone();
            menu.item(
                PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-view-error"), "", p))
                    .icon(icon("circle-alert").small())
                    .accessibility_label(i18n::t("ctx-view-error"))
                    .on_click(move |_, _, cx| {
                        let _ = w_err.update(cx, |s, cx| {
                            s.error = err_msg.clone();
                            cx.notify();
                        });
                    }),
            )
        })
        .item(
            PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-properties"), "Alt+Enter", p))
                .icon(icon("info").small())
                .accessibility_label(i18n::t("ctx-properties"))
                .on_click(move |_, w, cx| {
                    let _ = w_props.update(cx, |s, cx| s.show_properties(id, w, cx));
                }),
        );
    m = tools_submenu(m, tools_cfg, window, cx).separator();
    if from_history {
        m = m.item(
            PopupMenuItem::element(move |_, _| {
                menu_row(i18n::t("ctx-remove-from-history"), "Del", p)
            })
            .icon(icon("trash").small())
            .accessibility_label(i18n::t("ctx-remove-from-history"))
            .on_click(move |_, _, cx| {
                let _ = w_remove.update(cx, |s, _| {
                    s.send(Request::RemoveFromHistory(id));
                });
            }),
        );
    } else {
        let w_rm_list = w_remove.clone();
        m = m
            .item(
                PopupMenuItem::element(move |_, _| {
                    menu_row(i18n::t("ctx-remove-from-list"), "", p)
                })
                .icon(icon("x").small())
                .accessibility_label(i18n::t("ctx-remove-from-list"))
                .on_click(move |_, _, cx| {
                    let _ = w_rm_list.update(cx, |s, _| s.send(Request::Remove(id)));
                }),
            )
            .item(
                PopupMenuItem::new(i18n::t(del_key))
                    .danger()
                    .icon(icon("trash").small())
                    .on_click(move |_, w, cx| {
                        let _ = w_remove.update(cx, |s, cx| s.delete_file_confirm(id, w, cx));
                    }),
            );
    }
    m
}

struct MultiMenuData {
    queued_ids: Vec<i64>,
    priority_ids: Vec<i64>,
    common_priority: Option<DownloadPriority>,
    fav_add_ids: Vec<i64>,
    fav_rm_ids: Vec<i64>,
    from_history: bool,
    pause_ids: Vec<i64>,
    resume_ids: Vec<i64>,
    retry_ids: Vec<i64>,
    urls: Vec<String>,
    all_ids: Vec<i64>,
    handle: FocusHandle,
    weak: WeakEntity<Screen>,
    p: Palette,
}

fn populate_multi_menu(
    menu: gpui_component::menu::PopupMenu,
    data: &MultiMenuData,
    window: &mut Window,
    cx: &mut Context<gpui_component::menu::PopupMenu>,
) -> gpui_component::menu::PopupMenu {
    let p = data.p;
    let can_pause = !data.pause_ids.is_empty();
    let can_resume = !data.resume_ids.is_empty();
    let can_retry = !data.retry_ids.is_empty();
    let can_copy = !data.urls.is_empty();
    let pause_ids = data.pause_ids.clone();
    let resume_ids = data.resume_ids.clone();
    let retry_ids = data.retry_ids.clone();
    let urls = data.urls.clone();
    let all_ids = data.all_ids.clone();
    let queued_ids = data.queued_ids.clone();
    let fav_add_ids = data.fav_add_ids.clone();
    let fav_rm_ids = data.fav_rm_ids.clone();
    let w_fav_add = data.weak.clone();
    let w_fav_rm = data.weak.clone();
    let w_pause = data.weak.clone();
    let w_resume = data.weak.clone();
    let w_retry = data.weak.clone();
    let w_del = data.weak.clone();

    let mut m = menu
        .action_context(data.handle.clone())
        .min_w(px(230.))
        .item(
            PopupMenuItem::element(move |_, _| {
                menu_row_enabled(i18n::t("ctx-pause-selected"), "", can_pause, p)
            })
            .icon(icon("pause").small().text_color(if can_pause {
                p.dim
            } else {
                p.dim.opacity(0.4)
            }))
            .disabled(!can_pause)
            .on_click(move |_, _, cx| {
                if !can_pause {
                    return;
                }
                let _ = w_pause.update(cx, |s, _| {
                    for &id in &pause_ids {
                        s.send(Request::Pause(id));
                    }
                });
            }),
        )
        .item(
            PopupMenuItem::element(move |_, _| {
                menu_row_enabled(i18n::t("ctx-resume-selected"), "", can_resume, p)
            })
            .icon(icon("play").small().text_color(if can_resume {
                p.dim
            } else {
                p.dim.opacity(0.4)
            }))
            .disabled(!can_resume)
            .on_click(move |_, _, cx| {
                if !can_resume {
                    return;
                }
                let _ = w_resume.update(cx, |s, _| {
                    for &id in &resume_ids {
                        s.send(Request::Resume(id));
                    }
                });
            }),
        )
        .item(
            PopupMenuItem::element(move |_, _| {
                menu_row_enabled(i18n::t("ctx-retry-selected"), "", can_retry, p)
            })
            .icon(icon("rotate-cw").small().text_color(if can_retry {
                p.dim
            } else {
                p.dim.opacity(0.4)
            }))
            .disabled(!can_retry)
            .on_click(move |_, _, cx| {
                if !can_retry {
                    return;
                }
                let _ = w_retry.update(cx, |s, _| {
                    for &id in &retry_ids {
                        s.send(Request::Resume(id));
                    }
                });
            }),
        );
    if !data.from_history && !data.priority_ids.is_empty() {
        m = priority_submenu(
            m,
            data.priority_ids.clone(),
            data.common_priority,
            data.weak.clone(),
            p,
            window,
            cx,
        );
    }
    if !fav_add_ids.is_empty() || !fav_rm_ids.is_empty() {
        m = m.separator();
        if !fav_add_ids.is_empty() {
            m = m.item(
                PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-add-favorite"), "", p))
                    .icon(icon("star").small())
                    .on_click(move |_, _, cx| {
                        let _ = w_fav_add.update(cx, |s, cx| {
                            for &id in &fav_add_ids {
                                s.set_favorite(id, true, cx);
                            }
                        });
                    }),
            );
        }
        if !fav_rm_ids.is_empty() {
            m = m.item(
                PopupMenuItem::element(move |_, _| menu_row(i18n::t("ctx-remove-favorite"), "", p))
                    .icon(icon("star-filled").small().text_color(p.accent))
                    .on_click(move |_, _, cx| {
                        let _ = w_fav_rm.update(cx, |s, cx| {
                            for &id in &fav_rm_ids {
                                s.set_favorite(id, false, cx);
                            }
                        });
                    }),
            );
        }
    }
    m = m
        .separator()
        .item(
            PopupMenuItem::element(move |_, _| {
                menu_row_enabled(i18n::t("ctx-copy-urls"), "Ctrl+C", can_copy, p)
            })
            .icon(icon("copy").small().text_color(if can_copy {
                p.dim
            } else {
                p.dim.opacity(0.4)
            }))
            .disabled(!can_copy)
            .on_click(move |_, _, cx| {
                if !can_copy {
                    return;
                }
                cx.write_to_clipboard(ClipboardItem::new_string(urls.join("\n")));
            }),
        )
        .separator();
    if data.from_history {
        m = m.item(
            PopupMenuItem::element(move |_, _| {
                menu_row(i18n::t("ctx-remove-from-history"), "Del", p)
            })
            .icon(icon("trash").small())
            .on_click(move |_, _, cx| {
                let _ = w_del.update(cx, |s, cx| {
                    for &id in &all_ids {
                        s.send(Request::RemoveFromHistory(id));
                    }
                    s.selected.clear();
                    s.selection_anchor = None;
                    cx.notify();
                });
            }),
        );
    } else {
        if !queued_ids.is_empty() {
            let remove = data.weak.clone();
            m = m.item(
                PopupMenuItem::new(i18n::t("ctx-remove-queued"))
                    .icon(icon("trash").small())
                    .on_click(move |_, _, cx| {
                        let _ = remove.update(cx, |s, _| {
                            for &id in &queued_ids {
                                s.send(Request::RemoveQueued(id));
                            }
                        });
                    }),
            );
        }
        if !all_ids.is_empty() {
            let rm_ids = all_ids.clone();
            let w_rm = data.weak.clone();
            m = m
                .item(
                    PopupMenuItem::element(move |_, _| {
                        menu_row(i18n::t("ctx-remove-from-list"), "", p)
                    })
                    .icon(icon("x").small())
                    .on_click(move |_, _, cx| {
                        let _ = w_rm.update(cx, |s, cx| {
                            for &id in &rm_ids {
                                s.send(Request::Remove(id));
                            }
                            s.selected.clear();
                            s.selection_anchor = None;
                            cx.notify();
                        });
                    }),
                )
                .item(
                    PopupMenuItem::new(i18n::t("ctx-delete-selected"))
                        .danger()
                        .icon(icon("trash").small())
                        .on_click(move |_, w, cx| {
                            let _ = w_del
                                .update(cx, |s, cx| s.delete_ids_confirm(all_ids.clone(), w, cx));
                        }),
                );
        }
    }
    m
}

pub(crate) fn menu_row(
    label: impl Into<SharedString>,
    shortcut: &'static str,
    p: Palette,
) -> impl IntoElement {
    menu_row_enabled(label, shortcut, true, p)
}
pub(crate) fn menu_row_enabled(
    label: impl Into<SharedString>,
    shortcut: &'static str,
    enabled: bool,
    p: Palette,
) -> impl IntoElement {
    let label: SharedString = label.into();
    let fg = if enabled { p.text } else { p.dim.opacity(0.45) };
    let sc_fg = if enabled { p.dim } else { p.dim.opacity(0.35) };
    row()
        .w_full()
        .justify_between()
        .gap_4()
        .child(div().text_size(rem_px(13.)).text_color(fg).child(label))
        .when(!shortcut.is_empty(), |d| {
            d.child(
                caption(shortcut, p)
                    .text_size(rem_px(11.))
                    .text_color(sc_fg),
            )
        })
}
fn speed(v: f64) -> String {
    i18n::fmt_speed(v.abs())
}
#[derive(Default)]
pub struct Speed(pub HashMap<i64, f64>);
impl Render for Speed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(speed(self.0.values().sum::<f64>().max(0.0)))
    }
}
/// View-model driving ClipX's centralized 3-line download progress indicator.
#[derive(Clone, Debug, PartialEq)]
pub struct DownloadProgressModel {
    pub job_id: i64,
    pub state: State,
    pub progress: Progress,
    pub playlist: bool,
    pub priority: DownloadPriority,
    pub retry_in_secs: Option<u32>,
    pub retry_count: u32,
    pub max_retries: u32,
    pub known_size: Option<u64>,
    pub error: String,
    pub reduce: bool,
}

impl Default for DownloadProgressModel {
    fn default() -> Self {
        Self {
            job_id: 0,
            state: State::Queued,
            progress: Progress::default(),
            playlist: false,
            priority: DownloadPriority::Normal,
            retry_in_secs: None,
            retry_count: 0,
            max_retries: 0,
            known_size: None,
            error: String::new(),
            reduce: false,
        }
    }
}

impl DownloadProgressModel {
    pub fn from_job(job: &Job, progress: Progress, prefs: &Settings, reduce: bool) -> Self {
        Self {
            job_id: job.id,
            state: job.state,
            progress,
            playlist: job.playlist,
            priority: job.priority,
            retry_in_secs: job.retry_in_secs,
            retry_count: job.retry_count,
            max_retries: prefs.max_auto_retries,
            known_size: job.meta.size_bytes.or(job.format.bytes),
            error: job.error.clone(),
            reduce,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProgressBarMode {
    Determinate(f32),
    Indeterminate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgressMetricsText {
    pub percent: Option<String>,
    pub bytes: Option<String>,
    pub transfer: Option<String>,
}

pub fn progress_state_color(state: State, retrying: bool, p: Palette) -> Hsla {
    if retrying {
        return p.accent;
    }
    match state {
        State::Downloading => p.accent,
        State::Processing => p.info,
        State::Paused | State::Interrupted => p.paused,
        State::Completed => p.completed,
        State::Failed => p.failed,
        State::Cancelled => p.dim,
        State::Queued => p.queued,
    }
}

pub fn progress_bar_mode(model: &DownloadProgressModel) -> ProgressBarMode {
    if model.retry_in_secs.is_some() {
        return ProgressBarMode::Determinate(model.progress.fraction.clamp(0.0, 1.0));
    }
    match model.state {
        State::Completed => ProgressBarMode::Determinate(1.0),
        State::Queued => ProgressBarMode::Determinate(0.0),
        State::Processing => {
            if model.playlist
                && (model.progress.fraction > 0.0 || model.progress.total_bytes.is_some())
            {
                ProgressBarMode::Determinate(model.progress.fraction.clamp(0.0, 1.0))
            } else {
                ProgressBarMode::Indeterminate
            }
        }
        State::Downloading
        | State::Paused
        | State::Interrupted
        | State::Failed
        | State::Cancelled => ProgressBarMode::Determinate(model.progress.fraction.clamp(0.0, 1.0)),
    }
}

pub fn progress_animates_fraction(model: &DownloadProgressModel) -> bool {
    !model.reduce
        && model.retry_in_secs.is_none()
        && model.state == State::Downloading
        && matches!(progress_bar_mode(model), ProgressBarMode::Determinate(f) if f > 0.0)
}

pub fn format_eta(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

fn format_eta_left_for(locale: i18n::Locale, secs: u64) -> String {
    let t = format_eta(secs);
    if locale == i18n::current_locale() {
        i18n::t_args("progress-eta-left", &[("time", t.into())])
    } else {
        match locale {
            i18n::Locale::PtBr => format!("{t} restantes"),
            i18n::Locale::UkUa => format!("Залишилося {t}"),
            i18n::Locale::EnUs => format!("{t} left"),
        }
    }
}

/// Formats percentage, byte counts, and transfer stats (or failure snippet) purely from `model`.
pub fn format_progress_stats_for(
    model: &DownloadProgressModel,
    locale: i18n::Locale,
) -> ProgressMetricsText {
    let mode = progress_bar_mode(model);
    let percent = match model.state {
        State::Completed => Some(i18n::fmt_percent_for(locale, 100.0)),
        State::Queued | State::Cancelled => None,
        State::Processing => match mode {
            ProgressBarMode::Determinate(f) => Some(i18n::fmt_percent_for(locale, f * 100.0)),
            ProgressBarMode::Indeterminate => None,
        },
        State::Downloading | State::Paused | State::Interrupted | State::Failed => {
            if model.progress.total_bytes.is_some() || model.progress.fraction > 0.0 {
                Some(i18n::fmt_percent_for(
                    locale,
                    model.progress.fraction.clamp(0.0, 1.0) * 100.0,
                ))
            } else {
                None
            }
        }
    };
    let bytes = match model.state {
        State::Queued => None,
        State::Completed => model
            .known_size
            .or(model.progress.total_bytes)
            .or(model.progress.downloaded_bytes)
            .filter(|&n| n > 0)
            .map(|n| i18n::fmt_bytes_for(locale, n)),
        _ => match (model.progress.downloaded_bytes, model.progress.total_bytes) {
            (Some(dl), Some(total)) if total > 0 => Some(format!(
                "{} / {}",
                i18n::fmt_bytes_for(locale, dl),
                i18n::fmt_bytes_for(locale, total)
            )),
            (Some(dl), None) if dl > 0 => Some(i18n::fmt_bytes_for(locale, dl)),
            (None, Some(total)) if total > 0 => Some(i18n::fmt_bytes_for(locale, total)),
            _ => None,
        },
    };
    let transfer = if model.state == State::Downloading && model.retry_in_secs.is_none() {
        let mut parts = Vec::with_capacity(2);
        if model.progress.speed.is_finite() && model.progress.speed > 0.0 {
            parts.push(i18n::fmt_speed_for(locale, model.progress.speed));
        }
        if let Some(eta) = model.progress.eta {
            parts.push(format_eta_left_for(locale, eta));
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    } else if model.state == State::Failed && !model.error.trim().is_empty() {
        Some(model.error.trim().to_string())
    } else {
        None
    };
    ProgressMetricsText {
        percent,
        bytes,
        transfer,
    }
}

/// Centralized download progress block integrated inside media slots:
/// progress bar on top, followed by a single compact row aligned with both ends of the bar
/// (file size / transfer details left, percentage / priority / status indicator right).
pub fn render_download_progress(model: &DownloadProgressModel, p: Palette, cx: &App) -> AnyElement {
    use crate::media_slot::{
        INDETERMINATE_WIDTH, PROGRESS_BAR_HEIGHT, indeterminate_pill_left, progress_track_color,
    };

    let retrying = model.retry_in_secs.is_some();
    let accent_color = progress_state_color(model.state, retrying, p);
    let label_color = match model.state {
        State::Completed if !retrying => p.completed,
        State::Failed if !retrying => p.failed,
        _ => p.text_secondary,
    };
    let track_color = progress_track_color(p);
    let state_text = if let Some(secs) = model.retry_in_secs {
        i18n::t_args(
            "retry-attempt-status",
            &[
                ("attempt", model.retry_count.into()),
                ("max", model.max_retries.into()),
                ("secs", secs.into()),
            ],
        )
    } else {
        state_label(model.state)
    };
    let state_icon: AnyElement = if retrying {
        let ic = icon("rotate-cw").size(px(12.)).text_color(accent_color);
        crate::motion::spinner(ic, Duration::from_millis(1200))
    } else {
        let glyph = match model.state {
            State::Queued => "clock",
            State::Downloading => "arrow-down",
            State::Processing => "cog",
            State::Paused => "pause",
            State::Completed => "check",
            State::Failed | State::Interrupted => "circle-alert",
            State::Cancelled => "circle-x",
        };
        icon(glyph)
            .size(px(12.))
            .text_color(accent_color)
            .into_any_element()
    };

    let stats = format_progress_stats_for(model, i18n::current_locale());
    let mode = progress_bar_mode(model);
    let mono = mono_font(cx);

    let bar_fill: Option<AnyElement> = match mode {
        ProgressBarMode::Indeterminate => Some(
            crate::motion::essential_loop(
                Duration::from_millis(1600),
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .w(relative(INDETERMINATE_WIDTH))
                    .min_w(px(PROGRESS_BAR_HEIGHT))
                    .rounded_full()
                    .bg(accent_color),
                |d, t| d.left(relative(indeterminate_pill_left(t))),
            )
            .into_any_element(),
        ),
        ProgressBarMode::Determinate(fraction) => {
            let clamped = fraction.clamp(0.0, 1.0);
            if clamped >= 1.0 {
                Some(
                    div()
                        .h_full()
                        .w_full()
                        .rounded_full()
                        .bg(accent_color)
                        .into_any_element(),
                )
            } else if progress_animates_fraction(model) {
                Some(
                    div()
                        .h_full()
                        .min_w(px(PROGRESS_BAR_HEIGHT))
                        .rounded_full()
                        .bg(accent_color)
                        .with_spring(
                            ("dl-progress", model.job_id as usize),
                            link_bar_spring(clamped, false),
                            |d, t| d.w(relative(t.clamp(0.0, 1.0))),
                        )
                        .into_any_element(),
                )
            } else if clamped > 0.0 {
                Some(
                    div()
                        .h_full()
                        .min_w(px(PROGRESS_BAR_HEIGHT))
                        .w(relative(clamped))
                        .rounded_full()
                        .bg(accent_color)
                        .into_any_element(),
                )
            } else {
                None
            }
        }
    };

    let priority_el = (model.state != State::Completed
        && model.priority != DownloadPriority::Normal)
        .then(|| {
            let (glyph, color, tip_key) = match model.priority {
                DownloadPriority::High => ("arrow-up", p.accent, "priority-high-tooltip"),
                DownloadPriority::Low => ("arrow-down", p.dim, "priority-low-tooltip"),
                DownloadPriority::Normal => unreachable!(),
            };
            div()
                .id(("prio-ind", model.job_id as usize))
                .flex_shrink_0()
                .flex()
                .items_center()
                .tooltip(move |w, cx| {
                    crate::widgets::ClipxTooltip::new(i18n::t(tip_key)).build(w, cx)
                })
                .child(icon(glyph).size(px(11.)).text_color(color))
        });

    let is_failed = model.state == State::Failed && !retrying;
    let err_tip = (is_failed && !model.error.trim().is_empty()).then(|| model.error.clone());
    // Completed state already communicates 100% via the full green bar and status label.
    let display_percent = (model.state != State::Completed || retrying)
        .then_some(stats.percent)
        .flatten();
    let has_bytes = stats.bytes.is_some();
    let has_transfer = stats.transfer.is_some();

    col()
        .w_full()
        .min_w_0()
        .pt(px(7.))
        .gap(px(5.))
        .child(
            div()
                .relative()
                .w_full()
                .h(px(PROGRESS_BAR_HEIGHT))
                .rounded_full()
                .overflow_hidden()
                .bg(track_color)
                .when_some(bar_fill, |d, fill| d.child(fill)),
        )
        .child(
            row()
                .w_full()
                .min_w_0()
                .min_h(px(15.))
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    row()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(px(5.))
                        .when_some(stats.bytes, |d, b| {
                            d.child(
                                div()
                                    .flex_shrink_0()
                                    .font_family(mono.clone())
                                    .text_size(rem_px(11.))
                                    .text_color(p.dim)
                                    .child(b),
                            )
                        })
                        .when(has_bytes && has_transfer, |d| {
                            d.child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(rem_px(11.))
                                    .text_color(p.dim)
                                    .child("·"),
                            )
                        })
                        .when_some(stats.transfer, |d, text| {
                            let detail = div()
                                .min_w_0()
                                .truncate()
                                .text_size(rem_px(11.))
                                .text_color(if is_failed { p.failed } else { p.dim })
                                .when(!is_failed, |r| r.font_family(mono.clone()))
                                .child(text);
                            if let Some(tip) = err_tip {
                                d.child(
                                    detail
                                        .id(("dl-err", model.job_id as usize))
                                        .tooltip(crate::widgets::tooltip(tip)),
                                )
                            } else {
                                d.child(detail)
                            }
                        }),
                )
                .child(
                    row()
                        .flex_shrink_0()
                        .items_center()
                        .gap(px(5.))
                        .when_some(display_percent, |d, pct| {
                            d.child(
                                div()
                                    .flex_shrink_0()
                                    .font_family(mono.clone())
                                    .text_size(rem_px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_secondary)
                                    .child(pct),
                            )
                            .child(div().text_size(rem_px(11.)).text_color(p.dim).child("·"))
                        })
                        .when_some(priority_el, |d, el| d.child(el))
                        .child(state_icon)
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(rem_px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(label_color)
                                .child(state_text),
                        ),
                ),
        )
        .into_any_element()
}

#[derive(Default)]
pub struct Meter {
    pub model: DownloadProgressModel,
}
impl Render for Meter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_app(cx);
        let mut model = self.model.clone();
        model.reduce = cx
            .try_global::<AppController>()
            .is_some_and(|c| c.prefs.reduce)
            || cx.reduce_motion();
        render_download_progress(&model, p, cx)
    }
}
fn job_fallback_glyph(job: &Job) -> &'static str {
    if job.playlist {
        "list-video"
    } else if job.media_kind() == MediaKind::Audio {
        "music"
    } else {
        "film"
    }
}

/// Shared full-bleed 1:1 square thumbnail for Library media slots.
pub(crate) fn full_bleed_job_thumbnail(
    job: &Job,
    style: crate::media_slot::MediaSlotStyle,
    p: Palette,
    reduce: bool,
) -> AnyElement {
    let glyph = job_fallback_glyph(job);
    if job.state != State::Completed {
        return crate::media_slot::full_bleed_thumbnail(&job.thumbnail, glyph, style, p);
    }
    crate::media_slot::full_bleed_availability_thumbnail(
        ("deleted-thumbnail", job.id as usize),
        &job.thumbnail,
        glyph,
        job.availability == Availability::Deleted,
        style,
        reduce,
        p,
    )
}

/// Shared `Deleted` pill badge matching the main Library slots.
pub(crate) fn deleted_badge(id: impl Into<ElementId>, p: Palette) -> impl IntoElement {
    row()
        .id(id)
        .flex_shrink_0()
        .h(rem_px(18.))
        .px(px(5.))
        .gap(px(4.))
        .rounded(px(5.))
        .border_1()
        .border_color(p.deleted.opacity(0.28))
        .text_color(p.deleted)
        .text_size(rem_px(11.))
        .tooltip(|w, cx| {
            crate::widgets::ClipxTooltip::new(i18n::t("tip-deleted-file")).build(w, cx)
        })
        .child(icon("trash").size(px(11.)))
        .child(i18n::t("state-deleted"))
}

/// Shared title row for media slots across Library, History, Converter, and Compressor.
/// Removes both the type icon and its leading spacing completely when `show_type_icon`
/// is disabled, while preserving spacing before any trailing badge.
pub(crate) fn media_title_row(
    show_type_icon: bool,
    type_icon: AnyElement,
    title: AnyElement,
    trailing: Option<AnyElement>,
) -> Div {
    let mut r = row().w_full().min_w_0().items_center();
    if show_type_icon {
        r = r.child(div().flex_shrink_0().mr(px(6.)).child(type_icon));
    }
    r = r.child(title);
    if let Some(tr) = trailing {
        r = r.child(div().flex_shrink_0().ml(px(6.)).child(tr));
    }
    r
}

fn job_title(job: &Job, p: Palette, badge_id: &'static str, show_type_icon: bool) -> Div {
    let id = job.id as usize;
    let deleted = job.availability == Availability::Deleted;
    let (badge_icon, badge_tip) = job.media_badge();
    let type_icon = div()
        .id((badge_id, id))
        .flex_shrink_0()
        .text_color(if job.playlist { p.accent } else { p.dim })
        .tooltip(crate::widgets::tooltip(badge_tip.clone()))
        .child(icon(badge_icon).size(px(14.)))
        .into_any_element();
    let title = div()
        .min_w_0()
        .truncate()
        .font_weight(FontWeight::MEDIUM)
        .when_else(
            deleted,
            |d| d.line_through().text_color(p.dim),
            |d| d.flex_1(),
        )
        .child(job.name.clone())
        .into_any_element();
    let trailing = deleted.then(|| {
        row()
            .id(("deleted-badge", id))
            .flex_shrink_0()
            .h(rem_px(18.))
            .px(px(5.))
            .gap(px(4.))
            .rounded(px(5.))
            .border_1()
            .border_color(p.bad.opacity(0.28))
            .text_color(p.bad)
            .text_size(rem_px(11.))
            .tooltip(|w, cx| {
                crate::widgets::ClipxTooltip::new(i18n::t("tip-deleted-file")).build(w, cx)
            })
            .child(icon("trash").size(px(11.)))
            .child(i18n::t("state-deleted"))
            .into_any_element()
    });
    media_title_row(show_type_icon, type_icon, title, trailing)
}

impl Screen {
    pub(crate) fn matches_page(&self, j: &Job, page: Page) -> bool {
        match page {
            Page::Downloads => true,
            Page::Favorites => j.favorite && j.state == State::Completed,
            Page::History => {
                !j.history_hidden
                    && matches!(j.state, State::Completed | State::Failed | State::Cancelled)
            }
            Page::Converter
            | Page::Compressor
            | Page::Trimmer
            | Page::Terminal
            | Page::Settings => false,
        }
    }
    pub fn visible(&self, cx: &App) -> Vec<usize> {
        let query = if self.searching {
            self.search.read(cx).value().to_lowercase()
        } else {
            String::new()
        };
        let f = &self.filter;
        let mut indices: Vec<usize> = self
            .jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| {
                if !self.matches_page(j, self.page) {
                    return false;
                }
                if let Some(kind) = f.kind {
                    let matches_kind = match kind {
                        MediaTypeFilter::Playlist => j.playlist,
                        MediaTypeFilter::Video => !j.playlist && j.media_kind() == MediaKind::Video,
                        MediaTypeFilter::Audio => !j.playlist && j.media_kind() == MediaKind::Audio,
                        MediaTypeFilter::Other => !j.playlist && j.media_kind() == MediaKind::Other,
                    };
                    if !matches_kind {
                        return false;
                    }
                }
                if let Some(ref fmt) = f.format
                    && j.effective_extension().as_deref() != Some(fmt.as_str())
                {
                    return false;
                }
                if let Some(st) = f.state {
                    let matches_state = if st == State::Failed {
                        matches!(j.state, State::Failed | State::Interrupted)
                    } else {
                        j.state == st
                    };
                    if !matches_state {
                        return false;
                    }
                }
                if let Some(ref plat) = f.platform
                    && j.platform_name().as_deref() != Some(plat.as_str())
                {
                    return false;
                }
                if let Some(res) = f.resolution {
                    let h = j
                        .meta
                        .height
                        .or_else(|| (j.format.height > 0).then_some(j.format.height));
                    if h != Some(res) {
                        return false;
                    }
                }
                if self.page == Page::History && f.period != HistoryPeriod::All {
                    let now_secs = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .ok()
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    let ts = j.meta.completed_at.or(j.meta.created_at).unwrap_or(0);
                    let bucket = history_bucket(
                        clipx_platform::utc_to_local_secs(ts),
                        clipx_platform::utc_to_local_secs(now_secs),
                    );
                    let age = now_secs.saturating_sub(ts);
                    let ok = match f.period {
                        HistoryPeriod::All => true,
                        HistoryPeriod::Today => bucket == HistoryBucket::Today,
                        HistoryPeriod::Yesterday => bucket == HistoryBucket::Yesterday,
                        HistoryPeriod::Last7Days => age <= 7 * 86_400,
                        HistoryPeriod::Last30Days => age <= 30 * 86_400,
                        HistoryPeriod::Earlier => bucket == HistoryBucket::Earlier,
                    };
                    if !ok {
                        return false;
                    }
                }
                query.is_empty() || j.name.to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect();
        if !f.is_default() {
            indices.sort_by(|&a, &b| {
                let ja = &self.jobs[a];
                let jb = &self.jobs[b];
                let ord = match f.sort {
                    SortKey::Added => ja
                        .meta
                        .created_at
                        .unwrap_or(ja.id)
                        .cmp(&jb.meta.created_at.unwrap_or(jb.id)),
                    SortKey::Name => ja
                        .name
                        .to_ascii_lowercase()
                        .cmp(&jb.name.to_ascii_lowercase()),
                    SortKey::Size => {
                        let sa = if ja.playlist && ja.playlist_bytes > 0 {
                            ja.playlist_bytes
                        } else {
                            ja.meta.size_bytes.or(ja.format.bytes).unwrap_or(0)
                        };
                        let sb = if jb.playlist && jb.playlist_bytes > 0 {
                            jb.playlist_bytes
                        } else {
                            jb.meta.size_bytes.or(jb.format.bytes).unwrap_or(0)
                        };
                        sa.cmp(&sb)
                    }
                    SortKey::Duration => ja
                        .meta
                        .duration
                        .unwrap_or(0)
                        .cmp(&jb.meta.duration.unwrap_or(0)),
                };
                if f.ascending { ord } else { ord.reverse() }
            });
        }
        indices
    }
    pub fn navigate(&mut self, forward: bool, cx: &mut Context<Self>) {
        let indices = self.visible(cx);
        if indices.is_empty() {
            return;
        }
        let current = indices
            .iter()
            .position(|&i| self.selected.contains(&self.jobs[i].id));
        let index = current
            .map(|i| {
                if forward {
                    (i + 1).min(indices.len() - 1)
                } else {
                    i.saturating_sub(1)
                }
            })
            .unwrap_or_default();
        self.selected = HashSet::from([self.jobs[indices[index]].id]);
        self.selection_anchor = Some(self.jobs[indices[index]].id);
        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        cx.notify()
    }
    fn handle_item_click(
        &mut self,
        id: i64,
        ev: &ClickEvent,
        allow_open: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mods = ev.modifiers();
        let ctrl = mods.control || mods.platform;
        let shift = mods.shift;
        if shift {
            let visible_ids: Vec<i64> = self
                .visible(cx)
                .into_iter()
                .map(|i| self.jobs[i].id)
                .collect();
            if let Some(anchor) = self.selection_anchor
                && let (Some(a), Some(b)) = (
                    visible_ids.iter().position(|&x| x == anchor),
                    visible_ids.iter().position(|&x| x == id),
                )
            {
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                if !ctrl {
                    self.selected.clear();
                }
                for &vid in &visible_ids[lo..=hi] {
                    self.selected.insert(vid);
                }
            } else {
                self.selected = HashSet::from([id]);
                self.selection_anchor = Some(id);
            }
        } else if ctrl {
            if !self.selected.remove(&id) {
                self.selected.insert(id);
            }
            self.selection_anchor = Some(id);
        } else {
            self.selected = HashSet::from([id]);
            self.selection_anchor = Some(id);
            if allow_open && ev.click_count() == 2 && self.prefs.open_on_double_click {
                let key = (
                    if self.page == Page::History {
                        "history"
                    } else {
                        "job"
                    },
                    id,
                );
                self.open_completed_job_with_spinner(key, id, w, cx);
            }
        }
        w.focus(&self.focus, cx);
        cx.notify();
    }
    fn multi_menu_data(&self, from_history: bool, p: Palette, cx: &Context<Self>) -> MultiMenuData {
        let mut pause_ids = Vec::new();
        let mut resume_ids = Vec::new();
        let mut retry_ids = Vec::new();
        let mut urls = Vec::new();
        let mut all_ids = Vec::new();
        let mut queued_ids = Vec::new();
        let mut priority_ids = Vec::new();
        let mut fav_add_ids = Vec::new();
        let mut fav_rm_ids = Vec::new();
        let mut common_priority: Option<Option<DownloadPriority>> = None;
        for j in &self.jobs {
            if !self.selected.contains(&j.id) {
                continue;
            }
            if j.favorite {
                fav_rm_ids.push(j.id);
            } else if j.state == State::Completed && !j.missing() {
                fav_add_ids.push(j.id);
            }
            if !j.missing() && j.state != State::Completed {
                priority_ids.push(j.id);
                common_priority = Some(match common_priority {
                    None => Some(j.priority),
                    Some(Some(prev)) if prev == j.priority => Some(prev),
                    _ => None,
                });
            }
            if j.state == State::Queued {
                queued_ids.push(j.id);
            } else if !j.missing() || from_history {
                all_ids.push(j.id);
            }
            match j.state {
                State::Queued | State::Downloading | State::Processing => pause_ids.push(j.id),
                State::Paused | State::Interrupted => resume_ids.push(j.id),
                State::Failed | State::Cancelled => retry_ids.push(j.id),
                State::Completed => {}
            }
            if !j.url.is_empty() {
                urls.push(j.url.clone());
            }
        }
        MultiMenuData {
            queued_ids,
            priority_ids,
            common_priority: common_priority.flatten(),
            fav_add_ids,
            fav_rm_ids,
            from_history,
            pause_ids,
            resume_ids,
            retry_ids,
            urls,
            all_ids,
            handle: self.focus.clone(),
            weak: cx.weak_entity(),
            p,
        }
    }
    pub fn copy(&self, cx: &mut App) {
        let urls = self
            .jobs
            .iter()
            .filter(|j| self.selected.contains(&j.id))
            .map(|j| j.url.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if !urls.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(urls))
        }
    }
    pub fn clear_history_confirm(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self
            .jobs
            .iter()
            .any(|j| self.matches_page(j, Page::History))
        {
            return;
        }
        let tx = self.tx.clone();
        w.open_dialog(cx, move |dialog, _, _| {
            let tx = tx.clone();
            let confirm = move || {
                let _ = tx.try_send(Request::ClearHistory);
            };
            let enter = confirm.clone();
            dialog
                .centered()
                .w(px(430.))
                .title(i18n::t("dialog-clear-history-title"))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .whitespace_normal()
                        .child(i18n::t("dialog-clear-history-desc")),
                )
                .on_ok(move |_, _, _| {
                    enter();
                    true
                })
                .footer(
                    row()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("cancel-clear-history")
                                .ghost()
                                .label(i18n::t("action-cancel"))
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-clear-history")
                                .danger()
                                .label(i18n::t("dialog-clear-history-confirm"))
                                .on_click(move |_, w, cx| {
                                    confirm();
                                    w.close_dialog(cx)
                                }),
                        ),
                )
        });
    }
    pub fn remove(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            return;
        }
        if self.page == Page::History {
            for id in self.selected.drain().collect::<Vec<_>>() {
                self.send(Request::RemoveFromHistory(id));
            }
            self.selection_anchor = None;
            cx.notify();
            return;
        }
        let ids: Vec<i64> = self.selected.iter().copied().collect();
        for job in &self.jobs {
            if self.selected.contains(&job.id) && job.state == State::Queued {
                self.send(Request::RemoveQueued(job.id));
            }
        }
        self.delete_ids_confirm(ids, w, cx);
    }
    pub fn delete_file_confirm(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        self.delete_ids_confirm(vec![id], w, cx);
    }
    pub fn delete_ids_confirm(&mut self, ids: Vec<i64>, w: &mut Window, cx: &mut Context<Self>) {
        let targets: Vec<&Job> = self
            .jobs
            .iter()
            .filter(|j| ids.contains(&j.id) && !j.missing() && j.state != State::Queued)
            .collect();
        if targets.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        let (title, body_text, confirm_label, target_ids) = if targets.len() == 1 {
            let job = targets[0];
            let name = job.name.clone();
            let is_playlist = job.playlist;
            let pl_file_count = if !job.playlist_files.is_empty() {
                job.playlist_files.len()
            } else {
                job.playlist_done
            };
            let title = i18n::t(if is_playlist {
                "dialog-delete-playlist-title"
            } else {
                "dialog-delete-title"
            });
            let body_text = if is_playlist {
                i18n::t_args(
                    "dialog-delete-playlist-desc",
                    &[
                        ("count", pl_file_count.into()),
                        ("title", name.as_str().into()),
                    ],
                )
            } else {
                i18n::t_args(
                    "dialog-delete-file-desc",
                    &[("title", name.as_str().into())],
                )
            };
            let confirm_label = i18n::t(if is_playlist {
                "dialog-delete-playlist-confirm"
            } else {
                "dialog-delete-confirm"
            });
            (title, body_text, confirm_label, vec![job.id])
        } else {
            let playlists = targets.iter().filter(|j| j.playlist).count();
            let files = targets.len() - playlists;
            let total = targets.len();
            let title = i18n::t_args("dialog-delete-multi-title", &[("count", total.into())]);
            let body_text = match (files, playlists) {
                (f, 0) => i18n::t_args("dialog-delete-multi-files-only", &[("files", f.into())]),
                (0, pl) => i18n::t_args(
                    "dialog-delete-multi-playlists-only",
                    &[("playlists", pl.into())],
                ),
                (f, pl) => i18n::t_args(
                    "dialog-delete-multi-mixed",
                    &[("files", f.into()), ("playlists", pl.into())],
                ),
            };
            let confirm_label = i18n::t("dialog-delete-multi-confirm");
            let t_ids: Vec<i64> = targets.iter().map(|j| j.id).collect();
            (title, body_text, confirm_label, t_ids)
        };
        let weak = cx.weak_entity();
        w.open_dialog(cx, move |dialog, _, _| {
            let tx = tx.clone();
            let t_ids = target_ids.clone();
            let w_clear = weak.clone();
            let confirm = move |cx: &mut App| {
                for id in &t_ids {
                    let _ = tx.try_send(Request::DeleteFile(*id));
                }
                let _ = w_clear.update(cx, |s, cx| {
                    for id in &t_ids {
                        s.selected.remove(id);
                    }
                    if s.selected.is_empty() {
                        s.selection_anchor = None;
                    }
                    cx.notify();
                });
            };
            let enter = confirm.clone();
            let title_str = title.clone();
            let body_str = body_text.clone();
            let btn_str = confirm_label.clone();
            dialog
                .centered()
                .w(px(430.))
                .title(title_str)
                .child(div().w_full().min_w_0().whitespace_normal().child(body_str))
                .on_ok(move |_, _, cx| {
                    enter(cx);
                    true
                })
                .footer(
                    row()
                        .justify_end()
                        .child(
                            Button::new("cancel-del-file")
                                .ghost()
                                .label(i18n::t("action-cancel"))
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-del-file")
                                .danger()
                                .label(btn_str)
                                .on_click(move |_, w, cx| {
                                    confirm(cx);
                                    w.close_dialog(cx)
                                }),
                        ),
                )
        });
    }
    pub fn show_properties(&self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        let Some(j) = self.jobs.iter().find(|j| j.id == id).cloned() else {
            return;
        };
        let p = Palette::for_app(cx);
        let is_audio = j.media_kind() == MediaKind::Audio;
        let codecs = {
            let vc = if is_audio {
                ""
            } else if !j.meta.video_codec.is_empty() {
                j.meta.video_codec.as_str()
            } else {
                j.format.vcodec.as_str()
            };
            let ac = if !j.meta.audio_codec.is_empty() {
                j.meta.audio_codec.as_str()
            } else {
                j.format.acodec.as_str()
            };
            match (vc.is_empty(), ac.is_empty()) {
                (false, false) => format!("{} / {}", vc.to_uppercase(), ac.to_uppercase()),
                (false, true) => vc.to_uppercase(),
                (true, false) => ac.to_uppercase(),
                (true, true) => "—".into(),
            }
        };
        let res = if is_audio {
            "—".into()
        } else {
            j.meta
                .height
                .or_else(|| (j.format.height > 0).then_some(j.format.height))
                .map(|h| format!("{h}p"))
                .unwrap_or_else(|| "—".into())
        };
        let fps = if is_audio {
            "—".into()
        } else {
            j.meta
                .fps
                .or(j.format.fps)
                .map(|f| format!("{f:.1} FPS"))
                .unwrap_or_else(|| "—".into())
        };
        let bitrate = j
            .meta
            .bitrate_kbps
            .or(j.format.bitrate_kbps)
            .map(|b| format!("{b} kbps"))
            .unwrap_or_else(|| "—".into());
        let duration = j
            .meta
            .duration
            .filter(|&d| d > 0)
            .map(time)
            .unwrap_or_else(|| "—".into());
        let body_is_playlist = j.playlist;
        let folder_path = j.folder.display().to_string();
        let size_bytes = if j.playlist && j.playlist_bytes > 0 {
            Some(j.playlist_bytes)
        } else {
            j.meta.size_bytes.or(j.format.bytes)
        };
        let size = size_bytes
            .filter(|&s| s > 0)
            .map(format_bytes)
            .unwrap_or_else(|| "—".into());
        let file_path = if j.file.as_os_str().is_empty() {
            folder_path.clone()
        } else {
            j.file.display().to_string()
        };
        let created = j
            .meta
            .created_at
            .map(format_timestamp)
            .unwrap_or_else(|| "—".into());
        let completed = j
            .meta
            .completed_at
            .map(format_timestamp)
            .unwrap_or_else(|| "—".into());
        let state_text = job_status(&j);
        let platform = detect_platform(&j.url);
        let platform_text = j.platform_name().unwrap_or_else(|| "—".into());
        let platform_icon = platform.map_or("icons/link.svg", |info| info.icon_path);
        let author = if j.meta.author.is_empty() {
            "—".to_string()
        } else {
            j.meta.author.clone()
        };

        w.open_dialog(cx, move |dialog, _, cx| {
            let mono = mono_font(cx);
            let copy_button = |id_suffix: &'static str, val: String| {
                crate::widgets::with_tooltip(
                    SharedString::from(format!("tip-copy-prop-{id_suffix}")),
                    i18n::t("tip-copy-value"),
                    tool_plain(SharedString::from(format!("copy-prop-{id_suffix}")), "copy")
                        .xsmall()
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(val.clone()))
                        }),
                )
            };
            let prop_label = |label_key: &'static str| {
                caption(i18n::t(label_key), p).w(rems(10.)).flex_shrink_0()
            };
            // Technical values use the monospace family; prose values keep the UI font.
            let prop_row = |label_key: &'static str, v: String, technical: bool| {
                row()
                    .w_full()
                    .items_start()
                    .gap_3()
                    .child(prop_label(label_key))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(technical, |d| d.font_family(mono.clone()))
                            .text_size(rem_px(12.))
                            .text_color(p.text)
                            .child(v),
                    )
            };
            let path_row = |id_suffix: &'static str, label_key: &'static str, v: String| {
                prop_row(label_key, v.clone(), true).child(copy_button(id_suffix, v))
            };
            let url = j.url.clone();
            let url_row = row()
                .w_full()
                .items_start()
                .gap_3()
                .child(prop_label("props-field-url"))
                .child(
                    row()
                        .id("props-source-url")
                        .flex_1()
                        .min_w_0()
                        .items_start()
                        .gap(px(6.))
                        .cursor_pointer()
                        .text_color(p.accent)
                        .hover(|d| d.text_color(p.text))
                        .on_click(move |_, _, _| clipx_platform::open_web_url(url.clone()))
                        .child(
                            Icon::default()
                                .path(platform_icon)
                                .size(px(14.))
                                .mt(px(1.))
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_family(mono.clone())
                                .text_size(rem_px(12.))
                                .underline()
                                .child(j.url.clone()),
                        ),
                )
                .child(copy_button("url", j.url.clone()));
            let section = |title_key: &'static str, separated: bool| {
                col()
                    .w_full()
                    .flex_shrink_0()
                    .gap(px(7.))
                    .when(separated, |d| {
                        d.pt_3().border_t_1().border_color(p.line.opacity(0.55))
                    })
                    .child(
                        div()
                            .text_size(rem_px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.dim)
                            .child(i18n::t(title_key).to_uppercase()),
                    )
            };

            let header_style = crate::media_slot::MediaSlotSize::Regular.style();
            let header = crate::media_slot::media_slot_list_row_interactive(
                ("props-header", j.id as usize),
                header_style,
                false,
                false,
                p,
            )
            .border_t_1()
            .child(full_bleed_job_thumbnail(&j, header_style, p, true))
            .child(crate::media_slot::media_slot_content(
                header_style,
                col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(5.))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .line_clamp(2)
                            .text_size(rem_px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(j.name.clone()),
                    )
                    .child(
                        row()
                            .w_full()
                            .min_w_0()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                Icon::default()
                                    .path(platform_icon)
                                    .size(px(13.))
                                    .flex_shrink_0()
                                    .text_color(p.accent),
                            )
                            .child(caption(platform_text.clone(), p).truncate())
                            .child(caption("·", p))
                            .child(caption(state_text.clone(), p).flex_shrink_0()),
                    ),
                None,
            ));

            let general = section("props-section-general", false)
                .child(prop_row(
                    "props-field-platform",
                    platform_text.clone(),
                    false,
                ))
                .child(prop_row("props-field-author", author.clone(), false))
                .child(url_row);

            let mut media = section("props-section-media", true).child(prop_row(
                "props-field-format",
                j.output.to_uppercase(),
                true,
            ));
            if body_is_playlist {
                let target = j.target_playlist_count();
                let is_partial = j.playlist_selected_count > 0
                    && j.playlist_total > 0
                    && j.playlist_selected_count < j.playlist_total;
                media = media
                    .child(prop_row(
                        "props-field-total-videos",
                        if j.playlist_total > 0 {
                            j.playlist_total.to_string()
                        } else {
                            "—".into()
                        },
                        true,
                    ))
                    .when(is_partial, |d| {
                        d.child(prop_row(
                            "props-field-selected-videos",
                            j.playlist_selected_count.to_string(),
                            true,
                        ))
                    })
                    .child(prop_row(
                        "props-field-completed-videos",
                        if target > 0 {
                            format!("{}/{target}", j.playlist_done)
                        } else {
                            j.playlist_done.to_string()
                        },
                        true,
                    ))
                    .child(prop_row(
                        "props-field-failed-videos",
                        j.playlist_failed.to_string(),
                        true,
                    ));
            } else {
                media = media
                    .child(prop_row("props-field-codecs", codecs.clone(), true))
                    .when(!is_audio, |d| {
                        d.child(prop_row("props-field-resolution", res.clone(), true))
                            .child(prop_row("props-field-fps", fps.clone(), true))
                    })
                    .child(prop_row("props-field-bitrate", bitrate.clone(), true))
                    .child(prop_row("props-field-duration", duration.clone(), true));
            }

            let file = section("props-section-file", true);
            let file = if body_is_playlist {
                file.child(prop_row("props-field-total-size", size.clone(), true))
                    .child(path_row(
                        "folder",
                        "props-field-folder",
                        folder_path.clone(),
                    ))
            } else {
                file.child(prop_row("props-field-size", size.clone(), true))
                    .child(path_row("file", "props-field-path", file_path.clone()))
            };

            let dates = section("props-section-dates", true)
                .child(prop_row("props-field-added", created.clone(), true))
                .child(prop_row("props-field-completed", completed.clone(), true));

            dialog
                .centered()
                .w(px(540.))
                .title(i18n::t("props-title"))
                .child(
                    col()
                        .w_full()
                        .gap_3()
                        .child(header)
                        .child(general)
                        .child(media)
                        .child(file)
                        .child(dates),
                )
                .footer(
                    row().justify_end().child(
                        Button::new("close-props")
                            .ghost()
                            .label(i18n::t("action-close"))
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                    ),
                )
        });
    }
    pub fn edit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.selected.len() != 1 {
            return;
        }
        if let Some(j) = self
            .jobs
            .iter()
            .find(|j| self.selected.contains(&j.id) && !j.state.running() && !j.missing())
        {
            self.editing = Some(j.id);
            set(&self.rename, j.name.clone(), w, cx);
            focus(&self.rename, w, cx);
            cx.notify()
        }
    }
    pub(crate) fn meter_model(
        job: &Job,
        progress: Progress,
        prefs: &Settings,
    ) -> DownloadProgressModel {
        DownloadProgressModel::from_job(job, progress, prefs, prefs.reduce)
    }
    fn item(&self, j: &Job, p: Palette, cx: &Context<Self>) -> AnyElement {
        let id = j.id;
        let selected = self.selected.contains(&id);
        let done = j.state == State::Completed;
        let failed = j.state == State::Failed;
        let editing = self.editing == Some(id);
        let stopped = j.state.retryable();
        let mut info = col().flex_1().min_w_0().gap(px(2.));
        if editing {
            info = info.child(clipboard::input(
                &self.rename,
                Input::new(&self.rename).small(),
            ))
        } else {
            info = info.child(job_title(
                j,
                p,
                "media-badge",
                self.prefs.metadata.show_type_icons,
            ));
        }
        let deleted = j.availability == Availability::Deleted;
        let meta_line = metadata_summary(j, &self.prefs.metadata);
        let full_meta_tooltip = metadata_summary(j, &MetadataPrefs::default());
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let show_completed_progress = done
            && !deleted
            && !j.missing()
            && j.meta
                .completed_at
                .map(|ts| now_secs.saturating_sub(ts) < 5)
                .unwrap_or(false);
        let show_progress_block = !done || show_completed_progress;
        let show_meta_status = done && !deleted && j.missing();
        let priority = j.priority;
        let playlist_counter = if j.playlist && j.state != State::Queued {
            if done {
                let actual_count = if !j.playlist_files.is_empty() {
                    j.playlist_files.len()
                } else {
                    j.playlist_done
                };
                (actual_count > 0).then(|| {
                    i18n::t_args("playlist-items-count", &[("count", actual_count.into())])
                })
            } else {
                let target = j.target_playlist_count();
                if target > 0 {
                    if j.playlist_selected_count > 0
                        && j.playlist_total > 0
                        && j.playlist_selected_count < j.playlist_total
                    {
                        Some(i18n::t_args(
                            "playlist-partial-count",
                            &[
                                ("done", j.playlist_done.into()),
                                ("selected", j.playlist_selected_count.into()),
                                ("total", j.playlist_total.into()),
                            ],
                        ))
                    } else {
                        Some(format!("{}/{target}", j.playlist_done))
                    }
                } else if j.playlist_done > 0 {
                    Some(j.playlist_done.to_string())
                } else {
                    None
                }
            }
        } else {
            None
        };
        let has_meta = !meta_line.is_empty();
        let fav_indicator = j.favorite.then(|| {
            div()
                .id(("fav-ind", id as usize))
                .flex_shrink_0()
                .flex()
                .items_center()
                .tooltip(crate::widgets::tooltip(i18n::t("tip-favorited")))
                .child(icon("star-filled").size(px(12.)).text_color(p.accent))
        });
        if fav_indicator.is_some() || playlist_counter.is_some() || has_meta || show_meta_status {
            info = info.child(
                row()
                    .min_w_0()
                    .gap(px(6.))
                    .when_some(fav_indicator, |d, star| d.child(star))
                    .when_some(playlist_counter, |d, count_str| {
                        d.child(
                            caption(count_str, p)
                                .flex_shrink_0()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text),
                        )
                        .when(has_meta || show_meta_status, |d| {
                            d.child(caption("·", p).flex_shrink_0())
                        })
                    })
                    .when(has_meta, |d| {
                        let tip = full_meta_tooltip.clone();
                        d.child(
                            caption(meta_line, p)
                                .when(deleted, |d| d.opacity(0.86))
                                .id(("meta", id as usize))
                                .min_w_0()
                                .when(!tip.is_empty(), |c| {
                                    c.tooltip(crate::widgets::tooltip(tip.clone()))
                                }),
                        )
                        .when(show_meta_status, |d| {
                            d.child(caption("·", p).flex_shrink_0())
                        })
                    })
                    .when(show_meta_status, |d| {
                        d.child(
                            row()
                                .flex_shrink_0()
                                .gap(px(4.))
                                .child(icon("circle-alert").size(px(11.)).text_color(p.dim))
                                .child(caption(job_status(j), p).text_color(p.dim)),
                        )
                    }),
            );
        }
        if show_progress_block {
            if j.state == State::Downloading
                && let Some(meter) = self.meters.get(&id)
            {
                info = info.child(meter.clone());
            } else {
                let last_progress = self
                    .meters
                    .get(&id)
                    .map(|m| m.read(cx).model.progress)
                    .unwrap_or_default();
                let reduce = self.prefs.reduce || cx.reduce_motion();
                let model = DownloadProgressModel::from_job(j, last_progress, &self.prefs, reduce);
                info = info.child(render_download_progress(&model, p, cx));
            }
        }
        let weak = cx.weak_entity();
        let state = j.state;
        let url = j.url.clone();
        let title_str = j.name.clone();
        let is_fav_job = j.favorite;
        let file_path_str = if j.file.as_os_str().is_empty() {
            j.folder.display().to_string()
        } else {
            j.file.display().to_string()
        };
        let folder_for_menu = j.folder.clone();
        let handle = self.focus.clone();
        let error = j.error.clone();
        let error_for_menu = j.error.clone();
        let has_retry_timer = j.retry_in_secs.is_some();
        let enter_enabled = self.prefs.open_on_enter;
        let mut actions = row()
            .id(("job-actions", id as usize))
            .gap(px(4.))
            .flex_shrink_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation());
        let is_playlist = j.playlist;
        let missing = j.missing();
        if done {
            actions = self.completed_action_buttons(j, false, p, cx);
        } else {
            let btn_variant = slot_action_variant(p, cx);
            let act_btn = |btn_id: &'static str, glyph: &'static str, tip: String| {
                let inner = Button::new(btn_id)
                    .custom(btn_variant)
                    .size(px(30.))
                    .rounded(px(7.))
                    .icon(icon(glyph).size(px(16.)));
                crate::widgets::with_tooltip(
                    SharedString::from(format!("tip-{btn_id}")),
                    tip,
                    inner,
                )
            };
            if failed {
                actions = actions.child(
                    act_btn("details", "info", i18n::t("tip-view-error")).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.error = error.clone();
                            cx.notify()
                        },
                    )),
                )
            }
            actions = actions.child(
                act_btn(
                    "pause",
                    if stopped { "play" } else { "pause" },
                    if stopped {
                        i18n::t("tip-resume-retry")
                    } else {
                        i18n::t("tip-pause-download")
                    },
                )
                .on_click(cx.listener(move |s, _, _, _| {
                    s.send(if stopped {
                        Request::Resume(id)
                    } else {
                        Request::Pause(id)
                    })
                })),
            );
            if j.state.running() || j.state == State::Queued {
                actions = actions.child(
                    act_btn("cancel-job", "circle-stop", i18n::t("tip-cancel-download"))
                        .on_click(cx.listener(move |s, _, _, _| s.send(Request::Cancel(id)))),
                );
            }
            if state == State::Queued {
                actions = actions.child(
                    act_btn("remove-queued", "trash", i18n::t("ctx-remove-queued"))
                        .on_click(cx.listener(move |s, _, _, _| s.send(Request::RemoveQueued(id)))),
                );
            } else {
                let del_tip = i18n::t(if is_playlist {
                    "ctx-delete-playlist"
                } else {
                    "ctx-delete-file"
                });
                actions = actions
                    .child(act_btn("delete-job", "trash", del_tip).on_click(
                        cx.listener(move |s, _, w, cx| s.delete_file_confirm(id, w, cx)),
                    ));
            }
        }
        let multi_ctx = (!j.missing() && self.selected.len() > 1 && selected)
            .then(|| self.multi_menu_data(false, p, cx));
        let slot_style = crate::media_slot::MediaSlotSize::Regular.style();
        let can_open_overlay = done && !missing && !is_playlist;
        let overlay_loading = self.opening_media_slots.contains(&("job", id));
        let overlay_visible =
            overlay_loading || selected || self.hovered_media_slot == Some(("job", id));
        let play_glyph = if j.media_kind() == MediaKind::Other {
            "external-link"
        } else {
            "play-filled"
        };
        let weak_open = weak.clone();
        let thumb_el = crate::media_slot::thumbnail_with_overlay(
            full_bleed_job_thumbnail(j, slot_style, p, self.prefs.reduce),
            slot_style,
            can_open_overlay.then(|| {
                crate::media_slot::thumbnail_play_overlay(
                    ("job-play-overlay", id as usize),
                    ("play-ov", id as usize),
                    play_glyph,
                    i18n::t("tip-open-file"),
                    slot_style,
                    overlay_visible,
                    overlay_loading,
                    self.prefs.reduce,
                    move |_, w, cx| {
                        let _ = weak_open.update(cx, |s, cx| {
                            s.open_completed_job_with_spinner(("job", id), id, w, cx);
                        });
                    },
                )
            }),
        );
        let slot =
            crate::media_slot::media_slot_list_row(("job", id as usize), slot_style, selected, p)
                .on_hover(cx.listener(move |s, hovered: &bool, _, cx| {
                    if *hovered {
                        s.hovered_media_slot = Some(("job", id));
                        cx.notify();
                    } else if s.hovered_media_slot == Some(("job", id)) {
                        s.hovered_media_slot = None;
                        cx.notify();
                    }
                }))
                .when(!editing, |d| {
                    d.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |s, _, w, cx| {
                            if !s.selected.contains(&id) {
                                s.selected = HashSet::from([id]);
                                s.selection_anchor = Some(id);
                                w.focus(&s.focus, cx);
                                cx.notify();
                            }
                        }),
                    )
                    .on_click(cx.listener(move |s, ev: &ClickEvent, w, cx| {
                        cx.stop_propagation();
                        s.handle_item_click(id, ev, true, w, cx);
                    }))
                })
                .child(thumb_el)
                .child(crate::media_slot::media_slot_content(
                    slot_style,
                    info,
                    Some(actions.into_any_element()),
                ));
        let line = slot.context_menu(move |menu, window, cx| {
            if let Some(ref multi) = multi_ctx {
                return populate_multi_menu(menu, multi, window, cx);
            }
            let mut m = menu.action_context(handle.clone()).min_w(px(230.));
            match state {
                State::Completed => {
                    let data = CompletedMenuData {
                        missing,
                        id,
                        is_playlist,
                        favorite: is_fav_job,
                        from_history: false,
                        enter_enabled,
                        url: url.clone(),
                        title: title_str.clone(),
                        file_path: file_path_str.clone(),
                        folder: folder_for_menu.clone(),
                        handle: handle.clone(),
                        weak: weak.clone(),
                        p,
                    };
                    m = populate_completed_menu(m, &data, window, cx);
                }
                State::Downloading | State::Processing => {
                    let w_pause = weak.clone();
                    let w_cancel = weak.clone();
                    let w_props = weak.clone();
                    let tools_cfg = ToolsMenuData {
                        id,
                        can_terminal: true,
                        can_convert: false,
                        can_compress: false,
                        can_trim: false,
                        file_path: PathBuf::new(),
                        weak: weak.clone(),
                        p,
                    };
                    let u1 = url.clone();
                    let u2 = url.clone();
                    m = m
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-pause"), "", p)
                            })
                            .icon(icon("pause").small())
                            .accessibility_label(i18n::t("ctx-pause"))
                            .on_click(move |_, _, cx| {
                                let _ = w_pause.update(cx, |s, _| s.send(Request::Pause(id)));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-cancel"), "", p)
                            })
                            .icon(icon("circle-stop").small())
                            .accessibility_label(i18n::t("ctx-cancel"))
                            .on_click(move |_, _, cx| {
                                let _ = w_cancel.update(cx, |s, _| s.send(Request::Cancel(id)));
                            }),
                        );
                    m = priority_submenu(m, vec![id], Some(priority), weak.clone(), p, window, cx);
                    m = m
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-copy-url"), "Ctrl+C", p)
                            })
                            .icon(icon("copy").small())
                            .accessibility_label(i18n::t("ctx-copy-url"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(u1.clone()))
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-open-source"), "", p)
                            })
                            .icon(icon("external-link").small())
                            .accessibility_label(i18n::t("ctx-open-source"))
                            .on_click(move |_, _, _| clipx_platform::open(u2.clone().into())),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-properties"), "Alt+Enter", p)
                            })
                            .icon(icon("info").small())
                            .accessibility_label(i18n::t("ctx-properties"))
                            .on_click(move |_, w, cx| {
                                let _ = w_props.update(cx, |s, cx| s.show_properties(id, w, cx));
                            }),
                        );
                    m = tools_submenu(m, tools_cfg, window, cx);
                }
                State::Queued => {
                    let w_start = weak.clone();
                    let w_up = weak.clone();
                    let w_down = weak.clone();
                    let w_props = weak.clone();
                    let w_pause = weak.clone();
                    let w_cancel = weak.clone();
                    let w_remove = weak.clone();
                    let u1 = url.clone();
                    m = m
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-start-now"), "", p)
                            })
                            .icon(icon("play").small())
                            .accessibility_label(i18n::t("ctx-start-now"))
                            .on_click(move |_, _, cx| {
                                let _ = w_start.update(cx, |s, _| s.send(Request::StartNow(id)));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-move-up"), "", p)
                            })
                            .icon(icon("chevron-up").small())
                            .accessibility_label(i18n::t("ctx-move-up"))
                            .on_click(move |_, _, cx| {
                                let _ = w_up.update(cx, |s, _| s.send(Request::MoveQueue(id, -1)));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-move-down"), "", p)
                            })
                            .icon(icon("chevron-down").small())
                            .accessibility_label(i18n::t("ctx-move-down"))
                            .on_click(move |_, _, cx| {
                                let _ = w_down.update(cx, |s, _| s.send(Request::MoveQueue(id, 1)));
                            }),
                        );
                    m = priority_submenu(m, vec![id], Some(priority), weak.clone(), p, window, cx);
                    m = m
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-copy-url"), "Ctrl+C", p)
                            })
                            .icon(icon("copy").small())
                            .accessibility_label(i18n::t("ctx-copy-url"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(u1.clone()))
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-properties"), "Alt+Enter", p)
                            })
                            .icon(icon("info").small())
                            .accessibility_label(i18n::t("ctx-properties"))
                            .on_click(move |_, w, cx| {
                                let _ = w_props.update(cx, |s, cx| s.show_properties(id, w, cx));
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(i18n::t("ctx-pause"))
                                .icon(icon("pause").small())
                                .on_click(move |_, _, cx| {
                                    let _ = w_pause.update(cx, |s, _| s.send(Request::Pause(id)));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(i18n::t("ctx-cancel"))
                                .icon(icon("circle-stop").small())
                                .on_click(move |_, _, cx| {
                                    let _ = w_cancel.update(cx, |s, _| s.send(Request::Cancel(id)));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(i18n::t("ctx-remove-queued"))
                                .danger()
                                .icon(icon("trash").small())
                                .on_click(move |_, _, cx| {
                                    let _ = w_remove
                                        .update(cx, |s, _| s.send(Request::RemoveQueued(id)));
                                }),
                        );
                }
                State::Failed | State::Interrupted | State::Paused | State::Cancelled => {
                    let data = StoppedMenuData {
                        id,
                        state,
                        priority,
                        is_playlist,
                        from_history: false,
                        has_retry_timer,
                        url: url.clone(),
                        error_msg: error_for_menu.clone(),
                        handle: handle.clone(),
                        weak: weak.clone(),
                        p,
                    };
                    m = populate_stopped_menu(m, &data, window, cx);
                }
            }
            m
        });
        crate::media_slot::media_slot_wrapper(line).into_any_element()
    }
    pub fn list(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let indices = self.visible(cx);
        if indices.is_empty() {
            let (glyph, title, hint) = if self.searching {
                (
                    "search",
                    i18n::t("empty-search-title"),
                    i18n::t("empty-search-desc"),
                )
            } else if self.filter.active_count() > 0 {
                (
                    "funnel-x",
                    i18n::t("empty-filter-title"),
                    i18n::t("empty-search-desc"),
                )
            } else {
                match self.page {
                    Page::Downloads => (
                        "arrow-down-to-line",
                        i18n::t("empty-downloads-title"),
                        i18n::t("empty-downloads-desc"),
                    ),
                    Page::Favorites => (
                        "star",
                        i18n::t("empty-favorites-title"),
                        i18n::t("empty-favorites-desc"),
                    ),
                    Page::History => (
                        "rotate-ccw-clock",
                        i18n::t("empty-history-title"),
                        i18n::t("empty-history-desc"),
                    ),
                    Page::Converter
                    | Page::Compressor
                    | Page::Trimmer
                    | Page::Terminal
                    | Page::Settings => ("settings", String::new(), String::new()),
                }
            };
            let empty_view = col()
                .flex_1()
                .justify_center()
                .items_center()
                .gap_2()
                .pb(px(55.))
                .child(
                    row()
                        .size(px(48.))
                        .justify_center()
                        .rounded(px(10.))
                        .bg(p.hover)
                        .text_color(p.dim)
                        .mb_1()
                        .child(icon(glyph).large()),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(rem_px(15.))
                        .child(title),
                )
                .child(caption(hint, p));
            return self
                .wrap_downloads_bg_menu(empty_view.into_any_element(), p, cx)
                .into_any_element();
        }
        if self.page == Page::History {
            let now_secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let mut today: Vec<usize> = Vec::new();
            let mut yesterday: Vec<usize> = Vec::new();
            let mut earlier: Vec<usize> = Vec::new();
            let now_local = clipx_platform::utc_to_local_secs(now_secs);
            for &idx in &indices {
                let j = &self.jobs[idx];
                let ts = j.meta.completed_at.or(j.meta.created_at).unwrap_or(0);
                match history_bucket(clipx_platform::utc_to_local_secs(ts), now_local) {
                    HistoryBucket::Today => today.push(idx),
                    HistoryBucket::Yesterday => yesterday.push(idx),
                    HistoryBucket::Earlier => earlier.push(idx),
                }
            }
            let mut body = col()
                .id("history-groups-scroll")
                .flex_1()
                .size_full()
                .on_click(cx.listener(|s, _, w, cx| {
                    if !s.selected.is_empty() {
                        s.selected.clear();
                        s.selection_anchor = None;
                        w.focus(&s.focus, cx);
                        cx.notify();
                    }
                }))
                .overflow_y_scrollbar();
            for (group_key, group_indices) in [
                ("history-group-today", today),
                ("history-group-yesterday", yesterday),
                ("history-group-earlier", earlier),
            ] {
                if group_indices.is_empty() {
                    continue;
                }
                body = body.child(
                    row()
                        .w_full()
                        .flex_shrink_0()
                        .h(rem_px(32.))
                        .items_center()
                        // Lines up with the text column padding of the media slots.
                        .px(px(crate::media_slot::MediaSlotSize::History.style().pad_x))
                        .border_b_1()
                        .border_color(p.line.opacity(0.45))
                        .child(
                            caption(i18n::t(group_key), p)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(rem_px(11.5))
                                .text_color(p.dim),
                        ),
                );
                for idx in group_indices {
                    body = body.child(self.history_item(&self.jobs[idx], p, cx));
                }
            }
            return div()
                .flex_1()
                .min_h_0()
                .size_full()
                .border_t_1()
                .border_color(p.line)
                .child(body)
                .into_any_element();
        }
        let entity = cx.entity();
        let list_el = uniform_list("library", indices.len(), move |range, _, cx| {
            entity.update(cx, |s, cx| {
                range
                    .map(|i| {
                        let job = &s.jobs[indices[i]];
                        s.item(job, p, cx)
                    })
                    .collect::<Vec<_>>()
            })
        })
        .track_scroll(&self.scroll)
        .flex_1()
        .size_full();
        let bordered_list = div()
            .flex_1()
            .min_h_0()
            .size_full()
            .border_t_1()
            .border_color(p.line)
            .child(list_el);
        self.wrap_downloads_bg_menu(bordered_list.into_any_element(), p, cx)
            .into_any_element()
    }

    fn completed_menu_data(
        &self,
        j: &Job,
        from_history: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> CompletedMenuData {
        CompletedMenuData {
            missing: j.missing(),
            id: j.id,
            is_playlist: j.playlist,
            favorite: j.favorite,
            from_history,
            enter_enabled: self.prefs.open_on_enter,
            url: j.url.clone(),
            title: j.name.clone(),
            file_path: if j.file.as_os_str().is_empty() {
                j.folder.display().to_string()
            } else {
                j.file.display().to_string()
            },
            folder: j.folder.clone(),
            handle: self.focus.clone(),
            weak: cx.weak_entity(),
            p,
        }
    }

    fn stopped_menu_data(
        &self,
        j: &Job,
        from_history: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> StoppedMenuData {
        StoppedMenuData {
            id: j.id,
            state: j.state,
            priority: j.priority,
            is_playlist: j.playlist,
            from_history,
            has_retry_timer: j.retry_in_secs.is_some(),
            url: j.url.clone(),
            error_msg: j.error.clone(),
            handle: self.focus.clone(),
            weak: cx.weak_entity(),
            p,
        }
    }

    fn more_menu_trigger(
        &self,
        id: i64,
        p: Palette,
        cx: &Context<Self>,
        build: impl Fn(
            gpui_component::menu::PopupMenu,
            &mut Window,
            &mut Context<gpui_component::menu::PopupMenu>,
        ) -> gpui_component::menu::PopupMenu
        + 'static,
    ) -> impl IntoElement {
        let more_open = self.open_more_menu == Some(id);
        let w_more_state = cx.weak_entity();
        MenuTrigger::new(
            div()
                .id(("more-opts", id as usize))
                .size(px(30.))
                .rounded(px(7.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_color(if more_open { p.text } else { p.dim })
                .bg(if more_open {
                    p.selected
                } else {
                    gpui::transparent_black()
                })
                .hover(|d| d.bg(p.action_hover).text_color(p.text))
                .active(|d| d.bg(p.action_active))
                .when(!more_open, |d| {
                    d.tooltip(|w, cx| {
                        crate::widgets::ClipxTooltip::new(i18n::t("tip-more-options")).build(w, cx)
                    })
                })
                .child(icon("ellipsis").size(px(16.))),
        )
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, w, cx| build(menu, w, cx))
        .on_open_change(move |open, _, cx| {
            let _ = w_more_state.update(cx, |s, cx| {
                if *open {
                    s.open_more_menu = Some(id);
                } else if s.open_more_menu == Some(id) {
                    s.open_more_menu = None;
                }
                cx.notify();
            });
        })
    }

    fn completed_action_buttons(
        &self,
        j: &Job,
        from_history: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = j.id;
        let weak = cx.weak_entity();
        let mut actions = row()
            .id(("job-actions", id as usize))
            .gap(px(4.))
            .flex_shrink_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation());
        if j.missing() {
            let data = self.completed_menu_data(j, from_history, p, cx);
            return actions.child(self.more_menu_trigger(id, p, cx, move |menu, w, cx| {
                populate_completed_menu(menu, &data, w, cx)
            }));
        }
        if j.playlist {
            let popover_open = self.open_playlist_popover == Some(id);
            let w_pop_change = weak.clone();
            let w_tracks = weak.clone();
            let pop_search = self.playlist_popover_search.clone();
            let playlist_files = j.playlist_files.clone();
            let unavailable_tracks = j.unavailable_tracks.clone();
            let job_thumb = j.thumbnail.clone();
            let tracks_trigger = MenuTrigger::new(
                div()
                    .id(("pl-tracks", id as usize))
                    .size(px(30.))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_color(if popover_open { p.text } else { p.dim })
                    .bg(if popover_open {
                        p.selected
                    } else {
                        gpui::transparent_black()
                    })
                    .hover(|d| d.bg(p.action_hover).text_color(p.text))
                    .active(|d| d.bg(p.action_active).text_color(p.text))
                    .when(!popover_open, |d| {
                        d.tooltip(|w, cx| {
                            crate::widgets::ClipxTooltip::new(i18n::t("playlist-popover-title"))
                                .build(w, cx)
                        })
                    })
                    .child(icon("list-video").size(px(16.))),
            );
            let tracks_popover = gpui_component::popover::Popover::new(("pl-popover", id as usize))
                .appearance(false)
                .anchor(Anchor::TopRight)
                .offset(px(6.))
                .overlay_closable(true)
                .open(popover_open)
                .on_open_change(move |open, w, cx| {
                    let _ = w_pop_change.update(cx, |s, cx| {
                        if *open {
                            if s.open_playlist_popover != Some(id) {
                                s.open_playlist_popover = Some(id);
                                s.playlist_popover_search.update(cx, |inp, cx| {
                                    inp.set_value(String::new(), w, cx);
                                });
                            }
                        } else if s.open_playlist_popover == Some(id) {
                            s.open_playlist_popover = None;
                        }
                        cx.notify();
                    });
                })
                .trigger(tracks_trigger)
                .content(move |_pop_state, _w, cx| {
                    let pop_entity = cx.entity();
                    let query = pop_search.read(cx).value().trim().to_lowercase();
                    let filtered: Vec<_> = playlist_files
                        .iter()
                        .filter(|item| {
                            query.is_empty() || item.title.to_lowercase().contains(&query)
                        })
                        .collect();
                    // Single unified surface sized naturally to its items
                    div()
                        .w(px(400.))
                        .max_w(px(430.))
                        .p_2()
                        .gap_2()
                        .flex()
                        .flex_col()
                        .rounded(px(10.))
                        .bg(p.rail)
                        .border_1()
                        .border_color(p.line)
                        .shadow_lg()
                        // Header (title only)
                        .child(
                            row()
                                .w_full()
                                .flex_shrink_0()
                                .px_2()
                                .pt_1()
                                .items_center()
                                .child(
                                    div()
                                        .text_size(rem_px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(i18n::t("playlist-popover-title")),
                                ),
                        )
                        // Compact search input
                        .child(
                            row()
                                .w_full()
                                .flex_shrink_0()
                                .gap(px(8.))
                                .px(px(10.))
                                .h(rem_px(32.))
                                .rounded(px(7.))
                                .border_1()
                                .border_color(p.line)
                                .bg(p.bg)
                                .items_center()
                                .child(
                                    icon("search")
                                        .size(px(14.))
                                        .flex_shrink_0()
                                        .text_color(p.dim),
                                )
                                .child(
                                    div().flex_1().min_w_0().child(clipboard::input(
                                        &pop_search,
                                        Input::new(&pop_search)
                                            .small()
                                            .appearance(false)
                                            .bordered(false)
                                            .focus_bordered(false),
                                    )),
                                ),
                        )
                        // Track list sized to content up to max_h(300px)
                        .child(if filtered.is_empty() {
                            div()
                                .w_full()
                                .py_5()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(caption(
                                    i18n::t(if playlist_files.is_empty() {
                                        "playlist-no-playable-files"
                                    } else {
                                        "playlist-popover-empty-search"
                                    }),
                                    p,
                                ))
                                .into_any_element()
                        } else {
                            let item_count = filtered.len();
                            let list_el = div()
                                .id(("pl-pop-list", id as usize))
                                .flex()
                                .flex_col()
                                .w_full()
                                .border_t_1()
                                .border_color(p.line.opacity(0.55))
                                .children(filtered.into_iter().map(|item| {
                                    let exists = !item.file.as_os_str().is_empty()
                                        && !unavailable_tracks.contains(&item.index);
                                    let file_path = item.file.clone();
                                    let item_idx = item.index;
                                    let title_disp = item.title.clone();
                                    let title_tip = item.title.clone();
                                    let num_str = format!("{:02}", item.index);
                                    let dur_str = (item.duration > 0).then(|| time(item.duration));
                                    let media_ic = if item.audio { "music" } else { "video" };
                                    let wt = w_tracks.clone();
                                    let pop_dismiss = pop_entity.clone();
                                    let track_style =
                                        crate::media_slot::MediaSlotSize::Dense.style();
                                    let thumb_el = crate::media_slot::full_bleed_thumbnail(
                                        &job_thumb,
                                        media_ic,
                                        track_style,
                                        p,
                                    );
                                    crate::media_slot::media_slot_list_row_interactive(
                                        SharedString::from(format!("pl-pop-track-{id}-{item_idx}")),
                                        track_style,
                                        false,
                                        exists,
                                        p,
                                    )
                                    .when(!exists, |d| d.opacity(0.45))
                                    .when(exists, |d| {
                                        d.active(|d| d.bg(p.selected)).on_click(move |_, w, cx| {
                                            pop_dismiss.update(cx, |st, cx| {
                                                st.dismiss(w, cx);
                                            });
                                            let _ = wt.update(cx, |s, cx| {
                                                s.open_playlist_popover = None;
                                                s.launch_media_with_spinner(
                                                    ("job", id),
                                                    file_path.clone(),
                                                    w,
                                                    cx,
                                                );
                                            });
                                        })
                                    })
                                    .tooltip(crate::widgets::tooltip(title_tip.clone()))
                                    .child(thumb_el)
                                    .child(
                                        crate::media_slot::media_slot_content(
                                            track_style,
                                            row()
                                                .flex_1()
                                                .min_w_0()
                                                .gap(px(8.))
                                                .items_center()
                                                .child(
                                                    caption(num_str, p)
                                                        .w(px(20.))
                                                        .flex_shrink_0()
                                                        .text_color(p.dim),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .gap(px(1.))
                                                        .child(
                                                            div()
                                                                .w_full()
                                                                .min_w_0()
                                                                .truncate()
                                                                .text_size(rem_px(12.5))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(p.text)
                                                                .child(title_disp),
                                                        )
                                                        .when_some(dur_str, |d, ds| {
                                                            d.child(
                                                                caption(ds, p)
                                                                    .text_size(rem_px(11.))
                                                                    .text_color(p.dim),
                                                            )
                                                        }),
                                                ),
                                            None,
                                        ),
                                    )
                                }));
                            // Wrap in a scrollable container only when list exceeds ~6 items
                            // so short playlists hug their content with zero empty space.
                            if item_count > 6 {
                                list_el
                                    .max_h(px(300.))
                                    .overflow_y_scrollbar()
                                    .into_any_element()
                            } else {
                                list_el.into_any_element()
                            }
                        })
                });
            actions = actions.child(tracks_popover);
        }
        let menu_data = self.completed_menu_data(j, from_history, p, cx);
        actions.child(self.more_menu_trigger(id, p, cx, move |menu, w, cx| {
            populate_completed_menu(menu, &menu_data, w, cx)
        }))
    }

    fn history_item(&self, j: &Job, p: Palette, cx: &Context<Self>) -> AnyElement {
        let id = j.id;
        let selected = self.selected.contains(&id);
        let done = j.state == State::Completed;
        let failed = j.state == State::Failed;
        let deleted = j.availability == Availability::Deleted;
        let ts = j.meta.completed_at.or(j.meta.created_at).unwrap_or(0);
        let local_ts = clipx_platform::utc_to_local_secs(ts);
        let sod = local_ts.rem_euclid(86_400);
        let clock_str = if ts > 0 {
            format!("{:02}:{:02}", sod / 3600, (sod % 3600) / 60)
        } else {
            "—".into()
        };
        let mut details: Vec<String> = Vec::new();
        if ts > 0 {
            details.push(clock_str);
        }
        if let Some(plat) = j.platform_name() {
            details.push(plat);
        }
        if let Some(ext) = j.effective_extension() {
            details.push(ext.to_uppercase());
        }
        let sz = if j.playlist && j.playlist_bytes > 0 {
            Some(j.playlist_bytes)
        } else {
            j.meta.size_bytes.or(j.format.bytes)
        };
        if let Some(bytes) = sz.filter(|&b| b > 0) {
            details.push(format_bytes(bytes));
        }
        let actions = if done {
            self.completed_action_buttons(j, true, p, cx)
        } else {
            let menu_data = self.stopped_menu_data(j, true, p, cx);
            row()
                .id(("job-actions", id as usize))
                .gap(px(4.))
                .flex_shrink_0()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(self.more_menu_trigger(id, p, cx, move |menu, w, cx| {
                    populate_stopped_menu(menu, &menu_data, w, cx)
                }))
        };
        let multi_ctx = (!j.missing() && self.selected.len() > 1 && selected)
            .then(|| self.multi_menu_data(true, p, cx));
        let ctx_completed = done.then(|| self.completed_menu_data(j, true, p, cx));
        let ctx_stopped = (!done).then(|| self.stopped_menu_data(j, true, p, cx));
        let has_details = !details.is_empty();
        let show_hist_status = !deleted && (!done || j.missing());
        let hist_style = crate::media_slot::MediaSlotSize::History.style();
        let can_open_overlay = done && !j.missing() && !j.playlist;
        let overlay_loading = self.opening_media_slots.contains(&("history", id));
        let overlay_visible =
            overlay_loading || selected || self.hovered_media_slot == Some(("history", id));
        let play_glyph = if j.media_kind() == MediaKind::Other {
            "external-link"
        } else {
            "play-filled"
        };
        let weak_hist_open = cx.weak_entity();
        let hist_thumb = crate::media_slot::thumbnail_with_overlay(
            full_bleed_job_thumbnail(j, hist_style, p, self.prefs.reduce),
            hist_style,
            can_open_overlay.then(|| {
                crate::media_slot::thumbnail_play_overlay(
                    ("hist-play-overlay", id as usize),
                    ("hist-play-ov", id as usize),
                    play_glyph,
                    i18n::t("tip-open-file"),
                    hist_style,
                    overlay_visible,
                    overlay_loading,
                    self.prefs.reduce,
                    move |_, w, cx| {
                        let _ = weak_hist_open.update(cx, |s, cx| {
                            s.open_completed_job_with_spinner(("history", id), id, w, cx);
                        });
                    },
                )
            }),
        );
        let slot = crate::media_slot::media_slot_list_row(
            ("history-item", id as usize),
            hist_style,
            selected,
            p,
        )
        .on_hover(cx.listener(move |s, hovered: &bool, _, cx| {
            if *hovered {
                s.hovered_media_slot = Some(("history", id));
                cx.notify();
            } else if s.hovered_media_slot == Some(("history", id)) {
                s.hovered_media_slot = None;
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |s, _, w, cx| {
                if !s.selected.contains(&id) {
                    s.selected = HashSet::from([id]);
                    s.selection_anchor = Some(id);
                    w.focus(&s.focus, cx);
                    cx.notify();
                }
            }),
        )
        .on_click(cx.listener(move |s, ev: &ClickEvent, w, cx| {
            cx.stop_propagation();
            s.handle_item_click(id, ev, true, w, cx);
        }))
        .child(hist_thumb)
        .child(crate::media_slot::media_slot_content(
            hist_style,
            col()
                .flex_1()
                .min_w_0()
                .gap(px(3.))
                .child(job_title(
                    j,
                    p,
                    "hist-badge",
                    self.prefs.metadata.show_type_icons,
                ))
                .when(j.favorite || has_details || show_hist_status, |d| {
                    d.child(
                        row()
                            .min_w_0()
                            .gap(px(6.))
                            .items_center()
                            .when(j.favorite, |d| {
                                d.child(
                                    div()
                                        .id(("hist-fav-ind", id as usize))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .tooltip(crate::widgets::tooltip(i18n::t("tip-favorited")))
                                        .child(
                                            icon("star-filled").size(px(12.)).text_color(p.accent),
                                        ),
                                )
                            })
                            .when(has_details, |d| {
                                d.child(
                                    caption(details.join(" · "), p)
                                        .min_w_0()
                                        .truncate()
                                        .when(deleted, |d| d.opacity(0.86)),
                                )
                            })
                            .when(show_hist_status, |d| {
                                d.when(has_details, |d| d.child(caption("·", p).flex_shrink_0()))
                                    .child(
                                        caption(job_status(j), p)
                                            .flex_shrink_0()
                                            .text_color(if failed { p.bad } else { p.dim }),
                                    )
                            }),
                    )
                }),
            Some(actions.into_any_element()),
        ))
        .context_menu(move |menu, w, cx| {
            if let Some(ref multi) = multi_ctx {
                populate_multi_menu(menu, multi, w, cx)
            } else if let Some(ref data) = ctx_completed {
                populate_completed_menu(menu, data, w, cx)
            } else if let Some(ref data) = ctx_stopped {
                populate_stopped_menu(menu, data, w, cx)
            } else {
                menu
            }
        });
        crate::media_slot::media_slot_wrapper(slot).into_any_element()
    }

    fn wrap_downloads_bg_menu(
        &self,
        child: AnyElement,
        p: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let page = self.page;
        let weak = cx.weak_entity();
        let vis_indices = self.visible(cx);
        let vis_ids: Vec<i64> = vis_indices.iter().map(|&i| self.jobs[i].id).collect();
        let has_any = !vis_ids.is_empty();
        let base_area = col()
            .id(("list-bg-area", page as usize))
            .flex_1()
            .size_full()
            .on_click(cx.listener(|s, _, w, cx| {
                if !s.selected.is_empty() {
                    s.selected.clear();
                    s.selection_anchor = None;
                    w.focus(&s.focus, cx);
                    cx.notify();
                }
            }))
            .child(child);

        match page {
            Page::Downloads => {
                let has_active = self.jobs.iter().any(|j| {
                    matches!(
                        j.state,
                        State::Queued | State::Downloading | State::Processing
                    )
                });
                let has_paused = self
                    .jobs
                    .iter()
                    .any(|j| matches!(j.state, State::Paused | State::Interrupted));
                let has_failed = self
                    .jobs
                    .iter()
                    .any(|j| matches!(j.state, State::Failed | State::Cancelled));
                let has_completed = self
                    .jobs
                    .iter()
                    .any(|j| j.state == State::Completed && !j.missing());
                let root_folder = if self.prefs.folder.as_os_str().is_empty() {
                    clipx_platform::directories().1
                } else {
                    self.prefs.folder.clone()
                };
                base_area
                    .context_menu(move |menu, _, _| {
                        let w1 = weak.clone();
                        let w4 = weak.clone();
                        let w5 = weak.clone();
                        let w6 = weak.clone();
                        let w7 = weak.clone();
                        let w8 = weak.clone();
                        let folder = root_folder.clone();
                        menu.item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("action-new-download"), "Ctrl+N", p)
                            })
                            .icon(icon("plus").small())
                            .on_click(move |_, w, cx| {
                                let _ = w1.update(cx, |s, cx| s.new_download(w, cx));
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row_enabled(i18n::t("ctx-select-all"), "Ctrl+A", has_any, p)
                            })
                            .icon(icon("check-check").small().text_color(if has_any {
                                p.dim
                            } else {
                                p.dim.opacity(0.4)
                            }))
                            .disabled(!has_any)
                            .on_click(move |_, _, cx| {
                                if !has_any {
                                    return;
                                }
                                let _ = w4.update(cx, |s, cx| {
                                    let vis = s.visible(cx);
                                    s.selection_anchor = vis.first().map(|&i| s.jobs[i].id);
                                    s.selected = vis.iter().map(|&i| s.jobs[i].id).collect();
                                    cx.notify();
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row_enabled(i18n::t("ctx-pause-all"), "", has_active, p)
                            })
                            .icon(icon("pause").small().text_color(if has_active {
                                p.dim
                            } else {
                                p.dim.opacity(0.4)
                            }))
                            .disabled(!has_active)
                            .on_click(move |_, _, cx| {
                                if !has_active {
                                    return;
                                }
                                let _ = w5.update(cx, |s, _| s.send(Request::PauseAll));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row_enabled(i18n::t("ctx-resume-all"), "", has_paused, p)
                            })
                            .icon(icon("play").small().text_color(if has_paused {
                                p.dim
                            } else {
                                p.dim.opacity(0.4)
                            }))
                            .disabled(!has_paused)
                            .on_click(move |_, _, cx| {
                                if !has_paused {
                                    return;
                                }
                                let _ = w6.update(cx, |s, _| s.send(Request::ResumeAll));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row_enabled(i18n::t("ctx-retry-failed"), "", has_failed, p)
                            })
                            .icon(icon("rotate-cw").small().text_color(if has_failed {
                                p.dim
                            } else {
                                p.dim.opacity(0.4)
                            }))
                            .disabled(!has_failed)
                            .on_click(move |_, _, cx| {
                                if !has_failed {
                                    return;
                                }
                                let _ = w7.update(cx, |s, _| s.send(Request::RetryFailed));
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row_enabled(
                                    i18n::t("ctx-clear-completed"),
                                    "",
                                    has_completed,
                                    p,
                                )
                            })
                            .icon(icon("eraser").small().text_color(if has_completed {
                                p.dim
                            } else {
                                p.dim.opacity(0.4)
                            }))
                            .disabled(!has_completed)
                            .on_click(move |_, _, cx| {
                                if !has_completed {
                                    return;
                                }
                                let _ = w8.update(cx, |s, _| s.send(Request::ClearCompleted));
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row(i18n::t("ctx-open-downloads-folder"), "", p)
                            })
                            .icon(icon("folder-open").small())
                            .on_click(move |_, _, _| {
                                let _ = std::fs::create_dir_all(&folder);
                                clipx_platform::open(folder.clone());
                            }),
                        )
                    })
                    .into_any_element()
            }
            Page::History => {
                let hist_sel: Vec<i64> = vis_ids
                    .iter()
                    .copied()
                    .filter(|id| self.selected.contains(id))
                    .collect();
                let can_rm_hist = !hist_sel.is_empty();
                base_area
                    .context_menu(move |menu, _, _| {
                        let w1 = weak.clone();
                        let w2 = weak.clone();
                        let w3 = weak.clone();
                        let rm_ids = hist_sel.clone();
                        menu.item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row_enabled(i18n::t("ctx-select-all"), "Ctrl+A", has_any, p)
                            })
                            .icon(icon("check-check").small().text_color(if has_any {
                                p.dim
                            } else {
                                p.dim.opacity(0.4)
                            }))
                            .disabled(!has_any)
                            .on_click(move |_, _, cx| {
                                if !has_any {
                                    return;
                                }
                                let _ = w1.update(cx, |s, cx| {
                                    let vis = s.visible(cx);
                                    s.selection_anchor = vis.first().map(|&i| s.jobs[i].id);
                                    s.selected = vis.iter().map(|&i| s.jobs[i].id).collect();
                                    cx.notify();
                                });
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row_enabled(
                                    i18n::t("ctx-remove-from-history"),
                                    "Del",
                                    can_rm_hist,
                                    p,
                                )
                            })
                            .icon(icon("x").small().text_color(if can_rm_hist {
                                p.dim
                            } else {
                                p.dim.opacity(0.4)
                            }))
                            .disabled(!can_rm_hist)
                            .on_click(move |_, _, cx| {
                                if !can_rm_hist {
                                    return;
                                }
                                let _ = w2.update(cx, |s, cx| {
                                    for &id in &rm_ids {
                                        s.send(Request::RemoveFromHistory(id));
                                    }
                                    s.selected.clear();
                                    s.selection_anchor = None;
                                    cx.notify();
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row_enabled(i18n::t("history-clear-button"), "", has_any, p)
                            })
                            .icon(icon("eraser").small().text_color(if has_any {
                                p.dim
                            } else {
                                p.dim.opacity(0.4)
                            }))
                            .disabled(!has_any)
                            .on_click(move |_, w, cx| {
                                if !has_any {
                                    return;
                                }
                                let _ = w3.update(cx, |s, cx| s.clear_history_confirm(w, cx));
                            }),
                        )
                    })
                    .into_any_element()
            }
            Page::Favorites => {
                let fav_sel: Vec<i64> = vis_ids
                    .iter()
                    .copied()
                    .filter(|id| self.selected.contains(id))
                    .collect();
                let can_unfav = !fav_sel.is_empty();
                base_area
                    .context_menu(move |menu, _, _| {
                        let w1 = weak.clone();
                        let w2 = weak.clone();
                        let unfav_ids = fav_sel.clone();
                        menu.item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row_enabled(i18n::t("ctx-select-all"), "Ctrl+A", has_any, p)
                            })
                            .icon(icon("check-check").small().text_color(if has_any {
                                p.dim
                            } else {
                                p.dim.opacity(0.4)
                            }))
                            .disabled(!has_any)
                            .on_click(move |_, _, cx| {
                                if !has_any {
                                    return;
                                }
                                let _ = w1.update(cx, |s, cx| {
                                    let vis = s.visible(cx);
                                    s.selection_anchor = vis.first().map(|&i| s.jobs[i].id);
                                    s.selected = vis.iter().map(|&i| s.jobs[i].id).collect();
                                    cx.notify();
                                });
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                menu_row_enabled(i18n::t("ctx-remove-favorite"), "", can_unfav, p)
                            })
                            .icon(icon("star-filled").small().text_color(if can_unfav {
                                p.accent
                            } else {
                                p.dim.opacity(0.4)
                            }))
                            .disabled(!can_unfav)
                            .on_click(move |_, _, cx| {
                                if !can_unfav {
                                    return;
                                }
                                let _ = w2.update(cx, |s, cx| {
                                    let valid: Vec<i64> = unfav_ids
                                        .iter()
                                        .copied()
                                        .filter(|id| s.selected.contains(id))
                                        .collect();
                                    for id in valid {
                                        s.set_favorite(id, false, cx);
                                    }
                                });
                            }),
                        )
                    })
                    .into_any_element()
            }
            _ => base_area.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_progress() -> Progress {
        Progress {
            fraction: 0.38,
            speed: 3.4 * 1024.0 * 1024.0,
            eta: Some(23),
            downloaded_bytes: Some((48.6 * 1024.0 * 1024.0) as u64),
            total_bytes: Some(128 * 1024 * 1024),
        }
    }

    #[::core::prelude::v1::test]
    fn formats_eta_compactly() {
        assert_eq!(format_eta(23), "23s");
        assert_eq!(format_eta(0), "0s");
        assert_eq!(format_eta(83), "1m 23s");
        assert_eq!(format_eta(3725), "1h 02m");
    }

    #[::core::prelude::v1::test]
    fn formats_downloading_progress_for_en_us_and_pt_br() {
        let model = DownloadProgressModel {
            state: State::Downloading,
            progress: sample_progress(),
            ..Default::default()
        };
        let en = format_progress_stats_for(&model, i18n::Locale::EnUs);
        assert_eq!(en.percent.as_deref(), Some("38.0%"));
        assert_eq!(en.bytes.as_deref(), Some("48.6 MiB / 128.0 MiB"));
        assert_eq!(en.transfer.as_deref(), Some("3.4 MiB/s · 23s left"));

        let pt = format_progress_stats_for(&model, i18n::Locale::PtBr);
        assert_eq!(pt.percent.as_deref(), Some("38,0%"));
        assert_eq!(pt.bytes.as_deref(), Some("48,6 MiB / 128,0 MiB"));
        assert_eq!(pt.transfer.as_deref(), Some("3,4 MiB/s · 23s restantes"));
    }

    #[::core::prelude::v1::test]
    fn handles_unknown_total_and_missing_speed_or_eta() {
        let model = DownloadProgressModel {
            state: State::Downloading,
            progress: Progress {
                fraction: 0.0,
                speed: 0.0,
                eta: None,
                downloaded_bytes: Some(12 * 1024 * 1024),
                total_bytes: None,
            },
            ..Default::default()
        };
        let stats = format_progress_stats_for(&model, i18n::Locale::EnUs);
        assert_eq!(stats.percent, None);
        assert_eq!(stats.bytes.as_deref(), Some("12.0 MiB"));
        assert_eq!(stats.transfer, None);

        let only_speed = DownloadProgressModel {
            progress: Progress {
                speed: 1024.0 * 1024.0,
                ..model.progress
            },
            ..model
        };
        assert_eq!(
            format_progress_stats_for(&only_speed, i18n::Locale::EnUs)
                .transfer
                .as_deref(),
            Some("1.0 MiB/s")
        );
    }

    #[::core::prelude::v1::test]
    fn state_rules_preserve_progress_and_suppress_stale_transfer_info() {
        let base = sample_progress();

        let queued = DownloadProgressModel {
            state: State::Queued,
            progress: Progress::default(),
            ..Default::default()
        };
        assert_eq!(
            progress_bar_mode(&queued),
            ProgressBarMode::Determinate(0.0)
        );
        assert_eq!(
            format_progress_stats_for(&queued, i18n::Locale::EnUs),
            ProgressMetricsText {
                percent: None,
                bytes: None,
                transfer: None,
            }
        );

        let paused = DownloadProgressModel {
            state: State::Paused,
            progress: base,
            ..Default::default()
        };
        assert_eq!(
            progress_bar_mode(&paused),
            ProgressBarMode::Determinate(0.38)
        );
        let paused_stats = format_progress_stats_for(&paused, i18n::Locale::EnUs);
        assert_eq!(paused_stats.percent.as_deref(), Some("38.0%"));
        assert_eq!(paused_stats.bytes.as_deref(), Some("48.6 MiB / 128.0 MiB"));
        assert_eq!(paused_stats.transfer, None);

        let failed = DownloadProgressModel {
            state: State::Failed,
            progress: base,
            error: "HTTP 403 Forbidden".into(),
            ..Default::default()
        };
        let failed_stats = format_progress_stats_for(&failed, i18n::Locale::EnUs);
        assert_eq!(failed_stats.percent.as_deref(), Some("38.0%"));
        assert_eq!(failed_stats.transfer.as_deref(), Some("HTTP 403 Forbidden"));

        let cancelled = DownloadProgressModel {
            state: State::Cancelled,
            progress: base,
            ..Default::default()
        };
        let cancelled_stats = format_progress_stats_for(&cancelled, i18n::Locale::EnUs);
        assert_eq!(cancelled_stats.percent, None);
        assert_eq!(cancelled_stats.transfer, None);
        assert_eq!(
            cancelled_stats.bytes.as_deref(),
            Some("48.6 MiB / 128.0 MiB")
        );

        let completed = DownloadProgressModel {
            state: State::Completed,
            progress: base,
            known_size: Some(128 * 1024 * 1024),
            ..Default::default()
        };
        assert_eq!(
            progress_bar_mode(&completed),
            ProgressBarMode::Determinate(1.0)
        );
        let completed_stats = format_progress_stats_for(&completed, i18n::Locale::EnUs);
        assert_eq!(completed_stats.percent.as_deref(), Some("100.0%"));
        assert_eq!(completed_stats.bytes.as_deref(), Some("128.0 MiB"));
        assert_eq!(completed_stats.transfer, None);
    }

    #[::core::prelude::v1::test]
    fn processing_is_indeterminate_unless_playlist_has_measurable_progress() {
        let single_proc = DownloadProgressModel {
            state: State::Processing,
            progress: sample_progress(),
            playlist: false,
            ..Default::default()
        };
        assert_eq!(
            progress_bar_mode(&single_proc),
            ProgressBarMode::Indeterminate
        );
        assert_eq!(
            format_progress_stats_for(&single_proc, i18n::Locale::EnUs).percent,
            None
        );

        let playlist_proc = DownloadProgressModel {
            playlist: true,
            ..single_proc
        };
        assert_eq!(
            progress_bar_mode(&playlist_proc),
            ProgressBarMode::Determinate(0.38)
        );
        assert_eq!(
            format_progress_stats_for(&playlist_proc, i18n::Locale::EnUs)
                .percent
                .as_deref(),
            Some("38.0%")
        );
    }

    #[::core::prelude::v1::test]
    fn progress_interpolation_gates_by_state_retry_and_reduce_motion() {
        let active = DownloadProgressModel {
            state: State::Downloading,
            progress: sample_progress(),
            ..Default::default()
        };
        assert!(progress_animates_fraction(&active));
        assert!(!progress_animates_fraction(&DownloadProgressModel {
            reduce: true,
            ..active.clone()
        }));
        assert!(!progress_animates_fraction(&DownloadProgressModel {
            retry_in_secs: Some(5),
            ..active.clone()
        }));
        assert!(!progress_animates_fraction(&DownloadProgressModel {
            progress: Progress::default(),
            ..active.clone()
        }));
        for state in [
            State::Queued,
            State::Processing,
            State::Paused,
            State::Interrupted,
            State::Completed,
            State::Failed,
            State::Cancelled,
        ] {
            assert!(
                !progress_animates_fraction(&DownloadProgressModel {
                    state,
                    ..active.clone()
                }),
                "unexpected animation for {state:?}"
            );
        }
    }

    #[::core::prelude::v1::test]
    fn semantic_colors_follow_theme_engine_for_all_builtin_themes() {
        for theme_id in ThemeId::ALL {
            let p = Palette::for_theme(theme_id, None);
            assert_eq!(progress_state_color(State::Downloading, false, p), p.accent);
            assert_eq!(progress_state_color(State::Queued, true, p), p.accent);
            assert_eq!(progress_state_color(State::Processing, false, p), p.info);
            assert_eq!(progress_state_color(State::Paused, false, p), p.paused);
            assert_eq!(progress_state_color(State::Interrupted, false, p), p.paused);
            assert_eq!(
                progress_state_color(State::Completed, false, p),
                p.completed
            );
            assert_eq!(progress_state_color(State::Failed, false, p), p.failed);
            assert_eq!(progress_state_color(State::Cancelled, false, p), p.dim);
            assert_eq!(progress_state_color(State::Queued, false, p), p.queued);
        }
    }
}
