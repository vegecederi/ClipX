//! The single error shape returned by every endpoint.

use axum::{
    Json,
    extract::rejection::JsonRejection,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use clipx_core::{downloads::DownloadError, media_ops::MediaError};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorDetail {
    /// Stable identifier meant for programs.
    #[schema(example = "unauthorized")]
    pub code: &'static str,
    /// Explanation meant for people.
    pub message: String,
}

#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    ForbiddenHost,
    ForbiddenOrigin,
    NotFound,
    MethodNotAllowed,
    TooManyStreams,
    /// The request body could not be read as the expected JSON.
    Body(JsonRejection),
    Download(DownloadError),
    Media(MediaError),
}

impl From<MediaError> for ApiError {
    fn from(error: MediaError) -> Self {
        Self::Media(error)
    }
}

impl From<DownloadError> for ApiError {
    fn from(error: DownloadError) -> Self {
        Self::Download(error)
    }
}

impl ApiError {
    fn parts(self) -> (StatusCode, &'static str, String) {
        use DownloadError as D;
        use StatusCode as S;
        let (status, code, message) = match self {
            Self::Unauthorized => (
                S::UNAUTHORIZED,
                "unauthorized",
                "A valid bearer token is required.",
            ),
            Self::ForbiddenHost => (
                S::FORBIDDEN,
                "forbidden_host",
                "The API only answers requests addressed to this computer.",
            ),
            Self::ForbiddenOrigin => (
                S::FORBIDDEN,
                "forbidden_origin",
                "Web pages from other origins cannot use the API.",
            ),
            Self::NotFound => (S::NOT_FOUND, "not_found", "No such endpoint."),
            Self::MethodNotAllowed => (
                S::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "This endpoint does not accept that method.",
            ),
            Self::TooManyStreams => (
                S::TOO_MANY_REQUESTS,
                "too_many_streams",
                "Too many event streams are open.",
            ),
            Self::Body(rejection) => {
                let status = match rejection.status() {
                    // Syntactically valid JSON with wrong fields is still a bad request.
                    S::UNPROCESSABLE_ENTITY => S::BAD_REQUEST,
                    other => other,
                };
                return (status, "invalid_body", rejection.body_text());
            }
            Self::Media(error) => match error {
                MediaError::InvalidRequest(why) => {
                    return (S::BAD_REQUEST, "invalid_request", why);
                }
                MediaError::Conflict(why) => return (S::CONFLICT, "conflict", why),
                MediaError::Unprocessable(why) => {
                    return (S::UNPROCESSABLE_ENTITY, "unprocessable", why);
                }
                MediaError::ForbiddenPath => (
                    S::FORBIDDEN,
                    "forbidden_path",
                    "The file does not exist or is outside the folders the API may read.",
                ),
                MediaError::NotFound => (S::NOT_FOUND, "not_found", "No such operation."),
                MediaError::Busy => (
                    S::TOO_MANY_REQUESTS,
                    "busy",
                    "Too many operations are pending; try again shortly.",
                ),
                MediaError::Unavailable => (
                    S::SERVICE_UNAVAILABLE,
                    "unavailable",
                    "The media engine is not available.",
                ),
            },
            Self::Download(error) => match error {
                D::InvalidRequest(why) => return (S::BAD_REQUEST, "invalid_request", why),
                D::Conflict(why) => return (S::CONFLICT, "conflict", why),
                D::Unprocessable(why) => return (S::UNPROCESSABLE_ENTITY, "unprocessable", why),
                D::ForbiddenDestination => (
                    S::FORBIDDEN,
                    "forbidden_destination",
                    "Only public web addresses can be downloaded.",
                ),
                D::NotFound => (S::NOT_FOUND, "not_found", "No such download."),
                D::Busy => (
                    S::TOO_MANY_REQUESTS,
                    "busy",
                    "Other lookups are in progress; try again shortly.",
                ),
                D::TimedOut => (
                    S::GATEWAY_TIMEOUT,
                    "timeout",
                    "The site took too long to answer.",
                ),
                D::Unavailable => (
                    S::SERVICE_UNAVAILABLE,
                    "unavailable",
                    "The download engine is not available.",
                ),
            },
        };
        (status, code, message.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = self.parts();
        let body = Json(ErrorBody {
            error: ErrorDetail { code, message },
        });
        if status == StatusCode::UNAUTHORIZED {
            (status, [(header::WWW_AUTHENTICATE, "Bearer")], body).into_response()
        } else {
            (status, body).into_response()
        }
    }
}
