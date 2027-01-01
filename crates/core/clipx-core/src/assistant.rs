//! Clippy's settings. Credentials are never part of them: they live in the operating
//! system's credential store, under [`ClippySettings::credential_account`].

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AiProvider {
    #[serde(rename = "openai")]
    OpenAi,
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "gemini")]
    Gemini,
    #[serde(rename = "ollama")]
    Ollama,
    #[serde(rename = "openai-compatible")]
    OpenAiCompatible,
}

impl AiProvider {
    pub const ALL: [Self; 5] = [
        Self::OpenAi,
        Self::Anthropic,
        Self::Gemini,
        Self::Ollama,
        Self::OpenAiCompatible,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
            Self::Ollama => "ollama",
            Self::OpenAiCompatible => "openai-compatible",
        }
    }

    /// The product name, the same in every language except for the generic one.
    pub fn name(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::Anthropic => "Anthropic",
            Self::Gemini => "Google Gemini",
            Self::Ollama => "Ollama",
            Self::OpenAiCompatible => "OpenAI-compatible",
        }
    }

    /// Whether the address can be changed. The hosted services have a fixed one, so their
    /// keys can never be sent anywhere else.
    pub fn has_base_url(self) -> bool {
        matches!(self, Self::Ollama | Self::OpenAiCompatible)
    }

    pub fn uses_api_key(self) -> bool {
        self != Self::Ollama
    }

    /// Compatible servers, often local ones, may not authenticate at all.
    pub fn requires_api_key(self) -> bool {
        matches!(self, Self::OpenAi | Self::Anthropic | Self::Gemini)
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Anthropic => "https://api.anthropic.com/v1",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Self::Ollama => "http://localhost:11434",
            Self::OpenAiCompatible => "",
        }
    }
}

/// What is remembered for each provider, so switching back and forth loses nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderPrefs {
    pub model: String,
    /// Empty for the provider's usual address.
    pub base_url: String,
}

/// How Clippy's separate window was left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClippyWindow {
    pub width: f32,
    pub height: f32,
    /// The conversation list is put away.
    pub collapsed: bool,
}

impl Default for ClippyWindow {
    fn default() -> Self {
        Self {
            width: 1040.,
            height: 720.,
            collapsed: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClippySettings {
    pub enabled: bool,
    /// Opening Clippy goes straight to its own window.
    pub separate_window: bool,
    pub provider: Option<AiProvider>,
    /// `None` leaves the choice to the provider.
    pub temperature: Option<f32>,
    pub max_output_tokens: Option<u32>,
    pub system_instructions: String,
    /// Ask before an operation that changes data or files.
    pub confirm_actions: bool,
    pub providers: BTreeMap<AiProvider, ProviderPrefs>,
}

impl Default for ClippySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            separate_window: false,
            provider: None,
            temperature: None,
            max_output_tokens: None,
            system_instructions: String::new(),
            confirm_actions: true,
            providers: BTreeMap::new(),
        }
    }
}

impl ClippySettings {
    pub fn prefs(&self, provider: AiProvider) -> ProviderPrefs {
        self.providers.get(&provider).cloned().unwrap_or_default()
    }

    pub fn prefs_mut(&mut self, provider: AiProvider) -> &mut ProviderPrefs {
        self.providers.entry(provider).or_default()
    }

    /// The model of the selected provider, empty when there is none.
    pub fn model(&self) -> String {
        self.provider
            .map(|p| self.prefs(p).model)
            .unwrap_or_default()
    }

    /// The address requests go to.
    pub fn base_url(&self, provider: AiProvider) -> String {
        let custom = self.prefs(provider).base_url;
        let custom = custom.trim().trim_end_matches('/');
        if provider.has_base_url() && !custom.is_empty() {
            custom.to_string()
        } else {
            provider.default_base_url().to_string()
        }
    }

    /// Enough is chosen to talk to a provider.
    pub fn is_configured(&self) -> bool {
        self.provider
            .is_some_and(|p| !self.prefs(p).model.trim().is_empty() && !self.base_url(p).is_empty())
    }

    /// The name a provider's key is stored under. A key for a custom server is tied to its
    /// address, so changing the address never sends it to another one.
    pub fn credential_account(&self, provider: AiProvider) -> String {
        if provider.has_base_url() {
            format!("ai:{}:{}", provider.id(), self.base_url(provider))
        } else {
            format!("ai:{}", provider.id())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_custom_key_is_tied_to_its_address() {
        let mut settings = ClippySettings::default();
        let provider = AiProvider::OpenAiCompatible;
        settings.prefs_mut(provider).base_url = "https://one.example/v1/".into();
        let first = settings.credential_account(provider);
        assert_eq!(first, "ai:openai-compatible:https://one.example/v1");
        settings.prefs_mut(provider).base_url = "https://two.example/v1".into();
        assert_ne!(settings.credential_account(provider), first);
    }

    #[test]
    fn hosted_providers_ignore_a_custom_address() {
        let mut settings = ClippySettings::default();
        settings.prefs_mut(AiProvider::OpenAi).base_url = "https://elsewhere.example".into();
        assert_eq!(
            settings.base_url(AiProvider::OpenAi),
            "https://api.openai.com/v1"
        );
    }

    #[test]
    fn a_provider_without_a_model_is_not_configured() {
        let mut settings = ClippySettings::default();
        assert!(!settings.is_configured());
        settings.provider = Some(AiProvider::Ollama);
        assert!(!settings.is_configured());
        settings.prefs_mut(AiProvider::Ollama).model = "llama3".into();
        assert!(settings.is_configured());
    }
}
