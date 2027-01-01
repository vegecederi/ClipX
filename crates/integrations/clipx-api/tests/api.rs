use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use clipx_api::{ApiState, router, start, token};
use clipx_core::{
    Job, State,
    downloads::{
        Delivery, Download, DownloadError, DownloadEvent, DownloadEventKind, DownloadEvents,
        DownloadFuture, Downloads, NewDownload, search_downloads,
    },
    library::{Collection, FilterState},
    media_ops::{
        MediaError, MediaOperations, MediaRequest, Operation, OperationDelivery, OperationEvent,
        OperationEvents, OperationFuture, OperationKind, OperationState,
    },
};
use serde_json::Value;
use std::{future::Future, pin::Pin, sync::Arc};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tower::ServiceExt;

const TOKEN: &str = "test-token";

/// Stands in for the engine: job 1 is queued, job 2 is completed.
struct Fake;

fn job(id: i64, state: State) -> Download {
    Download {
        job: Job {
            id,
            state,
            url: format!("https://example.com/{id}"),
            name: format!("video {id}"),
            ..Default::default()
        },
        progress: None,
    }
}

fn ready(result: Result<Download, DownloadError>) -> DownloadFuture {
    Box::pin(async move { result })
}

impl Downloads for Fake {
    fn list(&self) -> Vec<Download> {
        vec![job(2, State::Completed), job(1, State::Queued)]
    }
    fn get(&self, id: i64) -> Option<Download> {
        Downloads::list(self).into_iter().find(|d| d.job.id == id)
    }
    fn start(&self, request: NewDownload) -> DownloadFuture {
        ready(if request.url.contains("127.0.0.1") {
            Err(DownloadError::ForbiddenDestination)
        } else {
            Ok(job(3, State::Queued))
        })
    }
    fn cancel(&self, id: i64) -> DownloadFuture {
        ready(match id {
            1 => Ok(job(1, State::Cancelled)),
            2 => Err(DownloadError::Conflict("completed".into())),
            _ => Err(DownloadError::NotFound),
        })
    }
    fn retry(&self, id: i64) -> DownloadFuture {
        Downloads::cancel(self, id)
    }
    fn search(&self, collection: Collection, filter: &FilterState, query: &str) -> Vec<Download> {
        search_downloads(Downloads::list(self), collection, filter, query, 0, |t| t)
    }
    fn set_favorite(&self, id: i64, favorite: bool) -> DownloadFuture {
        ready(match id {
            2 => {
                let mut changed = job(2, State::Completed);
                changed.job.favorite = favorite;
                Ok(changed)
            }
            1 => Err(DownloadError::Conflict("queued".into())),
            _ => Err(DownloadError::NotFound),
        })
    }
    fn remove_from_history(&self, id: i64) -> DownloadFuture {
        self.set_favorite(id, false)
    }
    fn subscribe(&self) -> Box<dyn DownloadEvents> {
        Box::new(Script::default())
    }
}

fn operation(id: &str, state: OperationState) -> Operation {
    Operation {
        id: id.into(),
        kind: OperationKind::Convert,
        state,
        input: "/media/a.mp4".into(),
        output: None,
        progress: 0.5,
        speed: None,
        elapsed_secs: 1,
        eta_secs: None,
        error: None,
    }
}

fn answer(result: Result<Operation, MediaError>) -> OperationFuture {
    Box::pin(async move { result })
}

impl MediaOperations for Fake {
    fn list(&self) -> Vec<Operation> {
        vec![operation("convert-1", OperationState::Running)]
    }
    fn get(&self, id: &str) -> Option<Operation> {
        MediaOperations::list(self).into_iter().find(|o| o.id == id)
    }
    fn start(&self, request: MediaRequest) -> OperationFuture {
        answer(match request {
            MediaRequest::Convert(r) if r.input.ends_with("secret") => {
                Err(MediaError::ForbiddenPath)
            }
            _ => Ok(operation("convert-2", OperationState::Queued)),
        })
    }
    fn cancel(&self, id: String) -> OperationFuture {
        answer(match id.as_str() {
            "convert-1" => Ok(operation("convert-1", OperationState::Cancelled)),
            _ => Err(MediaError::NotFound),
        })
    }
    fn dismiss(&self, _id: &str) {}
    fn subscribe(&self) -> Box<dyn OperationEvents> {
        Box::new(MediaScript(Some(OperationDelivery::Event(Box::new(
            OperationEvent {
                kind: DownloadEventKind::Completed,
                operation: operation("convert-1", OperationState::Completed),
                timestamp_ms: 1,
            },
        )))))
    }
}

struct MediaScript(Option<OperationDelivery>);

impl OperationEvents for MediaScript {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<OperationDelivery>> + Send + '_>> {
        Box::pin(async move {
            match self.0.take() {
                Some(delivery) => Some(delivery),
                None => std::future::pending().await,
            }
        })
    }
}

/// Replays fixed events, then stays open like a quiet engine.
struct Script(std::collections::VecDeque<Delivery>);

impl Default for Script {
    fn default() -> Self {
        use DownloadEventKind as K;
        let event = |kind, id| {
            Delivery::Event(Box::new(DownloadEvent {
                kind,
                id,
                download: Some(job(id, State::Downloading)),
                timestamp_ms: 1_700_000_000_000,
            }))
        };
        Self(
            [
                event(K::Progress, 1),
                event(K::Progress, 1),
                event(K::Progress, 2),
                Delivery::Missed(7),
                event(K::Completed, 1),
            ]
            .into(),
        )
    }
}

impl DownloadEvents for Script {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<Delivery>> + Send + '_>> {
        // Taken only when polled, so a future dropped by `select!` loses nothing.
        Box::pin(async move {
            match self.0.pop_front() {
                Some(delivery) => Some(delivery),
                None => std::future::pending().await,
            }
        })
    }
}

fn state() -> ApiState {
    ApiState::new(TOKEN, Arc::new(Fake), Arc::new(Fake))
}

fn app() -> Router {
    router(state())
}

async fn call(
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "127.0.0.1:8765");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = app()
        .oneshot(request.body(Body::from(body.to_owned())).unwrap())
        .await
        .unwrap();
    assert!(
        !response
            .headers()
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

#[tokio::test]
async fn download_endpoints_require_the_token() {
    for (method, path) in [
        ("GET", "/api/v1/downloads"),
        ("POST", "/api/v1/downloads"),
        ("GET", "/api/v1/downloads/1"),
        ("POST", "/api/v1/downloads/1/cancel"),
        ("POST", "/api/v1/downloads/1/retry"),
    ] {
        let (status, _) = call(method, path, &[], "").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}

#[tokio::test]
async fn downloads_are_listed_started_and_controlled() {
    let auth = ("authorization", "Bearer test-token");
    let json = ("content-type", "application/json");

    let (status, body) = call("GET", "/api/v1/downloads", &[auth], "").await;
    assert_eq!((status, body["total"].as_u64()), (StatusCode::OK, Some(2)));
    let (_, body) = call("GET", "/api/v1/downloads?state=queued", &[auth], "").await;
    assert_eq!(body["items"][0]["id"], 1);
    for query in ["limit=0", "state=nope", "other=1"] {
        let path = format!("/api/v1/downloads?{query}");
        let (status, _) = call("GET", &path, &[auth], "").await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
    }

    let start = r#"{"url":"https://example.com/a"}"#;
    let (status, body) = call("POST", "/api/v1/downloads", &[auth, json], start).await;
    assert_eq!(
        (status, body["id"].as_i64()),
        (StatusCode::CREATED, Some(3))
    );
    assert_eq!(body["state"], "queued");

    for (headers, body, expected) in [
        (vec![auth], start, StatusCode::UNSUPPORTED_MEDIA_TYPE),
        (vec![auth, json], "{", StatusCode::BAD_REQUEST),
        (
            vec![auth, json],
            r#"{"url":"https://example.com/a","folder":"/etc"}"#,
            StatusCode::BAD_REQUEST,
        ),
        (
            vec![auth, json],
            r#"{"url":"http://127.0.0.1/"}"#,
            StatusCode::FORBIDDEN,
        ),
    ] {
        let (status, _) = call("POST", "/api/v1/downloads", &headers, body).await;
        assert_eq!(status, expected, "{body}");
    }
    let huge = format!(r#"{{"url":"{}"}}"#, "a".repeat(9000));
    let (status, _) = call("POST", "/api/v1/downloads", &[auth, json], &huge).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);

    for (method, path, expected) in [
        ("GET", "/api/v1/downloads/2", StatusCode::OK),
        ("GET", "/api/v1/downloads/9", StatusCode::NOT_FOUND),
        ("GET", "/api/v1/downloads/abc", StatusCode::BAD_REQUEST),
        ("POST", "/api/v1/downloads/1/cancel", StatusCode::OK),
        ("POST", "/api/v1/downloads/2/retry", StatusCode::CONFLICT),
        ("POST", "/api/v1/downloads/9/cancel", StatusCode::NOT_FOUND),
    ] {
        let (status, _) = call(method, path, &[auth], "").await;
        assert_eq!(status, expected, "{method} {path}");
    }
}

#[tokio::test]
async fn only_the_servers_own_origin_is_accepted() {
    for (origin, expected) in [
        ("http://127.0.0.1:8765", StatusCode::OK),
        ("http://127.0.0.1:3000", StatusCode::FORBIDDEN),
        ("https://attacker.example", StatusCode::FORBIDDEN),
        ("null", StatusCode::FORBIDDEN),
    ] {
        let (status, _) = call("GET", "/api/v1/health", &[("origin", origin)], "").await;
        assert_eq!(status, expected, "{origin}");
    }
}

async fn get(path: &str, host: &str, authorization: Option<&str>) -> (StatusCode, Value) {
    let mut request = Request::get(path).header(header::HOST, host);
    if let Some(value) = authorization {
        request = request.header(header::AUTHORIZATION, value);
    }
    let response = app()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

#[tokio::test]
async fn health_is_public_and_info_requires_the_token() {
    let (status, body) = get("/api/v1/health", "localhost", None).await;
    assert_eq!(
        (status, body["status"].as_str()),
        (StatusCode::OK, Some("ok"))
    );

    for authorization in [
        None,
        Some("Bearer wrong"),
        Some(TOKEN),
        Some("Basic test-token"),
    ] {
        let (status, body) = get("/api/v1/info", "localhost", authorization).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{authorization:?}");
        assert_eq!(body["error"]["code"], "unauthorized");
    }

    let (status, body) = get("/api/v1/info", "127.0.0.1:8765", Some("Bearer test-token")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["semver"], clipx_core::APP_VERSION_SEMVER);
}

#[tokio::test]
async fn foreign_hosts_and_unknown_paths_are_refused() {
    let (status, _) = get("/api/v1/health", "attacker.example", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, body) = get("/api/v1/nothing", "localhost", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
}

#[tokio::test]
async fn openapi_document_and_swagger_ui_are_served() {
    let (status, document) = get("/api-docs/openapi.json", "localhost", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(document["paths"]["/api/v1/health"]["get"].is_object());
    assert!(document["paths"]["/api/v1/info"]["get"]["security"].is_array());
    for (path, method) in [
        ("/api/v1/events", "get"),
        ("/api/v1/library", "get"),
        ("/api/v1/library/{id}", "get"),
        ("/api/v1/history", "get"),
        ("/api/v1/history/{id}", "get"),
        ("/api/v1/history/{id}", "delete"),
        ("/api/v1/favorites", "get"),
        ("/api/v1/favorites/{id}", "put"),
        ("/api/v1/favorites/{id}", "delete"),
        ("/api/v1/media/conversions", "post"),
        ("/api/v1/media/compressions", "post"),
        ("/api/v1/media/trims", "post"),
        ("/api/v1/media/operations", "get"),
        ("/api/v1/media/operations/{id}", "get"),
        ("/api/v1/media/operations/{id}/cancel", "post"),
        ("/api/v1/downloads", "get"),
        ("/api/v1/downloads", "post"),
        ("/api/v1/downloads/{id}", "get"),
        ("/api/v1/downloads/{id}/cancel", "post"),
        ("/api/v1/downloads/{id}/retry", "post"),
    ] {
        let operation = &document["paths"][path][method];
        assert!(operation["security"].is_array(), "{method} {path}");
    }
    assert_eq!(
        document["components"]["securitySchemes"]["bearer"]["scheme"],
        "bearer"
    );

    let (status, _) = get("/swagger-ui/", "localhost", None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test(flavor = "multi_thread")]
async fn server_listens_on_loopback_and_releases_the_port() {
    let server = start(0, state()).await.unwrap();
    let address = server.address();
    assert!(address.ip().is_loopback());

    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let request =
        format!("GET /api/v1/health HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");

    server.shutdown().await;
    assert!(tokio::net::TcpListener::bind(address).await.is_ok());
}

#[test]
fn token_is_random_persistent_and_private() {
    let dir = std::env::temp_dir().join(format!("clipx-api-token-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let first = token::load_or_create(&dir).unwrap();
    assert_eq!(first.len(), 64);
    assert_eq!(token::load_or_create(&dir).unwrap(), first);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(token::path(&dir))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    std::fs::remove_file(token::path(&dir)).unwrap();
    assert_ne!(token::load_or_create(&dir).unwrap(), first);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn controller_follows_preferences_and_reports_the_real_state() {
    use clipx_api::{ApiController, ApiFailure, ApiStatus};
    use clipx_core::ApiPrefs;

    async fn info(address: std::net::SocketAddr, token: &str) -> String {
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        let request = format!(
            "GET /api/v1/info HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        response.lines().next().unwrap_or_default().to_owned()
    }

    let dir = std::env::temp_dir().join(format!("clipx-api-controller-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let api = ApiController::spawn(
        &tokio::runtime::Handle::current(),
        dir.clone(),
        Arc::new(Fake),
        Arc::new(Fake),
    );
    assert_eq!(api.status(), ApiStatus::Disabled);

    // A port held by someone else is reported, not hidden.
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    let mut changes = api.subscribe();
    api.apply(ApiPrefs {
        enabled: true,
        port,
    });
    let status = changes
        .wait_for(|s| matches!(s, ApiStatus::Failed(_)))
        .await
        .unwrap()
        .clone();
    assert_eq!(status, ApiStatus::Failed(ApiFailure::PortInUse(port)));

    // Applying again after the port is released recovers.
    drop(taken);
    api.apply(ApiPrefs {
        enabled: true,
        port,
    });
    let status = changes
        .wait_for(|s| matches!(s, ApiStatus::Running(_)))
        .await
        .unwrap()
        .clone();
    let ApiStatus::Running(address) = status else {
        panic!("not running");
    };

    let old = api.token().unwrap();
    assert!(info(address, &old).await.contains("200"));
    api.regenerate_token().await.unwrap();
    assert!(info(address, &old).await.contains("401"));
    assert!(info(address, &api.token().unwrap()).await.contains("200"));

    api.apply(ApiPrefs {
        enabled: false,
        port,
    });
    changes
        .wait_for(|s| *s == ApiStatus::Disabled)
        .await
        .unwrap();
    assert!(tokio::net::TcpStream::connect(address).await.is_err());
    api.shutdown().await;
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Reads the event stream until `until` appears.
async fn read_until(stream: &mut tokio::net::TcpStream, until: &str) -> String {
    let mut received = Vec::new();
    let mut chunk = [0; 4096];
    let read = async {
        while !String::from_utf8_lossy(&received).contains(until) {
            let n = stream.read(&mut chunk).await.unwrap();
            assert!(n > 0, "closed: {}", String::from_utf8_lossy(&received));
            received.extend_from_slice(&chunk[..n]);
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), read)
        .await
        .expect("stream stalled");
    String::from_utf8_lossy(&received).into_owned()
}

async fn open_events(address: std::net::SocketAddr, query: &str) -> tokio::net::TcpStream {
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let request = format!(
        "GET /api/v1/events{query} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {TOKEN}\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    stream
}

#[tokio::test]
async fn events_require_the_token_and_valid_filters() {
    let (status, _) = call("GET", "/api/v1/events", &[], "").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let auth = ("authorization", "Bearer test-token");
    for (query, expected) in [
        ("id=abc", StatusCode::BAD_REQUEST),
        ("id=0", StatusCode::BAD_REQUEST),
        ("id=1,", StatusCode::BAD_REQUEST),
        ("interval_ms=1", StatusCode::BAD_REQUEST),
        ("other=1", StatusCode::BAD_REQUEST),
        ("id=9", StatusCode::NOT_FOUND),
    ] {
        let path = format!("/api/v1/events?{query}");
        let (status, _) = call("GET", &path, &[auth], "").await;
        assert_eq!(status, expected, "{query}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn events_are_filtered_throttled_and_end_with_the_server() {
    let server = start(0, state()).await.unwrap();
    let mut stream = open_events(server.address(), "?id=1&interval_ms=10000").await;
    let text = read_until(&mut stream, "event: completed").await;
    assert!(text.contains("content-type: text/event-stream"), "{text}");
    // Snapshot first, one progress per interval, nothing about other downloads.
    assert!(text.contains("event: snapshot"), "{text}");
    assert_eq!(text.matches("event: progress").count(), 1, "{text}");
    assert!(!text.contains("\"id\":2"), "{text}");
    assert!(text.contains("event: resync"), "{text}");
    assert!(text.contains("\"timestamp_ms\":1700000000000"), "{text}");

    server.shutdown().await;
    let mut rest = String::new();
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        stream.read_to_string(&mut rest),
    )
    .await
    .expect("the stream outlived the server")
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn open_streams_are_limited_and_freed_on_disconnect() {
    let server = start(0, state()).await.unwrap();
    let mut streams = Vec::new();
    for _ in 0..16 {
        let mut stream = open_events(server.address(), "").await;
        read_until(&mut stream, "HTTP/1.1 200").await;
        streams.push(stream);
    }
    let mut extra = open_events(server.address(), "").await;
    read_until(&mut extra, "HTTP/1.1 429").await;

    streams.pop();
    // The server notices the closed socket on its own schedule.
    for attempt in 0.. {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let mut stream = open_events(server.address(), "").await;
        if read_until(&mut stream, "HTTP/1.1 ")
            .await
            .contains("HTTP/1.1 200")
        {
            break;
        }
        assert!(attempt < 50, "the slot was never freed");
    }
    server.shutdown().await;
}

#[tokio::test]
async fn media_endpoints_require_the_token_and_refuse_extra_options() {
    for (method, path) in [
        ("POST", "/api/v1/media/conversions"),
        ("POST", "/api/v1/media/compressions"),
        ("POST", "/api/v1/media/trims"),
        ("GET", "/api/v1/media/operations"),
        ("GET", "/api/v1/media/operations/convert-1"),
        ("POST", "/api/v1/media/operations/convert-1/cancel"),
    ] {
        let (status, _) = call(method, path, &[], "").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
    let auth = ("authorization", "Bearer test-token");
    let json = ("content-type", "application/json");
    let path = "/api/v1/media/conversions";

    let ok = r#"{"input":"/media/a.mp4","format":"mp3"}"#;
    let (status, body) = call("POST", path, &[auth, json], ok).await;
    assert_eq!(
        (status, body["id"].as_str()),
        (StatusCode::ACCEPTED, Some("convert-2"))
    );
    for (body, expected) in [
        (
            r#"{"input":"/a","format":"mp3","args":["-y"]}"#,
            StatusCode::BAD_REQUEST,
        ),
        (
            r#"{"input":"/a","format":"mp3","output":"/etc/x"}"#,
            StatusCode::BAD_REQUEST,
        ),
        (
            r#"{"input":"/secret","format":"mp3"}"#,
            StatusCode::FORBIDDEN,
        ),
    ] {
        let (status, _) = call("POST", path, &[auth, json], body).await;
        assert_eq!(status, expected, "{body}");
    }
    for (method, path, expected) in [
        (
            "GET",
            "/api/v1/media/operations?type=convert",
            StatusCode::OK,
        ),
        (
            "GET",
            "/api/v1/media/operations?type=x",
            StatusCode::BAD_REQUEST,
        ),
        ("GET", "/api/v1/media/operations/convert-1", StatusCode::OK),
        (
            "GET",
            "/api/v1/media/operations/trim-9",
            StatusCode::NOT_FOUND,
        ),
        (
            "POST",
            "/api/v1/media/operations/convert-1/cancel",
            StatusCode::OK,
        ),
        (
            "GET",
            "/api/v1/events?operation=trim-9",
            StatusCode::NOT_FOUND,
        ),
    ] {
        let (status, _) = call(method, path, &[auth], "").await;
        assert_eq!(status, expected, "{method} {path}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn media_events_share_the_stream_and_are_told_apart() {
    let server = start(0, state()).await.unwrap();
    let mut stream = open_events(server.address(), "?operation=convert-1").await;
    let text = read_until(&mut stream, "event: completed").await;
    assert!(text.contains("event: snapshot"), "{text}");
    assert!(text.contains(r#""resource":"operation""#), "{text}");
    assert!(text.contains(r#""operation_id":"convert-1""#), "{text}");
    assert!(!text.contains(r#""resource":"download""#), "{text}");
    server.shutdown().await;
}

#[tokio::test]
async fn library_views_are_searched_paged_and_protected() {
    for (method, path) in [
        ("GET", "/api/v1/library"),
        ("GET", "/api/v1/library/2"),
        ("GET", "/api/v1/history"),
        ("GET", "/api/v1/history/2"),
        ("DELETE", "/api/v1/history/2"),
        ("GET", "/api/v1/favorites"),
        ("PUT", "/api/v1/favorites/2"),
        ("DELETE", "/api/v1/favorites/2"),
    ] {
        let (status, _) = call(method, path, &[], "").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
    let auth = ("authorization", "Bearer test-token");
    let ids = |body: &Value| -> Vec<i64> {
        body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["id"].as_i64().unwrap())
            .collect()
    };
    for (path, expected, total) in [
        ("/api/v1/library", vec![2, 1], 2),
        ("/api/v1/library?sort=name&order=asc", vec![1, 2], 2),
        ("/api/v1/library?limit=1&offset=1", vec![1], 2),
        ("/api/v1/library?q=VIDEO%202", vec![2], 1),
        ("/api/v1/library?state=queued", vec![1], 1),
        ("/api/v1/history", vec![2], 1),
        ("/api/v1/favorites", vec![], 0),
    ] {
        let (status, body) = call("GET", path, &[auth], "").await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(
            (ids(&body), body["total"].as_u64()),
            (expected, Some(total)),
            "{path}"
        );
    }
    for path in [
        "/api/v1/library?sql=drop",
        "/api/v1/library?sort=id%3BDROP",
        "/api/v1/library?limit=501",
        "/api/v1/library?period=today",
        "/api/v1/library/abc",
    ] {
        let (status, _) = call("GET", path, &[auth], "").await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
    }
    for (method, path, expected) in [
        ("GET", "/api/v1/history/2", StatusCode::OK),
        ("GET", "/api/v1/history/1", StatusCode::NOT_FOUND),
        ("PUT", "/api/v1/favorites/2", StatusCode::OK),
        ("PUT", "/api/v1/favorites/1", StatusCode::CONFLICT),
        ("DELETE", "/api/v1/favorites/9", StatusCode::NOT_FOUND),
        ("DELETE", "/api/v1/history/2", StatusCode::OK),
        (
            "DELETE",
            "/api/v1/library/2",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
    ] {
        let (status, _) = call(method, path, &[auth], "").await;
        assert_eq!(status, expected, "{method} {path}");
    }
}

#[tokio::test]
async fn refusals_are_json_uncached_and_bounded() {
    let auth = ("authorization", "Bearer test-token");
    let (status, body) = call("PATCH", "/api/v1/library", &[auth], "").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(body["error"]["code"], "method_not_allowed");
    let large = format!("{{\"url\":\"{}\"}}", "a".repeat(9 * 1024));
    let (status, _) = call(
        "POST",
        "/api/v1/downloads",
        &[auth, ("content-type", "application/json")],
        &large,
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn every_operation_documents_the_guard_refusals() {
    let (_, document) = call("GET", "/api-docs/openapi.json", &[], "").await;
    let mut operations = 0;
    for (path, item) in document["paths"].as_object().unwrap() {
        for (method, operation) in item.as_object().unwrap() {
            let responses = operation["responses"].as_object().unwrap();
            assert!(responses.contains_key("403"), "{method} {path}");
            if path != "/api/v1/health" {
                assert!(responses.contains_key("401"), "{method} {path}");
            }
            operations += 1;
        }
    }
    assert_eq!(operations, 22);
}
