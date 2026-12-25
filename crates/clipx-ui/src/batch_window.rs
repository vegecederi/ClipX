//! Independent 3-step Batch Download wizard window (`Links` -> `Configure` -> `Review`).
//! Reuses ClipX's existing metadata extraction, Download Scheduler, playlist entry
//! thumbnails, and design tokens without adding a sidebar tab or separate scheduler.
use super::*;
use clipx_core::batch::{
    BatchDownloadConfig, BatchMediaType, BatchUrlReport, MAX_BATCH_URLS,
    duplicate_playlist_entry_indices, normalize_batch_url_key, parse_batch_urls,
};
use gpui_base::input::{Editor as BaseEditor, EditorLineNumberRenderer, InputEditorStyle};
use gpui_component::{
    Selectable,
    input::{
        EditorState, FoldRange, GutterColumn, HighlightStyleResolver, InputEdit, InputHighlighter,
        LineDecoration, LineDecorationCollection, LineDecorationProvider, Rope,
    },
    switch::Switch,
};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    path::Path,
    rc::Rc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BatchStep {
    Links,
    Configure,
    Review,
}

impl BatchStep {
    fn index(self) -> usize {
        match self {
            Self::Links => 0,
            Self::Configure => 1,
            Self::Review => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ConfigMode {
    Global,
    Individual,
}

#[derive(Clone, Debug)]
pub(crate) enum ItemStatus {
    Loading,
    Ready,
    Failed(String),
}

#[derive(Clone, Debug)]
pub(crate) struct BatchItem {
    pub url: String,
    pub status: ItemStatus,
    pub media: Option<Media>,
    pub thumb: PathBuf,
    pub override_cfg: Option<BatchDownloadConfig>,
    pub playlist_mode: PlaylistMode,
    pub playlist_selected: HashSet<usize>,
    pub playlist_thumbs: HashMap<usize, PathBuf>,
    pub playlist_thumb_requested: HashSet<usize>,
}

impl BatchItem {
    fn new(url: String) -> Self {
        Self {
            url,
            status: ItemStatus::Loading,
            media: None,
            thumb: PathBuf::new(),
            override_cfg: None,
            playlist_mode: PlaylistMode::All,
            playlist_selected: HashSet::new(),
            playlist_thumbs: HashMap::new(),
            playlist_thumb_requested: HashSet::new(),
        }
    }

    fn effective_config<'a>(&'a self, global: &'a BatchDownloadConfig) -> &'a BatchDownloadConfig {
        self.override_cfg.as_ref().unwrap_or(global)
    }

    fn is_playlist(&self) -> bool {
        self.media
            .as_ref()
            .is_some_and(|m| m.playlist || is_playlist_url(&m.url))
            || is_playlist_url(&self.url)
    }

    fn is_eligible(&self) -> bool {
        let Some(ref m) = self.media else {
            return false;
        };
        if !matches!(self.status, ItemStatus::Ready) {
            return false;
        }
        if self.is_playlist() && self.playlist_mode == PlaylistMode::Selected {
            return !self.playlist_selected.is_empty();
        }
        let _ = m;
        true
    }
}

/// Theme colors shared between the Batch URL highlighter and gutter icon provider.
#[derive(Clone, Copy)]
struct BatchUrlThemeColors {
    accent: Hsla,
    bad: Hsla,
    dim: Hsla,
}

/// Suppresses all line numbers and reserves zero width so only the inline
/// platform logo appears next to each valid URL with an 8 px gap.
struct NoLineNumbers {
    icons: Rc<RefCell<Vec<Option<SharedString>>>>,
}

impl EditorLineNumberRenderer for NoLineNumbers {
    fn measure_line_numbers(
        &self,
        _digit_count: usize,
        _body_style: &TextStyle,
        _window: &Window,
    ) -> (Pixels, Pixels) {
        let has_icons = self.icons.borrow().iter().any(|x| x.is_some());
        (px(0.), if has_icons { px(8.) } else { px(0.) })
    }

    fn shape_line_number(
        &self,
        _number: usize,
        _is_active: bool,
        body_style: &TextStyle,
        window: &Window,
        _cx: &App,
    ) -> ShapedLine {
        window.text_system().shape_line(
            SharedString::default(),
            body_style.font_size.to_pixels(window.rem_size()),
            &[],
            None,
        )
    }
}

/// Supplies per-line platform logos (or generic `icons/link.svg`) directly to the left
/// of valid HTTP(S) URLs without line numbers, gutter chrome, or extra backgrounds.
struct BatchUrlLineDecorations {
    icons: Rc<RefCell<Vec<Option<SharedString>>>>,
    colors: Rc<Cell<BatchUrlThemeColors>>,
}

impl LineDecorationProvider for BatchUrlLineDecorations {
    fn has_gutter_icons(&self) -> bool {
        self.icons.borrow().iter().any(|x| x.is_some())
    }

    fn line_decorations(&self, rows: Range<usize>, _cx: &App) -> Vec<LineDecoration> {
        let icons = self.icons.borrow();
        let c = self.colors.get();
        let mut out = Vec::new();
        for row in rows {
            if let Some(Some(path)) = icons.get(row) {
                let tint = if path.as_ref() == "icons/link.svg" {
                    c.dim
                } else {
                    c.accent
                };
                out.push(LineDecoration::new(row).with_gutter_icon(path.clone(), tint));
            }
        }
        out
    }
}

/// Highlights and underlines valid URL spans directly inside the multiline Editor.
/// Invalid non-empty lines never receive link highlighting or underlining.
struct BatchUrlHighlighter {
    spans: Vec<(Range<usize>, bool)>, // (byte range, is_valid)
    colors: Rc<Cell<BatchUrlThemeColors>>,
}

impl BatchUrlHighlighter {
    fn new(colors: Rc<Cell<BatchUrlThemeColors>>) -> Self {
        Self {
            spans: Vec::new(),
            colors,
        }
    }

    fn recompute(&mut self, text: &str) {
        self.spans.clear();
        let mut offset = 0usize;
        for chunk in text.split_inclusive('\n') {
            let line = chunk.trim_end_matches(['\n', '\r']);
            let lead = line.len() - line.trim_start().len();
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                let start = offset + lead;
                let end = start + trimmed.len();
                let is_valid = normalize_batch_url_key(trimmed).is_some();
                self.spans.push((start..end, is_valid));
            }
            offset += chunk.len();
        }
    }
}

impl InputHighlighter for BatchUrlHighlighter {
    fn language(&self) -> SharedString {
        "clipx-urls".into()
    }

    fn update(
        &mut self,
        _edit: Option<InputEdit>,
        text: &Rope,
        _folding: bool,
        _window: &mut Window,
        _cx: &mut Context<EditorState>,
    ) {
        self.recompute(&text.to_string());
    }

    fn styles(
        &self,
        range: &Range<usize>,
        _resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let colors = self.colors.get();
        let mut out = Vec::new();
        let mut cursor = range.start;
        for (span, is_valid) in &self.spans {
            if span.end <= range.start {
                continue;
            }
            if span.start >= range.end {
                break;
            }
            let s = span.start.max(range.start);
            let e = span.end.min(range.end);
            if s > cursor {
                out.push((cursor..s, HighlightStyle::default()));
            }
            let style = if *is_valid {
                HighlightStyle {
                    color: Some(colors.accent),
                    underline: Some(UnderlineStyle {
                        thickness: px(1.),
                        color: Some(colors.accent.opacity(0.75)),
                        wavy: false,
                    }),
                    ..HighlightStyle::default()
                }
            } else {
                HighlightStyle {
                    color: Some(colors.bad),
                    ..HighlightStyle::default()
                }
            };
            out.push((s..e, style));
            cursor = e;
        }
        if cursor < range.end {
            out.push((cursor..range.end, HighlightStyle::default()));
        }
        out
    }

    fn fold_ranges(&self, _text: &Rope) -> Vec<FoldRange> {
        Vec::new()
    }
}

fn compute_line_icons(text: &str) -> Vec<Option<SharedString>> {
    text.split('\n')
        .map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() || normalize_batch_url_key(trimmed).is_none() {
                return None;
            }
            let path = detect_platform(trimmed)
                .map(|info| info.icon_path)
                .unwrap_or("icons/link.svg");
            Some(SharedString::from(path))
        })
        .collect()
}

pub(crate) struct BatchDownloadView {
    pub batch_id: String,
    step: BatchStep,
    config_mode: ConfigMode,
    links_input: Entity<EditorState>,
    url_icons: Rc<RefCell<Vec<Option<SharedString>>>>,
    url_colors: Rc<Cell<BatchUrlThemeColors>>,
    _url_line_decs: LineDecorationCollection,
    url_report: BatchUrlReport,
    items: Vec<BatchItem>,
    selected_idx: Option<usize>,
    global_cfg: BatchDownloadConfig,
    inspecting: bool,
    submitted: bool,
    scroll: ScrollHandle,
    focus: FocusHandle,
    tx: async_channel::Sender<Request>,
    screen: WeakEntity<Screen>,
}

fn batch_editor_style(p: Palette) -> InputEditorStyle {
    InputEditorStyle {
        foreground: p.text,
        muted_foreground: p.placeholder,
        background: p.input_bg,
        border: gpui::transparent_black(),
        selection: p.accent.opacity(0.28),
        caret: p.accent,
        editor_active_line: None,
        editor_gutter_background: Some(p.input_bg),
        ..Default::default()
    }
}

fn new_batch_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("batch-{nanos}")
}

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

fn batch_dropdown(
    id: impl Into<SharedString>,
    label: String,
    options: Vec<String>,
    cx: &Context<BatchDownloadView>,
    apply: impl Fn(&mut BatchDownloadView, usize, &mut Window, &mut Context<BatchDownloadView>)
    + 'static,
) -> AnyElement {
    let weak = cx.weak_entity();
    let apply = std::rc::Rc::new(apply);
    Button::new(id.into())
        .small()
        .outline()
        .w_full()
        .justify_between()
        .label(label.clone())
        .icon(icon("chevron-down"))
        .dropdown_menu(move |mut menu, _, _| {
            menu = menu.scrollable(true).max_h(px(240.));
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

fn priority_label(prio: DownloadPriority) -> String {
    match prio {
        DownloadPriority::High => i18n::t("priority-high"),
        DownloadPriority::Normal => i18n::t("priority-normal"),
        DownloadPriority::Low => i18n::t("priority-low"),
    }
}

impl BatchDownloadView {
    pub fn new(screen: WeakEntity<Screen>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (tx, prefs) = {
            let c = cx.global::<AppController>();
            (c.tx.clone(), c.prefs.clone())
        };
        let p = Palette::for_app(cx);
        let url_icons: Rc<RefCell<Vec<Option<SharedString>>>> = Rc::new(RefCell::new(Vec::new()));
        let url_colors = Rc::new(Cell::new(BatchUrlThemeColors {
            accent: p.accent,
            bad: p.bad,
            dim: p.dim,
        }));
        let hl_colors = url_colors.clone();
        let dec_icons = url_icons.clone();
        let dec_colors = url_colors.clone();
        let links_input = cx.new(|cx| {
            let mut state = EditorState::new(w, cx)
                .line_number(true)
                .gutter_order([GutterColumn::Icons])
                .placeholder(i18n::t("batch-links-placeholder"));
            state.set_editor_style(batch_editor_style(p));
            state
        });
        let url_line_decs = links_input.update(cx, |editor, cx| {
            editor.set_highlighter_factory(
                Rc::new(move |_| Some(Box::new(BatchUrlHighlighter::new(hl_colors.clone())))),
                cx,
            );
            editor.set_highlighter("clipx-urls", cx);
            editor.create_line_decorations_collection(
                Rc::new(BatchUrlLineDecorations {
                    icons: dec_icons,
                    colors: dec_colors,
                }),
                cx,
            )
        });
        cx.subscribe(&links_input, |v, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let text = v.links_input.read(cx).value().to_string();
                *v.url_icons.borrow_mut() = compute_line_icons(&text);
                v.url_report = parse_batch_urls(&text);
                cx.notify();
            }
        })
        .detach();

        Self {
            batch_id: new_batch_id(),
            step: BatchStep::Links,
            config_mode: ConfigMode::Global,
            links_input,
            url_icons,
            url_colors,
            _url_line_decs: url_line_decs,
            url_report: BatchUrlReport::default(),
            items: Vec::new(),
            selected_idx: None,
            global_cfg: BatchDownloadConfig::from_settings(&prefs),
            inspecting: false,
            submitted: false,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            tx,
            screen,
        }
    }

    fn paste_from_clipboard(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let existing = self.links_input.read(cx).value().to_string();
        let weak = cx.weak_entity();
        let handle = w.window_handle();
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let _ = tx.send_blocking(clipx_platform::read_clipboard_text(|| false));
        });
        cx.spawn(async move |_, cx| {
            let Ok(raw) = rx.recv().await else {
                return;
            };
            let clip = raw.trim().to_owned();
            if clip.is_empty() {
                return;
            }
            let combined = if existing.trim().is_empty() {
                clip
            } else {
                format!("{}\n{clip}", existing.trim_end())
            };
            let _ = handle.update(cx, |_, w, cx| {
                let _ = weak.update(cx, |v, cx| {
                    v.links_input.update(cx, |input, cx| {
                        input.set_value(combined.clone(), w, cx);
                    });
                    *v.url_icons.borrow_mut() = compute_line_icons(&combined);
                    v.url_report = parse_batch_urls(&combined);
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn clear_links(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.links_input.update(cx, |input, cx| {
            input.set_value(String::new(), w, cx);
        });
        self.url_icons.borrow_mut().clear();
        self.url_report = BatchUrlReport::default();
        cx.notify();
    }

    fn start_inspection_if_needed(&mut self, cx: &mut Context<Self>) {
        let existing_keys: HashMap<String, BatchItem> = self
            .items
            .drain(..)
            .filter_map(|it| normalize_batch_url_key(&it.url).map(|k| (k, it)))
            .collect();
        let mut to_fetch = Vec::new();
        for url in &self.url_report.valid_urls {
            let key = normalize_batch_url_key(url).unwrap_or_default();
            if let Some(prev) = existing_keys.get(&key) {
                self.items.push(prev.clone());
            } else {
                self.items.push(BatchItem::new(url.clone()));
                to_fetch.push(url.clone());
            }
        }
        if self.selected_idx.is_none_or(|i| i >= self.items.len()) {
            self.selected_idx = (!self.items.is_empty()).then_some(0);
        }
        if !to_fetch.is_empty() {
            self.inspecting = true;
            let _ = self.tx.try_send(Request::InspectBatch {
                batch_id: self.batch_id.clone(),
                urls: to_fetch,
            });
        }
        cx.notify();
    }

    fn cancel_inspection(&mut self, cx: &mut Context<Self>) {
        if self.inspecting {
            self.inspecting = false;
            let _ = self
                .tx
                .try_send(Request::CancelBatchInspect(self.batch_id.clone()));
            for it in &mut self.items {
                if matches!(it.status, ItemStatus::Loading) {
                    it.status = ItemStatus::Failed(i18n::t("batch-item-failed"));
                }
            }
            cx.notify();
        }
    }

    fn retry_item(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(it) = self.items.get_mut(idx) else {
            return;
        };
        let url = it.url.clone();
        it.status = ItemStatus::Loading;
        self.inspecting = true;
        let _ = self.tx.try_send(Request::InspectBatch {
            batch_id: self.batch_id.clone(),
            urls: vec![url],
        });
        cx.notify();
    }

    fn remove_item(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx >= self.items.len() {
            return;
        }
        self.items.remove(idx);
        if self.items.is_empty() {
            self.selected_idx = None;
        } else if self.selected_idx.is_some_and(|s| s >= self.items.len()) {
            self.selected_idx = Some(self.items.len() - 1);
        }
        cx.notify();
    }

    fn request_playlist_thumbs(&mut self, idx: usize) {
        let Some(item) = self.items.get_mut(idx) else {
            return;
        };
        let Some(ref media) = item.media else {
            return;
        };
        let mut requested = 0;
        for entry in &media.entries {
            if requested >= 8 {
                break;
            }
            if entry.thumb.is_empty()
                || item.playlist_thumbs.contains_key(&entry.index)
                || !item.playlist_thumb_requested.insert(entry.index)
            {
                continue;
            }
            let _ = self.tx.try_send(Request::FetchEntryThumb {
                url: media.url.clone(),
                index: entry.index,
                thumb_url: entry.thumb.clone(),
            });
            requested += 1;
        }
    }

    pub fn on_batch_media(&mut self, url: &str, media: Media, cx: &mut Context<Self>) {
        let key = normalize_batch_url_key(url);
        let mut matched_idx = None;
        for (i, it) in self.items.iter_mut().enumerate() {
            if normalize_batch_url_key(&it.url) == key {
                it.status = ItemStatus::Ready;
                it.playlist_selected = media
                    .entries
                    .iter()
                    .filter(|e| !e.unavailable)
                    .map(|e| e.index)
                    .collect();
                it.media = Some(media);
                matched_idx = Some(i);
                break;
            }
        }
        if let Some(i) = matched_idx
            && self.selected_idx == Some(i)
        {
            self.request_playlist_thumbs(i);
        }
        cx.notify();
    }

    pub fn on_batch_error(&mut self, url: &str, error: String, cx: &mut Context<Self>) {
        let key = normalize_batch_url_key(url);
        for it in &mut self.items {
            if normalize_batch_url_key(&it.url) == key {
                it.status = ItemStatus::Failed(error);
                break;
            }
        }
        cx.notify();
    }

    pub fn on_batch_image(&mut self, url: &str, path: PathBuf, cx: &mut Context<Self>) {
        let key = normalize_batch_url_key(url);
        for it in &mut self.items {
            if normalize_batch_url_key(&it.url) == key {
                it.thumb = path;
                break;
            }
        }
        cx.notify();
    }

    pub fn on_batch_entry_thumb(
        &mut self,
        url: &str,
        index: usize,
        path: &Path,
        cx: &mut Context<Self>,
    ) {
        let key = normalize_batch_url_key(url);
        for it in &mut self.items {
            let matches_url = it
                .media
                .as_ref()
                .and_then(|m| normalize_batch_url_key(&m.url))
                == key;
            if matches_url && !path.as_os_str().is_empty() {
                it.playlist_thumbs.insert(index, path.to_path_buf());
                cx.notify();
                break;
            }
        }
    }

    pub fn on_inspect_done(&mut self, cx: &mut Context<Self>) {
        self.inspecting = false;
        cx.notify();
    }

    fn pick_folder(&mut self, is_global: bool, w: &mut Window, cx: &mut Context<Self>) {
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
            let Ok(Ok(Some(paths))) = picker.recv().await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |v, cx| {
                if is_global {
                    v.global_cfg.folder = path;
                } else if let Some(idx) = v.selected_idx
                    && let Some(it) = v.items.get_mut(idx)
                {
                    let cfg = it.override_cfg.get_or_insert_with(|| v.global_cfg.clone());
                    cfg.folder = path;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn standalone_urls(&self) -> Vec<String> {
        self.items
            .iter()
            .filter(|it| !it.is_playlist())
            .map(|it| it.url.clone())
            .collect()
    }

    fn submit_batch(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.submitted {
            return;
        }
        let eligible: Vec<&BatchItem> = self.items.iter().filter(|it| it.is_eligible()).collect();
        if eligible.is_empty() {
            return;
        }
        self.submitted = true;
        let standalone = self.standalone_urls();
        let mut added = 0usize;

        for item in eligible {
            let Some(ref media) = item.media else {
                continue;
            };
            let cfg = item.effective_config(&self.global_cfg);
            let fmt = cfg.select_format(media);
            let is_audio = cfg.media_type == BatchMediaType::Audio;
            let base_folder = if cfg.folder.as_os_str().is_empty() {
                clipx_platform::default_downloads_dir()
            } else {
                cfg.folder.clone()
            };
            let job_name = filename(&media.title);
            let output = if is_audio && cfg.output_ext.is_empty() {
                "mp3".into()
            } else {
                cfg.output_ext.clone()
            };
            let temp_job = Job {
                format: fmt.clone(),
                output: output.clone(),
                playlist: item.is_playlist(),
                ..Default::default()
            };
            let folder = if cfg.organize_by_type {
                let mut temp_prefs = cx.global::<AppController>().prefs.clone();
                temp_prefs.organize_by_type = true;
                temp_prefs.destination_for(
                    &base_folder,
                    temp_job.media_kind(),
                    item.is_playlist().then_some(job_name.as_str()),
                )
            } else {
                base_folder
            };
            let _ = std::fs::create_dir_all(&folder);
            let (playlist_items, playlist_selected_count) = if item.is_playlist() {
                let dups = duplicate_playlist_entry_indices(&standalone, &item.url, &media.entries);
                let mut selected: Vec<usize> = match item.playlist_mode {
                    PlaylistMode::Single => media
                        .entries
                        .iter()
                        .find(|e| !e.unavailable && !dups.contains(&e.index))
                        .map(|e| e.index)
                        .into_iter()
                        .collect(),
                    PlaylistMode::All => media
                        .entries
                        .iter()
                        .filter(|e| !e.unavailable && !dups.contains(&e.index))
                        .map(|e| e.index)
                        .collect(),
                    PlaylistMode::Selected => item
                        .playlist_selected
                        .iter()
                        .copied()
                        .filter(|ix| !dups.contains(ix))
                        .collect(),
                };
                selected.sort_unstable();
                if item.playlist_mode == PlaylistMode::All && dups.is_empty() {
                    (String::new(), media.entries.len())
                } else {
                    if selected.is_empty() {
                        continue;
                    }
                    let count = selected.len();
                    let spec = selected
                        .into_iter()
                        .map(|i| i.to_string())
                        .collect::<Vec<_>>()
                        .join(",");
                    (spec, count)
                }
            } else {
                (String::new(), 0)
            };
            let job = Job {
                batch_id: Some(self.batch_id.clone()),
                priority: cfg.priority,
                url: media.url.clone(),
                name: job_name,
                folder,
                thumbnail: item.thumb.clone(),
                format: fmt.clone(),
                output,
                sub: cfg.resolved_subtitle(media),
                playlist: item.is_playlist(),
                playlist_items,
                playlist_total: media.entries.len(),
                playlist_selected_count,
                meta: crate::job_meta_from_media(media, &fmt),
                ..Default::default()
            };
            let _ = self.tx.try_send(Request::Add(Box::new(job)));
            added += 1;
        }

        let screen = self.screen.clone();
        let main_win = cx.global::<AppController>().window;
        if let Some(mw) = main_win {
            let _ = mw.update(cx, |_, mw, cx| {
                let _ = screen.update(cx, |s, cx| {
                    if added > 0 {
                        s.show_notice(
                            i18n::t_args("batch-added-msg", &[("count", added.into())]),
                            mw,
                            cx,
                        );
                    }
                    s.page(Page::Downloads, mw, cx);
                });
            });
        }
        self.close_window(w, cx);
    }

    fn close_window(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.inspecting {
            let _ = self
                .tx
                .try_send(Request::CancelBatchInspect(self.batch_id.clone()));
            self.inspecting = false;
        }
        let c = cx.global_mut::<AppController>();
        c.batch_window = None;
        c.batch_view = None;
        w.remove_window();
    }

    fn step_indicator(&self, p: Palette) -> Div {
        let current = self.step.index();
        let steps = [
            (0usize, i18n::t("batch-step-links")),
            (1usize, i18n::t("batch-step-configure")),
            (2usize, i18n::t("batch-step-review")),
        ];
        let mut bar = row()
            .w_full()
            .flex_shrink_0()
            .px_5()
            .py(px(11.))
            .gap(px(12.))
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
                    p.ok.opacity(0.16)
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
                    .gap(px(8.))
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
                            .text_color(if active {
                                p.text
                            } else if done {
                                p.text_secondary
                            } else {
                                p.dim
                            })
                            .child(label),
                    ),
            );
            if ix < 2 {
                bar = bar.child(div().flex_1().h(px(1.)).mx(px(4.)).bg(if done {
                    p.ok.opacity(0.45)
                } else {
                    p.line
                }));
            }
        }
        bar
    }

    fn render_links_step(&self, p: Palette, cx: &Context<Self>) -> Div {
        let valid_n = self.url_report.valid_urls.len();
        let invalid_n = self.url_report.invalid_lines.len();
        let dup_n = self.url_report.duplicate_lines.len();
        let trunc_n = self.url_report.truncated_count;
        let is_empty = self.links_input.read(cx).value().trim().is_empty();

        col()
            .flex_1()
            .min_h_0()
            .w_full()
            .gap(px(12.))
            .child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(i18n::t("batch-links-label")),
                            )
                            .child(
                                caption(i18n::t("batch-links-placeholder"), p)
                                    .text_size(px(11.5))
                                    .truncate(),
                            ),
                    )
                    .child(
                        row()
                            .gap(px(6.))
                            .flex_shrink_0()
                            .items_center()
                            .child(
                                Button::new("batch-paste")
                                    .small()
                                    .outline()
                                    .h(px(30.))
                                    .icon(icon("clipboard-paste").size(px(14.)))
                                    .label(i18n::t("batch-btn-paste"))
                                    .on_click(
                                        cx.listener(|v, _, w, cx| v.paste_from_clipboard(w, cx)),
                                    ),
                            )
                            .child(
                                Button::new("batch-clear")
                                    .small()
                                    .ghost()
                                    .h(px(30.))
                                    .disabled(is_empty)
                                    .icon(icon("x").size(px(13.)))
                                    .label(i18n::t("batch-btn-clear"))
                                    .on_click(cx.listener(|v, _, w, cx| v.clear_links(w, cx))),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(160.))
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.input_bg)
                    .overflow_hidden()
                    .child(
                        div()
                            .size_full()
                            .font_family(UI_FONT)
                            .text_size(px(13.))
                            .line_height(px(26.))
                            .text_color(p.text)
                            .child(
                                BaseEditor::new(&self.links_input).with_line_number_renderer(
                                    NoLineNumbers {
                                        icons: self.url_icons.clone(),
                                    },
                                ),
                            ),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .gap(px(8.))
                    .items_center()
                    .flex_wrap()
                    .text_size(px(11.5))
                    .child(
                        row()
                            .gap(px(6.))
                            .items_center()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(if valid_n > 0 {
                                p.ok.opacity(0.14)
                            } else {
                                p.hover
                            })
                            .border_1()
                            .border_color(if valid_n > 0 {
                                p.ok.opacity(0.32)
                            } else {
                                p.line
                            })
                            .text_color(if valid_n > 0 { p.ok } else { p.dim })
                            .font_weight(FontWeight::MEDIUM)
                            .child(div().size(px(6.)).rounded_full().bg(if valid_n > 0 {
                                p.ok
                            } else {
                                p.dim
                            }))
                            .child(i18n::t_args(
                                "batch-count-valid",
                                &[("count", valid_n.into())],
                            )),
                    )
                    .when(invalid_n > 0, |r| {
                        r.child(
                            div()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .bg(p.bad.opacity(0.12))
                                .text_color(p.bad)
                                .child(i18n::t_args(
                                    "batch-count-invalid",
                                    &[("count", invalid_n.into())],
                                )),
                        )
                    })
                    .when(dup_n > 0, |r| {
                        r.child(
                            div()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .bg(p.warn.opacity(0.12))
                                .text_color(p.warn)
                                .child(i18n::t_args(
                                    "batch-count-duplicate",
                                    &[("count", dup_n.into())],
                                )),
                        )
                    })
                    .when(trunc_n > 0, |r| {
                        r.child(
                            div()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .bg(p.warn.opacity(0.12))
                                .text_color(p.warn)
                                .child(i18n::t_args(
                                    "batch-count-truncated",
                                    &[("count", trunc_n.into()), ("max", MAX_BATCH_URLS.into())],
                                )),
                        )
                    }),
            )
    }

    fn mutate_cfg(&mut self, is_global: bool, f: impl FnOnce(&mut BatchDownloadConfig)) {
        if is_global {
            f(&mut self.global_cfg);
        } else if let Some(idx) = self.selected_idx
            && let Some(it) = self.items.get_mut(idx)
        {
            let c = it
                .override_cfg
                .get_or_insert_with(|| self.global_cfg.clone());
            f(c);
        }
    }

    fn render_config_form(
        &self,
        is_global: bool,
        cfg: &BatchDownloadConfig,
        available_subs: Vec<String>,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let type_labels = vec![i18n::t("batch-type-video"), i18n::t("batch-type-audio")];
        let type_cur = if cfg.media_type == BatchMediaType::Audio {
            type_labels[1].clone()
        } else {
            type_labels[0].clone()
        };
        let fmt_options: Vec<String> = if cfg.media_type == BatchMediaType::Audio {
            ["mp3", "m4a", "opus", "flac", "wav"]
                .iter()
                .map(|s| s.to_string())
                .collect()
        } else {
            ["mp4", "mkv", "webm", "mov"]
                .iter()
                .map(|s| s.to_string())
                .collect()
        };
        let fmt_cur = if cfg.output_ext.is_empty() {
            fmt_options[0].clone()
        } else {
            cfg.output_ext.clone()
        };

        let qual_vals: [u32; 7] = [0, 2160, 1440, 1080, 720, 480, 360];
        let qual_labels: Vec<String> = qual_vals
            .iter()
            .map(|&q| {
                if q == 0 {
                    i18n::t("batch-quality-best")
                } else {
                    format!("{q}p")
                }
            })
            .collect();
        let qual_cur = qual_vals
            .iter()
            .position(|&q| q == cfg.quality_height)
            .map(|i| qual_labels[i].clone())
            .unwrap_or_else(|| qual_labels[0].clone());

        let fps_vals: [Option<u32>; 3] = [None, Some(60), Some(30)];
        let fps_labels = vec![
            i18n::t("batch-fps-auto"),
            "60 fps".to_owned(),
            "30 fps".to_owned(),
        ];
        let fps_cur = match cfg.fps {
            Some(60) => fps_labels[1].clone(),
            Some(30) => fps_labels[2].clone(),
            _ => fps_labels[0].clone(),
        };

        let aq_vals = ["0", "320", "256", "192", "128"];
        let aq_labels = vec![
            i18n::t("batch-quality-best"),
            "320 kbps".into(),
            "256 kbps".into(),
            "192 kbps".into(),
            "128 kbps".into(),
        ];
        let aq_cur = aq_vals
            .iter()
            .position(|&v| v == cfg.audio_quality)
            .map(|i| aq_labels[i].clone())
            .unwrap_or_else(|| aq_labels[0].clone());

        let mut sub_opts = vec![i18n::t("sub-none")];
        for s in &available_subs {
            sub_opts.push(s.clone());
        }
        let sub_cur = if cfg.subtitle.is_empty() {
            sub_opts[0].clone()
        } else {
            cfg.subtitle.clone()
        };

        let prio_vals = [
            DownloadPriority::High,
            DownloadPriority::Normal,
            DownloadPriority::Low,
        ];
        let prio_labels: Vec<String> = prio_vals.iter().map(|&pr| priority_label(pr)).collect();
        let prio_cur = priority_label(cfg.priority);

        let folder_str = if cfg.folder.as_os_str().is_empty() {
            clipx_platform::default_downloads_dir()
                .display()
                .to_string()
        } else {
            cfg.folder.display().to_string()
        };

        let id_prefix = if is_global { "bg" } else { "bi" };
        vblock()
            .gap(px(12.))
            .child(
                row()
                    .w_full()
                    .gap_3()
                    .child(field_box(
                        i18n::t("batch-field-type"),
                        batch_dropdown(
                            format!("{id_prefix}-type"),
                            type_cur,
                            type_labels,
                            cx,
                            move |v, i, _, _| {
                                v.mutate_cfg(is_global, |c| {
                                    let new_type = if i == 1 {
                                        BatchMediaType::Audio
                                    } else {
                                        BatchMediaType::Video
                                    };
                                    if c.media_type != new_type {
                                        c.media_type = new_type;
                                        c.output_ext = if new_type == BatchMediaType::Audio {
                                            "mp3".into()
                                        } else {
                                            "mp4".into()
                                        };
                                    }
                                });
                            },
                        ),
                        p,
                    ))
                    .child(field_box(
                        i18n::t("batch-field-format"),
                        batch_dropdown(
                            format!("{id_prefix}-fmt"),
                            fmt_cur,
                            fmt_options.clone(),
                            cx,
                            move |v, i, _, _| {
                                if let Some(ext) = fmt_options.get(i).cloned() {
                                    v.mutate_cfg(is_global, |c| c.output_ext = ext);
                                }
                            },
                        ),
                        p,
                    )),
            )
            .when(cfg.media_type == BatchMediaType::Video, |d| {
                d.child(
                    row()
                        .w_full()
                        .gap_3()
                        .child(field_box(
                            i18n::t("batch-field-quality"),
                            batch_dropdown(
                                format!("{id_prefix}-qual"),
                                qual_cur,
                                qual_labels,
                                cx,
                                move |v, i, _, _| {
                                    v.mutate_cfg(is_global, |c| c.quality_height = qual_vals[i]);
                                },
                            ),
                            p,
                        ))
                        .child(field_box(
                            i18n::t("batch-field-fps"),
                            batch_dropdown(
                                format!("{id_prefix}-fps"),
                                fps_cur,
                                fps_labels,
                                cx,
                                move |v, i, _, _| {
                                    v.mutate_cfg(is_global, |c| c.fps = fps_vals[i]);
                                },
                            ),
                            p,
                        )),
                )
            })
            .child(
                row()
                    .w_full()
                    .gap_3()
                    .child(field_box(
                        i18n::t("batch-field-audio-quality"),
                        batch_dropdown(
                            format!("{id_prefix}-aq"),
                            aq_cur,
                            aq_labels,
                            cx,
                            move |v, i, _, _| {
                                v.mutate_cfg(is_global, |c| {
                                    c.audio_quality = aq_vals[i].to_owned()
                                });
                            },
                        ),
                        p,
                    ))
                    .child(field_box(
                        i18n::t("batch-field-subtitles"),
                        batch_dropdown(
                            format!("{id_prefix}-sub"),
                            sub_cur,
                            sub_opts,
                            cx,
                            move |v, i, _, _| {
                                let chosen = if i == 0 {
                                    String::new()
                                } else {
                                    available_subs.get(i - 1).cloned().unwrap_or_default()
                                };
                                v.mutate_cfg(is_global, |c| c.subtitle = chosen);
                            },
                        ),
                        p,
                    )),
            )
            .child(
                row()
                    .w_full()
                    .gap_3()
                    .child(field_box(
                        i18n::t("batch-field-priority"),
                        batch_dropdown(
                            format!("{id_prefix}-prio"),
                            prio_cur,
                            prio_labels,
                            cx,
                            move |v, i, _, _| {
                                v.mutate_cfg(is_global, |c| c.priority = prio_vals[i]);
                            },
                        ),
                        p,
                    ))
                    .child(field_box(
                        i18n::t("wizard-review-folder"),
                        row()
                            .w_full()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .min_h(px(30.))
                                    .px_2()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(p.line)
                                    .bg(p.rail)
                                    .flex()
                                    .items_center()
                                    .overflow_hidden()
                                    .child(caption(folder_str, p).truncate()),
                            )
                            .child(
                                Button::new(format!("{id_prefix}-pick-dir"))
                                    .small()
                                    .outline()
                                    .icon(icon("folder-open").small())
                                    .tooltip(i18n::t("tip-choose-folder"))
                                    .on_click(cx.listener(move |v, _, w, cx| {
                                        v.pick_folder(is_global, w, cx)
                                    })),
                            ),
                        p,
                    )),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .pt_1()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.text)
                            .child(i18n::t("pref-organize-by-type")),
                    )
                    .child(
                        Switch::new(format!("{id_prefix}-organize"))
                            .checked(cfg.organize_by_type)
                            .color(p.accent)
                            .on_change(cx.listener(move |v, val: &bool, _, cx| {
                                v.mutate_cfg(is_global, |c| c.organize_by_type = *val);
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_configure_step(&self, p: Palette, cx: &Context<Self>) -> Div {
        let total = self.items.len();
        let done = self
            .items
            .iter()
            .filter(|it| !matches!(it.status, ItemStatus::Loading))
            .count();
        let ready = self
            .items
            .iter()
            .filter(|it| matches!(it.status, ItemStatus::Ready))
            .count();

        let mut body = vblock().gap(px(12.));

        // Metadata extraction status bar
        body = body.child(
            row()
                .w_full()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .border_1()
                .border_color(p.line)
                .bg(p.rail)
                .justify_between()
                .items_center()
                .child(
                    row()
                        .gap_2()
                        .items_center()
                        .child(
                            icon(if self.inspecting { "loader" } else { "check" })
                                .size(px(14.))
                                .text_color(if self.inspecting { p.accent } else { p.ok }),
                        )
                        .child(div().text_size(px(12.)).text_color(p.text).child(
                            if self.inspecting {
                                i18n::t_args(
                                    "batch-inspecting-progress",
                                    &[("done", done.into()), ("total", total.into())],
                                )
                            } else {
                                i18n::t_args(
                                    "batch-inspect-done",
                                    &[("ready", ready.into()), ("total", total.into())],
                                )
                            },
                        )),
                )
                .when(self.inspecting, |r| {
                    r.child(
                        Button::new("batch-cancel-inspect")
                            .xsmall()
                            .ghost()
                            .label(i18n::t("action-cancel"))
                            .on_click(cx.listener(|v, _, _, cx| v.cancel_inspection(cx))),
                    )
                }),
        );

        // Mode switcher
        body = body.child(
            row()
                .w_full()
                .gap_2()
                .child(
                    Button::new("batch-mode-global")
                        .small()
                        .outline()
                        .selected(self.config_mode == ConfigMode::Global)
                        .label(i18n::t("batch-mode-global"))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.config_mode = ConfigMode::Global;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("batch-mode-individual")
                        .small()
                        .outline()
                        .selected(self.config_mode == ConfigMode::Individual)
                        .label(i18n::t("batch-mode-individual"))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.config_mode = ConfigMode::Individual;
                            if let Some(i) = v.selected_idx {
                                v.request_playlist_thumbs(i);
                            }
                            cx.notify();
                        })),
                ),
        );

        // Available subtitles union for global mode
        let mut all_subs = Vec::new();
        for it in &self.items {
            if let Some(ref m) = it.media {
                for s in &m.subs {
                    if !all_subs.contains(s) {
                        all_subs.push(s.clone());
                    }
                }
            }
        }
        all_subs.sort();

        if self.config_mode == ConfigMode::Global {
            body = body.child(
                vblock()
                    .p_4()
                    .gap(px(10.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.rail)
                    .child(section_header(i18n::t("batch-mode-global"), p))
                    .child(self.render_config_form(true, &self.global_cfg, all_subs, p, cx)),
            );
        }

        // Media list — single-surface rounded slots (no nested double container)
        body = body.child(section_header(i18n::t("batch-section-media-list"), p));
        let mut list = vblock().gap(px(6.));

        let standalone = self.standalone_urls();
        for (idx, item) in self.items.iter().enumerate() {
            let is_sel =
                self.config_mode == ConfigMode::Individual && self.selected_idx == Some(idx);
            let title = item
                .media
                .as_ref()
                .map(|m| m.title.clone())
                .unwrap_or_else(|| item.url.clone());
            let platform_info = detect_platform(&item.url);
            let site_name = item
                .media
                .as_ref()
                .map(|m| m.site.clone())
                .filter(|s| !s.is_empty())
                .or_else(|| platform_info.map(|i| i.name.to_string()))
                .unwrap_or_default();
            let mut meta_parts = Vec::new();
            if !site_name.is_empty() {
                meta_parts.push(site_name);
            }
            if let Some(ref m) = item.media {
                if m.duration > 0 {
                    meta_parts.push(library::time(m.duration));
                }
                if item.is_playlist() && !m.entries.is_empty() {
                    meta_parts.push(i18n::t_args(
                        "wizard-playlist-total-items",
                        &[("count", m.entries.len().into())],
                    ));
                }
            }

            let status_badge = match &item.status {
                ItemStatus::Loading => div()
                    .text_size(px(10.5))
                    .text_color(p.dim)
                    .child(i18n::t("batch-item-loading"))
                    .into_any_element(),
                ItemStatus::Ready => div()
                    .text_size(px(10.5))
                    .text_color(p.ok)
                    .child(i18n::t("batch-item-ready"))
                    .into_any_element(),
                ItemStatus::Failed(reason) => {
                    let tip = reason.clone();
                    div()
                        .id(SharedString::from(format!("batch-err-{idx}")))
                        .text_size(px(10.5))
                        .text_color(p.bad)
                        .child(i18n::t("batch-item-failed"))
                        .tooltip(move |w, cx| {
                            gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                        })
                        .into_any_element()
                }
            };

            let slot = row()
                .id(SharedString::from(format!("batch-item-{idx}")))
                .relative()
                .w_full()
                .pl(px(14.))
                .pr_3()
                .py_2()
                .gap_3()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(if is_sel {
                    p.accent.opacity(0.45)
                } else {
                    p.line
                })
                .bg(if is_sel { p.selected } else { p.rail })
                .cursor_pointer()
                .when(!is_sel, |r| r.hover(|s| s.bg(p.hover)))
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.config_mode = ConfigMode::Individual;
                    v.selected_idx = Some(idx);
                    v.request_playlist_thumbs(idx);
                    cx.notify();
                }))
                .when(is_sel, |r| {
                    r.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(8.))
                            .bottom(px(8.))
                            .w(px(3.))
                            .rounded(px(2.))
                            .bg(p.accent),
                    )
                })
                .child(library::thumbnail(&item.thumb, 64., 36., p))
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            row()
                                .gap(px(6.))
                                .items_center()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text)
                                        .child(title),
                                )
                                .when(item.override_cfg.is_some(), |r| {
                                    r.child(
                                        div()
                                            .px(px(5.))
                                            .py(px(1.))
                                            .rounded(px(4.))
                                            .bg(p.accent.opacity(0.18))
                                            .text_size(px(10.))
                                            .text_color(p.accent)
                                            .child(i18n::t("batch-item-customized")),
                                    )
                                }),
                        )
                        .child(
                            row()
                                .gap_2()
                                .items_center()
                                .child(status_badge)
                                .when(!meta_parts.is_empty(), |r| {
                                    r.child(caption(meta_parts.join(" · "), p).truncate())
                                }),
                        ),
                )
                .child(
                    row()
                        .gap_1()
                        .flex_shrink_0()
                        .when(matches!(item.status, ItemStatus::Failed(_)), |r| {
                            r.child(
                                Button::new(SharedString::from(format!("batch-retry-{idx}")))
                                    .xsmall()
                                    .ghost()
                                    .icon(icon("rotate-cw").size(px(13.)).text_color(p.dim))
                                    .tooltip(i18n::t("batch-item-retry"))
                                    .on_click(cx.listener(move |v, _, _, cx| {
                                        cx.stop_propagation();
                                        v.retry_item(idx, cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new(SharedString::from(format!("batch-rm-{idx}")))
                                .xsmall()
                                .ghost()
                                .icon(icon("trash").size(px(13.)).text_color(p.dim))
                                .tooltip(i18n::t("batch-item-remove"))
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    cx.stop_propagation();
                                    v.remove_item(idx, cx);
                                })),
                        ),
                );
            list = list.child(slot);
        }
        body = body.child(list);

        // Selected item individual configuration + playlist selector
        if self.config_mode == ConfigMode::Individual
            && let Some(idx) = self.selected_idx
            && let Some(item) = self.items.get(idx)
        {
            let eff_cfg = item.effective_config(&self.global_cfg).clone();
            let item_subs = item
                .media
                .as_ref()
                .map(|m| m.subs.clone())
                .unwrap_or_default();
            let mut panel = vblock()
                .p_4()
                .gap(px(10.))
                .rounded(px(8.))
                .border_1()
                .border_color(p.line)
                .bg(p.rail)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(section_header(i18n::t("batch-mode-individual"), p))
                        .when(item.override_cfg.is_some(), |r| {
                            r.child(
                                Button::new("batch-reset-item")
                                    .xsmall()
                                    .outline()
                                    .label(i18n::t("batch-item-reset"))
                                    .on_click(cx.listener(move |v, _, _, cx| {
                                        if let Some(it) = v.items.get_mut(idx) {
                                            it.override_cfg = None;
                                        }
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .child(self.render_config_form(false, &eff_cfg, item_subs, p, cx));

            if item.is_playlist()
                && let Some(ref media) = item.media
            {
                let dups = duplicate_playlist_entry_indices(&standalone, &item.url, &media.entries);
                let mut pl_sec = vblock()
                    .pt_2()
                    .gap(px(8.))
                    .child(section_header(i18n::t("wizard-section-playlist"), p))
                    .child(
                        row()
                            .gap_2()
                            .child(
                                Button::new("batch-pl-all")
                                    .xsmall()
                                    .outline()
                                    .selected(item.playlist_mode == PlaylistMode::All)
                                    .label(i18n::t("batch-item-playlist-all"))
                                    .on_click(cx.listener(move |v, _, _, cx| {
                                        if let Some(it) = v.items.get_mut(idx) {
                                            it.playlist_mode = PlaylistMode::All;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("batch-pl-sel")
                                    .xsmall()
                                    .outline()
                                    .selected(item.playlist_mode == PlaylistMode::Selected)
                                    .label(i18n::t("batch-item-playlist-select"))
                                    .on_click(cx.listener(move |v, _, _, cx| {
                                        if let Some(it) = v.items.get_mut(idx) {
                                            it.playlist_mode = PlaylistMode::Selected;
                                        }
                                        v.request_playlist_thumbs(idx);
                                        cx.notify();
                                    })),
                            ),
                    );
                if item.playlist_mode == PlaylistMode::Selected {
                    let mut entries_box = vblock().gap(px(4.));
                    for entry in media.entries.iter().take(100) {
                        let e_idx = entry.index;
                        let checked = item.playlist_selected.contains(&e_idx);
                        let is_dup = dups.contains(&e_idx);
                        let ethumb = item
                            .playlist_thumbs
                            .get(&e_idx)
                            .cloned()
                            .unwrap_or_default();
                        entries_box = entries_box.child(
                            row()
                                .id(SharedString::from(format!("bpl-{idx}-{e_idx}")))
                                .w_full()
                                .px_2()
                                .py(px(6.))
                                .gap_2()
                                .items_center()
                                .rounded(px(6.))
                                .border_1()
                                .border_color(if checked {
                                    p.accent.opacity(0.35)
                                } else {
                                    p.line_subtle
                                })
                                .bg(if checked { p.selected } else { p.bg })
                                .cursor_pointer()
                                .when(!checked, |r| r.hover(|s| s.bg(p.hover)))
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    if let Some(it) = v.items.get_mut(idx)
                                        && !it.playlist_selected.remove(&e_idx)
                                    {
                                        it.playlist_selected.insert(e_idx);
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .size(px(16.))
                                        .rounded(px(4.))
                                        .border_1()
                                        .border_color(if checked { p.accent } else { p.line })
                                        .bg(if checked { p.accent } else { p.input_bg })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(checked, |d| {
                                            d.child(icon("check").size(px(11.)).text_color(p.ink))
                                        }),
                                )
                                .child(library::thumbnail(&ethumb, 48., 27., p))
                                .child(
                                    col()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(12.))
                                                .text_color(p.text)
                                                .child(entry.title.clone()),
                                        )
                                        .child(
                                            row()
                                                .gap_2()
                                                .when(entry.duration > 0, |r| {
                                                    r.child(caption(
                                                        library::time(entry.duration),
                                                        p,
                                                    ))
                                                })
                                                .when(is_dup, |r| {
                                                    r.child(
                                                        div()
                                                            .text_size(px(10.))
                                                            .text_color(p.warn)
                                                            .child(i18n::t(
                                                                "batch-item-playlist-dup",
                                                            )),
                                                    )
                                                }),
                                        ),
                                ),
                        );
                    }
                    pl_sec = pl_sec.child(entries_box);
                }
                panel = panel.child(pl_sec);
            }
            body = body.child(panel);
        }

        body
    }

    fn render_review_step(&self, p: Palette) -> Div {
        let eligible: Vec<&BatchItem> = self.items.iter().filter(|it| it.is_eligible()).collect();
        let playlists = eligible.iter().filter(|it| it.is_playlist()).count();
        let failed = self
            .items
            .iter()
            .filter(|it| matches!(it.status, ItemStatus::Failed(_)))
            .count();
        let custom_count = eligible
            .iter()
            .filter(|it| it.override_cfg.is_some())
            .count();

        let mut known_bytes: u64 = 0;
        let mut any_bytes = false;
        let mut all_known = !eligible.is_empty();
        for it in &eligible {
            if let Some(ref m) = it.media {
                let fmt = it.effective_config(&self.global_cfg).select_format(m);
                if let Some(b) = fmt.bytes.filter(|&b| b > 0)
                    && !it.is_playlist()
                {
                    known_bytes = known_bytes.saturating_add(b);
                    any_bytes = true;
                } else {
                    all_known = false;
                }
            }
        }
        let est_label = if !any_bytes {
            i18n::t("batch-review-unknown")
        } else if all_known {
            library::format_bytes(known_bytes)
        } else {
            i18n::t_args(
                "batch-review-approx",
                &[("size", library::format_bytes(known_bytes).into())],
            )
        };

        let dest = if self.global_cfg.folder.as_os_str().is_empty() {
            clipx_platform::default_downloads_dir()
                .display()
                .to_string()
        } else {
            self.global_cfg.folder.display().to_string()
        };

        let mode_label = if custom_count > 0 {
            i18n::t_args("batch-review-mode-mixed", &[("count", custom_count.into())])
        } else {
            i18n::t("batch-review-mode-global")
        };

        let kv = |label: String, val: String, color: Hsla| {
            row()
                .w_full()
                .justify_between()
                .items_center()
                .text_size(px(12.5))
                .child(div().text_color(p.dim).child(label))
                .child(
                    div()
                        .text_color(color)
                        .font_weight(FontWeight::MEDIUM)
                        .child(val),
                )
        };

        let mut body = vblock().gap(px(14.)).child(
            vblock()
                .p_4()
                .gap(px(10.))
                .rounded(px(8.))
                .border_1()
                .border_color(p.line)
                .bg(p.rail)
                .child(section_header(i18n::t("batch-step-review"), p))
                .child(kv(
                    i18n::t("batch-review-items"),
                    eligible.len().to_string(),
                    p.text,
                ))
                .child(kv(
                    i18n::t("batch-review-playlists"),
                    playlists.to_string(),
                    p.text,
                ))
                .child(kv(
                    i18n::t("batch-review-errors"),
                    failed.to_string(),
                    if failed > 0 { p.warn } else { p.dim },
                ))
                .child(kv(i18n::t("batch-field-type"), mode_label, p.text))
                .child(kv(
                    i18n::t("batch-review-priority"),
                    priority_label(self.global_cfg.priority),
                    p.text,
                ))
                .child(kv(i18n::t("batch-review-destination"), dest, p.text))
                .child(kv(
                    i18n::t("batch-review-estimated-size"),
                    est_label,
                    p.text,
                )),
        );

        if failed > 0 {
            body = body.child(
                div()
                    .w_full()
                    .p_3()
                    .rounded(px(6.))
                    .bg(p.warn.opacity(0.12))
                    .border_1()
                    .border_color(p.warn.opacity(0.35))
                    .text_size(px(12.))
                    .text_color(p.text)
                    .child(i18n::t("batch-review-skipped-hint")),
            );
        }
        body
    }
}

impl Render for BatchDownloadView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_app(cx);
        self.url_colors.set(BatchUrlThemeColors {
            accent: p.accent,
            bad: p.bad,
            dim: p.dim,
        });
        let editor_style = batch_editor_style(p);
        self.links_input.update(cx, |editor, _| {
            editor.set_editor_style(editor_style);
        });
        let maximized = w.is_maximized() || w.is_fullscreen();
        let radii = if maximized {
            Corners::default()
        } else {
            Corners::all(px(9.))
        };
        let eligible_count = self.items.iter().filter(|it| it.is_eligible()).count();
        let scroll = self.scroll.clone();

        let (primary_label, primary_icon, primary_enabled) = match self.step {
            BatchStep::Links => (
                i18n::t("batch-btn-continue"),
                "arrow-right",
                self.url_report.has_valid(),
            ),
            BatchStep::Configure => (i18n::t("batch-btn-continue"), "arrow-right", true),
            BatchStep::Review => (
                i18n::t("batch-btn-download-all"),
                "download",
                eligible_count > 0 && !self.submitted,
            ),
        };

        let content = match self.step {
            BatchStep::Links => self.render_links_step(p, cx),
            BatchStep::Configure => self.render_configure_step(p, cx),
            BatchStep::Review => self.render_review_step(p),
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
            .font_family(UI_FONT)
            .text_size(px(BODY))
            .bg(p.bg)
            .text_color(p.text)
            .track_focus(&self.focus)
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .child(minimal_title_with_close(w, p, radii, |w, cx| {
                        let view_weak = {
                            let c = cx.global_mut::<AppController>();
                            c.batch_window = None;
                            c.batch_view.take()
                        };
                        if let Some(weak) = view_weak {
                            let _ = weak.update(cx, |v, _| {
                                if v.inspecting {
                                    let _ = v
                                        .tx
                                        .try_send(Request::CancelBatchInspect(v.batch_id.clone()));
                                }
                            });
                        }
                        w.remove_window();
                    })),
            )
            .child(self.step_indicator(p))
            .child(if self.step == BatchStep::Links {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p_5()
                    .flex()
                    .flex_col()
                    .child(content)
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .relative()
                    .child(
                        div()
                            .id("batch-scroll")
                            .flex()
                            .flex_col()
                            .size_full()
                            .p_5()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .child(content),
                    )
                    .child(gpui_component::scroll::Scrollbar::vertical(&scroll))
                    .into_any_element()
            })
            .child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .px_5()
                    .py_3()
                    .gap_3()
                    .border_t_1()
                    .border_color(p.line)
                    .bg(p.rail)
                    .justify_between()
                    .items_center()
                    .child(
                        Button::new("batch-cancel")
                            .ghost()
                            .label(i18n::t("action-cancel"))
                            .on_click(cx.listener(|v, _, w, cx| v.close_window(w, cx))),
                    )
                    .child(
                        row()
                            .gap_2()
                            .when(self.step != BatchStep::Links, |r| {
                                r.child(
                                    Button::new("batch-back")
                                        .outline()
                                        .label(i18n::t("wizard-back"))
                                        .on_click(cx.listener(|v, _, _, cx| {
                                            v.step = match v.step {
                                                BatchStep::Links => BatchStep::Links,
                                                BatchStep::Configure => BatchStep::Links,
                                                BatchStep::Review => BatchStep::Configure,
                                            };
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new("batch-next")
                                    .primary()
                                    .disabled(!primary_enabled)
                                    .icon(icon(primary_icon).small())
                                    .label(primary_label)
                                    .on_click(cx.listener(|v, _, w, cx| {
                                        match v.step {
                                            BatchStep::Links => {
                                                if v.url_report.has_valid() {
                                                    v.start_inspection_if_needed(cx);
                                                    v.step = BatchStep::Configure;
                                                }
                                            }
                                            BatchStep::Configure => {
                                                v.step = BatchStep::Review;
                                            }
                                            BatchStep::Review => {
                                                v.submit_batch(w, cx);
                                            }
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .when_some(
                theme_reveal::overlay(theme_reveal::RevealWindowKind::Secondary, cx),
                |d, el| d.child(el),
            )
    }
}

pub(crate) fn open_batch_window(cx: &mut App) {
    let existing = cx.global::<AppController>().batch_window;
    if let Some(handle) = existing
        && handle
            .update(cx, |_, w, _cx| {
                #[cfg(not(target_os = "linux"))]
                _cx.activate(true);
                w.activate_window();
            })
            .is_ok()
    {
        return;
    }
    let Some(screen_weak) = cx.global::<AppController>().screen.clone() else {
        return;
    };
    let bounds = Bounds::centered(None, size(px(720.), px(620.)), cx);
    let options = WindowOptions {
        app_id: Some("clipx".into()),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(600.), px(500.))),
        window_decorations: Some(WindowDecorations::Client),
        window_background: WindowBackgroundAppearance::Transparent,
        ..TitleBar::window_options()
    };
    let task = cx.open_window(options, move |w, cx| {
        w.set_window_title(&i18n::t("batch-title"));
        w.on_window_should_close(cx, |w, cx| {
            let view_weak = {
                let c = cx.global_mut::<AppController>();
                c.batch_window = None;
                c.batch_view.take()
            };
            if let Some(view_weak) = view_weak {
                let _ = view_weak.update(cx, |v, _| {
                    if v.inspecting {
                        let _ =
                            v.tx.try_send(Request::CancelBatchInspect(v.batch_id.clone()));
                    }
                });
            }
            w.remove_window();
            false
        });
        let view = cx.new(|cx| BatchDownloadView::new(screen_weak.clone(), w, cx));
        cx.global_mut::<AppController>().batch_view = Some(view.downgrade());
        cx.new(|cx| Root::new(view, w, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok(handle) = task.await {
            cx.update(|cx| {
                cx.global_mut::<AppController>().batch_window = Some(handle);
                #[cfg(not(target_os = "linux"))]
                cx.activate(true);
            });
        }
    })
    .detach();
}

pub(crate) fn on_batch_media(batch_id: &str, url: &str, media: Media, cx: &mut App) {
    let (handle, weak) = {
        let c = cx.global::<AppController>();
        (c.batch_window, c.batch_view.clone())
    };
    if let (Some(handle), Some(weak)) = (handle, weak) {
        let _ = handle.update(cx, |_, _, cx| {
            let _ = weak.update(cx, |v, cx| {
                if v.batch_id == batch_id {
                    v.on_batch_media(url, media, cx);
                }
            });
        });
    }
}

pub(crate) fn on_batch_error(batch_id: &str, url: &str, error: String, cx: &mut App) {
    let (handle, weak) = {
        let c = cx.global::<AppController>();
        (c.batch_window, c.batch_view.clone())
    };
    if let (Some(handle), Some(weak)) = (handle, weak) {
        let _ = handle.update(cx, |_, _, cx| {
            let _ = weak.update(cx, |v, cx| {
                if v.batch_id == batch_id {
                    v.on_batch_error(url, error, cx);
                }
            });
        });
    }
}

pub(crate) fn on_batch_image(batch_id: &str, url: &str, path: PathBuf, cx: &mut App) {
    let (handle, weak) = {
        let c = cx.global::<AppController>();
        (c.batch_window, c.batch_view.clone())
    };
    if let (Some(handle), Some(weak)) = (handle, weak) {
        let _ = handle.update(cx, |_, _, cx| {
            let _ = weak.update(cx, |v, cx| {
                if v.batch_id == batch_id {
                    v.on_batch_image(url, path, cx);
                }
            });
        });
    }
}

pub(crate) fn on_batch_entry_thumb(url: &str, index: usize, path: &Path, cx: &mut App) {
    let (handle, weak) = {
        let c = cx.global::<AppController>();
        (c.batch_window, c.batch_view.clone())
    };
    if let (Some(handle), Some(weak)) = (handle, weak) {
        let _ = handle.update(cx, |_, _, cx| {
            let _ = weak.update(cx, |v, cx| {
                v.on_batch_entry_thumb(url, index, path, cx);
            });
        });
    }
}

pub(crate) fn on_batch_inspect_done(batch_id: &str, cx: &mut App) {
    let (handle, weak) = {
        let c = cx.global::<AppController>();
        (c.batch_window, c.batch_view.clone())
    };
    if let (Some(handle), Some(weak)) = (handle, weak) {
        let _ = handle.update(cx, |_, _, cx| {
            let _ = weak.update(cx, |v, cx| {
                if v.batch_id == batch_id {
                    v.on_inspect_done(cx);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn line_icons_detect_platform_variants_and_skip_invalid_lines() {
        let sample = "\n\
                      https://music.youtube.com/watch?v=1\n\
                      https://www.music.youtube.com/watch?v=2\n\
                      https://youtu.be/abc\n\
                      https://www.youtube.com/watch?v=xyz\n\
                      https://example.org/video.mp4\n\
                      not-a-valid-url\n";
        let icons = compute_line_icons(sample);
        assert_eq!(icons[0], None);
        assert_eq!(
            icons[1].as_deref(),
            Some("icons/platforms/youtube-music.svg")
        );
        assert_eq!(
            icons[2].as_deref(),
            Some("icons/platforms/youtube-music.svg")
        );
        assert_eq!(icons[3].as_deref(), Some("icons/platforms/youtube.svg"));
        assert_eq!(icons[4].as_deref(), Some("icons/platforms/youtube.svg"));
        assert_eq!(icons[5].as_deref(), Some("icons/link.svg"));
        assert_eq!(icons[6], None);
        assert_eq!(icons[7], None);
    }

    #[::core::prelude::v1::test]
    fn url_highlighter_marks_only_trimmed_valid_spans() {
        let colors = Rc::new(Cell::new(BatchUrlThemeColors {
            accent: rgb(0x355ece).into(),
            bad: rgb(0xcc3333).into(),
            dim: rgb(0x888888).into(),
        }));
        let mut hl = BatchUrlHighlighter::new(colors);
        let text = "  https://youtu.be/abc  \nbad-link\n";
        hl.recompute(text);
        assert_eq!(hl.spans.len(), 2);
        assert_eq!(&text[hl.spans[0].0.clone()], "https://youtu.be/abc");
        assert!(hl.spans[0].1);
        assert_eq!(&text[hl.spans[1].0.clone()], "bad-link");
        assert!(!hl.spans[1].1);
    }
}
