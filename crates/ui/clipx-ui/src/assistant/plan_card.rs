//! The plan of a task with several steps, kept current by the work itself.

use super::*;
use crate::media_slot::status_indicator;
use clipx_ai::{
    history::CardState,
    plan::{Plan, Step, StepState},
};

fn indicator(state: StepState, p: Palette) -> AnyElement {
    let (glyph, tint, spin) = match state {
        StepState::Pending => ("circle-dashed", p.dim, None),
        StepState::InProgress => ("loader-circle", p.accent, Some(Duration::from_millis(1000))),
        StepState::Completed => ("circle-check", p.ok, None),
        StepState::Failed => ("circle-alert", p.bad, None),
        StepState::Cancelled => ("circle-x", p.dim, None),
        StepState::Skipped => ("circle-minus", p.dim, None),
    };
    status_indicator(glyph, tint, spin)
}

impl AssistantPanel {
    /// Where a step stands now. `ended` is set once no reply is working on the plan.
    fn step_state(&self, step: &Step, ended: Option<StepState>) -> StepState {
        let work = step.target.as_ref().and_then(|target| {
            // A step follows its download through later attempts.
            let latest = self.conversations[self.current].latest_attempt(&target.key());
            let tracked = self.tracked.iter().find(|(t, _)| t.key() == latest);
            match tracked.map(|(_, tracked)| tracked) {
                // Seen running by an earlier session is not running now.
                Some(t) if t.live || t.card.state != CardState::Running => Some(t.card.state),
                _ => None,
            }
        });
        match (step.shown(work), ended) {
            (StepState::InProgress, Some(ended)) if work.is_none() => ended,
            (state, _) => state,
        }
    }

    pub(super) fn plan_card(
        &self,
        plan: &Plan,
        ended: Option<StepState>,
        mark: String,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let folded = self.conversations[self.current].folded.contains(&mark);
        let states: Vec<_> = plan
            .steps
            .iter()
            .map(|step| self.step_state(step, ended))
            .collect();
        let done = states
            .iter()
            .filter(|s| **s == StepState::Completed)
            .count();
        let toggle = mark.clone();
        let head = row()
            .id(SharedString::from(format!("plan-{mark}")))
            .w_full()
            .gap(px(GAP))
            .px(px(GAP))
            .py(px(5.))
            .rounded(px(GAP))
            .cursor_pointer()
            .tab_index(0)
            .hover(|d| d.bg(p.hover))
            .focus_visible(|d| d.bg(p.hover))
            .on_click(cx.listener(move |s, _, _, cx| s.toggle_plan(&toggle, cx)))
            .child(
                icon("list-checks")
                    .size(px(12.))
                    .flex_shrink_0()
                    .text_color(p.accent),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(rem_px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(i18n::t("assistant-plan")),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(rem_px(11.))
                    .text_color(p.dim)
                    .child(format!("{done}/{}", plan.steps.len())),
            )
            .child(
                icon(if folded {
                    "chevron-right"
                } else {
                    "chevron-down"
                })
                .size(px(12.))
                .flex_shrink_0()
                .text_color(p.dim),
            );
        let steps = plan.steps.iter().zip(states).map(|(step, state)| {
            let quiet = matches!(state, StepState::Pending | StepState::Skipped);
            row()
                .w_full()
                .items_start()
                .gap(px(GAP))
                .child(
                    div()
                        .h(rem_px(16.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .child(indicator(state, p)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .line_height(rem_px(16.))
                        .text_size(rem_px(11.5))
                        .text_color(if quiet { p.dim } else { p.text_secondary })
                        .when(state == StepState::Skipped, |d| d.line_through())
                        .child(step.title.clone()),
                )
        });
        col()
            .w_full()
            .flex_shrink_0()
            .rounded(px(GAP))
            .border_1()
            .border_color(p.line.opacity(0.5))
            .child(head)
            .when(!folded, |d| {
                d.child(
                    col()
                        .w_full()
                        .gap(px(5.))
                        .p(px(GAP))
                        .border_t_1()
                        .border_color(p.line.opacity(0.5))
                        .children(steps),
                )
            })
    }
}
