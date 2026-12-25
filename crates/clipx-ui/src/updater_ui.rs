//! Internal GPUI Update Dialog, Settings state bridge, and native notification dispatch.
use crate::{
    AppController, Dismiss, Screen,
    design::{BODY, Palette, SECONDARY, col, icon, row},
    dispatch_native_notification,
    library::{format_bytes, format_timestamp},
};
use clipx_core::i18n;
use clipx_updater::{
    InstallMode, OFFICIAL_RELEASES_URL, ReleaseMetadata, UpdateState, UpdaterEvent,
};
use gpui::{prelude::*, *};
use gpui_component::{
    Disableable, Sizable,
    button::{Button, ButtonVariants},
};
use std::time::Duration;

/// Handles events emitted by the background `clipx-updater` worker on the GPUI main thread.
pub(crate) fn dispatch_updater_event(ev: UpdaterEvent, cx: &mut App) {
    match ev {
        UpdaterEvent::CheckCompleted {
            checked_at,
            etag,
            new_update,
            manual,
        } => {
            let mut should_notify_native = None;
            let prefs_to_save;
            {
                let c = cx.global_mut::<AppController>();
                c.prefs.updates.last_checked = Some(checked_at);
                if etag.is_some() {
                    c.prefs.updates.etag = etag;
                }
                if let Some(ref meta) = new_update {
                    c.last_update_meta = Some(meta.clone());
                    let tag = meta.tag_name.clone();
                    if !manual && c.prefs.updates.last_notified_version.as_deref() != Some(&tag) {
                        c.prefs.updates.last_notified_version = Some(tag.clone());
                        should_notify_native = Some(tag);
                    }
                    if manual {
                        c.update_dialog_open = true;
                    }
                }
                prefs_to_save = c.prefs.clone();
                if let Some(screen) = c.screen.clone() {
                    let prefs_clone = c.prefs.clone();
                    let _ = screen.update(cx, |s, cx| {
                        s.prefs.updates = prefs_clone.updates;
                        cx.notify();
                    });
                }
            }
            let tx = cx.global::<AppController>().tx.clone();
            let _ = tx.try_send(clipx_downloader::Request::Settings(Box::new(prefs_to_save)));
            if let Some(version) = should_notify_native {
                let prefs = cx.global::<AppController>().prefs.clone();
                let focused = is_main_focused(cx);
                dispatch_native_notification(
                    &prefs,
                    focused,
                    false,
                    "update",
                    i18n::t("update-notif-available-title"),
                    i18n::t_args(
                        "update-notif-available-body",
                        &[("version", version.into())],
                    ),
                    None,
                    None,
                );
            }
            if manual && new_update.is_some() {
                crate::show_or_open_window(cx);
            }
        }
        UpdaterEvent::StateChanged(state) => {
            let ready_ver = match &state {
                UpdateState::ReadyToInstall { meta, .. } => Some(meta.tag_name.clone()),
                _ => None,
            };
            let is_open_trigger = matches!(&state, UpdateState::UpdateAvailable(_))
                && cx.global::<AppController>().update_dialog_open;
            {
                let c = cx.global_mut::<AppController>();
                if let UpdateState::UpdateAvailable(ref m)
                | UpdateState::Downloading { meta: ref m, .. }
                | UpdateState::Verifying { meta: ref m }
                | UpdateState::ReadyToInstall { meta: ref m, .. }
                | UpdateState::Installing { meta: ref m } = state
                {
                    c.last_update_meta = Some(m.clone());
                }
                c.update_state = state.clone();
                if is_open_trigger {
                    c.update_dialog_open = true;
                }
            }
            if let Some(version) = ready_ver {
                let prefs = cx.global::<AppController>().prefs.clone();
                let focused = is_main_focused(cx);
                dispatch_native_notification(
                    &prefs,
                    focused,
                    false,
                    "update",
                    i18n::t("update-notif-ready-title"),
                    i18n::t_args("update-notif-ready-body", &[("version", version.into())]),
                    None,
                    None,
                );
            }
            notify_all_views(cx);
        }
        UpdaterEvent::InstallLaunched => {
            // Persist current preferences before exiting so the new version sees them intact.
            let prefs = cx.global::<AppController>().prefs.clone();
            let tx = cx.global::<AppController>().tx.clone();
            let _ = tx.try_send(clipx_downloader::Request::Settings(Box::new(prefs)));
            cx.quit();
        }
        UpdaterEvent::InstallFailed(message) => {
            let c = cx.global_mut::<AppController>();
            c.update_state = UpdateState::Failed {
                message,
                manual: true,
            };
            c.update_dialog_open = true;
            notify_all_views(cx);
        }
    }
}

fn is_main_focused(cx: &App) -> bool {
    let Some(handle) = cx.try_global::<AppController>().and_then(|c| c.window) else {
        return false;
    };
    cx.active_window().is_some_and(|aw| aw == handle.into())
}

fn notify_all_views(cx: &mut App) {
    let screen = cx.global::<AppController>().screen.clone();
    let settings = cx.global::<AppController>().settings_window;
    if let Some(screen) = screen {
        let _ = screen.update(cx, |_, cx| cx.notify());
    }
    if let Some(settings) = settings {
        let _ = settings.update(cx, |_, _, cx| cx.notify());
    }
}

pub(crate) fn open_update_dialog(cx: &mut App) {
    cx.global_mut::<AppController>().update_dialog_open = true;
    crate::show_or_open_window(cx);
    notify_all_views(cx);
}

pub(crate) fn close_update_dialog(cx: &mut App) {
    let c = cx.global_mut::<AppController>();
    c.update_dialog_open = false;
    #[cfg(debug_assertions)]
    {
        c.update_preview_open = false;
    }
    notify_all_views(cx);
}

// TEMPORARY: Remove before v26.4 release.
// Opens the real update dialog with simulated data (debug builds only).
// Never contacts GitHub, downloads files, launches installers, or modifies real updater state.
#[cfg(debug_assertions)]
pub(crate) fn open_update_preview(cx: &mut App) {
    let c = cx.global_mut::<AppController>();
    c.update_preview_open = true;
    crate::show_or_open_window(cx);
    notify_all_views(cx);
}

#[cfg(debug_assertions)]
fn simulated_preview_meta(installed: clipx_updater::ClipxVersion) -> ReleaseMetadata {
    let next = clipx_updater::ClipxVersion::new(installed.major, installed.minor + 1, 0);
    let tag = next.to_tag();
    let asset_name = clipx_updater::PlatformTarget::current()
        .unwrap_or(clipx_updater::PlatformTarget::LinuxX86_64)
        .expected_asset_name(next);
    ReleaseMetadata {
        version: next,
        tag_name: tag.clone(),
        html_url: format!("{OFFICIAL_RELEASES_URL}/tag/{tag}"),
        asset: clipx_updater::ReleaseAssetInfo {
            name: asset_name,
            download_url: format!("{OFFICIAL_RELEASES_URL}/tag/{tag}"),
            size: Some(228 * 1024 * 1024),
            sha256_digest: None,
        },
        checksums_url: None,
        etag: None,
    }
}

/// Formats a safe release page URL or falls back to the official releases index.
fn safe_release_url(meta: Option<&ReleaseMetadata>) -> String {
    let source = clipx_updater::ReleaseSource::official();
    meta.and_then(|m| source.validate_release_page_url(&m.html_url).ok())
        .unwrap_or_else(|| OFFICIAL_RELEASES_URL.to_owned())
}

fn open_external_url(url: String) {
    clipx_platform::open_url(url);
}

impl Screen {
    /// Counts all active operations that could be interrupted by restarting for an update.
    pub(crate) fn active_operations_count(&self) -> usize {
        let downloads = self.jobs.iter().filter(|j| j.state.running()).count();
        let conversions = self
            .converter
            .jobs
            .iter()
            .filter(|j| j.state.is_active())
            .count();
        let compressions = self
            .compressor
            .jobs
            .iter()
            .filter(|j| j.state.is_active())
            .count();
        let inspecting = usize::from(self.loading);
        downloads + conversions + compressions + inspecting
    }

    pub(crate) fn update_dialog_overlay(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let reduce = self.prefs.reduce;
        let controller = cx.global::<AppController>();
        #[cfg(debug_assertions)]
        let is_preview = controller.update_preview_open && !controller.update_dialog_open;
        #[cfg(not(debug_assertions))]
        let is_preview = false;
        let installed_ver = controller.updater.installed_version.to_tag();
        #[cfg(debug_assertions)]
        let state = if is_preview {
            UpdateState::UpdateAvailable(simulated_preview_meta(
                controller.updater.installed_version,
            ))
        } else {
            controller.update_state.clone()
        };
        #[cfg(not(debug_assertions))]
        let state = controller.update_state.clone();
        let meta_opt = match &state {
            UpdateState::UpdateAvailable(m)
            | UpdateState::Downloading { meta: m, .. }
            | UpdateState::Verifying { meta: m }
            | UpdateState::ReadyToInstall { meta: m, .. }
            | UpdateState::Installing { meta: m } => Some(m.clone()),
            _ => controller.last_update_meta.clone(),
        };
        let install_mode = controller.updater.install_mode.clone();
        let can_auto_install = is_preview || install_mode.can_auto_install();
        let active_ops = self.active_operations_count();

        let header = row()
            .w_full()
            .justify_between()
            .items_center()
            .child(
                row()
                    .gap(px(8.))
                    .items_center()
                    .child(icon("download").size(px(16.)).text_color(p.accent))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(i18n::t("update-dialog-title")),
                    ),
            )
            .child(
                Button::new("update-dialog-x")
                    .ghost()
                    .xsmall()
                    .icon(icon("x").size(px(14.)).text_color(p.dim))
                    .disabled(matches!(state, UpdateState::Installing { .. }))
                    .on_click(|_, _, cx| close_update_dialog(cx)),
            );

        let mut card = col()
            .w(px(440.))
            .max_w(px(440.))
            .p(px(20.))
            .gap(px(14.))
            .rounded(px(10.))
            .bg(p.elevated)
            .border_1()
            .border_color(p.line)
            .shadow_lg()
            .text_size(px(BODY))
            .text_color(p.text)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header);

        if is_preview {
            card = card.child(
                div()
                    .w_full()
                    .px_3()
                    .py(px(6.))
                    .rounded(px(6.))
                    .bg(p.accent.opacity(0.12))
                    .border_1()
                    .border_color(p.accent.opacity(0.35))
                    .text_size(px(11.))
                    .text_color(p.accent)
                    .child(i18n::t("update-preview-badge")),
            );
        }

        let release_url = safe_release_url(meta_opt.as_ref());

        let kv_row = |label: String, value: String| {
            row()
                .w_full()
                .justify_between()
                .items_center()
                .text_size(px(SECONDARY))
                .child(div().text_color(p.dim).child(label))
                .child(
                    div()
                        .text_color(p.text)
                        .font_weight(FontWeight::MEDIUM)
                        .child(value),
                )
        };

        if let Some(ref meta) = meta_opt {
            let size_label = meta
                .asset
                .size
                .map(format_bytes)
                .unwrap_or_else(|| i18n::t("update-dialog-size-unknown"));
            card = card.child(
                col()
                    .w_full()
                    .gap(px(6.))
                    .p(px(12.))
                    .rounded(px(8.))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.line)
                    .child(kv_row(
                        i18n::t("update-dialog-current"),
                        installed_ver.clone(),
                    ))
                    .child(kv_row(i18n::t("update-dialog-new"), meta.tag_name.clone()))
                    .child(kv_row(i18n::t("update-dialog-size"), size_label)),
            );
        }

        let notes_url = release_url.clone();
        let notes_link = row().w_full().child(
            div()
                .id("update-view-notes")
                .text_size(px(SECONDARY))
                .text_color(p.accent)
                .cursor_pointer()
                .hover(|s| s.underline())
                .on_click(move |_, _, _| {
                    if !is_preview {
                        open_external_url(notes_url.clone());
                    }
                })
                .child(i18n::t("update-dialog-view-notes")),
        );

        match state {
            UpdateState::UpdateAvailable(meta) => {
                card = card.child(notes_link);
                if !can_auto_install {
                    let msg = match install_mode {
                        InstallMode::LinuxAppImage {
                            writable: false, ..
                        } => i18n::t("update-dialog-not-writable"),
                        _ => i18n::t("update-dialog-dev-build"),
                    };
                    card = card.child(
                        div()
                            .w_full()
                            .p(px(10.))
                            .rounded(px(6.))
                            .bg(p.warn.opacity(0.12))
                            .border_1()
                            .border_color(p.warn.opacity(0.35))
                            .text_size(px(11.))
                            .text_color(p.text)
                            .whitespace_normal()
                            .child(msg),
                    );
                    let open_url = release_url.clone();
                    card = card.child(
                        row()
                            .w_full()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                Button::new("update-later")
                                    .ghost()
                                    .label(i18n::t("update-dialog-later"))
                                    .on_click(|_, _, cx| close_update_dialog(cx)),
                            )
                            .child(
                                Button::new("update-open-release")
                                    .primary()
                                    .label(i18n::t("update-dialog-open-release"))
                                    .on_click(move |_, _, cx| {
                                        open_external_url(open_url.clone());
                                        close_update_dialog(cx);
                                    }),
                            ),
                    );
                } else {
                    card = card.child(
                        row()
                            .w_full()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                Button::new("update-later")
                                    .ghost()
                                    .label(i18n::t("update-dialog-later"))
                                    .on_click(|_, _, cx| close_update_dialog(cx)),
                            )
                            .child(
                                Button::new("update-download-install")
                                    .primary()
                                    .label(i18n::t("update-dialog-download-install"))
                                    .on_click(move |_, _, cx| {
                                        if is_preview {
                                            close_update_dialog(cx);
                                            return;
                                        }
                                        let upd = cx.global::<AppController>().updater.clone();
                                        upd.start_download(meta.clone());
                                    }),
                            ),
                    );
                }
            }
            UpdateState::Downloading {
                downloaded,
                total,
                speed_bps,
                ..
            } => {
                let pct = total
                    .filter(|&t| t > 0)
                    .map(|t| ((downloaded as f64 / t as f64) * 100.0).clamp(0.0, 100.0) as f32)
                    .unwrap_or(0.0);
                let transfer_text = match total {
                    Some(t) => format!("{} / {}", format_bytes(downloaded), format_bytes(t)),
                    None => format_bytes(downloaded),
                };
                let speed_text = format!("{}/s", format_bytes(speed_bps));
                card = card
                    .child(
                        col()
                            .w_full()
                            .gap(px(8.))
                            .child(
                                row()
                                    .w_full()
                                    .justify_between()
                                    .text_size(px(SECONDARY))
                                    .child(
                                        div()
                                            .text_color(p.text)
                                            .child(i18n::t("update-dialog-downloading")),
                                    )
                                    .child(div().text_color(p.dim).child(format!("{pct:.0}%"))),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(6.))
                                    .rounded(px(3.))
                                    .bg(p.scrollbar_track)
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(pct / 100.0))
                                            .rounded(px(3.))
                                            .bg(p.accent),
                                    ),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .justify_between()
                                    .text_size(px(11.))
                                    .text_color(p.dim)
                                    .child(transfer_text)
                                    .child(speed_text),
                            ),
                    )
                    .child(
                        row().w_full().justify_end().child(
                            Button::new("update-cancel-dl")
                                .outline()
                                .label(i18n::t("update-dialog-cancel"))
                                .on_click(|_, _, cx| {
                                    cx.global::<AppController>().updater.cancel_download();
                                }),
                        ),
                    );
            }
            UpdateState::Verifying { .. } => {
                card = card.child(
                    col()
                        .w_full()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(SECONDARY))
                                .text_color(p.text)
                                .child(i18n::t("update-dialog-verifying")),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(6.))
                                .rounded(px(3.))
                                .bg(p.scrollbar_track)
                                .overflow_hidden()
                                .child(
                                    div().h_full().w(relative(0.6)).rounded(px(3.)).bg(p.accent),
                                ),
                        ),
                );
            }
            UpdateState::ReadyToInstall {
                meta, staged_path, ..
            } => {
                card = card.child(
                    row()
                        .gap(px(8.))
                        .items_center()
                        .text_size(px(SECONDARY))
                        .child(icon("check").size(px(15.)).text_color(p.ok))
                        .child(
                            div()
                                .text_color(p.text)
                                .whitespace_normal()
                                .child(i18n::t("update-dialog-ready")),
                        ),
                );
                if active_ops > 0 {
                    card = card.child(
                        col()
                            .w_full()
                            .gap(px(4.))
                            .p(px(10.))
                            .rounded(px(6.))
                            .bg(p.warn.opacity(0.12))
                            .border_1()
                            .border_color(p.warn.opacity(0.35))
                            .child(
                                div()
                                    .text_size(px(SECONDARY))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.warn)
                                    .child(i18n::t("update-dialog-active-ops-title")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(p.text)
                                    .whitespace_normal()
                                    .child(i18n::t_args(
                                        "update-dialog-active-ops-desc",
                                        &[("count", active_ops.into())],
                                    )),
                            ),
                    );
                }
                card = card.child(notes_link).child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            Button::new("update-defer-install")
                                .ghost()
                                .label(i18n::t("update-dialog-defer"))
                                .on_click(|_, _, cx| close_update_dialog(cx)),
                        )
                        .child(
                            Button::new("update-install-now")
                                .primary()
                                .label(i18n::t("update-dialog-install-now"))
                                .on_click(move |_, _, cx| {
                                    cx.global::<AppController>()
                                        .updater
                                        .install_ready(meta.clone(), staged_path.clone());
                                }),
                        ),
                );
            }
            UpdateState::Installing { .. } => {
                card = card.child(
                    div()
                        .text_size(px(SECONDARY))
                        .text_color(p.dim)
                        .child(i18n::t("update-dialog-installing")),
                );
            }
            UpdateState::Cancelled => {
                card = card
                    .child(
                        div()
                            .text_size(px(SECONDARY))
                            .text_color(p.dim)
                            .child(i18n::t("update-dialog-cancelled")),
                    )
                    .child(
                        row().w_full().justify_end().child(
                            Button::new("update-close-cancel")
                                .outline()
                                .label(i18n::t("update-dialog-close"))
                                .on_click(|_, _, cx| close_update_dialog(cx)),
                        ),
                    );
            }
            UpdateState::Failed { message, .. } => {
                let friendly = if message == "rate-limit" {
                    i18n::t("update-dialog-rate-limit")
                } else {
                    message
                };
                let open_url = release_url.clone();
                card = card
                    .child(
                        col()
                            .w_full()
                            .gap(px(4.))
                            .p(px(10.))
                            .rounded(px(6.))
                            .bg(p.bad.opacity(0.12))
                            .border_1()
                            .border_color(p.bad.opacity(0.35))
                            .child(
                                div()
                                    .text_size(px(SECONDARY))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.bad)
                                    .child(i18n::t("update-dialog-failed")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(p.text)
                                    .whitespace_normal()
                                    .child(friendly),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                Button::new("update-fail-open")
                                    .ghost()
                                    .label(i18n::t("update-dialog-open-release"))
                                    .on_click(move |_, _, _| open_external_url(open_url.clone())),
                            )
                            .when_some(meta_opt.clone(), |r, meta| {
                                r.child(
                                    Button::new("update-retry")
                                        .outline()
                                        .label(i18n::t("update-dialog-retry"))
                                        .on_click(move |_, _, cx| {
                                            cx.global::<AppController>()
                                                .updater
                                                .start_download(meta.clone());
                                        }),
                                )
                            })
                            .child(
                                Button::new("update-close-fail")
                                    .primary()
                                    .label(i18n::t("update-dialog-close"))
                                    .on_click(|_, _, cx| close_update_dialog(cx)),
                            ),
                    );
            }
            UpdateState::Idle | UpdateState::Checking { .. } | UpdateState::UpToDate { .. } => {
                card = card.child(
                    row().w_full().justify_end().child(
                        Button::new("update-close-idle")
                            .primary()
                            .label(i18n::t("update-dialog-close"))
                            .on_click(|_, _, cx| close_update_dialog(cx)),
                    ),
                );
            }
        }

        let card_el = if !reduce {
            card.with_animation(
                "update-dialog-enter",
                Animation::new(Duration::from_millis(160)).with_easing(gpui::ease_out_quint()),
                |el, t| el.opacity(t).mt(px(8. * (1.0 - t))),
            )
            .into_any_element()
        } else {
            card.into_any_element()
        };

        div()
            .id("update-modal-backdrop")
            .absolute()
            .inset_0()
            .size_full()
            .occlude()
            .key_context("ClipXUpdateModal")
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| {
                let is_installing = cx.try_global::<AppController>().is_some_and(|c| {
                    #[cfg(debug_assertions)]
                    if c.update_preview_open {
                        return false;
                    }
                    matches!(
                        c.update_state,
                        clipx_updater::UpdateState::Installing { .. }
                    )
                });
                if !is_installing {
                    close_update_dialog(cx);
                }
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_move(|_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .bg(p.scrim)
            .flex()
            .items_center()
            .justify_center()
            .child(card_el)
            .into_any_element()
    }
}

/// Formats `Settings → General → Updates` last-checked timestamp cleanly.
pub(crate) fn format_last_checked(ts: Option<i64>) -> String {
    match ts {
        Some(secs) if secs > 0 => format_timestamp(secs),
        _ => i18n::t("pref-last-checked-never"),
    }
}
