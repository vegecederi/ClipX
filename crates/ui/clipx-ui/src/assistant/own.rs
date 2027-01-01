//! The user's own messages: shown with edit and delete, and rewritten in place.

use super::{messages::file_chip, *};
use crate::widgets::{settings_button, settings_primary_button};
use gpui_component::input::Textarea;
use std::path::Path;

impl AssistantPanel {
    pub(super) fn own_message(
        &self,
        at: usize,
        text: &str,
        attachments: &[String],
        last: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let message = col().w_full().flex_shrink_0().items_end().py(px(4.));
        if self.editing == Some(at) {
            return message.child(self.editor(p, cx));
        }
        let group = SharedString::from(format!("assistant-message-{at}"));
        // Nothing is rewritten under a reply that is still being written.
        let idle = self.replying().is_none();
        // Their room is kept while hidden, so nothing moves when they show.
        let actions = row()
            .w(px(2. * MESSAGE_ACTION + 2.))
            .h(px(MESSAGE_ACTION))
            .flex_shrink_0()
            .justify_end()
            .gap(px(2.))
            .opacity(0.)
            .group_hover(group.clone(), |d| d.opacity(1.))
            .when(idle && last, |d| {
                let label = i18n::t("assistant-edit");
                d.child(
                    round_button(("assistant-edit", at), "pencil", label, false, p, cx)
                        .size(px(MESSAGE_ACTION))
                        .with_size(glyph_size(12.))
                        .on_click(cx.listener(move |s, _, w, cx| s.start_edit(at, w, cx))),
                )
            })
            .when(idle, |d| {
                let label = i18n::t("assistant-message-delete");
                d.child(
                    round_button(("assistant-remove", at), "trash", label, false, p, cx)
                        .size(px(MESSAGE_ACTION))
                        .with_size(glyph_size(12.))
                        .on_click(
                            cx.listener(move |s, _, w, cx| s.confirm_message_deletion(at, w, cx)),
                        ),
                )
            });
        let chips = attachments
            .iter()
            .map(|path| file_chip(&file_name(Path::new(path)), p));
        let body = col()
            .min_w_0()
            .items_end()
            .gap(px(5.))
            .children(chips)
            .when(!text.is_empty(), |d| {
                d.child(
                    div()
                        .max_w_full()
                        .min_w_0()
                        .px(px(PAD))
                        .py(px(GAP))
                        .rounded(px(PAD))
                        .rounded_br(px(4.))
                        .bg(p.accent.opacity(0.13))
                        .whitespace_normal()
                        .child(text.to_string()),
                )
            });
        message.child(
            row()
                .group(group)
                .max_w(relative(0.94))
                .min_w_0()
                .gap(px(6.))
                .child(actions)
                .child(body),
        )
    }

    fn editor(&self, p: Palette, cx: &Context<Self>) -> Div {
        let field = crate::clipboard::multiline(
            &self.edit_input,
            Textarea::new(&self.edit_input)
                .appearance(false)
                .bordered(false)
                .aria_label(i18n::t("assistant-edit")),
        );
        col()
            .w_full()
            .p(px(6.))
            .gap(px(6.))
            .rounded(px(PAD))
            .border_1()
            .border_color(p.accent)
            .bg(p.input_bg)
            .child(field)
            .child(
                row()
                    .w_full()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(GAP))
                    .child(
                        settings_button("assistant-edit-cancel", p, cx)
                            .rounded(px(PILL))
                            .label(i18n::t("action-cancel"))
                            .on_click(cx.listener(|s, _, w, cx| s.cancel_edit(w, cx))),
                    )
                    .child(
                        settings_primary_button("assistant-edit-send")
                            .rounded(px(PILL))
                            .label(i18n::t("assistant-edit-send"))
                            .disabled(!self.config.configured)
                            .on_click(cx.listener(|s, _, w, cx| s.confirm_edit(w, cx))),
                    ),
            )
    }

    fn start_edit(&mut self, at: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(Turn::User { text, .. }) = self.conversations[self.current].turns.get(at) else {
            return;
        };
        let text = text.clone();
        self.editing = Some(at);
        self.edit_input
            .update(cx, |input, cx| input.set_value(text, w, cx));
        let focus = self.edit_input.focus_handle(cx);
        w.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn cancel_edit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.editing = None;
        self.focus_composer(w, cx);
        cx.notify();
    }

    /// Replaces the message, drops what answered it and asks again.
    pub(super) fn confirm_edit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.editing else {
            return;
        };
        let text = self.edit_input.read(cx).value().trim().to_string();
        if self.replying().is_some() || !self.config.configured {
            return;
        }
        let conversation = &mut self.conversations[self.current];
        let Some(Turn::User { attachments, .. }) = conversation.turns.get(at) else {
            return;
        };
        let attachments = attachments.clone();
        if text.is_empty() && attachments.is_empty() {
            return;
        }
        conversation.rewind(at);
        self.follower.rewound(conversation);
        conversation.turns.push(Turn::User { text, attachments });
        conversation.note_preferences();
        self.editing = None;
        self.save(self.current);
        self.focus_composer(w, cx);
        self.generate(self.current, cx);
    }

    fn confirm_message_deletion(&mut self, at: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.confirm_danger(
            "assistant-message-delete-title",
            i18n::t("assistant-message-delete-body"),
            w,
            cx,
            move |s, cx| s.delete_message(at, cx),
        );
    }

    fn delete_message(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.replying().is_some() {
            return;
        }
        self.editing = None;
        let conversation = &mut self.conversations[self.current];
        conversation.rewind(at);
        self.follower.rewound(conversation);
        if conversation.turns.is_empty() {
            // Nothing is left to keep on disk.
            let _ = self
                .history
                .try_send(session::Write::Delete(conversation.id));
        } else {
            self.save(self.current);
        }
        cx.notify();
    }
}

/// The edit and delete buttons under a message.
const MESSAGE_ACTION: f32 = 22.;
