//! The share as a small library. Every method takes the scope of the guest.

use std::collections::{HashMap, HashSet};

use super::GuestScope;
use super::projection::{Cache, Projection, unusable_refs};
use crate::domain::{
    DateFilter, Grouping, MediaDetail, MediaIdentifier, MediaSummary, MonthKey, RefIdentifier,
    RefNumber, RefType, SortOrder, fold,
};
use crate::markup::ContentNode;
use crate::services::{Filter, Label, MAXIMUM_FILTER_REFS, Timeline};
use crate::storage::guest::{
    GuestRefFilter, Listed, count_shared_days, count_shared_view_refs, find_shared_detail,
    is_shared, list_shared,
};
use crate::storage::refs::{description_refs, stored_ref};
use crate::storage::sharing::described_refs;
use crate::storage::{Database, Origin, StorageError, Transaction};

#[derive(Debug, thiserror::Error)]
pub enum GuestError {
    /// What is outside the share and what does not exist are not told apart.
    #[error("not found")]
    NotFound,
    #[error("the request is malformed")]
    Malformed,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

#[derive(Debug, Clone)]
pub struct GuestText {
    pub content: Vec<ContentNode<Label>>,
    pub tags: Vec<Label>,
}

#[derive(Debug, Clone)]
pub struct GuestRefEntry {
    pub label: Label,
    pub media_count: u64,
    pub child_count: u64,
}

#[derive(Debug, Clone)]
pub struct GuestRefDetail {
    pub entry: GuestRefEntry,
    pub text: Option<GuestText>,
    pub cover: Option<MediaSummary>,
}

#[derive(Debug, Clone)]
pub struct GuestRefType {
    pub ref_type: RefType,
    pub ref_count: u64,
}

/// What a guest sees of the shared ref, and how to show it.
#[derive(Debug, Clone)]
pub struct SharedRef {
    pub detail: GuestRefDetail,
    pub item_count: u64,
    /// Those of the items that are videos.
    pub video_count: u64,
    pub sort_order: SortOrder,
    pub grouping: Grouping,
}

pub type GuestShare = SharedRef;

#[derive(Debug, Clone)]
pub struct GuestPreviewRef {
    pub label: Label,
    pub item_count: u64,
    /// Whether it has a text that only `include_ref_texts` lets out.
    pub has_text: bool,
}

/// What a share would show, for the admin who decides.
#[derive(Debug, Clone)]
pub struct GuestPreview {
    pub item_count: u64,
    pub video_count: u64,
    /// Visible refs that have such a text.
    pub ref_text_count: u64,
    /// The most carried first.
    pub refs: Vec<GuestPreviewRef>,
}

/// A photo as a guest sees it: what an option hides is absent.
#[derive(Debug, Clone)]
pub struct GuestDetail {
    pub detail: MediaDetail,
    pub caption: Option<GuestText>,
    pub refs: Vec<Label>,
}

/// The library as guests see it.
#[derive(Clone)]
pub struct GuestLibrary {
    database: Database,
    cache: Cache,
}

impl std::fmt::Debug for GuestLibrary {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GuestLibrary")
            .finish_non_exhaustive()
    }
}

/// Removes what the options of a share do not let out.
fn redact_summary(scope: &GuestScope, summary: &mut MediaSummary) {
    if !scope.options().include_capture_date {
        summary.captured_at_local = None;
    }
}

fn redact(scope: &GuestScope, detail: &mut MediaDetail) {
    let options = scope.options();
    redact_summary(scope, &mut detail.summary);
    if !options.include_capture_date {
        detail.capture_offset_minutes = None;
        detail.capture_precision = None;
        detail.capture_date_uncertain = false;
    }
    let exposure = &mut detail.exposure;
    if !options.include_camera_metadata {
        exposure.camera = None;
        exposure.lens = None;
        exposure.exposure_time_seconds = None;
        exposure.aperture = None;
        exposure.sensitivity = None;
        exposure.focal_length_millimetres = None;
    }
    if !options.include_location {
        exposure.latitude = None;
        exposure.longitude = None;
    }
}

impl GuestLibrary {
    #[must_use]
    pub fn new(database: Database) -> Self {
        Self {
            database,
            cache: Cache::default(),
        }
    }

    /// A transaction and the projection of what it sees.
    async fn open(&self, scope: &GuestScope) -> Result<(Transaction, Projection), GuestError> {
        let mut transaction = self.database.read().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        if catalog.node(scope.ref_node()).is_none() {
            return Err(GuestError::NotFound);
        }
        let projection = Projection::load(&mut transaction, catalog, &self.cache, *scope).await?;
        Ok((transaction, projection))
    }

    fn entry(projection: &Projection, number: RefNumber) -> Option<GuestRefEntry> {
        Some(GuestRefEntry {
            label: projection.label(number)?,
            media_count: projection.count(number),
            child_count: projection.children(number).len() as u64,
        })
    }

    fn entries(projection: &Projection, mut numbers: Vec<RefNumber>) -> Vec<GuestRefEntry> {
        numbers.sort_by_cached_key(|&number| {
            projection
                .catalog
                .node(number)
                .map(|node| (fold(&node.name), node.identifier.to_string()))
        });
        numbers
            .into_iter()
            .filter_map(|number| Self::entry(projection, number))
            .collect()
    }

    /// The entry, text and cover of a visible ref. Those of the shared ref and of what is
    /// inside it come with the share; those of the other refs only if its options say so.
    async fn detail_of(
        &self,
        transaction: &mut Transaction,
        projection: &Projection,
        number: RefNumber,
    ) -> Result<GuestRefDetail, GuestError> {
        let entry = Self::entry(projection, number).ok_or(GuestError::NotFound)?;
        let mut text = None;
        let mut cover = None;
        let scope = &projection.scope;
        let options = scope.options();
        let inside = projection.is_within_share(number);
        if inside || options.include_ref_texts {
            let stored = stored_ref(transaction, number)
                .await?
                .ok_or(GuestError::NotFound)?;
            // Inside the share, texts go with the captions.
            if !inside || options.include_captions {
                text = Self::text_of(transaction, projection, number, &stored.description).await?;
            }
            if let Some(item) = stored.cover
                && is_shared(transaction, scope, &item).await?
            {
                cover = self.database.summary_of(transaction, &item).await?;
                if let Some(cover) = &mut cover {
                    redact_summary(scope, cover);
                }
            }
        }
        Ok(GuestRefDetail { entry, text, cover })
    }

    /// The stored text of a ref as this guest may read it.
    async fn text_of(
        transaction: &mut Transaction,
        projection: &Projection,
        number: RefNumber,
        description: &str,
    ) -> Result<Option<GuestText>, GuestError> {
        let mentioned = description_refs(transaction, number).await?;
        Ok(projection.text(description, &mentioned))
    }

    pub async fn share(&self, scope: &GuestScope) -> Result<SharedRef, GuestError> {
        let (mut transaction, projection) = self.open(scope).await?;
        let number = scope.ref_node();
        let detail = self
            .detail_of(&mut transaction, &projection, number)
            .await?;
        let stored = stored_ref(&mut transaction, number)
            .await?
            .ok_or(GuestError::NotFound)?;
        let ref_type = projection
            .catalog
            .node(number)
            .and_then(|node| {
                projection
                    .catalog
                    .types()
                    .iter()
                    .find(|ref_type| ref_type.key == node.ref_type)
            })
            .ok_or(GuestError::NotFound)?;
        Ok(SharedRef {
            item_count: projection.item_count(),
            video_count: projection.video_count(),
            sort_order: stored.sort_order.unwrap_or(ref_type.sort_order),
            grouping: stored.grouping.unwrap_or(ref_type.grouping),
            detail,
        })
    }

    pub async fn ref_types(&self, scope: &GuestScope) -> Result<Vec<GuestRefType>, GuestError> {
        let (_transaction, projection) = self.open(scope).await?;
        let mut counts: HashMap<&str, u64> = HashMap::new();
        for number in projection.visible() {
            if let Some(node) = projection.catalog.node(number) {
                *counts.entry(node.ref_type.as_str()).or_default() += 1;
            }
        }
        Ok(projection
            .catalog
            .types()
            .iter()
            .filter_map(|ref_type| {
                Some(GuestRefType {
                    ref_count: *counts.get(ref_type.key.as_str())?,
                    ref_type: ref_type.clone(),
                })
            })
            .collect())
    }

    /// The visible refs of a type that have no visible ancestor of the same type. A type
    /// without any is as unknown as one that does not exist.
    pub async fn refs_of_type(
        &self,
        scope: &GuestScope,
        key: &str,
    ) -> Result<Vec<GuestRefEntry>, GuestError> {
        let (_transaction, projection) = self.open(scope).await?;
        let of_type = |number: RefNumber| {
            projection
                .catalog
                .node(number)
                .is_some_and(|node| node.ref_type == key)
        };
        let all: Vec<RefNumber> = projection.visible().filter(|&one| of_type(one)).collect();
        if all.is_empty() {
            return Err(GuestError::NotFound);
        }
        let roots = all
            .into_iter()
            .filter(|&number| {
                projection
                    .ancestors(number)
                    .iter()
                    .all(|ancestor| ancestor.ref_type != key)
            })
            .collect();
        Ok(Self::entries(&projection, roots))
    }

    pub async fn ref_detail(
        &self,
        scope: &GuestScope,
        identifier: RefIdentifier,
    ) -> Result<GuestRefDetail, GuestError> {
        let (mut transaction, projection) = self.open(scope).await?;
        let number = projection
            .number_of(identifier)
            .ok_or(GuestError::NotFound)?;
        self.detail_of(&mut transaction, &projection, number).await
    }

    pub async fn ref_children(
        &self,
        scope: &GuestScope,
        identifier: RefIdentifier,
    ) -> Result<Vec<GuestRefEntry>, GuestError> {
        let (_transaction, projection) = self.open(scope).await?;
        let number = projection
            .number_of(identifier)
            .ok_or(GuestError::NotFound)?;
        Ok(Self::entries(
            &projection,
            projection.children(number).to_vec(),
        ))
    }

    /// A transaction, and the refs of a filter as conditions on the shared photos.
    async fn filtered(
        &self,
        scope: &GuestScope,
        filter: &Filter,
    ) -> Result<(Transaction, Vec<GuestRefFilter>, Vec<RefNumber>), GuestError> {
        if filter.refs.len() > MAXIMUM_FILTER_REFS {
            return Err(GuestError::Malformed);
        }
        if filter.refs.is_empty() {
            return Ok((self.database.read().await?, Vec::new(), Vec::new()));
        }
        let (transaction, projection) = self.open(scope).await?;
        let mut refs = Vec::new();
        for (index, &identifier) in filter.refs.iter().enumerate() {
            let number = projection
                .number_of(identifier)
                .ok_or(GuestError::NotFound)?;
            let direct = filter.direct && index + 1 == filter.refs.len();
            // What every shared photo carries selects all of them.
            if direct || !projection.covers_share(number) {
                refs.push(GuestRefFilter { number, direct });
            }
        }
        let unusable = unusable_refs(&projection.catalog, scope);
        Ok((transaction, refs, unusable))
    }

    /// Without capture dates, every shared photo is undated.
    pub async fn timeline(
        &self,
        scope: &GuestScope,
        filter: &Filter,
    ) -> Result<Timeline, GuestError> {
        let (mut transaction, refs, unusable) = self.filtered(scope, filter).await?;
        let dated = scope.options().include_capture_date;
        let date = match &filter.date {
            date if dated => date.clone(),
            DateFilter::All | DateFilter::Undated => DateFilter::All,
            DateFilter::Prefix(_) => return Ok(Timeline { months: Vec::new() }),
        };
        let days = count_shared_days(&mut transaction, scope, &date, &refs, &unusable).await?;
        let mut timeline = Timeline { months: Vec::new() };
        if dated {
            for (day, count) in days {
                timeline.add(day, count)?;
            }
        } else {
            let count: u64 = days.into_iter().map(|day| day.1).sum();
            if count > 0 {
                timeline.add(None, count)?;
            }
        }
        Ok(timeline)
    }

    /// The visible refs found in the photos of a view, counted within it. Those of the filter,
    /// and what every shared photo carries, say nothing and are left out.
    pub async fn view_refs(
        &self,
        scope: &GuestScope,
        filter: &Filter,
    ) -> Result<Vec<GuestRefEntry>, GuestError> {
        let (_, refs, _) = self.filtered(scope, filter).await?;
        let (mut transaction, projection) = self.open(scope).await?;
        let dated = scope.options().include_capture_date;
        let date = match &filter.date {
            date if dated => date.clone(),
            DateFilter::All | DateFilter::Undated => DateFilter::All,
            DateFilter::Prefix(_) => return Ok(Vec::new()),
        };
        let unusable = unusable_refs(&projection.catalog, scope);
        let counts: HashMap<RefNumber, u64> =
            count_shared_view_refs(&mut transaction, scope, &date, &refs, &unusable)
                .await?
                .into_iter()
                .collect();
        let chosen: HashSet<RefNumber> = filter
            .refs
            .iter()
            .filter_map(|&identifier| projection.number_of(identifier))
            .flat_map(|number| projection.catalog.chain(number))
            .map(|node| node.number)
            .collect();
        let numbers = counts
            .keys()
            .copied()
            .filter(|&number| !chosen.contains(&number) && !projection.covers_share(number))
            .collect();
        let mut entries = Self::entries(&projection, numbers);
        for entry in &mut entries {
            if let Some(number) = projection.number_of(entry.label.identifier) {
                entry.media_count = counts.get(&number).copied().unwrap_or(0);
            }
        }
        Ok(entries)
    }

    pub async fn timeline_month(
        &self,
        scope: &GuestScope,
        month: MonthKey,
        filter: &Filter,
        order: SortOrder,
    ) -> Result<Vec<MediaSummary>, GuestError> {
        let (mut transaction, refs, unusable) = self.filtered(scope, filter).await?;
        let dated = scope.options().include_capture_date;
        let listed = match month.range() {
            // Without dates, the only month is the one of all photos.
            None if !dated => match filter.date {
                DateFilter::All | DateFilter::Undated => Listed::All,
                DateFilter::Prefix(_) => return Ok(Vec::new()),
            },
            None if filter.date.includes_undated() => Listed::Undated,
            Some(month) if dated => {
                let range = filter.date.range().map(|range| month.intersection(&range));
                match range {
                    Some(range) if range.lower < range.upper => Listed::Captured(range),
                    _ => return Ok(Vec::new()),
                }
            }
            _ => return Ok(Vec::new()),
        };
        let mut items =
            list_shared(&mut transaction, scope, &listed, &refs, &unusable, order).await?;
        for item in &mut items {
            redact_summary(scope, item);
        }
        Ok(items)
    }

    /// Refuses a photo that is not shared, as one that does not exist.
    pub async fn require_shared(
        &self,
        scope: &GuestScope,
        item: MediaIdentifier,
    ) -> Result<(), GuestError> {
        let mut transaction = self.database.read().await?;
        if is_shared(&mut transaction, scope, &item.to_string()).await? {
            Ok(())
        } else {
            Err(GuestError::NotFound)
        }
    }

    pub async fn media_item(
        &self,
        scope: &GuestScope,
        item: MediaIdentifier,
    ) -> Result<GuestDetail, GuestError> {
        let (mut transaction, projection) = self.open(scope).await?;
        let item = item.to_string();
        let mut detail = find_shared_detail(&mut transaction, scope, &item)
            .await?
            .ok_or(GuestError::NotFound)?;
        let stored = self
            .database
            .item_annotations(&mut transaction, &item)
            .await?
            .ok_or(GuestError::NotFound)?;
        redact(scope, &mut detail);
        let captions = scope.options().include_captions;
        let caption = captions
            .then(|| projection.text(&stored.caption, &stored.caption_refs()))
            .flatten();
        let mut numbers: Vec<RefNumber> = stored
            .refs
            .iter()
            .filter(|(_, origin)| captions || *origin != Origin::Caption)
            .map(|(number, _)| *number)
            .collect();
        numbers.dedup();
        let mut refs: Vec<Label> = numbers
            .into_iter()
            .filter_map(|number| projection.label(number))
            .collect();
        let position = |key: &str| {
            projection
                .catalog
                .types()
                .iter()
                .position(|ref_type| ref_type.key == key)
        };
        refs.sort_by_cached_key(|label| {
            (
                position(&label.ref_type),
                fold(&label.name),
                label.identifier.to_string(),
            )
        });
        Ok(GuestDetail {
            detail,
            caption,
            refs,
        })
    }

    /// The numbers of shared items, of videos among them and of each visible ref, as a
    /// guest would see them.
    pub(crate) async fn preview(&self, scope: &GuestScope) -> Result<GuestPreview, GuestError> {
        let (mut transaction, projection) = self.open(scope).await?;
        // Whatever the option says, so that it can be told what it would publish.
        let mut with_text = HashSet::new();
        for number in described_refs(&mut transaction).await? {
            if !projection.is_visible(number) || projection.is_within_share(number) {
                continue;
            }
            let stored = stored_ref(&mut transaction, number)
                .await?
                .ok_or(GuestError::NotFound)?;
            let text =
                Self::text_of(&mut transaction, &projection, number, &stored.description).await?;
            if text.is_some() {
                with_text.insert(number);
            }
        }
        let mut refs: Vec<GuestPreviewRef> = projection
            .visible()
            .filter_map(|number| {
                Some(GuestPreviewRef {
                    label: projection.label(number)?,
                    item_count: projection.count(number),
                    has_text: with_text.contains(&number),
                })
            })
            .collect();
        refs.sort_by_cached_key(|one| {
            (
                std::cmp::Reverse(one.item_count),
                fold(&one.label.name),
                one.label.identifier.to_string(),
            )
        });
        Ok(GuestPreview {
            item_count: projection.item_count(),
            video_count: projection.video_count(),
            ref_text_count: with_text.len() as u64,
            refs,
        })
    }
}
