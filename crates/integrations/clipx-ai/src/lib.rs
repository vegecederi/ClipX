//! The AI providers behind Clippy. No interface and no storage: a caller gives an address
//! and a key, and gets models or an [`Error`] back. Every call blocks.

pub mod agent;
pub mod chat;
pub mod commands;
pub mod follow;
pub mod history;
mod http;
pub mod plan;
mod providers;
mod stream;
pub mod title;
pub mod tools;

pub use clipx_core::assistant::AiProvider;
use serde::{Deserialize, Serialize};
use std::{fmt, sync::atomic::AtomicBool};

/// An API key. It cannot be printed by accident.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    /// `None` when there is nothing to send.
    pub fn new(value: impl AsRef<str>) -> Option<Self> {
        let value = value.as_ref().trim();
        (!value.is_empty()).then(|| Self(value.to_string()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// What went wrong, without anything the server or the request said: neither can then
/// carry a key into a log or onto the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Error {
    /// The user stopped the reply.
    Cancelled,
    /// The conversation no longer fits in the model's context window.
    ContextTooLong,
    /// The model cannot call tools.
    ToolsUnsupported,
    MissingKey,
    InvalidKey,
    InvalidUrl,
    /// A key would have crossed the network unencrypted.
    InsecureUrl,
    InvalidModel,
    Unreachable,
    Timeout,
    Unauthorized,
    Forbidden,
    ModelNotFound,
    /// The address answered, but not as this provider's API.
    NotFound,
    RateLimited {
        retry_after: Option<u64>,
    },
    Server(u16),
    Rejected(u16),
    BadResponse,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("stopped"),
            Self::ContextTooLong => f.write_str("the conversation is too long for this model"),
            Self::ToolsUnsupported => f.write_str("the model cannot use tools"),
            Self::MissingKey => f.write_str("an API key is required"),
            Self::InvalidKey => f.write_str("the API key has invalid characters"),
            Self::InvalidUrl => f.write_str("the base URL is not valid"),
            Self::InsecureUrl => f.write_str("a key is only sent over HTTPS or to this computer"),
            Self::InvalidModel => f.write_str("the model identifier is not valid"),
            Self::Unreachable => f.write_str("the server could not be reached"),
            Self::Timeout => f.write_str("the server did not answer in time"),
            Self::Unauthorized => f.write_str("the API key was not accepted"),
            Self::Forbidden => f.write_str("access was denied"),
            Self::ModelNotFound => f.write_str("the model is not available"),
            Self::NotFound => f.write_str("the API was not found at this address"),
            Self::RateLimited { .. } => f.write_str("the rate limit was reached"),
            Self::Server(status) => write!(f, "the server failed ({status})"),
            Self::Rejected(status) => write!(f, "the request was rejected ({status})"),
            Self::BadResponse => f.write_str("the server's answer was not understood"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    /// The most tokens one reply may have, when the provider says.
    pub max_output_tokens: Option<u32>,
    /// The most tokens a request may hold, when the provider says.
    pub context_window: Option<u32>,
    /// The highest temperature, when the provider says.
    pub max_temperature: Option<f32>,
    /// Whether the provider, or the model's family, is known to chat and call tools.
    pub verified: bool,
}

impl ModelInfo {
    fn named(id: impl Into<String>) -> Self {
        let id = id.into();
        Self {
            name: id.clone(),
            id,
            max_output_tokens: None,
            context_window: None,
            max_temperature: None,
            verified: false,
        }
    }
}

/// Whether a model's name alone says it can chat and call tools.
pub fn verified_by_name(provider: AiProvider, model: &str) -> bool {
    let model = model.trim();
    match provider {
        AiProvider::OpenAi => providers::openai_chat_model(model),
        AiProvider::Anthropic => model.starts_with("claude-"),
        AiProvider::Gemini => {
            model.trim_start_matches("models/").starts_with("gemini-")
                && !providers::other_modality(model)
        }
        AiProvider::Ollama | AiProvider::OpenAiCompatible => false,
    }
}

/// The highest temperature a model accepts, or `None` when it takes no temperature.
pub fn max_temperature(provider: AiProvider, model: &str) -> Option<f32> {
    let model = model.trim();
    match provider {
        // Claude 4.7 and every later model reject it, so only the earlier ones are listed.
        AiProvider::Anthropic => [
            "claude-3",
            "claude-opus-4-0",
            "claude-opus-4-1",
            "claude-opus-4-2025",
            "claude-opus-4-5",
            "claude-opus-4-6",
            "claude-sonnet-4",
            "claude-haiku-4",
        ]
        .iter()
        .any(|prefix| model.starts_with(prefix))
        .then_some(1.),
        // Reasoning models only take their default.
        AiProvider::OpenAi => (!["o1", "o3", "o4", "gpt-5"]
            .iter()
            .any(|prefix| model.starts_with(prefix)))
        .then_some(2.),
        AiProvider::Gemini | AiProvider::Ollama | AiProvider::OpenAiCompatible => Some(2.),
    }
}

/// A configured connection to one provider.
pub trait Provider: Send {
    /// The models that can hold a conversation and call tools, plus those of which the
    /// provider says nothing.
    fn models(&self) -> Result<Vec<ModelInfo>, Error>;

    /// Verifies the address, the key and that the model is there, without generating
    /// anything.
    fn check(&self, model: &str) -> Result<ModelInfo, Error>;

    /// Streams one reply. `on_text` receives the words as they arrive, and setting
    /// `cancel` ends the request with [`Error::Cancelled`].
    fn chat(
        &self,
        request: &chat::Request<'_>,
        on_text: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<chat::Reply, Error>;
}

/// Validates the address and the key before anything is sent.
pub fn connect(
    provider: AiProvider,
    base_url: &str,
    key: Option<Secret>,
) -> Result<Box<dyn Provider>, Error> {
    if provider.requires_api_key() && key.is_none() {
        return Err(Error::MissingKey);
    }
    // A hosted service is only ever reached at its own address.
    let base_url = if provider.has_base_url() {
        base_url
    } else {
        provider.default_base_url()
    };
    let key = key.filter(|_| provider.uses_api_key());
    let client = http::Client::new(base_url, key.is_some())?;
    providers::build(provider, client, key)
}

#[cfg(test)]
mod engine_tests;
#[cfg(test)]
mod tests;
