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

/// The host and port of an origin or a `Host` header, without the default port.
fn authority(text: &str, scheme_port: &str) -> String {
    let text = text.to_ascii_lowercase();
    text.strip_suffix(scheme_port)
        .map_or_else(|| text.clone(), str::to_owned)
}

fn origin_authority(origin: &str) -> &str {
    origin.split_once("://").map_or(origin, |(_, rest)| rest)
}

/// Whether the request was sent to the admin host. What a proxy says in other headers is
/// ignored.
fn to_admin_host(settings: &HttpSettings, request: &Request) -> bool {
    let port = if settings.admin_origin.starts_with("https:") {
        ":443"
    } else {
        ":80"
    };
    let admin = origin_authority(&settings.admin_origin);
    let mut hosts = request.headers().get_all(header::HOST).iter();
    let host = hosts.next().map(|value| value.to_str().unwrap_or_default());
    if hosts.next().is_some() {
        return false;
    }
    // HTTP/2 gives the authority in the address; a `Host` header must then agree.
    let requested = request
        .uri()
        .authority()
        .map(axum::http::uri::Authority::as_str);
    let mut named = requested.into_iter().chain(host).peekable();
    named.peek().is_some() && named.all(|name| authority(name, port) == admin)
}

/// When share links have a host name of their own, keeps admin routes and pages on the
/// admin host.
pub(super) async fn separate_hosts(
    State(settings): State<Arc<HttpSettings>>,
    request: Request,
    next: Next,
) -> Response {
    if origin_authority(&settings.share_origin) != origin_authority(&settings.admin_origin)
        && !to_admin_host(&settings, &request)
    {
        let path = request.uri().path();
        let admin_route = path == "/api/admin" || path.starts_with("/api/admin/");
        let open = ["/api/", "/share/", "/assets/"]
            .iter()
            .any(|prefix| path.starts_with(prefix));
        if admin_route || !open {
            return Problem::new(ProblemCode::NotFound).into_response();
        }
    }
    next.run(request).await
}

/// Whether the path is the one that exchanges the secret of a share link.
fn opens_share_session(path: &str) -> bool {
    path.strip_prefix("/api/guest/")
        .and_then(|rest| rest.strip_suffix("/session"))
        .is_some_and(|link| !link.is_empty() && !link.contains('/'))
}

/// Refuses writes that do not come from the admin interface, or from the share pages for
/// the only write of guests.
pub(super) async fn check_origin(
    State(settings): State<Arc<HttpSettings>>,
    request: Request,
    next: Next,
) -> Response {
    let safe = matches!(*request.method(), Method::GET | Method::HEAD);
    let guest = opens_share_session(request.uri().path());
    let allowed = safe
        || request.headers().get(header::ORIGIN).is_some_and(|origin| {
            origin.as_bytes() == settings.admin_origin.as_bytes()
                || guest && origin.as_bytes() == settings.share_origin.as_bytes()
        });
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
    let unlisted = path.starts_with("/api/guest/") || path.starts_with("/share/");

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
    if unlisted {
        headers.insert(
            HeaderName::from_static("x-robots-tag"),
            HeaderValue::from_static("noindex, nofollow"),
        );
    }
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
