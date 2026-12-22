use super::*;
use crate::panel::choices;

impl Screen {
    #[allow(clippy::too_many_arguments)]
    fn settings_group(
        &self,
        id: &'static str,
        title: impl Into<SharedString>,
        subsection: bool,
        expanded: bool,
        p: Palette,
        cx: &Context<Self>,
        toggle: impl Fn(&mut Screen) + 'static,
        body: impl FnOnce(Div) -> Div,
    ) -> Div {
        let title: SharedString = title.into();
        let reduce = self.prefs.reduce;
        let toggle = std::rc::Rc::new(toggle);
        let t1 = toggle.clone();
        let t2 = toggle;
        let header = row()
            .id(SharedString::from(format!("settings-sec-{id}")))
            .w_full()
            .flex_shrink_0()
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .rounded(px(5.))
            .px(px(4.))
            .when_else(
                subsection,
                |d| d.justify_start().gap(px(6.)).mt_2().py(px(5.)),
                |d| {
                    d.justify_between()
                        .mt_3()
                        .py(px(7.))
                        .border_b_1()
                        .border_color(p.line)
                },
            )
            .hover(|d| d.bg(p.hover))
            .focus(|d| d.border_1().border_color(p.accent))
            .on_click(cx.listener(move |s, _, _, cx| {
                t1(s);
                s.save(cx);
            }))
            .on_key_down(cx.listener(move |s, ev: &KeyDownEvent, _, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    t2(s);
                    s.save(cx);
                }
            }))
            .child(if subsection {
                caption(title.to_uppercase(), p)
                    .min_w_0()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
            } else {
                div().font_weight(FontWeight::SEMIBOLD).child(title)
            })
            .child(
                icon("chevron-down")
                    .xsmall()
                    .flex_shrink_0()
                    .text_color(p.dim)
                    .with_spring(
                        SharedString::from(format!("settings-chev-{id}")),
                        section_spring(
                            if expanded {
                                0.
                            } else {
                                -std::f32::consts::FRAC_PI_2
                            },
                            reduce,
                        ),
                        |i, rad| i.rotate(Radians(rad)),
                    ),
            );
        let mut group = col().flex_shrink_0().w_full().child(header);
        if expanded {
            let content = body(
                col()
                    .flex_shrink_0()
                    .w_full()
                    .gap_1()
                    .when(subsection, |d| {
                        d.pl_3().border_l_1().border_color(p.line).mt_1().mb_1()
                    }),
            );
            group = group.child(content);
        }
        group
    }

    pub fn settings(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let prefs = &self.prefs;
        let defaults = Settings {
            folder: clipx_platform::directories().1,
            ..Default::default()
        };
        macro_rules! preference {
            ($field:ident,$id:literal,$label:expr,$info:expr,$control:expr) => {
                Self::preference(
                    $id,
                    $label,
                    $info,
                    prefs.$field != defaults.$field,
                    $control,
                    p,
                    cx,
                    {
                        let value = defaults.$field.to_owned();
                        move |s, _, _| s.prefs.$field = value.to_owned()
                    },
                )
            };
        }
        macro_rules! toggle {
            ($field:ident,$id:literal,$label:expr,$info:expr) => {{
                let lbl = $label;
                preference!(
                    $field,
                    $id,
                    lbl.clone(),
                    $info,
                    gpui_component::switch::Switch::new(concat!("switch-", $id))
                        .checked(prefs.$field)
                        .color(p.accent)
                        .accessibility_label(lbl)
                        .tab_stop(true)
                        .on_change(cx.listener(|s, value: &bool, w, cx| {
                            s.prefs.$field = *value;
                            theme(&s.prefs, w, cx);
                            s.save(cx)
                        }))
                )
            }};
        }
        macro_rules! meta_toggle {
            ($field:ident,$id:literal,$label:expr,$info:expr,$disabled:expr) => {{
                let lbl = $label;
                Self::preference(
                    $id,
                    lbl.clone(),
                    $info,
                    prefs.metadata.$field != defaults.metadata.$field,
                    gpui_component::switch::Switch::new(concat!("meta-switch-", $id))
                        .checked(prefs.metadata.$field)
                        .disabled($disabled)
                        .color(p.accent)
                        .accessibility_label(lbl)
                        .tab_stop(true)
                        .on_change(cx.listener(|s, value: &bool, _, cx| {
                            s.prefs.metadata.$field = *value;
                            s.save(cx)
                        })),
                    p,
                    cx,
                    {
                        let value = defaults.metadata.$field;
                        move |s, _, _| s.prefs.metadata.$field = value
                    },
                )
            }};
        }
        macro_rules! status_vis_toggle {
            ($field:ident,$id:literal,$label:expr) => {{
                let lbl = $label;
                Self::preference(
                    $id,
                    lbl.clone(),
                    None,
                    prefs.status_bar.$field != defaults.status_bar.$field,
                    gpui_component::switch::Switch::new(concat!("sb-switch-", $id))
                        .checked(prefs.status_bar.$field)
                        .color(p.accent)
                        .accessibility_label(lbl)
                        .tab_stop(true)
                        .on_change(cx.listener(|s, value: &bool, _, cx| {
                            s.prefs.status_bar.$field = *value;
                            s.save(cx)
                        })),
                    p,
                    cx,
                    {
                        let value = defaults.status_bar.$field;
                        move |s, _, _| s.prefs.status_bar.$field = value
                    },
                )
            }};
        }
        macro_rules! choice {
            ($field:ident,$id:literal,$label:expr,$info:expr,$options:expr) => {
                preference!(
                    $field,
                    $id,
                    $label,
                    $info,
                    choices(
                        $id,
                        prefs.$field.to_string(),
                        $options.iter().map(ToString::to_string).collect(),
                        cx,
                        |s, i, w, cx| {
                            s.prefs.$field = $options[i].into();
                            theme(&s.prefs, w, cx);
                            s.save(cx)
                        }
                    )
                )
            };
        }

        // Language selector at the top of General
        let lang_codes = [i18n::LANGUAGE_SYSTEM, "en-US", "pt-BR"];
        let lang_labels = vec![
            i18n::t("pref-language-system"),
            i18n::Locale::EnUs.native_name().to_string(),
            i18n::Locale::PtBr.native_name().to_string(),
        ];
        let lang_current = match prefs.language.as_str() {
            "en-US" => i18n::Locale::EnUs.native_name().to_string(),
            "pt-BR" => i18n::Locale::PtBr.native_name().to_string(),
            _ => i18n::t("pref-language-system"),
        };
        let language_row = Self::preference(
            "language",
            i18n::t("pref-language"),
            Some(i18n::t("pref-language-info")),
            prefs.language != defaults.language,
            choices(
                "language",
                lang_current,
                lang_labels,
                cx,
                move |s, i, w, cx| {
                    s.prefs.language = lang_codes[i].into();
                    theme(&s.prefs, w, cx);
                    s.sync_placeholders(w, cx);
                    s.save(cx);
                },
            ),
            p,
            cx,
            |s, w, cx| {
                s.prefs.language = i18n::LANGUAGE_SYSTEM.into();
                theme(&s.prefs, w, cx);
                s.sync_placeholders(w, cx);
            },
        );

        let theme_codes = ["Dark", "Light", "Automatic"];
        let theme_labels = vec![
            i18n::t("pref-theme-dark"),
            i18n::t("pref-theme-light"),
            i18n::t("pref-auto"),
        ];
        let theme_current = match prefs.theme.as_str() {
            "Light" => i18n::t("pref-theme-light"),
            "Automatic" => i18n::t("pref-auto"),
            _ => i18n::t("pref-theme-dark"),
        };
        let theme_row = Self::preference(
            "theme",
            i18n::t("pref-theme"),
            None,
            prefs.theme != defaults.theme,
            choices(
                "theme",
                theme_current,
                theme_labels,
                cx,
                move |s, i, w, cx| {
                    s.prefs.theme = theme_codes[i].into();
                    theme(&s.prefs, w, cx);
                    s.save(cx);
                },
            ),
            p,
            cx,
            |s, w, cx| {
                s.prefs.theme = "Dark".into();
                theme(&s.prefs, w, cx);
            },
        );

        let accent_row = Self::preference(
            "accent-color",
            i18n::t("pref-accent"),
            Some(i18n::t("pref-accent-info")),
            !prefs.accent.is_empty(),
            self.accent_control(p, cx),
            p,
            cx,
            |s, w, cx| {
                s.prefs.accent.clear();
                let light = !Theme::global(cx).is_dark();
                set(&s.accent_input, default_accent_hex(light).into(), w, cx);
            },
        );
        let speed_raw = self.speed_limit_input.read(cx).value().to_string();
        let speed_invalid =
            !speed_raw.trim().is_empty() && speed_raw.trim().parse::<u32>().is_err();
        let speed_limit_row = Self::preference(
            "speed-limit",
            i18n::t("pref-speed-limit"),
            Some(i18n::t("pref-limit-speed-info")),
            prefs.speed_limit != defaults.speed_limit || prefs.speed_unit != defaults.speed_unit,
            row()
                .gap_2()
                .when(speed_invalid, |d| {
                    d.child(caption("0-9", p).text_size(px(11.)).text_color(p.bad))
                })
                .child(
                    div()
                        .w(px(86.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(if speed_invalid { p.bad } else { p.line })
                        .bg(p.rail)
                        .font_family(META_FONT)
                        .child(
                            Input::new(&self.speed_limit_input)
                                .small()
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false),
                        ),
                )
                .child(choices(
                    "speed-unit",
                    prefs.speed_unit.clone(),
                    vec!["KiB/s".into(), "MiB/s".into()],
                    cx,
                    |s, i, _, _| {
                        s.prefs.speed_unit = ["KiB/s", "MiB/s"][i].into();
                        s.send(Request::Settings(Box::new(s.prefs.clone())));
                    },
                )),
            p,
            cx,
            |s, w, cx| {
                s.prefs.speed_limit = 0;
                s.prefs.speed_unit = "MiB/s".into();
                set(&s.speed_limit_input, "0".into(), w, cx);
            },
        );
        let proxy_raw = self.proxy_input.read(cx).value().to_string();
        let proxy_invalid = !valid_proxy(&proxy_raw);
        let proxy_row = Self::preference(
            "proxy",
            i18n::t("pref-proxy"),
            Some(i18n::t("pref-proxy-info")),
            !prefs.proxy.is_empty(),
            row()
                .gap_2()
                .when(proxy_invalid, |d| {
                    d.child(
                        caption("http(s):// | socks5://", p)
                            .text_size(px(11.))
                            .text_color(p.bad),
                    )
                })
                .child(
                    div()
                        .w(px(230.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(if proxy_invalid { p.bad } else { p.line })
                        .bg(p.rail)
                        .font_family(META_FONT)
                        .child(
                            Input::new(&self.proxy_input)
                                .small()
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false),
                        ),
                ),
            p,
            cx,
            |s, w, cx| {
                s.prefs.proxy.clear();
                set(&s.proxy_input, String::new(), w, cx);
            },
        );
        let auto_lbl = i18n::t("pref-auto");
        let threads_label = if prefs.ffmpeg_threads == 0 {
            auto_lbl.clone()
        } else {
            prefs.ffmpeg_threads.to_string()
        };
        let threads_row = Self::preference(
            "ffmpeg-threads",
            i18n::t("pref-ffmpeg-threads"),
            None,
            prefs.ffmpeg_threads != defaults.ffmpeg_threads,
            choices(
                "ffmpeg-threads",
                threads_label,
                vec![
                    auto_lbl,
                    "1".into(),
                    "2".into(),
                    "4".into(),
                    "8".into(),
                    "16".into(),
                ],
                cx,
                |s, i, _, _| {
                    s.prefs.ffmpeg_threads = [0, 1, 2, 4, 8, 16][i];
                    s.send(Request::Settings(Box::new(s.prefs.clone())));
                },
            ),
            p,
            cx,
            |s, _, _| s.prefs.ffmpeg_threads = 0,
        );
        let term_enable_lbl = i18n::t("pref-terminal-enable");
        let term_enable_row = Self::preference(
            "enable-terminal",
            term_enable_lbl.clone(),
            Some(i18n::t("pref-terminal-enable-info")),
            prefs.terminal.enabled != defaults.terminal.enabled,
            gpui_component::switch::Switch::new("switch-enable-terminal")
                .checked(prefs.terminal.enabled)
                .color(p.accent)
                .accessibility_label(term_enable_lbl)
                .tab_stop(true)
                .on_change(cx.listener(|s, value: &bool, w, cx| {
                    if *value {
                        s.confirm_enable_terminal(None, w, cx);
                    } else {
                        s.prefs.terminal.enabled = false;
                        if !s.prefs.terminal.preserve_session_logs {
                            s.terminal.clear(None);
                        }
                        if s.page == Page::Terminal {
                            s.page(Page::Downloads, w, cx);
                        }
                        s.save(cx);
                    }
                })),
            p,
            cx,
            |s, w, cx| {
                s.prefs.terminal.enabled = false;
                if s.page == Page::Terminal {
                    s.page(Page::Downloads, w, cx);
                }
            },
        );
        let term_autoscroll_lbl = i18n::t("pref-terminal-autoscroll");
        let term_autoscroll_row = Self::preference(
            "term-autoscroll",
            term_autoscroll_lbl.clone(),
            None,
            prefs.terminal.auto_scroll != defaults.terminal.auto_scroll,
            gpui_component::switch::Switch::new("switch-term-autoscroll")
                .checked(prefs.terminal.auto_scroll)
                .color(p.accent)
                .accessibility_label(term_autoscroll_lbl)
                .tab_stop(true)
                .on_change(cx.listener(|s, v: &bool, _, cx| {
                    s.prefs.terminal.auto_scroll = *v;
                    s.save(cx);
                })),
            p,
            cx,
            |s, _, _| s.prefs.terminal.auto_scroll = true,
        );
        let term_wrap_lbl = i18n::t("pref-terminal-wordwrap");
        let term_wrap_row = Self::preference(
            "term-wordwrap",
            term_wrap_lbl.clone(),
            None,
            prefs.terminal.word_wrap != defaults.terminal.word_wrap,
            gpui_component::switch::Switch::new("switch-term-wrap")
                .checked(prefs.terminal.word_wrap)
                .color(p.accent)
                .accessibility_label(term_wrap_lbl)
                .tab_stop(true)
                .on_change(cx.listener(|s, v: &bool, _, cx| {
                    s.prefs.terminal.word_wrap = *v;
                    s.save(cx);
                })),
            p,
            cx,
            |s, _, _| s.prefs.terminal.word_wrap = false,
        );
        let scrollback_vals = [2000usize, 5000, 10_000, 25_000, 50_000];
        let term_scrollback_row = Self::preference(
            "term-scrollback",
            i18n::t("pref-terminal-scrollback"),
            None,
            prefs.terminal.scrollback_limit != defaults.terminal.scrollback_limit,
            choices(
                "term-scrollback",
                i18n::fmt_integer(prefs.terminal.scrollback_limit as u64),
                scrollback_vals
                    .iter()
                    .map(|&v| i18n::fmt_integer(v as u64))
                    .collect(),
                cx,
                move |s, i, _, cx| {
                    s.prefs.terminal.scrollback_limit = scrollback_vals[i];
                    s.save(cx);
                },
            ),
            p,
            cx,
            |s, _, _| s.prefs.terminal.scrollback_limit = 10_000,
        );
        let term_preserve_lbl = i18n::t("pref-terminal-preserve");
        let term_preserve_row = Self::preference(
            "term-preserve",
            term_preserve_lbl.clone(),
            None,
            prefs.terminal.preserve_session_logs != defaults.terminal.preserve_session_logs,
            gpui_component::switch::Switch::new("switch-term-preserve")
                .checked(prefs.terminal.preserve_session_logs)
                .color(p.accent)
                .accessibility_label(term_preserve_lbl)
                .tab_stop(true)
                .on_change(cx.listener(|s, v: &bool, _, cx| {
                    s.prefs.terminal.preserve_session_logs = *v;
                    s.save(cx);
                })),
            p,
            cx,
            |s, _, _| s.prefs.terminal.preserve_session_logs = false,
        );
        let term_font_row = Self::preference(
            "term-font-size",
            i18n::t("pref-terminal-font-size"),
            None,
            prefs.terminal.font_size != defaults.terminal.font_size,
            choices(
                "term-font-size",
                format!("{} px", prefs.terminal.font_size),
                ["11 px", "12 px", "13 px", "14 px", "15 px"]
                    .map(String::from)
                    .to_vec(),
                cx,
                |s, i, _, cx| {
                    s.prefs.terminal.font_size = [11, 12, 13, 14, 15][i];
                    s.save(cx);
                },
            ),
            p,
            cx,
            |s, _, _| s.prefs.terminal.font_size = 12,
        );

        let meta_disabled = !prefs.metadata.show_technical;
        let report_for_diag = self.system_info_report();
        let sec = &prefs.sections;

        let general_sec = self.settings_group(
            "general",
            i18n::t("settings-section-general"),
            false,
            sec.general,
            p,
            cx,
            |s| s.prefs.sections.general = !s.prefs.sections.general,
            |d| {
                d.child(language_row)
                    .child(toggle!(
                        clipboard,
                        "clipboard",
                        i18n::t("pref-clipboard"),
                        Some(i18n::t("pref-clipboard-info"))
                    ))
                    .child(toggle!(
                        notifications,
                        "notifications",
                        i18n::t("pref-notifications"),
                        Some(i18n::t("pref-notifications-info"))
                    ))
                    .child(toggle!(
                        minimize,
                        "minimize",
                        i18n::t("pref-minimize"),
                        Some(i18n::t("pref-minimize-info"))
                    ))
                    .child(toggle!(
                        open_on_double_click,
                        "open-double-click",
                        i18n::t("pref-open-double-click"),
                        Some(i18n::t("pref-open-double-click-info"))
                    ))
                    .child(toggle!(
                        open_on_enter,
                        "open-enter",
                        i18n::t("pref-open-enter"),
                        Some(i18n::t("pref-open-enter-info"))
                    ))
            },
        );

        let metadata_sub = self.settings_group(
            "metadata",
            i18n::t("settings-sub-metadata"),
            true,
            sec.download_metadata,
            p,
            cx,
            |s| s.prefs.sections.download_metadata = !s.prefs.sections.download_metadata,
            |d| {
                d.child(meta_toggle!(
                    show_technical,
                    "meta-show",
                    i18n::t("pref-meta-show"),
                    None,
                    false
                ))
                .child(meta_toggle!(
                    format,
                    "meta-format",
                    i18n::t("pref-meta-format"),
                    None,
                    meta_disabled
                ))
                .child(meta_toggle!(
                    resolution,
                    "meta-resolution",
                    i18n::t("pref-meta-resolution"),
                    None,
                    meta_disabled
                ))
                .child(meta_toggle!(
                    fps,
                    "meta-fps",
                    i18n::t("pref-meta-fps"),
                    None,
                    meta_disabled
                ))
                .child(meta_toggle!(
                    codecs,
                    "meta-codecs",
                    i18n::t("pref-meta-codecs"),
                    None,
                    meta_disabled
                ))
                .child(meta_toggle!(
                    bitrate,
                    "meta-bitrate",
                    i18n::t("pref-meta-bitrate"),
                    None,
                    meta_disabled
                ))
                .child(meta_toggle!(
                    file_size,
                    "meta-size",
                    i18n::t("pref-meta-size"),
                    None,
                    meta_disabled
                ))
                .child(meta_toggle!(
                    duration,
                    "meta-duration",
                    i18n::t("pref-meta-duration"),
                    None,
                    meta_disabled
                ))
                .child(meta_toggle!(
                    author,
                    "meta-author",
                    i18n::t("pref-meta-author"),
                    None,
                    meta_disabled
                ))
                .child(meta_toggle!(
                    platform,
                    "meta-platform",
                    i18n::t("pref-meta-platform"),
                    None,
                    meta_disabled
                ))
                .child(meta_toggle!(
                    completion_date,
                    "meta-date",
                    i18n::t("pref-meta-date"),
                    None,
                    meta_disabled
                ))
            },
        );

        let status_bar_sub = self.settings_group(
            "statusbar",
            i18n::t("settings-sub-statusbar"),
            true,
            sec.status_bar,
            p,
            cx,
            |s| s.prefs.sections.status_bar = !s.prefs.sections.status_bar,
            |d| {
                d.child(status_vis_toggle!(
                    show_sidebar,
                    "sb-sidebar",
                    i18n::t("pref-sb-sidebar")
                ))
                .child(status_vis_toggle!(
                    show_status,
                    "sb-status",
                    i18n::t("pref-sb-status")
                ))
                .child(status_vis_toggle!(
                    show_speed,
                    "sb-speed",
                    i18n::t("pref-sb-speed")
                ))
                .child(status_vis_toggle!(
                    show_alerts,
                    "sb-alerts",
                    i18n::t("pref-sb-alerts")
                ))
                .child(status_vis_toggle!(
                    show_settings,
                    "sb-settings",
                    i18n::t("pref-sb-settings")
                ))
                .child(
                    row().pt_1().child(
                        Button::new("reset-statusbar")
                            .small()
                            .outline()
                            .label(i18n::t("pref-sb-reset"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.prefs.status_bar = StatusBarLayout::default();
                                s.status_dock_seq = s.status_dock_seq.wrapping_add(1);
                                s.save(cx);
                            })),
                    ),
                )
            },
        );

        let appearance_sec = self.settings_group(
            "appearance",
            i18n::t("settings-section-appearance"),
            false,
            sec.appearance,
            p,
            cx,
            |s| s.prefs.sections.appearance = !s.prefs.sections.appearance,
            |d| {
                d.child(theme_row)
                    .child(accent_row)
                    .child(toggle!(
                        reduce,
                        "reduce-motion",
                        i18n::t("pref-reduce-motion"),
                        Some(i18n::t("pref-reduce-motion-info"))
                    ))
                    .child(metadata_sub)
                    .child(status_bar_sub)
            },
        );

        let downloads_sec = self.settings_group(
            "downloads",
            i18n::t("settings-section-downloads"),
            false,
            sec.downloads,
            p,
            cx,
            |s| s.prefs.sections.downloads = !s.prefs.sections.downloads,
            |d| {
                d.child(preference!(
                    folder,
                    "folder",
                    i18n::t("pref-folder"),
                    Some(i18n::t("pref-folder-info")),
                    self.path(1, p, cx)
                ))
                .child(choice!(
                    limit,
                    "limit",
                    i18n::t("pref-limit"),
                    Some(i18n::t("pref-limit-info")),
                    [1usize, 2, 3, 4, 5, 6, 7, 8]
                ))
                .child(choice!(
                    video,
                    "video-format",
                    i18n::t("pref-video-format"),
                    None,
                    ["mp4", "webm", "mkv"]
                ))
                .child(choice!(
                    audio,
                    "audio-format",
                    i18n::t("pref-audio-format"),
                    None,
                    ["mp3", "m4a", "opus", "flac", "wav", "best"]
                ))
                .child(choice!(
                    quality,
                    "height",
                    i18n::t("pref-height"),
                    None,
                    [0u32, 480, 720, 1080, 1440, 2160]
                ))
            },
        );

        let network_sub = self.settings_group(
            "network",
            i18n::t("settings-sub-network"),
            true,
            sec.network,
            p,
            cx,
            |s| s.prefs.sections.network = !s.prefs.sections.network,
            |d| {
                d.child(toggle!(
                    limit_speed,
                    "limit-speed",
                    i18n::t("pref-limit-speed"),
                    Some(i18n::t("pref-limit-speed-info"))
                ))
                .child(speed_limit_row)
                .child(choice!(
                    concurrent_fragments,
                    "concurrent-fragments",
                    i18n::t("pref-concurrent-fragments"),
                    Some(i18n::t("pref-concurrent-fragments-info")),
                    [1u32, 2, 4, 6, 8, 12, 16]
                ))
                .child(choice!(
                    socket_timeout,
                    "timeout",
                    i18n::t("pref-timeout"),
                    Some(i18n::t("pref-timeout-info")),
                    [10u32, 20, 30, 60, 120]
                ))
                .child(choice!(
                    retries,
                    "retries",
                    i18n::t("pref-retries"),
                    None,
                    [0u32, 3, 5, 10, 20, 50]
                ))
                .child(choice!(
                    fragment_retries,
                    "fragment-retries",
                    i18n::t("pref-fragment-retries"),
                    None,
                    [0u32, 3, 5, 10, 20, 50]
                ))
                .child(proxy_row)
            },
        );

        let behavior_sub = self.settings_group(
            "behavior",
            i18n::t("settings-sub-behavior"),
            true,
            sec.download_behavior,
            p,
            cx,
            |s| s.prefs.sections.download_behavior = !s.prefs.sections.download_behavior,
            |d| {
                d.child(toggle!(
                    resume_incomplete,
                    "resume",
                    i18n::t("pref-resume"),
                    None
                ))
                .child(toggle!(
                    keep_partial,
                    "keep-partial",
                    i18n::t("pref-keep-partial"),
                    None
                ))
                .child(toggle!(
                    restrict_filenames,
                    "restrict-filenames",
                    i18n::t("pref-restrict-filenames"),
                    None
                ))
                .child(toggle!(
                    embed_metadata,
                    "embed-metadata",
                    i18n::t("pref-embed-metadata"),
                    None
                ))
                .child(toggle!(
                    embed_thumbnail,
                    "embed-thumbnail",
                    i18n::t("pref-embed-thumbnail"),
                    None
                ))
                .child(toggle!(
                    embed_subtitles,
                    "embed-subtitles",
                    i18n::t("pref-embed-subtitles"),
                    None
                ))
                .child(toggle!(
                    write_description,
                    "write-description",
                    i18n::t("pref-write-description"),
                    None
                ))
                .child(toggle!(
                    write_info_json,
                    "write-info-json",
                    i18n::t("pref-write-info-json"),
                    None
                ))
            },
        );

        let postproc_sub = self.settings_group(
            "postproc",
            i18n::t("settings-sub-postprocessing"),
            true,
            sec.post_processing,
            p,
            cx,
            |s| s.prefs.sections.post_processing = !s.prefs.sections.post_processing,
            |d| {
                d.child(toggle!(
                    keep_original,
                    "keep-original",
                    i18n::t("pref-keep-original"),
                    None
                ))
                .child(choice!(
                    audio_quality,
                    "audio-quality",
                    i18n::t("pref-audio-quality"),
                    None,
                    ["0", "320k", "256k", "192k", "128k"]
                ))
                .child(choice!(
                    audio_codec,
                    "audio-codec",
                    i18n::t("pref-audio-codec"),
                    None,
                    ["Auto", "mp3", "aac", "opus", "flac", "vorbis"]
                ))
                .child(threads_row)
            },
        );

        let update_tip = if self.tools.ytdlp_can_update {
            i18n::t("pref-update-ytdlp")
        } else {
            i18n::t("tool-system-managed")
        };
        let tools_sub = self.settings_group(
            "tools-diag",
            i18n::t("settings-sub-tools"),
            true,
            sec.tools_diagnostics,
            p,
            cx,
            |s| s.prefs.sections.tools_diagnostics = !s.prefs.sections.tools_diagnostics,
            |d| {
                d.child(preference!(
                    binaries,
                    "binaries",
                    i18n::t("pref-folder"),
                    None,
                    self.path(2, p, cx)
                ))
                .child(preference!(
                    ytdlp_path,
                    "ytdlp-path",
                    i18n::t("pref-ytdlp-path"),
                    None,
                    self.tool_path_control(0, &prefs.ytdlp_path, &self.tools.ytdlp_path, p, cx)
                ))
                .child(preference!(
                    ffmpeg_path,
                    "ffmpeg-path",
                    i18n::t("pref-ffmpeg-path"),
                    None,
                    self.tool_path_control(1, &prefs.ffmpeg_path, &self.tools.ffmpeg_path, p, cx)
                ))
                .child(preference!(
                    ffprobe_path,
                    "ffprobe-path",
                    i18n::t("pref-ffprobe-path"),
                    None,
                    self.tool_path_control(2, &prefs.ffprobe_path, &self.tools.ffprobe_path, p, cx)
                ))
                .child(caption(self.versions.clone(), p).py_1())
                .child(
                    row()
                        .flex_wrap()
                        .gap_2()
                        .py_2()
                        .child(
                            Button::new("check-ytdlp")
                                .small()
                                .outline()
                                .label(i18n::t("pref-check-updates"))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.maintenance_msg = Some((true, i18n::t("tool-checking")));
                                    s.send(Request::CheckYtdlpUpdate);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("update-ytdlp")
                                .small()
                                .outline()
                                .disabled(!self.tools.ytdlp_can_update)
                                .label(i18n::t("pref-update-ytdlp"))
                                .tooltip(update_tip)
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.maintenance_msg = Some((true, i18n::t("tool-updating")));
                                    s.send(Request::UpdateYtdlp);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("open-logs")
                                .small()
                                .outline()
                                .label(i18n::t("pref-open-logs"))
                                .on_click(|_, _, _| {
                                    clipx_platform::open(clipx_platform::logs_dir())
                                }),
                        )
                        .child(
                            Button::new("clear-cache")
                                .small()
                                .outline()
                                .label(i18n::t("pref-clear-thumbs"))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.maintenance_msg = Some((true, i18n::t("tool-cache-cleared")));
                                    s.send(Request::ClearThumbnailCache);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("copy-diag")
                                .small()
                                .outline()
                                .label(i18n::t("pref-copy-diag"))
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        report_for_diag.clone(),
                                    ));
                                    s.show_notice(i18n::t("tool-diag-copied"), w, cx);
                                    cx.notify();
                                })),
                        ),
                )
                .when_some(self.maintenance_msg.clone(), |d, (ok, msg)| {
                    d.child(caption(msg, p).text_color(if ok { p.ok } else { p.bad }))
                })
            },
        );

        let terminal_sub = self.settings_group(
            "terminal",
            i18n::t("settings-sub-terminal"),
            true,
            sec.terminal,
            p,
            cx,
            |s| s.prefs.sections.terminal = !s.prefs.sections.terminal,
            |d| {
                d.child(term_enable_row)
                    .child(toggle!(
                        verbose_logging,
                        "verbose-logging",
                        i18n::t("pref-verbose"),
                        Some(i18n::t("pref-verbose-info"))
                    ))
                    .child(term_autoscroll_row)
                    .child(term_wrap_row)
                    .child(term_scrollback_row)
                    .child(term_preserve_row)
                    .child(term_font_row)
            },
        );

        let advanced_sec = self.settings_group(
            "advanced",
            i18n::t("settings-section-advanced"),
            false,
            sec.advanced,
            p,
            cx,
            |s| s.prefs.sections.advanced = !s.prefs.sections.advanced,
            |d| {
                d.child(network_sub)
                    .child(behavior_sub)
                    .child(postproc_sub)
                    .child(tools_sub)
                    .child(terminal_sub)
            },
        );

        let about_sec = self.settings_group(
            "about",
            i18n::t("settings-section-about"),
            false,
            sec.about,
            p,
            cx,
            |s| s.prefs.sections.about = !s.prefs.sections.about,
            |d| d.child(self.about_section(p, cx)),
        );

        col()
            .flex_1()
            .px_6()
            .pb_8()
            .gap_1()
            .child(general_sec)
            .child(appearance_sec)
            .child(downloads_sec)
            .child(advanced_sec)
            .child(about_sec)
            .overflow_y_scrollbar()
            .id("settings-scroll")
            .into_any_element()
    }
}
