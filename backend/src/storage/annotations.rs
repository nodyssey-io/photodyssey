//! Captions, attachments and the operations on a selection that can be undone.

use std::collections::HashMap;

use jiff::Timestamp;
use sqlx::{AssertSqlSafe, Row as _, SqliteConnection};

use super::selection::Selected;
use super::{Database, StorageError};
use crate::domain::{DateChange, RefNumber};

/// How an item carries a ref.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    Manual,
    Caption,
    Metadata,
}

impl Origin {
    fn from_name(name: &str) -> Result<Self, StorageError> {
        match name {
            "manual" => Ok(Self::Manual),
            "caption" => Ok(Self::Caption),
            "metadata" => Ok(Self::Metadata),
            _ => Err(StorageError::Corrupted("attachment origin")),
        }
    }
}

/// The caption of an item and what it carries.
#[derive(Debug, Clone, Default)]
pub struct ItemAnnotations {
    pub caption: String,
    pub revision: i64,
    /// Stars from 0 to 5.
    pub rating: u8,
    /// One entry for each ref and origin, in the order of the refs then of the origins.
    pub refs: Vec<(RefNumber, Origin)>,
}

#[derive(Debug, Clone, Copy)]
pub struct SelectionRefCount {
    pub number: RefNumber,
    pub item_count: u64,
    /// Items on which it has a manual or metadata origin.
    pub detachable_count: u64,
}

impl ItemAnnotations {
    #[must_use]
    pub fn caption_refs(&self) -> Vec<RefNumber> {
        self.refs
            .iter()
            .filter(|(_, origin)| *origin == Origin::Caption)
            .map(|(number, _)| *number)
            .collect()
    }
}

fn scope(selected: Selected, column: &str) -> String {
    if selected.whole {
        "1".to_owned()
    } else if selected.large {
        // `+` keeps the walk in the order of the index, which needs no sorting.
        format!("+{column} IN (SELECT media_item FROM temp.selection)")
    } else {
        format!("{column} IN (SELECT media_item FROM temp.selection)")
    }
}

/// Makes the refs that the caption of an item gives it exactly these.
pub(crate) async fn set_caption_refs(
    connection: &mut SqliteConnection,
    item: &str,
    refs: &[RefNumber],
    now: Timestamp,
) -> Result<(), StorageError> {
    let list: Vec<i64> = refs.iter().map(|number| number.0).collect();
    let list = serde_json::Value::from(list).to_string();
    let now = now.as_second();
    sqlx::query!(
        "DELETE FROM media_refs WHERE media_item = ? AND origin = 'caption'
           AND ref_node NOT IN (SELECT value FROM json_each(?))",
        item,
        list
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT OR IGNORE INTO media_refs (media_item, ref_node, origin, created_at)
         SELECT ?, value, 'caption', ? FROM json_each(?)",
        item,
        now,
        list
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

pub(crate) async fn set_caption(
    connection: &mut SqliteConnection,
    item: &str,
    caption: &str,
    refs: &[RefNumber],
    now: Timestamp,
) -> Result<(), StorageError> {
    sqlx::query!(
        "UPDATE media_items SET caption = ?, caption_revision = caption_revision + 1
         WHERE identifier = ?",
        caption,
        item
    )
    .execute(&mut *connection)
    .await?;
    set_caption_refs(connection, item, refs, now).await
}

pub(crate) async fn insert_operation(
    connection: &mut SqliteConnection,
    identifier: &str,
    account: &str,
    kind: &str,
    now: Timestamp,
) -> Result<i64, StorageError> {
    let now = now.as_second();
    Ok(sqlx::query_scalar!(
        r#"INSERT INTO operations (identifier, account, created_at, kind)
           VALUES (?, ?, ?, ?) RETURNING number AS "number!""#,
        identifier,
        account,
        now,
        kind
    )
    .fetch_one(&mut *connection)
    .await?)
}

/// Attaches a ref by hand to the selected items that do not have it so.
pub(crate) async fn attach(
    connection: &mut SqliteConnection,
    operation: i64,
    number: RefNumber,
    account: &str,
    now: Timestamp,
) -> Result<(), StorageError> {
    let now = now.as_second();
    sqlx::query(
        "INSERT INTO operation_attachments
             (operation, media_item, ref_node, origin, added, author, created_at)
         SELECT ?1, selection.media_item, ?2, 'manual', 1, ?3, ?4 FROM temp.selection
         WHERE NOT EXISTS (SELECT 1 FROM media_refs AS carried
                           WHERE carried.media_item = selection.media_item
                             AND carried.ref_node = ?2 AND carried.origin = 'manual')",
    )
    .bind(operation)
    .bind(number.0)
    .bind(account)
    .bind(now)
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO media_refs (media_item, ref_node, origin, author, created_at)
         SELECT media_item, ref_node, origin, author, created_at FROM operation_attachments
         WHERE operation = ? AND ref_node = ? AND added = 1
         ORDER BY media_item",
        operation,
        number.0
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

/// Removes the manual and metadata origins of a ref from the selected items.
pub(crate) async fn detach(
    connection: &mut SqliteConnection,
    operation: i64,
    number: RefNumber,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO operation_attachments
             (operation, media_item, ref_node, origin, added, author, created_at)
         SELECT ?1, carried.media_item, carried.ref_node, carried.origin, 0, carried.author,
                carried.created_at
         FROM temp.selection CROSS JOIN media_refs AS carried
           ON carried.media_item = selection.media_item AND carried.ref_node = ?2
              AND carried.origin IN ('manual', 'metadata')",
    )
    .bind(operation)
    .bind(number.0)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "DELETE FROM media_refs WHERE (media_item, ref_node, origin) IN (
             SELECT media_item, ref_node, origin FROM operation_attachments
             WHERE operation = ?1 AND ref_node = ?2 AND added = 0)",
    )
    .bind(operation)
    .bind(number.0)
    .execute(&mut *connection)
    .await?;
    Ok(())
}

/// The number of items an operation changed the attachments of.
pub(crate) async fn attached_items(
    connection: &mut SqliteConnection,
    operation: i64,
) -> Result<u64, StorageError> {
    let count = sqlx::query_scalar!(
        r#"SELECT COUNT(DISTINCT media_item) AS "count!: i64" FROM operation_attachments
           WHERE operation = ?"#,
        operation
    )
    .fetch_one(&mut *connection)
    .await?;
    Ok(count.unsigned_abs())
}

/// The selected items whose caption still gives them one of these refs.
pub(crate) async fn still_mentioning(
    connection: &mut SqliteConnection,
    refs: &[RefNumber],
) -> Result<u64, StorageError> {
    let list: Vec<i64> = refs.iter().map(|number| number.0).collect();
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT carried.media_item)
         FROM temp.selection CROSS JOIN media_refs AS carried
           ON carried.media_item = selection.media_item
         WHERE carried.origin = 'caption'
           AND carried.ref_node IN (SELECT value FROM json_each(?))",
    )
    .bind(serde_json::Value::from(list).to_string())
    .fetch_one(&mut *connection)
    .await?;
    Ok(count.unsigned_abs())
}

/// The captions of the selected items, with the refs each mentions.
pub(crate) async fn selected_captions(
    connection: &mut SqliteConnection,
) -> Result<Vec<(String, String, Vec<RefNumber>)>, StorageError> {
    let mut refs: HashMap<String, Vec<RefNumber>> = HashMap::new();
    for row in sqlx::query(
        "SELECT carried.media_item, carried.ref_node
         FROM temp.selection CROSS JOIN media_refs AS carried
           ON carried.media_item = selection.media_item
         WHERE carried.origin = 'caption'
         ORDER BY carried.media_item, carried.ref_node",
    )
    .fetch_all(&mut *connection)
    .await?
    {
        refs.entry(row.try_get(0)?)
            .or_default()
            .push(RefNumber(row.try_get(1)?));
    }
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT media_items.identifier, media_items.caption
         FROM temp.selection CROSS JOIN media_items
           ON media_items.identifier = selection.media_item",
    )
    .fetch_all(&mut *connection)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(item, caption)| {
            let mentioned = refs.remove(&item).unwrap_or_default();
            (item, caption, mentioned)
        })
        .collect())
}

/// Keeps what a caption was before an operation changes it.
pub(crate) async fn keep_caption(
    connection: &mut SqliteConnection,
    operation: i64,
    item: &str,
    previous: (&str, &[RefNumber]),
    applied: (&str, &[RefNumber]),
) -> Result<(), StorageError> {
    let number = sqlx::query_scalar!(
        r#"INSERT INTO operation_captions (operation, media_item, previous, applied)
           VALUES (?, ?, ?, ?) RETURNING number AS "number!""#,
        operation,
        item,
        previous.0,
        applied.0
    )
    .fetch_one(&mut *connection)
    .await?;
    for (is_applied, refs) in [(false, previous.1), (true, applied.1)] {
        for mentioned in refs {
            sqlx::query!(
                "INSERT OR IGNORE INTO operation_caption_refs (caption, applied, ref_node)
                 VALUES (?, ?, ?)",
                number,
                is_applied,
                mentioned.0
            )
            .execute(&mut *connection)
            .await?;
        }
    }
    Ok(())
}

/// Changes the capture dates of the selected items, and keeps what they were. The recorded
/// offset is dropped: it belonged to the date that was wrong. Returns the number of items
/// changed.
pub(crate) async fn change_dates(
    connection: &mut SqliteConnection,
    operation: i64,
    change: &DateChange,
) -> Result<u64, StorageError> {
    let applied = match change {
        DateChange::Shift { .. } => {
            "strftime('%Y-%m-%dT%H:%M:%S', media_items.captured_at_local, ?2)"
        }
        DateChange::Set { .. } => "?2",
    };
    let value = match change {
        DateChange::Shift { minutes } => format!("{minutes:+} minutes"),
        DateChange::Set { local } => local.clone(),
    };
    let sql = format!(
        "INSERT INTO operation_dates (operation, media_item, previous, previous_offset,
             previous_precision, previous_origin, previous_uncertain, applied)
         SELECT ?1, media_items.identifier, captured_at_local, capture_offset_minutes,
                capture_precision, capture_date_origin, capture_date_uncertain, {applied}
         FROM temp.selection CROSS JOIN media_items
           ON media_items.identifier = selection.media_item
         WHERE {applied} IS NOT captured_at_local AND {applied} IS NOT NULL"
    );
    sqlx::query(AssertSqlSafe(sql))
        .bind(operation)
        .bind(value)
        .execute(&mut *connection)
        .await?;
    let changed = sqlx::query!(
        "UPDATE media_items
         SET captured_at_local = done.applied, capture_day = substr(done.applied, 1, 10),
             capture_offset_minutes = NULL, capture_precision = 'instant',
             capture_date_origin = 'manual', capture_date_uncertain = 0
         FROM operation_dates AS done
         WHERE done.operation = ? AND done.media_item = media_items.identifier",
        operation
    )
    .execute(&mut *connection)
    .await?;
    Ok(changed.rows_affected())
}

/// Gives back the dates an operation replaced, where they are still as it left them. Returns
/// the number of items changed back, and of items left alone.
async fn undo_dates(
    connection: &mut SqliteConnection,
    operation: i64,
) -> Result<(u64, u64), StorageError> {
    let concerned = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: i64" FROM operation_dates WHERE operation = ?"#,
        operation
    )
    .fetch_one(&mut *connection)
    .await?
    .unsigned_abs();
    let changed = sqlx::query!(
        "UPDATE media_items
         SET captured_at_local = done.previous, capture_day = substr(done.previous, 1, 10),
             capture_offset_minutes = done.previous_offset,
             capture_precision = done.previous_precision,
             capture_date_origin = done.previous_origin,
             capture_date_uncertain = done.previous_uncertain
         FROM operation_dates AS done
         WHERE done.operation = ? AND done.media_item = media_items.identifier
           AND media_items.captured_at_local IS done.applied",
        operation
    )
    .execute(&mut *connection)
    .await?
    .rows_affected();
    Ok((changed, concerned - changed))
}

/// Gives the caption and the refs attached by hand of an item that lost its last file to the
/// item that has its content now, so that they are not collected with it.
pub(crate) async fn move_annotations(
    connection: &mut SqliteConnection,
    from: &str,
    to: &str,
    now: Timestamp,
) -> Result<(), StorageError> {
    sqlx::query!(
        "INSERT OR IGNORE INTO media_refs (media_item, ref_node, origin, author, created_at)
         SELECT ?1, ref_node, origin, author, created_at FROM media_refs
         WHERE media_item = ?2 AND origin = 'manual'",
        to,
        from
    )
    .execute(&mut *connection)
    .await?;
    // What must never be shared stays so under its new identity.
    sqlx::query!(
        "UPDATE media_items SET never_shared = 1 WHERE identifier = ?1
           AND (SELECT never_shared FROM media_items WHERE identifier = ?2) = 1",
        to,
        from
    )
    .execute(&mut *connection)
    .await?;
    let (source, source_refs) = stored_caption(connection, from).await?;
    if !source.is_empty() {
        let (target, mut refs) = stored_caption(connection, to).await?;
        if target != source {
            let caption = if target.is_empty() {
                source
            } else {
                format!("{target}\n\n{source}")
            };
            refs.extend(source_refs);
            set_caption(connection, to, &caption, &refs, now).await?;
        }
    }
    sqlx::query!("UPDATE ref_nodes SET cover = ? WHERE cover = ?", to, from)
        .execute(&mut *connection)
        .await?;

    sqlx::query!(
        "UPDATE media_items
         SET captured_at_local = source.captured_at_local, capture_day = source.capture_day,
             capture_offset_minutes = source.capture_offset_minutes,
             capture_precision = source.capture_precision, capture_date_origin = 'manual',
             capture_date_uncertain = source.capture_date_uncertain
         FROM media_items AS source
         WHERE media_items.identifier = ? AND source.identifier = ?
           AND source.capture_date_origin = 'manual'
           AND media_items.capture_date_origin IS NOT 'manual'",
        to,
        from
    )
    .execute(&mut *connection)
    .await?;

    // A rating set by hand wins over one from the files; of two, the highest wins.
    sqlx::query!(
        "UPDATE media_items SET rating = source.rating, rating_origin = 'manual'
         FROM media_items AS source
         WHERE media_items.identifier = ? AND source.identifier = ?
           AND source.rating_origin = 'manual'
           AND (media_items.rating_origin IS NOT 'manual'
                OR source.rating > media_items.rating)",
        to,
        from
    )
    .execute(&mut *connection)
    .await?;

    // The item stays until it is collected: undoing an older operation must not give it
    // anything back.
    sqlx::query!(
        "UPDATE operation_attachments SET obsolete = 1 WHERE media_item = ?",
        from
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!("DELETE FROM operation_captions WHERE media_item = ?", from)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM operation_dates WHERE media_item = ?", from)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM operation_ratings WHERE media_item = ?", from)
        .execute(&mut *connection)
        .await?;
    sqlx::query!(
        "DELETE FROM media_refs WHERE media_item = ? AND origin IN ('manual', 'caption')",
        from
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "UPDATE media_items SET caption = '' WHERE identifier = ?",
        from
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

async fn stored_caption(
    connection: &mut SqliteConnection,
    item: &str,
) -> Result<(String, Vec<RefNumber>), StorageError> {
    let caption = sqlx::query_scalar!("SELECT caption FROM media_items WHERE identifier = ?", item)
        .fetch_one(&mut *connection)
        .await?;
    let refs = sqlx::query_scalar!(
        "SELECT ref_node FROM media_refs WHERE media_item = ? AND origin = 'caption'",
        item
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(RefNumber)
    .collect();
    Ok((caption, refs))
}

/// The number and whether it was undone of an operation.
pub(crate) async fn find_operation(
    connection: &mut SqliteConnection,
    identifier: &str,
) -> Result<Option<(i64, bool)>, StorageError> {
    Ok(sqlx::query!(
        r#"SELECT number AS "number!", undone AS "undone!: bool" FROM operations
           WHERE identifier = ?"#,
        identifier
    )
    .fetch_optional(&mut *connection)
    .await?
    .map(|row| (row.number, row.undone)))
}

/// Takes back an operation on the items that are still as it left them. Returns the number
/// of items changed back, and of items left alone.
pub(crate) async fn undo(
    connection: &mut SqliteConnection,
    operation: i64,
    now: Timestamp,
) -> Result<(u64, u64), StorageError> {
    sqlx::query!(
        "UPDATE operations SET undone = 1 WHERE number = ?",
        operation
    )
    .execute(&mut *connection)
    .await?;
    for statement in [
        "CREATE TEMP TABLE IF NOT EXISTS skipped (media_item TEXT PRIMARY KEY) WITHOUT ROWID",
        "DELETE FROM temp.skipped",
    ] {
        sqlx::query(statement).execute(&mut *connection).await?;
    }
    sqlx::query(
        "INSERT OR IGNORE INTO temp.skipped
         SELECT done.media_item FROM operation_attachments AS done
         WHERE done.operation = ?1 AND (
             done.obsolete
             OR done.added AND NOT EXISTS (
                 SELECT 1 FROM media_refs AS carried
                 WHERE carried.media_item = done.media_item
                   AND carried.ref_node = done.ref_node AND carried.origin = done.origin
                   AND carried.created_at = done.created_at)
             OR NOT done.added AND EXISTS (
                 SELECT 1 FROM media_refs AS carried
                 WHERE carried.media_item = done.media_item
                   AND carried.ref_node = done.ref_node AND carried.origin = done.origin))",
    )
    .bind(operation)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "DELETE FROM media_refs WHERE (media_item, ref_node, origin) IN (
             SELECT media_item, ref_node, origin FROM operation_attachments
             WHERE operation = ?1 AND added = 1
               AND media_item NOT IN (SELECT media_item FROM temp.skipped))",
    )
    .bind(operation)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "INSERT OR IGNORE INTO media_refs (media_item, ref_node, origin, author, created_at)
         SELECT media_item, ref_node, origin, author, created_at FROM operation_attachments
         WHERE operation = ?1 AND added = 0
           AND media_item NOT IN (SELECT media_item FROM temp.skipped)",
    )
    .bind(operation)
    .execute(&mut *connection)
    .await?;
    let changed: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT media_item) FROM operation_attachments
         WHERE operation = ?1 AND media_item NOT IN (SELECT media_item FROM temp.skipped)",
    )
    .bind(operation)
    .fetch_one(&mut *connection)
    .await?;
    let skipped: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM temp.skipped")
        .fetch_one(&mut *connection)
        .await?;
    let (mut changed, mut skipped) = (changed.unsigned_abs(), skipped.unsigned_abs());

    let captions = sqlx::query!(
        r#"SELECT operation_captions.number AS "number!", operation_captions.media_item,
                  previous, applied, media_items.caption AS "current!"
           FROM operation_captions
           JOIN media_items ON media_items.identifier = operation_captions.media_item
           WHERE operation = ?"#,
        operation
    )
    .fetch_all(&mut *connection)
    .await?;
    for row in captions {
        if row.current != row.applied {
            skipped += 1;
            continue;
        }
        let refs: Vec<RefNumber> = sqlx::query_scalar!(
            "SELECT ref_node FROM operation_caption_refs WHERE caption = ? AND applied = 0",
            row.number
        )
        .fetch_all(&mut *connection)
        .await?
        .into_iter()
        .map(RefNumber)
        .collect();
        set_caption(connection, &row.media_item, &row.previous, &refs, now).await?;
        changed += 1;
    }
    let dates = undo_dates(connection, operation).await?;
    let ratings = undo_ratings(connection, operation).await?;
    Ok((changed + dates.0 + ratings.0, skipped + dates.1 + ratings.1))
}

/// The oldest and newest capture dates of the selected items; none when none has a date.
pub(crate) async fn date_range(
    connection: &mut SqliteConnection,
) -> Result<Option<(String, String)>, StorageError> {
    let (first, last): (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT MIN(captured_at_local), MAX(captured_at_local)
         FROM temp.selection CROSS JOIN media_items
           ON media_items.identifier = selection.media_item",
    )
    .fetch_one(&mut *connection)
    .await?;
    Ok(first.zip(last))
}

/// Gives the selected items this rating by hand, and keeps what they had. Items that already
/// had it by hand are left as they are; those that had it from their files are changed too,
/// so that a later change of the files does not undo the choice. Returns the number of items
/// changed.
pub(crate) async fn set_rating(
    connection: &mut SqliteConnection,
    operation: i64,
    rating: u8,
) -> Result<u64, StorageError> {
    sqlx::query(
        "INSERT INTO operation_ratings (operation, media_item, previous, previous_origin, applied)
         SELECT ?1, media_items.identifier, rating, rating_origin, ?2
         FROM temp.selection CROSS JOIN media_items
           ON media_items.identifier = selection.media_item
         WHERE rating <> ?2 OR rating_origin IS NOT 'manual'",
    )
    .bind(operation)
    .bind(rating)
    .execute(&mut *connection)
    .await?;
    let changed = sqlx::query(
        "UPDATE media_items SET rating = done.applied, rating_origin = 'manual'
         FROM operation_ratings AS done
         WHERE done.operation = ? AND done.media_item = media_items.identifier",
    )
    .bind(operation)
    .execute(&mut *connection)
    .await?;
    Ok(changed.rows_affected())
}

/// Takes back the ratings an operation gave, where they are still as it left them. An item
/// that had none by hand follows its files again, as they are now. Returns the number of
/// items changed back, and of items left alone.
async fn undo_ratings(
    connection: &mut SqliteConnection,
    operation: i64,
) -> Result<(u64, u64), StorageError> {
    let concerned: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM operation_ratings WHERE operation = ?")
            .bind(operation)
            .fetch_one(&mut *connection)
            .await?;
    let changed = sqlx::query(
        "UPDATE media_items
         SET rating = CASE WHEN done.previous_origin = 'manual' THEN done.previous
                 ELSE COALESCE(media_items.file_rating, 0) END,
             rating_origin = CASE WHEN done.previous_origin = 'manual' THEN 'manual'
                 WHEN media_items.file_rating IS NOT NULL THEN 'metadata' END
         FROM operation_ratings AS done
         WHERE done.operation = ? AND done.media_item = media_items.identifier
           AND media_items.rating = done.applied AND media_items.rating_origin = 'manual'",
    )
    .bind(operation)
    .execute(&mut *connection)
    .await?
    .rows_affected();
    Ok((changed, concerned.unsigned_abs() - changed))
}

/// The rating of the selected items, if they all have the same.
pub(crate) async fn common_rating(
    connection: &mut SqliteConnection,
) -> Result<Option<u8>, StorageError> {
    let (lowest, highest): (Option<u8>, Option<u8>) = sqlx::query_as(
        "SELECT MIN(rating), MAX(rating)
         FROM temp.selection CROSS JOIN media_items
           ON media_items.identifier = selection.media_item",
    )
    .fetch_one(&mut *connection)
    .await?;
    Ok(lowest.filter(|_| lowest == highest))
}

/// The number of selected items with a caption, and the caption they all have, if any,
/// with an item that has it.
pub(crate) async fn caption_overview(
    connection: &mut SqliteConnection,
    selected: Selected,
) -> Result<(u64, Option<(String, String)>), StorageError> {
    let source = if selected.whole {
        "media_items"
    } else {
        "temp.selection CROSS JOIN media_items
             ON media_items.identifier = selection.media_item"
    };
    let sql = format!(
        "SELECT COUNT(NULLIF(media_items.caption, '')), MIN(media_items.caption),
                MAX(media_items.caption), MIN(media_items.identifier)
         FROM {source}"
    );
    let (captioned, first, last, item): (i64, Option<String>, Option<String>, Option<String>) =
        sqlx::query_as(AssertSqlSafe(sql))
            .fetch_one(&mut *connection)
            .await?;
    let captioned = captioned.unsigned_abs();
    let common = (captioned == selected.count && first == last)
        .then(|| first.zip(item))
        .flatten();
    Ok((captioned, common))
}

/// For each ref the selected items carry, how many carry it.
pub(crate) async fn selection_refs(
    connection: &mut SqliteConnection,
    selected: Selected,
) -> Result<Vec<SelectionRefCount>, StorageError> {
    let sql = format!(
        "SELECT ref_node, COUNT(*), SUM(detachable) FROM (
             SELECT ref_node, media_item, MAX(origin <> 'caption') AS detachable
             FROM media_refs WHERE {}
             GROUP BY ref_node, media_item)
         GROUP BY ref_node",
        scope(selected, "media_item")
    );
    let rows: Vec<(i64, i64, i64)> = sqlx::query_as(AssertSqlSafe(sql))
        .fetch_all(&mut *connection)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(number, items, detachable)| SelectionRefCount {
            number: RefNumber(number),
            item_count: items.unsigned_abs(),
            detachable_count: detachable.unsigned_abs(),
        })
        .collect())
}

impl Database {
    pub(crate) async fn item_annotations(
        &self,
        connection: &mut SqliteConnection,
        item: &str,
    ) -> Result<Option<ItemAnnotations>, StorageError> {
        let Some(row) = sqlx::query!(
            "SELECT caption, caption_revision, rating FROM media_items WHERE identifier = ?",
            item
        )
        .fetch_optional(&mut *connection)
        .await?
        else {
            return Ok(None);
        };
        let mut refs = sqlx::query!(
            "SELECT ref_node, origin FROM media_refs WHERE media_item = ?",
            item
        )
        .fetch_all(&mut *connection)
        .await?
        .into_iter()
        .map(|row| Ok((RefNumber(row.ref_node), Origin::from_name(&row.origin)?)))
        .collect::<Result<Vec<_>, StorageError>>()?;
        refs.sort_unstable();
        Ok(Some(ItemAnnotations {
            caption: row.caption,
            revision: row.caption_revision,
            rating: u8::try_from(row.rating).map_err(|_| StorageError::Corrupted("rating"))?,
            refs,
        }))
    }

    /// Forgets the operations too old to be undone.
    pub async fn delete_old_operations(&self, before: Timestamp) -> Result<(), StorageError> {
        let before = before.as_second();
        sqlx::query!("DELETE FROM operations WHERE created_at < ?", before)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
