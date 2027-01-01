//! Request guards.

use crate::{ApiState, error::ApiError};
use axum::{
    extract::{Request, State},
    http::header,
    middleware::Next,
    response::Response,
};
use subtle::ConstantTimeEq;
use tokio::sync::watch;

/// Notified when the credential that let a request in stops being valid.
#[derive(Clone)]
pub(crate) struct Revocation(pub watch::Receiver<()>);

/// Requires `Authorization: Bearer <token>`.
pub async fn require_token(
    State(state): State<ApiState>,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    // Subscribed before the token is read, so no revocation can fall in between.
    let revocation = Revocation(state.closing());
    request.extensions_mut().insert(revocation);
    let presented = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, token)| token);
    match presented {
        // Compared in constant time so that response timing reveals nothing.
        Some(token) if bool::from(token.as_bytes().ct_eq(state.token().as_bytes())) => {
            Ok(next.run(request).await)
        }
        _ => Err(ApiError::Unauthorized),
    }
}

/// Rejects requests whose `Host` is not a loopback name. Without this, a web page could
/// point its own domain at `127.0.0.1` (DNS rebinding) and reach the server.
///
/// Browsers also send `Origin`; it must then be the server itself, as with Swagger UI.
/// No CORS headers are sent, so pages of other origins cannot read responses either.
pub async fn require_local_host(request: Request, next: Next) -> Result<Response, ApiError> {
    let headers = request.headers();
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .filter(|host| is_loopback_host(host))
        .ok_or(ApiError::ForbiddenHost)?;
    let foreign = headers.get(header::ORIGIN).is_some_and(|origin| {
        origin
            .to_str()
            .ok()
            .and_then(|origin| origin.strip_prefix("http://"))
            .is_none_or(|authority| !authority.eq_ignore_ascii_case(host))
    });
    if foreign {
        return Err(ApiError::ForbiddenOrigin);
    }
    Ok(next.run(request).await)
}

fn is_loopback_host(host: &str) -> bool {
    // Strip the port, keeping the brackets of an IPv6 literal intact.
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    };
    name.eq_ignore_ascii_case("localhost") || name == "127.0.0.1" || name == "[::1]"
}

#[cfg(test)]
mod tests {
    use super::is_loopback_host;

    #[test]
    fn only_loopback_hosts_are_accepted() {
        for host in [
            "127.0.0.1",
            "127.0.0.1:8765",
            "LocalHost:80",
            "[::1]",
            "[::1]:8765",
        ] {
            assert!(is_loopback_host(host), "{host}");
        }
        for host in [
            "",
            "example.com",
            "127.0.0.1.example.com:8765",
            "192.168.0.2:8765",
        ] {
            assert!(!is_loopback_host(host), "{host}");
        }
    }
}
