use super::*;
use crate::{panel::choices, settings_window::SettingsPage};
use gpui_component::switch::Switch;

impl Screen {
    #[allow(dead_code)]
    pub fn settings(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let mut sections = Vec::new();
        for page in [
            SettingsPage::General,
            SettingsPage::Appearance,
            SettingsPage::Notifications,
            SettingsPage::Downloads,
            SettingsPage::Network,
            SettingsPage::Advanced,
            SettingsPage::Tools,
            SettingsPage::Terminal,
            SettingsPage::About,
        ] {
            sections.extend(self.settings_sections(page, p, cx));
        }
        col()
            .flex_1()
            .px_6()
            .pt_4()
            .pb_8()
            .gap_2()
            .children(sections)
            .overflow_y_scrollbar()
            .id("settings-scroll-legacy")
            .into_any_element()
    }

    /// Lazily constructs only the flat section blocks for `page`, enabling fast
    /// cold start, anchor scrolling within multi-section pages, and Scroll Spy.
    pub(crate) fn settings_sections(
        &self,
        page: SettingsPage,
        p: Palette,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let prefs = &self.prefs;
        let defaults = Settings {
            folder: clipx_platform::default_downloads_dir(),
            ..Default::default()
        };

        macro_rules! flat_group {
            ($title:expr, $body:expr) => {{ crate::panel::settings_group($title, $body(col().flex_shrink_0()), None, p, cx) }};
        }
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

        match page {
            SettingsPage::General => {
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

                vec![flat_group!(
                    i18n::t("settings-section-general"),
                    |d: Div| d
                        .child(language_row)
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
                )]
            }

            SettingsPage::Appearance => {
                let mut theme_codes: Vec<&'static str> = vec![clipx_core::theme::THEME_SYSTEM];
                let mut theme_labels: Vec<String> = vec![i18n::t("pref-theme-system")];
                for id in ThemeId::ALL {
                    theme_codes.push(id.id());
                    let label = match id {
                        ThemeId::DefaultDark => i18n::t("pref-theme-default-dark"),
                        ThemeId::DefaultLight => i18n::t("pref-theme-default-light"),
                        other => other.display_name().to_string(),
                    };
                    theme_labels.push(label);
                }
                let current_pref = ThemePreference::parse(&prefs.theme);
                let default_pref = ThemePreference::parse(&defaults.theme);
                let theme_current = match current_pref {
                    ThemePreference::System => i18n::t("pref-theme-system"),
                    ThemePreference::Theme(ThemeId::DefaultDark) => {
                        i18n::t("pref-theme-default-dark")
                    }
                    ThemePreference::Theme(ThemeId::DefaultLight) => {
                        i18n::t("pref-theme-default-light")
                    }
                    ThemePreference::Theme(other) => other.display_name().to_string(),
                };
                let theme_row = Self::preference(
                    "theme",
                    i18n::t("pref-theme"),
                    None,
                    current_pref != default_pref,
                    theme_reveal::track_theme_selector_anchor(choices(
                        "theme",
                        theme_current,
                        theme_labels,
                        cx,
                        move |s, i, w, cx| {
                            s.prefs.theme = theme_codes[i].into();
                            theme(&s.prefs, w, cx);
                            if s.prefs.accent.is_empty() {
                                let def_hex = default_accent_hex(active_theme_id(cx));
                                s.accent_input.update(cx, |input, cx| {
                                    input.set_placeholder(def_hex, w, cx);
                                    input.set_value(def_hex, w, cx);
                                });
                            }
                            s.save(cx);
                        },
                    ))
                    .into_any_element(),
                    p,
                    cx,
                    |s, w, cx| {
                        s.prefs.theme = ThemeId::DefaultDark.id().into();
                        theme(&s.prefs, w, cx);
                        if s.prefs.accent.is_empty() {
                            let def_hex = default_accent_hex(active_theme_id(cx));
                            s.accent_input.update(cx, |input, cx| {
                                input.set_placeholder(def_hex, w, cx);
                                input.set_value(def_hex, w, cx);
                            });
                        }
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
                        theme(&s.prefs, w, cx);
                        let def_hex = default_accent_hex(active_theme_id(cx));
                        s.accent_input.update(cx, |input, cx| {
                            input.set_placeholder(def_hex, w, cx);
                            input.set_value(def_hex, w, cx);
                        });
                    },
                );
                let font_options: Vec<String> = clipx_core::AVAILABLE_FONTS
                    .iter()
                    .map(|&f| f.to_string())
                    .collect();
                let current_primary = clipx_core::normalize_font_family(
                    &prefs.primary_font,
                    clipx_core::DEFAULT_PRIMARY_FONT,
                );
                let current_secondary = clipx_core::normalize_font_family(
                    &prefs.secondary_font,
                    clipx_core::DEFAULT_SECONDARY_FONT,
                );
                let primary_font_row = Self::preference(
                    "primary-font",
                    i18n::t("pref-primary-font"),
                    Some(i18n::t("pref-primary-font-info")),
                    current_primary != clipx_core::DEFAULT_PRIMARY_FONT,
                    choices(
                        "primary-font",
                        current_primary.to_string(),
                        font_options.clone(),
                        cx,
                        |s, i, _, cx| {
                            if let Some(&family) = clipx_core::AVAILABLE_FONTS.get(i) {
                                s.prefs.primary_font = family.into();
                                set_active_fonts(
                                    &s.prefs.primary_font,
                                    &s.prefs.secondary_font,
                                    cx,
                                );
                                s.save(cx);
                            }
                        },
                    ),
                    p,
                    cx,
                    |s, _, cx| {
                        s.prefs.primary_font = clipx_core::DEFAULT_PRIMARY_FONT.into();
                        set_active_fonts(&s.prefs.primary_font, &s.prefs.secondary_font, cx);
                    },
                );
                let secondary_font_row = Self::preference(
                    "secondary-font",
                    i18n::t("pref-secondary-font"),
                    Some(i18n::t("pref-secondary-font-info")),
                    current_secondary != clipx_core::DEFAULT_SECONDARY_FONT,
                    choices(
                        "secondary-font",
                        current_secondary.to_string(),
                        font_options,
                        cx,
                        |s, i, _, cx| {
                            if let Some(&family) = clipx_core::AVAILABLE_FONTS.get(i) {
                                s.prefs.secondary_font = family.into();
                                set_active_fonts(
                                    &s.prefs.primary_font,
                                    &s.prefs.secondary_font,
                                    cx,
                                );
                                s.save(cx);
                            }
                        },
                    ),
                    p,
                    cx,
                    |s, _, cx| {
                        s.prefs.secondary_font = clipx_core::DEFAULT_SECONDARY_FONT.into();
                        set_active_fonts(&s.prefs.primary_font, &s.prefs.secondary_font, cx);
                    },
                );
                let meta_disabled = !prefs.metadata.show_technical;

                // Anchor 0: Theme · Anchor 1: Fonts · Anchor 2: Download metadata · Anchor 3: Status bar
                vec![
                    flat_group!(i18n::t("settings-sub-theme"), |d: Div| d
                        .child(theme_row)
                        .child(accent_row)
                        .child(toggle!(
                            reduce,
                            "reduce-motion",
                            i18n::t("pref-reduce-motion"),
                            Some(i18n::t("pref-reduce-motion-info"))
                        ))),
                    flat_group!(i18n::t("settings-sub-fonts"), |d: Div| d
                        .child(primary_font_row)
                        .child(secondary_font_row)),
                    flat_group!(i18n::t("settings-sub-metadata"), |d: Div| d
                        .child(meta_toggle!(
                            show_type_icons,
                            "meta-type-icons",
                            i18n::t("pref-meta-type-icons"),
                            Some(i18n::t("pref-meta-type-icons-info")),
                            false
                        ))
                        .child(meta_toggle!(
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
                        ))),
                    flat_group!(i18n::t("settings-sub-statusbar"), |d: Div| d
                        .child(status_vis_toggle!(
                            show_bar,
                            "sb-show-bar",
                            i18n::t("pref-sb-show")
                        ))
                        .child(status_vis_toggle!(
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
                        .child(Self::preference(
                            "reset-statusbar",
                            i18n::t("pref-sb-reset"),
                            Some(i18n::t("pref-sb-reset-desc")),
                            false,
                            Button::new("reset-statusbar")
                                .small()
                                .outline()
                                .rounded(px(6.))
                                .h(px(28.))
                                .px_3()
                                .label(i18n::t("action-reset"))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.prefs.status_bar = StatusBarLayout::default();
                                    s.status_dock_seq = s.status_dock_seq.wrapping_add(1);
                                    s.save(cx);
                                })),
                            p,
                            cx,
                            |_, _, _| {},
                        ))),
                ]
            }

            SettingsPage::Notifications => {
                let np = &prefs.notification_prefs;
                let nd = &defaults.notification_prefs;
                let master_enabled = np.enabled && prefs.notifications;
                macro_rules! notif_toggle {
                    ($field:ident, $id:literal, $label:expr, $info:expr, $disabled:expr) => {{
                        let cur = np.$field;
                        let def = nd.$field;
                        let disabled = $disabled;
                        Self::preference(
                            $id,
                            $label,
                            $info,
                            cur != def,
                            Switch::new($id)
                                .checked(cur)
                                .disabled(disabled)
                                .on_click(cx.listener(move |s, checked: &bool, _, cx| {
                                    s.prefs.notification_prefs.$field = *checked;
                                    s.save(cx);
                                })),
                            p,
                            cx,
                            move |s, _, _| {
                                s.prefs.notification_prefs.$field = def;
                            },
                        )
                    }};
                }
                let master_row = Self::preference(
                    "notif-enabled",
                    i18n::t("pref-notif-enabled"),
                    Some(i18n::t("pref-notif-enabled-info")),
                    master_enabled != nd.enabled,
                    Switch::new("notif-enabled")
                        .checked(master_enabled)
                        .on_click(cx.listener(|s, checked: &bool, _, cx| {
                            s.prefs.notifications = *checked;
                            s.prefs.notification_prefs.enabled = *checked;
                            s.save(cx);
                        })),
                    p,
                    cx,
                    |s, _, _| {
                        s.prefs.notifications = true;
                        s.prefs.notification_prefs.enabled = true;
                    },
                );
                let sub_disabled = !master_enabled;
                vec![flat_group!(
                    i18n::t("settings-section-notifications"),
                    |d: Div| d
                        .child(master_row)
                        .child(notif_toggle!(
                            downloads,
                            "notif-downloads",
                            i18n::t("pref-notif-downloads"),
                            Some(i18n::t("pref-notif-downloads-info")),
                            sub_disabled
                        ))
                        .child(notif_toggle!(
                            conversions,
                            "notif-conversions",
                            i18n::t("pref-notif-conversions"),
                            Some(i18n::t("pref-notif-conversions-info")),
                            sub_disabled
                        ))
                        .child(notif_toggle!(
                            compressions,
                            "notif-compressions",
                            i18n::t("pref-notif-compressions"),
                            Some(i18n::t("pref-notif-compressions-info")),
                            sub_disabled
                        ))
                        .child(notif_toggle!(
                            errors,
                            "notif-errors",
                            i18n::t("pref-notif-errors"),
                            Some(i18n::t("pref-notif-errors-info")),
                            sub_disabled
                        ))
                        .child(notif_toggle!(
                            when_focused,
                            "notif-when-focused",
                            i18n::t("pref-notif-when-focused"),
                            Some(i18n::t("pref-notif-when-focused-info")),
                            sub_disabled
                        ))
                )]
            }

            SettingsPage::Downloads => {
                let behavior_labels = vec![
                    i18n::t("behavior-ask"),
                    i18n::t("behavior-smart"),
                    i18n::t("behavior-custom"),
                    i18n::t("behavior-batch"),
                ];
                let current_behavior = match prefs.new_download_behavior {
                    NewDownloadBehavior::Ask => i18n::t("behavior-ask"),
                    NewDownloadBehavior::Smart => i18n::t("behavior-smart"),
                    NewDownloadBehavior::Custom => i18n::t("behavior-custom"),
                    NewDownloadBehavior::Batch => i18n::t("behavior-batch"),
                };
                let behavior_row = Self::preference(
                    "new-download-behavior",
                    i18n::t("pref-new-download-behavior"),
                    Some(i18n::t("pref-new-download-behavior-desc")),
                    prefs.new_download_behavior != defaults.new_download_behavior,
                    choices(
                        "new-download-behavior",
                        current_behavior,
                        behavior_labels,
                        cx,
                        |s, i, _, _| {
                            s.prefs.new_download_behavior = match i {
                                1 => NewDownloadBehavior::Smart,
                                2 => NewDownloadBehavior::Custom,
                                3 => NewDownloadBehavior::Batch,
                                _ => NewDownloadBehavior::Ask,
                            };
                        },
                    ),
                    p,
                    cx,
                    |s, _, _| s.prefs.new_download_behavior = NewDownloadBehavior::Ask,
                );
                let general_section =
                    flat_group!(i18n::t("settings-sub-downloads-general"), |d: Div| d
                        .child(behavior_row)
                        .child(preference!(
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
                        .child(toggle!(
                            organize_by_type,
                            "organize-by-type",
                            i18n::t("pref-organize-by-type"),
                            Some(i18n::t("pref-organize-by-type-info"))
                        ))
                        .child(toggle!(
                            auto_retry,
                            "auto-retry",
                            i18n::t("pref-auto-retry"),
                            Some(i18n::t("pref-auto-retry-info"))
                        ))
                        .child(choice!(
                            max_auto_retries,
                            "max-auto-retries",
                            i18n::t("pref-max-auto-retries"),
                            Some(i18n::t("pref-max-auto-retries-info")),
                            [1u32, 2, 3, 5, 10]
                        )));

                // Anchor 1: Smart Download (5 rounded grouped containers)
                let active_prof = prefs.active_profile().clone();
                let profile_ids: Vec<String> = prefs
                    .download_profiles
                    .iter()
                    .map(|pr| pr.id.clone())
                    .collect();
                let profile_labels: Vec<String> = prefs
                    .download_profiles
                    .iter()
                    .map(|pr| pr.name.clone())
                    .collect();
                let active_idx = profile_ids.iter().position(|id| id == &active_prof.id);
                let active_default_id = profiles::default_profile_id();
                let active_profile_row = Self::preference(
                    "active-profile",
                    i18n::t("profile-active"),
                    Some(i18n::t("profile-active-desc")),
                    active_prof.id != active_default_id,
                    choices(
                        "active-profile",
                        active_prof.name.clone(),
                        profile_labels,
                        cx,
                        move |s, i, w, cx| {
                            if let Some(id) = profile_ids.get(i).cloned() {
                                s.prefs.active_profile_id = id;
                                let next = s.prefs.active_profile().clone();
                                s.sync_profile_inputs(&next, w, cx);
                                s.save(cx);
                                cx.refresh_windows();
                            }
                        },
                    ),
                    p,
                    cx,
                    move |s, w, cx| {
                        let def_id = profiles::default_profile_id();
                        if s.prefs.profile_by_id(&def_id).is_some() {
                            s.prefs.active_profile_id = def_id;
                            let next = s.prefs.active_profile().clone();
                            s.sync_profile_inputs(&next, w, cx);
                            cx.refresh_windows();
                        }
                    },
                );
                let _ = active_idx;
                let manage_profiles_row = Self::preference(
                    "manage-profiles",
                    i18n::t("profile-manage"),
                    Some(i18n::t("profile-manage-desc")),
                    false,
                    Button::new("btn-manage-profiles")
                        .small()
                        .outline()
                        .rounded(px(6.))
                        .h(px(28.))
                        .px_3()
                        .icon(icon("settings").size(px(13.)))
                        .label(i18n::t("profile-manage"))
                        .on_click(|_, _, cx| {
                            crate::profiles_window::open_profiles_window(cx);
                        }),
                    p,
                    cx,
                    |_, _, _| {},
                );
                let profiles_group = flat_group!(i18n::t("profile-section-profiles"), |d: Div| d
                    .child(active_profile_row)
                    .child(manage_profiles_row));
                let default_folder = if prefs.folder.as_os_str().is_empty() {
                    clipx_platform::default_downloads_dir()
                } else {
                    prefs.folder.clone()
                };
                let config_groups = crate::profiles_window::build_profile_config_groups(
                    crate::profiles_window::ProfileEditorSpec {
                        id_prefix: "sd",
                        profile: &active_prof,
                        default_folder: &default_folder,
                        filename_input: &self.profile_filename_input,
                        sub_lang_input: &self.profile_sub_lang_input,
                        mutate: std::rc::Rc::new(|s: &mut Screen, _, cx, f| {
                            let active = s.prefs.active_profile_mut();
                            f(active);
                            active.sanitize();
                            s.save(cx);
                            cx.refresh_windows();
                        }),
                        pick_folder: std::rc::Rc::new(|s: &mut Screen, w, cx| {
                            s.pick_active_profile_folder(w, cx);
                        }),
                        sync_text_inputs: std::rc::Rc::new(|s: &mut Screen, prof, w, cx| {
                            s.sync_profile_inputs(prof, w, cx);
                        }),
                    },
                    p,
                    cx,
                );
                // Flat anchors for Scroll Spy:
                // 0: General · 1: Download profiles · 2: Media settings
                // 3: Metadata & post-processing · 4: File & destination · 5: Download behavior
                let mut sections = vec![general_section, profiles_group];
                sections.extend(config_groups);
                sections
            }

            SettingsPage::Network => {
                let speed_raw = self.speed_limit_input.read(cx).value().to_string();
                let speed_invalid =
                    !speed_raw.trim().is_empty() && speed_raw.trim().parse::<u32>().is_err();
                let speed_limit_row = Self::preference(
                    "speed-limit",
                    i18n::t("pref-speed-limit"),
                    Some(i18n::t("pref-limit-speed-info")),
                    prefs.speed_limit != defaults.speed_limit
                        || prefs.speed_unit != defaults.speed_unit,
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
                                .font_family(mono_font(cx))
                                .child(clipboard::input(
                                    &self.speed_limit_input,
                                    Input::new(&self.speed_limit_input)
                                        .small()
                                        .appearance(false)
                                        .bordered(false)
                                        .focus_bordered(false),
                                )),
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
                                .w(px(210.))
                                .max_w_full()
                                .rounded(px(6.))
                                .border_1()
                                .border_color(if proxy_invalid { p.bad } else { p.line })
                                .bg(p.rail)
                                .font_family(mono_font(cx))
                                .child(clipboard::input(
                                    &self.proxy_input,
                                    Input::new(&self.proxy_input)
                                        .small()
                                        .appearance(false)
                                        .bordered(false)
                                        .focus_bordered(false),
                                )),
                        ),
                    p,
                    cx,
                    |s, w, cx| {
                        s.prefs.proxy.clear();
                        set(&s.proxy_input, String::new(), w, cx);
                    },
                );
                vec![flat_group!(i18n::t("settings-sub-network"), |d: Div| d
                    .child(toggle!(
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
                    .child(proxy_row))]
            }

            SettingsPage::Advanced => {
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
                let update_tip = if self.tools.ytdlp_can_update {
                    i18n::t("pref-update-ytdlp")
                } else {
                    i18n::t("tool-system-managed")
                };

                // Anchor 0: Download behavior · Anchor 1: Post-processing · Anchor 2: Tools & diagnostics
                vec![
                    flat_group!(i18n::t("settings-sub-behavior"), |d: Div| d
                        .child(toggle!(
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
                        ))),
                    flat_group!(i18n::t("settings-sub-postprocessing"), |d: Div| d
                        .child(toggle!(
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
                        .child(threads_row)),
                    flat_group!(i18n::t("settings-sub-tools"), |d: Div| d
                        .child(preference!(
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
                            self.tool_path_control(
                                0,
                                &prefs.ytdlp_path,
                                &self.tools.ytdlp_path,
                                p,
                                cx
                            )
                        ))
                        .child(preference!(
                            ffmpeg_path,
                            "ffmpeg-path",
                            i18n::t("pref-ffmpeg-path"),
                            None,
                            self.tool_path_control(
                                1,
                                &prefs.ffmpeg_path,
                                &self.tools.ffmpeg_path,
                                p,
                                cx
                            )
                        ))
                        .child(preference!(
                            ffprobe_path,
                            "ffprobe-path",
                            i18n::t("pref-ffprobe-path"),
                            None,
                            self.tool_path_control(
                                2,
                                &prefs.ffprobe_path,
                                &self.tools.ffprobe_path,
                                p,
                                cx
                            )
                        ))
                        .child(
                            div()
                                .w_full()
                                .px_4()
                                .py(px(10.))
                                .border_b_1()
                                .border_color(p.line.opacity(0.45))
                                .child(caption(self.versions.clone(), p)),
                        )
                        .child(
                            row()
                                .flex_wrap()
                                .gap_2()
                                .px_4()
                                .py(px(11.))
                                .border_b_1()
                                .border_color(p.line.opacity(0.45))
                                .child(
                                    Button::new("check-ytdlp")
                                        .small()
                                        .outline()
                                        .label(i18n::t("pref-check-updates"))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.maintenance_msg =
                                                Some((true, i18n::t("tool-checking")));
                                            s.send(Request::CheckYtdlpUpdate);
                                            cx.notify();
                                        })),
                                )
                                .child(crate::widgets::with_tooltip(
                                    "tip-update-ytdlp",
                                    update_tip,
                                    Button::new("update-ytdlp")
                                        .small()
                                        .outline()
                                        .disabled(!self.tools.ytdlp_can_update)
                                        .label(i18n::t("pref-update-ytdlp"))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.maintenance_msg =
                                                Some((true, i18n::t("tool-updating")));
                                            s.send(Request::UpdateYtdlp);
                                            cx.notify();
                                        })),
                                ))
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
                                            s.maintenance_msg =
                                                Some((true, i18n::t("tool-cache-cleared")));
                                            s.send(Request::ClearThumbnailCache);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("copy-diag")
                                        .small()
                                        .outline()
                                        .label(i18n::t("pref-copy-diag"))
                                        .on_click(cx.listener(|s, _, w, cx| {
                                            let report = s.system_info_report();
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                report,
                                            ));
                                            s.show_notice(i18n::t("tool-diag-copied"), w, cx);
                                            cx.notify();
                                        })),
                                ),
                        )
                        .when_some(self.maintenance_msg.clone(), |d, (ok, msg)| {
                            d.child(
                                div()
                                    .px_4()
                                    .py(px(9.))
                                    .border_b_1()
                                    .border_color(p.line.opacity(0.45))
                                    .child(caption(msg, p).text_color(if ok {
                                        p.ok
                                    } else {
                                        p.bad
                                    })),
                            )
                        })),
                ]
            }

            SettingsPage::Tools => {
                let conv_lbl = i18n::t("settings-tools-converter-enabled");
                let cur_out = if prefs.converter.output_dir.as_os_str().is_empty() {
                    clipx_platform::default_converted_dir()
                        .display()
                        .to_string()
                } else {
                    prefs.converter.output_dir.display().to_string()
                };
                let cur_accel = prefs.converter.accel_mode;
                let accel_lbl = match cur_accel {
                    AccelMode::Auto => i18n::t("conv-accel-auto"),
                    AccelMode::Hardware => i18n::t("conv-accel-hw"),
                    AccelMode::Software => i18n::t("conv-accel-sw"),
                };
                let weak_s = cx.weak_entity();
                let cur_max = prefs.converter.max_concurrent.clamp(1, 8);
                let accel_dd = Button::new("settings-conv-accel")
                    .outline()
                    .small()
                    .label(accel_lbl)
                    .icon(icon("chevron-down").size(px(12.)))
                    .dropdown_menu_with_anchor(Anchor::TopRight, {
                        let w = weak_s.clone();
                        move |mut menu, _, _| {
                            for mode in [AccelMode::Auto, AccelMode::Hardware, AccelMode::Software] {
                                let label = match mode {
                                    AccelMode::Auto => i18n::t("conv-accel-auto"),
                                    AccelMode::Hardware => i18n::t("conv-accel-hw"),
                                    AccelMode::Software => i18n::t("conv-accel-sw"),
                                };
                                let w = w.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(label)
                                        .checked(cur_accel == mode)
                                        .on_click(move |_, _, cx| {
                                            let _ = w.update(cx, |s, cx| {
                                                s.prefs.converter.accel_mode = mode;
                                                s.converter.defaults.accel_mode = mode;
                                                s.converter.send(
                                                    clipx_converter::ConverterRequest::UpdateSettings(
                                                        Box::new(s.prefs.clone()),
                                                    ),
                                                );
                                                s.save(cx);
                                            });
                                        }),
                                );
                            }
                            menu
                        }
                    });
                let max_dd = Button::new("settings-conv-max")
                    .outline()
                    .small()
                    .label(cur_max.to_string())
                    .icon(icon("chevron-down").size(px(12.)))
                    .dropdown_menu_with_anchor(Anchor::TopRight, {
                        let w = weak_s.clone();
                        move |mut menu, _, _| {
                            for n in 1..=8usize {
                                let w = w.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(n.to_string())
                                        .checked(cur_max == n)
                                        .on_click(move |_, _, cx| {
                                            let _ = w.update(cx, |s, cx| {
                                                s.prefs.converter.max_concurrent = n;
                                                s.converter.send(
                                                    clipx_converter::ConverterRequest::UpdateSettings(
                                                        Box::new(s.prefs.clone()),
                                                    ),
                                                );
                                                s.save(cx);
                                            });
                                        }),
                                );
                            }
                            menu
                        }
                    });

                vec![flat_group!(i18n::t("settings-cat-tools"), |d: Div| {
                    d
                    .child(Self::preference(
                        "tools-converter-enabled",
                        conv_lbl.clone(),
                        Some(i18n::t("settings-tools-converter-enabled-desc")),
                        prefs.converter.enabled != defaults.converter.enabled,
                        gpui_component::switch::Switch::new("switch-tools-converter")
                            .checked(prefs.converter.enabled)
                            .color(p.accent)
                            .accessibility_label(conv_lbl)
                            .tab_stop(true)
                            .on_change(cx.listener(|s, v: &bool, w, cx| {
                                s.prefs.converter.enabled = *v;
                                if !*v && s.page == Page::Converter {
                                    s.page(Page::Downloads, w, cx);
                                }
                                s.save(cx);
                            })),
                        p,
                        cx,
                        |s, _, _| s.prefs.converter.enabled = true,
                    ))
                    .child(Self::preference(
                        "tools-output-dir",
                        i18n::t("settings-tools-output-dir"),
                        Some(i18n::t("settings-tools-output-dir-desc")),
                        !prefs.converter.output_dir.as_os_str().is_empty(),
                        row()
                            .gap(px(6.))
                            .child(
                                div()
                                    .max_w(px(220.))
                                    .px(px(8.))
                                    .h(px(28.))
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(p.line)
                                    .bg(p.bg)
                                    .flex()
                                    .items_center()
                                    .child(caption(cur_out, p).truncate()),
                            )
                            .child(
                                Button::new("tools-browse-out")
                                    .outline()
                                    .small()
                                    .label(i18n::t("conv-browse"))
                                    .on_click(cx.listener(|_, _, w, cx| {
                                        let prompt = crate::prompt_for_paths_native(
                                            w,
                                            PathPromptOptions {
                                                files: false,
                                                directories: true,
                                                multiple: false,
                                                prompt: Some(i18n::t("settings-tools-output-dir").into()),
                                            },
                                            cx,
                                        );
                                        cx.spawn_in(w, async move |this, cx| {
                                            if let Ok(Ok(Some(paths))) = prompt.recv().await
                                                && let Some(dir) = paths.into_iter().next()
                                            {
                                                let _ = this.update(cx, |s, cx| {
                                                    s.prefs.converter.output_dir = dir.clone();
                                                    s.converter.defaults.output_dir = dir;
                                                    s.converter.send(
                                                        clipx_converter::ConverterRequest::UpdateSettings(
                                                            Box::new(s.prefs.clone()),
                                                        ),
                                                    );
                                                    s.save(cx);
                                                });
                                            }
                                        })
                                        .detach();
                                    })),
                            ),
                        p,
                        cx,
                        |s, _, _| {
                            s.prefs.converter.output_dir = PathBuf::new();
                            s.converter.defaults.output_dir = clipx_platform::default_converted_dir();
                            s.converter.send(
                                clipx_converter::ConverterRequest::UpdateSettings(Box::new(
                                    s.prefs.clone(),
                                )),
                            );
                        },
                    ))
                    .child(Self::preference(
                        "tools-accel",
                        i18n::t("settings-tools-accel"),
                        Some(i18n::t("settings-tools-accel-desc")),
                        prefs.converter.accel_mode != defaults.converter.accel_mode,
                        accel_dd,
                        p,
                        cx,
                        |s, _, _| {
                            s.prefs.converter.accel_mode = AccelMode::Auto;
                            s.converter.defaults.accel_mode = AccelMode::Auto;
                        },
                    ))
                    .child(Self::preference(
                        "tools-max-concurrent",
                        i18n::t("settings-tools-max-concurrent"),
                        Some(i18n::t("settings-tools-max-concurrent-desc")),
                        prefs.converter.max_concurrent != defaults.converter.max_concurrent,
                        max_dd,
                        p,
                        cx,
                        |s, _, _| s.prefs.converter.max_concurrent = 1,
                    ))
                })]
            }

            SettingsPage::Terminal => {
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
                vec![flat_group!(i18n::t("settings-sub-terminal"), |d: Div| d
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
                    .child(term_font_row))]
            }

            SettingsPage::About => {
                let upd_state = cx
                    .try_global::<AppController>()
                    .map(|c| c.update_state.clone())
                    .unwrap_or(clipx_updater::UpdateState::Idle);
                let is_checking_updates =
                    matches!(upd_state, clipx_updater::UpdateState::Checking { .. });
                let is_downloading_update = matches!(
                    upd_state,
                    clipx_updater::UpdateState::Downloading { .. }
                        | clipx_updater::UpdateState::Verifying { .. }
                        | clipx_updater::UpdateState::Installing { .. }
                );
                let auto_check_lbl = i18n::t("pref-auto-check-updates");
                let auto_check_row = Self::preference(
                    "auto-check-updates",
                    auto_check_lbl.clone(),
                    Some(i18n::t("pref-auto-check-updates-info")),
                    prefs.updates.auto_check != defaults.updates.auto_check,
                    Switch::new("switch-auto-check-updates")
                        .checked(prefs.updates.auto_check)
                        .color(p.accent)
                        .accessibility_label(auto_check_lbl)
                        .tab_stop(true)
                        .on_change(cx.listener(|s, value: &bool, _, cx| {
                            s.prefs.updates.auto_check = *value;
                            if cx.has_global::<AppController>() {
                                cx.global::<AppController>().updater.set_auto_check(*value);
                            }
                            s.save(cx);
                        })),
                    p,
                    cx,
                    |s, _, cx| {
                        s.prefs.updates.auto_check = true;
                        if cx.has_global::<AppController>() {
                            cx.global::<AppController>().updater.set_auto_check(true);
                        }
                    },
                );
                let check_status_desc = match &upd_state {
                    clipx_updater::UpdateState::Checking { .. } => {
                        i18n::t("pref-check-updates-checking")
                    }
                    clipx_updater::UpdateState::UpToDate { .. } => {
                        i18n::t("pref-check-updates-up-to-date")
                    }
                    clipx_updater::UpdateState::UpdateAvailable(meta) => i18n::t_args(
                        "update-notif-available-body",
                        &[("version", meta.tag_name.clone().into())],
                    ),
                    clipx_updater::UpdateState::ReadyToInstall { .. } => {
                        i18n::t("update-dialog-ready")
                    }
                    clipx_updater::UpdateState::Failed {
                        message,
                        manual: true,
                    } => {
                        if message == "rate-limit" {
                            i18n::t("update-dialog-rate-limit")
                        } else {
                            message.clone()
                        }
                    }
                    _ => i18n::t("pref-check-updates-info"),
                };
                let check_updates_row = Self::preference(
                    "check-updates",
                    i18n::t("pref-check-app-updates"),
                    Some(check_status_desc),
                    false,
                    Button::new("btn-check-updates")
                        .small()
                        .outline()
                        .disabled(is_checking_updates || is_downloading_update)
                        .label(if is_checking_updates {
                            i18n::t("pref-check-updates-checking")
                        } else {
                            i18n::t("pref-check-updates-btn")
                        })
                        .on_click(|_, _, cx| {
                            if !cx.has_global::<AppController>() {
                                return;
                            }
                            let c = cx.global::<AppController>();
                            if matches!(
                                c.update_state,
                                clipx_updater::UpdateState::UpdateAvailable(_)
                                    | clipx_updater::UpdateState::ReadyToInstall { .. }
                            ) {
                                crate::updater_ui::open_update_dialog(cx);
                            } else {
                                c.updater.check_now(true);
                            }
                        }),
                    p,
                    cx,
                    |_, _, _| {},
                );
                let last_checked_row = Self::preference(
                    "last-checked",
                    i18n::t("pref-last-checked"),
                    None,
                    false,
                    div().text_size(px(SECONDARY)).text_color(p.dim).child(
                        crate::updater_ui::format_last_checked(prefs.updates.last_checked),
                    ),
                    p,
                    cx,
                    |_, _, _| {},
                );
                let (built_with_sec, build_info_sec, credits_sec) = self.about_sections(p, cx);
                // Item 0: Centered About header card · 1: Updates · 2: Built with · 3: Build information · 4: Project and credits
                vec![
                    self.about_header_card(p),
                    flat_group!(i18n::t("settings-section-updates"), |d: Div| {
                        let d = d
                            .child(auto_check_row)
                            .child(check_updates_row)
                            .child(last_checked_row);
                        // TEMPORARY: Remove before v26.4 release.
                        // Debug-only button to visually inspect the real Update Dialog without network access.
                        #[cfg(debug_assertions)]
                        let d = d.child(Self::preference(
                            "preview-update-dialog",
                            i18n::t("pref-preview-update-dialog"),
                            Some(i18n::t("pref-preview-update-dialog-info")),
                            false,
                            Button::new("btn-preview-update-dialog")
                                .small()
                                .outline()
                                .label(i18n::t("pref-preview-update-dialog"))
                                .on_click(|_, _, cx| {
                                    crate::updater_ui::open_update_preview(cx);
                                }),
                            p,
                            cx,
                            |_, _, _| {},
                        ));
                        d
                    }),
                    built_with_sec,
                    build_info_sec,
                    credits_sec,
                ]
            }
        }
    }
}
