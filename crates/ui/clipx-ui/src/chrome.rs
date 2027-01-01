//! Optional window chrome: the title-bar menu bar and the horizontal navigation toolbar.
//! Both only drive existing `Screen` actions and state.

use super::*;
use gpui_component::menu::PopupMenu;
use settings_window::SettingsCategory;

/// Diameter of the navigation buttons, matching the New Download capsule.
const TOOLBAR_BUTTON: f32 = 36.;
const TOOLBAR_ICON: f32 = 17.;

const WEBSITE_URL: &str = "https://vegecederi.github.io/ClipX/";
const ISSUES_URL: &str = "https://github.com/vegecederi/ClipX/issues/new";

const MENUS: [&str; 5] = [
    "menu-file",
    "menu-edit",
    "menu-view",
    "menu-tools",
    "menu-help",
];
/// Index of the single button that holds every menu in narrow windows.
const COMPACT: usize = MENUS.len();

#[derive(Default)]
pub(crate) struct MenuBarState {
    open: Option<usize>,
    popup: Option<(Entity<PopupMenu>, Subscription)>,
}

impl MenuBarState {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }
}

/// What the menus need to know about the screen, captured when one opens.
#[derive(Clone)]
struct Snapshot {
    screen: WeakEntity<Screen>,
    page: Page,
    selected: usize,
    horizontal: bool,
    sidebar_expanded: bool,
    status_bar: bool,
    converter: bool,
    compressor: bool,
    trimmer: bool,
    terminal: bool,
    font_size: u32,
    p: Palette,
}

type Run = dyn Fn(&mut Screen, &mut Window, &mut Context<Screen>);

/// A menu entry that runs `run` on the screen once the menu has closed and focus is back.
fn entry(
    s: &Snapshot,
    label_key: &str,
    shortcut: &'static str,
    enabled: bool,
    run: impl Fn(&mut Screen, &mut Window, &mut Context<Screen>) + 'static,
) -> PopupMenuItem {
    let label = i18n::t(label_key);
    let text = label.clone();
    let screen = s.screen.clone();
    let p = s.p;
    let run: std::rc::Rc<Run> = std::rc::Rc::new(run);
    PopupMenuItem::element(move |_, _| {
        library::menu_row_enabled(text.clone(), shortcut, enabled, p)
    })
    .accessibility_label(label)
    .disabled(!enabled)
    .on_click(move |_, w, cx| {
        let (screen, run) = (screen.clone(), run.clone());
        w.defer(cx, move |w, cx| {
            let _ = screen.update(cx, |s, cx| run(s, w, cx));
        });
    })
}

fn set_layout(s: &mut Screen, layout: NavigationLayout, cx: &mut Context<Screen>) {
    s.prefs.navigation_layout = layout;
    s.save(cx);
    cx.refresh_windows();
}

fn set_font_size(s: &mut Screen, size: u32, w: &mut Window, cx: &mut Context<Screen>) {
    let size = clipx_core::normalize_ui_font_size(size);
    s.prefs.ui_font_size = size;
    s.ui_font_slider
        .update(cx, |slider, cx| slider.set_value(size as f32, w, cx));
    theme(&s.prefs, w, cx);
    s.save(cx);
}

fn open_settings(category: SettingsCategory, cx: &mut App) {
    cx.defer(move |cx| settings_window::open_settings_at(category, cx));
}

fn fill_menu(menu: PopupMenu, index: usize, s: &Snapshot) -> PopupMenu {
    let menu = menu.min_w(px(240.));
    let library_page = matches!(s.page, Page::Downloads | Page::Favorites | Page::History);
    let terminal_page = s.page == Page::Terminal;
    let some = library_page && s.selected > 0;
    let one = library_page && s.selected == 1;
    let page_entry = |page: Page, key: &str, enabled: bool| {
        entry(s, key, "", enabled, move |s, w, cx| s.page(page, w, cx)).checked(s.page == page)
    };
    match index {
        0 => menu
            .item(entry(
                s,
                "action-smart-download",
                "Ctrl+Shift+Z",
                true,
                |s, w, cx| s.smart_download(w, cx),
            ))
            .item(entry(
                s,
                "action-custom-download",
                "Ctrl+Shift+X",
                true,
                |s, _, cx| s.open_custom_download(cx),
            ))
            .item(entry(
                s,
                "action-batch-download",
                "Ctrl+Shift+C",
                true,
                |s, _, cx| s.open_batch_download(cx),
            ))
            .separator()
            // Quitting and opening windows read the screen, so they run after its update.
            .item(entry(s, "menu-exit", "", true, |_, _, cx| {
                cx.defer(request_quit)
            })),
        1 => menu
            .item(entry(s, "menu-rename", "F2", one, |s, w, cx| s.edit(w, cx)))
            .item(entry(
                s,
                "menu-copy-url",
                "Ctrl+C",
                some || terminal_page,
                |s, w, cx| s.copy_selection(w, cx),
            ))
            .item(entry(
                s,
                "menu-select-all",
                "Ctrl+A",
                library_page || terminal_page,
                |s, _, cx| s.select_all(cx),
            ))
            .item(entry(s, "menu-remove", "Del", some, |s, w, cx| {
                s.remove(w, cx)
            }))
            .item(entry(s, "menu-properties", "Alt+Enter", one, |s, w, cx| {
                if let Some(&id) = s.selected.iter().next() {
                    s.show_properties(id, w, cx);
                }
            }))
            .separator()
            .item(entry(s, "menu-find", "Ctrl+F", library_page, |s, w, cx| {
                s.search(w, cx)
            }))
            .item(entry(s, "menu-preferences", "Ctrl+,", true, |_, _, cx| {
                cx.defer(settings_window::open_settings_window)
            })),
        2 => menu
            .item(page_entry(Page::Downloads, "nav-downloads", true))
            .item(page_entry(Page::Favorites, "nav-favorites", true))
            .item(page_entry(Page::History, "nav-history", true))
            .separator()
            .item(
                entry(s, "layout-vertical", "", true, |s, _, cx| {
                    set_layout(s, NavigationLayout::Vertical, cx)
                })
                .checked(!s.horizontal),
            )
            .item(
                entry(s, "layout-horizontal", "", true, |s, _, cx| {
                    set_layout(s, NavigationLayout::Horizontal, cx)
                })
                .checked(s.horizontal),
            )
            .separator()
            .item(
                entry(
                    s,
                    "menu-show-sidebar",
                    "Ctrl+B",
                    !s.horizontal,
                    |s, w, cx| s.toggle_sidebar(w, cx),
                )
                .checked(!s.horizontal && s.sidebar_expanded),
            )
            .item(
                entry(s, "menu-show-status-bar", "", true, |s, _, cx| {
                    s.prefs.status_bar.show_bar = !s.prefs.status_bar.show_bar;
                    s.save(cx);
                })
                .checked(s.status_bar),
            )
            .item(
                entry(s, "pref-show-menu-bar", "", true, |s, _, cx| {
                    s.prefs.show_menu_bar = false;
                    s.save(cx);
                })
                .checked(true),
            )
            .separator()
            .item(entry(
                s,
                "menu-font-larger",
                "",
                s.font_size < clipx_core::MAX_UI_FONT_SIZE,
                |s, w, cx| set_font_size(s, s.prefs.ui_font_size + 1, w, cx),
            ))
            .item(entry(
                s,
                "menu-font-smaller",
                "",
                s.font_size > clipx_core::MIN_UI_FONT_SIZE,
                |s, w, cx| set_font_size(s, s.prefs.ui_font_size.saturating_sub(1), w, cx),
            ))
            .item(entry(
                s,
                "menu-font-reset",
                "",
                s.font_size != clipx_core::DEFAULT_UI_FONT_SIZE,
                |s, w, cx| set_font_size(s, clipx_core::DEFAULT_UI_FONT_SIZE, w, cx),
            )),
        3 => menu
            .item(page_entry(Page::Converter, "nav-converter", s.converter))
            .item(page_entry(Page::Compressor, "nav-compressor", s.compressor))
            .item(page_entry(Page::Trimmer, "nav-trimmer", s.trimmer))
            .item(page_entry(Page::Terminal, "nav-terminal", s.terminal))
            .separator()
            .item(entry(s, "menu-diagnostics", "", true, |_, _, cx| {
                open_settings(SettingsCategory::ToolsDiagnosticsSub, cx)
            })),
        _ => menu
            .item(entry(s, "menu-website", "", true, |_, _, _| {
                clipx_platform::open_web_url(WEBSITE_URL.into())
            }))
            .item(entry(s, "menu-report-issue", "", true, |_, _, _| {
                clipx_platform::open_web_url(ISSUES_URL.into())
            }))
            .separator()
            .item(entry(s, "menu-check-updates", "", true, |_, _, cx| {
                cx.defer(updater_ui::check_for_updates_manually)
            }))
            .item(entry(s, "menu-about", "", true, |_, _, cx| {
                open_settings(SettingsCategory::AboutUpdatesSub, cx)
            })),
    }
}

impl Screen {
    /// Narrow windows fold the menus into one button instead of overlapping the title.
    fn menus_are_compact(w: &Window) -> bool {
        f32::from(w.viewport_size().width) < 240. + 330. * ui_scale()
    }

    fn menu_snapshot(&self, p: Palette, cx: &Context<Self>) -> Snapshot {
        Snapshot {
            screen: cx.weak_entity(),
            page: self.page,
            selected: self.selected.len(),
            horizontal: self.prefs.navigation_layout == NavigationLayout::Horizontal,
            sidebar_expanded: !self.collapsed,
            status_bar: self.prefs.status_bar.show_bar,
            converter: self.prefs.converter.enabled,
            compressor: self.prefs.compressor.enabled,
            trimmer: self.prefs.trimmer.enabled,
            terminal: self.prefs.terminal.show_in_sidebar,
            font_size: self.prefs.ui_font_size,
            p,
        }
    }

    pub(crate) fn open_menu(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let snapshot = self.menu_snapshot(Palette::for_app(cx), cx);
        let popup = PopupMenu::build(w, cx, move |menu, w, cx| {
            if index != COMPACT {
                return fill_menu(menu, index, &snapshot);
            }
            MENUS.iter().enumerate().fold(menu, |menu, (ix, key)| {
                let snapshot = snapshot.clone();
                menu.submenu(i18n::t(key), w, cx, move |sub, _, _| {
                    fill_menu(sub, ix, &snapshot)
                })
            })
        });
        let subscription = cx.subscribe_in(&popup, w, |s, popup, _: &DismissEvent, w, cx| {
            // A popup replaced by its neighbour must not close the new one.
            if s.menubar.popup.as_ref().is_some_and(|(p, _)| p == popup) {
                s.close_menu(w, cx);
            }
        });
        popup.focus_handle(cx).focus(w, cx);
        self.menubar = MenuBarState {
            open: Some(index),
            popup: Some((popup, subscription)),
        };
        cx.notify();
    }

    pub(crate) fn close_menu(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.menubar = MenuBarState::default();
        w.focus(&self.focus, cx);
        cx.notify();
    }

    /// F10: opens the first menu, or closes the open one.
    pub(crate) fn toggle_menu_bar(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.prefs.show_menu_bar {
            return;
        }
        if self.menubar.is_open() {
            self.close_menu(w, cx);
        } else {
            let first = if Self::menus_are_compact(w) {
                COMPACT
            } else {
                0
            };
            self.open_menu(first, w, cx);
        }
    }

    fn step_menu(&mut self, forward: bool, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = self.menubar.open.filter(|&ix| ix != COMPACT) {
            let step = if forward { 1 } else { MENUS.len() - 1 };
            self.open_menu((ix + step) % MENUS.len(), w, cx);
        }
    }

    fn menu_trigger(&self, index: usize, p: Palette, cx: &Context<Self>) -> Div {
        let open = self.menubar.open == Some(index);
        let popup = self
            .menubar
            .popup
            .as_ref()
            .filter(|_| open)
            .map(|(popup, _)| popup.clone());
        let label = i18n::t(MENUS.get(index).copied().unwrap_or("menu-open"));
        let button = div()
            .id(("menubar", index))
            .h(px(24.))
            .px(px(8.))
            .flex()
            .items_center()
            .rounded(px(5.))
            .border_1()
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .focus(|d| d.border_color(p.accent))
            .text_size(px(13. * ui_scale()))
            .text_color(if open { p.text } else { p.dim })
            .when(open, |d| d.bg(p.selected))
            .hover(|d| d.bg(p.hover).text_color(p.text))
            // Keep the press from starting a window drag.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, _, w, cx| {
                    w.prevent_default();
                    cx.stop_propagation();
                    if s.menubar.open == Some(index) {
                        s.close_menu(w, cx);
                    } else {
                        s.open_menu(index, w, cx);
                    }
                }),
            )
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(move |s, ev: &KeyDownEvent, w, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space" | "down") {
                    cx.stop_propagation();
                    s.open_menu(index, w, cx);
                }
            }))
            .on_hover(cx.listener(move |s, hovered: &bool, w, cx| {
                if *hovered && s.menubar.open.is_some_and(|ix| ix != index) {
                    s.open_menu(index, w, cx);
                }
            }))
            .map(|d| {
                if index == COMPACT {
                    d.child(icon("ellipsis").size(px(16.)))
                        .tooltip(crate::widgets::tooltip(label))
                } else {
                    d.child(label)
                }
            });
        div().relative().child(button).when_some(popup, |d, popup| {
            // The title bar pins the rem; the popup follows the UI font size again.
            d.child(
                div().absolute().left_0().bottom_0().child(ui_rem(deferred(
                    anchored()
                        .snap_to_window_with_margin(px(8.))
                        .child(div().occlude().pt_1().child(popup)),
                ))),
            )
        })
    }

    pub(crate) fn menu_bar(&self, p: Palette, w: &Window, cx: &Context<Self>) -> AnyElement {
        let indexes: Vec<usize> = if Self::menus_are_compact(w) {
            vec![COMPACT]
        } else {
            (0..MENUS.len()).collect()
        };
        row()
            .key_context("ClipXMenuBar")
            .on_action(cx.listener(|s, _: &MenuPrevious, w, cx| s.step_menu(false, w, cx)))
            .on_action(cx.listener(|s, _: &MenuNext, w, cx| s.step_menu(true, w, cx)))
            .flex_shrink_0()
            .items_center()
            .gap(px(2.))
            .children(indexes.into_iter().map(|ix| self.menu_trigger(ix, p, cx)))
            .into_any_element()
    }

    /// Icon-only circular navigation button; its geometry ignores the UI font size.
    fn toolbar_button(&self, target: Page, p: Palette, cx: &Context<Self>) -> AnyElement {
        let selected = self.page == target;
        let badge = format_badge(self.badge_count(target));
        let label: SharedString = target.label().into();
        div()
            .id(("toolbar-nav", target.index()))
            .relative()
            .size(px(TOOLBAR_BUTTON))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .focus(|d| d.border_color(p.accent))
            .text_color(if selected { p.accent } else { p.dim })
            .when(selected, |d| d.bg(p.selected))
            .when(!selected, |d| d.hover(|d| d.bg(p.hover).text_color(p.text)))
            .active(|d| d.bg(p.selected))
            .tooltip(crate::widgets::tooltip(label))
            .on_click(cx.listener(move |s, _, w, cx| s.page(target, w, cx)))
            .on_key_down(cx.listener(move |s, ev: &KeyDownEvent, w, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    s.page(target, w, cx);
                }
            }))
            .child(icon(target.icon()).size(px(TOOLBAR_ICON)))
            .when_some(badge, |d, text| {
                d.child(
                    row()
                        .absolute()
                        .top(px(-3.))
                        .right(px(-5.))
                        .h(px(15.))
                        .min_w(px(15.))
                        .px(px(3.))
                        .justify_center()
                        .rounded_full()
                        .bg(p.badge_bg)
                        .font_family(mono_font(cx))
                        .text_size(px(9.5))
                        .text_color(p.badge_text)
                        .child(text),
                )
            })
            .into_any_element()
    }

    /// Horizontal replacement for the sidebar, scrolling sideways when space runs out.
    pub(crate) fn toolbar(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let separator = || div().flex_shrink_0().w(px(1.)).h(px(24.)).bg(p.line);
        let tools = self.visible_tools();
        row()
            .id("toolbar")
            .w_full()
            .flex_shrink_0()
            .items_center()
            .gap(px(10.))
            .px(px(10.))
            .py(px(8.))
            .overflow_x_scroll()
            .bg(p.rail)
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(rail_width() - 20.))
                    .child(self.split_button(false, p, cx)),
            )
            .child(separator())
            .child(
                row().flex_shrink_0().gap(px(6.)).children(
                    Page::LIBRARY
                        .iter()
                        .map(|&page| self.toolbar_button(page, p, cx)),
                ),
            )
            .when(!tools.is_empty(), |d| {
                d.child(separator()).child(
                    row()
                        .flex_shrink_0()
                        .gap(px(6.))
                        .children(tools.iter().map(|&page| self.toolbar_button(page, p, cx))),
                )
            })
            .into_any_element()
    }
}
