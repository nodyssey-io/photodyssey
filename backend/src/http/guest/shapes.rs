//! What a guest is sent. Nothing here is shared with the admin responses but plain values.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::super::admin::{
    CapturePrecision, Grouping, MediaKindName, RefColor, RefIcon, SortOrder,
};

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestSecret {
    pub secret: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestRefAncestor {
    #[schema(value_type = uuid::Uuid)]
    pub identifier: String,
    pub ref_type: String,
    pub name: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestRefLabel {
    #[schema(value_type = uuid::Uuid)]
    pub identifier: String,
    /// The key of the type.
    pub ref_type: String,
    pub name: String,
    /// The ancestors a guest sees, from the root.
    pub ancestors: Vec<GuestRefAncestor>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestRefEntry {
    #[serde(flatten)]
    pub label: GuestRefLabel,
    /// Shared items carrying the ref or a descendant.
    pub media_count: u64,
    pub child_count: u64,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestRefList {
    pub refs: Vec<GuestRefEntry>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestRefTypeNames {
    #[schema(required = true)]
    pub en: Option<String>,
    #[schema(required = true)]
    pub fr: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestRefType {
    pub key: String,
    pub built_in: bool,
    pub names: GuestRefTypeNames,
    pub icon: RefIcon,
    pub color: RefColor,
    /// Refs of this type that a guest sees.
    pub ref_count: u64,
    pub sort_order: SortOrder,
    pub grouping: Grouping,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestRefTypeList {
    pub ref_types: Vec<GuestRefType>,
}

#[derive(Serialize, ToSchema)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub(in crate::http) enum GuestContentNode {
    Paragraph {
        #[schema(no_recursion)]
        children: Vec<GuestContentNode>,
    },
    Text {
        text: String,
    },
    LineBreak,
    Emphasis {
        #[schema(no_recursion)]
        children: Vec<GuestContentNode>,
    },
    Strong {
        #[schema(no_recursion)]
        children: Vec<GuestContentNode>,
    },
    List {
        ordered: bool,
        #[schema(no_recursion)]
        items: Vec<Vec<GuestContentNode>>,
    },
    WebLink {
        address: String,
        #[schema(no_recursion)]
        children: Vec<GuestContentNode>,
    },
    RefLink {
        #[serde(rename = "refNode")]
        ref_node: GuestRefLabel,
        #[schema(required = true)]
        label: Option<String>,
    },
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestText {
    pub content: Vec<GuestContentNode>,
    pub tags: Vec<GuestRefLabel>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestMediaSummary {
    #[schema(value_type = uuid::Uuid)]
    pub identifier: String,
    pub media_kind: MediaKindName,
    pub width: u32,
    pub height: u32,
    #[schema(required = true)]
    pub duration_seconds: Option<f64>,
    #[schema(required = true)]
    pub captured_at_local: Option<String>,
    pub high_dynamic_range: bool,
    pub has_motion: bool,
    pub image_version: String,
    /// A `ThumbHash` in standard base64.
    #[schema(required = true)]
    pub placeholder: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestMediaDetail {
    #[serde(flatten)]
    pub summary: GuestMediaSummary,
    #[schema(required = true)]
    pub capture_offset_minutes: Option<i32>,
    #[schema(required = true)]
    pub capture_precision: Option<CapturePrecision>,
    pub capture_date_uncertain: bool,
    #[schema(required = true)]
    pub camera: Option<String>,
    #[schema(required = true)]
    pub lens: Option<String>,
    #[schema(required = true)]
    pub exposure_time_seconds: Option<f64>,
    #[schema(required = true)]
    pub aperture: Option<f64>,
    #[schema(required = true)]
    pub sensitivity: Option<i64>,
    #[schema(required = true)]
    pub focal_length_millimetres: Option<f64>,
    #[schema(required = true)]
    pub latitude: Option<f64>,
    #[schema(required = true)]
    pub longitude: Option<f64>,
    #[schema(required = true)]
    pub caption: Option<GuestText>,
    pub refs: Vec<GuestRefLabel>,
    pub original_available: bool,
}

#[allow(clippy::struct_excessive_bools)] // Independent choices, each on or off.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestShareOptions {
    pub captions: bool,
    /// Whether the refs outside the shared one come with their text and cover.
    pub ref_texts: bool,
    pub capture_date: bool,
    pub camera_metadata: bool,
    pub location: bool,
    pub originals: bool,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestShare {
    pub ref_node: GuestRefEntry,
    #[schema(required = true)]
    pub text: Option<GuestText>,
    #[schema(required = true)]
    pub cover: Option<GuestMediaSummary>,
    pub item_count: u64,
    /// Those of the items that are videos.
    pub video_count: u64,
    pub sort_order: SortOrder,
    pub grouping: Grouping,
    pub options: GuestShareOptions,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestRefDetail {
    #[serde(flatten)]
    pub entry: GuestRefEntry,
    #[schema(required = true)]
    pub text: Option<GuestText>,
    #[schema(required = true)]
    pub cover: Option<GuestMediaSummary>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestDayCount {
    pub day: u8,
    pub count: u64,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestMonthCount {
    pub month: u8,
    pub count: u64,
    pub days: Vec<GuestDayCount>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestYearCount {
    pub year: u16,
    pub count: u64,
    pub months: Vec<GuestMonthCount>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestDateTree {
    pub total_count: u64,
    pub undated_count: u64,
    pub years: Vec<GuestYearCount>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestTimelineDayCount {
    /// `2026-07-14`.
    pub day: String,
    pub count: u64,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestTimelineMonthCount {
    /// `2026-07` or `undated`.
    pub month: String,
    pub count: u64,
    /// In the order of the timeline, when asked for; `null` for undated items.
    #[schema(required = true)]
    pub days: Option<Vec<GuestTimelineDayCount>>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestTimeline {
    pub total_count: u64,
    pub months: Vec<GuestTimelineMonthCount>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) struct GuestTimelineMonth {
    pub month: String,
    pub items: Vec<GuestMediaSummary>,
}
