//! Guest sessions of share links.

use jiff::Timestamp;

use super::AuthenticationError;
use super::session::{SESSION_LIFETIME, SessionToken};
use crate::domain::{Clock, RefNumber, ShareLinkIdentifier, ShareOptions};
use crate::storage::sharing::{
    StoredShareLink, delete_expired_share_sessions, extend_share_session, find_share_link,
    find_share_session, insert_share_session, mark_share_opened,
};
use crate::storage::{Database, StorageError};
use crate::visibility::GuestScope;

/// A session in use is renewed at most this often.
const RENEWAL_SECONDS: i64 = 24 * 60 * 60;

/// A link that a request has just proven it may use. Only this module makes one.
#[derive(Debug, Clone, Copy)]
pub struct AuthenticatedLink {
    ref_node: RefNumber,
    options: ShareOptions,
}

impl AuthenticatedLink {
    pub(crate) fn ref_node(&self) -> RefNumber {
        self.ref_node
    }

    pub(crate) fn options(&self) -> ShareOptions {
        self.options
    }
}

pub struct ResumedShare {
    pub scope: GuestScope,
    /// The expiry has just moved, so the cookie must be sent again.
    pub renewed: bool,
}

/// The link, if it holds and this is the hash of its secret.
fn check(
    link: Option<StoredShareLink>,
    presented: blake3::Hash,
    now: Timestamp,
) -> Result<StoredShareLink, AuthenticationError> {
    // Compared even without a link, and in constant time by `blake3::Hash`.
    let stored = link
        .as_ref()
        .and_then(|link| <[u8; 32]>::try_from(link.secret_hash.as_slice()).ok())
        .unwrap_or([0; 32]);
    let matches = blake3::Hash::from(stored) == presented;
    link.filter(|link| matches && !link.expired(now))
        .ok_or(AuthenticationError::Rejected)
}

#[derive(Clone)]
pub struct ShareSessions {
    database: Database,
    clock: Clock,
}

impl ShareSessions {
    #[must_use]
    pub fn new(database: Database, clock: Clock) -> Self {
        Self { database, clock }
    }

    fn now(&self) -> Timestamp {
        let now = (self.clock)();
        Timestamp::from_second(now.as_second()).unwrap_or(now)
    }

    /// Exchanges the secret of an address for a session. An unknown, revoked or expired
    /// link and a wrong secret are not told apart.
    pub async fn open(
        &self,
        identifier: ShareLinkIdentifier,
        secret: &str,
    ) -> Result<SessionToken, AuthenticationError> {
        let presented = blake3::hash(secret.as_bytes());
        let now = self.now();
        // Anyone can send a secret: only a right one may make other writes wait.
        let mut reading = self.database.read().await?;
        check(
            find_share_link(&mut reading, identifier).await?,
            presented,
            now,
        )?;
        drop(reading);
        // Checked again: the link may have been revoked or changed in between.
        let mut transaction = self.database.write().await?;
        let link = check(
            find_share_link(&mut transaction, identifier).await?,
            presented,
            now,
        )?;
        let token = self.insert(&mut transaction, &link, now).await?;
        mark_share_opened(&mut transaction, link.number, now).await?;
        transaction.commit().await.map_err(StorageError::from)?;
        Ok(token)
    }

    /// A session of the link for an admin, who sees what a guest does. It does not count as
    /// an opening of the link.
    pub async fn open_preview(
        &self,
        identifier: ShareLinkIdentifier,
    ) -> Result<SessionToken, AuthenticationError> {
        let now = self.now();
        let mut transaction = self.database.write().await?;
        let link = find_share_link(&mut transaction, identifier)
            .await?
            .filter(|link| !link.expired(now))
            .ok_or(AuthenticationError::Rejected)?;
        let token = self.insert(&mut transaction, &link, now).await?;
        transaction.commit().await.map_err(StorageError::from)?;
        Ok(token)
    }

    async fn insert(
        &self,
        connection: &mut sqlx::SqliteConnection,
        link: &StoredShareLink,
        now: Timestamp,
    ) -> Result<SessionToken, AuthenticationError> {
        let token = SessionToken::random()?;
        delete_expired_share_sessions(connection, now).await?;
        insert_share_session(
            connection,
            &token.hash(),
            link.number,
            now,
            now + SESSION_LIFETIME,
        )
        .await?;
        Ok(token)
    }

    /// The scope of the guest, if the token is a session of this link and the link still
    /// holds.
    pub async fn resume(
        &self,
        identifier: ShareLinkIdentifier,
        token: &SessionToken,
    ) -> Result<Option<ResumedShare>, StorageError> {
        let token_hash = token.hash();
        let now = self.now();
        let mut transaction = self.database.read().await?;
        let Some(link) = find_share_link(&mut transaction, identifier)
            .await?
            .filter(|link| !link.expired(now))
        else {
            return Ok(None);
        };
        let Some(expires_at) =
            find_share_session(&mut transaction, &token_hash, link.number, now).await?
        else {
            return Ok(None);
        };
        transaction.commit().await?;
        let full_expiry = now + SESSION_LIFETIME;
        let renewed = full_expiry.as_second() - expires_at.as_second() >= RENEWAL_SECONDS;
        if renewed {
            let mut transaction = self.database.write().await?;
            extend_share_session(&mut transaction, &token_hash, full_expiry).await?;
            transaction.commit().await?;
        }
        let link = AuthenticatedLink {
            ref_node: link.ref_node,
            options: link.options,
        };
        Ok(Some(ResumedShare {
            scope: GuestScope::of_link(&link),
            renewed,
        }))
    }

    /// Removes the sessions that are over.
    pub async fn forget_expired(&self) -> Result<(), StorageError> {
        let mut transaction = self.database.write().await?;
        delete_expired_share_sessions(&mut transaction, self.now()).await?;
        transaction.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::domain::system_clock;
    use crate::storage::refs::insert_ref;
    use crate::storage::sharing::{NewShareLinkRecord, insert_share_link};

    /// Anyone can send a wrong secret: it must be refused without the write lock.
    #[tokio::test]
    async fn a_wrong_secret_is_refused_while_another_write_is_under_way() {
        let directory = tempfile::TempDir::new().unwrap();
        let database = Database::open(directory.path()).await.unwrap();
        let sessions = ShareSessions::new(database.clone(), system_clock());
        let identifier = ShareLinkIdentifier::random();
        let now = system_clock()();
        let mut transaction = database.write().await.unwrap();
        let node = insert_ref(&mut transaction, "Album", "Trip", None, now)
            .await
            .unwrap();
        insert_share_link(
            &mut transaction,
            &NewShareLinkRecord {
                identifier,
                ref_node: node.number,
                name: "",
                secret_hash: blake3::hash(b"right").as_bytes(),
                options: ShareOptions {
                    include_captions: true,
                    include_ref_texts: false,
                    include_capture_date: true,
                    include_camera_metadata: false,
                    include_location: false,
                    allow_original_download: false,
                },
                created_at: now,
                expires_at: None,
            },
        )
        .await
        .unwrap();
        transaction.commit().await.unwrap();

        let writing = database.write().await.unwrap();
        for link in [identifier, ShareLinkIdentifier::random()] {
            let refused =
                tokio::time::timeout(Duration::from_secs(1), sessions.open(link, "wrong"))
                    .await
                    .expect("no wait for the writer");
            assert!(matches!(refused, Err(AuthenticationError::Rejected)));
        }
        drop(writing);
        assert!(sessions.open(identifier, "right").await.is_ok());
        database.close().await;
    }
}
