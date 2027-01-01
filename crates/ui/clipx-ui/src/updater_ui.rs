//! Silent updater UI bridge: event dispatch, Status Bar indicator,
//! exit-time / restart apply coordination, and debug-only preview overlay.
use crate::{
    AppController, Dismiss, Screen,
    design::{BODY, Palette, SECONDARY, col, icon, mono_font, rem_px, row},
    library::{format_bytes, format_timestamp},
};
use clipx_core::i18n;
use clipx_updater::{
    InstallMode, OFFICIAL_RELEASES_URL, ReleaseMetadata, UpdateState, UpdaterEvent,
};
use gpui::{prelude::*, *};
use gpui_component::button::{Button, ButtonVariants};
use std::time::Duration;

/// Handles events emitted by the background `clipx-updater` worker on the GPUI main thread.
///
/// Intentionally never opens automatic modal dialogs, never opens external browsers,
/// and never interrupts active user workflows.
pub(crate) fn dispatch_updater_event(ev: UpdaterEvent, cx: &mut App) {
    match ev {
        UpdaterEvent::CheckCompleted {
            checked_at,
            etag,
            new_update,
            ..
        } => {
            let prefs_to_save;
            {
                let c = cx.global_mut::<AppController>();
                c.prefs.updates.last_checked = Some(checked_at);
                if etag.is_some() {
                    c.prefs.updates.etag = etag;
                }
                if let Some(ref meta) = new_update {
                    c.last_update_meta = Some(meta.clone());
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
            notify_all_views(cx);
        }
        UpdaterEvent::StateChanged(state) => {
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
                c.update_state = state;
            }
            notify_all_views(cx);
        }
    }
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

/// Counts active downloads, conversions, and compressions across the running app.
pub(crate) fn total_active_operations(cx: &App) -> usize {
    let Some(c) = cx.try_global::<AppController>() else {
        return 0;
    };
    let dl = c.jobs.iter().filter(|j| j.state.running()).count();
    let tool_ops = c
        .screen
        .as_ref()
        .and_then(|s| s.upgrade())
        .map(|screen| {
            let s = screen.read(cx);
            let conv = s
                .converter
                .jobs
                .iter()
                .filter(|j| j.state.is_active())
                .count();
            let cmp = s
                .compressor
                .jobs
                .iter()
                .filter(|j| j.state.is_active())
                .count();
            conv + cmp
        })
        .unwrap_or(0);
    let trim = c
        .trimmer
        .as_ref()
        .is_some_and(|t| t.read(cx).is_exporting());
    dl + tool_ops + usize::from(trim)
}

/// Configures whether `clipx-app` should silently apply a prepared update upon exit.
///
/// Only arms silent exit installation when `allow_apply` is true, `auto_install` is
/// enabled, an update is verified and staged, and zero operations are active.
pub(crate) fn sync_exit_update_policy(cx: &mut App, allow_apply: bool) {
    let active = total_active_operations(cx);
    let c = cx.global::<AppController>();
    let should_apply = allow_apply
        && c.prefs.updates.auto_install
        && matches!(c.update_state, UpdateState::ReadyToInstall { .. })
        && active == 0;
    if should_apply {
        c.updater.schedule_apply_on_exit(false);
    } else {
        c.updater.clear_apply_on_exit();
    }
}

/// Handles clicking `Restart to update` from the Status Bar or Settings → About → Updates.
///
/// Blocks restart cleanly and shows a discreet notice if any download, conversion, or
/// compression is currently active.
pub(crate) fn request_restart_to_update(cx: &mut App) {
    let active = total_active_operations(cx);
    if active > 0 {
        let msg = i18n::t_args("statusbar-update-blocked", &[("count", active.into())]);
        let win = cx.global::<AppController>().window;
        let screen = cx.global::<AppController>().screen.clone();
        if let (Some(win), Some(screen)) = (win, screen) {
            let _ = win.update(cx, |_, w, cx| {
                let _ = screen.update(cx, |s, cx| {
                    s.show_notice(msg.clone(), w, cx);
                    cx.notify();
                });
            });
        }
        return;
    }

    let (prefs, tx, updater, meta) = {
        let c = cx.global::<AppController>();
        let meta = match &c.update_state {
            UpdateState::ReadyToInstall { meta, .. } => Some(meta.clone()),
            _ => None,
        };
        (c.prefs.clone(), c.tx.clone(), c.updater.clone(), meta)
    };
    let Some(meta) = meta else {
        return;
    };
    if !updater.schedule_apply_on_exit(true) {
        return;
    }
    let _ = tx.try_send(clipx_downloader::Request::Settings(Box::new(prefs)));
    cx.global_mut::<AppController>().update_state = UpdateState::Installing { meta };
    notify_all_views(cx);
    cx.quit();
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

/// Help → Check for Updates: starts a manual check and reports it in the update dialog.
///
/// An operation already in flight is only shown, never restarted. Must run outside a
/// `Screen` update, since every view is notified.
pub(crate) fn check_for_updates_manually(cx: &mut App) {
    let c = cx.global_mut::<AppController>();
    c.update_dialog_open = true;
    #[cfg(debug_assertions)]
    {
        c.update_preview_open = false;
    }
    if !update_in_flight(&c.update_state) && c.updater.check_now(true) {
        // Shown at once, which also blocks a second request before the worker answers.
        c.update_state = UpdateState::Checking { manual: true };
    }
    crate::show_or_open_window(cx);
    notify_all_views(cx);
}

/// States in which a new check would race or discard work the updater already holds.
fn update_in_flight(state: &UpdateState) -> bool {
    matches!(
        state,
        UpdateState::Checking { .. }
            | UpdateState::Downloading { .. }
            | UpdateState::Verifying { .. }
            | UpdateState::ReadyToInstall { .. }
            | UpdateState::Installing { .. }
    )
}

// TEMPORARY: Remove before release.
// Opens the update dialog preview with simulated data (debug builds only).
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
pub(crate) fn safe_release_url(meta: Option<&ReleaseMetadata>) -> String {
    let source = clipx_updater::ReleaseSource::official();
    meta.and_then(|m| source.validate_release_page_url(&m.html_url).ok())
        .unwrap_or_else(|| OFFICIAL_RELEASES_URL.to_owned())
}

pub(crate) fn open_external_url(url: String) {
    clipx_platform::open_url(url);
}

fn status_spinner(color: Hsla) -> AnyElement {
    crate::motion::spinner(
        icon("loader-circle").size(px(13.)).text_color(color),
        Duration::from_millis(900),
    )
}

/// Builds the discreet status-bar update indicator, returning `None` when idle or up to date.
pub(crate) fn status_bar_update_indicator(p: Palette, cx: &App) -> Option<AnyElement> {
    let c = cx.try_global::<AppController>()?;
    let mono = mono_font(cx);

    let (glyph, label, color, tooltip_text, action_kind): (
        AnyElement,
        String,
        Hsla,
        Option<String>,
        u8,
    ) = match &c.update_state {
        UpdateState::Idle | UpdateState::UpToDate { .. } | UpdateState::Cancelled => return None,
        UpdateState::Checking { .. } => (
            status_spinner(p.accent),
            i18n::t("statusbar-update-checking"),
            p.accent,
            None,
            0,
        ),
        UpdateState::Downloading {
            downloaded, total, ..
        } => {
            let text = match total.filter(|&t| t > 0) {
                Some(t) => {
                    let pct = ((*downloaded as f64 / t as f64) * 100.0).clamp(0.0, 100.0) as u32;
                    i18n::t_args(
                        "statusbar-update-downloading-pct",
                        &[("pct", pct.to_string().into())],
                    )
                }
                None => i18n::t("statusbar-update-downloading"),
            };
            (status_spinner(p.accent), text, p.accent, None, 1)
        }
        UpdateState::Verifying { .. } => (
            status_spinner(p.accent),
            i18n::t("statusbar-update-verifying"),
            p.accent,
            None,
            1,
        ),
        UpdateState::ReadyToInstall { meta, .. } => (
            icon("refresh-cw")
                .size(px(13.))
                .text_color(p.accent)
                .into_any_element(),
            i18n::t("statusbar-update-ready"),
            p.accent,
            Some(i18n::t_args(
                "statusbar-update-ready-tooltip",
                &[("version", meta.tag_name.clone().into())],
            )),
            2,
        ),
        UpdateState::Installing { .. } => (
            status_spinner(p.accent),
            i18n::t("statusbar-update-installing"),
            p.accent,
            None,
            0,
        ),
        UpdateState::UpdateAvailable(meta) => (
            icon("download")
                .size(px(13.))
                .text_color(p.accent)
                .into_any_element(),
            i18n::t_args(
                "statusbar-update-available",
                &[("version", meta.tag_name.clone().into())],
            ),
            p.accent,
            None,
            1,
        ),
        UpdateState::Failed {
            message,
            manual: true,
        } => {
            let tip = if message == "rate-limit" {
                i18n::t("update-dialog-rate-limit")
            } else {
                message.clone()
            };
            (
                icon("circle-alert")
                    .size(px(13.))
                    .text_color(p.bad)
                    .into_any_element(),
                i18n::t("statusbar-update-failed"),
                p.bad,
                Some(tip),
                1,
            )
        }
        UpdateState::Failed { manual: false, .. } => return None,
    };

    let base = row()
        .id("sb-update-indicator")
        .h(rem_px(22.))
        .px(px(6.))
        .gap(px(5.))
        .items_center()
        .rounded(px(5.))
        .font_family(mono)
        .text_size(rem_px(11.5))
        .text_color(color)
        .when(action_kind > 0, |r| {
            r.cursor_pointer()
                .hover(|h| h.bg(p.action_hover))
                .active(|h| h.bg(p.action_active))
                .on_click(move |_, _, cx| match action_kind {
                    2 => request_restart_to_update(cx),
                    _ => crate::settings_window::open_settings_at(
                        crate::settings_window::SettingsCategory::AboutUpdatesSub,
                        cx,
                    ),
                })
        })
        .child(glyph)
        .child(label);

    let el = if let Some(tip) = tooltip_text {
        crate::widgets::with_tooltip("tip-sb-update", tip, base).into_any_element()
    } else {
        base.into_any_element()
    };
    Some(el)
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
        downloads + conversions + compressions
    }

    pub(crate) fn update_dialog_overlay(
        &self,
        p: Palette,
        radii: Corners<Pixels>,
        cx: &Context<Self>,
    ) -> AnyElement {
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
            // These report on the check itself, not on a previously seen release.
            UpdateState::Idle
            | UpdateState::Checking { .. }
            | UpdateState::UpToDate { .. }
            | UpdateState::Failed { .. } => None,
            UpdateState::Cancelled => controller.last_update_meta.clone(),
        };
        let install_mode = controller.updater.install_mode.clone();
        let can_auto_install = is_preview || install_mode.can_auto_install();

        let close_btn = div()
            .id("update-dialog-x")
            .size(px(24.))
            .rounded_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .text_color(p.dim)
            .cursor_pointer()
            .hover(|h| h.bg(p.action_hover).text_color(p.text))
            .active(|h| h.bg(p.action_active).text_color(p.text))
            .on_click(|_, _, cx| close_update_dialog(cx))
            .child(icon("x").size(px(13.)));

        let title_key = if meta_opt.is_some() {
            "update-dialog-title"
        } else {
            "update-dialog-title-check"
        };
        let subtitle = match &meta_opt {
            Some(m) => i18n::t_args(
                "update-dialog-subtitle",
                &[("version", m.tag_name.clone().into())],
            ),
            None => i18n::t_args(
                "update-dialog-subtitle",
                &[("version", installed_ver.clone().into())],
            ),
        };

        let hero = col()
            .w_full()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .pt_1()
            .pb_1()
            .child(
                img("clipx.svg")
                    .w(px(64.))
                    .h(px(64.))
                    .mb_1()
                    .object_fit(ObjectFit::Contain),
            )
            .when(is_preview, |c| {
                c.child(
                    div()
                        .px(px(10.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(p.accent.opacity(0.12))
                        .border_1()
                        .border_color(p.accent.opacity(0.28))
                        .text_size(rem_px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.accent)
                        .child(i18n::t("update-preview-pill")),
                )
            })
            .child(
                div()
                    .text_size(rem_px(19.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.text)
                    .text_center()
                    .child(i18n::t(title_key)),
            )
            .when(meta_opt.is_some(), |c| {
                c.child(
                    div()
                        .text_size(rem_px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.accent)
                        .child(subtitle),
                )
            });

        let mut card = col()
            .relative()
            .w(px(420.))
            .max_w(px(440.))
            .p(px(24.))
            .gap(px(16.))
            .rounded(px(12.))
            .bg(p.bg)
            .border_1()
            .border_color(p.line)
            .shadow_lg()
            .text_size(rem_px(BODY))
            .text_color(p.text)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .absolute()
                    .top(px(14.))
                    .right(px(14.))
                    .child(close_btn),
            )
            .child(hero);

        let release_url = safe_release_url(meta_opt.as_ref());

        if let Some(ref meta) = meta_opt {
            let size_label = meta
                .asset
                .size
                .map(format_bytes)
                .unwrap_or_else(|| i18n::t("update-dialog-size-unknown"));
            let kv_row = |label: String, value: String, accent: bool, top_border: bool| {
                row()
                    .w_full()
                    .px_4()
                    .py(px(10.))
                    .justify_between()
                    .items_center()
                    .text_size(rem_px(SECONDARY))
                    .when(top_border, |r| {
                        r.border_t_1().border_color(p.line.opacity(0.45))
                    })
                    .child(
                        div()
                            .font_family(crate::design::secondary_font(cx))
                            .text_color(p.dim)
                            .child(label),
                    )
                    .child(
                        div()
                            .text_color(if accent { p.accent } else { p.text })
                            .font_weight(if accent {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .child(value),
                    )
            };
            card = card.child(
                col()
                    .w_full()
                    .rounded(px(10.))
                    .bg(p.rail)
                    .border_1()
                    .border_color(p.line.opacity(0.78))
                    .overflow_hidden()
                    .child(kv_row(
                        i18n::t("update-dialog-current"),
                        installed_ver,
                        false,
                        false,
                    ))
                    .child(kv_row(
                        i18n::t("update-dialog-new"),
                        meta.tag_name.clone(),
                        true,
                        true,
                    ))
                    .child(kv_row(
                        i18n::t("update-dialog-size"),
                        size_label,
                        false,
                        true,
                    )),
            );
        }

        if let UpdateState::UpdateAvailable(meta) = state {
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
                        .rounded(px(8.))
                        .bg(p.warn.opacity(0.12))
                        .border_1()
                        .border_color(p.warn.opacity(0.35))
                        .text_size(rem_px(11.5))
                        .text_color(p.text)
                        .whitespace_normal()
                        .child(msg),
                );
            }
            let open_url = release_url;
            card = card.child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("update-preview-close")
                            .ghost()
                            .h(rem_px(34.))
                            .rounded(px(7.))
                            .label(i18n::t("update-dialog-close"))
                            .on_click(|_, _, cx| close_update_dialog(cx)),
                    )
                    .child(
                        Button::new("update-preview-action")
                            .primary()
                            .h(rem_px(34.))
                            .rounded(px(7.))
                            .label(if can_auto_install {
                                i18n::t("pref-check-updates-download-btn")
                            } else {
                                i18n::t("update-dialog-open-release")
                            })
                            .on_click(move |_, _, cx| {
                                if is_preview {
                                    close_update_dialog(cx);
                                    return;
                                }
                                if can_auto_install {
                                    cx.global::<AppController>()
                                        .updater
                                        .start_download(meta.clone());
                                } else {
                                    open_external_url(open_url.clone());
                                }
                                close_update_dialog(cx);
                            }),
                    ),
            );
        } else {
            let status = |glyph: AnyElement, text: String| {
                row()
                    .w_full()
                    .justify_center()
                    .items_start()
                    .gap(px(8.))
                    .child(div().pt(px(2.)).flex_shrink_0().child(glyph))
                    .child(div().min_w_0().whitespace_normal().child(text))
            };
            let mark = |name: &str, color: Hsla| {
                icon(name)
                    .size(px(15.))
                    .text_color(color)
                    .into_any_element()
            };
            let busy = |key: &str| status(status_spinner(p.accent), i18n::t(key));
            let report = match &state {
                UpdateState::Checking { .. } => Some(busy("statusbar-update-checking")),
                UpdateState::Downloading { .. } => Some(busy("update-dialog-downloading")),
                UpdateState::Verifying { .. } => Some(busy("update-dialog-verifying")),
                UpdateState::Installing { .. } => Some(busy("update-dialog-installing")),
                UpdateState::UpToDate { .. } => Some(status(
                    mark("check", p.ok),
                    i18n::t("pref-check-updates-up-to-date"),
                )),
                UpdateState::ReadyToInstall { .. } => {
                    Some(status(mark("check", p.ok), i18n::t("update-dialog-ready")))
                }
                UpdateState::Failed { message, .. } => Some(status(
                    mark("circle-alert", p.bad),
                    if message == "rate-limit" {
                        i18n::t("update-dialog-rate-limit")
                    } else {
                        format!("{} {message}", i18n::t("update-dialog-check-failed"))
                    },
                )),
                _ => None,
            };
            let failed = matches!(state, UpdateState::Failed { .. });
            card = card.when_some(report, |card, report| card.child(report));
            card = card.child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(px(8.))
                    .when(failed, |r| {
                        r.child(
                            Button::new("update-check-retry")
                                .ghost()
                                .h(rem_px(34.))
                                .rounded(px(7.))
                                .label(i18n::t("update-dialog-retry"))
                                .on_click(|_, _, cx| check_for_updates_manually(cx)),
                        )
                    })
                    .child(
                        Button::new("update-close-idle")
                            .primary()
                            .h(rem_px(34.))
                            .rounded(px(7.))
                            .label(i18n::t("update-dialog-close"))
                            .on_click(|_, _, cx| close_update_dialog(cx)),
                    ),
            );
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
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| close_update_dialog(cx)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_move(|_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .bg(p.scrim)
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .flex()
            .items_center()
            .justify_center()
            .child(card_el)
            .into_any_element()
    }
}

/// Formats `Settings → About → Updates` last-checked timestamp cleanly.
pub(crate) fn format_last_checked(ts: Option<i64>) -> String {
    match ts {
        Some(secs) if secs > 0 => format_timestamp(secs),
        _ => i18n::t("pref-last-checked-never"),
    }
}
