//! The items that a filter or a selection designates.
//!
//! These queries are put together at run time: a filter has any number of refs. Only
//! numbers, of refs and of stars, are written into them, every text is bound.

use std::fmt::Write as _;

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row as _, SqliteConnection};

use super::refs::ref_uses;
use super::{Database, StorageError};
use crate::domain::{
    DateFilter, DateRange, Folder, MediaIdentifier, MediaKind, MediaSummary, RefNumber, SortOrder,
    image_version,
};

/// Items by capture date and by the refs they carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaFilter {
    pub date: DateFilter,
    /// Only the items that have a file in this directory or below it.
    pub folder: Option<Folder>,
    /// All must be carried, by the ref itself or by a descendant.
    pub refs: Vec<RefNumber>,
    /// The last ref only matches items that carry it itself.
    pub direct: bool,
    /// Only the items whose original is found nowhere.
    pub missing: bool,
    /// Only the items with at least this many stars.
    pub rating: Option<u8>,
}

/// The items an action applies to.
#[derive(Debug, Clone)]
pub enum Selection {
    List(Vec<String>),
    Filter {
        filter: MediaFilter,
        excluded: Vec<String>,
    },
}

/// A condition on `media_items`, with the texts it binds in order.
#[derive(Default)]
struct Condition {
    sql: String,
    values: Vec<String>,
}

impl Condition {
    fn and(&mut self, sql: &str) {
        if !self.sql.is_empty() {
            self.sql.push_str(" AND ");
        }
        self.sql.push_str(sql);
    }

    fn date(&mut self, column: &str, date: &DateFilter) {
        match date {
            DateFilter::All => {}
            DateFilter::Undated => self.and(&format!("{column} IS NULL")),
            DateFilter::Prefix(_) => {
                if let Some(range) = date.range() {
                    self.range(column, &range);
                }
            }
        }
    }

    fn range(&mut self, column: &str, range: &DateRange) {
        self.and(&format!("{column} >= ? AND {column} < ?"));
        self.values.push(range.lower.clone());
        self.values.push(range.upper.clone());
    }

    /// The files of a folder, and of those below it.
    fn files_of(&mut self, folder: &Folder) -> String {
        self.values.push(folder.source.to_string());
        if folder.path.is_empty() {
            return "files.source_directory = ? AND files.missing = 0".to_owned();
        }
        // Everything between `path/` and the next character after the separator.
        self.values.push(format!("{}/", folder.path));
        self.values.push(format!("{}0", folder.path));
        "files.source_directory = ? AND files.missing = 0
             AND files.path_key >= CAST(? AS BLOB) AND files.path_key < CAST(? AS BLOB)"
            .to_owned()
    }

    /// Probes the files of one item.
    fn in_folder(&mut self, folder: &Folder) {
        let files = self.files_of(folder);
        self.and(&format!(
            "EXISTS (SELECT 1 FROM media_files AS files
                 WHERE files.media_item = media_items.identifier AND {files})"
        ));
    }

    /// Starts from the files of the folder.
    fn among_folder(&mut self, folder: &Folder) {
        let files = self.files_of(folder);
        self.and(&format!(
            "media_items.identifier IN
                 (SELECT files.media_item FROM media_files AS files WHERE {files})"
        ));
    }

    /// The items with a missing file and no present one. Starts from the few missing files.
    fn missing(&mut self) {
        self.and(
            "media_items.identifier IN
                 (SELECT media_item FROM media_files WHERE missing = 1)
             AND NOT EXISTS (SELECT 1 FROM media_files AS present
                 WHERE present.media_item = media_items.identifier AND present.missing = 0)",
        );
    }

    fn rated(&mut self, least: u8) {
        self.and(&format!("media_items.rating >= {least}"));
    }

    fn sql(&self) -> &str {
        if self.sql.is_empty() { "1" } else { &self.sql }
    }
}

/// Probes the refs of one item: best when few items are looked at.
fn carried_by_item(number: RefNumber, direct: bool) -> String {
    let number = number.0;
    if direct {
        format!(
            "EXISTS (SELECT 1 FROM media_refs AS carried
                 WHERE carried.media_item = media_items.identifier
                   AND carried.ref_node = {number})"
        )
    } else {
        format!(
            "EXISTS (SELECT 1 FROM media_refs AS carried
                 CROSS JOIN ref_closure AS below
                   ON below.ancestor = {number} AND below.descendant = carried.ref_node
                 WHERE carried.media_item = media_items.identifier)"
        )
    }
}

/// Lists the items of a ref: best to start from a ref.
fn among_items_of(number: RefNumber, direct: bool) -> String {
    let number = number.0;
    if direct {
        format!(
            "media_items.identifier IN
                 (SELECT media_item FROM media_refs WHERE ref_node = {number})"
        )
    } else {
        format!(
            "media_items.identifier IN
                 (SELECT carried.media_item FROM ref_closure AS below
                  CROSS JOIN media_refs AS carried ON carried.ref_node = below.descendant
                  WHERE below.ancestor = {number})"
        )
    }
}

fn narrow(date: &DateFilter) -> bool {
    matches!(date, DateFilter::Prefix(prefix) if prefix.len() > "2026".len())
}

/// Items of a ref from which walking through one year is faster than through the ref.
const MANY_ITEMS: u64 = 20_000;

/// The conditions of a filter over the whole library or a large part of it: the rarest ref
/// is looked up first, unless the date selects little in comparison.
async fn over_library(
    connection: &mut SqliteConnection,
    filter: &MediaFilter,
    also: Option<RefNumber>,
) -> Result<Condition, StorageError> {
    // The refs, and whether only what carries each itself matches.
    let refs: Vec<(RefNumber, bool)> = filter
        .refs
        .iter()
        .enumerate()
        .map(|(index, &number)| (number, filter.direct && index + 1 == filter.refs.len()))
        .chain(also.map(|number| (number, false)))
        .collect();
    let numbers: Vec<RefNumber> = refs.iter().map(|one| one.0).collect();
    let uses = ref_uses(connection, &numbers).await?;
    let carried = |index: usize| uses.get(&refs[index].0).map_or(0, |found| found.0);
    let dated = matches!(filter.date, DateFilter::Prefix(_));
    let driver = (0..refs.len())
        .min_by_key(|&index| carried(index))
        .filter(|&index| !(narrow(&filter.date) || dated && carried(index) > MANY_ITEMS));
    let mut condition = Condition::default();
    // `+` keeps the date index from being preferred to the list of a ref.
    let column = if driver.is_some() {
        "+media_items.capture_day"
    } else {
        "media_items.capture_day"
    };
    condition.date(column, &filter.date);
    if let Some(folder) = &filter.folder {
        if driver.is_none() && !narrow(&filter.date) {
            condition.among_folder(folder);
        } else {
            condition.in_folder(folder);
        }
    }
    if filter.missing {
        condition.missing();
    }
    if let Some(least) = filter.rating {
        // Said as the index of the rated items is defined, so that it can be used.
        if driver.is_none() {
            condition.and("media_items.rating > 0");
        }
        condition.rated(least);
    }
    for (index, &(number, direct)) in refs.iter().enumerate() {
        condition.and(&if driver == Some(index) {
            among_items_of(number, direct)
        } else {
            carried_by_item(number, direct)
        });
    }
    Ok(condition)
}

pub(super) fn summary(row: &SqliteRow) -> Result<MediaSummary, StorageError> {
    let identifier: String = row.try_get("identifier")?;
    let kind: String = row.try_get("media_kind")?;
    let content_hash: Vec<u8> = row.try_get("content_hash")?;
    Ok(MediaSummary {
        identifier: MediaIdentifier::parse(&identifier)
            .ok_or(StorageError::Corrupted("media identifier"))?,
        media_kind: MediaKind::from_name(&kind).ok_or(StorageError::Corrupted("media kind"))?,
        width: row.try_get("width")?,
        height: row.try_get("height")?,
        duration_seconds: row.try_get("duration_seconds")?,
        captured_at_local: row.try_get("captured_at_local")?,
        high_dynamic_range: row.try_get("high_dynamic_range")?,
        has_motion: row.try_get("has_motion")?,
        image_version: image_version(&content_hash, row.try_get("rendering_version")?),
        placeholder: row.try_get("placeholder")?,
    })
}

pub(super) const SUMMARY_COLUMNS: &str = "identifier, media_kind, width, height, duration_seconds,
    captured_at_local, high_dynamic_range, motion_offset IS NOT NULL AS has_motion,
    content_hash, placeholder, rendering_version";

impl Database {
    /// The number of items of a filter for each day, newest first; undated items last,
    /// without a day.
    pub(crate) async fn count_filtered_days(
        &self,
        connection: &mut SqliteConnection,
        filter: &MediaFilter,
    ) -> Result<Vec<(Option<String>, u64)>, StorageError> {
        let condition = over_library(connection, filter, None).await?;
        let sql = format!(
            "SELECT capture_day, COUNT(*) FROM media_items WHERE {}
             GROUP BY capture_day ORDER BY capture_day DESC",
            condition.sql()
        );
        let mut query = sqlx::query_as::<_, (Option<String>, i64)>(AssertSqlSafe(sql));
        for value in condition.values {
            query = query.bind(value);
        }
        Ok(query
            .fetch_all(connection)
            .await?
            .into_iter()
            .map(|(day, count)| (day, count.unsigned_abs()))
            .collect())
    }

    /// The items of a filter captured in a range, or without a date when there is none, in
    /// the order asked for.
    pub(crate) async fn list_filtered(
        &self,
        connection: &mut SqliteConnection,
        range: Option<&DateRange>,
        filter: &MediaFilter,
        order: SortOrder,
    ) -> Result<Vec<MediaSummary>, StorageError> {
        let mut condition = Condition::default();
        match range {
            Some(range) => condition.range("captured_at_local", range),
            None => condition.and("captured_at_local IS NULL"),
        }
        if let Some(folder) = &filter.folder {
            condition.in_folder(folder);
        }
        if filter.missing {
            condition.missing();
        }
        if let Some(least) = filter.rating {
            condition.rated(least);
        }
        for (index, &number) in filter.refs.iter().enumerate() {
            let direct = filter.direct && index + 1 == filter.refs.len();
            condition.and(&carried_by_item(number, direct));
        }
        // Ascending is the exact reverse, but for the items without a date, which have no
        // order of their own.
        let sorting = match (order, range) {
            (SortOrder::Ascending, Some(_)) => "captured_at_local, identifier DESC",
            _ => "captured_at_local DESC, identifier",
        };
        let sql = format!(
            "SELECT {SUMMARY_COLUMNS} FROM media_items WHERE {} ORDER BY {sorting}",
            condition.sql()
        );
        let mut query = sqlx::query(AssertSqlSafe(sql));
        for value in condition.values {
            query = query.bind(value);
        }
        query
            .fetch_all(connection)
            .await?
            .iter()
            .map(summary)
            .collect()
    }

    /// For each type of ref, how many items of a filter carry one of its refs, themselves
    /// or through a descendant.
    pub(crate) async fn count_filtered_types(
        &self,
        connection: &mut SqliteConnection,
        filter: &MediaFilter,
    ) -> Result<Vec<(String, u64)>, StorageError> {
        let condition = over_library(connection, filter, None).await?;
        let sql = format!(
            "SELECT above.ref_type, COUNT(DISTINCT carried.media_item)
             FROM media_refs AS carried
             JOIN ref_closure AS path ON path.descendant = carried.ref_node
             JOIN ref_nodes AS above ON above.number = path.ancestor
             WHERE carried.media_item IN (SELECT identifier FROM media_items WHERE {})
             GROUP BY above.ref_type ORDER BY above.ref_type",
            condition.sql()
        );
        let mut query = sqlx::query_as::<_, (String, i64)>(AssertSqlSafe(sql));
        for value in condition.values {
            query = query.bind(value);
        }
        Ok(query
            .fetch_all(connection)
            .await?
            .into_iter()
            .map(|(ref_type, count)| (ref_type, count.unsigned_abs()))
            .collect())
    }

    /// The number of items of a filter that also carry a ref or one of its descendants.
    pub(crate) async fn count_carrying(
        &self,
        connection: &mut SqliteConnection,
        number: RefNumber,
        filter: &MediaFilter,
    ) -> Result<u64, StorageError> {
        let condition = over_library(connection, filter, Some(number)).await?;
        let sql = format!("SELECT COUNT(*) FROM media_items WHERE {}", condition.sql());
        let mut query = sqlx::query_scalar::<_, i64>(AssertSqlSafe(sql));
        for value in condition.values {
            query = query.bind(value);
        }
        Ok(query.fetch_one(connection).await?.unsigned_abs())
    }

    /// Which of these items have their original nowhere.
    pub(crate) async fn missing_among(
        &self,
        connection: &mut SqliteConnection,
        identifiers: &[String],
    ) -> Result<Vec<String>, StorageError> {
        let mut condition = Condition::default();
        condition.and("media_items.identifier IN (SELECT value FROM json_each(?))");
        condition.missing();
        let sql = format!(
            "SELECT identifier FROM media_items WHERE {}",
            condition.sql()
        );
        Ok(sqlx::query_scalar(AssertSqlSafe(sql))
            .bind(json_list(identifiers))
            .fetch_all(connection)
            .await?)
    }

    /// The stars of those of these items that have any.
    pub(crate) async fn ratings_among(
        &self,
        connection: &mut SqliteConnection,
        identifiers: &[String],
    ) -> Result<Vec<(String, u8)>, StorageError> {
        Ok(sqlx::query_as(
            "SELECT identifier, rating FROM media_items
             WHERE identifier IN (SELECT value FROM json_each(?)) AND rating > 0",
        )
        .bind(json_list(identifiers))
        .fetch_all(connection)
        .await?)
    }

    pub(crate) async fn media_exists(
        &self,
        connection: &mut SqliteConnection,
        identifier: &str,
    ) -> Result<bool, StorageError> {
        Ok(sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM media_items WHERE identifier = ?)
                   AS "found!: bool""#,
            identifier
        )
        .fetch_one(connection)
        .await?)
    }

    pub(crate) async fn summary_of(
        &self,
        connection: &mut SqliteConnection,
        identifier: &str,
    ) -> Result<Option<MediaSummary>, StorageError> {
        let sql = format!("SELECT {SUMMARY_COLUMNS} FROM media_items WHERE identifier = ?");
        sqlx::query(AssertSqlSafe(sql))
            .bind(identifier)
            .fetch_optional(connection)
            .await?
            .as_ref()
            .map(summary)
            .transpose()
    }
}

/// The items of a selection, listed in `temp.selection` of the connection.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Selected {
    pub count: u64,
    /// Every item of the library: no need to look into the list.
    pub whole: bool,
    /// So large a part that walking through everything is faster than through the list.
    pub large: bool,
}

/// Lists the items of a selection for the statements that follow. Unknown identifiers are
/// left out.
pub(crate) async fn select(
    connection: &mut SqliteConnection,
    selection: &Selection,
) -> Result<Selected, StorageError> {
    for statement in [
        "CREATE TEMP TABLE IF NOT EXISTS selection (media_item TEXT PRIMARY KEY) WITHOUT ROWID",
        "DELETE FROM temp.selection",
    ] {
        sqlx::query(statement).execute(&mut *connection).await?;
    }
    let mut condition = Condition::default();
    match selection {
        Selection::List(identifiers) => {
            condition.and("media_items.identifier IN (SELECT value FROM json_each(?))");
            condition.values.push(json_list(identifiers));
        }
        Selection::Filter { filter, excluded } => {
            condition = over_library(connection, filter, None).await?;
            if !excluded.is_empty() {
                condition.and("+media_items.identifier NOT IN (SELECT value FROM json_each(?))");
                condition.values.push(json_list(excluded));
            }
        }
    }
    let mut sql = String::new();
    let _ = write!(
        sql,
        "INSERT INTO temp.selection SELECT identifier FROM media_items WHERE {}
         ORDER BY identifier",
        condition.sql()
    );
    let mut query = sqlx::query(AssertSqlSafe(sql));
    for value in condition.values {
        query = query.bind(value);
    }
    let count = query.execute(&mut *connection).await?.rows_affected();
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM media_items")
        .fetch_one(connection)
        .await?;
    let total = total.unsigned_abs();
    Ok(Selected {
        count,
        whole: count == total,
        large: count > total / 4,
    })
}

/// A JSON array of identifiers, which have nothing to escape once checked.
fn json_list(identifiers: &[String]) -> String {
    serde_json::Value::from(identifiers.to_vec()).to_string()
}
