use axum::Json;
use axum::extract::State;
use serde::Serialize;
use utoipa::ToSchema;

use super::super::{ApplicationState, Problem};
use crate::authentication::ProviderKind;

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum IdentityProviderKind {
    Password,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = IdentityProvider)]
pub(super) struct IdentityProviderDescription {
    kind: IdentityProviderKind,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct IdentityProviderList {
    identity_providers: Vec<IdentityProviderDescription>,
}

#[utoipa::path(
    get,
    path = "/api/admin/identity-providers",
    operation_id = "listIdentityProviders",
    responses(
        (status = OK, body = IdentityProviderList),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_identity_providers(
    State(state): State<ApplicationState>,
) -> Json<IdentityProviderList> {
    let identity_providers = state
        .settings
        .identity_providers
        .iter()
        .map(|provider| IdentityProviderDescription {
            kind: match provider {
                ProviderKind::Password => IdentityProviderKind::Password,
            },
        })
        .collect();
    Json(IdentityProviderList { identity_providers })
}
