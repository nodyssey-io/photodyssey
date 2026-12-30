//! Media items: recording the processed files, and reading the library.

use jiff::Timestamp;

use super::annotations::move_annotations;
use super::metadata::{MetadataValues, apply_metadata};
use super::{Database, Job, StorageError};
use crate::domain::{
    CaptureDate, DateRange, Exposure, MediaDetail, MediaIdentifier, MediaKind, MediaSummary,
    SortOrder, image_version,
};

/// Everything learnt from a file whose content was not yet known.
#[derive(Debug, Clone)]
pub struct NewItem {
    pub kind: MediaKind,
    pub format: &'static str,
    pub width: u32,
    pub height: u32,
    pub duration_seconds: Option<f64>,
    pub captured: CaptureDate,
    pub high_dynamic_range: bool,
    /// Offset and length of the clip of a motion photo.
    pub motion: Option<(u64, u64)>,
    pub exposure: Exposure,
    pub placeholder: Option<Vec<u8>>,
    pub rendering_version: u32,
    /// What `ExifTool` said, as JSON.
    pub metadata: String,
    /// The keywords written in the file.
    pub keywords: Vec<String>,
    /// The stars written in the file, from 1 to 5.
    pub rating: Option<u8>,
}

/// What serving the files of an item needs.
#[derive(Debug, Clone)]
pub struct StoredItem {
    pub content_hash: Vec<u8>,
    pub kind: MediaKind,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub high_dynamic_range: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayCount {
    /// `2026-07-14`.
    pub day: String,
    pub count: u64,
}

fn dimension(value: i64) -> Result<u32, StorageError> {
    u32::try_from(value).map_err(|_| StorageError::Corrupted("dimension"))
}

fn kind(name: &str) -> Result<MediaKind, StorageError> {
    MediaKind::from_name(name).ok_or(StorageError::Corrupted("media kind"))
}

fn identifier(text: &str) -> Result<MediaIdentifier, StorageError> {
    MediaIdentifier::parse(text).ok_or(StorageError::Corrupted("media identifier"))
}

/// Builds a `MediaSummary` from a row that has its columns.
macro_rules! summary {
    ($row:expr) => {
        MediaSummary {
            identifier: identifier(&$row.identifier)?,
            media_kind: kind(&$row.media_kind)?,
            width: dimension($row.width)?,
            height: dimension($row.height)?,
            duration_seconds: $row.duration_seconds,
            captured_at_local: $row.captured_at_local,
            high_dynamic_range: $row.high_dynamic_range,
            has_motion: $row.has_motion,
            image_version: image_version(&$row.content_hash, $row.rendering_version),
            placeholder: $row.placeholder,
        }
    };
}

impl Database {
    /// Attaches the file of a job to the item that already has this content, and ends the job.
    /// Says `false`, changing nothing, when no item has it.
    pub async fn attach_to_known_content(
        &self,
        job: &Job,
        content_hash: &[u8],
        now: Timestamp,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.write().await?;
        let Some(item) = sqlx::query_scalar!(
            r#"SELECT identifier AS "identifier!" FROM media_items WHERE content_hash = ?"#,
            content_hash
        )
        .fetch_optional(&mut *transaction)
        .await?
        else {
            return Ok(false);
        };
        let left = sqlx::query_scalar!(
            r#"SELECT media_item AS "media_item!" FROM media_files
               WHERE identifier = ? AND media_item IS NOT NULL AND media_item <> ?
                 AND NOT EXISTS (SELECT 1 FROM media_files AS other
                                 WHERE other.media_item = media_files.media_item
                                   AND other.identifier <> media_files.identifier)"#,
            job.file,
            item,
        )
        .fetch_optional(&mut *transaction)
        .await?;
        if finish(&mut transaction, job, &item).await?
            && let Some(left) = left
        {
            move_annotations(&mut transaction, &left, &item, now).await?;
        }
        transaction.commit().await?;
        Ok(true)
    }

    /// Records a new content and ends the job. A file that changed keeps its item, unless
    /// other files, even missing ones, still have the previous content, or its new content
    /// has an item already: the annotations then follow it if the previous item is left
    /// without a file. Returns the hash that was replaced.
    ///
    /// Nothing is recorded if the job is outdated: the file left the index or changed again.
    pub async fn record_content(
        &self,
        job: &Job,
        content_hash: &[u8],
        item: &NewItem,
        added_at: Timestamp,
    ) -> Result<Option<Vec<u8>>, StorageError> {
        let mut transaction = self.write().await?;
        let previous = sqlx::query!(
            r#"SELECT media_items.identifier AS "identifier!",
                      media_items.content_hash AS "content_hash!: Vec<u8>"
               FROM media_files
               JOIN indexing_jobs ON indexing_jobs.file = media_files.identifier
               JOIN media_items ON media_items.identifier = media_files.media_item
               WHERE media_files.identifier = ? AND indexing_jobs.revision = ?
                 AND NOT EXISTS (SELECT 1 FROM media_files AS other
                                 WHERE other.media_item = media_files.media_item
                                   AND other.identifier <> media_files.identifier)"#,
            job.file,
            job.revision,
        )
        .fetch_optional(&mut *transaction)
        .await?;
        let existing = sqlx::query_scalar!(
            r#"SELECT identifier AS "identifier!" FROM media_items WHERE content_hash = ?"#,
            content_hash
        )
        .fetch_optional(&mut *transaction)
        .await?;
        // A content already known has its refs: what was detached since stays so.
        let new_content = existing.is_none();
        let (target, replaced, left) = match (existing, previous) {
            (Some(existing), previous) => {
                let left = previous
                    .map(|previous| previous.identifier)
                    .filter(|previous| *previous != existing);
                (existing, None, left)
            }
            (None, Some(previous)) => (previous.identifier, Some(previous.content_hash), None),
            (None, None) => (MediaIdentifier::random().to_string(), None, None),
        };

        save_item(&mut transaction, &target, content_hash, item, added_at).await?;
        if new_content {
            let values = MetadataValues {
                camera: item.exposure.camera.clone(),
                lens: item.exposure.lens.clone(),
                keywords: item.keywords.clone(),
            };
            apply_metadata(&mut transaction, &target, &values, added_at).await?;
        }
        if !finish(&mut transaction, job, &target).await? {
            return Ok(None);
        }
        if let Some(left) = left {
            move_annotations(&mut transaction, &left, &target, added_at).await?;
        }
        transaction.commit().await?;
        Ok(replaced)
    }

    /// Removes the items that are found nowhere any more, not even as missing files, and
    /// returns their content hashes.
    pub async fn collect_orphans(&self) -> Result<Vec<Vec<u8>>, StorageError> {
        let hashes = sqlx::query_scalar!(
            r#"DELETE FROM media_items WHERE NOT EXISTS
               (SELECT 1 FROM media_files WHERE media_files.media_item = media_items.identifier)
               RETURNING content_hash AS "content_hash!: Vec<u8>""#
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(hashes)
    }

    pub async fn has_content(&self, content_hash: &[u8]) -> Result<bool, StorageError> {
        Ok(sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM media_items WHERE content_hash = ?)
                   AS "found!: bool""#,
            content_hash
        )
        .fetch_one(&self.pool)
        .await?)
    }

    /// The number of dated items of each day in a range, newest first.
    pub async fn count_days(&self, range: &DateRange) -> Result<Vec<DayCount>, StorageError> {
        let rows = sqlx::query!(
            r#"SELECT capture_day AS "day!", COUNT(*) AS "count!: i64" FROM media_items
               WHERE capture_day >= ? AND capture_day < ?
               GROUP BY capture_day ORDER BY capture_day DESC"#,
            range.lower,
            range.upper,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| DayCount {
                day: row.day,
                count: row.count.unsigned_abs(),
            })
            .collect())
    }

    /// The place of every file present of an item: source directory, path inside it, item.
    /// The files of one item of one source follow each other.
    pub async fn list_item_places(&self) -> Result<Vec<(String, Vec<u8>, String)>, StorageError> {
        let rows = sqlx::query!(
            r#"SELECT source_directory AS "source!", path_key AS "path!: Vec<u8>",
                   media_item AS "item!"
               FROM media_files
               WHERE media_item IS NOT NULL AND missing = 0
               ORDER BY source_directory, media_item"#
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.source, row.path, row.item))
            .collect())
    }

    pub async fn count_undated(&self) -> Result<u64, StorageError> {
        let count = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!: i64" FROM media_items WHERE capture_day IS NULL"#
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(count.unsigned_abs())
    }

    /// The items captured in a range, in the order asked for.
    pub async fn list_captured(
        &self,
        range: &DateRange,
        order: SortOrder,
    ) -> Result<Vec<MediaSummary>, StorageError> {
        // Read newest first either way: turning the rows round is the whole difference.
        let rows = sqlx::query!(
            r#"SELECT identifier AS "identifier!", media_kind AS "media_kind!",
                      width AS "width!", height AS "height!", duration_seconds,
                      captured_at_local, high_dynamic_range AS "high_dynamic_range!: bool",
                      motion_offset IS NOT NULL AS "has_motion!: bool",
                      content_hash AS "content_hash!: Vec<u8>", placeholder,
                      rendering_version AS "rendering_version!"
               FROM media_items
               WHERE captured_at_local >= ? AND captured_at_local < ?
               ORDER BY captured_at_local DESC, identifier"#,
            range.lower,
            range.upper,
        )
        .fetch_all(&self.pool)
        .await?;
        let mut items = rows
            .into_iter()
            .map(|row| Ok(summary!(row)))
            .collect::<Result<Vec<_>, StorageError>>()?;
        if order == SortOrder::Ascending {
            items.reverse();
        }
        Ok(items)
    }

    pub async fn list_undated(&self) -> Result<Vec<MediaSummary>, StorageError> {
        let rows = sqlx::query!(
            r#"SELECT identifier AS "identifier!", media_kind AS "media_kind!",
                      width AS "width!", height AS "height!", duration_seconds,
                      captured_at_local, high_dynamic_range AS "high_dynamic_range!: bool",
                      motion_offset IS NOT NULL AS "has_motion!: bool",
                      content_hash AS "content_hash!: Vec<u8>", placeholder,
                      rendering_version AS "rendering_version!"
               FROM media_items
               WHERE captured_at_local IS NULL
               ORDER BY identifier"#
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(|row| Ok(summary!(row))).collect()
    }

    pub async fn find_media_detail(
        &self,
        item: MediaIdentifier,
    ) -> Result<Option<MediaDetail>, StorageError> {
        let mut connection = self.pool.acquire().await?;
        media_detail_in(&mut connection, &item.to_string()).await
    }

    pub async fn find_stored_item(
        &self,
        item: MediaIdentifier,
    ) -> Result<Option<StoredItem>, StorageError> {
        let item = item.to_string();
        let Some(row) = sqlx::query!(
            r#"SELECT content_hash AS "content_hash!: Vec<u8>", media_kind AS "media_kind!",
                      format AS "format!", width AS "width!", height AS "height!",
                      high_dynamic_range AS "high_dynamic_range!: bool"
               FROM media_items WHERE identifier = ?"#,
            item
        )
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };
        Ok(Some(StoredItem {
            content_hash: row.content_hash,
            kind: kind(&row.media_kind)?,
            format: row.format,
            width: dimension(row.width)?,
            height: dimension(row.height)?,
            high_dynamic_range: row.high_dynamic_range,
        }))
    }
}

/// The detail of an item, as the connection sees it.
pub(super) async fn media_detail_in(
    connection: &mut sqlx::SqliteConnection,
    item: &str,
) -> Result<Option<MediaDetail>, StorageError> {
    let Some(row) = sqlx::query!(
        r#"SELECT identifier AS "identifier!", media_kind AS "media_kind!",
                  width AS "width!", height AS "height!", duration_seconds,
                  captured_at_local, high_dynamic_range AS "high_dynamic_range!: bool",
                  motion_offset IS NOT NULL AS "has_motion!: bool",
                  content_hash AS "content_hash!: Vec<u8>", placeholder,
                  rendering_version AS "rendering_version!", capture_offset_minutes, capture_precision,
                  capture_date_uncertain AS "capture_date_uncertain!: bool", camera, lens,
                  exposure_time_seconds, aperture, sensitivity, focal_length_millimetres,
                  latitude, longitude
           FROM media_items WHERE identifier = ?"#,
        item
    )
    .fetch_optional(connection)
    .await?
    else {
        return Ok(None);
    };
    Ok(Some(MediaDetail {
        capture_offset_minutes: row
            .capture_offset_minutes
            .and_then(|minutes| i32::try_from(minutes).ok()),
        capture_precision: row.capture_precision,
        capture_date_uncertain: row.capture_date_uncertain,
        exposure: Exposure {
            camera: row.camera,
            lens: row.lens,
            exposure_time_seconds: row.exposure_time_seconds,
            aperture: row.aperture,
            sensitivity: row.sensitivity,
            focal_length_millimetres: row.focal_length_millimetres,
            latitude: row.latitude,
            longitude: row.longitude,
        },
        summary: summary!(row),
    }))
}

/// Inserts an item, or replaces what was known of its content, except a date or a rating set by hand.
async fn save_item(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    target: &str,
    content_hash: &[u8],
    item: &NewItem,
    added_at: Timestamp,
) -> Result<(), StorageError> {
    let kind = item.kind.name();
    let day = item
        .captured
        .local
        .as_deref()
        .and_then(|date| date.get(..10));
    let precision = item.captured.local.as_ref().map(|_| "instant");
    let origin = item.captured.local.as_ref().map(|_| "metadata");
    let motion_offset = item
        .motion
        .and_then(|(offset, _)| i64::try_from(offset).ok());
    let motion_length = item
        .motion
        .and_then(|(_, length)| i64::try_from(length).ok());
    let added_at = added_at.as_second();
    let rating = item.rating.unwrap_or(0);
    let rating_origin = item.rating.map(|_| "metadata");
    let exposure = &item.exposure;
    sqlx::query!(
        "INSERT INTO media_items (identifier, content_hash, media_kind, format, width,
             height, duration_seconds, captured_at_local, capture_day,
             capture_offset_minutes, capture_precision, capture_date_origin,
             capture_date_uncertain, high_dynamic_range, motion_offset, motion_length,
             camera, lens, exposure_time_seconds, aperture, sensitivity,
             focal_length_millimetres, latitude, longitude, placeholder, added_at,
             rendering_version, rating, rating_origin, file_rating)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
             ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30)
         ON CONFLICT (identifier) DO UPDATE SET
             content_hash = ?2, media_kind = ?3, format = ?4, width = ?5, height = ?6,
             duration_seconds = ?7,
             captured_at_local = CASE capture_date_origin WHEN 'manual'
                 THEN captured_at_local ELSE ?8 END,
             capture_day = CASE capture_date_origin WHEN 'manual'
                 THEN capture_day ELSE ?9 END,
             capture_offset_minutes = CASE capture_date_origin WHEN 'manual'
                 THEN capture_offset_minutes ELSE ?10 END,
             capture_precision = CASE capture_date_origin WHEN 'manual'
                 THEN capture_precision ELSE ?11 END,
             capture_date_uncertain = CASE capture_date_origin WHEN 'manual'
                 THEN capture_date_uncertain ELSE ?13 END,
             capture_date_origin = CASE capture_date_origin WHEN 'manual'
                 THEN 'manual' ELSE ?12 END,
             high_dynamic_range = ?14, motion_offset = ?15, motion_length = ?16,
             camera = ?17, lens = ?18, exposure_time_seconds = ?19, aperture = ?20,
             sensitivity = ?21, focal_length_millimetres = ?22, latitude = ?23,
             longitude = ?24, placeholder = ?25, rendering_version = ?27,
             rating = CASE rating_origin WHEN 'manual' THEN rating ELSE ?28 END,
             rating_origin = CASE rating_origin WHEN 'manual' THEN 'manual' ELSE ?29 END,
             file_rating = ?30",
        target,
        content_hash,
        kind,
        item.format,
        item.width,
        item.height,
        item.duration_seconds,
        item.captured.local,
        day,
        item.captured.offset_minutes,
        precision,
        origin,
        item.captured.uncertain,
        item.high_dynamic_range,
        motion_offset,
        motion_length,
        exposure.camera,
        exposure.lens,
        exposure.exposure_time_seconds,
        exposure.aperture,
        exposure.sensitivity,
        exposure.focal_length_millimetres,
        exposure.latitude,
        exposure.longitude,
        item.placeholder,
        added_at,
        item.rendering_version,
        rating,
        rating_origin,
        item.rating,
    )
    .execute(&mut **transaction)
    .await?;
    sqlx::query!(
        "INSERT INTO media_metadata (media_item, exiftool) VALUES (?1, ?2)
         ON CONFLICT (media_item) DO UPDATE SET exiftool = ?2",
        target,
        item.metadata,
    )
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Attaches the file of a job to an item and ends the job. Says `false` if the job is
/// outdated, in which case the transaction must be dropped.
async fn finish(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job: &Job,
    item: &str,
) -> Result<bool, StorageError> {
    let ended = sqlx::query!(
        "DELETE FROM indexing_jobs WHERE file = ? AND revision = ?",
        job.file,
        job.revision,
    )
    .execute(&mut **transaction)
    .await?;
    if ended.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query!(
        "UPDATE media_files SET media_item = ? WHERE identifier = ?",
        item,
        job.file,
    )
    .execute(&mut **transaction)
    .await?;
    sqlx::query!(
        "DELETE FROM media_files WHERE missing = 1 AND media_item = ?1 AND EXISTS
         (SELECT 1 FROM media_files WHERE media_item = ?1 AND missing = 0)",
        item
    )
    .execute(&mut **transaction)
    .await?;
    sqlx::query!("UPDATE indexing_state SET processed_count = processed_count + 1")
        .execute(&mut **transaction)
        .await?;
    Ok(true)
}
