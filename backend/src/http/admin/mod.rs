//! Admin routes, under `/api/admin`.

mod account;
mod cookie;
mod identity_providers;
mod session;

use axum::middleware;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::ApplicationState;

/// Routes that need a signed-in admin.
fn signed_in_routes() -> OpenApiRouter<ApplicationState> {
    OpenApiRouter::new()
        .routes(routes!(session::get_admin_session))
        .routes(routes!(account::update_account_preferences))
        .routes(routes!(account::change_password))
}

fn public_routes() -> OpenApiRouter<ApplicationState> {
    OpenApiRouter::new()
        .routes(routes!(identity_providers::list_identity_providers))
        .routes(routes!(session::sign_in_with_password))
        .routes(routes!(session::sign_out))
}

pub(super) fn routes(state: &ApplicationState) -> OpenApiRouter<ApplicationState> {
    // `route_layer` covers every method of a path, so `DELETE /api/admin/session`, which shares
    // its path with a protected `GET`, is merged after the layer.
    signed_in_routes()
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::require_session,
        ))
        .merge(public_routes())
}

pub(super) fn described_routes() -> OpenApiRouter<ApplicationState> {
    signed_in_routes().merge(public_routes())
}
