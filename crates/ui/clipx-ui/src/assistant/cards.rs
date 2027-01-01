//! Tool calls, the operations they started and the questions before they run.

use super::*;
use crate::{
    media_slot::{state_glyph, state_progress_bar, status_indicator},
    widgets::{settings_button, settings_primary_button},
};
use clipx_ai::{
    chat::{Target, ToolCall, ToolResult},
    history::{CardSnapshot, CardState},
    tools::Confirm,
};
use clipx_core::{
    State,
    media_ops::OperationState,
    removal::{PlannedItem, Removal},
};
use gpui_component::button::ButtonVariants;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

/// The longest arguments or result shown in an expanded call.
const DETAIL_CHARS: usize = 4000;
/// How tall arguments or a result grow before they scroll.
const DETAIL_HEIGHT: f32 = 150.;

pub(super) fn card(p: Palette) -> Div {
    col()
        .w_full()
        .flex_shrink_0()
        .p(px(10.))
        .gap(px(GAP))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(p.line.opacity(0.6))
        .bg(p.rail)
}

/// Icon tile, title and a line of detail: the head every card shares.
fn head(glyph: &str, tint: Hsla, title: &str, detail: &str, p: Palette) -> Div {
    row()
        .w_full()
        .min_w_0()
        .items_start()
        .gap(px(10.))
        .child(
            div()
                .size(px(26.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(GAP))
                .bg(tint.opacity(0.13))
                .child(icon(glyph).size(px(14.)).text_color(tint)),
        )
        .child(
            col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(
                    div()
                        // Long file names wrap rather than lose their ending.
                        .whitespace_normal()
                        .text_size(rem_px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .whitespace_normal()
                        .text_size(rem_px(11.5))
                        .text_color(p.dim)
                        .child(detail.to_string()),
                ),
        )
}

/// A download or operation as last read, or as it was last known.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Tracked {
    pub card: CardSnapshot,
    /// The service still knows it, so `card` is current.
    pub live: bool,
    /// The file is on disk right now.
    pub exists: bool,
    pub fraction: Option<f32>,
    pub speed: Option<String>,
    pub eta: Option<u64>,
    pub processing: bool,
    /// Waiting to try a failed download again.
    pub retrying: bool,
    /// The library entry, while there is one.
    pub download: Option<i64>,
    /// Its record is no longer in the library.
    pub removed: bool,
}

/// The card a tool's own result describes, for work no longer known.
fn recalled(result: &str) -> CardSnapshot {
    let v: serde_json::Value = serde_json::from_str(result).unwrap_or_default();
    let text = |key: &str| v[key].as_str().unwrap_or_default().to_string();
    let kind = match text("kind").as_str() {
        operation @ ("convert" | "compress" | "trim") => operation.to_string(),
        _ => "download".into(),
    };
    let file = ["file", "output"]
        .iter()
        .find_map(|key| v[*key].as_str())
        .map(PathBuf::from);
    let named = file
        .clone()
        .or_else(|| v["input"].as_str().map(PathBuf::from));
    let title = match text("name") {
        name if name.is_empty() => named.as_deref().map(file_name).unwrap_or_default(),
        name => name,
    };
    CardSnapshot {
        title,
        state: match text("state").as_str() {
            "completed" => CardState::Done,
            "failed" => CardState::Failed,
            "cancelled" => CardState::Cancelled,
            "paused" | "interrupted" => CardState::Paused,
            _ => CardState::Running,
        },
        audio: text("kind") == "audio",
        format: named
            .as_deref()
            .filter(|_| kind != "download")
            .and_then(extension)
            .unwrap_or_else(|| text("format")),
        height: v["height"].as_u64().and_then(|n| n.try_into().ok()),
        duration: v["duration_seconds"].as_u64(),
        size: v["size_bytes"].as_u64(),
        source: String::new(),
        file,
        thumbnail: None,
        error: text("error"),
        kind,
    }
}

fn extension(path: &Path) -> Option<String> {
    path.extension()?.to_str().map(str::to_ascii_lowercase)
}

fn present(path: &Path) -> Option<PathBuf> {
    (!path.as_os_str().is_empty()).then(|| path.to_path_buf())
}

/// Reads the services and the disk; run it off the interface thread.
pub(super) fn track(
    toolbox: &clipx_ai::tools::Toolbox,
    target: &Target,
    stored: Option<CardSnapshot>,
    result: &str,
) -> Tracked {
    let mut tracked = Tracked {
        card: stored.unwrap_or_else(|| recalled(result)),
        live: false,
        exists: false,
        fraction: None,
        speed: None,
        eta: None,
        processing: false,
        retrying: false,
        download: None,
        removed: false,
    };
    match target {
        Target::Download(id) => {
            let found = toolbox.downloads.get(*id);
            tracked.removed = found.is_none();
            if let Some(download) = found {
                let job = &download.job;
                tracked.live = true;
                tracked.download = Some(*id);
                tracked.processing = job.state == State::Processing;
                tracked.retrying = job.retry_in_secs.is_some();
                if let Some(progress) = &download.progress {
                    tracked.fraction = Some(progress.fraction);
                    tracked.speed = (progress.speed > 0.).then(|| {
                        format!("{}/s", crate::library::format_bytes(progress.speed as u64))
                    });
                    tracked.eta = progress.eta;
                }
                let audio = job.media_kind() == clipx_core::MediaKind::Audio;
                tracked.card = CardSnapshot {
                    kind: "download".into(),
                    title: job.name.clone(),
                    state: match job.state {
                        _ if tracked.retrying => CardState::Running,
                        State::Queued | State::Downloading | State::Processing => {
                            CardState::Running
                        }
                        State::Completed => CardState::Done,
                        State::Failed => CardState::Failed,
                        State::Cancelled => CardState::Cancelled,
                        State::Paused | State::Interrupted => CardState::Paused,
                    },
                    audio,
                    format: job.effective_extension().unwrap_or_default(),
                    height: job.meta.height.filter(|_| !audio),
                    duration: job.meta.duration,
                    size: job.size_bytes(),
                    source: job.meta.platform.clone(),
                    error: clipx_core::redact_sensitive(&job.error),
                    // A playlist has no single file.
                    file: present(&job.file).filter(|_| job.state == State::Completed),
                    thumbnail: present(&job.thumbnail),
                };
            }
        }
        Target::Operation { id, run } => {
            let found = (*run == toolbox.run)
                .then(|| toolbox.media.get(id))
                .flatten();
            if let Some(operation) = found {
                tracked.live = true;
                if operation.state == OperationState::Running {
                    tracked.fraction = Some(operation.progress);
                    tracked.speed = operation.speed.clone();
                    tracked.eta = operation.eta_secs;
                }
                let file = operation.output.clone();
                let shown = file.as_deref().unwrap_or(&operation.input);
                // What the library knows about the source also describes the result.
                let source = toolbox
                    .downloads
                    .list()
                    .into_iter()
                    .map(|d| d.job)
                    .find(|job| job.file == operation.input);
                let kind = operation.kind.prefix();
                let format = extension(shown).unwrap_or_default();
                tracked.card = CardSnapshot {
                    kind: kind.into(),
                    title: file_name(shown),
                    state: match operation.state {
                        OperationState::Pending
                        | OperationState::Queued
                        | OperationState::Running => CardState::Running,
                        OperationState::Completed => CardState::Done,
                        OperationState::Failed => CardState::Failed,
                        OperationState::Cancelled => CardState::Cancelled,
                    },
                    audio: matches!(
                        format.as_str(),
                        "mp3" | "m4a" | "flac" | "wav" | "ogg" | "opus" | "aac"
                    ),
                    format,
                    height: None,
                    // A trim is shorter than its source.
                    duration: source
                        .as_ref()
                        .and_then(|job| job.meta.duration)
                        .filter(|_| kind != "trim"),
                    size: file
                        .as_deref()
                        .and_then(|f| std::fs::metadata(f).ok())
                        .map(|m| m.len()),
                    source: String::new(),
                    thumbnail: source.and_then(|job| present(&job.thumbnail)),
                    error: clipx_core::redact_sensitive(
                        operation.error.as_deref().unwrap_or_default(),
                    ),
                    file: file.filter(|_| operation.state == OperationState::Completed),
                };
            }
        }
    }
    tracked.exists = tracked.card.file.as_deref().is_some_and(Path::exists);
    if tracked
        .card
        .thumbnail
        .as_deref()
        .is_some_and(|t| !t.exists())
    {
        tracked.card.thumbnail = None;
    }
    tracked
}

/// `1:02:03`, or `2:03` under an hour.
fn clock(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The key of what is said about a card's state.
fn state_key(tracked: &Tracked) -> &'static str {
    if tracked.removed {
        return if tracked.card.file.is_some() && !tracked.exists {
            "assistant-op-deleted"
        } else {
            "assistant-op-removed"
        };
    }
    match tracked.card.state {
        CardState::Done if tracked.card.file.is_some() && !tracked.exists => "assistant-op-missing",
        CardState::Done => "assistant-op-done",
        CardState::Failed => "assistant-op-failed",
        CardState::Cancelled => "assistant-op-cancelled",
        CardState::Paused => "assistant-op-paused",
        // Last seen running by an earlier session.
        CardState::Running if !tracked.live => "assistant-op-unknown",
        CardState::Running if tracked.processing => "assistant-op-processing",
        CardState::Running if tracked.fraction.is_none() => "assistant-op-queued",
        CardState::Running if tracked.card.kind == "download" => "assistant-op-downloading",
        CardState::Running => "assistant-op-running",
    }
}

/// How tall one line of a card's state is, which its icon is centred on.
const STATE_LINE: f32 = 16.;
const THUMB: f32 = 56.;

fn thumbnail(card: &CardSnapshot, p: Palette) -> Div {
    let glyph = match card.kind.as_str() {
        "convert" => "repeat",
        "compress" => "minimize-2",
        "trim" => "scissors",
        _ if card.audio => "music",
        _ => "film",
    };
    let frame = div()
        .relative()
        .size(rem_px(THUMB))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(GAP))
        .overflow_hidden()
        .bg(p.hover);
    match &card.thumbnail {
        // Out of the flow, so the picture's own shape never changes the frame's.
        Some(path) => frame.child(
            img(path.clone())
                .absolute()
                .inset_0()
                .size_full()
                .rounded(px(GAP))
                .object_fit(ObjectFit::Cover),
        ),
        None => frame.child(icon(glyph).size(px(20.)).text_color(p.dim)),
    }
}

/// The icon, its colour and, for work under way, how fast it turns: the ones the media
/// slots use for the same states.
fn indicator(tracked: &Tracked, p: Palette) -> (&'static str, Hsla, Option<Duration>) {
    let card = &tracked.card;
    let running = card.state == CardState::Running;
    if tracked.removed {
        return ("list-x", p.dim, None);
    }
    if running && !tracked.live {
        return ("clock", p.dim, None);
    }
    if card.state == CardState::Done && card.file.is_some() && !tracked.exists {
        return ("circle-alert", p.warn, None);
    }
    if tracked.retrying {
        return ("rotate-cw", p.accent, Some(Duration::from_millis(1200)));
    }
    if card.kind != "download" {
        return match card.state {
            CardState::Running if tracked.fraction.is_none() => ("clock", p.accent, None),
            CardState::Running => ("loader-circle", p.accent, Some(Duration::from_millis(1000))),
            CardState::Done => ("circle-check", p.ok, None),
            CardState::Failed => ("circle-alert", p.bad, None),
            CardState::Cancelled => ("circle-x", p.dim, None),
            CardState::Paused => ("pause", p.paused, None),
        };
    }
    let state = match card.state {
        CardState::Running if tracked.processing => State::Processing,
        CardState::Running if tracked.fraction.is_none() => State::Queued,
        CardState::Running => State::Downloading,
        CardState::Done => State::Completed,
        CardState::Failed => State::Failed,
        CardState::Cancelled => State::Cancelled,
        CardState::Paused => State::Paused,
    };
    (
        state_glyph(state),
        crate::library::progress_state_color(state, false, p),
        None,
    )
}

/// The failures of a download: earlier attempts and, when it stands failed, this one.
pub(super) struct History<'a> {
    pub earlier: &'a [String],
    pub open: bool,
    /// Its name among the conversation's saved card states.
    pub mark: String,
}

fn attempt_history(
    key: &str,
    history: History,
    current: Option<&str>,
    p: Palette,
    cx: &Context<AssistantPanel>,
) -> Div {
    let mark = history.mark;
    let count = history.earlier.len() + 1;
    let head = row()
        .id(SharedString::from(format!("attempts-{key}")))
        .w_full()
        .gap(px(5.))
        .cursor_pointer()
        .tab_index(0)
        .on_click(cx.listener(move |s, _, _, cx| s.toggle_call(&mark, cx)))
        .child(
            icon(if history.open {
                "chevron-down"
            } else {
                "chevron-right"
            })
            .size(px(12.))
            .flex_shrink_0()
            .text_color(p.dim),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(rem_px(11.))
                .text_color(p.dim)
                .child(i18n::t_args(
                    "assistant-op-attempt",
                    &[("count", (count as i64).into())],
                )),
        );
    let errors = history
        .earlier
        .iter()
        .map(String::as_str)
        .chain(current)
        .enumerate()
        .map(|(index, error)| {
            let error = if error.is_empty() {
                i18n::t("assistant-op-failed")
            } else {
                error.to_string()
            };
            div()
                .w_full()
                .whitespace_normal()
                .text_size(rem_px(11.))
                .text_color(p.text_secondary)
                .child(format!("{}. {error}", index + 1))
        });
    col()
        .w_full()
        .gap(px(4.))
        .child(head)
        .when(history.open, |d| {
            d.child(
                col()
                    .id(SharedString::from(format!("attempt-errors-{key}")))
                    .w_full()
                    .max_h(rem_px(DETAIL_HEIGHT))
                    .overflow_y_scroll()
                    .gap(px(3.))
                    .children(errors),
            )
        })
}

pub(super) fn tracked_card(
    key: &str,
    tracked: &Tracked,
    history: History,
    p: Palette,
    cx: &Context<AssistantPanel>,
) -> Div {
    let item = &tracked.card;
    let running = item.state == CardState::Running && tracked.live;
    let state = state_key(tracked);
    let (glyph, tint, spin) = indicator(tracked, p);
    let meta: Vec<String> = [
        (!item.format.is_empty()).then(|| item.format.to_uppercase()),
        item.height.map(|h| format!("{h}p")),
        item.duration.map(clock),
        item.size.map(crate::library::format_bytes),
        (!item.source.is_empty()).then(|| item.source.clone()),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut status = vec![i18n::t(state)];
    if running {
        status.extend(
            tracked
                .fraction
                .map(|f| format!("{:.0}%", f.clamp(0., 1.) * 100.)),
        );
        status.extend(tracked.speed.clone());
        status.extend(tracked.eta.map(crate::library::format_eta));
    }
    let title = if item.title.is_empty() {
        i18n::t("assistant-op-untitled")
    } else {
        item.title.clone()
    };
    let text = col()
        .flex_1()
        .min_w_0()
        .gap(px(3.))
        .child(
            div()
                .truncate()
                .text_size(rem_px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .when(!meta.is_empty(), |d| {
            d.child(
                div()
                    .truncate()
                    .text_size(rem_px(11.))
                    .text_color(p.dim)
                    .child(meta.join(" · ")),
            )
        })
        .child(
            row()
                .w_full()
                .items_start()
                .gap(px(5.))
                .child(
                    div()
                        .h(rem_px(STATE_LINE))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .child(status_indicator(glyph, tint, spin)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .line_height(rem_px(STATE_LINE))
                        .text_size(rem_px(11.))
                        .text_color(p.text_secondary)
                        .child(status.join(" · ")),
                ),
        )
        .when(running, |d| {
            d.child(div().w_full().pt(px(3.)).child(state_progress_bar(
                SharedString::from(format!("card-progress-{key}")),
                tracked.fraction.filter(|_| !tracked.processing),
                !cx.reduce_motion(),
                tint,
                p,
            )))
        });
    let action = |name: &str, label: &str| {
        settings_button(SharedString::from(format!("{name}-{key}")), p, cx)
            .rounded(px(PILL))
            .label(i18n::t(label))
    };
    let mut actions = Vec::new();
    if let Some(file) = item.file.clone().filter(|_| tracked.exists) {
        let folder = file.parent().map(Path::to_path_buf);
        actions.push(
            action("open-file", "ctx-open-file")
                .on_click(move |_, _, _| clipx_platform::open(file.clone())),
        );
        if let Some(folder) = folder {
            actions.push(
                action("open-folder", "ctx-open-folder")
                    .on_click(move |_, _, _| clipx_platform::open(folder.clone())),
            );
        }
    }
    if let Some(id) = tracked.download.filter(|_| item.state == CardState::Done) {
        actions.push(
            action("locate", "assistant-op-locate")
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Locate(id)))),
        );
    }
    card(p)
        .child(
            row()
                .w_full()
                .min_w_0()
                .items_start()
                .gap(px(10.))
                .child(thumbnail(item, p))
                .child(text),
        )
        .map(|d| {
            let failed = item.state == CardState::Failed;
            let current = failed.then_some(item.error.as_str());
            if !history.earlier.is_empty() {
                d.child(attempt_history(key, history, current, p, cx))
            } else if let Some(error) = current.filter(|e| !e.is_empty()) {
                d.child(
                    div()
                        .w_full()
                        .line_clamp(3)
                        .whitespace_normal()
                        .text_size(rem_px(11.))
                        .text_color(p.text_secondary)
                        .child(error.to_string()),
                )
            } else {
                d
            }
        })
        .when(!actions.is_empty(), |d| {
            d.child(row().w_full().flex_wrap().gap(px(6.)).children(actions))
        })
}

/// The translation key of a tool's name, with `prefix` saying which text is wanted.
pub(super) fn tool_key(prefix: &str, tool: &str) -> String {
    format!("assistant-{prefix}-{}", tool.replace('_', "-"))
}

/// JSON indented for reading; anything else as it is.
fn pretty(text: &str) -> String {
    serde_json::from_str::<serde_json::Value>(text)
        .and_then(|value| serde_json::to_string_pretty(&value))
        .unwrap_or_else(|_| text.to_string())
}

fn clipped(text: &str) -> String {
    match text.char_indices().nth(DETAIL_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

fn tool_glyph(tool: &str) -> &'static str {
    match tool {
        "start_download" | "retry_download" | "wait_for_download" | "get_download" => "download",
        "list_downloads" => "search",
        "convert_media" => "repeat",
        "compress_media" => "minimize-2",
        "trim_media" => "scissors",
        "set_favorite" => "star",
        "list_profiles" | "get_profile" | "create_profile" | "update_profile"
        | "select_profile" | "delete_profile" => "settings-2",
        "cancel_download" | "cancel_operation" => "circle-x",
        "remove_from_library" => "list-x",
        "delete_media_files" => "trash",
        _ => "activity",
    }
}

/// One call as a single line that opens to show what was sent and what came back.
#[allow(clippy::too_many_arguments)]
pub(super) fn tool_row(
    call: &ToolCall,
    result: Option<&ToolResult>,
    running: bool,
    open: bool,
    key: String,
    // Its name among the conversation's saved card states.
    mark: String,
    p: Palette,
    cx: &Context<AssistantPanel>,
) -> Div {
    let (glyph, tint) = match result {
        Some(r) if r.ok => ("check", p.ok),
        Some(_) => ("circle-alert", p.bad),
        None if running => ("loader-circle", p.accent),
        None => ("wrench", p.dim),
    };
    let status = icon(glyph).size(px(12.)).flex_shrink_0().text_color(tint);
    let status = if result.is_none() && running && !cx.reduce_motion() {
        status
            .with_animation(
                SharedString::from(format!("spin-{key}")),
                Animation::new(Duration::from_millis(900)).repeat(),
                |icon, t| icon.transform(Transformation::rotate(gpui::percentage(t))),
            )
            .into_any_element()
    } else {
        status.into_any_element()
    };
    // Long JSON scrolls inside its own box.
    let block = |id: String, title: &str, text: String| {
        col()
            .w_full()
            .flex_shrink_0()
            .gap(px(4.))
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(rem_px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.dim)
                    .child(i18n::t(title)),
            )
            .child(
                div()
                    .id(SharedString::from(id))
                    .w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    .max_h(rem_px(DETAIL_HEIGHT))
                    .overflow_y_scroll()
                    .p(px(GAP))
                    .rounded(px(6.))
                    .bg(p.input_bg)
                    .whitespace_normal()
                    .font_family(META_FONT)
                    .text_size(rem_px(11.))
                    .line_height(relative(1.45))
                    .text_color(p.text_secondary)
                    .child(clipped(&pretty(&text))),
            )
    };
    let arguments_id = format!("arguments-{key}");
    let result_id = format!("result-{key}");
    let toggle = mark.clone();
    let label = i18n::t(&tool_key("tool", &call.name));
    col()
        .w_full()
        .flex_shrink_0()
        .rounded(px(GAP))
        .border_1()
        .border_color(p.line.opacity(0.5))
        .child(
            row()
                .id(SharedString::from(format!("tool-{key}")))
                .w_full()
                .gap(px(GAP))
                .px(px(GAP))
                .py(px(5.))
                .rounded(px(GAP))
                .cursor_pointer()
                .tab_index(0)
                .hover(|d| d.bg(p.hover))
                .focus_visible(|d| d.bg(p.hover))
                .on_click(cx.listener(move |s, _, _, cx| s.toggle_call(&toggle, cx)))
                .child(
                    icon(tool_glyph(&call.name))
                        .size(px(12.))
                        .flex_shrink_0()
                        .text_color(p.dim),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(rem_px(11.5))
                        .text_color(p.text_secondary)
                        .child(label),
                )
                .child(status)
                .child(
                    icon(if open {
                        "chevron-down"
                    } else {
                        "chevron-right"
                    })
                    .size(px(12.))
                    .flex_shrink_0()
                    .text_color(p.dim),
                ),
        )
        .when(open, |d| {
            d.child(
                col()
                    .w_full()
                    .flex_shrink_0()
                    .gap(px(GAP))
                    .p(px(GAP))
                    .border_t_1()
                    .border_color(p.line.opacity(0.5))
                    .child(block(
                        arguments_id,
                        "assistant-tool-arguments",
                        call.arguments.to_string(),
                    ))
                    .when_some(result, |d, r| {
                        d.child(block(result_id, "assistant-tool-result", r.content.clone()))
                    }),
            )
        })
}

/// A path as people read it, without the prefix Windows adds to resolved ones.
fn shown_path(path: &Path) -> String {
    let text = path.display().to_string();
    text.strip_prefix(r"\\?\")
        .map(str::to_string)
        .unwrap_or(text)
}

/// Exactly what a removal will touch: each record, its files and their sizes. Removing
/// from the library and deleting files look and read differently.
fn removal_card(
    tool: &str,
    removal: Removal,
    items: &[PlannedItem],
    p: Palette,
    cx: &Context<AssistantPanel>,
) -> Div {
    let deletes = removal == Removal::File;
    let (glyph, tint, note, allow) = if deletes {
        (
            "trash",
            p.bad,
            "assistant-removal-deletes",
            "assistant-removal-delete",
        )
    } else {
        (
            "list-x",
            p.warn,
            "assistant-removal-keeps",
            "assistant-removal-remove",
        )
    };
    let files: usize = items.iter().map(|i| i.files.len()).sum();
    let bytes: u64 = items.iter().flat_map(|i| &i.files).map(|f| f.size).sum();
    let line = |text: String| {
        div()
            .w_full()
            .whitespace_normal()
            .text_size(rem_px(11.))
            .text_color(p.dim)
            .child(text)
    };
    let list = items.iter().map(|item| {
        col()
            .w_full()
            .flex_shrink_0()
            .gap(px(2.))
            .child(
                div()
                    .w_full()
                    .whitespace_normal()
                    .text_size(rem_px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(item.name.clone()),
            )
            .children(item.files.iter().map(|file| {
                line(format!(
                    "{} · {}",
                    shown_path(&file.path),
                    crate::library::format_bytes(file.size)
                ))
            }))
            .when(item.files.is_empty(), |d| {
                d.child(line(i18n::t("assistant-removal-no-file")))
            })
    });
    let button = if deletes {
        Button::new("assistant-allow").danger()
    } else {
        settings_primary_button("assistant-allow")
    };
    card(p)
        .border_color(tint.opacity(0.45))
        .child(head(
            glyph,
            tint,
            &i18n::t(&tool_key("ask", tool)),
            &i18n::t(note),
            p,
        ))
        .child(
            col()
                .id("assistant-removal-list")
                .w_full()
                .max_h(rem_px(200.))
                .overflow_y_scroll()
                .gap(px(GAP))
                .p(px(GAP))
                .rounded(px(6.))
                .bg(p.input_bg)
                .children(list),
        )
        .child(line(i18n::t_args(
            "assistant-removal-total",
            &[
                ("items", (items.len() as i64).into()),
                ("files", (files as i64).into()),
                ("size", crate::library::format_bytes(bytes).into()),
            ],
        )))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .justify_end()
                .gap(px(GAP))
                .pt(px(10.))
                .border_t_1()
                .border_color(p.line.opacity(0.5))
                .child(
                    settings_button("assistant-deny", p, cx)
                        .rounded(px(PILL))
                        .label(i18n::t("assistant-confirm-cancel"))
                        .on_click(cx.listener(|s, _, _, cx| s.answer(false, cx))),
                )
                .child(
                    button
                        .rounded(px(PILL))
                        .label(i18n::t(allow))
                        .on_click(cx.listener(|s, _, _, cx| s.answer(true, cx))),
                ),
        )
}

pub(super) fn confirmation_card(prompt: &Confirm, p: Palette, cx: &Context<AssistantPanel>) -> Div {
    if let Some((removal, items)) = &prompt.removal {
        return removal_card(&prompt.tool, *removal, items, p, cx);
    }
    let tint = if prompt.destructive { p.bad } else { p.warn };
    card(p)
        .child(head(
            "shield-check",
            tint,
            &i18n::t(&tool_key("ask", &prompt.tool)),
            &prompt.detail,
            p,
        ))
        .when(prompt.repeated, |d| {
            d.child(
                div()
                    .w_full()
                    .whitespace_normal()
                    .text_size(rem_px(11.5))
                    .text_color(p.warn)
                    .child(i18n::t("assistant-confirm-repeated")),
            )
        })
        .child(
            row()
                .w_full()
                .flex_wrap()
                .justify_end()
                .gap(px(GAP))
                .pt(px(10.))
                .border_t_1()
                .border_color(p.line.opacity(0.5))
                .child(
                    settings_button("assistant-deny", p, cx)
                        .rounded(px(PILL))
                        .label(i18n::t("assistant-confirm-cancel"))
                        .on_click(cx.listener(|s, _, _, cx| s.answer(false, cx))),
                )
                .child(
                    settings_primary_button("assistant-allow")
                        .rounded(px(PILL))
                        .label(i18n::t("assistant-confirm-allow"))
                        .on_click(cx.listener(|s, _, _, cx| s.answer(true, cx))),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::{CardState, recalled};

    #[test]
    fn a_forgotten_operation_keeps_what_its_result_said() {
        let card = recalled(
            r#"{"kind":"convert","state":"completed","input":"/v/a.mp4","output":"/v/a.mp3"}"#,
        );
        assert_eq!(
            (card.title.as_str(), card.format.as_str()),
            ("a.mp3", "mp3")
        );
        assert_eq!(card.state, CardState::Done);
        let download =
            recalled(r#"{"kind":"audio","name":"Song","format":"mp3","state":"queued"}"#);
        assert_eq!(
            (download.kind.as_str(), download.title.as_str()),
            ("download", "Song")
        );
        assert!(download.audio && download.file.is_none());
    }
}
