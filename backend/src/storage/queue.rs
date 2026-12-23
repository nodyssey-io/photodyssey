//! The indexing queue, kept in the database so that a restart resumes it.

use jiff::Timestamp;

use super::{Database, StorageError};
use crate::domain::{FailureReason, SourceDirectoryIdentifier};

/// A file to process.
#[derive(Debug, Clone)]
pub struct Job {
    pub file: i64,
    pub revision: i64,
    pub attempts: i64,
    pub source_directory: SourceDirectoryIdentifier,
    pub source_path: Vec<u8>,
    pub relative_path: Vec<u8>,
    pub size: i64,
    pub modified_ns: i64,
    /// Only the images are to be generated again.
    pub rendering: bool,
}

/// The item whose images are to be generated again.
#[derive(Debug, Clone)]
pub struct RenderingTarget {
    pub content_hash: Vec<u8>,
    pub format: String,
    pub rendering_version: i64,
}

/// A present file of an item, and what its images are.
#[derive(Debug, Clone)]
pub struct RenderedFile {
    pub file: i64,
    pub content_hash: Vec<u8>,
    pub rendering_version: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueStatus {
    pub paused: bool,
    pub pending: u64,
    pub processed: u64,
    pub failed: u64,
}

impl Database {
    /// Puts back the jobs that were running when the server stopped.
    pub async fn resume_jobs(&self) -> Result<(), StorageError> {
        sqlx::query!("UPDATE indexing_jobs SET state = 'pending' WHERE state = 'running'")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Takes the newest file that is ready to be processed, unless the queue is paused.
    pub async fn claim_job(&self, now: Timestamp) -> Result<Option<Job>, StorageError> {
        let now = now.as_second();
        // Looked up without the write lock first: idle workers must not block anything.
        let ready = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM indexing_jobs, indexing_state
               WHERE state = 'pending' AND not_before <= ? AND paused = 0) AS "ready!: bool""#,
            now
        )
        .fetch_one(&self.pool)
        .await?;
        if !ready {
            return Ok(None);
        }
        let mut transaction = self.write().await?;
        let Some(row) = sqlx::query!(
            r#"SELECT media_files.identifier AS "file!", indexing_jobs.revision AS "revision!",
                      indexing_jobs.attempts AS "attempts!",
                      source_directories.identifier AS "source_directory!",
                      source_directories.path AS "source_path!: Vec<u8>",
                      media_files.relative_path AS "relative_path!: Vec<u8>",
                      media_files.size AS "size!", media_files.modified_ns AS "modified_ns!",
                      indexing_jobs.rendering AS "rendering!: bool"
               FROM indexing_jobs
               JOIN media_files ON media_files.identifier = indexing_jobs.file
               JOIN source_directories
                 ON source_directories.identifier = media_files.source_directory
               WHERE indexing_jobs.state = 'pending' AND indexing_jobs.not_before <= ?
               ORDER BY indexing_jobs.rendering, indexing_jobs.priority DESC, indexing_jobs.file
               LIMIT 1"#,
            now
        )
        .fetch_optional(&mut *transaction)
        .await?
        else {
            return Ok(None);
        };
        sqlx::query!(
            "UPDATE indexing_jobs SET state = 'running' WHERE file = ?",
            row.file
        )
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(Some(Job {
            file: row.file,
            revision: row.revision,
            attempts: row.attempts,
            source_directory: SourceDirectoryIdentifier::parse(&row.source_directory)
                .ok_or(StorageError::Corrupted("source directory identifier"))?,
            source_path: row.source_path,
            relative_path: row.relative_path,
            size: row.size,
            modified_ns: row.modified_ns,
            rendering: row.rendering,
        }))
    }

    /// Records a failure. The job is tried again after `retry_at`, if given.
    pub async fn fail_job(
        &self,
        job: &Job,
        reason: FailureReason,
        retry_at: Option<Timestamp>,
    ) -> Result<(), StorageError> {
        let state = if retry_at.is_some() {
            "pending"
        } else {
            "failed"
        };
        let failure = reason.name();
        let not_before = retry_at.map_or(0, Timestamp::as_second);
        sqlx::query!(
            "UPDATE indexing_jobs
             SET state = ?, failure = ?, not_before = ?, attempts = attempts + 1
             WHERE file = ? AND revision = ?",
            state,
            failure,
            not_before,
            job.file,
            job.revision,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Drops a job and makes the next scan see its file as changed.
    pub async fn postpone_to_next_scan(&self, job: &Job) -> Result<(), StorageError> {
        let mut transaction = self.write().await?;
        let dropped = sqlx::query!(
            "DELETE FROM indexing_jobs WHERE file = ? AND revision = ?",
            job.file,
            job.revision,
        )
        .execute(&mut *transaction)
        .await?;
        if dropped.rows_affected() > 0 {
            sqlx::query!(
                "UPDATE media_files SET modified_ns = -1 WHERE identifier = ?",
                job.file
            )
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// The present files of a source directory that have an item and no job.
    pub async fn list_rendered_files(
        &self,
        source: SourceDirectoryIdentifier,
    ) -> Result<Vec<RenderedFile>, StorageError> {
        let source = source.to_string();
        let rows = sqlx::query!(
            r#"SELECT media_files.identifier AS "file!",
                      media_items.content_hash AS "content_hash!: Vec<u8>",
                      media_items.rendering_version AS "rendering_version!"
               FROM media_files
               JOIN media_items ON media_items.identifier = media_files.media_item
               WHERE media_files.source_directory = ? AND media_files.missing = 0
                 AND NOT EXISTS (SELECT 1 FROM indexing_jobs
                                 WHERE indexing_jobs.file = media_files.identifier)"#,
            source
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| RenderedFile {
                file: row.file,
                content_hash: row.content_hash,
                rendering_version: row.rendering_version,
            })
            .collect())
    }

    /// The files an item is present in.
    pub async fn list_present_files_of(&self, item: &str) -> Result<Vec<i64>, StorageError> {
        Ok(sqlx::query_scalar!(
            r#"SELECT identifier AS "identifier!" FROM media_files
               WHERE media_item = ? AND missing = 0"#,
            item
        )
        .fetch_all(&self.pool)
        .await?)
    }

    /// Queues the images of these files to be generated again. A file that already has a job,
    /// failed or not, keeps it.
    pub async fn queue_renderings(&self, files: &[i64]) -> Result<(), StorageError> {
        let mut transaction = self.write().await?;
        sqlx::query!(
            "UPDATE indexing_state SET processed_count = 0 WHERE NOT EXISTS
             (SELECT 1 FROM indexing_jobs WHERE state IN ('pending', 'running'))"
        )
        .execute(&mut *transaction)
        .await?;
        for file in files {
            sqlx::query!(
                "INSERT OR IGNORE INTO indexing_jobs (file, priority, rendering)
                 SELECT identifier, modified_ns, 1 FROM media_files
                 WHERE identifier = ? AND missing = 0 AND media_item IS NOT NULL",
                file
            )
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    pub async fn find_rendering_target(
        &self,
        file: i64,
    ) -> Result<Option<RenderingTarget>, StorageError> {
        let row = sqlx::query!(
            r#"SELECT media_items.content_hash AS "content_hash!: Vec<u8>",
                      media_items.format AS "format!",
                      media_items.rendering_version AS "rendering_version!"
               FROM media_files
               JOIN media_items ON media_items.identifier = media_files.media_item
               WHERE media_files.identifier = ?"#,
            file
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| RenderingTarget {
            content_hash: row.content_hash,
            format: row.format,
            rendering_version: row.rendering_version,
        }))
    }

    /// Records what generating the images again told, and ends the job.
    pub async fn record_rendering(
        &self,
        job: &Job,
        content_hash: &[u8],
        rendering_version: u32,
        placeholder: &[u8],
        high_dynamic_range: bool,
    ) -> Result<(), StorageError> {
        let mut transaction = self.write().await?;
        sqlx::query!(
            "UPDATE media_items
             SET rendering_version = ?, placeholder = ?, high_dynamic_range = ?
             WHERE content_hash = ?",
            rendering_version,
            placeholder,
            high_dynamic_range,
            content_hash,
        )
        .execute(&mut *transaction)
        .await?;
        end_job(&mut transaction, job).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Ends a job that found nothing left to do.
    pub async fn complete_job(&self, job: &Job) -> Result<(), StorageError> {
        let mut transaction = self.write().await?;
        end_job(&mut transaction, job).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Drops a job that cannot be done now and will be queued again if still needed.
    pub async fn drop_job(&self, job: &Job) -> Result<(), StorageError> {
        sqlx::query!(
            "DELETE FROM indexing_jobs WHERE file = ? AND revision = ?",
            job.file,
            job.revision,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Gives the files of a source directory that failed for a technical reason new attempts.
    pub async fn retry_technical_failures(
        &self,
        source: SourceDirectoryIdentifier,
    ) -> Result<(), StorageError> {
        let source = source.to_string();
        let mut transaction = self.write().await?;
        sqlx::query!(
            "UPDATE indexing_state SET processed_count = 0 WHERE NOT EXISTS
             (SELECT 1 FROM indexing_jobs WHERE state IN ('pending', 'running'))"
        )
        .execute(&mut *transaction)
        .await?;
        sqlx::query!(
            "UPDATE indexing_jobs
             SET state = 'pending', attempts = 0, not_before = 0, failure = NULL
             WHERE state = 'failed' AND failure IN ('unreadable', 'timeout', 'internal')
               AND file IN (SELECT identifier FROM media_files WHERE source_directory = ?)",
            source
        )
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    pub async fn queue_status(&self) -> Result<QueueStatus, StorageError> {
        let row = sqlx::query!(
            r#"SELECT paused AS "paused!: bool", processed_count AS "processed!: i64",
                      (SELECT COUNT(*) FROM indexing_jobs
                       WHERE state IN ('pending', 'running')) AS "pending!: i64",
                      (SELECT COUNT(*) FROM indexing_jobs WHERE state = 'failed')
                          AS "failed!: i64"
               FROM indexing_state"#
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(QueueStatus {
            paused: row.paused,
            pending: row.pending.unsigned_abs(),
            processed: row.processed.unsigned_abs(),
            failed: row.failed.unsigned_abs(),
        })
    }

    pub async fn set_paused(&self, paused: bool) -> Result<(), StorageError> {
        sqlx::query!("UPDATE indexing_state SET paused = ?", paused)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// The source path, relative path and reason of the failed files.
    pub async fn list_failures(
        &self,
        limit: u32,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>, FailureReason)>, StorageError> {
        let rows = sqlx::query!(
            r#"SELECT source_directories.path AS "source_path!: Vec<u8>",
                      media_files.relative_path AS "relative_path!: Vec<u8>",
                      indexing_jobs.failure AS "failure!"
               FROM indexing_jobs
               JOIN media_files ON media_files.identifier = indexing_jobs.file
               JOIN source_directories
                 ON source_directories.identifier = media_files.source_directory
               WHERE indexing_jobs.state = 'failed'
               ORDER BY indexing_jobs.priority DESC
               LIMIT ?"#,
            limit
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                let reason = FailureReason::from_name(&row.failure)
                    .ok_or(StorageError::Corrupted("failure reason"))?;
                Ok((row.source_path, row.relative_path, reason))
            })
            .collect()
    }
}

/// Removes a finished job and counts it.
async fn end_job(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job: &Job,
) -> Result<(), StorageError> {
    let ended = sqlx::query!(
        "DELETE FROM indexing_jobs WHERE file = ? AND revision = ?",
        job.file,
        job.revision,
    )
    .execute(&mut **transaction)
    .await?;
    if ended.rows_affected() > 0 {
        sqlx::query!("UPDATE indexing_state SET processed_count = processed_count + 1")
            .execute(&mut **transaction)
            .await?;
    }
    Ok(())
}
