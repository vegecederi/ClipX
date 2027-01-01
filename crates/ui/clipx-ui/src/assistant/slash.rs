//! The menu of slash commands over the message field. Picking one only writes it there.

use super::*;
use clipx_ai::commands::COMMANDS;
use gpui_component::input::{Enter, Escape, IndentInline, MoveDown, MoveUp};

/// The commands `text` can still become: a slash and part of a name, nothing else.
fn matching(text: &str) -> Vec<&'static str> {
    let Some(typed) = text.strip_prefix('/') else {
        return Vec::new();
    };
    if typed.contains(char::is_whitespace) {
        return Vec::new();
    }
    let typed = typed.to_lowercase();
    COMMANDS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| name.starts_with(&typed))
        .collect()
}

fn glyph(command: &str) -> &'static str {
    match command {
        "download" => "download",
        "convert" => "repeat",
        "compress" => "minimize-2",
        "trim" => "scissors",
        "search" => "search",
        "favorites" => "star",
        _ => "circle-question-mark",
    }
}

impl AssistantPanel {
    fn slash_matches(&self, cx: &App) -> Vec<&'static str> {
        if self.slash_closed {
            Vec::new()
        } else {
            matching(&self.input.read(cx).value())
        }
    }

    /// Writes the command in the field, ready for what it applies to. Nothing is sent.
    fn pick_command(&mut self, name: &str, w: &mut Window, cx: &mut Context<Self>) {
        let text = format!("/{name} ");
        self.input.update(cx, |input, cx| {
            input.set_value("", w, cx);
            // Inserting, unlike setting, leaves the cursor at the end.
            input.insert(text, w, cx);
        });
        self.focus_composer(w, cx);
        cx.notify();
    }

    fn pick_selected(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let matches = self.slash_matches(cx);
        if let Some(name) = matches.get(self.slash.min(matches.len().saturating_sub(1))) {
            cx.stop_propagation();
            self.pick_command(name, w, cx);
        }
    }

    fn step_selection(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.slash_matches(cx).len();
        if count > 0 {
            let step = if forward { 1 } else { count - 1 };
            self.slash = (self.slash.min(count - 1) + step) % count;
            cx.stop_propagation();
            cx.notify();
        }
    }

    /// Lets the menu have the keys before the field, while it is open.
    pub(super) fn slash_keys(&self, composer: Div, cx: &Context<Self>) -> Div {
        composer
            .capture_action(cx.listener(|s, _: &MoveDown, _, cx| s.step_selection(true, cx)))
            .capture_action(cx.listener(|s, _: &MoveUp, _, cx| s.step_selection(false, cx)))
            .capture_action(cx.listener(|s, enter: &Enter, w, cx| {
                if !enter.shift {
                    s.pick_selected(w, cx);
                }
            }))
            .capture_action(cx.listener(|s, _: &IndentInline, w, cx| s.pick_selected(w, cx)))
            .capture_action(cx.listener(|s, _: &Escape, _, cx| {
                if !s.slash_matches(cx).is_empty() {
                    s.slash_closed = true;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
    }

    /// Floats above the composer without moving anything.
    pub(super) fn slash_menu(&self, p: Palette, cx: &Context<Self>) -> Option<Div> {
        let matches = self.slash_matches(cx);
        if matches.is_empty() {
            return None;
        }
        let selected = self.slash.min(matches.len() - 1);
        let rows = matches.into_iter().enumerate().map(|(index, name)| {
            row()
                .id(("assistant-command", index))
                .w_full()
                .flex_shrink_0()
                .gap(px(GAP))
                .px(px(GAP))
                .py(px(5.))
                .rounded(px(6.))
                .cursor_pointer()
                .when(index == selected, |d| d.bg(p.accent.opacity(0.13)))
                .on_mouse_move(cx.listener(move |s, _, _, cx| {
                    if s.slash != index {
                        s.slash = index;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |s, _, w, cx| s.pick_command(name, w, cx)))
                .child(
                    icon(glyph(name))
                        .size(px(BUTTON_ICON))
                        .flex_shrink_0()
                        .text_color(if index == selected { p.accent } else { p.dim }),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(rem_px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("/{name}")),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(rem_px(11.))
                        .text_color(p.dim)
                        .child(i18n::t(&format!("assistant-command-{name}"))),
                )
        });
        Some(
            div().relative().w_full().h(px(0.)).child(
                col()
                    .id("assistant-commands")
                    .absolute()
                    .bottom(px(0.))
                    .left(px(0.))
                    .w_full()
                    .max_h(rem_px(260.))
                    .overflow_y_scroll()
                    .occlude()
                    .p(px(4.))
                    .gap(px(1.))
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.elevated)
                    .shadow_md()
                    .children(rows),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::matching;

    #[test]
    fn the_menu_follows_the_name_being_typed() {
        assert_eq!(matching("/").len(), 7);
        assert_eq!(matching("/com"), ["compress"]);
        assert!(matching("/download https://a.example").is_empty());
        assert!(matching("download").is_empty());
    }
}
