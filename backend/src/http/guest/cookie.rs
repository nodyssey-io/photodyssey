//! The guest session cookie: one for each link, sent only to the routes of that link.

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::authentication::session::{SESSION_LIFETIME, SessionToken};
use crate::configuration::HttpSettings;
use crate::domain::ShareLinkIdentifier;
use crate::http::{Problem, ProblemCode};

fn name(settings: &HttpSettings, link: ShareLinkIdentifier) -> String {
    let prefix = if settings.insecure_cookies {
        ""
    } else {
        "__Secure-"
    };
    format!("{prefix}photodyssey_share_{link}")
}

fn build(
    settings: &HttpSettings,
    link: ShareLinkIdentifier,
    token: &SessionToken,
) -> Option<HeaderValue> {
    let secure = if settings.insecure_cookies {
        ""
    } else {
        "; Secure"
    };
    let cookie = format!(
        "{}={}; Path=/api/guest/{link}; Max-Age={}; HttpOnly; SameSite=Strict{secure}",
        name(settings, link),
        token.as_str(),
        SESSION_LIFETIME.as_secs()
    );
    let mut header = HeaderValue::from_str(&cookie).ok()?;
    header.set_sensitive(true);
    Some(header)
}

/// Adds the cookie of a session to a response.
pub(super) fn append(
    mut response: Response,
    settings: &HttpSettings,
    link: ShareLinkIdentifier,
    token: &SessionToken,
) -> Response {
    match build(settings, link, token) {
        Some(cookie) => {
            response.headers_mut().append(header::SET_COOKIE, cookie);
            response
        }
        None => Problem::new(ProblemCode::InternalError).into_response(),
    }
}

/// The answer to a session that was just opened.
pub(in crate::http) fn opened(
    settings: &HttpSettings,
    link: ShareLinkIdentifier,
    token: &SessionToken,
) -> Response {
    append(
        StatusCode::NO_CONTENT.into_response(),
        settings,
        link,
        token,
    )
}

pub(super) fn read(
    settings: &HttpSettings,
    link: ShareLinkIdentifier,
    headers: &HeaderMap,
) -> Option<SessionToken> {
    let name = name(settings, link);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, value)| SessionToken::from_text(value))
}
