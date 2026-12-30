//! Captions and operations on a selection.

use axum::extract::{Path, State};
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::super::problem::JsonBody;
use super::super::{ApplicationState, Problem, ProblemCode};
use super::media::{MediaDetail, media_detail, media_identifier};
use super::refs::ref_identifier;
use super::shapes::{AnnotatedText, RefLabel};
use crate::authentication::session::ActiveSession;
use crate::domain::{DateChange, DateFilter, MediaIdentifier, OperationIdentifier, RefIdentifier};
use crate::services;

fn media_identifiers(texts: &[String]) -> Result<Vec<MediaIdentifier>, Problem> {
    texts
        .iter()
        .map(|text| {
            MediaIdentifier::parse(text).ok_or_else(|| Problem::new(ProblemCode::MalformedRequest))
        })
        .collect()
}

fn ref_identifiers(texts: &[String]) -> Result<Vec<RefIdentifier>, Problem> {
    texts.iter().map(|text| ref_identifier(text)).collect()
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct CaptionChange {
    pub text: String,
    pub revision: i64,
}

#[derive(Deserialize, ToSchema)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub(super) enum MediaSelection {
    List {
        #[schema(value_type = Vec<uuid::Uuid>)]
        identifiers: Vec<String>,
    },
    Filter {
        #[schema(required = true)]
        date: Option<String>,
        folder: Option<String>,
        #[schema(value_type = Vec<uuid::Uuid>)]
        refs: Vec<String>,
        direct: bool,
        #[serde(default)]
        missing: bool,
        /// At least this many stars.
        #[schema(minimum = 1, maximum = 5)]
        rating: Option<i64>,
        #[schema(value_type = Vec<uuid::Uuid>)]
        excluded: Vec<String>,
    },
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum CaptionMode {
    Replace,
    Append,
    FillEmpty,
}

#[derive(Deserialize, ToSchema)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub(super) enum MediaAction {
    Attach {
        #[schema(value_type = Vec<uuid::Uuid>)]
        refs: Vec<String>,
    },
    Detach {
        #[schema(value_type = Vec<uuid::Uuid>)]
        refs: Vec<String>,
    },
    Caption {
        mode: CaptionMode,
        text: String,
    },
    /// Later, or earlier when negative. Items without a date are left as they are.
    ShiftDate {
        minutes: i32,
    },
    /// A local date and time without a zone: `2026-07-14T09:30:00`.
    SetDate {
        date: String,
    },
    /// Stars given by hand, 0 for none.
    SetRating {
        #[schema(minimum = 0, maximum = 5)]
        rating: i64,
    },
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct SelectionSummaryRequest {
    pub selection: MediaSelection,
    /// Only the refs that completion would offer for this text are counted and listed.
    pub search: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct SelectionRef {
    pub ref_node: RefLabel,
    pub item_count: u64,
    /// Items on which it has a manual or metadata origin.
    pub detachable_count: u64,
}

/// Local dates and times of the oldest and newest items.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct CaptureDateRange {
    pub first: String,
    pub last: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct SelectionSummary {
    pub item_count: u64,
    pub captioned_count: u64,
    /// The caption that every item has, if they all have the same.
    #[schema(required = true)]
    pub common_caption: Option<AnnotatedText>,
    /// Absent when no item has a date.
    #[schema(required = true)]
    pub date_range: Option<CaptureDateRange>,
    pub ref_count: u64,
    pub refs: Vec<SelectionRef>,
    pub never_shared_count: u64,
    /// The stars that every item has, if they all have the same.
    #[schema(required = true, minimum = 0, maximum = 5)]
    pub rating: Option<u8>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct MediaOperationRequest {
    pub selection: MediaSelection,
    pub action: MediaAction,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct MediaOperationResult {
    /// Absent when nothing changed.
    #[schema(required = true, value_type = Option<uuid::Uuid>)]
    pub identifier: Option<String>,
    pub changed_count: u64,
    /// Items that still carry a detached ref, through their caption.
    pub still_carried_count: u64,
    /// After an attachment, the shared refs through which the items are now visible.
    pub shared_through: Vec<RefLabel>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct UndoResult {
    pub changed_count: u64,
    pub skipped_count: u64,
}

impl MediaSelection {
    pub(super) fn parsed(&self) -> Result<services::ItemSelection, Problem> {
        Ok(match self {
            Self::List { identifiers } => {
                services::ItemSelection::List(media_identifiers(identifiers)?)
            }
            Self::Filter {
                date,
                folder,
                refs,
                direct,
                missing,
                rating,
                excluded,
            } => services::ItemSelection::Filter {
                filter: services::Filter {
                    date: DateFilter::parse(date.as_deref())
                        .ok_or_else(|| Problem::new(ProblemCode::MalformedRequest))?,
                    folder: super::media::folder(folder.as_deref())?,
                    refs: ref_identifiers(refs)?,
                    direct: *direct,
                    missing: *missing,
                    rating: super::media::rating_filter(*rating)?,
                },
                excluded: media_identifiers(excluded)?,
            },
        })
    }
}

fn date_change(change: Option<DateChange>) -> Result<services::Action, Problem> {
    change
        .map(services::Action::ChangeDate)
        .ok_or_else(|| Problem::new(ProblemCode::MalformedRequest))
}

impl MediaAction {
    fn parsed(self) -> Result<services::Action, Problem> {
        Ok(match self {
            Self::Attach { refs } => services::Action::Attach(ref_identifiers(&refs)?),
            Self::Detach { refs } => services::Action::Detach(ref_identifiers(&refs)?),
            Self::Caption { mode, text } => services::Action::Caption {
                mode: match mode {
                    CaptionMode::Replace => services::CaptionMode::Replace,
                    CaptionMode::Append => services::CaptionMode::Append,
                    CaptionMode::FillEmpty => services::CaptionMode::FillEmpty,
                },
                text,
            },
            Self::ShiftDate { minutes } => date_change(DateChange::shift(minutes))?,
            Self::SetDate { date } => date_change(DateChange::set(&date))?,
            Self::SetRating { rating } => {
                services::Action::SetRating(super::media::stars(rating, 0)?)
            }
        })
    }
}

#[utoipa::path(
    put,
    path = "/api/admin/media/{identifier}/caption",
    operation_id = "updateCaption",
    params(("identifier" = uuid::Uuid, Path)),
    request_body = CaptionChange,
    responses(
        (status = OK, body = MediaDetail),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn update_caption(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
    JsonBody(body): JsonBody<CaptionChange>,
) -> Result<Json<MediaDetail>, Problem> {
    let identifier = media_identifier(&identifier)?;
    state
        .annotations
        .update_caption(identifier, &body.text, body.revision)
        .await?;
    Ok(Json(media_detail(&state, identifier).await?))
}

#[utoipa::path(
    post,
    path = "/api/admin/selection-summaries",
    operation_id = "summarizeSelection",
    request_body = SelectionSummaryRequest,
    responses(
        (status = OK, body = SelectionSummary),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn summarize_selection(
    State(state): State<ApplicationState>,
    JsonBody(body): JsonBody<SelectionSummaryRequest>,
) -> Result<Json<SelectionSummary>, Problem> {
    let summary = state
        .annotations
        .summarize(&body.selection.parsed()?, body.search.as_deref())
        .await?;
    Ok(Json(SelectionSummary {
        item_count: summary.item_count,
        captioned_count: summary.captioned_count,
        common_caption: summary.common_caption.map(Into::into),
        date_range: summary
            .date_range
            .map(|(first, last)| CaptureDateRange { first, last }),
        ref_count: summary.ref_count,
        refs: summary
            .refs
            .into_iter()
            .map(|one| SelectionRef {
                ref_node: one.label.into(),
                item_count: one.item_count,
                detachable_count: one.detachable_count,
            })
            .collect(),
        never_shared_count: summary.never_shared_count,
        rating: summary.rating,
    }))
}

#[utoipa::path(
    post,
    path = "/api/admin/media-operations",
    operation_id = "applyMediaOperation",
    request_body = MediaOperationRequest,
    responses(
        (status = OK, body = MediaOperationResult),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn apply_media_operation(
    State(state): State<ApplicationState>,
    Extension(session): Extension<ActiveSession>,
    JsonBody(body): JsonBody<MediaOperationRequest>,
) -> Result<Json<MediaOperationResult>, Problem> {
    let account = session.account.identifier.to_string();
    let result = state
        .annotations
        .apply(&body.selection.parsed()?, &body.action.parsed()?, &account)
        .await?;
    Ok(Json(MediaOperationResult {
        identifier: result.identifier.map(|identifier| identifier.to_string()),
        changed_count: result.changed,
        still_carried_count: result.still_carried,
        shared_through: result.shared_through.into_iter().map(Into::into).collect(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/admin/media-operations/{identifier}/undo",
    operation_id = "undoMediaOperation",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = UndoResult),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn undo_media_operation(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<Json<UndoResult>, Problem> {
    let identifier = OperationIdentifier::parse(&identifier)
        .ok_or_else(|| Problem::new(ProblemCode::NotFound))?;
    let result = state.annotations.undo(identifier).await?;
    Ok(Json(UndoResult {
        changed_count: result.changed,
        skipped_count: result.skipped,
    }))
}
