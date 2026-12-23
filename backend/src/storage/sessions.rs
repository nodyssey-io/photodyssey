use jiff::Timestamp;

use super::{Database, StorageError};
use crate::domain::AccountIdentifier;

pub struct StoredSession {
    pub account: AccountIdentifier,
    pub expires_at: Timestamp,
}

impl Database {
    /// Stores a session, and removes the expired ones on the way.
    pub async fn create_session(
        &self,
        token_hash: &[u8],
        account: AccountIdentifier,
        created_at: Timestamp,
        expires_at: Timestamp,
    ) -> Result<(), StorageError> {
        let identifier = account.to_string();
        let created_at = created_at.as_second();
        let expires_at = expires_at.as_second();
        sqlx::query!("DELETE FROM sessions WHERE expires_at <= ?", created_at)
            .execute(&self.pool)
            .await?;
        sqlx::query!(
            "INSERT INTO sessions (token_hash, account_identifier, created_at, expires_at)
             VALUES (?, ?, ?, ?)",
            token_hash,
            identifier,
            created_at,
            expires_at,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The session, unless it is unknown or expired at `now`.
    pub async fn find_session(
        &self,
        token_hash: &[u8],
        now: Timestamp,
    ) -> Result<Option<StoredSession>, StorageError> {
        let now = now.as_second();
        let Some(row) = sqlx::query!(
            r#"SELECT account_identifier, expires_at FROM sessions
               WHERE token_hash = ? AND expires_at > ?"#,
            token_hash,
            now,
        )
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };
        Ok(Some(StoredSession {
            account: AccountIdentifier::parse(&row.account_identifier)
                .ok_or(StorageError::Corrupted("account identifier"))?,
            expires_at: Timestamp::from_second(row.expires_at)
                .map_err(|_| StorageError::Corrupted("session expiry"))?,
        }))
    }

    pub async fn extend_session(
        &self,
        token_hash: &[u8],
        expires_at: Timestamp,
    ) -> Result<(), StorageError> {
        let expires_at = expires_at.as_second();
        sqlx::query!(
            "UPDATE sessions SET expires_at = ? WHERE token_hash = ?",
            expires_at,
            token_hash,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_session(&self, token_hash: &[u8]) -> Result<(), StorageError> {
        sqlx::query!("DELETE FROM sessions WHERE token_hash = ?", token_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
