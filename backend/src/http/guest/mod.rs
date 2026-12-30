//! Guest routes, under `/api/guest/{shareLinkIdentifier}`.
//!
//! An admin session means nothing here: only the session of the link does.

pub(in crate::http) mod cookie;
mod shapes;

use std::collections::HashMap;

use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderValue, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::admin::{
    CapturePrecision, DateQuery, DaysQuery, ImageSizeName, LASTING, MediaKindName, OrderQuery,
    PASSING, VideoStatus, accepted, attachment, filter, named, undated_file, video_response,
};
use super::problem::JsonBody;
use super::{ApplicationState, Problem, ProblemCode};
use crate::authentication::AuthenticationError;
use crate::domain::{
    self, DateFilter, MediaIdentifier, MediaKind, MonthKey, RefIdentifier, ShareLinkIdentifier,
};
use crate::imaging::ImageSize;
use crate::markup::ContentNode;
use crate::services::{self, LibraryError, Timeline};
use crate::visibility::{self, GuestDetail, GuestScope};
pub(super) use shapes::GuestRefLabel;
use shapes::{
    GuestContentNode, GuestDateTree, GuestDayCount, GuestMediaDetail, GuestMediaSummary,
    GuestMonthCount, GuestRefAncestor, GuestRefDetail, GuestRefEntry, GuestRefList, GuestRefType,
    GuestRefTypeList, GuestRefTypeNames, GuestSecret, GuestShare, GuestShareOptions, GuestText,
    GuestTimeline, GuestTimelineDayCount, GuestTimelineMonth, GuestTimelineMonthCount,
    GuestYearCount,
};

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct GuestRefListQuery {
    /// The key of a type.
    #[serde(rename = "type")]
    #[param(rename = "type")]
    pub ref_type: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct GuestImageQuery {
    /// The `imageVersion` of the item, which makes the address change with the content.
    #[allow(dead_code)] // Only there to differ.
    version: Option<String>,
}

#[utoipa::path(
    post,
    path = "/api/guest/{shareLinkIdentifier}/session",
    operation_id = "openShareSession",
    params(("shareLinkIdentifier" = uuid::Uuid, Path)),
    request_body = GuestSecret,
    responses(
        (status = NO_CONTENT, headers(("Set-Cookie" = String, description = "Guest cookie of the link"))),
        (status = FORBIDDEN, body = Problem, content_type = "application/problem+json"),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn open_share_session(
    State(state): State<ApplicationState>,
    Path(link): Path<String>,
    JsonBody(body): JsonBody<GuestSecret>,
) -> Result<Response, Problem> {
    let unavailable = || Problem::new(ProblemCode::ShareNotAvailable);
    let link = link_identifier(&link).ok_or_else(unavailable)?;
    let token = state
        .share_sessions
        .open(link, &body.secret)
        .await
        .map_err(|error| match error {
            AuthenticationError::Rejected => unavailable(),
            other => other.into(),
        })?;
    Ok(cookie::opened(&state.settings, link, &token))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}",
    operation_id = "getShare",
    params(("shareLinkIdentifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = GuestShare),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_share(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
) -> Result<Json<GuestShare>, Problem> {
    let share = state.guests.share(&scope).await?;
    let options = scope.options();
    Ok(Json(GuestShare {
        item_count: share.item_count,
        video_count: share.video_count,
        sort_order: share.sort_order.into(),
        grouping: share.grouping.into(),
        ref_node: share.detail.entry.into(),
        text: share.detail.text.map(Into::into),
        cover: share.detail.cover.map(Into::into),
        options: GuestShareOptions {
            captions: options.include_captions,
            ref_texts: options.include_ref_texts,
            capture_date: options.include_capture_date,
            camera_metadata: options.include_camera_metadata,
            location: options.include_location,
            originals: options.allow_original_download,
        },
    }))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/dates",
    operation_id = "getGuestDateTree",
    params(("shareLinkIdentifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = GuestDateTree),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_guest_date_tree(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
) -> Result<Json<GuestDateTree>, Problem> {
    let everything = services::Filter {
        date: DateFilter::All,
        folder: None,
        refs: Vec::new(),
        direct: false,
        missing: false,
        rating: None,
    };
    let timeline = state.guests.timeline(&scope, &everything).await?;
    Ok(Json(date_tree(timeline)?))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/timeline",
    operation_id = "getGuestTimeline",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), DateQuery, OrderQuery, DaysQuery),
    responses(
        (status = OK, body = GuestTimeline),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_guest_timeline(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    query: Result<Query<DateQuery>, QueryRejection>,
    order_query: Result<Query<OrderQuery>, QueryRejection>,
    days_query: Result<Query<DaysQuery>, QueryRejection>,
) -> Result<Json<GuestTimeline>, Problem> {
    let filter = filter(query)?;
    let order = order(order_query)?;
    let with_days = accepted(days_query)?.days.unwrap_or(false);
    let timeline = state
        .guests
        .timeline(&scope, &filter)
        .await?
        .in_order(order);
    Ok(Json(GuestTimeline {
        total_count: timeline.months.iter().map(|month| month.count).sum(),
        months: timeline
            .months
            .into_iter()
            .map(|month| GuestTimelineMonthCount {
                month: month.month.to_string(),
                count: month.count,
                days: (with_days && month.month != MonthKey::Undated).then(|| {
                    month
                        .days
                        .into_iter()
                        .map(|day| GuestTimelineDayCount {
                            day: day.day,
                            count: day.count,
                        })
                        .collect()
                }),
            })
            .collect(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/timeline/{month}",
    operation_id = "getGuestTimelineMonth",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), ("month" = String, Path, description = "`2026-07` or `undated`"), DateQuery, OrderQuery),
    responses(
        (status = OK, body = GuestTimelineMonth),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_guest_timeline_month(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    Path((_link, month)): Path<(String, String)>,
    query: Result<Query<DateQuery>, QueryRejection>,
    order_query: Result<Query<OrderQuery>, QueryRejection>,
) -> Result<Json<GuestTimelineMonth>, Problem> {
    let month =
        MonthKey::parse(&month).ok_or_else(|| Problem::new(ProblemCode::MalformedRequest))?;
    let filter = filter(query)?;
    let order = order(order_query)?;
    let items = state
        .guests
        .timeline_month(&scope, month, &filter, order)
        .await?;
    Ok(Json(GuestTimelineMonth {
        month: month.to_string(),
        items: items.into_iter().map(Into::into).collect(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/media/{identifier}",
    operation_id = "getGuestMediaItem",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), ("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = GuestMediaDetail),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_guest_media_item(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    Path((_link, identifier)): Path<(String, String)>,
) -> Result<Json<GuestMediaDetail>, Problem> {
    let identifier = media_identifier(&identifier)?;
    let item = state.guests.media_item(&scope, identifier).await?;
    let original_available =
        scope.options().allow_original_download && state.library.original(identifier).await.is_ok();
    Ok(Json(media_detail(item, original_available)))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/media/{identifier}/images/{size}",
    operation_id = "getGuestMediaImage",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), ("identifier" = uuid::Uuid, Path), ("size" = ImageSizeName, Path), GuestImageQuery),
    responses(
        (status = OK, body = Vec<u8>, content_type = "image/jpeg"),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_guest_media_image(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    Path((_link, identifier, size)): Path<(String, String, String)>,
) -> Result<Response, Problem> {
    let identifier = media_identifier(&identifier)?;
    let size = match size.as_str() {
        "thumbnail" => ImageSize::Thumbnail,
        "preview" => ImageSize::Preview,
        "full" => ImageSize::Full,
        _ => return Err(ProblemCode::NotFound.into()),
    };
    // Before anything that looks at the photo, or queues work for it.
    state.guests.require_shared(&scope, identifier).await?;
    let image = state.library.image(identifier, size).await?;
    let bytes = tokio::fs::read(&image.path)
        .await
        .map_err(|_| Problem::new(ProblemCode::ImageNotAvailable))?;
    let cache = if image.lasting { LASTING } else { PASSING };
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, cache),
        ],
        bytes,
    )
        .into_response())
}

/// Starts the conversion of the video if needed: ask again until it is over.
#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/media/{identifier}/video/status",
    operation_id = "getGuestMediaVideoStatus",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), ("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = VideoStatus),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_guest_media_video_status(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    Path((_link, identifier)): Path<(String, String)>,
) -> Result<Json<VideoStatus>, Problem> {
    let identifier = media_identifier(&identifier)?;
    state.guests.require_shared(&scope, identifier).await?;
    Ok(Json(state.library.video_state(identifier).await?.into()))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/media/{identifier}/video",
    operation_id = "getGuestMediaVideo",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), ("identifier" = uuid::Uuid, Path), GuestImageQuery),
    responses(
        (status = OK, body = Vec<u8>, content_type = "video/mp4"),
        (status = PARTIAL_CONTENT, body = Vec<u8>, content_type = "video/mp4"),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_guest_media_video(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    Path((_link, identifier)): Path<(String, String)>,
    request: Request,
) -> Result<Response, Problem> {
    let identifier = media_identifier(&identifier)?;
    state.guests.require_shared(&scope, identifier).await?;
    video_response(&state.library.video(identifier).await?, request).await
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/media/{identifier}/original",
    operation_id = "getGuestMediaOriginal",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), ("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = Vec<u8>, content_type = "application/octet-stream"),
        (status = PARTIAL_CONTENT, body = Vec<u8>, content_type = "application/octet-stream"),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_guest_media_original(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    Path((_link, identifier)): Path<(String, String)>,
    request: Request,
) -> Result<Response, Problem> {
    let identifier = media_identifier(&identifier)?;
    if !scope.options().allow_original_download {
        return Err(ProblemCode::NotFound.into());
    }
    state.guests.require_shared(&scope, identifier).await?;
    let original = state
        .library
        .original(identifier)
        .await
        .map_err(|error| match error {
            LibraryError::OriginalMissing => Problem::new(ProblemCode::NotFound),
            other => other.into(),
        })?;
    // The date of the file says when the photo was taken: it is neither sent nor compared.
    let mut response = undated_file(&original.path, request).await?;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_DISPOSITION,
        attachment(&download_name(identifier, &original.name)),
    );
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(original.media_type),
    );
    Ok(response)
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/ref-types",
    operation_id = "listGuestRefTypes",
    params(("shareLinkIdentifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = GuestRefTypeList),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_guest_ref_types(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
) -> Result<Json<GuestRefTypeList>, Problem> {
    let types = state.guests.ref_types(&scope).await?;
    Ok(Json(GuestRefTypeList {
        ref_types: types.into_iter().map(ref_type).collect::<Result<_, _>>()?,
    }))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/refs",
    operation_id = "listGuestRefs",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), GuestRefListQuery),
    responses(
        (status = OK, body = GuestRefList),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_guest_refs(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    query: Result<Query<GuestRefListQuery>, QueryRejection>,
) -> Result<Json<GuestRefList>, Problem> {
    let query = accepted(query)?;
    let refs = state.guests.refs_of_type(&scope, &query.ref_type).await?;
    Ok(Json(ref_list(refs)))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/refs/{identifier}",
    operation_id = "getGuestRef",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), ("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = GuestRefDetail),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_guest_ref(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    Path((_link, identifier)): Path<(String, String)>,
) -> Result<Json<GuestRefDetail>, Problem> {
    let identifier = ref_identifier(&identifier)?;
    let detail = state.guests.ref_detail(&scope, identifier).await?;
    Ok(Json(GuestRefDetail {
        entry: detail.entry.into(),
        text: detail.text.map(Into::into),
        cover: detail.cover.map(Into::into),
    }))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/refs/{identifier}/children",
    operation_id = "listGuestRefChildren",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), ("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = GuestRefList),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_guest_ref_children(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    Path((_link, identifier)): Path<(String, String)>,
) -> Result<Json<GuestRefList>, Problem> {
    let identifier = ref_identifier(&identifier)?;
    let refs = state.guests.ref_children(&scope, identifier).await?;
    Ok(Json(ref_list(refs)))
}

#[utoipa::path(
    get,
    path = "/api/guest/{shareLinkIdentifier}/view-refs",
    operation_id = "listGuestViewRefs",
    params(("shareLinkIdentifier" = uuid::Uuid, Path), DateQuery),
    responses(
        (status = OK, body = GuestRefList),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_guest_view_refs(
    State(state): State<ApplicationState>,
    Extension(scope): Extension<GuestScope>,
    query: Result<Query<DateQuery>, QueryRejection>,
) -> Result<Json<GuestRefList>, Problem> {
    let filter = filter(query)?;
    let refs = state.guests.view_refs(&scope, &filter).await?;
    Ok(Json(ref_list(refs)))
}

/// The identifier of a link, only as it is written in addresses.
fn link_identifier(text: &str) -> Option<ShareLinkIdentifier> {
    ShareLinkIdentifier::parse(text).filter(|identifier| identifier.to_string() == text)
}

/// Resumes the guest session of the link of the address, and refuses the request without
/// one. An admin session is not looked at.
async fn require_share_session(
    State(state): State<ApplicationState>,
    Path(parameters): Path<HashMap<String, String>>,
    mut request: Request,
    next: Next,
) -> Result<Response, Problem> {
    let required = || Problem::new(ProblemCode::ShareSessionRequired);
    let link = parameters
        .get("shareLinkIdentifier")
        .and_then(|text| link_identifier(text))
        .ok_or_else(required)?;
    let token = cookie::read(&state.settings, link, request.headers()).ok_or_else(required)?;
    let session = state
        .share_sessions
        .resume(link, &token)
        .await?
        .ok_or_else(required)?;
    request.extensions_mut().insert(session.scope);
    let response = next.run(request).await;
    Ok(if session.renewed {
        cookie::append(response, &state.settings, link, &token)
    } else {
        response
    })
}

/// A name that says nothing of where the file is or what it was called.
fn download_name(identifier: MediaIdentifier, name: &[u8]) -> Vec<u8> {
    let extension = name
        .rsplit(|&byte| byte == b'.')
        .next()
        .filter(|extension| {
            extension.len() < name.len()
                && (1..=5).contains(&extension.len())
                && extension.iter().all(u8::is_ascii_alphanumeric)
        })
        .map(<[u8]>::to_ascii_lowercase);
    let mut result = format!("photo-{identifier}").into_bytes();
    if let Some(extension) = extension {
        result.push(b'.');
        result.extend(extension);
    }
    result
}

fn media_identifier(text: &str) -> Result<MediaIdentifier, Problem> {
    MediaIdentifier::parse(text).ok_or_else(|| ProblemCode::NotFound.into())
}

fn ref_identifier(text: &str) -> Result<RefIdentifier, Problem> {
    RefIdentifier::parse(text).ok_or_else(|| ProblemCode::NotFound.into())
}

fn order(query: Result<Query<OrderQuery>, QueryRejection>) -> Result<domain::SortOrder, Problem> {
    Ok(accepted(query)?.order.map_or_default(Into::into))
}

fn date_tree(timeline: Timeline) -> Result<GuestDateTree, Problem> {
    let mut years: Vec<GuestYearCount> = Vec::new();
    let mut total = 0;
    let mut undated = 0;
    for month in timeline.months {
        total += month.count;
        let MonthKey::Month {
            year,
            month: number,
        } = month.month
        else {
            undated += month.count;
            continue;
        };
        let year = u16::try_from(year).map_err(|_| ProblemCode::InternalError)?;
        if years.last().is_none_or(|node| node.year != year) {
            years.push(GuestYearCount {
                year,
                count: 0,
                months: Vec::new(),
            });
        }
        let days = month
            .days
            .iter()
            .map(|day| {
                Some(GuestDayCount {
                    day: day.day.get(8..10)?.parse().ok()?,
                    count: day.count,
                })
            })
            .collect::<Option<_>>()
            .ok_or(ProblemCode::InternalError)?;
        if let Some(node) = years.last_mut() {
            node.count += month.count;
            node.months.push(GuestMonthCount {
                month: number.unsigned_abs(),
                count: month.count,
                days,
            });
        }
    }
    Ok(GuestDateTree {
        total_count: total,
        undated_count: undated,
        years,
    })
}

fn media_detail(item: GuestDetail, original_available: bool) -> GuestMediaDetail {
    let detail = item.detail;
    let exposure = detail.exposure;
    GuestMediaDetail {
        summary: detail.summary.into(),
        capture_offset_minutes: detail.capture_offset_minutes,
        capture_precision: detail
            .capture_precision
            .and_then(|name| match name.as_str() {
                "year" => Some(CapturePrecision::Year),
                "month" => Some(CapturePrecision::Month),
                "day" => Some(CapturePrecision::Day),
                "instant" => Some(CapturePrecision::Instant),
                _ => None,
            }),
        capture_date_uncertain: detail.capture_date_uncertain,
        camera: exposure.camera,
        lens: exposure.lens,
        exposure_time_seconds: exposure.exposure_time_seconds,
        aperture: exposure.aperture,
        sensitivity: exposure.sensitivity,
        focal_length_millimetres: exposure.focal_length_millimetres,
        latitude: exposure.latitude,
        longitude: exposure.longitude,
        caption: item.caption.map(Into::into),
        refs: item.refs.into_iter().map(Into::into).collect(),
        original_available,
    }
}

impl From<domain::MediaSummary> for GuestMediaSummary {
    fn from(summary: domain::MediaSummary) -> Self {
        Self {
            identifier: summary.identifier.to_string(),
            media_kind: match summary.media_kind {
                MediaKind::Photo => MediaKindName::Photo,
                MediaKind::Video => MediaKindName::Video,
            },
            width: summary.width,
            height: summary.height,
            duration_seconds: summary.duration_seconds,
            captured_at_local: summary.captured_at_local,
            high_dynamic_range: summary.high_dynamic_range,
            has_motion: summary.has_motion,
            image_version: summary.image_version,
            placeholder: summary
                .placeholder
                .map(|bytes| data_encoding::BASE64.encode(&bytes)),
        }
    }
}

impl From<services::Label> for GuestRefLabel {
    fn from(label: services::Label) -> Self {
        Self {
            identifier: label.identifier.to_string(),
            ref_type: label.ref_type,
            name: label.name,
            ancestors: label
                .ancestors
                .into_iter()
                .map(|ancestor| GuestRefAncestor {
                    identifier: ancestor.identifier.to_string(),
                    ref_type: ancestor.ref_type,
                    name: ancestor.name,
                })
                .collect(),
        }
    }
}

impl From<visibility::GuestRefEntry> for GuestRefEntry {
    fn from(entry: visibility::GuestRefEntry) -> Self {
        Self {
            label: entry.label.into(),
            media_count: entry.media_count,
            child_count: entry.child_count,
        }
    }
}

fn ref_list(entries: Vec<visibility::GuestRefEntry>) -> GuestRefList {
    GuestRefList {
        refs: entries.into_iter().map(Into::into).collect(),
    }
}

fn ref_type(entry: visibility::GuestRefType) -> Result<GuestRefType, Problem> {
    let ref_type = entry.ref_type;
    Ok(GuestRefType {
        key: ref_type.key,
        built_in: ref_type.built_in,
        names: GuestRefTypeNames {
            en: ref_type.names.en,
            fr: ref_type.names.fr,
        },
        icon: named(ref_type.icon)?,
        color: named(ref_type.color)?,
        ref_count: entry.ref_count,
        sort_order: ref_type.sort_order.into(),
        grouping: ref_type.grouping.into(),
    })
}

fn nodes(content: Vec<ContentNode<services::Label>>) -> Vec<GuestContentNode> {
    content.into_iter().map(Into::into).collect()
}

impl From<ContentNode<services::Label>> for GuestContentNode {
    fn from(node: ContentNode<services::Label>) -> Self {
        match node {
            ContentNode::Paragraph(children) => Self::Paragraph {
                children: nodes(children),
            },
            ContentNode::Text(text) => Self::Text { text },
            ContentNode::LineBreak => Self::LineBreak,
            ContentNode::Emphasis(children) => Self::Emphasis {
                children: nodes(children),
            },
            ContentNode::Strong(children) => Self::Strong {
                children: nodes(children),
            },
            ContentNode::List { ordered, items } => Self::List {
                ordered,
                items: items.into_iter().map(nodes).collect(),
            },
            ContentNode::WebLink { address, children } => Self::WebLink {
                address,
                children: nodes(children),
            },
            ContentNode::RefLink { ref_node, label } => Self::RefLink {
                ref_node: ref_node.into(),
                label,
            },
        }
    }
}

impl From<visibility::GuestText> for GuestText {
    fn from(text: visibility::GuestText) -> Self {
        Self {
            content: nodes(text.content),
            tags: text.tags.into_iter().map(Into::into).collect(),
        }
    }
}

fn signed_in_routes() -> OpenApiRouter<ApplicationState> {
    OpenApiRouter::new()
        .routes(routes!(get_share))
        .routes(routes!(get_guest_date_tree))
        .routes(routes!(get_guest_timeline))
        .routes(routes!(get_guest_timeline_month))
        .routes(routes!(get_guest_media_item))
        .routes(routes!(get_guest_media_image))
        .routes(routes!(get_guest_media_original))
        .routes(routes!(get_guest_media_video_status))
        .routes(routes!(get_guest_media_video))
        .routes(routes!(list_guest_ref_types))
        .routes(routes!(list_guest_refs))
        .routes(routes!(get_guest_ref))
        .routes(routes!(list_guest_ref_children))
        .routes(routes!(list_guest_view_refs))
}

fn public_routes() -> OpenApiRouter<ApplicationState> {
    OpenApiRouter::new().routes(routes!(open_share_session))
}

pub(super) fn routes(state: &ApplicationState) -> OpenApiRouter<ApplicationState> {
    signed_in_routes()
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_share_session,
        ))
        .merge(public_routes())
}

pub(super) fn described_routes() -> OpenApiRouter<ApplicationState> {
    signed_in_routes().merge(public_routes())
}
