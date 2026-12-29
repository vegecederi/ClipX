use super::*;
use crate::{panel::choices, settings_window::SettingsPage};
use gpui_component::switch::Switch;

/// Runs `build` in a stack frame of its own.
///
/// Unoptimized builds give every temporary element its own slot, so one function that
/// builds all settings pages needed over 600 KB of stack whichever page was open, and
/// Windows only reserves 1 MB for the main thread by default.
#[inline(never)]
fn on_own_frame<R>(build: impl FnOnce() -> R) -> R {
    build()
}

impl Screen {
    #[allow(dead_code)]
    pub fn settings(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let mut sections = Vec::new();
        for page in [
            SettingsPage::General,
            SettingsPage::Appearance,
            SettingsPage::Notifications,
            SettingsPage::Downloads,
            SettingsPage::Storage,
            SettingsPage::Network,
            SettingsPage::Advanced,
            SettingsPage::Tools,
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
            ($field:ident,$id:literal,$control:expr) => {
                on_own_frame(|| {
                    Self::preference($id, prefs.$field != defaults.$field, $control, p, cx, {
                        let value = defaults.$field.to_owned();
                        move |s, _, _| s.prefs.$field = value.to_owned()
                    })
                })
            };
        }
        macro_rules! toggle {
            ($field:ident,$id:literal) => {{
                let lbl = crate::settings_registry::label($id);
                preference!(
                    $field,
                    $id,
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
            ($field:ident,$id:literal,$disabled:expr) => {{
                let lbl = crate::settings_registry::label($id);
                on_own_frame(|| {
                    Self::preference(
                        $id,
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
                })
            }};
        }
        macro_rules! status_vis_toggle {
            ($field:ident,$id:literal) => {{
                let lbl = crate::settings_registry::label($id);
                on_own_frame(|| {
                    Self::preference(
                        $id,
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
                })
            }};
        }
        macro_rules! choice {
            ($field:ident,$id:literal,$options:expr) => {
                preference!(
                    $field,
                    $id,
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
            SettingsPage::General => on_own_frame(|| {
                let lang_codes = [i18n::LANGUAGE_SYSTEM, "en-US", "pt-BR", "uk-UA"];
                let lang_labels = vec![
                    i18n::t("pref-language-system"),
                    i18n::Locale::EnUs.native_name().to_string(),
                    i18n::Locale::PtBr.native_name().to_string(),
                    i18n::Locale::UkUa.native_name().to_string(),
                ];
                let lang_current = match prefs.language.as_str() {
                    "en-US" => i18n::Locale::EnUs.native_name().to_string(),
                    "pt-BR" => i18n::Locale::PtBr.native_name().to_string(),
                    "uk-UA" => i18n::Locale::UkUa.native_name().to_string(),
                    _ => i18n::t("pref-language-system"),
                };
                let language_row = on_own_frame(|| {
                    Self::preference(
                        "language",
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
                    )
                });

                vec![flat_group!(
                    i18n::t("settings-section-general"),
                    |d: Div| d
                        .child(language_row)
                        .child(toggle!(minimize, "minimize"))
                        .child(toggle!(open_on_double_click, "open-double-click"))
                        .child(toggle!(open_on_enter, "open-enter"))
                )]
            }),

            SettingsPage::Appearance => on_own_frame(|| {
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
                let theme_row = on_own_frame(|| {
                    Self::preference(
                        "theme",
                        current_pref != default_pref,
                        choices(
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
                        )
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
                    )
                });
                let accent_row = on_own_frame(|| {
                    Self::preference(
                        "accent-color",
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
                    )
                });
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
                let primary_font_row = on_own_frame(|| {
                    Self::preference(
                        "primary-font",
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
                    )
                });
                let secondary_font_row = on_own_frame(|| {
                    Self::preference(
                        "secondary-font",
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
                    )
                });
                let ui_size = clipx_core::normalize_ui_font_size(prefs.ui_font_size);
                let ui_font_row = on_own_frame(|| {
                    Self::preference(
                        "ui-font-size",
                        ui_size != clipx_core::DEFAULT_UI_FONT_SIZE,
                        row()
                            .gap_3()
                            .items_center()
                            .child(
                                div().w(px(180.)).child(
                                    gpui_component::slider::Slider::new(&self.ui_font_slider)
                                        .accessibility_label(crate::settings_registry::label(
                                            "ui-font-size",
                                        )),
                                ),
                            )
                            .child(
                                div()
                                    .w(rem_px(42.))
                                    .text_right()
                                    .font_family(mono_font(cx))
                                    .text_size(rem_px(12.5))
                                    .child(format!("{ui_size} px")),
                            ),
                        p,
                        cx,
                        |s, w, cx| {
                            let size = clipx_core::DEFAULT_UI_FONT_SIZE;
                            s.prefs.ui_font_size = size;
                            s.ui_font_slider.update(cx, |slider, cx| {
                                slider.set_value(size as f32, w, cx);
                            });
                        },
                    )
                });
                let meta_disabled = !prefs.metadata.show_technical;

                let horizontal = prefs.navigation_layout == NavigationLayout::Horizontal;
                let navigation_row = on_own_frame(|| {
                    Self::preference(
                        "navigation-layout",
                        prefs.navigation_layout != defaults.navigation_layout,
                        choices(
                            "navigation-layout",
                            i18n::t(if horizontal {
                                "layout-horizontal"
                            } else {
                                "layout-vertical"
                            }),
                            vec![i18n::t("layout-vertical"), i18n::t("layout-horizontal")],
                            cx,
                            |s, i, _, cx| {
                                s.prefs.navigation_layout = if i == 1 {
                                    NavigationLayout::Horizontal
                                } else {
                                    NavigationLayout::Vertical
                                };
                                s.save(cx);
                                cx.refresh_windows();
                            },
                        ),
                        p,
                        cx,
                        |s, _, cx| {
                            s.prefs.navigation_layout = NavigationLayout::default();
                            cx.refresh_windows();
                        },
                    )
                });

                // Anchor 0: Theme · Anchor 1: Layout · Anchor 2: Fonts · Anchor 3: Download
                // metadata · Anchor 4: Status bar
                vec![
                    flat_group!(i18n::t("settings-sub-theme"), |d: Div| d
                        .child(theme_row)
                        .child(accent_row)
                        .child(toggle!(reduce, "reduce-motion"))),
                    flat_group!(i18n::t("settings-sub-layout"), |d: Div| d
                        .child(navigation_row)
                        .child(toggle!(show_menu_bar, "show-menu-bar"))),
                    flat_group!(i18n::t("settings-sub-fonts"), |d: Div| d
                        .child(primary_font_row)
                        .child(secondary_font_row)
                        .child(ui_font_row)),
                    flat_group!(i18n::t("settings-sub-metadata"), |d: Div| d
                        .child(meta_toggle!(show_type_icons, "meta-type-icons", false))
                        .child(meta_toggle!(show_technical, "meta-show", false))
                        .child(meta_toggle!(format, "meta-format", meta_disabled))
                        .child(meta_toggle!(resolution, "meta-resolution", meta_disabled))
                        .child(meta_toggle!(fps, "meta-fps", meta_disabled))
                        .child(meta_toggle!(codecs, "meta-codecs", meta_disabled))
                        .child(meta_toggle!(bitrate, "meta-bitrate", meta_disabled))
                        .child(meta_toggle!(file_size, "meta-size", meta_disabled))
                        .child(meta_toggle!(duration, "meta-duration", meta_disabled))
                        .child(meta_toggle!(author, "meta-author", meta_disabled))
                        .child(meta_toggle!(platform, "meta-platform", meta_disabled))
                        .child(meta_toggle!(completion_date, "meta-date", meta_disabled))),
                    flat_group!(i18n::t("settings-sub-statusbar"), |d: Div| d
                        .child(status_vis_toggle!(show_bar, "sb-show-bar"))
                        .child(status_vis_toggle!(show_sidebar, "sb-sidebar"))
                        .child(status_vis_toggle!(show_status, "sb-status"))
                        .child(status_vis_toggle!(show_speed, "sb-speed"))
                        .child(status_vis_toggle!(show_update, "sb-update"))
                        .child(on_own_frame(|| Self::preference(
                            "reset-statusbar",
                            false,
                            Button::new("reset-statusbar")
                                .small()
                                .outline()
                                .rounded(px(6.))
                                .h(rem_px(28.))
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
                        )))),
                ]
            }),

            SettingsPage::Notifications => on_own_frame(|| {
                let np = &prefs.notification_prefs;
                let nd = &defaults.notification_prefs;
                let master_enabled = np.enabled && prefs.notifications;
                macro_rules! notif_toggle {
                    ($field:ident, $id:literal, $disabled:expr) => {{
                        let cur = np.$field;
                        let def = nd.$field;
                        let disabled = $disabled;
                        on_own_frame(|| {
                            Self::preference(
                                $id,
                                cur != def,
                                Switch::new($id).checked(cur).disabled(disabled).on_click(
                                    cx.listener(move |s, checked: &bool, _, cx| {
                                        s.prefs.notification_prefs.$field = *checked;
                                        s.save(cx);
                                    }),
                                ),
                                p,
                                cx,
                                move |s, _, _| {
                                    s.prefs.notification_prefs.$field = def;
                                },
                            )
                        })
                    }};
                }
                let master_row = on_own_frame(|| {
                    Self::preference(
                        "notif-enabled",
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
                    )
                });
                let sub_disabled = !master_enabled;
                vec![flat_group!(
                    i18n::t("settings-section-notifications"),
                    |d: Div| d
                        .child(master_row)
                        .child(notif_toggle!(downloads, "notif-downloads", sub_disabled))
                        .child(notif_toggle!(
                            conversions,
                            "notif-conversions",
                            sub_disabled
                        ))
                        .child(notif_toggle!(
                            compressions,
                            "notif-compressions",
                            sub_disabled
                        ))
                        .child(notif_toggle!(errors, "notif-errors", sub_disabled))
                        .child(notif_toggle!(
                            when_focused,
                            "notif-when-focused",
                            sub_disabled
                        ))
                )]
            }),

            SettingsPage::Downloads => on_own_frame(|| {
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
                let behavior_row = on_own_frame(|| {
                    Self::preference(
                        "new-download-behavior",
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
                    )
                });
                let general_section =
                    flat_group!(i18n::t("settings-sub-downloads-general"), |d: Div| d
                        .child(behavior_row)
                        .child(toggle!(auto_paste_links, "auto-paste-links"))
                        .child(preference!(folder, "folder", self.path(1, p, cx)))
                        .child(choice!(limit, "limit", [1usize, 2, 3, 4, 5, 6, 7, 8]))
                        .child(toggle!(organize_by_type, "organize-by-type"))
                        .child(toggle!(auto_retry, "auto-retry"))
                        .child(choice!(
                            max_auto_retries,
                            "max-auto-retries",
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
                let active_profile_row = on_own_frame(|| {
                    Self::preference(
                        "active-profile",
                        active_prof.id != active_default_id,
                        choices(
                            "active-profile",
                            active_prof.name.clone(),
                            profile_labels,
                            cx,
                            move |s, i, w, cx| {
                                if let Some(id) = profile_ids.get(i) {
                                    s.set_active_profile(id, w, cx);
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
                    )
                });
                let _ = active_idx;
                let manage_profiles_row = on_own_frame(|| {
                    Self::preference(
                        "manage-profiles",
                        false,
                        Button::new("btn-manage-profiles")
                            .small()
                            .outline()
                            .rounded(px(6.))
                            .h(rem_px(28.))
                            .px_3()
                            .icon(icon("settings").size(px(13.)))
                            .label(i18n::t("profile-manage"))
                            .on_click(|_, _, cx| {
                                crate::profiles_window::open_profiles_window(cx);
                            }),
                        p,
                        cx,
                        |_, _, _| {},
                    )
                });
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
            }),

            SettingsPage::Storage => self.storage_sections(p, cx),

            SettingsPage::Network => on_own_frame(|| {
                let speed_raw = self.speed_limit_input.read(cx).value().to_string();
                let speed_invalid =
                    !speed_raw.trim().is_empty() && speed_raw.trim().parse::<u32>().is_err();
                let speed_limit_row = on_own_frame(|| {
                    Self::preference(
                        "speed-limit",
                        prefs.speed_limit != defaults.speed_limit
                            || prefs.speed_unit != defaults.speed_unit,
                        row()
                            .gap_2()
                            .when(speed_invalid, |d| {
                                d.child(caption("0-9", p).text_size(rem_px(11.)).text_color(p.bad))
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
                    )
                });
                let proxy_raw = self.proxy_input.read(cx).value().to_string();
                let proxy_invalid = !valid_proxy(&proxy_raw);
                let proxy_row = on_own_frame(|| {
                    Self::preference(
                        "proxy",
                        !prefs.proxy.is_empty(),
                        row()
                            .gap_2()
                            .when(proxy_invalid, |d| {
                                d.child(
                                    caption("http(s):// | socks5://", p)
                                        .text_size(rem_px(11.))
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
                    )
                });
                vec![flat_group!(i18n::t("settings-sub-network"), |d: Div| d
                    .child(toggle!(limit_speed, "limit-speed"))
                    .child(speed_limit_row)
                    .child(choice!(
                        concurrent_fragments,
                        "concurrent-fragments",
                        [1u32, 2, 4, 6, 8, 12, 16]
                    ))
                    .child(choice!(socket_timeout, "timeout", [10u32, 20, 30, 60, 120]))
                    .child(choice!(retries, "retries", [0u32, 3, 5, 10, 20, 50]))
                    .child(choice!(
                        fragment_retries,
                        "fragment-retries",
                        [0u32, 3, 5, 10, 20, 50]
                    ))
                    .child(proxy_row))]
            }),

            SettingsPage::Advanced => on_own_frame(|| {
                let auto_lbl = i18n::t("pref-auto");
                let threads_label = if prefs.ffmpeg_threads == 0 {
                    auto_lbl.clone()
                } else {
                    prefs.ffmpeg_threads.to_string()
                };
                let threads_row = on_own_frame(|| {
                    Self::preference(
                        "ffmpeg-threads",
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
                    )
                });

                // Anchor 0: Download behavior · Anchor 1: Post-processing
                vec![
                    flat_group!(i18n::t("settings-sub-behavior"), |d: Div| d
                        .child(toggle!(resume_incomplete, "resume"))
                        .child(toggle!(keep_partial, "keep-partial"))
                        .child(toggle!(restrict_filenames, "restrict-filenames"))
                        .child(toggle!(embed_metadata, "embed-metadata"))
                        .child(toggle!(embed_thumbnail, "embed-thumbnail"))
                        .child(toggle!(embed_subtitles, "embed-subtitles"))
                        .child(toggle!(write_description, "write-description"))
                        .child(toggle!(write_info_json, "write-info-json"))),
                    flat_group!(i18n::t("settings-sub-postprocessing"), |d: Div| d
                        .child(toggle!(keep_original, "keep-original"))
                        .child(choice!(
                            audio_quality,
                            "audio-quality",
                            ["0", "320k", "256k", "192k", "128k"]
                        ))
                        .child(choice!(
                            audio_codec,
                            "audio-codec",
                            ["Auto", "mp3", "aac", "opus", "flac", "vorbis"]
                        ))
                        .child(threads_row)),
                ]
            }),

            SettingsPage::Tools => on_own_frame(|| {
                let conv_lbl = crate::settings_registry::label("tools-converter-enabled");
                let cmp_lbl = crate::settings_registry::label("tools-compressor-enabled");
                let term_lbl = crate::settings_registry::label("tools-terminal-enabled");
                let cur_out = if prefs.converter.output_dir.as_os_str().is_empty() {
                    clipx_platform::default_converted_dir()
                        .display()
                        .to_string()
                } else {
                    prefs.converter.output_dir.display().to_string()
                };
                let cur_cmp_out = if prefs.compressor.output_dir.as_os_str().is_empty() {
                    clipx_platform::default_compressed_dir()
                        .display()
                        .to_string()
                } else {
                    prefs.compressor.output_dir.display().to_string()
                };
                let cur_accel = prefs.converter.accel_mode;
                let accel_lbl = match cur_accel {
                    AccelMode::Auto => i18n::t("conv-accel-auto"),
                    AccelMode::Hardware => i18n::t("conv-accel-hw"),
                    AccelMode::Software => i18n::t("conv-accel-sw"),
                };
                let cur_max = prefs.converter.max_concurrent.clamp(1, 8);
                let accel_opts = vec![
                    i18n::t("conv-accel-auto"),
                    i18n::t("conv-accel-hw"),
                    i18n::t("conv-accel-sw"),
                ];
                let accel_dd = choices("settings-conv-accel", accel_lbl, accel_opts, cx, {
                    move |s, i, _, cx| {
                        let mode = match i {
                            1 => AccelMode::Hardware,
                            2 => AccelMode::Software,
                            _ => AccelMode::Auto,
                        };
                        s.prefs.converter.accel_mode = mode;
                        s.converter.defaults.accel_mode = mode;
                        s.converter
                            .send(clipx_converter::ConverterRequest::UpdateSettings(Box::new(
                                s.prefs.clone(),
                            )));
                        s.compressor
                            .send(clipx_compressor::CompressorRequest::UpdateSettings(
                                Box::new(s.prefs.clone()),
                            ));
                        s.save(cx);
                    }
                });
                let max_opts: Vec<String> = (1..=8usize).map(|n| n.to_string()).collect();
                let max_dd = choices(
                    "settings-conv-max",
                    cur_max.to_string(),
                    max_opts,
                    cx,
                    move |s, i, _, cx| {
                        s.prefs.converter.max_concurrent = (i + 1).clamp(1, 8);
                        s.converter
                            .send(clipx_converter::ConverterRequest::UpdateSettings(Box::new(
                                s.prefs.clone(),
                            )));
                        s.compressor
                            .send(clipx_compressor::CompressorRequest::UpdateSettings(
                                Box::new(s.prefs.clone()),
                            ));
                        s.save(cx);
                    },
                );
                let update_tip = if self.tools.ytdlp_can_update {
                    i18n::t("pref-update-ytdlp")
                } else {
                    i18n::t("tool-system-managed")
                };

                // Anchor 0: General · Anchor 1: Converter · Anchor 2: Compressor
                // Anchor 3: Terminal · Anchor 4: Diagnostics
                let term_autoscroll_lbl = crate::settings_registry::label("term-autoscroll");
                let term_autoscroll_row = on_own_frame(|| {
                    Self::preference(
                        "term-autoscroll",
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
                    )
                });
                let term_wrap_lbl = crate::settings_registry::label("term-wordwrap");
                let term_wrap_row = on_own_frame(|| {
                    Self::preference(
                        "term-wordwrap",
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
                    )
                });
                let scrollback_vals = [2000usize, 5000, 10_000, 25_000, 50_000];
                let term_scrollback_row = on_own_frame(|| {
                    Self::preference(
                        "term-scrollback",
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
                    )
                });
                let term_preserve_lbl = crate::settings_registry::label("term-preserve");
                let term_preserve_row = on_own_frame(|| {
                    Self::preference(
                        "term-preserve",
                        prefs.terminal.preserve_session_logs
                            != defaults.terminal.preserve_session_logs,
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
                    )
                });
                let term_font_row = on_own_frame(|| {
                    Self::preference(
                        "term-font-size",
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
                    )
                });
                vec![
                    flat_group!(i18n::t("settings-sub-tools-general"), |d: Div| d
                        .child(on_own_frame(|| Self::preference(
                            "tools-converter-enabled",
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
                        )))
                        .child(on_own_frame(|| Self::preference(
                            "tools-compressor-enabled",
                            prefs.compressor.enabled != defaults.compressor.enabled,
                            gpui_component::switch::Switch::new("switch-tools-compressor")
                                .checked(prefs.compressor.enabled)
                                .color(p.accent)
                                .accessibility_label(cmp_lbl)
                                .tab_stop(true)
                                .on_change(cx.listener(|s, v: &bool, w, cx| {
                                    s.prefs.compressor.enabled = *v;
                                    if !*v && s.page == Page::Compressor {
                                        s.page(Page::Downloads, w, cx);
                                    }
                                    s.save(cx);
                                })),
                            p,
                            cx,
                            |s, _, _| s.prefs.compressor.enabled = true,
                        )))
                        .child(on_own_frame(|| Self::preference(
                            "tools-trimmer-enabled",
                            prefs.trimmer.enabled != defaults.trimmer.enabled,
                            gpui_component::switch::Switch::new("switch-tools-trimmer")
                                .checked(prefs.trimmer.enabled)
                                .color(p.accent)
                                .accessibility_label(crate::settings_registry::label(
                                    "tools-trimmer-enabled",
                                ))
                                .tab_stop(true)
                                .on_change(cx.listener(|s, v: &bool, w, cx| {
                                    s.prefs.trimmer.enabled = *v;
                                    if !*v && s.page == Page::Trimmer {
                                        s.page(Page::Downloads, w, cx);
                                    }
                                    s.save(cx);
                                })),
                            p,
                            cx,
                            |s, _, _| s.prefs.trimmer.enabled = true,
                        )))
                        .child(on_own_frame(|| Self::preference(
                            "tools-terminal-enabled",
                            prefs.terminal.show_in_sidebar != defaults.terminal.show_in_sidebar,
                            gpui_component::switch::Switch::new("switch-tools-terminal")
                                .checked(prefs.terminal.show_in_sidebar)
                                .color(p.accent)
                                .accessibility_label(term_lbl)
                                .tab_stop(true)
                                .on_change(cx.listener(|s, v: &bool, w, cx| {
                                    s.prefs.terminal.show_in_sidebar = *v;
                                    if !*v && s.page == Page::Terminal {
                                        s.page(Page::Downloads, w, cx);
                                    }
                                    s.save(cx);
                                })),
                            p,
                            cx,
                            |s, _, _| s.prefs.terminal.show_in_sidebar = true,
                        )))
                        .child(on_own_frame(|| Self::preference(
                            "tools-accel",
                            prefs.converter.accel_mode != defaults.converter.accel_mode,
                            accel_dd,
                            p,
                            cx,
                            |s, _, _| {
                                s.prefs.converter.accel_mode = AccelMode::Auto;
                                s.converter.defaults.accel_mode = AccelMode::Auto;
                                s.converter.send(
                                    clipx_converter::ConverterRequest::UpdateSettings(Box::new(
                                        s.prefs.clone(),
                                    )),
                                );
                                s.compressor.send(
                                    clipx_compressor::CompressorRequest::UpdateSettings(Box::new(
                                        s.prefs.clone(),
                                    )),
                                );
                            },
                        )))
                        .child(on_own_frame(|| Self::preference(
                            "tools-max-concurrent",
                            prefs.converter.max_concurrent != defaults.converter.max_concurrent,
                            max_dd,
                            p,
                            cx,
                            |s, _, _| {
                                s.prefs.converter.max_concurrent = 1;
                                s.converter.send(
                                    clipx_converter::ConverterRequest::UpdateSettings(Box::new(
                                        s.prefs.clone(),
                                    )),
                                );
                                s.compressor.send(
                                    clipx_compressor::CompressorRequest::UpdateSettings(Box::new(
                                        s.prefs.clone(),
                                    )),
                                );
                            },
                        )))),
                    flat_group!(i18n::t("settings-sub-tools-converter"), |d: Div| {
                        d.child(
                        on_own_frame(|| Self::preference(
                            "tools-output-dir",
                            !prefs.converter.output_dir.as_os_str().is_empty(),
                            row()
                                .gap(px(6.))
                                .items_center()
                                .child(
                                    div()
                                        .max_w(px(220.))
                                        .px(px(8.))
                                        .h(rem_px(30.))
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(p.line)
                                        .bg(p.bg)
                                        .flex()
                                        .items_center()
                                        .child(caption(cur_out, p).truncate()),
                                )
                                .child(crate::widgets::with_tooltip(
                                    "tip-tools-browse-out",
                                    i18n::t("tip-choose-folder"),
                                    Button::new("tools-browse-out")
.icon_box(30., 15.)
                                        .outline()
                                        .flex_shrink_0()
                                        .rounded(px(7.))
                                        .icon(icon("folder-open").size(px(15.)))
                                        .on_click(cx.listener(|_, _, w, cx| {
                                            let prompt = crate::prompt_for_paths_native(
                                                w,
                                                PathPromptOptions {
                                                    files: false,
                                                    directories: true,
                                                    multiple: false,
                                                    prompt: Some(
                                                        i18n::t("settings-tools-output-dir").into(),
                                                    ),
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
                                )),
                            p,
                            cx,
                            |s, _, _| {
                                s.prefs.converter.output_dir = PathBuf::new();
                                s.converter.defaults.output_dir =
                                    clipx_platform::default_converted_dir();
                                s.converter.send(
                                    clipx_converter::ConverterRequest::UpdateSettings(Box::new(
                                        s.prefs.clone(),
                                    )),
                                );
                            },
                        ))
                    )
                    }),
                    flat_group!(i18n::t("settings-sub-tools-compressor"), |d: Div| {
                        d.child(
                        on_own_frame(|| Self::preference(
                            "tools-cmp-output-dir",
                            !prefs.compressor.output_dir.as_os_str().is_empty(),
                            row()
                                .gap(px(6.))
                                .items_center()
                                .child(
                                    div()
                                        .max_w(px(220.))
                                        .px(px(8.))
                                        .h(rem_px(30.))
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(p.line)
                                        .bg(p.bg)
                                        .flex()
                                        .items_center()
                                        .child(caption(cur_cmp_out, p).truncate()),
                                )
                                .child(crate::widgets::with_tooltip(
                                    "tip-tools-browse-cmp-out",
                                    i18n::t("tip-choose-folder"),
                                    Button::new("tools-browse-cmp-out")
.icon_box(30., 15.)
                                        .outline()
                                        .flex_shrink_0()
                                        .rounded(px(7.))
                                        .icon(icon("folder-open").size(px(15.)))
                                        .on_click(cx.listener(|_, _, w, cx| {
                                            let prompt = crate::prompt_for_paths_native(
                                                w,
                                                PathPromptOptions {
                                                    files: false,
                                                    directories: true,
                                                    multiple: false,
                                                    prompt: Some(
                                                        i18n::t("settings-tools-cmp-output-dir")
                                                            .into(),
                                                    ),
                                                },
                                                cx,
                                            );
                                            cx.spawn_in(w, async move |this, cx| {
                                                if let Ok(Ok(Some(paths))) = prompt.recv().await
                                                    && let Some(dir) = paths.into_iter().next()
                                                {
                                                    let _ = this.update(cx, |s, cx| {
                                                        s.prefs.compressor.output_dir = dir.clone();
                                                        s.compressor.default_output_dir = dir;
                                                        s.compressor.send(
                                                            clipx_compressor::CompressorRequest::UpdateSettings(
                                                                Box::new(s.prefs.clone()),
                                                            ),
                                                        );
                                                        s.save(cx);
                                                    });
                                                }
                                            })
                                            .detach();
                                        })),
                                )),
                            p,
                            cx,
                            |s, _, _| {
                                s.prefs.compressor.output_dir = PathBuf::new();
                                s.compressor.default_output_dir =
                                    clipx_platform::default_compressed_dir();
                                s.compressor.send(
                                    clipx_compressor::CompressorRequest::UpdateSettings(Box::new(
                                        s.prefs.clone(),
                                    )),
                                );
                            },
                        ))
                    )
                    }),
                    flat_group!(i18n::t("settings-sub-terminal"), |d: Div| d
                        .child(toggle!(verbose_logging, "verbose-logging"))
                        .child(term_autoscroll_row)
                        .child(term_wrap_row)
                        .child(term_scrollback_row)
                        .child(term_preserve_row)
                        .child(term_font_row)),
                    flat_group!(i18n::t("settings-sub-tools-diagnostics"), |d: Div| d
                        .child(preference!(binaries, "binaries", self.path(2, p, cx)))
                        .child(preference!(
                            ytdlp_path,
                            "ytdlp-path",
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
                        .child(on_own_frame(|| row()
                            .flex_wrap()
                            .gap_2()
                            .px_4()
                            .py(px(11.))
                            .border_b_1()
                            .border_color(p.line.opacity(0.45))
                            .child(on_own_frame(|| Button::new("check-ytdlp")
                                .small()
                                .outline()
                                .label(i18n::t("pref-check-updates"))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.maintenance_msg = Some((true, i18n::t("tool-checking")));
                                    s.send(Request::CheckYtdlpUpdate);
                                    cx.notify();
                                }))))
                            .child(on_own_frame(|| crate::widgets::with_tooltip(
                                "tip-update-ytdlp",
                                update_tip,
                                Button::new("update-ytdlp")
                                    .small()
                                    .outline()
                                    .disabled(!self.tools.ytdlp_can_update)
                                    .label(i18n::t("pref-update-ytdlp"))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.maintenance_msg = Some((true, i18n::t("tool-updating")));
                                        s.send(Request::UpdateYtdlp);
                                        cx.notify();
                                    })),
                            )))
                            .child(on_own_frame(|| Button::new("open-logs")
                                .small()
                                .outline()
                                .label(i18n::t("pref-open-logs"))
                                .on_click(|_, _, _| {
                                    clipx_platform::open(clipx_platform::logs_dir())
                                })))
                            .child(on_own_frame(|| Button::new("clear-cache")
                                .small()
                                .outline()
                                .label(i18n::t("pref-clear-thumbs"))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.maintenance_msg = Some((true, i18n::t("tool-cache-cleared")));
                                    s.send(Request::ClearThumbnailCache);
                                    cx.notify();
                                }))))
                            .child(on_own_frame(|| Button::new("copy-diag")
                                .small()
                                .outline()
                                .label(i18n::t("pref-copy-diag"))
                                .on_click(cx.listener(|s, _, w, cx| {
                                    let report = s.system_info_report();
                                    cx.write_to_clipboard(ClipboardItem::new_string(report));
                                    s.show_notice(i18n::t("tool-diag-copied"), w, cx);
                                    cx.notify();
                                }))))))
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
            }),

            SettingsPage::About => on_own_frame(|| {
                let (upd_state, meta_opt, install_mode, installed_ver) = cx
                    .try_global::<AppController>()
                    .map(|c| {
                        let meta = match &c.update_state {
                            clipx_updater::UpdateState::UpdateAvailable(m)
                            | clipx_updater::UpdateState::Downloading { meta: m, .. }
                            | clipx_updater::UpdateState::Verifying { meta: m }
                            | clipx_updater::UpdateState::ReadyToInstall { meta: m, .. }
                            | clipx_updater::UpdateState::Installing { meta: m } => Some(m.clone()),
                            _ => c.last_update_meta.clone(),
                        };
                        (
                            c.update_state.clone(),
                            meta,
                            c.updater.install_mode.clone(),
                            c.updater.installed_version.to_tag(),
                        )
                    })
                    .unwrap_or_else(|| {
                        (
                            clipx_updater::UpdateState::Idle,
                            None,
                            clipx_updater::InstallMode::Development,
                            app_version_short(),
                        )
                    });
                let can_auto_install = install_mode.can_auto_install();
                let active_ops = self.active_operations_count();
                let mono = mono_font(cx);

                macro_rules! update_toggle {
                    ($field:ident, $id:literal) => {{
                        let lbl = crate::settings_registry::label($id);
                        on_own_frame(|| {
                            Self::preference(
                                $id,
                                prefs.updates.$field != defaults.updates.$field,
                                Switch::new(concat!("switch-", $id))
                                    .checked(prefs.updates.$field)
                                    .color(p.accent)
                                    .accessibility_label(lbl)
                                    .tab_stop(true)
                                    .on_change(cx.listener(|s, value: &bool, _, cx| {
                                        s.prefs.updates.$field = *value;
                                        if cx.has_global::<AppController>() {
                                            let u = &s.prefs.updates;
                                            cx.global::<AppController>().updater.set_prefs(
                                                u.auto_check,
                                                u.auto_download,
                                                u.auto_install,
                                            );
                                        }
                                        s.save(cx);
                                    })),
                                p,
                                cx,
                                |s, _, cx| {
                                    s.prefs.updates.$field = true;
                                    if cx.has_global::<AppController>() {
                                        let u = &s.prefs.updates;
                                        cx.global::<AppController>().updater.set_prefs(
                                            u.auto_check,
                                            u.auto_download,
                                            u.auto_install,
                                        );
                                    }
                                },
                            )
                        })
                    }};
                }

                let auto_check_row = update_toggle!(auto_check, "auto-check-updates");
                let auto_download_row = update_toggle!(auto_download, "auto-download-updates");
                let auto_install_row = update_toggle!(auto_install, "auto-install-updates");

                let current_version_row = on_own_frame(|| {
                    Self::preference(
                        "current-version",
                        false,
                        div()
                            .font_family(mono.clone())
                            .text_size(rem_px(SECONDARY))
                            .text_color(p.text)
                            .child(installed_ver),
                        p,
                        cx,
                        |_, _, _| {},
                    )
                });

                let channel_row = on_own_frame(|| {
                    Self::preference(
                        "release-channel",
                        false,
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded_full()
                            .bg(p.accent.opacity(0.12))
                            .text_size(rem_px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.accent)
                            .child(i18n::t("pref-release-channel-stable")),
                        p,
                        cx,
                        |_, _, _| {},
                    )
                });

                let check_status_desc = on_own_frame(|| match &upd_state {
                    clipx_updater::UpdateState::Checking { .. } => {
                        i18n::t("pref-check-updates-checking")
                    }
                    clipx_updater::UpdateState::UpToDate { .. } => {
                        i18n::t("pref-check-updates-up-to-date")
                    }
                    clipx_updater::UpdateState::UpdateAvailable(meta) => {
                        let size_lbl = meta
                            .asset
                            .size
                            .map(crate::library::format_bytes)
                            .unwrap_or_else(|| i18n::t("update-dialog-size-unknown"));
                        i18n::t_args(
                            "update-inline-available",
                            &[
                                ("version", meta.tag_name.clone().into()),
                                ("size", size_lbl.into()),
                            ],
                        )
                    }
                    clipx_updater::UpdateState::Downloading {
                        meta,
                        downloaded,
                        total,
                        speed_bps,
                    } => {
                        let prog = match total {
                            Some(t) => format!(
                                "{} / {}",
                                crate::library::format_bytes(*downloaded),
                                crate::library::format_bytes(*t)
                            ),
                            None => crate::library::format_bytes(*downloaded),
                        };
                        let speed = format!("{}/s", crate::library::format_bytes(*speed_bps));
                        i18n::t_args(
                            "update-inline-downloading",
                            &[
                                ("version", meta.tag_name.clone().into()),
                                ("progress", prog.into()),
                                ("speed", speed.into()),
                            ],
                        )
                    }
                    clipx_updater::UpdateState::Verifying { meta } => i18n::t_args(
                        "update-inline-verifying",
                        &[("version", meta.tag_name.clone().into())],
                    ),
                    clipx_updater::UpdateState::ReadyToInstall { meta, .. } => {
                        if prefs.updates.auto_install {
                            i18n::t_args(
                                "update-inline-ready",
                                &[("version", meta.tag_name.clone().into())],
                            )
                        } else {
                            i18n::t_args(
                                "update-inline-ready-manual",
                                &[("version", meta.tag_name.clone().into())],
                            )
                        }
                    }
                    clipx_updater::UpdateState::Installing { .. } => {
                        i18n::t("statusbar-update-installing")
                    }
                    clipx_updater::UpdateState::Cancelled => i18n::t("update-dialog-cancelled"),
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
                    _ if !prefs.updates.auto_check => i18n::t("update-inline-bg-check-off"),
                    _ => i18n::t("pref-check-updates-info"),
                });

                let action_btn: AnyElement = on_own_frame(|| match upd_state.clone() {
                    clipx_updater::UpdateState::Checking { .. } => on_own_frame(|| {
                        Button::new("btn-check-updates")
                            .small()
                            .outline()
                            .disabled(true)
                            .label(i18n::t("pref-check-updates-checking"))
                            .into_any_element()
                    }),
                    clipx_updater::UpdateState::Downloading { .. } => on_own_frame(|| {
                        Button::new("btn-cancel-update")
                            .small()
                            .outline()
                            .label(i18n::t("update-dialog-cancel"))
                            .on_click(|_, _, cx| {
                                if cx.has_global::<AppController>() {
                                    cx.global::<AppController>().updater.cancel_download();
                                }
                            })
                            .into_any_element()
                    }),
                    clipx_updater::UpdateState::Verifying { .. } => on_own_frame(|| {
                        Button::new("btn-busy-update")
                            .small()
                            .outline()
                            .disabled(true)
                            .label(i18n::t("statusbar-update-verifying"))
                            .into_any_element()
                    }),
                    clipx_updater::UpdateState::Installing { .. } => on_own_frame(|| {
                        Button::new("btn-installing-update")
                            .small()
                            .outline()
                            .disabled(true)
                            .label(i18n::t("statusbar-update-installing"))
                            .into_any_element()
                    }),
                    clipx_updater::UpdateState::ReadyToInstall { .. } => on_own_frame(|| {
                        Button::new("btn-restart-update")
                            .small()
                            .primary()
                            .label(i18n::t("pref-check-updates-restart-btn"))
                            .on_click(|_, _, cx| crate::updater_ui::request_restart_to_update(cx))
                            .into_any_element()
                    }),
                    clipx_updater::UpdateState::UpdateAvailable(meta) => on_own_frame(|| {
                        if can_auto_install {
                            Button::new("btn-download-update")
                                .small()
                                .primary()
                                .label(i18n::t("pref-check-updates-download-btn"))
                                .on_click(move |_, _, cx| {
                                    if cx.has_global::<AppController>() {
                                        cx.global::<AppController>()
                                            .updater
                                            .start_download(meta.clone());
                                    }
                                })
                                .into_any_element()
                        } else {
                            let url = crate::updater_ui::safe_release_url(Some(&meta));
                            Button::new("btn-open-update-release")
                                .small()
                                .outline()
                                .label(i18n::t("update-dialog-open-release"))
                                .on_click(move |_, _, _| {
                                    crate::updater_ui::open_external_url(url.clone())
                                })
                                .into_any_element()
                        }
                    }),
                    clipx_updater::UpdateState::Failed { .. } => on_own_frame(|| {
                        let retry_meta = meta_opt.clone().filter(|_| can_auto_install);
                        Button::new("btn-retry-update")
                            .small()
                            .outline()
                            .label(i18n::t("update-dialog-retry"))
                            .on_click(move |_, _, cx| {
                                if !cx.has_global::<AppController>() {
                                    return;
                                }
                                let u = &cx.global::<AppController>().updater;
                                if let Some(m) = retry_meta.clone() {
                                    u.start_download(m);
                                } else {
                                    u.check_now(true);
                                }
                            })
                            .into_any_element()
                    }),
                    _ => on_own_frame(|| {
                        Button::new("btn-check-updates")
                            .small()
                            .outline()
                            .label(i18n::t("pref-check-updates-btn"))
                            .on_click(|_, _, cx| {
                                if cx.has_global::<AppController>() {
                                    cx.global::<AppController>().updater.check_now(true);
                                }
                            })
                            .into_any_element()
                    }),
                });

                let check_updates_row = on_own_frame(|| {
                    Self::preference_with_info(
                        "check-updates",
                        Some(check_status_desc),
                        false,
                        action_btn,
                        p,
                        cx,
                        |_, _, _| {},
                    )
                });

                let inline_progress: Option<Div> = on_own_frame(|| match &upd_state {
                    clipx_updater::UpdateState::Downloading {
                        downloaded, total, ..
                    } => {
                        let frac = total
                            .filter(|&t| t > 0)
                            .map(|t| (*downloaded as f64 / t as f64).clamp(0.0, 1.0) as f32);
                        Some(
                            div()
                                .px_4()
                                .pb_3()
                                .child(crate::design::clipx_progress_bar(frac, p)),
                        )
                    }
                    clipx_updater::UpdateState::Verifying { .. }
                    | clipx_updater::UpdateState::Installing { .. } => Some(
                        div()
                            .px_4()
                            .pb_3()
                            .child(crate::design::clipx_progress_bar(None, p)),
                    ),
                    clipx_updater::UpdateState::ReadyToInstall { .. } if active_ops > 0 => Some(
                        div().px_4().pb_3().child(
                            caption(
                                i18n::t_args(
                                    "statusbar-update-blocked",
                                    &[("count", active_ops.into())],
                                ),
                                p,
                            )
                            .text_color(p.warn)
                            .whitespace_normal(),
                        ),
                    ),
                    clipx_updater::UpdateState::UpdateAvailable(_) if !can_auto_install => {
                        let note = match install_mode {
                            clipx_updater::InstallMode::LinuxAppImage {
                                writable: false, ..
                            } => i18n::t("update-dialog-not-writable"),
                            _ => i18n::t("update-dialog-dev-build"),
                        };
                        Some(
                            div()
                                .px_4()
                                .pb_3()
                                .child(caption(note, p).text_color(p.warn).whitespace_normal()),
                        )
                    }
                    _ => None,
                });

                let last_checked_row = on_own_frame(|| {
                    Self::preference(
                        "last-checked",
                        false,
                        div().text_size(rem_px(SECONDARY)).text_color(p.dim).child(
                            crate::updater_ui::format_last_checked(prefs.updates.last_checked),
                        ),
                        p,
                        cx,
                        |_, _, _| {},
                    )
                });
                let (built_with_sec, build_info_sec, credits_sec) = self.about_sections(p, cx);
                // Item 0: Centered About header card · 1: Updates · 2: Built with · 3: Build information · 4: Project and credits
                vec![
                    self.about_header_card(p),
                    flat_group!(i18n::t("settings-section-updates"), |d: Div| {
                        let d = d
                            .child(auto_check_row)
                            .child(auto_download_row)
                            .child(auto_install_row)
                            .child(current_version_row)
                            .child(channel_row)
                            .child(check_updates_row)
                            .when_some(inline_progress, |d, prog| d.child(prog))
                            .child(last_checked_row);
                        // TEMPORARY: Debug-only button to visually inspect the update dialog preview without network access.
                        #[cfg(debug_assertions)]
                        let d = d.child(on_own_frame(|| {
                            Self::preference(
                                "preview-update-dialog",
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
                            )
                        }));
                        d
                    }),
                    built_with_sec,
                    build_info_sec,
                    credits_sec,
                ]
            }),
        }
    }
}
