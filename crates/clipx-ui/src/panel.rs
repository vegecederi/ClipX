use super::*;
/// External section heading rendered cleanly above a rounded `settings_group` container.
pub(crate) fn settings_section_header(
    title: impl Into<SharedString>,
    trailing: Option<AnyElement>,
    p: Palette,
    cx: &App,
) -> Div {
    let title: SharedString = title.into();
    row()
        .w_full()
        .min_w_0()
        .px(px(2.))
        .justify_between()
        .items_center()
        .gap_2()
        .child(
            div()
                .font_family(secondary_font(cx))
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text_secondary)
                .child(title),
        )
        .when_some(trailing, |r, el| r.child(el))
}

/// Grouped rounded container for related Settings rows (`bg(p.rail)`, subtle border,
/// clipped corners so first/last rows never bleed square edges, and zero trailing divider).
pub(crate) fn settings_group(
    title: impl Into<SharedString>,
    body: Div,
    trailing: Option<AnyElement>,
    p: Palette,
    cx: &App,
) -> Div {
    col()
        .flex_shrink_0()
        .w_full()
        .pt_3()
        .gap(px(7.))
        .child(settings_section_header(title, trailing, p, cx))
        .child(
            div()
                .w_full()
                .rounded(px(10.))
                .border_1()
                .border_color(p.line.opacity(0.78))
                .bg(p.rail)
                .overflow_hidden()
                .child(body.w_full().mb(px(-1.))),
        )
}

/// Dynamic breadcrumb rendered inside the integrated Settings content header
/// (e.g. `Settings › Appearance › Theme`).
pub(crate) fn settings_breadcrumb(trail: Vec<SharedString>, p: Palette, cx: &App) -> Div {
    let len = trail.len();
    let mut r = row()
        .min_w_0()
        .gap(px(6.))
        .items_center()
        .font_family(primary_font(cx))
        .text_size(px(13.));
    for (ix, segment) in trail.into_iter().enumerate() {
        let is_last = ix + 1 == len;
        if ix > 0 {
            r = r.child(
                icon("chevron-right")
                    .size(px(13.))
                    .flex_shrink_0()
                    .text_color(p.dim.opacity(0.65)),
            );
        }
        r = r.child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(if is_last {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if is_last { p.text } else { p.dim })
                .child(segment),
        );
    }
    r
}

pub(crate) fn choices(
    id: &'static str,
    label: String,
    options: Vec<String>,
    cx: &Context<Screen>,
    apply: impl Fn(&mut Screen, usize, &mut Window, &mut Context<Screen>) + 'static,
) -> AnyElement {
    let p = Palette::for_app(cx);
    crate::widgets::droplist_settings(
        id,
        label,
        options,
        None,
        false,
        false,
        px(270.),
        p,
        cx,
        apply,
    )
}
impl Screen {
    pub(crate) fn save(&mut self, cx: &mut Context<Self>) {
        let next_key = crate::storage_settings::destinations_cache_key(&self.prefs);
        if next_key != self.last_storage_key {
            self.last_storage_key = next_key;
            self.invalidate_storage();
            let custom_paths: Vec<PathBuf> = self
                .prefs
                .download_profiles
                .iter()
                .filter(|pr| !pr.use_default_folder && !pr.custom_folder.as_os_str().is_empty())
                .map(|pr| pr.custom_folder.clone())
                .collect();
            for p in custom_paths {
                crate::storage_settings::recheck_destination(p, cx);
            }
        }
        if cx.has_global::<AppController>() {
            cx.global_mut::<AppController>().prefs = self.prefs.clone();
        }
        self.send(Request::Settings(Box::new(self.prefs.clone())));
        cx.notify()
    }
    fn folder_picker(&self, kind: usize, w: &mut Window, cx: &mut Context<Self>) {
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
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(Ok(Some(mut paths))) => {
                        if let Some(path) = paths.pop() {
                            match kind {
                                0 => s.folder = path,
                                1 => s.prefs.folder = path,
                                _ => s.prefs.binaries = path,
                            }
                            if kind != 0 {
                                s.save(cx)
                            }
                        }
                    }
                    Ok(Ok(None)) => (),
                    _ => s.error = "Could not open the system folder picker".into(),
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub(crate) fn path(&self, kind: usize, p: Palette, cx: &Context<Self>) -> Div {
        let path = match kind {
            0 => &self.folder,
            1 => &self.prefs.folder,
            _ => &self.prefs.binaries,
        };
        let label = if path.as_os_str().is_empty() {
            "Bundled / PATH".into()
        } else {
            path.display().to_string()
        };
        row()
            .min_w_0()
            .child(caption(label, p))
            .child(crate::widgets::with_tooltip(
                ["tip-folder", "tip-default", "tip-bin"][kind],
                i18n::t("tip-choose-folder"),
                tool_plain(["folder", "default", "bin"][kind], "folder-open")
                    .on_click(cx.listener(move |s, _, w, cx| s.folder_picker(kind, w, cx))),
            ))
    }
    fn file_picker(&self, kind: usize, w: &mut Window, cx: &mut Context<Self>) {
        let picker = crate::prompt_for_paths_native(
            w,
            PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some("Select executable".into()),
            },
            cx,
        );
        cx.spawn(async move |this, cx| {
            let result = picker.recv().await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(Ok(Some(mut paths))) => {
                        if let Some(path) = paths.pop() {
                            match kind {
                                0 => s.prefs.ytdlp_path = path,
                                1 => s.prefs.ffmpeg_path = path,
                                _ => s.prefs.ffprobe_path = path,
                            }
                            s.save(cx);
                        }
                    }
                    Ok(Ok(None)) => (),
                    _ => s.error = "Could not open the system file picker".into(),
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub(crate) fn tool_path_control(
        &self,
        kind: usize,
        override_path: &std::path::Path,
        detected: &str,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let label = if override_path.as_os_str().is_empty() {
            detected.to_string()
        } else {
            override_path.display().to_string()
        };
        row()
            .min_w_0()
            .max_w(px(300.))
            .child(caption(label, p))
            .child(crate::widgets::with_tooltip(
                ["tip-pick-ytdlp", "tip-pick-ffmpeg", "tip-pick-ffprobe"][kind],
                i18n::t("tip-choose-executable"),
                tool_plain(
                    ["pick-ytdlp", "pick-ffmpeg", "pick-ffprobe"][kind],
                    "folder-open",
                )
                .on_click(cx.listener(move |s, _, w, cx| s.file_picker(kind, w, cx))),
            ))
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn preference(
        id: &'static str,
        label: impl Into<SharedString>,
        info: Option<String>,
        changed: bool,
        control: impl IntoElement,
        p: Palette,
        cx: &Context<Self>,
        reset: impl Fn(&mut Screen, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        let label: SharedString = label.into();
        let reset_tip = i18n::t("action-reset-default");
        let desc_text = info.clone();
        row()
            .w_full()
            .min_w_0()
            .min_h(px(48.))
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
                                    .text_size(px(BODY))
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
                                        .on_click(cx.listener(move |s, _, w, cx| {
                                            reset(s, w, cx);
                                            theme(&s.prefs, w, cx);
                                            s.save(cx)
                                        })),
                                )
                            })),
                    )
                    .when_some(desc_text, |d, desc| {
                        d.child(
                            div()
                                .w_full()
                                .min_w_0()
                                .font_family(secondary_font(cx))
                                .text_size(px(11.5))
                                .text_color(p.dim)
                                .whitespace_normal()
                                .child(desc),
                        )
                    }),
            )
            .child(div().flex_shrink_0().max_w_full().child(control))
    }
    pub(crate) fn accent_control(&self, p: Palette, cx: &Context<Self>) -> Div {
        let raw = self.accent_input.read(cx).value().to_string();
        let trimmed = raw.trim();
        let invalid = !trimmed.is_empty() && parse_hex_color(trimmed).is_none();
        row()
            .gap(px(8.))
            .when(invalid, |d| {
                d.child(
                    caption(i18n::t("pref-accent-invalid"), p)
                        .text_size(px(11.))
                        .text_color(p.bad),
                )
            })
            .child(
                div()
                    .size(px(22.))
                    .flex_shrink_0()
                    .rounded(px(5.))
                    .bg(p.accent)
                    .border_1()
                    .border_color(p.line),
            )
            .child(
                div()
                    .w(px(108.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if invalid { p.bad } else { p.line })
                    .hover(|d| d.border_color(if invalid { p.bad } else { p.dim }))
                    .in_focus(|d| d.border_color(if invalid { p.bad } else { p.accent }))
                    .bg(p.rail)
                    .font_family(mono_font(cx))
                    .child(clipboard::input(
                        &self.accent_input,
                        Input::new(&self.accent_input)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false),
                    )),
            )
    }
    pub(crate) fn system_info_report(&self) -> String {
        let t = &self.tools;
        format!(
            "{}\n\
             Build profile: {}\n\
             Target: {} ({})\n\
             Display backend: {}\n\
             Git commit: {}\n\
             Rustc: {}\n\
             GPUI: {} · gpui-component: {} · Tokio: {} · rusqlite: {}\n\
             yt-dlp: {} ({})\n\
             FFmpeg: {} ({})\n\
             FFprobe: {} ({})\n\
             Proxy configured: {}",
            app_version_cli(),
            env!("CLIPX_BUILD_PROFILE"),
            env!("CLIPX_TARGET_ARCH"),
            env!("CLIPX_TARGET_OS"),
            clipx_platform::display_backend(),
            env!("CLIPX_GIT_COMMIT"),
            env!("CLIPX_RUSTC_VERSION"),
            env!("CLIPX_VER_GPUI"),
            env!("CLIPX_VER_GPUI_COMPONENT"),
            env!("CLIPX_VER_TOKIO"),
            env!("CLIPX_VER_RUSQLITE"),
            t.ytdlp_version,
            t.ytdlp_path,
            t.ffmpeg_version,
            t.ffmpeg_path,
            t.ffprobe_version,
            t.ffprobe_path,
            sanitize_proxy_for_log(&self.prefs.proxy),
        )
    }
    pub(crate) fn about_header_card(&self, p: Palette) -> Div {
        let short = app_version_short();
        let ver_num = short.strip_prefix('v').unwrap_or(&short);
        let version_line = i18n::t_args(
            "about-version-arch",
            &[
                ("version", ver_num.to_string().into()),
                ("arch", env!("CLIPX_TARGET_ARCH").into()),
            ],
        );
        col()
            .flex_shrink_0()
            .w_full()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .py_8()
            .px_6()
            .mt_4()
            .mb_2()
            .rounded(px(10.))
            .bg(p.rail)
            .child(
                img("clipx.svg")
                    .w(px(68.))
                    .h(px(68.))
                    .mb_2()
                    .object_fit(ObjectFit::Contain)
                    .with_fallback(move || {
                        static LOGGED: std::sync::Once = std::sync::Once::new();
                        LOGGED.call_once(|| {
                            eprintln!(
                                "ClipX: failed to load or rasterize official logo assets/icons/app/clipx.svg"
                            );
                        });
                        div()
                            .w(px(68.))
                            .h(px(68.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(p.text)
                            .font_weight(FontWeight::BOLD)
                            .child("ClipX")
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.text)
                    .child(APP_NAME),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(p.dim)
                    .child(version_line),
            )
    }
    /// Returns About's detail sections separately so the Settings Scroll Spy and
    /// subcategory anchor navigation track each heading directly by item index.
    pub(crate) fn about_sections(&self, p: Palette, cx: &Context<Self>) -> (Div, Div, Div) {
        let t = &self.tools;
        let report = self.system_info_report();
        let built_with: [(&str, String, String); 7] = [
            (
                "Rust",
                i18n::t("about-tech-rust"),
                env!("CLIPX_RUSTC_VERSION").to_string(),
            ),
            (
                "GPUI",
                i18n::t("about-tech-gpui"),
                env!("CLIPX_VER_GPUI").to_string(),
            ),
            (
                "gpui-component",
                i18n::t("about-tech-gpui-component"),
                env!("CLIPX_VER_GPUI_COMPONENT").to_string(),
            ),
            (
                "yt-dlp",
                i18n::t("about-tech-ytdlp"),
                t.ytdlp_version.clone(),
            ),
            (
                "FFmpeg",
                i18n::t("about-tech-ffmpeg"),
                t.ffmpeg_version.clone(),
            ),
            (
                "Tokio",
                i18n::t("about-tech-tokio"),
                env!("CLIPX_VER_TOKIO").to_string(),
            ),
            (
                "SQLite",
                i18n::t("about-tech-sqlite"),
                format!("rusqlite {}", env!("CLIPX_VER_RUSQLITE")),
            ),
        ];
        let build_info: [(String, String); 10] = [
            (
                i18n::t("about-app-version"),
                format!("{} ({})", app_version_display(), APP_VERSION_SEMVER),
            ),
            (
                i18n::t("about-build-profile"),
                env!("CLIPX_BUILD_PROFILE").into(),
            ),
            (
                i18n::t("about-target-arch"),
                env!("CLIPX_TARGET_ARCH").into(),
            ),
            (i18n::t("about-os"), env!("CLIPX_TARGET_OS").into()),
            (
                i18n::t("about-display-backend"),
                clipx_platform::display_backend(),
            ),
            (i18n::t("about-git-commit"), env!("CLIPX_GIT_COMMIT").into()),
            (
                i18n::t("about-rustc-version"),
                env!("CLIPX_RUSTC_VERSION").into(),
            ),
            (i18n::t("about-ytdlp-version"), t.ytdlp_version.clone()),
            (i18n::t("about-ffmpeg-version"), t.ffmpeg_version.clone()),
            (i18n::t("about-ffprobe-version"), t.ffprobe_version.clone()),
        ];

        let mono = mono_font(cx);

        let built_with_rows = col().children(built_with.into_iter().enumerate().map(
            |(i, (name, purpose, ver))| {
                row()
                    .px_4()
                    .py(px(10.))
                    .justify_between()
                    .gap_2()
                    .when(i > 0, |d| d.border_t_1().border_color(p.line.opacity(0.45)))
                    .child(
                        row()
                            .gap_3()
                            .min_w_0()
                            .child(
                                div()
                                    .w(px(132.))
                                    .flex_shrink_0()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(px(13.))
                                    .text_color(p.text)
                                    .child(name),
                            )
                            .child(caption(purpose, p)),
                    )
                    .child(caption(ver, p).flex_shrink_0())
            },
        ));
        let built_with_sec =
            settings_group(i18n::t("about-built-with"), built_with_rows, None, p, cx);

        let copy_btn = Button::new("copy-sysinfo")
            .small()
            .outline()
            .icon(icon("copy").xsmall())
            .label(i18n::t("about-copy-sysinfo"))
            .on_click(cx.listener(move |s, _, w, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(report.clone()));
                s.show_notice(i18n::t("about-sysinfo-copied"), w, cx);
                cx.notify();
            }))
            .into_any_element();
        let build_info_rows =
            col().children(build_info.into_iter().enumerate().map(|(i, (k, v))| {
                row()
                    .px_4()
                    .py(px(9.))
                    .justify_between()
                    .gap_2()
                    .when(i > 0, |d| d.border_t_1().border_color(p.line.opacity(0.45)))
                    .child(caption(k, p).flex_shrink_0())
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(12.))
                            .text_color(p.text)
                            .truncate()
                            .child(v),
                    )
            }));
        let build_info_sec = settings_group(
            i18n::t("about-build-info"),
            build_info_rows,
            Some(copy_btn),
            p,
            cx,
        );

        let credits_rows = col()
            .gap(px(6.))
            .p_4()
            .child(
                div()
                    .font_family(secondary_font(cx))
                    .text_size(px(SECONDARY))
                    .text_color(p.dim)
                    .whitespace_normal()
                    .child("ClipX desktop application · Local single-window workspace in Rust."),
            )
            .child(
                div()
                    .font_family(secondary_font(cx))
                    .text_size(px(SECONDARY))
                    .text_color(p.dim)
                    .whitespace_normal()
                    .child("Bundled fonts: JetBrains Mono (SIL OFL 1.1), Adwaita Mono, Noto Sans (SIL OFL 1.1), and Inter (SIL OFL 1.1) — licenses in assets/fonts/."),
            )
            .child(
                div()
                    .font_family(secondary_font(cx))
                    .text_size(px(SECONDARY))
                    .text_color(p.dim)
                    .whitespace_normal()
                    .child("Open-source ecosystem: Rust, GPUI, gpui-component, Lucide icons, Tokio, rusqlite, yt-dlp and FFmpeg."),
            )
            .child(
                div()
                    .font_family(secondary_font(cx))
                    .text_size(px(SECONDARY))
                    .text_color(p.dim)
                    .whitespace_normal()
                    .child("License: MIT · Repository: https://github.com/vegecederi/ClipX"),
            );
        let credits_sec =
            settings_group(i18n::t("about-project-credits"), credits_rows, None, p, cx).child(
                row().pt_2().child(
                    Button::new("quit")
                        .small()
                        .label(i18n::t("about-quit"))
                        .on_click(|_, _, cx| request_quit(cx)),
                ),
            );

        (built_with_sec, build_info_sec, credits_sec)
    }
}
