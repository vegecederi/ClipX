//! The saved conversations: search, date groups and deletion.

use super::*;
use crate::media_slot::status_indicator;
use gpui_component::{
    Sizable, WindowExt,
    input::Input,
    menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem},
};
use std::rc::Rc;

/// The heading a conversation started `days` days ago is listed under.
fn group(days: i64) -> &'static str {
    match days {
        ..=0 => "assistant-history-today",
        1 => "assistant-history-yesterday",
        2..=6 => "assistant-history-week",
        _ => "assistant-history-older",
    }
}

fn local_day(ms: u64) -> i64 {
    clipx_platform::utc_to_local_secs((ms / 1000) as i64).div_euclid(86_400)
}

/// Whether `needle`, already lowercase, is in anything that was said.
fn mentions(conversation: &Conversation, needle: &str) -> bool {
    needle.is_empty()
        || conversation
            .name
            .as_ref()
            .is_some_and(|name| name.to_lowercase().contains(needle))
        || conversation.turns.iter().any(|turn| match turn {
            Turn::User { text, .. } | Turn::Assistant { text, .. } => {
                text.to_lowercase().contains(needle)
            }
            Turn::Results(_) | Turn::Event(_) => false,
        })
}

impl AssistantPanel {
    pub(super) fn history(&self, p: Palette, w: &Window, cx: &Context<Self>) -> Div {
        let view = col()
            .w_full()
            .gap(px(2.))
            .py(px(GUTTER))
            .flex_grow(1.)
            .flex_shrink_0();
        let anything = self
            .conversations
            .iter()
            .any(|c| !c.prefs.temporary && c.label().is_some());
        let view = if anything {
            view.child(self.search_field(p, w, cx).mb(px(GAP)))
        } else {
            view
        };
        self.saved_list(view, false, p, cx)
    }

    pub(super) fn search_field(&self, p: Palette, _: &Window, _: &Context<Self>) -> Div {
        crate::widgets::settings_field(false, p)
            .w_full()
            .flex_shrink_0()
            .px(px(10.))
            .gap(px(GAP))
            .rounded(px(PILL))
            .child(
                icon("search")
                    .size(px(BUTTON_ICON))
                    .flex_shrink_0()
                    .text_color(p.dim),
            )
            .child(
                div().flex_1().min_w_0().child(crate::clipboard::input(
                    &self.search,
                    Input::new(&self.search)
                        .small()
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false),
                )),
            )
    }

    /// Adds the saved conversations that match the search, under their dates. `compact`
    /// keeps the actions out of sight until the pointer is on a row.
    pub(super) fn saved_list(
        &self,
        mut view: Div,
        compact: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        // Newest first; temporary ones are not history.
        let saved: Vec<_> = self
            .conversations
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, c)| !c.prefs.temporary)
            .filter_map(|(index, c)| Some((index, c, c.label()?)))
            .collect();
        let nothing = |glyph, title: &str, hint: &str| {
            if compact {
                div()
                    .w_full()
                    .px(px(PAD))
                    .py(px(GAP))
                    .whitespace_normal()
                    .text_size(rem_px(11.5))
                    .text_color(p.dim)
                    .child(i18n::t(title))
            } else {
                empty(glyph, title, hint, p)
            }
        };
        if saved.is_empty() {
            return view.child(nothing(
                "message-square",
                "assistant-history-empty",
                "assistant-history-empty-hint",
            ));
        }
        let needle = self.search.read(cx).value().trim().to_lowercase();
        let today = local_day(now_ms());
        let mut found: Vec<_> = saved
            .into_iter()
            .filter(|(_, c, _)| mentions(c, &needle))
            .collect();
        // Pinned ones have their own section, above the dates.
        if compact {
            found.sort_by_key(|(_, c, _)| !c.pinned);
        }
        if found.is_empty() {
            return view.child(nothing(
                "search",
                "assistant-history-no-match",
                "assistant-history-no-match-hint",
            ));
        }
        let mut heading = "";
        for (index, conversation, title) in found {
            let id = conversation.id;
            let under = if compact && conversation.pinned {
                "assistant-history-pinned"
            } else {
                group(today - local_day(id))
            };
            if under != heading {
                heading = under;
                view = view.child(section_title(under, p).px(px(PAD)).pt(px(GAP)));
            }
            view = view.child(self.history_entry(index, title, compact, p, cx));
        }
        view
    }

    fn history_entry(
        &self,
        index: usize,
        title: String,
        compact: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let conversation = &self.conversations[index];
        let id = conversation.id;
        let pinned = conversation.pinned;
        let group = SharedString::from(format!("assistant-saved-{index}"));
        let panel = cx.weak_entity();
        let menu_title = title.clone();
        let menu = move |menu: PopupMenu| {
            conversation_menu(menu, panel.clone(), id, menu_title.clone(), pinned, p)
        };
        let actions =
            if compact {
                let menu = menu.clone();
                row()
                    .flex_shrink_0()
                    .opacity(0.)
                    .group_hover(group.clone(), |d| d.opacity(1.))
                    .child(
                        round_button(
                            ("assistant-more", index),
                            "ellipsis",
                            i18n::t("assistant-history-more"),
                            false,
                            p,
                            cx,
                        )
                        .dropdown_menu_with_anchor(Anchor::TopRight, move |m, _, _| menu(m)),
                    )
            } else {
                let title = title.clone();
                row()
                    .flex_shrink_0()
                    .gap(px(2.))
                    .child(
                        round_button(
                            ("assistant-rename", index),
                            "pencil",
                            i18n::t("assistant-history-rename"),
                            false,
                            p,
                            cx,
                        )
                        .on_click(cx.listener(move |s, _, w, cx| s.start_rename(id, w, cx))),
                    )
                    .child(
                        round_button(
                            ("assistant-forget", index),
                            "trash",
                            i18n::t("assistant-history-delete"),
                            false,
                            p,
                            cx,
                        )
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.confirm_deletion(id, title.clone(), w, cx)
                        })),
                    )
            };
        let line = history_row(
            index,
            title,
            index == self.current,
            self.reply_of(id)
                .map(|r| r.confirm.is_some() || r.asking.is_some()),
            (self.renaming == Some(id)).then(|| self.rename_field(p, cx)),
            actions,
            p,
            cx.listener(move |s, _, w, cx| {
                s.close_peek(cx);
                s.open_conversation(id, cx);
                s.clear_answer(w, cx);
                s.focus_composer(w, cx);
            }),
        );
        if compact {
            line.id(("assistant-saved", index))
                .group(group)
                .context_menu(move |m, _, _| menu(m))
                .into_any_element()
        } else {
            line.into_any_element()
        }
    }

    fn toggle_pinned(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(index) = self.index_of(id) {
            let conversation = &mut self.conversations[index];
            conversation.pinned = !conversation.pinned;
            self.save(index);
            cx.notify();
        }
    }

    fn confirm_deletion(&mut self, id: u64, title: String, w: &mut Window, cx: &mut Context<Self>) {
        self.confirm_danger(
            "assistant-delete-title",
            i18n::t_args("assistant-delete-body", &[("title", title.into())]),
            w,
            cx,
            move |s, cx| s.delete_conversation(id, cx),
        );
    }

    fn rename_field(&self, p: Palette, cx: &Context<Self>) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .rounded(px(6.))
            .border_1()
            .border_color(p.accent)
            .bg(p.input_bg)
            .capture_action(cx.listener(|s, _: &gpui_component::input::Escape, w, cx| {
                cx.stop_propagation();
                s.renaming = None;
                s.focus_composer(w, cx);
                cx.notify();
            }))
            .child(crate::clipboard::input(
                &self.rename_input,
                Input::new(&self.rename_input)
                    .small()
                    .appearance(false)
                    .bordered(false)
                    .focus_bordered(false)
                    .aria_label(i18n::t("assistant-history-rename")),
            ))
    }

    fn start_rename(&mut self, id: u64, w: &mut Window, cx: &mut Context<Self>) {
        let Some(label) = self
            .index_of(id)
            .and_then(|i| self.conversations[i].label())
        else {
            return;
        };
        self.renaming = Some(id);
        self.rename_input
            .update(cx, |input, cx| input.set_value(label, w, cx));
        let focus = self.rename_input.focus_handle(cx);
        w.focus(&focus, cx);
        cx.notify();
    }

    /// Keeps what was written; an empty name goes back to the first words.
    pub(super) fn finish_rename(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.renaming.take() else {
            return;
        };
        let name = self.rename_input.read(cx).value().trim().to_string();
        if let Some(index) = self.index_of(id) {
            let conversation = &mut self.conversations[index];
            if name.is_empty() {
                conversation.name = None;
            } else if conversation.label().as_deref() != Some(name.as_str()) {
                conversation.name = Some(name);
                conversation.titled = true;
            }
            self.save(index);
        }
        cx.notify();
    }

    /// ClipX's confirmation for something that cannot be taken back.
    pub(super) fn confirm_danger(
        &mut self,
        title: &'static str,
        body: String,
        w: &mut Window,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Context<Self>) + Clone + 'static,
    ) {
        let panel = cx.weak_entity();
        w.open_dialog(cx, move |dialog, _, _| {
            let panel = panel.clone();
            let action = action.clone();
            let confirm = move |cx: &mut App| {
                let _ = panel.update(cx, |s, cx| action(s, cx));
            };
            let enter = confirm.clone();
            dialog
                .centered()
                .w(px(430.))
                .title(i18n::t(title))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .whitespace_normal()
                        .child(body.clone()),
                )
                .on_ok(move |_, _, cx| {
                    enter(cx);
                    true
                })
                .footer(
                    row()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("cancel-delete")
                                .ghost()
                                .label(i18n::t("action-cancel"))
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-delete")
                                .danger()
                                .label(i18n::t("assistant-delete-confirm"))
                                .on_click(move |_, w, cx| {
                                    confirm(cx);
                                    w.close_dialog(cx)
                                }),
                        ),
                )
        });
    }
}

/// Nothing to list: an icon, what that means and what to do about it.
fn empty(glyph: &str, title: &str, hint: &str, p: Palette) -> Div {
    col()
        .w_full()
        .flex_grow(1.)
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(GAP))
        .py(px(32.))
        .text_center()
        .child(
            div()
                .size(px(44.))
                .mb(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(PILL))
                .bg(p.accent.opacity(0.12))
                .child(icon(glyph).size(px(20.)).text_color(p.accent)),
        )
        .child(
            div()
                .w_full()
                .text_size(rem_px(15.))
                .font_weight(FontWeight::BOLD)
                .whitespace_normal()
                .child(i18n::t(title)),
        )
        .child(
            div()
                .w_full()
                .px(px(PAD))
                .text_color(p.dim)
                .whitespace_normal()
                .child(i18n::t(hint)),
        )
}

fn section_title(key: &str, p: Palette) -> Div {
    div()
        .pb(px(4.))
        .text_size(rem_px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_secondary)
        .child(i18n::t(key))
}

/// What can be done with a saved conversation. Each runs after the menu has closed, so
/// that what it focuses keeps the focus.
fn conversation_menu(
    menu: PopupMenu,
    panel: WeakEntity<AssistantPanel>,
    id: u64,
    title: String,
    pinned: bool,
    p: Palette,
) -> PopupMenu {
    type Action = Rc<dyn Fn(&mut AssistantPanel, &mut Window, &mut Context<AssistantPanel>)>;
    let item = |key: &'static str, glyph: &str, action: Action| {
        let panel = panel.clone();
        PopupMenuItem::element(move |_, _| crate::library::menu_row(i18n::t(key), "", p))
            .icon(icon(glyph).small())
            .accessibility_label(i18n::t(key))
            .on_click(move |_, w, cx| {
                let panel = panel.clone();
                let action = action.clone();
                w.defer(cx, move |w, cx| {
                    let _ = panel.update(cx, |s, cx| action(s, w, cx));
                });
            })
    };
    menu.min_w(px(200.))
        .item(item(
            "assistant-history-rename",
            "pencil",
            Rc::new(move |s, w, cx| s.start_rename(id, w, cx)),
        ))
        .item(item(
            if pinned {
                "assistant-history-unpin"
            } else {
                "assistant-history-pin"
            },
            if pinned { "pin-off" } else { "pin" },
            Rc::new(move |s, _, cx| s.toggle_pinned(id, cx)),
        ))
        .item(item(
            "assistant-history-delete",
            "trash",
            Rc::new(move |s, w, cx| s.confirm_deletion(id, title.clone(), w, cx)),
        ))
}

/// A saved conversation: one line, filled when it is the open one.
#[allow(clippy::too_many_arguments)]
fn history_row(
    index: usize,
    title: String,
    selected: bool,
    // A reply under way, and whether it waits for the user.
    replying: Option<bool>,
    // The field that takes the title's place while it is renamed.
    renaming: Option<Div>,
    actions: Div,
    p: Palette,
    open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    row()
        .w_full()
        .flex_shrink_0()
        .gap(px(2.))
        .pr(px(4.))
        .rounded(px(RADIUS))
        .map(|d| {
            if selected {
                d.bg(p.accent.opacity(0.12))
            } else {
                d.hover(|d| d.bg(p.hover))
            }
        })
        .child(
            div()
                .id(("assistant-conversation", index))
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.))
                .h(rem_px(38.))
                .pl(px(PAD))
                .rounded(px(RADIUS))
                .border_1()
                .border_color(gpui::transparent_black())
                .cursor_pointer()
                .tab_index(0)
                .focus_visible(|d| d.border_color(p.accent))
                // Clicks in the field being written in are not for the row.
                .when(renaming.is_none(), |d| d.on_click(open))
                .child(match replying {
                    None => icon("message-square")
                        .size(px(BUTTON_ICON))
                        .flex_shrink_0()
                        .text_color(if selected { p.accent } else { p.dim })
                        .into_any_element(),
                    Some(true) => status_indicator("shield-check", p.warn, None),
                    Some(false) => status_indicator(
                        "loader-circle",
                        p.accent,
                        Some(Duration::from_millis(1000)),
                    ),
                })
                .map(|d| match renaming {
                    Some(field) => d.child(field),
                    None => d.child(
                        div()
                            .id(("assistant-conversation-title", index))
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(rem_px(12.5))
                            .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD))
                            .tooltip(crate::widgets::tooltip(title.clone()))
                            .child(title),
                    ),
                }),
        )
        .child(actions)
}

#[cfg(test)]
mod tests {
    use super::{Conversation, Turn, group, mentions};

    #[test]
    fn conversations_are_grouped_by_age_and_found_by_what_was_said() {
        assert_eq!(group(0), "assistant-history-today");
        assert_eq!(group(1), "assistant-history-yesterday");
        assert_eq!(group(6), "assistant-history-week");
        assert_eq!(group(7), "assistant-history-older");
        let mut conversation = Conversation::default();
        conversation.turns.push(Turn::User {
            text: "Baixe o Podcast".into(),
            attachments: Vec::new(),
        });
        assert!(mentions(&conversation, "podcast"));
        assert!(!mentions(&conversation, "vídeo"));
    }
}
