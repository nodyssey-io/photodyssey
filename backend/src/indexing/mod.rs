//! Scanning source directories and processing their files in the background.

mod format;
mod locks;
mod metadata;
mod process;
mod scan;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use tokio::sync::Notify;
use tokio::task::JoinSet;

pub use format::Format;
pub use process::original_path;
pub use scan::path_from_bytes;

use crate::configuration::LibrarySettings;
use crate::domain::{Clock, SourceDirectoryIdentifier};
use crate::imaging::{
    ExifTool, ImageSize, ImageStore, RENDERING_VERSION, Renderer, ToolError, Tools,
};
use crate::storage::{Database, MetadataValues, ScanChanges, SourceRecord, StorageError};
use locks::ContentLocks;

/// Changes are written by groups of this size, so that readers are never held back for long.
const WRITE_BATCH: usize = 500;
/// Items indexed before refs existed are given theirs by groups of this size.
const BACKFILL_BATCH: u32 = 200;
/// How long an idle worker sleeps if nothing wakes it.
const IDLE_WAIT: Duration = Duration::from_secs(1);
/// Added to the settling delay before looking again, so that the files have passed it.
const SETTLE_MARGIN: Duration = Duration::from_millis(500);
/// Full size images generated at once: they are asked for by someone who waits.
const FULL_IMAGES_AT_ONCE: usize = 2;

struct Inner {
    database: Database,
    settings: LibrarySettings,
    clock: Clock,
    store: ImageStore,
    renderer: Renderer,
    exiftool: ExifTool,
    locks: ContentLocks,
    full_images: tokio::sync::Semaphore,
    /// Source directories being scanned, and whether to scan them again afterwards.
    scanning: Mutex<HashMap<SourceDirectoryIdentifier, bool>>,
    scan_finished: Notify,
    settling: Mutex<HashMap<SourceDirectoryIdentifier, Settling>>,
    work: Notify,
    /// Whether items may have been left without any file.
    orphans_possible: AtomicBool,
    tasks: Mutex<JoinSet<()>>,
}

/// The files of a source directory that the last scan left for later.
#[derive(Debug, Default)]
struct Settling {
    files: u64,
    /// Whether a pass for them is already planned.
    planned: bool,
}

fn suspended(source: &SourceRecord) {
    if source.available {
        tracing::warn!(
            path = %path_from_bytes(&source.path).display(),
            "scan suspended: the directory is missing or unexpectedly empty"
        );
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone)]
pub struct Indexer {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Indexer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Indexer")
            .field("settings", &self.inner.settings)
            .finish_non_exhaustive()
    }
}

impl Indexer {
    #[must_use]
    pub fn new(database: Database, settings: LibrarySettings, clock: Clock) -> Self {
        let tools = Tools::new(settings.tools.clone());
        Self {
            inner: Arc::new(Inner {
                store: ImageStore::new(&settings.data_directory, settings.full_cache_limit_bytes),
                renderer: Renderer::new(tools.clone()),
                exiftool: ExifTool::new(tools),
                database,
                settings,
                clock,
                locks: ContentLocks::default(),
                full_images: tokio::sync::Semaphore::new(FULL_IMAGES_AT_ONCE),
                scanning: Mutex::default(),
                scan_finished: Notify::new(),
                settling: Mutex::default(),
                work: Notify::new(),
                orphans_possible: AtomicBool::new(true),
                tasks: Mutex::default(),
            }),
        }
    }

    #[must_use]
    pub fn store(&self) -> &ImageStore {
        &self.inner.store
    }

    /// Resumes the queue, starts the workers and scans every directory now, then regularly.
    pub async fn start(&self) -> Result<(), StorageError> {
        if let Err(error) = self.inner.store.remove_leftovers() {
            tracing::warn!(%error, "leftovers could not be removed");
        }
        self.inner.database.resume_jobs().await?;
        let indexer = self.clone();
        locked(&self.inner.tasks).spawn(async move {
            if let Err(error) = indexer.backfill_refs().await {
                tracing::error!(%error, "refs could not be made from stored metadata");
            }
        });
        for _ in 0..self.inner.settings.workers {
            let indexer = self.clone();
            locked(&self.inner.tasks).spawn(async move { indexer.work().await });
        }
        let indexer = self.clone();
        locked(&self.inner.tasks).spawn(async move {
            let mut interval = tokio::time::interval(indexer.inner.settings.scan_interval);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                interval.tick().await;
                match indexer.inner.database.list_source_directories().await {
                    Ok(sources) => {
                        for source in sources {
                            indexer.request_scan(source.identifier);
                        }
                    }
                    Err(error) => tracing::error!(%error, "the scheduled scan failed"),
                }
            }
        });
        Ok(())
    }

    /// Makes the refs of the items indexed before refs existed, from what was stored of
    /// their metadata. No original is read; a restart resumes where it stopped.
    pub async fn backfill_refs(&self) -> Result<(), StorageError> {
        let database = &self.inner.database;
        loop {
            let pending = database.pending_metadata(BACKFILL_BATCH).await?;
            if pending.is_empty() {
                return Ok(());
            }
            // Read before taking the write lock.
            let batch: Vec<(String, MetadataValues)> = pending
                .into_iter()
                .map(|item| {
                    let read = serde_json::from_str(&item.exiftool).unwrap_or_default();
                    let values = MetadataValues {
                        camera: item.camera,
                        lens: item.lens,
                        keywords: metadata::keywords(&read),
                    };
                    (item.item, values)
                })
                .collect();
            database
                .record_pending_metadata(&batch, (self.inner.clock)())
                .await?;
            tokio::task::yield_now().await;
        }
    }

    /// Stops every background task, which kills the tools they run.
    pub async fn shutdown(&self) {
        let mut tasks = std::mem::take(&mut *locked(&self.inner.tasks));
        tasks.shutdown().await;
    }

    async fn work(&self) {
        loop {
            match self.process_next().await {
                Ok(true) => {}
                Ok(false) => {
                    tokio::select! {
                        () = self.inner.work.notified() => {}
                        () = tokio::time::sleep(IDLE_WAIT) => {}
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "the indexing queue failed");
                    tokio::time::sleep(IDLE_WAIT).await;
                }
            }
        }
    }

    /// Processes one queued file, if there is one and the queue is not paused.
    pub async fn process_next(&self) -> Result<bool, StorageError> {
        let now = (self.inner.clock)();
        let Some(job) = self.inner.database.claim_job(now).await? else {
            self.collect_orphans_when_idle().await?;
            return Ok(false);
        };
        self.inner.orphans_possible.store(true, Ordering::SeqCst);
        self.process(&job).await;
        Ok(true)
    }

    /// Items left without a file are only removed once nothing is queued: until then, their
    /// content may still turn up under another name.
    async fn collect_orphans_when_idle(&self) -> Result<(), StorageError> {
        if !self.inner.orphans_possible.load(Ordering::SeqCst)
            || !locked(&self.inner.scanning).is_empty()
            || self.inner.database.queue_status().await?.pending > 0
        {
            return Ok(());
        }
        self.inner.orphans_possible.store(false, Ordering::SeqCst);
        self.collect_orphans().await
    }

    pub async fn collect_orphans(&self) -> Result<(), StorageError> {
        for hash in self.inner.database.collect_orphans().await? {
            let _guard = self.inner.locks.lock(&hash).await;
            self.remove_unused(&hash).await;
        }
        Ok(())
    }

    /// Wakes the workers, after the queue was resumed.
    pub fn wake(&self) {
        self.inner.work.notify_waiters();
    }

    #[must_use]
    pub fn is_scanning(&self, source: SourceDirectoryIdentifier) -> bool {
        locked(&self.inner.scanning).contains_key(&source)
    }

    #[must_use]
    pub fn is_scanning_any(&self) -> bool {
        !locked(&self.inner.scanning).is_empty()
    }

    /// Resolves once no scan is running.
    pub async fn scans_finished(&self) {
        loop {
            let finished = self.inner.scan_finished.notified();
            tokio::pin!(finished);
            finished.as_mut().enable();
            if !self.is_scanning_any() {
                return;
            }
            finished.await;
        }
    }

    /// Scans a source directory in the background. A request made during a scan of the same
    /// directory makes it start again once done.
    pub fn request_scan(&self, source: SourceDirectoryIdentifier) {
        {
            let mut scanning = locked(&self.inner.scanning);
            if let Some(again) = scanning.get_mut(&source) {
                *again = true;
                return;
            }
            scanning.insert(source, false);
        }
        let indexer = self.clone();
        let mut tasks = locked(&self.inner.tasks);
        while tasks.try_join_next().is_some() {}
        tasks.spawn(async move {
            loop {
                let settling = indexer.scan(source).await.unwrap_or_else(|error| {
                    tracing::error!(%error, "a scan failed");
                    0
                });
                // Before the scan is over, so that they are never counted nowhere.
                indexer.expect_settling(source, settling);
                let mut scanning = locked(&indexer.inner.scanning);
                match scanning.get_mut(&source) {
                    Some(again) if *again => *again = false,
                    _ => {
                        scanning.remove(&source);
                        break;
                    }
                }
            }
            indexer.inner.scan_finished.notify_waiters();
            indexer.wake();
        });
    }

    /// The number of files waiting to have finished being written.
    #[must_use]
    pub fn settling_files(&self) -> u64 {
        locked(&self.inner.settling)
            .values()
            .map(|settling| settling.files)
            .sum()
    }

    /// Stops counting the files of a source directory that was removed.
    pub fn forget_settling(&self, source: SourceDirectoryIdentifier) {
        locked(&self.inner.settling).remove(&source);
    }

    /// Records the files a scan left for later, and plans one pass for them soon rather
    /// than at the next scheduled scan.
    fn expect_settling(&self, source: SourceDirectoryIdentifier, files: usize) {
        let mut all = locked(&self.inner.settling);
        let settling = all.entry(source).or_default();
        settling.files = files as u64;
        if files == 0 || settling.planned {
            return;
        }
        settling.planned = true;
        drop(all);
        let indexer = self.clone();
        let delay = self.inner.settings.settle_delay + SETTLE_MARGIN;
        locked(&self.inner.tasks).spawn(async move {
            tokio::time::sleep(delay).await;
            if let Some(settling) = locked(&indexer.inner.settling).get_mut(&source) {
                settling.planned = false;
            }
            indexer.request_scan(source);
        });
    }

    /// Whether a stored source directory is still where it was and still allowed.
    fn is_usable(&self, path: &std::path::Path) -> bool {
        path.canonicalize().is_ok_and(|real| real == path)
            && self
                .inner
                .settings
                .source_roots
                .iter()
                .filter_map(|root| root.canonicalize().ok())
                .any(|root| path.starts_with(root))
    }

    /// Returns the number of files left for a later pass.
    async fn scan(&self, identifier: SourceDirectoryIdentifier) -> Result<usize, StorageError> {
        let database = &self.inner.database;
        let Some(source) = database.find_source_directory(identifier).await? else {
            return Ok(0);
        };
        let known = database.list_known_files(identifier).await?;
        let root: PathBuf = path_from_bytes(&source.path);
        let listing = if self.is_usable(&root) {
            tokio::task::spawn_blocking(move || scan::list(&root))
                .await
                .ok()
                .and_then(Result::ok)
        } else {
            None
        };
        let Some(listing) = listing.filter(|listing| {
            !scan::unexpectedly_empty(listing, &known)
                // Or nothing at all could be read.
                && (!listing.files.is_empty() || listing.unreadable.is_empty())
        }) else {
            suspended(&source);
            database
                .set_source_directory_state(identifier, false, None)
                .await?;
            return Ok(0);
        };
        let difference = scan::compare(
            listing,
            &known,
            SystemTime::now(),
            self.inner.settings.settle_delay,
        );
        let changes = difference.changes;
        for batch in changes.changed.chunks(WRITE_BATCH) {
            let changes = ScanChanges {
                changed: batch.to_vec(),
                ..ScanChanges::default()
            };
            database.apply_scan_changes(identifier, &changes).await?;
            self.wake();
        }
        for batch in changes.returned.chunks(WRITE_BATCH) {
            let changes = ScanChanges {
                returned: batch.to_vec(),
                ..ScanChanges::default()
            };
            database.apply_scan_changes(identifier, &changes).await?;
        }
        for batch in changes.missing.chunks(WRITE_BATCH) {
            let changes = ScanChanges {
                missing: batch.to_vec(),
                ..ScanChanges::default()
            };
            database.apply_scan_changes(identifier, &changes).await?;
        }
        database.forget_relocated_files().await?;
        self.queue_outdated_images(identifier).await?;
        database
            .set_source_directory_state(identifier, true, Some((self.inner.clock)()))
            .await?;
        self.inner.orphans_possible.store(true, Ordering::SeqCst);
        Ok(difference.unsettled)
    }

    /// Queues the items of a source directory whose images are outdated or gone.
    async fn queue_outdated_images(
        &self,
        source: SourceDirectoryIdentifier,
    ) -> Result<(), StorageError> {
        let files = self.inner.database.list_rendered_files(source).await?;
        let store = self.inner.store.clone();
        let outdated = tokio::task::spawn_blocking(move || {
            let mut seen = HashSet::new();
            files
                .into_iter()
                .filter(|file| {
                    seen.insert(file.content_hash.clone())
                        && (file.rendering_version < i64::from(RENDERING_VERSION)
                            || !store.has_import_images(&file.content_hash))
                })
                .map(|file| file.file)
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        for batch in outdated.chunks(WRITE_BATCH) {
            self.inner.database.queue_renderings(batch).await?;
            self.wake();
        }
        Ok(())
    }

    /// Queues the images of one item, which were found missing.
    pub async fn queue_missing_images(&self, item: &str) -> Result<(), StorageError> {
        let files = self.inner.database.list_present_files_of(item).await?;
        if !files.is_empty() {
            self.inner.database.queue_renderings(&files).await?;
            self.wake();
        }
        Ok(())
    }

    /// Generates the full size image of a content from one of its originals.
    pub async fn generate_full_image(
        &self,
        content_hash: &[u8],
        original: &std::path::Path,
        format: Format,
    ) -> Result<PathBuf, ToolError> {
        let store = &self.inner.store;
        let target = store.path(content_hash, ImageSize::Full);
        let _guard = self.inner.locks.lock(content_hash).await;
        if target.is_file() {
            store.touch(&target);
            return Ok(target);
        }
        let _permit = self.inner.full_images.acquire().await;
        // The file may have changed since it was indexed: never cache another picture under
        // this content.
        let hashed = original.to_path_buf();
        let content = tokio::task::spawn_blocking(move || process::read_content(&hashed)).await;
        let unchanged =
            content.is_ok_and(|content| content.is_ok_and(|content| content.hash == content_hash));
        if !unchanged {
            return Err(ToolError::Failed {
                tool: "storage",
                message: "the original changed since it was indexed".to_owned(),
            });
        }
        let broken = |error: std::io::Error| ToolError::Broken {
            tool: "storage",
            message: error.to_string(),
        };
        let workspace = store.workspace().map_err(broken)?;
        let link = workspace
            .link(original, &format!("input.{}", format.extension()))
            .map_err(broken)?;
        let (picture, _) = self.picture(&workspace, &link, format).await?;
        let full = self
            .inner
            .renderer
            .render(&workspace, &picture, ImageSize::Full)
            .await?;
        store
            .publish(&full, content_hash, ImageSize::Full)
            .map_err(broken)?;
        Ok(target)
    }
}
