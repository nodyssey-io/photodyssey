//! Source directories and the progress of indexing.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::super::problem::JsonBody;
use super::super::{ApplicationState, Problem, ProblemCode};
use crate::domain::{FailureReason, SourceDirectoryIdentifier};
use crate::services::{self, IndexingState};

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct DirectoryQuery {
    /// Absolute path of the directory to list; the allowed roots without it.
    path: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct DirectoryEntry {
    name: String,
    path: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct DirectoryListing {
    #[schema(required = true)]
    path: Option<String>,
    #[schema(required = true)]
    parent: Option<String>,
    directories: Vec<DirectoryEntry>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum SourceDirectoryState {
    Available,
    Unavailable,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceDirectory {
    #[schema(value_type = uuid::Uuid)]
    identifier: String,
    path: String,
    item_count: u64,
    /// Items that removing it would lose and that have a caption or a ref attached by hand.
    annotated_item_count: u64,
    state: SourceDirectoryState,
    scanning: bool,
    #[schema(required = true, format = DateTime)]
    last_scanned_at: Option<String>,
}

impl From<services::SourceDirectory> for SourceDirectory {
    fn from(source: services::SourceDirectory) -> Self {
        Self {
            identifier: source.identifier.to_string(),
            path: source.path,
            item_count: source.item_count,
            annotated_item_count: source.annotated_item_count,
            state: if source.available {
                SourceDirectoryState::Available
            } else {
                SourceDirectoryState::Unavailable
            },
            scanning: source.scanning,
            last_scanned_at: source.last_scanned_at.map(|instant| instant.to_string()),
        }
    }
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceDirectoryList {
    source_directories: Vec<SourceDirectory>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = AddSourceDirectoryRequest)]
pub(super) struct SourceDirectoryRequest {
    path: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = IndexingState)]
pub(super) enum IndexingActivity {
    Idle,
    Scanning,
    Processing,
    Paused,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct IndexingStatus {
    state: IndexingActivity,
    pending_count: u64,
    /// Files done since the queue was last empty.
    processed_count: u64,
    failed_count: u64,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = UpdateIndexingStatusRequest)]
pub(super) struct IndexingStatusUpdate {
    paused: bool,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum IndexingFailureReason {
    Unreadable,
    Unsupported,
    Damaged,
    Timeout,
    Internal,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct IndexingFailure {
    path: String,
    reason: IndexingFailureReason,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct IndexingFailureList {
    failures: Vec<IndexingFailure>,
}

fn source_identifier(text: &str) -> Result<SourceDirectoryIdentifier, Problem> {
    SourceDirectoryIdentifier::parse(text).ok_or_else(|| ProblemCode::NotFound.into())
}

#[utoipa::path(
    get,
    path = "/api/admin/directory-entries",
    operation_id = "listDirectoryEntries",
    params(DirectoryQuery),
    responses(
        (status = OK, body = DirectoryListing),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_directory_entries(
    State(state): State<ApplicationState>,
    query: Result<Query<DirectoryQuery>, QueryRejection>,
) -> Result<Json<DirectoryListing>, Problem> {
    let Query(query) = query.map_err(|_| Problem::new(ProblemCode::MalformedRequest))?;
    let listing = state
        .library
        .list_directory_entries(query.path.as_deref())
        .await?;
    Ok(Json(DirectoryListing {
        path: listing.path,
        parent: listing.parent,
        directories: listing
            .directories
            .into_iter()
            .map(|entry| DirectoryEntry {
                name: entry.name,
                path: entry.path,
            })
            .collect(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/admin/source-directories",
    operation_id = "listSourceDirectories",
    responses(
        (status = OK, body = SourceDirectoryList),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_source_directories(
    State(state): State<ApplicationState>,
) -> Result<Json<SourceDirectoryList>, Problem> {
    Ok(Json(SourceDirectoryList {
        source_directories: state
            .library
            .source_directories()
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/admin/source-directories",
    operation_id = "addSourceDirectory",
    request_body = SourceDirectoryRequest,
    responses(
        (status = CREATED, body = SourceDirectory),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn add_source_directory(
    State(state): State<ApplicationState>,
    JsonBody(body): JsonBody<SourceDirectoryRequest>,
) -> Result<(StatusCode, Json<SourceDirectory>), Problem> {
    let source = state.library.add_source_directory(&body.path).await?;
    Ok((StatusCode::CREATED, Json(source.into())))
}

#[utoipa::path(
    delete,
    path = "/api/admin/source-directories/{identifier}",
    operation_id = "removeSourceDirectory",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = NO_CONTENT),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn remove_source_directory(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<StatusCode, Problem> {
    let identifier = source_identifier(&identifier)?;
    state.library.remove_source_directory(identifier).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/admin/source-directories/{identifier}/scan",
    operation_id = "scanSourceDirectory",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = ACCEPTED),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn scan_source_directory(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<StatusCode, Problem> {
    let identifier = source_identifier(&identifier)?;
    state.library.scan_source_directory(identifier).await?;
    Ok(StatusCode::ACCEPTED)
}

async fn status(state: &ApplicationState) -> Result<Json<IndexingStatus>, Problem> {
    let status = state.library.indexing_status().await?;
    Ok(Json(IndexingStatus {
        state: match status.state {
            IndexingState::Idle => IndexingActivity::Idle,
            IndexingState::Scanning => IndexingActivity::Scanning,
            IndexingState::Processing => IndexingActivity::Processing,
            IndexingState::Paused => IndexingActivity::Paused,
        },
        pending_count: status.pending,
        processed_count: status.processed,
        failed_count: status.failed,
    }))
}

#[utoipa::path(
    get,
    path = "/api/admin/indexing-status",
    operation_id = "getIndexingStatus",
    responses(
        (status = OK, body = IndexingStatus),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_indexing_status(
    State(state): State<ApplicationState>,
) -> Result<Json<IndexingStatus>, Problem> {
    status(&state).await
}

#[utoipa::path(
    put,
    path = "/api/admin/indexing-status",
    operation_id = "updateIndexingStatus",
    request_body = IndexingStatusUpdate,
    responses(
        (status = OK, body = IndexingStatus),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn update_indexing_status(
    State(state): State<ApplicationState>,
    JsonBody(body): JsonBody<IndexingStatusUpdate>,
) -> Result<Json<IndexingStatus>, Problem> {
    state.library.set_indexing_paused(body.paused).await?;
    status(&state).await
}

#[utoipa::path(
    get,
    path = "/api/admin/indexing-failures",
    operation_id = "listIndexingFailures",
    responses(
        (status = OK, body = IndexingFailureList),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_indexing_failures(
    State(state): State<ApplicationState>,
) -> Result<Json<IndexingFailureList>, Problem> {
    let failures = state.library.indexing_failures().await?;
    Ok(Json(IndexingFailureList {
        failures: failures
            .into_iter()
            .map(|failure| IndexingFailure {
                path: failure.path,
                reason: match failure.reason {
                    FailureReason::Unreadable => IndexingFailureReason::Unreadable,
                    FailureReason::Unsupported => IndexingFailureReason::Unsupported,
                    FailureReason::Damaged => IndexingFailureReason::Damaged,
                    FailureReason::Timeout => IndexingFailureReason::Timeout,
                    FailureReason::Internal => IndexingFailureReason::Internal,
                },
            })
            .collect(),
    }))
}
