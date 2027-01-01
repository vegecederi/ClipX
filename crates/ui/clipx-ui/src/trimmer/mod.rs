//! Trimmer page. It is its own entity, kept by the app controller, so an export
//! keeps running while other pages are shown or the window is reopened.

mod api;
mod timeline;

use crate::{
    AppController,
    design::{FixedIconButton, Palette, caption, col, icon, mono_font, paragraph, rem_px, row},
    tool_layout::empty_state,
};
use clipx_core::i18n;
use clipx_media::SourceMediaInfo;
use clipx_trimmer::{Event, ExportRequest, RawImage, Request, Tools, TrimMethod, TrimmerClient};
use gpui::{prelude::*, *};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement,
};
use std::{
    cell::Cell,
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

const MAX_THUMBNAILS: usize = 240;
/// Shortest range that can be selected, in seconds.
const MIN_SELECTION: f64 = 0.05;

enum Status {
    Empty,
    Loading,
    Ready(Box<SourceMediaInfo>),
    Failed(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Start,
    End,
    Playhead,
    /// Offset of the pointer inside the scrollbar thumb, in seconds.
    Scroll(f64),
    Volume,
}

enum Export {
    Idle,
    Running(f32),
    Done(PathBuf),
    Failed(String),
}

#[derive(Default)]
struct Geometry {
    track: Cell<Bounds<Pixels>>,
    scrollbar: Cell<Bounds<Pixels>>,
    volume: Cell<Bounds<Pixels>>,
    page: Cell<Bounds<Pixels>>,
}

pub(crate) struct TrimmerView {
    window: AnyWindowHandle,
    client: Option<TrimmerClient>,
    listener: Option<Task<()>>,
    focus: FocusHandle,
    generation: u64,
    source: PathBuf,
    status: Status,
    picture: Option<Arc<RenderImage>>,
    /// Replaced pictures, released from the GPU atlas on the next render.
    retired: Vec<Arc<RenderImage>>,
    thumbnails: BTreeMap<u64, Arc<RenderImage>>,
    thumbnail_order: VecDeque<u64>,
    requested: Vec<u64>,
    thumbnail_task: Option<Task<()>>,
    peaks: Vec<u8>,
    bucket_secs: f64,
    loudest: u8,
    waveform_done: bool,
    start: f64,
    end: f64,
    position: f64,
    /// Identifier of the running playback, if any.
    playing: Option<u64>,
    plays: u64,
    volume: f32,
    muted: bool,
    audio_warning: bool,
    view_start: f64,
    view_span: f64,
    drag: Option<Drag>,
    hover: Option<f64>,
    geometry: Rc<Geometry>,
    method: TrimMethod,
    name: Entity<InputState>,
    start_field: Entity<InputState>,
    end_field: Entity<InputState>,
    fields_stale: bool,
    reset_name: bool,
    keyframe: Option<(f64, Option<f64>)>,
    export: Export,
    /// Whether the export panel belongs on screen; stays set while media is replaced.
    panel_shown: bool,
    /// Narrow windows only: the panel overlays the preview on demand.
    panel_open: bool,
    /// Short windows use a lower timeline.
    compact: bool,
    _subscriptions: Vec<Subscription>,
}

impl TrimmerView {
    pub(crate) fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (name, start_field, end_field, _subscriptions) = Self::fields(w, cx);
        Self {
            window: w.window_handle(),
            client: None,
            listener: None,
            focus: cx.focus_handle(),
            generation: 0,
            source: PathBuf::new(),
            status: Status::Empty,
            picture: None,
            retired: Vec::new(),
            thumbnails: BTreeMap::new(),
            thumbnail_order: VecDeque::new(),
            requested: Vec::new(),
            thumbnail_task: None,
            peaks: Vec::new(),
            bucket_secs: 0.01,
            loudest: 1,
            waveform_done: false,
            start: 0.,
            end: 0.,
            position: 0.,
            playing: None,
            plays: 0,
            volume: 1.,
            muted: false,
            audio_warning: false,
            view_start: 0.,
            view_span: 1.,
            drag: None,
            hover: None,
            geometry: Rc::default(),
            method: TrimMethod::Accurate,
            name,
            start_field,
            end_field,
            fields_stale: true,
            reset_name: false,
            keyframe: None,
            export: Export::Idle,
            panel_shown: false,
            panel_open: false,
            compact: false,
            _subscriptions,
        }
    }

    fn fields(
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> (
        Entity<InputState>,
        Entity<InputState>,
        Entity<InputState>,
        Vec<Subscription>,
    ) {
        let name =
            cx.new(|cx| InputState::new(w, cx).placeholder(i18n::t("trim-name-placeholder")));
        let start_field = cx.new(|cx| InputState::new(w, cx));
        let end_field = cx.new(|cx| InputState::new(w, cx));
        let commit = |is_start: bool| {
            move |view: &mut Self,
                  field: Entity<InputState>,
                  event: &InputEvent,
                  cx: &mut Context<Self>| {
                if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    return;
                }
                let current = if is_start { view.start } else { view.end };
                let typed = field.read(cx).value();
                // An untouched field must not round the limit to what it displays.
                if typed != format_time(current)
                    && let Some(time) = parse_time(&typed)
                {
                    if is_start {
                        view.set_start(time);
                    } else {
                        view.set_end(time);
                    }
                    view.settle(if is_start { view.start } else { view.end }, cx);
                }
                view.fields_stale = true;
                cx.notify();
            }
        };
        let subscriptions = vec![
            cx.subscribe(&start_field, commit(true)),
            cx.subscribe(&end_field, commit(false)),
        ];
        (name, start_field, end_field, subscriptions)
    }

    /// Text fields belong to one window: they are rebuilt after it was closed to the tray.
    pub(crate) fn attach_window(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.window == w.window_handle() {
            return;
        }
        self.window = w.window_handle();
        let name = self.name.read(cx).value();
        (
            self.name,
            self.start_field,
            self.end_field,
            self._subscriptions,
        ) = Self::fields(w, cx);
        self.name.update(cx, |s, cx| s.set_value(name, w, cx));
        self.fields_stale = true;
    }

    pub(crate) fn focus_player(&self, w: &mut Window, cx: &mut App) {
        w.focus(&self.focus, cx);
    }

    pub(crate) fn is_exporting(&self) -> bool {
        matches!(self.export, Export::Running(_))
    }

    /// Stops sound and decoding when the page is left or the window closes.
    pub(crate) fn suspend(&mut self, cx: &mut Context<Self>) {
        self.pause();
        self.drag = None;
        self.hover = None;
        cx.notify();
    }

    fn info(&self) -> Option<&SourceMediaInfo> {
        match &self.status {
            Status::Ready(info) => Some(info),
            _ => None,
        }
    }

    fn duration(&self) -> f64 {
        self.info().map_or(0., |info| info.duration_secs)
    }

    fn frame_step(&self) -> f64 {
        match self.info() {
            Some(info) if info.has_video => {
                1. / f64::from(info.fps.filter(|f| *f > 0.).unwrap_or(30.))
            }
            _ => 0.1,
        }
    }

    fn send(&self, request: Request) {
        if let Some(client) = &self.client {
            client.send(request);
        }
    }

    fn ensure_client(&mut self, cx: &mut Context<Self>) -> bool {
        if self.client.is_some() {
            return true;
        }
        match TrimmerClient::spawn() {
            Ok(client) => {
                let events = client.rx.clone();
                self.listener = Some(cx.spawn(async move |this, cx| {
                    while let Ok(event) = events.recv().await {
                        if this.update(cx, |v, cx| v.receive(event, cx)).is_err() {
                            break;
                        }
                    }
                }));
                client.send(Request::Volume(self.effective_volume()));
                self.client = Some(client);
                true
            }
            Err(error) => {
                self.status = Status::Failed(error.to_string());
                false
            }
        }
    }

    /// Replaces the media being edited.
    pub(crate) fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.is_exporting() {
            return;
        }
        if !self.ensure_client(cx) {
            cx.notify();
            return;
        }
        self.clear_media();
        self.source = path.clone();
        self.status = Status::Loading;
        let prefs = &cx.global::<AppController>().prefs;
        let tools = Tools {
            bin_dir: prefs.binaries.clone(),
            ffmpeg: prefs.ffmpeg_path.clone(),
            ffprobe: prefs.ffprobe_path.clone(),
        };
        self.send(Request::Open {
            generation: self.generation,
            tools,
            path,
        });
        cx.notify();
    }

    fn clear_media(&mut self) {
        self.generation += 1;
        self.playing = None;
        self.drag = None;
        self.hover = None;
        self.retired.extend(self.picture.take());
        self.retired
            .extend(std::mem::take(&mut self.thumbnails).into_values());
        self.thumbnail_order.clear();
        self.thumbnail_task = None;
        self.requested.clear();
        self.peaks = Vec::new();
        self.loudest = 1;
        self.waveform_done = false;
        (self.start, self.end, self.position) = (0., 0., 0.);
        (self.view_start, self.view_span) = (0., 1.);
        self.keyframe = None;
        self.export = Export::Idle;
        self.audio_warning = false;
        self.fields_stale = true;
        self.reset_name = true;
    }

    fn close_media(&mut self, cx: &mut Context<Self>) {
        self.send(Request::Close);
        self.clear_media();
        self.panel_shown = false;
        self.status = Status::Empty;
        cx.notify();
    }

    fn set_picture(&mut self, image: RawImage) {
        if let Some(image) = render_image(image) {
            self.retired.extend(self.picture.replace(image));
        }
    }

    fn receive(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Opened { generation, info } if generation == self.generation => {
                self.end = info.duration_secs;
                self.view_span = info.duration_secs;
                let has_video = info.has_video;
                self.status = Status::Ready(info);
                self.panel_shown = true;
                self.fields_stale = true;
                if has_video {
                    self.send(Request::Frame { time: 0. });
                }
            }
            Event::OpenFailed {
                generation,
                message,
            } if generation == self.generation => {
                self.status = Status::Failed(message);
                self.panel_shown = false;
            }
            // Cover art may arrive during playback; video stills may not.
            Event::Frame { generation, image }
                if generation == self.generation
                    && (self.playing.is_none() || self.info().is_some_and(|i| !i.has_video)) =>
            {
                self.set_picture(image)
            }
            Event::PlaybackFrame { play, image } if self.playing == Some(play) => {
                self.set_picture(image)
            }
            Event::Position { play, time } if self.playing == Some(play) => {
                self.position = time;
                self.follow_playhead();
            }
            Event::PlaybackEnded { play } if self.playing == Some(play) => self.playing = None,
            Event::Thumbnail {
                generation,
                time_ms,
                image,
            } if generation == self.generation => {
                if let Some(image) = render_image(image) {
                    if let Some(old) = self.thumbnails.insert(time_ms, image) {
                        self.retired.push(old);
                    } else {
                        self.thumbnail_order.push_back(time_ms);
                    }
                    while self.thumbnail_order.len() > MAX_THUMBNAILS {
                        if let Some(key) = self.thumbnail_order.pop_front() {
                            self.retired.extend(self.thumbnails.remove(&key));
                        }
                    }
                }
            }
            Event::Waveform {
                generation,
                bucket_secs,
                peaks,
                done,
            } if generation == self.generation => {
                self.bucket_secs = bucket_secs;
                self.loudest = peaks.iter().copied().fold(self.loudest, u8::max);
                self.peaks.extend(peaks);
                self.waveform_done = done;
            }
            Event::AudioUnavailable(reason) => {
                tracing::warn!(%reason, "Trimmer audio preview unavailable");
                self.audio_warning = true;
            }
            Event::Keyframe {
                requested,
                keyframe,
            } => self.keyframe = Some((requested, keyframe)),
            Event::ExportProgress(fraction) if self.is_exporting() => {
                self.export = Export::Running(fraction)
            }
            Event::ExportDone(path) => {
                self.notify_export(Ok(path.clone()), cx);
                self.export = Export::Done(path);
            }
            Event::ExportFailed(message) => {
                self.notify_export(Err(message.clone()), cx);
                self.export = Export::Failed(message);
            }
            Event::ExportCancelled => self.export = Export::Idle,
            _ => return,
        }
        cx.notify();
    }

    fn notify_export(&self, result: Result<PathBuf, String>, cx: &mut Context<Self>) {
        let prefs = cx.global::<AppController>().prefs.clone();
        let focused = cx.active_window().is_some();
        let (failed, title, body, path) = match result {
            Ok(path) => (
                false,
                i18n::t("trim-notif-done"),
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                Some(path),
            ),
            Err(message) => (true, i18n::t("trim-notif-failed"), message, None),
        };
        let folder = path.as_ref().and_then(|p| p.parent().map(PathBuf::from));
        crate::dispatch_native_notification(
            &prefs,
            focused,
            failed,
            "conversion",
            title,
            body,
            path,
            folder,
        );
    }

    fn effective_volume(&self) -> f32 {
        if self.muted { 0. } else { self.volume }
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0., 1.);
        self.muted = false;
        self.send(Request::Volume(self.effective_volume()));
    }

    fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.send(Request::Volume(self.effective_volume()));
    }

    fn pause(&mut self) {
        if self.playing.take().is_some() {
            self.send(Request::Stop);
        }
    }

    fn play(&mut self, from: f64, to: f64) {
        if self.info().is_none() || to - from < 0.01 {
            return;
        }
        self.plays += 1;
        self.playing = Some(self.plays);
        self.position = from;
        self.send(Request::Play {
            play: self.plays,
            start: from,
            end: to,
        });
    }

    fn toggle_play(&mut self) {
        if self.playing.is_some() {
            self.pause();
        } else {
            let duration = self.duration();
            let from = if self.position >= duration - 0.05 {
                0.
            } else {
                self.position
            };
            self.play(from, duration);
        }
    }

    fn play_selection(&mut self) {
        self.pause();
        self.play(self.start, self.end);
        self.follow_playhead();
    }

    /// Moves the playhead and shows the picture there.
    fn seek(&mut self, time: f64) {
        let time = time.clamp(0., self.duration());
        if self.playing.is_some() {
            self.pause();
            self.play(time, self.duration());
        } else {
            self.position = time;
            self.send(Request::Frame { time });
        }
        self.follow_playhead();
    }

    fn set_start(&mut self, time: f64) {
        self.start = time.min(self.end - MIN_SELECTION).max(0.);
        self.fields_stale = true;
    }

    fn set_end(&mut self, time: f64) {
        let duration = self.duration();
        self.end = time.max(self.start + MIN_SELECTION).min(duration);
        self.fields_stale = true;
    }

    /// Called once a limit stops moving: shows it and looks up its keyframe.
    fn settle(&mut self, time: f64, cx: &mut Context<Self>) {
        self.pause();
        self.position = time;
        self.send(Request::Frame { time });
        self.request_keyframe();
        if matches!(self.export, Export::Done(_) | Export::Failed(_)) {
            self.export = Export::Idle;
        }
        cx.notify();
    }

    fn request_keyframe(&mut self) {
        let video = self.info().is_some_and(|info| info.has_video);
        if video
            && self.method == TrimMethod::Lossless
            && self.keyframe.is_none_or(|(at, _)| at != self.start)
        {
            self.keyframe = None;
            self.send(Request::Keyframe { time: self.start });
        }
    }

    fn reset_selection(&mut self, cx: &mut Context<Self>) {
        (self.start, self.end) = (0., self.duration());
        self.fields_stale = true;
        self.request_keyframe();
        cx.notify();
    }

    fn output_dir(&self, cx: &App) -> PathBuf {
        let dir = &cx.global::<AppController>().prefs.trimmer.output_dir;
        if dir.as_os_str().is_empty() {
            clipx_platform::default_trimmed_dir()
        } else {
            dir.clone()
        }
    }

    fn export(&mut self, cx: &mut Context<Self>) {
        let Some(info) = self.info().cloned() else {
            return;
        };
        if self.is_exporting() {
            return;
        }
        self.pause();
        let prefs = &cx.global::<AppController>().prefs;
        let request = ExportRequest {
            tools: Tools {
                bin_dir: prefs.binaries.clone(),
                ffmpeg: prefs.ffmpeg_path.clone(),
                ffprobe: prefs.ffprobe_path.clone(),
            },
            info,
            start: self.start,
            end: self.end,
            method: self.method,
            output_dir: self.output_dir(cx),
            name: self.name.read(cx).value().to_string(),
        };
        self.export = Export::Running(0.);
        self.panel_open = true;
        self.send(Request::Export(Box::new(request)));
        cx.notify();
    }

    fn pick_media(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let prompt =
            crate::prompt_for_media_files_native(w, false, Some(i18n::t("media-open").into()), cx);
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.recv().await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |v, cx| v.open(path, cx));
            }
        })
        .detach();
    }

    fn pick_output_dir(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let prompt = crate::prompt_for_paths_native(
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
            if let Ok(Ok(Some(paths))) = prompt.recv().await
                && let Some(dir) = paths.into_iter().next()
            {
                let _ = this.update(cx, |_, cx| {
                    let mut prefs = cx.global::<AppController>().prefs.clone();
                    prefs.trimmer.output_dir = dir;
                    crate::profiles_window::persist_prefs(prefs, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn on_key(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        // Typing in a field must not drive the player.
        if !self.focus.is_focused(w) || self.info().is_none() {
            return;
        }
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        let step = if modifiers.control {
            5.
        } else if modifiers.shift {
            1.
        } else {
            self.frame_step()
        };
        match key {
            "space" => self.toggle_play(),
            "left" => self.seek(self.position - step),
            "right" => self.seek(self.position + step),
            "i" => {
                self.set_start(self.position);
                self.request_keyframe();
            }
            "o" => self.set_end(self.position),
            "p" => self.play_selection(),
            "r" => self.reset_selection(cx),
            "m" => self.toggle_mute(),
            "home" => self.seek(self.start),
            "end" => self.seek(self.end),
            "+" | "=" => self.zoom(0.5, self.position),
            "-" => self.zoom(2., self.position),
            "0" => self.fit(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn icon_button(
        &self,
        id: &'static str,
        glyph: &'static str,
        tip: &'static str,
        enabled: bool,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        crate::widgets::with_tooltip(
            id,
            i18n::t(tip),
            Button::new(id)
                .icon_box(32., 15.)
                .ghost()
                .rounded_full()
                .disabled(!enabled)
                .icon(icon(glyph).size(px(15.)))
                .on_click(cx.listener(move |v, _, w, cx| {
                    w.focus(&v.focus, cx);
                    action(v, w, cx);
                    cx.notify();
                })),
        )
        .into_any_element()
    }

    fn header(&self, narrow: bool, p: Palette, cx: &Context<Self>) -> AnyElement {
        let (title, meta) = match &self.status {
            Status::Empty => (i18n::t("trim-no-media"), String::new()),
            _ => {
                let name = self
                    .source
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                (name, self.info().map(describe).unwrap_or_default())
            }
        };
        let (computer, library) = (cx.weak_entity(), cx.weak_entity());
        let open = crate::media_picker::open_media_button(
            "trim-open",
            self.is_exporting(),
            move |w, cx| {
                let _ = computer.update(cx, |v, cx| v.pick_media(w, cx));
            },
            move |path, _, cx| {
                let _ = library.update(cx, |v, cx| v.open(path, cx));
            },
        );
        let info = col()
            .flex_1()
            .min_w(rem_px(120.))
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(rem_px(13.5))
                    .child(title),
            )
            .when(!meta.is_empty(), |d| d.child(caption(meta, p).truncate()));
        // The compact row has the panel tucked away, so its actions live here.
        let compact = narrow && self.panel_shown;
        let close = self.info().is_some().then(|| {
            self.header_button(
                "trim-close",
                "x",
                "trim-close",
                !self.is_exporting(),
                compact,
                |v, _, cx| v.close_media(cx),
                cx,
            )
        });
        let settings = compact.then(|| {
            self.header_button(
                "trim-panel",
                "sliders-horizontal",
                "trim-export-settings",
                true,
                true,
                |v, _, _| v.panel_open = !v.panel_open,
                cx,
            )
        });
        let export = compact.then(|| {
            self.export_button("trim-header-export", cx)
                .h(rem_px(30.))
                .px_3()
        });
        let fixed = |child: AnyElement| div().flex_shrink_0().child(child);
        row()
            .w_full()
            .flex_shrink_0()
            .flex_wrap()
            .gap_3()
            .items_center()
            .px_5()
            .py(px(8.))
            .child(info)
            .child(
                row()
                    .flex_shrink_0()
                    .gap_2()
                    .items_center()
                    .children(close)
                    .children(settings)
                    .child(fixed(open))
                    .children(export.map(|b| fixed(b.into_any_element()))),
            )
            .into_any_element()
    }

    /// Icon button of the header; in compact windows it matches the text buttons.
    #[allow(clippy::too_many_arguments)]
    fn header_button(
        &self,
        id: &'static str,
        glyph: &'static str,
        tip: &'static str,
        enabled: bool,
        compact: bool,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        if !compact {
            return self.icon_button(id, glyph, tip, enabled, action, cx);
        }
        crate::widgets::with_tooltip(
            id,
            i18n::t(tip),
            Button::new(id)
                .icon_box(30., 14.)
                .size(rem_px(30.))
                .flex_shrink_0()
                .outline()
                .rounded_full()
                .disabled(!enabled)
                .icon(icon(glyph).size(px(14.)))
                .on_click(cx.listener(move |v, _, w, cx| {
                    w.focus(&v.focus, cx);
                    action(v, w, cx);
                    cx.notify();
                })),
        )
        .into_any_element()
    }

    fn stage(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let body = match &self.status {
            Status::Empty => empty_state(
                "scissors",
                i18n::t("trim-empty-title"),
                i18n::t("trim-empty-hint"),
                false,
                p,
            ),
            Status::Loading => col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .child(crate::motion::spinner(
                    icon("loader-circle").size(px(24.)).text_color(p.accent),
                    Duration::from_millis(900),
                ))
                .child(caption(i18n::t("trim-loading"), p)),
            Status::Failed(message) => empty_state(
                "circle-alert",
                i18n::t("trim-open-failed"),
                message.clone(),
                false,
                p,
            ),
            Status::Ready(info) if info.has_video => {
                // Absolutely placed, so the picture's size never drives the layout.
                let frame = div()
                    .absolute()
                    .top(px(8.))
                    .bottom(px(8.))
                    .left(px(8.))
                    .right(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .map(|d| match self.picture.clone() {
                        Some(picture) => d.child(
                            img(picture)
                                .w_full()
                                .h_full()
                                .max_w(px(clipx_trimmer::PREVIEW_WIDTH as f32))
                                .max_h(px(clipx_trimmer::PREVIEW_HEIGHT as f32))
                                .object_fit(ObjectFit::Contain),
                        ),
                        None => d.child(crate::motion::spinner(
                            icon("loader-circle").size(px(22.)).text_color(p.dim),
                            Duration::from_millis(900),
                        )),
                    });
                let stage = div()
                    .id("trim-stage")
                    .relative()
                    .size_full()
                    .cursor_pointer()
                    .on_click(cx.listener(|v, _, w, cx| {
                        w.focus(&v.focus, cx);
                        v.toggle_play();
                        cx.notify();
                    }))
                    .child(frame);
                col().flex_1().min_h_0().w_full().child(stage)
            }
            Status::Ready(info) => self.audio_stage(info, p),
        };
        col()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(p.console_bg)
            .child(body)
            .into_any_element()
    }

    /// Cover, metadata and the real waveform of an audio file.
    fn audio_stage(&self, info: &SourceMediaInfo, p: Palette) -> Div {
        let cover = div()
            .size(px(120.))
            .flex_shrink_0()
            .rounded(px(12.))
            .overflow_hidden()
            .bg(p.rail)
            .flex()
            .items_center()
            .justify_center()
            .map(|d| match self.picture.clone() {
                // The cover is letterboxed into a 16:9 picture: crop the padding away.
                Some(picture) => d.child(img(picture).size_full().object_fit(ObjectFit::Cover)),
                None => d.child(icon("music").size(px(40.)).text_color(p.accent)),
            });
        col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .px_5()
            .py_3()
            .child(
                row()
                    .max_w_full()
                    .gap(px(16.))
                    .items_center()
                    .child(cover)
                    .child(
                        col()
                            .min_w_0()
                            .gap(px(4.))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(rem_px(15.))
                                    .child(info.file_name.clone()),
                            )
                            .child(caption(describe(info), p)),
                    ),
            )
            .child(self.overview(p))
    }

    fn transport(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let ready = self.info().is_some();
        let playing = self.playing.is_some();
        let time = div()
            .font_family(mono_font(cx))
            .text_size(rem_px(12.5))
            .flex()
            .gap(px(6.))
            .child(div().child(format_time(self.position)))
            .child(div().text_color(p.dim).child("/"))
            .child(div().text_color(p.dim).child(format_time(self.duration())));
        let volume_bounds = self.geometry.clone();
        let level = self.effective_volume();
        let volume = div()
            .id("trim-volume")
            .relative()
            .w(px(72.))
            .h(px(20.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                div().w_full().h(px(4.)).rounded_full().bg(p.line).child(
                    div()
                        .h_full()
                        .rounded_full()
                        .bg(p.accent)
                        .w(relative(level)),
                ),
            )
            .child(
                canvas(
                    move |bounds, _, _| volume_bounds.volume.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, event: &MouseDownEvent, _, cx| {
                    v.drag = Some(Drag::Volume);
                    v.drag_volume(event.position);
                    cx.notify();
                }),
            );
        row()
            .w_full()
            .flex_shrink_0()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .px_5()
            .py(px(6.))
            .child(time)
            .child(
                row()
                    .gap(px(2.))
                    .items_center()
                    .child(self.icon_button(
                        "trim-set-in",
                        "arrow-left-to-line",
                        "trim-set-start",
                        ready,
                        |v, _, _| {
                            v.set_start(v.position);
                            v.request_keyframe();
                        },
                        cx,
                    ))
                    .child(self.icon_button(
                        "trim-back",
                        "rewind",
                        "trim-back",
                        ready,
                        |v, _, _| v.seek(v.position - 5.),
                        cx,
                    ))
                    .child(self.icon_button(
                        "trim-prev",
                        "step-back",
                        "trim-prev-frame",
                        ready,
                        |v, _, _| v.seek(v.position - v.frame_step()),
                        cx,
                    ))
                    .child(crate::widgets::with_tooltip(
                        "trim-play",
                        i18n::t(if playing { "trim-pause" } else { "trim-play" }),
                        Button::new("trim-play")
                            .icon_box(38., 17.)
                            .primary()
                            .rounded_full()
                            .disabled(!ready)
                            .icon(icon(if playing { "pause" } else { "play" }).size(px(17.)))
                            .on_click(cx.listener(|v, _, w, cx| {
                                w.focus(&v.focus, cx);
                                v.toggle_play();
                                cx.notify();
                            })),
                    ))
                    .child(self.icon_button(
                        "trim-next",
                        "step-forward",
                        "trim-next-frame",
                        ready,
                        |v, _, _| v.seek(v.position + v.frame_step()),
                        cx,
                    ))
                    .child(self.icon_button(
                        "trim-forward",
                        "fast-forward",
                        "trim-forward",
                        ready,
                        |v, _, _| v.seek(v.position + 5.),
                        cx,
                    ))
                    .child(self.icon_button(
                        "trim-set-out",
                        "arrow-right-to-line",
                        "trim-set-end",
                        ready,
                        |v, _, _| v.set_end(v.position),
                        cx,
                    ))
                    .child(self.icon_button(
                        "trim-selection",
                        "square-play",
                        "trim-play-selection",
                        ready,
                        |v, _, _| v.play_selection(),
                        cx,
                    )),
            )
            .child(
                row()
                    .gap(px(4.))
                    .items_center()
                    .child(self.icon_button(
                        "trim-mute",
                        if level == 0. { "volume-x" } else { "volume-2" },
                        "trim-mute",
                        true,
                        |v, _, _| v.toggle_mute(),
                        cx,
                    ))
                    .child(volume),
            )
            .into_any_element()
    }

    fn drag_volume(&mut self, position: Point<Pixels>) {
        let bounds = self.geometry.volume.get();
        if bounds.size.width > px(0.) {
            self.set_volume((position.x - bounds.left()) / bounds.size.width);
        }
    }

    fn range_fields(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let field = |label: &str, state: &Entity<InputState>| {
            row()
                .gap(px(6.))
                .items_center()
                .child(caption(i18n::t(label), p))
                .child(
                    div()
                        .w(rem_px(112.))
                        .font_family(mono_font(cx))
                        .text_size(rem_px(12.5))
                        .child(Input::new(state)),
                )
        };
        row()
            .w_full()
            .flex_shrink_0()
            .flex_wrap()
            .items_center()
            .gap_4()
            .px_5()
            .py(px(8.))
            .child(field("trim-start", &self.start_field))
            .child(field("trim-end", &self.end_field))
            .child(
                row()
                    .gap(px(6.))
                    .items_center()
                    .child(caption(i18n::t("trim-duration"), p))
                    .child(
                        div()
                            .font_family(mono_font(cx))
                            .text_size(rem_px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.accent)
                            .child(format_time(self.end - self.start)),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("trim-reset")
                    .ghost()
                    .h(rem_px(30.))
                    .px_3()
                    .rounded_full()
                    .icon(icon("rotate-ccw").size(px(13.)))
                    .label(i18n::t("trim-reset"))
                    .on_click(cx.listener(|v, _, _, cx| v.reset_selection(cx))),
            )
            .into_any_element()
    }

    fn method_note(&self) -> String {
        if self.method == TrimMethod::Accurate {
            return i18n::t("trim-accurate-note");
        }
        match self.keyframe {
            Some((at, Some(keyframe))) if at == self.start && at - keyframe > 0.01 => i18n::t_args(
                "trim-keyframe-note",
                &[
                    ("time", format_time(keyframe).into()),
                    ("delta", format!("{:.2}", at - keyframe).into()),
                ],
            ),
            _ => i18n::t("trim-lossless-note"),
        }
    }

    /// Export, or Cancel while exporting.
    fn export_button(&self, id: &'static str, cx: &Context<Self>) -> Button {
        let button = Button::new(id).h(rem_px(34.)).px_4().rounded_full();
        if self.is_exporting() {
            button
                .outline()
                .icon(icon("circle-stop").size(px(14.)))
                .label(i18n::t("conv-cancel"))
                .on_click(cx.listener(|v, _, _, _| v.send(Request::CancelExport)))
        } else {
            button
                .primary()
                .disabled(self.info().is_none())
                .icon(icon("scissors").size(px(14.)))
                .label(i18n::t("trim-export"))
                .on_click(cx.listener(|v, _, _, cx| v.export(cx)))
        }
    }

    fn export_status(&self, p: Palette) -> Option<AnyElement> {
        let status = match &self.export {
            Export::Idle => return None,
            Export::Running(fraction) => row()
                .w_full()
                .gap_2()
                .items_center()
                .child(crate::motion::spinner(
                    icon("loader-circle").size(px(13.)).text_color(p.accent),
                    Duration::from_millis(900),
                ))
                .child(
                    div().flex_1().h(px(4.)).rounded_full().bg(p.line).child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(p.accent)
                            .w(relative(*fraction)),
                    ),
                )
                .child(caption(format!("{:.0}%", fraction * 100.), p))
                .into_any_element(),
            Export::Done(path) => {
                let (file, folder) = (path.clone(), path.parent().map(PathBuf::from));
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                col()
                    .w_full()
                    .gap(px(4.))
                    .child(
                        row()
                            .w_full()
                            .gap_2()
                            .items_center()
                            .child(icon("circle-check").size(px(14.)).text_color(p.ok))
                            .child(caption(name, p).flex_1().min_w_0().truncate()),
                    )
                    .child(
                        row()
                            .gap_1()
                            .child(
                                Button::new("trim-open-result")
                                    .ghost()
                                    .h(rem_px(26.))
                                    .rounded_full()
                                    .label(i18n::t("conv-open-file"))
                                    .on_click(move |_, _, _| clipx_platform::open(file.clone())),
                            )
                            .when_some(folder, |d, folder| {
                                d.child(
                                    Button::new("trim-open-result-folder")
                                        .ghost()
                                        .h(rem_px(26.))
                                        .rounded_full()
                                        .label(i18n::t("conv-open-folder"))
                                        .on_click(move |_, _, _| {
                                            clipx_platform::open(folder.clone())
                                        }),
                                )
                            }),
                    )
                    .into_any_element()
            }
            Export::Failed(message) => row()
                .w_full()
                .gap_2()
                .child(
                    icon("circle-alert")
                        .size(px(14.))
                        .flex_shrink_0()
                        .text_color(p.bad),
                )
                .child(
                    caption(message.clone(), p)
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .line_clamp(3)
                        .text_color(p.bad),
                )
                .into_any_element(),
        };
        Some(status)
    }

    /// Side panel: title, scrolling settings and the always visible export action.
    fn export_panel(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let method = |id: &'static str, key: &str, value: TrimMethod| {
            let active = self.method == value;
            Button::new(id)
                .flex_1()
                .h(rem_px(30.))
                .rounded_full()
                .map(|b| if active { b.primary() } else { b.outline() })
                .label(i18n::t(key))
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.method = value;
                    v.request_keyframe();
                    cx.notify();
                }))
        };
        let method_rows = vec![
            row()
                .w_full()
                .gap(px(6.))
                .child(method(
                    "trim-accurate",
                    "trim-accurate",
                    TrimMethod::Accurate,
                ))
                .child(method(
                    "trim-lossless",
                    "trim-lossless",
                    TrimMethod::Lossless,
                ))
                .into_any_element(),
            paragraph(self.method_note(), p).into_any_element(),
        ];
        let name_rows = vec![
            div()
                .w_full()
                .child(Input::new(&self.name))
                .into_any_element(),
        ];
        let destination = crate::tool_layout::destination(
            "trim-destination",
            i18n::t("trim-destination"),
            i18n::t("conv-open-folder"),
            self.output_dir(cx),
            Self::pick_output_dir,
            p,
            cx,
        );
        let settings = col()
            .size_full()
            .px_4()
            .pb_3()
            .children(crate::tool_layout::section("trim-method", method_rows, p))
            .children(crate::tool_layout::section("trim-file-name", name_rows, p))
            .child(div().w_full().flex_shrink_0().pt_3().child(destination))
            .overflow_y_scrollbar();
        col()
            .w(px(crate::tool_layout::panel_width()))
            .h_full()
            .flex_shrink_0()
            .bg(p.rail)
            .border_l_1()
            .border_color(p.line)
            .occlude()
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .px_4()
                    .py(px(8.))
                    .border_b_1()
                    .border_color(p.line.opacity(0.55))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(rem_px(13.5))
                    .child(i18n::t("trim-export-settings")),
            )
            .child(col().flex_1().min_h_0().w_full().child(settings))
            .child(
                col()
                    .w_full()
                    .flex_shrink_0()
                    .gap(px(6.))
                    .px_4()
                    .py(px(10.))
                    .border_t_1()
                    .border_color(p.line)
                    .children(self.export_status(p))
                    .child(self.export_button("trim-export", cx).w_full()),
            )
            .into_any_element()
    }

    /// Writes the current limits into the fields, leaving the one being typed in alone.
    fn sync_fields(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.reset_name) {
            self.name
                .update(cx, |s, cx| s.set_value(String::new(), w, cx));
        }
        if !std::mem::take(&mut self.fields_stale) {
            return;
        }
        for (field, time) in [(&self.start_field, self.start), (&self.end_field, self.end)] {
            field.update(cx, |s, cx| s.set_value(format_time(time), w, cx));
        }
    }
}

impl Render for TrimmerView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for image in std::mem::take(&mut self.retired) {
            cx.drop_image(image, Some(w));
        }
        self.sync_fields(w, cx);
        self.queue_thumbnails(cx);
        let p = Palette::for_app(cx);
        let separator = || {
            div()
                .w_full()
                .h(px(1.))
                .flex_shrink_0()
                .bg(p.line.opacity(0.55))
        };
        let ready = self.info().is_some();
        let width = f32::from(self.geometry.page.get().size.width);
        let narrow = width > 0. && width < crate::tool_layout::panel_width() + 420.;
        let scale = crate::design::ui_scale();
        self.compact = f32::from(w.viewport_size().height) < 800. * scale;
        let warning = (self.audio_warning && ready).then(|| {
            caption(i18n::t("trim-audio-unavailable"), p)
                .px_5()
                .py(px(4.))
                .text_color(p.warn)
        });
        let reduce = cx.global::<AppController>().prefs.reduce || cx.reduce_motion();
        let panel = crate::tool_layout::reveal(
            "trim-export-panel",
            false,
            false,
            self.panel_shown && (!narrow || self.panel_open),
            reduce,
            Some(self.export_panel(p, cx)),
        );
        let preview = col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .child(self.stage(p, cx))
            .children(warning);
        let upper = div()
            .relative()
            .flex()
            .flex_1()
            .min_h(rem_px(200.))
            .w_full()
            .child(preview)
            .map(|d| {
                if narrow {
                    d.child(
                        div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .bottom_0()
                            .flex()
                            .child(panel),
                    )
                } else {
                    d.child(panel)
                }
            });
        // Below this height the page scrolls instead of squeezing the controls.
        let min_height = if self.compact { 470. } else { 510. };
        let api_trims = self.api_trims(p, cx);
        let page = col()
            .w_full()
            .h_full()
            .min_h(rem_px(min_height))
            .child(separator())
            .child(self.header(narrow, p, cx))
            .child(separator())
            .child(upper)
            .child(separator())
            .child(self.transport(p, cx))
            .child(self.timeline(p, cx))
            .when(ready, |d| d.child(self.range_fields(p, cx)))
            .children(api_trims);
        let geometry = self.geometry.clone();
        let view_id = cx.entity_id();
        let measure = canvas(
            move |bounds, window, _| {
                if geometry.page.get() != bounds {
                    geometry.page.set(bounds);
                    window.on_next_frame(move |_, cx| cx.notify(view_id));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let body = div()
            .id("trimmer")
            .size_full()
            .overflow_y_scroll()
            .track_focus(&self.focus)
            .key_context("ClipXTrimmer")
            .on_key_down(cx.listener(Self::on_key))
            .on_drop::<ExternalPaths>(cx.listener(|v, paths: &ExternalPaths, _, cx| {
                let (valid, rejected) = clipx_media::partition_media_inputs(
                    paths.paths().iter().filter(|p| p.is_file()).cloned(),
                );
                if let Some(path) = valid.into_iter().next() {
                    v.open(path, cx);
                } else if let Some(message) = clipx_media::media_input_rejection_notice(&rejected) {
                    v.status = Status::Failed(message);
                    cx.notify();
                }
            }))
            .child(page);
        div().relative().size_full().child(measure).child(body)
    }
}

fn render_image(image: RawImage) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(image.width, image.height, image.bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

fn describe(info: &SourceMediaInfo) -> String {
    let mut parts = vec![info.ext.to_uppercase()];
    if info.has_video {
        parts.push(format!("{}×{}", info.width, info.height));
        if let Some(fps) = info.fps {
            parts.push(format!("{fps:.0} FPS"));
        }
        parts.push(info.video_codec.to_uppercase());
    }
    if info.has_audio {
        parts.push(info.audio_codec.to_uppercase());
    }
    parts.push(crate::library::format_bytes(info.size_bytes));
    parts.retain(|p| !p.is_empty());
    parts.join(" · ")
}

/// `M:SS.mmm`, with hours when needed.
pub(crate) fn format_time(seconds: f64) -> String {
    let ms = (seconds.max(0.) * 1000.).round() as u64;
    let (h, m, s, ms) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}.{ms:03}")
    } else {
        format!("{m:02}:{s:02}.{ms:03}")
    }
}

/// Accepts seconds, `M:SS` or `H:MM:SS`, each with an optional fraction.
fn parse_time(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut total = 0.;
    for part in parts {
        let value: f64 = part.trim().replace(',', ".").parse().ok()?;
        if !value.is_finite() || value < 0. {
            return None;
        }
        total = total * 60. + value;
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::{format_time, parse_time};

    #[::core::prelude::v1::test]
    fn times_round_trip() {
        for seconds in [0., 1.234, 61.5, 3723.009] {
            assert_eq!(parse_time(&format_time(seconds)), Some(seconds));
        }
        assert_eq!(parse_time("1:30,5"), Some(90.5));
        assert_eq!(parse_time("x"), None);
        assert_eq!(parse_time("-1"), None);
    }
}
