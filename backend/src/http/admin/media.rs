//! The timeline, the media items and their files.

use std::fmt::Write as _;

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use tower_http::services::ServeFile;
use utoipa::{IntoParams, ToSchema};

use super::super::{ApplicationState, Problem, ProblemCode};
use super::refs::ref_identifier;
use super::shapes::{AnnotatedText, MediaRefEntry, RefLabel, SortOrder};
use crate::domain::{
    self, DateFilter, Folder, MAXIMUM_RATING, MediaIdentifier, MediaKind, MonthKey,
};
use crate::imaging::ImageSize;
use crate::indexing::VideoState;
use crate::services;

/// An image address changes with its content, so what it returns never does.
pub(in crate::http) const LASTING: &str = "private, max-age=31536000, immutable";
/// A smaller image standing in for one that cannot be generated now.
pub(in crate::http) const PASSING: &str = "private, max-age=60";

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = DayCount)]
pub(super) struct DayNode {
    day: u8,
    count: u64,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = MonthCount)]
pub(super) struct MonthNode {
    month: u8,
    count: u64,
    days: Vec<DayNode>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = YearCount)]
pub(super) struct YearNode {
    year: u16,
    count: u64,
    months: Vec<MonthNode>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct DateTree {
    total_count: u64,
    undated_count: u64,
    years: Vec<YearNode>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct FolderNode {
    /// The value of the folder filter.
    key: String,
    name: String,
    count: u64,
    #[schema(no_recursion)]
    children: Vec<FolderNode>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct FolderTree {
    /// One for each source directory that has items.
    folders: Vec<FolderNode>,
}

fn folder_node(key: String, name: String, node: services::FolderNode) -> FolderNode {
    FolderNode {
        children: node
            .children
            .into_iter()
            .map(|(name, child)| folder_node(format!("{key}/{name}"), name, child))
            .collect(),
        key,
        name,
        count: node.count,
    }
}

#[utoipa::path(
    get,
    path = "/api/admin/folders",
    operation_id = "getFolderTree",
    responses(
        (status = OK, body = FolderTree),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_folder_tree(
    State(state): State<ApplicationState>,
) -> Result<Json<FolderTree>, Problem> {
    let folders = state.library.folders().await?;
    Ok(Json(FolderTree {
        folders: folders
            .into_iter()
            .map(|source| folder_node(source.identifier, source.name, source.folder))
            .collect(),
    }))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(in crate::http) struct DateQuery {
    /// `2026`, `2026-07`, `2026-07-14` or `undated`; everything without it.
    date: Option<String>,
    /// Up to 10 ref identifiers, separated by commas: items carrying all of them or their
    /// descendants.
    refs: Option<String>,
    /// The last ref only matches items that carry it itself.
    direct: Option<bool>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(in crate::http) struct OrderQuery {
    /// Newest first without it. Items without a date come last in both orders.
    pub(in crate::http) order: Option<SortOrder>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(in crate::http) struct DaysQuery {
    /// Also count the items of each day.
    pub(in crate::http) days: Option<bool>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct TimelineDayCount {
    /// `2026-07-14`.
    day: String,
    count: u64,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = TimelineMonthCount)]
pub(super) struct TimelineEntry {
    /// `2026-07` or `undated`.
    month: String,
    count: u64,
    /// In the order of the timeline, when asked for; `null` for undated items.
    #[schema(required = true)]
    days: Option<Vec<TimelineDayCount>>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct Timeline {
    total_count: u64,
    months: Vec<TimelineEntry>,
    /// Of the types of ref the view has; empty for a view too small to say anything.
    ref_type_coverage: Vec<RefTypeCoverage>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefTypeCoverage {
    ref_type: String,
    /// Of the items of the view, rounded down.
    percentage: u64,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = MediaKind)]
pub(in crate::http) enum MediaKindName {
    Photo,
    Video,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct MediaSummary {
    #[schema(value_type = uuid::Uuid)]
    identifier: String,
    media_kind: MediaKindName,
    width: u32,
    height: u32,
    #[schema(required = true)]
    duration_seconds: Option<f64>,
    #[schema(required = true)]
    captured_at_local: Option<String>,
    high_dynamic_range: bool,
    has_motion: bool,
    image_version: String,
    /// A `ThumbHash` in standard base64.
    #[schema(required = true)]
    placeholder: Option<String>,
}

impl From<domain::MediaSummary> for MediaSummary {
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

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct TimelineMonth {
    month: String,
    items: Vec<TimelineItem>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct TimelineItem {
    #[serde(flatten)]
    summary: MediaSummary,
    /// The types of the refs it carries.
    ref_types: Vec<String>,
    /// The types that only the parents of its refs have.
    inherited_ref_types: Vec<String>,
    /// Its original is found nowhere.
    missing: bool,
    /// Stars, 0 for none.
    #[schema(minimum = 0, maximum = 5)]
    rating: u8,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) enum CapturePrecision {
    Year,
    Month,
    Day,
    Instant,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = MediaFileStatus)]
pub(super) enum FileStatus {
    Present,
    Missing,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct MediaFile {
    path: String,
    size_bytes: u64,
    status: FileStatus,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct MediaDetail {
    #[serde(flatten)]
    summary: MediaSummary,
    #[schema(required = true)]
    capture_offset_minutes: Option<i32>,
    #[schema(required = true)]
    capture_precision: Option<CapturePrecision>,
    capture_date_uncertain: bool,
    #[schema(required = true)]
    camera: Option<String>,
    #[schema(required = true)]
    lens: Option<String>,
    #[schema(required = true)]
    exposure_time_seconds: Option<f64>,
    #[schema(required = true)]
    aperture: Option<f64>,
    #[schema(required = true)]
    sensitivity: Option<i64>,
    #[schema(required = true)]
    focal_length_millimetres: Option<f64>,
    #[schema(required = true)]
    latitude: Option<f64>,
    #[schema(required = true)]
    longitude: Option<f64>,
    files: Vec<MediaFile>,
    caption: AnnotatedText,
    caption_revision: i64,
    refs: Vec<MediaRefEntry>,
    never_shared: bool,
    /// Stars, 0 for none.
    #[schema(minimum = 0, maximum = 5)]
    rating: u8,
    /// Refs with an unexpired share link through which guests see the item.
    shared_through: Vec<RefLabel>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ImageSize)]
pub(in crate::http) enum ImageSizeName {
    Thumbnail,
    Preview,
    Full,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct ImageQuery {
    /// The `imageVersion` of the item, which makes the address change with the content.
    #[allow(dead_code)] // Only there to differ: the current image is served whatever it says.
    version: Option<String>,
}

pub(in crate::http) fn filter(
    query: Result<Query<DateQuery>, QueryRejection>,
) -> Result<services::Filter, Problem> {
    let malformed = || Problem::new(ProblemCode::MalformedRequest);
    let Query(query) = query.map_err(|_| malformed())?;
    let date = DateFilter::parse(query.date.as_deref()).ok_or_else(malformed)?;
    let refs: Vec<&str> = query
        .refs
        .as_deref()
        .map_or_default(|refs| refs.split(',').filter(|one| !one.is_empty()).collect());
    if refs.len() > services::MAXIMUM_FILTER_REFS {
        return Err(malformed());
    }
    Ok(services::Filter {
        date,
        // Guests share this reading of the address: folders are for admins to add.
        folder: None,
        missing: false,
        rating: None,
        refs: refs
            .into_iter()
            .map(ref_identifier)
            .collect::<Result<_, _>>()?,
        direct: query.direct.unwrap_or(false),
    })
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct AdminQuery {
    /// A source directory identifier, followed or not by `/` and a path inside it: items
    /// with a file there.
    folder: Option<String>,
    /// Only the items whose original is found nowhere.
    missing: Option<bool>,
    /// Only the items with at least this many stars, from 1 to 5.
    #[param(minimum = 1, maximum = 5)]
    rating: Option<i64>,
}

pub(super) fn folder(text: Option<&str>) -> Result<Option<Folder>, Problem> {
    text.map(|text| Folder::parse(text).ok_or_else(|| ProblemCode::MalformedRequest.into()))
        .transpose()
}

/// A number of stars between `least` and the most there can be.
pub(super) fn stars(value: i64, least: u8) -> Result<u8, Problem> {
    u8::try_from(value)
        .ok()
        .filter(|stars| (least..=MAXIMUM_RATING).contains(stars))
        .ok_or_else(|| ProblemCode::MalformedRequest.into())
}

/// Asking for at least no star would filter nothing: it is refused.
pub(super) fn rating_filter(value: Option<i64>) -> Result<Option<u8>, Problem> {
    value.map(|value| stars(value, 1)).transpose()
}

/// The filter of an admin, which may also name a folder, or ask for the missing originals
/// or a number of stars.
pub(super) fn admin_filter(
    query: Result<Query<DateQuery>, QueryRejection>,
    admin_query: Result<Query<AdminQuery>, QueryRejection>,
) -> Result<services::Filter, Problem> {
    let mut filter = filter(query)?;
    let admin = accepted(admin_query)?;
    filter.folder = folder(admin.folder.as_deref())?;
    filter.missing = admin.missing.unwrap_or(false);
    filter.rating = rating_filter(admin.rating)?;
    Ok(filter)
}

pub(in crate::http) fn accepted<T>(query: Result<Query<T>, QueryRejection>) -> Result<T, Problem> {
    query
        .map(|Query(query)| query)
        .map_err(|_| ProblemCode::MalformedRequest.into())
}

fn order(query: Result<Query<OrderQuery>, QueryRejection>) -> Result<domain::SortOrder, Problem> {
    Ok(accepted(query)?.order.map_or_default(Into::into))
}

pub(super) fn media_identifier(text: &str) -> Result<MediaIdentifier, Problem> {
    MediaIdentifier::parse(text).ok_or_else(|| ProblemCode::NotFound.into())
}

#[utoipa::path(
    get,
    path = "/api/admin/dates",
    operation_id = "getDateTree",
    responses(
        (status = OK, body = DateTree),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_date_tree(
    State(state): State<ApplicationState>,
) -> Result<Json<DateTree>, Problem> {
    let tree = state.library.date_tree().await?;
    let mut years: Vec<YearNode> = Vec::new();
    let mut total = tree.undated;
    for entry in tree.days {
        let part = |range| entry.day.get::<std::ops::Range<usize>>(range);
        let (Some(year), Some(month), Some(day)) = (
            part(0..4).and_then(|text| text.parse().ok()),
            part(5..7).and_then(|text| text.parse().ok()),
            part(8..10).and_then(|text| text.parse().ok()),
        ) else {
            return Err(ProblemCode::InternalError.into());
        };
        total += entry.count;
        if years.last().is_none_or(|node| node.year != year) {
            years.push(YearNode {
                year,
                count: 0,
                months: Vec::new(),
            });
        }
        let Some(year) = years.last_mut() else {
            continue;
        };
        year.count += entry.count;
        if year.months.last().is_none_or(|node| node.month != month) {
            year.months.push(MonthNode {
                month,
                count: 0,
                days: Vec::new(),
            });
        }
        if let Some(month) = year.months.last_mut() {
            month.count += entry.count;
            month.days.push(DayNode {
                day,
                count: entry.count,
            });
        }
    }
    Ok(Json(DateTree {
        total_count: total,
        undated_count: tree.undated,
        years,
    }))
}

#[utoipa::path(
    get,
    path = "/api/admin/timeline",
    operation_id = "getTimeline",
    params(DateQuery, AdminQuery, OrderQuery, DaysQuery),
    responses(
        (status = OK, body = Timeline),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_timeline(
    State(state): State<ApplicationState>,
    query: Result<Query<DateQuery>, QueryRejection>,
    admin_query: Result<Query<AdminQuery>, QueryRejection>,
    order_query: Result<Query<OrderQuery>, QueryRejection>,
    days_query: Result<Query<DaysQuery>, QueryRejection>,
) -> Result<Json<Timeline>, Problem> {
    let filter = admin_filter(query, admin_query)?;
    let order = order(order_query)?;
    let with_days = accepted(days_query)?.days.unwrap_or(false);
    let timeline = if filter.refs.is_empty()
        && filter.folder.is_none()
        && !filter.missing
        && filter.rating.is_none()
    {
        state.library.timeline(&filter.date).await?
    } else {
        state.annotations.timeline(&filter).await?
    }
    .in_order(order);
    let total_count = timeline.months.iter().map(|month| month.count).sum();
    let ref_type_coverage = state
        .annotations
        .ref_type_coverage(&filter, total_count)
        .await?
        .into_iter()
        .map(|one| RefTypeCoverage {
            ref_type: one.ref_type,
            percentage: one.percentage,
        })
        .collect();
    Ok(Json(Timeline {
        total_count,
        ref_type_coverage,
        months: timeline
            .months
            .into_iter()
            .map(|month| TimelineEntry {
                month: month.month.to_string(),
                count: month.count,
                days: (with_days && month.month != MonthKey::Undated).then(|| {
                    month
                        .days
                        .into_iter()
                        .map(|day| TimelineDayCount {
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
    path = "/api/admin/timeline/{month}",
    operation_id = "getTimelineMonth",
    params(
        ("month" = String, Path, description = "`2026-07` or `undated`"),
        DateQuery,
        AdminQuery,
        OrderQuery,
    ),
    responses(
        (status = OK, body = TimelineMonth),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_timeline_month(
    State(state): State<ApplicationState>,
    Path(month): Path<String>,
    query: Result<Query<DateQuery>, QueryRejection>,
    admin_query: Result<Query<AdminQuery>, QueryRejection>,
    order_query: Result<Query<OrderQuery>, QueryRejection>,
) -> Result<Json<TimelineMonth>, Problem> {
    let month =
        MonthKey::parse(&month).ok_or_else(|| Problem::new(ProblemCode::MalformedRequest))?;
    let filter = admin_filter(query, admin_query)?;
    let order = order(order_query)?;
    let items = if filter.refs.is_empty()
        && filter.folder.is_none()
        && !filter.missing
        && filter.rating.is_none()
    {
        state
            .library
            .timeline_month(month, &filter.date, order)
            .await?
    } else {
        state
            .annotations
            .timeline_month(month, &filter, order)
            .await?
    };
    let mut types = state.annotations.ref_types_of(&items).await?;
    let missing = state.annotations.missing_among(&items).await?;
    let ratings = state.annotations.ratings_of(&items).await?;
    Ok(Json(TimelineMonth {
        month: month.to_string(),
        items: items
            .into_iter()
            .map(|item| {
                let carried = types
                    .remove(&item.identifier.to_string())
                    .unwrap_or_default();
                TimelineItem {
                    missing: missing.contains(&item.identifier.to_string()),
                    rating: ratings
                        .get(&item.identifier.to_string())
                        .copied()
                        .unwrap_or_default(),
                    ref_types: carried.own,
                    inherited_ref_types: carried.inherited,
                    summary: item.into(),
                }
            })
            .collect(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/admin/media/{identifier}",
    operation_id = "getMediaItem",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = MediaDetail),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_media_item(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<Json<MediaDetail>, Problem> {
    let identifier = media_identifier(&identifier)?;
    Ok(Json(media_detail(&state, identifier).await?))
}

pub(super) async fn media_detail(
    state: &ApplicationState,
    identifier: MediaIdentifier,
) -> Result<MediaDetail, Problem> {
    let (detail, places) = state.library.media_item(identifier).await?;
    let annotations = state.annotations.media_annotations(identifier).await?;
    let exposure = detail.exposure;
    Ok(MediaDetail {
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
        files: places
            .into_iter()
            .map(|place| MediaFile {
                path: place.path,
                size_bytes: place.size_bytes,
                status: if place.missing {
                    FileStatus::Missing
                } else {
                    FileStatus::Present
                },
            })
            .collect(),
        caption: annotations.caption.into(),
        caption_revision: annotations.revision,
        refs: annotations.refs.into_iter().map(Into::into).collect(),
        never_shared: annotations.never_shared,
        rating: annotations.rating,
        shared_through: annotations
            .shared_through
            .into_iter()
            .map(Into::into)
            .collect(),
    })
}

#[utoipa::path(
    get,
    path = "/api/admin/media/{identifier}/images/{size}",
    operation_id = "getMediaImage",
    params(("identifier" = uuid::Uuid, Path), ("size" = ImageSizeName, Path), ImageQuery),
    responses(
        (status = OK, body = Vec<u8>, content_type = "image/jpeg"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_media_image(
    State(state): State<ApplicationState>,
    Path((identifier, size)): Path<(String, String)>,
) -> Result<Response, Problem> {
    let identifier = media_identifier(&identifier)?;
    let size = match size.as_str() {
        "thumbnail" => ImageSize::Thumbnail,
        "preview" => ImageSize::Preview,
        "full" => ImageSize::Full,
        _ => return Err(ProblemCode::NotFound.into()),
    };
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

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = VideoState)]
pub(in crate::http) enum VideoStateName {
    Preparing,
    Ready,
    Failed,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct VideoStatus {
    state: VideoStateName,
    /// How far the conversion is.
    percentage: u8,
}

impl From<VideoState> for VideoStatus {
    fn from(state: VideoState) -> Self {
        let (state, percentage) = match state {
            VideoState::Preparing { percentage } => (VideoStateName::Preparing, percentage),
            VideoState::Ready => (VideoStateName::Ready, 100),
            VideoState::Failed => (VideoStateName::Failed, 0),
        };
        Self { state, percentage }
    }
}

/// Serves a file without its date, which only says when it was last watched.
pub(in crate::http) async fn undated_file(
    path: &std::path::Path,
    mut request: Request,
) -> Result<Response, Problem> {
    for name in [
        header::IF_MODIFIED_SINCE,
        header::IF_UNMODIFIED_SINCE,
        header::IF_MATCH,
        header::IF_NONE_MATCH,
        header::IF_RANGE,
    ] {
        request.headers_mut().remove(name);
    }
    let mut response = ServeFile::new(path)
        .try_call(request)
        .await
        .map_err(|_| Problem::new(ProblemCode::NotFound))?
        .map(Body::new);
    let headers = response.headers_mut();
    headers.remove(header::LAST_MODIFIED);
    headers.remove(header::ETAG);
    Ok(response)
}

pub(in crate::http) async fn video_response(
    path: &std::path::Path,
    request: Request,
) -> Result<Response, Problem> {
    let mut response = undated_file(path, request).await?;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("video/mp4"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(LASTING));
    Ok(response)
}

/// Starts the conversion of the video if needed: ask again until it is over.
#[utoipa::path(
    get,
    path = "/api/admin/media/{identifier}/video/status",
    operation_id = "getMediaVideoStatus",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = VideoStatus),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_media_video_status(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<Json<VideoStatus>, Problem> {
    let identifier = media_identifier(&identifier)?;
    Ok(Json(state.library.video_state(identifier).await?.into()))
}

#[utoipa::path(
    get,
    path = "/api/admin/media/{identifier}/video",
    operation_id = "getMediaVideo",
    params(("identifier" = uuid::Uuid, Path), ImageQuery),
    responses(
        (status = OK, body = Vec<u8>, content_type = "video/mp4"),
        (status = PARTIAL_CONTENT, body = Vec<u8>, content_type = "video/mp4"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_media_video(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
    request: Request,
) -> Result<Response, Problem> {
    let identifier = media_identifier(&identifier)?;
    video_response(&state.library.video(identifier).await?, request).await
}

/// `attachment` with the name of the file, in the two forms of RFC 6266.
pub(in crate::http) fn attachment(name: &[u8]) -> HeaderValue {
    let mut plain = String::new();
    let mut encoded = String::new();
    for &byte in name {
        let safe = byte.is_ascii_graphic() || byte == b' ';
        plain.push(if safe && byte != b'"' && byte != b'\\' {
            char::from(byte)
        } else {
            '_'
        });
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    HeaderValue::from_str(&format!(
        "attachment; filename=\"{plain}\"; filename*=UTF-8''{encoded}"
    ))
    .unwrap_or_else(|_| HeaderValue::from_static("attachment"))
}

#[utoipa::path(
    get,
    path = "/api/admin/media/{identifier}/original",
    operation_id = "getMediaOriginal",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = Vec<u8>, content_type = "application/octet-stream"),
        (status = PARTIAL_CONTENT, body = Vec<u8>, content_type = "application/octet-stream"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_media_original(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
    request: Request,
) -> Result<Response, Problem> {
    let identifier = media_identifier(&identifier)?;
    let original = state.library.original(identifier).await?;
    let mut response = ServeFile::new(&original.path)
        .try_call(request)
        .await
        .map_err(|_| Problem::new(ProblemCode::OriginalMissing))?
        .map(Body::new);
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_DISPOSITION, attachment(&original.name));
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(original.media_type),
    );
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_name_cannot_break_the_header() {
        let value = attachment("été \"1\"\n.jpg".as_bytes());
        assert_eq!(
            value.to_str().unwrap(),
            "attachment; filename=\"__t__ _1__.jpg\"; \
             filename*=UTF-8''%C3%A9t%C3%A9%20%221%22%0A.jpg"
        );
    }
}
