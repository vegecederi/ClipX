use super::*;
use crate::batch_window::{
    BatchDownloadView, BatchUrlHighlighter, BatchUrlLineDecorations, BatchUrlThemeColors,
    NoLineNumbers, batch_editor_style, compute_line_icons,
};
use clipx_core::batch::{BatchUrlReport, MAX_BATCH_URLS, parse_batch_urls};
use gpui_base::input::Editor as BaseEditor;
use gpui_component::{
    input::{EditorState, GutterColumn, LineDecorationCollection},
    switch::Switch,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DownloadMode {
    Smart,
    Custom,
    Batch,
}

impl DownloadMode {
    fn index(self) -> usize {
        match self {
            Self::Smart => 0,
            Self::Custom => 1,
            Self::Batch => 2,
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Smart => "zap",
            Self::Custom => "sliders-horizontal",
            Self::Batch => "layers",
        }
    }

    fn label(self) -> String {
        match self {
            Self::Smart => i18n::t("dl-mode-smart"),
            Self::Custom => i18n::t("dl-mode-custom"),
            Self::Batch => i18n::t("dl-mode-batch"),
        }
    }

    fn description(self) -> String {
        match self {
            Self::Smart => i18n::t("dl-mode-smart-desc"),
            Self::Custom => i18n::t("dl-mode-custom-desc"),
            Self::Batch => i18n::t("dl-mode-batch-desc"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WizardStep {
    Configure,
    Review,
}

impl WizardStep {
    fn index(self) -> usize {
        match self {
            Self::Configure => 0,
            Self::Review => 1,
        }
    }
}

#[derive(Clone, Debug)]
enum UnifiedStage {
    Entry,
    Inspecting {
        mode: DownloadMode,
        url: String,
        stage: usize,
        error: Option<String>,
    },
    Single(WizardStep),
    Batch,
}

pub(crate) enum SingleMediaOutcome {
    NotHandled,
    Handled,
    StartSmart {
        media: Box<Media>,
        profile: Box<profiles::DownloadProfile>,
    },
}

pub(crate) struct NewDownloadView {
    pub mode: DownloadMode,
    stage: UnifiedStage,
    closing: bool,
    selected_profile_id: String,
    single_url: Entity<InputState>,
    batch_links: Entity<EditorState>,
    batch_url_icons: Rc<RefCell<Vec<Option<SharedString>>>>,
    batch_url_colors: Rc<Cell<BatchUrlThemeColors>>,
    _batch_url_decs: LineDecorationCollection,
    batch_report: BatchUrlReport,
    batch_view: Option<Entity<BatchDownloadView>>,
    info_notice: String,

    pub media: Media,
    pub thumb: PathBuf,
    pub step: WizardStep,
    pub playlist_mode: PlaylistMode,
    pub playlist_selected: HashSet<usize>,
    pub playlist_thumbs: HashMap<usize, PathBuf>,
    pub playlist_thumb_requested: HashSet<usize>,
    pub format: usize,
    pub output: String,
    pub sub: String,
    /// Per-operation destination; never written back to a profile or the global settings.
    pub dest_choice: profiles::DestinationChoice,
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
    let p = Palette::for_app(cx);
    crate::widgets::droplist(
        id,
        label,
        options,
        None,
        true,
        false,
        px(260.),
        p,
        cx,
        apply,
    )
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
        .child(
            caption(label, p)
                .text_size(rem_px(11.5))
                .whitespace_normal(),
        )
        .child(control)
}

fn section_header(title: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .w_full()
        .flex_shrink_0()
        .pb(px(5.))
        .border_b_1()
        .border_color(p.line.opacity(0.7))
        .text_size(rem_px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text)
        .whitespace_normal()
        .child(title.into())
}

struct BatchEditorParts {
    editor: Entity<EditorState>,
    icons: Rc<RefCell<Vec<Option<SharedString>>>>,
    colors: Rc<Cell<BatchUrlThemeColors>>,
    decorations: LineDecorationCollection,
}

impl NewDownloadView {
    fn build_batch_editor(w: &mut Window, cx: &mut Context<Self>) -> BatchEditorParts {
        let p = Palette::for_app(cx);
        let icons: Rc<RefCell<Vec<Option<SharedString>>>> = Rc::new(RefCell::new(Vec::new()));
        let colors = Rc::new(Cell::new(BatchUrlThemeColors {
            accent: p.accent,
            bad: p.bad,
            dim: p.dim,
            text: p.text,
        }));
        let hl_colors = colors.clone();
        let dec_icons = icons.clone();
        let dec_colors = colors.clone();
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(w, cx)
                .line_number(true)
                .gutter_order([GutterColumn::Icons])
                .placeholder(i18n::t("batch-links-placeholder"));
            state.set_editor_style(batch_editor_style(p));
            state
        });
        let decorations = editor.update(cx, |ed, cx| {
            ed.set_highlighter_factory(
                Rc::new(move |_| Some(Box::new(BatchUrlHighlighter::new(hl_colors.clone())))),
                cx,
            );
            ed.set_highlighter("clipx-urls", cx);
            ed.create_line_decorations_collection(
                Rc::new(BatchUrlLineDecorations {
                    icons: dec_icons,
                    colors: dec_colors,
                }),
                cx,
            )
        });
        BatchEditorParts {
            editor,
            icons,
            colors,
            decorations,
        }
    }

    pub fn new_entry(
        mode: DownloadMode,
        prefill_url: Option<String>,
        prefill_from_clipboard: bool,
        screen: WeakEntity<Screen>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (tx, prefs) = {
            let c = cx.global::<AppController>();
            (c.tx.clone(), c.prefs.clone())
        };
        let initial_url = prefill_url.unwrap_or_default();
        let single_url = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(i18n::t("dl-url-placeholder"))
                .default_value(initial_url.clone())
        });
        let BatchEditorParts {
            editor: batch_links,
            icons: batch_url_icons,
            colors: batch_url_colors,
            decorations: batch_url_decs,
        } = Self::build_batch_editor(w, cx);
        let initial_report = if !initial_url.trim().is_empty() && mode == DownloadMode::Batch {
            batch_links.update(cx, |ed, cx| ed.set_value(initial_url.clone(), w, cx));
            *batch_url_icons.borrow_mut() = compute_line_icons(&initial_url);
            parse_batch_urls(&initial_url)
        } else {
            BatchUrlReport::default()
        };
        cx.subscribe_in(&single_url, w, |v, _, ev: &InputEvent, w, cx| match ev {
            InputEvent::PressEnter { .. } => {
                if matches!(v.stage, UnifiedStage::Entry) && v.mode != DownloadMode::Batch {
                    v.submit_entry(w, cx);
                }
            }
            InputEvent::Change => {
                v.error.clear();
                cx.notify();
            }
            _ => {}
        })
        .detach();
        cx.subscribe(&batch_links, |v, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let text = v.batch_links.read(cx).value().to_string();
                *v.batch_url_icons.borrow_mut() = compute_line_icons(&text);
                v.batch_report = parse_batch_urls(&text);
                v.error.clear();
                cx.notify();
            }
        })
        .detach();

        let initial_name = String::new();
        let name = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(i18n::t("placeholder-filename"))
                .default_value(initial_name)
        });
        let focus = cx.focus_handle();
        let view = Self {
            mode,
            stage: UnifiedStage::Entry,
            closing: false,
            selected_profile_id: prefs.active_profile().id.clone(),
            single_url,
            batch_links,
            batch_url_icons,
            batch_url_colors,
            _batch_url_decs: batch_url_decs,
            batch_report: initial_report,
            batch_view: None,
            info_notice: String::new(),
            media: Media::default(),
            thumb: PathBuf::new(),
            step: WizardStep::Configure,
            playlist_mode: PlaylistMode::Single,
            playlist_selected: HashSet::new(),
            playlist_thumbs: HashMap::new(),
            playlist_thumb_requested: HashSet::new(),
            format: 0,
            output: String::new(),
            sub: String::new(),
            dest_choice: profiles::DestinationChoice::ProfileDefault,
            organize_by_type: prefs.organize_by_type,
            name,
            error: String::new(),
            scroll: ScrollHandle::new(),
            focus,
            tx,
            screen,
        };
        if mode == DownloadMode::Batch {
            w.focus(&view.batch_links.read(cx).focus_handle(cx), cx);
        } else {
            w.focus(&view.single_url.read(cx).focus_handle(cx), cx);
        }
        let auto_paste = prefs.auto_paste_links;
        if prefill_from_clipboard && auto_paste && initial_url.is_empty() {
            view.prefill_from_clipboard_async(w, cx);
        }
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
        self.stage = UnifiedStage::Single(start_step);
        self.error.clear();
        self.organize_by_type = prefs.organize_by_type;
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.init_from_media(&prefs, w, cx);
        cx.notify();
    }

    fn resolve_selected_profile(&self, prefs: &Settings) -> profiles::DownloadProfile {
        prefs
            .profile_by_id(&self.selected_profile_id)
            .cloned()
            .unwrap_or_else(|| prefs.active_profile().clone())
    }

    fn apply_entry_request(
        &mut self,
        mode: DownloadMode,
        prefill_url: Option<String>,
        prefill_from_clipboard: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(bv) = self.batch_view.as_ref() {
            bv.update(cx, |v, _| v.cancel_active_inspection());
        }
        if matches!(self.stage, UnifiedStage::Inspecting { error: None, .. }) {
            let _ = self.tx.try_send(Request::Dismiss);
        }
        self.mode = mode;
        self.stage = UnifiedStage::Entry;
        self.error.clear();
        self.info_notice.clear();
        if let Some(url) = prefill_url {
            if mode == DownloadMode::Batch {
                let existing = self.batch_links.read(cx).value().to_string();
                let next = if existing.trim().is_empty() {
                    url
                } else if !existing.lines().any(|l| l.trim() == url.trim()) {
                    format!("{}\n{}", existing.trim_end(), url.trim())
                } else {
                    existing
                };
                self.set_batch_text(next, w, cx);
            } else {
                self.single_url.update(cx, |s, cx| s.set_value(url, w, cx));
            }
        } else if prefill_from_clipboard {
            let auto_paste = cx
                .try_global::<AppController>()
                .is_none_or(|c| c.prefs.auto_paste_links);
            let empty = if mode == DownloadMode::Batch {
                self.batch_links.read(cx).value().trim().is_empty()
            } else {
                self.single_url.read(cx).value().trim().is_empty()
            };
            if auto_paste && empty {
                self.prefill_from_clipboard_async(w, cx);
            }
        }
        if mode == DownloadMode::Batch {
            w.focus(&self.batch_links.read(cx).focus_handle(cx), cx);
        } else {
            w.focus(&self.single_url.read(cx).focus_handle(cx), cx);
        }
        cx.notify();
    }

    fn set_batch_text(&mut self, text: String, w: &mut Window, cx: &mut Context<Self>) {
        self.batch_links
            .update(cx, |ed, cx| ed.set_value(text.clone(), w, cx));
        *self.batch_url_icons.borrow_mut() = compute_line_icons(&text);
        self.batch_report = parse_batch_urls(&text);
    }

    fn prefill_from_clipboard_async(&self, w: &mut Window, cx: &mut Context<Self>) {
        let auto_paste = cx
            .try_global::<AppController>()
            .is_none_or(|c| c.prefs.auto_paste_links);
        if !auto_paste {
            return;
        }
        let Some(read) = clipboard::read(cx, false) else {
            return;
        };
        cx.spawn_in(w, async move |this, cx| {
            let Some(raw) = read.await else { return };
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                return;
            }
            let _ = this.update_in(cx, |v, w, cx| {
                let still_enabled = cx
                    .try_global::<AppController>()
                    .is_none_or(|c| c.prefs.auto_paste_links);
                if !still_enabled || !matches!(v.stage, UnifiedStage::Entry) {
                    return;
                }
                if v.mode == DownloadMode::Batch {
                    if v.batch_links.read(cx).value().trim().is_empty() {
                        let report = parse_batch_urls(&trimmed);
                        if report.has_valid() {
                            v.set_batch_text(report.valid_urls.join("\n"), w, cx);
                            cx.notify();
                        }
                    }
                } else if clipx_downloader::valid(&trimmed)
                    && v.single_url.read(cx).value().trim().is_empty()
                {
                    v.single_url.update(cx, |s, cx| s.set_value(trimmed, w, cx));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn paste_single_from_clipboard(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(read) = clipboard::read(cx, false) else {
            return;
        };
        cx.spawn_in(w, async move |this, cx| {
            let Some(raw) = read.await else { return };
            let trimmed = raw.trim().to_owned();
            let _ = this.update_in(cx, |v, w, cx| {
                if trimmed.is_empty() {
                    v.error = i18n::t("dl-clipboard-unavailable");
                    cx.notify();
                    return;
                }
                if !clipx_downloader::valid(&trimmed) {
                    v.single_url.update(cx, |s, cx| s.set_value(trimmed, w, cx));
                    v.error = i18n::t("dl-url-invalid");
                    cx.notify();
                    return;
                }
                v.single_url.update(cx, |s, cx| s.set_value(trimmed, w, cx));
                v.error.clear();
                cx.notify();
            });
        })
        .detach();
    }

    fn paste_batch_from_clipboard(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let existing = self.batch_links.read(cx).value().to_string();
        let Some(read) = clipboard::read(cx, false) else {
            return;
        };
        cx.spawn_in(w, async move |this, cx| {
            let Some(raw) = read.await else { return };
            let clip = raw.trim().to_owned();
            if clip.is_empty() {
                let _ = this.update_in(cx, |v, _, cx| {
                    v.error = i18n::t("dl-clipboard-unavailable");
                    cx.notify();
                });
                return;
            }
            let combined = if existing.trim().is_empty() {
                clip
            } else {
                format!("{}\n{clip}", existing.trim_end())
            };
            let _ = this.update_in(cx, |v, w, cx| {
                v.set_batch_text(combined, w, cx);
                v.error.clear();
                cx.notify();
            });
        })
        .detach();
    }

    fn clear_single_url(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.single_url
            .update(cx, |s, cx| s.set_value(String::new(), w, cx));
        self.error.clear();
        cx.notify();
    }

    fn clear_batch_urls(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.set_batch_text(String::new(), w, cx);
        self.error.clear();
        cx.notify();
    }

    fn set_mode(&mut self, next: DownloadMode, w: &mut Window, cx: &mut Context<Self>) {
        if self.mode == next {
            return;
        }
        let prev = self.mode;
        self.mode = next;
        self.error.clear();
        self.info_notice.clear();

        if next == DownloadMode::Batch && prev != DownloadMode::Batch {
            // Preserve existing multi-line batch URLs; only seed Batch when empty or single-line.
            let single = self.single_url.read(cx).value().trim().to_owned();
            let batch_text = self.batch_links.read(cx).value().to_string();
            let non_empty_lines = batch_text.lines().filter(|l| !l.trim().is_empty()).count();
            if !single.is_empty() && non_empty_lines == 0 {
                self.set_batch_text(single, w, cx);
            }
            w.focus(&self.batch_links.read(cx).focus_handle(cx), cx);
        } else if prev == DownloadMode::Batch && next != DownloadMode::Batch {
            // Never silently discard multiple URLs when moving back to Smart/Custom.
            let batch_valid = self.batch_report.valid_urls.clone();
            if self.single_url.read(cx).value().trim().is_empty()
                && let Some(first) = batch_valid.first()
            {
                self.single_url
                    .update(cx, |s, cx| s.set_value(first.clone(), w, cx));
            }
            w.focus(&self.single_url.read(cx).focus_handle(cx), cx);
        }
        cx.notify();
    }

    fn start_single_inspect(&mut self, mode: DownloadMode, url: String, cx: &mut Context<Self>) {
        if mode == DownloadMode::Smart {
            let duplicate = cx
                .try_global::<AppController>()
                .is_some_and(|c| is_duplicate_active(&c.jobs, &url));
            if duplicate {
                self.error = i18n::t("dl-url-duplicate");
                self.stage = UnifiedStage::Entry;
                cx.notify();
                return;
            }
        }
        self.mode = mode;
        self.error.clear();
        self.info_notice.clear();
        self.stage = UnifiedStage::Inspecting {
            mode,
            url: url.clone(),
            stage: 0,
            error: None,
        };
        let _ = self.tx.try_send(Request::Inspect(url));
        cx.notify();
    }

    fn submit_entry(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            DownloadMode::Smart | DownloadMode::Custom => {
                let raw = self.single_url.read(cx).value().trim().to_owned();
                if raw.is_empty() || !clipx_downloader::valid(&raw) {
                    self.error = i18n::t("dl-url-invalid");
                    w.focus(&self.single_url.read(cx).focus_handle(cx), cx);
                    cx.notify();
                    return;
                }
                self.start_single_inspect(self.mode, raw, cx);
            }
            DownloadMode::Batch => {
                if !self.batch_report.has_valid() {
                    self.error = i18n::t("dl-url-invalid");
                    cx.notify();
                    return;
                }
                let valid = self.batch_report.valid_urls.clone();
                let screen_weak = self.screen.clone();
                let bv = self
                    .batch_view
                    .get_or_insert_with(|| {
                        cx.new(|cx| BatchDownloadView::new_embedded(screen_weak, cx))
                    })
                    .clone();
                bv.update(cx, |v, cx| {
                    v.start_from_urls(&valid, cx);
                });
                self.error.clear();
                self.info_notice.clear();
                self.stage = UnifiedStage::Batch;
                cx.notify();
            }
        }
    }

    fn init_from_media(&mut self, prefs: &Settings, w: &mut Window, cx: &mut Context<Self>) {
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
        self.apply_profile_defaults(prefs);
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

    /// Seeds this operation's options from the selected profile. Everything stays
    /// editable afterwards without touching the profile.
    fn apply_profile_defaults(&mut self, prefs: &Settings) {
        let profile = self.resolve_selected_profile(prefs);
        let has = |audio: bool| self.media.formats.iter().any(|f| f.audio == audio);
        let audio =
            !has(false) || (profile.media_type == profiles::ProfileMediaType::Audio && has(true));
        self.sub = profile
            .download_subtitles
            .then(|| {
                profile
                    .subtitle_lang
                    .split(',')
                    .map(str::trim)
                    .find(|lang| self.media.subs.iter().any(|sub| sub == lang))
            })
            .flatten()
            .map(str::to_owned)
            .unwrap_or_default();
        self.organize_by_type = match profile.effective_organize_mode() {
            profiles::OrganizeMode::Enabled => true,
            profiles::OrganizeMode::Disabled => false,
            profiles::OrganizeMode::InheritGlobal => prefs.organize_by_type,
        };
        self.choose_default(audio, prefs);
    }

    fn choose_default(&mut self, audio: bool, prefs: &Settings) {
        let profile = self.resolve_selected_profile(prefs);
        self.format = ((profile.media_type == profiles::ProfileMediaType::Audio) == audio)
            .then(|| clipx_downloader::media::choose_format_for_profile(&self.media, &profile).ok())
            .flatten()
            .or_else(|| clipx_downloader::media::choose_format(&self.media, prefs, audio))
            .unwrap_or_default();
        self.default_output(prefs);
    }

    fn default_output(&mut self, prefs: &Settings) {
        let preferred = self.resolve_selected_profile(prefs).output_format;
        if let Some(f) = self.media.formats.get(self.format) {
            self.output = if clipx_downloader::media::output_options(f).contains(&preferred) {
                preferred
            } else {
                clipx_downloader::media::default_output_for(f, prefs)
            };
        }
    }

    fn close_window(&mut self, w: &mut Window, cx: &mut App) {
        self.closing = true;
        if let Some(bv) = self.batch_view.as_ref() {
            bv.update(cx, |v, _| v.cancel_active_inspection());
        }
        if matches!(self.stage, UnifiedStage::Inspecting { error: None, .. }) {
            let _ = self.tx.try_send(Request::Dismiss);
        }
        self.stage = UnifiedStage::Entry;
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
                    v.dest_choice = profiles::DestinationChoice::Custom(path);
                    v.error.clear();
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

    fn reset_destination(&mut self) {
        self.dest_choice = profiles::DestinationChoice::ProfileDefault;
        self.error.clear();
    }

    /// Effective root folder for this operation: the custom folder picked in this window,
    /// or the selected profile's default destination.
    fn destination_root(&self, prefs: &Settings) -> Result<PathBuf, profiles::DestinationError> {
        let profile = self.resolve_selected_profile(prefs);
        self.dest_choice
            .effective_root(prefs, &profile, &clipx_platform::default_downloads_dir())
    }

    /// Display label and warning state for the destination picker.
    fn destination_label(&self, prefs: &Settings, cx: &App) -> (String, bool) {
        match self.destination_root(prefs) {
            Ok(root) => {
                let warn = cx
                    .try_global::<AppController>()
                    .and_then(|c| c.dest_status_cache.get(&root))
                    .is_some_and(|st| !st.is_ok());
                (root.display().to_string(), warn)
            }
            Err(_) => (i18n::t("profile-dest-empty"), true),
        }
    }

    fn destination_picker(&self, id_prefix: &str, p: Palette, cx: &Context<Self>) -> Div {
        let prefs = cx.global::<AppController>().prefs.clone();
        let (label, warn) = self.destination_label(&prefs, cx);
        crate::widgets::destination_picker(
            id_prefix,
            label,
            warn,
            self.dest_choice.is_custom(),
            p,
            cx,
            |v: &mut Self, _, _| v.reset_destination(),
            |v: &mut Self, w, cx| v.pick_folder(w, cx),
        )
    }

    fn resolve_destination(
        &self,
        prefs: &Settings,
        kind: MediaKind,
        playlist: bool,
        name: &str,
    ) -> Result<PathBuf, profiles::DestinationError> {
        let root = self.destination_root(prefs)?;
        let fallback = clipx_platform::default_downloads_dir();
        Ok(clipx_core::profiles::resolve_download_destination(
            prefs,
            &fallback,
            None,
            Some(&root),
            Some(self.organize_by_type),
            kind,
            playlist.then_some(name),
        )
        .map(|(_, eff)| eff)
        .unwrap_or(root))
    }

    fn enqueue_custom(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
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
        let Ok(folder) = self.resolve_destination(&prefs, temp_job.media_kind(), playlist, &name)
        else {
            self.error = i18n::t("profile-dest-empty");
            self.step = WizardStep::Configure;
            cx.notify();
            return;
        };
        self.closing = true;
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
        let screen = self.screen.clone();
        let main_win = cx.global::<AppController>().window;
        if let Some(mw) = main_win {
            cx.defer(move |cx| {
                let _ = mw.update(cx, |_, mw, cx| {
                    let _ = screen.update(cx, |s, cx| {
                        s.page(Page::Downloads, mw, cx);
                    });
                });
            });
        }
        self.close_window(w, cx);
    }

    fn advance(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        match self.stage.clone() {
            UnifiedStage::Entry => self.submit_entry(w, cx),
            UnifiedStage::Inspecting { .. } => {}
            UnifiedStage::Single(WizardStep::Configure) => {
                let (playlist, _, _, sel_count) = self.effective_playlist_spec();
                if playlist && self.playlist_mode == PlaylistMode::Selected && sel_count == 0 {
                    self.error = i18n::t("empty-playlists-title");
                    cx.notify();
                    return;
                }
                self.error.clear();
                self.step = WizardStep::Review;
                self.stage = UnifiedStage::Single(WizardStep::Review);
                self.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
            UnifiedStage::Single(WizardStep::Review) => self.enqueue_custom(w, cx),
            UnifiedStage::Batch => {
                if let Some(bv) = self.batch_view.clone() {
                    let submitted = bv.update(cx, |v, cx| v.advance_embedded(cx));
                    if submitted {
                        self.close_window(w, cx);
                    } else {
                        cx.notify();
                    }
                }
            }
        }
    }

    fn go_back(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.error.clear();
        self.info_notice.clear();
        match self.stage.clone() {
            UnifiedStage::Entry => {}
            UnifiedStage::Inspecting { error, .. } => {
                if error.is_none() {
                    let _ = self.tx.try_send(Request::Dismiss);
                }
                self.stage = UnifiedStage::Entry;
                w.focus(&self.single_url.read(cx).focus_handle(cx), cx);
            }
            UnifiedStage::Single(WizardStep::Review) => {
                self.step = WizardStep::Configure;
                self.stage = UnifiedStage::Single(WizardStep::Configure);
                self.scroll.set_offset(point(px(0.), px(0.)));
            }
            UnifiedStage::Single(WizardStep::Configure) => {
                self.mode = DownloadMode::Custom;
                self.stage = UnifiedStage::Entry;
                w.focus(&self.single_url.read(cx).focus_handle(cx), cx);
            }
            UnifiedStage::Batch => {
                if let Some(bv) = self.batch_view.clone() {
                    let to_entry = bv.update(cx, |v, cx| v.go_back_embedded(cx));
                    if to_entry {
                        self.mode = DownloadMode::Batch;
                        self.stage = UnifiedStage::Entry;
                        w.focus(&self.batch_links.read(cx).focus_handle(cx), cx);
                    }
                }
            }
        }
        cx.notify();
    }

    fn step_indicator(&self, p: Palette) -> Div {
        let current = self.step.index();
        let steps = [
            (0usize, i18n::t("wizard-step-configure")),
            (1usize, i18n::t("wizard-step-review")),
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
                .text_size(rem_px(11.))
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
                            .text_size(rem_px(12.5))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active || done { p.text } else { p.dim })
                            .child(label),
                    ),
            );
            if ix < 1 {
                bar = bar.child(div().flex_1().h(px(1.)).bg(if done {
                    p.ok.opacity(0.5)
                } else {
                    p.line
                }));
            }
        }
        bar
    }

    fn media_summary_card(&self, p: Palette) -> Stateful<Div> {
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
        let card_style = crate::media_slot::MediaSlotSize::Feature.style();
        let fallback_glyph = if m.playlist { "list-video" } else { "film" };
        crate::media_slot::media_slot_list_row_interactive(
            "dl-media-summary",
            card_style,
            false,
            false,
            p,
        )
        .border_t_1()
        .child(crate::media_slot::full_bleed_thumbnail(
            &self.thumb,
            fallback_glyph,
            card_style,
            p,
        ))
        .child(crate::media_slot::media_slot_content(
            card_style,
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
                        .line_clamp(2)
                        .text_size(rem_px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(m.title.clone()),
                )
                .when(!meta_parts.is_empty(), |d| {
                    d.child(caption(meta_parts.join("  ·  "), p).truncate())
                }),
            None,
        ))
    }

    fn render_configure_step(&self, p: Palette, cx: &Context<Self>) -> Div {
        let m = &self.media;
        let f = &m.formats[self.format];
        let mut body = vblock().gap_5().child(self.media_summary_card(p));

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
                                .h(rem_px(32.))
                                .px(px(8.))
                                .justify_center()
                                .rounded(px(6.))
                                .cursor_pointer()
                                .border_1()
                                .border_color(if active { p.accent } else { p.line })
                                .bg(if active { p.selected } else { p.rail })
                                .text_size(rem_px(12.))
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
                                            .text_size(rem_px(11.5))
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
                                            .text_size(rem_px(11.5))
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
                            .id("wiz-pl-scroll")
                            .flex()
                            .flex_col()
                            .w_full()
                            .flex_shrink_0()
                            .max_h(px(236.))
                            .border_t_1()
                            .border_color(p.line.opacity(0.55))
                            .overflow_y_scrollbar()
                            .children(m.entries.iter().map(|entry| {
                                let idx = entry.index;
                                let unavail = entry.unavailable;
                                let checked = !unavail && self.playlist_selected.contains(&idx);
                                let row_style = crate::media_slot::MediaSlotSize::Dense.style();
                                let thumb_path = self
                                    .playlist_thumbs
                                    .get(&idx)
                                    .map(PathBuf::as_path)
                                    .unwrap_or_else(|| std::path::Path::new(""));
                                let thumb_el = crate::media_slot::full_bleed_thumbnail(
                                    thumb_path,
                                    if unavail { "eye-off" } else { "film" },
                                    row_style,
                                    p,
                                );
                                let checkbox = div()
                                    .size(px(16.))
                                    .flex_shrink_0()
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(if checked { p.accent } else { p.line_active })
                                    .bg(if checked {
                                        p.accent
                                    } else {
                                        gpui::transparent_black()
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(checked, |d| {
                                        d.child(icon("check").size(px(11.)).text_color(p.ink))
                                    })
                                    .when(unavail, |d| {
                                        d.child(icon("ban").size(px(10.)).text_color(p.dim))
                                    });
                                crate::media_slot::media_slot_list_row_interactive(
                                    SharedString::from(format!("wiz-pl-item-{idx}")),
                                    row_style,
                                    checked,
                                    !unavail,
                                    p,
                                )
                                .when(!unavail, |d| {
                                    d.on_click(cx.listener(move |v, _, _, cx| {
                                        if !v.playlist_selected.remove(&idx) {
                                            v.playlist_selected.insert(idx);
                                        }
                                        cx.notify();
                                    }))
                                })
                                .when(unavail, |d| d.opacity(0.55))
                                .child(thumb_el)
                                .child(
                                    crate::media_slot::media_slot_content(
                                        row_style,
                                        row()
                                            .flex_1()
                                            .min_w_0()
                                            .gap(px(8.))
                                            .items_center()
                                            .child(caption(format!("{idx:02}"), p).flex_shrink_0())
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .gap(px(1.))
                                                    .child(
                                                        div()
                                                            .truncate()
                                                            .text_size(rem_px(12.5))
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
                                                            .text_size(rem_px(10.5))
                                                            .text_color(p.bad),
                                                        )
                                                    })
                                                    .when(entry.duration > 0 && !unavail, |d| {
                                                        d.child(
                                                            caption(
                                                                library::time(entry.duration),
                                                                p,
                                                            )
                                                            .text_size(rem_px(11.)),
                                                        )
                                                    }),
                                            ),
                                        Some(checkbox.into_any_element()),
                                    ),
                                )
                            })),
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
                        .h(rem_px(32.))
                        .justify_center()
                        .gap(px(6.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(if active { p.accent } else { p.line })
                        .bg(if active { p.selected } else { p.rail })
                        .text_size(rem_px(12.5))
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
                    .min_h(rem_px(32.))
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
                self.destination_picker("wiz", p, cx),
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
                                    .text_size(rem_px(12.5))
                                    .text_color(p.text)
                                    .whitespace_normal()
                                    .child(i18n::t("pref-organize-by-type")),
                            )
                            .child(
                                caption(i18n::t("pref-organize-by-type-info"), p)
                                    .text_size(rem_px(11.))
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
                        .font_family(mono_font(cx))
                        .text_size(rem_px(12.5))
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
            match &dest {
                Ok(dest) => dest.display().to_string(),
                Err(_) => i18n::t("profile-dest-empty"),
            },
        ));
        if let Some(bytes) = f.bytes {
            card = card.child(review_row(
                i18n::t("wizard-review-size"),
                format!("≈ {}", i18n::fmt_bytes(bytes)),
            ));
        }
        let review_style = crate::media_slot::MediaSlotSize::Compact.style();
        let review_glyph = if self.media.playlist {
            "list-video"
        } else {
            "film"
        };
        vblock()
            .gap_4()
            .child(
                crate::media_slot::media_slot_list_row_interactive(
                    "dl-review-summary",
                    review_style,
                    false,
                    false,
                    p,
                )
                .border_t_1()
                .child(crate::media_slot::full_bleed_thumbnail(
                    &self.thumb,
                    review_glyph,
                    review_style,
                    p,
                ))
                .child(crate::media_slot::media_slot_content(
                    review_style,
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(rem_px(14.))
                                .truncate()
                                .child(name),
                        )
                        .child(caption(self.media.title.clone(), p).truncate()),
                    None,
                )),
            )
            .child(card)
    }

    fn render_segmented_control(&self, p: Palette, reduce: bool, cx: &Context<Self>) -> Div {
        let active_idx = self.mode.index();
        let modes = [
            DownloadMode::Smart,
            DownloadMode::Custom,
            DownloadMode::Batch,
        ];
        let mut buttons = row().relative().w_full().h(rem_px(36.)).items_center();
        for mode in modes {
            let selected = self.mode == mode;
            let id = match mode {
                DownloadMode::Smart => "dl-seg-smart",
                DownloadMode::Custom => "dl-seg-custom",
                DownloadMode::Batch => "dl-seg-batch",
            };
            buttons = buttons.child(
                row()
                    .id(id)
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(px(7.))
                    .px_3()
                    .justify_center()
                    .items_center()
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_size(rem_px(13.))
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if selected { p.text } else { p.dim })
                    .when(!selected, |d| {
                        d.hover(|h| h.bg(p.hover.opacity(0.6)).text_color(p.text))
                    })
                    .on_click(cx.listener(move |v, _, w, cx| v.set_mode(mode, w, cx)))
                    .child(
                        icon(mode.icon())
                            .size(px(14.))
                            .flex_shrink_0()
                            .text_color(if selected { p.accent } else { p.dim }),
                    )
                    .child(div().truncate().child(mode.label())),
            );
        }

        div()
            .w_full()
            .flex_shrink_0()
            .p(px(4.))
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .bg(p.rail)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(rem_px(36.))
                    .child(
                        div()
                            .absolute()
                            .top(px(0.))
                            .bottom(px(0.))
                            .w(relative(1.0 / 3.0))
                            .rounded(px(7.))
                            .bg(p.elevated)
                            .border_1()
                            .border_color(p.line)
                            .shadow_sm()
                            .with_spring(
                                "dl-mode-pill",
                                section_spring(active_idx as f32 / 3.0, reduce),
                                |d, x| d.left(relative(x)),
                            ),
                    )
                    .child(buttons),
            )
    }

    fn render_entry_body(
        &mut self,
        p: Palette,
        reduce: bool,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let single_val = self.single_url.read(cx).value().to_string();
        let single_empty = single_val.trim().is_empty();
        let single_focused = self.single_url.read(cx).focus_handle(cx).is_focused(w);
        let detected = detect_platform(&single_val);
        let batch_valid = self.batch_report.valid_urls.len();
        let batch_invalid = self.batch_report.invalid_lines.len();
        let batch_dup = self.batch_report.duplicate_lines.len();
        let batch_trunc = self.batch_report.truncated_count;
        let batch_empty = self.batch_links.read(cx).value().trim().is_empty();

        // Keep Batch URL editor colors synced with the active theme on every render.
        self.batch_url_colors.set(BatchUrlThemeColors {
            accent: p.accent,
            bad: p.bad,
            dim: p.dim,
            text: p.text,
        });
        let ed_style = batch_editor_style(p);
        self.batch_links.update(cx, |ed, _| {
            ed.set_editor_style(ed_style);
        });

        let mut body = col()
            .flex_1()
            .min_h_0()
            .w_full()
            .gap(px(16.))
            .child(self.render_segmented_control(p, reduce, cx));

        if self.mode == DownloadMode::Batch {
            let batch_toolbar = row()
                .w_full()
                .flex_shrink_0()
                .justify_between()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(rem_px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_secondary)
                        .child(i18n::t("batch-links-label")),
                )
                .child(
                    row()
                        .gap(px(6.))
                        .flex_shrink_0()
                        .items_center()
                        .child(crate::widgets::with_tooltip(
                            "tip-dl-batch-paste",
                            i18n::t("tip-paste-url"),
                            Button::new("dl-batch-paste")
                                .small()
                                .outline()
                                .h(rem_px(28.))
                                .icon(icon("clipboard-paste").size(px(13.)))
                                .label(i18n::t("dl-btn-paste"))
                                .on_click(
                                    cx.listener(|v, _, w, cx| v.paste_batch_from_clipboard(w, cx)),
                                ),
                        ))
                        .child(
                            Button::new("dl-batch-clear")
                                .small()
                                .ghost()
                                .h(rem_px(28.))
                                .disabled(batch_empty)
                                .icon(icon("x").size(px(13.)))
                                .label(i18n::t("dl-btn-clear"))
                                .on_click(cx.listener(|v, _, w, cx| v.clear_batch_urls(w, cx))),
                        ),
                );

            let editor_box = div()
                .flex_1()
                .min_h(px(150.))
                .w_full()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .border_1()
                .border_color(if !self.error.is_empty() {
                    p.bad
                } else {
                    p.line
                })
                .bg(p.input_bg)
                .overflow_hidden()
                .child(
                    div()
                        .size_full()
                        .font_family(primary_font(cx))
                        .text_size(rem_px(13.))
                        .line_height(rem_px(26.))
                        .text_color(p.text)
                        .child(
                            BaseEditor::new(&self.batch_links).with_line_number_renderer(
                                NoLineNumbers {
                                    icons: self.batch_url_icons.clone(),
                                },
                            ),
                        ),
                );

            let status_pills = row()
                .w_full()
                .flex_shrink_0()
                .gap(px(8.))
                .items_center()
                .flex_wrap()
                .text_size(rem_px(11.5))
                .child(
                    row()
                        .gap(px(6.))
                        .items_center()
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(6.))
                        .bg(if batch_valid > 0 {
                            p.ok.opacity(0.14)
                        } else {
                            p.hover
                        })
                        .border_1()
                        .border_color(if batch_valid > 0 {
                            p.ok.opacity(0.32)
                        } else {
                            p.line
                        })
                        .text_color(if batch_valid > 0 { p.ok } else { p.dim })
                        .font_weight(FontWeight::MEDIUM)
                        .child(div().size(px(6.)).rounded_full().bg(if batch_valid > 0 {
                            p.ok
                        } else {
                            p.dim
                        }))
                        .child(i18n::t_args(
                            "batch-count-valid",
                            &[("count", batch_valid.into())],
                        )),
                )
                .when(batch_invalid > 0, |r| {
                    r.child(
                        div()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(p.bad.opacity(0.12))
                            .text_color(p.bad)
                            .child(i18n::t_args(
                                "batch-count-invalid",
                                &[("count", batch_invalid.into())],
                            )),
                    )
                })
                .when(batch_dup > 0, |r| {
                    r.child(
                        div()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(p.warn.opacity(0.12))
                            .text_color(p.warn)
                            .child(i18n::t_args(
                                "batch-count-duplicate",
                                &[("count", batch_dup.into())],
                            )),
                    )
                })
                .when(batch_trunc > 0, |r| {
                    r.child(
                        div()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(p.warn.opacity(0.12))
                            .text_color(p.warn)
                            .child(i18n::t_args(
                                "batch-count-truncated",
                                &[
                                    ("count", batch_trunc.into()),
                                    ("max", MAX_BATCH_URLS.into()),
                                ],
                            )),
                    )
                });

            body = body.child(
                col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .gap(px(8.))
                    .child(batch_toolbar)
                    .child(editor_box)
                    .child(status_pills),
            );
        } else {
            let leading_icon = match detected {
                Some(info) => div()
                    .size(px(22.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::default()
                            .path(info.icon_path)
                            .size(px(18.))
                            .text_color(platform_logo_color(info.icon_path, p)),
                    ),
                None => div()
                    .size(px(22.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon("link").size(px(16.)).text_color(p.dim)),
            };

            let input_box = row()
                .id("dl-single-url-box")
                .w_full()
                .h(rem_px(42.))
                .flex_shrink_0()
                .px(px(10.))
                .gap(px(8.))
                .items_center()
                .rounded(px(8.))
                .bg(p.input_bg)
                .border_1()
                .border_color(if !self.error.is_empty() {
                    p.bad
                } else if single_focused {
                    p.accent
                } else {
                    p.line
                })
                .when(self.error.is_empty() && !single_focused, |d| {
                    d.hover(|h| h.border_color(p.dim))
                })
                .child(leading_icon)
                .child(
                    div().flex_1().min_w_0().child(clipboard::input(
                        &self.single_url,
                        Input::new(&self.single_url)
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false),
                    )),
                )
                .when(!single_empty, |d| {
                    d.child(crate::widgets::with_tooltip(
                        "tip-dl-single-clear",
                        i18n::t("dl-btn-clear"),
                        tool_plain("dl-single-clear", "x")
                            .on_click(cx.listener(|v, _, w, cx| v.clear_single_url(w, cx))),
                    ))
                })
                .child(crate::widgets::with_tooltip(
                    "tip-dl-single-paste",
                    i18n::t("tip-paste-url"),
                    tool_plain("dl-single-paste", "clipboard-paste")
                        .on_click(cx.listener(|v, _, w, cx| v.paste_single_from_clipboard(w, cx))),
                ));

            body = body.child(input_box);

            if self.mode == DownloadMode::Smart {
                let prefs = cx.global::<AppController>().prefs.clone();
                let selected_prof = self.resolve_selected_profile(&prefs);
                if self.selected_profile_id != selected_prof.id {
                    self.selected_profile_id = selected_prof.id.clone();
                }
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
                let selected_idx = profile_ids.iter().position(|id| id == &selected_prof.id);
                let summary_cols = crate::profiles_window::profile_summary_columns(&selected_prof);

                let profile_dropdown = crate::widgets::droplist_minimal(
                    "dl-smart-profile-dd",
                    selected_prof.name.clone(),
                    profile_labels,
                    selected_idx,
                    true,
                    false,
                    px(260.),
                    p,
                    cx,
                    move |v, i, _, cx| {
                        if let Some(id) = profile_ids.get(i).cloned() {
                            v.selected_profile_id = id;
                            let prefs = cx.global::<AppController>().prefs.clone();
                            v.apply_profile_defaults(&prefs);
                            cx.notify();
                        }
                    },
                );

                let summary_row = row().w_full().px_4().py(px(11.)).gap_4().children(
                    summary_cols.into_iter().map(|(label, value)| {
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .font_family(secondary_font(cx))
                                    .text_size(rem_px(11.))
                                    .text_color(p.dim)
                                    .truncate()
                                    .child(label),
                            )
                            .child(
                                div()
                                    .text_size(rem_px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .truncate()
                                    .child(value),
                            )
                    }),
                );

                let dest_row = col()
                    .w_full()
                    .px_4()
                    .py(px(9.))
                    .gap(px(7.))
                    .child(
                        div()
                            .font_family(secondary_font(cx))
                            .text_size(rem_px(11.))
                            .text_color(p.dim)
                            .child(i18n::t("dl-smart-destination")),
                    )
                    .child(self.destination_picker("dl-smart", p, cx));

                let profile_card = div()
                    .w_full()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(p.line.opacity(0.78))
                    .bg(p.rail)
                    .overflow_hidden()
                    .child(div().w_full().px_2().py(px(6.)).child(profile_dropdown))
                    .child(div().w_full().h(px(1.)).bg(p.line.opacity(0.5)))
                    .child(summary_row)
                    .child(div().w_full().h(px(1.)).bg(p.line.opacity(0.5)))
                    .child(dest_row);

                let manage_link = row()
                    .id("dl-manage-profiles")
                    .flex_shrink_0()
                    .h(rem_px(22.))
                    .px(px(6.))
                    .gap(px(4.))
                    .items_center()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .text_size(rem_px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.dim)
                    .hover(|d| d.bg(p.hover).text_color(p.text))
                    .on_click(|_, _, cx| {
                        crate::profiles_window::open_profiles_window(cx);
                    })
                    .child(i18n::t("profile-manage"))
                    .child(icon("external-link").size(px(11.5)).flex_shrink_0());

                body = body.child(
                    col()
                        .w_full()
                        .flex_shrink_0()
                        .gap(px(7.))
                        .child(crate::panel::settings_section_header(
                            i18n::t("dl-profile-section"),
                            Some(manage_link.into_any_element()),
                            p,
                            cx,
                        ))
                        .child(profile_card),
                );
            }
        }

        // Contextual description card for Custom/Batch (Smart mode displays its profile summary and caption).
        if self.mode != DownloadMode::Smart {
            body = body.child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .px_3()
                    .py(px(10.))
                    .gap(px(10.))
                    .items_start()
                    .rounded(px(8.))
                    .bg(p.rail)
                    .border_1()
                    .border_color(p.line)
                    .child(
                        icon(self.mode.icon())
                            .size(px(15.))
                            .mt(px(2.))
                            .flex_shrink_0()
                            .text_color(p.accent),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(secondary_font(cx))
                            .text_size(rem_px(12.))
                            .line_height(rem_px(17.))
                            .text_color(p.text_secondary)
                            .whitespace_normal()
                            .child(self.mode.description()),
                    ),
            );
        }

        // Info notice when extra Batch URLs are safely preserved in background
        if self.mode != DownloadMode::Batch && batch_valid > 1 {
            body = body.child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .px_3()
                    .py(px(8.))
                    .gap(px(8.))
                    .items_center()
                    .rounded(px(8.))
                    .bg(p.info.opacity(0.10))
                    .border_1()
                    .border_color(p.info.opacity(0.28))
                    .child(
                        icon("info")
                            .size(px(14.))
                            .flex_shrink_0()
                            .text_color(p.info),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(rem_px(12.))
                            .text_color(p.text)
                            .child(i18n::t_args(
                                "dl-batch-preserved",
                                &[("count", batch_valid.into())],
                            )),
                    ),
            );
        }

        body
    }

    fn render_inspecting_body(&self, p: Palette, cx: &Context<Self>) -> Div {
        let UnifiedStage::Inspecting {
            mode,
            ref url,
            stage,
            ref error,
        } = self.stage
        else {
            return div();
        };
        let error = error.as_deref();
        let info = detect_platform(url);
        let domain = clipx_downloader::url_host(url).unwrap_or_default();
        let is_pl = is_playlist_url(url);
        let failed = error.is_some();
        let stages: Vec<(&'static str, usize)> = if is_pl {
            vec![
                ("meta-stage-platform", 0),
                ("meta-stage-metadata", 1),
                ("meta-stage-formats", 2),
                ("meta-stage-playlist", 3),
            ]
        } else {
            vec![
                ("meta-stage-platform", 0),
                ("meta-stage-metadata", 1),
                ("meta-stage-formats", 2),
                ("meta-stage-prepare", 3),
            ]
        };

        let desc_key = match mode {
            DownloadMode::Smart => "dl-loading-desc-smart",
            DownloadMode::Custom => "dl-loading-desc-custom",
            DownloadMode::Batch => "dl-loading-desc-batch",
        };

        // 1. Platform identification (authentic brand colors in a discrete rounded badge)
        let platform_row = row()
            .w_full()
            .flex_shrink_0()
            .gap(px(12.))
            .items_center()
            .child(platform_logo_badge(info.map(|i| i.icon_path), 40., 22., p))
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(rem_px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .truncate()
                            .child(
                                info.map(|i| i.name.to_string())
                                    .unwrap_or_else(|| i18n::t("meta-media-fallback")),
                            ),
                    )
                    .when(!domain.is_empty(), |c| {
                        c.child(
                            caption(domain, p)
                                .font_family(secondary_font(cx))
                                .text_size(rem_px(12.))
                                .truncate(),
                        )
                    }),
            );

        // 5. Real processing stage list (Completed / Active / Pending / Failed)
        let stage_rows =
            col()
                .w_full()
                .flex_shrink_0()
                .gap(px(10.))
                .children(stages.into_iter().map(|(key, idx)| {
                    let is_done = stage > idx && !(failed && stage == idx);
                    let is_failed = failed && stage == idx;
                    let is_active = !failed && stage == idx;

                    let indicator: AnyElement = if is_failed {
                        icon("circle-alert")
                            .size(px(15.))
                            .text_color(p.bad)
                            .into_any_element()
                    } else if is_done {
                        icon("check")
                            .size(px(15.))
                            .text_color(p.ok)
                            .into_any_element()
                    } else if is_active {
                        crate::motion::spinner(
                            icon("loader-circle").size(px(12.25)).text_color(p.accent),
                            Duration::from_millis(800),
                        )
                    } else {
                        div()
                            .size(px(10.))
                            .rounded_full()
                            .border_1()
                            .border_color(p.dim.opacity(0.55))
                            .into_any_element()
                    };

                    row()
                        .w_full()
                        .gap(px(12.))
                        .items_center()
                        .py(px(2.))
                        .child(
                            div()
                                .size(px(20.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(indicator),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(rem_px(13.))
                                .font_weight(if is_active || is_failed {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if is_failed {
                                    p.bad
                                } else if is_done || is_active {
                                    p.text
                                } else {
                                    p.dim
                                })
                                .child(i18n::t(key)),
                        )
                }));

        let mut body = col()
            .flex_1()
            .min_h_0()
            .w_full()
            .gap(px(18.))
            // 1. Platform identification
            .child(platform_row)
            // 2. Subtle divider
            .child(div().w_full().h(px(1.)).flex_shrink_0().bg(p.line))
            // 3. Title + 4. Short description
            .child(
                col()
                    .w_full()
                    .flex_shrink_0()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(rem_px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(i18n::t("dl-loading-title")),
                    )
                    .child(
                        div()
                            .font_family(secondary_font(cx))
                            .text_size(rem_px(12.5))
                            .line_height(rem_px(18.))
                            .text_color(p.text_secondary)
                            .whitespace_normal()
                            .child(i18n::t(desc_key)),
                    ),
            )
            // 5. Processing steps
            .child(stage_rows);

        if let Some(err_msg) = error {
            body = body.child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .px_3()
                    .py(px(10.))
                    .gap(px(8.))
                    .items_start()
                    .rounded(px(8.))
                    .bg(p.bad.opacity(0.10))
                    .border_1()
                    .border_color(p.bad.opacity(0.28))
                    .child(
                        icon("circle-alert")
                            .size(px(15.))
                            .mt(px(1.))
                            .flex_shrink_0()
                            .text_color(p.bad),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(rem_px(12.))
                            .line_height(rem_px(17.))
                            .text_color(p.bad)
                            .whitespace_normal()
                            .child(err_msg.to_string()),
                    ),
            );
        } else {
            // 6. Flat rounded indeterminate progress bar (no gradients/glow)
            body = body.child(
                div()
                    .w_full()
                    .pt_1()
                    .flex_shrink_0()
                    .child(clipx_progress_bar(None, p)),
            );
        }

        body
    }

    fn handle_media_arrived(
        &mut self,
        media: Media,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> SingleMediaOutcome {
        if self.closing {
            return SingleMediaOutcome::NotHandled;
        }
        let UnifiedStage::Inspecting { mode, .. } = self.stage.clone() else {
            return SingleMediaOutcome::NotHandled;
        };
        let prefs = cx.global::<AppController>().prefs.clone();
        match mode {
            DownloadMode::Smart => {
                let selected_profile = self
                    .dest_choice
                    .apply_to_profile(&self.resolve_selected_profile(&prefs));
                let plan =
                    clipx_downloader::media::smart_plan_with_profile(&media, &selected_profile);
                match plan {
                    SmartPlan::Ready { .. } => {
                        // Transition out of `Inspecting` before returning so duplicate
                        // `Event::Media` cannot fire twice and teardown will not send
                        // a spurious `Request::Dismiss`.
                        self.closing = true;
                        self.stage = UnifiedStage::Entry;
                        SingleMediaOutcome::StartSmart {
                            media: Box::new(media),
                            profile: Box::new(selected_profile),
                        }
                    }
                    SmartPlan::Ambiguous(reason) => {
                        self.info_notice = if media.playlist {
                            i18n::t("dl-smart-playlist-fallback")
                        } else {
                            reason.to_string()
                        };
                        self.load_media(media, PathBuf::new(), WizardStep::Configure, w, cx);
                        SingleMediaOutcome::Handled
                    }
                    SmartPlan::Cancelled(reason) => {
                        self.error = reason.to_string();
                        self.stage = UnifiedStage::Entry;
                        w.focus(&self.single_url.read(cx).focus_handle(cx), cx);
                        cx.notify();
                        SingleMediaOutcome::Handled
                    }
                }
            }
            _ => {
                self.load_media(media, PathBuf::new(), WizardStep::Configure, w, cx);
                SingleMediaOutcome::Handled
            }
        }
    }
}

impl Render for NewDownloadView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_app(cx);
        let reduce = cx.global::<AppController>().prefs.reduce;
        let radii = window_frame_radii(w, cx);
        let stage = self.stage.clone();
        let scroll = self.scroll.clone();
        let name_focused = self.name.read(cx).focus_handle(cx).is_focused(w);
        let single_focused = self.single_url.read(cx).focus_handle(cx).is_focused(w);
        let batch_focused = self.batch_links.read(cx).focus_handle(cx).is_focused(w);

        let (stepper, body, is_scrollable, primary_label, primary_icon, primary_enabled, show_back) =
            match stage {
                UnifiedStage::Entry => {
                    let single_ok = !self.single_url.read(cx).value().trim().is_empty();
                    let (lbl, ic, enabled) = match self.mode {
                        DownloadMode::Smart => (i18n::t("action-download"), "download", single_ok),
                        DownloadMode::Custom => {
                            (i18n::t("wizard-continue"), "arrow-right", single_ok)
                        }
                        DownloadMode::Batch => (
                            i18n::t("wizard-continue"),
                            "arrow-right",
                            self.batch_report.has_valid(),
                        ),
                    };
                    (
                        None,
                        self.render_entry_body(p, reduce, w, cx).into_any_element(),
                        false,
                        lbl,
                        ic,
                        enabled,
                        false,
                    )
                }
                UnifiedStage::Inspecting { ref error, .. } => (
                    None,
                    self.render_inspecting_body(p, cx).into_any_element(),
                    false,
                    i18n::t("dl-loading-retry"),
                    "rotate-cw",
                    error.is_some(),
                    false,
                ),
                UnifiedStage::Single(step) => {
                    let step_body = match step {
                        WizardStep::Configure => self.render_configure_step(p, cx),
                        WizardStep::Review => self.render_review_step(p, cx),
                    };
                    let step_body = if !reduce {
                        step_body
                            .with_animation(
                                ("wiz-step", step.index()),
                                Animation::new(Duration::from_millis(160))
                                    .with_easing(gpui::ease_out_quint()),
                                |el, t| el.opacity(0.6 + 0.4 * t).mt(px(6. * (1.0 - t))),
                            )
                            .into_any_element()
                    } else {
                        step_body.into_any_element()
                    };
                    let (lbl, ic) = match step {
                        WizardStep::Configure => (i18n::t("wizard-continue"), "arrow-right"),
                        WizardStep::Review => (i18n::t("action-download"), "download"),
                    };
                    (
                        Some(self.step_indicator(p)),
                        step_body,
                        true,
                        lbl,
                        ic,
                        true,
                        true,
                    )
                }
                UnifiedStage::Batch => {
                    if let Some(bv) = self.batch_view.clone() {
                        let (lbl, ic, enabled) = bv.read(cx).embedded_primary();
                        let stepper = bv.read(cx).render_embedded_stepper(p);
                        let content = bv.update(cx, |v, cx| v.render_embedded_body(p, cx));
                        (
                            Some(stepper),
                            content.into_any_element(),
                            true,
                            lbl,
                            ic,
                            enabled,
                            true,
                        )
                    } else {
                        (
                            None,
                            div().into_any_element(),
                            false,
                            i18n::t("wizard-continue"),
                            "arrow-right",
                            false,
                            true,
                        )
                    }
                }
            };

        let active_scroll = match stage {
            UnifiedStage::Batch => self
                .batch_view
                .as_ref()
                .map(|bv| bv.read(cx).scroll.clone())
                .unwrap_or(scroll),
            _ => scroll,
        };
        let inspecting_error = matches!(stage, UnifiedStage::Inspecting { error: Some(_), .. });
        let is_inspecting = matches!(stage, UnifiedStage::Inspecting { .. });
        let retry_payload = match &stage {
            UnifiedStage::Inspecting {
                mode,
                url,
                error: Some(_),
                ..
            } => Some((*mode, url.clone())),
            _ => None,
        };

        with_windows_window_frame(col(), w, p)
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
            .key_context("ClipXDownloadWindow")
            .on_action(cx.listener(|v, _: &Dismiss, w, cx| {
                if matches!(v.stage, UnifiedStage::Inspecting { .. }) {
                    v.go_back(w, cx);
                } else {
                    v.close_window(w, cx);
                }
            }))
            .on_key_down(cx.listener(move |v, ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key.as_str() == "enter"
                    && !name_focused
                    && !single_focused
                    && !batch_focused
                    && !matches!(v.stage, UnifiedStage::Inspecting { .. })
                    && primary_enabled
                {
                    v.advance(w, cx);
                }
            }))
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .child(minimal_title_with_close(w, p, radii, |w, cx| {
                        close_current_download_window(w, cx);
                    })),
            )
            .when_some(stepper, |d, s| d.child(s))
            .when(!self.info_notice.is_empty(), |d| {
                d.child(
                    row()
                        .w_full()
                        .flex_shrink_0()
                        .px_6()
                        .py(px(8.))
                        .gap(px(8.))
                        .items_center()
                        .bg(p.info.opacity(0.10))
                        .border_b_1()
                        .border_color(p.info.opacity(0.25))
                        .text_size(rem_px(12.))
                        .text_color(p.text)
                        .child(
                            icon("info")
                                .size(px(14.))
                                .text_color(p.info)
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .whitespace_normal()
                                .child(self.info_notice.clone()),
                        ),
                )
            })
            .when(!self.error.is_empty(), |d| {
                d.child(
                    row()
                        .w_full()
                        .flex_shrink_0()
                        .px_6()
                        .py(px(8.))
                        .gap(px(8.))
                        .items_center()
                        .bg(p.bad.opacity(0.12))
                        .border_b_1()
                        .border_color(p.bad.opacity(0.28))
                        .text_size(rem_px(12.))
                        .text_color(p.bad)
                        .child(
                            icon("circle-alert")
                                .size(px(14.))
                                .text_color(p.bad)
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .whitespace_normal()
                                .child(self.error.clone()),
                        ),
                )
            })
            .child(if is_scrollable {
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
                            .track_scroll(&active_scroll)
                            .child(body),
                    )
                    .child(gpui_component::scroll::Scrollbar::vertical(&active_scroll))
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p_6()
                    .flex()
                    .flex_col()
                    .child(body)
                    .into_any_element()
            })
            .child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .px_6()
                    .py_3()
                    .border_t_1()
                    .border_color(p.line)
                    .bg(p.rail)
                    .rounded_bl(radii.bottom_left)
                    .rounded_br(radii.bottom_right)
                    .justify_between()
                    .items_center()
                    .child(
                        Button::new("wiz-cancel")
                            .ghost()
                            .h(rem_px(34.))
                            .rounded(px(7.))
                            .label(i18n::t("action-cancel"))
                            .on_click(cx.listener(move |v, _, w, cx| {
                                if is_inspecting {
                                    v.go_back(w, cx);
                                } else {
                                    v.close_window(w, cx);
                                }
                            })),
                    )
                    .when(is_inspecting, |r| {
                        let status_text = if inspecting_error {
                            i18n::t("dl-loading-footer-failed")
                        } else {
                            i18n::t("dl-loading-footer-active")
                        };
                        r.child(
                            row()
                                .gap(px(12.))
                                .items_center()
                                .child(
                                    caption(status_text, p)
                                        .font_family(secondary_font(cx))
                                        .text_size(rem_px(12.)),
                                )
                                .when_some(retry_payload.clone(), |r, (m, u)| {
                                    r.child(
                                        Button::new("wiz-retry")
                                            .primary()
                                            .h(rem_px(34.))
                                            .rounded(px(7.))
                                            .icon(icon("rotate-cw").small())
                                            .label(i18n::t("dl-loading-retry"))
                                            .on_click(cx.listener(move |v, _, _, cx| {
                                                v.start_single_inspect(m, u.clone(), cx);
                                            })),
                                    )
                                }),
                        )
                    })
                    .when(!is_inspecting, |r| {
                        r.child(
                            row()
                                .gap_2()
                                .items_center()
                                .when(show_back, |d| {
                                    d.child(
                                        Button::new("wiz-back")
                                            .outline()
                                            .h(rem_px(34.))
                                            .rounded(px(7.))
                                            .label(i18n::t("wizard-back"))
                                            .on_click(cx.listener(|v, _, w, cx| v.go_back(w, cx))),
                                    )
                                })
                                .child(
                                    Button::new("wiz-next")
                                        .primary()
                                        .h(rem_px(34.))
                                        .rounded(px(7.))
                                        .disabled(!primary_enabled)
                                        .icon(icon(primary_icon).small())
                                        .label(primary_label)
                                        .on_click(cx.listener(|v, _, w, cx| v.advance(w, cx))),
                                ),
                        )
                    }),
            )
            .when_some(theme_transition::driver(cx), |d, el| d.child(el))
    }
}

fn ensure_unified_window(
    mode: DownloadMode,
    prefill_url: Option<String>,
    prefill_from_clipboard: bool,
    start_inspect: bool,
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
                    // A reused window starts each request from the active profile.
                    v.selected_profile_id = cx
                        .global::<AppController>()
                        .prefs
                        .active_profile()
                        .id
                        .clone();
                    if start_inspect && let Some(ref url) = prefill_url {
                        v.single_url
                            .update(cx, |s, cx| s.set_value(url.clone(), w, cx));
                        v.start_single_inspect(mode, url.clone(), cx);
                    } else {
                        v.apply_entry_request(
                            mode,
                            prefill_url.clone(),
                            prefill_from_clipboard,
                            w,
                            cx,
                        );
                    }
                });
            })
            .is_ok()
    {
        return;
    }
    let Some(screen_weak) = cx.global::<AppController>().screen.clone() else {
        return;
    };
    let bounds = Bounds::centered(None, size(px(680.), px(560.)), cx);
    let options = WindowOptions {
        app_id: Some("clipx".into()),
        icon: app_window_icon(),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(520.), px(440.))),
        window_decorations: Some(WindowDecorations::Client),
        window_background: WindowBackgroundAppearance::Transparent,
        ..TitleBar::window_options()
    };
    let task = cx.open_window(options, move |w, cx| {
        w.set_window_title(&i18n::t("action-new-download"));
        w.on_window_should_close(cx, |w, cx| {
            close_current_download_window(w, cx);
            false
        });
        let view = cx.new(|cx| {
            let mut v = NewDownloadView::new_entry(
                mode,
                prefill_url.clone(),
                prefill_from_clipboard && !start_inspect,
                screen_weak.clone(),
                w,
                cx,
            );
            if start_inspect && let Some(url) = prefill_url {
                v.start_single_inspect(mode, url, cx);
            }
            v
        });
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

pub(crate) fn open_unified_window(
    mode: DownloadMode,
    prefill_url: Option<String>,
    prefill_from_clipboard: bool,
    cx: &mut App,
) {
    ensure_unified_window(mode, prefill_url, prefill_from_clipboard, false, cx);
}

pub(crate) fn open_unified_inspect(url: String, mode: DownloadMode, cx: &mut App) {
    ensure_unified_window(mode, Some(url), false, true, cx);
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
    let bounds = Bounds::centered(None, size(px(680.), px(560.)), cx);
    let options = WindowOptions {
        app_id: Some("clipx".into()),
        icon: app_window_icon(),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(520.), px(440.))),
        window_decorations: Some(WindowDecorations::Client),
        window_background: WindowBackgroundAppearance::Transparent,
        ..TitleBar::window_options()
    };
    let task = cx.open_window(options, move |w, cx| {
        w.set_window_title(&i18n::t("action-new-download"));
        w.on_window_should_close(cx, |w, cx| {
            close_current_download_window(w, cx);
            false
        });
        let view = cx.new(|cx| {
            let mut v = NewDownloadView::new_entry(
                DownloadMode::Custom,
                Some(media.url.clone()),
                false,
                screen_weak.clone(),
                w,
                cx,
            );
            v.load_media(media, thumb, start_step, w, cx);
            v
        });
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

/// Closes the Unified Download Window from inside its own event callbacks
/// (such as the titlebar Close button or `on_window_should_close`), operating
/// directly on `w` because GPUI has already taken the window out of `cx.windows`.
fn close_current_download_window(w: &mut Window, cx: &mut App) {
    let view_weak = {
        let c = cx.global_mut::<AppController>();
        c.download_window = None;
        c.download_view.take()
    };
    if let Some(weak) = view_weak {
        let _ = weak.update(cx, |v, cx| {
            v.closing = true;
            if let Some(bv) = v.batch_view.as_ref() {
                bv.update(cx, |b, _| b.cancel_active_inspection());
            }
            if matches!(v.stage, UnifiedStage::Inspecting { error: None, .. }) {
                let _ = v.tx.try_send(Request::Dismiss);
            }
            v.stage = UnifiedStage::Entry;
        });
    }
    w.remove_window();
}

pub(crate) fn close_download_window(cx: &mut App) {
    let (handle, view_weak) = {
        let c = cx.global_mut::<AppController>();
        (c.download_window.take(), c.download_view.take())
    };
    if let (Some(handle), Some(weak)) = (handle, view_weak) {
        let _ = handle.update(cx, |_, w, cx| {
            let _ = weak.update(cx, |v, cx| {
                v.closing = true;
                if let Some(bv) = v.batch_view.as_ref() {
                    bv.update(cx, |b, _| b.cancel_active_inspection());
                }
                if matches!(v.stage, UnifiedStage::Inspecting { error: None, .. }) {
                    let _ = v.tx.try_send(Request::Dismiss);
                }
                v.stage = UnifiedStage::Entry;
            });
            w.remove_window();
        });
    } else if let Some(handle) = handle {
        let _ = handle.update(cx, |_, w, _| {
            w.remove_window();
        });
    }
}

pub(crate) fn handle_single_media(media: Media, cx: &mut App) -> SingleMediaOutcome {
    let existing = {
        let c = cx.global::<AppController>();
        (c.download_window, c.download_view.clone())
    };
    let (Some(handle), Some(view_weak)) = existing else {
        return SingleMediaOutcome::NotHandled;
    };
    let mut outcome = SingleMediaOutcome::NotHandled;
    let _ = handle.update(cx, |_, w, cx| {
        let _ = view_weak.update(cx, |v, cx| {
            outcome = v.handle_media_arrived(media.clone(), w, cx);
        });
    });
    outcome
}

pub(crate) fn handle_single_error(error: String, cx: &mut App) -> bool {
    let existing = {
        let c = cx.global::<AppController>();
        (c.download_window, c.download_view.clone())
    };
    let (Some(handle), Some(view_weak)) = existing else {
        return false;
    };
    let mut handled = false;
    let _ = handle.update(cx, |_, _, cx| {
        let _ = view_weak.update(cx, |v, cx| {
            if let UnifiedStage::Inspecting { error: slot, .. } = &mut v.stage
                && slot.is_none()
            {
                *slot = Some(error.clone());
                handled = true;
                cx.notify();
            }
        });
    });
    handled
}

pub(crate) fn handle_single_stage(line: &str, cx: &mut App) {
    let existing = {
        let c = cx.global::<AppController>();
        (c.download_window, c.download_view.clone())
    };
    let (Some(handle), Some(view_weak)) = existing else {
        return;
    };
    let lower = line.to_ascii_lowercase();
    let next_stage = if lower.contains("format") || lower.contains("info") {
        2
    } else if lower.contains("playlist") {
        3
    } else if lower.contains("downloading webpage")
        || lower.contains("extracting")
        || lower.contains("api json")
    {
        1
    } else {
        return;
    };
    let _ = handle.update(cx, |_, _, cx| {
        let _ = view_weak.update(cx, |v, cx| {
            if let UnifiedStage::Inspecting { stage, .. } = &mut v.stage
                && next_stage > *stage
            {
                *stage = next_stage;
                cx.notify();
            }
        });
    });
}

pub(crate) fn with_embedded_batch(
    cx: &mut App,
    f: impl FnOnce(&mut BatchDownloadView, &mut Context<BatchDownloadView>) + 'static,
) {
    let existing = {
        let c = cx.global::<AppController>();
        (c.download_window, c.download_view.clone())
    };
    if let (Some(handle), Some(view_weak)) = existing {
        let _ = handle.update(cx, |_, _, cx| {
            let _ = view_weak.update(cx, |v, cx| {
                if let Some(bv) = v.batch_view.clone() {
                    bv.update(cx, f);
                }
            });
        });
    }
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
