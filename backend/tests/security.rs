//! Origin check, sign-in limiter, session expiry and the built frontend.

mod common;

use axum::http::{HeaderName, Method, StatusCode, header};
use common::{Call, ORIGIN, PASSWORD, TestApplication, sign_in_call};
use jiff::SignedDuration;
use serde_json::json;

#[tokio::test]
async fn writes_need_the_admin_origin() {
    let application = TestApplication::new().await;
    let cookie = application.sign_in().await;
    let other = format!("{ORIGIN}.evil.example");
    for origin in [None, Some("null"), Some(other.as_str())] {
        for (method, path) in [
            (Method::POST, "/api/admin/session/password"),
            (Method::DELETE, "/api/admin/session"),
            (Method::PUT, "/api/admin/account/password"),
            (Method::POST, "/api/unknown"),
        ] {
            application
                .send(Call::new(method, path).origin(origin).cookie(&cookie))
                .await
                .assert_problem(403, "origin_not_allowed");
        }
    }
    assert_eq!(application.session(&cookie).await.status, StatusCode::OK);
}

async fn fail(application: &TestApplication, call: Call) {
    application
        .send(call)
        .await
        .assert_problem(401, "invalid_credentials");
}

#[tokio::test]
async fn repeated_failures_block_the_address() {
    let application = TestApplication::new().await;
    for _ in 0..10 {
        fail(&application, sign_in_call("ada", "wrong password!")).await;
    }
    let reply = application.send(sign_in_call("ada", PASSWORD)).await;
    reply.assert_problem(429, "too_many_attempts");
    assert_eq!(reply.header(header::RETRY_AFTER), Some("901"));

    // Another address is not affected, and the block ends with the window.
    let reply = application
        .send(sign_in_call("ada", PASSWORD).peer([192, 0, 2, 2]))
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    application.advance(SignedDuration::from_mins(15));
    application.sign_in().await;
}

#[tokio::test]
async fn successful_sign_ins_are_not_limited() {
    let application = TestApplication::new().await;
    for _ in 0..12 {
        application.sign_in().await;
    }
}

#[tokio::test]
async fn an_unconfigured_address_header_is_ignored() {
    let application = TestApplication::new().await;
    for attempt in 0..10 {
        let call = sign_in_call("ada", "wrong password!")
            .header("cf-connecting-ip", &format!("203.0.113.{attempt}"))
            .header("x-forwarded-for", &format!("203.0.113.{attempt}"));
        fail(&application, call).await;
    }
    application
        .send(sign_in_call("ada", PASSWORD).header("cf-connecting-ip", "198.51.100.1"))
        .await
        .assert_problem(429, "too_many_attempts");
}

#[tokio::test]
async fn a_configured_address_header_identifies_the_client() {
    let mut settings = common::settings();
    settings.client_address_header = Some(HeaderName::from_static("cf-connecting-ip"));
    let application = TestApplication::with_settings(settings).await;
    for _ in 0..10 {
        let call = sign_in_call("ada", "wrong password!").header("cf-connecting-ip", "203.0.113.1");
        fail(&application, call).await;
    }
    application
        .send(sign_in_call("ada", PASSWORD).header("cf-connecting-ip", "203.0.113.1"))
        .await
        .assert_problem(429, "too_many_attempts");
    let reply = application
        .send(sign_in_call("ada", PASSWORD).header("cf-connecting-ip", "203.0.113.2"))
        .await;
    assert_eq!(reply.status, StatusCode::OK);
}

#[tokio::test]
async fn sessions_expire_after_thirty_days_without_use() {
    let application = TestApplication::new().await;
    let cookie = application.sign_in().await;
    application.advance(SignedDuration::from_hours(30 * 24));
    application
        .session(&cookie)
        .await
        .assert_problem(401, "authentication_required");
}

#[tokio::test]
async fn sessions_in_use_are_renewed_at_most_once_a_day() {
    let application = TestApplication::new().await;
    let cookie = application.sign_in().await;

    application.advance(SignedDuration::from_hours(23));
    let reply = application.session(&cookie).await;
    assert_eq!(reply.json()["expiresAt"], "2027-01-22T10:00:00Z");
    assert!(!reply.headers.contains_key(header::SET_COOKIE));

    application.advance(SignedDuration::from_hours(1));
    let reply = application.session(&cookie).await;
    assert_eq!(reply.json()["expiresAt"], "2027-01-23T10:00:00Z");
    assert_eq!(reply.cookie(), cookie);
    assert!(
        reply
            .header(header::SET_COOKIE)
            .unwrap()
            .contains("Max-Age=2592000")
    );
    let reply = application.session(&cookie).await;
    assert!(!reply.headers.contains_key(header::SET_COOKIE));

    // Past the first expiry, but within the renewed one.
    application.advance(SignedDuration::from_hours(29 * 24 + 12));
    assert_eq!(application.session(&cookie).await.status, StatusCode::OK);
}

#[tokio::test]
async fn a_renewing_request_that_fails_still_renews_the_cookie() {
    let application = TestApplication::new().await;
    let cookie = application.sign_in().await;
    application.advance(SignedDuration::from_hours(48));
    let reply = application
        .send(
            Call::new(Method::PUT, "/api/admin/account/preferences")
                .cookie(&cookie)
                .json(&json!({})),
        )
        .await;
    reply.assert_problem(422, "invalid_preferences");
    assert_eq!(reply.cookie(), cookie);
}

#[tokio::test]
async fn the_built_frontend_is_served() {
    let directory = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(directory.path().join("assets")).unwrap();
    std::fs::write(directory.path().join("index.html"), "<p>application</p>").unwrap();
    std::fs::write(directory.path().join("assets/index-4f2a.js"), "run()").unwrap();
    std::fs::write(directory.path().join("favicon.svg"), "<svg/>").unwrap();
    let mut settings = common::settings();
    settings.frontend_directory = Some(directory.path().to_owned());
    let application = TestApplication::with_settings(settings).await;

    for path in ["/", "/index.html", "/settings", "/a/deep/link?with=query"] {
        let reply = application.get(path).await;
        assert_eq!(reply.status, StatusCode::OK, "{path}");
        assert_eq!(reply.text, "<p>application</p>", "{path}");
        assert_eq!(reply.header(header::CACHE_CONTROL), Some("no-cache"));
        assert!(reply.headers.contains_key(header::CONTENT_SECURITY_POLICY));
    }
    let asset = application.get("/assets/index-4f2a.js").await;
    assert_eq!(asset.text, "run()");
    assert_eq!(
        asset.header(header::CACHE_CONTROL),
        Some("public, max-age=31536000, immutable")
    );
    let favicon = application.get("/favicon.svg").await;
    assert_eq!(favicon.header(header::CACHE_CONTROL), Some("no-cache"));

    let missing = application.get("/assets/gone.js").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.header(header::CACHE_CONTROL), Some("no-cache"));
    let escape = application.get("/assets/%2e%2e/%2e%2e/etc/passwd").await;
    assert!(!escape.text.contains("root:"));

    application
        .get("/api/unknown")
        .await
        .assert_problem(404, "not_found");
}

#[tokio::test]
async fn without_a_frontend_other_paths_are_not_found() {
    let application = TestApplication::new().await;
    application
        .get("/settings")
        .await
        .assert_problem(404, "not_found");
}
