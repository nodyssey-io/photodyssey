//! What guests read. Every query of photos here takes the scope of the guest and filters by
//! it: a photo is shared when it carries the shared ref or a descendant by hand and may be
//! shared.
//!
//! Only numbers of refs are written into the statements, every text is bound.

use std::collections::HashMap;
use std::fmt::Write as _;

use sqlx::{AssertSqlSafe, SqliteConnection};

use super::StorageError;
use super::media::media_detail_in;
use super::selection::{SUMMARY_COLUMNS, summary};
use crate::domain::{DateFilter, DateRange, MediaDetail, MediaSummary, RefNumber, SortOrder};
use crate::visibility::GuestScope;

/// A ref that the shared photos of a filter must carry.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GuestRefFilter {
    pub number: RefNumber,
    /// The ref itself, not a descendant.
    pub direct: bool,
}

/// The identifiers of the shared photos.
fn shared_items(scope: &GuestScope) -> String {
    format!(
        "SELECT published.media_item FROM ref_closure AS inside
         CROSS JOIN media_refs AS published ON published.ref_node = inside.descendant
         WHERE inside.ancestor = {} AND published.origin = 'manual'
           AND published.media_item NOT IN
               (SELECT identifier FROM media_items WHERE never_shared = 1)",
        scope.ref_node().0
    )
}

/// Whether an attachment, under this name in the statement, may tell a guest anything.
fn usable(scope: &GuestScope, unusable: &[RefNumber], name: &str) -> String {
    let mut condition = "1".to_owned();
    if !scope.options().include_captions {
        let _ = write!(condition, " AND {name}.origin <> 'caption'");
    }
    if !unusable.is_empty() {
        let list: Vec<String> = unusable.iter().map(|number| number.0.to_string()).collect();
        let _ = write!(
            condition,
            " AND {name}.ref_node NOT IN ({})",
            list.join(",")
        );
    }
    condition
}

/// The generations of the attachments and of the tree.
pub(crate) async fn generations(
    connection: &mut SqliteConnection,
) -> Result<(i64, i64), StorageError> {
    Ok(sqlx::query_as(
        "SELECT sharing_state.generation, catalog_state.generation
         FROM sharing_state CROSS JOIN catalog_state",
    )
    .fetch_one(connection)
    .await?)
}

/// What a share holds.
pub(crate) struct SharedCounts {
    /// Every shared item, videos included.
    pub items: u64,
    pub videos: u64,
    /// For each ref, the items that carry it or a descendant through a usable attachment.
    pub refs: HashMap<RefNumber, u64>,
}

pub(crate) async fn shared_ref_counts(
    connection: &mut SqliteConnection,
    scope: &GuestScope,
    unusable: &[RefNumber],
) -> Result<SharedCounts, StorageError> {
    let items = shared_items(scope);
    let sql = format!(
        "SELECT COUNT(*), COALESCE(SUM(media_kind = 'video'), 0) FROM media_items
         WHERE identifier IN ({items})"
    );
    let (count, videos): (i64, i64) = sqlx::query_as(AssertSqlSafe(sql))
        .fetch_one(&mut *connection)
        .await?;
    let sql = format!(
        "WITH items(media_item) AS MATERIALIZED (SELECT DISTINCT media_item FROM ({items}))
         SELECT above.ancestor, COUNT(DISTINCT carried.media_item)
         FROM items CROSS JOIN media_refs AS carried ON carried.media_item = items.media_item
         CROSS JOIN ref_closure AS above ON above.descendant = carried.ref_node
         WHERE {}
         GROUP BY above.ancestor",
        usable(scope, unusable, "carried")
    );
    let counts: Vec<(i64, i64)> = sqlx::query_as(AssertSqlSafe(sql))
        .fetch_all(connection)
        .await?;
    Ok(SharedCounts {
        items: count.unsigned_abs(),
        videos: videos.unsigned_abs(),
        refs: counts
            .into_iter()
            .map(|(number, count)| (RefNumber(number), count.unsigned_abs()))
            .collect(),
    })
}

pub(crate) async fn is_shared(
    connection: &mut SqliteConnection,
    scope: &GuestScope,
    item: &str,
) -> Result<bool, StorageError> {
    let sql = format!(
        "SELECT EXISTS (
             SELECT 1 FROM media_refs AS published
             CROSS JOIN ref_closure AS inside
               ON inside.ancestor = {} AND inside.descendant = published.ref_node
             CROSS JOIN media_items ON media_items.identifier = published.media_item
             WHERE published.media_item = ? AND published.origin = 'manual'
               AND media_items.never_shared = 0)",
        scope.ref_node().0
    );
    Ok(sqlx::query_scalar(AssertSqlSafe(sql))
        .bind(item)
        .fetch_one(connection)
        .await?)
}

/// The detail of a photo, if it is shared. Nothing is redacted yet.
pub(crate) async fn find_shared_detail(
    connection: &mut SqliteConnection,
    scope: &GuestScope,
    item: &str,
) -> Result<Option<MediaDetail>, StorageError> {
    if !is_shared(connection, scope, item).await? {
        return Ok(None);
    }
    media_detail_in(connection, item).await
}

/// The conditions on `media_items` that keep the shared photos of a filter.
fn conditions(scope: &GuestScope, refs: &[GuestRefFilter], unusable: &[RefNumber]) -> String {
    let mut sql = format!("media_items.identifier IN ({})", shared_items(scope));
    let usable = usable(scope, unusable, "carried");
    for one in refs {
        let number = one.number.0;
        let _ = if one.direct {
            write!(
                sql,
                " AND media_items.identifier IN
                     (SELECT carried.media_item FROM media_refs AS carried
                      WHERE carried.ref_node = {number} AND {usable})"
            )
        } else {
            write!(
                sql,
                " AND media_items.identifier IN
                     (SELECT carried.media_item FROM ref_closure AS below
                      CROSS JOIN media_refs AS carried ON carried.ref_node = below.descendant
                      WHERE below.ancestor = {number} AND {usable})"
            )
        };
    }
    sql
}

/// The number of shared photos of each day, newest first; undated ones last, without a day.
/// The date filter must be everything when guests do not see dates.
pub(crate) async fn count_shared_days(
    connection: &mut SqliteConnection,
    scope: &GuestScope,
    date: &DateFilter,
    refs: &[GuestRefFilter],
    unusable: &[RefNumber],
) -> Result<Vec<(Option<String>, u64)>, StorageError> {
    let mut sql = conditions(scope, refs, unusable);
    let range = match date {
        DateFilter::Prefix(_) => date.range(),
        DateFilter::Undated => {
            sql.push_str(" AND media_items.capture_day IS NULL");
            None
        }
        DateFilter::All => None,
    };
    if range.is_some() {
        sql.push_str(" AND +media_items.capture_day >= ? AND +media_items.capture_day < ?");
    }
    let sql = format!(
        "SELECT capture_day, COUNT(*) FROM media_items WHERE {sql}
         GROUP BY capture_day ORDER BY capture_day DESC"
    );
    let mut query = sqlx::query_as::<_, (Option<String>, i64)>(AssertSqlSafe(sql));
    if let Some(range) = range {
        query = query.bind(range.lower).bind(range.upper);
    }
    Ok(query
        .fetch_all(connection)
        .await?
        .into_iter()
        .map(|(day, count)| (day, count.unsigned_abs()))
        .collect())
}

/// For each ref, the shared photos of a filter that carry it or a descendant through a usable
/// attachment. The date filter must be everything when guests do not see dates.
pub(crate) async fn count_shared_view_refs(
    connection: &mut SqliteConnection,
    scope: &GuestScope,
    date: &DateFilter,
    refs: &[GuestRefFilter],
    unusable: &[RefNumber],
) -> Result<Vec<(RefNumber, u64)>, StorageError> {
    let mut items = conditions(scope, refs, unusable);
    let range = match date {
        DateFilter::Prefix(_) => date.range(),
        DateFilter::Undated => {
            items.push_str(" AND media_items.capture_day IS NULL");
            None
        }
        DateFilter::All => None,
    };
    if range.is_some() {
        items.push_str(" AND +media_items.capture_day >= ? AND +media_items.capture_day < ?");
    }
    let sql = format!(
        "WITH items(media_item) AS MATERIALIZED
             (SELECT identifier FROM media_items WHERE {items})
         SELECT above.ancestor, COUNT(DISTINCT carried.media_item)
         FROM items CROSS JOIN media_refs AS carried ON carried.media_item = items.media_item
         CROSS JOIN ref_closure AS above ON above.descendant = carried.ref_node
         WHERE {}
         GROUP BY above.ancestor",
        usable(scope, unusable, "carried")
    );
    let mut query = sqlx::query_as::<_, (i64, i64)>(AssertSqlSafe(sql));
    if let Some(range) = range {
        query = query.bind(range.lower).bind(range.upper);
    }
    Ok(query
        .fetch_all(connection)
        .await?
        .into_iter()
        .map(|(number, count)| (RefNumber(number), count.unsigned_abs()))
        .collect())
}

/// Which shared photos to list, by capture date.
#[derive(Debug, Clone)]
pub(crate) enum Listed {
    /// All of them, without regard to dates.
    All,
    Undated,
    Captured(DateRange),
}

/// The shared photos of a filter. Those not listed by capture date are in the order of their
/// identifiers.
pub(crate) async fn list_shared(
    connection: &mut SqliteConnection,
    scope: &GuestScope,
    listed: &Listed,
    refs: &[GuestRefFilter],
    unusable: &[RefNumber],
    order: SortOrder,
) -> Result<Vec<MediaSummary>, StorageError> {
    let mut sql = conditions(scope, refs, unusable);
    let sorting = match listed {
        Listed::All => "identifier",
        Listed::Undated => {
            sql.push_str(" AND captured_at_local IS NULL");
            "identifier"
        }
        Listed::Captured(_) => {
            sql.push_str(" AND captured_at_local >= ? AND captured_at_local < ?");
            match order {
                SortOrder::Ascending => "captured_at_local, identifier DESC",
                SortOrder::Descending => "captured_at_local DESC, identifier",
            }
        }
    };
    let sql = format!("SELECT {SUMMARY_COLUMNS} FROM media_items WHERE {sql} ORDER BY {sorting}");
    let mut query = sqlx::query(AssertSqlSafe(sql));
    if let Listed::Captured(range) = listed {
        query = query.bind(range.lower.clone()).bind(range.upper.clone());
    }
    query
        .fetch_all(connection)
        .await?
        .iter()
        .map(summary)
        .collect()
}
