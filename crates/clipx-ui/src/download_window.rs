use super::*;
use gpui_component::switch::Switch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WizardStep {
    Method,
    Configure,
    Review,
}

impl WizardStep {
    fn index(self) -> usize {
        match self {
            Self::Method => 0,
            Self::Configure => 1,
            Self::Review => 2,
        }
    }
}

pub(crate) struct NewDownloadView {
    pub media: Media,
    pub thumb: PathBuf,
    pub step: WizardStep,
    pub smart_selected: bool,
    pub playlist_mode: PlaylistMode,
    pub playlist_selected: HashSet<usize>,
    pub playlist_thumbs: HashMap<usize, PathBuf>,
    pub playlist_thumb_requested: HashSet<usize>,
    pub format: usize,
    pub output: String,
    pub sub: String,
    pub folder: PathBuf,
    pub organize_by_type: bool,
    pub name: Entity<InputState>,
    pub error: String,
    pub scroll: ScrollHandle,
    pub focus: FocusHandle,
    tx: async_channel::Sender<Request>,
    screen: WeakEntity<Screen>,
}

fn wizard_dropdown(
    id: &'static str,
    label: String,
    options: Vec<String>,
    cx: &Context<NewDownloadView>,
    apply: impl Fn(&mut NewDownloadView, usize, &mut Window, &mut Context<NewDownloadView>) + 'static,
) -> AnyElement {
    let weak = cx.weak_entity();
    let apply = std::rc::Rc::new(apply);
    Button::new(id)
        .small()
        .outline()
        .w_full()
        .justify_between()
        .label(label.clone())
        .icon(icon("chevron-down"))
        .dropdown_menu(move |mut menu, _, _| {
            menu = menu.scrollable(true).max_h(px(260.));
            for (i, item) in options.iter().enumerate() {
                let weak = weak.clone();
                let apply = apply.clone();
                menu = menu.item(
                    PopupMenuItem::new(item.clone())
                        .checked(item == &label)
                        .on_click(move |_, w, cx| {
                            let _ = weak.update(cx, |v, cx| {
                                apply(v, i, w, cx);
                                cx.notify();
                            });
                        }),
                );
            }
            menu
        })
        .into_any_element()
}

/// Non-shrinking vertical block for scrollable wizard content so GPUI keeps
/// every section and control at its natural height and scrolls cleanly instead of clipping.
fn vblock() -> Div {
    div().flex().flex_col().w_full().min_w_0().flex_shrink_0()
}

fn field_box(label: impl Into<SharedString>, control: impl IntoElement, p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .flex_shrink_0()
        .gap(px(5.))
        .child(caption(label, p).text_size(px(11.5)).whitespace_normal())
        .child(control)
}

fn section_header(title: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .w_full()
        .flex_shrink_0()
        .pb(px(5.))
        .border_b_1()
        .border_color(p.line.opacity(0.7))
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text)
        .whitespace_normal()
        .child(title.into())
}

fn radio_circle(selected: bool, border_color: Hsla, dot_color: Hsla) -> Div {
    // Exact integer box geometry (18 = 1 border + 4 pad + 8 dot + 4 pad + 1 border)
    // avoids fractional half-pixel rounding drift in GPUI flexbox.
    div()
        .relative()
        .size(px(18.))
        .flex_shrink_0()
        .rounded_full()
        .border_1()
        .border_color(border_color)
        .when(selected, |d| {
            d.child(
                div()
                    .absolute()
                    .top(px(4.))
                    .left(px(4.))
                    .size(px(8.))
                    .rounded_full()
                    .bg(dot_color),
            )
        })
}

impl NewDownloadView {
    pub fn new(
        media: Media,
        thumb: PathBuf,
        start_step: WizardStep,
        screen: WeakEntity<Screen>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (tx, prefs) = {
            let c = cx.global::<AppController>();
            (c.tx.clone(), c.prefs.clone())
        };
        let initial_name = filename(&media.title);
        let name = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(i18n::t("placeholder-filename"))
                .default_value(initial_name)
        });
        let focus = cx.focus_handle();
        let mut view = Self {
            media,
            thumb,
            step: start_step,
            smart_selected: true,
            playlist_mode: PlaylistMode::All,
            playlist_selected: HashSet::new(),
            playlist_thumbs: HashMap::new(),
            playlist_thumb_requested: HashSet::new(),
            format: 0,
            output: String::new(),
            sub: String::new(),
            folder: PathBuf::new(),
            organize_by_type: prefs.organize_by_type,
            name,
            error: String::new(),
            scroll: ScrollHandle::new(),
            focus,
            tx,
            screen,
        };
        view.init_from_media(&prefs, w, cx);
        view
    }

    pub fn load_media(
        &mut self,
        media: Media,
        thumb: PathBuf,
        start_step: WizardStep,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prefs = cx.global::<AppController>().prefs.clone();
        self.media = media;
        self.thumb = thumb;
        self.step = start_step;
        self.smart_selected = true;
        self.error.clear();
        self.organize_by_type = prefs.organize_by_type;
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.init_from_media(&prefs, w, cx);
        cx.notify();
    }

    fn init_from_media(&mut self, prefs: &Settings, w: &mut Window, cx: &mut Context<Self>) {
        self.folder = if prefs.folder.as_os_str().is_empty() {
            clipx_platform::directories().1
        } else {
            prefs.folder.clone()
        };
        self.smart_selected = !self.media.playlist;
        self.sub.clear();
        self.playlist_mode = if self.media.playlist {
            PlaylistMode::All
        } else {
            PlaylistMode::Single
        };
        self.playlist_selected = self
            .media
            .entries
            .iter()
            .filter(|e| !e.unavailable)
            .map(|e| e.index)
            .collect();
        self.playlist_thumbs.clear();
        self.playlist_thumb_requested.clear();
        let initial_name = filename(&self.media.title);
        self.name
            .update(cx, |s, cx| s.set_value(initial_name, w, cx));
        let audio_only = !self.media.formats.iter().any(|f| !f.audio);
        self.choose_default(audio_only, prefs);
        if self.media.playlist {
            self.request_next_thumbs(24);
        }
    }

    fn request_next_thumbs(&mut self, limit: usize) {
        let to_fetch: Vec<(usize, String)> = self
            .media
            .entries
            .iter()
            .filter(|e| {
                !e.unavailable
                    && !e.thumb.is_empty()
                    && !self.playlist_thumb_requested.contains(&e.index)
            })
            .take(limit)
            .map(|e| (e.index, e.thumb.clone()))
            .collect();
        for (index, thumb_url) in to_fetch {
            if self.playlist_thumb_requested.insert(index) {
                let _ = self.tx.try_send(Request::FetchEntryThumb {
                    url: self.media.url.clone(),
                    index,
                    thumb_url,
                });
            }
        }
    }

    fn choose_default(&mut self, audio: bool, prefs: &Settings) {
        self.format =
            clipx_downloader::media::choose_format(&self.media, prefs, audio).unwrap_or_default();
        self.default_output(prefs);
    }

    fn default_output(&mut self, prefs: &Settings) {
        if let Some(f) = self.media.formats.get(self.format) {
            self.output = clipx_downloader::media::default_output_for(f, prefs);
        }
    }

    fn close_window(&self, w: &mut Window, cx: &mut App) {
        let c = cx.global_mut::<AppController>();
        c.download_window = None;
        c.download_view = None;
        w.remove_window();
    }

    fn pick_folder(&self, w: &mut Window, cx: &mut Context<Self>) {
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
                    v.folder = path;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn effective_playlist_spec(&self) -> (bool, String, usize, usize) {
        let is_pl = self.media.playlist || is_playlist_url(&self.media.url);
        if !is_pl {
            return (false, String::new(), 0, 0);
        }
        let total = self.media.entries.len();
        match self.playlist_mode {
            PlaylistMode::Single => (false, String::new(), 0, 0),
            PlaylistMode::All => (true, String::new(), total, total),
            PlaylistMode::Selected => {
                let mut items: Vec<usize> = self
                    .playlist_selected
                    .iter()
                    .copied()
                    .filter(|idx| {
                        self.media
                            .entries
                            .iter()
                            .any(|e| e.index == *idx && !e.unavailable)
                    })
                    .collect();
                items.sort_unstable();
                let count = items.len();
                let joined = items
                    .into_iter()
                    .map(|i| i.to_string())
                    .collect::<Vec<_>>()
                    .join(",");
                (true, joined, total, count)
            }
        }
    }

    fn resolve_destination(
        &self,
        prefs: &Settings,
        kind: MediaKind,
        playlist: bool,
        name: &str,
    ) -> PathBuf {
        if !self.organize_by_type {
            return self.folder.clone();
        }
        let mut temp_prefs = prefs.clone();
        temp_prefs.organize_by_type = true;
        temp_prefs.destination_for(&self.folder, kind, playlist.then_some(name))
    }

    fn start_smart(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.media.playlist {
            // For playlists, route straight to Configure so the user sees playlist scope clearly.
            self.smart_selected = false;
            self.step = WizardStep::Configure;
            self.scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
            return;
        }
        let screen = self.screen.clone();
        let media = self.media.clone();
        let thumb = self.thumb.clone();
        let _ = screen.update(cx, |s, cx| {
            s.thumb = thumb;
            s.start_smart_from_media(media, w, cx);
        });
        self.close_window(w, cx);
    }

    fn enqueue_custom(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let name = filename(&self.name.read(cx).value());
        if name.is_empty() {
            self.error = i18n::t("placeholder-filename");
            self.step = WizardStep::Configure;
            cx.notify();
            return;
        }
        let (playlist, playlist_items, playlist_total, playlist_selected_count) =
            self.effective_playlist_spec();
        if playlist && self.playlist_mode == PlaylistMode::Selected && playlist_selected_count == 0
        {
            self.error = i18n::t("empty-playlists-title");
            self.step = WizardStep::Configure;
            cx.notify();
            return;
        }
        let Some(format) = self.media.formats.get(self.format).cloned() else {
            return;
        };
        let prefs = cx.global::<AppController>().prefs.clone();
        let meta = job_meta_from_media(&self.media, &format);
        let temp_job = Job {
            format: format.clone(),
            output: self.output.clone(),
            playlist,
            ..Default::default()
        };
        let folder = self.resolve_destination(&prefs, temp_job.media_kind(), playlist, &name);
        let _ = std::fs::create_dir_all(&folder);
        let _ = self.tx.try_send(Request::Add(Box::new(Job {
            url: self.media.url.clone(),
            name,
            folder,
            thumbnail: self.thumb.clone(),
            format,
            output: self.output.clone(),
            sub: self.sub.clone(),
            playlist,
            playlist_items,
            playlist_total,
            playlist_selected_count,
            meta,
            ..Default::default()
        })));
        let _ = self.screen.update(cx, |s, cx| {
            set(&s.url, String::new(), w, cx);
            s.page(Page::Downloads, w, cx);
        });
        self.close_window(w, cx);
    }

    fn advance(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        match self.step {
            WizardStep::Method => {
                if self.smart_selected && !self.media.playlist {
                    self.start_smart(w, cx);
                } else {
                    self.smart_selected = false;
                    self.step = WizardStep::Configure;
                    self.scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }
            }
            WizardStep::Configure => {
                let (playlist, _, _, sel_count) = self.effective_playlist_spec();
                if playlist && self.playlist_mode == PlaylistMode::Selected && sel_count == 0 {
                    self.error = i18n::t("empty-playlists-title");
                    cx.notify();
                    return;
                }
                self.error.clear();
                self.step = WizardStep::Review;
                self.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
            WizardStep::Review => self.enqueue_custom(w, cx),
        }
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        self.error.clear();
        self.step = match self.step {
            WizardStep::Method => WizardStep::Method,
            WizardStep::Configure => WizardStep::Method,
            WizardStep::Review => WizardStep::Configure,
        };
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn step_indicator(&self, p: Palette) -> Div {
        let current = self.step.index();
        let steps = [
            (0usize, i18n::t("wizard-step-method")),
            (1usize, i18n::t("wizard-step-configure")),
            (2usize, i18n::t("wizard-step-review")),
        ];
        let mut bar = row()
            .w_full()
            .flex_shrink_0()
            .px_6()
            .py(px(12.))
            .gap(px(10.))
            .items_center()
            .border_b_1()
            .border_color(p.line)
            .bg(p.rail);
        for (ix, label) in steps {
            let done = ix < current;
            let active = ix == current;
            let badge = div()
                .size(px(22.))
                .rounded_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .bg(if done {
                    p.ok.opacity(0.18)
                } else if active {
                    p.accent
                } else {
                    p.hover
                })
                .text_color(if done {
                    p.ok
                } else if active {
                    p.ink
                } else {
                    p.dim
                })
                .child(if done {
                    icon("check").size(px(12.)).into_any_element()
                } else {
                    div().child((ix + 1).to_string()).into_any_element()
                });
            bar = bar.child(
                row()
                    .gap(px(7.))
                    .items_center()
                    .flex_shrink_0()
                    .child(badge)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active || done { p.text } else { p.dim })
                            .child(label),
                    ),
            );
            if ix < 2 {
                bar = bar.child(div().flex_1().h(px(1.)).bg(if done {
                    p.ok.opacity(0.5)
                } else {
                    p.line
                }));
            }
        }
        bar
    }

    fn render_method_step(&self, p: Palette, light: bool, reduce: bool, cx: &Context<Self>) -> Div {
        let m = &self.media;
        let platform_info = detect_platform(&m.url);
        let platform_label = platform_info
            .map(|i| i.name.to_string())
            .unwrap_or_else(|| m.site.clone());
        let mut meta_parts = Vec::new();
        if !m.author.is_empty() {
            meta_parts.push(m.author.clone());
        }
        if m.duration > 0 {
            meta_parts.push(library::time(m.duration));
        }
        if m.playlist && !m.entries.is_empty() {
            meta_parts.push(i18n::t_args(
                "wizard-playlist-total-items",
                &[("count", m.entries.len().into())],
            ));
        }

        let summary_card = row()
            .w_full()
            .flex_shrink_0()
            .p_4()
            .gap_4()
            .items_center()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .bg(p.rail)
            .child(library::thumbnail(&self.thumb, 152., 86., p))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(5.))
                    .child(
                        row()
                            .gap(px(6.))
                            .items_center()
                            .when_some(platform_info, |d, info| {
                                d.child(
                                    Icon::default()
                                        .path(info.icon_path)
                                        .size(px(16.))
                                        .flex_shrink_0()
                                        .text_color(p.accent),
                                )
                            })
                            .child(
                                caption(platform_label, p)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_size(px(14.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .whitespace_normal()
                            .child(m.title.clone()),
                    )
                    .when(!meta_parts.is_empty(), |d| {
                        d.child(caption(meta_parts.join("  ·  "), p).whitespace_normal())
                    }),
            );

        let smart_disabled = m.playlist;
        let smart_active = !smart_disabled && self.smart_selected;
        let smart_card = if smart_disabled {
            row()
                .id("wiz-card-smart-disabled")
                .w_full()
                .flex_shrink_0()
                .min_h(px(68.))
                .px_4()
                .py(px(14.))
                .gap_3()
                .items_center()
                .rounded(px(10.))
                .border_1()
                .border_color(p.line)
                .bg(p.rail.opacity(0.65))
                .opacity(0.55)
                .cursor_default()
                .child(
                    div()
                        .size(px(30.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.line)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("zap").size(px(14.)).text_color(p.dim)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.dim)
                                .child(i18n::t("action-smart-download")),
                        )
                        .child(
                            caption(i18n::t("smart-playlist-disabled-desc"), p).whitespace_normal(),
                        ),
                )
                .child(
                    div()
                        .size(px(18.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("lock").size(px(14.)).text_color(p.dim)),
                )
                .into_any_element()
        } else {
            let smart_lbl = i18n::t("action-smart-download");
            let smart_title = if !reduce {
                smart_gradient_label(&smart_lbl, light, 0.0)
                    .font_weight(FontWeight::SEMIBOLD)
                    .with_animation(
                        "wiz-smart-shimmer",
                        Animation::new(Duration::from_millis(1800)).repeat(),
                        move |_, delta| smart_gradient_label(&smart_lbl, light, delta),
                    )
                    .into_any_element()
            } else {
                smart_gradient_label(&smart_lbl, light, 0.0)
                    .font_weight(FontWeight::SEMIBOLD)
                    .into_any_element()
            };
            row()
                .id("wiz-card-smart")
                .w_full()
                .flex_shrink_0()
                .min_h(px(68.))
                .px_4()
                .py(px(14.))
                .gap_3()
                .items_center()
                .rounded(px(10.))
                .border_1()
                .border_color(if smart_active {
                    smart_gradient_color(0.4, light)
                } else {
                    smart_gradient_color(0.3, light).opacity(0.45)
                })
                .bg(if smart_active {
                    smart_gradient_color(0.2, light).opacity(0.08)
                } else {
                    p.rail
                })
                .cursor_pointer()
                .hover(|d| d.bg(p.hover))
                .active(|d| d.bg(p.selected))
                .on_click(cx.listener(|v, _, _, cx| {
                    v.smart_selected = true;
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(30.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(smart_glow_zap("wiz-smart-zap", light, smart_active, reduce)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(smart_title)
                        .child(
                            caption(i18n::t("action-smart-download-desc"), p).whitespace_normal(),
                        ),
                )
                .child(radio_circle(
                    smart_active,
                    if smart_active {
                        smart_gradient_color(0.6, light)
                    } else {
                        p.dim.opacity(0.5)
                    },
                    smart_gradient_color(0.6, light),
                ))
                .into_any_element()
        };

        let custom_active = !smart_active;
        let custom_card = row()
            .id("wiz-card-custom")
            .w_full()
            .flex_shrink_0()
            .min_h(px(68.))
            .px_4()
            .py(px(14.))
            .gap_3()
            .items_center()
            .rounded(px(10.))
            .border_1()
            .border_color(if custom_active { p.accent } else { p.line })
            .bg(if custom_active { p.selected } else { p.rail })
            .cursor_pointer()
            .hover(|d| d.bg(p.hover))
            .on_click(cx.listener(|v, _, _, cx| {
                v.smart_selected = false;
                cx.notify();
            }))
            .child(
                div()
                    .size(px(30.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        icon("sliders-horizontal")
                            .size(px(14.))
                            .text_color(if custom_active { p.accent } else { p.dim }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(i18n::t("action-custom-download")),
                    )
                    .child(caption(i18n::t("action-custom-download-desc"), p).whitespace_normal()),
            )
            .child(radio_circle(
                custom_active,
                if custom_active {
                    p.accent
                } else {
                    p.dim.opacity(0.5)
                },
                p.accent,
            ));

        vblock().gap_4().child(summary_card).child(
            vblock()
                .gap(px(10.))
                .child(caption(i18n::t("panel-choose-mode"), p))
                .child(smart_card)
                .child(custom_card),
        )
    }

    fn render_configure_step(&self, p: Palette, cx: &Context<Self>) -> Div {
        let m = &self.media;
        let f = &m.formats[self.format];
        let mut body = vblock().gap_5();

        // 1. Playlist content (only for playlist URLs)
        if m.playlist || is_playlist_url(&m.url) {
            let pure_playlist = m.url.to_ascii_lowercase().contains("/playlist");
            let mut mode_opts: Vec<(PlaylistMode, &'static str)> = Vec::new();
            if !pure_playlist {
                mode_opts.push((PlaylistMode::Single, "playlist-mode-single"));
            }
            mode_opts.push((PlaylistMode::All, "playlist-mode-all"));
            if !m.entries.is_empty() {
                mode_opts.push((PlaylistMode::Selected, "playlist-mode-select"));
            }
            let mut sec =
                vblock()
                    .gap(px(10.))
                    .child(section_header(i18n::t("wizard-section-playlist"), p))
                    .child(row().w_full().flex_shrink_0().gap_2().children(
                        mode_opts.into_iter().map(|(mode, key)| {
                            let active = self.playlist_mode == mode;
                            row()
                                .id(SharedString::from(format!("wiz-pl-mode-{mode:?}")))
                                .flex_1()
                                .min_w_0()
                                .h(px(32.))
                                .px(px(8.))
                                .justify_center()
                                .rounded(px(6.))
                                .cursor_pointer()
                                .border_1()
                                .border_color(if active { p.accent } else { p.line })
                                .bg(if active { p.selected } else { p.rail })
                                .text_size(px(12.))
                                .text_color(if active { p.text } else { p.dim })
                                .hover(|d| d.text_color(p.text))
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    v.playlist_mode = mode;
                                    if mode == PlaylistMode::Selected {
                                        v.request_next_thumbs(16);
                                    }
                                    cx.notify();
                                }))
                                .child(div().truncate().child(i18n::t(key)))
                        }),
                    ));
            if self.playlist_mode == PlaylistMode::Selected && !m.entries.is_empty() {
                let all_avail: Vec<usize> = m
                    .entries
                    .iter()
                    .filter(|e| !e.unavailable)
                    .map(|e| e.index)
                    .collect();
                let count_text = i18n::t_args(
                    "playlist-selected-count",
                    &[
                        ("selected", self.playlist_selected.len().into()),
                        ("total", m.entries.len().into()),
                    ],
                );
                sec = sec
                    .child(
                        row()
                            .justify_between()
                            .items_center()
                            .child(caption(count_text, p))
                            .child(
                                row()
                                    .gap_3()
                                    .child(
                                        div()
                                            .id("wiz-pl-all")
                                            .cursor_pointer()
                                            .text_size(px(11.5))
                                            .text_color(p.accent)
                                            .on_click(cx.listener(move |v, _, _, cx| {
                                                v.playlist_selected =
                                                    all_avail.iter().copied().collect();
                                                cx.notify();
                                            }))
                                            .child(i18n::t("playlist-select-all")),
                                    )
                                    .child(
                                        div()
                                            .id("wiz-pl-none")
                                            .cursor_pointer()
                                            .text_size(px(11.5))
                                            .text_color(p.dim)
                                            .on_click(cx.listener(|v, _, _, cx| {
                                                v.playlist_selected.clear();
                                                cx.notify();
                                            }))
                                            .child(i18n::t("playlist-deselect-all")),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex_shrink_0()
                            .max_h(px(220.))
                            .overflow_hidden()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(p.line)
                            .bg(p.rail)
                            .child(
                                div()
                                    .id("wiz-pl-scroll")
                                    .flex()
                                    .flex_col()
                                    .w_full()
                                    .max_h(px(220.))
                                    .overflow_y_scrollbar()
                                    .children(m.entries.iter().map(|entry| {
                                        let idx = entry.index;
                                        let unavail = entry.unavailable;
                                        let checked =
                                            !unavail && self.playlist_selected.contains(&idx);
                                        let thumb_el = if let Some(tp) =
                                            self.playlist_thumbs.get(&idx)
                                        {
                                            div()
                                                .w(px(52.))
                                                .h(px(30.))
                                                .flex_shrink_0()
                                                .rounded(px(4.))
                                                .overflow_hidden()
                                                .bg(p.hover)
                                                .child(
                                                    img(tp.clone())
                                                        .size_full()
                                                        .rounded(px(4.))
                                                        .object_fit(ObjectFit::Cover),
                                                )
                                                .into_any_element()
                                        } else {
                                            div()
                                                .w(px(52.))
                                                .h(px(30.))
                                                .flex_shrink_0()
                                                .rounded(px(4.))
                                                .bg(p.hover)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    icon(if unavail { "eye-off" } else { "film" })
                                                        .xsmall()
                                                        .text_color(p.dim),
                                                )
                                                .into_any_element()
                                        };
                                        row()
                                            .id(SharedString::from(format!("wiz-pl-item-{idx}")))
                                            .w_full()
                                            .flex_shrink_0()
                                            .min_h(px(46.))
                                            .px_3()
                                            .py(px(6.))
                                            .gap_3()
                                            .items_center()
                                            .border_b_1()
                                            .border_color(p.line.opacity(0.45))
                                            .when(!unavail, |d| {
                                                d.cursor_pointer()
                                                    .hover(|d| d.bg(p.hover))
                                                    .on_click(cx.listener(move |v, _, _, cx| {
                                                        if !v.playlist_selected.remove(&idx) {
                                                            v.playlist_selected.insert(idx);
                                                        }
                                                        cx.notify();
                                                    }))
                                            })
                                            .when(unavail, |d| d.opacity(0.55))
                                            .child(
                                                div()
                                                    .size(px(16.))
                                                    .flex_shrink_0()
                                                    .rounded(px(4.))
                                                    .border_1()
                                                    .border_color(if checked {
                                                        p.accent
                                                    } else {
                                                        p.dim
                                                    })
                                                    .bg(if checked {
                                                        p.accent
                                                    } else {
                                                        gpui::transparent_black()
                                                    })
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .when(checked, |d| {
                                                        d.child(
                                                            icon("check")
                                                                .size(px(11.))
                                                                .text_color(p.ink),
                                                        )
                                                    })
                                                    .when(unavail, |d| {
                                                        d.child(
                                                            icon("ban")
                                                                .size(px(10.))
                                                                .text_color(p.dim),
                                                        )
                                                    }),
                                            )
                                            .child(thumb_el)
                                            .child(caption(format!("{idx:02}"), p).flex_shrink_0())
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(
                                                        div()
                                                            .truncate()
                                                            .text_size(px(12.5))
                                                            .text_color(if unavail {
                                                                p.dim
                                                            } else {
                                                                p.text
                                                            })
                                                            .child(entry.title.clone()),
                                                    )
                                                    .when(unavail, |d| {
                                                        d.child(
                                                            caption(
                                                                i18n::t("playlist-unavailable"),
                                                                p,
                                                            )
                                                            .text_size(px(10.5))
                                                            .text_color(p.bad),
                                                        )
                                                    }),
                                            )
                                            .when(entry.duration > 0 && !unavail, |d| {
                                                d.child(
                                                    caption(library::time(entry.duration), p)
                                                        .flex_shrink_0(),
                                                )
                                            })
                                    })),
                            ),
                    );
            }
            body = body.child(sec);
        }

        // 2. Format and quality (2-column responsive layout)
        let mut kinds = row().gap_2();
        for (audio, key) in [(false, "nav-video"), (true, "nav-audio")] {
            if m.formats.iter().any(|a| a.audio == audio) {
                let active = f.audio == audio;
                kinds = kinds.child(
                    row()
                        .id(SharedString::from(format!("wiz-kind-{audio}")))
                        .flex_1()
                        .h(px(32.))
                        .justify_center()
                        .gap(px(6.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(if active { p.accent } else { p.line })
                        .bg(if active { p.selected } else { p.rail })
                        .text_size(px(12.5))
                        .text_color(if active { p.text } else { p.dim })
                        .cursor_pointer()
                        .hover(|d| d.text_color(p.text))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            let prefs = cx.global::<AppController>().prefs.clone();
                            v.choose_default(audio, &prefs);
                            cx.notify();
                        }))
                        .child(icon(if audio { "music" } else { "video" }).size(px(14.)))
                        .child(i18n::t(key)),
                );
            }
        }
        let ids: Vec<_> = m
            .formats
            .iter()
            .enumerate()
            .filter_map(|(i, a)| (a.audio == f.audio).then_some(i))
            .collect();
        let labels: Vec<_> = ids
            .iter()
            .map(|&i| {
                let a = &m.formats[i];
                format!("{} · {}", a.quality, a.ext.to_uppercase())
            })
            .collect();
        let source_label = ids
            .iter()
            .position(|i| *i == self.format)
            .and_then(|pos| labels.get(pos))
            .cloned()
            .unwrap_or_default();
        let options = clipx_downloader::media::output_options(f);
        let mut format_sec = vblock()
            .gap(px(10.))
            .child(section_header(i18n::t("wizard-section-format"), p))
            .child(kinds.flex_shrink_0())
            .child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .gap_3()
                    .child(field_box(
                        i18n::t("panel-source"),
                        wizard_dropdown(
                            "wiz-source",
                            source_label,
                            labels,
                            cx,
                            move |v, i, _, cx| {
                                let prefs = cx.global::<AppController>().prefs.clone();
                                v.format = ids[i];
                                v.default_output(&prefs);
                            },
                        ),
                        p,
                    ))
                    .child(field_box(
                        i18n::t("panel-output"),
                        wizard_dropdown(
                            "wiz-output",
                            self.output.to_uppercase(),
                            options.iter().map(|o| o.to_uppercase()).collect(),
                            cx,
                            move |v, i, _, _| v.output = options[i].clone(),
                        ),
                        p,
                    )),
            );
        if !m.subs.is_empty() && !f.audio {
            let off_lbl = i18n::t("panel-off");
            let mut subs = vec![off_lbl.clone()];
            subs.extend(m.subs.clone());
            format_sec = format_sec.child(field_box(
                i18n::t("panel-subtitles"),
                wizard_dropdown(
                    "wiz-subs",
                    if self.sub.is_empty() {
                        off_lbl
                    } else {
                        self.sub.clone()
                    },
                    subs.clone(),
                    cx,
                    move |v, i, _, _| {
                        v.sub = if i == 0 {
                            String::new()
                        } else {
                            subs[i].clone()
                        }
                    },
                ),
                p,
            ));
        }
        body = body.child(format_sec);

        // 3. File and destination
        let file_sec = vblock()
            .gap(px(10.))
            .child(section_header(i18n::t("wizard-section-file"), p))
            .child(field_box(
                i18n::t("panel-filename"),
                div()
                    .w_full()
                    .min_h(px(32.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.rail)
                    .child(clipboard::input(
                        &self.name,
                        Input::new(&self.name)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false),
                    )),
                p,
            ))
            .child(field_box(
                i18n::t("wizard-review-folder"),
                row()
                    .w_full()
                    .min_h(px(32.))
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h(px(32.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(p.line)
                            .bg(p.rail)
                            .flex()
                            .items_center()
                            .child(caption(self.folder.display().to_string(), p)),
                    )
                    .child(
                        Button::new("wiz-pick-folder")
                            .small()
                            .outline()
                            .h(px(32.))
                            .flex_shrink_0()
                            .icon(icon("folder-open").small())
                            .tooltip(i18n::t("tip-choose-folder"))
                            .on_click(cx.listener(|v, _, w, cx| v.pick_folder(w, cx))),
                    ),
                p,
            ))
            .child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .gap_3()
                    .justify_between()
                    .items_center()
                    .pt_1()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(p.text)
                                    .whitespace_normal()
                                    .child(i18n::t("pref-organize-by-type")),
                            )
                            .child(
                                caption(i18n::t("pref-organize-by-type-info"), p)
                                    .text_size(px(11.))
                                    .whitespace_normal(),
                            ),
                    )
                    .child(
                        Switch::new("wiz-organize")
                            .flex_shrink_0()
                            .checked(self.organize_by_type)
                            .on_click(cx.listener(|v, checked: &bool, _, cx| {
                                v.organize_by_type = *checked;
                                cx.notify();
                            })),
                    ),
            );
        body = body.child(file_sec);
        body
    }

    fn render_review_step(&self, p: Palette, cx: &App) -> Div {
        let f = &self.media.formats[self.format];
        let (playlist, _, total, sel_count) = self.effective_playlist_spec();
        let prefs = cx.global::<AppController>().prefs.clone();
        let name = filename(&self.name.read(cx).value());
        let temp_job = Job {
            format: f.clone(),
            output: self.output.clone(),
            playlist,
            ..Default::default()
        };
        let dest = self.resolve_destination(&prefs, temp_job.media_kind(), playlist, &name);
        let media_type = if playlist {
            i18n::t("wizard-media-type-playlist")
        } else if f.audio {
            i18n::t("wizard-media-type-audio")
        } else {
            i18n::t("wizard-media-type-video")
        };
        let review_row = |label: String, value: String| {
            row()
                .w_full()
                .flex_shrink_0()
                .py(px(8.))
                .justify_between()
                .gap_4()
                .border_b_1()
                .border_color(p.line.opacity(0.6))
                .child(caption(label, p).flex_shrink_0())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_right()
                        .font_family(META_FONT)
                        .text_size(px(12.5))
                        .text_color(p.text)
                        .whitespace_normal()
                        .child(value),
                )
        };
        let mut card = vblock()
            .p_4()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .bg(p.rail)
            .child(review_row(i18n::t("wizard-review-type"), media_type))
            .child(review_row(
                i18n::t("wizard-review-output"),
                self.output.to_uppercase(),
            ))
            .child(review_row(
                i18n::t("wizard-review-quality"),
                f.quality.clone(),
            ));
        if playlist {
            card = card.child(review_row(
                i18n::t("wizard-review-items"),
                if total > 0 {
                    format!("{sel_count}/{total}")
                } else {
                    sel_count.to_string()
                },
            ));
        }
        card = card.child(review_row(
            i18n::t("wizard-review-folder"),
            dest.display().to_string(),
        ));
        if let Some(bytes) = f.bytes {
            card = card.child(review_row(
                i18n::t("wizard-review-size"),
                format!("≈ {}", i18n::fmt_bytes(bytes)),
            ));
        }
        vblock()
            .gap_4()
            .child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .gap_3()
                    .items_center()
                    .child(library::thumbnail(&self.thumb, 108., 60., p))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(14.))
                                    .truncate()
                                    .child(name),
                            )
                            .child(caption(self.media.title.clone(), p)),
                    ),
            )
            .child(card)
    }
}

impl Render for NewDownloadView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_app(cx);
        let light = !Theme::global(cx).is_dark();
        let reduce = cx.global::<AppController>().prefs.reduce;
        let maximized = w.is_maximized() || w.is_fullscreen();
        let radii = if maximized {
            Corners::default()
        } else {
            gpui_component::window_corner_radii(w, cx)
        };
        let step_body = match self.step {
            WizardStep::Method => self.render_method_step(p, light, reduce, cx),
            WizardStep::Configure => self.render_configure_step(p, cx),
            WizardStep::Review => self.render_review_step(p, cx),
        };
        let step_body = if !reduce {
            step_body
                .with_animation(
                    ("wiz-step", self.step.index()),
                    Animation::new(Duration::from_millis(160)).with_easing(gpui::ease_out_quint()),
                    |el, t| el.opacity(0.6 + 0.4 * t).mt(px(6. * (1.0 - t))),
                )
                .into_any_element()
        } else {
            step_body.into_any_element()
        };
        let primary_label = match self.step {
            WizardStep::Method if self.smart_selected && !self.media.playlist => {
                i18n::t("action-download")
            }
            WizardStep::Review => i18n::t("action-download"),
            _ => i18n::t("wizard-continue"),
        };
        let primary_icon = if matches!(self.step, WizardStep::Review)
            || (self.step == WizardStep::Method && self.smart_selected && !self.media.playlist)
        {
            "download"
        } else {
            "arrow-right"
        };
        let scroll = self.scroll.clone();
        let name_focused = self.name.read(cx).focus_handle(cx).is_focused(w);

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
            .track_focus(&self.focus)
            .on_key_down(cx.listener(move |v, ev: &KeyDownEvent, w, cx| {
                match ev.keystroke.key.as_str() {
                    "escape" => v.close_window(w, cx),
                    "enter" if !name_focused => v.advance(w, cx),
                    _ => {}
                }
            }))
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .child(minimal_title_with_close(w, p, radii, |w, cx| {
                        let c = cx.global_mut::<AppController>();
                        c.download_window = None;
                        c.download_view = None;
                        w.remove_window();
                    })),
            )
            .child(self.step_indicator(p))
            .when(!self.error.is_empty(), |d| {
                d.child(
                    row()
                        .w_full()
                        .flex_shrink_0()
                        .px_6()
                        .py(px(8.))
                        .bg(p.bad.opacity(0.12))
                        .text_size(px(12.))
                        .text_color(p.bad)
                        .whitespace_normal()
                        .child(self.error.clone()),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .relative()
                    .child(
                        div()
                            .id("wiz-scroll")
                            .flex()
                            .flex_col()
                            .size_full()
                            .p_6()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .child(step_body),
                    )
                    .child(gpui_component::scroll::Scrollbar::vertical(&scroll)),
            )
            .child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .px_6()
                    .py_3()
                    .border_t_1()
                    .border_color(p.line)
                    .bg(p.rail)
                    .justify_between()
                    .child(
                        Button::new("wiz-cancel")
                            .ghost()
                            .label(i18n::t("action-cancel"))
                            .on_click(cx.listener(|v, _, w, cx| v.close_window(w, cx))),
                    )
                    .child(
                        row()
                            .gap_2()
                            .when(self.step != WizardStep::Method, |d| {
                                d.child(
                                    Button::new("wiz-back")
                                        .outline()
                                        .label(i18n::t("wizard-back"))
                                        .on_click(cx.listener(|v, _, _, cx| v.go_back(cx))),
                                )
                            })
                            .child(
                                primary("wiz-next", primary_label, primary_icon, p)
                                    .on_click(cx.listener(|v, _, w, cx| v.advance(w, cx))),
                            ),
                    ),
            )
    }
}

pub(crate) fn open_download_window(
    media: Media,
    thumb: PathBuf,
    start_step: WizardStep,
    cx: &mut App,
) {
    let existing = {
        let c = cx.global::<AppController>();
        (c.download_window, c.download_view.clone())
    };
    if let (Some(handle), Some(view_weak)) = existing
        && handle
            .update(cx, |_, w, cx| {
                #[cfg(not(target_os = "linux"))]
                cx.activate(true);
                w.activate_window();
                let _ = view_weak.update(cx, |v, cx| {
                    v.load_media(media.clone(), thumb.clone(), start_step, w, cx);
                });
            })
            .is_ok()
    {
        return;
    }
    let Some(screen_weak) = cx.global::<AppController>().screen.clone() else {
        return;
    };
    let bounds = Bounds::centered(None, size(px(660.), px(580.)), cx);
    let options = WindowOptions {
        app_id: Some("clipx".into()),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(560.), px(460.))),
        window_decorations: Some(WindowDecorations::Client),
        window_background: WindowBackgroundAppearance::Transparent,
        ..TitleBar::window_options()
    };
    let task = cx.open_window(options, move |w, cx| {
        w.set_window_title(&i18n::t("action-new-download"));
        w.on_window_should_close(cx, |w, cx| {
            let c = cx.global_mut::<AppController>();
            c.download_window = None;
            c.download_view = None;
            w.remove_window();
            false
        });
        let view =
            cx.new(|cx| NewDownloadView::new(media, thumb, start_step, screen_weak.clone(), w, cx));
        cx.global_mut::<AppController>().download_view = Some(view.downgrade());
        cx.new(|cx| Root::new(view, w, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok(handle) = task.await {
            cx.update(|cx| {
                cx.global_mut::<AppController>().download_window = Some(handle);
                #[cfg(not(target_os = "linux"))]
                cx.activate(true);
            });
        }
    })
    .detach();
}

pub(crate) fn update_thumbnail(url: &str, path: &std::path::Path, cx: &mut App) {
    let existing = {
        let c = cx.global::<AppController>();
        (c.download_window, c.download_view.clone())
    };
    if let (Some(handle), Some(view_weak)) = existing {
        let _ = handle.update(cx, |_, _, cx| {
            let _ = view_weak.update(cx, |v, cx| {
                if v.media.url == url {
                    v.thumb = path.to_path_buf();
                    cx.notify();
                }
            });
        });
    }
}

pub(crate) fn update_entry_thumbnail(
    url: &str,
    index: usize,
    path: &std::path::Path,
    cx: &mut App,
) {
    let existing = {
        let c = cx.global::<AppController>();
        (c.download_window, c.download_view.clone())
    };
    if let (Some(handle), Some(view_weak)) = existing {
        let _ = handle.update(cx, |_, _, cx| {
            let _ = view_weak.update(cx, |v, cx| {
                if v.media.url == url && !path.as_os_str().is_empty() {
                    v.playlist_thumbs.insert(index, path.to_path_buf());
                    v.request_next_thumbs(4);
                    cx.notify();
                }
            });
        });
    }
}
