//! Structure shared by the Converter and Compressor pages: the media list, the
//! settings panel (at the side, or collapsible at the bottom on narrow windows),
//! the action bar and the compact rows the settings are built from.

use super::*;
use crate::design::paragraph;
use gpui::ExternalPaths;

/// Disclosure state of one tool page; kept for the session only.
#[derive(Default)]
pub(crate) struct ToolPanelState {
    pub advanced_open: bool,
    /// Only meaningful for the bottom panel of narrow windows.
    pub collapsed: bool,
}

pub(crate) type PanelAccess = fn(&mut Screen) -> &mut ToolPanelState;

/// Width of the settings panel, following the UI font scale.
pub(crate) fn panel_width() -> f32 {
    330. * crate::design::ui_scale()
}

/// Whether the settings panel has to move below the media list.
pub(crate) fn is_narrow(main_w: f32) -> bool {
    main_w < panel_width() + 400.
}

pub(crate) struct ListPanel {
    /// Prefix for element ids.
    pub id: &'static str,
    pub title: String,
    pub total: usize,
    pub rows: Vec<AnyElement>,
    pub clear_completed: Option<AnyElement>,
    pub drop_icon: &'static str,
    pub drop_title: String,
    pub drop_desc: String,
    pub drag_active: fn(&mut Screen) -> &mut bool,
    pub pick_files: fn(&mut Screen, &mut Window, &mut Context<Screen>),
    pub add_files: fn(&mut Screen, Vec<PathBuf>, bool, &mut Window, &mut Context<Screen>),
}

/// Centred invitation shown by the media tools while nothing is open.
pub(crate) fn empty_state(
    glyph: &str,
    title: String,
    hint: String,
    drag_over: bool,
    p: Palette,
) -> Div {
    let highlight = if drag_over { p.accent } else { p.dim };
    col()
        .flex_1()
        .min_h_0()
        .w_full()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .px_5()
        .bg(p.console_bg)
        .when(drag_over, |d| d.bg(p.accent.opacity(0.08)))
        .child(icon(glyph).size(px(30.)).text_color(highlight))
        .child(
            div()
                .w_full()
                .text_center()
                .whitespace_normal()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(rem_px(14.))
                .child(title),
        )
        .child(
            div()
                .w_full()
                .max_w(px(440.))
                .child(paragraph(hint, p).text_center()),
        )
}

/// Media list with its header, the drop target and independent scrolling.
pub(crate) fn list_panel(
    list: ListPanel,
    drag_over: bool,
    p: Palette,
    cx: &Context<Screen>,
) -> AnyElement {
    let ListPanel {
        id,
        title,
        total,
        rows,
        clear_completed,
        drop_icon,
        drop_title,
        drop_desc,
        drag_active,
        pick_files,
        add_files,
    } = list;
    let empty = total == 0;

    let weak = cx.weak_entity();
    let add_button = || {
        let (computer, library) = (weak.clone(), weak.clone());
        crate::media_picker::open_media_button(
            (id, 1usize),
            false,
            move |w, cx| {
                let _ = computer.update(cx, |s, cx| pick_files(s, w, cx));
            },
            move |path, w, cx| {
                let _ = library.update(cx, |s, cx| add_files(s, vec![path], false, w, cx));
            },
        )
    };

    let header = row()
        .w_full()
        .flex_shrink_0()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .px_4()
        .py(px(8.))
        .border_b_1()
        .border_color(p.line.opacity(0.55))
        .child(
            row()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(rem_px(13.5))
                        .child(title),
                )
                .child(
                    div()
                        .px(px(7.))
                        .rounded_full()
                        .bg(p.badge_bg)
                        .text_size(rem_px(11.))
                        .text_color(p.badge_text)
                        .child(total.to_string()),
                ),
        )
        .child(
            row()
                .gap_2()
                .items_center()
                .children(clear_completed)
                .child(add_button()),
        );

    let drop_frame = |d: Div| {
        d.rounded(px(10.))
            .border_1()
            .border_dashed()
            .border_color(if drag_over { p.accent } else { p.line })
            .when(drag_over, |d| d.bg(p.accent.opacity(0.08)))
    };

    let body: AnyElement = if empty {
        empty_state(drop_icon, drop_title, drop_desc, drag_over, p).into_any_element()
    } else {
        let content = col().w_full().children(rows);
        col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(content)
                    .child(
                        div()
                            .w_full()
                            .flex_shrink_0()
                            .px_4()
                            .py_3()
                            .child(drop_frame(
                                row()
                                    .w_full()
                                    .justify_center()
                                    .gap(px(6.))
                                    .py(px(8.))
                                    .child(icon(drop_icon).size(px(13.)).text_color(p.dim))
                                    .child(caption(i18n::t("tool-drop-compact"), p)),
                            )),
                    )
                    .overflow_y_scrollbar(),
            )
            .into_any_element()
    };

    col()
        .id((id, 0usize))
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h_full()
        .on_drag_move::<ExternalPaths>(cx.listener(move |s, _, _, cx| {
            if !*drag_active(s) {
                *drag_active(s) = true;
                cx.notify();
            }
        }))
        .on_drop::<ExternalPaths>(cx.listener(move |s, paths: &ExternalPaths, w, cx| {
            *drag_active(s) = false;
            add_files(s, paths.paths().to_vec(), false, w, cx);
            cx.notify();
        }))
        .child(header)
        .child(body)
        .into_any_element()
}

/// Slides the settings panel in and out: from the right, or from the bottom on narrow
/// windows. The spring is keyed by `id`, so switching between files does not replay it,
/// and Reduce Motion completes it immediately.
pub(crate) fn reveal(
    id: &'static str,
    narrow: bool,
    collapsed: bool,
    visible: bool,
    reduce: bool,
    panel: Option<AnyElement>,
) -> AnyElement {
    let width = panel_width();
    let header_height = 48. * crate::design::ui_scale();
    div()
        .flex()
        .flex_shrink_0()
        .min_h_0()
        .overflow_hidden()
        .with_spring(
            id,
            crate::design::section_spring(if visible { 1. } else { 0. }, reduce),
            move |d, t| {
                let t = t.clamp(0., 1.);
                let d = if !narrow {
                    d.h_full().w(px(width * t))
                } else if collapsed {
                    d.w_full().flex_col().max_h(px(header_height * t))
                } else {
                    d.w_full().flex_col().h(relative(0.55 * t))
                };
                // Fully hidden content is dropped so it cannot take focus.
                if t <= 0.001 {
                    d
                } else {
                    d.opacity(t).children(panel)
                }
            },
        )
        .into_any_element()
}

/// Settings panel; the destination stays pinned below the scrolling options.
pub(crate) fn settings_panel(
    narrow: bool,
    state: &ToolPanelState,
    access: PanelAccess,
    sections: Vec<AnyElement>,
    destination: AnyElement,
    p: Palette,
    cx: &Context<Screen>,
) -> AnyElement {
    let open = !narrow || !state.collapsed;
    let body = col().flex_1().min_h_0().w_full().child(
        col()
            .size_full()
            .px_4()
            .pb_3()
            .children(sections)
            .overflow_y_scrollbar(),
    );
    let header = narrow.then(|| {
        row()
            .id("tool-panel-toggle")
            .w_full()
            .flex_shrink_0()
            .justify_between()
            .items_center()
            .px_4()
            .py(px(8.))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .hover(|d| d.bg(p.hover))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(rem_px(13.))
            .child(i18n::t("tool-settings"))
            .child(
                icon(if open { "chevron-down" } else { "chevron-up" })
                    .size(px(14.))
                    .text_color(p.dim),
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                let panel = access(s);
                panel.collapsed = !panel.collapsed;
                cx.notify();
            }))
    });

    col()
        .flex_shrink_0()
        .min_h_0()
        .bg(p.rail)
        .border_color(p.line)
        .when_else(
            narrow,
            |d| d.w_full().border_t_1().when(open, |d| d.h_full()),
            |d| d.w(px(panel_width())).h_full().border_l_1(),
        )
        .children(header)
        .when(open, |d| {
            d.child(body).child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(p.line)
                    .child(destination),
            )
        })
        .into_any_element()
}

/// Banner, both panels and the action bar.
pub(crate) fn tool_page(
    narrow: bool,
    warning: Option<String>,
    list: AnyElement,
    panel: Option<AnyElement>,
    footer: Option<AnyElement>,
    p: Palette,
) -> AnyElement {
    col()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(
            div()
                .w_full()
                .h(px(1.))
                .flex_shrink_0()
                .bg(p.line.opacity(0.55)),
        )
        .when_some(warning, |d, warning| {
            d.child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .gap(px(8.))
                    .px_4()
                    .py(px(8.))
                    .bg(p.bad.opacity(0.10))
                    .child(
                        icon("circle-alert")
                            .size(px(15.))
                            .flex_shrink_0()
                            .text_color(p.bad),
                    )
                    .child(caption(warning, p).text_color(p.bad).whitespace_normal()),
            )
        })
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .when(narrow, |d| d.flex_col())
                .child(list)
                .children(panel),
        )
        .children(footer)
        .into_any_element()
}

/// Bottom bar: file count and operation state on the left, actions on the right.
pub(crate) fn action_bar(
    total: usize,
    running: usize,
    completed: usize,
    failed: usize,
    progress: Option<AnyElement>,
    actions: Vec<AnyElement>,
    p: Palette,
) -> AnyElement {
    let count = |key: &str, n: usize| i18n::t_args(key, &[("count", n.into())]);
    let mut status = vec![count("tool-files-count", total)];
    for (key, n) in [
        ("tool-status-running", running),
        ("tool-status-done", completed),
        ("tool-status-failed", failed),
    ] {
        if n > 0 {
            status.push(count(key, n));
        }
    }
    tool_action_bar(p)
        .child(
            col()
                .flex_1()
                .min_w(px(160.))
                .gap(px(5.))
                .child(caption(status.join(" · "), p))
                .children(progress),
        )
        .children(actions)
        .into_any_element()
}

/// A titled group of rows; `None` when nothing applies to the current selection.
pub(crate) fn section(title: &str, rows: Vec<AnyElement>, p: Palette) -> Option<AnyElement> {
    (!rows.is_empty()).then(|| {
        col()
            .w_full()
            .flex_shrink_0()
            .py_3()
            .gap(px(6.))
            .border_b_1()
            .border_color(p.line.opacity(0.55))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(rem_px(12.))
                    .text_color(p.dim)
                    .child(i18n::t(title)),
            )
            .children(rows)
            .into_any_element()
    })
}

/// The collapsible "Advanced settings" group.
pub(crate) fn advanced_section(
    open: bool,
    access: PanelAccess,
    rows: Vec<AnyElement>,
    p: Palette,
    cx: &Context<Screen>,
) -> Option<AnyElement> {
    (!rows.is_empty()).then(|| {
        col()
            .w_full()
            .flex_shrink_0()
            .py_3()
            .gap(px(6.))
            .child(
                row()
                    .id("tool-advanced-toggle")
                    .w_full()
                    .gap(px(6.))
                    .items_center()
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(rem_px(12.))
                    .text_color(p.dim)
                    .hover(|d| d.text_color(p.text))
                    .child(
                        icon(if open {
                            "chevron-down"
                        } else {
                            "chevron-right"
                        })
                        .size(px(13.)),
                    )
                    .child(i18n::t("tool-advanced"))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        let panel = access(s);
                        panel.advanced_open = !panel.advanced_open;
                        cx.notify();
                    })),
            )
            .when(open, |d| d.children(rows))
            .into_any_element()
    })
}

/// Label on the left, compact control on the right.
pub(crate) fn setting_row(
    label: String,
    control: AnyElement,
    note: Option<String>,
    p: Palette,
) -> AnyElement {
    col()
        .w_full()
        .gap(px(3.))
        .child(
            row()
                .w_full()
                .min_h(rem_px(30.))
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(rem_px(12.5))
                        .child(label),
                )
                .child(div().flex_shrink_0().child(control)),
        )
        .when_some(note, |d, note| {
            d.child(paragraph(note, p).text_size(rem_px(10.5)))
        })
        .into_any_element()
}

/// Read-only label and value, used by the size estimate.
pub(crate) fn info_row(label: String, value: String, color: Hsla) -> AnyElement {
    row()
        .w_full()
        .justify_between()
        .gap(px(10.))
        .text_size(rem_px(12.))
        .child(div().flex_shrink_0().child(label))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .child(value),
        )
        .into_any_element()
}

/// Compact dropdown used by every setting row.
pub(crate) fn select(
    id: &'static str,
    label: String,
    p: Palette,
    builder: impl Fn(
        gpui_component::menu::PopupMenu,
        &mut Window,
        &mut Context<gpui_component::menu::PopupMenu>,
    ) -> gpui_component::menu::PopupMenu
    + 'static,
) -> AnyElement {
    Button::new(id)
        .outline()
        .w(rem_px(148.))
        .h(rem_px(30.))
        .px_3()
        .rounded(px(8.))
        .bg(p.bg)
        .text_color(p.text)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(rem_px(12.5))
                        .child(label),
                )
                .child(
                    icon("chevron-down")
                        .size(px(13.))
                        .flex_shrink_0()
                        .text_color(p.dim),
                ),
        )
        .dropdown_menu_with_anchor(Anchor::TopRight, builder)
        .into_any_element()
}

/// Output folder with its open and browse actions.
pub(crate) fn destination<T: 'static>(
    id: &'static str,
    label: String,
    open_label: String,
    path: PathBuf,
    browse: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    p: Palette,
    cx: &Context<T>,
) -> AnyElement {
    let display = path.display().to_string();
    let button = |suffix: usize, glyph: &'static str| {
        Button::new((id, suffix))
            .icon_box(30., 14.)
            .ghost()
            .rounded_full()
            .icon(icon(glyph).size(px(14.)))
    };
    col()
        .w_full()
        .gap(px(4.))
        .child(
            caption(label, p)
                .text_size(rem_px(11.5))
                .font_weight(FontWeight::MEDIUM),
        )
        .child(
            row()
                .w_full()
                .gap(px(4.))
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(rem_px(12.))
                        .child(display),
                )
                .child(crate::widgets::with_tooltip(
                    (id, 2usize),
                    open_label,
                    button(0, "folder-open")
                        .on_click(move |_, _, _| clipx_platform::open(path.clone())),
                ))
                .child(crate::widgets::with_tooltip(
                    (id, 3usize),
                    i18n::t("tip-choose-folder"),
                    button(1, "folder").on_click(cx.listener(move |s, _, w, cx| browse(s, w, cx))),
                )),
        )
        .into_any_element()
}
