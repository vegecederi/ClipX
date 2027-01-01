//! Against a server on this computer that answers what each test tells it to.

use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread::JoinHandle,
};

/// Answers one request and returns what it received.
fn server(status: &str, extra: &str, body: &str) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let response = format!(
        "HTTP/1.1 {status}\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut buffer = [0; 1024];
        while !request.windows(4).any(|w| w == b"\r\n\r\n") {
            match stream.read(&mut buffer).unwrap() {
                0 => break,
                n => request.extend_from_slice(&buffer[..n]),
            }
        }
        stream.write_all(response.as_bytes()).unwrap();
        String::from_utf8_lossy(&request).to_ascii_lowercase()
    });
    (url, handle)
}

fn compatible(url: &str, key: &str) -> Box<dyn Provider> {
    connect(AiProvider::OpenAiCompatible, url, Secret::new(key)).unwrap()
}

#[test]
fn compatible_servers_get_a_bearer_key_and_list_their_models() {
    let (url, request) = server("200 OK", "", r#"{"data":[{"id":"b"},{"id":"a"}]}"#);
    let models = compatible(&format!("{url}/v1"), "sk-test")
        .models()
        .unwrap();
    assert_eq!(
        models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["a", "b"]
    );
    let request = request.join().unwrap();
    assert!(request.starts_with("get /v1/models "));
    assert!(request.contains("authorization: bearer sk-test"));
}

#[test]
fn ollama_is_asked_without_a_key_and_matches_the_latest_tag() {
    let (url, request) = server("200 OK", "", r#"{"models":[{"name":"llama3:latest"}]}"#);
    let provider = connect(AiProvider::Ollama, &url, Secret::new("ignored")).unwrap();
    assert_eq!(provider.check("llama3").unwrap().id, "llama3:latest");
    let request = request.join().unwrap();
    assert!(request.starts_with("get /api/tags "));
    assert!(!request.contains("ignored"));
}

#[test]
fn failures_are_told_apart_and_carry_nothing_from_the_server() {
    for (status, extra, expected) in [
        ("401 Unauthorized", "", Error::Unauthorized),
        ("403 Forbidden", "", Error::Forbidden),
        ("404 Not Found", "", Error::NotFound),
        (
            "429 Too Many Requests",
            "retry-after: 7\r\n",
            Error::RateLimited {
                retry_after: Some(7),
            },
        ),
        ("503 Unavailable", "", Error::Server(503)),
    ] {
        let (url, request) = server(status, extra, r#"{"error":"sk-secret"}"#);
        let error = compatible(&url, "sk-secret").models().unwrap_err();
        assert_eq!(error, expected);
        assert!(!format!("{error} {error:?}").contains("sk-secret"));
        request.join().unwrap();
    }
}

#[test]
fn redirects_are_not_followed() {
    let (url, request) = server(
        "302 Found",
        "location: http://127.0.0.1:1/elsewhere\r\n",
        "",
    );
    assert_eq!(
        compatible(&url, "sk-test").models().unwrap_err(),
        Error::Rejected(302)
    );
    request.join().unwrap();
}

#[test]
fn a_key_never_crosses_the_network_unencrypted() {
    let refused = |url: &str, key: &str| {
        connect(AiProvider::OpenAiCompatible, url, Secret::new(key))
            .err()
            .unwrap()
    };
    assert_eq!(refused("http://192.168.0.9/v1", "k"), Error::InsecureUrl);
    assert_eq!(refused("file:///etc/passwd", "k"), Error::InvalidUrl);
    assert_eq!(refused("https://u:p@example.com", ""), Error::InvalidUrl);
    assert_eq!(
        refused("https://example.com", "a\r\nb: c"),
        Error::InvalidKey
    );
    assert!(connect(AiProvider::OpenAiCompatible, "http://192.168.0.9/v1", None).is_ok());
}

#[test]
fn hosted_providers_require_a_key() {
    for provider in [
        AiProvider::OpenAi,
        AiProvider::Anthropic,
        AiProvider::Gemini,
    ] {
        assert_eq!(
            connect(provider, "", None).err().unwrap(),
            Error::MissingKey
        );
    }
}

#[test]
fn secrets_do_not_print() {
    assert_eq!(format!("{:?}", Secret::new("sk-abc").unwrap()), "Secret(…)");
}

#[test]
fn temperature_is_offered_only_where_it_is_accepted() {
    assert_eq!(
        max_temperature(AiProvider::Anthropic, "claude-haiku-4-5"),
        Some(1.)
    );
    assert_eq!(
        max_temperature(AiProvider::Anthropic, "claude-opus-5-6"),
        None
    );
    assert_eq!(
        max_temperature(AiProvider::Anthropic, "claude-opus-4-8"),
        None
    );
    assert_eq!(max_temperature(AiProvider::OpenAi, "o3-mini"), None);
    assert_eq!(max_temperature(AiProvider::Ollama, "llama3"), Some(2.));
}
