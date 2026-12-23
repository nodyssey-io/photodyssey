//! Origin check, security headers and client address.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{Extensions, HeaderMap, HeaderName, HeaderValue, Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use super::{Problem, ProblemCode};
use crate::configuration::HttpSettings;

/// `style-src-attr` is needed by React Aria, which positions elements with inline styles.
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self'; \
     style-src-attr 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; \
     object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";

/// Refuses writes that do not come from the admin interface.
pub(super) async fn check_origin(
    State(settings): State<Arc<HttpSettings>>,
    request: Request,
    next: Next,
) -> Response {
    let safe = matches!(*request.method(), Method::GET | Method::HEAD);
    let allowed = safe
        || request
            .headers()
            .get(header::ORIGIN)
            .is_some_and(|origin| origin.as_bytes() == settings.admin_origin.as_bytes());
    if allowed {
        next.run(request).await
    } else {
        Problem::new(ProblemCode::OriginNotAllowed).into_response()
    }
}

pub(super) async fn add_headers(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let api = path == "/api" || path.starts_with("/api/");
    let hashed_asset = path.starts_with("/assets/");

    let mut response = next.run(request).await;
    let status = response.status();
    let cache_control = if api {
        "no-store"
    } else if hashed_asset && (status.is_success() || status.is_redirection()) {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let headers = response.headers_mut();
    // A handler that serves files chooses their caching itself.
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static(cache_control));
    for (name, value) in [
        (header::CONTENT_SECURITY_POLICY, CONTENT_SECURITY_POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        // Not `no-referrer`: browsers would then send `Origin: null` on our own writes.
        (header::REFERRER_POLICY, "same-origin"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

/// The address of the client: the configured header if there is one and it holds an address,
/// the peer of the connection otherwise.
pub(super) fn client_address(
    trusted_header: Option<&HeaderName>,
    headers: &HeaderMap,
    extensions: &Extensions,
) -> IpAddr {
    let forwarded = trusted_header.and_then(|name| {
        // A proxy appends to a list, so only its own entry, the last one, can be trusted.
        let value = headers.get_all(name).iter().next_back()?.to_str().ok()?;
        value.rsplit(',').next()?.trim().parse().ok()
    });
    forwarded.unwrap_or_else(|| {
        extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |info| info.0.ip())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_client_address_header_is_only_read_when_configured() {
        let name = HeaderName::from_static("x-forwarded-for");
        let mut headers = HeaderMap::new();
        headers.insert(&name, HeaderValue::from_static("203.0.113.1, 203.0.113.2"));
        let mut extensions = Extensions::new();
        extensions.insert(ConnectInfo(SocketAddr::from(([192, 0, 2, 1], 5000))));

        let ignored = client_address(None, &headers, &extensions);
        assert_eq!(ignored, IpAddr::from([192, 0, 2, 1]));
        let trusted = client_address(Some(&name), &headers, &extensions);
        assert_eq!(trusted, IpAddr::from([203, 0, 113, 2]));
    }
}
