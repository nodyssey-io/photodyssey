//! Source directories and the files found in them.

use jiff::Timestamp;

use super::{Database, StorageError};
use crate::domain::SourceDirectoryIdentifier;

#[derive(Debug, Clone)]
pub struct SourceRecord {
    pub identifier: SourceDirectoryIdentifier,
    /// Canonical absolute path, as raw bytes.
    pub path: Vec<u8>,
    pub available: bool,
    pub last_scanned_at: Option<Timestamp>,
    pub item_count: u64,
    pub annotated_item_count: u64,
}

/// A file already known in a source directory.
#[derive(Debug, Clone)]
pub struct KnownFile {
    pub identifier: i64,
    pub path_key: Vec<u8>,
    pub relative_path: Vec<u8>,
    pub size: i64,
    pub modified_ns: i64,
    pub missing: bool,
}

/// A new or changed file, to be processed.
#[derive(Debug, Clone)]
pub struct FoundFile {
    pub relative_path: Vec<u8>,
    pub path_key: Vec<u8>,
    pub size: i64,
    pub modified_ns: i64,
}

/// Part of what a scan learnt, applied in one transaction.
#[derive(Debug, Default)]
pub struct ScanChanges {
    pub changed: Vec<FoundFile>,
    /// Files that were missing and are back, unchanged. The path is stored again, since its
    /// Unicode normalisation may differ.
    pub returned: Vec<(i64, Vec<u8>)>,
    pub missing: Vec<i64>,
}

#[derive(Debug, Clone)]
pub struct StoredFile {
    pub source_path: Vec<u8>,
    pub relative_path: Vec<u8>,
    pub size: i64,
    pub missing: bool,
}

fn source_identifier(text: &str) -> Result<SourceDirectoryIdentifier, StorageError> {
    SourceDirectoryIdentifier::parse(text)
        .ok_or(StorageError::Corrupted("source directory identifier"))
}

impl Database {
    pub async fn list_source_directories(&self) -> Result<Vec<SourceRecord>, StorageError> {
        let rows = sqlx::query!(
            r#"SELECT identifier AS "identifier!", path AS "path!: Vec<u8>",
                      available AS "available!: bool", last_scanned_at,
                      (SELECT COUNT(DISTINCT media_item) FROM media_files
                       WHERE source_directory = source_directories.identifier)
                          AS "item_count!: i64",
                      (SELECT COUNT(*) FROM annotated_items
                       WHERE source = source_directories.identifier)
                          AS "annotated_item_count!: i64"
               FROM source_directories ORDER BY path"#
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                Ok(SourceRecord {
                    identifier: source_identifier(&row.identifier)?,
                    path: row.path,
                    available: row.available,
                    last_scanned_at: row
                        .last_scanned_at
                        .map(Timestamp::from_second)
                        .transpose()
                        .map_err(|_| StorageError::Corrupted("scan date"))?,
                    item_count: row.item_count.unsigned_abs(),
                    annotated_item_count: row.annotated_item_count.unsigned_abs(),
                })
            })
            .collect()
    }

    pub async fn find_source_directory(
        &self,
        identifier: SourceDirectoryIdentifier,
    ) -> Result<Option<SourceRecord>, StorageError> {
        Ok(self
            .list_source_directories()
            .await?
            .into_iter()
            .find(|source| source.identifier == identifier))
    }

    pub async fn insert_source_directory(
        &self,
        identifier: SourceDirectoryIdentifier,
        path: &[u8],
        created_at: Timestamp,
    ) -> Result<(), StorageError> {
        let identifier = identifier.to_string();
        let created_at = created_at.as_second();
        sqlx::query!(
            "INSERT INTO source_directories (identifier, path, created_at) VALUES (?, ?, ?)",
            identifier,
            path,
            created_at,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Removes a source directory and its files from the index. Items without any file left
    /// are for `collect_orphans`.
    pub async fn delete_source_directory(
        &self,
        identifier: SourceDirectoryIdentifier,
    ) -> Result<bool, StorageError> {
        let identifier = identifier.to_string();
        let result = sqlx::query!(
            "DELETE FROM source_directories WHERE identifier = ?",
            identifier
        )
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    /// Records the outcome of a scan. `scanned_at` is absent when the scan was suspended.
    pub async fn set_source_directory_state(
        &self,
        identifier: SourceDirectoryIdentifier,
        available: bool,
        scanned_at: Option<Timestamp>,
    ) -> Result<(), StorageError> {
        let identifier = identifier.to_string();
        let scanned_at = scanned_at.map(Timestamp::as_second);
        sqlx::query!(
            "UPDATE source_directories
             SET available = ?, last_scanned_at = COALESCE(?, last_scanned_at)
             WHERE identifier = ?",
            available,
            scanned_at,
            identifier,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_known_files(
        &self,
        source: SourceDirectoryIdentifier,
    ) -> Result<Vec<KnownFile>, StorageError> {
        let source = source.to_string();
        let rows = sqlx::query!(
            r#"SELECT identifier AS "identifier!", path_key AS "path_key!: Vec<u8>",
                      relative_path AS "relative_path!: Vec<u8>", size AS "size!",
                      modified_ns AS "modified_ns!", missing AS "missing!: bool"
               FROM media_files WHERE source_directory = ?"#,
            source
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| KnownFile {
                identifier: row.identifier,
                path_key: row.path_key,
                relative_path: row.relative_path,
                size: row.size,
                modified_ns: row.modified_ns,
                missing: row.missing,
            })
            .collect())
    }

    /// Applies part of a scan and queues the changed files.
    pub async fn apply_scan_changes(
        &self,
        source: SourceDirectoryIdentifier,
        changes: &ScanChanges,
    ) -> Result<(), StorageError> {
        let source = source.to_string();
        let mut transaction = self.write().await?;
        if !changes.changed.is_empty() {
            // The count of processed files starts over when the queue was empty.
            sqlx::query!(
                "UPDATE indexing_state SET processed_count = 0 WHERE NOT EXISTS
                 (SELECT 1 FROM indexing_jobs WHERE state IN ('pending', 'running'))"
            )
            .execute(&mut *transaction)
            .await?;
        }
        for file in &changes.changed {
            let identifier = sqlx::query_scalar!(
                r#"INSERT INTO media_files
                       (source_directory, relative_path, path_key, size, modified_ns)
                   VALUES (?, ?, ?, ?, ?)
                   ON CONFLICT (source_directory, path_key) DO UPDATE SET
                       relative_path = excluded.relative_path, size = excluded.size,
                       modified_ns = excluded.modified_ns, missing = 0
                   RETURNING identifier AS "identifier!""#,
                source,
                file.relative_path,
                file.path_key,
                file.size,
                file.modified_ns,
            )
            .fetch_one(&mut *transaction)
            .await?;
            sqlx::query!(
                "INSERT INTO indexing_jobs (file, priority) VALUES (?, ?)
                 ON CONFLICT (file) DO UPDATE SET
                     priority = excluded.priority, state = 'pending', revision = revision + 1,
                     attempts = 0, not_before = 0, failure = NULL, rendering = 0",
                identifier,
                file.modified_ns,
            )
            .execute(&mut *transaction)
            .await?;
        }
        for (identifier, relative_path) in &changes.returned {
            sqlx::query!(
                "UPDATE media_files SET missing = 0, relative_path = ? WHERE identifier = ?",
                relative_path,
                identifier,
            )
            .execute(&mut *transaction)
            .await?;
        }
        for identifier in &changes.missing {
            // A file that was never processed has nothing to keep.
            sqlx::query!(
                "DELETE FROM media_files WHERE identifier = ? AND media_item IS NULL",
                identifier
            )
            .execute(&mut *transaction)
            .await?;
            sqlx::query!("DELETE FROM indexing_jobs WHERE file = ?", identifier)
                .execute(&mut *transaction)
                .await?;
            sqlx::query!(
                "UPDATE media_files SET missing = 1 WHERE identifier = ?",
                identifier
            )
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Forgets the missing paths of items that are also found elsewhere: they were relocated.
    pub async fn forget_relocated_files(&self) -> Result<(), StorageError> {
        sqlx::query!(
            "DELETE FROM media_files WHERE missing = 1 AND media_item IS NOT NULL AND EXISTS
             (SELECT 1 FROM media_files AS other
              WHERE other.media_item = media_files.media_item AND other.missing = 0
                -- A file waiting to be read again may no longer have this content.
                AND NOT EXISTS (SELECT 1 FROM indexing_jobs
                                WHERE indexing_jobs.file = other.identifier
                                  AND indexing_jobs.rendering = 0))"
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The places where an item is found, present ones first.
    pub async fn list_item_files(&self, item: &str) -> Result<Vec<StoredFile>, StorageError> {
        let rows = sqlx::query!(
            r#"SELECT source_directories.path AS "source_path!: Vec<u8>",
                      media_files.relative_path AS "relative_path!: Vec<u8>",
                      media_files.size AS "size!", media_files.missing AS "missing!: bool"
               FROM media_files
               JOIN source_directories
                 ON source_directories.identifier = media_files.source_directory
               WHERE media_files.media_item = ?
               ORDER BY media_files.missing, source_directories.path, media_files.relative_path"#,
            item
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| StoredFile {
                source_path: row.source_path,
                relative_path: row.relative_path,
                size: row.size,
                missing: row.missing,
            })
            .collect())
    }
}
