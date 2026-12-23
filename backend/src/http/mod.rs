//! HTTP layer: routes, errors, security and the built frontend.

mod admin;
mod frontend;
mod guest;
mod problem;
mod security;

use axum::extract::{DefaultBodyLimit, FromRef};
use axum::routing::any;
use axum::{Json, Router, middleware};
use serde::Serialize;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::compression::predicate::{Predicate as _, SizeAbove};
use utoipa::{OpenApi, ToSchema};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::authentication::AuthenticationError;
use crate::authentication::limiter::SignInLimiter;
use crate::authentication::password::{PasswordHashing, PasswordProvider};
use crate::authentication::session::Sessions;
use crate::authentication::share::ShareSessions;
use crate::configuration::HttpSettings;
use crate::domain::Clock;
use crate::services::{Accounts, Annotations, Library, Sharing};
use crate::storage::Database;
use crate::visibility::GuestLibrary;

pub use problem::{Problem, ProblemCode};

/// Requests of this API are small; anything larger is refused.
const MAXIMUM_BODY_BYTES: usize = 16 * 1024;

#[derive(Clone)]
struct ApplicationState {
    settings: std::sync::Arc<HttpSettings>,
    accounts: Accounts,
    sessions: Sessions,
    password_provider: PasswordProvider,
    limiter: SignInLimiter,
    library: Library,
    annotations: Annotations,
    guests: GuestLibrary,
    sharing: Sharing,
    share_sessions: ShareSessions,
}

impl FromRef<ApplicationState> for Sessions {
    fn from_ref(state: &ApplicationState) -> Self {
        state.sessions.clone()
    }
}

#[derive(OpenApi)]
#[openapi(
    info(title = "Photodyssey", license(name = "Proprietary")),
    // Only named by a path parameter, which does not register its schema.
    components(schemas(admin::ImageSizeName))
)]
struct ApiDescription;

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct HealthStatus {
    status: HealthState,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
enum HealthState {
    Ok,
}

#[utoipa::path(
    get,
    path = "/api/health",
    operation_id = "getHealth",
    responses(
        (status = OK, body = HealthStatus),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
async fn get_health() -> Json<HealthStatus> {
    Json(HealthStatus {
        status: HealthState::Ok,
    })
}

fn api_routes(state: &ApplicationState) -> OpenApiRouter<ApplicationState> {
    OpenApiRouter::with_openapi(ApiDescription::openapi())
        .routes(routes!(get_health))
        .merge(admin::routes(state))
        .merge(guest::routes(state))
}

/// The whole application, ready to be served.
pub fn application(
    settings: HttpSettings,
    database: Database,
    clock: Clock,
    library: Library,
) -> Result<Router, AuthenticationError> {
    let state = state(settings, database, clock, library)?;
    let (router, _) = api_routes(&state).split_for_parts();
    let router = router
        .method_not_allowed_fallback(problem::not_found)
        .route("/api", any(problem::not_found))
        .route("/api/", any(problem::not_found))
        .route("/api/{*path}", any(problem::not_found));
    let router = match &state.settings.frontend_directory {
        Some(directory) => frontend::serve(router, directory),
        None => router.fallback(problem::not_found),
    };
    let settings = std::sync::Arc::clone(&state.settings);
    let hosts = std::sync::Arc::clone(&state.settings);
    // The last layer added is the first one a request goes through.
    Ok(router
        .layer(DefaultBodyLimit::max(MAXIMUM_BODY_BYTES))
        .layer(middleware::from_fn_with_state(
            settings,
            security::check_origin,
        ))
        // Images and originals are already compressed, and originals are served in parts.
        .layer(CompressionLayer::new().compress_when(SizeAbove::new(256).and(is_json)))
        .layer(middleware::from_fn_with_state(
            hosts,
            security::separate_hosts,
        ))
        .layer(CatchPanicLayer::custom(problem::panicked))
        .layer(middleware::from_fn(security::add_headers))
        .with_state(state))
}

fn state(
    settings: HttpSettings,
    database: Database,
    clock: Clock,
    library: Library,
) -> Result<ApplicationState, AuthenticationError> {
    let hashing = PasswordHashing::new()?;
    let guests = GuestLibrary::new(database.clone());
    Ok(ApplicationState {
        settings: std::sync::Arc::new(settings),
        accounts: Accounts::new(
            database.clone(),
            hashing.clone(),
            std::sync::Arc::clone(&clock),
        ),
        sessions: Sessions::new(database.clone(), std::sync::Arc::clone(&clock)),
        annotations: Annotations::new(database.clone(), std::sync::Arc::clone(&clock)),
        sharing: Sharing::new(
            database.clone(),
            std::sync::Arc::clone(&clock),
            guests.clone(),
        ),
        guests,
        share_sessions: ShareSessions::new(database.clone(), std::sync::Arc::clone(&clock)),
        password_provider: PasswordProvider::new(database, hashing),
        limiter: SignInLimiter::new(clock),
        library,
    })
}

fn is_json(
    _: axum::http::StatusCode,
    _: axum::http::Version,
    headers: &axum::http::HeaderMap,
    _: &axum::http::Extensions,
) -> bool {
    headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value.starts_with("application/json") || value.starts_with("application/problem+json")
        })
}

/// The `OpenAPI` document of the whole API.
#[must_use]
pub fn openapi_document() -> utoipa::openapi::OpenApi {
    OpenApiRouter::with_openapi(ApiDescription::openapi())
        .routes(routes!(get_health))
        .merge(admin::described_routes())
        .merge(guest::described_routes())
        .into_openapi()
}
