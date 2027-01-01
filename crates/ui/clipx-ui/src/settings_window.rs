use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsCategory {
    General,
    Appearance,
    ThemeSub,
    LayoutSub,
    FontsSub,
    MetaSub,
    StatusBarSub,
    Notifications,
    Downloads,
    DownloadsGeneralSub,
    DownloadsProfilesSub,
    DownloadsMediaSub,
    DownloadsMetadataSub,
    DownloadsFileSub,
    DownloadsBehaviorSub,
    Storage,
    StorageDiskSpaceSub,
    StorageUsageSub,
    Network,
    ApiServer,
    Clippy,
    Advanced,
    BehaviorSub,
    PostProcSub,
    Tools,
    ToolsGeneralSub,
    ToolsConverterSub,
    ToolsCompressorSub,
    ToolsTerminalSub,
    ToolsDiagnosticsSub,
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
    Storage,
    Network,
    ApiServer,
    Clippy,
    Advanced,
    Tools,
    About,
}

impl SettingsCategory {
    pub fn page(self) -> SettingsPage {
        match self {
            Self::General => SettingsPage::General,
            Self::Appearance
            | Self::ThemeSub
            | Self::LayoutSub
            | Self::FontsSub
            | Self::MetaSub
            | Self::StatusBarSub => SettingsPage::Appearance,
            Self::Notifications => SettingsPage::Notifications,
            Self::Downloads
            | Self::DownloadsGeneralSub
            | Self::DownloadsProfilesSub
            | Self::DownloadsMediaSub
            | Self::DownloadsMetadataSub
            | Self::DownloadsFileSub
            | Self::DownloadsBehaviorSub => SettingsPage::Downloads,
            Self::Storage | Self::StorageDiskSpaceSub | Self::StorageUsageSub => {
                SettingsPage::Storage
            }
            Self::Network => SettingsPage::Network,
            Self::ApiServer => SettingsPage::ApiServer,
            Self::Clippy => SettingsPage::Clippy,
            Self::Advanced | Self::BehaviorSub | Self::PostProcSub => SettingsPage::Advanced,
            Self::Tools
            | Self::ToolsGeneralSub
            | Self::ToolsConverterSub
            | Self::ToolsCompressorSub
            | Self::ToolsTerminalSub
            | Self::ToolsDiagnosticsSub => SettingsPage::Tools,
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
            Self::LayoutSub => 1,
            Self::FontsSub => 2,
            Self::MetaSub => 3,
            Self::StatusBarSub => 4,
            Self::Downloads | Self::DownloadsGeneralSub => 0,
            Self::DownloadsProfilesSub => 1,
            Self::DownloadsMediaSub => 2,
            Self::DownloadsMetadataSub => 3,
            Self::DownloadsFileSub => 4,
            Self::DownloadsBehaviorSub => 5,
            Self::Storage | Self::StorageDiskSpaceSub => 0,
            Self::StorageUsageSub => 1,
            Self::Advanced | Self::BehaviorSub => 0,
            Self::PostProcSub => 1,
            Self::Tools | Self::ToolsGeneralSub => 0,
            Self::ToolsConverterSub => 1,
            Self::ToolsCompressorSub => 2,
            Self::ToolsTerminalSub => 3,
            Self::ToolsDiagnosticsSub => 4,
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
            (SettingsPage::Appearance, 1) => Self::LayoutSub,
            (SettingsPage::Appearance, 2) => Self::FontsSub,
            (SettingsPage::Appearance, 3) => Self::MetaSub,
            (SettingsPage::Appearance, _) => Self::StatusBarSub,
            (SettingsPage::Advanced, 0) => Self::BehaviorSub,
            (SettingsPage::Advanced, _) => Self::PostProcSub,
            (SettingsPage::About, 0) => Self::AboutUpdatesSub,
            (SettingsPage::About, 1) => Self::AboutBuiltWithSub,
            (SettingsPage::About, 2) => Self::AboutBuildInfoSub,
            (SettingsPage::About, _) => Self::AboutCreditsSub,
            (SettingsPage::General, _) => Self::General,
            (SettingsPage::Notifications, _) => Self::Notifications,
            (SettingsPage::Downloads, 0) => Self::DownloadsGeneralSub,
            (SettingsPage::Downloads, 1) => Self::DownloadsProfilesSub,
            (SettingsPage::Downloads, 2) => Self::DownloadsMediaSub,
            (SettingsPage::Downloads, 3) => Self::DownloadsMetadataSub,
            (SettingsPage::Downloads, 4) => Self::DownloadsFileSub,
            (SettingsPage::Downloads, _) => Self::DownloadsBehaviorSub,
            (SettingsPage::Storage, 0) => Self::StorageDiskSpaceSub,
            (SettingsPage::Storage, _) => Self::StorageUsageSub,
            (SettingsPage::Network, _) => Self::Network,
            (SettingsPage::ApiServer, _) => Self::ApiServer,
            (SettingsPage::Clippy, _) => Self::Clippy,
            (SettingsPage::Tools, 0) => Self::ToolsGeneralSub,
            (SettingsPage::Tools, 1) => Self::ToolsConverterSub,
            (SettingsPage::Tools, 2) => Self::ToolsCompressorSub,
            (SettingsPage::Tools, 3) => Self::ToolsTerminalSub,
            (SettingsPage::Tools, _) => Self::ToolsDiagnosticsSub,
        }
    }

    pub fn label(self) -> String {
        i18n::t(self.label_key())
    }

    /// Top-level category owning this subcategory.
    pub fn parent(self) -> Option<Self> {
        let parent = match self.page() {
            SettingsPage::Appearance => Self::Appearance,
            SettingsPage::Downloads => Self::Downloads,
            SettingsPage::Storage => Self::Storage,
            SettingsPage::Advanced => Self::Advanced,
            SettingsPage::Tools => Self::Tools,
            SettingsPage::About => Self::About,
            SettingsPage::General
            | SettingsPage::Notifications
            | SettingsPage::Network
            | SettingsPage::ApiServer
            | SettingsPage::Clippy => {
                return None;
            }
        };
        (parent != self).then_some(parent)
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::General => "settings-cat-general",
            Self::Appearance => "settings-cat-appearance",
            Self::ThemeSub => "settings-sub-theme",
            Self::LayoutSub => "settings-sub-layout",
            Self::FontsSub => "settings-sub-fonts",
            Self::MetaSub => "settings-sub-metadata",
            Self::StatusBarSub => "settings-sub-statusbar",
            Self::Notifications => "settings-cat-notifications",
            Self::Downloads => "settings-cat-downloads",
            Self::DownloadsGeneralSub => "settings-sub-downloads-general",
            Self::DownloadsProfilesSub => "profile-section-profiles",
            Self::DownloadsMediaSub => "profile-section-media",
            Self::DownloadsMetadataSub => "profile-section-metadata",
            Self::DownloadsFileSub => "profile-section-file",
            Self::DownloadsBehaviorSub => "profile-section-behavior",
            Self::Storage => "settings-cat-storage",
            Self::StorageDiskSpaceSub => "settings-sub-storage-disk",
            Self::StorageUsageSub => "settings-sub-storage-usage",
            Self::Network => "settings-cat-network",
            Self::ApiServer => "settings-cat-api",
            Self::Clippy => "settings-cat-clippy",
            Self::Advanced => "settings-cat-advanced",
            Self::BehaviorSub => "settings-sub-behavior",
            Self::PostProcSub => "settings-sub-postprocessing",
            Self::Tools => "settings-cat-tools",
            Self::ToolsGeneralSub => "settings-sub-tools-general",
            Self::ToolsConverterSub => "settings-sub-tools-converter",
            Self::ToolsCompressorSub => "settings-sub-tools-compressor",
            Self::ToolsTerminalSub => "settings-sub-terminal",
            Self::ToolsDiagnosticsSub => "settings-sub-tools-diagnostics",
            Self::About => "settings-cat-about",
            Self::AboutUpdatesSub => "settings-section-updates",
            Self::AboutBuiltWithSub => "about-built-with",
            Self::AboutBuildInfoSub => "about-build-info",
            Self::AboutCreditsSub => "about-project-credits",
        }
    }

    /// Icon for top-level categories.
    pub fn icon(self) -> Option<&'static str> {
        match self {
            Self::General => Some("settings"),
            Self::Appearance => Some("palette"),
            Self::Notifications => Some("bell"),
            Self::Downloads => Some("download"),
            Self::Storage => Some("hard-drive"),
            Self::Network => Some("globe"),
            Self::ApiServer => Some("server"),
            Self::Clippy => Some("clippy"),
            Self::Advanced => Some("sliders-horizontal"),
            Self::Tools => Some("wrench"),
            Self::About => Some("info"),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SettingsUiState {
    pub category: SettingsCategory,
    pub appearance_open: bool,
    pub downloads_open: bool,
    pub storage_open: bool,
    pub advanced_open: bool,
    pub tools_open: bool,
    pub about_open: bool,
}

impl Default for SettingsUiState {
    fn default() -> Self {
        Self {
            category: SettingsCategory::General,
            appearance_open: false,
            downloads_open: false,
            storage_open: false,
            advanced_open: false,
            tools_open: false,
            about_open: false,
        }
    }
}

pub(crate) struct SettingsView {
    pub category: SettingsCategory,
    pub appearance_open: bool,
    pub downloads_open: bool,
    pub storage_open: bool,
    pub advanced_open: bool,
    pub tools_open: bool,
    pub about_open: bool,
    pub search: Entity<InputState>,
    pub scroll: ScrollHandle,
    pub focus: FocusHandle,
    pub screen: WeakEntity<Screen>,
    pub last_lang: String,
    highlight_generation: u64,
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
        if saved.category.page() == SettingsPage::Storage
            && let Some(screen_entity) = screen.upgrade()
        {
            cx.defer(move |cx| {
                screen_entity.update(cx, |s, cx| s.ensure_storage_loaded(cx));
            });
        }
        if saved.category.page() == SettingsPage::Clippy
            && let Some(screen_entity) = screen.upgrade()
        {
            cx.defer(move |cx| {
                screen_entity.update(cx, |s, cx| s.ensure_clippy_loaded(cx));
            });
        }
        Self {
            category: saved.category,
            appearance_open: saved.appearance_open,
            downloads_open: saved.downloads_open,
            storage_open: saved.storage_open,
            advanced_open: saved.advanced_open,
            tools_open: saved.tools_open,
            about_open: saved.about_open,
            search,
            scroll: ScrollHandle::new(),
            focus,
            screen,
            last_lang: lang,
            highlight_generation: 0,
        }
    }

    fn persist_ui_state(&self, cx: &mut App) {
        cx.global_mut::<AppController>().settings_ui = SettingsUiState {
            category: self.category,
            appearance_open: self.appearance_open,
            downloads_open: self.downloads_open,
            storage_open: self.storage_open,
            advanced_open: self.advanced_open,
            tools_open: self.tools_open,
            about_open: self.about_open,
        };
    }

    fn select_category(&mut self, cat: SettingsCategory, cx: &mut Context<Self>) {
        let old_page = self.category.page();
        let new_page = cat.page();
        let is_parent = matches!(
            cat,
            SettingsCategory::Appearance
                | SettingsCategory::Downloads
                | SettingsCategory::Storage
                | SettingsCategory::Advanced
                | SettingsCategory::Tools
                | SettingsCategory::About
        );
        if is_parent {
            match cat {
                SettingsCategory::Appearance => self.appearance_open = !self.appearance_open,
                SettingsCategory::Downloads => self.downloads_open = !self.downloads_open,
                SettingsCategory::Storage => self.storage_open = !self.storage_open,
                SettingsCategory::Advanced => self.advanced_open = !self.advanced_open,
                SettingsCategory::Tools => self.tools_open = !self.tools_open,
                SettingsCategory::About => self.about_open = !self.about_open,
                _ => {}
            }
            if old_page != new_page {
                self.category = SettingsCategory::from_page_anchor(new_page, 0);
                self.scroll.set_offset(point(px(0.), px(0.)));
            }
        } else {
            self.category = cat;
            if new_page == SettingsPage::Downloads {
                self.downloads_open = true;
            }
            if new_page == SettingsPage::Storage {
                self.storage_open = true;
            }
            if new_page == SettingsPage::Tools {
                self.tools_open = true;
            }
            if new_page == SettingsPage::About {
                self.about_open = true;
            }
            if old_page == new_page {
                // Pure anchor navigation within the same page — no content replacement or rebuild!
                self.scroll.scroll_to_top_of_item(cat.anchor_index());
            } else if (new_page == SettingsPage::About && cat != SettingsCategory::AboutUpdatesSub)
                || (new_page == SettingsPage::Downloads
                    && cat != SettingsCategory::DownloadsGeneralSub)
                || (new_page == SettingsPage::Storage
                    && cat != SettingsCategory::StorageDiskSpaceSub)
                || (new_page == SettingsPage::Tools && cat != SettingsCategory::ToolsGeneralSub)
            {
                self.scroll.scroll_to_top_of_item(cat.anchor_index());
            } else {
                self.scroll.set_offset(point(px(0.), px(0.)));
            }
        }
        if new_page == SettingsPage::Storage
            && let Some(screen_entity) = self.screen.upgrade()
        {
            screen_entity.update(cx, |s, cx| s.ensure_storage_loaded(cx));
        }
        if new_page == SettingsPage::Clippy
            && let Some(screen_entity) = self.screen.upgrade()
        {
            screen_entity.update(cx, |s, cx| s.ensure_clippy_loaded(cx));
        }
        self.persist_ui_state(cx);
        cx.notify();
    }

    /// Flat list of individual settings matching the query, across every page.
    fn search_results(&self, query: &str, p: Palette, cx: &Context<Self>) -> AnyElement {
        let hits = crate::settings_registry::search(query);
        if hits.is_empty() {
            return div()
                .flex_1()
                .px(px(8.))
                .child(caption(i18n::t("settings-no-results"), p))
                .into_any_element();
        }
        let results = hits.into_iter().map(|entry| {
            let (id, category) = (entry.id, entry.category);
            col()
                .id(SharedString::from(format!("search-hit-{id}")))
                .w_full()
                .flex_shrink_0()
                .px(px(8.))
                .py(px(6.))
                .gap(px(2.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|d| d.bg(p.hover))
                .on_click(cx.listener(move |s, _, w, cx| s.reveal_setting(id, category, w, cx)))
                .child(
                    div()
                        .w_full()
                        .text_size(rem_px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(entry.label()),
                )
                .when_some(entry.info(), |d, info| {
                    d.child(
                        div()
                            .w_full()
                            .line_clamp(2)
                            .text_size(rem_px(11.))
                            .text_color(p.dim)
                            .child(info),
                    )
                })
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_size(rem_px(10.5))
                        .text_color(p.accent)
                        .child(entry.path()),
                )
        });
        col()
            .flex_1()
            .gap(px(2.))
            .children(results)
            .overflow_y_scrollbar()
            .id("settings-search-results")
            .into_any_element()
    }

    /// Opens the page holding a search result, scrolls to the row and tints it briefly.
    fn reveal_setting(
        &mut self,
        id: &'static str,
        category: SettingsCategory,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.category.page() != category.page() {
            self.scroll.set_offset(point(px(0.), px(0.)));
        }
        self.category = category;
        match category.parent() {
            Some(SettingsCategory::Appearance) => self.appearance_open = true,
            Some(SettingsCategory::Downloads) => self.downloads_open = true,
            Some(SettingsCategory::Storage) => self.storage_open = true,
            Some(SettingsCategory::Advanced) => self.advanced_open = true,
            Some(SettingsCategory::Tools) => self.tools_open = true,
            Some(SettingsCategory::About) => self.about_open = true,
            _ => {}
        }
        if category.page() == SettingsPage::Storage
            && let Some(screen_entity) = self.screen.upgrade()
        {
            screen_entity.update(cx, |s, cx| s.ensure_storage_loaded(cx));
        }
        if category.page() == SettingsPage::Clippy
            && let Some(screen_entity) = self.screen.upgrade()
        {
            screen_entity.update(cx, |s, cx| s.ensure_clippy_loaded(cx));
        }
        self.persist_ui_state(cx);

        self.highlight_generation = self.highlight_generation.wrapping_add(1);
        let generation = self.highlight_generation;
        let pending_scroll = std::rc::Rc::new(std::cell::Cell::new(true));
        cx.set_global(crate::settings_registry::Highlight {
            id,
            generation,
            pending_scroll: pending_scroll.clone(),
            scroll: self.scroll.clone(),
        });
        // Rows hidden by the current configuration never report a position: fall back to
        // the section that owns them.
        cx.spawn_in(w, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let _ = this.update(cx, |s, cx| {
                if pending_scroll.replace(false) {
                    s.scroll.scroll_to_top_of_item(category.anchor_index());
                    cx.notify();
                }
            });
            cx.background_executor()
                .timer(crate::settings_registry::HIGHLIGHT_DURATION)
                .await;
            let _ = this.update(cx, |_, cx| {
                if cx
                    .try_global::<crate::settings_registry::Highlight>()
                    .is_some_and(|h| h.generation == generation)
                {
                    cx.remove_global::<crate::settings_registry::Highlight>();
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn sync_scroll_spy(&mut self, cx: &mut Context<Self>) {
        let page = self.category.page();
        // `(first_item_ix, section_count)`: About skips item `0` (centered logo header card).
        let (first_ix, section_count) = match page {
            SettingsPage::Appearance => (0usize, 5usize),
            SettingsPage::Downloads => (0usize, 6usize),
            SettingsPage::Storage => (0usize, 2usize),
            SettingsPage::Advanced => (0usize, 2usize),
            SettingsPage::Tools => (0usize, 5usize),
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
            .h(rem_px(32.))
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
                    .text_size(rem_px(if indent { 12.5 } else { 13. }))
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
            (count as f32) * 32.0 * ui_scale() + ((count - 1) as f32) * 2.0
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

fn breadcrumb_segments(cat: SettingsCategory) -> Vec<SharedString> {
    let root = SharedString::from(i18n::t("settings-title"));
    match cat {
        SettingsCategory::ThemeSub
        | SettingsCategory::LayoutSub
        | SettingsCategory::FontsSub
        | SettingsCategory::MetaSub
        | SettingsCategory::StatusBarSub => vec![
            root,
            SettingsCategory::Appearance.label().into(),
            cat.label().into(),
        ],
        SettingsCategory::DownloadsGeneralSub
        | SettingsCategory::DownloadsProfilesSub
        | SettingsCategory::DownloadsMediaSub
        | SettingsCategory::DownloadsMetadataSub
        | SettingsCategory::DownloadsFileSub
        | SettingsCategory::DownloadsBehaviorSub => vec![
            root,
            SettingsCategory::Downloads.label().into(),
            cat.label().into(),
        ],
        SettingsCategory::StorageDiskSpaceSub | SettingsCategory::StorageUsageSub => vec![
            root,
            SettingsCategory::Storage.label().into(),
            cat.label().into(),
        ],
        SettingsCategory::BehaviorSub | SettingsCategory::PostProcSub => vec![
            root,
            SettingsCategory::Advanced.label().into(),
            cat.label().into(),
        ],
        SettingsCategory::ToolsGeneralSub
        | SettingsCategory::ToolsConverterSub
        | SettingsCategory::ToolsCompressorSub
        | SettingsCategory::ToolsTerminalSub
        | SettingsCategory::ToolsDiagnosticsSub => vec![
            root,
            SettingsCategory::Tools.label().into(),
            cat.label().into(),
        ],
        SettingsCategory::AboutUpdatesSub
        | SettingsCategory::AboutBuiltWithSub
        | SettingsCategory::AboutBuildInfoSub
        | SettingsCategory::AboutCreditsSub => vec![
            root,
            SettingsCategory::About.label().into(),
            cat.label().into(),
        ],
        other => vec![root, other.label().into()],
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
        let radii = window_frame_radii(w, cx);
        let query = self.search.read(cx).value().to_string();
        let active_page = self.category.page();

        let mut tree = col()
            .flex_1()
            .gap(px(2.))
            .overflow_y_scrollbar()
            .id("settings-cat-scroll");

        tree = tree.child(self.nav_row(SettingsCategory::General, false, None, p, reduce, cx));
        let app_subs: Vec<SettingsCategory> = [
            SettingsCategory::ThemeSub,
            SettingsCategory::LayoutSub,
            SettingsCategory::FontsSub,
            SettingsCategory::MetaSub,
            SettingsCategory::StatusBarSub,
        ]
        .to_vec();
        {
            let open = self.appearance_open;
            tree = tree.child(self.nav_row(
                SettingsCategory::Appearance,
                false,
                Some(open),
                p,
                reduce,
                cx,
            ));
            tree = tree.child(self.animated_sub_list(
                "settings-sub-appearance",
                open,
                app_subs,
                p,
                reduce,
                cx,
            ));
        }
        tree =
            tree.child(self.nav_row(SettingsCategory::Notifications, false, None, p, reduce, cx));
        let dl_subs: Vec<SettingsCategory> = [
            SettingsCategory::DownloadsGeneralSub,
            SettingsCategory::DownloadsProfilesSub,
            SettingsCategory::DownloadsMediaSub,
            SettingsCategory::DownloadsMetadataSub,
            SettingsCategory::DownloadsFileSub,
            SettingsCategory::DownloadsBehaviorSub,
        ]
        .to_vec();
        {
            let open = self.downloads_open;
            tree = tree.child(self.nav_row(
                SettingsCategory::Downloads,
                false,
                Some(open),
                p,
                reduce,
                cx,
            ));
            tree = tree.child(self.animated_sub_list(
                "settings-sub-downloads",
                open,
                dl_subs,
                p,
                reduce,
                cx,
            ));
        }
        let storage_subs: Vec<SettingsCategory> = [
            SettingsCategory::StorageDiskSpaceSub,
            SettingsCategory::StorageUsageSub,
        ]
        .to_vec();
        {
            let open = self.storage_open;
            tree = tree.child(self.nav_row(
                SettingsCategory::Storage,
                false,
                Some(open),
                p,
                reduce,
                cx,
            ));
            tree = tree.child(self.animated_sub_list(
                "settings-sub-storage",
                open,
                storage_subs,
                p,
                reduce,
                cx,
            ));
        }
        tree = tree.child(self.nav_row(SettingsCategory::Network, false, None, p, reduce, cx));
        tree = tree.child(self.nav_row(SettingsCategory::ApiServer, false, None, p, reduce, cx));
        tree = tree.child(self.nav_row(SettingsCategory::Clippy, false, None, p, reduce, cx));
        let adv_subs: Vec<SettingsCategory> =
            [SettingsCategory::BehaviorSub, SettingsCategory::PostProcSub].to_vec();
        {
            let open = self.advanced_open;
            tree = tree.child(self.nav_row(
                SettingsCategory::Advanced,
                false,
                Some(open),
                p,
                reduce,
                cx,
            ));
            tree = tree.child(self.animated_sub_list(
                "settings-sub-advanced",
                open,
                adv_subs,
                p,
                reduce,
                cx,
            ));
        }
        let tools_subs: Vec<SettingsCategory> = [
            SettingsCategory::ToolsGeneralSub,
            SettingsCategory::ToolsConverterSub,
            SettingsCategory::ToolsCompressorSub,
            SettingsCategory::ToolsTerminalSub,
            SettingsCategory::ToolsDiagnosticsSub,
        ]
        .to_vec();
        {
            let open = self.tools_open;
            tree =
                tree.child(self.nav_row(SettingsCategory::Tools, false, Some(open), p, reduce, cx));
            tree = tree.child(self.animated_sub_list(
                "settings-sub-tools",
                open,
                tools_subs,
                p,
                reduce,
                cx,
            ));
        }
        let about_subs: Vec<SettingsCategory> = [
            SettingsCategory::AboutUpdatesSub,
            SettingsCategory::AboutBuiltWithSub,
            SettingsCategory::AboutBuildInfoSub,
            SettingsCategory::AboutCreditsSub,
        ]
        .to_vec();
        {
            let open = self.about_open;
            tree =
                tree.child(self.nav_row(SettingsCategory::About, false, Some(open), p, reduce, cx));
            tree = tree.child(self.animated_sub_list(
                "settings-sub-about",
                open,
                about_subs,
                p,
                reduce,
                cx,
            ));
        }

        let tree = if query.trim().is_empty() {
            tree.into_any_element()
        } else {
            self.search_results(&query, p, cx)
        };

        let has_query = !self.search.read(cx).value().trim().is_empty();
        let clear_tip = i18n::t("tip-clear-search");
        // Full-height sidebar extending to the top edge of the window (no full-width titlebar seam).
        let sidebar = col()
            .w(px(224. * ui_scale().max(1.0)))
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
                row()
                    .w_full()
                    .h(rem_px(32.))
                    .gap(px(6.))
                    .pl(px(8.))
                    .pr(px(4.))
                    .items_center()
                    .rounded(px(7.))
                    .border_1()
                    .border_color(p.line.opacity(0.85))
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

        // Integrated right-pane header: dynamic breadcrumb left + circular window controls right.
        let breadcrumb =
            crate::panel::settings_breadcrumb(breadcrumb_segments(self.category), p, cx);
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
                    close_settings_window(w, cx);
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

        let content: AnyElement = if let Some(screen_entity) = self.screen.upgrade() {
            let sections =
                screen_entity.update(cx, |s, cx| s.settings_sections(active_page, p, cx));
            let scroll = self.scroll.clone();
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .w_full()
                .relative()
                .child(
                    col()
                        .id("settings-scroll")
                        .size_full()
                        .min_w_0()
                        .px_6()
                        .pt_2()
                        .pb_8()
                        .gap_3()
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .on_scroll(cx.listener(|s, _, w, cx| {
                            // Read `scroll.offset()` on the next frame so GPUI's scroll handler
                            // and prepaint have applied the wheel/trackpad delta first.
                            let weak = cx.weak_entity();
                            w.on_next_frame(move |_, cx| {
                                let _ = weak.update(cx, |s, cx| s.sync_scroll_spy(cx));
                            });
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
            .key_context("ClipXSettingsWindow")
            .on_action(cx.listener(|_, _: &Dismiss, w, cx| {
                close_settings_window(w, cx);
            }))
            .child(sidebar)
            .child(right_pane)
            .when_some(theme_transition::driver(cx), |d, el| d.child(el))
    }
}

fn resolve_scroll_spy_section(
    pre_scroll_tops_rel: &[f32],
    offset_y: f32,
    max_offset: f32,
    reference_y: f32,
) -> usize {
    let n = pre_scroll_tops_rel.len();
    if n == 0 || max_offset <= 0.0 || offset_y <= 0.0 {
        return 0;
    }
    // Natural scroll offset where each section's top reaches `reference_y`.
    let last_reachable = pre_scroll_tops_rel
        .iter()
        .rposition(|&pre_top| pre_top - reference_y <= max_offset)
        .unwrap_or(0);

    if last_reachable + 1 < n {
        let trailing_count = n - 1 - last_reachable;
        let last_start = (pre_scroll_tops_rel[last_reachable] - reference_y).max(0.0);
        let next_start = (pre_scroll_tops_rel[last_reachable + 1] - reference_y).max(last_start);
        let last_dwell = (max_offset - last_start).max(0.0);
        let next_gap = (next_start - last_start).max(1.0);

        if trailing_count >= 2 {
            // Multiple trailing sections cannot reach `reference_y`: give `last_reachable`
            // and every unreachable trailing section equal scroll bands over `[last_start, max_offset]`
            // so no intermediate section (e.g. `File & destination`) is ever squeezed out.
            if offset_y >= last_start {
                let bands = trailing_count + 1;
                let span = (max_offset - last_start).max(1.0);
                let progress = ((offset_y - last_start) / span).clamp(0.0, 1.0);
                let step = (progress * bands as f32).floor() as usize;
                return (last_reachable + step).min(n - 1);
            }
        } else if last_reachable > 0 && last_dwell < 0.25 * next_gap {
            // Single unreachable trailing section squeezing `last_reachable` into a sliver near
            // `max_offset`: share `[prev_start, max_offset]` evenly across `prev`, `last_reachable`,
            // and `n - 1` so every section stays reachable under normal wheel increments.
            let prev_start = (pre_scroll_tops_rel[last_reachable - 1] - reference_y).max(0.0);
            if offset_y >= prev_start {
                let span = (max_offset - prev_start).max(1.0);
                let progress = ((offset_y - prev_start) / span).clamp(0.0, 1.0);
                let step = (progress * 3.0).floor() as usize;
                return (last_reachable - 1 + step).min(n - 1);
            }
        } else {
            // One unreachable trailing section and `last_reachable` already has comfortable dwell:
            // smoothly sweep the reference line down to the final section at `max_offset`.
            if offset_y > last_start {
                let end_off = (max_offset - 8.0).max(last_start + 1.0);
                let t = ((offset_y - last_start) / (end_off - last_start)).clamp(0.0, 1.0);
                let last_top_at_max = pre_scroll_tops_rel[n - 1] - max_offset;
                let target_ref = (last_top_at_max + 12.0).max(reference_y);
                let effective_ref = reference_y + t * (target_ref - reference_y);
                let mut found = 0usize;
                for (ix, &pre_top) in pre_scroll_tops_rel.iter().enumerate() {
                    if pre_top - offset_y <= effective_ref {
                        found = ix;
                    } else {
                        break;
                    }
                }
                return found;
            }
        }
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

pub(crate) fn open_settings_at(cat: SettingsCategory, cx: &mut App) {
    {
        let ui = &mut cx.global_mut::<AppController>().settings_ui;
        ui.category = cat;
        if cat.page() == SettingsPage::About {
            ui.about_open = true;
        }
    }
    if let Some(handle) = cx.global::<AppController>().settings_window {
        if handle
            .update(cx, |root, w, cx| {
                #[cfg(not(target_os = "linux"))]
                cx.activate(true);
                w.activate_window();
                if let Ok(view) = root.view().clone().downcast::<SettingsView>() {
                    view.update(cx, |s, cx| s.select_category(cat, cx));
                }
            })
            .is_ok()
        {
            return;
        }
        cx.global_mut::<AppController>().settings_window = None;
    }
    open_settings_window(cx);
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
        icon: app_window_icon(),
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

    #[::core::prelude::v1::test]
    fn scroll_spy_tracks_all_downloads_subcategories_both_directions() {
        use super::{SettingsCategory, SettingsPage};
        // Pre-scroll relative tops for all 6 flat sections in SettingsPage::Downloads:
        // General (0), Download profiles (1), Media settings (2),
        // Metadata & post-processing (3), File & destination (4), Download behavior (5)
        let tops = [0.0, 340.0, 500.0, 820.0, 1080.0, 1340.0];
        let max_offset = 1060.0;
        let ref_y = 56.0;

        // Forward scroll hits every section without skipping (even when section 4 is squeezed near max_offset)
        let mut seen_forward = Vec::new();
        let mut off = 0.0f32;
        while off <= max_offset {
            let idx = resolve_scroll_spy_section(&tops, off, max_offset, ref_y);
            if seen_forward.last().copied() != Some(idx) {
                seen_forward.push(idx);
            }
            off += 40.0;
        }
        assert_eq!(seen_forward, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(
            resolve_scroll_spy_section(&tops, 910.0, max_offset, ref_y),
            4
        );
        assert_eq!(
            resolve_scroll_spy_section(&tops, max_offset, max_offset, ref_y),
            5
        );

        // Reverse scroll hits every section back to General with 60px wheel ticks
        let mut seen_reverse = Vec::new();
        let mut roff = max_offset;
        loop {
            let idx = resolve_scroll_spy_section(&tops, roff, max_offset, ref_y);
            if seen_reverse.last().copied() != Some(idx) {
                seen_reverse.push(idx);
            }
            if roff <= 0.0 {
                break;
            }
            roff = (roff - 60.0).max(0.0);
        }
        assert_eq!(seen_reverse, vec![5, 4, 3, 2, 1, 0]);

        // Also verify when 2 trailing sections (File & destination + Download behavior) are unreachable
        let max_short = 880.0;
        let mut seen_short = Vec::new();
        let mut soff = 0.0f32;
        while soff <= max_short {
            let idx = resolve_scroll_spy_section(&tops, soff, max_short, ref_y);
            if seen_short.last().copied() != Some(idx) {
                seen_short.push(idx);
            }
            soff += 40.0;
        }
        assert_eq!(seen_short, vec![0, 1, 2, 3, 4, 5]);

        // Round-trip mapping between anchors and SettingsCategory variants
        for (ix, expected) in [
            SettingsCategory::DownloadsGeneralSub,
            SettingsCategory::DownloadsProfilesSub,
            SettingsCategory::DownloadsMediaSub,
            SettingsCategory::DownloadsMetadataSub,
            SettingsCategory::DownloadsFileSub,
            SettingsCategory::DownloadsBehaviorSub,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(expected.anchor_index(), ix);
            assert_eq!(
                SettingsCategory::from_page_anchor(SettingsPage::Downloads, ix),
                expected
            );
            assert_eq!(expected.page(), SettingsPage::Downloads);
        }
    }

    #[::core::prelude::v1::test]
    fn scroll_spy_visits_all_trailing_short_sections_without_skipping() {
        // Real-world Downloads geometry (620px Settings window, ~574px viewport):
        // both File & destination (4) and Download behavior (5) stay below ref_y=56 at max_offset.
        let tops = [0.0, 424.0, 604.0, 944.0, 1188.0, 1448.0];
        let max_offset = 1098.0;
        let ref_y = 56.0;

        let mut seen = Vec::new();
        for step in (0..=1098).step_by(20) {
            let ix = resolve_scroll_spy_section(&tops, step as f32, max_offset, ref_y);
            if seen.last().copied() != Some(ix) {
                seen.push(ix);
            }
        }
        let end_ix = resolve_scroll_spy_section(&tops, max_offset, max_offset, ref_y);
        if seen.last().copied() != Some(end_ix) {
            seen.push(end_ix);
        }
        assert_eq!(seen, vec![0, 1, 2, 3, 4, 5]);

        // Reverse scan hits the exact reverse sequence
        let mut rev = Vec::new();
        for step in (0..=1098).rev().step_by(20) {
            let ix = resolve_scroll_spy_section(&tops, step as f32, max_offset, ref_y);
            if rev.last().copied() != Some(ix) {
                rev.push(ix);
            }
        }
        assert_eq!(rev, vec![5, 4, 3, 2, 1, 0]);

        // Tall 1440p monitor (3 trailing sections stay below ref_y): still visits all 6 in order
        let tall_max = 772.0;
        let mut tall_seen = Vec::new();
        for step in (0..=772).step_by(12) {
            let ix = resolve_scroll_spy_section(&tops, step as f32, tall_max, ref_y);
            if tall_seen.last().copied() != Some(ix) {
                tall_seen.push(ix);
            }
        }
        let tall_end = resolve_scroll_spy_section(&tops, tall_max, tall_max, ref_y);
        if tall_seen.last().copied() != Some(tall_end) {
            tall_seen.push(tall_end);
        }
        assert_eq!(tall_seen, vec![0, 1, 2, 3, 4, 5]);
    }

    #[::core::prelude::v1::test]
    fn breadcrumb_tracks_top_level_and_nested_categories() {
        use super::{SettingsCategory, SettingsPage, breadcrumb_segments};
        assert_eq!(breadcrumb_segments(SettingsCategory::General).len(), 2);
        assert_eq!(breadcrumb_segments(SettingsCategory::Downloads).len(), 2);
        for sub in [
            SettingsCategory::DownloadsGeneralSub,
            SettingsCategory::DownloadsProfilesSub,
            SettingsCategory::DownloadsMediaSub,
            SettingsCategory::DownloadsMetadataSub,
            SettingsCategory::DownloadsFileSub,
            SettingsCategory::DownloadsBehaviorSub,
        ] {
            let trail = breadcrumb_segments(sub);
            assert_eq!(trail.len(), 3);
            assert_eq!(trail[1].as_ref(), SettingsCategory::Downloads.label());
            assert_eq!(trail[2].as_ref(), sub.label());
        }
        assert_eq!(breadcrumb_segments(SettingsCategory::ThemeSub).len(), 3);
        assert_eq!(breadcrumb_segments(SettingsCategory::FontsSub).len(), 3);
        assert_eq!(breadcrumb_segments(SettingsCategory::PostProcSub).len(), 3);
        for (ix, sub) in [
            SettingsCategory::ToolsGeneralSub,
            SettingsCategory::ToolsConverterSub,
            SettingsCategory::ToolsCompressorSub,
            SettingsCategory::ToolsTerminalSub,
            SettingsCategory::ToolsDiagnosticsSub,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(sub.anchor_index(), ix);
            assert_eq!(sub.page(), SettingsPage::Tools);
            assert_eq!(
                SettingsCategory::from_page_anchor(SettingsPage::Tools, ix),
                sub
            );
            let trail = breadcrumb_segments(sub);
            assert_eq!(trail.len(), 3);
            assert_eq!(trail[1].as_ref(), SettingsCategory::Tools.label());
            assert_eq!(trail[2].as_ref(), sub.label());
        }
        assert_eq!(
            breadcrumb_segments(SettingsCategory::AboutUpdatesSub).len(),
            3
        );
        assert_eq!(
            breadcrumb_segments(SettingsCategory::AboutCreditsSub).len(),
            3
        );
    }
}
