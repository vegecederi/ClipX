//! A reply that failed: what kind of failure, what to do, and the details for whoever
//! needs them. Everything shown was sanitized where it was received.

use super::{cards, *};
use crate::clippy_settings::Failure;
use crate::widgets::settings_button;
use clipx_ai::{Error, chat::FailureDetail};
use gpui_component::Sizable;

fn title(error: Error) -> &'static str {
    match error {
        Error::Unauthorized | Error::Forbidden | Error::MissingKey | Error::InvalidKey => {
            "assistant-failed-auth"
        }
        Error::RateLimited { .. } => "assistant-failed-rate",
        Error::Unreachable
        | Error::Timeout
        | Error::InvalidUrl
        | Error::InsecureUrl
        | Error::NotFound
        | Error::Server(_) => "assistant-failed-connection",
        Error::ModelNotFound | Error::ToolsUnsupported | Error::InvalidModel => {
            "assistant-failed-model"
        }
        Error::ContextTooLong => "assistant-failed-context",
        Error::Rejected(_) | Error::BadResponse | Error::Cancelled => "assistant-failed-request",
    }
}

/// The technical account of a failure, as shown and as copied.
fn details(error: Error, known: Option<&FailureDetail>) -> String {
    let status = known.and_then(|d| d.status).or(match error {
        Error::Server(status) | Error::Rejected(status) => Some(status),
        _ => None,
    });
    let mut lines = Vec::new();
    if let Some(status) = status {
        lines.push(format!("HTTP {status}"));
    }
    if let Some(detail) = known {
        lines.push(format!("{} · {}", detail.provider, detail.model));
    }
    match known.map(|d| d.message.as_str()).filter(|m| !m.is_empty()) {
        Some(message) => lines.push(message.to_string()),
        None => lines.push(error.to_string()),
    }
    lines.join("\n")
}

impl AssistantPanel {
    pub(super) fn failure_card(
        &self,
        at: usize,
        error: Error,
        retry: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let conversation = &self.conversations[self.current];
        let mark = format!("{at}:error");
        let open = conversation.open.contains(&mark);
        let text = details(error, conversation.failures.get(&at));
        let copied = text.clone();
        let dismissed = format!("{at}:error");
        let toggle = row()
            .id(("assistant-failure-details", at))
            .w_full()
            .gap(px(5.))
            .cursor_pointer()
            .tab_index(0)
            .on_click(cx.listener(move |s, _, _, cx| s.toggle_call(&mark, cx)))
            .child(
                icon(if open {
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
                    .child(i18n::t("assistant-failed-details")),
            );
        cards::card(p)
            .border_color(p.bad.opacity(0.35))
            .child(
                row()
                    .w_full()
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
                            .bg(p.bad.opacity(0.13))
                            .child(icon("circle-alert").size(px(14.)).text_color(p.bad)),
                    )
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .whitespace_normal()
                                    .text_size(rem_px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(i18n::t(title(error))),
                            )
                            .child(
                                div()
                                    .whitespace_normal()
                                    .text_size(rem_px(11.5))
                                    .text_color(p.text_secondary)
                                    .child(Failure::Ai(error).text()),
                            ),
                    )
                    .child(
                        round_button(
                            ("assistant-failure-dismiss", at),
                            "x",
                            i18n::t("assistant-failed-dismiss"),
                            false,
                            p,
                            cx,
                        )
                        .size(px(20.))
                        .with_size(glyph_size(12.))
                        .on_click(cx.listener(move |s, _, _, cx| s.dismiss_notice(&dismissed, cx))),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .flex_wrap()
                    .gap(px(GAP))
                    .when(retry, |d| {
                        d.child(
                            settings_button(("assistant-retry", at), p, cx)
                                .rounded(px(PILL))
                                .icon(icon("rotate-cw").size(px(12.)))
                                .label(i18n::t("assistant-retry"))
                                .on_click(cx.listener(|s, _, _, cx| s.retry(cx))),
                        )
                    })
                    .child(open_settings_button("assistant-fix", false, p, cx)),
            )
            .child(toggle)
            .when(open, |d| {
                d.child(
                    div()
                        .id(("assistant-failure-text", at))
                        .w_full()
                        .max_h(rem_px(160.))
                        .overflow_y_scroll()
                        .p(px(GAP))
                        .rounded(px(6.))
                        .bg(p.input_bg)
                        .whitespace_normal()
                        .font_family(META_FONT)
                        .text_size(rem_px(11.))
                        .text_color(p.text_secondary)
                        .child(text),
                )
                .child(
                    row().w_full().child(
                        settings_button(("assistant-failure-copy", at), p, cx)
                            .rounded(px(PILL))
                            .icon(icon("copy").size(px(12.)))
                            .label(i18n::t("assistant-failed-copy"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                            }),
                    ),
                )
            })
    }
}
