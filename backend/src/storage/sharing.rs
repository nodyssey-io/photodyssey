//! Share links, their guest sessions, and the photos never to be shared.

use std::collections::HashSet;

use jiff::Timestamp;
use sqlx::{AssertSqlSafe, SqliteConnection};

use super::StorageError;
use super::selection::Selected;
use crate::domain::{RefNumber, ShareLinkIdentifier, ShareOptions};

#[derive(Debug, Clone)]
pub(crate) struct StoredShareLink {
    pub number: i64,
    pub identifier: ShareLinkIdentifier,
    pub ref_node: RefNumber,
    pub name: String,
    pub secret_hash: Vec<u8>,
    pub options: ShareOptions,
    pub created_at: Timestamp,
    pub expires_at: Option<Timestamp>,
    pub last_opened_at: Option<Timestamp>,
}

impl StoredShareLink {
    pub(crate) fn expired(&self, now: Timestamp) -> bool {
        self.expires_at.is_some_and(|expires_at| expires_at <= now)
    }
}

fn instant(seconds: i64) -> Result<Timestamp, StorageError> {
    Timestamp::from_second(seconds).map_err(|_| StorageError::Corrupted("instant"))
}

/// Builds a `StoredShareLink` from a row that has its columns.
macro_rules! link {
    ($row:expr) => {
        StoredShareLink {
            number: $row.number,
            identifier: ShareLinkIdentifier::parse(&$row.identifier)
                .ok_or(StorageError::Corrupted("share link identifier"))?,
            ref_node: RefNumber($row.ref_node),
            name: $row.name,
            secret_hash: $row.secret_hash,
            options: ShareOptions {
                include_captions: $row.include_captions,
                include_ref_texts: $row.include_ref_texts,
                include_capture_date: $row.include_capture_date,
                include_camera_metadata: $row.include_camera_metadata,
                include_location: $row.include_location,
                allow_original_download: $row.allow_original_download,
            },
            created_at: instant($row.created_at)?,
            expires_at: $row.expires_at.map(instant).transpose()?,
            last_opened_at: $row.last_opened_at.map(instant).transpose()?,
        }
    };
}

/// Every link, newest first.
pub(crate) async fn list_share_links(
    connection: &mut SqliteConnection,
) -> Result<Vec<StoredShareLink>, StorageError> {
    sqlx::query!(
        r#"SELECT number AS "number!", identifier, ref_node, name, secret_hash,
                  include_captions AS "include_captions!: bool",
                  include_ref_texts AS "include_ref_texts!: bool",
                  include_capture_date AS "include_capture_date!: bool",
                  include_camera_metadata AS "include_camera_metadata!: bool",
                  include_location AS "include_location!: bool",
                  allow_original_download AS "allow_original_download!: bool",
                  created_at, expires_at, last_opened_at
           FROM share_links ORDER BY created_at DESC, number DESC"#
    )
    .fetch_all(connection)
    .await?
    .into_iter()
    .map(|row| Ok(link!(row)))
    .collect()
}

pub(crate) async fn find_share_link(
    connection: &mut SqliteConnection,
    identifier: ShareLinkIdentifier,
) -> Result<Option<StoredShareLink>, StorageError> {
    let identifier = identifier.to_string();
    sqlx::query!(
        r#"SELECT number AS "number!", identifier, ref_node, name, secret_hash,
                  include_captions AS "include_captions!: bool",
                  include_ref_texts AS "include_ref_texts!: bool",
                  include_capture_date AS "include_capture_date!: bool",
                  include_camera_metadata AS "include_camera_metadata!: bool",
                  include_location AS "include_location!: bool",
                  allow_original_download AS "allow_original_download!: bool",
                  created_at, expires_at, last_opened_at
           FROM share_links WHERE identifier = ?"#,
        identifier
    )
    .fetch_optional(connection)
    .await?
    .map(|row| Ok(link!(row)))
    .transpose()
}

pub(crate) struct NewShareLinkRecord<'a> {
    pub identifier: ShareLinkIdentifier,
    pub ref_node: RefNumber,
    pub name: &'a str,
    pub secret_hash: &'a [u8],
    pub options: ShareOptions,
    pub created_at: Timestamp,
    pub expires_at: Option<Timestamp>,
}

pub(crate) async fn insert_share_link(
    connection: &mut SqliteConnection,
    link: &NewShareLinkRecord<'_>,
) -> Result<(), StorageError> {
    let identifier = link.identifier.to_string();
    let created_at = link.created_at.as_second();
    let expires_at = link.expires_at.map(Timestamp::as_second);
    let options = link.options;
    sqlx::query!(
        "INSERT INTO share_links (identifier, ref_node, name, secret_hash, include_captions,
             include_capture_date, include_camera_metadata, include_location,
             allow_original_download, include_ref_texts, created_at, expires_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        identifier,
        link.ref_node.0,
        link.name,
        link.secret_hash,
        options.include_captions,
        options.include_capture_date,
        options.include_camera_metadata,
        options.include_location,
        options.allow_original_download,
        options.include_ref_texts,
        created_at,
        expires_at,
    )
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn update_share_link(
    connection: &mut SqliteConnection,
    number: i64,
    name: &str,
    options: ShareOptions,
    expires_at: Option<Timestamp>,
) -> Result<(), StorageError> {
    let expires_at = expires_at.map(Timestamp::as_second);
    sqlx::query!(
        "UPDATE share_links SET name = ?, include_captions = ?, include_capture_date = ?,
             include_camera_metadata = ?, include_location = ?, allow_original_download = ?,
             include_ref_texts = ?, expires_at = ?
         WHERE number = ?",
        name,
        options.include_captions,
        options.include_capture_date,
        options.include_camera_metadata,
        options.include_location,
        options.allow_original_download,
        options.include_ref_texts,
        expires_at,
        number,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Removes a link and, with it, its guest sessions.
pub(crate) async fn delete_share_link(
    connection: &mut SqliteConnection,
    number: i64,
) -> Result<(), StorageError> {
    sqlx::query!("DELETE FROM share_links WHERE number = ?", number)
        .execute(connection)
        .await?;
    Ok(())
}

/// Changes the secret of a link and ends every session opened with the previous one.
pub(crate) async fn replace_share_secret(
    connection: &mut SqliteConnection,
    number: i64,
    secret_hash: &[u8],
) -> Result<(), StorageError> {
    sqlx::query!(
        "UPDATE share_links SET secret_hash = ? WHERE number = ?",
        secret_hash,
        number
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!("DELETE FROM share_sessions WHERE share_link = ?", number)
        .execute(connection)
        .await?;
    Ok(())
}

pub(crate) async fn mark_share_opened(
    connection: &mut SqliteConnection,
    number: i64,
    now: Timestamp,
) -> Result<(), StorageError> {
    let now = now.as_second();
    sqlx::query!(
        "UPDATE share_links SET last_opened_at = ? WHERE number = ?",
        now,
        number
    )
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn insert_share_session(
    connection: &mut SqliteConnection,
    token_hash: &[u8],
    link: i64,
    created_at: Timestamp,
    expires_at: Timestamp,
) -> Result<(), StorageError> {
    let created_at = created_at.as_second();
    let expires_at = expires_at.as_second();
    sqlx::query!(
        "INSERT INTO share_sessions (token_hash, share_link, created_at, expires_at)
         VALUES (?, ?, ?, ?)",
        token_hash,
        link,
        created_at,
        expires_at,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// The expiry of a session of this link that is not over at `now`.
pub(crate) async fn find_share_session(
    connection: &mut SqliteConnection,
    token_hash: &[u8],
    link: i64,
    now: Timestamp,
) -> Result<Option<Timestamp>, StorageError> {
    let now = now.as_second();
    sqlx::query_scalar!(
        "SELECT expires_at FROM share_sessions
         WHERE token_hash = ? AND share_link = ? AND expires_at > ?",
        token_hash,
        link,
        now,
    )
    .fetch_optional(connection)
    .await?
    .map(instant)
    .transpose()
}

pub(crate) async fn extend_share_session(
    connection: &mut SqliteConnection,
    token_hash: &[u8],
    expires_at: Timestamp,
) -> Result<(), StorageError> {
    let expires_at = expires_at.as_second();
    sqlx::query!(
        "UPDATE share_sessions SET expires_at = ? WHERE token_hash = ?",
        expires_at,
        token_hash,
    )
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn delete_expired_share_sessions(
    connection: &mut SqliteConnection,
    now: Timestamp,
) -> Result<(), StorageError> {
    let now = now.as_second();
    sqlx::query!("DELETE FROM share_sessions WHERE expires_at <= ?", now)
        .execute(connection)
        .await?;
    Ok(())
}

/// The refs whose text is not empty.
pub(crate) async fn described_refs(
    connection: &mut SqliteConnection,
) -> Result<Vec<RefNumber>, StorageError> {
    Ok(
        sqlx::query_scalar!(r#"SELECT number AS "number!" FROM ref_nodes WHERE description <> ''"#)
            .fetch_all(connection)
            .await?
            .into_iter()
            .map(RefNumber)
            .collect(),
    )
}

/// The refs that have an unexpired link.
pub(crate) async fn linked_refs(
    connection: &mut SqliteConnection,
    now: Timestamp,
) -> Result<HashSet<RefNumber>, StorageError> {
    let now = now.as_second();
    Ok(sqlx::query_scalar!(
        "SELECT ref_node FROM share_links WHERE expires_at IS NULL OR expires_at > ?",
        now
    )
    .fetch_all(connection)
    .await?
    .into_iter()
    .map(RefNumber)
    .collect())
}

/// Whether an item is never to be shared, and the refs attached to it by hand.
pub(crate) async fn item_sharing(
    connection: &mut SqliteConnection,
    item: &str,
) -> Result<(bool, Vec<RefNumber>), StorageError> {
    let never_shared = sqlx::query_scalar!(
        r#"SELECT never_shared AS "never_shared!: bool" FROM media_items WHERE identifier = ?"#,
        item
    )
    .fetch_optional(&mut *connection)
    .await?
    .unwrap_or(false);
    let manual = sqlx::query_scalar!(
        "SELECT ref_node FROM media_refs WHERE media_item = ? AND origin = 'manual'",
        item
    )
    .fetch_all(connection)
    .await?
    .into_iter()
    .map(RefNumber)
    .collect();
    Ok((never_shared, manual))
}

/// Sets or clears the flag of the selected items, and returns how many changed.
pub(crate) async fn set_never_shared(
    connection: &mut SqliteConnection,
    never_shared: bool,
) -> Result<u64, StorageError> {
    Ok(sqlx::query(
        "UPDATE media_items SET never_shared = ?1
         WHERE identifier IN (SELECT media_item FROM temp.selection) AND never_shared <> ?1",
    )
    .bind(never_shared)
    .execute(connection)
    .await?
    .rows_affected())
}

pub(crate) async fn count_never_shared(
    connection: &mut SqliteConnection,
    selected: Selected,
) -> Result<u64, StorageError> {
    let condition = if selected.whole {
        ""
    } else {
        " AND identifier IN (SELECT media_item FROM temp.selection)"
    };
    let sql = format!("SELECT COUNT(*) FROM media_items WHERE never_shared = 1{condition}");
    let count: i64 = sqlx::query_scalar(AssertSqlSafe(sql))
        .fetch_one(connection)
        .await?;
    Ok(count.unsigned_abs())
}

/// Of the items that carry a ref or a descendant in any way: how many are never to be
/// shared, and how many of the others carry it only by their caption or metadata.
pub(crate) async fn unshared_counts(
    connection: &mut SqliteConnection,
    ref_node: RefNumber,
) -> Result<(u64, u64), StorageError> {
    let (never_shared, mentioned_only): (i64, i64) = sqlx::query_as(
        "SELECT COALESCE(SUM(media_items.never_shared), 0),
                COALESCE(SUM(media_items.never_shared = 0 AND carried.by_hand = 0), 0)
         FROM (SELECT media_refs.media_item AS media_item,
                      MAX(media_refs.origin = 'manual') AS by_hand
               FROM ref_closure AS inside
               CROSS JOIN media_refs ON media_refs.ref_node = inside.descendant
               WHERE inside.ancestor = ?
               GROUP BY media_refs.media_item) AS carried
         CROSS JOIN media_items ON media_items.identifier = carried.media_item",
    )
    .bind(ref_node.0)
    .fetch_one(connection)
    .await?;
    Ok((never_shared.unsigned_abs(), mentioned_only.unsigned_abs()))
}
