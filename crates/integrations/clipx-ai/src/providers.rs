//! Model discovery, connection checks and chat, one implementation per API.
//!
//! - OpenAI and compatible servers: `GET /models`, `GET /models/{id}`
//! - Anthropic: `GET /v1/models`, `GET /v1/models/{id}`
//! - Google Gemini: `GET /v1beta/models`, `GET /v1beta/models/{id}`
//! - Ollama: `GET /api/tags`

use crate::{AiProvider, Error, ModelInfo, Provider, Secret, chat, http::Client, stream};
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;

/// A provider that keeps answering with another page is not followed forever.
const MAX_PAGES: usize = 20;

pub(crate) fn build(
    provider: AiProvider,
    client: Client,
    key: Option<Secret>,
) -> Result<Box<dyn Provider>, Error> {
    // A line break in a key would add headers to the request.
    if key
        .as_ref()
        .is_some_and(|k| !k.expose().chars().all(|c| c.is_ascii_graphic()))
    {
        return Err(Error::InvalidKey);
    }
    let bearer = key.as_ref().map(|k| format!("Bearer {}", k.expose()));
    let key = key.map(|k| k.expose().to_string()).unwrap_or_default();
    Ok(match provider {
        AiProvider::OpenAi => Box::new(OpenAi {
            client,
            bearer,
            official: true,
        }),
        AiProvider::OpenAiCompatible => Box::new(OpenAi {
            client,
            bearer,
            official: false,
        }),
        AiProvider::Anthropic => Box::new(Anthropic { client, key }),
        AiProvider::Gemini => Box::new(Gemini { client, key }),
        AiProvider::Ollama => Box::new(Ollama { client }),
    })
}

fn valid_model(model: &str) -> Result<&str, Error> {
    let model = model.trim();
    let valid = !model.is_empty()
        && model.len() <= 200
        && model != "."
        && model != ".."
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.:/@+".contains(c));
    if valid {
        Ok(model)
    } else {
        Err(Error::InvalidModel)
    }
}

/// On a request for one model, "not found" means the model.
fn model_error(error: Error) -> Error {
    match error {
        Error::NotFound => Error::ModelNotFound,
        other => other,
    }
}

fn list<'a>(value: &'a Value, field: &str) -> Result<&'a Vec<Value>, Error> {
    value[field].as_array().ok_or(Error::BadResponse)
}

fn sorted(mut models: Vec<ModelInfo>) -> Vec<ModelInfo> {
    models.sort_by(|a, b| a.id.cmp(&b.id));
    models.dedup_by(|a, b| a.id == b.id);
    models
}

struct OpenAi {
    client: Client,
    bearer: Option<String>,
    official: bool,
}

impl OpenAi {
    fn headers(&self) -> Vec<(&str, &str)> {
        self.bearer
            .as_deref()
            .map(|b| ("Authorization", b))
            .into_iter()
            .collect()
    }
}

/// Words in the name of models made for something other than chatting.
pub(crate) fn other_modality(id: &str) -> bool {
    [
        "embed",
        "whisper",
        "tts",
        "dall-e",
        "moderation",
        "audio",
        "realtime",
        "transcribe",
        "image",
        "imagen",
        "sora",
        "veo",
        "lyria",
        "rerank",
        "-live",
        "robotics",
        "computer-use",
        "aqa",
        "speech",
    ]
    .iter()
    .any(|other| id.contains(other))
}

/// OpenAI says nothing about what its models do, so only the chat families are listed.
pub(crate) fn openai_chat_model(id: &str) -> bool {
    let id = id.strip_prefix("ft:").unwrap_or(id);
    ["gpt-", "o1", "o3", "o4", "chat-latest"]
        .iter()
        .any(|family| id.starts_with(family))
        && !other_modality(id)
        && !id.contains("instruct")
        && !id.contains("search")
}

/// The window a compatible server reports, under the names in use.
fn context_window(model: &Value) -> Option<u32> {
    ["context_length", "context_window", "max_model_len"]
        .iter()
        .find_map(|field| model[*field].as_u64())
        .and_then(|n| n.try_into().ok())
}

/// What a compatible server says about a model: `None` when it cannot be used here,
/// otherwise whether its abilities were confirmed.
fn compatible_model(model: &Value) -> Option<bool> {
    let id = model["id"].as_str()?;
    let has = |list: &Value, wanted: &str| list.as_array().map(|l| l.iter().any(|v| v == wanted));
    if has(&model["architecture"]["output_modalities"], "text") == Some(false)
        || matches!(model["type"].as_str(), Some("embedding" | "embeddings"))
    {
        return None;
    }
    let tools = has(&model["supported_parameters"], "tools")
        .or_else(|| has(&model["capabilities"], "tool_use"))
        .or_else(|| has(&model["capabilities"], "tools"));
    match tools {
        Some(tools) => tools.then_some(true),
        None => (!other_modality(id)).then_some(false),
    }
}

impl Provider for OpenAi {
    fn models(&self) -> Result<Vec<ModelInfo>, Error> {
        let answer = self.client.get(&["models"], &[], &self.headers())?;
        Ok(sorted(
            list(&answer, "data")?
                .iter()
                .filter_map(|m| {
                    let id = m["id"].as_str()?;
                    let verified = if self.official {
                        openai_chat_model(id).then_some(true)?
                    } else {
                        compatible_model(m)?
                    };
                    Some(ModelInfo {
                        verified,
                        context_window: context_window(m),
                        ..ModelInfo::named(id)
                    })
                })
                .collect(),
        ))
    }

    fn check(&self, model: &str) -> Result<ModelInfo, Error> {
        let model = valid_model(model)?;
        if self.official {
            self.client
                .get(&["models", model], &[], &self.headers())
                .map_err(model_error)?;
            return Ok(ModelInfo {
                verified: openai_chat_model(model),
                ..ModelInfo::named(model)
            });
        }
        // Compatible servers do not all answer for a single model.
        let answer = self.client.get(&["models"], &[], &self.headers())?;
        let found = list(&answer, "data")?
            .iter()
            .find(|m| m["id"] == model)
            .ok_or(Error::ModelNotFound)?;
        Ok(ModelInfo {
            verified: compatible_model(found) == Some(true),
            context_window: context_window(found),
            ..ModelInfo::named(model)
        })
    }

    fn chat(
        &self,
        request: &chat::Request<'_>,
        on_text: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<chat::Reply, Error> {
        valid_model(request.model)?;
        if self.official {
            stream::responses(&self.client, &self.headers(), request, on_text, cancel)
        } else {
            stream::completions(&self.client, &self.headers(), request, on_text, cancel)
        }
    }
}

struct Anthropic {
    client: Client,
    key: String,
}

impl Anthropic {
    fn headers(&self) -> [(&str, &str); 2] {
        [
            ("x-api-key", &self.key),
            ("anthropic-version", "2023-06-01"),
        ]
    }

    fn model(value: &Value) -> Option<ModelInfo> {
        let id = value["id"].as_str()?;
        Some(ModelInfo {
            id: id.into(),
            name: value["display_name"].as_str().unwrap_or(id).into(),
            max_output_tokens: value["max_tokens"].as_u64().and_then(|n| n.try_into().ok()),
            context_window: value["max_input_tokens"]
                .as_u64()
                .and_then(|n| n.try_into().ok()),
            max_temperature: None,
            verified: true,
        })
    }
}

impl Provider for Anthropic {
    fn models(&self) -> Result<Vec<ModelInfo>, Error> {
        let mut models = Vec::new();
        let mut after = String::new();
        for _ in 0..MAX_PAGES {
            let mut query = vec![("limit", "1000")];
            if !after.is_empty() {
                query.push(("after_id", &after));
            }
            let answer = self.client.get(&["models"], &query, &self.headers())?;
            models.extend(list(&answer, "data")?.iter().filter_map(Self::model));
            match answer["last_id"].as_str() {
                Some(last) if answer["has_more"] == true => after = last.into(),
                _ => break,
            }
        }
        // Already newest first.
        Ok(models)
    }

    fn check(&self, model: &str) -> Result<ModelInfo, Error> {
        let model = valid_model(model)?;
        let answer = self
            .client
            .get(&["models", model], &[], &self.headers())
            .map_err(model_error)?;
        Self::model(&answer).ok_or(Error::BadResponse)
    }

    fn chat(
        &self,
        request: &chat::Request<'_>,
        on_text: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<chat::Reply, Error> {
        valid_model(request.model)?;
        stream::anthropic(&self.client, &self.headers(), request, on_text, cancel)
    }
}

struct Gemini {
    client: Client,
    key: String,
}

impl Gemini {
    // In a header rather than the query string, which servers and proxies log.
    fn headers(&self) -> [(&str, &str); 1] {
        [("x-goog-api-key", &self.key)]
    }

    /// Google rejects a bad key with 400, and none of these requests has a body.
    fn get(&self, segments: &[&str], query: &[(&str, &str)]) -> Result<Value, Error> {
        self.client
            .get(segments, query, &self.headers())
            .map_err(|e| match e {
                Error::Rejected(400) => Error::Unauthorized,
                other => other,
            })
    }

    fn model(value: &Value) -> Option<ModelInfo> {
        let id = value["name"].as_str()?.trim_start_matches("models/");
        let generates = value["supportedGenerationMethods"]
            .as_array()?
            .iter()
            .any(|m| m == "generateContent");
        generates.then(|| ModelInfo {
            id: id.into(),
            name: value["displayName"].as_str().unwrap_or(id).into(),
            max_output_tokens: value["outputTokenLimit"]
                .as_u64()
                .and_then(|n| n.try_into().ok()),
            context_window: value["inputTokenLimit"]
                .as_u64()
                .and_then(|n| n.try_into().ok()),
            max_temperature: value["maxTemperature"].as_f64().map(|n| n as f32),
            verified: crate::verified_by_name(AiProvider::Gemini, id),
        })
    }
}

impl Provider for Gemini {
    fn models(&self) -> Result<Vec<ModelInfo>, Error> {
        let mut models = Vec::new();
        let mut page = String::new();
        for _ in 0..MAX_PAGES {
            let mut query = vec![("pageSize", "1000")];
            if !page.is_empty() {
                query.push(("pageToken", &page));
            }
            let answer = self.get(&["models"], &query)?;
            models.extend(
                list(&answer, "models")?
                    .iter()
                    .filter_map(Self::model)
                    .filter(|m| !other_modality(&m.id)),
            );
            match answer["nextPageToken"].as_str() {
                Some(next) if !next.is_empty() => page = next.into(),
                _ => break,
            }
        }
        Ok(sorted(models))
    }

    fn check(&self, model: &str) -> Result<ModelInfo, Error> {
        let model = valid_model(model)?.trim_start_matches("models/");
        let answer = self.get(&["models", model], &[]).map_err(model_error)?;
        Self::model(&answer).ok_or(Error::ModelNotFound)
    }

    fn chat(
        &self,
        request: &chat::Request<'_>,
        on_text: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<chat::Reply, Error> {
        valid_model(request.model)?;
        stream::gemini(&self.client, &self.headers(), request, on_text, cancel)
    }
}

struct Ollama {
    client: Client,
}

impl Ollama {
    fn tags(&self) -> Result<Vec<Value>, Error> {
        let answer = self.client.get(&["api", "tags"], &[], &[])?;
        Ok(list(&answer, "models")?.clone())
    }

    /// `None` when the model cannot be used here, otherwise whether that was confirmed.
    /// Older servers list no capabilities at all.
    fn usable(&self, tag: &Value) -> Option<bool> {
        let name = tag["name"].as_str()?;
        let capabilities = match tag["capabilities"].as_array() {
            Some(list) => Some(list.clone()),
            None => self
                .client
                .post(&["api", "show"], &json!({ "model": name }), &[])
                .ok()
                .and_then(|shown| shown["capabilities"].as_array().cloned()),
        };
        match capabilities {
            Some(c) => (c.iter().any(|c| c == "completion") && c.iter().any(|c| c == "tools"))
                .then_some(true),
            None => (!other_modality(name)).then_some(false),
        }
    }
}

impl Provider for Ollama {
    fn models(&self) -> Result<Vec<ModelInfo>, Error> {
        Ok(sorted(
            self.tags()?
                .iter()
                .filter_map(|tag| {
                    Some(ModelInfo {
                        verified: self.usable(tag)?,
                        ..ModelInfo::named(tag["name"].as_str()?)
                    })
                })
                .collect(),
        ))
    }

    fn check(&self, model: &str) -> Result<ModelInfo, Error> {
        let model = valid_model(model)?;
        let latest = format!("{model}:latest");
        let tags = self.tags()?;
        let tag = tags
            .iter()
            .find(|t| t["name"] == model || t["name"] == latest.as_str())
            .ok_or(Error::ModelNotFound)?;
        Ok(ModelInfo {
            verified: self.usable(tag) == Some(true),
            ..ModelInfo::named(tag["name"].as_str().unwrap_or(model))
        })
    }

    fn chat(
        &self,
        request: &chat::Request<'_>,
        on_text: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<chat::Reply, Error> {
        valid_model(request.model)?;
        stream::ollama(&self.client, request, on_text, cancel)
    }
}
