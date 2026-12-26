//! Ref types, refs, suggestions and text previews.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::super::problem::JsonBody;
use super::super::{ApplicationState, Problem, ProblemCode};
use super::media::MediaSummary;
use super::shapes::{AnnotatedText, Grouping, RefEntry, RefLabel, SortOrder};
use crate::domain::{self, RefIdentifier};
use crate::services;

/// A search is a few words.
const MAXIMUM_SEARCH_BYTES: usize = 2000;

pub(super) fn ref_identifier(text: &str) -> Result<RefIdentifier, Problem> {
    RefIdentifier::parse(text).ok_or_else(|| ProblemCode::NotFound.into())
}

fn accepted<T>(query: Result<Query<T>, QueryRejection>) -> Result<T, Problem> {
    query
        .map(|Query(query)| query)
        .map_err(|_| ProblemCode::MalformedRequest.into())
}

/// The name under which an icon or a color is stored.
fn name_of(value: impl Serialize) -> Result<String, Problem> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => Ok(name),
        _ => Err(ProblemCode::InternalError.into()),
    }
}

pub(in crate::http) fn named<T: DeserializeOwned>(name: String) -> Result<T, Problem> {
    serde_json::from_value(serde_json::Value::String(name))
        .map_err(|_| ProblemCode::InternalError.into())
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) enum RefIcon {
    Album,
    Country,
    Region,
    City,
    Place,
    Person,
    Animal,
    Event,
    Activity,
    Camera,
    Lens,
    Photographer,
    Keyword,
    Tag,
    Star,
    Heart,
    Food,
    Box,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) enum RefColor {
    Gray,
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    Blue,
    Purple,
    Pink,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefTypeNames {
    #[schema(required = true)]
    pub en: Option<String>,
    #[schema(required = true)]
    pub fr: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefType {
    pub key: String,
    pub built_in: bool,
    pub names: RefTypeNames,
    pub icon: RefIcon,
    pub color: RefColor,
    pub visible_to_guests: bool,
    pub ref_count: u64,
    /// How the photos of its refs are shown, unless a ref says otherwise.
    pub sort_order: SortOrder,
    pub grouping: Grouping,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefTypeList {
    pub ref_types: Vec<RefType>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct NewRefType {
    pub key: String,
    pub names: RefTypeNames,
    pub icon: RefIcon,
    pub color: RefColor,
    pub sort_order: SortOrder,
    pub grouping: Grouping,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefTypeChange {
    pub names: RefTypeNames,
    pub icon: RefIcon,
    pub color: RefColor,
    pub visible_to_guests: bool,
    pub sort_order: SortOrder,
    pub grouping: Grouping,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefList {
    pub refs: Vec<RefEntry>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefLabelList {
    pub refs: Vec<RefLabel>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefDetail {
    #[serde(flatten)]
    pub entry: RefEntry,
    pub description: AnnotatedText,
    pub revision: i64,
    #[schema(required = true)]
    pub cover: Option<MediaSummary>,
    /// Without a value, the one of the type applies.
    #[schema(required = true)]
    pub sort_order: Option<SortOrder>,
    #[schema(required = true)]
    pub grouping: Option<Grouping>,
}

/// How the photos of a ref are shown; `null` follows its type.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefDisplay {
    #[schema(required = true)]
    pub sort_order: Option<SortOrder>,
    #[schema(required = true)]
    pub grouping: Option<Grouping>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct NewRef {
    pub ref_type: String,
    pub name: String,
    #[schema(required = true, value_type = Option<uuid::Uuid>)]
    pub parent: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefChange {
    pub revision: i64,
    pub ref_type: String,
    pub name: String,
    #[schema(required = true, value_type = Option<uuid::Uuid>)]
    pub parent: Option<String>,
    pub aliases: Vec<String>,
    pub description: String,
    #[schema(required = true, value_type = Option<uuid::Uuid>)]
    pub cover: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefMerge {
    #[schema(value_type = uuid::Uuid)]
    pub into: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct RefListQuery {
    /// The key of a type.
    #[serde(rename = "type")]
    #[param(rename = "type")]
    pub ref_type: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefCounts {
    /// Items carrying the ref inside the filter.
    pub here: u64,
    pub library: u64,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct SuggestionQuery {
    pub text: Option<String>,
    /// 20 by default, 50 at most.
    pub limit: Option<u32>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefSuggestion {
    #[serde(flatten)]
    pub entry: RefEntry,
    #[schema(required = true)]
    pub matched_alias: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefSuggestionList {
    pub refs: Vec<RefSuggestion>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct TextPreviewRequest {
    pub text: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct NewRefSegment {
    pub ref_type: String,
    pub name: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct PendingRef {
    pub ref_type: String,
    pub name: String,
    pub ancestors: Vec<NewRefSegment>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct TextPreview {
    pub text: AnnotatedText,
    pub new_refs: Vec<PendingRef>,
}

impl From<RefTypeNames> for domain::RefTypeNames {
    fn from(names: RefTypeNames) -> Self {
        Self {
            en: names.en,
            fr: names.fr,
        }
    }
}

fn ref_type(entry: services::RefTypeEntry) -> Result<RefType, Problem> {
    let ref_type = entry.ref_type;
    Ok(RefType {
        key: ref_type.key,
        built_in: ref_type.built_in,
        names: RefTypeNames {
            en: ref_type.names.en,
            fr: ref_type.names.fr,
        },
        icon: named(ref_type.icon)?,
        color: named(ref_type.color)?,
        visible_to_guests: ref_type.visible_to_guests,
        ref_count: entry.ref_count,
        sort_order: ref_type.sort_order.into(),
        grouping: ref_type.grouping.into(),
    })
}

fn ref_list(entries: Vec<services::RefEntry>) -> RefList {
    RefList {
        refs: entries.into_iter().map(Into::into).collect(),
    }
}

impl From<services::RefDetail> for RefDetail {
    fn from(detail: services::RefDetail) -> Self {
        Self {
            entry: detail.entry.into(),
            description: detail.description.into(),
            revision: detail.revision,
            cover: detail.cover.map(Into::into),
            sort_order: detail.sort_order.map(Into::into),
            grouping: detail.grouping.map(Into::into),
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/admin/ref-types",
    operation_id = "listRefTypes",
    responses(
        (status = OK, body = RefTypeList),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_ref_types(
    State(state): State<ApplicationState>,
) -> Result<Json<RefTypeList>, Problem> {
    let types = state.annotations.ref_types().await?;
    Ok(Json(RefTypeList {
        ref_types: types.into_iter().map(ref_type).collect::<Result<_, _>>()?,
    }))
}

#[utoipa::path(
    post,
    path = "/api/admin/ref-types",
    operation_id = "createRefType",
    request_body = NewRefType,
    responses(
        (status = CREATED, body = RefType),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn create_ref_type(
    State(state): State<ApplicationState>,
    JsonBody(body): JsonBody<NewRefType>,
) -> Result<(StatusCode, Json<RefType>), Problem> {
    let created = state
        .annotations
        .create_ref_type(
            &body.key,
            &body.names.into(),
            services::RefTypeStyle {
                icon: &name_of(body.icon)?,
                color: &name_of(body.color)?,
                sort_order: body.sort_order.into(),
                grouping: body.grouping.into(),
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(ref_type(created)?)))
}

#[utoipa::path(
    put,
    path = "/api/admin/ref-types/{key}",
    operation_id = "updateRefType",
    params(("key" = String, Path)),
    request_body = RefTypeChange,
    responses(
        (status = OK, body = RefType),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn update_ref_type(
    State(state): State<ApplicationState>,
    Path(key): Path<String>,
    JsonBody(body): JsonBody<RefTypeChange>,
) -> Result<Json<RefType>, Problem> {
    let updated = state
        .annotations
        .update_ref_type(
            &key,
            &body.names.into(),
            services::RefTypeStyle {
                icon: &name_of(body.icon)?,
                color: &name_of(body.color)?,
                sort_order: body.sort_order.into(),
                grouping: body.grouping.into(),
            },
            body.visible_to_guests,
        )
        .await?;
    Ok(Json(ref_type(updated)?))
}

#[utoipa::path(
    delete,
    path = "/api/admin/ref-types/{key}",
    operation_id = "deleteRefType",
    params(("key" = String, Path)),
    responses(
        (status = NO_CONTENT),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn delete_ref_type(
    State(state): State<ApplicationState>,
    Path(key): Path<String>,
) -> Result<StatusCode, Problem> {
    state.annotations.delete_ref_type(&key).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/admin/refs",
    operation_id = "listRefs",
    params(RefListQuery),
    responses(
        (status = OK, body = RefList),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_refs(
    State(state): State<ApplicationState>,
    query: Result<Query<RefListQuery>, QueryRejection>,
) -> Result<Json<RefList>, Problem> {
    let query = accepted(query)?;
    let refs = state.annotations.refs_of_type(&query.ref_type).await?;
    Ok(Json(ref_list(refs)))
}

#[utoipa::path(
    post,
    path = "/api/admin/refs",
    operation_id = "createRef",
    request_body = NewRef,
    responses(
        (status = CREATED, body = RefDetail),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn create_ref(
    State(state): State<ApplicationState>,
    JsonBody(body): JsonBody<NewRef>,
) -> Result<(StatusCode, Json<RefDetail>), Problem> {
    let parent = body.parent.as_deref().map(ref_identifier).transpose()?;
    let created = state
        .annotations
        .create_ref(&body.ref_type, &body.name, parent)
        .await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

#[utoipa::path(
    get,
    path = "/api/admin/refs/{identifier}",
    operation_id = "getRef",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = RefDetail),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_ref(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<Json<RefDetail>, Problem> {
    let identifier = ref_identifier(&identifier)?;
    Ok(Json(state.annotations.ref_detail(identifier).await?.into()))
}

#[utoipa::path(
    put,
    path = "/api/admin/refs/{identifier}",
    operation_id = "updateRef",
    params(("identifier" = uuid::Uuid, Path)),
    request_body = RefChange,
    responses(
        (status = OK, body = RefDetail),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn update_ref(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
    JsonBody(body): JsonBody<RefChange>,
) -> Result<Json<RefDetail>, Problem> {
    let identifier = ref_identifier(&identifier)?;
    let change = services::RefChange {
        revision: body.revision,
        ref_type: body.ref_type,
        name: body.name,
        parent: body.parent.as_deref().map(ref_identifier).transpose()?,
        aliases: body.aliases,
        description: body.description,
        cover: body
            .cover
            .as_deref()
            .map(super::media::media_identifier)
            .transpose()?,
    };
    Ok(Json(
        state
            .annotations
            .update_ref(identifier, change)
            .await?
            .into(),
    ))
}

#[utoipa::path(
    put,
    path = "/api/admin/refs/{identifier}/display",
    operation_id = "setRefDisplay",
    params(("identifier" = uuid::Uuid, Path)),
    request_body = RefDisplay,
    responses(
        (status = OK, body = RefDetail),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn set_ref_display(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
    JsonBody(body): JsonBody<RefDisplay>,
) -> Result<Json<RefDetail>, Problem> {
    let identifier = ref_identifier(&identifier)?;
    let detail = state
        .annotations
        .set_ref_display(
            identifier,
            body.sort_order.map(Into::into),
            body.grouping.map(Into::into),
        )
        .await?;
    Ok(Json(detail.into()))
}

#[utoipa::path(
    delete,
    path = "/api/admin/refs/{identifier}",
    operation_id = "deleteRef",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = NO_CONTENT),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn delete_ref(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<StatusCode, Problem> {
    let identifier = ref_identifier(&identifier)?;
    state.annotations.delete_ref(identifier).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/admin/refs/{identifier}/children",
    operation_id = "listRefChildren",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = RefList),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_ref_children(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<Json<RefList>, Problem> {
    let identifier = ref_identifier(&identifier)?;
    let refs = state.annotations.ref_children(identifier).await?;
    Ok(Json(ref_list(refs)))
}

#[utoipa::path(
    post,
    path = "/api/admin/refs/{identifier}/merge",
    operation_id = "mergeRef",
    params(("identifier" = uuid::Uuid, Path)),
    request_body = RefMerge,
    responses(
        (status = OK, body = RefDetail),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn merge_ref(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
    JsonBody(body): JsonBody<RefMerge>,
) -> Result<Json<RefDetail>, Problem> {
    let identifier = ref_identifier(&identifier)?;
    let into = ref_identifier(&body.into)?;
    Ok(Json(
        state.annotations.merge_ref(identifier, into).await?.into(),
    ))
}

#[utoipa::path(
    get,
    path = "/api/admin/refs/{identifier}/backlinks",
    operation_id = "listRefBacklinks",
    params(("identifier" = uuid::Uuid, Path)),
    responses(
        (status = OK, body = RefLabelList),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn list_ref_backlinks(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
) -> Result<Json<RefLabelList>, Problem> {
    let identifier = ref_identifier(&identifier)?;
    let refs = state.annotations.backlinks(identifier).await?;
    Ok(Json(RefLabelList {
        refs: refs.into_iter().map(Into::into).collect(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/admin/refs/{identifier}/counts",
    operation_id = "getRefCounts",
    params(("identifier" = uuid::Uuid, Path), super::media::DateQuery, super::media::FolderQuery),
    responses(
        (status = OK, body = RefCounts),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn get_ref_counts(
    State(state): State<ApplicationState>,
    Path(identifier): Path<String>,
    query: Result<Query<super::media::DateQuery>, QueryRejection>,
    folder_query: Result<Query<super::media::FolderQuery>, QueryRejection>,
) -> Result<Json<RefCounts>, Problem> {
    let identifier = ref_identifier(&identifier)?;
    let filter = super::media::admin_filter(query, folder_query)?;
    let counts = state.annotations.ref_counts(identifier, &filter).await?;
    Ok(Json(RefCounts {
        here: counts.here,
        library: counts.library,
    }))
}

#[utoipa::path(
    get,
    path = "/api/admin/ref-suggestions",
    operation_id = "suggestRefs",
    params(SuggestionQuery),
    responses(
        (status = OK, body = RefSuggestionList),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn suggest_refs(
    State(state): State<ApplicationState>,
    query: Result<Query<SuggestionQuery>, QueryRejection>,
) -> Result<Json<RefSuggestionList>, Problem> {
    let query = accepted(query)?;
    let text = query.text.unwrap_or_default();
    if text.len() > MAXIMUM_SEARCH_BYTES {
        return Err(ProblemCode::MalformedRequest.into());
    }
    let found = state.annotations.suggestions(&text, query.limit).await?;
    Ok(Json(RefSuggestionList {
        refs: found
            .into_iter()
            .map(|one| RefSuggestion {
                entry: one.entry.into(),
                matched_alias: one.matched_alias,
            })
            .collect(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/admin/text-previews",
    operation_id = "previewText",
    request_body = TextPreviewRequest,
    responses(
        (status = OK, body = TextPreview),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn preview_text(
    State(state): State<ApplicationState>,
    JsonBody(body): JsonBody<TextPreviewRequest>,
) -> Result<Json<TextPreview>, Problem> {
    let (text, pending) = state.annotations.preview_text(&body.text).await?;
    Ok(Json(TextPreview {
        text: text.into(),
        new_refs: pending
            .into_iter()
            .map(|pending| PendingRef {
                ref_type: pending.ref_type,
                name: pending.name,
                ancestors: pending
                    .ancestors
                    .into_iter()
                    .map(|(ref_type, name)| NewRefSegment { ref_type, name })
                    .collect(),
            })
            .collect(),
    }))
}
