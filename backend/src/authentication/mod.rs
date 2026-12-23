//! Identity providers and sessions.
//!
//! Every sign-in method proves a [`ProvenIdentity`]; what follows (finding the account and
//! opening a session, in [`session::Sessions`]) is the same for all of them.

pub mod limiter;
pub mod password;
pub mod session;
pub mod share;

use std::future::Future;

use crate::storage::StorageError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Password,
}

impl ProviderKind {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Password => "password",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        (name == Self::Password.name()).then_some(Self::Password)
    }
}

/// What a provider vouches for. It grants nothing until an account is linked to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenIdentity {
    pub provider: ProviderKind,
    pub subject: String,
}

#[derive(Debug, thiserror::Error)]
pub enum AuthenticationError {
    #[error("the credentials do not prove any identity")]
    Rejected,
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("password hashing failed")]
    Hashing,
}

pub trait IdentityProvider {
    /// What the method needs from a request to prove an identity.
    type Credentials;

    fn prove(
        &self,
        credentials: Self::Credentials,
    ) -> impl Future<Output = Result<ProvenIdentity, AuthenticationError>> + Send;
}
