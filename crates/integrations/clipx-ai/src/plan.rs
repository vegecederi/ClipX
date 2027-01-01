//! The plan an agent shows for work with several steps. It lives in the results of the
//! calls that wrote it, so it is persisted, rewound and replayed with the conversation.
//! What the model claims is checked here: a step is only done when the work says so.

use crate::{
    chat::{Target, Turn},
    follow::STARTS,
    history::CardState,
    tools::converses,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PLAN: &str = "update_plan";
const STEPS_MAX: usize = 12;
const TITLE_CHARS: usize = 120;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    #[default]
    Pending,
    InProgress,
    Completed,
    Failed,
    Cancelled,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub title: String,
    #[serde(default)]
    pub status: StepState,
    /// The download or operation that carries the step out.
    #[serde(default)]
    pub target: Option<Target>,
}

impl Step {
    /// The state to show, given where the step's work stands now.
    pub fn shown(&self, work: Option<CardState>) -> StepState {
        match (self.status, work) {
            (StepState::Completed | StepState::Skipped, _) | (_, None) => self.status,
            (_, Some(work)) => from_work(work),
        }
    }
}

fn from_work(work: CardState) -> StepState {
    match work {
        CardState::Done => StepState::Completed,
        CardState::Failed => StepState::Failed,
        CardState::Cancelled => StepState::Cancelled,
        CardState::Running | CardState::Paused => StepState::InProgress,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// The turn and call that first showed it, which is where it stays.
    pub at: usize,
    pub call_id: String,
    pub steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Accepted {
    steps: Vec<Step>,
}

fn shares_a_step(a: &[Step], b: &[Step]) -> bool {
    a.iter().any(|x| b.iter().any(|y| x.title == y.title))
}

/// The plans of a conversation, oldest first. A revision keeps a step of the plan before.
pub fn plans(turns: &[Turn]) -> Vec<Plan> {
    let mut plans: Vec<Plan> = Vec::new();
    for (at, turn) in turns.iter().enumerate() {
        let Turn::Results(results) = turn else {
            continue;
        };
        for result in results.iter().filter(|r| r.ok && r.name == PLAN) {
            let Ok(accepted) = serde_json::from_str::<Accepted>(&result.content) else {
                continue;
            };
            match plans.last_mut() {
                Some(plan) if shares_a_step(&plan.steps, &accepted.steps) => {
                    plan.steps = accepted.steps;
                }
                _ => plans.push(Plan {
                    at: at.saturating_sub(1),
                    call_id: result.call_id.clone(),
                    steps: accepted.steps,
                }),
            }
        }
    }
    plans
}

/// Whether a result shows that something was really done.
fn proves(name: &str, ok: bool, content: &str) -> bool {
    if !ok || converses(name) {
        return false;
    }
    let seen: Value = serde_json::from_str(content).unwrap_or_default();
    match seen["state"].as_str() {
        Some("completed") => true,
        // Work that was only started, or ended badly, proves nothing.
        Some("failed" | "cancelled" | "interrupted") => false,
        _ => !STARTS.contains(&name),
    }
}

/// Real results since the plan was last written, or since the user last wrote.
pub(crate) fn evidence<'a>(
    turns: &'a [Turn],
    batch: impl Iterator<Item = (&'a str, bool, &'a str)>,
) -> usize {
    let mut all: Vec<(&str, bool, &str)> = Vec::new();
    for turn in turns {
        match turn {
            Turn::User { .. } => all.clear(),
            Turn::Results(results) => all.extend(
                results
                    .iter()
                    .map(|r| (r.name.as_str(), r.ok, r.content.as_str())),
            ),
            _ => {}
        }
    }
    all.extend(batch);
    let since = all
        .iter()
        .rposition(|(name, ok, _)| *ok && *name == PLAN)
        .map_or(0, |at| at + 1);
    all[since..]
        .iter()
        .filter(|(name, ok, content)| proves(name, *ok, content))
        .count()
}

fn target(value: &Value, run: u64) -> Option<Target> {
    match value {
        Value::Number(id) => id.as_i64().map(Target::Download),
        Value::String(id) => match id.parse() {
            Ok(id) => Some(Target::Download(id)),
            Err(_) => Some(Target::Operation {
                id: id.clone(),
                run,
            }),
        },
        _ => None,
    }
}

/// Checks a new version of a plan against `previous` and against what really happened.
pub(crate) fn accept(
    arguments: &Value,
    previous: &[Step],
    mut evidence: usize,
    run: u64,
    work: impl Fn(&Target) -> Option<CardState>,
) -> Result<Vec<Step>, String> {
    let wanted = arguments["steps"]
        .as_array()
        .filter(|s| (2..=STEPS_MAX).contains(&s.len()))
        .ok_or("a plan has 2 to 12 steps; do a single action without one")?;
    let mut steps = Vec::new();
    for wanted in wanted {
        let title: String = wanted["title"]
            .as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or("every step needs a title")?
            .chars()
            .take(TITLE_CHARS)
            .collect();
        let status = match &wanted["status"] {
            Value::Null => StepState::Pending,
            status => serde_json::from_value(status.clone())
                .map_err(|_| "unknown step status".to_string())?,
        };
        steps.push(Step {
            title,
            status,
            target: target(&wanted["id"], run),
        });
    }
    let previous = if shares_a_step(previous, &steps) {
        previous
    } else {
        &[]
    };
    for step in &mut steps {
        let before = previous.iter().find(|p| p.title == step.title);
        if step.target.is_none() {
            step.target = before.and_then(|p| p.target.clone());
        }
        if before.is_some_and(|p| p.status == StepState::Completed) {
            step.status = StepState::Completed;
        } else if let Some(state) = step.target.as_ref().and_then(&work) {
            if step.status != StepState::Skipped {
                step.status = from_work(state);
            }
        } else if step.status == StepState::Completed {
            if step.target.is_none() && evidence > 0 {
                evidence -= 1;
            } else {
                step.status = StepState::InProgress;
            }
        }
    }
    // What was done stays in the plan even when a revision leaves it out.
    let done: Vec<Step> = previous
        .iter()
        .filter(|p| p.status == StepState::Completed)
        .filter(|p| !steps.iter().any(|s| s.title == p.title))
        .cloned()
        .collect();
    steps.splice(0..0, done);
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn steps_are_done_only_with_proof_and_stay_done() {
        let plan = json!({"steps": [
            {"title": "a", "status": "completed"},
            {"title": "b", "status": "completed"},
        ]});
        let first = accept(&plan, &[], 1, 1, |_| None).unwrap();
        assert_eq!(first[0].status, StepState::Completed);
        assert_eq!(first[1].status, StepState::InProgress);
        let revised = json!({"steps": [{"title": "b"}, {"title": "c", "id": "convert-1"}]});
        let second = accept(&revised, &first, 0, 1, |_| Some(CardState::Failed)).unwrap();
        assert_eq!(second[0].title, "a");
        assert_eq!(second[2].status, StepState::Failed);
    }
}
