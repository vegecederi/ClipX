use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsCategory {
    General,
    Appearance,
    ThemeSub,
    MetaSub,
    StatusBarSub,
    Downloads,
    Network,
    Advanced,
    BehaviorSub,
    PostProcSub,
    ToolsSub,
    Terminal,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsPage {
    General,
    Appearance,
    Downloads,
    Network,
    Advanced,
    Terminal,
    About,
}

impl SettingsCategory {
    pub fn page(self) -> SettingsPage {
        match self {
            Self::General => SettingsPage::General,
            Self::Appearance | Self::ThemeSub | Self::MetaSub | Self::StatusBarSub => {
                SettingsPage::Appearance
            }
            Self::Downloads => SettingsPage::Downloads,
            Self::Network => SettingsPage::Network,
            Self::Advanced | Self::BehaviorSub | Self::PostProcSub | Self::ToolsSub => {
                SettingsPage::Advanced
            }
            Self::Terminal => SettingsPage::Terminal,
            Self::About => SettingsPage::About,
        }
    }

    /// Anchor index inside its parent `SettingsPage`'s vertical scrollable container.
    pub fn anchor_index(self) -> usize {
        match self {
            Self::Appearance | Self::ThemeSub => 0,
            Self::MetaSub => 1,
            Self::StatusBarSub => 2,
            Self::Advanced | Self::BehaviorSub => 0,
            Self::PostProcSub => 1,
            Self::ToolsSub => 2,
            _ => 0,
        }
    }

    pub fn from_page_anchor(page: SettingsPage, anchor: usize) -> Self {
        match (page, anchor) {
            (SettingsPage::Appearance, 0) => Self::ThemeSub,
            (SettingsPage::Appearance, 1) => Self::MetaSub,
            (SettingsPage::Appearance, _) => Self::StatusBarSub,
            (SettingsPage::Advanced, 0) => Self::BehaviorSub,
            (SettingsPage::Advanced, 1) => Self::PostProcSub,
            (SettingsPage::Advanced, _) => Self::ToolsSub,
            (SettingsPage::General, _) => Self::General,
            (SettingsPage::Downloads, _) => Self::Downloads,
            (SettingsPage::Network, _) => Self::Network,
            (SettingsPage::Terminal, _) => Self::Terminal,
            (SettingsPage::About, _) => Self::About,
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::General => i18n::t("settings-cat-general"),
            Self::Appearance => i18n::t("settings-cat-appearance"),
            Self::ThemeSub => i18n::t("settings-sub-theme"),
            Self::MetaSub => i18n::t("settings-sub-metadata"),
            Self::StatusBarSub => i18n::t("settings-sub-statusbar"),
            Self::Downloads => i18n::t("settings-cat-downloads"),
            Self::Network => i18n::t("settings-cat-network"),
            Self::Advanced => i18n::t("settings-cat-advanced"),
            Self::BehaviorSub => i18n::t("settings-sub-behavior"),
            Self::PostProcSub => i18n::t("settings-sub-postprocessing"),
            Self::ToolsSub => i18n::t("settings-sub-tools"),
            Self::Terminal => i18n::t("settings-cat-terminal"),
            Self::About => i18n::t("settings-cat-about"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::General => "settings",
            Self::Appearance => "palette",
            Self::ThemeSub => "palette",
            Self::MetaSub => "info",
            Self::StatusBarSub => "panel-bottom",
            Self::Downloads => "download",
            Self::Network => "globe",
            Self::Advanced => "sliders-horizontal",
            Self::BehaviorSub => "cog",
            Self::PostProcSub => "wand-sparkles",
            Self::ToolsSub => "wrench",
            Self::Terminal => "terminal",
            Self::About => "info",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SettingsUiState {
    pub category: SettingsCategory,
    pub appearance_open: bool,
    pub advanced_open: bool,
}

impl Default for SettingsUiState {
    fn default() -> Self {
        Self {
            category: SettingsCategory::General,
            appearance_open: false,
            advanced_open: false,
        }
    }
}

pub(crate) struct SettingsView {
    pub category: SettingsCategory,
    pub appearance_open: bool,
    pub advanced_open: bool,
    pub search: Entity<InputState>,
    pub scroll: ScrollHandle,
    pub screen: WeakEntity<Screen>,
    pub last_lang: String,
    scroll_spy_ignore: bool,
}

impl SettingsView {
    pub fn new(screen: WeakEntity<Screen>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = cx.global::<AppController>().settings_ui;
        let lang = cx.global::<AppController>().prefs.language.clone();
        let search =
            cx.new(|cx| InputState::new(w, cx).placeholder(i18n::t("settings-search-placeholder")));
        cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        Self {
            category: saved.category,
            appearance_open: saved.appearance_open,
            advanced_open: saved.advanced_open,
            search,
            scroll: ScrollHandle::new(),
            screen,
            last_lang: lang,
            scroll_spy_ignore: false,
        }
    }

    fn persist_ui_state(&self, cx: &mut App) {
        cx.global_mut::<AppController>().settings_ui = SettingsUiState {
            category: self.category,
            appearance_open: self.appearance_open,
            advanced_open: self.advanced_open,
        };
    }

    fn select_category(&mut self, cat: SettingsCategory, cx: &mut Context<Self>) {
        let old_page = self.category.page();
        let new_page = cat.page();
        let is_parent = matches!(
            cat,
            SettingsCategory::Appearance | SettingsCategory::Advanced
        );
        if is_parent {
            if cat == SettingsCategory::Appearance {
                self.appearance_open = !self.appearance_open;
            } else {
                self.advanced_open = !self.advanced_open;
            }
            if old_page != new_page {
                self.category = SettingsCategory::from_page_anchor(new_page, 0);
                self.scroll.set_offset(point(px(0.), px(0.)));
            }
        } else {
            self.category = cat;
            if old_page == new_page {
                // Pure anchor navigation within the same page — no content replacement or rebuild!
                self.scroll_spy_ignore = true;
                self.scroll.scroll_to_top_of_item(cat.anchor_index());
            } else {
                self.scroll.set_offset(point(px(0.), px(0.)));
            }
        }
        self.persist_ui_state(cx);
        cx.notify();
    }

    fn sync_scroll_spy(&mut self, cx: &mut Context<Self>) {
        if self.scroll_spy_ignore {
            self.scroll_spy_ignore = false;
            return;
        }
        let page = self.category.page();
        if !matches!(page, SettingsPage::Appearance | SettingsPage::Advanced) {
            return;
        }
        let max_anchor = 2usize;
        let top_ix = self.scroll.logical_scroll_top().0.min(max_anchor);
        let target = SettingsCategory::from_page_anchor(page, top_ix);
        if self.category != target {
            self.category = target;
            self.persist_ui_state(cx);
            cx.notify();
        }
    }

    fn nav_row(
        &self,
        cat: SettingsCategory,
        indent: bool,
        has_children: Option<bool>,
        p: Palette,
        reduce: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let is_sel = if has_children.is_some() {
            self.category.page() == cat.page()
        } else {
            self.category == cat
        };
        let tip_label = cat.label();
        row()
            .id(SharedString::from(format!("cat-{cat:?}")))
            .w_full()
            .h(px(32.))
            .pl(px(10.))
            .pr(px(8.))
            .gap(px(8.))
            .rounded(px(6.))
            .cursor_pointer()
            .when(indent, |d| {
                d.tooltip(move |w, cx| {
                    gpui_component::tooltip::Tooltip::new(tip_label.clone()).build(w, cx)
                })
            })
            .bg(if is_sel && !has_children.is_some() {
                p.selected
            } else {
                gpui::transparent_black()
            })
            .text_color(if is_sel { p.text } else { p.dim })
            .hover(|d| d.bg(p.hover).text_color(p.text))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.select_category(cat, cx);
            }))
            .when(!indent, |d| d.child(icon(cat.icon()).small()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(if indent { 12.5 } else { 13. }))
                    .font_weight(if is_sel {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(cat.label()),
            )
            .when_some(has_children, |d, open| {
                d.child(
                    icon("chevron-down")
                        .xsmall()
                        .flex_shrink_0()
                        .text_color(p.dim)
                        .with_spring(
                            SharedString::from(format!("sb-chev-{cat:?}")),
                            section_spring(
                                if open {
                                    0.
                                } else {
                                    -std::f32::consts::FRAC_PI_2
                                },
                                reduce,
                            ),
                            |i, rad| i.rotate(Radians(rad)),
                        ),
                )
            })
    }
}

impl Render for SettingsView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = &cx.global::<AppController>().prefs;
        let reduce = prefs.reduce;
        let custom_rgb = parse_hex_color(&prefs.accent);
        if self.last_lang != prefs.language {
            self.last_lang = prefs.language.clone();
            self.search.update(cx, |s, cx| {
                s.set_placeholder(i18n::t("settings-search-placeholder"), w, cx)
            });
        }
        let light = !Theme::global(cx).is_dark();
        let p = Palette::with_accent(light, custom_rgb);
        let maximized = w.is_maximized() || w.is_fullscreen();
        let radii = if maximized {
            Corners::all(px(0.))
        } else {
            Corners::all(px(9.))
        };
        let query = self.search.read(cx).value().to_string();
        let query_lower = query.trim().to_ascii_lowercase();
        let active_page = self.category.page();

        let mut tree = col()
            .flex_1()
            .gap(px(2.))
            .overflow_y_scrollbar()
            .id("settings-cat-scroll");

        let show = |cat: SettingsCategory| {
            query_lower.is_empty() || cat.label().to_ascii_lowercase().contains(&query_lower)
        };

        if show(SettingsCategory::General) {
            tree = tree.child(self.nav_row(SettingsCategory::General, false, None, p, reduce, cx));
        }
        let app_children = show(SettingsCategory::ThemeSub)
            || show(SettingsCategory::MetaSub)
            || show(SettingsCategory::StatusBarSub);
        if show(SettingsCategory::Appearance) || app_children {
            let open = self.appearance_open || !query_lower.is_empty();
            tree = tree.child(self.nav_row(
                SettingsCategory::Appearance,
                false,
                Some(open),
                p,
                reduce,
                cx,
            ));
            if open {
                let mut sub_list = col()
                    .ml(px(17.))
                    .pl(px(6.))
                    .gap(px(2.))
                    .border_l_1()
                    .border_color(p.line);
                if show(SettingsCategory::ThemeSub) {
                    sub_list = sub_list.child(self.nav_row(
                        SettingsCategory::ThemeSub,
                        true,
                        None,
                        p,
                        reduce,
                        cx,
                    ));
                }
                if show(SettingsCategory::MetaSub) {
                    sub_list = sub_list.child(self.nav_row(
                        SettingsCategory::MetaSub,
                        true,
                        None,
                        p,
                        reduce,
                        cx,
                    ));
                }
                if show(SettingsCategory::StatusBarSub) {
                    sub_list = sub_list.child(self.nav_row(
                        SettingsCategory::StatusBarSub,
                        true,
                        None,
                        p,
                        reduce,
                        cx,
                    ));
                }
                tree = tree.child(sub_list);
            }
        }
        if show(SettingsCategory::Downloads) {
            tree =
                tree.child(self.nav_row(SettingsCategory::Downloads, false, None, p, reduce, cx));
        }
        if show(SettingsCategory::Network) {
            tree = tree.child(self.nav_row(SettingsCategory::Network, false, None, p, reduce, cx));
        }
        let adv_children = show(SettingsCategory::BehaviorSub)
            || show(SettingsCategory::PostProcSub)
            || show(SettingsCategory::ToolsSub);
        if show(SettingsCategory::Advanced) || adv_children {
            let open = self.advanced_open || !query_lower.is_empty();
            tree = tree.child(self.nav_row(
                SettingsCategory::Advanced,
                false,
                Some(open),
                p,
                reduce,
                cx,
            ));
            if open {
                let mut sub_list = col()
                    .ml(px(17.))
                    .pl(px(6.))
                    .gap(px(2.))
                    .border_l_1()
                    .border_color(p.line);
                if show(SettingsCategory::BehaviorSub) {
                    sub_list = sub_list.child(self.nav_row(
                        SettingsCategory::BehaviorSub,
                        true,
                        None,
                        p,
                        reduce,
                        cx,
                    ));
                }
                if show(SettingsCategory::PostProcSub) {
                    sub_list = sub_list.child(self.nav_row(
                        SettingsCategory::PostProcSub,
                        true,
                        None,
                        p,
                        reduce,
                        cx,
                    ));
                }
                if show(SettingsCategory::ToolsSub) {
                    sub_list = sub_list.child(self.nav_row(
                        SettingsCategory::ToolsSub,
                        true,
                        None,
                        p,
                        reduce,
                        cx,
                    ));
                }
                tree = tree.child(sub_list);
            }
        }
        if show(SettingsCategory::Terminal) {
            tree = tree.child(self.nav_row(SettingsCategory::Terminal, false, None, p, reduce, cx));
        }
        if show(SettingsCategory::About) {
            tree = tree.child(self.nav_row(SettingsCategory::About, false, None, p, reduce, cx));
        }

        let has_query = !self.search.read(cx).value().trim().is_empty();
        let clear_tip = i18n::t("tip-clear-search");
        let sidebar = col()
            .w(px(216.))
            .flex_shrink_0()
            .h_full()
            .bg(p.rail)
            .border_r_1()
            .border_color(p.line)
            .p_3()
            .gap_2()
            .child(
                row()
                    .w_full()
                    .gap(px(2.))
                    .pr(px(3.))
                    .items_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.bg)
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.search)
                                .small()
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false),
                        ),
                    )
                    .when(has_query, |d| {
                        d.child(
                            div()
                                .id("settings-search-clear")
                                .size(px(20.))
                                .flex_shrink_0()
                                .rounded(px(4.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_color(p.dim)
                                .hover(|d| d.bg(p.hover).text_color(p.text))
                                .tooltip(move |w, cx| {
                                    gpui_component::tooltip::Tooltip::new(clear_tip.clone())
                                        .build(w, cx)
                                })
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.search.update(cx, |inp, cx| {
                                        inp.set_value(String::new(), w, cx);
                                        inp.focus(w, cx);
                                    });
                                    cx.notify();
                                }))
                                .child(icon("x").size(px(12.))),
                        )
                    }),
            )
            .child(tree);

        let content: AnyElement = if let Some(screen_entity) = self.screen.upgrade() {
            let sections =
                screen_entity.update(cx, |s, cx| s.settings_sections(active_page, p, cx));
            let scroll = self.scroll.clone();
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .h_full()
                .relative()
                .child(
                    col()
                        .id("settings-scroll")
                        .size_full()
                        .min_w_0()
                        .px_6()
                        .pb_8()
                        .gap_2()
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .on_scroll(cx.listener(|s, _, _, cx| {
                            s.sync_scroll_spy(cx);
                        }))
                        .children(sections),
                )
                .child(gpui_component::scroll::Scrollbar::vertical(&scroll))
                .into_any_element()
        } else {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(caption(i18n::t("settings-no-results"), p))
                .into_any_element()
        };

        col()
            .size_full()
            .rounded(radii.top_left)
            .border_1()
            .border_color(if maximized {
                gpui::transparent_black()
            } else {
                p.line
            })
            .overflow_hidden()
            .bg(p.bg)
            .text_color(p.text)
            .font_family(UI_FONT)
            .text_size(px(BODY))
            .child(minimal_title_with_close(w, p, radii, |w, cx| {
                cx.global_mut::<AppController>().settings_window = None;
                w.remove_window();
            }))
            .child(
                row()
                    .w_full()
                    .min_w_0()
                    .flex_1()
                    .min_h_0()
                    .child(sidebar)
                    .child(content),
            )
    }
}

pub(crate) fn open_settings_window(cx: &mut App) {
    if let Some(handle) = cx.global::<AppController>().settings_window {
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
        cx.global_mut::<AppController>().settings_window = None;
    }
    let Some(screen_weak) = cx.global::<AppController>().screen.clone() else {
        return;
    };
    let bounds = Bounds::centered(None, size(px(900.), px(620.)), cx);
    let options = WindowOptions {
        app_id: Some("clipx".into()),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(580.), px(400.))),
        window_decorations: Some(WindowDecorations::Client),
        window_background: WindowBackgroundAppearance::Transparent,
        ..TitleBar::window_options()
    };
    let task = cx.open_window(options, move |w, cx| {
        w.set_window_title(&format!("{} — {}", i18n::t("settings-title"), APP_NAME));
        // Avoid redundant global Theme::change rebuilds on open when already in sync.
        let view = cx.new(|cx| SettingsView::new(screen_weak.clone(), w, cx));
        cx.new(|cx| Root::new(view, w, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok(handle) = task.await {
            cx.update(|cx| {
                cx.global_mut::<AppController>().settings_window = Some(handle);
                #[cfg(not(target_os = "linux"))]
                cx.activate(true);
            });
        }
    })
    .detach();
}
