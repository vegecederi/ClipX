//! What the model asks or offers: question cards and next-step buttons.

use super::{cards, *};
use clipx_ai::{
    chat::{ToolCall, ToolResult},
    tools::{Answer, Question},
};
use gpui_component::{Sizable, input::Input};

/// A question waiting for the person.
pub(super) struct Asking {
    pub call_id: String,
    pub question: Question,
    pub reply: SyncSender<Option<Answer>>,
    /// Positions of the picked options.
    pub picked: Vec<usize>,
}

impl Asking {
    pub(super) fn toggle(&mut self, option: usize) {
        if let Some(at) = self.picked.iter().position(|p| *p == option) {
            self.picked.remove(at);
            return;
        }
        if !self.question.multiple {
            self.picked.clear();
        }
        self.picked.push(option);
    }

    /// `None` until something was picked or written.
    fn answer(&self, written: &str) -> Option<Answer> {
        let written = written.trim();
        let custom = (self.question.custom && !written.is_empty()).then(|| written.to_string());
        let mut picked = self.picked.clone();
        picked.sort_unstable();
        let selected: Vec<_> = picked
            .iter()
            .filter_map(|&i| self.question.options.get(i).cloned())
            .collect();
        (custom.is_some() || !selected.is_empty()).then_some(Answer { selected, custom })
    }
}

impl AssistantPanel {
    fn pick(&mut self, option: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(asking) = self.replying_mut().and_then(|r| r.asking.as_mut()) else {
            return;
        };
        asking.toggle(option);
        // One choice or one's own words, not both.
        if !asking.question.multiple {
            self.answer_input
                .update(cx, |input, cx| input.set_value("", w, cx));
        }
        cx.notify();
    }

    pub(super) fn clear_answer(&self, w: &mut Window, cx: &mut Context<Self>) {
        self.answer_input
            .update(cx, |input, cx| input.set_value("", w, cx));
    }

    pub(super) fn confirm_answer(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let written = self.answer_input.read(cx).value().to_string();
        let Some(running) = self.replying_mut() else {
            return;
        };
        let Some(answer) = running.asking.as_ref().and_then(|a| a.answer(&written)) else {
            return;
        };
        if let Some(asking) = running.asking.take() {
            let _ = asking.reply.send(Some(answer));
        }
        self.clear_answer(w, cx);
        cx.notify();
    }

    fn dismiss_question(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(asking) = self.replying_mut().and_then(|r| r.asking.take()) {
            let _ = asking.reply.send(None);
            self.clear_answer(w, cx);
            cx.notify();
        }
    }

    pub(super) fn question_card(&self, asking: &Asking, p: Palette, cx: &Context<Self>) -> Div {
        let question = &asking.question;
        let options = question.options.iter().enumerate().map(|(index, option)| {
            let picked = asking.picked.contains(&index);
            let mark = div()
                .size(px(16.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                // Round for one choice, square for several.
                .rounded(px(if question.multiple { 4. } else { PILL }))
                .border_1()
                .border_color(if picked { p.accent } else { p.line })
                .when(picked, |d| d.bg(p.accent.opacity(0.16)))
                .when(picked, |d| {
                    d.child(icon("check").size(px(11.)).text_color(p.accent))
                });
            div()
                .id(("assistant-option", index))
                .w_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(RADIUS))
                .border_1()
                .border_color(if picked {
                    p.accent.opacity(0.5)
                } else {
                    p.line.opacity(0.5)
                })
                .when(picked, |d| d.bg(p.accent.opacity(0.08)))
                .cursor_pointer()
                .tab_index(0)
                .hover(|d| d.bg(p.hover))
                .active(|d| d.bg(p.selected))
                .focus_visible(|d| d.border_color(p.accent))
                .on_click(cx.listener(move |s, _, w, cx| s.pick(index, w, cx)))
                .child(mark)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .text_size(rem_px(12.5))
                        .child(option.clone()),
                )
        });
        let written = self.answer_input.read(cx).value().to_string();
        let ready = asking.answer(&written).is_some();
        let card = cards::card(p)
            .border_color(p.accent.opacity(0.35))
            .child(
                row()
                    .w_full()
                    .items_start()
                    .gap(px(GAP))
                    .child(
                        icon("circle-question-mark")
                            .size(px(16.))
                            .mt(px(2.))
                            .flex_shrink_0()
                            .text_color(p.accent),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(question.question.clone()),
                    ),
            )
            .when(question.multiple && !question.options.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(rem_px(11.))
                        .text_color(p.dim)
                        .child(i18n::t("assistant-question-multiple")),
                )
            })
            .when(!question.options.is_empty(), |d| {
                d.child(col().w_full().gap(px(6.)).children(options))
            })
            .when(question.custom, |d| {
                d.child(
                    crate::widgets::settings_field(false, p)
                        .w_full()
                        .px(px(10.))
                        .rounded(px(RADIUS))
                        .child(
                            div().flex_1().min_w_0().child(crate::clipboard::input(
                                &self.answer_input,
                                Input::new(&self.answer_input)
                                    .small()
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false),
                            )),
                        ),
                )
            })
            .child(
                row()
                    .w_full()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(GAP))
                    .child(
                        crate::widgets::settings_button("assistant-dismiss-question", p, cx)
                            .rounded(px(PILL))
                            .label(i18n::t("assistant-question-dismiss"))
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss_question(w, cx))),
                    )
                    .child(
                        crate::widgets::settings_primary_button("assistant-answer")
                            .rounded(px(PILL))
                            .label(i18n::t("assistant-question-confirm"))
                            .disabled(!ready)
                            .on_click(cx.listener(|s, _, w, cx| s.confirm_answer(w, cx))),
                    ),
            );
        div()
            .w_full()
            .flex_shrink_0()
            .child(appear("assistant-question", card, cx))
    }

    /// Buttons for what could be asked next. Clicking sends the words as a message.
    pub(super) fn suggestion_buttons(
        &self,
        offered: Vec<String>,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let buttons = offered.into_iter().enumerate().map(|(index, text)| {
            let send = text.clone();
            div()
                .id(("assistant-next", index))
                .max_w_full()
                .px(px(PAD))
                .py(px(5.))
                .rounded(px(PILL))
                .border_1()
                .border_color(p.accent.opacity(0.28))
                .bg(p.accent.opacity(0.07))
                .text_size(rem_px(11.5))
                .whitespace_normal()
                .cursor_pointer()
                .tab_index(0)
                .hover(|d| {
                    d.bg(p.accent.opacity(0.16))
                        .border_color(p.accent.opacity(0.5))
                })
                .active(|d| d.bg(p.accent.opacity(0.24)))
                .focus_visible(|d| d.border_color(p.accent))
                .on_click(cx.listener(move |s, _, _, cx| s.ask(send.clone(), cx)))
                .child(text)
        });
        let wrapped = row()
            .w_full()
            .flex_wrap()
            .gap(px(6.))
            .pt(px(2.))
            .children(buttons);
        div()
            .w_full()
            .flex_shrink_0()
            .child(appear("assistant-suggestions", wrapped, cx))
    }
}

/// Fades a new element in, unless motion is reduced.
fn appear(id: &'static str, element: Div, cx: &App) -> AnyElement {
    if cx.reduce_motion() {
        return element.into_any_element();
    }
    element
        .with_animation(
            id,
            Animation::new(Duration::from_millis(220)).with_easing(gpui::ease_in_out),
            |d, t| d.opacity(t),
        )
        .into_any_element()
}

/// A question that was already dealt with, and what came of it.
pub(super) fn answered_card(call: &ToolCall, result: &ToolResult, p: Palette) -> Div {
    let question = call.arguments["question"].as_str().unwrap_or_default();
    let outcome: serde_json::Value = serde_json::from_str(&result.content).unwrap_or_default();
    let mut answers: Vec<String> = outcome["selected"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    answers.extend(outcome["custom"].as_str().map(str::to_string));
    cards::card(p)
        .gap(px(6.))
        .child(
            div()
                .w_full()
                .whitespace_normal()
                .text_size(rem_px(11.5))
                .text_color(p.text_secondary)
                .child(question.to_string()),
        )
        .map(|d| {
            if answers.is_empty() {
                d.child(
                    div()
                        .text_size(rem_px(11.))
                        .text_color(p.dim)
                        .child(i18n::t("assistant-question-unanswered")),
                )
            } else {
                d.child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(answers.into_iter().map(|answer| {
                            div()
                                .max_w_full()
                                .px(px(10.))
                                .py(px(3.))
                                .rounded(px(PILL))
                                .bg(p.accent.opacity(0.13))
                                .whitespace_normal()
                                .text_size(rem_px(11.5))
                                .child(answer)
                        })),
                )
            }
        })
}

#[cfg(test)]
mod tests {
    use super::{Asking, Question};

    #[test]
    fn an_answer_needs_a_choice_or_words_and_single_choice_replaces() {
        let (reply, _answer) = std::sync::mpsc::sync_channel(1);
        let mut asking = Asking {
            call_id: "c".into(),
            question: Question {
                question: "?".into(),
                options: vec!["a".into(), "b".into()],
                multiple: false,
                custom: false,
            },
            reply,
            picked: Vec::new(),
        };
        assert!(asking.answer("ignored when not accepted").is_none());
        asking.toggle(0);
        asking.toggle(1);
        assert_eq!(asking.answer("").unwrap().selected, ["b"]);
        asking.question.multiple = true;
        asking.toggle(0);
        assert_eq!(asking.answer("").unwrap().selected, ["a", "b"]);
    }
}
