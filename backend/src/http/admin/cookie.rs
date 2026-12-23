//! The admin session cookie.

use axum::http::{HeaderMap, HeaderValue, header};

use crate::authentication::session::{SESSION_LIFETIME, SessionToken};
use crate::configuration::HttpSettings;

fn name(settings: &HttpSettings) -> &'static str {
    if settings.insecure_cookies {
        "photodyssey_session"
    } else {
        "__Host-photodyssey_session"
    }
}

fn build(settings: &HttpSettings, value: &str, maximum_age: i64) -> Option<HeaderValue> {
    let secure = if settings.insecure_cookies {
        ""
    } else {
        "; Secure"
    };
    let cookie = format!(
        "{}={value}; Path=/; Max-Age={maximum_age}; HttpOnly; SameSite=Strict{secure}",
        name(settings)
    );
    let mut header = HeaderValue::from_str(&cookie).ok()?;
    header.set_sensitive(true);
    Some(header)
}

pub(super) fn set(settings: &HttpSettings, token: &SessionToken) -> Option<HeaderValue> {
    build(settings, token.as_str(), SESSION_LIFETIME.as_secs())
}

pub(super) fn clear(settings: &HttpSettings) -> Option<HeaderValue> {
    build(settings, "", 0)
}

pub(super) fn read(settings: &HttpSettings, headers: &HeaderMap) -> Option<SessionToken> {
    let name = name(settings);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, value)| SessionToken::from_text(value))
}
