use std::sync::Arc;

use argon2::Argon2;
use argon2::password_hash::{PasswordHasher as _, PasswordVerifier as _};
use tokio::sync::Semaphore;

use super::{AuthenticationError, IdentityProvider, ProvenIdentity, ProviderKind};
use crate::storage::Database;

/// Each Argon2id computation takes 19 MiB and a core, so their number is bounded.
const CONCURRENT_HASHES: usize = 4;

/// Argon2id on blocking threads.
#[derive(Debug, Clone)]
pub struct PasswordHashing {
    permits: Arc<Semaphore>,
    /// Verified when there is no account, so that an unknown username costs the same work.
    decoy_hash: Arc<str>,
}

impl PasswordHashing {
    pub fn new() -> Result<Self, AuthenticationError> {
        let decoy_hash = hash_now("no account has this password")?;
        Ok(Self {
            permits: Arc::new(Semaphore::new(CONCURRENT_HASHES)),
            decoy_hash: decoy_hash.into(),
        })
    }

    pub async fn hash(&self, password: String) -> Result<String, AuthenticationError> {
        self.run_blocking(move || hash_now(&password)).await?
    }

    /// Whether the password matches. `None` as hash never matches, after the same work.
    pub async fn verify(
        &self,
        password: String,
        password_hash: Option<String>,
    ) -> Result<bool, AuthenticationError> {
        let decoy_hash = Arc::clone(&self.decoy_hash);
        self.run_blocking(move || {
            let known = password_hash.is_some();
            let expected = password_hash.as_deref().unwrap_or(&decoy_hash);
            let matches = Argon2::default()
                .verify_password(password.as_bytes(), expected)
                .is_ok();
            known && matches
        })
        .await
    }

    async fn run_blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, AuthenticationError> {
        let permit = Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| AuthenticationError::Hashing)?;
        // The permit travels with the work: a dropped request must not free it early.
        tokio::task::spawn_blocking(move || {
            let result = work();
            drop(permit);
            result
        })
        .await
        .map_err(|_| AuthenticationError::Hashing)
    }
}

fn hash_now(password: &str) -> Result<String, AuthenticationError> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|_| AuthenticationError::Hashing)
}

pub struct PasswordCredentials {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone)]
pub struct PasswordProvider {
    database: Database,
    hashing: PasswordHashing,
}

impl PasswordProvider {
    #[must_use]
    pub fn new(database: Database, hashing: PasswordHashing) -> Self {
        Self { database, hashing }
    }
}

impl IdentityProvider for PasswordProvider {
    type Credentials = PasswordCredentials;

    async fn prove(
        &self,
        credentials: PasswordCredentials,
    ) -> Result<ProvenIdentity, AuthenticationError> {
        let credential = self
            .database
            .find_password_credential_by_username(&credentials.username)
            .await?;
        let (subject, password_hash) = credential
            .map(|credential| (credential.subject, credential.password_hash))
            .unzip();
        let matches = self
            .hashing
            .verify(credentials.password, password_hash)
            .await?;
        match subject {
            Some(subject) if matches => Ok(ProvenIdentity {
                provider: ProviderKind::Password,
                subject,
            }),
            _ => Err(AuthenticationError::Rejected),
        }
    }
}
