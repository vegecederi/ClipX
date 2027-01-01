//! The user's and the assistant's messages.

use super::{cards, interact, *};
use crate::{clippy_settings::Failure, media_slot::status_indicator, widgets::settings_button};
use clipx_ai::{
    chat::{Notice, Turn},
    history::{CardState, Happening},
    plan::StepState,
};
use gpui_component::{
    ActiveTheme,
    highlighter::HighlightTheme,
    text::{TextView, TextViewStyle},
};

impl AssistantPanel {
    /// The current conversation, with the reply on its way at the end.
    pub(super) fn transcript(&self, p: Palette, cx: &Context<Self>) -> Div {
        let conversation = &self.conversations[self.current];
        let running = self.reply_of(conversation.id);
        let turns = &conversation.turns;
        let mut list = col().w_full().flex_shrink_0().gap(px(GAP)).py(px(GUTTER));
        let last_user = turns.iter().rposition(|t| matches!(t, Turn::User { .. }));
        let plans = clipx_ai::plan::plans(turns);
        // Downloads already given their card: one each, however often they were tried.
        let mut carded = std::collections::HashSet::new();
        // What a step still "in progress" turns into once no reply is working on it.
        let ended = match turns.last() {
            _ if running.is_some() => None,
            Some(Turn::Assistant {
                notice: Some(Notice::Stopped),
                ..
            }) => Some(StepState::Cancelled),
            Some(Turn::Assistant {
                notice: Some(Notice::Failed(_) | Notice::Refused | Notice::ToolLimit),
                ..
            }) => Some(StepState::Failed),
            _ => Some(StepState::Pending),
        };
        for (at, turn) in turns.iter().enumerate() {
            match turn {
                Turn::User { text, attachments } => {
                    let last = Some(at) == last_user;
                    list = list.child(self.own_message(at, text, attachments, last, p, cx));
                }
                Turn::Assistant {
                    text,
                    calls,
                    notice,
                    ..
                } => {
                    if !text.is_empty() {
                        list = list.child(markdown(conversation.id, at, text, false, cx));
                    }
                    for call in calls {
                        let result = match turns.get(at + 1) {
                            Some(Turn::Results(results)) => {
                                results.iter().find(|r| r.call_id == call.id)
                            }
                            _ => None,
                        };
                        // Suggestions are drawn under the answer instead.
                        if call.name == clipx_ai::tools::SUGGEST {
                            continue;
                        }
                        if call.name == clipx_ai::tools::ASK {
                            if let Some(result) = result {
                                list = list.child(interact::answered_card(call, result, p));
                            } else if let Some(asking) = running.and_then(|r| r.asking.as_ref())
                                && asking.call_id == call.id
                                && at + 1 == turns.len()
                            {
                                list = list.child(self.question_card(asking, p, cx));
                            }
                            continue;
                        }
                        // Shown as the plan itself, where it was first made.
                        if call.name == clipx_ai::plan::PLAN {
                            if let Some((index, plan)) = plans
                                .iter()
                                .enumerate()
                                .find(|(_, p)| p.at == at && p.call_id == call.id)
                            {
                                // Only the latest plan was cut short by how the reply ended.
                                let ended = ended.map(|state| {
                                    if index + 1 == plans.len() {
                                        state
                                    } else {
                                        StepState::Pending
                                    }
                                });
                                let mark = format!("{at}:{}", call.id);
                                list = list.child(self.plan_card(plan, ended, mark, p, cx));
                            }
                            continue;
                        }
                        let mark = format!("{at}:{}", call.id);
                        // Call ids repeat between replies on some providers.
                        let key = format!("{}-{at}-{}", conversation.id, call.id);
                        let active = running.is_some_and(|r| r.active.as_ref() == Some(&call.id))
                            && at + 1 == turns.len();
                        list = list.child(cards::tool_row(
                            call,
                            result,
                            active,
                            conversation.open.contains(&mark),
                            key,
                            mark,
                            p,
                            cx,
                        ));
                        if let Some(target) = result.and_then(|r| r.target.as_ref()) {
                            let first = conversation.first_attempt(&target.key());
                            let latest = conversation.latest_attempt(&first);
                            let tracked = self
                                .tracked
                                .iter()
                                .find(|(t, _)| t.key() == latest)
                                .map(|(_, tracked)| tracked);
                            if let Some(tracked) = tracked
                                && carded.insert(first.clone())
                            {
                                let card_key = format!("{}-{at}-{}", conversation.id, call.id);
                                let mark = format!("attempts:{first}");
                                let history = cards::History {
                                    earlier: conversation
                                        .attempts
                                        .get(&first)
                                        .map_or(&[], Vec::as_slice),
                                    open: conversation.open.contains(&mark),
                                    mark,
                                };
                                list = list
                                    .child(cards::tracked_card(&card_key, tracked, history, p, cx));
                            }
                        }
                        if result.is_none()
                            && at + 1 == turns.len()
                            && let Some(pending) = running.and_then(|r| r.confirm.as_ref())
                            && pending.call_id == call.id
                        {
                            list = list.child(cards::confirmation_card(&pending.prompt, p, cx));
                        }
                    }
                    if let Some(notice) = notice {
                        let last = at + 1 == turns.len() && running.is_none();
                        let last = last && calls.is_empty();
                        match notice {
                            // Dismissed from view; the turn and its details are kept.
                            Notice::Failed(_)
                                if conversation.hidden.contains(&format!("{at}:error")) => {}
                            Notice::Failed(error) => {
                                list = list.child(self.failure_card(at, *error, last, p, cx));
                            }
                            other => list = list.child(self.notice(*other, last, p, cx)),
                        }
                    }
                }
                Turn::Results(_) => {}
                Turn::Event(happenings) => {
                    list = list.children(happenings.iter().map(|h| event_line(h, p)));
                }
            }
        }
        if let Some(running) = running {
            if !running.partial.is_empty() {
                list = list.child(markdown(
                    conversation.id,
                    turns.len(),
                    &running.partial,
                    true,
                    cx,
                ));
            }
            if running.stopping {
                list = list.child(status("assistant-stopping", p));
            } else if running.partial.is_empty()
                && running.confirm.is_none()
                && running.asking.is_none()
            {
                // What is being done, or else one of a few ways of saying "wait".
                let doing = running.active.as_ref().and_then(|active| {
                    turns.iter().rev().find_map(|t| match t {
                        Turn::Assistant { calls, .. } => calls
                            .iter()
                            .find(|c| &c.id == active)
                            .map(|c| cards::tool_key("tool", &c.name)),
                        _ => None,
                    })
                });
                let phrase = doing.unwrap_or_else(|| {
                    let pick = (running.seed / 7) as usize + turns.len();
                    PHRASES[pick % PHRASES.len()].to_string()
                });
                list = list.child(thinking(i18n::t(&phrase), p, cx));
            }
        } else if self.config.configured {
            let offered = conversation.suggestions();
            if !offered.is_empty() {
                list = list.child(self.suggestion_buttons(offered, p, cx));
            }
        }
        list
    }

    fn notice(&self, notice: Notice, last: bool, p: Palette, cx: &Context<Self>) -> Div {
        let (glyph, tint, text) = match notice {
            Notice::Stopped => ("square", p.dim, i18n::t("assistant-notice-stopped")),
            Notice::MaxTokens => ("circle-alert", p.warn, i18n::t("assistant-notice-length")),
            Notice::Refused => ("circle-alert", p.warn, i18n::t("assistant-notice-refused")),
            Notice::ToolLimit => ("circle-alert", p.warn, i18n::t("assistant-notice-limit")),
            Notice::Failed(error) => ("circle-alert", p.bad, Failure::Ai(error).text()),
        };
        let retry = last && matches!(notice, Notice::Failed(_) | Notice::Stopped);
        let settings = matches!(notice, Notice::Failed(_));
        col()
            .w_full()
            .flex_shrink_0()
            .gap(px(6.))
            .child(
                row()
                    .w_full()
                    .items_start()
                    .gap(px(6.))
                    .child(
                        icon(glyph)
                            .size(px(12.))
                            .mt(px(2.))
                            .flex_shrink_0()
                            .text_color(tint),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal()
                            .text_size(rem_px(11.5))
                            .text_color(tint)
                            .child(text),
                    ),
            )
            .when(retry, |d| {
                d.child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(px(GAP))
                        .child(
                            settings_button("assistant-retry", p, cx)
                                .rounded(px(PILL))
                                .label(i18n::t("assistant-retry"))
                                .on_click(cx.listener(|s, _, _, cx| s.retry(cx))),
                        )
                        .when(settings, |d| {
                            d.child(open_settings_button("assistant-fix", false, p, cx))
                        }),
                )
            })
    }
}

/// What ClipX told the assistant, shown where it happened.
fn event_line(happening: &Happening, p: Palette) -> Div {
    let (glyph, tint, key) = match happening.state {
        CardState::Failed => ("circle-alert", p.bad, "assistant-event-failed"),
        CardState::Cancelled => ("circle-x", p.dim, "assistant-event-cancelled"),
        CardState::Paused => ("pause", p.paused, "assistant-event-interrupted"),
        CardState::Done | CardState::Running => ("circle-check", p.ok, "assistant-event-done"),
    };
    row()
        .w_full()
        .flex_shrink_0()
        .justify_center()
        .items_start()
        .gap(px(6.))
        .py(px(2.))
        .child(
            div()
                .h(rem_px(16.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .child(status_indicator(glyph, tint, None)),
        )
        .child(
            div()
                .min_w_0()
                .whitespace_normal()
                .line_height(rem_px(16.))
                .text_size(rem_px(11.))
                .text_color(p.dim)
                .child(i18n::t_args(
                    key,
                    &[("title", happening.title.clone().into())],
                )),
        )
}

/// The finished reply takes the place of the streamed one under the same identity.
fn markdown(conversation: u64, turn: usize, text: &str, streaming: bool, cx: &App) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex_shrink_0()
        .line_height(relative(1.5))
        .child(
            TextView::markdown(
                SharedString::from(format!("assistant-markdown-{conversation}-{turn}")),
                safe_markdown(text),
            )
            .style(markdown_style(cx))
            // Words written by a model never make the app fetch or open a local thing.
            .image_source(|_| ImageSource::Resource(Resource::Embedded("icons/clippy.svg".into())))
            .on_link_click(|url, _, _, cx| {
                if opens_in_browser(url) {
                    cx.open_url(url);
                }
            })
            .link_tooltip(|url, w, cx| crate::widgets::ClipxTooltip::new(url.clone()).build(w, cx))
            .stream_fade(streaming && !cx.reduce_motion())
            .selectable(true),
        )
}

fn opens_in_browser(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
}

/// Outside code, turns images into plain links and HTML tags into text.
fn safe_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fence: Option<&str> = None;
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        if let Some(open) = fence {
            if start.starts_with(open) {
                fence = None;
            }
            out.push_str(line);
            continue;
        }
        if let Some(open) = ["```", "~~~"].into_iter().find(|f| start.starts_with(f)) {
            fence = Some(open);
            out.push_str(line);
            continue;
        }
        let mut code = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '`' => code = !code,
                '!' if !code && chars.peek() == Some(&'[') => continue,
                '<' if !code
                    && chars
                        .peek()
                        .is_some_and(|n| n.is_ascii_alphabetic() || matches!(n, '/' | '!')) =>
                {
                    // A web address in angle brackets is a link, not a tag.
                    let rest: String = chars.clone().take(7).collect();
                    if !rest.starts_with("http") && !rest.starts_with("mailto:") {
                        out.push('\\');
                    }
                }
                _ => {}
            }
            out.push(c);
        }
    }
    out
}

/// Paragraph rhythm, headings at the panel's own scale, and code and tables that scroll
/// sideways inside a narrow panel.
fn markdown_style(cx: &App) -> TextViewStyle {
    let mut code_block = StyleRefinement::default().p(px(10.)).rounded(px(GAP));
    code_block.overflow.x = Some(Overflow::Scroll);
    let mut table = StyleRefinement::default();
    table.overflow.x = Some(Overflow::Scroll);
    let is_dark = cx.theme().mode.is_dark();
    TextViewStyle {
        paragraph_gap: rems(0.55),
        heading_base_font_size: px(13. * ui_scale()),
        highlight_theme: if is_dark {
            HighlightTheme::default_dark()
        } else {
            HighlightTheme::default_light()
        },
        code_block,
        table,
        is_dark,
        ..Default::default()
    }
}

/// A file named in a message or waiting in the composer.
pub(super) fn file_chip(name: &str, p: Palette) -> Div {
    row()
        .max_w_full()
        .min_w_0()
        .gap(px(6.))
        .px(px(GAP))
        .py(px(4.))
        .rounded(px(GAP))
        .border_1()
        .border_color(p.line.opacity(0.7))
        .bg(p.rail)
        .text_size(rem_px(11.5))
        .child(icon("file").size(px(12.)).flex_shrink_0().text_color(p.dim))
        .child(div().min_w_0().truncate().child(name.to_string()))
}

fn status(key: &str, p: Palette) -> Div {
    div()
        .flex_shrink_0()
        .text_size(rem_px(SECONDARY))
        .text_color(p.dim)
        .child(i18n::t(key))
}

/// Ways of saying a reply is on its way.
const PHRASES: [&str; 5] = [
    "assistant-thinking",
    "assistant-clipping",
    "assistant-processing",
    "assistant-working",
    "assistant-connecting",
];
/// The line the phrase and its dots share.
const PHRASE_LINE: f32 = 16.;

/// `text` with a soft light at `t` of its way across.
fn shine(text: &str, t: f32, p: Palette) -> StyledText {
    let length = text.chars().count() as f32;
    let centre = t * (length + 10.) - 5.;
    let highlights: Vec<_> = text
        .char_indices()
        .enumerate()
        .map(|(index, (byte, c))| {
            let near = (1. - (index as f32 - centre).abs() / 4.).max(0.);
            let style = HighlightStyle {
                color: Some(p.dim.blend(p.text.opacity(near))),
                ..Default::default()
            };
            (byte..byte + c.len_utf8(), style)
        })
        .collect();
    StyledText::new(text.to_string()).with_highlights(highlights)
}

/// Four dots going round the corners of a small square, then the phrase. The dots keep to
/// their own box, so nothing beside them moves.
fn thinking_dots(cx: &App) -> Div {
    const DOT: f32 = 3.;
    const STEP: f32 = 5.;
    let corners: [(f32, f32); 4] = [(0., 0.), (STEP, 0.), (STEP, STEP), (0., STEP)];
    let color = Palette::for_app(cx).dim;
    let dots = (0..4).map(|index| {
        let dot = div()
            .absolute()
            .size(px(DOT))
            .rounded_full()
            .bg(color)
            .left(px(corners[index].0))
            .top(px(corners[index].1));
        if cx.reduce_motion() {
            return dot.into_any_element();
        }
        dot.with_animation(
            ("assistant-thinking-dot", index),
            Animation::new(Duration::from_millis(1600)).repeat(),
            move |d, t| {
                let at = t * 4.;
                let from = (index + at as usize) % 4;
                let (a, b) = (corners[from], corners[(from + 1) % 4]);
                // Eased within each step, with a short rest in the corner.
                let moved = gpui::ease_in_out((at.fract() / 0.8).min(1.));
                d.left(px(a.0 + (b.0 - a.0) * moved))
                    .top(px(a.1 + (b.1 - a.1) * moved))
            },
        )
        .into_any_element()
    });
    div()
        .relative()
        .size(px(DOT + STEP))
        .flex_shrink_0()
        .children(dots)
}

fn thinking(phrase: String, p: Palette, cx: &App) -> Div {
    let words = div()
        .min_w_0()
        .truncate()
        .line_height(rem_px(PHRASE_LINE))
        .text_size(rem_px(SECONDARY))
        .text_color(p.dim);
    let words = if cx.reduce_motion() {
        words.child(phrase).into_any_element()
    } else {
        words
            .with_animation(
                "assistant-thinking-shine",
                Animation::new(Duration::from_millis(1800)).repeat(),
                move |d, t| d.child(shine(&phrase, t, p)),
            )
            .into_any_element()
    };
    row()
        .w_full()
        .flex_shrink_0()
        .items_center()
        .gap(px(8.))
        .child(thinking_dots(cx))
        .child(words)
}

#[cfg(test)]
mod tests {
    use super::{opens_in_browser, safe_markdown};

    #[test]
    fn replies_cannot_load_images_or_open_local_things() {
        assert_eq!(
            safe_markdown("![x](https://a.example/?q=1)"),
            "[x](https://a.example/?q=1)"
        );
        assert_eq!(safe_markdown("<img src=x>"), "\\<img src=x>");
        assert_eq!(
            safe_markdown("<https://a.example> 1 < 2"),
            "<https://a.example> 1 < 2"
        );
        let code = "`![a](b)`\n```\n<div>![a](b)\n```\n";
        assert_eq!(safe_markdown(code), code);
        assert!(opens_in_browser("HTTPS://a.example"));
        assert!(!opens_in_browser("file:///etc/passwd"));
        assert!(!opens_in_browser("javascript:alert(1)"));
    }
}
