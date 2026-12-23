//! The only module that sees the database.

mod accounts;
mod sessions;

use std::path::Path;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

pub use accounts::{NewAccount, PasswordCredential};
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

#[derive(Debug, Clone)]
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    /// Opens the database of a data directory, creating both if needed, and applies migrations.
    pub async fn open(data_directory: &Path) -> Result<Self, StorageError> {
        create_private_directory(data_directory)?;
        let options = SqliteConnectOptions::new()
            .filename(data_directory.join(DATABASE_FILE_NAME))
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new().connect_with(options).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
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
