//! Work the assistant started, watched until it ends so the conversation that asked for
//! it can be told. Held in memory: it lasts as long as the application does.

use crate::{
    chat::{Target, ToolCall, ToolResult, Turn},
    history::{CardState, Conversation, Happening},
    tools::{Status, Toolbox},
};
use serde_json::Value;

/// Calls after which something is under way.
pub(crate) const STARTS: [&str; 5] = [
    "start_download",
    "retry_download",
    "convert_media",
    "compress_media",
    "trim_media",
];
const PLAN_CHARS: usize = 500;

#[derive(Debug)]
struct Watched {
    conversation: u64,
    target: Target,
    /// What the model said it still has to do once this is done.
    then: Option<String>,
}

#[derive(Debug, Default)]
pub struct Follower {
    watched: Vec<Watched>,
}

impl Follower {
    /// Takes in the results of one turn: new work to watch, and endings the model has
    /// already been told about or brought about itself.
    pub fn observe(
        &mut self,
        conversation: u64,
        calls: &[ToolCall],
        results: &[ToolResult],
        run: u64,
    ) {
        for result in results.iter().filter(|r| r.ok) {
            if STARTS.contains(&result.name.as_str()) {
                let Some(target) = result.target.clone() else {
                    continue;
                };
                let then = calls
                    .iter()
                    .find(|c| c.id == result.call_id)
                    .and_then(|c| c.arguments["then"].as_str())
                    .map(|then| then.trim().chars().take(PLAN_CHARS).collect::<String>())
                    .filter(|then| !then.is_empty());
                self.watched.retain(|w| w.target != target);
                self.watched.push(Watched {
                    conversation,
                    target,
                    then,
                });
                continue;
            }
            let seen: Value = serde_json::from_str(&result.content).unwrap_or_default();
            let target = match &seen["id"] {
                Value::Number(id) => id.as_i64().map(Target::Download),
                Value::String(id) => Some(Target::Operation {
                    id: id.clone(),
                    run,
                }),
                _ => None,
            };
            let ended = matches!(
                seen["state"].as_str(),
                Some("completed" | "failed" | "cancelled" | "interrupted")
            );
            if ended || result.name.starts_with("cancel_") {
                self.watched.retain(|w| Some(&w.target) != target.as_ref());
            }
        }
    }

    /// The user stopped the reply: nothing carries on by itself, failures are still told.
    pub fn stopped(&mut self, conversation: u64) {
        for watched in &mut self.watched {
            if watched.conversation == conversation {
                watched.then = None;
            }
        }
    }

    pub fn forget(&mut self, conversation: u64) {
        self.watched.retain(|w| w.conversation != conversation);
    }

    /// Messages were removed: work only they started is no longer followed.
    pub fn rewound(&mut self, conversation: &Conversation) {
        self.watched.retain(|w| {
            w.conversation != conversation.id
                || conversation.turns.iter().any(|turn| {
                    matches!(turn, Turn::Results(results)
                        if results.iter().any(|r| r.target.as_ref() == Some(&w.target)))
                })
        });
    }

    pub fn is_empty(&self) -> bool {
        self.watched.is_empty()
    }

    /// What has ended and is worth a word, by conversation. A success nothing was waiting
    /// for is dropped in silence. Conversations not `ready` are left for later.
    pub fn settle(
        &mut self,
        toolbox: &Toolbox,
        ready: impl Fn(u64) -> bool,
    ) -> Vec<(u64, Vec<Happening>)> {
        let mut told: Vec<(u64, Vec<Happening>)> = Vec::new();
        self.watched.retain(|watched| {
            if !ready(watched.conversation) {
                return true;
            }
            let (title, state, details) = match toolbox.status(&watched.target) {
                Status::Busy => return true,
                Status::Gone => return false,
                Status::Ended {
                    title,
                    state,
                    details,
                } => (title, state, details),
            };
            if state == CardState::Done && watched.then.is_none() {
                return false;
            }
            let happening = Happening {
                title,
                state,
                then: watched.then.clone().filter(|_| state == CardState::Done),
                details: details.to_string(),
            };
            match told.iter_mut().find(|(id, _)| *id == watched.conversation) {
                Some((_, list)) => list.push(happening),
                None => told.push((watched.conversation, vec![happening])),
            }
            false
        });
        told
    }
}
