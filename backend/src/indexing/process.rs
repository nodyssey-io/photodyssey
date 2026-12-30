//! What a worker does with one queued file.

use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

use super::format::{self, Format};
use super::scan::{file_name, modified_nanoseconds, path_from_bytes};
use super::{Indexer, metadata};
use crate::domain::{FailureReason, MediaKind};
use crate::imaging::{ImageSize, Picture, RENDERING_VERSION, ToolError, VideoFacts, Workspace};
use crate::storage::{Job, NewItem, StorageError};

/// Why a job did not complete.
#[derive(Debug)]
enum Setback {
    Failed(FailureReason, String),
    /// The file changed or its disk left: the next scan will look again.
    Later,
}

impl From<StorageError> for Setback {
    fn from(error: StorageError) -> Self {
        Self::Failed(FailureReason::Internal, error.to_string())
    }
}

impl From<ToolError> for Setback {
    fn from(error: ToolError) -> Self {
        let reason = match error {
            ToolError::Failed { .. } => FailureReason::Damaged,
            ToolError::Timeout(_) => FailureReason::Timeout,
            ToolError::Broken { .. } => FailureReason::Internal,
        };
        Self::Failed(reason, error.to_string())
    }
}

fn internal(error: &io::Error) -> Setback {
    Setback::Failed(FailureReason::Internal, error.to_string())
}

/// A file of a source directory, checked before being opened: nothing on the way to it may
/// be a symbolic link.
pub fn original_path(source_path: &[u8], relative_path: &[u8]) -> io::Result<PathBuf> {
    let path = path_from_bytes(source_path).join(path_from_bytes(relative_path));
    if path.canonicalize()? != path || !path.metadata()?.is_file() {
        return Err(io::ErrorKind::NotFound.into());
    }
    Ok(path)
}

struct Rendered {
    picture: Picture,
    facts: Option<VideoFacts>,
    placeholder: Vec<u8>,
}

pub(super) struct Content {
    pub(super) hash: Vec<u8>,
    format: Option<Format>,
}

/// Hashes a file, opened read-only.
pub(super) fn read_content(path: &Path) -> io::Result<Content> {
    let mut file = File::open(path)?;
    let mut start = Vec::with_capacity(format::SIGNATURE_BYTES);
    (&mut file)
        .take(format::SIGNATURE_BYTES as u64)
        .read_to_end(&mut start)?;
    file.seek(SeekFrom::Start(0))?;
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(&mut file)?;
    Ok(Content {
        hash: hasher.finalize().as_bytes().to_vec(),
        format: Format::recognise(&start),
    })
}

/// The file may have changed since it was indexed: another picture must never be cached under
/// this content.
pub(super) async fn require_unchanged(
    original: &Path,
    content_hash: &[u8],
) -> Result<(), ToolError> {
    let hashed = original.to_path_buf();
    let content = tokio::task::spawn_blocking(move || read_content(&hashed)).await;
    if content.is_ok_and(|content| content.is_ok_and(|content| content.hash == content_hash)) {
        return Ok(());
    }
    Err(ToolError::Failed {
        tool: "storage",
        message: "the original changed since it was indexed".to_owned(),
    })
}

/// Offset of the clip appended to a motion photo, if one really is there.
fn motion_clip(path: &Path, size: u64, length: u64) -> Option<(u64, u64)> {
    let offset = size.checked_sub(length)?;
    let mut file = File::open(path).ok()?;
    file.seek(SeekFrom::Start(offset + 4)).ok()?;
    let mut kind = [0; 4];
    file.read_exact(&mut kind).ok()?;
    (offset > 0 && &kind == b"ftyp").then_some((offset, length))
}

fn unchanged(path: &Path, job: &Job) -> bool {
    path.metadata().is_ok_and(|metadata| {
        i64::try_from(metadata.len()).is_ok_and(|size| size == job.size)
            && metadata
                .modified()
                .is_ok_and(|modified| modified_nanoseconds(modified) == job.modified_ns)
    })
}

impl Indexer {
    /// Processes a claimed job and records its outcome.
    pub(super) async fn process(&self, job: &Job) {
        let outcome = if job.rendering {
            self.render_again(job).await
        } else {
            self.index_file(job).await
        };
        let setback = match outcome {
            Ok(()) => return,
            Err(setback) => setback,
        };
        let result = match setback {
            Setback::Later => self.inner.database.postpone_to_next_scan(job).await,
            Setback::Failed(reason, message) => {
                tracing::warn!(
                    reason = reason.name(),
                    message,
                    "a file could not be indexed"
                );
                let retry = reason.is_technical()
                    && job.attempts + 1 < self.inner.settings.maximum_attempts;
                let retry_at = retry.then(|| {
                    let delay = self.inner.settings.retry_delay.as_secs();
                    let delay = i64::try_from(delay).unwrap_or(i64::MAX);
                    (self.inner.clock)()
                        .saturating_add(jiff::SignedDuration::from_secs(
                            delay.saturating_mul(job.attempts + 1),
                        ))
                        .unwrap_or_else(|_| (self.inner.clock)())
                });
                self.inner.database.fail_job(job, reason, retry_at).await
            }
        };
        if let Err(error) = result {
            tracing::error!(%error, "an indexing result could not be recorded");
        }
    }

    async fn index_file(&self, job: &Job) -> Result<(), Setback> {
        let root = path_from_bytes(&job.source_path);
        // An unmounted disk must not use up the attempts of its files.
        let unreachable = |error: &io::Error| {
            error.kind() == io::ErrorKind::NotFound
                || std::fs::read_dir(&root).map_or(true, |mut entries| entries.next().is_none())
        };
        let unreadable = |error: io::Error| {
            if unreachable(&error) {
                Setback::Later
            } else {
                Setback::Failed(FailureReason::Unreadable, error.to_string())
            }
        };
        let path = original_path(&job.source_path, &job.relative_path).map_err(&unreadable)?;
        if !unchanged(&path, job) {
            return Err(Setback::Later);
        }
        let hashed = path.clone();
        let content = tokio::task::spawn_blocking(move || read_content(&hashed))
            .await
            .map_err(|error| internal(&io::Error::other(error)))?
            .map_err(&unreadable)?;

        // Two files with the same content must not be rendered at the same time.
        let _guard = self.inner.locks.lock(&content.hash).await;
        let database = &self.inner.database;
        if self.inner.store.has_import_images(&content.hash)
            && database
                .attach_to_known_content(job, &content.hash, (self.inner.clock)())
                .await?
        {
            return Ok(());
        }
        let format = content.format.ok_or_else(|| {
            Setback::Failed(FailureReason::Unsupported, "unknown content".to_owned())
        })?;
        let item = match self.extract(job, &path, &content.hash, format).await {
            Ok(item) => item,
            Err(setback) => {
                self.remove_unused(&content.hash).await;
                return Err(setback);
            }
        };
        if !unchanged(&path, job) {
            self.remove_unused(&content.hash).await;
            return Err(Setback::Later);
        }
        let replaced = database
            .record_content(job, &content.hash, &item, (self.inner.clock)())
            .await?;
        self.remove_unused(&content.hash).await;
        if let Some(replaced) = replaced {
            self.remove_unused(&replaced).await;
        }
        Ok(())
    }

    /// Generates the images of an item again, without reading its metadata. The file is
    /// trusted to hold the same content while its size and date are those indexed, as
    /// scanning does. A missing original leaves the images that exist.
    async fn render_again(&self, job: &Job) -> Result<(), Setback> {
        let database = &self.inner.database;
        let Some(found) = database.find_rendering_target(job.file).await? else {
            return Ok(database.drop_job(job).await?);
        };
        let _guard = self.inner.locks.lock(&found.content_hash).await;
        // Another file of the same item may just have done it.
        let Some(target) = database.find_rendering_target(job.file).await? else {
            return Ok(database.drop_job(job).await?);
        };
        let store = &self.inner.store;
        if target.rendering_version >= i64::from(RENDERING_VERSION)
            && store.has_import_images(&target.content_hash)
        {
            return Ok(database.complete_job(job).await?);
        }
        let original = original_path(&job.source_path, &job.relative_path)
            .ok()
            .filter(|path| unchanged(path, job));
        let Some(path) = original else {
            return Ok(database.drop_job(job).await?);
        };
        let format = Format::from_name(&target.format)
            .ok_or_else(|| Setback::Failed(FailureReason::Internal, "unknown format".to_owned()))?;
        let workspace = store.workspace().map_err(|error| internal(&error))?;
        let link = workspace
            .link(&path, &format!("input.{}", format.extension()))
            .map_err(|error| internal(&error))?;
        let rendered = self
            .import_images(&workspace, &link, format, &target.content_hash)
            .await?;
        database
            .record_rendering(
                job,
                &target.content_hash,
                RENDERING_VERSION,
                &rendered.placeholder,
                rendered.picture.high_dynamic_range(),
            )
            .await?;
        Ok(())
    }

    /// Generates and publishes the images made at import. A full size image made before is
    /// removed, to be made again on demand.
    async fn import_images(
        &self,
        workspace: &Workspace,
        link: &Path,
        format: Format,
        content_hash: &[u8],
    ) -> Result<Rendered, Setback> {
        let store = &self.inner.store;
        let (picture, facts) = self.picture(workspace, link, format).await?;
        let renderer = &self.inner.renderer;
        let preview = renderer
            .render(workspace, &picture, ImageSize::Preview)
            .await?;
        let thumbnail = renderer.thumbnail(workspace, &preview).await?;
        let placeholder = renderer.placeholder(workspace, &thumbnail).await?;
        store
            .publish(&preview, content_hash, ImageSize::Preview)
            .and_then(|()| store.publish(&thumbnail, content_hash, ImageSize::Thumbnail))
            .map_err(|error| internal(&error))?;
        store.remove_full(content_hash);
        Ok(Rendered {
            picture,
            facts,
            placeholder,
        })
    }

    /// Removes the images of a content that no item has.
    pub(super) async fn remove_unused(&self, content_hash: &[u8]) {
        if matches!(
            self.inner.database.has_content(content_hash).await,
            Ok(false)
        ) {
            self.inner.store.remove(content_hash);
        }
    }

    /// Reads the metadata of a file and generates its images.
    async fn extract(
        &self,
        job: &Job,
        path: &Path,
        content_hash: &[u8],
        format: Format,
    ) -> Result<NewItem, Setback> {
        let store = &self.inner.store;
        let workspace = store.workspace().map_err(|error| internal(&error))?;
        let link = workspace
            .link(path, &format!("input.{}", format.extension()))
            .map_err(|error| internal(&error))?;
        let mut read = self.inner.exiftool.read(&link).await?;
        if let Some(entries) = read.as_object_mut() {
            entries.remove("SourceFile");
        }

        let Rendered {
            picture,
            facts,
            placeholder,
        } = self
            .import_images(&workspace, &link, format, content_hash)
            .await?;

        let name = file_name(&path_from_bytes(&job.relative_path));
        let size = job.size.unsigned_abs();
        let motion = (format == Format::Jpeg)
            .then(|| metadata::appended_video_length(&read))
            .flatten()
            .and_then(|length| motion_clip(path, size, length));
        Ok(NewItem {
            kind: if format.is_video() {
                MediaKind::Video
            } else {
                MediaKind::Photo
            },
            format: format.name(),
            width: facts.as_ref().map_or(picture.width, |facts| facts.width),
            height: facts.as_ref().map_or(picture.height, |facts| facts.height),
            duration_seconds: facts.as_ref().and_then(|facts| facts.duration_seconds),
            captured: metadata::capture_date(&read, format.is_video(), &name),
            high_dynamic_range: picture.high_dynamic_range(),
            motion,
            exposure: metadata::exposure(&read),
            placeholder: Some(placeholder),
            rendering_version: RENDERING_VERSION,
            keywords: metadata::keywords(&read),
            rating: metadata::rating(&read),
            metadata: read.to_string(),
        })
    }

    /// The still image of a file: itself, or the poster of a video.
    pub(crate) async fn picture(
        &self,
        workspace: &Workspace,
        link: &Path,
        format: Format,
    ) -> Result<(Picture, Option<VideoFacts>), ToolError> {
        let renderer = &self.inner.renderer;
        if format.is_video() {
            let facts = renderer.probe_video(workspace, link).await?;
            let picture = renderer.poster(workspace, link, &facts).await?;
            Ok((picture, Some(facts)))
        } else {
            Ok((renderer.open(workspace, link.to_path_buf()).await?, None))
        }
    }
}
