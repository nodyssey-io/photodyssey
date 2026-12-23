use axum::extract::{Request, State};
use axum::http::{Extensions, HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::super::problem::JsonBody;
use super::super::security::client_address;
use super::super::{ApplicationState, Problem, ProblemCode};
use super::account::AccountView;
use super::cookie;
use crate::authentication::IdentityProvider;
use crate::authentication::password::PasswordCredentials;
use crate::authentication::session::{ActiveSession, OpenedSession};
use crate::domain::Account;

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct AdminSession {
    account: AccountView,
    #[schema(format = DateTime)]
    expires_at: String,
}

impl AdminSession {
    fn new(account: &Account, expires_at: Timestamp) -> Self {
        Self {
            account: AccountView::from(account),
            expires_at: expires_at.to_string(),
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct PasswordSignInRequest {
    username: String,
    password: String,
}

fn with_cookie(mut response: Response, cookie: Option<HeaderValue>) -> Response {
    match cookie {
        Some(cookie) => {
            response.headers_mut().append(header::SET_COOKIE, cookie);
            response
        }
        None => Problem::new(ProblemCode::InternalError).into_response(),
    }
}

/// Resumes the session of the request, and refuses the request without one.
pub(super) async fn require_session(
    State(state): State<ApplicationState>,
    mut request: Request,
    next: Next,
) -> Result<Response, Problem> {
    let token = cookie::read(&state.settings, request.headers())
        .ok_or(ProblemCode::AuthenticationRequired)?;
    let session = state
        .sessions
        .resume(&token)
        .await?
        .ok_or(ProblemCode::AuthenticationRequired)?;
    let renewed_cookie = session
        .renewed
        .then(|| cookie::set(&state.settings, &token));
    request.extensions_mut().insert(session);
    let response = next.run(request).await;
    Ok(match renewed_cookie {
        Some(cookie) => with_cookie(response, cookie),
        None => response,
    })
}

#[utoipa::path(
    post,
    path = "/api/admin/session/password",
    operation_id = "signInWithPassword",
    request_body = PasswordSignInRequest,
    responses(
        (status = OK, body = AdminSession, headers(("Set-Cookie" = String, description = "Session cookie"))),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, body = Problem, content_type = "application/problem+json",
         headers(("Retry-After" = u64, description = "Seconds to wait"))),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn sign_in_with_password(
    State(state): State<ApplicationState>,
    headers: HeaderMap,
    extensions: Extensions,
    JsonBody(body): JsonBody<PasswordSignInRequest>,
) -> Result<Response, Problem> {
    let address = client_address(
        state.settings.client_address_header.as_ref(),
        &headers,
        &extensions,
    );
    let attempt = state
        .limiter
        .attempt(address, &body.username)
        .map_err(Problem::too_many_attempts)?;
    let identity = state
        .password_provider
        .prove(PasswordCredentials {
            username: body.username,
            password: body.password,
        })
        .await
        .inspect_err(|_| tracing::warn!(%address, "password sign-in failed"))?;
    let OpenedSession {
        token,
        account,
        expires_at,
    } = state.sessions.open(&identity).await?;
    attempt.succeeded();
    Ok(with_cookie(
        Json(AdminSession::new(&account, expires_at)).into_response(),
        cookie::set(&state.settings, &token),
    ))
}

#[utoipa::path(
    get,
    path = "/api/admin/session",
    operation_id = "getAdminSession",
    responses(
        (status = OK, body = AdminSession),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_admin_session(
    Extension(session): Extension<ActiveSession>,
) -> Json<AdminSession> {
    Json(AdminSession::new(&session.account, session.expires_at))
}

#[utoipa::path(
    delete,
    path = "/api/admin/session",
    operation_id = "signOut",
    responses(
        (status = NO_CONTENT, headers(("Set-Cookie" = String, description = "Cleared cookie"))),
        (status = FORBIDDEN, body = Problem, content_type = "application/problem+json"),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn sign_out(
    State(state): State<ApplicationState>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    if let Some(token) = cookie::read(&state.settings, &headers) {
        state.sessions.end(&token).await?;
    }
    Ok(with_cookie(
        StatusCode::NO_CONTENT.into_response(),
        cookie::clear(&state.settings),
    ))
}
