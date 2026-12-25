use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsCategory {
    General,
    Appearance,
    ThemeSub,
    FontsSub,
    MetaSub,
    StatusBarSub,
    Notifications,
    Downloads,
    Network,
    Advanced,
    BehaviorSub,
    PostProcSub,
    ToolsSub,
    Tools,
    Terminal,
    About,
    AboutUpdatesSub,
    AboutBuiltWithSub,
    AboutBuildInfoSub,
    AboutCreditsSub,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsPage {
    General,
    Appearance,
    Notifications,
    Downloads,
    Network,
    Advanced,
    Tools,
    Terminal,
    About,
}

impl SettingsCategory {
    pub fn page(self) -> SettingsPage {
        match self {
            Self::General => SettingsPage::General,
            Self::Appearance
            | Self::ThemeSub
            | Self::FontsSub
            | Self::MetaSub
            | Self::StatusBarSub => SettingsPage::Appearance,
            Self::Notifications => SettingsPage::Notifications,
            Self::Downloads => SettingsPage::Downloads,
            Self::Network => SettingsPage::Network,
            Self::Advanced | Self::BehaviorSub | Self::PostProcSub | Self::ToolsSub => {
                SettingsPage::Advanced
            }
            Self::Tools => SettingsPage::Tools,
            Self::Terminal => SettingsPage::Terminal,
            Self::About
            | Self::AboutUpdatesSub
            | Self::AboutBuiltWithSub
            | Self::AboutBuildInfoSub
            | Self::AboutCreditsSub => SettingsPage::About,
        }
    }

    /// Anchor index inside its parent `SettingsPage`'s vertical scrollable container.
    /// Note: on `SettingsPage::About`, item `0` is the centered header card, so the
    /// four navigable subcategories map to items `1..=4`.
    pub fn anchor_index(self) -> usize {
        match self {
            Self::Appearance | Self::ThemeSub => 0,
            Self::FontsSub => 1,
            Self::MetaSub => 2,
            Self::StatusBarSub => 3,
            Self::Advanced | Self::BehaviorSub => 0,
            Self::PostProcSub => 1,
            Self::ToolsSub => 2,
            Self::About | Self::AboutUpdatesSub => 1,
            Self::AboutBuiltWithSub => 2,
            Self::AboutBuildInfoSub => 3,
            Self::AboutCreditsSub => 4,
            _ => 0,
        }
    }

    pub fn from_page_anchor(page: SettingsPage, anchor: usize) -> Self {
        match (page, anchor) {
            (SettingsPage::Appearance, 0) => Self::ThemeSub,
            (SettingsPage::Appearance, 1) => Self::FontsSub,
            (SettingsPage::Appearance, 2) => Self::MetaSub,
            (SettingsPage::Appearance, _) => Self::StatusBarSub,
            (SettingsPage::Advanced, 0) => Self::BehaviorSub,
            (SettingsPage::Advanced, 1) => Self::PostProcSub,
            (SettingsPage::Advanced, _) => Self::ToolsSub,
            (SettingsPage::About, 0) => Self::AboutUpdatesSub,
            (SettingsPage::About, 1) => Self::AboutBuiltWithSub,
            (SettingsPage::About, 2) => Self::AboutBuildInfoSub,
            (SettingsPage::About, _) => Self::AboutCreditsSub,
            (SettingsPage::General, _) => Self::General,
            (SettingsPage::Notifications, _) => Self::Notifications,
            (SettingsPage::Downloads, _) => Self::Downloads,
            (SettingsPage::Network, _) => Self::Network,
            (SettingsPage::Tools, _) => Self::Tools,
            (SettingsPage::Terminal, _) => Self::Terminal,
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::General => i18n::t("settings-cat-general"),
            Self::Appearance => i18n::t("settings-cat-appearance"),
            Self::ThemeSub => i18n::t("settings-sub-theme"),
            Self::FontsSub => i18n::t("settings-sub-fonts"),
            Self::MetaSub => i18n::t("settings-sub-metadata"),
            Self::StatusBarSub => i18n::t("settings-sub-statusbar"),
            Self::Notifications => i18n::t("settings-cat-notifications"),
            Self::Downloads => i18n::t("settings-cat-downloads"),
            Self::Network => i18n::t("settings-cat-network"),
            Self::Advanced => i18n::t("settings-cat-advanced"),
            Self::BehaviorSub => i18n::t("settings-sub-behavior"),
            Self::PostProcSub => i18n::t("settings-sub-postprocessing"),
            Self::ToolsSub => i18n::t("settings-sub-tools"),
            Self::Tools => i18n::t("settings-cat-tools"),
            Self::Terminal => i18n::t("settings-cat-terminal"),
            Self::About => i18n::t("settings-cat-about"),
            Self::AboutUpdatesSub => i18n::t("settings-section-updates"),
            Self::AboutBuiltWithSub => i18n::t("about-built-with"),
            Self::AboutBuildInfoSub => i18n::t("about-build-info"),
            Self::AboutCreditsSub => i18n::t("about-project-credits"),
        }
    }

    /// Additional EN/PT search terms reflecting where options actually live.
    pub fn search_keywords(self) -> &'static str {
        match self {
            Self::General => "language idioma clipboard notifications minimize double click enter",
            Self::Appearance => {
                "theme tema accent cor font fonte typography tipografia metadata status"
            }
            Self::ThemeSub => "theme tema accent cor color dark light reduce motion",
            Self::FontsSub => {
                "font fonte fonts fontes typography tipografia primary secondary primaria secundaria noto sans inter jetbrains adwaita"
            }
            Self::MetaSub => {
                "metadata metadados format resolution fps codecs bitrate size duration author platform date"
            }
            Self::StatusBarSub => "status bar barra sidebar speed velocidade",
            Self::Notifications => "notifications notificacoes",
            Self::Downloads => "downloads folder pasta limit retry organize",
            Self::Network => "network rede proxy speed timeout retries",
            Self::Advanced => "advanced avancado behavior post processing tools diagnostics",
            Self::BehaviorSub => {
                "behavior comportamento resume partial filenames embed metadata thumbnail subtitles"
            }
            Self::PostProcSub => "post processing ffmpeg audio quality codec threads",
            Self::ToolsSub => "tools ferramentas ytdlp ffmpeg ffprobe diagnostics",
            Self::Tools => "tools ferramentas converter compressor terminal",
            Self::Terminal => "terminal logs scrollback wrap",
            Self::About => "about sobre version versao clipx",
            Self::AboutUpdatesSub => {
                "updates atualizacoes check automatically last checked preview"
            }
            Self::AboutBuiltWithSub => {
                "built with desenvolvido rust gpui ytdlp ffmpeg tokio sqlite"
            }
            Self::AboutBuildInfoSub => {
                "build information informacoes compilacao version versao arch commit os backend"
            }
            Self::AboutCreditsSub => {
                "project credits projeto creditos license licenca mit fonts fontes github"
            }
        }
    }

    /// Icon for top-level categories.
    pub fn icon(self) -> Option<&'static str> {
        match self {
            Self::General => Some("settings"),
            Self::Appearance => Some("palette"),
            Self::Notifications => Some("bell"),
            Self::Downloads => Some("download"),
            Self::Network => Some("globe"),
            Self::Advanced => Some("sliders-horizontal"),
            Self::Tools => Some("wrench"),
            Self::Terminal => Some("terminal"),
            Self::About => Some("info"),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SettingsUiState {
    pub category: SettingsCategory,
    pub appearance_open: bool,
    pub advanced_open: bool,
    pub about_open: bool,
}

impl Default for SettingsUiState {
    fn default() -> Self {
        Self {
            category: SettingsCategory::General,
            appearance_open: false,
            advanced_open: false,
            about_open: false,
        }
    }
}

pub(crate) struct SettingsView {
    pub category: SettingsCategory,
    pub appearance_open: bool,
    pub advanced_open: bool,
    pub about_open: bool,
    pub search: Entity<InputState>,
    pub scroll: ScrollHandle,
    pub focus: FocusHandle,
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
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        Self {
            category: saved.category,
            appearance_open: saved.appearance_open,
            advanced_open: saved.advanced_open,
            about_open: saved.about_open,
            search,
            scroll: ScrollHandle::new(),
            focus,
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
            about_open: self.about_open,
        };
    }

    fn select_category(&mut self, cat: SettingsCategory, cx: &mut Context<Self>) {
        let old_page = self.category.page();
        let new_page = cat.page();
        let is_parent = matches!(
            cat,
            SettingsCategory::Appearance | SettingsCategory::Advanced | SettingsCategory::About
        );
        if is_parent {
            match cat {
                SettingsCategory::Appearance => self.appearance_open = !self.appearance_open,
                SettingsCategory::Advanced => self.advanced_open = !self.advanced_open,
                SettingsCategory::About => self.about_open = !self.about_open,
                _ => {}
            }
            if old_page != new_page {
                self.category = SettingsCategory::from_page_anchor(new_page, 0);
                self.scroll.set_offset(point(px(0.), px(0.)));
            }
        } else {
            self.category = cat;
            if new_page == SettingsPage::About {
                self.about_open = true;
            }
            if old_page == new_page {
                // Pure anchor navigation within the same page — no content replacement or rebuild!
                self.scroll_spy_ignore = true;
                self.scroll.scroll_to_top_of_item(cat.anchor_index());
            } else if new_page == SettingsPage::About && cat != SettingsCategory::AboutUpdatesSub {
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
        // `(first_item_ix, section_count)`: About skips item `0` (centered logo header card).
        let (first_ix, section_count) = match page {
            SettingsPage::Appearance => (0usize, 4usize),
            SettingsPage::Advanced => (0usize, 3usize),
            SettingsPage::About => (1usize, 4usize),
            _ => return,
        };
        let viewport = self.scroll.bounds();
        let offset_y = -f32::from(self.scroll.offset().y);
        let max_offset = f32::from(self.scroll.max_offset().y).max(0.0);
        // GPUI's `ScrollHandle::bounds_for_item` returns pre-scroll coordinates
        // (recorded before applying `scroll_offset`). Convert them to viewport-
        // relative pre-scroll tops so `resolve_scroll_spy_section` can subtract
        // the live `offset_y` on every scroll event, resize, or font change.
        let mut pre_scroll_tops = Vec::with_capacity(section_count);
        for ix in first_ix..(first_ix + section_count) {
            let Some(item_bounds) = self.scroll.bounds_for_item(ix) else {
                return;
            };
            pre_scroll_tops.push(f32::from(item_bounds.top() - viewport.top()));
        }
        let active_ix = resolve_scroll_spy_section(&pre_scroll_tops, offset_y, max_offset, 56.0);
        let target = SettingsCategory::from_page_anchor(page, active_ix);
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
            // Sub-tabs keep full row width and indent only their text content (8 + 16 + 6 = 30px).
            .pl(px(if indent { 30. } else { 8. }))
            .pr(px(8.))
            .gap(px(6.))
            .rounded(px(6.))
            .cursor_pointer()
            .when(indent, |d| {
                d.tooltip(crate::widgets::tooltip(tip_label.clone()))
            })
            .bg(if is_sel && has_children.is_none() {
                p.selected
            } else {
                gpui::transparent_black()
            })
            .text_color(if is_sel { p.text } else { p.dim })
            .hover(|d| d.bg(p.hover).text_color(p.text))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.select_category(cat, cx);
            }))
            .when(!indent, |d| {
                d.child(
                    div()
                        .w(px(16.))
                        .h(px(16.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when_some(cat.icon(), |slot, glyph| {
                            slot.child(icon(glyph).size(px(14.)))
                        }),
                )
            })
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
                    div()
                        .w(px(16.))
                        .h(px(16.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icon("chevron-down")
                                .size(px(12.))
                                .text_color(p.dim)
                                .with_spring(
                                    SharedString::from(format!("sb-chev-{cat:?}")),
                                    link_bar_spring(
                                        if open {
                                            0.
                                        } else {
                                            -std::f32::consts::FRAC_PI_2
                                        },
                                        reduce,
                                    ),
                                    |i, rad| i.rotate(Radians(rad)),
                                ),
                        ),
                )
            })
    }

    fn animated_sub_list(
        &self,
        id: &'static str,
        open: bool,
        subs: Vec<SettingsCategory>,
        p: Palette,
        reduce: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let count = subs.len();
        let full_height = if count == 0 {
            0.0
        } else {
            (count as f32) * 32.0 + ((count - 1) as f32) * 2.0
        };
        // Full-width sub-tab rows with a subtle vertical guide line centered under the
        // parent icon column (8px pad + 8px half-icon = 16px => left 15.5px, width 1px).
        let sub_list = col()
            .relative()
            .w_full()
            .gap(px(2.))
            .children(
                subs.into_iter()
                    .map(|sub| self.nav_row(sub, true, None, p, reduce, cx)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(15.5))
                    .top_0()
                    .bottom_0()
                    .w(px(1.))
                    .bg(p.line),
            );
        div()
            .w_full()
            .overflow_hidden()
            .relative()
            .child(sub_list)
            .when(!open, |d| {
                d.child(div().absolute().size_full().block_mouse_except_scroll())
            })
            .with_spring(
                SharedString::from(id),
                link_bar_spring(if open { 1. } else { 0. }, reduce),
                move |d, t| {
                    let t = t.clamp(0., 1.);
                    d.h(px(full_height * t)).mt(px(-2. * (1. - t))).opacity(t)
                },
            )
            .into_any_element()
    }
}

impl Render for SettingsView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = &cx.global::<AppController>().prefs;
        let reduce = prefs.reduce;
        if self.last_lang != prefs.language {
            self.last_lang = prefs.language.clone();
            self.search.update(cx, |s, cx| {
                s.set_placeholder(i18n::t("settings-search-placeholder"), w, cx)
            });
        }
        let p = Palette::for_app(cx);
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
            query_lower.is_empty()
                || cat.label().to_ascii_lowercase().contains(&query_lower)
                || cat.search_keywords().contains(&query_lower)
        };

        if show(SettingsCategory::General) {
            tree = tree.child(self.nav_row(SettingsCategory::General, false, None, p, reduce, cx));
        }
        let app_subs: Vec<SettingsCategory> = [
            SettingsCategory::ThemeSub,
            SettingsCategory::FontsSub,
            SettingsCategory::MetaSub,
            SettingsCategory::StatusBarSub,
        ]
        .into_iter()
        .filter(|&c| show(c))
        .collect();
        if show(SettingsCategory::Appearance) || !app_subs.is_empty() {
            let open = self.appearance_open || !query_lower.is_empty();
            tree = tree.child(self.nav_row(
                SettingsCategory::Appearance,
                false,
                Some(open),
                p,
                reduce,
                cx,
            ));
            if !app_subs.is_empty() {
                tree = tree.child(self.animated_sub_list(
                    "settings-sub-appearance",
                    open,
                    app_subs,
                    p,
                    reduce,
                    cx,
                ));
            }
        }
        if show(SettingsCategory::Notifications) {
            tree = tree.child(self.nav_row(
                SettingsCategory::Notifications,
                false,
                None,
                p,
                reduce,
                cx,
            ));
        }
        if show(SettingsCategory::Downloads) {
            tree =
                tree.child(self.nav_row(SettingsCategory::Downloads, false, None, p, reduce, cx));
        }
        if show(SettingsCategory::Network) {
            tree = tree.child(self.nav_row(SettingsCategory::Network, false, None, p, reduce, cx));
        }
        let adv_subs: Vec<SettingsCategory> = [
            SettingsCategory::BehaviorSub,
            SettingsCategory::PostProcSub,
            SettingsCategory::ToolsSub,
        ]
        .into_iter()
        .filter(|&c| show(c))
        .collect();
        if show(SettingsCategory::Advanced) || !adv_subs.is_empty() {
            let open = self.advanced_open || !query_lower.is_empty();
            tree = tree.child(self.nav_row(
                SettingsCategory::Advanced,
                false,
                Some(open),
                p,
                reduce,
                cx,
            ));
            if !adv_subs.is_empty() {
                tree = tree.child(self.animated_sub_list(
                    "settings-sub-advanced",
                    open,
                    adv_subs,
                    p,
                    reduce,
                    cx,
                ));
            }
        }
        if show(SettingsCategory::Tools) {
            tree = tree.child(self.nav_row(SettingsCategory::Tools, false, None, p, reduce, cx));
        }
        if show(SettingsCategory::Terminal) {
            tree = tree.child(self.nav_row(SettingsCategory::Terminal, false, None, p, reduce, cx));
        }
        let about_subs: Vec<SettingsCategory> = [
            SettingsCategory::AboutUpdatesSub,
            SettingsCategory::AboutBuiltWithSub,
            SettingsCategory::AboutBuildInfoSub,
            SettingsCategory::AboutCreditsSub,
        ]
        .into_iter()
        .filter(|&c| show(c))
        .collect();
        if show(SettingsCategory::About) || !about_subs.is_empty() {
            let open = self.about_open || !query_lower.is_empty();
            tree =
                tree.child(self.nav_row(SettingsCategory::About, false, Some(open), p, reduce, cx));
            if !about_subs.is_empty() {
                tree = tree.child(self.animated_sub_list(
                    "settings-sub-about",
                    open,
                    about_subs,
                    p,
                    reduce,
                    cx,
                ));
            }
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
                    .h(px(32.))
                    .gap(px(6.))
                    .pl(px(8.))
                    .pr(px(4.))
                    .items_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.bg)
                    .child(
                        icon("search")
                            .size(px(13.))
                            .flex_shrink_0()
                            .text_color(p.dim),
                    )
                    .child(
                        div().flex_1().min_w_0().child(clipboard::input(
                            &self.search,
                            Input::new(&self.search)
                                .small()
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false),
                        )),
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
                                .tooltip(crate::widgets::tooltip(clear_tip.clone()))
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
            .relative()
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
            .font_family(primary_font(cx))
            .text_size(px(BODY))
            .track_focus(&self.focus)
            .key_context("ClipXSettingsWindow")
            .on_action(cx.listener(|_, _: &Dismiss, w, cx| {
                close_settings_window(w, cx);
            }))
            .child(minimal_title_with_close(w, p, radii, |w, cx| {
                close_settings_window(w, cx);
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
            .when_some(
                theme_reveal::overlay(theme_reveal::RevealWindowKind::Settings, cx),
                |d, el| d.child(el),
            )
    }
}

fn resolve_scroll_spy_section(
    pre_scroll_tops_rel: &[f32],
    offset_y: f32,
    max_offset: f32,
    reference_y: f32,
) -> usize {
    if pre_scroll_tops_rel.is_empty() {
        return 0;
    }
    // Only snap to the final section at the actual end of scroll, never merely
    // because the last section becomes partially visible near the bottom.
    if max_offset > 0.0 && offset_y >= max_offset - 12.0 {
        return pre_scroll_tops_rel.len() - 1;
    }
    let mut found = 0usize;
    for (ix, &pre_top) in pre_scroll_tops_rel.iter().enumerate() {
        let visual_top = pre_top - offset_y;
        if visual_top <= reference_y {
            found = ix;
        } else {
            break;
        }
    }
    found
}

fn close_settings_window(w: &mut Window, cx: &mut App) {
    cx.global_mut::<AppController>().settings_window = None;
    w.remove_window();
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

#[cfg(test)]
mod tests {
    use super::resolve_scroll_spy_section;

    #[::core::prelude::v1::test]
    fn scroll_spy_tracks_all_intermediate_sections_both_directions() {
        // Pre-scroll relative tops for Theme (0), Fonts (1), Download metadata (2), Status bar (3)
        let tops = [0.0, 220.0, 390.0, 980.0];
        let max_offset = 680.0;
        let ref_y = 56.0;

        // Scrolling down
        assert_eq!(resolve_scroll_spy_section(&tops, 0.0, max_offset, ref_y), 0);
        assert_eq!(
            resolve_scroll_spy_section(&tops, 160.0, max_offset, ref_y),
            0
        );
        assert_eq!(
            resolve_scroll_spy_section(&tops, 170.0, max_offset, ref_y),
            1
        );
        assert_eq!(
            resolve_scroll_spy_section(&tops, 320.0, max_offset, ref_y),
            1
        );
        assert_eq!(
            resolve_scroll_spy_section(&tops, 340.0, max_offset, ref_y),
            2
        );
        // Partially visible last section must NOT prematurely jump to Status bar
        assert_eq!(
            resolve_scroll_spy_section(&tops, 600.0, max_offset, ref_y),
            2
        );
        // True bottom of scroll selects Status bar even if it cannot reach ref_y
        assert_eq!(
            resolve_scroll_spy_section(&tops, 672.0, max_offset, ref_y),
            3
        );

        // Scrolling back up
        assert_eq!(
            resolve_scroll_spy_section(&tops, 600.0, max_offset, ref_y),
            2
        );
        assert_eq!(
            resolve_scroll_spy_section(&tops, 340.0, max_offset, ref_y),
            2
        );
        assert_eq!(
            resolve_scroll_spy_section(&tops, 200.0, max_offset, ref_y),
            1
        );
        assert_eq!(
            resolve_scroll_spy_section(&tops, 20.0, max_offset, ref_y),
            0
        );
    }

    #[::core::prelude::v1::test]
    fn scroll_spy_tracks_about_subcategories_after_header_card() {
        // Items 1..=4 on About: Updates, Built with, Build information, Project and credits
        // (item 0 is the centered header card and is excluded from the slice).
        let tops = [190.0, 420.0, 680.0, 1020.0];
        let max_offset = 760.0;
        let ref_y = 56.0;

        // Scrolling down
        assert_eq!(resolve_scroll_spy_section(&tops, 0.0, max_offset, ref_y), 0);
        assert_eq!(
            resolve_scroll_spy_section(&tops, 380.0, max_offset, ref_y),
            1
        );
        assert_eq!(
            resolve_scroll_spy_section(&tops, 640.0, max_offset, ref_y),
            2
        );
        // Partially visible last section must NOT jump early
        assert_eq!(
            resolve_scroll_spy_section(&tops, 720.0, max_offset, ref_y),
            2
        );
        // True bottom selects Project and credits
        assert_eq!(
            resolve_scroll_spy_section(&tops, 752.0, max_offset, ref_y),
            3
        );

        // Scrolling back up
        assert_eq!(
            resolve_scroll_spy_section(&tops, 640.0, max_offset, ref_y),
            2
        );
        assert_eq!(
            resolve_scroll_spy_section(&tops, 380.0, max_offset, ref_y),
            1
        );
        assert_eq!(
            resolve_scroll_spy_section(&tops, 40.0, max_offset, ref_y),
            0
        );
    }

    #[::core::prelude::v1::test]
    fn scroll_spy_handles_non_scrollable_and_empty_pages() {
        assert_eq!(resolve_scroll_spy_section(&[], 0.0, 0.0, 56.0), 0);
        assert_eq!(
            resolve_scroll_spy_section(&[0.0, 120.0, 260.0], 0.0, 0.0, 56.0),
            0
        );
    }
}
