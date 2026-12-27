//! One test or more for each row of the HTTP contract.

mod common;

use axum::http::{Method, StatusCode, header};
use common::{COOKIE_NAME, Call, PASSWORD, TestApplication, sign_in_call};
use serde_json::{Value, json};

const PREFERENCES: &str = "/api/admin/account/preferences";
const PASSWORD_PATH: &str = "/api/admin/account/password";
const SESSION: &str = "/api/admin/session";

#[tokio::test]
async fn health() {
    let application = TestApplication::new().await;
    let reply = application.get("/api/health").await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), json!({ "status": "ok" }));
    assert_eq!(reply.header(header::CACHE_CONTROL), Some("no-store"));
    assert_eq!(
        reply.header(header::X_CONTENT_TYPE_OPTIONS),
        Some("nosniff")
    );
    assert_eq!(reply.header(header::REFERRER_POLICY), Some("same-origin"));
    assert!(
        reply
            .header(header::CONTENT_SECURITY_POLICY)
            .unwrap()
            .contains("frame-ancestors 'none'")
    );
}

#[tokio::test]
async fn identity_providers_are_public() {
    let application = TestApplication::new().await;
    let reply = application.get("/api/admin/identity-providers").await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        reply.json(),
        json!({ "identityProviders": [{ "kind": "password" }] })
    );
}

#[tokio::test]
async fn signing_in_returns_the_session_and_sets_the_cookie() {
    let application = TestApplication::new().await;
    let reply = application.send(sign_in_call("ADA", PASSWORD)).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    assert_eq!(reply.header(header::CACHE_CONTROL), Some("no-store"));

    let body = reply.json();
    assert_eq!(body["expiresAt"], "2027-01-22T10:00:00Z");
    let identifier = body["account"]["identifier"].as_str().unwrap();
    assert_eq!(
        uuid::Uuid::parse_str(identifier).unwrap().get_version_num(),
        4
    );
    assert_eq!(body["account"]["username"], "ada");
    assert_eq!(body["account"]["displayName"], "Ada Lovelace");
    assert_eq!(
        body["account"]["preferences"],
        json!({ "language": null, "regionalFormat": null, "firstDayOfWeek": null })
    );

    let cookie = reply.header(header::SET_COOKIE).unwrap();
    assert!(cookie.starts_with(&format!("{COOKIE_NAME}=")));
    let mut attributes: Vec<&str> = cookie.split("; ").skip(1).collect();
    attributes.sort_unstable();
    assert_eq!(
        attributes,
        [
            "HttpOnly",
            "Max-Age=2592000",
            "Path=/",
            "SameSite=Strict",
            "Secure"
        ]
    );
}

#[tokio::test]
async fn development_cookies_are_not_secure() {
    let mut settings = common::settings();
    settings.insecure_cookies = true;
    let application = TestApplication::with_settings(settings).await;
    let reply = application.send(sign_in_call("ada", PASSWORD)).await;
    let cookie = reply.header(header::SET_COOKIE).unwrap();
    assert!(cookie.starts_with("photodyssey_session="));
    assert!(!cookie.contains("Secure"));
    assert_eq!(
        application.session(&reply.cookie()).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn wrong_password_and_unknown_username_get_the_same_answer() {
    let application = TestApplication::new().await;
    let wrong = application
        .send(sign_in_call("ada", "wrong password!"))
        .await;
    let unknown = application.send(sign_in_call("grace", PASSWORD)).await;
    wrong.assert_problem(401, "invalid_credentials");
    unknown.assert_problem(401, "invalid_credentials");
    assert_eq!(wrong.text, unknown.text);
    assert!(!unknown.headers.contains_key(header::SET_COOKIE));
}

#[tokio::test]
async fn the_session_requires_authentication() {
    let application = TestApplication::new().await;
    application
        .get(SESSION)
        .await
        .assert_problem(401, "authentication_required");
    application
        .session(&format!("{COOKIE_NAME}=forged"))
        .await
        .assert_problem(401, "authentication_required");

    let cookie = application.sign_in().await;
    let reply = application.session(&format!("other=1; {cookie}")).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["account"]["username"], "ada");
}

#[tokio::test]
async fn signing_out_ends_the_session_and_clears_the_cookie() {
    let application = TestApplication::new().await;
    let cookie = application.sign_in().await;
    for call in [
        Call::new(Method::DELETE, SESSION).cookie(&cookie),
        // Still 204 without a session.
        Call::new(Method::DELETE, SESSION),
    ] {
        let reply = application.send(call).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT);
        let cleared = reply.header(header::SET_COOKIE).unwrap();
        assert!(cleared.starts_with(&format!("{COOKIE_NAME}=;")));
        assert!(cleared.contains("Max-Age=0") && cleared.contains("Secure"));
    }
    application
        .session(&cookie)
        .await
        .assert_problem(401, "authentication_required");
}

#[tokio::test]
async fn preferences_are_saved() {
    let application = TestApplication::new().await;
    let cookie = application.sign_in().await;
    let preferences =
        json!({ "language": "fr", "regionalFormat": "en-GB", "firstDayOfWeek": "sunday" });
    let reply = application
        .send(
            Call::new(Method::PUT, PREFERENCES)
                .cookie(&cookie)
                .json(&preferences),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    assert_eq!(reply.json(), preferences);
    assert_eq!(
        application.session(&cookie).await.json()["account"]["preferences"],
        preferences
    );

    let cleared = json!({ "language": null, "regionalFormat": null, "firstDayOfWeek": null });
    let reply = application
        .send(
            Call::new(Method::PUT, PREFERENCES)
                .cookie(&cookie)
                .json(&cleared),
        )
        .await;
    assert_eq!(reply.json(), cleared);
}

#[tokio::test]
async fn invalid_preferences_are_refused() {
    let application = TestApplication::new().await;
    let cookie = application.sign_in().await;
    let valid = json!({ "language": "fr", "regionalFormat": null, "firstDayOfWeek": null });
    let with = |field: &str, value: Value| {
        let mut body = valid.clone();
        body[field] = value;
        body
    };
    for body in [
        with("language", json!("de")),
        with("regionalFormat", json!("fr_FR")),
        with("firstDayOfWeek", json!("Monday")),
        with("language", json!(3)),
        json!({ "language": "fr" }),
    ] {
        application
            .send(
                Call::new(Method::PUT, PREFERENCES)
                    .cookie(&cookie)
                    .json(&body),
            )
            .await
            .assert_problem(422, "invalid_preferences");
    }
    application
        .send(Call::new(Method::PUT, PREFERENCES).json(&valid))
        .await
        .assert_problem(401, "authentication_required");
}

fn change_password(cookie: &str, current: &str, new: &str) -> Call {
    Call::new(Method::PUT, PASSWORD_PATH)
        .cookie(cookie)
        .json(&json!({ "currentPassword": current, "newPassword": new }))
}

#[tokio::test]
async fn changing_the_password_ends_the_other_sessions() {
    let application = TestApplication::new().await;
    let kept = application.sign_in().await;
    let other = application.sign_in().await;
    let new_password = "another long password";

    let reply = application
        .send(change_password(&kept, PASSWORD, new_password))
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    assert_eq!(application.session(&kept).await.status, StatusCode::OK);
    application
        .session(&other)
        .await
        .assert_problem(401, "authentication_required");
    application
        .send(sign_in_call("ada", PASSWORD))
        .await
        .assert_problem(401, "invalid_credentials");
    let reply = application.send(sign_in_call("ada", new_password)).await;
    assert_eq!(reply.status, StatusCode::OK);
}

#[tokio::test]
async fn password_changes_are_checked() {
    let application = TestApplication::new().await;
    let cookie = application.sign_in().await;
    application
        .send(change_password("", PASSWORD, "another long password"))
        .await
        .assert_problem(401, "authentication_required");
    application
        .send(change_password(
            &cookie,
            "wrong password!",
            "another long password",
        ))
        .await
        .assert_problem(403, "invalid_current_password");
    application
        .send(change_password(&cookie, PASSWORD, "elevenchars"))
        .await
        .assert_problem(422, "password_too_short");
    application.sign_in().await;
}

#[tokio::test]
async fn resetting_the_password_ends_every_session() {
    let application = TestApplication::new().await;
    let cookie = application.sign_in().await;
    application
        .accounts
        .reset_password("Ada", "a brand new password".to_owned())
        .await
        .unwrap();
    application
        .session(&cookie)
        .await
        .assert_problem(401, "authentication_required");
    let reply = application
        .send(sign_in_call("ada", "a brand new password"))
        .await;
    assert_eq!(reply.status, StatusCode::OK);
}

#[tokio::test]
async fn usernames_are_unique_ignoring_case() {
    let application = TestApplication::new().await;
    let error = application
        .accounts
        .create("ADA", "Another", PASSWORD.to_owned())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("already taken"), "{error}");
}

#[tokio::test]
async fn unknown_paths_and_methods_are_not_found() {
    let application = TestApplication::new().await;
    for path in ["/api", "/api/", "/api/unknown", "/api/admin/unknown/deeper"] {
        application.get(path).await.assert_problem(404, "not_found");
    }
    for path in ["/api/health", SESSION, "/api/unknown"] {
        application
            .send(Call::new(Method::PATCH, path))
            .await
            .assert_problem(404, "not_found");
    }
}

#[tokio::test]
async fn malformed_requests_are_refused() {
    let application = TestApplication::new().await;
    let path = "/api/admin/session/password";
    let oversized = json!({ "username": "a".repeat(20_000), "password": "p" }).to_string();
    for call in [
        Call::new(Method::POST, path).raw_json("{"),
        Call::new(Method::POST, path).raw_json(r#"{"username":"ada"}"#),
        Call::new(Method::POST, path).raw_json(&oversized),
        Call::new(Method::POST, path),
    ] {
        application
            .send(call)
            .await
            .assert_problem(400, "malformed_request");
    }
}

#[test]
fn every_reference_of_the_openapi_document_resolves() {
    fn references<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
        match value {
            Value::Object(fields) => {
                for (name, field) in fields {
                    match field.as_str() {
                        Some(target) if name == "$ref" => found.push(target),
                        _ => references(field, found),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| references(item, found)),
            _ => {}
        }
    }
    let document = serde_json::to_value(photodyssey::http::openapi_document()).unwrap();
    let mut found = Vec::new();
    references(&document, &mut found);
    assert_ne!(found, [] as [&str; 0]);
    let dangling: Vec<&str> = found
        .into_iter()
        .filter(|target| {
            target
                .strip_prefix('#')
                .and_then(|pointer| document.pointer(pointer))
                .is_none()
        })
        .collect();
    assert!(dangling.is_empty(), "{dangling:?}");
}

#[test]
fn the_openapi_document_names_the_operations_of_the_contract() {
    let document = serde_json::to_value(photodyssey::http::openapi_document()).unwrap();
    let mut operations: Vec<&str> = document["paths"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|path| path.as_object().unwrap().values())
        .map(|operation| operation["operationId"].as_str().unwrap())
        .collect();
    operations.sort_unstable();
    assert_eq!(
        operations,
        [
            "addSourceDirectory",
            "applyMediaOperation",
            "changePassword",
            "createRef",
            "createRefType",
            "createShareLink",
            "deleteRef",
            "deleteRefType",
            "getAdminSession",
            "getDateTree",
            "getFolderTree",
            "getGuestDateTree",
            "getGuestMediaImage",
            "getGuestMediaItem",
            "getGuestMediaOriginal",
            "getGuestMediaVideo",
            "getGuestMediaVideoStatus",
            "getGuestRef",
            "getGuestTimeline",
            "getGuestTimelineMonth",
            "getHealth",
            "getIndexingStatus",
            "getMediaImage",
            "getMediaItem",
            "getMediaOriginal",
            "getMediaVideo",
            "getMediaVideoStatus",
            "getRef",
            "getRefCounts",
            "getShare",
            "getTimeline",
            "getTimelineMonth",
            "listDirectoryEntries",
            "listGuestRefChildren",
            "listGuestRefTypes",
            "listGuestRefs",
            "listGuestViewRefs",
            "listIdentityProviders",
            "listIndexingFailures",
            "listRefBacklinks",
            "listRefChildren",
            "listRefTypes",
            "listRefs",
            "listShareLinks",
            "listSourceDirectories",
            "mergeRef",
            "openSharePreview",
            "openShareSession",
            "previewShare",
            "previewText",
            "removeSourceDirectory",
            "replaceShareAddress",
            "revokeShareLink",
            "scanSourceDirectory",
            "setMediaSharing",
            "setRefDisplay",
            "signInWithPassword",
            "signOut",
            "suggestRefs",
            "summarizeSelection",
            "undoMediaOperation",
            "updateAccountPreferences",
            "updateCaption",
            "updateIndexingStatus",
            "updateRef",
            "updateRefType",
            "updateShareLink",
        ]
    );
}
