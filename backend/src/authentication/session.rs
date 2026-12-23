use data_encoding::BASE64URL_NOPAD;
use jiff::{SignedDuration, Timestamp};

use super::{AuthenticationError, ProvenIdentity};
use crate::domain::{Account, Clock};
use crate::storage::{Database, StorageError};

/// Lifetime of a session since its last renewal.
pub const SESSION_LIFETIME: SignedDuration = SignedDuration::from_hours(30 * 24);
/// A session in use is renewed at most this often, to avoid a write on every request.
const RENEWAL_INTERVAL: SignedDuration = SignedDuration::from_hours(24);

const TOKEN_BYTES: usize = 32;

/// The secret held by the browser. Deliberately neither `Debug` nor `Display`.
pub struct SessionToken(String);

impl SessionToken {
    pub(crate) fn random() -> Result<Self, AuthenticationError> {
        let mut bytes = [0; TOKEN_BYTES];
        getrandom::fill(&mut bytes).map_err(|_| AuthenticationError::Hashing)?;
        Ok(Self(BASE64URL_NOPAD.encode(&bytes)))
    }

    #[must_use]
    pub fn from_text(text: &str) -> Self {
        Self(text.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Only this is stored, so reading the database does not give usable tokens.
    #[must_use]
    pub fn hash(&self) -> [u8; 32] {
        *blake3::hash(self.0.as_bytes()).as_bytes()
    }
}

pub struct OpenedSession {
    pub token: SessionToken,
    pub account: Account,
    pub expires_at: Timestamp,
}

#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub token_hash: [u8; 32],
    pub account: Account,
    pub expires_at: Timestamp,
    /// The expiry has just moved, so the cookie must be sent again.
    pub renewed: bool,
}

#[derive(Clone)]
pub struct Sessions {
    database: Database,
    clock: Clock,
}

impl Sessions {
    #[must_use]
    pub fn new(database: Database, clock: Clock) -> Self {
        Self { database, clock }
    }

    /// Opens a session for the account linked to the identity. Never creates an account.
    pub async fn open(
        &self,
        identity: &ProvenIdentity,
    ) -> Result<OpenedSession, AuthenticationError> {
        let identifier = self
            .database
            .find_account_by_identity(identity.provider.name(), &identity.subject)
            .await?
            .ok_or(AuthenticationError::Rejected)?;
        let account = self
            .database
            .find_account(identifier)
            .await?
            .ok_or(AuthenticationError::Rejected)?;
        let token = SessionToken::random()?;
        let now = whole_seconds((self.clock)());
        let expires_at = now + SESSION_LIFETIME;
        self.database
            .create_session(&token.hash(), identifier, now, expires_at)
            .await?;
        Ok(OpenedSession {
            token,
            account,
            expires_at,
        })
    }

    pub async fn resume(
        &self,
        token: &SessionToken,
    ) -> Result<Option<ActiveSession>, StorageError> {
        let token_hash = token.hash();
        let now = whole_seconds((self.clock)());
        let Some(session) = self.database.find_session(&token_hash, now).await? else {
            return Ok(None);
        };
        let Some(account) = self.database.find_account(session.account).await? else {
            return Ok(None);
        };
        let full_expiry = now + SESSION_LIFETIME;
        let renewed = full_expiry.duration_since(session.expires_at) >= RENEWAL_INTERVAL;
        let expires_at = if renewed {
            self.database
                .extend_session(&token_hash, full_expiry)
                .await?;
            full_expiry
        } else {
            session.expires_at
        };
        Ok(Some(ActiveSession {
            token_hash,
            account,
            expires_at,
            renewed,
        }))
    }

    pub async fn end(&self, token: &SessionToken) -> Result<(), StorageError> {
        self.database.delete_session(&token.hash()).await
    }
}

fn whole_seconds(instant: Timestamp) -> Timestamp {
    Timestamp::from_second(instant.as_second()).unwrap_or(instant)
}
