//! Share links, what they would show, and the photos never to be shared.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::super::guest::{GuestRefLabel, cookie};
use super::super::problem::JsonBody;
use super::super::{ApplicationState, Problem, ProblemCode};
use super::annotations::MediaSelection;
use super::media::accepted;
use super::refs::ref_identifier;
use super::shapes::RefLabel;
use crate::authentication::AuthenticationError;
use crate::authentication::session::SessionToken;
use crate::domain::{self, ShareLinkIdentifier};
use crate::services;

#[allow(clippy::struct_excessive_bools)] // Independent choices, each on or off.
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShareOptions {
    pub include_captions: bool,
    /// Text and cover of the visible refs outside the shared one.
    pub include_ref_texts: bool,
    pub include_capture_date: bool,
    pub include_camera_metadata: bool,
    pub include_location: bool,
    pub allow_original_download: bool,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShareLink {
    #[schema(value_type = uuid::Uuid)]
    pub identifier: String,
    pub ref_node: RefLabel,
    pub name: String,
    pub options: ShareOptions,
    #[schema(format = DateTime)]
    pub created_at: String,
    #[schema(required = true, format = DateTime)]
    pub expires_at: Option<String>,
    pub expired: bool,
    #[schema(required = true, format = DateTime)]
    pub last_opened_at: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShareLinkList {
    pub share_links: Vec<ShareLink>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShareLinkAddress {
    pub share_link: ShareLink,
    /// Shown once: only a hash of the secret is kept.
    pub address: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct NewShareLink {
    #[schema(value_type = uuid::Uuid)]
    pub ref_node: String,
    pub name: String,
    pub options: ShareOptions,
    #[schema(required = true, format = DateTime)]
    pub expires_at: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShareLinkChange {
    pub name: String,
    pub options: ShareOptions,
    #[schema(required = true, format = DateTime)]
    pub expires_at: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct ShareLinkQuery {
    /// Only the links of this ref.
    #[serde(rename = "ref")]
    #[param(rename = "ref")]
    pub ref_node: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct SharePreviewRequest {
    #[schema(value_type = uuid::Uuid)]
    pub ref_node: String,
    pub options: ShareOptions,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct SharePreviewRef {
    pub ref_node: GuestRefLabel,
    pub item_count: u64,
    /// Whether it has a text that guests get only with `includeRefTexts`.
    pub has_text: bool,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct SharePreview {
    /// Videos included.
    pub item_count: u64,
    pub video_count: u64,
    pub never_shared_count: u64,
    /// Items carrying the ref only by a caption or their metadata, so not shared.
    pub mentioned_only_count: u64,
    /// Visible refs, listed or not, whose text guests get only with `includeRefTexts`.
    pub ref_text_count: u64,
    /// What a guest would see, the most carried first.
    pub refs: Vec<SharePreviewRef>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct MediaSharingRequest {
    pub selection: MediaSelection,
    pub never_shared: bool,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct MediaSharingResult {
    pub changed_count: u64,
}

impl From<&ShareOptions> for domain::ShareOptions {
    fn from(options: &ShareOptions) -> Self {
        Self {
            include_captions: options.include_captions,
            include_ref_texts: options.include_ref_texts,
            include_capture_date: options.include_capture_date,
            include_camera_metadata: options.include_camera_metadata,
            include_location: options.include_location,
            allow_original_download: options.allow_original_download,
        }
    }
}

impl From<services::ShareLinkEntry> for ShareLink {
    fn from(link: services::ShareLinkEntry) -> Self {
        let options = link.options;
        Self {
            identifier: link.identifier.to_string(),
            ref_node: link.ref_node.into(),
            name: link.name,
            options: ShareOptions {
                include_captions: options.include_captions,
                include_ref_texts: options.include_ref_texts,
                include_capture_date: options.include_capture_date,
                include_camera_metadata: options.include_camera_metadata,
                include_location: options.include_location,
                allow_original_download: options.allow_original_download,
            },
            created_at: link.created_at.to_string(),
            expires_at: link.expires_at.map(|instant| instant.to_string()),
            expired: link.expired,
            last_opened_at: link.last_opened_at.map(|instant| instant.to_string()),
        }
    }
}

fn link_identifier(text: &str) -> Result<ShareLinkIdentifier, Problem> {
    ShareLinkIdentifier::parse(text).ok_or_else(|| ProblemCode::NotFound.into())
}

fn settings(
    name: &str,
    options: &ShareOptions,
    expires_at: Option<&str>,
) -> Result<services::ShareLinkSettings, Problem> {
    Ok(services::ShareLinkSettings {
        name: name.to_owned(),
        options: options.into(),
        expires_at: expires_at
            .map(|text| {
                text.parse::<Timestamp>()
                    .map_err(|_| Problem::new(ProblemCode::MalformedRequest))
            })
            .transpose()?,
    })
}

fn with_address(
    state: &ApplicationState,
    link: services::ShareLinkEntry,
    secret: &SessionToken,
) -> ShareLinkAddress {
    ShareLinkAddress {
        address: format!(
            "{}/share/{}#{}",
            state.settings.share_origin,
            link.identifier,
            secret.as_str()
        ),
        share_link: link.into(),
    }
}

#[utoipa::path(
    get,
    path = "/api/admin/share-links",
    operation_id = "listShareLinks",
    params(ShareLinkQuery),
    responses(
        (status = OK, body = ShareLinkList),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_share_links(
    State(state): State<ApplicationState>,
    query: Result<Query<ShareLinkQuery>, QueryRejection>,
) -> Result<Json<ShareLinkList>, Problem> {
    let query = accepted(query)?;
    let ref_node = query.ref_node.as_deref().map(ref_identifier).transpose()?;
    let links = state.sharing.links(ref_node).await?;
    Ok(Json(ShareLinkList {
        share_links: links.into_iter().map(Into::into).collect(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/admin/share-links",
    operation_id = "createShareLink",
    request_body = NewShareLink,
    responses(
        (status = CREATED, body = ShareLinkAddress),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn create_share_link(
    State(state): State<ApplicationState>,
    JsonBody(body): JsonBody<NewShareLink>,
) -> Result<(StatusCode, Json<ShareLinkAddress>), Problem> {
    let ref_node = ref_identifier(&body.ref_node)?;
    let settings = settings(&body.name, &body.options, body.expires_at.as_deref())?;
    let (link, secret) = state.sharing.create(ref_node, settings).await?;
    Ok((
        StatusCode::CREATED,
        Json(with_address(&state, link, &secret)),
    ))
}

#[utoipa::path(
    put,
    path = "/api/admin/share-links/{identifier}",
    operation_id = "updateShareLink",
    params(("identifier" = uuid::Uuid, Path)),
    request_body = ShareLinkChange,
    responses(
        (status = OK, body = ShareLink),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn update_share_link(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
    JsonBody(body): JsonBody<ShareLinkChange>,
) -> Result<Json<ShareLink>, Problem> {
    let identifier = link_identifier(&identifier)?;
    let settings = settings(&body.name, &body.options, body.expires_at.as_deref())?;
    Ok(Json(
        state.sharing.update(identifier, settings).await?.into(),
    ))
}

#[utoipa::path(
    delete,
    path = "/api/admin/share-links/{identifier}",
    operation_id = "revokeShareLink",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = NO_CONTENT),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn revoke_share_link(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<StatusCode, Problem> {
    state.sharing.revoke(link_identifier(&identifier)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/admin/share-links/{identifier}/address",
    operation_id = "replaceShareAddress",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = ShareLinkAddress),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn replace_share_address(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<Json<ShareLinkAddress>, Problem> {
    let identifier = link_identifier(&identifier)?;
    let (link, secret) = state.sharing.replace_address(identifier).await?;
    Ok(Json(with_address(&state, link, &secret)))
}

#[utoipa::path(
    post,
    path = "/api/admin/share-links/{identifier}/preview",
    operation_id = "openSharePreview",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = NO_CONTENT, headers(("Set-Cookie" = String, description = "Guest cookie of the link"))),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn open_share_preview(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<Response, Problem> {
    let identifier = link_identifier(&identifier)?;
    let token = state
        .share_sessions
        .open_preview(identifier)
        .await
        .map_err(|error| match error {
            AuthenticationError::Rejected => Problem::new(ProblemCode::NotFound),
            other => other.into(),
        })?;
    Ok(cookie::opened(&state.settings, identifier, &token))
}

#[utoipa::path(
    post,
    path = "/api/admin/share-previews",
    operation_id = "previewShare",
    request_body = SharePreviewRequest,
    responses(
        (status = OK, body = SharePreview),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn preview_share(
    State(state): State<ApplicationState>,
    JsonBody(body): JsonBody<SharePreviewRequest>,
) -> Result<Json<SharePreview>, Problem> {
    let ref_node = ref_identifier(&body.ref_node)?;
    let preview = state
        .sharing
        .preview(ref_node, (&body.options).into())
        .await?;
    Ok(Json(SharePreview {
        item_count: preview.item_count,
        video_count: preview.video_count,
        never_shared_count: preview.never_shared_count,
        mentioned_only_count: preview.mentioned_only_count,
        ref_text_count: preview.ref_text_count,
        refs: preview
            .refs
            .into_iter()
            .map(|one| SharePreviewRef {
                ref_node: one.label.into(),
                item_count: one.item_count,
                has_text: one.has_text,
            })
            .collect(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/admin/media-sharing",
    operation_id = "setMediaSharing",
    request_body = MediaSharingRequest,
    responses(
        (status = OK, body = MediaSharingResult),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn set_media_sharing(
    State(state): State<ApplicationState>,
    JsonBody(body): JsonBody<MediaSharingRequest>,
) -> Result<Json<MediaSharingResult>, Problem> {
    let changed_count = state
        .sharing
        .set_never_shared(&body.selection.parsed()?, body.never_shared)
        .await?;
    Ok(Json(MediaSharingResult { changed_count }))
}
