//! What a conversation is made of, the same for every provider and on disk.

use crate::{AiProvider, Error};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A tool the model asked to run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// An object when the model wrote valid JSON, otherwise its text.
    pub arguments: Value,
}

/// What a card in the conversation can follow live.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Target {
    Download(i64),
    /// Media operation ids start over with the application, so `run` tells them apart.
    Operation {
        id: String,
        run: u64,
    },
}

impl Target {
    pub fn key(&self) -> String {
        match self {
            Self::Download(id) => format!("d{id}"),
            Self::Operation { id, run } => format!("o{run}-{id}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolResult {
    pub call_id: String,
    pub name: String,
    /// The JSON given back to the model.
    pub content: String,
    pub ok: bool,
    #[serde(default)]
    pub target: Option<Target>,
}

/// Why a reply ended early.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Notice {
    Stopped,
    MaxTokens,
    Refused,
    ToolLimit,
    Failed(Error),
}

/// A provider's own form of a reply. It is sent back untouched to that provider, which
/// expects its reasoning blocks and signatures exactly as it wrote them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Raw {
    pub provider: AiProvider,
    pub content: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Turn {
    User {
        text: String,
        /// Full paths of the files the user picked.
        #[serde(default)]
        attachments: Vec<String>,
    },
    Assistant {
        text: String,
        #[serde(default)]
        calls: Vec<ToolCall>,
        #[serde(default)]
        raw: Option<Raw>,
        #[serde(default)]
        notice: Option<Notice>,
    },
    /// The answers to the calls of the turn before.
    Results(Vec<ToolResult>),
    /// Something ClipX has to tell, which a model reads as a message.
    Event(Vec<crate::history::Happening>),
}

impl Turn {
    /// The text a model reads for a user turn.
    pub(crate) fn prompt(text: &str, attachments: &[String]) -> String {
        if attachments.is_empty() {
            return text.to_string();
        }
        let files = attachments.join("\n");
        format!("{text}\n\nFiles attached by the user:\n{files}")
            .trim()
            .to_string()
    }
}

#[derive(Clone, Debug)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// JSON Schema of the arguments.
    pub parameters: Value,
}

pub struct Request<'a> {
    pub model: &'a str,
    pub system: &'a str,
    pub history: &'a [Turn],
    pub tools: &'a [ToolSpec],
    pub temperature: Option<f32>,
    pub max_output_tokens: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    End,
    MaxTokens,
    Refused,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<ToolCall>,
    pub raw: Value,
    pub stop: Stop,
    /// Tokens of the request and the reply together, when the provider counts them.
    pub usage: Option<u32>,
}

/// What is known about a reply that failed, safe to show and copy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FailureDetail {
    /// The HTTP status, when the server answered with one.
    pub status: Option<u16>,
    pub message: String,
    pub provider: String,
    pub model: String,
}
