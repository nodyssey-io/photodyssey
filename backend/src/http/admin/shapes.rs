//! JSON shapes of refs and annotated texts.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::domain;
use crate::markup;
use crate::services;
use crate::storage::Origin;

/// The order of capture dates; items without a date come last in both.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) enum SortOrder {
    Ascending,
    Descending,
}

/// What photos are gathered under.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(in crate::http) enum Grouping {
    Month,
    Day,
    None,
}

impl From<SortOrder> for domain::SortOrder {
    fn from(order: SortOrder) -> Self {
        match order {
            SortOrder::Ascending => Self::Ascending,
            SortOrder::Descending => Self::Descending,
        }
    }
}

impl From<domain::SortOrder> for SortOrder {
    fn from(order: domain::SortOrder) -> Self {
        match order {
            domain::SortOrder::Ascending => Self::Ascending,
            domain::SortOrder::Descending => Self::Descending,
        }
    }
}

impl From<Grouping> for domain::Grouping {
    fn from(grouping: Grouping) -> Self {
        match grouping {
            Grouping::Month => Self::Month,
            Grouping::Day => Self::Day,
            Grouping::None => Self::None,
        }
    }
}

impl From<domain::Grouping> for Grouping {
    fn from(grouping: domain::Grouping) -> Self {
        match grouping {
            domain::Grouping::Month => Self::Month,
            domain::Grouping::Day => Self::Day,
            domain::Grouping::None => Self::None,
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefAncestor {
    #[schema(value_type = uuid::Uuid)]
    pub identifier: String,
    pub ref_type: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefLabel {
    #[schema(value_type = uuid::Uuid)]
    pub identifier: String,
    /// The key of the type.
    pub ref_type: String,
    pub name: String,
    /// From the root to the direct parent.
    pub ancestors: Vec<RefAncestor>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub(super) enum ContentNode {
    Paragraph {
        #[schema(no_recursion)]
        children: Vec<ContentNode>,
    },
    Text {
        text: String,
    },
    LineBreak,
    Emphasis {
        #[schema(no_recursion)]
        children: Vec<ContentNode>,
    },
    Strong {
        #[schema(no_recursion)]
        children: Vec<ContentNode>,
    },
    List {
        ordered: bool,
        #[schema(no_recursion)]
        items: Vec<Vec<ContentNode>>,
    },
    WebLink {
        address: String,
        #[schema(no_recursion)]
        children: Vec<ContentNode>,
    },
    RefLink {
        #[serde(rename = "refNode")]
        ref_node: RefLabel,
        #[schema(required = true)]
        label: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum TextIssueCode {
    UnknownRefType,
    AmbiguousRef,
    MalformedRef,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct TextIssue {
    /// Offsets in UTF-16 units of `raw`.
    pub start: u32,
    pub end: u32,
    pub code: TextIssueCode,
    /// The refs that a path could mean, when it is ambiguous.
    pub candidates: Vec<RefLabel>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct AnnotatedText {
    pub raw: String,
    pub content: Vec<ContentNode>,
    pub tags: Vec<RefLabel>,
    pub issues: Vec<TextIssue>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct RefEntry {
    #[serde(flatten)]
    pub label: RefLabel,
    /// Distinct items carrying the ref or a descendant.
    pub media_count: u64,
    pub child_count: u64,
    pub aliases: Vec<String>,
    /// The ref or an ancestor has an unexpired share link.
    pub shared: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum RefOrigin {
    Manual,
    Caption,
    Metadata,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct MediaRefEntry {
    pub ref_node: RefLabel,
    pub origins: Vec<RefOrigin>,
}

impl From<services::Label> for RefLabel {
    fn from(label: services::Label) -> Self {
        Self {
            identifier: label.identifier.to_string(),
            ref_type: label.ref_type,
            name: label.name,
            ancestors: label
                .ancestors
                .into_iter()
                .map(|ancestor| RefAncestor {
                    identifier: ancestor.identifier.to_string(),
                    ref_type: ancestor.ref_type,
                    name: ancestor.name,
                })
                .collect(),
        }
    }
}

fn nodes(content: Vec<markup::ContentNode<services::Label>>) -> Vec<ContentNode> {
    content.into_iter().map(Into::into).collect()
}

impl From<markup::ContentNode<services::Label>> for ContentNode {
    fn from(node: markup::ContentNode<services::Label>) -> Self {
        match node {
            markup::ContentNode::Paragraph(children) => Self::Paragraph {
                children: nodes(children),
            },
            markup::ContentNode::Text(text) => Self::Text { text },
            markup::ContentNode::LineBreak => Self::LineBreak,
            markup::ContentNode::Emphasis(children) => Self::Emphasis {
                children: nodes(children),
            },
            markup::ContentNode::Strong(children) => Self::Strong {
                children: nodes(children),
            },
            markup::ContentNode::List { ordered, items } => Self::List {
                ordered,
                items: items.into_iter().map(nodes).collect(),
            },
            markup::ContentNode::WebLink { address, children } => Self::WebLink {
                address,
                children: nodes(children),
            },
            markup::ContentNode::RefLink { ref_node, label } => Self::RefLink {
                ref_node: ref_node.into(),
                label,
            },
        }
    }
}

impl From<services::Annotated> for AnnotatedText {
    fn from(text: services::Annotated) -> Self {
        Self {
            raw: text.raw,
            content: nodes(text.content),
            tags: text.tags.into_iter().map(Into::into).collect(),
            issues: text
                .issues
                .into_iter()
                .map(|issue| TextIssue {
                    start: issue.start,
                    end: issue.end,
                    code: match issue.code {
                        services::IssueCode::UnknownRefType => TextIssueCode::UnknownRefType,
                        services::IssueCode::AmbiguousRef => TextIssueCode::AmbiguousRef,
                        services::IssueCode::MalformedRef => TextIssueCode::MalformedRef,
                    },
                    candidates: issue.candidates.into_iter().map(Into::into).collect(),
                })
                .collect(),
        }
    }
}

impl From<services::RefEntry> for RefEntry {
    fn from(entry: services::RefEntry) -> Self {
        Self {
            label: entry.label.into(),
            media_count: entry.media_count,
            child_count: entry.child_count,
            aliases: entry.aliases,
            shared: entry.shared,
        }
    }
}

impl From<services::ItemRef> for MediaRefEntry {
    fn from(entry: services::ItemRef) -> Self {
        Self {
            ref_node: entry.label.into(),
            origins: entry
                .origins
                .into_iter()
                .map(|origin| match origin {
                    Origin::Manual => RefOrigin::Manual,
                    Origin::Caption => RefOrigin::Caption,
                    Origin::Metadata => RefOrigin::Metadata,
                })
                .collect(),
        }
    }
}
