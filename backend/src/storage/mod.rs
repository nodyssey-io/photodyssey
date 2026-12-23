//! The only module that sees the database.

mod accounts;
pub(crate) mod annotations;
pub(crate) mod guest;
mod library;
mod media;
mod metadata;
mod queue;
pub(crate) mod refs;
pub(crate) mod selection;
mod sessions;
pub(crate) mod sharing;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::domain::Catalog;
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

pub use accounts::{NewAccount, PasswordCredential};
pub use annotations::{ItemAnnotations, Origin, SelectionRefCount};
pub use library::{FoundFile, KnownFile, ScanChanges, SourceRecord, StoredFile};
pub use media::{DayCount, NewItem, StoredItem};
pub use metadata::{MetadataValues, PendingMetadata};
pub use queue::{Job, QueueStatus, RenderedFile, RenderingTarget};
pub use refs::{Mention, NewRefTypeRecord, StoredRef, TextOwner};
pub use selection::{MediaFilter, Selection};
pub use sessions::StoredSession;

const DATABASE_FILE_NAME: &str = "photodyssey.sqlite3";

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
    #[error("the database could not be migrated: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("the data directory could not be created: {0}")]
    DataDirectory(#[from] std::io::Error),
    #[error("this username is already taken")]
    UsernameTaken,
    #[error("the database holds an invalid {0}")]
    Corrupted(&'static str),
}

/// A catalog and the generation it was read at.
type KeptCatalog = (i64, Arc<Catalog>);

#[derive(Debug, Clone)]
pub struct Database {
    pool: SqlitePool,
    /// The catalog of refs as it was last read, and the generation it had.
    catalog: Arc<Mutex<Option<KeptCatalog>>>,
}

/// A transaction that holds the write lock.
pub type Transaction = sqlx::Transaction<'static, sqlx::Sqlite>;

impl Database {
    /// Opens the database of a data directory, creating both if needed, and applies migrations.
    pub async fn open(data_directory: &Path) -> Result<Self, StorageError> {
        create_private_directory(data_directory)?;
        let options = SqliteConnectOptions::new()
            .filename(data_directory.join(DATABASE_FILE_NAME))
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            // Safe with a write-ahead log: a power cut loses the last transactions, no more.
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_secs(30))
            .foreign_keys(true)
            // The attachments of a large library do not fit in the default cache.
            .pragma("cache_size", "-65536")
            .pragma("mmap_size", "536870912")
            .pragma("temp_store", "MEMORY");
        let pool = SqlitePoolOptions::new().connect_with(options).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self {
            pool,
            catalog: Arc::default(),
        })
    }

    /// A transaction that takes the write lock at once: a transaction that reads first and
    /// writes later would fail when another one wrote in between.
    pub(crate) async fn write(&self) -> Result<Transaction, StorageError> {
        Ok(self.pool.begin_with("BEGIN IMMEDIATE").await?)
    }

    /// A transaction that only reads: it sees the library at one instant.
    pub(crate) async fn read(&self) -> Result<Transaction, StorageError> {
        Ok(self.pool.begin().await?)
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

fn create_private_directory(path: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}
