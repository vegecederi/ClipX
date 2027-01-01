//! The message field, the model picker and the send button.

use super::{messages, *};
use gpui_component::input::Textarea;
use std::path::Path;

/// Files one message may carry.
pub(super) const MAX_ATTACHMENTS: usize = 5;

impl AssistantPanel {
    pub(super) fn composer(&self, p: Palette, w: &Window, cx: &Context<Self>) -> Div {
        let focused = self.input.focus_handle(cx).is_focused(w);
        let has_content =
            !self.input.read(cx).value().trim().is_empty() || !self.attachments.is_empty();
        let busy = self.replying().is_some();
        let can_send = has_content && !busy && self.config.configured;
        let field = crate::clipboard::multiline(
            &self.input,
            Textarea::new(&self.input)
                .appearance(false)
                .bordered(false)
                .aria_label(i18n::t("assistant-placeholder")),
        );
        // The listed models, the chosen one, and the way to the rest in Settings.
        let current = self.config.settings.model();
        let mut models = self.config.models.clone();
        if !current.is_empty() && !models.contains(&current) {
            models.insert(0, current.clone());
        }
        let chosen = models.iter().position(|m| *m == current);
        let mut options = models.clone();
        options.push(i18n::t("assistant-model-manage"));
        let model = crate::widgets::droplist_minimal(
            "assistant-model",
            if current.is_empty() {
                i18n::t("assistant-model-none")
            } else {
                current
            },
            options,
            chosen,
            false,
            false,
            px(260.),
            p,
            cx,
            move |_: &mut Self, index, _, cx| match models.get(index) {
                Some(model) => cx.emit(Event::PickModel(model.clone())),
                None => cx.emit(Event::OpenSettings),
            },
        );
        let attach_label = i18n::t("assistant-attach");
        let attach = round_button("assistant-attach", "paperclip", attach_label, false, p, cx)
            .disabled(self.attachments.len() >= MAX_ATTACHMENTS)
            .on_click(cx.listener(|s, _, w, cx| s.attach(w, cx)));
        let chips = self.attachments.iter().enumerate().map(|(index, path)| {
            let label = i18n::t("assistant-attach-remove");
            let name = file_name(Path::new(path));
            messages::file_chip(&name, p).pr(px(2.)).child(
                round_button(("assistant-detach", index), "x", label, false, p, cx)
                    .size(px(20.))
                    .with_size(glyph_size(11.))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if index < s.attachments.len() {
                            s.attachments.remove(index);
                            cx.notify();
                        }
                    })),
            )
        });
        let stop = Button::new("assistant-stop")
            .primary()
            .size(px(BUTTON))
            .p_0()
            .flex_shrink_0()
            .rounded(px(PILL))
            .icon(icon("square"))
            .with_size(glyph_size(11.))
            .tooltip(i18n::t("assistant-stop"))
            .accessibility_label(i18n::t("assistant-stop"))
            .disabled(self.replying().is_some_and(|r| r.stopping))
            .on_click(cx.listener(|s, _, _, cx| s.stop(cx)));
        let send = Button::new("assistant-send")
            .primary()
            .size(px(BUTTON))
            .p_0()
            .flex_shrink_0()
            .rounded(px(PILL))
            .icon(icon("arrow-up"))
            .with_size(glyph_size(BUTTON_ICON))
            .tooltip(i18n::t("assistant-send"))
            .accessibility_label(i18n::t("assistant-send"))
            .disabled(!can_send)
            .on_click(cx.listener(|s, _, w, cx| s.submit(w, cx)));
        let composer = col()
            .w_full()
            .flex_shrink_0()
            .px(px(PAD))
            .pb(px(GAP))
            .gap(px(6.))
            .when_some(self.slash_menu(p, cx), |d, menu| d.child(menu))
            .child(
                col()
                    .w_full()
                    .p(px(6.))
                    .gap(px(4.))
                    .rounded(px(PAD))
                    .border_1()
                    .border_color(if focused { p.accent } else { p.line })
                    .bg(p.input_bg)
                    .when(!self.attachments.is_empty(), |d| {
                        d.child(
                            row()
                                .w_full()
                                .flex_wrap()
                                .gap(px(6.))
                                .px(px(2.))
                                .pt(px(2.))
                                .children(chips),
                        )
                    })
                    .child(if cx.reduce_motion() {
                        field.into_any_element()
                    } else {
                        let out = self.hint.fading;
                        div()
                            .w_full()
                            .child(field)
                            .with_animation(
                                (if out { "hint-out" } else { "hint-in" }, self.hint.shown),
                                Animation::new(HINT_FADE),
                                move |d, t| d.opacity(if out { 1. - t } else { t }),
                            )
                            .into_any_element()
                    })
                    .child(
                        row()
                            .w_full()
                            .gap(px(4.))
                            // The model name gives way first in a narrow panel.
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .overflow_hidden()
                                    .child(model),
                            )
                            .child(attach)
                            .child(if busy { stop } else { send }),
                    ),
            );
        self.slash_keys(composer, cx)
    }
}
