//! The "API" settings page. It only sends preferences to the API controller and
//! shows what the controller reports.

use super::*;
use crate::{
    settings::on_own_frame,
    widgets::{settings_button, settings_field, settings_icon_button},
};
use clipx_api::{ApiFailure, ApiStatus};
use gpui_component::switch::Switch;

/// Ports below 1024 need elevated privileges on Linux.
pub(crate) fn parse_port(text: &str) -> Option<u16> {
    text.trim().parse().ok().filter(|&port| port >= 1024)
}

/// Adds a folder the API may read media from. A whole drive is refused, and a folder
/// already listed is not repeated.
fn add_folder(folders: &mut Vec<PathBuf>, folder: PathBuf) -> bool {
    let allowed = folder.is_absolute() && folder.parent().is_some();
    if allowed && !folders.contains(&folder) {
        folders.push(folder);
    }
    allowed
}

fn status_text(status: &ApiStatus) -> String {
    match status {
        ApiStatus::Disabled => i18n::t("api-status-disabled"),
        ApiStatus::Starting => i18n::t("api-status-starting"),
        ApiStatus::Running(_) => i18n::t("api-status-running"),
        ApiStatus::Failed(ApiFailure::PortInUse(port)) => i18n::t_args(
            "api-status-port-in-use",
            &[("port", port.to_string().into())],
        ),
        ApiStatus::Failed(ApiFailure::Other(error)) => {
            i18n::t_args("api-status-failed", &[("error", error.clone().into())])
        }
    }
}

impl Screen {
    /// Saves the preferences and makes the running server match them.
    pub(crate) fn apply_api_prefs(&mut self, cx: &mut Context<Self>) {
        cx.global::<AppController>()
            .api
            .apply(self.prefs.api.clone());
        self.save(cx);
    }

    fn copy_api_token(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let api = cx.global::<AppController>().api.clone();
        let read = cx.background_executor().spawn(async move { api.token() });
        cx.spawn_in(w, async move |this, cx| {
            let result = read.await;
            let _ = this.update_in(cx, |s, w, cx| {
                let notice = match result {
                    Ok(token) => {
                        cx.write_to_clipboard(ClipboardItem::new_string(token));
                        i18n::t("api-token-copied")
                    }
                    Err(err) => {
                        i18n::t_args("api-token-error", &[("error", err.to_string().into())])
                    }
                };
                s.show_notice(notice, w, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn regenerate_api_token(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let api = cx.global::<AppController>().api.clone();
        cx.spawn_in(w, async move |this, cx| {
            let result = api.regenerate_token().await;
            let _ = this.update_in(cx, |s, w, cx| {
                let notice = match result {
                    Ok(()) => i18n::t("api-token-regenerated"),
                    Err(err) => {
                        i18n::t_args("api-token-error", &[("error", err.to_string().into())])
                    }
                };
                s.show_notice(notice, w, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_api_folder(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let prompt = crate::prompt_for_paths_native(
            w,
            PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(i18n::t("api-folders-add").into()),
            },
            cx,
        );
        cx.spawn_in(w, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.recv().await
                && let Some(folder) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |s, w, cx| {
                    if add_folder(&mut s.prefs.api_media_folders, folder) {
                        s.save(cx);
                    } else {
                        s.show_notice(i18n::t("api-folders-refused"), w, cx);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn api_folder_rows(&self, p: Palette, cx: &Context<Self>) -> Div {
        let folders = &self.prefs.api_media_folders;
        let header = Self::preference(
            "api-folders",
            !folders.is_empty(),
            settings_button("api-folders-add", p, cx)
                .icon(icon("folder-plus").size(px(14.)))
                .label(i18n::t("api-folders-add"))
                .on_click(cx.listener(|s, _, w, cx| s.pick_api_folder(w, cx))),
            p,
            cx,
            |s, _, cx| {
                s.prefs.api_media_folders.clear();
                s.save(cx);
            },
        );
        let entry = || {
            row()
                .w_full()
                .min_w_0()
                .min_h(rem_px(42.))
                .px_4()
                .gap(px(10.))
                .items_center()
                .border_b_1()
                .border_color(p.line.opacity(0.45))
        };
        let glyph = || {
            icon("folder")
                .size(px(14.))
                .flex_shrink_0()
                .text_color(p.dim)
        };
        let empty = folders.is_empty().then(|| {
            entry()
                .child(glyph())
                .child(caption(i18n::t("api-folders-empty"), p))
        });
        let rows = folders.iter().enumerate().map(|(index, folder)| {
            let path = folder.display().to_string();
            let removed = folder.clone();
            entry()
                .child(glyph())
                .child(
                    div()
                        .id(("api-folder", index))
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(mono_font(cx))
                        .text_size(rem_px(SECONDARY))
                        .text_color(p.text_secondary)
                        .tooltip(crate::widgets::tooltip(path.clone()))
                        .child(path),
                )
                .child(
                    settings_icon_button(("api-folder-remove", index), "x", p, cx)
                        .tooltip(i18n::t("api-folders-remove"))
                        .accessibility_label(i18n::t("api-folders-remove"))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.prefs.api_media_folders.retain(|f| *f != removed);
                            s.save(cx);
                        })),
                )
        });
        col()
            .flex_shrink_0()
            .child(header)
            .children(empty)
            .children(rows)
    }

    /// A small dot in the state's colour, the state and, while running, the address.
    fn api_status_indicator(status: &ApiStatus, p: Palette, cx: &Context<Self>) -> Div {
        let color = match status {
            ApiStatus::Running(_) => p.ok,
            ApiStatus::Failed(_) => p.bad,
            ApiStatus::Disabled | ApiStatus::Starting => p.dim,
        };
        row()
            .max_w(px(360.))
            .gap(px(8.))
            .items_center()
            .text_size(rem_px(SECONDARY))
            .child(div().size(px(7.)).flex_shrink_0().rounded_full().bg(color))
            .child(
                div()
                    .min_w_0()
                    .whitespace_normal()
                    .text_color(if matches!(status, ApiStatus::Failed(_)) {
                        p.bad
                    } else {
                        p.text
                    })
                    .child(status_text(status)),
            )
            .when_some(
                match status {
                    ApiStatus::Running(address) => Some(address.to_string()),
                    _ => None,
                },
                |d, address| {
                    d.child(
                        div()
                            .font_family(mono_font(cx))
                            .text_color(p.dim)
                            .child(address),
                    )
                },
            )
    }

    pub(crate) fn api_sections(&self, p: Palette, cx: &Context<Self>) -> Vec<Div> {
        let status = cx.global::<AppController>().api.status();
        let defaults = clipx_core::ApiPrefs::default();
        let port_invalid = parse_port(&self.api_port_input.read(cx).value()).is_none();

        let enabled = on_own_frame(|| {
            Self::preference(
                "api-enabled",
                self.prefs.api.enabled != defaults.enabled,
                Switch::new("switch-api-enabled")
                    .checked(self.prefs.api.enabled)
                    .color(p.accent)
                    .accessibility_label(crate::settings_registry::label("api-enabled"))
                    .tab_stop(true)
                    .on_change(cx.listener(|s, value: &bool, _, cx| {
                        s.prefs.api.enabled = *value;
                        s.apply_api_prefs(cx);
                    })),
                p,
                cx,
                |s, _, cx| {
                    s.prefs.api.enabled = false;
                    s.apply_api_prefs(cx);
                },
            )
        });
        let port = on_own_frame(|| {
            Self::preference(
                "api-port",
                self.prefs.api.port != defaults.port,
                settings_field(port_invalid, p)
                    .w(px(96.))
                    .font_family(mono_font(cx))
                    .child(clipboard::input(
                        &self.api_port_input,
                        Input::new(&self.api_port_input)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false),
                    )),
                p,
                cx,
                |s, w, cx| {
                    s.prefs.api.port = clipx_core::DEFAULT_API_PORT;
                    s.api_port_input.update(cx, |input, cx| {
                        input.set_value(clipx_core::DEFAULT_API_PORT.to_string(), w, cx)
                    });
                    s.apply_api_prefs(cx);
                },
            )
        });
        let state = on_own_frame(|| {
            Self::preference(
                "api-status",
                false,
                Self::api_status_indicator(&status, p, cx),
                p,
                cx,
                |_, _, _| {},
            )
        });
        let token = on_own_frame(|| {
            Self::preference(
                "api-token",
                false,
                row()
                    .gap_2()
                    .child(
                        settings_button("api-token-copy", p, cx)
                            .icon(icon("copy").size(px(14.)))
                            .label(i18n::t("api-token-copy"))
                            .on_click(cx.listener(|s, _, w, cx| s.copy_api_token(w, cx))),
                    )
                    .child(
                        settings_button("api-token-regenerate", p, cx)
                            .icon(icon("refresh-cw").size(px(14.)))
                            .label(i18n::t("api-token-regenerate"))
                            .on_click(cx.listener(|s, _, w, cx| s.regenerate_api_token(w, cx))),
                    ),
                p,
                cx,
                |_, _, _| {},
            )
        });
        let address = match status {
            ApiStatus::Running(address) => Some(address),
            _ => None,
        };
        let swagger = on_own_frame(|| {
            Self::preference(
                "api-swagger",
                false,
                settings_button("api-swagger-open", p, cx)
                    .icon(icon("external-link").size(px(14.)))
                    .disabled(address.is_none())
                    .label(i18n::t("api-swagger-open"))
                    .on_click(move |_, _, _| {
                        if let Some(address) = address {
                            clipx_platform::open_web_url(format!(
                                "http://{address}{}/",
                                clipx_api::routes::SWAGGER_PATH
                            ));
                        }
                    }),
                p,
                cx,
                |_, _, _| {},
            )
        });

        let folders = on_own_frame(|| self.api_folder_rows(p, cx));

        let group = |title: &str, body: Div| {
            crate::panel::settings_group(i18n::t(title), body.flex_shrink_0(), None, p, cx)
        };
        vec![
            group(
                "api-section-server",
                col().child(enabled).child(port).child(state),
            ),
            group("api-section-access", col().child(token).child(swagger)),
            group("api-section-media", col().child(folders)),
        ]
    }
}

#[cfg(test)]
mod tests {
    #[::core::prelude::v1::test]
    fn api_folders_are_absolute_unique_and_never_a_root() {
        let mut folders = Vec::new();
        let media = std::env::temp_dir().join("media");
        assert!(super::add_folder(&mut folders, media.clone()));
        assert!(super::add_folder(&mut folders, media.clone()));
        let root = media.ancestors().last().unwrap().to_path_buf();
        assert!(!super::add_folder(&mut folders, root));
        assert!(!super::add_folder(&mut folders, "relative".into()));
        assert_eq!(folders, [media]);
    }

    #[::core::prelude::v1::test]
    fn only_unprivileged_ports_are_accepted() {
        assert_eq!(super::parse_port(" 8765 "), Some(8765));
        for text in ["", "80", "65536", "abc", "-1"] {
            assert_eq!(super::parse_port(text), None, "{text}");
        }
    }
}
