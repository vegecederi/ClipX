//! The one place requests leave from.

use crate::Error;
use serde_json::Value;
use std::{
    cell::RefCell,
    io::{BufRead, BufReader},
    time::Duration,
};
use ureq::http::Response;
use url::{Host, Url};

const TIMEOUT: Duration = Duration::from_secs(20);
/// A local server may take minutes to load a model before the first word.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(300);
/// The longest a whole streamed reply may take.
const STREAM_TIMEOUT: Duration = Duration::from_secs(900);
const STREAM_LIMIT: u64 = 32 * 1024 * 1024;
const BODY_LIMIT: u64 = 8 * 1024 * 1024;
/// The most of a server's explanation that is kept.
const MESSAGE_CHARS: usize = 800;

thread_local! {
    /// What the last failed request on this thread was told. Each reply has its own
    /// thread, so it cannot be read by another.
    static SAID: RefCell<Option<(Option<u16>, String)>> = const { RefCell::new(None) };
}

pub(crate) fn note(status: Option<u16>, message: String) {
    SAID.with(|said| *said.borrow_mut() = Some((status, message)));
}

/// The status and sanitized message of the last failure, which is then forgotten.
pub(crate) fn take() -> Option<(Option<u16>, String)> {
    SAID.with(|said| said.borrow_mut().take())
}

/// The explanation inside an error body, or else the body.
fn provider_message(body: &str) -> String {
    let parsed: Value = serde_json::from_str(body).unwrap_or_default();
    // Google wraps a streamed request's error in a list.
    let value = parsed.get(0).unwrap_or(&parsed);
    value["error"]["message"]
        .as_str()
        .or_else(|| value["error"].as_str())
        .or_else(|| value["message"].as_str())
        .unwrap_or(body)
        .to_string()
}

fn looks_secret(word: &str) -> bool {
    let prefixed = ["sk-", "AIza", "ya29.", "gsk_", "eyJ", "xai-"]
        .iter()
        .any(|p| word.starts_with(p));
    let opaque = word.len() >= 32
        && word.chars().any(|c| c.is_ascii_digit())
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_+/".contains(c));
    (prefixed && word.len() >= 12) || opaque
}

/// Makes what a server said safe to keep, show and copy: the values sent in headers,
/// anything shaped like a key and credentials in addresses are taken out.
pub(crate) fn sanitize(said: &str, headers: &[(&str, &str)]) -> String {
    let mut text = said.to_string();
    for secret in headers
        .iter()
        .filter_map(|(_, v)| v.split_whitespace().last())
    {
        if secret.len() >= 6 {
            text = text.replace(secret, "[REDACTED]");
        }
    }
    let text: String = text
        .split_inclusive(|c: char| c.is_whitespace() || "\"'`=,;:()[]{}<>?&".contains(c))
        .map(|piece| {
            let word = piece
                .trim_end_matches(|c: char| c.is_whitespace() || "\"'`=,;:()[]{}<>?&.".contains(c));
            if looks_secret(word) {
                format!("[REDACTED]{}", &piece[word.len()..])
            } else {
                piece.to_string()
            }
        })
        .collect();
    let text = text
        .lines()
        .map(clipx_core::redact_sensitive)
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    match text.char_indices().nth(MESSAGE_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

pub(crate) struct Client {
    base: Url,
    agent: ureq::Agent,
    /// Replies stream for as long as the model writes, so no overall deadline.
    streaming: ureq::Agent,
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

impl Client {
    pub(crate) fn new(base: &str, sends_key: bool) -> Result<Self, Error> {
        let base = Url::parse(base.trim()).map_err(|_| Error::InvalidUrl)?;
        // Credentials, queries and fragments do not belong in a base URL, and would be
        // saved in the settings file as plain text.
        if !matches!(base.scheme(), "http" | "https")
            || base.host().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err(Error::InvalidUrl);
        }
        if sends_key && base.scheme() == "http" && !is_loopback(&base) {
            return Err(Error::InsecureUrl);
        }
        let agent = |streaming: bool| -> ureq::Agent {
            let mut config = ureq::Agent::config_builder()
                // A redirect would carry the key to wherever the server says.
                .max_redirects(0)
                .max_redirects_will_error(false)
                .http_status_as_error(false);
            config = if streaming {
                config
                    .timeout_connect(Some(TIMEOUT))
                    .timeout_recv_response(Some(ANSWER_TIMEOUT))
                    .timeout_recv_body(Some(STREAM_TIMEOUT))
            } else {
                config.timeout_global(Some(TIMEOUT))
            };
            if is_loopback(&base) {
                config = config.proxy(None);
            }
            config.build().into()
        };
        Ok(Self {
            agent: agent(false),
            streaming: agent(true),
            base,
        })
    }

    fn url(&self, segments: &[&str], query: &[(&str, &str)]) -> Result<Url, Error> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| Error::InvalidUrl)?
            .pop_if_empty()
            .extend(segments);
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }

    /// GETs `base/segments…?query`. Each segment is encoded, so none can leave its place.
    pub(crate) fn get(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> Result<Value, Error> {
        let mut request = self.agent.get(self.url(segments, query)?.as_str());
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        json(check(request.call().map_err(transport)?, headers)?)
    }

    /// POSTs a JSON body and reads a JSON answer.
    pub(crate) fn post(
        &self,
        segments: &[&str],
        body: &Value,
        headers: &[(&str, &str)],
    ) -> Result<Value, Error> {
        let response = self.send(&self.agent, segments, &[], body, headers)?;
        json(check(response, headers)?)
    }

    /// POSTs a JSON body and hands back the answer to be read as it arrives.
    pub(crate) fn stream(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
        body: &Value,
        headers: &[(&str, &str)],
    ) -> Result<impl BufRead + use<>, Error> {
        let response = self.send(&self.streaming, segments, query, body, headers)?;
        let response = check(response, headers)?;
        let body = response.into_body().into_with_config().limit(STREAM_LIMIT);
        Ok(BufReader::new(body.reader()))
    }

    fn send(
        &self,
        agent: &ureq::Agent,
        segments: &[&str],
        query: &[(&str, &str)],
        body: &Value,
        headers: &[(&str, &str)],
    ) -> Result<Response<ureq::Body>, Error> {
        let mut request = agent
            .post(self.url(segments, query)?.as_str())
            .header("content-type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request.send(body.to_string()).map_err(transport)
    }
}

/// Turns a failing status into an [`Error`].
fn check(
    mut response: Response<ureq::Body>,
    headers: &[(&str, &str)],
) -> Result<Response<ureq::Body>, Error> {
    let status = response.status().as_u16();
    if (200..=299).contains(&status) {
        return Ok(response);
    }
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok());
    // Read to tell failures apart, and kept only once sanitized.
    let said = response
        .body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_string()
        .unwrap_or_default();
    note(Some(status), sanitize(&provider_message(&said), headers));
    if let 400 | 404 | 413 | 422 = status
        && let Some(error) = explain(&said)
    {
        return Err(error);
    }
    Err(match status {
        // Google answers an invalid key with 400.
        400 => Error::Rejected(400),
        401 => Error::Unauthorized,
        403 => Error::Forbidden,
        404 => Error::NotFound,
        408 => Error::Timeout,
        413 => Error::ContextTooLong,
        429 => Error::RateLimited { retry_after },
        500..=599 => Error::Server(status),
        _ => Error::Rejected(status),
    })
}

/// Recognises the failures a person can act on in what a server said.
pub(crate) fn explain(said: &str) -> Option<Error> {
    let said = said.to_ascii_lowercase();
    let any = |phrases: &[&str]| phrases.iter().any(|p| said.contains(p));
    // Google answers a bad key with 400.
    if any(&["api key not valid", "api_key_invalid"]) {
        Some(Error::Unauthorized)
    } else if any(&[
        "context_length",
        "context length",
        "context window",
        "prompt is too long",
        "maximum number of tokens",
        "too many tokens",
    ]) {
        Some(Error::ContextTooLong)
    } else if any(&[
        "does not support tools",
        "tool use is not supported",
        "tools are not supported",
        "function calling is not enabled",
        "does not support function",
    ]) {
        Some(Error::ToolsUnsupported)
    } else if any(&["model_not_found", "model not found"])
        || (said.contains("model") && said.contains("does not exist"))
    {
        Some(Error::ModelNotFound)
    } else {
        None
    }
}

fn json(mut response: Response<ureq::Body>) -> Result<Value, Error> {
    let body = response
        .body_mut()
        .with_config()
        .limit(BODY_LIMIT)
        .read_to_vec()
        .map_err(transport)?;
    serde_json::from_slice(&body).map_err(|_| Error::BadResponse)
}

fn transport(error: ureq::Error) -> Error {
    note(None, sanitize(&error.to_string(), &[]));
    match error {
        ureq::Error::Timeout(_) => Error::Timeout,
        ureq::Error::BodyExceedsLimit(_) => Error::BadResponse,
        _ => Error::Unreachable,
    }
}
