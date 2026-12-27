//! The library: its source directories, its timeline and the files of its items.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;

use super::Annotations;
use crate::authentication::share::ShareSessions;
use crate::configuration::LibrarySettings;
use crate::domain::{
    Clock, DateFilter, DateRange, FailureReason, MediaDetail, MediaIdentifier, MediaSummary,
    MonthKey, SortOrder, SourceDirectoryIdentifier,
};
use crate::imaging::ImageSize;
use crate::indexing::{Format, Indexer, VideoState, original_path, path_from_bytes};
use crate::storage::{Database, DayCount, SourceRecord, StorageError, StoredFile, StoredItem};

const MAXIMUM_FAILURES: u32 = 200;

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("not found")]
    NotFound,
    #[error("the path is outside the allowed directories")]
    PathNotAllowed,
    #[error("the directory does not exist")]
    DirectoryNotFound,
    #[error("the directory overlaps a source directory")]
    Overlaps,
    #[error("the image is not available")]
    ImageNotAvailable,
    #[error("the original file is missing")]
    OriginalMissing,
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("a file operation failed: {0}")]
    Io(#[from] std::io::Error),
}

pub struct DirectoryEntry {
    pub name: String,
    pub path: String,
}

pub struct DirectoryListing {
    pub path: Option<String>,
    pub parent: Option<String>,
    pub directories: Vec<DirectoryEntry>,
}

pub struct SourceDirectory {
    pub identifier: SourceDirectoryIdentifier,
    pub path: String,
    pub item_count: u64,
    /// Items that would be lost with it and have a caption or a ref attached by hand.
    pub annotated_item_count: u64,
    pub available: bool,
    pub scanning: bool,
    pub last_scanned_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexingState {
    Idle,
    Scanning,
    Processing,
    Paused,
}

pub struct IndexingStatus {
    pub state: IndexingState,
    pub pending: u64,
    pub processed: u64,
    pub failed: u64,
}

pub struct Failure {
    pub path: String,
    pub reason: FailureReason,
}

pub struct DateTree {
    pub undated: u64,
    /// Newest first.
    pub days: Vec<DayCount>,
}

pub struct MonthCount {
    pub month: MonthKey,
    pub count: u64,
    /// Days that have items, in the order of the timeline; none for undated items.
    pub days: Vec<DayCount>,
}

pub struct Timeline {
    pub months: Vec<MonthCount>,
}

impl Timeline {
    /// Adds a day, or the undated items, after what is older or newer in the order days are
    /// counted in: newest first, undated last.
    pub(crate) fn add(&mut self, day: Option<String>, count: u64) -> Result<(), StorageError> {
        let month = match &day {
            Some(day) => month_of(day).ok_or(StorageError::Corrupted("capture day"))?,
            None => MonthKey::Undated,
        };
        if self.months.last().is_none_or(|last| last.month != month) {
            self.months.push(MonthCount {
                month,
                count: 0,
                days: Vec::new(),
            });
        }
        if let Some(last) = self.months.last_mut() {
            last.count += count;
            last.days.extend(day.map(|day| DayCount { day, count }));
        }
        Ok(())
    }

    /// Puts a timeline counted newest first in the order asked for. Undated items stay last.
    #[must_use]
    pub fn in_order(mut self, order: SortOrder) -> Self {
        if order == SortOrder::Ascending {
            let dated = self
                .months
                .iter()
                .take_while(|month| month.month != MonthKey::Undated)
                .count();
            self.months[..dated].reverse();
            for month in &mut self.months {
                month.days.reverse();
            }
        }
        self
    }
}

pub struct MediaPlace {
    pub path: String,
    pub size_bytes: u64,
    pub missing: bool,
}

pub struct ImageFile {
    pub path: PathBuf,
    /// Whether this is the image asked for, or a smaller one that stands in for it for now.
    pub lasting: bool,
}

pub struct OriginalFile {
    pub path: PathBuf,
    pub name: Vec<u8>,
    pub media_type: &'static str,
}

#[derive(Debug, Clone)]
pub struct Library {
    pub(super) database: Database,
    indexer: Indexer,
    settings: Arc<LibrarySettings>,
    clock: PrintableClock,
    /// Held while the set of source directories changes, to keep them apart.
    changing_sources: Arc<tokio::sync::Mutex<()>>,
}

#[derive(Clone)]
struct PrintableClock(Clock);

impl std::fmt::Debug for PrintableClock {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Clock")
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn full_path(file: &StoredFile) -> PathBuf {
    path_from_bytes(&file.source_path).join(path_from_bytes(&file.relative_path))
}

fn month_of(day: &str) -> Option<MonthKey> {
    MonthKey::parse(day.get(..7)?)
}

impl Library {
    #[must_use]
    pub fn new(database: Database, settings: LibrarySettings, clock: Clock) -> Self {
        Self {
            indexer: Indexer::new(database.clone(), settings.clone(), Arc::clone(&clock)),
            database,
            settings: Arc::new(settings),
            clock: PrintableClock(clock),
            changing_sources: Arc::default(),
        }
    }

    #[must_use]
    pub fn indexer(&self) -> &Indexer {
        &self.indexer
    }

    /// Starts the background work.
    pub async fn start(&self) -> Result<(), LibraryError> {
        let annotations = Annotations::new(self.database.clone(), Arc::clone(&self.clock.0));
        if let Err(error) = annotations.forget_old_operations().await {
            tracing::warn!(%error, "old operations could not be forgotten");
        }
        let shares = ShareSessions::new(self.database.clone(), Arc::clone(&self.clock.0));
        if let Err(error) = shares.forget_expired().await {
            tracing::warn!(%error, "expired guest sessions could not be removed");
        }
        Ok(self.indexer.start().await?)
    }

    pub async fn shutdown(&self) {
        self.indexer.shutdown().await;
    }

    fn roots(&self) -> Vec<PathBuf> {
        self.settings
            .source_roots
            .iter()
            .filter_map(|root| root.canonicalize().ok())
            .filter(|root| root.is_dir())
            .collect()
    }

    /// The real path of a directory inside the allowed roots. What is outside them is
    /// refused the same way whether it exists or not.
    fn allowed_directory(&self, path: &str) -> Result<PathBuf, LibraryError> {
        let path = Path::new(path);
        if !path.is_absolute() {
            return Err(LibraryError::PathNotAllowed);
        }
        let roots = self.roots();
        let inside = |path: &Path| roots.iter().any(|root| path.starts_with(root));
        match path.canonicalize() {
            Ok(real) if !inside(&real) => Err(LibraryError::PathNotAllowed),
            Ok(real) if real.is_dir() => Ok(real),
            Ok(_) => Err(LibraryError::DirectoryNotFound),
            Err(_) => {
                let plain = !path.components().any(|part| part == Component::ParentDir);
                let written_inside = inside(path)
                    || self
                        .settings
                        .source_roots
                        .iter()
                        .any(|root| path.starts_with(root));
                Err(if plain && written_inside {
                    LibraryError::DirectoryNotFound
                } else {
                    LibraryError::PathNotAllowed
                })
            }
        }
    }

    /// The directories under `path`, or the allowed roots. Names that are not valid text
    /// cannot be sent to the interface and are left out.
    pub async fn list_directory_entries(
        &self,
        path: Option<&str>,
    ) -> Result<DirectoryListing, LibraryError> {
        let entry = |path: &Path| {
            let path_text = path.to_str()?.to_owned();
            let name = path
                .file_name()
                .and_then(std::ffi::OsStr::to_str)
                .map_or_else(|| path_text.clone(), str::to_owned);
            Some(DirectoryEntry {
                name,
                path: path_text,
            })
        };
        let Some(path) = path else {
            return Ok(DirectoryListing {
                path: None,
                parent: None,
                directories: self.roots().iter().filter_map(|root| entry(root)).collect(),
            });
        };
        let directory = self.allowed_directory(path)?;
        let parent = (!self.roots().contains(&directory))
            .then(|| directory.parent().map(text))
            .flatten();
        let listed = directory.clone();
        let mut directories = tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            for child in std::fs::read_dir(listed)? {
                let child = child?;
                // The type of the entry itself: a symbolic link is not a directory.
                let hidden = child.file_name().as_encoded_bytes().starts_with(b".");
                if !hidden && child.file_type().is_ok_and(|kind| kind.is_dir()) {
                    found.extend(entry(&child.path()));
                }
            }
            Ok::<_, std::io::Error>(found)
        })
        .await
        .map_err(std::io::Error::other)??;
        directories.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.name.clone()));
        Ok(DirectoryListing {
            path: Some(text(&directory)),
            parent,
            directories,
        })
    }

    fn view(&self, record: &SourceRecord) -> SourceDirectory {
        SourceDirectory {
            identifier: record.identifier,
            path: text(&path_from_bytes(&record.path)),
            item_count: record.item_count,
            annotated_item_count: record.annotated_item_count,
            available: record.available,
            scanning: self.indexer.is_scanning(record.identifier),
            last_scanned_at: record.last_scanned_at,
        }
    }

    pub async fn source_directories(&self) -> Result<Vec<SourceDirectory>, LibraryError> {
        Ok(self
            .database
            .list_source_directories()
            .await?
            .into_iter()
            .map(|record| self.view(&record))
            .collect())
    }

    /// Adds a source directory and starts scanning it.
    pub async fn add_source_directory(&self, path: &str) -> Result<SourceDirectory, LibraryError> {
        let directory = self.allowed_directory(path)?;
        // Generated images must never be written among originals, nor indexed.
        let data_directory = self.settings.data_directory.canonicalize()?;
        if directory.starts_with(&data_directory) || data_directory.starts_with(&directory) {
            return Err(LibraryError::PathNotAllowed);
        }
        let _guard = self.changing_sources.lock().await;
        let overlaps = self
            .database
            .list_source_directories()
            .await?
            .iter()
            .map(|source| path_from_bytes(&source.path))
            .any(|other| directory.starts_with(&other) || other.starts_with(&directory));
        if overlaps {
            return Err(LibraryError::Overlaps);
        }
        let identifier = SourceDirectoryIdentifier::random();
        self.database
            .insert_source_directory(
                identifier,
                directory.as_os_str().as_encoded_bytes(),
                (self.clock.0)(),
            )
            .await?;
        self.indexer.request_scan(identifier);
        Ok(SourceDirectory {
            identifier,
            path: text(&directory),
            item_count: 0,
            annotated_item_count: 0,
            available: true,
            scanning: true,
            last_scanned_at: None,
        })
    }

    pub async fn remove_source_directory(
        &self,
        identifier: SourceDirectoryIdentifier,
    ) -> Result<(), LibraryError> {
        let _guard = self.changing_sources.lock().await;
        if !self.database.delete_source_directory(identifier).await? {
            return Err(LibraryError::NotFound);
        }
        self.indexer.forget_settling(identifier);
        self.indexer.collect_orphans().await?;
        Ok(())
    }

    pub async fn scan_source_directory(
        &self,
        identifier: SourceDirectoryIdentifier,
    ) -> Result<(), LibraryError> {
        self.database
            .find_source_directory(identifier)
            .await?
            .ok_or(LibraryError::NotFound)?;
        // Asked for by someone: files that ran out of attempts get new ones.
        self.database.retry_technical_failures(identifier).await?;
        self.indexer.request_scan(identifier);
        self.indexer.wake();
        Ok(())
    }

    pub async fn indexing_status(&self) -> Result<IndexingStatus, LibraryError> {
        // Read before the queue: a scan that ends in between has filled it already.
        let scanning = self.indexer.is_scanning_any();
        let settling = self.indexer.settling_files();
        let queue = self.database.queue_status().await?;
        let pending = queue.pending + settling;
        let state = if queue.paused {
            IndexingState::Paused
        } else if scanning {
            IndexingState::Scanning
        } else if pending > 0 {
            IndexingState::Processing
        } else {
            IndexingState::Idle
        };
        Ok(IndexingStatus {
            state,
            pending,
            processed: queue.processed,
            failed: queue.failed,
        })
    }

    pub async fn set_indexing_paused(&self, paused: bool) -> Result<(), LibraryError> {
        self.database.set_paused(paused).await?;
        if !paused {
            self.indexer.wake();
        }
        Ok(())
    }

    pub async fn indexing_failures(&self) -> Result<Vec<Failure>, LibraryError> {
        Ok(self
            .database
            .list_failures(MAXIMUM_FAILURES)
            .await?
            .into_iter()
            .map(|(source, relative, reason)| Failure {
                path: text(&path_from_bytes(&source).join(path_from_bytes(&relative))),
                reason,
            })
            .collect())
    }

    pub async fn date_tree(&self) -> Result<DateTree, LibraryError> {
        Ok(DateTree {
            undated: self.database.count_undated().await?,
            days: self.database.count_days(&DateRange::everything()).await?,
        })
    }

    pub async fn timeline(&self, filter: &DateFilter) -> Result<Timeline, LibraryError> {
        let mut timeline = Timeline { months: Vec::new() };
        if let Some(range) = filter.range() {
            for day in self.database.count_days(&range).await? {
                timeline.add(Some(day.day), day.count)?;
            }
        }
        if filter.includes_undated() {
            let count = self.database.count_undated().await?;
            if count > 0 {
                timeline.add(None, count)?;
            }
        }
        Ok(timeline)
    }

    pub async fn timeline_month(
        &self,
        month: MonthKey,
        filter: &DateFilter,
        order: SortOrder,
    ) -> Result<Vec<MediaSummary>, LibraryError> {
        Ok(match month.range() {
            None if filter.includes_undated() => self.database.list_undated().await?,
            Some(month) => match filter.range() {
                Some(range) => {
                    let range = month.intersection(&range);
                    if range.lower < range.upper {
                        self.database.list_captured(&range, order).await?
                    } else {
                        Vec::new()
                    }
                }
                None => Vec::new(),
            },
            None => Vec::new(),
        })
    }

    pub async fn media_item(
        &self,
        identifier: MediaIdentifier,
    ) -> Result<(MediaDetail, Vec<MediaPlace>), LibraryError> {
        let detail = self
            .database
            .find_media_detail(identifier)
            .await?
            .ok_or(LibraryError::NotFound)?;
        let places = self
            .database
            .list_item_files(&identifier.to_string())
            .await?
            .iter()
            .map(|file| MediaPlace {
                path: text(&full_path(file)),
                size_bytes: file.size.unsigned_abs(),
                missing: file.missing,
            })
            .collect();
        Ok((detail, places))
    }

    async fn stored_item(&self, identifier: MediaIdentifier) -> Result<StoredItem, LibraryError> {
        self.database
            .find_stored_item(identifier)
            .await?
            .ok_or(LibraryError::NotFound)
    }

    /// The first original of an item that can be read.
    async fn readable_original(
        &self,
        identifier: MediaIdentifier,
    ) -> Result<Option<(PathBuf, StoredFile)>, LibraryError> {
        let files = self
            .database
            .list_item_files(&identifier.to_string())
            .await?;
        Ok(files.into_iter().find_map(|file| {
            let path = original_path(&file.source_path, &file.relative_path).ok()?;
            // A file that changed since it was indexed no longer is this item.
            let same_size = path
                .metadata()
                .is_ok_and(|metadata| metadata.len() == file.size.unsigned_abs());
            same_size.then_some((path, file))
        }))
    }

    /// The file of an image. One that should exist and does not is queued to be generated.
    pub async fn image(
        &self,
        identifier: MediaIdentifier,
        size: ImageSize,
    ) -> Result<ImageFile, LibraryError> {
        let result = self.existing_image(identifier, size).await;
        // A full size image is only made on demand: its absence says nothing.
        if size != ImageSize::Full && matches!(result, Err(LibraryError::ImageNotAvailable)) {
            self.indexer
                .queue_missing_images(&identifier.to_string())
                .await?;
        }
        result
    }

    async fn existing_image(
        &self,
        identifier: MediaIdentifier,
        size: ImageSize,
    ) -> Result<ImageFile, LibraryError> {
        let item = self.stored_item(identifier).await?;
        let store = self.indexer.store();
        let imported = |size, lasting| {
            let path = store.path(&item.content_hash, size);
            path.is_file()
                .then_some(ImageFile { path, lasting })
                .ok_or(LibraryError::ImageNotAvailable)
        };
        if size != ImageSize::Full {
            return imported(size, true);
        }
        // A small original has nothing larger than its preview.
        if item.width.max(item.height) <= ImageSize::Preview.pixels() {
            return imported(ImageSize::Preview, true);
        }
        let cached = store.path(&item.content_hash, ImageSize::Full);
        if cached.is_file() {
            store.touch(&cached);
            return Ok(ImageFile {
                path: cached,
                lasting: true,
            });
        }
        let format =
            Format::from_name(&item.format).ok_or(StorageError::Corrupted("media format"))?;
        let Some((original, _)) = self.readable_original(identifier).await? else {
            return imported(ImageSize::Preview, false);
        };
        match self
            .indexer
            .generate_full_image(&item.content_hash, &original, format)
            .await
        {
            Ok(path) => Ok(ImageFile {
                path,
                lasting: true,
            }),
            Err(error) => {
                tracing::warn!(%error, "a full size image could not be generated");
                imported(ImageSize::Preview, false)
            }
        }
    }

    async fn stored_video(
        &self,
        identifier: MediaIdentifier,
    ) -> Result<(StoredItem, Format), LibraryError> {
        let item = self.stored_item(identifier).await?;
        let format =
            Format::from_name(&item.format).ok_or(StorageError::Corrupted("media format"))?;
        if format.is_video() {
            Ok((item, format))
        } else {
            Err(LibraryError::NotFound)
        }
    }

    /// Whether a video can be played, which starts its conversion if it cannot yet.
    pub async fn video_state(
        &self,
        identifier: MediaIdentifier,
    ) -> Result<VideoState, LibraryError> {
        let (item, format) = self.stored_video(identifier).await?;
        let store = self.indexer.store();
        let cached = store.video_path(&item.content_hash);
        if cached.is_file() {
            store.touch(&cached);
            return Ok(VideoState::Ready);
        }
        let Some((original, _)) = self.readable_original(identifier).await? else {
            return Ok(VideoState::Failed);
        };
        Ok(self
            .indexer
            .prepare_video(&item.content_hash, original, format))
    }

    /// The converted video, once it is ready.
    pub async fn video(&self, identifier: MediaIdentifier) -> Result<PathBuf, LibraryError> {
        let (item, _) = self.stored_video(identifier).await?;
        let store = self.indexer.store();
        let path = store.video_path(&item.content_hash);
        if !path.is_file() {
            return Err(LibraryError::NotFound);
        }
        store.touch(&path);
        Ok(path)
    }

    pub async fn original(
        &self,
        identifier: MediaIdentifier,
    ) -> Result<OriginalFile, LibraryError> {
        let item = self.stored_item(identifier).await?;
        let (path, file) = self
            .readable_original(identifier)
            .await?
            .ok_or(LibraryError::OriginalMissing)?;
        let relative = path_from_bytes(&file.relative_path);
        Ok(OriginalFile {
            path,
            name: relative
                .file_name()
                .map_or_default(|name| name.as_encoded_bytes().to_vec()),
            media_type: Format::media_type(&item.format),
        })
    }
}
