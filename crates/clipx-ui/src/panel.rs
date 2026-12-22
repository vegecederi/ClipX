use super::*;
pub(crate) fn choices(
    id: &'static str,
    label: String,
    options: Vec<String>,
    cx: &Context<Screen>,
    apply: impl Fn(&mut Screen, usize, &mut Window, &mut Context<Screen>) + 'static,
) -> AnyElement {
    let weak = cx.weak_entity();
    let apply = std::rc::Rc::new(apply);
    Button::new(id)
        .small()
        .outline()
        .label(label.clone())
        .icon(icon("chevron-down"))
        .dropdown_menu(move |mut menu, _, _| {
            menu = menu.scrollable(true).max_h(px(270.));
            for (i, item) in options.iter().enumerate() {
                let weak = weak.clone();
                let apply = apply.clone();
                menu = menu.item(
                    PopupMenuItem::new(item.clone())
                        .checked(item == &label)
                        .on_click(move |_, w, cx| {
                            let _ = weak.update(cx, |s, cx| {
                                apply(s, i, w, cx);
                                cx.notify()
                            });
                        }),
                );
            }
            menu
        })
        .into_any_element()
}
impl Screen {
    pub(crate) fn save(&self, cx: &mut Context<Self>) {
        if cx.has_global::<AppController>() {
            cx.global_mut::<AppController>().prefs = self.prefs.clone();
        }
        self.send(Request::Settings(Box::new(self.prefs.clone())));
        cx.notify()
    }
    fn folder_picker(&self, kind: usize, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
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
        row().min_w_0().child(caption(label, p)).child(
            tool(
                ["folder", "default", "bin"][kind],
                "folder-open",
                i18n::t("tip-choose-folder"),
            )
            .on_click(cx.listener(move |s, _, _, cx| s.folder_picker(kind, cx))),
        )
    }
    fn file_picker(&self, kind: usize, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select executable".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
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
            .child(
                tool(
                    ["pick-ytdlp", "pick-ffmpeg", "pick-ffprobe"][kind],
                    "folder-open",
                    i18n::t("tip-choose-executable"),
                )
                .on_click(cx.listener(move |s, _, _, cx| s.file_picker(kind, cx))),
            )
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
            .min_h(px(46.))
            .py(px(8.))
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
                                        .text_color(p.muted_icon)
                                        .hover(|d| d.bg(p.hover).text_color(p.text))
                                        .active(|d| d.bg(p.selected).text_color(p.text))
                                        .focus(|d| d.border_1().border_color(p.accent))
                                        .tooltip(move |w, cx| {
                                            gpui_component::tooltip::Tooltip::new(reset_tip.clone())
                                                .build(w, cx)
                                        })
                                        .child(icon("undo-2").xsmall())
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
                    .font_family(META_FONT)
                    .child(
                        Input::new(&self.accent_input)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false),
                    ),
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
    pub(crate) fn about_section(&self, p: Palette, cx: &Context<Self>) -> Div {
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

        let sub = |label: String| {
            caption(label.to_uppercase(), p)
                .mt_3()
                .mb_1()
                .text_size(px(11.))
                .font_weight(FontWeight::BOLD)
        };

        col()
            .flex_shrink_0()
            .gap_2()
            .pt_2()
            // Identity card with unmodified official assets/full.svg
            .child(
                row()
                    .gap_4()
                    .p_4()
                    .rounded(px(8.))
                    .bg(p.rail)
                    .border_1()
                    .border_color(p.line)
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(px(6.))
                            .bg(rgb(0x14161c))
                            .border_1()
                            .border_color(p.line)
                            .flex_shrink_0()
                            .child(
                                img("full.svg")
                                    .w(px(128.))
                                    .h(px(64.))
                                    .object_fit(ObjectFit::Contain)
                                    .with_fallback(|| {
                                        static LOGGED: std::sync::Once = std::sync::Once::new();
                                        LOGGED.call_once(|| {
                                            eprintln!(
                                                "ClipX: failed to load or rasterize official logo assets/full.svg"
                                            );
                                        });
                                        div()
                                            .w(px(128.))
                                            .h(px(64.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_color(rgb(0xffffff))
                                            .font_weight(FontWeight::BOLD)
                                            .child("ClipX")
                                            .into_any_element()
                                    }),
                            ),
                    )
                    .child(
                        col()
                            .flex_1()
                            .gap(px(4.))
                            .child(
                                row()
                                    .gap_2()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_size(px(17.))
                                            .child(APP_NAME),
                                    )
                                    .child(
                                        caption(app_version_short(), p)
                                            .text_size(px(11.))
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded(px(4.))
                                            .bg(p.badge_bg)
                                            .text_color(p.badge_text),
                                    )
                                    .child(
                                        caption(APP_CHANNEL, p)
                                            .text_size(px(11.))
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(p.line),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(p.dim)
                                    .child(i18n::t("about-description")),
                            ),
                    ),
            )
            // Built with
            .child(sub(i18n::t("about-built-with")))
            .child(
                col()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.rail)
                    .children(built_with.into_iter().enumerate().map(|(i, (name, purpose, ver))| {
                        row()
                            .px_3()
                            .py(px(7.))
                            .justify_between()
                            .when(i > 0, |d| d.border_t_1().border_color(p.line))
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
                                            .child(name),
                                    )
                                    .child(caption(purpose, p)),
                            )
                            .child(caption(ver, p).flex_shrink_0())
                    })),
            )
            // Build information
            .child(
                row()
                    .justify_between()
                    .mt_3()
                    .mb_1()
                    .child(
                        caption(i18n::t("about-build-info").to_uppercase(), p)
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD),
                    )
                    .child(
                        Button::new("copy-sysinfo")
                            .small()
                            .outline()
                            .icon(icon("copy").xsmall())
                            .label(i18n::t("about-copy-sysinfo"))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(report.clone()));
                                s.show_notice(i18n::t("about-sysinfo-copied"), w, cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                col()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.rail)
                    .children(build_info.into_iter().enumerate().map(|(i, (k, v))| {
                        row()
                            .px_3()
                            .py(px(6.))
                            .justify_between()
                            .when(i > 0, |d| d.border_t_1().border_color(p.line))
                            .child(caption(k, p).flex_shrink_0())
                            .child(
                                div()
                                    .font_family(META_FONT)
                                    .text_size(px(12.))
                                    .text_color(p.text)
                                    .truncate()
                                    .child(v),
                            )
                    })),
            )
            // Project and credits
            .child(sub(i18n::t("about-project-credits")))
            .child(
                col()
                    .gap(px(5.))
                    .p_3()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.rail)
                    .child(caption(
                        "ClipX desktop application · Local single-window workspace in Rust.",
                        p,
                    ))
                    .child(caption(
                        "Bundled fonts: JetBrains Mono (SIL OFL 1.1) and Adwaita Mono (see assets/fonts/).",
                        p,
                    ))
                    .child(caption(
                        "Open-source ecosystem: Rust, GPUI, gpui-component, Lucide icons, Tokio, rusqlite, yt-dlp and FFmpeg.",
                        p,
                    ))
                    .child(caption(
                        "License: MIT · Repository: https://github.com/vegecederi/ClipX",
                        p,
                    )),
            )
            .child(
                row().pt_2().child(
                    Button::new("quit")
                        .small()
                        .label(i18n::t("about-quit"))
                        .on_click(|_, _, cx| request_quit(cx)),
                ),
            )
    }
}
