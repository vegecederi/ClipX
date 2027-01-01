//! Route assembly and the OpenAPI document.

pub mod downloads;
pub mod events;
pub mod library;
pub mod media;
pub mod system;

use crate::{auth, error::ApiError};
use axum::{
    Router,
    extract::{DefaultBodyLimit, Request},
    http::{HeaderValue, header},
    middleware::{self, Next},
    response::Response,
};
use clipx_core::{downloads::Downloads, media_ops::MediaOperations};
use std::sync::{Arc, PoisonError, RwLock};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use utoipa::{
    Modify, OpenApi,
    openapi::{
        Content, Ref, ResponseBuilder,
        security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    },
};
use utoipa_axum::{router::OpenApiRouter, routes};
use utoipa_swagger_ui::SwaggerUi;

/// The largest request body any endpoint accepts.
const BODY_LIMIT: usize = 8 * 1024;

async fn private_responses(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

pub const OPENAPI_PATH: &str = "/api-docs/openapi.json";
pub const SWAGGER_PATH: &str = "/swagger-ui";

/// What handlers can reach. Cheap to clone; clones share the token.
#[derive(Clone)]
pub struct ApiState {
    token: Arc<RwLock<Arc<str>>>,
    downloads: Arc<dyn Downloads>,
    media: Arc<dyn MediaOperations>,
    streams: Arc<Semaphore>,
    close_streams: Arc<watch::Sender<()>>,
}

impl ApiState {
    pub fn new(
        token: impl Into<Arc<str>>,
        downloads: Arc<dyn Downloads>,
        media: Arc<dyn MediaOperations>,
    ) -> Self {
        Self {
            token: Arc::new(RwLock::new(token.into())),
            downloads,
            media,
            streams: Arc::new(Semaphore::new(events::MAX_STREAMS)),
            close_streams: Arc::new(watch::Sender::new(())),
        }
    }

    pub(crate) fn downloads(&self) -> &dyn Downloads {
        &*self.downloads
    }

    pub(crate) fn media(&self) -> &dyn MediaOperations {
        &*self.media
    }

    /// A slot for one event stream, or `None` when all are taken.
    pub(crate) fn stream_slot(&self) -> Option<OwnedSemaphorePermit> {
        self.streams.clone().try_acquire_owned().ok()
    }

    /// Notified when open event streams must end.
    pub(crate) fn closing(&self) -> watch::Receiver<()> {
        self.close_streams.subscribe()
    }

    /// Ends every open event stream: they outlive the request that was authenticated.
    pub(crate) fn close_streams(&self) {
        self.close_streams.send_replace(());
    }

    pub(crate) fn token(&self) -> Arc<str> {
        self.token
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn set_token(&self, token: impl Into<Arc<str>>) {
        let token = token.into();
        let mut current = self.token.write().unwrap_or_else(PoisonError::into_inner);
        if *current != token {
            *current = token;
            self.close_streams();
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "ClipX API",
        description = "Local REST API of the ClipX desktop application, served only on \
            127.0.0.1. Send the token from Settings → API as `Authorization: Bearer \
            <token>`. Errors are `{\"error\": {\"code\", \"message\"}}`. Request bodies \
            are limited to 8 KiB."
    ),
    modifiers(&BearerAuth),
    tags(
        (name = "system", description = "Health and application information"),
        (name = "downloads", description = "The same download queue the application shows"),
        (name = "events", description = "Live changes to downloads and media operations"),
        (name = "library", description = "Library records, history and favorites"),
        (name = "media", description = "Conversion, compression and trimming of local files")
    )
)]
struct ApiDoc;

struct BearerAuth;

impl Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        openapi.info.version = clipx_core::APP_VERSION_SEMVER.to_owned();
        openapi
            .components
            .get_or_insert_default()
            .add_security_scheme(
                "bearer",
                SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
            );
    }
}

/// Documents the answers that the guards in front of every handler can give.
struct CommonErrors;

impl Modify for CommonErrors {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        for item in openapi.paths.paths.values_mut() {
            let operations = [
                &mut item.get,
                &mut item.put,
                &mut item.post,
                &mut item.delete,
            ];
            for operation in operations.into_iter().flatten() {
                let mut add = |status: &str, why: &str| {
                    operation
                        .responses
                        .responses
                        .entry(status.to_owned())
                        .or_insert_with(|| {
                            ResponseBuilder::new()
                                .description(why)
                                .content(
                                    "application/json",
                                    Content::new(Some(Ref::from_schema_name("ErrorBody"))),
                                )
                                .build()
                                .into()
                        });
                };
                add("403", "Foreign `Host` or `Origin` header");
                if operation.security.is_some() {
                    add("401", "Missing or wrong token");
                }
                if operation.parameters.is_some() {
                    add("400", "Invalid parameter");
                }
                if operation.request_body.is_some() {
                    add("400", "Invalid body");
                    add("413", "Body over 8 KiB");
                    add("415", "Body is not `application/json`");
                }
            }
        }
    }
}

/// Endpoints anyone on this computer may call.
fn public() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new().routes(routes!(system::health))
}

/// Endpoints that require the token. Future resources are mounted here.
fn protected() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .routes(routes!(system::info))
        .merge(downloads::router())
        .merge(events::router())
        .merge(library::router())
        .merge(media::router())
}

/// The complete application, without a listener.
pub fn router(state: ApiState) -> Router {
    let protected = protected().route_layer(middleware::from_fn_with_state(
        state.clone(),
        auth::require_token,
    ));
    let (router, mut openapi) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .merge(public())
        .merge(protected)
        .split_for_parts();
    // Only now are the paths there to be completed.
    CommonErrors.modify(&mut openapi);
    router
        .with_state(state)
        .merge(SwaggerUi::new(SWAGGER_PATH).url(OPENAPI_PATH, openapi))
        .fallback(|| async { ApiError::NotFound })
        .method_not_allowed_fallback(|| async { ApiError::MethodNotAllowed })
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(middleware::from_fn(auth::require_local_host))
        .layer(middleware::from_fn(private_responses))
}
