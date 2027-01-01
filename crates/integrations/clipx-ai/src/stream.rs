//! One streamed reply from each API, turned into a [`Reply`].
//!
//! - OpenAI: `POST /responses`, which its recent models require for tools
//! - Compatible servers: `POST /chat/completions`
//! - Anthropic: `POST /v1/messages`
//! - Google Gemini: `POST /v1beta/models/{id}:streamGenerateContent`
//! - Ollama: `POST /api/chat`

use crate::{
    AiProvider, Error,
    chat::{Reply, Request, Stop, ToolCall, Turn},
    http::{Client, explain},
    max_temperature,
};
use serde_json::{Map, Value, json};
use std::{
    io::BufRead,
    sync::atomic::{AtomicBool, Ordering},
};

/// Calls a data line of the stream handler until it says the reply is over.
fn lines(
    mut reader: impl BufRead,
    cancel: &AtomicBool,
    prefix: &str,
    mut each: impl FnMut(Value) -> Result<bool, Error>,
) -> Result<(), Error> {
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line);
        // Checked after the read too: a stopped reply reports no network failure.
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        if read.map_err(|_| Error::Unreachable)? == 0 {
            // The server closed before saying it was done.
            return Err(Error::BadResponse);
        }
        let text = String::from_utf8_lossy(&line);
        let Some(data) = text.trim().strip_prefix(prefix) else {
            continue;
        };
        let data = data.trim();
        if data.is_empty() {
            continue;
        }
        let value = if data == "[DONE]" {
            Value::Null
        } else {
            serde_json::from_str(data).map_err(|_| Error::BadResponse)?
        };
        if each(value)? {
            return Ok(());
        }
    }
}

fn started(cancel: &AtomicBool) -> Result<(), Error> {
    if cancel.load(Ordering::Relaxed) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

/// An error that arrives inside a stream which started well.
fn mid_stream(error: &Value) -> Error {
    let said = error["message"]
        .as_str()
        .map_or_else(|| error.to_string(), str::to_string);
    crate::http::note(None, crate::http::sanitize(&said, &[]));
    let said = error.to_string().to_ascii_lowercase();
    explain(&said).unwrap_or_else(|| {
        if said.contains("rate_limit") {
            Error::RateLimited { retry_after: None }
        } else if said.contains("overloaded") {
            Error::Server(529)
        } else {
            Error::Server(500)
        }
    })
}

/// Arguments arrive as text; what is not JSON stays text and fails validation.
fn arguments(text: &str) -> Value {
    if text.trim().is_empty() {
        return json!({});
    }
    serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_string()))
}

fn as_text(arguments: &Value) -> String {
    match arguments {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Some APIs only accept objects where a call's arguments go.
fn as_object(arguments: &Value) -> Value {
    if arguments.is_object() {
        arguments.clone()
    } else {
        json!({})
    }
}

fn temperature(provider: AiProvider, request: &Request<'_>) -> Option<f32> {
    let max = max_temperature(provider, request.model)?;
    request.temperature.map(|t| t.clamp(0., max))
}

fn set(body: &mut Value, key: &str, value: Option<impl Into<Value>>) {
    if let Some(value) = value {
        body[key] = value.into();
    }
}

/// Two decimals, so `0.7` is not sent as `0.699999988`.
fn rounded(value: f32) -> f64 {
    (f64::from(value) * 100.).round() / 100.
}

fn without_empty_tools(body: &mut Value, request: &Request<'_>) {
    if request.tools.is_empty()
        && let Some(body) = body.as_object_mut()
    {
        body.remove("tools");
    }
}

fn counted(tokens: u64) -> Option<u32> {
    u32::try_from(tokens).ok().filter(|t| *t > 0)
}

// ---- Anthropic ----

fn anthropic_messages(history: &[Turn]) -> Vec<Value> {
    let mut messages = Vec::new();
    for turn in history {
        match turn {
            Turn::Event(_) => {}
            Turn::User { text, attachments } => messages.push(json!({
                "role": "user",
                "content": [{"type": "text", "text": Turn::prompt(text, attachments)}],
            })),
            Turn::Assistant {
                text, calls, raw, ..
            } => {
                let content = match raw {
                    Some(raw) if raw.provider == AiProvider::Anthropic => raw.content.clone(),
                    _ => {
                        let mut blocks = Vec::new();
                        if !text.is_empty() {
                            blocks.push(json!({"type": "text", "text": text}));
                        }
                        blocks.extend(calls.iter().map(|c| {
                            json!({"type": "tool_use", "id": c.id, "name": c.name, "input": as_object(&c.arguments)})
                        }));
                        Value::Array(blocks)
                    }
                };
                if content.as_array().is_some_and(|c| !c.is_empty()) {
                    messages.push(json!({"role": "assistant", "content": content}));
                }
            }
            Turn::Results(results) => messages.push(json!({
                "role": "user",
                "content": results.iter().map(|r| json!({
                    "type": "tool_result",
                    "tool_use_id": r.call_id,
                    "content": r.content,
                    "is_error": !r.ok,
                })).collect::<Vec<_>>(),
            })),
        }
    }
    messages
}

/// Models that can hand a declined request to another one on the server.
fn has_fallback(model: &str) -> bool {
    [
        "claude-fable-5-",
        "claude-opus-5",
        "claude-sonnet-5-5",
        "claude-sonnet-5-6",
    ]
    .iter()
    .any(|prefix| model.starts_with(prefix))
}

pub(crate) fn anthropic(
    client: &Client,
    headers: &[(&str, &str)],
    request: &Request<'_>,
    on_text: &mut dyn FnMut(&str),
    cancel: &AtomicBool,
) -> Result<Reply, Error> {
    let default = if request.model.starts_with("claude-3") {
        4096
    } else {
        16_000
    };
    let mut body = json!({
        "model": request.model,
        "max_tokens": request.max_output_tokens.unwrap_or(default),
        "system": request.system,
        "messages": anthropic_messages(request.history),
        "tools": request.tools.iter().map(|t| json!({
            "name": t.name, "description": t.description, "input_schema": t.parameters,
        })).collect::<Vec<_>>(),
        "stream": true,
        "cache_control": {"type": "ephemeral"},
    });
    set(
        &mut body,
        "temperature",
        temperature(AiProvider::Anthropic, request).map(rounded),
    );
    let mut headers = headers.to_vec();
    if has_fallback(request.model) {
        headers.push(("anthropic-beta", "server-side-fallback-2026-07-01"));
        body["fallbacks"] = "default".into();
    }
    without_empty_tools(&mut body, request);
    started(cancel)?;
    let reader = client.stream(&["messages"], &[], &body, &headers)?;

    let mut blocks: Vec<Value> = Vec::new();
    let mut partial: Vec<String> = Vec::new();
    let mut stop = None;
    let (mut input, mut output) = (0, None);
    lines(reader, cancel, "data:", |event| {
        let index = event["index"].as_u64().unwrap_or(0) as usize;
        match event["type"].as_str().unwrap_or_default() {
            "message_start" => {
                let usage = &event["message"]["usage"];
                input = [
                    "input_tokens",
                    "cache_creation_input_tokens",
                    "cache_read_input_tokens",
                ]
                .iter()
                .filter_map(|field| usage[*field].as_u64())
                .sum();
            }
            "content_block_start" => {
                if index != blocks.len() {
                    return Err(Error::BadResponse);
                }
                blocks.push(event["content_block"].clone());
                partial.push(String::new());
            }
            "content_block_delta" => {
                let block = blocks.get_mut(index).ok_or(Error::BadResponse)?;
                let delta = &event["delta"];
                let grow = |block: &mut Value, field: &str, more: &str| {
                    let mut value = block[field].as_str().unwrap_or_default().to_string();
                    value.push_str(more);
                    block[field] = value.into();
                };
                match delta["type"].as_str().unwrap_or_default() {
                    "text_delta" => {
                        let text = delta["text"].as_str().unwrap_or_default();
                        grow(block, "text", text);
                        on_text(text);
                    }
                    "thinking_delta" => grow(
                        block,
                        "thinking",
                        delta["thinking"].as_str().unwrap_or_default(),
                    ),
                    "signature_delta" => grow(
                        block,
                        "signature",
                        delta["signature"].as_str().unwrap_or_default(),
                    ),
                    "input_json_delta" => {
                        partial[index].push_str(delta["partial_json"].as_str().unwrap_or_default())
                    }
                    "citations_delta" => {}
                    _ => return Err(Error::BadResponse),
                }
            }
            "message_delta" => {
                output = event["usage"]["output_tokens"].as_u64().or(output);
                if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                    stop = Some(reason.to_string());
                }
            }
            "message_stop" => return Ok(true),
            "error" => return Err(mid_stream(&event["error"])),
            _ => {}
        }
        Ok(false)
    })?;

    let mut text = String::new();
    let mut calls = Vec::new();
    for (block, input) in blocks.iter_mut().zip(&partial) {
        match block["type"].as_str() {
            Some("text") => text.push_str(block["text"].as_str().unwrap_or_default()),
            Some("tool_use") => {
                let call = arguments(input);
                block["input"] = as_object(&call);
                calls.push(ToolCall {
                    id: block["id"].as_str().unwrap_or_default().into(),
                    name: block["name"].as_str().unwrap_or_default().into(),
                    arguments: call,
                });
            }
            _ => {}
        }
    }
    let stop = match stop.as_deref() {
        Some("max_tokens") => Stop::MaxTokens,
        Some("refusal") => Stop::Refused,
        Some("model_context_window_exceeded") => return Err(Error::ContextTooLong),
        _ => Stop::End,
    };
    Ok(Reply {
        text,
        calls,
        raw: Value::Array(blocks),
        stop,
        usage: output.and_then(|out| counted(input + out)),
    })
}

// ---- OpenAI Responses ----

fn responses_input(history: &[Turn]) -> Vec<Value> {
    let mut input = Vec::new();
    for turn in history {
        match turn {
            Turn::Event(_) => {}
            Turn::User { text, attachments } => {
                input.push(json!({"role": "user", "content": Turn::prompt(text, attachments)}))
            }
            Turn::Assistant {
                text, calls, raw, ..
            } => match raw {
                Some(raw) if raw.provider == AiProvider::OpenAi => {
                    input.extend(raw.content.as_array().cloned().unwrap_or_default())
                }
                _ => {
                    if !text.is_empty() {
                        input.push(json!({"role": "assistant", "content": text}));
                    }
                    input.extend(calls.iter().map(|c| {
                        json!({"type": "function_call", "call_id": c.id, "name": c.name, "arguments": as_text(&c.arguments)})
                    }));
                }
            },
            Turn::Results(results) => input.extend(results.iter().map(|r| {
                json!({"type": "function_call_output", "call_id": r.call_id, "output": r.content})
            })),
        }
    }
    input
}

pub(crate) fn responses(
    client: &Client,
    headers: &[(&str, &str)],
    request: &Request<'_>,
    on_text: &mut dyn FnMut(&str),
    cancel: &AtomicBool,
) -> Result<Reply, Error> {
    let mut body = json!({
        "model": request.model,
        "instructions": request.system,
        "input": responses_input(request.history),
        "tools": request.tools.iter().map(|t| json!({
            "type": "function", "name": t.name, "description": t.description,
            "parameters": t.parameters, "strict": false,
        })).collect::<Vec<_>>(),
        "stream": true,
        // Nothing is kept on the server; reasoning travels back with the history.
        "store": false,
    });
    let reasons = max_temperature(AiProvider::OpenAi, request.model).is_none();
    if reasons {
        body["include"] = json!(["reasoning.encrypted_content"]);
    }
    set(&mut body, "max_output_tokens", request.max_output_tokens);
    set(
        &mut body,
        "temperature",
        temperature(AiProvider::OpenAi, request).map(rounded),
    );
    without_empty_tools(&mut body, request);
    started(cancel)?;
    let reader = client.stream(&["responses"], &[], &body, headers)?;

    let mut items: Vec<Value> = Vec::new();
    let mut text = String::new();
    let mut stop = Stop::End;
    let mut usage = None;
    lines(reader, cancel, "data:", |event| {
        match event["type"].as_str().unwrap_or_default() {
            "response.output_text.delta" | "response.refusal.delta" => {
                let delta = event["delta"].as_str().unwrap_or_default();
                text.push_str(delta);
                on_text(delta);
            }
            "response.output_item.done" => items.push(event["item"].clone()),
            "response.completed" => {
                usage = event["response"]["usage"]["total_tokens"].as_u64();
                return Ok(true);
            }
            "response.incomplete" => {
                stop = match event["response"]["incomplete_details"]["reason"].as_str() {
                    Some("content_filter") => Stop::Refused,
                    _ => Stop::MaxTokens,
                };
                return Ok(true);
            }
            "response.failed" => return Err(mid_stream(&event["response"]["error"])),
            "error" => return Err(mid_stream(&event)),
            _ => {}
        }
        Ok(false)
    })?;

    let calls = items
        .iter()
        .filter(|i| i["type"] == "function_call")
        .map(|i| ToolCall {
            id: i["call_id"].as_str().unwrap_or_default().into(),
            name: i["name"].as_str().unwrap_or_default().into(),
            arguments: arguments(i["arguments"].as_str().unwrap_or_default()),
        })
        .collect();
    Ok(Reply {
        text,
        calls,
        raw: Value::Array(items),
        stop,
        usage: usage.and_then(counted),
    })
}

// ---- Chat Completions ----

fn completion_messages(system: &str, history: &[Turn]) -> Vec<Value> {
    let mut messages = vec![json!({"role": "system", "content": system})];
    for turn in history {
        match turn {
            Turn::Event(_) => {}
            Turn::User { text, attachments } => {
                messages.push(json!({"role": "user", "content": Turn::prompt(text, attachments)}))
            }
            Turn::Assistant { text, calls, .. } => {
                if text.is_empty() && calls.is_empty() {
                    continue;
                }
                let mut message = json!({"role": "assistant", "content": text});
                if !calls.is_empty() {
                    message["tool_calls"] = calls
                        .iter()
                        .map(|c| {
                            json!({"id": c.id, "type": "function", "function": {
                                "name": c.name, "arguments": as_text(&c.arguments),
                            }})
                        })
                        .collect();
                }
                messages.push(message);
            }
            Turn::Results(results) => {
                messages.extend(results.iter().map(
                    |r| json!({"role": "tool", "tool_call_id": r.call_id, "content": r.content}),
                ))
            }
        }
    }
    messages
}

fn function_tools(request: &Request<'_>) -> Value {
    request
        .tools
        .iter()
        .map(|t| {
            json!({"type": "function", "function": {
                "name": t.name, "description": t.description, "parameters": t.parameters,
            }})
        })
        .collect()
}

pub(crate) fn completions(
    client: &Client,
    headers: &[(&str, &str)],
    request: &Request<'_>,
    on_text: &mut dyn FnMut(&str),
    cancel: &AtomicBool,
) -> Result<Reply, Error> {
    let mut body = json!({
        "model": request.model,
        "messages": completion_messages(request.system, request.history),
        "tools": function_tools(request),
        "stream": true,
    });
    set(&mut body, "max_tokens", request.max_output_tokens);
    set(
        &mut body,
        "temperature",
        temperature(AiProvider::OpenAiCompatible, request).map(rounded),
    );
    without_empty_tools(&mut body, request);
    started(cancel)?;
    let reader = client.stream(&["chat", "completions"], &[], &body, headers)?;

    let mut text = String::new();
    // id, name, arguments
    let mut building: Vec<(String, String, String)> = Vec::new();
    let mut finish = None;
    let mut usage = None;
    lines(reader, cancel, "data:", |event| {
        if event.is_null() {
            return Ok(true);
        }
        if !event["error"].is_null() {
            return Err(mid_stream(&event["error"]));
        }
        usage = event["usage"]["total_tokens"].as_u64().or(usage);
        let choice = &event["choices"][0];
        let delta = &choice["delta"];
        if let Some(more) = delta["content"].as_str() {
            text.push_str(more);
            on_text(more);
        }
        for call in delta["tool_calls"].as_array().into_iter().flatten() {
            let id = call["id"].as_str().unwrap_or_default();
            // Some servers leave the index out and send each call whole.
            let index = match call["index"].as_u64() {
                Some(index) => index as usize,
                None if id.is_empty() && !building.is_empty() => building.len() - 1,
                None => building.len(),
            };
            if index > building.len() || index >= 64 {
                return Err(Error::BadResponse);
            }
            if index == building.len() {
                building.push(Default::default());
            }
            let entry = &mut building[index];
            if !id.is_empty() {
                entry.0 = id.into();
            }
            if entry.1.is_empty() {
                entry.1 = call["function"]["name"].as_str().unwrap_or_default().into();
            }
            match &call["function"]["arguments"] {
                Value::String(more) => entry.2.push_str(more),
                Value::Null => {}
                whole => entry.2 = whole.to_string(),
            }
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            finish = Some(reason.to_string());
            return Ok(true);
        }
        Ok(false)
    })?;

    let calls = building
        .into_iter()
        .enumerate()
        .map(|(i, (id, name, args))| ToolCall {
            id: if id.is_empty() {
                format!("call_{i}")
            } else {
                id
            },
            name,
            arguments: arguments(&args),
        })
        .collect();
    Ok(Reply {
        text,
        calls,
        raw: Value::Null,
        stop: match finish.as_deref() {
            Some("length") => Stop::MaxTokens,
            Some("content_filter") => Stop::Refused,
            _ => Stop::End,
        },
        usage: usage.and_then(counted),
    })
}

// ---- Gemini ----

fn gemini_contents(history: &[Turn]) -> Vec<Value> {
    let mut contents = Vec::new();
    for turn in history {
        match turn {
            Turn::Event(_) => {}
            Turn::User { text, attachments } => contents.push(json!({
                "role": "user", "parts": [{"text": Turn::prompt(text, attachments)}],
            })),
            Turn::Assistant {
                text, calls, raw, ..
            } => {
                let parts = match raw {
                    Some(raw) if raw.provider == AiProvider::Gemini => raw.content.clone(),
                    _ => {
                        let mut parts = Vec::new();
                        if !text.is_empty() {
                            parts.push(json!({"text": text}));
                        }
                        parts.extend(calls.iter().map(|c| {
                            // Google's placeholder for calls another model made.
                            json!({
                                "functionCall": {"name": c.name, "args": as_object(&c.arguments)},
                                "thoughtSignature": "skip_thought_signature_validator",
                            })
                        }));
                        Value::Array(parts)
                    }
                };
                if parts.as_array().is_some_and(|p| !p.is_empty()) {
                    contents.push(json!({"role": "model", "parts": parts}));
                }
            }
            Turn::Results(results) => contents.push(json!({
                "role": "user",
                "parts": results.iter().map(|r| json!({"functionResponse": {
                    "name": r.name, "response": {"result": r.content},
                }})).collect::<Vec<_>>(),
            })),
        }
    }
    contents
}

/// Google takes a subset of JSON Schema.
fn gemini_schema(schema: &Value) -> Value {
    match schema {
        Value::Object(map) => {
            let mut out: Map<_, _> = map
                .iter()
                .filter(|(key, _)| *key != "additionalProperties")
                .map(|(key, value)| (key.clone(), gemini_schema(value)))
                .collect();
            // Google takes `enum` on strings only and rejects the whole request otherwise.
            // The choices of a number are told in words instead; ClipX still checks them.
            if out.get("type").is_some_and(|t| t != "string")
                && let Some(Value::Array(choices)) = out.get("enum")
            {
                let choices: Vec<_> = choices.iter().map(Value::to_string).collect();
                let said = out.get("description").and_then(Value::as_str);
                let description = match said {
                    Some(said) => format!("{said} One of: {}.", choices.join(", ")),
                    None => format!("One of: {}.", choices.join(", ")),
                };
                out.remove("enum");
                out.insert("description".into(), Value::String(description));
            }
            Value::Object(out)
        }
        Value::Array(list) => list.iter().map(gemini_schema).collect(),
        other => other.clone(),
    }
}

pub(crate) fn gemini(
    client: &Client,
    headers: &[(&str, &str)],
    request: &Request<'_>,
    on_text: &mut dyn FnMut(&str),
    cancel: &AtomicBool,
) -> Result<Reply, Error> {
    let declarations: Vec<_> = request
        .tools
        .iter()
        .map(|t| {
            let mut declaration = json!({"name": t.name, "description": t.description});
            // A tool without arguments must not declare an empty object.
            if t.parameters["properties"]
                .as_object()
                .is_some_and(|p| !p.is_empty())
            {
                declaration["parameters"] = gemini_schema(&t.parameters);
            }
            declaration
        })
        .collect();
    let mut config = json!({});
    set(&mut config, "maxOutputTokens", request.max_output_tokens);
    set(
        &mut config,
        "temperature",
        temperature(AiProvider::Gemini, request).map(rounded),
    );
    let mut body = json!({
        "systemInstruction": {"parts": [{"text": request.system}]},
        "contents": gemini_contents(request.history),
        "tools": [{"functionDeclarations": declarations}],
        "generationConfig": config,
    });
    let model = request.model.trim_start_matches("models/");
    without_empty_tools(&mut body, request);
    started(cancel)?;
    let reader = client
        .stream(
            &["models", &format!("{model}:streamGenerateContent")],
            &[("alt", "sse")],
            &body,
            headers,
        )
        .map_err(|e| match e {
            Error::NotFound => Error::ModelNotFound,
            other => other,
        })?;

    let mut parts: Vec<Value> = Vec::new();
    let mut text = String::new();
    let mut finish = None;
    let mut usage = None;
    lines(reader, cancel, "data:", |event| {
        usage = event["usageMetadata"]["totalTokenCount"].as_u64().or(usage);
        if !event["error"].is_null() {
            return Err(mid_stream(&event["error"]));
        }
        if !event["promptFeedback"]["blockReason"].is_null() {
            finish = Some("SAFETY".to_string());
            return Ok(true);
        }
        let candidate = &event["candidates"][0];
        for part in candidate["content"]["parts"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if part["thought"] != true
                && let Some(more) = part["text"].as_str()
            {
                text.push_str(more);
                on_text(more);
            }
            parts.push(part.clone());
        }
        if let Some(reason) = candidate["finishReason"].as_str() {
            finish = Some(reason.to_string());
            return Ok(true);
        }
        Ok(false)
    })?;

    let calls = parts
        .iter()
        .filter(|p| p["functionCall"].is_object())
        .enumerate()
        .map(|(i, p)| {
            let call = &p["functionCall"];
            ToolCall {
                id: call["id"]
                    .as_str()
                    .map_or_else(|| format!("call_{i}"), str::to_string),
                name: call["name"].as_str().unwrap_or_default().into(),
                arguments: as_object(&call["args"]),
            }
        })
        .collect();
    let stop = match finish.as_deref() {
        Some("MAX_TOKENS") => Stop::MaxTokens,
        Some("STOP") | None => Stop::End,
        Some("MALFORMED_FUNCTION_CALL") => return Err(Error::BadResponse),
        Some(_) => Stop::Refused,
    };
    Ok(Reply {
        text,
        calls,
        raw: Value::Array(parts),
        stop,
        usage: usage.and_then(counted),
    })
}

// ---- Ollama ----

/// Ollama's default window is too small for the tools and a conversation.
const OLLAMA_CONTEXT: u32 = 16_384;

fn ollama_messages(system: &str, history: &[Turn]) -> Vec<Value> {
    let mut messages = vec![json!({"role": "system", "content": system})];
    for turn in history {
        match turn {
            Turn::Event(_) => {}
            Turn::User { text, attachments } => {
                messages.push(json!({"role": "user", "content": Turn::prompt(text, attachments)}))
            }
            Turn::Assistant { text, calls, .. } => {
                if text.is_empty() && calls.is_empty() {
                    continue;
                }
                let mut message = json!({"role": "assistant", "content": text});
                if !calls.is_empty() {
                    message["tool_calls"] = calls
                        .iter()
                        .map(|c| {
                            json!({"function": {"name": c.name, "arguments": as_object(&c.arguments)}})
                        })
                        .collect();
                }
                messages.push(message);
            }
            Turn::Results(results) => messages.extend(
                results
                    .iter()
                    .map(|r| json!({"role": "tool", "tool_name": r.name, "content": r.content})),
            ),
        }
    }
    messages
}

pub(crate) fn ollama(
    client: &Client,
    request: &Request<'_>,
    on_text: &mut dyn FnMut(&str),
    cancel: &AtomicBool,
) -> Result<Reply, Error> {
    let mut options = json!({"num_ctx": OLLAMA_CONTEXT});
    set(&mut options, "num_predict", request.max_output_tokens);
    set(
        &mut options,
        "temperature",
        temperature(AiProvider::Ollama, request).map(rounded),
    );
    let mut body = json!({
        "model": request.model,
        "messages": ollama_messages(request.system, request.history),
        "tools": function_tools(request),
        "options": options,
        "stream": true,
    });
    without_empty_tools(&mut body, request);
    started(cancel)?;
    let reader = client
        .stream(&["api", "chat"], &[], &body, &[])
        .map_err(|e| match e {
            Error::NotFound => Error::ModelNotFound,
            other => other,
        })?;

    let mut text = String::new();
    let mut calls = Vec::new();
    let mut stop = Stop::End;
    lines(reader, cancel, "", |event| {
        if !event["error"].is_null() {
            return Err(mid_stream(&event["error"]));
        }
        if let Some(more) = event["message"]["content"].as_str()
            && !more.is_empty()
        {
            text.push_str(more);
            on_text(more);
        }
        for call in event["message"]["tool_calls"]
            .as_array()
            .into_iter()
            .flatten()
        {
            calls.push(ToolCall {
                id: format!("call_{}", calls.len()),
                name: call["function"]["name"].as_str().unwrap_or_default().into(),
                arguments: call["function"]["arguments"].clone(),
            });
        }
        if event["done"] == true {
            if event["done_reason"] == "length" {
                stop = Stop::MaxTokens;
            }
            return Ok(true);
        }
        Ok(false)
    })?;
    Ok(Reply {
        text,
        calls,
        raw: Value::Null,
        stop,
        usage: None,
    })
}

#[cfg(test)]
mod gemini_schema_tests {
    use super::*;

    /// Google answers 400 to every request when one tool has an `enum` on a number.
    #[test]
    fn no_tool_reaches_gemini_with_an_enum_that_is_not_text() {
        fn check(value: &Value) {
            match value {
                Value::Object(map) => {
                    if let Some(choices) = map.get("enum") {
                        assert_eq!(map["type"], "string", "{map:?}");
                        assert!(
                            choices
                                .as_array()
                                .unwrap()
                                .iter()
                                .all(|c| c.as_str().is_some_and(|c| !c.is_empty())),
                            "{map:?}"
                        );
                    }
                    map.values().for_each(check);
                }
                Value::Array(list) => list.iter().for_each(check),
                _ => {}
            }
        }
        for spec in crate::tools::specs() {
            check(&gemini_schema(&spec.parameters));
        }
        let height = gemini_schema(&serde_json::json!({"type": "integer", "enum": [0, 720]}));
        assert_eq!(height["description"], "One of: 0, 720.");
    }
}
