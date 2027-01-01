//! Health and application information.

use crate::error::ErrorBody;
use axum::Json;
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct Health {
    #[schema(example = "ok")]
    pub status: &'static str,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AppInfo {
    #[schema(example = "ClipX")]
    pub name: &'static str,
    /// Version as shown to users.
    pub version: String,
    /// Full semantic version.
    pub semver: &'static str,
    #[schema(example = "v1")]
    pub api_version: &'static str,
    #[schema(example = "linux")]
    pub os: &'static str,
    #[schema(example = "x86_64")]
    pub arch: &'static str,
}

/// Reports that the server is up.
#[utoipa::path(
    get,
    path = "/api/v1/health",
    tag = "system",
    responses((status = 200, description = "The server is running", body = Health))
)]
pub async fn health() -> Json<Health> {
    Json(Health { status: "ok" })
}

/// Describes the running application.
#[utoipa::path(
    get,
    path = "/api/v1/info",
    tag = "system",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "Application information", body = AppInfo),
        (status = 401, description = "Missing or wrong token", body = ErrorBody),
    )
)]
pub async fn info() -> Json<AppInfo> {
    Json(AppInfo {
        name: clipx_core::APP_NAME,
        version: clipx_core::app_version_public(),
        semver: clipx_core::APP_VERSION_SEMVER,
        api_version: "v1",
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
    })
}
