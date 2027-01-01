//! Trims requested through the local API. They run beside the page's own export, so
//! they are listed here to be followed and cancelled.

use super::TrimmerView;
use crate::{
    AppController,
    design::{Palette, caption, col, rem_px, row},
};
use clipx_core::{
    i18n,
    media_ops::{Operation, OperationKind, OperationState},
};
use gpui::{prelude::*, *};
use gpui_component::{
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
};

impl TrimmerView {
    pub(super) fn api_trims(&self, p: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let trims: Vec<Operation> = cx
            .global::<AppController>()
            .media
            .list()
            .into_iter()
            .filter(|o| o.kind == OperationKind::Trim)
            .collect();
        if trims.is_empty() {
            return None;
        }
        let rows = trims.into_iter().enumerate().map(|(index, trim)| {
            let finished = trim.state.finished();
            let (state, color) = match trim.state {
                OperationState::Pending | OperationState::Queued => {
                    (i18n::t("api-trim-queued"), p.dim)
                }
                OperationState::Running => (
                    format!(
                        "{} {:.0}%",
                        i18n::t("api-trim-running"),
                        trim.progress * 100.0
                    ),
                    p.accent,
                ),
                OperationState::Completed => (i18n::t("api-trim-completed"), p.ok),
                OperationState::Failed => (i18n::t("api-trim-failed"), p.bad),
                OperationState::Cancelled => (i18n::t("api-trim-cancelled"), p.warn),
            };
            let file = trim
                .output
                .as_ref()
                .unwrap_or(&trim.input)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let label = if finished {
                i18n::t("api-trim-dismiss")
            } else {
                i18n::t("api-trim-cancel")
            };
            let id = trim.id;
            row()
                .w_full()
                .child(div().flex_1().min_w_0().child(caption(file, p)))
                .child(caption(state, p).flex_shrink_0().text_color(color))
                .child(
                    Button::new(("api-trim", index))
                        .ghost()
                        .label(label)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            let media = cx.global::<AppController>().media.clone();
                            if finished {
                                media.dismiss(&id);
                            } else {
                                // The hub does the work; the state arrives as an event.
                                drop(media.cancel(id.clone()));
                            }
                            cx.notify();
                        })),
                )
        });
        Some(
            col()
                .w_full()
                .flex_shrink_0()
                .max_h(rem_px(110.))
                .px_5()
                .py(px(4.))
                .gap(px(2.))
                .child(caption(i18n::t("api-trims-title"), p))
                .child(col().w_full().overflow_y_scrollbar().children(rows)),
        )
    }
}
