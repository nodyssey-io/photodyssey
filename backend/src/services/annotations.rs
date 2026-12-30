//! Captions, the refs of items, operations on a selection, and filtering by ref.

use std::collections::{HashMap, HashSet};

use jiff::{SignedDuration, Timestamp};

use super::library::Timeline;
use super::refs::{matching, number_of};
use super::texts::{self, Annotated, Label, analyse, label, materialise};
use crate::domain::{
    Catalog, Clock, DateChange, DateFilter, Folder, InvalidText, MAXIMUM_TEXT_LENGTH,
    MediaIdentifier, MediaSummary, MonthKey, OperationIdentifier, RefIdentifier, RefNumber,
    SortOrder, typed_text,
};
use crate::storage::annotations::{
    attach, attached_items, caption_overview, change_dates, common_rating, date_range, detach,
    find_operation, insert_operation, keep_caption, selected_captions, selection_refs, set_caption,
    set_rating, still_mentioning, undo,
};
use crate::storage::refs::mark_used;
use crate::storage::selection::select;
use crate::storage::sharing::{count_never_shared, item_sharing};
use crate::storage::{Database, MediaFilter, Origin, Selection, StorageError, Transaction};

/// Operations older than this can no longer be undone.
const OPERATIONS_KEPT: SignedDuration = SignedDuration::from_hours(30 * 24);
/// Refs a filter can ask for at once.
pub const MAXIMUM_FILTER_REFS: usize = 10;
/// Identifiers a list can hold.
pub const MAXIMUM_SELECTION: usize = 100_000;
/// Refs one action can attach or detach.
const MAXIMUM_ACTION_REFS: usize = 100;
/// Refs a summary of a selection tells about.
const MAXIMUM_SUMMARY_REFS: usize = 200;

#[derive(Debug, thiserror::Error)]
pub enum AnnotationError {
    #[error("not found")]
    NotFound,
    #[error("the request is malformed")]
    Malformed,
    #[error("a ref type already has this name")]
    TypeExists,
    #[error("the ref type is in use")]
    TypeInUse,
    #[error("a ref already has this name here")]
    Exists,
    #[error("it was changed in the meantime")]
    RevisionConflict,
    #[error("a ref cannot be inside itself")]
    Cycle,
    #[error("the name is invalid")]
    InvalidName,
    #[error("the text is too long")]
    TextTooLong,
    #[error("the operation was already undone")]
    AlreadyUndone,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl From<sqlx::Error> for AnnotationError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(error.into())
    }
}

impl From<InvalidText> for AnnotationError {
    fn from(error: InvalidText) -> Self {
        match error {
            InvalidText::TooLong => Self::TextTooLong,
            InvalidText::ControlCharacter => Self::Malformed,
        }
    }
}

/// Below this, a view is too small to say what its items usually have.
const FEWEST_ITEMS_TO_EXPECT: u64 = 5;

/// How much of a view has one type of ref.
#[derive(Debug)]
pub struct TypeCoverage {
    pub ref_type: String,
    /// Rounded down.
    pub percentage: u64,
}

/// The types of the refs of one item.
#[derive(Debug, Default)]
pub struct CarriedTypes {
    pub own: Vec<String>,
    /// Those that only the parents of its refs have.
    pub inherited: Vec<String>,
}

/// Items by date, folder and refs, as asked from outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    pub date: DateFilter,
    pub folder: Option<Folder>,
    pub refs: Vec<RefIdentifier>,
    /// The last ref only matches items that carry it itself.
    pub direct: bool,
    /// Only the items whose original is found nowhere. Admins only.
    pub missing: bool,
    /// Only the items with at least this many stars. Admins only.
    pub rating: Option<u8>,
}

#[derive(Debug, Clone)]
pub enum ItemSelection {
    List(Vec<MediaIdentifier>),
    Filter {
        filter: Filter,
        excluded: Vec<MediaIdentifier>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptionMode {
    Replace,
    Append,
    FillEmpty,
}

#[derive(Debug, Clone)]
pub enum Action {
    Attach(Vec<RefIdentifier>),
    Detach(Vec<RefIdentifier>),
    Caption {
        mode: CaptionMode,
        text: String,
    },
    ChangeDate(DateChange),
    /// Stars from 0 to 5, given by hand.
    SetRating(u8),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OperationResult {
    /// Absent when nothing changed.
    pub identifier: Option<OperationIdentifier>,
    pub changed: u64,
    pub still_carried: u64,
    /// After an attachment, the shared refs through which the items are now visible.
    pub shared_through: Vec<Label>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UndoResult {
    pub changed: u64,
    pub skipped: u64,
}

/// A ref that an item carries, and how.
#[derive(Debug, Clone)]
pub struct ItemRef {
    pub label: Label,
    pub origins: Vec<Origin>,
}

#[derive(Debug, Clone)]
pub struct MediaAnnotations {
    pub caption: Annotated,
    pub revision: i64,
    pub refs: Vec<ItemRef>,
    pub never_shared: bool,
    /// Stars from 0 to 5.
    pub rating: u8,
    /// The shared refs through which guests see the item.
    pub shared_through: Vec<Label>,
}

#[derive(Debug, Clone)]
pub struct SummaryRef {
    pub label: Label,
    pub item_count: u64,
    pub detachable_count: u64,
}

#[derive(Debug, Clone)]
pub struct SelectionSummary {
    pub item_count: u64,
    pub captioned_count: u64,
    pub common_caption: Option<Annotated>,
    /// The oldest and newest capture dates.
    pub date_range: Option<(String, String)>,
    pub ref_count: u64,
    /// The most carried first.
    pub refs: Vec<SummaryRef>,
    pub never_shared_count: u64,
    /// The stars all the items have, if they have the same.
    pub rating: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefCounts {
    pub here: u64,
    pub library: u64,
}

/// The annotations of the library.
#[derive(Clone)]
pub struct Annotations {
    pub(super) database: Database,
    pub(super) clock: Clock,
}

impl std::fmt::Debug for Annotations {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Annotations")
            .finish_non_exhaustive()
    }
}

fn filter_of(catalog: &Catalog, filter: &Filter) -> Result<MediaFilter, AnnotationError> {
    if filter.refs.len() > MAXIMUM_FILTER_REFS {
        return Err(AnnotationError::Malformed);
    }
    Ok(MediaFilter {
        date: filter.date.clone(),
        folder: filter.folder.clone(),
        refs: filter
            .refs
            .iter()
            .map(|&identifier| number_of(catalog, identifier))
            .collect::<Result<_, _>>()?,
        direct: filter.direct,
        missing: filter.missing,
        rating: filter.rating,
    })
}

pub(super) fn selection_of(
    catalog: &Catalog,
    selection: &ItemSelection,
) -> Result<Selection, AnnotationError> {
    let texts = |identifiers: &[MediaIdentifier]| {
        if identifiers.len() > MAXIMUM_SELECTION {
            return Err(AnnotationError::Malformed);
        }
        Ok(identifiers.iter().map(ToString::to_string).collect())
    };
    Ok(match selection {
        ItemSelection::List(identifiers) => Selection::List(texts(identifiers)?),
        ItemSelection::Filter { filter, excluded } => Selection::Filter {
            filter: filter_of(catalog, filter)?,
            excluded: texts(excluded)?,
        },
    })
}

fn action_refs(
    catalog: &Catalog,
    refs: &[RefIdentifier],
) -> Result<Vec<RefNumber>, AnnotationError> {
    if refs.is_empty() || refs.len() > MAXIMUM_ACTION_REFS {
        return Err(AnnotationError::Malformed);
    }
    let numbers = refs
        .iter()
        .map(|&identifier| number_of(catalog, identifier))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(texts::distinct(numbers))
}

impl Annotations {
    #[must_use]
    pub fn new(database: Database, clock: Clock) -> Self {
        Self { database, clock }
    }

    /// Forgets the operations too old to be undone.
    pub async fn forget_old_operations(&self) -> Result<(), AnnotationError> {
        let before = (self.clock)()
            .checked_sub(OPERATIONS_KEPT)
            .unwrap_or(Timestamp::MIN);
        Ok(self.database.delete_old_operations(before).await?)
    }

    /// The month counts of a filter that has refs or a folder.
    pub async fn timeline(&self, filter: &Filter) -> Result<Timeline, AnnotationError> {
        let (mut transaction, catalog) = self.database.read_with_catalog().await?;
        let filter = filter_of(&catalog, filter)?;
        let days = self
            .database
            .count_filtered_days(&mut transaction, &filter)
            .await?;
        let mut timeline = Timeline { months: Vec::new() };
        for (day, count) in days {
            timeline.add(day, count)?;
        }
        Ok(timeline)
    }

    /// The items of one month of a filter that has refs or a folder.
    pub async fn timeline_month(
        &self,
        month: MonthKey,
        filter: &Filter,
        order: SortOrder,
    ) -> Result<Vec<MediaSummary>, AnnotationError> {
        let (mut transaction, catalog) = self.database.read_with_catalog().await?;
        let filter = filter_of(&catalog, filter)?;
        let range = match month.range() {
            None if filter.date.includes_undated() => None,
            Some(month) => {
                let range = filter.date.range().map(|range| month.intersection(&range));
                match range {
                    Some(range) if range.lower < range.upper => Some(range),
                    _ => return Ok(Vec::new()),
                }
            }
            None => return Ok(Vec::new()),
        };
        Ok(self
            .database
            .list_filtered(&mut transaction, range.as_ref(), &filter, order)
            .await?)
    }

    /// The share of a view that has each type: an item without a type that nearly all have
    /// is probably missing an annotation.
    pub async fn ref_type_coverage(
        &self,
        filter: &Filter,
        total: u64,
    ) -> Result<Vec<TypeCoverage>, AnnotationError> {
        if total < FEWEST_ITEMS_TO_EXPECT {
            return Ok(Vec::new());
        }
        let (mut transaction, catalog) = self.database.read_with_catalog().await?;
        let filter = filter_of(&catalog, filter)?;
        let counts = self
            .database
            .count_filtered_types(&mut transaction, &filter)
            .await?;
        Ok(counts
            .into_iter()
            .map(|(ref_type, count)| TypeCoverage {
                ref_type,
                percentage: count * 100 / total,
            })
            .collect())
    }

    /// The types of the refs each of these items carries, for those that carry any: first
    /// those of the refs themselves, then those only their parents have.
    pub async fn ref_types_of(
        &self,
        items: &[MediaSummary],
    ) -> Result<HashMap<String, CarriedTypes>, AnnotationError> {
        let identifiers: Vec<String> = items.iter().map(|one| one.identifier.to_string()).collect();
        let identifiers = serde_json::Value::from(identifiers).to_string();
        let mut transaction = self.database.read().await?;
        let rows: Vec<(String, String, bool)> = sqlx::query_as(
            "SELECT carried.media_item, above.ref_type, MIN(path.depth) = 0
             FROM media_refs AS carried
             JOIN ref_closure AS path ON path.descendant = carried.ref_node
             JOIN ref_nodes AS above ON above.number = path.ancestor
             WHERE carried.media_item IN (SELECT value FROM json_each(?))
             GROUP BY carried.media_item, above.ref_type",
        )
        .bind(identifiers)
        .fetch_all(&mut *transaction)
        .await
        .map_err(StorageError::from)?;
        let mut types: HashMap<String, CarriedTypes> = HashMap::new();
        for (item, ref_type, own) in rows {
            let carried = types.entry(item).or_default();
            if own {
                carried.own.push(ref_type);
            } else {
                carried.inherited.push(ref_type);
            }
        }
        Ok(types)
    }

    /// The identifiers of those of these items whose original is found nowhere.
    pub async fn missing_among(
        &self,
        items: &[MediaSummary],
    ) -> Result<HashSet<String>, AnnotationError> {
        let identifiers: Vec<String> = items.iter().map(|one| one.identifier.to_string()).collect();
        let mut transaction = self.database.read().await?;
        Ok(self
            .database
            .missing_among(&mut transaction, &identifiers)
            .await?
            .into_iter()
            .collect())
    }

    /// The stars of those of these items that have any.
    pub async fn ratings_of(
        &self,
        items: &[MediaSummary],
    ) -> Result<HashMap<String, u8>, AnnotationError> {
        let identifiers: Vec<String> = items.iter().map(|one| one.identifier.to_string()).collect();
        let mut transaction = self.database.read().await?;
        Ok(self
            .database
            .ratings_among(&mut transaction, &identifiers)
            .await?
            .into_iter()
            .collect())
    }

    /// How many items carry a ref, inside a filter and everywhere.
    pub async fn ref_counts(
        &self,
        identifier: RefIdentifier,
        filter: &Filter,
    ) -> Result<RefCounts, AnnotationError> {
        let (mut transaction, catalog) = self.database.read_with_catalog().await?;
        let number = number_of(&catalog, identifier)?;
        let filter = filter_of(&catalog, filter)?;
        let library = crate::storage::refs::ref_uses(&mut transaction, &[number])
            .await?
            .get(&number)
            .map_or(0, |found| found.0);
        let here = if filter.refs.is_empty()
            && filter.folder.is_none()
            && !filter.missing
            && filter.rating.is_none()
            && filter.date == DateFilter::All
        {
            library
        } else {
            self.database
                .count_carrying(&mut transaction, number, &filter)
                .await?
        };
        Ok(RefCounts { here, library })
    }

    async fn annotations_in(
        &self,
        transaction: &mut Transaction,
        item: &str,
    ) -> Result<MediaAnnotations, AnnotationError> {
        let catalog = self.database.catalog(transaction).await?;
        let stored = self
            .database
            .item_annotations(transaction, item)
            .await?
            .ok_or(AnnotationError::NotFound)?;
        let mut refs: Vec<(RefNumber, ItemRef)> = Vec::new();
        for &(number, origin) in &stored.refs {
            match refs.last_mut() {
                Some((last, entry)) if *last == number => entry.origins.push(origin),
                _ => {
                    if let Some(label) = label(&catalog, number) {
                        refs.push((
                            number,
                            ItemRef {
                                label,
                                origins: vec![origin],
                            },
                        ));
                    }
                }
            }
        }
        let (never_shared, manual) = item_sharing(transaction, item).await?;
        let shared_through = if never_shared {
            Vec::new()
        } else {
            self.shares_above(transaction, &catalog, &manual).await?
        };
        Ok(MediaAnnotations {
            never_shared,
            rating: stored.rating,
            shared_through,
            caption: texts::show(&catalog, &stored.caption, &stored.caption_refs()),
            revision: stored.revision,
            refs: refs.into_iter().map(|(_, entry)| entry).collect(),
        })
    }

    pub async fn media_annotations(
        &self,
        identifier: MediaIdentifier,
    ) -> Result<MediaAnnotations, AnnotationError> {
        let mut transaction = self.database.read().await?;
        self.annotations_in(&mut transaction, &identifier.to_string())
            .await
    }

    /// Saves the caption of one item, if nobody changed it since `revision`.
    pub async fn update_caption(
        &self,
        identifier: MediaIdentifier,
        text: &str,
        revision: i64,
    ) -> Result<(), AnnotationError> {
        let item = identifier.to_string();
        let now = (self.clock)();
        let mut transaction = self.database.write().await?;
        let stored = self
            .database
            .item_annotations(&mut transaction, &item)
            .await?
            .ok_or(AnnotationError::NotFound)?;
        if stored.revision != revision {
            return Err(AnnotationError::RevisionConflict);
        }
        // A rewritten caption may be longer than what can be typed: saving it again as it
        // is stays possible.
        let text = if text == stored.caption {
            stored.caption.clone()
        } else {
            typed_text(text)?
        };
        let mut catalog = (*self.database.catalog(&mut transaction).await?).clone();
        let mut draft = analyse(&mut catalog, &text);
        materialise(&mut transaction, &mut catalog, &mut draft, now).await?;
        let (caption, refs) = draft.canonical(&catalog);
        let previous = stored.caption_refs();
        if caption == stored.caption && refs == previous {
            return Ok(());
        }
        set_caption(&mut transaction, &item, &caption, &refs, now).await?;
        let added: Vec<RefNumber> = refs
            .into_iter()
            .filter(|number| !previous.contains(number))
            .collect();
        mark_used(&mut transaction, &added, now).await?;
        transaction.commit().await?;
        Ok(())
    }

    pub async fn summarize(
        &self,
        selection: &ItemSelection,
        search: Option<&str>,
    ) -> Result<SelectionSummary, AnnotationError> {
        let (mut transaction, catalog) = self.database.read_with_catalog().await?;
        let selection = selection_of(&catalog, selection)?;
        let selected = select(&mut transaction, &selection).await?;
        let (captioned_count, common) = caption_overview(&mut transaction, selected).await?;
        let common_caption = match common {
            Some((caption, item)) if selected.count > 0 && !caption.is_empty() => {
                let refs = self
                    .database
                    .item_annotations(&mut transaction, &item)
                    .await?
                    .map_or_default(|annotations| annotations.caption_refs());
                Some(texts::show(&catalog, &caption, &refs))
            }
            _ => None,
        };
        let mut refs = selection_refs(&mut transaction, selected).await?;
        // Sought among all of them, before the list is cut short.
        if let Some(text) = search.map(str::trim).filter(|text| !text.is_empty()) {
            let wanted = matching(&catalog, text);
            refs.retain(|one| wanted.contains(&one.number));
        }
        let ref_count = refs.len() as u64;
        refs.sort_unstable_by_key(|one| (std::cmp::Reverse(one.item_count), one.number));
        let date_range = date_range(&mut transaction).await?;
        let never_shared_count = count_never_shared(&mut transaction, selected).await?;
        let rating = common_rating(&mut transaction).await?;
        Ok(SelectionSummary {
            rating,
            never_shared_count,
            item_count: selected.count,
            captioned_count,
            common_caption,
            date_range,
            ref_count,
            refs: refs
                .into_iter()
                .take(MAXIMUM_SUMMARY_REFS)
                .filter_map(|one| {
                    Some(SummaryRef {
                        label: label(&catalog, one.number)?,
                        item_count: one.item_count,
                        detachable_count: one.detachable_count,
                    })
                })
                .collect(),
        })
    }

    /// Applies an action to a selection, in one transaction that can be undone. Nothing is
    /// recorded, and no ref created, when nothing would change.
    pub async fn apply(
        &self,
        selection: &ItemSelection,
        action: &Action,
        account: &str,
    ) -> Result<OperationResult, AnnotationError> {
        let now = (self.clock)();
        let identifier = OperationIdentifier::random();
        let mut transaction = self.database.write().await?;
        let catalog = self.database.catalog(&mut transaction).await?;
        let selection = selection_of(&catalog, selection)?;
        let kind = match action {
            Action::Attach(_) => "attach",
            Action::Detach(_) => "detach",
            Action::Caption { .. } => "caption",
            Action::ChangeDate(_) => "date",
            Action::SetRating(_) => "rating",
        };
        select(&mut transaction, &selection).await?;
        let operation = insert_operation(
            &mut transaction,
            &identifier.to_string(),
            account,
            kind,
            now,
        )
        .await?;
        let mut result = OperationResult::default();
        match action {
            Action::Attach(refs) => {
                let numbers = action_refs(&catalog, refs)?;
                for &number in &numbers {
                    attach(&mut transaction, operation, number, account, now).await?;
                }
                mark_used(&mut transaction, &numbers, now).await?;
                result.changed = attached_items(&mut transaction, operation).await?;
                if result.changed > 0 {
                    result.shared_through = self
                        .shares_above(&mut transaction, &catalog, &numbers)
                        .await?;
                }
            }
            Action::Detach(refs) => {
                let numbers = action_refs(&catalog, refs)?;
                for &number in &numbers {
                    detach(&mut transaction, operation, number).await?;
                }
                result.changed = attached_items(&mut transaction, operation).await?;
                result.still_carried = still_mentioning(&mut transaction, &numbers).await?;
            }
            Action::Caption { mode, text } => {
                result.changed = self
                    .apply_caption(&mut transaction, operation, *mode, text, now)
                    .await?;
            }
            Action::ChangeDate(change) => {
                result.changed = change_dates(&mut transaction, operation, change).await?;
            }
            Action::SetRating(rating) => {
                result.changed = set_rating(&mut transaction, operation, *rating).await?;
            }
        }
        if result.changed == 0 {
            transaction.rollback().await?;
            return Ok(result);
        }
        transaction.commit().await?;
        result.identifier = Some(identifier);
        Ok(result)
    }

    async fn apply_caption(
        &self,
        transaction: &mut Transaction,
        operation: i64,
        mode: CaptionMode,
        text: &str,
        now: Timestamp,
    ) -> Result<u64, AnnotationError> {
        let text = typed_text(text)?;
        if text.is_empty() && mode != CaptionMode::Replace {
            return Ok(0);
        }
        let mut catalog = (*self.database.catalog(transaction).await?).clone();
        let mut draft = analyse(&mut catalog, &text);
        materialise(transaction, &mut catalog, &mut draft, now).await?;
        let (text, refs) = draft.canonical(&catalog);
        let mut changed = 0;
        let mut used = HashSet::new();
        for (item, previous, previous_refs) in selected_captions(transaction).await? {
            let (caption, mentioned) = match mode {
                CaptionMode::FillEmpty if !previous.is_empty() => continue,
                CaptionMode::Append if !previous.is_empty() => {
                    let caption = format!("{previous}\n\n{text}");
                    if caption.chars().count() > MAXIMUM_TEXT_LENGTH {
                        return Err(AnnotationError::TextTooLong);
                    }
                    let mentioned = texts::distinct(previous_refs.iter().chain(&refs).copied());
                    (caption, mentioned)
                }
                _ => (text.clone(), refs.clone()),
            };
            if caption == previous && mentioned == previous_refs {
                continue;
            }
            keep_caption(
                transaction,
                operation,
                &item,
                (&previous, &previous_refs),
                (&caption, &mentioned),
            )
            .await?;
            set_caption(transaction, &item, &caption, &mentioned, now).await?;
            used.extend(
                mentioned
                    .into_iter()
                    .filter(|number| !previous_refs.contains(number)),
            );
            changed += 1;
        }
        let used: Vec<RefNumber> = used.into_iter().collect();
        mark_used(transaction, &used, now).await?;
        Ok(changed)
    }

    pub async fn undo(
        &self,
        identifier: OperationIdentifier,
    ) -> Result<UndoResult, AnnotationError> {
        let now = (self.clock)();
        let mut transaction = self.database.write().await?;
        let (operation, undone) = find_operation(&mut transaction, &identifier.to_string())
            .await?
            .ok_or(AnnotationError::NotFound)?;
        if undone {
            return Err(AnnotationError::AlreadyUndone);
        }
        let (changed, skipped) = undo(&mut transaction, operation, now).await?;
        transaction.commit().await?;
        Ok(UndoResult { changed, skipped })
    }
}
